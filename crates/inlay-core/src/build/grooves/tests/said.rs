//! What refuses the step, what it warns of, and how it stands in the project's file and its list.

use super::super::picked_faces::pick;
use super::super::turning_tasks::{lathe, part_off};
use super::judged::stands;
use super::*;
use crate::between::round_maps::give_round;
use crate::lathe::faces::{Faces, Moves};
use crate::parts::Parts;
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::tests::maps_of;
use crate::timeline::{export_given, timeline_given, Cache};

const WHY_WIDE: &str = "\"flat 3\" is too wide for these grooves and cuts nothing: take a narrower one.";

fn part() -> Vec<Triangle> {
    wound(Section::Ball(1.0), 0.4, 25.0)
}

/// Why a step with a change to it gives no file.
fn refused(part: &[Triangle], change: impl Fn(&mut Scene, &mut Grooves)) -> Vec<String> {
    let mut scene = scene(part, 12.0, &["ball 2"]);
    let Task::Grooves(mut task) = scene.p.steps[0].task.clone() else { panic!() };
    change(&mut scene, &mut task);
    scene.p.steps[0].task = Task::Grooves(task);
    file_of(&scene).unwrap_err()
}

#[test]
fn what_refuses_it() {
    let part = part();
    assert_eq!(refused(&part, |_, task| task.picked.clear()), ["No groove is picked: pick the grooves this step is to cut."]);
    assert_eq!(refused(&part, |_, task| task.picked[0] = [10.0, 0.0, 4.0]), ["A picked groove of \"part1.step\" is not where it was when it was picked: pick the grooves again."]);
    assert_eq!(refused(&part, |_, task| task.clearing_tool_ids = vec!["flat 3".into()]), [WHY_WIDE]);
    assert_eq!(refused(&part, |_, task| task.clearing_tool_ids.clear()).len(), 1);
    assert_eq!(refused(&part, |_, task| task.clearing_tool_ids = vec!["gone".into()]).len(), 1);
    assert_eq!(refused(&part, |scene, _| scene.parts = Parts::none()).len(), 1);
    assert_eq!(refused(&part, |_, task| task.model = 9).len(), 1);
    assert_eq!(refused(&part, |scene, _| scene.p.base.held = Default::default()).len(), 1);
    assert_eq!(refused(&part, |scene, _| scene.p.base.thickness = 9.0).len(), 1);
    let gone = refused(&part, |scene, _| {
        let placed = scene.p.design.as_ref().unwrap().models[0].clone();
        scene.parts.insert(1, std::rc::Rc::new(crate::parts::placed(&part[..part.len() - 700], &placed)));
    });
    assert!(gone.len() == 1 && gone[0].contains("part1.step"), "{gone:?}");
}

#[test]
fn grooves_that_are_not_alike_are_refused() {
    let square = slant(25.0, R);
    let part = bar(LONG, ROUND, |x| x * TAU / 25.0, |_, a| cut(Section::Ball(1.0), if a.abs() < 1.5 { 0.4 } else { 0.7 }, R, from_nearest(2, a) * R / square));
    assert_eq!(middles(&part).len(), 2);
    assert_eq!(refused(&part, |_, _| ()), ["The picked grooves are not alike in length, width and depth: cut each kind in a step of its own."]);
}

/// A mill that does nothing beside one that cuts.
#[test]
fn a_mill_that_cuts_nothing_is_said() {
    let file = file_of(&scene(&part(), 12.0, &["ball 2", "flat 3", "ball 2 again"])).unwrap();
    assert_eq!(file.warnings, [WHY_WIDE]);
    assert!(file.notes.contains(&"\"ball 2 again\" finds nothing left to cut.".to_string()), "{:?}", file.notes);
    assert_eq!(file.program.tools.len(), 1);
}

/// A dent in the floor, which no cut goes down into.
#[test]
fn a_place_deeper_than_the_groove_is_left_and_said() {
    let part = bar(&[(0.0, 9.0, 45), (9.0, 11.0, 20), (11.0, 20.0, 45)], ROUND, |x| x * TAU / 60.0, |x, a| cut(Section::Ball(1.0), 0.4, R, a * R / slant(60.0, R)).min(if (9.0..11.0).contains(&x) && a.abs() < 0.06 { 3.6 } else { R }));
    let file = holds(&scene(&part, 12.0, &["ball 2"]), &moved(&part, LOW), None);
    assert_eq!(file.warnings, ["Up to 1 mm is left from 9 to 11 mm: the part is deeper there than its grooves."]);
}

