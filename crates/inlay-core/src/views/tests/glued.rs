//! What a turn and a cut say of pieces glued in.

use super::*;
use crate::project::Task;
use crate::sim::ProblemKind;
use crate::turn::tests::step;

/// The inlay on a backer, 6 thick: a 4 mm board in 2 mm pockets of both
/// shapes, glued in, then `more`.
fn glued_in(more: Vec<Step>) -> Project {
    let mut p = crate::build::tests::backer_project();
    p.base.thickness = 6.0;
    p.steps.push(step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() }));
    p.steps.extend(more);
    p
}

fn saw(leave: f64) -> Step {
    step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave })
}

/// The problems of a step of a kind.
fn of_kind(went: &StepRun, kind: ProblemKind) -> Vec<&SimProblem> {
    went.problems.iter().filter(|p| p.kind == kind).collect()
}

/// Turned with the backer standing proud, the stock would not lie flat: the
/// turn says how far it stands, and the list goes on with the stock as said.
/// Sawn off flush first, nothing is said; sawn leaving some, that much.
#[test]
fn a_turn_with_a_backer_standing_proud_says_it_would_not_lie_flat() {
    for (more, stands) in [(vec![], Some("2")), (vec![saw(0.5)], Some("0.5")), (vec![saw(0.0)], None)] {
        let mut steps = more;
        steps.push(turn("t", Axis::Y));
        steps.push(pocket("after", 0, 1.0));
        let p = glued_in(steps);
        let (t, _) = through(&p);
        let turned = went(&t, "t");
        assert!(turned.errors.is_empty(), "{:?}", turned.errors);
        let said = of_kind(turned, ProblemKind::NotFlat);
        match stands {
            Some(how_far) => {
                assert_eq!(said.len(), 1, "{:?}", turned.problems);
                assert_eq!(said[0].line, 0);
                assert_eq!(
                    said[0].message,
                    format!("material stands {how_far} mm above side 1, the face the turn puts down: the stock would not lie flat. Saw or face it off before the turn.")
                );
            }
            None => assert!(turned.problems.is_empty(), "{:?}", turned.problems),
        }
        // The list goes on after it.
        let after = went(&t, "after");
        assert!(after.errors.is_empty() && after.part.as_ref().unwrap().is_ok());
        assert!(t.snapshots.last().unwrap().heights.iter().any(|&z| z < -0.99));
    }
}

/// A cut from side 2 that reaches the piece glued in from side 1 says so on
/// its line, and what it leaves of the piece is not worked out; one that
/// stops short of the pocket the piece rests in says nothing.
#[test]
fn a_cut_from_side_two_that_reaches_a_piece_glued_in_from_side_one_says_so() {
    for (depth, reaches) in [(4.2, true), (4.0, true), (3.5, false)] {
        let p = glued_in(vec![saw(0.0), turn("t", Axis::Y), pocket("under", 0, depth)]);
        let (t, _) = through(&p);
        let under = went(&t, "under");
        let said = of_kind(under, ProblemKind::GluedIn);
        if reaches {
            assert_eq!(said.len(), 1, "{depth}: {:?}", under.problems);
            assert!(said[0].message.starts_with("reaches a piece glued in from side 1, "), "{}", said[0].message);
            assert!(said[0].message.ends_with("what is left of it there is not worked out"));
            let past = if depth > 4.1 { "0.2 mm past" } else { "0 mm past" };
            assert!(said[0].message.contains(past), "{}", said[0].message);
            // On a line of the step's stretch of its file, that cuts that deep.
            let file = t.files[under.file.unwrap()].built.as_ref().unwrap();
            let line = file.gcode.lines().nth(said[0].line as usize - 1).unwrap();
            assert!(line.starts_with("G1") || line.starts_with("G2") || line.starts_with("G3"), "{line}");
            assert!(under.segments.iter().any(|s| s.line == said[0].line));
            assert!(t.files[under.file.unwrap()].problems.contains(said[0]));
        } else {
            assert!(said.is_empty(), "{depth}: {:?}", under.problems);
        }
        // Nothing else is said of it: the bottom is not reached.
        assert!(of_kind(under, ProblemKind::Bottom).is_empty());
    }
}

/// A shallow contour on a rectangle round the whole board, 1 to 59 across
/// and 1 to 39 up: the box of its moves holds everything, and it cuts only
/// along its line.
fn round_it_all(id: &str) -> Step {
    let mut s = crate::turn::tests::contour(id, 2, Vec::new());
    if let Task::Contour { side, depth, .. } = &mut s.task {
        (*side, *depth) = (crate::project::Side::On, Some(1.0));
    }
    s
}

/// The piece glued in from side 1 is said by the step that reaches it, and
/// by a later one only where it lowers the stock there again: a cut far
/// off, and one whose moves go all round the place without lowering it,
/// say nothing of it. If this fails, every step after the one that reached
/// the piece says it again.
#[test]
fn a_piece_glued_in_is_said_by_the_step_that_reaches_it_and_not_by_later_ones() {
    let mut p = glued_in(vec![
        saw(0.0),
        turn("t", Axis::Y),
        pocket("under", 0, 4.2),
        pocket("far", 1, 1.0),
        round_it_all("around"),
        pocket("same", 0, 4.2),
        pocket("deeper", 0, 4.5),
    ]);
    let design = p.design.as_mut().unwrap();
    let mut all = design.regions[0].clone();
    (all.id, all.outer) = (2, vec![[1.0, 1.0], [59.0, 1.0], [59.0, 39.0], [1.0, 39.0]]);
    design.regions.push(all);
    let (t, _) = through(&p);
    assert_eq!(of_kind(went(&t, "under"), ProblemKind::GluedIn).len(), 1);
    for id in ["far", "around", "same"] {
        let said = of_kind(went(&t, id), ProblemKind::GluedIn);
        assert!(said.is_empty(), "{id}: {said:?}");
    }
    // The round cut's moves do go over the place.
    let around = went(&t, "around");
    let [x, y] = lying(&p, 6, [20.0, 15.0]);
    let xs = around.segments.iter().flat_map(|s| [s.from[0], s.to[0]]);
    let ys = around.segments.iter().flat_map(|s| [s.from[1], s.to[1]]);
    let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (bottom, top) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    assert!(lo < x && x < hi && bottom < y && y < top, "{x} {y}");
    // Deeper there, the piece is reached again.
    let deeper = of_kind(went(&t, "deeper"), ProblemKind::GluedIn);
    assert!(deeper.len() == 1 && deeper[0].message.contains("0.5 mm past"), "{deeper:?}");
}

