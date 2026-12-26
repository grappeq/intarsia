//! What a finishing leaves on upright walls, told as long as any of it stands: a
//! later cut that takes it further up, or on the other side of a rib, leaves the
//! rest told.

use super::checked::{block, says, small, step, List, LEAVES};
use super::file::lying;
use super::*;
use crate::finish_step::Along;
use crate::geom::fixtures::rect;
use crate::toolpath::P3;

/// How much the finishing leaves on the wall.
const LEFT: f64 = 0.4;

/// A wall up to 11 mm over the bottom, 12 mm from either end of the part, rounded
/// into its floor by more than the ball is: a ball that stays off the wall
/// leaves nothing on the floor. The wall is of two faces, one over the other, the
/// upper first in the file.
fn wall() -> Vec<Triangle> {
    let round = (0..=12).map(|i| (f64::from(i) * 7.5).to_radians().sin_cos()).map(|(sin, cos)| [2.3 * sin - 2.3, 3.3 - 2.3 * cos]);
    let line: Vec<[f64; 2]> = [[12.0, 11.0], [0.0, 11.0], [0.0, 9.4]].into_iter().chain(round.rev()).chain([[-12.0, 1.0]]).collect();
    block(&line)
}

/// `part` roughed to `LEFT` off its walls at `turn`, on a board `wide` mm square,
/// and gone over with a ball that keeps as far off the wall. With how the wall
/// looks at the part, and where it stands along that.
fn kept_off_the_wall(part: &[Triangle], turn: f64, wide: f64) -> (List, [f64; 2], f64) {
    let (p, parts) = down_placed(part, placing(turn, [21.37, 17.803]), 12.0, &["t-endmill"], to(LEFT));
    let mut p = finished(&p, false);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (wide, wide);
    of(&mut p).task = Task::Finish(small(Along::Y, true, 0.02));
    p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().flute_length = Some(20.0);
    let (sin, cos) = turn.to_radians().sin_cos();
    let along = |q: &P3| q[0] * cos + q[1] * sin;
    let ends = lying(&p, &parts).iter().flatten().map(along).fold([f64::INFINITY, f64::NEG_INFINITY], |[l, h], u| [l.min(u), h.max(u)]);
    assert!((ends[1] - ends[0] - 24.0).abs() < 1e-6, "{ends:?}");
    (List::with(p, parts, part), [cos, sin], ends[0] + 12.0)
}

/// Keeps a point in front of the wall, under its top, [`LEFT`] off it.
fn off([cos, sin]: [f64; 2], wall: f64) -> impl Fn(usize, usize, &mut P3) {
    move |_, _, to| {
        let over = to[0] * cos + to[1] * sin - (wall - 1.5 - LEFT);
        if to[2] < -1.05 && over > 0.0 && over < 6.0 {
            (to[0], to[1]) = (to[0] - over * cos, to[1] - over * sin);
        }
    }
}

/// A pocket after the finishing that takes the wall clean, as deep as `deep` only.
fn cleaned(list: &mut List, deep: f64) {
    let mut again = list.p.steps[0].clone();
    again.id = "g".into();
    again.from_model.as_mut().unwrap().to_model = Some(ToModel { deepest: Some(deep), ..to(0.0) });
    list.p.steps.push(again);
    list.p.validate().unwrap();
}

