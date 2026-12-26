//! Every step on the axis says its own angle in the file, at the height of
//! travel, and the file is held against how the step lies.

use super::run::{all_round, turned_bar, BACK, DRAWN, UNDER};
use super::*;
use crate::build::{build, Built, Part};
use crate::timeline::{export, timeline, Cache, Timeline};

/// The height of travel of `run`'s bar: 5 over the circle it sweeps.
const TRAVEL: &str = "G0 Z28.427";

fn taken(p: &Project) -> Timeline {
    let t = timeline(p).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    assert!(t.files.iter().all(|f| f.complete && f.errors.is_empty()));
    t
}

fn file(t: &Timeline) -> &Built {
    t.files[0].built.as_ref().unwrap()
}

/// The lines of a file but its comments.
fn code(built: &Built) -> Vec<&str> {
    built.gcode.lines().filter(|l| !l.starts_with('(')).collect()
}

/// The lines that hold an A, each after a line that itself took the tool to
/// the height of travel, or with the tool at the back after a change.
fn angles(built: &Built) -> Vec<String> {
    let lines = code(built);
    let turns: Vec<usize> = (0..lines.len()).filter(|&k| lines[k].contains('A')).collect();
    assert!(turns.iter().all(|&k| lines[k - 1] == TRAVEL || lines[k - 2].starts_with("M6 ") && lines[k - 1].ends_with(" M3")), "{}", built.gcode);
    turns.into_iter().map(|k| lines[k].to_string()).collect()
}

fn two_sides() -> Vec<Step> {
    vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)]
}

/// The bar with a second end mill, 2 mm across, and `steps`, those in
/// `small` cut with it.
fn with_two_tools(steps: Vec<Step>, small: &[&str]) -> Project {
    let mut p = turned_bar(steps);
    let mill = crate::tools::Tool { id: "t-small".into(), name: "2 mm end mill".into(), diameter: 2.0, ..p.tools[0].clone() };
    p.tools.push(mill);
    for step in p.steps.iter_mut().filter(|s| small.contains(&s.id.as_str())) {
        let Task::Pocket { clearing_tool_ids, .. } = &mut step.task else { panic!() };
        *clearing_tool_ids = vec!["t-small".into()];
    }
    p
}

#[test]
fn a_bar_cut_at_0_and_90_is_turned_between_with_the_tool_in() {
    let t = taken(&turned_bar(two_sides()));
    let built = file(&t);
    assert_eq!(angles(built), ["G0 A0.000", "G0 A90.000"]);
    let lines = code(built);
    let at = |line: &str| lines.iter().position(|l| *l == line).unwrap();
    let cut = |l: &&str| ["G1 ", "G2 ", "G3 "].iter().any(|g| l.starts_with(g));
    assert!(at("G0 A0.000") < lines.iter().position(cut).unwrap());
    let between = &lines[at("G0 A0.000")..at("G0 A90.000")];
    assert!(between.iter().any(cut) && lines[at("G0 A90.000")..].iter().any(cut));
    assert_eq!(built.gcode.matches("M6 ").count(), 1);
    assert!(!built.gcode.contains("G54") && crate::post::carvera::lint_on_axis(&built.gcode).is_empty());
    // The part's comment stands before its turn.
    let step = built.gcode.find("(Step 2: back)").unwrap();
    assert!(step < built.gcode.find("G0 A90.000").unwrap());
    assert_eq!(built.gcode, file(&taken(&turned_bar(two_sides()))).gcode);
}

#[test]
fn a_step_built_alone_begins_with_its_own_turn_and_the_way_from_the_back() {
    let p = turned_bar(all_round());
    for (id, turn) in [("top", "G0 A0.000"), ("back", "G0 A90.000"), ("under", "G0 A180.000"), ("front", "G0 A270.000")] {
        for built in [build(&p, id, Part::Pocket).unwrap(), export(&p, &[id.to_string()], &mut Cache::default()).unwrap()] {
            assert_eq!(angles(&built), [turn]);
            let lines = code(&built);
            let start = lines.iter().position(|l| l.starts_with("M6")).unwrap();
            assert_eq!(lines[start + 1..start + 3], ["S12000 M3", turn]);
            assert!(lines[start + 3].starts_with("G0 X") && lines[start + 5].starts_with("G0 Y"), "{:?}", &lines[start..start + 6]);
            assert_eq!(lines[start + 4], TRAVEL);
        }
    }
    // With no turn in the list too.
    let alone = build(&turned_bar(vec![pocket("top", DRAWN, 4.0)]), "top", Part::Pocket).unwrap();
    assert_eq!(angles(&alone), ["G0 A0.000"]);
}

