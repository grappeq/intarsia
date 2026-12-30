//! What a pocket down to the part held to sloped or curved faces leaves
//! over a face past the stairs of its own levels, said as a warning.
//!
//! Its levels follow the tools' stepdowns, and the stepdown is the user's
//! to set: a face shallower than the stepdown gets no level between its
//! top and its foot, and is left whole. Where the room beside a face is
//! too narrow for the tool at a level, the material over it there is left
//! higher than a level; where the tool never comes beside a face at all,
//! the face is left whole whatever the stepdown. Stairs at most a level
//! high are what every pocket held to a slope leaves, and are not told of;
//! and neither is what a round tool leaves in a square corner, as every
//! pocket does. In a corner sharper than that it leaves more, which is told
//! of as left in the face's sharp corners.

use crate::geom::length;
use super::*;

/// A sloped or curved face a pocket down to the part is held to, as what is
/// left over it is measured.
pub(super) struct Slope {
    /// Its shape's id.
    pub(super) id: u32,
    /// The face seen from above, as placed in the stock.
    pub(super) region: Vec<Region>,
    /// The depth of its highest point, mm below the stock's top.
    pub(super) top: f64,
    /// The depth of its lowest point, mm below the stock's top.
    pub(super) foot: f64,
}

/// One end mill of the step as it went over one part: its stepdown, and at
/// each of its levels what it swept.
pub(super) struct Went<'a> {
    pub(super) tool: &'a Tool,
    pub(super) stepdown: f64,
    /// The step sets the stepdown itself, not the tool's row.
    pub(super) own: bool,
    pub(super) depths: &'a [f64],
    pub(super) swept: &'a [Vec<Region>],
}

/// Less material than this over a face is not told of, mm; and an area
/// left that this drawn in leaves nothing of is none.
const SPARE: f64 = 0.05;

/// How far from what a round tool swept, for each mm of its radius, it
/// leaves material in a square corner: from the corner to the arc it
/// sweeps there, √2 - 1 of it.
const CORNER: f64 = 0.42;

