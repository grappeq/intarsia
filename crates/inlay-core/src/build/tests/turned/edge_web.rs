//! What is left between the sides once an edge has been cut
//! (`docs/design/setups-plan.md`, slice 5c), through a whole list: holes into
//! the front and the right edge, tied to a block's shapes there, and cuts from
//! the faces over them, beside a plate that is checked and that no cut goes
//! into. The stock's cells are 0.05, so a thickness read from an edge's cut
//! is said to 0.05, one between two such cuts to 0.1.
//!
//! The tabs and what still joins, through the same lists, are in
//! [`super::edge_tabs`].

use super::super::tied_drill_chamfer::tied_drilling;
use super::super::tied_pocket_contour::tied_pocket;
use super::through_a_list::{placing, plate, turn, OFF, WHOLE};
use crate::against::{Grid, Maps, ModelMap};
use crate::between::{LeftBetween, THIN_BETWEEN};
use crate::geom::fixtures::{circle, rect};
use crate::model::fixtures::{band, cap, cap_down};
use crate::parts::Parts;
use crate::project::{DesignRegion, Layer, PlacedModel, Project, Step};
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::shapes::face_of;
use crate::turn::tests::edges::block;
use crate::turn::{Axis, Face};

/// The plate checked: 40 by 30, as thick as the material, its front face 6
/// in from the material's front edge.
pub(super) const PLATE: [f64; 4] = [10.0, 6.0, 40.0, 30.0];
/// How deep a hole into the front edge goes to end at the plate.
pub(super) const TO_PLATE: f64 = 6.0;

/// The shapes from the front edge and from the right edge, by their ids.
pub(super) const FRONT: u32 = 200;
pub(super) const RIGHT: u32 = 300;

/// A pentagon over the holes' run, its long side along the plate's front.
pub(super) fn pentagon() -> Vec<[f64; 2]> {
    vec![[20.5, 6.0], [20.5, 3.0], [23.5, 1.2], [26.5, 3.0], [26.5, 6.0]]
}

/// A material `size` large with the plate checked, the shape 0 `above`
/// drawn on it, and shapes of the front and of the right edge, each as its
/// edge's page has it, their ids from [`FRONT`] and [`RIGHT`]: the block's
/// own hole in its front face with other outlines, and as if it were in its
/// right face.
pub(super) fn board(size: [f64; 3], above: Vec<[f64; 2]>, front: &[Vec<[f64; 2]>], right: &[Vec<[f64; 2]>]) -> Project {
    let guide = placing([size[0] - 30.5, 0.0], 1.5);
    let mut p = plate(size, &guide, &[Face::Front], [0.0, 0.0, 1.0, 1.0], Vec::new());
    let design = p.design.as_mut().unwrap();
    design.regions[0].outer = above;
    let hole = design.regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| face_of(&f.key) == Face::Front && f.hole.is_some())).unwrap().clone();
    for (from, face, outlines) in [(FRONT, Face::Front, front), (RIGHT, Face::Right, right)] {
        let mut like = hole.clone();
        let key = &mut like.feature.as_mut().unwrap().key;
        *key = key.replacen("front:", if face == Face::Front { "front:" } else { "right:" }, 1);
        assert_eq!(face_of(key), face);
        for (k, outer) in outlines.iter().enumerate() {
            design.regions.push(DesignRegion { id: from + k as u32, outer: outer.clone(), ..like.clone() });
        }
    }
    let [x, y, w, h] = PLATE;
    let placed = PlacedModel { id: 2, fingerprint: "7".repeat(64), name: "plate".into(), at: [x, y], lift: 0.0, size: [w, h, size[2]], ..guide };
    design.layers.push(Layer { id: 2, name: "plate".into(), hidden: false, locked: true, color: None, model: Some(2) });
    design.models.push(placed);
    p
}

/// A step tied to a shape of an edge, cut `deep` below that edge.
fn deep(mut step: Step, id: u32, deep: f64) -> Step {
    step.from_model.as_mut().unwrap().depths.insert(id, deep);
    step
}

/// A shape of an edge milled `depth` deep, or drilled with the 5 mm drill.
pub(super) fn milled(id: &str, shape: u32, depth: f64) -> Step {
    deep(tied_pocket(id, vec![shape], &["t-endmill"]), shape, depth)
}
pub(super) fn drilled(id: &str, shape: u32, depth: f64) -> Step {
    deep(tied_drilling(id, vec![shape], "t-drill5"), shape, depth)
}

pub(super) fn pocket(id: &str, depth: f64) -> Step {
    crate::turn::tests::pocket(id, 0, depth)
}

