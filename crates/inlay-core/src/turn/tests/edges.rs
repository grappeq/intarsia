//! A part's shapes of an edge of the material: found on the part placed as
//! the material stood on that edge lies, kept on the edge's page, their keys
//! saying the edge; and what is refused with an edge up.
//!
//! The part: a block 30.5 by 20.25 by 12 with a blind hole 5 across and 7.3
//! deep in its front face and a pocket 12 by 7 and 4.6 deep in its right
//! face, in material 60.04 by 44.03 by 16.02, the block at 12.3, 9.7 and
//! lifted 1.5. The answers are worked out by hand from that place.

use super::*;
use crate::features::Found;
use crate::geom::fixtures::{circle, rect};
use crate::geom::Point;
use crate::model::fixtures::{band, cap};
use crate::model::Triangle;
use crate::project::{DesignRegion, FeatureKind, HoleEnd, Layer, PlacedModel, Up};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::{face_of, features_of_face, lie_of};

/// The material: width, depth and thickness as it first lies.
pub(crate) const SIZE: [f64; 3] = [60.04, 44.03, 16.02];

/// The block's own size: width, depth, height.
pub(crate) const BLOCK: [f64; 3] = [30.5, 20.25, 12.0];

/// The hole in the block's front face: its centre along the face (from the
/// block's left) and up it (from its bottom), its radius and its depth.
pub(crate) const HOLE: [f64; 4] = [11.2, 6.1, 2.5, 7.3];

/// The pocket in the block's right face: from its front and from its bottom
/// to, and its depth.
pub(crate) const POCKET: [f64; 5] = [4.0, 2.5, 16.0, 9.5, 4.6];

/// The face of a box `a` by `b` seen from outside, at height 0 with the box
/// below, with a round hole in it: the face around the hole, the hole's
/// wall and its flat floor. The face around the hole is laid from the four
/// corners, each joined to the quarter of the hole that faces it, so that
/// the face's edges are the box's and no more.
pub(super) fn face_with_hole(a: f64, b: f64, [cx, cy, r, depth]: [f64; 4]) -> Vec<(Vec<Triangle>, Run)> {
    let n = 64;
    let hole = circle(cx, cy, r, n);
    let corners = rect(0.0, 0.0, a, b);
    let at = |p: Point| [p[0], p[1], 0.0];
    let mut out = Vec::new();
    // Each corner, by its place in the ring, with the quarter of the hole
    // it faces, by the angle round the hole's centre: the corner at the
    // right and the back faces the first quarter.
    for (k, quarter) in [(2usize, 0usize), (3, 1), (0, 2), (1, 3)] {
        let c = corners[k];
        for i in quarter * n / 4..(quarter + 1) * n / 4 {
            out.push([at(c), at(hole[(i + 1) % n]), at(hole[i])]);
        }
        // Between this corner and the next one round, at the end of its
        // quarter.
        let next = corners[(k + 1) % 4];
        out.push([at(c), at(next), at(hole[((quarter + 1) * n / 4) % n])]);
    }
    vec![(out, Run::Plane([0.0, 0.0, 1.0])), (band(&hole, 0.0, &hole, -depth), Run::Wall([cx, cy], r)), (cap(&hole, -depth), Run::Plane([0.0, 0.0, 1.0]))]
}

/// The face of a box `a` by `b`, as [`face_with_hole`], with a pocket from
/// `x0, y0` to `x1, y1`, `depth` deep: the face around it, its four walls,
/// its floor.
fn face_with_pocket(a: f64, b: f64, [x0, y0, x1, y1, depth]: [f64; 5]) -> Vec<(Vec<Triangle>, Run)> {
    let (outer, pocket) = (rect(0.0, 0.0, a, b), rect(x0, y0, x1, y1));
    let mut out = vec![(band(&outer, 0.0, &pocket, 0.0), Run::Plane([0.0, 0.0, 1.0]))];
    let walls = band(&pocket, 0.0, &pocket, -depth);
    for (i, wall) in walls.chunks(2).enumerate() {
        // Each wall looks into the pocket: to the left of its edge, the
        // pocket being wound counter-clockwise.
        let (p, q) = (pocket[i], pocket[(i + 1) % 4]);
        let along = [q[0] - p[0], q[1] - p[1]];
        let long = (along[0] * along[0] + along[1] * along[1]).sqrt();
        out.push((wall.to_vec(), Run::Plane([-along[1] / long, along[0] / long, 0.0])));
    }
    out.push((cap(&pocket, -depth), Run::Plane([0.0, 0.0, 1.0])));
    out
}

