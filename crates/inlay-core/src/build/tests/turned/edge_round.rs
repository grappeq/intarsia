//! A round hole drilled into an edge with a pocket from a face over it
//! (`docs/design/setups-plan.md`, slice 5c): what is left is said by its
//! least, over the hole's axis, and once the pocket has broken into the hole
//! the hole's wall beside the break is said, and no step told of it. And what is said of a place three sides cut.

use super::edge_web::{board, drilled, left, milled, on_front, pentagon, pocket, run, said, shown, stops, told_nothing, FRONT, TO_PLATE};
use super::through_a_list::{turn, OFF, WHOLE};
use crate::geom::fixtures::{circle, rect};
use crate::project::{DesignRegion, Project, Step};
use crate::turn::Axis;

/// The hole, 5 across, its wall 5.9 from the face the pocket is cut from:
/// from above, or from underneath, as the front edge's page has it.
fn round(size: [f64; 3], under: bool) -> Vec<[f64; 2]> {
    circle(23.5, if under { 8.4 } else { size[2] - 8.4 }, 2.5, 64)
}

/// The hole drilled, then a pocket `depth` deep over it.
fn over(size: [f64; 3], under: bool, depth: f64) -> Project {
    let mut p = board(size, pentagon(), &[round(size, under)], &[]);
    p.steps = on_front(vec![drilled("drill", FRONT, TO_PLATE)]);
    p.steps.extend(under.then(|| turn("over", Axis::X, 180)));
    p.steps.push(pocket("face", depth));
    p
}

/// The pocket 5.5 deep leaves 0.4 over the axis, and up to 2.9 beside it:
/// said as 0.4, over the axis, and the step is told so. At 5.89 the 0.01 left
/// is said as perhaps cut through. From 5.95, 0.05 past the hole's wall, the
/// two have met: what stands either side, the hole's wall down to its axis, is
/// said on the part and in the picture, beside the break, and the step is told
/// nothing. Past the axis nothing stands.
fn a_pocket_over_a_round_hole(size: [f64; 3], under: bool) {
    let side = if under { 4 } else { 3 };
    for true_web in [0.4, 0.01] {
        let t = run(&over(size, under, 5.9 - true_web));
        let web = left(&t);
        let why = format!("{size:?} {under} {true_web}: {web:?}");
        let least = web.thinnest.unwrap();
        // To the cell the hole's wall is in, no further from the true number
        // than what it is said to.
        assert_eq!((web.places, web.said_to, web.between), (1, Some(0.05), [2, side]), "{why}");
        assert!((least - true_web).abs() <= 0.05, "{why}");
        assert!(web.thickest > 2.0, "{why}");
        let at = web.thinnest_at.unwrap();
        assert!((at[0] - 23.5).abs() < 0.5 && at[1] > 1.2 && at[1] < 6.05, "{why}");
        let place = &web.largest[0];
        assert_eq!((place.thinnest, place.said_to, place.at, place.perhaps_cut_through), (Some(least), Some(0.05), at, true_web < 0.05), "{why}");
        // The thickest has a place of its own, against the plate, past the
        // drill's tip.
        assert_eq!((place.thickest, place.thickest_at, place.thickest_said_to), (web.thickest, Some(web.at), Some(0.05)), "{why}");
        assert!(web.at[1] > at[1] + 1.0 && web.thickest_said_to == Some(0.05) && !place.broken_into_beside, "{why}");
        let last = web.last_cut.as_ref().unwrap();
        assert_eq!((last.step_id.as_str(), last.side, last.short_by, last.said_to), ("face", side, least, Some(0.05)), "{why}");
        let short = t.steps.last().unwrap().short_of.as_ref().unwrap();
        assert_eq!((short.from_side, short.places, short.short_by, short.said_to, short.at), (2, 1, least, Some(0.05), at), "{why}");
        assert!((short.meets - (5.9 - true_web) - least).abs() < 2e-4, "{why}");
        assert_eq!(stops(&t, "face").len(), 1, "{why}");
        if size == WHOLE && true_web == 0.4 {
            assert_eq!(least, 0.4);
            assert_eq!(stops(&t, "face"), ["Stops 0.4 mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of 5.9 mm meets it."]);
        }
        let json = serde_json::to_value(web).unwrap();
        assert_eq!((json["thinnest"].as_f64(), json["largest"][0]["thinnest"].as_f64()), (Some(least), Some(least)));
    }
    for depth in [5.95, 6.0, 7.0, 8.3, 8.5] {
        let t = run(&over(size, under, depth));
        told_nothing(&t);
        let why = format!("{size:?} {under} {depth}: {:?}", said(&t).left_between);
        if depth > 8.4 {
            assert!(said(&t).left_between.is_none() && shown(&t).is_none(), "{why}");
            continue;
        }
        let web = left(&t);
        // No more than down to the axis, but for the cell.
        assert!(web.thinnest.unwrap() <= 0.1 + 1e-9 && web.thickest < 8.4 - depth + 0.1 && web.last_cut.is_none(), "{why}");
        assert!(web.largest.iter().all(|p| p.broken_into_beside && p.last_cut.is_none()), "{why}");
        assert!((f64::from(shown(&t).unwrap()) - web.thickest).abs() < 1e-3, "{why}");
    }
}

