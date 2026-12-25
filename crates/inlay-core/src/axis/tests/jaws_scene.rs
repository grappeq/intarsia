//! What the tests of the chucks' jaws share: a jaw and bars, all made up.
//!
//! The jaw has steps 6, 7 and 9 wide that stand 20, 12 and 5 out of the
//! chuck's face, from its long end, and is 10 thick. So it reaches 6, 13 and 22
//! from its long end, and the usual way in its stretches from the tips end at
//! 8, 15 and 20.

use super::holder::over_the_middle;
use super::housing_sides::{back_from, on_from, typed};
use super::places::pocketed;
use super::second_chuck::in_second;
use super::*;
use crate::turn::tests::edges::SIZE;

pub(super) const THICK: f64 = 10.0;

pub(super) fn steps(list: &[[f64; 2]]) -> Vec<JawStep> {
    list.iter().map(|&[wide, out]| JawStep { wide, out }).collect()
}

pub(super) fn jaw() -> Jaws {
    Jaws::new(&steps(&[[6.0, 20.0], [7.0, 12.0], [9.0, 5.0]]), THICK).unwrap()
}

/// How far the side of `run`'s bar is from the axis that the jaws grip: half
/// of its 44.03, whichever side is up.
pub(super) const GRIPPED: f64 = SIZE[1] / 2.0;

/// The circle of a jaw's corner whose flat reaches `past` the gripped side.
pub(super) fn corner(gripped: f64, past: f64) -> f64 {
    (gripped + past).hypot(THICK / 2.0)
}

/// `p` with the jaw typed, on the face `on`, and the caliper's readings ticked.
pub(super) fn jawed(mut p: Project, on: HeldOn) -> Project {
    p.machine.axis.as_mut().unwrap().jaws = Some(jaw().into());
    p.base.held.bar_mut().unwrap().held_on = on;
    ticked(p)
}

/// `p` with what a caliper is to read of its jaws now ticked for them.
pub(super) fn ticked(mut p: Project) -> Project {
    let (readings, of) = (set_on(&p).unwrap().readings, TickedFor::now(&p).unwrap());
    p.base.held.bar_mut().unwrap().jaws_checked = Some(Ticked { readings, of });
    p
}

/// Whose jaws a cut is beside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum End {
    First,
    Second,
}

impl End {
    pub(super) const BOTH: [End; 2] = [End::First, End::Second];

    pub(super) fn words(self) -> &'static str {
        if self == End::First { JAWS } else { SECOND_JAWS }
    }

    /// How far the housing reaches here to its left and right: uneven, and so
    /// that beside the second chuck its left is clear of the first.
    pub(super) fn housing(self) -> [f64; 2] {
        if self == End::First { [30.0, 40.0] } else { [5.0, 40.0] }
    }

    /// The one of them that faces it.
    pub(super) fn reach(self) -> f64 {
        self.housing()[self as usize]
    }
}

/// `run`'s bar with a pocket 4 deep over the middle of the side `degrees`
/// turns up, whose bit's middle comes `off` the tips of the jaws at `end`. None
/// of the bar is in the jaws, and beside the first chuck its far end is free.
/// The bit can stick out `out` at the most, and the collet, no wider than the
/// bit, is 2 under the housing.
pub(super) fn beside(end: End, (degrees, region): (f64, u32), off: f64, out: f64, on: HeldOn) -> Project {
    let r = 3.175 / 2.0;
    let outer = if end == End::First { on_from(off - r) } else { back_from(SIZE[0] - off + r) };
    let mut p = pocketed(degrees, region, over_the_middle(degrees, outer), false);
    p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
    p.machine.axis.as_mut().unwrap().chuck_diameter = None;
    if end == End::Second {
        p = in_second(p, 0.0);
    }
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(10.0 + out));
    over_the_bit(&mut p, 3.0, 2.0, 3.0);
    p.machine.min_grip = Some(10.0);
    let [left, right] = end.housing();
    let p = jawed(typed(p, [None, Some(left), Some(right)]), on);
    p.validate().unwrap();
    p
}

/// How far over the axis the tip goes there: 4 under the side up.
pub(super) fn tip(degrees: f64) -> f64 {
    (if degrees % 180.0 == 0.0 { SIZE[2] } else { SIZE[1] }) / 2.0 - 4.0
}
