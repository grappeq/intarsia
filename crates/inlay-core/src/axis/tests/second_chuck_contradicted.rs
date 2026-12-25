//! A bar that says how much of it is in a second chuck, and whose far end is
//! not said to be held or whose machine has no second chuck there: read, and
//! no step of it that cuts is built, since nothing would be kept off jaws that
//! may be there all the same. With a second chuck on the machine a far end not
//! said to be held has a line of its own (`second_chuck_not_held`). The round bar is 60 long and 30 across, 2 mm of
//! it in the chuck, with a shape that is no rectangle from 45 to its far end.

use super::places::{from_x, pocketed, SIDES};
use super::round::round_bar;
use super::run::{all_round, turned_bar};
use super::slant::facing;
use super::words::whole;
use super::*;
use crate::build::{build, join_at, Part};
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::timeline;
use crate::turn::refusals;
use crate::turn::tests::edges::SIZE;

const NOT_HELD: &str = "The bar says 10 mm of it are in a second chuck, and its far end is not said to be held: say it is held, or clear the 10 mm said of the second chuck. No step is cut on the axis until then.";
const ON_TAILSTOCK: &str = "The bar says 10 mm of it are in a second chuck, and the machine's settings have a tailstock at the far end of the 4th axis: put one of the two right. No step is cut on the axis until then.";
const ON_NOTHING: &str = "The bar says 10 mm of it are in a second chuck, and the machine's settings have nothing at the far end of the 4th axis: put one of the two right. No step is cut on the axis until then.";

/// What a machine without a second chuck may have there.
const HAS: [Option<FarEnd>; 3] = [None, Some(FarEnd::Tailstock), Some(FarEnd::Nothing)];

