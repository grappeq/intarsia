//! The height of a ball and a V held against a plain search over the part's triangles, and
//! against what is known of simple parts.

use super::shapes::{slotted, stair, tapered_hexagon};
use crate::lathe::faces::{Cutter, Stand, Tip, Turned};
use crate::lathe::tests::shapes::{any_profile, turned, Chance};
use crate::model::Triangle;
use crate::sim::{Shank, ToolProfile};

pub(super) fn cutter(profile: ToolProfile) -> Cutter {
    Cutter { profile, shank: None }
}

/// The most of what goes up to one top and down again, between 0 and `to`.
fn top(to: f64, of: impl Fn(f64) -> f64) -> f64 {
    let (mut low, mut high) = (0.0, to);
    for _ in 0..50 {
        let (one, other) = (low + (high - low) * 0.4, low + (high - low) * 0.6);
        if of(one) < of(other) { low = one } else { high = other }
    }
    of(low).max(of(high))
}

/// The most any place of the triangles asks for, closed in on over each of them.
fn searched(part: &[Triangle], mill: &ToolProfile, along: f64, angle: f64) -> Option<f64> {
    let turned = Turned::to(angle);
    let most = part.iter().map(|t| t.map(|p| turned.of(p))).fold(-1000.0f64, |best, t| {
        if t.iter().all(|p| p[2] <= best) {
            return best;
        }
        let ask = |u: f64, v: f64| {
            let [x, y, z] = [0, 1, 2].map(|k| t[0][k] + (t[1][k] - t[0][k]) * u + (t[2][k] - t[0][k]) * v);
            let off = (x - along).hypot(y);
            // The less the nearer it is where it is not under the mill.
            mill.height(off).map_or(-1000.0 - off, |under| z - under)
        };
        best.max(top(1.0, |u| top(1.0 - u, |v| ask(u, v))))
    });
    (most > -1000.0).then_some(most)
}

/// Slopes, edges, corners, cylinders and walls, with the bar turned to any angle.
#[test]
fn a_ball_and_a_v_come_as_low_as_a_search_says() {
    let mut chance = Chance(41);
    let mills = [ToolProfile::ball(1.0), ToolProfile::ball(5.0), ToolProfile::v_bit(3.0, 0.2, 60.0), ToolProfile::v_bit(6.0, 0.0, 90.0), ToolProfile::v_bit(4.0, 1.0, 20.0)];
    let mut asked = 0;
    for round in 0..9 {
        let part = match round % 3 {
            0 => turned(&any_profile(&mut chance), 7 + (chance.next() * 9.0) as usize),
            1 => slotted().turned(chance.between(0.0, 360.0)).triangles,
            _ => tapered_hexagon().triangles,
        };
        let tip = Tip::new(&part);
        for mill in &mills {
            for _ in 0..6 {
                let (along, angle) = (chance.between(-1.0, 22.0), chance.between(-400.0, 400.0));
                let is = tip.height_of(&cutter(mill.clone()), along, angle);
                if let Some(least) = searched(&part, mill, along, angle) {
                    assert!(is.unwrap() >= least - 1e-9, "{is:?} under {least} at {along} {angle} {mill:?}");
                    // What touches the rim is found by a hair wider mill.
                    let wider = ToolProfile { radius: mill.radius + 1e-5, ball: if mill.ball > 0.0 { mill.ball + 1e-5 } else { 0.0 }, ..mill.clone() };
                    let most = searched(&part, &wider, along, angle).unwrap();
                    assert!(is.unwrap() <= most + 1e-4, "{is:?} over {most} at {along} {angle} {mill:?}");
                    asked += 1;
                }
            }
        }
    }
    assert!(asked > 170, "{asked}");
}

