//! Lines over picked faces: what they leave is asked at places all over the faces.

use super::shapes::{along, hexagon, hollowed, tapered_hexagon, Part, Section};
use crate::lathe::faces::lines::left_by;
use crate::lathe::faces::reached::{places, Search};
use crate::lathe::faces::{groups, lines, Face, Line, Mill, Tip};

fn mill(radius: f64, ridge: f64, stepover: f64) -> Mill {
    Mill { radius, ridge, stepover, along: [f64::NEG_INFINITY, f64::INFINITY], feet: true }
}

/// The lines over all of `faces`, and the most they leave anywhere on them.
fn cut(part: &Part, faces: &[Face], mill: &Mill) -> (Vec<Line>, f64) {
    let tip = Tip::new(&part.triangles);
    let search = Search { tip: &tip, radius: mill.radius, along: mill.along };
    let mut all = Vec::new();
    for group in groups(faces) {
        let own = lines(&tip, faces, &group, mill);
        assert_eq!(own, lines(&tip, faces, &group, mill), "not the same twice");
        for two in own.windows(2) {
            assert!(two[0].angle < two[1].angle || (two[0].angle <= two[1].angle && two[0].across < two[1].across), "{two:?}");
        }
        assert!(own.iter().all(|line| (group.from - 1e-6..=group.from + group.turns + 1e-6).contains(&line.angle)));
        all.extend(own);
    }
    let left = faces.iter().flat_map(places).map(|(_, p)| all.iter().map(|line| left_by(&search, line, p, 0.0)).fold(f64::INFINITY, f64::min));
    let most = left.fold(0.0, f64::max);
    (all, most)
}

/// A hexagon with its corners rounded and a taper at one end, turned to no quarter: at most
/// the ridge stays, with a wide mill and with one narrower than the flats.
fn hexagon_cut(radius: f64, ridge: f64, stepover: f64) {
    let part = tapered_hexagon().turned(17.3);
    let all: Vec<[usize; 2]> = (0..2).flat_map(|band| (0..12).map(move |side| [band, side])).collect();
    let faces = part.of(&all);
    let (lines, most) = cut(&part, &faces, &mill(radius, ridge, stepover));
    assert!(most <= ridge + 1e-3, "{most} with {radius}");
    assert!(lines.len() < 600, "{}", lines.len());
}

#[test]
fn a_hexagon_is_cut_to_within_the_ridge_by_a_wide_mill() {
    hexagon_cut(3.0, 0.005, 2.0);
}

#[test]
fn a_hexagon_is_cut_to_within_the_ridge_by_a_narrow_mill() {
    hexagon_cut(1.0, 0.02, 0.8);
}

#[test]
fn a_flat_takes_one_line_or_as_many_as_it_is_wide() {
    let part = tapered_hexagon();
    let flat = part.of(&[[1, 0]]);
    // 4.42 wide between its roundings.
    let (one, most) = cut(&part, &flat, &mill(3.0, 0.005, 2.0));
    assert_eq!((one.len(), one[0].along), (1, [6.0, 30.0]));
    assert!(one[0].across.abs() < 1e-9 && one[0].angle.abs() < 1e-6 && most < 1e-9, "{one:?} {most}");
    let (several, most) = cut(&part, &flat, &mill(1.0, 0.005, 0.8));
    assert_eq!(several.len(), 5);
    assert!(several.windows(2).all(|two| two[1].across - two[0].across <= 0.8 + 1e-9) && most < 0.02, "{several:?} {most}");
}

/// A corner takes no more lines than its ridge asks: 0.5 round and 0.005 over it are 16.2°.
#[test]
fn a_corner_takes_lines_by_its_ridge() {
    let flat = 5.0 * 30f64.to_radians().cos();
    let part = along(&[(0.0, hexagon(flat, 0.5, 60)), (20.0, hexagon(flat, 0.5, 60))]);
    let corner = part.of(&[[0, 1]]);
    let (lines, most) = cut(&part, &corner, &mill(1.5, 0.005, 1.0));
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert!(most <= 0.0055, "{most}");
    // Each over the corner as it then stands, which is 4.42 / 2 to the side of the axis.
    assert!((lines[0].across - lines[4].across - 4.42).abs() < 0.2, "{lines:?}");
}

#[test]
fn a_round_face_takes_lines_all_round() {
    let ring = |x: f64| -> (f64, Section) { (x, ((0..90).map(|i| super::shapes::way(4.0 * f64::from(i)).map(|v| v * 5.0)).collect(), vec![90])) };
    let part = along(&[ring(0.0), ring(10.0)]);
    let (lines, most) = cut(&part, &part.of(&[[0, 0]]), &mill(1.5, 0.02, 1.0));
    // 0.02 over 5 is 10.2°.
    assert!((35..=38).contains(&lines.len()), "{}", lines.len());
    // It is made of flats that are 0.003 deep.
    assert!(most <= 0.0235, "{most}");
}

/// In a hollow the rim cuts, and leaves steps no higher than the ridge.
#[test]
fn a_hollow_is_cut_to_within_the_ridge() {
    let part = hollowed(6.0, 5.0, 9.0, 40).turned(200.0);
    let (_, most) = cut(&part, &part.of(&[[0, 0]]), &mill(1.0, 0.02, 0.5));
    // The hollow is made of flats of 0.36 that are 0.003 deep.
    assert!(most <= 0.025, "{most}");
}

/// A flat with a wall along one side of it, narrower than the mill: over its middle the mill
/// would stand on the wall, so the line goes beside it, and the one over the middle is left out.
#[test]
fn a_flat_beside_a_wall_takes_its_line_off_the_wall() {
    let corners = vec![[-6.0, 2.0], [1.0, 2.0], [1.0, 6.0], [6.0, 6.0], [6.0, -6.0], [-6.0, -6.0]];
    let step = |x: f64| -> (f64, Section) { (x, (corners.clone(), vec![1; 6])) };
    let part = along(&[step(0.0), step(20.0)]).turned(33.0);
    let (lines, most) = cut(&part, &part.of(&[[0, 0]]), &mill(5.0, 0.005, 3.0));
    assert!(most <= 0.05 && lines.iter().all(|line| line.across + 5.0 <= 1.0), "{lines:?} {most}");
}
