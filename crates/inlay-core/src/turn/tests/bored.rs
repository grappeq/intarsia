//! The box of [`flat`](super::flat) with another hole in its top: one right
//! through it, and one that ends in a point.

use super::edges::{closed, face_with_hole, put_together, volume, Laid, Run};
use super::flat::{BOX, HOLE};
use crate::geom::fixtures::{circle, rect};
use crate::holes::PartFace;
use crate::model::fixtures::cap;
use crate::model::Triangle;

type P3 = [f64; 3];

/// The box, its top and its bottom as given, tilted so that its top looks the
/// way `degrees` brings up.
fn boxed(top: Vec<(Vec<Triangle>, Run)>, bottom: Vec<(Vec<Triangle>, Run)>, degrees: f64) -> (Vec<Triangle>, Vec<PartFace>) {
    let [w, d, h] = BOX;
    let plain = |a: f64, b: f64| vec![(cap(&rect(0.0, 0.0, a, b), 0.0), Run::Plane([0.0, 0.0, 1.0]))];
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let away = |v: P3| v.map(|v| -v);
    let faces: Vec<Laid> = vec![
        (top, [0.0, 0.0, h], [x, y, z]),
        (bottom, [0.0, d, 0.0], [x, away(y), away(z)]),
        (plain(w, h), [0.0; 3], [x, z, away(y)]),
        (plain(w, h), [w, d, 0.0], [away(x), z, y]),
        (plain(d, h), [w, 0.0, 0.0], [y, z, x]),
        (plain(d, h), [0.0, d, 0.0], [away(y), z, away(x)]),
    ];
    let (s, c) = degrees.to_radians().sin_cos();
    let tilt = |[x, y, z]: P3| [x, c * y + s * z, c * z - s * y];
    put_together(faces.into_iter().map(|(runs, corner, ways)| (runs, tilt(corner), ways.map(tilt))).collect())
}

/// The box with its hole right through, 10 deep.
pub(crate) fn through_part(degrees: f64) -> (Vec<Triangle>, Vec<PartFace>) {
    let [w, d, h] = BOX;
    let [cx, cy, r, _] = HOLE;
    let mut top = face_with_hole(w, d, [cx, cy, r, h]);
    top.truncate(2);
    let mut bottom = face_with_hole(w, d, [cx, d - cy, r, h]);
    bottom.truncate(1);
    boxed(top, bottom, degrees)
}

/// The box with its hole ending, where its floor was, in a point of `angle`
/// degrees.
pub(crate) fn pointed_part(degrees: f64, angle: f64) -> (Vec<Triangle>, Vec<PartFace>) {
    let [w, d, _] = BOX;
    let [cx, cy, r, deep] = HOLE;
    let mut top = face_with_hole(w, d, HOLE);
    let ring = circle(cx, cy, r, 64);
    let tip = [cx, cy, -deep - r / (angle / 2.0).to_radians().tan()];
    let point = (0..64).map(|k| [[ring[k][0], ring[k][1], -deep], [ring[(k + 1) % 64][0], ring[(k + 1) % 64][1], -deep], tip]).collect();
    top[2] = (point, Run::Point([cx, cy], r, angle / 2.0));
    let plain = vec![(cap(&rect(0.0, 0.0, w, d), 0.0), Run::Plane([0.0, 0.0, 1.0]))];
    boxed(top, plain, degrees)
}

#[test]
fn the_bored_boxes_are_closed_solids() {
    let round = 0.5 * 64.0 * (std::f64::consts::TAU / 64.0).sin() * HOLE[2] * HOLE[2];
    let point = round * HOLE[2] / 59f64.to_radians().tan() / 3.0;
    for (part, bored) in [(through_part(30.0), round * BOX[2]), (pointed_part(30.0, 118.0), round * HOLE[3] + point)] {
        closed(&part.0);
        assert!(crate::holes::fit(&part.1, part.0.len()));
        let held = volume(&part.0);
        assert!((held - (BOX[0] * BOX[1] * BOX[2] - bored)).abs() < 1e-6, "{held}");
    }
}