#[test]
fn a_pocket_over_a_round_hole_from_above_whole_cells() {
    a_pocket_over_a_round_hole(WHOLE, false);
}

#[test]
fn a_pocket_over_a_round_hole_from_above_off_whole_cells() {
    a_pocket_over_a_round_hole(OFF, false);
}

#[test]
fn a_pocket_over_a_round_hole_from_underneath_whole_cells() {
    a_pocket_over_a_round_hole(WHOLE, true);
}

#[test]
fn a_pocket_over_a_round_hole_from_underneath_off_whole_cells() {
    a_pocket_over_a_round_hole(OFF, true);
}

/// A break stays one however the material is turned after it, and whichever
/// was cut first.
#[test]
fn a_break_into_a_round_hole_is_one_after_later_turns_and_before_the_hole() {
    for after in [vec![turn("over", Axis::X, 180)], vec![turn("over", Axis::Y, 180), turn("spin", Axis::Z, 90)], vec![turn("over", Axis::X, 180), turn("back", Axis::X, 180)]] {
        let mut p = over(WHOLE, false, 5.95);
        p.steps.extend(after);
        let t = run(&p);
        let web = left(&t);
        assert!(web.places == 1 && web.largest[0].broken_into_beside && web.last_cut.is_none(), "{web:?}");
        assert_eq!((web.thinnest, web.thickest, web.perhaps_cut_through), (Some(0.05), 2.4, true), "{web:?}");
        told_nothing(&t);
    }
    for (depth, least) in [(5.95, 0.05), (5.5, 0.4)] {
        let mut p = over(WHOLE, false, depth);
        let face = p.steps.pop().unwrap();
        p.steps.insert(0, face);
        let t = run(&p);
        let web = left(&t);
        assert_eq!((web.thinnest, web.last_cut.is_none(), web.largest[0].broken_into_beside), (Some(least), true, least < 0.4), "{web:?}");
        told_nothing(&t);
    }
}

fn region(p: &mut Project, id: u32, outer: Vec<[f64; 2]>) {
    let regions = &mut p.design.as_mut().unwrap().regions;
    regions.push(DesignRegion { id, outer, ..regions[0].clone() });
}

fn of(id: &str, shape: u32, depth: f64) -> Step {
    Step { region_ids: vec![shape], ..pocket(id, depth) }
}

