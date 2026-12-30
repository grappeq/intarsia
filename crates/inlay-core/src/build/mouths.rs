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
//!   left in the files, not one that clears down to the part, and one whose
//!   files can be made, as [`crate::heights::outline_areas`] has that step
//!   cut it;
//! - or by a pocket on shapes of the same part, by this step or one before
//!   it in the list, tied to the model, left in the files, not one that
//!   clears down to the part, and one whose files can be made: shapes that
//!   together cover what of the neighbour lies beside the mouth, each cut
//!   from no lower a start than the piece's and to no shallower an end, as a
//!   hole right through cut through is. What is taken in then lies within
//!   those shapes too. One before it on an earlier side counts as well
//!   ([`super::other_sides`]): from the same face as it was cut, or from the
//!   face opposite where it was cut right through.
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
//! - Of a neighbour cleared by an earlier step, what that step's tools could
//!   not reach is not taken into: the corners its smallest end mill rounds,
//!   a part of it narrower than that tool, all of it where no tool fits
//!   ([`left_by`]). That material stands from where the earlier cut started,
//!   which for a shape may be above where the piece starts. A step finishes
//!   its own walls, so it leaves no allowance on them.
//!
//! What it takes in lies within the neighbour, within the stock, and touches
//! the mouth; it is cut no deeper than the neighbour is cleared. Where the
//! neighbour is not cut so, the mouth stays a wall: nothing of it is cut
//! that the user did not ask for.

use std::cell::RefCell;
use std::collections::HashMap;

use super::*;
use crate::axis::WholeStock;
use crate::heights::AreaCut;
use crate::pieces::{whole_of, WALL};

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
    let (Some(design), Some(stock)) = (&project.design, WholeStock::of(project)) else {
        return joined;
    };
    let reach = widest_tool(project, step);
    if reach <= 0.0 {
        return joined;
    }
    let reach = reach + MOUTH_ROOM;
    let others = super::tied::other_outlines(design, shape);
    let _remembered = Remembered::here();
    // What each pocket on the outline before it cuts, and the shapes of the
    // part that pockets clear, worked out once; whether a step's files can
    // be made, only where it counts.
    let before: Vec<(&Step, Vec<AreaCut>)> = earlier_pockets(project, step, shape)
        .filter_map(|s| {
            let leave = s.from_model.as_ref().map_or(0.0, |t| t.leave);
            crate::heights::outline_areas(project, s, shape, feature, leave).ok().map(|cuts| (s, cuts))
        })
        .collect();
    let list = super::other_sides::the_list(step);
    let mut shapes = cleared_shapes(project, step, feature.model, stock.region());
    if let Some((list, index)) = &list {
        shapes.extend(super::other_sides::cleared_on_other_sides(list, *index, feature.model, design.placed_size()));
    }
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
            let region = design.placed_area(next).region();
            // By this step, whose tools are the piece's own: nothing of what
            // they reach is left. By one before it: not what its tools left.
            let as_level: Option<Vec<Region>> = if here.is_some_and(covers) {
                Some(Vec::new())
            } else {
                before.iter().find_map(|(s, cuts)| {
                    let cut = cuts.iter().find(|c| c.key == next.key && covers(c))?;
                    let radius = smallest_end_mill(project, s)? / 2.0;
                    if !made(project, s) {
                        return None;
                    }
                    let lies: Vec<Region> = stock
                        .keeps(&cut.region)
                        .iter()
                        .flat_map(|r| difference(r, &others))
                        .collect();
                    Some(left_by(&lies, radius))
                })
            };
            if let Some(left) = as_level {
                taken.extend(beyond_the_mouth(&area.region, &region, reach, stock.region(), &left));
                continue;
            }
            // Or the part's shapes cleared through the piece's heights, by
            // steps whose files can be made.
            let near = near_the_mouths(&area.region, &region, reach);
            let through: Vec<&ClearedShape> = shapes
                .iter()
                .filter(|s| s.start <= area.start + SAME && s.end >= area.depth - SAME)
                .filter(|s| !near.is_empty() && !intersection(&s.region, &near).is_empty())
                .filter(|s| (std::ptr::eq(s.of, project) && s.by.id == step.id) || made(s.of, s.by))
                .collect();
            let regions: Vec<Region> = through.iter().map(|s| s.region.clone()).collect();
            let left: Vec<Region> = through.iter().flat_map(|s| s.left.iter().cloned()).collect();
            taken.extend(beyond_into_shapes(&area.region, &region, &regions, &left, reach, stock.region()));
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