/// The steps `steps` with the front edge up, between the turn that brings
/// it up and the one that lays the material down again.
pub(super) fn on_front(steps: Vec<Step>) -> Vec<Step> {
    let mut out = vec![turn("up", Axis::X, 270)];
    out.extend(steps);
    out.push(turn("down", Axis::X, 90));
    out
}

/// The list taken through, the plate alone checked, twice: the same files,
/// the same steps and the same said of the plate.
pub(super) fn run(p: &Project) -> Timeline {
    p.validate().unwrap();
    let design = p.design.as_ref().unwrap();
    let parts = Parts::none().with(1, std::rc::Rc::new(crate::parts::placed(&block(), &design.models[0])));
    let [_, _, w, h] = PLATE;
    let ring = rect(0.0, 0.0, w, h);
    let mut solid = band(&ring, p.base.thickness, &ring, 0.0);
    solid.extend(cap(&ring, p.base.thickness));
    solid.extend(cap_down(&ring, 0.0));
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&solid, &design.models[1], Grid::of(p).unwrap(), p.base.thickness).unwrap()).unwrap();
    crate::between::edge_maps::give(&mut maps, p, &solid, &design.models[1]);
    let once = || timeline_given(p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"));
    let (t, again) = (once(), once());
    let files = |t: &Timeline| t.files.iter().map(|f| f.built.as_ref().map(|b| b.gcode.clone())).collect::<Vec<_>>();
    assert_eq!(files(&t), files(&again));
    assert_eq!((&t.steps, &t.models), (&again.steps, &again.models));
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
    }
    t
}

/// What is said of the plate at the end of the list.
pub(super) fn said(t: &Timeline) -> &crate::between::TurnedCheck {
    let check = t.models.iter().find(|m| m.model == 2).unwrap();
    assert!(check.unchecked.is_none(), "{:?}", check.unchecked);
    assert_eq!(check.turned.between_unsaid, None);
    assert!(check.turned.not_said.is_empty(), "{:?}", check.turned.not_said);
    &check.turned
}

fn left(t: &Timeline) -> &LeftBetween {
    said(t).left_between.as_ref().expect("left between the sides")
}

fn stops(t: &Timeline, id: &str) -> Vec<String> {
    t.steps.iter().find(|s| s.step_id == id).unwrap().warnings.iter().filter(|w| w.starts_with("Stops")).cloned().collect()
}

fn told_nothing(t: &Timeline) {
    assert!(t.steps.iter().all(|s| s.short_of.is_none() && !s.warnings.iter().any(|w| w.starts_with("Stops"))), "{:?}", t.steps.iter().map(|s| &s.warnings).collect::<Vec<_>>());
}

/// The most the picture after the last step shows as left between.
fn shown(t: &Timeline) -> Option<f32> {
    let shot = t.snapshots.last().unwrap();
    let below = shot.below.as_ref().unwrap();
    let most = |v: &[f32], k: &[u8]| v.iter().zip(k).filter(|(_, k)| *k & THIN_BETWEEN != 0).map(|(v, _)| *v).reduce(f32::max);
    let (up, down) = (most(&shot.against, &shot.against_kinds), most(&below.against, &below.kinds));
    assert_eq!(up, down);
    up
}

/// The hole milled into the front edge: flat over the pentagon's whole
/// width, its roof 5.4 below the face first up of a material `thick`.
fn flat(thick: f64) -> Vec<[f64; 2]> {
    rect(17.0, thick - 10.0, 30.0, thick - 5.4)
}

