//! Where a step above cut the bar to is told from its part's triangles, whatever the step
//! below is: a part drawn off the square and set straight ends short of the box round its
//! box. On a bar 14 across.

use std::rc::Rc;

use super::driven::{cuts, drawn, hole_of, holed_at, of, of_necks, out, sticks, INTO_A_NECK, ON_A_NECK};
use super::driven_stems::{into_far, stems, THICK};
use super::lathe_roughed::{whole, BAR};
use super::part_off_far::far_off;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{about_the_axis, turned};
use crate::model::Triangle;
use crate::parts::{at_hand_key, placed, wanted, wanted_by, Parts};
use crate::timeline::{timeline_given, Cache};
use crate::turn::tests::{pocket, step};

/// `triangles` as a file has them that draws the part turned by `turn` the other way.
fn off_the_square(triangles: &[Triangle], turn: f64) -> Vec<Triangle> {
    let (s, c) = turn.to_radians().sin_cos();
    triangles.iter().map(|t| t.map(|[x, y, z]| [x * c + y * s, y * c - x * s, z])).collect()
}

/// `scene` with a part drawn off the square and set straight again by `turn` degrees, its
/// real low end at `low`.
pub(super) fn with_askew(scene: Scene, part: &[Triangle], turn: f64, low: f64) -> Scene {
    let drawn = off_the_square(part, turn);
    let mut scene = scene.with(&drawn, low, [0.0; 2]);
    let half = scene.p.base.thickness / 2.0;
    let model = scene.p.design.as_mut().unwrap().models.last_mut().unwrap();
    model.turn = turn;
    for k in 0..2 {
        let all: Vec<f64> = placed(&drawn, model).triangles().iter().flatten().map(|p| p[k]).collect();
        let (least, most) = (all.iter().copied().fold(f64::INFINITY, f64::min), all.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        model.at[k] += if k == 0 { low - least } else { half - (least + most) / 2.0 };
    }
    let (id, own) = (model.id, Rc::new(placed(&drawn, model)));
    scene.parts.insert(id, own);
    scene.p.validate().unwrap();
    scene
}

fn facing(above_auto: bool) -> Task {
    Task::Facing { above: 0.0, above_auto, depth: 1.0, start_depth: 0.0, margin: 0.0, margin_auto: false, tool_id: Some("t-endmill".into()), pattern: Default::default(), direction: Default::default(), stop: Default::default(), stop_past: 0.0 }
}

fn short() -> Vec<Triangle> {
    turned(&[[0.0, 5.0], [15.0, 5.0]], 48)
}

/// Part 1 from 20 to 35 and part 2 from 45 to 60, the first set straight by `turn`.
fn two(turn: f64, far: Far, steps: Vec<Step>) -> Scene {
    let scene = with_askew(Scene::bar_of(BarShape::Round, far, BAR), &short(), turn, 20.0).with(&short(), 45.0, [0.0; 2]);
    let mut scene = scene.steps(steps);
    scene.p.tools.push(twist_drill());
    scene
}

/// The box round the box of such a part goes 4.33 past both its ends: a hole into its
/// neck, one past it and one into its stem are told what they are told of a part drawn straight.
#[test]
fn the_neck_of_a_part_set_straight_is_where_the_part_ends() {
    let first = || far_off("turned", 1, 2.0);
    let of_hole = |turn: f64, at: [f64; 2], depth: f64| of_necks(&holed_at(two(turn, Far::Tailstock, vec![first(), hole_of(depth)]), at));
    let of_stem = |turn: f64, to: Option<f64>, at: [f64; 2]| stems(&holed_at(two(turn, Far::Tailstock, vec![lathe("turned", move |task| task.to = to), hole_of(13.0)]), at));
    let ends = two(-30.0, Far::Tailstock, vec![first()]).p.design.unwrap().models[0].bounds();
    assert!((ends[2] - 39.33).abs() < 0.01, "{ends:?}");
    for turn in [-30.0, 17.0, 211.0] {
        assert_eq!(of_hole(turn, [37.0, 7.0], 13.0), [cuts("into", "turned", "2")], "{turn}");
        assert_eq!(of_hole(turn, [41.0, 7.0], 4.5), [cuts("past", "turned", "2")], "{turn}");
        assert_eq!(of_hole(turn, [37.0, 7.0], 5.0), [""; 0]);
        assert_eq!(of_hole(turn, [33.4, 7.0], 13.0), [""; 0]);
        // To the part's end as it comes, and typed.
        for to in [None, Some(15.0)] {
            assert_eq!(of_stem(turn, to, [37.0, 7.0]), [into_far("turned", THICK)], "{turn} {to:?}");
            assert_eq!(of_stem(turn, to, [33.4, 7.0]), [""; 0]);
            assert_eq!(of_stem(turn, to, [39.8, 7.0]), [""; 0]);
        }
        // A stretch that ends in the part leaves none.
        assert_eq!(of_stem(turn, Some(12.0), [37.0, 7.0]), [""; 0]);
    }
    // From underneath, and faced all along at a slant.
    let from = |degrees: f64, step: Step| of_necks(&holed_at(two(-30.0, Far::Tailstock, vec![first(), to("t", degrees), step]), [37.0, 7.0]));
    assert_eq!(from(180.0, hole_of(13.0)), [cuts("into", "turned", "2")]);
    assert_eq!(from(28.6, step("x", Vec::new(), facing(false))), [cuts("past", "turned", "2")]);
}

/// The slot of its parting off is at its own low end, from 16.03 on. By the box it would
/// begin at 11.7, and end at 15.67.
#[test]
fn the_slot_of_a_part_set_straight_is_where_the_part_begins() {
    let of_hole = |turn: f64, x: f64, depth: f64| of(&holed_at(two(turn, Far::Tailstock, vec![part_off("off", |_| ()), hole_of(depth)]), [x, 7.0]), "x");
    for turn in [0.0, -30.0] {
        assert!(of_hole(turn, 13.5, 13.0).is_ok(), "{turn}: {:?}", of_hole(turn, 13.5, 13.0));
        assert_eq!(of_hole(turn, 41.0, 5.0), Err(vec![ON_A_NECK.to_string()]), "{turn}");
    }
    assert_eq!(of_hole(0.0, 18.0, 13.0), Err(vec![INTO_A_NECK.to_string()]));
    // Over the box round it, a drawn shape counts as one of the part.
    assert!(of_hole(-30.0, 18.0, 13.0).unwrap_err()[0].contains("is parted off by \"off\" above"));
}

/// How far the bar sticks out counts to where it was turned away.
#[test]
fn the_bar_ends_where_the_part_set_straight_does() {
    let said = |turn: f64, to: Option<f64>| {
        let scene = with_askew(Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&short(), 17.0, [0.0; 2]), &short(), turn, 45.0);
        sticks(&scene.steps(vec![lathe("turned", move |task| (task.model, task.to) = (2, to)), part_off("x", |_| ())]), "x")
    };
    // From the slot at 13.03 to 60.
    let straight = said(0.0, None);
    assert_eq!(straight, [out("The bar", "46.97", "2")]);
    for (turn, to) in [(-30.0, None), (-30.0, Some(15.0)), (17.0, Some(15.0))] {
        assert_eq!(said(turn, to), straight, "{turn} {to:?}");
    }
}

