//! A clearance however small still keeps the tool and the housing off the
//! chuck and the tailstock: what hits is refused at any, down to far less
//! than a file is written to. On `run`'s bar, as in `places`.

use super::holder::{bit, one, over_the_middle};
use super::no_walls::no_walls;
use super::places::{from_x, is_built, moves, name, places_at, pocketed, refused, up_to_x, HELD};
use super::run::DRAWN;
use super::*;
use crate::build::{build, Part};
use crate::turn::tests::contour;
use crate::turn::tests::edges::SIZE;

/// The smallest is less than any the settings write.
const SMALL: [f64; 5] = [0.002, 0.001, 0.0005, 1e-4, 1e-6];

fn keeping(mut p: Project, clearance: f64) -> Project {
    p.machine.axis.as_mut().unwrap().clearance = Some(clearance);
    p.validate().unwrap();
    p
}

/// A contour round the outside of a shape that ends at the bar's end goes
/// 3.175 past it, into the tailstock.
#[test]
fn a_contour_into_the_tailstock_is_refused_at_any_clearance() {
    let _open = no_walls();
    for clearance in SMALL.into_iter().chain([2.0]) {
        let mut p = keeping(pocketed(0.0, DRAWN, up_to_x(SIZE[0]), true), clearance);
        p.steps[1] = contour("cut", DRAWN, Vec::new());
        let [why] = refused(&p).try_into().unwrap();
        assert!(why.starts_with(&format!("{} would hit the tailstock: ", name(&p))), "{clearance}: {why}");
    }
}

#[test]
fn a_pocket_into_the_chuck_is_refused_at_any_clearance() {
    let _open = no_walls();
    for clearance in SMALL {
        let p = |x: f64| keeping(pocketed(0.0, DRAWN, from_x(x), false), clearance);
        let [why] = refused(&p(HELD - 3.0)).try_into().unwrap();
        assert!(why.starts_with(&format!("{} would hit the chuck's jaws: ", name(&p(HELD)))), "{clearance}: {why}");
        is_built(&p(HELD + 0.01));
    }
}

/// A rapid across over the tailstock, at its very top, behind the wall.
#[test]
fn a_rapid_over_the_tailstock_is_held_at_any_clearance() {
    let _open = no_walls();
    for clearance in SMALL {
        let (mut places, tools, high) = places_at(0.0);
        places.keep = clearance;
        let across = |over: f64| places.too_near(&moves(&[[SIZE[0] + 3.0, 22.0, over - high / 2.0], [SIZE[0] + 4.0, 22.0, over - high / 2.0]], true), &tools);
        assert!(across(35.0).iter().any(|why| why.contains("would hit the tailstock")), "{clearance}");
        assert!(across(35.01).is_empty(), "{clearance}");
    }
}

/// A pass nearer than a clearance under a tenth is said to the thousandth:
/// the tool's middle is at 12.0305 + 1.5875, a whole micrometre.
#[test]
fn a_pass_nearer_than_a_small_clearance_says_how_near() {
    let _open = no_walls();
    let p = |past: f64| keeping(pocketed(0.0, DRAWN, from_x(HELD + past), false), 0.05);
    assert_eq!(refused(&p(0.0305)), [format!("{} passes 0.03 mm from the chuck's jaws, and 0.05 mm are kept off them.", name(&p(1.0)))]);
    is_built(&p(0.0505));
}

/// The tailstock's top is 35 over the axis and the tip 4.01: the bit sticks
/// out 28.99 and the clearance, up to the next hundredth, the housing 2 over
/// the collet.
#[test]
fn the_housing_is_kept_off_the_tailstock_at_any_clearance() {
    for (clearance, least) in [(2.0, 30.99), (0.01, 29.0), (0.002, 29.0), (0.001, 29.0), (0.0005, 29.0), (1e-5, 28.99)] {
        let p = |length: f64| keeping(bit(pocketed(0.0, DRAWN, over_the_middle(0.0, up_to_x(SIZE[0] - 3.0)), true), length, 120.0), clearance);
        assert_eq!(one(&build(&p(60.0), "cut", Part::Pocket).unwrap().stick_out), (Some(least), Some(50.0), true), "{clearance}");
        let [why] = refused(&p(38.0)).try_into().unwrap();
        assert!(why.starts_with(&format!("The housing over {} would hit the tailstock: ", name(&p(38.0)))), "{clearance}: {why}");
    }
}

/// What is kept is said as it is, however small: neither 0 nor rounded up.
#[test]
fn a_small_clearance_is_said_as_it_is() {
    let _open = no_walls();
    for (clearance, said) in [(1e-6, "0.000001"), (1e-4, "0.0001"), (0.0015, "0.0015"), (0.015, "0.015"), (2.0, "2"), (3.25, "3.25"), (10.0, "10"), (0.1 + 0.2, "0.3")] {
        let mut p = keeping(pocketed(0.0, DRAWN, up_to_x(SIZE[0]), true), clearance);
        p.steps[1] = contour("cut", DRAWN, Vec::new());
        assert_eq!(refused(&p), [format!("{} would hit the tailstock: {said} mm are kept off it.", name(&p))]);
    }
}

/// Nor of the housing, over the bit of `the_housing_is_kept_off_the_tailstock`,
/// which must stick out 28.99 and the clearance: 29 is too little for 0.015.
#[test]
fn a_small_clearance_is_said_of_the_housing_as_it_is() {
    for (clearance, length) in [(0.015, 39.0), (0.002, 38.996)] {
        let p = keeping(bit(pocketed(0.0, DRAWN, over_the_middle(0.0, up_to_x(SIZE[0] - 3.0)), true), length, 120.0), clearance);
        let least = if clearance > 0.01 { "29.1" } else { "29" };
        assert_eq!(
            refused(&p),
            [format!("The housing over {} would pass nearer than the {clearance} mm kept off the tailstock: the bit must stick out at least {least} mm, but it is 39 mm long and the collet grips at least 10 mm.", name(&p))]
        );
    }
}
