//! What refuses a drawn thread, in words, and how the file of a project holds the one picked.

use super::super::turning_tasks::lathe;
use super::drawn_cut::{drawn, said, starts, task};
use super::*;
use crate::drawn_threads::tests::{End, Screw};
use crate::grooves::tests::shapes::{bar, from_nearest};
use crate::project::{project_from_file_json, project_to_file_json};
use std::f64::consts::{PI, TAU};

const M6: fn() -> Screw = || Screw::of(6.0, 1.0);

fn refused(part: &[Triangle], change: impl FnOnce(&mut BarThread)) -> String {
    file_of(&drawn(part, Far::Tailstock, change)).unwrap_err().join("\n")
}

/// A bar of 10 with `n` grooves that go on by `lead` for each turn, `radius(x, off)` out from the axis so
/// far along the bar from the nearest groove's middle.
fn wound(long: f64, n: usize, lead: f64, radius: impl Fn(f64, f64) -> f64) -> Vec<Triangle> {
    bar(&[(0.0, long, (long * 15.0) as usize)], &[(-PI, PI, 480)], |x| x * TAU / lead, |x, a| radius(x, -from_nearest(n, a) * lead / TAU))
}

/// A V whose flanks lean so many degrees, 0.8 deep.
fn v(lean: f64, off: f64) -> f64 {
    (4.2 + ((off.abs() - 0.1) / lean.to_radians().tan()).max(0.0)).min(5.0)
}

const PLAIN: &str = "Draw the peg plain there and cut the thread by its numbers.";

// Each kind of groove that is no thread, and what to do with it.

fn for_grooves(is: &str) -> String {
    format!("The picked groove of \"part1.step\" is no thread: {is}. Cut it with Grooves.")
}

#[test]
fn a_groove_that_goes_along_too_fast_is_for_grooves() {
    assert_eq!(refused(&wound(24.0, 1, 12.0, |_, off| v(30.0, off)), |_| ()), for_grooves("it goes along the bar by more than half the thickness from each groove to the next"));
}

#[test]
fn a_groove_whose_flanks_lean_otherwise_is_for_grooves() {
    let leans = refused(&wound(15.0, 1, 3.0, |_, off| v(45.0, off)), |_| ());
    assert!(leans.starts_with("The picked groove of \"part1.step\" is no thread: its flanks lean 4") && leans.ends_with("° from square to the bar, and those of a thread 30° each. Cut it with Grooves."), "{leans}");
}

#[test]
fn a_groove_of_less_than_a_turn_is_for_grooves() {
    assert_eq!(refused(&wound(3.6, 1, 4.0, |_, off| v(30.0, off)), |_| ()), for_grooves("it goes straight on for less than a whole turn"));
}

#[test]
fn a_groove_whose_root_falls_is_for_grooves() {
    assert_eq!(refused(&wound(15.0, 1, 2.0, |x, off| v(30.0, off) - x / 32.0), |_| ()), for_grooves("its lead or its root is not the same all along"));
}

/// Two grooves so far apart round the bar, the second so much shallower.
fn two(apart: f64, deep: f64) -> Vec<Triangle> {
    bar(&[(0.0, 15.0, 225)], &[(-PI, PI, 480)], |x| x * TAU / 4.0, move |_, a| {
        let [first, second] = [a, a - apart].map(|a| from_nearest(1, a) * 4.0 / TAU);
        v(30.0, first).min((v(30.0, second) + deep).min(5.0))
    })
}

#[test]
fn a_groove_beside_one_that_is_not_like_it_is_for_grooves() {
    assert_eq!(refused(&two(PI, 0.1), |_| ()), for_grooves("another groove that is not like it lies beside it"));
}

#[test]
fn grooves_that_are_not_evenly_apart_are_for_grooves() {
    assert_eq!(refused(&two(PI + 0.05 * TAU / 4.0, 0.0), |_| ()), for_grooves("the grooves beside one another are not evenly apart"));
}

#[test]
fn a_thread_in_pieces_is_to_be_drawn_plain() {
    let part = bar(&[(0.0, 14.0, 560)], &[(-PI, PI, 480)], |x| x * TAU / 2.0, |x, a| {
        if [3.1, 6.7, 9.0].iter().any(|dam| (x - dam).abs() < 0.08) { 5.0 } else { v(30.0, from_nearest(1, a) * 2.0 / TAU) }
    });
    assert_eq!(refused(&part, |_| ()), format!("The picked thread of \"part1.step\" is not cut as it is drawn: its groove is in pieces that do not run into one another. {PLAIN}"));
}

