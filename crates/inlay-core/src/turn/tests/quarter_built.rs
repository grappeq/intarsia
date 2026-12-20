//! What is built on a lie a quarter turn brings: a spin half round, as the
//! two turns over; a spin a quarter round turns the stock, and a step on the
//! material spun so is held back in words; an edge up is held back in words,
//! the stock left as it was, until the stock, the drawing and the parts are
//! turned into it.

use super::builds::moves;
use super::*;
use crate::against::{Grid, Maps, ModelMap};
use crate::build::{build, Part};
use crate::locate::With;
use crate::project::{Layer, OriginZ, PlacedModel, Up};
use crate::timeline::{timeline, timeline_with, Cache, Timeline};

/// The quarter turns that stand the material on an edge: the stock is not
/// turned by them.
const NOT_BUILT: [(Axis, u16); 4] = [(Axis::X, 90), (Axis::X, 270), (Axis::Y, 90), (Axis::Y, 270)];

fn by(id: &str, about: Axis, angle: u16) -> crate::project::Step {
    step(id, Vec::new(), Task::Turn(Turn::by(about, angle)))
}

/// The stock at the end of a list, as the side up sees it: its heights and
/// its underside.
fn end_of(t: &Timeline) -> (Vec<f32>, Option<Vec<f32>>) {
    let shot = t.snapshots.last().unwrap();
    (shot.heights.clone(), shot.underside.as_ref().map(|u| u.to_vec()))
}

/// A spin half round on the bed is built at once: the stock after it, cut
/// on both sides, is the stock after a turn over about X and then about Y,
/// cell for cell, its underside too; the step after it cuts the same moves,
/// and its file says the material lies spun half round.
#[test]
fn a_spin_half_round_is_the_two_turns_over() {
    let spun = board(vec![pocket("a", 1, 2.0), by("t", Axis::Z, 180), pocket("b", 0, 1.0)]);
    let both = board(vec![pocket("a", 1, 2.0), turn("t1", Axis::X), turn("t2", Axis::Y), pocket("b", 0, 1.0)]);
    let (s, b) = (timeline(&spun).unwrap(), timeline(&both).unwrap());
    for t in [&s, &b] {
        for went in &t.steps {
            assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
        }
    }
    assert_eq!(end_of(&s), end_of(&b));
    // The stock after the turn, before the second pocket, too.
    assert_eq!(s.snapshots[2].heights, b.snapshots[3].heights);
    // The step after it: the same moves, a file of side 2 that says the lie.
    let (one, two) = (build(&spun, "b", Part::Pocket).unwrap(), build(&both, "b", Part::Pocket).unwrap());
    assert_eq!(moves(&one), moves(&two));
    assert!(one.gcode.contains("(Side 2 up, spun half round: the left edge is now on the right, the front edge at the back)"), "{}", one.gcode);
    assert!(refusals(&spun, 2).is_empty());
    // Built twice, the same file.
    assert_eq!(build(&spun, "b", Part::Pocket).unwrap().gcode, one.gcode);
}

