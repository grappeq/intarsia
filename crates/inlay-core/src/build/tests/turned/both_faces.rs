//! A part cut from both faces of the material with steps tied to it on each:
//! the part's shapes seen from the face up on each side, the part as that
//! side sees it, on the one sheet of cells.
//!
//! - **The part with a recess underneath** (`recessed`, the tests of the turn
//!   make it): a plate of four sides, 10 thick, with a pocket in its top down
//!   to 6 and a recess in its underside up to 4, standing 1 above the bottom
//!   of material 12 thick. Side 1 clears the levels of its outline seen from
//!   the face first up: the material above its top and its pocket. After a
//!   turn over about X or about Y, the next side clears down to the part, seen
//!   from the face first underneath: the material below its underside and its
//!   recess. About X then Y, side 3, the face first up again, clears the
//!   levels of the top once more, and finds nothing left to cut. The stock
//!   ends as the part is: no step cuts into it, what is left over it is in the
//!   corners a round tool cannot reach, its material as thick as the part
//!   wherever it is measured, and nothing is said to be left between the
//!   sides, for nothing is cut from both faces over one another.
//! - **A part that is its own mirror** (a plate with the same pocket in its
//!   top and in its underside, square in the plate): the file of side 2, its
//!   recess seen from the face first underneath, is that of side 1, its
//!   pocket seen from the face first up, moved by where the turn takes the
//!   part, move for move; the file of side 3, about X then Y, the same pocket
//!   from the face first up again, moved by where the two turns take it.

use std::rc::Rc;

use super::{Over, Size};
use crate::against::{Grid, Maps, ModelMap};
use crate::features::Found;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, Layer, PlacedModel, Project, Step, ToModel, Up};
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::shapes::features_of_face;
use crate::turn::{Face, Turn};

/// The material's thickness.
const T: f64 = 12.0;

/// The material's size, whole cells or not.
fn sized(size: Size) -> [f64; 2] {
    if size == Size::Whole { [70.0, 50.0] } else { [70.02, 50.03] }
}

/// The part placed at `at`, `lift` off the bottom, standing on its own
/// bottom, unturned.
pub(in crate::build::tests) fn placed(part: &[Triangle], at: [f64; 2], lift: f64) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "2".repeat(64),
        name: "part.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at,
        lift,
        size: [1.0; 3],
    };
    crate::parts::sized(part, &placing)
}

/// A project of material `size` and [`T`] thick with `part` placed as
/// `placing` says, its shapes seen from the face first up and from the face
/// first underneath in the drawing, ids from 100, and no steps; with the ids
/// of the outline seen from each face.
pub(in crate::build::tests) fn with_both_faces(part: &[Triangle], placing: &PlacedModel, size: Size) -> (Project, [u32; 2], Vec<(u32, Found)>) {
    let mut p = crate::build::tests::project();
    p.base.thickness = T;
    let [w, h] = sized(size);
    p.machine.travel = [w + 10.0, h + 10.0];
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (w, h);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "part".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placing.clone()];
    design.regions.clear();
    let mut outlines = [0; 2];
    let mut every = Vec::new();
    for (k, face) in [Face::Top, Face::Bottom].into_iter().enumerate() {
        for found in features_of_face(part, None, placing, [w, h, T], face).unwrap().shapes {
            let id = 100 + design.regions.len() as u32;
            if found.feature.kind == FeatureKind::Outline {
                outlines[k] = id;
            }
            design.regions.push(DesignRegion {
                id,
                color: None,
                layer: 1,
                outer: found.region.outer.clone(),
                holes: found.region.holes.clone(),
                open: false,
                feature: Some(found.feature.clone()),
            });
            every.push((id, found));
        }
    }
    assert!(outlines.iter().all(|id| *id >= 100), "{outlines:?}");
    p.steps.clear();
    (p, outlines, every)
}