/// The plan's done-test. A pocket from above 5 deep over the hole, cut
/// after it, leaves 0.4: said on the part and on the pocket's step, to a
/// cell. The hole cut after the pocket: said on the part, and no step is
/// told. A pocket 6 deep breaks into the hole: nothing is left and nothing
/// told.
fn a_pocket_over_a_hole(size: [f64; 3]) {
    let mill = || milled("mill", FRONT, TO_PLATE);
    let mut p = board(size, pentagon(), &[flat(size[2])], &[]);
    p.steps = on_front(vec![mill()]);
    p.steps.push(pocket("above", 5.0));
    let t = run(&p);
    let web = left(&t);
    assert_eq!((web.places, web.between), (1, [2, 3]), "{web:?}");
    // Off whole cells the roof is where the cells have it: within a cell.
    let exact = size == WHOLE;
    assert!((web.thickest - 0.4).abs() < if exact { 1e-9 } else { 0.05 }, "{web:?}");
    assert_eq!(web.said_to, Some(0.05));
    let place = &web.largest[0];
    assert_eq!((place.thickest, place.said_to, place.perhaps_cut_through), (web.thickest, Some(0.05), false));
    assert!(web.at[0] > 20.4 && web.at[0] < 26.6 && web.at[1] > 1.2 && web.at[1] < 6.05, "{web:?}");
    let last = web.last_cut.as_ref().unwrap();
    assert_eq!((last.step_id.as_str(), last.side, last.short_by, last.said_to), ("above", 3, web.thickest, Some(0.05)));
    let short = t.steps.last().unwrap().short_of.as_ref().unwrap();
    assert_eq!((short.from_side, short.places, short.short_by, short.said_to, short.meets), (2, 1, web.thickest, Some(0.05), last.meets));
    if exact {
        assert_eq!(stops(&t, "above"), ["Stops 0.4 mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of 5.4 mm meets it."]);
    }
    assert!((shown(&t).unwrap() - web.thickest as f32).abs() < 1e-3);
    let json = serde_json::to_value(web).unwrap();
    assert_eq!((json["saidTo"].as_f64(), json["lastCut"]["saidTo"].as_f64()), (Some(0.05), Some(0.05)));
    assert!(json["largest"][0].get("perhapsCutThrough").is_none());

    p.steps = vec![pocket("above", 5.0)];
    p.steps.extend(on_front(vec![mill()]));
    let t = run(&p);
    let after = left(&t);
    assert_eq!((after.places, after.thickest, after.said_to, after.between), (1, web.thickest, Some(0.05), [1, 2]));
    assert!(after.last_cut.is_none(), "{after:?}");
    told_nothing(&t);

    p.steps = on_front(vec![mill()]);
    p.steps.push(pocket("above", 6.0));
    let t = run(&p);
    assert_eq!(said(&t).left_between, None);
    told_nothing(&t);
    assert_eq!(shown(&t), None);
}

#[test]
fn a_pocket_over_a_hole_from_an_edge_whole_cells() {
    a_pocket_over_a_hole(WHOLE);
}

#[test]
fn a_pocket_over_a_hole_from_an_edge_off_whole_cells() {
    a_pocket_over_a_hole(OFF);
}

/// The same from underneath, with that face up at the end; and from above
/// with the material spun a quarter before the pocket: the same web, at the
/// same place of the drawing.
#[test]
fn a_pocket_over_a_hole_with_the_face_underneath_up_or_spun() {
    // From underneath the hole's floor side is 5.4 up.
    let mut p = board(WHOLE, pentagon(), &[rect(17.0, 5.4, 30.0, 10.0)], &[]);
    for (extra, what) in [(vec![turn("over", Axis::Y, 180)], "over"), (vec![turn("over", Axis::X, 180), turn("spin", Axis::Z, 90)], "over, spun")] {
        p.steps = on_front(vec![milled("mill", FRONT, TO_PLATE)]);
        p.steps.extend(extra);
        p.steps.push(pocket("under", 5.0));
        let t = run(&p);
        let side = crate::turn::side_numbers(&p).last().copied().unwrap();
        let web = left(&t);
        assert_eq!((web.places, web.thickest, web.said_to, web.between), (1, 0.4, Some(0.05), [2, side]), "{what}");
        assert!(web.at[0] > 20.4 && web.at[0] < 26.6 && web.at[1] > 1.2 && web.at[1] < 6.05, "{what}: {web:?}");
        assert_eq!(stops(&t, "under"), ["Stops 0.4 mm, to 0.05 mm, short of the cut from side 2, in 1 place: a depth of 5.4 mm meets it."], "{what}");
        assert!((shown(&t).unwrap() - 0.4).abs() < 1e-3, "{what}");
    }
    let mut p = board(WHOLE, pentagon(), &[flat(16.0)], &[]);
    p.steps = on_front(vec![milled("mill", FRONT, TO_PLATE)]);
    p.steps.extend([turn("spin", Axis::Z, 90), pocket("above", 5.0)]);
    let t = run(&p);
    let web = left(&t);
    assert_eq!((web.places, web.thickest, web.said_to, web.between), (1, 0.4, Some(0.05), [2, 4]));
    assert!(web.at[0] > 20.4 && web.at[0] < 26.6 && web.at[1] > 1.2 && web.at[1] < 6.05, "{web:?}");
    assert_eq!(stops(&t, "above").len(), 1);
}

