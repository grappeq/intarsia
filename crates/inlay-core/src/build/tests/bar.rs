//! The builders with the stock held as a bar on the 4th axis: what they say
//! before a run, and the height the file is told it travels at.

use super::super::frames::OnAxis;
use super::golden::contour_task;
use super::*;
use crate::axis::{Bar, Held, InFile, INTO_AIR, SPOILBOARD};
use crate::project::FacingStop;
use crate::turn::tests::{pocket, step};
use crate::turn::{as_it_lies, FileSide, Turn};

/// `p` with its stock a bar on the axis, 2 mm of it in the chuck, and every bit
/// 60 long, so that how far it sticks out is always said.
fn on_axis(mut p: Project) -> Project {
    p.base.held = Held::Axis(Bar { in_chuck: Some(2.0), ..Bar::default() });
    p.machine.axis = Some(crate::axis::tests::typed());
    (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (Some(3.0), Some(20.0), Some(3.0));
    p.machine.min_grip = Some(10.0);
    p.tools.iter_mut().for_each(|tool| tool.length = Some(60.0));
    p
}

/// Every kind of step that goes through the stock asks for a spoilboard on
/// the bed. On the axis each says once, in its place, that it comes out into
/// air, alone or joined, and all else it says before a run it says there too.
#[test]
fn a_cut_through_a_bar_says_it_comes_out_into_air_and_asks_for_no_spoilboard() {
    let mut pocketed = op_project(pocket("j", 0, 8.2).task);
    pocketed.base.thickness = 8.0;
    let mut to_the_bottom = op_project(pocket("j", 0, 8.0).task);
    to_the_bottom.base.thickness = 8.0;
    let mut around = op_project(contour_task(Side::Outside, None, 0.0, false, "t-endmill"));
    around.base.thickness = 8.0;
    // Round a shape from 5 along the bar the tool would come within the 2 mm
    // kept off the jaws.
    around.design.as_mut().unwrap().regions[0].outer = vec![[9.0, 5.0], [35.0, 5.0], [35.0, 25.0], [9.0, 25.0]];
    let mut milled = drill_project(None, 0.0);
    if let Task::Drill { tool_id, .. } = &mut milled.steps[0].task {
        *tool_id = Some("t-endmill".into());
    }
    for region in &mut milled.design.as_mut().unwrap().regions {
        if region.id >= 10 {
            region.outer = drawn_circle(region.id, region.outer[0], 3.175).outer;
        }
    }
    let of_a_model = with_holes_and_edges(vec![tied_drilling("j", vec![12], "t-drill")]);
    for (what, mut bed) in [
        ("pocket", pocketed),
        ("pocket to the bottom", to_the_bottom),
        ("contour", around),
        ("drill", drill_project(None, 0.0)),
        ("end mill plunged", milled),
        ("thread", thread_project(None, Hand::Right)),
        ("drill of a model's hole", of_a_model),
    ] {
        // How far the bits stick out is not the same: on the axis the holder
        // keeps off the chuck too, and how long they are is known.
        bed.machine.holder_diameter = Some(3.0);
        let axis = on_axis(bed.clone());
        let said = |p: &Project| build(p, "j", Part::Pocket).unwrap_or_else(|e| panic!("{what}: {e:?}")).before;
        let (on_bed, on_the_axis) = (said(&bed), said(&axis));
        assert_eq!(on_bed.iter().filter(|line| line.starts_with(SPOILBOARD)).count(), 1, "{what}: {on_bed:?}");
        let stick_out = |line: &&String| line.contains(" must stick out ");
        assert!(!on_bed.iter().any(|line| line == INTO_AIR), "{what}: {on_bed:?}");
        let into_air = INTO_AIR.to_string();
        let rest: Vec<&String> = on_bed.iter().filter(|line| !stick_out(line)).map(|line| if line.starts_with(SPOILBOARD) { &into_air } else { line }).collect();
        assert_eq!(on_the_axis[..7], crate::axis::BEFORE_RUN, "{what}");
        assert_eq!(on_the_axis[7..].iter().filter(|line| !stick_out(line)).collect::<Vec<_>>(), rest, "{what}");
        assert_eq!(on_the_axis.iter().filter(stick_out).count(), 1, "{what}: {on_the_axis:?}");
        let joined = build_combined(&axis, &["j".to_string()]).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert!(!joined.before.iter().chain(&on_the_axis).any(|line| line.contains("spoilboard")), "{what}: {:?}", joined.before);
        assert_eq!(joined.before.iter().filter(|line| line.ends_with(INTO_AIR)).count(), 1, "{what}: {:?}", joined.before);
    }
}

/// A step that stays inside the bar says neither, on the bed or on the axis.
#[test]
fn a_cut_that_stays_inside_the_bar_says_nothing_of_what_is_under_it() {
    let mut pocketed = op_project(pocket("j", 0, 7.9).task);
    pocketed.base.thickness = 8.0;
    let mut around = op_project(contour_task(Side::Inside, Some(5.0), 0.0, false, "t-endmill"));
    around.base.thickness = 8.0;
    for (what, bed) in [("pocket", pocketed), ("contour", around), ("drill", drill_project(Some(5.0), 0.0))] {
        for p in [on_axis(bed.clone()), bed] {
            let built = build(&p, "j", Part::Pocket).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert!(!built.before.iter().any(|line| line == INTO_AIR || line.starts_with(SPOILBOARD)), "{what}: {:?}", built.before);
        }
    }
}

/// A facing of material that stands 12.5 above the surface travels 12.5
/// higher than the bar's 25.397, 5 over half its diagonal: a file that joins
/// it to others turns the bar at 37.897 every time but the first, made at the
/// back, and the reader takes no turn lower.
#[test]
fn a_facing_above_the_surface_turns_the_bar_at_the_height_it_travels_at() {
    let face = Task::Facing {
        above: 12.5,
        above_auto: false,
        depth: 0.5,
        start_depth: 0.0,
        margin: 0.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        tool_id: Some("t-endmill".into()),
    };
    let to = |id: &str, degrees: f64| step(id, Vec::new(), Task::Turn(Turn::to(degrees).unwrap()));
    let mut p = project();
    p.base.thickness = 8.0;
    p.steps = vec![pocket("top", 1, 2.0), to("t180", 180.0), step("face", vec![1], face), pocket("under", 1, 3.0), to("t0", 0.0), pocket("deeper", 1, 4.0)];
    let p = on_axis(p);
    p.validate().unwrap();
    assert_eq!(InFile::of(&p).unwrap().unwrap().travel(5.0), 25.397);
    // The highest the file goes, which is where it crosses over the bar.
    let highest = |built: &Built| {
        let read = crate::gcode::interpret_on_axis(&built.gcode, [0.0; 3], 37.897).unwrap();
        read.segments.iter().map(|s| s.to[2]).fold(0.0, f64::max)
    };
    let own = build(&p, "face", Part::Pocket).unwrap();
    assert!(own.gcode.contains(" M3\nG0 A180.000\nG0 X"), "{}", own.gcode);
    assert_eq!(highest(&own), 37.897);

    // What it is read back with takes a turn there, and none a micrometre lower.
    let lying = as_it_lies(&p, 2);
    let on = OnAxis::of(&lying, &p.steps[2], &FileSide::of(&p, 2)).unwrap().unwrap();
    let frames = on.frames(&own.program.moves);
    assert_eq!(frames.read(&own.gcode, frames.first()).unwrap(), own.interpreted);
    let then = |z: &str| own.gcode.replacen("G0 Z37.897\nM5\n", &format!("G0 Z37.897\nG0 Z{z}\nG0 A0.000\nG0 Z37.897\nM5\n"), 1);
    assert_eq!(frames.read(&then("37.897"), frames.first()).unwrap().turns.len(), 2);
    let lower = then("37.896");
    let why = frames.read(&lower, frames.first()).unwrap_err();
    assert!(why[0].contains("below the height of travel, Z37.897"), "{why:?}");

    let t = crate::timeline::timeline(&p).unwrap();
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()));
    let file = t.files[0].built.as_ref().unwrap();
    // The last height said before each turn: the machine's own, for the one
    // after the change of tool, and the rise at the end of the step before.
    let lines: Vec<&str> = file.gcode.lines().collect();
    let turns: Vec<usize> = (0..lines.len()).filter(|&k| lines[k].starts_with("G0 A")).collect();
    assert_eq!(turns.iter().map(|&k| lines[k]).collect::<Vec<_>>(), ["G0 A0.000", "G0 A180.000", "G0 A0.000"]);
    for (k, z) in turns.into_iter().zip(["G53 G0 Z-3.000", "G0 Z37.897", "G0 Z37.897"]) {
        assert_eq!(*lines[..k].iter().rev().find(|l| l.contains(" Z")).unwrap(), z);
    }
    assert_eq!(highest(file), 37.897);
    assert_eq!(file.gcode, crate::timeline::timeline(&p).unwrap().files[0].built.as_ref().unwrap().gcode);
}
