//! How low the tip of a flat mill may come over a part whose bar is turned to an angle, or
//! anywhere in a range of angles.
//!
//! - **At an angle** it is the highest place of the part under the mill's disc, exactly: over a
//!   triangle that is at a corner under the disc, where an edge comes in or goes out under it,
//!   or inside the triangle at the disc's own furthest place up its slope. What only touches the
//!   disc's rim counts as under it: a mill is to stand off a wall by a little.
//! - **Over a range of angles** it is worked out at both ends of it, each for all that comes
//!   under the disc at any angle between. Between the two a place of the part goes round the
//!   axis, and no higher than where the two heights, as level planes on the turned bar, meet
//!   ([`between`]). So it is never under the height at any angle of the range; as the range
//!   shrinks it comes down to it, over a cylinder and over a flat by the square of the range.
//! - **The triangles are kept in boxes within boxes**, as the bar first lies, which serve every
//!   angle: a box that is nowhere under the disc, or no higher than what is found, is not
//!   opened.

use super::Turned;
use crate::geom::length;
use crate::holes::{cross, norm};
use crate::model::Triangle;
use crate::toolpath::P3;

/// How much wider than it is the disc is taken, and a triangle, mm: more than the numbers are
/// rounded by.
pub(super) const TOUCH: f64 = 1e-6;
/// The most triangles a box is not divided for.
const FEW: usize = 4;
/// The widest range of angles taken at once, degrees: a wider one is taken in parts.
const AT_ONCE: f64 = 5.0;
/// A triangle whose normal lies nearer to level than this, by its share of it, is asked for
/// its edges alone.
const UPRIGHT: f64 = 1e-12;

/// Where a flat mill stands over the bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// Where its middle is along the bar: anywhere from the one place to the other.
    pub along: [f64; 2],
    pub across: f64,
    pub radius: f64,
}

impl Stand {
    /// With its middle at one place.
    pub fn at(along: f64, across: f64, radius: f64) -> Stand {
        Stand { along: [along; 2], across, radius }
    }

    /// With its middle anywhere on a line along the bar: for a move from one end of it to the
    /// other.
    pub fn over(along: [f64; 2], across: f64, radius: f64) -> Stand {
        Stand { along: [along[0].min(along[1]), along[0].max(along[1])], across, radius }
    }
}

/// All of a part, for how low the tip of a mill may come over it.
#[derive(Debug, Clone)]
pub struct Tip {
    /// In the order of the boxes.
    pub(super) triangles: Vec<Triangle>,
    pub(super) boxes: Vec<Within>,
}

/// A box round some triangles: its corners, and either the triangles or the first of the two
/// boxes in it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Within {
    pub(super) low: P3,
    pub(super) high: P3,
    pub(super) first: usize,
    /// 0 of a box with boxes in it: `first` is the second of them, and the first comes right
    /// after this one.
    pub(super) count: usize,
}

/// What lies under a mill, seen from above with the bar turned: a rectangle and all that is
/// within a radius of it.
#[derive(Debug, Clone, Copy)]
struct Under {
    x: [f64; 2],
    y: [f64; 2],
    radius: f64,
}

/// How the bar turns on from an angle: by so much, given by its sine and by 1 less its cosine,
/// one way or the other.
#[derive(Debug, Clone, Copy)]
struct On {
    sin: f64,
    less: f64,
    up: bool,
    /// The same turn in radians, and how far across the bar the mill goes, evenly, from the
    /// lower angle to the higher.
    wide: f64,
    goes: f64,
}

impl On {
    const STILL: On = On { sin: 0.0, less: 0.0, up: true, wide: 0.0, goes: 0.0 };

    /// How far to the front and how far to the back of where it is a place must be looked for,
    /// that is anywhere in `y` and `z`, to have all that comes under the mill as the bar turns.
    fn beside(self, y: [f64; 2], z: [f64; 2]) -> [f64; 2] {
        if self.sin == 0.0 {
            return [0.0; 2];
        }
        if self.goes != 0.0 {
            // As seen from the mill: so far a place goes to the front by the turn, less what a
            // sine is less than its angle, and so far the mill goes to the back.
            let on = |z: f64| z * self.wide + self.goes;
            let (most, least) = (on(z[1]).max(0.0), (-on(z[0])).max(0.0));
            let less = y[0].abs().max(y[1].abs()) * self.less + z[0].abs().max(z[1].abs()) * self.wide.powi(3) / 6.0;
            return if self.up { [least + less, most + less] } else { [most + less, least + less] };
        }
        // Turned on, a place above the axis goes to the front, and one under it to the back.
        let to_the_front = if self.up { z[1] } else { -z[0] }.max(0.0) * self.sin;
        let to_the_back = if self.up { -z[0] } else { z[1] }.max(0.0) * self.sin;
        let less = y[0].abs().max(y[1].abs()) * self.less;
        [to_the_back + less, to_the_front + less]
    }
}