/// A quarter turn that stands the material on an edge is not built yet: the
/// turn says so as an error, the stock is left as it was, and every step
/// after it is refused in words, whatever lie it stands on. The stock at the
/// end is the stock before the turn, and the list's files there are the
/// files of the list without it.
#[test]
fn a_turn_not_built_leaves_the_stock_as_it_was_and_refuses_what_follows() {
    let before = board(vec![pocket("a", 1, 2.0)]);
    let was = timeline(&before).unwrap();
    for (about, angle) in NOT_BUILT {
        let p = board(vec![pocket("a", 1, 2.0), by("t", about, angle), pocket("b", 0, 1.0), by("back", about, 360 - angle), pocket("c", 0, 1.0)]);
        // Back as it first lay after the second turn.
        assert_eq!(lies(&p)[3], Lie::FIRST);
        let t = timeline(&p).unwrap();
        let turn_words = "Standing the material on an edge is not built yet: the stock is left as it was, and no step after this turn is built.";
        assert_eq!(t.steps[1].errors, [turn_words], "{about:?} {angle}");
        let on = "The material stands on an edge here: a step on an edge is not built yet.";
        assert_eq!(t.steps[2].errors, [on], "{about:?} {angle}");
        assert_eq!(t.steps[3].errors, ["A turn above this one is not built yet: the stock is left as it was."], "{about:?} {angle}");
        assert_eq!(t.steps[4].errors, ["A turn above this step is not built yet: no step after it is built."], "{about:?} {angle}");
        assert!(t.steps.iter().all(|w| w.problems.is_empty()), "{about:?} {angle}");
        // The stock as it was, at the turn and at the end.
        assert_eq!(end_of(&t), end_of(&was), "{about:?} {angle}");
        for at in 2..=5 {
            assert_eq!(t.snapshots[at].heights, was.snapshots[1].heights, "{about:?} {angle} {at}");
        }
        // The same words from a build, before anything else is said.
        for (id, words) in [("b", on), ("c", "A turn above this step is not built yet: no step after it is built.")] {
            assert_eq!(build(&p, id, Part::Pocket).unwrap_err(), [words], "{about:?} {angle} {id}");
        }
        // The first file is the file of the list without the turn, but for
        // what its header says of side 1.
        let file = |t: &Timeline| t.files[0].built.as_ref().map(|b| moves(b));
        assert_eq!(file(&t), file(&was), "{about:?} {angle}");
    }
}

/// A spin a quarter round turns the stock and says nothing; a step on the
/// material spun so is refused in words and cuts nothing, and the turns
/// after it are done. Spun back, a step is built again: the stock at the end
/// is that of the list without the spins and the step between, to the bit.
#[test]
fn a_spin_a_quarter_round_turns_the_stock_and_refuses_only_the_steps_on_it() {
    let without = timeline(&board(vec![pocket("a", 1, 2.0), pocket("c", 0, 1.0)])).unwrap();
    for angle in [90, 270] {
        let p = board(vec![pocket("a", 1, 2.0), by("t", Axis::Z, angle), pocket("b", 0, 1.0), by("back", Axis::Z, 360 - angle), pocket("c", 0, 1.0)]);
        assert_eq!(unbuilt::first(&p), None);
        assert!(matches!(unbuilt::held_back(&p), Cow::Borrowed(_)));
        let t = timeline(&p).unwrap();
        let spun = ["The material lies spun a quarter round here: a step on it is not built yet."];
        for (at, errors) in [(0, &[][..]), (1, &[][..]), (2, &spun[..]), (3, &[][..]), (4, &[][..])] {
            assert_eq!(t.steps[at].errors, errors, "{angle} {at}");
            assert!(t.steps[at].problems.is_empty(), "{angle} {at}");
            assert_eq!(refusals(&p, at), errors, "{angle} {at}");
        }
        assert_eq!(build(&p, "b", Part::Pocket).unwrap_err(), spun, "{angle}");
        // The step on the spun material cut nothing.
        assert_eq!(t.snapshots[3], t.snapshots[2], "{angle}");
        assert_eq!((t.snapshots[2].nx, t.snapshots[2].ny), (t.ny, t.nx), "{angle}");
        assert_eq!(t.snapshots.last().unwrap().heights, without.snapshots.last().unwrap().heights, "{angle}");
        // Nothing underneath was cut: after a turn the face underneath is seen, whole.
        assert!(t.snapshots.last().unwrap().underside.as_ref().unwrap().iter().all(|&u| u == -6.0), "{angle}");
    }
}

/// Whether the stock can be turned into a lie, and whether a step is built
/// on it, asked apart: with the face first up or underneath up the stock
/// is turned, spun or not; a step only where it is not spun a quarter.
#[test]
fn the_stock_is_turned_into_every_lie_with_a_face_up_and_a_step_built_on_fewer() {
    let over = Lie::FIRST.turned(Turn::over(Axis::Y));
    for first in [Lie::FIRST, over] {
        for angle in [90, 180, 270] {
            let lie = first.turned(Turn::by(Axis::Z, angle));
            assert!(unbuilt::can_turn(lie), "{angle}");
            assert_eq!(unbuilt::is_built(lie), angle == 180, "{angle}");
        }
        assert!(unbuilt::can_turn(first) && unbuilt::is_built(first));
    }
    for (about, angle) in NOT_BUILT {
        for first in [Lie::FIRST, over] {
            let lie = first.turned(Turn::by(about, angle));
            assert!(!unbuilt::can_turn(lie) && !unbuilt::is_built(lie), "{about:?} {angle}");
        }
    }
}

