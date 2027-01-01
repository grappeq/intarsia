//! The file of the step read back and held against the part and against the bar, and not against
//! the heights and the passes it was planned by.

use std::collections::{HashMap, VecDeque};
use std::f64::consts::{PI, TAU};

use super::super::lathe_roughed::moves_of;
use super::super::turning_tasks::Scene;
use super::*;
use crate::around::{Around, RoundMove};
use crate::axis::module_of;
use crate::model::Triangle;
use crate::sim::ToolProfile;
use crate::timeline::{timeline_given, Cache};
use crate::views::Shape;

type Mills = HashMap<u32, ToolProfile>;

/// How far apart the places of the part are, those a move is asked at, and the lines of the bar, mm.
const ALL_OVER: f64 = 0.15;
const APART: f64 = 0.1;
const LINES: f64 = 0.1;
/// Further inside the rim than this material counts as taken, mm.
const RIM: f64 = 0.05;

/// A mill at an instant: its middle over the axis there, its tip so high, the bar so turned.
#[derive(Clone, Copy)]
struct At {
    x: f64,
    low: f64,
    turned: f64,
}

/// What the cuts of a file did.
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Judged {
    /// How far the mill went into the part at the most: up or aside, whichever is less.
    pub(in super::super) into: f64,
    /// The most material a cut took at once.
    pub(in super::super) takes: f64,
}

/// Every place the mills are at in the cuts, one after the other.
fn poses(cuts: &[RoundMove], mut each: impl FnMut(u32, At)) {
    for m in cuts {
        let ([x0, y0, z0], [x1, y1, z1], [a0, a1]) = (m.stroke.from, m.stroke.to, m.stroke.turned);
        assert!(y0.abs() < 1e-9 && y1.abs() < 1e-9, "a mill beside the axis");
        let long = (x1 - x0).hypot(z1 - z0).hypot((a1 - a0).to_radians() * z0.max(z1).max(1.0));
        let count = (long / APART).ceil().max(1.0);
        for i in 1..=count as usize {
            let at = |a: f64, b: f64| a + (b - a) * i as f64 / count;
            each(m.tool, At { x: at(x0, x1), low: at(z0, z1), turned: at(a0, a1) });
        }
    }
}

/// Places all over triangles, by their place along the bar.
fn all_over(part: &[Triangle]) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for t in part {
        let long = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let count = (long(t[0], t[1]).max(long(t[1], t[2])).max(long(t[2], t[0])) / ALL_OVER).ceil().max(1.0) as usize;
        for i in 0..=count {
            for j in 0..=count - i {
                let (u, v) = (i as f64 / count as f64, j as f64 / count as f64);
                out.push([0, 1, 2].map(|k| t[0][k] + (t[1][k] - t[0][k]) * u + (t[2][k] - t[0][k]) * v));
            }
        }
    }
    out.sort_by(|a, b| a[0].total_cmp(&b[0]));
    out
}

/// How far the cuts go into `part`, which lies as it is in the bar.
fn into(cuts: &[RoundMove], mills: &Mills, part: &[Triangle]) -> f64 {
    let places: Vec<[f64; 4]> = all_over(part).into_iter().map(|[x, y, z]| [x, y, z, y.hypot(z)]).collect();
    let mut most = f64::NEG_INFINITY;
    poses(cuts, |tool, at| {
        let mill = &mills[&tool];
        let (sin, cos) = at.turned.to_radians().sin_cos();
        let near = |x: f64| places.partition_point(|p| p[0] < x);
        for [x, y, z, out] in &places[near(at.x - mill.radius)..near(at.x + mill.radius)] {
            let high = y * sin + z * cos - at.low;
            if *out < at.low || high <= most {
                continue;
            }
            let off = (x - at.x).hypot(y * cos - z * sin);
            if let Some(rises) = mill.height(off) {
                most = most.max((high - rises).min(mill.radius_at(high) - off));
            }
        }
    });
    most
}

/// The bar as lines out from its axis, each with the stretches of it that stand.
struct Lines {
    round: usize,
    swept: f64,
    stands: Vec<Vec<[f32; 2]>>,
}

/// The most the cuts take at once of the bar of `scene`, `before` them cut by another file.
fn takes(cuts: &[RoundMove], mills: &Mills, scene: &Scene, before: Option<(Vec<RoundMove>, Mills)>) -> f64 {
    let shape = Shape::of(&scene.p).unwrap();
    let round = (PI * shape.swept() / LINES).ceil() as usize;
    let long = crate::views::size_of(&scene.p)[0];
    let slices = (long / LINES).round() as usize;
    let whole: Vec<f64> = (0..round).map(|k| shape.roof_over(360.0 * k as f64 / round as f64, 0.0, 0.0)).collect();
    let mut stock = Around::uncut(shape, long, LINES);
    let mut cutting = stock.cutting();
    let (cut, with) = before.unwrap_or_default();
    cut.iter().for_each(|m| _ = cutting.cut(&with[&m.tool], &m.stroke));
    drop(cutting);
    let left = |i: usize, k: usize| if cut.is_empty() { f64::INFINITY } else { stock.distance((i as f64 + 0.5) * LINES, 360.0 * k as f64 / round as f64).unwrap() };
    let stands = (0..slices).flat_map(|i| whole.iter().enumerate().map(move |(k, out)| (i, k, *out))).map(|(i, k, out)| vec![[0.0, out.min(left(i, k)) as f32]]).collect();
    let mut lines = Lines { round, swept: shape.swept(), stands };
    let mut most = 0.0f64;
    // What the front of a round or a slanted mill takes before its middle comes is counted: the
    // bar is cut a mill's radius after it.
    let mut behind: VecDeque<(u32, At)> = VecDeque::new();
    poses(cuts, |tool, at| {
        let far = |a: &At, b: &At| (a.x - b.x).hypot((a.turned - b.turned).to_radians() * a.low.max(b.low)).hypot(a.low - b.low);
        let begins = behind.back().is_none_or(|(other, last)| *other != tool || far(last, &at) > 3.0 * APART);
        while behind.front().is_some_and(|(tool, first)| begins || behind.len() as f64 * APART > mills[tool].radius || far(first, &at) > mills[tool].radius) {
            let (tool, first) = behind.pop_front().unwrap();
            lines.cut(&mills[&tool], &first, true);
        }
        most = most.max(lines.cut(&mills[&tool], &at, false));
        behind.push_back((tool, at));
    });
    most
}

