//! What refuses the step, what it says of its peg, and how it stands in the project's file.

use super::super::turning_tasks::lathe;
use super::*;
use crate::parts::Parts;
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::{timeline_given, Cache};

/// A peg so thick between a thinner pin and a shoulder, in a bar as thick as the peg.
fn on(peg: f64, change: impl FnOnce(&mut BarThread)) -> Scene {
    in_a(Far::Tailstock, peg, &[[0.0, peg / 2.0], [10.0, peg / 2.0]], thread(0.0, 10.0, change))
}

fn refused(peg: f64, change: impl FnOnce(&mut BarThread)) -> String {
    file_of(&on(peg, change)).unwrap_err().join("\n")
}

fn with(tool: &str) -> String {
    refused(5.94, |task| task.tool_id = Some(tool.into()))
}

#[test]
fn the_wrong_cutter() {
    assert_eq!(refused(5.94, |task| task.tool_id = None), "Choose a V cutter of 60° or a sharper one.");
    assert_eq!(with("gone"), "The chosen tool is missing from the project. Choose a V cutter of 60° or a sharper one again.");
    assert_eq!(with("flat v"), "\"flat v\" is a V of 90°, and the flanks of a thread stand at 60°: it would cut them away. On the bar a thread takes a V cutter of 60° or a sharper one.");
    assert_eq!(with("flat"), "\"flat\" is a flat end mill, whose sides stand upright and leave no flanks of 60°: on the bar a thread takes a V cutter of 60° or a sharper one.");
    assert_eq!(with("ball"), "\"ball\" is a ball end mill, which leaves a round groove and no flanks of 60°: on the bar a thread takes a V cutter of 60° or a sharper one.");
    assert_eq!(with("thread mill"), "\"thread mill\" is a thread mill, which cuts threads that stand upright: on the bar a thread takes a V cutter of 60° or a sharper one.");
    assert_eq!(with("wide tip"), "The tip of \"wide tip\" is 0.3 mm wide, and a thread with a pitch of 1 mm takes one of 0.25 mm at the most: the finest pitch it cuts is 1.2 mm.");
    assert_eq!(with("narrow"), "\"narrow\" is 0.7 mm wide, and the thread's groove is 0.89 at the peg's skin: take a V as wide as that or wider.");
    assert_eq!(with("low shank"), "The shank of \"low shank\" is 6 mm wide from 0.5 mm over its tip on, and the thread is 0.63 mm deep: it would run into the peg.");
}

#[test]
fn no_stretch_or_a_wrong_one() {
    assert_eq!(refused(5.94, |task| task.from = None), "No peg is picked: pick the peg the thread goes on, or type from where to where it goes.");
    assert_eq!(refused(5.94, |task| (task.from, task.to) = (None, None)), "No peg is picked: pick the peg the thread goes on, or type from where to where it goes.");
    assert_eq!(refused(5.94, |task| task.to = Some(12.0)), "The stretch goes from 0 to 12 mm, and the part is 10 mm long.");
    assert_eq!(refused(5.94, |task| (task.from, task.to) = (Some(6.0), Some(4.0))), "The stretch begins at 6 mm and ends at 4 mm: it has to end further from the part's low end than it begins.");
    assert_eq!(refused(5.94, |task| (task.from, task.to) = (Some(4.0), Some(5.0))), "The thread would be whole nowhere from 4 to 5 mm: what stands beside it keeps \"v\" up. Take a longer stretch, or draw a groove beside it.");
}