/// The far end of the part is close to a second chuck, whose jaws the mill does not come near.
#[test]
fn a_cut_that_what_holds_the_bar_stops_is_said() {
    let part = part();
    let near = in_a(BarShape::Round, Far::Chuck(15.0), 12.0, &part, 74.0, &["ball 2"]);
    let file = holds(&near, &moved(&part, 74.0), None);
    assert!(file.warnings.iter().any(|line| line.starts_with("The cut ends ") && line.ends_with(" mm early at the grooves' far end: what holds the bar or another part is in the way there.")), "{:?}", file.warnings);
    let clear = in_a(BarShape::Round, Far::Chuck(15.0), 12.0, &part, LOW, &["ball 2"]);
    assert_eq!(holds(&clear, &moved(&part, LOW), None).warnings, [""; 0]);
}

/// A mill narrower than its groove goes to both walls, and what the turning of the bar leaves at
/// their feet is said.
#[test]
fn a_narrow_mill_goes_to_the_walls() {
    for (wide, deep, lead, left) in [(3.0, 1.0, f64::INFINITY, "0.1"), (4.0, 2.0, 40.0, "0.3")] {
        let part = walled(wide, deep, lead);
        let scene = scene(&part, 12.0, &["flat 2"]);
        let file = holds(&scene, &moved(&part, LOW), None);
        let round = ((wide / 2.0 - 0.3) / R).asin().to_degrees();
        for side in [-1.0, 1.0] {
            // The line from the axis that comes out so far beside the top of a wall.
            let out = stands(&scene, &file, LOW + 5.0, 90.0 - 5.0 / lead * 360.0 + side * round);
            assert!(out < R - 0.3, "{wide} {lead} {side}: {out}");
        }
        assert!(file.warnings.len() == 1 && file.warnings[0].starts_with(&format!("Up to {left} mm is left ")), "{:?}", file.warnings);
    }
}

/// The ridge is what may stand between the ways, and nothing at the walls.
#[test]
fn a_ridge_hides_nothing_at_the_walls() {
    for ridge in [0.005, 0.2, 0.5] {
        for (part, mill, left) in [(walled(4.0, 2.0, 40.0), "flat 2", "0.3"), (walled(3.0, 1.0, 40.0), "ball 2", "0.4"), (wound(Section::V, 1.2, 40.0), "v 90", "0.1")] {
            let mut scene = scene(&part, 12.0, &[mill]);
            let Task::Grooves(task) = &mut scene.p.steps[0].task else { panic!() };
            task.ridge = ridge;
            let said = file_of(&scene).unwrap().warnings;
            assert!(said.len() == 1 && said[0].starts_with(&format!("Up to {left} mm is left ")), "{ridge} {mill}: {said:?}");
        }
    }
}

/// The slowest cut is told where the axis turns too slowly for the feed, and by nothing else: not by
/// a way straight down, nor by one over the bar.
#[test]
fn the_slowest_cut_is_told_by_the_axis_alone() {
    let slowest = |part: &[Triangle], tools: &[&str], feed: f64| -> Option<f64> {
        let mut scene = scene(part, 12.0, tools);
        scene.p.tools.iter_mut().flat_map(|tool| &mut tool.cutting).for_each(|row| row.feed = feed);
        let notes = file_of(&scene).unwrap().notes;
        let said = notes.iter().find(|note| note.contains(" slowest cut "))?;
        Some(said.split(" at ").nth(1)?.split(' ').next()?.parse().unwrap())
    };
    for lead in [f64::INFINITY, 60.0] {
        assert_eq!(slowest(&walled(4.0, 2.0, lead), &["flat 3", "flat 2", "ball 1"], 120.0), None, "{lead}");
        assert_eq!(slowest(&wound(Section::Ball(1.0), 0.4, lead), &["ball 2"], 120.0), None, "{lead}");
    }
    assert_eq!(slowest(&walled(4.0, 2.0, f64::INFINITY), &["flat 3", "ball 1"], 600.0), None);
    // The outside of a bar 12 thick at five turns a minute, and a little along.
    let steep = slowest(&wound(Section::Ball(1.0), 0.4, 8.0), &["ball 2"], 600.0).unwrap();
    assert!((185.0..200.0).contains(&steep), "{steep}");
}

