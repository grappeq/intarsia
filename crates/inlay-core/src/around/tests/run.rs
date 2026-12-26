//! A stretch cut from the round stock and what is said to be wrong with it: a
//! clean one says nothing, whatever the tool, the bar and the size of a cell,
//! and each fault is said with its kind, from as little as the slack lets by.

use std::collections::HashMap;

use super::*;
use crate::sim::{Holder, ProblemKind, CLEARANCE};
use crate::tools::fixtures::end_mill;
use crate::tools::{Tool, ToolKind};

const HIGH: f64 = 25.0;

pub(in crate::around) fn flat() -> Tool {
    Tool { diameter: 6.0, shank_diameter: 6.0, flute_length: Some(20.0), ..end_mill() }
}

/// A flat, a ball, two pointed bits, one of them sharp, and a rounding one.
pub(in crate::around) fn every_tool() -> Vec<Tool> {
    let v = |angle: f64| Tool { kind: ToolKind::VBit, tip_diameter: Some(0.1), tip_angle: Some(angle), ..flat() };
    vec![
        flat(),
        Tool { kind: ToolKind::BallEnd, ..flat() },
        v(90.0),
        v(30.0),
        Tool { kind: ToolKind::CornerRound, tip_diameter: Some(2.0), corner_radius: Some(2.0), ..flat() },
    ]
}

/// Moves on from where the tool and the bar are, a line each.
pub(super) struct Path {
    at: P3,
    turned: f64,
    pub(super) moves: Vec<RoundMove>,
}

impl Path {
    pub(super) fn from(x: f64, y: f64, turned: f64) -> Path {
        Path { at: [x, y, HIGH], turned, moves: Vec::new() }
    }

    fn go(mut self, rapid: bool, to: P3, turned: f64) -> Path {
        let stroke = Stroke { from: self.at, to, turned: [self.turned, turned] };
        self.moves.push(RoundMove { stroke, rapid, feed: 300.0, tool: 1, line: self.moves.len() as u32 + 1 });
        (self.at, self.turned) = (to, turned);
        self
    }

    pub(super) fn rapid(self, to: P3) -> Path {
        let turned = self.turned;
        self.go(true, to, turned)
    }

    pub(super) fn feed(self, to: P3) -> Path {
        let turned = self.turned;
        self.go(false, to, turned)
    }

    pub(super) fn turn(self, to: P3, by: f64) -> Path {
        let turned = self.turned + by;
        self.go(false, to, turned)
    }

    pub(super) fn up(self) -> Path {
        let [x, y, _] = self.at;
        self.rapid([x, y, HIGH])
    }
}

/// Runs a path over a fresh bar 30 long.
pub(super) fn ran(shape: Shape, cell: f64, tool: &Tool, path: Path, holder: Option<Holder>) -> (Around, Ran) {
    let mut stock = Around::uncut(shape, 30.0, cell);
    let tools = HashMap::from([(1, tool.clone())]);
    let ran = run(&mut stock.cutting(), &path.moves, &tools, 36_000.0, holder);
    (stock, ran)
}

pub(super) fn kinds(shape: Shape, cell: f64, tool: &Tool, path: Path) -> Vec<(ProblemKind, u32)> {
    ran(shape, cell, tool, path, None).1.problems.iter().map(|p| (p.kind, p.line)).collect()
}

/// Turned to `z` from the axis: down at an angle, once round, along with it
/// turning and once round at the end, up; back at rapid through what was
/// turned, up out of it and down into it, and a flat milled along with the bar
/// standing at another angle. The rapid back goes `over` what it was turned to,
/// for the ridges a tool with no flat end leaves between its turns.
fn clean(z: f64, y: f64, over: f64) -> Path {
    let path = Path::from(9.03, y, 37.5).rapid([9.03, y, 14.0]).feed([9.03, y, z]).turn([9.03, y, z], 360.0);
    let path = path.turn([17.4, y, z], 1507.0).turn([17.4, y, z], -371.0).up();
    let path = path.rapid([9.03, y, HIGH]).rapid([9.03, y, z]).rapid([9.03, y, z + over]).rapid([17.4, y, z + over]).up();
    let low = z - 0.7;
    path.rapid([12.0, y, HIGH]).feed([12.0, y, low]).feed([15.0, y, low]).up().rapid([12.0, y, HIGH]).rapid([12.0, y, low]).up()
}

