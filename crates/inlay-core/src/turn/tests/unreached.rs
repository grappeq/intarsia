//! What of a part no side reaches, where the list turns the material over.

use super::place::recessed;
use super::{board, pocket, turn};
use crate::geom::fixtures::rect;
use crate::geom::Point;
use crate::holes::PartFace;
use crate::model::fixtures::{band, cap, cap_down, inside_out};
use crate::model::Triangle;
use crate::project::{PlacedModel, Project, Up};
use crate::turn::unreached::{unreached, UnreachedFace};
use crate::turn::{Axis, Face};

/// A box on `ring`, from `low` to `high`: its walls, its top and its
/// bottom, each a run of triangles.
fn boxed(ring: &[Point], low: f64, high: f64) -> [Vec<Triangle>; 3] {
    [band(ring, high, ring, low), cap(ring, high), cap_down(ring, low)]
}

/// A block 40 by 20 by 10 with a closed hollow inside it, 10 by 10 by 2,
/// from height 4 to 6: no tool reaches the hollow from either face. Its
/// faces as a reader gives them: the block's walls, top and bottom, then
/// the hollow's walls, ceiling and floor.
fn hollow_block() -> (Vec<Triangle>, Vec<PartFace>) {
    let outer = boxed(&rect(0.0, 0.0, 40.0, 20.0), 0.0, 10.0);
    let [walls, ceiling, floor] = boxed(&rect(15.0, 5.0, 25.0, 15.0), 4.0, 6.0).map(|run| inside_out(&run));
    let runs = [outer[0].clone(), outer[1].clone(), outer[2].clone(), walls, floor, ceiling];
    let mut part = Vec::new();
    let mut faces = Vec::new();
    for run in runs {
        faces.push(serde_json::json!({ "kind": "plane", "first": part.len(), "count": run.len() }));
        part.extend(run);
    }
    let faces = crate::holes::parse_faces(&serde_json::Value::from(faces).to_string()).unwrap().unwrap();
    (part, faces)
}

/// The board 60 by 40 and 12 thick with `part` placed at 10, 10, standing
/// on its bottom, and the steps `steps`.
fn with_part(part: &[Triangle], steps: Vec<crate::project::Step>) -> Project {
    let mut p = board(steps);
    p.base.thickness = 12.0;
    let placing = PlacedModel {
        id: 1,
        fingerprint: "3".repeat(64),
        name: "part".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at: [10.0, 10.0],
        lift: 0.0,
        size: [1.0; 3],
    };
    p.design.as_mut().unwrap().models = vec![crate::parts::sized(part, &placing)];
    p
}

/// A list with no turn that counts says nothing: what the face first up
/// does not reach is said of the part's shapes.
#[test]
fn a_list_with_no_turn_says_nothing() {
    let (part, faces) = hollow_block();
    let p = with_part(&part, vec![pocket("a", 0, 1.0)]);
    assert_eq!(unreached(&p, 1, &part, Some(&faces)), None);
    let mut suppressed = with_part(&part, vec![pocket("a", 0, 1.0), turn("t", Axis::Y)]);
    suppressed.steps[1].suppressed = true;
    assert_eq!(unreached(&suppressed, 1, &part, Some(&faces)), None);
    // Nor of a part the drawing does not place.
    let turned = with_part(&part, vec![turn("t", Axis::Y)]);
    assert_eq!(unreached(&turned, 7, &part, Some(&faces)), None);
}

