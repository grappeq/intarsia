//! A drilling and a pocket tied to a part's shapes of a slant, held against the
//! part as it is seen from there: cut to the part's own depths nothing is said
//! of a cut into it, and cut 0.3 too deep it is said on the step and at the end,
//! how deep and where. The list is run as the page has it run, the part's maps
//! given. The part, the bar and the hand-worked places are `slant_tied`'s.
//!
//! Too deep is a depth typed for the shape in the tied step
//! ([`FromModel::depths`], and of an outline's level `level_cuts`): the way a
//! user has it cut deeper than the part. A shape kept with a lower floor than
//! the part's is refused instead (the last test).

use super::slant_tied::{clearing, drilling, held, hole, shape, tied, with, Way, FLOOR, PLAIN, ROUND};
use super::*;
use crate::against::{Found, Maps};
use crate::between::edge_maps::{give, lacking};
use crate::project::{FeatureKind, FromModel, LevelEnds, Up};
use crate::timeline::tests::maps_of;
use crate::timeline::{timeline_with, Cache, Timeline};
use crate::turn::tests::flat::{turn_to, BAR, BOX, HOLE};
use crate::turn::Lying;

const PAST: f64 = 0.3;

/// The bar in which the part of `PLAIN` lies about the axis as in the
/// rectangular one: 7 higher from the bottom, the axis being 22 up and not 15.
const IN_ROUND: Way = Way { lift: 12.0, ..PLAIN };

/// The part's maps, as the page makes them for the list.
fn maps(p: &Project, way: Way) -> Maps {
    let ((part, _), _) = way.part();
    let placed = &p.design.as_ref().unwrap().models[0];
    let mut maps = maps_of(p, &[(1, part.clone())]);
    give(&mut maps, p, &part, placed);
    assert!(!lacking(&maps, p, placed));
    maps
}

/// The list run twice, every step built with no problem and the same said and
/// the same file given each time.
fn run(p: &Project, way: Way) -> Timeline {
    let maps = maps(p, way);
    let [t, again] = [(); 2].map(|_| timeline_with(p, &mut Cache::default(), Some(&maps)).unwrap());
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    assert!(t.files.len() == 1 && t.files[0].complete, "{:?}", t.files[0].errors);
    let file = |t: &Timeline| t.files[0].built.as_ref().unwrap().gcode.clone();
    assert_eq!(file(&t), file(&again));
    assert_eq!(serde_json::to_string(&t.models).unwrap(), serde_json::to_string(&again.models).unwrap());
    t
}

/// Where a point of the box is on the page of the bar at the way's angle, and
/// how deep below the highest the bar reaches there, by hand.
fn on_the_page(p: &Project, way: Way, size: [f64; 3], point: [f64; 3]) -> [f64; 3] {
    let [_, wide, high] = Lying::at(Angle::of(way.degrees).unwrap()).size_in(p);
    let [x, y, z] = way.in_the_file(point, size);
    [x - 34.0, y + wide / 2.0, high / 2.0 - z]
}

/// The outline's level at the flat.
fn flat_level(p: &Project) -> (u32, String) {
    let outline = shape(p, FeatureKind::Outline);
    let areas = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    (outline, areas.iter().max_by(|a, b| a.floor.total_cmp(&b.floor)).unwrap().key.clone())
}

/// The material above the flat cleared and no more: the hole under it is left
/// to the step after. With a depth, to that depth.
fn to_the_flat(p: &Project, depth: Option<f64>) -> Step {
    let (outline, key) = flat_level(p);
    let mut clear = clearing(p);
    let tie = clear.from_model.as_mut().unwrap();
    tie.levels.insert(outline, vec![key.clone()]);
    if let Some(depth) = depth {
        tie.level_cuts.entry(outline).or_default().insert(key, LevelEnds { start: None, depth: Some(FromModel::to_thousandths(depth)) });
    }
    clear
}

/// What a cut too deep comes to: the step it is of, where the page of the angle
/// has it, and over how much.
struct Cut {
    id: &'static str,
    at: [f64; 2],
    area: f64,
}

