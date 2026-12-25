//! How deep a bit reaches along a bar, held to the steps that are built and
//! refused: 0.05 short of the reach a cut is given, and 0.1 past it none is.

use super::housing_sides::typed;
use super::jaws_scene::{corner, jawed};
use super::reach_scene::{ask, bar_of, cut, deepest, held, low_over_the_bed, step_says, Far, Lies, HELD, HITS_THE_BED, LONG, OUTS};
use super::run::turned_bar;
use super::second_chuck::in_second;
use super::slant::facing;
use super::*;
use crate::build::{build, Part};

/// The bit's middle is within this of a wall nowhere: 4 of the collet and the
/// 2 kept.
const OFF: f64 = 6.0;

/// Along the whole of a bar at three stick-outs: the stretches lie end to end,
/// and a cut on each place of a grid is built and refused as they say.
///
/// One thing is exempt from "0.1 deeper is refused": a cut on the 2 mm along the
/// bar in which the housing is off the end of a plain cylinder by less than is
/// kept, with no jaw typed. What is kept is there a rounding of the cylinder's
/// edge, that falls away over those 2, and the stretch says the most of it: what
/// is deeper `may` be cut. With jaws typed what is kept is square, and nothing is
/// exempt.
fn as_the_steps_are(lies: Lies, far: Far, on: Option<HeldOn>) {
    let (held, mut seen) = (held(on), [0; 3]);
    for out in OUTS {
        let p = bar_of(lies, far, on, out);
        let got = reach(&p, &ask(&p, lies.degrees())).unwrap();
        let what = format!("{lies:?} {far:?} {on:?} {out}");
        assert_eq!((&got.refused, got.stick_out), (&None, Some(out)), "{what}");
        assert_eq!(got.axis_depth, lies.axis(), "{what}");
        let end = LONG - if far == Far::Chuck { held[1] } else { 0.0 };
        assert_eq!((got.stretches[0].from, got.stretches.last().unwrap().to), (held[0], end), "{what}");
        assert!(got.stretches.windows(2).all(|pair| pair[0].to == pair[1].from && pair[0].from < pair[0].to), "{what}: {got:?}");
        for one in &got.stretches {
            assert_eq!((one.deepest.is_none(), one.to_the_axis.is_none()), (one.why.is_some(), one.why.is_some()), "{what}: {one:?}");
            assert!(one.deepest.is_none_or(|deep| (0.0..=lies.axis()).contains(&deep)), "{what}: {one:?}");
        }
        let mut x = held[0] - 3.0;
        while x < end + 2.0 {
            let way = [x, x + 1.3];
            let says = |depth: f64| step_says(&cut(&p, lies, way, depth));
            let off_the_walls = way[0] >= held[0] + OFF && (far == Far::Free || way[1] <= end - OFF);
            let at = format!("{what} at {x}");
            if way[0] > held[0] && way[1] < end {
                assert_eq!(deepest(&got, way).is_some(), off_the_walls, "{at}: {got:?}");
            }
            if !off_the_walls {
                assert!(says(1.0).concat().contains("Keep "), "{at}");
                seen[0] += 1;
            } else if way[1] < end {
                let deep = deepest(&got, way).unwrap();
                if deep > 0.1 {
                    assert_eq!(says(deep - 0.05), Vec::<String>::new(), "{at}: {deep}");
                }
                if deep < lies.axis() {
                    // The housing's 30 to the left, and 40 to the right.
                    let on_the_edge = |off: f64, reach: f64| off > reach && off < reach + 2.0;
                    let far_edge = far != Far::Free && on_the_edge(end - way[1], 40.0);
                    let may = on.is_none() && (on_the_edge(way[0] - held[0], 30.0) || far_edge);
                    assert!(may || !says(deep + 0.1).is_empty(), "{at}: {deep}");
                    seen[1] += 1;
                } else {
                    seen[2] += 1;
                }
            }
            x += 7.3;
        }
    }
    assert!(seen.iter().all(|n| *n > 2), "{seen:?}");
}

macro_rules! along {
    ($($name:ident: $lies:ident $far:ident $on:expr;)*) => {
        $(#[test]
        fn $name() {
            as_the_steps_are(Lies::$lies, Far::$far, $on);
        })*
    };
}

