//! A piece of a split area cut on its own, carried out through each mouth
//! into the piece beyond it where that one is cleared at least as deep, so
//! that the tool runs out through the mouth and leaves no round corner there
//! (see [`crate::pieces`]).
//!
//! A pocket on a part's outline keeps its tool inside each area it clears.
//! Where an area was split by height and its pieces are cut alike, they are
//! joined again ([`crate::pieces::joined_alike`]), or stand in one band, whose
//! areas are joined: the mouth is no wall to them. A piece cut alone, or to
//! other heights than the piece beyond its mouth, has the mouth's line for a
//! wall, and the tool leaves its radius in the two corners where the piece's
//! walls meet that line.
//!
//! Here such a piece takes in, for its band, the part of each neighbour
//! within the widest tool's diameter of the mouth (and [`MOUTH_ROOM`] more),
//! where the neighbour is cleared there through every height the piece cuts:
//!
//! - as a level, from where the piece's cut starts to no shallower an end,
//!   by this step, or by a pocket on the same outline before it in the list,
//!   left in the files and not one that clears down to the part, as
//!   [`crate::heights::outline_areas`] has that step cut it;
//! - or by a pocket on shapes of the same part, by this step or one before
//!   it in the list, tied to the model, left in the files and not one that
//!   clears down to the part: shapes that together cover what of the
//!   neighbour lies beside the mouth, each cut from no lower a start than
//!   the piece's and to no shallower an end, as a hole right through cut
//!   through is. What is taken in then lies within those shapes too.
//!
//! So every height the piece cuts in what it takes in is one the neighbour
//! is asked cleared through.
//!
//! - A neighbour cleared as a level that starts lower, as one typed to leave
//!   its top, is not taken into: the piece would cut, beside the mouth,
//!   heights the neighbour was to leave.
//! - Nor one cleared as a level that starts higher: its tool leaves its
//!   corners standing, and all of a part of it narrower than the tool, from
//!   its start down; the piece's tool, which comes down to its own lower
//!   start, would meet that material above where it starts to cut.
//!
//! What it takes in lies within the neighbour, within the stock, and touches
//! the mouth; it is cut no deeper than the neighbour is cleared. Where the
//! neighbour is not cut so, the mouth stays a wall: nothing of it is cut
//! that the user did not ask for.

use super::*;
use crate::heights::AreaCut;
use crate::pieces::whole_of;

/// How much farther than the widest tool's diameter a piece is carried past
/// its mouth, mm: more than the rounding of the arcs at the mouth's ends.
pub(super) const MOUTH_ROOM: f64 = 0.1;

/// Two heights nearer than this are one, mm, as the bands have it.
const SAME: f64 = 1e-9;

/// A point of a piece nearer the neighbour's rings than this lies on them,
/// mm: the pieces meet along lines through the same points.
const ON: f64 = 1e-6;

/// The areas a pocket on the outline `shape` clears, as `joined` holds them
/// after the pieces cut alike are joined again, each piece cut alone carried
/// out through its mouths into each neighbour cleared at least as deep (see
/// the module). `cleared` are the areas the step clears before they were
/// joined. What is not carried stays as it was, point for point.
pub(super) fn through_mouths(
    project: &Project,
    step: &Step,
    shape: u32,
    feature: &crate::project::Feature,
    cleared: &[AreaCut],
    mut joined: Vec<(AreaCut, Vec<String>)>,
) -> Vec<(AreaCut, Vec<String>)> {
    let alone = |(area, also): &(AreaCut, Vec<String>)| also.len() == 1 && whole_of(&area.key).is_some();
    if !joined.iter().any(alone) {
        return joined;
    }
    let Some(design) = &project.design else {
        return joined;
    };
    let reach = widest_tool(project, step);
    if reach <= 0.0 {
        return joined;
    }
    let reach = reach + MOUTH_ROOM;
    let (width, height) = design.placed_size();
    let stock = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    // What each pocket on the outline before it cuts, and the shapes of the
    // part that pockets clear, worked out once.
    let before: Vec<Vec<AreaCut>> = earlier_pockets(project, step, shape)
        .filter_map(|s| crate::heights::outline_areas(project, s, shape, feature, s.from_model.as_ref().map_or(0.0, |t| t.leave)).ok())
        .collect();
    let shapes = cleared_shapes(project, step, feature.model);
    for entry in joined.iter_mut() {
        if !alone(entry) {
            continue;
        }
        let area = &entry.0;
        let whole = whole_of(&area.key);
        let mut taken: Vec<Region> = Vec::new();
        for next in feature.areas.iter().filter(|a| a.key != area.key && whole_of(&a.key) == whole) {
            // Cut alike in this step, it stands in the same band: the band's
            // areas joined leave no wall at the mouth.
            let here = cleared.iter().find(|c| c.key == next.key);
            if here.is_some_and(|n| (n.start - area.start).abs() < SAME && (n.depth - area.depth).abs() < SAME) {
                continue;
            }
            // Its cut starts where the piece's does and ends no shallower
            // (starts and depths are mm below the surface).
            let covers = |n: &AreaCut| (n.start - area.start).abs() < SAME && n.depth >= area.depth - SAME;
            let beyond = here.into_iter().chain(before.iter().filter_map(|cuts| cuts.iter().find(|c| c.key == next.key)));
            let region = design.placed_area(next).region();
            if beyond.into_iter().any(covers) {
                taken.extend(beyond_the_mouth(&area.region, &region, reach, &stock));
                continue;
            }
            // Or the part's shapes cleared through the piece's heights.
            let through: Vec<Region> = shapes
                .iter()
                .filter(|s| s.start <= area.start + SAME && s.end >= area.depth - SAME)
                .map(|s| s.region.clone())
                .collect();
            taken.extend(beyond_into_shapes(&area.region, &region, &through, reach, &stock));
        }
        if taken.is_empty() {
            continue;
        }
        taken.push(area.region.clone());
        // One area still, or left as it was.
        let mut carried = union(&taken);
        if carried.len() == 1 {
            entry.0.region = carried.remove(0);
        }
    }
    joined
}

