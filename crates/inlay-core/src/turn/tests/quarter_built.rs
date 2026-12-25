//! What is built on a lie a quarter turn brings: a spin half round, as the
//! two turns over; a spin a quarter round and a turn onto an edge turn the
//! stock; a step on the material spun so is built, and with an edge up a
//! step on drawn shapes is refused in words, as an edge has no page to draw
//! on yet.

use super::builds::moves;
use super::*;
use crate::against::{Grid, Maps, ModelMap};
use crate::build::{build, Part};
use crate::locate::With;
use crate::project::{Layer, OriginZ, PlacedModel, Up};
use crate::timeline::{timeline, timeline_with, Cache, Timeline};

/// The quarter turns that stand the material on an edge.
const NOT_BUILT: [(Axis, u16); 4] = [(Axis::X, 90), (Axis::X, 270), (Axis::Y, 90), (Axis::Y, 270)];

fn by(id: &str, about: Axis, angle: u16) -> crate::project::Step {
    step(id, Vec::new(), Task::Turn(Turn::by(about, angle)))
}

/// What refuses a step on drawn shapes with `edge` up.
fn drawn_on(edge: Face) -> String {
    format!(
        "An edge has no page to draw on yet: drawn shapes are not cut with {} up. Choose the part's shapes seen from {}, which can be cut, or move the step.",
        edge.words(),
        edge.words()
    )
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

/// A quarter turn that stands the material on an edge is done and says
/// nothing; a step on drawn shapes with the edge up is refused in words and
/// cuts nothing; turned back, a step is built again. Nothing was cut at right angles to the face
/// first up, so the stock at the end is that of the list without the turns
/// and the step between, to the bit, and the first file cuts the same moves.
#[test]
fn a_turn_onto_an_edge_is_done_and_refuses_only_the_steps_on_it() {
    let without = timeline(&board(vec![pocket("a", 1, 2.0), pocket("c", 0, 1.0)])).unwrap();
    let alone = timeline(&board(vec![pocket("a", 1, 2.0)])).unwrap();
    for (about, angle) in NOT_BUILT {
        let p = board(vec![pocket("a", 1, 2.0), by("t", about, angle), pocket("b", 0, 1.0), by("back", about, 360 - angle), pocket("c", 0, 1.0)]);
        // Back as it first lay after the second turn.
        assert_eq!(lies(&p)[3], Lie::FIRST);
        let on = drawn_on(lies(&p)[2].up());
        let on = on.as_str();
        let t = timeline(&p).unwrap();
        for (at, errors) in [(0, &[][..]), (1, &[][..]), (2, &[on][..]), (3, &[][..]), (4, &[][..])] {
            assert_eq!(t.steps[at].errors, errors, "{about:?} {angle} {at}");
            assert!(t.steps[at].problems.is_empty(), "{about:?} {angle} {at}");
            assert_eq!(refusals(&p, at), errors, "{about:?} {angle} {at}");
        }
        assert_eq!(build(&p, "b", Part::Pocket).unwrap_err(), [on], "{about:?} {angle}");
        // Stood on the edge, the stock is handed out as it lies; the step on it cut nothing.
        let size = lies(&p)[1].size(crate::views::size_of(&p));
        assert_eq!(t.snapshots[2].thickness, size[2], "{about:?} {angle}");
        assert_eq!(t.snapshots[3], t.snapshots[2], "{about:?} {angle}");
        assert_eq!(t.snapshots.last().unwrap().heights, without.snapshots.last().unwrap().heights, "{about:?} {angle}");
        assert!(t.snapshots.last().unwrap().underside.as_ref().unwrap().iter().all(|&u| u == -6.0), "{about:?} {angle}");
        let file = |t: &Timeline| t.files[0].built.as_ref().map(|b| moves(b));
        assert_eq!(file(&t), file(&alone), "{about:?} {angle}");
    }
}

/// A spin a quarter round turns the stock and says nothing; a step on the
/// material spun so is built and cuts its shape at its place in the
/// material, and the turns after it are done. Spun back, the stock at the
/// end is that of the list without the spins, cell for cell within a hair.
#[test]
fn a_spin_a_quarter_round_turns_the_stock_and_a_step_on_it_is_built() {
    let without = timeline(&board(vec![pocket("a", 1, 2.0), pocket("b", 0, 1.0), pocket("c", 0, 1.0)])).unwrap();
    for angle in [90, 270] {
        let p = board(vec![pocket("a", 1, 2.0), by("t", Axis::Z, angle), pocket("b", 0, 1.0), by("back", Axis::Z, 360 - angle), pocket("c", 0, 1.0)]);
        let t = timeline(&p).unwrap();
        for at in 0..5 {
            assert!(t.steps[at].errors.is_empty(), "{angle} {at}: {:?}", t.steps[at].errors);
            assert!(t.steps[at].problems.is_empty(), "{angle} {at}");
            assert!(refusals(&p, at).is_empty(), "{angle} {at}");
        }
        assert!(build(&p, "b", Part::Pocket).is_ok(), "{angle}");
        // The step on the spun material cut, on the grid as it lies.
        assert_ne!(t.snapshots[3], t.snapshots[2], "{angle}");
        assert_eq!((t.snapshots[2].nx, t.snapshots[2].ny), (t.ny, t.nx), "{angle}");
        let (got, want) = (&t.snapshots.last().unwrap().heights, &without.snapshots.last().unwrap().heights);
        assert_eq!(got.len(), want.len());
        let off = got.iter().zip(want).filter(|(a, b)| (**a - **b).abs() > 1e-4).count();
        assert_eq!(off, 0, "{angle}");
        // Nothing underneath was cut: after a turn the face underneath is seen, whole.
        assert!(t.snapshots.last().unwrap().underside.as_ref().unwrap().iter().all(|&u| u == -6.0), "{angle}");
    }
}

/// Spun on the bed the material has the face first up or underneath up; a
/// quarter turn about X or Y stands it on an edge, from either face.
#[test]
fn a_quarter_turn_about_x_or_y_stands_the_material_on_an_edge() {
    let over = Lie::FIRST.turned(Turn::over(Axis::Y));
    for first in [Lie::FIRST, over] {
        for angle in [90, 180, 270] {
            let lie = first.turned(Turn::by(Axis::Z, angle));
            assert!(!unbuilt::on_edge(lie), "{angle}");
        }
        assert!(!unbuilt::on_edge(first));
    }
    for (about, angle) in NOT_BUILT {
        for first in [Lie::FIRST, over] {
            let lie = first.turned(Turn::by(about, angle));
            assert!(unbuilt::on_edge(lie), "{about:?} {angle}");
        }
    }
}

/// After a turn over, a quarter turn onto an edge is done: the sides before
/// keep what they cut, and a step on drawn shapes on the edge is refused and
/// cuts nothing. A spin a quarter round after it is done, and the step after
/// the spin is built.
#[test]
fn a_turn_onto_an_edge_after_a_turn_over_keeps_the_sides_before() {
    let before = board(vec![pocket("a", 1, 2.0), turn("t", Axis::Y), pocket("b", 0, 1.0)]);
    let was = timeline(&before).unwrap();
    for (about, angle) in NOT_BUILT {
        let mut p = before.clone();
        p.steps.extend([by("q", about, angle), pocket("c", 1, 1.0)]);
        let t = timeline(&p).unwrap();
        assert!(t.steps[..4].iter().all(|w| w.errors.is_empty() && w.problems.is_empty()), "{about:?} {angle}");
        assert_eq!(t.steps[4].errors, [drawn_on(lies(&p)[4].up())], "{about:?} {angle}");
        assert_eq!(t.snapshots[..4], was.snapshots[..4], "{about:?} {angle}");
        assert_eq!(t.snapshots[5], t.snapshots[4], "{about:?} {angle}");
        assert!(refusals(&p, 2).is_empty());
    }
    // A spin after it is done; the step on the spun material is built.
    for angle in [90, 270] {
        let mut p = before.clone();
        p.steps.extend([by("q", Axis::Z, angle), pocket("c", 1, 1.0)]);
        let t = timeline(&p).unwrap();
        assert!(t.steps.iter().all(|w| w.errors.is_empty()), "{angle}");
        assert_ne!(t.snapshots[5], t.snapshots[4], "{angle}");
    }
    // A suppressed quarter turn does nothing.
    let mut p = before.clone();
    p.steps.extend([by("q", Axis::X, 90), pocket("c", 1, 1.0)]);
    p.steps[3].suppressed = true;
    assert!(refusals(&p, 4).is_empty());
    assert!(timeline(&p).unwrap().steps.iter().all(|w| w.errors.is_empty()));
}

/// A plate set in the material, checked: on a side that stands on an edge
/// the part is not checked, and the part says so in a line; what the sides
/// before said of it is as the list without the turn says it; with an edge
/// up at the end, what is left between and what still joins go unsaid, in
/// a line; what the stock holds over the part from the face first up is
/// said as before.
#[test]
fn a_part_is_not_checked_on_an_edge_and_says_so() {
    let mut p = board(Vec::new());
    p.machine.travel = [p.machine.travel[0].max(70.0), p.machine.travel[1].max(50.0)];
    let placed = PlacedModel {
        id: 1,
        fingerprint: format!("{:064x}", 1),
        name: "part 1".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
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
            let why = format!("{about:?} {angle} {at}");
            let mut steps = head.clone();
            steps.insert(at, by("q", about, angle));
            steps.push(pocket("c", 1, 1.0));
            let t = run(steps);
            let kept = run(head[..at].to_vec());
            let (got, was) = (&t.models[0], &kept.models[0]);
            assert_eq!((got.end, &got.places), (was.end, &was.places), "{why}");
            // The sides on an edge: side 2 and on where the list begins with the quarter turn.
            let stood = if at == 0 { "side 2, side 3" } else { "side 3" };
            let lines = [format!("{}: {stood}.", crate::between::end::NOT_CHECKED_ON_EDGE), crate::between::end::NOT_SAID_ON_EDGE.to_string()];
            assert_eq!(got.turned.not_said, lines, "{why}");
            assert!(got.turned.left_between.is_none() && got.turned.still_joined.is_none(), "{why}");
            let sides = &got.turned.sides;
            let edges = sides.iter().filter(|s| !matches!(s.face, Some(Face::Top | Face::Bottom)));
            assert!(edges.clone().count() > 0 && edges.into_iter().all(|s| s.tied.is_none() && s.drawn.is_none() && s.end.is_none()), "{why}");
            if at == 3 {
                assert_eq!(sides[..2], was.turned.sides[..], "{why}");
                assert!(!matches!(sides[2].face, Some(Face::Top | Face::Bottom)), "{why}");
            }
            // No step on the edge is checked.
            assert!(t.steps.iter().skip(at).all(|w| w.against.is_empty()), "{why}");
        }
    }
}

