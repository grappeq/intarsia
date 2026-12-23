//! A turn as a whole change of lie: its fewest moves, each move's words and
//! where the material ends up, and the header of a file after it.

use super::quarter::all_lies;
use super::*;
use crate::project::OriginZ;
use crate::turn::moves::{ends, fewest, said};

fn mv(about: Axis, angle: u16) -> Move {
    Move { about, angle }
}

/// Each of the nine moves made from the first lie: where a known place of
/// the material comes to (10 from the left edge, 20 from the front edge, 3
/// under the face first up, of a material 120 by 80 by 18), worked out by
/// hand; its words; and where the material ends up. Tip away brings the
/// edge at the front up, tip toward you the one at the back, roll left the
/// one on the right, roll right the one on the left; spin a quarter left
/// brings the edge on the left to the front.
#[test]
fn each_move_goes_the_way_its_words_say() {
    let p = [10.0, 20.0, -3.0];
    for (m, at, words, end) in [
        (mv(Axis::X, 270), [10.0, 15.0, -20.0], "Tip it away: the front edge comes up.", "Up: the front edge. At the front: the face first underneath."),
        (mv(Axis::X, 90), [10.0, 3.0, -60.0], "Tip it toward you: the back edge comes up.", "Up: the back edge. At the front: the face first up."),
        (mv(Axis::Y, 270), [3.0, 20.0, -110.0], "Roll it left: the right edge comes up.", "Up: the right edge. At the front: the front edge."),
        (mv(Axis::Y, 90), [15.0, 20.0, -10.0], "Roll it right: the left edge comes up.", "Up: the left edge. At the front: the front edge."),
        (
            mv(Axis::X, 180),
            [10.0, 60.0, -15.0],
            "Turn it over, front to back: the face first underneath comes up.",
            "Up: the face first underneath. At the front: the back edge.",
        ),
        (
            mv(Axis::Y, 180),
            [110.0, 20.0, -15.0],
            "Turn it over, left to right: the face first underneath comes up.",
            "Up: the face first underneath. At the front: the front edge.",
        ),
        (mv(Axis::Z, 90), [60.0, 10.0, -3.0], "Spin it a quarter left: the left edge comes to the front.", "Up: the face first up. At the front: the left edge."),
        (mv(Axis::Z, 270), [20.0, 110.0, -3.0], "Spin it a quarter right: the right edge comes to the front.", "Up: the face first up. At the front: the right edge."),
        (mv(Axis::Z, 180), [110.0, 60.0, -3.0], "Spin it half round: the back edge comes to the front.", "Up: the face first up. At the front: the back edge."),
    ] {
        let lie = Lie::FIRST.moved(m);
        assert_eq!(lie, Lie::FIRST.turned(Turn::by(m.about, m.angle)), "{m:?}");
        assert_eq!(lie.point(p, SIZE), at, "{m:?}");
        assert_eq!(m.words(Lie::FIRST), words, "{m:?}");
        assert_eq!(ends(lie), end, "{m:?}");
    }
    // Tip away brings up whatever is at the front, named as the material
    // first lay: stood on its back edge, the face first up is at the front.
    let stood = Lie::FIRST.moved(mv(Axis::X, 90));
    assert_eq!(mv(Axis::X, 270).words(stood), "Tip it away: the face first up comes up.");
    assert_eq!(mv(Axis::Z, 90).words(stood), "Spin it a quarter left: the left edge comes to the front.");
    assert_eq!(mv(Axis::Y, 180).words(stood), "Turn it over, left to right: the front edge comes up.");
}

/// The moves of a turn, by the fewest that make it, never more than two.
/// By hand, in the shortest ways there are: every change found by trying
/// every move and every two.
fn shortest(change: Lie) -> usize {
    if change == Lie::FIRST {
        return 0;
    }
    if Move::ALL.iter().any(|m| Lie::FIRST.moved(*m) == change) {
        return 1;
    }
    let two = Move::ALL.iter().any(|a| Move::ALL.iter().any(|b| Lie::FIRST.moved(*a).moved(*b) == change));
    assert!(two, "{change:?} is not two moves away");
    2
}

