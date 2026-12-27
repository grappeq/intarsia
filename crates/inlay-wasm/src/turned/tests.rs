//! The page's picture of a part's outline, and the bar seen round, step by step.

use std::f64::consts::TAU;

use serde_json::{json, Value};

use super::*;
use crate::round_maps::scene::{hand_over, lathe, part, part_off, step, turned, whole_list, LOW};
use crate::{stock_timeline_now, MODEL_MAPS};

fn outline(triangles: &[f32], project: &Value) -> Value {
    serde_json::from_str(&turned_outline_of(triangles, &project["design"]["models"][0].to_string(), &project.to_string()).unwrap()).unwrap()
}

/// Rings of `sides` corners at `[place, radius]`, open at both ends.
fn rings(profile: &[[f64; 2]], sides: usize) -> Vec<f32> {
    let at = |[x, r]: [f64; 2], j: usize| {
        let (s, c) = (TAU * j as f64 / sides as f64).sin_cos();
        [x, r * c, r * s].map(|v| v as f32)
    };
    let of = |j: usize| profile.windows(2).flat_map(move |w| [at(w[0], j), at(w[1], j), at(w[1], j + 1), at(w[0], j), at(w[1], j + 1), at(w[0], j + 1)]);
    (0..sides).flat_map(of).flatten().collect()
}

#[test]
fn the_outline_of_a_part_counts_from_its_low_end() {
    let mut project = turned(vec![lathe()]);
    let seen = outline(&part(), &project);
    assert_eq!((&seen["error"], &seen["low"], &seen["length"]), (&Value::Null, &json!(LOW), &json!(12.0)));
    // From the axis at one end to the axis at the other, a shoulder two points at one place.
    let points: Vec<[f64; 2]> = serde_json::from_value(seen["points"].clone()).unwrap();
    assert_eq!(points[..5], [[0.0, 0.0], [0.0, 5.0], [5.0, 5.0], [5.0, 4.0], [9.0, 4.0]]);
    assert_eq!(points[points.len() - 2..], [[12.0, 3.0], [12.0, 0.0]]);
    // The cone between them as its flat faces have it, a hair over the round one at most.
    assert!(points[4..points.len() - 1].iter().all(|[x, r]| (r - (4.0 - (x - 9.0) / 3.0)).abs() < 1e-3), "{points:?}");
    assert_eq!(seen["corners"], json!([0.0, 5.0, 9.0, 12.0]));
    assert_eq!(seen["notRound"], json!([]));
    let bar = &seen["bar"];
    // The machine's chuck has no jaws, so that none are drawn round the bar.
    assert_eq!(bar, &json!({ "length": 34.0, "reaches": 7.0, "jawsGrip": { "chuck": null, "secondChuck": null }, "farHeld": true }));
    let mut jaws = project.clone();
    jaws["machine"]["axis"].as_object_mut().unwrap().remove("jaws");
    assert_eq!(outline(&part(), &jaws)["bar"]["jawsGrip"], json!({ "chuck": 13.4, "secondChuck": null }));

    // A square bar sweeps its corners.
    (project["base"]["bar"], project["base"]["thickness"]) = (json!("rectangular"), json!(10.0));
    let reaches = outline(&part(), &project)["bar"]["reaches"].as_f64().unwrap();
    assert!((reaches - 14f64.hypot(10.0) / 2.0).abs() < 1e-4, "{reaches}");
}