/// The steps of the list with an edge up: only a step on drawn shapes on an
/// edge is refused for it; the turns and every step on the face first up or
/// underneath are built.
#[test]
fn only_a_step_on_drawn_shapes_on_an_edge_is_refused() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 0, 1.0), by("q", Axis::X, 90), pocket("c", 0, 1.0), turn("u", Axis::Y), pocket("d", 0, 1.0)]);
    for at in [0, 1, 2, 3, 5] {
        assert!(refusals(&p, at).is_empty() && unbuilt::refusal(&p, at).is_none(), "{at}");
    }
    assert_eq!(refusals(&p, 4), [drawn_on(Face::Back)]);
    assert!(unbuilt::refusal(&p, 4).is_none());
    // About Y after the quarter turn about X: still on an edge.
    assert_eq!(lies(&p)[6].up(), Face::Front);
    assert_eq!(refusals(&p, 6), [drawn_on(Face::Front)]);
    assert!(unbuilt::by_hand(&p, 3).is_none());
    assert_eq!(stretches(&p), vec![0, 1, 1, 2, 2, 3, 3]);
    let t = timeline(&p).unwrap();
    for at in [0, 1, 2, 3, 5] {
        assert!(t.steps[at].errors.is_empty(), "{at}: {:?}", t.steps[at].errors);
    }
    // A list whose turns are all built holds nothing back.
    let built = board(vec![by("z", Axis::Z, 180), pocket("a", 0, 1.0), turn("t", Axis::X), pocket("b", 0, 1.0)]);
    assert!((0..4).all(|at| refusals(&built, at).is_empty()));
}