/// The root is 4.691 thick, and as a bought screw the groove is a pitch wide 0.722 further out.
#[test]
fn a_peg_that_is_no_peg_for_the_thread() {
    assert_eq!(refused(10.0, |_| ()), "The peg is 10 mm thick: an M6 thread leaves no crest between two turns from 6.14 mm on. It takes a peg of 5.97 mm at the most.");
    assert!(refused(6.2, |_| ()).starts_with("The peg is 6.2 mm thick: an M6 thread leaves no crest "));
    assert_eq!(refused(4.6, |_| ()), "The peg is 4.6 mm thick, and the root of an M6 thread is 4.7: there is nothing to cut.");
    // Over the root, but not over what a blunt tip leaves of it.
    assert_eq!(refused(4.72, |task| task.tool_id = Some("blunt".into())), "The peg is 4.72 mm thick, and the groove of an M6 thread is 0.19 mm wide at its skin: the tip of \"blunt\", 0.2 mm wide, does not go into it. Take a V with a narrower tip.");
    assert_eq!(refused(1.0, |task| (task.diameter, task.pitch, task.thinner) = (1.0, 0.49, 0.5)).lines().last().unwrap(), "Cut that thin, an M1×0.49 thread leaves nothing of the peg: its root would be -0.16 mm thick.");
}

/// Whatever the fit, as a nut is made for the thickest screw and the thinnest: 5.794 to 5.974.
#[test]
fn a_peg_too_thick_or_too_thin_is_said() {
    let said = |peg: f64, fit: ThreadFit| file_of(&on(peg, |task| task.fit = fit)).unwrap().warnings;
    for fit in [ThreadFit::AsBought, ThreadFit::Exact] {
        assert_eq!(said(6.0, fit), ["The peg is 6 mm thick, and an M6 screw is 5.97 at the most: a nut may not go on. Draw it thinner."]);
        for peg in [5.97, 5.9, 5.8] {
            assert_eq!(said(peg, fit), [""; 0]);
        }
        assert_eq!(said(5.5, fit), ["The peg is 5.5 mm thick, and an M6 screw is 5.8 at the least: a nut may hold on 40 % of the thread's height, and holds on 76 % of that screw's. Draw it thicker."]);
        assert_eq!(said(5.0, fit), ["The peg is 5 mm thick, and an M6 screw is 5.8 at the least: a nut may hold nothing on it. Draw it thicker."]);
    }
}

fn no_peg(profile: &[[f64; 2]], thick: f64, from: f64, to: f64) -> Vec<String> {
    file_of(&in_a(Far::Tailstock, thick, profile, thread(from, to, |_| ()))).unwrap_err()
}

fn not_round(from: f64, to: f64) -> String {
    format!("\"part1.step\" is not round and of one thickness from {from} to {to} mm: a thread by its numbers goes on such a peg alone. Where the part has a thread drawn there, draw the peg plain.")
}

#[test]
fn a_stretch_that_is_not_of_one_thickness() {
    // 0.04 thinner at one end, a shoulder in it, and a chamfer in it.
    assert_eq!(no_peg(&[[0.0, 2.97], [10.0, 2.95]], 5.94, 0.0, 10.0), [not_round(0.0, 10.0)]);
    assert_eq!(no_peg(&[[0.0, 2.97], [6.0, 2.97], [6.0, 2.5], [10.0, 2.5]], 5.94, 0.0, 10.0), [not_round(0.0, 10.0)]);
    assert_eq!(no_peg(&[[0.0, 2.97], [9.0, 2.97], [10.0, 2.0]], 5.94, 0.0, 10.0), [not_round(0.0, 10.0)]);
    assert!(file_of(&in_a(Far::Tailstock, 5.94, &[[0.0, 2.97], [10.0, 2.962]], thread(0.0, 10.0, |_| ()))).is_ok());
}

