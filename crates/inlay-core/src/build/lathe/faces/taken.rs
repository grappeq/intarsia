//! How much a cut takes at once: what of the bar stands under the mill as it comes, asked closer
//! than [`super::stock::Standing`] knows it, and under all of the mill's disc.
//!
//! - **The bar is lines out from the axis** ([`Stands`]), a tenth of a millimetre apart, each with
//!   every stretch of it that still stands. A line cut through its middle by a mill that comes
//!   from beside loses that and keeps its end, and later cuts know it.
//! - **A cut is tried before it is made** ([`Stands::tried`]): the moves are taken a little at a
//!   time, and the most that stood over the mill's tip as it came is what the cut takes. What is
//!   let go again is as it was.
//! - **What is thinner than [`NARROW`] is not counted** under the rim to the side of the way the
//!   mill goes: it bends nothing. Before the mill all is, that it goes through more than enough of
//!   for longer than that, told by the step ([`STEP`]). What a move goes down through is counted
//!   however little of it is level.

use crate::around::Around;
use crate::views::Shape;

/// How far apart the lines are, along the bar and round it where it is widest, mm.
const APART: f64 = 0.1;
/// What is no wider than this under the mill's rim is not counted, mm.
const NARROW: f64 = 0.05;
/// How far the mill goes, mm, and the bar turns, degrees, from one time it is asked to the next.
const STEP: [f64; 2] = [0.1, 1.0];
/// Less of a line than this is none, mm.
const HAIR: f64 = 1e-3;

/// Where a mill is: along the bar, across it, how high over the axis, and the bar's angle.
pub(super) type Pose = [f64; 4];

/// Which way a mill goes over the bar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Along,
    /// Across it, as where that turns.
    Across,
    Down,
}

/// The bar as far as it was asked about.
pub(super) struct Stands {
    shape: Shape,
    /// The sine and cosine of each line's direction.
    ways: Vec<[f64; 2]>,
    slices: Vec<Option<Slice>>,
    /// What lines were before a cut that is tried.
    was: Option<Vec<(usize, usize, Vec<[f32; 2]>)>>,
    /// The most that what was last tried took anywhere, enough or not, mm.
    pub(super) met: f64,
}

/// The lines at one place along the bar.
struct Slice {
    /// The stretches of each that stand, from the axis out.
    lines: Vec<Vec<[f32; 2]>>,
    /// How far out each goes.
    out: Vec<f32>,
}

/// A line that comes under a mill: its number, the sine and cosine of how it stands, and from
/// where to where on it is as high as the mill.
struct Under {
    line: usize,
    way: [f64; 2],
    high: [f64; 2],
}

impl Stands {
    pub(super) fn uncut(shape: Shape, long: f64) -> Stands {
        let round = (std::f64::consts::PI * shape.swept() / APART).ceil().max(8.0) as usize;
        let ways = (0..round).map(|k| (360.0 * k as f64 / round as f64).to_radians().sin_cos().into()).collect();
        Stands { shape, ways, slices: (0..(long / APART).ceil() as usize).map(|_| None).collect(), was: None, met: 0.0 }
    }

    /// Cuts what is under a mill of `radius` that goes straight from place to place, and says the
    /// most it takes at once where that is more than `enough`, and else nothing. The cuts are let
    /// go again by [`Stands::back`], or kept by [`Stands::keep`].
    pub(super) fn tried(&mut self, radius: f64, moves: &[[Pose; 2]], enough: f64) -> f64 {
        self.was.get_or_insert_with(Vec::new);
        self.met = 0.0;
        let mut most = 0.0f64;
        // How far it went on through more than enough, and the most of that.
        let (mut went, mut there) = (0.0, 0.0f64);
        for [from, to] in moves {
            let turn = (to[3] - from[3]).abs();
            let level = (to[0] - from[0]).abs().max((to[1] - from[1]).abs());
            let round = (to[1] - from[1]).abs().max(turn.to_radians() * to[2].max(1.0));
            let long = (to[0] - from[0]).abs();
            let way = if long > round { Way::Along } else if round > 0.0 { Way::Across } else { Way::Down };
            // Straight down it takes all of that at once.
            let count = (level / STEP[0]).max(turn / STEP[1]).ceil().max(1.0);
            // So does a move down that is too little level for that to count.
            let steep = way != Way::Down && to[2] < from[2] && long.max(round) <= NARROW;
            for i in 1..=count as usize {
                let share = i as f64 / count;
                let [takes, down] = self.stamp(radius, [0, 1, 2, 3].map(|k| from[k] + (to[k] - from[k]) * share), way);
                self.met = self.met.max(takes);
                if steep {
                    self.met = self.met.max(down);
                    if down > enough {
                        most = most.max(down);
                    }
                }
                if takes <= enough {
                    (went, there) = (0.0, 0.0);
                    continue;
                }
                (went, there) = (went + long.max(round) / count, there.max(takes));
                if went > NARROW || way == Way::Down {
                    most = most.max(there);
                }
            }
        }
        most
    }

    pub(super) fn keep(&mut self) {
        self.was = None;
    }

    pub(super) fn back(&mut self) {
        for (slice, line, was) in self.was.take().into_iter().flatten().rev() {
            if let Some(slice) = &mut self.slices[slice] {
                slice.out[line] = was.last().map_or(0.0, |last| last[1]);
                slice.lines[line] = was;
            }
        }
    }

