//! Which cut over the stem of a lathe profile is let off as a flat of the part that runs out
//! over it, and how far the stem goes where a dome or a cone's tip comes out of it. The bar
//! is 14 across, the part 10 across from 20 to 35, and the stem 9.6 thick from 16.835 on.

use super::driven::{drawn, hole_of, holed_at, two};
use super::driven_stems::{into, stems, THICK};
use super::lathe_roughed::{BAR, LOW};
use super::part_off_cut::list;
use super::parts_above::with_askew;
use super::turning_tasks::{lathe, part_off, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::gcode::Segment;
use crate::lathe::tests::shapes::turned;
use crate::turn::tests::pocket;

fn first() -> Step {
    lathe("turned", |_| ())
}

fn warned() -> [String; 1] {
    [into("turned", THICK)]
}

/// With two shapes in the one step, `a` and `b` from place to place along the bar.
fn two_shapes(depth: f64, a: [f64; 2], b: [f64; 2]) -> Vec<String> {
    let step = Step { region_ids: vec![0, 1], ..pocket("x", 0, depth) };
    let mut scene = drawn(two(Far::Tailstock, vec![first(), step]), a[0], a[1]);
    let ring = |[from, to]: [f64; 2]| vec![[from, 4.0], [to, 4.0], [to, 10.0], [from, 10.0]];
    scene.p.design.as_mut().unwrap().regions[1].outer = ring(b);
    stems(&scene)
}

#[test]
fn a_pocket_on_the_part_hides_none_in_the_stem() {
    assert_eq!(two_shapes(4.4, [14.0, 19.6], [20.6, 31.0]), warned());
    assert_eq!(two_shapes(3.5, [14.0, 19.6], [20.6, 31.0]), warned());
    // The other way round, with the stem's own cut the one drawn last.
    assert_eq!(two_shapes(4.4, [20.6, 31.0], [14.0, 19.6]), warned());
    // Both on the part, and both clear of the stem.
    assert_eq!(two_shapes(4.4, [20.6, 25.0], [26.0, 31.0]), [""; 0]);
}

#[test]
fn a_hole_in_the_part_hides_none_in_the_stem() {
    let of = |a: [f64; 2], b: [f64; 2]| {
        let step = Step { region_ids: vec![0, 1], ..hole_of(4.0) };
        let mut scene = holed_at(two(Far::Tailstock, vec![first(), step]), a);
        scene.p.design.as_mut().unwrap().regions[1].outer = drawn_circle(1, b, 3.0).outer;
        stems(&scene)
    };
    assert_eq!(of([18.2, 7.0], [21.7, 7.0]), warned());
    assert_eq!(of([21.7, 7.0], [18.2, 7.0]), warned());
    // Side by side round the bar.
    assert_eq!(of([18.2, 5.0], [21.4, 8.6]), warned());
    assert_eq!(of([21.7, 7.0], [25.2, 7.0]), [""; 0]);
}

/// What is said of step `id`, below the profile, where its file has these cuts alone with
/// the flat mill of 3.175 it has: each from one place to another, along the bar, across it
/// from the axis and over the axis.
fn with_cuts(scene: &Scene, id: &str, cuts: &[[[f64; 3]; 2]]) -> Vec<String> {
    let mut built = build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).unwrap();
    let index = scene.p.steps.iter().position(|step| step.id == id).unwrap();
    let one: Segment = built.interpreted.segments.iter().find(|s| !s.rapid).unwrap().clone();
    let [y, z] = [built.stock.height / 2.0, -built.stock.thickness / 2.0];
    let at = |[x, across, up]: [f64; 3]| [x, across + y, up + z];
    built.interpreted.segments = cuts.iter().map(|[from, to]| Segment { from: at(*from), to: at(*to), ..one.clone() }).collect();
    let built = crate::build::driven::checked(&scene.p, index, built, &scene.parts, &[]).unwrap();
    built.warnings.into_iter().filter(|line| line.contains("the stem")).collect()
}

fn of_cuts(cuts: &[[[f64; 3]; 2]]) -> Vec<String> {
    with_cuts(&drawn(two(Far::Tailstock, vec![first(), pocket("x", 0, 3.5)]), 24.0, 31.0), "x", cuts)
}

