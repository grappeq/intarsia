//! How much a cut of a lathe profile on picked faces takes at once where the mill goes round the
//! bar, held against its row's depth as [`super::picked_faces_taken`] holds one along it; that no
//! sweep is left out for what its neighbour found; and how fast the sweeps go, worked out from
//! the lines of the file.

use super::picked_faces_along::{LOW, ROUND};
use super::picked_faces_round::{cuts_of, hold_beside, round, scene, turns};
use super::picked_faces_taken::{collared, coned, holds_the_depth, only, with_four};
use crate::axis::{module_of, BarShape};
use crate::lathe::faces::tests::shapes::{along, tapered_hexagon};
use crate::lathe::faces::STAYS;

fn beside_a_collar(mill: &str, turned: f64) {
    let (part, picked) = collared(turned);
    let scene = scene(&part, &picked, BarShape::Round, 14.0, only(mill));
    let (file, _) = hold_beside(&scene, &part, &picked, &[], 0.03, STAYS);
    assert!(file.gcode.contains("G93"), "no cut turns the bar");
    holds_the_depth(&scene, &file, [25.0, 60.0]);
    assert_eq!(file.warnings, [""; 0]);
}

#[test]
fn a_wide_mill_beside_a_collar() {
    beside_a_collar("wide", 0.0);
}

#[test]
fn a_mill_beside_a_collar_turned() {
    beside_a_collar("t-endmill", 17.3);
}

#[test]
fn a_narrow_mill_beside_a_collar() {
    beside_a_collar("narrow", 0.0);
}

/// The finish goes up a cone from a neck, and over the end of the cone.
#[test]
fn a_neck_and_a_cone() {
    let (part, picked) = coned();
    let mut scene = scene(&part, &picked, BarShape::Round, 16.0, only("four"));
    with_four(&mut scene);
    let (file, _) = hold_beside(&scene, &part, &picked, &[], 0.03, 0.003);
    holds_the_depth(&scene, &file, [25.0, 48.0]);
}

/// Corners alone, whose sweeps begin and end beside bar that stands.
#[test]
fn two_corners() {
    let part = tapered_hexagon().turned(5.0);
    let picked = [[0, 1], [1, 1], [1, 7]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, _) = hold_beside(&scene, &part, &picked, &[], 0.03, 0.003);
    holds_the_depth(&scene, &file, [25.0, 65.0]);
}

/// A cone from its wide end to its narrow one, at sweeps far nearer than the bar's cells, so far
/// along the bar behind a neck: each is asked of by itself, and none is left out for what one found
/// that is within a cell before it.
fn a_cone(from: f64) {
    let part = along(&[(0.0, round(2.0, 96)), (from, round(2.0, 96)), (from, round(5.0, 96)), (from + 4.0, round(3.0, 96))]);
    let picked = [[2, 0]];
    let mut scene = scene(&part, &picked, BarShape::Round, 16.0, |task| {
        (task.clearing_tool_ids, task.ridge, task.allowance) = (vec!["four".into()], 0.02, 0.2);
    });
    with_four(&mut scene);
    let (file, _) = hold_beside(&scene, &part, &picked, &[], 0.02 + ROUND, 0.003);
    holds_the_depth(&scene, &file, [25.0, 45.0]);
    assert_eq!(file.warnings, [""; 0]);
    // Where whole turns go: of the finish as near as its ridge asks for on all of the cone.
    let mut turned: std::collections::BTreeMap<i64, f64> = Default::default();
    for m in cuts_of(&scene, &file).iter().filter(|m| turns(m) && m.stroke.from[0] == m.stroke.to[0]) {
        *turned.entry((m.stroke.from[0] * 1000.0).round() as i64).or_default() += (m.stroke.turned[1] - m.stroke.turned[0]).abs();
    }
    let whole: Vec<i64> = turned.into_iter().filter(|(_, turned)| *turned > 350.0).map(|(x, _)| x).collect();
    let foot = ((LOW + from + 2.0) * 1000.0) as i64;
    let apart = whole.windows(2).filter(|two| two[0] > foot - 200 && two[1] < foot + 3000).map(|two| two[1] - two[0]).max().unwrap();
    assert!(apart <= 45, "{apart} thousandths from one sweep to the next");
}

#[test]
fn a_cone_at_one_place_of_the_bar() {
    a_cone(4.0);
}

#[test]
fn a_cone_a_little_further_on() {
    a_cone(4.1);
}

#[test]
fn a_cone_further_on_again() {
    a_cone(4.2);
}

