//! A part's triangles turned by any rotation (`place::triangles_turned`):
//! the 24 lies give the bits they always gave, and a turn that is no quarter
//! turn sets the material's box on 0.

use crate::model::Triangle;
use crate::turn::place::{triangles_as_lying, triangles_turned};
use crate::turn::Lie;

/// Every one of the 24 lies.
pub(crate) fn all_lies() -> Vec<Lie> {
    let mut out = Vec::new();
    for p in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        for signs in 0..8u8 {
            let mut m = [[0i8; 3]; 3];
            for i in 0..3 {
                m[i][p[i]] = if signs & (1 << i) == 0 { 1 } else { -1 };
            }
            out.extend(Lie::of_rotation(m));
        }
    }
    out
}

/// How `triangles_as_lying` worked before it took any rotation, axis by
/// axis: kept here to hold the new working to it, bit for bit.
fn as_lying_before(triangles: &[Triangle], lie: Lie, size: [f64; 3]) -> Vec<Triangle> {
    let m = lie.rotation();
    let ax = [0, 1, 2].map(|i| {
        let j = (0..3).find(|&j| m[i][j] != 0).unwrap_or(i);
        (j, m[i][j])
    });
    let at = |p: [f64; 3]| ax.map(|(j, s)| if s > 0 { p[j] } else { size[j] - p[j] });
    triangles.iter().map(|t| t.map(at)).collect()
}

fn bits(triangles: &[Triangle]) -> Vec<u64> {
    triangles.iter().flatten().flatten().map(|v| v.to_bits()).collect()
}

/// Numbers that a product or a sum would move by a bit: -0, a third, a
/// tenth past a large number, the smallest above 0.
fn awkward() -> Vec<Triangle> {
    vec![
        [[-0.0, 0.1, 1.0 / 3.0], [12.3, 7.000000000000001, 0.0], [f64::MIN_POSITIVE, 44.03, 16.02]],
        [[60.04, -0.0, 1e-300], [0.30000000000000004, 1e15 + 0.1, 2.5], [59.99999999999999, 43.99, -0.0]],
    ]
}

#[test]
fn the_24_lies_give_the_bits_they_gave() {
    let lies = all_lies();
    assert_eq!(lies.len(), 24);
    for size in [[60.0, 44.0, 16.0], [60.04, 44.03, 16.02]] {
        for lie in &lies {
            let old = as_lying_before(&awkward(), *lie, size);
            let new = triangles_as_lying(&awkward(), *lie, size).unwrap();
            assert_eq!(bits(&new), bits(&old), "{:?} {size:?}", lie.rotation());
            let given = triangles_turned(&awkward(), lie.rotation().map(|row| row.map(f64::from)), size);
            assert_eq!(bits(&given), bits(&old), "{:?} {size:?}", lie.rotation());
        }
    }
}

/// A turn about X by `degrees`, row by row: Y towards Z.
pub(crate) fn about_x(degrees: f64) -> [[f64; 3]; 3] {
    let (s, c) = degrees.to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// Turned by 30 degrees about X, a material 60 by 44 by 16 has its box at
/// 0: X as it was, its corners where the turn takes them and moved by the
/// lowest; a point inside stays inside the box turned. A rotation of
/// numbers close to the 24 but not one of them is turned by numbers too.
#[test]
fn a_turn_by_30_degrees_about_x_sets_the_box_on_0() {
    let size = [60.0, 44.0, 16.0];
    let r = about_x(30.0);
    let (s, c) = 30f64.to_radians().sin_cos();
    let corners: Vec<[f64; 3]> = (0..8).map(|k| [0, 1, 2].map(|i| if k & (1 << i) == 0 { 0.0 } else { size[i] })).collect();
    let tri: Vec<Triangle> = corners.chunks(2).map(|c2| [c2[0], c2[1], c2[1]]).collect();
    let turned = triangles_turned(&tri, r, size);
    let points: Vec<[f64; 3]> = turned.iter().flatten().copied().collect();
    let low = [0, 1, 2].map(|i| points.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min));
    let high = [0, 1, 2].map(|i| points.iter().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max));
    for i in 0..3 {
        assert!(low[i].abs() < 1e-12, "{low:?}");
    }
    let want = [60.0, 44.0 * c + 16.0 * s, 44.0 * s + 16.0 * c];
    for i in 0..3 {
        assert!((high[i] - want[i]).abs() < 1e-9, "{high:?} against {want:?}");
    }
    // The corner at the front of the bottom, 0, 0, 0, goes up the turned
    // front by nothing along Y and is lifted by 16 sin 30 less nothing: it
    // lies at Y 16 sin 30, Z 0.
    let origin = triangles_turned(&[[[0.0; 3]; 3]], r, size)[0][0];
    assert!((origin[1] - 16.0 * s).abs() < 1e-12 && origin[2].abs() < 1e-12, "{origin:?}");
    // Not a quarter turn by a hair: turned by numbers, not taken axis by axis.
    let mut near = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];
    near[1][2] = -1.0 + 1e-12;
    let p = triangles_turned(&[[[1.0, 2.0, 3.0]; 3]], near, size)[0][0];
    assert!((p[1] - (16.0 - 3.0)).abs() < 1e-9 && (p[2] - 2.0).abs() < 1e-9, "{p:?}");
}