/// Squares with round corners, of which the second has less than a tenth of the turn round, a thread drawn there, and a part off the axis.
#[test]
fn a_stretch_that_is_not_round() {
    let shaped = |of: &dyn Fn(f64, f64) -> f64, long: usize| {
        let ring = |i: usize, k: usize| {
            let (x, a) = (10.0 * i as f64 / long as f64, k as f64 / 120.0 * std::f64::consts::TAU);
            [x, of(x, a) * a.cos(), of(x, a) * a.sin()]
        };
        let mut part = Vec::new();
        for k in 0..120 {
            let next = (k + 1) % 120;
            for i in 0..long {
                let [a, b, c, d] = [ring(i, k), ring(i + 1, k), ring(i + 1, next), ring(i, next)];
                part.extend([[a, b, c], [a, c, d]]);
            }
            part.extend([[[0.0; 3], ring(0, k), ring(0, next)], [[10.0, 0.0, 0.0], ring(long, next), ring(long, k)]]);
        }
        part
    };
    let square = |flat: f64| move |_: f64, a: f64| (flat / a.cos().abs().max(a.sin().abs())).min(2.97);
    let threaded = |x: f64, a: f64| Is { flanks: 5.35, root: 4.773, ..measured::M6 }.at(x, a / std::f64::consts::TAU).min(2.97);
    for part in [shaped(&square(2.4), 1), shaped(&square(2.299), 1), shaped(&threaded, 300)] {
        assert_eq!(file_of(&of_the(part, Far::Tailstock, 5.94, thread(0.0, 10.0, |_| ()))).unwrap_err(), [not_round(0.0, 10.0)]);
    }
    let part = turned(&[[0.0, 2.97], [10.0, 2.97]], 120);
    let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 8.0]).with(&part, LOW, [0.3, 0.4]);
    scene.p.tools.extend(cutters());
    assert_eq!(file_of(&scene.steps(vec![thread(0.0, 10.0, |_| ())])).unwrap_err(), [not_round(0.0, 10.0), "The middle of \"part1.step\" lies 0.5 mm off the bar's axis there.".to_string()]);
}

/// The bar as it was put in, and as the lathe profiles above leave it that count.
#[test]
fn a_bar_that_is_not_turned_down() {
    let profile = [[0.0, 2.97], [10.0, 2.97]];
    let mut scene = in_a(Far::Tailstock, 12.0, &profile, thread(0.0, 10.0, |_| ()));
    assert_eq!(file_of(&scene).unwrap_err(), ["The bar still stands 12 mm thick where the thread is to be, and the peg is 5.94: turn it down to the peg by a lathe profile above this step."]);
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    assert!(file_of(&scene).is_ok());
    // Half of the peg alone is not enough.
    scene.p.steps[0] = lathe("turned", |task| task.to = Some(5.0));
    assert!(file_of(&scene).unwrap_err()[0].starts_with("The bar still stands 12 mm thick "));
    let thick = |thick: f64| file_of(&in_a(Far::Tailstock, thick, &profile, thread(0.0, 10.0, |_| ())));
    assert!(thick(5.98).is_ok() && thick(6.01).is_err());
    // A square bar as thick as the peg stands over it at its corners.
    let mut square = Scene::bar_of(BarShape::Rectangular, Far::Tailstock, [100.0, 5.94]).with(&turned(&profile, 120), LOW, [0.0; 2]);
    square.p.tools.extend(cutters());
    assert!(file_of(&square.steps(vec![thread(0.0, 10.0, |_| ())])).unwrap_err()[0].starts_with("The bar still stands 8.4"));
}

/// Cut short a thread is no thread: it is refused, and not said.
#[test]
fn what_holds_the_bar_is_in_the_way() {
    let profile = [[0.0, 2.97], [10.0, 2.97]];
    let at = |low: f64| {
        let mut scene = Scene::bar_of(BarShape::Round, Far::Chuck(15.0), [100.0, 5.94]).with(&turned(&profile, 120), low, [0.0; 2]);
        scene.p.tools.extend(cutters());
        file_of(&scene.steps(vec![thread(0.0, 10.0, |_| ())]))
    };
    assert!(at(LOW).is_ok());
    let far = at(74.5).unwrap_err();
    assert!(far.len() == 1 && far[0].starts_with("What holds the bar or another part is in the way at the thread's far end: \"v\" would have to go ") && far[0].ends_with(" mm further. Move the part along the bar."), "{far:?}");
    let low = at(0.5).unwrap_err();
    assert!(low.len() == 1 && low[0].contains(" at the thread's low end: "), "{low:?}");
}

#[test]
fn another_part_is_in_the_way() {
    let part = turned(&[[0.0, 2.97], [10.0, 2.97]], 120);
    let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 5.94]).with(&part, LOW, [0.0; 2]).with(&part, LOW + 11.0, [0.0; 2]);
    scene.p.tools.extend(cutters());
    assert_eq!(file_of(&scene.steps(vec![thread(0.0, 10.0, |_| ())])).unwrap_err(), ["\"part2.step\" is in the way: this step would cut it as it goes along the thread of \"part1.step\". Move one of them along the bar."]);
}

