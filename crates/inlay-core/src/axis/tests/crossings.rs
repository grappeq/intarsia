//! The moves of a file over the bar to the back and out from it, held against
//! what holds the bar as every other move is: at the height of travel, over the
//! axis, whatever Y the file has the tool at. What is asked of one alone, with
//! no other move beside it, and of those of a file of several sides.

use super::holder::{bit, one};
use super::places::{bar_size, from_x, name, pocketed, up_to_x, SIDES};
use super::run::{all_round, turned_bar, BACK, DRAWN, UNDER, UP};
use super::*;
use crate::build::{build, join_at, kept_off, Part};
use crate::gcode::{interpret_on_axis, Crossing, Interpreted, Segment};
use crate::stick_out::OnAxis;
use crate::timeline::timeline;
use crate::toolpath::ProgramTool;
use crate::turn::tests::edges::SIZE;

/// The least and the most the first bit of `p` may stick out in a file whose
/// one move is over the bar, `size` large as it lies, at `x` along it and at
/// `travel` over the axis; or why there is no such file. It is asked as every
/// file is.
pub(super) fn crossed_at(p: &Project, size: [f64; 3], x: f64, travel: f64) -> Result<(Option<f64>, Option<f64>), Vec<String>> {
    let places = Places::of(p, size).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let crossings = vec![Crossing { x, z: travel - size[2] / 2.0, tool: 1, line: 3 }];
    let read = Interpreted { crossings, ..Interpreted::default() };
    let (list, _) = kept_off(&mut "G90\n".to_string(), &read, &tools, &p.machine, false, Some(&places))?;
    Ok((list[0].least, list[0].most))
}

/// The housing over a tailstock 48 from the axis is to be 50 over it. It is 4
/// over the collet, which is what the bit sticks out over the tip, and
/// that is at 28.427. So the bit is to stick out 17.573: a bit of no known
/// length is said to, and one that has less to give than that is refused.
#[test]
fn a_housing_too_low_over_a_tailstock_is_refused_or_asks_a_longer_bit() {
    let mut p = pocketed(90.0, BACK, from_x(30.0), true);
    over_the_bit(&mut p, 3.0, 4.0, 40.0);
    p.machine.axis.as_mut().unwrap().tailstock_diameter = Some(2.0 * 48.0);
    p.machine.min_grip = Some(10.0);
    let mut at = |length: Option<f64>| {
        (p.tools[0].flute_length, p.tools[0].length) = (None, length);
        crossed_at(&p, bar_size(&p), bar_size(&p)[0] - 10.0, UP).map_err(|why| why.concat().replace(&name(&p), "it"))
    };
    assert_eq!(at(None), Ok((Some(17.58), None)));
    assert_eq!(at(Some(27.6)), Ok((Some(17.58), Some(17.6))));
    let line = |what: &str, long: f64| format!("The housing over it would {what} the tailstock: the bit must stick out at least 17.6 mm, but it is {long} mm long and the collet grips at least 10 mm.");
    assert_eq!(at(Some(27.0)), Err(line("pass nearer than the 2 mm kept off", 27.0)));
    assert_eq!(at(Some(25.0)), Err(line("hit", 25.0)));
}

/// No Y the tool may be at between its cut and the back asks more than the one
/// that is asked, over the axis: of a round housing and of one with straight
/// sides, over a chuck, a second one and a tailstock, near and far.
#[test]
fn over_the_axis_a_crossing_asks_the_most() {
    let mut asks = 0;
    for tailstock in [false, true] {
        for typed in [[Some(40.0), None, None], [None, Some(25.0), Some(31.0)], [None, None, None]] {
            let mut p = pocketed(90.0, BACK, from_x(30.0), tailstock);
            if !tailstock {
                p = super::second_chuck::in_second(p, 9.0);
            }
            over_the_bit(&mut p, 3.0, 2.0, 40.0);
            p.tools[0].flute_length = None;
            let axis = p.machine.axis.as_mut().unwrap();
            (axis.chuck_diameter, axis.far_chuck_diameter, axis.tailstock_diameter) = (Some(96.0), Some(83.0), Some(90.0));
            let p = super::housing_sides::typed(p, typed);
            let places = Places::of(&p, bar_size(&p)).unwrap().unwrap();
            let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
            let least = |moves: &[Segment]| {
                let mut on = OnAxis::of(&places);
                on.keep_off(&places, moves, &tools, &p.machine).unwrap();
                crate::stick_out::asked_on_axis(&p.machine, &tools[0], None, &on).0.least.unwrap_or(0.0)
            };
            for x in [17.0, 26.5, 33.0, 41.0, 48.0] {
                let z = UP - SIZE[2] / 2.0;
                let asked = least(&places.crossed(&[Crossing { x, z, tool: 1, line: 1 }]));
                asks += usize::from(asked > 10.0);
                for y in [-60.0, -7.0, 0.0, 13.0, 22.0, 23.5, 44.0, 71.0] {
                    let way = Segment { from: [x, y, z], to: [x, 160.0, z], rapid: true, feed: 0.0, tool: 1, rpm: 0, line: 1, turns: None };
                    assert!(least(&[way]) <= asked + 1e-9, "{tailstock} {typed:?} {x} {y}");
                }
            }
        }
    }
    assert!(asks > 10, "{asks}");
}

