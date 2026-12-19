//! On a coarse grid, a material 600 by 400 with cells of 0.35: a tab 3
//! wide and a web 1 wide are read whole, not a cell short along each edge.
//! And a part nearer the material's edge than the rim, held by the margin.

use super::joins::contour;
use super::*;
use crate::between::{JointKind, StillJoined, TabsHeld};
use crate::project::{Side, TabAt};

const BIG: [f64; 2] = [600.0, 400.0];

/// The part, 100 by 60, its outline.
const PART: [f64; 4] = [250.0, 170.0, 350.0, 230.0];

fn big_part() -> (PlacedModel, Vec<Triangle>) {
    (placed(1, [PART[0], PART[1]], [100.0, 60.0, T]), plate(100.0, 60.0, T))
}

/// Across the tab at X 275 on the part's near edge, from beyond the kerf
/// to the part.
const ACROSS: [f64; 4] = [270.0, 160.0, 280.0, 170.0];

/// The part contoured right through on side 1 with a tab 3 wide and 1
/// thick at a quarter and three quarters of its near and far edges; turned
/// about Y; a rebate `depth` deep across the near tab at X 275 on side 2,
/// or a pocket far off where there is none.
fn tabbed_big(rebate: Option<f64>) -> Timeline {
    let tabs = [0.25, 0.75, 2.25, 2.75].into_iter().map(|at| TabAt { shape: 18, ring: 0, at }).collect();
    let second = match rebate {
        Some(depth) => pocket("four", vec![17], depth),
        None => pocket("four", vec![19], 1.0),
    };
    let (p, maps) = sized(BIG[0], BIG[1], &[big_part()], vec![shape(18, PART), shape(17, ACROSS), shape(19, [20.0, 20.0, 40.0, 40.0])], vec![contour("round", vec![18], tabs), turn("t", Axis::Y), second]);
    let grid = Grid::of(&p).unwrap();
    assert!(grid.cell >= 0.3, "{grid:?}");
    run(&p, &maps)
}

fn held(t: &Timeline) -> &TabsHeld {
    t.steps[0].tabs_held.as_ref().expect("its tabs held")
}

#[test]
fn on_a_coarse_grid_a_tab_3_wide_is_whole() {
    let t = tabbed_big(None);
    let held = held(&t);
    assert_eq!((held.tabs, held.whole, held.gone), (4, 4, 0), "{held:#?}");
    assert!(t.steps[0].warnings.iter().all(|w| !w.starts_with("Nothing")), "{:?}", t.steps[0].warnings);
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (4, 4, 0, Some(1.0)), "{joined:#?}");
    assert!(joined.list.iter().all(|j| j.thickest == 1.0 && j.length > 4.0), "{joined:#?}");
}

#[test]
fn on_a_coarse_grid_a_tab_3_wide_thinned_is_said_with_what_is_left() {
    let t = tabbed_big(Some(0.6));
    let held = held(&t);
    assert_eq!((held.tabs, held.whole, held.gone), (4, 3, 0), "{held:#?}");
    let cut = &held.cut_into[0];
    assert_eq!((cut.left, cut.side, cut.step_id.as_deref()), (Some(0.4), Some(2), Some("four")), "{cut:?}");
    assert!((cut.at[0] - 275.0).abs() < 0.5, "{cut:?}");
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.thinnest), (4, 4, Some(0.4)), "{joined:#?}");
}

#[test]
fn on_a_coarse_grid_a_tab_3_wide_cut_away_is_warned_of() {
    let t = tabbed_big(Some(1.0));
    let held = held(&t);
    assert_eq!((held.tabs, held.whole, held.gone), (4, 3, 1), "{held:#?}");
    assert_eq!(t.steps[0].warnings.iter().filter(|w| w.starts_with("Nothing is left of 1 of its tabs")).count(), 1, "{:?}", t.steps[0].warnings);
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.thinnest), (3, 3, Some(1.0)), "{joined:#?}");
}

/// The part cut round from both faces to meet, but for a bar 1 wide across
/// the frame above it, which both faces cut short of each other: 0.36 of
/// it stands, and it is all that joins the part.
#[test]
fn on_a_coarse_grid_a_web_1_wide_is_what_joins_the_part() {
    let frame = vec![
        shape(20, [238.0, 158.0, 250.0, 242.0]),
        shape(21, [350.0, 158.0, 362.0, 242.0]),
        shape(22, [250.0, 158.0, 350.0, 170.0]),
        shape(23, [250.0, 230.0, 350.0, 242.0]),
        shape(24, [250.0, 230.0, 299.5, 242.0]),
        shape(25, [300.5, 230.0, 350.0, 242.0]),
        shape(26, [295.0, 230.0, 305.0, 242.0]),
    ];
    let (p, maps) = sized(
        BIG[0],
        BIG[1],
        &[big_part()],
        frame,
        vec![pocket("one", vec![20, 21, 22, 23], 3.0), turn("t", Axis::Y), pocket("bar", vec![26], 2.64), pocket("two", vec![20, 21, 22, 24, 25], 3.0)],
    );
    let t = run(&p, &maps);
    let part = &t.models[0];
    assert!(part.cut_loose.is_none());
    let joined = part.turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (1, 0, 1, Some(0.36)), "{joined:#?}");
    let bar = &joined.list[0];
    assert_eq!((bar.kind, bar.thickest), (JointKind::Other, 0.36), "{bar:?}");
    assert!(inside(bar.at, [299.0, 229.0, 301.0, 231.0]), "{bar:?}");
    // Along the part's edge: the bar, and the corners the tool leaves in the
    // rectangles on either side of it, which the bar's pocket thins too.
    assert!(bar.length > 0.6 && bar.length < 4.0, "{bar:?}");
    let left = part.turned.left_between.as_ref().expect("the bar is left between the sides");
    assert_eq!((left.places, left.thickest), (1, 0.36), "{left:?}");
    assert_eq!(left.last_cut.as_ref().map(|l| l.step_id.as_str()), Some("bar"));
}

/// A part 2 from every edge of the material, nearer than the rim, cut right
/// round three of its sides on side 1: the margin along the fourth holds
/// it, all the material there is beside it.
#[test]
fn a_part_nearer_the_edge_than_the_rim_is_held_by_the_margin() {
    let r = 3.175 / 2.0;
    let line = DesignRegion { open: true, outer: vec![[2.0 - r, 2.0], [2.0 - r, 58.0 + r], [118.0 + r, 58.0 + r], [118.0 + r, 2.0]], ..shape(30, [0.0, 0.0, 1.0, 1.0]) };
    let mut round = contour("round", vec![30], Vec::new());
    if let Task::Contour { tabs, side, .. } = &mut round.task {
        (*tabs, *side) = (false, Side::On);
    }
    let (p, maps) = material(&[(placed(1, [2.0, 2.0], [116.0, 56.0, T]), plate(116.0, 56.0, T))], vec![line], vec![round, turn("t", Axis::Y)]);
    let t = run(&p, &maps);
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_ne!(joined, &StillJoined::default(), "joined nowhere");
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (1, 0, 1, Some(T)), "{joined:#?}");
    let margin = &joined.list[0];
    assert!(margin.at[1] < 2.0 && (margin.length - 116.0).abs() < 3.0, "{margin:?}");
}
