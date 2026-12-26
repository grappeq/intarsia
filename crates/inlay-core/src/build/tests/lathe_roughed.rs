//! What the roughing of a lathe profile leaves, the finish left out, held against the part: its file as it reads back,
//! cut from the round stock, on a bar 14 across.
//!
//! **The error of the stock.** A number of it is of a cell, as far out as anything
//! stands in it, and a cell is `cell` long. So beside a shoulder it is asked half
//! a cell off, and a slope is met up to as much too high as it rises over a cell.
//! The heights of the mill are up to 0.005 over the lowest, and none is under it by
//! more than the thousandth a place along the bar is rounded by.

use std::collections::HashMap;

use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::around::{Around, RoundMove, Stroke};
use crate::axis::{module_of, BarShape, InFile};
use crate::lathe::tests::shapes::{about_the_axis, test_part, turned};
use crate::lathe::{what_is_left, FlatMill, Outline, Pass};
use crate::model::Triangle;
use crate::sim::{ProblemKind, SimProblem};
use crate::timeline::{timeline_given, Cache};
use crate::views::Shape;

/// The bar of these tests, and where the part's low end lies.
pub(super) const BAR: [f64; 2] = [86.0, 14.0];
pub(super) const LOW: f64 = 16.0;
pub(super) const R: f64 = 1.5875;

pub(super) fn mill_of(id: &str, diameter: f64) -> Tool {
    let mut tool = end_mill();
    (tool.id, tool.name, tool.diameter) = (id.into(), format!("flat {diameter}"), diameter);
    tool.cutting[0].stepover = diameter * 0.4;
    tool
}

pub(super) fn scene_of(triangles: &[Triangle], far: Far, step: Step) -> Scene {
    let mut scene = Scene::bar_of(BarShape::Round, far, BAR).with(triangles, LOW, [0.0; 2]).steps(vec![step]);
    scene.p.tools.push(mill_of("narrow", 2.0));
    scene
}

/// The file of the roughing alone, the finish left out.
fn built(scene: &Scene, id: &str) -> Built {
    crate::build::lathe::ROUGH_ALONE.set(true);
    let file = whole(scene, id);
    crate::build::lathe::ROUGH_ALONE.set(false);
    file
}

/// The step's file.
pub(super) fn whole(scene: &Scene, id: &str) -> Built {
    build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).unwrap_or_else(|why| panic!("{why:?}"))
}

/// The file's moves as the round stock takes them, `a_sign` the machine's.
pub(super) fn moves_of(p: &Project, built: &Built, a_sign: i8) -> Vec<RoundMove> {
    let index = p.steps.iter().position(|step| step.task.cuts_while_turning()).unwrap();
    let zero = InFile::of(p).unwrap().unwrap().zero(crate::turn::lyings(p)[index].size_in(p));
    let read = &built.interpreted;
    let at = |[x, y, z]: [f64; 3]| [x, y - zero[1], z - zero[2]];
    let of = |s: &crate::gcode::Segment| {
        let stroke = Stroke::of(s, read.said_before(s.line).unwrap().0, a_sign);
        RoundMove { stroke: Stroke { from: at(s.from), to: at(s.to), ..stroke }, rapid: s.rapid, feed: s.feed, tool: s.tool, line: s.line }
    };
    read.segments.iter().map(of).collect()
}

pub(super) fn round_bar(cell: f64) -> Around {
    Around::uncut(Shape::Round { diameter: BAR[1] }, BAR[0], cell)
}

/// The bar cut with `moves`, on cells of `cell` mm.
pub(super) fn cut(p: &Project, built: &Built, moves: &[RoundMove], mut stock: Around) -> (Around, Vec<SimProblem>) {
    let tools: HashMap<u32, Tool> = built.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let index = p.steps.iter().position(|step| step.task.cuts_while_turning()).unwrap();
    let ran = crate::around::run_meaning(&mut stock.cutting(), moves, &tools, module_of(p).turn_rate, None, down_to_the_axis(p, index));
    (stock, ran.problems)
}

