//! A part's lines round the axis, and what a cut took of it.

use super::*;
use crate::model::Triangle;

/// A prism along the bar from `x0` to `x1` over a section that bulges
/// everywhere, its corners across and up from the axis.
pub(crate) fn prism(section: &[[f64; 2]], [x0, x1]: [f64; 2]) -> Vec<Triangle> {
    let n = section.len();
    let at = |x: f64, k: usize| [x, section[k % n][0], section[k % n][1]];
    let mut out = Vec::new();
    for k in 0..n {
        out.push([at(x0, k), at(x0, k + 1), at(x1, k + 1)]);
        out.push([at(x0, k), at(x1, k + 1), at(x1, k)]);
        if k > 1 {
            out.push([at(x0, 0), at(x0, k), at(x0, k - 1)]);
            out.push([at(x1, 0), at(x1, k - 1), at(x1, k)]);
        }
    }
    out
}

/// A round of `radius` in so many flats that it is it to a thousandth.
pub(crate) fn round(radius: f64) -> Vec<[f64; 2]> {
    let radius = radius / (std::f64::consts::PI / 256.0).cos().sqrt();
    (0..256).map(|k| f64::from(k) * std::f64::consts::TAU / 256.0).map(|a| [radius * a.sin(), radius * a.cos()]).collect()
}

fn lines(part: &[Triangle], cell: f64) -> (Around, Vec<f32>) {
    let like = Around::uncut(ROUND, 30.0, cell);
    let lines = lines_of(part, &like);
    (like, lines)
}

/// How far a line in the direction `degrees` goes in a section that bulges
/// everywhere, wound front to back over the top: to the furthest side.
fn reaches(section: &[[f64; 2]], degrees: f64) -> Option<f64> {
    let (s, c) = degrees.to_radians().sin_cos();
    let n = section.len();
    (0..n)
        .filter_map(|k| {
            let (p, q) = (section[k], section[(k + 1) % n]);
            let e = [q[0] - p[0], q[1] - p[1]];
            let det = e[0] * c - e[1] * s;
            let t = (p[1] * s - p[0] * c) / det;
            let r = p[0] * s + p[1] * c + t * (e[0] * s + e[1] * c);
            (det.abs() > 1e-12 && (0.0..=1.0).contains(&t) && r >= 0.0).then_some(r)
        })
        .fold(None, |most: Option<f64>, r| Some(most.map_or(r, |most| most.max(r))))
}

/// Each line is the least of nine true lines: with the axis inside the section
/// and outside it, across the first row, and with nothing said past the part.
#[test]
fn a_parts_lines_are_the_least_of_nine_true_ones() {
    let askew = vec![[-3.0, -4.0], [-5.5, 2.0], [1.0, 7.0], [6.0, 3.0], [2.0, -6.0]];
    let beside = vec![[-2.0, 3.0], [-1.0, 8.0], [4.0, 6.0], [3.5, 2.5]];
    for section in [askew, beside] {
        let (like, lines) = lines(&prism(&section, [6.04, 21.57]), 0.3);
        let (nx, rows) = (like.map().nx, like.map().ny);
        let mut held = 0;
        for row in 0..rows {
            let around = [row + rows - 1, row, row + 1].map(|r| reaches(&section, like.direction(r % rows)));
            let least = around.into_iter().try_fold(f64::INFINITY, |least, r| Some(least.min(r?)));
            for i in 0..nx {
                let x = like.map().centre(i, 0)[0];
                let got = lines[row * nx + i];
                let inside = x - 0.3 > 6.04 && x + 0.3 < 21.57;
                match least.filter(|_| inside) {
                    Some(least) => {
                        assert!((f64::from(got) + like.sweeps() - least).abs() < 1e-4, "{x} {row}: {got} {least}");
                        held += 1;
                    }
                    None => assert!(got.is_nan(), "{x} {row}: {got}"),
                }
            }
        }
        assert!(held > 1000);
    }
}

/// The bar uncut and turned to 7 mm between 12 and 18 along it.
fn cut_to_seven() -> (Vec<f32>, Around) {
    let stroke = Stroke { from: [15.0, 0.0, 7.0], to: [15.0, 0.0, 7.0], turned: [20.0, 380.0] };
    let (fresh, after) = cut(ROUND, 30.0, 0.1, &ToolProfile::flat(6.0), &[stroke]);
    (fresh.map().z.clone(), after)
}

/// A part half a millimetre larger than what was cut is cut into by that, over
/// the cut's width; one as large, or smaller, is not.
#[test]
fn a_wrong_radius_is_found() {
    let (before, after) = cut_to_seven();
    let of = |radius: f64| cut_into(&lines(&prism(&round(radius), [4.0, 26.0]), 0.1).1, &before, &after, 0.05);
    let found = of(7.5).unwrap();
    assert!((found.most - 0.5).abs() < 2e-3 && (12.0..18.0).contains(&found.along), "{found:?}");
    assert!((found.area - 7.5 * std::f64::consts::TAU * 6.0).abs() < 6.0, "{found:?}");
    assert_eq!((of(7.0), of(6.5)), (None, None));
    assert!(of(7.053).is_some() && of(7.045).is_none());
}

/// Material that was gone before is not this cut's to say.
#[test]
fn only_what_was_cut_since_is_said() {
    let (_, after) = cut_to_seven();
    let part = lines(&prism(&round(7.5), [4.0, 26.0]), 0.1).1;
    assert_eq!(cut_into(&part, &after.map().z.clone(), &after, 0.05), None);
}

/// A part that stands only at the back, cut into over the seam or beside it: the
/// place is the middle of where it is deepest.
#[test]
fn the_place_of_a_cut_is_the_middle_of_where_it_is_deepest() {
    let (before, after) = cut_to_seven();
    for middle in [0.0f64, 90.0, 201.5, 355.0] {
        // A flat 7.4 from the axis, square to the direction.
        let (s, c) = middle.to_radians().sin_cos();
        let at = |u: f64, v: f64| [u * c + v * s, v * c - u * s];
        let part = lines(&prism(&[at(-2.0, 3.0), at(-2.0, 7.4), at(2.0, 7.4), at(2.0, 3.0)], [14.0, 17.0]), 0.1).1;
        let found = cut_into(&part, &before, &after, 0.05).unwrap();
        // Deepest at the corners of the flat, and as deep at both.
        let off = (found.round - middle + 180.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 16.0 && (found.along - 15.5).abs() < 1.5, "{middle}: {found:?}");
        assert!(found.most > 0.4, "{found:?}");
    }
}

#[test]
fn a_cut_into_a_part_is_said_in_short() {
    let cut = CutRound { most: 0.2034, along: 30.05, round: 120.0, area: 56.7 };
    assert_eq!(cut.said("knob"), "Cuts into the part \"knob\": up to 0.2 mm deep, the deepest 30.1 mm along the bar and 120 degrees round it, over about 57 mm².");
    assert!(CutRound { area: 0.04, ..cut }.said("knob").ends_with("over less than 0.1 mm²."));
}
