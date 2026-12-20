//! What a pocket down to the part held to sloped or curved faces leaves
//! over a face past the stairs of its own levels, said as a warning.
//!
//! Its levels follow the tools' stepdowns, and the stepdown is the user's
//! to set: a face shallower than the stepdown gets no level between its
//! top and its foot, and is left whole. Where the room beside a face is
//! too narrow for the tool at a level, the material over it there is left
//! higher than a level. Stairs at most a level high are what every pocket
//! held to a slope leaves, and are not told of; and neither is what a round
//! tool leaves in a corner, as every pocket does.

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
/// leaves material where the room beside it is too narrow for the tool,
/// naming a narrower end mill. Each says how high the material left stands.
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
            if deep >= finest.stepdown - 1e-6 {
                // A stair of a level: what the levels leave anywhere.
                continue;
            }
            let above = all.iter().copied().filter(|&e| e <= top + crate::levels::SAME).fold(start, f64::max);
            let high = match stock {
                None => foot - above,
                Some(map) => {
                    // As the steps before left it: where the stock is cut
                    // down past a quarter of the face's depth over most of
                    // its lower half, the steps before took the slope down
                    // in stairs of their own. What a round tool leaves in
                    // its corners does not count.
                    let area: Vec<Region> = levels.area(top + deep / 2.0).iter().map(|a| a.region.clone()).collect();
                    let lower: Vec<Region> = slope.region.iter().flat_map(|r| intersection(r, &area)).collect();
                    let gone = crate::ops::rest::left_over(map, &lower, top + deep / 4.0).gone;
                    if total_area(&gone) > total_area(&lower) / 2.0 {
                        continue;
                    }
                    foot - stood(&slope.region, above).min(foot)
                }
            };
            if high < SPARE {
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
        let mut high: f64 = 0.0;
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
        }
        if high >= SPARE {
            out.push(format!(
                "{}, is left with material up to {} mm high over it, where the room beside it is too narrow for \"{}\" ({} mm). Add a narrower end mill to the step.",
                crate::heights::capital(&said(slope.id)),
                mm(high),
                smallest.name,
                num(smallest.diameter)
            ));
        }
    }
    out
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
