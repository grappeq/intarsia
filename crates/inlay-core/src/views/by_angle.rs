//! The stock of a list with a slant: the views kept by the angle of the bar
//! they were cut at, laid from the axis, and read by the walk at every turn
//! ([`super::walk`]), at the quarter angles of such a list too. A list of
//! quarter angles alone never comes here: it is read by the cubes.
//!
//! - **The whole list is laid so, from its first stock**
//!   ([`ByAngle::first`]), so that no stock is ever read by both readers.
//!   `turn::laid_from_the_axis` says which list it is.
//! - **Two frames.** Kept aside, a view counts its cells across from the axis
//!   ([`walk::View`]). The view up is a stock's own map and lies on the page
//!   the step is cut on, which counts from the bar's edge as it is seen:
//!   half of how wide the bar is seen lies between the two. [`ByAngle::page`]
//!   and [`ByAngle::view`] are the one place either is made of the other.
//! - **One view for a direction**, the same angle to the thousandth of a
//!   degree. A direction no step has cut on, a quarter angle too, is not
//!   kept: it is made anew, the bar uncut ([`Bar::fresh`]).
//! - **A view is kept by its own cuts alone** ([`Kept::own`]). The view that
//!   comes up is lowered by the others for as long as it is up; what lowered
//!   it is theirs, and taken out again when it goes aside. So what a walk
//!   lets go within a sliver of a surface never adds up from turn to turn.
//!   How it stood when it was last up is kept beside it, where it differs.
//!   Of an edge that was up and not cut that alone is kept ([`Passed`]): the
//!   end of the list reads each edge so, one whose steps found nothing left to
//!   cut too. It is no view, and no walk reads it.
//! - **A turn back with nothing cut since** gives the view as it stood, to
//!   the bit, and is not walked.
//! - **What was cut while the bar turned** is in the round stock
//!   ([`turning`]), kept beside the views by its own cuts alone, as each of
//!   them is, once such a cut was made; a list without one has none.
//! - **No piece is glued in**: a glue-up, a sawing off and an inlay's steps
//!   are refused on the axis, so every cell is the bar's own.

use std::rc::Rc;

use super::own::{self, Lowered};
use super::walk::{self, from_below, underside_beside, walk_beside, Bar};
use super::{round, Aside, Fresh, Shape, THROUGH};
use crate::against::Grid;
use crate::axis::{Angle, BarShape};
use crate::sim::{cells_along, HeightMap};
use crate::timeline::Workpiece;
use crate::turn::{Face, Lie, Lying};

mod turning;

pub use turning::RoundUp;

/// The views of a stock beside the one up, and what is known of that one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ByAngle {
    bar: Bar<Shape>,
    up: Angle,
    /// The view up as it was before the turn that brought it up, by its own
    /// cuts alone, and the side it was cut on last: None where its direction
    /// was not cut.
    was: Option<(Rc<walk::View>, usize)>,
    /// Every other direction cut, by its angle.
    kept: Vec<Rc<Kept>>,
    /// The edges that were up and that no step has cut on, two at most.
    passed: Vec<Rc<Passed>>,
    /// What was cut while the bar turned: None until something was.
    round: Option<Rc<turning::Kept>>,
}

/// The bar as cut from one direction, not up now.
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    angle: Angle,
    /// What the cuts from this direction alone left.
    own: Rc<walk::View>,
    /// The byte of who cut into a part; empty while no part is checked.
    cut_by: Vec<u8>,
    /// The cells that stood lower than `own` when the direction was last up,
    /// by what the others had taken then, each with that height.
    stood: Vec<(u32, f32)>,
    /// The number of the side it was last cut on, and last up on.
    cut_on: usize,
    stood_on: usize,
}

/// An edge that was up and that nothing was cut from: the cells that stood
/// lower than the bar uncut when it was last up, by what the others had taken
/// then, each with that height.
#[derive(Debug, Clone, PartialEq)]
struct Passed {
    angle: Angle,
    stood: Vec<(u32, f32)>,
}

/// A direction as it comes up.
struct Coming {
    /// By its own cuts alone, and the side it was cut on last, 0 for none.
    own: Rc<walk::View>,
    cut_on: usize,
    /// Its heights, lowered by every other view.
    z: Vec<f32>,
    cut_by: Vec<u8>,
    others: Vec<Rc<Kept>>,
}