/// The origin of a step on an edge or on the material spun a quarter round,
/// as of the turn that brings it, is found on the corner, and what an error
/// in the stock's size does there is said in words to be not worked out:
/// no share is given, as none worked out for a turn over holds there. With
/// the material stood on any edge, spun either way, or tipped and spun, the
/// same. After a spin half round, all of it along both axes, as worked out.
#[test]
fn the_origin_of_a_step_on_an_edge_is_found_on_the_corner() {
    use crate::locate::{found_again, FoundBy, Share, NOT_WORKED_OUT};
    let not_worked_out = |found: &crate::locate::FoundAgain, why: &str| {
        assert_eq!((found.by, found.size_error, found.words.as_str()), (FoundBy::Corner, None, NOT_WORKED_OUT), "{why}");
        assert!(found.refused.is_empty() && found.locator.is_none(), "{why}");
        let json = serde_json::to_value(found).unwrap();
        assert!(json.get("sizeError").is_none(), "{why}: {json}");
    };
    let quarters = [vec![(Axis::X, 90)], vec![(Axis::X, 270)], vec![(Axis::Y, 90)], vec![(Axis::Y, 270)], vec![(Axis::Z, 90)], vec![(Axis::Z, 270)], vec![(Axis::X, 90), (Axis::Z, 90)]];
    for moves in quarters {
        let why = format!("{moves:?}");
        let mut p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 0, 1.0)]);
        p.steps.extend(moves.iter().enumerate().map(|(k, &(about, angle))| by(&format!("q{k}"), about, angle)));
        p.steps.push(pocket("c", 0, 1.0));
        let found = found_again(&p);
        // Turned over, worked out as before.
        assert_eq!((found[2].by, found[2].size_error.map(|e| (e.x, e.y))), (FoundBy::Corner, Some((Share::All, Share::None))), "{why}");
        for at in 3..p.steps.len() {
            not_worked_out(&found[at], &format!("{why} {at}"));
        }
    }
    // After a spin half round, the corner, with all of an error in the
    // stock's size along both axes.
    let spun = board(vec![pocket("a", 0, 1.0), by("z", Axis::Z, 180), pocket("b", 0, 1.0)]);
    let found = found_again(&spun);
    assert_eq!(found[2].by, FoundBy::Corner);
    let error = found[2].size_error.unwrap();
    assert_eq!((error.x, error.y), (Share::All, Share::All));
    // Pin holes before a quarter turn are refused: the side after it is not
    // found on them, and its corner is not worked out.
    let pinned = crate::locate::tests::plate(vec![crate::locate::tests::locate("pins", vec![4], With::Pins, "t-d41"), by("t", Axis::Z, 90), pocket("b", 0, 1.0)]);
    let found = found_again(&pinned);
    not_worked_out(&found[2], "on pins refused");
}

