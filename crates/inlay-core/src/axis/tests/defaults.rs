//! The sizes of the Carvera Air's module, its jaws, its collet and where its
//! back is, left out: a step is cut by them as by the same numbers typed, with
//! only how far the axis lies below the collet typed. These numbers
//! are used here and in `jaws_tick_under`; every other test types its own.

use super::jaws_scene::{steps, ticked};
use super::reach_scene::{bar_of, cut, Far, Lies};
use super::round::round_bar;
use super::run::{by_hand, turned_bar};
use super::slant::facing;
use super::*;
use crate::build::{build, Part};
use crate::project::Machine;
use crate::timeline::timeline;
use crate::turn::refusals;

/// `p` on a machine of which only the axis `below` the collet is typed, and
/// what is at the far end; its jaws ticked.
fn left_out(mut p: Project, below: Option<f64>) -> Project {
    let far_end = p.machine.axis.unwrap().far_end;
    p.machine = Machine { axis: Some(MachineAxis { axis_below_top: below, far_end, ..MachineAxis::default() }), ..Machine::default() };
    ticked(p)
}

/// `p` with the defaults typed, as numbers of this test's own.
fn typed_out(mut p: Project) -> Project {
    let axis = p.machine.axis.as_mut().unwrap();
    *axis = MachineAxis {
        jaws_face: Some(39.4),
        tailstock_diameter: Some(47.0),
        jaws: Some(Jaws::new(&steps(&[[9.2, 13.4], [8.4, 8.5], [8.9, 3.3]]), 10.0).unwrap().into()),
        back_y: Some(-21.0),
        ..*axis
    };
    (p.machine.holder_diameter, p.machine.holder_height) = (Some(16.0), Some(20.0));
    p
}

/// A cut on each kind of bar, with each thing at its far end, and a facing at a
/// slant.
fn bars() -> Vec<(Project, &'static str)> {
    let mut all = Vec::new();
    for lies in [Lies::Flat, Lies::OnEdge, Lies::Round] {
        for far in [Far::Free, Far::Tailstock, Far::Chuck] {
            all.push((cut(&bar_of(lies, far, Some(HeldOn::Tip), 40.0), lies, [40.0, 52.0], 2.0), "cut"));
        }
    }
    all.push((turned_bar(vec![to("t30", 30.0), facing("face", 0.2)]), "face"));
    all
}

#[test]
fn a_step_is_cut_with_only_how_far_the_axis_lies_below_the_collet_typed() {
    for (p, id) in bars() {
        let p = left_out(p, Some(120.0));
        p.validate().unwrap();
        let built = build(&p, id, Part::Pocket).unwrap();
        // As by the same numbers typed, twice, and in the list.
        assert_eq!(built.gcode, build(&typed_out(p.clone()), id, Part::Pocket).unwrap().gcode);
        assert_eq!(built.gcode, build(&p, id, Part::Pocket).unwrap().gcode);
        let t = timeline(&p).unwrap();
        assert!(t.files[0].complete && t.files[0].errors.is_empty(), "{:?}", t.files[0].errors);
        assert!(built.gcode.contains("G53 G0 Y-21.000\n"));
        // The collet says how far the bit is to stick out, as a typed one does.
        assert!(built.stick_out[0].least.is_some() && built.gcode.contains("stick out"), "{}", built.gcode);
    }
}

#[test]
fn with_that_left_out_too_no_step_is_cut() {
    for (p, id) in bars() {
        let p = left_out(p, None);
        assert_eq!(build(&p, id, Part::Pocket).unwrap_err(), [AXIS_BELOW_TOP]);
        assert!(timeline(&p).unwrap().files[0].built.is_none());
    }
}