/// The stock seen from an angle: see [`Workpiece::seen_at`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FromAngle {
    /// How the bar lies turned to the angle: the frame `map` is in, X to the
    /// right and Y to the back from the lower left corner of the bar as it
    /// is seen so.
    pub lying: Lying,
    /// Heights below the highest the bar reaches, uncut, at that angle.
    pub map: HeightMap,
    /// How high the uncut bar stands there, mm: a column with nothing left
    /// is at that below.
    pub thickness: f64,
    /// The byte of who cut into a part from there: empty for a direction not
    /// cut, and while no part is checked.
    pub cut_by: Vec<u8>,
}

/// Half a turn round.
fn opposite(angle: Angle) -> Angle {
    Angle::of(angle.degrees() + 180.0).expect("a finite angle")
}

/// The angle at which a face of a bar is up: None for its two ends.
fn angle_of(face: Face) -> Option<Angle> {
    let degrees = match face {
        Face::Top => 0.0,
        Face::Back => 90.0,
        Face::Bottom => 180.0,
        Face::Front => 270.0,
        Face::Left | Face::Right => return None,
    };
    Angle::of(degrees)
}

impl ByAngle {
    /// Of a bar `size` large as it first lies, on cells of `cell` mm, not
    /// cut, before any turn.
    pub(super) fn first(section: Shape, size: [f64; 3], cell: f64) -> ByAngle {
        ByAngle { bar: Bar { len: size[0], cell, section }, up: Angle::of(0.0).expect("a finite angle"), was: None, kept: Vec::new(), passed: Vec::new(), round: None }
    }

    /// How large the bar is seen lying as `lying`, of a bar `size` large as
    /// it first lay.
    fn size(&self, lying: Lying, size: [f64; 3]) -> [f64; 3] {
        let shape = match self.bar.section {
            Shape::Rectangular { .. } => BarShape::Rectangular,
            Shape::Round { .. } => BarShape::Round,
        };
        lying.size(size, shape)
    }

    /// The heights `z` seen at `angle`, laid from the axis.
    fn view(&self, angle: Angle, z: Vec<f32>) -> walk::View {
        let (ny, start) = self.bar.rows(angle.degrees());
        walk::View { angle: angle.degrees(), map: HeightMap { nx: z.len() / ny, ny, z, cell: self.bar.cell, start: [0.0, start] } }
    }

    /// The heights `z` seen at `angle`, on the page of the bar, `wide` as it
    /// is seen there.
    fn page(&self, angle: Angle, wide: f64, z: Vec<f32>) -> HeightMap {
        let mut map = self.view(angle, z).map;
        map.start[1] += wide / 2.0;
        map
    }

    /// The grid of the page of the bar lying as `lying`, of a bar `size` large
    /// as it first lay: that of the map [`ByAngle::page`] gives.
    fn grid(&self, lying: Lying, size: [f64; 3]) -> Grid {
        let (ny, start) = self.bar.rows(lying.angle().unwrap_or(self.up).degrees());
        let wide = self.size(lying, size)[1];
        Grid { cell: self.bar.cell, nx: cells_along(self.bar.len, self.bar.cell), ny, start: [0.0, start + wide / 2.0] }
    }

    /// The directions kept once the one up, its heights `z` and what the turn
    /// that brought it up lowered `lowered`, has gone aside at the end of side
    /// `side`. One never cut is not among them.
    fn put_aside(&self, z: &[f32], cut_by: &[u8], lowered: &Lowered, side: usize) -> Vec<Rc<Kept>> {
        let still = lowered.still(z);
        let own = own::heights(z, &still);
        let cut = match &self.was {
            Some((was, _)) => own != was.map.z,
            None => own != self.bar.fresh(self.up.degrees()).map.z,
        };
        let own = if cut { Some((Rc::new(self.view(self.up, own.into_owned())), side)) } else { self.was.clone() };
        let mut kept = self.kept.clone();
        if let Some((own, cut_on)) = own {
            let stood = still.iter().map(|&(at, _)| (at, z[at as usize])).collect();
            kept.push(Rc::new(Kept { angle: self.up, own, cut_by: cut_by.to_vec(), stood, cut_on, stood_on: side }));
        }
        // The walk asks them in one order, however the list came to them.
        kept.sort_by(|a, b| a.angle.degrees().total_cmp(&b.angle.degrees()));
        kept
    }