/// A piece glued in on side 1, the plate turned about X and then about Y:
/// the face first up is up again as side 3, spun half round, and the piece
/// is where the spin puts it, its own material, and a cut there from side 3
/// says nothing of a piece glued in from underneath.
#[test]
fn a_piece_glued_in_on_side_one_is_carried_through_two_turns() {
    let p = glued_in(vec![saw(0.0), turn("t", Axis::X), turn("u", Axis::Y), pocket("again", 0, 1.0)]);
    let (t, cache) = through(&p);
    clean(&t);
    let (glued, spun) = (after(&cache, &p, 2), after(&cache, &p, 4));
    assert_eq!(spun.up(), Face::Top);
    assert_eq!(spun.bodies.len(), 1);
    assert_eq!(spun.bodies[0].face, Face::Top);
    // Its box, spun half round on the grid.
    let (was, now, nx, ny) = (&glued.bodies[0], &spun.bodies[0], glued.map.nx, glued.map.ny);
    assert_eq!((now.w, now.h), (was.w, was.h));
    assert_eq!((now.x0, now.y0), (nx - was.x0 - was.w, ny - was.y0 - was.h));
    let bits = |v: &mut dyn Iterator<Item = &f32>| v.map(|f| f.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&mut now.floor.iter().rev()), bits(&mut was.floor.iter()));
    // In the rectangle and the L's upright as drawn, and off them: whose
    // material the surface is in, as it was glued.
    let cell_of = |stock: &Workpiece, [x, y]: [f64; 2]| (y / stock.map.cell) as usize * stock.map.nx + (x / stock.map.cell) as usize;
    for (place, piece) in [([20.0, 15.0], true), ([10.0, 8.0], true), ([43.5, 30.0], true), ([38.0, 30.0], false), ([58.0, 2.0], false)] {
        let was = glued.owner[cell_of(&glued, place)];
        let now = spun.owner[cell_of(&spun, lying(&p, 4, place))];
        assert_eq!(was, now, "{place:?}");
        assert_eq!(now != 0, piece, "{place:?}");
    }
    // Spun, the rectangle near the lower left lies near the upper right.
    let [x, y] = lying(&p, 4, [20.0, 15.0]);
    assert!(x > 30.0 && y > 20.0, "{x} {y}");
    assert!(of_kind(went(&t, "again"), ProblemKind::GluedIn).is_empty());
}

/// What a turn and a cut say names a side by its number in the list: the
/// backer left standing on side 1 is said by the first turn as above side 1
/// and, the face first up going down again at the third turn, as above
/// side 3; a piece glued in on side 1 and reached from side 4 is glued in
/// from side 1; one glued in on side 3, the face first up again, is glued in
/// from side 3.
#[test]
fn a_turn_and_a_cut_name_the_side_by_its_number_in_the_list() {
    let p = glued_in(vec![turn("t1", Axis::Y), turn("t2", Axis::Y), turn("t3", Axis::Y), pocket("after", 0, 1.0)]);
    let (t, _) = through(&p);
    let stands = |id: &str| of_kind(went(&t, id), ProblemKind::NotFlat).iter().map(|said| said.message.clone()).collect::<Vec<_>>();
    assert!(stands("t1")[0].starts_with("material stands 2 mm above side 1, the face the turn puts down"), "{:?}", stands("t1"));
    assert!(stands("t2").is_empty(), "{:?}", stands("t2"));
    assert!(stands("t3")[0].starts_with("material stands 2 mm above side 3, the face the turn puts down"), "{:?}", stands("t3"));

    let reached = |p: &Project| {
        let (t, _) = through(p);
        let said = of_kind(went(&t, "under"), ProblemKind::GluedIn).iter().map(|said| said.message.clone()).collect::<Vec<_>>();
        assert_eq!(said.len(), 1, "{said:?}");
        said[0].clone()
    };
    let from_four = glued_in(vec![saw(0.0), turn("t1", Axis::Y), turn("t2", Axis::Y), turn("t3", Axis::Y), pocket("under", 0, 4.2)]);
    assert!(reached(&from_four).starts_with("reaches a piece glued in from side 1, 0.2 mm past"), "{}", reached(&from_four));
    let mut on_three = glued_in(vec![saw(0.0), turn("t3", Axis::Y), pocket("under", 0, 4.2)]);
    on_three.steps.splice(0..0, [turn("t1", Axis::Y), turn("t2", Axis::Y)]);
    assert_eq!(crate::turn::side_numbers(&on_three)[2], 3, "the inlay on side 3");
    assert!(reached(&on_three).starts_with("reaches a piece glued in from side 3, 0.2 mm past"), "{}", reached(&on_three));
}