impl Tip {
    /// Over all the `triangles` of a part, those that stand upright too: turned, they do not.
    pub fn new(triangles: &[Triangle]) -> Tip {
        let mut order: Vec<usize> = (0..triangles.len()).filter(|&i| triangles[i].iter().flatten().all(|v| v.is_finite())).collect();
        let mut boxes = Vec::new();
        if !order.is_empty() {
            divide(triangles, &mut order, 0, &mut boxes);
        }
        Tip { triangles: order.into_iter().map(|i| triangles[i]).collect(), boxes }
    }

    /// Where along the bar the part begins; 0 with none.
    pub fn low_end(&self) -> f64 {
        self.boxes.first().map_or(0.0, |all| all.low[0])
    }

    /// The least height over the axis the mill's tip may have where it stands, with the bar
    /// turned to `angle`. None where nothing of the part is under it.
    pub fn height(&self, angle: f64, stand: Stand) -> Option<f64> {
        self.highest(Turned::to(angle), stand, On::STILL)
    }

    /// The same where it is no more than `most`, and else any height over that: found sooner,
    /// for one that only asks whether the mill comes so low.
    pub(super) fn height_up_to(&self, angle: f64, stand: Stand, most: f64) -> Option<f64> {
        self.highest_under(Turned::to(angle), Under::the(stand), On::STILL, most)
    }

    /// A height under which the tip is not to be where it stands while the bar turns from one
    /// of `angles` to the other: never under [`Tip::height`] at any angle between. None where
    /// nothing of the part comes under it.
    pub fn height_through(&self, angles: [f64; 2], stand: Stand) -> Option<f64> {
        let (from, to) = (angles[0].min(angles[1]), angles[0].max(angles[1]));
        let parts = ((to - from) / AT_ONCE).ceil().clamp(1.0, 1e6);
        let at = |i: f64| from + (to - from) * i / parts;
        (0..parts as usize).filter_map(|i| self.through([at(i as f64), at(i as f64 + 1.0)], stand)).reduce(f64::max)
    }

    fn through(&self, [from, to]: [f64; 2], stand: Stand) -> Option<f64> {
        let wide = (to - from).to_radians();
        let half = (wide / 2.0).sin();
        let on = |up: bool| On { sin: wide.sin(), less: 2.0 * half * half, up, wide, goes: 0.0 };
        let first = self.highest(Turned::to(from), stand, on(true))?;
        let last = self.highest(Turned::to(to), stand, on(false))?;
        Some(between([first, last], wide / 2.0))
    }

    /// The heights the tip may have at the two ends of a straight move, so that it is nowhere
    /// under [`Tip::height`] on the way: the bar turns evenly from one of `angles` to the other,
    /// the higher, by [`AT_ONCE`] at the most, while the mill's middle goes evenly from one place
    /// `across` the bar to the other, and stays anywhere in `along`. None where nothing of the
    /// part comes under it.
    ///
    /// What comes under it is under a level plane at each end, both fixed to the bar. Turned to
    /// an angle between, no place under both is higher than a wave through the two heights, and
    /// the straight line is lifted by the most that wave stands over the line between them.
    pub fn height_turning(&self, angles: [f64; 2], across: [f64; 2], along: [f64; 2], radius: f64) -> Option<[f64; 2]> {
        let wide = (angles[1] - angles[0]).to_radians();
        let half = (wide / 2.0).sin();
        let on = |up: bool| On { sin: wide.sin(), less: 2.0 * half * half, up, wide, goes: across[1] - across[0] };
        let at = |k: usize| self.highest(Turned::to(angles[k]), Stand { along, across: across[k], radius }, on(k == 0));
        let ends = match (at(0), at(1)) {
            (Some(first), Some(last)) => [first, last],
            (None, None) => return None,
            // What just touches the rim, by the rounding of a number: as high as it can get.
            (Some(one), None) | (None, Some(one)) => [one + (across[0].abs().max(across[1].abs()) + radius + 1.0) * wide.sin(); 2],
        };
        let lift = between(ends, wide / 2.0).max(0.0) * wide * wide / 8.0 * 1.0001;
        Some(ends.map(|height| height + lift))
    }

