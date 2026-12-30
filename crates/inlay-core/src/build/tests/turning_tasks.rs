//! The two steps that turn the bar in their cuts, in the file and in the list,
//! and the scene the tests of each are made in.

use std::rc::Rc;

use super::*;
use crate::axis::tests::{over_the_bit, typed};
use crate::axis::{Bar, BarShape, FarEnd, Held, SetUpOn};
use crate::build::{build_listed, Lathe, PartOff};
use crate::lathe::tests::shapes::{test_part, turned};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{project_from_file_json, project_to_file_json, Layer, PlacedModel, Up, PROJECT_FORMAT_VERSION};
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline, timeline_given, timeline_with, Cache};
use crate::turn::tests::{board, pocket, step};
use crate::turn::Turn;

/// How long the bar is out of the chuck and how thick, and where the part's low end
/// is in it.
pub(super) const BAR: [f64; 2] = [100.0, 30.0];
pub(super) const LOW: f64 = 30.0;

/// How a bar's far end is held, so much of it in a second chuck.
#[derive(Clone, Copy)]
pub(super) enum Far {
    Free,
    Tailstock,
    Chuck(f64),
}

/// A bar with parts in it, and the parts at hand.
pub(super) struct Scene {
    pub(super) p: Project,
    pub(super) parts: Parts,
}

impl Scene {
    /// Of a round bar or a square one with no part in it.
    pub(super) fn bar(shape: BarShape, far: Far) -> Scene {
        Scene::bar_of(shape, far, BAR)
    }

    /// The same, so long and so thick.
    pub(super) fn bar_of(shape: BarShape, far: Far, [long, thick]: [f64; 2]) -> Scene {
        let mut p = board(Vec::new());
        p.base.thickness = thick;
        p.machine.axis = Some(typed());
        let mut bar = Bar { shape, ..Bar::default() };
        let mut free = long;
        match far {
            Far::Free => {}
            Far::Tailstock => bar.far_end = Some(SetUpOn::Tailstock),
            Far::Chuck(holds) => {
                let axis = p.machine.axis.as_mut().unwrap();
                (axis.far_end, axis.far_chuck_diameter) = (Some(FarEnd::Chuck), axis.chuck_diameter);
                (bar.far_end, free) = (Some(SetUpOn::Chuck), long - holds);
            }
        }
        p.base.held = Held::Axis(bar);
        over_the_bit(&mut p, 3.0, 40.0, 3.0);
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = (free, thick);
        design.layers = vec![Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None }];
        p.validate().unwrap();
        Scene { p, parts: Parts::none() }
    }

    /// With the triangles of a part, its own axis X, set so that its axis is
    /// `off` the bar's and its low end at `low`; its id is the next from 1.
    pub(super) fn with(mut self, triangles: &[Triangle], low: f64, off: [f64; 2]) -> Scene {
        let half = self.p.base.thickness / 2.0;
        let design = self.p.design.as_mut().unwrap();
        let id = design.models.len() as u32 + 1;
        let least = |k: usize| triangles.iter().flatten().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let placed = PlacedModel {
            id,
            fingerprint: format!("{id}").repeat(64),
            name: format!("part{id}.step"),
            body: None,
            up: Up::PlusZ,
            tilt: None,
            scale: 1.0,
            turn: 0.0,
            at: [low, half + off[0] + least(1)],
            lift: half + off[1] + least(2),
            size: [1.0; 3],
        };
        let placed = crate::parts::sized(triangles, &placed);
        design.layers.push(Layer { id: id + 10, name: placed.name.clone(), hidden: false, locked: true, color: None, model: Some(id) });
        self.parts.insert(id, Rc::new(crate::parts::placed(triangles, &placed)));
        design.models.push(placed);
        self.p.validate().unwrap();
        self
    }

    pub(super) fn steps(mut self, steps: Vec<Step>) -> Scene {
        self.p.steps = steps;
        self.p.validate().unwrap();
        self
    }

    /// Why step `id` gives no file, the lines of it; of a step that gives one what
    /// it warns of, but for what the mills leave on the part and how far the bar
    /// sticks out: `lathe_finished` asks after those.
    pub(super) fn why(&self, id: &str) -> Vec<String> {
        let of_the_finish = |line: &String| ["Groove at ", "Corner at ", "One more place "].iter().any(|start| line.starts_with(start)) || line.contains(" sticks out ");
        build_listed(&self.p, id, Part::Pocket, None, None, &self.parts).map_or_else(|why| why, |built| built.warnings.into_iter().filter(|line| !of_the_finish(line)).collect())
    }
}

