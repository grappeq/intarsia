//! The way to the back and from there as the reader and the check of a
//! written file have it: only as the post writes it, only in its order, and
//! only on the axis. And where the back may be, as a project is read.

use serde_json::json;

use super::*;
use crate::gcode::{interpret, interpret_on_axis, Interpreted};
use crate::post::carvera::{lint, lint_on_axis};
use crate::project::{project_from_file_json, project_to_file_json};

const TRAVEL: f64 = 30.0;

/// Two tools, cut from X 50 to 70 and from 62 to 55.
const FILE: &str = "G90 G94\nG17\nG21\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T1\nS9000 M3\nG0 A90.000\nG0 X50.000\nG0 Z30.000\nG0 Y1.000\nG1 Z8.000 F300\nG1 X70.000 Y4.000\nG0 Z30.000\nM5\nG53 G0 Y-20.000\nG53 G0 Z-3.000\nM6 T2\nS8000 M3\nG0 A90.000\nG0 X62.000\nG0 Z30.000\nG0 Y2.000\nG1 Z8.000 F300\nG1 X55.000\nG0 Z30.000\nM5\nG53 G0 Y-20.000\nG53 G0 Z-3.000\nG28\nM30\n";

fn read(text: &str) -> Result<Interpreted, String> {
    interpret_on_axis(text, [0.0; 3], TRAVEL).map_err(|e| e.to_string())
}

/// The moves of Y alone over the bar are given with their X, their Z, the tool
/// and the line, in the frame the file is read in; no segment is made of any,
/// and the first cut goes on from the height of travel.
#[test]
fn the_moves_over_the_bar_are_read_apart_from_the_segments() {
    let out = read(FILE).unwrap();
    let crossings: Vec<(f64, f64, u32, u32)> = out.crossings.iter().map(|at| (at.x, at.z, at.tool, at.line)).collect();
    assert_eq!(crossings, [(50.0, 30.0, 1, 11), (70.0, 30.0, 1, 16), (62.0, 30.0, 2, 23), (55.0, 30.0, 2, 28)]);
    assert_eq!(out.segments.len(), 6);
    assert_eq!((out.segments[0].from, out.segments[3].from), ([50.0, 1.0, 30.0], [62.0, 2.0, 30.0]));
    let moved = interpret_on_axis(FILE, [-42.0, 5.0, 1.0], TRAVEL).unwrap();
    assert_eq!((moved.crossings[1].x, moved.crossings[1].z), (28.0, 31.0));
    assert_eq!(lint_on_axis(FILE), Vec::<String>::new());
}

/// A step that travels lower than the file's highest comes down from that
/// height, and what it passes is a segment: a plunge there is not lost.
#[test]
fn a_way_down_past_the_height_of_travel_is_a_segment() {
    let out = interpret_on_axis(&FILE.replacen("G0 Y1.000\n", "G0 Y1.000\nG0 Z-5.000\n", 1), [0.0, 0.0, 2.0], TRAVEL).unwrap();
    assert_eq!((out.segments[0].from, out.segments[0].to, out.segments[0].rapid), ([50.0, 1.0, 32.0], [50.0, 1.0, -3.0], true));
}