/// `p` on a machine that has `has` at the far end, None not said, its bar's
/// far end `held` or not and `holds` of it in a second chuck, which sweeps 50.
pub(super) fn said_of(mut p: Project, has: Option<FarEnd>, held: bool, holds: Option<f64>) -> Project {
    let axis = p.machine.axis.as_mut().unwrap();
    axis.far_end = has;
    if has == Some(FarEnd::Chuck) {
        axis.far_chuck_diameter = Some(50.0);
    }
    let bar = p.base.held.bar_mut().unwrap();
    (bar.tailstock, bar.in_far_chuck) = (held, holds);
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
fn a_stretch_in_a_second_chuck_with_the_far_end_free_gives_no_file() {
    for has in HAS {
        is_refused(&said_of(round(60.0), has, false, Some(10.0)), NOT_HELD);
    }
}

#[test]
fn a_stretch_in_a_second_chuck_the_machine_does_not_have_gives_no_file() {
    for (has, line) in [(None, ON_TAILSTOCK), (Some(FarEnd::Tailstock), ON_TAILSTOCK), (Some(FarEnd::Nothing), ON_NOTHING)] {
        is_refused(&said_of(round(60.0), has, true, Some(10.0)), line);
    }
}

/// 0 is said too: the bar's far end is then between the jaws' tips.
#[test]
fn none_of_the_bar_in_a_second_chuck_is_said_of_one_all_the_same() {
    for (has, held, line) in [(Some(FarEnd::Nothing), false, NOT_HELD), (None, true, ON_TAILSTOCK), (Some(FarEnd::Nothing), true, ON_NOTHING)] {
        is_refused(&said_of(round(60.0), has, held, Some(0.0)), &line.replace("10 mm", "0 mm"));
    }
}

/// At every quarter angle and at a slant, and where files already made are
/// joined.
#[test]
fn a_step_at_any_angle_is_refused_where_the_bar_contradicts_itself() {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let p = turned_bar(steps);
    let file = build(&p, "top", Part::Pocket).unwrap();
    for (has, held, line) in [(Some(FarEnd::Nothing), false, NOT_HELD), (None, true, ON_TAILSTOCK), (Some(FarEnd::Nothing), true, ON_NOTHING)] {
        let p = said_of(p.clone(), has, held, Some(10.0));
        is_refused(&p, line);
        assert_eq!(join_at(&p, &[("top", &file)], &[0], 0, "stock").unwrap_err(), [line]);
        assert_eq!(Places::of(&p, SIZE), Err(line.to_string()));
    }
}

/// The one refusal a step has at a time: the sizes that are missing, how much
/// is in the chuck, the contradiction, how far its chucks reach, and then the
/// bed.
#[test]
fn the_contradiction_stands_after_what_is_not_typed_and_before_the_bed() {
    let mut p = said_of(round(60.0), Some(FarEnd::Nothing), true, Some(10.0));
    // The axis no higher than the bed, and none of the rest said.
    p.machine.holder_above_bed = Some(1.0);
    p.machine.axis.as_mut().unwrap().axis_below_top = None;
    (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (None, None, None);
    p.base.held.bar_mut().unwrap().in_chuck = None;
    let why = |p: &Project| refusal(p, 0).unwrap();
    assert_eq!(why(&p), AXIS_BELOW_TOP);
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(120.0);
    assert_eq!(why(&p), HOLDER);
    p.machine.holder_diameter = Some(20.0);
    assert_eq!(why(&p), COLLET_STANDS_OUT);
    p.machine.holder_height = Some(20.0);
    assert_eq!(why(&p), IN_CHUCK);
    p.base.held.bar_mut().unwrap().in_chuck = Some(2.0);
    p.base.held.bar_mut().unwrap().tailstock = false;
    assert_eq!(why(&p), NOT_HELD);
    p.base.held.bar_mut().unwrap().tailstock = true;
    assert_eq!(why(&p), ON_NOTHING);
    p.base.held.bar_mut().unwrap().in_far_chuck = None;
    assert_eq!(why(&p), NO_FAR_END);
    p.machine.axis.as_mut().unwrap().far_end = Some(FarEnd::Chuck);
    assert_eq!(why(&p), IN_FAR_CHUCK);
    p.base.held.bar_mut().unwrap().in_far_chuck = Some(10.0);
    assert_eq!(why(&p), jaws_words::NO_FAR_SWEEP);
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(50.0);
    assert!(why(&p).starts_with("The machine's settings put the 4th axis no higher than the bed"));
}

/// Where the bar and the machine agree it is built as it was, the same file
/// twice, and is held off the jaws.
#[test]
fn a_bar_said_to_be_held_in_a_second_chuck_the_machine_has_is_built() {
    let p = |x: f64| said_of(round(x), Some(FarEnd::Chuck), true, Some(10.0));
    let text = || build(&p(48.0), "cut", Part::Pocket).unwrap().gcode;
    assert_eq!(text(), text());
    assert!(text().contains("10 mm of it in the second chuck"));
    let [why] = build(&p(60.0), "cut", Part::Pocket).unwrap_err().try_into().unwrap();
    assert!(why.contains("the second chuck's jaws"), "{why}");
}

/// With no stretch said, a free end and one on a tailstock give their files,
/// what is at the far end said or not.
#[test]
fn a_bar_that_says_nothing_of_a_second_chuck_is_built_as_it_was() {
    for held in [false, true] {
        let p = said_of(turned_bar(all_round()), None, held, None);
        let text = whole(&p).gcode;
        assert_eq!(whole(&said_of(p, Some(FarEnd::Tailstock), held, None)).gcode, text);
        for (degrees, region) in SIDES {
            let p = pocketed(degrees, region, from_x(25.0), held);
            build(&p, "cut", Part::Pocket).unwrap();
        }
    }
}

/// A stretch left from another machine, that with the first leaves nothing of
/// the bar, is no reason not to read the project: its steps say it.
#[test]
fn a_stale_stretch_beside_a_tailstock_or_nothing_is_read() {
    for (has, there) in [(None, "a tailstock"), (Some(FarEnd::Tailstock), "a tailstock"), (Some(FarEnd::Nothing), "nothing")] {
        let p = said_of(round(60.0), has, true, Some(58.0));
        is_refused(&p, &format!("The bar says 58 mm of it are in a second chuck, and the machine's settings have {there} at the far end of the 4th axis: put one of the two right. No step is cut on the axis until then."));
    }
    let mut p = round(60.0);
    p.machine.axis.as_mut().unwrap().far_end = Some(FarEnd::Chuck);
    let bar = p.base.held.bar_mut().unwrap();
    (bar.tailstock, bar.in_far_chuck) = (true, Some(58.0));
    assert_eq!(p.validate().unwrap_err(), "2 mm of the bar are in the chuck and 58 mm in the second chuck, and the bar is 60 mm long: nothing of it is left between them to be cut");
}
