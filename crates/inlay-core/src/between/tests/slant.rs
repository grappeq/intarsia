//! A part checked in a list that turns the bar to a slant, its maps for the
//! slants not at hand: at its quarter angles it is held against the stock laid
//! from the axis, at a slant it is named as not checked, and nothing is said of what is left between the
//! sides, of what joins and of the tabs. The bar is 60.04 long, 44.03 deep and
//! 16.02 thick.

use super::*;
use crate::axis::tests::run::{turned_bar, BACK, DRAWN, UNDER, WIDE};
use crate::axis::tests::slant::facing;
use crate::between::edge_maps::{edge_lies, give, keys, least_said_with_a_slant};
use crate::between::laying::Laying;
use crate::timeline::tests::{maps_of, stock_after};
use crate::turn::lyings;
use crate::turn::tests::pocket;
use crate::views::tests::round::to;

pub(super) const DEEP: f64 = 44.03;
pub(super) const THICK: f64 = 16.02;

/// The part: a block lying askew in the bar by `turn` degrees, `size` large,
/// its middle at 43, 31 of the page and its bottom `lift` above the bar's.
pub(super) fn askew(size: [f64; 3], turn: f64, lift: f64) -> PlacedModel {
    let (sin, cos) = turn.to_radians().sin_cos();
    let seen = [size[0] * cos.abs() + size[1] * sin.abs(), size[0] * sin.abs() + size[1] * cos.abs(), size[2]];
    PlacedModel { turn, lift, ..placed(1, [43.0 - seen[0] / 2.0, 31.0 - seen[1] / 2.0], seen) }
}

