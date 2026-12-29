//! How much the finish of a lathe profile and of a parting off takes at once, by the file read
//! back: no more than the row's depth, but for a strip a tenth of the mill's diameter wide at its
//! rim. Each case is held against the same step built as it was before, which took more.
//!
//! The parts end where the mill comes to their end face, and the step begins just before what is
//! asked: what is cut else takes long and is asked elsewhere.

use super::lathe_roughed::{cut, furthest_under, mill_of, moves_of, outline, reads_back, whole, CELL, LOW};
use super::taken_at_once::taken_by;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::around::{Around, RoundMove};
use crate::axis::BarShape;
use crate::build::lathe::ALL_AT_ONCE;
use crate::lathe::tests::shapes::{about_the_axis, turned};
use crate::lathe::{FlatMill, Outline};
use crate::views::Shape;

/// How thick the bar is, but for one case, and how far it goes on past the part.
const THICK: f64 = 13.0;
const PAST: f64 = 3.0;
/// The most over the row's depth that counts as no more than it.
const NO_MORE: f64 = 0.05;

/// A step on a part of its own, its profile given from the low end, and its mills, each with its
/// row's depth.
pub(super) struct Case {
    pub(super) profile: Vec<[f64; 2]>,
    pub(super) mills: Vec<[f64; 2]>,
    pub(super) far: Far,
    pub(super) thick: f64,
    pub(super) step: Step,
}

impl Case {
    pub(super) fn lathe(profile: Vec<[f64; 2]>, mills: &[[f64; 2]], change: impl Fn(&mut Lathe)) -> Case {
        let step = lathe("x", |task| {
            task.clearing_tool_ids = (0..mills.len()).map(|i| format!("mill{i}")).collect();
            change(task);
        });
        Case { profile, mills: mills.to_vec(), far: Far::Free, thick: THICK, step }
    }

    pub(super) fn off(mill: [f64; 2], neck: f64) -> Case {
        let step = part_off("x", |task| (task.tool_id, task.neck) = (Some("mill0".into()), neck));
        Case { profile: vec![[0.0, 6.0], [4.0, 6.0]], mills: vec![mill], far: if neck > 0.0 { Far::Free } else { Far::Tailstock }, thick: THICK, step }
    }

    fn long(&self) -> f64 {
        LOW + self.profile[self.profile.len() - 1][0] + PAST
    }

    /// Turned about the axis, and the bar turned by hand before.
    pub(super) fn scene(&self) -> Scene {
        let part = about_the_axis(&turned(&self.profile, 90), 11.0);
        let mut scene = Scene::bar_of(BarShape::Round, self.far, [self.long(), self.thick]).with(&part, LOW, [0.0; 2]).steps(vec![to("t", 37.3), self.step.clone()]);
        for (i, [diameter, stepdown]) in self.mills.iter().enumerate() {
            let mut mill = mill_of(&format!("mill{i}"), *diameter);
            mill.cutting[0].stepdown = *stepdown;
            scene.p.tools.push(mill);
        }
        scene
    }

    pub(super) fn stock(&self, scene: &Scene, file: &Built) -> Around {
        let bar = Around::uncut(Shape::Round { diameter: self.thick }, self.long(), CELL);
        let (stock, problems) = cut(&scene.p, file, &moves_of(&scene.p, file, 1), bar);
        assert_eq!(problems, []);
        stock
    }
}

/// The file as it was before the finish asked what it takes at once.
pub(super) fn as_it_was(scene: &Scene) -> Built {
    ALL_AT_ONCE.set(true);
    let file = whole(scene, "x");
    ALL_AT_ONCE.set(false);
    file
}

/// The most over its row's depth and a tenth of it wide that the last mill of a file takes, `along` the bar
/// from the part's low end.
pub(super) fn most(case: &Case, scene: &Scene, file: &Built, along: [f64; 2]) -> f64 {
    let [diameter, stepdown] = case.mills[case.mills.len() - 1];
    let along = [LOW + along[0], (LOW + along[1]).min(case.long())];
    let last = file.program.tools.last().unwrap().number;
    taken_by(scene, file, Some(last), along, &[0.1 * diameter], stepdown + NO_MORE)[0].0.by
}

