//! A part's hole drilled at a slant through the list: the stock after it, seen
//! at the angle, what is said of the material above it, and what the list
//! keeps of it.

use super::slant::facing;
use super::slant_tied::{clearing, drilling, held, shape, with, Way, PLAIN, ROUND};
use super::no_walls::no_walls;
use super::*;
use crate::parts::Parts;
use crate::project::{FeatureKind, FromModel, LevelEnds, Up};
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline, timeline_with, Cache, Timeline};
use crate::turn::tests::flat::{turn_to, BAR, BOX, HOLE};
use crate::turn::Lying;

fn went_well(t: &Timeline) {
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    assert!(t.files.len() == 1 && t.files[0].complete, "{:?}", t.files[0].errors);
}

/// The hole stands in the stock seen at the angle within two cells of where
/// the part has it and as deep as its floor, and the flat round it at its own
/// height; and after the bar is turned on, seen at the angle, it is there.
#[test]
fn the_stock_seen_at_the_slant_has_the_hole_where_the_part_has_it() {
    let turned = Way { up: Up::PlusY, turn: 23.0, at: [18.0, -4.0], ..PLAIN };
    for (way, size) in [(PLAIN, BAR), (turned, BAR), (Way { lift: 13.5, ..PLAIN }, ROUND)] {
        let p = held(way, size);
        let p = with(&p, vec![turn_to("t", 30.0), clearing(&p), drilling(&p), turn_to("on", 100.0)]);
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, None).unwrap();
        went_well(&t);
        let file = |t: &Timeline| t.files[0].built.as_ref().unwrap().gcode.clone();
        assert_eq!(file(&t), file(&timeline(&p).unwrap()));
        let [_, wide, high] = Lying::at(Angle::of(30.0).unwrap()).size_in(&p);
        let floor = way.in_the_file([HOLE[0], HOLE[1], BOX[2] - HOLE[3]], size);
        let flat = way.in_the_file([30.0, 5.0, BOX[2]], size);
        let onto = |at: [f64; 3]| [at[0] - 34.0, at[1] + wide / 2.0, at[2] - high / 2.0];
        let (floor, flat) = (onto(floor), onto(flat));
        for after in [2, 3] {
            let seen = stock_after(&cache, &p, after).unwrap().seen_at(Angle::of(30.0).unwrap()).unwrap();
            let map = &seen.map;
            let near = 2.0 * map.cell;
            let top = |x: f64, y: f64| f64::from(map.sample(x, y).unwrap());
            // Turned on, what is seen again is read through the grid of the
            // other view: up to two cells higher, never lower.
            let within = |got: f64, want: f64| got >= want - 0.02 && got <= want + if after == 2 { 0.02 } else { near };
            assert!(within(top(floor[0], floor[1]), floor[2]), "{after}: {} {}", top(floor[0], floor[1]), floor[2]);
            assert!(within(top(flat[0], flat[1]), flat[2]), "{after}: {} {}", top(flat[0], flat[1]), flat[2]);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let at = |r: f64| top(floor[0] + dx * r, floor[1] + dy * r);
                assert!(within(at(2.5 - near), floor[2]), "{after} {dx} {dy}: {}", at(2.5 - near));
                assert!(at(2.5 + near) >= flat[2] - 0.02, "{after} {dx} {dy}: {}", at(2.5 + near));
            }
        }
    }
}

/// With the material above the flat still there the list says so of the
/// drilling, which begins at the flat, and gives no whole file to run.
#[test]
fn a_drilling_under_material_that_still_stands_is_a_problem_of_the_list() {
    let p = held(PLAIN, BAR);
    let p = with(&p, vec![turn_to("t", 30.0), drilling(&p)]);
    let t = timeline(&p).unwrap();
    assert!(!t.steps[1].problems.is_empty(), "{:?} {:?}", t.steps[1].warnings, t.steps[1].errors);
    let built = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap();
    assert!(built.before.iter().chain(&built.warnings).any(|line| line.contains("gone")), "{:?} {:?}", built.before, built.warnings);
}

