//! What is said of a shape before its step is built is what the step is then
//! refused in, word for word.

use super::reach_scene::{ask, bar_of, cut, not_said_held, spot, step_says, Far, Lies, free};
use super::*;

/// Every place of a grid from end to end, at depths from shallow to past the
/// axis and out through the bar's underside, where a pocket makes holes: the
/// same lines, or none of either. How often each kind of line was said is
/// counted.
fn as_the_step_says(lies: Lies, far: Far, on: Option<HeldOn>, out: f64) -> [usize; 4] {
    let p = bar_of(lies, far, on, out);
    // Into the second chuck's jaws, and not past an end that is free or on a tailstock.
    let end = free(&p) + if far == Far::Chuck { 8.0 } else { -1.0 };
    let mut said = [0; 4];
    for k in 0..12 {
        let from = -2.0 + 13.1 * f64::from(k);
        let way = [from, (from + 1.7).min(end)];
        for share in [0.1, 0.5, 0.98, 1.3, 2.2] {
            let depth = share * lies.axis();
            let want = step_says(&cut(&p, lies, way, depth));
            let got = at_a_spot(&p, &ask(&p, lies.degrees()), spot(way, depth)).unwrap();
            let what = format!("{lies:?} {far:?} {on:?} {out} at {way:?} {depth}");
            assert_eq!(got.refused, want, "{what}");
            let line = want.concat();
            let kind = if line.is_empty() {
                0
            } else if line.contains("no move goes") {
                1
            } else if line.starts_with("The housing over ") {
                2
            } else {
                3
            };
            assert_eq!((got.uncut_bar, got.stick_out.is_none()), (kind == 3, kind == 1), "{what}: {line}");
            // The bit sticks out as far as it can: refused where that is less
            // than what is asked.
            assert!(kind == 1 || (got.stick_out.unwrap() > out) == (kind != 0), "{what}: {got:?}");
            said[kind] += 1;
        }
    }
    said
}

macro_rules! words {
    ($($name:ident: $lies:ident $far:ident $on:expr, $out:expr, $said:expr;)*) => {
        $(#[test]
        fn $name() {
            let said = as_the_step_says(Lies::$lies, Far::$far, $on, $out);
            let each: [bool; 4] = $said;
            assert_eq!(said.map(|n| n > 0), each, "{said:?}");
        })*
    };
}

words! {
    flat_in_two_chucks: Flat Chuck Some(HeldOn::Tip), 24.0, [true, true, true, false];
    flat_with_a_short_bit: Flat Free Some(HeldOn::Tip), 7.0, [true, true, true, true];
    on_edge_in_two_chucks: OnEdge Chuck Some(HeldOn::Tip), 32.0, [true, true, true, true];
    on_edge_with_a_short_bit: OnEdge Free Some(HeldOn::Inner), 15.0, [true, true, true, true];
    on_edge_on_the_tailstock: OnEdge Tailstock None, 24.0, [true, true, true, true];
    round_reversed: Round Chuck Some(HeldOn::Outer), 17.0, [true, true, true, true];
}

/// How the bar is held not said, each step is refused in that line alone, and so
/// is the place, with nothing to count from.
#[test]
fn a_bar_no_step_is_cut_on_says_the_steps_line() {
    let p = not_said_held(&bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 24.0));
    let way = [50.0, 52.0];
    let got = at_a_spot(&p, &ask(&p, 0.0), spot(way, 7.0)).unwrap();
    assert_eq!(step_says(&cut(&p, Lies::Flat, way, 7.0)), [LENGTH_NOT_SAID]);
    assert_eq!((got.refused, got.uncut_bar, got.stick_out), (vec![LENGTH_NOT_SAID.to_string()], false, None));
}
