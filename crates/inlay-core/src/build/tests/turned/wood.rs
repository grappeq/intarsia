//! The wood before a step tied to the model is worked out before the first
//! turn only: after it the part's shapes are not of the lie, and the stock's
//! grid may start off its corner, which the wood along a line and the steps
//! that lowered it read on one grid alone.

use super::scenes::{scene, Scene};
use super::{Over, Size, EVERY};
use crate::timeline::{wood_before, Cache};

#[test]
fn the_wood_before_a_step_tied_to_the_model_is_not_worked_out_after_a_turn() {
    for (size, over) in EVERY.into_iter().chain([(Size::Whole, Over::XThenY)]) {
        let Scene { p, parts, .. } = scene("down_to_part", size, over);
        let first = p.steps[0].id.clone();
        let line = Some([[1.0, 30.0], [70.0, 30.0]]);
        let before = wood_before(&p, &first, line, &mut Cache::default(), &parts).expect("before the turn");
        assert!(before.line.is_some_and(|l| !l.wood.is_empty()), "{size:?} {over:?}");
        assert_eq!(wood_before(&p, "p-again", line, &mut Cache::default(), &parts), None, "{size:?} {over:?}");
    }
}
