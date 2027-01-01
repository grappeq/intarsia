//! A square bar beside the thread is met by its corners, which come up for a moment: none is missed,
//! however far the bar turns between two places of a way. On an M1.6 that is 50° and more.

use super::super::turning_tasks::lathe;
use super::*;

const PEG: f64 = 0.775;
/// The corners of the bar are so far out.
const CORNER: f64 = 8.485;
/// How far out the V's tip is at the least, the root, and at the most: it lifts out where the stretch ends.
const TIP: [f64; 2] = [0.56, PEG];

/// An M1.6 from 4 to `to` in the middle of a long peg, in a bar 12 mm square that is turned down no further
/// than `past` it. The rim of a V of 0.5 goes 0.25 past it: over so much of the bar that it turns by over
/// 100° meanwhile, and a corner comes up whichever way it lies.
fn beside_a_square([to, past]: [f64; 2], edges: f64, shank: f64, change: impl FnOnce(&mut BarThread)) -> Result<(), String> {
    let part = turned(&[[0.0, PEG], [24.0, PEG]], 120);
    let mut scene = Scene::bar_of(BarShape::Rectangular, Far::Tailstock, [100.0, 12.0]).with(&part, LOW, [0.0; 2]);
    scene.p.tools.push(Tool { flute_length: Some(edges), shoulder_length: Some(edges), shank_diameter: shank, ..v("fine", 0.5, 0.05, 60.0) });
    let step = thread(4.0, to, |task| {
        (task.diameter, task.pitch, task.tool_id) = (1.6, 0.35, Some("fine".into()));
        change(task);
    });
    file_of(&scene.steps(vec![lathe("turned", |task| task.to = Some(to + past)), step])).map(|_| ()).map_err(|why| why.join("\n"))
}

/// Edges that end a little under the corner and a little over it, with the thread ending all round the bar.
fn meets_the_corners(past: f64, shank: f64, change: impl Fn(&mut BarThread) + Copy) {
    for k in 0..12 {
        let to = 10.0 + 0.03 * f64::from(k);
        let why = beside_a_square([to, past], CORNER - TIP[1] - 0.06, shank, change).expect_err(&format!("{to}"));
        assert!(why.starts_with("The bar still stands 16.9") && why.contains(" mm past the thread's far end, and "), "{to}: {why}");
        assert_eq!(beside_a_square([to, past], CORNER - TIP[0], shank, change), Ok(()), "{to}");
    }
}

#[test]
fn the_side_of_a_narrow_v() {
    meets_the_corners(0.15, 0.5, |_| ());
}

#[test]
fn a_wide_shank() {
    meets_the_corners(0.15, 6.0, |_| ());
}

#[test]
fn of_a_left_hand() {
    meets_the_corners(0.15, 0.5, |task| task.hand = Hand::Left);
}

#[test]
fn of_two_starts() {
    meets_the_corners(0.05, 0.5, |task| task.starts = 2);
}

/// A sound one gives the same file twice.
#[test]
fn a_shank_over_the_corners_is_sound() {
    let gcode = || {
        let mut scene = Scene::bar_of(BarShape::Rectangular, Far::Tailstock, [100.0, 12.0]).with(&turned(&[[0.0, 2.97], [6.0, 2.97]], 120), LOW, [0.0; 2]);
        scene.p.tools.push(Tool { flute_length: Some(6.2), shoulder_length: Some(6.2), shank_diameter: 6.0, ..v("long", 1.2, 0.05, 60.0) });
        let scene = scene.steps(vec![lathe("turned", |_| ()), thread(0.0, 6.0, |task| task.tool_id = Some("long".into()))]);
        file_of(&scene).unwrap().gcode
    };
    assert_eq!(gcode(), gcode());
}