    /// The edges passed once the direction up has gone aside, `kept` being the
    /// directions cut then ([`ByAngle::put_aside`]).
    fn passed_by(&self, z: &[f32], lowered: &Lowered, kept: &[Rc<Kept>]) -> Vec<Rc<Passed>> {
        let mut passed: Vec<Rc<Passed>> = self.passed.iter().filter(|edge| edge.angle != self.up).cloned().collect();
        let edge = self.up.lie().is_some_and(crate::turn::unbuilt::on_edge);
        if edge && kept.iter().all(|view| view.angle != self.up) {
            let stood = lowered.still(z).into_iter().map(|(at, _)| (at, z[at as usize])).collect();
            passed.push(Rc::new(Passed { angle: self.up, stood }));
        }
        passed
    }

    /// The bar seen at `angle` where `kept` are all the directions cut, and by
    /// what was cut while it turned.
    fn coming(&self, kept: Vec<Rc<Kept>>, angle: Angle) -> Coming {
        let (mine, others): (Vec<_>, Vec<_>) = kept.into_iter().partition(|view| view.angle == angle);
        let mine = mine.into_iter().next();
        let own = mine.as_ref().map_or_else(|| Rc::new(self.bar.fresh(angle.degrees())), |view| view.own.clone());
        let z = match &mine {
            _ if others.is_empty() && self.round.is_none() => own.map.z.clone(),
            Some(view) if others.iter().all(|other| other.cut_on < view.stood_on) && self.round.as_ref().is_none_or(|round| round.cut_on < view.stood_on) => own::heights(&own.map.z, &view.stood).into_owned(),
            _ => {
                let mut up = (*own).clone();
                walk_beside(&self.bar, &owns(&others), self.sectors().as_ref(), &mut up);
                up.map.z
            }
        };
        let (cut_on, cut_by) = mine.map_or((0, Vec::new()), |view| (view.cut_on, view.cut_by.clone()));
        Coming { own, cut_on, z, cut_by, others }
    }

    /// The underside seen at `angle` by every direction but that one, whose
    /// cuts are in its heights, and by what was cut while the bar turned: a height for each cell of the view up.
    fn under(&self, others: &[Rc<Kept>], angle: Angle) -> Vec<f32> {
        let below = opposite(angle);
        let mut below = match others.iter().find(|view| view.angle == below) {
            Some(view) => (*view.own).clone(),
            None => self.bar.fresh(below.degrees()),
        };
        if others.is_empty() && self.round.is_none() {
            return from_below(&self.bar, &below);
        }
        underside_beside(&self.bar, &owns(others), self.sectors().as_ref(), &mut below)
    }
}

/// The views of `kept` by their own cuts, as the walk takes them.
fn owns(kept: &[Rc<Kept>]) -> Vec<Rc<walk::View>> {
    kept.iter().map(|view| view.own.clone()).collect()
}

impl Shape {
    /// The grid of the stock of a list with a slant as the bar lies turned to
    /// `lying`, of a bar of this section, `size` large as it first lay, on
    /// cells of `cell` mm: the page's, from its lower left corner, laid from
    /// the axis. Its rows can begin a little beside the corner.
    pub(crate) fn grid(self, size: [f64; 3], cell: f64, lying: Lying) -> Grid {
        ByAngle::first(self, size, cell).grid(lying, size)
    }
}

impl Workpiece {
    /// The first stock of a list with a slant, of the bar `section`, `size`
    /// large as it first lies: laid from the axis, with its underside from the
    /// start.
    pub(crate) fn first_by_angle(section: Shape, size: [f64; 3], cell: f64, parts: bool, stride: usize) -> Workpiece {
        let by = ByAngle::first(section, size, cell);
        let empty = HeightMap::on(cell, 0, 0);
        let mut stock = Workpiece { map: empty, owner: Vec::new(), cut_by: Vec::new(), bodies: Vec::new(), aside: None };
        stock.lay_up(by.coming(Vec::new(), by.up), by, Lying::FIRST, size, 1, parts, stride);
        stock
    }