/// `t` says of the part's cut `cut`, 0.3 deep, on its step, among its warnings,
/// on its side and at the end, and of no other step; with none, nothing on any
/// step, any side or at the end.
fn said(t: &Timeline, degrees: f64, cut: Option<&Cut>, why: &str) {
    let turned = &t.models[0].turned;
    assert_eq!(t.models[0].unchecked, None, "{why}");
    assert!(turned.not_checked_on.is_empty() && turned.sides[1].angle == Angle::of(degrees), "{why}");
    let warned = |id: &str| -> Vec<String> {
        let went = t.steps.iter().find(|went| went.step_id == id).unwrap();
        went.warnings.iter().filter(|line| line.contains("Cuts into the part")).cloned().collect()
    };
    for went in &t.steps {
        if cut.is_some_and(|cut| cut.id == went.step_id) {
            continue;
        }
        assert!(went.against.iter().all(|a| a.cut_into.is_none()), "{why}, {}: {:?}", went.step_id, went.against);
        assert!(warned(&went.step_id).is_empty(), "{why}, {}: {:?}", went.step_id, went.warnings);
    }
    let end = turned.sides[1].end.unwrap().cut_into;
    let Some(cut) = cut else {
        assert_eq!((end, t.models[0].end.cut_into), (None, None), "{why}");
        assert!(turned.sides.iter().all(|side| side.end.is_none_or(|end| end.cut_into.is_none())), "{why}: {:?}", turned.sides);
        assert!(t.models[0].tied.is_none() && t.models[0].drawn.is_none(), "{why}");
        return;
    };
    let is_it = |found: Option<Found>, whose: &str| {
        let found = found.unwrap_or_else(|| panic!("{why}, {whose}: not said"));
        assert!((found.most - PAST).abs() < 2e-3, "{why}, {whose}: {found:?}");
        assert!((found.area - cut.area).abs() < 0.03 * cut.area + 0.5, "{why}, {whose}: {found:?}, not {}", cut.area);
        assert!((0..2).all(|k| (found.at[k] - cut.at[k]).abs() < 0.3), "{why}, {whose}: {found:?}, not {:?}", cut.at);
    };
    let went = t.steps.iter().find(|went| went.step_id == cut.id).unwrap();
    assert!(went.tied);
    is_it(went.against[0].cut_into, "the step");
    is_it(end, "the end");
    let worst = t.models[0].tied.as_ref().unwrap();
    assert_eq!(worst.step_id, cut.id, "{why}");
    is_it(Some(worst.found), "the worst");
    assert_eq!(t.models[0].drawn, None, "{why}");
    let lines = warned(cut.id);
    assert_eq!(lines.len(), 1, "{why}: {lines:?}");
    assert!(lines[0].starts_with("Cuts into the part \"flat.step\": up to 0.3 mm deep, the deepest at X "), "{why}: {}", lines[0]);
    assert!(lines[0].contains(&format!(" mm with the bar turned to {degrees}°, over about ")), "{why}: {}", lines[0]);
    assert!(lines[0].contains("typed deeper than the part has it: cut as typed."), "{why}: {}", lines[0]);
}

/// The hole cut with `cut` after the flat over it is cleared, to the part's
/// depth and 0.3 past it, the list ending there and with the bar turned back.
fn the_hole(way: Way, size: [f64; 3], cut: fn(&Project) -> Step) {
    let p = held(way, size);
    let at = on_the_page(&p, way, size, FLOOR);
    for (past, back) in [(0.0, false), (PAST, false), (0.0, true), (PAST, true)] {
        let mut deep = cut(&p);
        if past > 0.0 {
            deep.from_model.as_mut().unwrap().depths.insert(hole(&p), FromModel::to_thousandths(at[2] + past));
        }
        let id = if deep.id == "drill" { "drill" } else { "p" };
        let mut steps = vec![turn_to("t", way.degrees), to_the_flat(&p, None), deep];
        steps.extend(back.then(|| turn_to("back", 0.0)));
        let t = run(&with(&p, steps), way);
        let whole = Cut { id, at: [at[0], at[1]], area: std::f64::consts::PI * HOLE[2] * HOLE[2] };
        said(&t, way.degrees, (past > 0.0).then_some(&whole), &format!("{way:?}, {id} {past} past, back: {back}"));
    }
}

fn pocketing(p: &Project) -> Step {
    tied(pocket("p", hole(p), 1.0))
}

