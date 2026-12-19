//! Where the files after a turn cut, read from their G-code: every place the
//! image of the same step's before the turn (`w - x`, `h - y`), contours
//! running the same way round, and a step before the turn as it is without
//! it.

use super::builds::{turnings, way_round};
use super::*;
use crate::build::{build, Built, Part};
use crate::geom::{point_segment_distance, Point};
use crate::project::{DesignRegion, TabsBy};

/// How far apart two places of two files may be and still be one, mm: the
/// files' thousandths, and arcs written as chords from other ends.
const ONE_PLACE: f64 = 0.01;

/// The drilling project's board, 60 by 40 and 8 thick, with its tools, its
/// three circles 10, 11 and 12, a rectangle with a square hole in it, 20,
/// and an open line, 21: with `steps`.
fn plate(steps: Vec<crate::project::Step>) -> Project {
    let mut p = crate::build::tests::drill_project(None, 0.0);
    let design = p.design.as_mut().unwrap();
    design.regions.push(DesignRegion {
        id: 20,
        outer: vec![[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]],
        holes: vec![vec![[15.0, 10.0], [15.0, 20.0], [25.0, 20.0], [25.0, 10.0]]],
        ..design.regions[0].clone()
    });
    design.regions.push(DesignRegion {
        id: 21,
        open: true,
        outer: vec![[8.0, 30.0], [20.0, 36.0], [30.0, 32.0]],
        ..design.regions[0].clone()
    });
    p.steps = steps;
    p
}

/// A contour outside the rectangle and the L with two tabs on each put by
/// hand, or with tabs by spacing.
fn tabbed(by: TabsBy) -> crate::project::Step {
    let at = |shape: u32, at: f64| TabAt { shape, ring: 0, at };
    let mut c = contour("c", 0, vec![at(0, 0.3), at(0, 2.6), at(1, 1.5), at(1, 4.2)]);
    c.region_ids = vec![0, 1];
    if let Task::Contour { tabs_by, tabs_at, .. } = &mut c.task {
        *tabs_by = by;
        if by == TabsBy::Spacing {
            tabs_at.clear();
        }
    }
    c
}

/// The steps tried, each with whether it goes round its shapes, and the way
/// round a cut climbs.
fn steps() -> Vec<(crate::project::Step, bool)> {
    let drill = step(
        "drill",
        vec![10, 11, 12],
        Task::Drill {
            depth: Some(4.0),
            depth_of: Default::default(),
            start_depth: 0.0,
            pause: 0,
            tool_id: Some("t-drill".into()),
        },
    );
    let mut line = contour("line", 21, Vec::new());
    if let Task::Contour { side, depth, tool_id, .. } = &mut line.task {
        (*side, *depth, *tool_id) = (crate::project::Side::On, Some(0.5), Some("t-vbit".into()));
    }
    let chamfer = step(
        "chamfer",
        vec![1],
        Task::Chamfer {
            side: crate::project::Side::Outside,
            width: 1.0,
            start_depth: 0.0,
            tip_clearance: crate::project::DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-vbit".into()),
        },
    );
    let mut inside = contour("inside", 1, Vec::new());
    if let Task::Contour { side, .. } = &mut inside.task {
        *side = crate::project::Side::Inside;
    }
    vec![
        (tabbed(TabsBy::Hand), true),
        (drill, false),
        (line, false),
        (chamfer, true),
        (pocket("island", 20, 2.0), false),
        (inside, true),
    ]
}

/// The cutting moves of a file that keep one height and go somewhere: the
/// height, and where from and to.
fn level_moves(built: &Built) -> Vec<(f64, Point, Point)> {
    built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid && (s.from[2] - s.to[2]).abs() < 1e-6)
        .filter(|s| (s.from[0] - s.to[0]).hypot(s.from[1] - s.to[1]) > 1e-9)
        .map(|s| (s.to[2], [s.from[0], s.from[1]], [s.to[0], s.to[1]]))
        .collect()
}

/// Each end of a level move of `a` lies on a level move of `b` at its
/// height, `b`'s places taken by `to`.
fn lies_on(a: &[(f64, Point, Point)], b: &[(f64, Point, Point)], to: impl Fn(Point) -> Point) -> Result<(), String> {
    let b: Vec<(f64, Point, Point)> = b.iter().map(|&(z, p, q)| (z, to(p), to(q))).collect();
    for &(z, p, q) in a {
        for end in [p, q] {
            let off = b
                .iter()
                .filter(|m| (m.0 - z).abs() < 1e-6)
                .map(|m| point_segment_distance(end, m.1, m.2))
                .fold(f64::INFINITY, f64::min);
            if off > ONE_PLACE {
                return Err(format!("{end:?} at Z{z} is {off} mm from every move at that height"));
            }
        }
    }
    Ok(())
}

