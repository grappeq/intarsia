//! A hole cut into a part's face at a slant, by moves given to the stock: no
//! step at a slant takes shapes yet. The part has a square hole, 3 across, in a
//! face that lies tilted in the bar; an end mill of 1.5 is plunged beside the
//! hole's middle, 0.3 below its floor or to it, with the bar turned to bring the
//! face up. What the check says of the stretch and of the end is found as the
//! timeline finds it, from the stock after the plunge.

use crate::axis::tests::no_walls::no_walls;
use super::slant::*;
use super::slant_checked::*;
use super::*;
use crate::against::check_part;
use crate::axis::tests::slant::facing;
use crate::between::edge_maps::{give, EdgeMaps};
use crate::between::end::{ends, End};
use crate::between::laying::Laying;
use crate::sim::ToolProfile;
use crate::timeline::tests::stock_after;
use crate::turn::lyings;
use crate::views::tests::round::to;

/// A plate 9 by 7, 4 thick, a hole 3 square and 2 deep in the middle of its
/// top.
fn with_hole() -> Vec<Triangle> {
    let (outer, inner) = (rect(0.0, 0.0, 9.0, 7.0), rect(3.0, 2.0, 6.0, 5.0));
    let mut part = band(&outer, 4.0, &outer, 0.0);
    part.extend(band(&outer, 4.0, &inner, 4.0));
    part.extend(band(&inner, 2.0, &inner, 4.0));
    part.extend(cap(&inner, 2.0));
    part.extend(cap_down(&outer, 0.0));
    part
}

fn holed(degrees: f64, middle: [f64; 3], past: f64) {
    let why = format!("{degrees}, {past} past");
    // One mm off the top, which reaches no part of the block, and turned back.
    let steps = vec![to("t", degrees), facing("f", 1.0), to("t0", 0.0)];
    let (part, placed) = tilted(&with_hole(), 23.0, degrees, middle, [DEEP, THICK]);
    let (p, mut maps) = holding(held_free(steps), &part, &placed);
    give(&mut maps, &p, &part, &placed);
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
    assert!(t.models[0].turned.sides[1].end.unwrap().cut_into.is_none(), "{why}");

    let own = maps.find(&placed, Laying::of(&p).unwrap().first(), THICK).unwrap();
    let checked = [(1, "part", own)];
    let given = EdgeMaps::given(&p, Some(&maps), &checked);
    let mut seen = Seen::default();
    let kept = crate::between::seen(&mut seen, &p, &checked, &given);
    let sides = kept.sides(&checked);
    let now = sides.stretch(1);
    let map = sides.list(1)[0].2;

    // The plunge, on the page of the bar at the slant.
    let [_, wide, high] = lyings(&p)[1].size_in(&p);
    let [across, above] = seen_at(degrees, middle);
    let hole = [middle[0] + 0.2, across + wide / 2.0 - 0.1];
    let floor = above - high / 2.0;
    let mut stock = (*stock_after(&cache, &p, 1).unwrap()).clone();
    let before = crate::against::heights_over(&stock.map, map);
    assert!(stock.map.cut(&ToolProfile::flat(1.5), [hole[0], hole[1], 1.0], [hole[0], hole[1], floor - past]));
    let area = std::f64::consts::PI * 0.75 * 0.75;
    let is_said = |found: Option<crate::against::Found>, whose: &str| {
        if past == 0.0 {
            assert_eq!(found, None, "{why}, {whose}");
            return;
        }
        let found = found.unwrap_or_else(|| panic!("{why}, {whose}: not said"));
        assert!((found.most - past).abs() < 1e-3 && (found.area - area).abs() < 0.3, "{why}, {whose}: {found:?}");
        assert!((found.at[0] - hole[0]).abs() < 0.1 && (found.at[1] - hole[1]).abs() < 0.1, "{why}, {whose}: {found:?}, not {hole:?}");
    };
    // On the step, as `Pass::check` asks it.
    let (held, took) = check_part(&stock.map, map, t.smallest, &[], Some(&before), None, |_, _, _| {});
    let (held, took) = sides.drawn(now, held, took);
    is_said(took, "the step");
    is_said(held.cut_into, "the stock after it");

    // At the end, the bar turned back: read as it stood at the slant.
    stock.turn_to(lyings(&p)[2], [60.04, DEEP, THICK], 1);
    let first = crate::between::first_face(&stock);
    let asked = crate::asked::Asked::default();
    let end = End { project: &p, stock: &stock, first: &first, steps: &t.steps, files: &t.files, asked: &asked, smallest: t.smallest };
    let part = ends(&mut Seen::default(), 1, &sides, end).part(0);
    is_said(part.sides[1].end.unwrap().cut_into, "the end");
    assert!(part.not_checked_on.is_empty() && !part.sides[1].not_checked);
}

#[test]
fn a_hole_at_30_too_deep_is_said_and_one_to_its_depth_is_not() {
    let _open = no_walls();
    for past in [0.3, 0.0] {
        holed(30.0, [43.0, 15.0, 0.0], past);
    }
}

#[test]
fn a_hole_on_the_far_side_too_deep_is_said_and_one_to_its_depth_is_not() {
    let _open = no_walls();
    for past in [0.3, 0.0] {
        holed(210.0, [43.0, -15.0, 0.0], past);
        holed(292.5, [24.0, -9.0, 1.0], past);
    }
}