/// A run of a face's triangles as a reader names it, in the face's own
/// axes: a plane by its outward normal, or a hole's wall about the face's
/// outward direction, by its centre and its radius, or the point it ends in,
/// by those and half its angle, degrees.
pub(super) enum Run {
    Plane([f64; 3]),
    Wall([f64; 2], f64),
    Point([f64; 2], f64, f64),
}

/// A face of a solid laid flat, its runs of triangles in its own axes, then
/// its corner and the directions its own x, y and outward run along in the
/// solid.
pub(super) type Laid = (Vec<(Vec<Triangle>, Run)>, [f64; 3], [[f64; 3]; 3]);

/// The block, as a model's file has it: each face laid flat, then put in
/// its place by a turn (its across, along and outward directions) and its
/// corner.
pub(crate) fn block() -> Vec<Triangle> {
    block_with_faces().0
}

/// [`block`], with its faces as a reader hands them on.
pub(crate) fn block_with_faces() -> (Vec<Triangle>, Vec<crate::holes::PartFace>) {
    let [w, d, h] = BLOCK;
    let plain = |a: f64, b: f64| vec![(cap(&rect(0.0, 0.0, a, b), 0.0), Run::Plane([0.0, 0.0, 1.0]))];
    // Each face: its runs flat, its corner, and the directions its own x,
    // y and outward run along in the block.
    let faces: Vec<Laid> = vec![
        (plain(w, d), [0.0, 0.0, h], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        (plain(w, d), [0.0, d, 0.0], [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]]),
        (face_with_hole(w, h, HOLE), [0.0, 0.0, 0.0], [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]]),
        (plain(w, h), [w, d, 0.0], [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]]),
        (face_with_pocket(d, h, POCKET), [w, 0.0, 0.0], [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]]),
        (plain(d, h), [0.0, d, 0.0], [[0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]]),
    ];
    put_together(faces)
}

/// A solid of its faces, each put in its place, with the faces as a reader
/// hands them on.
pub(super) fn put_together(faces: Vec<Laid>) -> (Vec<Triangle>, Vec<crate::holes::PartFace>) {
    let (mut out, mut said) = (Vec::new(), Vec::new());
    for (runs, o, [u, v, n]) in faces {
        let way = |p: [f64; 3]| [0, 1, 2].map(|k| p[0] * u[k] + p[1] * v[k] + p[2] * n[k]);
        let at = |p: [f64; 3]| [0, 1, 2].map(|k| o[k] + way(p)[k]);
        for (flat, run) in runs {
            let mut face = match run {
                Run::Plane(normal) => serde_json::json!({ "kind": "plane", "normal": way(normal) }),
                Run::Wall(c, r) => serde_json::json!({ "kind": "cylinder", "axis": n, "at": at([c[0], c[1], 0.0]), "radius": r, "sweep": std::f64::consts::TAU, "reversed": true }),
                Run::Point(c, r, half) => serde_json::json!({ "kind": "cone", "axis": n, "at": at([c[0], c[1], flat[0][0][2]]), "radius": r, "semiAngle": half.to_radians(), "sweep": std::f64::consts::TAU, "reversed": true }),
            };
            face["first"] = out.len().into();
            face["count"] = flat.len().into();
            said.push(face);
            out.extend(flat.iter().map(|t| t.map(at)));
        }
    }
    let faces = crate::holes::parse_faces(&serde_json::Value::from(said).to_string()).unwrap().unwrap();
    (out, faces)
}

/// The block placed: standing on its own bottom, turned by `turn`, its box's
/// corner at 12.3, 9.7, lifted 1.5.
pub(crate) fn placed(turn: f64) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "7".repeat(64),
        name: "block.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn,
        at: [12.3, 9.7],
        lift: 1.5,
        size: [1.0; 3],
    };
    crate::parts::sized(&block(), &placing)
}

/// The box round a ring: x0, y0, x1, y1.
fn bounds(ring: &[Point]) -> [f64; 4] {
    ring.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 1e-6, "{what}: {a} against {b}");
}

fn near_box(got: [f64; 4], want: [f64; 4], what: &str) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-6, "{what}: {got:?} against {want:?}");
    }
}