/// What `after` cuts at each height is what `before` cuts there, each place
/// taken through `lie` of a stock `w` by `h`; and the tabs stand where
/// `before`'s stand, lifted over in the G-code.
fn same_cut(before: &Built, after: &Built, lie: Lie, (w, h): (f64, f64)) -> Result<(), String> {
    let deepest = |built: &Built| built.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    if (deepest(before) - deepest(after)).abs() > 1e-6 {
        return Err(format!("down to Z{} against Z{}", deepest(after), deepest(before)));
    }
    let (a, b) = (level_moves(after), level_moves(before));
    if a.is_empty() != b.is_empty() {
        return Err("only one of them has moves at one height".into());
    }
    if !a.is_empty() {
        lies_on(&a, &b, |p| lie.plan_point(p, w, h)).map_err(|e| format!("after: {e}"))?;
        lies_on(&b, &a, |p| lie.plan_point(p, w, h)).map_err(|e| format!("before: {e}"))?;
    } else {
        // Holes, which go straight down: the same, each where the lie puts it.
        let holes = |built: &Built, to: &dyn Fn(Point) -> Point| -> Vec<Point> {
            let mut out: Vec<Point> = built.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| to([s.to[0], s.to[1]])).collect();
            out.sort_by(|p, q| p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1])));
            out.dedup_by(|p, q| (p[0] - q[0]).hypot(p[1] - q[1]) < ONE_PLACE);
            out
        };
        let (got, want) = (holes(after, &|p| p), holes(before, &|p| lie.plan_point(p, w, h)));
        let apart = got.len() != want.len() || got.iter().zip(&want).any(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]) > ONE_PLACE);
        if want.is_empty() || apart {
            return Err(format!("holes {got:?} against {want:?}"));
        }
    }
    // The tabs: where before's stand, after's stand, and the tool goes no
    // deeper there than over a tab.
    if before.tabs.len() != after.tabs.len() {
        return Err(format!("{} tabs against {}", after.tabs.len(), before.tabs.len()));
    }
    let lowest_at = |built: &Built, q: Point| {
        level_moves(built)
            .iter()
            .filter(|(_, p, r)| point_segment_distance(q, *p, *r) < 0.05)
            .map(|m| m.0)
            .fold(f64::INFINITY, f64::min)
    };
    for tab in &before.tabs {
        let q = lie.plan_point(tab.at, w, h);
        if !after.tabs.iter().any(|t| (t.at[0] - q[0]).hypot(t.at[1] - q[1]) < ONE_PLACE) {
            return Err(format!("no tab at {q:?}: {:?}", after.tabs.iter().map(|t| t.at).collect::<Vec<_>>()));
        }
        let (over, bottom) = (lowest_at(after, q), deepest(after));
        if over < bottom + 0.1 {
            return Err(format!("the tab at {q:?} is cut down to Z{over}"));
        }
    }
    Ok(())
}

/// Every step tried, after a turn about Y, about X, and about X then Y,
/// cuts at each height where the same step before the turn cuts, every
/// place taken where the lie puts it: the drill's holes, an open line, a
/// chamfer, a pocket round an island, a contour inside the L and one outside
/// with tabs put by hand. A contour runs the same way round as before. And
/// before a turn the file is the one without it, byte for byte, but for its
/// side, in its name and in one line of its header.
#[test]
fn every_step_after_a_turn_cuts_the_image_of_what_it_cuts_before_it() {
    for (cut, round) in steps() {
        let id = cut.id.clone();
        let before = build(&plate(vec![cut.clone()]), &id, Part::Pocket).unwrap();
        let ahead = build(&plate(vec![cut.clone(), turn("later", Axis::X)]), &id, Part::Pocket).unwrap();
        assert_eq!(without_side_one(&ahead.gcode), before.gcode, "{id}");
        assert_eq!(ahead.file_name, before.file_name.replace("-01-", "-01-side-1-"), "{id}");
        for (turns, flips) in turnings() {
            let mut steps = turns.clone();
            steps.push(cut.clone());
            let p = plate(steps);
            let after = build(&p, &id, Part::Pocket).unwrap();
            let lie = lies(&p)[p.steps.len() - 1];
            if let Err(why) = same_cut(&before, &after, lie, (60.0, 40.0)) {
                panic!("{id} {flips:?}: {why}");
            }
            if round {
                let (was, now) = (way_round(&before), way_round(&after));
                assert!(was.abs() > 1.0 && was.signum() == now.signum(), "{id} {flips:?}: {was} {now}");
            }
        }
    }
}

/// A drawing mirrored by its own setting, and one scaled onto the stock, is
/// cut after a turn where the same step cuts it before the turn, about the
/// stock as large as the drawing is placed, and a contour of it runs the same
/// way round, also after a turn about X then about Y.
#[test]
fn a_mirrored_or_scaled_drawing_after_a_turn_is_cut_at_its_place_and_climbs() {
    let mut inside = contour("inside", 1, Vec::new());
    if let Task::Contour { side, .. } = &mut inside.task {
        *side = crate::project::Side::Inside;
    }
    for (mirror, scale) in [(true, 1.0), (false, 1.5), (true, 1.5)] {
        for (cut, round) in [(tabbed(TabsBy::Hand), true), (pocket("island", 20, 2.0), false), (inside.clone(), true)] {
            let id = cut.id.clone();
            let placed = |steps: Vec<crate::project::Step>| {
                let mut p = plate(steps);
                let design = p.design.as_mut().unwrap();
                (design.mirror, design.scale) = (mirror, scale);
                p
            };
            let before = build(&placed(vec![cut.clone()]), &id, Part::Pocket).unwrap();
            for (turns, flips) in turnings() {
                let mut steps = turns.clone();
                steps.push(cut.clone());
                let p = placed(steps);
                let after = build(&p, &id, Part::Pocket).unwrap();
                let lie = lies(&p)[p.steps.len() - 1];
                if let Err(why) = same_cut(&before, &after, lie, (60.0 * scale, 40.0 * scale)) {
                    panic!("{id} mirrored {mirror} scaled {scale} {flips:?}: {why}");
                }
                if round {
                    let (was, now) = (way_round(&before), way_round(&after));
                    assert!(was.abs() > 1.0 && was.signum() == now.signum(), "{id} {mirror} {scale} {flips:?}: {was} {now}");
                }
            }
        }
    }
}