/// Out of order, by half or in another way, neither takes it.
#[test]
fn a_file_that_goes_to_the_back_otherwise_is_refused() {
    // Before the first tool, and with one that has cut.
    let first = "G53 G0 Z-3.000\nG53 G0 Y-20.000\n";
    let both = "G53 G0 Y-20.000\nG53 G0 Z-3.000\n";
    for (from, to) in [
        (both, ""),
        (first, both),
        (first, ""),
        (first, "G53 G0 Z-3.000\n"),
        (first, "G53 G0 Y-20.000\n"),
        // The order the files had before.
        (both, first),
        (&format!("G0 Z30.000\nM5\n{both}"), &format!("M5\n{both}")),
        (&format!("G0 Z30.000\nM5\n{both}"), &format!("G0 Z29.999\nM5\n{both}")),
        (&format!("G0 Z30.000\nM5\n{both}"), &format!("G0 Z30.001\nM5\n{both}")),
        (both, "G53 G0 Z-3.000\n"),
        (both, "G53 G0 Y-20.000\n"),
        (both, "G53 G0 Z-3.000 Y-20.000\n"),
        (both, "G53 G0 Y-20.000\nG53 G0 Z-3.000\nG53 G0 Z-3.000\n"),
        (both, "G53 G0 Y-20.000\nG53 G0 Z-3.000\nG0 X60.000 Y5.000\n"),
        (both, "G53 G0 Y-20.000\nG0 X60.000 Y5.000\nG53 G0 Z-3.000\n"),
        ("G53 G0 Z-3.000", "G53 G0 Z-4.000"),
        ("G53 G0 Z-3.000", "G53 G1 Z-3.000 F300"),
        ("G53 G0 Z-3.000", "G53"),
        ("G53 G0 Z-3.000", "G53 G0"),
        ("G53 G0 Z-3.000", "G53\nG0 Z-3.000"),
        ("G53 G0 Y-20.000", "G53 G0 X-20.000"),
        ("G53 G0 Y-20.000", "G53 G0 X-20.000 Y-20.000"),
        ("G53 G0 Y-20.000", "G53 G0 Y-20"),
        ("G53 G0 Y-20.000", "G53 G0 Y-0.000"),
        ("G53 G0 Y-20.000", "G53 G0 Y5.000"),
        ("G53 G0 Y-20.000", "G53 G0 Y-1000.001"),
        ("G53 G0 Y-20.000", "G53 Y-20.000"),
        ("G53 G0 Y-20.000", "G53 G0 A90.000"),
        // Out over the bar with no Z said yet, as before, and in a slant.
        ("G0 X50.000\nG0 Z30.000\nG0 Y1.000\n", "G0 X50.000\nG0 Y1.000\nG0 Z30.000\n"),
        ("G0 X50.000\nG0 Z30.000\nG0 Y1.000\n", "G0 X50.000\nG0 Y1.000 Z30.000\n"),
        ("G0 X50.000\nG0 Z30.000\nG0 Y1.000\n", "G0 X50.000 Y1.000\nG0 Z30.000\n"),
        ("G0 X50.000\nG0 Z30.000\nG0 Y1.000\n", "G0 X50.000 Z30.000\nG0 Y1.000\n"),
        ("G0 X50.000\nG0 Z30.000\nG0 Y1.000\n", "G0 Y1.000\nG0 X50.000\nG0 Z30.000\n"),
        // Another height behind the module.
        ("G0 X50.000\nG0 Z30.000\n", "G0 X50.000\nG0 Z29.999\n"),
        ("G0 X50.000\nG0 Z30.000\n", "G0 X50.000\nG0 Z40.000\n"),
        ("G0 X50.000\nG0 Z30.000\nG0 Y1.000\n", "G0 Z30.000\nG0 X50.000\nG0 Y1.000\n"),
        ("G1 X55.000\n", "G1 X55.000\nG28\n"),
        ("G28\n", ""),
    ] {
        assert!(FILE.contains(from), "{from}");
        // At the first of them, and at the last.
        let last = FILE.rfind(from).unwrap();
        for text in [FILE.replacen(from, to, 1), format!("{}{to}{}", &FILE[..last], &FILE[last + from.len()..])] {
            assert!(!lint_on_axis(&text).is_empty(), "the check: {from:?} {to:?}");
            if from != "G28\n" {
                assert!(read(&text).is_err(), "the reader: {from:?} {to:?}");
            }
        }
    }
    let why = |from: &str, to: &str| read(&FILE.replacen(from, to, 1)).unwrap_err();
    assert_eq!(why("G0 Z30.000\nM5\n", "G0 Z29.999\nM5\n"), "line 16: the tool goes to the back over the bar at another height than that of travel, Z30.000");
    assert_eq!(why("G0 Z30.000\nG0 Y", "G0 Z40.000\nG0 Y"), "line 10: after a change of tool the file goes to the height of travel behind the module, Z30.000, and to no other");
    assert_eq!(why(both, first), "line 16: the tool is taken straight back at the height of travel and then lifted, once and in that order");
    assert_eq!(why("G53 G0 Z-3.000\nM6 T2", "M6 T2"), "line 17: a change of tool with the tool not at the back and lifted");
    assert_eq!(why("G53 G0 Z-3.000\nG28", "G28"), "line 29: G28 with the tool not at the back and lifted");
    let running = FILE.replacen("M5\n", "", 1);
    assert!(read(&running).unwrap_err().contains("while the spindle is running"));
}

