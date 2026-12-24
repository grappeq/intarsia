//! A part's hole drilled at a slant, held against what is about it: the chuck
//! and the tailstock, the housing over them and over the bar as it stands
//! turned, the height of travel, the bar's own underside, and a part that is
//! no longer where its shapes are. The part, the bar and the hand-worked
//! places are `slant_tied`'s.

use super::no_walls::{no_walls, with_walls};
use super::slant_file::turned_at;
use super::slant_tied::{clearing, cut_at, drilling, held, hole, made, tied, with, Way, PLAIN, ROUND};
use super::*;
use crate::build::{build, Part};
use crate::project::Setup;
use crate::timeline::timeline;
use crate::turn::tests::flat::{turn_to, BAR};

/// The part along the bar with its hole's middle at `x`, 10 of the bar in the
/// jaws, turned to 30 and drilled.
fn drilled_at(x: f64, size: [f64; 3]) -> Project {
    let p = held(Way { at: [x - 13.0, 9.0], ..PLAIN }, size);
    with(&p, vec![turn_to("t", 30.0), drilling(&p)])
}

/// The drilling's end mill `length` long, of which 10 are gripped, and of
/// its edges nothing known, which else ask to be out of the holder. The
/// collet, no wider than the mill, stands 2 out of a housing 20 across.
pub(super) fn bit(p: &mut Project, length: f64) {
    let tool = p.tools.iter_mut().find(|t| t.id == "t-5").unwrap();
    (tool.flute_length, tool.length) = (None, Some(length));
    over_the_bit(p, 3.0, 2.0, 20.0);
    p.machine.min_grip = Some(10.0);
}

/// What the drilling says instead of a file, alone and in the list.
pub(super) fn refused(p: &Project) -> Vec<String> {
    // Nor does the wall let through what they refused.
    with_walls(|| assert!(build(p, "drill", Part::Pocket).is_err()));
    let why = build(p, "drill", Part::Pocket).unwrap_err();
    let t = timeline(p).unwrap();
    assert!(t.steps[1].errors == why && t.steps[1].segments.is_empty() && t.files[0].built.is_none());
    why
}

/// The hole's floor is 3.87 under the axis or, in the round bar, higher or
/// lower by where the part is lifted, always under the chuck's 25: the tool, 5
/// across, is beside the jaws that end 10 along the bar.
#[test]
fn a_hole_at_a_slant_near_the_jaws_gives_no_file() {
    let _open = no_walls();
    for size in [BAR, ROUND] {
        assert_eq!(refused(&drilled_at(12.0, size)), ["\"Ø5 End mill\" would hit the chuck's jaws: 2 mm are kept off them."]);
        assert_eq!(refused(&drilled_at(13.3, size)), ["\"Ø5 End mill\" passes 0.8 mm from the chuck's jaws, and 2 mm are kept off them."]);
        made(&drilled_at(14.6, size), "drill");
    }
}

/// Over the jaws the housing, 10 in radius, must be 27 over the axis, and the
/// tip goes 3 + cos 30 under it: 30.87 less the 2 the collet stands out.
#[test]
fn the_housing_over_the_jaws_is_kept_off_them_at_a_slant() {
    let at = |x: f64, length: f64| {
        let mut p = drilled_at(x, BAR);
        bit(&mut p, length);
        p
    };
    let least = made(&at(15.0, 50.0), "drill").stick_out[0].least.unwrap();
    assert!((least - (28.0 + 0.75f64.sqrt())).abs() < 0.011, "{least}");
    assert_eq!(
        refused(&at(15.0, 38.0)),
        ["The housing over \"Ø5 End mill\" would pass nearer than the 2 mm kept off the chuck's jaws: the bit must stick out at least 28.9 mm, but it is 38 mm long and the collet grips at least 10 mm."]
    );
    // Where the housing does not reach over them nothing is asked for them.
    assert_eq!(made(&at(33.0, 40.0), "drill").stick_out[0].least, Some(0.0));
}

