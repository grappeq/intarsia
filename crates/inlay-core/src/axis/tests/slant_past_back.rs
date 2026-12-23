//! A part that hangs out of the back of the bar, the bar made shallower after
//! its shapes of a slant were found. At 30 the page does not move with how
//! deep the bar is (`slant_moved`), so that the shapes are still where the part
//! is.
//!
//! Of a part turned by quarter turns its box tells how far back it reaches. Of
//! one turned by 23 the box round it is larger than it is, and without its
//! triangles only this is known: the part has a point at the end of what is seen
//! of it, no lower than its bottom. By hand, at 30: that point is y back and z
//! up in the bar, seen at y cos 30 - z / 2 across. The part of `flat` has its
//! flat's back corner there, 10 over its bottom as the bar lies, so that taken
//! to be at the bottom it is 10 sin 30 = 5 less far back than it is.
//!
//! **What holds**: hanging out by more than 5 it is refused, and by less it is
//! built, the hole at the part's place and to its floor: no cut is misplaced,
//! but the part comes out of the bar without what hangs out of it.

use super::slant_tied::{cut_at, drilling, drills, held, made, with, Way, FLOOR, PLAIN};
use super::*;
use crate::build::{build, Part};
use crate::turn::tests::flat::{turn_to, BAR};

/// How far back the part placed as `way` says reaches, by its triangles.
fn back(way: Way) -> f64 {
    let ((part, _), placed) = way.part();
    placed.place(&part).iter().flatten().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max)
}

/// The hole drilled in a bar the part hangs out of by `by`.
fn shallower(way: Way, by: f64) -> Project {
    let p = held(way, BAR);
    let mut p = with(&p, vec![turn_to("t", 30.0), drilling(&p)]);
    p.design.as_mut().unwrap().height = back(way) - by;
    p
}

fn refused(p: &Project) -> bool {
    match build(p, "drill", Part::Pocket) {
        Ok(_) => false,
        Err(why) => {
            assert_eq!(why, ["\"flat.step\" does not stand inside the bar: it has no shapes seen with the bar turned to 30°. Place it inside the bar."]);
            true
        }
    }
}

#[test]
fn a_part_hanging_out_of_the_back_is_refused_as_far_as_it_is_known() {
    for lift in [0.0, 5.0, 9.0] {
        let way = Way { turn: 23.0, at: [18.0, 1.0], lift, ..PLAIN };
        for by in [5.02, 5.5, 7.0, 7.8, 9.0, 12.0] {
            assert!(refused(&shallower(way, by)), "{lift} {by}");
        }
        for by in [-2.0, 0.0, 0.5, 2.8, 4.98] {
            let p = shallower(way, by);
            drills(&cut_at(&made(&p, "drill").gcode, 30.0), way.in_the_file(FLOOR, [BAR[0], back(way) - by, BAR[2]]), &format!("{lift} {by}"));
        }
    }
}

/// Turned by quarter turns it is known to a hundredth.
#[test]
fn a_square_part_hanging_out_of_the_back_is_refused() {
    for turn in [0.0, 90.0, 180.0] {
        let way = Way { turn, at: [20.0, 1.0], ..PLAIN };
        assert!(refused(&shallower(way, 0.01)) && !refused(&shallower(way, 0.0)), "{turn}");
    }
}
