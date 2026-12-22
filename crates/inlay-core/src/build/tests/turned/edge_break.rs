//! What stands beside a break into an edge's cut (`docs/design/setups-plan.md`,
//! slice 5c, `between::broken`): all of it is said on the part, the web over
//! the narrower section of a stepped hole and a round hole's own wall alike,
//! and no step is told of it.

use super::super::tied_drill_chamfer::tied_drilling;
use super::edge_web::{board, drilled, left, milled, on_front, pentagon, pocket, run, shown, stops, told_nothing, FRONT, TO_PLATE};
use super::through_a_list::{turn, OFF, WHOLE};
use crate::geom::fixtures::{circle, rect};
use crate::project::{DesignRegion, Project, Step};
use crate::timeline::Timeline;
use crate::turn::Axis;

/// The steps on the front edge, then a pocket `depth` deep over the hole
/// from above, or from underneath.
fn then_a_pocket(p: &mut Project, holes: Vec<Step>, under: bool, depth: f64) {
    p.steps = on_front(holes);
    p.steps.extend(under.then(|| turn("over", Axis::X, 180)));
    p.steps.push(pocket("face", depth));
}

/// One place is said beside the opening, all that stands there, from `least`
/// to `most` within a cell, and no step is told of it.
fn it_is_said(t: &Timeline, under: bool, [least, most]: [f64; 2], why: &str) {
    let web = left(t);
    let why = format!("{why}: {web:?}");
    let near = |a: f64, b: f64| (a - b).abs() < 0.05;
    assert!(web.places == 1 && near(web.thinnest.unwrap(), least) && near(web.thickest, most), "{why}");
    assert_eq!((web.said_to, web.thickest_said_to, web.perhaps_cut_through), (Some(0.05), Some(0.05), least < 0.06), "{why}");
    assert!(web.last_cut.is_none() && web.between == [2, if under { 4 } else { 3 }], "{why}");
    let place = &web.largest[0];
    assert!(place.broken_into_beside && place.last_cut.is_none() && place.between == web.between, "{why}");
    assert_eq!((place.thinnest, place.thickest, Some(place.at), place.thickest_at), (web.thinnest, web.thickest, web.thinnest_at, Some(web.at)), "{why}");
    told_nothing(t);
    assert!((f64::from(shown(t).unwrap()) - web.thickest).abs() < 1e-3, "{why}");
    let json = serde_json::to_value(place).unwrap();
    assert_eq!(json["brokenIntoBeside"], true);
    assert!(json["thickestAt"].is_array() && json["thickestSaidTo"].is_number() && json["lastCut"].is_null());
}

/// A flat hole from the front edge with a step in it: its roof 4.6 from the
/// face over the first 3.5 mm and 5.4 over the rest, up to the plate. The
/// pocket 5 deep breaks into the first and leaves 0.4 over the second.
fn milled_in_steps(size: [f64; 3], under: bool) {
    // The hole's height on the edge's page, from the face the pocket is cut
    // from.
    let hole = |roof: f64| if under { rect(17.0, roof, 30.0, 10.0) } else { rect(17.0, size[2] - 10.0, 30.0, size[2] - roof) };
    let mut p = board(size, pentagon(), &[hole(5.4), hole(4.6)], &[]);
    then_a_pocket(&mut p, vec![milled("narrow", FRONT, TO_PLATE), milled("wide", FRONT + 1, 3.5)], under, 5.0);
    let t = run(&p);
    it_is_said(&t, under, [0.4, 0.4], &format!("{size:?} {under}"));
    // Over the narrower section, from where the wider one ends.
    let web = left(&t);
    assert!(web.at[1] > 3.45 && web.at[1] < 6.05 && web.area > 12.0, "{web:?}");
    assert!(size != WHOLE || web.thinnest == Some(0.4));
}

#[test]
fn a_web_over_the_narrower_section_of_a_milled_hole_is_said_beside_the_break_from_above() {
    milled_in_steps(WHOLE, false);
    milled_in_steps(OFF, false);
}

#[test]
fn a_web_over_the_narrower_section_of_a_milled_hole_is_said_beside_the_break_from_underneath() {
    milled_in_steps(WHOLE, true);
    milled_in_steps(OFF, true);
}

