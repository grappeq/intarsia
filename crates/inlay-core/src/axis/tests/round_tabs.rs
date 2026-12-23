//! What a contour's tabs are said to hold on a round bar: worked out from
//! where each stands, on shapes and tabs of several kinds, in the single
//! build and in the list alike.

use super::round::{rect, round_bar};
use super::*;
use crate::build::{build, Part};
use crate::project::{TabAt, TabsBy};
use crate::timeline::timeline;

/// What is said of the tabs of a contour round `outline` on a bar `across`,
/// the tabs `width` wide and `thick`, put by hand at `at` or laid by spacing:
/// by the single build and by the list, the same. And how many tabs it has.
fn said(across: f64, outline: Vec<[f64; 2]>, [width, thick]: [f64; 2], at: &[f64], depth: Option<f64>, round: bool) -> (Option<String>, usize) {
    let mut cut = crate::turn::tests::contour("round", 0, vec![TabAt { shape: 0, ring: 0, at: 0.5 }]);
    if let Task::Contour { depth: d, tabs_by, tabs_at, .. } = &mut cut.task {
        *d = depth;
        *tabs_at = at.iter().map(|&at| TabAt { shape: 0, ring: 0, at }).collect();
        *tabs_by = if at.is_empty() { TabsBy::Spacing } else { TabsBy::Hand };
    }
    cut.setup = Some(crate::project::Setup { tab_width: width, tab_thickness: thick, ..Default::default() });
    let mut p = round_bar(across, vec![outline], vec![cut]);
    for tool in &mut p.tools {
        (tool.flute_length, tool.length) = (Some(60.0), Some(90.0));
    }
    if !round {
        p.base.held = Held::Axis(Bar { in_chuck: Some(2.0), ..Bar::default() });
    }
    let of = |warnings: &[String]| {
        let mut found = warnings.iter().filter(|w| w.contains("round bar")).cloned();
        let one = found.next();
        assert_eq!(found.next(), None);
        one
    };
    let built = build(&p, "round", Part::Pocket).unwrap();
    let t = timeline(&p).unwrap();
    assert!(t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
    let listed = t.steps[0].part.as_ref().unwrap().as_ref().as_ref().unwrap();
    assert_eq!(of(&built.warnings), of(&listed.warnings));
    let one = of(&built.warnings);
    assert!(one.as_ref().is_none_or(|w| !w.contains("wood")));
    (one, built.tabs.len())
}

fn is(got: (Option<String>, usize), want: &str, tabs: usize) {
    assert_eq!((got.0.as_deref(), got.1), (Some(want), tabs));
}

/// A tab in the middle of each side.
const EACH: [f64; 4] = [0.5, 1.5, 2.5, 3.5];

/// The three seen on a bar 40 across: every tab in air, one that hangs by a
/// sliver, and two of four in air.
#[test]
fn tabs_below_a_round_bar_are_said() {
    let long = |y0: f64, y1: f64| rect([15.0, y0, 45.0, y1]);
    is(said(40.0, long(31.0, 37.0), [3.0, 1.5], &EACH, None, true), "All 4 tabs lie below the round bar and hold nothing.", 4);
    // Off the middle by 10 at the outline, the underside is 2.68 up of the 3.
    is(said(40.0, long(30.0, 37.0), [3.0, 3.0], &EACH, None, true), "3 of the 4 tabs lie below the round bar and hold nothing; the other holds 0.3 mm of material.", 4);
    is(said(40.0, long(6.0, 34.0), [3.0, 1.5], &EACH, None, true), "2 of the 4 tabs lie below the round bar and hold nothing.", 4);
}

/// Of one tab, and of tabs that hold less and none that holds nothing.
#[test]
fn tabs_partly_below_a_round_bar_are_said() {
    let long = rect([15.0, 14.0, 45.0, 26.0]);
    // Its near side: 9.175 off the middle at the far wall, 2.23 up.
    is(said(40.0, long.clone(), [3.0, 3.0], &[0.5], None, true), "The tab lies partly below the round bar and holds 0.7 mm of material.", 1);
    is(said(40.0, long.clone(), [3.0, 2.0], &[0.5], None, true), "The tab lies below the round bar and holds nothing.", 1);
    is(said(40.0, long.clone(), [3.0, 3.0], &[0.5, 1.5], None, true), "1 of the 2 tabs lies partly below the round bar and holds 0.7 mm of material.", 2);
    is(said(40.0, long.clone(), [3.0, 3.0], &[0.5, 1.5, 2.5], None, true), "2 of the 3 tabs lie partly below the round bar; the thinnest holds 0.7 mm of material.", 3);
    is(said(40.0, long, [3.0, 2.25], &[0.5], None, true), "The tab lies partly below the round bar and holds less than 0.1 mm of material.", 1);
}

/// At the middle of the bar, on a cut that stops above the bar's middle, and
/// on a rectangular bar nothing is said.
#[test]
fn tabs_that_hold_what_they_are_thick_say_nothing() {
    // The short sides cross the middle.
    let across_the_middle = rect([15.0, 14.0, 45.0, 26.0]);
    assert_eq!(said(40.0, across_the_middle.clone(), [3.0, 1.5], &[1.5, 3.5], None, true), (None, 2));
    assert_eq!(said(40.0, across_the_middle, [3.0, 1.5], &[], Some(12.0), true).0, None);
    for (y0, y1, thick) in [(31.0, 37.0, 1.5), (30.0, 37.0, 3.0), (6.0, 34.0, 1.5)] {
        assert_eq!(said(40.0, rect([15.0, y0, 45.0, y1]), [3.0, thick], &EACH, None, false), (None, 4));
    }
}

/// On an outline that slants, each tab against the bar drawn point by point
/// over the tab's own shape: as thin as said at its thinnest line across, to
/// a tenth, on a bar of no whole number of cells.
#[test]
fn a_tab_on_a_slanting_outline_holds_what_the_bar_leaves_of_it() {
    let across = 38.13;
    let r = across / 2.0;
    // A long side that climbs 6 in 30, its middle 6 off the bar's.
    let (a, b) = ([14.0, r - 9.0], [44.0, r - 3.0]);
    let outline = vec![a, b, [44.0, r + 2.0], [14.0, r + 2.0]];
    let (thick, tool) = (3.0, 3.175);
    let long = 6.0f64.hypot(30.0);
    // Outward of the side: down the page and along.
    let out = [6.0 / long, -30.0 / long];
    let least = (0..=200)
        .map(|k| {
            let off = tool * f64::from(k) / 200.0;
            let mean = (0..=60).map(|i| {
                let along = f64::from(i) / 20.0 - 1.5;
                let y = r - 6.0 + along * 6.0 / long + off * out[1];
                let up = r - (r * r - (y - r).powi(2)).sqrt();
                (thick - up).max(0.0)
            });
            mean.sum::<f64>() / 61.0
        })
        .fold(f64::INFINITY, f64::min);
    let (Some(said), 1) = said(across, outline, [3.0, thick], &[0.5], None, true) else { panic!() };
    let number: f64 = said.trim_end_matches(" mm of material.").rsplit(' ').next().unwrap().parse().unwrap();
    assert!(number <= least + 0.02 && least - number < 0.12, "{said}: {least}");
}