/// The bar on a small chuck that holds none of it, half a millimetre kept
/// off: a facing of all of it leaves 0.503 mm at that end.
pub(super) fn held_free(steps: Vec<Step>) -> Project {
    let mut p = turned_bar(steps);
    p.base.held = crate::axis::Held::Axis(crate::axis::Bar { in_chuck: Some(0.0), ..Default::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    p
}

/// The bar with the block in it, the steps, and the maps they want.
pub(super) fn with_part(size: [f64; 3], turn: f64, lift: f64, steps: Vec<Step>) -> (Project, Maps) {
    let mut p = held_free(steps);
    p.design.as_mut().unwrap().models = vec![askew(size, turn, lift)];
    p.validate().unwrap();
    let block = plate(size[0], size[1], size[2]);
    let mut maps = maps_of(&p, &[(1, block.clone())]);
    give_edges(&mut maps, &p, &block, &p.design.as_ref().unwrap().models[0]);
    (p, maps)
}

/// Gives `maps` those the list wants of the part for its edges, and none for
/// its slants, which are refused: what each test here and in `slant_cuts` is
/// of. With those too, `slant_checked`.
pub(super) fn give_edges(maps: &mut Maps, p: &Project, block: &[Triangle], placed: &PlacedModel) {
    for key in keys(p, placed).into_iter().filter(|key| key.contains("|to ")) {
        maps.refuse(key, "kept out by the test".into());
    }
    give(maps, p, block, placed);
}

/// Runs the list, every step built with no problem.
pub(super) fn went(p: &Project, maps: &Maps) -> Timeline {
    let t = run(p, maps);
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    t
}

pub(super) fn cut_into(t: &Timeline, id: &str) -> Option<crate::against::Found> {
    t.steps.iter().find(|went| went.step_id == id).unwrap().against[0].cut_into
}

/// The block 4 mm under the face first up, pocketed over at 0 above a slant:
/// 0.3 too deep it is said on the step, on its side and at the end, and to its
/// depth nothing is; turned back after the slant too.
#[test]
fn a_step_at_a_quarter_angle_that_cuts_into_the_part_is_said_in_a_list_with_a_slant() {
    let size = [9.0, 7.0, 9.0];
    let lift = THICK - 4.0 - size[2];
    for (past, before) in [(0.3, true), (0.0, true), (0.3, false), (0.0, false)] {
        let why = format!("{past} past, above the slant: {before}");
        let deep = pocket("top", WIDE, 4.0 + past);
        let turned = vec![to("t30", 30.0), facing("f", 1.0)];
        let steps = if before { [vec![deep], turned].concat() } else { [turned, vec![to("t0", 0.0), deep]].concat() };
        let (p, maps) = with_part(size, 17.0, lift, steps);
        let t = went(&p, &maps);
        let part = &t.models[0];
        let end = part.turned.sides.iter().rfind(|side| side.face == Some(Face::Top)).unwrap();
        let found = [cut_into(&t, "top"), part.end.cut_into, end.end.unwrap().cut_into];
        if past > 0.0 {
            for found in found {
                let found = found.unwrap_or_else(|| panic!("{why}: not said"));
                assert!((found.most - past).abs() < 1e-3 && (found.area - 63.0).abs() < 6.0, "{why}: {found:?}");
                assert!((found.at[0] - 43.0).abs() < 1.0 && (found.at[1] - 31.0).abs() < 1.0, "{why}: {found:?}");
            }
        } else {
            assert_eq!(found, [None; 3], "{why}");
            assert_eq!((part.end.left, end.end.unwrap().left), (None, None), "{why}");
        }
        assert_eq!(end.not_checked, false, "{why}");
    }
}

/// The part as each quarter angle sees it is on the very cells of the stock
/// there, whose rows begin off the corner.
#[test]
fn the_parts_maps_are_on_the_cells_of_a_stock_laid_from_the_axis() {
    let steps = [0.0, 90.0, 30.0, 180.0, 270.0].map(|angle| to(&format!("t{angle}"), angle));
    let p = with_part([9.0, 7.0, 9.0], 17.0, 2.0, steps.to_vec()).0;
    let laying = Laying::of(&p).unwrap();
    let mut cache = Cache::default();
    timeline_with(&p, &mut cache, None).unwrap();
    for (at, lying) in lyings(&p).into_iter().enumerate() {
        let stock = stock_after(&cache, &p, at).unwrap();
        assert!(laying.at(lying).fits(&stock.map), "{at}: {:?}", laying.at(lying));
    }
    assert!(laying.first().start[1] != 0.0);
    // Without the slant the maps are on the grid they were on.
    let mut flat = p.clone();
    flat.steps.remove(2);
    assert_eq!(Laying::of(&flat).unwrap().first(), Grid::of(&flat).unwrap());
}

/// Cut from the back at 90 in a list with a slant, against the part's map for
/// that edge: 0.3 into the block is said, to its depth nothing; with no such
/// map the side is named.
#[test]
fn a_cut_from_an_edge_is_checked_in_a_list_with_a_slant() {
    // The block's back 3 mm inside the bar's, under the middle of the shape.
    let size = [6.0, 9.0, 4.0];
    for past in [0.3, 0.0] {
        let steps = vec![to("t30", 30.0), to("t90", 90.0), pocket("back", BACK, 3.0 + past), to("t200", 200.0), facing("f", 0.5)];
        let mut p = held_free(steps);
        // Where the back edge's page has the shape's middle, as the material first lay.
        let shape = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == BACK).unwrap().outer.clone();
        let low = shape.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min);
        p.design.as_mut().unwrap().models = vec![PlacedModel { lift: 8.0, ..placed(1, [low + 3.0, DEEP - 3.0 - size[1]], size) }];
        let block = plate(size[0], size[1], size[2]);
        let own = maps_of(&p, &[(1, block.clone())]);
        let mut maps = own.clone();
        give_edges(&mut maps, &p, &block, &p.design.as_ref().unwrap().models[0]);
        assert_eq!((edge_lies(&p).len(), maps.len()), (1, 2));
        let t = run(&p, &maps);
        assert!(t.steps[2].errors.is_empty(), "{:?}", t.steps[2].errors);
        let side = |t: &Timeline| t.models[0].turned.sides[2].clone();
        assert_eq!((side(&t).face, side(&t).not_checked), (Some(Face::Back), false));
        match (cut_into(&t, "back"), side(&t).end.unwrap().cut_into) {
            (Some(step), Some(end)) if past > 0.0 => assert!((step.most - past).abs() < 1e-3 && (end.most - past).abs() < 1e-3, "{step:?} {end:?}"),
            (None, None) if past == 0.0 => {}
            other => panic!("{past}: {other:?}"),
        }
        let without = run(&p, &own);
        assert!(side(&without).not_checked && side(&without).end.is_none() && without.steps[2].against.is_empty());
        assert_eq!(without.models[0].turned.not_checked_on, [3, 4]);
    }
}

