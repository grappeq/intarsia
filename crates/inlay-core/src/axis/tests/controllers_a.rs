//! How the community Controller tells a file for the 4th axis, against what the
//! post writes: every file of a bar on the axis is taken as one, by its first
//! turn, and no file of a project on the bed is.
//!
//! The rule, as `docs/design/setups-plan.md` has it from the Controller's code
//! (commit `88734e3`, `CNC.py`, `has_4axis`): "a file is for the 4th axis when
//! it has an A word outside a comment, and by nothing else". The plan does not
//! give the code itself: not how a comment is told, whether a small `a` counts,
//! nor whether a number has to follow. So each way of reading the rule is
//! written down here, and every file is held against all of them: they are to
//! agree on it. Its reading of the whole file or up to a place is not said
//! either: the first line with an A is asked to be the file's first turn, before
//! anything is cut.

use super::no_walls::no_walls;
use super::rapids_drawn::{drawn, of_kind, KINDS, NARROW, ROUND};
use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN};
use super::slant_tied::{drilling, held, held_from, tied, with, Way, PLAIN};
use super::*;
use crate::build::{build, Built, Part};
use crate::timeline::{export, timeline, Cache};
use crate::turn::tests::flat::{turn_to, BAR};
use crate::turn::Face;

/// What is left of a line without its comments, by each way to tell one.
const OUTSIDE: [(&str, fn(&str) -> String); 4] = [
    ("each from ( to the next )", |line| {
        let (mut left, mut rest) = (String::new(), line);
        while let Some((before, after)) = rest.split_once('(') {
            left += before;
            rest = after.split_once(')').map_or("", |(_, after)| after);
        }
        left + rest
    }),
    ("from the first ( to the last )", |line| match (line.find('('), line.rfind(')')) {
        (Some(from), Some(to)) if from < to => format!("{}{}", &line[..from], &line[to + 1..]),
        _ => line.to_string(),
    }),
    ("a line that begins with (", |line| if line.starts_with('(') { String::new() } else { line.to_string() }),
    ("from a ( or a ; to the line's end", |line| line.split(['(', ';']).next().unwrap_or("").to_string()),
];

/// Whether what is left holds an A word, by each way to tell one.
const HOLDS: [(&str, fn(&str) -> bool); 4] = [
    ("the letter alone, large or small", |left| left.contains(['A', 'a'])),
    ("a word of its own, a large A and a number", |left| left.split_whitespace().any(|w| w.strip_prefix('A').is_some_and(|n| n.parse::<f64>().is_ok()))),
    ("a letter and a number, spaces or none between", |left| {
        let left = left.to_uppercase().replace(' ', "");
        left.match_indices('A').any(|(at, _)| left[at + 1..].starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)))
    }),
    ("a word after G0 or G1", |left| {
        let words: Vec<&str> = left.split(' ').collect();
        ["G0", "G1", "G00", "G01"].contains(&words[0]) && words[1..].iter().any(|w| w.starts_with('A'))
    }),
];

/// The lines of `gcode` that make it one for the 4th axis, from 1, as every way
/// of reading the rule has them.
fn a_lines(gcode: &str, what: &str) -> Vec<usize> {
    let by = |outside: fn(&str) -> String, holds: fn(&str) -> bool| -> Vec<usize> { (1..).zip(gcode.lines()).filter(|(_, line)| holds(&outside(line))).map(|(at, _)| at).collect() };
    let first = by(OUTSIDE[0].1, HOLDS[0].1);
    for (comments, outside) in OUTSIDE {
        for (words, holds) in HOLDS {
            assert_eq!(by(outside, holds), first, "{what}: {comments}; {words}");
        }
    }
    first
}

/// It is taken for the 4th axis, first of all by its first turn, which is
/// written before anything is cut, and by nothing but its turns.
fn on_the_axis(built: &Built, what: &str) {
    let lines: Vec<&str> = built.gcode.lines().collect();
    let found = a_lines(&built.gcode, what);
    assert!(!found.is_empty(), "{what}");
    for &at in &found {
        assert!(lines[at - 1].starts_with("G0 A"), "{what}: {}", lines[at - 1]);
    }
    let cut = lines.iter().position(|line| ["G1 ", "G2 ", "G3 "].iter().any(|g| line.starts_with(g))).unwrap() + 1;
    assert!(found[0] < cut, "{what}");
    assert_eq!(not_to_run(Held::Axis(Bar::default()), built), None);
}

/// Names with what looks like a turn in them, in brackets that end too soon:
/// of the project, the steps and the tools.
fn badly_named(mut p: Project) -> Project {
    p.name = "Bar A90 (A45) G0 A30.000".into();
    for step in &mut p.steps {
        step.name = format!("{}) G0 A12.500 (;A7", step.name);
    }
    for tool in &mut p.tools {
        tool.name = format!("A5 ) A6 ({}", tool.name);
    }
    p
}

