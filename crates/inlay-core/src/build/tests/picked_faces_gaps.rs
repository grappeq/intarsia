//! A part whose surface has gaps is refused with picked faces: where a triangle is missing
//! nothing would hold the mill up over the part.

use super::picked_faces::pick;
use super::picked_faces_along::scene;
use super::turning_tasks::{lathe, Far, Scene, NOTHING};
use crate::axis::BarShape;
use crate::lathe::faces::tests::shapes::{tapered_hexagon, Part as Shape3};
use crate::lathe::faces::{Faces, Moves};
use crate::model::fixtures::moved;

fn why(part: &Shape3) -> Vec<String> {
    scene(part, &[[1, 0]], BarShape::Round, 14.0, |_| ()).why("x")
}

fn refused(place: &str) -> Vec<String> {
    vec![format!("The surface of \"part1.step\" has gaps {place} from the part's low end: nothing would hold the mill up there. Mend the part's file, and place the part again.")]
}

/// One triangle beside the picked flat, all of the flat beside it, which is wider than the mill
/// of 3.175, and the end of the part.
#[test]
fn a_missing_patch_is_refused_and_where_it_is_said() {
    let whole = tapered_hexagon().turned(17.3);
    assert_eq!(why(&whole), NOTHING);
    // Behind the picked face in the list of triangles, so that its run stays as it is.
    let without = |gone: std::ops::Range<usize>| {
        let mut part = tapered_hexagon().turned(17.3);
        assert!(gone.start >= part.faces[1][0].end);
        part.triangles.drain(gone);
        part
    };
    let beside = whole.faces[1][2].clone();
    assert_eq!(why(&without(beside.start..beside.start + 1)), refused("from 6 to 30 mm"));
    assert_eq!(why(&without(beside)), refused("from 6 to 30 mm"));
    assert_eq!(why(&without(whole.ends[1].clone())), refused("30 mm"));
}

/// Two bodies of one part that touch, one of them with a face picked, are no gap.
#[test]
fn a_part_of_two_bodies_is_cut() {
    let own = tapered_hexagon();
    let mut both = own.triangles.clone();
    both.extend(moved(&own.triangles, [30.0, 0.0, 0.0]));
    let faces = Faces { moves: Moves::Along, picked: vec![pick(&both, own.faces[1][0].clone())] };
    let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 14.0]).with(&both, 25.0, [0.0; 2]);
    assert_eq!(scene.steps(vec![lathe("x", |task| task.faces = Some(faces.clone()))]).why("x"), NOTHING);
}
