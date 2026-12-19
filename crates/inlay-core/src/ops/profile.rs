//! Cutting parts out of a board: the tool runs around each part with its
//! edge on the part's outline, going deeper each time round until it is
//! through.
//!
//! A part's holes are cut first, while the part is still held by the board.
//! With tabs, short stretches of the last passes are left uncut so the part
//! stays attached until it is broken or sawn free.

use crate::geom::boolean::difference;
use crate::geom::offset::{offset, stroke};
use crate::geom::{distance, point_segment_distance, Point, Region, Ring};
use crate::ops::clear::{nearest_vertex, ramp_in, ramp_start, ring_run};
use crate::ops::pass_count;
use crate::toolpath::PathBuilder;

mod given;
pub use given::LaidRing;

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileParams {
    pub tool_diameter: f64,
    /// How deep to cut below Z0: the board's thickness plus a little. Positive.
    pub depth: f64,
    /// How deep the cut starts: the material above it, where the tool runs, is
    /// gone already. 0 to start at the surface.
    pub start: f64,
    /// Largest depth per pass, mm.
    pub stepdown: f64,
    pub feed: f64,
    pub plunge: f64,
    pub tabs: Option<Tabs>,
    /// Depth gained per mm of travel when the tool goes down into material along
    /// its path. 0 to plunge straight down.
    pub ramp: f64,
    /// Material left on the parts' edges while cutting down, and taken off in one
    /// pass at the end. 0 to cut on the outline from the start.
    pub finish: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tabs {
    /// How far above the cut's full depth the top of a tab is, mm.
    pub height: f64,
    /// Width of material left in each tab, mm.
    pub width: f64,
    /// Roughly how far apart tabs are along the outline, mm.
    pub spacing: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProfileError {
    /// Two parts are closer together than the tool is wide, so the tool
    /// cannot pass between them.
    PartsTooClose,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProfileReport {
    /// Where the pass that takes what was left on the walls went down by the
    /// row's stepdown, as what it takes off them is more than a light cut
    /// ([`crate::ops::LIGHT_FINISH`]), in more than the one pass it took
    /// before: the step it went down by.
    pub held: Option<f64>,
    /// Tabs left on each part, in the order the parts were given: on the
    /// outline rings of its tracks, which hold it. Not those on its holes.
    pub tabs: Vec<usize>,
    /// Tabs left on the holes of the tracks, put there by hand: they hold
    /// what is in a hole, not the part.
    pub hole_tabs: usize,
    /// The material of each tab: points along its track, from one end of what
    /// is left standing to the other, half a millimetre apart at most.
    pub tabs_at: Vec<Vec<Point>>,
    /// Of each tab, in the order of `tabs_at`: whether it stands where one
    /// was put by hand.
    pub tabs_placed: Vec<bool>,
    /// Of each tab, in the order of `tabs_at`: the tool's centre line over
    /// the whole stretch where it is lifted, from one end to the other.
    pub tabs_lifted: Vec<Vec<Point>>,
    /// Tabs put by hand that stand on no outline of the cut: further from
    /// all of them than the tool's diameter and a millimetre.
    pub placed_lost: usize,
    /// Stretches kept free of tabs that lie along no outline of the cut.
    pub free_lost: usize,
    /// Tabs put by hand, and stretches kept free, on a hole that is not cut,
    /// as where another of the shapes covers it (`Placed::cut_by`).
    pub uncut_at: usize,
    pub uncut_free: usize,
    /// Outlines left without tabs: what was left between those put by hand
    /// and those worked out was nowhere as wide as the tool.
    pub crowded: usize,
    /// Outlines left without tabs as stretches kept free took all those
    /// worked out.
    pub kept_free: usize,
    /// Outlines left without tabs as they are put by hand, and none was put
    /// on them.
    pub unplaced: usize,
    /// Of each part: it has no tabs, and only as its outlines are too short
    /// for them.
    pub short: Vec<bool>,
    /// Of each tab, in the order of `tabs_at`: its true shape seen from
    /// above, a closed ring: the strip the tool cuts over the stretch where
    /// it is lifted, less all it cuts at full depth beside it.
    pub tabs_outline: Vec<Vec<Point>>,
    /// Tabs of which less than half is left by what is cut beside them,
    /// those of which nothing is left among them.
    pub cut_into: usize,
    /// Tabs of which nothing is left by what is cut beside them: not among
    /// the tabs.
    pub gone: usize,
    /// Every way the tool's centre was taken, in the order it was.
    pub laps: Vec<Laps>,
    /// Of each outline ring that tabs are asked for, and not put by hand, in
    /// the order they were cut: the tabs worked out on it, to be given to
    /// the same ring elsewhere ([`Placed::given`]), and which of the rings
    /// given it was laid from, if any.
    pub laid: Vec<LaidRing>,
}

/// One way the tool's centre goes round a ring, or along a line, again and
/// again, deeper each time by as much: what the moves are, for whoever asks
/// what stands beside the tool on them.
#[derive(Debug, Clone, PartialEq)]
pub struct Laps {
    /// The way, as open lines: of a ring, all round it and back to where it
    /// was entered. Without the stretches over tabs.
    pub along: Vec<Vec<Point>>,
    /// The stretches over tabs, where the tool goes no deeper than `tab_top`.
    pub over: Vec<Vec<Point>>,
    /// How deep the tops of those tabs lie, mm.
    pub tab_top: f64,
    /// How deep the way is cut already as the first lap begins, and how deep
    /// the last one goes, mm.
    pub from: f64,
    pub to: f64,
    /// How many laps there are.
    pub laps: usize,
}

/// Tabs put where they are wanted, or stretches of the outlines kept free
/// of those worked out, in the coordinates of the tracks: see
/// [`follow_with`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Placed {
    /// The tabs are put by hand: those of `at` are the only ones, and `free`
    /// is not used. Else they are worked out, kept off `free`, and `at` is
    /// not used.
    pub by_hand: bool,
    /// Points on the parts' outlines where a tab is to stand.
    pub at: Vec<Point>,
    /// Runs of points along the parts' outlines, each from one end of a
    /// stretch kept free to the other, no more than half a millimetre apart.
    pub free: Vec<Vec<Point>>,
    /// As `at`, on the outlines of the parts' holes: each goes to the ring
    /// of the tracks nearest it, a hole's before an outline's as near.
    pub hole_at: Vec<Point>,
    /// As `free`, on the outlines of the parts' holes. A hole has no tabs
    /// worked out: one that lies along a hole's ring keeps nothing free.
    pub hole_free: Vec<Vec<Point>>,
    /// Of `hole_at` and `hole_free`, how many were on a hole that is not
    /// cut (`cut_by`), as the report says.
    pub uncut_at: usize,
    pub uncut_free: usize,
    /// Tabs worked out elsewhere, ring by ring, in the coordinates of the
    /// tracks: each outline ring that one of them lies along has those tabs,
    /// where they stand, as worked out and not put by hand, and is left
    /// without for the reason it was there. `free` is then only counted, as
    /// it was where they were worked out. Not with `by_hand`.
    pub given: Option<Vec<LaidRing>>,
}

/// How near an outline of what is cut a place on a hole is to lie for that
/// hole to be cut, mm.
const ON_CUT: f64 = 0.01;

impl Placed {
    /// Tabs put by hand where they are wanted.
    #[cfg(test)]
    pub fn by_hand(at: Vec<Point>) -> Placed {
        Placed::by_hand_at(at)
    }

    /// Tabs worked out, kept off these stretches.
    #[cfg(test)]
    pub fn kept_free(free: Vec<Vec<Point>>) -> Placed {
        Placed {
            by_hand: false,
            free,
            ..Placed::default()
        }
    }

    /// Nothing to change of the tabs worked out: not by hand, nothing kept
    /// free, and none given.
    pub fn is_empty(&self) -> bool {
        !self.by_hand && self.free.is_empty() && self.hole_free.is_empty() && self.given.is_none()
    }

    /// These places, with the tabs worked out elsewhere where there are
    /// any: see `given`. Tabs put by hand stay as they are.
    pub fn with_given(self, given: Option<Vec<LaidRing>>) -> Placed {
        Placed {
            given: given.filter(|_| !self.by_hand),
            ..self
        }
    }

    /// These places, but for those on a hole the parts cut do not have, as
    /// where another shape of the step fills it: no tab stands there, nor on
    /// the outline round it. They are counted, as the report says.
    pub fn cut_by(self, parts: &[Region]) -> Placed {
        let on = |q: &Point| {
            parts.iter().any(|r| {
                std::iter::once(&r.outer)
                    .chain(r.holes.iter())
                    .any(|ring| ring_distance(ring, *q) <= ON_CUT)
            })
        };
        let (hole_at, gone_at): (Vec<Point>, Vec<Point>) = self.hole_at.iter().partition(|q| on(q));
        let (hole_free, gone_free): (Vec<Vec<Point>>, Vec<Vec<Point>>) =
            self.hole_free.iter().cloned().partition(|run| run.iter().any(on));
        Placed {
            uncut_at: self.uncut_at + gone_at.len(),
            uncut_free: self.uncut_free + gone_free.len(),
            hole_at,
            hole_free,
            ..self
        }
    }

    /// Tabs put by hand at these points of one ring.
    fn by_hand_at(at: Vec<Point>) -> Placed {
        Placed {
            by_hand: true,
            at,
            ..Placed::default()
        }
    }
}

/// A ring of the tracks a place on a shape's hole goes to: a hole's, by
/// part, track and hole, or an outline's, by part and track.
enum AnyRing {
    Hole((usize, usize, usize)),
    Outline((usize, usize)),
}

/// How far from the tool's track a tab put by hand may be and still stand
/// on it, beyond the tool's diameter, mm.
const PLACED_REACH: f64 = 1.0;

/// How far the point where the tool comes in keeps from the end of a tab, mm.
const START_CLEAR: f64 = 1e-3;

/// Appends the moves that cut `parts` out. The tool must already be loaded
/// and spinning.
pub fn profile(
    path: &mut PathBuilder,
    parts: &[Region],
    p: &ProfileParams,
) -> Result<ProfileReport, ProfileError> {
    profile_with(path, parts, p, &Placed::default())
}

/// [`profile`], with tabs put where they are wanted and stretches kept free
/// of those worked out: see [`follow_with`].
pub fn profile_with(
    path: &mut PathBuilder,
    parts: &[Region],
    p: &ProfileParams,
    placed: &Placed,
) -> Result<ProfileReport, ProfileError> {
    let radius = p.tool_diameter / 2.0;
    // Grown together, parts closer than the tool's width merge.
    if offset(parts, radius).len() < parts.len() {
        return Err(ProfileError::PartsTooClose);
    }
    let tracks: Vec<Vec<Region>> = parts
        .iter()
        .map(|part| offset(std::slice::from_ref(part), radius))
        .collect();
    // Cutting down a little further out leaves the edge for one clean pass.
    // Not where that would close the way between two parts.
    let further = radius + p.finish;
    let rough: Option<Vec<Vec<Region>>> =
        (p.finish > 0.0 && offset(parts, further).len() >= parts.len()).then(|| {
            parts
                .iter()
                .map(|part| offset(std::slice::from_ref(part), further))
                .collect()
        });
    Ok(follow_with(path, &tracks, rough.as_deref(), p, placed))
}

/// A ring's holes first, then its outline: the waste in a hole is not what
/// holds a part. The flag says which is the outline.
fn rings_of(track: &Region) -> impl Iterator<Item = (&Ring, bool)> {
    track
        .holes
        .iter()
        .map(|ring| (ring, false))
        .chain(std::iter::once((&track.outer, true)))
}

/// Appends the moves that take the tool's centre along ready-made tracks,
/// one set of tracks per part, going deeper each time round. Tabs, when
/// asked for, are left on the outer ring of each track.
///
/// With `rough`, a second set of tracks per part that keep a little further
/// from the material that stays, those are cut first, down to where the tabs
/// start. The tracks proper then take what is left on the wall in one pass at
/// that depth, and cut the rest, with the tabs, alone.
pub fn follow(
    path: &mut PathBuilder,
    parts: &[Vec<Region>],
    rough: Option<&[Vec<Region>]>,
    p: &ProfileParams,
) -> ProfileReport {
    follow_with(path, parts, rough, p, &Placed::default())
}

/// [`follow`], with tabs put where they are wanted, or stretches kept free
/// of those worked out, when tabs are asked for.
///
/// By hand, each point of `placed.at` goes to the one outline ring of the
/// tracks nearest it, none further than the tool's diameter and a
/// millimetre, and those are the ring's only tabs: a ring with none put on
/// it has none, also where it is too short for worked-out ones. Two that
/// overlap are one. Worked out, each run of `placed.free` goes to the ring
/// it lies along; a ring with none is cut as by [`follow`]. Those put on a
/// shape's holes (`hole_at`, `hole_free`) go to the nearest ring of any
/// kind, a hole's first where they are as near, as where cutting inside
/// runs a hole and the outline into one track; one on a hole that is not
/// cut is taken out before (`Placed::cut_by`), and counted. A hole's ring has the tabs put on it by
/// hand, and none worked out, so that a stretch kept free along one keeps
/// nothing. On one with
/// any, a tab worked out as usual whose stretch touches a stretch kept free
/// moves to just outside its nearer end, or goes where it cannot stand
/// there. Either way, any two tabs with less than the tool's diameter
/// between them are one. Where that leaves the point the tool comes in at on
/// a tab, it comes in at the next point of the ring clear of them with room
/// for its ramp behind, or else in the middle of the widest gap; where
/// nothing between the tabs is as wide as the tool, the outline has none.
/// Given tabs worked out elsewhere (`placed.given`), each outline ring one
/// of them lies along has those where they stand, as they were, and is
/// entered off them in the same way: one ring given to one outline ring at
/// most, the nearest pairs first. An outline ring none lies along has its
/// tabs worked out here as any other, from where it is entered, kept off
/// `placed.free`: at other places than where they were worked out. Its ring
/// in `laid` says it was laid from none of those given, as a ring given
/// that went to no outline ring is laid from by none, for the step to say
/// so ([`LaidRing::spaced_anew`]).
pub fn follow_with(
    path: &mut PathBuilder,
    parts: &[Vec<Region>],
    rough: Option<&[Vec<Region>]>,
    p: &ProfileParams,
    placed: &Placed,
) -> ProfileReport {
    let mut report = ProfileReport::default();
    // What each outline ring takes of what was placed, by part and track.
    let mut mine: Vec<Vec<Placed>> = parts
        .iter()
        .map(|part| {
            let each = Placed {
                by_hand: placed.by_hand,
                ..Placed::default()
            };
            vec![each; part.len()]
        })
        .collect();
    // The tabs put by hand on each hole ring, by part, track and hole.
    let mut holes_mine: Vec<Vec<Vec<Vec<Point>>>> = parts
        .iter()
        .map(|part| part.iter().map(|t| vec![Vec::new(); t.holes.len()]).collect())
        .collect();
    if p.tabs.is_some() && (!placed.is_empty() || !placed.hole_at.is_empty() || placed.uncut_at > 0) {
        let reach = p.tool_diameter + PLACED_REACH;
        let outlines: Vec<((usize, usize), &Ring)> = parts
            .iter()
            .enumerate()
            .flat_map(|(i, part)| part.iter().enumerate().map(move |(j, t)| ((i, j), &t.outer)))
            .collect();
        // The hole rings, each with its part, track and hole.
        let holes: Vec<((usize, usize, usize), &Ring)> = parts
            .iter()
            .enumerate()
            .flat_map(|(i, part)| {
                part.iter()
                    .enumerate()
                    .flat_map(move |(j, t)| t.holes.iter().enumerate().map(move |(h, r)| ((i, j, h), r)))
            })
            .collect();
        let nearest = |q: Point| -> Option<((usize, usize), f64)> {
            outlines
                .iter()
                .map(|(at, ring)| (*at, ring_distance(ring, q)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        // Of a place on a shape's hole: the hole ring nearest it by `d`, or
        // the outline ring where one is nearer, as where the tool's track
        // runs the hole and the outline into one.
        let nearest_any = |d: &dyn Fn(&Ring) -> f64| -> Option<(AnyRing, f64)> {
            let hole = holes
                .iter()
                .map(|(at, ring)| (*at, d(ring)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let outline = outlines
                .iter()
                .map(|(at, ring)| (*at, d(ring)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match (hole, outline) {
                (Some((h, dh)), Some((_, dl))) if dh <= dl + 1e-9 => Some((AnyRing::Hole(h), dh)),
                (_, Some((l, dl))) => Some((AnyRing::Outline(l), dl)),
                (Some((h, dh)), None) => Some((AnyRing::Hole(h), dh)),
                (None, None) => None,
            }
        };
        // By hand the tabs placed, else the stretches kept free.
        let (at, free, hole_at, hole_free): (&[Point], &[Vec<Point>], &[Point], &[Vec<Point>]) = if placed.by_hand {
            report.uncut_at += placed.uncut_at;
            (&placed.at, &[], &placed.hole_at, &[])
        } else {
            report.uncut_free += placed.uncut_free;
            (&[], &placed.free, &[], &placed.hole_free)
        };
        for &q in at {
            match nearest(q) {
                Some(((i, j), d)) if d <= reach => mine[i][j].at.push(q),
                _ => report.placed_lost += 1,
            }
        }
        for &q in hole_at {
            match nearest_any(&|ring: &Ring| ring_distance(ring, q)) {
                Some((AnyRing::Hole((i, j, h)), d)) if d <= reach => holes_mine[i][j][h].push(q),
                Some((AnyRing::Outline((i, j)), d)) if d <= reach => mine[i][j].at.push(q),
                _ => report.placed_lost += 1,
            }
        }
        for run in free {
            // The ring the run lies along on the whole; none if no point of
            // it comes within reach of it.
            let best = outlines
                .iter()
                .map(|(at, ring)| {
                    let d: Vec<f64> = run.iter().map(|q| ring_distance(ring, *q)).collect();
                    let mean = d.iter().sum::<f64>() / d.len().max(1) as f64;
                    let least = d.iter().copied().fold(f64::INFINITY, f64::min);
                    (*at, mean, least)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match best {
                Some(((i, j), _, least)) if least <= reach && !run.is_empty() => {
                    mine[i][j].free.push(run.clone())
                }
                _ => report.free_lost += 1,
            }
        }
        for run in hole_free {
            let mean = |ring: &Ring| run.iter().map(|q| ring_distance(ring, *q)).sum::<f64>() / run.len().max(1) as f64;
            let least = |ring: &Ring| run.iter().map(|q| ring_distance(ring, *q)).fold(f64::INFINITY, f64::min);
            let ring_of = |r: &AnyRing| -> &Ring {
                match *r {
                    AnyRing::Hole((i, j, h)) => &parts[i][j].holes[h],
                    AnyRing::Outline((i, j)) => &parts[i][j].outer,
                }
            };
            match nearest_any(&mean) {
                Some((r, _)) if !run.is_empty() && least(ring_of(&r)) <= reach => {
                    // Along a hole's ring nothing is worked out to keep off.
                    if let AnyRing::Outline((i, j)) = r {
                        mine[i][j].free.push(run.clone());
                    }
                }
                _ => report.free_lost += 1,
            }
        }
        if let Some(given) = placed.given.as_deref().filter(|_| !placed.by_hand) {
            given::assign(given, &outlines, &mut mine);
        }
    }
    let tab_top = p.tabs.map_or(p.depth, |t| p.depth - t.height);
    // How long a ramp a pass from `from` down to `to` takes: each ring is
    // entered where that much of it runs straight, if it has such a place.
    let ramp_of = |from: f64, to: f64| -> f64 {
        if p.ramp > 0.0 && to - from > 1e-9 {
            (to - from) / pass_count(to - from, p.stepdown) as f64 / p.ramp
        } else {
            0.0
        }
    };

    // The pass that takes what was left on the walls goes down their whole
    // height at once while that is light; else by the row's stepdown, never
    // deeper than the tool is wide.
    let held = (p.finish > 0.0 && !crate::ops::light_finish(p.finish, p.tool_diameter))
        .then(|| p.stepdown.min(p.tool_diameter));
    // Round a ring from depth `from` to depth `to`, `step` at a time.
    let descend = |path: &mut PathBuilder,
                   laps: &mut Vec<Laps>,
                   ring: &Ring,
                   stations: &[(Point, f64)],
                   start: usize,
                   tabs: &[(f64, f64)],
                   from: f64,
                   to: f64,
                   step: f64| {
        if to - from < 1e-9 {
            return;
        }
        let length = stations.last().map_or(0.0, |s| s.1);
        let passes = pass_count(to - from, step);
        laps.push(Laps {
            along: full_depth_runs(stations, tabs),
            over: tabs.iter().map(|&(a, b)| run_between(stations, a, b)).collect(),
            tab_top,
            from,
            to,
            laps: passes,
        });
        for pass in 1..=passes {
            let z = from + (to - from) * pass as f64 / passes as f64;
            let above = from + (to - from) * (pass - 1) as f64 / passes as f64;
            // Below the top of the tabs the way down must keep off them: it
            // has only the stretch between the last tab and the start.
            let limit = match tabs.last() {
                Some(last) if z > tab_top + 1e-9 => (length - last.1).max(0.0),
                _ => f64::INFINITY,
            };
            let needed = if p.ramp > 0.0 {
                (z - above) / p.ramp
            } else {
                0.0
            };
            let run = ring_run(ring, start, needed.min(limit));
            ramp_in(path, &run, -above, -z, p.ramp, limit, p.feed, p.plunge);
            cut_round(path, stations, z, tab_top, tabs, p);
        }
    };

    // What the tool cuts at full depth, and the part of each tab.
    let mut full: Vec<Vec<Point>> = Vec::new();
    let mut tab_part: Vec<(usize, bool)> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let mut tabs_left = 0;
        // Its outlines have no tabs only for being too short, if none.
        let mut short = true;
        let roughed = match rough.and_then(|r| r.get(i)) {
            Some(further) if tab_top > p.start + 1e-9 => {
                for track in further {
                    for (ring, _) in rings_of(track) {
                        let start = ramp_start(
                            ring,
                            path.position().map(|q| [q[0], q[1]]),
                            ramp_of(p.start, tab_top),
                        );
                        descend(
                            path,
                            &mut report.laps,
                            ring,
                            &stations(ring, start),
                            start,
                            &[],
                            p.start,
                            tab_top,
                            p.stepdown,
                        );
                    }
                }
                tab_top
            }
            _ => p.start,
        };
        for (j, track) in part.iter().enumerate() {
            // rings_of gives the holes first, in order: k is a hole's index.
            for (k, (ring, outline)) in rings_of(track).enumerate() {
                // The pass that takes the wall goes down its whole height
                // at once: the longest way down of all.
                let longest = match held {
                    _ if roughed <= p.start + 1e-9 || p.ramp <= 0.0 => ramp_of(roughed, p.depth),
                    None => ((roughed - p.start) / p.ramp).max(ramp_of(roughed, p.depth)),
                    Some(step) => {
                        let span = roughed - p.start;
                        (span / pass_count(span, step) as f64 / p.ramp).max(ramp_of(roughed, p.depth))
                    }
                };
                let start = ramp_start(ring, path.position().map(|q| [q[0], q[1]]), longest);
                // With tabs put by hand or stretches kept free, planned
                // otherwise, and perhaps entered elsewhere.
                let here = &mine[i][j];
                // A hole ring with tabs put on it by hand.
                let on_hole = match holes_mine[i][j].get(k) {
                    Some(at) if !outline && !at.is_empty() => Some(Placed::by_hand_at(at.clone())),
                    _ => None,
                };
                // Why an outline ring planned with what was put on it is
                // left without tabs, if it is.
                let mut planned_bare: Option<Option<Bare>> = None;
                let (owned, start, planned) = match (p.tabs, &on_hole) {
                    (Some(tabs), Some(on_hole)) => {
                        let plan = plan_ring(ring, start, p.tool_diameter, tabs, on_hole, longest);
                        if plan.bare == Some(Bare::Crowded) {
                            report.crowded += 1;
                        }
                        (plan.ring, plan.start, Some(plan.tabs))
                    }
                    (Some(tabs), None) if outline && !here.is_empty() => {
                        let plan = plan_ring(ring, start, p.tool_diameter, tabs, here, longest);
                        match plan.bare {
                            Some(Bare::Crowded) => report.crowded += 1,
                            Some(Bare::Free) => report.kept_free += 1,
                            Some(Bare::Unplaced) => report.unplaced += 1,
                            _ => {}
                        }
                        if plan.bare != Some(Bare::Short) {
                            short = false;
                        }
                        planned_bare = Some(plan.bare);
                        (plan.ring, plan.start, Some(plan.tabs))
                    }
                    (_, _) => (None, start, None),
                };
                let ring: &Ring = owned.as_ref().unwrap_or(ring);
                let stations = stations(ring, start);
                let length = stations.last().map_or(0.0, |s| s.1);
                let (tabs, placed_here): (Vec<(f64, f64)>, Vec<bool>) = match (planned, p.tabs) {
                    (Some(planned), _) => planned.iter().map(|&(a, b, by)| ((a, b), by)).unzip(),
                    (None, Some(tabs)) if outline => {
                        let tabs = tab_stretches(length, p.tool_diameter, tabs);
                        let none = vec![false; tabs.len()];
                        (tabs, none)
                    }
                    _ => (Vec::new(), Vec::new()),
                };
                if outline && p.tabs.is_some() && !placed.by_hand {
                    // Worked out as usual, it has none only for being short.
                    let bare = planned_bare.unwrap_or_else(|| tabs.is_empty().then_some(Bare::Short));
                    let from = here.given.as_ref().and_then(|given| given.first()).and_then(LaidRing::laid_from);
                    report.laid.push(LaidRing::of(&stations, &tabs, bare, from));
                }
                if outline {
                    tabs_left += tabs.len();
                } else {
                    report.hole_tabs += tabs.len();
                }
                if p.tabs.is_some() {
                    tab_part.extend(std::iter::repeat_n((i, outline), tabs.len()));
                    full.extend(full_depth_runs(&stations, &tabs));
                }
                report.tabs_placed.extend(placed_here);
                report
                    .tabs_lifted
                    .extend(tabs.iter().map(|&(from, to)| run_between(&stations, from, to)));
                report.tabs_at.extend(tabs.iter().map(|&(from, to)| {
                    // The stretch less the half of the tool that cuts into
                    // each end.
                    let (a, b) = (from + p.tool_diameter / 2.0, to - p.tool_diameter / 2.0);
                    let n = ((b - a) / 0.5).ceil().max(1.0) as usize;
                    (0..=n)
                        .map(|k| point_at(&stations, a + (b - a) * k as f64 / n as f64))
                        .collect()
                }));
                if let (true, Some(step)) = (roughed > p.start + 1e-9, held) {
                    // What was left on the wall, too much for one pass down
                    // its whole height: by the step.
                    descend(path, &mut report.laps, ring, &stations, start, &[], p.start, roughed, step);
                    if pass_count(roughed - p.start, step) > 1 {
                        report.held = Some(step);
                    }
                } else if roughed > p.start + 1e-9 {
                    // What was left on the wall, in one pass down its whole height.
                    let needed = if p.ramp > 0.0 {
                        (roughed - p.start) / p.ramp
                    } else {
                        0.0
                    };
                    let run = ring_run(ring, start, needed);
                    ramp_in(
                        path,
                        &run,
                        -p.start,
                        -roughed,
                        p.ramp,
                        f64::INFINITY,
                        p.feed,
                        p.plunge,
                    );
                    cut_round(path, &stations, roughed, tab_top, &[], p);
                    report.laps.push(Laps {
                        along: full_depth_runs(&stations, &[]),
                        over: Vec::new(),
                        tab_top,
                        from: p.start,
                        to: roughed,
                        laps: 1,
                    });
                }
                descend(path, &mut report.laps, ring, &stations, start, &tabs, roughed, p.depth, p.stepdown);
            }
        }
        report.tabs.push(tabs_left);
        report.short.push(tabs_left == 0 && short);
        path.retract();
    }
    if !tab_part.is_empty() {
        true_shapes(&mut report, &tab_part, &full, p.tool_diameter / 2.0);
    }
    report
}

/// The stretches of a ring the tool goes round at full depth, from its
/// first station, with tabs `tabs` on it: all of it without, as a closed
/// line.
fn full_depth_runs(stations: &[(Point, f64)], tabs: &[(f64, f64)]) -> Vec<Vec<Point>> {
    let length = stations.last().map_or(0.0, |s| s.1);
    if tabs.is_empty() {
        return vec![stations.iter().map(|s| s.0).collect()];
    }
    let mut runs: Vec<Vec<Point>> = tabs
        .windows(2)
        .map(|w| run_between(stations, w[0].1, w[1].0))
        .collect();
    // From the last tab round past the first station to the first.
    let mut round = run_between(stations, tabs[tabs.len() - 1].1, length);
    round.extend(run_between(stations, 0.0, tabs[0].0).into_iter().skip(1));
    runs.push(round);
    runs
}

/// A tab of which less than this much area is left is none, mm².
const NO_TAB: f64 = 1e-3;

/// Gives each tab of the report its true shape seen from above: the strip
/// a tool of `radius` cuts over the stretch where it is lifted, less its
/// round at both ends and less all it sweeps at full depth along `full`,
/// the rest of the call's tracks. A tab of which less than half is left
/// that way is counted as cut into; one of which nothing is left goes from
/// the report, and from its part's count. `tab_part` is the part of each,
/// and whether it is on an outline ring (else on a hole's).
fn true_shapes(report: &mut ProfileReport, tab_part: &[(usize, bool)], full: &[Vec<Point>], radius: f64) {
    let swept: Vec<Region> = stroke(full, false, radius);
    let bounds = |points: &mut dyn Iterator<Item = Point>| {
        points.fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| {
            [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
        })
    };
    let swept_bounds: Vec<[f64; 4]> = swept.iter().map(|r| bounds(&mut r.outer.iter().copied())).collect();
    let mut keep = vec![true; report.tabs_lifted.len()];
    let mut outlines = Vec::with_capacity(keep.len());
    for (k, lifted) in report.tabs_lifted.iter().enumerate() {
        let (Some(&first), Some(&last)) = (lifted.first(), lifted.last()) else {
            outlines.push(Vec::new());
            continue;
        };
        let ends = [disc(first, radius), disc(last, radius)];
        let nominal: Vec<Region> = stroke(&[lifted.clone()], false, radius)
            .iter()
            .flat_map(|strip| difference(strip, &ends))
            .collect();
        let whole: f64 = nominal.iter().map(Region::area).sum();
        let b = bounds(&mut nominal.iter().flat_map(|r| r.outer.iter().copied()));
        let near: Vec<Region> = swept
            .iter()
            .zip(&swept_bounds)
            .filter(|(_, s)| s[0] <= b[2] && s[2] >= b[0] && s[1] <= b[3] && s[3] >= b[1])
            .map(|(r, _)| r.clone())
            .collect();
        let left: Vec<Region> = nominal.iter().flat_map(|r| difference(r, &near)).collect();
        let area: f64 = left.iter().map(Region::area).sum();
        if area < NO_TAB {
            keep[k] = false;
            report.cut_into += 1;
            outlines.push(Vec::new());
            continue;
        }
        if area < whole / 2.0 {
            report.cut_into += 1;
        }
        outlines.push(
            left.into_iter()
                .max_by(|a, c| a.area().total_cmp(&c.area()))
                .map(|r| r.outer)
                .unwrap_or_default(),
        );
    }
    report.tabs_outline = outlines;
    if keep.iter().all(|k| *k) {
        return;
    }
    let only = |v: &mut Vec<Vec<Point>>| {
        let mut it = keep.iter();
        v.retain(|_| *it.next().unwrap_or(&true));
    };
    only(&mut report.tabs_at);
    only(&mut report.tabs_lifted);
    only(&mut report.tabs_outline);
    let mut it = keep.iter();
    report.tabs_placed.retain(|_| *it.next().unwrap_or(&true));
    for (k, &(part, outline)) in tab_part.iter().enumerate() {
        if !keep[k] {
            if outline {
                report.tabs[part] -= 1;
            } else {
                report.hole_tabs -= 1;
            }
            report.gone += 1;
        }
    }
}

/// A circle of radius `r` round `centre`, as a region that holds all of it.
fn disc(centre: Point, r: f64) -> Region {
    const SIDES: usize = 48;
    let out = r / (std::f64::consts::PI / SIDES as f64).cos();
    Region::new(
        (0..SIDES)
            .map(|k| {
                let a = k as f64 / SIDES as f64 * std::f64::consts::TAU;
                [centre[0] + out * a.cos(), centre[1] + out * a.sin()]
            })
            .collect(),
    )
}

/// Takes the tool's centre round every ring of `tracks`, once at each of
/// `depths` in turn, going straight down at the start of each round. No tabs
/// and no finishing pass: for shaping an edge, whose depths are planned for
/// it (`ops::chamfer`). The depths are below `start`, where the edge lies:
/// the material above it is gone already.
pub fn follow_depths(
    path: &mut PathBuilder,
    tracks: &[Region],
    depths: &[f64],
    start: f64,
    feed: f64,
    plunge: f64,
) {
    let p = ProfileParams {
        tool_diameter: 0.0,
        depth: start + depths.iter().copied().fold(0.0, f64::max),
        start,
        stepdown: f64::INFINITY,
        feed,
        plunge,
        tabs: None,
        ramp: 0.0,
        finish: 0.0,
    };
    for track in tracks {
        for (ring, _) in rings_of(track) {
            let start = nearest_vertex(ring, path.position().map(|q| [q[0], q[1]]));
            let stations = stations(ring, start);
            let mut above = p.start;
            for &depth in depths {
                let z = p.start + depth;
                let run = ring_run(ring, start, 0.0);
                ramp_in(path, &run, -above, -z, 0.0, f64::INFINITY, feed, plunge);
                cut_round(path, &stations, z, z, &[], &p);
                above = z;
            }
        }
    }
    path.retract();
}

/// Takes the tool's centre along open `runs`, each from its first point to
/// its last, once at each of `depths` in turn: down to its first point,
/// along it, and up at its last, so that it always cuts the same way. It
/// comes down along the start of the run itself at `slope`, depth gained
/// per mm, back and forth where the run is short ([`ramp_in`]), so never
/// past its ends; with no slope, or along a run shorter than half a mm,
/// which is no room to ramp in anywhere in the app, straight down. For
/// shaping an edge along part of its rim, whose depths are planned for it (`ops::chamfer`). The
/// depths are below `start`, where the edge lies: the material above it is
/// gone already.
pub fn follow_runs(path: &mut PathBuilder, runs: &[Vec<Point>], depths: &[f64], start: f64, slope: f64, feed: f64, plunge: f64) {
    for run in runs.iter().filter(|r| r.len() >= 2) {
        let mut above = start;
        // Its start, from the far end of what the way down takes of it.
        let back: Vec<Point> = run.iter().rev().copied().collect();
        for &depth in depths {
            let z = start + depth;
            ramp_in(path, &back, -above, -z, slope, f64::INFINITY, feed, plunge);
            for p in &run[1..] {
                path.feed_to([p[0], p[1], -z], feed);
            }
            path.retract();
            above = z;
        }
    }
}

/// Takes the tool's centre along open `lines`, from one end of each to the
/// other and back, a pass deeper each way, down from `p.start` to `p.depth`.
/// The tool goes down along the stretch it is about to cut, at `p.ramp`, so
/// that the pass itself takes what the way down left; with no ramp it goes
/// straight down. No tabs and no finishing pass: a line has no part to hold
/// and no wall to keep.
///
/// The lines are taken nearest first, each from its nearer end. Returns the
/// way along each, in that order.
pub fn follow_line(path: &mut PathBuilder, lines: &[Vec<Point>], p: &ProfileParams) -> Vec<Laps> {
    let mut laps = Vec::new();
    let mut left: Vec<&Vec<Point>> = lines.iter().filter(|l| l.len() >= 2).collect();
    let span = p.depth - p.start;
    if span <= 0.0 {
        return laps;
    }
    let passes = pass_count(span, p.stepdown);
    while !left.is_empty() {
        let at = path.position().map(|q| [q[0], q[1]]);
        // How far the nearer end of a line is, and whether that is its last point.
        let end = |line: &Vec<Point>| {
            let (a, b) = (line[0], line[line.len() - 1]);
            at.map_or((0.0, false), |at| {
                let (da, db) = (distance(at, a), distance(at, b));
                (da.min(db), db < da)
            })
        };
        let next = (0..left.len())
            .min_by(|&i, &j| end(left[i]).0.total_cmp(&end(left[j]).0))
            .unwrap_or(0);
        let line = left.remove(next);
        let mut points = line.clone();
        if end(line).1 {
            points.reverse();
        }
        laps.push(Laps {
            along: vec![points.clone()],
            over: Vec::new(),
            tab_top: p.depth,
            from: p.start,
            to: p.depth,
            laps: passes,
        });
        let mut above = p.start;
        for k in 1..=passes {
            let z = p.start + span * k as f64 / passes as f64;
            // The way down ends where the pass begins, and comes along the
            // stretch the pass cuts first.
            let run: Vec<Point> = points.iter().rev().copied().collect();
            ramp_in(path, &run, -above, -z, p.ramp, f64::INFINITY, p.feed, p.plunge);
            for q in &points[1..] {
                path.feed_to([q[0], q[1], -z], p.feed);
            }
            points.reverse();
            above = z;
        }
        path.retract();
    }
    laps
}

/// The ring's points from `start` round to `start` again, each with its
/// distance along the ring.
fn stations(ring: &Ring, start: usize) -> Vec<(Point, f64)> {
    let mut out = Vec::with_capacity(ring.len() + 1);
    let mut along = 0.0;
    out.push((ring[start], 0.0));
    for i in 1..=ring.len() {
        let (a, b) = (
            ring[(start + i - 1) % ring.len()],
            ring[(start + i) % ring.len()],
        );
        along += distance(a, b);
        out.push((b, along));
    }
    out
}

/// The point `along` mm round the ring from its first station.
fn point_at(stations: &[(Point, f64)], along: f64) -> Point {
    for pair in stations.windows(2) {
        let ((a, s0), (b, s1)) = (pair[0], pair[1]);
        if along <= s1 {
            let t = if s1 > s0 {
                ((along - s0) / (s1 - s0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        }
    }
    stations.last().map_or([0.0, 0.0], |s| s.0)
}

/// Stretches of the outline, as distances along it, over which the tool
/// lifts to leave a tab. Each is the tab's width plus the tool's, since the
/// tool cuts half its width into both ends. None when the outline is too
/// short to hold two.
fn tab_stretches(length: f64, tool_diameter: f64, tabs: Tabs) -> Vec<(f64, f64)> {
    let stretch = tabs.width + tool_diameter;
    let wanted = (length / tabs.spacing).ceil().max(3.0) as usize;
    // Leave at least as much cut as tab, and keep clear of the start point.
    let count = wanted.min((length / (2.0 * stretch)).floor() as usize);
    if count < 2 {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let centre = (i as f64 + 0.5) * length / count as f64;
            (centre - stretch / 2.0, centre + stretch / 2.0)
        })
        .collect()
}

/// The nearest the ring's outline comes to `q`.
fn ring_distance(ring: &Ring, q: Point) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|k| point_segment_distance(q, ring[k], ring[(k + 1) % n]))
        .fold(f64::INFINITY, f64::min)
}

/// Where along the ring, from its first station, the point of it nearest
/// `q` is, and how far that is from `q`.
fn along_ring(stations: &[(Point, f64)], q: Point) -> (f64, f64) {
    let mut best = (0.0, f64::INFINITY);
    for pair in stations.windows(2) {
        let ((a, s0), (b, s1)) = (pair[0], pair[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = distance(q, [a[0] + dx * t, a[1] + dy * t]);
        if d < best.1 {
            best = (s0 + (s1 - s0) * t, d);
        }
    }
    best
}

/// How much nearer than the rest the nearest point of a ring may be to a
/// place and the rest still be as near: the most a polyline that stands in
/// for an arc comes inside it ([`crate::geom::offset::ARC_TOLERANCE`]), and
/// a thousandth. mm.
const EQUALLY_NEAR: f64 = crate::geom::offset::ARC_TOLERANCE + 0.001;

/// Where along the ring, from its first station, a tab put at `q` stands:
/// at the point of the ring nearest `q`, but where a stretch of the ring
/// is all as near, within [`EQUALLY_NEAR`], in the middle of it. That is
/// the arc a track goes round a corner of the outline with, `q` the corner,
/// which would otherwise put the tab at one end of the arc or the other, as
/// the polyline of the arc happens to fall. A place on a side is at the
/// middle of a stretch as long on both sides of the nearest point: there.
fn place_along(stations: &[(Point, f64)], q: Point) -> f64 {
    let length = stations.last().map_or(0.0, |s| s.1);
    let (best, d) = along_ring(stations, q);
    if length <= 0.0 || !d.is_finite() {
        return best;
    }
    let near = d + EQUALLY_NEAR;
    // Of each piece of the ring, the stretch within `near` of q, in order
    // along the ring, those that run on into one another joined.
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for pair in stations.windows(2) {
        let ((a, s0), (b, s1)) = (pair[0], pair[1]);
        let len = s1 - s0;
        if len <= 0.0 {
            continue;
        }
        let (ux, uy) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
        // How far along the piece the foot of q is, and how far off it q.
        let u = (q[0] - a[0]) * ux + (q[1] - a[1]) * uy;
        let off = (q[0] - a[0]) * uy - (q[1] - a[1]) * ux;
        let room = near * near - off * off;
        if room < 0.0 {
            continue;
        }
        let half = room.sqrt();
        let (lo, hi) = ((u - half).max(0.0), (u + half).min(len));
        if lo > hi {
            continue;
        }
        let (lo, hi) = (s0 + lo, s0 + hi);
        match runs.last_mut() {
            Some(last) if lo <= last.1 + 1e-9 => last.1 = last.1.max(hi),
            _ => runs.push((lo, hi)),
        }
    }
    // One that runs on past the first station is one with the first.
    if runs.len() > 1 && runs[0].0 <= 1e-9 && runs[runs.len() - 1].1 >= length - 1e-9 {
        let first = runs.remove(0);
        let last = runs.last_mut().expect("more than one");
        last.1 = first.1 + length;
    }
    let mine = runs.iter().find(|r| {
        (r.0 - 1e-9..=r.1 + 1e-9).contains(&best) || (r.0 - 1e-9..=r.1 + 1e-9).contains(&(best + length))
    });
    match mine {
        // All the ring as near: a circle round q. Its nearest point.
        Some(r) if r.1 - r.0 < length - 1e-6 => ((r.0 + r.1) / 2.0).rem_euclid(length),
        _ => best,
    }
}

/// The stretch of the ring a run of points lies along, as where it starts
/// from the ring's first station and where it ends, further on by at most
/// the ring's length: each point taken to the ring, and the short way round
/// from each to the next. The whole ring where the run goes all round it.
/// Whichever way the run goes round, and wherever it passes the first
/// station.
fn free_span(stations: &[(Point, f64)], run: &[Point]) -> Option<(f64, f64)> {
    let length = stations.last().map_or(0.0, |s| s.1);
    if run.is_empty() || length <= 0.0 {
        return None;
    }
    let along: Vec<f64> = run.iter().map(|q| along_ring(stations, *q).0).collect();
    let mut u = along[0];
    let (mut low, mut high) = (u, u);
    for w in along.windows(2) {
        let mut d = (w[1] - w[0]).rem_euclid(length);
        if d > length / 2.0 {
            d -= length;
        }
        u += d;
        low = low.min(u);
        high = high.max(u);
    }
    Some(if high - low >= length - 1e-6 {
        (0.0, length)
    } else {
        let from = low.rem_euclid(length);
        (from, from + high - low)
    })
}

/// Whether two stretches of a ring `length` long overlap, each given from
/// where it starts to where it ends, further on. Stretches that only touch
/// do not.
fn overlap(a: (f64, f64), b: (f64, f64), length: f64) -> bool {
    let (wa, wb) = (a.1 - a.0, b.1 - b.0);
    if wa >= length - 1e-9 || wb >= length - 1e-9 {
        return true;
    }
    let d = (b.0 - a.0).rem_euclid(length);
    d < wa - 1e-9 || d + wb > length + 1e-9
}

/// How far apart two places on a ring `length` long are, the short way round.
fn apart(a: f64, b: f64, length: f64) -> f64 {
    let d = (a - b).rem_euclid(length);
    d.min(length - d)
}

/// What the tabs of an outline ring are planned from: see [`plan_tabs`].
#[derive(Debug, Clone, Copy)]
enum Ask<'a> {
    /// Put by hand at these places along the ring: the only tabs.
    Hand(&'a [f64]),
    /// Worked out, kept off these stretches.
    Even(&'a [(f64, f64)]),
}

/// The tabs of an outline ring `length` long, all along the ring from its
/// first station: put by hand at places, or worked out and kept off
/// stretches kept free ([`Ask`]). Each tab from where it starts to where it
/// ends, further on, the first in `0..length`, and whether it was put by
/// hand. In order. True as well where the outline is left without tabs, as
/// nothing between them was as wide as the tool.
fn plan_tabs(length: f64, tool_diameter: f64, tabs: Tabs, ask: Ask) -> (Vec<(f64, f64, bool)>, bool) {
    if length <= 0.0 {
        return (Vec::new(), false);
    }
    let stretch = tabs.width + tool_diameter;
    let from = |centre: f64| {
        let a = (centre - stretch / 2.0).rem_euclid(length);
        (a, a + stretch)
    };
    let mut all: Vec<(f64, f64, bool)> = match ask {
        Ask::Hand(at) => {
            // Those that overlap as one.
            let mut alone: Vec<(f64, f64)> = at.iter().map(|&s| from(s)).collect();
            alone.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut placed: Vec<(f64, f64)> = Vec::new();
            for tab in alone {
                match placed.last_mut() {
                    Some(last) if tab.0 <= last.1 => last.1 = last.1.max(tab.1),
                    _ => placed.push(tab),
                }
            }
            // The last may run round over the first.
            while placed.len() > 1 && placed[placed.len() - 1].1 - length >= placed[0].0 {
                let first = placed.remove(0);
                let last = placed.last_mut().expect("more than one");
                last.1 = last.1.max(first.1 + length);
            }
            if placed.iter().any(|t| t.1 - t.0 >= length - tool_diameter) {
                return (Vec::new(), true);
            }
            placed.into_iter().map(|(a, b)| (a, b, true)).collect()
        }
        Ask::Even(free) => {
            // Each moved off the stretches kept free, to just outside the
            // nearer end, or left out where it cannot stand there.
            let mut kept: Vec<(f64, f64)> = Vec::new();
            for (a, b) in tab_stretches(length, tool_diameter, tabs) {
                let mut tab = (a, b);
                if let Some(&(f0, f1)) = free.iter().find(|f| overlap(tab, **f, length)) {
                    if f1 - f0 >= length - 1e-9 {
                        continue;
                    }
                    let centre = (a + b) / 2.0;
                    tab = if apart(centre, f0, length) <= apart(centre, f1, length) {
                        from(f0 - stretch / 2.0)
                    } else {
                        from(f1 + stretch / 2.0)
                    };
                    if free.iter().any(|f| overlap(tab, *f, length)) {
                        continue;
                    }
                }
                if kept.iter().any(|t| overlap(tab, *t, length)) {
                    continue;
                }
                kept.push(tab);
            }
            kept.into_iter().map(|(a, b)| (a, b, false)).collect()
        }
    };
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Two with less than the tool's width between them leave only a slot
    // it plunges into and out of: they are one tab.
    let mut joined: Vec<(f64, f64, bool)> = Vec::new();
    for tab in all {
        match joined.last_mut() {
            Some(last) if tab.0 - last.1 < tool_diameter => {
                last.1 = last.1.max(tab.1);
                last.2 |= tab.2;
            }
            _ => joined.push(tab),
        }
    }
    while joined.len() > 1 && joined[0].0 + length - joined[joined.len() - 1].1 < tool_diameter {
        let first = joined.remove(0);
        let last = joined.last_mut().expect("more than one");
        last.1 = last.1.max(first.1 + length);
        last.2 |= first.2;
    }
    let all = joined;
    // The tool has to come down to the full depth somewhere between them.
    let widest = (0..all.len())
        .map(|k| {
            let next = all.get(k + 1).map_or(all[0].0 + length, |t| t.0);
            next - all[k].1
        })
        .fold(f64::NEG_INFINITY, f64::max);
    if !all.is_empty() && widest < tool_diameter {
        return (Vec::new(), true);
    }
    (all, false)
}

/// Why an outline is left without tabs.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Bare {
    /// Too short for worked-out tabs.
    Short,
    /// The worked-out ones all fall in stretches kept free.
    Free,
    /// Put by hand, and none was put on it.
    Unplaced,
    /// Nothing between its tabs is as wide as the tool.
    Crowded,
}

/// What [`plan_ring`] makes of an outline ring.
struct RingPlan {
    /// The ring with a point added where the tool comes in, when it comes
    /// in between two of its points.
    ring: Option<Ring>,
    /// The point of the ring where the tool comes in.
    start: usize,
    /// The tabs, as distances along the ring from that point, in order,
    /// and whether each was put by hand.
    tabs: Vec<(f64, f64, bool)>,
    /// Why it is left without tabs, if it is.
    bare: Option<Bare>,
}

/// The tabs of an outline ring entered at its point `start` down a ramp
/// `needed` mm long, with what was put on it ([`plan_tabs`]), and
/// where it is entered: at `start` unless that is on a tab, else at the
/// next point of the ring clear of them all with room for the ramp behind
/// it, or else in the middle of the widest gap between them.
fn plan_ring(
    ring: &Ring,
    start: usize,
    tool_diameter: f64,
    tabs: Tabs,
    here: &Placed,
    needed: f64,
) -> RingPlan {
    let first = stations(ring, start);
    let length = first.last().map_or(0.0, |s| s.1);
    // Tabs worked out elsewhere, as they stand there.
    let laid = here.given.as_ref().and_then(|given| given.first()).filter(|_| !here.by_hand);
    let (planned, crowded) = if let Some(laid) = laid {
        laid.planned(&first)
    } else if here.by_hand {
        let at: Vec<f64> = here.at.iter().map(|q| place_along(&first, *q)).collect();
        plan_tabs(length, tool_diameter, tabs, Ask::Hand(&at))
    } else {
        let free: Vec<(f64, f64)> = here
            .free
            .iter()
            .filter_map(|run| free_span(&first, run))
            .collect();
        plan_tabs(length, tool_diameter, tabs, Ask::Even(&free))
    };
    let bare = match () {
        _ if crowded => Some(Bare::Crowded),
        _ if !planned.is_empty() => None,
        // Left without for the reason it was where they were worked out.
        _ if laid.is_some() => laid.and_then(LaidRing::bare).or(Some(Bare::Short)),
        _ if here.by_hand => Some(Bare::Unplaced),
        _ if tab_stretches(length, tool_diameter, tabs).is_empty() => Some(Bare::Short),
        _ => Some(Bare::Free),
    };
    let on = |s: f64, t: &(f64, f64, bool)| {
        let d = (s - t.0).rem_euclid(length);
        d < t.1 - t.0 + START_CLEAR || d > length - START_CLEAR
    };
    let clear = |s: f64| !planned.iter().any(|t| on(s, t));
    let (mut out, mut entry, mut shift) = (None, start, 0.0);
    if let Some(covering) = planned.iter().find(|t| on(0.0, t)) {
        // How much of the ring behind a place is clear of tabs.
        let room = |s: f64| {
            planned
                .iter()
                .map(|t| (s - t.1).rem_euclid(length))
                .fold(f64::INFINITY, f64::min)
        };
        let n = ring.len();
        let mut points: Vec<usize> = (0..n).filter(|&k| clear(first[k].1)).collect();
        points.sort_by(|&a, &b| {
            let ahead = |k: usize| (first[k].1 - covering.1).rem_euclid(length);
            ahead(a).total_cmp(&ahead(b))
        });
        match points.into_iter().find(|&k| room(first[k].1) >= needed - 1e-9) {
            Some(k) => {
                entry = (start + k) % n;
                shift = first[k].1;
            }
            None => {
                let mut sorted = planned.clone();
                sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (mut middle, mut widest) = (0.0, f64::NEG_INFINITY);
                for k in 0..sorted.len() {
                    let next = sorted.get(k + 1).map_or(sorted[0].0 + length, |t| t.0);
                    if next - sorted[k].1 > widest {
                        widest = next - sorted[k].1;
                        middle = (sorted[k].1 + widest / 2.0).rem_euclid(length);
                    }
                }
                let q = point_at(&first, middle);
                // The edge it is on, counted from `start`.
                let k = first
                    .windows(2)
                    .position(|w| middle <= w[1].1)
                    .unwrap_or(n - 1);
                let near = |p: Point| distance(p, q) < 1e-9;
                if near(first[k].0) {
                    entry = (start + k) % n;
                } else if near(first[k + 1].0) {
                    entry = (start + k + 1) % n;
                } else {
                    let mut with = ring.clone();
                    let after = (start + k) % n;
                    with.insert(after + 1, q);
                    entry = after + 1;
                    out = Some(with);
                }
                shift = middle;
            }
        }
    }
    let mut tabs: Vec<(f64, f64, bool)> = planned
        .iter()
        .map(|&(a, b, by)| {
            let from = (a - shift).rem_euclid(length);
            (from, from + (b - a), by)
        })
        .collect();
    tabs.sort_by(|a, b| a.0.total_cmp(&b.0));
    RingPlan {
        ring: out,
        start: entry,
        tabs,
        bare,
    }
}

/// The ring's centre line from `from` to `to` along it, from its first
/// station: both ends, and the ring's points between.
fn run_between(stations: &[(Point, f64)], from: f64, to: f64) -> Vec<Point> {
    let mut out = vec![point_at(stations, from)];
    out.extend(
        stations
            .iter()
            .filter(|s| s.1 > from + 1e-9 && s.1 < to - 1e-9)
            .map(|s| s.0),
    );
    out.push(point_at(stations, to));
    out
}

/// One trip round the ring at depth `z`, lifting to `tab_top` over the tab
/// stretches when `z` is below it.
fn cut_round(
    path: &mut PathBuilder,
    stations: &[(Point, f64)],
    z: f64,
    tab_top: f64,
    tabs: &[(f64, f64)],
    p: &ProfileParams,
) {
    let lifting = z > tab_top + 1e-9;
    for pair in stations.windows(2) {
        let ((a, s0), (b, s1)) = (pair[0], pair[1]);
        // Break the segment wherever a tab starts or ends inside it.
        let mut stops = vec![s0];
        if lifting {
            for &(from, to) in tabs {
                for s in [from, to] {
                    if s > s0 + 1e-9 && s < s1 - 1e-9 {
                        stops.push(s);
                    }
                }
            }
            stops.sort_by(f64::total_cmp);
        }
        stops.push(s1);
        for piece in stops.windows(2) {
            let at = |s: f64| -> Point {
                let t = if s1 > s0 { (s - s0) / (s1 - s0) } else { 0.0 };
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            };
            let middle = (piece[0] + piece[1]) / 2.0;
            let over_tab = lifting && tabs.iter().any(|&(from, to)| middle > from && middle < to);
            let depth = if over_tab { tab_top } else { z };
            let (from, to) = (at(piece[0]), at(piece[1]));
            // Straight up or down at the ends of a tab.
            path.feed_to([from[0], from[1], -depth], p.plunge);
            path.feed_to([to[0], to[1], -depth], p.feed);
        }
    }
    // A pass that ends over a tab would leave the next plunge off depth.
    if let Some(&(last, _)) = stations.last() {
        path.feed_to([last[0], last[1], -z], p.plunge);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::fixtures::*;
    use crate::toolpath::Move;
    use crate::toolpath::PLUNGE_CLEARANCE;

    fn params(tabs: bool) -> ProfileParams {
        ProfileParams {
            tool_diameter: 3.0,
            depth: 4.2,
            start: 0.0,
            stepdown: 1.5,
            feed: 600.0,
            plunge: 100.0,
            tabs: tabs.then_some(Tabs {
                height: 1.0,
                width: 4.0,
                spacing: 40.0,
            }),
            ramp: 0.0,
            finish: 0.0,
        }
    }

    /// Along open runs, at each depth in turn: down at the first point,
    /// along to the last at that depth, and up, each pass the same way,
    /// never cutting back along it nor round past its ends. If this fails, a
    /// chamfer along part of a rim cuts past the end of its stretch or the
    /// wrong way.
    /// With a ramp angle, the tool comes down into each pass along the run
    /// at no more than that slope, back and forth where the run is too
    /// short for one leg, and never off the run: nowhere straight down into
    /// material. If this fails, a chamfer along part of a rim plunges its
    /// bit at the start of its stretch, or ramps past its end.
    #[test]
    fn runs_are_ramped_into_along_themselves() {
        let slope = 5f64.to_radians().tan();
        for run in [vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.0]], vec![[0.0, 0.0], [2.0, 0.0]]] {
            let mut path = PathBuilder::new(5.0);
            path.start_tool(1, 12000);
            follow_runs(&mut path, &[run.clone()], &[0.5, 1.0], 2.0, slope, 600.0, 100.0);
            let moves = path.finish();
            let on_run = |p: [f64; 3]| run.windows(2).any(|w| crate::geom::point_segment_distance([p[0], p[1]], w[0], w[1]) < 1e-9);
            // How deep the cut is before each move: down to the edge's top,
            // then each pass's depth once it has been reached.
            let mut cut = -2.0f64;
            let mut at: Option<[f64; 3]> = None;
            let mut ramped = 0.0f64;
            for m in &moves {
                match m {
                    Move::Rapid { to } => at = Some(*to),
                    Move::Feed { to, .. } => {
                        let from = at.unwrap();
                        assert!(on_run(*to), "{run:?}: {to:?} off the run");
                        let across = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
                        let down = from[2] - to[2];
                        if to[2] < cut - 1e-9 {
                            // Into material: along, at no more than the slope.
                            assert!(across > 1e-9 && down <= slope * across * (1.0 + 1e-6) + 1e-9, "{run:?}: from {from:?} to {to:?}");
                            ramped += across;
                        }
                        cut = cut.min(to[2]);
                        at = Some(*to);
                    }
                    _ => {}
                }
            }
            // Down 0.5 each pass: as far along as that takes at the slope.
            assert!(ramped >= 2.0 * 0.5 / slope - 1e-6, "{run:?}: {ramped}");
        }
    }

    #[test]
    fn runs_are_followed_one_way_at_each_depth() {
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        follow_runs(&mut path, &[vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.0]]], &[0.5, 1.0], 2.0, 0.0, 600.0, 100.0);
        let moves = path.finish();
        let feeds: Vec<[f64; 3]> = moves
            .iter()
            .filter_map(|m| match m {
                Move::Feed { to, .. } => Some(*to),
                _ => None,
            })
            .collect();
        assert_eq!(
            feeds,
            vec![[0.0, 0.0, -2.5], [10.0, 0.0, -2.5], [10.0, 5.0, -2.5], [0.0, 0.0, -3.0], [10.0, 0.0, -3.0], [10.0, 5.0, -3.0]]
        );
        // Each pass comes down fast only to above what the last one cut.
        let rapids: Vec<[f64; 3]> = moves
            .iter()
            .filter_map(|m| match m {
                Move::Rapid { to } => Some(*to),
                _ => None,
            })
            .filter(|to| to[0] == 0.0 && to[1] == 0.0 && to[2] < 5.0)
            .collect();
        assert_eq!(rapids, vec![[0.0, 0.0, -2.0 + PLUNGE_CLEARANCE], [0.0, 0.0, -2.5 + PLUNGE_CLEARANCE]]);
    }

    fn run(parts: &[Region], p: &ProfileParams) -> (Vec<Move>, ProfileReport) {
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        let report = profile(&mut path, parts, p).unwrap();
        (path.finish(), report)
    }

    fn feeds(moves: &[Move]) -> Vec<[f64; 3]> {
        moves
            .iter()
            .filter_map(|m| match m {
                Move::Feed { to, .. } => Some(*to),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_tool_stays_its_radius_outside_the_part_and_inside_its_holes() {
        let part = Region::with_holes(
            rect(0.0, 0.0, 40.0, 30.0),
            vec![rect_cw(10.0, 10.0, 25.0, 20.0)],
        );
        let (moves, _) = run(std::slice::from_ref(&part), &params(false));
        let cuts = feeds(&moves);
        assert!(!cuts.is_empty());
        let (mut outside, mut inside) = (0, 0);
        for q in &cuts {
            let xy = [q[0], q[1]];
            assert!(
                !part.contains(xy),
                "tool centre is inside the part at {xy:?}"
            );
            assert!(
                (part.distance_to_boundary(xy) - 1.5).abs() < 0.01,
                "tool is not on the outline at {xy:?}"
            );
            if xy[0] > 10.0 && xy[0] < 25.0 && xy[1] > 10.0 && xy[1] < 20.0 {
                inside += 1;
            } else {
                outside += 1;
            }
        }
        assert!(inside > 0 && outside > 0);
        // The hole is finished before the outline is started.
        let first_outside = cuts
            .iter()
            .position(|q| !(q[0] > 10.0 && q[0] < 25.0 && q[1] > 10.0 && q[1] < 20.0))
            .unwrap();
        assert!(cuts[..first_outside]
            .iter()
            .any(|q| (q[2] + 4.2).abs() < 1e-9));
    }

    #[test]
    fn goes_through_in_even_passes() {
        let (moves, report) = run(&[Region::new(rect(0.0, 0.0, 30.0, 20.0))], &params(false));
        let mut depths: Vec<f64> = feeds(&moves).iter().map(|q| -q[2]).collect();
        depths.sort_by(f64::total_cmp);
        depths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        assert_eq!(depths.len(), 3);
        for (d, e) in depths.iter().zip([1.4, 2.8, 4.2]) {
            assert!((d - e).abs() < 1e-9);
        }
        assert_eq!(report.tabs, [0]);
    }

    /// The lens frame that showed it: 0.8 mm brass, a contour started 0.6
    /// deep, tabs topped at 0.7, through 0.2 below. The 0.3 below the tabs
    /// is three passes of 0.1, though 1.0 - 0.7 is a hair over 0.3.
    #[test]
    fn a_depth_that_is_a_whole_number_of_stepdowns_takes_that_many_passes() {
        let p = ProfileParams {
            tool_diameter: 2.0,
            depth: 1.0,
            start: 0.6,
            stepdown: 0.1,
            tabs: Some(Tabs {
                height: 0.3,
                width: 1.0,
                spacing: 32.0,
            }),
            ramp: 0.05,
            finish: 0.1,
            ..params(false)
        };
        let (moves, _) = run(&[Region::new(rect(0.0, 0.0, 50.0, 60.0))], &p);
        let mut depths: Vec<f64> = feeds(&moves).iter().map(|q| -q[2]).collect();
        depths.sort_by(f64::total_cmp);
        depths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        // Levels held round the ring, ramps aside: where most moves are.
        let level = |d: f64| {
            feeds(&moves)
                .windows(2)
                .filter(|w| (w[0][2] + d).abs() < 1e-9 && (w[1][2] + d).abs() < 1e-9)
                .count()
        };
        let held: Vec<f64> = depths.into_iter().filter(|d| level(*d) > 3).collect();
        assert_eq!(held.len(), 4, "levels {held:?}");
        for (d, e) in held.iter().zip([0.7, 0.8, 0.9, 1.0]) {
            assert!((d - e).abs() < 1e-9, "levels {held:?}");
        }
    }

    #[test]
    fn tabs_are_left_on_the_outline_in_the_last_millimetre() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        let (moves, report) = run(std::slice::from_ref(&part), &params(true));
        // 212 mm round the tool's track at 40 mm apart: six tabs.
        assert_eq!(report.tabs, [6]);
        // Each is said where it is: on the track, the tool's radius out,
        // as long as a tab is wide.
        assert_eq!(report.tabs_at.len(), 6);
        for tab in &report.tabs_at {
            for at in tab {
                assert!(
                    (part.distance_to_boundary(*at) - 1.5).abs() < 0.01,
                    "{at:?}"
                );
                assert!(!part.contains(*at));
            }
            let along: f64 = tab.windows(2).map(|w| distance(w[0], w[1])).sum();
            assert!((along - 4.0).abs() < 0.01, "{tab:?}");
        }
        let cuts = feeds(&moves);
        // Level cutting moves at the tab height on the last pass only.
        let mut tab_length = 0.0;
        let mut previous: Option<[f64; 3]> = None;
        for q in &cuts {
            if let Some(a) = previous {
                if (a[2] + 3.2).abs() < 1e-9 && (q[2] + 3.2).abs() < 1e-9 {
                    tab_length += distance([a[0], a[1]], [q[0], q[1]]);
                }
            }
            previous = Some(*q);
        }
        // Six stretches of tab width plus tool width.
        assert!(
            (tab_length - 6.0 * 7.0).abs() < 1e-6,
            "tab length {tab_length}"
        );
        // Nothing is ever cut shallower than a tab once below it, and the
        // full depth is reached between tabs.
        assert!(cuts.iter().any(|q| (q[2] + 4.2).abs() < 1e-9));
    }

    /// Every cutting move with where it started, to tell plunges from ramps.
    fn cuts_with_starts(moves: &[Move]) -> Vec<([f64; 3], [f64; 3])> {
        let mut at: Option<[f64; 3]> = None;
        let mut out = Vec::new();
        for m in moves {
            let to = match m {
                Move::Feed { to, .. } | Move::Rapid { to } => *to,
                _ => continue,
            };
            if let (Some(a), Move::Feed { .. }) = (at, m) {
                out.push((a, to));
            }
            at = Some(to);
        }
        out
    }

    #[test]
    fn the_tool_ramps_down_along_the_outline_and_keeps_off_the_tabs() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        let p = ProfileParams {
            ramp: 0.0875,
            ..params(true)
        };
        let (moves, report) = run(std::slice::from_ref(&part), &p);
        assert_eq!(report.tabs, [6]);
        let mut tab_length = 0.0;
        for (a, to) in cuts_with_starts(&moves) {
            let across = distance([a[0], a[1]], [to[0], to[1]]);
            let down = a[2] - to[2];
            // Below the surface the tool only goes down while moving along,
            // except at the ends of a tab, where it steps over material it leaves.
            if down > 1e-9 && to[2] < -1e-9 && across < 1e-9 {
                assert!(
                    (a[2] + 3.2).abs() < 1e-9,
                    "a straight plunge from {a:?} to {to:?}"
                );
            }
            if down > 1e-9 && across > 1e-9 {
                assert!(down / across <= 0.0875 + 1e-6);
            }
            // Always on the outline's track.
            assert!((part.distance_to_boundary([to[0], to[1]]) - 1.5).abs() < 0.01);
            if (a[2] + 3.2).abs() < 1e-9 && (to[2] + 3.2).abs() < 1e-9 {
                tab_length += across;
            }
        }
        // The tabs are whole: six stretches of tab width plus tool width.
        assert!(
            (tab_length - 6.0 * 7.0).abs() < 1e-6,
            "tab length {tab_length}"
        );
    }

    #[test]
    fn with_an_allowance_the_edge_is_cut_in_one_pass_at_the_end() {
        let part = Region::with_holes(
            rect(0.0, 0.0, 60.0, 40.0),
            vec![rect_cw(20.0, 15.0, 40.0, 25.0)],
        );
        for tabs in [false, true] {
            let p = ProfileParams {
                finish: 0.2,
                ..params(tabs)
            };
            let (moves, report) = run(std::slice::from_ref(&part), &p);
            assert_eq!(report.tabs, [if tabs { 6 } else { 0 }]);
            // Down to where the tabs start, the cutting is 0.2 mm further out;
            // on the outline's own track there is one pass at that depth and
            // only what is below it after that.
            let rough_to = if tabs { 3.2 } else { 4.2 };
            let (mut further, mut on_track) = (0, 0);
            for (a, to) in cuts_with_starts(&moves) {
                let xy = [to[0], to[1]];
                assert!(!part.contains(xy));
                let off = part.distance_to_boundary(xy);
                let level = (a[2] - to[2]).abs() < 1e-9 && distance([a[0], a[1]], xy) > 1e-9;
                if (off - 1.7).abs() < 0.01 {
                    assert!(
                        to[2] >= -rough_to - 1e-9,
                        "roughing below the tabs' top at {to:?}"
                    );
                    further += 1;
                } else {
                    assert!((off - 1.5).abs() < 0.01, "{off} mm from the part at {xy:?}");
                    if level {
                        assert!(
                            to[2] <= -rough_to + 1e-9,
                            "a shallow pass on the edge at {to:?}"
                        );
                        on_track += 1;
                    }
                }
            }
            assert!(further > 0 && on_track > 0);
        }
    }

    fn run_placed(parts: &[Region], p: &ProfileParams, placed: &Placed) -> (Vec<Move>, ProfileReport) {
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        let report = profile_with(&mut path, parts, p, placed).unwrap();
        (path.finish(), report)
    }

    /// The stretches the tool goes along level at the tabs' top, `top` deep:
    /// over the tabs.
    fn lifted_runs(moves: &[Move], top: f64) -> Vec<Vec<Point>> {
        let mut runs: Vec<Vec<Point>> = Vec::new();
        let mut open = false;
        for (a, to) in cuts_with_starts(moves) {
            let level = (a[2] + top).abs() < 1e-9
                && (to[2] + top).abs() < 1e-9
                && distance([a[0], a[1]], [to[0], to[1]]) > 1e-9;
            if level {
                if !open {
                    runs.push(vec![[a[0], a[1]]]);
                    open = true;
                }
                runs.last_mut().unwrap().push([to[0], to[1]]);
            } else {
                open = false;
            }
        }
        runs
    }

    fn length_of(line: &[Point]) -> f64 {
        line.windows(2).map(|w| distance(w[0], w[1])).sum()
    }

    fn middle_of(line: &[Point]) -> Point {
        let mut left = length_of(line) / 2.0;
        for w in line.windows(2) {
            let d = distance(w[0], w[1]);
            if d >= left {
                let t = if d > 0.0 { left / d } else { 0.0 };
                return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
            }
            left -= d;
        }
        *line.last().unwrap()
    }

    /// Points from `a` to `b`, half a millimetre apart at most.
    fn line(a: Point, b: Point) -> Vec<Point> {
        let n = (distance(a, b) / 0.5).ceil().max(1.0) as usize;
        (0..=n)
            .map(|k| {
                let t = k as f64 / n as f64;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })
            .collect()
    }

    /// A tab put on the part's outline stands there: the tool is lifted
    /// over a stretch as long as a tab and the tool together, centred on
    /// the point of its track across from it, and the report says it was
    /// placed. If this fails, a tab put by hand is left elsewhere, or not.
    #[test]
    fn a_placed_tab_stands_at_its_point() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        for at in [[30.0, 0.0], [60.0, 13.0], [7.5, 40.0]] {
            let placed = Placed {
                by_hand: true,
                at: vec![at],
                ..Placed::default()
            };
            let (moves, report) = run_placed(std::slice::from_ref(&part), &params(true), &placed);
            let across = if at[1] == 0.0 {
                [at[0], -1.5]
            } else if at[1] == 40.0 {
                [at[0], 41.5]
            } else {
                [61.5, at[1]]
            };
            let runs = lifted_runs(&moves, 3.2);
            assert_eq!(runs.len(), report.tabs[0], "{at:?}");
            let mine: Vec<&Vec<Point>> = runs
                .iter()
                .filter(|r| distance(middle_of(r), across) < 0.01)
                .collect();
            assert_eq!(mine.len(), 1, "{at:?}: {runs:?}");
            assert!((length_of(mine[0]) - 7.0).abs() < 1e-6, "{at:?}");
            assert_eq!(report.tabs_placed.iter().filter(|p| **p).count(), 1);
            let k = report.tabs_placed.iter().position(|p| *p).unwrap();
            assert!(distance(middle_of(&report.tabs_lifted[k]), across) < 0.01);
            assert!((length_of(&report.tabs_lifted[k]) - 7.0).abs() < 1e-6);
            assert_eq!((report.placed_lost, report.crowded), (0, 0));
        }
    }

    /// A tab put on an outside corner of the outline stands in the middle
    /// of the arc the track goes round it with, every point of which is as
    /// near the corner; one put a little way along a side from the corner
    /// stands across from it, as before. If this fails, a tab put on a
    /// corner lands at one end of the arc or the other, as the arc's
    /// polyline falls, and a tab taken from the even ones moves round the
    /// corner when it is put by hand.
    #[test]
    fn a_tab_put_on_a_corner_stands_in_the_middle_of_its_arc() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        let r = 1.5;
        let diagonal = r / 2f64.sqrt();
        for (corner, middle) in [
            ([60.0, 40.0], [60.0 + diagonal, 40.0 + diagonal]),
            ([0.0, 0.0], [-diagonal, -diagonal]),
            ([60.0, 0.0], [60.0 + diagonal, -diagonal]),
            ([0.0, 40.0], [-diagonal, 40.0 + diagonal]),
        ] {
            let (moves, report) = run_placed(std::slice::from_ref(&part), &params(true), &Placed::by_hand(vec![corner]));
            assert_eq!(report.tabs, [1], "{corner:?}");
            let runs = lifted_runs(&moves, 3.2);
            assert_eq!(runs.len(), 1, "{corner:?}: {runs:?}");
            assert!(distance(middle_of(&runs[0]), middle) < 0.01, "{corner:?}: {:?}", middle_of(&runs[0]));
            assert!(distance(middle_of(&report.tabs_lifted[0]), middle) < 0.01, "{corner:?}");
        }
        // Half a millimetre along the top from the corner: across from it.
        let (moves, _) = run_placed(std::slice::from_ref(&part), &params(true), &Placed::by_hand(vec![[59.5, 40.0]]));
        let runs = lifted_runs(&moves, 3.2);
        assert!(distance(middle_of(&runs[0]), [59.5, 41.5]) < 1e-6, "{runs:?}");
    }

    /// A stretch kept free has nothing lifted over it, and the worked-out
    /// tab that stood in it stands just outside its nearer end. The same
    /// whichever way the run goes, and where it runs past the point the
    /// tool comes in at. If this fails, a tab is left where the user wants
    /// none, or a part loses the tab that stood there.
    #[test]
    fn a_free_stretch_has_no_tab_and_the_tab_there_moves_out_of_it() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        let (moves, before) = run(std::slice::from_ref(&part), &params(true));
        let on_bottom = |q: &Point| (q[1] + 1.5).abs() < 1e-6 && q[0] > 1e-6 && q[0] < 60.0 - 1e-6;
        let were = lifted_runs(&moves, 3.2);
        assert!(were.iter().any(|r| on_bottom(&middle_of(r))), "{were:?}");
        for free in [line([0.0, 0.0], [60.0, 0.0]), line([60.0, 0.0], [0.0, 0.0])] {
            let placed = Placed {
                free: vec![free],
                ..Placed::default()
            };
            let (moves, report) = run_placed(std::slice::from_ref(&part), &params(true), &placed);
            let runs = lifted_runs(&moves, 3.2);
            for r in &runs {
                // Nothing lifted along the bottom but at its very ends.
                for w in r.windows(2) {
                    assert!(!on_bottom(&middle_of(w)), "{r:?}");
                }
            }
            assert_eq!(report.tabs, before.tabs, "{runs:?}");
            assert!(
                runs.iter().any(|r| {
                    let ends = [r[0], *r.last().unwrap()];
                    // On the track round a corner the stretch starts at.
                    ends.iter().any(|e| {
                        (distance(*e, [0.0, 0.0]) - 1.5).abs() < 0.01
                            || (distance(*e, [60.0, 0.0]) - 1.5).abs() < 0.01
                    })
                }),
                "{runs:?}"
            );
            assert!(report.tabs_placed.iter().all(|p| !p));
        }
        // Round the corner past where the tool comes in, either way.
        let all_round: Vec<Point> = line([10.0, 40.0], [0.0, 40.0])
            .into_iter()
            .chain(line([0.0, 40.0], [0.0, 0.0]))
            .chain(line([0.0, 0.0], [60.0, 0.0]))
            .collect();
        let mut back = all_round.clone();
        back.reverse();
        let mut seen = Vec::new();
        for free in [all_round, back] {
            let (moves, _) = run_placed(
                std::slice::from_ref(&part),
                &params(true),
                &Placed {
                    free: vec![free],
                    ..Placed::default()
                },
            );
            let runs = lifted_runs(&moves, 3.2);
            for r in &runs {
                for w in r.windows(2) {
                    let q = middle_of(w);
                    assert!(!on_bottom(&q) && !(q[0] < 0.0 && q[1] > 0.0 && q[1] < 40.0), "{r:?}");
                }
            }
            seen.push(moves);
        }
        let (one, other) = (feeds(&seen[0]), feeds(&seen[1]));
        assert_eq!(one.len(), other.len());
        for (a, b) in one.iter().zip(&other) {
            assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-9), "{a:?} {b:?}");
        }
    }

    /// An outline too short for worked-out tabs keeps the one put on it, and
    /// two put on it overlapping are one wide tab. If this fails, a small
    /// part asked to be held is cut loose, or a tab is cut in two.
    #[test]
    fn placed_tabs_stand_on_a_short_outline_and_two_that_overlap_are_one() {
        let part = Region::new(rect(0.0, 0.0, 4.0, 4.0));
        let (_, none) = run(std::slice::from_ref(&part), &params(true));
        assert_eq!(none.tabs, [0]);
        let (moves, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: true,
                at: vec![[2.0, 0.0]],
                ..Placed::default()
            },
        );
        assert_eq!(report.tabs, [1]);
        assert_eq!(report.tabs_placed, [true]);
        let runs = lifted_runs(&moves, 3.2);
        assert_eq!(runs.len(), 1);
        assert!(distance(middle_of(&runs[0]), [2.0, -1.5]) < 0.01);
        let (moves, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: true,
                at: vec![[1.5, 0.0], [2.5, 0.0]],
                ..Placed::default()
            },
        );
        assert_eq!(report.tabs, [1]);
        assert_eq!(report.tabs_placed, [true]);
        let runs = lifted_runs(&moves, 3.2);
        assert_eq!(runs.len(), 1);
        assert!((length_of(&runs[0]) - 8.0).abs() < 1e-6, "{runs:?}");
        assert!(distance(middle_of(&runs[0]), [2.0, -1.5]) < 0.01);
    }

    /// Whether a point of `line` lies on one of the tabs' stretches, not at
    /// either of its ends.
    fn on_a_tab(lifted: &[Vec<Point>], q: Point) -> bool {
        lifted.iter().any(|l| {
            let on = l
                .windows(2)
                .any(|w| point_segment_distance(q, w[0], w[1]) < 1e-6);
            on && distance(q, l[0]) > 1e-3 && distance(q, *l.last().unwrap()) > 1e-3
        })
    }

    /// A tab put where the tool would come in moves the point it comes in
    /// at: below the tabs' top no pass goes down onto a tab, along a ramp or
    /// straight, with a ramp or without. If this fails, the tool cuts into a
    /// tab it was asked to leave.
    #[test]
    fn a_placed_tab_where_the_tool_comes_in_moves_where_it_comes_in() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        for ramp in [0.0, 0.0875] {
            let p = ProfileParams {
                ramp,
                ..params(true)
            };
            let (moves, _) = run(std::slice::from_ref(&part), &p);
            // Where it came in: the first cut below the surface.
            let (_, entry) = cuts_with_starts(&moves)
                .into_iter()
                .find(|(_, to)| to[2] < -1e-9)
                .unwrap();
            let entry = [entry[0], entry[1]];
            // Its point on the part, and a tab put there.
            let on_part = [entry[0].clamp(0.0, 60.0), entry[1].clamp(0.0, 40.0)];
            let (moves, report) = run_placed(
                std::slice::from_ref(&part),
                &p,
                &Placed {
                    by_hand: true,
                    at: vec![on_part],
                    ..Placed::default()
                },
            );
            assert!(report.tabs_placed.contains(&true));
            let lifted = &report.tabs_lifted;
            // The tab is where the tool came in before.
            assert!(
                lifted.iter().any(|l| l.windows(2).any(|w| point_segment_distance(entry, w[0], w[1]) < 1e-6)),
                "{ramp}: {entry:?} {lifted:?}"
            );
            let mut went_down = 0;
            for (a, to) in cuts_with_starts(&moves) {
                let down = a[2] - to[2];
                if down > 1e-9 && to[2] < -3.2 - 1e-9 {
                    went_down += 1;
                    let (from, end) = ([a[0], a[1]], [to[0], to[1]]);
                    let mid = [(from[0] + end[0]) / 2.0, (from[1] + end[1]) / 2.0];
                    for q in [from, end, mid] {
                        assert!(!on_a_tab(lifted, q), "{ramp}: down onto a tab at {q:?}, {a:?} to {to:?}");
                    }
                }
                // Always on the outline's track.
                assert!((part.distance_to_boundary([to[0], to[1]]) - 1.5).abs() < 0.01);
            }
            assert!(went_down > 0);
            // And it cuts the whole way round at full depth but over the tabs.
            let deep: f64 = cuts_with_starts(&moves)
                .iter()
                .filter(|(a, to)| (a[2] + 4.2).abs() < 1e-9 && (to[2] + 4.2).abs() < 1e-9)
                .map(|(a, to)| distance([a[0], a[1]], [to[0], to[1]]))
                .sum();
            let lifted_length: f64 = lifted.iter().map(|l| length_of(l)).sum();
            let track = 200.0 + std::f64::consts::PI * 3.0;
            assert!((deep + lifted_length - track).abs() < 0.05, "{ramp}: {deep} + {lifted_length}");
        }
    }

    /// A tab put far from every outline of the cut is not left, and said,
    /// as is a stretch kept free far from them; tabs that leave the tool no
    /// room between them leave none on the outline, and that is said too.
    /// If this fails, a tab is left where nobody put it, or a part is held
    /// by material the tool cannot cut round.
    #[test]
    fn a_placed_tab_far_from_the_cut_is_lost_and_crowded_tabs_are_none() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        let (_, before) = run(std::slice::from_ref(&part), &params(true));
        let (_, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed::by_hand(vec![[30.0, 20.0], [30.0, -5.0]]),
        );
        assert_eq!((report.placed_lost, report.free_lost), (1, 0));
        assert_eq!(report.tabs, [1]);
        assert_eq!(report.tabs_placed, [true]);
        let (_, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed::kept_free(vec![line([200.0, 0.0], [260.0, 0.0])]),
        );
        assert_eq!((report.placed_lost, report.free_lost), (0, 1));
        assert_eq!(report.tabs, before.tabs);
        // A 10 mm square's track is about 49 mm round: tabs every 6 mm.
        let small = Region::new(rect(0.0, 0.0, 10.0, 10.0));
        let at: Vec<Point> = (0..5)
            .flat_map(|k| {
                let s = 2.0 * k as f64;
                [[s, 0.0], [10.0, s], [10.0 - s, 10.0], [0.0, 10.0 - s]]
            })
            .collect();
        let (moves, report) = run_placed(
            std::slice::from_ref(&small),
            &params(true),
            &Placed::by_hand(at),
        );
        assert_eq!(report.tabs, [0]);
        assert_eq!(report.crowded, 1);
        assert!(lifted_runs(&moves, 3.2).is_empty());
    }

    /// The parts of a call each take the placed tabs nearest them. If this
    /// fails, a tab put on one part is left on another.
    #[test]
    fn each_part_takes_the_tabs_put_on_it() {
        let parts = [
            Region::new(rect(0.0, 0.0, 4.0, 4.0)),
            Region::new(rect(10.0, 0.0, 14.0, 4.0)),
        ];
        let (moves, report) = run_placed(
            &parts,
            &params(true),
            &Placed {
                by_hand: true,
                at: vec![[12.0, 4.0], [2.0, 0.0], [2.0, 4.0]],
                ..Placed::default()
            },
        );
        assert_eq!(report.tabs, [2, 1]);
        let runs = lifted_runs(&moves, 3.2);
        for q in [[12.0, 5.5], [2.0, -1.5], [2.0, 5.5]] {
            assert!(runs.iter().any(|r| distance(middle_of(r), q) < 0.01), "{q:?}");
        }
    }

    /// Two tabs with less than the tool's diameter between the stretches it
    /// is lifted over are one: the tool would only plunge into the slot
    /// between them and out again. With the diameter or more between them,
    /// two. If this fails, a tab is cut in two by a slot, or two that leave
    /// the tool room are joined.
    #[test]
    fn two_tabs_closer_than_the_tool_is_wide_are_one() {
        let tabs = Tabs {
            height: 1.0,
            width: 4.0,
            spacing: 40.0,
        };
        // Stretches 7 mm long on a ring 100 round, put by hand; the tool is
        // 3 wide.
        for gap in [0.001, 2.99, 3.01] {
            let second = 30.0 + 7.0 + gap;
            let (got, crowded) = plan_tabs(100.0, 3.0, tabs, Ask::Hand(&[30.0, second]));
            assert!(!crowded);
            if gap < 3.0 {
                assert_eq!(got.len(), 1, "{gap}: {got:?}");
                assert!((got[0].0 - 26.5).abs() < 1e-9 && (got[0].1 - (second + 3.5)).abs() < 1e-9, "{gap}: {got:?}");
                assert!(got[0].2);
            } else {
                assert_eq!(got.len(), 2, "{gap}: {got:?}");
            }
        }
        // Across the ring's first station too.
        let (got, _) = plan_tabs(100.0, 3.0, tabs, Ask::Hand(&[2.0, 95.0 - 0.001]));
        assert_eq!(got.len(), 1, "{got:?}");
        // On the part: one stretch, 14 mm and the gap long.
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        for gap in [0.001, 2.99, 3.01] {
            let (moves, report) = run_placed(
                std::slice::from_ref(&part),
                &params(true),
                &Placed {
                    by_hand: true,
                    at: vec![[20.0, 0.0], [27.0 + gap, 0.0]],
                    ..Placed::default()
                },
            );
            let runs = lifted_runs(&moves, 3.2);
            assert_eq!(runs.len(), report.tabs[0]);
            let bottom: Vec<&Vec<Point>> = runs
                .iter()
                .filter(|r| (middle_of(r)[1] + 1.5).abs() < 1e-6 && middle_of(r)[0] > 10.0 && middle_of(r)[0] < 40.0)
                .collect();
            if gap < 3.0 {
                assert_eq!(bottom.len(), 1, "{gap}: {runs:?}");
                assert!((length_of(bottom[0]) - (14.0 + gap)).abs() < 1e-6, "{gap}: {runs:?}");
            } else {
                assert_eq!(bottom.len(), 2, "{gap}: {runs:?}");
                assert!(bottom.iter().all(|r| (length_of(r) - 7.0).abs() < 1e-6));
            }
        }
    }

    /// A tab beside another cut of the call is drawn as that cut leaves it:
    /// one the other cut takes all of is no tab, and not counted; one it
    /// takes more than half of is said; one it does not reach is whole.
    /// The two rings here are tracks of parts side by side, the second
    /// `apart` above the first, with no tabs along its bottom. If this
    /// fails, the page shows a tab, or the file counts one, that the cut
    /// beside it takes away.
    #[test]
    fn a_tab_the_cut_beside_it_takes_is_gone_and_one_it_cuts_into_is_said() {
        let r = 1.5;
        // The stroke 7 long and 3 wide, less the tool at both its ends.
        let whole = 7.0 * 3.0 - std::f64::consts::PI * r * r;
        for apart in [1e-5, 0.2, 3.5] {
            let below = Region::new(rect(0.0, 0.0, 20.0, 10.0));
            let above = Region::new(rect(0.0, 10.0 + apart, 20.0, 20.0));
            // By hand: the part above has none, the one below the one put.
            let placed = Placed::by_hand(vec![[10.0, 9.0]]);
            let mut path = PathBuilder::new(5.0);
            path.start_tool(1, 12000);
            let report = follow_with(&mut path, &[vec![below], vec![above]], None, &params(true), &placed);
            let n = report.tabs_lifted.len();
            assert_eq!((report.tabs_at.len(), report.tabs_outline.len(), report.tabs_placed.len()), (n, n, n));
            assert_eq!(report.tabs.iter().sum::<usize>(), n);
            let mine = report.tabs_placed.iter().position(|p| *p);
            if apart < 1e-3 {
                assert_eq!(mine, None, "{apart}: {:?}", report.tabs_lifted);
                assert!(report.gone >= 1 && report.cut_into >= report.gone, "{apart}: {report:?}");
                assert!(report.tabs_lifted.iter().all(|l| distance(middle_of(l), [10.0, 10.0]) > 1.0));
            } else {
                let k = mine.unwrap_or_else(|| panic!("{apart}: {:?}", report.tabs_lifted));
                let area = Region::new(report.tabs_outline[k].clone()).area().abs();
                if apart < 1.0 {
                    assert!(area > 0.0 && area < whole / 2.0, "{apart}: {area}");
                    assert!(report.cut_into >= 1);
                    assert_eq!(report.gone, 0);
                } else {
                    assert!((area - whole).abs() < 0.05, "{apart}: {area} of {whole}");
                    assert_eq!((report.cut_into, report.gone), (0, 0));
                }
            }
        }
    }

    /// A tab put on the part's outline (`at`) that lies by a hole is not
    /// left on the hole, and said: only one put on a hole (`hole_at`) goes
    /// to a hole. If this fails, the tool leaves a tab in a hole it was not
    /// asked for.
    #[test]
    fn a_tab_put_on_a_holes_outline_is_lost_and_the_hole_has_none() {
        let part = Region::with_holes(rect(0.0, 0.0, 60.0, 40.0), vec![rect_cw(20.0, 15.0, 40.0, 25.0)]);
        let (moves, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: true,
                at: vec![[30.0, 15.0]],
                ..Placed::default()
            },
        );
        assert_eq!(report.placed_lost, 1);
        // By hand, and none put on the part's outline: none at all.
        assert_eq!(report.unplaced, 1);
        assert!(report.tabs_placed.is_empty());
        assert!(lifted_runs(&moves, 3.2).is_empty());
    }

    /// A place on a hole the parts cut have not, as where another shape
    /// fills it, is taken out and counted, by hand and kept free; one on a
    /// hole they have stays. If this fails, a tab placed on a hole that is
    /// not cut goes to the outline round it.
    #[test]
    fn a_place_on_a_hole_not_cut_is_taken_out_and_counted() {
        let hole: Ring = vec![[5.0, 5.0], [5.0, 15.0], [15.0, 15.0], [15.0, 5.0]];
        let square: Ring = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];
        let placed = Placed {
            by_hand: true,
            hole_at: vec![[10.0, 5.0], [3.0, 3.0]],
            hole_free: vec![vec![[5.0, 5.0], [5.0, 15.0]]],
            ..Placed::default()
        };
        let holed = [Region { outer: square.clone(), holes: vec![hole] }];
        let kept = placed.clone().cut_by(&holed);
        assert_eq!(kept.hole_at, vec![[10.0, 5.0]]);
        assert_eq!((kept.uncut_at, kept.uncut_free, kept.hole_free.len()), (1, 0, 1));
        let filled = [Region { outer: square, holes: Vec::new() }];
        let gone = placed.cut_by(&filled);
        assert!(gone.hole_at.is_empty() && gone.hole_free.is_empty());
        assert_eq!((gone.uncut_at, gone.uncut_free), (2, 1));
        // Counted by the cut, as a tab by hand.
        let (_, report) = run_placed(&filled, &params(true), &gone);
        assert_eq!((report.uncut_at, report.uncut_free, report.placed_lost), (2, 0, 0));
        assert_eq!(report.tabs, vec![0]);
    }

    /// A tab put on a hole (`hole_at`) stands on the hole's ring, across
    /// from where it was put, and is counted as a hole's, not the part's:
    /// by hand, the part's outline with none put on it has none, and is
    /// said. One far from every ring is lost. Worked out, the hole has no
    /// tabs, and a stretch kept free along it changes nothing. If this
    /// fails, a tab put on a hole is lost, lands on the outline, or a part
    /// held only in its hole is taken to be held.
    #[test]
    fn a_tab_put_on_a_hole_stands_on_its_ring() {
        let part = Region::with_holes(rect(0.0, 0.0, 60.0, 40.0), vec![rect_cw(20.0, 10.0, 40.0, 30.0)]);
        // The track round the hole runs 1.5 mm inside it.
        let (moves, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: true,
                hole_at: vec![[30.0, 10.0]],
                ..Placed::default()
            },
        );
        assert_eq!((report.tabs.clone(), report.hole_tabs), (vec![0], 1));
        assert_eq!(report.tabs_placed, [true]);
        assert_eq!((report.placed_lost, report.unplaced), (0, 1));
        let runs = lifted_runs(&moves, 3.2);
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert!(distance(middle_of(&runs[0]), [30.0, 11.5]) < 0.01, "{runs:?}");
        assert!((length_of(&runs[0]) - 7.0).abs() < 1e-6);
        // With one on the outline too: one each.
        let (moves, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: true,
                at: vec![[30.0, 0.0]],
                hole_at: vec![[40.0, 20.0]],
                ..Placed::default()
            },
        );
        assert_eq!((report.tabs.clone(), report.hole_tabs, report.unplaced), (vec![1], 1, 0));
        let runs = lifted_runs(&moves, 3.2);
        for q in [[30.0, -1.5], [38.5, 20.0]] {
            assert!(runs.iter().any(|r| distance(middle_of(r), q) < 0.01), "{q:?}: {runs:?}");
        }
        // Far from every ring: lost.
        let (_, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: true,
                at: vec![[30.0, 0.0]],
                hole_at: vec![[30.0, 20.0]],
                ..Placed::default()
            },
        );
        assert_eq!((report.placed_lost, report.hole_tabs), (1, 0));
        // Worked out: none on the hole, and keeping its edge free changes
        // nothing.
        let (even, before) = run(std::slice::from_ref(&part), &params(true));
        let (kept, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: false,
                hole_free: vec![line([20.0, 10.0], [40.0, 10.0])],
                ..Placed::default()
            },
        );
        assert_eq!(before.hole_tabs, 0);
        assert_eq!(kept, even);
        assert_eq!((report.free_lost, report.hole_tabs, report.kept_free), (0, 0, 0));
    }

    /// A tab put on a hole goes to the hole's ring where a part standing in
    /// the hole is as near, and to the part where it is nearer. If this
    /// fails, a tab put on the waste round an island lands on the island.
    #[test]
    fn a_tab_put_on_a_hole_goes_to_the_nearest_ring_the_holes_first() {
        // A frame, its hole 20 wide, and a square standing in the hole with
        // 6 mm between: the tracks run 1.5 mm from each.
        let frame = Region::with_holes(rect(0.0, 0.0, 60.0, 40.0), vec![rect_cw(20.0, 10.0, 40.0, 30.0)]);
        let island = Region::new(rect(26.0, 16.0, 34.0, 24.0));
        let parts = vec![vec![frame], vec![island]];
        for (q, hole, across) in [([30.0, 10.0], 1, [30.0, 11.5]), ([30.0, 15.0], 0, [30.0, 14.5])] {
            let mut path = PathBuilder::new(5.0);
            path.start_tool(1, 12000);
            let tracks: Vec<Vec<Region>> = parts.iter().map(|p| offset(p, 1.5)).collect();
            let placed = Placed {
                by_hand: true,
                hole_at: vec![q],
                ..Placed::default()
            };
            let report = follow_with(&mut path, &tracks, None, &params(true), &placed);
            assert_eq!(report.hole_tabs, hole, "{q:?}");
            assert_eq!(report.tabs.iter().sum::<usize>(), 1 - hole, "{q:?}");
            let middles: Vec<Point> = report.tabs_lifted.iter().map(|l| middle_of(l)).collect();
            assert!(middles.iter().any(|m| distance(*m, across) < 0.01), "{q:?}: {middles:?}");
        }
    }

    /// Tabs put on the second track of a part, and on a part after it, go
    /// to those, and are counted for their parts. If this fails, a tab put
    /// on one outline of a part is left on another, or on another part.
    #[test]
    fn tabs_put_on_a_later_track_and_a_later_part_stand_there() {
        let square = |x: f64| Region::new(rect(x, 0.0, x + 4.0, 4.0));
        let parts = vec![vec![square(0.0), square(10.0)], vec![square(20.0)]];
        let mut path = PathBuilder::new(5.0);
        path.start_tool(1, 12000);
        let placed = Placed {
            by_hand: true,
            at: vec![[22.0, 4.0], [12.0, 0.0]],
            ..Placed::default()
        };
        let report = follow_with(&mut path, &parts, None, &params(true), &placed);
        assert_eq!(report.tabs, [1, 1]);
        assert_eq!(report.tabs_placed, [true, true]);
        let middles: Vec<Point> = report.tabs_lifted.iter().map(|l| middle_of(l)).collect();
        for q in [[12.0, 0.0], [22.0, 4.0]] {
            assert!(middles.iter().any(|m| distance(*m, q) < 0.01), "{q:?}: {middles:?}");
        }
        let runs = lifted_runs(&path.finish(), 3.2);
        assert_eq!(runs.len(), 2, "{runs:?}");
    }

    /// The rules of the plan on a ring 100 mm round, three worked-out tabs
    /// 7 mm long centred at 16.7, 50 and 83.3. If this fails, a tab moved
    /// out of a stretch kept free lands on another, or tabs put by hand are
    /// more or fewer than those put.
    #[test]
    fn tabs_move_out_of_free_stretches_and_by_hand_are_only_those_put() {
        let tabs = Tabs {
            height: 1.0,
            width: 4.0,
            spacing: 40.0,
        };
        let close = |a: &[(f64, f64, bool)], b: &[(f64, f64, bool)]| {
            a.len() == b.len()
                && a.iter().zip(b).all(|(x, y)| (x.0 - y.0).abs() < 1e-9 && (x.1 - y.1).abs() < 1e-9 && x.2 == y.2)
        };
        let third = 100.0 / 6.0;
        let first = (third - 3.5, third + 3.5, false);
        let last = (5.0 * third - 3.5, 5.0 * third + 3.5, false);
        // Nothing kept free: the three worked out.
        let (got, _) = plan_tabs(100.0, 3.0, tabs, Ask::Even(&[]));
        assert!(close(&got, &[first, (46.5, 53.5, false), last]), "{got:?}");
        // Moved to just outside the nearer end; the ends are as near, the start's taken.
        let (got, crowded) = plan_tabs(100.0, 3.0, tabs, Ask::Even(&[(45.0, 55.0)]));
        assert!(!crowded);
        assert!(close(&got, &[first, (38.0, 45.0, false), last]), "{got:?}");
        // Nearer the far end.
        let (got, _) = plan_tabs(100.0, 3.0, tabs, Ask::Even(&[(48.0, 52.0)]));
        assert!(close(&got, &[first, (41.0, 48.0, false), last]), "{got:?}");
        let (got, _) = plan_tabs(100.0, 3.0, tabs, Ask::Even(&[(30.0, 49.0)]));
        assert!(close(&got, &[first, (49.0, 56.0, false), last]), "{got:?}");
        // Where it cannot stand, it goes.
        let (got, _) = plan_tabs(100.0, 3.0, tabs, Ask::Even(&[(40.0, 60.0), (30.0, 40.0)]));
        assert!(close(&got, &[first, last]), "{got:?}");
        // The whole ring kept free: none.
        let (got, crowded) = plan_tabs(100.0, 3.0, tabs, Ask::Even(&[(0.0, 100.0)]));
        assert!(got.is_empty() && !crowded);
        // By hand, three put are three, where they were put, and no
        // worked-out one beside them.
        let (got, _) = plan_tabs(100.0, 3.0, tabs, Ask::Hand(&[10.0, 30.0, 75.0]));
        assert!(close(&got, &[(6.5, 13.5, true), (26.5, 33.5, true), (71.5, 78.5, true)]), "{got:?}");
        // One across the ring's first station is one tab, starting before
        // its end.
        let (got, _) = plan_tabs(100.0, 3.0, tabs, Ask::Hand(&[1.0, 99.0]));
        assert!(close(&got, &[(95.5, 104.5, true)]), "{got:?}");
        // None put: none, and not crowded.
        let (got, crowded) = plan_tabs(100.0, 3.0, tabs, Ask::Hand(&[]));
        assert!(got.is_empty() && !crowded);
    }

    /// By hand, a part takes exactly the tabs put on it, and a stretch kept
    /// free is not used; worked out, a place put by hand is not used. If
    /// this fails, a part gets more tabs than were placed on it (the
    /// owner placed three and got five), or the two ways mix again.
    #[test]
    fn by_hand_the_tabs_put_are_all_and_worked_out_the_tabs_put_are_none() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        let (moves, before) = run(std::slice::from_ref(&part), &params(true));
        assert!(before.tabs[0] > 3, "{before:?}");
        let three = vec![[10.0, 0.0], [60.0, 20.0], [20.0, 40.0]];
        let all_round = line([0.0, 0.0], [60.0, 0.0]);
        let (by_hand, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: true,
                at: three.clone(),
                free: vec![all_round.clone()],
                ..Placed::default()
            },
        );
        assert_eq!(report.tabs, [3]);
        assert_eq!(report.tabs_placed, [true, true, true]);
        let runs = lifted_runs(&by_hand, 3.2);
        assert_eq!(runs.len(), 3, "{runs:?}");
        for q in [[10.0, -1.5], [61.5, 20.0], [20.0, 41.5]] {
            assert!(runs.iter().any(|r| distance(middle_of(r), q) < 0.01), "{q:?}: {runs:?}");
        }
        assert_eq!((report.placed_lost, report.free_lost, report.kept_free), (0, 0, 0));
        // Worked out, the places put by hand do nothing: the file is as
        // with nothing placed.
        let (even, report) = run_placed(
            std::slice::from_ref(&part),
            &params(true),
            &Placed {
                by_hand: false,
                at: three,
                ..Placed::default()
            },
        );
        assert_eq!(even, moves);
        assert_eq!(report.tabs, before.tabs);
        assert!(report.tabs_placed.iter().all(|p| !p));
        // By hand with none put: no tabs, and said so, also on an outline
        // too short for worked-out ones.
        for size in [60.0, 4.0] {
            let part = Region::new(rect(0.0, 0.0, size, size));
            let (moves, report) = run_placed(std::slice::from_ref(&part), &params(true), &Placed::by_hand(Vec::new()));
            assert_eq!(report.tabs, [0], "{size}");
            assert_eq!(report.unplaced, 1, "{size}");
            assert_eq!(report.short, [false], "{size}");
            assert!(lifted_runs(&moves, 3.2).is_empty(), "{size}");
        }
    }

    #[test]
    fn a_part_too_small_for_tabs_gets_none() {
        let (_, report) = run(&[Region::new(rect(0.0, 0.0, 4.0, 4.0))], &params(true));
        assert_eq!(report.tabs, [0]);
    }

    #[test]
    fn parts_the_tool_cannot_pass_between_are_refused() {
        let mut path = PathBuilder::new(5.0);
        let parts = [
            Region::new(rect(0.0, 0.0, 10.0, 10.0)),
            Region::new(rect(12.0, 0.0, 22.0, 10.0)),
        ];
        assert_eq!(
            profile(&mut path, &parts, &params(false)),
            Err(ProfileError::PartsTooClose)
        );
    }

    #[test]
    fn rapids_never_enter_uncut_material() {
        let (moves, _) = run(&[Region::new(star(0.0, 0.0, 20.0, 10.0))], &params(true));
        let mut lowest_cut: f64 = 0.0;
        for m in &moves {
            match m {
                Move::Feed { to, .. } => lowest_cut = lowest_cut.min(to[2]),
                Move::Rapid { to } => assert!(to[2] >= lowest_cut + PLUNGE_CLEARANCE - 1e-9),
                _ => {}
            }
        }
    }

    /// A contour's pass that takes what was left on the wall goes down the
    /// wall's whole height at once while that is at most a tenth of the
    /// tool, exactly a tenth within; above that, by the stepdown, and says
    /// so in its report. If this fails, a contour asked to leave much on its
    /// wall drives its tool the whole height of the wall into it at once.
    #[test]
    fn the_pass_along_the_wall_goes_down_at_once_only_while_it_is_light() {
        let part = Region::new(rect(0.0, 0.0, 30.0, 20.0));
        for (finish, expected, held) in [
            (0.3, vec![4.0], None),
            (0.4, (1..=8).map(|k| k as f64 * 0.5).collect::<Vec<f64>>(), Some(0.5)),
        ] {
            let p = ProfileParams {
                depth: 4.0,
                stepdown: 0.5,
                finish,
                ..params(false)
            };
            let (moves, report) = run(std::slice::from_ref(&part), &p);
            // Of the moves along the outline itself, not those further out.
            let mut depths: Vec<f64> = feeds(&moves)
                .iter()
                .filter(|q| (part.distance_to_boundary([q[0], q[1]]) - 1.5).abs() < 0.01)
                .map(|q| -q[2])
                .collect();
            depths.sort_by(f64::total_cmp);
            depths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            assert_eq!(depths.len(), expected.len(), "{finish}: {depths:?}");
            for (d, e) in depths.iter().zip(&expected) {
                assert!((d - e).abs() < 1e-9, "{finish}: {depths:?}");
            }
            assert_eq!(report.held, held);
        }
    }

    /// The depths of the moves along the outline itself of `part`, not those
    /// further out, and how deep each goes below the deepest before it, the
    /// material above `start` being gone.
    fn along_the_outline(moves: &[Move], part: &Region, radius: f64, start: f64) -> (Vec<f64>, f64) {
        let on: Vec<f64> = feeds(moves)
            .iter()
            .filter(|q| (part.distance_to_boundary([q[0], q[1]]) - radius).abs() < 0.01)
            .map(|q| -q[2])
            .collect();
        let (mut deepest, mut most) = (start, 0.0f64);
        for d in &on {
            most = most.max(d - deepest);
            deepest = deepest.max(*d);
        }
        let mut levels = on;
        levels.sort_by(f64::total_cmp);
        levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        (levels, most)
    }

    /// The held pass with a ramp, with tabs, and from a start depth: it
    /// keeps to its step going down and ends where the wall does, the tabs'
    /// top with tabs, below which the rest goes as it did. If this fails,
    /// the held pass goes down deeper than its step somewhere along the
    /// wall, or stops short of it.
    #[test]
    fn the_held_pass_keeps_to_its_step_with_a_ramp_tabs_and_a_start() {
        let part = Region::new(rect(0.0, 0.0, 60.0, 40.0));
        let base = ProfileParams {
            depth: 4.0,
            stepdown: 0.5,
            finish: 0.4,
            ..params(false)
        };
        let tabs = Tabs {
            height: 1.0,
            width: 4.0,
            spacing: 40.0,
        };
        for (p, levels) in [
            (ProfileParams { ramp: 0.05, ..base }, None),
            (ProfileParams { tabs: Some(tabs), ..base }, Some((1..=8).map(|k| k as f64 * 0.5).collect::<Vec<f64>>())),
            (ProfileParams { start: 1.0, ..base }, Some((3..=8).map(|k| k as f64 * 0.5).collect())),
        ] {
            let (moves, report) = run(std::slice::from_ref(&part), &p);
            let (got, most) = along_the_outline(&moves, &part, 1.5, p.start);
            assert_eq!(report.held, Some(0.5), "{p:?}");
            // No lap deeper than the step, and down to the depth.
            assert!(most <= 0.5 + 1e-9, "{p:?}: {most}");
            assert!((got.last().unwrap() - 4.0).abs() < 1e-9, "{p:?}: {got:?}");
            if let Some(levels) = levels {
                assert_eq!(got.len(), levels.len(), "{p:?}: {got:?}");
                assert!(got.iter().zip(&levels).all(|(a, b)| (a - b).abs() < 1e-9), "{p:?}: {got:?}");
            }
        }
        // With tabs and a light allowance: the wall in one pass down to the
        // tabs' top, then the rest a stepdown at a time, as before.
        let (moves, report) = run(std::slice::from_ref(&part), &ProfileParams { tabs: Some(tabs), finish: 0.3, ..base });
        assert_eq!(report.held, None);
        let (got, _) = along_the_outline(&moves, &part, 1.5, 0.0);
        assert_eq!(got, [3.0, 3.5, 4.0]);
    }

    /// A stepdown wider than the tool with an allowance over a tenth: the
    /// wall pass, which took the whole wall at once, goes down by the tool's
    /// width, and says so; one that takes one pass either way says nothing.
    /// If this fails, a contour is told it is held where nothing changed, or
    /// not told where it was.
    #[test]
    fn the_wall_pass_is_said_to_be_held_only_where_it_takes_more_passes() {
        let part = Region::new(rect(0.0, 0.0, 30.0, 20.0));
        let (moves, report) = run(
            std::slice::from_ref(&part),
            &ProfileParams {
                depth: 4.0,
                stepdown: 4.0,
                finish: 0.4,
                ..params(false)
            },
        );
        assert_eq!(report.held, Some(3.0));
        assert_eq!(along_the_outline(&moves, &part, 1.5, 0.0).0, [2.0, 4.0]);
        // A 0.8 mm tool at 0.1, 0.4 deep with a stepdown of 0.5: one pass.
        let (_, report) = run(
            std::slice::from_ref(&part),
            &ProfileParams {
                tool_diameter: 0.8,
                depth: 0.4,
                stepdown: 0.5,
                finish: 0.1,
                ..params(false)
            },
        );
        assert_eq!(report.held, None);
    }
}
