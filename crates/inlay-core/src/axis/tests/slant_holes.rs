//! Holes that are not blind and flat, drilled at a slant: one right through
//! the part, and one ending in a point, with a bit that has one; and what goes
//! right through the bar, by a bit's point and by a pocket's ring of waste
//! round the part. The bar and the hand-worked places are `slant_tied`'s.

use super::slant_tied::{clearing, cut_at, drills, held, lowest, made, tied, with, Way, FLOOR, PLAIN, ROUND};
use super::slant_tied_bar::refused;
use super::*;
use crate::build::{build, Part};
use crate::project::{FromModel, HoleEnd};
use crate::tools::{Tool, ToolKind};
use crate::turn::tests::bored::{pointed_part, through_part};
use crate::turn::tests::flat::{bar_with, flat_placed, turn_to, BAR};

const THROUGH: &str = "This cut would go right through the bar. That is not built yet with the bar turned to 30°: type a depth that ends inside the bar, or cut it with the bar at 0°, 90°, 180° or 270°.";
const ROUND_IT: &str = "Round the part this cut would go right through the bar, which is thin towards its edge with the bar turned to 30°. That is not built yet: type less for Clear round the part, or move the part further from the bar's edge.";

/// A bit 5 across with a point of `angle` degrees.
fn drill(p: &Project, angle: f64) -> Tool {
    let cutting = p.tools.iter().find(|t| t.id == "t-5").unwrap().cutting.clone();
    Tool { id: "t-drill".into(), tip_angle: Some(angle), cutting, flute_length: Some(60.0), length: Some(75.0), ..Tool::new("Ø5 Drill", ToolKind::Drill, 5.0) }
}

/// `part` in the bar as `flat` places it, turned to 30 with its hole drilled
/// by `tool`, to the part's own depth or, typed, to `z` from the axis.
fn bored(part: &(Vec<crate::model::Triangle>, Vec<crate::holes::PartFace>), end: HoleEnd, tool: Option<f64>, z: Option<f64>) -> Project {
    let mut p = bar_with(part, flat_placed(&part.0), BAR, BarShape::Rectangular, &[], &[30.0], Vec::new());
    p.tools = held(PLAIN, BAR).tools;
    p.tools.iter_mut().find(|t| t.id == "t-5").unwrap().flute_length = Some(48.0);
    let hole = p.design.as_ref().unwrap().regions.iter().find_map(|r| Some((r.id, r.feature.as_ref()?.hole?))).unwrap();
    assert_eq!(hole.1.end, end);
    let id = if tool.is_some() { "t-drill" } else { "t-5" };
    let task = serde_json::json!({ "type": "drill", "depth": 1.0, "toolId": id });
    let mut cut = tied(step("drill", vec![hole.0], serde_json::from_value(task).unwrap()));
    if let Some(angle) = tool {
        let bit = drill(&p, angle);
        p.tools.push(bit);
    }
    if let Some(z) = z {
        let half = 11.0 + 15.0 * 0.75f64.sqrt();
        cut.from_model.as_mut().unwrap().depths.insert(hole.0, FromModel::to_thousandths(half - z));
    }
    with(&p, vec![turn_to("t", 30.0), cut])
}

/// The height of the bar's underside `at` across at 30, both from the axis, by
/// hand: the face first underneath is at y c + 7.5 across and y / 2 - 15 c up.
fn under(at: f64) -> f64 {
    let c = 0.75f64.sqrt();
    (at - 7.5) / c / 2.0 - 15.0 * c
}

/// A hole right through the part is drilled to the part's bottom, 10 under the
/// flat and 7.37 under the axis, where 11 of the bar are still under it: into
/// that a depth is typed, and through it none.
#[test]
fn a_hole_through_the_part_is_drilled_to_the_parts_bottom() {
    let part = through_part(30.0);
    let at = PLAIN.in_the_file([13.0, 7.0, 0.0], BAR);
    assert!((at[2] + 6.5 + 0.75f64.sqrt()).abs() < 1e-9 && under(at[1]) < at[2] - 11.0, "{at:?}");
    let list = bored(&part, HoleEnd::Through, None, None);
    let built = made(&list, "drill");
    drills(&cut_at(&built.gcode, 30.0), at, "an end mill");
    assert_eq!(built.gcode, made(&list, "drill").gcode);
    // Its edge at the back meets the underside first, 2.5 on.
    let low = under(at[1] + 2.5);
    drills(&cut_at(&made(&bored(&part, HoleEnd::Through, None, Some(low + 0.05)), "drill").gcode, 30.0), [at[0], at[1], low + 0.05], "typed");
    assert_eq!(refused(&bored(&part, HoleEnd::Through, None, Some(low - 0.1))), [THROUGH]);
    // A bit with a point goes on until its full width is there.
    let cuts = cut_at(&made(&bored(&part, HoleEnd::Through, Some(118.0), None), "drill").gcode, 30.0);
    let point = 2.5 / 59f64.to_radians().tan();
    assert!((lowest(&cuts) - (at[2] - point)).abs() < 2e-3, "{}", lowest(&cuts));
}

