//! A bevel or a rounding on a part's underside, cut after a turn over by a
//! pocket down to the part held to its slope: the faces of every bevel and
//! rounding are a slope beside its edge, and the underside's slopes are
//! found, keyed and laid as the other shapes of the face first underneath.
//!
//! The fixture's part: a block 40 by 30 by 10, its edge along y = 0 on its
//! underside bevelled 1.5 up at 70° off upright from x = 10 to 30, standing
//! 1 above the bottom of material 12 thick at 10, 6. The owner's: a plate 3
//! thick with a pad on its underside, the pad's rim bevelled 1 up at 70.3°
//! along part of it, in material 3 thick.

use std::rc::Rc;

use crate::against::{Grid, Maps, ModelMap};
use crate::edges::plane_faces;
use crate::holes::PartFace;
use crate::model::fixtures::{block_bevelled_along, pad_bevelled_along, upside_down};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, Layer, PlacedModel, Project, Step, ToModel, Up};
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::shapes::{face_of, features_of_face};
use crate::turn::{Axis, Face, Turn};

/// The fixture's material: 70 by 50 by 12.
const SIZE: [f64; 3] = [70.0, 50.0, 12.0];

/// The stepdown of the pocket's end mill, mm: below every slope's height
/// here, so that its levels go down each slope.
const STEPDOWN: f64 = 0.5;

/// The fixture's bevel's width across the rim.
fn width() -> f64 {
    1.5 * 70f64.to_radians().tan()
}

/// The fixture's part with its bevel underneath.
fn part() -> Vec<Triangle> {
    upside_down(&block_bevelled_along(10.0, 30.0, 1.5, 70.0), 10.0)
}

/// A part underneath, as the test lays it: its triangles and faces, the
/// material's size, where it is placed and how high off the bottom.
pub(super) struct Under {
    part: Vec<Triangle>,
    faces: Vec<PartFace>,
    size: [f64; 3],
    at: [f64; 2],
    lift: f64,
}

/// The fixture's block, its bevel underneath.
fn block() -> Under {
    let part = part();
    Under { faces: plane_faces(&part), part, size: SIZE, at: [10.0, 6.0], lift: 1.0 }
}

/// The part placed as `under` says, standing on its own bottom.
fn placing(under: &Under) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "3".repeat(64),
        name: "part.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at: under.at,
        lift: under.lift,
        size: [1.0; 3],
    };
    crate::parts::sized(&under.part, &placing)
}

/// A project with the part's shapes of both faces in the drawing, read with
/// its faces, a turn over about `about` and after it a pocket down to the
/// part held to the underside's slopes with the sample's end mill at
/// [`STEPDOWN`]; with the slopes' ids.
fn turned_over(under: &Under, about: Axis) -> (Project, Vec<u32>) {
    turned_over_with(under, about, "t-endmill", STEPDOWN)
}

/// As [`turned_over`], the pocket's end mill `tool` set to step down by
/// `stepdown`.
fn turned_over_with(under: &Under, about: Axis, tool: &str, stepdown: f64) -> (Project, Vec<u32>) {
    let size = under.size;
    let placed = placing(under);
    let mut p = crate::build::tests::project();
    if !p.tools.iter().any(|t| t.id == tool) {
        p.tools.push(super::super::tied_pocket_contour::six());
    }
    p.base.thickness = size[2];
    p.machine.travel = [size[0] + 10.0, size[1] + 10.0];
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (size[0], size[1]);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "part".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placed.clone()];
    design.regions.clear();
    let mut slopes = Vec::new();
    for face in [Face::Top, Face::Bottom] {
        for found in features_of_face(&under.part, Some(&under.faces), &placed, size, face).unwrap().shapes {
            let id = 100 + design.regions.len() as u32;
            assert_eq!(face_of(&found.feature.key), face, "{}", found.feature.key);
            if found.feature.kind == FeatureKind::Surface {
                assert_eq!(face, Face::Bottom, "the bevel underneath is no slope seen from above: {}", found.feature.key);
                slopes.push(id);
            }
            design.regions.push(DesignRegion { id, color: None, layer: 1, outer: found.region.outer, holes: found.region.holes, open: false, feature: Some(found.feature) });
        }
    }
    let template = p.steps[0].clone();
    let turn = Step { id: "t".into(), name: "t".into(), region_ids: Vec::new(), task: crate::project::Task::Turn(Turn::over(about)), from_model: None, ..template };
    let mut pocket = super::super::tied_pocket_contour::tied_pocket("under", slopes.clone(), &[tool]);
    pocket.from_model.as_mut().unwrap().to_model = Some(ToModel::default());
    p.steps = vec![turn, pocket];
    for row in &mut p.tools.iter_mut().find(|t| t.id == tool).unwrap().cutting {
        row.stepdown = stepdown;
    }
    p.validate().unwrap();
    (p, slopes)
}

