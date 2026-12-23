//! A part is said to be wholly outside the bar where it is, and nowhere else.
//! The part is the box of `flat`, whose section is a rectangle known by hand:
//! with its shapes at the angle its flat is brought up by, all of where it is
//! is known.

use super::flat::{flat_of, flat_placed};
use super::room::drawn;
use super::*;
use crate::axis::BarShape;
use crate::geom::{point_segment_distance, Region};
use crate::project::{Design, PlacedModel};
use crate::turn::room::Page;
use crate::turn::wholly_out::is;

/// The part and its shapes moved by `dy` back and `dz` up in the bar.
fn moved(design: &Design, page: Page, [dy, dz]: [f64; 2]) -> Design {
    let mut design = design.clone();
    let (o, p) = (page.of([0.0, 0.0]), page.of([dy, dz]));
    let (across, up) = (p[0] - o[0], p[1] - o[1]);
    let ring = |ring: &mut Vec<[f64; 2]>| ring.iter_mut().for_each(|p| p[1] += across);
    design.models[0].at[1] += dy;
    design.models[0].lift += dz;
    for r in &mut design.regions {
        ring(&mut r.outer);
        r.holes.iter_mut().for_each(ring);
        let f = r.feature.as_mut().unwrap();
        f.floor += up;
        for area in &mut f.areas {
            ring(&mut area.outer);
            area.holes.iter_mut().for_each(ring);
            area.floor += up;
        }
    }
    design
}

/// How far two convex rings are apart, 0 where they meet.
fn apart(a: &[[f64; 2]], b: &[[f64; 2]]) -> f64 {
    let from = |a: &[[f64; 2]], b: &[[f64; 2]]| {
        let ring = Region::new(b.to_vec());
        a.iter().map(|p| if ring.contains(*p) { 0.0 } else { ring.distance_to_boundary(*p) }).fold(f64::INFINITY, f64::min)
    };
    let edges = |r: &[[f64; 2]]| (0..r.len()).map(|k| (r[k], r[(k + 1) % r.len()])).collect::<Vec<_>>();
    let side = |o: [f64; 2], u: [f64; 2], v: [f64; 2]| (u[0] - o[0]) * (v[1] - o[1]) - (u[1] - o[1]) * (v[0] - o[0]);
    let cross = edges(a).into_iter().any(|(p, q)| edges(b).into_iter().any(|(r, s)| side(p, q, r) * side(p, q, s) < 0.0 && side(r, s, p) * side(r, s, q) < 0.0));
    if cross { 0.0 } else { from(a, b).min(from(b, a)) }
}

/// The part moved step by step all round the bar and through it.
fn round_the_bar(shape: BarShape, size: [f64; 3], degrees: f64, reaches: f64) {
    let [w, d, h] = [40.0, 18.0, 10.0];
    let part = flat_of([w, d, h], [13.0, 7.0, 2.5, 6.5], degrees);
    let (s, c) = degrees.to_radians().sin_cos();
    let corners = [[0.0, 0.0], [d, 0.0], [d, h], [0.0, h]].map(|[y, z]| [c * y + s * z, c * z - s * y]);
    let least = |k: usize| corners.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
    let corners = corners.map(|p| [p[0] - least(0), p[1] - least(1)]);
    // Found with the part in the middle.
    let middle = [(size[1] - 20.0) / 2.0, (size[2] - 20.0) / 2.0];
    let placed = crate::parts::sized(&part.0, &PlacedModel { at: [20.0, middle[0]], lift: middle[1], ..flat_placed(&part.0) });
    let (design, page) = drawn(&part, &placed, size, shape, degrees);
    let bar = |less: f64| vec![[less, less], [size[1] - less, less], [size[1] - less, size[2] - less], [less, size[2] - less]];
    let (mut out, mut inside) = (0, 0);
    let steps = 24;
    for i in 0..=steps {
        for k in 0..=steps {
            let by = [i, k].map(|v| (f64::from(v) / f64::from(steps) * 2.0 - 1.0) * reaches + 0.013);
            let there = corners.map(|p| [p[0] + middle[0] + by[0], p[1] + middle[1] + by[1]]);
            // How far it is off a bar smaller all round by `less`.
            let off = |less: f64| match shape {
                BarShape::Rectangular => apart(&there, &bar(less)),
                BarShape::Round => {
                    let o = [size[1] / 2.0, size[2] / 2.0];
                    let near = (0..4).map(|k| point_segment_distance(o, there[k], there[(k + 1) % 4])).fold(f64::INFINITY, f64::min);
                    if Region::new(there.to_vec()).contains(o) { 0.0 } else { (near - size[2] / 2.0 + less).max(0.0) }
                }
            };
            let design = moved(&design, page, by);
            let said = is(&design, &design.models[0], page, shape);
            let what = format!("{shape:?} {degrees} {by:?}: {}", off(0.0));
            if off(0.0) > 0.02 {
                assert!(said, "{what}");
                out += 1;
            } else if off(0.03) == 0.0 {
                assert!(!said, "{what}");
                inside += 1;
            }
        }
    }
    assert!(out > 50 && inside > 50, "{shape:?} {degrees}: {out} {inside}");
}

#[test]
fn a_part_is_wholly_outside_a_rectangular_bar_where_it_is_and_nowhere_else() {
    for degrees in [30.0, 75.0, 120.0, 210.0, 300.0, 337.5] {
        round_the_bar(BarShape::Rectangular, [120.0, 44.0, 30.0], degrees, 45.0);
    }
}

/// In the corner between the circle and the box round it too.
#[test]
fn a_part_is_wholly_outside_a_round_bar_where_it_is_and_nowhere_else() {
    for degrees in [30.0, 120.0, 210.0, 337.5] {
        round_the_bar(BarShape::Round, [120.0, 44.0, 44.0], degrees, 45.0);
    }
}
