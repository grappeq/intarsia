//! What a step is said to come to before it is built, held against the file it then gives and against
//! published numbers, and what is said of one that is not whole yet.

use std::collections::BTreeSet;

use super::super::lathe_roughed::moves_of;
use super::super::turning_tasks::lathe;
use super::drawn_cut::{drawn, task};
use super::*;
use crate::axis::module_of;
use crate::build::facts::{facts, Facts};
use crate::drawn_threads::tests::{End, Screw};

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

/// Of the step "x" of a scene, whose one part's file has `part`.
fn of(scene: &Scene, part: &[Triangle]) -> Facts {
    facts(&scene.p, "x", part).unwrap()
}

/// How often the file's cuts go over a place along the bar, and in how many places round it.
fn over(scene: &Scene, file: &Built, x: f64, is: &Facts) -> [usize; 2] {
    let numbers = is.numbers.as_ref().unwrap();
    let way = if numbers.hand == Hand::Right { 1.0 } else { -1.0 };
    let (mut count, mut ways) = (0, BTreeSet::new());
    for m in moves_of(&scene.p, file, module_of(&scene.p).a_sign).iter().filter(|m| !m.rapid) {
        let ([a, b], [from, to]) = ([m.stroke.from[0], m.stroke.to[0]].map(|v| v - LOW), m.stroke.turned);
        if (a > x) == (b > x) {
            continue;
        }
        count += 1;
        let angle = from + (to - from) * (x - a) / (b - a);
        let phase = (x + way * angle / 360.0 * numbers.lead).rem_euclid(numbers.lead);
        ways.insert((phase * 1000.0).round() as i64);
    }
    // Places a hair apart are one: what the file rounds.
    let all: Vec<i64> = ways.into_iter().collect();
    let apart = all.windows(2).filter(|w| w[1] - w[0] > 2).count() + 1;
    let round = (numbers.lead * 1000.0) as i64;
    [count, if all.len() > 1 && all[0] + round - all[all.len() - 1] <= 2 { apart - 1 } else { apart }]
}

/// The facts of a step agree with its file: from where to where it is whole, how many passes there
/// are and in how many depths the first one goes. Whole at `x`, where the way in at the far end is over.
fn agrees(scene: &Scene, part: &[Triangle], x: f64) -> Facts {
    let is = of(scene, part);
    assert_eq!(is.why, [""; 0]);
    let (file, cut) = cut(scene);
    // The file warns of all that is said before it, in the same words.
    assert!(is.warnings.iter().all(|line| file.warnings.contains(line)), "{:?} {:?}", is.warnings, file.warnings);
    let (numbers, peg, v) = (is.numbers.clone().unwrap(), is.peg.unwrap(), is.v.unwrap());
    let places: Vec<f64> = file.warnings.iter().filter_map(|line| line.strip_prefix("The thread is not whole from ")).flat_map(|line| [0, 2].map(|k| line.split(' ').nth(k).unwrap().parse().unwrap())).collect();
    let whole = v.whole.unwrap();
    let ends = [[peg.from, whole[0]], [whole[1], peg.to]].into_iter().filter(|[a, b]| b - a > 0.05).flatten().collect::<Vec<_>>();
    assert!(places.len() == ends.len() && places.iter().zip(&ends).all(|(a, b)| near(*a, *b, 0.0051)), "{places:?} {ends:?}");
    let [count, ways] = over(scene, &file, x, &is);
    let (passes, depths) = (is.passes.unwrap(), is.depths.unwrap());
    assert_eq!(ways, passes * numbers.starts as usize);
    if passes == 1 {
        assert_eq!(count, depths * numbers.starts as usize);
    }
    assert!(count >= (passes + depths - 1) * numbers.starts as usize);
    // Each depth is no deeper than the cutter's row says, 0.3 mm.
    assert!(depths as f64 * 0.3 >= (peg.across - v.root) / 2.0 - 0.01 && depths < 8, "{depths}");
    // Under the tip the bar is as thick as is said.
    let lowest = (0..360).map(|k| cut.stands(x, f64::from(k) / 360.0, peg.across / 2.0)).fold(f64::INFINITY, f64::min);
    assert!(near(2.0 * lowest, v.root, 0.012), "{lowest} {v:?}");
    is
}

