//! The check against the part from the side a cut was made on, through a
//! whole list (`docs/design/setups-plan.md`, slice 5b): the plate and the
//! block of [`super::through_a_list`], stood on the front edge, the block's
//! hole drilled from its shape of that edge, the part's map for the edge up
//! given beside its own (`between::edge_maps`).
//!
//! Each case at a size of whole cells and at one that is not, a test a case.

use super::through_a_list::{cuts, drilling, placing, plate, taken, taken_on_edges, turn, ACROSS, AT, LIFT, OFF, OVER, UP, WHOLE};
use crate::between::end::{NOT_SAID_AFTER_EDGE, NOT_SAID_ON_EDGE};
use crate::timeline::Timeline;
use crate::turn::tests::edges::HOLE;
use crate::turn::{Axis, Face};

/// How the list ends after the drilling: stood on the front edge, laid down
/// again, or stood on the front edge and spun a quarter round on the bed
/// before the drilling.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ends {
    Stood,
    Laid,
    Spun,
}

/// The list: the front edge up, spun where `ends` says, the hole drilled
/// `past` mm past its floor, laid down where `ends` says.
fn list(size: [f64; 3], past: f64, ends: Ends) -> (crate::project::Project, crate::project::PlacedModel) {
    let placed = placing(AT, LIFT);
    let mut p = plate(size, &placed, &[Face::Front], OVER, Vec::new());
    let mut steps = vec![turn("up", Axis::X, 270)];
    if ends == Ends::Spun {
        steps.push(turn("spin", Axis::Z, 90));
    }
    steps.push(drilling(&p, Some(HOLE[3] + past)));
    if ends == Ends::Laid {
        steps.push(turn("down", Axis::X, 90));
    }
    p.steps = steps;
    (p, placed)
}

fn drilled(t: &Timeline) -> &crate::timeline::StepRun {
    t.steps.iter().find(|s| s.step_id == "drill").unwrap()
}

/// A hole drilled 0.3 mm too deep into the plate's front edge, the plate
/// stood on that edge, is said as a cut into the part: on the drilling, as
/// about 0.3 deep at the hole on the front edge's page, and at the end of
/// the list on the side it was cut on and on the part. Drilled to its depth,
/// nothing is said. Laid down again, the same, and the side is not named as
/// not checked; spun on the bed with the edge up, the place is still on the
/// front edge's page, not in the frame of the spun material.
fn too_deep_into_an_edge(size: [f64; 3], ends: Ends) {
    for past in [0.3, 0.0] {
        let why = format!("{size:?} {ends:?} {past}");
        let (p, placed) = list(size, past, ends);
        let t = taken_on_edges(&p, &placed);
        for went in &t.steps {
            assert!(went.errors.is_empty(), "{why}: {}: {:?}", went.step_id, went.errors);
        }
        let deepest = cuts(&t, "drill").iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
        assert!((deepest + HOLE[3] + past).abs() < 1e-3, "{why}: {deepest}");
        let went = drilled(&t);
        assert_eq!(went.against.len(), 1, "{why}: the drilling is checked");
        let check = &t.models[0];
        let turned = &check.turned;
        let side = if ends == Ends::Spun { 3 } else { 2 };
        let on_edge = turned.sides.iter().find(|s| s.side == side).unwrap_or_else(|| panic!("{why}: no side {side}"));
        assert_eq!(on_edge.face, Face::Front, "{why}");
        assert!(turned.not_checked_on.is_empty() && !on_edge.not_checked, "{why}: {:?}", turned.not_checked_on);
        let unsaid = if ends == Ends::Laid { NOT_SAID_AFTER_EDGE } else { NOT_SAID_ON_EDGE };
        assert_eq!(turned.not_said, [unsaid.to_string()], "{why}");
        let end = on_edge.end.unwrap_or_else(|| panic!("{why}: no end said of the front edge"));        if past == 0.0 {
            assert!(went.against[0].cut_into.is_none(), "{why}: {:?}", went.against[0]);
            assert!(on_edge.tied.is_none() && check.tied.is_none() && end.cut_into.is_none(), "{why}: {on_edge:?}");
            assert!(went.warnings.iter().all(|w| !w.starts_with("Cuts into the part")), "{why}: {:?}", went.warnings);
            continue;
        }
        let cut = went.against[0].cut_into.unwrap_or_else(|| panic!("{why}: the cut into the part is not said"));
        assert!(cut.most > 0.2 && cut.most < 0.31, "{why}: {cut:?}");
        assert!((cut.at[0] - ACROSS).abs() < 1.0 && (cut.at[1] - UP).abs() < 1.0, "{why}: {cut:?} is not at {ACROSS}, {UP} on the front edge's page");
        assert!(went.warnings.iter().any(|w| w.starts_with("Cuts into the part \"block.step\"")), "{why}: {:?}", went.warnings);
        assert_eq!(on_edge.tied.as_ref().map(|w| (w.step_id.as_str(), w.found)), Some(("drill", cut)), "{why}");
        assert_eq!(check.tied.as_ref().map(|w| w.step_id.as_str()), Some("drill"), "{why}");
        let held = end.cut_into.unwrap_or_else(|| panic!("{why}: the end does not hold the cut"));
        assert!(held.most > 0.2 && held.most < 0.31, "{why}: {held:?}");
        assert!((held.at[0] - ACROSS).abs() < 1.0 && (held.at[1] - UP).abs() < 1.0, "{why}: {held:?}");
        // Material left over the part seen from the edge: said only where
        // more than a cell of it stands.
        let cell = crate::against::Grid::of(&p).unwrap().cell;
        for left in [end.left, end.left_sloped].into_iter().flatten() {
            assert!(left.most > cell, "{why}: {left:?}");
        }
        assert!(on_edge.places.as_ref().is_some_and(|places| places.largest.iter().all(|place| place.most > cell)), "{why}: {:?}", on_edge.places);
    }
}

