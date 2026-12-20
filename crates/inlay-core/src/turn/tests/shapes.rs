//! A part's shapes of a face of the material: found on the part as it lies,
//! kept in the drawing as the material first lay, given back by the project
//! as it lies, their keys saying the face.

use super::place::{placings, recessed};
use crate::features::features_with;
use crate::geom::Point;
use crate::project::{DesignRegion, FeatureKind, Layer, Project};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::{face_of, features_of_face, keyed, lie_of, turned_round};
use crate::turn::{as_it_lies, Axis, Face, Lie, Turn};

/// The material the shapes are found in: 70 by 50 by 12.
const SIZE: [f64; 3] = [70.0, 50.0, 12.0];

/// A shape of the face first up keeps its key as it is; one of the face
/// underneath has the face before it, and is read back as of that face;
/// a key that says no face, as every key before slice 3, is of the face
/// first up, and so is one whose word before `:` is no face.
#[test]
fn a_key_says_its_face_and_the_face_first_up_says_none() {
    let key = "area@1.00,2.00,3.00/d6.00#2";
    assert_eq!(keyed(Face::Top, key), key);
    assert_eq!(keyed(Face::Bottom, key), "bottom:area@1.00,2.00,3.00/d6.00#2");
    for face in [Face::Top, Face::Bottom, Face::Front, Face::Right, Face::Back, Face::Left] {
        assert_eq!(face_of(&keyed(face, key)), face);
    }
    assert_eq!(face_of(key), Face::Top);
    assert_eq!(face_of("outline@0.00,0.00,0.00/p@1.00,2.00"), Face::Top);
    assert_eq!(face_of("side:area@1.00,2.00,3.00"), Face::Top);
}

/// The shapes of the face first up are what `features` finds of the part as
/// it is placed, to the bit; those of an edge are not built yet.
#[test]
fn the_face_first_up_has_the_shapes_it_always_had() {
    let part = recessed();
    for placed in placings() {
        assert_eq!(features_of_face(&part, None, &placed, SIZE, Face::Top), features_with(&part, None, &placed));
    }
    let edge = features_of_face(&part, None, &placings()[0], SIZE, Face::Front).unwrap_err();
    assert!(edge.contains("not built yet"), "{edge}");
}

/// Seen from the face first underneath, the recess in the part's underside,
/// which no tool from above reaches on the first side, is a shape: an area
/// whose floor is the recess's ceiling, as high above the bottom the
/// material then lies on as it is below its top on the first side, within
/// the outline as the material first lay. The pocket in the part's top is
/// none of them. Every key says the face underneath.
#[test]
fn the_recess_underneath_is_a_shape_of_the_face_underneath() {
    let part = recessed();
    let placed = placings()[0].clone();
    let found = features_of_face(&part, None, &placed, SIZE, Face::Bottom).unwrap();
    assert!(found.shapes.iter().all(|s| face_of(&s.feature.key) == Face::Bottom && s.feature.key.starts_with("bottom:")));
    assert!(found.shapes.iter().flat_map(|s| &s.feature.areas).all(|a| a.key.starts_with("bottom:")));
    let outline = found.shapes.iter().find(|s| s.feature.kind == FeatureKind::Outline).unwrap();
    // The part, 10 thick, standing on the bottom of 12: laid over, it is
    // lifted by 2, and its outline's floor is there.
    assert!((outline.feature.floor - 2.0).abs() < 1e-9, "{}", outline.feature.floor);
    // The recess, up to 4 above the part's underside, from the face
    // underneath: 12 - 4 = 8 above the bottom it then lies on.
    let recess = outline.feature.areas.iter().find(|a| (a.floor - 8.0).abs() < 1e-6).expect("the recess is a level");
    // Its material begins at the part's underside, up as it lies: 12.
    assert!(recess.top.is_some_and(|top| (top - 12.0).abs() < 1e-6), "{:?}", recess.top);
    // Where the recess lies as the material first lay: inside the part's
    // own recess, turned and moved as the part is placed.
    let first = placed.place(&part);
    let ceiling: Vec<Point> = first.iter().flatten().filter(|p| (p[2] - 4.0).abs() < 1e-9).map(|p| [p[0], p[1]]).collect();
    let middle = centre(&ceiling);
    let region = recess.region();
    assert!(region.contains(middle), "{middle:?} {:?}", region.outer);
    assert!(region.outer.iter().all(|p| ceiling.iter().any(|q| crate::geom::distance(*p, *q) < 0.01)), "{:?}", region.outer);
    assert!(crate::geom::ring_area(&region.outer) > 0.0, "counter-clockwise as the drawing keeps it");
    // The part's pocket, its floor 6 on the first side, is no level here.
    assert!(outline.feature.areas.iter().all(|a| (a.floor - 6.0).abs() > 1e-6 && (a.floor - 4.0).abs() > 1e-6));
}

/// The middle of some points.
fn centre(points: &[Point]) -> Point {
    let n = points.len() as f64;
    [points.iter().map(|p| p[0]).sum::<f64>() / n, points.iter().map(|p| p[1]).sum::<f64>() / n]
}

