//! What refuses a lathe profile, and what is said of what it turns.

use super::turning_tasks::{lathe, scene, to, Far, Scene, BAR, LOW, NOTHING};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{about_the_axis, ring, skin, test_part, turned, Ring};
use crate::model::Triangle;

/// The part turned to `profile` in 36, `low` along a round bar on the tailstock.
fn of(triangles: &[Triangle], low: f64, off: [f64; 2]) -> Scene {
    Scene::bar(BarShape::Round, Far::Tailstock).with(triangles, low, off).steps(vec![lathe("x", |_| ())])
}

#[test]
fn a_stretch_begins_before_it_ends_and_within_the_part() {
    let why = |from: Option<f64>, to: Option<f64>| scene(vec![lathe("x", |task| (task.from, task.to) = (from, to))]).why("x");
    for (from, to) in [(None, None), (Some(0.0), Some(58.0)), (Some(20.0), None), (None, Some(20.0)), (Some(8.0), Some(18.0))] {
        assert_eq!(why(from, to), NOTHING, "{from:?} {to:?}");
    }
    let backwards = |from: &str, to: &str| format!("The stretch begins at {from} mm and ends at {to} mm: it has to end further from the part's low end than it begins.");
    assert_eq!(why(Some(20.0), Some(12.5)), [backwards("20", "12.5")]);
    assert_eq!(why(Some(20.0), Some(20.0)), [backwards("20", "20")]);
    assert_eq!(why(None, Some(0.0)), [backwards("0", "0")]);
    let outside = |from: &str, to: &str| format!("The stretch goes from {from} to {to} mm, and the part is 58 mm long.");
    assert_eq!(why(Some(10.0), Some(58.5)), [outside("10", "58.5")]);
    assert_eq!(why(Some(58.0), None), [outside("58", "58")]);
    assert_eq!(why(Some(70.0), Some(80.0)), [outside("70", "80")]);
}

/// Turned about the upright axis off the square, the box round the part's box
/// is longer than the part: its own ends count, once its triangles are there.
#[test]
fn the_parts_own_ends_count_where_it_is_turned_off_the_square() {
    let cone = turned(&[[0.0, 5.0], [24.0, 1.0]], 72);
    let mut scene = of(&cone, LOW, [0.0; 2]).steps(vec![lathe("x", |task| task.to = Some(24.5))]);
    let placed = &mut scene.p.design.as_mut().unwrap().models[0];
    placed.turn = 31.0;
    let [x0, y0, x1, y1] = placed.bounds();
    placed.at[1] = (BAR[1] - (y1 - y0)) / 2.0;
    // 24 cos 31 and the two radii by sin 31, where the box takes the wide one twice.
    assert!((x1 - x0 - 25.72).abs() < 0.01, "{}", x1 - x0);
    let model = crate::parts::placed(&cone, placed);
    scene.parts.insert(1, std::rc::Rc::new(model));
    assert_eq!(scene.why("x")[0], "The stretch goes from 0 to 24.5 mm, and the part is 23.66 mm long.");
}

/// Held against each thing that holds the bar, with what is missing.
#[test]
fn a_stretch_too_near_what_holds_the_bar_is_refused_with_what_is_missing() {
    let part = turned(&[[0.0, 6.0], [20.0, 5.0], [40.0, 6.0]], 36);
    let at = |far: Far, low: f64| Scene::bar(BarShape::Round, far).with(&part, low, [0.0; 2]).steps(vec![lathe("x", |_| ())]).why("x").join(" ");
    // Bisected: where it is refused no longer, and there by how much less.
    let missing = |why: &str| why.split("The stretch is ").nth(1).map(|rest| rest.split(' ').next().unwrap().parse::<f64>().unwrap());
    for (far, inwards, start, what) in [
        (Far::Free, 1.0, 0.0, "the chuck's jaws"),
        (Far::Tailstock, -1.0, BAR[0] - 40.0, "the tailstock"),
        (Far::Chuck(8.0), -1.0, BAR[0] - 48.0, "the second chuck's jaws"),
    ] {
        let first = at(far, start);
        let short = missing(&first).unwrap_or_else(|| panic!("{what}: {first}"));
        assert!(first.contains(what) && first.contains("t-endmill") | first.contains("Downcut"), "{first}");
        assert!(short > 0.0 && short < 5.0, "{first}");
        let near = at(far, start + inwards * (short - 0.5));
        assert!((missing(&near).unwrap() - 0.5).abs() < 0.0101, "{near}");
        // Beside what holds the far end the mills go no further than they may, as at the low one.
        assert_eq!(at(far, start + inwards * (short + 0.001)), "", "{what}");
    }
}

/// The collet is named where it is what comes too near, and a stretch of the
/// part further off is turned all the same.
#[test]
fn a_wide_collet_is_what_is_named() {
    let mut scene = Scene::bar(BarShape::Round, Far::Tailstock).with(&turned(&test_part(), 36), 20.0, [0.0; 2]).steps(vec![lathe("x", |_| ())]);
    crate::axis::tests::over_the_bit(&mut scene.p, 44.0, 40.0, 44.0);
    let why = scene.why("x").join(" ");
    assert!(why.contains("too near the chuck's jaws for the collet of \""), "{why}");
    let Task::Lathe(task) = &mut scene.p.steps[0].task else { unreachable!() };
    (task.from, task.to) = (Some(15.0), Some(40.0));
    assert_eq!(scene.why("x"), NOTHING);
}