    /// How high over the axis the most stands that is under a mill there, far under it where
    /// nothing does, thin or not. The height it is at is of no account.
    pub(super) fn highest(&mut self, radius: f64, [x, y, _, angle]: Pose) -> f64 {
        let under = self.under(radius, [x, y, f64::NEG_INFINITY, angle]);
        let mut top = f64::NEG_INFINITY;
        for (i, off) in self.slices_under(x, radius) {
            let half = (radius * radius - off * off).max(0.0).sqrt();
            let slice = self.slice(i);
            for one in &under {
                // Of a line that points down none stands over the axis.
                if f64::from(slice.out[one.line]) * one.way[1].max(0.0) > top {
                    top = top.max(one.top(&slice.lines[one.line], y, half));
                }
            }
        }
        top
    }

    /// Cuts what is under a mill at one place, and says how high over its tip the most of it stood:
    /// for a mill that goes its way, and for one that comes down.
    fn stamp(&mut self, radius: f64, at: Pose, way: Way) -> [f64; 2] {
        let [x, y, z, _] = at;
        let under = self.under(radius, at);
        if under.is_empty() {
            return [0.0; 2];
        }
        let mut most = [0.0f64; 2];
        for (i, off) in self.slices_under(x, radius) {
            let half = (radius * radius - off * off).max(0.0).sqrt();
            // The same of what is not too thin to count.
            let down = ((radius - NARROW).powi(2) - off * off).max(0.0).sqrt();
            let inside = match way {
                Way::Along => half.min(radius - NARROW),
                Way::Across if off.abs() > radius - NARROW => 0.0,
                Way::Across => half,
                Way::Down => down,
            };
            self.slice(i);
            let (Some(slice), was) = (&mut self.slices[i], &mut self.was) else { continue };
            for one in &under {
                if f64::from(slice.out[one.line]) <= one.high[0] + HAIR {
                    continue;
                }
                let [low, high] = one.between(y, half);
                let lines = &mut slice.lines[one.line];
                if high - low <= HAIR || !lines.iter().any(|[a, b]| f64::from(*b) > low + HAIR && f64::from(*a) < high - HAIR) {
                    continue;
                }
                for (most, half) in most.iter_mut().zip([inside, down]).filter(|(_, half)| *half > 0.0) {
                    *most = most.max(one.top(lines, y, half) - z);
                }
                let (low, high) = (low as f32, high.min(1e6) as f32);
                let left = lines.iter().flat_map(|[a, b]| if *b <= low || *a >= high { [[*a, *b], [0.0; 2]] } else { [[*a, low], [high, *b]] });
                let left: Vec<[f32; 2]> = left.filter(|[a, b]| f64::from(b - a) > HAIR).collect();
                slice.out[one.line] = left.last().map_or(0.0, |last| last[1]);
                let before = std::mem::replace(lines, left);
                if let Some(was) = was {
                    was.push((i, one.line, before));
                }
            }
        }
        most
    }

    /// The lines that may come under a mill, and as high as it is.
    fn under(&self, radius: f64, [_, y, z, angle]: Pose) -> Vec<Under> {
        let (sin, cos) = angle.to_radians().sin_cos();
        let furthest = self.shape.swept() / 2.0;
        let mut out = Vec::new();
        for (line, [s, c]) in self.ways.iter().enumerate() {
            let way = [s * cos - c * sin, c * cos + s * sin];
            // From where on it is as high as the tip; pointing down, to where.
            let high = if way[1] > 1e-9 { [(z / way[1]).max(0.0), f64::INFINITY] } else if z >= 0.0 { continue } else if way[1] < -1e-9 { [0.0, z / way[1]] } else { [0.0, f64::INFINITY] };
            if high[0] >= furthest {
                continue;
            }
            let one = Under { line, way, high };
            let [low, high] = one.between(y, radius);
            if low < high && low < furthest {
                out.push(one);
            }
        }
        out
    }

    /// The slices a mill is over, each with how far beside its middle it is.
    fn slices_under(&self, x: f64, radius: f64) -> Vec<(usize, f64)> {
        let at = |x: f64| (x / APART).clamp(0.0, self.slices.len() as f64) as usize;
        (at(x - radius)..(at(x + radius) + 1).min(self.slices.len())).map(|i| (i, (i as f64 + 0.5) * APART - x)).filter(|(_, off)| off.abs() < radius).collect()
    }

    fn slice(&mut self, at: usize) -> &Slice {
        let (shape, count) = (self.shape, self.ways.len());
        self.slices[at].get_or_insert_with(|| {
            let out: Vec<f32> = (0..count).map(|k| Around::whole(shape, 360.0 * k as f64 / count as f64) + (shape.swept() / 2.0) as f32).collect();
            Slice { lines: out.iter().map(|out| vec![[0.0, *out]]).collect(), out }
        })
    }
}

impl Under {
    /// From where to where on the line it is as high as the mill and within `half` to each side of a
    /// place `y` across the bar.
    fn between(&self, y: f64, half: f64) -> [f64; 2] {
        let sin = self.way[0];
        let side = if sin.abs() > 1e-9 {
            let ends = [(y - half) / sin, (y + half) / sin];
            [ends[0].min(ends[1]), ends[0].max(ends[1])]
        } else if y.abs() < half {
            [0.0, f64::INFINITY]
        } else {
            [f64::INFINITY, 0.0]
        };
        [self.high[0].max(side[0]), self.high[1].min(side[1])]
    }

    /// How high the most of a line's stretches stands there.
    fn top(&self, lines: &[[f32; 2]], y: f64, half: f64) -> f64 {
        let [low, high] = self.between(y, half);
        let up = self.way[1];
        let there = lines.iter().map(|[a, b]| [f64::from(*a).max(low), f64::from(*b).min(high)]).filter(|[a, b]| b - a > HAIR);
        there.map(|[a, b]| (a * up).max(b * up)).fold(f64::NEG_INFINITY, f64::max)
    }
}

#[cfg(test)]
mod tests;
