//! Where a part fits by the steps there are on it: each step that cuts beside a part is
//! built with the part where the clearances say it fits, and refused nearer either end.

use super::past_the_tips_tied::{boxed, down, made, LONG};
use super::second_chuck::in_second;
use super::slant_tied::{clearing, shape, tied, with};
use super::*;
use crate::project::{FeatureKind, Setup};
use crate::tools::Tool;
use crate::turn::tests::contour;
use crate::turn::tests::flat::BOX;

/// The step `of` makes with the box at the two rings is built, and 0.02 nearer either
/// chuck it is not. Gives how far the first ring stands from the tips.
fn fits(what: &str, of: &dyn Fn(&Project) -> Step) -> f64 {
    let at = |x: f64| {
        let (p, part) = boxed(x, 0.0);
        let p = in_second(p, 0.0);
        let p = with(&p, vec![of(&p)]);
        let ask = ReachAsk { tool: p.tools.iter().find(|tool| tool.id == "t-endmill").unwrap().clone(), stick_out: None, angle: Angle::of(0.0).unwrap(), safe_height: None, pass: None };
        let along = clearances(&p, Some(&ask)).unwrap().part.unwrap();
        (along, made(&p, &part).map(|_| ()))
    };
    let (Along { from, to }, clear) = at(40.0);
    assert_eq!(clear, Ok(()), "{what}");
    for (x, nearer) in [(from, from - 0.02), (to - BOX[0], to - BOX[0] + 0.02)] {
        assert_eq!(at(x).1, Ok(()), "{what} at {x}");
        assert!(at(nearer).1.is_err(), "{what} at {nearer}");
    }
    assert!((from - (LONG - to)).abs() < 1e-9, "{what}");
    from
}

/// The step's own finishing allowance is what it is cut with, not the project's.
#[test]
fn a_contour_takes_the_allowance_of_its_own() {
    let of = |own: Option<f64>| {
        move |p: &Project| {
            let mut step = tied(contour("it", shape(p, FeatureKind::Outline), Vec::new()));
            step.setup = own.map(|finish_allowance| Setup { finish_allowance, ..p.setup });
            step
        }
    };
    let plain = fits("the project's", &of(None));
    let own = fits("its own", &of(Some(1.0)));
    let project = boxed(40.0, 0.0).0.setup.finish_allowance;
    assert!((own - plain - (1.0 - project)).abs() < 1e-9, "{own} {plain}");
}

/// A pocket on the outline clears as far round the part as it says.
#[test]
fn a_pocket_on_the_outline_takes_what_it_clears_round_the_part() {
    for to_the_part in [false, true] {
        let of = |margin: f64| {
            move |p: &Project| {
                let mut step = if to_the_part { down(vec![shape(p, FeatureKind::Outline)]) } else { clearing(p) };
                step.from_model.as_mut().unwrap().margin = margin;
                step
            }
        };
        let [six, nine] = [6.0, 9.0].map(|margin| fits(&format!("{margin} {to_the_part}"), &of(margin)));
        assert!((nine - six - 3.0).abs() < 1e-9, "{six} {nine}");
    }
}

/// Another bit's step says nothing of this one's room.
#[test]
fn a_step_of_another_bit_takes_none_of_its_room() {
    let (p, _) = boxed(40.0, 0.0);
    let p = in_second(p, 0.0);
    let ask = |p: &Project| ReachAsk { tool: Tool { id: "other".into(), ..p.tools.iter().find(|tool| tool.id == "t-endmill").unwrap().clone() }, stick_out: None, angle: Angle::of(0.0).unwrap(), safe_height: None, pass: None };
    let mut wide = clearing(&p);
    wide.from_model.as_mut().unwrap().margin = 20.0;
    let stepped = with(&p, vec![wide]);
    assert_eq!(clearances(&stepped, Some(&ask(&stepped))).unwrap().part, clearances(&p, Some(&ask(&p))).unwrap().part);
}
