//! The heights that hang on the tool going behind the module before a change:
//! the height of travel is over the bar alone, however wide what holds it is,
//! and so is what bounds a bit that is put in. That no rapid is then over a
//! chuck is read from the text, and what the housing over the collet may be
//! over is asked as before.

use super::back_first::goes_back;
use super::holder::one;
use super::places::{from_x, is_built, name, pocketed, refused, HELD, SIDES};
use super::run::UP;
use super::second_chuck::{in_second, FAR};
use super::*;
use crate::build::{build, Part};
use crate::gcode::{interpret_on_axis, AtTop};
use crate::stick_out::OnAxis;
use crate::toolpath::ProgramTool;
use crate::turn::lies;
use crate::turn::tests::edges::SIZE;

/// Half of what each chuck sweeps here: far wider than the bar.
const WIDE: f64 = 75.0;

/// A pocket at `degrees` between two chucks that sweep 75 from the axis, on a
/// machine with the holder `top` over it.
fn between_wide(degrees: f64, region: u32, top: f64) -> Project {
    let mut p = in_second(pocketed(degrees, region, from_x(25.0), false), FAR);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.far_chuck_diameter, axis.axis_below_top) = (Some(2.0 * WIDE), Some(2.0 * WIDE), Some(top));
    p
}

/// Over a chuck that sweeps 75 the tool travelled at 80, and a machine whose
/// holder is 70 over the axis was too low to lift any bit so high. It travels at
/// 28.427 and the file is given; every rapid of it, under the chucks' sweep, is
/// off both walls by the tool's half and what is kept.
#[test]
fn a_chuck_far_wider_than_the_bar_does_not_raise_the_height_of_travel() {
    let top = 70.0;
    assert!(WIDE + 5.0 > top && UP < WIDE);
    for (degrees, region) in SIDES {
        let p = between_wide(degrees, region, top);
        is_built(&p);
        let built = build(&p, "cut", Part::Pocket).unwrap();
        goes_back(&p, &built).unwrap();
        let read = interpret_on_axis(&built.gcode, [0.0; 3], UP).unwrap();
        let highest = read.segments.iter().map(|s| s.to[2]).fold(0.0, f64::max);
        assert_eq!(highest, UP);
        // X of the file is the bar's and what the jaws' face is off X0 more.
        let off = 3.175 / 2.0 + 2.0 - 0.002;
        let (low, high) = (44.0 + off, 44.0 - HELD + SIZE[0] - FAR - off);
        assert!(read.segments.iter().any(|s| s.rapid));
        for s in &read.segments {
            assert!([s.from[0], s.to[0]].iter().all(|x| (low..=high).contains(x)), "{degrees}: {s:?}");
        }
    }
}

/// What bounds a bit put in is the bar: 70 less the 23.427 it sweeps, the 2 kept
/// and the 3 the file lifts to under the top of Z is 41.57 with a safe height of
/// 1, where the lift itself leaves 45.57.
#[test]
fn a_bit_put_in_is_bounded_by_the_bar_alone() {
    let (degrees, region) = SIDES[1];
    let mut p = between_wide(degrees, region, 70.0);
    p.steps[1].setup = Some(crate::project::Setup { safe_height: 1.0, ..Default::default() });
    (p.tools[0].flute_length, p.tools[0].length) = (None, None);
    assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out), (Some(0.0), Some(41.57), true));
}

/// A housing over the jaws is still kept off them, on rapids alone too, and at
/// the top of Z, where how far the bit sticks out does not count: 75 and 2 over
/// the axis, and the housing is 70 - 3 and what it is over the collet's bottom.
#[test]
fn the_housing_over_a_wide_chuck_is_still_asked() {
    let (degrees, region) = SIDES[0];
    let mut p = between_wide(degrees, region, 70.0);
    over_the_bit(&mut p, 3.0, 9.0, 64.0);
    // The pocket is refused for how low the housing comes with it.
    let why = refused(&p);
    assert!(why.len() == 1 && why[0].starts_with(&format!("The housing over {} would hit the chuck's jaws: the bit must stick out at least", name(&p))), "{why:?}");
    let size = lies(&p)[1].size(SIZE);
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let places = |p: &Project| Places::of(p, size).unwrap().unwrap();
    // A rapid at the height of travel, clear of the wall.
    let rapid = super::places::moves(&[[25.0, 20.0, UP - size[2] / 2.0], [30.0, 21.0, UP - size[2] / 2.0]], true);
    let asked = |p: &Project| {
        let places = places(p);
        assert!(places.too_near(&rapid, &tools).is_empty());
        let mut on = OnAxis::of(&places);
        on.keep_off(&places, &rapid, &tools, &p.machine).unwrap();
        on != OnAxis::of(&places)
    };
    assert!(asked(&p));
    let at_top = [AtTop { x: 25.0, tool: 1, line: 3 }];
    let line = |what: &str| format!("The housing over {} would pass nearer than the 2 mm kept off {what} at the top of Z, on the way to the back or from there.", name(&p));
    assert_eq!(places(&p).too_near_at_top(&at_top, &tools), [line("the chuck's jaws")]);
    assert_eq!(places(&p).too_near_at_top(&[AtTop { x: 46.4, ..at_top[0] }], &tools), [line("the second chuck's jaws")]);
    // A mm further up it passes over; and no wider than the bit it is over none.
    over_the_bit(&mut p, 3.0, 10.0, 64.0);
    assert_eq!(places(&p).too_near_at_top(&at_top, &tools), Vec::<String>::new());
    over_the_bit(&mut p, 3.0, 1.0, 3.0);
    assert_eq!(places(&p).too_near_at_top(&at_top, &tools), Vec::<String>::new());
    assert!(!asked(&p));
}
