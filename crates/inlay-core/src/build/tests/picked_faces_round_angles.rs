//! How far a file says the bar turns where faces are cut round it, and its angles held against the
//! step's own in a joined file.

use super::lathe_roughed::whole;
use super::picked_faces::pick;
use super::picked_faces_along::listed;
use super::picked_faces_round::{round, scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::faces::tests::shapes::{along, tapered_hexagon};

/// All round is 360, however coarse the flats are and wherever they begin, and what is not all
/// round by what it is.
#[test]
fn a_round_face_turns_the_bar_all_round() {
    let turns = |faces: Vec<usize>, degrees: f64| {
        let section = || (round(5.0, faces.iter().sum()).0, faces.clone());
        let part = along(&[(0.0, section()), (8.0, section())]).turned(degrees);
        whole(&scene(&part, &[[0, 0]], BarShape::Round, 14.0, |_| ()), "x").bar_turns
    };
    for (sides, degrees) in [(20, 4.0), (36, 4.0), (72, -31.0), (72, 0.0)] {
        assert_eq!(turns(vec![sides], degrees), [360.0], "{sides} sides turned by {degrees}");
    }
    let most = turns(vec![30, 6], 4.0);
    assert!(most.len() == 1 && (most[0] - 300.0).abs() < 1.0, "{most:?}");
}

/// Flats cut along the bar and corners swept, all round together.
#[test]
fn flats_and_corners_all_round_turn_the_bar_all_round() {
    let part = tapered_hexagon().turned(10.0);
    let picked: Vec<[usize; 2]> = (0..12).map(|side| [1, side]).collect();
    let turns = |picked: &[[usize; 2]]| whole(&scene(&part, picked, BarShape::Round, 14.0, |_| ()), "x").bar_turns;
    assert_eq!(turns(&picked), [360.0]);
    // All but one corner is not all round.
    let but_one = turns(&picked[..11]);
    assert!(but_one.len() == 1 && (but_one[0] - 300.0).abs() < 0.1, "{but_one:?}");
}

/// Two steps joined with one mill: each cut of the file goes from the angle to the angle it does
/// in its own step, with the axis counting either way.
#[test]
fn two_joined_with_one_mill_keep_each_cut_at_its_angles() {
    for a_sign in [1, -1] {
        let part = tapered_hexagon().turned(8.0);
        let mut scene = scene(&part, &[[1, 0], [1, 1]], BarShape::Round, 14.0, |_| ());
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let mut second = scene.p.steps[0].clone();
        (second.id, second.name) = ("y".into(), "y".into());
        let Task::Lathe(task) = &mut second.task else { unreachable!() };
        task.faces.as_mut().unwrap().picked = vec![pick(&part.triangles, part.faces[1][5].clone()), pick(&part.triangles, part.faces[0][8].clone())];
        scene.p.steps.push(second);
        let cuts = |file: &Built| -> Vec<([f64; 2], [f64; 3])> {
            let read = &file.interpreted;
            read.segments.iter().filter(|s| !s.rapid).map(|s| (s.turns.unwrap_or_else(|| [read.said_before(s.line).unwrap().0; 2]), s.to)).collect()
        };
        let own = [cuts(&whole(&scene, "x")), cuts(&whole(&scene, "y"))].concat();
        assert!(own.iter().any(|(turns, _)| turns[0] != turns[1]) && own.iter().any(|(turns, _)| turns[0] == turns[1]));
        let t = listed(&scene);
        assert!(t.steps.iter().all(|went| went.errors.is_empty()), "{:?}", t.steps.iter().map(|went| &went.errors).collect::<Vec<_>>());
        assert_eq!(t.files.len(), 1);
        assert_eq!(cuts(t.files[0].built.as_ref().unwrap()), own);
    }
}