/// A hole ending in a point of 118 degrees, drilled with a bit of that point:
/// its tip goes 2.5 / tan 59 under where the hole's full width ends.
#[test]
fn a_pointed_hole_is_drilled_to_its_point() {
    let list = bored(&pointed_part(30.0, 118.0), HoleEnd::Point, Some(118.0), None);
    let mut at = PLAIN.in_the_file(FLOOR, BAR);
    at[2] -= 2.5 / 59f64.to_radians().tan();
    let built = made(&list, "drill");
    drills(&cut_at(&built.gcode, 30.0), at, "a bit");
    assert_eq!(built.gcode, made(&list, "drill").gcode);
}

/// The point of a bit goes through the underside before its width does: of 90
/// degrees it is 2.5 high, and the underside rises 2.5 tan 30 = 1.44 to its
/// back edge. The tip is held against the bar over the hole's middle, where a
/// flat end as low would be 1.4 through it at the back.
#[test]
fn a_bits_point_does_not_leave_the_bar() {
    let part = pointed_part(30.0, 90.0);
    let at = PLAIN.in_the_file(FLOOR, BAR);
    let low = under(at[1]);
    let to = |z: f64| bored(&part, HoleEnd::Point, Some(90.0), Some(z));
    assert!((lowest(&cut_at(&made(&to(low + 0.05), "drill").gcode, 30.0)) - low - 0.05).abs() < 2e-3);
    assert!(low + 0.05 < under(at[1] + 2.5) - 1.3);
    assert_eq!(refused(&to(low - 0.05)), [THROUGH]);
}

/// The flat cleared, `margin` round the part.
fn ringed(way: Way, size: [f64; 3], margin: f64) -> Result<f64, Vec<String>> {
    let p = held(way, size);
    let mut clear = clearing(&p);
    clear.from_model.as_mut().unwrap().margin = margin;
    let p = with(&p, vec![turn_to("t", 30.0), clear]);
    let built = build(&p, "clear", Part::Pocket)?;
    assert_eq!(built.gcode, build(&p, "clear", Part::Pocket)?.gcode);
    Ok(lowest(&cut_at(&built.gcode, 30.0)))
}

/// A part at the bar's front. By hand, on the page: the bar's front top corner
/// is at 0 across and 30 c = 25.98 up, and its front face goes down from there
/// by 1.732 for each mm. The part's flat begins 8 across and is 22.12 up, so
/// that under it the bar ends nearer than 2.23 to the page's edge: a ring of
/// more than 5.77 goes through there. Lifted by none, it begins 10.5 across
/// and 17.79 up, and the bar ends at 4.73: 5.77 again. Further back the flat
/// is over the corner, and no ring goes through.
#[test]
fn a_ring_round_a_part_by_the_bars_edge_does_not_go_through_it() {
    for lift in [5.0, 0.0] {
        let front = Way { at: [40.0, 0.0], lift, ..PLAIN };
        let hole = front.in_the_file(FLOOR, BAR)[2];
        for margin in [0.0, 1.0, 3.0, 5.0, 5.6] {
            assert!((ringed(front, BAR, margin).unwrap() - hole).abs() < 2e-3, "{lift} {margin}");
        }
        for margin in [5.9, 6.5, 8.0, 12.0] {
            assert_eq!(ringed(front, BAR, margin).unwrap_err(), [ROUND_IT], "{lift} {margin}");
        }
    }
    for at in [9.0, 17.0, 23.0] {
        for margin in [0.0, 3.0, 8.0, 12.0] {
            assert!(ringed(Way { at: [40.0, at], ..PLAIN }, BAR, margin).is_ok(), "{at} {margin}");
        }
    }
}

/// In a round bar 44 across: lifted by 6, the flat is 2.56 under the axis and
/// ends 10.24 behind it, where the bar ends under it 21.85 behind: 11.61 of a
/// ring.
#[test]
fn a_ring_in_a_round_bar_does_not_go_through_it() {
    let way = Way { at: [40.0, 9.0], lift: 6.0, ..PLAIN };
    let flat = way.in_the_file([0.0, 18.0, 10.0], ROUND);
    assert!((flat[1] - 10.24).abs() < 0.01 && (flat[2] + 2.56).abs() < 0.01, "{flat:?}");
    ringed(way, ROUND, 11.4).unwrap();
    assert_eq!(ringed(way, ROUND, 11.8).unwrap_err(), [ROUND_IT]);
}
