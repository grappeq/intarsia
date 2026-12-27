//! The spindle's housing over the corners of a bar on edge, which reach up where the
//! bar goes on in the jaws as they do out of them. What is in the jaws was stock in the
//! simulation before version 32 of the project file and is none now, so whatever the
//! bar in the jaws kept the housing off must be kept off by what is left: the jaws, and
//! the bar between them, which has the same corners and is nearer the tool.
//!
//! Each number here is what the core of version 31 gave for the bar read here as its
//! file held it: square, 13.4 of it in each chuck and 60 out, faced deep with a corner
//! up by a 6 mm mill in a collet 16 across and 3 high under a housing of 65.

use serde_json::json;

use super::slant::facing;
use super::was::{as_older_files_say_it, was_held, Far};
use super::*;
use crate::build::{build, preview, Part};
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::timeline;

const HELD: f64 = 13.4;

/// The bar `side` square, faced `depth` deep at 45 degrees, `kept` off all that holds
/// it, with a mill that sticks out `out` at the most; its chucks sweep 4, or the jaws
/// they have by default.
fn faced(side: f64, depth: f64, out: f64, far: Far, jaws: Option<SaidJaws>, kept: f64) -> Project {
    let mut p = bar(vec![to("t", 45.0), facing("cut", depth)]);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height, p.base.thickness) = (HELD + 60.0 + far.holds(), side, side);
    design.regions.clear();
    was_held(&mut p, BarShape::Rectangular, 0.0, if far == Far::Chuck(HELD) { Far::Chuck(0.0) } else { far });
    let tool = &mut p.tools[0];
    tool.name = "T1".into();
    (tool.diameter, tool.shank_diameter, tool.length, tool.flute_length) = (6.0, 6.0, Some(out + 10.0), Some(18.0));
    p.machine.holder_diameter = Some(16.0);
    p.machine.holder_height = Some(3.0);
    p.machine.spindle_diameter = Some(65.0);
    p.machine.min_grip = Some(10.0);
    let far_end = Some(match far {
        Far::Chuck(_) => FarEnd::Chuck,
        Far::Tailstock => FarEnd::Tailstock,
        Far::Free => FarEnd::Nothing,
    });
    p.machine.axis = Some(MachineAxis { far_end, jaws, chuck_diameter: Some(4.0), far_chuck_diameter: Some(4.0), tailstock_diameter: Some(4.0), clearance: Some(kept), ..MachineAxis::default() });
    let mut file = serde_json::from_str(&project_to_file_json(&p)).unwrap();
    as_older_files_say_it(&mut file, HELD, far.holds());
    file["formatVersion"] = json!(31);
    let p = project_from_file_json(&file.to_string()).unwrap();
    assert_eq!(p.design.as_ref().unwrap().placed_size().0, 60.0);
    p
}

const ENDS: [Far; 3] = [Far::Free, Far::Tailstock, Far::Chuck(HELD)];

/// The least the mill must stick out by the file, and what is found wrong.
fn least(p: &Project) -> (Option<f64>, Vec<String>) {
    let built = build(p, "cut", Part::Pocket).unwrap();
    assert_eq!(built.gcode, build(p, "cut", Part::Pocket).unwrap().gcode);
    let run = preview(p, "cut", Part::Pocket).unwrap();
    let said: Vec<String> = run.problems.into_iter().map(|problem| problem.message).collect();
    assert_eq!(timeline(p).unwrap().steps[1].problems.iter().map(|problem| problem.message.clone()).collect::<Vec<_>>(), said);
    (run.built.stick_out[0].least, said)
}

/// No jaw stands over the bar: its own corners are all that is in the housing's way.
#[test]
fn the_bars_own_corners_keep_the_housing_off() {
    for far in ENDS {
        for out in [18.0, 24.0, 45.0] {
            assert_eq!(least(&faced(50.0, 14.0, out, far, Some(SaidJaws::None), 2.0)), (Some(18.0), vec![]), "{far:?} {out}");
            let said = if out < 19.0 { vec!["\"T1\" must stick out 19 mm to keep the collet and the housing off the bar, but it is 28 mm long and the collet grips at least 10 mm.".to_string()] } else { vec![] };
            assert_eq!(least(&faced(64.0, 18.0, out, far, Some(SaidJaws::None), 2.0)), (Some(19.0), said), "{far:?} {out}");
        }
    }
}

/// The jaws the machine has by default, in the way of the housing beside them.
#[test]
fn the_jaws_keep_the_housing_off_as_they_did() {
    for far in ENDS {
        for (side, depth, kept, needs, asks) in [(50.0, 14.0, 2.0, "29.4", 29.39), (64.0, 18.0, 2.0, "30.5", 30.46), (64.0, 18.0, 0.1, "28.6", 28.56)] {
            for (out, long) in [(18.0, 28), (24.0, 34)] {
                let why = build(&faced(side, depth, out, far, None, kept), "cut", Part::Pocket).unwrap_err();
                assert_eq!(why, [format!("The housing over \"T1\" would hit the chuck's jaws: the bit must stick out at least {needs} mm, but it is {long} mm long and the collet grips at least 10 mm.")], "{side} {far:?}");
            }
            assert_eq!(least(&faced(side, depth, 45.0, far, None, kept)), (Some(asks), vec![]), "{side} {far:?}");
        }
    }
}