/// X is counted from 39.4 before the jaws' face: 12 of the bar in them, a wall
/// at 40 is at 67.4, and the bit's middle its radius on.
#[test]
fn x_is_counted_from_the_defaults_jaws_face() {
    let p = left_out(cut(&bar_of(Lies::Round, Far::Free, Some(HeldOn::Tip), 40.0), Lies::Round, [40.0, 52.0], 2.0), Some(120.0));
    let gcode = build(&p, "cut", Part::Pocket).unwrap().gcode;
    let xs = gcode.lines().filter(|line| line.starts_with("G1")).flat_map(str::split_whitespace).filter_map(|word| word.strip_prefix('X')?.parse::<f64>().ok());
    assert!((xs.fold(f64::INFINITY, f64::min) - (40.0 - 12.0 + 39.4)).abs() < 0.01, "{gcode}");
}

/// What a caliper reads across them on a rod and on a rectangular bar: twice
/// the gripped side and the widths up to each step.
#[test]
fn the_default_jaws_stand_on_a_bar_and_are_to_be_ticked() {
    let rod = |across: f64| {
        let mut p = round_bar(across, Vec::new(), Vec::new());
        p.machine.axis = None;
        p
    };
    for (across, want) in [(20.0, [38.4, 55.2, 73.0]), (31.3, [49.7, 66.5, 84.3])] {
        let set = set_on(&rod(across)).unwrap();
        assert!(set.readings.list().iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{:?}", set.readings);
        let ends: Vec<f64> = set.stretches().iter().map(|s| (s.to * 100.0).round() / 100.0).collect();
        assert_eq!(ends, [4.9, 10.1, 13.4]);
        assert!((set.furthest() - (across / 2.0 + 26.5).hypot(5.0)).abs() < 1e-9);
    }
    let mut p = left_out(cut(&bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 40.0), Lies::Flat, [40.0, 52.0], 2.0), Some(120.0));
    // Both chucks alike.
    let swept = swept_by_chucks(&p);
    assert!(swept.len() == 2 && swept[0] == swept[1] && swept[0].len() == 4);
    p.base.held.bar_mut().unwrap().jaws_checked = None;
    let why = build(&p, "cut", Part::Pocket).unwrap_err();
    assert!(why.len() == 1 && why[0].starts_with("The chuck's jaws are not checked on this bar: by the machine's settings a caliper reads no more than 62.43, 79.23 and 97.03 mm across them"), "{why:?}");
    p.base.held.bar_mut().unwrap().jaws_checked = Some(Ticked { readings: Readings::new(&[62.43, 79.4, 97.03]).unwrap(), of: TickedFor::now(&p).unwrap() });
    assert!(refusals(&p, 1).concat().starts_with("The chuck's jaws were checked at 62.43, 79.4 and 97.03 mm across, "));
}

/// The jaws said to be none, of a machine they are taken off: what the chuck
/// sweeps is then to be typed, and is all that is counted.
#[test]
fn with_no_jaws_said_and_no_sweep_typed_no_step_is_cut() {
    for (p, id) in bars() {
        let mut p = left_out(p, Some(120.0));
        p.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::None);
        assert_eq!(module_of(&p).jaws, None);
        assert_eq!(build(&p, id, Part::Pocket).unwrap_err(), [NO_SWEEP]);
        assert!(timeline(&p).unwrap().files[0].built.is_none());
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.far_chuck_diameter) = (Some(66.0), Some(66.0));
        // Nor is a caliper asked for.
        p.base.held.bar_mut().unwrap().jaws_checked = None;
        build(&p, id, Part::Pocket).unwrap();
        assert!(swept_by_chucks(&p).iter().all(|chuck| chuck.len() == 1 && chuck[0].radius == 33.0));
    }
}

/// The very same list on the bed is cut as if the machine had said nothing, and
/// none of the defaults is asked there.
#[test]
fn on_the_bed_the_defaults_say_nothing() {
    let p = left_out(turned_bar(vec![to("t90", 90.0), pocket("back", super::run::BACK, 4.0)]), None);
    let mut bare = by_hand(&p);
    let axis = build(&bare, "back", Part::Pocket).unwrap();
    bare.machine.axis = None;
    let none = build(&bare, "back", Part::Pocket).unwrap();
    assert_eq!(axis.gcode, none.gcode);
    assert!(none.stick_out.is_empty() && !none.gcode.contains("stick out"));
}