const PEG: f64 = 2.97;

/// By a shoulder and off a free end.
fn as_the_file_cuts_it(tool: &str, passes: Option<usize>) {
    let shoulder = [[0.0, PEG], [12.0, PEG], [12.0, 5.0], [16.0, 5.0]];
    let part = turned(&shoulder, 120);
    let mut scene = in_a(Far::Tailstock, 10.0, &shoulder, thread(0.0, 12.0, |task| task.tool_id = Some(tool.into())));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let is = agrees(&scene, &part, 2.3);
    let numbers = is.numbers.unwrap();
    // The middle of class 6g: 5.268 at the flanks.
    assert!(near(numbers.root, 4.691, 0.002) && near(numbers.pitch_diameter, 5.268, 0.002) && near(numbers.wide_at_root, 1.0 / 6.0, 1e-9), "{numbers:?}");
    assert!(near(numbers.wide_at_skin.unwrap(), 1.0 / 6.0 + (2.0 * PEG - numbers.root) / 3f64.sqrt(), 1e-9));
    // A V of 30° goes up both flanks besides.
    assert!(if passes.is_none() { is.passes.unwrap() > 4 } else { is.passes == passes }, "{tool}: {:?}", is.passes);
    let v = is.v.unwrap();
    let down = v.down.unwrap();
    assert!(down[0] < 0.0 && down[1] < 12.0 && near(down[1] - v.whole.unwrap()[1], numbers.wide_at_skin.unwrap() / 2.0, 0.02), "{v:?}");
    // A tip wider than the root stays up.
    assert!(if tool == "blunt" { v.root > numbers.root + 0.02 } else { near(v.root, numbers.root, 1e-9) }, "{v:?}");
}

#[test]
fn of_a_blunt_v_as_the_file_cuts_it() {
    as_the_file_cuts_it("blunt", Some(1));
}

#[test]
fn of_a_v_as_the_file_cuts_it() {
    as_the_file_cuts_it("v", Some(3));
}

#[test]
fn of_a_sharp_v_as_the_file_cuts_it() {
    as_the_file_cuts_it("sharp", None);
}

#[test]
fn in_the_middle_of_a_peg_as_the_file_cuts_it() {
    let middle = [[0.0, PEG], [18.0, PEG]];
    let scene = in_a(Far::Tailstock, 5.94, &middle, thread(3.0, 15.0, |task| (task.starts, task.hand, task.tool_id) = (2, Hand::Left, Some("blunt".into()))));
    let is = agrees(&scene, &turned(&middle, 120), 7.3);
    assert_eq!((is.numbers.unwrap().lead, is.passes), (2.0, Some(1)));
}

#[test]
fn of_a_drawn_thread() {
    let part = Screw { chamfer: true, end: End::Shoulder, starts: 2, ..Screw::of(10.0, 1.5) }.part(0.01);
    let scene = drawn(&part, Far::Tailstock, |task| (task.thinner, task.tool_id) = (0.1, Some("blunt".into())));
    let is = agrees(&scene, &part, 3.4);
    let numbers = is.numbers.unwrap();
    assert!(near(numbers.root, 10.0 - 1.2268 * 1.5 - 0.1, 0.02) && near(numbers.pitch_diameter, 10.0 - 0.6495 * 1.5 - 0.1, 0.02), "{numbers:?}");
}

/// What is said of a peg so thick before it is built, which its file says too.
fn will_warn_of(peg: f64, tool: &str) -> Vec<String> {
    let profile = [[0.0, peg / 2.0], [12.0, peg / 2.0], [12.0, 5.0], [16.0, 5.0]];
    let mut scene = in_a(Far::Tailstock, 10.0, &profile, thread(0.0, 12.0, |task| task.tool_id = Some(tool.into())));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    agrees(&scene, &turned(&profile, 120), 2.3).warnings
}

#[test]
fn the_file_will_warn_of_nothing() {
    assert_eq!(will_warn_of(5.94, "v"), [""; 0]);
}

#[test]
fn the_file_will_warn_of_a_peg_over_the_largest_screw() {
    assert!(matches!(&will_warn_of(6.0, "v")[..], [line] if line.contains("5.97 at the most")));
}