fn clean_says_nothing(cell: f64) {
    for shape in [ROUND, FLAT_BAR] {
        for tool in every_tool() {
            for y in [0.0, 1.3, -2.2] {
                let over = if tool.kind == ToolKind::FlatEnd { 0.0 } else { 3.6 };
                let (stock, ran) = ran(shape, cell, &tool, clean(6.3, y, over), None);
                assert_eq!(ran.problems, [], "{:?} {:?} at {y}, cells of {cell}", shape, tool.kind);
                assert!(ran.feeding.minutes > 0.0 && ran.leasts.is_empty());
                assert!(stock != Around::uncut(shape, 30.0, cell));
            }
        }
    }
}

#[test]
fn a_clean_stretch_says_nothing_on_fine_cells() {
    clean_says_nothing(0.1);
}

#[test]
fn a_clean_stretch_says_nothing_on_coarse_cells() {
    clean_says_nothing(0.33);
}

/// A rapid across the bar `deep` under what was turned there is said from a
/// little over the slack, with every tool, and not at half of it.
#[test]
fn a_rapid_through_material_is_said_from_the_slack_on() {
    for cell in [0.1, 0.25] {
        for tool in every_tool() {
            let steep = crate::sim::ToolProfile::of(&tool).slope;
            let slack = rapid_slack(cell) * (1.0 + steep);
            for (deep, said) in [(slack * 0.5, false), (slack + 0.05, true), (3.0, true)] {
                let turned = Path::from(8.0, 0.0, 12.0).feed([8.0, 0.0, 7.0]).turn([22.0, 0.0, 7.0], 3600.0).up();
                let path = turned.rapid([15.0, 0.0, HIGH]).rapid([15.0, 0.0, 7.0 - deep]);
                let found = kinds(ROUND, cell, &tool, path);
                assert_eq!(found, if said { vec![(ProblemKind::Rapid, 5)] } else { vec![] }, "{:?} {deep} on {cell}", tool.kind);
            }
        }
    }
}

/// The place is said, and the angle is the one the bar stands at, whatever way
/// it was wound to it.
#[test]
fn a_rapid_through_material_says_where() {
    for (wound, at) in [(40.0, 40.0), (-680.0, 40.0), (3_795.0, 195.0)] {
        let path = Path::from(12.03, 0.0, wound).rapid([12.03, 0.0, 5.0]);
        let said = ran(ROUND, 0.1, &flat(), path, None).1.problems;
        assert_eq!(said.len(), 1);
        let words: Vec<&str> = said[0].message.split(' ').collect();
        assert!(said[0].message.starts_with("a rapid move goes through material ") && said[0].at.is_none(), "{}", said[0].message);
        let numbers: Vec<f64> = words.iter().filter_map(|w| w.parse().ok()).collect();
        assert!((numbers[0] - 12.03).abs() < 3.1 && (numbers[1] - at).abs() < 40.0, "{}", said[0].message);
    }
    // A corner of a flat bar stands in the way at one angle and not at another.
    let at = |turned: f64| kinds(FLAT_BAR, 0.1, &flat(), Path::from(12.0, 0.0, turned).rapid([12.0, 0.0, 5.0]));
    assert_eq!((at(0.0), at(180.0)), (vec![], vec![]));
    assert_eq!((at(90.0), at(61.0)), (vec![(ProblemKind::Rapid, 1)], vec![(ProblemKind::Rapid, 1)]));
}