thread_local! {
    /// Of each step whose files a run-out counts on, whether they can be
    /// made: kept while one step's run-outs are worked out, and those of the
    /// steps that are built for it, so that none is built twice for it.
    static MADE: RefCell<Option<HashMap<(usize, String), bool>>> = const { RefCell::new(None) };
}

/// Keeps [`MADE`] while it lives, where it began it.
struct Remembered(bool);

impl Remembered {
    fn here() -> Remembered {
        Remembered(MADE.with(|m| {
            let mut m = m.borrow_mut();
            let began = m.is_none();
            if began {
                *m = Some(HashMap::new());
            }
            began
        }))
    }
}

impl Drop for Remembered {
    fn drop(&mut self) {
        if self.0 {
            MADE.with(|m| *m.borrow_mut() = None);
        }
    }
}

/// Whether the files of `step`, before the step built, can be made: one
/// whose tools, setup or shapes are refused cuts nothing, and clears nothing
/// a piece may run out into. Built as the step's own file is built alone,
/// with nobody told how far it is.
fn made(project: &Project, step: &Step) -> bool {
    // Of this project: a step of the same id in another is another step.
    let key = (project as *const Project as usize, step.id.clone());
    if let Some(known) = MADE.with(|m| m.borrow().as_ref().and_then(|m| m.get(&key).copied())) {
        return known;
    }
    let ok = progress::watch(|_| {}, || build(project, &step.id, Part::Pocket).is_ok());
    MADE.with(|m| {
        if let Some(m) = m.borrow_mut().as_mut() {
            m.insert(key, ok);
        }
    });
    ok
}

/// What a step whose smallest end mill is `radius` round leaves of
/// `regions` it clears: what that tool cannot reach from inside them, its
/// corners and what of them is narrower than it, grown by [`WALL`] for the
/// rounding of the arcs. Slivers narrower than twice [`WALL`] along the walls
/// are none: what the offsets leave where a wall is reached.
pub(super) fn left_by(regions: &[Region], radius: f64) -> Vec<Region> {
    let reached = open(regions, radius);
    let missed: Vec<Region> = regions.iter().flat_map(|r| difference(r, &reached)).collect();
    offset(&open(&missed, WALL), WALL)
}

/// A shape of a part that a pocket clears: where it lies on the stock, from
/// how deep to how deep it is cut, mm below the stock's surface, the end of
/// a cut right through the stock past any; what of it the step's tools
/// leave ([`left_by`]), and the step, of the project `of` it is built from.
pub(super) struct ClearedShape<'a> {
    pub(super) region: Region,
    pub(super) start: f64,
    pub(super) end: f64,
    pub(super) left: Vec<Region>,
    pub(super) of: &'a Project,
    pub(super) by: &'a Step,
}

/// The shapes of the part `model`, but its outlines, that pockets clear:
/// this step, and those before it in the list tied to the model, left in
/// the files and not ones that clear down to the part, each as
/// [`crate::heights::shape_cuts`] has it cut them. A step those refuse, or
/// with no end mill known, clears nothing.
fn cleared_shapes<'a>(project: &'a Project, step: &Step, model: u32, stock: &Region) -> Vec<ClearedShape<'a>> {
    let upto = project.steps.iter().position(|s| s.id == step.id).map_or(0, |at| at + 1);
    project.steps[..upto]
        .iter()
        .filter(|s| !s.suppressed && clears_shapes(s))
        .flat_map(|s| shapes_cleared_by(project, s, model, stock))
        .collect()
}