/// A step that changes tool within it, and a change between two steps of one
/// side: the angle is said again after each.
#[test]
fn after_a_change_of_tool_the_angle_is_said_again() {
    let mut steps = vec![to("t90", 90.0), pocket("back", BACK, 9.0), pocket("deeper", BACK, 11.0)];
    let t = taken(&with_two_tools(steps.clone(), &["deeper"]));
    assert_eq!(angles(file(&t)), ["G0 A90.000", "G0 A90.000"]);
    assert_eq!(file(&t).interpreted.tool_changes.len(), 2);
    let Task::Pocket { clearing_tool_ids, .. } = &mut steps[1].task else { panic!() };
    clearing_tool_ids.push("t-small".into());
    let p = with_two_tools(steps, &[]);
    let own = build(&p, "back", Part::Pocket).unwrap();
    assert_eq!((angles(&own).len(), own.interpreted.tool_changes.len()), (2, 2));
    // In the file the first tool comes in again for the last step.
    assert_eq!(angles(file(&taken(&p))), ["G0 A90.000"; 3]);
}

/// Between steps that travel at different heights the bar is turned at the
/// highest, and after a change of tool at the back, before the tool is lowered.
#[test]
fn the_bar_is_turned_at_the_highest_of_the_steps_heights() {
    let mut steps = all_round();
    steps[2].setup = Some(crate::project::Setup { safe_height: 11.5, ..Default::default() });
    let p = with_two_tools(steps, &["under"]);
    let t = taken(&p);
    let lines = code(file(&t));
    let turns: Vec<usize> = (0..lines.len()).filter(|&k| lines[k].contains('A')).collect();
    assert_eq!(turns.iter().map(|&k| lines[k]).collect::<Vec<_>>(), ["G0 A0.000", "G0 A90.000", "G0 A180.000", "G0 A270.000"]);
    for k in turns {
        let said = lines[..k].iter().rev().find(|l| l.contains(" Z") || l.starts_with("M6")).unwrap();
        assert!(*said == "G0 Z34.927" || said.starts_with("M6"), "{}", lines[k]);
        let next: Vec<&&str> = lines[k..].iter().filter(|l| l.contains(" Z")).take(2).collect();
        // It comes out at the highest, and stops where its own step travels.
        assert!(!said.starts_with("M6") || (*next[0] == "G0 Z34.927" && *next[1] == TRAVEL), "{next:?}");
    }
}

/// The machine's A the other way round: the same sides, the other sign, and
/// the same stock.
#[test]
fn with_the_sign_the_other_way_the_same_side_is_said_with_a_minus() {
    let p = turned_bar(all_round());
    let mut other = p.clone();
    other.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    let (a, b) = (taken(&p), taken(&other));
    assert_eq!(angles(file(&a)), ["G0 A0.000", "G0 A90.000", "G0 A180.000", "G0 A270.000"]);
    assert_eq!(angles(file(&b)), ["G0 A0.000", "G0 A-90.000", "G0 A-180.000", "G0 A-270.000"]);
    assert_eq!(a.snapshots, b.snapshots);
    assert!(b.snapshots.last().unwrap() != &b.snapshots[0]);
}

