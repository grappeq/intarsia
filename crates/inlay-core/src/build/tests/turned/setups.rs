//! A part's shapes seen from the face first underneath, tied to after a
//! turn over, among the rest of a project: a turn measured from a locator
//! hole, a second part tied on the other side, a drawing scaled onto the
//! material. Each held against the list without the rest, whose files the
//! rest must not change but as it says; the scaled drawing against the
//! refusal of a step on the part's shapes with no turn.
//!
//! The part: the round plate of [`super::asked`], 30 across with a hole 8
//! across, standing on the bottom.

use super::asked::{listed, outline, plate, sized, upright, T};
use super::scenes::circle;
use super::Size;
use crate::build::{build_given, Part};
use crate::features::Found;
use crate::parts::Parts;
use crate::project::{DesignRegion, Layer, PlacedModel, Project, Step, Task};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::features_of_face;
use crate::turn::{Axis, Face, Lie, Turn};
use std::rc::Rc;

fn lie_of(about: Axis) -> Lie {
    Lie::FIRST.turned(Turn::over(about))
}

/// The plate on the bottom, as the side it is seen from places it.
fn seen(id: u32, at: [f64; 2]) -> PlacedModel {
    PlacedModel { id, lift: 0.0, at, ..upright(&plate(false, 8.0).0) }
}

/// A contour round the plate's outline, tied to it, with tabs by spacing.
fn ring(id: &str, found: &[Found]) -> Step {
    super::super::tied_pocket_contour::tied_contour(id, vec![outline(found)], true)
}

/// The turned list of material `size`, turned over `about`: the plate,
/// placed so that, turned, it lies at `at`, its shapes seen from the face
/// first underneath, and the contour `b-ring` after the turn.
fn turned(size: Size, about: Axis, at: [f64; 2]) -> Project {
    let [w, h] = sized(size);
    let under = placed_as_lying(&seen(1, at), lie_of(about), [w, h, T]).unwrap();
    listed(size, &plate(false, 8.0), &under, Face::Bottom, &[about], &|found| vec![ring("b-ring", found)]).0
}

/// The file of step `id`, the plates of `p` at hand.
fn file(p: &Project, id: &str) -> String {
    let part = plate(false, 8.0).0;
    let parts = p.design.as_ref().unwrap().models.iter().fold(Parts::none(), |parts, m| parts.with(m.id, Rc::new(crate::parts::placed(&part, m))));
    let built = build_given(p, id, Part::Pocket, None, None, &parts).unwrap_or_else(|e| panic!("{id}: {e:?}"));
    assert!(built.gcode.lines().count() > 20, "{id}: {}", built.gcode);
    built.gcode
}

/// The numbers after `X` and `Y` in each line of a file, and the line with
/// them taken out.
fn split(line: &str) -> (Option<f64>, Option<f64>, String) {
    let (mut x, mut y, mut rest) = (None, None, Vec::new());
    for word in line.split_whitespace() {
        match (word.chars().next(), word.get(1..).and_then(|n| n.parse::<f64>().ok())) {
            (Some('X'), Some(n)) => x = Some(n),
            (Some('Y'), Some(n)) => y = Some(n),
            _ => rest.push(word),
        }
    }
    (x, y, rest.join(" "))
}

/// Of two files, what every X of `b` is less than `a`'s, and every Y: the
/// same for every line, within the thousandth a file rounds to; every other
/// word the same but in the lines of words. None where they differ
/// otherwise.
fn moved_by(a: &str, b: &str) -> Result<[f64; 2], String> {
    let code = |s: &str| s.lines().filter(|l| !l.starts_with('(') && !l.starts_with(';')).map(str::to_string).collect::<Vec<_>>();
    let (a, b) = (code(a), code(b));
    if a.len() != b.len() {
        return Err(format!("{} lines against {}", b.len(), a.len()));
    }
    let mut by: [Option<f64>; 2] = [None, None];
    for (n, (p, q)) in a.iter().zip(&b).enumerate() {
        let ((px, py, pr), (qx, qy, qr)) = (split(p), split(q));
        if pr != qr {
            return Err(format!("line {n}: {q} against {p}"));
        }
        for (k, (u, v)) in [(px, qx), (py, qy)].into_iter().enumerate() {
            match (u, v) {
                (Some(u), Some(v)) => {
                    let d = u - v;
                    match by[k] {
                        None => by[k] = Some(d),
                        Some(e) if (e - d).abs() <= 0.002 + 1e-9 => {}
                        Some(e) => return Err(format!("line {n}: moved by {d} against {e}: {q} against {p}")),
                    }
                }
                (None, None) => {}
                _ => return Err(format!("line {n}: {q} against {p}")),
            }
        }
    }
    Ok([by[0].unwrap_or(0.0), by[1].unwrap_or(0.0)])
}

