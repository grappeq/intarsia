//! Cuts made while the bar turns, against what the app holds of a file: the
//! angle each step is cut at, the flat simulation, and the file of several
//! steps joined.

use std::collections::HashMap;

use super::run::{all_round, turned_bar};
use crate::axis::misturned;
use crate::build::{build, join_at, Built, Part};
use crate::gcode::{interpret_on_axis, Interpreted, Segment};
use crate::sim::{simulate_segments_held, HeightMap, ProblemKind, TURNS_ON_FLAT};
use crate::toolpath::Move;
use crate::tools::fixtures::end_mill;

const TRAVEL: f64 = 38.5;

/// A bar wound to 390, called back to 30 and turned to `then`, a cut each time.
fn file(then: &str) -> (String, Interpreted) {
    let text = format!(
        "G90 G94\nG21\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T1\nS12000 M3\nG0 A0.000\nG0 X10.000\nG0 Y5.000\nG0 Z38.500\n\
         G93\nG1 Z-1.000 F6.000\nG1 X20.000 A390.000 F1.000\nG94\nG0 Z38.500\nG92.4 A0 S0\nG1 Z-2.000 F300\nG0 Z38.500\n\
         G0 A{then}\nG1 Z-3.000 F300\nG0 Z38.500\nM5\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nG28\nM30\n"
    );
    let read = interpret_on_axis(&text, [0.0; 3], TRAVEL).unwrap();
    (text, read)
}

#[test]
fn a_step_at_a_locked_angle_is_held_against_where_a_cut_left_the_bar() {
    let (text, read) = file("90.000");
    let cut = |z: f64| read.segments.iter().filter(move |s| !s.rapid && s.to[2] == z);
    let wrong = |z: f64, angle: Option<f64>| misturned(&text, &read, cut(z), angle);
    // The first cut at 0, the one after the calling back at 30, the last at 90.
    for (z, right) in [(-2.0, 30.0), (-3.0, 90.0)] {
        assert_eq!(wrong(z, Some(right)), None);
        for other in [0.0, 390.0, 60.0] {
            assert!(wrong(z, Some(other)).unwrap().contains(&format!("at A{right:.3}")), "{z} {other}");
        }
    }
    // The way up after the cut that turned is at the angle it ended at.
    let up = read.segments.iter().position(|s| s.turns.is_some()).unwrap() + 1;
    assert_eq!(misturned(&text, &read, &read.segments[up..=up], Some(390.0)), None);
    assert!(misturned(&text, &read, &read.segments[up..=up], Some(0.0)).is_some());
    // One that turns is at no one angle, and is asked for none.
    let turning = || read.segments.iter().filter(|s| s.turns.is_some());
    assert_eq!(turning().count(), 1);
    assert_eq!(misturned(&text, &read, turning(), Some(12.0)), None);
    assert_eq!(misturned(&text, &read, &read.segments, None), None);
    // But that some angle was said since the tool was put in.
    let unsaid = Interpreted { turns: Vec::new(), ..read.clone() };
    assert!(misturned(&text, &unsaid, turning(), None).unwrap().contains("no angle of the 4th axis"));
}

/// Nothing comes off a flat map for a cut that turns, and it is said, by its
/// line, whatever else is asked of the run; the other moves cut as ever.
#[test]
fn a_flat_stock_takes_nothing_off_for_a_cut_that_turns_and_says_so() {
    let (_, read) = file("90.000");
    let tools = HashMap::from([(1, end_mill())]);
    let fresh = || HeightMap::new(40.0, 20.0, 0.2);
    let turning: Vec<Segment> = read.segments.iter().filter(|s| s.turns.is_some()).cloned().collect();
    let mut map = fresh();
    let (problems, feeding, _) = simulate_segments_held(&mut map, &turning, &tools, 10.0, None);
    assert_eq!(map.z, fresh().z);
    assert_eq!(problems.iter().map(|p| (p.line, p.kind, p.message.as_str())).collect::<Vec<_>>(), [(turning[0].line, ProblemKind::Turning, TURNS_ON_FLAT)]);
    assert_eq!(ProblemKind::Turning.name(), "turning");
    assert_eq!(feeding, Default::default());

    let others: Vec<Segment> = read.segments.iter().filter(|s| s.turns.is_none()).cloned().collect();
    let [mut with, mut without] = [fresh(), fresh()];
    let said = simulate_segments_held(&mut with, &read.segments, &tools, 10.0, None).0;
    let alone = simulate_segments_held(&mut without, &others, &tools, 10.0, None).0;
    assert_eq!(with.z, without.z);
    assert_ne!(with.z, fresh().z);
    assert_eq!(said.len(), alone.len() + 1);
}

