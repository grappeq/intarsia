//! What a list with a slant says as a whole: of two parts the map of one of
//! which is not at hand, of an end on a slant nothing was cut from, of what the
//! steps at a slant asked of a part, of steps that reach no part, and that it is
//! the same however the list was taken through before.

use crate::axis::tests::no_walls::no_walls;
use super::slant::*;
use super::slant_checked::*;
use super::*;
use crate::against::check_part;
use crate::asked::{Asked, Bevel};
use crate::axis::tests::run::{BACK, DRAWN, WIDE};
use crate::axis::tests::slant::facing;
use crate::axis::Angle;
use crate::between::asked::keep;
use crate::between::edge_maps::{give, keys, EdgeMaps};
use crate::between::end::{ends, End};
use crate::between::laying::Laying;
use crate::geom::Region;
use crate::parts::Parts;
use crate::project::Side;
use crate::timeline::seen_at_angle;
use crate::timeline::tests::{maps_of, stock_after};
use crate::turn::lyings;
use crate::turn::tests::pocket;
use crate::views::tests::round::to;

/// Two blocks alike at 30, one beside the other along the bar, both faced 0.3
/// too deep, `at_hand` saying which has its map for the slant.
fn two_parts(at_hand: [bool; 2]) {
    let blocks = [45.0, 15.0].map(|x| Block { middle: [x, 14.0, 0.0], ..AT_30 });
    let parts = [0, 1].map(|k| {
        let (part, by) = blocks[k].part();
        let id = k as u32 + 1;
        (part, PlacedModel { id, fingerprint: format!("{id:064x}"), name: format!("part {id}"), ..by })
    });
    let mut p = held_free([blocks[0].faced(0.3), vec![to("t0", 0.0)]].concat());
    let design = p.design.as_mut().unwrap();
    design.layers = [None, Some(1), Some(2)].map(|model| Layer { id: model.unwrap_or(0), name: "layer".into(), hidden: false, locked: model.is_some(), color: None, model }).into();
    design.models = parts.iter().map(|(_, by)| by.clone()).collect();
    p.validate().unwrap();
    let mut maps = maps_of(&p, &parts.clone().map(|(part, by)| (by.id, part)));
    for ((part, by), at_hand) in parts.iter().zip(at_hand) {
        if !at_hand {
            keys(&p, by).into_iter().for_each(|key| maps.refuse(key, "kept out by the test".into()));
        }
        give(&mut maps, &p, part, by);
    }
    let t = went(&p, &maps);
    for (k, at_hand) in at_hand.into_iter().enumerate() {
        let turned = &t.models[k].turned;
        let on = &turned.sides[1];
        assert_eq!((turned.not_checked_on.as_slice(), on.not_checked), (if at_hand { &[][..] } else { &[2][..] }, !at_hand), "part {}", k + 1);
        assert_eq!(turned.not_said.len(), if at_hand { 1 } else { 2 });
        let step = t.steps[1].against.iter().find(|a| a.model == k as u32 + 1).and_then(|a| a.cut_into);
        let found = [step, on.drawn.as_ref().map(|worst| worst.found), on.end.and_then(|end| end.cut_into)];
        if !at_hand {
            assert_eq!(found, [None; 3]);
            continue;
        }
        for found in found {
            let found = found.expect("said");
            let [x, y] = blocks[k].place();
            assert!((found.most - 0.3).abs() < 2e-3 && (found.area - 63.0).abs() < 4.0, "{found:?}");
            assert!((found.at[0] - x).abs() < 0.2 && (found.at[1] - y).abs() < 0.2, "{found:?} is not at {x}, {y}");
        }
    }
}

#[test]
fn of_two_parts_the_second_with_no_map_for_the_slant_is_named_alone() {
    let _open = no_walls();
    two_parts([true, false]);
}

#[test]
fn of_two_parts_the_first_with_no_map_for_the_slant_is_named_alone() {
    let _open = no_walls();
    two_parts([false, true]);
}

#[test]
fn two_parts_with_their_maps_for_the_slant_are_both_checked() {
    let _open = no_walls();
    two_parts([true, true]);
}