/// A part drawn off the bar and set straight again is as long as it is, not as the box
/// round it; and a square stretch of a part is where it is not round.
#[test]
fn a_part_off_the_square_and_a_square_stretch_are_where_they_are() {
    let mut project = turned(vec![lathe()]);
    project["design"]["width"] = json!(60.0);
    project["design"]["height"] = json!(40.0);
    project["base"]["thickness"] = json!(40.0);
    let (s, c) = 31f32.to_radians().sin_cos();
    let drawn: Vec<f32> = part().chunks(3).flat_map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]).collect();
    project["design"]["models"][0]["turn"] = json!(-31.0);
    let seen = outline(&drawn, &project);
    assert!((seen["length"].as_f64().unwrap() - 12.0).abs() < 2e-3, "{}", seen["length"]);
    assert!(seen["low"].as_f64().unwrap() > LOW, "the box round it begins there");

    // Round of 5, square of 5 at its corners from 5 to 9, round of 4.
    let mut part = rings(&[[0.0, 5.0], [5.0, 5.0]], 60);
    part.extend(rings(&[[5.0, 5.0], [9.0, 5.0]], 4));
    part.extend(rings(&[[9.0, 4.0], [12.0, 4.0]], 60));
    let seen = outline(&part, &turned(vec![lathe()]));
    let not_round = &seen["notRound"];
    assert_eq!(not_round.as_array().unwrap().len(), 1, "{not_round}");
    assert!((not_round[0]["from"].as_f64().unwrap() - 5.0).abs() < 0.01 && (not_round[0]["to"].as_f64().unwrap() - 9.0).abs() < 0.01, "{not_round}");
}

/// With no outline to give, why in words and nothing else.
#[test]
fn an_outline_that_cannot_be_says_why() {
    let project = turned(vec![lathe()]);
    let empty = outline(&[], &project);
    assert!(empty["error"].as_str().unwrap().contains("no triangles"), "{empty}");
    assert_eq!((&empty["points"], &empty["corners"], &empty["notRound"]), (&json!([]), &json!([]), &json!([])));
    let mut bed = project.clone();
    let base = bed["base"].as_object_mut().unwrap();
    base.retain(|key, _| !["held", "bar", "farEnd", "heldOn"].contains(&key.as_str()));
    bed["steps"] = json!([]);
    assert!(outline(&part(), &bed)["error"].as_str().unwrap().contains("held on the bed"));
    assert!(turned_outline_of(&[0.0; 8], &project["design"]["models"][0].to_string(), &project.to_string()).is_err());
    assert!(turned_outline_of(&[], "{", &project.to_string()).is_err());
}

fn timeline(project: &Value) -> StockTimeline {
    stock_timeline_now(&project.to_string()).ok().unwrap()
}

/// The number at a place along the bar and round it.
fn at(t: &StockTimeline, point: usize, all: &[f32], along: f64, degrees: f64) -> f32 {
    let grid = t.round_grid(point);
    let [columns, rows, cell, start, _] = grid[..] else { panic!("{grid:?}") };
    assert_eq!(all.len(), (columns * rows) as usize);
    let row = (degrees * rows / 360.0).round() % rows;
    all[(row * columns + ((along - start) / cell).floor()) as usize]
}

/// The bar step by step: not seen round before it is turned, then turned to the part, the
/// same after a turn, with a flat where a facing at 28.6 degrees cut it, and parted off to
/// its neck. The part shows neither colour.
#[test]
fn the_bar_is_seen_round_step_by_step() {
    let project = whole_list();
    hand_over(&project);
    let t = timeline(&project);
    assert!(t.round_grid(0).is_empty() && t.round_radii(0).is_empty() && t.round_against(0).is_empty());
    assert!(t.round_grid(5).is_empty());
    for point in 1..=4 {
        let grid = t.round_grid(point);
        assert!((grid[0] * grid[2] - 34.0).abs() < grid[2] && grid[0] * grid[1] <= 200_000.0 && (grid[3], grid[4]) == (0.0, 7.0), "{grid:?}");
        let (radii, against) = (t.round_radii(point), t.round_against(point));
        for degrees in [28.6, 100.0, 311.25] {
            for (along, radius) in [(LOW + 2.0, 5.0), (LOW + 7.0, 4.0), (LOW + 10.5, 3.5)] {
                let stands = at(&t, point, &radii, along, degrees);
                assert!((stands - radius).abs() < 0.07, "{point} {along} {degrees}: {stands}");
                assert_eq!(at(&t, point, &against, along, degrees), 0.0, "{point} {along} {degrees}");
            }
            assert!(at(&t, point, &against, 5.0, degrees).is_nan());
        }
        assert!(against.iter().all(|d| d.is_nan() || *d == 0.0), "{point}");
    }
    assert_eq!(t.round_radii(1), t.round_radii(2));
    // Between the jaws and what the profile turned down.
    let chuck_side = |point: usize, degrees: f64| at(&t, point, &t.round_radii(point), 12.0, degrees);
    assert!((chuck_side(2, 28.6) - 7.0).abs() < 1e-3 && (chuck_side(3, 28.6) - 6.5).abs() < 0.1, "{} {}", chuck_side(2, 28.6), chuck_side(3, 28.6));
    assert!((chuck_side(3, 331.4) - 7.0).abs() < 1e-3, "at the mirrored side nothing");
    let slot = |point: usize| at(&t, point, &t.round_radii(point), LOW - 1.5, 100.0);
    assert!((slot(4) - 1.0).abs() < 0.05 && slot(3) > 1.5, "{} {}", slot(3), slot(4));
    // Taken through again, and with the kept steps gone on from, the same.
    let again = timeline(&project);
    assert!((0..=4).all(|point| again.timeline.snapshots[point] == t.timeline.snapshots[point]));
}