/// Material left is said only where more than two cells of it stand, on the
/// step, at the end, in the places and in the picture; without the slant from
/// the smallest difference.
#[test]
fn material_left_is_said_from_two_cells_in_a_list_with_a_slant() {
    let size = [9.0, 7.0, 9.0];
    let lift = THICK - 4.0 - size[2];
    let left = |short: f64, slant: bool| {
        let turns = if slant { vec![to("t30", 30.0), to("t0", 0.0)] } else { vec![to("t180", 180.0), to("t0", 0.0)] };
        let (p, maps) = with_part(size, 17.0, lift, [vec![pocket("top", WIDE, 4.0 - short)], turns].concat());
        let t = went(&p, &maps);
        let cell = t.simulated_cell;
        let part = &t.models[0];
        let said = [t.steps[0].against[0].held.left.is_some(), part.end.left.is_some(), part.places.count > 0, part.turned.sides[2].end.unwrap().left.is_some()];
        assert!(said.iter().all(|one| *one == said[0]), "{short}: {said:?}");
        assert_eq!(t.snapshots.last().unwrap().against.iter().any(|v| *v > 0.0), said[0], "{short}");
        (said[0], cell)
    };
    let cell = left(1.0, true).1;
    assert!(left(2.0 * cell + 0.01, true).0 && !left(2.0 * cell - 0.01, true).0);
    assert!(left(2.0 * cell - 0.01, false).0);
    assert_eq!(least_said_with_a_slant(0.05, 0.1), 0.2001);
    assert_eq!(least_said_with_a_slant(0.5, 0.1), 0.5);
}

/// A list with no slant and a step that turns the bar in its cuts is laid from
/// the axis too, and says so in words of its own; with the step suppressed it
/// says what it did.
#[test]
fn a_list_that_cuts_while_the_bar_turns_says_what_it_does_not_say() {
    let list = |suppressed: bool| {
        let lathe = Step { suppressed, ..crate::turn::tests::step("lathe", vec![], Task::Lathe(crate::build::Lathe::new(1))) };
        with_part([9.0, 7.0, 3.0], 0.0, 7.0, vec![pocket("top", WIDE, 6.0), to("t180", 180.0), pocket("under", UNDER, 7.0), lathe])
    };
    let said = |suppressed: bool| {
        let (p, maps) = list(suppressed);
        timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap().models[0].turned.clone()
    };
    let turning = said(false);
    assert_eq!(turning.not_said, ["What is left between the sides, what still joins and the tabs held are not said: the list cuts while the bar turns."]);
    assert!(turning.left_between.is_none() && turning.still_joined.is_none() && turning.between_unsaid == Some(Unsaid::HasSlant));
    let without = said(true);
    assert!(without.not_said.is_empty() && without.between_unsaid.is_none() && without.still_joined.is_some());
}

/// The facts and the lines, at the end on a slant and on a quarter angle: the
/// sides cut at a slant are not checked, and what is left between is not said
/// of a list with a slant; one of quarter angles alone says what it said.
#[test]
fn a_list_with_a_slant_says_in_a_line_what_it_does_not_say() {
    // Pocketed over one another from 0 and 180, a web of 3 mm left.
    let web = || vec![pocket("top", WIDE, 6.0), to("t180", 180.0), pocket("under", UNDER, 7.0)];
    let part = [9.0, 7.0, 3.0];
    let (p, maps) = with_part(part, 0.0, 7.0, web());
    let t = went(&p, &maps);
    let quarter = &t.models[0].turned;
    assert!(quarter.between_unsaid.is_none() && quarter.not_said.is_empty() && quarter.still_joined.is_some());
    assert!(quarter.sides.iter().all(|side| side.angle.is_none()));
    const NOT_SAID: &str = "What is left between the sides, what still joins and the tabs held are not said: the list turns the bar to a slant.";
    for back in [false, true] {
        let mut steps = [web(), vec![to("t30", 30.0), facing("f", 0.5)]].concat();
        if back {
            steps.extend([to("t0", 0.0), pocket("beside", DRAWN, 1.0)]);
        }
        let (p, maps) = with_part(part, 0.0, 7.0, steps);
        let t = went(&p, &maps);
        let turned = &t.models[0].turned;
        assert_eq!(turned.between_unsaid, Some(Unsaid::HasSlant));
        assert_eq!(serde_json::to_value(turned).unwrap()["betweenUnsaid"], "hasSlant");
        assert!(turned.left_between.is_none() && turned.still_joined.is_none());
        assert_eq!(turned.not_checked_on, [3]);
        assert_eq!(turned.not_said, ["What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand or no step there could be made: side 3.", NOT_SAID]);
        let side = serde_json::to_value(&turned.sides[2]).unwrap();
        assert_eq!((&side["face"], &side["angle"], &side["notChecked"]), (&serde_json::Value::Null, &serde_json::json!(30), &serde_json::json!(true)));
        assert!(side.get("end").is_none() && side["tied"].is_null() && side["drawn"].is_null());
        let angles: Vec<f64> = turned.sides.iter().map(|side| side.angle.unwrap().degrees()).collect();
        assert_eq!(angles[..3], [0.0, 180.0, 30.0]);
        assert!(t.steps.iter().all(|went| went.short_of.is_none() && went.warnings.is_empty()), "{:?}", t.steps.iter().map(|s| &s.warnings).collect::<Vec<_>>());
        assert!(t.snapshots.iter().all(|shot| shot.against_kinds.iter().all(|kind| kind & THIN_BETWEEN == 0)));
    }
    // Of many sides how many there are, not their numbers.
    assert_eq!(crate::between::slant::not_checked(&[2, 3, 4, 5]).unwrap(), "What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand or no step there could be made: side 2, side 3, side 4, side 5.");
    assert_eq!(crate::between::slant::not_checked(&(2..38).collect::<Vec<_>>()).unwrap(), "What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand or no step there could be made: 36 sides.");
    assert_eq!(crate::between::slant::not_checked(&[]), None);
}