/// The list ends with the bar at 30.001, where nothing was left to cut: how the
/// bar stands there is at hand, so the part is held against it as anywhere, and
/// the side is not named. What the facing at 30 cut into the part is seen from
/// there, on no step; and nothing is where that went to its depth. With no map
/// for it the side is named.
#[test]
fn an_end_on_a_slant_nothing_was_cut_from_is_checked() {
    let _open = no_walls();
    for past in [0.3, 0.0] {
        let steps = [AT_30.faced(past), vec![to("beside", 30.001), facing("g", 2.0)]].concat();
        let (p, maps) = AT_30.all(steps);
        let t = went(&p, &maps);
        let on = side(&t, 3);
        assert!(!on.not_checked && t.models[0].turned.not_checked_on.is_empty(), "{past}");
        assert_eq!((cut_into(&t, "g"), &on.drawn), (None, &None), "{past}");
        let found = end_cut(&t, 3);
        if past == 0.0 {
            assert_eq!(found, None);
        } else {
            let (found, [x, y]) = (found.unwrap(), AT_30.place());
            assert!((found.most - past).abs() < 0.06 && (found.area - 63.0).abs() < 4.0, "{found:?}");
            assert!((found.at[0] - x).abs() < 0.3 && (found.at[1] - y).abs() < 0.3, "{found:?}");
        }
        let (part, placed) = AT_30.part();
        let mut without = maps_of(&p, &[(1, part.clone())]);
        without.refuse(keys(&p, &placed)[1].clone(), "kept out by the test".into());
        give(&mut without, &p, &part, &placed);
        assert_eq!(went(&p, &without).models[0].turned.not_checked_on, [3]);
    }
}

/// What a step at a slant asks of a part, a bevel of all of the block's top or
/// of its left half, is taken as asked for by the check there and at the end,
/// where it is, and nowhere else: not with the bar at another slant, nor at 0.
#[test]
fn what_is_asked_at_a_slant_is_no_cut_into_the_part_there_alone() {
    let _open = no_walls();
    let steps = [AT_30.faced(0.3), vec![to("t0", 0.0)]].concat();
    let (p, maps) = AT_30.all(steps);
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
    let placed = &p.design.as_ref().unwrap().models[0];
    let checked = [(1, "part", maps.find(placed, Laying::of(&p).unwrap().first(), THICK).unwrap())];
    let given = EdgeMaps::given(&p, Some(&maps), &checked);
    let mut seen = Seen::default();
    let kept = crate::between::seen(&mut seen, &p, &checked, &given);
    let sides = kept.sides(&checked);
    let map = sides.list(1)[0].2;
    let [at_slant, last] = [1, 2].map(|step| stock_after(&cache, &p, step).unwrap());
    let [x, y] = AT_30.place();
    let asks = |right: f64| {
        let region = Region::new(vec![[x - 7.0, y - 7.0], [right, y - 7.0], [right, y + 7.0], [x - 7.0, y + 7.0]]);
        let bevel = Bevel { shape: 1, model: 1, region, side: Side::Outside, top: AT_30.depth(), width: 20.0, angle: 45.0, stretch: None };
        let mut seen = Asked::default();
        seen.add(&[bevel], &at_slant.map, |_| Some(map));
        seen
    };
    let slant = lyings(&p)[1];
    let beside = Lying::at(Angle::of(30.001).unwrap());
    let found = |asked: &Asked| {
        let floors = sides.asked(1, asked, 1);
        let step = check_part(&at_slant.map, map, t.smallest, &floors, None, None, |_, _, _| {}).0.cut_into;
        let first = crate::between::first_face(&last);
        let end = End { project: &p, stock: &last, first: &first, steps: &t.steps, files: &t.files, asked, smallest: t.smallest };
        let part = ends(&mut Seen::default(), 1, &sides, end).part(0);
        assert!(!part.sides[1].not_checked);
        [step, part.sides[1].end.unwrap().cut_into]
    };
    let whole = found(&Asked::default());
    for found in whole {
        assert!((found.unwrap().area - 63.0).abs() < 4.0, "{found:?}");
    }
    for (right, left) in [(x + 7.0, 0.0), (x, 0.5)] {
        let mut asked = Asked::default();
        keep(&mut asked, &asks(right), slant, &at_slant.map);
        assert!(!sides.asked(1, &asked, 1).is_empty() && sides.asked(0, &asked, 1).is_empty() && sides.asked(2, &asked, 1).is_empty());
        for (found, whole) in found(&asked).into_iter().zip(whole) {
            if left == 0.0 {
                assert_eq!(found, None);
                continue;
            }
            // The right half of it is left, at its own place.
            let (found, whole) = (found.unwrap(), whole.unwrap());
            assert!((found.area - left * whole.area).abs() < 2.0 && (found.most - 0.3).abs() < 2e-3, "{found:?}, of {whole:?}");
            assert!(found.at[0] > x + 1.0 && found.at[0] < x + 4.0, "{found:?}, not right of {x}");
        }
        for elsewhere in [beside, Lying::FIRST] {
            let mut asked = Asked::default();
            keep(&mut asked, &asks(right), elsewhere, &at_slant.map);
            assert_eq!(found(&asked), whole, "{elsewhere:?}");
        }
    }
}

