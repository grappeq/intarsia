//! What a pocket down to the part held to slopes tells of a slope left, in
//! the cases the first tests of it did not hold: a slope the tool never
//! comes beside, at every stepdown; material left only in a face's sharp
//! corners; two tools of two sizes; two slopes in one step, one cut and one
//! told of; a stepdown of the step's own beside a tool row's; and a slope
//! whose top lies above where the step starts.

use super::slopes_left::{depth_at, told, wide_and_narrow_mouths};
use super::*;
use crate::edges::tests::{plane, side_normal, Made};
use crate::geom::fixtures::rect;
use crate::model::fixtures::{band, cap, cap_down, pad_bevelled_along};

/// Builds the pocket held to the slopes of `part` (its faces `faces`) in a
/// stock `thickness` thick with `tools`, `to_model` as given and the
/// project changed by `set`: simulated with no problem, nothing cut into
/// the part beyond what the narrowest tool's radius allows for, every move
/// that cuts within the slopes grown by the bound of the widest, and the
/// same file and warnings built twice. Gives the preview, the slopes' ids
/// and the project.
fn built_with(
    what: &str,
    part: &[Triangle],
    faces: &[crate::holes::PartFace],
    thickness: f64,
    tools: &[&str],
    to_model: ToModel,
    set: impl Fn(&mut Project),
) -> (Preview, Vec<u32>, Project) {
    let (mut p, at, ids, _) = on_faces_read(part, faces, thickness, tools, to_model);
    set(&mut p);
    p.validate().unwrap();
    let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(alone.problems, [], "{what}");
    let sizes: Vec<f64> = tools.iter().map(|id| p.tools.iter().find(|t| t.id == *id).unwrap().diameter).collect();
    let (narrowest, widest) = (sizes.iter().copied().fold(f64::INFINITY, f64::min), sizes.iter().copied().fold(0.0, f64::max));
    let found = held(&alone.map, &map_of(&p, part), narrowest / 2.0, 0.0);
    assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
    let bound = offset(&union(&p.design.as_ref().unwrap().placed_regions(&ids)), crate::build::down_to_part::bound_past(widest) + 0.01);
    let moves = cutting(&alone.built);
    assert!(!moves.is_empty(), "{what}");
    for m in &moves {
        assert!(bound.iter().any(|r| r.contains([m[0], m[1]])), "{what}: the tool at {m:?}");
    }
    let again = preview_given(&p, "p", Part::Pocket, &at).unwrap();
    assert!(again.built.gcode == alone.built.gcode && again.built.warnings == alone.built.warnings, "{what}: built twice, two files");
    (alone, ids, p)
}

/// The id of the slope among `ids` of `p` whose shape holds the point
/// `x`, `y` of the stock.
fn slope_at(p: &Project, ids: &[u32], x: f64, y: f64) -> u32 {
    let design = p.design.as_ref().unwrap();
    *ids.iter().find(|&&id| design.placed_regions(&[id]).iter().any(|r| r.contains([x, y]))).unwrap()
}

/// The name of tool `id` of `p`.
fn name(p: &Project, id: &str) -> String {
    p.tools.iter().find(|t| t.id == id).unwrap().name.clone()
}

/// The two mouths, the narrow one's foot 4 wide, with a 6 mm end mill alone
/// at stepdowns of 0.4, 0.9, 1, 1.5 and 2: at every one the narrow mouth's
/// bevel, which the tool never comes beside, is told of as too narrow for
/// it, with the material left over it from the level at the plate's top,
/// a flat of the part, down to its foot, 1 mm; the wide mouth's bevel is
/// told of only at 1.5 and 2, where it is shallower than the stepdown. Over
/// the narrow bevel's foot the material stands as the level at the plate's
/// top left it. If this
/// fails, at a stepdown of 1 the narrow bevel keeps its whole 1 mm with no
/// word, as the rule for stairs a level high let it.
#[test]
fn a_slope_the_tool_never_comes_beside_is_told_of_at_every_stepdown() {
    let made = wide_and_narrow_mouths();
    for stepdown in [0.4, 0.9, 1.0, 1.5, 2.0] {
        let what = format!("at a stepdown of {stepdown}");
        let (alone, ids, p) = built_with(&what, &made.triangles, &made.faces, 12.0, &["t-six"], to(0.0), |p| {
            *p = super::super::super::with_stepdown(p, "t-six", stepdown);
        });
        // The part stands at 15, 15: the narrow mouth's bevel along y = 19.5
        // of it, the wide one's along y = 5.5.
        let (narrow, wide) = (slope_at(&p, &ids, 35.0, 15.0 + 19.5), slope_at(&p, &ids, 35.0, 15.0 + 5.5));
        // The bevels' top at 2 is the plate's top, a level at every
        // stepdown: from it to their foot at 3, 1 mm.
        let mut want = vec![format!(
            "Shape {narrow}, a sloped or curved face, is left with material up to 1 mm high over it, where the room beside it is too narrow for \"Ø6 end mill\" (6 mm). Add a narrower end mill to the step."
        )];
        if stepdown > 1.0 {
            want.push(format!(
                "Shape {wide}, a sloped or curved face, is left uncut, with material 1 mm high over it: it is shallower than the stepdown of {} mm of \"Ø6 end mill\". Set a stepdown under 1 mm, in the tool's row in the tool list, or with Edit beside the tool in this step.",
                num(stepdown)
            ));
        }
        let mut got: Vec<String> = told(&alone).into_iter().cloned().collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "{what}");
        // Over the narrow bevel's foot, as the level at the plate's top
        // left it.
        let d = depth_at(&alone, 35.0, 15.0 + 19.9);
        assert!(d < 2.0 + 0.06, "{what}: over the narrow bevel's foot at depth {d}");
    }
}

