//! A bevel on a part's underside, cut after a turn over by a pocket down to
//! the part held to its slope: the faces of every bevel are a slope beside
//! its edge, and the underside's slopes are found, keyed and laid as the
//! other shapes of the face first underneath.
//!
//! The part: a block 40 by 30 by 10, its edge along y = 0 on its underside
//! bevelled 1.5 up at 70° off upright from x = 10 to 30, standing 1 above
//! the bottom of material 12 thick at 10, 6.

use std::rc::Rc;

use crate::against::{Grid, Maps, ModelMap};
use crate::edges::plane_faces;
use crate::model::fixtures::{block_bevelled_along, upside_down};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, Layer, PlacedModel, Project, Step, ToModel, Up};
use crate::timeline::{timeline_given, Cache};
use crate::turn::shapes::{face_of, features_of_face};
use crate::turn::{Axis, Face, Turn};

/// The material: 70 by 50 by 12.
const SIZE: [f64; 3] = [70.0, 50.0, 12.0];

/// The bevel's width across the rim.
fn width() -> f64 {
    1.5 * 70f64.to_radians().tan()
}

/// The part with its bevel underneath.
fn part() -> Vec<Triangle> {
    upside_down(&block_bevelled_along(10.0, 30.0, 1.5, 70.0), 10.0)
}

/// The part placed at 10, 6, 1 off the bottom, standing on its own bottom.
fn placing(part: &[Triangle]) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "3".repeat(64),
        name: "part.step".into(),
        body: None,
        up: Up::PlusZ,
        turn: 0.0,
        at: [10.0, 6.0],
        lift: 1.0,
        size: [1.0; 3],
    };
    crate::parts::sized(part, &placing)
}

/// A project with the part's shapes of both faces in the drawing, read with
/// its faces, a turn over about `about` and after it a pocket down to the
/// part held to the underside's slopes; with the slopes' ids.
fn turned(about: Axis) -> (Project, Vec<u32>) {
    let part = part();
    let faces = plane_faces(&part);
    let placed = placing(&part);
    let mut p = crate::build::tests::project();
    p.base.thickness = SIZE[2];
    p.machine.travel = [SIZE[0] + 10.0, SIZE[1] + 10.0];
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (SIZE[0], SIZE[1]);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "part".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placed.clone()];
    design.regions.clear();
    let mut slopes = Vec::new();
    for face in [Face::Top, Face::Bottom] {
        for found in features_of_face(&part, Some(&faces), &placed, SIZE, face).unwrap().shapes {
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
    let mut pocket = super::super::tied_pocket_contour::tied_pocket("under", slopes.clone(), &["t-endmill"]);
    pocket.from_model.as_mut().unwrap().to_model = Some(ToModel::default());
    p.steps = vec![turn, pocket];
    p.validate().unwrap();
    (p, slopes)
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

/// After a turn over, the pocket held to the slope of the bevel underneath
/// is built and simulated with no problem; it cuts into the part nowhere;
/// over the bevel the material is taken down to the part's underside or
/// below, and over the rest of the underside it is as it was. If this
/// fails, the owner's bevel underneath is gouged by the pocket that cuts it,
/// or the pocket clears where it was not asked to.
fn a_bevel_underneath_is_cut_after_a_turn(about: Axis) {
    let (p, _) = turned(about);
    let part = part();
    let placed = &p.design.as_ref().unwrap().models[0];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&part, placed, Grid::of(&p).unwrap(), p.base.thickness).unwrap()).unwrap();
    let parts = Parts::none().with(placed.id, Rc::new(crate::parts::placed(&part, placed)));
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
    // How thick the material is at the end, measured as it lies: over the
    // bevel's middle no thicker than to the part's underside, 11 above the
    // first bottom; over the underside far from the bevel, and off the
    // part, whole.
    let last = p.steps.len();
    let lie = crate::turn::lies(&p)[last - 1];
    let [w, h, _] = crate::views::size_of(&p);
    let thick = |x: f64, y: f64| {
        let [a, b] = lie.plan_point([x, y], w, h);
        t.thickness_at(last, a, b).unwrap()
    };
    let over = thick(30.0, 6.0 + width() / 2.0);
    assert!(over < 11.0 + 0.05, "{about:?}: over the bevel the material is {over} thick");
    for (x, y) in [(30.0, 25.0), (3.0, 45.0)] {
        assert!((thick(x, y) - SIZE[2]).abs() < 0.02, "{about:?}: at {x}, {y} the material is {} thick", thick(x, y));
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