#[test]
fn too_deep_into_an_edge_stood_whole_cells() {
    too_deep_into_an_edge(WHOLE, Ends::Stood);
}

#[test]
fn too_deep_into_an_edge_stood_off_whole_cells() {
    too_deep_into_an_edge(OFF, Ends::Stood);
}

#[test]
fn too_deep_into_an_edge_laid_down_whole_cells() {
    too_deep_into_an_edge(WHOLE, Ends::Laid);
}

#[test]
fn too_deep_into_an_edge_laid_down_off_whole_cells() {
    too_deep_into_an_edge(OFF, Ends::Laid);
}

#[test]
fn too_deep_into_an_edge_spun_whole_cells() {
    too_deep_into_an_edge(WHOLE, Ends::Spun);
}

#[test]
fn too_deep_into_an_edge_spun_off_whole_cells() {
    too_deep_into_an_edge(OFF, Ends::Spun);
}

/// The timeline as the page is given it, its files and its snapshots: what
/// a list that cuts nothing on an edge must say the same with the edges'
/// maps offered or not.
fn said(t: &Timeline) -> serde_json::Value {
    let files: Vec<Option<&String>> = t.files.iter().map(|f| f.built.as_ref().map(|b| &b.gcode)).collect();
    let shots: Vec<(Vec<u32>, Vec<u32>, Vec<u8>)> = t
        .snapshots
        .iter()
        .map(|s| (s.heights.iter().map(|v| v.to_bits()).collect(), s.against.iter().map(|v| v.to_bits()).collect(), s.against_kinds.clone()))
        .collect();
    serde_json::json!({ "models": t.models, "steps": t.steps.iter().map(|s| (&s.step_id, &s.against, &s.warnings, &s.errors)).collect::<Vec<_>>(), "files": files, "shots": shots })
}

/// A list that cuts nothing standing on an edge wants no map for one, and
/// says exactly what it said with the edges' maps offered: stood on the
/// front edge and laid down with nothing cut there, and turned over with a
/// drilling of the hole's mouth from above.
fn nothing_cut_on_an_edge(size: [f64; 3]) {
    let placed = placing(AT, LIFT);
    let mut p = plate(size, &placed, &[Face::Front], OVER, Vec::new());
    for steps in [vec![turn("up", Axis::X, 270), turn("down", Axis::X, 90)], vec![turn("over", Axis::Y, 180)]] {
        p.steps = steps;
        assert!(crate::between::edge_maps::edge_lies(&p).is_empty());
        assert!(crate::between::edge_maps::keys(&p, &placed).is_empty());
        let (plain, _) = taken(&p, &placed, true);
        let offered = taken_on_edges(&p, &placed);
        assert_eq!(said(&offered), said(&plain), "{size:?} {:?}", p.steps.iter().map(|s| &s.id).collect::<Vec<_>>());
    }
}

#[test]
fn nothing_cut_on_an_edge_whole_cells() {
    nothing_cut_on_an_edge(WHOLE);
}

#[test]
fn nothing_cut_on_an_edge_off_whole_cells() {
    nothing_cut_on_an_edge(OFF);
}
