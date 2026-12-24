//! How far the spindle's housing reaches to each side of the tool, on the 4th
//! axis.
//!
//! The housing is not even about the tool. Seen from the front of the machine
//! it reaches one way to the left, towards the first chuck, which is at low X,
//! and another to the right, towards the bar's far end. Each side is the
//! machine's own where it is typed (`spindleLeft`, `spindleRight`), half of its
//! `spindleDiameter` where that is, and otherwise the Carvera Air's
//! ([`crate::axis::HOUSING_LEFT`], [`crate::axis::HOUSING_RIGHT`]).
//!
//! Half of a width typed for a housing round about the tool is round. A side
//! of its own says how far the housing goes along the bar and nothing of how
//! it goes on across it: its edge is taken as straight, so that it is over the
//! middle of what holds the bar wherever across the bar the tool stands
//! ([`Towards::seen`]).
//!
//! On the bed none of this is asked: there the housing is as wide as
//! `spindleDiameter` ([`super::holder_of`]).

use crate::axis::{HOUSING_LEFT, HOUSING_RIGHT};
use crate::project::Machine;
use crate::sim::{Holder, Place};
use crate::toolpath::P3;

/// A side of the housing, seen from the front of the machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Side {
    /// Towards the first chuck, low X.
    Left,
    /// Towards the bar's far end: a tailstock or a second chuck.
    Right,
}

/// The most the housing may be said to reach to a side, mm: half of the most
/// it may be wide.
const MOST: f64 = Machine::MOST_HOLDING[4] / 2.0;

/// What stands over a bit as it is kept off what is to one side of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Towards {
    /// The holder, with the housing where that reaches further to the side.
    pub(crate) holder: Holder,
    /// Whether the housing's edge there is straight across the bar.
    straight: bool,
}

impl Side {
    fn typed(self, machine: &Machine) -> Option<f64> {
        match self {
            Side::Left => machine.spindle_left,
            Side::Right => machine.spindle_right,
        }
    }

    fn air(self) -> f64 {
        match self {
            Side::Left => HOUSING_LEFT,
            Side::Right => HOUSING_RIGHT,
        }
    }
}

/// How far the housing reaches from the tool's middle to `side`, mm, and
/// whether its edge there is straight: it is round where all that is known is
/// how wide it is.
fn reaches(machine: &Machine, side: Side) -> (f64, bool) {
    match (side.typed(machine), machine.spindle_diameter) {
        (Some(own), _) => (own, true),
        (None, Some(wide)) => (wide / 2.0, false),
        (None, None) => (side.air(), true),
    }
}

/// What stands over a bit on the axis, towards `side`. None where the
/// holder's diameter is not typed. A housing that reaches no further there
/// than the holder counts as none, nor is there one while how far the holder
/// stands out below it is not typed: no step is cut there without that.
pub(crate) fn towards(machine: &Machine, side: Side) -> Option<Towards> {
    let radius = machine.holder_diameter? / 2.0;
    let (reach, straight) = reaches(machine, side);
    let spindle = machine.holder_height.filter(|_| reach > radius).map(|height| (height, reach));
    Some(Towards { holder: Holder { radius, spindle }, straight })
}

/// What stands over a bit on the axis where only one round housing fits, in
/// the simulation and at the top of Z: as wide all round as its wider side.
pub(crate) fn round_on_axis(machine: &Machine) -> Option<Holder> {
    let [left, right] = [towards(machine, Side::Left)?.holder, towards(machine, Side::Right)?.holder];
    let reach = |holder: &Holder| holder.spindle.map_or(0.0, |(_, reach)| reach);
    Some(if reach(&right) > reach(&left) { right } else { left })
}

impl Towards {
    /// The tip at `at` as the housing is asked of `place` from there: with a
    /// straight edge as if it stood over the place's middle, where the housing
    /// is to be the highest.
    pub(crate) fn seen(&self, place: &Place, at: P3) -> P3 {
        if self.straight { [at[0], place.middle[0], at[2]] } else { at }
    }
}

/// What a machine cannot say of the two sides, in words.
pub(crate) fn validate(machine: &Machine) -> Result<(), String> {
    for (side, words) in [(Side::Left, "left"), (Side::Right, "right")] {
        if side.typed(machine).is_some_and(|reach| !(reach.is_finite() && reach > 0.0 && reach <= MOST)) {
            return Err(format!("how far the spindle's housing reaches to the {words} of the tool's middle must be greater than 0 and at most {MOST} mm"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A collet 20 across, 5 under a housing with the sizes given.
    fn machine(wide: Option<f64>, left: Option<f64>, right: Option<f64>) -> Machine {
        Machine {
            holder_diameter: Some(20.0),
            holder_height: Some(5.0),
            spindle_diameter: wide,
            spindle_left: left,
            spindle_right: right,
            ..Machine::default()
        }
    }

    #[test]
    fn a_side_is_its_own_or_half_the_width_or_the_carvera_airs() {
        for (sizes, left, right) in [
            ([None, None, None], (35.0, true), (45.0, true)),
            ([Some(66.0), None, None], (33.0, false), (33.0, false)),
            ([None, Some(30.0), None], (30.0, true), (45.0, true)),
            ([None, None, Some(40.0)], (35.0, true), (40.0, true)),
            ([Some(66.0), Some(30.0), None], (30.0, true), (33.0, false)),
            ([Some(66.0), Some(30.0), Some(40.0)], (30.0, true), (40.0, true)),
        ] {
            let m = machine(sizes[0], sizes[1], sizes[2]);
            for (side, (reach, straight)) in [(Side::Left, left), (Side::Right, right)] {
                assert_eq!(towards(&m, side), Some(Towards { holder: Holder { radius: 10.0, spindle: Some((5.0, reach)) }, straight }), "{sizes:?} {side:?}");
            }
            assert_eq!(round_on_axis(&m).unwrap().spindle, Some((5.0, left.0.max(right.0))), "{sizes:?}");
        }
    }

    #[test]
    fn a_side_no_wider_than_the_collet_is_none_and_the_other_still_counts() {
        let none = Holder { radius: 10.0, spindle: None };
        let one = Holder { radius: 10.0, spindle: Some((5.0, 10.1)) };
        let m = machine(None, Some(10.0), Some(10.1));
        assert_eq!([Side::Left, Side::Right].map(|side| towards(&m, side).unwrap().holder), [none, one]);
        assert_eq!(round_on_axis(&m), Some(one));
        let m = machine(None, Some(10.1), Some(4.0));
        assert_eq!([Side::Left, Side::Right].map(|side| towards(&m, side).unwrap().holder), [one, none]);
        assert_eq!(round_on_axis(&m), Some(one));
        assert_eq!(round_on_axis(&machine(None, Some(10.0), Some(4.0))), Some(none));
    }

    /// With the width alone both ways of asking are the bed's own, to the bit.
    #[test]
    fn a_width_alone_is_the_holder_of_the_bed() {
        for wide in [3.0, 20.0, 20.1, 64.0, 333.3] {
            let m = machine(Some(wide), None, None);
            let bed = super::super::holder_of(&m);
            assert_eq!(round_on_axis(&m), bed);
            assert_eq!([Side::Left, Side::Right].map(|side| towards(&m, side).map(|t| t.holder)), [bed, bed]);
        }
        // Which reads neither side.
        assert_eq!(super::super::holder_of(&machine(None, Some(30.0), Some(40.0))).unwrap().spindle, None);
        assert_eq!(super::super::holder_of(&machine(Some(50.0), Some(30.0), Some(40.0))).unwrap().spindle, Some((5.0, 25.0)));
    }
}
