//! What a list says of a bar cut through and of a neck thinner than it was asked for,
//! by the stock as each step leaves it. On cells of 0.1 mm step by step, and through
//! the list on the cells it is given.

use super::lathe_roughed::{mill_of, BAR, LOW, R};
use super::part_off_cut::list;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::gcode::Segment;
use crate::lathe::tests::shapes::{test_part, turned};
use crate::sim::{ProblemKind, SimProblem};
use crate::timeline::cut_through::tests::on_cells;
use crate::timeline::{timeline_given, Cache};

const AS_BUILT: &dyn Fn(&str, &mut Vec<Segment>) = &|_, _| ();

fn kinds(problems: &[SimProblem]) -> Vec<ProblemKind> {
    problems.iter().map(|p| p.kind).collect()
}

/// The profile, the flat and the parting off say nothing.
fn says_nothing(far: Far, neck: f64, cell: f64) {
    let (scene, ..) = list(far, neck);
    for (id, problems) in on_cells(&scene.p, &scene.parts, cell, AS_BUILT).1 {
        assert_eq!(problems, [], "{id} on {cell}");
    }
}

#[test]
fn a_list_with_a_neck_says_nothing_on_cells_of_a_tenth() {
    says_nothing(Far::Free, 2.0, 0.1);
}

#[test]
fn a_list_cut_right_through_says_nothing_on_cells_of_a_tenth() {
    says_nothing(Far::Tailstock, 0.0, 0.1);
}

#[test]
fn a_list_says_nothing_on_coarse_cells() {
    says_nothing(Far::Tailstock, 0.0, 0.23);
    says_nothing(Far::Free, 2.0, 0.23);
}

/// Through the list on the cells it is given, 0.05 mm, with the whole of it built anew
/// where the profile above the parting off is changed.
#[test]
fn a_neck_thicker_than_the_stem_is_refused_and_so_is_one_kept_from_before() {
    let part = turned(&[[0.0, 5.0], [16.0, 5.0]], 48);
    let mut scene = Scene::bar_of(BarShape::Round, Far::Free, [38.0, 14.0]).with(&part, LOW, [0.0; 2]);
    let steps = |neck: f64| vec![lathe("turned", |_| ()), part_off("x", |task| task.neck = neck)];
    scene.p.steps = steps(6.0);
    scene.p.steps[0].suppressed = true;
    let mut cache = Cache::default();
    let went = |p: &Project, cache: &mut Cache| {
        let t = timeline_given(p, cache, None, &scene.parts).unwrap();
        (t.steps[1].errors.clone(), t.steps.iter().map(|went| kinds(&went.problems)).collect::<Vec<_>>())
    };
    assert_eq!(went(&scene.p, &mut cache), (vec![], vec![vec![], vec![]]));
    // The stem of a part 10 across is 5.
    scene.p.steps = steps(6.0);
    let says = "A neck of 6 mm cannot be left: \"turned\" above turns the bar down to 5 mm beside the part's low end. Leave a neck of 5 mm or less.";
    assert_eq!(went(&scene.p, &mut cache).0, [says]);
    assert_eq!(scene.why("x"), [says]);
    scene.p.steps = steps(5.0);
    assert_eq!(scene.why("x"), super::turning_tasks::NOTHING);
    // Suppressed it took nothing.
    scene.p.steps = steps(6.0);
    scene.p.steps[0].suppressed = true;
    assert_eq!(scene.why("x"), super::turning_tasks::NOTHING);
}

/// The mill lower than the file says over a stretch along the bar.
fn lower(segments: &mut [Segment], by: f64, [from, to]: [f64; 2]) {
    for s in segments.iter_mut().filter(|s| !s.rapid && s.from[0] > from && s.from[0] < to && s.to[0] > from && s.to[0] < to) {
        // The file's heights count from the bar's top, 7 from the axis.
        for z in [&mut s.from[2], &mut s.to[2]] {
            *z = if *z < -5.0 { *z - by } else { *z };
        }
    }
}

/// `list` with its far end parted off below the profile.
fn with_a_far_end(mut scene: Scene) -> Scene {
    scene.p.steps.insert(1, super::part_off_far::far_off("far", 1, 2.0));
    scene.p.validate().unwrap();
    scene
}

