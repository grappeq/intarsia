//! A list that turns the bar to a slant, taken through: a facing there cuts
//! the stock and gives its file, the stock shows the cut at every angle
//! after it, and nothing of a list laid the one way is served to one laid the
//! other. The bar is 60.04 long, 44.03 deep and 16.02 thick.

use super::run::{turned_bar, BACK, DRAWN};
use super::slant::facing;
use super::*;
use crate::parts::Parts;
use crate::timeline::tests::stock_after;
use crate::timeline::{export, timeline, timeline_with, Cache, Timeline};
use crate::turn::{lyings, Lying};
use crate::views::size_of;

const DEEP: f64 = 44.03;
const THICK: f64 = 16.02;

/// The bar on a small chuck that holds none of it, half a millimetre kept
/// off: a facing of all of it begins 0.503 along the bar.
fn listed(steps: Vec<Step>) -> Project {
    let mut p = turned_bar(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    p.validate().unwrap();
    p
}

/// The highest of what stands of `heights`, in rows `nx` long of cells `cell`
/// long, where a facing of all of the bar goes: a millimetre and more along it.
pub(crate) fn most_faced(heights: &[f32], nx: usize, start: f64, cell: f64) -> f32 {
    let faced = |k: &usize| start + (k % nx) as f64 * cell >= 1.0;
    (0..heights.len()).filter(faced).map(|k| heights[k]).fold(f32::NEG_INFINITY, f32::max)
}

/// As [`most_faced`], of the stock after `at` steps of `t`.
fn most_after(t: &Timeline, at: usize) -> f32 {
    let shot = &t.snapshots[at];
    most_faced(&shot.heights, shot.nx, shot.start[0], t.cell)
}

fn went_well(t: &Timeline) {
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
}

/// The same stocks and files, and the same said of each step.
fn same(a: &Timeline, b: &Timeline) {
    assert!(a.snapshots == b.snapshots, "the snapshots");
    let files = |t: &Timeline| t.files.iter().map(|f| (f.complete, f.built.as_ref().map(|b| b.gcode.clone()))).collect::<Vec<_>>();
    assert!(files(a) == files(b), "the files");
    for (a, b) in a.steps.iter().zip(&b.steps) {
        assert_eq!((&a.errors, &a.warnings, &a.problems, a.feed_minutes, a.air_minutes), (&b.errors, &b.warnings, &b.problems, b.feed_minutes, b.air_minutes), "{}", a.step_id);
    }
}

/// Pocketed at 0, faced 2 mm deep at 30, and turned back to 0.
fn faced() -> Project {
    listed(vec![pocket("top", DRAWN, 4.0), to("t30", 30.0), facing("f", 2.0), to("t0", 0.0)])
}

/// The facing takes the corner first up at the back off the bar: at 30 the
/// ridge down to a flat 2 mm below it, and back at 0 a bevel that begins 4 mm
/// from the edge, where the plane of the facing meets the face.
#[test]
fn a_facing_at_a_slant_cuts_the_stock_and_is_there_after_a_turn_back() {
    let p = faced();
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    went_well(&t);
    let file = &t.files[0];
    assert!(t.files.len() == 1 && file.complete && file.problems.is_empty(), "{:?}", file.problems);
    let gcode = &file.built.as_ref().unwrap().gcode;
    assert!(gcode.contains("G0 A30.000"));
    assert!(export(&p, &["f".to_string()], &mut Cache::default()).unwrap().gcode.contains("G0 A30.000"));
    let (s, c) = (0.5, 3f64.sqrt() / 2.0);
    let (wide, high) = (DEEP * c + THICK * s, DEEP * s + THICK * c);
    let stock = |index: usize| stock_after(&cache, &p, index).unwrap();
    // At the slant: the fresh roof, and the flat the facing leaves.
    let (fresh, cut) = (stock(1), stock(2));
    assert_eq!((fresh.lying(), cut.lying()), (lyings(&p)[1], Lying::at(Angle::of(30.0).unwrap())));
    let most = |map: &crate::sim::HeightMap| most_faced(&map.z, map.nx, map.start[0], map.cell);
    assert!(most(&fresh.map) > -0.05 && (most(&cut.map) + 2.0).abs() < 1e-3);
    for index in [2, 3] {
        let shot = &t.snapshots[index];
        assert!((shot.thickness - high).abs() < 1e-9 && shot.underside.is_some() && shot.sides.is_none());
        let across = shot.start[1] * 2.0 + stock(1).map.ny as f64 * stock(1).map.cell;
        assert!((across - wide).abs() < 1e-9, "the page's middle is the axis: {across}");
    }
    // Back at 0, along a line across the bar clear of the pocket: the plane
    // `y s + z c = high / 2 - 2` from the axis, within two cells of it.
    let back = stock(3);
    let near = 2.0 * back.map.cell;
    let from = DEEP - 2.0 / s;
    let mut bevelled = 0;
    for k in 0..400 {
        let y = (f64::from(k) + 0.5) * DEEP / 400.0;
        let z = f64::from(back.map.sample(45.0, y).unwrap());
        let plane = ((high / 2.0 - 2.0 - (y - DEEP / 2.0) * s) / c - THICK / 2.0).min(0.0);
        assert!(z >= plane - 1e-4 && z <= plane + near, "at {y}: {z} against {plane}");
        if y < from {
            assert_eq!(z, 0.0, "at {y}");
        }
        bevelled += usize::from(z < -0.5);
    }
    assert!(bevelled > 20);
    // The pocket cut at 0 before it is there still, to the bit.
    let [x, y] = [15.0, 11.0];
    assert_eq!((back.map.sample(x, y), stock(0).map.sample(x, y)), (Some(-4.0), Some(-4.0)));
}

/// The same twice, from a cache, and a step longer each time on one cache;
/// with steps whose files hang on the stock as it stands where they are cut,
/// taken ahead of the list through its turns.
#[test]
fn a_list_with_a_slant_comes_out_the_same_every_time() {
    let from_the_list = |id: &str| {
        let mut step = facing(id, 1.0);
        if let Task::Facing { above_auto, .. } = &mut step.task {
            *above_auto = true;
        }
        step
    };
    let p = listed(vec![
        facing("a", 1.0),
        to("t30", 30.0),
        facing("f", 3.0),
        to("t90", 90.0),
        pocket("back", BACK, 3.0),
        to("t200", 200.0),
        from_the_list("g"),
        to("t30 again", 30.0),
        from_the_list("h"),
        to("t0", 0.0),
        pocket("top", DRAWN, 5.0),
    ]);
    let whole = timeline(&p).unwrap();
    went_well(&whole);
    same(&whole, &timeline(&p).unwrap());
    let mut cache = Cache::default();
    for n in 1..=p.steps.len() {
        let part = Project { steps: p.steps[..n].to_vec(), ..p.clone() };
        if !crate::turn::has_slant(&part) {
            continue;
        }
        let t = timeline_with(&part, &mut cache, None).unwrap();
        let again = timeline_with(&part, &mut cache, None).unwrap();
        same(&t, &again);
        if n == p.steps.len() {
            same(&t, &whole);
        }
    }
    // Turned back to 30, the facing there is found: 3 mm down.
    let most = most_after(&whole, 8);
    assert!((most + 3.0).abs() < 1e-3, "{most}");
}

/// A list changed from quarter angles to one with a slant is laid anew, from
/// its first stock on, and back again: on one cache as on none.
#[test]
fn a_list_given_a_slant_is_laid_anew_and_one_without_it_as_it_was() {
    let list = |degrees: f64| listed(vec![pocket("top", DRAWN, 4.0), to("t", degrees), facing("f", 1.0), to("0", 0.0), pocket("deep", DRAWN, 6.0)]);
    // On the same cell, so that nothing else tells the two apart.
    assert_eq!(crate::against::Grid::of(&list(90.0)), crate::against::Grid::of(&list(90.001)));
    let mut cache = Cache::default();
    for _ in 0..2 {
        for degrees in [90.0, 90.001] {
            let p = list(degrees);
            let t = timeline_with(&p, &mut cache, None).unwrap();
            went_well(&t);
            same(&t, &timeline(&p).unwrap());
            let slant = degrees != 90.0;
            for index in 0..p.steps.len() {
                assert_eq!(stock_after(&cache, &p, index).unwrap().laid_from_the_axis(), slant, "{degrees}, step {index}");
            }
            // The first stock too: from the axis it has its underside.
            assert_eq!(t.snapshots[0].underside.is_some(), slant);
        }
    }
    // A slant that is suppressed is none.
    let mut off = list(90.001);
    off.steps[1].suppressed = true;
    let t = timeline_with(&off, &mut cache, None).unwrap();
    assert!(t.snapshots[0].underside.is_none());
}

/// A round bar through a list with a slant: the arch at every angle, a cut
/// at 30 found again.
#[test]
fn a_round_bar_is_faced_at_a_slant() {
    let mut p = listed(vec![to("t30", 30.0), facing("f", 2.0), to("t0", 0.0), to("t30 again", 30.0)]);
    let design = p.design.as_mut().unwrap();
    design.regions.clear();
    design.models.clear();
    design.height = 24.13;
    p.base.thickness = 24.13;
    let bar = p.base.held.bar_mut().unwrap();
    bar.shape = BarShape::Round;
    p.validate().unwrap();
    assert_eq!(size_of(&p), [60.04, 24.13, 24.13]);
    let t = timeline(&p).unwrap();
    went_well(&t);
    let most = |at: usize| most_after(&t, at);
    assert!(most(1) > -0.01 && (most(2) + 2.0).abs() < 1e-3 && most(3) > -0.05 && (most(4) + 2.0).abs() < 1e-3);
    assert!(t.snapshots[2].heights == t.snapshots[4].heights);
}

/// With no map of a part at hand nothing of it is said to be found in a list
/// with a slant: it is named as not checked, as in the same list without its
/// slant, and the maps of the edges cut on are asked for in both.
#[test]
fn a_part_with_no_map_is_named_as_not_checked_in_a_list_with_a_slant() {
    use crate::between::edge_maps::edge_lies;
    let list = |degrees: f64| listed(vec![pocket("back at 0", DRAWN, 7.0), to("t", degrees), facing("f", 1.0), to("90", 90.0), pocket("back", BACK, 3.0)]);
    let maps = crate::against::Maps::default();
    let (slant, quarter) = (list(30.0), list(180.0));
    assert!(edge_lies(&slant).len() == 1 && edge_lies(&slant) == edge_lies(&quarter));
    let t = timeline_with(&slant, &mut Cache::default(), Some(&maps)).unwrap();
    went_well(&t);
    assert!(t.steps.iter().all(|went| went.against.is_empty() && went.short_of.is_none() && went.tabs_held.is_none()));
    assert!(t.snapshots.iter().all(|shot| shot.against.is_empty() && shot.below.is_none()));
    // The stocks and files are what comes with no check at all.
    same(&t, &timeline_with(&slant, &mut Cache::default(), None).unwrap());
    let other = timeline_with(&quarter, &mut Cache::default(), Some(&maps)).unwrap();
    let said = |t: &Timeline| t.models.iter().map(|m| m.unchecked.clone()).collect::<Vec<_>>();
    assert!(said(&t).len() == 1 && said(&t)[0].is_some() && said(&t) == said(&other));
    // Nor is the material before a step asked of a step that has none.
    assert!(crate::timeline::wood_before(&slant, "f", None, &mut Cache::default(), &Parts::none()).is_none());
}

/// A turn that a file gives shapes, drawn or a part's, or ties to a part cuts
/// none of them: it is done as any turn is, and the facing after it is cut on
/// the stock turned to its angle, as in the list whose turn holds nothing.
#[test]
fn a_turn_to_a_slant_that_holds_shapes_turns_the_stock_all_the_same() {
    let plain = listed(vec![to("t30", 30.0), facing("f", 2.0), to("t0", 0.0)]);
    let whole = timeline(&plain).unwrap();
    went_well(&whole);
    let tied: crate::project::FromModel = serde_json::from_str("{}").unwrap();
    for (ids, from_model) in [(vec![DRAWN], None), (vec![BACK], None), (vec![DRAWN, BACK], None), (Vec::new(), Some(tied))] {
        let mut p = plain.clone();
        (p.steps[0].region_ids, p.steps[0].from_model) = (ids, from_model);
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, None).unwrap();
        same(&t, &whole);
        let at = Lying::at(Angle::of(30.0).unwrap());
        for index in 0..2 {
            assert_eq!((stock_after(&cache, &p, index).unwrap().lying(), lyings(&p)[index]), (at, at));
        }
        let most = most_after(&t, 2);
        assert!((most + 2.0).abs() < 1e-3, "{most}");
        // A facing that holds them still waits there.
        p.steps[1].region_ids = vec![DRAWN];
        let waits = &timeline(&p).unwrap().steps[1];
        assert!(waits.errors[0].starts_with("Drawn shapes are not cut with the bar turned to 30° yet"), "{:?}", waits.errors);
    }
}