/// A glue-up, a sawing off and an inlay's step refused with an edge up, or
/// after a cut standing on an edge, has no origin said, and why is given:
/// the refusal's words, not a turn not built.
#[test]
fn a_step_refused_as_the_material_lies_has_no_origin_said() {
    use crate::locate::{found_again, FoundBy, NOT_SAID_REFUSED};
    use crate::turn::unbuilt::{AFTER_EDGE, ON_EDGE};
    let inlay = |turns: Vec<crate::project::Step>| {
        let mut p = crate::build::tests::backer_project();
        let j = p.steps[0].clone();
        p.steps = turns;
        p.steps.extend([j, step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() }), step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave: 0.0 })]);
        p
    };
    for (turns, refused) in [(vec![by("q", Axis::X, 90)], ON_EDGE), (vec![by("q", Axis::Y, 270), pocket("c", 0, 1.0), by("back", Axis::Y, 90)], AFTER_EDGE)] {
        let p = inlay(turns);
        let found = found_again(&p);
        let first = p.steps.len() - 3;
        for at in first..p.steps.len() {
            let f = &found[at];
            assert_eq!((f.by, f.size_error, f.words.as_str()), (FoundBy::Nothing, None, NOT_SAID_REFUSED), "{at}");
            assert_eq!(f.refused, [refused], "{at}");
        }
    }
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
    assert_eq!(sides[2].face, Some(Face::Left));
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
        // Onto a lie no turn over reaches: the side, then where it ends up.
        let header = FileSide::of(&q, 2).header(true);
        assert_eq!(header[..2], ["Side 2 up".to_string(), crate::turn::moves::ends(lies(&q)[2])], "{about:?} {angle}");
    }
    // With Z0 on the bed, no such line.
    p.base.origin.z = OriginZ::Bed;
    assert_eq!(line(&p, 2), None);
}