/// A neck a little thinner than was asked is said with both numbers, of the parting off
/// by the chuck and of one at the far end; one as thick as asked, and thicker, is not.
#[test]
fn a_neck_thinner_than_asked_is_said() {
    let (scene, ..) = list(Far::Tailstock, 2.0);
    for by in [0.05, 0.004, -0.2] {
        let (_, went) = on_cells(&scene.p, &scene.parts, 0.1, &|id, segments| if id == "x" { lower(segments, by, [0.0, LOW]) });
        assert_eq!((kinds(&went[0].1), kinds(&went[1].1)), (vec![], vec![]));
        let said: Vec<&str> = went[2].1.iter().filter(|p| p.kind != ProblemKind::Rapid).map(|p| p.message.as_str()).collect();
        if by == 0.05 {
            assert!(said.len() == 1 && said[0].starts_with("the neck is 1.90 mm thick 1") && said[0].ends_with(" mm from the jaws' tips, thinner than the 2 mm asked for"), "{said:?}");
            assert_eq!(kinds(&went[2].1), [ProblemKind::ThinNeck]);
        } else {
            assert!(said.is_empty(), "{by}: {said:?}");
        }
    }
    // At the far end, 24 along the part.
    let scene = with_a_far_end(scene);
    let (_, went) = on_cells(&scene.p, &scene.parts, 0.1, &|id, segments| if id == "far" { lower(segments, 0.15, [LOW + 24.2, 48.0]) });
    assert!(went[1].1.len() == 1 && went[1].1[0].message.starts_with("the neck is 1.70 mm thick 4"), "{:?}", went[1].1);
    assert_eq!([0, 2, 3].map(|at| kinds(&went[at].1)), [vec![], vec![], vec![]]);
}

/// A step below that cuts into a neck left above says whose it is.
#[test]
fn a_flat_cut_into_a_neck_left_above_is_said() {
    let scene = with_a_far_end(list(Far::Tailstock, 2.0).0);
    let (_, went) = on_cells(&scene.p, &scene.parts, 0.1, &|id, segments| {
        if id == "flat" {
            // The same flat 12 further along, over the neck, half a millimetre over the axis.
            segments.iter_mut().for_each(|s| [&mut s.from, &mut s.to].into_iter().for_each(|p| (p[0], p[2]) = (p[0] + 12.0, if s.rapid { p[2] } else { p[2] - 3.0 })));
        }
    });
    let said: Vec<&str> = went[2].1.iter().filter(|p| p.kind == ProblemKind::ThinNeck).map(|p| p.message.as_str()).collect();
    assert!(said.len() == 1 && said[0].starts_with("the neck of \"far\" is 1.50 mm thick 4"), "{:?}", went[2].1);
    assert!(kinds(&went[3].1).is_empty(), "{:?}", went[3].1);
}

/// A flat at a slant, deeper and deeper: half the bar left is no bar cut through, a leaf
/// of it beside the axis is, and nothing of it is.
#[test]
fn a_flat_at_a_slant_through_a_turned_bar_is_said() {
    let (scene, ..) = list(Far::Tailstock, 2.0);
    let of = |deeper: f64| {
        let (_, went) = on_cells(&scene.p, &scene.parts, 0.1, &|id, segments| {
            if id == "flat" {
                segments.iter_mut().filter(|s| !s.rapid).for_each(|s| [&mut s.from, &mut s.to].into_iter().for_each(|p| p[2] -= deeper));
                // Wider than the cylinder is, to both sides.
                let beside = |by: f64| segments.iter().cloned().map(move |mut s| {
                    (s.from[1], s.to[1]) = (s.from[1] + by, s.to[1] + by);
                    s
                });
                let wide: Vec<Segment> = beside(1.0).chain(beside(-1.0)).collect();
                segments.extend(wide);
            }
        });
        went[1].1.iter().filter(|p| p.kind == ProblemKind::ToAxis).map(|p| p.message.clone()).collect::<Vec<_>>()
    };
    // The flat is 3.5 over the axis of a cylinder of 5.5.
    for deeper in [0.0, 3.46, 3.6, 8.8] {
        assert_eq!(of(deeper), [""; 0], "{deeper}");
    }
    for deeper in [8.95, 9.1] {
        let said = of(deeper);
        assert!(!said.is_empty() && said[0].ends_with(" mm from the jaws' tips, with material on both sides of it"), "{deeper}: {said:?}");
    }
}