/// A facing that goes half a millimetre into the collar shows it, where it is round the bar.
/// A stretch not turned shows what is left on it.
#[test]
fn a_cut_into_the_part_and_what_is_left_on_it_are_shown_where_they_are() {
    let mut project = whole_list();
    project["steps"][2]["task"]["depth"] = json!(2.5);
    project["steps"][0]["task"]["to"] = json!(9.0);
    hand_over(&project);
    let t = timeline(&project);
    let (before, after) = (t.round_against(2), t.round_against(3));
    assert!(before.iter().all(|d| d.is_nan() || *d >= 0.0) && at(&t, 2, &before, LOW + 11.0, 200.0) > 1.0);
    let cut = at(&t, 3, &after, LOW + 2.0, 28.6);
    assert!((cut + 0.5).abs() < 0.1, "{cut}");
    assert!([331.4, 208.6, 100.0].iter().all(|degrees| at(&t, 3, &after, LOW + 2.0, *degrees) == 0.0));
}

/// With the part's lines not at hand every number is none, and with no part in the
/// drawing there are no numbers. A list that turns the bar only between its cuts, or one
/// whose turning step is suppressed, has no bar seen round.
#[test]
fn what_is_not_known_round_the_bar_is_not_shown() {
    let mut project = turned(vec![lathe(), part_off()]);
    hand_over(&project);
    assert!(timeline(&project).round_against(1).contains(&0.0));
    let placed: inlay_core::project::PlacedModel = serde_json::from_value(project["design"]["models"][0].clone()).unwrap();
    let of: Project = serde_json::from_value(project.clone()).unwrap();
    let grid = inlay_core::between::laying::Laying::of(&of).unwrap().first();
    let mut only = inlay_core::against::Maps::default();
    only.keep(inlay_core::against::ModelMap::new(&triangles_of(&part()), &placed, grid, 14.0).unwrap()).unwrap();
    MODEL_MAPS.with(|maps| maps.replace(only));
    let t = timeline(&project);
    assert!(t.round_against(2).len() == t.round_radii(2).len() && t.round_against(2).iter().all(|d| d.is_nan()));
    MODEL_MAPS.with(|maps| maps.replace(Default::default()));
    let t = timeline(&project);
    assert!(t.round_against(1).is_empty() && !t.round_radii(1).is_empty());

    project["steps"] = json!([step("t", json!({ "type": "turn", "to": 28.6 })), step("flat", json!({ "type": "facing", "depth": 0.5, "toolId": "t-endmill" }))]);
    let t = timeline(&project);
    assert!((0..=2).all(|point| t.round_grid(point).is_empty()));
    let mut suppressed = lathe();
    suppressed["suppressed"] = json!(true);
    project["steps"] = json!([suppressed]);
    assert!(timeline(&project).round_grid(1).is_empty());
}
