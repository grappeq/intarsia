//! A thread read from a drawing lies where the step's own numbers put the same one: both count the
//! angle and the hand alike.

use std::f64::consts::TAU;

use super::*;
use crate::drawn_threads::tests::Screw;
use crate::drawn_threads::threads_of;
use crate::grooves::grooves_of;

/// Drawn by the plain formula of a screw, with a groove at the back of the bar where the part
/// begins, and cut by its numbers on a plain peg.
#[test]
fn a_drawn_thread_lies_where_the_step_cuts_the_same_by_its_numbers() {
    for (hand, starts) in [(Hand::Right, 1), (Hand::Left, 1), (Hand::Right, 2), (Hand::Left, 2)] {
        let drawn = Screw { hand, starts, ..Screw::of(6.0, 1.0) }.part(0.03);
        let found = grooves_of(&drawn).unwrap();
        let read = threads_of(&drawn, &found);
        let [read] = &read.threads[..] else { panic!("{read:?}") };
        assert_eq!((read.hand, read.starts), (hand, starts));

        let scene = in_a(Far::Tailstock, 6.0, &[[0.0, 3.0], [12.0, 3.0]], thread(0.0, 12.0, |task| {
            (task.hand, task.starts, task.fit) = (hand, starts, ThreadFit::Exact);
        }));
        let asked = groove_asked(&scene.p, 0, &scene.parts).unwrap();
        let (_, cut) = cut(&scene);
        let way = if hand == Hand::Right { 1.0 } else { -1.0 };
        for k in 0..60 {
            let x = 1.0 + 10.0 * f64::from(k) / 60.0;
            for start in 0..starts {
                // In turns from the back up to the top.
                let round = way * (x - read.at - read.pitch() * f64::from(start)) / read.lead;
                let is_root = |out: f64| (out - read.root / 2.0).abs() < 0.01;
                let floor = asked.floor(LOW + x, 90.0 - 360.0 * round);
                assert!(floor.is_some_and(is_root), "{hand:?} {starts} at {x}: {floor:?}");
                assert!(is_root(cut.stands(x, round.rem_euclid(1.0), 3.0)), "{hand:?} {starts} at {x}");
                // And there the drawn part has its groove.
                let [y, z] = [(TAU * round).cos(), (TAU * round).sin()].map(|v| v * 2.4);
                assert!(found.grooves.iter().any(|groove| groove.holds([x, y, z])), "{hand:?} {starts} at {x}");
            }
        }
    }
}