/// Turned in its file a quarter of a turn, or with no thread at all any more.
#[test]
fn a_thread_that_has_moved_or_is_gone() {
    let mut scene = drawn(&M6().part(0.02), Far::Tailstock, |_| ());
    let gone = ["The picked thread of \"part1.step\" is not where it was when it was picked: pick it again."];
    for part in [Screw { turned: 0.5, ..M6() }.part(0.02), turned(&[[0.0, 3.0], [12.0, 3.0]], 120)] {
        let placed = &scene.p.design.as_ref().unwrap().models[0];
        let other = std::rc::Rc::new(crate::parts::placed(&part, &crate::parts::sized(&part, placed)));
        scene.parts.insert(1, other);
        let sized = crate::parts::sized(&part, placed);
        scene.p.design.as_mut().unwrap().models[0] = sized;
        assert_eq!(file_of(&scene).unwrap_err(), gone);
    }
}

/// Two threads of two starts across one another are one hollow, which is no groove.
#[test]
fn a_thread_that_crosses_another() {
    let mut scene = drawn(&M6().part(0.02), Far::Tailstock, |_| ());
    let radius = |x: f64, a: f64| [1.0, -1.0].map(|hand| {
        let off = from_nearest(2, a - hand * PI * x).abs() / PI;
        (2.3866 + ((off - 1.0 / 12.0) * 3f64.sqrt()).max(0.0)).min(3.0)
    });
    let part = bar(&[(0.0, 12.0, 600)], &[(-PI, PI, 240)], |_| 0.0, |x, a| radius(x, a).into_iter().fold(3.0, f64::min));
    let placed = crate::parts::sized(&part, &scene.p.design.as_ref().unwrap().models[0]);
    scene.parts.insert(1, std::rc::Rc::new(crate::parts::placed(&part, &placed)));
    scene.p.design.as_mut().unwrap().models[0] = placed;
    assert_eq!(file_of(&scene).unwrap_err(), [format!("The picked thread of \"part1.step\" is not cut as it is drawn: its groove crosses another, turns back or goes round. {PLAIN}")]);
}

#[test]
fn the_wrong_cutter() {
    let part = M6().part(0.02);
    let with = |tool: &str| refused(&part, |task| task.tool_id = Some(tool.into()));
    assert_eq!(with("flat v"), "\"flat v\" is a V of 90°, and the flanks of a thread stand at 60°: it would cut them away. On the bar a thread takes a V cutter of 60° or a sharper one.");
    assert!(with("wide tip").starts_with("The tip of \"wide tip\" is 0.3 mm wide, and a thread with a pitch of 1 mm takes one of 0.25 mm at the most: "), "{}", with("wide tip"));
    assert!(with("narrow").starts_with("\"narrow\" is 0.7 mm wide, and the thread's groove is 0.8") && with("narrow").ends_with(" at its crest: take a V as wide as that or wider."), "{}", with("narrow"));
    assert_eq!(with("low shank"), "The shank of \"low shank\" is 6 mm wide from 0.5 mm over its tip on, and the thread is 0.62 mm deep: it would run into the part.");
}

/// The size that is typed says nothing of the tip, and a blunt one leaves the root high.
#[test]
fn a_blunt_cutter() {
    let part = M6().part(0.02);
    assert!(file_of(&drawn(&part, Far::Tailstock, |task| (task.diameter, task.pitch) = (1.0, 0.2))).is_ok());
    let blunt = said(&file_of(&drawn(&part, Far::Tailstock, |task| task.tool_id = Some("blunt".into()))).unwrap());
    assert!(blunt.len() == 1 && blunt[0].starts_with("The root stays 0.0") && blunt[0].contains(" mm high: the tip of \"blunt\" is 0.2 mm wide, and the root of the drawn thread is 0.1"), "{blunt:?}");
}

/// The groove is 0.875 wide at its crest, a pitch from 0.21 thinner on; an M3 x 0.5 is 0.31 deep.
#[test]
fn too_thin_or_too_thick() {
    let said = refused(&M6().part(0.01), |task| task.thinner = 0.4);
    let most: f64 = said.split("It may be cut ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!(said.starts_with("Cut that thin, the drawn thread leaves no crest between two turns. It may be cut 0.2") && said.ends_with(" mm thinner at the most."), "{said}");
    assert!(file_of(&drawn(&M6().part(0.01), Far::Tailstock, |task| task.thinner = most - 0.001)).is_ok());
    let fine = Screw::of(3.0, 0.2).part(0.005);
    assert_eq!(refused(&fine, |task| (task.thinner, task.tool_id) = (-0.2, Some("point".into()))).split(' ').next(), Some("The"));
}

#[test]
fn a_bar_that_is_not_turned_down_or_has_no_room() {
    let part = M6().part(0.02);
    let mut scene = drawn(&part, Far::Tailstock, |_| ());
    scene.p.steps.remove(0);
    let said = file_of(&scene).unwrap_err();
    assert!(said.len() == 1 && said[0].starts_with("The bar still stands 8") && said[0].contains(" mm thick where the thread is to be, and the drawn thread is ") && said[0].ends_with(": turn it down to that by a lathe profile above this step."), "{said:?}");
    let mut near = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 6.0]).with(&part, 0.5, [0.0; 2]);
    near.p.tools.extend(cutters());
    let mut near = near.steps(vec![step("x", Vec::new(), Task::BarThread(BarThread { tool_id: Some("v".into()), ..BarThread::new(1) }))]);
    let picked = starts(&near, &part)[0];
    task(&mut near).drawn = Some(picked);
    let said = file_of(&near).unwrap_err();
    assert!(said.len() == 1 && said[0].contains(" at the thread's low end: "), "{said:?}");
}