/// A project with the part placed, its shapes of the face first up and of
/// the face underneath in the drawing, a turn over about `about` after a
/// first step, and a step after it on every shape of the face underneath.
pub(crate) fn turned_with_shapes(about: Axis) -> (Project, Vec<u32>) {
    let mut p = crate::build::tests::project();
    p.base.thickness = SIZE[2];
    p.machine.travel = [200.0, 200.0];
    let placed = placings()[0].clone();
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (SIZE[0], SIZE[1]);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "recessed".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placed.clone()];
    design.regions.clear();
    let mut under = Vec::new();
    for face in [Face::Top, Face::Bottom] {
        for found in features_of_face(&recessed(), None, &placed, SIZE, face).unwrap().shapes {
            let id = 100 + design.regions.len() as u32;
            if face == Face::Bottom {
                under.push(id);
            }
            design.regions.push(DesignRegion { id, color: None, layer: 1, outer: found.region.outer, holes: found.region.holes, open: false, feature: Some(found.feature) });
        }
    }
    let first = super::pocket("first", 100, 1.0);
    let mut after = super::pocket("after", under[0], 1.0);
    after.region_ids = under.clone();
    p.steps = vec![first, super::turn("t", about), after];
    (p, under)
}

/// The project as the material lies after a turn over gives back the very
/// rings found on the part as it lies, in their order, the levels' too:
/// about Y, as the face's shapes are found; about X, the same places of the
/// material, as the shapes about X would be found but for how they are
/// thinned. The part is placed as it lies, and its shapes are not refused
/// as the part's in a mirrored drawing.
#[test]
fn the_project_as_it_lies_gives_back_the_rings_found() {
    for about in [Axis::Y, Axis::X] {
        let (p, under) = turned_with_shapes(about);
        let lie = Lie::FIRST.turned(Turn::over(about));
        let lying = as_it_lies(&p, 2);
        let design = lying.design.as_ref().unwrap();
        let placed = placed_as_lying(&p.design.as_ref().unwrap().models[0], lie, SIZE).unwrap();
        assert_eq!(design.models[0], placed, "{about:?}");
        let found = features_with(&recessed(), None, &placed).unwrap().shapes;
        assert_eq!(found.len(), under.len(), "{about:?}");
        for (id, f) in under.iter().zip(&found) {
            let region = &design.placed_regions(&[*id])[0];
            let feature = design.regions.iter().find(|r| r.id == *id).unwrap().feature.as_ref().unwrap();
            assert_eq!(feature.key, keyed(Face::Bottom, &f.feature.key), "{about:?}");
            if about == Axis::Y {
                same_ring(&region.outer, &f.region.outer, 1e-9, "outline");
                for (a, b) in feature.areas.iter().zip(&f.feature.areas) {
                    same_ring(&design.placed_area(a).outer, &b.outer, 1e-9, "level");
                }
            } else {
                assert!((region.area() - f.region.area()).abs() < 0.05 + 0.01 * f.region.area(), "{about:?}: {} {}", region.area(), f.region.area());
            }
        }
        assert!(crate::heights::refusals(&lying, &lying.steps[2]).is_empty(), "{about:?}: {:?}", crate::heights::refusals(&lying, &lying.steps[2]));
        assert!(super::refusals(&p, 2).is_empty(), "{about:?}: {:?}", super::refusals(&p, 2));
    }
}

/// Two rings that are one, point for point in their order, within `within`.
fn same_ring(a: &[Point], b: &[Point], within: f64, what: &str) {
    assert_eq!(a.len(), b.len(), "{what}");
    for (p, q) in a.iter().zip(b) {
        assert!(crate::geom::distance(*p, *q) < within, "{what}: {p:?} {q:?}");
    }
}

/// A step holds shapes of one face, and is refused, in words, where that
/// face is not up: shapes of the face underneath before the turn, or after
/// a second turn over; shapes of the face first up after one turn over. On
/// the side where its face is up it is not refused for it, and the face
/// first up after two turns over, spun or as it first lay, is up again.
#[test]
fn a_step_is_refused_where_the_face_of_its_shapes_is_not_up() {
    let (mut p, under) = turned_with_shapes(Axis::Y);
    let top: Vec<u32> = p.design.as_ref().unwrap().regions.iter().map(|r| r.id).filter(|id| !under.contains(id)).collect();
    p.steps[0].region_ids = under.clone();
    let said = super::refusals(&p, 0);
    assert_eq!(said, ["Its shapes are the part's seen from the face first underneath, which is not up on this side: choose the part's shapes seen from the face first up, or move the step."]);
    p.steps[2].region_ids = top.clone();
    let said = super::refusals(&p, 2);
    assert_eq!(said, ["Its shapes are the part's seen from the face first up, which is not up on this side: choose the part's shapes seen from the face first underneath, or move the step."]);
    p.steps[0].region_ids = top.clone();
    for second in [Axis::X, Axis::Y] {
        let mut twice = p.clone();
        twice.steps.insert(2, super::turn("u", second));
        assert!(super::refusals(&twice, 3).is_empty(), "{second:?}: {:?}", super::refusals(&twice, 3));
        twice.steps[3].region_ids = under.clone();
        assert_eq!(super::refusals(&twice, 3).len(), 1, "{second:?}");
    }
}