/// A plate 42 by 20 by 10 with a pocket in its top whose mouth is a
/// parallelogram with corners of 45° and 135°, bevelled round 1 down at 45°
/// and upright below, down to a floor at 6: the foot's corners at 6, 6,
/// 26, 6, 34, 14 and 14, 14, so that its sides lie 8 apart, room for a
/// 6 mm end mill everywhere but in its two sharp corners.
fn sharp_mouth() -> Made {
    let s = std::f64::consts::SQRT_2;
    let plate = rect(0.0, 0.0, 42.0, 20.0);
    let foot = vec![[6.0, 6.0], [26.0, 6.0], [34.0, 14.0], [14.0, 14.0]];
    let rim = vec![[5.0 - s, 5.0], [25.0 + s, 5.0], [35.0 + s, 15.0], [15.0 - s, 15.0]];
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
    m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
    let top: Vec<Triangle> = band(&plate, 10.0, &rim, 10.0).into_iter().map(|t| facing(t, [0.0, 0.0, 1.0])).collect();
    m.add(plane([0.0, 0.0, 1.0]), top);
    // Each side of the bevel and of the wall below a plane, facing into
    // the pocket.
    let middle = [20.0, 10.0];
    for (a, za, b, zb) in [(&rim, 10.0, &foot, 9.0), (&foot, 9.0, &foot, 6.0)] {
        let all = band(a, za, b, zb);
        for k in 0..4 {
            let j = (k + 1) % 4;
            let out = [middle[0] - (a[k][0] + a[j][0]) / 2.0, middle[1] - (a[k][1] + a[j][1]) / 2.0, 0.0];
            let ts: Vec<Triangle> = all[2 * k..2 * k + 2].iter().map(|&t| facing(t, out)).collect();
            m.add(plane(normal(ts[0])), ts);
        }
    }
    m.add(plane([0.0, 0.0, 1.0]), cap(&foot, 6.0));
    m
}

/// Triangle `t` wound to face `out`, more than away from it.
fn facing(t: Triangle, out: [f64; 3]) -> Triangle {
    let n = normal(t);
    if n[0] * out[0] + n[1] * out[1] + n[2] * out[2] >= 0.0 {
        t
    } else {
        [t[0], t[2], t[1]]
    }
}

/// The unit normal of triangle `t` as it is wound.
fn normal(t: Triangle) -> [f64; 3] {
    let (a, b) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    [n[0] / l, n[1] / l, n[2] / l]
}

