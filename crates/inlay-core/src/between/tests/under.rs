//! The part's underside, as the face underneath sees it after a turn, and
//! the face first up again after a second turn.

use super::*;

/// A drawn shape over the middle of the brass plate.
const OVER: [f64; 4] = [30.0, 20.0, 50.0, 30.0];

/// A cut from side 2 into the part's underside is said on side 2, with its
/// step, where it is in the drawing.
#[test]
fn a_cut_into_the_underside_is_said_on_side_2() {
    let (p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate(100.0, 40.0, T))],
        vec![shape(10, LEFT), shape(14, OVER)],
        vec![pocket("one", vec![10], 1.0), turn("t", Axis::Y), pocket("two", vec![14], 1.0)],
    );
    let t = run(&p, &maps);
    let cut = t.steps[2].against[0].cut_into.expect("cut into the part from underneath");
    assert!((cut.most - 1.0).abs() < 1e-3 && inside(cut.at, OVER), "{cut:?}");
    let part = &t.models[0];
    let sides = &part.turned.sides;
    assert!(sides[0].drawn.is_none(), "{:?}", sides[0]);
    let two = sides[1].drawn.as_ref().expect("said on side 2");
    assert_eq!(two.step_id, "two");
    assert!(inside(two.found.at, OVER), "{two:?}");
    assert!(sides[1].end.unwrap().cut_into.is_some());
    assert_eq!(part.drawn.as_ref().map(|w| w.step_id.as_str()), Some("two"));
    // Not cut from the face first up.
    assert!(part.end.cut_into.is_none(), "{:?}", part.end);
    // The difference of the side up holds the cut; that of the face first
    // up, now underneath, does not.
    let shot = t.snapshots.last().unwrap();
    assert!(shot.against.iter().any(|v| *v < -0.9), "the cut in the side up");
    assert!(shot.below.as_ref().unwrap().against.iter().all(|v| v.is_nan() || *v > -0.01), "nothing cut from the face first up");
}

/// A part lifted off the stock's bottom has material under it: said for
/// side 2, which sees it, and not for side 1.
#[test]
fn material_left_on_the_underside_is_said_for_side_2() {
    let mut lifted = placed(1, [10.0, 10.0], [100.0, 40.0, 5.0]);
    lifted.lift = 1.0;
    let (p, maps) = material(
        &[(lifted, plate(100.0, 40.0, 5.0))],
        vec![shape(10, LEFT)],
        vec![pocket("one", vec![10], 1.0), turn("t", Axis::Y), pocket("two", vec![10], 0.5)],
    );
    let t = run(&p, &maps);
    let sides = &t.models[0].turned.sides;
    assert!(sides[0].end.unwrap().left.is_none(), "{:?}", sides[0]);
    let left = sides[1].end.unwrap().left.expect("left on the underside");
    assert!((left.most - 1.0).abs() < 1e-3, "{left:?}");
    assert!(sides[1].places.as_ref().unwrap().count > 0);
    assert!(t.models[0].end.left.is_none(), "the face first up is clean");
}

/// A plate with a recess in its underside, 2 deep under `RECESS`.
fn plate_with_recess() -> Vec<Triangle> {
    let (outer, inner) = (rect(0.0, 0.0, 100.0, 40.0), rect(40.0, 15.0, 60.0, 25.0));
    let mut part = band(&outer, T, &outer, 0.0);
    part.extend(cap(&outer, T));
    part.extend(band(&outer, 0.0, &inner, 0.0));
    part.extend(band(&inner, 0.0, &inner, 2.0));
    part.extend(cap_down(&inner, 2.0));
    part
}

const RECESS: [f64; 4] = [50.0, 25.0, 70.0, 35.0];

fn into_the_recess(depth: f64) -> Timeline {
    let (p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate_with_recess())],
        vec![shape(10, LEFT), shape(15, RECESS)],
        vec![pocket("one", vec![10], 1.0), turn("t", Axis::X), pocket("two", vec![15], depth)],
    );
    run(&p, &maps)
}

/// The recess underneath is seen from below as a recess: cut 2 deep, it is
/// not cut into; cut 2.5 deep, half a millimetre is.
#[test]
fn a_recess_underneath_is_seen_from_below() {
    let to = into_the_recess(2.0);
    assert!(to.models[0].turned.sides[1].drawn.is_none(), "{:?}", to.models[0].turned.sides[1]);
    assert!(to.steps[2].against[0].cut_into.is_none());
    let past = into_the_recess(2.5);
    let cut = past.models[0].turned.sides[1].drawn.as_ref().expect("cut past the recess");
    assert!((cut.found.most - 0.5).abs() < 1e-3 && inside(cut.found.at, RECESS), "{cut:?}");
}

/// After a second turn over, the face first up is up again, spun half
/// round: a cut into it is held against the part's top and said on side 3,
/// where it is in the drawing.
#[test]
fn after_a_second_turn_side_3_is_held_against_the_top() {
    let (p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate(100.0, 40.0, T))],
        vec![shape(10, LEFT), shape(11, RIGHT), shape(14, OVER)],
        vec![
            pocket("one", vec![10], 1.0),
            turn("t", Axis::Y),
            pocket("two", vec![11], 1.0),
            turn("u", Axis::X),
            pocket("three", vec![14], 1.0),
        ],
    );
    let t = run(&p, &maps);
    let sides = &t.models[0].turned.sides;
    assert_eq!(sides.iter().map(|s| (s.side, s.face)).collect::<Vec<_>>(), vec![(1, Some(Face::Top)), (2, Some(Face::Bottom)), (3, Some(Face::Top))]);
    assert!(sides[0].end.is_none() && sides[0].drawn.is_none(), "side 1 is not the last of its face: {:?}", sides[0]);
    let three = sides[2].drawn.as_ref().expect("said on side 3");
    assert_eq!(three.step_id, "three");
    assert!(inside(three.found.at, OVER), "{three:?}");
    let end = sides[2].end.unwrap().cut_into.expect("the top cut at the end");
    assert!(inside(end.at, OVER), "{end:?}");
    assert!(sides[1].drawn.is_none() && sides[1].end.unwrap().cut_into.is_none());
    // Seen from the face first up, the cut is where it was drawn.
    let cut = t.models[0].end.cut_into.expect("cut from the face first up");
    assert!(inside(cut.at, OVER), "{cut:?}");
    assert_eq!(t.models[0].turned.left_between, None);
}