/// Two flats that face each other on a neck turned thin, at quarter angles: each alone
/// leaves enough of it.
#[test]
fn two_flats_that_leave_a_leaf_between_them_are_said_by_the_second() {
    let part = turned(&[[0.0, 5.0], [6.0, 5.0], [6.0, 0.5], [12.0, 0.5], [12.0, 5.0], [20.0, 5.0]], 48);
    let mut scene = Scene::bar_of(BarShape::Round, Far::Free, [44.0, 14.0]).with(&part, LOW, [0.0; 2]);
    let region = &mut scene.p.design.as_mut().unwrap().regions[0];
    (region.outer, region.holes) = (vec![[LOW + 7.0, 4.5], [LOW + 11.0, 4.5], [LOW + 11.0, 9.5], [LOW + 7.0, 9.5]], Vec::new());
    for (left, through) in [(0.04, true), (0.06, false)] {
        let flat = |id: &str| crate::turn::tests::pocket(id, 0, 7.0 - left);
        scene.p.steps = vec![lathe("p", |_| ()), to("t0", 0.0), flat("one"), to("t180", 180.0), flat("two")];
        let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
        assert!(t.steps.iter().all(|went| went.errors.is_empty()), "{:?}", t.steps.iter().map(|went| &went.errors).collect::<Vec<_>>());
        let all: Vec<_> = t.steps.iter().map(|went| kinds(&went.problems)).collect();
        assert_eq!(all, [vec![], vec![], vec![], vec![], if through { vec![ProblemKind::ToAxis] } else { vec![] }], "{left}");
        assert_eq!(t.files[0].problems.len(), usize::from(through));
    }
}

/// A profile goes to the axis past the part's free end. Where it leaves a rest of the
/// bar standing past there, that is cut off, meant or not.
#[test]
fn a_rest_of_the_bar_past_a_free_end_is_cut_off() {
    let part = turned(&[[0.0, 5.0], [16.0, 5.0]], 48);
    let scene = Scene::bar_of(BarShape::Round, Far::Free, [44.0, 14.0]).with(&part, LOW, [0.0; 2]).steps(vec![lathe("x", |_| ())]);
    let past = |short: f64| {
        let keep = |_: &str, segments: &mut Vec<Segment>| segments.retain(|s| s.rapid || s.from[0].max(s.to[0]) < 48.0 - short);
        on_cells(&scene.p, &scene.parts, 0.1, &keep).1.remove(0).1
    };
    assert_eq!(on_cells(&scene.p, &scene.parts, 0.1, AS_BUILT).1[0].1, []);
    let cut_off: Vec<_> = past(6.5).into_iter().filter(|p| p.message.contains("cut through")).collect();
    assert!(cut_off.len() == 1, "{cut_off:?}");
}

/// Of a part turned off the square the axis is meant from the part's own end, and not
/// from that of the box round its box, which is further out: with a mill whose rim is on
/// the axis to the bit, the rim's tip counts.
#[test]
fn the_axis_is_meant_from_the_parts_own_end() {
    // Drawn 31 degrees off its own length, and turned back by as much in the bar.
    let turn = 31f64;
    let (s, c) = turn.to_radians().sin_cos();
    let drawn: Vec<_> = turned(&[[0.0, 3.0], [24.0, 4.0]], 72).iter().map(|t| t.map(|[x, y, z]| [x * c + y * s, y * c - x * s, z])).collect();
    let mut scene = Scene::bar_of(BarShape::Round, Far::Free, [60.0, 14.0]).with(&drawn, LOW, [0.0; 2]).steps(vec![lathe("x", |task| task.clearing_tool_ids = vec!["three".into()])]);
    scene.p.tools.push(mill_of("three", 3.0));
    let placed = &mut scene.p.design.as_mut().unwrap().models[0];
    placed.turn = turn;
    let ends = |placed: &crate::project::PlacedModel, k: usize| {
        let own = crate::parts::placed(&drawn, placed);
        let all = own.triangles().iter().flatten().map(|p| p[k]);
        [all.clone().fold(f64::INFINITY, f64::min), all.fold(f64::NEG_INFINITY, f64::max)]
    };
    let [front, back] = ends(placed, 1);
    placed.at[1] += 7.0 - (front + back) / 2.0;
    let [_, end] = ends(placed, 0);
    let [_, _, high, _] = placed.bounds();
    scene.parts.insert(1, std::rc::Rc::new(crate::parts::placed(&drawn, placed)));
    // The mill goes to the axis with its middle 1.5 past the end: between the two.
    assert!(high > end + 2.0, "{high} {end}");
    let (_, went) = on_cells(&scene.p, &scene.parts, 0.1, AS_BUILT);
    assert_eq!(went[0].1, []);
}