/// The same by the tailstock, on a bar that ends as near the hole as is asked.
#[test]
fn a_hole_at_a_slant_near_the_tailstock_gives_no_file() {
    let _open = no_walls();
    // The part's own end past the bar's: the hole is 27 from it.
    let at = |off: f64| {
        let mut p = drilled_at(33.0, BAR);
        p.base.held.bar_mut().unwrap().tailstock = true;
        p.design.as_mut().unwrap().width = 33.0 + 2.5 + off;
        p
    };
    for (off, why) in [(-0.5, "would hit the tailstock: 2 mm are kept off it."), (0.8, "passes 0.8 mm from the tailstock, and 2 mm are kept off it.")] {
        assert_eq!(refused(&at(off)), [format!("\"Ø5 End mill\" {why}")]);
    }
    made(&at(2.1), "drill");
}

/// Over the tailstock, 35 in radius, the housing must be 37 over the axis, and
/// the tip goes 3 + cos 30 under it: 40.87 less 2 of the bit, on either bar.
/// The housing, 10 in radius, is 2 clear of the tailstock from 12 off it on.
#[test]
fn the_housing_over_the_tailstock_is_kept_off_it_at_a_slant() {
    for size in [BAR, ROUND] {
        let at = |off: f64, length: f64| {
            let p = held(Way { at: [20.0, 9.0], lift: PLAIN.lift + (size[2] - BAR[2]) / 2.0, ..PLAIN }, size);
            let mut p = with(&p, vec![turn_to("t", 30.0), drilling(&p)]);
            p.base.held.bar_mut().unwrap().tailstock = true;
            p.design.as_mut().unwrap().width = 33.0 + off;
            bit(&mut p, length);
            p
        };
        for off in [4.6, 7.5] {
            let least = made(&at(off, 70.0), "drill").stick_out[0].least.unwrap();
            assert!((least - (38.0 + 0.75f64.sqrt())).abs() < 0.011, "{off}: {least}");
            assert_eq!(
                refused(&at(off, 40.0)),
                ["The housing over \"Ø5 End mill\" would hit the tailstock: the bit must stick out at least 38.9 mm, but it is 40 mm long and the collet grips at least 10 mm."]
            );
        }
        assert_eq!(made(&at(12.1, 40.0), "drill").stick_out[0].least, Some(0.0));
    }
}

/// Beside the pocket the housing goes by the bar as it stands turned. The
/// pocket's front wall is 7 in front of the hole and the housing reaches 10,
/// over what still stands of the face first up; it is kept 1 off that.
#[test]
fn the_housing_is_kept_off_the_bar_as_it_stands_at_the_slant() {
    let p = held(PLAIN, BAR);
    let mut clear = clearing(&p);
    clear.from_model.as_mut().unwrap().margin = 0.0;
    let mut p = with(&p, vec![turn_to("t", 30.0), clear, drilling(&p)]);
    bit(&mut p, 50.0);
    let t = timeline(&p).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{:?} {:?}", went.errors, went.problems);
    }
    let c = 0.75f64.sqrt();
    // The face first up, 15 over the middle, is at y c - 7.5 across and
    // y / 2 + 15 c up. The pocket's front wall is at -13c + 0.5.
    let wall = -13.0 * c + 0.5;
    let stands = (wall + 7.5) / c / 2.0 + 15.0 * c;
    let want = stands + 1.0 + 3.0 + c - 2.0;
    let of = t.files[0].built.as_ref().unwrap().stick_out.iter().map(|s| s.least.unwrap()).collect::<Vec<_>>();
    let drill = of[1];
    assert!(drill <= want + 2.0 * t.simulated_cell && drill >= want - 2.0 * t.simulated_cell, "{of:?} against {want}");
}

/// With Z fully down the holder is 180 - 130 = 50 over the axis, and the tip
/// goes 3 + cos 30 under it.
#[test]
fn how_far_down_a_drilling_at_a_slant_reaches_is_from_the_axis() {
    let mut p = drilled_at(33.0, BAR);
    p.machine.travel_z = 130.0;
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(180.0);
    bit(&mut p, 70.0);
    let least = made(&p, "drill").stick_out[0].least.unwrap();
    assert!((least - (53.0 + 0.75f64.sqrt())).abs() < 0.011, "{least}");
    bit(&mut p, 60.0);
    assert!(refused(&p)[0].contains("53.9 mm"));
}