/// After a turn over, a quarter turn is held back the same: the stock stays
/// as the turn over left it, and the sides before keep what they cut.
#[test]
fn a_turn_not_built_after_a_turn_over_leaves_the_second_side_as_it_was() {
    let before = board(vec![pocket("a", 1, 2.0), turn("t", Axis::Y), pocket("b", 0, 1.0)]);
    let was = timeline(&before).unwrap();
    for (about, angle) in NOT_BUILT {
        let mut p = before.clone();
        p.steps.extend([by("q", about, angle), pocket("c", 1, 1.0)]);
        let t = timeline(&p).unwrap();
        assert!(t.steps[..3].iter().all(|w| w.errors.is_empty()), "{about:?} {angle}");
        assert_eq!(t.steps[3].errors.len(), 1, "{about:?} {angle}");
        assert_eq!(t.steps[4].errors.len(), 1, "{about:?} {angle}");
        assert_eq!(end_of(&t), end_of(&was), "{about:?} {angle}");
        assert!(refusals(&p, 2).is_empty());
    }
    // A spin after it is done; the step on the spun material is refused.
    for angle in [90, 270] {
        let mut p = before.clone();
        p.steps.extend([by("q", Axis::Z, angle), pocket("c", 1, 1.0)]);
        let t = timeline(&p).unwrap();
        assert!(t.steps[..4].iter().all(|w| w.errors.is_empty()), "{angle}");
        assert_eq!(t.steps[4].errors, ["The material lies spun a quarter round here: a step on it is not built yet."], "{angle}");
        assert_eq!(t.snapshots[5], t.snapshots[4], "{angle}");
    }
    // A suppressed quarter turn does nothing.
    let mut p = before.clone();
    p.steps.extend([by("q", Axis::X, 90), pocket("c", 1, 1.0)]);
    p.steps[3].suppressed = true;
    assert!(refusals(&p, 4).is_empty());
    assert!(timeline(&p).unwrap().steps.iter().all(|w| w.errors.is_empty()));
}

/// A plate set in the material, checked: a list with a quarter turn takes
/// the stock and the check through as the list without the turn and what
/// follows it does, the parts said the same.
#[test]
fn a_turn_not_built_leaves_the_check_of_a_part_as_it_was() {
    let mut p = board(Vec::new());
    p.machine.travel = [p.machine.travel[0].max(70.0), p.machine.travel[1].max(50.0)];
    let placed = PlacedModel {
        id: 1,
        fingerprint: format!("{:064x}", 1),
        name: "part 1".into(),
        body: None,
        up: Up::PlusZ,
        turn: 0.0,
        at: [20.0, 10.0],
        lift: 0.0,
        size: [30.0, 20.0, 6.0],
    };
    let design = p.design.as_mut().unwrap();
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "part 1".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placed.clone()];
    p.validate().unwrap();
    let ring = crate::geom::fixtures::rect(0.0, 0.0, 30.0, 20.0);
    let mut plate = crate::model::fixtures::band(&ring, 6.0, &ring, 0.0);
    plate.extend(crate::model::fixtures::cap(&ring, 6.0));
    plate.extend(crate::model::fixtures::cap_down(&ring, 0.0));
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&plate, &placed, Grid::of(&p).unwrap(), 6.0).unwrap()).unwrap();
    let head = vec![pocket("a", 1, 2.0), turn("t", Axis::Y), pocket("b", 0, 1.0)];
    let run = |steps: Vec<crate::project::Step>| timeline_with(&Project { steps, ..p.clone() }, &mut Cache::default(), Some(&maps)).unwrap();
    for (about, angle) in NOT_BUILT {
        for at in [0, 3] {
            let mut steps = head.clone();
            steps.insert(at, by("q", about, angle));
            steps.push(pocket("c", 1, 1.0));
            let t = run(steps);
            let kept = run(head[..at].to_vec());
            assert_eq!(end_of(&t), end_of(&kept), "{about:?} {angle} {at}");
            assert_eq!(serde_json::to_value(&t.models).unwrap(), serde_json::to_value(&kept.models).unwrap(), "{about:?} {angle} {at}");
        }
    }
}