#[test]
fn the_rest_that_refuses_it() {
    let mut scene = on(5.94, |_| ());
    let parts = std::mem::replace(&mut scene.parts, Parts::none());
    assert_eq!(file_of(&scene).unwrap_err().len(), 1);
    scene.parts = parts;
    let mut gone = on(5.94, |_| ());
    let placed = gone.p.design.as_ref().unwrap().models[0].clone();
    let part = turned(&[[0.0, 2.97], [10.0, 2.97]], 120);
    gone.parts.insert(1, std::rc::Rc::new(crate::parts::placed(&part[..part.len() - 100], &placed)));
    assert!(file_of(&gone).unwrap_err()[0].contains("has gaps"));
    scene.p.base.held = Default::default();
    assert_eq!(file_of(&scene).unwrap_err().len(), 1);
}

/// In a list it is cut after the profile that turns its peg, and nothing of it is refused there.
#[test]
fn in_a_list() {
    let mut scene = in_a(Far::Tailstock, 12.0, &[[0.0, 2.97], [10.0, 2.97], [10.0, 5.0], [14.0, 5.0]], thread(0.0, 10.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let list = || timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
    let t = list();
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.steps.iter().map(|went| (&went.errors, &went.problems)).collect::<Vec<_>>());
}

/// The step goes round through the file, what is left out of it is its default, and a file of the
/// version before reads as it is.
#[test]
fn in_the_project_file() {
    let mut scene = on(5.94, |task| (task.hand, task.starts, task.fit, task.thinner, task.twice) = (Hand::Left, 2, ThreadFit::Exact, 0.1, true));
    let written = project_to_file_json(&scene.p);
    assert_eq!(project_from_file_json(&written).unwrap(), scene.p);
    let task = serde_json::from_str::<serde_json::Value>(&written).unwrap()["project"]["steps"][0]["task"].clone();
    assert_eq!(task, serde_json::json!({
        "type": "bar_thread", "model": 1, "from": 0.0, "to": 10.0, "diameter": 6.0, "pitch": 1.0, "hand": "left", "starts": 2,
        "fit": "exact", "thinner": 0.1, "toolId": "v", "ridge": 0.02, "twice": true
    }));
    assert_eq!(serde_json::from_str::<Task>(r#"{"type":"bar_thread","model":4}"#).unwrap(), Task::BarThread(BarThread::new(4)));
    let made = BarThread::new(4);
    assert_eq!((made.diameter, made.pitch, made.starts, made.fit, made.thinner, made.ridge, made.twice), (3.0, 0.5, 1, ThreadFit::AsBought, 0.0, 0.02, false));

    scene.p.steps = vec![lathe("turned", |_| ())];
    let now = project_to_file_json(&scene.p);
    let before = now.replace("\"formatVersion\": 36", "\"formatVersion\": 35");
    assert_ne!(now, before);
    assert_eq!(project_from_file_json(&before).unwrap(), scene.p);
}

#[test]
fn what_a_file_may_not_hold() {
    let changes: [fn(&mut BarThread); 15] = [
        |task| task.from = Some(-1.0),
        |task| task.to = Some(f64::NAN),
        |task| task.diameter = 0.9,
        |task| task.diameter = 30.5,
        |task| task.pitch = 0.1,
        |task| (task.diameter, task.pitch) = (30.0, 4.1),
        |task| task.pitch = 3.0,
        |task| task.pitch = f64::NAN,
        |task| task.starts = 0,
        |task| task.starts = 9,
        |task| task.thinner = -0.21,
        |task| task.thinner = 0.51,
        |task| task.ridge = 0.004,
        |task| task.ridge = 0.51,
        |task| task.ridge = f64::INFINITY,
    ];
    let mut scene = on(5.94, |_| ());
    for (i, change) in changes.into_iter().enumerate() {
        scene.p.steps = vec![thread(0.0, 10.0, change)];
        assert!(scene.p.validate().is_err(), "{i}");
    }
}
