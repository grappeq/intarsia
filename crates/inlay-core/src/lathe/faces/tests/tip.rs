//! The height of a tip held against places all over the part, and against what is known of
//! simple ones.

use super::shapes::{hollowed, tapered_hexagon};
use crate::lathe::faces::{Stand, Tip, Turned};
use crate::lathe::tests::shapes::{any_profile, turned, Chance};
use crate::model::Triangle;
use crate::toolpath::P3;

/// Places on a triangle no further than `by` from any place of it.
fn all_over(t: &Triangle, by: f64, out: &mut Vec<P3>) {
    let long = |a: P3, b: P3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let most = long(t[0], t[1]).max(long(t[1], t[2])).max(long(t[2], t[0]));
    let n = (most / by).ceil().max(1.0) as usize;
    for i in 0..=n {
        for j in 0..=n - i {
            let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
            out.push([0, 1, 2].map(|k| t[0][k] + (t[1][k] - t[0][k]) * u + (t[2][k] - t[0][k]) * v));
        }
    }
}

/// The highest of some places under a disc.
fn highest(places: &[P3], angle: f64, stand: Stand, radius: f64) -> Option<f64> {
    let turned = Turned::to(angle);
    let under = places.iter().map(|p| turned.of(*p)).filter(|p| {
        let x = p[0].clamp(stand.along[0], stand.along[1]);
        (p[0] - x).hypot(p[1] - stand.across) <= radius
    });
    under.map(|p| p[2]).reduce(f64::max)
}

/// A part by chance: turned, with a loose block through it and triangles that fit nothing.
fn any_part(chance: &mut Chance) -> Vec<Triangle> {
    let mut part = turned(&any_profile(chance), 7 + (chance.next() * 20.0) as usize);
    for _ in 0..6 {
        let at: P3 = [chance.between(0.0, 20.0), chance.between(-5.0, 5.0), chance.between(-5.0, 5.0)];
        part.push([0, 1, 2].map(|_| [0, 1, 2].map(|k| at[k] + chance.between(-4.0, 4.0))));
    }
    part
}

fn any_stand(chance: &mut Chance) -> Stand {
    let along = chance.between(-2.0, 25.0);
    let more = if chance.next() < 0.5 { 0.0 } else { chance.between(0.0, 6.0) };
    Stand { along: [along, along + more], across: chance.between(-7.0, 7.0), radius: chance.between(0.3, 4.0) }
}

/// Never under a place of the part, and no higher than one that is as good as under the mill.
#[test]
fn a_height_is_the_highest_place_under_the_mill() {
    let mut chance = Chance(11);
    let by = 0.12;
    let mut asked = 0;
    for _ in 0..25 {
        let part = any_part(&mut chance);
        let tip = Tip::new(&part);
        let mut places = Vec::new();
        part.iter().for_each(|t| all_over(t, by, &mut places));
        for _ in 0..25 {
            let (angle, stand) = (chance.between(-400.0, 400.0), any_stand(&mut chance));
            let is = tip.height(angle, stand);
            if let Some(least) = highest(&places, angle, stand, stand.radius) {
                assert!(is.unwrap() >= least - 1e-9, "{is:?} under {least} at {angle} {stand:?}");
            }
            if let Some(is) = is {
                let most = highest(&places, angle, stand, stand.radius + by).unwrap() + by;
                assert!(is <= most, "{is} over {most} at {angle} {stand:?}");
                asked += 1;
            }
        }
    }
    assert!(asked > 300, "{asked}");
}

/// Never under the height at any angle of the range, nor under a place of the part there.
#[test]
fn a_height_through_a_range_is_over_every_angle_of_it() {
    let mut chance = Chance(5);
    let mut asked = 0;
    for _ in 0..25 {
        let part = any_part(&mut chance);
        let tip = Tip::new(&part);
        for _ in 0..20 {
            let stand = any_stand(&mut chance);
            let from = chance.between(-400.0, 400.0);
            let wide = [0.01, 0.5, 4.0, 30.0, 400.0][(chance.next() * 5.0) as usize];
            let is = tip.height_through([from, from + wide], stand);
            assert_eq!(is, tip.height_through([from + wide, from], stand));
            for i in 0..=60 {
                let angle = from + wide * f64::from(i) / 60.0;
                if let Some(there) = tip.height(angle, stand) {
                    assert!(is.unwrap() >= there - 1e-9, "{is:?} under {there} at {angle} of {from} on by {wide} {stand:?}");
                    asked += 1;
                }
            }
        }
    }
    assert!(asked > 10_000, "{asked}");
}

