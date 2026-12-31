//! The list of a part's grooves: what is picked from it is what the step cuts, however the part lies.

use std::rc::Rc;

use super::*;
use crate::build::listed::{listed, Listed};
use crate::parts::Parts;
use crate::project::{PlacedModel, Up};

/// A part of a file on the axis of a bar, its low end at [`LOW`], as `change` places it: with a step
/// on the grooves `picked` of it.
fn placed(part: &[Triangle], change: impl Fn(&mut PlacedModel), picked: Vec<[f64; 3]>) -> Scene {
    let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 18.0]).with(part, LOW, [0.0; 2]);
    scene.p.tools.extend(mills());
    let model = &mut scene.p.design.as_mut().unwrap().models[0];
    change(model);
    *model = crate::parts::sized(part, model);
    // The last of a made part's triangles begins on its axis.
    let axis = model.place(part)[part.len() - 1][0];
    (model.at[1], model.lift) = (model.at[1] + 9.0 - axis[1], model.lift + 9.0 - axis[2]);
    let model = Rc::new(crate::parts::placed(part, model));
    scene.parts.insert(1, model);
    scene.steps(vec![grooves("x", picked, &["ball 1"])])
}

fn list(scene: &Scene, part: &[Triangle]) -> Listed {
    listed(&scene.p, 1, part).unwrap()
}

fn picked(scene: &Scene, picked: Vec<[f64; 3]>) -> Result<Built, Vec<String>> {
    let steps = vec![grooves("x", picked, &["ball 1"])];
    file_of(&Scene { p: scene.p.clone(), parts: scene.parts.clone() }.steps(steps))
}

/// The groove, counted from 1, of the triangle whose middle is the nearest to a point of the file.
fn under(part: &[Triangle], of: &[u16], at: [f64; 3]) -> u16 {
    let off = |t: &Triangle| (0..3).map(|k| ((t[0][k] + t[1][k] + t[2][k]) / 3.0 - at[k]).powi(2)).sum::<f64>();
    // Where a made part closes round it has triangles of no width, which are of none.
    part.iter().zip(of).filter(|(t, _)| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).min_by(|(a, _), (b, _)| off(a).total_cmp(&off(b))).map(|(_, of)| *of).unwrap()
}

/// Every way a part is placed, and what a list from it picks: the file is the one of the points
/// taken from the part itself, and each point lies on the floor of its own groove.
fn is_picked(lead: f64) {
    let sizes = [1.0, 1.5];
    let ways: [(&str, usize, fn(&mut PlacedModel)); 7] = [
        ("as it is", 0, |_| ()),
        ("a quarter about X", 0, |model| model.up = Up::PlusY),
        ("tilted about X", 0, |model| model.tilt = Some([33.0, 0.0])),
        ("end for end", 0, |model| model.turn = 180.0),
        ("end for end and a quarter", 0, |model| (model.up, model.turn) = (Up::MinusY, 180.0)),
        ("along the bar", 0, |model| model.at[0] += 21.3),
        ("larger", 1, |model| (model.scale, model.up) = (1.5, Up::PlusY)),
    ];
    for (name, size, change) in ways {
        // The core is handed a part at the size it is placed at.
        let part: Vec<Triangle> = wound(Section::Ball(1.0), 0.4, lead).iter().map(|t| t.map(|p| p.map(|v| v * sizes[size]))).collect();
        let scene = placed(&part, change, middles(&part));
        let list = list(&scene, &part);
        assert_eq!((list.grooves.iter().map(|groove| groove.alike).collect::<Vec<_>>(), list.of.len()), (vec![0, 0], part.len()), "{name}");
        for (i, groove) in list.grooves.iter().enumerate() {
            assert_eq!(usize::from(under(&part, &list.of, groove.at)), i + 1, "{name}");
            assert!((groove.at[1].hypot(groove.at[2]) - 4.6 * sizes[size]).abs() < 0.01 && (groove.at[0] - 5.0 * sizes[size]).abs() < 0.13, "{name}: {:?}", groove.at);
            assert!(groove.from.abs() < 1e-6 && (groove.to - 10.0 * sizes[size]).abs() < 1e-6, "{name}: {groove:?}");
        }
        let at: Vec<[f64; 3]> = list.grooves.iter().rev().map(|groove| groove.at).collect();
        assert_eq!(picked(&scene, at).unwrap().gcode, file_of(&scene).unwrap().gcode, "{name}");
    }
}

#[test]
fn what_is_picked_from_the_list_of_a_right_hand_part_is_cut() {
    is_picked(20.0);
}