/// As [`turned_over`], of the fixture's block.
fn turned(about: Axis) -> (Project, Vec<u32>) {
    turned_over(&block(), about)
}

/// The slope of the bevel underneath is one shape of the face first
/// underneath, keyed so, from the part's underside down to the bevel's top
/// as the material lies turned over, 11 and 9.5 above the bottom it then
/// lies on; laid, as the material first lay, over the strip the bevel
/// covers. If this fails, a pocket after a turn is held to a slope that is
/// not where the bevel is, or at heights of the other face.
#[test]
fn the_slope_of_a_bevel_underneath_is_a_shape_of_the_face_underneath() {
    let (p, slopes) = turned(Axis::X);
    assert_eq!(slopes.len(), 1);
    let design = p.design.as_ref().unwrap();
    let slope = design.regions.iter().find(|r| r.id == slopes[0]).unwrap();
    let feature = slope.feature.as_ref().unwrap();
    assert!(feature.key.starts_with("bottom:surface@"), "{}", feature.key);
    assert!((feature.top.unwrap() - 11.0).abs() < 1e-6 && (feature.floor - 9.5).abs() < 1e-6, "{feature:?}");
    let region = &design.placed_regions(&slopes)[0];
    let w = width();
    assert!((region.area() - 20.0 * w).abs() < 1e-3, "{} {:?}", region.area(), region.outer);
    for (x, y, on) in [(30.0, 6.0 + w / 2.0, true), (21.0, 6.2, true), (15.0, 7.0, false), (45.0, 7.0, false), (30.0, 6.0 + w + 0.5, false)] {
        assert_eq!(region.contains([x, y]), on, "at {x}, {y}");
    }
}

/// Builds the list of `under` turned over about `about` and checks it: built
/// and simulated with no problem, the pocket cuts, and cuts into the part
/// nowhere, on any side. Gives the project and its timeline.
fn cut_after_a_turn(under: &Under, about: Axis) -> (Project, Timeline) {
    cut_after_a_turn_with(under, about, "t-endmill", STEPDOWN)
}

/// As [`cut_after_a_turn`], the pocket's end mill `tool` set to step down by
/// `stepdown`.
pub(super) fn cut_after_a_turn_with(under: &Under, about: Axis, tool: &str, stepdown: f64) -> (Project, Timeline) {
    let (p, slopes) = turned_over_with(under, about, tool, stepdown);
    assert!(!slopes.is_empty(), "{about:?}");
    let placed = &p.design.as_ref().unwrap().models[0];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&under.part, placed, Grid::of(&p).unwrap(), p.base.thickness).unwrap()).unwrap();
    let parts = Parts::none().with(placed.id, Rc::new(crate::parts::placed(&under.part, placed)));
    let t = timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"));
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{about:?} {}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    let built = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap_or_else(|e| panic!("{about:?}: {e:?}"));
    assert!(built.stats.cutting_length > 10.0, "{about:?}: {}", built.stats.cutting_length);
    assert!(built.notes.iter().any(|n| n.starts_with("Cleared down to the part in")), "{about:?}: {:?}", built.notes);
    let check = t.models.iter().find(|m| m.model == 1).unwrap();
    assert_eq!(check.unchecked, None, "{about:?}");
    for side in &check.turned.sides {
        let worst = |w: &Option<crate::timeline::Worst>| w.as_ref().map(|w| (w.found.most, w.step_id.clone()));
        assert_eq!((worst(&side.tied), worst(&side.drawn)), (None, None), "{about:?}: side {} cuts into the part", side.side);
        if let Some(end) = &side.end {
            assert_eq!(end.cut_into, None, "{about:?}: side {}", side.side);
        }
    }
    (p, t)
}

