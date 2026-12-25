//! A part's shapes of a face of the material: what a side sees of the part
//! with that face up.
//!
//! - **Found on the part as it lies.** The shapes of the face first
//!   underneath are those `features` finds of the part placed as the
//!   material turned over lies ([`super::place::placed_as_lying`]), its
//!   heights above the bottom the material then lies on: so a step on them,
//!   built from the project as it lies, turns them into depths below the face
//!   now up as it turns any shape's. What only a tool from below could reach
//!   from the first face is a shape of this one.
//! - **Kept in the drawing as the material first lay**, as every shape is: a
//!   drawn shape keeps its place in the material. Their outlines are put
//!   back into the first lie's frame, wound and ordered so that the project
//!   as it lies ([`super::as_it_lies`]) gives back the very rings found, and
//!   a stretch of an edge with them.
//! - **An edge's shapes are kept on the edge's page** ([`super::page`]): the
//!   material seen from above once the one quarter turn about X or Y that
//!   brings the edge up is done ([`lie_of`]). The first lie has no page for
//!   them. Found on the part placed as the material then lies, which a part
//!   turned in its place by an angle that is not a whole number of quarter
//!   turns cannot be.
//! - **The key says the face** ([`keyed`], [`face_of`]): a shape of the face
//!   first up keeps the key it always had, so that no saved project changes;
//!   one of another face has the face before it, `bottom:area@...`. The same
//!   for the levels an outline keeps. So a step holds shapes of one face,
//!   and the side it stands on says whether that face is up. One turn over
//!   or another brings the same face up and the same shapes: they are found
//!   once for each face, as one turn over (about Y) lays the material
//!   ([`lie_of`]).
//! - **On the 4th axis a shape may be of a direction** instead, the part seen
//!   with the bar turned to an angle ([`super::direction`]): its key says the
//!   angle, and it is a shape of no face.

use std::borrow::Cow;

use crate::features::{features_with, Features, Found};
use crate::geom::{Point, Region, Ring};
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::project::{Feature, PlacedModel, Project};
use crate::turn::seen_from::{angle_in, SeenFrom};
use crate::turn::{Axis, Face, Lie, Turn};

/// What a key says of the face before the key itself, where it is not the
/// face first up: `bottom`, and from slice 5 the edges. The one place that
/// names them.
fn mark(face: Face) -> Option<&'static str> {
    match face {
        Face::Top => None,
        Face::Bottom => Some("bottom"),
        Face::Front => Some("front"),
        Face::Right => Some("right"),
        Face::Back => Some("back"),
        Face::Left => Some("left"),
    }
}

/// What parts the mark of a face, or of a direction, from the key.
pub(super) const BETWEEN: char = ':';

/// The key of a shape or a level of `face`: `key` as `features` gives it
/// for the face first up, and for another face the face before it,
/// `bottom:area@1.00,2.00,3.00`. A key no face is said in is of the face
/// first up ([`face_of`]).
pub fn keyed(face: Face, key: &str) -> String {
    match mark(face) {
        Some(mark) => format!("{mark}{BETWEEN}{key}"),
        None => key.to_string(),
    }
}

/// The face of the material a key of a shape or a level is of: the face
/// first up where the key says none, as every key written before slice 3. Of
/// one that says an angle, that angle, which is no face.
pub fn face_of(key: &str) -> SeenFrom {
    let Some((before, _)) = key.split_once(BETWEEN) else {
        return SeenFrom::Face(Face::Top);
    };
    let face = [Face::Bottom, Face::Front, Face::Right, Face::Back, Face::Left].into_iter().find(|face| mark(*face) == Some(before));
    match (face, angle_in(before)) {
        (Some(face), _) => SeenFrom::Face(face),
        (None, Some(angle)) => SeenFrom::Angle(angle),
        (None, None) => SeenFrom::Face(Face::Top),
    }
}

/// `project` with the part's shapes of every face but `face`, and of every
/// direction, left out of its drawing: what a side with `face` up is built from, so that no builder takes
/// a shape of another face, its heights as that face lies, for one of this
/// side, as another part's outline or the part's own. A step that holds one
/// is refused before ([`super::refusals`]). The project itself where it holds
/// none, as every project with no shape of the face first underneath.
pub fn of_face(project: &Project, face: Face) -> Cow<'_, Project> {
    let other = |r: &crate::project::DesignRegion| r.feature.as_ref().is_some_and(|f| face_of(&f.key) != face);
    if !project.design.as_ref().is_some_and(|d| d.regions.iter().any(other)) {
        return Cow::Borrowed(project);
    }
    let mut out = project.clone();
    if let Some(design) = &mut out.design {
        design.regions.retain(|r| !other(r));
    }
    Cow::Owned(out)
}

/// How the material lies as a face's shapes are found: as it first lay for
/// the face first up, turned over about Y for the one underneath, and for
/// an edge the one quarter turn about X or Y from the first lie that brings
/// it up, which lays the edge's page ([`super::page`]): about X by 90 the
/// back edge, by 270 the front edge; about Y by 90 the left edge, by 270 the
/// right edge. Some for every face.
pub fn lie_of(face: Face) -> Option<Lie> {
    let by = |about: Axis, angle: u16| Lie::FIRST.turned(Turn::by(about, angle));
    Some(match face {
        Face::Top => Lie::FIRST,
        Face::Bottom => Lie::FIRST.turned(Turn::over(Axis::Y)),
        Face::Back => by(Axis::X, 90),
        Face::Front => by(Axis::X, 270),
        Face::Left => by(Axis::Y, 90),
        Face::Right => by(Axis::Y, 270),
    })
}