/// The turned part of the geometry's tests, 58 long and 12 across, on the axis
/// of a bar on the tailstock.
pub(super) fn scene(steps: Vec<Step>) -> Scene {
    Scene::bar(BarShape::Round, Far::Tailstock).with(&turned(&test_part(), 36), LOW, [0.0; 2]).steps(steps)
}

pub(super) fn lathe(id: &str, change: impl Fn(&mut Lathe)) -> Step {
    let mut task = Lathe { clearing_tool_ids: vec!["t-endmill".into()], ..Lathe::new(1) };
    change(&mut task);
    step(id, Vec::new(), Task::Lathe(task))
}

pub(super) fn part_off(id: &str, change: impl Fn(&mut PartOff)) -> Step {
    let mut task = PartOff { tool_id: Some("t-endmill".into()), ..PartOff::new(1) };
    change(&mut task);
    step(id, Vec::new(), Task::PartOff(task))
}

pub(super) fn to(id: &str, degrees: f64) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::to(degrees).unwrap()))
}

/// What is said of a step that is refused nothing.
pub(super) const NOTHING: [&str; 0] = [];

/// Both kinds, each with every field said and with none that can be left out.
fn both() -> Scene {
    scene(vec![
        lathe("whole", |_| ()),
        lathe("said", |task| {
            (task.from, task.to) = (Some(8.0), Some(31.5));
            task.clearing_tool_ids.push("t-endmill".into());
            (task.allowance, task.ridge, task.neck) = (0.3, 0.05, 4.0);
        }),
        part_off("off", |task| task.neck = 0.0),
    ])
}

