use super::*;
use crate::geom::length;
use crate::ops::chamfer::{self, EdgePlan, EdgeSpec};

/// One edge of a chamfer tied to the model, as its bit goes round it.
struct EdgeRun<'a> {
    shape: &'a TiedShape,
    side: Side,
    /// Where the edge's top is, which its bevel is shaped from.
    start: f64,
    /// Where the bit comes down to before it feeds: higher than `start` by
    /// what tied steps may leave on the floor round the edge.
    approach: f64,
    /// How deep the bit's tip goes.
    bottom: f64,
    /// Its tracks, each with the depths the tip goes round it at.
    tracks: Vec<(Track, Vec<f64>)>,
    /// How far the last pass's axis is from the edge.
    aside: f64,
    /// What is to be cut beside the edge first, in words.
    firsts: Vec<String>,
}

/// Where a chamfer's bit runs beside an edge: round rings, for an edge all
/// round, or along open runs, for one along part of its rim.
#[derive(Debug, Clone)]
pub(super) enum Track {
    Round(Vec<Region>),
    Runs(Vec<Vec<Point>>),
}

impl Track {
    /// Places along it, at every corner and at least every millimetre
    /// between, for what lies under a bit that runs along it.
    fn places(&self) -> Vec<Point> {
        match self {
            Track::Round(rings) => along(rings),
            Track::Runs(runs) => along_runs(runs),
        }
    }

    /// How far a point is from it, mm.
    fn distance(&self, p: Point) -> f64 {
        match self {
            Track::Round(rings) => rings.iter().map(|t| t.distance_to_boundary(p)).fold(f64::INFINITY, f64::min),
            Track::Runs(runs) => runs
                .iter()
                .flat_map(|r| {
                    let one = (r.len() == 1).then(|| distance(p, r[0]));
                    r.windows(2).map(move |w| point_segment_distance(p, w[0], w[1])).chain(one)
                })
                .fold(f64::INFINITY, f64::min),
        }
    }
}