/// The middle of a ring's points.
fn middle(ring: &[Point]) -> Point {
    let n = ring.len() as f64;
    [ring.iter().map(|p| p[0]).sum::<f64>() / n, ring.iter().map(|p| p[1]).sum::<f64>() / n]
}

/// The block is closed and turned the right way out: every edge met twice,
/// once each way, and its volume the box's less the hole and the pocket.
#[test]
fn the_block_is_a_closed_solid() {
    closed(&block());
    let hole = 0.5 * 64.0 * (std::f64::consts::TAU / 64.0).sin() * HOLE[2] * HOLE[2] * HOLE[3];
    let pocket = (POCKET[2] - POCKET[0]) * (POCKET[3] - POCKET[1]) * POCKET[4];
    let want = BLOCK[0] * BLOCK[1] * BLOCK[2] - hole - pocket;
    let volume = volume(&block());
    assert!((volume - want).abs() < 1e-6, "{volume} {want}");
}

/// Fails for a part whose edges are not each met twice, once each way.
pub(super) fn closed(part: &[Triangle]) {
    let key = |p: [f64; 3]| p.map(|v| (v * 1e6).round() as i64);
    let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), i32> = std::collections::HashMap::new();
    for t in part {
        for k in 0..3 {
            *edges.entry((key(t[k]), key(t[(k + 1) % 3]))).or_default() += 1;
        }
    }
    for ((a, b), n) in &edges {
        assert_eq!(Some(n), edges.get(&(*b, *a)), "{a:?} {b:?}");
    }
}

