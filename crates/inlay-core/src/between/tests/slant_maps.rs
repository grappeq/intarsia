//! The maps a part has for the slants its list cuts on: which are wanted,
//! their keys, and that they lie on the bar as it is seen there.

use crate::axis::tests::no_walls::no_walls;
use super::slant::*;
use super::slant_checked::*;
use super::*;
use crate::axis::tests::round::round_bar;
use crate::axis::tests::run::BACK;
use crate::axis::tests::slant::facing;
use crate::between::edge_maps::{edge_key, edge_lies, give, keys, lacking};
use crate::between::laying::Laying;
use crate::between::slant_maps::lyings_cut_on;
use crate::timeline::tests::maps_of;
use crate::turn::tests::pocket;
use crate::turn::{lyings, Lying};
use crate::views::tests::round::to;

/// The keys of the block of `slant` in a list of the steps.
fn keys_of(steps: Vec<Step>) -> Vec<String> {
    let p = with_part([9.0, 7.0, 9.0], 17.0, 2.0, steps).0;
    keys(&p, &p.design.as_ref().unwrap().models[0])
}

/// A map for each slant a step cuts on, once, among those for the edges in the
/// order of the list; two a thousandth of a degree apart are two; one where no
/// step cuts, and one whose step is suppressed, wants none.
#[test]
fn each_slant_a_step_cuts_on_wants_a_map_of_its_own() {
    let mut off = facing("off", 1.0);
    off.suppressed = true;
    let steps = vec![
        facing("a", 1.0),
        to("t30", 30.0),
        facing("b", 1.0),
        to("t90", 90.0),
        pocket("c", BACK, 1.0),
        to("beside", 30.001),
        facing("d", 1.0),
        to("passed", 60.0),
        to("t45", 45.0),
        off,
        to("again", 390.0),
        facing("e", 1.0),
    ];
    let p = held_free(steps.clone());
    let lying = lyings(&p);
    assert_eq!(lyings_cut_on(&p), [lying[1], lying[3], lying[5]]);
    assert_eq!(edge_lies(&p), [lying[3].lie().unwrap()]);
    let all = keys_of(steps);
    assert_eq!(all.len(), 3);
    assert!(all[0].contains("|to 30.0|") && !all[1].contains("|to ") && all[2].contains("|to 30.001|"), "{all:?}");
}

/// The keys of a list of quarter angles, and of the edge of a list with a
/// slant, are the ones they were, to the letter; a slant beside an edge is
/// another.
#[test]
fn the_keys_of_the_edges_are_the_ones_they_were() {
    let quarter = with_part([9.0, 7.0, 9.0], 17.0, 2.0, vec![to("t", 90.0), pocket("c", BACK, 1.0)]).0;
    let placed = quarter.design.as_ref().unwrap().models[0].clone();
    let lie = lyings(&quarter)[0].lie().unwrap();
    let size = [60.04, DEEP, THICK];
    let key = edge_key(&placed, Grid::of(&quarter).unwrap(), size, lie);
    assert_eq!(keys(&quarter, &placed), [key.clone()]);
    let tail = "|lie [[1, 0, 0], [0, 0, -1], [0, 1, 0]]|size [4633646696110353285, 4631393488921784484, 4625202446809033605]";
    assert!(key.ends_with(tail), "{key}");
    let slanted = with_part([9.0, 7.0, 9.0], 17.0, 2.0, vec![to("t", 90.0), pocket("c", BACK, 1.0), to("s", 90.001), facing("f", 1.0)]).0;
    let both = keys(&slanted, &placed);
    assert_eq!(both[0], edge_key(&placed, Laying::of(&slanted).unwrap().first(), size, lie) + "|laid from the axis");
    assert!(both.len() == 2 && both[1].contains("|to 90.001|"), "{both:?}");
}