/// Whether `face` is an edge of the material: neither the face first up nor
/// the one underneath.
pub fn is_edge(face: Face) -> bool {
    !matches!(face, Face::Top | Face::Bottom)
}

/// The shapes of a part with `face` of the material up, as [`features_with`]
/// finds them for the face first up: `triangles` and `faces` those of the
/// model's file, `placed` the part as it is placed in the material as it
/// first lies, `size` the material's width, depth and thickness. Each
/// shape's outline as the material first lay for the face first up and the
/// one underneath, and on the edge's own page for an edge ([`super::page`]),
/// as found there: an edge's page is no page of the first lie. Its key with
/// the face ([`keyed`]), its heights above the bottom the material lies on
/// with that face up. For the face first up, what [`features_with`] gives,
/// to the bit.
///
/// Fails, in words, as [`features_with`] does, and for a part that cannot be
/// placed with that face up ([`super::place::Unlaid`]): laid on its other
/// face, one that stands higher than the material is thick; seen from an
/// edge, one turned in its place by an angle that is not a whole number of
/// quarter turns, or one that does not stand inside the material.
pub fn features_of_face(
    triangles: &[Triangle],
    faces: Option<&[PartFace]>,
    placed: &PlacedModel,
    size: [f64; 3],
    face: Face,
) -> Result<Features, String> {
    features_of_face_held(triangles, faces, placed, size, face, false)
}

/// [`features_of_face`], and `on_axis` a failure in the words of a bar on the
/// 4th axis. Only the words hang on it.
pub fn features_of_face_held(
    triangles: &[Triangle],
    faces: Option<&[PartFace]>,
    placed: &PlacedModel,
    size: [f64; 3],
    face: Face,
    on_axis: bool,
) -> Result<Features, String> {
    let lie = lie_of(face).unwrap_or(Lie::FIRST);
    if lie == Lie::FIRST {
        return features_with(triangles, faces, placed);
    }
    let lying = super::place::lying(placed, lie, size).map_err(|why| why.shape_words(placed, face, on_axis))?;
    let found = features_with(triangles, faces, &lying)?;
    // An edge's shapes stay on its page, as found.
    let edge = is_edge(face);
    let back = |p: Point| if edge { p } else { first_frame(lie, size, p) };
    let shapes = found
        .shapes
        .into_iter()
        .map(|Found { region, feature }| Found { feature: feature_back(feature, region.outer.len(), face, lie, &back), region: laid_back(&region, lie, &back) })
        .collect();
    Ok(Features { shapes, ..found })
}

/// A point seen from above as the material lies as `lie`, in the frame of
/// the first lie: a turn over undoes itself.
fn first_frame(lie: Lie, size: [f64; 3], [x, y]: Point) -> Point {
    let [x, y, _] = super::place::point_as_lying(lie, size, [x, y, 0.0]).expect("a face's lie keeps the axes");
    [x, y]
}

/// A ring found as the material lies, as the drawing keeps it: each point
/// put back, and where the lie mirrors the drawing seen from above, the
/// order turned round, so that the outer ring is wound counter-clockwise
/// and the project as it lies, which mirrors and turns the order round
/// again, gives back the ring found.
fn ring_back(ring: &Ring, lie: Lie, back: &dyn Fn(Point) -> Point) -> Ring {
    let mut out: Ring = ring.iter().map(|p| back(*p)).collect();
    if lie.mirrors_plan() {
        out.reverse();
    }
    out
}

fn laid_back(region: &Region, lie: Lie, back: &dyn Fn(Point) -> Point) -> Region {
    Region::with_holes(ring_back(&region.outer, lie, back), region.holes.iter().map(|h| ring_back(h, lie, back)).collect())
}

/// A shape's feature found as the material lies, as the drawing keeps it:
/// its key and its levels' keys with the face, its levels' outlines put
/// back, and the stretch of an edge along part of its rim on the ring as
/// it is kept, the shape's outer ring being of `points` points.
fn feature_back(mut feature: Feature, points: usize, face: Face, lie: Lie, back: &dyn Fn(Point) -> Point) -> Feature {
    feature.key = keyed(face, &feature.key);
    if let Some(edge) = feature.edge.as_mut().filter(|_| lie.mirrors_plan()) {
        if let Some(along) = edge.along {
            let (from, to) = turned_round(points, along.from, along.to);
            edge.along = Some(crate::project::Along { from, to });
        }
    }
    for area in &mut feature.areas {
        area.key = if area.key.is_empty() { String::new() } else { keyed(face, &area.key) };
        area.outer = ring_back(&area.outer, lie, back);
        area.holes = area.holes.iter().map(|h| ring_back(h, lie, back)).collect();
    }
    feature
}

/// Of a stretch of a ring of `n` points, from the place `from` forward to
/// `to`, the same stretch on the ring turned round: places counted on the
/// ring as it is kept, from its first point.
pub(crate) fn turned_round(n: usize, from: f64, to: f64) -> (f64, f64) {
    let n = n as f64;
    // A place a hair before the first point is the first point, not past
    // the last edge.
    let back = |p: f64| Some((n - 1.0 - p).rem_euclid(n)).filter(|q| *q < n).unwrap_or(0.0);
    (back(to), back(from))
}