/// The places of a stretch of a ring, from one place forward to another,
/// are those of the same stretch on the ring turned round: so an edge's
/// bevel along part of its rim, kept on the ring as the drawing keeps it,
/// is the stretch found on the ring as the material lies.
#[test]
fn a_stretch_is_the_same_on_the_ring_turned_round() {
    let ring: Vec<Point> = vec![[0.0, 0.0], [10.0, 0.0], [12.0, 6.0], [7.0, 11.0], [1.0, 9.0]];
    let n = ring.len();
    let mut turned = ring.clone();
    turned.reverse();
    for (from, to) in [(0.5, 2.25), (3.75, 1.0), (4.5, 0.25), (0.0, 3.0), (2.0, 4.999)] {
        let (a, b) = turned_round(n, from, to);
        assert!((0.0..n as f64).contains(&a) && (0.0..n as f64).contains(&b), "{from} {to}: {a} {b}");
        let mut there = crate::project::stretch_points(&ring, from, to).unwrap();
        let here = crate::project::stretch_points(&turned, a, b).unwrap();
        there.reverse();
        same_ring(&here, &there, 1e-9, "stretch");
    }
}

/// Shapes of two faces are never one when a part's shapes are found anew,
/// however they overlap: the part's outline seen from the face underneath
/// is not its outline seen from the face first up, and each is found again
/// among those of its own face.
#[test]
fn shapes_of_two_faces_are_never_matched() {
    let part = recessed();
    let placed = placings()[0].clone();
    let top = features_with(&part, None, &placed).unwrap().shapes;
    let under = features_of_face(&part, None, &placed, SIZE, Face::Bottom).unwrap().shapes;
    let outline = |shapes: &[crate::features::Found]| shapes.iter().position(|s| s.feature.kind == FeatureKind::Outline).unwrap();
    let old: Vec<_> = under.iter().map(|s| (s.region.clone(), s.feature.clone())).collect();
    let found = crate::matching::match_features(&old, &top);
    assert!(found.iter().all(Option::is_none), "{found:?}");
    let mut both = top.clone();
    both.extend(under.iter().cloned());
    let found = crate::matching::match_features(&old, &both);
    assert_eq!(found[outline(&under)], Some(top.len() + outline(&under)));
    assert!(found.iter().all(|j| j.is_some_and(|j| j >= top.len())), "{found:?}");
    let levels = |s: &crate::features::Found| s.feature.areas.clone();
    let (a, b) = (levels(&under[outline(&under)]), levels(&top[outline(&top)]));
    assert!(crate::matching::match_levels(&a, &b).iter().all(Option::is_none));
    assert!(lie_of(Face::Bottom).unwrap().up() == Face::Bottom && lie_of(Face::Top) == Some(Lie::FIRST));
}

/// Each side is built from the part's shapes of the face up alone: the
/// project as the material lies leaves the other face's out, before the
/// turn as after it, and with no turn at all; a project with no shape of
/// the face underneath is itself. So no builder takes a shape of the other
/// face for another part's outline, or for the part's own.
#[test]
fn a_side_is_built_from_the_shapes_of_the_face_up_alone() {
    use std::borrow::Cow;
    let (p, under) = turned_with_shapes(Axis::Y);
    let ids = |q: &Project| q.design.as_ref().unwrap().regions.iter().map(|r| r.id).collect::<Vec<_>>();
    let all = ids(&p);
    let top: Vec<u32> = all.iter().copied().filter(|id| !under.contains(id)).collect();
    assert_eq!(ids(&as_it_lies(&p, 0)), top);
    assert_eq!(ids(&as_it_lies(&p, 2)), under);
    let mut none = p.clone();
    none.steps.remove(1);
    none.steps[1].region_ids = top.clone();
    assert_eq!(ids(&as_it_lies(&none, 0)), top);
    none.design.as_mut().unwrap().regions.retain(|r| top.contains(&r.id));
    assert!(matches!(as_it_lies(&none, 0), Cow::Borrowed(_)));
}

/// After a turn, a step on the part's shapes of a kind not built there yet
/// is refused in words, whatever face its shapes are of: a facing. Before
/// the turn it is not, for this.
#[test]
fn a_kind_not_built_after_a_turn_is_refused_in_words() {
    let (mut p, under) = turned_with_shapes(Axis::Y);
    let facing = crate::project::Task::Facing {
        above: 0.0,
        above_auto: true,
        depth: 0.0,
        start_depth: 0.0,
        margin: 1.0,
        margin_auto: true,
        pattern: crate::project::Pattern::Raster,
        direction: crate::project::PassDirection::Longer,
        stop: Default::default(),
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    p.steps[2].task = facing.clone();
    p.steps[2].region_ids = vec![under[0]];
    assert_eq!(super::refusals(&p, 2), ["A step of this kind on the part's shapes after a turn is not built yet: draw the shapes, or move the step above the turn."]);
    p.steps[0].task = facing;
    assert!(super::refusals(&p, 0).iter().all(|s| !s.contains("not built yet")));
}
