//! What the turn says of the locator holes its files are measured from.

use super::*;
use crate::sim::ProblemKind;

/// What the turn `id` says of its locator holes.
fn said_of(p: &Project, id: &str) -> Vec<String> {
    let t = through(p);
    went(&t, id).problems.iter().filter(|s| s.kind == ProblemKind::Locator).map(|s| s.message.clone()).collect()
}

/// Locator holes at shapes 2 and 3, `depth` deep or right through, then
/// `steps`, then a turn about Y measured from hole 2, with 3 the second.
fn holes(depth: Option<f64>, steps: Vec<Step>) -> Project {
    let mut l = locate("l", vec![2, 3], With::Probe, "t-d6");
    let Task::Locate(locate) = &mut l.task else { panic!() };
    locate.depth = depth;
    let mut list = vec![l];
    list.extend(steps);
    list.push(turned("t", Axis::Y, 2, Some(3)));
    list.push(pocket("b", 0, 1.0));
    plate(list)
}

#[test]
fn a_locator_hole_right_through_is_found_and_nothing_is_said() {
    assert_eq!(said_of(&holes(None, Vec::new()), "t"), Vec::<String>::new());
    // Nor with an end mill that clears it.
    let mut p = holes(None, Vec::new());
    let Task::Locate(l) = &mut p.steps[0].task else { panic!() };
    l.tool_id = Some("t-endmill".into());
    assert_eq!(said_of(&p, "t"), Vec::<String>::new());
}

#[test]
fn a_blind_locator_hole_is_not_open_on_the_side_the_turn_brings_up() {
    let said = said_of(&holes(Some(3.0), Vec::new()), "t");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("The locator hole, of shape 2, which the files after this turn are measured from, is not open on side 2, now up: it is cut blind from another side, cut away, or not cut above the turn."), "{said:?}");
    assert!(said[1].starts_with("The second locator hole, of shape 3,"), "{said:?}");
    // Said on the turn, at its line 0, as a stand of material is.
    let t = through(&holes(Some(3.0), Vec::new()));
    assert!(went(&t, "t").problems.iter().filter(|s| s.kind == ProblemKind::Locator).all(|s| s.line == 0));
    assert_eq!(ProblemKind::Locator.name(), "locator");
}

/// Two turns about Y: side 3 is the face side 1 cut, with its files
/// measured from hole 2, cut `depth` deep from side 1, after `steps`.
fn on_side_3(depth: f64, steps: Vec<Step>) -> Project {
    let mut l = locate("l", vec![2], With::Probe, "t-d6");
    let Task::Locate(locate) = &mut l.task else { panic!() };
    locate.depth = Some(depth);
    let mut list = vec![l];
    list.extend(steps);
    list.push(turn("t", Axis::Y));
    list.push(turned("u", Axis::Y, 2, None));
    list.push(pocket("b", 0, 1.0));
    plate(list)
}

#[test]
fn a_blind_hole_the_side_up_cut_is_found_where_it_stands_deep_enough() {
    assert_eq!(said_of(&on_side_3(3.0, Vec::new()), "u"), Vec::<String>::new());
}

#[test]
fn a_locator_hole_too_shallow_to_probe_is_said() {
    let said = said_of(&on_side_3(1.5, Vec::new()), "u");
    assert_eq!(said.len(), 1, "{said:?}");
    // 1.5 mm at full width, and a little more where the drill's point
    // reaches inside the hole's edge.
    assert!(said[0].starts_with("The locator hole, of shape 2, has only 1.5"), "{said:?}");
    assert!(said[0].ends_with(" mm of material standing round it on side 3, now up, within 2 mm of its edge, less than the 2 mm it needs: it is cut away round it, from this side or the other, or too shallow to find with the probe."), "{said:?}");
}

#[test]
fn a_locator_hole_cut_away_round_it_is_said() {
    // A pocket over the hole, deeper than it: nothing stands round it.
    let said = said_of(&on_side_3(3.0, vec![pocket("a", 6, 4.0)]), "u");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("is not open on side 3"), "{said:?}");
    // Shallower than it: a wall of 1 mm stands.
    let said = said_of(&on_side_3(3.0, vec![pocket("a", 6, 2.0)]), "u");
    assert!(said.len() == 1 && said[0].contains("has only 1.0"), "{said:?}");
    // Cut after the turn that names it, the pocket is not seen at the turn.
    let mut p = on_side_3(3.0, Vec::new());
    p.steps.push(pocket("late", 6, 4.0));
    assert_eq!(said_of(&p, "u"), Vec::<String>::new());
}

#[test]
fn a_turn_whose_hole_cannot_be_found_says_nothing_of_it_on_the_stock() {
    // The files after it say why they cannot be measured from it.
    let mut p = holes(None, Vec::new());
    p.steps[0].suppressed = true;
    assert_eq!(said_of(&p, "t"), Vec::<String>::new());
    let t = through(&p);
    let file = t.files.iter().find(|f| f.step_ids.contains(&"b".to_string())).unwrap();
    assert!(!file.complete && !went(&t, "b").errors.is_empty());
}

