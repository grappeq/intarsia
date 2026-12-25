//! A cut off the middle of the bar: what `across` says of it, and what is taken
//! without it, against the steps built on the bar as it stands. And at a slant,
//! where a cut may go right through the bar.

use super::reach_scene::{ask, bar_of, cut, list_says, step_says, Far, Lies};
use super::slant_tied::{drilling, held, hole, with, FLOOR, PLAIN};
use super::*;
use crate::build::{build, Part};
use crate::project::FromModel;
use crate::turn::tests::flat::{turn_to, BAR};

const R: f64 = 3.175 / 2.0;

/// `p` with its cut `depth` deep, the bit's middle from `from` to `to` along the
/// bar and `low` to `high` across it: four corners, no rectangle.
fn cut_over(p: &Project, lies: Lies, [from, to]: [f64; 2], [low, high]: [f64; 2], depth: f64) -> Project {
    let mut p = cut(p, lies, [from, to], depth);
    let region = p.steps[1].region_ids[0];
    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == region).unwrap();
    region.outer = vec![[from - R, low - R], [to + R, low - R + 0.3], [to + R, high + R], [from - R, high + R - 0.2]];
    p
}

/// Places from the front of the bar to its back, at depths and with bits that
/// are refused and not: what is said of the cut is what its step in the list
/// says, and the stick-out no less than its file asks. Off the middle of a round
/// bar the material is lower, by the bar's true round, and by a cell of the
/// simulation less than that. Where a depth is within a cell of the last that is cut
/// the two may differ, to the careful side.
fn as_the_list_says(lies: Lies, out: f64, flutes: Option<f64>) -> [usize; 2] {
    let mut p = bar_of(lies, Far::Free, Some(HeldOn::Tip), out);
    p.tools[0].flute_length = flutes;
    let (middle, mut said) = (if lies == Lies::Round { 19.0 } else { 22.015 }, [0; 2]);
    for off in [-15.0, -9.5, 0.0, 7.0, 13.5] {
        let across = [middle + off - 0.9, middle + off + 1.1];
        for depth in [2.0, 5.5, 8.7, 12.4, 15.0] {
            let what = format!("{lies:?} {out} {flutes:?} {off} {depth}");
            let ask_at = |across: Option<[f64; 2]>| at_a_spot(&p, &ask(&p, 0.0), Spot { from: 90.0, to: 92.0, across, depth, through: false }).unwrap();
            let got = ask_at(Some(across));
            assert_eq!(got, ask_at(Some([across[1], across[0]])), "{what}");
            let (says, least) = list_says(&cut_over(&p, lies, [90.0, 92.0], across, depth));
            assert!(says.is_empty() || !got.refused.is_empty(), "{what}: {says:?}");
            assert_eq!(got.refused.is_empty(), says.is_empty(), "{what}: {got:?} {says:?}");
            if let Some(least) = least {
                let gap = got.stick_out.unwrap() - least;
                assert!((-0.011..0.3).contains(&gap), "{what}: {gap}");
            }
            if flutes.is_none() || lies != Lies::Round {
                assert!(says.is_empty() || lies == Lies::Round || got.refused == says, "{what}: {got:?} {says:?}");
            }
            // Without it the most is asked.
            let most = ask_at(None);
            assert!(most.stick_out >= got.stick_out && (got.refused.is_empty() || !most.refused.is_empty()), "{what}");
            said[usize::from(!says.is_empty())] += 1;
        }
    }
    said
}

macro_rules! across {
    ($($name:ident: $lies:ident $out:expr, $flutes:expr;)*) => {
        $(#[test]
        fn $name() {
            let said = as_the_list_says(Lies::$lies, $out, $flutes);
            assert!(said.iter().all(|n| *n > 2), "{said:?}");
        })*
    };
}

