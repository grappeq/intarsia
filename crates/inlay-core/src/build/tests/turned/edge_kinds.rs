//! A part, and a step, with webs of both kinds once an edge has been cut
//! (`docs/design/setups-plan.md`, slice 5c): between two faces, and against an
//! edge's cut. And what is perhaps cut through at a cell that is not the least.

use super::edge_web::{board, left, milled, on_front, pentagon, pocket, run, stops, FRONT, TO_PLATE};
use super::through_a_list::{turn, WHOLE};
use crate::geom::fixtures::rect;
use crate::project::{DesignRegion, Project, Step};
use crate::turn::Axis;

/// The shape off the hole, against the plate's left side.
const BESIDE: u32 = 1;

fn of(id: &str, shapes: Vec<u32>, depth: f64) -> Step {
    Step { region_ids: shapes, ..pocket(id, depth) }
}

/// A flat hole from the front edge, its roof 5.4 from the face first up, the
/// pentagon over it; and beside it a shape cut `under` deep from underneath.
/// The material lies as it first did at the end.
fn both(under: f64) -> Project {
    let mut p = board(WHOLE, pentagon(), &[rect(17.0, 6.0, 30.0, 10.6)], &[]);
    let regions = &mut p.design.as_mut().unwrap().regions;
    regions.push(DesignRegion { id: BESIDE, outer: vec![[10.0, 14.0], [4.0, 15.0], [3.0, 21.0], [10.0, 23.0]], ..regions[0].clone() });
    p.steps = on_front(vec![milled("mill", FRONT, TO_PLATE)]);
    p.steps.extend([turn("over", Axis::X, 180), of("under", vec![BESIDE], under), turn("back", Axis::X, 180)]);
    p
}

/// A step short of both is warned of both, and keeps as its data the one a
/// greater depth meets, whichever kind it is.
#[test]
fn a_step_short_of_both_kinds_keeps_the_one_a_greater_depth_meets() {
    for (under, short_by, meets, of_edge) in [(10.4, 0.6, 5.6, false), (10.8, 0.2, 5.4, true)] {
        let mut p = both(under);
        p.steps.push(of("above", vec![0, BESIDE], 5.0));
        let t = run(&p);
        let numbers = crate::turn::side_numbers(&p);
        let of_under = numbers[p.steps.iter().position(|s| s.id == "under").unwrap()];
        let said = stops(&t, "above");
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].starts_with(&format!("Stops {} mm short of the cut from {}", short_by, crate::turn::side_name(of_under))), "{said:?}");
        assert_eq!(said[1], "Stops 0.4 mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of 5.4 mm meets it.");
        let short = t.steps.last().unwrap().short_of.as_ref().unwrap();
        assert_eq!((short.meets, short.from_side), (meets, if of_edge { 2 } else { of_under }), "{under}: {short:?}");
        assert_eq!(short.said_to, of_edge.then_some(0.05), "{under}");
    }
}

/// A part with both kinds of place gives its thickest, of either, with the
/// place, the sides and the step of it; and beside it the least against an
/// edge's cut, with its own.
#[test]
fn a_part_with_both_kinds_gives_the_thickest_and_the_least_against_an_edge() {
    for (faces, edge) in [(0.2, 3.0), (3.0, 0.2)] {
        let mut p = both(10.8);
        p.steps.extend([of("beside", vec![BESIDE], 5.2 - faces), of("onto", vec![0], 5.4 - edge)]);
        let t = run(&p);
        let web = left(&t);
        let why = format!("{web:?}");
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(web.places == 2 && near(web.thickest, 3.0) && near(web.thinnest.unwrap(), edge), "{why}");
        assert_eq!((web.said_to, web.perhaps_cut_through), (Some(0.05), false), "{why}");
        let against = web.largest.iter().find(|w| w.thinnest.is_some()).unwrap();
        let between = web.largest.iter().find(|w| w.thinnest.is_none()).unwrap();
        assert!(near(between.thickest, faces) && between.said_to.is_none(), "{why}");
        // What is of an edge's end alone is not given between two faces.
        assert_eq!((between.thickest_at, between.thickest_said_to), (None, None), "{why}");
        let json = serde_json::to_value(between).unwrap();
        assert!(json.get("thickestAt").is_none() && json.get("thickestSaidTo").is_none(), "{json}");
        assert_eq!((against.thickest_said_to, web.thickest_said_to), (Some(0.05), (faces < edge).then_some(0.05)), "{why}");
        let thick = if faces > edge { between } else { against };
        assert_eq!((web.at, web.between, &web.last_cut), (thick.at, thick.between, &thick.last_cut), "{why}");
        assert_eq!(web.last_cut.as_ref().unwrap().step_id, if faces > edge { "beside" } else { "onto" }, "{why}");
        assert_eq!(web.thinnest_at, Some(against.at), "{why}");
        assert!(web.at[0] < 10.1 || faces < edge, "{why}");
    }
}

/// Two flat holes from the front edge 0.1 apart, said to 0.1; over part of the
/// upper a pocket that leaves 0.07, said to 0.05. The least is not perhaps cut
/// through, but beside it the 0.1 is: so is the place, and the part says so.
#[test]
fn a_place_is_perhaps_cut_through_where_any_of_its_cells_is() {
    for (apart, perhaps) in [(0.1, true), (0.15, false)] {
        let mut p = board(WHOLE, pentagon(), &[rect(17.0, 7.0, 30.0, 10.6), rect(17.0, 3.0, 30.0, 7.0 - apart)], &[]);
        p.steps = on_front(vec![milled("high", FRONT, TO_PLATE), milled("low", FRONT + 1, TO_PLATE)]);
        p.steps.push(pocket("above", 5.33));
        let web = left(&run(&p)).clone();
        let place = &web.largest[0];
        assert_eq!((web.places, web.thinnest, web.said_to), (1, Some(0.07), Some(0.05)), "{web:?}");
        assert_eq!((place.thinnest, place.said_to, place.perhaps_cut_through), (Some(0.07), Some(0.05), perhaps), "{web:?}");
        assert_eq!(web.perhaps_cut_through, perhaps, "{web:?}");
        // The thickest stands between the round corners the bit leaves at the
        // holes' sides: of both their cuts, and said to both its ends.
        assert!(web.thickest > 2.0 && web.at[0] > 29.0, "{web:?}");
        assert_eq!((web.between, web.last_cut.is_none(), place.between), ([2, 2], true, [2, 3]), "{web:?}");
        assert_eq!((web.thickest_said_to, place.thickest_said_to, place.thickest_at), (Some(0.1), Some(0.1), Some(web.at)), "{web:?}");
        assert_ne!(web.thinnest_at, Some(web.at), "{web:?}");
        assert_eq!(serde_json::to_value(&web).unwrap().get("perhapsCutThrough").is_some(), perhaps);
    }
}
