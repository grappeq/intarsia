//! A turn in the list: the files, the stock seen from the side up, what a
//! turn stands between, and the check against the parts.

use super::*;
use crate::timeline::{export, timeline, timeline_with, Cache};

/// The height of the stock at a point, after entry `at` of the list.
fn height(t: &crate::timeline::Timeline, at: usize, [x, y]: [f64; 2]) -> f32 {
    let shot = &t.snapshots[at + 1];
    shot.heights[(y / t.cell) as usize * t.nx + (x / t.cell) as usize]
}

/// A turn ends a file; the file after it says the side in its header and
/// its name; the file before it is the one it is without the turn, but for
/// its side, in its name and in one line of its header.
#[test]
fn a_turn_ends_a_file_and_the_file_after_it_says_the_side() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 1, 1.0), contour("c", 0, Vec::new())]);
    let t = timeline(&p).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    assert_eq!(t.files.len(), 2);
    let after = t.files[1].built.as_ref().unwrap();
    assert_eq!(after.file_name, "Test-board-03-side-2-stock.cnc");
    assert!(after.gcode.contains("(Side 2 up, turned over about Y: the left edge is now on the right)"));
    assert!(after.gcode.lines().next().unwrap().contains("03 side 2 stock"));
    let alone = timeline(&board(vec![pocket("a", 0, 1.0)])).unwrap();
    let (was, now) = (alone.files[0].built.as_ref().unwrap(), t.files[0].built.as_ref().unwrap());
    assert_eq!(without_side_one(&now.gcode), was.gcode);
    assert_eq!((now.file_name.as_str(), was.file_name.as_str()), ("Test-board-01-side-1-a.cnc", "Test-board-01-a.cnc"));
    assert!(now.gcode.lines().next().unwrap().contains("01 side 1 a"), "{}", now.gcode.lines().next().unwrap());
    // Exported, the same; across the turn, not one file.
    let mut cache = Cache::default();
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let b = export(&p, &ids(&["b"]), &mut cache).unwrap();
    assert_eq!(b.file_name, "Test-board-03-side-2-b.cnc");
    assert!(b.gcode.contains("(Side 2 up,"));
    assert!(export(&p, &ids(&["a", "b"]), &mut cache).is_err());
    // The same twice.
    assert_eq!(timeline(&p).unwrap().files[1].built.as_ref().unwrap().gcode, after.gcode);
}

/// After a turn the side up is the face underneath, uncut where nothing cut
/// through to it: a cut there lowers it where the material's place lies as
/// it lies, and not where it was drawn.
#[test]
fn after_a_turn_the_side_up_is_cut_where_the_material_lies() {
    let p = board(vec![pocket("a", 1, 2.0), turn("t", Axis::Y), pocket("b", 1, 1.0)]);
    let t = timeline(&p).unwrap();
    // The L's upright, 40 to 47 across as drawn, is 13 to 20 turned over.
    assert!(height(&t, 0, [43.5, 20.0]) < -1.9);
    assert!(t.snapshots[2].heights.iter().all(|z| *z == 0.0), "the face underneath, uncut");
    assert!((height(&t, 2, [16.5, 20.0]) + 1.0).abs() < 1e-3);
    assert_eq!(height(&t, 2, [43.5, 20.0]), 0.0);
}

/// A facing that takes what stands above the surface from the list does
/// not count what was glued in on the other side.
#[test]
fn a_facing_after_a_turn_does_not_count_a_glue_up_before_it() {
    let mut p = crate::build::tests::vcarve_project(true);
    p.steps.push(step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() }));
    let face = step(
        "face",
        vec![0, 1],
        Task::Facing {
            depth: 0.0,
            start_depth: 0.0,
            above: 0.0,
            above_auto: true,
            margin: 2.0,
            margin_auto: true,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            stop: Default::default(),
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        },
    );
    p.steps.push(face.clone());
    let before = crate::build::facing_start(&p, "face").unwrap().1;
    assert!(before > 1.0, "{before}");
    p.steps.insert(2, turn("t", Axis::X));
    assert_eq!(crate::build::facing_start(&p, "face").unwrap().1, 0.0);
}

/// An inlay's pocket, glue-up and sawing are made on one side: a turn
/// between them is said on the glue-up and the sawing, which are not done.
#[test]
fn an_inlay_over_a_turn_is_refused_on_its_glue_up_and_sawing() {
    let mut p = crate::build::tests::vcarve_project(true);
    p.steps.push(turn("t", Axis::Y));
    p.steps.push(step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() }));
    p.steps.push(step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave: 0.5 }));
    let t = timeline(&p).unwrap();
    for at in [2, 3] {
        let errors = &t.steps[at].errors;
        assert!(errors.len() == 1 && errors[0].starts_with("A turn stands between the pocket of"), "{errors:?}");
    }
    assert!(t.glued.is_empty());
}

/// The cuts after a turn are held against the part as the side up sees it:
/// a pocket from side 2 over the part cuts its underside, said on the step
/// and on side 2, where it is in the drawing. Before the turn all is as it
/// was, and a list with no turn says no side.
#[test]
fn cuts_after_a_turn_are_held_against_the_part_as_the_side_up_sees_it() {
    use crate::model::fixtures::plate_with_pocket;
    use crate::timeline::tests::{maps_of, on_block};
    let before = on_block(vec![pocket("a", 0, 1.0)]);
    let after = on_block(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 0, 1.0)]);
    let maps = maps_of(&before, &[(1, plate_with_pocket())]);
    let was = timeline_with(&before, &mut Cache::default(), Some(&maps)).unwrap();
    let now = timeline_with(&after, &mut Cache::default(), Some(&maps)).unwrap();
    assert!(now.steps[0].against[0].cut_into.is_some(), "the cut before the turn is held");
    assert_eq!(now.steps[0].against, was.steps[0].against);
    // Pocket 0, 5 to 35 across as drawn, lies over the part at 5 to 45 turned over too.
    let cut = now.steps[2].against[0].cut_into.expect("the cut from side 2 is held");
    assert!(cut.at[0] >= 5.0 && cut.at[0] <= 35.0 && cut.at[1] >= 5.0 && cut.at[1] <= 25.0, "{cut:?}");
    let part = &now.models[0];
    let sides = &part.turned.sides;
    assert_eq!(sides.iter().map(|s| s.side).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(sides[0].drawn.as_ref().map(|w| w.step_id.as_str()), Some("a"));
    assert_eq!(sides[1].drawn.as_ref().map(|w| w.step_id.as_str()), Some("b"));
    assert!(now.snapshots[3].against.iter().any(|v| !v.is_nan()), "the difference after the turn");
    assert!(was.models[0].turned.sides.is_empty() && was.models[0].turned.left_between.is_none());
    assert!(was.snapshots.iter().all(|shot| shot.below.is_none()));
    let json = serde_json::to_value(&was.models[0]).unwrap();
    assert!(json.get("sides").is_none() && json.get("leftBetween").is_none() && json.get("notHeld").is_none());
    assert!(serde_json::to_value(part).unwrap().get("sides").is_some());
}