/// Into a relief groove 0.8 mm wide: its far wall holds the V up before the last of the thread is cut
/// from both sides, though the tip is down all through the thread itself.
#[test]
fn a_narrow_relief_groove() {
    let part = bar(&[(0.0, 9.0, 540), (9.0, 9.8, 20), (9.8, 12.0, 40)], &[(-PI, PI, 480)], |x| x * TAU, |x, a| {
        let off = from_nearest(1, a).abs() / TAU;
        if x <= 9.0 { (2.3866 + ((off - 1.0 / 12.0) * 3f64.sqrt()).max(0.0)).min(3.0) } else if x < 9.8 { 2.2 } else { 3.0 }
    });
    let lines = said(&file_of(&drawn(&part, Far::Tailstock, |task| task.thinner = 0.15)).unwrap());
    assert!(lines.len() == 1 && lines[0].starts_with("The thread is not whole from 8.") && lines[0].contains(" to 9 mm: "), "{lines:?}");
    let by: f64 = lines[0].rsplit(' ').nth(1).unwrap().parse().unwrap();
    assert!(by > 0.02, "{lines:?}");
}

/// By its numbers it is refused there as ever, and a thread too short to come down in.
#[test]
fn by_numbers_where_it_is_drawn_and_whole_nowhere() {
    let part = M6().part(0.02);
    let said = refused(&part, |task| (task.drawn, task.from, task.to) = (None, Some(0.0), Some(12.0)));
    assert!(said.contains(" is not round and of one thickness from 0 to 12 mm: ") && said.ends_with("Where the part has a thread drawn there, draw the peg plain."), "{said}");
    // Between two shoulders, where the V is held up by one or the other.
    let short = bar(&[(0.0, 3.0, 30), (3.0, 6.6, 180), (6.6, 9.0, 30)], &[(-PI, PI, 240)], |x| x * TAU, |x, a| {
        let off = from_nearest(1, a).abs() / TAU;
        if (3.0..6.6).contains(&x) { (2.3866 + ((off - 1.0 / 12.0) * 3f64.sqrt()).max(0.0)).min(3.0) } else { 5.0 }
    });
    let said = refused(&short, |_| ());
    assert!(said.starts_with("The thread would be whole nowhere from ") && said.ends_with(" mm: the part keeps \"v\" up. Draw it longer, or draw a groove beside it."), "{said}");
}

/// The file holds the point as it is, a file that has none reads with none, and no more than numbers.
#[test]
fn in_the_project_file() {
    let mut scene = drawn(&M6().part(0.02), Far::Tailstock, |task| task.drawn = Some([1.5, -2.25, 0.125]));
    let written = project_to_file_json(&scene.p);
    assert_eq!(project_from_file_json(&written).unwrap(), scene.p);
    let task_of = |json: &str| serde_json::from_str::<serde_json::Value>(json).unwrap()["project"]["steps"][1]["task"].clone();
    assert_eq!(task_of(&written)["drawn"], serde_json::json!([1.5, -2.25, 0.125]));
    task(&mut scene).drawn = None;
    let without = project_to_file_json(&scene.p);
    assert!(task_of(&without).get("drawn").is_none() && without.contains("\"formatVersion\": 36"));
    assert_eq!(project_from_file_json(&without).unwrap(), scene.p);
    task(&mut scene).drawn = Some([0.0, f64::NAN, 0.0]);
    assert!(scene.p.validate().is_err());
}

/// A list with one runs through, and one that turns to a drawn thread is laid as it is by numbers.
#[test]
fn in_a_list() {
    let part = Screw { chamfer: true, end: End::Relief, ..M6() }.part(0.02);
    let mut scene = drawn(&part, Far::Tailstock, |_| ());
    scene.p.steps.push(lathe("again", |_| ()));
    let t = crate::timeline::timeline_given(&scene.p, &mut crate::timeline::Cache::default(), None, &scene.parts).unwrap();
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.steps.iter().map(|went| (&went.errors, &went.problems)).collect::<Vec<_>>());
}
