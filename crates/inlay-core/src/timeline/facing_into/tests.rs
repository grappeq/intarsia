//! A facing that cuts into a part, on the bed with the face first up: what it
//! says, the depth it names, and what is kept of its cut. After a turn, on an
//! edge and at the angles of the 4th axis: `between::tests::facing_into`.

use super::*;
use crate::against::Maps;
use crate::axis::tests::slant::facing;
use crate::build::tests::project;
use crate::geom::fixtures::{circle, rect};
use crate::model::fixtures::{band, cap, cap_down, hill, moved};
use crate::model::Triangle;
use crate::project::{DesignRegion, FacingStop, FromModel, Layer, PlacedModel, Up};
use crate::timeline::tests::maps_of;
use crate::timeline::{timeline, timeline_with, Cache, Timeline};
use crate::turn::tests::pocket;

/// How thick the stock is, 60 by 40.
const THICK: f64 = 12.0;

/// What step `id` says of the parts it cuts into, and nothing else it says.
pub(crate) fn said(t: &Timeline, id: &str) -> Vec<String> {
    let went = t.steps.iter().find(|went| went.step_id == id).unwrap();
    went.warnings.iter().filter(|line| line.starts_with("Cuts into the part ")).cloned().collect()
}

/// The depth a sentence names, or none.
pub(crate) fn named(said: &str) -> Option<f64> {
    let (_, after) = said.split_once(". A depth of ")?;
    Some(after.strip_suffix(" mm stays clear of it.").unwrap_or_else(|| panic!("{said}")).parse().unwrap())
}

/// The list taken through, every step made without an error or a problem.
pub(crate) fn run(p: &Project, maps: &Maps) -> Timeline {
    let t = timeline_with(p, &mut Cache::default(), Some(maps)).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    t
}

fn facing_of<'a>(p: &'a mut Project, id: &str) -> &'a mut Task {
    &mut p.steps.iter_mut().find(|s| s.id == id).unwrap().task
}

pub(crate) fn set_depth(p: &mut Project, id: &str, to: f64) {
    let Task::Facing { depth, .. } = facing_of(p, id) else { panic!() };
    *depth = to;
}

/// The facing `id` cuts into the one part of `p` and names a depth: no deeper
/// than `top`, where the part truly begins, and shallower by no more than a
/// hundredth, or two where it is `curved`. With that depth typed the same step
/// takes nothing of the part, by the finest difference a project can ask for,
/// and goes no lower than the part's top. Returns the list as it went first.
pub(crate) fn is_clear(p: &Project, maps: &Maps, id: &str, top: f64, curved: bool, why: &str) -> Timeline {
    let first = run(p, maps);
    let lines = said(&first, id);
    assert_eq!(lines.len(), 1, "{why}: {lines:?}");
    let depth = named(&lines[0]).unwrap_or_else(|| panic!("{why}: no depth named: {}", lines[0]));
    let less = if curved { 0.02 } else { 0.01 };
    assert!(depth <= top + 1e-4 && depth > top - less - 1e-4, "{why}: {depth} named, the part begins at {top}");
    let mut again = p.clone();
    set_depth(&mut again, id, depth);
    again.check.smallest = 0.01;
    again.validate().unwrap();
    let t = run(&again, maps);
    let went = t.steps.iter().find(|went| went.step_id == id).unwrap();
    assert!(said(&t, id).is_empty(), "{why}: {:?}", went.warnings);
    assert_eq!(went.against[0].cut_into, None, "{why}");
    let lowest = went.segments.iter().filter(|s| !s.rapid).map(|s| s.to[2].min(s.from[2])).fold(0.0, f64::min);
    assert!(lowest >= -top - 1e-3, "{why}: cut to {lowest}, the part begins at {top}");
    first
}