/// However little a row goes aside, the cut comes to an end.
#[test]
fn a_tiny_stepover_is_bounded_and_said() {
    let part = walled(3.0, 1.0, 40.0);
    let mut scene = scene(&part, 12.0, &["flat 2"]);
    scene.p.tools.iter_mut().find(|tool| tool.id == "flat 2").unwrap().cutting[0].stepover = 0.0005;
    let file = file_of(&scene).unwrap();
    assert!(file.notes.contains(&"\"flat 2\" goes along a groove at most 30 times to either side of its middle: its ways lie further apart than its stepover or the ridge asks.".to_string()), "{:?}", file.notes);
}

/// In a line, however many places there are.
#[test]
fn what_stays_in_many_places_is_one_line() {
    let along: &[Stretch] = &[(0.0, 2.0, 10), (2.0, 3.0, 10), (3.0, 5.0, 10), (5.0, 6.0, 10), (6.0, 8.0, 10), (8.0, 9.0, 10), (9.0, 11.0, 10)];
    let dent = |x: f64| [2.0, 5.0, 8.0].iter().any(|from| (*from..from + 1.0).contains(&x));
    let part = bar(along, ROUND, |x| x * TAU / 60.0, |x, a| cut(Section::Ball(1.0), 0.4, R, a * R / slant(60.0, R)).min(if dent(x) && a.abs() < 0.06 { 3.6 } else { R }));
    for tools in [&["ball 2"][..], &["ball 2", "ball 2 again"]] {
        assert_eq!(cut_out(&part, tools), ["Up to 1 mm is left in 3 places from 2 to 9 mm: the part is deeper there than its grooves."]);
    }
}

/// A ball leaves the corner at the foot of a wall.
#[test]
fn what_a_ball_leaves_at_walls_across_a_groove_is_said() {
    let along: &[Stretch] = &[(0.0, 3.0, 15), (3.0, 13.0, 100), (13.0, 16.0, 15)];
    let part = bar(along, ROUND, |x| x * TAU / 40.0, |x, a| if (3.0..13.0).contains(&x) { cut(Section::Ball(1.0), 0.8, R, from_nearest(1, a) * R / slant(40.0, R)) } else { R });
    let left = cut_out(&part, &["ball 2"]);
    assert!(left.len() == 1 && left[0].contains(" is left in 2 places from 3.") && left[0].contains(" to 12.9 mm: no mill"), "{left:?}");
    let by: f64 = left[0].split(' ').nth(2).unwrap().parse().unwrap();
    assert!((0.3..=0.8).contains(&by), "{left:?}");
}

/// How much is counted from where the mill stops, also with a mill beside it that never goes in.
#[test]
fn how_much_too_early_a_cut_ends() {
    let part = part();
    let early = |low: f64, tools: &[&str]| -> f64 {
        let file = file_of(&in_a(BarShape::Round, Far::Chuck(15.0), 12.0, &part, low, tools)).unwrap();
        assert!(!file.warnings.iter().any(|line| line.contains(" is left ")), "{:?}", file.warnings);
        let line = file.warnings.iter().find(|line| line.starts_with("The cut ends ")).unwrap_or_else(|| panic!("{:?}", file.warnings));
        line.split(' ').nth(3).unwrap().parse().unwrap()
    };
    let (one, further) = (early(71.0, &["ball 2"]), early(74.0, &["ball 2"]));
    assert!((further - one - 3.0).abs() < 0.3, "{one} {further}");
    assert_eq!(early(71.0, &["flat 3", "ball 2"]), one);
}

