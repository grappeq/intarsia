//! A part that stands wholly outside the bar is refused at every slant, and one
//! that may only reach out of it is built with a word. `slant_hangs_out` has
//! what is said of the latter, and `turn::tests::wholly_out` where a part is
//! outside, held against its section by hand; here is what the step says.
//!
//! The part of `flat` is 18 deep and 10 high as it is seen at its angle a, so
//! that as the bar first lay it is 18 |cos a| + 10 |sin a| deep: 17.66 at 120
//! and at 300. Turned by 23 in its place its box is 14.39 deeper either way, so
//! that the box is no sign of it.

use super::slant_tied::{drilling, held, made, with, Way, PLAIN};
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;
use crate::turn::tests::flat::turn_to;

const DEEP: [f64; 3] = [120.0, 60.0, 60.0];

/// The part in the bar at `degrees`, then moved with its shapes by `dy` back
/// and `dz` up, its hole drilled.
fn moved(size: [f64; 3], degrees: f64, turn: f64, [dy, dz]: [f64; 2]) -> Project {
    let way = Way { degrees, turn, at: [20.0, if turn == 0.0 { 20.0 } else { 6.0 }], lift: 21.0, ..PLAIN };
    let p = held(way, size);
    let mut p = with(&p, vec![turn_to("t", degrees), drilling(&p)]);
    for tool in &mut p.tools {
        (tool.flute_length, tool.length) = (Some(100.0), Some(110.0));
    }
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(200.0);
    let (s, c) = degrees.to_radians().sin_cos();
    let (across, up) = (dy * c - dz * s, dy * s + dz * c);
    let design = p.design.as_mut().unwrap();
    design.models[0].at[1] += dy;
    design.models[0].lift += dz;
    let ring = |ring: &mut Vec<[f64; 2]>| ring.iter_mut().for_each(|p| p[1] += across);
    for r in &mut design.regions {
        ring(&mut r.outer);
        r.holes.iter_mut().for_each(ring);
        let f = r.feature.as_mut().unwrap();
        (f.floor, f.top) = (f.floor + up, f.top.map(|top| top + up));
        for area in &mut f.areas {
            ring(&mut area.outer);
            area.holes.iter_mut().for_each(ring);
            (area.floor, area.top) = (area.floor + up, area.top.map(|top| top + up));
        }
    }
    p
}

fn outside(degrees: f64) -> Vec<String> {
    vec![format!("\"flat.step\" does not stand inside the bar: it has no shapes seen with the bar turned to {degrees}°. Place it inside the bar.")]
}

/// How far the part reaches from the front of the bar, by its triangles.
fn front_and_back(degrees: f64, turn: f64) -> [f64; 2] {
    let p = moved(DEEP, degrees, turn, [0.0; 2]);
    let ((part, _), _) = Way { degrees, turn, ..PLAIN }.part();
    let ys: Vec<f64> = p.design.unwrap().models[0].place(&part).iter().flatten().map(|p| p[1]).collect();
    [ys.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max)]
}

/// The part out of the front and out of the back by all of its depth and a
/// little is refused, alone and in the list. By a little less it is not at 120
/// out of the front and at 300 out of the back, where nothing else that is known
/// of it says that it hangs out: there it was only warned of, wherever it stood
/// up to 26.2 out.
#[test]
fn a_part_wholly_outside_is_refused_at_every_angle() {
    for degrees in [30.0, 120.0, 210.0, 300.0] {
        for turn in [0.0, 23.0] {
            let [front, back] = front_and_back(degrees, turn);
            let (s, c) = f64::to_radians(degrees).sin_cos();
            assert!((back - front - 18.0 * c.abs() - 10.0 * s.abs()).abs() < 1e-3);
            for (behind, out) in [(false, -back), (true, DEEP[1] - front)] {
                let by = |more: f64| moved(DEEP, degrees, turn, [if behind { out + more } else { out - more }, 0.0]);
                for more in [0.02, 1.0, 5.0, 12.0] {
                    let p = by(more);
                    assert_eq!(build(&p, "drill", Part::Pocket).unwrap_err(), outside(degrees), "{degrees} {turn} {behind} {more}");
                    let t = timeline(&p).unwrap();
                    assert!(t.steps[1].errors == outside(degrees) && t.files.iter().all(|f| f.built.is_none()));
                }
                if turn != 0.0 && (degrees, behind) == (120.0, false) || (degrees, turn, behind) == (300.0, 23.0, true) {
                    let refused = crate::turn::refusals(&by(-0.1), 1);
                    assert_eq!(refused, Vec::<String>::new(), "{degrees} {behind}");
                }
            }
        }
    }
}

/// In a round bar 60 across the box round it is 60 by 60, and a part in its
/// corner may be outside the circle and inside that box: by hand, the corner of
/// the part's section nearest the middle is further from it than 30, or the
/// side between two of them is.
#[test]
fn a_part_in_the_corner_beside_a_round_bar_is_refused() {
    // The part's section as the bar first lay, from its lowest corner of the
    // box round it: at 30, c = cos 30, its corners are at 0, 9; 18c, 0; 18c + 5,
    // 10c and 5, 9 + 10c.
    let c = 0.75f64.sqrt();
    let corners = [[0.0, 9.0], [18.0 * c, 0.0], [18.0 * c + 5.0, 10.0 * c], [5.0, 9.0 + 10.0 * c]];
    let (mut out, mut inside) = (0, 0);
    let size = [120.0, 60.0, 60.0];
    for dy in -8..=8 {
        for dz in -6..=6 {
            let by = [f64::from(dy) * 5.0, f64::from(dz) * 4.0];
            let p = moved(size, 30.0, 0.0, by);
            let there = corners.map(|q| [q[0] + 20.0 + by[0] - 30.0, q[1] + 21.0 + by[1] - 30.0]);
            let near = (0..4).map(|k| crate::geom::point_segment_distance([0.0; 2], there[k], there[(k + 1) % 4])).fold(f64::INFINITY, f64::min);
            let over = crate::geom::Region::new(there.to_vec()).contains([0.0; 2]);
            let why = crate::turn::refusals(&p, 1);
            if !over && near > 30.02 {
                assert_eq!(why, outside(30.0), "{by:?} {near}");
                out += 1;
            } else if there.iter().all(|q| q[0].hypot(q[1]) < 30.0) {
                assert_eq!(why, Vec::<String>::new(), "{by:?}");
                made(&p, "drill");
                inside += 1;
            }
        }
    }
    assert!(out > 10 && inside > 5, "{out} {inside}");
}

/// Past the end of the bar the hole is off the material, and is not cut there
/// either, in words of its own.
#[test]
fn a_part_past_the_end_of_the_bar_is_not_cut() {
    for along in [-100.0, 105.0] {
        let mut p = moved(DEEP, 30.0, 0.0, [0.0; 2]);
        let design = p.design.as_mut().unwrap();
        design.models[0].at[0] += along;
        for r in &mut design.regions {
            r.outer.iter_mut().for_each(|p| p[0] += along);
        }
        let why = build(&p, "drill", Part::Pocket).unwrap_err();
        assert!(why.len() == 1, "{why:?}");
    }
}