pub(super) fn cut_as_built(scene: &Scene, built: &Built, cell: f64) -> (Around, Vec<SimProblem>) {
    let moves = moves_of(&scene.p, built, module_of(&scene.p).a_sign);
    cut(&scene.p, built, &moves, round_bar(cell))
}

/// How far under `outline` the stock stands at the most, and where: each cell
/// against the least the outline reaches within it and half a cell either way.
pub(super) fn furthest_under(stock: &Around, outline: &Outline) -> (f64, f64) {
    let map = stock.map();
    let mut worst = (f64::NEG_INFINITY, 0.0);
    for column in 0..map.nx {
        let x = (column as f64 + 0.5) * map.cell;
        let least = (-4..=4).map(|i| outline.at(x + map.cell * f64::from(i) / 4.0)).fold(f64::INFINITY, f64::min);
        for row in 0..map.ny {
            let under = least - stock.at(column, row);
            if under > worst.0 {
                worst = (under, x);
            }
        }
    }
    worst
}

/// The most and the least the stock stands at over a stretch, all the way round.
pub(super) fn stands(stock: &Around, from: f64, to: f64) -> [f64; 2] {
    let map = stock.map();
    let columns = (from / map.cell).ceil() as usize..(to / map.cell).floor() as usize;
    let all = columns.flat_map(|column| (0..map.ny).map(move |row| stock.at(column, row)));
    all.fold([f64::NEG_INFINITY, f64::INFINITY], |[most, least], r| [most.max(r), least.min(r)])
}

pub(super) fn outline(triangles: &[Triangle]) -> Outline {
    Outline::of(&triangles.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect::<Vec<_>>())
}

pub(super) fn test_scene(far: Far, change: impl Fn(&mut Lathe)) -> Scene {
    scene_of(&turned(&test_part(), 90), far, lathe("x", change))
}

/// How far the stock may be off by its cells: see the module.
pub(super) const CELL: f64 = 0.1;
pub(super) const OFF: f64 = 0.012;

#[test]
fn the_test_part_is_roughed_to_its_outline_grown_by_the_allowance() {
    let scene = test_scene(Far::Free, |_| ());
    let file = built(&scene, "x");
    let (stock, problems) = cut_as_built(&scene, &file, CELL);
    assert_eq!(problems, []);
    let part = outline(&turned(&test_part(), 90));
    let under = furthest_under(&stock, &part.grown(0.2));
    assert!(under.0 < OFF, "{under:?}");
}

/// Where the first cell stands under `radius` past `from`: a shoulder's place.
pub(super) fn falls_under(stock: &Around, radius: f64, from: f64) -> f64 {
    let map = stock.map();
    let first = (from / map.cell) as usize;
    let column = (first..map.nx).find(|column| stock.at(*column, 0) < radius).unwrap();
    column as f64 * map.cell
}

/// Each cylinder at its own radius and 0.2, all the way round, with no more on it
/// than a ridge of 0.1; and the shoulder between two of them at its place.
#[test]
fn each_cylinder_stands_at_its_radius_and_the_shoulders_at_their_places() {
    for (low, degrees, a_sign) in [(LOW, 0.0, 1), (LOW + 3.0, 37.3, -1)] {
        let part = about_the_axis(&turned(&[[0.0, 6.0], [8.0, 6.0], [8.0, 4.0], [18.0, 4.0], [18.0, 5.0], [30.0, 5.0]], 90), 11.0);
        let mut scene = Scene::bar_of(BarShape::Round, Far::Free, [52.0, BAR[1]]).with(&part, low, [0.0; 2]).steps(vec![to("t", degrees), lathe("x", |_| ())]);
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let file = built(&scene, "x");
        let (stock, problems) = cut(&scene.p, &file, &moves_of(&scene.p, &file, a_sign), Around::uncut(Shape::Round { diameter: BAR[1] }, 52.0, CELL));
        assert_eq!(problems, []);
        for ([from, to], radius) in [([0.0, 7.8], 6.0), ([10.0, 16.0], 4.0), ([18.0, 28.5], 5.0)] {
            let [most, least] = stands(&stock, low + from, low + to);
            assert!(least >= radius + 0.2 - 0.001, "{from} to {to}: {least}");
            assert!(most <= radius + 0.2 + 0.11, "{from} to {to}: {most}");
        }
        let shoulder = falls_under(&stock, 5.9, low + 4.0);
        assert!((shoulder - (low + 8.2)).abs() <= CELL, "{shoulder}");
        // Past the free end nothing is left but a thread.
        assert!(stands(&stock, low + 32.0, 52.0)[0] < 0.15);
        // The bar is as it was where the mill did not come.
        assert_eq!(stands(&stock, 0.0, low - 2.0 * R), [7.0, 7.0]);
    }
}