/// By hand at 30, c = cos 30. The hole's middle is 20 + 13 along; across it is
/// 7.5 - 13c from the axis and its floor 3 + c under it. The rectangular bar is
/// 44c + 15 wide there and 22 + 30c high, the round one 44 and 44.
#[test]
fn the_hand_worked_place_on_the_page_of_30() {
    let c = 0.75f64.sqrt();
    for (way, size, want) in [(PLAIN, BAR, [33.0, 15.0 + 9.0 * c, 14.0 + 16.0 * c]), (IN_ROUND, ROUND, [33.0, 29.5 - 13.0 * c, 25.0 + c])] {
        let got = on_the_page(&held(way, size), way, size, FLOOR);
        assert!((0..3).all(|k| (got[k] - want[k]).abs() < 1e-9), "{got:?} {want:?}");
    }
}

#[test]
fn a_drilling_at_30_too_deep_is_said_on_the_step_and_at_the_end_and_one_to_its_depth_is_not() {
    the_hole(PLAIN, BAR, drilling);
}

#[test]
fn a_pocket_at_30_too_deep_is_said_on_the_step_and_at_the_end_and_one_to_its_depth_is_not() {
    the_hole(PLAIN, BAR, pocketing);
}

#[test]
fn a_drilling_in_a_round_bar_too_deep_is_said_and_one_to_its_depth_is_not() {
    the_hole(IN_ROUND, ROUND, drilling);
}

#[test]
fn a_pocket_in_a_round_bar_too_deep_is_said_and_one_to_its_depth_is_not() {
    the_hole(IN_ROUND, ROUND, pocketing);
}

/// Turned by 23 in its place, on another side of its file.
#[test]
fn a_hole_of_a_part_turned_in_its_place_too_deep_is_said_and_one_to_its_depth_is_not() {
    the_hole(Way { turn: 23.0, up: Up::PlusY, at: [18.0, -4.0], ..PLAIN }, BAR, drilling);
}

#[test]
fn a_hole_on_the_bars_far_side_too_deep_is_said_and_one_to_its_depth_is_not() {
    the_hole(Way { degrees: 210.0, at: [20.0, 14.0], lift: 8.0, ..PLAIN }, BAR, drilling);
}

#[test]
fn a_hole_at_337_5_too_deep_is_said_and_one_to_its_depth_is_not() {
    the_hole(Way { degrees: 337.5, up: Up::MinusZ, turn: 180.0, at: [30.0, 12.0], lift: 7.0 }, BAR, pocketing);
}

/// The flat itself cleared to its height, and 0.3 past it: over all of the
/// flat but the hole.
#[test]
fn a_pocket_of_the_flat_too_deep_is_said_on_the_step_and_at_the_end_and_one_to_its_depth_is_not() {
    for (way, size) in [(PLAIN, BAR), (IN_ROUND, ROUND)] {
        let p = held(way, size);
        let round = std::f64::consts::PI * HOLE[2] * HOLE[2];
        let area = BOX[0] * BOX[1] - round;
        // The middle of what is left of the flat round its hole.
        let middle = [0, 1].map(|k| (BOX[0] * BOX[1] * BOX[k] / 2.0 - round * HOLE[k]) / area);
        let at = on_the_page(&p, way, size, [middle[0], middle[1], BOX[2]]);
        for past in [0.0, PAST] {
            let clear = to_the_flat(&p, (past > 0.0).then_some(at[2] + past));
            let t = run(&with(&p, vec![turn_to("t", 30.0), clear, drilling(&p)]), way);
            let whole = Cut { id: "clear", at: [at[0], at[1]], area };
            said(&t, 30.0, (past > 0.0).then_some(&whole), &format!("{size:?}, {past} past"));
        }
    }
}

/// The hole's shape kept with its floor 0.3 under the part's: refused, by the
/// drilling and by the pocket, and no file.
#[test]
fn a_shape_kept_with_its_floor_too_low_is_refused() {
    let mut p = held(PLAIN, BAR);
    let id = hole(&p);
    p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap().feature.as_mut().unwrap().floor -= PAST;
    for cut in [drilling(&p), pocketing(&p)] {
        let p = with(&p, vec![turn_to("t", 30.0), cut]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps(&p, PLAIN))).unwrap();
        assert!(t.steps[1].errors.iter().any(|line| line.ends_with("Write the part's shapes anew.")), "{:?}", t.steps[1].errors);
        assert!(t.files.iter().all(|f| f.built.is_none()));
    }
}