/// Whether `step` is a pocket tied to the model that does not clear down to
/// the part: one whose shapes [`shapes_cleared_by`] reads.
pub(super) fn clears_shapes(step: &Step) -> bool {
    matches!(step.task, Task::Pocket { .. }) && step.from_model.as_ref().is_some_and(|tie| tie.to_model.is_none())
}

/// The places in the list of the pockets above step `index` that its own cuts may hang on: a
/// piece of a split area that it cuts runs out into what they clear, where their files can be
/// made. None for a step that cuts no such piece.
pub(crate) fn may_run_out_into(project: &Project, index: usize) -> Vec<usize> {
    let step = &project.steps[index];
    let pieces = |r: &crate::project::DesignRegion| {
        step.region_ids.contains(&r.id) && r.feature.as_ref().is_some_and(|f| f.areas.iter().any(|a| whole_of(&a.key).is_some()))
    };
    if !clears_shapes(step) || !project.design.iter().flat_map(|d| &d.regions).any(pieces) {
        return Vec::new();
    }
    (0..index).filter(|&at| !project.steps[at].suppressed && clears_shapes(&project.steps[at])).collect()
}

/// The shapes of the part `model`, but its outlines, that the pocket `s`
/// clears, as [`cleared_shapes`] has them: nothing where
/// [`crate::heights::shape_cuts`] refuses it or it has no end mill known.
pub(super) fn shapes_cleared_by<'a>(project: &'a Project, s: &'a Step, model: u32, stock: &Region) -> Vec<ClearedShape<'a>> {
    let Some(design) = &project.design else {
        return Vec::new();
    };
    let own = super::tied::outlines_of(design, model, true);
    let others = super::tied::outlines_of(design, model, false);
    let mut out = Vec::new();
    let Ok(cuts) = crate::heights::shape_cuts(project, s) else {
        return out;
    };
    let Some(diameter) = smallest_end_mill(project, s) else {
        return out;
    };
    let inside = s.from_model.as_ref().is_some_and(|tie| tie.margin == 0.0);
    for cut in cuts.iter().filter(|c| c.nothing_to_cut.is_none()) {
        let Some(feature) = design.regions.iter().find(|r| r.id == cut.shape).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        if feature.model != model || feature.kind == FeatureKind::Outline {
            continue;
        }
        let end = match (cut.depth, cut.through) {
            (Some(depth), _) => depth,
            (None, true) => f64::INFINITY,
            (None, false) => continue,
        };
        for region in design.placed_regions(&[cut.shape]) {
            // As the step cuts it: within the stock, within the part
            // where it runs past its edge and the step keeps inside,
            // and off the other parts.
            let mut lies = intersection(&region, std::slice::from_ref(stock));
            if feature.open.is_some() && inside {
                lies = lies.iter().flat_map(|r| intersection(r, &own)).collect();
            }
            if !others.is_empty() {
                lies = lies.iter().flat_map(|r| difference(r, &others)).collect();
            }
            let left = left_by(&lies, diameter / 2.0);
            out.push(ClearedShape { region, start: cut.start, end, left, of: project, by: s });
        }
    }
    out
}

