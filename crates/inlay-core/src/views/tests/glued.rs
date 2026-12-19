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