/// The edges are 3 mm long. No deeper than that nothing is said; deeper it is
/// said once, at the first line, and not where the material round the tool was
/// taken down first.
#[test]
fn edges_too_short_are_said_once() {
    for tool in [flat(), Tool { kind: ToolKind::BallEnd, ..flat() }] {
        let tool = Tool { flute_length: Some(3.0), ..tool };
        let groove = |z: f64| Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, z]).turn([15.0, 0.0, z], 360.0);
        assert_eq!(kinds(ROUND, 0.1, &tool, groove(7.0)), []);
        assert_eq!(kinds(ROUND, 0.1, &tool, groove(6.5)), [(ProblemKind::Flutes, 1)]);
        assert_eq!(kinds(ROUND, 0.1, &tool, groove(6.0).turn([15.0, 0.0, 5.0], 360.0)), [(ProblemKind::Flutes, 1)]);
        // A flat bar is as thin as it is at 0, and its corners come round.
        assert_eq!(kinds(FLAT_BAR, 0.1, &tool, Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, 4.0]).turn([15.0, 0.0, 4.0], 60.0)), [(ProblemKind::Flutes, 2)]);
        // 7 mm from the axis all along, then 6 with room to both sides.
        let cleared = Path::from(8.0, 0.0, 0.0).feed([8.0, 0.0, 7.0]).turn([22.0, 0.0, 7.0], 5040.0).turn([22.0, 0.0, 7.0], 360.0);
        let cleared = cleared.up().rapid([15.0, 0.0, HIGH]).feed([15.0, 0.0, 6.0]).turn([15.0, 0.0, 6.0], 360.0);
        assert_eq!(kinds(ROUND, 0.1, &tool, cleared), []);
    }
}

/// A pointed bit and a rounding one, whose edges end 2.5 mm over the tip.
#[test]
fn edges_too_short_are_said_of_a_shaped_tool() {
    for tool in every_tool().into_iter().skip(2) {
        let tool = Tool { flute_length: Some(2.5), ..tool };
        let groove = |z: f64| Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, z]).turn([15.0, 0.0, z], 360.0);
        assert_eq!(kinds(ROUND, 0.1, &tool, groove(7.6)), [], "{:?}", tool.kind);
        assert_eq!(kinds(ROUND, 0.1, &tool, groove(6.0)), [(ProblemKind::Flutes, 1)], "{:?}", tool.kind);
        // From beside, at one height, with the bar turning.
        let beside = Path::from(34.0, 0.0, 0.0).turn([34.0, 0.0, 6.0], 1.0).turn([20.0, 0.0, 6.0], 1440.0);
        let found = kinds(ROUND, 0.1, &tool, beside);
        assert_eq!(found, [(ProblemKind::Flutes, 2)], "{:?}", tool.kind);
    }
}

#[test]
fn a_shank_wider_than_the_tool_is_said_where_it_meets_material() {
    let tool = Tool { shank_diameter: 9.0, flute_length: Some(4.0), ..flat() };
    let groove = |z: f64| Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, z]).turn([15.0, 0.0, z], 360.0);
    assert_eq!(kinds(ROUND, 0.1, &tool, groove(6.0)), []);
    let (_, ran) = ran(ROUND, 0.1, &tool, groove(5.0), None);
    let shank = ran.problems.iter().find(|p| p.kind == ProblemKind::Shank).unwrap();
    assert_eq!((shank.line, shank.message.as_str()), (1, "the shank, 9 mm wide from 4 mm above the tip, meets material"));
}

