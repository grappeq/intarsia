//! What refuses the step, what it warns of, and how it stands in the project's file and its list.

use super::super::picked_faces::pick;
use super::super::turning_tasks::{lathe, part_off};
use super::*;
use crate::lathe::faces::{Faces, Moves};
use crate::parts::Parts;
use crate::project::{project_from_file_json, project_to_file_json};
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
    assert_eq!(file.warnings, ["Up to 1 mm is left from 9.2 to 10.8 mm: the part is deeper there than its grooves."]);
}

/// The far end of the part is close to a second chuck, whose jaws the mill does not come near.
#[test]
fn a_cut_that_what_holds_the_bar_stops_is_said() {
    let part = part();
    let near = in_a(BarShape::Round, Far::Chuck(15.0), 12.0, &part, 64.0, &["ball 2"]);
    let file = holds(&near, &moved(&part, 64.0), None);
    assert!(file.warnings.iter().any(|line| line.starts_with("The cut ends ") && line.ends_with(" mm early at the grooves' far end: what holds the bar or another part is in the way there.")), "{:?}", file.warnings);
    let clear = in_a(BarShape::Round, Far::Chuck(15.0), 12.0, &part, LOW, &["ball 2"]);
    assert_eq!(holds(&clear, &moved(&part, LOW), None).warnings, [""; 0]);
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
    let before = now.replace("\"formatVersion\": 34", "\"formatVersion\": 33");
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