/// Where a cut goes from and to, and how far the bar turns.
fn went(m: &RoundMove) -> [f64; 7] {
    let (from, to) = (m.stroke.from, m.stroke.to);
    [from[0], from[1], from[2], to[0], to[1], to[2], m.stroke.turned[1] - m.stroke.turned[0]]
}

/// The most and the least a slice of the bar stands at, all the way round.
pub(super) fn round_at(stock: &Around, column: usize) -> [f64; 2] {
    let all = (0..stock.map().ny).map(|row| stock.at(column, row));
    all.fold([f64::NEG_INFINITY, f64::INFINITY], |[most, least], r| [most.max(r), least.min(r)])
}

/// What is added is over the part, and all else is as it was: every turning cut of the file as it
/// was is made in its order, and the bar then stands as it did.
pub(super) fn adds_nothing_under(case: &Case, scene: &Scene, was: &Built, is: &Built) {
    let part = outline(&about_the_axis(&turned(&case.profile, 90), 11.0));
    let off = |m: &&RoundMove| !m.rapid && m.stroke.turned[0] != m.stroke.turned[1];
    let before: Vec<[f64; 7]> = moves_of(&scene.p, was, 1).iter().filter(off).map(went).collect();
    let mut next = before.iter().peekable();
    let mut added = 0;
    for m in moves_of(&scene.p, is, 1).iter().filter(off) {
        if next.peek().is_some_and(|one| one.iter().zip(went(m)).all(|(a, b)| (a - b).abs() < 0.0025)) {
            next.next();
            continue;
        }
        added += 1;
        let radius = is.program.tools.iter().find(|t| t.number == m.tool).unwrap().tool.diameter / 2.0;
        for i in 0..=8 {
            let at = [0, 1, 2].map(|k| m.stroke.from[k] + (m.stroke.to[k] - m.stroke.from[k]) * f64::from(i) / 8.0);
            // The file says a place along the bar to a thousandth: on a steep end that lifts the lowest.
            let lowest = [-0.0005, 0.0, 0.0005].map(|by| FlatMill { radius, off: at[1] }.lowest_at(&part, at[0] + by)).into_iter().fold(f64::INFINITY, f64::min);
            assert!(at[2] >= lowest - 0.005, "{at:?} under {lowest}: {m:?}");
        }
    }
    assert!(next.next().is_none(), "{} of {} cuts are not made", next.count() + 1, before.len());
    assert!(added > 0);
    let [was, is] = [was, is].map(|file| case.stock(scene, file));
    for column in 0..is.map().nx {
        // All the way round: a pass more turns the ridges of those after it. A turn more at the
        // foot of a wall takes some of one, which on a steep slope is higher than it is square to that.
        let [was, is] = [&was, &is].map(|stock| round_at(stock, column));
        for (was, is) in was.into_iter().zip(is) {
            assert!((-0.003..0.06).contains(&(was - is)), "{was} to {is} at {}", (column as f64 + 0.5) * CELL - LOW);
        }
    }
    let under = furthest_under(&is, &part);
    assert!(under.0 < 0.003 || matches!(case.step.task, Task::PartOff(_)), "{under:?}");
}

/// The case takes more than the row says as it was built, and no more as it is.
pub(super) fn is_held(case: &Case, along: [f64; 2]) {
    let scene = case.scene();
    let (was, is) = (as_it_was(&scene), whole(&scene, "x"));
    let [before, after] = [&was, &is].map(|file| most(case, &scene, file, along));
    println!("{before:.2} to {after:.2} mm, {:.2} to {:.2} minutes", was.stats.minutes, is.stats.minutes);
    assert!(before > case.mills[0][1] + 0.08, "{before}: nothing to mend");
    assert_eq!(after, 0.0);
    assert_eq!((&was.warnings, &was.left_standing), (&is.warnings, &is.left_standing));
    adds_nothing_under(case, &scene, &was, &is);
}

