//! A jaw's steps as a picture draws them, held to what the jaws are counted to
//! sweep ([`Set`]).

use super::jaws_scene::{jaw, jawed, steps, GRIPPED};
use super::round::round_bar;
use super::run::turned_bar;
use super::slant::facing;
use super::*;
use crate::axis::jaw_steps::blocks;
use crate::turn::as_it_lies;

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got} is not {want}");
}

/// Each block's `from`, `inner` and `outer`; all of them end at `to`.
fn is(got: &[JawBlock], to: f64, want: &[[f64; 3]]) {
    assert_eq!(got.len(), want.len());
    for (block, [from, inner, outer]) in got.iter().zip(want) {
        near(block.from, *from);
        near(block.to, to);
        near(block.inner, *inner);
        near(block.outer, *outer);
    }
}

/// The Carvera Air's, measured, on a bar 40 across.
#[test]
fn the_carvera_airs_jaws_on_a_bar_of_40() {
    let on = |on: HeldOn| blocks(&Jaws::AIR, on, 20.0).unwrap();
    is(&on(HeldOn::Tip), 13.4, &[[0.0, 20.0, 29.2], [4.9, 29.2, 37.6], [10.1, 37.6, 46.5]]);
    is(&on(HeldOn::Inner), 13.4, &[[0.0, 28.4, 37.6], [4.9, 20.0, 28.4], [10.1, 11.1, 20.0]]);
    is(&on(HeldOn::Outer), 13.4, &[[0.0, 20.0, 29.2], [4.9, 11.6, 20.0], [10.1, 2.7, 11.6]]);
    assert_eq!(blocks(&Jaws::AIR, HeldOn::Outermost, 20.0), None);
}

/// Of jaws of two, three and four steps on each of their faces, on thin bars and
/// wide ones: what is drawn reaches as far out as is counted, at the furthest and
/// along each stretch, and lets the bar in as far.
#[test]
fn what_is_drawn_is_what_is_counted() {
    let jaws = [
        Jaws::new(&steps(&[[6.0, 20.0], [7.0, 12.0]]), 8.0).unwrap(),
        jaw(),
        Jaws::AIR,
        Jaws::new(&steps(&[[5.0, 23.5], [6.0, 20.0], [7.0, 12.0], [9.0, 5.0]]), 8.0).unwrap(),
    ];
    let mut asked = 0;
    for jaws in jaws {
        for (on, at) in HeldOn::ALL.into_iter().flat_map(|on| [1.5, 12.0, 20.0, 33.3].map(|at| (on, at))) {
            let set = Set::of(&jaws, on, at);
            let Some(blocks) = blocks(&jaws, on, at) else {
                assert_eq!(set, None);
                continue;
            };
            let set = set.unwrap();
            let what = format!("{jaws:?} {on:?} {at}: {blocks:?}");
            assert_eq!(blocks.len(), jaws.steps().len());
            assert!(blocks.iter().all(|block| 0.0 <= block.inner && block.inner <= block.outer && block.from < block.to), "{what}");
            for (stretch, reads) in set.stretches().iter().zip(set.readings.list()) {
                let on_it = blocks.iter().filter(|block| block.from < stretch.to - 1e-9 && block.to > stretch.from + 1e-9);
                near(on_it.map(|block| block.outer).fold(0.0, f64::max), reads / 2.0);
            }
            let most = set.readings.list().iter().copied().fold(0.0, f64::max);
            near(blocks.iter().map(|block| block.outer).fold(0.0, f64::max), most / 2.0);
            // What stands at the gripped side: from the tips the usual way in,
            // and reversed up to where the bar's end is.
            let grips = blocks.iter().filter(|block| (block.inner - at).abs() < 1e-9).collect::<Vec<_>>();
            assert_eq!(grips.len(), 1, "{what}");
            match set.most_in {
                None => near(grips[0].from, 0.0),
                Some(most_in) => {
                    let stop = blocks.iter().find(|block| (block.outer - at).abs() < 1e-9).expect(&what);
                    near(stop.from, most_in);
                    assert!(grips[0].from < stop.from, "{what}");
                }
            }
            asked += 1;
        }
    }
    assert_eq!(asked, 4 * (2 + 3 + 3 + 4));
}

/// Reversed on a thin bar the short end would come past the axis: it ends there.
#[test]
fn no_step_is_drawn_past_the_axis() {
    is(&blocks(&jaw(), HeldOn::Outer, 5.0).unwrap(), 20.0, &[[0.0, 5.0, 11.0], [8.0, 0.0, 5.0], [15.0, 0.0, 0.0]]);
}

/// On a round bar and a rectangular one, however it lies, and where the jaws do
/// not close as far as the bar.
#[test]
fn a_projects_jaws_are_drawn_on_its_bar() {
    let round = jawed(round_bar(33.0, Vec::new(), Vec::new()), HeldOn::Inner);
    let drawn = jaws_drawn(&round).unwrap();
    assert_eq!((drawn.grips_at, drawn.gripped), (16.5, 16.5));
    assert_eq!(Some(drawn.steps), blocks(&jaw(), HeldOn::Inner, 16.5));
    for degrees in [0.0, 90.0, 30.0, 101.5] {
        let turned = jawed(turned_bar(vec![to("t", degrees), facing("f", 1.0)]), HeldOn::Tip);
        let drawn = jaws_drawn(&as_it_lies(&turned, 1)).unwrap();
        near(drawn.grips_at, GRIPPED);
        near(drawn.gripped, GRIPPED);
    }
    let mut thin = round;
    thin.machine.axis.as_mut().unwrap().jaws_from = Some(9.0);
    // The inner riser is 9 out from the short end.
    let drawn = jaws_drawn(&thin).unwrap();
    assert_eq!((drawn.grips_at, drawn.gripped), (18.0, 16.5));
    assert_eq!(Some(drawn.steps), blocks(&jaw(), HeldOn::Inner, 18.0));
}

#[test]
fn with_nothing_to_stand_on_no_jaw_is_drawn() {
    let p = jawed(round_bar(33.0, Vec::new(), Vec::new()), HeldOn::Tip);
    assert!(jaws_drawn(&p).is_some());
    let none = |change: &dyn Fn(&mut Project)| {
        let mut p = p.clone();
        change(&mut p);
        assert_eq!(jaws_drawn(&p), None);
    };
    none(&|p| p.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::None));
    none(&|p| p.base.held = Held::Bed);
    none(&|p| p.design = None);
    none(&|p| p.base.held.bar_mut().unwrap().held_on = HeldOn::Outermost);
}
