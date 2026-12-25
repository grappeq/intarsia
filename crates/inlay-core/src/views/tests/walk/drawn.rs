//! Bars cut from several directions, and their cross-sections drawn fine, a
//! slab a cell long at a time, for holding a reader of them against.

use std::collections::HashMap;

use crate::gcode::Segment;
use crate::sim::{simulate_segments, HeightMap};
use crate::views::walk::{walk, Bar, Rectangle, Section, View, SLIVER};

pub fn bar([len, deep, thick]: [f64; 3], cell: f64) -> Bar<Rectangle> {
    Bar { len, cell, section: Rectangle { deep, thick } }
}

/// The view that comes up at `angle`: as it was last cut, or fresh.
pub fn coming(bar: &Bar<impl Section>, views: &[View], angle: f64) -> View {
    views.iter().find(|v| v.angle == angle).cloned().unwrap_or_else(|| bar.fresh(angle))
}

/// A slot `deep` into the face up, from `a` to `b`, as `edge_time.rs` has it.
fn slot(a: [f64; 2], b: [f64; 2], deep: f64) -> Vec<Segment> {
    let feed = |from, to| Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None };
    vec![feed([a[0], a[1], 2.0], [a[0], a[1], -deep]), feed([a[0], a[1], -deep], [b[0], b[1], -deep]), feed([b[0], b[1], -deep], [b[0], b[1], 2.0])]
}

/// The cuts of `edge_time.rs`, over a view `len` by `wide` that starts at
/// `start` across, of a material `high` as it lies: from every other
/// direction the pockets, from the rest the holes. Each direction after the
/// second has them `along` further on.
fn cuts(k: usize, [len, wide, high]: [f64; 3], start: f64) -> Vec<Segment> {
    let along = k.saturating_sub(1) as f64 * 3.0;
    let at = |of: f64, n: f64| (len * (of + 0.5) / n + along).min(len);
    if k % 2 == 0 {
        let pockets = |x: f64| [slot([x, start - 2.0], [x, start + wide * 0.4], high * 0.3), slot([x - 5.0, start + wide * 0.6], [x + 5.0, start + wide * 0.9], high * 0.5)];
        (0..6).flat_map(|n| pockets(at(n as f64, 6.0)).concat()).collect()
    } else {
        let hole = |n: usize| {
            let (x, y) = (at(n as f64, 8.0), start + wide * [0.5, 0.05, 0.95, 0.3][n % 4]);
            slot([x, y], [x + 3.0, y], (high * 0.5).min(60.0))
        };
        (0..8).flat_map(hole).collect()
    }
}

pub fn cut(map: &mut HeightMap, k: usize, high: f64) {
    let tools = HashMap::from([(1, crate::tools::fixtures::end_mill())]);
    let segments = cuts(k, [map.nx as f64 * map.cell, map.ny as f64 * map.cell, high], map.start[1]);
    simulate_segments(map, &segments, &tools, high);
}

/// The views of a bar cut from `angles` in turn as a list would hold them,
/// each lowered by the ones before it came up; and each with its own cuts
/// alone, which is what is truly gone.
pub fn cut_from(bar: &Bar<Rectangle>, angles: &[f64]) -> (Vec<View>, Vec<View>) {
    let (mut held, mut own) = (Vec::new(), Vec::new());
    for (k, &angle) in angles.iter().enumerate() {
        let high = 2.0 * bar.section.half(angle)[1];
        let mut alone = bar.fresh(angle);
        let mut up = alone.clone();
        walk(bar, &held, &mut up);
        cut(&mut up.map, k, high);
        cut(&mut alone.map, k, high);
        held.push(up);
        own.push(alone);
    }
    (held, own)
}

/// Numbers that look random and are the same every run.
pub struct Dice(pub u64);