#[test]
fn the_file_will_warn_of_a_peg_under_the_least_screw() {
    assert!(matches!(&will_warn_of(5.6, "v")[..], [line] if line.contains("at the least")));
}

#[test]
fn the_file_will_warn_of_a_root_that_a_wide_tip_leaves_high() {
    assert!(matches!(&will_warn_of(5.94, "blunt")[..], [line] if line.starts_with("The root stays ")));
}

/// Each thing that is not there yet leaves out what hangs on it and no more, and says why.
#[test]
fn a_step_that_is_not_whole() {
    let profile = [[0.0, PEG], [12.0, PEG], [12.0, 5.0], [16.0, 5.0]];
    let part = turned(&profile, 120);
    let with = |change: &dyn Fn(&mut BarThread)| {
        let mut scene = in_a(Far::Tailstock, 10.0, &profile, thread(0.0, 12.0, |task| change(task)));
        scene.p.steps.insert(0, lathe("turned", |_| ()));
        scene
    };
    let has = |is: &Facts| [is.numbers.is_some(), is.peg.is_some(), is.v.is_some(), is.passes.is_some(), is.depths.is_some()];
    let no_peg = of(&with(&|task| (task.from, task.to) = (None, None)), &part);
    assert_eq!((has(&no_peg), no_peg.why.len()), ([true, false, false, false, false], 1));
    assert!(no_peg.why[0].starts_with("No peg is picked: ") && no_peg.numbers.unwrap().wide_at_skin.is_none());
    let no_tool = of(&with(&|task| task.tool_id = None), &part);
    assert_eq!((has(&no_tool), no_tool.why), ([true, true, false, false, false], vec!["Choose a V cutter of 60° or a sharper one.".to_string()]));
    // Each of these is what the step is refused for.
    let refused: [(&dyn Fn(&mut BarThread), [bool; 5]); 4] = [
        (&|task| task.tool_id = Some("flat v".into()), [true, true, false, false, false]),
        (&|task| task.to = Some(13.0), [true, false, false, false, false]),
        (&|task| task.diameter = 8.0, [true, true, false, false, false]),
        (&|task| task.from = Some(11.0), [true, true, true, false, false]),
    ];
    for (change, there) in refused {
        let scene = with(change);
        let is = of(&scene, &part);
        assert_eq!(has(&is), there, "{:?}", is.why);
        assert_eq!(is.why, file_of(&scene).unwrap_err());
    }
    // A bar that is not turned down: how many depths is not known, all else is.
    let mut thick = with(&|_| ());
    thick.p.steps.remove(0);
    let is = of(&thick, &part);
    assert_eq!((has(&is), is.why), ([true, true, true, true, false], file_of(&thick).unwrap_err()));
    // With no part there, and on the bed, the typed numbers are there all the same.
    let mut gone = with(&|_| ());
    gone.p.design.as_mut().unwrap().models.clear();
    assert_eq!(has(&of(&gone, &part)), [true, false, false, false, false]);
    let mut bed = with(&|_| ());
    bed.p.base.held = Default::default();
    assert_eq!(has(&of(&bed, &part)), [true, false, false, false, false]);
}

#[test]
fn a_drawn_thread_that_is_not_there() {
    let part = Screw::of(6.0, 1.0).part(0.02);
    let mut scene = drawn(&part, Far::Tailstock, |_| ());
    task(&mut scene).drawn.as_mut().unwrap()[0] += 0.5;
    let is = of(&scene, &part);
    assert_eq!((is.numbers, is.peg), (None, None));
    assert_eq!(is.why, file_of(&scene).unwrap_err());
}

#[test]
fn what_is_no_thread_on_the_bar() {
    let part = turned(&[[0.0, PEG], [12.0, PEG]], 60);
    let mut scene = in_a(Far::Tailstock, 6.0, &[[0.0, PEG], [12.0, PEG]], thread(0.0, 12.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    assert!(facts(&scene.p, "turned", &part).is_err() && facts(&scene.p, "none", &part).is_err());
    // What no file may hold, as a pitch of nothing.
    task(&mut scene).pitch = 0.0;
    assert!(facts(&scene.p, "x", &part).unwrap_err().starts_with("a thread's pitch must be"));
}