/// A profile refused for what its part's triangles alone show turned nothing, for a
/// parting off of another part and for a step that turns nothing.
#[test]
fn a_profile_refused_by_its_parts_triangles_leaves_the_bar_as_it_was() {
    // A square one has nothing round, and one of 7.2 is out of the bar.
    let square = about_the_axis(&turned(&[[0.0, 6.0], [15.0, 6.0]], 4), 17.0);
    let wide = turned(&[[0.0, 5.0], [10.0, 5.0], [10.0, 6.9], [15.0, 6.9]], 48);
    let raised = wide.iter().map(|t| t.map(|[x, y, z]| [x, y, if x >= 10.0 && z > 0.0 { z * 1.05 } else { z }])).collect::<Vec<_>>();
    for part in [square, raised] {
        let scene = |far: Far, step: Step| {
            let mut scene = Scene::bar_of(BarShape::Round, far, BAR).with(&short(), 20.0, [0.0; 2]).with(&part, 45.0, [0.0; 2]).steps(vec![lathe("turned", |task| task.model = 2), step]);
            scene.p.tools.push(twist_drill());
            scene
        };
        let off = scene(Far::Free, part_off("x", |_| ()));
        assert!(of(&off, "turned").is_err());
        let mut alone = scene(Far::Free, part_off("x", |_| ()));
        alone.p.steps.remove(0);
        assert_eq!(sticks(&off, "x").len(), 1);
        assert_eq!(sticks(&off, "x"), sticks(&alone, "x"));
        assert_eq!(of_necks(&holed_at(scene(Far::Tailstock, hole_of(13.0)), [62.0, 7.0])), [""; 0]);
    }
}

/// With the part not at hand its parting off gives no file. The step below is told of a neck
/// from the first place on where the part may end.
#[test]
fn of_a_part_not_at_hand_more_is_said() {
    let necks = |x: f64| {
        let scene = holed_at(two(-30.0, Far::Tailstock, vec![far_off("turned", 1, 2.0), hole_of(13.0)]), [x, 7.0]);
        let built = build_listed(&scene.p, "x", Part::Pocket, None, None, &Parts::none()).unwrap();
        built.warnings.iter().filter(|line| line.contains("drives the bar")).count()
    };
    for x in [37.0, 41.0, 50.0] {
        assert_eq!(necks(x), 1, "{x}");
    }
    assert_eq!(necks(24.0), 0);
}