/// The part `id` of these triangles, turned `turn` degrees, its box's corner
/// at `at`, standing on the stock's bottom.
fn placed(id: u32, name: &str, part: &[Triangle], turn: f64, at: [f64; 2]) -> PlacedModel {
    let (sin, cos) = turn.to_radians().sin_cos();
    let span = |of: &dyn Fn(&[f64; 3]) -> f64| part.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(of(p)), hi.max(of(p))));
    let wide = |(lo, hi): (f64, f64)| hi - lo;
    PlacedModel {
        id,
        fingerprint: format!("{id:064x}"),
        name: name.into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn,
        at,
        lift: 0.0,
        size: [wide(span(&|p| p[0] * cos - p[1] * sin)), wide(span(&|p| p[0] * sin + p[1] * cos)), wide(span(&|p| p[2]))],
    }
}

/// The stock with these parts in it, the shapes and the steps.
fn holding(parts: &[(PlacedModel, Vec<Triangle>)], shapes: Vec<Vec<[f64; 2]>>, steps: Vec<Step>) -> (Project, Maps) {
    let mut p = project();
    p.base.thickness = THICK;
    p.steps = steps;
    let design = p.design.as_mut().unwrap();
    let like = design.regions[0].clone();
    design.regions = shapes.into_iter().zip(0..).map(|(outer, id)| DesignRegion { id, outer, ..like.clone() }).collect();
    let layer = |id: u32, model: Option<u32>| Layer { id, name: "layer".into(), hidden: false, locked: model.is_some(), color: None, model };
    design.layers = std::iter::once(layer(0, None)).chain(parts.iter().map(|(placed, _)| layer(placed.id, Some(placed.id)))).collect();
    design.models = parts.iter().map(|(placed, _)| placed.clone()).collect();
    p.validate().unwrap();
    let maps = maps_of(&p, &parts.iter().map(|(placed, part)| (placed.id, part.clone())).collect::<Vec<_>>());
    (p, maps)
}

/// A prism on a ring, `high` high.
fn prism(ring: &[[f64; 2]], high: f64) -> Vec<Triangle> {
    [band(ring, high, ring, 0.0), cap(ring, high), cap_down(ring, 0.0)].concat()
}

/// A flat-topped part, 10 high in the 12 of the stock: eight sides, lying askew.
fn block() -> (PlacedModel, Vec<Triangle>) {
    let part = prism(&circle(10.0, 10.0, 10.0, 8), 10.0);
    (placed(1, "Block", &part, 17.0, [18.0, 8.0]), part)
}

fn with_block(steps: Vec<Step>) -> (Project, Maps) {
    holding(&[block()], vec![rect(20.0, 12.0, 32.0, 24.0)], steps)
}

/// A drawn pocket over the block's middle.
fn drawn(depth: f64) -> Step {
    pocket("drawn", 0, depth)
}

#[test]
fn a_facing_that_cuts_into_a_part_warns_and_names_the_depth_that_stays_clear() {
    let (p, maps) = with_block(vec![facing("f", 3.0)]);
    let t = run(&p, &maps);
    let went = &t.steps[0];
    let cut = went.against[0].cut_into.unwrap();
    assert!((cut.most - 1.0).abs() < 1e-4 && !went.tied, "{cut:?}");
    let first = super::super::cut_into_check("Block", &cut, "");
    assert!(first.starts_with("Cuts into the part \"Block\": up to 1 mm deep, the deepest at X ") && first.contains(" mm, over about "), "{first}");
    assert_eq!(said(&t, "f"), [format!("{first} A depth of 2 mm stays clear of it.")]);
    assert!(t.files[0].complete && t.files[0].built.is_some(), "the file is still given");
    is_clear(&p, &maps, "f", 2.0, false, "the block");

    // Kept apart from what is taken as meant, and shown as a fault.
    let part = &t.models[0];
    assert_eq!((part.faced.as_ref().map(|w| (w.found, w.step_id.as_str())), &part.tied, &part.drawn), (Some((cut, "f")), &None, &None));
    let kinds = &t.snapshots[1].against_kinds;
    assert!(kinds.iter().any(|k| k & against::THIN_TIED != 0) && kinds.iter().all(|k| k & against::THIN_DRAWN == 0));
    let json = serde_json::to_value(part).unwrap();
    assert_eq!((json["faced"]["stepId"].as_str(), json["faced"]["most"].as_f64()), (Some("f"), Some(1.0)));
}