/// A pocket tied to the part on `shapes`, every level, the tool kept within
/// the outline.
pub(in crate::build::tests) fn tied(id: &str, shapes: Vec<u32>) -> Step {
    let mut step = super::super::tied_pocket_contour::tied_pocket(id, shapes, &["t-endmill"]);
    step.from_model.as_mut().unwrap().margin = 0.0;
    step
}

/// The turns of `over`, ids `t` and `u`.
pub(in crate::build::tests) fn turns(over: Over) -> Vec<Step> {
    let template = crate::build::tests::project().steps[0].clone();
    over.axes()
        .iter()
        .zip(["t", "u"])
        .map(|(&about, id)| Step { id: id.into(), name: id.into(), region_ids: Vec::new(), task: crate::project::Task::Turn(Turn::over(about)), from_model: None, ..template.clone() })
        .collect()
}

/// The map of the part on the project's grid, and the part at hand.
pub(in crate::build::tests) fn checked(p: &Project, part: &[Triangle]) -> (Maps, Parts) {
    let placing = &p.design.as_ref().unwrap().models[0];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(part, placing, Grid::of(p).unwrap(), p.base.thickness).unwrap()).unwrap();
    (maps, Parts::none().with(placing.id, Rc::new(crate::parts::placed(part, placing))))
}

/// The list with the part with a recess underneath, turned as `over` says.
fn recessed_list(size: Size, over: Over) -> (Project, Vec<Triangle>) {
    let part = crate::turn::tests::place::recessed();
    let placing = placed(&part, [10.0, 6.0], 1.0);
    let (mut p, [top, under], _) = with_both_faces(&part, &placing, size);
    let mut steps = vec![tied("top", vec![top])];
    steps.extend(turns(over));
    let mut down = tied("under", vec![under]);
    down.from_model.as_mut().unwrap().to_model = Some(ToModel::default());
    match over {
        Over::XThenY => {
            steps.insert(2, down);
            steps.push(tied("top-again", vec![top]));
        }
        _ => steps.push(down),
    }
    p.steps = steps;
    p.validate().unwrap();
    (p, part)
}