#[test]
fn heights_of_a_ball_and_a_v_that_are_known() {
    let near = |is: Option<f64>, want: f64| assert!((is.unwrap() - want).abs() < 1e-5, "{is:?} for {want}");
    let slot = Tip::new(&slotted().triangles);
    let at = |profile: ToolProfile| slot.height_of(&cutter(profile), 10.0, 0.0);
    // The slot is 4 wide, 3 deep, its top 4 over the axis.
    near(at(ToolProfile::ball(3.0)), 1.0);
    near(at(ToolProfile::ball(5.0)), 4.0 - 1.0);
    near(at(ToolProfile::v_bit(8.0, 0.0, 90.0)), 4.0 - 2.0);
    near(at(ToolProfile::v_bit(8.0, 1.0, 90.0)), 4.0 - 1.5);
    near(at(ToolProfile::v_bit(3.0, 0.0, 90.0)), 1.0);
    // The right-angled corner of the bar is up, and the tip stands on it.
    let corner = 5f64.atan2(4.0).to_degrees();
    near(slot.height_of(&cutter(ToolProfile::ball(3.0)), 10.0, -corner), 5f64.hypot(4.0));
    near(slot.height_of(&cutter(ToolProfile::v_bit(3.0, 0.0, 60.0)), 10.0, -corner), 5f64.hypot(4.0));
    // A step up from 2 to 4, half the ball's radius off its middle.
    let step = Tip::new(&stair(2.0, 4.0).triangles);
    near(step.height_of(&cutter(ToolProfile::ball(4.0)), 9.0, 0.0), 4.0 - (2.0 - 3f64.sqrt()));
    assert_eq!(step.height_of(&cutter(ToolProfile::ball(4.0)), 22.1, 0.0), None);
    assert_eq!(Tip::new(&[]).height_of(&cutter(ToolProfile::ball(4.0)), 0.0, 0.0), None);
}

/// Wider than the slot, it holds the mill up once the slot is deeper than it begins.
#[test]
fn a_shank_comes_down_to_the_part_too() {
    let slot = Tip::new(&slotted().triangles);
    for profile in [ToolProfile::flat(2.0), ToolProfile::ball(2.0), ToolProfile::v_bit(2.0, 0.0, 30.0)] {
        for (from, want) in [(5.0, 1.0), (2.0, 2.0)] {
            let mill = Cutter { profile: profile.clone(), shank: Some(Shank { from, diameter: 6.0 }) };
            let is = slot.height_of(&mill, 10.0, 0.0).unwrap();
            assert!((is - want).abs() < 1e-5, "{is} for {want} {profile:?}");
            // Past the end the shank alone is over the part.
            assert_eq!(slot.height_of(&mill, 22.0, 0.0), Some(4.0 - from));
        }
    }
}

/// A flat mill's heights to the bit, as they were before there were others: from triangles and
/// stands whose numbers are the same on every machine.
#[test]
fn a_flat_mill_comes_as_low_as_it_did() {
    let part = [[[0.0, -3.1, 0.7], [7.3, 2.9, 1.9], [1.1, 4.3, 3.7]], [[7.3, 2.9, 1.9], [1.1, 4.3, 3.7], [9.7, 6.1, 2.3]], [[2.3, -5.9, 5.1], [2.9, -4.7, -1.3], [6.7, -2.1, 0.3]]];
    let tip = Tip::new(&part);
    let stands = [Stand::at(1.3, 0.0, 0.5), Stand::at(3.7, 0.0, 1.5), Stand::at(5.9, 0.0, 3.0), Stand::at(2.1, -3.3, 1.7), Stand::over([1.0, 6.0], 0.7, 1.1)];
    let is = stands.map(|stand| tip.height(0.0, stand).unwrap().to_bits());
    assert_eq!(is, [4611759676373259030, 4611789224130985312, 4612439850702647135, 4607255873113087142, 4613199516326617489]);
    for (stand, is) in stands.iter().zip(is).take(3) {
        assert_eq!(tip.height_of(&cutter(ToolProfile::flat(2.0 * stand.radius)), stand.along[0], 0.0).unwrap().to_bits(), is);
    }
}