/// The tool travels over the circle the bar sweeps, half its diagonal, to the
/// hole and as the bar is turned, and not over the box it is seen in.
#[test]
fn the_tool_travels_to_the_hole_over_the_circle_swept() {
    for (size, swept) in [(BAR, 44f64.hypot(30.0) / 2.0), (ROUND, 25.0)] {
        let mut p = drilled_at(33.0, size);
        p.steps[1].setup = Some(Setup { safe_height: 3.0, ..Setup::default() });
        let built = made(&p, "drill");
        let want = ((swept + 3.0) * 1000.0 - 1e-6).ceil() / 1000.0;
        // As the bar is turned, and next the tool goes over the hole.
        assert_eq!(turned_at(&built.gcode, "30.000"), want);
        let next = built.gcode.lines().skip_while(|line| *line != "G0 A30.000").nth(1).unwrap();
        assert!(next.starts_with("G0 X67.000 Y-") && !next.contains('Z'), "{next}");
        cut_at(&built.gcode, 30.0);
    }
}

/// A depth typed that ends inside the bar is drilled, through the part and on
/// into the bar's material; one that leaves the bar through its underside is
/// refused, though the box round the bar goes on below it.
///
/// By hand: the face first underneath is at y c + 7.5 across and y / 2 - 15 c
/// up; over the hole, 5 wide, it is highest at the hole's back side. Of the
/// round bar it is the circle, highest where the hole is furthest off the
/// middle.
#[test]
fn a_cut_at_a_slant_never_leaves_the_bar_through_its_underside() {
    let c = 0.75f64.sqrt();
    let back = -13.0 * c + 7.5 + 2.5;
    let rectangular = (back - 7.5) / c / 2.0 - 15.0 * c;
    let round = -(22f64.powi(2) - (back - 5.0).powi(2)).sqrt();
    for (size, half, under) in [(BAR, 11.0 + 15.0 * c, rectangular), (ROUND, 22.0, round)] {
        // Lifted by 7 more in the round bar the part is as far off its middle.
        let base = held(Way { lift: PLAIN.lift + (size[2] - BAR[2]) / 2.0, ..PLAIN }, size);
        let hole = hole(&base);
        for drill in [true, false] {
            let to = |z: f64| {
                let mut cut = if drill { drilling(&base) } else { Step { id: "drill".into(), ..tied(pocket("drill", hole, 1.0)) } };
                cut.from_model.as_mut().unwrap().depths.insert(hole, crate::project::FromModel::to_thousandths(half - z));
                let mut p = with(&base, vec![turn_to("t", 30.0), cut]);
                for tool in &mut p.tools {
                    (tool.flute_length, tool.length) = (Some(60.0), Some(70.0));
                }
                p
            };
            let inside = to(under + 0.05);
            let cuts = cut_at(&made(&inside, "drill").gcode, 30.0);
            assert!((super::slant_tied::lowest(&cuts) - under - 0.05).abs() < 3e-3);
            let why = refused(&to(under - 0.3));
            assert_eq!(why, ["This cut would go right through the bar. That is not built yet with the bar turned to 30°: type a depth that ends inside the bar, or cut it with the bar at 0°, 90°, 180° or 270°."]);
            // The bottom of the box round the bar is lower still.
            assert!(under - 0.3 > -half + 0.3);
        }
    }
}

/// A part moved, or lifted out of the bar, after its shapes were found: the
/// shapes are not cut where they were.
#[test]
fn a_part_moved_since_its_shapes_were_found_is_not_cut() {
    let p = drilled_at(33.0, BAR);
    let moved = |to: &dyn Fn(&mut crate::project::PlacedModel)| {
        let mut p = p.clone();
        to(&mut p.design.as_mut().unwrap().models[0]);
        refused(&p)
    };
    let stale = "The shapes of \"flat.step\" seen with the bar turned to 30° are not where the part is now: the part or the bar has changed since. Write the part's shapes anew.";
    assert_eq!(moved(&|m| m.at[0] += 3.0), [stale]);
    assert_eq!(moved(&|m| m.at[1] += 14.0), [stale]);
    assert_eq!(moved(&|m| m.lift += 9.0), ["\"flat.step\" does not stand inside the bar: it has no shapes seen with the bar turned to 30°. Place it inside the bar."]);
}
