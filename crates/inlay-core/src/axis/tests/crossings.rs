//! The moves of a file over the bar to the back and out from it, held against
//! what holds the bar as every other move is: at the height of travel, over the
//! axis, whatever Y the file has the tool at. What is asked of one alone, with
//! no other move beside it, and of those of a file of several sides.

use super::holder::one;
use super::places::{from_x, name, pocketed, SIDES};
use super::run::{all_round, turned_bar, BACK, UP};
use super::*;
use crate::build::{build, kept_off, Part};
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
    let (list, _) = kept_off(&mut "G90\n".to_string(), &read, &tools, &p.machine, size[2], false, Some(&places))?;
    Ok((list[0].least, list[0].most))
}

/// The housing over a tailstock 48 from the axis is to be 50 over it. It is
/// `up` over the collet, which is what the bit sticks out over the tip, and
/// that is at 28.427. So the bit is to stick out 17.573, and with the collet no
/// higher than `top` it can only do 16.573. Going over 3 under the top of Z, as
/// files did, the housing is at 46 there, too low as well.
#[test]
fn a_housing_too_low_over_a_tailstock_is_refused_or_asks_a_longer_bit() {
    let at = |top: f64, up: f64| {
        let mut p = pocketed(90.0, BACK, from_x(30.0), true);
        (p.tools[0].flute_length, p.tools[0].length) = (None, None);
        over_the_bit(&mut p, 3.0, up, 40.0);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.tailstock_diameter, axis.axis_below_top) = (Some(2.0 * 48.0), Some(top));
        let said = crossed_at(&p, SIZE, SIZE[0] - 10.0, UP);
        (p, said)
    };
    let (top, up) = (45.0, 4.0);
    assert!(top - 3.0 + up < 50.0);
    let (p, said) = at(top, up);
    let line = format!(
        "The housing over {} would pass nearer than the 2 mm kept off the tailstock: the bit must stick out at least 17.6 mm, and at most 16.5 mm for the Carvera Air to lift it 28.43 mm over the 4th axis, clear of the bar as it turns, with Z fully up.",
        name(&p)
    );
    assert_eq!(said.unwrap_err(), [line]);
    // Two higher there is room for the bit it asks.
    assert_eq!(at(top + 2.0, up).1, Ok((Some(17.58), Some(18.57))));
    // And one short of that is not said to do.
    let (mut p, _) = at(top + 2.0, up);
    (p.tools[0].length, p.machine.min_grip) = (Some(27.0), Some(10.0));
    let [why] = crossed_at(&p, SIZE, SIZE[0] - 10.0, UP).unwrap_err().try_into().unwrap();
    assert!(why.ends_with("the bit must stick out at least 17.6 mm, but it is 27 mm long and the collet grips at least 10 mm."), "{why}");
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
            let axis = p.machine.axis.as_mut().unwrap();
            (axis.chuck_diameter, axis.far_chuck_diameter, axis.tailstock_diameter) = (Some(96.0), Some(83.0), Some(90.0));
            let p = super::housing_sides::typed(p, typed);
            let places = Places::of(&p, SIZE).unwrap().unwrap();
            let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
            let least = |moves: &[Segment]| {
                let mut on = OnAxis::of(&places);
                on.keep_off(&places, moves, &tools, &p.machine).unwrap();
                let still = crate::stick_out::asked_on_axis(&p.machine, &tools[0], &Interpreted::default(), SIZE[2], None, &on);
                still.0.least.unwrap()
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
    // Every bit is lifted there, whatever its own step travels at.
    let most = p.machine.axis.unwrap().axis_below_top.unwrap() - high;
    assert!(built.stick_out.len() == 2 && built.stick_out.iter().all(|s| s.most.is_some_and(|m| m <= most + 1e-9)), "{:?} {most}", built.stick_out);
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
        (axis.chuck_diameter, axis.tailstock_diameter, axis.axis_below_top) = (Some(90.0), Some(84.0), Some(120.0));
        let size = crate::turn::lies(&p)[1].size(SIZE);
        let built = build(&p, "cut", Part::Pocket).unwrap();
        let (least, most, _) = one(&built.stick_out);
        assert_eq!(built.interpreted.crossings.len(), 2);
        for c in &built.interpreted.crossings {
            let (asks, lifts) = crossed_at(&p, size, c.x, c.z + size[2] / 2.0).unwrap();
            assert!(asks.unwrap() > 0.0 && asks <= least && most <= lifts, "{degrees}: {asks:?} {lifts:?} {least:?} {most:?}");
        }
    }
}
