//! What stands beside a break into an edge's cut (`docs/design/setups-plan.md`,
//! slice 5c, `between::broken`): over a stepped hole the web over the
//! narrower section is said and told; of a round hole broken into, what is
//! said of the steep strip of its wall.

use super::super::tied_drill_chamfer::tied_drilling;
use super::edge_web::{board, drilled, left, milled, on_front, pentagon, pocket, run, said, shown, stops, told_nothing, FRONT, TO_PLATE};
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

/// The web of 0.4 over the narrower section is said, beside the opening, and
/// the pocket's step is told of it.
fn the_web_is_said(t: &Timeline, size: [f64; 3], under: bool, meets: f64, from_edge: [f64; 2]) {
    let web = left(t);
    let why = format!("{size:?} {under}: {web:?}");
    let (least, at) = (web.thinnest.unwrap(), web.thinnest_at.unwrap());
    assert!((least - 0.4).abs() < if size == WHOLE { 1e-9 } else { 0.05 }, "{why}");
    assert_eq!((web.said_to, web.perhaps_cut_through), (Some(0.05), false), "{why}");
    assert!(at[1] > from_edge[0] && at[1] < from_edge[1], "{why}");
    let place = web.largest.iter().find(|p| p.thinnest == Some(least)).unwrap();
    assert!(place.broken_into_beside && place.between == [2, if under { 4 } else { 3 }], "{why}");
    let last = place.last_cut.as_ref().unwrap();
    assert_eq!((last.step_id.as_str(), last.short_by), ("face", least), "{why}");
    let short = t.steps.last().unwrap().short_of.as_ref().unwrap();
    assert_eq!((short.short_by, short.at, short.meets), (least, at, last.meets), "{why}");
    assert!((short.meets - meets).abs() < 0.05, "{why}");
    if size == WHOLE {
        let said = format!("Stops 0.4 mm, to 0.05 mm, short of the cut from side 2, in {}: a depth of {meets} mm meets it.", if short.places == 1 { "1 place".to_string() } else { format!("{} places", short.places) });
        assert_eq!(stops(t, "face"), [said], "{why}");
    }
    assert!(shown(t).unwrap() >= least as f32 - 1e-3, "{why}");
    assert_eq!(serde_json::to_value(place).unwrap()["brokenIntoBeside"], true);
    assert!(serde_json::to_value(web).unwrap()["thinnestAt"].is_array());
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
    the_web_is_said(&run(&p), size, under, 5.4, [3.45, 6.05]);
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
/// breaks into the wider one and leaves 0.4 over the narrower.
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
    the_web_is_said(&run(&p), size, under, 5.9, [3.6, 6.05]);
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

/// Two side pockets from the front edge that overlap, side by side, the roof
/// of one `step` lower than the other's: the first's end goes down to it by
/// the round corner the bit leaves. A pocket over both, 0.1 into the higher
/// one, leaves its web over the lower: the wall is followed down the corner,
/// not onto the level roof past it. Where the step is higher than the corner
/// is less than 45 degrees steep for, what stands over the rest of the corner
/// is said with it, and is the less.
#[test]
fn a_web_past_the_round_corner_a_bit_leaves_at_a_step_is_said() {
    for (step, least) in [(0.3, 0.2), (0.5, 0.4), (0.8, 0.55)] {
        let hole = |x: f64, roof: f64| rect(x, 16.0 - 10.0, x + 7.0, 16.0 - roof);
        let mut p = board(WHOLE, pentagon(), &[hole(17.0, 4.9), hole(22.4, 4.9 + step)], &[]);
        then_a_pocket(&mut p, vec![milled("high", FRONT, TO_PLATE), milled("low", FRONT + 1, TO_PLATE)], false, 5.0);
        let t = run(&p);
        let web = left(&t);
        assert!(web.largest[0].broken_into_beside && web.thinnest_at.unwrap()[0] > 23.6, "{step}: {web:?}");
        assert_eq!((web.thinnest, web.places), (Some(least), 1), "{step}: {web:?}");
        // A cube more in the notch between two corners.
        assert!(web.thickest > step - 0.1 - 1e-9 && web.thickest < step - 0.04, "{step}: {web:?}");
        let said = format!("Stops {} mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of {} mm meets it.", least, web.largest[0].last_cut.as_ref().unwrap().meets);
        assert_eq!(stops(&t, "face"), [said]);
    }
}

/// Under a flat hole's level roof, 5.4 from the face, a pocket that breaks in
/// by 0.02 and beside it one 0.05 shallower, a cell: the web of 0.03 it leaves
/// is said, perhaps cut through, and its step is told.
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
    assert!(stops(&t, "breaks").is_empty());
    assert_eq!(stops(&t, "leaves"), ["Stops 0.03 mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of 5.4 mm meets it."]);
}

/// The hole 5 across broken into above its axis. Ending at the plate its
/// tip's cone is all that lies against the plate, and is struck: nothing is
/// said. Going on into the plate, the wall is struck to where it falls by more
/// than a cell a column, and the steep strip outside of there is said, and the
/// step told of it.
#[test]
fn the_steep_strip_of_a_round_hole_s_wall_is_said_beside_the_break() {
    for (depth, least, told) in [(5.95, 1.0, "Stops 1 mm"), (6.5, 0.45, "Stops 0.45 mm")] {
        for (deep, strip) in [(TO_PLATE, false), (12.0, true)] {
            let mut p = board(WHOLE, vec![[17.0, 6.0], [18.0, 1.5], [29.0, 1.0], [30.0, 6.0]], &[circle(23.5, 16.0 - 8.4, 2.5, 64)], &[]);
            then_a_pocket(&mut p, vec![drilled("drill", FRONT, deep)], false, depth);
            let t = run(&p);
            if !strip {
                assert_eq!(said(&t).left_between, None);
                told_nothing(&t);
                continue;
            }
            let web = left(&t);
            assert_eq!((web.places, web.thinnest, web.said_to), (2, Some(least), Some(0.05)), "{web:?}");
            assert!(web.largest.iter().all(|p| p.broken_into_beside && !p.perhaps_cut_through && p.area < 5.0), "{web:?}");
            assert_eq!(stops(&t, "face"), [format!("{told}, to 0.05 mm, short of the cut from side 2, in 2 places: a depth of 6.95 mm meets it.")]);
        }
    }
}