/// The same answers, word for word and picture for picture.
fn same(a: &Timeline, b: &Timeline, why: &str) {
    assert_eq!(serde_json::to_string(&a.models).unwrap(), serde_json::to_string(&b.models).unwrap(), "{why}");
    assert!(a.snapshots == b.snapshots, "{why}");
    let steps = |t: &Timeline| t.steps.iter().map(|w| (serde_json::to_string(&w.against).unwrap(), w.warnings.clone(), w.errors.clone())).collect::<Vec<_>>();
    assert_eq!(steps(a), steps(b), "{why}");
    let files = |t: &Timeline| t.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect::<Vec<_>>();
    assert_eq!(files(a), files(b), "{why}");
}

/// Faced at 30 to the block's face, cut into it from 0, and at 30 again 0.3 too
/// deep, `deeper` past that; and beside it where nothing is left to cut.
fn ending_at_a_slant(deeper: f64) -> Vec<Step> {
    [AT_30.faced(0.0), vec![to("t0", 0.0), pocket("p", WIDE, 6.0), to("again", 30.0), facing("g", AT_30.depth() + 0.3 + deeper), to("beside", 30.001), facing("h", 1.0)]].concat()
}

/// A list that ends at a slant built a step longer each time, or gone back to a
/// shorter one, on one cache: each the list built whole at once.
#[test]
fn a_list_built_part_way_and_on_is_the_one_built_whole() {
    let _open = no_walls();
    let steps = ending_at_a_slant(0.0);
    let of = |n: usize| AT_30.all(steps[..n].to_vec());
    let whole: Vec<Timeline> = (1..=steps.len()).map(|n| went(&of(n).0, &of(n).1)).collect();
    // What is said is not nothing: at the two slants, the pocket's cut too.
    let last = whole.last().unwrap();
    assert!(end_cut(last, 4).unwrap().most > 1.0 && end_cut(last, 5).unwrap().most > 1.0 && last.models[0].turned.not_checked_on.is_empty());
    let mut cache = Cache::default();
    for n in [1, 2, 3, 4, 5, 6, 7, 8, 6, 2, 8] {
        let (p, maps) = of(n);
        same(&timeline_with(&p, &mut cache, Some(&maps)).unwrap(), &whole[n - 1], &format!("the first {n}"));
    }
}

/// The same after the stock was asked for part way down the list, which takes it
/// up to there with nothing checked, and after a step near the end was changed.
#[test]
fn a_list_gone_on_with_from_the_middle_is_the_one_built_whole() {
    let _open = no_walls();
    let (p, maps) = AT_30.all(ending_at_a_slant(0.0));
    let (deeper, deeper_maps) = AT_30.all(ending_at_a_slant(0.2));
    let (whole, whole_deeper) = (went(&p, &maps), went(&deeper, &deeper_maps));
    assert!(serde_json::to_string(&whole.models).unwrap() != serde_json::to_string(&whole_deeper.models).unwrap());
    for at in [2, 4, 6, 8] {
        let mut cache = Cache::default();
        assert!(seen_at_angle(&p, at, Angle::of(30.0).unwrap(), &mut cache, &Parts::none()).is_some());
        same(&timeline_with(&p, &mut cache, Some(&maps)).unwrap(), &whole, &format!("asked for after {at}"));
        same(&timeline_with(&deeper, &mut cache, Some(&deeper_maps)).unwrap(), &whole_deeper, "a step changed");
        same(&timeline_with(&p, &mut cache, Some(&maps)).unwrap(), &whole, "and back");
    }
}

