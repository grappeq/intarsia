//! A pocket down to the part held to slopes, with its bound a quarter of
//! the widest tool and a hair wider than the tool, so that the tool stands
//! whole beside a slope's foot; and what it leaves over a slope past the
//! stairs of its levels, told of: a slope shallower than the stepdown, left
//! whole, and a slope with no room beside it for the tool.

use super::slopes_held::bevelled_mouth;
use super::*;
use crate::edges::tests::{plane, rounded_block, side_normal, Made};
use crate::geom::fixtures::rect;
use crate::model::fixtures::{cap, cap_down, pad_bevelled_along};

/// The warnings of `preview` that tell of a slope left.
pub(super) fn told(preview: &Preview) -> Vec<&String> {
    preview.built.warnings.iter().filter(|w| w.contains("sloped or curved face")).collect()
}

/// Builds the pocket held to the slopes of `part` (its faces `faces`) in a
/// stock `thickness` thick with `tool` at `stepdown`: simulated with no
/// problem, nothing cut into the part, every move that cuts within the
/// slopes grown by the bound, and the same file and warnings built twice.
/// Gives the preview and the slopes' ids.
fn built(what: &str, part: &[Triangle], faces: &[crate::holes::PartFace], thickness: f64, tool: &str, stepdown: f64) -> (Preview, Vec<u32>) {
    let (p, at, ids, _) = on_faces_read(part, faces, thickness, &[tool], to(0.0));
    let p = super::super::super::with_stepdown(&p, tool, stepdown);
    let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(alone.problems, [], "{what}");
    let radius = p.tools.iter().find(|t| t.id == tool).unwrap().diameter / 2.0;
    let found = held(&alone.map, &map_of(&p, part), radius, 0.0);
    assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
    let widest = 2.0 * radius;
    let bound = offset(&union(&p.design.as_ref().unwrap().placed_regions(&ids)), crate::build::down_to_part::bound_past(widest) + 0.01);
    let moves = cutting(&alone.built);
    assert!(!moves.is_empty(), "{what}");
    for m in &moves {
        assert!(bound.iter().any(|r| r.contains([m[0], m[1]])), "{what}: the tool at {m:?}");
    }
    assert!(alone.built.notes.iter().any(|n| n.starts_with("Cleared down to the part in")), "{what}: {:?}", alone.built.notes);
    let again = preview_given(&p, "p", Part::Pocket, &at).unwrap();
    assert!(again.built.gcode == alone.built.gcode && again.built.warnings == alone.built.warnings, "{what}: built twice, two files");
    (alone, ids)
}

/// The depth of the stock's surface at `x`, `y` after `preview`, mm below
/// its top.
pub(super) fn depth_at(preview: &Preview, x: f64, y: f64) -> f64 {
    let cell = preview.map.cell;
    -(preview.map.at((x / cell) as usize, (y / cell) as usize) as f64)
}

/// The bound a pocket held to slopes is kept within, for a 6 mm end mill:
/// 1.25 times its width and 0.05 past the slope, 7.55.
#[test]
fn the_bound_of_a_pocket_held_to_slopes_is_a_quarter_wider_than_the_widest_tool() {
    assert!((crate::build::down_to_part::bound_past(6.0) - 7.55).abs() < 1e-12);
    assert!((crate::build::down_to_part::bound_past(3.175) - (1.25 * 3.175 + 0.05)).abs() < 1e-12);
}