/// A tool that is put in and moves nowhere is at the back already: it is lifted
/// and then taken back, as before the first tool, and nothing crosses the bar.
#[test]
fn a_tool_that_moves_nowhere_is_lifted_first() {
    let idle = |leaves: &str| FILE.replacen("M6 T2\n", &format!("M6 T3\nG0 A90.000\n{leaves}M6 T2\n"), 1);
    let (first, both) = ("G53 G0 Z-3.000\nG53 G0 Y-20.000\n", "G53 G0 Y-20.000\nG53 G0 Z-3.000\n");
    assert_eq!(read(&idle(first)).unwrap().crossings.len(), 4);
    assert_eq!(lint_on_axis(&idle(first)), Vec::<String>::new());
    assert!(read(&idle(both)).unwrap_err().contains("once and in that order"));
    assert!(!lint_on_axis(&idle(both)).is_empty());
}

/// A file crosses the bar at one height: a second tool that comes out at
/// another is found by the check too, which is told none.
#[test]
fn every_crossing_of_a_file_is_at_one_height() {
    let other = FILE.replacen("G0 X62.000\nG0 Z30.000", "G0 X62.000\nG0 Z31.000", 1);
    assert_eq!(lint_on_axis(&other), ["line 18: after this change of tool the bar is crossed at another height than before"]);
    let back = FILE.replacen("G0 Z30.000\nM5\nG53 G0 Y-20.000\nG53 G0 Z-3.000\nG28", "G0 Z29.000\nM5\nG53 G0 Y-20.000\nG53 G0 Z-3.000\nG28", 1);
    assert_eq!(lint_on_axis(&back), ["line 28: the tool goes to the back over the bar at another height than it came out at"]);
}

/// On the bed there are none, and a file with one is refused by both.
#[test]
fn a_file_on_the_bed_has_none() {
    let bed = "G90 G94\nG17\nG21\nM6 T1\nS9000 M3\nG54\nG0 X50.000 Y1.000\nG0 Z5.000\nG1 Z-1.000 F300\nG0 Z5.000\nM5\nG28\nM30\n";
    interpret(bed).unwrap();
    assert!(lint(bed).is_empty());
    let with = bed.replace("G28", "G53 G0 Z-3.000\nG28");
    assert!(interpret(&with).unwrap_err().message.contains("G53 is not supported"));
    assert_eq!(lint(&with), ["line 12: G53 is written on the 4th axis alone"]);
}

/// Where the back may be: a number from -1000 to 0, else refused as the
/// project is read, in words. Left out it is left out.
#[test]
fn a_back_that_is_no_place_of_the_machine_is_refused_as_it_is_read() {
    let read = |back: serde_json::Value| {
        let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&bar(Vec::new()))).unwrap();
        file["project"]["machine"]["axis"] = json!({ "backY": back });
        project_from_file_json(&file.to_string())
    };
    for good in [0.0, -20.0, -0.5, -1000.0] {
        assert_eq!(read(json!(good)).unwrap().machine.axis.unwrap().back_y, Some(good));
    }
    assert_eq!(read(json!(null)).unwrap().machine.axis.unwrap().back_y, None);
    let what = "the 4th axis: where the back is, the machine's own Y behind the module, must be";
    for bad in [json!("-20"), json!(true), json!([-20])] {
        let why = read(bad.clone()).unwrap_err().to_string();
        assert!(why.contains(&format!("{what} a number of mm")), "{bad}: {why}");
    }
    for bad in [0.001, 20.0, -1000.001, 1e9] {
        let why = read(json!(bad)).unwrap_err().to_string();
        assert!(why.contains(&format!("{what} between -1000 and 0 mm")), "{bad}: {why}");
    }
    let mut p = bar(Vec::new());
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        p.machine.axis = Some(MachineAxis { back_y: Some(bad), ..MachineAxis::default() });
        assert!(p.validate().unwrap_err().contains(what), "{bad}");
    }
}
