//! A list that cuts from many directions: built, and said in one line past
//! the number.

use super::no_walls::no_walls;
use super::run::turned_bar;
use super::slant::facing;
use super::*;
use crate::axis::MANY_DIRECTIONS;
use crate::timeline::{timeline, Timeline};

/// A small bar faced a little at each of `angles`, 10 degrees or less apart.
fn faced_at(angles: impl IntoIterator<Item = f64>) -> Project {
    let steps = angles.into_iter().enumerate().flat_map(|(k, angle)| [to(&format!("t{k}"), angle), facing(&format!("f{k}"), 0.2)]).collect();
    let mut p = turned_bar(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    // Short and thin, so that the list is quick to take through.
    let design = p.design.as_mut().unwrap();
    design.regions.clear();
    design.models.clear();
    (design.width, design.height) = (12.0, 9.0);
    p.base.thickness = 7.0;
    p.validate().unwrap();
    p
}

/// The lines that say it, each with its step.
fn said(t: &Timeline) -> Vec<(String, String)> {
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
        assert!(!went.cuts() || went.suppressed || went.part.as_deref().is_some_and(|part| part.is_ok()), "{}", went.step_id);
    }
    let lines = |went: &crate::timeline::StepRun| went.warnings.iter().filter(|line| line.contains("directions")).cloned().collect::<Vec<_>>();
    t.steps.iter().flat_map(|went| lines(went).into_iter().map(|line| (went.step_id.clone(), line))).collect()
}

fn spread(count: usize) -> impl Iterator<Item = f64> {
    (0..count).map(|k| k as f64 * 9.5)
}

/// At the number nothing is said, with a direction come back to and turns
/// passed through beside; one past it, one line, on the step that is.
#[test]
fn a_list_cut_from_more_than_the_number_of_directions_says_so_once() {
    let _open = no_walls();
    let mut p = faced_at(spread(MANY_DIRECTIONS).chain([9.5]));
    p.steps.extend([to("passed", 351.0), to("and back", 0.0)]);
    assert!(said(&timeline(&p).unwrap()).is_empty());
    let mut p = faced_at(spread(MANY_DIRECTIONS + 1));
    let t = timeline(&p).unwrap();
    let line = format!("The list cuts from {} directions: past {MANY_DIRECTIONS} it is slow and takes much memory.", MANY_DIRECTIONS + 1);
    assert_eq!(said(&t), [(format!("f{MANY_DIRECTIONS}"), line)]);
    assert!(t.files.iter().all(|file| file.complete));
    // A step that is suppressed cuts from nowhere.
    p.steps[1].suppressed = true;
    assert!(said(&timeline(&p).unwrap()).is_empty());
}
