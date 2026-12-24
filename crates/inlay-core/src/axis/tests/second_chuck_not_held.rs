//! A machine with a second chuck and a bar whose far end is not said to be
//! held: where that chuck stands is not known, so that no step that cuts is
//! built, however much of the bar is said to be in it. With a tailstock or
//! nothing there a free end is built as it was. The round bar is 60 long and
//! 30 across, and a second chuck sweeping 97 stands 48.5 over the axis.

use super::run::{all_round, turned_bar};
use super::second_chuck_contradicted::{is_refused, round, said_of};
use super::slant::facing;
use super::words::whole;
use super::*;
use crate::build::{build, join_at, Part};
use crate::turn::tests::edges::SIZE;

const LINE: &str = "The machine's settings have a second chuck at the far end of the 4th axis, and the bar is not said to be held in it: where that chuck stands is then not known. Hold the bar in it and say so, or set the far end to nothing if the chuck is taken off. No step is cut on the axis until then.";

/// `p` on a machine whose second chuck sweeps 97, its bar's far end free and
/// `holds` of it said to be in that chuck.
fn beside(mut p: Project, holds: Option<f64>) -> Project {
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(97.0);
    said_of(p, Some(FarEnd::Chuck), false, holds)
}

/// The bar cut at every quarter angle and faced at a slant, on a small first
/// chuck that holds none of it, so that the facing clears its jaws.
fn at_any_angle() -> Project {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let mut p = turned_bar(steps);
    p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    p.validate().unwrap();
    p
}

/// The pocket is far from the bar's far end or reaches over it. Its file
/// travelled at Z30, under that chuck's top. Nor does a stretch said to be in
/// it, 0 too, say that it is held: the one line stands for both.
#[test]
fn a_free_far_end_beside_a_second_chuck_gives_no_file() {
    assert_eq!(NOT_IN_SECOND_CHUCK, LINE);
    for x in [30.0, 60.0] {
        for holds in [None, Some(0.0), Some(10.0), Some(58.0)] {
            is_refused(&beside(round(x), holds), LINE);
        }
    }
    // Its sweep not typed is no reason to build it.
    is_refused(&said_of(round(30.0), Some(FarEnd::Chuck), false, None), LINE);
}

/// Each quarter angle and a slant, by its own file, and the files of steps
/// made before the machine had that chuck, joined.
#[test]
fn a_step_at_any_angle_and_a_joined_list_are_refused_beside_a_second_chuck() {
    let free = at_any_angle();
    let ids = ["top", "back", "under", "front", "face"];
    let built: Vec<_> = ids.map(|id| build(&free, id, Part::Pocket).unwrap()).into();
    let parts: Vec<_> = ids.into_iter().zip(&built).collect();
    let at = ids.map(|id| free.steps.iter().position(|s| s.id == id).unwrap());
    join_at(&free, &parts, &at, 0, "stock").unwrap();
    for holds in [None, Some(10.0)] {
        let p = beside(free.clone(), holds);
        is_refused(&p, LINE);
        assert_eq!(join_at(&p, &parts, &at, 0, "stock").unwrap_err(), [LINE]);
        assert_eq!(Places::of(&p, SIZE), Err(LINE.to_string()));
    }
}

/// The one refusal a step has at a time: the sizes that are missing, how much
/// is in the chuck, this, what is missing of a bar that is held, and the bed.
#[test]
fn it_stands_after_what_is_not_typed_and_before_the_stretch_and_the_bed() {
    for holds in [None, Some(10.0)] {
        let mut p = beside(round(40.0), holds);
        // The axis no higher than the bed, and none of the rest said.
        p.machine.holder_above_bed = Some(1.0);
        p.machine.axis.as_mut().unwrap().axis_below_top = None;
        (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (None, None, None);
        p.base.held.bar_mut().unwrap().in_chuck = None;
        let why = |p: &Project| refusal(p, 0).unwrap();
        assert_eq!(why(&p), AXIS_BELOW_TOP);
        p.machine.axis.as_mut().unwrap().axis_below_top = Some(120.0);
        assert_eq!(why(&p), HOLDER);
        p.machine.holder_diameter = Some(20.0);
        assert_eq!(why(&p), COLLET_STANDS_OUT);
        p.machine.holder_height = Some(20.0);
        assert_eq!(why(&p), HOUSING);
        p.machine.spindle_diameter = Some(52.0);
        assert_eq!(why(&p), IN_CHUCK);
        p.base.held.bar_mut().unwrap().in_chuck = Some(2.0);
        assert_eq!(why(&p), LINE);
        p.base.held.bar_mut().unwrap().tailstock = true;
        if holds.is_none() {
            assert_eq!(why(&p), IN_FAR_CHUCK);
            p.base.held.bar_mut().unwrap().in_far_chuck = Some(10.0);
        }
        assert!(why(&p).starts_with("The machine's settings put the 4th axis no higher than the bed"));
    }
}

/// Both ways out the line names: the bar held in that chuck, which raises
/// nothing the tool travels at, and nothing at the far end.
#[test]
fn a_bar_held_in_it_or_a_chuck_taken_off_is_built() {
    let p = beside(round(40.0), None);
    let held = said_of(p.clone(), Some(FarEnd::Chuck), true, Some(10.0));
    let gcode = build(&held, "cut", Part::Pocket).unwrap().gcode;
    assert!(gcode.contains("G0 Z20.000") && !gcode.contains("G0 Z53.500"), "{gcode}");
    let off = build(&said_of(p, Some(FarEnd::Nothing), false, None), "cut", Part::Pocket).unwrap().gcode;
    assert!(off.contains("G0 Z20.000"), "{off}");
    assert_eq!(off, build(&round(40.0), "cut", Part::Pocket).unwrap().gcode);
}

/// A free end with a tailstock on the machine, said or left out, or with
/// nothing there gives one and the same text, twice, by the step and joined.
#[test]
fn a_free_end_beside_a_tailstock_or_nothing_is_built_as_it_was() {
    let left_out = at_any_angle();
    let text = whole(&left_out).gcode;
    let one = |p: &Project| build(p, "cut", Part::Pocket).unwrap().gcode;
    for has in [None, Some(FarEnd::Tailstock), Some(FarEnd::Nothing)] {
        let p = said_of(left_out.clone(), has, false, None);
        assert_eq!(whole(&p).gcode, text, "{has:?}");
        assert_eq!(one(&said_of(round(60.0), has, false, None)), one(&round(60.0)), "{has:?}");
    }
}