/// Locating holes after a quarter turn, onto an edge or spun on the bed,
/// are refused in words, and so is a step whose file is measured from a
/// locator hole with a quarter turn above it; before a quarter turn, and
/// after turns over and a spin half round, they are built as before.
#[test]
fn locating_after_a_quarter_turn_is_refused() {
    use crate::locate::tests::{locate, plate, turned};
    for (about, angle) in [(Axis::X, 90), (Axis::X, 270), (Axis::Y, 90), (Axis::Y, 270), (Axis::Z, 90), (Axis::Z, 270)] {
        let why = format!("{about:?} {angle}");
        let after = plate(vec![by("q", about, angle), locate("holes", vec![4], With::Probe, "t-d41")]);
        assert_eq!(refusals(&after, 1), [unbuilt::LOCATING_AFTER], "{why}");
        let t = timeline(&after).unwrap();
        assert_eq!(t.steps[1].errors, [unbuilt::LOCATING_AFTER], "{why}");
        assert_eq!(t.snapshots[2], t.snapshots[1], "{why}: the holes cut nothing");
        let before = plate(vec![locate("holes", vec![4], With::Probe, "t-d41"), by("q", about, angle), pocket("b", 1, 1.0)]);
        assert!(refusals(&before, 0).is_empty(), "{why}");
        // Measured from the hole after a turn over, with the quarter turn
        // above: refused on the step, not on the turn.
        let measured = plate(vec![
            locate("holes", vec![2, 3], With::Probe, "t-d6"),
            by("q", about, angle),
            turned("t", Axis::Y, 2, Some(3)),
            pocket("b", 1, 1.0),
        ]);
        assert!(refusals(&measured, 3).contains(&unbuilt::MEASURED_AFTER.to_string()), "{why}: {:?}", refusals(&measured, 3));
        assert!(unbuilt::locating(&measured, 2).is_none(), "{why}");
    }
    // After turns over and a spin half round, as before.
    for turn in [Turn::over(Axis::X), Turn::over(Axis::Y), Turn::by(Axis::Z, 180)] {
        let p = plate(vec![step("q", Vec::new(), Task::Turn(turn)), locate("holes", vec![4], With::Probe, "t-d41"), pocket("b", 1, 1.0)]);
        assert!(unbuilt::locating(&p, 1).is_none() && unbuilt::locating(&p, 2).is_none(), "{turn:?}");
    }
    let measured = plate(vec![locate("holes", vec![2, 3], With::Probe, "t-d6"), turned("t", Axis::Y, 2, Some(3)), pocket("b", 1, 1.0)]);
    assert!(unbuilt::locating(&measured, 2).is_none());
    // A suppressed quarter turn counts for nothing.
    let mut p = plate(vec![by("q", Axis::X, 90), locate("holes", vec![4], With::Probe, "t-d41")]);
    p.steps[0].suppressed = true;
    assert!(unbuilt::locating(&p, 1).is_none());
}
