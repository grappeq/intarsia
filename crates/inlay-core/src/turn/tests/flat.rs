//! A part with a flat at a slant to the bar's faces and a blind round hole
//! square to that flat, in a rectangular bar on the 4th axis: the part and
//! the bar the tests of a part's shapes of a direction are made on.
//!
//! The part is a box [`BOX`] large with the hole [`HOLE`] in its top, turned
//! about X so that its top, the flat, looks the way that turning the bar to an
//! angle brings up: at 30 degrees towards the back by 30 from straight up. As
//! its file has it, the corner of the box at the left, the front and the
//! bottom is at 0, 0, 0.

use super::edges::{closed, face_with_hole, put_together, volume, Laid, Run};
use super::*;
use crate::axis::{Angle, Bar, BarShape, Held, MachineAxis};
use crate::geom::fixtures::rect;
use crate::holes::PartFace;
use crate::model::fixtures::cap;
use crate::model::Triangle;
use crate::project::{DesignRegion, Layer, PlacedModel, Up};
use crate::turn::direction::features_of_direction;
use crate::turn::shapes::{face_of, features_of_face};

/// The box before it is turned: along the bar, along its top and across.
pub(crate) const BOX: [f64; 3] = [40.0, 18.0, 10.0];

/// The hole in the box's top: its centre from the box's left and from the
/// front of its top, its radius, how deep it is.
pub(crate) const HOLE: [f64; 4] = [13.0, 7.0, 2.5, 6.5];

/// The bar as it first lies: 120 long, 44 deep, 30 thick.
pub(crate) const BAR: [f64; 3] = [120.0, 44.0, 30.0];

/// The box of `size` with the hole `hole` in its top, its top turned to look
/// the way `degrees` brings up, with its faces as a reader hands them on.
pub(crate) fn flat_of([w, d, h]: [f64; 3], hole: [f64; 4], degrees: f64) -> (Vec<Triangle>, Vec<PartFace>) {
    let plain = |a: f64, b: f64| vec![(cap(&rect(0.0, 0.0, a, b), 0.0), Run::Plane([0.0, 0.0, 1.0]))];
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let away = |v: [f64; 3]| v.map(|v| -v);
    let faces: Vec<Laid> = vec![
        (face_with_hole(w, d, hole), [0.0, 0.0, h], [x, y, z]),
        (plain(w, d), [0.0, d, 0.0], [x, away(y), away(z)]),
        (plain(w, h), [0.0; 3], [x, z, away(y)]),
        (plain(w, h), [w, d, 0.0], [away(x), z, y]),
        (plain(d, h), [w, 0.0, 0.0], [y, z, x]),
        (plain(d, h), [0.0, d, 0.0], [away(y), z, away(x)]),
    ];
    let (s, c) = degrees.to_radians().sin_cos();
    let tilt = |[x, y, z]: [f64; 3]| [x, c * y + s * z, c * z - s * y];
    put_together(faces.into_iter().map(|(runs, corner, ways)| (runs, tilt(corner), ways.map(tilt))).collect())
}

/// The part: [`BOX`] with [`HOLE`], its flat brought up at `degrees`.
pub(crate) fn flat_part(degrees: f64) -> (Vec<Triangle>, Vec<PartFace>) {
    flat_of(BOX, HOLE, degrees)
}

/// `part` placed in the bar on its own bottom: the box round it from 20 along
/// the bar and 9 across, lifted by 5.
pub(crate) fn flat_placed(part: &[Triangle]) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "3".repeat(64),
        name: "flat.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at: [20.0, 9.0],
        lift: 5.0,
        size: [1.0; 3],
    };
    crate::parts::sized(part, &placing)
}

/// The rectangular bar on the axis with `part` in it and its shapes seen from
/// `faces` and `angles` in the drawing (ids from 100, in that order), and
/// `steps`; the module's size with no default typed.
pub(crate) fn flat_bar(part: &(Vec<Triangle>, Vec<PartFace>), faces: &[Face], angles: &[f64], steps: Vec<crate::project::Step>) -> Project {
    bar_with(part, flat_placed(&part.0), BAR, BarShape::Rectangular, faces, angles, steps)
}

/// As [`flat_bar`], the part placed as `placed` says in a bar `size` large, of
/// the section `shape`.
pub(crate) fn bar_with(part: &(Vec<Triangle>, Vec<PartFace>), placed: PlacedModel, size: [f64; 3], shape: BarShape, faces: &[Face], angles: &[f64], steps: Vec<crate::project::Step>) -> Project {
    let mut p = crate::build::tests::project();
    p.base.thickness = size[2];
    p.base.held = Held::Axis(Bar { shape, in_chuck: Some(10.0), ..Bar::default() });
    p.machine.axis = Some(MachineAxis { chuck_diameter: Some(50.0), axis_below_top: Some(120.0), back_y: Some(-20.0), ..MachineAxis::default() });
    (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (Some(3.0), Some(20.0), Some(3.0));
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (size[0], size[1]);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "flat".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.regions.clear();
    let of_faces = faces.iter().map(|face| features_of_face(&part.0, Some(&part.1), &placed, size, *face));
    let of_angles = angles
        .iter()
        .map(|angle| features_of_direction(&part.0, Some(&part.1), &placed, size, shape, Angle::of(*angle).unwrap()));
    for found in of_faces.chain(of_angles).flat_map(|found| found.unwrap().shapes) {
        let id = 100 + design.regions.len() as u32;
        design.regions.push(DesignRegion { id, color: None, layer: 1, outer: found.region.outer, holes: found.region.holes, open: false, feature: Some(found.feature) });
    }
    design.models = vec![placed];
    p.steps = steps;
    p.validate().unwrap();
    p
}

/// The ids of the shapes of [`flat_bar`] seen with the bar turned to `angle`.
pub(crate) fn ids_at(p: &Project, angle: f64) -> Vec<u32> {
    let of = SeenFrom::Angle(Angle::of(angle).unwrap());
    let regions = &p.design.as_ref().unwrap().regions;
    regions.iter().filter(|r| r.feature.as_ref().is_some_and(|f| face_of(&f.key) == of)).map(|r| r.id).collect()
}

/// A turn of the bar to `degrees`, as a step.
pub(crate) fn turn_to(id: &str, degrees: f64) -> crate::project::Step {
    step(id, Vec::new(), Task::Turn(Turn::to(degrees).unwrap()))
}

#[test]
fn the_part_with_a_flat_is_a_closed_solid() {
    let (part, faces) = flat_part(30.0);
    closed(&part);
    let hole = 0.5 * 64.0 * (std::f64::consts::TAU / 64.0).sin() * HOLE[2] * HOLE[2] * HOLE[3];
    let held = volume(&part);
    assert!((held - (BOX[0] * BOX[1] * BOX[2] - hole)).abs() < 1e-6, "{held}");
    assert!(crate::holes::fit(&faces, part.len()));
    let flat = faces[0].normal.unwrap();
    assert!(flat[0].abs() < 1e-12 && (flat[1] - 0.5).abs() < 1e-12 && (flat[2] - 0.75f64.sqrt()).abs() < 1e-12, "{flat:?}");
}