#[test]
fn what_is_picked_from_the_list_of_a_left_hand_part_is_cut() {
    is_picked(-20.0);
}

#[test]
fn what_is_picked_from_the_list_of_a_straight_part_is_cut() {
    is_picked(f64::INFINITY);
}

/// Straight grooves of upright walls, each so deep, evenly round a bar.
fn deep(depths: &[f64]) -> Vec<Triangle> {
    let (step, half) = (TAU / depths.len() as f64, 0.25);
    let round: Vec<Stretch> = (0..depths.len()).flat_map(|k| { let at = k as f64 * step; [(at - half, at + half, 20), (at + half, at + step - half, 40)] }).collect();
    bar(SHORT, &round, |_| 0.0, |_, a| { let k = (a / step).round(); if (a - k * step).abs() < half { R - depths[k as usize % depths.len()] } else { R } })
}

/// The first is like either of the others, which are not like one another: whichever are picked of
/// one number, and in whatever order, the step takes them.
#[test]
fn all_of_one_number_are_alike() {
    for depths in [&[0.54, 0.5, 0.58][..], &[0.5, 0.54, 0.58], &[0.5, 0.9, 0.5, 0.9]] {
        let part = deep(depths);
        let scene = placed(&part, |_| (), Vec::new());
        let all = list(&scene, &part).grooves;
        assert_eq!((all.len(), all.iter().map(|groove| groove.alike).max()), (depths.len(), Some(1)), "{all:?}");
        for (a, b) in all.iter().flat_map(|a| all.iter().map(move |b| (a, b))) {
            match picked(&scene, vec![a.at, b.at]) {
                Err(why) if a.alike == b.alike => panic!("{why:?}"),
                Ok(_) => assert!(a.alike == b.alike || (a.depth - b.depth).abs() <= 0.05),
                Err(why) => assert!(why[0].starts_with("The picked grooves are not alike"), "{why:?}"),
            }
        }
    }
}

/// Five V's that nearly meet at the land: on its floor a point of one is nearer to the middle of the
/// next than half of that one's width.
#[test]
fn deep_grooves_side_by_side_are_told_apart() {
    let part = bar(LONG, ROUND, |_| 0.0, |_, a| cut(Section::V, 2.9, R, from_nearest(5, a) * R));
    let scene = placed(&part, |model| model.up = Up::PlusY, Vec::new());
    let found = grooves_of(&part).unwrap().grooves;
    let first = found.iter().map(|groove| groove.middle[0][1]).map(|angle| [5.0, 2.1 * angle.cos(), 2.1 * angle.sin()]);
    assert!(first.enumerate().any(|(i, floor)| found.iter().position(|groove| groove.holds(floor)) != Some(i)));
    let list = list(&scene, &part);
    assert_eq!(list.grooves.len(), 5);
    for (i, groove) in list.grooves.iter().enumerate() {
        assert_eq!(found.iter().position(|other| other.holds(groove.at)), Some(i));
    }
}

/// A short groove beside the waist of a wide one, nearer to its middle than half of its width
/// elsewhere: a step would take the wide one for it.
#[test]
fn a_groove_that_another_holds_is_not_listed_as_one() {
    let along: &[Stretch] = &[(0.0, 4.0, 20), (4.0, 4.2, 2), (4.2, 5.8, 16), (5.8, 6.0, 2), (6.0, 10.0, 20)];
    let round: &[Stretch] = &[(-0.34, -0.06, 14), (-0.06, 0.06, 6), (0.06, 0.13, 4), (0.13, 0.19, 4), (0.19, 0.34, 8), (0.34, TAU - 0.34, 250)];
    let part = bar(along, round, |_| 0.0, |x, a| {
        let (waist, beside) = ((4.0..6.0).contains(&x), (4.2..5.8).contains(&x) && (0.13..0.19).contains(&a));
        if a.abs() < if waist { 0.06 } else { 0.34 } || beside { R - 0.8 } else { R }
    });
    let found = grooves_of(&part).unwrap();
    assert_eq!(found.grooves.len(), 2);
    let list = list(&placed(&part, |_| (), Vec::new()), &part);
    assert_eq!((list.grooves.len(), list.grooves[0].to), (1, 10.0));
    assert_eq!(list.cannot.iter().map(|cannot| cannot.why.as_str()).collect::<Vec<_>>(), ["The groove from 4.2 to 5.8 mm is not cut: it lies within another."]);
    assert_eq!(list.of, found.of.iter().map(|of| of % 2).collect::<Vec<_>>());
}