impl Lines {
    /// How much stands over a mill's underside at the most, `taken` or left there.
    fn cut(&mut self, mill: &ToolProfile, at: &At, taken: bool) -> f64 {
        let r = mill.radius;
        let mut most = 0.0f64;
        let slices = self.stands.len() / self.round;
        // Lines that lean further than this stay under the tip.
        let leans = if at.low > 0.0 { (at.low / self.swept).min(1.0).acos() } else { PI / 2.0 };
        let row = |angle: f64| (angle / TAU * self.round as f64) as i64;
        let up = at.turned.to_radians();
        let near = row(up - leans) - 1..row(up + leans) + 2;
        let slice = |x: f64| (x / LINES).clamp(0.0, slices as f64) as usize;
        for i in slice(at.x - r)..(slice(at.x + r) + 1).min(slices) {
            let off = (i as f64 + 0.5) * LINES - at.x;
            if off.abs() >= r {
                continue;
            }
            let half = (r * r - off * off).sqrt();
            for k in near.clone() {
                let k = k.rem_euclid(self.round as i64) as usize;
                let way = TAU * k as f64 / self.round as f64 - at.turned.to_radians();
                let (sin, cos) = way.sin_cos();
                let line = &mut self.stands[i * self.round + k];
                if cos <= 0.01 || line.last().is_none_or(|last| f64::from(last[1]) * cos <= at.low) {
                    continue;
                }
                let far = half / sin.abs().max(1e-9);
                let over = |out: f64| out * cos - at.low - mill.height(off.hypot(out * sin).min(r)).unwrap_or(0.0);
                // The underside comes up through the line once or not at all before the rim.
                let top = far.min(f64::from(line[line.len() - 1][1]));
                let Some(within) = (0..=20).map(|s| top * (1.0 - f64::from(s) / 200.0)).find(|out| over(*out) > 0.0) else { continue };
                let (mut low, mut high) = (0.0, within);
                for _ in 0..30 {
                    let half = (low + high) / 2.0;
                    if over(half) > 0.0 { high = half } else { low = half }
                }
                let (from, to) = (high as f32, far as f32);
                let mut left = Vec::with_capacity(line.len());
                for [a, b] in line.iter().copied() {
                    if b <= from || a >= to {
                        left.push([a, b]);
                        continue;
                    }
                    let end = f64::from(b.min(to));
                    if off.hypot(end * sin) < r - RIM || over(end * 0.995) > 0.0 && off.hypot(end * 0.995 * sin) < r - RIM {
                        most = most.max(over(end));
                    }
                    left.extend([[a, from], [to, b]].into_iter().filter(|[a, b]| b - a > 1e-3));
                }
                if taken {
                    *line = left;
                }
            }
        }
        most
    }
}

/// How far out from the axis the bar stands after a file, at a place along it and with the bar at
/// `angle` where that is up.
pub(super) fn stands(scene: &Scene, file: &Built, along: f64, angle: f64) -> f64 {
    let mut stock = Around::uncut(Shape::of(&scene.p).unwrap(), crate::views::size_of(&scene.p)[0], LINES);
    let mut cutting = stock.cutting();
    let mill = |number: u32| ToolProfile::of(&file.program.tools.iter().find(|t| t.number == number).unwrap().tool);
    moves_of(&scene.p, file, module_of(&scene.p).a_sign).iter().filter(|m| !m.rapid).for_each(|m| _ = cutting.cut(&mill(m.tool), &m.stroke));
    drop(cutting);
    stock.distance(along, angle).unwrap()
}

/// How far a file goes into a part alone.
pub(in super::super) fn goes_into(scene: &Scene, file: &Built, part: &[Triangle]) -> f64 {
    let cuts: Vec<RoundMove> = moves_of(&scene.p, file, module_of(&scene.p).a_sign).into_iter().filter(|m| !m.rapid).collect();
    into(&cuts, &file.program.tools.iter().map(|t| (t.number, ToolProfile::of(&t.tool))).collect(), part)
}

/// Judges a file of the bar as it was put in, or as the file `before` it left it.
pub(in super::super) fn judged(scene: &Scene, file: &Built, part: &[Triangle], before: Option<&Built>) -> Judged {
    let read = |file: &Built| -> (Vec<RoundMove>, Mills) {
        let cuts = moves_of(&scene.p, file, module_of(&scene.p).a_sign).into_iter().filter(|m| !m.rapid).collect();
        (cuts, file.program.tools.iter().map(|t| (t.number, ToolProfile::of(&t.tool))).collect())
    };
    let (cuts, mills) = read(file);
    Judged { into: into(&cuts, &mills, part), takes: takes(&cuts, &mills, scene, before.map(read)) }
}

/// The list runs its files over the bar as it is and finds nothing: neither a shank nor a side in material.
pub(in super::super) fn is_sound(scene: &Scene) {
    let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
}