#[test]
fn one_cut_that_goes_on_over_the_end_is_let_off_no_deeper() {
    let flat = [[17.0, 0.0, 3.0], [30.0, 0.0, 3.0]];
    assert_eq!(of_cuts(&[flat]), [""; 0]);
    assert_eq!(of_cuts(&[[flat[1], flat[0]]]), [""; 0]);
    // The same deeper over the stem, by a tenth and by a hundredth.
    for deeper in [0.1, 0.01] {
        assert_eq!(of_cuts(&[flat, [[17.0, 0.0, 3.0 - deeper], [18.0, 0.0, 3.0 - deeper]]]), warned());
    }
    // Falling towards the chuck, and rising.
    assert_eq!(of_cuts(&[[[17.0, 0.0, 2.8], [30.0, 0.0, 3.4]]]), warned());
    assert_eq!(of_cuts(&[[[17.0, 0.0, 3.4], [30.0, 0.0, 2.8]]]), [""; 0]);
}

#[test]
fn a_cut_beside_the_one_from_the_part_is_none_of_it() {
    // At another angle of the bar: a mill's width apart, and joined by one across the stem.
    let part = [[21.0, 2.0, 3.0], [30.0, 2.0, 3.0]];
    let beside = [[18.0, -2.0, 3.0], [18.2, -2.0, 3.0]];
    assert_eq!(of_cuts(&[part]), [""; 0]);
    assert_eq!(of_cuts(&[part, beside]), warned());
    assert_eq!(of_cuts(&[part, beside, [[18.2, -2.0, 3.0], [21.0, 2.0, 3.0]]]), warned());
    // With a wall between them along the bar, and without one.
    let of_gap = |gap: f64| of_cuts(&[[[17.5, 0.0, 3.0], [18.5, 0.0, 3.0]], [[21.675 + gap, 0.0, 3.0], [30.0, 0.0, 3.0]]]);
    assert_eq!(of_gap(0.5), warned());
    assert_eq!(of_gap(-3.0), [""; 0]);
    // It goes no millimetre into the part.
    assert_eq!(of_cuts(&[[[17.0, 0.0, 3.0], [19.0, 0.0, 3.0]]]), warned());
    // Its side a little askew, as a drawn one, and far more.
    assert_eq!(of_cuts(&[[[17.0, 0.8, 3.0], [30.0, 0.0, 3.0]]]), [""; 0]);
    assert_eq!(of_cuts(&[[[17.0, 2.0, 3.0], [24.0, -2.0, 3.0]]]), warned());
}

/// A square bar turns as a round one as far as its corners reach, and its flat is asked the
/// same, at a slant too.
#[test]
fn the_stem_in_a_square_bar_is_warned_of() {
    let scene = |steps: Vec<Step>, from: f64, to: f64| {
        let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
        drawn(Scene::bar_of(BarShape::Rectangular, Far::Tailstock, BAR).with(&part, 20.0, [0.0; 2]).steps(steps), from, to)
    };
    for (depth, from, to, said) in [(3.5, 14.0, 19.6, true), (2.0, 14.0, 19.6, false), (3.5, 14.0, 31.0, false), (4.6, 14.0, 31.0, true), (3.5, 22.0, 31.0, false)] {
        let of = stems(&scene(vec![first(), pocket("x", 0, depth)], from, to));
        assert_eq!(of, if said { warned().to_vec() } else { vec![] }, "{depth} {from} {to}");
    }
}

/// The flat of a part, with the bar locked at 28.6 degrees: of a part from [`LOW`] on, whose
/// low end is 5 thick from the axis.
#[test]
fn a_flat_at_a_slant_is_asked_at_its_own_angle() {
    let (scene, ..) = list(Far::Tailstock, 2.0);
    let own = build_listed(&scene.p, "flat", Part::Pocket, None, None, &scene.parts).unwrap();
    assert!(!own.warnings.iter().any(|line| line.contains("the stem")), "{:?}", own.warnings);
    let of = |from: f64, to: f64, up: f64| with_cuts(&scene, "flat", &[[[LOW + from, 0.0, up], [LOW + to, 0.0, up]]]);
    let warned = [warned()[0].replace("at 20 mm", &format!("at {LOW} mm"))];
    assert_eq!(of(-2.0, -1.8, 3.5), warned);
    assert_eq!(of(-2.0, 12.0, 3.5), [""; 0]);
    assert_eq!(of(-2.0, 12.0, 2.0), warned);
    assert_eq!(of(3.0, 12.0, 2.0), [""; 0]);
}

