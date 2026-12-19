//! What still joins a part after the last step: the brass case with tabs,
//! a part cut right round from both sides, and one with nothing cut round.

use super::*;
use crate::project::{Setup, Side, TabAt, TabsBy};
use crate::between::{JointKind, StillJoined};

/// The long sides of the brass plate, and the material beyond its ends:
/// contoured outside, the kerf runs the whole width of the material along
/// both long sides, and off it at the ends.
pub(super) const LONG: [f64; 4] = [0.0, 10.0, 120.0, 50.0];

/// Tabs 3 wide and 1 thick.
pub(super) fn tab_setup() -> Setup {
    Setup { tab_width: 3.0, tab_thickness: 1.0, ..Setup::default() }
}

/// A contour right through, outside the shapes `regions`, with tabs put by
/// hand at `tabs_at` (or laid by spacing where there are none), 3 wide
/// and 1 thick.
pub(super) fn contour(id: &str, regions: Vec<u32>, tabs_at: Vec<TabAt>) -> Step {
    let by = if tabs_at.is_empty() { TabsBy::Spacing } else { TabsBy::Hand };
    let mut c = crate::turn::tests::step(
        id,
        regions,
        Task::Contour {
            tabs: true,
            tabs_by: by,
            tabs_at,
            tabs_free: Vec::new(),
            side: Side::Outside,
            depth: None,
            start_depth: 0.0,
            tool_id: Some("t-endmill".into()),
        },
    );
    c.setup = Some(tab_setup());
    c
}

/// Two tabs on each long side of [`LONG`], at X 30 and X 90.
pub(super) fn long_tabs() -> Vec<TabAt> {
    [0.25, 0.75, 2.25, 2.75].into_iter().map(|at| TabAt { shape: 16, ring: 0, at }).collect()
}

/// Across the tab at X 30 on the plate's near long side, from beyond the
/// kerf to the plate's edge: off the plate.
pub(super) const REBATE: [f64; 4] = [25.0, 2.0, 35.0, 10.0];

/// The brass case with the long sides contoured right through on side 1,
/// four tabs put by hand, and side 2 at `second`; with a pocket `rebate`
/// deep across one tab on side 2 after it, where there is one.
pub(super) fn tabbed(about: Axis, second: f64, rebate: Option<f64>) -> (Project, Maps) {
    let mut steps = vec![
        pocket("one", vec![10, 11], 3.0),
        contour("long", vec![16], long_tabs()),
        turn("t", about),
        pocket("two", vec![10, 11], second),
    ];
    steps.extend(rebate.map(|depth| pocket("four", vec![17], depth)));
    material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate(100.0, 40.0, T))],
        vec![shape(10, LEFT), shape(11, RIGHT), shape(16, LONG), shape(17, REBATE)],
        steps,
    )
}

/// The places of a part, as kinds with their thickest and thinnest.
fn kinds(joined: &StillJoined) -> Vec<(JointKind, f64, f64)> {
    joined.list.iter().map(|j| (j.kind, j.thickest, j.thinnest)).collect()
}