/// From each of the 24 lies to each of the 24, the fewest moves: made in
/// order from the first lie they give the second, there are as many as the
/// shortest way by trying them all, never more than two, and where two, the
/// first brings up the face that ends up (a tip or a roll, or the turn over
/// left to right for the face underneath) and the second is a spin on the
/// bed. The same moves every time. From any lie, one lie is no move away,
/// nine are one, fourteen are two.
#[test]
fn every_lie_is_reached_from_every_lie_by_its_fewest_moves() {
    let lies = all_lies();
    assert_eq!(lies.len(), 24);
    for from in &lies {
        let mut counts = [0; 3];
        for to in &lies {
            let turn = Turn::between(*from, *to);
            let moves = turn.moves();
            assert_eq!(moves, fewest(turn.change()), "the same twice");
            assert_eq!(moves.iter().fold(*from, |lie, m| from_moved(lie, *m)), *to, "{from:?} to {to:?}: {moves:?}");
            assert_eq!(from.turned(turn), *to);
            assert_eq!(moves.len(), shortest(from.change_to(*to)), "{from:?} to {to:?}: {moves:?}");
            counts[moves.len()] += 1;
            if let [first, then] = moves.as_slice() {
                assert_ne!(first.about, Axis::Z, "{moves:?}");
                assert_eq!(then.about, Axis::Z, "{moves:?}");
                // The first move brings up the face that ends up.
                assert_eq!(from.moved(*first).up(), to.up(), "{moves:?}");
                if from.face_at([0, 0, -1]) == to.up() {
                    assert_eq!(*first, mv(Axis::Y, 180), "{moves:?}");
                }
            }
            // The turn of those moves is the same turn.
            assert_eq!(Turn::of_moves(&moves), turn);
        }
        assert_eq!(counts, [1, 9, 14], "{from:?}");
    }
}

fn from_moved(lie: Lie, m: Move) -> Lie {
    lie.moved(m)
}

/// The mockup's example: stood on the front edge with the left edge at the
/// front is the tip away and then the spin a quarter left, in words.
#[test]
fn a_turn_onto_the_front_edge_then_spun_says_its_two_moves() {
    let to = Lie::FIRST.moved(mv(Axis::X, 270)).moved(mv(Axis::Z, 90));
    let turn = Turn::between(Lie::FIRST, to);
    assert_eq!(turn.moves(), [mv(Axis::X, 270), mv(Axis::Z, 90)]);
    let words: Vec<String> = said(Lie::FIRST, &turn.moves()).into_iter().map(|m| m.words).collect();
    assert_eq!(words, ["Tip it away: the front edge comes up.", "Spin it a quarter left: the left edge comes to the front."]);
    assert_eq!(ends(to), "Up: the front edge. At the front: the left edge.");
    let page = TurnSaid::of(Lie::FIRST, turn);
    assert_eq!(page.ends, "Up: the front edge. At the front: the left edge.");
    assert_eq!((page.moves[1].about, page.moves[1].angle), (Axis::Z, 90));
    // Three moves that come to it are the same turn, said as two.
    let three = Turn::of_moves(&[mv(Axis::Z, 90), mv(Axis::Y, 90), mv(Axis::Z, 180)]);
    let lie = Lie::FIRST.moved(mv(Axis::Z, 90)).moved(mv(Axis::Y, 90)).moved(mv(Axis::Z, 180));
    assert_eq!(three, Turn::between(Lie::FIRST, lie));
    assert!(three.moves().len() <= 2);
    // The step's words, of two moves: each as a turn of one says itself.
    assert_eq!(
        turn.words(),
        "turned a quarter about X: the edge at the front comes up, then spun a quarter on the bed: the edge on the right goes to the back"
    );
}