/// How much a closed part holds, mm³.
pub(super) fn volume(part: &[Triangle]) -> f64 {
    part.iter().map(|t| {
        let [a, b, c] = *t;
        (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
    }).sum()
}

/// The shapes of `face`, of the block placed as `placed` says.
fn shapes_of(placed: &PlacedModel, face: Face) -> Vec<Found> {
    let (part, faces) = block_with_faces();
    features_of_face(&part, Some(&faces), placed, SIZE, face).unwrap_or_else(|e| panic!("{face:?}: {e}")).shapes
}

fn outline(shapes: &[Found]) -> &Found {
    shapes.iter().find(|s| s.feature.kind == FeatureKind::Outline).expect("the outline")
}

/// Seen from each edge, the block's outline lies on the edge's page where
/// its place in the material, worked out by hand, puts it; its floor is the
/// block's far face and its top level the face towards the edge, as high
/// above the bottom the material then stands on as they lie; every key
/// says the edge.
///
/// The block, as it first lies: x from 12.3 to 42.8, y from 9.7 to 29.95, z
/// from 1.5 to 13.5, in material 60.04 by 44.03 by 16.02.
#[test]
fn each_edge_has_the_blocks_outline_on_its_page() {
    let placed = placed(0.0);
    // Each edge: the outline's box on its page, its floor, its top.
    for (face, b, floor, top) in [
        (Face::Back, [12.3, 16.02 - 13.5, 42.8, 16.02 - 1.5], 9.7, 29.95),
        (Face::Front, [12.3, 1.5, 42.8, 13.5], 44.03 - 29.95, 44.03 - 9.7),
        (Face::Left, [1.5, 9.7, 13.5, 29.95], 60.04 - 42.8, 60.04 - 12.3),
        (Face::Right, [16.02 - 13.5, 9.7, 16.02 - 1.5, 29.95], 12.3, 42.8),
    ] {
        let shapes = shapes_of(&placed, face);
        let what = format!("{face:?}");
        assert!(shapes.iter().all(|s| face_of(&s.feature.key) == face), "{what}");
        assert!(shapes.iter().flat_map(|s| &s.feature.areas).all(|a| face_of(&a.key) == face), "{what}");
        let o = outline(&shapes);
        near_box(bounds(&o.region.outer), b, &what);
        assert!(crate::geom::ring_area(&o.region.outer) > 0.0, "{what}: counter-clockwise");
        near(o.feature.floor, floor, &what);
        let highest = o.feature.areas.iter().map(|a| a.floor).fold(f64::NEG_INFINITY, f64::max);
        near(highest, top, &what);
        // The page is the material as the edge's lie has it.
        let lie = lie_of(face).unwrap();
        assert_eq!(lie.up(), face);
        let [w, h, _] = lie.size(SIZE);
        assert!(b[2] <= w && b[3] <= h, "{what}");
    }
}

/// Seen from the front edge, the blind hole is a round hole 5 across with a
/// flat floor: its centre at 23.5 along and 7.6 up the page, from the
/// block's place (12.3 + 11.2, 1.5 + 6.1); its mouth on the block's front
/// face, 44.03 - 9.7 = 34.33 above the back edge the material then stands
/// on, its floor 7.3 deeper, 27.03. Seen from the right edge, the pocket is
/// a level of the outline: 5.02 to 12.02 across the page (16.02 less 11 and
/// 4 up the block from the bottom, plus 1.5), 13.7 to 25.7 along it (9.7 +
/// 4 and 16), its floor 42.8 - 4.6 = 38.2 above the left edge.
#[test]
fn the_hole_is_seen_from_the_front_edge_and_the_pocket_from_the_right() {
    let placed = placed(0.0);
    let front = shapes_of(&placed, Face::Front);
    let hole = front.iter().find(|s| s.feature.hole.is_some()).unwrap_or_else(|| panic!("{:?}", front.iter().map(|s| (s.feature.kind, s.feature.key.clone())).collect::<Vec<_>>()));
    let shape = hole.feature.hole.unwrap();
    near(shape.diameter, 5.0, "diameter");
    assert_eq!(shape.end, HoleEnd::Flat);
    let c = middle(&hole.region.outer);
    assert!((c[0] - 23.5).abs() < 1e-6 && (c[1] - 7.6).abs() < 1e-6, "{c:?}");
    near(hole.feature.floor, 27.03, "the hole's floor");
    near(hole.feature.top.unwrap(), 34.33, "the hole's mouth");
    assert!(hole.feature.key.starts_with("front:"), "{}", hole.feature.key);
    // No hole from the right edge, and the pocket a level there.
    let right = shapes_of(&placed, Face::Right);
    assert!(right.iter().all(|s| s.feature.hole.is_none()));
    let pocket = outline(&right).feature.areas.iter().find(|a| (a.floor - 38.2).abs() < 1e-6).expect("the pocket is a level");
    near_box(bounds(&pocket.outer), [16.02 - 11.0, 13.7, 16.02 - 4.0, 25.7], "the pocket");
    near(pocket.top.unwrap(), 42.8, "the pocket's mouth");
    // Neither from the back edge nor the left.
    for face in [Face::Back, Face::Left] {
        let shapes = shapes_of(&placed, face);
        assert!(shapes.iter().all(|s| s.feature.hole.is_none()), "{face:?}");
        assert_eq!(outline(&shapes).feature.areas.len(), 1, "{face:?}");
    }
}

/// Turned by 90 degrees in its place, the block's front face looks to the
/// right: the hole is seen from the right edge, at 16.02 - 7.6 = 8.42 across
/// the page and 9.7 + 11.2 = 20.9 along it, its mouth at 12.3 + 20.25 =
/// 32.55 above the left edge, its floor 25.25. Turned by 180 it looks to
/// the back: the hole at 12.3 + 30.5 - 11.2 = 31.6 along the back edge's
/// page and 8.42 up it, its mouth at 9.7 + 20.25 = 29.95, its floor 22.65.
/// Turned by -90 it looks to the left: the hole at 1.5 + 6.1 = 7.6 across
/// the left edge's page and 9.7 + 30.5 - 11.2 = 29 along it, its mouth at
/// 60.04 - 12.3 = 47.74 above the right edge, its floor 40.44.
#[test]
fn a_block_turned_in_its_place_shows_its_hole_on_another_edge() {
    for (turn, face, at, mouth, floor) in [
        (90.0, Face::Right, [8.42, 20.9], 32.55, 25.25),
        (180.0, Face::Back, [31.6, 8.42], 29.95, 22.65),
        (-90.0, Face::Left, [7.6, 29.0], 47.74, 40.44),
    ] {
        let shapes = shapes_of(&placed(turn), face);
        let hole = shapes.iter().find(|s| s.feature.hole.is_some()).unwrap_or_else(|| panic!("{turn}: no hole from {face:?}"));
        let c = middle(&hole.region.outer);
        assert!((c[0] - at[0]).abs() < 1e-6 && (c[1] - at[1]).abs() < 1e-6, "{turn}: {c:?}");
        near(hole.feature.top.unwrap(), mouth, &format!("{turn} mouth"));
        near(hole.feature.floor, floor, &format!("{turn} floor"));
        assert!(shapes_of(&placed(turn), Face::Front).iter().all(|s| s.feature.hole.is_none()), "{turn}");
    }
}

/// A block turned by 23 degrees in its place has no shapes seen from an
/// edge, said in words; its shapes of the face first up are what they
/// were.
#[test]
fn a_block_turned_by_an_angle_has_no_shapes_of_an_edge() {
    let turned = placed(23.0);
    for face in [Face::Front, Face::Back, Face::Left, Face::Right] {
        let said = features_of_face(&block(), None, &turned, SIZE, face).unwrap_err();
        assert_eq!(
            said,
            format!("\"block.step\" is turned by 23 degrees in its place: seen from an edge it is not built yet, so it has no shapes seen from {}. Turn it by a whole number of quarter turns in its place.", face.words())
        );
    }
    assert!(features_of_face(&block(), None, &turned, SIZE, Face::Top).is_ok());
    assert!(features_of_face(&block(), None, &turned, SIZE, Face::Bottom).is_ok());
}

/// A block reaching past the material's right edge does not stand inside
/// it with the right edge up or the left: refused in words. With the front
/// edge up it stands inside.
#[test]
fn a_block_past_an_edge_has_no_shapes_of_it() {
    let mut past = placed(0.0);
    past.at[0] = 40.0;
    for face in [Face::Right, Face::Left] {
        let said = features_of_face(&block(), None, &past, SIZE, face).unwrap_err();
        assert_eq!(said, format!("\"block.step\" does not stand inside the material with {} up: it has no shapes seen from it.", face.words()));
    }
    assert!(features_of_face(&block(), None, &past, SIZE, Face::Front).is_ok());
}

/// A project of the material with the block placed as `placed` says, its
/// shapes of the faces `faces` in the drawing (ids from 100), and `steps`.
pub(crate) fn with_block(placed: &PlacedModel, faces: &[Face], steps: Vec<crate::project::Step>) -> Project {
    let mut p = crate::build::tests::project();
    p.base.thickness = SIZE[2];
    p.machine.travel = [200.0, 200.0];
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (SIZE[0], SIZE[1]);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "block".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placed.clone()];
    design.regions.retain(|r| r.id == 0);
    for face in faces {
        let (part, faces) = block_with_faces();
        for found in features_of_face(&part, Some(&faces), placed, SIZE, *face).unwrap().shapes {
            let id = 100 + design.regions.len() as u32 - 1;
            design.regions.push(DesignRegion { id, color: None, layer: 1, outer: found.region.outer, holes: found.region.holes, open: false, feature: Some(found.feature) });
        }
    }
    p.steps = steps;
    p
}

