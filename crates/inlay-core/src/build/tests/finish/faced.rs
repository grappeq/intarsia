//! A facing in a list with a step that finishes to the model: each is told what
//! it took of the part under its own name, and neither what the other did.

use super::checked::{cut_is_told, says, small, step, List, INTO};
use super::file::boss;
use super::*;
use crate::axis::tests::slant::facing;
use crate::finish_step::Along;

/// How far below the stock's surface the boss begins, mm.
const TOP: f64 = 2.4;

/// The boss roughed and finished, and faced `depth` deep, first or last.
fn list(depth: f64, first: bool) -> List {
    let mut list = List::of(&boss(), 0.0, small(Along::X, false, 0.02), 0.0);
    let at = if first { 0 } else { list.p.steps.len() };
    list.p.steps.insert(at, facing("top", depth));
    list
}

/// The facing is told of its cut 0.6 deep and of the depth that stays clear, and the part has
/// it as the facing's.
fn facing_is_told(t: &Timeline) {
    let (went, part) = (step(t, "top"), &t.models[0]);
    let cut = went.against[0].cut_into.unwrap();
    assert!((cut.most - 0.6).abs() < 1e-3, "{cut:?}");
    let said = says(went, INTO);
    assert!(said.len() == 1 && said[0].ends_with(" A depth of 2.4 mm stays clear of it."), "{said:?}");
    let faced = part.faced.as_ref().unwrap();
    assert_eq!((faced.step_id.as_str(), faced.found, &part.drawn), ("top", cut, &None));
}

/// A right finishing file is blamed for nothing of a facing's cut, made before
/// it or after it, and is told as much as with no facing after it.
#[test]
fn a_facings_cut_is_not_the_finishings() {
    let alone = List::of(&boss(), 0.0, small(Along::X, false, 0.02), 0.0).run();
    for first in [false, true] {
        let t = list(TOP + 0.6, first).run();
        facing_is_told(&t);
        let f = step(&t, "f");
        assert_eq!((says(f, INTO), f.against[0].cut_into, &t.models[0].tied), (vec![], None, &None), "first: {first}");
        if !first {
            assert_eq!((&f.warnings, &f.against), (&step(&alone, "f").warnings, &step(&alone, "f").against));
        }
    }
}

/// A finishing file some hundredths into the part is told of its cut whatever
/// a facing after it does: one down to the part's top is told of nothing, and
/// one that cuts in, of its own cut.
#[test]
fn a_finishings_cut_is_not_the_facings() {
    for deep in [false, true] {
        let mut list = list(if deep { TOP + 0.6 } else { TOP }, false);
        let t = list.made_wrong("ridge of 0.02", |i, count, to| if (count / 2..count / 2 + 40).contains(&i) { to[2] -= 0.05 });
        cut_is_told("then faced", &t, "f", [0.02, 0.0501], None);
        if deep {
            facing_is_told(&t);
        } else {
            let top = step(&t, "top");
            assert_eq!((says(top, INTO), top.against[0].cut_into, &t.models[0].faced), (vec![], None, &None));
        }
    }
}
