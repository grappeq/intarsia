//! A file on the axis read line by line as it is written, with no help from
//! the reader or the lint of the core: what its A words are to be, whatever
//! kind of step wrote it. The steps are in `threaded`, `engraved` and
//! `large_part`.

use crate::build::Built;
use crate::gcode::{interpret_on_axis, Segment};

/// The cutting moves of `built`, in the file's own numbers: X from X0, Y and
/// Z from the axis. Every one of them is made at `a`, and of the file's lines
/// it is asked that:
///
/// - an A stands alone on its line after `G0`, with three places, within one
///   turn of 0, and is `a`;
/// - it is written after every change of tool, before anything moves across or
///   cuts, and only once the file has itself gone up to `travel` since that
///   change, and is still there;
/// - no work coordinates are chosen, and no line is longer than 128 characters.
pub(super) fn cuts_at(built: &Built, a: f64, travel: f64, what: &str) -> Vec<Segment> {
    read_at(&built.gcode, &[a], travel, what)
}

/// As [`cuts_at`], of a file that turns to each of `angles` in turn, once or
/// again after a change of tool.
pub(super) fn read_at(gcode: &str, angles: &[f64], travel: f64, what: &str) -> Vec<Segment> {
    if let Err(why) = asked(gcode, angles, travel) {
        panic!("{what}: {why}");
    }
    let read = interpret_on_axis(gcode, [0.0; 3], travel).unwrap_or_else(|why| panic!("{what}: {why}"));
    let cuts: Vec<Segment> = read.segments.into_iter().filter(|s| !s.rapid).collect();
    assert!(!cuts.is_empty(), "{what}");
    cuts
}

/// What is wrong with the lines of a file that is to turn to `angles`.
fn asked(gcode: &str, angles: &[f64], travel: f64) -> Result<(), String> {
    // The Z the file last said, and whether it said its angle, since the last
    // change of tool; and the angles it said.
    let (mut z, mut turned): (Option<f64>, bool) = (None, false);
    let mut said: Vec<f64> = Vec::new();
    for (at, line) in (1..).zip(gcode.lines()) {
        let wrong = |why: &str| Err(format!("line {at}, {line}: {why}"));
        if line.len() > 128 || !line.is_ascii() {
            return wrong("too long, or not plain");
        }
        if line.starts_with('(') {
            continue;
        }
        let words: Vec<&str> = line.split(' ').collect();
        if words.iter().any(|w| ["G54", "G55", "G56", "G57", "G58", "G59", "G92", "G10"].iter().any(|g| w.starts_with(g))) {
            return wrong("chooses or sets the work coordinates");
        }
        if words[0] == "M6" {
            (z, turned) = (None, false);
        }
        if line.contains('A') {
            let number = match words.as_slice() {
                ["G0", word] => word.strip_prefix('A'),
                _ => None,
            };
            let Some(number) = number.filter(|n| n.split_once('.').is_some_and(|(_, places)| places.len() == 3)) else {
                return wrong("an A that is not G0 A and three places, alone");
            };
            let a: f64 = number.parse().map_err(|_| format!("line {at}, {line}: no number"))?;
            if a.abs() >= 360.0 {
                return wrong("past one turn");
            }
            if z.is_none_or(|z| z < travel - 1e-9) {
                return wrong("turned below the height of travel");
            }
            if said.last() != Some(&a) {
                said.push(a);
            }
            turned = true;
            continue;
        }
        if ["G0", "G1", "G2", "G3"].contains(&words[0]) {
            let to = |axis: char| words.iter().find_map(|w| w.strip_prefix(axis)).map(|n| n.parse::<f64>().unwrap());
            let across = to('X').is_some() || to('Y').is_some();
            if !turned && (across || words[0] != "G0") {
                return wrong("moves with no angle said since the tool was put in");
            }
            z = to('Z').or(z);
        }
    }
    if said != angles {
        return Err(format!("it turns to {said:?}, not to {angles:?}"));
    }
    Ok(())
}

/// The least and the most of coordinate `k` of the cuts.
pub(super) fn ends(cuts: &[Segment], k: usize) -> [f64; 2] {
    let all = || cuts.iter().flat_map(|s| [s.from[k], s.to[k]]);
    [all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max)]
}

/// The height of travel of a bar `across` over its corners, or its round, with
/// the step's own `safe` height: over that, the chuck and the tailstock.
pub(super) fn travel(across: f64, tailstock: bool, safe: f64) -> f64 {
    let widest = across.max(50.0).max(if tailstock { 70.0 } else { 0.0 }) / 2.0;
    ((widest + safe) * 1000.0 - 1e-6).ceil() / 1000.0
}

/// Every fault it is there to find is found.
#[test]
fn a_file_whose_a_is_wrong_is_found() {
    let good = "(A9)\nM6 T1\nS1 M3\nG0 Z30.000\nG0 A90.000\nG0 X1.000 Y1.000\nG1 Z1.000 F10\nG0 Z30.000\nM5\nG28\n";
    assert_eq!(asked(good, &[90.0], 30.0), Ok(()));
    for (from, to) in [
        ("G0 A90.000\n", ""),
        ("G0 A90.000", "G0 A270.000"),
        ("G0 A90.000", "G0 A90"),
        ("G0 A90.000", "G0 A450.000"),
        ("G0 A90.000\nG0 X1.000", "G0 A90.000 X1.000"),
        ("G0 A90.000", "G1 A90.000"),
        ("G1 Z1.000 F10", "G1 Z1.000 A90.000 F10"),
        ("G0 Z30.000\nG0 A90.000", "G0 Z29.999\nG0 A90.000"),
        ("G0 Z30.000\nG0 A90.000", "G0 A90.000\nG0 Z30.000"),
        ("G0 Z30.000\nM5", "M6 T2\nG0 X2.000\nM5"),
        ("S1 M3", "S1 M3\nG54"),
        ("F10\nG0 Z30.000", "F10\nG0 A90.000"),
    ] {
        assert!(good.contains(from), "{from}");
        assert!(asked(&good.replace(from, to), &[90.0], 30.0).is_err(), "{from} {to}");
    }
}