/// The hollow inside the block is reached by no side, by its faces: its
/// ceiling and its floor, 100 mm² each, and its walls, 80 mm², the largest
/// first and the faces in their order where they are as large; each where
/// it is, as the material first lay, and how high. The block's own faces
/// are each reached from one face or the other.
#[test]
fn a_hollow_inside_is_reached_by_no_side() {
    let (part, faces) = hollow_block();
    for axes in [vec![Axis::Y], vec![Axis::X], vec![Axis::X, Axis::Y]] {
        let mut steps = vec![pocket("a", 0, 1.0)];
        steps.extend(axes.iter().map(|&about| turn("t", about)));
        for (k, step) in steps.iter_mut().enumerate().skip(1) {
            step.id = format!("t{k}");
        }
        let p = with_part(&part, steps);
        let said = unreached(&p, 1, &part, Some(&faces)).unwrap();
        assert_eq!(said.from, [Face::Top, Face::Bottom], "{axes:?}");
        assert!(said.by_faces);
        let face = |face, area, at, low, high| UnreachedFace { face: Some(face), area, at, low, high };
        let ceiling_at = said.faces[0].at;
        assert_eq!(said.faces.len(), 3, "{axes:?}: {:?}", said.faces);
        assert_eq!(said.faces[0], face(4, 100.0, ceiling_at, 4.0, 4.0), "{axes:?}");
        assert_eq!(said.faces[1].face, Some(5));
        assert_eq!((said.faces[1].area, said.faces[1].low, said.faces[1].high), (100.0, 6.0, 6.0));
        assert_eq!((said.faces[2].face, said.faces[2].area, said.faces[2].low, said.faces[2].high), (Some(3), 80.0, 4.0, 6.0));
        for f in &said.faces {
            assert!(f.at[0] > 25.0 - 0.01 && f.at[0] < 35.0 + 0.01 && f.at[1] > 15.0 - 0.01 && f.at[1] < 25.0 + 0.01, "{f:?}");
        }
        assert_eq!(said.area, 280.0);
        // Without its faces, the hollow's triangles are one patch, joined
        // along their edges.
        let patches = unreached(&p, 1, &part, None).unwrap();
        assert!(!patches.by_faces);
        assert_eq!(patches.faces.len(), 1, "{:?}", patches.faces);
        assert_eq!((patches.faces[0].face, patches.faces[0].area, patches.faces[0].low, patches.faces[0].high), (None, 280.0, 4.0, 6.0));
        assert_eq!(patches.area, 280.0);
    }
}

/// The part with a recess underneath: from the face first up alone its
/// recess and its underside are not reached; with the face first
/// underneath up on a side, all of it is. A side turned about X then Y
/// sees no more than the face first up.
#[test]
fn a_recess_underneath_is_reached_from_the_face_underneath() {
    let part = recessed();
    let p = with_part(&part, vec![pocket("a", 0, 1.0), turn("t", Axis::Y)]);
    let said = unreached(&p, 1, &part, None).unwrap();
    assert_eq!((said.faces.len(), said.area), (0, 0.0), "{:?}", said.faces);
    // As the face first up alone sees it, with the list's faces asked.
    let placed = p.design.as_ref().unwrap().models[0].place(&part);
    let size = crate::views::size_of(&p);
    let from_top = crate::turn::unreached::hidden_from(&placed, &[Face::Top], size).unwrap();
    let hidden: f64 = from_top.iter().map(|h| h.area).sum();
    // The underside, less the recess's mouth, the recess's ceiling and its
    // four walls, 4 high.
    let outer = [[0.0, 0.0], [50.0, 0.0], [44.0, 32.0], [4.0, 38.0]];
    let recess = [[28.0, 6.0], [44.0, 5.0], [40.0, 26.0], [29.0, 24.0]];
    let walls: f64 = (0..4).map(|i| crate::geom::distance(recess[i], recess[(i + 1) % 4]) * 4.0).sum();
    let expected = crate::geom::ring_area(&outer) + walls;
    assert!((hidden - expected).abs() < 1e-6, "{hidden} {expected}");
}

/// A pocket's wall that leans over it by 0.3° once the part is tilted is
/// reached by no side: it looks down from above and lies in the part from
/// below. Square, all of the part is reached. If this fails, the owner is not
/// told that an undercut is left.
#[test]
fn a_wall_undercut_by_a_small_tilt_is_not_reached() {
    let part = crate::model::fixtures::plate_with_pocket();
    for (lean, area) in [(0.0, 0.0), (0.004, 0.0), (0.3, 80.0), (1.0, 80.0)] {
        let mut p = with_part(&part, vec![pocket("a", 0, 1.0), turn("t", Axis::Y)]);
        let placed = &mut p.design.as_mut().unwrap().models[0];
        placed.tilt = crate::tilt::written([lean, 0.0, 0.0]).1;
        *placed = crate::parts::sized(&part, placed);
        let said = unreached(&p, 1, &part, None).unwrap();
        // The wall 20 long and 4 high, and what of the floor lies under it.
        assert!((said.area - area).abs() < 3.0, "{lean}: {} for {area}", said.area);
    }
}