fn flat() -> Vec<[f64; 2]> {
    vec![[0.0, 6.0], [2.0, 6.0]]
}

/// The far end's face: the turn onto the axis, and with the narrower mill the rim's before it.
#[test]
fn the_turn_onto_the_axis_at_an_end_face_takes_a_depth_at_a_time() {
    is_held(&Case::lathe(flat(), &[[6.0, 1.0]], |task| task.from = Some(1.0)), [1.5, 9.0]);
}

#[test]
fn an_end_face_with_a_narrower_mill_too() {
    is_held(&Case::lathe(flat(), &[[4.0, 0.5]], |task| task.from = Some(1.0)), [1.5, 9.0]);
}

/// Both feet of a collar, on a thin neck where the bulge beside a wall stands high, and with more
/// left for the finish than a strip may be wide. The end face is not cut.
#[test]
fn the_feet_of_a_collar_are_cut_a_depth_at_a_time() {
    let collar = vec![[0.0, 1.0], [5.0, 1.0], [5.0, 4.0], [6.5, 4.0], [6.5, 1.0], [13.0, 1.0]];
    let case = Case::lathe(collar, &[[4.0, 0.5]], |task| (task.from, task.to, task.allowance) = (Some(0.5), Some(11.0), 0.5));
    let scene = case.scene();
    let (was, is) = (as_it_was(&scene), whole(&scene, "x"));
    // On the side away from the chuck, then on that to it.
    for along in [[6.5, 11.0], [0.5, 5.0]] {
        let [before, after] = [&was, &is].map(|file| most(&case, &scene, file, along));
        println!("{along:?}: {before:.2} to {after:.2}");
        assert!(before > 0.58 && after == 0.0, "{along:?}: {before} {after}");
    }
    adds_nothing_under(&case, &scene, &was, &is);
}

#[test]
fn the_rim_at_a_steep_end_takes_a_depth_at_a_time() {
    is_held(&Case::lathe(vec![[0.0, 6.0], [2.0, 6.0], [3.0, 0.5]], &[[4.0, 0.5]], |task| task.from = Some(1.0)), [1.5, 9.0]);
}

#[test]
fn the_rim_at_a_dome_takes_a_depth_at_a_time() {
    let arc = (0..=24).map(|i| std::f64::consts::FRAC_PI_2 * f64::from(i) / 24.0).map(|t| [1.0 + 6.0 * t.sin(), (6.0 * t.cos()).max(0.02)]);
    let profile: Vec<[f64; 2]> = [[0.0, 6.0]].into_iter().chain(arc).collect();
    is_held(&Case::lathe(profile, &[[4.0, 0.5]], |task| task.from = Some(5.0)), [6.0, 10.0]);
}

/// More left for the finish than a tenth of the mill: a whole wall was taken at once.
#[test]
fn a_wall_is_not_taken_at_once_by_a_thin_mill() {
    is_held(&Case::lathe(vec![[0.0, 2.0], [1.0, 2.0]], &[[1.0, 0.4]], |task| task.from = Some(0.5)), [0.9, 2.2]);
}

/// More left for the finish than the row's depth: along a cylinder and a slope it is gone over at
/// two heights.
#[test]
fn what_is_left_over_a_long_stretch_is_taken_a_depth_at_a_time() {
    let profile = vec![[0.0, 5.0], [5.0, 5.0], [8.0, 3.5], [12.0, 3.5]];
    let case = Case::lathe(profile, &[[4.0, 0.4]], |task| (task.from, task.to, task.allowance) = (Some(1.0), Some(11.0), 1.0));
    is_held(&case, [1.0, 11.0]);
}

