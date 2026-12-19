//! The files of a list with a turn, as the list makes them, each held by
//! itself: side 1's files, which no change to a later side's grid may move,
//! apart from those after the turn. A step that reads the stock is built in
//! the list on the stock as it stands when the list gets to it, as the page
//! builds it.

use super::scenes::{scene, Scene};
use super::{case_name, every_case, pin, Over, Size};
use crate::build::Built;
use crate::timeline::{timeline_given, Cache, Timeline};

/// What a file says, as text: its name, its G-code as written, what it
/// says before cutting, its warnings and its notes.
fn built_text(out: &mut String, built: &Built) {
    out.push_str(&format!("name {}\n", built.file_name));
    for (heading, lines) in [("before", &built.before), ("warnings", &built.warnings), ("notes", &built.notes)] {
        out.push_str(&format!("{heading}\n"));
        for line in lines {
            out.push_str(&format!("  {line}\n"));
        }
    }
    out.push_str("gcode\n");
    out.push_str(&built.gcode);
}

/// The list's files of a case, each a text named by its place in the list
/// and its side (`2-side-2`), and the second file of each inlay, or of pin
/// holes the board under the material, as the list has it (`part-<step>`).
pub(super) fn texts(kind: &str, size: Size, over: Over) -> Vec<(String, String)> {
    let Scene { p, parts, .. } = scene(kind, size, over);
    let t = timeline_given(&p, &mut Cache::default(), None, &parts).unwrap_or_else(|e| panic!("{e:?}"));
    named(&format!("files/{}", case_name(kind, size, over)), &p, &t)
}

fn named(case: &str, p: &crate::project::Project, t: &Timeline) -> Vec<(String, String)> {
    let sides = crate::turn::side_numbers(p);
    let mut out = Vec::new();
    for (n, file) in t.files.iter().enumerate() {
        let first = p.steps.iter().position(|s| s.id == file.step_ids[0]).unwrap();
        let mut text = format!("steps {}\ncomplete {}\n", file.step_ids.join(" "), file.complete);
        text.push_str("errors\n");
        for e in &file.errors {
            text.push_str(&format!("  {e}\n"));
        }
        text.push_str("problems\n");
        for problem in &file.problems {
            text.push_str(&format!("  {}: {}\n", problem.line, problem.message));
        }
        match &file.built {
            Some(built) => built_text(&mut text, built),
            None => text.push_str("no file\n"),
        }
        out.push((format!("{case}/{}-side-{}", n + 1, sides[first]), text));
    }
    for part in &t.parts {
        let mut text = String::from("errors\n");
        for e in &part.errors {
            text.push_str(&format!("  {e}\n"));
        }
        text.push_str("problems\n");
        for problem in &part.problems {
            text.push_str(&format!("  {}: {}\n", problem.line, problem.message));
        }
        if let Some(built) = &part.built {
            built_text(&mut text, built);
        }
        out.push((format!("{case}/part-{}", part.step_id), text));
    }
    out
}

fn pin_files(kind: &str, size: Size, over: Over) {
    pin(&format!("files/{}", case_name(kind, size, over)), texts(kind, size, over));
}

every_case!(super::pin_files: rest, stands, facing, locate, down_to_part, typed_start);
