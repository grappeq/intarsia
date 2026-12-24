//! What stands over the bit is to be typed before any step cuts on the axis:
//! how far the collet stands out below the housing, and how wide the housing
//! is. A housing not known could pass over a jaw unseen. On the bed nothing is
//! asked.

use super::run::{all_round, by_hand, turned_bar};
use super::*;
use crate::build::{build, join_at, Part};
use crate::stick_out::OnAxis;
use crate::timeline::timeline;
use crate::turn::refusals;
use crate::turn::tests::edges::SIZE;

/// The bar at the four quarters and at a slant.
fn all() -> Project {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), super::slant::facing("face", 0.2)]);
    turned_bar(steps)
}

#[test]
fn a_step_on_the_axis_is_refused_while_a_size_of_the_housing_is_not_typed() {
    let typed = all();
    let file = build(&typed, "top", Part::Pocket).unwrap();
    let places = Places::of(&typed, SIZE).unwrap().unwrap();
    for (below, housing, line) in [(None, None, COLLET_STANDS_OUT), (None, Some(52.0), COLLET_STANDS_OUT), (Some(20.0), None, HOUSING)] {
        let mut p = typed.clone();
        (p.machine.holder_height, p.machine.spindle_diameter) = (below, housing);
        for (at, step) in p.steps.iter().enumerate() {
            let want: Vec<String> = if step.task.cuts() { vec![line.to_string()] } else { Vec::new() };
            assert_eq!(refusals(&p, at), want, "{}", step.id);
            if step.task.cuts() {
                assert_eq!(build(&p, &step.id, Part::Pocket).unwrap_err(), [line], "{}", step.id);
            }
        }
        let t = timeline(&p);
        // A width alone is none a project may hold, on the bed or off it.
        if below.is_some() || housing.is_none() {
            let t = t.unwrap();
            assert!(t.steps[0].errors == [line] && t.files[0].built.is_none() && !t.files[0].complete);
        }
        // Wherever it is asked, not only as the step is.
        assert_eq!(join_at(&p, &[("top", &file)], &[0], 0, "stock").unwrap_err(), [line]);
        assert_eq!(Places::of(&p, SIZE), Err(line.to_string()));
        assert_eq!(OnAxis::of(&places).keep_off(&places, &file.interpreted.segments, &file.program.tools, &p.machine), Err(vec![line.to_string()]));
    }
}

#[test]
fn the_lines_say_what_is_missing_in_one_line_each() {
    assert_eq!(COLLET_STANDS_OUT, "How far the collet's flat bottom stands below the underside of the spindle's housing is not known: measure it and type it in the machine's settings. No step is cut on the axis without it.");
    assert_eq!(HOUSING, "How wide the spindle's housing is, twice the furthest its underside reaches sideways from the tool's middle, is not known: measure it and type it in the machine's settings. No step is cut on the axis without it.");
}

/// The same list on the bed, with neither typed, with the holder's diameter
/// alone and with all of them: every step is built, and cuts the same.
#[test]
fn on_the_bed_neither_is_asked() {
    let typed = by_hand(&turned_bar(all_round()));
    let cuts = |p: &Project, id: &str| {
        let built = build(p, id, Part::Pocket).unwrap();
        built.gcode.lines().filter(|line| !line.starts_with('(')).map(String::from).collect::<Vec<_>>()
    };
    for collet in [None, Some(3.0)] {
        let mut p = typed.clone();
        (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (collet, None, None);
        assert!((0..p.steps.len()).all(|at| refusals(&p, at).is_empty()));
        for id in ["top", "back", "under", "front"] {
            assert_eq!(cuts(&p, id), cuts(&typed, id), "{id}");
        }
        let t = timeline(&p).unwrap();
        assert!(t.files.iter().all(|file| file.complete && file.errors.is_empty()));
    }
}