/// Takes the list through, checked against the part.
fn taken(p: &Project, part: &[Triangle]) -> Timeline {
    let (maps, parts) = checked(p, part);
    timeline_given(p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The case of the part with a recess underneath.
fn cut_from_both_faces(size: Size, over: Over) {
    let (p, part) = recessed_list(size, over);
    let t = taken(&p, &part);
    let case = format!("{size:?} {over:?}");
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{case} {}: {:?} {:?}", went.step_id, went.errors, went.problems);
        if !went.by_hand {
            assert!(went.part.as_ref().is_some_and(|b| b.is_ok()), "{case} {}", went.step_id);
        }
    }
    // Each step tied to the part cut what it is to: the step after the turn
    // clears down to the part, and side 3 finds nothing left.
    let cut = |id: &str| {
        let at = p.steps.iter().position(|s| s.id == id).unwrap();
        t.steps[at].part.as_ref().unwrap().as_ref().as_ref().unwrap().stats.cutting_length
    };
    assert!(cut("top") > 100.0 && cut("under") > 100.0, "{case}: {} {}", cut("top"), cut("under"));
    let check = t.models.iter().find(|m| m.model == 1).unwrap();
    assert_eq!(check.unchecked, None, "{case}");
    assert_eq!(check.turned.sides.len(), over.axes().len() + 1, "{case}");
    for side in &check.turned.sides {
        let worst = |w: &Option<crate::timeline::Worst>| w.as_ref().map(|w| (w.found.most, w.step_id.clone()));
        assert_eq!((worst(&side.tied), worst(&side.drawn)), (None, None), "{case}: side {} cuts into the part", side.side);
        if let Some(end) = &side.end {
            assert_eq!(end.cut_into, None, "{case}: side {}", side.side);
            // Left in the four corners of the pocket, or of the recess, that
            // a tool 3.175 across cannot reach, 2.32 mm² of them as they are
            // drawn, and along their walls, 60 mm round, the cells a wall
            // falls in, 0.05 wide: no more than 5.5 mm², and no higher than
            // the pocket is deep.
            assert_eq!(end.left_sloped, None, "{case}: side {}", side.side);
            if let Some(left) = end.left {
                assert!(left.area < 5.5 && left.most < 4.0 + 1e-3, "{case}: side {} leaves {left:?}", side.side);
            }
        }
    }
    assert!(check.turned.sides.iter().filter(|s| s.end.is_some()).count() == 2, "{case}: one end for each face");
    assert_eq!(check.turned.left_between, None, "{case}");
    // The material as thick as the part, measured as the material lies at
    // the end: the pocket's floor at 7 over the underside at 1, the recess's
    // ceiling at 5 under the top at 11, the part whole beside them, the
    // material whole off the part.
    let last = p.steps.len();
    let lie = crate::turn::lies(&p)[last - 1];
    let [w, h, _] = crate::views::size_of(&p);
    for (x, y, thick) in [(26.0, 19.0, 6.0), (45.5, 21.0, 6.0), (20.0, 30.0, 10.0), (3.0, 3.0, T), (66.0, 46.0, T)] {
        let [a, b] = lie.plan_point([x, y], w, h);
        let was = t.thickness_at(last, a, b).unwrap();
        assert!((was - thick).abs() < 0.02, "{case}: at {x}, {y} the material is {was} thick, not {thick}");
    }
}

#[test]
fn the_part_with_a_recess_underneath_whole_about_x() {
    cut_from_both_faces(Size::Whole, Over::X);
}

#[test]
fn the_part_with_a_recess_underneath_whole_about_y() {
    cut_from_both_faces(Size::Whole, Over::Y);
}

#[test]
fn the_part_with_a_recess_underneath_off_about_x() {
    cut_from_both_faces(Size::Off, Over::X);
}

#[test]
fn the_part_with_a_recess_underneath_off_about_y() {
    cut_from_both_faces(Size::Off, Over::Y);
}

#[test]
fn the_part_with_a_recess_underneath_off_about_x_then_y() {
    cut_from_both_faces(Size::Off, Over::XThenY);
}

/// The list is taken through to the same files twice, from nothing each
/// time.
#[test]
fn the_files_of_both_faces_are_the_same_every_time() {
    let (p, part) = recessed_list(Size::Off, Over::XThenY);
    let (a, b) = (taken(&p, &part), taken(&p, &part));
    let gcode = |t: &Timeline| t.files.iter().map(|f| f.built.as_ref().map(|b| b.gcode.clone())).collect::<Vec<_>>();
    assert_eq!(gcode(&a), gcode(&b));
    assert!(gcode(&a).iter().all(Option::is_some));
}

/// A plate 40 by 30 by 10 with the same pocket, 20 by 14 and 4 deep, square
/// in its top and in its underside: its own mirror about every axis of its
/// middle.
fn its_own_mirror() -> Vec<Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{band, cap, cap_down, inside_out};
    let (plate, hollow) = (rect(0.0, 0.0, 40.0, 30.0), rect(10.0, 8.0, 30.0, 22.0));
    let mut part = band(&plate, 10.0, &plate, 0.0);
    part.extend(band(&plate, 10.0, &hollow, 10.0));
    part.extend(inside_out(&band(&hollow, 10.0, &hollow, 6.0)));
    part.extend(cap(&hollow, 6.0));
    part.extend(inside_out(&band(&plate, 0.0, &hollow, 0.0)));
    part.extend(band(&hollow, 4.0, &hollow, 0.0));
    part.extend(cap_down(&hollow, 4.0));
    part
}