/// A drilling at a slant is a cut from one more direction.
#[test]
fn a_drilling_at_a_slant_counts_as_a_direction() {
    let _open = no_walls();
    let p = held(PLAIN, BAR);
    let p = with(&p, vec![turn_to("t", 30.0), drilling(&p)]);
    let t = timeline(&p).unwrap();
    // The list's own steps, after as many turned elsewhere and faced as a
    // list may cut from with nothing said.
    let mut long = p.clone();
    let mut steps = Vec::new();
    let turned = |k: usize| 40.0 + 5.0 * k as f64;
    let faced = with(&p, vec![turn_to("t", 40.0), facing("f", 0.5)]);
    let mut other = faced.clone();
    other.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    other.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
    let went = timeline(&other).unwrap();
    assert!(went.steps[1].errors.is_empty(), "{:?}", went.steps[1].errors);
    long.steps.clear();
    for k in 0..MANY_DIRECTIONS {
        long.steps.extend([turn_to(&format!("t{k}"), turned(k)), facing(&format!("f{k}"), 0.5)]);
        steps.extend(went.steps.iter().cloned());
    }
    let mut without = steps.clone();
    crate::axis::warn_of_many(&long, &mut without);
    assert!(without.iter().all(|went| !went.warnings.iter().any(|line| line.contains("directions"))));
    long.steps.extend(p.steps.iter().cloned());
    steps.extend(t.steps.iter().cloned());
    crate::axis::warn_of_many(&long, &mut steps);
    let said: Vec<usize> = steps.iter().enumerate().filter(|(_, went)| went.warnings.iter().any(|line| line.contains("directions"))).map(|(k, _)| k).collect();
    assert_eq!(said, [steps.len() - 1]);
}

/// What a step above left on a floor is known by how thick the bar is as it
/// lies: an end typed there builds the drilling under it anew, where the
/// first lie's thickness would have it as it was.
#[test]
fn an_end_typed_above_the_drilling_builds_it_anew() {
    let base = held(PLAIN, BAR);
    let outline = shape(&base, FeatureKind::Outline);
    let design = base.design.as_ref().unwrap();
    let feature = design.regions.iter().find(|r| r.id == outline).unwrap().feature.clone().unwrap();
    let high = Lying::at(Angle::of(30.0).unwrap()).size_in(&base)[2];
    // The flat, 14.5 + 14 cos 30 up.
    let up = 14.5 + 14.0 * 0.75f64.sqrt();
    let level = feature.areas.iter().find(|a| (a.floor - up).abs() < 1e-3).unwrap();
    let list = |short: f64| {
        let mut clear = clearing(&base);
        if short > 0.0 {
            let ends = LevelEnds { start: None, depth: Some(FromModel::to_thousandths(high - up - short)) };
            clear.from_model.as_mut().unwrap().level_cuts.entry(outline).or_default().insert(level.key.clone(), ends);
        }
        with(&base, vec![turn_to("t", 30.0), clear, drilling(&base)])
    };
    let mut cache = Cache::default();
    let mut files = Vec::new();
    for short in [0.0, 0.5, 2.0, 0.0] {
        let p = list(short);
        let kept = timeline_with(&p, &mut cache, None).unwrap();
        let fresh = crate::timeline::timeline_given(&p, &mut Cache::default(), None, &Parts::none()).unwrap();
        let gcode = |t: &Timeline| t.steps[2].part.as_ref().unwrap().as_ref().as_ref().unwrap().gcode.clone();
        assert!(gcode(&kept) == gcode(&fresh), "{short}");
        assert!(fresh.steps[2].problems.is_empty(), "{short}: {:?}", fresh.steps[2].problems);
        files.push(gcode(&kept));
    }
    assert!(files[0] != files[1] && files[1] != files[2] && files[0] == files[3]);
}