along! {
    flat_with_a_free_end: Flat Free Some(HeldOn::Tip);
    flat_in_two_chucks: Flat Chuck Some(HeldOn::Tip);
    flat_on_the_tailstock: Flat Tailstock Some(HeldOn::Tip);
    flat_reversed_on_the_inner_step: Flat Chuck Some(HeldOn::Inner);
    flat_with_no_jaw_typed: Flat Chuck None;
    on_edge_with_a_free_end: OnEdge Free Some(HeldOn::Tip);
    on_edge_in_two_chucks: OnEdge Chuck Some(HeldOn::Tip);
    on_edge_reversed_on_the_outer_step: OnEdge Free Some(HeldOn::Outer);
    on_edge_on_the_tailstock_with_no_jaw_typed: OnEdge Tailstock None;
    round_with_a_free_end: Round Free Some(HeldOn::Tip);
    round_in_two_chucks: Round Chuck Some(HeldOn::Tip);
    round_on_the_tailstock: Round Tailstock Some(HeldOn::Tip);
    round_reversed_on_the_inner_step: Round Chuck Some(HeldOn::Inner);
}

/// Where the housing's left comes 2 before each step of the first chuck's jaws
/// and its right before the second's, and how deep the circle of each leaves
/// the bit: `out` and 6 up to the housing, 2 over the circle.
#[test]
fn the_stretches_are_the_jaws_as_the_housing_comes_over_them() {
    let out = 36.0;
    let p = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), out);
    let got = reach(&p, &ask(&p, 0.0)).unwrap();
    let deep = |past: f64| (((8.01 + out + 6.0 - 2.0 - corner(22.015, past)) * 100.0).floor() / 100.0).min(8.01);
    let end = LONG - HELD[1];
    // Those that reach as deep, one after the other, are one here.
    let mut as_deep: Vec<(f64, f64, Option<f64>)> = Vec::new();
    for one in &got.stretches {
        match as_deep.last_mut().filter(|last| last.2 == one.deepest) {
            Some(last) => last.1 = one.to,
            None => as_deep.push((one.from, one.to, one.deepest)),
        }
    }
    let over = Some(deep(22.0));
    assert_eq!(as_deep, [(12.0, 18.0, None), (18.0, 28.999, over), (28.999, end - 26.999, Some(8.01)), (end - 26.999, end - 6.0, over), (end - 6.0, end, None)]);
}

/// How far the bit is said to have to stick out for the axis is what a step
/// down to it asks, on every stretch, and the most of them for all of the bar.
#[test]
fn what_the_axis_asks_is_what_a_step_down_to_it_says() {
    for lies in [Lies::Flat, Lies::OnEdge, Lies::Round] {
        let p = bar_of(lies, Far::Chuck, Some(HeldOn::Tip), 80.0);
        let got = reach(&p, &ask(&p, lies.degrees())).unwrap();
        let mut most: f64 = 0.0;
        for one in got.stretches.iter().filter(|one| one.why.is_none()) {
            assert_eq!(one.deepest, Some(lies.axis()));
            let middle = (one.from + one.to) / 2.0;
            let built = crate::build::preview(&cut(&p, lies, [middle, middle + 0.3], lies.axis()), "cut", Part::Pocket).unwrap().built;
            let (says, asked) = (built.stick_out[0].least.unwrap(), one.to_the_axis.unwrap());
            assert!((says - asked).abs() < 0.011, "{lies:?} {one:?}: {says}");
            most = most.max(asked);
        }
        assert_eq!(got.to_the_axis, Some(most));
        assert!(most > lies.axis() + 10.0, "{most}");
    }
}

/// At a slant a facing of the whole bar goes from wall to wall: it is given as
/// deep as the shallowest stretch, and no deeper. The bar and its jaws turn no
/// stretch along the bar.
#[test]
fn at_a_slant_a_facing_goes_as_deep_as_the_shallowest_stretch() {
    for degrees in [30.0, 101.5, 247.5] {
        let at = |depth: f64, out: f64| {
            let mut p = turned_bar(vec![to("t", degrees), facing("f", depth)]);
            p.design.as_mut().unwrap().width = LONG;
            p.base.held.bar_mut().unwrap().in_chuck = Some(HELD[0]);
            (p.tools[0].flute_length, p.tools[0].length) = (None, Some(10.0 + out));
            over_the_bit(&mut p, 3.0, 6.0, 3.0);
            p.machine.min_grip = Some(10.0);
            p.machine.axis.as_mut().unwrap().axis_below_top = Some(150.0);
            let p = jawed(typed(in_second(p, HELD[1]), [None, Some(30.0), Some(40.0)]), HeldOn::Tip);
            p.validate().unwrap();
            p
        };
        let p = at(1.0, 24.0);
        let got = reach(&p, &ask(&p, degrees)).unwrap();
        let (s, c) = f64::to_radians(degrees).sin_cos();
        assert!((got.axis_depth - (44.03 * s.abs() + 16.02 * c.abs()) / 2.0).abs() < 0.001);
        let deep = got.stretches.iter().filter_map(|one| one.deepest).fold(f64::INFINITY, f64::min);
        assert!(deep > 0.5 && deep < got.axis_depth, "{degrees}: {got:?}");
        assert!(build(&at(deep - 0.05, 24.0), "f", Part::Pocket).is_ok(), "{degrees}: {deep}");
        let why = build(&at(deep + 0.1, 24.0), "f", Part::Pocket).unwrap_err();
        assert!(why[0].starts_with("The housing over "), "{degrees}: {why:?}");
    }
}