/// A round bar and a square one as wide are two, though both begin on one grid.
#[test]
fn a_round_bar_and_a_square_one_do_not_share_a_map() {
    let round = round_bar(20.0, Vec::new(), vec![to("t", 30.0), facing("f", 1.0)]);
    let mut square = round.clone();
    square.base.held.bar_mut().unwrap().shape = crate::axis::BarShape::Rectangular;
    let placed = placed(1, [10.0, 8.0], [9.0, 4.0, 3.0]);
    let of = |p: &Project| keys(p, &placed);
    assert_eq!((of(&round).len(), of(&square).len()), (1, 1));
    assert_ne!(of(&round), of(&square));
}

/// A block's map for a slant lies where the block does: its top, tilted to be
/// level there, at its height below the highest the bar reaches, over its own
/// middle across, on the stock's grid; in a round bar as well, whose box turned
/// is wider than it is.
#[test]
fn the_map_of_a_slant_is_where_the_part_lies_in_the_bar() {
    let round = || round_bar(24.13, Vec::new(), Vec::new());
    let cases = [
        (held_free(Vec::new()), [DEEP, THICK], 30.0, [43.0, 15.0, 0.0]),
        (held_free(Vec::new()), [DEEP, THICK], 247.125, [20.0, -6.0, -1.5]),
        (round(), [24.13; 2], 45.0, [30.0, 2.5, 2.0]),
        (round(), [24.13; 2], 210.0, [30.0, -3.0, 1.0]),
    ];
    for (mut p, bar, degrees, middle) in cases {
        p.steps = vec![to("t", degrees), facing("f", 1.0)];
        let (part, placed) = tilted(&plate(9.0, 7.0, 4.0), 17.0, degrees, middle, bar);
        let (p, mut maps) = holding(p, &part, &placed);
        assert!(lacking(&maps, &p, &placed));
        give(&mut maps, &p, &part, &placed);
        assert!(!lacking(&maps, &p, &placed));
        let map = maps.get(&keys(&p, &placed)[0]).unwrap();
        assert_eq!(map.grid(), Laying::of(&p).unwrap().at(lyings(&p)[0]));
        let [_, wide, high] = lyings(&p)[0].size_in(&p);
        let [across, above] = seen_at(degrees, middle);
        let (mut cells, mut sum) = (0.0, [0.0; 2]);
        for (ix, iy, cell) in map.cells() {
            let Some(top) = cell.top else { continue };
            // Its top is level there, and nothing of it stands beside it.
            assert!((f64::from(top) - (above + 2.0 - high / 2.0)).abs() < 1e-4 && !cell.sloped, "{degrees}: {top}");
            let at = map.grid().centre(ix, iy);
            (cells, sum) = (cells + 1.0, [sum[0] + at[0], sum[1] + at[1]]);
        }
        let area = cells * map.grid().cell * map.grid().cell;
        assert!((area - 63.0).abs() < 1.0, "{degrees}: {area}");
        let [x, y] = sum.map(|v| v / cells);
        assert!((x - middle[0]).abs() < 0.02 && (y - across - wide / 2.0).abs() < 0.02, "{degrees}: {x} {y}");
    }
}

/// One whose triangles have no numbers is refused for the slant, and lacks
/// nothing more.
#[test]
fn a_part_with_no_map_for_a_slant_is_refused() {
    let _open = no_walls();
    let p = with_part([9.0, 7.0, 9.0], 17.0, 2.0, vec![to("t", 30.0), facing("f", 1.0)]).0;
    let placed = &p.design.as_ref().unwrap().models[0];
    let mut maps = maps_of(&p, &[(1, plate(9.0, 7.0, 9.0))]);
    give(&mut maps, &p, &[[[f64::NAN; 3]; 3]], placed);
    assert!(!lacking(&maps, &p, placed) && maps.len() == 1);
    assert!(maps.why_none(&keys(&p, placed)[0]).is_some());
    assert_eq!(went(&p, &maps).models[0].turned.not_checked_on, [2]);
    assert!(matches!(lyings(&p)[0], Lying::Slant(_)));
}