/// Places along open runs, at every corner, both ends and at least every
/// millimetre between.
fn along_runs(runs: &[Vec<Point>]) -> Vec<Point> {
    let mut out = Vec::new();
    for run in runs {
        for w in run.windows(2) {
            let (a, b) = (w[0], w[1]);
            let steps = distance(a, b).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f64 / steps as f64;
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        out.extend(run.last());
    }
    out
}

/// The point `s` mm along an open run from its first point.
fn point_on_run(run: &[Point], s: f64) -> Point {
    let mut left = s.max(0.0);
    for w in run.windows(2) {
        let d = distance(w[0], w[1]);
        if left <= d && d > 0.0 {
            let t = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        left -= d;
    }
    run[run.len() - 1]
}

/// How long an open run is, mm.
fn run_length(run: &[Point]) -> f64 {
    run.windows(2).map(|w| distance(w[0], w[1])).sum()
}

/// The part of an open run from `a` mm along it to `b` mm.
fn run_between(run: &[Point], a: f64, b: f64) -> Vec<Point> {
    let mut out = vec![point_on_run(run, a)];
    let mut s = 0.0;
    for w in run.windows(2) {
        s += distance(w[0], w[1]);
        if s > a + 1e-9 && s < b - 1e-9 {
            out.push(w[1]);
        }
    }
    out.push(point_on_run(run, b));
    out.dedup_by(|x, y| distance(*x, *y) < 1e-9);
    out
}

/// What a chamfer refused along a stretch too short for its bit says to
/// choose: a bit no wider than twice `rho`, the nearest the part past the
/// ends comes to the run's middle, to a tenth of a mm down; or, where that
/// is narrower than `least`, the narrowest bit of the kind, that none
/// passes.
pub(super) fn narrower_bit(rho: f64, least: f64) -> String {
    let width = (2.0 * rho * 10.0).floor() / 10.0;
    if width < least - 1e-9 {
        "no bit of this kind passes there.".to_string()
    } else {
        format!("choose a bit no more than {} mm wide.", num(width))
    }
}

/// An open run cut short at each end as far as it must be for `clean` to
/// hold of a bit at its end: from each end the first place it holds of, to a
/// hundredth of a mm (taken a hair further in). None where it holds nowhere
/// between what is cut off at the two ends. With how much is cut off at
/// each end.
pub(super) fn trimmed(run: &[Point], clean: impl Fn(Point) -> bool) -> Option<(Vec<Point>, [f64; 2])> {
    let length = run_length(run);
    let reversed: Vec<Point> = run.iter().rev().copied().collect();
    let from_end = |line: &[Point]| -> Option<f64> {
        if clean(point_on_run(line, 0.0)) {
            return Some(0.0);
        }
        let step = 0.25;
        let mut s = step;
        while s <= length + step {
            let at = s.min(length);
            if clean(point_on_run(line, at)) {
                let (mut lo, mut hi) = (s - step, at);
                while hi - lo > 0.005 {
                    let mid = (lo + hi) / 2.0;
                    if clean(point_on_run(line, mid)) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                return Some(hi + 0.005);
            }
            s += step;
        }
        None
    };
    let a = from_end(run)?;
    let b = from_end(&reversed)?;
    if a + b >= length - 0.01 {
        return None;
    }
    Some((run_between(run, a, length - b), [a, b]))
}

/// Places along tracks, at every corner and at least every millimetre
/// between, for what lies under a bit that runs round them.
fn along(tracks: &[Region]) -> Vec<Point> {
    let mut out = Vec::new();
    for ring in tracks.iter().flat_map(Region::rings) {
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let steps = distance(a, b).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f64 / steps as f64;
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
    }
    out
}

/// How far beside an edge the floor beside it is asked for, past where the
/// bit's tip runs, mm.
const BESIDE_THE_EDGE: f64 = 0.01;

/// Of two areas of a part that hold a place, by their size and floor, the
/// one whose floor the part has there first: the smaller, and of two as
/// large, within a millionth of a mm² for each mm² of them, the lower. A
/// piece of an area split by height that lies over something deeper is the
/// deeper area's outline, at the floor of the area it is cut from: there the
/// deeper area's floor holds.
fn smaller(a: f64, a_floor: f64, b: f64, b_floor: f64) -> std::cmp::Ordering {
    if (a - b).abs() <= 1e-6 * a.max(b).max(1.0) {
        a_floor.total_cmp(&b_floor)
    } else {
        a.total_cmp(&b)
    }
}

/// Of a bit run along `tracks`, each with the depths its tip goes to below
/// the edge's top at `top` (mm above the stock's bottom), its surface `lift`
/// above its tip at a distance from its axis, `body` wide each way: the
/// nearest place to its axis where what `height` says stands there, mm
/// above the stock's bottom, is higher than the bit's surface, with the
/// shape that says so. None where nothing is.
pub(super) fn reaching(
    tracks: &[(Track, Vec<f64>)],
    height: impl Fn(Point) -> Option<(u32, f64, bool)>,
    lift: impl Fn(f64) -> Option<f64>,
    body: f64,
    top: f64,
) -> Option<(u32, f64, bool)> {
    let over = |q: Point, tip: f64, rho: f64, a: f64| -> Option<(u32, bool)> {
        let p = [q[0] + rho * a.cos(), q[1] + rho * a.sin()];
        let (id, h, known) = height(p)?;
        let surface = tip + lift(rho)?;
        (h > surface + 0.01).then_some((id, known))
    };
    let mut nearest: Option<(u32, f64, bool)> = None;
    let step = 0.25;
    for (track, depths) in tracks {
        let tip = top - depths.iter().copied().fold(0.0, f64::max);
        for q in track.places() {
            for k in 0..16 {
                let a = k as f64 / 16.0 * std::f64::consts::TAU;
                let mut inner = 0.0;
                let mut rho = step / 2.0;
                while rho <= body + 1e-9 {
                    if nearest.is_some_and(|(_, r, _)| rho >= r) {
                        break;
                    }
                    if let Some(id) = over(q, tip, rho, a) {
                        // Where it begins, between the last place clear and
                        // this one.
                        let (mut lo, mut hi, mut by) = (inner, rho, id);
                        for _ in 0..20 {
                            let mid = (lo + hi) / 2.0;
                            match over(q, tip, mid, a) {
                                Some(id) => {
                                    hi = mid;
                                    by = id;
                                }
                                None => lo = mid,
                            }
                        }
                        if nearest.is_none_or(|(_, r, _)| hi < r) {
                            nearest = Some((by.0, hi, by.1));
                        }
                        break;
                    }
                    inner = rho;
                    rho += step;
                }
            }
        }
    }
    nearest
}

/// How much of an edge a round bit leaves standing in the corners it cannot
/// reach into, run along `tracks` (each with its depths below the edge's
/// top), seen from above, mm², and the most material left there, mm: at each
/// corner of the edge's outline that turns into the material by more than ten
/// degrees, the edge as the model has it held against the surface the bit
/// leaves. Of an edge along part of its rim, only the corners within its
/// stretch, not at its ends.
fn left_in_corners(
    region: &Region,
    side: Side,
    edge: &crate::project::EdgeShape,
    tracks: &[(Track, Vec<f64>)],
    stretch: Option<&crate::edges::Stretch>,
    lift: impl Fn(f64) -> Option<f64>,
) -> (f64, f64) {
    let w = edge.width;
    if w.is_nan() || w <= 0.0 {
        return (0.0, 0.0);
    }
    // How deep below the edge's top the model has it, `d` into the material
    // from where the corner was.
    let needed = |d: f64| match (edge.angle, edge.radius) {
        (Some(angle), _) => (w - d).max(0.0) / angle.to_radians().tan(),
        (None, Some(r)) => r - (r * r - (r - d.min(r)) * (r - d.min(r))).max(0.0).sqrt(),
        _ => 0.0,
    };
    let ring = &region.outer;
    let n = ring.len();
    if n < 3 {
        return (0.0, 0.0);
    }
    let ccw = crate::geom::ring_area(ring) > 0.0;
    let step = (w / 40.0).max(0.01);
    let mut seen = std::collections::HashSet::new();
    let (mut area, mut most) = (0.0, 0.0f64);
    for i in 0..n {
        let (a, v, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let (e1, e2) = ([v[0] - a[0], v[1] - a[1]], [b[0] - v[0], b[1] - v[1]]);
        let cross = e1[0] * e2[1] - e1[1] * e2[0];
        let turn = cross.abs().atan2(e1[0] * e2[0] + e1[1] * e2[1]);
        let convex = (cross > 0.0) == ccw;
        // The material is outside an inside edge's outline, inside an outside
        // one's: a corner the bit cannot follow turns into it.
        let into_material = if side == Side::Inside { convex } else { !convex };
        if !into_material || turn < 10f64.to_radians() {
            continue;
        }
        if let Some(stretch) = stretch {
            let ends = [stretch.points[0], stretch.points[stretch.points.len() - 1]];
            if stretch.distance(v) > 1e-6 || ends.iter().any(|e| distance(*e, v) < 0.1) {
                continue;
            }
        }
        let half = (w / (turn / 2.0).cos()).min(3.0 * w) + step;
        let cells = (half / step).ceil() as i64;
        let (cx, cy) = ((v[0] / step).round() as i64, (v[1] / step).round() as i64);
        for gx in cx - cells..=cx + cells {
            for gy in cy - cells..=cy + cells {
                if !seen.insert((gx, gy)) {
                    continue;
                }
                let p = [gx as f64 * step, gy as f64 * step];
                let solid = (side == Side::Inside) != region.contains(p);
                if !solid {
                    continue;
                }
                // Into the material from each of the corner's two sides, as their
                // lines go on: the model's edge meets itself at the corner's
                // mitre, each face on its side of it, where it is further
                // from its side than from the other.
                let into = |from: Point, to: Point| {
                    let e = [to[0] - from[0], to[1] - from[1]];
                    let l = length(e[0], e[1]).max(1e-12);
                    let left = (e[0] * (p[1] - from[1]) - e[1] * (p[0] - from[0])) / l;
                    // The material is on the left of a ring that goes round
                    // counter-clockwise for an outside edge, on its right
                    // for an inside one.
                    if ccw == (side == Side::Inside) {
                        -left
                    } else {
                        left
                    }
                };
                // Within the edge where it is within its width of both
                // sides it is in the material of, as a mitred band is.
                let sides: Vec<f64> = [into(a, v), into(v, b)].into_iter().filter(|d| *d >= 0.0).collect();
                if sides.is_empty() || sides.iter().any(|d| *d >= w) {
                    continue;
                }
                let d = sides.iter().copied().fold(0.0, f64::max);
                let cut = tracks
                    .iter()
                    .filter_map(|(track, depths)| {
                        let deepest = depths.iter().copied().fold(0.0, f64::max);
                        lift(track.distance(p)).map(|l| deepest - l)
                    })
                    .fold(f64::NEG_INFINITY, f64::max);
                let left = needed(d) - cut.max(0.0);
                if left > 0.05 {
                    area += step * step;
                    most = most.max(left);
                }
            }
        }
    }
    (area, most)
}

/// How much of an edge along part of its rim a bit run along `tracks`
/// (each with its depths below the edge's top) leaves standing near the
/// ends of its stretch, where it stops short, seen from above, mm², the most
/// material left there, mm, and at how many of the two ends: within `reach`
/// of each end, the edge as the model has it held against the surface the
/// bit leaves.
fn left_at_ends(
    region: &Region,
    side: Side,
    edge: &crate::project::EdgeShape,
    stretch: &crate::edges::Stretch,
    tracks: &[(Track, Vec<f64>)],
    reach: [f64; 2],
    lift: impl Fn(f64) -> Option<f64>,
) -> (f64, f64, usize) {
    let w = edge.width;
    if w.is_nan() || w <= 0.0 || stretch.points.len() < 2 {
        return (0.0, 0.0, 0);
    }
    let needed = |d: f64| match (edge.angle, edge.radius) {
        (Some(angle), _) => (w - d).max(0.0) / angle.to_radians().tan(),
        (None, Some(r)) => r - (r * r - (r - d.min(r)) * (r - d.min(r))).max(0.0).sqrt(),
        _ => 0.0,
    };
    let step = (w / 15.0).clamp(0.02, 0.1);
    let ends = [stretch.points[0], stretch.points[stretch.points.len() - 1]];
    let mut seen = std::collections::HashSet::new();
    let (mut area, mut most, mut at) = (0.0, 0.0f64, 0);
    // Each end is counted where material is left near it, a cell near both
    // ends of a short stretch for each; its area once.
    for (end, reach) in ends.iter().zip(reach) {
        let (mut here, mut left_here) = (0.0, false);
        let cells = (reach / step).ceil() as i64;
        let (cx, cy) = ((end[0] / step).round() as i64, (end[1] / step).round() as i64);
        for gx in cx - cells..=cx + cells {
            for gy in cy - cells..=cy + cells {
                let p = [gx as f64 * step, gy as f64 * step];
                if distance(p, *end) > reach || !stretch.covers(p, w) {
                    continue;
                }
                let fresh = seen.insert((gx, gy));
                let solid = (side == Side::Inside) != region.contains(p);
                // How far into the material from where the corner was: from
                // the stretch, which near an end at a corner of the outline
                // is not the outline's nearest side.
                let d = stretch.distance(p);
                if !solid || d >= w {
                    continue;
                }
                let cut = tracks
                    .iter()
                    .filter_map(|(track, depths)| {
                        let deepest = depths.iter().copied().fold(0.0, f64::max);
                        lift(track.distance(p)).map(|l| deepest - l)
                    })
                    .fold(f64::NEG_INFINITY, f64::max);
                let left = needed(d) - cut.max(0.0);
                if left > 0.05 {
                    left_here = true;
                    if fresh {
                        here += step * step;
                        most = most.max(left);
                    }
                }
            }
        }
        area += here;
        at += left_here as usize;
    }
    (area, most, at)
}

/// How high above its tip an edge bit's surface is at `rho` from its axis:
/// its cone or its rounding, then its body. None beyond the bit.
fn bit_lift(bit: &EdgeBit, rho: f64) -> Option<f64> {
    match *bit {
        EdgeBit::V {
            half_angle,
            tip_radius,
            radius,
            ..
        } => (rho <= radius).then(|| (rho - tip_radius).max(0.0) / half_angle.tan()),
        EdgeBit::Round {
            tip_radius,
            corner,
            radius,
            ..
        } => (rho <= radius.max(tip_radius + corner)).then(|| {
            let out = (rho - tip_radius).clamp(0.0, corner);
            (corner * corner - (corner - out) * (corner - out)).max(0.0).sqrt()
        }),
    }
}

/// Where a chamfer's tip runs round its edges, in words: of each edge (its
/// shape, side, how far the tip's axis is from its outline and how deep the
/// tip goes), those whose numbers read the same named together, as "0.25 mm
/// inside the outline of shapes 7, 9, 11 and 12, 1.7 mm deep", the deepest
/// first and the others after it, joined by "and".
pub(super) fn tip_runs(runs: &[(u32, Side, f64, f64, bool)]) -> String {
    use crate::heights::list_of_shapes;
    let mm = |v: f64| num((v * 100.0).round() / 100.0);
    // By what is said of it: its side, how far aside, how deep, and whether
    // it runs along part of the outline only.
    let mut groups: Vec<(Side, String, String, f64, Vec<u32>, bool)> = Vec::new();
    for &(shape, side, aside, bottom, partial) in runs {
        let (aside, deep) = (mm(aside), mm(bottom));
        match groups.iter_mut().find(|g| g.0 == side && g.1 == aside && g.2 == deep && g.5 == partial) {
            Some(group) => {
                group.3 = group.3.max(bottom);
                group.4.push(shape);
            }
            None => groups.push((side, aside, deep, bottom, vec![shape], partial)),
        }
    }
    groups.sort_by(|a, b| b.3.total_cmp(&a.3));
    let said: Vec<String> = groups
        .into_iter()
        .map(|(side, aside, deep, _, mut shapes, partial)| {
            shapes.sort_unstable();
            shapes.dedup();
            let side = if side == Side::Inside { "inside" } else { "outside" };
            let along = match (partial, shapes.len()) {
                (false, _) => "",
                (true, 1) => ", along part of it",
                (true, _) => ", along part of each",
            };
            format!("{aside} mm {side} the outline of {}{along}, {deep} mm deep", list_of_shapes(&shapes))
        })
        .collect();
    match said.as_slice() {
        [rest @ .., last] if !rest.is_empty() => format!("{}, and {last}", rest.join(", ")),
        _ => said.join(""),
    }
}

/// A chamfer tied to the model: each edge shaped from its own top, as wide
/// as the model has it, or as the width typed for it, and on its own side, with the step's V-bit or
/// corner-rounding bit, which must be the edge's: a V-bit of the bevel's
/// angle, a corner-rounding bit of the rounding's radius. A plain edge, sharp
/// in the model, takes any: a V-bit bevels it at its own angle, as wide as
/// its row or the step says, and a corner-rounding bit rounds it to its
/// radius ([`crate::heights::plain_cut`]). The passes are
/// planned once for each width. Nothing is left above a floor: the edge is
/// shaped whole.
///
/// The bit's tip runs below the foot of the edge, beside it, where the material
/// is to be gone already: never below the floor of the shape beside the
/// edge, nor so near another part that the bit's body reaches it.
pub(super) fn chamfer_tied(
    ctx: &mut Context,
    shapes: &[TiedShape],
    tip_clearance: f64,
    tool_id: Option<&str>,
) -> Option<Cut> {
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    let rounding = chosen.is_some_and(|t| t.kind == ToolKind::CornerRound);
    // The plan checks the bit's reach itself.
    ctx.depth = 0.0;
    let (bit, cutting) = ctx.tool(
        tool_id,
        if rounding {
            ToolKind::CornerRound
        } else {
            ToolKind::VBit
        },
        "a V-bit or a corner-rounding bit",
    )?;
    if !ctx.errors.is_empty() || shapes.is_empty() {
        return None;
    }
    let thickness = ctx.project.base.thickness;
    let degrees = |v: f64| num((v * 10.0).round() / 10.0);
    // Each edge is the bit's, or is refused.
    let half = vbit_shape(bit).0.to_degrees();
    let corner = bit.corner_radius.unwrap_or(0.0);
    for s in shapes {
        let n = s.shape;
        let Some(edge) = s.feature.edge else {
            continue;
        };
        // As wide as it is cut: the part's, or the width typed.
        let width = num(plan_width(s));
        let refused = match (rounding, edge.angle, edge.radius) {
            (false, Some(angle), _) if (angle - half).abs() > 0.5 => Some(format!(
                "Shape {n} is a bevel of {}° off upright, {width} mm wide, and \"{}\" cuts one of {}°: choose a V-bit of {}°.",
                degrees(angle),
                bit.name,
                degrees(half),
                degrees(2.0 * angle)
            )),
            (false, None, Some(radius)) => Some(format!(
                "Shape {n} is rounded to a radius of {} mm, which a V-bit does not cut: choose a corner-rounding bit of {} mm.",
                num(radius),
                num(radius)
            )),
            (true, Some(angle), _) => Some(format!(
                "Shape {n} is a bevel of {}° off upright, which \"{}\" does not cut: it rounds. Choose a V-bit of {}°.",
                degrees(angle),
                bit.name,
                degrees(2.0 * angle)
            )),
            (true, None, Some(radius)) if (radius - corner).abs() > 0.05 => Some(format!(
                "Shape {n} is rounded to a radius of {} mm, and \"{}\" rounds to {} mm: choose a corner-rounding bit of {} mm.",
                num(radius),
                bit.name,
                num(corner),
                num(radius)
            )),
            _ => None,
        };
        if let Some(refused) = refused {
            ctx.errors.push(refused);
        }
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // A plan for each width.
    let mut plans: Vec<(f64, EdgePlan)> = Vec::new();
    for s in shapes {
        let width = s.cut.width.or(s.feature.edge.map(|e| e.width)).unwrap_or(0.0);
        if plans.iter().any(|(w, _)| (w - width).abs() < 1e-9) {
            continue;
        }
        match edge_plan(bit, &cutting, width, tip_clearance) {
            Ok(plan) => plans.push((width, plan)),
            Err(reason) => {
                ctx.errors.push(format!("Shape {}: {reason}", s.shape));
                return None;
            }
        }
    }
    let plan_of = |s: &TiedShape| -> &EdgePlan {
        let width = s.cut.width.or(s.feature.edge.map(|e| e.width)).unwrap_or(0.0);
        &plans.iter().find(|(w, _)| (w - width).abs() < 1e-9).expect("planned above").1
    };
    let body = edge_bit(bit).map_or(bit.diameter / 2.0, |b| b.body_radius());
    let shape_of_bit = edge_bit(bit)?;
    let project = ctx.project;
    let design = project.design.as_ref()?;
    let mm = |v: f64| num((v * 100.0).round() / 100.0);
    let mut runs: Vec<EdgeRun> = Vec::new();
    for s in shapes {
        let n = s.shape;
        let plan = plan_of(s);
        let start = s.cut.start;
        let bottom = start + plan.depth();
        // An edge along part of its rim is cut along its stretch alone.
        let stretch = s.stretch.as_ref();
        let going = match stretch {
            Some(_) => format!("Along shape {n}"),
            None => format!("Going round shape {n}"),
        };
        if bottom >= thickness {
            ctx.errors.push(format!(
                "{going}, the bit's tip would run {} mm deep, but the stock is only {} mm thick.",
                mm(bottom),
                num(thickness)
            ));
            return None;
        }
        let side = s.cut.side.unwrap_or(Side::Outside);
        let toward = if side == Side::Inside { -1.0 } else { 1.0 };
        // Each track, with the depths its tip goes round it at; and which
        // of them run beside the edge, and not over the bevel.
        let mut tracks = Vec::new();
        let mut beside_the_edge = Vec::new();
        let mut asides = Vec::new();
        for (aside, depths) in plan.tracks() {
            beside_the_edge.push(aside >= 0.0);
            asides.push(aside);
            let track = offset(std::slice::from_ref(&s.region), toward * aside);
            let track = match stretch {
                Some(stretch) if !track.is_empty() => {
                    let runs = stretch.runs_beside(&track, aside.abs());
                    if runs.is_empty() {
                        Track::Round(Vec::new())
                    } else {
                        Track::Runs(runs)
                    }
                }
                _ => Track::Round(track),
            };
            if matches!(&track, Track::Round(t) if t.is_empty()) {
                ctx.errors.push(if aside < 0.0 {
                    format!(
                        "Shape {n} is too narrow for its bevel, {} mm wide.",
                        num(plan_width(s))
                    )
                } else {
                    format!("Shape {n} is too small for \"{}\" to run inside it.", bit.name)
                });
                return None;
            }
            tracks.push((track, depths));
        }
        let aside = plan.passes.last().map_or(0.0, |p| p.aside);
        let outline = outlines_of(design, s.feature.model, true);
        // The areas of the part, with the floor of each and how high the
        // part stands round it: up to the floor of the area round it, or
        // the stock's surface for one that has none. A hole ending in a
        // point is air down to the bottom of its cylinder, as an area is.
        // The areas the part's outline keeps are its as well, each of the
        // outline's id. Those open to the side run out to the outline: no
        // wall there.
        let areas: Vec<(u32, Region, f64, Option<f64>, bool)> = design
            .regions
            .iter()
            .flat_map(|r| {
                let mut out = Vec::new();
                let Some(f) = r.feature.as_ref().filter(|f| f.model == s.feature.model && !f.lost) else {
                    return out;
                };
                if matches!(f.kind, FeatureKind::Area | FeatureKind::Hole) {
                    out.push((r.id, r.to_region(), f.floor, f.top, f.open.is_some()));
                }
                out.extend(f.areas.iter().map(|a| (r.id, a.region(), a.floor, a.top, a.open)));
                out
            })
            .collect();
        let on_the_part = |q: Point| outline.iter().any(|r| r.contains(q));
        // The floor beside the edge, where the tip runs: of each place along
        // each track beside the edge and on the part, the smallest area of
        // the part there; the shallowest of those floors holds. Off the
        // part's outline is its waste, which the outline's contour cuts.
        // Over the bevel the tip runs above the bevel, by its plan.
        let mut beside: Option<(u32, f64)> = None;
        let mut firsts: Vec<String> = Vec::new();
        let mut off_the_part = false;
        for (((_, depths), _), aside) in tracks.iter().zip(&beside_the_edge).zip(&asides).filter(|((_, b), _)| **b) {
            let tip = start + depths.iter().copied().fold(0.0, f64::max);
            // Where the tip runs, a hair further beside the edge: a track on
            // the edge itself, as a corner-rounding bit's without a tip
            // runs, is beside the wall the edge's foot goes down, and not on
            // the part's top.
            let probe = offset(std::slice::from_ref(&s.region), toward * (aside + BESIDE_THE_EDGE));
            // Along part of the rim, beside its stretch alone.
            let beside_it = |q: Point| {
                stretch.is_none_or(|st| st.distance(q) <= aside + BESIDE_THE_EDGE + 0.01 && !st.past_an_end(q))
            };
            for q in along(&probe).into_iter().filter(|q| beside_it(*q)) {
                if !on_the_part(q) {
                    off_the_part = true;
                    continue;
                }
                let Some((id, _, floor, ..)) = areas
                    .iter()
                    .filter(|(_, r, ..)| r.contains(q))
                    .min_by(|a, b| smaller(a.1.area(), a.2, b.1.area(), b.2))
                else {
                    continue;
                };
                let first = format!("shape {id}");
                if !firsts.contains(&first) {
                    firsts.push(first);
                }
                let limit = thickness - floor;
                if tip > limit + 1e-6 && beside.is_none_or(|(_, l)| limit < l) {
                    beside = Some((*id, limit));
                }
            }
        }
        if let Some((id, limit)) = beside {
            // What would help: a V-bit's tip comes up as its tip clearance
            // is lessened; a corner-rounding bit's goes as deep as its
            // radius takes it, whatever the step says.
            let help = if rounding {
                format!(
                    "a corner-rounding bit's tip goes as deep as its radius takes it, so this edge cannot be rounded with \"{}\" over that floor.",
                    bit.name
                )
            } else {
                let fits = |c: f64| {
                    edge_plan(bit, &cutting, plan_width(s), c)
                        .is_ok_and(|p| start + p.depth() <= limit + 1e-6)
                };
                if !fits(0.0) {
                    format!(
                        "even with no tip clearance it would, so this edge cannot be shaped with \"{}\" over that floor.",
                        bit.name
                    )
                } else {
                    let (mut low, mut high) = (0.0, tip_clearance);
                    for _ in 0..30 {
                        let mid = (low + high) / 2.0;
                        if fits(mid) {
                            low = mid;
                        } else {
                            high = mid;
                        }
                    }
                    format!(
                        "lessen the step's tip clearance from {} mm to {} mm or less.",
                        num(tip_clearance),
                        num((low * 100.0).floor() / 100.0)
                    )
                }
            };
            ctx.errors.push(format!(
                "{going}, the tip of \"{}\" would run {} mm deep, below the floor of shape {id} beside the edge, {} mm deep: {help}",
                bit.name,
                mm(bottom),
                mm(limit)
            ));
            return None;
        }
        if off_the_part && !outline.is_empty() {
            firsts.push("the part's outline".into());
        }
        if firsts.is_empty() {
            firsts.push(format!("the material beside shape {n}"));
        }
        // The bit's body against the part's own walls: round each area the
        // bit runs in, the part stands up to the floor of the area round it,
        // and the bit's surface at that distance from its axis is to stay
        // above. The edge's own outline is the wall it shapes. What stands
        // in an area's island, or round an area with no floor round it, is
        // not known: it is taken to stand to the stock's surface.
        let own = std::slice::from_ref(&s.region);
        let is_own = |ring: &[Point]| {
            ring.iter()
                .all(|q| own.iter().any(|r| r.distance_to_boundary(*q) <= plan_width(s) + 0.05))
        };
        // The box round each area, quick to ask first.
        let boxes: Vec<[f64; 4]> = areas
            .iter()
            .map(|(_, r, ..)| {
                r.outer.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
                    [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
                })
            })
            .collect();
        // The smallest area of the part that holds a place, and its floor.
        let area_at = |q: Point| {
            areas
                .iter()
                .zip(&boxes)
                .filter(|(_, b)| q[0] >= b[0] && q[0] <= b[2] && q[1] >= b[1] && q[1] <= b[3])
                .map(|(a, _)| a)
                .filter(|(_, r, ..)| r.contains(q))
                .min_by(|a, b| smaller(a.1.area(), a.2, b.1.area(), b.2))
                .map(|(id, _, floor, ..)| (*id, *floor))
        };
        let edge_top = thickness - start;
        // Past an end of a stretch, the part as its areas have it, or else,
        // on the material's side, standing to the edge's top: what the bit
        // is never to cut into. Said as of the edge's own shape.
        let past_the_ends = |q: Point| -> Option<(u32, f64, bool)> {
            let stretch = stretch?;
            if !on_the_part(q) || !stretch.past_an_end(q) {
                return None;
            }
            let solid = (side == Side::Inside) != s.region.contains(q);
            match area_at(q) {
                Some((_, floor)) => Some((n, floor, true)),
                None => solid.then_some((n, edge_top, true)),
            }
        };
        // Along part of the rim, each run stops short as far as the bit must
        // so as not to cut into the part past the ends of the stretch.
        let mut trims: [f64; 2] = [0.0, 0.0];
        if let Some(stretch) = stretch {
            let lift = |rho: f64| bit_lift(&shape_of_bit, rho);
            // Each end, and the way along the line square to the stretch
            // there, a hair past it: where the part past the end comes
            // nearest a bit beside the stretch, which rays out from its axis
            // may pass between.
            let ends: Vec<(Point, Point)> = stretch.ends().map(Vec::from).unwrap_or_default();
            // How near the axis of a bit at `q`, its tip at these depths, the
            // part past the ends stands higher than its surface, mm. Along
            // each end's line, sampled a hair past it and every 0.02 across,
            // the part stands as much nearer as the samples may miss by: a
            // narrow bit's body cuts as deep at its rim as at its axis.
            const MISSED: f64 = 0.01 + 0.02;
            let nearest_past = |q: Point, depths: &[f64]| -> Option<f64> {
                let tip = edge_top - depths.iter().copied().fold(0.0, f64::max);
                let mut nearest = reaching(&[(Track::Runs(vec![vec![q]]), depths.to_vec())], past_the_ends, lift, body, edge_top)
                    .map(|(_, rho, _)| rho);
                for (end, d) in &ends {
                    // Across from the bit, as far each way as it reaches: it
                    // runs as far aside from the stretch as the band is wide.
                    let across = [-d[1], d[0]];
                    let beside = (q[0] - end[0]) * across[0] + (q[1] - end[1]) * across[1];
                    let span = body + MISSED;
                    let mut t = beside - span;
                    while t <= beside + span {
                        let p = [end[0] + across[0] * t - d[0] * 0.01, end[1] + across[1] * t - d[1] * 0.01];
                        let rho = (distance(p, q) - MISSED).max(0.0);
                        if rho <= body && nearest.is_none_or(|n| rho < n) {
                            if let (Some((_, h, _)), Some(l)) = (past_the_ends(p), lift(rho)) {
                                if h > tip + l + 0.01 {
                                    nearest = Some(rho);
                                }
                            }
                        }
                        t += 0.02;
                    }
                }
                nearest
            };
            for (track, depths) in tracks.iter_mut() {
                let Track::Runs(runs) = track else {
                    continue;
                };
                let mut kept = Vec::new();
                // The ends of the stretch, first and last, each with the end
                // of a run nearer it: a run may go either way along it.
                let (first, last) = (stretch.points[0], stretch.points[stretch.points.len() - 1]);
                for run in runs.iter() {
                    let clean = |q: Point| nearest_past(q, depths).is_none();
                    let (start, end) = (run[0], run[run.len() - 1]);
                    let same_way = distance(start, first) + distance(end, last) <= distance(start, last) + distance(end, first);
                    match trimmed(run, clean) {
                        Some((run, [a, b])) => {
                            let (a, b) = if same_way { (a, b) } else { (b, a) };
                            trims = [trims[0].max(a), trims[1].max(b)];
                            kept.push(run);
                        }
                        None => {
                            let middle = point_on_run(run, run_length(run) / 2.0);
                            // How near its axis the part past the ends comes,
                            // halfway along; and no nearer than the lines
                            // square to the stretch at its ends that stand
                            // past it, which any bit's passes along it come
                            // as near: a smaller bit runs other passes.
                            let square = ends
                                .iter()
                                .filter(|(end, d)| past_the_ends([end[0] - d[0] * 0.01, end[1] - d[1] * 0.01]).is_some())
                                .map(|(end, d)| ((middle[0] - end[0]) * d[0] + (middle[1] - end[1]) * d[1]).abs())
                                .fold(f64::INFINITY, f64::min);
                            let rho = nearest_past(middle, depths).map_or(0.0, |rho| rho.min(square) - 0.01).max(0.0);
                            // The least width of a bit of this kind for it: a
                            // corner-rounding bit is as wide as twice the
                            // rounding's radius at the least.
                            let least = s.feature.edge.and_then(|e| e.radius).map_or(0.1, |r| 2.0 * r);
                            let narrower = narrower_bit(rho, least);
                            ctx.errors.push(format!(
                                "{going}, \"{}\" would cut into the part past the ends of its {}, wherever it ran: {narrower}",
                                bit.name,
                                if s.feature.edge.is_some_and(|e| e.radius.is_some()) { "rounding" } else { "bevel" }
                            ));
                            return None;
                        }
                    }
                }
                *runs = kept;
            }
        }
        let mut hit: Option<(u32, f64, bool)> = None;
        for (track, depths) in &tracks {
            let tip = thickness - (start + depths.iter().copied().fold(0.0, f64::max));
            for q in track.places() {
                for (id, region, _, top, _) in areas.iter().filter(|a| a.1.contains(q) && !a.4) {
                    // An island's height is for the check of all within reach
                    // below, which finds it.
                    let rings = std::iter::once((&region.outer, *top));
                    for (ring, stands) in rings {
                        if is_own(ring) {
                            continue;
                        }
                        let rho = (0..ring.len())
                            .map(|k| point_segment_distance(q, ring[k], ring[(k + 1) % ring.len()]))
                            .fold(f64::INFINITY, f64::min);
                        let Some(lift) = bit_lift(&shape_of_bit, rho) else {
                            continue;
                        };
                        let known = stands.is_some();
                        let wall = stands.unwrap_or(thickness);
                        if tip + lift < wall - 0.01 && hit.is_none_or(|(_, r, _)| rho < r) {
                            hit = Some((*id, rho, known));
                        }
                    }
                }
            }
        }
        // And against everything of the part within the bit's reach, round
        // every place along every track, whatever area holds the track or
        // none: what stands higher than the edge's top on its material side, an
        // island of the area its top is the floor of or what lies beyond
        // it, as well as what is beside the edge. The edge's own band is
        // what the bit shapes.
        if hit.is_none() {
            hit = reaching(&tracks, |q: Point| {
                let d = s.region.distance_to_boundary(q);
                let solid = (side == Side::Inside) != s.region.contains(q);
                // The edge's own band is what the bit shapes: along part of
                // the rim, where its stretch runs.
                let held = stretch.is_none_or(|st| st.covers(q, plan_width(s) + 0.05));
                if solid && d <= plan_width(s) + 0.05 && held {
                    return None;
                }
                if !on_the_part(q) {
                    return None;
                }
                if let Some(past) = past_the_ends(q) {
                    return Some(past);
                }
                // Where no area of the part holds it, nothing of the part's
                // is known there: the part's shapes as written always have
                // an area at its top, holding all of it.
                area_at(q).map(|(id, floor)| (id, floor, true))
            }, |rho| bit_lift(&shape_of_bit, rho), body, thickness - start)
            // A hundredth inside where it begins, so that a bit as wide as
            // said passes.
            .map(|(id, rho, known)| (id, (rho - 0.01).max(0.0), known));
        }
        if let Some((id, rho, known)) = hit {
            let narrower = if rho < 0.05 {
                "no bit of this kind passes there.".to_string()
            } else {
                format!(
                    "choose a bit no more than {} mm wide.",
                    num((2.0 * rho * 10.0).floor() / 10.0)
                )
            };
            ctx.errors.push(if id == n {
                format!(
                    "{going}, \"{}\" would cut into the part past the ends of its {}, {} mm from its axis: {narrower}",
                    bit.name,
                    if s.feature.edge.is_some_and(|e| e.radius.is_some()) { "rounding" } else { "bevel" },
                    mm(rho)
                )
            } else if known {
                format!(
                    "{going}, \"{}\" would cut into the wall of shape {id}, {} mm from its axis: {narrower}",
                    bit.name,
                    mm(rho)
                )
            } else {
                format!(
                    "{going}, \"{}\" would come within {} mm of its axis to what stands in or round shape {id}, which is taken to stand to the stock's surface, to be safe, as how high it stands is not known: {narrower}",
                    bit.name,
                    mm(rho)
                )
            });
            return None;
        }
        // Outside the edge, the bit's body is not to reach another part.
        if side == Side::Outside {
            let others = outlines_of(design, s.feature.model, false);
            let reach = aside + body;
            // Along part of the rim, where its runs take it.
            let swept = match stretch {
                Some(_) => {
                    let runs: Vec<Vec<Point>> = tracks
                        .iter()
                        .flat_map(|(t, _)| match t {
                            Track::Runs(runs) => runs.clone(),
                            Track::Round(_) => Vec::new(),
                        })
                        .collect();
                    stroke(&runs, false, body)
                }
                None => offset(std::slice::from_ref(&s.region), reach),
            };
            let into: f64 = swept
                .iter()
                .map(|r| total_area(&intersection(r, &others)))
                .sum();
            if into > SLIVER_AREA {
                ctx.errors.push(format!(
                    "{going}, \"{}\" reaches {} mm out from the edge, and another part lies within that: move the parts further apart.",
                    bit.name,
                    mm(reach)
                ));
                return None;
            }
        }
        // What a round bit leaves of the edge in the corners it cannot
        // reach into.
        if let Some(edge) = s.feature.edge {
            // A plain edge has none of its own: the bevel or the rounding
            // as the bit cuts it.
            let edge = match crate::edges::is_plain(&edge) {
                true if rounding => crate::project::EdgeShape { radius: Some(corner), ..edge },
                true => crate::project::EdgeShape { angle: Some(half), ..edge },
                false => edge,
            };
            let edge = crate::project::EdgeShape { width: plan_width(s), ..edge };
            let (area, most) = left_in_corners(&s.region, side, &edge, &tracks, stretch, |rho| bit_lift(&shape_of_bit, rho));
            let what = if edge.radius.is_some() { "rounding" } else { "bevel" };
            if area > SLIVER_AREA {
                ctx.warnings.push(format!(
                    "{} mm² of the {what} of shape {n} is left in its corners, up to {} mm of material: a round bit does not reach into a corner.",
                    num((area * 10.0).round() / 10.0),
                    mm(most)
                ));
            }
            // And at the ends of its stretch, where it stops short.
            if let Some(stretch) = stretch {
                let reach = trims.map(|t| t + plan_width(s) + body + aside.abs() + 0.5);
                let (area, most, ends) =
                    left_at_ends(&s.region, side, &edge, stretch, &tracks, reach, |rho| bit_lift(&shape_of_bit, rho));
                if area > SLIVER_AREA {
                    ctx.warnings.push(format!(
                        "{} mm² of the {what} of shape {n} is left at {}, up to {} mm of material: the bit stops short so as not to cut into the part past the end of the {what}.",
                        num((area * 10.0).round() / 10.0),
                        if ends > 1 { "its ends" } else { "its end" },
                        mm(most)
                    ));
                }
            }
        }
        // It comes down from as much higher as tied steps leave on the
        // floor its edge's top is on: its bevel stays where the model has
        // it, and its tip does not come fast down into what was left.
        let approach =
            (start - crate::heights::left_under_shape(project, ctx.step, s.shape)).max(0.0);
        runs.push(EdgeRun {
            shape: s,
            side,
            start,
            approach,
            bottom,
            tracks,
            aside,
            firsts,
        });
    }
    // The shallowest first.
    runs.sort_by(|a, b| a.start.total_cmp(&b.start));

    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    for run in &runs {
        let above = run.start - run.approach;
        for (track, depths) in &run.tracks {
            let depths: Vec<f64> = depths.iter().map(|d| d + above).collect();
            match track {
                Track::Round(track) => follow_depths(&mut path, track, &depths, run.approach, cutting.feed, cutting.plunge),
                Track::Runs(runs) => follow_runs(&mut path, runs, &depths, run.approach, ctx.ramp_slope(), cutting.feed, cutting.plunge),
            }
        }
    }
    // What is to be cut first beside the edges, and where the tip runs round
    // each of them: the edges it runs alike round named together, the
    // deepest first.
    if !runs.is_empty() {
        // The shapes named together, "shapes 6, 8, 10 and 13", where the
        // first of them is named.
        let mut firsts: Vec<String> = Vec::new();
        let mut numbered: Vec<u32> = Vec::new();
        for first in runs.iter().flat_map(|r| &r.firsts) {
            if let Some(n) = first.strip_prefix("shape ").and_then(|n| n.parse::<u32>().ok()) {
                if numbered.is_empty() {
                    firsts.push(String::new());
                }
                if !numbered.contains(&n) {
                    numbered.push(n);
                }
            } else if !firsts.contains(first) {
                firsts.push(first.clone());
            }
        }
        numbered.sort_unstable();
        for first in firsts.iter_mut().filter(|f| f.is_empty()) {
            *first = crate::heights::list_of_shapes(&numbered);
        }
        let first = match firsts.as_slice() {
            [one] if numbered.len() > 1 && one.starts_with("shapes ") => format!("{one} have"),
            [one] => format!("{one} has"),
            [rest @ .., last] => format!("{} and {last} have", rest.join(", ")),
            [] => "the material beside the edges has".into(),
        };
        let where_to = tip_runs(
            &runs
                .iter()
                .map(|run| (run.shape.shape, run.side, run.aside, run.bottom, run.shape.stretch.is_some()))
                .collect::<Vec<_>>(),
        );
        ctx.before.push(if rounding {
            format!(
                "Run this after {first} been cut. The bit rounds the {} to {} {} mm radius; its tip runs {where_to}, where it expects the material to be gone already. In uncut material it cuts a groove as wide as the bit instead.",
                if runs.len() > 1 { "edges" } else { "edge" },
                if runs.len() > 1 { "their" } else { "its" },
                num(corner)
            )
        } else {
            format!(
                "Run this after {first} been cut. The V-bit's tip runs {where_to}, where it expects the material to be gone already; in uncut material it leaves a V-groove instead."
            )
        });
    }
    for (width, plan) in &plans {
        if plan.layers > 1 {
            let instead = one_track_bit(ctx, bit, *width, tip_clearance)
                .map(|t| format!(" \"{}\" would cut it from one track.", t.name))
                .unwrap_or_default();
            // Along each edge where every edge of that width runs along part
            // of its rim.
            let along_each = shapes
                .iter()
                .filter(|s| (plan_width(s) - width).abs() < 1e-9)
                .all(|s| s.stretch.is_some());
            ctx.notes.push(format!(
                "\"{}\" bevels {} mm from one track, so a {} mm bevel is cut in {} layers, {} times {}.{instead}",
                bit.name,
                num((plan.one_track * 100.0).floor() / 100.0),
                num(*width),
                plan.layers,
                plan.passes.len(),
                if along_each { "along each edge" } else { "round each outline" }
            ));
        }
    }
    // Edges typed wider than the part has them: said once, and taken by the
    // check against the part as asked for.
    ctx.notes.extend(crate::asked::wider_said(project, ctx.step));
    ctx.notes.extend(crate::asked::narrower_said(project, ctx.step));
    ctx.notes.extend(crate::asked::plain_said(project, ctx.step));
    // Beside each edge, room for the whole bit on its last track, down to
    // its tip; and over the shape, where its material begins below the surface:
    // on the material's side as far as the bevel and the bit's body over it
    // reach, which the bit comes down over on its first layers.
    let gone = runs
        .iter()
        .map(|run| {
            let region = std::slice::from_ref(&run.shape.region);
            let width = run.aside + body + 0.2;
            let beside = match &run.shape.stretch {
                Some(stretch) => Gone::beside_along(&run.shape.region, run.side, width, run.bottom, stretch),
                None => Gone::beside(region, run.side, width, run.bottom),
            };
            if run.start > 0.0 {
                let reach = if run.side == Side::Inside {
                    plan_width(run.shape) + body + 0.2
                } else {
                    0.2
                };
                let over = offset(region, reach);
                // Along part of the rim, over its stretch alone.
                let over = match &run.shape.stretch {
                    Some(stretch) => {
                        let near = stroke(std::slice::from_ref(&stretch.points), false, plan_width(run.shape) + width);
                        over.iter().flat_map(|r| intersection(r, &near)).collect()
                    }
                    None => over,
                };
                beside.and(Gone::over(&over, run.start))
            } else {
                beside
            }
        })
        .reduce(Gone::and);
    // What it shapes: of an edge along part of its rim, its band.
    let pocket = shapes
        .iter()
        .flat_map(|s| match (&s.stretch, s.cut.side) {
            (Some(stretch), side) => stretch.band(&s.region, side.unwrap_or(Side::Outside), plan_width(s)),
            (None, _) => vec![s.region.clone()],
        })
        .collect();
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: bit.clone(),
        }],
        moves: path.finish(),
        pocket,
        gone,
        ..Cut::default()
    })
}