/// The ids of the shapes of `face` in a project.
pub(crate) fn ids_of(p: &Project, face: Face) -> Vec<u32> {
    p.design.as_ref().unwrap().regions.iter().filter(|r| r.feature.as_ref().is_some_and(|f| face_of(&f.key) == face)).map(|r| r.id).collect()
}

fn by(id: &str, about: Axis, angle: u16) -> crate::project::Step {
    step(id, Vec::new(), Task::Turn(Turn::by(about, angle)))
}

/// With an edge up the project as it lies is the material as it stands on
/// the edge: its page as wide and deep, its thickness, the edge's shapes
/// on the page as found, no drawn shape and no shape of another face; the
/// block placed as it then lies. Spun on the bed with the same edge up, the
/// edge's shapes are turned from its page, never mirrored.
#[test]
fn with_an_edge_up_the_project_is_the_material_standing_on_it() {
    let placed = placed(0.0);
    let p = with_block(&placed, &[Face::Top, Face::Front], vec![pocket("a", 0, 1.0), by("t", Axis::X, 270), pocket("b", 100, 1.0), by("s", Axis::Z, 90), pocket("c", 100, 1.0)]);
    let front = ids_of(&p, Face::Front);
    let lie = lies(&p)[2];
    assert_eq!(lie, lie_of(Face::Front).unwrap());
    let lying = as_it_lies(&p, 2);
    let design = lying.design.as_ref().unwrap();
    assert_eq!(design.placed_size(), (60.04, 16.02));
    assert_eq!(lying.base.thickness, 44.03);
    assert_eq!(design.regions.iter().map(|r| r.id).collect::<Vec<_>>(), front);
    assert_eq!(design.models[0], placed_as_lying(&placed, lie, SIZE).unwrap());
    for id in &front {
        let (was, now) = (p.design.as_ref().unwrap().regions.iter().find(|r| r.id == *id).unwrap(), design.regions.iter().find(|r| r.id == *id).unwrap());
        assert_eq!(was, now);
    }
    // Spun a quarter, the front edge still up: the page 16.02 wide and
    // 60.04 deep, a point x, y of the edge's page at 16.02 - y, x.
    let spun = as_it_lies(&p, 4);
    let design = spun.design.as_ref().unwrap();
    assert_eq!(design.placed_size(), (16.02, 60.04));
    assert_eq!(spun.base.thickness, 44.03);
    for id in &front {
        let was = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == *id).unwrap().outer;
        let now = &design.regions.iter().find(|r| r.id == *id).unwrap().outer;
        assert_eq!(was.len(), now.len());
        for (a, b) in was.iter().zip(now) {
            assert_eq!(*b, [16.02 - a[1], a[0]]);
        }
        assert!(crate::geom::ring_area(now) > 0.0);
    }
    let lie = lies(&p)[4];
    assert_eq!(design.models[0], placed_as_lying(&placed, lie, SIZE).unwrap());
    // Built twice from it, the same.
    assert_eq!(as_it_lies(&p, 4).into_owned(), spun.into_owned());
}