#[test]
fn a_facing_down_to_the_parts_top_says_nothing() {
    let (p, maps) = with_block(vec![facing("f", 2.0)]);
    let t = run(&p, &maps);
    assert!(said(&t, "f").is_empty());
    assert_eq!((t.steps[0].against[0].cut_into, &t.models[0].faced, &t.models[0].drawn), (None, &None, &None));
    assert!(serde_json::to_value(&t.models[0]).unwrap().get("faced").is_none(), "no field where there is none");
}

#[test]
fn it_is_said_from_the_smallest_difference_of_the_project() {
    for (smallest, deep, is_said) in [(0.05, 0.049, false), (0.05, 0.05, true), (0.05, 0.06, true), (0.2, 0.19, false), (0.2, 0.2, true), (0.01, 0.01, true)] {
        let (mut p, maps) = with_block(vec![facing("f", 2.0 + deep)]);
        p.check.smallest = smallest;
        let lines = said(&run(&p, &maps), "f");
        assert_eq!(lines.len(), usize::from(is_said), "{smallest} {deep}: {lines:?}");
        assert!(lines.iter().all(|line| named(line) == Some(2.0)), "{lines:?}");
    }
}

/// A part that comes to a point off its middle, on five sides.
fn spire(high: f64) -> Vec<Triangle> {
    let ring = circle(9.0, 9.0, 9.0, 5);
    let sides = (0..5).map(|k| {
        let (a, b) = (ring[k], ring[(k + 1) % 5]);
        [[a[0], a[1], 3.0], [b[0], b[1], 3.0], [7.3, 10.1, high]]
    });
    [band(&ring, 3.0, &ring, 0.0), cap_down(&ring, 0.0), sides.collect()].concat()
}

/// On a slope the cut is said less deep than the part stands, the lowest of
/// nine cells being what it is held against: the depth named is by the part.
fn clear_of_no_level_top(part: Vec<Triangle>, turn: f64, deeper: f64) {
    let top = THICK - part.iter().flatten().map(|p| p[2]).fold(0.0, f64::max);
    let of = (placed(1, "pointed", &part, turn, [15.03, 8.01]), part);
    let (p, maps) = holding(&[of], Vec::new(), vec![facing("f", top + deeper)]);
    let t = is_clear(&p, &maps, "f", top, true, &format!("turned {turn}, {deeper} into it"));
    // How deep it is said to be would not have been.
    let cut = t.steps[0].against[0].cut_into.unwrap();
    assert!(cut.most < deeper - 1e-3, "{cut:?}");
}

#[test]
fn the_depth_named_is_clear_of_a_spire() {
    clear_of_no_level_top(spire(9.137), 0.0, 0.3);
    clear_of_no_level_top(spire(9.137), 17.0, 2.0);
}

/// A domed part, no triangle of it level, standing on its lowest corner.
#[test]
fn the_depth_named_is_clear_of_a_hill() {
    let hill = hill(20.0, 31);
    let foot = hill.iter().flatten().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let hill = moved(&hill, [0.0, 0.0, -foot]);
    clear_of_no_level_top(hill.clone(), 0.0, 0.3);
    clear_of_no_level_top(hill, 17.0, 2.0);
}

/// A rib too narrow to lie under any cell's centre stands a millimetre over
/// the part's level top: the check does not see it, the depth named does.
#[test]
fn a_rib_narrower_than_a_cell_is_counted() {
    let rib = moved(&prism(&rect(0.0, 0.0, 0.03, 12.0), 9.0), [4.985, 2.0, 0.0]);
    let part = [prism(&rect(0.0, 0.0, 20.0, 16.0), 8.0), rib].concat();
    let (p, maps) = holding(&[(placed(1, "ribbed", &part, 0.0, [15.0, 10.0]), part)], Vec::new(), vec![facing("f", 4.5)]);
    let map = maps.find(&p.design.as_ref().unwrap().models[0], crate::against::Grid::of(&p).unwrap(), THICK).unwrap();
    assert_eq!(map.cells().filter_map(|(_, _, cell)| cell.top).fold(-THICK as f32, f32::max), -4.0, "no centre is on the rib");
    let t = is_clear(&p, &maps, "f", 3.0, true, "the rib");
    assert!((t.steps[0].against[0].cut_into.unwrap().most - 0.5).abs() < 1e-4);
    assert_eq!(named(&said(&t, "f")[0]), Some(2.99));
}