/// The height told of in `warning`, after "material up to".
fn high_in(warning: &str) -> f64 {
    warning.split("material up to ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse().ok()).unwrap_or(f64::NAN)
}

/// The bevel round the parallelogram's mouth with a 6 mm end mill at 0.4,
/// and with a 3.175 mm one beside it: the levels leave material over the
/// bevel only in the mouth's two corners of 45°, and it is told of as left
/// in its sharp corners, which a narrower end mill reaches, no higher than
/// the bevel's 1 mm: not as too narrow, since the room beside the bevel
/// is not. Over the bevel half way along its long sides the levels came
/// down in stairs. If this fails, a slope's sharp tips are blamed on the
/// room beside it, or the material left in them goes unsaid.
#[test]
fn material_left_only_in_a_faces_sharp_corners_is_told_of_so() {
    let made = sharp_mouth();
    for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
        let what = format!("{tools:?}");
        let (alone, ids, p) = built_with(&what, &made.triangles, &made.faces, 12.0, tools, to(0.0), |p| {
            for id in tools {
                *p = super::super::super::with_stepdown(p, id, 0.4);
            }
        });
        let narrowest = tools.last().unwrap();
        let tool = p.tools.iter().find(|t| t.id == *narrowest).unwrap();
        let got = told(&alone);
        assert_eq!(got.len(), 1, "{what}: {got:?}");
        let bevel = ids.iter().find(|id| got[0].starts_with(&format!("Shape {id}, "))).copied();
        assert!(bevel.is_some(), "{what}: {got:?}");
        assert!(
            got[0].ends_with(&format!(
                " mm high over it in its sharp corners, which an end mill narrower than \"{}\" ({} mm) reaches. Add one to the step.",
                tool.name,
                num(tool.diameter)
            )),
            "{what}: {got:?}"
        );
        let high = high_in(got[0]);
        assert!(high > 0.0 && high <= 1.0 + 1e-9, "{what}: {high}");
        // Half way along the long sides, 0.7 of the way down the bevel: cut
        // down to within a level of the face there, at 2.7.
        for (x, y) in [(15.0 + 16.0, 15.0 + 5.7), (15.0 + 24.0, 15.0 + 14.3)] {
            let d = depth_at(&alone, x, y);
            assert!(d > 2.7 - 0.4 - 0.06, "{what}: at {x}, {y} depth {d}");
        }
    }
}

/// The two mouths with a 6 mm end mill and a 3.175 mm one at 0.4: the
/// narrow mouth's bevel, which only the smaller comes beside, is cut by it
/// and nothing is told of; over the narrow bevel 0.8 of the way down, the
/// levels came down to within a level of its face. If this fails, a slope
/// a second tool takes is told of as left by the first.
#[test]
fn a_slope_only_the_smaller_of_two_tools_reaches_is_cut_and_not_told_of() {
    let made = wide_and_narrow_mouths();
    let (alone, _, _) = built_with("two tools", &made.triangles, &made.faces, 12.0, &["t-six", "t-endmill"], to(0.0), |p| {
        for id in ["t-six", "t-endmill"] {
            *p = super::super::super::with_stepdown(p, id, 0.4);
        }
    });
    assert_eq!(told(&alone), Vec::<&String>::new());
    for x in [30.0, 35.0, 40.0] {
        let d = depth_at(&alone, x, 15.0 + 19.8);
        assert!(d > 2.8 - 0.4 - 0.06, "at {x}: depth {d}");
    }
}

/// A plate 40 by 30 by 10 with two pockets in its top, each with its foot
/// 20 by 8, bevelled round its mouth 1 wide and upright below, down to a
/// floor at 6: the first's bevel 1 down, at 45°; the second's 3 down.
fn shallow_and_deep_bevels() -> Made {
    let plate = rect(0.0, 0.0, 40.0, 30.0);
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
    m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
    let mut top = Vec::new();
    for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 3.0], [0.0, 13.0, 40.0, 17.0], [0.0, 27.0, 40.0, 30.0], [0.0, 3.0, 9.0, 13.0], [31.0, 3.0, 40.0, 13.0], [0.0, 17.0, 9.0, 27.0], [31.0, 17.0, 40.0, 27.0]] {
        top.extend(cap(&rect(x0, y0, x1, y1), 10.0));
    }
    m.add(plane([0.0, 0.0, 1.0]), top);
    for (rim, foot, drop) in [(rect(9.0, 3.0, 31.0, 13.0), rect(10.0, 4.0, 30.0, 12.0), 1.0), (rect(9.0, 17.0, 31.0, 27.0), rect(10.0, 18.0, 30.0, 26.0), 3.0)] {
        let up = 1.0 / (1.0f64 + drop * drop).sqrt();
        m.sides(&rim, 10.0, &foot, 10.0 - drop, |k| side_normal(k, up, true));
        m.sides(&foot, 10.0 - drop, &foot, 6.0, |k| side_normal(k, 0.0, true));
        m.add(plane([0.0, 0.0, 1.0]), cap(&foot, 6.0));
    }
    m
}