/// After a turn measured from a locator hole, a contour on the part's
/// shapes seen from the face first underneath is cut as from the corner,
/// every point moved by where the hole lies from the corner the work is
/// measured from, as the material lies: the same lines, the plate where it
/// lies. Its hole drawn at (6, 6), and the second at (62, 44), each probed
/// before the turn. If this fails, a contour on a part's underside after a
/// turn measured from a hole is cut away from the part.
#[test]
fn a_tied_step_after_a_turn_from_a_locator_hole_is_measured_from_the_hole() {
    for about in [Axis::Y, Axis::X] {
        for size in [Size::Whole, Size::Off] {
            let [w, h] = sized(size);
            let mut corner = turned(size, about, [18.0, 9.0]);
            let design = corner.design.as_mut().unwrap();
            design.regions.push(circle(30, [6.0, 6.0], 3.0));
            design.regions.push(circle(31, [62.0, 44.0], 3.0));
            let template = corner.steps[0].clone();
            let probe = Step {
                id: "l".into(),
                name: "l".into(),
                region_ids: vec![30, 31],
                from_model: None,
                task: Task::Locate(crate::locate::Locate { tool_id: Some("t-endmill".into()), ..crate::locate::Locate::new(crate::locate::With::Probe) }),
                ..template
            };
            corner.steps.insert(0, probe);
            corner.validate().unwrap();
            let mut hole = corner.clone();
            if let Task::Turn(turn) = &mut hole.steps[1].task {
                turn.origin = Some(crate::locate::TurnOrigin { hole: 30, second: Some(31) });
            }
            hole.validate().unwrap();
            let case = format!("{about:?} {size:?}");
            let by = moved_by(&file(&corner, "b-ring"), &file(&hole, "b-ring")).unwrap_or_else(|e| panic!("{case}: {e}"));
            // The hole as the material lies, from the corner the work is
            // measured from with no hole.
            let at = lie_of(about).plan_point([6.0, 6.0], w, h);
            assert!((by[0] - at[0]).abs() < 0.002 && (by[1] - at[1]).abs() < 0.002, "{case}: moved by {by:?}, the hole lies at {at:?}");
        }
    }
}

/// The plate's shapes seen from `face`, as `placing` places it on material
/// `size`, as regions from `first` on the layer of part `placing.id`.
fn shapes(placing: &PlacedModel, size: [f64; 3], face: Face, first: u32) -> Vec<DesignRegion> {
    let part = plate(false, 8.0);
    features_of_face(&part.0, Some(&part.1), placing, size, face)
        .unwrap()
        .shapes
        .into_iter()
        .enumerate()
        .map(|(i, f)| DesignRegion { id: first + i as u32, color: None, layer: placing.id, outer: f.region.outer, holes: f.region.holes, open: false, feature: Some(f.feature) })
        .collect()
}