/// The warnings for the faces `slopes` of one part, cut in `levels` by the
/// tools `went` as they went, where the stock showed `already` cut down to
/// each depth and stood as `stock` before the step: one for each face left
/// whole because it is shallower than the stepdown, naming the smaller
/// stepdown and where it is set; one for each face over which a level
/// leaves material where the room beside it is too narrow for the tool, or
/// that no level comes beside, naming a narrower end mill; one for each
/// face over which material is left only in the levels' corners sharper
/// than a right angle, saying so. Each says how high the material left
/// stands.
pub(super) fn left_over(
    slopes: &[Slope],
    levels: &mut crate::levels::Levels,
    went: &[Went],
    already: &[(f64, &[Region])],
    stock: Option<&HeightMap>,
) -> Vec<String> {
    let used: Vec<&Went> = went.iter().filter(|w| w.swept.iter().any(|r| !r.is_empty())).collect();
    let Some(smallest) = used.iter().map(|w| w.tool).min_by(|a, b| a.diameter.total_cmp(&b.diameter)) else {
        return Vec::new();
    };
    let allowance = levels.clearing().allowance();
    let start = levels.clearing().start;
    // Every level of every tool, shallowest first, with what was swept at
    // it and what is cleared at it, swept or gone there or deeper.
    let mut all: Vec<f64> = went.iter().flat_map(|w| w.depths.iter().copied()).collect();
    all.sort_by(f64::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let at = |d: f64, e: f64| (d - e).abs() < 1e-6;
    let mut cleared: Vec<Vec<Region>> = vec![Vec::new(); all.len()];
    let mut below: Vec<Region> = Vec::new();
    for (i, &d) in all.iter().enumerate().rev() {
        let mut here: Vec<Region> = std::mem::take(&mut below);
        for w in went {
            for (&e, swept) in w.depths.iter().zip(w.swept) {
                if at(d, e) {
                    here.extend(swept.iter().cloned());
                }
            }
        }
        for (e, gone) in already {
            if at(d, *e) {
                here.extend(gone.iter().cloned());
            }
        }
        below = if here.is_empty() { here } else { union(&here) };
        cleared[i] = below.clone();
    }
    // What a round tool leaves in a corner beside what it cleared is not
    // counted as left.
    let corner = CORNER * smallest.diameter / 2.0 + SPARE;
    // Worked out only for the levels asked of.
    let mut reached: Vec<Option<Vec<Region>>> = vec![None; all.len()];
    let mut reach = |i: usize| -> Vec<Region> {
        reached[i]
            .get_or_insert_with(|| if cleared[i].is_empty() { Vec::new() } else { offset(&cleared[i], corner) })
            .clone()
    };
    let less = |a: &[Region], b: &[Region]| -> Vec<Region> {
        if b.is_empty() {
            a.to_vec()
        } else {
            a.iter().flat_map(|r| difference(r, b)).collect()
        }
    };
    let something = |r: &[Region]| total_area(r) > SLIVER_AREA && !offset(r, -SPARE).is_empty();
    // The depth the stock stood at over `region` before the step, where it
    // is known and deeper than `depth`.
    let stood = |region: &[Region], depth: f64| -> f64 {
        stock.and_then(|map| crate::ops::rest::highest(map, region)).map_or(depth, |top| depth.max(-top))
    };
    let mut out = Vec::new();
    for slope in slopes {
        let top = (slope.top - allowance).max(start);
        let foot = slope.foot - allowance;
        if foot - top < SPARE {
            continue;
        }
        let within: Vec<usize> = (0..all.len()).filter(|&i| all[i] > top + crate::levels::SAME && all[i] < foot - crate::levels::SAME).collect();
        if within.is_empty() {
            // No level within it: left whole, as high as from its foot to
            // the deepest level above it, or the start.
            let Some(finest) = used.iter().min_by(|a, b| a.stepdown.total_cmp(&b.stepdown)) else { continue };
            let deep = foot - top;
            let above = all.iter().copied().filter(|&e| e <= top + crate::levels::SAME).fold(start, f64::max);
            // As high as the steps before left it, none where they took the
            // slope down in stairs of their own.
            let high = match stock {
                None => foot - above,
                Some(map) if taken_before(levels, map, slope, top, deep) => continue,
                Some(_) => foot - stood(&slope.region, above).min(foot),
            };
            if high < SPARE {
                continue;
            }
            // Whether the tool comes beside it at all: what is cleared at
            // the first level below its top, or deeper, comes within a round
            // tool's corner of it. Where it never does, no stepdown takes
            // the slope, and the room beside it is what is short.
            let beside = (0..all.len()).find(|&i| all[i] > top + crate::levels::SAME).is_some_and(|i| {
                let near = reach(i);
                !near.is_empty() && slope.region.iter().any(|r| total_area(&intersection(r, &near)) > SLIVER_AREA)
            });
            if !beside {
                out.push(too_narrow(slope.id, high, smallest));
                continue;
            }
            if deep >= finest.stepdown - 1e-6 {
                // A stair of a level: what the levels leave anywhere.
                continue;
            }
            let place = if finest.own {
                "with Edit beside the tool in this step".to_string()
            } else {
                "in the tool's row in the tool list, or with Edit beside the tool in this step".to_string()
            };
            out.push(format!(
                "{}, is left uncut, with material {} mm high over it: it is shallower than the stepdown of {} mm of \"{}\". Set a stepdown under {} mm, {place}.",
                crate::heights::capital(&said(slope.id)),
                mm(high),
                num(finest.stepdown),
                finest.tool.name,
                mm(deep)
            ));
            continue;
        }
        // At each level within it, what of the face lies in the level's
        // area and nothing cleared there or deeper reaches.
        // Whether all of it lies in the corners of the levels' areas sharper
        // than a right angle, which a round tool cannot come into.
        let mut high: f64 = 0.0;
        let mut sharp = true;
        for &i in &within {
            let d = all[i];
            let area: Vec<Region> = levels.area(d).iter().map(|a| a.region.clone()).collect();
            let face: Vec<Region> = slope
                .region
                .iter()
                .flat_map(|r| intersection(r, &area))
                .filter(|r| r.area() > SLIVER_AREA)
                .collect();
            if face.is_empty() {
                continue;
            }
            let left = less(&face, &reach(i));
            if !something(&left) {
                continue;
            }
            // Cleared at the deepest level above at which all of it was, or
            // the start; down to the next level or the foot.
            let above = (0..i)
                .rev()
                .find(|&j| !something(&less(&left, &reach(j))))
                .map_or(start, |j| all[j]);
            // Where the steps before took it down to the level already, it
            // is not left by this one.
            let floor = stood(&left, above);
            if floor >= d - SPARE {
                continue;
            }
            let next = all.get(i + 1).copied().unwrap_or(foot).min(foot);
            high = high.max(next - floor);
            sharp &= !something(&less(&left, &sharp_corners(&area, smallest.diameter / 2.0)));
        }
        if high >= SPARE {
            out.push(if sharp {
                format!(
                    "{}, is left with material up to {} mm high over it in its sharp corners, which an end mill narrower than \"{}\" ({} mm) reaches. Add one to the step.",
                    crate::heights::capital(&said(slope.id)),
                    mm(high),
                    smallest.name,
                    num(smallest.diameter)
                )
            } else {
                too_narrow(slope.id, high, smallest)
            });
        }
    }
    out
}

/// What is said of face `id` left with material `high` mm high over it
/// where the room beside it is too narrow for `smallest`, the narrowest of
/// the step's end mills.
fn too_narrow(id: u32, high: f64, smallest: &Tool) -> String {
    format!(
        "{}, is left with material up to {} mm high over it, where the room beside it is too narrow for \"{}\" ({} mm). Add a narrower end mill to the step.",
        crate::heights::capital(&said(id)),
        mm(high),
        smallest.name,
        num(smallest.diameter)
    )
}

/// Whether the steps before took face `slope`, `deep` from its top `top`
/// down to its foot, down in stairs of their own, as the stock `map` shows:
/// where it is cut down past a quarter of the face's depth over most of its
/// lower half. What a round tool leaves in its corners does not count.
fn taken_before(levels: &mut crate::levels::Levels, map: &HeightMap, slope: &Slope, top: f64, deep: f64) -> bool {
    let area: Vec<Region> = levels.area(top + deep / 2.0).iter().map(|a| a.region.clone()).collect();
    let lower: Vec<Region> = slope.region.iter().flat_map(|r| intersection(r, &area)).collect();
    let gone = crate::ops::rest::left_over(map, &lower, top + deep / 4.0).gone;
    total_area(&gone) > total_area(&lower) / 2.0
}

/// Where a round tool of radius `r` may leave material in the corners of
/// `area` sharper than a right angle, more than [`CORNER`] allows for: at
/// each, the corner, the two places along its sides the tool touches, and
/// the tool's centre as it touches both, drawn out by [`SPARE`]. Its
/// sides are taken from points more than [`SPARE`] off the corner, so that
/// a corner cut in two by a hair is one.
fn sharp_corners(area: &[Region], r: f64) -> Vec<Region> {
    let mut kites: Vec<Region> = Vec::new();
    for region in area {
        for (k, ring) in region.rings().enumerate() {
            let n = ring.len();
            if n < 3 {
                continue;
            }
            // The way round that has the region on the left.
            let wound = crate::geom::ring_area(ring).signum();
            let inside = if k == 0 { wound } else { -wound };
            let far = |i: usize, step: usize| -> Option<Point> {
                (1..n).map(|m| ring[(i + m * step) % n]).find(|q| length(q[0] - ring[i][0], q[1] - ring[i][1]) > SPARE)
            };
            for i in 0..n {
                let v = ring[i];
                let (Some(a), Some(b)) = (far(i, n - 1), far(i, 1)) else { continue };
                let (ua, ub) = (unit([a[0] - v[0], a[1] - v[1]]), unit([b[0] - v[0], b[1] - v[1]]));
                // Convex where the way round turns towards the region.
                let turn = (v[0] - a[0]) * (b[1] - v[1]) - (v[1] - a[1]) * (b[0] - v[0]);
                let angle = (ua[0] * ub[0] + ua[1] * ub[1]).clamp(-1.0, 1.0).acos();
                if turn * inside <= 0.0 || angle >= std::f64::consts::FRAC_PI_2 - 1e-3 {
                    continue;
                }
                let along = r / (angle / 2.0).tan();
                let centre = r / (angle / 2.0).sin();
                let mid = unit([ua[0] + ub[0], ua[1] + ub[1]]);
                let mut kite = vec![
                    v,
                    [v[0] + ua[0] * along, v[1] + ua[1] * along],
                    [v[0] + mid[0] * centre, v[1] + mid[1] * centre],
                    [v[0] + ub[0] * along, v[1] + ub[1] * along],
                ];
                if crate::geom::ring_area(&kite) < 0.0 {
                    kite.reverse();
                }
                kites.push(Region::new(kite));
            }
        }
    }
    if kites.is_empty() {
        return kites;
    }
    offset(&union(&kites), SPARE)
}

/// `v` of length 1.
fn unit(v: Point) -> Point {
    let l = length(v[0], v[1]);
    [v[0] / l, v[1] / l]
}

/// A face as a sentence begins with it, but for the comma after it:
/// "shape 21, a sloped or curved face".
fn said(id: u32) -> String {
    format!("shape {id}, a sloped or curved face")
}

/// A height told of, to a hundredth of a mm.
fn mm(v: f64) -> String {
    num((v * 100.0).round() / 100.0)
}