/// Over a round bar, over a flat, and over the corner of a hexagon that goes round under the
/// mill, the height through a range is the highest in it, as good as.
#[test]
fn a_height_through_a_small_range_is_close() {
    let flat = 5.0 * 30f64.to_radians().cos();
    let round = Tip::new(&turned(&[[0.0, 5.0], [20.0, 5.0]], 720));
    let hexagon = Tip::new(&tapered_hexagon().triangles);
    for (tip, stand) in [(&round, Stand::at(10.0, 0.0, 1.5)), (&hexagon, Stand::at(15.0, 0.4, 1.5)), (&hexagon, Stand::at(3.0, 0.0, 1.0))] {
        for from in [0.0, 13.0, 29.0, 55.0, 299.0] {
            for (wide, close) in [(2.0, 4e-3), (0.5, 3e-4), (0.05, 5e-6)] {
                let is = tip.height_through([from, from + wide], stand).unwrap();
                let most = (0..=400).filter_map(|i| tip.height(from + wide * f64::from(i) / 400.0, stand)).fold(f64::NEG_INFINITY, f64::max);
                assert!(is >= most - 1e-9 && is <= most + close, "{is} for {most} from {from} on by {wide} {stand:?}");
            }
        }
    }
    // Known by hand: the flat turned by 2° under a mill of 1.5.
    let is = hexagon.height_through([0.0, 2.0], Stand::at(15.0, 0.0, 1.5)).unwrap();
    let (sin, cos) = 2f64.to_radians().sin_cos();
    assert!((is - (flat + 1.5 * sin) / cos).abs() < 1e-3, "{is}");
}

#[test]
fn heights_that_are_known() {
    let part = tapered_hexagon();
    let tip = Tip::new(&part.triangles);
    let flat = 5.0 * 30f64.to_radians().cos();
    let near = |is: Option<f64>, want: f64| assert!((is.unwrap() - want).abs() < 1e-5, "{is:?} for {want}");
    near(tip.height(0.0, Stand::at(15.0, 0.0, 1.0)), flat);
    // The disc lies wholly inside the face, and wholly over the taper, which its rim touches.
    near(tip.height(60.0, Stand::at(3.0, 0.0, 1.0)), flat - 1.0 + 4.0 / 6.0);
    // Up at 30 is the rounded corner.
    let far = (flat - 0.5) / 30f64.to_radians().cos() + 0.5;
    near(tip.height(30.0, Stand::at(15.0, 0.0, 0.7)), far);
    // Anywhere on a line that ends over the taper's foot.
    near(tip.height(0.0, Stand::over([4.0, 1.0], 0.0, 1.0)), flat - 1.0 + 5.0 / 6.0);
    assert_eq!(tip.height(0.0, Stand::at(32.0, 0.0, 1.9)), None);
    // At the end the rim just touches: that counts.
    near(tip.height(0.0, Stand::at(32.0, 0.0, 2.0)), flat);
    assert_eq!(Tip::new(&[]).height(0.0, Stand::at(0.0, 0.0, 1.0)), None);
}

/// The hollow's own bottom is reached by a narrow mill, and a wide one stands on its sides.
#[test]
fn a_wide_mill_stands_over_a_hollow() {
    let tip = Tip::new(&hollowed(6.0, 5.0, 9.0, 40).triangles);
    let depth = |radius: f64| 9.0 - (25.0 - radius * radius as f64).sqrt();
    for radius in [0.5, 1.5, 2.5] {
        let is = tip.height(0.0, Stand::at(6.0, 0.0, radius)).unwrap();
        assert!((is - depth(radius)).abs() < 0.02, "{is} for {}", depth(radius));
    }
}

/// Tens of thousands of triangles, asked over and over, come to the same as few.
#[test]
fn a_fine_part_and_a_coarse_one_come_to_the_same() {
    let profile = [[0.0, 5.0], [10.0, 5.0], [20.0, 3.0]];
    let coarse = Tip::new(&turned(&profile, 60));
    let mut fine = Vec::new();
    for t in turned(&profile, 60) {
        let mut pieces = vec![t];
        for _ in 0..4 {
            pieces = pieces.into_iter().flat_map(|[a, b, c]| {
                let mid = |a: P3, b: P3| [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0);
                let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
                [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
            }).collect();
        }
        fine.extend(pieces);
    }
    assert!(fine.len() > 80_000, "{}", fine.len());
    let fine = Tip::new(&fine);
    let mut chance = Chance(3);
    for _ in 0..3000 {
        let (angle, stand) = (chance.between(0.0, 360.0), any_stand(&mut chance));
        match (coarse.height(angle, stand), fine.height(angle, stand)) {
            (Some(a), Some(b)) => assert!((a - b).abs() < 1e-4, "{a} and {b} at {angle} {stand:?}"),
            (a, b) => assert_eq!(a, b),
        }
    }
}