/// With an edge up, a step on drawn shapes is refused in words, the part's
/// shapes of that edge offered; a step on the part's shapes of another
/// face is refused as it is anywhere, naming the faces; on the edge's own
/// shapes it is not refused. The list refuses each for its own reason
/// alone.
#[test]
fn with_an_edge_up_drawn_shapes_and_another_faces_shapes_are_refused() {
    let placed = placed(0.0);
    let mut p = with_block(&placed, &[Face::Top, Face::Front, Face::Right], vec![by("t", Axis::X, 270), pocket("drawn", 0, 1.0), pocket("front", 100, 1.0), pocket("right", 100, 1.0)]);
    p.steps[2].region_ids = ids_of(&p, Face::Front);
    p.steps[3].region_ids = ids_of(&p, Face::Right);
    assert_eq!(
        step_refusals(&p, 1),
        ["An edge has no page to draw on yet: drawn shapes are not cut with the front edge up. Choose the part's shapes seen from the front edge, which can be cut, or move the step."]
    );
    assert!(step_refusals(&p, 2).is_empty(), "{:?}", step_refusals(&p, 2));
    assert_eq!(
        step_refusals(&p, 3),
        ["Its shapes are the part's seen from the right edge, which is not up on this side: choose the part's shapes seen from the front edge, or move the step."]
    );
    for at in 1..4 {
        assert_eq!(refusals(&p, at), step_refusals(&p, at), "{at}");
    }
    // The face first up, spun or not, has a page to draw on.
    let spun = board(vec![by("t", Axis::Z, 90), pocket("drawn", 0, 1.0)]);
    assert!(step_refusals(&spun, 1).is_empty());
    // The left edge, the back and the right say their own.
    for (about, angle, edge) in [(Axis::Y, 90, "the left edge"), (Axis::X, 90, "the back edge"), (Axis::Y, 270, "the right edge")] {
        let q = board(vec![by("t", about, angle), pocket("drawn", 0, 1.0)]);
        assert!(step_refusals(&q, 1)[0].contains(&format!("not cut with {edge} up")), "{edge}");
    }
}

/// A step tied to the block's shapes of an edge, once the block is turned
/// by 23 degrees in its place, is refused in words; once it reaches past
/// the material as it stands, too.
#[test]
fn a_step_on_the_shapes_of_a_block_that_cannot_stand_so_is_refused() {
    let mut p = with_block(&placed(0.0), &[Face::Front], vec![by("t", Axis::X, 270), pocket("front", 100, 1.0)]);
    p.steps[1].region_ids = ids_of(&p, Face::Front);
    p.design.as_mut().unwrap().models[0] = placed(23.0);
    assert_eq!(
        step_refusals(&p, 1),
        ["\"block.step\" is turned by 23 degrees in its place: seen from an edge it is not built yet. Turn it by a whole number of quarter turns in its place, or move the step above the turn."]
    );
    let mut past = placed(0.0);
    past.lift = 4.5;
    p.design.as_mut().unwrap().models[0] = past;
    // Lifted 4.5 it stands 16.5 high in material 16.02 thick.
    assert_eq!(
        step_refusals(&p, 1),
        ["\"block.step\" does not stand inside the material with the front edge up: a step on its shapes is not cut after the turn. Place the part inside the material, or move the step above the turn."]
    );
}