/// By the file's own lines under G93, whose F is one over the minutes of a line and whose Y and Z
/// are from the bar's axis: no place under the mill's rim goes by faster than the row's feed, as far
/// out as the bar goes there, nor goes against the mill faster where that goes across the bar too, as
/// at the corners of a hexagon, by 1071 mm/min where the row said 1000. The mill comes down no
/// faster than the row's plunge, and both feed and plunge are come up to.
#[test]
fn sweeps_go_at_the_rows_feed_and_plunge() {
    let part = along(&[(0.0, round(5.0, 60)), (6.0, round(3.6, 60))]);
    for (part, picked) in [(part, vec![[0, 0]]), (tapered_hexagon().turned(17.3), vec![[0, 1], [1, 1]])] {
        let mut scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
        // So slow that the bar need not turn as fast as it can.
        scene.p.tools.iter_mut().flat_map(|tool| &mut tool.cutting).for_each(|row| row.feed = 120.0);
        let file = super::lathe_roughed::whole(&scene, "x");
        let tool = &file.program.tools[0].tool;
        let (feed, plunge, r) = (tool.cutting[0].feed, tool.cutting[0].plunge, tool.diameter / 2.0);
        let mut at = [f64::NAN; 4];
        let (mut under_time, mut f) = (false, 0.0);
        let (mut fastest, mut down, mut count) = (0.0f64, 0.0f64, 0);
        for line in file.gcode.lines().map(|line| line.split(';').next().unwrap()).filter(|line| !line.starts_with('(')) {
            let was = at;
            for word in line.split_whitespace() {
                let value = || word[1..].parse::<f64>().unwrap();
                match word {
                    "G93" => under_time = true,
                    "G94" => under_time = false,
                    _ => match word.as_bytes()[0] {
                        b'X' => at[0] = value(),
                        b'Y' => at[1] = value(),
                        b'Z' => at[2] = value(),
                        b'A' => at[3] = value(),
                        b'F' => f = value(),
                        _ => {}
                    },
                }
            }
            if !under_time || !line.starts_with("G1") || at.iter().chain(&was).any(|v| v.is_nan()) || at == was {
                continue;
            }
            let minutes = 1.0 / f;
            let turned = (at[3] - was[3]).abs().to_radians();
            // The furthest out that is under the rim at the height of the tip at the least.
            let rim = (was[1].abs().max(at[1].abs()) + r).hypot(at[2].max(was[2])).min(7.0);
            // Numbers are to the thousandth.
            let close = 0.0015;
            let round = turned * rim;
            assert!((round - close * 0.2) / minutes <= feed * 1.001, "{line}: {} round, the row says {feed}", round / minutes);
            let long = (at[0] - was[0]).hypot(at[1] - was[1]).hypot(at[2] - was[2]);
            assert!((long - close) / minutes <= feed * 1.001, "{line}: {} along, the row says {feed}", long / minutes);
            // The same of both together, at the height of the tip. What is up goes to the front.
            let turns = (at[3] - was[3]).to_radians() * module_of(&scene.p).a_sign as f64;
            let goes = |[y, z]: [f64; 2]| if y.hypot(z) > 7.0 + 1e-9 { 0.0 } else { (at[0] - was[0]).hypot(at[1] - was[1] + turns * z).hypot(at[2] - was[2] - turns * y) };
            let [front, back] = [was[1].min(at[1]) - r, was[1].max(at[1]) + r];
            let across = (0..=100).map(|i| f64::from(i) / 100.0);
            let against = across.clone().map(|share| goes([(was[1] + at[1]) / 2.0 + r * (2.0 * share - 1.0), (was[2] + at[2]) / 2.0])).fold(0.0, f64::max);
            assert!((against - close) / minutes <= feed * 1.001, "{line}: {} against the mill, the row says {feed}", against / minutes);
            let falls = was[2] - at[2];
            assert!((falls - close) / minutes <= plunge * 1.001, "{line}: {} down, the row says {plunge}", falls / minutes);
            // Not slower than the slowest of the four asks, by what is as far out as the bar goes.
            let furthest = across.map(|share| front + (back - front) * share).flat_map(|y| [[y, at[2].min(was[2])], [y, (49.0 - y * y).max(0.0).sqrt()]]).map(goes).fold(0.0, f64::max);
            let asked = (turned * 7.0 / feed).max(long / feed).max(furthest / feed).max(falls.max(0.0) / plunge).max(turned.to_degrees() / module_of(&scene.p).turn_rate);
            assert!(minutes <= asked * 1.002 + close / plunge, "{line}: {minutes} min, {asked} asked");
            if turned > 0.05 {
                fastest = fastest.max(round / minutes);
            }
            if falls > 0.1 {
                down = down.max(falls / minutes);
            }
            count += 1;
        }
        assert!(count > 1000, "{count}");
        assert!(fastest > feed * 0.95 && (plunge * 0.95..=plunge * 1.02).contains(&down), "{fastest} of {feed}, {down} of {plunge}");
    }
}