/// What `piece` takes in of its neighbour `next` past the lines they meet
/// along, as [`beyond_the_mouth`], where `shapes`, cleared through every
/// height the piece cuts, cover what of the neighbour lies within `reach`
/// of those lines and within the stock, but for slivers narrower than
/// [`WALL`] where their outlines and the neighbour's part: and then only
/// what lies within the piece or within those shapes grown by [`WALL`], and
/// not in `left`, what the steps that cleared them left. Nothing where they
/// do not cover it.
///
/// Grown by [`WALL`], so that the hair their outlines and the piece's leave
/// at the mouth does not part the two: what is taken lies within the
/// neighbour all the same, and passes a shape's edge only where the
/// neighbour does, by no more than the rounding of a wall.
pub(super) fn beyond_into_shapes(piece: &Region, next: &Region, shapes: &[Region], left: &[Region], reach: f64, stock: &Region) -> Vec<Region> {
    let near = near_the_mouths(piece, next, reach);
    if near.is_empty() || shapes.is_empty() {
        return Vec::new();
    }
    let beside: Vec<Region> = intersection(next, &near).iter().flat_map(|r| intersection(r, std::slice::from_ref(stock))).collect();
    let uncovered: Vec<Region> = beside.iter().flat_map(|r| difference(r, shapes)).collect();
    if open(&uncovered, WALL / 2.0).iter().any(|r| r.area() > SLIVER_AREA) {
        return Vec::new();
    }
    let within: Vec<Region> = union(&std::iter::once(piece.clone()).chain(offset(shapes, WALL)).collect::<Vec<_>>());
    let carried: Vec<Region> = beyond_the_mouth(piece, next, reach, stock, &[]).iter().flat_map(|r| intersection(r, &within)).collect();
    touching_the_mouth(piece, next, carried, left)
}

/// The widest of the step's end mills, mm across; 0 with none.
fn widest_tool(project: &Project, step: &Step) -> f64 {
    end_mills_of(project, step).fold(0.0, f64::max)
}

/// The smallest of the step's end mills, mm across: the one that finishes
/// its walls and reaches wherever the others do. None with none.
fn smallest_end_mill(project: &Project, step: &Step) -> Option<f64> {
    end_mills_of(project, step).reduce(f64::min)
}

/// How wide each of a pocket's end mills known to the project is, mm.
fn end_mills_of<'a>(project: &'a Project, step: &'a Step) -> impl Iterator<Item = f64> + 'a {
    let ids: &[String] = match &step.task {
        Task::Pocket { clearing_tool_ids, .. } => clearing_tool_ids,
        _ => &[],
    };
    ids.iter()
        .filter_map(|id| project.tools.iter().find(|t| &t.id == id))
        .map(|t| t.diameter)
        .filter(|d| d.is_finite() && *d > 0.0)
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

/// What lies within `reach` of the lines along which `piece` meets `next`:
/// nothing where they do not meet.
fn near_the_mouths(piece: &Region, next: &Region, reach: f64) -> Vec<Region> {
    let lines = mouths(piece, next);
    union(&lines.iter().map(|&(a, b)| capsule(a, b, reach)).collect::<Vec<_>>())
}

/// What `piece` takes in of its neighbour `next` past the lines they meet
/// along, with its own side of them: what of the two lies within `reach` of
/// them and within the stock, and not in `left`, in the pieces that lie
/// across them. Taken with the piece's side, it overlaps the piece, and the
/// two join into one area however the lines are rounded. Nothing where they
/// do not meet.
pub(super) fn beyond_the_mouth(piece: &Region, next: &Region, reach: f64, stock: &Region, left: &[Region]) -> Vec<Region> {
    let near = near_the_mouths(piece, next, reach);
    if near.is_empty() {
        return Vec::new();
    }
    let carried: Vec<Region> = union(&[piece.clone(), next.clone()])
        .iter()
        .flat_map(|both| intersection(both, &near))
        .flat_map(|r| intersection(&r, std::slice::from_ref(stock)))
        .collect();
    touching_the_mouth(piece, next, carried, left)
}

/// Of `carried`, what is not in `left`, in the pieces that lie across the
/// middle of a line along which `piece` meets `next`.
fn touching_the_mouth(piece: &Region, next: &Region, carried: Vec<Region>, left: &[Region]) -> Vec<Region> {
    let middles: Vec<Point> = mouths(piece, next).iter().map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]).collect();
    let kept: Vec<Region> = if left.is_empty() { carried } else { carried.iter().flat_map(|r| difference(r, left)).collect() };
    kept.into_iter()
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
