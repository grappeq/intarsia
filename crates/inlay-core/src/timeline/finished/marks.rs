//! The marks of what a finishing step leaves on its faces or cuts into the
//! part, each where it is, and what the moves of later steps take of them.
//!
//! - **At most one mark to a place.** A place is a square seen from above, a
//!   stretch of height, and the kind of face: a floor or a slope, or an upright
//!   wall by which way it looks. A mark is the worst of its place, so what shares
//!   one is lost once the worst is cut away: the height of a wall, the floor at its
//!   foot and the other side of a thin rib share none.
//! - **There are not too many.** The squares are at most [`MOST`] to a part's
//!   board. Past [`TOO_MANY`] marks the stretches of height are made longer, by
//!   doubling, until there are no more than that, or one stretch is the whole
//!   height.
//! - **What is not known exactly stands.** A mark of a wall is as low as the lowest
//!   place it is for, and the material on it is taken off in layers, each once one
//!   move takes the whole of it: a tool that passes through its middle leaves
//!   what is outside of that standing.

use std::collections::{BTreeMap, HashMap};

use crate::gcode::Segment;
use crate::sim::ToolProfile;

/// How wide the squares of the marks are, mm, and the most of them to a part.
const SQUARE: f64 = 0.5;
const MOST: f64 = 100_000.0;

/// How high the stretches are to begin with, mm, and the longest that is not
/// the whole height.
const HIGH: f64 = 0.5;
const HIGHEST: f64 = 200.0;

/// So many marks are kept with stretches of height as they are.
const TOO_MANY: usize = 200_000;

/// The worst of one place: material left there, or a cut into the part.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Mark {
    /// Where, as the material lies.
    pub at: [f64; 2],
    /// How much, mm, the nearest way: square to the face.
    pub most: f64,
    /// How much of the square it is, seen from above, mm².
    pub area: f64,
    /// Of material left, the height of the part, in the stock's Z, and of the
    /// material on it, and the cosine of the slope there.
    pub part: f64,
    pub stands: f64,
    pub up: f64,
    /// Of material left on an upright wall, the way out of the part, seen from
    /// above and one long. `most` is then how far out the material goes, `stands`
    /// how far it went when it was found, `part` how high the place is, and `up`
    /// 0. No way at all on any other face.
    pub out: [f64; 2],
    /// Of the layers of the material on a wall ([`Mark::layers`]), the outermost
    /// first, those that are gone, a bit each.
    pub gone: u64,
    /// Where the stock's own cell stood when the mark was last cut.
    pub cell: f32,
}

/// Of the material left on a wall, how much of its thickness a cut must reach in
/// to take off that much more: a layer is an eighth of it at most.
const THINNED: f64 = 7.0 / 8.0;

impl Mark {
    /// Material left `most` thick on a wall that looks along `out`, at a place
    /// `part` high.
    pub fn on_wall(at: [f64; 2], out: [f64; 2], most: f64, part: f64, area: f64) -> Mark {
        Mark { at, out, most, area, part, stands: most, ..Mark::default() }
    }

    pub fn on_a_wall(&self) -> bool {
        self.out != [0.0; 2]
    }

    /// A place `far` out from its own, along the way out of a wall.
    pub fn beside(&self, far: f64) -> [f64; 2] {
        [0, 1].map(|k| self.at[k] + far * self.out[k])
    }

    /// Where the stock is asked whether it is as it was: in the material left.
    pub fn within(&self) -> [f64; 2] {
        self.beside(self.most / 2.0)
    }

    /// How many layers the material on a wall is taken off in, down to `least`,
    /// which is not asked about, and how thick what is left within one is to what
    /// is left with it.
    fn layers(&self, least: f64) -> (i32, f64) {
        let share = least / self.stands;
        let count = (share.ln() / THINNED.ln()).ceil().clamp(1.0, 64.0);
        (count as i32, share.powf(1.0 / count))
    }

    /// Takes off a wall what a move takes, `lowest` being how low it goes at a
    /// place seen from above.
    fn thinned(&mut self, least: f64, lowest: impl Fn([f64; 2]) -> Option<f64>) {
        let (count, within) = self.layers(least);
        let end = |layer: i32| self.stands * within.powi(layer);
        let cut = |layer: i32| lowest(self.beside(end(layer))).is_some_and(|z| z <= self.part);
        let (mut gone, mut outside) = (self.gone, None);
        for layer in 0..count {
            let bit = 1 << layer;
            let from = outside.take();
            if gone & bit != 0 || !from.unwrap_or_else(|| cut(layer)) {
                continue;
            }
            let to = cut(layer + 1);
            if to {
                gone |= bit;
            }
            outside = Some(to);
        }
        if gone != self.gone {
            let outermost = (!gone).trailing_zeros() as i32;
            self.most = if outermost < count { end(outermost) } else { 0.0 };
            self.gone = gone;
        }
    }

    /// The worse of two of one place, for both: it is as low as the lower of two
    /// on a wall.
    fn worse(self, other: Mark) -> Mark {
        let part = self.part.min(other.part);
        let worse = if other.most > self.most { other } else { self };
        Mark { part: if worse.on_a_wall() { part } else { worse.part }, ..worse }
    }
}

/// A place: its square, up the board and along it, the kind of face and the
/// stretch of height.
type Place = (i32, i32, u8, i32);

/// Marks by their places.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Marks {
    side: f64,
    high: f64,
    all: BTreeMap<Place, Mark>,
}