    /// The least height the tip may have with the mill's middle anywhere in `along` and
    /// `across`, the bar turned to `angle`. None where nothing of the part is under it.
    pub fn height_over(&self, angle: f64, along: [f64; 2], across: [f64; 2], radius: f64) -> Option<f64> {
        self.highest_under(Turned::to(angle), Under { x: along, y: across, radius: radius + TOUCH }, On::STILL, f64::INFINITY)
    }

    /// The highest place, with the bar `turned`, of all that is under the mill, or comes under
    /// it while the bar goes `on`.
    fn highest(&self, turned: Turned, stand: Stand, on: On) -> Option<f64> {
        self.highest_under(turned, Under::the(stand), on, f64::INFINITY)
    }

    /// No longer looked for once one is over `most`.
    fn highest_under(&self, turned: Turned, under: Under, on: On, most: f64) -> Option<f64> {
        if self.boxes.is_empty() {
            return None;
        }
        // How high a box reaches, where it is under the mill.
        let reaches = |at: usize| {
            let Within { low, high, .. } = self.boxes[at];
            let r = under.radius;
            if high[0] < under.x[0] - r || low[0] > under.x[1] + r {
                return None;
            }
            let middle = turned.of([0.0, (low[1] + high[1]) / 2.0, (low[2] + high[2]) / 2.0]);
            let half = [(high[1] - low[1]) / 2.0, (high[2] - low[2]) / 2.0];
            let across = half[0] * turned.cos.abs() + half[1] * turned.sin.abs() + TOUCH;
            let up = half[0] * turned.sin.abs() + half[1] * turned.cos.abs() + TOUCH;
            let (y, z) = ([middle[1] - across, middle[1] + across], [middle[2] - up, middle[2] + up]);
            let [back, front] = on.beside(y, z);
            (y[1] >= under.y[0] - back - r && y[0] <= under.y[1] + front + r).then_some(z[1])
        };
        let mut best: Option<f64> = None;
        let mut open: Vec<(usize, f64)> = reaches(0).map(|z| (0, z)).into_iter().collect();
        while let Some((at, high)) = open.pop() {
            if best.is_some_and(|best| best > most) {
                break;
            }
            if best.is_some_and(|best| high <= best) {
                continue;
            }
            let Within { first, count, .. } = self.boxes[at];
            if count == 0 {
                let mut two = [at + 1, first].map(|child| reaches(child).map(|z| (child, z)));
                // The higher of the two is opened first.
                if two[0].map_or(f64::NEG_INFINITY, |a| a.1) > two[1].map_or(f64::NEG_INFINITY, |b| b.1) {
                    two.swap(0, 1);
                }
                open.extend(two.into_iter().flatten());
                continue;
            }
            for t in &self.triangles[first..first + count] {
                let t = t.map(|p| turned.of(p));
                let range = |k: usize| [t[0][k].min(t[1][k]).min(t[2][k]), t[0][k].max(t[1][k]).max(t[2][k])];
                let z = range(2);
                if best.is_some_and(|best| z[1] <= best) {
                    continue;
                }
                // What of it is off the mill's sides along the bar never comes under it.
                let [y, up] = if on.sin == 0.0 { [range(1), z] } else {
                    let window = [under.x[0] - under.radius, under.x[1] + under.radius];
                    let Some(ranges) = between_sides(&t, window) else { continue };
                    ranges
                };
                let [back, front] = on.beside(y, up);
                let here = Under { y: [under.y[0] - back, under.y[1] + front], ..under };
                if let Some(height) = here.highest_of(&t) {
                    best = Some(best.map_or(height, |best| best.max(height)));
                }
            }
        }
        best
    }

