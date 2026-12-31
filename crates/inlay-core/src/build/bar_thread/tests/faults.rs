//! A thread's own cut that goes wrong is found, however it does: its moves are changed after they
//! were read back, and the bar they leave is held against the part with the groove the step's
//! numbers ask for, as the list does it.

use super::super::lathe_roughed::moves_of;
use super::*;
use crate::around::{cut_into, run_meaning, Around, CutRound, RoundMove};
use crate::asked::turning::{as_asked, lines_asked};
use crate::axis::module_of;
use crate::build::groove_asked;
use crate::views::Shape;

const PEG: f64 = 2.97;
/// The smallest difference that is said.
const SMALLEST: f64 = 0.05;

/// What is found of the thread `cut` as the thread `asked`, its moves changed by `change`: with the
/// groove taken as asked for, and with nothing.
fn found_both(cut: Step, asked: Option<Step>, change: impl Fn(&mut RoundMove)) -> [Option<CutRound>; 2] {
    let mut scene = in_a(Far::Tailstock, 2.0 * PEG, &[[0.0, PEG], [16.0, PEG]], cut);
    let file = file_of(&scene).unwrap();
    let mut moves = moves_of(&scene.p, &file, module_of(&scene.p).a_sign);
    moves.iter_mut().filter(|m| !m.rapid).for_each(change);
    let tools = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();

    let uncut = Around::uncut(Shape::Round { diameter: 2.0 * PEG }, 100.0, 0.05);
    let mut bar = uncut.clone();
    run_meaning(&mut bar.cutting(), &moves, &tools, 1800.0, None, None);
    let map = uncut.map();
    let part: Vec<f32> = (0..map.z.len()).map(|i| if (LOW..=LOW + 16.0).contains(&map.centre(i % map.nx, 0)[0]) { map.z[i] } else { f32::NAN }).collect();
    let lines = asked.map_or(Vec::new(), |asked| {
        scene.p.steps[0] = asked;
        lines_asked(&groove_asked(&scene.p, 0, &scene.parts).unwrap(), &part, &bar)
    });
    [&lines[..], &[]].map(|asked| cut_into(&as_asked(&part, asked), &map.z, &bar, SMALLEST))
}

fn found(cut: Step, change: impl Fn(&mut RoundMove)) -> f64 {
    let [with, without] = found_both(cut.clone(), Some(cut), change);
    assert!(without.unwrap().most > 0.5);
    with.map_or(0.0, |cut| cut.most)
}

fn m6(change: impl FnOnce(&mut BarThread)) -> Step {
    thread(3.0, 13.0, change)
}

fn along(m: &mut RoundMove, by: f64) {
    m.stroke.from[0] += by;
    m.stroke.to[0] += by;
}

#[test]
fn as_it_was_written_nothing_is_found() {
    assert_eq!(found(m6(|_| ()), |_| ()), 0.0);
}

#[test]
fn as_a_left_hand_was_written_nothing_is_found() {
    assert_eq!(found(m6(|task| task.hand = Hand::Left), |_| ()), 0.0);
}

#[test]
fn as_three_starts_were_written_nothing_is_found() {
    assert_eq!(found(m6(|task| task.starts = 3), |_| ()), 0.0);
}

fn deeper_than_the_root(by: f64, off: f64) {
    let most = found(m6(|_| ()), move |m| {
        m.stroke.from[2] -= by;
        m.stroke.to[2] -= by;
    });
    assert!((most - by).abs() < off, "{by}: {most}");
}

#[test]
fn a_tenth_deeper_than_the_root() {
    deeper_than_the_root(0.1, 0.02);
}

#[test]
fn much_deeper_than_the_root() {
    deeper_than_the_root(0.3, 0.05);
}

/// To one side, and to both by a V moved each way in turn.
fn wider(by: f64) {
    // Up a flank of 60° the V cuts 1.73 times as deep as it went aside.
    let most = found(m6(|_| ()), |m| along(m, by));
    assert!((0.08..1.0).contains(&most), "{by} {most}");
}

#[test]
fn wider_than_the_groove_to_the_far_end() {
    wider(0.06);
}

#[test]
fn wider_than_the_groove_to_the_low_end() {
    wider(-0.06);
}

#[test]
fn much_wider_than_the_groove() {
    wider(0.2);
}

#[test]
fn half_a_pitch_off() {
    assert!(found(m6(|_| ()), |m| along(m, 0.5)) > 0.5);
}

#[test]
fn turned_round_the_bar() {
    assert!(found(m6(|_| ()), |m| m.stroke.turned = m.stroke.turned.map(|a| a + 141.0)) > 0.5);
}

#[test]
fn the_wrong_way_round() {
    let turned_back = |m: &mut RoundMove| m.stroke.turned = m.stroke.turned.map(|a| 180.0 - a);
    assert!(found(m6(|_| ()), turned_back) > 0.5);
}

#[test]
fn the_wrong_hand() {
    let [with, _] = found_both(m6(|task| task.hand = Hand::Left), Some(m6(|_| ())), |_| ());
    assert!(with.unwrap().most > 0.5);
}

/// A thread that goes on where the step's stretch does not.
fn is_found_beside(asked: Step) {
    let [with, _] = found_both(m6(|_| ()), Some(asked), |_| ());
    assert!(with.unwrap().most > 0.5);
}

#[test]
fn before_the_stretch() {
    is_found_beside(thread(5.0, 13.0, |_| ()));
}

#[test]
fn past_the_stretch() {
    is_found_beside(thread(3.0, 11.0, |_| ()));
}

/// Of another lead, or of more starts than asked for.
fn is_another_thread(cut: Step) {
    let [with, _] = found_both(cut, Some(m6(|_| ())), |_| ());
    assert!(with.unwrap().most > 0.3);
}

#[test]
fn another_lead() {
    is_another_thread(m6(|task| task.pitch = 0.75));
}

#[test]
fn more_starts() {
    is_another_thread(m6(|task| task.starts = 2));
}

/// A step that turns the bar and is no thread asks nothing of a peg.
#[test]
fn by_a_step_that_asks_no_groove() {
    let [with, without] = found_both(m6(|_| ()), None, |_| ());
    assert!(with.is_some() && with == without);
    let mut scene = in_a(Far::Tailstock, 8.0, &[[0.0, PEG], [16.0, PEG]], super::super::turning_tasks::lathe("x", |_| ()));
    assert!(groove_asked(&scene.p, 0, &scene.parts).is_none());
    scene.p.steps.clear();
    assert!(groove_asked(&scene.p, 0, &scene.parts).is_none());
}
