//! How far the axis lies below the collet with Z fully up, which older files
//! and machines hold as `axisBelowTop`: nothing asks it. A bar is cut with it
//! nowhere, what holds the bar is kept off all the same, and a file that has it
//! is read as if it had not.

use serde_json::{json, Value};

use super::no_walls::with_walls;
use super::reach_scene::{bar_of, cut, step_says, Far, Lies};
use super::round::{rect, round_bar};
use super::run::{all_round, turned_bar};
use super::slant::facing;
use super::*;
use crate::build::{build, Part};
use crate::project::{project_from_file_json, project_to_file_json, Machine, PROJECT_FORMAT_VERSION};
use crate::timeline::timeline;
use crate::turn::refusals;

/// A rectangular bar cut at every quarter angle and faced at a slant, and a
/// round one cut at two angles.
fn bars() -> [Project; 2] {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let round = round_bar(40.0, vec![rect([20.0, 14.0, 40.0, 25.0])], vec![pocket("cut", 0, 4.0), to("t180", 180.0), pocket("side", 0, 3.0)]);
    [turned_bar(steps), round]
}

/// The one file of the list, the same twice, no step of it refused.
fn file_of(p: &Project) -> String {
    let once = || {
        let t = timeline(p).unwrap();
        assert!(t.files.len() == 1 && t.files[0].complete && t.files[0].errors.is_empty(), "{:?}", t.files[0].errors);
        t.files[0].built.as_ref().unwrap().gcode.clone()
    };
    let gcode = once();
    assert_eq!(gcode, once());
    gcode
}

#[test]
fn a_bar_is_cut_with_the_height_nowhere() {
    for p in bars() {
        assert!(!project_to_file_json(&p).contains("axisBelowTop"));
        for (at, step) in p.steps.iter().enumerate() {
            assert_eq!(refusals(&p, at), Vec::<String>::new());
            if step.task.cuts() {
                let built = build(&p, &step.id, Part::Pocket).unwrap();
                assert_eq!(built.gcode, build(&p, &step.id, Part::Pocket).unwrap().gcode);
            }
        }
        file_of(&p);
    }
}

/// Of the version of now and of an older one, whatever is there: a height that
/// was typed, one that was refused then, and no number at all. No file is
/// refused for it, the G-code is that of the file without it, and it is not
/// written back.
#[test]
fn a_file_with_the_height_is_read_as_one_without() {
    for p in bars() {
        let plain: Value = serde_json::from_str(&project_to_file_json(&p)).unwrap();
        let (never, gcode) = (project_from_file_json(&plain.to_string()).unwrap(), file_of(&p));
        for (version, height) in [(PROJECT_FORMAT_VERSION, json!(81.0)), (28, json!(1.0)), (25, json!(120.0)), (PROJECT_FORMAT_VERSION, json!(-3)), (PROJECT_FORMAT_VERSION, json!("81")), (28, json!([1])), (28, Value::Null)] {
            let mut old = plain.clone();
            if version < PROJECT_FORMAT_VERSION {
                super::was::as_older_files_say_it(&mut old, 0.0, 0.0);
            }
            old["formatVersion"] = json!(version);
            old["project"]["machine"]["axis"]["axisBelowTop"] = height.clone();
            let read = project_from_file_json(&old.to_string()).unwrap();
            assert_eq!(read, never, "{version} {height}");
            assert_eq!(project_to_file_json(&read), project_to_file_json(&never));
            assert_eq!(file_of(&read), gcode);
        }
    }
}

/// A machine by itself, as the page keeps it, and one whose axis says nothing
/// else.
#[test]
fn a_machine_with_the_height_is_read_as_one_without() {
    let machine = turned_bar(Vec::new()).machine;
    let mut old = serde_json::to_value(&machine).unwrap();
    old["axis"]["axisBelowTop"] = json!(81.0);
    let read: Machine = serde_json::from_value(old).unwrap();
    assert_eq!(read, machine);
    assert!(!serde_json::to_string(&read).unwrap().contains("axisBelowTop"));
    let mut alone = serde_json::to_value(&machine).unwrap();
    alone["axis"] = json!({ "axisBelowTop": 81.0 });
    let read: Machine = serde_json::from_value(alone).unwrap();
    assert_eq!(read.axis, Some(MachineAxis::default()));
    assert_eq!(serde_json::to_value(&read).unwrap()["axis"], json!({}));
}

/// Beside each thing that holds a bar, on each way it lies: the housing too low
/// over it with the bit there is, and the collet past its wall, are refused. A
/// longer bit clears the housing, and none the wall. The tip is 7 over the axis.
#[test]
fn what_holds_the_bar_is_kept_off_with_no_height_typed() {
    with_walls(|| {
        for lies in [Lies::Flat, Lies::OnEdge, Lies::Round] {
            for (far, held, beside, past, what) in [
                (Far::Free, None, [8.0, 12.0], [2.0, 6.0], "the chuck's jaws"),
                (Far::Tailstock, None, [134.0, 138.0], [141.0, 145.0], "the tailstock"),
                (Far::Chuck, None, [125.0, 129.0], [132.0, 136.0], "the second chuck's jaws"),
                (Far::Chuck, Some(HeldOn::Tip), [8.0, 12.0], [2.0, 6.0], "the chuck's jaws"),
            ] {
                let at = |out: f64, way: [f64; 2]| step_says(&cut(&bar_of(lies, far, held, out), lies, way, lies.axis() - 7.0));
                let [why] = at(8.0, beside).try_into().unwrap();
                assert!(why.starts_with("The housing over ") && why.contains(what), "{lies:?} {far:?}: {why}");
                assert_eq!(at(60.0, beside), Vec::<String>::new(), "{lies:?} {far:?}");
                for out in [8.0, 60.0] {
                    let [why] = at(out, past).try_into().unwrap();
                    assert!(why.contains(what) && why.contains("no move goes"), "{lies:?} {far:?}: {why}");
                }
            }
        }
    });
}
