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
const FILE: &str = "G90 G94\nG17\nG21\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T1\nS9000 M3\nG0 A90.000\nG0 X50.000\nG0 Y1.000\nG0 Z30.000\nG1 Z8.000 F300\nG1 X70.000 Y4.000\nG0 Z30.000\nM5\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T2\nS8000 M3\nG0 A90.000\nG0 X62.000\nG0 Y2.000\nG0 Z30.000\nG1 Z8.000 F300\nG1 X55.000\nG0 Z30.000\nM5\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nG28\nM30\n";

fn read(text: &str) -> Result<Interpreted, String> {
    interpret_on_axis(text, [0.0; 3], TRAVEL).map_err(|e| e.to_string())
}

/// The moves of Y alone are given with their X, the tool and the line, in the
/// frame the file is read in; no segment is made of any, and none goes across
/// at a height the file does not say.
#[test]
fn the_moves_at_the_top_are_read_apart_from_the_segments() {
    let out = read(FILE).unwrap();
    let at_top: Vec<(f64, u32, u32)> = out.at_top.iter().map(|at| (at.x, at.tool, at.line)).collect();
    assert_eq!(at_top, [(50.0, 1, 10), (70.0, 1, 17), (62.0, 2, 22), (55.0, 2, 29)]);
    assert_eq!(out.segments.len(), 6);
    assert_eq!((out.segments[0].from, out.segments[3].from), ([50.0, 1.0, 30.0], [62.0, 2.0, 30.0]));
    let moved = interpret_on_axis(FILE, [-42.0, 5.0, 1.0], TRAVEL).unwrap();
    assert_eq!(moved.at_top[1].x, 28.0);
    assert_eq!(lint_on_axis(FILE), Vec::<String>::new());
}

/// A step that travels lower than the file's highest comes down from that
/// height, and what it passes is a segment: a plunge there is not lost.
#[test]
fn a_way_down_past_the_height_of_travel_is_a_segment() {
    let out = interpret_on_axis(&FILE.replacen("G0 Z30.000", "G0 Z-5.000", 1), [0.0, 0.0, 2.0], TRAVEL).unwrap();
    assert_eq!((out.segments[0].from, out.segments[0].to, out.segments[0].rapid), ([50.0, 1.0, 32.0], [50.0, 1.0, -3.0], true));
}

/// Out of order, by half or in another way, neither takes it.
#[test]
fn a_file_that_goes_to_the_back_otherwise_is_refused() {
    let both = "G53 G0 Z-3.000\nG53 G0 Y-20.000\n";
    for (from, to) in [
        (both, ""),
        (both, "G53 G0 Y-20.000\nG53 G0 Z-3.000\n"),
        (both, "G53 G0 Z-3.000\n"),
        (both, "G53 G0 Y-20.000\n"),
        (both, "G53 G0 Z-3.000 Y-20.000\n"),
        (both, "G53 G0 Z-3.000\nG53 G0 Z-3.000\nG53 G0 Y-20.000\n"),
        (both, "G53 G0 Z-3.000\nG53 G0 Y-20.000\nG0 X60.000 Y5.000\n"),
        (both, "G53 G0 Z-3.000\nG0 X60.000 Y5.000\nG53 G0 Y-20.000\n"),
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
        ("G0 X50.000\nG0 Y1.000\n", "G0 X50.000 Y1.000\n"),
        ("G0 X50.000\nG0 Y1.000\n", "G0 Y1.000\nG0 X50.000\n"),
        ("G0 X50.000\nG0 Y1.000\nG0 Z30.000\n", "G0 Z30.000\nG0 X50.000\nG0 Y1.000\n"),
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
    let running = FILE.replacen("M5\n", "", 1);
    assert!(read(&running).unwrap_err().contains("while the spindle is running"));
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