impl Marks {
    /// None yet, of material left on a board of this size.
    pub fn of_left(size: (f64, f64)) -> Marks {
        Marks { side: SQUARE.max((size.0 * size.1 / MOST).sqrt()), high: HIGH, all: BTreeMap::new() }
    }

    /// None yet, of cuts into the part. No later cut takes one away, so that the
    /// worst of a square's whole height is all there is to keep.
    pub fn of_cuts(size: (f64, f64)) -> Marks {
        Marks { high: f64::INFINITY, ..Marks::of_left(size) }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn values(&self) -> impl Iterator<Item = &Mark> {
        self.all.values()
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Mark> {
        self.all.values_mut()
    }

    pub fn clear(&mut self) {
        self.all.clear();
    }

    pub fn retain(&mut self, keep: impl Fn(&Mark) -> bool) {
        self.all.retain(|_, mark| keep(mark));
    }

    fn place(&self, mark: &Mark) -> Place {
        let square = |v: f64| (v / self.side).floor() as i32;
        let [x, y] = mark.out;
        let kind = match (mark.on_a_wall(), x.abs() >= y.abs()) {
            (false, _) => 0,
            (_, true) => 1 + u8::from(x < 0.0),
            (_, false) => 3 + u8::from(y < 0.0),
        };
        (square(mark.at[1]), square(mark.at[0]), kind, (mark.part / self.high).floor() as i32)
    }

    /// Adds a mark to its place, which keeps the worst and the area of all.
    pub fn add(&mut self, mark: Mark) {
        let whole = self.side * self.side;
        self.all
            .entry(self.place(&mark))
            .and_modify(|was| *was = Mark { area: (was.area + mark.area).min(whole), ..was.worse(mark) })
            .or_insert(Mark { area: mark.area.min(whole), ..mark });
        while self.all.len() > TOO_MANY && self.high < f64::INFINITY {
            self.higher();
        }
    }

    /// Makes the stretches of height twice as long.
    fn higher(&mut self) {
        self.high = if self.high < HIGHEST { 2.0 * self.high } else { f64::INFINITY };
        self.moved(|mark| mark);
    }

    /// Every mark as `to` has it, each to the place it then is in.
    pub fn moved(&mut self, to: impl Fn(Mark) -> Mark) {
        for (_, mark) in std::mem::take(&mut self.all) {
            self.add(to(mark));
        }
    }

    /// Of a place that both have a mark of, the worse alone is kept, for both,
    /// where it is.
    pub fn one_with(&mut self, other: &mut Marks) {
        while self.high < other.high {
            self.higher();
        }
        while other.high < self.high {
            other.higher();
        }
        self.all.retain(|place, was| {
            let Some(now) = other.all.get_mut(place) else { return true };
            let (stays, worse) = (now.most < was.most, now.worse(*was));
            if stays {
                *was = worse;
                other.all.remove(place);
            } else {
                *now = worse;
            }
            stays
        });
    }

    /// Lowers the material left by moves: exactly, at the place of each mark, as
    /// the stock's cells are at their middles, and on a wall by whole layers. What
    /// is `least` or less is not asked about.
    pub fn cut_by(&mut self, segments: &[Segment], tools: &HashMap<u32, ToolProfile>, least: f64) {
        if self.all.is_empty() {
            return;
        }
        let side = self.side;
        let thickest = self.values().filter(|mark| mark.on_a_wall()).map(|mark| mark.most).fold(0.0, f64::max);
        for s in segments {
            let Some(tool) = tools.get(&s.tool) else { continue };
            let square = |v: f64| (v / side).floor() as i32;
            let range = |k: usize| (square(s.from[k].min(s.to[k]) - tool.radius - thickest), square(s.from[k].max(s.to[k]) + tool.radius + thickest));
            let ((x0, x1), (y0, y1)) = (range(0), range(1));
            let (dx, dy) = (s.to[0] - s.from[0], s.to[1] - s.from[1]);
            let a = dx * dx + dy * dy;
            let tip = s.from[2].min(s.to[2]);
            // From a place to where the move begins, and how that goes along it.
            let to = |at: [f64; 2]| {
                let (ex, ey) = (s.from[0] - at[0], s.from[1] - at[1]);
                (2.0 * (ex * dx + ey * dy), ex * ex + ey * ey)
            };
            let lowest = |at: [f64; 2]| {
                let (b, c) = to(at);
                tool.lowest_over(a, b, c, s.from[2], s.to[2] - s.from[2])
            };
            let near = |at: [f64; 2], by: f64| {
                let (b, c) = to(at);
                let t = if a > 0.0 { (-b / (2.0 * a)).clamp(0.0, 1.0) } else { 0.0 };
                (a * t + b) * t + c <= by * by
            };
            for y in y0..=y1 {
                for mark in self.all.range_mut((y, x0, 0, i32::MIN)..=(y, x1, u8::MAX, i32::MAX)).map(|(_, mark)| mark) {
                    // Nothing is cut lower than the tip goes.
                    if mark.on_a_wall() {
                        if tip <= mark.part && mark.most > least && near(mark.at, tool.radius + mark.most) {
                            mark.thinned(least, lowest);
                        }
                    } else if let Some(z) = (tip < mark.stands).then(|| lowest(mark.at)).flatten() {
                        mark.stands = mark.stands.min(z);
                    }
                }
            }
        }
        for mark in self.values_mut().filter(|mark| !mark.on_a_wall()) {
            mark.most = mark.most.min((mark.stands - mark.part) * mark.up);
        }
    }
}