/// A 2 mm tool with a 9 mm shank goes along a bar turned down to 5, over what
/// is left, to where the shoulder stands beside its shank alone. That is asked
/// with no holder, and with one whose question an earlier line has settled.
#[test]
fn a_shank_that_alone_meets_an_uncut_shoulder_is_said() {
    let thin = Tool { diameter: 2.0, shank_diameter: 9.0, flute_length: Some(4.0), ..flat() };
    let tools = HashMap::from([(1, thin), (2, flat())]);
    // Turned to 5 from 5 to 25 along by the wide tool.
    let mut cleared = Path::from(8.0, 0.0, 0.0).feed([8.0, 0.0, 5.0]).turn([22.0, 0.0, 5.0], 5040.0).turn([22.0, 0.0, 5.0], 360.0).up();
    cleared.moves.iter_mut().for_each(|m| m.tool = 2);
    let over = |to: f64| cleared.moves.iter().copied().chain(Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, 5.5]).feed([to, 0.0, 5.5]).moves).enumerate();
    let went = |to: f64, holder: Option<Holder>| {
        let moves: Vec<RoundMove> = over(to).map(|(k, m)| RoundMove { line: k as u32 + 1, ..m }).collect();
        let found = run(&mut Around::uncut(ROUND, 30.0, 0.1).cutting(), &moves, &tools, 36_000.0, holder).problems;
        found.into_iter().map(|p| (p.kind, p.line)).collect::<Vec<_>>()
    };
    for holder in [None, Some(Holder { radius: 12.0, spindle: None })] {
        assert_eq!(went(9.0, holder), [(ProblemKind::Shank, 6)], "{holder:?}");
        assert_eq!(went(10.0, holder), [], "{holder:?}");
    }
}

/// Over the axis the tip may go down to a hair over it; beside it by its own
/// radius and more as low as it likes; past the bar's end too.
#[test]
fn a_tip_at_the_axis_or_past_it_is_said() {
    let to = |x: f64, y: f64, z: f64| {
        let path = Path::from(x, y, 0.0).feed([x, y, z]).turn([x, y, z], 360.0);
        let found = ran(ROUND, 0.1, &flat(), path, None).1.problems;
        found.into_iter().map(|p| (p.kind, p.line, p.message)).collect::<Vec<_>>()
    };
    let through = |how: &str| vec![(ProblemKind::ToAxis, 1, format!("the tool goes {how}: the bar is cut through"))];
    assert_eq!(to(15.0, 0.0, 0.0), through("to the axis"));
    assert_eq!(to(15.0, 2.9, -1.25), through("1.25 mm past the axis"));
    assert_eq!(to(15.0, 0.0, 0.01), []);
    assert_eq!(to(15.0, 3.2, -4.0), []);
    assert_eq!(to(34.0, 0.0, -4.0), []);
    assert_eq!(ProblemKind::ToAxis.name(), "to-axis");
    // A pointed bit beside the axis: its flank reaches it later than its tip.
    let v = Tool { kind: ToolKind::VBit, tip_diameter: None, tip_angle: Some(90.0), ..flat() };
    let at = |z: f64| kinds(ROUND, 0.1, &v, Path::from(15.0, 2.0, 0.0).feed([15.0, 2.0, z]));
    assert_eq!((at(-1.9), at(-2.1)), (vec![], vec![(ProblemKind::ToAxis, 1)]));
}

/// Where a step means to go to the axis has two ends, and past either of them the tip
/// is there by mistake.
#[test]
fn a_tip_at_the_axis_is_no_fault_in_the_stretch_it_is_meant_in() {
    let found = |x: f64, meant: Option<[f64; 2]>| {
        let path = Path::from(x, 0.0, 0.0).feed([x, 0.0, 0.0]).turn([x, 0.0, 0.0], 360.0);
        let ran = run_meaning(&mut Around::uncut(ROUND, 30.0, 0.1).cutting(), &path.moves, &HashMap::from([(1, flat())]), 36_000.0, None, meant);
        ran.problems.iter().map(|p| p.kind).collect::<Vec<_>>()
    };
    let slot = Some([12.0, 13.5]);
    for x in [12.0, 12.7, 13.5] {
        assert_eq!(found(x, slot), [], "{x}");
        assert_eq!(found(x, None), [ProblemKind::ToAxis], "{x}");
    }
    for x in [5.0, 11.99, 13.51, 25.0] {
        assert_eq!(found(x, slot), [ProblemKind::ToAxis], "{x}");
    }
    assert_eq!((found(25.0, Some([12.0, f64::INFINITY])), found(11.9, Some([12.0, f64::INFINITY]))), (vec![], vec![ProblemKind::ToAxis]));
}