/// A shape of a part that a pocket clears: where it lies on the stock, and
/// from how deep to how deep it is cut, mm below the stock's surface; the
/// end of a cut right through the stock past any.
struct ClearedShape {
    region: Region,
    start: f64,
    end: f64,
}

/// The shapes of the part `model`, but its outlines, that pockets clear:
/// this step, and those before it in the list tied to the model, left in
/// the files and not ones that clear down to the part, each as
/// [`crate::heights::shape_cuts`] has it cut them. A step those refuse
/// clears nothing.
fn cleared_shapes(project: &Project, step: &Step, model: u32) -> Vec<ClearedShape> {
    let Some(design) = &project.design else {
        return Vec::new();
    };
    let upto = project.steps.iter().position(|s| s.id == step.id).map_or(0, |at| at + 1);
    let mut out = Vec::new();
    let pockets = project.steps[..upto].iter().filter(|s| {
        !s.suppressed && matches!(s.task, Task::Pocket { .. }) && s.from_model.as_ref().is_some_and(|tie| tie.to_model.is_none())
    });
    for s in pockets {
        let Ok(cuts) = crate::heights::shape_cuts(project, s) else {
            continue;
        };
        for cut in cuts.iter().filter(|c| c.nothing_to_cut.is_none()) {
            let ours = design
                .regions
                .iter()
                .find(|r| r.id == cut.shape)
                .and_then(|r| r.feature.as_ref())
                .is_some_and(|f| f.model == model && f.kind != FeatureKind::Outline);
            let end = match (cut.depth, cut.through) {
                (Some(depth), _) => depth,
                (None, true) => f64::INFINITY,
                (None, false) => continue,
            };
            if ours {
                out.extend(design.placed_regions(&[cut.shape]).into_iter().map(|region| ClearedShape { region, start: cut.start, end }));
            }
        }
    }
    out
}

/// What `piece` takes in of its neighbour `next` past the lines they meet
/// along, as [`beyond_the_mouth`], where `shapes`, cleared through every
/// height the piece cuts, cover what of the neighbour lies within `reach`
/// of those lines and within the stock, but for slivers narrower than
/// [`crate::pieces::WALL`] where their outlines and the neighbour's part:
/// and then only what lies within the piece or within that of those shapes.
/// Nothing where they do not cover it.
pub(super) fn beyond_into_shapes(piece: &Region, next: &Region, shapes: &[Region], reach: f64, stock: &Region) -> Vec<Region> {
    let lines = mouths(piece, next);
    if lines.is_empty() || shapes.is_empty() {
        return Vec::new();
    }
    let near = union(&lines.iter().map(|&(a, b)| capsule(a, b, reach)).collect::<Vec<_>>());
    let beside: Vec<Region> = intersection(next, &near).iter().flat_map(|r| intersection(r, std::slice::from_ref(stock))).collect();
    let uncovered: Vec<Region> = beside.iter().flat_map(|r| difference(r, shapes)).collect();
    if open(&uncovered, crate::pieces::WALL / 2.0).iter().any(|r| r.area() > SLIVER_AREA) {
        return Vec::new();
    }
    // The shapes grown by as much, so that the hair their outlines and the
    // piece's leave at the mouth does not part the two.
    let within: Vec<Region> = union(&std::iter::once(piece.clone()).chain(offset(shapes, crate::pieces::WALL)).collect::<Vec<_>>());
    let middles: Vec<Point> = lines.iter().map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]).collect();
    beyond_the_mouth(piece, next, reach, stock)
        .iter()
        .flat_map(|r| intersection(r, &within))
        .filter(|r| r.area() > SLIVER_AREA)
        .filter(|r| middles.iter().any(|m| r.contains(*m) && r.distance_to_boundary(*m) > 1e-3))
        .collect()
}