/// Moves that come to no change are a turn of no moves, which says the
/// material lies as it lay; still a turn, which begins a side and ends a
/// file.
#[test]
fn a_turn_of_no_change_says_the_material_lies_as_it_lay() {
    let back = Turn::of_moves(&[mv(Axis::X, 90), mv(Axis::X, 270)]);
    assert!(back.moves().is_empty());
    assert_eq!(back.change(), Lie::FIRST);
    assert_eq!(back.words(), "turned by hand and back: the material lies as it lay");
    let page = TurnSaid::of(Lie::FIRST, back);
    assert!(page.moves.is_empty());
    assert_eq!(page.ends, "The material lies as it lay. Up: the face first up. At the front: the front edge.");
    let p = board(vec![pocket("a", 0, 1.0), step("t", Vec::new(), Task::Turn(back)), pocket("b", 0, 1.0)]);
    assert_eq!(side_numbers(&p), [1, 2, 2]);
    assert_eq!(crate::timeline::file_numbers(&p), vec![Some(1), None, Some(2)]);
    assert_eq!(FileSide::of(&p, 2).header(true)[0], "Side 2 up, as it first lay");
}

/// Only one turn over about X or Y says the axis of its line: pin holes are
/// mirrored about it. Two quarter turns about X come to a turn over about X.
#[test]
fn only_a_turn_over_says_the_axis_of_its_line() {
    assert_eq!(Turn::over(Axis::X).over_about(), Some(Axis::X));
    assert_eq!(Turn::over(Axis::Y).over_about(), Some(Axis::Y));
    assert_eq!(Turn::of_moves(&[mv(Axis::X, 90), mv(Axis::X, 90)]).over_about(), Some(Axis::X));
    for turn in [Turn::by(Axis::Z, 180), Turn::by(Axis::X, 90), Turn::of_moves(&[mv(Axis::Y, 180), mv(Axis::Z, 90)]), Turn::of_moves(&[])] {
        assert_eq!(turn.over_about(), None, "{turn:?}");
        assert!(!turn.is_over());
    }
    // A spin half round, and the two turns over that make it, keep the axes.
    assert!(Turn::of_moves(&[mv(Axis::X, 180), mv(Axis::Y, 180)]).keeps_the_axes());
    assert!(!Turn::of_moves(&[mv(Axis::Y, 180), mv(Axis::Z, 90)]).keeps_the_axes());
}

/// After a turn onto a lie the turns over and the half spin do not reach,
/// a file's header says the side, where the material ends up, and the
/// moves of the turn that began the side, numbered, each line short; the
/// lies they reach keep the line they had.
#[test]
fn a_file_after_a_turn_onto_an_edge_says_the_moves_in_its_header() {
    let onto = Turn::of_moves(&[mv(Axis::X, 270), mv(Axis::Z, 90)]);
    let mut p = board(vec![pocket("a", 0, 1.0), step("t", Vec::new(), Task::Turn(onto)), pocket("b", 0, 1.0)]);
    p.base.origin.z = OriginZ::Top;
    assert_eq!(
        FileSide::of(&p, 2).header(true),
        [
            "Side 2 up",
            "Up: the front edge. At the front: the left edge.",
            "From side 1, turn it by hand:",
            "1. Tip it away: the front edge comes up.",
            "2. Spin it a quarter left: the left edge comes to the front.",
            "X0 Y0 and Z0 are taken on the stock as it lies now",
            "Its depths count on the stock being 40 mm thick as it stands, its depth as the project says",
        ]
    );
    // The moves of the turn that began the side, from the side before: a
    // spin after it names the faces as the material first lay.
    p.steps.push(step("u", Vec::new(), Task::Turn(Turn::by(Axis::Z, 270))));
    p.steps.push(pocket("c", 0, 1.0));
    let header = FileSide::of(&p, 4).header(true);
    assert_eq!(
        header[..4],
        ["Side 3 up", "Up: the front edge. At the front: the face first underneath.", "From side 2, turn it by hand:", "1. Spin it a quarter right: the face first underneath comes to the front."]
    );
    // Within what a controller shows, and each written as it is, a comment
    // of its own.
    for line in FileSide::of(&p, 2).header(true).iter().chain(&header) {
        assert!(line.len() <= 100, "{line}");
        assert_eq!(crate::post::carvera::comment_line(line), format!("({line})"));
    }
    // A turn of two moves onto a lie a turn over reaches keeps its line.
    let mut q = board(vec![pocket("a", 0, 1.0), step("t", Vec::new(), Task::Turn(Turn::of_moves(&[mv(Axis::Z, 90), mv(Axis::Y, 180), mv(Axis::Z, 90)]))), pocket("b", 0, 1.0)]);
    q.base.origin.z = OriginZ::Top;
    assert_eq!(lies(&q)[2], over(Axis::Y));
    assert_eq!(FileSide::of(&q, 2).header(true)[0], "Side 2 up, turned over about Y: the left edge is now on the right");
}