/// How thick the material is at the end of the list, at `x`, `y` of the
/// plan as it first lay, measured as it lies at the end.
pub(super) fn thick_at(p: &Project, t: &Timeline, x: f64, y: f64) -> f64 {
    let last = p.steps.len();
    let lie = crate::turn::lies(p)[last - 1];
    let [w, h, _] = crate::views::size_of(p);
    let [a, b] = lie.plan_point([x, y], w, h);
    t.thickness_at(last, a, b).unwrap()
}

/// At each of `points`, a point of the plan as it first lay, the material
/// left at the end stands no lower than the part's face, whose height as
/// the material lies turned `face` gives at a point of the plan, and no
/// more than one of the end mill's levels above it: of the face within a
/// cell of the point, the material stands no lower than its lowest and no
/// higher than its highest and a level, so that the steepness of the face
/// across a cell does not count.
pub(super) fn held_to_the_face(what: &str, p: &Project, t: &Timeline, points: &[[f64; 2]], face: impl Fn(f64, f64) -> f64) {
    // The cell the timeline gives the least thickness of.
    let cell = t.cell;
    for &[x, y] in points {
        let near: Vec<f64> = [(0.0, 0.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)]
            .iter()
            .map(|(dx, dy)| face(x + dx * cell, y + dy * cell))
            .collect();
        let (low, high) = near.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &z| (l.min(z), h.max(z)));
        let thick = thick_at(p, t, x, y);
        assert!(thick > low - 0.03, "{what}: at {x}, {y} cut {} into the face", low - thick);
        assert!(thick < high + STEPDOWN + 0.03, "{what}: at {x}, {y} {} left on the face", thick - high);
    }
}

/// Points over a bevel, its foot along y = `foot` of the plan as the
/// material first lay and `wide` across: three across at each of `xs`.
pub(super) fn across_a_bevel(foot: f64, wide: f64, xs: [f64; 3]) -> Vec<[f64; 2]> {
    xs.iter().flat_map(|&x| [0.2, 0.5, 0.8].map(|t| [x, foot + t * wide])).collect()
}

/// The height of a bevel's face as the material lies turned, its foot along
/// y = `foot` of the plan at `low`, rising to `high` `wide` across.
pub(super) fn bevel_face(foot: f64, wide: f64, low: f64, high: f64) -> impl Fn(f64, f64) -> f64 {
    move |_, y| low + ((y - foot) / wide).clamp(0.0, 1.0) * (high - low)
}

/// After a turn over, the pocket held to the slope of the bevel underneath
/// is built and simulated with no problem; it cuts into the part nowhere;
/// over the bevel, at three places along it and three across, the material
/// stands on the bevel's face, no lower and no more than a level higher;
/// over the rest of the underside it is as it was. If this fails, the
/// owner's bevel underneath is gouged by the pocket that cuts it, left, or
/// the pocket clears where it was not asked to.
fn a_bevel_underneath_is_cut_after_a_turn(about: Axis) {
    let (p, t) = cut_after_a_turn(&block(), about);
    // The bevel's foot is along y = 6 as the material first lay, from x =
    // 20 to 40, 9.5 above the bottom it lies on turned over; its top edge
    // 11, at y = 6 + w.
    let points = across_a_bevel(6.0, width(), [25.0, 30.0, 35.0]);
    held_to_the_face(&format!("{about:?}"), &p, &t, &points, bevel_face(6.0, width(), 9.5, 11.0));
    for (x, y) in [(30.0, 25.0), (3.0, 45.0)] {
        let thick = thick_at(&p, &t, x, y);
        assert!((thick - SIZE[2]).abs() < 0.02, "{about:?}: at {x}, {y} the material is {thick} thick");
    }
}