/// Off the axis nothing is round about it, and how far off is said.
#[test]
fn a_part_beside_the_axis_is_refused_with_how_far_off_it_lies() {
    let part = turned(&[[0.0, 6.0], [20.0, 6.0], [20.0, 4.0], [40.0, 4.0]], 36);
    let says = |off: &str| format!("Nothing of the stretch is round about the bar's axis: the middle of \"part1.step\" lies {off} mm off it. Place the part on the axis.");
    assert_eq!(of(&part, LOW, [3.0, -4.0]).why("x"), [says("5")]);
    assert_eq!(of(&part, LOW, [0.0, 2.5]).why("x"), [says("2.5")]);
    // Turned about its own axis by no part of a turn it is the same.
    assert_eq!(of(&about_the_axis(&part, 23.7), LOW, [3.0, -4.0]).why("x"), [says("5")]);
    // A box has no such cylinder.
    let square = about_the_axis(&turned(&[[0.0, 6.0], [40.0, 6.0]], 4), 17.0);
    assert_eq!(of(&square, LOW, [0.0; 2]).why("x"), ["Nothing of the stretch is round about the bar's axis: there is nothing to turn."]);
    // Nor has one on the axis whose edges are rounded, each about a middle of its own.
    let edge = |k: usize| (k as f64 * 90.0 + 45.0).to_radians();
    let rounded: Vec<[f64; 2]> = (0..36).map(|i| (edge(i / 9), (i / 9 * 90 + i % 9 * 90 / 8) as f64)).map(|(m, a)| {
        let (out, a) = (32f64.sqrt(), a.to_radians());
        [out * m.cos() + a.cos(), out * m.sin() + a.sin()]
    }).collect();
    let at = |x: f64, k: usize| [x, rounded[k % 36][0], rounded[k % 36][1]];
    let mut part: Vec<Triangle> = (0..36).flat_map(|k| [[at(0.0, k), at(40.0, k), at(40.0, k + 1)], [at(0.0, k), at(40.0, k + 1), at(0.0, k + 1)]]).collect();
    part.extend((0..36).flat_map(|k| [[[0.0; 3], at(0.0, k + 1), at(0.0, k)], [[40.0, 0.0, 0.0], at(40.0, k), at(40.0, k + 1)]]));
    assert_eq!(of(&part, LOW, [0.0; 2]).why("x"), ["Nothing of the stretch is round about the bar's axis: there is nothing to turn."]);
}

/// Out of a round bar and out of a square one, and only where the stretch is.
#[test]
fn a_part_that_reaches_out_of_the_bar_is_refused() {
    // From 20 to 24 a flange 0.4 thicker than the bar, but for its underside: no
    // part is placed below the stock's bottom.
    let flange = |turn: f64| if turn.sin() > -0.5 { 15.4 } else { 14.0 };
    let part = skin(&[ring(0.0, 6.0), ring(20.0, 6.0), (20.0, Box::new(flange)), (24.0, Box::new(flange)), ring(24.0, 6.0), ring(40.0, 6.0)], 72);
    for shape in [BarShape::Round, BarShape::Rectangular] {
        let why = |from: Option<f64>, to: Option<f64>| {
            let steps = vec![lathe("x", |task| (task.from, task.to) = (from, to))];
            Scene::bar(shape, Far::Tailstock).with(&part, LOW, [0.0; 2]).steps(steps).why("x")
        };
        let out = why(None, None);
        assert!(out.len() == 1 && out[0].starts_with("\"part1.step\" reaches 0.4 mm out of the bar, 50 mm from the jaws' tips."), "{out:?}");
        assert_eq!(why(Some(24.5), None), NOTHING);
        assert_eq!(why(None, Some(19.5)), NOTHING);
    }
    // In the corner of a square bar and out of a round one as wide.
    let mut square = turned(&[[0.0, 6.0], [10.0, 6.0]], 36);
    square.extend(about_the_axis(&skin(&[ring(10.0, 17.0), ring(20.0, 17.0)], 4), 45.0));
    let why = |shape| Scene::bar(shape, Far::Tailstock).with(&square, LOW, [0.0; 2]).steps(vec![lathe("x", |_| ())]).why("x");
    assert!(why(BarShape::Round).join(" ").contains("reaches 2 mm out of the bar"), "{:?}", why(BarShape::Round));
    assert_eq!(why(BarShape::Rectangular), ["Not round from 10 to 20 mm: turned to the circle its corners sweep."]);
}