/// What each step says of the turns where a quarter turn stands: the turn
/// and every step after it refused, alone; the steps above it as before.
#[test]
fn every_step_at_or_after_a_turn_not_built_is_refused_alone() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 0, 1.0), by("q", Axis::X, 90), pocket("c", 0, 1.0), turn("u", Axis::Y), pocket("d", 0, 1.0)]);
    assert_eq!(unbuilt::first(&p), Some(3));
    for at in 0..3 {
        assert!(refusals(&p, at).is_empty() && unbuilt::refusal(&p, at).is_none(), "{at}");
    }
    assert_eq!(refusals(&p, 4), ["The material stands on an edge here: a step on an edge is not built yet."]);
    // About Y after the quarter turn about X: still on an edge.
    assert_eq!(lies(&p)[6].up(), Face::Front);
    assert_eq!(refusals(&p, 6), ["The material stands on an edge here: a step on an edge is not built yet."]);
    assert_eq!(unbuilt::refusal(&p, 5).as_deref(), Some("A turn above this one is not built yet: the stock is left as it was."));
    assert!(unbuilt::by_hand(&p, 3).unwrap().starts_with("Standing the material on an edge is not built yet"));
    // A list whose turns are all built holds nothing back.
    let built = board(vec![by("z", Axis::Z, 180), pocket("a", 0, 1.0), turn("t", Axis::X), pocket("b", 0, 1.0)]);
    assert_eq!(unbuilt::first(&built), None);
    assert!(matches!(unbuilt::held_back(&built), Cow::Borrowed(_)));
    assert!((0..4).all(|at| refusals(&built, at).is_empty()));
    // Held back, the turns from the quarter turn on are not done.
    let held = unbuilt::held_back(&p);
    assert_eq!(stretches(&held), vec![0, 1, 1, 1, 1, 1, 1]);
    assert_eq!(held.steps[2], p.steps[2]);
}

/// The origin of a side after a turn not built is not found: nothing of the
/// material as it lies there is read. A step on the material spun a quarter
/// round is refused, and its origin not found either; the spin itself, which
/// is done, is found on the corner with all of an error in the stock's size
/// along both axes, as nothing finer is worked out for it.
#[test]
fn the_origin_after_a_turn_not_built_is_not_found() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 0, 1.0), by("q", Axis::X, 90), pocket("c", 0, 1.0)]);
    let found = crate::locate::found_again(&p);
    assert_eq!(found[2].by, crate::locate::FoundBy::Corner);
    for at in [3, 4] {
        assert_eq!(found[at].by, crate::locate::FoundBy::Nothing, "{at}");
        assert!(found[at].size_error.is_none() && found[at].locator.is_none());
        assert_eq!(found[at].refused.len(), 1);
    }
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 0, 1.0), by("q", Axis::Z, 90), pocket("c", 0, 1.0)]);
    let found = crate::locate::found_again(&p);
    assert_eq!(found[3].by, crate::locate::FoundBy::Corner);
    let error = found[3].size_error.unwrap();
    assert_eq!((error.x, error.y), (crate::locate::Share::All, crate::locate::Share::All));
    assert_eq!(found[4].by, crate::locate::FoundBy::Nothing);
    assert!(found[4].size_error.is_none() && found[4].locator.is_none());
    assert_eq!(found[4].refused, ["The material lies spun a quarter round here: a step on it is not built yet."]);
    // After a spin half round, the corner, with all of an error in the
    // stock's size along both axes.
    let spun = board(vec![pocket("a", 0, 1.0), by("z", Axis::Z, 180), pocket("b", 0, 1.0)]);
    let found = crate::locate::found_again(&spun);
    assert_eq!(found[2].by, crate::locate::FoundBy::Corner);
    let error = found[2].size_error.unwrap();
    assert_eq!((error.x, error.y), (crate::locate::Share::All, crate::locate::Share::All));
}

