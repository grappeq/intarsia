//! What a thread leaves of the bar: how far that sticks out with the root as its thickness, the
//! stems beside the part that the thread runs on over, and the neck after it.

use super::super::turning_tasks::{lathe, part_off};
use super::*;
use crate::build::End;

/// A shank with a peg of 3.94 on it, 17 long: over five times an M4's root and not five times itself.
const PIN: [[f64; 2]; 4] = [[0.0, 5.0], [5.0, 5.0], [5.0, 1.97], [22.0, 1.97]];

fn of(scene: &Scene, id: &str) -> Vec<String> {
    build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).unwrap_or_else(|why| panic!("{id}: {why:?}")).warnings
}

fn about(lines: Vec<String>, what: &str) -> Vec<String> {
    lines.into_iter().filter(|line| line.contains(what)).collect()
}

/// A bar whose far end is free, turned to the pin with a thread cut on it, and `below`.
fn pin(far: Far, below: Vec<Step>) -> Scene {
    let mut scene = in_a(far, 12.0, &PIN, thread(5.0, 22.0, |task| (task.diameter, task.pitch) = (4.0, 0.7)));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    scene.p.steps.extend(below);
    scene
}

#[test]
fn the_root_is_how_thick_the_bar_is() {
    let scene = pin(Far::Free, vec![lathe("again", |_| ())]);
    assert_eq!(about(of(&scene, "turned"), "sticks out"), [""; 0]);
    let said = about(of(&scene, "x"), "sticks out");
    assert!(matches!(&said[..], [one] if one.contains("3.07 mm thick") && one.contains("Hold the bar's far end.")), "{said:?}");
    // And for the step after it.
    let said = about(of(&scene, "again"), "sticks out");
    assert!(matches!(&said[..], [one] if one.contains("3.07 mm thick")), "{said:?}");
    // One that is not cut leaves the peg as it was.
    let mut off = pin(Far::Free, vec![lathe("again", |_| ())]);
    off.p.steps[1].suppressed = true;
    assert_eq!(about(of(&off, "again"), "sticks out"), [""; 0]);
    // Held at both ends it does not stick out.
    assert_eq!(about(of(&pin(Far::Tailstock, Vec::new()), "x"), "sticks out"), [""; 0]);
}

/// A part with a thread over all of it, turned out of a bar of 14 with the mill of 3.175, and how
/// far from the axis the thread leaves the stem 0.2 before the part's low end at the least, of a
/// stem that stood `stem` thick there.
fn on_a_stem(profile: &[[f64; 2]], stretch: [f64; 2], stem: f64) -> (Vec<String>, f64) {
    let mut scene = in_a(Far::Tailstock, 14.0, profile, thread(stretch[0], stretch[1], |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let (_, cut) = cut(&scene);
    let least = (0..24).map(|k| cut.stands(-0.2, f64::from(k) / 24.0, stem / 2.0)).fold(f64::INFINITY, f64::min);
    (about(of(&scene, "x"), "the stem"), 2.0 * least)
}

/// Said where the thread does cut it, and only there.
#[test]
fn a_stem_thicker_than_the_root_is_cut_and_said() {
    let (said, least) = on_a_stem(&[[0.0, 2.97], [10.0, 2.97], [10.0, 4.0], [15.0, 4.0]], [0.0, 10.0], 5.23);
    assert_eq!(said, ["This step cuts into the stem that \"turned\" above leaves, 5.23 mm thick at 30 mm from the jaws' tips: only that stem drives the part. The thread runs on over it and leaves 4.69 mm, as thick as its root."]);
    assert!((least - 4.69).abs() < 0.02, "{least}");
}

/// Past a chamfer the stem is thinner than the root: the V goes over it and cuts nothing.
#[test]
fn a_stem_thinner_than_the_root_is_left_as_it_is() {
    let (said, least) = on_a_stem(&[[0.0, 2.2], [0.77, 2.97], [10.0, 2.97], [10.0, 4.0], [15.0, 4.0]], [0.77, 10.0], 3.38);
    assert_eq!((said, least), (Vec::new(), 3.38));
}

/// On a rod as thick as the peg, with no profile above that would leave the bar thinner. At the end
/// that the thread runs on over, and not at the other.
#[test]
fn a_neck_thicker_than_the_root_is_refused() {
    let neck = |neck: f64, end: End| {
        let mut scene = in_a(Far::Tailstock, 5.94, &[[0.0, 2.97], [15.0, 2.97]], thread(0.0, 10.0, |_| ()));
        scene.p.steps.push(part_off("off", |task| (task.neck, task.end) = (neck, end)));
        build_listed(&scene.p, "off", Part::Pocket, None, None, &scene.parts).err()
    };
    assert_eq!(neck(4.9, End::Chuck), Some(vec!["A neck of 4.9 mm cannot be left: the thread of \"x\" above goes 4.69 mm thick past the part's low end. Leave a neck of 4.69 mm or less.".to_string()]));
    assert_eq!(neck(4.69, End::Chuck), None);
    // The thread ends short of the other end.
    assert_eq!(neck(4.9, End::Far), None);
}
