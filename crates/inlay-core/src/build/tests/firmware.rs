//! The firmware a file needs that calls a wound angle back, said in its header and before
//! a run, and by no other file.

use super::part_off_cut::list;
use super::turning_tasks::Far;
use super::*;
use crate::axis::{BEFORE_RUN, NEWER_FIRMWARE};
use crate::post::carvera::{comment_line, lint_on_axis};
use crate::timeline::{export_given, timeline_given, Cache};

/// In the header first of what is to be done before a run, and first of those lines; or
/// nowhere. As the text of the file has the line that asks it.
fn said_as_asked(file: &Built, winds: bool, what: &str) {
    assert_eq!(file.gcode.lines().any(|line| line == "G92.4 A0 S0"), winds, "{what}");
    let header: Vec<&str> = file.gcode.lines().take_while(|line| line.starts_with('(')).collect();
    let line = comment_line(NEWER_FIRMWARE);
    assert_eq!(line, format!("({NEWER_FIRMWARE})"));
    assert_eq!(file.gcode.lines().filter(|one| *one == line).count(), usize::from(winds), "{what}");
    assert_eq!(file.before.iter().filter(|one| one.contains(NEWER_FIRMWARE)).count(), usize::from(winds), "{what}");
    let order = header.iter().position(|one| *one == "(Before a run, in this order)").unwrap();
    let next = comment_line(BEFORE_RUN[0]);
    if winds {
        assert_eq!((header[order + 1], header[order + 2]), (line.as_str(), next.as_str()), "{what}");
        assert_eq!([&file.before[0], &file.before[1]], [NEWER_FIRMWARE, BEFORE_RUN[0]], "{what}");
    } else {
        assert_eq!((header[order + 1], file.before[0].as_str()), (next.as_str(), BEFORE_RUN[0]), "{what}");
    }
    // What the bits' lines say is still put in the header, after the rest of it.
    assert!(header.last().unwrap().starts_with("(T") && header.last().unwrap().contains("stick out"), "{what}: {header:?}");
    assert_eq!(lint_on_axis(&file.gcode), [""; 0], "{what}");
}

/// A profile, a flat at a slant and a parting off: each by itself, all in the list's one
/// file, and some of them.
#[test]
fn a_file_that_calls_the_angle_back_says_the_firmware_it_needs() {
    let (scene, ..) = list(Far::Tailstock, 2.0);
    let ids: Vec<(String, bool)> = scene.p.steps.iter().filter(|step| step.task.cuts()).map(|step| (step.id.clone(), step.task.cuts_while_turning())).collect();
    assert_eq!(ids.iter().map(|(_, winds)| *winds).collect::<Vec<_>>(), [true, false, true]);
    let mut cache = Cache::default();
    let t = timeline_given(&scene.p, &mut cache, None, &scene.parts).unwrap();
    let of = |file: &crate::timeline::Timeline| file.files[0].built.clone().unwrap();
    said_as_asked(&of(&t), true, "the list");
    assert_eq!(of(&timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap()), of(&t));
    for (id, winds) in &ids {
        said_as_asked(&build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).unwrap(), *winds, id);
        said_as_asked(&export_given(&scene.p, &[id.clone()], &mut cache, &scene.parts).unwrap(), *winds, id);
    }
    for some in [&ids[..2], &ids[1..], &ids[..]] {
        let some: Vec<String> = some.iter().map(|(id, _)| id.clone()).collect();
        said_as_asked(&export_given(&scene.p, &some, &mut cache, &scene.parts).unwrap(), true, "some");
    }
    // The last two stand after one turn.
    let last: Vec<String> = ids[1..].iter().map(|(id, _)| id.clone()).collect();
    said_as_asked(&build_combined_given(&scene.p, &last, &scene.parts).unwrap(), true, "combined");
}