impl Dice {
    pub fn throw(&mut self, from: f64, to: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        from + (to - from) * (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A bar 60 by 48 cells across with another section at each cell along X,
/// each cut from every one of `angles` by one to three pockets, floors flat
/// and sloped, 3 to 20 cells wide and 2 to 30 deep.
pub fn sections(n: usize, angles: &[f64]) -> (Bar<Rectangle>, Vec<View>) {
    const CELL: f64 = 0.37;
    let bar = bar([n as f64 * CELL, 60.0 * CELL, 48.0 * CELL], CELL);
    let views = pocketed(&bar, angles, &mut Dice(0x9E37_79B9_7F4A_7C15));
    (bar, views)
}

/// Views of `bar` from `angles`, cut by the pockets of [`sections`].
pub fn pocketed(bar: &Bar<impl Section>, angles: &[f64], dice: &mut Dice) -> Vec<View> {
    let mut views: Vec<View> = angles.iter().map(|&angle| bar.fresh(angle)).collect();
    for map in views.iter_mut().map(|v| &mut v.map) {
        for x in 0..map.nx {
            for _ in 0..dice.throw(1.0, 4.0) as usize {
                let (wide, deep) = (dice.throw(3.0, 20.0), dice.throw(2.0, 30.0));
                let from = dice.throw(-wide / 2.0, map.ny as f64 - wide / 2.0);
                let slope = if dice.throw(0.0, 1.0) < 0.5 { 0.0 } else { dice.throw(-1.5, 1.5) };
                for j in 0..map.ny {
                    let into = j as f64 + 0.5 - from;
                    if (0.0..wide).contains(&into) {
                        let z = &mut map.z[j * map.nx + x];
                        *z = z.min((-(deep + slope * (into - wide / 2.0)).max(0.0) * bar.cell) as f32);
                    }
                }
            }
        }
    }
    views
}

/// Where a point of the bar as it first lay is seen at `angle`.
pub fn seen(angle: f64, [y, z]: [f64; 2]) -> [f64; 2] {
    let (s, c) = angle.to_radians().sin_cos();
    [y * c - z * s, y * s + z * c]
}

/// The material that views of a bar leave, each view's cuts as it holds them,
/// with nothing rounded between views.
pub struct Material<'a, S> {
    bar: &'a Bar<S>,
    half: [f64; 2],
    /// Each view with the cosine and sine of its angle and its height.
    cuts: Vec<(&'a View, [f64; 2], f64)>,
}

impl<'a, S: Section> Material<'a, S> {
    pub fn of(bar: &'a Bar<S>, cuts: &'a [View]) -> Self {
        let cut = |view: &'a View| {
            let (s, c) = view.angle.to_radians().sin_cos();
            (view, [c, s], bar.section.half(view.angle)[1])
        };
        Material { bar, half: bar.section.half(0.0), cuts: cuts.iter().map(cut).collect() }
    }

    /// Whether it holds the point `[y, z]` of the bar as it first lay, itself
    /// and what lies within two slivers of it.
    pub fn stands(&self, [y, z]: [f64; 2], x: usize) -> bool {
        let near = 2.0 * SLIVER;
        let [a, b] = self.half;
        // A rectangle ends at its sides, a round one as far out as it reaches
        // the way the point lies.
        let inside = y.abs() + near <= a && z.abs() + near <= b && {
            let out = y.hypot(z) + near;
            out <= a.min(b) || out <= self.bar.section.half(y.atan2(z).to_degrees())[1]
        };
        inside
            && self.cuts.iter().all(|&(view, [c, s], high)| {
                let (u, v) = (y * c - z * s, y * s + z * c + near - high);
                [u - near, u + near].into_iter().all(|u| {
                    let j = ((u - view.map.start[1]) / view.map.cell).floor();
                    j < 0.0 || j >= view.map.ny as f64 || v <= f64::from(view.map.z[j as usize * view.map.nx + x])
                })
            })
    }
}

/// What a view read says against the material drawn on points `fine` to a
/// cell each way.
#[derive(Default)]
pub struct Held {
    /// Points of material above what the view says: less than stands.
    pub less: usize,
    /// How many points of material were looked at.
    pub points: usize,
    /// For points along the top the view says, `fine` to a cell, how far the
    /// nearest material lies, in cells: where the height is the view's own,
    /// and where it is read from the others.
    pub own: Vec<f64>,
    pub read: Vec<f64>,
    /// How many of those points have material by them too thin for the points
    /// drawn, found by looking closer.
    pub thin: usize,
}

/// The distance the first `of` of all of `off`, sorted, lie within.
pub fn within(off: &[f64], of: f64) -> f64 {
    off.get(((off.len() as f64 * of) as usize).min(off.len().saturating_sub(1))).copied().unwrap_or(0.0)
}

/// How far material is looked for, cells.
pub const FAR: usize = 8;

/// The distance, in cells, from the point `[u, v]` seen at `angle` to the
/// nearest material within a cell to each side and one and a half below,
/// looked for ever closer: a wall may be thinner than the points of [`hold`]
/// lie apart.
fn closer(material: &Material<impl Section>, angle: f64, [u, v]: [f64; 2], x: usize) -> Option<f64> {
    [64, 256, 1024].into_iter().find_map(|fine| {
        let far = |a: i32| (f64::from(a) + 0.5) / f64::from(fine);
        let points = (0..fine * 3 / 2).flat_map(|k| (-fine..fine).map(move |i| [far(i), -far(k)]));
        let cell = material.bar.cell;
        points.filter(|[a, b]| material.stands(seen(-angle, [u + a * cell, v + b * cell]), x)).map(|[a, b]| a.hypot(b)).min_by(f64::total_cmp)
    })
}

/// Holds the view `said`, which was `before` until it was read, against the
/// material `cuts` leave, slab by slab; how far off it lies only where it is
/// to `measure` that. The distances come sorted.
pub fn hold(bar: &Bar<impl Section>, cuts: &[View], before: &View, said: &View, fine: usize, measure: bool) -> Held {
    let map = &said.map;
    let half = bar.section.half(said.angle);
    let high = half[1];
    let step = bar.cell / fine as f64;
    let (w, h) = (map.ny * fine, (2.0 * high / step).ceil() as usize);
    let place = |i: usize, k: usize| [map.start[1] + (i as f64 + 0.5) * step, high - (k as f64 + 0.5) * step];
    let far = (FAR * fine) as i64;
    let mut round: Vec<(i64, i64)> = if measure { (-far..=far).flat_map(|a| (-far..=far).map(move |b| (a, b))).collect() } else { Vec::new() };
    round.sort_by_key(|(a, b)| a * a + b * b);
    let material = Material::of(bar, cuts);
    let mut out = Held::default();
    for x in 0..map.nx {
        let there: Vec<bool> = (0..w * h).map(|at| material.stands(seen(-said.angle, place(at % w, at / w)), x)).collect();
        for i in 0..w {
            let at = i / fine * map.nx + x;
            let top = f64::from(map.z[at]) + high;
            for k in 0..h {
                let [_, v] = place(i, k);
                out.points += usize::from(there[k * w + i]);
                out.less += usize::from(there[k * w + i] && v > top);
            }
            let [u, _] = place(i, 0);
            if !measure || top <= -high + SLIVER || u.abs() > half[0] {
                continue;
            }
            // From the top of the column to the nearest point of material.
            let k = ((high - top) / step - 0.5).round() as i64;
            let near = round.iter().find(|(a, b)| {
                let (i, k) = (i as i64 + a, k + b);
                i >= 0 && k >= 0 && i < w as i64 && k < h as i64 && there[k as usize * w + i as usize]
            });
            let mut off = near.map_or(FAR as f64, |(a, b)| ((a * a + b * b) as f64).sqrt() / fine as f64);
            if off > 2.0 {
                if let Some(nearer) = closer(&material, said.angle, [u, top], x) {
                    off = nearer;
                    out.thin += 1;
                }
            }
            if map.z[at] < before.map.z[at] - SLIVER as f32 {
                out.read.push(off);
            } else {
                out.own.push(off);
            }
        }
    }
    out.own.sort_by(f64::total_cmp);
    out.read.sort_by(f64::total_cmp);
    out
}

/// The directions of the table of distances of the plan ("Measured"), each
/// with the angle the bar is then read at.
pub fn cases() -> Vec<(String, Vec<f64>, f64)> {
    let mut cases = Vec::new();
    for off in [30.0, 45.0, 60.0, 90.0] {
        cases.push((format!("cut at 0 alone, read at {off}"), vec![0.0], off));
        cases.push((format!("cut at 0, {off} and {}, read at 0", 360.0 - off), vec![0.0, off, 360.0 - off], 0.0));
    }
    for up in [30.0, 45.0, 60.0] {
        cases.push((format!("cut at 0 and 90, read at {up}"), vec![0.0, 90.0], up));
    }
    cases
}