/// Made by [`both`] when version 31 came, 10 mm of the bar in the chuck, and never
/// written again.
#[test]
fn a_file_of_version_31_with_both_steps_goes_round() {
    let v31 = include_str!("../../../tests/fixtures/project-v31-turning.json");
    let project = project_from_file_json(v31).unwrap();
    let mut want = both().p;
    crate::axis::tests::was::shorten(&mut want, 10.0, 0.0);
    assert_eq!(project, want);
    let v31_now = crate::axis::tests::was::said_from_the_tips(v31);
    assert_eq!(project_to_file_json(&project).trim(), v31_now.replace("\"formatVersion\": 31", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}")).trim());
    let file: serde_json::Value = serde_json::from_str(v31).unwrap();
    let task = |i: usize| file["project"]["steps"][i]["task"].clone();
    assert_eq!(task(0), serde_json::json!({ "type": "lathe", "model": 1, "clearingToolIds": ["t-endmill"], "allowance": 0.2, "ridge": 0.02, "neck": 2.0 }));
    assert_eq!(task(1), serde_json::json!({ "type": "lathe", "model": 1, "from": 8.0, "to": 31.5, "clearingToolIds": ["t-endmill", "t-endmill"], "allowance": 0.3, "ridge": 0.05, "neck": 4.0 }));
    assert_eq!(task(2), serde_json::json!({ "type": "part_off", "model": 1, "toolId": "t-endmill", "neck": 0.0 }));
}

/// What a step leaves out is its default.
#[test]
fn what_is_left_out_is_the_default() {
    let read = |json: &str| serde_json::from_str::<Task>(json).unwrap();
    assert_eq!(read(r#"{"type":"lathe","model":4}"#), Task::Lathe(Lathe { model: 4, from: None, to: None, clearing_tool_ids: vec![], allowance: 0.2, ridge: 0.02, neck: 2.0, faces: None }));
    assert_eq!(read(r#"{"type":"part_off","model":4}"#), Task::PartOff(PartOff { model: 4, tool_id: None, neck: 2.0, end: Default::default() }));
}

/// A file of version 29 or 30 is read as it was, and written with the new number.
#[test]
fn a_file_of_an_earlier_version_reads_as_it_did() {
    let p = scene(vec![pocket("a", 0, 3.0)]).p;
    let now = project_to_file_json(&p);
    for version in [29, 30] {
        let mut before: serde_json::Value = serde_json::from_str(&now).unwrap();
        crate::axis::tests::was::as_older_files_say_it(&mut before, 0.0, 0.0);
        before["formatVersion"] = version.into();
        let before = before.to_string();
        assert_eq!(project_from_file_json(&before).unwrap(), p);
        assert_eq!(project_to_file_json(&project_from_file_json(&before).unwrap()), now);
    }
}

/// Version 30 brought the step that finishes to the model and no step that turns the
/// bar: its sample is read with the one and none of the other. With one that turns the
/// bar put to it the file says the version of now.
#[test]
fn a_file_of_version_30_holds_a_finishing_step_and_none_that_turns_the_bar() {
    let v30 = include_str!("../../../tests/fixtures/project-v30-finish.json");
    assert!(v30.contains("\"formatVersion\": 30"));
    let mut p = project_from_file_json(v30).unwrap();
    assert!(p.steps.iter().any(|step| matches!(step.task, Task::Finish(_))));
    assert!(!p.steps.iter().any(|step| step.task.cuts_while_turning()));
    let part = p.design.as_ref().unwrap().models[0].id;
    p.steps.push(lathe("round", |task| task.model = part));
    let now = project_to_file_json(&p);
    assert!(now.contains("\"formatVersion\": 34"));
    assert_eq!(project_from_file_json(&now).unwrap(), p);
}

#[test]
fn numbers_out_of_their_range_are_refused_as_they_are_read() {
    let refused = |step: Step, says: &str| {
        let mut p = scene(Vec::new()).p;
        p.steps = vec![step];
        let why = p.validate().unwrap_err();
        assert!(why.contains(says), "{why}");
    };
    for wrong in [-0.1, f64::NAN, f64::INFINITY, 100_001.0] {
        refused(lathe("l", |task| task.from = Some(wrong)), "begins and ends must be from 0 to 100000 mm");
        refused(lathe("l", |task| task.to = Some(wrong)), "begins and ends must be from 0 to 100000 mm");
    }
    for wrong in [-0.1, 2.1, f64::NAN] {
        refused(lathe("l", |task| task.allowance = wrong), "for the finish must be from 0 to 2 mm");
    }
    for wrong in [0.0, 0.004, 0.6, f64::NAN] {
        refused(lathe("l", |task| task.ridge = wrong), "the ridge a lathe profile leaves on slopes must be from 0.005 to 0.5 mm");
    }
    for wrong in [0.0, 0.4, 51.0, f64::NAN] {
        refused(lathe("l", |task| task.neck = wrong), "the neck a lathe profile leaves at a held end must be from 0.5 to 50 mm");
    }
    for wrong in [-1.0, 0.4, 51.0, f64::NAN] {
        refused(part_off("o", |task| task.neck = wrong), "the neck left by parting off must be 0, or from 0.5 to 50 mm");
    }
}

/// A list is laid from the axis from its first stock on with either kind in it,
/// wherever in the list; with it suppressed files and stocks are to the byte those
/// of the list without it.
#[test]
fn a_list_with_one_is_laid_from_the_axis_and_one_with_it_suppressed_is_as_it_was() {
    // Its drawn shape 0 off the jaws.
    let placed = |steps: Vec<Step>| {
        let mut p = scene(steps).p;
        p.design.as_mut().unwrap().regions[0].outer = vec![[17.0, 8.0], [36.0, 11.0], [29.0, 22.0]];
        p
    };
    let others = || vec![pocket("a", 0, 3.0), to("t", 180.0), pocket("b", 1, 2.0)];
    for (what, at) in [(lathe("x", |_| ()), 0), (lathe("x", |_| ()), 3), (part_off("x", |_| ()), 3)] {
        let list = |suppressed: bool| {
            let mut steps = others();
            steps.insert(at, Step { suppressed, ..what.clone() });
            placed(steps)
        };
        let mut cache = Cache::default();
        for suppressed in [false, true, false] {
            let p = list(suppressed);
            assert_eq!(crate::turn::laid_from_the_axis(&p), !suppressed);
            assert!(!crate::turn::has_slant(&p));
            let t = timeline_with(&p, &mut cache, None).unwrap();
            for index in (0..p.steps.len()).filter(|i| p.steps[*i].id != "x") {
                assert_eq!(stock_after(&cache, &p, index).unwrap().laid_from_the_axis(), !suppressed, "{index}");
            }
            // The same from the cache as with none.
            for went in t.steps.iter().filter(|went| went.step_id != "x") {
                assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
            }
            let fresh = timeline(&p).unwrap();
            assert_eq!(t.snapshots, fresh.snapshots);
            assert_eq!(t.files, fresh.files);
        }
        // A suppressed step counts in a file's number, so a pocket stands there.
        let mut steps = others();
        steps.insert(at, Step { suppressed: true, ..pocket("x", 1, 1.0) });
        let without = placed(steps);
        let (off, without) = (timeline(&list(true)).unwrap(), timeline(&without).unwrap());
        assert_eq!(off.snapshots.last(), without.snapshots.last());
        assert!(!without.files.is_empty());
        let gcode = |t: &crate::timeline::Timeline| t.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect::<Vec<_>>();
        assert_eq!(gcode(&off), gcode(&without));
        let bare = placed(others());
        for id in ["a", "b"] {
            let gcode = |p: &Project| build_listed(p, id, Part::Pocket, None, None, &Parts::none()).unwrap().gcode;
            assert_eq!(gcode(&list(true)), gcode(&bare));
        }
    }
}

/// An inlay alone has a second part.
#[test]
fn neither_step_has_a_second_part() {
    for step in [lathe("x", |_| ()), part_off("x", |_| ())] {
        let scene = scene(vec![step]);
        assert!(build_listed(&scene.p, "x", Part::Plug, None, None, &scene.parts).is_err());
    }
}

/// Its part is asked for, and where it is not at hand that is what is said, and
/// said no longer once it is.
#[test]
fn the_part_is_asked_for_and_its_lack_is_said() {
    for step in [lathe("x", |task| task.to = Some(8.0)), part_off("x", |_| ())] {
        // A thin bar: the list cuts the profile from it.
        let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [60.0, 14.0]).with(&turned(&[[0.0, 6.0], [20.0, 6.0]], 36), 20.0, [0.0; 2]).steps(vec![step]);
        assert_eq!(crate::parts::wanted(&scene.p), [1]);
        let none = Parts::none();
        let why = build_listed(&scene.p, "x", Part::Pocket, None, None, &none).map(|_| ()).unwrap_err();
        assert_eq!(why, [none.why_not(&scene.p.design.as_ref().unwrap().models[0])]);
        let mut cache = Cache::default();
        assert_eq!(timeline_given(&scene.p, &mut cache, None, &none).unwrap().steps[0].errors, why);
        let t = timeline_given(&scene.p, &mut cache, None, &scene.parts).unwrap();
        assert_eq!(t.steps[0].errors, [""; 0]);
        assert!(t.files[0].built.is_some());
    }
}

/// Refused with the part at hand and without.
#[test]
fn neither_is_of_the_bed_nor_of_a_part_that_is_not_there() {
    for (step, gone) in [(lathe("x", |_| ()), lathe("x", |task| task.model = 7)), (part_off("x", |_| ()), part_off("x", |task| task.model = 7))] {
        let mut on_bed = scene(vec![step]);
        on_bed.p.base.held = Held::Bed;
        assert!(on_bed.why("x").contains(&crate::build::NEEDS_THE_AXIS.to_string()), "{:?}", on_bed.why("x"));
        assert!(!crate::turn::laid_from_the_axis(&on_bed.p));
        let gone = scene(vec![gone]);
        assert_eq!(gone.why("x"), [crate::build::NO_PART]);
        assert!(crate::parts::wanted(&gone.p).is_empty());
    }
}

#[test]
fn only_a_flat_end_mill_turns() {
    let set = |id: Option<&str>| {
        let ids: Vec<String> = id.map(String::from).into_iter().collect();
        [lathe("x", |task| task.clearing_tool_ids = ids.clone()), part_off("x", |task| task.tool_id = ids.first().cloned())]
    };
    for (id, says) in [(None, "Choose a flat end mill."), (Some("t-vbit"), "is not a flat end mill."), (Some("t-gone"), "The chosen tool is missing from the project. Choose a flat end mill again.")] {
        for step in set(id) {
            let mut scene = scene(Vec::new());
            // A file may name a tool it does not hold; the page mends it.
            scene.p.steps = vec![step];
            let why = scene.why("x");
            assert!(why.len() == 1 && why[0].contains(says), "{why:?}");
        }
    }
}

/// Nothing of the part is cut once it is parted off: not turned, not parted off
/// again, and none of what lies over it.
#[test]
fn a_part_is_not_cut_after_its_parting_off() {
    // A second part past the first, from 92 to 98, away from the drawn shapes.
    let two = |steps: Vec<Step>| Scene::bar(BarShape::Round, Far::Tailstock).with(&turned(&test_part(), 36), LOW, [0.0; 2]).with(&turned(&[[0.0, 6.0], [6.0, 6.0]], 36), 92.0, [0.0; 2]).steps(steps);
    let after = |step: Step| two(vec![part_off("off", |_| ()), step]).why("x").join(" ");
    let late = "\"part1.step\" is parted off by \"off\" above, and nothing of it is cut after that: move this step above it.";
    assert!(after(lathe("x", |_| ())).contains(late));
    assert!(after(part_off("x", |_| ())).contains("\"part1.step\" is parted off already, by \"off\" above."));
    // Drawn from 40 to 55, over the part, and from 5 to 35, over its low end.
    assert!(after(pocket("x", 1, 2.0)).contains(late));
    assert!(after(pocket("x", 0, 2.0)).contains(late));
    // All of the bar.
    let facing = Task::Facing { above: 0.0, above_auto: false, depth: 1.0, start_depth: 0.0, margin: 0.0, margin_auto: false, tool_id: Some("t-endmill".into()), pattern: Default::default(), direction: Default::default(), stop: Default::default(), stop_past: 0.0 };
    assert!(after(step("x", vec![], facing)).contains(late));
    // The other part is not cut free.
    assert!(!after(lathe("x", |task| task.model = 2)).contains("parted off"));
    // Above it, and with the parting off suppressed, it is cut as ever.
    // Not as far as its far end, where the neck would come too near the other part.
    let mut above = two(vec![lathe("x", |task| task.to = Some(50.0)), part_off("off", |_| ())]);
    assert_eq!(above.why("x"), NOTHING);
    above.p.steps.reverse();
    assert!(above.why("x").join(" ").contains(late));
    above.p.steps[0].suppressed = true;
    assert_eq!(above.why("x"), NOTHING);
}

/// A shape beside the part is cut after it, and one whose contour's mill
/// reaches into it is not.
#[test]
fn a_contour_beside_a_parted_off_part_counts_with_its_mill() {
    for (end, refused) in [(24.0, false), (26.5, false), (27.5, true)] {
        let mut scene = scene(vec![part_off("off", |_| ()), crate::turn::tests::contour("x", 0, vec![])]);
        scene.p.design.as_mut().unwrap().regions[0].outer = vec![[15.0, 12.0], [end, 9.0], [end, 20.0]];
        let why = crate::turn::refusals(&scene.p, 1).join(" ");
        assert_eq!(why.contains("is parted off by"), refused, "{end}: {why}");
    }
}