/// Not round on part of its length is said and refuses nothing, for what of it
/// the stretch has, at a slant as well.
#[test]
fn what_is_not_round_is_said_with_where_it_is() {
    let hex = |turn: f64| 5.0 * (std::f64::consts::PI / 6.0).cos() / ((turn.rem_euclid(std::f64::consts::PI / 3.0)) - std::f64::consts::PI / 6.0).cos();
    let part = skin(
        &[ring(0.0, 6.0), ring(12.0, 6.0), (12.0, Box::new(hex)), (20.0, Box::new(hex)), ring(20.0, 6.0), ring(30.0, 6.0), (30.0, Box::new(hex)), (33.5, Box::new(hex)), ring(33.5, 4.0), ring(40.0, 4.0)],
        72,
    );
    let part = about_the_axis(&part, 11.3);
    let why = |from: Option<f64>, end: Option<f64>, degrees: f64| {
        let steps = vec![to("t", degrees), lathe("x", |task| (task.from, task.to) = (from, end))];
        Scene::bar(BarShape::Round, Far::Tailstock).with(&part, LOW, [0.0; 2]).steps(steps).why("x")
    };
    for degrees in [0.0, 37.0] {
        assert_eq!(why(None, Some(25.0), degrees), ["Not round from 12 to 20 mm: turned to the circle its corners sweep."]);
        assert_eq!(why(Some(15.0), None, degrees), ["Not round from 15 to 20 and from 30 to 33.5 mm: turned to the circle its corners sweep."]);
        assert_eq!(why(Some(20.0), Some(30.0), degrees), NOTHING);
        assert_eq!(why(Some(13.0), Some(19.0), degrees)[0], "Nothing of the stretch is round about the bar's axis: there is nothing to turn.");
    }
}

/// The turned part of the geometry's tests, however it stands about the axis.
#[test]
fn a_turned_part_is_refused_nothing() {
    for (round, degrees) in [(24, 0.0), (36, 14.0), (90, 71.3)] {
        assert_eq!(of(&about_the_axis(&turned(&test_part(), round), degrees), LOW, [0.0; 2]).why("x"), NOTHING, "{round} {degrees}");
    }
}

/// A little off the axis it is turned all the same, and by how much is said, once
/// it is over 0.05 mm.
#[test]
fn a_part_a_little_off_the_axis_is_turned_and_said() {
    let part = turned(&[[0.0, 6.0], [20.0, 6.0], [20.0, 4.0], [40.0, 4.0]], 72);
    let says = |off: &str| format!("The middle of \"part1.step\" lies {off} mm off the bar's axis: it comes out that much thicker.");
    assert_eq!(of(&part, LOW, [0.24, -0.32]).why("x"), [says("0.4")]);
    assert_eq!(of(&about_the_axis(&part, 23.7), LOW, [0.0, 0.1]).why("x"), [says("0.1")]);
    assert_eq!(of(&part, LOW, [0.03, 0.03]).why("x"), NOTHING);
    // Less than half round, with a square head at its far end.
    let half = |x: f64| -> Ring { (x, Box::new(|a: f64| if a.cos() > 0.2 { 5.0 } else { 2.0 })) };
    let head = |x: f64| -> Ring { (x, Box::new(|a: f64| 4.0 / a.cos().abs().max(a.sin().abs()))) };
    let part = skin(&[half(0.0), half(20.0), head(20.0), head(30.0)], 120);
    assert!(of(&part, LOW, [0.3, 0.0]).why("x").contains(&says("0.3")), "{:?}", of(&part, LOW, [0.3, 0.0]).why("x"));
}

/// Where the bar's clearances say a part fits ([`crate::axis::clearances`]) its
/// profile is turned. At both ends, where a profile leaves a stem and cuts none of the
/// width beside the part, it is refused only once that width more is gone.
#[test]
fn a_part_is_turned_wherever_the_clearances_say_it_fits() {
    for (far, long) in [(Far::Free, 80.0), (Far::Tailstock, 80.0), (Far::Chuck(8.0), 88.0)] {
        let mut bar = Scene::bar_of(BarShape::Round, far, [long, 14.0]);
        // A contour's, which a profile does not ask for.
        bar.p.setup.finish_allowance = 0.0;
        let tool = bar.p.tools.iter().find(|tool| tool.id == "t-endmill").unwrap().clone();
        let wide = tool.diameter;
        let ask = crate::axis::ReachAsk { tool, stick_out: None, angle: crate::axis::Angle::of(0.0).unwrap(), safe_height: None, pass: None };
        let fits = crate::axis::clearances(&bar.p, Some(&ask)).unwrap().part.unwrap();
        let why = |from: f64, to: f64| {
            let part = turned(&[[0.0, 5.0], [20.0, 4.0], [to - from, 5.5]], 36);
            let scene = Scene::bar_of(BarShape::Round, far, [long, 14.0]).with(&part, from, [0.0; 2]);
            scene.steps(vec![lathe("x", |task| task.allowance = 0.0)]).why("x")
        };
        assert_eq!(why(fits.from, fits.to), NOTHING);
        if !matches!(far, Far::Free) {
            assert_eq!(why(fits.from, fits.to + wide), NOTHING);
            assert!(why(fits.from, fits.to + wide + 0.02)[0].starts_with("The stretch is "));
        }
        assert_eq!(why(fits.from - wide, fits.to), NOTHING);
        assert!(why(fits.from - wide - 0.01, fits.to)[0].contains("too near the chuck's jaws"));
    }
}
