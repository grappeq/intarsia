use std::collections::HashMap;

use super::*;
use crate::gcode::interpret;
use crate::project::{PassDirection, Pattern, Task};
use crate::sim::{simulate_onto, HeightMap, ToolProfile, RAPID_SLACK};
use crate::tools::fixtures::end_mill;
use crate::tools::{Tool, ToolKind};

/// A file with `tool` as T7 from X10 Y10 Z5, its first line of `body` line 8.
fn file(body: &str) -> String {
    format!("G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\n{body}G0 Z5.000\nM5\nG28\nM30\n")
}

/// The problems of `body` cut with `tool` as T7 onto `map`, in stock
/// `thickness` thick.
fn onto(map: &mut HeightMap, tool: Option<Tool>, thickness: f64, body: &str) -> Vec<SimProblem> {
    let tools: HashMap<u32, Tool> = tool.into_iter().map(|t| (7, t)).collect();
    simulate_onto(map, &interpret(&file(body)).unwrap(), &tools, thickness)
}

/// A fresh block 40 by 20 on cells of 0.1 mm.
fn fresh() -> HeightMap {
    HeightMap::new(40.0, 20.0, 0.1)
}

/// The one problem of `problems`, a rapid move, and where it is.
fn the_rapid(problems: &[SimProblem]) -> (u32, RapidAt) {
    assert_eq!(problems.len(), 1, "{problems:?}");
    let p = &problems[0];
    assert_eq!((p.kind, p.message.as_str()), (ProblemKind::Rapid, RAPID));
    (p.line, p.at.expect("a rapid has its place"))
}

/// A rapid straight down into fresh stock is said with the move's ends,
/// its tool, and a place under the bit, where the material stood at the
/// top and the bit came to the move's low end. If this fails, the page is
/// told a wrong spot or depth for a plunge into the stock.
#[test]
fn a_rapid_straight_down_into_fresh_stock_is_placed_under_the_bit() {
    let (line, at) = the_rapid(&onto(&mut fresh(), Some(end_mill()), 10.0, "G0 X20.000 Y10.000\nG0 Z-1.000\n"));
    assert_eq!(line, 9);
    assert_eq!((at.from, at.to, at.tool), ([20.0, 10.0, 5.0], [20.0, 10.0, -1.0], 7));
    let d = at.deepest;
    assert!((d.x - 20.0).hypot(d.y - 10.0) <= 3.175 / 2.0 - RAPID_SLACK, "{d:?}");
    assert_eq!(d.stood, 0.0);
    assert!((d.bit + 1.0).abs() < 1e-9, "{d:?}");
}

/// A pocket with a step in its floor, 3 mm deep on one side of a slanting
/// line and 1 mm on the other: a rapid down to 2 mm onto the step goes into
/// the higher part only, and is placed there with its height. If this
/// fails, the spot said is one where nothing was in the way.
#[test]
fn a_rapid_onto_a_step_in_a_pockets_floor_is_placed_on_the_higher_part() {
    let mut map = fresh();
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            if (8.0..32.0).contains(&x) && (3.0..17.0).contains(&y) {
                map.z[iy * map.nx + ix] = if x + 0.5 * y < 25.0 { -3.0 } else { -1.0 };
            }
        }
    }
    let (_, at) = the_rapid(&onto(&mut map, Some(end_mill()), 10.0, "G0 X20.000 Y10.000\nG0 Z-2.000\n"));
    let d = at.deepest;
    assert!(d.x + 0.5 * d.y >= 25.0, "{d:?}");
    assert!((d.stood + 1.0).abs() < 1e-6 && (d.bit + 2.0).abs() < 1e-9, "{d:?}");
}

