//! A part stood as the bar on the 4th axis lies at any angle.
//!
//! A placing ([`PlacedModel`]) stands one of six sides of a part up, so none
//! holds a part turned about X by 30 degrees. The part itself is turned
//! instead: the triangles and the faces of its file, and beside them a placing
//! that stands them as they are and only moves them ([`Stood`]). What reads a
//! part and a placing (`features`, `holes`, `levels`) runs on the two
//! unchanged.
//!
//! **Where it stands** is the page of the direction: the bar seen from above
//! once it is turned there, X from 0 along the bar, Y from the edge of the bar
//! as it is seen, heights above the lowest the bar reaches there. It is as
//! large as [`super::Lying::size`] says, the axis in its middle both ways. Of
//! a rectangular bar that is where [`super::place::triangles_turned`] puts a
//! part, and at 0, 90, 180 and 270 degrees where
//! [`super::place::point_as_lying`] does. Of a round one it is not
//! `triangles_turned`, which goes by the box round the bar as it first lay: a
//! round bar is seen as wide at every angle.
//!
//! **The triangles are turned and not moved**, so that a point of the part has
//! the same numbers in them wherever the part lies in the bar: the keys of its
//! shapes are taken from those.

use super::Lying;
use crate::axis::{Angle, BarShape};
use crate::holes::{PartFace, Placing};
use crate::model::{extent, Triangle};
use crate::project::PlacedModel;
use crate::toolpath::P3;

/// A part turned as the bar lies at an angle.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stood {
    /// The triangles of its file, in the file's order, turned as the part
    /// stands in the material and as the bar is turned, about the file's own
    /// origin.
    pub triangles: Vec<Triangle>,
    /// The faces of its file, turned so.
    pub faces: Option<Vec<PartFace>>,
    /// Where those stand on the page of the direction: `placed.place` of
    /// `triangles` is the part there, no side turned up and no turn made.
    pub placed: PlacedModel,
    /// Where in the numbers of `triangles` the lowest corner of the part's own
    /// box is, as the part stood before it was turned in its place: the point
    /// a placing says the place of ([`super::kept_place`]).
    pub corner: P3,
}

/// How far a part may reach past the bar and still be inside it, mm: what a
/// part's triangles, kept in single precision, are off by, and no cut.
const INSIDE: f64 = 1e-4;

/// How far a flat may be off the angle and be brought level by it, degrees:
/// the half of a thousandth an angle is rounded by, and what a triangle's own
/// direction is off by.
const ROUNDED: f64 = 0.0006;

/// Less than this off the angle, in degrees, a flat is level as it is: 100 mm
/// across, it is off by a fiftieth of a micron.
const LEVEL_AS_IT_IS: f64 = 1e-5;

type Matrix = [[f64; 3]; 3];

/// The rotation about X by `degrees`, right-handed, row by row: that of
/// [`super::Slant::rotation`], of any number of places.
fn about_x(degrees: f64) -> Matrix {
    let (s, c) = degrees.to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn times([a, b, c]: Matrix, p: P3) -> P3 {
    [a, b, c].map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2])
}

/// Where a point of the material as it first lay, X and Y from its lower left
/// corner and Z above its bottom, lies on the page of a direction, the bar
/// turned by `rotation` about its middle: the bar `size` large as it first
/// lay, and `seen` large on that page. The bar turned to an angle is
/// `on_page(Lying::numbers(), size, Lying::size(size, shape))`.
pub(crate) fn on_page(rotation: Matrix, size: [f64; 3], seen: [f64; 3]) -> impl Fn(P3) -> P3 {
    move |[x, y, z]| {
        let [_, y, z] = times(rotation, [0.0, y - size[1] / 2.0, z - size[2] / 2.0]);
        [x, y + seen[1] / 2.0, z + seen[2] / 2.0]
    }
}