/// The owner's bevel on a pad's top, 70.3° 1 down and 2.79 wide, in
/// material 3 thick with a 6 mm end mill at stepdowns of 0.4, 1 and 2: at
/// each built and simulated with no problem, nothing cut into the part and
/// every cut within the bound; at 0.4 cut in stairs down the bevel's face,
/// none more than a level high, and nothing told of; at 1, a stair of a
/// level, nothing told of; at 2 the bevel left uncut, told of with the
/// height left and a stepdown under the bevel's 1 mm, and beside its foot
/// the tool stood whole and cut down to it. If this fails, the owner's
/// bevel is refused as too narrow for the tool, gouged, or left with no
/// word.
#[test]
fn the_owners_bevel_builds_at_every_stepdown_and_is_told_of_where_left_whole() {
    let (drop, angle, low) = (1.0, 70.3, 1.65);
    let part = pad_bevelled_along(low, drop, angle);
    let faces = crate::edges::plane_faces(&part);
    let w = drop * f64::to_radians(angle).tan();
    for stepdown in [0.4, 1.0, 2.0] {
        let what = format!("at a stepdown of {stepdown}");
        let (alone, ids) = built(&what, &part, &faces, 3.0, "t-six", stepdown);
        assert_eq!(ids.len(), 1, "{what}");
        // The part stands at 15, 15; the bevel's foot along y = 8 of it,
        // from x = 15 to 35, at height 2; its top edge w further in, at 3.
        let face = |t: f64| 3.0 - (2.0 + t * drop);
        match stepdown {
            0.4 => {
                assert_eq!(told(&alone), Vec::<&String>::new(), "{what}");
                for x in [20.0, 25.0, 30.0] {
                    for t in [0.2, 0.5, 0.8] {
                        let left = face(t) - depth_at(&alone, 15.0 + x, 15.0 + 8.0 + t * w);
                        assert!(left > -0.06 && left < drop / 3.0 + 0.06, "{what}: at {x}, {t} of the way up, {left} left");
                    }
                }
            }
            1.0 => assert_eq!(told(&alone), Vec::<&String>::new(), "{what}"),
            _ => {
                assert_eq!(
                    told(&alone),
                    [&format!(
                        "Shape {}, a sloped or curved face, is left uncut, with material 1 mm high over it: it is shallower than the stepdown of 2 mm of \"Ø6 end mill\". Set a stepdown under 1 mm, in the tool's row in the tool list, or with Edit beside the tool in this step.",
                        ids[0]
                    )],
                    "{what}"
                );
                // Over the bevel's middle, the material as it was.
                assert!(depth_at(&alone, 15.0 + 25.0, 15.0 + 8.0 + 0.5 * w).abs() < 0.02, "{what}");
            }
        }
        // Beside the foot, the tool's whole width out, cut down to the foot.
        let beside = depth_at(&alone, 15.0 + 25.0, 15.0 + 8.0 - 3.0);
        assert!((beside - 1.0).abs() < 0.03, "{what}: beside the foot at depth {beside}");
    }
}

/// With the stepdown set by the step itself, the warning names the step's
/// Edit alone, where the tool's row would change nothing.
#[test]
fn a_bevel_left_whole_by_the_steps_own_stepdown_names_the_steps_edit() {
    let part = pad_bevelled_along(1.65, 1.0, 70.3);
    let (mut p, at, ids, _) = on_faces(&part, 3.0, &["t-six"], to(0.0));
    let step = p.steps.iter_mut().find(|s| s.id == "p").unwrap();
    step.cut_overrides.insert("t-six".into(), crate::project::CutOverride { stepdown: Some(1.5), ..Default::default() });
    let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
    assert_eq!(alone.problems, []);
    assert_eq!(
        told(&alone),
        [&format!(
            "Shape {}, a sloped or curved face, is left uncut, with material 1 mm high over it: it is shallower than the stepdown of 1.5 mm of \"Ø6 end mill\". Set a stepdown under 1 mm, with Edit beside the tool in this step.",
            ids[0]
        )]
    );
}

/// An inside bevel round a pocket's mouth, 1 down at 45°, and a rounding of
/// 2 all round a block's top, each at a stepdown of 0.4: cut, nothing cut
/// into the part, and nothing told of. If this fails, a slope the levels
/// reach is told of as left, or the corners a round tool leaves in every
/// pocket are.
#[test]
fn an_inside_bevel_and_a_rounding_at_a_stepdown_that_fits_are_cut_with_nothing_told() {
    let rounding = rounded_block(2.0, 6);
    let mouth = bevelled_mouth(false);
    for (what, made, at) in [("a rounding", &rounding, [15.0 + 20.0, 15.0 + 0.5]), ("an inside bevel", &mouth, [15.0 + 20.0, 15.0 + 7.5])] {
        let (alone, _) = built(what, &made.triangles, &made.faces, 12.0, "t-six", 0.4);
        assert_eq!(told(&alone), Vec::<&String>::new(), "{what}");
        // Over the slope near its top, taken down past the part's top.
        assert!(depth_at(&alone, at[0], at[1]) > 2.0 - 0.05, "{what}: {}", depth_at(&alone, at[0], at[1]));
    }
}