    /// The triangles that come within `by` of a place of the bar as it first lies, by the
    /// boxes round them.
    pub(super) fn near(&self, p: P3, by: f64) -> Vec<&Triangle> {
        let apart = |low: P3, high: P3| (0..3).any(|k| low[k] > p[k] + by || high[k] < p[k] - by);
        let mut out = Vec::new();
        let mut open: Vec<usize> = if self.boxes.is_empty() { Vec::new() } else { vec![0] };
        while let Some(at) = open.pop() {
            let Within { low, high, first, count } = self.boxes[at];
            if apart(low, high) {
                continue;
            }
            if count == 0 {
                open.extend([first, at + 1]);
            } else {
                let there = |t: &&Triangle| {
                    let (low, high) = round(std::iter::once(*t));
                    !apart(low, high)
                };
                out.extend(self.triangles[first..first + count].iter().filter(there));
            }
        }
        out
    }
}

/// The box round some triangles.
fn round<'a>(triangles: impl Iterator<Item = &'a Triangle>) -> (P3, P3) {
    triangles.flatten().fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(low, high), p| ([0, 1, 2].map(|k| low[k].min(p[k])), [0, 1, 2].map(|k| high[k].max(p[k]))))
}

/// Puts the triangles of `order`, `before` of them there already, in boxes: halved across the
/// way their middles are spread the most.
fn divide(all: &[Triangle], order: &mut [usize], before: usize, boxes: &mut Vec<Within>) {
    let (low, high) = round(order.iter().map(|&i| &all[i]));
    let at = boxes.len();
    boxes.push(Within { low, high, first: before, count: order.len() });
    if order.len() <= FEW {
        return;
    }
    let middle = |i: usize, k: usize| all[i][0][k] + all[i][1][k] + all[i][2][k];
    let spread = |k: usize| {
        let (low, high) = order.iter().map(|&i| middle(i, k)).fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| (low.min(v), high.max(v)));
        high - low
    };
    let wide = [0, 1, 2].map(spread);
    let widest = (1..3).fold(0, |widest, k| if wide[k] > wide[widest] { k } else { widest });
    let half = order.len() / 2;
    order.select_nth_unstable_by(half, |&a, &b| middle(a, widest).total_cmp(&middle(b, widest)).then(a.cmp(&b)));
    let (one, other) = order.split_at_mut(half);
    divide(all, one, before, boxes);
    let second = boxes.len();
    divide(all, other, before + half, boxes);
    (boxes[at].first, boxes[at].count) = (second, 0);
}

/// The most that a place can stand at while the bar turns, whose height is at the most that of
/// `ends` at the two ends of it, `half` to each side, radians. Each height is a level plane as
/// the bar lies at that end, fixed to the bar: no place is over either, so none gets higher
/// than where the two meet, as far as that comes to be up.
fn between([first, last]: [f64; 2], half: f64) -> f64 {
    let ends = first.max(last);
    let (sin, cos) = half.sin_cos();
    if sin <= 0.0 {
        return ends;
    }
    let (up, across) = ((first + last) / (2.0 * cos), (last - first) / (2.0 * sin));
    if across.atan2(up).abs() <= half { ends.max(length(up, across)) } else { ends }
}

/// How far across the bar and up what of a triangle is in a stretch along it goes. None where
/// it is out of that.
fn between_sides(t: &Triangle, [low, high]: [f64; 2]) -> Option<[[f64; 2]; 2]> {
    let mut out = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    let mut take = |y: f64, z: f64| {
        for (range, v) in out.iter_mut().zip([y, z]) {
            *range = [range[0].min(v - TOUCH), range[1].max(v + TOUCH)];
        }
    };
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        if (low..=high).contains(&a[0]) {
            take(a[1], a[2]);
        }
        for x in [low, high] {
            if (a[0] < x) != (b[0] < x) {
                let share = (x - a[0]) / (b[0] - a[0]);
                take(a[1] + (b[1] - a[1]) * share, a[2] + (b[2] - a[2]) * share);
            }
        }
    }
    (out[0][0] <= out[0][1]).then_some(out)
}

impl Under {
    fn the(stand: Stand) -> Under {
        Under { x: stand.along, y: [stand.across; 2], radius: stand.radius + TOUCH }
    }