/// A part of a joined file that turns the bar in its cuts, there and back past
/// a turn, among parts at locked angles: its cuts are timed, theirs are as
/// they were, and what follows starts from where it left the tool.
#[test]
fn a_part_that_turns_in_its_cuts_joins_with_others() {
    let p = turned_bar(all_round());
    let places: Vec<usize> = p.steps.iter().enumerate().filter(|(_, s)| s.task.cuts()).map(|(at, _)| at).collect();
    let mut own: Vec<Built> = places.iter().map(|&at| build(&p, &p.steps[at].id, Part::Pocket).unwrap()).collect();
    let joined = |own: &[Built]| {
        let parts: Vec<(&str, &Built)> = places.iter().zip(own).map(|(&at, b)| (p.steps[at].name.as_str(), b)).collect();
        join_at(&p, &parts, &places, places[0], "stock").unwrap()
    };
    let before = joined(&own);
    let moves = &mut own[1].program.moves;
    let angle = moves.iter().find_map(|m| if let Move::Turn { a } = m { Some(*a) } else { None }).unwrap();
    let last = moves.iter().rposition(|m| matches!(m, Move::Feed { .. })).unwrap();
    let Move::Feed { to, .. } = moves[last] else { unreachable!() };
    let up = moves.iter().rev().find_map(|m| if let Move::Rapid { to } = m { Some(to[2]) } else { None }).unwrap();
    let further = [to[0] + 0.25, to[1], to[2]];
    moves.truncate(last + 1);
    moves.push(Move::FeedTurn { to: further, a: angle + 400.0, feed: 200.0 });
    moves.push(Move::FeedTurn { to, a: angle, feed: 200.0 });
    moves.push(Move::Rapid { to: [to[0], to[1], up] });
    moves.push(Move::SpindleOff);
    let after = joined(&own);
    let gcode = &after.built.gcode;
    assert_eq!((gcode.matches("\nG93\n").count(), gcode.matches("\nG94\n").count()), (1, 1));
    assert_eq!(after.built.interpreted.turning.len(), 2);
    let span = |text: &str, starts: &[u32], k: usize| {
        let to = starts.get(k + 1).map_or(usize::MAX, |s| *s as usize - 1);
        text.lines().enumerate().filter(|(n, _)| *n + 1 >= starts[k] as usize && *n < to).map(|(_, l)| l.to_string()).collect::<Vec<_>>()
    };
    for k in [0, 2, 3] {
        // From the turn on: where the tool comes from differs, not where it goes.
        let cuts = |lines: Vec<String>| lines.into_iter().skip_while(|l| !l.starts_with("G1")).collect::<Vec<_>>();
        let (was, is) = (cuts(span(&before.built.gcode, &before.starts, k)), cuts(span(gcode, &after.starts, k)));
        assert!(was.len() > 3);
        assert_eq!(is, was, "{k}");
    }
    assert!(after.built.stats.minutes > 0.0 && after.built.stats.per_tool[0].minutes.is_finite());
    let of_tools: f64 = after.built.stats.per_tool.iter().map(|t| t.minutes).sum();
    assert!((of_tools - after.built.stats.minutes).abs() < 1e-9);
}
