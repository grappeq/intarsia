//! The passes of a ball end mill over a part's slopes and curves.
//!
//! What comes out is a path of the ball's tip, its points as a file will
//! have them, heights above the stock's bottom. It knows nothing of the
//! stock, of feeds or of G-code.
//!
//! # What holds of every pass
//!
//! - No straight stretch of it, nor of a way between two passes that stays on
//!   the surface, goes into the part: each is asked of the kernel as it is
//!   written, thinned and rounded.
//! - The ball touches what is to be gone over all along it, but for the
//!   clearance ([`Asked::tolerance`]) and as much again at most.
//! - It is never below [`Asked::lowest`] nor over [`Asked::keep_out`].
//!
//! # How they are laid
//!
//! [`surface`](super::surface) says what the ball touches at a place, and
//! [`grid`](super::grid) looks at the part a fraction of a pass apart and
//! makes the regions: gentle ones are gone over side by side
//! ([`lines`](super::lines)), steep ones at even heights
//! ([`levels`](super::levels)). Then what they leave is measured, and a pass
//! is put between two wherever it is more than the ridge asked for: along an
//! edge that runs aslant, and in inner corners and grooves near the ball's
//! own size, where passes the same way apart leave up to four times as much.

use crate::finish::grid::{Grid, Region as Piece, Sample};
use crate::finish::left::{left, Left};
use crate::finish::measure::Swept;
use crate::finish::order::{ordered, Group, Links};
use crate::finish::path::{passes, slack, ROUNDED};
use crate::finish::surface::Surface;
use crate::finish::{levels, lines};
use crate::geom::Region;
use crate::model::Triangle;
use crate::toolpath::P3;

/// Which way side by side passes run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Along {
    X,
    Y,
}

/// What to go over, and with what.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    /// All of the part, where it lies: also what is not to be gone over, so
    /// that nothing of it is cut into.
    pub part: &'a [Triangle],
    /// Which of `part` are the step's. Those that lie level or stand upright
    /// are left, but for the level facets of a curve. Not read with
    /// `everything`.
    pub shapes: &'a [usize],
    /// Go over all of the part inside these regions, floors and walls too.
    pub everything: Option<&'a [Region]>,
    pub along: Along,
    /// The most material left standing between passes, mm.
    pub ridge: f64,
    /// The ball's radius, mm.
    pub radius: f64,
    /// The lowest the tip may go.
    pub lowest: f64,
    /// Where the ball's axis may not be: other parts' outlines, grown for
    /// the tool.
    pub keep_out: &'a [Region],
    /// How far off the part the ball is kept, mm, for the rounding of the
    /// file and the straight stretches to use up. [`TOLERANCE`] is right
    /// for most; no less than [`LEAST_TOLERANCE`] will do.
    pub tolerance: f64,
    /// The point the file counts from. The points are whole thousandths of a
    /// millimetre from there.
    pub zero: P3,
}

pub const TOLERANCE: f64 = 0.0015;
pub const LEAST_TOLERANCE: f64 = 0.0012;

/// The most places of the part that are looked at.
pub const MOST_PLACES: usize = 3_000_000;

/// Why no passes were laid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refused {
    /// A corner of the part, the ridge, the radius or another number is not
    /// one that can be worked with.
    Number,
    /// So fine a ridge over so large a part asks for this many places to be
    /// looked at, and a path of about as many points.
    TooMany { places: f64, most: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    SideBySide,
    /// At one height, the part on its right. A closed one ends where it
    /// starts.
    Level,
}