/// A rapid aslant into fresh stock goes deepest at its low end, not where
/// it first meets the stock nor at the first cell in the grid's order. If
/// this fails, the page shows a scratch where a plunge went in.
#[test]
fn a_slanting_rapid_is_placed_where_it_went_deepest() {
    let body = "G0 X10.000 Y10.000\nG0 Z0.500\nG0 X30.000 Y14.000 Z-2.000\n";
    let (line, at) = the_rapid(&onto(&mut fresh(), Some(end_mill()), 10.0, body));
    assert_eq!(line, 10);
    assert_eq!((at.from, at.to), ([10.0, 10.0, 0.5], [30.0, 14.0, -2.0]));
    let d = at.deepest;
    assert!((d.x - 30.0).hypot(d.y - 14.0) <= 3.175 / 2.0, "{d:?}");
    assert!(d.stood == 0.0 && (d.bit + 2.0).abs() < 1e-6, "{d:?}");
}

/// Sideways at one height over a floor that rises to the right: the place
/// is where the floor stood highest under the bit, at the move's far end.
#[test]
fn a_sideways_rapid_over_a_rising_floor_is_placed_where_the_floor_stood_highest() {
    let mut map = fresh();
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, _] = map.centre(ix, iy);
            map.z[iy * map.nx + ix] = (-2.0 + x / 20.0) as f32;
        }
    }
    let before = map.clone();
    let (line, at) = the_rapid(&onto(&mut map, Some(end_mill()), 10.0, "G0 X5.000 Y10.000\nG0 Z-1.500\nG0 X25.000 Y11.000\n"));
    assert_eq!(line, 10);
    let d = at.deepest;
    assert!(d.x > 26.0 && (d.bit + 1.5).abs() < 1e-9, "{d:?}");
    assert_eq!(d.stood, before.sample(d.x, d.y).unwrap() as f64);
    assert!(d.stood > -0.68, "{d:?}");
}

/// For any rapid move, with any tool, on stock cut before: the place is the
/// cell where the tool narrower by the slack would take most off, with the
/// height it stood at before, and there is one just where that tool takes
/// anything off. If this fails, the place said is not the deepest.
#[test]
fn the_place_of_any_rapid_is_where_the_narrower_tool_takes_most_off() {
    let tools = [
        ToolProfile::flat(3.175),
        ToolProfile::ball(3.0),
        ToolProfile::v_bit(6.0, 0.2, 60.0),
        ToolProfile::corner_round(8.0, 2.0, 3.0),
    ];
    let mut state = 11u64;
    let mut next = |low: f64, high: f64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((state >> 33) as f64 / (1u64 << 31) as f64)
    };
    let (mut placed, mut none) = (0, 0);
    for tool in &tools {
        let mut map = HeightMap::new(30.0, 20.0, 0.1);
        for k in 0..90 {
            let from = [next(-2.0, 32.0), next(-2.0, 22.0), next(-4.0, 1.0)];
            let mut to = [next(-2.0, 32.0), next(-2.0, 22.0), next(-4.0, 1.0)];
            if k % 3 == 0 {
                to = [from[0], from[1], to[2]];
            }
            let before = map.clone();
            let mut narrow = map.clone();
            narrow.cut(&tool.narrower(RAPID_SLACK), from, to);
            let most = before.z.iter().zip(&narrow.z).map(|(b, n)| b - n).fold(0.0f32, f32::max);
            match map.cut_at_rapid(tool, from, to) {
                Some(d) => {
                    placed += 1;
                    assert!((d.stood - d.bit - most as f64).abs() < 1e-5, "{tool:?} {from:?} {to:?}: {d:?}, {most}");
                    assert_eq!(d.stood, before.sample(d.x, d.y).unwrap() as f64);
                    assert_eq!(narrow.sample(d.x, d.y).unwrap(), d.bit as f32);
                }
                None => {
                    none += 1;
                    assert_eq!(most, 0.0, "{tool:?} {from:?} {to:?}");
                }
            }
        }
    }
    assert!(placed > 100 && none > 20, "{placed} placed, {none} not");
}

