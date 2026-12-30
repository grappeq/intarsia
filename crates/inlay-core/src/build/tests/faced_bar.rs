//! A facing below a step that turned the bar thin or cut it off: what drives the bar is
//! said of it as of any step, and its cut into a part beside that, as a facing's. And
//! what the file of such a list says of how far its bits stick out, which no height of
//! the machine bounds.

use super::driven::{drawn, facing, two, ON_A_NECK};
use super::lathe_roughed::LOW;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::against::Maps;
use crate::axis::BarShape;
use crate::between::edge_maps::give;
use crate::between::round_maps::give_round;
use crate::lathe::tests::shapes::turned;
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::facing_into::tests::said;
use crate::timeline::tests::maps_of;
use crate::timeline::{timeline_given, Cache, Timeline};

/// Below `first` a facing `depth` deep over part 2, whose top is 2 below the bar's:
/// the list taken through with every map of both parts.
fn faced_below(first: Step, depth: f64) -> Timeline {
    let mut step = facing();
    if let Task::Facing { depth: own, .. } = &mut step.task {
        *own = depth;
    }
    let scene = drawn(two(Far::Tailstock, vec![first, step]), 46.0, 53.0);
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    let mut maps: Maps = maps_of(&scene.p, &[(1, part.clone()), (2, part.clone())]);
    for placed in &scene.p.design.as_ref().unwrap().models {
        give(&mut maps, &scene.p, &part, placed);
        give_round(&mut maps, &scene.p, &part, placed);
    }
    timeline_given(&scene.p, &mut Cache::default(), Some(&maps), &scene.parts).unwrap()
}

/// The neck's warning is the file's and the cut is the step's: neither hides the other,
/// and a facing that stays clear of the part is told of the neck alone.
#[test]
fn a_facing_past_the_neck_at_a_far_end_is_told_of_the_neck_and_of_its_cut() {
    for (depth, deep) in [(2.3, Some(0.3)), (1.9, None)] {
        let t = faced_below(super::part_off_far::far_off("turned", 1, 2.0), depth);
        let went = &t.steps[1];
        assert_eq!(went.errors, [""; 0]);
        let built = went.part.as_deref().unwrap().as_ref().unwrap();
        assert_eq!(built.warnings.iter().filter(|line| line.starts_with("This step cuts past the neck that \"turned\" above leaves, 2 mm thick at 35 mm")).count(), 1, "{:?}", built.warnings);
        let lines = said(&t, "x");
        assert_eq!(lines.len(), usize::from(deep.is_some()), "{lines:?}");
        assert!(lines.iter().all(|line| line.starts_with("Cuts into the part \"part2.step\": ")), "{lines:?}");
        let [one, second] = [&t.models[0], &t.models[1]];
        assert_eq!((&one.faced, &second.drawn, &second.tied), (&None, &None, &None));
        assert_eq!(second.faced.as_ref().map(|worst| (worst.step_id.as_str(), (worst.found.most * 100.0).round() / 100.0)), deep.map(|deep| ("x", deep)));
    }
}

/// Below a parting off it is refused still, and no cut is said of a step with no file.
#[test]
fn a_facing_past_a_parting_off_is_refused_and_has_no_cut() {
    let t = faced_below(part_off("off", |_| ()), 2.3);
    assert_eq!(t.steps[1].errors, [ON_A_NECK]);
    assert_eq!((said(&t, "x"), &t.models[1].faced, &t.models[1].drawn), (vec![], &None, &None));
}

/// A profile and a facing at a slant below it: one line a bit in the header and
/// before a run, the least by the bar as it turns. A file that holds how far Z goes and
/// how high the collet stands over the bed is the same to the byte, whatever they are.
#[test]
fn a_turned_file_says_how_far_its_bits_stick_out_whatever_an_old_file_holds() {
    // A square bar, whose corners come round, turned along most of the part and then faced
    // at a slant.
    let part = turned(&[[0.0, 5.0], [16.0, 5.0]], 48);
    let after = crate::axis::tests::slant::facing("x", 0.5);
    let mut scene = Scene::bar_of(BarShape::Rectangular, Far::Free, [38.0, 13.0]).with(&part, LOW, [0.0; 2]).steps(vec![lathe("turned", |task| task.to = Some(12.0)), to("t", 28.6), after]);
    // A collet 8 wide.
    crate::axis::tests::over_the_bit(&mut scene.p, 8.0, 40.0, 8.0);
    let file = |p: &Project| {
        let t = timeline_given(p, &mut Cache::default(), None, &scene.parts).unwrap();
        assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()));
        let built = t.files[0].built.clone().unwrap();
        (built.gcode, built.stick_out, built.before)
    };
    let new = file(&scene.p);
    let (gcode, stick_out, before) = &new;
    assert!(!stick_out.is_empty() && gcode.contains("G92.4 A0 S0"));
    for bit in stick_out {
        assert!(bit.fits && bit.least.is_some(), "{bit:?}");
        let own: Vec<&str> = gcode.lines().filter(|line| line.starts_with(&format!("(T{} stick out", bit.number))).collect();
        assert_eq!(own.len(), 1, "{own:?}");
        match &bit.said {
            Some(line) => {
                assert_eq!(before.iter().filter(|one| *one == line).count(), 1, "{before:?}");
                let range = line.split(" must stick out ").nth(1).unwrap().trim_end_matches('.');
                assert_eq!(own[0], format!("(T{} stick out {range})", bit.number));
            }
            None => assert!(own[0].ends_with("no limit found)"), "{own:?}"),
        }
    }
    assert!(stick_out.iter().any(|bit| bit.said.is_some()), "{stick_out:?}");
    // Less travel than the file spans, and a collet lower than the bar stands.
    let (travel, above) = (1.0, 5.0);
    let mut old: serde_json::Value = serde_json::from_str(&project_to_file_json(&scene.p)).unwrap();
    (old["project"]["machine"]["travelZ"], old["project"]["machine"]["holderAboveBed"]) = (travel.into(), above.into());
    assert_eq!(file(&project_from_file_json(&old.to_string()).unwrap()), new);
}