/// A contour through the bar with tabs, above the slant, below it and in a
/// list that ends there: built, and told once in one line, with a part and
/// with none.
#[test]
fn a_step_with_tabs_in_a_list_with_a_slant_is_built_and_says_they_are_not_checked() {
    const TABS: &str = "Its tabs are not checked: the list turns the bar to a slant.";
    let round = || {
        let mut round = crate::turn::tests::contour("round", DRAWN, Vec::new());
        let Task::Contour { tabs, depth, .. } = &mut round.task else { unreachable!() };
        (*tabs, *depth) = (true, None);
        round
    };
    for steps in [vec![round(), to("t30", 30.0)], vec![to("t30", 30.0), to("t180", 180.0), round()], vec![to("t0", 0.0), round(), to("t22", 22.5), facing("f", 0.5), to("t0 again", 0.0)]] {
        let (p, maps) = with_part([9.0, 7.0, 3.0], 0.0, 7.0, steps);
        let mut without = p.clone();
        without.design.as_mut().unwrap().models.clear();
        for t in [went(&p, &maps), timeline_with(&without, &mut Cache::default(), None).unwrap()] {
            let round = t.steps.iter().find(|went| went.step_id == "round").unwrap();
            let built = round.part.as_deref().unwrap().as_ref().unwrap();
            assert!(!built.tabs.is_empty() && !built.gcode.is_empty());
            assert_eq!(round.warnings.iter().filter(|line| line.as_str() == TABS).count(), 1, "{:?}", round.warnings);
            assert!(round.tabs_held.is_none());
            assert_eq!(t.steps.iter().filter(|went| went.warnings.iter().any(|line| line == TABS)).count(), 1);
        }
    }
}

/// From one cache, a step longer each time and back to the list without its
/// slant, what comes with none: neither list is served what the other kept.
#[test]
fn a_list_with_a_slant_and_one_without_serve_each_other_nothing() {
    let steps = vec![pocket("top", WIDE, 4.0), to("t180", 180.0), pocket("under", UNDER, 6.0), to("t30", 30.0), facing("f", 1.0), to("t0", 0.0), pocket("deep", WIDE, 9.0)];
    let size = [12.0, 9.0, 12.5];
    let (p, _) = with_part(size, 0.0, 0.0, steps);
    let mut cache = Cache::default();
    let taken = |n: usize, cache: &mut Cache| {
        let part = Project { steps: p.steps[..n].to_vec(), ..p.clone() };
        let maps = maps_of(&part, &[(1, plate(size[0], size[1], size[2]))]);
        timeline_with(&part, cache, Some(&maps)).unwrap()
    };
    let same = |a: &Timeline, b: &Timeline, why: &str| {
        assert_eq!(serde_json::to_string(&a.models).unwrap(), serde_json::to_string(&b.models).unwrap(), "{why}");
        assert!(a.snapshots == b.snapshots, "{why}");
        let steps = |t: &Timeline| t.steps.iter().map(|w| (serde_json::to_string(&w.against).unwrap(), w.warnings.clone())).collect::<Vec<_>>();
        assert_eq!(steps(a), steps(b), "{why}");
    };
    let before = taken(3, &mut cache);
    for n in 4..=p.steps.len() {
        same(&taken(n, &mut cache), &taken(n, &mut Cache::default()), &format!("{n}"));
        same(&taken(3, &mut cache), &before, &format!("{n}, and back"));
    }
    let last = taken(p.steps.len(), &mut cache);
    // The pocket 9 deep takes 5 more of the block than the one 4 deep left.
    assert!((cut_into(&last, "deep").unwrap().most - 5.0).abs() < 1e-3, "{:?}", cut_into(&last, "deep"));
}
