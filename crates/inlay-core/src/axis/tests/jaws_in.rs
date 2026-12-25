//! How much of a bar goes into jaws that hold it reversed: its end is on a step
//! there, 15 in on the inner step and 8 on the outer. The usual way in it goes
//! on into the chuck.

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
    p.base.held.bar_mut().unwrap().in_chuck = Some(near);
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

fn line(holds: &str, whose: &str, way: &str, most: &str) -> String {
    format!("{holds} mm of the bar are said to be in {whose}, and reversed on their {way} step those let in {most} mm at most, where its end is on a step: put the one or the other right. No step is cut on the axis until then.\n")
}

#[test]
fn reversed_no_more_of_the_bar_is_in_the_jaws_than_the_step_lets_in() {
    for (on, most, way, words) in [(HeldOn::Inner, 15.0, "inner", "15"), (HeldOn::Outer, 8.0, "outer", "8")] {
        assert_eq!(why(&held(on, most, None)), None, "{on:?}");
        assert_eq!(why(&held(on, most + 0.1, None)), Some(line(&format!("{words}.1"), JAWS, way, words)));
        assert_eq!(why(&held(on, 0.0, Some(most))), None, "{on:?}");
        assert_eq!(why(&held(on, most, Some(most + 0.1))), Some(line(&format!("{words}.1"), SECOND_JAWS, way, words)));
        // The first chuck's is said first, and less than it lets in is no fault.
        assert_eq!(why(&held(on, most + 0.1, Some(most + 0.1))), Some(line(&format!("{words}.1"), JAWS, way, words)));
        assert_eq!(why(&held(on, 1.0, Some(0.0))), None, "{on:?}");
    }
}

#[test]
fn the_usual_way_in_the_bar_goes_on_into_the_chuck() {
    assert_eq!(why(&held(HeldOn::Tip, 19.0, Some(18.0))), None);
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