/// How the tool gets to a pass.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    /// Up to the safe height, over, and down.
    Over,
    /// On the surface from the end of the pass before, by these points
    /// between the two, none where it is straight.
    On(Vec<P3>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub kind: Kind,
    /// The way from the pass before. That of the first is [`Way::Over`].
    pub way: Way,
    /// Where the ball's tip goes, two points or more.
    pub points: Vec<P3>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Passes {
    /// In the order to cut them.
    pub passes: Vec<Pass>,
    /// What was asked for and is not gone over, a line for each reason.
    pub left: Vec<Left>,
    /// The most material left where the ball can go, mm, as measured on the
    /// path at the places looked at. It is told where passes were laid: what
    /// none came to is in `left`.
    pub ridge: f64,
}

/// How near a place that is left too rough a pass is put in, in places of
/// the grid.
const ROUND: usize = 3;

/// How often passes are put in between, each time half as far apart.
const ROUNDS: usize = 3;

/// The passes over what is asked for: none where there is nothing to go
/// over, or nothing the ball reaches.
pub fn lay(asked: &Asked) -> Result<Passes, Refused> {
    let numbers = [asked.ridge, asked.radius, asked.tolerance];
    let fine = numbers.iter().all(|v| v.is_finite() && *v > 0.0) && asked.tolerance >= LEAST_TOLERANCE;
    let zero = asked.zero.iter().all(|v| v.is_finite());
    let regions = asked.keep_out.iter().chain(asked.everything.unwrap_or_default());
    let outlines = regions.flat_map(Region::rings).flatten().flatten().all(|v| v.is_finite());
    if !fine || !zero || !outlines || asked.lowest.is_nan() {
        return Err(Refused::Number);
    }
    let surface = Surface::new(asked).ok_or(Refused::Number)?;

    // What the clearance, the rounding and the straight stretches leave is
    // part of the ridge, and the rest is for the passes.
    let radius = asked.radius;
    let lost = asked.tolerance + slack(&surface) + 0.2 * ROUNDED;
    let height = (asked.ridge - lost).max(asked.ridge / 2.0).min(radius / 4.0);
    let allowed = asked.ridge.max(height + lost);
    let apart = 2.0 * (2.0 * radius * height - height * height).sqrt();
    let cell = (apart / 2.0).min(radius / 6.0);

    let Some(mut grid) = Grid::new(&surface, cell, radius + asked.tolerance + 2.0 * cell)? else {
        return Ok(Passes::default());
    };
    let over = (apart / cell).ceil() as usize + 1;
    let pieces = grid.regions(&surface, over);

    let mut laying = Laying { surface: &surface, grid: &grid, mark: vec![0; grid.across * grid.up], marks: 0 };
    let mut swept = Swept::new(radius, 2.0 * apart);
    let mut groups = Vec::with_capacity(pieces.len());
    let mut across = Vec::with_capacity(pieces.len());
    for piece in &pieces {
        let places = if piece.steep {
            levels::heights(&grid, piece, apart, asked.lowest)?
        } else {
            lines::places(&grid, piece, apart)
        };
        let ranks = laying.passes(piece.steep, &places, piece.core.iter().chain(&piece.over).chain(&piece.beside).copied())?;
        ranks.iter().flatten().for_each(|points| swept.add(points));
        across.push(places);
        groups.push(ranks);
    }

    // One more between two passes where they leave too much, and again
    // where that is not enough.
    let samples = |piece: &Piece| -> Vec<Sample> {
        piece.core.iter().map(|&node| grid.sample(node)).chain(piece.between.iter().copied()).collect()
    };
    for round in 0..ROUNDS {
        // What is measured is measured between two passes wherever a place
        // happens to lie, and a hollow is told by its shape.
        let hollow = |piece: &Piece, places: &[f64]| -> Vec<usize> {
            let step = places.windows(2).map(|w| (w[1] - w[0]).abs()).next().unwrap_or(0.0);
            let far = |node| if piece.steep { levels::apart(grid.normal(node), step) } else { lines::apart(&grid, node, step) };
            let leaves = |node| far(node).powi(2) / (8.0 * radius) * grid.hollow(node, radius, piece.steep);
            piece.core.iter().copied().filter(|&node| round == 0 && leaves(node) > allowed - lost).collect()
        };
        let rough = |(piece, places): (&Piece, &Vec<f64>)| -> Vec<usize> {
            let left = samples(piece).into_iter().filter(|s| left_at(&surface, &swept, s) > allowed).map(|s| s.node);
            left.chain(hollow(piece, places)).collect()
        };
        let rough: Vec<Vec<usize>> = pieces.iter().zip(&across).map(rough).collect();
        for (i, rough) in rough.iter().enumerate().filter(|(_, rough)| !rough.is_empty()) {
            let halves: Vec<f64> = across[i].windows(2).map(|w| f64::midpoint(w[0], w[1])).collect();
            let more = laying.passes(pieces[i].steep, &halves, grid.round(rough, ROUND))?;
            more.iter().flatten().for_each(|points| swept.add(points));
            across[i] = between_each(std::mem::take(&mut across[i]), halves);
            groups[i] = between_each(std::mem::take(&mut groups[i]), more);
        }
    }
    let kind = |piece: &Piece| if piece.steep { Kind::Level } else { Kind::SideBySide };
    let out: Vec<Group> = pieces
        .iter()
        .zip(groups)
        .map(|(piece, ranks)| Group { kind: kind(piece), ranks: ranks.into_iter().filter(|rank| !rank.is_empty()).collect() })
        .collect();

    let laid = pieces.iter().zip(&out).filter(|(_, group)| !group.ranks.is_empty());
    let ridge = laid.flat_map(|(piece, _)| samples(piece)).map(|s| left_at(&surface, &swept, &s)).fold(0.0, f64::max);
    let left = left(&surface, &swept, 1.05 * allowed);
    let passes = ordered(&Links { surface: &surface, apart, step: cell }, out);
    Ok(Passes { passes, left, ridge })
}

/// A list with one of `more` after each but the last.
fn between_each<T>(list: Vec<T>, more: Vec<T>) -> Vec<T> {
    let mut more = more.into_iter();
    list.into_iter().flat_map(|one| [Some(one), more.next()]).flatten().collect()
}

/// What a path leaves on the part where the ball touches it at a place.
fn left_at(surface: &Surface, swept: &Swept, sample: &Sample) -> f64 {
    let (radius, wide) = (surface.asked.radius, surface.asked.radius + surface.asked.tolerance);
    let middle = [sample.at[0], sample.at[1], sample.z + radius];
    swept.left([0, 1, 2].map(|i| middle[i] - wide * sample.normal[i]), sample.at)
}

struct Laying<'a> {
    surface: &'a Surface<'a>,
    grid: &'a Grid,
    mark: Vec<u32>,
    marks: u32,
}

impl Laying<'_> {
    /// The passes at each of `places` beside the given places of the grid.
    fn passes(
        &mut self,
        steep: bool,
        places: &[f64],
        on: impl IntoIterator<Item = usize>,
    ) -> Result<Vec<Vec<Vec<P3>>>, Refused> {
        self.marks += 1;
        for node in on {
            self.mark[node] = self.marks;
        }
        let active = |node: usize| self.mark[node] == self.marks;
        let runs = if steep {
            levels::passes_at(self.surface, self.grid, places, active)?
        } else {
            places.iter().map(|&v| lines::passes_at(self.surface, self.grid, v, active)).collect()
        };
        let written = |runs: Vec<Vec<P3>>| runs.iter().flat_map(|run| passes(self.surface, run)).collect();
        Ok(runs.into_iter().map(written).collect())
    }
}