    /// Turns the bar so that it lies as `to`, of a material `size` large as
    /// it first lay, whichever way the list is laid: by the cubes
    /// ([`Workpiece::turn`]), or in a list with a slant by the walk.
    ///
    /// Panics where a stock laid on the one sheet is turned to a slant, or one
    /// laid from the axis to a lie the axis has not: neither is met through a
    /// list, and either would be cut in a frame it does not lie in.
    pub(crate) fn turn_to(&mut self, to: Lying, size: [f64; 3], stride: usize) -> Vec<crate::sim::SimProblem> {
        let Some((aside, by)) = self.by_angle() else {
            let lie = to.lie().expect("a list with a slant is laid from the axis from its first stock");
            return self.turn(lie, size, stride);
        };
        let angle = to.angle().expect("a bar on the axis is turned about X alone");
        let parts = !self.cut_by.is_empty();
        let kept = by.put_aside(&self.map.z, &self.cut_by, &aside.lowered, aside.side);
        let passed = by.passed_by(&self.map.z, &aside.lowered, &kept);
        let coming = by.coming(kept, angle);
        self.lay_up(coming, ByAngle { passed, ..by.clone() }, to, size, aside.side + 1, parts, stride);
        Vec::new()
    }

    /// Lays the bar with `coming` up, lying as `to`, on side `side` of the
    /// list: its underside, the cells open by every view, and what the others
    /// lowered.
    #[allow(clippy::too_many_arguments)]
    fn lay_up(&mut self, coming: Coming, by: ByAngle, to: Lying, size: [f64; 3], side: usize, parts: bool, stride: usize) {
        let Coming { own, cut_on, mut z, cut_by, others } = coming;
        let angle = to.angle().unwrap_or(by.up);
        let under = by.under(&others, angle);
        let [_, wide, thick] = by.size(to, size);
        let t = thick as f32;
        self.cut_by = match parts {
            true if cut_by.is_empty() => vec![0; z.len()],
            true => cut_by,
            false => Vec::new(),
        };
        for (z, under) in z.iter_mut().zip(&under) {
            if *z > -t && *z <= under + THROUGH as f32 {
                *z = -t;
            }
        }
        // A cell the direction underneath has cut through to: by the kind of
        // step that cut it there, as its row lies half a turn round. Of a cell
        // another direction opened nothing is said of who cut it.
        let down = opposite(angle);
        if let Some(below) = others.iter().find(|view| view.angle == down) {
            let nx = own.map.nx;
            for (at, mark) in self.cut_by.iter_mut().enumerate() {
                let from = (own.map.ny - 1 - at / nx) * nx + at % nx;
                let met = own.map.z[at] + below.own.map.z[from] + t <= THROUGH as f32;
                if met && own.map.z[at] > -t && z[at] <= -t {
                    *mark = (*mark).max(below.cut_by.get(from).copied().unwrap_or(0));
                }
            }
        }
        let lowered = Rc::new(Lowered::of(&own.map.z, &z));
        self.owner = vec![0; z.len()];
        self.map = by.page(angle, wide, z);
        let shown = Rc::new(round::shown(&under, [self.map.nx, self.map.ny], stride.max(1)));
        let was = (cut_on > 0).then_some((own, cut_on));
        self.aside = Some(Rc::new(Aside {
            lying: to,
            side,
            glued_on: Vec::new(),
            thickness: t,
            thick,
            size,
            views: Vec::new(),
            under,
            glued: Vec::new(),
            glued_by: Vec::new(),
            shown,
            sides: None,
            runs: None,
            lowered,
            round: None,
            by_angle: Some(ByAngle { up: angle, was, kept: others, ..by }),
        }));
    }

    fn by_angle(&self) -> Option<(&Aside, &ByAngle)> {
        let aside = self.aside.as_deref()?;
        Some((aside, aside.by_angle.as_ref()?))
    }

    /// Whether this is a stock of a list with a slant, laid from the axis and
    /// read by the walk, and not on the one sheet.
    pub(crate) fn laid_from_the_axis(&self) -> bool {
        self.by_angle().is_some()
    }