/// The part placed as `placed` says, its file's `triangles` and `faces`, as
/// the bar `size` large as it first lay and of the section `shape` has it
/// turned to `angle`.
///
/// None where the part does not stand inside the bar, across it: it reaches
/// past a side of a rectangular one or out of a round one, by its triangles
/// and not by the box round them. Along the bar it is not asked, as it is not
/// of a part seen from an edge. A part with no triangles that are numbers is
/// handed on as it is.
///
/// **A flat whose own angle has more places than a thousandth of a degree** is
/// taken as level at the angle it is brought up by: the part is turned to the
/// flat's own angle. The two are half a thousandth of a degree apart at most,
/// under half a micron on a bar 92 mm across; read as it lies, a flat 12 mm
/// wide would be a slope and no floor.
pub(crate) fn stood(triangles: &[Triangle], faces: Option<&[PartFace]>, placed: &PlacedModel, size: [f64; 3], shape: BarShape, angle: Angle) -> Option<Stood> {
    let finite: Vec<Triangle> = triangles.iter().filter(|t| t.iter().flatten().all(|v| v.is_finite())).copied().collect();
    let Some(placing) = Placing::of(placed, &finite) else {
        return Some(Stood { triangles: triangles.to_vec(), faces: faces.map(<[PartFace]>::to_vec), placed: placed.clone(), corner: [0.0; 3] });
    };
    if !finite.iter().flatten().all(|p| inside(placing.point(*p), size, shape)) {
        return None;
    }
    let rotation = about_x(angle.degrees() + off_level(&finite, &placing, angle));
    // The file turned as the part stands in the material, then as the bar is.
    let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|axis| times(rotation, placing.direction(axis)));
    let whole: Matrix = [0, 1, 2].map(|i| [0, 1, 2].map(|j| axes[j][i]));
    let turned = |ts: &[Triangle]| -> Vec<Triangle> { ts.iter().map(|t| t.map(|p| times(whole, p))).collect() };
    let (low, high) = extent(&turned(&finite))?;
    let own = finite.iter().map(|t| t.map(|p| placed.up.stand(p))).collect::<Vec<Triangle>>();
    let corner = times(whole, placed.up.unstand(extent(&own)?.0));
    let origin = on_page(rotation, size, Lying::at(angle).size(size, shape))(placing.point([0.0; 3]));
    let faces = faces.map(|faces| {
        let way = |v: Option<P3>| v.map(|v| times(whole, v));
        faces.iter().map(|face| PartFace { normal: way(face.normal), axis: way(face.axis), at: way(face.at), ..face.clone() }).collect()
    });
    let placed = PlacedModel {
        up: crate::project::Up::PlusZ,
        turn: 0.0,
        at: [low[0] + origin[0], low[1] + origin[1]],
        // Inside the bar it is never below the lowest the bar reaches, but
        // for a rounding.
        lift: (low[2] + origin[2]).max(0.0),
        size: [0, 1, 2].map(|k| (high[k] - low[k]).max(PlacedModel::LEAST_SIZE)),
        ..placed.clone()
    };
    Some(Stood { triangles: turned(triangles), faces, placed, corner })
}

/// Whether a point of the material as it first lay is inside the bar, across
/// it.
fn inside([_, y, z]: P3, size: [f64; 3], shape: BarShape) -> bool {
    match shape {
        BarShape::Rectangular => [(y, size[1]), (z, size[2])].iter().all(|&(v, most)| v >= -INSIDE && v <= most + INSIDE),
        BarShape::Round => (y - size[1] / 2.0).hypot(z - size[2] / 2.0) <= size[2] / 2.0 + INSIDE,
    }
}

/// How far the part's flats that `angle` brings up lie off it, degrees, by
/// their triangles, each counted by its area: 0 where none is brought up, and
/// where they are level as it is.
fn off_level(triangles: &[Triangle], placing: &Placing, angle: Angle) -> f64 {
    let mut sum = [0.0; 2];
    for [a, b, c] in triangles {
        let side = |p: &P3| [0, 1, 2].map(|k| p[k] - a[k]);
        let [x, y, z] = placing.direction(crate::holes::cross(side(b), side(c)));
        let across = y.hypot(z);
        let off = off(y, z, angle);
        if across > 0.0 && off.abs() <= ROUNDED && x.abs() <= across * ROUNDED.to_radians() {
            sum = [sum[0] + y, sum[1] + z];
        }
    }
    if sum == [0.0; 2] {
        return 0.0;
    }
    let off = off(sum[0], sum[1], angle);
    if off.abs() > LEVEL_AS_IT_IS { off } else { 0.0 }
}

/// How far the angle that brings a direction up, `y` and `z` across the bar,
/// is past `angle`, degrees, from -180 to 180.
fn off(y: f64, z: f64, angle: Angle) -> f64 {
    (y.atan2(z).to_degrees() - angle.degrees() + 180.0).rem_euclid(360.0) - 180.0
}