/// A locator hole of 6 mm drawn at `at`, shape 7, cut right through first,
/// then `steps`, then a turn about Y measured from it alone.
fn one_hole(at: [f64; 2], steps: Vec<Step>) -> Project {
    let mut list = vec![locate("l", vec![7], With::Probe, "t-d6")];
    list.extend(steps);
    list.push(turned("t", Axis::Y, 7, None));
    list.push(pocket("b", 0, 1.0));
    let mut p = plate(list);
    p.design.as_mut().unwrap().regions.push(circle(7, at, 3.0));
    p
}

#[test]
fn a_locator_hole_too_near_the_edge_of_the_stock_is_said() {
    // Its centre 3.5 mm from the left edge: 0.5 mm stands between it and
    // the edge, on the right once turned about Y.
    assert_eq!(
        said_of(&one_hole([3.5, 20.0], Vec::new()), "t"),
        vec!["The locator hole, of shape 7, comes within 0.5 mm of the edge of the stock on side 2, now up: it needs 2 mm of material all round it, and past the edge there is none.".to_string()]
    );
    // 5 mm from it, 2 mm stands: enough.
    assert_eq!(said_of(&one_hole([5.0, 20.0], Vec::new()), "t"), Vec::<String>::new());
    // Near the back edge, which a turn about Y leaves where it is.
    let said = said_of(&one_hole([30.0, 36.0], Vec::new()), "t");
    assert!(said.len() == 1 && said[0].contains("comes within 1 mm of the edge of the stock"), "{said:?}");
    // Over the edge.
    let said = said_of(&one_hole([2.0, 20.0], Vec::new()), "t");
    assert!(said.len() == 1 && said[0].contains("of shape 7, runs off the edge of the stock on side 2"), "{said:?}");
}

#[test]
fn a_locator_hole_right_through_material_thinned_round_it_from_the_other_side_is_said() {
    // Shape 6, a rectangle round hole 2, pocketed from side 1 5.5 mm deep in
    // the 6 mm stock: once turned, the top round the hole stands whole, but
    // 0.5 mm of material is all there is under it.
    assert_eq!(
        said_of(&holes(None, vec![pocket("a", 6, 5.5)]), "t"),
        vec!["The locator hole, of shape 2, has only 0.5 mm of material standing round it on side 2, now up, within 2 mm of its edge, less than the 2 mm it needs: it is cut away round it, from this side or the other, or too shallow to find with the probe.".to_string()]
    );
    // 3 mm deep, 3 mm is left: enough.
    assert_eq!(said_of(&holes(None, vec![pocket("a", 6, 3.0)]), "t"), Vec::<String>::new());
}

#[test]
fn a_locator_hole_right_through_stock_thinner_than_the_wall_needs_its_thickness_alone() {
    let mut p = holes(None, Vec::new());
    p.base.thickness = 1.5;
    assert_eq!(said_of(&p, "t"), Vec::<String>::new());
    // Thinned round it from the side first up, it is said, against the
    // stock's thickness.
    let mut p = holes(None, vec![pocket("a", 6, 1.0)]);
    p.base.thickness = 1.5;
    let said = said_of(&p, "t");
    assert!(said.len() == 1 && said[0].contains("has only 0.5 mm of material standing round it on side 2, now up, within 2 mm of its edge, less than the 1.5 mm it needs"), "{said:?}");
}

/// A locator hole of 6 mm, right through, at 20, 20 moved `by` along the
/// axis the turn `about` reverses, and a pocket 4.5 deep from side 1, a
/// rectangle whose near edge lies at 25 along that axis; then that turn,
/// measured from the hole, on a material `w` by `h`.
fn beside_a_pocket(w: f64, h: f64, about: Axis, by: f64) -> Project {
    let (at, rect) = if about == Axis::Y { ([20.0 + by, 20.0], [25.0, 14.0, 31.0, 26.0]) } else { ([20.0, 20.0 + by], [14.0, 25.0, 26.0, 31.0]) };
    let mut p = one_hole(at, vec![pocket("a", 8, 4.5)]);
    if let Task::Turn(turn) = &mut p.steps[2].task {
        *turn = Turn { origin: turn.origin.clone(), ..Turn::over(about) };
    }
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (w, h);
    let [x0, y0, x1, y1] = rect;
    design.regions.push(DesignRegion { outer: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], ..circle(8, [0.0, 0.0], 1.0) });
    p
}

/// On the one sheet of cells, a material whose size is not a whole number
/// of cells says of its locator hole what one of a whole number says, with
/// the hole at every place, 0.01 mm apart, across where the ring round it
/// that is looked at, 5 mm from its centre, comes over the pocket's cells:
/// some places say the material is too thin, some do not, the same on both.
#[test]
fn a_locator_hole_after_a_turn_is_judged_on_the_cells_where_they_lie() {
    for (w, h, about) in [(60.02, 40.0, Axis::Y), (59.98, 40.0, Axis::Y), (60.0, 40.02, Axis::X), (60.0, 39.98, Axis::X)] {
        let mut said = Vec::new();
        for k in -8..=8 {
            let by = k as f64 * 0.01;
            let whole = said_of(&beside_a_pocket(60.0, 40.0, about, by), "t");
            let off = said_of(&beside_a_pocket(w, h, about, by), "t");
            assert_eq!(whole, off, "{w} by {h}, the hole moved {by}");
            said.push(!whole.is_empty());
        }
        assert!(said.contains(&true) && said.contains(&false), "{w} by {h}: {said:?}");
    }
}