/// In the list's file each crossing is read in the frame of the part its line
/// is in, and is at one height over the axis on every side of a bar that is no
/// square. A step that travels lower than the highest comes out and goes back
/// at the highest all the same, and the file is the same twice.
#[test]
fn every_crossing_of_a_joined_file_is_at_its_one_height_over_the_axis() {
    let mut p = turned_bar(all_round());
    p.tools.push(crate::tools::Tool { id: "t-small".into(), name: "Small".into(), diameter: 2.0, ..p.tools[0].clone() });
    for step in &mut p.steps {
        if step.region_ids == [BACK] {
            let Task::Pocket { clearing_tool_ids, .. } = &mut step.task else { panic!() };
            *clearing_tool_ids = vec!["t-small".into()];
            step.setup = Some(crate::project::Setup { safe_height: 11.5, ..Default::default() });
        }
    }
    let t = timeline(&p).unwrap();
    let built = t.files[0].built.as_ref().unwrap_or_else(|| panic!("{:?}", t.files[0].errors));
    let high = 34.927;
    assert_eq!(super::back_first::goes_back(&p, built).unwrap(), built.interpreted.tool_changes.len() + 1);
    let raw = interpret_on_axis(&built.gcode, [0.0; 3], high).unwrap();
    assert_eq!(raw.crossings.len(), 2 * raw.tool_changes.len());
    assert!(raw.crossings.len() > 4 && raw.crossings.iter().all(|c| c.z == high));
    // Half as high as the bar lies under each: 16.02 flat and 44.03 on edge.
    let halves: Vec<f64> = built.interpreted.crossings.iter().map(|c| ((high - c.z) * 1000.0).round() / 1000.0).collect();
    assert!(halves.contains(&8.01) && halves.contains(&22.015), "{halves:?}");
    for c in &built.interpreted.crossings {
        // As the moves beside it are read.
        let beside = built.interpreted.segments.iter().filter(|s| s.line.abs_diff(c.line) == 1 && s.tool == c.tool);
        for s in beside {
            assert!([s.from, s.to].iter().any(|at| at[0] == c.x && at[2] == c.z), "{c:?} {s:?}");
        }
    }
    assert_eq!(built.gcode, timeline(&p).unwrap().files[0].built.as_ref().unwrap().gcode);
}

/// A step's own file over each side: what is asked of its crossings is within
/// what the file says of its bit.
#[test]
fn a_steps_file_says_no_less_than_its_crossings_ask() {
    for (degrees, region) in SIDES {
        let mut p = pocketed(degrees, region, from_x(20.0), true);
        (p.tools[0].flute_length, p.tools[0].length) = (None, None);
        over_the_bit(&mut p, 3.0, 2.0, 40.0);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.tailstock_diameter) = (Some(90.0), Some(84.0));
        let size = super::places::as_it_lies(&p);
        let built = build(&p, "cut", Part::Pocket).unwrap();
        let (least, most, _) = one(&built.stick_out);
        assert_eq!(most, None);
        assert_eq!(built.interpreted.crossings.len(), 2);
        for c in &built.interpreted.crossings {
            let (asks, _) = crossed_at(&p, size, c.x, c.z + size[2] / 2.0).unwrap();
            assert!(asks.unwrap() > 0.0 && asks <= least, "{degrees}: {asks:?} {least:?}");
        }
    }
}