#[test]
fn a_tool_that_is_not_defined_is_said_and_cuts_nothing() {
    let mut stock = Around::uncut(ROUND, 30.0, 0.1);
    let ran = run(&mut stock.cutting(), &Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, 5.0]).moves, &HashMap::new(), 3600.0, None);
    assert_eq!(ran.problems.iter().map(|p| (p.kind, p.message.as_str())).collect::<Vec<_>>(), [(ProblemKind::NoTool, "tool T1 is used but not defined")]);
    assert!(stock == Around::uncut(ROUND, 30.0, 0.1));
}

/// What the holder asks, with nothing passed over: every line, at every place.
fn asked_slowly(shape: Shape, cell: f64, tool: &Tool, moves: &[RoundMove], holder: Holder) -> f64 {
    let mut stock = Around::uncut(shape, 30.0, cell);
    let profile = crate::sim::ToolProfile::of(tool);
    let margin = crate::sim::holder_margin(cell);
    let mut most: f64 = 0.0;
    let mut cutting = stock.cutting();
    for m in moves {
        let places: Vec<(P3, f64)> = cutting.stock().stamps(&m.stroke).collect();
        for (tip, turned) in places {
            let stock = cutting.stock();
            for row in 0..stock.rows() {
                let (s, c) = (stock.direction(row) - turned).to_radians().sin_cos();
                for i in 0..stock.map().nx {
                    let beside = stock.map().centre(i, 0)[0] - tip[0];
                    let stands = stock.at(i, row);
                    // The line in steps, from its end inwards.
                    let mut ask = |radius: f64, less: f64| {
                        if beside.abs() > radius || stands * c.abs() - tip[2] + CLEARANCE - less <= most {
                            return;
                        }
                        for k in 0..=400 {
                            let r = stands * (1.0 - f64::from(k) / 400.0);
                            if (r * s - tip[1]).hypot(beside) <= radius && stands > 0.0 {
                                most = most.max(r * c - tip[2] + CLEARANCE - less);
                            }
                        }
                    };
                    ask(holder.radius.max(tool.shank_diameter / 2.0) + margin, 0.0);
                    if let Some((height, radius)) = holder.spindle {
                        ask(radius + margin, height);
                    }
                }
            }
            if !m.rapid {
                cutting.cut(&profile, &Stroke { from: tip, to: tip, turned: [turned, turned] });
            }
        }
    }
    most
}

/// With the blocks passed over that can say nothing new, the holder asks what
/// it asks with every line looked at: over a round and a flat bar, on the axis
/// and beside it, a holder alone and a spindle over it, with a corner of the
/// flat bar coming round and with it standing.
#[test]
fn the_holder_asks_what_every_line_asks() {
    let holders = [Holder { radius: 5.0, spindle: None }, Holder { radius: 4.0, spindle: Some((3.0, 9.0)) }];
    let paths: [fn() -> Path; 4] = [
        || Path::from(10.0, 0.0, 0.0).feed([10.0, 0.0, 3.0]).turn([10.0, 0.0, 3.0], 25.0),
        || Path::from(10.0, 0.0, 0.0).feed([10.0, 0.0, 6.0]).turn([16.0, 0.0, 6.0], 420.0),
        || Path::from(8.0, 5.0, 77.0).feed([8.0, 5.0, 2.0]).feed([20.0, 5.0, 2.0]),
        || Path::from(28.0, -12.0, 200.0).rapid([28.0, -12.0, -3.0]).turn([28.0, -12.0, -3.0], 130.0),
    ];
    for shape in [ROUND, FLAT_BAR] {
        for holder in holders {
            for (k, path) in paths.iter().enumerate() {
                let slow = asked_slowly(shape, 0.8, &flat(), &path().moves, holder);
                let ran = ran(shape, 0.8, &flat(), path(), Some(holder)).1;
                let [least] = ran.leasts[..] else { panic!("{:?}", ran.leasts) };
                assert!(slow > 0.0 || k == 3);
                assert!((least.least - slow).abs() < 0.06, "path {k} on {shape:?} with {holder:?}: {least:?} against {slow}");
            }
        }
    }
}