/// All the wall is left 0.4 mm thick, and then taken clean down to 3 mm deep: the
/// 0.4 mm that stands from there to the floor is told after that step and at the
/// end, and is not once it is taken to the floor.
fn the_rest_of_the_height_is_told(part: &[Triangle], turn: f64, wide: f64) {
    for (deep, told) in [(3.0, true), (11.0, false)] {
        let (mut list, way, wall) = kept_off_the_wall(part, turn, wide);
        cleaned(&mut list, deep);
        let t = list.made_wrong("", off(way, wall));
        let f = step(&t, "f");
        assert!(says(f, LEAVES).len() == 1 && says(f, LEAVES)[0].starts_with("Leaves up to 0.4 mm "), "{:?}", f.warnings);
        for held in [step(&t, "g").against[0].held, t.models[0].end] {
            let left = held.left.filter(|left| left.most > 0.2);
            assert_eq!(left.is_some(), told, "{turn} {wide} {deep}: {held:?}");
            if let Some(left) = left {
                let u = left.at[0] * way[0] + left.at[1] * way[1];
                assert!((left.most - LEFT).abs() < 0.01 && (u - wall).abs() < 0.01, "{turn} {wide} {deep}: {left:?}, the wall at {wall}");
            }
        }
    }
}

#[test]
fn a_wall_cleaned_further_up_is_still_told_below() {
    the_rest_of_the_height_is_told(&wall(), 0.0, 900.0);
}

#[test]
fn a_wall_askew_cleaned_further_up_is_still_told_below() {
    the_rest_of_the_height_is_told(&wall(), 17.3, 900.0);
}

/// A rib 1.2 mm thick on a board where one square of the marks is wider than that,
/// left 0.4 mm too thick on both sides. A pocket then cleans the one side: the other
/// is told as it was.
#[test]
fn one_side_of_a_thin_rib_cleaned_leaves_the_other_told() {
    let part = block(&[[-12.0, 2.0], [-0.6, 2.0], [-0.6, 11.0], [0.6, 11.0], [0.6, 2.0], [12.0, 2.0]]);
    for (turn, side) in [(0.0, false), (0.0, true), (28.0, false), (28.0, true)] {
        let (mut list, way, middle) = kept_off_the_wall(&part, turn, 900.0);
        let along = |q: [f64; 2]| q[0] * way[0] + q[1] * way[1] - middle;
        // The floor on that side of the rib, 6.4 mm out from it and past its ends.
        let design = list.p.design.as_mut().unwrap();
        let mut floor = design.regions.iter().find(|r| r.id == list.p.steps[0].region_ids[0]).unwrap().clone();
        let out = if side { [0.6, 7.0] } else { [-7.0, -0.6] };
        let across = [-way[1], way[0]];
        let ends = floor.outer.iter().map(|q| q[0] * across[0] + q[1] * across[1]).fold([f64::INFINITY, f64::NEG_INFINITY], |[l, h], v| [l.min(v), h.max(v)]);
        let at = |[u, v]: [f64; 2]| [0, 1].map(|k| (middle + u) * way[k] + (ends[0] + v) * across[k]);
        floor.outer = rect(out[0], -3.0, out[1], ends[1] - ends[0] + 3.0).into_iter().map(at).collect();
        (floor.id, floor.layer, floor.feature) = (900, design.layers.iter().find(|l| l.model.is_none()).unwrap().id, None);
        floor.holes.clear();
        design.regions.push(floor);
        let mut one = list.p.steps[0].clone();
        (one.id, one.region_ids, one.from_model) = ("g".into(), vec![900], None);
        if let Task::Pocket { depth, .. } = &mut one.task {
            *depth = 10.0;
        }
        list.p.steps.push(one);
        list.p.validate().unwrap();
        let t = list.made_wrong("", move |_, _, to| {
            let u = to[0] * way[0] + to[1] * way[1] - middle;
            let by = u.signum() * (0.6 + 1.5 + LEFT) - u;
            if to[2] < -1.05 && by * u > 0.0 {
                (to[0], to[1]) = (to[0] + by * way[0], to[1] + by * way[1]);
            }
        });
        assert!(says(step(&t, "f"), LEAVES).len() == 1, "{:?}", step(&t, "f").warnings);
        let held = step(&t, "g").against[0].held.left.unwrap();
        let u = along(held.at);
        assert!((held.most - LEFT).abs() < 0.01 && (u.abs() - 0.6).abs() < 0.01 && (u > 0.0) != side, "{turn} {side}: {held:?}, {u} from the middle");
    }
}