/// A round hole 5 across, and one 6 across down the same axis, 8.4 from the
/// face, its tip 4.5 in: a cone between the two walls. The pocket 5.5 deep
/// breaks into the wider one and leaves 0.4 over the narrower. The place holds
/// that web and the walls either side of the break, up to it: its least is the
/// first cube of the wall, and the 0.4 is no figure of its own.
fn drilled_in_steps(size: [f64; 3], under: bool) {
    let hole = |r: f64| circle(23.5, if under { 8.4 } else { size[2] - 8.4 }, r, 64);
    let mut p = board(size, pentagon(), &[hole(2.5), hole(3.0)], &[]);
    let wide = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == FRONT + 1).unwrap();
    wide.feature.as_mut().unwrap().hole.as_mut().unwrap().diameter = 6.0;
    let five = p.tools.iter().find(|t| t.id == "t-drill5").unwrap().clone();
    p.tools.push(crate::tools::Tool { id: "t-drill6".into(), diameter: 6.0, name: "Ø6 Drill".into(), ..five });
    let mut wide = tied_drilling("wide", vec![FRONT + 1], "t-drill6");
    wide.from_model.as_mut().unwrap().depths.insert(FRONT + 1, 4.5);
    then_a_pocket(&mut p, vec![drilled("narrow", FRONT, TO_PLATE), wide], under, 5.5);
    let t = run(&p);
    it_is_said(&t, under, [0.05, 2.85], &format!("{size:?} {under}"));
    let web = left(&t);
    assert!(web.thinnest_at.unwrap()[1] < 3.6 && web.at[1] > 3.6 && web.area > 14.0, "{web:?}");
}

#[test]
fn a_web_over_the_narrower_of_two_drills_is_said_beside_the_break_from_above() {
    drilled_in_steps(WHOLE, false);
    drilled_in_steps(OFF, false);
}

#[test]
fn a_web_over_the_narrower_of_two_drills_is_said_beside_the_break_from_underneath() {
    drilled_in_steps(WHOLE, true);
    drilled_in_steps(OFF, true);
}

/// The hole's roof on the edge's page slopes from 4.4 from the face to 5.5
/// over 8 mm, and is level from there: a pocket 5 deep breaks in at the
/// shallow end, and the 0.5 over the level end is said as the thickest, there.
fn sloped_then_level(size: [f64; 3], under: bool) {
    let up = |deep: f64| if under { deep } else { size[2] - deep };
    let mut hole = vec![[16.0, up(10.0)], [32.0, up(10.0)], [32.0, up(5.5)], [24.0, up(5.5)], [16.0, up(4.4)]];
    if under {
        hole.reverse();
    }
    let mut p = board(size, vec![[17.5, 6.0], [18.0, 1.5], [28.5, 1.0], [29.0, 6.0]], &[hole], &[]);
    then_a_pocket(&mut p, vec![milled("mill", FRONT, TO_PLATE)], under, 5.0);
    let t = run(&p);
    it_is_said(&t, under, [0.05, 0.5], &format!("{size:?} {under}"));
    let web = left(&t);
    assert!(web.at[0] > 24.0 && web.thinnest_at.unwrap()[0] < 22.0, "{web:?}");
    assert!(size != WHOLE || web.thickest == 0.5, "{web:?}");
}

#[test]
fn what_stands_over_the_level_end_of_a_sloped_roof_is_said_beside_the_break_from_above() {
    sloped_then_level(WHOLE, false);
    sloped_then_level(OFF, false);
}

#[test]
fn what_stands_over_the_level_end_of_a_sloped_roof_is_said_beside_the_break_from_underneath() {
    sloped_then_level(WHOLE, true);
    sloped_then_level(OFF, true);
}

/// Two side pockets from the front edge that overlap, side by side, the roof
/// of one `step` lower than the other's: the first's end goes down to it by
/// the round corner the bit leaves. A pocket over both, 0.1 into the higher
/// one, leaves a web over the lower: it is said with what stands over the
/// corner, the least from its first cube, the thickest over the lower's roof.
#[test]
fn a_web_past_the_round_corner_a_bit_leaves_at_a_step_is_said() {
    for step in [0.3, 0.5, 0.8] {
        let hole = |x: f64, roof: f64| rect(x, 16.0 - 10.0, x + 7.0, 16.0 - roof);
        let mut p = board(WHOLE, pentagon(), &[hole(17.0, 4.9), hole(22.4, 4.9 + step)], &[]);
        then_a_pocket(&mut p, vec![milled("high", FRONT, TO_PLATE), milled("low", FRONT + 1, TO_PLATE)], false, 5.0);
        let t = run(&p);
        let web = left(&t);
        assert!(web.largest[0].broken_into_beside && web.at[0] > 23.4 && web.thinnest_at.unwrap()[0] < web.at[0], "{step}: {web:?}");
        assert_eq!((web.thinnest, web.places, web.perhaps_cut_through), (Some(0.05), 1, true), "{step}: {web:?}");
        // A cube more in the notch between two corners.
        assert!(web.thickest > step - 0.1 - 1e-9 && web.thickest < step + 0.01, "{step}: {web:?}");
        told_nothing(&t);
    }
}