/// A bevel 1 down and one 3 down, held to at once with a 6 mm end mill at
/// 1.5: the shallow one, between the level at the plate's top and the next,
/// is told of as shallower than the stepdown, with its 1 mm left; the deep one is cut in stairs no higher than a level and
/// not told of. If this fails, one slope's warning is given for both, or
/// for neither.
#[test]
fn of_two_slopes_in_one_step_one_is_cut_and_one_told_of() {
    let made = shallow_and_deep_bevels();
    let (alone, ids, p) = built_with("two bevels", &made.triangles, &made.faces, 12.0, &["t-six"], to(0.0), |p| {
        *p = super::super::super::with_stepdown(p, "t-six", 1.5);
    });
    let shallow = slope_at(&p, &ids, 35.0, 15.0 + 3.5);
    assert_eq!(
        told(&alone),
        [&format!(
            "Shape {shallow}, a sloped or curved face, is left uncut, with material 1 mm high over it: it is shallower than the stepdown of 1.5 mm of \"Ø6 end mill\". Set a stepdown under 1 mm, in the tool's row in the tool list, or with Edit beside the tool in this step."
        )]
    );
    // The deep bevel, from depth 2 at y = 17 to 5 at y = 18: cut to within a
    // level of its face half way down.
    for x in [30.0, 35.0, 40.0] {
        let d = depth_at(&alone, x, 15.0 + 17.5);
        assert!(d > 3.5 - 1.5 - 0.06, "at {x}: depth {d}");
    }
}

/// The owner's bevel, 1 down, with a 6 mm end mill and a 3.175 mm one, one
/// at its tool row's stepdown and the other at the step's own: with the
/// 6 mm at the step's 2 and the 3.175 at its row's 1.5, the warning names
/// the 3.175's 1.5 and its row; with the 6 mm at its row's 2 and the 3.175
/// at the step's 1.5, the 3.175's 1.5 and the step's Edit alone. If this
/// fails, the warning sends the user to a place where the stepdown that
/// leaves the slope is not set.
#[test]
fn a_slope_left_names_where_the_finest_stepdown_is_set_when_two_tools_set_it_apart() {
    let part = pad_bevelled_along(1.65, 1.0, 70.3);
    let faces = crate::edges::plane_faces(&part);
    let own = |stepdown: f64| crate::project::CutOverride { stepdown: Some(stepdown), ..Default::default() };
    for (what, six_own, place) in [
        ("the 6 mm's own", true, "in the tool's row in the tool list, or with Edit beside the tool in this step"),
        ("the 3.175's own", false, "with Edit beside the tool in this step"),
    ] {
        let (alone, ids, p) = built_with(what, &part, &faces, 3.0, &["t-six", "t-endmill"], to(0.0), |p| {
            let (row, by_step, row_at, step_at) = if six_own { ("t-endmill", "t-six", 1.5, 2.0) } else { ("t-six", "t-endmill", 2.0, 1.5) };
            *p = super::super::super::with_stepdown(p, row, row_at);
            p.steps[0].cut_overrides.insert(by_step.into(), own(step_at));
        });
        let small = name(&p, "t-endmill");
        assert_eq!(
            told(&alone),
            [&format!(
                "Shape {}, a sloped or curved face, is left uncut, with material 1 mm high over it: it is shallower than the stepdown of 1.5 mm of \"{small}\". Set a stepdown under 1 mm, {place}.",
                ids[0]
            )],
            "{what}"
        );
    }
}

/// The owner's bevel, from the stock's top down to 1, with the step set to
/// start at 0.5: at a stepdown of 0.4 its levels within the bevel take it
/// down below the start and nothing is told of; at 1 it is told of with
/// the material from the start down to its foot, 0.5 mm, and a stepdown
/// under that. If this fails, a slope is measured from above where the
/// step starts, as if the material there were the step's to take.
#[test]
fn a_slope_whose_top_lies_above_the_start_is_measured_from_the_start() {
    let part = pad_bevelled_along(1.65, 1.0, 70.3);
    let faces = crate::edges::plane_faces(&part);
    let start = ToModel { start: 0.5, ..to(0.0) };
    for stepdown in [0.4, 1.0] {
        let what = format!("at a stepdown of {stepdown}");
        let (alone, ids, _) = built_with(&what, &part, &faces, 3.0, &["t-six"], start.clone(), |p| {
            *p = super::super::super::with_stepdown(p, "t-six", stepdown);
        });
        if stepdown < 0.5 {
            assert_eq!(told(&alone), Vec::<&String>::new(), "{what}");
        } else {
            assert_eq!(
                told(&alone),
                [&format!(
                    "Shape {}, a sloped or curved face, is left uncut, with material 0.5 mm high over it: it is shallower than the stepdown of 1 mm of \"Ø6 end mill\". Set a stepdown under 0.5 mm, in the tool's row in the tool list, or with Edit beside the tool in this step.",
                    ids[0]
                )],
                "{what}"
            );
        }
    }
}