/// The words of a lathe profile do not hold here.
#[test]
fn another_part_in_the_way_is_said() {
    let part = part();
    let mut scene = scene(&part, 12.0, &["ball 2"]).with(&part, LOW + 10.5, [0.0; 2]);
    scene.p.steps = vec![grooves("x", middles(&part), &["ball 2"])];
    assert_eq!(file_of(&scene).unwrap_err(), ["\"part2.step\" is in the way: this step would cut it as it goes along the grooves of \"part1.step\". Move one of them along the bar."]);
}

/// Straight grooves are cut with the bar standing, and turned to between the cuts: what stays on
/// the part is looked for as after any step that turns it.
#[test]
fn a_list_of_straight_grooves_is_checked_round_the_bar() {
    let part = on(|_| R, SHORT, 2, Section::Ball(1.0), 0.4, f64::INFINITY);
    let scene = scene(&part, 12.0, &["ball 2"]);
    let mut maps = maps_of(&scene.p, &[(1, part.clone())]);
    give_round(&mut maps, &scene.p, &part, &scene.p.design.as_ref().unwrap().models[0]);
    let t = timeline_given(&scene.p, &mut Cache::default(), Some(&maps), &scene.parts).unwrap();
    assert!(t.steps[0].segments.iter().all(|s| s.turns.is_none()) && t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
    assert!(t.models[0].round.left_round.is_some());
}

/// Faces a profile above cut alone are not counted: the file is that of the bar as it was.
#[test]
fn picked_faces_above_are_not_counted() {
    let part = part();
    let mut scene = scene(&part, 12.0, &["ball 2"]);
    let bare = file_of(&scene).unwrap();
    let faces = Faces { moves: Moves::Round, picked: vec![pick(&part, 0..200)] };
    scene.p.steps.insert(0, lathe("faces", |task| task.faces = Some(faces.clone())));
    let file = file_of(&scene).unwrap();
    assert_eq!(file.program.moves, bare.program.moves);
}

/// In a list the cut meets nothing it should not, and is the same file each time. Saved alone,
/// it and the parting off below it say what they were checked with.
#[test]
fn in_a_list() {
    let part = part();
    let mut scene = scene(&part, 12.0, &["flat 1", "ball 2"]);
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    scene.p.steps.push(part_off("off", |_| ()));
    let list = || {
        let mut cache = Cache::default();
        let t = timeline_given(&scene.p, &mut cache, None, &scene.parts).unwrap();
        assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.steps.iter().map(|went| (&went.errors, &went.problems)).collect::<Vec<_>>());
        let of = |ids: &[&str], cache: &mut Cache| export_given(&scene.p, &ids.iter().map(|id| id.to_string()).collect::<Vec<_>>(), cache, &scene.parts).unwrap();
        for (id, above) in [("x", "\"turned\""), ("off", "\"turned\" and \"x\"")] {
            let warnings = of(&[id], &mut cache).warnings;
            assert!(warnings.iter().any(|line| line.starts_with(&format!("{id}: {above} above ")) && line.contains("was checked as if")), "{warnings:?}");
        }
        of(&["turned", "x", "off"], &mut cache).gcode
    };
    assert_eq!(list(), list());
}

/// The step goes round through the file, and one of the version before reads as it is.
#[test]
fn in_the_project_file() {
    let mut scene = scene(&part(), 12.0, &["ball 2"]);
    let written = project_to_file_json(&scene.p);
    assert!(written.contains("\"type\": \"grooves\"") && !written.contains("twice"));
    assert_eq!(project_from_file_json(&written).unwrap(), scene.p);
    scene.p.steps = vec![lathe("turned", |_| ())];
    let now = project_to_file_json(&scene.p);
    let before = now.replace("\"formatVersion\": 35", "\"formatVersion\": 33");
    assert_ne!(now, before);
    assert_eq!(project_from_file_json(&before).unwrap(), scene.p);
    for (ridge, picked) in [(0.001, 1.0), (0.6, 1.0), (0.02, f64::NAN)] {
        let mut step = grooves("x", vec![[picked; 3]], &["ball 2"]);
        let Task::Grooves(task) = &mut step.task else { panic!() };
        task.ridge = ridge;
        scene.p.steps = vec![step];
        assert!(scene.p.validate().is_err());
    }
}
