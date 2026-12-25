//! The collet left out: on the axis it is the default's, and is kept off the
//! jaws' tips and the bar as a typed one is; on the bed it is not known.

use super::jaws_scene::jawed;
use super::reach_scene::{bar_of, cut, step_says, Far, Lies};
use super::run::{all_round, by_hand, turned_bar};
use super::*;
use crate::build::{build, preview, Part};
use crate::timeline::timeline;

/// A cut whose bit's middle begins at `from` on the bar, 12 of it in the jaws,
/// with the collet and the housing left out.
fn at(lies: Lies, from: f64, depth: f64, out: f64) -> Project {
    let mut p = cut(&bar_of(lies, Far::Free, Some(HeldOn::Tip), out), lies, [from, from + 20.0], depth);
    let machine = &mut p.machine;
    (machine.holder_diameter, machine.holder_height, machine.spindle_diameter, machine.spindle_left, machine.spindle_right) = (None, None, None, None, None);
    jawed(p, HeldOn::Tip)
}

#[test]
fn each_size_is_its_own_or_the_default() {
    let mut p = at(Lies::Flat, 40.0, 2.0, 60.0);
    assert_eq!(collet(&p.machine), [16.0, 20.0]);
    p.machine.holder_diameter = Some(23.0);
    assert_eq!(collet(&p.machine), [23.0, 20.0]);
    (p.machine.holder_diameter, p.machine.holder_height) = (None, Some(9.0));
    assert_eq!(collet(&p.machine), [16.0, 9.0]);
}

/// 8 of the collet and the 2 kept off the tips at 12.
#[test]
fn the_default_collet_is_kept_off_the_jaws_tips() {
    for lies in [Lies::Flat, Lies::OnEdge, Lies::Round] {
        assert_eq!(step_says(&at(lies, 22.01, 2.0, 60.0)), Vec::<String>::new(), "{lies:?}");
        let why = step_says(&at(lies, 21.98, 2.0, 60.0));
        assert!(why.len() == 1 && why[0].contains("the chuck's jaws: no move goes"), "{lies:?} {why:?}");
    }
}

/// Over the bar the simulation keeps it off the material: a cut deeper than the
/// bit sticks out is refused, by the default as by the same collet typed.
#[test]
fn the_default_collet_is_kept_off_the_bar() {
    let says = |p: &Project| preview(p, "cut", Part::Pocket).map(|made| (made.problems.into_iter().map(|p| p.message).collect::<Vec<_>>(), made.built.stick_out, made.built.gcode)).map_err(|why| why);
    for (depth, out, fits) in [(6.0, 60.0, true), (15.0, 11.0, false)] {
        let p = at(Lies::Round, 80.0, depth, out);
        assert_eq!(step_says(&p).is_empty(), fits, "{depth} {out}: {:?}", step_says(&p));
        let mut typed = p.clone();
        (typed.machine.holder_diameter, typed.machine.holder_height) = (Some(16.0), Some(20.0));
        assert_eq!(says(&p), says(&typed));
    }
}

/// The list on the bed, with neither size typed, with the diameter alone and
/// with all of them: every step is built, and cuts the same. With none a file
/// does not say how far a bit is to stick out.
#[test]
fn on_the_bed_a_collet_left_out_is_not_known() {
    let typed = by_hand(&turned_bar(all_round()));
    let cuts = |p: &Project, id: &str| {
        let built = build(p, id, Part::Pocket).unwrap();
        assert_eq!(built.gcode.contains("stick out"), p.machine.holder_diameter.is_some());
        built.gcode.lines().filter(|line| !line.starts_with('(')).map(String::from).collect::<Vec<_>>()
    };
    for collet in [None, Some(3.0)] {
        let mut p = typed.clone();
        (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (collet, None, None);
        for id in ["top", "back", "under", "front"] {
            assert_eq!(cuts(&p, id), cuts(&typed, id), "{id}");
        }
        let t = timeline(&p).unwrap();
        assert!(t.files.iter().all(|file| file.complete && file.errors.is_empty()));
    }
}