/// What the mills can reach of the skin, by the geometry's own reckoning.
fn reached(part: &Outline, low: f64, mills: &[f64]) -> Outline {
    let passes: Vec<Pass> = mills.iter().map(|radius| Pass { mill: FlatMill { radius: *radius, off: *radius }, from: low - radius, to: BAR[0] + 2.0 }).collect();
    what_is_left(&part.grown(0.2), &Outline::bar(0.0, BAR[0], BAR[1] / 2.0), &passes)
}

/// The furthest the stock stands over `outline`, each cell against the most it
/// reaches within it and a cell either way.
fn furthest_over(stock: &Around, outline: &Outline, from: f64, to: f64) -> (f64, f64) {
    let map = stock.map();
    let mut worst = (f64::NEG_INFINITY, 0.0);
    for column in (from / map.cell) as usize..(to / map.cell) as usize {
        let x = (column as f64 + 0.5) * map.cell;
        let most = outline.furthest(x - map.cell, x + map.cell);
        for row in 0..map.ny {
            let over = stock.at(column, row) - most;
            if over > worst.0 {
                worst = (over, x);
            }
        }
    }
    worst
}

/// A groove of 2 is left as wide as it is by the first mill, and is cut to the
/// skin at its floor by one of 1.5. The one of 3.175 is too narrow for the first
/// with what is left for the finish at both walls.
#[test]
fn a_narrower_mill_opens_the_groove_the_first_cannot() {
    let triangles = turned(&test_part(), 90);
    let part = outline(&triangles);
    let groove = [LOW + 31.7, LOW + 32.3];
    let mut deep = Vec::new();
    for ids in [vec!["t-endmill"], vec!["t-endmill", "thin"]] {
        let mut scene = scene_of(&triangles, Far::Free, lathe("x", |task| task.clearing_tool_ids = ids.iter().map(|id| id.to_string()).collect()));
        scene.p.tools.push(mill_of("thin", 1.5));
        let file = built(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        let under = furthest_under(&stock, &part.grown(0.2));
        assert!(under.0 < OFF, "{under:?}");
        let mills = [R, 0.75];
        let over = furthest_over(&stock, &reached(&part, LOW, &mills[..ids.len()]), LOW, LOW + 58.0);
        assert!(over.0 < 0.11, "{over:?}");
        deep.push(stands(&stock, groove[0], groove[1]));
        if let [_, second] = &file.program.tools[..] {
            // It cuts only what the first left: two grooves and the corners.
            let spent = |number: u32| file.stats.per_tool.iter().find(|t| t.number == number).unwrap().minutes;
            assert!(spent(second.number) < 0.6 * file.stats.minutes, "{} of {}", spent(second.number), file.stats.minutes);
        }
    }
    assert!(deep[0][1] > 6.19, "{deep:?}");
    assert!(deep[1][0] < 4.7 + 0.11 && deep[1][1] >= 4.699, "{deep:?}");
}

/// A cut of a radius too small, of a place too far along, and of a shoulder are
/// each found by the measure the tests above stand on.
#[test]
fn a_planted_wrong_cut_is_found() {
    let scene = test_scene(Far::Free, |task| (task.from, task.to) = (Some(0.0), Some(20.0)));
    let part = outline(&turned(&test_part(), 90));
    let file = built(&scene, "x");
    let under = |change: &dyn Fn(&mut Stroke)| {
        let mut moves = moves_of(&scene.p, &file, 1);
        moves.iter_mut().for_each(|m| change(&mut m.stroke));
        furthest_under(&cut(&scene.p, &file, &moves, round_bar(CELL)).0, &part.grown(0.2)).0
    };
    assert!(under(&|_| ()) < OFF);
    let along = |by: f64| move |s: &mut Stroke| (s.from[0], s.to[0]) = (s.from[0] + by, s.to[0] + by);
    assert!(under(&|s| (s.from[2], s.to[2]) = (s.from[2] - 0.05, s.to[2] - 0.05)) > 0.045);
    assert!(under(&along(3.0)) > 1.0 && under(&along(-3.0)) > 1.0);
    // One radius of the mill too far, into the shoulder.
    assert!(under(&along(-R)) > 1.5);
}

/// The top of the bar goes to the side the mill stands on, and the mill towards
/// the chuck, whichever sign of A turns it so.
#[test]
fn the_mill_stands_on_the_side_the_top_moves_to() {
    let mut files = Vec::new();
    for a_sign in [1, -1] {
        let mut scene = test_scene(Far::Free, |task| task.to = Some(20.0));
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let file = built(&scene, "x");
        let moves = moves_of(&scene.p, &file, a_sign);
        for m in moves.iter().filter(|m| !m.rapid) {
            // The bar as it first lay has its back up at 90, so with the number
            // going down the top goes to the back, to plus Y.
            assert!(m.stroke.turned[1] <= m.stroke.turned[0]);
            assert!(m.stroke.from[1] >= R - 1e-9 && m.stroke.from[1] < R + 0.0011 && m.stroke.to[1] == m.stroke.from[1], "{m:?}");
            assert!(m.stroke.to[0] <= m.stroke.from[0]);
        }
        let turned: Vec<[f64; 2]> = file.interpreted.segments.iter().filter_map(|s| s.turns).collect();
        assert!(turned.iter().all(|[a, b]| (b - a) * f64::from(a_sign) < 0.0) && turned.len() > 40, "{a_sign}");
        files.push(file);
    }
    // The same cut, its A mirrored and nothing else.
    let mirrored = |file: &Built| file.gcode.lines().filter(|line| !line.starts_with('(')).map(|line| line.replace(" A-", " A").to_string()).collect::<Vec<_>>();
    assert_eq!(mirrored(&files[0]), mirrored(&files[1]));
}

/// No faster than the axis, nor than the row's feed at the edge of the bar, nor
/// down than its plunge; each depth over a turn or more.
#[test]
fn the_bar_turns_within_the_axis_and_the_row() {
    for (rate, feed) in [(1800.0, 600.0), (700.0, 600.0), (1800.0, 60.0)] {
        let mut scene = test_scene(Far::Free, |_| ());
        scene.p.machine.axis.as_mut().unwrap().turn_rate = Some(rate);
        scene.p.tools[0].cutting[0].feed = feed;
        let file = built(&scene, "x");
        let moves = moves_of(&scene.p, &file, 1);
        let asked = moves.iter().map(RoundMove::asks).fold(0.0, f64::max);
        assert!(asked <= rate, "{asked}");
        for m in moves.iter().filter(|m| !m.rapid) {
            let Stroke { from, to, turned } = m.stroke;
            let minutes = m.minutes(f64::INFINITY).unwrap();
            let [down, turns] = [from[2] - to[2], (turned[1] - turned[0]).abs() / 360.0];
            assert!(down / minutes <= 90.0 * 1.002, "{m:?}");
            // At the tip, which is no further out than what it cuts.
            assert!(turns * std::f64::consts::TAU * from[2].min(to[2]).max(0.0) / minutes <= feed * 1.002, "{m:?}");
            assert!(turns == 0.0 || down <= 0.62 * turns * 1.01 + 0.002, "{m:?}");
        }
        // The first turns are at the bar's own edge.
        if feed == 60.0 {
            let first = moves.iter().find(|m| m.stroke.turned[0] != m.stroke.turned[1]).unwrap();
            let edge = first.asks() / 360.0 * std::f64::consts::TAU * 7.0;
            assert!((edge / feed - 1.0).abs() < 0.01, "{edge}");
        }
        let slowest = file.slowest.unwrap();
        assert!(slowest > 0.0 && slowest <= 1.0 + 1e-9, "{slowest}");
        let said = file.notes.iter().find(|note| note.starts_with("The slowest cut passes")).unwrap();
        assert!(said.contains(&format!("{} % of its feed of {feed}.", num((slowest * 1000.0).round() / 10.0))), "{said}");
    }
}

/// A rapid goes along over the bar's circle, down no lower than that, and up
/// from where it cut. A turn is called back up there after each pass.
#[test]
fn rapids_keep_clear_of_the_bar() {
    let scene = test_scene(Far::Free, |_| ());
    let file = built(&scene, "x");
    let moves = moves_of(&scene.p, &file, 1);
    let mut lifts = 0;
    for m in moves.iter().filter(|m| m.rapid) {
        let Stroke { from, to, .. } = m.stroke;
        if from[2] < 7.0 {
            assert!(from[..2] == to[..2] && to[2] >= 7.0, "{m:?}");
            lifts += 1;
        }
        assert!(to[2] > 7.0, "{m:?}");
    }
    assert_eq!(lifts, file.gcode.lines().filter(|line| *line == "G92.4 A0 S0").count());
    assert!(lifts > 10 && !file.gcode.contains("G2 ") && !file.gcode.contains("G3 "));
    // Straight down at a cut only past the bar's end, or over what is gone.
    let mut stock = round_bar(0.2);
    let planted: Vec<RoundMove> = moves.iter().map(|m| RoundMove { rapid: m.rapid || m.stroke.turned[0] != m.stroke.turned[1], ..*m }).collect();
    assert!(cut(&scene.p, &file, &planted, stock.clone()).1.iter().any(|p| p.kind == ProblemKind::Rapid));
    let tools: HashMap<u32, Tool> = HashMap::from([(file.program.tools[0].number, end_mill())]);
    let as_rapids: Vec<RoundMove> = moves.iter().map(|m| RoundMove { rapid: m.stroke.turned[0] == m.stroke.turned[1], ..*m }).collect();
    let ran = crate::around::run_meaning(&mut stock.cutting(), &as_rapids, &tools, 1800.0, None, Some([0.0, f64::INFINITY]));
    assert_eq!(ran.problems, []);
}

/// A bar that is square is turned round, at a slant to begin with as well.
#[test]
fn a_square_bar_comes_out_round() {
    let part = turned(&[[0.0, 5.5], [10.0, 5.5], [10.0, 4.0], [18.0, 4.0]], 90);
    for degrees in [0.0, 28.6] {
        let scene = Scene::bar_of(BarShape::Rectangular, Far::Free, [38.0, 12.0]).with(&part, LOW, [0.0; 2]).steps(vec![to("t", degrees), lathe("x", |_| ())]);
        let file = built(&scene, "x");
        let bar = Around::uncut(Shape::Rectangular { deep: 12.0, thick: 12.0 }, 38.0, CELL);
        let (stock, problems) = cut(&scene.p, &file, &moves_of(&scene.p, &file, 1), bar);
        assert_eq!(problems, []);
        for (from, to, radius) in [(0.5, 9.5, 5.5), (12.0, 17.5, 4.0)] {
            let [most, least] = stands(&stock, LOW + from, LOW + to);
            assert!(least >= radius + 0.199 && most < radius + 0.31, "{degrees} {from}: {most} {least}");
        }
    }
}

/// With the far end held a neck of the step's own thickness stands past the part,
/// and the bar behind it as it was. No tip goes to the axis.
#[test]
fn a_held_far_end_keeps_its_neck() {
    for (far, neck) in [(Far::Tailstock, 2.0), (Far::Chuck(3.0), 3.4)] {
        let scene = test_scene(far, |task| task.neck = neck);
        let file = built(&scene, "x");
        let moves = moves_of(&scene.p, &file, 1);
        let lowest = moves.iter().map(|m| m.stroke.to[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest - neck / 2.0).abs() < 0.0011, "{lowest}");
        assert_eq!(down_to_the_axis(&scene.p, 0), None);
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        let [most, least] = stands(&stock, LOW + 60.0, LOW + 60.7);
        assert!(least >= neck / 2.0 - 0.001 && most < neck / 2.0 + 0.11, "{most} {least}");
        assert!(stands(&stock, LOW, 85.0)[1] >= neck / 2.0 - 0.001);
        assert_eq!(stands(&stock, LOW + 62.5, 86.0), [7.0, 7.0]);
        // The dome ends in the neck and is not cut into.
        assert!(furthest_under(&stock, &outline(&turned(&test_part(), 90)).grown(0.2)).0 < OFF);
        assert!(!file.warnings.iter().any(|w| w.contains("neck")), "{:?}", file.warnings);
    }
    // No room for a mill between the part and what holds the bar.
    let mut close = Scene::bar_of(BarShape::Round, Far::Tailstock, [LOW + 60.5, 14.0]).with(&turned(&test_part(), 36), LOW, [0.0; 2]).steps(vec![lathe("x", |_| ())]);
    close.p.machine.axis.as_mut().unwrap().clearance = Some(0.5);
    let file = built(&close, "x");
    // 60.5 less 0.5 and the radius up to a hundredth, against 58.2 and the radius.
    assert!(file.warnings.iter().any(|w| w.starts_with("No neck is cut at the far end of \"part1.step\": what holds the bar there is 1.38 mm too near")), "{:?}", file.warnings);
}

/// Another part past the free end, beside a held one, or before the part is not
/// cut into: the step is refused with its name. One further off is left alone.
#[test]
fn another_part_in_the_way_refuses_the_step() {
    let ring = turned(&[[0.0, 5.0], [6.0, 5.0]], 36);
    let long = turned(&[[0.0, 6.0], [30.0, 6.0]], 36);
    let two = |far: Far, at: f64, change: &dyn Fn(&mut Lathe)| {
        Scene::bar_of(BarShape::Round, far, [100.0, 14.0]).with(&long, 30.0, [0.0; 2]).with(&ring, at, [0.0; 2]).steps(vec![lathe("x", change)])
    };
    let says = "\"part2.step\" is in the way: this step would cut it as it turns \"part1.step\". Move one of them along the bar, or turn a shorter stretch.";
    for (far, at, refused) in [(Far::Free, 90.0, true), (Far::Tailstock, 90.0, false), (Far::Tailstock, 64.0, true), (Far::Tailstock, 64.3, false), (Far::Free, 21.5, true), (Far::Tailstock, 20.8, false), (Far::Tailstock, 22.0, true)] {
        let scene = two(far, at, &|_| ());
        let why = build_listed(&scene.p, "x", Part::Pocket, None, None, &scene.parts).map(|_| ());
        assert_eq!(why, if refused { Err(vec![says.to_string()]) } else { Ok(()) }, "{at}");
    }
    // A shorter stretch keeps off it.
    let scene = two(Far::Free, 90.0, &|task| task.to = Some(20.0));
    let file = built(&scene, "x");
    assert!(moves_of(&scene.p, &file, 1).iter().filter(|m| !m.rapid).all(|m| m.stroke.from[0] <= 50.0 - R + 0.001));
}

/// Down to the axis is no fault where it is meant, and is one in the same file
/// where it is not.
#[test]
fn the_axis_is_reached_past_the_free_end_alone() {
    let scene = test_scene(Far::Free, |_| ());
    assert_eq!(down_to_the_axis(&scene.p, 0), Some([LOW + 58.0, f64::INFINITY]));
    let file = built(&scene, "x");
    let mut moves = moves_of(&scene.p, &file, 1);
    assert!(moves.iter().filter(|m| m.stroke.to[2] < 1e-9).all(|m| m.stroke.to[0].min(m.stroke.from[0]) > LOW + 58.0));
    assert!(moves.iter().any(|m| m.stroke.to[2] < 1e-9));
    // Over the axis, as a tip there is asked for.
    moves.iter_mut().for_each(|m| (m.stroke.from[1], m.stroke.to[1]) = (0.0, 0.0));
    let tools = HashMap::from([(file.program.tools[0].number, end_mill())]);
    let found = |meant: Option<[f64; 2]>| {
        let ran = crate::around::run_meaning(&mut round_bar(0.2).cutting(), &moves, &tools, 1800.0, None, meant);
        ran.problems.iter().filter(|p| p.kind == ProblemKind::ToAxis).count()
    };
    assert_eq!((found(None), found(Some([LOW + 58.0, f64::INFINITY])), found(Some([BAR[0] + 0.1, f64::INFINITY]))), (1, 0, 1));
    for (step, far) in [(lathe("x", |task| task.to = Some(57.0)), Far::Free), (lathe("x", |_| ()), Far::Tailstock), (part_off("x", |_| ()), Far::Free)] {
        assert_eq!(down_to_the_axis(&scene_of(&turned(&test_part(), 36), far, step).p, 0), None);
    }
    assert_eq!(down_to_the_axis(&scene.p, 1), None);
}

/// From one place to another of the part, and no edge past either.
#[test]
fn a_stretch_is_kept_to() {
    let scene = test_scene(Far::Free, |task| (task.from, task.to) = (Some(9.5), Some(17.0)));
    let file = built(&scene, "x");
    let (stock, problems) = cut_as_built(&scene, &file, CELL);
    assert_eq!(problems, []);
    assert_eq!((stands(&stock, 0.0, LOW + 9.5), stands(&stock, LOW + 17.0, BAR[0])), ([7.0; 2], [7.0; 2]));
    let [most, least] = stands(&stock, LOW + 11.2, LOW + 15.4);
    assert!(least >= 4.199 && most < 4.31, "{most} {least}");
    // Shorter than the mill is wide.
    let scene = test_scene(Far::Free, |task| (task.from, task.to) = (Some(10.0), Some(12.0)));
    assert_eq!(scene.why("x"), ["The stretch is 2 mm long, and \"Ø3.175×22 1F Downcut\" is 3.175 mm wide: it does not fit in it. Take a longer stretch or a narrower mill."]);
}

/// A stem half as thick as the part beside it stays under a low end that is a
/// dome, and none thinner than the neck.
#[test]
fn the_low_end_keeps_its_stem() {
    let mut dome: Vec<[f64; 2]> = (0..=16).map(|i| std::f64::consts::FRAC_PI_2 * f64::from(i) / 16.0).map(|t| [5.0 - 5.0 * t.cos(), 5.0 * t.sin()]).collect();
    dome.push([20.0, 5.0]);
    for (neck, stem) in [(2.0, 0.0), (6.4, 3.2)] {
        let scene = scene_of(&turned(&dome, 60), Far::Free, lathe("x", |task| task.neck = neck));
        let file = built(&scene, "x");
        let (stock, _) = cut_as_built(&scene, &file, CELL);
        // Within a mill's width of the end the part is 4.655 from the axis.
        let stem = f64::max(stem, 4.655 / 2.0);
        assert!(stands(&stock, 0.0, LOW + 0.5)[1] >= stem - 0.02, "{:?}", stands(&stock, 0.0, LOW + 0.5));
        let lowest = moves_of(&scene.p, &file, 1).iter().filter(|m| m.stroke.to[0] < LOW + 5.0).map(|m| m.stroke.to[2]).fold(f64::INFINITY, f64::min);
        assert!(lowest >= stem - 0.02, "{lowest}");
    }
}

/// Built twice the file is the same, and it keeps to a low angle after each pass.
#[test]
fn a_file_is_the_same_twice() {
    let scene = test_scene(Far::Free, |task| task.clearing_tool_ids.push("narrow".into()));
    let [first, second] = [0, 1].map(|_| built(&scene, "x"));
    assert_eq!(first.gcode, second.gcode);
    assert_eq!(first, second);
    assert_eq!(crate::axis::not_given_out(&first.gcode), Some(crate::axis::TURNING_CUT_NOT_GIVEN_OUT));
}

/// The posted file read back goes where the moves of the step go, to half the last
/// place it says, and turns as they turn.
#[test]
fn the_file_read_back_goes_where_the_moves_go() {
    let scene = test_scene(Far::Tailstock, |_| ());
    reads_back(&built(&scene, "x"));
}

pub(super) fn reads_back(file: &Built) {
    use crate::toolpath::Move;
    let mut planned = Vec::new();
    let mut stands = 0.0;
    for m in &file.program.moves {
        match m {
            Move::Turn { a } => stands = *a,
            Move::Unwind => stands = crate::gcode::called_back(stands),
            Move::FeedTurn { to, a, .. } => {
                planned.push((*to, a - stands));
                stands = *a;
            }
            Move::Feed { to, .. } => planned.push((*to, 0.0)),
            _ => {}
        }
    }
    let read: Vec<_> = file.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| (s.to, s.turns.map_or(0.0, |[a, b]| b - a))).collect();
    assert_eq!(planned.len(), read.len());
    for ((to, turned), (at, went)) in planned.iter().zip(&read) {
        assert!((0..3).all(|k| (to[k] - at[k]).abs() < 0.00051), "{to:?} {at:?}");
        assert!((turned - went).abs() < 0.0011, "{turned} {went}");
    }
}

