//! The pegs of a part: where they are and how thick, which of its triangles are theirs, the thread each
//! may be for, and that the step takes every one of them for its stretch.

use std::rc::Rc;

use super::*;
use crate::build::facts::facts;
use crate::build::pegs::{pegs, Pegs};
use crate::drawn_threads::tests::Screw;
use crate::holes::Placing;
use crate::lathe::tests::shapes::{about_the_axis, any_profile, ring, skin, Chance, Ring};
use crate::parts::Parts;
use crate::threads::Standard;

fn scene_of(part: &[Triangle]) -> Scene {
    of_the(part.to_vec(), Far::Tailstock, 14.0, thread(1.0, 2.0, |_| ()))
}

/// The pegs of a part, each of which the step takes as it is listed.
fn listed(part: &[Triangle]) -> Pegs {
    let mut scene = scene_of(part);
    let list = pegs(&scene.p, 1, part).unwrap();
    assert_eq!(list.of.len(), part.len());
    for peg in &list.pegs {
        let Task::BarThread(task) = &mut scene.p.steps[0].task else { panic!() };
        (task.from, task.to) = (Some(peg.from), Some(peg.to));
        let is = facts(&scene.p, "x", part).unwrap();
        assert_eq!(is.peg.map(|is| is.across), Some(peg.across), "{peg:?}: {:?}", is.why);
    }
    list
}

fn places(list: &Pegs) -> Vec<[f64; 3]> {
    list.pegs.iter().map(|peg| [peg.from, peg.to, peg.across].map(|v| (v * 1000.0).round() / 1000.0)).collect()
}

/// A chamfer, a rounding into a shoulder, a cone, a groove under 1 mm long and a dome.
fn many() -> Vec<[f64; 2]> {
    let round = (0..=12).map(|i| f64::from(i) / 12.0 * std::f64::consts::FRAC_PI_2).map(|a| [9.0 + 2.0 * a.sin(), 5.0 - 2.0 * a.cos()]);
    let mut profile = vec![[0.0, 2.2], [0.8, 3.0]];
    profile.extend(round);
    profile.extend([[16.0, 5.0], [16.0, 4.0], [16.9, 4.0], [16.9, 5.0], [21.0, 5.0], [27.0, 2.0], [33.3, 2.0]]);
    profile.extend((1..=20).map(|i| f64::from(i) / 20.0 * std::f64::consts::FRAC_PI_2).map(|a| [33.3 + 2.0 * a.sin(), 2.0 * a.cos()]));
    profile
}

#[test]
fn every_stretch_of_one_thickness_is_a_peg() {
    for degrees in [0.0, 17.3] {
        let part = about_the_axis(&turned(&many(), 90), degrees);
        let list = listed(&part);
        assert_eq!(places(&list), [[0.8, 9.0, 6.0], [11.0, 16.0, 10.0], [16.9, 21.0, 10.0], [27.0, 33.3, 4.0]]);
        // A click on any triangle is of the peg it is on, and on a chamfer, a rounding, a cone, a shoulder or
        // an end face of none.
        for (t, of) in part.iter().zip(&list.of) {
            let [low, high] = [f64::min, f64::max].map(|which| t.iter().map(|p| p[0]).reduce(which).unwrap());
            let on = list.pegs.iter().position(|peg| high - low > 0.01 && low >= peg.from - 0.001 && high <= peg.to + 0.001);
            assert_eq!(usize::from(*of), on.map_or(0, |on| on + 1), "{t:?}");
        }
    }
}

