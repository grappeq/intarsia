//! What stands of the bar under a mill before a way of it is cut: at the most, never less.
//!
//! - **The bar as it was put in, and as the lathe profiles above left it** that turn a part all
//!   round and count as cut. What any other step above took is not counted, and is cut again in air.
//! - **What the mills before took** of it, by a stock cut with their moves: only so may one after
//!   them leave a depth out.

use super::super::counts::Counted;
use super::super::lathe::{left_by, standing, AtHand, Profile};
use super::super::turning_tasks::OnTheAxis;
use super::passes::Place;
use crate::around::{Around, Stroke};
use crate::axis::InFile;
use crate::geom::length;
use crate::lathe::Outline;
use crate::parts::Parts;
use crate::project::Project;
use crate::sim::ToolProfile;
use crate::views::Shape;

/// The cells of the stock, mm: what stands may reach so much further than they say, and what they
/// say stands under a mill's rim, by half as much, may be none.
const CELL: f64 = 0.1;
/// How far apart the places on a line of it are tried under a round or a slanted mill, mm.
const TRIED: f64 = 0.05;

pub(in super::super) struct Bar {
    shape: Shape,
    /// The bar as a round one, and what each profile left of it: the least of them stands.
    turned: Vec<Outline>,
    /// Kept only where that is asked for: where a mill or a way comes after another.
    cut: Option<Around>,
}

impl Bar {
    /// Before step `index`, whose part `id` is at hand as `part`. None with the stock on the bed.
    /// What is cut of it is `kept`, for what comes after that, or not.
    pub(in super::super) fn before(project: &Project, index: usize, id: u32, part: &OnTheAxis, parts: &Parts, kept: bool) -> Option<Bar> {
        let (shape, sweeps) = (Shape::of(project)?, InFile::of(project).ok()??.sweeps());
        let [long, ..] = crate::views::size_of(project);
        let others = AtHand::above(project, index, parts, Some(id));
        let at_hand = |of: u32| if of == id { Some(part) } else { others.get(of) };
        // A step's moves go by what is known before the stock is cut (`build/counts.rs`).
        let counted = Counted { project, parts, not_cut: &[] };
        let profiles = standing(&counted, index, &at_hand);
        let cut: Vec<&Profile> = profiles.iter().filter(|profile| counted.is_cut(profile.at)).collect();
        let mut turned = left_by(project, &cut, &at_hand, sweeps);
        turned.push(Outline::bar(0.0, long, sweeps));
        Some(Bar { shape, turned, cut: kept.then(|| Around::uncut(shape, long, CELL)) })
    }

    /// How high over the axis the tip of a mill stands on what is there, with its middle over the
    /// axis: as is known for sure, and at the most. Under it is nothing where that is 0 or less.
    pub(in super::super) fn under(&self, profile: &ToolProfile, place: &Place) -> [f64; 2] {
        let r = profile.radius;
        let turned = self.stands(place, [place.x - r, place.x + r], r);
        let on = |cut: &Around, spare: f64| turned.min(on_the_stock(cut, self.shape.corners().len(), profile, spare, place, turned));
        self.cut.as_ref().map_or([turned; 2], |cut| [on(cut, -CELL / 2.0), on(cut, CELL)])
    }

    /// How far out the bar stands from one place along it to another as the profiles left it, turned as
    /// at a place of a way and no further than `half` to either side of the axis.
    pub(in super::super) fn stands(&self, place: &Place, [from, to]: [f64; 2], half: f64) -> f64 {
        self.turned.iter().map(|left| left.furthest(from, to)).fold(self.shape.roof_over(place.angle, -half, half), f64::min)
    }

    /// Where between two places along it that may change otherwise than evenly.
    pub(in super::super) fn corners(&self, [from, to]: [f64; 2]) -> impl Iterator<Item = f64> + '_ {
        self.turned.iter().flat_map(|left| left.points()).map(|p| p[0]).filter(move |x| (from..=to).contains(x))
    }

    /// The places between two of a way at which a corner of a square bar is up: there alone it stands higher
    /// than at both of them. The tip as low as at the lower one.
    pub(in super::super) fn corners_up(&self, a: &Place, b: &Place) -> Vec<Place> {
        let [low, high] = [a.angle.min(b.angle), a.angle.max(b.angle)];
        let up = |corner: f64| (((low - corner) / 360.0).ceil() as i64..).map(move |turn| corner + 360.0 * turn as f64).take_while(|angle| *angle < high);
        let at = |angle: f64| Place { x: a.x + (b.x - a.x) * (angle - a.angle) / (b.angle - a.angle), angle, low: a.low.min(b.low) };
        self.shape.corners().into_iter().flat_map(up).filter(|angle| *angle > low).map(at).collect()
    }

    /// Takes what a mill cuts from place to place.
    pub(in super::super) fn cut(&mut self, profile: &ToolProfile, run: &[Place]) {
        let Some(bar) = &mut self.cut else { return };
        let mut cutting = bar.cutting();
        for [a, b] in run.windows(2).map(|w| [w[0], w[1]]) {
            cutting.cut(profile, &Stroke { from: [a.x, 0.0, a.low], to: [b.x, 0.0, b.low], turned: [a.angle, b.angle] });
        }
    }
}

/// The same by the stock's lines, where that is less than `most`, for a mill that is `spare` wider
/// all round.
fn on_the_stock(bar: &Around, corners: usize, profile: &ToolProfile, spare: f64, place: &Place, most: f64) -> f64 {
    let (map, r) = (bar.map(), profile.radius + spare);
    let columns: Vec<(usize, f64)> = {
        let column = |x: f64| map.column_of(x).floor().clamp(0.0, map.nx as f64) as usize;
        (column(place.x - r)..(column(place.x + r) + 1).min(map.nx)).map(|i| (i, map.centre(i, 0)[0] - place.x)).filter(|(_, off)| off.abs() < r).collect()
    };
    // Of a mill narrower than the lines are apart nothing is known.
    if columns.is_empty() {
        return most;
    }
    let steps = map.ny as i64;
    let up = bar.row(place.angle) as i64;
    // From straight up out to both sides, then those of a square bar's corners.
    let rows = (0..steps / 2).map(|k| if k % 2 == 0 { up + k / 2 } else { up - (k + 1) / 2 }).map(|row| (row.rem_euclid(steps) as usize, true));
    let corners = (map.ny..map.ny + corners).map(|row| (row, false));
    let mut top = f64::NEG_INFINITY;
    for (row, in_order) in corners.chain(rows) {
        let (sin, cos) = (bar.direction(row) - place.angle).to_radians().sin_cos();
        if bar.sweeps() * cos <= top.max(0.0) {
            if in_order { break } else { continue }
        }
        for (column, off) in &columns {
            let half = (r * r - off * off).sqrt();
            let mut out = bar.at(*column, row).min(if sin.abs() * bar.sweeps() > half { half / sin.abs() } else { f64::INFINITY });
            // An underside is nowhere hollow, so that it rises to one highest place along a line.
            let at = |out: f64| out * cos - profile.height((length(*off, out * sin) - spare).clamp(0.0, profile.radius)).unwrap_or(0.0);
            let mut high = at(out);
            while out > TRIED && at(out - TRIED) > high {
                out -= TRIED;
                high = at(out);
            }
            top = top.max(high);
        }
        if top >= most {
            return most;
        }
    }
    top
}