/// From wall to wall, counted from the part's low end as it lies.
#[test]
fn a_closed_groove_says_where_it_lies() {
    let along: &[Stretch] = &[(0.0, 4.0, 20), (4.0, 15.0, 100), (15.0, 20.0, 25)];
    let part = slot(2.0, 1.0, 60.0, |x| (4.0..15.0).contains(&x), along);
    for (turn, from) in [(0.0, 4.0), (180.0, 5.0)] {
        let list = list(&placed(&part, |model| model.turn = turn, Vec::new()), &part);
        assert_eq!(list.grooves.len(), 1);
        assert!((list.grooves[0].from - from).abs() < 1e-6 && (list.grooves[0].to - from - 11.0).abs() < 1e-6, "{:?}", list.grooves);
    }
}

/// Two hands that cross are said, their places counted alike in the numbers and in the words.
#[test]
fn what_is_no_groove_is_said() {
    let across = |x: f64, a: f64, way: f64| cut(Section::Ball(1.0), 0.4, R, from_nearest(1, a - way * (x - 5.0) * TAU / 30.0) * R / slant(30.0, R));
    let part = bar(SHORT, ROUND, |_| 0.0, |x, a| across(x, a, 1.0).min(across(x, a, -1.0)));
    let crossed = list(&placed(&part, |_| (), Vec::new()), &part);
    assert_eq!(crossed.grooves, []);
    assert_eq!(crossed.cannot.len(), 1);
    assert!(crossed.cannot[0].from.abs() < 1e-6 && (crossed.cannot[0].to - 10.0).abs() < 1e-6);
    assert!(crossed.cannot[0].why.starts_with("The hollow from 0.0 to 10.0 mm is not cut:"), "{}", crossed.cannot[0].why);

    let round = bar(SHORT, ROUND, |_| 0.0, |_, _| R);
    let none = list(&placed(&round, |_| (), Vec::new()), &round);
    assert_eq!(none, Listed { grooves: Vec::new(), of: vec![0; round.len()], cannot: Vec::new(), threads: Vec::new() });
}

/// What the step says of the part, in the step's words.
#[test]
fn a_part_the_step_would_not_have_is_refused() {
    let part = wound(Section::Ball(1.0), 0.4, 20.0);
    let scene = placed(&part, |_| (), middles(&part));
    let refused = |part: &[Triangle], change: &dyn Fn(&mut Scene)| {
        let mut scene = Scene { p: scene.p.clone(), parts: scene.parts.clone() };
        change(&mut scene);
        let why = listed(&scene.p, 1, part).unwrap_err();
        let models = &scene.p.design.as_ref().unwrap().models;
        scene.parts = models.iter().fold(Parts::none(), |parts, model| parts.with(1, Rc::new(crate::parts::placed(part, model))));
        assert_eq!(file_of(&scene).unwrap_err(), [why.clone()]);
        why
    };
    let gaps = refused(&[&part[..3000], &part[3001..]].concat(), &|_| ());
    assert!(gaps.starts_with("The surface of \"part1.step\" has gaps "), "{gaps}");
    let off = refused(&part, &|scene| scene.p.design.as_mut().unwrap().models[0].lift += 0.5);
    assert!(off.starts_with("Place the part on the axis"), "{off}");
    refused(&part, &|scene| scene.p.base.held = Default::default());
    refused(&part, &|scene| scene.p.design.as_mut().unwrap().models.clear());
    refused(&part, &|scene| scene.p.design.as_mut().unwrap().models[0].size[0] += 1.0);
    refused(&[], &|_| ());
}

/// A point is a groove's within half its width of the groove's own: the page takes it for gone
/// further off, and so does the step. End for end the groove's own point stays where it is.
#[test]
fn a_point_too_far_from_the_middle_of_a_groove_picks_none() {
    let part = wound(Section::Ball(1.0), 0.4, 20.0);
    let scene = placed(&part, |_| (), Vec::new());
    let groove = list(&scene, &part).grooves.remove(0);
    let moved = |by: f64| picked(&scene, vec![[groove.at[0] + by, groove.at[1], groove.at[2]]]);
    assert!(moved(0.45 * groove.width).is_ok());
    assert!(moved(0.55 * groove.width).unwrap_err()[0].contains("is not where it was when it was picked"));

    let turned = list(&placed(&part, |model| model.turn = 180.0, Vec::new()), &part);
    let off = turned.grooves.iter().map(|other| (0..3).map(|k| (other.at[k] - groove.at[k]).powi(2)).sum::<f64>().sqrt()).fold(f64::INFINITY, f64::min);
    assert!(off < 0.03, "{off}");
}
