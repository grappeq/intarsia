//! A step that finishes to the model in one list with the steps that turn the bar in
//! their cuts: each says and refuses what it does without the other.

use super::*;
use crate::axis::{BarShape, FINISH};
use crate::build::tests::turning_tasks::{lathe, part_off, to as turned_to, Far, Scene, LOW};
use crate::build::NEEDS_THE_AXIS;
use crate::lathe::tests::shapes::{test_part, turned as turned_part};
use crate::parts::wanted_by;

/// What a step came to in the list: its file, why it has none, and what it says.
type CameTo = (Option<String>, Vec<String>, Vec<String>);

fn came_to(t: &Timeline, id: &str) -> CameTo {
    let went = t.steps.iter().find(|went| went.step_id == id).unwrap();
    let gcode = went.part.as_deref().and_then(|part| part.as_ref().ok()).map(|built| built.gcode.clone());
    (gcode, went.errors.clone(), went.warnings.clone())
}

/// On the axis finishing waits, above a profile, between it and the parting off, at an
/// angle and past the slot: that alone is said of it. The two that turn are cut as they
/// are without it, and are kept by the same key.
#[test]
fn on_the_axis_finishing_waits_and_the_turning_steps_are_as_without_it() {
    let bar = || Scene::bar_of(BarShape::Round, Far::Tailstock, [48.0, 10.0]).with(&turned_part(&[[0.0, 3.0], [2.0, 3.4], [2.0, 4.0], [5.0, 4.0]], 48), LOW, [0.0; 2]);
    let turning = || [lathe("round", |_| ()), part_off("off", |_| ())];
    let [round, off] = turning();
    let mut alone = bar().steps(turning().to_vec());
    let mut mixed = bar().steps(vec![finishing("first", vec![0]), round, turned_to("t", 37.0), finishing("askew", vec![0]), off, finishing("last", vec![0])]);
    for scene in [&mut alone, &mut mixed] {
        scene.p.tools.push(ball_end());
    }
    let run = |scene: &Scene| timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
    let (without, with) = (run(&alone), run(&mixed));
    for id in ["first", "askew", "last"] {
        assert_eq!(came_to(&with, id).1, [FINISH], "{id}");
        assert_eq!(mixed.why(id), [FINISH], "{id}");
    }
    for (id, at, of) in [("round", 0, 1), ("off", 1, 4)] {
        let its = came_to(&with, id);
        assert!(its.0.is_some() && its.1.is_empty(), "{id}: {:?}", its.1);
        // The parting off begins at the angle the turn above it left the bar at.
        if id == "round" {
            // But for the notes at its head, which say that a step is above it.
            let moves = |came: &CameTo| came.0.as_ref().unwrap().lines().filter(|line| !line.starts_with('(')).map(String::from).collect::<Vec<_>>();
            assert!(moves(&its) == moves(&came_to(&without, id)));
        }
        assert_eq!(its.2, came_to(&without, id).2, "{id}");
        assert_eq!(crate::build::turning_tasks::key(&mixed.p, of), crate::build::turning_tasks::key(&alone.p, at));
        assert_eq!(wanted_by(&mixed.p, &mixed.p.steps[of]), [1]);
    }
}

/// With the stock on the bed the steps that turn the bar are refused and cut nothing:
/// a finishing below them makes the file it makes without them, to the letter, and
/// nothing is said of a neck that was never cut.
#[test]
fn on_the_bed_finishing_is_as_without_the_turning_steps() {
    let (p, parts) = down_placed(&drafted_pocket(), placing(30.0, [30.0, 12.0]), 12.0, &["t-endmill"], to(0.0));
    let alone = finished(&p, false);
    let part = alone.design.as_ref().unwrap().models[0].id;
    let mut mixed = alone.clone();
    mixed.steps.insert(1, lathe("round", |task| task.model = part));
    mixed.steps.insert(2, part_off("off", |task| task.model = part));
    mixed.validate().unwrap();
    let run = |p: &Project| timeline_given(p, &mut Cache::default(), None, &parts).unwrap();
    let (without, with) = (run(&alone), run(&mixed));
    for id in ["round", "off"] {
        let said = came_to(&with, id);
        assert!(said.0.is_none() && said.1 == [NEEDS_THE_AXIS], "{id}: {:?}", said.1);
    }
    let its = came_to(&with, "f");
    assert!(its.0.is_some(), "{:?}", its.1);
    assert_eq!(its, came_to(&without, "f"));
    assert_eq!(wanted_by(&mixed, mixed.steps.last().unwrap()), [part]);
}

/// Which parts a step is refused without: a finishing's own, and a turning step's.
#[test]
fn each_is_made_from_its_own_part() {
    let (p, parts) = askew(&drafted_pocket(), 30.0);
    let part = p.design.as_ref().unwrap().models[0].id;
    assert_eq!(crate::parts::cut_from(&p, p.steps.last().unwrap()), [part]);
    assert!(refused(&p, &Parts::none())[0].contains("is not read here"));
    assert!(build_given(&p, "f", Part::Pocket, None, None, &parts).is_ok());
    let scene = Scene::bar(BarShape::Round, Far::Free).with(&turned_part(&test_part(), 36), LOW, [0.0; 2]).steps(vec![lathe("round", |_| ())]);
    assert_eq!(crate::parts::cut_from(&scene.p, &scene.p.steps[0]), [1]);
}
