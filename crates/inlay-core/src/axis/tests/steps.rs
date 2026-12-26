//! What is refused of a step as the stock is held, in words, and what is
//! not: a list on the bed with turns by hand is refused nothing.

use super::*;
use crate::build::{build_listed, Part};
use crate::locate::{Locate, TurnOrigin, With};
use crate::parts::Parts;
use crate::timeline::{timeline, timeline_with, Cache};
use crate::turn::tests::turn;
use crate::turn::{lies, refusals, side_numbers, Axis, Lie};

/// The words that refuse to build step `id`.
fn unbuilt(p: &Project, id: &str) -> Vec<String> {
    build_listed(p, id, Part::Pocket, None, None, &Parts::none()).map(|_| ()).unwrap_err()
}

fn locating(id: &str, with: With) -> Step {
    let task = serde_json::json!({ "type": "locate", "with": if with == With::Pins { "pins" } else { "probe" }, "diameter": 4.1, "toolId": null });
    let locate: Locate = serde_json::from_value(task).unwrap();
    step(id, vec![0], Task::Locate(locate))
}

#[test]
fn an_inlays_steps_and_locating_holes_are_refused_on_the_axis() {
    let inlay = crate::project::tests::sample().steps.into_iter().find(|s| s.task.is_inlay()).unwrap();
    let glue = step("g", Vec::new(), Task::Glue { inlay_id: inlay.id.clone() });
    let saw = step("s", Vec::new(), Task::Saw { inlay_id: inlay.id.clone(), leave: 1.0 });
    let steps = vec![inlay, glue, saw, locating("l", With::Probe), locating("p", With::Pins)];
    let p = bar(steps.clone());
    for (at, words) in [INLAY, INLAY, INLAY, LOCATING, LOCATING].iter().enumerate() {
        assert_eq!(refusals(&p, at), vec![words.to_string()], "{at}");
        assert!(!words.contains("wood"));
    }
    assert_eq!(unbuilt(&p, &p.steps[0].id), vec![INLAY.to_string()]);
    assert_eq!(unbuilt(&p, "l"), vec![LOCATING.to_string()]);
    // The list says it of the steps done by hand too.
    let ran = timeline(&p).unwrap();
    assert_eq!(ran.steps[1].errors, vec![INLAY.to_string()]);
    assert_eq!(ran.steps[2].errors, vec![INLAY.to_string()]);
    // On the bed none of it is said.
    let bed = board(steps);
    assert!((0..bed.steps.len()).all(|at| refusal(&bed, at).is_none()));
}

/// Finishing to the model waits on the axis, at any angle and in the list,
/// whatever else is wrong with it. On the bed nothing is said of it here.
#[test]
fn finishing_to_the_model_waits_on_the_axis() {
    let finish = |id: &str| step(id, vec![0], Task::Finish(Default::default()));
    let steps = vec![finish("f"), to("t", 37.0), finish("g")];
    let p = bar(steps.clone());
    let words = "Waits: a bar on the 4th axis is not finished with a ball yet.".to_string();
    for (at, id) in [(0, "f"), (2, "g")] {
        assert_eq!(refusals(&p, at), vec![words.clone()], "{id}");
        assert_eq!(unbuilt(&p, id), vec![words.clone()], "{id}");
        assert_eq!(timeline(&p).unwrap().steps[at].errors, vec![words.clone()], "{id}");
    }
    assert_eq!(refusal(&board(vec![finish("f")]), 0), None);
}

/// A turn of the kind the stock does not take is refused by the list, and
/// so is every step under it; the material is not turned.
#[test]
fn a_list_with_both_kinds_of_turn_is_refused_by_the_step() {
    let steps = vec![pocket("a", 0, 1.0), to("t", 90.0), pocket("b", 0, 1.0), turn("h", Axis::X), pocket("c", 0, 1.0)];
    let mut on_axis = sized(bar(steps.clone()));
    // The pocket begins at 5 along the bar, clear of the jaws.
    on_axis.base.held = Held::Axis(Bar { in_chuck: Some(2.0), ..Bar::default() });
    let on_bed = board(steps);
    for (p, bad, words, under) in [(&on_axis, 3, BY_HAND_ON_AXIS, UNDER_BY_HAND), (&on_bed, 1, TO_ON_BED, UNDER_TO)] {
        let ran = timeline(p).unwrap();
        assert_eq!(ran.steps[bad].errors, vec![words.to_string()]);
        for (at, step) in p.steps.iter().enumerate().skip(bad + 1) {
            assert_eq!(refusal(p, at), Some(under.to_string()), "{}", step.id);
        }
        assert_eq!(unbuilt(p, "c"), vec![under.to_string()]);
        assert!(refusal(p, 0).is_none() && ran.steps[0].errors.is_empty());
        assert_eq!(lies(p)[bad], if bad == 0 { Lie::FIRST } else { lies(p)[bad - 1] });
        assert_eq!(side_numbers(p)[bad], side_numbers(p)[bad - 1]);
        // Suppressed, it does nothing, and what is under it is not refused.
        let mut without = p.clone();
        without.steps[bad].suppressed = true;
        assert!((bad + 1..p.steps.len()).all(|at| refusal(&without, at).is_none()), "{bad}");
    }
}

#[test]
fn a_file_measured_from_a_locator_hole_is_refused_on_the_axis() {
    let mut over = turn("h", Axis::Y);
    let Task::Turn(t) = &mut over.task else { panic!() };
    t.origin = Some(TurnOrigin { hole: 0, second: None });
    let p = bar(vec![over, pocket("a", 0, 1.0)]);
    assert_eq!(refusals(&p, 1), vec![MEASURED.to_string()]);
}

/// What a step was refused for is not kept for the same step once the turn
/// above it is gone, nor what it was built as once one is there.
#[test]
fn no_old_answer_is_given_when_the_turn_goes_or_the_stock_is_held_otherwise() {
    let with = board(vec![to("t", 90.0), pocket("a", 0, 1.0)]);
    let without = board(vec![pocket("a", 0, 1.0)]);
    let mut cache = Cache::default();
    let mut said = |p: &Project| {
        let ran = timeline_with(p, &mut cache, None).unwrap();
        let last = ran.steps.last().unwrap();
        (*last.part.as_ref().unwrap()).as_ref().as_ref().map(|b| b.gcode.clone()).map_err(|e| e.clone())
    };
    let fresh = said(&without).unwrap();
    assert_eq!(said(&with).unwrap_err(), vec![UNDER_TO.to_string()]);
    assert_eq!(said(&without).unwrap(), fresh);
    let on_axis = bar(vec![locating("l", With::Probe)]);
    assert_eq!(said(&on_axis).unwrap_err(), vec![LOCATING.to_string()]);
}

/// With no turn to an angle, nothing on the bed is refused for how the
/// stock is held, turns by hand and all.
#[test]
fn a_list_on_the_bed_is_refused_nothing_of_the_axis() {
    for p in [
        crate::turn::tests::file::sample_with_turns(),
        crate::turn::tests::quarter_file::sample_with_quarter_turns(),
        crate::locate::tests::file::sample_with_locating_holes(),
        crate::turn::tests::version::sample_with_bottom_shapes(),
    ] {
        assert!((0..p.steps.len()).all(|at| refusal(&p, at).is_none()));
    }
}
