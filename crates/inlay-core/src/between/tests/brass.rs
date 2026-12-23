//! Material left between two sides: the brass case and its kin.

use super::*;

const SAID: &str = "Stops 0.36 mm short of the cut from side 1, in 2 places: a depth of 3 mm meets it.";

/// The brass case as it should come out, turned over `about`.
fn holds_the_brass_case(about: Axis) {
    let (p, maps) = brass(about, 2.64);
    let t = run(&p, &maps);
    let part = &t.models[0];
    // Each side's check is clean.
    assert_eq!(part.turned.sides.len(), 2);
    for (k, side) in part.turned.sides.iter().enumerate() {
        assert_eq!((side.side, side.side_name.as_str()), (k + 1, ["side 1", "side 2"][k]));
        assert_eq!(side.face, Some([Face::Top, Face::Bottom][k]));
        assert!(side.tied.is_none() && side.drawn.is_none(), "{side:?}");
        let end = side.end.expect("the last side of its face");
        assert!(end.left.is_none() && end.cut_into.is_none() && end.left_sloped.is_none(), "{side:?}");
        assert_eq!(side.places.as_ref().map(|p| p.count), Some(0), "{side:?}");
    }
    assert!(part.tied.is_none() && part.drawn.is_none() && part.end.cut_into.is_none() && part.end.left.is_none(), "{part:?}");
    // What is left between the sides.
    let left = part.turned.left_between.as_ref().expect("left between the sides");
    assert_eq!((left.places, left.thickest, left.between), (2, 0.36, [1, 2]), "{left:?}");
    assert!(inside(left.at, LEFT) || inside(left.at, RIGHT), "{left:?}");
    assert!(left.area > 560.0 && left.area <= 640.0, "{left:?}");
    let last = left.last_cut.as_ref().expect("the later step");
    assert_eq!((last.step_id.as_str(), last.side, last.short_by, last.meets), ("two", 2, 0.36, 3.0));
    assert_eq!(left.largest.len(), 2);
    for place in &left.largest {
        assert!(inside(place.at, LEFT) || inside(place.at, RIGHT), "{place:?}");
        assert_eq!((place.thickest, place.between), (0.36, [1, 2]));
    }
    let ats: Vec<bool> = left.largest.iter().map(|place| inside(place.at, LEFT)).collect();
    assert!(ats.contains(&true) && ats.contains(&false), "one place at each end: {:?}", left.largest);
    // The step that stops short is told, as data and in words; the first is not.
    let two = &t.steps[2];
    assert_eq!(two.warnings.iter().filter(|w| w.starts_with("Stops")).collect::<Vec<_>>(), vec![SAID]);
    let short = two.short_of.as_ref().expect("short of the cut from side 1");
    assert_eq!((short.from_side, short.places, short.short_by, short.meets), (1, 2, 0.36, 3.0));
    assert!(t.steps[0].short_of.is_none() && !t.steps[0].warnings.iter().any(|w| w.starts_with("Stops")));
    // The difference maps hold it, with its bit.
    let shot = t.snapshots.last().unwrap();
    let most = most_between(&shot.against, &shot.against_kinds).expect("left between in the difference");
    assert!((most - 0.36).abs() < 1e-3, "{most}");
    let below = shot.below.as_ref().expect("the face underneath");
    assert_eq!(below.against.len(), shot.against.len());
    let most = most_between(&below.against, &below.kinds).expect("left between seen from below");
    assert!((most - 0.36).abs() < 1e-3, "{most}");
    // Said in the part's JSON, beside what was said before.
    let json = serde_json::to_value(part).unwrap();
    assert_eq!(json["leftBetween"]["lastCut"]["stepId"], "two");
    assert_eq!(json["sides"][1]["sideName"], "side 2");
}

#[test]
fn the_brass_case_turned_about_y_leaves_0_36_between_the_sides() {
    holds_the_brass_case(Axis::Y);
}

#[test]
fn the_brass_case_turned_about_x_leaves_0_36_between_the_sides() {
    holds_the_brass_case(Axis::X);
}

/// Cut to meet, or past, nothing stands between the sides and nothing is said.
fn nothing_left_at(second: f64) {
    let (p, maps) = brass(Axis::Y, second);
    let t = run(&p, &maps);
    let part = &t.models[0];
    assert_eq!(part.turned.left_between, None, "{second}");
    assert_eq!(part.turned.sides.len(), 2);
    assert!(part.turned.sides.iter().all(|side| side.drawn.is_none() && side.tied.is_none()));
    for went in &t.steps {
        assert!(went.short_of.is_none() && !went.warnings.iter().any(|w| w.starts_with("Stops")), "{}: {:?}", went.step_id, went.warnings);
    }
    let shot = t.snapshots.last().unwrap();
    assert_eq!(most_between(&shot.against, &shot.against_kinds), None);
    assert_eq!(shot.below.as_ref().and_then(|below| most_between(&below.against, &below.kinds)), None);
}