/// What no side reaches asks the faces the list brings up, edges among
/// them, of a block that can stand so; of one turned by 23 degrees in its
/// place, not the edges.
#[test]
fn what_no_side_reaches_asks_the_edges_the_list_brings_up() {
    let part = block();
    // About X by 270 the front edge comes up; then about Y by 90 the edge
    // on the left, which is the left edge still; then over about Y, the
    // right edge.
    let p = with_block(&placed(0.0), &[], vec![pocket("a", 0, 1.0), by("t", Axis::X, 270), pocket("b", 0, 1.0), by("u", Axis::Y, 90), turn("o", Axis::Y)]);
    let found = crate::turn::unreached::unreached(&p, 1, &part, None).unwrap();
    assert_eq!(found.from, [Face::Top, Face::Front, Face::Left, Face::Right]);
    // Turned over alone, the hole's inside, whose axis lies level, and the
    // pocket's are reached from neither face: the hole's wall and floor,
    // about 115 and 20 mm², the pocket's floor and walls, 84 and 175 mm².
    let over = with_block(&placed(0.0), &[], vec![turn("t", Axis::Y), pocket("b", 0, 1.0)]);
    let over = crate::turn::unreached::unreached(&over, 1, &part, None).unwrap();
    assert_eq!(over.from, [Face::Top, Face::Bottom]);
    assert!(over.area > 300.0, "{}", over.area);
    // The front edge up reaches the hole's, the right edge the pocket's.
    let front = with_block(&placed(0.0), &[], vec![by("t", Axis::X, 270), pocket("b", 0, 1.0)]);
    let front = crate::turn::unreached::unreached(&front, 1, &part, None).unwrap();
    assert_eq!(front.from, [Face::Top, Face::Front]);
    assert!(over.area - front.area > 120.0, "{} {}", over.area, front.area);
    assert!(found.area < 1.0, "{} {:?}", found.area, found.faces);
    // Of a block turned by 23 degrees in its place, the edges are not asked.
    let mut q = p.clone();
    q.design.as_mut().unwrap().models[0] = placed(23.0);
    let turned = crate::turn::unreached::unreached(&q, 1, &part, None).unwrap();
    assert_eq!(turned.from, [Face::Top]);
}

/// A part at hand, stood on an edge of the material, is whole: the faces
/// that stood upright as it first lay, set aside then, lie flat now, and
/// those that lay stand and are set aside. It is the part placed as it then
/// lies, triangle for triangle; and taken as the project then places it.
#[test]
fn a_part_stood_on_an_edge_is_whole() {
    use crate::model::Model;
    let first = placed(90.0);
    let held = crate::parts::placed(&block(), &first);
    assert!(!held.standing().is_empty());
    let parts = crate::parts::Parts::none().with(1, std::rc::Rc::new(held.clone()));
    for face in [Face::Front, Face::Back, Face::Left, Face::Right] {
        let lie = lie_of(face).unwrap();
        let lying = placed_as_lying(&first, lie, SIZE).unwrap();
        let stood = crate::turn::place::parts_as_lying(&parts, std::slice::from_ref(&first), lie, SIZE);
        let model = stood.of(&lying).unwrap_or_else(|| panic!("{face:?}: {}", stood.why_not(&lying)));
        let all: Vec<Triangle> = held.triangles().iter().chain(held.standing()).copied().collect();
        let want = Model::new(&crate::turn::place::triangles_as_lying(&all, lie, SIZE).unwrap());
        assert_eq!(model, &want, "{face:?}");
        assert_eq!(model.triangles().len() + model.standing().len(), all.len(), "{face:?}");
        // The block's top and bottom stand now; four of its sides lie.
        let flat_area: f64 = model.triangles().iter().map(|t| {
            let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1]], [t[2][0] - t[0][0], t[2][1] - t[0][1]]);
            (u[0] * v[1] - u[1] * v[0]).abs() / 2.0
        }).sum();
        assert!(flat_area > 2.0 * 20.25 * 12.0, "{face:?}: {flat_area}");
    }
}
