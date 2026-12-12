//! Area clearing with a flat end mill: removes everything the tool can reach
//! inside a set of regions, down to a flat floor.
//!
//! The tool follows rings parallel to the boundary, from the middle outwards,
//! one depth pass at a time. The outermost ring puts the tool's edge exactly
//! on the boundary, so inside corners come out rounded to the tool's radius.
//!
//! A second, smaller tool can follow a larger one: it then works only where
//! its edge reaches material the tools before it left (rest machining).

use crate::geom::boolean::{difference, intersection, union};
use crate::geom::offset::{offset, open};
use crate::geom::{distance, point_segment_distance, Point, Region, Ring};
use crate::ops::{light_finish, pass_count};
use crate::project::PassDirection;
use crate::toolpath::{PathBuilder, P3, THIN_TOLERANCE};

#[derive(Debug, Clone, PartialEq)]
pub struct ClearParams {
    pub tool_diameter: f64,
    /// Depth of the floor below Z0. Positive.
    pub depth: f64,
    /// How deep the first pass starts: the material above it, where the tool
    /// runs, is gone already. 0 to start at the surface.
    pub start: f64,
    /// Sideways distance between rings, mm.
    pub stepover: f64,
    /// Largest depth per pass, mm.
    pub stepdown: f64,
    /// Feed while cutting sideways, mm/min.
    pub feed: f64,
    /// Feed while cutting straight down, mm/min.
    pub plunge: f64,
    /// Depth gained per mm of travel when the tool goes down into material along
    /// its path. 0 to plunge straight down.
    pub ramp: f64,
    /// Go down round a helix, at the slope of `ramp`, where there is room for
    /// one, instead of along the path: see [`go_down`]. Area clearing only.
    pub helix: bool,
}

impl ClearParams {
    /// How much is cut, from the start down to the floor, mm.
    fn cut(&self) -> f64 {
        self.depth - self.start
    }