/// No pass takes more off than the row's depth and what the ridges of the one
/// before stood over theirs, with either mill.
#[test]
fn no_pass_takes_more_than_the_depth() {
    let scene = test_scene(Far::Free, |task| task.clearing_tool_ids.push("narrow".into()));
    let file = built(&scene, "x");
    let moves = moves_of(&scene.p, &file, 1);
    let tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let mut stock = round_bar(0.2);
    let mut most = 0.0f64;
    // A pass is the cuts between two rapids.
    for pass in moves.chunk_by(|a, b| a.rapid == b.rapid).filter(|pass| !pass[0].rapid) {
        let before = stock.clone();
        crate::around::run_meaning(&mut stock.cutting(), pass, &tools, 1800.0, None, Some([0.0, f64::INFINITY]));
        let map = stock.map();
        for (column, row) in (0..map.nx).flat_map(|column| (0..map.ny).map(move |row| (column, row))) {
            // At the axis itself the last of a thread goes all at once.
            if stock.at(column, row) > 0.3 {
                most = most.max(before.at(column, row) - stock.at(column, row));
            }
        }
    }
    assert!(most > 0.5 && most < 0.62 * 1.25 + 0.03, "{most}");
}

/// Through the list, on the stock the list keeps and against the part's own
/// lines: nothing is wrong, and nothing is cut of the part.
#[test]
fn through_the_list_nothing_is_wrong() {
    let triangles = turned(&[[0.0, 6.0], [8.0, 6.0], [8.0, 4.0], [14.0, 4.0], [20.0, 1.0]], 60);
    let scene = Scene::bar_of(BarShape::Round, Far::Free, [44.0, BAR[1]]).with(&triangles, LOW, [0.0; 2]).steps(vec![to("t", 90.0), lathe("x", |_| ())]);
    let p = &scene.p;
    let placed = p.design.as_ref().unwrap().models[0].clone();
    let own: Vec<Triangle> = scene.parts.of(&placed).unwrap().triangles().to_vec();
    let mut maps = crate::timeline::tests::maps_of(p, &[(1, own.clone())]);
    crate::between::edge_maps::give(&mut maps, p, &own, &placed);
    crate::between::round_maps::give_round(&mut maps, p, &own, &placed);
    let t = timeline_given(p, &mut Cache::default(), Some(&maps), &scene.parts).unwrap();
    let went = &t.steps[1];
    assert!(went.errors.is_empty() && went.problems.is_empty(), "{:?} {:?}", went.errors, went.problems);
    assert_eq!(went.against[0].cut_round, None);
    assert!(went.warnings.is_empty(), "{:?}", went.warnings);
    assert!(t.files.iter().all(|file| file.complete && file.errors.is_empty()), "{:?}", t.files[0].errors);
    // Of the slowest cut the joined file says as much as the step's.
    assert_eq!(t.files[0].built.as_ref().unwrap().slowest, built(&scene, "x").slowest);
}
