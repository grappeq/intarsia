//! The angles a file says of a lathe profile on picked faces, held against the step's own moves:
//! the step lies at no one angle that they could be held against.

use super::lathe_roughed::whole;
use super::picked_faces::pick;
use super::picked_faces_along::{listed, scene};
use super::*;
use crate::axis::{misturned_at, turned_otherwise, BarShape};
use crate::gcode::{Interpreted, Segment};
use crate::lathe::faces::tests::shapes::tapered_hexagon;

/// An angle that is another, a cut too few and one too many are each found.
#[test]
fn a_file_turned_otherwise_than_its_step_is_found() {
    let part = tapered_hexagon();
    let scene = scene(&part, &[[1, 0], [1, 1]], BarShape::Round, 14.0, |_| ());
    let file = whole(&scene, "x");
    let read = &file.interpreted;
    let wrong = |read: &Interpreted, segments: &[Segment]| turned_otherwise(&scene.p, 0, &file, read, segments);
    assert_eq!(wrong(read, &read.segments), None);
    let mut other = read.clone();
    let still = other.turns.iter_mut().rfind(|turn| turn.a == 0.0).unwrap();
    still.a = 1.0;
    // An angle was said, which is all that is asked where the step has none of its own.
    assert_eq!(misturned_at(&scene.p, 0, &file.gcode, &other, &other.segments), None);
    let said = wrong(&other, &other.segments).unwrap();
    assert!(said.contains("A1.000, and the step has it at A0.000 there"), "{said}");
    // By as little as a thousandth.
    other.turns.iter_mut().rfind(|turn| turn.a == 1.0).unwrap().a = 0.001;
    assert!(wrong(&other, &other.segments).is_some());
    // The cuts at the last angle left out, and those at the one before it once more.
    let angle = |s: &Segment| read.said_before(s.line).unwrap().0;
    let last = angle(read.segments.iter().rfind(|s| !s.rapid).unwrap());
    let before = read.segments.iter().rposition(|s| !s.rapid && angle(s) != last).unwrap();
    assert!(wrong(read, &read.segments[..=before]).unwrap().contains("has none after line"));
    let more = [&read.segments[..], &read.segments[before..=before]].concat();
    assert!(wrong(read, &more).unwrap().contains("no such cut"));
}

/// Two steps on picked faces joined with one mill: each cut of the file is at the angle its own
/// line is at in its step, and the bar the other way round counts the other way.
#[test]
fn two_joined_with_one_mill_keep_each_line_at_its_angle() {
    for a_sign in [1, -1] {
        let part = tapered_hexagon().turned(8.0);
        let mut scene = scene(&part, &[[1, 0], [1, 1]], BarShape::Round, 14.0, |_| ());
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let mut second = scene.p.steps[0].clone();
        (second.id, second.name) = ("y".into(), "y".into());
        let Task::Lathe(task) = &mut second.task else { unreachable!() };
        task.faces.as_mut().unwrap().picked = vec![pick(&part.triangles, part.faces[1][5].clone()), pick(&part.triangles, part.faces[0][8].clone())];
        scene.p.steps.push(second);
        let cuts = |file: &Built| -> Vec<(f64, [f64; 3])> {
            let read = &file.interpreted;
            read.segments.iter().filter(|s| !s.rapid).map(|s| (read.said_before(s.line).unwrap().0, s.to)).collect()
        };
        let own = [cuts(&whole(&scene, "x")), cuts(&whole(&scene, "y"))].concat();
        let t = listed(&scene);
        assert!(t.steps.iter().all(|went| went.errors.is_empty()), "{:?}", t.steps.iter().map(|went| &went.errors).collect::<Vec<_>>());
        assert_eq!(t.files.len(), 1);
        let joined = cuts(t.files[0].built.as_ref().unwrap());
        assert_eq!(joined.len(), own.len());
        assert!(own.iter().map(|(a, _)| *a).any(|a| a * f64::from(a_sign) > 60.0));
        assert_eq!(joined, own);
    }
}