#[test]
fn parting_off_to_a_neck_takes_a_depth_at_a_time() {
    is_held(&Case::off([10.0, 1.0], 2.0), [-14.0, 1.0]);
}

#[test]
fn parting_off_right_through_takes_a_depth_at_a_time() {
    is_held(&Case::off([10.0, 0.4], 0.0), [-14.0, 1.0]);
}

/// Along a thin pin at the part's end the last depth has a core of half a millimetre to take, over a shallow
/// row. It is made in depths too, and the part comes free with the last cut alone.
#[test]
fn a_thin_pin_is_cut_free_a_depth_at_a_time() {
    let case = Case { profile: vec![[0.0, 0.1], [8.0, 0.1], [8.0, 3.0], [10.0, 3.0]], ..Case::off([4.0, 0.3], 0.0) };
    is_held(&case, [-6.0, 7.0]);
    let scene = case.scene();
    let file = whole(&scene, "x");
    let moves = moves_of(&scene.p, &file, 1);
    let last = moves.iter().rposition(|m| m.rapid && m.stroke.to[2] < m.stroke.from[2]).unwrap();
    let bar = Around::uncut(Shape::Round { diameter: THICK }, case.long(), CELL);
    let held = cut(&scene.p, &file, &moves[..last], bar).0;
    let least = (0..held.map().nx).map(|column| round_at(&held, column)[1]).fold(f64::INFINITY, f64::min);
    assert!(least > 0.29, "{least}");
}

/// What takes no more than its row says is built as it was, to the byte.
#[test]
fn a_file_that_takes_no_more_is_as_it_was() {
    let collar = vec![[0.0, 3.0], [5.0, 3.0], [5.0, 6.0], [7.0, 6.0], [7.0, 3.0], [12.0, 3.0], [14.0, 5.0], [15.0, 5.0]];
    for case in [Case::lathe(collar, &[[8.0, 3.0]], |_| ()), Case::lathe(flat(), &[[8.0, 3.0]], |_| ()), Case::off([6.0, 1.0], 2.0), Case::off([6.0, 1.0], 0.0)] {
        let scene = case.scene();
        assert_eq!(as_it_was(&scene).gcode, whole(&scene, "x").gcode);
    }
}

#[test]
fn a_file_with_depths_is_the_same_twice_and_reads_back() {
    for case in [Case::lathe(flat(), &[[4.0, 0.5]], |_| ()), Case::off([10.0, 1.0], 2.0)] {
        let scene = case.scene();
        let [first, second] = [0, 1].map(|_| whole(&scene, "x"));
        reads_back(&first);
        assert_eq!(first, second);
        assert_ne!(first.gcode, as_it_was(&scene).gcode);
    }
}

/// How high the bar stands under a mill, with a strip at its sides left out: next to a wall it
/// has just turned beside, a fifth of its diameter with its middle over the axis.
#[test]
fn the_bar_stands_as_high_as_the_rim_leaves_it() {
    let bar = Outline::bar(0.0, 20.0, 7.0);
    let rim = FlatMill { radius: 3.0, off: 3.0 };
    let left = rim.left_along(&crate::lathe::Heights::level(10.0, 14.0, 0.0), &bar);
    let axis = FlatMill { off: 0.0, ..rim };
    assert!((axis.stands_along(&left, 10.0, 10.0, 0.6).lowest() - 1.2).abs() < 0.005);
    // Where the rim itself stood next to nothing is left to it: a hair on what is a radius of
    // 1.2 there is a tenth in height.
    assert!(rim.stands_along(&left, 10.0, 10.0, 0.6).lowest() < 0.15);
    // The bar as it was comes within the strip from here on.
    let along = rim.stands_along(&left, 8.0, 10.0, 0.6);
    assert!(along.at(9.5).unwrap() < 7.0 - 1.0 && along.at(9.3).unwrap() > 6.5, "{along:?}");
    assert!(along.points().windows(2).all(|w| w[1][0] >= w[0][0]) && along.points().len() > 2);
}