/// A plate 40 by 30 by 10 with two pockets in its top, each bevelled round
/// its mouth 1 down at 45° and upright below, down to a floor at 6: one with
/// its foot 20 by 8, wide enough for a 6 mm end mill; one with its foot 20
/// by 4, narrower than it.
pub(super) fn wide_and_narrow_mouths() -> Made {
    let plate = rect(0.0, 0.0, 40.0, 30.0);
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
    m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
    let mut top = Vec::new();
    for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 5.0], [0.0, 15.0, 40.0, 19.0], [0.0, 25.0, 40.0, 30.0], [0.0, 5.0, 9.0, 15.0], [31.0, 5.0, 40.0, 15.0], [0.0, 19.0, 9.0, 25.0], [31.0, 19.0, 40.0, 25.0]] {
        top.extend(cap(&rect(x0, y0, x1, y1), 10.0));
    }
    m.add(plane([0.0, 0.0, 1.0]), top);
    for (rim, foot) in [(rect(9.0, 5.0, 31.0, 15.0), rect(10.0, 6.0, 30.0, 14.0)), (rect(9.0, 19.0, 31.0, 25.0), rect(10.0, 20.0, 30.0, 24.0))] {
        m.sides(&rim, 10.0, &foot, 9.0, |k| side_normal(k, std::f64::consts::FRAC_1_SQRT_2, true));
        m.sides(&foot, 9.0, &foot, 6.0, |k| side_normal(k, 0.0, true));
        m.add(plane([0.0, 0.0, 1.0]), cap(&foot, 6.0));
    }
    m
}

/// Two inside bevels held to at once with a 6 mm end mill at 0.4: the wide
/// pocket's is cut and not told of; the narrow one's, where the tool has no
/// room at the levels within it, is told of with the height left over it,
/// from the part's top at the level above down to its foot, and a narrower
/// end mill. Nothing is cut into the part. If this fails, a slope the tool
/// cannot reach is left with no word, or one it reaches is told of.
#[test]
fn a_slope_with_no_room_beside_it_for_the_tool_is_told_of() {
    let made = wide_and_narrow_mouths();
    let (alone, ids) = built("two mouths", &made.triangles, &made.faces, 12.0, "t-six", 0.4);
    assert_eq!(ids.len(), 2, "{ids:?}");
    // The part stands at 15, 15: the narrow mouth's bevel along y = 19.5.
    let p = on_faces_read(&made.triangles, &made.faces, 12.0, &["t-six"], to(0.0)).0;
    let design = p.design.as_ref().unwrap();
    let narrow = *ids.iter().find(|&&id| design.placed_regions(&[id]).iter().any(|r| r.contains([15.0 + 20.0, 15.0 + 19.5]))).unwrap();
    assert_eq!(
        told(&alone),
        [&format!(
            "Shape {narrow}, a sloped or curved face, is left with material up to 1 mm high over it, where the room beside it is too narrow for \"Ø6 end mill\" (6 mm). Add a narrower end mill to the step."
        )]
    );
    // The wide mouth's bevel near its foot is cut down to the stairs.
    assert!(depth_at(&alone, 15.0 + 20.0, 15.0 + 5.8) > 2.6 - 0.06, "{}", depth_at(&alone, 15.0 + 20.0, 15.0 + 5.8));
}

/// A pocket that clears only what is left, at a stepdown of 2, after the
/// same pocket at 0.4 took the owner's bevel down in stairs: nothing told
/// of, since the steps before took the slope; and after a pocket that did
/// not touch it (none before), told of as when alone. If this fails, a
/// pocket that clears what is left tells of a slope already cut.
#[test]
fn a_pocket_that_clears_what_is_left_tells_of_no_slope_the_steps_before_took() {
    use crate::timeline::{timeline_given, Cache};
    let part = pad_bevelled_along(1.65, 1.0, 70.3);
    let (p, at, _, _) = on_faces(&part, 3.0, &["t-six"], to(0.0));
    let mut first = p.steps[0].clone();
    first.cut_overrides.insert("t-six".into(), crate::project::CutOverride { stepdown: Some(0.4), ..Default::default() });
    let mut rest = p.steps[0].clone();
    rest.id = "q".into();
    rest.cut_overrides.insert("t-six".into(), crate::project::CutOverride { stepdown: Some(2.0), ..Default::default() });
    if let Task::Pocket { rest: r, .. } = &mut rest.task {
        *r = true;
    }
    for (what, steps, told_of) in [("after the stairs", vec![first, rest.clone()], false), ("alone", vec![rest], true)] {
        let mut q = p.clone();
        q.steps = steps;
        q.validate().unwrap();
        let t = timeline_given(&q, &mut Cache::default(), None, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let last = t.steps.last().unwrap();
        assert!(last.errors.is_empty(), "{what}: {:?}", last.errors);
        let built = last.part.as_ref().unwrap().as_ref().as_ref().unwrap();
        let told = built.warnings.iter().chain(&last.warnings).filter(|w| w.contains("sloped or curved face")).count();
        assert_eq!(told, usize::from(told_of), "{what}: {:?}", built.warnings);
    }
}