/// Of a list that turns the bar, how far a mill sticks out is asked of the bar as it
/// stands round the axis: a square one by the corners that come round, a flat after the
/// profile by what the profile left. The joined file asks for the most of it.
#[test]
fn the_stick_out_is_asked_of_the_bar_as_it_is_turned() {
    // A collet 8 wide, with a millimetre kept clear under it.
    let wide = |scene: &mut Scene| crate::axis::tests::over_the_bit(&mut scene.p, 8.0, 40.0, 8.0);
    let least = |scene: &Scene| {
        let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
        assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.steps.iter().map(|went| (&went.errors, &went.problems)).collect::<Vec<_>>());
        let steps: Vec<f64> = t.steps.iter().filter_map(|went| went.leasts.iter().map(|l| l.least).reduce(f64::max)).collect();
        (steps, t.files[0].built.as_ref().unwrap().stick_out[0].least.unwrap())
    };
    let part = turned(&[[0.0, 5.0], [16.0, 5.0]], 48);
    for (shape, reaches) in [(BarShape::Round, 6.5), (BarShape::Rectangular, 6.5 * std::f64::consts::SQRT_2)] {
        let mut scene = Scene::bar_of(shape, Far::Free, [28.0, 13.0]).with(&part, LOW - 10.0, [0.0; 2]).steps(vec![to("t", 28.6), lathe("x", |task| task.to = Some(12.0))]);
        wide(&mut scene);
        let (steps, file) = least(&scene);
        // The cylinder of 5 is finished beside the bar as it was, corners and all.
        assert!((steps[0] - (reaches - 5.0 + 1.0)).abs() < 0.06, "{shape:?}: {steps:?}");
        assert!(file >= steps[0] - 1e-3, "{file} {steps:?}");
    }
    let (mut scene, ..) = list(Far::Free, 2.0);
    // So wide a collet does not come to the slot of the parting off beside the jaws.
    scene.p.steps.pop();
    wide(&mut scene);
    let (steps, file) = least(&scene);
    // The flat is 3.5 over the axis on a cylinder of 5.5, in a bar of 7.
    assert!((steps[1] - 3.0).abs() < 0.1, "{steps:?}");
    assert!(file >= steps.iter().copied().fold(0.0, f64::max) - 1e-3, "{file} {steps:?}");
}

/// The slowest cut is said without those next to the axis, by the words and the number
/// alike; where all are next to it the slowest of them is.
#[test]
fn the_slowest_cut_is_not_one_next_to_the_axis() {
    let said = |scene: &Scene| {
        let file = super::lathe_roughed::whole(scene, "x");
        let line = file.notes.iter().find(|note| note.contains(" slowest cut passes ")).unwrap().clone();
        let share: f64 = line.split(" mm/min, ").nth(1).unwrap().split(" %").next().unwrap().parse().unwrap();
        assert!((share / 100.0 - file.slowest.unwrap()).abs() < 0.0006, "{line} {:?}", file.slowest);
        (line, file.slowest.unwrap() * file.program.tools[0].tool.cutting[0].feed)
    };
    let part = turned(&test_part(), 48);
    let free = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, LOW, [0.0; 2]).steps(vec![lathe("x", |_| ())]);
    let (line, speed) = said(&free);
    assert!(line.starts_with("But for those next to the axis, the slowest cut passes "), "{line}");
    // Five turns a minute at the mill's radius, and no slower.
    assert!(speed >= 0.999 * 5.0 * std::f64::consts::TAU * R - 0.1, "{line}");
    // A neck of 4 has no cut so near the axis.
    let neck = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, LOW, [0.0; 2]).steps(vec![part_off("x", |task| task.neck = 4.0)]);
    assert!(said(&neck).0.starts_with("The slowest cut passes "));
}
