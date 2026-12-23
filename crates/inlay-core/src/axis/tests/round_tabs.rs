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
fn said(across: f64, outline: Vec<[f64; 2]>, sizes: [f64; 2], at: &[f64], depth: Option<f64>, round: bool) -> (Option<String>, usize) {
    let (one, tabs, _) = said_of(across, vec![outline], sizes, at, depth, round);
    (one, tabs)
}

/// The same of a contour round several outlines, the tabs by hand on the
/// first, with what is said of tape.
fn said_of(across: f64, outlines: Vec<Vec<[f64; 2]>>, [width, thick]: [f64; 2], at: &[f64], depth: Option<f64>, round: bool) -> (Option<String>, usize, Vec<String>) {
    let mut cut = crate::turn::tests::contour("round", 0, vec![TabAt { shape: 0, ring: 0, at: 0.5 }]);
    if let Task::Contour { depth: d, tabs_by, tabs_at, .. } = &mut cut.task {
        *d = depth;
        *tabs_at = at.iter().map(|&at| TabAt { shape: 0, ring: 0, at }).collect();
        *tabs_by = if at.is_empty() { TabsBy::Spacing } else { TabsBy::Hand };
    }
    cut.region_ids = (0..outlines.len() as u32).collect();
    cut.setup = Some(crate::project::Setup { tab_width: width, tab_thickness: thick, ..Default::default() });
    let mut p = round_bar(across, outlines, vec![cut]);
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
    assert_eq!(built.before, listed.before);
    (one, built.tabs.len(), built.before.iter().filter(|b| b.contains("tape")).cloned().collect())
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

/// A piece whose tabs all hold nothing is cut free, and tape is asked for as
/// for one without tabs. One that a tab still holds asks for none, and nor
/// does a bar with flat faces.
#[test]
fn tabs_that_hold_nothing_on_a_round_bar_hold_no_piece() {
    let long = |y0: f64, y1: f64| rect([15.0, y0, 45.0, y1]);
    let tape = |outlines: Vec<Vec<[f64; 2]>>, thick: f64, at: &[f64], round: bool| said_of(40.0, outlines, [3.0, thick], at, None, round).2;
    let one = ["Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass."];
    let none: [&str; 0] = [];
    assert_eq!(tape(vec![long(31.0, 37.0)], 1.5, &EACH, true), one);
    assert_eq!(tape(vec![long(31.0, 37.0)], 1.5, &EACH, false), none);
    // At the middle, both tabs whole.
    assert_eq!(said_of(40.0, vec![long(18.0, 22.0)], [3.0, 1.5], &[1.5, 3.5], None, true), (None, 2, Vec::new()));
    // Two of four in air: the other two hold it. Those two alone do not.
    assert_eq!(tape(vec![long(6.0, 34.0)], 1.5, &EACH, true), none);
    assert_eq!(tape(vec![long(6.0, 34.0)], 1.5, &[0.5, 2.5], true), one);
    assert_eq!(tape(vec![long(6.0, 34.0)], 1.5, &[0.5, 2.5], false), none);
    // One of two pieces, with the tabs laid by spacing.
    assert_eq!(tape(vec![long(18.0, 22.0), long(31.0, 37.0)], 1.5, &[], true), one);
    // On an outline of no right angles.
    let slanting = vec![[15.0, 31.0], [45.0, 32.0], [41.0, 37.0], [18.0, 36.0]];
    assert_eq!(tape(vec![slanting.clone()], 1.5, &[0.5, 2.5], true), one);
    assert_eq!(tape(vec![slanting], 1.5, &[0.5, 2.5], false), none);
}

/// Of a tab that runs across the bar, out to where the bar no longer reaches
/// it, the number said is never more than its mean, drawn finely, and no
/// further under it than the tenth it is said to.
#[test]
fn a_tab_that_thins_out_along_its_width_is_never_said_to_hold_more_than_it_does() {
    // The short side crosses 7 to 10 off the middle.
    let outline = rect([15.0, 20.0, 45.0, 37.0]);
    let mut ran_out = 0;
    for tenths in 15..=30 {
        let thick = f64::from(tenths) / 10.0;
        let holds = |k: i32| {
            let off = 7.0 + 3.0 * (f64::from(k) + 0.5) / 3000.0;
            (thick - 20.0 + (400.0 - off * off).sqrt()).max(0.0)
        };
        let mean = (0..3000).map(holds).sum::<f64>() / 3000.0;
        ran_out += usize::from(holds(2999) == 0.0);
        let (Some(said), 1) = said(40.0, outline.clone(), [3.0, thick], &[1.5], None, true) else { panic!("{thick}") };
        // "Less than 0.1 mm" is no number to hold it to.
        let said = said.replace("less than 0.1", "0.0");
        let number = said.trim_end_matches(" mm of material.").rsplit(' ').next().unwrap().parse().unwrap_or(0.0);
        assert!(number <= mean && mean - number < 0.12, "{thick}: {said} {mean}");
    }
    assert!(ran_out > 8);
}

/// The mean along a line counts its stretches by their length, however its
/// points lie: on a ramp from nothing at 1 up to 2 at 3, out of 4 along, it
/// is (0 + 2 + 2) / 4 = 1, and never a hair more.
#[test]
fn the_mean_along_a_tab_is_by_length_and_never_over() {
    let ramp = |y: f64| (y - 1.0).clamp(0.0, 2.0);
    for ys in [vec![0.0, 4.0], vec![0.0, 1.0, 2.0, 3.0, 4.0], vec![0.0, 3.0, 3.1, 3.2, 3.3, 4.0], vec![4.0, 3.9, 3.8, 0.7, 0.0]] {
        // Along a line that slants 3 in 5.
        let line: Vec<[f64; 2]> = ys.iter().map(|y| [y * 4.0 / 3.0, *y]).collect();
        let mean = crate::axis::round_tabs::mean(&line, ramp);
        assert!(mean <= 1.0 + 1e-9 && mean > 0.98, "{ys:?}: {mean}");
    }
    assert_eq!(crate::axis::round_tabs::mean(&[[0.0, 2.0], [0.0, 2.0]], ramp), 1.0);
}