/// The web of a shallower pocket beside the one that broke in, along the same
/// hole, and the web a pocket leaves round a hole from above that goes right
/// through the drilled one, are said beside the break, and no step is told.
#[test]
fn a_web_beside_a_break_that_is_not_its_own_is_said() {
    let mut p = board(WHOLE, rect(20.0, 1.5, 27.0, 6.0), &[round(WHOLE, false)], &[]);
    region(&mut p, 1, vec![[20.0, 1.5], [21.0, -4.0], [26.0, -4.0], [27.0, 1.5]]);
    p.steps = on_front(vec![drilled("drill", FRONT, TO_PLATE)]);
    // The pocket at the plate leaves 0.4, the one in front of it breaks in.
    p.steps.extend([of("breaks", 1, 6.0), of("leaves", 0, 5.5)]);
    let t = run(&p);
    let web = left(&t);
    // One place with the walls beside the break, whose first cube is its least.
    assert_eq!((web.places, web.thinnest, web.said_to), (1, Some(0.05), Some(0.05)), "{web:?}");
    assert!(web.largest[0].broken_into_beside && web.thinnest_at.unwrap()[1] < 1.5, "{web:?}");
    assert!(web.thickest > 2.8 && web.at[1] > 1.4, "{web:?}");
    told_nothing(&t);

    for turned in [false, true] {
        let mut p = board(WHOLE, pentagon(), &[round(WHOLE, false)], &[]);
        region(&mut p, 1, circle(23.5, 3.6, 1.8, 64));
        p.steps = on_front(vec![drilled("drill", FRONT, TO_PLATE)]);
        p.steps.extend([of("across", 1, 16.0), of("leaves", 0, 5.5)]);
        if turned {
            p.steps.push(turn("over", Axis::X, 180));
        }
        let t = run(&p);
        let web = left(&t);
        assert!(web.thinnest == Some(0.4) && web.largest.iter().all(|p| p.broken_into_beside), "{web:?}");
        told_nothing(&t);
    }
}

/// A place that three sides cut: a flat hole from the front edge, a pocket
/// from above over half of it and one from underneath under the other half.
/// The two sides, the step and how far it stops short are those of where the
/// least stands; both steps are told, each by its own. Of the part, whose
/// thickest is given where it stands, they are those of there.
#[test]
fn the_sides_and_the_step_of_a_place_three_sides_cut_are_of_one_cell() {
    for (above, under) in [(0.6, 0.3), (0.3, 0.6)] {
        let mut p = board(WHOLE, vec![[18.0, 6.0], [18.0, 1.0], [23.0, 0.5], [23.0, 6.0]], &[rect(16.0, 6.0, 31.0, 10.0)], &[]);
        region(&mut p, 1, vec![[23.0, 6.0], [23.0, 0.5], [29.0, 1.5], [29.0, 6.0]]);
        p.steps = on_front(vec![milled("mill", FRONT, TO_PLATE)]);
        p.steps.extend([of("above", 0, 6.0 - above), turn("over", Axis::X, 180), of("under", 1, 6.0 - under)]);
        let t = run(&p);
        let web = left(&t);
        let why = format!("{web:?}");
        let (id, side, least) = if above < under { ("above", 3, above) } else { ("under", 4, under) };
        let place = &web.largest[0];
        assert_eq!((web.places, place.between), (1, [2, side]), "{why}");
        let last = place.last_cut.as_ref().unwrap();
        assert_eq!((last.step_id.as_str(), last.side), (id, side), "{why}");
        assert!((web.thinnest.unwrap() - least).abs() < 1e-9 && last.short_by == web.thinnest.unwrap(), "{why}");
        assert_eq!((place.at[0] < 23.0, web.thinnest_at), (above < under, Some(place.at)), "{why}");
        let (id, side) = if above < under { ("under", 4) } else { ("above", 3) };
        let thick = web.last_cut.as_ref().unwrap();
        assert_eq!((web.between, thick.step_id.as_str(), thick.side), ([2, side], id, side), "{why}");
        assert!((web.thickest - 0.6).abs() < 1e-9 && thick.short_by == web.thickest, "{why}");
        assert_eq!((web.at[0] < 23.0, place.thickest_at), (above > under, Some(web.at)), "{why}");
        for (id, by) in [("above", above), ("under", under)] {
            assert_eq!(stops(&t, id), [format!("Stops {by} mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of 6 mm meets it.")]);
        }
    }
}