/// A shelf 5 below the surface with a post 2 below it at one end.
fn shelf_and_post(post: f64) -> (PlacedModel, Vec<Triangle>) {
    let part = [prism(&rect(0.0, 0.0, 48.0, 30.0), 7.0), moved(&prism(&circle(2.0, 2.0, 2.0, 12), 10.0), [post - 6.0, 13.0, 0.0])].concat();
    (placed(1, "shelf", &part, 0.0, [6.0, 5.0]), part)
}

/// Only what the tool can reach counts: over its shapes, their margin and half
/// the tool beyond it.
#[test]
fn a_facing_over_shapes_is_held_against_what_it_reaches() {
    for (stop, past, reach) in [(FacingStop::Edge, 0.0, 1.5875), (FacingStop::Inside, 0.0, 0.0), (FacingStop::Past, 3.0, 4.5875)] {
        for (post, top) in [(35.0 + 2.0 + reach + 0.8, 5.0), (35.0 + 2.0 + reach - 0.3, 2.0)] {
            let mut step = facing("f", 6.0);
            step.region_ids = vec![0];
            let Task::Facing { margin, stop: at, stop_past, .. } = &mut step.task else { panic!() };
            (*margin, *at, *stop_past) = (2.0, stop, past);
            let (p, maps) = holding(&[shelf_and_post(post)], vec![circle(25.0, 20.0, 10.0, 24)], vec![step]);
            is_clear(&p, &maps, "f", top, false, &format!("{stop:?}, the post at {post}"));
        }
    }
}

#[test]
fn a_facing_that_starts_above_the_surface_names_a_depth_from_the_surface() {
    // The part up to the surface: 0 deep takes what stands above it alone.
    let part = prism(&circle(10.0, 10.0, 10.0, 8), THICK);
    for (of, top) in [(block(), 2.0), ((placed(1, "high", &part, 17.0, [18.0, 8.0]), part), 0.0)] {
        let (mut p, maps) = holding(&[of], Vec::new(), vec![facing("f", 3.0)]);
        let Task::Facing { above, .. } = facing_of(&mut p, "f") else { panic!() };
        *above = 1.5;
        // Nothing stands above the surface: there is none to be typed at 0.
        if top == 0.0 {
            let lines = said(&run(&p, &maps), "f");
            assert!(lines.len() == 1 && named(&lines[0]).is_none(), "{lines:?}");
        } else {
            is_clear(&p, &maps, "f", top, false, "from above");
        }
        // From the list, where nothing stands either.
        let Task::Facing { above, above_auto, .. } = facing_of(&mut p, "f") else { panic!() };
        (*above, *above_auto) = (0.0, true);
        let lines = said(&run(&p, &maps), "f");
        assert_eq!((lines.len(), named(&lines[0])), (1, (top > 0.0).then_some(top)));
    }
}