#[test]
fn every_kind_of_step_on_the_axis_is_taken_for_the_4th_axis_and_on_the_bed_is_not() {
    for section in [NARROW, ROUND] {
        for kind in KINDS {
            for degrees in [0.0, 180.0] {
                let what = format!("{section:?} {kind} {degrees}");
                let p = drawn(section, false, 60.0, vec![to("t", degrees), of_kind(kind)]);
                on_the_axis(&build(&p, kind, Part::Pocket).unwrap(), &what);
                let named = badly_named(p.clone());
                on_the_axis(&build(&named, kind, Part::Pocket).unwrap(), &what);
                // The same turned by hand on the bed.
                for bed in [by_hand(&p), by_hand(&named)] {
                    let built = build(&bed, kind, Part::Pocket).unwrap();
                    assert!(built.gcode.contains("G1 "), "{what}");
                    assert_eq!(a_lines(&built.gcode, &what), Vec::<usize>::new(), "{what}");
                }
            }
        }
    }
}

/// On a part's shapes at a quarter angle and at a slant, and the whole bar
/// faced at one.
#[test]
fn a_step_on_a_part_and_one_at_a_slant_are_taken_for_the_4th_axis() {
    let _open = no_walls();
    let mut bars = vec![(held_from(Way { degrees: 90.0, ..PLAIN }, BAR, &[Face::Back], &[]), 90.0)];
    bars.extend([30.0, 212.5].map(|degrees| (held(Way { degrees, at: [20.0, 12.0], lift: 7.0, ..PLAIN }, BAR), degrees)));
    for (p, degrees) in bars {
        let hole = super::slant_tied::hole(&p);
        let p = with(&p, vec![turn_to("t", degrees), drilling(&p), tied(pocket("pocket", hole, 1.0))]);
        for id in ["drill", "pocket"] {
            on_the_axis(&build(&badly_named(p.clone()), id, Part::Pocket).unwrap(), &format!("{id} {degrees}"));
        }
        let mut faced = with(&p, vec![turn_to("t", degrees), super::slant::facing("f", 1.0)]);
        faced.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
        let axis = faced.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
        on_the_axis(&crate::build::preview(&faced, "f", Part::Pocket).unwrap().built, &format!("faced {degrees}"));
    }
}

/// The list's own file and an exported one, with a change of tool, and with
/// the machine's A the other way; the same list by hand on the bed has none.
/// A step that finds nothing to cut has no A, and is none to run.
#[test]
fn the_files_of_a_list_are_taken_for_the_4th_axis_and_those_of_the_bed_are_not() {
    let mut steps = all_round();
    let mut left = pocket("left", DRAWN, 4.0);
    let Task::Pocket { rest, .. } = &mut left.task else { panic!() };
    *rest = true;
    steps.insert(1, left);
    let mut p = badly_named(turned_bar(steps));
    let small = crate::tools::Tool { id: "t-small".into(), name: "A2 mm end mill".into(), diameter: 2.0, ..p.tools[0].clone() };
    p.tools.push(small);
    let back = p.steps.iter_mut().find(|s| s.region_ids == [BACK]).unwrap();
    let Task::Pocket { clearing_tool_ids, .. } = &mut back.task else { panic!() };
    clearing_tool_ids.push("t-small".into());
    let mut other = p.clone();
    other.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    for p in [&p, &other] {
        let t = timeline(p).unwrap();
        on_the_axis(t.files[0].built.as_ref().unwrap(), "the list");
        assert!(t.files[0].built.as_ref().unwrap().interpreted.tool_changes.len() > 1);
        on_the_axis(&export(p, &["back".to_string(), "front".to_string()], &mut Cache::default()).unwrap(), "exported");
        let nothing = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap();
        assert_eq!(a_lines(&nothing.gcode, "nothing"), Vec::<usize>::new());
        assert_eq!(not_to_run(p.base.held, nothing), Some(NOTHING_TO_RUN));
        let bed = by_hand(p);
        let t = timeline(&bed).unwrap();
        assert!(t.files.len() == 4);
        for file in &t.files {
            assert_eq!(a_lines(&file.built.as_ref().unwrap().gcode, "bed"), Vec::<usize>::new());
        }
    }
}

/// The readings are apart where a file would be read one way by one and
/// another by the other: what the post never writes.
#[test]
fn a_file_the_readings_do_not_agree_on_is_found() {
    for line in ["(A5) A9.000", "(x) G0 a9", "G0 X1.000 ;A5", "(A5", "G0 A", "A90.000"] {
        assert!(std::panic::catch_unwind(|| a_lines(line, "")).is_err(), "{line}");
    }
    assert_eq!(a_lines("(A5)\nG0 X1.000\nG0 A9.000\n(A)\nM5", ""), [3]);
}