/// The same after it was taken through with no map for its slants at hand: once
/// they are, its sides are checked, and no longer once they are not.
#[test]
fn a_list_ending_at_a_slant_is_checked_once_its_maps_are_given() {
    let _open = no_walls();
    let (p, maps) = AT_30.all(ending_at_a_slant(0.0));
    let own = maps_of(&p, &[(1, AT_30.part().0)]);
    let (with, without) = (went(&p, &maps), went(&p, &own));
    assert_eq!(without.models[0].turned.not_checked_on, [2, 4, 5]);
    let mut cache = Cache::default();
    for _ in 0..2 {
        same(&timeline_with(&p, &mut cache, Some(&own)).unwrap(), &without, "without");
        same(&timeline_with(&p, &mut cache, Some(&maps)).unwrap(), &with, "with");
    }
}

/// What the stock holds over the part after step `id`, where it says so.
fn held(t: &Timeline, id: &str) -> Option<Compared> {
    t.steps.iter().find(|went| went.step_id == id).unwrap().against.first().map(|a| a.held)
}

fn off(id: &str) -> Step {
    Step { suppressed: true, ..facing(id, 1.0) }
}

/// A step that reaches no part, one suppressed or cut beside it, holds what the
/// stock does as its own side sees the part, the place on that side's page: at a
/// slant, turned back from it, and at a slant whose step is suppressed, where the
/// part has no map, nothing at all.
#[test]
fn a_step_that_reaches_no_part_says_what_its_own_side_holds() {
    let _open = no_walls();
    let deep = pocket("deep", WIDE, 6.0);
    let steps = [vec![deep, off("first")], AT_30.faced(0.3), vec![off("at 30"), to("t0", 0.0), pocket("beside", DRAWN, 1.0), off("at 0"), to("t200", 200.0), off("at 200")]].concat();
    let (p, maps) = AT_30.all(steps);
    let t = run(&p, &maps);
    let at = |id: &str| held(&t, id).unwrap().cut_into.unwrap();
    assert_eq!((held(&t, "first"), held(&t, "at 30")), (held(&t, "deep"), held(&t, "f")));
    assert_eq!((held(&t, "beside"), held(&t, "at 0")), (held(&t, "t0"), held(&t, "t0")));
    assert_eq!((held(&t, "t200"), held(&t, "at 200")), (None, None));
    // The two pages are not one: the block's middle is 7.5 further back at 0.
    assert!((at("at 30").at[1] - end_cut(&t, 2).unwrap().at[1]).abs() < 0.01);
    assert!((at("at 30").at[1] - at("at 0").at[1]).abs() > 2.0, "{:?} {:?}", at("at 30"), at("at 0"));
}

/// The same with an edge up, in a list of quarter angles alone.
#[test]
fn a_step_that_reaches_no_part_says_what_its_own_edge_holds() {
    let block = Block { degrees: 90.0, middle: [32.0, 15.0, 0.0], round: false };
    let steps = vec![pocket("deep", WIDE, 7.0), to("t90", 90.0), pocket("back", BACK, block.depth() + 0.3), off("at 90"), to("t0", 0.0), off("at 0")];
    let (p, maps) = block.all(steps);
    let t = run(&p, &maps);
    assert!(t.models[0].turned.not_checked_on.is_empty() && t.models[0].turned.sides[1].angle.is_none());
    assert_eq!((held(&t, "at 90"), held(&t, "at 0")), (held(&t, "back"), held(&t, "t0")));
    let at = |id: &str| held(&t, id).unwrap().cut_into.unwrap().at;
    // An edge's page is 16.02 deep, and the block lies past that at 0.
    assert!(at("at 90")[1] < THICK && at("at 0")[1] > THICK + 10.0, "{:?} {:?}", at("at 90"), at("at 0"));
}