/// A plug's backer glued on over a part as high as the stock: the depth to type
/// is 0, which takes the backer off and nothing of the part, its height given or
/// taken from the list. The gap it opens beside the plug, 2 deep, is the inlay's
/// cut and not the facing's.
#[test]
fn a_facing_of_a_glued_backer_over_the_part_names_0() {
    let part = prism(&circle(10.0, 10.0, 10.0, 8), THICK);
    let shapes = vec![rect(5.0, 5.0, 35.0, 25.0), rect(40.0, 5.0, 55.0, 35.0)];
    let glue = crate::turn::tests::step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() });
    let steps = vec![crate::build::tests::backer_project().steps[0].clone(), glue, facing("f", 0.5)];
    let (mut p, maps) = holding(&[(placed(1, "high", &part, 17.0, [18.0, 8.0]), part)], shapes, steps);
    for auto in [false, true] {
        let Task::Facing { above, above_auto, .. } = facing_of(&mut p, "f") else { panic!() };
        (*above, *above_auto) = (if auto { 0.0 } else { 2.0 }, auto);
        let t = is_clear(&p, &maps, "f", 0.0, false, &format!("from the list: {auto}"));
        let part = &t.models[0];
        let worst = |w: &Option<Worst>| w.as_ref().map(|w| (w.step_id.clone(), (w.found.most * 100.0).round() / 100.0));
        assert_eq!((worst(&part.faced), worst(&part.drawn)), (Some(("f".into(), 0.5)), Some(("j".into(), 2.0))));
        // Faced to the surface the gap shows, as the drawn inlay's.
        let mut flush = p.clone();
        set_depth(&mut flush, "f", 0.0);
        let level = run(&flush, &maps);
        assert!(said(&level, "f").is_empty() && level.models[0].faced.is_none() && level.models[0].end.cut_into.is_some());
        let shown = level.snapshots[3].against.iter().zip(&level.snapshots[3].against_kinds).filter(|(d, _)| **d < 0.0);
        assert!(shown.clone().count() > 0 && shown.into_iter().all(|(_, k)| k & against::THIN_DRAWN != 0));
        assert!(said(&t, "f")[0].ends_with(" A depth of 0 mm stays clear of it."), "{:?}", said(&t, "f"));
    }
}

/// The same gap, uncovered by a saw before the facing: no step is known for it
/// after the saw, and the facing does not make it one that is as drawn.
#[test]
fn a_gap_a_saw_uncovered_is_shown_after_a_facing_as_before_it() {
    let part = prism(&circle(10.0, 10.0, 10.0, 8), THICK);
    let shapes = vec![rect(5.0, 5.0, 35.0, 25.0), rect(40.0, 5.0, 55.0, 35.0)];
    let glue = crate::turn::tests::step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() });
    let saw = crate::turn::tests::step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave: 0.5 });
    let steps = vec![crate::build::tests::backer_project().steps[0].clone(), glue, saw, facing("f", 0.5)];
    let (mut p, maps) = holding(&[(placed(1, "high", &part, 17.0, [18.0, 8.0]), part)], shapes, steps);
    let Task::Facing { above, above_auto, depth, .. } = facing_of(&mut p, "f") else { panic!() };
    (*above, *above_auto, *depth) = (0.0, true, 0.0);
    let t = run(&p, &maps);
    assert!(said(&t, "f").is_empty());
    let gap = |at: usize| {
        let shown = &t.snapshots[at];
        let cuts = shown.against.iter().zip(&shown.against_kinds).filter(|(d, _)| **d < 0.0);
        cuts.map(|(_, k)| k & (against::THIN_DRAWN | against::THIN_TIED)).collect::<Vec<_>>()
    };
    assert!(!gap(3).is_empty() && gap(3).iter().all(|k| *k == 0), "{:?}", gap(3));
    assert_eq!(gap(4), gap(3));
}

#[test]
fn no_depth_is_named_where_none_can_be_typed() {
    let none = |steps: Vec<Step>, part: (PlacedModel, Vec<Triangle>), why: &str| {
        let (p, maps) = holding(&[part], Vec::new(), steps);
        let lines = said(&run(&p, &maps), "f");
        assert_eq!(lines.len(), 1, "{why}: {lines:?}");
        assert!(named(&lines[0]).is_none() && lines[0].ends_with(" mm²."), "{why}: {}", lines[0]);
    };
    let part = prism(&circle(10.0, 10.0, 10.0, 8), THICK);
    none(vec![facing("f", 1.0)], (placed(1, "high", &part, 17.0, [18.0, 8.0]), part), "the part is as high as the stock");
    let from = |start: f64| {
        let mut step = facing("f", 3.0);
        let Task::Facing { start_depth, .. } = &mut step.task else { panic!() };
        *start_depth = start;
        step
    };
    none(vec![facing("before", 2.0), from(2.0)], block(), "it starts at the part's top");
    none(vec![facing("before", 2.0), facing("f", 3.0)], block(), "it is faced to the part's top already");
    let (p, maps) = with_block(vec![facing("before", 1.5), from(1.5)]);
    is_clear(&p, &maps, "f", 2.0, false, "it starts above the part's top");
}