across! {
    a_flat_bar_with_a_short_bit: Flat 7.0, None;
    a_flat_bar_with_short_edges: Flat 40.0, Some(6.0);
    a_round_bar_with_a_short_bit: Round 8.0, None;
    a_round_bar_with_short_edges: Round 40.0, Some(6.0);
}

/// Off the middle of a round bar a step is cut that is refused with no `across`:
/// it is taken there with the material as high as the crown.
#[test]
fn without_across_the_crown_is_taken() {
    let p = bar_of(Lies::Round, Far::Free, Some(HeldOn::Tip), 8.0);
    let across = [31.0, 33.0];
    let at = |across: Option<[f64; 2]>| at_a_spot(&p, &ask(&p, 0.0), Spot { from: 90.0, to: 92.0, across, depth: 8.5, through: false }).unwrap();
    assert_eq!((at(Some(across)).refused, list_says(&cut_over(&p, Lies::Round, [90.0, 92.0], across, 8.5)).0), (vec![], vec![]));
    let crown = at(None);
    assert_eq!((crown.refused, crown.uncut_bar, crown.stick_out), (step_says(&cut(&p, Lies::Round, [90.0, 92.0], 8.5)), true, Some(9.5)));
}

/// The part's hole of `slant_tied`, drilled at 30 to a depth typed: through the
/// bar's underside it is refused, and its place says the line; over it, where the
/// box round the bar goes on for long, neither. Without `across` it is
/// asked over the bar's middle.
#[test]
fn a_cut_right_through_the_bar_at_a_slant_is_said() {
    let c = 0.75f64.sqrt();
    let (wide, half) = (BAR[1] * c + BAR[2] / 2.0, BAR[1] / 4.0 + BAR[2] / 2.0 * c);
    let base = held(PLAIN, BAR);
    let at = PLAIN.in_the_file(FLOOR, BAR);
    // Its back edge, 2.5 on, meets the underside first.
    let under = (at[1] + 2.5 - 7.5) / c / 2.0 - 15.0 * c;
    let ask = ReachAsk { tool: base.tools.iter().find(|t| t.id == "t-5").unwrap().clone(), stick_out: None, angle: Angle::of(30.0).unwrap(), safe_height: None, pass: None };
    let mut ask = ask;
    (ask.tool.flute_length, ask.tool.length) = (Some(60.0), Some(70.0));
    let (x, y) = (at[0] - 34.0, at[1] + wide / 2.0);
    let said = |z: f64, across: Option<[f64; 2]>| {
        let depth = FromModel::to_thousandths(half - z);
        let mut step = drilling(&base);
        step.from_model.as_mut().unwrap().depths.insert(hole(&base), depth);
        let mut p = with(&base, vec![turn_to("t", 30.0), step]);
        for tool in &mut p.tools {
            (tool.flute_length, tool.length) = (Some(60.0), Some(70.0));
        }
        let step = build(&p, "drill", Part::Pocket).map_or_else(|why| why, |_| Vec::new());
        (at_a_spot(&p, &ask, Spot { from: x, to: x, across, depth, through: false }).unwrap(), step)
    };
    for (z, through) in [(under + 0.05, false), (under - 0.05, true), (under - 0.4, true)] {
        let (got, step) = said(z, Some([y, y]));
        assert_eq!((&got.refused, got.uncut_bar), (&step, false), "{z}");
        assert_eq!(!step.is_empty(), through, "{z}");
        assert!(!through || step[0].starts_with("This cut would go right through the bar."), "{step:?}");
    }
    // Under the bar's middle its underside is lower by where the hole is off it.
    let middle = (2.5 - 7.5) / c / 2.0 - 15.0 * c;
    assert!((middle - under).abs() > 1.0, "{middle} {under}");
    assert!(said(middle + 0.05, None).0.refused.is_empty());
    assert_eq!(said(middle - 0.05, None).0.refused.len(), 1);
    // From the front to the back of the bar the cut leaves it somewhere.
    assert_eq!(said(middle + 0.05, Some([y - 12.0, y + 14.0])).0.refused.len(), 1);
}