/// Neither a jaw nor what the chuck sweeps typed: the line each step is
/// refused in, and nothing of how deep.
#[test]
fn with_neither_jaw_nor_sweep_typed_the_refusal_is_answered() {
    for (far, line) in [(Far::Free, NO_SWEEP), (Far::Chuck, NO_FAR_SWEEP)] {
        let mut p = bar_of(Lies::Flat, far, None, 30.0);
        let axis = p.machine.axis.as_mut().unwrap();
        if far == Far::Free { axis.chuck_diameter = None } else { axis.far_chuck_diameter = None };
        let got = reach(&p, &ask(&p, 0.0)).unwrap();
        assert_eq!((got.refused.as_deref(), got.stretches.len(), got.to_the_axis), (Some(line), 0, None));
        assert_eq!(step_says(&p), [line]);
        let at = at_a_spot(&p, &ask(&p, 0.0), super::reach_scene::spot([50.0, 51.0], 2.0)).unwrap();
        assert_eq!((at.refused, at.stick_out), (vec![line.to_string()], None));
    }
}

/// A bar too low over the bed refuses every step, and how deep the bit would
/// reach is there to be seen all the same.
#[test]
fn with_the_bar_too_low_the_stretches_stand_beside_the_line() {
    let p = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 30.0);
    let clear = reach(&p, &ask(&p, 0.0)).unwrap();
    let mut p = low_over_the_bed(&p);
    let got = reach(&p, &ask(&p, 0.0)).unwrap();
    assert_eq!(got.refused, step_says(&p).pop());
    assert!(got.refused.as_ref().unwrap().contains(HITS_THE_BED));
    let got_line = got.refused.clone().unwrap();
    assert_eq!(Reach { refused: None, ..got }, clear);
    // Nor can the bit stick out so far: both are said, and how deep it gets as
    // far out as it can.
    let far = reach(&p, &ReachAsk { stick_out: Some(200.0), ..ask(&p, 0.0) }).unwrap();
    let name = &p.tools[0].name;
    assert_eq!(far.refused, Some(format!("{} \"{name}\" cannot stick out 200 mm in a file on this bar: from 0 to 30 mm.", got_line)));
    assert_eq!(Reach { refused: None, ..far }, clear);
    // On a step the jaw has not, there is nothing to count from.
    p.base.held.bar_mut().unwrap().held_on = HeldOn::Outermost;
    let got = reach(&p, &ask(&p, 0.0)).unwrap();
    assert_eq!((got.refused.as_deref(), got.stretches.len()), (Some(NO_SUCH_FACE), 0));
}

/// The stick-out asked for stands in the place of the bit's most: as deep as
/// with a bit that can stick out no more. Past what the machine lifts, or with
/// the cutting edges in the collet, there is no file: that is said, and the
/// stretches are those of the nearest it can.
#[test]
fn a_stick_out_is_asked_within_what_the_machine_lets_it() {
    let mut p = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 60.0);
    p.tools[0].flute_length = Some(12.0);
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(80.0);
    let at = |out: Option<f64>| reach(&p, &ReachAsk { stick_out: out, ..ask(&p, 0.0) }).unwrap();
    // It travels 5 over the 23.427 the bar sweeps.
    let most = 80.0 - 28.427;
    let whole = at(None);
    assert_eq!((whole.least, whole.most, whole.stick_out), (Some(12.0), Some((most * 100.0f64).floor() / 100.0), whole.most));
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap().stick_out[0].most, whole.most);
    let short = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 30.0);
    let own = reach(&short, &ask(&short, 0.0)).unwrap();
    // Only the cutting edges, 12 of them, ask more for the axis of this one.
    let deep = |got: &Reach| got.stretches.iter().map(|one| (one.from, one.to, one.deepest)).collect::<Vec<_>>();
    let at_30 = at(Some(30.0));
    assert_eq!((deep(&at_30), &at_30.refused), (deep(&own), &None));
    let name = &p.tools[0].name;
    for wrong in [11.9, 51.6, 200.0] {
        let got = at(Some(wrong));
        assert_eq!(got.refused, Some(format!("\"{name}\" cannot stick out {wrong} mm in a file on this bar: from 12 to 51.57 mm.")));
        let nearest = if wrong < 12.0 { 12.0 } else { 51.57 };
        assert_eq!(Reach { refused: None, ..got }, at(Some(nearest)));
    }
    // A safe height of the step's own lifts it further.
    let high = reach(&p, &ReachAsk { safe_height: Some(9.0), ..ask(&p, 0.0) }).unwrap();
    assert_eq!(high.most, Some(47.57));
    p.setup.safe_height = 9.0;
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap().stick_out[0].most, high.most);
}