/// A part drawn askew and set straight by a turn begins inside the box round it.
#[test]
fn the_stem_of_a_part_that_is_askew_is_warned_of() {
    for turn in [30.0, -17.3] {
        let of = |depth: f64, from: f64, till: f64| {
            let bar = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR);
            let scene = with_askew(bar, &turned(&[[0.0, 5.0], [15.0, 5.0]], 48), turn, 20.0);
            stems(&drawn(scene.steps(vec![first(), pocket("x", 0, depth)]), from, till))
        };
        assert_eq!(of(3.5, 14.0, 19.6), warned(), "{turn}");
        assert_eq!(of(3.5, 14.0, 31.0), [""; 0], "{turn}");
        assert_eq!(of(3.5, 22.0, 31.0), [""; 0], "{turn}");
    }
}

/// A dome of a radius of 5 comes out of the stem 0.58 mm from its tip, and a cone that is
/// 1 across at its tip and 10 across 12 mm on, 1.33 mm from there: the neck of 2 is its stem.
#[test]
fn the_stem_goes_on_over_the_tip_of_a_dome_and_a_cone() {
    let round = |x: f64| (25.0 - (x - 5.0).powi(2)).max(0.0).sqrt();
    let mut dome: Vec<[f64; 2]> = (0..=20).map(|i| f64::from(i) * 0.25).map(|x| [x, round(x)]).collect();
    dome.push([15.0, 5.0]);
    let cone = vec![[0.0, 0.5], [12.0, 5.0], [15.0, 5.0]];
    let scene = |shape: &[[f64; 2]], step: Step, at: f64, wide: f64| {
        let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&turned(shape, 60), 20.0, [0.0; 2]);
        let mut drill = Tool { diameter: wide, ..twist_drill() };
        drill.cutting[0].stepover = wide / 2.0;
        scene.p.tools.push(drill);
        let mut scene = scene.steps(vec![first(), step]);
        scene.p.design.as_mut().unwrap().regions[0].outer = drawn_circle(0, [at, 7.0], wide).outer;
        stems(&scene)
    };
    for (shape, thick, inside) in [(&dome, "4.65", 20.3), (&cone, "2", 20.5)] {
        let warned = [into("turned", thick)];
        let of = |at: f64, wide: f64, depth: f64| scene(shape, hole_of(depth), at, wide);
        // Wholly between the tip and where the part comes out of the stem.
        assert_eq!(of(inside, 0.4, 13.0), warned);
        assert_eq!(of(inside, 0.4, 7.0), warned);
        assert_eq!(of(inside, 0.4, 3.0), [""; 0]);
        // In the part alone, and one that goes on into it.
        assert_eq!(of(24.0, 0.4, 13.0), [""; 0]);
        assert_eq!(of(22.0, 3.0, 13.0), [""; 0]);
        // Over the tip and the stem.
        assert_eq!(of(20.0, 0.6, 13.0), warned);
        // Its own parting off, and a flat that runs out over it.
        let off = |neck: f64| scene(shape, part_off("x", move |task| task.neck = neck), 24.0, 0.4);
        assert_eq!((off(1.0), off(0.0)), (vec![], vec![]));
    }
    let flat = |depth: f64, from: f64| {
        let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&turned(&dome, 60), 20.0, [0.0; 2]).steps(vec![first(), pocket("x", 0, depth)]);
        stems(&drawn(scene, from, 31.0))
    };
    for from in [17.0, 20.1, 23.0] {
        assert_eq!(flat(4.4, from), [""; 0], "{from}");
    }
    assert_eq!(flat(5.5, 17.0), [into("turned", "4.65")]);
    // On the part alone, as deep as it is asked, as on one with a square end.
    assert_eq!(flat(5.5, 23.0), [""; 0]);
    // A square end has no such place.
    assert_eq!(stems(&holed_at(two(Far::Tailstock, vec![first(), hole_of(13.0)]), [21.6, 7.0])), [""; 0]);
}