/// The list of the part that is its own mirror: its pocket from the face
/// first up, the turns, its pocket from the face first underneath, and about
/// X then Y its pocket from the face first up again. With the files' steps.
fn mirrored_list(size: Size, over: Over) -> Project {
    let part = its_own_mirror();
    let placing = placed(&part, [12.0, 9.0], 1.0);
    let (mut p, _, every) = with_both_faces(&part, &placing, size);
    let pocket = |face: Face| {
        let found = every.iter().filter(|(_, f)| crate::turn::shapes::face_of(&f.feature.key) == face && f.feature.kind == FeatureKind::Outline);
        found.map(|(id, _)| *id).collect::<Vec<_>>()
    };
    let mut steps = vec![tied("one", pocket(Face::Top))];
    steps.extend(turns(over));
    steps.insert(2, tied("two", pocket(Face::Bottom)));
    if over == Over::XThenY {
        steps.push(tied("three", pocket(Face::Top)));
    }
    p.steps = steps;
    p.validate().unwrap();
    p
}

/// The moves of a file, each line that moves the tool, its words.
fn moves(gcode: &str) -> Vec<Vec<String>> {
    gcode.lines().filter(|l| l.starts_with('G')).map(|l| l.split_whitespace().map(str::to_string).collect()).collect()
}

/// Where the moves `a` are not the moves `b` moved by `by`: every word the
/// same, but X and Y, which are `b`'s moved, to the thousandth the files
/// round to.
fn moved_differs(a: &[Vec<String>], b: &[Vec<String>], by: [f64; 2]) -> Vec<String> {
    let mut out = Vec::new();
    if a.len() != b.len() {
        out.push(format!("{} moves against {}", a.len(), b.len()));
    }
    for (k, (x, y)) in a.iter().zip(b).enumerate() {
        let same = x.len() == y.len()
            && x.iter().zip(y).all(|(u, v)| match (u.chars().next(), u[1..].parse::<f64>(), v.get(1..).map(str::parse::<f64>)) {
                (Some('X'), Ok(u1), Some(Ok(v1))) if v.starts_with('X') => (u1 - v1 - by[0]).abs() <= 0.001 + 1e-9,
                (Some('Y'), Ok(u1), Some(Ok(v1))) if v.starts_with('Y') => (u1 - v1 - by[1]).abs() <= 0.001 + 1e-9,
                _ => u == v,
            });
        if !same {
            out.push(format!("move {}: {x:?} against {y:?} moved by {by:?}", k + 1));
        }
    }
    out
}

/// The part that is its own mirror: each file after a turn is side 1's,
/// moved by where the turns take the part.
fn its_own_mirror_is_moved(size: Size, over: Over) {
    let p = mirrored_list(size, over);
    let t = timeline_given(&p, &mut Cache::default(), None, &Parts::none()).unwrap_or_else(|e| panic!("{e:?}"));
    let file_of = |id: &str| {
        let file = t.files.iter().find(|f| f.step_ids == [id.to_string()]).unwrap_or_else(|| panic!("no file of {id}"));
        moves(&file.built.as_ref().unwrap_or_else(|| panic!("{id}: {:?}", file.errors)).gcode)
    };
    let one = file_of("one");
    assert!(one.len() > 20);
    // Where the part lies after the turns: its middle, at 32, 24 as the
    // material first lay, is at w - 32 or h - 24 along each axis reversed.
    let [w, h] = sized(size);
    let lies = crate::turn::lies(&p);
    let mut later = vec!["two"];
    if over == Over::XThenY {
        later.push("three");
    }
    for id in later {
        let at = p.steps.iter().position(|s| s.id == id).unwrap();
        let (x, y) = lies[at].plan_flips().unwrap();
        let by = [if x { w - 64.0 } else { 0.0 }, if y { h - 48.0 } else { 0.0 }];
        let wrong = moved_differs(&file_of(id), &one, by);
        assert!(wrong.is_empty(), "{size:?} {over:?} {id}: {} differences: {:?}", wrong.len(), &wrong[..wrong.len().min(10)]);
    }
}

#[test]
fn its_own_mirror_whole_about_x() {
    its_own_mirror_is_moved(Size::Whole, Over::X);
}

#[test]
fn its_own_mirror_whole_about_y() {
    its_own_mirror_is_moved(Size::Whole, Over::Y);
}

#[test]
fn its_own_mirror_off_about_x_then_y() {
    its_own_mirror_is_moved(Size::Off, Over::XThenY);
}