/// The widest of the step's end mills, mm across; 0 with none.
fn widest_tool(project: &Project, step: &Step) -> f64 {
    match &step.task {
        Task::Pocket { clearing_tool_ids, .. } => clearing_tool_ids
            .iter()
            .filter_map(|id| project.tools.iter().find(|t| &t.id == id))
            .map(|t| t.diameter)
            .filter(|d| d.is_finite() && *d > 0.0)
            .fold(0.0, f64::max),
        _ => 0.0,
    }
}

/// The pockets on the outline `shape` before `step` in the list that clear
/// its areas level by level: tied to the model, left in the files, and not
/// one that clears down to the part.
fn earlier_pockets<'a>(project: &'a Project, step: &'a Step, shape: u32) -> impl Iterator<Item = &'a Step> {
    project.steps.iter().take_while(move |s| s.id != step.id).filter(move |s| {
        !s.suppressed
            && matches!(s.task, Task::Pocket { .. })
            && s.from_model.as_ref().is_some_and(|tie| tie.to_model.is_none())
            && s.region_ids.contains(&shape)
    })
}

/// The lines along which `piece` meets `next`: each edge of the piece's
/// rings that lies on the rings of the neighbour from end to end.
pub(super) fn mouths(piece: &Region, next: &Region) -> Vec<(Point, Point)> {
    let on = |p: Point| next.distance_to_boundary(p) <= ON;
    let mut out = Vec::new();
    for ring in piece.rings() {
        let n = ring.len();
        for k in 0..n {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            if distance(a, b) > ON && on(a) && on(b) && on(middle) {
                out.push((a, b));
            }
        }
    }
    out
}

/// What `piece` takes in of its neighbour `next` past the lines they meet
/// along, with its own side of them: what of the two lies within `reach` of
/// them and within the stock, in the pieces that lie across them. Taken with
/// the piece's side, it overlaps the piece, and the two join into one area
/// however the lines are rounded. Nothing where they do not meet.
pub(super) fn beyond_the_mouth(piece: &Region, next: &Region, reach: f64, stock: &Region) -> Vec<Region> {
    let lines = mouths(piece, next);
    if lines.is_empty() {
        return Vec::new();
    }
    let near = union(&lines.iter().map(|&(a, b)| capsule(a, b, reach)).collect::<Vec<_>>());
    let middles: Vec<Point> = lines.iter().map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]).collect();
    union(&[piece.clone(), next.clone()])
        .iter()
        .flat_map(|both| intersection(both, &near))
        .flat_map(|r| intersection(&r, std::slice::from_ref(stock)))
        .filter(|r| r.area() > SLIVER_AREA)
        .filter(|r| middles.iter().any(|m| r.contains(*m) && r.distance_to_boundary(*m) > 1e-3))
        .collect()
}

/// The points within `reach` of the line from `a` to `b`, as a polygon
/// inside that: half circles of [`ARC_SIDES`] sides round each end.
fn capsule(a: Point, b: Point, reach: f64) -> Region {
    let length = distance(a, b);
    let d = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    let angle = d[1].atan2(d[0]);
    let mut ring = Vec::with_capacity(2 * ARC_SIDES + 2);
    for (centre, from) in [(b, angle - std::f64::consts::FRAC_PI_2), (a, angle + std::f64::consts::FRAC_PI_2)] {
        for k in 0..=ARC_SIDES {
            let t = from + std::f64::consts::PI * k as f64 / ARC_SIDES as f64;
            ring.push([centre[0] + reach * t.cos(), centre[1] + reach * t.sin()]);
        }
    }
    Region::new(ring)
}

/// The sides of each half circle of [`capsule`]: of a reach of 6 mm, its
/// sides come within 0.02 mm of the circle.
const ARC_SIDES: usize = 24;
