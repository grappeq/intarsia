//! A pocket on a part's outline whose levels are open to the side clears a
//! ring of waste round the part as well. What its tool leaves of that ring
//! is not the part's, and is not said to be left uncut; what it leaves of
//! the part's own levels is said, the same with the ring as without.
//!
//! The part: 50 by 40, 12 high in material 12 thick, placed at (20, 20),
//! with a slot 3 deep right across it from y 15 to 25, open at both ends.
//! The end mill is 3.175 mm wide.

use super::levels::{part_of_steps, Nested};
use super::*;

/// The part, with these boxes of the slot's height added to the slot.
fn slotted(more: &[[f64; 4]]) -> Nested {
    let mut steps = vec![([0.0, 0.0, 50.0, 40.0], 12.0), ([0.0, 15.0, 50.0, 25.0], 9.0)];
    steps.extend(more.iter().map(|b| (*b, 9.0)));
    Nested::of(&part_of_steps([50.0, 40.0], &steps), 12.0)
}

/// A pocket on the outline with a ring 6 wide round the part, of the slot
/// alone (whose ring is then cut back to beside its open ends) or of every
/// level.
fn with_ring(n: &Nested, picked: bool) -> Step {
    let mut step = n.pocket("p", if picked { &[9.0] } else { &[] }, &[]);
    step.from_model.as_mut().unwrap().margin = 6.0;
    step
}

/// What [`with_ring`] says is not cut, mm², if it says so, and its file.
fn not_cut(n: &mut Nested, picked: bool) -> (Option<f64>, String) {
    let step = with_ring(n, picked);
    let went = n.safe(vec![step]);
    let built = went.step("p").part.as_ref().unwrap().as_ref().as_ref().unwrap();
    let said = built
        .warnings
        .iter()
        .find_map(|w| w.split_once(" mm² of the shapes is not cut").map(|(n, _)| n.parse::<f64>().unwrap()));
    (said, built.gcode.clone())
}

/// The ring beside the slot's open ends alone ends in round cuts that meet
/// the part's edge at a sharp corner, which no tool gets into: that waste
/// is not the part's, and nothing is said of it. The ring is still cut as
/// deep as the slot, and the file is the same each time it is made. If
/// this fails, a warning counts waste round the part as the part not cut.
#[test]
fn the_ring_beside_an_open_level_is_not_counted_as_not_cut() {
    let mut n = slotted(&[]);
    for picked in [true, false] {
        let (said, file) = not_cut(&mut n, picked);
        assert_eq!(said, None, "picked {picked}");
        assert_eq!(not_cut(&mut n, picked).1, file, "picked {picked}");
        // In the slot, and in the ring beyond each of its open ends.
        let step = with_ring(&n, picked);
        let went = n.safe(vec![step]);
        assert_eq!(went.deep(&[[45.0, 40.0], [17.0, 40.0], [73.0, 40.0]]), [3.0, 3.0, 3.0], "picked {picked}");
    }
}

/// The slot with a bay 10 wide off its side, whose two inside corners the
/// tool rounds, and one 2 wide, narrower than the tool, which it cannot
/// enter: those are the part's, said the same whether the ring is the
/// whole ring round the part or only what lies beside the open ends. If
/// this fails, what the part's own levels lose to the tool is no longer
/// said, or is said otherwise with the ring cut back.
#[test]
fn what_the_tool_leaves_of_the_parts_own_levels_is_still_said() {
    let mut n = slotted(&[[20.0, 25.0, 30.0, 30.0], [36.0, 25.0, 38.0, 30.0]]);
    let r: f64 = 3.175 / 2.0;
    let corners = 2.0 * (1.0 - std::f64::consts::FRAC_PI_4) * r * r;
    // The narrow bay, less the cap the tool takes of its mouth between its
    // two corners, 2 mm apart.
    let below = (r * r - 1.0).sqrt();
    let cap = r * r * (below / r).acos() - below;
    let (picked, picked_file) = not_cut(&mut n, true);
    let (whole, whole_file) = not_cut(&mut n, false);
    let picked = picked.expect("the picked level says what is not cut");
    assert_eq!(Some(picked), whole);
    assert!((picked - (10.0 - cap + corners)).abs() < 0.1, "{picked}");
    assert_eq!(not_cut(&mut n, true).1, picked_file);
    assert_eq!(not_cut(&mut n, false).1, whole_file);
}