/// The bar turned to `degrees` with a pocket wholly beside it, 73 to 83 across
/// where the bar is 44.03, 3 from the tailstock: the housing, 10 in radius, is
/// past the round of the tailstock, 35, and the 2 kept off it on every move there,
/// and over it only as the tool crosses the bar.
///
/// A cut in the bar never leaves it to the crossing: its tip is within the circle
/// the bar sweeps, so the housing over it is nearer the axis than on the crossing.
fn beside_the_bar(degrees: f64, region: u32, length: f64) -> Project {
    let outer = up_to_x(SIZE[0] - 3.0).into_iter().map(|[x, y]| [x, y + 70.0]).collect();
    bit(pocketed(degrees, region, outer, true), length)
}

/// What the moves of the file but its crossings ask of the first bit.
fn without_the_crossings(p: &Project, places: &Places, moves: &[Segment]) -> Option<f64> {
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let mut on = OnAxis::of(places);
    on.keep_off(places, moves, &tools, &p.machine).unwrap();
    crate::stick_out::asked_on_axis(&p.machine, &tools[0], None, &on).0.least
}

/// The housing is to be 37 over the axis, and is 2 over the collet, the tip at
/// 28.427: the bit sticks out 6.573. A bit with 6 to give has no file, and in
/// both the crossing alone asks it.
#[test]
fn a_steps_file_is_held_to_its_crossings_where_no_other_move_asks() {
    for (degrees, region) in [(0.0, DRAWN), (180.0, UNDER)] {
        let p = beside_the_bar(degrees, region, 60.0);
        let built = build(&p, "cut", Part::Pocket).unwrap();
        let places = Places::of(&p, bar_size(&p)).unwrap().unwrap();
        assert_eq!(without_the_crossings(&p, &places, &built.interpreted.segments), None);
        assert_eq!(one(&built.stick_out), (Some(6.58), Some(50.0), true), "{degrees}");
        assert_eq!(built.gcode, build(&p, "cut", Part::Pocket).unwrap().gcode);
        let short = beside_the_bar(degrees, region, 16.0);
        let line = format!("The housing over {} would pass nearer than the 2 mm kept off the tailstock: the bit must stick out at least 6.6 mm, but it is 16 mm long and the collet grips at least 10 mm.", name(&p));
        assert_eq!(build(&short, "cut", Part::Pocket).unwrap_err(), [line], "{degrees}");
    }
}

/// The same of a joined file, which asks its parts' crossings itself: before one
/// from another side that nothing is asked of, as the tool comes out to the first
/// part alone, and refused for a bit too short that the parts were not made with.
#[test]
fn a_joined_file_is_held_to_its_crossings_where_no_other_move_asks() {
    let made = |length: f64| {
        let mut p = beside_the_bar(0.0, DRAWN, length);
        p.steps.extend([to("t180", 180.0), pocket("under", UNDER, 4.0)]);
        p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == UNDER).unwrap().outer = from_x(24.0);
        p
    };
    let p = made(60.0);
    let mut parts = ["cut", "under"].map(|id| build(&p, id, Part::Pocket).unwrap());
    assert_eq!(parts.each_ref().map(|built| one(&built.stick_out).0), [Some(6.58), None]);
    let join = |p: &Project, parts: &[crate::build::Built]| {
        let named: Vec<_> = ["cut", "under"].into_iter().zip(parts).collect();
        join_at(p, &named, &[1, 3], 0, "stock").map(|joined| joined.built)
    };
    let file = join(&p, &parts).unwrap();
    let places = Places::of(&p, bar_size(&p)).unwrap().unwrap();
    assert_eq!(without_the_crossings(&p, &places, &file.interpreted.segments), None);
    assert_eq!(one(&file.stick_out), (Some(6.58), Some(50.0), true));
    assert_eq!(file.gcode, join(&p, &parts).unwrap().gcode);
    parts.iter_mut().for_each(|built| built.program.tools[0].tool.length = Some(16.0));
    let why = join(&made(16.0), &parts).unwrap_err();
    assert!(why.len() == 1 && why[0].contains(" the tailstock: the bit must stick out at least 6.6 mm, but it is 16 mm long"), "{why:?}");
}