#[test]
fn side_2_cut_to_3_leaves_nothing_between() {
    nothing_left_at(3.0);
}

#[test]
fn side_2_cut_to_3_1_leaves_nothing_between() {
    nothing_left_at(3.1);
}

/// A window right through the plate, pocketed from both sides short of each
/// other: what stands in it is the part's, one place.
#[test]
fn a_window_through_the_part_pocketed_short_from_both_sides_is_one_place() {
    let window = [50.0, 25.0, 70.0, 35.0];
    let (p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate_with_window(100.0, 40.0, T, [40.0, 15.0, 60.0, 25.0]))],
        vec![shape(12, window)],
        vec![pocket("one", vec![12], 3.0), turn("t", Axis::Y), pocket("two", vec![12], 2.5)],
    );
    let t = run(&p, &maps);
    let left = t.models[0].turned.left_between.as_ref().expect("left in the window");
    assert_eq!((left.places, left.thickest, left.between), (1, 0.5, [1, 2]), "{left:?}");
    assert!(inside(left.at, window), "{left:?}");
    let last = left.last_cut.as_ref().unwrap();
    assert_eq!((last.step_id.as_str(), last.short_by, last.meets), ("two", 0.5, 3.0));
    assert_eq!(t.steps[2].warnings.iter().filter(|w| w.starts_with("Stops")).collect::<Vec<_>>(), vec!["Stops 0.5 mm short of the cut from side 1, in 1 place: a depth of 3 mm meets it."]);
    assert!(t.models[0].turned.sides.iter().all(|side| side.drawn.is_none()), "{:?}", t.models[0].turned.sides);
}

/// Two parts with a strip between them: the strip is a place of each, and
/// the step that stops short is told of every place once.
#[test]
fn a_place_between_two_parts_is_said_of_each() {
    let middle = [55.0, 10.0, 65.0, 50.0];
    let (p, maps) = material(
        &[
            (placed(1, [10.0, 10.0], [45.0, 40.0, T]), plate(45.0, 40.0, T)),
            (placed(2, [65.0, 10.0], [45.0, 40.0, T]), plate(45.0, 40.0, T)),
        ],
        vec![shape(10, LEFT), shape(11, RIGHT), shape(13, middle)],
        vec![pocket("one", vec![10, 11, 13], 3.0), turn("t", Axis::Y), pocket("two", vec![10, 11, 13], 2.64)],
    );
    let t = run(&p, &maps);
    for (k, ends) in [[LEFT, middle], [middle, RIGHT]].iter().enumerate() {
        let left = t.models[k].turned.left_between.as_ref().expect("left at the part");
        assert_eq!((left.places, left.thickest), (2, 0.36), "{left:?}");
        for end in ends {
            assert_eq!(left.largest.iter().filter(|place| inside(place.at, *end)).count(), 1, "part {k}: {:?}", left.largest);
        }
    }
    let short = t.steps[2].short_of.as_ref().unwrap();
    assert_eq!((short.places, short.short_by, short.meets), (3, 0.36, 3.0));
}

/// The same answers twice, warm and cold, and after an edit of a step above
/// the turn as a cold taking through of the edited list gives them.
#[test]
fn what_is_left_between_is_the_same_warm_and_cold_and_after_an_edit() {
    let (mut p, maps) = brass(Axis::Y, 2.64);
    let mut cache = Cache::default();
    let cold = run_in(&p, &maps, &mut cache);
    let warm = run_in(&p, &maps, &mut cache);
    assert_eq!(cold.models, warm.models);
    assert_eq!(cold.steps, warm.steps);
    assert_eq!(cold.snapshots, warm.snapshots);
    // Side 1 cut to 2.8: 0.56 stands.
    if let Task::Pocket { depth, .. } = &mut p.steps[0].task {
        *depth = 2.8;
    }
    let edited = run_in(&p, &maps, &mut cache);
    let fresh = run(&p, &maps);
    assert_eq!(edited.models, fresh.models);
    assert_eq!(edited.steps, fresh.steps);
    assert_eq!(edited.snapshots, fresh.snapshots);
    let left = edited.models[0].turned.left_between.as_ref().unwrap();
    assert_eq!((left.thickest, left.last_cut.as_ref().unwrap().meets), (0.56, 3.2));
    assert_eq!(edited.steps[2].warnings.iter().filter(|w| w.starts_with("Stops")).count(), 1);
}