/// How wide a tied chamfer's edge is cut: the width typed for it, which the
/// shape's cut carries, or the part's.
fn plan_width(s: &TiedShape) -> f64 {
    s.cut.width.or(s.feature.edge.map(|e| e.width)).unwrap_or(0.0)
}

/// How a chamfer's edge is cut with `bit` on its cutting row, pass by pass.
fn edge_plan(
    bit: &Tool,
    cutting: &CuttingSettings,
    width: f64,
    tip_clearance: f64,
) -> Result<EdgePlan, String> {
    let shape = edge_bit(bit)
        .ok_or_else(|| format!("\"{}\" is not a V-bit or a corner-rounding bit.", bit.name))?;
    if matches!(shape, EdgeBit::Round { corner, .. } if corner <= 0.0) {
        return Err(format!(
            "\"{}\" has no corner radius. Give it in the tool list.",
            bit.name
        ));
    }
    chamfer::plan(
        &shape,
        &EdgeSpec {
            width,
            tip_clearance,
            stepdown: cutting.stepdown,
            groove: feeds::groove_area(bit, cutting.stepdown),
        },
    )
    .map_err(|reason| format!("\"{}\" cannot shape this edge. {reason}", bit.name))
}

/// For a chamfer: how its edge would be cut, pass by pass, with its bit on
/// its row. `None` for any other step, the reason when there is no plan.
pub fn chamfer_plan(project: &Project, step_id: &str) -> Option<Result<EdgePlan, String>> {
    let step = project.steps.iter().find(|j| j.id == step_id)?;
    let Task::Chamfer {
        width,
        tip_clearance,
        tool_id,
        ..
    } = &step.task
    else {
        return None;
    };
    // A chamfer tied to the model has a width to each edge, which its
    // panel shows shape by shape.
    if step.from_model.is_some() {
        return None;
    }
    let Some(bit) = tool_id
        .as_deref()
        .and_then(|id| project.tools.iter().find(|t| t.id == id))
    else {
        return Some(Err("Choose a V-bit or a corner-rounding bit.".into()));
    };
    let profile = step.row_profiles.get(&bit.id).map(String::as_str);
    let material = project.cut_material(step, false);
    let Some(row) = bit.cutting_row(material, profile) else {
        return Some(Err(format!(
            "\"{}\" has no cutting settings for {}.",
            bit.name,
            material_name(material)
        )));
    };
    let cutting = match step.cut_overrides.get(&bit.id) {
        Some(change) => change.apply(row),
        None => row.clone(),
    };
    if let Some(why) = stepdown_refused(bit, &cutting) {
        return Some(Err(why));
    }
    Some(edge_plan(bit, &cutting, *width, *tip_clearance))
}