#[test]
fn of_two_parts_each_is_told_its_own() {
    let low = prism(&circle(6.0, 6.0, 6.0, 7), 8.0);
    let high = prism(&circle(6.0, 6.0, 6.0, 5), 10.5);
    let parts = [(placed(1, "low", &low, 11.0, [8.0, 12.0]), low), (placed(2, "high", &high, 40.0, [36.0, 12.0]), high)];
    let (p, maps) = holding(&parts, Vec::new(), vec![facing("f", 5.0)]);
    let t = run(&p, &maps);
    let lines = said(&t, "f");
    assert_eq!(lines.iter().map(|line| named(line)).collect::<Vec<_>>(), [Some(4.0), Some(1.5)]);
    assert!(lines[0].starts_with("Cuts into the part \"low\": up to 1 mm deep") && lines[1].starts_with("Cuts into the part \"high\": up to 3.5 mm deep"), "{lines:?}");
    assert_eq!(t.models.iter().map(|m| m.faced.as_ref().unwrap().found.most).collect::<Vec<_>>(), [1.0, 3.5]);
}

/// A pocket on drawn shapes is taken as meant still, though a facing cuts
/// deeper beside it, before it or after; and a tied pocket is said as it was.
#[test]
fn a_drawn_pocket_stays_drawn_and_a_tied_one_tied_beside_a_facing() {
    for facing_first in [false, true] {
        let steps = if facing_first { vec![facing("f", 2.4), drawn(3.0)] } else { vec![drawn(2.5), facing("f", 3.0)] };
        let (p, maps) = with_block(steps);
        let t = run(&p, &maps);
        assert!(said(&t, "drawn").is_empty() && said(&t, "f").len() == 1);
        let worst = |w: &Option<Worst>| w.as_ref().map(|w| (w.step_id.clone(), (w.found.most * 1e3).round() / 1e3));
        let part = &t.models[0];
        let (faced, by_pocket) = if facing_first { (0.4, 0.6) } else { (1.0, 0.5) };
        assert_eq!((worst(&part.faced), worst(&part.drawn), worst(&part.tied)), (Some(("f".into(), faced)), Some(("drawn".into(), by_pocket)), None));
    }
    let (p, maps) = with_block(vec![drawn(2.5)]);
    let t = run(&p, &maps);
    assert!(said(&t, "drawn").is_empty() && t.models[0].faced.is_none() && t.models[0].drawn.is_some());
    assert!(t.snapshots[1].against_kinds.iter().all(|k| k & against::THIN_TIED == 0));
    // Tied, whatever its task, it is no facing's: By says so.
    let tied = Step { from_model: Some(FromModel::default()), ..drawn(1.0) };
    assert_eq!([By::of(&tied), By::of(&drawn(1.0)), By::of(&facing("f", 1.0))], [By::Tied, By::Drawn, By::Faced]);
}

/// What is kept of a facing says it again when a later step changed, as a list
/// taken through anew does; and with no part given, the files are the same.
#[test]
fn a_facing_kept_from_last_time_says_it_again_and_no_file_changes() {
    let (mut p, maps) = with_block(vec![facing("f", 3.0), drawn(4.0)]);
    let mut cache = Cache::default();
    let first = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
    assert_eq!(timeline_with(&p, &mut cache, Some(&maps)).unwrap(), first);
    p.steps[1] = drawn(4.5);
    let cuts = cache.cuts;
    let again = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
    assert_eq!(cache.cuts, cuts + 1, "the facing is not cut again");
    assert_eq!(said(&again, "f"), said(&first, "f"));
    assert_eq!((said(&again, "f").len(), &again.models[0].faced), (1, &first.models[0].faced));
    assert_eq!(again, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap());
    let file = |t: &Timeline| t.files[0].built.as_ref().unwrap().gcode.clone();
    assert_eq!(file(&again), file(&timeline(&p).unwrap()));
}