#[test]
fn a_bevel_underneath_is_cut_after_a_turn_about_x() {
    a_bevel_underneath_is_cut_after_a_turn(Axis::X);
}

#[test]
fn a_bevel_underneath_is_cut_after_a_turn_about_y() {
    a_bevel_underneath_is_cut_after_a_turn(Axis::Y);
}

/// The owner's part: a plate 3 thick, a pad on its underside, the pad's rim
/// along y = 8 of it bevelled at 70.3° 1 up from x = 15 to 35, 2.79 wide;
/// beyond the bevel's foot the plate is 1.35 thinner than at the pad. In
/// material 3 thick, at 10, 10, turned over about X: the pocket held to the
/// bevel cuts into the part nowhere, and at three places along the bevel
/// and three across the material stands on its face, no lower and no more
/// than a level higher; the pad's face far from the bevel is as it was. If
/// this fails, the owner's bevel is gouged or left.
#[test]
fn the_owners_bevel_underneath_is_cut_after_a_turn() {
    let (drop, angle) = (1.0, 70.3);
    let (p, t) = cut_after_a_turn(&owners_under(), Axis::X);
    let wide = drop * f64::to_radians(angle).tan();
    // As it lies turned over, the pad's face is at the stock's top, 3, the
    // bevel's foot 1 below it at y = 8 of the part.
    let points = across_a_bevel(10.0 + 8.0, wide, [10.0 + 20.0, 10.0 + 25.0, 10.0 + 30.0]);
    held_to_the_face("the owner's bevel", &p, &t, &points, bevel_face(10.0 + 8.0, wide, 2.0, 3.0));
    let thick = thick_at(&p, &t, 10.0 + 25.0, 10.0 + 25.0);
    assert!((thick - 3.0).abs() < 0.02, "over the pad's face the material is {thick} thick");
}

/// The owner's part, underneath, as
/// [`the_owners_bevel_underneath_is_cut_after_a_turn`] lays it.
pub(super) fn owners_under() -> Under {
    let part = upside_down(&pad_bevelled_along(1.65, 1.0, 70.3), 3.0);
    Under { faces: plane_faces(&part), part, size: [70.0, 66.0, 3.0], at: [10.0, 10.0], lift: 0.0 }
}

/// The fixture's block with its top edges rounded to 2 all round instead,
/// turned upside down with its faces: the rounding underneath.
fn rounding_under() -> Under {
    let made = crate::edges::tests::rounded_block(2.0, 6);
    let flip = |v: [f64; 3]| [v[0], v[1], -v[2]];
    let faces = made
        .faces
        .iter()
        .map(|f| PartFace {
            normal: f.normal.map(flip),
            axis: f.axis.map(flip),
            at: f.at.map(|a| [a[0], a[1], 10.0 - a[2]]),
            ..f.clone()
        })
        .collect();
    Under { part: upside_down(&made.triangles, 10.0), faces, size: SIZE, at: [10.0, 6.0], lift: 1.0 }
}

/// A rounding of 2 all round a block's underside, cut after a turn over
/// about X and about Y by a pocket held to its slope: nothing cut into the
/// part, and at three places along its long side and three across it the
/// material stands on the rounding's face, no lower and no more than a
/// level higher. If this fails, a rounding underneath is gouged when a
/// pocket cuts it.
#[test]
fn a_rounding_underneath_is_cut_after_a_turn() {
    for about in [Axis::X, Axis::Y] {
        let (p, t) = cut_after_a_turn(&rounding_under(), about);
        // As it lies turned over, the block's underside is 11 above the
        // bottom; the rounding's foot at its rim 9 above it, and at `u` in
        // from the rim 9 + √(4 - (2 - u)²).
        let points: Vec<[f64; 2]> = [15.0, 25.0, 35.0].iter().flat_map(|&x| [0.4, 1.0, 1.6].map(|u| [10.0 + x, 6.0 + u])).collect();
        let face = |_: f64, y: f64| {
            let u = (y - 6.0).clamp(0.0, 2.0);
            9.0 + (4.0 - (2.0 - u).powi(2)).sqrt()
        };
        held_to_the_face(&format!("the rounding, {about:?}"), &p, &t, &points, face);
    }
}