fn joins_the_brass_plate_with_its_webs(about: Axis) {
    let (p, maps) = tabbed(about, 2.64, None);
    let t = run(&p, &maps);
    let part = &t.models[0];
    assert!(part.cut_loose.is_none());
    let joined = part.turned.still_joined.as_ref().expect("what still joins");
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest, joined.more), (6, 4, 2, Some(0.36), 0), "{joined:#?}");
    let mut found = kinds(joined);
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(found[..2], [(JointKind::Other, 0.36, 0.36); 2], "{joined:#?}");
    assert_eq!(found[2..], [(JointKind::Tab, 1.0, 1.0); 4], "{joined:#?}");
    for joint in &joined.list {
        match joint.kind {
            // Along the plate's ends, 40 long.
            JointKind::Other => {
                assert!(inside(joint.at, [9.0, 10.0, 10.0, 50.0]) || inside(joint.at, [110.0, 10.0, 111.0, 50.0]), "{joint:?}");
                assert!((joint.length - 40.0).abs() < 0.5, "{joint:?}");
                assert!(joint.tab.is_none());
            }
            // On the long sides, as long along the edge as the strip the
            // tool lifted over: 3 and the tool's diameter.
            JointKind::Tab => {
                let tab = joint.tab.as_ref().unwrap();
                assert_eq!((tab.step_id.as_str(), tab.as_cut, tab.left, tab.cut_into_from), ("long", 1.0, 1.0, None), "{joint:?}");
                assert!([30.0, 90.0].iter().any(|x| (joint.at[0] - x).abs() < 0.5), "{joint:?}");
                assert!((joint.at[1] - 9.95).abs() < 0.2 || (joint.at[1] - 50.05).abs() < 0.2, "{joint:?}");
                assert!(joint.length > 5.0 && joint.length < 6.3, "{joint:?}");
            }
        }
    }
    // The webs are still left between the sides; the tabs are not.
    let left = part.turned.left_between.as_ref().expect("the webs");
    assert_eq!((left.places, left.thickest), (2, 0.36));
    // Said in the part's JSON.
    let json = serde_json::to_value(part).unwrap();
    assert_eq!(json["stillJoined"]["places"], 6);
    let tab = json["stillJoined"]["list"].as_array().unwrap().iter().find(|j| j["kind"] == "tab").unwrap().clone();
    assert_eq!((tab["stepId"].as_str(), tab["asCut"].as_f64()), (Some("long"), Some(1.0)));
    assert!(tab.get("cutIntoFrom").is_none(), "{tab}");
}

#[test]
fn the_brass_plate_with_tabs_is_joined_by_its_4_tabs_and_2_webs_about_y() {
    joins_the_brass_plate_with_its_webs(Axis::Y);
}

#[test]
fn the_brass_plate_with_tabs_is_joined_by_its_4_tabs_and_2_webs_about_x() {
    joins_the_brass_plate_with_its_webs(Axis::X);
}

/// Side 2 cut to meet side 1, or past it: only the tabs join.
fn joined_by_its_tabs_alone_at(second: f64) {
    let (p, maps) = tabbed(Axis::Y, second, None);
    let t = run(&p, &maps);
    let part = &t.models[0];
    assert_eq!(part.turned.left_between, None, "{second}");
    let joined = part.turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (4, 4, 0, Some(1.0)), "{second}: {joined:#?}");
    assert!(joined.list.iter().all(|j| j.kind == JointKind::Tab && j.thickest == 1.0));
}

#[test]
fn side_2_cut_to_3_leaves_the_plate_on_its_4_tabs() {
    joined_by_its_tabs_alone_at(3.0);
}

#[test]
fn side_2_cut_to_3_1_leaves_the_plate_on_its_4_tabs() {
    joined_by_its_tabs_alone_at(3.1);
}

/// A material of a size that is not a whole number of the grid's cells.
fn odd_material(parts: &[(PlacedModel, Vec<Triangle>)], shapes: Vec<DesignRegion>, steps: Vec<Step>) -> (Project, Maps) {
    let (mut p, _) = material(parts, shapes.clone(), steps.clone());
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (W + 0.03, H + 0.03);
    let grid = Grid::of(&p).unwrap();
    assert!((grid.nx as f64 * grid.cell - W - 0.03).abs() > 1e-3 && (grid.ny as f64 * grid.cell - H - 0.03).abs() > 1e-3, "{grid:?}");
    let mut maps = Maps::default();
    for (placed, triangles) in parts {
        maps.keep(ModelMap::new(triangles, placed, grid, T).unwrap()).unwrap();
    }
    (p, maps)
}