/// A hole drilled round into the front edge, 5 across, its top 5.9 down,
/// under a pocket 5.5 deep and 6 wide: 0.4 stands over its axis, and more
/// beside it, up to 2.9 where the hole is widest. The place is said as thick
/// as it is there, and the depth that meets it everywhere is the axis's.
/// So a pocket 7 deep, which breaks into the hole over its axis, is still
/// said short by what stands beside it, up to 1.4; one down past the axis
/// leaves nothing over the hole.
#[test]
fn a_pocket_over_a_round_hole_is_said_by_the_thickest_beside_its_axis() {
    let mut p = board(WHOLE, pentagon(), &[circle(23.5, 7.6, 2.5, 64)], &[]);
    p.steps = on_front(vec![drilled("drill", FRONT, TO_PLATE)]);
    p.steps.push(pocket("above", 5.5));
    let t = run(&p);
    let web = left(&t);
    assert_eq!((web.places, web.said_to, web.between), (1, Some(0.05), [2, 3]));
    assert!(web.thickest > 2.0 && web.thickest <= 2.9 + 0.05, "{web:?}");
    assert!((web.at[0] - 23.5).abs() <= 2.55, "{web:?}");
    let short = t.steps.last().unwrap().short_of.as_ref().unwrap();
    assert!((short.meets - 5.5 - short.short_by).abs() < 1e-3 && short.meets <= 8.45, "{short:?}");
    assert_eq!(stops(&t, "above").len(), 1);
    *p.steps.last_mut().unwrap() = pocket("above", 7.0);
    let t = run(&p);
    let web = left(&t);
    assert!(web.thickest > 0.8 && web.thickest <= 1.4 + 0.05, "{web:?}");
    assert_eq!(stops(&t, "above").len(), 1);
    *p.steps.last_mut().unwrap() = pocket("above", 8.5);
    let t = run(&p);
    assert_eq!(said(&t).left_between, None);
    told_nothing(&t);
}

/// Two holes with material between them: from the front edge, one above the
/// other, or one from the front and one from the right edge that cross. Said
/// to two cells, of no step, and perhaps cut through where no more is left.
/// The front's run the whole width, and the material at their ends, where the
/// bit leaves its corners, is cut through from above.
#[test]
fn what_is_left_between_two_holes_from_edges_is_said_to_two_cells() {
    for (apart, perhaps) in [(0.4, false), (0.15, false), (0.1, true), (0.05, true)] {
        let low = rect(0.0, 4.0, 60.0, 8.0);
        let mut p = board(WHOLE, rect(-3.0, -3.0, 4.0, 9.0), &[low.clone(), rect(0.0, 8.0 + apart, 60.0, 12.0)], &[]);
        let regions = &mut p.design.as_mut().unwrap().regions;
        regions.push(DesignRegion { id: 1, outer: rect(56.0, -3.0, 63.0, 9.0), ..regions[0].clone() });
        let ends = Step { region_ids: vec![0, 1], ..pocket("ends", 16.0) };
        p.steps = vec![ends];
        p.steps.extend(on_front(vec![milled("low", FRONT, TO_PLATE), milled("high", FRONT + 1, TO_PLATE)]));
        let is = |t: &Timeline, between: [usize; 2]| {
            let web = left(t);
            assert_eq!((web.places, web.said_to, web.between), (1, Some(0.1), between), "{apart}: {web:?}");
            assert!((web.thickest - apart).abs() < 1e-9, "{apart}: {web:?}");
            assert_eq!(web.largest[0].perhaps_cut_through, perhaps, "{apart}");
            assert_eq!(serde_json::to_value(web).unwrap()["largest"][0].get("perhapsCutThrough").is_some(), perhaps);
            assert!(web.last_cut.is_none());
            told_nothing(t);
        };
        is(&run(&p), [2, 2]);
        // From the right edge, as its page has it: heights run down across
        // it. It goes 20 in, over the front's, in front of the plate.
        let mut p = board(WHOLE, pentagon(), &[low], &[rect(16.0 - 12.0, -3.0, 16.0 - 8.0 - apart, 6.0)]);
        p.steps = on_front(vec![milled("low", FRONT, TO_PLATE)]);
        p.steps.extend([turn("right", Axis::Y, 270), milled("high", RIGHT, 20.0), turn("back", Axis::Y, 90)]);
        let t = run(&p);
        let web = left(&t);
        // The corners of the bit stand along the sides of both holes.
        assert_eq!((web.said_to, web.between, web.last_cut.is_none()), (Some(0.1), [2, 4], true), "{apart}: {web:?}");
        assert!(web.thickest >= apart - 1e-9 && web.thickest < apart + 3.2, "{apart}: {web:?}");
        told_nothing(&t);
    }
}

/// With the front edge up at the end, all of it is unsaid, as it was.
#[test]
fn with_an_edge_up_at_the_end_nothing_of_it_is_said() {
    let mut p = board(WHOLE, pentagon(), &[flat(16.0)], &[]);
    p.steps = vec![pocket("above", 5.0), turn("up", Axis::X, 270), milled("mill", FRONT, TO_PLATE)];
    let t = run(&p);
    let turned = &t.models.iter().find(|m| m.model == 2).unwrap().turned;
    assert_eq!(turned.between_unsaid, Some(crate::between::Unsaid::EndsOnEdge));
    assert_eq!(turned.not_said, [crate::between::end::NOT_SAID_ON_EDGE.to_string()]);
    assert!(turned.left_between.is_none() && turned.still_joined.is_none());
    told_nothing(&t);
}
