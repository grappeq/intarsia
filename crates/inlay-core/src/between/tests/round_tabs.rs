//! What is left of a tab of a round bar that stands partly beside the bar:
//! counted from what it was as cut, cell by cell.

use super::*;
use crate::axis::tests::round::{rect, round_bar};
use crate::between::TabsHeld;
use crate::views::tests::round::to;

/// The tabs of a contour round a rectangle from `y` to `y + 3` on a bar 20
/// across, 3 thick, with the material turned to 180 and there pocketed as
/// `later` says: an outline and how deep.
fn held(y: f64, later: Option<([f64; 4], f64)>) -> (TabsHeld, Vec<String>) {
    let mut cut = super::joins::contour("round", vec![0], Vec::new());
    cut.setup.as_mut().unwrap().tab_thickness = 3.0;
    let mut steps = vec![cut, to("t", 180.0)];
    let mut outlines = vec![rect([15.0, y, 45.0, y + 3.0])];
    if let Some((outline, deep)) = later {
        outlines.push(rect(outline));
        steps.push(pocket("under", vec![1], deep));
    }
    let p = round_bar(20.0, outlines, steps);
    let t = timeline_with(&p, &mut Cache::default(), None).unwrap();
    assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps[0].errors);
    (t.steps[0].tabs_held.clone().unwrap(), t.steps[0].warnings.clone())
}

fn nothing_said_cut_through(warnings: &[String]) {
    assert!(warnings.iter().all(|w| !w.contains("cut through") && !w.contains("Nothing is left")), "{warnings:?}");
}

/// Not cut at all, a tab partly beside the bar is whole, however far off the
/// middle it stands.
#[test]
fn a_tab_partly_beside_a_round_bar_and_not_cut_is_whole() {
    for y in [2.0, 4.0, 5.5, 8.0, 14.0] {
        let (held, warnings) = held(y, None);
        assert!(held.tabs > 0 && held.whole == held.tabs && held.cut_into.is_empty(), "{y}: {held:?}");
        nothing_said_cut_through(&warnings);
    }
}

/// Lightly cut from 180 where it is thickest, it is thinner by that cut and
/// no more: not as thin as the sliver at its far side, where the bar runs
/// out and nothing was cut.
#[test]
fn a_tab_partly_beside_a_round_bar_is_thinned_by_the_cut_alone() {
    let (whole, _) = held(6.0, None);
    // The page is drawn as at 0. 180 mirrors it across: the outline's near
    // side, y 2.8 to 6, is at 14 to 17.2 there, its shallow side at 6.
    let deep = 1.7;
    let (cut, warnings) = held(6.0, Some(([24.0, 4.5, 36.0, 8.0], deep)));
    nothing_said_cut_through(&warnings);
    assert_eq!((cut.tabs, cut.gone, cut.cut_into.is_empty()), (whole.tabs, 0, false), "{cut:?}");
    for tab in &cut.cut_into {
        // At its thickest the bar is 0.84 off the bottom of the square.
        assert!(tab.left.is_some_and(|left| left <= tab.as_cut && tab.as_cut - left < deep - 0.75 && left > 1.0), "{tab:?}");
        assert!(!tab.perhaps_cut_through);
    }
}

/// The same tabs, held at the end with the face up that they were cut from
/// and with the other: as many, as thick and as much cut, of a tab whole and
/// of one cut into. With an edge up at the end none is held.
#[test]
fn a_tab_of_a_round_bar_is_held_the_same_whichever_face_is_up_at_the_end() {
    for y in [2.0, 6.0, 8.5] {
        for deep in [None, Some(1.7)] {
            let held = |last: &[f64]| {
                let mut cut = super::joins::contour("round", vec![0], Vec::new());
                cut.setup.as_mut().unwrap().tab_thickness = 3.0;
                let mut steps = vec![cut, to("t", 180.0)];
                steps.extend(deep.map(|deep| pocket("under", vec![1], deep)));
                steps.extend(last.iter().enumerate().map(|(k, &degrees)| to(&format!("t{k}"), degrees)));
                let p = round_bar(20.0, vec![rect([15.0, y, 45.0, y + 3.0]), rect([24.0, y - 3.0, 36.0, y + 2.0])], steps);
                let t = timeline_with(&p, &mut Cache::default(), None).unwrap();
                assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps[0].errors);
                t.steps[0].tabs_held.clone()
            };
            let at_180 = held(&[]).unwrap();
            assert!(at_180.tabs > 0);
            assert_eq!(at_180.cut_into.is_empty(), deep.is_none() || y == 2.0, "{y} {deep:?}: {at_180:?}");
            assert_eq!(held(&[0.0]).as_ref(), Some(&at_180), "{y} {deep:?}");
            assert_eq!(held(&[90.0, 0.0]).as_ref(), Some(&at_180), "{y} {deep:?}");
            assert!(held(&[90.0]).is_none_or(|held| held.tabs == 0));
        }
    }
}

/// A tab at the bottom of a round bar, cut into from the back with the bar at
/// 90: the side named is that one, with the face it was cut from up at the
/// end and with the other. The heights it lies between are its own either way.
#[test]
fn a_tab_of_a_round_bar_cut_into_at_90_names_that_side_whichever_face_is_up() {
    use crate::axis::tests::run::{turned_bar, BACK, DRAWN};
    use crate::axis::{Bar, BarShape, Held};
    for last in [0.0, 180.0] {
        let mut cut = super::joins::contour("round", vec![DRAWN], vec![crate::project::TabAt { shape: DRAWN, ring: 0, at: 3.5 }]);
        cut.setup.as_mut().unwrap().tab_thickness = 6.0;
        let mut p = turned_bar(vec![cut, to("t", 90.0), pocket("back", vec![BACK], 24.0), to("u", last)]);
        p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(2.0), tailstock: false });
        p.base.thickness = p.design.as_ref().unwrap().height;
        let r = p.base.thickness / 2.0;
        // Its near end crosses the middle of the bar at X 30.
        // The cut from the back runs along the bar's underside, 2 above it.
        for (id, outline) in [(DRAWN, [30.0, r - 8.0, 50.0, r + 8.0]), (BACK, [26.0, 2.0 * r - 9.0, 39.0, 2.0 * r - 2.0])] {
            p.design.as_mut().unwrap().regions.iter_mut().find(|region| region.id == id).unwrap().outer = rect(outline);
        }
        for tool in &mut p.tools {
            (tool.flute_length, tool.length) = (Some(60.0), Some(90.0));
        }
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), None).unwrap();
        assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?} {:?}", t.steps[0].errors, t.steps[2].errors);
        let held = t.steps[0].tabs_held.as_ref().unwrap();
        assert_eq!((held.tabs, held.cut_into.len()), (1, 1), "{last}: {held:?}");
        assert_eq!((held.cut_into[0].side, &held.cut_into[0].step_id), (Some(2), &None), "{last}: {held:?}");
    }
}
