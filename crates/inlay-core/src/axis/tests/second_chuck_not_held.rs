//! A machine with a second chuck and a bar whose far end is not said to be
//! held: where that chuck stands is not known, so that no step that cuts is
//! built. With a tailstock or
//! nothing there a free end is built as it was. The round bar is 60 long and
//! 30 across, and a second chuck sweeping 97 stands 48.5 over the axis.

use super::run::{all_round, turned_bar};
use super::second_chuck_contradicted::{is_refused, round, said_of};
use super::slant::facing;
use super::was::Far;
use super::words::whole;
use super::*;
use crate::build::{build, join_at, Part};
use crate::turn::tests::edges::SIZE;

const LINE: &str = "The machine's settings have a second chuck at the far end of the 4th axis, and the bar is not said to be held in it: where that chuck stands is then not known. Hold the bar in it and say so, or set the far end to nothing if the chuck is taken off. No step is cut on the axis until then.";

/// `p` on a machine whose second chuck sweeps 97, its bar's far end
/// free.
fn beside(mut p: Project) -> Project {
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(97.0);
    said_of(p, Some(FarEnd::Chuck), Far::Free)
}

/// The bar cut at every quarter angle and faced at a slant, on a small first
/// chuck that holds none of it, so that the facing clears its jaws.
fn at_any_angle() -> Project {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let mut p = turned_bar(steps);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    p.validate().unwrap();
    p
}

/// The pocket is far from the bar's far end or reaches over it. Its file
/// travelled at Z30, under that chuck's top.
#[test]
fn a_free_far_end_beside_a_second_chuck_gives_no_file() {
    assert_eq!(NOT_IN_SECOND_CHUCK, LINE);
    for x in [30.0, 60.0] {
        is_refused(&beside(round(x)), LINE);
    }
    // Its sweep not typed is no reason to build it.
    is_refused(&said_of(round(30.0), Some(FarEnd::Chuck), Far::Free), LINE);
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
    let p = beside(free.clone());
    is_refused(&p, LINE);
    assert_eq!(join_at(&p, &parts, &at, 0, "stock").unwrap_err(), [LINE]);
    assert_eq!(Places::of(&p, SIZE), Err(LINE.to_string()));
}

/// The one refusal a step has at a time: how long it is between the jaws, this,
/// and what else it is said to be set up on.
#[test]
fn it_stands_after_the_length_between_the_jaws() {
    let mut p = beside(round(40.0));
    p.base.held.bar_mut().unwrap().length_not_said = true;
    let why = |p: &Project| refusal(p, 0).unwrap();
    assert_eq!(why(&p), LENGTH_NOT_SAID);
    p.base.held.bar_mut().unwrap().length_not_said = false;
    assert_eq!(why(&p), LINE);
    p.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Tailstock);
    assert_eq!(why(&p), ON_A_TAILSTOCK);
    p.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Chuck);
    assert_eq!(refusal(&p, 0), None);
}

/// Both ways out the line names: the bar held in that chuck, which raises
/// nothing the tool travels at, and nothing at the far end.
#[test]
fn a_bar_held_in_it_or_a_chuck_taken_off_is_built() {
    let p = beside(round(40.0));
    let held = said_of(p.clone(), Some(FarEnd::Chuck), Far::Chuck(10.0));
    let gcode = build(&held, "cut", Part::Pocket).unwrap().gcode;
    assert!(gcode.contains("G0 Z20.000") && !gcode.contains("G0 Z53.500"), "{gcode}");
    let off = build(&said_of(p, Some(FarEnd::Nothing), Far::Free), "cut", Part::Pocket).unwrap().gcode;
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
        let p = said_of(left_out.clone(), has, Far::Free);
        assert_eq!(whole(&p).gcode, text, "{has:?}");
        assert_eq!(one(&said_of(round(60.0), has, Far::Free)), one(&round(60.0)), "{has:?}");
    }
}