    /// The highest place of a triangle that is under the mill.
    fn highest_of(&self, t: &Triangle) -> Option<f64> {
        let mut best: Option<f64> = None;
        let mut take = |z: f64| best = Some(best.map_or(z, |best: f64| best.max(z)));
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if let Some([from, to]) = self.along(a, b) {
                for s in [from, to] {
                    // Its ends to the bit.
                    take(if s <= 0.0 { a[2] } else if s >= 1.0 { b[2] } else { a[2] + (b[2] - a[2]) * s });
                }
            }
        }
        let to = |p: P3| [p[0] - t[0][0], p[1] - t[0][1], p[2] - t[0][2]];
        let n = cross(to(t[1]), to(t[2]));
        if n[2].abs() > UPRIGHT * norm(n) {
            let slope = [-n[0] / n[2], -n[1] / n[2]];
            let steep = length(slope[0], slope[1]);
            let furthest = |k: usize, [low, high]: [f64; 2]| (if slope[k] > 0.0 { high } else { low }) + if steep > 0.0 { self.radius * slope[k] / steep } else { 0.0 };
            let p = [furthest(0, self.x), furthest(1, self.y)];
            if holds(t, p, n[2] > 0.0) {
                let top = t[0][2].max(t[1][2]).max(t[2][2]);
                take((t[0][2] + slope[0] * (p[0] - t[0][0]) + slope[1] * (p[1] - t[0][1])).min(top));
            }
        }
        best
    }

    /// From where to where, as shares of it, a straight edge is under the mill. All that is
    /// under it has no dent, so it is one stretch.
    fn along(&self, a: P3, b: P3) -> Option<[f64; 2]> {
        let ([x0, x1], [y0, y1], r) = (self.x, self.y, self.radius);
        if a[0].max(b[0]) < x0 - r || a[0].min(b[0]) > x1 + r || a[1].max(b[1]) < y0 - r || a[1].min(b[1]) > y1 + r {
            return None;
        }
        let mut all: Option<[f64; 2]> = None;
        let mut take = |one: Option<[f64; 2]>| {
            if let Some([from, to]) = one {
                all = Some(all.map_or([from, to], |[low, high]| [low.min(from), high.max(to)]));
            }
        };
        let (wide, deep) = (x1 > x0, y1 > y0);
        if deep {
            take(in_the_box(a, b, [x0 - r, x1 + r], [y0, y1]));
        }
        if wide {
            take(in_the_box(a, b, [x0, x1], [y0 - r, y1 + r]));
        }
        for x in &[x0, x1][..1 + usize::from(wide)] {
            for y in &[y0, y1][..1 + usize::from(deep)] {
                take(in_the_disc(a, b, [*x, *y], r));
            }
        }
        all
    }
}

fn in_the_box(a: P3, b: P3, x: [f64; 2], y: [f64; 2]) -> Option<[f64; 2]> {
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (k, [low, high]) in [x, y].into_iter().enumerate() {
        let way = b[k] - a[k];
        if way == 0.0 {
            if a[k] < low || a[k] > high {
                return None;
            }
            continue;
        }
        let (s, e) = ((low - a[k]) / way, (high - a[k]) / way);
        (from, to) = (from.max(s.min(e)), to.min(s.max(e)));
    }
    (from <= to).then_some([from, to])
}

fn in_the_disc(a: P3, b: P3, middle: [f64; 2], radius: f64) -> Option<[f64; 2]> {
    let (off, way) = ([a[0] - middle[0], a[1] - middle[1]], [b[0] - a[0], b[1] - a[1]]);
    let long = length(way[0], way[1]);
    let whole = || (length(off[0], off[1]) <= radius).then_some([0.0, 1.0]);
    if long < 1e-12 {
        return whole();
    }
    let unit = way.map(|v| v / long);
    // How far on along the edge it is nearest the middle, and how near.
    let nearest = -(off[0] * unit[0] + off[1] * unit[1]);
    let beside = off[0] * unit[1] - off[1] * unit[0];
    let half = (radius - beside.abs()) * (radius + beside.abs());
    if half < 0.0 {
        return None;
    }
    let half = half.sqrt();
    let (from, to) = (((nearest - half) / long).max(0.0), ((nearest + half) / long).min(1.0));
    (from <= to).then_some([from, to])
}

/// Whether a triangle, seen from above and wound to the left or not, holds a place, or comes
/// within [`TOUCH`] of it.
fn holds(t: &Triangle, p: [f64; 2], to_the_left: bool) -> bool {
    (0..3).all(|k| {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        let way = [b[0] - a[0], b[1] - a[1]];
        let side = way[0] * (p[1] - a[1]) - way[1] * (p[0] - a[0]);
        (if to_the_left { side } else { -side }) >= -TOUCH * length(way[0], way[1])
    })
}