/// A bit let down fast beside a wall it only grazes, within the slack, is
/// no problem, as before; a little further in, it is, placed in the wall at
/// the stock's top. If this fails, a right file is said not to be run.
#[test]
fn a_rapid_that_only_grazes_a_wall_has_no_problem_and_one_further_in_is_placed_in_the_wall() {
    let beside = |y: &str| {
        let body = format!("G1 Y10.062 F600\nG1 Z-2.000 F90\nG1 X30.000 F600\nG0 Z5.000\nG0 X20.050 Y{y}\nG0 Z-1.000\n");
        onto(&mut fresh(), Some(end_mill()), 10.0, &body)
    };
    assert_eq!(beside("10.070"), []);
    let (line, at) = the_rapid(&beside("10.090"));
    assert_eq!(line, 13);
    let d = at.deepest;
    assert!(d.y > 11.6 && d.stood == 0.0 && (d.bit + 1.0).abs() < 1e-9, "{d:?}");
}

/// Every other problem carries its kind and no place.
#[test]
fn the_other_problems_carry_their_kind_and_no_place() {
    let kinds = |problems: Vec<SimProblem>| {
        assert!(problems.iter().all(|p| p.at.is_none()), "{problems:?}");
        problems.into_iter().map(|p| (p.kind, p.message)).collect::<Vec<_>>()
    };
    let below = kinds(onto(&mut fresh(), Some(end_mill()), 10.0, "G1 Z-10.500 F90\n"));
    assert_eq!(below, [(ProblemKind::Bottom, "cuts 0.50 mm below the bottom of the stock".to_string())]);
    let deep = kinds(onto(&mut fresh(), Some(end_mill()), 30.0, "G1 Z-23.000 F90\n"));
    assert_eq!(deep, [(ProblemKind::Flutes, "cuts 23.00 mm deep, but the tool's cutting edges are only 22.00 mm long".to_string())]);
    let small = Tool {
        id: "t-small".into(),
        flute_length: None,
        shoulder_length: Some(3.0),
        shank_diameter: 3.175,
        ..Tool::new("Ø1", ToolKind::FlatEnd, 1.0)
    };
    let shank = kinds(onto(&mut fresh(), Some(small), 10.0, "G1 Z-5.000 F90\nG1 X30.000 F300\n"));
    assert_eq!(shank, [(ProblemKind::Shank, "the shank, 3.175 mm wide from 3 mm above the tip, meets material".to_string())]);
    let missing = kinds(onto(&mut fresh(), None, 10.0, "G1 Z-1.000 F90\n"));
    assert!(!missing.is_empty() && missing.iter().all(|(k, m)| *k == ProblemKind::NoTool && m == "tool T7 is used but not defined"), "{missing:?}");
}

/// A rapid move through the stock in a step after others in one file is
/// kept with the list, and comes back from what was kept with its kind,
/// its place and its line in the file, as when it was found. If this fails,
/// the page shows a rapid at another line, or none, once the list is kept.
#[test]
fn the_lists_kept_problems_come_back_with_their_kind_place_and_line() {
    let mut p = crate::build::tests::three_ops();
    let mut late = p.steps[0].clone();
    late.id = "late".into();
    late.region_ids = vec![1];
    late.task = Task::Pocket {
        start_depth: 1.5,
        depth: 2.5,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    };
    p.steps.push(late);
    let fresh = crate::timeline::timeline(&p).unwrap();
    let step = fresh.steps.iter().find(|s| s.step_id == "late").unwrap();
    assert_eq!(step.file, fresh.steps[0].file);
    let rapid = step.problems.iter().find(|q| q.kind == ProblemKind::Rapid).expect("the start below the surface is reached fast");
    let at = rapid.at.unwrap();
    assert!(step.segments.iter().any(|s| s.rapid && s.line == rapid.line && s.from == at.from && s.to == at.to));
    let first_line = step.segments.iter().map(|s| s.line).min().unwrap();
    assert!(first_line > 20, "the step begins at line {first_line}");

    let mut cache = crate::timeline::Cache::default();
    let first = crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
    let again = crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
    assert_eq!(cache.redone, 0);
    for went in [&first, &again] {
        let kept = &went.steps.iter().find(|s| s.step_id == "late").unwrap().problems;
        assert_eq!(kept, &step.problems);
    }
}
