//! Neither the jaws' steps nor how wide the chuck sweeps typed: the default is
//! the chuck's body alone, and jaws stand out past it, so that no step is cut.
//! A second chuck is asked for itself.

use super::jaws_scene::jawed;
use super::run::{all_round, by_hand, turned_bar};
use super::second_chuck::in_second;
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;
use crate::turn::refusals;

/// The bar, in a second chuck where `two`, with the sweeps of both typed.
fn swept(two: bool, first: Option<f64>, second: Option<f64>) -> Project {
    let p = turned_bar(all_round());
    let mut p = if two { in_second(p, 4.0) } else { p };
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.far_chuck_diameter) = (first, second);
    p.validate().unwrap();
    p
}

fn is_refused(p: &Project, line: &str) {
    for (at, step) in p.steps.iter().enumerate() {
        let want: Vec<String> = if step.task.cuts() { vec![line.to_string()] } else { Vec::new() };
        assert_eq!(refusals(p, at), want);
        if step.task.cuts() {
            assert_eq!(build(p, &step.id, Part::Pocket).unwrap_err(), want);
        }
    }
    assert!(timeline(p).unwrap().files.iter().all(|file| file.built.is_none()));
}

fn is_cut(p: &Project) {
    let t = timeline(p).unwrap();
    assert!(t.files[0].complete && t.files[0].errors.is_empty(), "{:?}", t.files[0].errors);
}

#[test]
fn with_neither_a_jaw_nor_a_sweep_typed_no_step_is_cut() {
    is_refused(&swept(false, None, None), NO_SWEEP);
    is_cut(&swept(false, Some(50.0), None));
    let p = swept(false, None, None);
    is_cut(&jawed(p.clone(), HeldOn::Tip));
    // On the bed nothing is asked of a chuck.
    let bed = by_hand(&p);
    assert!((0..bed.steps.len()).all(|at| refusals(&bed, at).is_empty()));
}

/// The far one counts only where it holds the bar, and the first is not taken
/// for it.
#[test]
fn a_second_chucks_sweep_is_asked_for_itself() {
    is_refused(&swept(true, None, None), NO_SWEEP);
    is_refused(&swept(true, None, Some(50.0)), NO_SWEEP);
    is_refused(&swept(true, Some(50.0), None), NO_FAR_SWEEP);
    is_cut(&swept(true, Some(50.0), Some(50.0)));
    is_cut(&jawed(swept(true, None, None), HeldOn::Tip));
    let mut tailstock = swept(false, Some(50.0), None);
    tailstock.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Tailstock);
    is_cut(&tailstock);
}
