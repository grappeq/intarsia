//! A bar in jaws that hold it the usual way in and reversed. How much of it is in
//! them is not said, and refuses nothing.

use super::jaws_scene::jawed;
use super::run::{turned_bar, WIDE};
use super::second_chuck::in_second;
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;

fn held(on: HeldOn, near: f64, far: Option<f64>) -> Project {
    let mut p = turned_bar(vec![to("t", 180.0), pocket("cut", WIDE, 2.0)]);
    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == WIDE).unwrap();
    region.outer = vec![[24.0, 20.0], [36.0, 22.0], [35.0, 34.0], [25.0, 33.0]];
    let mut p = super::was::holding(p, near);
    if let Some(far) = far {
        p = in_second(p, far);
    }
    let p = jawed(p, on);
    p.validate().unwrap();
    p
}

fn why(p: &Project) -> Option<String> {
    let built = build(p, "cut", Part::Pocket);
    let t = timeline(p).unwrap();
    match built {
        Ok(_) => {
            assert!(t.files[0].complete);
            None
        }
        Err(why) => {
            assert_eq!(t.steps[1].errors, why);
            assert!(t.files[0].built.is_none());
            Some(why.into_iter().map(|line| line + "\n").collect())
        }
    }
}

/// The bar is as long between the jaws as it is said to be, whatever the way they hold.
#[test]
fn a_bar_is_cut_whichever_way_it_is_held() {
    for on in [HeldOn::Tip, HeldOn::Inner, HeldOn::Outer] {
        for (near, far) in [(8.0, None), (0.0, Some(8.0)), (19.0, Some(18.0))] {
            assert_eq!(why(&held(on, near, far)), None, "{on:?} {near} {far:?}");
        }
    }
}

/// A jaw of three steps has no outermost one.
#[test]
fn a_step_the_jaws_do_not_have_holds_no_bar() {
    let mut p = held(HeldOn::Outer, 5.0, None);
    p.base.held.bar_mut().unwrap().held_on = HeldOn::Outermost;
    p.validate().unwrap();
    assert_eq!(why(&p), Some(format!("{NO_SUCH_FACE}\n")));
    assert_eq!(Places::of(&p, crate::turn::tests::edges::SIZE).unwrap_err(), NO_SUCH_FACE);
}