    /// The stock of a list with a slant seen with the bar turned to `angle`,
    /// whatever angle it is at: at that one its own map; at another what a
    /// turn there now would bring up, its own cuts and what every other
    /// direction took, a column with nothing left right through. Up to a box
    /// seen across more material than stands, never less. None for a list of
    /// quarter angles alone, which [`Workpiece::seen_from`] answers.
    pub(crate) fn seen_at(&self, angle: Angle) -> Option<FromAngle> {
        let (aside, by) = self.by_angle()?;
        let lying = Lying::at(angle);
        let [_, wide, thickness] = by.size(lying, aside.size);
        if angle == by.up {
            return Some(FromAngle { lying, map: self.map.clone(), thickness, cut_by: self.cut_by.clone() });
        }
        let coming = by.coming(by.put_aside(&self.map.z, &self.cut_by, &aside.lowered, aside.side), angle);
        Some(FromAngle { lying, map: by.page(angle, wide, coming.z), thickness, cut_by: coming.cut_by })
    }

    /// The stock of a list with a slant seen at `angle` as it stood when the
    /// bar was last turned there: at the angle it is at its own map, and of
    /// another lowered by what every other direction had taken then, and by
    /// nothing cut since. None for a direction no step has cut on, and for a
    /// list of quarter angles alone ([`Workpiece::as_last_up`]).
    pub(crate) fn as_last_up_at(&self, angle: Angle) -> Option<FromAngle> {
        let (aside, by) = self.by_angle()?;
        if angle == by.up {
            return self.seen_at(angle);
        }
        let view = by.kept.iter().find(|view| view.angle == angle)?;
        let lying = Lying::at(angle);
        let [_, wide, thickness] = by.size(lying, aside.size);
        let z = own::heights(&view.own.map.z, &view.stood).into_owned();
        Some(FromAngle { lying, map: by.page(angle, wide, z), thickness, cut_by: view.cut_by.clone() })
    }

    /// In a list with a slant, an edge `face` that was up and that no step has
    /// cut on, as it stood when it was last up ([`Passed`]), and the lie it was
    /// up in: what [`Workpiece::as_last_up`] keeps no view of. None for every
    /// other face, and in a list of quarter angles alone.
    pub(crate) fn as_passed(&self, face: Face) -> Option<(Lie, HeightMap)> {
        let (aside, by) = self.by_angle()?;
        let angle = angle_of(face)?;
        let edge = by.passed.iter().find(|edge| edge.angle == angle && angle != by.up)?;
        let lie = angle.lie()?;
        let wide = by.size(Lying::Lie(lie), aside.size)[1];
        let z = own::heights(&by.bar.fresh(angle.degrees()).map.z, &edge.stood).into_owned();
        Some((lie, by.page(angle, wide, z)))
    }

    /// [`Workpiece::seen_at`], or [`Workpiece::as_last_up_at`] where `last`, of
    /// the angle that brings `face` up: None for the bar's two ends, which no
    /// turn on the axis brings up.
    pub(super) fn face_by_angle(&self, face: Face, last: bool) -> Option<(Lie, HeightMap, Vec<u8>)> {
        let angle = angle_of(face)?;
        let seen = if last { self.as_last_up_at(angle) } else { self.seen_at(angle) }?;
        Some((seen.lying.lie()?, seen.map, seen.cut_by))
    }

    /// The byte of who cut into a part from the direction underneath, per
    /// cell of the view up, in a list with a slant.
    pub(super) fn cut_by_opposite(&self) -> Vec<u8> {
        let Some((_, by)) = self.by_angle() else {
            return Vec::new();
        };
        let below = by.kept.iter().find(|view| view.angle == opposite(by.up));
        below.map_or_else(Vec::new, |view| view.cut_by.chunks(self.map.nx).rev().flatten().copied().collect())
    }

    /// The bar uncut, as the side up sees it in a list with a slant.
    pub(super) fn fresh_by_angle(&self) -> Option<Fresh> {
        let (_, by) = self.by_angle()?;
        let of_rows = |z: Vec<f32>| z.chunks(self.map.nx).map(|row| row[0]).collect();
        let under = from_below(&by.bar, &by.bar.fresh(opposite(by.up).degrees()));
        Some(Fresh { top: of_rows(by.bar.fresh(by.up.degrees()).map.z), under: of_rows(under) })
    }
}

#[cfg(test)]
mod tests;