/// Every step below one that turns the bar asks for that one's part, a suppressed one's
/// not, and is built all the same where it is not at hand.
#[test]
fn a_step_asks_for_the_parts_of_those_above_it() {
    let second = || part_off("off", |task| task.model = 2);
    let mut scene = drawn(two(-30.0, Far::Tailstock, vec![pocket("a", 0, 1.0), second(), to("t", 90.0), lathe("turned", |_| ()), hole_of(1.0)]), 24.0, 30.0);
    let asked = |p: &Project| p.steps.iter().map(|step| wanted_by(p, step)).collect::<Vec<_>>();
    assert_eq!(asked(&scene.p), [vec![], vec![2], vec![], vec![1, 2], vec![2, 1]]);
    assert_eq!(wanted(&scene.p), [2, 1]);
    let none = |p: &Project, at: usize| at_hand_key(p, &p.steps[at], &Parts::none());
    assert_eq!((none(&scene.p, 0), none(&scene.p, 2)), (None, None));
    assert_ne!(none(&scene.p, 4), at_hand_key(&scene.p, &scene.p.steps[4], &scene.parts));
    scene.p.steps[1].suppressed = true;
    assert_eq!(asked(&scene.p), [vec![], vec![2], vec![], vec![1], vec![1]]);
}

/// Through the list: what was said by the box is not kept once the part comes, nor what
/// was said of the part where it lay.
#[test]
fn a_step_below_is_built_again_once_the_part_comes_and_when_it_moves() {
    let part = turned(&[[0.0, 5.0], [5.0, 5.0]], 48);
    let scene = |low: f64| {
        let scene = with_askew(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR), &part, -30.0, low);
        let mut scene = holed_at(scene.steps(vec![far_off("turned", 1, 2.0), hole_of(13.0)]), [27.0, 7.0]);
        scene.p.tools.push(twist_drill());
        scene
    };
    let mut cache = Cache::default();
    let mut said = |scene: &Scene, parts: &Parts| {
        let t = timeline_given(&scene.p, &mut cache, None, parts).unwrap();
        let part = t.steps[1].part.clone().unwrap();
        part.as_ref().as_ref().unwrap().warnings.iter().filter(|line| line.contains("drives the bar")).cloned().collect::<Vec<_>>()
    };
    let near = scene(20.0);
    let by_the_box = said(&near, &Parts::none());
    assert_eq!(by_the_box.len(), 1);
    assert_ne!(by_the_box, [cuts("into", "turned", "2").replace("35 mm", "25 mm")]);
    assert_eq!(said(&near, &near.parts), [cuts("into", "turned", "2").replace("35 mm", "25 mm")]);
    let far = scene(26.0);
    assert_eq!(said(&far, &far.parts), [""; 0]);
    assert_eq!(said(&near, &near.parts), [cuts("into", "turned", "2").replace("35 mm", "25 mm")]);
}

#[test]
fn a_step_below_a_part_set_straight_is_the_same_file_twice() {
    let scene = holed_at(two(-30.0, Far::Tailstock, vec![far_off("turned", 1, 2.0), hole_of(13.0)]), [37.0, 7.0]);
    assert_eq!(whole(&scene, "x"), whole(&scene, "x"));
}

/// A facing whose start is read off the list is simulated with the parts at hand as well.
#[test]
fn a_facing_that_takes_its_start_from_the_list_knows_the_parts() {
    let scene = drawn(two(-30.0, Far::Tailstock, vec![far_off("turned", 1, 2.0), step("x", vec![0], facing(true))]), 46.0, 53.0);
    let preview = preview_standing(&scene.p, "x", Part::Pocket, Some(0.0), &scene.parts).unwrap();
    assert!(preview.built.warnings.contains(&cuts("past", "turned", "2")), "{:?}", preview.built.warnings);
}

/// Where the part tapers thinner than the neck, the neck begins inside it.
#[test]
fn a_neck_inside_a_pointed_end_begins_where_it_is_cut() {
    let part = turned(&[[0.0, 5.0], [10.0, 5.0], [20.0, 0.0]], 48);
    for turn in [0.0, -30.0] {
        let of_hole = |x: f64| {
            let scene = with_askew(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR), &part, turn, 20.0).steps(vec![far_off("turned", 1, 2.0), hole_of(13.0)]);
            let mut scene = holed_at(scene, [x, 7.0]);
            scene.p.tools.push(twist_drill());
            of_necks(&scene)
        };
        assert_eq!(of_hole(36.7), [cuts("into", "turned", "2").replace("35 mm", "38 mm")], "{turn}");
        assert_eq!(of_hole(36.3), [""; 0], "{turn}");
    }
}