    /// The height of the floor after `pass` of `passes` equal passes: the
    /// start after none, the floor after all.
    fn level(&self, pass: usize, passes: usize) -> f64 {
        -(self.start + self.cut() * pass as f64 / passes as f64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClearError {
    /// No part of the regions is wide enough for the tool.
    ToolTooWide,
}

/// Leftover material thinner than twice this is not worth a visit: it is the
/// rounding of curves, not something a tool before left standing, mm.
const REST_SLIVER: f64 = 0.02;

/// How much further than its radius from leftover material the tool's centre is
/// still sent, so that rounding never keeps it off a wall it has to follow, mm.
const REST_MARGIN: f64 = 0.05;

/// Appends the clearing moves for `regions` to `path`. The tool must already
/// be loaded and spinning. Returns the area the tool's edge reaches, i.e. the
/// pocket that results.
pub fn clear(
    path: &mut PathBuilder,
    regions: &[Region],
    p: &ClearParams,
) -> Result<Vec<Region>, ClearError> {
    let centres = centres(regions, &[], p.tool_diameter);
    if centres.is_empty() {
        return Err(ClearError::ToolTooWide);
    }
    Ok(clear_centres(path, &centres, p))
}

/// Where the centre of a tool of this diameter has to go to clear `regions`,
/// given that `already` has been cut to full depth by the tools before it.
/// The tool's edge stays inside `regions`. Empty when the tool fits nowhere,
/// or when nothing it can reach is left.
pub fn centres(regions: &[Region], already: &[Region], tool_diameter: f64) -> Vec<Region> {
    let radius = tool_diameter / 2.0;
    let mut out = Vec::new();
    // One separate area at a time, so the tool finishes one before the next.
    for region in regions {
        let allowed = offset(std::slice::from_ref(region), -radius);
        if already.is_empty() || allowed.is_empty() {
            out.extend(allowed);
            continue;
        }
        // What this tool's edge can reach, less what is gone already.
        let rest: Vec<Region> = offset(&allowed, radius)
            .iter()
            .flat_map(|r| difference(r, already))
            .collect();
        let rest = open(&rest, REST_SLIVER);
        if rest.is_empty() {
            continue;
        }
        // The tool only cuts while its centre is within its radius of that.
        let near = offset(&rest, radius + REST_MARGIN);
        out.extend(allowed.iter().flat_map(|a| intersection(a, &near)));
    }
    out
}

/// Clears with the tool's centre kept inside `centres`, one separate area at
/// a time to full depth, so the tool does not hop between areas after every
/// ring. Returns the area the tool's edge reaches.
pub fn clear_centres(path: &mut PathBuilder, centres: &[Region], p: &ClearParams) -> Vec<Region> {
    for area in centres {
        clear_one(path, area, p);
    }
    offset(centres, p.tool_diameter / 2.0)
}

/// A run shorter than this is not worth ramping along: the tool plunges, mm.
const MIN_RAMP_RUN: f64 = 0.5;

/// How far outside its area the edge of a finishing tool may stray going from
/// one scrap of a track to the next at depth, and how closely that way is
/// checked, mm.
const TRACK_SLACK: f64 = 0.02;

/// How finely [`straight_run`] first looks along each direction, mm.
const RUN_SCAN: f64 = 0.1;

/// The longest straight run up to `length` mm that ends at `end` and keeps
/// the edge of a tool `radius` wide within `area` (see [`keeps_within`]),
/// as a run for [`ramp_in`]: one of the directions every 5°, looked along
/// first in `within`, the area so shrunk. Just `end` when none is
/// [`MIN_RAMP_RUN`] long.
fn straight_run(within: &[Region], area: &[Region], radius: f64, end: Point, length: f64) -> Vec<Point> {
    let shortest = MIN_RAMP_RUN + 1e-6;
    if length < shortest {
        return vec![end];
    }
    let inside = |q: Point| within.iter().any(|r| r.contains(q));
    let at = |d: Point, s: f64| [end[0] - d[0] * s, end[1] - d[1] * s];
    // Roughly how far each direction goes, longest first.
    let steps = (length / RUN_SCAN).ceil() as usize;
    let mut found: Vec<(f64, Point)> = (0..72)
        .map(|k| {
            let a = (k as f64 * 5.0).to_radians();
            let d = [a.cos(), a.sin()];
            let reached = (1..=steps)
                .map(|i| (i as f64 * RUN_SCAN).min(length))
                .take_while(|s| inside(at(d, *s)))
                .last()
                .unwrap_or(0.0);
            (reached, d)
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Then closely, shortening it until it holds, and never so short that
    // the rounding of its length leaves it under what is ramped along.
    for (reached, d) in found {
        let mut j = (reached / RUN_SCAN).round() as usize;
        while j as f64 * RUN_SCAN >= shortest {
            let s = (j as f64 * RUN_SCAN).min(length);
            if keeps_within(area, radius, end, at(d, s)) {
                return vec![at(d, s), end];
            }
            j -= 1;
        }
    }
    vec![end]
}

/// True when the tool's centre can go straight from `a` to `b` with its edge
/// no more than [`TRACK_SLACK`] outside `area`, checked every that much and
/// against the area itself, which the offsets only come near.
fn keeps_within(area: &[Region], radius: f64, a: Point, b: Point) -> bool {
    let fits = |q: Point| {
        area.iter()
            .any(|r| r.contains(q) && r.distance_to_boundary(q) >= radius - TRACK_SLACK)
    };
    let n = (distance(a, b) / TRACK_SLACK).ceil().max(1.0) as usize;
    (1..=n).all(|i| {
        let t = i as f64 / n as f64;
        fits([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
    })
}

/// The length of a closed ring, mm.
fn perimeter(ring: &Ring) -> f64 {
    let n = ring.len();
    (0..n).map(|i| distance(ring[i], ring[(i + 1) % n])).sum()
}

/// Takes the tool from `top` down to `z` so that it arrives at the end of
/// `run`, descending along the run instead of straight down: `slope` is the
/// depth gained per mm. Where the run is too short for that, the tool goes
/// back and forth along it. No more than the last `limit` mm of the run are
/// used. With no slope, or hardly any run, the tool plunges at the run's end.
/// Along the ramp it moves at `feed`, or slower where that would take it down
/// faster than `plunge`.
///
/// The run must lie where the tool is about to cut at `z` anyway, and
/// everything along it must already be cut down to `top`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ramp_in(
    path: &mut PathBuilder,
    run: &[Point],
    top: f64,
    z: f64,
    slope: f64,
    limit: f64,
    feed: f64,
    plunge: f64,
) {
    let Some(&entry) = run.last() else { return };
    let total: f64 = run.windows(2).map(|w| distance(w[0], w[1])).sum();
    let drop = top - z;
    let usable = total.min(limit);
    // Already in the cut at the entry: no need to lift out of it first.
    let continuing = path
        .position()
        .is_some_and(|pos| distance([pos[0], pos[1]], entry) < 1e-6 && pos[2] <= top + 1e-9);
    if slope <= 0.0 || usable < MIN_RAMP_RUN || drop <= 1e-9 {
        if !continuing {
            path.rapid_to(entry, top + path.clearance());
        }
        path.feed_to([entry[0], entry[1], z], plunge);
        return;
    }
    // The last leg runs towards the entry. With an even number of legs the
    // first one starts there too, which is where a tool already in the cut
    // is: its legs are then shorter, so that the way down is no longer.
    let needed = drop / slope;
    let mut leg = needed.min(usable);
    let mut legs = (needed / leg - 1e-9).ceil().max(1.0) as usize;
    if continuing && legs % 2 == 1 {
        legs += 1;
        leg = (needed / legs as f64).min(usable);
    }
    // The last `leg` mm of the run, from its far end to the entry.
    let mut points = vec![entry];
    let mut left = leg;
    for i in (1..run.len()).rev() {
        let (a, b) = (run[i - 1], run[i]);
        let d = distance(a, b);
        if d >= left {
            let t = if d > 0.0 { left / d } else { 0.0 };
            points.push([b[0] + (a[0] - b[0]) * t, b[1] + (a[1] - b[1]) * t]);
            break;
        }
        points.push(a);
        left -= d;
    }
    points.reverse();

    let mut forward = legs % 2 == 1;
    let first = if forward { points[0] } else { entry };
    if !continuing {
        path.rapid_to(first, top + path.clearance());
    }
    path.feed_to([first[0], first[1], top], plunge);
    let whole = leg * legs as f64;
    // As fast along the ramp as takes the tool down no faster than it plunges.
    let steep = drop / whole;
    let feed = feed.min(plunge * (1.0 + steep * steep).sqrt() / steep);
    let mut done = 0.0;
    for _ in 0..legs {
        let mut order = points.clone();
        if !forward {
            order.reverse();
        }
        for w in order.windows(2) {
            done += distance(w[0], w[1]);
            let height = top - drop * (done / whole).min(1.0);
            path.feed_to([w[1][0], w[1][1], height], feed);
        }
        forward = !forward;
    }
    path.feed_to([entry[0], entry[1], z], plunge);
}

/// The widest circle the tool's centre goes round on its way down a helix,
/// as a share of the tool's diameter: the hole the tool opens is then 1.9
/// tool widths across, and no core is left standing in its middle, which
/// there would be round a circle wider than the tool.
pub const HELIX_WIDEST: f64 = 0.9;

/// The narrowest circle tried, as a share of the tool's diameter. Where not
/// even that fits, the tool goes down as it would without the helix.
pub const HELIX_NARROWEST: f64 = 0.5;

/// How many circles are tried, from [`HELIX_WIDEST`] to [`HELIX_NARROWEST`]
/// in even steps: 0.9, 0.8, 0.7, 0.6 and 0.5 tool widths across.
const HELIX_SIZES: usize = 5;

/// How far back along its way in the tool may end a helix that does not fit
/// where that way ends, as a share of the tool's diameter: it then goes on
/// along the way to its end at depth, over what it cuts there anyway. Enough
/// for a circle in a corner, where side-to-side passes begin.
pub const HELIX_BACK: f64 = 1.0;

/// How many places along that stretch past the end of the way in are tried,
/// at even steps.
const HELIX_BACK_STEPS: usize = 8;

/// The most turns a helix takes. One that would take more, at a ramp angle
/// a hair over 0, does not fit: the tool goes down there as without the
/// helix. Titanium's 1° with a 1 mm tool and a 1 mm drop is some 20 turns.
pub const HELIX_MOST_TURNS: f64 = 100.0;

/// How far the straight pieces a helix is worked out in lie inside its
/// circle at most, mm: well within [`crate::toolpath::ARC_FIT_TOLERANCE`],
/// so that the file has the helix as arcs.
const HELIX_SAG: f64 = 0.002;

/// Takes the tool from `top` down to `z` in an area it clears, arriving at
/// the end of `run`: round a helix where `p.helix` asks for one and there is
/// room for it in `allowed`, the area the tool's centre may go, else along
/// `run` as [`ramp_in`] does, with the same arguments as without the helix.
/// Each time it goes down with the helix asked for is counted on `path`.
///
/// As for [`ramp_in`]: everything the tool can reach in `allowed` is already
/// cut down to `top`, and the run and all of `allowed` are cut at `z` by the
/// pass that follows, so the helix needs no level turn at its foot.
fn go_down(
    path: &mut PathBuilder,
    allowed: &[Region],
    run: &[Point],
    top: f64,
    z: f64,
    p: &ClearParams,
) {
    if p.helix && top - z > 1e-9 && !run.is_empty() {
        if p.ramp <= 0.0 {
            path.helices_mut().unsloped += 1;
        } else if helix_down(path, allowed, run, top, z, p) {
            path.helices_mut().fitted += 1;
            return;
        } else {
            let length: f64 = run.windows(2).map(|w| distance(w[0], w[1])).sum();
            // As [`ramp_in`] decides between the two.
            if length < MIN_RAMP_RUN {
                path.helices_mut().plunged += 1;
            } else {
                path.helices_mut().ramped += 1;
            }
        }
    }
    ramp_in(path, run, top, z, p.ramp, f64::INFINITY, p.feed, p.plunge);
}

/// Goes down from `top` to `z` round a helix at the slope of `p.ramp` that
/// ends at the end of `run` at `z`, where one at least [`HELIX_NARROWEST`]
/// of the tool wide fits in `allowed`; else where it fits nearest that end,
/// no more than [`HELIX_BACK`] tool widths back along `run`, and then on
/// along `run` to its end at `z`. See [`helix_place`]. False, and nothing
/// done, where none fits, or where it would take more than
/// [`HELIX_MOST_TURNS`] turns.
///
/// It starts at `top` at the point of its circle from which going round at
/// that slope arrives where it ends at `z`: as many turns as that takes,
/// never turning back. A tool already down at the end of `run`, no higher
/// than `top`, goes back along `run` to where the helix ends and across to
/// its start on the level, inside the circle and so inside the area; any
/// other comes down over its start from above, as onto a ramp.
fn helix_down(
    path: &mut PathBuilder,
    allowed: &[Region],
    run: &[Point],
    top: f64,
    z: f64,
    p: &ClearParams,
) -> bool {
    let Some(&entry) = run.last() else { return false };
    let Some((tail, centre, radius)) = helix_place(allowed, run, p.tool_diameter) else {
        return false;
    };
    let foot = tail[0];
    let drop = top - z;
    let slope = p.ramp;
    // The angle gone round, so that the length in the plane is drop / slope.
    let sweep = drop / slope / radius;
    if !(sweep <= HELIX_MOST_TURNS * std::f64::consts::TAU) {
        return false;
    }
    let end = (foot[1] - centre[1]).atan2(foot[0] - centre[0]);
    let step = (2.0 * (1.0 - HELIX_SAG / radius).max(0.0).acos()).min(std::f64::consts::FRAC_PI_4);
    let pieces = (sweep / step).ceil().max(3.0) as usize;
    // Counter-clockwise seen from above, always: with the spindle turning
    // clockwise, the edge of the tool that opens the hole outwards climbs.
    // Even pieces at even steps down, so that the file has it as arcs.
    let at = |i: usize| -> P3 {
        if i == pieces {
            return [foot[0], foot[1], z];
        }
        let a = end - sweep + sweep * i as f64 / pieces as f64;
        [
            centre[0] + radius * a.cos(),
            centre[1] + radius * a.sin(),
            top - drop * i as f64 / pieces as f64,
        ]
    };
    let mut start = at(0);
    if distance([start[0], start[1]], foot) < 1e-6 {
        start = [foot[0], foot[1], top];
    }
    let continuing = path
        .position()
        .is_some_and(|pos| distance([pos[0], pos[1]], entry) < 1e-6 && pos[2] <= top + 1e-9);
    if continuing {
        path.feed_to([entry[0], entry[1], top], p.plunge);
        for q in tail.iter().rev() {
            path.feed_to([q[0], q[1], top], p.feed);
        }
        path.feed_to(start, p.feed);
    } else {
        path.rapid_to([start[0], start[1]], top + path.clearance());
        path.feed_to(start, p.plunge);
    }
    // As fast round it as takes the tool down no faster than it plunges.
    let feed = p.feed.min(p.plunge * (1.0 + slope * slope).sqrt() / slope);
    for i in 1..=pieces {
        path.feed_to(at(i), feed);
    }
    for q in &tail[1..] {
        path.feed_to([q[0], q[1], z], p.feed);
    }
    true
}

/// Where a helix down to the end of `run` goes round, for a tool `diameter`
/// wide: the stretch of `run` from where the helix ends to the end of
/// `run`, and the centre and radius of its circle. The widest circle from
/// [`HELIX_WIDEST`] to [`HELIX_NARROWEST`] of the tool across that passes
/// through the end of `run`, or the point nearest it back along `run` that
/// one passes through, and lies inside `allowed`, holes included: its
/// centre at least its radius from every edge, so that the tool's centre
/// never leaves the area, which would cut past its wall. The centre is looked for every 5°
/// round that point; of those that fit, the one furthest from the edge of
/// the area, the first of those as far.
fn helix_place(allowed: &[Region], run: &[Point], diameter: f64) -> Option<(Vec<Point>, Point, f64)> {
    let entry = *run.last()?;
    let length: f64 = run.windows(2).map(|w| distance(w[0], w[1])).sum();
    let back = (HELIX_BACK * diameter).min(length);
    let feet: Vec<Vec<Point>> = (0..=HELIX_BACK_STEPS)
        .map(|j| HELIX_BACK * diameter * j as f64 / HELIX_BACK_STEPS as f64)
        .take_while(|d| *d <= back + 1e-9)
        .map(|d| run_tail(run, d))
        .collect();
    let widest = HELIX_WIDEST * diameter / 2.0;
    // Only the edges near enough to matter: one further from `entry` than
    // this is further than the widest circle across from any centre tried.
    let reach = back + 3.0 * widest + 1e-6;
    let near: Vec<[Point; 2]> = allowed
        .iter()
        .flat_map(|r| r.rings())
        .flat_map(|ring| (0..ring.len()).map(move |i| [ring[i], ring[(i + 1) % ring.len()]]))
        .filter(|[a, b]| point_segment_distance(entry, *a, *b) <= reach)
        .collect();
    // How far a centre is from those edges, up to the widest circle across,
    // when it is at least `least`.
    let room = |q: Point, least: f64| -> Option<f64> {
        let mut room = 2.0 * widest;
        for [a, b] in &near {
            let d = point_segment_distance(q, *a, *b);
            if d < least {
                return None;
            }
            room = room.min(d);
        }
        Some(room)
    };
    for size in 0..HELIX_SIZES {
        let share = HELIX_WIDEST
            - (HELIX_WIDEST - HELIX_NARROWEST) * size as f64 / (HELIX_SIZES - 1) as f64;
        let radius = share * diameter / 2.0;
        for tail in &feet {
            let foot = tail[0];
            let mut best: Option<(f64, Point)> = None;
            for k in 0..72 {
                let a = (k as f64 * 5.0).to_radians();
                let centre = [foot[0] + radius * a.cos(), foot[1] + radius * a.sin()];
                // No more short than the rounding of numbers: a circle that
                // touches a straight edge where it passes through it fits.
                let Some(room) = room(centre, radius - 1e-9) else { continue };
                if best.is_none_or(|(most, _)| room > most + 1e-9)
                    && allowed.iter().any(|r| r.contains(centre))
                {
                    best = Some((room, centre));
                }
            }
            if let Some((_, centre)) = best {
                return Some((tail.clone(), centre, radius));
            }
        }
    }
    None
}

/// The last `length` mm of `run`, from the point that far back along it to
/// its end. Just its end for 0; the whole of it when it is no longer.
fn run_tail(run: &[Point], length: f64) -> Vec<Point> {
    let Some(&end) = run.last() else { return Vec::new() };
    let mut points = vec![end];
    let mut left = length;
    if left > 1e-12 {
        for i in (1..run.len()).rev() {
            let (a, b) = (run[i - 1], run[i]);
            let d = distance(a, b);
            if d >= left {
                let t = if d > 0.0 { left / d } else { 0.0 };
                points.push([b[0] + (a[0] - b[0]) * t, b[1] + (a[1] - b[1]) * t]);
                break;
            }
            points.push(a);
            left -= d;
        }
    }
    points.reverse();
    points
}

/// The stretch of a ring that leads up to its point `start`, at least `length`
/// long where the ring is, as a run for [`ramp_in`].
pub(crate) fn ring_run(ring: &Ring, start: usize, length: f64) -> Vec<Point> {
    let n = ring.len();
    let mut points = vec![ring[start]];
    let mut reached = 0.0;
    for k in 1..=n {
        let q = ring[(start + n - k) % n];
        reached += distance(points[points.len() - 1], q);
        points.push(q);
        if reached >= length {
            break;
        }
    }
    points.reverse();
    points
}

/// One light pass along the walls: the tool's centre follows every ring of
/// `tracks` down to `p.depth`, taking `allowance` off them, the little that
/// roughing left. In steps no deeper than the tool is wide while that is
/// light ([`crate::ops::LIGHT_FINISH`]), else by the row's stepdown, and
/// never deeper than the tool is wide. Returns the step it went down by
/// where that took more passes than steps of the tool's width would have:
/// where being held to the stepdown changed anything.
pub fn finish_walls(
    path: &mut PathBuilder,
    tracks: &[Region],
    area: &[Region],
    p: &ClearParams,
    allowance: f64,
) -> Option<f64> {
    let step = finish_step(p.tool_diameter, p.stepdown, allowance);
    let passes = pass_count(p.cut(), step);
    let rings: Vec<&Ring> = tracks
        .iter()
        .flat_map(|r| r.rings())
        .filter(|r| !r.is_empty())
        .collect();
    // Where an area is just the tool's width, its track is a line, which
    // comes out of the offset as scraps, many too short to ramp down along,
    // with gaps where the area is a hair narrower than the tool. The tool
    // goes from one to the nearest next still down at their depth, its edge
    // never more than the slack outside the area, instead of up and down.
    // Only scraps are gone to so: rings smaller round than the tool.
    let short = |ring: &Ring| perimeter(ring) < MIN_RAMP_RUN;
    let scrap = |ring: &Ring| perimeter(ring) < std::f64::consts::PI * p.tool_diameter;
    let within = if passes == 1 && rings.iter().any(|r| short(r)) {
        // With the tracks themselves, which the rounding of the offsets can
        // leave a hair outside the rest.
        let mut within = offset(area, -(p.tool_diameter / 2.0 - TRACK_SLACK));
        within.extend(offset(tracks, TRACK_SLACK / 2.0));
        union(&within)
    } else {
        Vec::new()
    };
    let radius = p.tool_diameter / 2.0;
    let floor = p.level(1, passes);
    let needed = if p.ramp > 0.0 {
        (p.level(0, passes) - floor) / p.ramp
    } else {
        0.0
    };
    // Whether a scrap has a straight way down into it, found once each.
    let mut rampable: Vec<Option<bool>> = vec![None; rings.len()];
    let mut can_ramp = |i: usize| -> bool {
        *rampable[i].get_or_insert_with(|| straight_run(&within, area, radius, rings[i][0], needed).len() == 2)
    };
    let mut left: Vec<usize> = (0..rings.len()).collect();
    while !left.is_empty() {
        let down = path
            .position()
            .filter(|q| !within.is_empty() && (q[2] - floor).abs() < 1e-9);
        let mut linked = None;
        if let Some(q) = down {
            let from = [q[0], q[1]];
            // To a ring that can be ramped into, no further than going up and
            // coming down again would take; to a scrap, as far as need be,
            // for coming down into one may have no straight way to ramp.
            let reach = (2.0 * p.tool_diameter).max(if p.plunge > 0.0 {
                p.feed * path.clearance() / p.plunge
            } else {
                0.0
            });
            let mut near: Vec<(usize, usize, f64)> = left
                .iter()
                .enumerate()
                .filter(|(_, &i)| scrap(rings[i]))
                .map(|(k, &i)| {
                    let v = nearest_vertex(rings[i], Some(from));
                    (k, v, distance(from, rings[i][v]))
                })
                .collect();
            near.sort_by(|a, b| a.2.total_cmp(&b.2));
            // The nearest the way to which keeps within. A scrap too short to
            // ramp along is come down into by a straight way there and back,
            // which is three times the ramp's length: as far as that, or any
            // distance to one with no straight way down into it.
            linked = near
                .into_iter()
                .filter(|&(k, _, d)| {
                    d <= reach
                        || (short(rings[left[k]]) && (d <= 3.0 * needed || !can_ramp(left[k])))
                })
                .find(|&(k, v, _)| keeps_within(area, radius, from, rings[left[k]][v]))
                .map(|(k, v, _)| (k, v));
        }
        if let Some((k, start)) = linked {
            let ring = rings[left.remove(k)];
            let first = ring[start];
            path.feed_to([first[0], first[1], floor], p.feed);
            for i in 1..=ring.len() {
                let q = ring[(start + i) % ring.len()];
                path.feed_to([q[0], q[1], floor], p.feed);
            }
            continue;
        }
        // Else the next that can be ramped into, and the scraps after it.
        let k = if within.is_empty() {
            0
        } else {
            left.iter()
                .position(|&i| !short(rings[i]))
                .or_else(|| left.iter().position(|&i| can_ramp(i)))
                .unwrap_or(0)
        };
        let ring = rings[left.remove(k)];
        for pass in 1..=passes {
            let z = p.level(pass, passes);
            let above = p.level(pass - 1, passes);
            let needed = if p.ramp > 0.0 {
                (above - z) / p.ramp
            } else {
                0.0
            };
            let from = path.position().map(|q| [q[0], q[1]]);
            let (start, run) = if short(ring) && !within.is_empty() {
                // A scrap too short to ramp along: down a straight line that
                // keeps within the area instead, and so goes over nothing it
                // may not cut, where there is one.
                // From its first point, as `can_ramp` looked.
                (0, straight_run(&within, area, radius, ring[0], needed))
            } else {
                let start = ramp_start(ring, from, needed);
                (start, ring_run(ring, start, needed))
            };
            ramp_in(
                path,
                &run,
                above,
                z,
                p.ramp,
                f64::INFINITY,
                p.feed,
                p.plunge,
            );
            if short(ring) && !within.is_empty() && run.len() == 2 {
                // The way down is no track: along it again at the floor, so
                // that it leaves no slope behind.
                path.feed_to([run[0][0], run[0][1], z], p.feed);
                path.feed_to([run[1][0], run[1][1], z], p.feed);
            }
            for i in 1..=ring.len() {
                let q = ring[(start + i) % ring.len()];
                path.feed_to([q[0], q[1], z], p.feed);
            }
        }
    }
    path.retract();
    (passes > pass_count(p.cut(), p.tool_diameter)).then_some(step)
}

/// How finely a track is looked along for where it comes near material, mm.
const PIECE_STEP: f64 = 0.25;

/// The tracks of `tracks` as they lie within `near`: each ring wholly within
/// it as a ring, and of the others the stretches within it, each as an open
/// line in the ring's own direction. A ring nowhere within it is left out.
pub fn tracks_within(tracks: &[Region], near: &[Region]) -> (Vec<Region>, Vec<Vec<Point>>) {
    let inside = |q: Point| near.iter().any(|r| r.contains(q));
    let (mut whole, mut pieces) = (Vec::new(), Vec::new());
    for ring in tracks.iter().flat_map(|r| r.rings()).filter(|r| r.len() >= 2) {
        // The ring's points, and between them points no further apart than
        // the step, each with whether it lies within.
        let mut dense: Vec<(Point, bool)> = Vec::new();
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let n = (distance(a, b) / PIECE_STEP).ceil().max(1.0) as usize;
            for i in 0..n {
                let t = i as f64 / n as f64;
                let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                dense.push((q, inside(q)));
            }
        }
        if dense.iter().all(|(_, within)| *within) {
            whole.push(Region::new(ring.clone()));
            continue;
        }
        // From a point outside, once round, so that no stretch is cut in two.
        let Some(first) = dense.iter().position(|(_, within)| !within) else {
            continue;
        };
        let mut piece: Vec<Point> = Vec::new();
        for i in 1..=dense.len() {
            let (q, within) = dense[(first + i) % dense.len()];
            if within {
                piece.push(q);
            } else if !piece.is_empty() {
                // To the point beyond, where it leaves.
                piece.push(q);
                pieces.push(std::mem::take(&mut piece));
            }
            if within && piece.len() == 1 {
                // From the point before, where it comes in.
                let before = dense[(first + i - 1) % dense.len()].0;
                piece.insert(0, before);
            }
        }
    }
    (whole, pieces)
}

/// One light pass along stretches of walls, as [`finish_walls`] goes round
/// whole ones: the tool's centre follows each of `pieces`, open lines, down
/// to `p.depth`, in the same steps. At each depth it goes down where a
/// stretch begins, which is where the walls were finished already and the
/// material beside them is gone, and along it.
///
/// Returns what [`finish_walls`] does: the step it went down by where that
/// took more passes than steps of the tool's width would have.
pub fn finish_wall_pieces(path: &mut PathBuilder, pieces: &[Vec<Point>], p: &ClearParams, allowance: f64) -> Option<f64> {
    let step = finish_step(p.tool_diameter, p.stepdown, allowance);
    let passes = pass_count(p.cut(), step);
    let pieces: Vec<&Vec<Point>> = pieces.iter().filter(|piece| piece.len() >= 2).collect();
    for piece in &pieces {
        for pass in 1..=passes {
            let z = p.level(pass, passes);
            let above = p.level(pass - 1, passes);
            let start = piece[0];
            path.rapid_to(start, above + path.clearance());
            path.feed_to([start[0], start[1], z], p.plunge);
            for q in &piece[1..] {
                path.feed_to([q[0], q[1], z], p.feed);
            }
        }
        path.retract();
    }
    (!pieces.is_empty() && passes > pass_count(p.cut(), p.tool_diameter)).then_some(step)
}

/// The step a pass that finishes walls goes down by, of a tool `diameter`
/// wide whose row steps down by `stepdown`, taking `allowance` off them: the
/// tool's width while that is light, else the stepdown, never more than the
/// tool's width.
pub fn finish_step(diameter: f64, stepdown: f64, allowance: f64) -> f64 {
    if light_finish(allowance, diameter) {
        diameter
    } else {
        stepdown.min(diameter)
    }
}

/// How closely the way across the floor from one depth to the next is
/// checked to stay where the tool's centre may go, mm.
const LINK_STEP: f64 = 0.1;

/// Clears with the tool's centre going everywhere inside `allowed`.
fn clear_one(path: &mut PathBuilder, allowed: &Region, p: &ClearParams) {
    let rings = rings_in_order(allowed, p);
    let allowed = vec![allowed.clone()];

    let passes = pass_count(p.cut(), p.stepdown);
    for pass in 1..=passes {
        let z = p.level(pass, passes);
        let floor_above = p.level(pass - 1, passes);

        for (index, ring) in rings.iter().enumerate() {
            let start = nearest_vertex(ring, path.position().map(|p| [p[0], p[1]]));
            let first = ring[start];

            let linked = match path.position() {
                // Stay down and cut across when the way is clear of the walls.
                Some(pos)
                    if pos[2] == z
                        && stays_inside(&allowed, [pos[0], pos[1]], first, p.stepover / 2.0) =>
                {
                    path.feed_to([first[0], first[1], z], p.feed);
                    true
                }
                _ => false,
            };
            if !linked {
                // Everything the tool can reach was cut to `floor_above` by the
                // previous pass. Down from there along the ring about to be cut.
                let mut run = ring_run(
                    ring,
                    start,
                    if p.ramp > 0.0 {
                        (floor_above - z) / p.ramp
                    } else {
                        0.0
                    },
                );
                // A ring too small to ramp along, as the innermost often is:
                // come in from the next ring, over material that ring cuts anyway.
                let length: f64 = run.windows(2).map(|w| distance(w[0], w[1])).sum();
                if length < MIN_RAMP_RUN {
                    if let Some(next) = rings.get(index + 1) {
                        let from = next[nearest_vertex(next, Some(first))];
                        if stays_inside(&allowed, from, first, p.stepover / 2.0) {
                            run = vec![from, first];
                        }
                    }
                }
                // Still down on the floor of the pass before, and near: across
                // that floor to where the way down ends, instead of up and over.
                if let Some(pos) = path.position() {
                    let from = [pos[0], pos[1]];
                    let near = (2.0 * p.tool_diameter).max(if p.plunge > 0.0 {
                        p.feed * path.clearance() / p.plunge
                    } else {
                        0.0
                    });
                    if pass > 1
                        && (pos[2] - floor_above).abs() < 1e-9
                        && distance(from, first) <= near
                        && stays_inside(&allowed, from, first, (p.stepover / 2.0).min(LINK_STEP))
                    {
                        path.feed_to([first[0], first[1], floor_above], p.feed);
                    }
                }
                go_down(path, &allowed, &run, floor_above, z, p);
            }
            for i in 1..=ring.len() {
                let q = ring[(start + i) % ring.len()];
                path.feed_to([q[0], q[1], z], p.feed);
            }
        }
    }
    path.retract();
}

/// Appends the rings that clear `region`, one of the areas of `levels[k]`:
/// first those of every area of the next level that lies inside it, each
/// with all that lies inside it in turn and the nearest one first, then the
/// islands those leave standing, then its own.
///
/// `parents[k + 1][c]` says which area of `levels[k]` area `c` of the next
/// level lies inside: see [`parents_of`].
fn nest(
    levels: &[Vec<Region>],
    parents: &[Vec<usize>],
    k: usize,
    index: usize,
    radius: f64,
    stepover: f64,
    rings: &mut Vec<Ring>,
) {
    let region = &levels[k][index];
    let mut left: Vec<usize> = parents.get(k + 1).map_or(Vec::new(), |of| {
        (0..of.len()).filter(|c| of[*c] == index).collect()
    });
    let inner: Vec<Region> = left.iter().map(|c| levels[k + 1][*c].clone()).collect();
    // From one nest to the nearest that is left, by their middles: where
    // the tool ends a ring depends on where it came from.
    let mut from: Option<Point> = None;
    while !left.is_empty() {
        let mut best = 0;
        if let Some(from) = from {
            let gap = |c: usize| distance(middle(&levels[k + 1][c]), from);
            for i in 1..left.len() {
                if gap(left[i]) < gap(left[best]) {
                    best = i;
                }
            }
        }
        let child = left.remove(best);
        from = Some(middle(&levels[k + 1][child]));
        nest(levels, parents, k + 1, child, radius, stepover, rings);
    }
    for island in missed(std::slice::from_ref(region), &inner, radius, stepover) {
        rings.extend(island.rings().cloned());
    }
    rings.extend(region.rings().cloned());
}

/// For each level but the first, which area of the level before each of its
/// areas lies inside. One that rounding puts inside none goes with the
/// first, so that no ring is ever left out.
fn parents_of(levels: &[Vec<Region>]) -> Vec<Vec<usize>> {
    let mut parents: Vec<Vec<usize>> = vec![Vec::new()];
    for k in 1..levels.len() {
        parents.push(
            levels[k]
                .iter()
                .map(|r| {
                    r.outer
                        .first()
                        .and_then(|q| levels[k - 1].iter().position(|outer| outer.contains(*q)))
                        .unwrap_or(0)
                })
                .collect(),
        );
    }
    parents
}

/// The middle of the upright rectangle round an area.
fn middle(region: &Region) -> Point {
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in &region.outer {
        for k in 0..2 {
            low[k] = low[k].min(q[k]);
            high[k] = high[k].max(q[k]);
        }
    }
    [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
}

/// The rings that clear `allowed` with the tool's centre going everywhere
/// inside it, in the order they are cut at each depth.
fn rings_in_order(allowed: &Region, p: &ClearParams) -> Vec<Ring> {
    let allowed = std::slice::from_ref(allowed);
    // Ring k keeps the tool centre `k * stepover` inside the allowed area.
    // Each is offset from that area, so errors do not build up.
    let mut levels: Vec<Vec<Region>> = vec![allowed.to_vec()];
    loop {
        let level = offset(allowed, -(levels.len() as f64 * p.stepover));
        if level.is_empty() {
            break;
        }
        levels.push(level);
    }

    // Innermost first, so each ring cuts into the gap the previous one opened
    // and the last ring of a pass is a light cut along the wall. One nest of
    // rings at a time, so the tool does not cross the area after every ring.
    let radius = p.tool_diameter / 2.0;
    let parents = parents_of(&levels);
    let mut rings: Vec<Ring> = Vec::new();
    for index in 0..levels[0].len() {
        nest(&levels, &parents, 0, index, radius, p.stepover, &mut rings);
    }
    rings
}

/// How far inside the first and last edge of an area the outermost straight
/// passes run, so that they cross the area instead of grazing its edge, mm.
const RASTER_INSET: f64 = 1e-4;

/// Clears with the tool's centre kept inside `centres` in straight passes
/// side to side, along X or Y or the longer side of each area, one area at a time to
/// full depth. With `walls`, each depth ends with a pass round the edge of
/// the area, which straight passes alone leave scalloped where it is not
/// straight. Returns the area the tool's edge reaches.
pub fn raster_centres(
    path: &mut PathBuilder,
    centres: &[Region],
    p: &ClearParams,
    walls: bool,
    along: PassDirection,
) -> Vec<Region> {
    for area in centres {
        raster_one(path, area, p, walls, along);
    }
    offset(centres, p.tool_diameter / 2.0)
}

fn raster_one(
    path: &mut PathBuilder,
    allowed: &Region,
    p: &ClearParams,
    walls: bool,
    along: PassDirection,
) {
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in &allowed.outer {
        for k in 0..2 {
            low[k] = low[k].min(q[k]);
            high[k] = high[k].max(q[k]);
        }
    }
    // Passes run along `u` and step across `v`.
    let along_x = match along {
        PassDirection::X => true,
        PassDirection::Y => false,
        PassDirection::Longer => high[0] - low[0] >= high[1] - low[1],
    };
    let (u, v) = if along_x { (0, 1) } else { (1, 0) };
    let span = (high[v] - low[v] - 2.0 * RASTER_INSET).max(0.0);
    let steps = (span / p.stepover).ceil().max(1.0) as usize;
    // Each row: the stretches of it that lie inside the area.
    let mut rows: Vec<Vec<[Point; 2]>> = Vec::new();
    for i in 0..=steps {
        let at = if span == 0.0 {
            (low[v] + high[v]) / 2.0
        } else {
            low[v] + RASTER_INSET + span * i as f64 / steps as f64
        };
        let mut crossings: Vec<f64> = Vec::new();
        for ring in allowed.rings() {
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                if (a[v] > at) != (b[v] > at) {
                    crossings.push(a[u] + (at - a[v]) / (b[v] - a[v]) * (b[u] - a[u]));
                }
            }
        }
        crossings.sort_by(f64::total_cmp);
        let point = |along: f64| -> Point {
            let mut q = [0.0; 2];
            q[u] = along;
            q[v] = at;
            q
        };
        let mut row: Vec<[Point; 2]> = crossings
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| [point(pair[0]), point(pair[1])])
            .collect();
        // Back and forth: every other row runs the other way.
        if rows.len() % 2 == 1 {
            row.reverse();
            for piece in &mut row {
                piece.reverse();
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
        if span == 0.0 {
            break;
        }
    }

    // Links between passes run along the edge of the area, which counts as inside.
    let inside = offset(std::slice::from_ref(allowed), 0.01);
    let passes = pass_count(p.cut(), p.stepdown);
    for pass in 1..=passes {
        let z = p.level(pass, passes);
        let floor_above = p.level(pass - 1, passes);
        // Gets the tool to `first` at this depth: across, when it is down and
        // the way is clear, else down along `run`, which ends at `first`.
        let reach = |path: &mut PathBuilder, first: Point, run: &[Point]| {
            let linked = matches!(path.position(), Some(pos) if pos[2] == z
                && distance([pos[0], pos[1]], first) <= 2.0 * p.tool_diameter
                && stays_inside(&inside, [pos[0], pos[1]], first, p.stepover / 2.0));
            if linked {
                path.feed_to([first[0], first[1], z], p.feed);
            } else {
                go_down(path, std::slice::from_ref(allowed), run, floor_above, z, p);
            }
        };
        for [from, to] in rows.iter().flatten() {
            reach(path, *from, &[*to, *from]);
            path.feed_to([to[0], to[1], z], p.feed);
        }
        if walls {
            for ring in allowed.rings() {
                let start = nearest_vertex(ring, path.position().map(|q| [q[0], q[1]]));
                let run = ring_run(
                    ring,
                    start,
                    if p.ramp > 0.0 {
                        (floor_above - z) / p.ramp
                    } else {
                        0.0
                    },
                );
                reach(path, ring[start], &run);
                for i in 1..=ring.len() {
                    let q = ring[(start + i) % ring.len()];
                    path.feed_to([q[0], q[1], z], p.feed);
                }
            }
        }
    }
    path.retract();
}

/// How much closer than its radius the tool's edge is taken to pass, when
/// working out what two neighbouring rings leave standing between them, mm.
const MISSED_OVERLAP: f64 = 0.01;

/// The islands that rings along the edges of `level` and of `inner`, the next
/// level in, leave standing between them, as further rings to cut. With a
/// stepover of more than the tool's radius there are such islands: in the
/// middle of an area where the next ring no longer fits, and at corners.
/// Each island gets a ring round its edge, and rings inside that while it is
/// wider than the tool.
fn missed(level: &[Region], inner: &[Region], radius: f64, stepover: f64) -> Vec<Region> {
    if stepover <= radius {
        return Vec::new();
    }
    let reach = radius - MISSED_OVERLAP;
    let covered = offset(inner, reach);
    let mut islands: Vec<Region> = offset(level, -reach)
        .iter()
        .flat_map(|r| difference(r, &covered))
        .collect();
    let mut out = Vec::new();
    while !islands.is_empty() {
        let next = offset(&islands, -reach);
        // Innermost first, like the rings themselves.
        out.splice(0..0, islands);
        islands = next;
    }
    out
}

pub(crate) fn nearest_vertex(ring: &Ring, from: Option<Point>) -> usize {
    let Some(from) = from else { return 0 };
    let mut best = 0;
    for (i, p) in ring.iter().enumerate() {
        if distance(*p, from) < distance(ring[best], from) {
            best = i;
        }
    }
    best
}

/// A ramp shorter than this along a straight stretch is not worth going
/// further for: the ring is then entered at its nearest point, mm.
const MIN_STRAIGHT_RAMP: f64 = 1.0;

/// Where to start round a ring that is entered down a ramp `needed` mm long:
/// the point nearest `from` with that much straight path leading up to it, so
/// that the ramp is one straight cut instead of a run of short ones round a
/// curve, which a machine cannot take at an even speed. Where no stretch is
/// that long, the end of the longest; on a ring with none to speak of, or
/// with no ramp, the point nearest `from`.
pub(crate) fn ramp_start(ring: &Ring, from: Option<Point>, needed: f64) -> usize {
    let n = ring.len();
    if needed <= 0.0 || n < 3 {
        return nearest_vertex(ring, from);
    }
    // How far back from each point the path runs straight, as far as matters.
    let straight = |i: usize| -> f64 {
        let end = ring[i];
        let first = ring[(i + n - 1) % n];
        let along = [end[0] - first[0], end[1] - first[1]];
        let unit = distance(end, first);
        if unit < 1e-9 {
            return 0.0;
        }
        let mut reached = 0.0;
        let mut at = end;
        for k in 1..n {
            let q = ring[(i + n - k) % n];
            // Off the line through the first piece by more than is left
            // out of a cut when it is written, or turning back.
            let v = [q[0] - end[0], q[1] - end[1]];
            let off = (along[0] * v[1] - along[1] * v[0]).abs() / unit;
            let back = -(along[0] * v[0] + along[1] * v[1]) / unit;
            if off > THIN_TOLERANCE || back < reached - 1e-9 {
                break;
            }
            reached += distance(at, q);
            at = q;
            if reached >= needed {
                break;
            }
        }
        reached
    };
    let lengths: Vec<f64> = (0..n).map(straight).collect();
    let near = |i: usize| from.map_or(i as f64, |from| distance(ring[i], from));
    let enough = (0..n)
        .filter(|i| lengths[*i] >= needed - 1e-9)
        .min_by(|a, b| near(*a).total_cmp(&near(*b)));
    if let Some(i) = enough {
        return i;
    }
    let longest = (0..n)
        .max_by(|a, b| lengths[*a].total_cmp(&lengths[*b]).then(near(*b).total_cmp(&near(*a))))
        .unwrap_or(0);
    if lengths[longest] >= MIN_STRAIGHT_RAMP {
        longest
    } else {
        nearest_vertex(ring, from)
    }
}

/// True when the straight line from `a` to `b` keeps the tool centre inside
/// the area it is allowed in, checked every `step` mm.
pub(crate) fn stays_inside(allowed: &[Region], a: Point, b: Point, step: f64) -> bool {
    let n = (distance(a, b) / step).ceil().max(1.0) as usize;
    (1..n).all(|i| {
        let t = i as f64 / n as f64;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        allowed.iter().any(|region| region.contains(p))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::fixtures::*;
    use crate::geom::offset::total_area;
    use crate::toolpath::Move;
    use crate::toolpath::PLUNGE_CLEARANCE;
    use std::f64::consts::PI;

    fn params() -> ClearParams {
        ClearParams {
            tool_diameter: 4.0,
            depth: 3.0,
            start: 0.0,
            stepover: 1.6,
            stepdown: 1.0,
            feed: 600.0,
            plunge: 100.0,
            ramp: 0.0,
            helix: false,
        }
    }

    fn run(regions: &[Region], p: &ClearParams) -> (Vec<Move>, Vec<Region>) {
        let mut path = PathBuilder::new(5.0);
        path.start_tool(7, 12000);
        let pocket = clear(&mut path, regions, p).unwrap();
        (path.finish(), pocket)
    }

    fn feeds(moves: &[Move]) -> Vec<[f64; 3]> {
        moves
            .iter()
            .filter_map(|m| {
                if let Move::Feed { to, .. } = m {
                    Some(*to)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Distinct depths the tool cuts at.
    fn depths(moves: &[Move]) -> Vec<f64> {
        let mut d: Vec<f64> = feeds(moves).iter().map(|q| -q[2]).collect();
        d.sort_by(f64::total_cmp);
        d.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        d
    }

    /// Wall finishing steps down a tool's width at a time, taking a tenth of
    /// it off the walls: 2.1 under a 0.7 mm tool is three steps, though
    /// 2.1 / 0.7 is a hair over 3.
    #[test]
    fn finishing_walls_a_whole_number_of_tool_widths_deep_takes_that_many_passes() {
        let p = ClearParams {
            tool_diameter: 0.7,
            depth: 2.1,
            ..params()
        };
        let mut path = PathBuilder::new(5.0);
        path.start_tool(7, 12000);
        finish_walls(&mut path, &[Region::new(rect(0.0, 0.0, 30.0, 20.0))], &[], &p, 0.07);
        let got = depths(&path.finish());
        assert_eq!(got.len(), 3, "{got:?}");
        for (d, e) in got.iter().zip([0.7, 1.4, 2.1]) {
            assert!((d - e).abs() < 1e-9, "{got:?}");
        }
    }

    /// 0.9 / 0.3 is a hair over 3, and 1.0 - 0.7 a hair over 0.3: neither
    /// is a fourth pass.
    #[test]
    fn a_depth_that_is_a_whole_number_of_stepdowns_takes_that_many_passes() {
        let region = Region::new(rect(0.0, 0.0, 30.0, 20.0));
        for (start, depth, stepdown, levels) in [
            (0.0, 0.9, 0.3, [0.3, 0.6, 0.9]),
            (0.7, 1.0, 0.1, [0.8, 0.9, 1.0]),
        ] {
            let p = ClearParams {
                start,
                depth,
                stepdown,
                ..params()
            };
            for raster in [false, true] {
                let centres = centres(std::slice::from_ref(&region), &[], p.tool_diameter);
                let mut path = PathBuilder::new(5.0);
                path.start_tool(7, 12000);
                if raster {
                    raster_centres(&mut path, &centres, &p, true, PassDirection::Longer);
                } else {
                    clear_centres(&mut path, &centres, &p);
                }
                let got = depths(&path.finish());
                assert_eq!(got.len(), 3, "raster {raster}: {got:?}");
                for (d, e) in got.iter().zip(levels) {
                    assert!((d - e).abs() < 1e-9, "raster {raster}: {got:?}");
                }
            }
        }
    }

    #[test]
    fn the_tool_ramps_down_along_its_path_instead_of_plunging() {
        let region = Region::with_holes(
            rect(0.0, 0.0, 40.0, 30.0),
            vec![rect_cw(15.0, 10.0, 25.0, 20.0)],
        );
        // About 5 degrees.
        let p = ClearParams {
            ramp: 0.0875,
            ..params()
        };
        for raster in [false, true] {
            let centres = centres(std::slice::from_ref(&region), &[], p.tool_diameter);
            let mut path = PathBuilder::new(5.0);
            path.start_tool(7, 12000);
            if raster {
                raster_centres(&mut path, &centres, &p, true, PassDirection::Longer);
            } else {
                clear_centres(&mut path, &centres, &p);
            }
            let moves = path.finish();
            let mut at: Option<[f64; 3]> = None;
            let (mut steepest, mut lowest) = (0.0_f64, 0.0_f64);
            for m in &moves {
                let to = match m {
                    Move::Feed { to, .. } | Move::Rapid { to } => *to,
                    _ => continue,
                };
                if let (Some(a), Move::Feed { .. }) = (at, m) {
                    let across = distance([a[0], a[1]], [to[0], to[1]]);
                    let down = a[2] - to[2];
                    // Straight down only through what the pass before cut: from
                    // where the rapid stopped, no further than the clearance.
                    if down > 1e-9 && across < 1e-9 {
                        assert!(
                            down <= PLUNGE_CLEARANCE + 1e-9,
                            "raster {raster}: a straight plunge of {down} mm to {to:?}"
                        );
                    } else if down > 1e-9 {
                        steepest = steepest.max(down / across);
                    }
                    // Still where it is allowed to be.
                    let xy = [to[0], to[1]];
                    assert!(region.contains(xy) && region.distance_to_boundary(xy) > 2.0 - 0.02);
                    lowest = lowest.min(to[2]);
                }
                at = Some(to);
            }
            assert!(
                steepest <= 0.0875 + 1e-6,
                "raster {raster}: slope {steepest}"
            );
            assert!((lowest + 3.0).abs() < 1e-9);
        }
    }

    #[test]
    fn a_ramp_too_long_for_its_run_goes_back_and_forth() {
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        // 2 mm down at 1 in 10 needs 20 mm; the run is 6 mm long.
        ramp_in(
            &mut path,
            &[[0.0, 0.0], [6.0, 0.0]],
            0.0,
            -2.0,
            0.1,
            f64::INFINITY,
            600.0,
            100.0,
        );
        let cuts = feeds(&path.finish());
        assert_eq!(cuts.last(), Some(&[6.0, 0.0, -2.0]));
        // Four legs of 6 mm, half a millimetre down on each.
        let turns: Vec<f64> = cuts.iter().map(|q| q[2]).collect();
        assert_eq!(turns, [0.0, -0.5, -1.0, -1.5, -2.0]);
        assert!(cuts
            .iter()
            .all(|q| q[0] >= 0.0 && q[0] <= 6.0 && q[1] == 0.0));

        // A tool already in the cut at the entry stays in it.
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        path.rapid_to([6.0, 0.0], 1.0);
        path.feed_to([6.0, 0.0, 0.0], 100.0);
        ramp_in(
            &mut path,
            &[[0.0, 0.0], [6.0, 0.0]],
            0.0,
            -0.4,
            0.1,
            f64::INFINITY,
            600.0,
            100.0,
        );
        let moves = path.finish();
        let rapids = moves
            .iter()
            .filter(|m| matches!(m, Move::Rapid { .. }))
            .count();
        // Down to the start, and up at the end: none in between.
        assert_eq!(rapids, 3);
        assert_eq!(feeds(&moves).last(), Some(&[6.0, 0.0, -0.4]));
    }

    /// Length of the cuts that go down while moving sideways.
    fn ramp_length(moves: &[Move]) -> f64 {
        let mut at: Option<[f64; 3]> = None;
        let mut length = 0.0;
        for m in moves {
            let to = match m {
                Move::Feed { to, .. } | Move::Rapid { to } => *to,
                _ => continue,
            };
            if let (Some(a), Move::Feed { .. }) = (at, m) {
                let across = distance([a[0], a[1]], [to[0], to[1]]);
                if a[2] - to[2] > 1e-9 && across > 1e-9 {
                    length += across;
                }
            }
            at = Some(to);
        }
        length
    }

    #[test]
    fn a_tool_already_in_the_cut_ramps_no_further_than_one_coming_from_above() {
        // 0.4 mm down at 1 in 10 needs 4 mm, and the run is long enough.
        let run = [[0.0, 0.0], [20.0, 0.0]];
        let mut from_above = PathBuilder::new(5.0);
        from_above.start_tool(1, 12000);
        ramp_in(
            &mut from_above,
            &run,
            0.0,
            -0.4,
            0.1,
            f64::INFINITY,
            600.0,
            100.0,
        );
        let mut in_the_cut = PathBuilder::new(5.0);
        in_the_cut.start_tool(1, 12000);
        in_the_cut.rapid_to([20.0, 0.0], 1.0);
        in_the_cut.feed_to([20.0, 0.0, 0.0], 100.0);
        ramp_in(
            &mut in_the_cut,
            &run,
            0.0,
            -0.4,
            0.1,
            f64::INFINITY,
            600.0,
            100.0,
        );
        let (a, b) = (from_above.finish(), in_the_cut.finish());
        assert!((ramp_length(&a) - 4.0).abs() < 1e-9);
        // Out 2 mm and back, at the same slope.
        assert!((ramp_length(&b) - 4.0).abs() < 1e-9, "{}", ramp_length(&b));
        let cuts = feeds(&b);
        assert_eq!(cuts.last(), Some(&[20.0, 0.0, -0.4]));
        assert!(cuts.iter().all(|q| q[0] >= 18.0 - 1e-9));
    }

    #[test]
    fn between_depths_the_tool_stays_down_where_the_next_start_is_near() {
        // A small pocket: from the end of one depth to the start of the next
        // is a few millimetres over a floor that is already cut.
        let region = Region::new(rect(0.0, 0.0, 12.0, 12.0));
        for ramp in [0.0, 0.0875] {
            let p = ClearParams { ramp, ..params() };
            let (moves, _) = run(std::slice::from_ref(&region), &p);
            let rapids = moves
                .iter()
                .filter(|m| matches!(m, Move::Rapid { .. }))
                .count();
            // Up to the travel height and down at the start, up at the end.
            assert_eq!(rapids, 3, "ramp {ramp}: {moves:?}");
            let mut at: Option<[f64; 3]> = None;
            let mut lowest = 0.0_f64;
            for q in feeds(&moves) {
                if let Some(a) = at {
                    let across = distance([a[0], a[1]], [q[0], q[1]]);
                    if across > 1e-9 && (a[2] - q[2]).abs() < 1e-9 {
                        // Level moves are at the depth of a pass: the way
                        // across is on the floor of the pass before.
                        assert!((q[2] - q[2].round()).abs() < 1e-9, "{q:?}");
                    }
                }
                // Never outside where the tool's centre may go.
                assert!(q[0] >= 2.0 - 1e-9 && q[0] <= 10.0 + 1e-9);
                assert!(q[1] >= 2.0 - 1e-9 && q[1] <= 10.0 + 1e-9);
                lowest = lowest.min(q[2]);
                at = Some(q);
            }
            assert!((lowest + 3.0).abs() < 1e-9);
        }

        // Far apart, the tool lifts and travels: a long way at the feed
        // would take longer.
        let wide = Region::new(rect(0.0, 0.0, 80.0, 60.0));
        let (moves, _) = run(std::slice::from_ref(&wide), &params());
        let rapids = moves
            .iter()
            .filter(|m| matches!(m, Move::Rapid { .. }))
            .count();
        assert!(rapids > 3);
    }

    #[test]
    fn no_ring_is_lost_by_cutting_one_nest_at_a_time() {
        // An area with an island and a passage, and a stepover above the
        // radius, so there are nests within nests and islands between rings.
        let region = Region::with_holes(
            vec![
                [0.0, 0.0],
                [30.0, 0.0],
                [30.0, 10.0],
                [40.0, 10.0],
                [40.0, 0.0],
                [70.0, 0.0],
                [70.0, 30.0],
                [40.0, 30.0],
                [40.0, 18.0],
                [30.0, 18.0],
                [30.0, 30.0],
                [0.0, 30.0],
            ],
            vec![rect_cw(10.0, 10.0, 18.0, 20.0)],
        );
        for stepover in [1.6, 2.6] {
            let p = ClearParams {
                stepover,
                ..params()
            };
            let radius = p.tool_diameter / 2.0;
            for allowed in centres(std::slice::from_ref(&region), &[], p.tool_diameter) {
                // Level by level, as the rings are made.
                let mut levels = vec![vec![allowed.clone()]];
                loop {
                    let level = offset(
                        std::slice::from_ref(&allowed),
                        -(levels.len() as f64 * stepover),
                    );
                    if level.is_empty() {
                        break;
                    }
                    levels.push(level);
                }
                let mut wanted = 0;
                let mut length = 0.0;
                let around = |ring: &Ring| -> f64 {
                    (0..ring.len())
                        .map(|i| distance(ring[i], ring[(i + 1) % ring.len()]))
                        .sum()
                };
                for k in 0..levels.len() {
                    let inner = levels.get(k + 1).map(Vec::as_slice).unwrap_or(&[]);
                    let islands = missed(&levels[k], inner, radius, stepover);
                    for ring in islands.iter().chain(&levels[k]).flat_map(|r| r.rings()) {
                        wanted += 1;
                        length += around(ring);
                    }
                }
                let rings = rings_in_order(&allowed, &p);
                assert!(levels.len() > 3);
                assert_eq!(rings.len(), wanted, "stepover {stepover}");
                let got: f64 = rings.iter().map(around).sum();
                assert!((got - length).abs() < 1e-6 * length, "{got} of {length}");
            }
        }
    }

    #[test]
    fn the_way_across_between_depths_keeps_clear_of_the_walls() {
        // A slot bent round a thin wall: the end of one depth and the start
        // of the next can be near each other with the wall between them.
        let region = Region::new(vec![
            [0.0, 0.0],
            [22.0, 0.0],
            [22.0, 14.0],
            [12.0, 14.0],
            [12.0, 5.0],
            [10.0, 5.0],
            [10.0, 14.0],
            [0.0, 14.0],
        ]);
        for ramp in [0.0, 0.0875] {
            let p = ClearParams { ramp, ..params() };
            let (moves, _) = run(std::slice::from_ref(&region), &p);
            let mut at: Option<[f64; 3]> = None;
            for m in &moves {
                let to = match m {
                    Move::Feed { to, .. } | Move::Rapid { to } => *to,
                    _ => continue,
                };
                if let (Some(a), Move::Feed { .. }) = (at, m) {
                    // Every cut, all the way along it.
                    let n = (distance([a[0], a[1]], [to[0], to[1]]) / 0.05)
                        .ceil()
                        .max(1.0);
                    for i in 0..=n as usize {
                        let t = i as f64 / n;
                        let q = [a[0] + (to[0] - a[0]) * t, a[1] + (to[1] - a[1]) * t];
                        assert!(
                            region.contains(q) && region.distance_to_boundary(q) > 2.0 - 0.02,
                            "ramp {ramp}: the tool is at {q:?} on the way to {to:?}"
                        );
                    }
                }
                at = Some(to);
            }
        }
    }

    #[test]
    fn one_nest_of_rings_is_finished_before_the_next() {
        // Two rooms joined by a passage: away from the walls the rings fall
        // into two nests, one in each room.
        let outline = vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 7.5],
            [30.0, 7.5],
            [30.0, 0.0],
            [50.0, 0.0],
            [50.0, 20.0],
            [30.0, 20.0],
            [30.0, 12.5],
            [20.0, 12.5],
            [20.0, 20.0],
            [0.0, 20.0],
        ];
        let region = Region::new(outline);
        let p = ClearParams {
            depth: 1.0,
            ..params()
        };
        let (moves, pocket) = run(std::slice::from_ref(&region), &p);
        // Everything the tool can reach is still cut.
        assert!((total_area(&pocket) - region.area()).abs() < 8.0);
        // The tool changes rooms a few times in all: into the second room,
        // and round the ring that takes in both. Not after every ring.
        let mut side: Option<bool> = None;
        let mut changes = 0;
        for q in feeds(&moves) {
            if (q[0] - 25.0).abs() < 5.0 {
                continue;
            }
            let right = q[0] > 25.0;
            if side.is_some_and(|s| s != right) {
                changes += 1;
            }
            side = Some(right);
        }
        assert!(changes <= 4, "{changes} changes of room");
    }

    #[test]
    fn side_to_side_passes_cover_the_area_and_stay_in_it() {
        let region = Region::with_holes(
            rect(0.0, 0.0, 40.0, 30.0),
            vec![rect_cw(15.0, 10.0, 25.0, 20.0)],
        );
        let p = ClearParams {
            depth: 1.0,
            ..params()
        };
        let centres = centres(std::slice::from_ref(&region), &[], p.tool_diameter);
        let mut path = PathBuilder::new(5.0);
        path.start_tool(7, 12000);
        let pocket = raster_centres(&mut path, &centres, &p, true, PassDirection::Longer);
        let moves = path.finish();
        let cuts = feeds(&moves);
        for q in &cuts {
            let xy = [q[0], q[1]];
            assert!(
                region.contains(xy) && region.distance_to_boundary(xy) > 2.0 - 0.02,
                "tool cut into the wall at {xy:?}"
            );
        }
        // Most of the cutting is straight across, along the longer side.
        let (mut across, mut all) = (0.0, 0.0);
        for pair in cuts.windows(2) {
            let d = distance([pair[0][0], pair[0][1]], [pair[1][0], pair[1][1]]);
            all += d;
            if (pair[0][1] - pair[1][1]).abs() < 1e-9 {
                across += d;
            }
        }
        assert!(across > 0.6 * all, "{across} of {all} mm across");
        // Nothing the tool can reach is left standing.
        let (mut x, mut worst) = (0.05, 0.0_f64);
        while x < 40.0 {
            let mut y = 0.05;
            while y < 30.0 {
                if pocket.iter().any(|r| r.contains([x, y])) {
                    worst = worst.max(distance_to_cuts(&moves, 1.0, [x, y]));
                }
                y += 0.25;
            }
            x += 0.25;
        }
        assert!(worst < 2.0 + 0.02, "{worst} mm from the nearest cut");
    }

    #[test]
    fn tool_centre_never_comes_closer_to_the_wall_than_its_radius() {
        let region = Region::with_holes(
            rect(0.0, 0.0, 40.0, 30.0),
            vec![rect_cw(15.0, 10.0, 25.0, 20.0)],
        );
        let (moves, _) = run(std::slice::from_ref(&region), &params());
        let cuts = feeds(&moves);
        assert!(!cuts.is_empty());
        for p in cuts {
            let xy = [p[0], p[1]];
            assert!(region.contains(xy), "tool centre left the region at {xy:?}");
            assert!(
                region.distance_to_boundary(xy) > 2.0 - 0.01,
                "tool cut into the wall at {xy:?}"
            );
        }
    }

    /// Distance from `q` to the nearest cut at full depth.
    fn distance_to_cuts(moves: &[Move], depth: f64, q: Point) -> f64 {
        let mut best = f64::INFINITY;
        let mut from: Option<[f64; 3]> = None;
        for m in moves {
            let to = match m {
                Move::Feed { to, .. } | Move::Rapid { to } => *to,
                _ => continue,
            };
            if let (Some(a), Move::Feed { .. }) = (from, m) {
                if (a[2] + depth).abs() < 1e-9 && (to[2] + depth).abs() < 1e-9 {
                    let (dx, dy) = (to[0] - a[0], to[1] - a[1]);
                    let len2 = dx * dx + dy * dy;
                    let t = if len2 > 0.0 {
                        (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    best = best.min(distance(q, [a[0] + t * dx, a[1] + t * dy]));
                }
            }
            from = Some(to);
        }
        best
    }

    #[test]
    fn a_stepover_above_the_radius_leaves_nothing_standing() {
        // A square whose middle the next ring in no longer fits, a ring-shaped
        // area, and a shape with sharp corners.
        let shapes = [
            Region::new(rect(0.0, 0.0, 8.4, 8.4)),
            Region::with_holes(
                rect(0.0, 0.0, 30.0, 22.0),
                vec![rect_cw(9.0, 8.0, 21.0, 14.0)],
            ),
            Region::new(star(0.0, 0.0, 30.0, 14.0)),
        ];
        for stepover in [2.1, 2.4, 3.0, 3.9] {
            let p = ClearParams {
                stepover,
                depth: 1.0,
                ..params()
            };
            for shape in &shapes {
                let (moves, pocket) = run(std::slice::from_ref(shape), &p);
                let (mut x, mut worst) = (-32.0, 0.0_f64);
                while x < 32.0 {
                    let mut y = -32.0;
                    while y < 32.0 {
                        if pocket.iter().any(|r| r.contains([x, y])) {
                            worst = worst.max(distance_to_cuts(&moves, 1.0, [x, y]));
                        }
                        y += 0.1;
                    }
                    x += 0.1;
                }
                assert!(
                    worst < 2.0 + 0.02,
                    "stepover {stepover}: material left {worst} mm from the nearest cut"
                );
            }
        }
    }

    #[test]
    fn depth_is_reached_in_even_passes_no_deeper_than_the_stepdown() {
        let (moves, _) = run(
            &[Region::new(rect(0.0, 0.0, 20.0, 20.0))],
            &ClearParams {
                depth: 2.5,
                ..params()
            },
        );
        let mut depths: Vec<f64> = feeds(&moves).iter().map(|p| p[2]).collect();
        depths.sort_by(|a, b| b.partial_cmp(a).unwrap());
        depths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        // 2.5 mm at up to 1 mm per pass is three passes of 0.833 mm.
        let expected = [-2.5 / 3.0, -5.0 / 3.0, -2.5];
        assert_eq!(depths.len(), 3);
        for (d, e) in depths.iter().zip(expected) {
            assert!((d - e).abs() < 1e-9);
        }
    }

    #[test]
    fn rapids_never_go_below_the_floor_cut_by_the_previous_pass() {
        let (moves, _) = run(&[Region::new(star(0.0, 0.0, 30.0, 14.0))], &params());
        let mut lowest_cut: f64 = 0.0;
        for m in &moves {
            match m {
                Move::Feed { to, .. } => lowest_cut = lowest_cut.min(to[2]),
                // A rapid may only descend into space already cleared, and stops short of it.
                Move::Rapid { to } => assert!(
                    to[2] >= lowest_cut + PLUNGE_CLEARANCE - 1e-9,
                    "rapid to {to:?}"
                ),
                _ => {}
            }
        }
        assert!((lowest_cut + 3.0).abs() < 1e-9);
    }

    #[test]
    fn ends_at_safe_height_with_the_spindle_off() {
        let (moves, _) = run(&[Region::new(rect(0.0, 0.0, 20.0, 20.0))], &params());
        assert_eq!(moves.last(), Some(&Move::SpindleOff));
        let last_position = moves.iter().rev().find_map(|m| {
            if let Move::Rapid { to } = m {
                Some(*to)
            } else {
                None
            }
        });
        assert_eq!(last_position.unwrap()[2], 5.0);
    }

    #[test]
    fn resulting_pocket_has_corners_rounded_to_the_tool_radius() {
        let (_, pocket) = run(&[Region::new(rect(0.0, 0.0, 20.0, 20.0))], &params());
        // A 20 mm square opened by a 2 mm radius.
        assert!((total_area(&pocket) - (400.0 - (4.0 - PI) * 4.0)).abs() < 0.05);
    }

    #[test]
    fn a_tool_wider_than_the_shape_is_an_error() {
        let mut path = PathBuilder::new(5.0);
        assert_eq!(
            clear(
                &mut path,
                &[Region::new(rect(0.0, 0.0, 3.0, 3.0))],
                &params()
            ),
            Err(ClearError::ToolTooWide)
        );
    }

    /// An L-shaped pocket: a 6 mm tool leaves the inside corners and cannot
    /// enter the 4 mm wide arm at all.
    fn pocket_with_a_narrow_arm() -> Region {
        Region::new(vec![
            [0.0, 0.0],
            [30.0, 0.0],
            [30.0, 20.0],
            [20.0, 20.0],
            [20.0, 40.0],
            [16.0, 40.0],
            [16.0, 20.0],
            [0.0, 20.0],
        ])
    }

    #[test]
    fn a_smaller_tool_goes_only_where_material_is_left() {
        let pocket = pocket_with_a_narrow_arm();
        let regions = std::slice::from_ref(&pocket);
        let big = ClearParams {
            tool_diameter: 6.0,
            stepover: 2.4,
            ..params()
        };
        let small = ClearParams {
            tool_diameter: 2.0,
            stepover: 0.8,
            ..params()
        };
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        let already = clear(&mut path, regions, &big).unwrap();
        let big_moves = path.finish().len();

        let where_to = centres(regions, &already, small.tool_diameter);
        assert!(!where_to.is_empty());
        let mut path = PathBuilder::new(5.0);
        path.start_tool(2, 12000);
        let swept = clear_centres(&mut path, &where_to, &small);
        let moves = path.finish();
        let cuts = feeds(&moves);
        assert!(!cuts.is_empty());

        // Never into a wall, and never far from material the big tool left.
        let left: Vec<Region> = difference(&pocket, &already);
        for q in &cuts {
            let xy = [q[0], q[1]];
            assert!(pocket.contains(xy) && pocket.distance_to_boundary(xy) > 1.0 - 0.01);
            let to_material = left
                .iter()
                .map(|r| {
                    if r.contains(xy) {
                        0.0
                    } else {
                        r.distance_to_boundary(xy)
                    }
                })
                .fold(f64::INFINITY, f64::min);
            assert!(
                to_material < 1.0 + REST_MARGIN + 0.05,
                "{xy:?} is {to_material} from any material"
            );
        }
        // The arm is cleared along its whole length.
        assert!(cuts.iter().any(|q| q[1] > 38.5));

        // Together the two reach all that the small tool reaches alone.
        let mut alone = PathBuilder::new(5.0);
        alone.start_tool(2, 12000);
        let wanted = clear(&mut alone, regions, &small).unwrap();
        let both: Vec<Region> = already.iter().chain(swept.iter()).cloned().collect();
        let missed: f64 = wanted
            .iter()
            .flat_map(|r| difference(r, &both))
            .map(|r| r.area())
            .sum();
        assert!(missed < 0.05, "{missed} mm² not reached");
        // And the small tool has far less to do than on its own.
        assert!(moves.len() * 2 < alone.finish().len());
        assert!(big_moves > 0);
    }

    #[test]
    fn a_tool_with_nothing_left_to_cut_gets_nowhere_to_go() {
        let pocket = pocket_with_a_narrow_arm();
        let regions = std::slice::from_ref(&pocket);
        let small = ClearParams {
            tool_diameter: 2.0,
            stepover: 0.8,
            ..params()
        };
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        let already = clear(&mut path, regions, &small).unwrap();
        // A larger tool after a smaller one, and the same tool twice.
        assert!(centres(regions, &already, 6.0).is_empty());
        assert!(centres(regions, &already, 2.0).is_empty());
    }

    #[test]
    fn parts_the_tool_cannot_enter_are_left_alone() {
        // Two squares joined by a neck narrower than the tool.
        let dumbbell = Region::new(vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [14.0, 4.0],
            [14.0, 0.0],
            [24.0, 0.0],
            [24.0, 10.0],
            [14.0, 10.0],
            [14.0, 6.0],
            [10.0, 6.0],
            [10.0, 10.0],
            [0.0, 10.0],
        ]);
        let (moves, pocket) = run(&[dumbbell], &params());
        assert_eq!(pocket.len(), 2);
        for p in feeds(&moves) {
            assert!(
                !(10.5..13.5).contains(&p[0]),
                "tool cut through the neck at {p:?}"
            );
        }
    }

    #[test]
    fn a_ramp_starts_where_the_ring_runs_straight() {
        // A 30 x 20 rectangle with corners rounded to 3 mm, counter-clockwise
        // from the bottom side: each corner is 12 short pieces.
        let mut ring: Ring = Vec::new();
        for (cx, cy, a0) in [
            (27.0, 3.0, -90.0_f64),
            (27.0, 17.0, 0.0),
            (3.0, 17.0, 90.0),
            (3.0, 3.0, 180.0),
        ] {
            ring.extend((0..=12).map(|i| {
                let a = (a0 + 90.0 * i as f64 / 12.0).to_radians();
                [cx + 3.0 * a.cos(), cy + 3.0 * a.sin()]
            }));
        }
        let straight_before = |i: usize| {
            let (a, b) = (ring[(i + ring.len() - 1) % ring.len()], ring[i]);
            distance(a, b)
        };
        // Nearest the top right corner's middle, a ramp of 10 mm fits the
        // right side (14 mm), which ends where the corner begins.
        let from = Some([29.1, 19.1]);
        let start = ramp_start(&ring, from, 10.0);
        assert_eq!(ring[start], [30.0, 17.0]);
        assert!((straight_before(start) - 14.0).abs() < 1e-9);
        // The run that leads up to it is that side and nothing else.
        let run = ring_run(&ring, start, 10.0);
        assert_eq!(run, vec![[30.0, 3.0], [30.0, 17.0]]);
        // 20 mm fits only the long sides (24 mm): the nearer one's end.
        let start = ramp_start(&ring, from, 20.0);
        assert_eq!(ring[start], [27.0, 0.0]);
        let start = ramp_start(&ring, Some([2.0, 21.0]), 20.0);
        assert_eq!(ring[start], [3.0, 20.0]);
        // Longer than any side: the end of a longest one.
        let start = ramp_start(&ring, from, 50.0);
        assert!((straight_before(start) - 24.0).abs() < 1e-9);
        // No ramp, and a ring with no straight stretch: the nearest point.
        assert_eq!(ramp_start(&ring, from, 0.0), nearest_vertex(&ring, from));
        let round: Ring = (0..90)
            .map(|i| {
                let a = (i as f64 * 4.0).to_radians();
                [10.0 * a.cos(), 10.0 * a.sin()]
            })
            .collect();
        let from = Some([0.0, 11.0]);
        assert_eq!(ramp_start(&round, from, 8.0), nearest_vertex(&round, from));
        // Wobble of a thousandth along a side, as outlines have it, does
        // not make it less of a straight stretch.
        let mut wobbly = ring.clone();
        wobbly.insert(13, [30.0005, 10.0]);
        let start = ramp_start(&wobbly, Some([29.1, 19.1]), 10.0);
        assert_eq!(wobbly[start], [30.0, 17.0]);
        // A straight stretch made of several pieces in a line counts whole.
        let pieces: Ring = vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [8.0, 0.0],
            [12.0, 0.0],
            [12.0, 3.0],
            [0.0, 3.0],
        ];
        assert_eq!(pieces[ramp_start(&pieces, Some([12.0, -1.0]), 10.0)], [12.0, 0.0]);
    }

    /// The finishing pass goes down by its tool's width while what it takes
    /// off the walls is at most a tenth of that width, exactly a tenth
    /// within, and by its row's stepdown, never more than the tool's width,
    /// above that: 4 mm deep with a stepdown of 0.5. If this fails, a thin
    /// tool, or one asked to take much off its walls, is driven deep into
    /// them at once.
    #[test]
    fn a_finishing_pass_goes_down_by_its_tools_width_only_while_it_is_light() {
        for (tool, stepdown, allowance, expected) in [
            (1.0, 0.5, 0.1, vec![1.0, 2.0, 3.0, 4.0]),
            (1.0, 0.5, 0.11, (1..=8).map(|k| k as f64 * 0.5).collect()),
            (0.8, 0.5, 0.1, (1..=8).map(|k| k as f64 * 0.5).collect()),
            (3.175, 0.5, 0.3, vec![2.0, 4.0]),
            (3.175, 0.5, 0.4, (1..=8).map(|k| k as f64 * 0.5).collect()),
            // A stepdown wider than the tool: the tool's width.
            (0.8, 2.0, 0.1, (1..=5).map(|k| k as f64 * 0.8).collect()),
        ] {
            let p = ClearParams {
                tool_diameter: tool,
                depth: 4.0,
                stepdown,
                ..params()
            };
            let mut path = PathBuilder::new(5.0);
            path.start_tool(7, 12000);
            let step = finish_walls(&mut path, &[Region::new(rect(0.0, 0.0, 30.0, 20.0))], &[], &p, allowance);
            let got = depths(&path.finish());
            assert_eq!(got.len(), expected.len(), "{tool} {allowance}: {got:?}");
            for (d, e) in got.iter().zip(&expected) {
                assert!((d - e).abs() < 1e-9, "{tool} {allowance}: {got:?}");
            }
            // Said to be held only where that took more passes.
            let more = expected.len() > crate::ops::pass_count(4.0, tool);
            assert_eq!(step, more.then(|| finish_step(tool, stepdown, allowance)), "{tool} {allowance}");
        }
        assert!(crate::ops::light_finish(0.1, 1.0));
        assert!(crate::ops::light_finish(0.3, 3.0));
        assert!(!crate::ops::light_finish(0.1001, 1.0));
    }

    /// Of a pocket, the held pass is said only where it takes more passes
    /// than steps of the tool's width: a stepdown wider than the tool goes
    /// by its width, as before; 1.2 deep with a 0.8 mm tool and a stepdown
    /// of 1.5 is two passes either way. If this fails, a pocket is told it
    /// is held where nothing changed.
    #[test]
    fn a_pocket_is_said_to_be_held_only_where_it_takes_more_passes() {
        for (tool, depth, stepdown, allowance) in [(3.0, 4.0, 4.0, 0.4), (0.8, 1.2, 1.5, 0.1)] {
            let p = ClearParams {
                tool_diameter: tool,
                depth,
                stepdown,
                ..params()
            };
            let mut path = PathBuilder::new(5.0);
            path.start_tool(7, 12000);
            assert_eq!(finish_walls(&mut path, &[Region::new(rect(0.0, 0.0, 30.0, 20.0))], &[], &p, allowance), None);
        }
    }

    /// A ring a hair wider than the tool: its track comes out of the offset
    /// as a hundred scraps, half of them too short to ramp down along.
    fn band_one_tool_wide() -> (Region, Vec<Region>) {
        let mut inner = circle(0.0, 0.0, 10.0, 107);
        inner.reverse();
        let band = Region::with_holes(circle(0.0, 0.0, 14.001, 100), vec![inner]);
        let tracks = offset(std::slice::from_ref(&band), -2.0);
        (band, tracks)
    }

    fn finish_band(p: &ClearParams) -> (Region, Vec<Region>, Vec<Move>) {
        let (band, tracks) = band_one_tool_wide();
        let mut path = PathBuilder::new(5.0);
        path.start_tool(7, 12000);
        finish_walls(&mut path, &tracks, std::slice::from_ref(&band), p, 0.07);
        (band, tracks, path.finish())
    }

    fn band_params(ramp: f64) -> ClearParams {
        ClearParams {
            depth: 1.0,
            ramp,
            ..params()
        }
    }

    #[test]
    fn a_track_broken_into_scraps_is_followed_at_depth_not_dabbed_into() {
        let (_, tracks) = band_one_tool_wide();
        let rings: Vec<&Ring> = tracks.iter().flat_map(|r| r.rings()).collect();
        let scraps = rings.iter().filter(|r| perimeter(r) < MIN_RAMP_RUN).count();
        assert!(rings.len() > 50 && scraps > 20, "{} rings, {scraps} too short to ramp along", rings.len());

        let (band, _, moves) = finish_band(&band_params(0.0875));
        let mut at: Option<[f64; 3]> = None;
        let mut lifts = 0;
        let mut steepest = 0.0_f64;
        for m in &moves {
            let to = match m {
                Move::Feed { to, .. } | Move::Rapid { to } => *to,
                _ => continue,
            };
            if let Some(a) = at {
                let across = distance([a[0], a[1]], [to[0], to[1]]);
                let down = a[2] - to[2];
                if matches!(m, Move::Feed { .. }) && down > 1e-9 {
                    // Straight down only to the surface it starts from.
                    if across < 1e-9 {
                        assert!(to[2] >= -1e-9, "a straight plunge of {down} mm to {to:?}");
                    } else {
                        steepest = steepest.max(down / across);
                    }
                }
                if matches!(m, Move::Rapid { .. }) && to[2] > a[2] && a[2] < 0.0 {
                    lifts += 1;
                }
                // Below the surface, the tool's edge strays no more than the
                // slack outside the band, checked along every cut.
                if to[2] < 0.0 && matches!(m, Move::Feed { .. }) {
                    let n = (across / 0.005).ceil().max(1.0) as usize;
                    for i in 0..=n {
                        let t = i as f64 / n as f64;
                        let q = [a[0] + (to[0] - a[0]) * t, a[1] + (to[1] - a[1]) * t];
                        assert!(
                            band.contains(q) && band.distance_to_boundary(q) > 2.0 - TRACK_SLACK - 1e-3,
                            "the tool's centre at {q:?} is {} from the band's edge",
                            band.distance_to_boundary(q)
                        );
                    }
                }
            }
            at = Some(to);
        }
        assert!(steepest <= 0.0875 + 1e-6, "slope {steepest}");
        // Once down, it stays down round the ring.
        assert!(lifts <= 2, "lifted out {lifts} times");
        // And every scrap of the track is gone round at the floor.
        let floor: Vec<Point> = feeds(&moves)
            .iter()
            .filter(|q| (q[2] + 1.0).abs() < 1e-9)
            .map(|q| [q[0], q[1]])
            .collect();
        for ring in &rings {
            for v in ring.iter() {
                assert!(floor.iter().any(|q| distance(*q, *v) < 1e-9), "{v:?} is never cut at the floor");
            }
        }
    }

    /// Without a ramp the scraps are still joined at depth: the tool goes
    /// straight down once, where the row says to plunge.
    #[test]
    fn scraps_are_joined_at_depth_with_no_ramp_too() {
        let (_, _, moves) = finish_band(&band_params(0.0));
        let plunges = moves
            .windows(2)
            .filter(|w| match (&w[0], &w[1]) {
                (Move::Rapid { to: a } | Move::Feed { to: a, .. }, Move::Feed { to: b, .. }) => {
                    distance([a[0], a[1]], [b[0], b[1]]) < 1e-9 && b[2] < -1e-9 && b[2] < a[2]
                }
                _ => false,
            })
            .count();
        assert!(plunges <= 2, "{plunges} plunges");
    }

    #[test]
    fn a_straight_run_keeps_within_its_area_and_to_its_length() {
        let within = vec![Region::new(rect(0.0, 0.0, 10.0, 0.2))];
        // The area a 4 mm tool goes along with that much room.
        let area = vec![Region::new(rect(-2.0, -2.0, 12.0, 2.2))];
        let run = straight_run(&within, &area, 2.0, [9.0, 0.1], 5.0);
        assert_eq!(run.len(), 2);
        assert!((distance(run[0], run[1]) - 5.0).abs() < 1e-9, "{run:?}");
        assert!(stays_inside(&within, run[0], run[1], 0.01) && within[0].contains(run[0]));
        // Only 1 mm to go the other way, and 9 the way it goes.
        let run = straight_run(&within, &area, 2.0, [1.0, 0.1], 20.0);
        assert!((distance(run[0], run[1]) - 9.0).abs() < RUN_SCAN + 1e-9, "{run:?}");
        // Nowhere long enough: just the end, to go straight down at.
        let tiny = vec![Region::new(rect(0.0, 0.0, 0.3, 0.3))];
        let tiny_area = vec![Region::new(rect(-2.0, -2.0, 2.3, 2.3))];
        assert_eq!(straight_run(&tiny, &tiny_area, 2.0, [0.15, 0.15], 5.0), vec![[0.15, 0.15]]);
        assert_eq!(straight_run(&within, &area, 2.0, [9.0, 0.1], 0.0), vec![[9.0, 0.1]]);
    }

    fn finish(tracks: &[Region], area: &[Region], p: &ClearParams) -> Vec<Move> {
        let mut path = PathBuilder::new(5.0);
        path.start_tool(7, 12000);
        finish_walls(&mut path, tracks, area, p, 0.07);
        path.finish()
    }

    /// A scrap in a strip a hair wider than the tool, entered down a straight
    /// way along the strip: the way is gone along again at the floor, so no
    /// slope is left of it.
    #[test]
    fn the_straight_way_down_into_a_scrap_is_left_flat() {
        let area = vec![Region::new(rect(-2.0, -2.0, 12.0, 2.01))];
        let tracks = vec![Region::new(rect(9.0, 0.0, 9.05, 0.01))];
        let p = band_params(0.0875);
        let moves = finish(&tracks, &area, &p);
        let floor: Vec<[f64; 3]> = feeds(&moves).into_iter().filter(|q| (q[2] + 1.0).abs() < 1e-9).collect();
        let reach = floor.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min);
        assert!(reach < 1.0, "the floor is cut back only to x = {reach}");
        let mut at: Option<[f64; 3]> = None;
        for m in &moves {
            let to = match m {
                Move::Feed { to, .. } | Move::Rapid { to } => *to,
                _ => continue,
            };
            if let (Some(a), Move::Feed { .. }) = (at, m) {
                let across = distance([a[0], a[1]], [to[0], to[1]]);
                if a[2] - to[2] > 1e-9 {
                    assert!(across > 1e-9 || to[2] >= -1e-9, "straight down to {to:?}");
                    assert!(across < 1e-9 || (a[2] - to[2]) / across <= 0.0875 + 1e-6);
                }
            }
            at = Some(to);
        }
    }

    /// Scraps far apart, each with a straight way down into it: the tool comes
    /// up and goes down into the next rather than across at depth, which
    /// would take longer.
    #[test]
    fn a_far_scrap_with_a_way_down_is_not_gone_to_at_depth() {
        let area = vec![Region::new(rect(-2.0, -2.0, 42.0, 2.01))];
        let tracks = vec![
            Region::new(rect(5.0, 0.0, 5.05, 0.01)),
            Region::new(rect(35.0, 0.0, 35.05, 0.01)),
        ];
        let p = ClearParams {
            depth: 0.2,
            ramp: 0.0875,
            ..params()
        };
        let moves = finish(&tracks, &area, &p);
        let long_at_depth = moves.windows(2).any(|w| match (&w[0], &w[1]) {
            (Move::Feed { to: a, .. }, Move::Feed { to: b, .. }) => {
                a[2] < -0.1 && b[2] < -0.1 && distance([a[0], a[1]], [b[0], b[1]]) > 20.0
            }
            _ => false,
        });
        assert!(!long_at_depth, "{moves:?}");
        let lifts = moves.iter().filter(|m| matches!(m, Move::Rapid { to } if to[2] > 0.0)).count();
        assert!(lifts >= 2, "{moves:?}");
    }

    /// A scrap beside a wide area changes nothing of how the area's walls
    /// are finished: those moves come first, as they did without it.
    #[test]
    fn a_scrap_leaves_the_rest_of_the_finishing_as_it_was() {
        let wide = Region::new(rect(0.0, 0.0, 30.0, 20.0));
        let area = vec![offset(std::slice::from_ref(&wide), 2.0).remove(0)];
        let p = band_params(0.0875);
        let alone = finish(std::slice::from_ref(&wide), &area, &p);
        let scrap = Region::new(rect(0.0, 0.0, 0.05, 0.05));
        let with = finish(&[scrap, wide], &area, &p);
        // All but the last lift out of the wide ring's moves.
        let body = &alone[..alone.len() - 2];
        assert_eq!(&with[..body.len()], body);
    }

    /// An empty ring among the tracks is passed over.
    #[test]
    fn an_empty_track_is_passed_over() {
        let area = vec![Region::new(rect(-2.0, -2.0, 12.0, 2.01))];
        let tracks = vec![Region::new(Vec::new()), Region::new(rect(9.0, 0.0, 9.05, 0.01))];
        let moves = finish(&tracks, &area, &band_params(0.0875));
        assert!(feeds(&moves).iter().any(|q| (q[2] + 1.0).abs() < 1e-9));
    }

    /// A straight way down is never so near half a millimetre that the
    /// rounding of its length has the ramp go straight down instead.
    #[test]
    fn a_straight_way_down_is_clear_of_the_shortest_ramped_along() {
        for long in [0.45, 0.5, 0.52, 0.55, 0.6, 0.65] {
            let within = vec![Region::new(rect(0.0, 0.0, long, 0.04))];
            let area = vec![Region::new(rect(-1.98, -1.98, long + 1.98, 2.02))];
            let run = straight_run(&within, &area, 2.0, [long - 0.001, 0.02], 5.0);
            if run.len() == 2 {
                assert!(distance(run[0], run[1]) > MIN_RAMP_RUN, "{long}: {run:?}");
            }
        }
    }

    fn helix_params() -> ClearParams {
        // About 5 degrees.
        ClearParams {
            ramp: 0.0875,
            helix: true,
            ..params()
        }
    }

    /// Clears `region` with `p`, in rings or side to side, after `already`
    /// was cut by a tool before: the moves, where the tool's centre was
    /// allowed and how it went down.
    fn cleared(
        region: &Region,
        already: &[Region],
        p: &ClearParams,
        raster: bool,
    ) -> (Vec<Move>, Vec<Region>, crate::toolpath::Helices) {
        let allowed = centres(std::slice::from_ref(region), already, p.tool_diameter);
        let mut path = PathBuilder::new(5.0);
        path.start_tool(7, 12000);
        if raster {
            raster_centres(&mut path, &allowed, p, true, PassDirection::Longer);
        } else {
            clear_centres(&mut path, &allowed, p);
        }
        let helices = path.helices();
        (path.finish(), allowed, helices)
    }

    /// The way down round a helix, as the moves have it: the tool's centre
    /// stays where it may go, comes straight down only through the clearance,
    /// never goes down steeper than the ramp, and round each helix turns one
    /// way, counter-clockwise, going down all the time, when every way down
    /// was `round_only` a helix (else a ramp along a ring may turn either
    /// way, and a way in too short to ramp along is plunged into, as it was).
    /// Returns how many pieces went down round a curve, and how many times
    /// it plunged deeper than the clearance.
    fn check_helices(moves: &[Move], allowed: &[Region], ramp: f64, round_only: bool, what: &str) -> (usize, usize) {
        let mut at: Option<[f64; 3]> = None;
        let mut plunges = 0;
        let mut before: Option<[f64; 3]> = None;
        let mut round = 0;
        for m in moves {
            let to = match m {
                Move::Feed { to, .. } | Move::Rapid { to } => *to,
                _ => continue,
            };
            if let (Some(a), Move::Feed { .. }) = (at, m) {
                let xy = [to[0], to[1]];
                assert!(
                    allowed.iter().any(|r| r.contains(xy))
                        || allowed.iter().map(|r| r.distance_to_boundary(xy)).fold(f64::INFINITY, f64::min)
                            <= 1e-6,
                    "{what}: {to:?} is outside where the tool's centre may go"
                );
                let across = distance([a[0], a[1]], xy);
                let down = a[2] - to[2];
                if down > 1e-9 && across < 1e-9 {
                    assert!(
                        !round_only || down <= PLUNGE_CLEARANCE + 1e-9,
                        "{what}: a straight plunge of {down} mm to {to:?}"
                    );
                    if down > PLUNGE_CLEARANCE + 1e-9 {
                        plunges += 1;
                    }
                } else if down > 1e-9 {
                    // Chords of the circle: a hair shorter than the arc.
                    assert!(down / across <= ramp * 1.001 + 1e-9, "{what}: slope {} to {to:?}", down / across);
                    if let Some(b) = before.filter(|b| b[2] > a[2] + 1e-9 && distance([b[0], b[1]], [a[0], a[1]]) > 1e-9) {
                        let u = [a[0] - b[0], a[1] - b[1]];
                        let v = [to[0] - a[0], to[1] - a[1]];
                        let turn = u[0] * v[1] - u[1] * v[0];
                        assert!(!round_only || turn > 0.0, "{what}: turns back or the other way at {a:?}");
                        round += 1;
                    }
                }
            }
            before = at;
            at = Some(to);
        }
        (round, plunges)
    }

    /// The helical arcs the file has for the moves, as (drop, length in the
    /// plane, clockwise) each.
    fn helical_arcs(moves: &[Move]) -> Vec<(f64, f64, bool)> {
        let fitted = crate::toolpath::fit_arcs(moves, crate::toolpath::ARC_FIT_TOLERANCE);
        let mut at: Option<[f64; 3]> = None;
        let mut out = Vec::new();
        for m in &fitted {
            match m {
                Move::Arc { to, center, clockwise, .. } => {
                    let a = at.unwrap();
                    if a[2] - to[2] > 1e-9 {
                        let r = distance([a[0], a[1]], *center);
                        let from = (a[1] - center[1]).atan2(a[0] - center[0]);
                        let till = (to[1] - center[1]).atan2(to[0] - center[0]);
                        let mut sweep = if *clockwise { from - till } else { till - from };
                        if sweep <= 0.0 {
                            sweep += 2.0 * PI;
                        }
                        out.push((a[2] - to[2], r * sweep, *clockwise));
                    }
                    at = Some(*to);
                }
                Move::Feed { to, .. } | Move::Rapid { to } => at = Some(*to),
                Move::RapidXy { .. } | Move::ToolChange { .. } => at = None,
                _ => {}
            }
        }
        out
    }

    #[test]
    fn into_a_round_hole_twice_the_tool_wide_the_tool_goes_down_round_a_helix_at_the_ramps_slope() {
        let hole = Region::new(circle(20.0, 20.0, 4.0, 360));
        let p = helix_params();
        let (moves, allowed, helices) = cleared(&hole, &[], &p, false);
        // Once in each of the three passes, and every time round a helix.
        assert_eq!(
            helices,
            crate::toolpath::Helices { fitted: 3, ..Default::default() }
        );
        let (round, _) = check_helices(&moves, &allowed, p.ramp, true, "round hole");
        assert!(round > 100, "{round} pieces round");
        // The file has it as arcs at the ramp's slope, one way round, a few
        // to a turn, and nothing goes down along a straight line.
        let arcs = helical_arcs(&moves);
        assert!(arcs.len() >= 6, "{arcs:?}");
        for (drop, length, clockwise) in &arcs {
            assert!(!clockwise);
            assert!((drop / length - p.ramp).abs() < 1e-6, "slope {}", drop / length);
        }
        let dropped: f64 = arcs.iter().map(|a| a.0).sum();
        assert!((dropped - 3.0).abs() < 1e-6, "{dropped}");
        let fitted = crate::toolpath::fit_arcs(&moves, crate::toolpath::ARC_FIT_TOLERANCE);
        let mut at: Option<[f64; 3]> = None;
        for m in &fitted {
            if let (Some(a), Move::Feed { to, .. }) = (at, m) {
                let across = distance([a[0], a[1]], [to[0], to[1]]);
                assert!(!(a[2] - to[2] > 1e-9 && across > 1e-9), "a straight cut down to {to:?}");
            }
            if let Move::Feed { to, .. } | Move::Rapid { to } | Move::Arc { to, .. } = m {
                at = Some(*to);
            }
        }
        // The pocket is cleared to its floor all the same.
        assert!(feeds(&moves).iter().all(|q| q[2] >= -3.0 - 1e-9));
        assert!(feeds(&moves).iter().any(|q| (q[2] + 3.0).abs() < 1e-9));
    }

    #[test]
    fn a_helix_ends_where_the_way_in_does_at_its_depth_and_feeds_as_a_ramp() {
        let allowed = vec![Region::new(circle(10.0, 10.0, 2.0, 360))];
        let p = ClearParams {
            plunge: 30.0,
            ..helix_params()
        };
        let entry = [11.8, 10.0];
        let run = [[11.8, 8.0], entry];
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        go_down(&mut path, &allowed, &run, -1.0, -2.0, &p);
        assert_eq!(path.position(), Some([11.8, 10.0, -2.0]));
        assert_eq!(path.helices().fitted, 1);
        let moves = path.finish();
        // Round a circle 0.9 of the tool across: its centre is the hole's.
        let mut length = 0.0;
        let mut at: Option<[f64; 3]> = None;
        let fast = 30.0 * (1.0 + 0.0875_f64.powi(2)).sqrt() / 0.0875;
        for m in &moves {
            if let (Some(a), Move::Feed { to, feed }) = (at, m) {
                if a[2] - to[2] > 1e-9 && distance([a[0], a[1]], [to[0], to[1]]) > 1e-9 {
                    length += distance([a[0], a[1]], [to[0], to[1]]);
                    assert!((distance([to[0], to[1]], [10.0, 10.0]) - 1.8).abs() < 1e-6, "{to:?}");
                    assert!((feed - fast).abs() < 1e-9, "{feed}");
                }
            }
            if let Move::Feed { to, .. } | Move::Rapid { to } = m {
                at = Some(*to);
            }
        }
        // 1 mm down at 0.0875 is 11.43 mm round; the chords are a hair shorter.
        assert!(length < 1.0 / 0.0875 + 1e-9 && length > 1.0 / 0.0875 * 0.999, "{length}");
        check_helices(&moves, &allowed, p.ramp, true, "one helix");
    }

    #[test]
    fn a_tool_down_at_the_way_in_goes_across_to_the_helix_without_lifting() {
        let allowed = vec![Region::new(rect(0.0, 0.0, 30.0, 20.0))];
        let p = helix_params();
        let run = [[20.0, 10.0], [10.0, 10.0]];
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        path.rapid_to([10.0, 10.0], 0.0);
        path.feed_to([10.0, 10.0, -1.0], 100.0);
        go_down(&mut path, &allowed, &run, -1.0, -2.0, &p);
        assert_eq!(path.position(), Some([10.0, 10.0, -2.0]));
        let moves = path.finish();
        let rapids = moves.iter().filter(|m| matches!(m, Move::Rapid { .. })).count();
        // Down to the start, and up at the end: none in between.
        assert_eq!(rapids, 3, "{moves:?}");
        // Never above the floor it was on.
        assert!(feeds(&moves).iter().skip(1).all(|q| q[2] <= -1.0 + 1e-9));
        check_helices(&moves, &allowed, p.ramp, true, "continuing");
    }

    #[test]
    fn in_a_corner_the_helix_ends_back_along_the_way_in_and_the_tool_goes_on_at_depth() {
        let allowed = vec![Region::new(rect(0.0, 0.0, 30.0, 20.0))];
        let p = helix_params();
        let run = [[10.0, 0.0], [0.0, 0.0]];
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        go_down(&mut path, &allowed, &run, 0.0, -1.0, &p);
        assert_eq!(path.position(), Some([0.0, 0.0, -1.0]));
        assert_eq!(path.helices().fitted, 1);
        let moves = path.finish();
        let cuts = feeds(&moves);
        // The widest circle, 1.8 mm round, touching the side the way in
        // runs along, ends 2 mm along it: back along it at depth from there.
        let foot = cuts.iter().position(|q| (q[2] + 1.0).abs() < 1e-9).unwrap();
        assert!((cuts[foot][0] - 2.0).abs() < 1e-9 && cuts[foot][1].abs() < 1e-9, "{:?}", cuts[foot]);
        assert_eq!(&cuts[foot + 1..], &[[0.0, 0.0, -1.0]]);
        check_helices(&moves, &allowed, p.ramp, true, "corner");
    }

    #[test]
    fn where_no_helix_fits_the_tool_goes_down_as_it_did_and_it_is_counted() {
        // A slot a hair wider than the tool, and a round hole 1.2 times it.
        for (what, region) in [
            ("slot", Region::new(rect(0.0, 0.0, 30.0, 4.6))),
            ("hole", Region::new(circle(10.0, 10.0, 2.4, 360))),
        ] {
            for raster in [false, true] {
                let plain = ClearParams { helix: false, ..helix_params() };
                let (without, _, none) = cleared(&region, &[], &plain, raster);
                let (with, _, helices) = cleared(&region, &[], &helix_params(), raster);
                assert_eq!(with, without, "{what}, raster {raster}");
                assert_eq!(none, crate::toolpath::Helices::default());
                assert_eq!(helices.fitted, 0, "{what}, raster {raster}");
                assert!(helices.ramped + helices.plunged >= 3, "{what}, raster {raster}: {helices:?}");
                assert_eq!(helices.unsloped, 0);
            }
        }
        // A way in too short to ramp along is counted as a plunge.
        let allowed = vec![Region::new(rect(0.0, 0.0, 0.3, 0.3))];
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        go_down(&mut path, &allowed, &[[0.0, 0.1], [0.2, 0.1]], 0.0, -1.0, &helix_params());
        assert_eq!(path.helices(), crate::toolpath::Helices { plunged: 1, ..Default::default() });
        // With no ramp there is no slope to go round at: straight down.
        let flat = ClearParams { ramp: 0.0, ..helix_params() };
        let hole = Region::new(circle(20.0, 20.0, 4.0, 360));
        let (with, _, helices) = cleared(&hole, &[], &flat, false);
        let (without, _, _) = cleared(&hole, &[], &ClearParams { helix: false, ..flat.clone() }, false);
        assert_eq!(with, without);
        assert_eq!(helices, crate::toolpath::Helices { unsloped: 3, ..Default::default() });
    }

    #[test]
    fn helices_stay_where_the_tool_may_go_with_islands_rest_and_side_to_side() {
        let p = helix_params();
        let island = Region::with_holes(rect(0.0, 0.0, 40.0, 30.0), vec![rect_cw(15.0, 10.0, 25.0, 20.0)]);
        let arm = pocket_with_a_narrow_arm();
        // What a 6 mm tool cut of the arm before.
        let before = centres(std::slice::from_ref(&arm), &[], 6.0);
        let already = offset(&before, 3.0);
        let small = ClearParams { tool_diameter: 2.0, stepover: 0.8, ..p.clone() };
        // A stepover over the radius leaves islands between the rings.
        let wide = ClearParams { stepover: 3.0, ..p.clone() };
        for (what, region, already, p) in [
            ("island", &island, &[][..], &p),
            ("rest", &arm, &already[..], &small),
            ("wide stepover", &island, &[][..], &wide),
        ] {
            for raster in [false, true] {
                let (moves, allowed, helices) = cleared(region, already, p, raster);
                let what = format!("{what}, raster {raster}: {helices:?}");
                assert!(helices.fitted >= 3, "{what}");
                let all = helices.ramped + helices.plunged == 0;
                let (round, plunges) = check_helices(&moves, &allowed, p.ramp, all, &what);
                assert!(round > 0, "{what}");
                // Where it plunges, it did without the helix too.
                let plain = ClearParams { helix: false, ..p.clone() };
                let (before, _, _) = cleared(region, already, &plain, raster);
                let (_, plunged) = check_helices(&before, &allowed, p.ramp, false, &what);
                assert!(plunges <= plunged, "{what}: {plunges} plunges, {plunged} without the helix");
                assert!(feeds(&moves).iter().any(|q| (q[2] + p.depth).abs() < 1e-9), "{what}");
            }
        }
        // Side to side in a plain rectangle: each pass begins in a corner.
        let (moves, allowed, helices) = cleared(&Region::new(rect(0.0, 0.0, 40.0, 30.0)), &[], &p, true);
        assert_eq!(helices, crate::toolpath::Helices { fitted: 3, ..Default::default() });
        check_helices(&moves, &allowed, p.ramp, true, "side to side");
    }

    #[test]
    fn without_the_helix_nothing_is_counted() {
        let hole = Region::new(circle(20.0, 20.0, 4.0, 360));
        for raster in [false, true] {
            let p = ClearParams { helix: false, ..helix_params() };
            let (_, _, helices) = cleared(&hole, &[], &p, raster);
            assert_eq!(helices, crate::toolpath::Helices::default());
        }
    }

    /// However far down a helix goes, the file has it as arcs at the ramp's
    /// slope, but for one or two pieces at its foot where the longest arcs
    /// leave as few: those go down at the same slope.
    #[test]
    fn a_helix_is_written_as_arcs_however_far_down_it_goes() {
        let allowed = vec![Region::new(rect(0.0, 0.0, 30.0, 20.0))];
        for (k, ramp) in [(0, 0.0875), (1, 0.05), (2, 0.3)] {
            for i in 1..60 {
                let drop = i as f64 * 0.047;
                let p = ClearParams { ramp, ..helix_params() };
                let mut path = PathBuilder::new(5.0);
                path.start_tool(1, 12000);
                go_down(&mut path, &allowed, &[[20.0, 10.0], [10.0, 10.0]], -1.0, -1.0 - drop, &p);
                assert_eq!(path.helices().fitted, 1);
                let moves = path.finish();
                let fitted = crate::toolpath::fit_arcs(&moves, crate::toolpath::ARC_FIT_TOLERANCE);
                let mut at: Option<[f64; 3]> = None;
                let mut straight = 0;
                for m in &fitted {
                    if let (Some(a), Move::Feed { to, .. }) = (at, m) {
                        let across = distance([a[0], a[1]], [to[0], to[1]]);
                        if a[2] - to[2] > 1e-9 && across > 1e-9 {
                            straight += 1;
                            assert!(
                                (a[2] - to[2]) / across <= ramp * 1.001,
                                "slope {k}, {drop} mm down: steeper to {to:?}"
                            );
                        }
                    }
                    if let Move::Feed { to, .. } | Move::Rapid { to } | Move::Arc { to, .. } = m {
                        at = Some(*to);
                    }
                }
                assert!(straight <= 2, "slope {k}, {drop} mm down: {straight} straight cuts");
                let arcs = helical_arcs(&moves);
                assert!(!arcs.is_empty(), "slope {k}, {drop} mm down");
                let dropped: f64 = arcs.iter().map(|a| a.0).sum();
                // All but those pieces, under 0.2 mm long round a circle 1.8 mm round.
                assert!(dropped > drop - 2.0 * 0.2 * ramp, "slope {k}, {drop} mm down: {arcs:?}");
                for (down, length, _) in &arcs {
                    assert!((down / length - ramp).abs() < 1e-6 * ramp.max(1.0), "slope {k}: {}", down / length);
                }
            }
        }
    }

    /// A press-fit hole a little wider than the tool: the helix never takes
    /// the tool's centre past where it may go, so the hole is not cut
    /// oversize; where only a circle that would is left, it falls back.
    #[test]
    fn a_helix_never_takes_the_tools_centre_past_its_area() {
        let p = ClearParams {
            tool_diameter: 3.175,
            depth: 2.5,
            stepover: 1.27,
            ramp: 5.0_f64.to_radians().tan(),
            ..helix_params()
        };
        for wide in [4.76, 5.0, 6.35, 8.0] {
            let hole = Region::new(circle(20.0, 20.0, wide / 2.0, 720));
            for raster in [false, true] {
                let (moves, allowed, helices) = cleared(&hole, &[], &p, raster);
                let mut most: f64 = 0.0;
                for q in feeds(&moves) {
                    let xy = [q[0], q[1]];
                    if !allowed.iter().any(|r| r.contains(xy)) {
                        let out = allowed.iter().map(|r| r.distance_to_boundary(xy)).fold(f64::INFINITY, f64::min);
                        most = most.max(out);
                    }
                }
                assert!(most <= 1e-6, "{wide} mm, raster {raster}: {most} mm past, {helices:?}");
                assert!(helices.places() >= 3, "{wide} mm, raster {raster}");
            }
        }
        // 4.76 mm leaves the centre 0.7925 mm of room: under the narrowest
        // circle, 0.794 mm round. As without the helix.
        let hole = Region::new(circle(20.0, 20.0, 2.38, 720));
        let (with, _, helices) = cleared(&hole, &[], &p, false);
        let (without, _, _) = cleared(&hole, &[], &ClearParams { helix: false, ..p.clone() }, false);
        assert_eq!(with, without);
        assert_eq!(helices.fitted, 0);
        // 8 mm has room for a helix.
        let (_, _, helices) = cleared(&Region::new(circle(20.0, 20.0, 4.0, 720)), &[], &p, false);
        assert!(helices.fitted > 0, "{helices:?}");
    }

    /// At a ramp angle a hair over 0 a helix would take thousands of turns:
    /// past the most it takes, the tool goes down as without it, counted as
    /// a place it did not fit.
    #[test]
    fn a_helix_takes_no_more_than_its_most_turns() {
        let allowed = vec![Region::new(rect(0.0, 0.0, 30.0, 20.0))];
        let run = [[20.0, 10.0], [10.0, 10.0]];
        // 1 mm down round the widest circle, 1.8 mm round.
        let slope_for = |turns: f64| 1.0 / (1.8 * turns * 2.0 * PI);
        let down = |slope: f64, helix: bool| {
            let mut path = PathBuilder::new(5.0);
            path.start_tool(1, 12000);
            go_down(&mut path, &allowed, &run, 0.0, -1.0, &ClearParams { ramp: slope, helix, ..helix_params() });
            let helices = path.helices();
            (path.finish(), helices)
        };
        let (moves, helices) = down(slope_for(HELIX_MOST_TURNS - 1.0), true);
        assert_eq!(helices.fitted, 1);
        assert!(moves.len() < 20_000, "{} moves", moves.len());
        // The shallowest slope here is a thousandth of a degree. Without the helix the tool then ramps back and
        // forth along its way in, a leg for every 0.17 micron of depth: at a slope of 1e-9 that was a hundred
        // million legs, held twice over to be compared, and 12 GB of memory.
        for slope in [slope_for(HELIX_MOST_TURNS + 1.0), 0.01_f64.to_radians().tan(), 0.001_f64.to_radians().tan()] {
            let (moves, helices) = down(slope, true);
            assert_eq!(helices, crate::toolpath::Helices { ramped: 1, ..Default::default() }, "{slope}");
            assert_eq!(moves, down(slope, false).0, "{slope}");
        }
    }

    /// Where the helix ends back along a way in of several pieces, the tool
    /// goes on along each of them at depth to its end.
    #[test]
    fn a_helix_ends_back_along_a_way_in_of_several_pieces() {
        let allowed = vec![Region::new(rect(0.0, 0.0, 30.0, 20.0))];
        let p = helix_params();
        // Down the line x = 0.5, then in to the corner.
        let run = [[0.5, 8.0], [0.5, 0.5], [0.0, 0.0]];
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        go_down(&mut path, &allowed, &run, 0.0, -1.0, &p);
        assert_eq!(path.helices().fitted, 1);
        assert_eq!(path.position(), Some([0.0, 0.0, -1.0]));
        let moves = path.finish();
        let cuts = feeds(&moves);
        let foot = cuts.iter().position(|q| (q[2] + 1.0).abs() < 1e-9).unwrap();
        // No circle 1.8 mm round passes through the corner or the short
        // diagonal: it ends up the line, and the tool comes down it and in.
        let at = cuts[foot];
        assert!((at[0] - 0.5).abs() < 1e-9 && at[1] > 0.5 && at[1] < 8.0, "{at:?}");
        assert_eq!(&cuts[foot + 1..], &[[0.5, 0.5, -1.0], [0.0, 0.0, -1.0]]);
        check_helices(&moves, &allowed, p.ramp, true, "several pieces");
    }

    #[test]
    fn the_last_stretch_of_a_way_in_is_taken_from_its_end() {
        let run = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]];
        assert_eq!(run_tail(&run, 0.0), vec![[4.0, 3.0]]);
        assert_eq!(run_tail(&run, 1.0), vec![[4.0, 2.0], [4.0, 3.0]]);
        assert_eq!(run_tail(&run, 5.0), vec![[2.0, 0.0], [4.0, 0.0], [4.0, 3.0]]);
        assert_eq!(run_tail(&run, 9.0), run.to_vec());
    }
}
