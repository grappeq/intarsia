//! How deep a tool cuts, beside how deep the collet and the housing let it go:
//! its cutting edges are shorter than that on many a bit. Which of them ends the
//! cut, and that a step does as the answer says.

use super::reach_scene::{ask, bar_of, cut, list_says, spot, Far, Lies};
use super::*;
use crate::tools::Tool;

const TIP: Option<HeldOn> = Some(HeldOn::Tip);

/// What the reach says of the place `x` along the bar: how deep, how deep it
/// cuts, and what ends that.
fn at(p: &Project, lies: Lies, x: f64) -> (f64, f64, BoundBy) {
    let got = reach(p, &ask(p, lies.degrees())).unwrap();
    let one = got.stretches.iter().find(|one| one.from < x && x < one.to).unwrap().clone();
    (one.deepest.unwrap(), one.cuts.unwrap(), one.bound_by.unwrap())
}

fn with(p: &Project, change: impl Fn(&mut Tool)) -> Project {
    let mut p = p.clone();
    change(&mut p.tools[0]);
    p.validate().unwrap();
    p
}

/// With edges 5 long the bit reaches the axis and cuts 5: a pocket 5 deep is
/// cut, and one a hair deeper refused, in the line the place has.
#[test]
fn a_bit_cuts_no_deeper_than_its_edges_are_long() {
    for lies in [Lies::Flat, Lies::OnEdge, Lies::Round] {
        let p = with(&bar_of(lies, Far::Chuck, TIP, 62.0), |tool| tool.flute_length = Some(5.0));
        assert_eq!(reach(&p, &ask(&p, lies.degrees())).unwrap().cutting_length, Some(5.0));
        assert_eq!(at(&p, lies, 70.0), (lies.axis(), 5.0, BoundBy::CuttingLength));
        for depth in [4.9, 5.0, 5.01, 7.3, 2.0 * lies.axis() + 1.0] {
            let got = at_a_spot(&p, &ask(&p, lies.degrees()), spot([68.0, 71.0], depth)).unwrap();
            assert_eq!(got.refused, list_says(&cut(&p, lies, [68.0, 71.0], depth)).0, "{lies:?} {depth}");
            assert_eq!((got.refused.is_empty(), got.uncut_bar), (depth <= 5.0, false), "{lies:?} {depth}");
        }
    }
}

/// With no length typed it cuts as deep as it reaches, and that nothing is known
/// of its edges is there to be seen; the build says so in a warning alone.
#[test]
fn a_bit_whose_edges_are_not_known_says_so() {
    let p = bar_of(Lies::Flat, Far::Chuck, TIP, 30.0);
    let got = reach(&p, &ask(&p, 0.0)).unwrap();
    assert_eq!(got.cutting_length, None);
    for one in &got.stretches {
        assert_eq!((one.cuts, one.bound_by.is_none()), (one.deepest, one.why.is_some()), "{one:?}");
        assert_ne!(one.bound_by, Some(BoundBy::CuttingLength));
    }
    let built = crate::build::build(&cut(&p, Lies::Flat, [70.0, 72.0], 7.0), "cut", crate::build::Part::Pocket).unwrap();
    assert!(built.warnings.iter().any(|line| line.starts_with("The flute length of ") && line.contains("is unknown")));
}

/// Each of what may end a cut, with the bit too short for the axis by it: 2 of
/// the bar, 8.01 to its axis, or more.
#[test]
fn what_ends_a_cut_is_named() {
    // The collet over the bar: 1 is kept off it. The housing 6 over it asks less.
    let p = bar_of(Lies::Flat, Far::Free, TIP, 6.0);
    assert_eq!(at(&p, Lies::Flat, 100.0), (5.0, 5.0, BoundBy::Collet));
    // Only just under it, the edges.
    assert_eq!(at(&with(&p, |tool| tool.flute_length = Some(4.99)), Lies::Flat, 100.0), (5.0, 4.99, BoundBy::CuttingLength));
    assert_eq!(at(&with(&p, |tool| tool.flute_length = Some(5.0)), Lies::Flat, 100.0), (5.0, 5.0, BoundBy::Collet));
    // The housing over the jaws.
    let p = bar_of(Lies::Flat, Far::Free, TIP, 37.0);
    let (deep, cuts, by) = at(&p, Lies::Flat, 20.0);
    assert!(deep == cuts && deep < 8.0 && by == BoundBy::Housing, "{deep} {by:?}");
    assert_eq!(at(&p, Lies::Flat, 100.0), (8.01, 8.01, BoundBy::Axis));
    // A collet no taller than the bar is deep: the housing over the bar itself.
    // It asks 0.5 more than the 22.015 to the axis: 22.52, as a file says it.
    let mut p = bar_of(Lies::OnEdge, Far::Free, TIP, 16.0);
    p.machine.holder_height = Some(0.5);
    p.machine.holder_diameter = Some(3.0);
    let p = with(&p, |tool| (tool.diameter, tool.shank_diameter) = (20.0, 3.0));
    assert_eq!(at(&p, Lies::OnEdge, 100.0), (15.49, 15.49, BoundBy::Housing));
    // Z down no further than 100 leaves the collet 20 over the axis.
    let mut p = bar_of(Lies::Flat, Far::Free, TIP, 18.0);
    p.machine.travel_z = 100.0;
    assert_eq!(at(&p, Lies::Flat, 100.0), (6.01, 6.01, BoundBy::ZTravel));
    assert!(list_says(&cut(&p, Lies::Flat, [100.0, 101.0], 6.0)).0.is_empty());
    let line = list_says(&cut(&p, Lies::Flat, [100.0, 101.0], 6.1)).0;
    assert!(line[0].contains(" cannot get low enough "), "{line:?}");
    assert_eq!(at_a_spot(&p, &ask(&p, 0.0), spot([100.0, 101.0], 6.1)).unwrap().refused, line);
}

/// A shank wider than the bit cuts, and of its edges nothing typed: the shank
/// ends the cut, and past it the simulation says so of the file.
#[test]
fn a_wide_shank_ends_a_cut_where_the_edges_are_not_known() {
    let p = with(&bar_of(Lies::Flat, Far::Free, TIP, 40.0), |tool| (tool.shank_diameter, tool.shoulder_length) = (6.0, Some(4.0)));
    assert_eq!(at(&p, Lies::Flat, 100.0), (8.01, 4.0, BoundBy::Shank));
    for depth in [3.9, 4.0, 5.0] {
        let got = at_a_spot(&p, &ask(&p, 0.0), spot([100.0, 103.0], depth)).unwrap();
        assert_eq!(got.refused, list_says(&cut(&p, Lies::Flat, [100.0, 103.0], depth)).0, "{depth}");
        assert_eq!((got.refused.is_empty(), got.uncut_bar), (depth <= 4.0, depth > 4.0));
    }
}

/// How the page has the names.
#[test]
fn what_ends_a_cut_is_named_as_the_page_reads_it() {
    let all = [BoundBy::Axis, BoundBy::Collet, BoundBy::Housing, BoundBy::ZTravel, BoundBy::CuttingLength, BoundBy::Shank];
    assert_eq!(serde_json::json!(all), serde_json::json!(["axis", "collet", "housing", "zTravel", "cuttingLength", "shank"]));
}
