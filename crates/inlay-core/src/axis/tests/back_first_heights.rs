//! The heights that hang on the tool going behind the module before a change:
//! the height of travel is over the bar alone, however wide what holds it is.
//! That no rapid is then over a
//! chuck is read from the text, and what the housing over the collet may be
//! over is asked at that height, on the moves over the bar too (`crossings`).

use super::back_first::goes_back;
use super::crossings::crossed_at;
use super::places::{from_x, is_built, name, pocketed, refused, HELD, SIDES};
use super::run::UP;
use super::second_chuck::{in_second, FAR};
use super::*;
use crate::build::{build, Part};
use crate::gcode::interpret_on_axis;
use crate::stick_out::OnAxis;
use crate::toolpath::ProgramTool;
use crate::turn::tests::edges::SIZE;

/// Half of what each chuck sweeps here: far wider than the bar.
const WIDE: f64 = 75.0;

/// A pocket at `degrees` between two chucks that sweep 75 from the axis.
fn between_wide(degrees: f64, region: u32) -> Project {
    let mut p = in_second(pocketed(degrees, region, from_x(25.0), false), FAR);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.far_chuck_diameter) = (Some(2.0 * WIDE), Some(2.0 * WIDE));
    p
}

/// Beside a chuck that sweeps 75 the tool travels at 28.427 all the same; every rapid of it, under the chucks' sweep, is
/// off both walls by the tool's half and what is kept.
#[test]
fn a_chuck_far_wider_than_the_bar_does_not_raise_the_height_of_travel() {
    assert!(UP < WIDE);
    for (degrees, region) in SIDES {
        let p = between_wide(degrees, region);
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

/// A housing over the jaws is still kept off them, on rapids alone too, and on
/// the moves over the bar to the back and out from there: it is to be 75 and 2
/// over the axis, and is 28.427, what the bit sticks out and what it is over the
/// collet's bottom. The bit is 45 long.
#[test]
fn the_housing_over_a_wide_chuck_is_still_asked() {
    let (degrees, region) = SIDES[0];
    let mut p = between_wide(degrees, region);
    over_the_bit(&mut p, 3.0, 9.0, 64.0);
    // The pocket is refused for how low the housing comes with it.
    let why = refused(&p);
    assert!(why.len() == 1 && why[0].starts_with(&format!("The housing over {} would hit the chuck's jaws: the bit must stick out at least", name(&p))), "{why:?}");
    let size = super::places::as_it_lies(&p);
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let places = |p: &Project| Places::of(p, size).unwrap().unwrap();
    // A rapid at the height of travel, clear of the wall.
    let rapid = super::places::moves(&[[25.0 - HELD, 20.0, UP - size[2] / 2.0], [30.0 - HELD, 21.0, UP - size[2] / 2.0]], true);
    let asked = |p: &Project| {
        let places = places(p);
        assert!(places.too_near(&rapid, &tools).is_empty());
        let mut on = OnAxis::of(&places);
        on.keep_off(&places, &rapid, &tools, &p.machine).unwrap();
        on != OnAxis::of(&places)
    };
    assert!(asked(&p));
    // Beside what holds it alone, with no other move: 77 - 9 - 28.427 is 39.573.
    let at = |p: &Project, x: f64| crossed_at(p, size, x, UP);
    let near = |what: &str| format!("The housing over {} would hit {what}: the bit must stick out at least 47.6 mm, but it is 45 mm long.", name(&p));
    assert_eq!(at(&p, 25.0 - HELD).unwrap(), (Some(39.58), Some(45.0)));
    assert_eq!(at(&p, 46.4 - HELD).unwrap(), (Some(39.58), Some(45.0)));
    // 8 lower no bit is long enough, over either chuck.
    let mut low = p.clone();
    over_the_bit(&mut low, 3.0, 1.0, 64.0);
    assert_eq!(at(&low, 25.0 - HELD).unwrap_err(), [near("the chuck's jaws")]);
    assert_eq!(at(&low, 46.4 - HELD).unwrap_err(), [near("the second chuck's jaws")]);
    // No wider than the bit it is over none.
    over_the_bit(&mut p, 3.0, 1.0, 3.0);
    // What is left is its cutting edges, 22 long.
    assert_eq!(at(&p, 25.0 - HELD).unwrap(), (Some(22.0), Some(45.0)));
    assert!(!asked(&p));
}