/// The corner of a flat bar under a holder: it asks the corner's reach where the
/// bar turns, and the face's where it stands, at the line that brings it there.
#[test]
fn a_corner_that_comes_round_under_the_holder_asks_for_it() {
    let holder = Some(Holder { radius: 8.0, spindle: None });
    let corner = (100.0f64 + 4.5 * 4.5).sqrt();
    let tool = flat();
    let down = || Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, 4.0]);
    let stands = ran(FLAT_BAR, 0.1, &tool, down(), holder).1.leasts[0];
    assert!((stands.least - (4.5 - 4.0 + CLEARANCE)).abs() < 0.01 && stands.line == 1, "{stands:?}");
    let turns = ran(FLAT_BAR, 0.1, &tool, down().turn([15.0, 0.0, 4.0], 90.0), holder).1.leasts[0];
    // Less by what may go unsaid.
    assert!((turns.least - (corner - 4.0 + CLEARANCE)).abs() < 0.006 && turns.line == 2, "{turns:?}");
}

/// A cut is as long as the file times it, but for one that asks the axis for
/// more than it has; one that takes nothing is air.
#[test]
fn a_cut_is_timed_by_the_axis_where_that_is_slower() {
    let mut path = Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, 8.0]).turn([15.0, 0.0, 8.0], 720.0);
    path.moves[1].feed = 100.0;
    let around = 8.0 * std::f64::consts::TAU * 2.0;
    let time = |rate: f64| {
        let mut stock = Around::uncut(ROUND, 30.0, 0.2);
        run(&mut stock.cutting(), &path.moves, &HashMap::from([(1, flat())]), rate, None).feeding
    };
    let plunge = (HIGH - 8.0) / 300.0;
    assert!((time(36_000.0).minutes - plunge - around / 100.0).abs() < 1e-9);
    assert!((time(360.0).minutes - plunge - 2.0).abs() < 1e-9);
    assert_eq!(time(360.0).air, 0.0);
    assert!((path.moves[1].asks() - 720.0 * 100.0 / around).abs() < 1e-9);
    assert_eq!(path.moves[0].asks(), 0.0);
    let again = Path::from(15.0, 0.0, 0.0).feed([15.0, 0.0, 8.0]).turn([15.0, 0.0, 8.0], 360.0).turn([15.0, 0.0, 8.0], 360.0);
    let feeding = ran(ROUND, 0.2, &flat(), again, None).1.feeding;
    assert!((feeding.air - around / 2.0 / 300.0).abs() < 1e-9, "{feeding:?}");
}

/// The run takes from the stock what the cuts alone take, and the same twice.
#[test]
fn the_run_cuts_as_the_cuts_alone_do() {
    for tool in every_tool() {
        let holder = Some(Holder { radius: 7.0, spindle: None });
        let path = || clean(6.3, 1.3, 0.0);
        let (stock, first) = ran(FLAT_BAR, 0.2, &tool, path(), holder);
        let mut plain = Around::uncut(FLAT_BAR, 30.0, 0.2);
        let mut cutting = plain.cutting();
        path().moves.iter().for_each(|m| {
            cutting.cut(&crate::sim::ToolProfile::of(&tool), &m.stroke);
        });
        assert!(stock == plain, "{:?}", tool.kind);
        assert_eq!(ran(FLAT_BAR, 0.2, &tool, path(), holder), (stock, first));
    }
}