/// Where the bar is too low over the bed no step is cut, and the stretches, which
/// do not hang on it, are there: of a tool of no known length as well, which can stick
/// out as far as Z lifts it.
#[test]
fn with_the_bar_too_low_or_no_length_the_stretches_are_there() {
    let p = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 30.0);
    let whole = reach(&p, &ask(&p, 0.0)).unwrap();
    let p = low_over_the_bed(&p);
    let got = reach(&p, &ask(&p, 0.0)).unwrap();
    let line = refusal(&p, 1).unwrap();
    assert!(line.contains(HITS_THE_BED));
    assert_eq!((got.refused.clone(), step_says(&p)), (Some(line.clone()), vec![line.clone()]));
    assert!(got.stretches.len() > 3);
    assert_eq!(Reach { refused: None, ..got }, whole);
    let at = at_a_spot(&p, &ask(&p, 0.0), super::reach_scene::spot([60.0, 61.0], 2.0)).unwrap();
    assert_eq!((at.refused, at.stick_out.is_some(), at.uncut_bar), (vec![line], true, false));

    let mut p = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 30.0);
    p.tools[0].length = None;
    let got = reach(&p, &ask(&p, 0.0)).unwrap();
    // It travels 5 over the 23.427 the bar sweeps, under the 120 of the collet.
    assert_eq!((&got.refused, got.stick_out, got.most), (&None, Some(91.57), Some(91.57)));
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap().stick_out[0].most, got.most);
    assert!(got.stretches.iter().filter(|one| one.why.is_none()).all(|one| one.deepest == Some(8.01) && one.bound_by == Some(BoundBy::Axis)), "{got:?}");
    let at_30 = reach(&p, &ReachAsk { stick_out: Some(30.0), ..ask(&p, 0.0) }).unwrap();
    assert_eq!(at_30.stretches, whole.stretches);
}

/// The axis so little under the top of Z that the housing on the way over the bar
/// to the back is too low over the tallest step of the jaws, however far the bit
/// sticks out: nothing is cut there, however shallow, and the line is the step's.
#[test]
fn where_the_way_to_the_back_is_too_low_no_tool_goes() {
    let mut p = bar_of(Lies::Flat, Far::Free, Some(HeldOn::Tip), 40.0);
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(corner(22.015, 22.0) + 2.0 - 6.0 - 0.1);
    let got = reach(&p, &ask(&p, 0.0)).unwrap();
    let way = [22.0, 23.0];
    assert_eq!((deepest(&got, way), got.stretches[1].bound_by), (Some(0.0), Some(BoundBy::Housing)));
    let shallow = cut(&p, Lies::Flat, way, 0.2);
    // The housing over the jaws is said first, where the bit is too short too.
    let [why] = step_says(&shallow).try_into().unwrap();
    assert!(why.starts_with("The housing over ") && why.contains(" the chuck's jaws: the bit must stick out at least "), "{why}");
    assert!(deepest(&got, [60.0, 61.0]).unwrap() > 1.0, "{got:?}");
}

/// A housing as wide all round with no jaw typed is round: beside the middle of
/// the bar it asks less, and the stretch says what the middle does.
#[test]
fn a_round_housing_is_asked_where_the_cut_is_across_the_bar() {
    let p = typed(bar_of(Lies::Flat, Far::Free, None, 20.0), [Some(60.0), None, None]);
    let at = |across: Option<[f64; 2]>| at_a_spot(&p, &ask(&p, 0.0), Spot { from: 40.0, to: 41.0, across, depth: 5.0, through: false }).unwrap().stick_out.unwrap();
    let middle = at(None);
    assert_eq!(at(Some([10.0, 30.0])), middle);
    assert!(at(Some([40.0, 42.0])) < middle - 0.5, "{} {middle}", at(Some([40.0, 42.0])));
}

/// On the bed, and with no drawing, there is no bar to ask.
#[test]
fn with_no_bar_nothing_is_answered() {
    let mut p = bar_of(Lies::Flat, Far::Free, Some(HeldOn::Tip), 20.0);
    p.design = None;
    assert_eq!(reach(&p, &ask(&p, 0.0)), None);
    let mut p = bar_of(Lies::Flat, Far::Free, Some(HeldOn::Tip), 20.0);
    p.base.held = Held::Bed;
    assert_eq!(reach(&p, &ask(&p, 0.0)), None);
}