/// Pin holes are mirrored about the line of a turn over: before a quarter
/// turn or a spin they are refused in words, and their file is not made;
/// before a turn over they are built as before.
#[test]
fn pin_holes_before_a_turn_that_is_not_a_turn_over_are_refused() {
    let words = "Pin holes are cut beside their mirror about the line of a turn over, about X or Y by 180 degrees: the turn below this step is not one. Cut locator holes for the probe, or put a turn over below it.";
    for (about, angle) in [(Axis::Z, 180), (Axis::Z, 90), (Axis::X, 90), (Axis::Y, 270)] {
        let p = crate::locate::tests::plate(vec![crate::locate::tests::locate("pins", vec![4], With::Pins, "t-d41"), by("t", about, angle), pocket("b", 0, 1.0)]);
        assert_eq!(refusals(&p, 0), [words], "{about:?} {angle}");
        for part in [Part::Pocket, Part::Plug] {
            assert_eq!(build(&p, "pins", part).unwrap_err(), [words], "{about:?} {angle} {part:?}");
        }
    }
    for about in [Axis::X, Axis::Y] {
        let p = crate::locate::tests::plate(vec![crate::locate::tests::locate("pins", vec![4], With::Pins, "t-d41"), turn("t", about), pocket("b", 0, 1.0)]);
        assert!(refusals(&p, 0).is_empty(), "{about:?}");
        assert!(build(&p, "pins", Part::Pocket).is_ok(), "{about:?}");
    }
}

/// What the page reads of each step: the size of the material as it lies,
/// and the turn and the lie in words.
#[test]
fn each_step_says_the_size_of_the_material_as_it_lies() {
    let p = board(vec![pocket("a", 0, 1.0), by("t", Axis::Y, 90), pocket("b", 0, 1.0), by("z", Axis::Z, 90), turn("o", Axis::X)]);
    let sides = step_sides(&p);
    assert_eq!(sides[0].size, [60.0, 40.0, 6.0]);
    assert_eq!(sides[1].size, [6.0, 40.0, 60.0]);
    assert_eq!(sides[2].size, [6.0, 40.0, 60.0]);
    assert_eq!(sides[3].size, [40.0, 6.0, 60.0]);
    assert_eq!(sides[1].turn.as_deref(), Some("turned a quarter about Y: the edge on the left comes up"));
    assert_eq!(sides[2].lie.as_deref(), Some("stood on an edge: the left edge up, the front edge now at the front"));
    assert_eq!(sides[2].face, Face::Left);
    assert_eq!(sides[3].turn.as_deref(), Some("spun a quarter on the bed: the edge on the right goes to the back"));
    let json = serde_json::to_value(&sides[2]).unwrap();
    assert_eq!(json["size"], serde_json::json!([6.0, 40.0, 60.0]));
    assert_eq!(json["face"], "left");
}

/// The header of a file after a turn says the thickness its depths count
/// on as the material lies: on an edge, its width or depth; after a turn
/// over, the line it always was.
#[test]
fn a_file_says_the_thickness_as_the_material_lies() {
    let line = |p: &Project, at: usize| {
        let side = FileSide::of(p, at).header(true);
        side.iter().find(|l| l.starts_with("Its depths count")).cloned()
    };
    let mut p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 0, 1.0)]);
    p.base.origin.z = OriginZ::Top;
    assert_eq!(line(&p, 2).as_deref(), Some("Its depths count on the stock being 6 mm thick, as the project says"));
    for (about, angle, words) in [
        (Axis::X, 90, "Its depths count on the stock being 40 mm thick as it stands, its depth as the project says"),
        (Axis::Y, 270, "Its depths count on the stock being 60 mm thick as it stands, its width as the project says"),
        (Axis::Z, 90, "Its depths count on the stock being 6 mm thick, as the project says"),
    ] {
        let mut q = board(vec![pocket("a", 0, 1.0), by("t", about, angle), pocket("b", 0, 1.0)]);
        q.base.origin.z = OriginZ::Top;
        assert_eq!(line(&q, 2).as_deref(), Some(words), "{about:?} {angle}");
        let lie = lies(&q)[2].words().unwrap();
        assert!(FileSide::of(&q, 2).header(true)[0].ends_with(&lie), "{about:?} {angle}");
    }
    // With Z0 on the bed, no such line.
    p.base.origin.z = OriginZ::Bed;
    assert_eq!(line(&p, 2), None);
}