/// A contour outside the plate half the depth from each side, the two cuts
/// meeting: the plate is joined nowhere, and cut loose.
fn cut_right_round_from_both_sides(about: Axis) {
    let half = |id: &str| {
        let mut c = contour(id, vec![18], Vec::new());
        if let Task::Contour { tabs, depth, .. } = &mut c.task {
            (*tabs, *depth) = (false, Some(T / 2.0));
        }
        c
    };
    let (p, maps) = odd_material(
        &[(placed(1, [30.0, 15.0], [50.0, 25.0, T]), plate(50.0, 25.0, T))],
        vec![shape(18, [30.0, 15.0, 80.0, 40.0])],
        vec![half("one"), turn("t", about), half("two")],
    );
    let t = run(&p, &maps);
    let part = &t.models[0];
    assert_eq!(part.turned.still_joined, Some(StillJoined::default()), "{about:?}");
    assert_eq!(part.cut_loose.as_ref().map(|l| l.step_id.as_str()), Some("two"), "{about:?}");
    let json = serde_json::to_value(part).unwrap();
    assert_eq!((json["stillJoined"]["places"].as_u64(), json["stillJoined"]["list"].as_array().map(Vec::len)), (Some(0), Some(0)));
}

#[test]
fn a_part_cut_right_round_half_from_each_side_is_joined_nowhere_about_y() {
    cut_right_round_from_both_sides(Axis::Y);
}

#[test]
fn a_part_cut_right_round_half_from_each_side_is_joined_nowhere_about_x() {
    cut_right_round_from_both_sides(Axis::X);
}

/// As [`cut_right_round_from_both_sides`], with tabs laid by spacing on the
/// cut from side 1: the plate hangs on them alone, not cut loose, and the
/// sliver the mirror's half cell leaves along the rest of the cut joins
/// nothing.
fn held_by_tabs_cut_half_from_each_side(about: Axis) {
    let half = |id: &str, tabs: bool| {
        let mut c = contour(id, vec![18], Vec::new());
        if let Task::Contour { tabs: on, depth, .. } = &mut c.task {
            (*on, *depth) = (tabs, Some(T / 2.0));
        }
        c
    };
    let (p, maps) = odd_material(
        &[(placed(1, [30.0, 15.0], [50.0, 25.0, T]), plate(50.0, 25.0, T))],
        vec![shape(18, [30.0, 15.0, 80.0, 40.0])],
        vec![half("one", true), turn("t", about), half("two", false)],
    );
    let t = run(&p, &maps);
    let laid = t.steps[0].part.as_deref().unwrap().as_ref().unwrap().tabs.len();
    assert!(laid >= 3, "{laid}");
    let part = &t.models[0];
    assert!(part.cut_loose.is_none(), "{about:?}");
    let joined = part.turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others), (laid, laid, 0), "{about:?}: {joined:#?}");
    assert!(joined.list.iter().all(|j| j.thickest == 1.0 && j.thinnest == 1.0), "{joined:#?}");
}

#[test]
fn a_part_cut_half_from_each_side_hangs_on_its_tabs_alone_about_y() {
    held_by_tabs_cut_half_from_each_side(Axis::Y);
}

#[test]
fn a_part_cut_half_from_each_side_hangs_on_its_tabs_alone_about_x() {
    held_by_tabs_cut_half_from_each_side(Axis::X);
}

/// As thick as the material, with nothing cut round it: joined all round,
/// one place of other material, as thick as the material.
#[test]
fn a_part_with_nothing_cut_round_it_is_joined_all_round() {
    let (p, maps) = material(
        &[(placed(1, [30.0, 15.0], [50.0, 25.0, T]), plate(50.0, 25.0, T))],
        vec![shape(10, LEFT), shape(11, RIGHT)],
        vec![pocket("one", vec![10], 1.0), turn("t", Axis::Y), pocket("two", vec![11], 1.0)],
    );
    let t = run(&p, &maps);
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (1, 0, 1, Some(T)), "{joined:#?}");
    let all = &joined.list[0];
    assert_eq!((all.kind, all.thickest), (JointKind::Other, T));
    // All round: the plate's outline, 150 long, to a cell or two.
    assert!((all.length - 150.0).abs() < 1.0, "{all:?}");
}