/// A file is held against how its step lies: another angle, no angle, and
/// none since the last change of tool are each an internal error.
#[test]
fn a_file_at_another_angle_than_its_step_is_found() {
    let p = turned_bar(vec![to("t90", 90.0), pocket("back", BACK, 9.0)]);
    let built = build(&p, "back", Part::Pocket).unwrap();
    let wrong = |p: &Project, built: &Built| misturned_at(p, 1, &built.gcode, &built.interpreted, &built.interpreted.segments);
    assert_eq!(wrong(&p, &built), None);
    let mut lies_elsewhere = p.clone();
    lies_elsewhere.steps[0] = to("t90", 270.0);
    let said = wrong(&lies_elsewhere, &built).unwrap();
    assert!(said.starts_with("Internal error: ") && said.contains("A90.000, and the step lies at A270.000"), "{said}");
    // The sign is taken out: -90 is not the side at 90 where plus brings it up.
    let mut other = p.clone();
    other.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    assert!(wrong(&other, &built).is_some());
    assert_eq!(wrong(&other, &build(&other, "back", Part::Pocket).unwrap()), None);
    // No angle at all, and one said before the last change of tool alone.
    let mut none = built.clone();
    none.interpreted.turns.clear();
    assert!(wrong(&p, &none).unwrap().contains("no angle"));
    let mut changed = with_two_tools(p.steps.clone(), &[]);
    let Task::Pocket { clearing_tool_ids, .. } = &mut changed.steps[1].task else { panic!() };
    clearing_tool_ids.push("t-small".into());
    let mut two = build(&changed, "back", Part::Pocket).unwrap();
    assert_eq!(wrong(&changed, &two), None);
    two.interpreted.turns.pop();
    assert!(wrong(&changed, &two).unwrap().contains("since the tool was put in"));
    // On the bed nothing is held.
    assert_eq!(wrong(&super::run::by_hand(&p), &none), None);
}

/// A quarter turn at 1800 degrees a minute is a twentieth of a minute: the
/// file's time counts it, and so does the time of the tool in at the turn.
#[test]
fn the_time_of_a_file_counts_its_turns() {
    let p = with_two_tools(vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 6.0), to("t180", 180.0), pocket("under", UNDER, 4.0)], &["under"]);
    let mut slow = p.clone();
    slow.machine.axis.as_mut().unwrap().turn_rate = Some(180.0);
    let (a, b) = (taken(&p), taken(&slow));
    let (a, b) = (file(&a), file(&b));
    let moving = a.interpreted.minutes(p.machine.rapid_rate);
    assert!((a.stats.minutes - moving - 0.1).abs() < 1e-9, "{} {moving}", a.stats.minutes);
    assert!((b.stats.minutes - moving - 1.0).abs() < 1e-9);
    // The turn to 90 with the first tool in, the one to 180 with the second.
    for k in 0..2 {
        assert!((b.stats.per_tool[k].minutes - a.stats.per_tool[k].minutes - 0.45).abs() < 1e-9, "{k}");
    }
    let sum: f64 = a.stats.per_tool.iter().map(|t| t.minutes).sum();
    assert!((sum - a.stats.minutes).abs() < 1e-9);
}

/// A step that finds nothing left to clear is no fault, alone on its side
/// between two others: the bar is turned past it, and the tool is nowhere
/// lower than the height of travel on the way.
#[test]
fn a_step_with_nothing_to_cut_between_two_sides_is_passed_at_the_height_of_travel() {
    let mut left = pocket("left", DRAWN, 4.0);
    let Task::Pocket { rest, .. } = &mut left.task else { panic!() };
    *rest = true;
    let p = turned_bar(vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0), to("t0", 0.0), left, to("again", 90.0), pocket("deeper", BACK, 11.0)]);
    let t = taken(&p);
    let own = t.steps[4].part.as_ref().unwrap().as_ref().as_ref().unwrap();
    assert!(own.interpreted.segments.is_empty() && !own.gcode.contains("G54"), "{}", own.gcode);
    let lines = code(file(&t));
    let turns: Vec<usize> = (0..lines.len()).filter(|&k| lines[k].contains('A')).collect();
    // Nothing is cut at 0 the second time, so the bar is left at 90.
    assert_eq!(turns.iter().map(|&k| lines[k]).collect::<Vec<_>>(), ["G0 A0.000", "G0 A90.000"]);
    let read = crate::gcode::interpret_on_axis(&file(&t).gcode, [0.0; 3], super::run::UP).unwrap();
    let deeper = t.steps[6].segments[0].line;
    let last = read.segments.iter().rposition(|s| s.line < deeper).unwrap();
    assert_eq!((read.segments[last].to[2], read.segments[last + 1].to[2]), (super::run::UP, super::run::UP));
}