/// A side on an edge is "side 2" alone in the label its files are named by:
/// no edge. (A file of a side on an edge is named so in
/// `build::tests::turned::through_a_list`.)
#[test]
fn a_side_on_an_edge_is_named_by_its_number_alone() {
    for turn in [Turn::by(Axis::X, 270), Turn::by(Axis::Y, 90), Turn::of_moves(&[mv(Axis::X, 90), mv(Axis::Z, 180)])] {
        let p = board(vec![pocket("a", 0, 1.0), step("t", Vec::new(), Task::Turn(turn)), pocket("b", 0, 1.0)]);
        assert!(unbuilt::on_edge(lies(&p)[2]), "{turn:?}");
        assert_eq!(FileSide::of(&p, 2).label("pocket", true), "side 2 pocket");
        assert_eq!(FileSide::of(&p, 2).header(true)[0], "Side 2 up");
    }
}

/// What the page reads of each step: the faces up and at the front, and of
/// a turn its moves as the file writes them and in words, and where the
/// material ends up.
#[test]
fn each_step_says_the_faces_up_and_at_the_front_and_a_turn_its_moves() {
    let onto = Turn::of_moves(&[mv(Axis::X, 270), mv(Axis::Z, 90)]);
    let p = board(vec![pocket("a", 0, 1.0), step("t", Vec::new(), Task::Turn(onto)), pocket("b", 0, 1.0), turn("o", Axis::Y)]);
    let sides = step_sides(&p);
    assert_eq!((sides[0].up, sides[0].front), (Some(Face::Top), Some(Face::Front)));
    assert_eq!((sides[1].up, sides[1].front, sides[1].face), (Some(Face::Front), Some(Face::Left), Some(Face::Front)));
    assert_eq!((sides[2].up, sides[2].front), (Some(Face::Front), Some(Face::Left)));
    assert!(sides[0].moves.is_none() && sides[0].ends.is_none());
    let json = serde_json::to_value(&sides[1]).unwrap();
    assert_eq!(
        json["moves"],
        serde_json::json!([
            { "about": "x", "angle": 270, "words": "Tip it away: the front edge comes up." },
            { "about": "z", "angle": 90, "words": "Spin it a quarter left: the left edge comes to the front." },
        ])
    );
    assert_eq!(json["ends"], "Up: the front edge. At the front: the left edge.");
    assert_eq!((json["up"].as_str(), json["front"].as_str()), (Some("front"), Some("left")));
    // The turn over after it: about Y as the material lies then, the face
    // underneath, the back edge, comes up.
    let over = serde_json::to_value(&sides[3]).unwrap();
    assert_eq!(over["moves"], serde_json::json!([{ "about": "y", "angle": 180, "words": "Turn it over, left to right: the back edge comes up." }]));
    assert_eq!(over["ends"], "Up: the back edge. At the front: the left edge.");
    assert_eq!(over["turn"], "turned over about Y");
}

/// No words of a move, nor of where the material ends up, name an edge by
/// where it is now as though it were its name: an edge's name is how the
/// material first lay ("the front edge"); where an edge is now is said as a
/// place ("the edge at the back"), and only in a turn's words of old.
#[test]
fn the_words_name_edges_as_the_material_first_lay() {
    let names = ["the face first up", "the face first underneath", "the front edge", "the right edge", "the back edge", "the left edge"];
    for from in all_lies() {
        for m in Move::ALL {
            let words = m.words(from);
            let (_, said) = words.split_once(": ").unwrap();
            let face = said.trim_end_matches(" comes up.").trim_end_matches(" comes to the front.");
            assert!(names.contains(&face), "{words}");
            for place in ["edge at the", "edge on the"] {
                assert!(!words.contains(place), "{words}");
            }
        }
        let end = ends(from);
        assert!(!end.contains("edge at the") && !end.contains("edge on the"), "{end}");
    }
}