/// How wide a bevel each tool cuts from one track, its tip `tip_clearance`
/// clear of the edge, mm, as a chamfer judges it
/// ([`chamfer::one_track_width`]): None for a tool that is no V-bit. What the
/// page asks to name a V-bit of the owner's tool list, which the core does
/// not see (`withOneTrackBit` in web/src/model/edgeBits.ts).
pub fn one_track_widths(tools: &[Tool], tip_clearance: f64) -> Vec<Option<f64>> {
    tools
        .iter()
        .map(|tool| match tool.kind {
            ToolKind::VBit => edge_bit(tool).map(|bit| chamfer::one_track_width(&bit, tip_clearance)),
            _ => None,
        })
        .collect()
}

/// A V-bit the project carries with the same angle that would cut a bevel
/// this wide from one track, on its row for the step's material: the
/// narrowest. The project carries only the tools its steps use; the page
/// names one of the owner's tool list where this finds none
/// (`withOneTrackBit` in web/src/model/edgeBits.ts).
fn one_track_bit<'a>(
    ctx: &Context<'a>,
    like: &Tool,
    width: f64,
    tip_clearance: f64,
) -> Option<&'a Tool> {
    let angle = like.tip_angle.unwrap_or(90.0);
    let project = ctx.project;
    project
        .tools
        .iter()
        .filter(|t| {
            t.kind == ToolKind::VBit
                && t.id != like.id
                && (t.tip_angle.unwrap_or(90.0) - angle).abs() < 0.5
                && t.cutting_row(ctx.material, None).is_some()
                && edge_bit(t).is_some_and(|b| width <= chamfer::one_track_width(&b, tip_clearance))
        })
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
}