/// Under a flat hole's level roof, 5.4 from the face, a pocket that breaks in
/// by 0.02 and beside it one 0.05 shallower, a cell: the web of 0.03 it leaves
/// is said, perhaps cut through. Its step is not told: the place stands beside
/// a break, whichever step made it.
#[test]
fn a_web_under_a_floor_a_cell_shallower_than_the_one_that_broke_in_is_said() {
    let mut p = board(WHOLE, vec![[18.0, 6.0], [18.5, 1.0], [23.5, 0.5], [23.5, 6.0]], &[rect(17.0, 6.0, 30.0, 10.6)], &[]);
    let regions = &mut p.design.as_mut().unwrap().regions;
    regions.push(DesignRegion { id: 1, outer: vec![[23.5, 6.0], [23.5, 0.5], [28.0, 1.5], [29.0, 6.0]], ..regions[0].clone() });
    p.steps = on_front(vec![milled("mill", FRONT, TO_PLATE)]);
    p.steps.extend([pocket("breaks", 5.42), Step { region_ids: vec![1], ..pocket("leaves", 5.37) }]);
    let t = run(&p);
    let web = left(&t);
    assert_eq!((web.places, web.thinnest, web.perhaps_cut_through), (1, Some(0.03), true), "{web:?}");
    assert!(web.largest[0].broken_into_beside && web.at[0] > 23.4, "{web:?}");
    assert!(web.last_cut.is_none());
    told_nothing(&t);
}

/// One pocket over two flat holes from the front edge, a wall between them: it
/// breaks into the first, 4.6 from the face, and leaves 0.4 over the second.
/// Its step is told of the second alone; what the round corners of the bit
/// leave beside the break is said on the part.
#[test]
fn a_step_that_breaks_into_one_hole_is_still_told_of_its_web_over_another() {
    let hole = |x: f64, roof: f64| rect(x, 16.0 - 10.0, x + 6.0, 16.0 - roof);
    let mut p = board(WHOLE, vec![[15.0, 6.0], [15.5, 1.0], [31.5, 0.5], [32.0, 6.0]], &[hole(16.0, 4.6), hole(25.0, 5.4)], &[]);
    then_a_pocket(&mut p, vec![milled("first", FRONT, TO_PLATE), milled("second", FRONT + 1, TO_PLATE)], false, 5.0);
    let t = run(&p);
    let web = left(&t);
    let (beside, over): (Vec<_>, Vec<_>) = web.largest.iter().partition(|p| p.broken_into_beside);
    assert!(over.len() == 1 && over[0].at[0] > 25.0 && over[0].last_cut.is_some(), "{web:?}");
    assert!(!beside.is_empty() && beside.iter().all(|p| p.at[0] < 22.1 && p.last_cut.is_none()), "{web:?}");
    assert_eq!(stops(&t, "face"), ["Stops 0.4 mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of 5.4 mm meets it."]);
    let short = t.steps.last().unwrap().short_of.as_ref().unwrap();
    assert_eq!((short.places, short.short_by, short.at), (1, 0.4, over[0].at));
}

/// The hole 5 across broken into above its axis: its wall either side of the
/// break is said, from its first cube, 0.05, up. Ending at the plate its tip's
/// cone joins the two sides in one place against the plate; going on into the
/// plate, they are two.
#[test]
fn a_round_hole_s_wall_is_said_beside_the_break() {
    for (depth, said) in [(5.95, [(1, 2.4, 15.98), (2, 2.1, 18.05)]), (6.5, [(1, 1.85, 8.43), (2, 1.55, 8.07)])] {
        for (deep, (places, most, area)) in [TO_PLATE, 12.0].into_iter().zip(said) {
            let mut p = board(WHOLE, vec![[17.0, 6.0], [18.0, 1.5], [29.0, 1.0], [30.0, 6.0]], &[circle(23.5, 16.0 - 8.4, 2.5, 64)], &[]);
            then_a_pocket(&mut p, vec![drilled("drill", FRONT, deep)], false, depth);
            let t = run(&p);
            let web = left(&t);
            assert_eq!((web.places, web.thinnest, web.thickest, web.area), (places, Some(0.05), most, area), "{web:?}");
            assert_eq!((web.said_to, web.thickest_said_to), (Some(0.05), Some(0.05)), "{web:?}");
            assert!(web.last_cut.is_none() && web.largest.iter().all(|p| p.broken_into_beside && p.perhaps_cut_through && p.last_cut.is_none()), "{web:?}");
            told_nothing(&t);
        }
    }
}