/// However the part lies in the bar, and counted from the end that is the low one then.
#[test]
fn as_the_part_lies() {
    let part = turned(&many(), 90);
    let mut scene = scene_of(&part);
    let model = &mut scene.p.design.as_mut().unwrap().models[0];
    (model.turn, model.tilt) = (180.0, Some([23.7, 0.0]));
    *model = crate::parts::sized(&part, model);
    // The part's own axis is put back on the bar's.
    let axis = Placing::of(model, &part).unwrap().point([0.0; 3]);
    (model.at[1], model.lift) = (model.at[1] + 7.0 - axis[1], model.lift + 7.0 - axis[2]);
    let list = pegs(&scene.p, 1, &part).unwrap();
    assert_eq!(places(&list), [[2.0, 8.3, 4.0], [14.3, 18.4, 10.0], [19.3, 24.3, 10.0], [26.3, 34.5, 6.0]]);
    // The triangles are told in the order of the file all the same.
    let of = |x: f64| part.iter().zip(&list.of).filter(|(t, _)| t.iter().all(|p| (p[0] - x).abs() < 0.001) || t.iter().any(|p| p[0] < x) && t.iter().any(|p| p[0] > x)).map(|(_, of)| *of).max();
    assert_eq!([of(5.0), of(14.0), of(20.0), of(30.0)], [Some(4), Some(3), Some(2), Some(1)]);
}

/// Up to 0.02 mm is one thickness, and more is two pegs.
#[test]
fn of_one_thickness_within_two_hundredths() {
    let steps = |by: f64| places(&listed(&turned(&[[0.0, 3.0], [5.0, 3.0], [5.0, 3.0 + by / 2.0], [9.0, 3.0 + by / 2.0]], 60)));
    assert_eq!(steps(0.018), [[0.0, 9.0, 6.018]]);
    assert_eq!(steps(0.024), [[0.0, 5.0, 6.0], [5.0, 9.0, 6.024]]);
    let long = |to: f64| listed(&turned(&[[0.0, 5.0], [4.0, 5.0], [4.0, 3.0], [to, 3.0], [to, 5.0], [9.0, 5.0]], 60)).pegs.len();
    assert_eq!((long(5.0), long(4.99)), (3, 2));
}

/// A flat over a third of the turn is of the peg's length, a hollow over more than half of it ends the
/// peg, and so does a hexagon as thick across its corners.
#[test]
fn round_over_half_the_turn() {
    let flat = |x: f64, share: f64| -> Ring {
        let off = 3.0 * (std::f64::consts::PI * share).cos();
        (x, Box::new(move |turn: f64| if (turn - 1.0).cos() > off / 3.0 { off / (turn - 1.0).cos() } else { 3.0 }))
    };
    let hexagon = |x: f64| -> Ring { (x, Box::new(|turn: f64| 3.0 * (30f64.to_radians()).cos() / (turn.rem_euclid(60f64.to_radians()) - 30f64.to_radians()).cos())) };
    let with = |rings: [Ring; 2]| {
        let [a, b] = rings;
        listed(&skin(&[ring(0.0, 3.0), ring(6.0, 3.0), a, b, ring(14.0, 3.0), ring(20.0, 3.0)], 360))
    };
    let third = with([flat(6.0, 0.33), flat(14.0, 0.33)]);
    assert_eq!(places(&third), [[0.0, 20.0, 6.0]]);
    // What lies deeper is not of its skin.
    assert!(third.of.iter().any(|of| *of == 0) && third.of.iter().any(|of| *of == 1));
    // Half a millimetre lower over a share of the turn.
    let hollow = |x: f64, share: f64| -> Ring { (x, Box::new(move |turn: f64| if turn.rem_euclid(std::f64::consts::TAU) < std::f64::consts::TAU * share { 2.5 } else { 3.0 })) };
    assert_eq!(places(&with([hollow(6.0, 0.4), hollow(14.0, 0.4)])), [[0.0, 20.0, 6.0]]);
    let half = [[0.0, 6.0, 6.0], [14.0, 20.0, 6.0]];
    assert_eq!(places(&with([hollow(6.0, 0.6), hollow(14.0, 0.6)])), half);
    assert_eq!(places(&with([hexagon(6.0), hexagon(14.0)])), half);
}

/// A thread that is drawn has crests as thick all along, and is no peg.
#[test]
fn a_drawn_thread_is_no_peg() {
    for starts in [1, 3] {
        assert_eq!(listed(&Screw { starts, ..Screw::of(6.0, 1.0) }.part(0.02)).pegs, []);
    }
}

