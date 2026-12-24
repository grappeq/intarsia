//! Steps that are no pockets with straight walls, at 90 and at 270: a round
//! pocket, a contour that leaves tabs and a drilled hole. Each is cut where
//! the list turned by hand has it, cell for cell, and the drill goes down in
//! the file at places worked out here by hand.

use super::run::{held_to_hand, turned_bar, BACK, FRONT};
use super::*;
use crate::build::{build, Built, Part};
use crate::gcode::interpret_on_axis;
use crate::geom::fixtures::circle;
use crate::project::{DrillDepth, Side};
use crate::timeline::Timeline;

/// The bar with the back's shape and the front's round, `r` in radius about
/// these places of their pages, cut by `back` at 90 and by `front` at 270.
fn round(r: f64, [back_at, front_at]: [[f64; 2]; 2], back: Step, front: Step) -> Project {
    let mut p = turned_bar(vec![to("t90", 90.0), back, to("t270", 270.0), front]);
    for region in &mut p.design.as_mut().unwrap().regions {
        match region.id {
            BACK => region.outer = circle(back_at[0], back_at[1], r, 64),
            FRONT => region.outer = circle(front_at[0], front_at[1], r, 64),
            _ => {}
        }
    }
    p
}

fn file_of(t: &Timeline) -> &Built {
    t.files[0].built.as_ref().unwrap()
}

#[test]
fn a_round_pocket_on_a_side_is_where_the_list_by_hand_has_it() {
    let p = round(4.5, [[31.0, 7.0], [12.0, 9.5]], pocket("back", BACK, 7.0), pocket("front", FRONT, 5.0));
    let (_, t) = held_to_hand(p);
    let gcode = &file_of(&t).gcode;
    let (at_90, at_270) = gcode.split_at(gcode.find("G0 A270.000").unwrap());
    for side in [at_90, at_270] {
        assert!(side.lines().any(|l| l.starts_with("G2 ") || l.starts_with("G3 ")), "{side}");
    }
}

#[test]
fn a_contour_with_tabs_on_a_side_is_where_the_list_by_hand_has_it() {
    let around = |id: &str, region: u32, depth: f64| {
        let task = Task::Contour {
            tabs: true,
            tabs_by: Default::default(),
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            side: Side::Outside,
            depth: Some(depth),
            start_depth: 0.0,
            tool_id: Some("t-endmill".into()),
        };
        step(id, vec![region], task)
    };
    let mut p = turned_bar(vec![to("t90", 90.0), around("back", BACK, 6.0), to("t270", 270.0), around("front", FRONT, 4.0)]);
    // Round the front's shape, from 6 along the bar, the tool comes to 2.7 of
    // its end: 2 mm off the jaws only where they hold less than that.
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.5), ..Bar::default() });
    let (p, t) = held_to_hand(p);
    for id in ["back", "front"] {
        assert!(!build(&p, id, Part::Pocket).unwrap().tabs.is_empty(), "{id}");
    }
    assert!(!file_of(&t).tabs.is_empty());
}

/// The hole into the back at 31 along the bar and 6 up its page, 7 deep; the
/// one into the front at 12.5 and 9, 9 deep. X0 is 44 before the jaws' face
/// and 2 mm of the bar are in them, so 42 before the bar's end; the axis is
/// 16.02 / 2 = 8.01 up either page, and 44.03 / 2 = 22.015 under either face.
#[test]
fn a_hole_drilled_on_a_side_is_where_the_list_by_hand_has_it() {
    let drill = |id: &str, region: u32, depth: f64| {
        let task = Task::Drill { depth: Some(depth), depth_of: DrillDepth::Point, start_depth: 0.0, pause: 0, tool_id: Some("t-drill".into()) };
        step(id, vec![region], task)
    };
    let mut p = round(1.5, [[31.0, 6.0], [12.5, 9.0]], drill("back", BACK, 7.0), drill("front", FRONT, 9.0));
    p.tools.push(crate::build::tests::drill_project(None, 0.0).tools.pop().unwrap());
    let (p, t) = held_to_hand(p);
    let whole = interpret_on_axis(&file_of(&t).gcode, [0.0; 3], super::run::UP).unwrap();
    let (at_90, at_270) = whole.segments.split_at(whole.turns[1].before);
    for (id, joined, at) in [("back", at_90, [73.0, -2.01, 15.015]), ("front", at_270, [54.5, 0.99, 13.015])] {
        let own = interpret_on_axis(&build(&p, id, Part::Pocket).unwrap().gcode, [0.0; 3], super::run::UP).unwrap();
        for segments in [joined, &own.segments[..]] {
            let down: Vec<_> = segments.iter().filter(|s| !s.rapid).collect();
            assert!(!down.is_empty(), "{id}");
            for s in &down {
                assert!((s.to[0] - at[0]).abs() < 1e-6 && (s.to[1] - at[1]).abs() < 1e-6, "{id}: {s:?}");
            }
            let deepest = down.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
            assert!((deepest - at[2]).abs() < 1e-6, "{id}: {deepest}");
        }
    }
}