/// Two plates in material 110 by 50: part 1 at (18, 9) tied on the side
/// first up by contour `a-ring` before the turn over about `about`, part 2
/// lying at (62, 9) after it, tied on the side then up by `b-ring`. Where
/// `a` or `b` is false, without that part, its shapes and its step.
fn two(about: Axis, a: bool, b: bool) -> Project {
    let size = [110.0, 50.0, T];
    let mut p = listed(Size::Whole, &plate(false, 8.0), &seen(1, [18.0, 9.0]), Face::Top, &[about], &|_| Vec::new()).0;
    p.machine.travel = [120.0, 60.0];
    let one = seen(1, [18.0, 9.0]);
    let other = placed_as_lying(&seen(2, [62.0, 9.0]), lie_of(about), size).unwrap();
    let (first, second) = (shapes(&one, size, Face::Top, 100), shapes(&other, size, Face::Bottom, 200));
    let as_found = |regions: &[DesignRegion]| regions.iter().map(|r| Found { region: crate::geom::Region::with_holes(r.outer.clone(), r.holes.clone()), feature: r.feature.clone().unwrap() }).collect::<Vec<_>>();
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (size[0], size[1]);
    design.layers = vec![Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None }];
    design.models.clear();
    design.regions.clear();
    let turn = p.steps.remove(0);
    let mut steps = Vec::new();
    if a {
        design.layers.push(Layer { id: 1, name: "one".into(), hidden: false, locked: true, color: None, model: Some(1) });
        design.models.push(one);
        design.regions.extend(first.clone());
        steps.push(offset_ids(ring("a-ring", &as_found(&first)), 100));
    }
    steps.push(turn);
    if b {
        design.layers.push(Layer { id: 2, name: "two".into(), hidden: false, locked: true, color: None, model: Some(2) });
        design.models.push(other);
        design.regions.extend(second.clone());
        steps.push(offset_ids(ring("b-ring", &as_found(&second)), 200));
    }
    p.steps = steps;
    p.validate().unwrap();
    p
}

/// A step made by [`ring`] names its shape from 100: move it to `first`.
fn offset_ids(mut step: Step, first: u32) -> Step {
    let moved = |id: u32| id - 100 + first;
    step.region_ids = step.region_ids.iter().map(|&id| moved(id)).collect();
    if let Some(tie) = step.from_model.as_mut() {
        tie.built = tie.built.iter().map(|(id, v)| (moved(*id), *v)).collect();
    }
    step
}

/// Two parts at once, one tied on each side: each contour's file is the
/// file of the same list without the other part, line for line. If this
/// fails, a part on one side moves or changes the cut round a part on the
/// other.
#[test]
fn two_parts_one_tied_on_each_side_are_cut_as_each_alone() {
    for about in [Axis::Y, Axis::X] {
        let both = two(about, true, true);
        assert_eq!(file(&both, "a-ring"), file(&two(about, true, false), "a-ring"), "{about:?}");
        assert_eq!(file(&both, "b-ring"), file(&two(about, false, true), "b-ring"), "{about:?}");
    }
}

/// A drawing scaled onto the material: a part's shapes are in the
/// material's own millimetres, as its part is, and the app works a scale
/// into the drawn shapes alone. A step after a turn on a part's shapes seen
/// from the face first underneath, in a drawing scaled by 2, is refused in
/// the words a step on the shapes of the face first up is, with no turn:
/// never cut with its shapes scaled. If this fails, a contour round a
/// part's underside is cut twice as far out.
#[test]
fn a_scaled_drawing_refuses_a_step_on_a_parts_underside_in_words() {
    let said = |p: &Project, id: &str| {
        let part = plate(false, 8.0).0;
        let parts = p.design.as_ref().unwrap().models.iter().fold(Parts::none(), |parts, m| parts.with(m.id, Rc::new(crate::parts::placed(&part, m))));
        build_given(p, id, Part::Pocket, None, None, &parts).err().unwrap_or_else(|| panic!("{id} was built"))
    };
    let scaled = |mut p: Project| {
        p.design.as_mut().unwrap().scale = 2.0;
        p
    };
    let first = listed(Size::Whole, &plate(false, 8.0), &seen(1, [18.0, 9.0]), Face::Top, &[], &|found| vec![ring("a-ring", found)]).0;
    let known = said(&scaled(first), "a-ring");
    assert!(format!("{known:?}").contains("in a drawing that is scaled or mirrored"), "{known:?}");
    for about in [Axis::Y, Axis::X] {
        let after = said(&scaled(turned(Size::Whole, about, [18.0, 9.0])), "b-ring");
        assert_eq!(after, known, "{about:?}");
    }
}