/// The step takes all that is listed, whatever the part, and nothing long that is level is left out.
#[test]
fn whatever_is_listed_the_step_takes() {
    let mut chance = Chance(7);
    let mut seen = 0;
    for k in 0..40 {
        let profile = any_profile(&mut chance);
        let part = about_the_axis(&turned(&profile, 48), 7.7 * f64::from(k));
        let scene = scene_of(&part);
        if pegs(&scene.p, 1, &part).is_err() {
            continue;
        }
        let list = listed(&part);
        seen += list.pegs.len();
        for w in profile.windows(2).filter(|w| w[0][1] == w[1][1] && w[0][1] > 0.1 && w[1][0] - w[0][0] > 1.01) {
            let half = (w[0][0] + w[1][0]) / 2.0 - profile[0][0];
            assert!(list.pegs.iter().any(|peg| peg.from < half && peg.to > half), "{profile:?}: {:?}", list.pegs);
        }
    }
    assert!(seen > 30, "{seen}");
}

/// The size a peg may be for, by its thickness.
fn sizes(across: f64) -> Vec<&'static str> {
    let list = listed(&turned(&[[0.0, across / 2.0], [8.0, across / 2.0]], 120));
    let [peg] = &list.pegs[..] else { panic!("{:?}", list.pegs) };
    for one in &peg.threads {
        let line = crate::threads::find(one.standard, one.name).unwrap();
        assert_eq!([line.diameter, line.pitch], [one.diameter, one.pitch]);
    }
    let order: Vec<usize> = peg.threads.iter().map(|one| Standard::ALL.iter().position(|of| *of == one.standard).unwrap()).collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]));
    peg.threads.iter().map(|one| one.name).collect()
}

#[test]
fn the_thread_nearest_above() {
    // As a bought screw is drawn and as it is called.
    for across in [5.8, 5.9, 5.97, 6.0, 6.015] {
        assert_eq!(sizes(across), ["M6×1", "M6×0.75", "1/4-20", "1/4-28"], "{across}");
    }
    assert_eq!(sizes(6.1), ["M7×1", "1/4-20", "1/4-28"]);
    // The coarsest of a table's that are as thick.
    assert_eq!(sizes(11.9), ["M12×1.75", "M12×1.5", "1/2-13", "1/2-20"]);
    assert_eq!(sizes(12.6), ["1/2-13", "1/2-20"]);
    assert_eq!(sizes(13.0), [""; 0]);
    // The root of an M10 is thicker than this one, and of a 3/8-24: nothing would be cut.
    assert_eq!(sizes(8.04), ["3/8-16"]);
}

/// A part the step would not have is refused in the step's words, which are the grooves' too.
#[test]
fn a_part_the_step_would_not_have() {
    let part = turned(&many(), 60);
    let refused = |part: &[Triangle], change: &dyn Fn(&mut Scene)| {
        let mut scene = scene_of(&part);
        change(&mut scene);
        let why = pegs(&scene.p, 1, part).unwrap_err();
        let models = scene.p.design.as_ref().unwrap().models.clone();
        scene.parts = models.iter().fold(Parts::none(), |parts, model| parts.with(1, Rc::new(crate::parts::placed(part, model))));
        assert_eq!(file_of(&scene).unwrap_err(), [why.clone()]);
        why
    };
    assert!(refused(&[&part[..400], &part[401..]].concat(), &|_| ()).contains(" has gaps "));
    refused(&part, &|scene| scene.p.base.held = Default::default());
    refused(&part, &|scene| scene.p.design.as_mut().unwrap().models.clear());
    refused(&part, &|scene| scene.p.design.as_mut().unwrap().models[0].size[0] += 1.0);
    // Off the axis it has no peg.
    let mut off = scene_of(&part);
    off.p.design.as_mut().unwrap().models[0].lift += 0.3;
    assert_eq!(pegs(&off.p, 1, &part).unwrap().pegs, []);
}