/// A chamfer or a rounded edge: a V-bit or a corner-rounding bit taken along
/// the outlines of the shapes, on the side where the material has been cut away,
/// so that it shapes the top edge. The passes are planned in a section
/// through the edge (`ops::chamfer`). The edge lies `start` deep, where the
/// material above it is gone already, as on the floor of a pocket.
pub(super) fn chamfer(
    ctx: &mut Context,
    regions: &[Region],
    side: Side,
    width: f64,
    start: f64,
    tip_clearance: f64,
    tool_id: Option<&str>,
) -> Option<Cut> {
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    let rounding = chosen.is_some_and(|t| t.kind == ToolKind::CornerRound);
    // The plan checks the bit's reach itself: a wide bevel takes the tip
    // further down than the cutting edges reach, on purpose.
    ctx.depth = 0.0;
    let (bit, cutting) = ctx.tool(
        tool_id,
        if rounding {
            ToolKind::CornerRound
        } else {
            ToolKind::VBit
        },
        "a V-bit or a corner-rounding bit",
    )?;
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let plan = match edge_plan(bit, &cutting, width, tip_clearance) {
        Ok(plan) => plan,
        Err(reason) => {
            ctx.errors.push(reason);
            return None;
        }
    };
    let depth = plan.depth();
    let bottom = start + depth;
    if bottom >= ctx.project.base.thickness {
        ctx.errors.push(format!(
            "The bit's tip would run {} mm deep, but the stock is only {} mm thick.",
            num((bottom * 100.0).round() / 100.0),
            num(ctx.project.base.thickness)
        ));
        return None;
    }
    let toward = if side == Side::Inside { -1.0 } else { 1.0 };
    let tracks = plan.tracks();
    let mut runs: Vec<(Vec<Region>, &[f64])> = Vec::new();
    for region in regions {
        for (aside, depths) in &tracks {
            let track = offset(std::slice::from_ref(region), toward * aside);
            if track.is_empty() {
                ctx.errors.push(if *aside < 0.0 {
                    format!(
                        "One of the shapes is too narrow for a bevel {} mm wide.",
                        num(width)
                    )
                } else {
                    "One of the shapes is too small for the bit to run inside it.".into()
                });
                return None;
            }
            runs.push((track, depths));
        }
    }

    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    for (track, depths) in &runs {
        follow_depths(
            &mut path,
            track,
            depths,
            start,
            cutting.feed,
            cutting.plunge,
        );
    }

    let last = plan.passes.last()?;
    let where_to = format!(
        "{} mm {} the outline, {} mm deep",
        num((last.aside * 100.0).round() / 100.0),
        if side == Side::Inside {
            "inside"
        } else {
            "outside"
        },
        num((bottom * 100.0).round() / 100.0)
    );
    ctx.before.push(if rounding {
        format!(
            "Run this after the edge has been cut. The bit rounds the edge to its {} mm radius; its tip runs {where_to}, where it expects the material to be gone already. In uncut material it cuts a groove as wide as the bit instead.",
            num(depth)
        )
    } else {
        format!(
            "Run this after the edge has been cut. The V-bit's tip runs {where_to}, where it expects the material to be gone already; in uncut material it leaves a V-groove instead."
        )
    });
    ctx.notes.extend(crate::axis::crown_said(ctx.project, ctx.step));
    if plan.layers > 1 {
        let instead = one_track_bit(ctx, bit, width, tip_clearance)
            .map(|t| format!(" \"{}\" would cut it from one track.", t.name))
            .unwrap_or_default();
        ctx.notes.push(format!(
            "\"{}\" bevels {} mm from one track, so this {} mm bevel is cut in {} layers, {} times round each outline.{instead}",
            bit.name,
            num((plan.one_track * 100.0).floor() / 100.0),
            num(width),
            plan.layers,
            plan.passes.len()
        ));
    }
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: bit.clone(),
        }],
        moves: path.finish(),
        pocket: regions.to_vec(),
        // Room for the whole bit beside the edge on its last track, and a
        // little over for the grid the simulation runs on. Below the
        // surface, the material above the edge is gone on its other side too.
        gone: Some({
            let body = edge_bit(bit).map_or(bit.diameter / 2.0, |b| b.body_radius());
            let beside = Gone::beside(regions, side, last.aside + body + 0.2, bottom);
            // The shapes, and as far round them as the bit reaches: strips
            // would leave the sharp inside corners of the material that stays.
            if start > 0.0 {
                let reach = if side == Side::Inside {
                    body + 0.2
                } else {
                    0.2
                };
                beside.and(Gone::over(&offset(regions, reach), start))
            } else {
                beside
            }
        }),
        ..Cut::default()
    })
}
