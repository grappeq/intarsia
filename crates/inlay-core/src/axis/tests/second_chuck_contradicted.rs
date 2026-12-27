//! A bar set up on something the machine does not have at its far end: read, and
//! no step of it that cuts is built, since nothing would be kept off jaws that
//! may be there all the same. With a second chuck on the machine a far end not
//! said to be held has a line of its own (`second_chuck_not_held`). The round bar
//! is 60 long and 30 across, with a shape that is no rectangle from 45 to its far
//! end. (A bar from before version 32 could contradict itself: `between_the_jaws`.)

use super::places::{from_x, pocketed, SIDES};
use super::round::round_bar;
use super::run::{all_round, turned_bar};
use super::slant::facing;
use super::was::{shorten, Far};
use super::words::whole;
use super::*;
use crate::build::{build, join_at, Part};
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::timeline;
use crate::turn::refusals;
use crate::turn::tests::edges::SIZE;

const ON_TAILSTOCK: &str = "The bar was set up in a second chuck, and the machine's settings have a tailstock at the far end of the 4th axis: pick again what holds the bar's far end, or put the machine's settings right. No step is cut on the axis until then.";
const ON_NOTHING: &str = "The bar was set up in a second chuck, and the machine's settings have nothing at the far end of the 4th axis: pick again what holds the bar's far end, or put the machine's settings right. No step is cut on the axis until then.";

/// `p` on a machine that has `has` at the far end, None not said, its bar's far
/// end held so: `holds` more of it than before in a second chuck, which sweeps 50.
pub(super) fn said_of(mut p: Project, has: Option<FarEnd>, far: Far) -> Project {
    let axis = p.machine.axis.as_mut().unwrap();
    axis.far_end = has;
    if has == Some(FarEnd::Chuck) {
        axis.far_chuck_diameter = Some(50.0);
    }
    p.base.held.bar_mut().unwrap().far_end = far.set_up_on();
    shorten(&mut p, 0.0, far.holds());
    p.validate().unwrap();
    p
}

/// The round bar with a pocket over its far end, to `x` along it.
pub(super) fn round(x: f64) -> Project {
    round_bar(30.0, vec![vec![[x - 15.0, 9.0], [x, 11.0], [x - 1.0, 21.0], [x - 13.0, 19.0]]], vec![pocket("cut", 0, 4.0)])
}

/// Every step of `p` that cuts is refused with `line` alone, and no turn.
pub(super) fn is_refused(p: &Project, line: &str) {
    for (at, step) in p.steps.iter().enumerate() {
        let want: Vec<String> = if step.task.cuts() { vec![line.to_string()] } else { Vec::new() };
        assert_eq!(refusals(p, at), want, "{}", step.id);
        if step.task.cuts() {
            assert_eq!(build(p, &step.id, Part::Pocket).unwrap_err(), [line], "{}", step.id);
        }
    }
    let t = timeline(p).unwrap();
    assert!(!t.files.is_empty() && t.files.iter().all(|file| file.built.is_none()));
    assert_eq!(project_from_file_json(&project_to_file_json(p)).unwrap().base.held, p.base.held);
}

#[test]
fn a_bar_set_up_in_a_second_chuck_the_machine_does_not_have_gives_no_file() {
    for (has, line) in [(None, ON_TAILSTOCK), (Some(FarEnd::Tailstock), ON_TAILSTOCK), (Some(FarEnd::Nothing), ON_NOTHING)] {
        for holds in [10.0, 0.0] {
            is_refused(&said_of(round(60.0), has, Far::Chuck(holds)), line);
        }
    }
}

/// A machine that has been given a second chuck since: the length between its jaws
/// was never said.
#[test]
fn a_bar_set_up_on_a_tailstock_the_machine_no_longer_has_gives_no_file() {
    is_refused(&said_of(round(30.0), Some(FarEnd::Chuck), Far::Tailstock), ON_A_TAILSTOCK);
    is_refused(&said_of(round(30.0), Some(FarEnd::Nothing), Far::Tailstock), NO_FAR_END);
}

/// At every quarter angle and at a slant, and where files already made are
/// joined.
#[test]
fn a_step_at_any_angle_is_refused_where_the_bar_and_the_machine_do_not_agree() {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let p = turned_bar(steps);
    let file = build(&p, "top", Part::Pocket).unwrap();
    for (has, far, line) in [
        (None, Far::Chuck(10.0), ON_TAILSTOCK),
        (Some(FarEnd::Nothing), Far::Chuck(10.0), ON_NOTHING),
        (Some(FarEnd::Nothing), Far::Tailstock, NO_FAR_END),
        (Some(FarEnd::Chuck), Far::Tailstock, ON_A_TAILSTOCK),
    ] {
        let p = said_of(p.clone(), has, far);
        is_refused(&p, line);
        assert_eq!(join_at(&p, &[("top", &file)], &[0], 0, "stock").unwrap_err(), [line]);
        assert_eq!(Places::of(&p, SIZE), Err(line.to_string()));
    }
}

/// The one refusal a step has at a time: how long the bar is between the jaws, what
/// it was set up on, and how far its chucks reach.
#[test]
fn it_stands_after_the_length_and_before_the_sweep() {
    let mut p = said_of(round(60.0), Some(FarEnd::Nothing), Far::Chuck(10.0));
    p.base.held.bar_mut().unwrap().length_not_said = true;
    let why = |p: &Project| refusal(p, 0).unwrap();
    assert_eq!(why(&p), LENGTH_NOT_SAID);
    p.base.held.bar_mut().unwrap().length_not_said = false;
    assert_eq!(why(&p), ON_NOTHING);
    p.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Tailstock);
    assert_eq!(why(&p), NO_FAR_END);
    p.machine.axis.as_mut().unwrap().far_end = Some(FarEnd::Chuck);
    assert_eq!(why(&p), ON_A_TAILSTOCK);
    p.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Chuck);
    assert_eq!(why(&p), jaws_words::NO_FAR_SWEEP);
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(50.0);
    assert_eq!(refusal(&p, 0), None);
}

/// Where the bar and the machine agree it is built, the same file twice, and is
/// held off the jaws.
#[test]
fn a_bar_said_to_be_held_in_a_second_chuck_the_machine_has_is_built() {
    let p = |x: f64| said_of(round(x), Some(FarEnd::Chuck), Far::Chuck(10.0));
    let text = || build(&p(44.0), "cut", Part::Pocket).unwrap().gcode;
    assert_eq!(text(), text());
    assert!(text().contains("Bar: round, 50 mm between the jaws"));
    let [why] = build(&p(60.0), "cut", Part::Pocket).unwrap_err().try_into().unwrap();
    assert!(why.contains("the second chuck's jaws"), "{why}");
}

/// A free end and one on a tailstock give their files, what is at the far end said
/// or not.
#[test]
fn a_bar_that_says_nothing_of_a_second_chuck_is_built_as_it_was() {
    for far in [Far::Free, Far::Tailstock] {
        let p = said_of(turned_bar(all_round()), None, far);
        let text = whole(&p).gcode;
        assert_eq!(whole(&said_of(p, Some(FarEnd::Tailstock), far)).gcode, text);
        for (degrees, region) in SIDES {
            let p = pocketed(degrees, region, from_x(25.0), far == Far::Tailstock);
            build(&p, "cut", Part::Pocket).unwrap();
        }
    }
}
