//! The stretch of the bar in the chuck's jaws is not cut, and only what
//! reaches below the bar's own surface there is said to cut it, or for a neck
//! or a shank to reach into it: on a round bar that falls away from the crown.
//! The bars are wider than the chuck, 50 across, and are cut over it, so that
//! the chuck itself is not in the way.

use super::in_the_jaws_shank::{may_reach, would_reach};
use super::no_walls::{no_walls, with_walls};
use super::places::{from_x, moves, name, up_to_x};
use super::round::round_bar;
use super::*;
use crate::build::{build, Part};
use crate::toolpath::ProgramTool;

/// A round bar `across` wide, `held` of it in the jaws, `outer` pocketed
/// `depth` deep below its crown.
fn round(across: f64, held: f64, depth: f64, outer: Vec<[f64; 2]>) -> Project {
    let mut p = round_bar(across, vec![outer], vec![pocket("cut", 0, depth)]);
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(held), tailstock: false, in_far_chuck: None, slanted: None });
    p.validate().unwrap();
    p
}

/// The same of a rectangular bar 80 deep and 60 thick.
fn flat(held: f64, depth: f64, outer: Vec<[f64; 2]>) -> Project {
    let mut p = round(80.0, held, depth, outer);
    p.base.held = Held::Axis(Bar { in_chuck: Some(held), ..Bar::default() });
    p.base.thickness = 60.0;
    p.validate().unwrap();
    p
}

fn across_the_page(outer: Vec<[f64; 2]>, by: f64) -> Vec<[f64; 2]> {
    outer.into_iter().map(|[x, y]| [x, y + by]).collect()
}

fn is_built(p: &Project) {
    let text = || build(p, "cut", Part::Pocket).unwrap().gcode;
    assert_eq!(text(), text());
}

fn is_refused(p: &Project, held: u32) {
    // Nor does the wall let through what they refused.
    with_walls(|| assert!(build(p, "cut", Part::Pocket).is_err()));
    let want = format!("{} would cut the {held} mm of the bar that the chuck's jaws hold, and no step may cut there.", name(p));
    assert_eq!(build(p, "cut", Part::Pocket).unwrap_err(), [want]);
}

/// A bar 92 across, its crown 46 over the axis. The tool reaches as far as 9
/// up the page, 37 off the middle, where the bar is sqrt(46^2 - 37^2) =
/// 27.33 over the axis, 18.67 below the crown: at 18.6 it passes over it, at
/// 18.8 it cuts it, 27.2 over the axis and still 2.2 over the jaws.
#[test]
fn a_cut_in_the_air_beside_a_round_bar_is_not_a_cut_in_the_jaws() {
    let _open = no_walls();
    let low = vec![[2.0, 1.0], [16.0, 2.5], [14.0, 9.0], [3.0, 9.0]];
    let high = low.iter().map(|[x, y]| [*x, 92.0 - y]).collect::<Vec<_>>();
    is_built(&round(92.0, 10.0, 2.0, vec![[2.0, 1.0], [16.0, 1.0], [16.0, 9.0], [2.0, 9.0]]));
    for outer in [low, high] {
        for (depth, cuts) in [(2.0, false), (18.6, false), (18.8, true)] {
            let p = round(92.0, 10.0, depth, outer.clone());
            if cuts { is_refused(&p, 10) } else { is_built(&p) }
        }
    }
}

/// Over the crown any depth is a cut, in the jaws and not past them.
#[test]
fn a_cut_at_the_crown_in_the_jaws_is_refused() {
    let _open = no_walls();
    let at = |x: f64| round(92.0, 10.0, 0.5, across_the_page(from_x(x), 38.0));
    is_refused(&at(9.0), 10);
    is_built(&at(10.0));
}

/// Off the end of the bar, over the chuck, there is none of the bar.
#[test]
fn a_cut_past_the_bars_low_end_is_not_a_cut_in_the_jaws() {
    let _open = no_walls();
    for (end, cuts) in [(-2.0, false), (1.0, true)] {
        for p in [flat(10.0, 2.0, across_the_page(up_to_x(end), 32.0)), round(80.0, 10.0, 2.0, across_the_page(up_to_x(end), 32.0))] {
            if cuts { is_refused(&p, 10) } else { is_built(&p) }
        }
    }
}

/// With nothing in the jaws they hold none of the bar. The chuck is still in
/// the way of what comes down to it: 2 deep is 28 over the axis on the bar 60
/// thick, 3 over the chuck, and 6 deep is 24.
#[test]
fn with_nothing_in_the_jaws_only_the_chuck_is_kept_off() {
    let _open = no_walls();
    let outer = |by: f64| across_the_page(from_x(-3.0), by);
    for at in [|p: f64, o| flat(0.0, p, o), |p: f64, o| round(60.0, 0.0, p, o)] {
        is_built(&at(2.0, outer(22.0)));
        let p = at(6.0, outer(22.0));
        assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [format!("{} would hit the chuck's jaws: 2 mm are kept off them.", name(&p))]);
    }
}

/// `p` cut with a bit 1 across on a shank 6 across that begins 3 over its
/// tip. How long its edges are is not said: a pocket deeper than they are is
/// refused for that before it is asked what it cuts.
fn with_a_wide_shank(mut p: Project) -> Project {
    let tool = &mut p.tools[0];
    (tool.diameter, tool.shank_diameter) = (1.0, 6.0);
    (tool.flute_length, tool.shoulder_length) = (None, Some(3.0));
    tool.cutting.iter_mut().for_each(|row| row.stepover = 0.4);
    p.validate().unwrap();
    p
}

/// A bar 92 across, and the bit's middle at most 38 off its middle. The edges
/// reach in to 37.5, where the bar is sqrt(46^2 - 37.5^2) = 26.64 over the
/// axis: with its tip at 26.8 they pass over it by 0.16. The shank reaches in
/// to 35, where the bar is sqrt(46^2 - 35^2) = 29.85 over the axis, and it
/// begins 3 over the tip, at 29.8: there, 35 off the middle and 29.8 to 29.85
/// over the axis, it is in the bar. With the tip at 26.9 the shank begins at
/// 29.9 and passes.
#[test]
fn a_shank_that_meets_a_round_bar_beside_the_edges_is_refused() {
    let _open = no_walls();
    let low = vec![[2.0, 5.0], [9.0, 6.0], [8.0, 8.5], [3.0, 8.5]];
    let high = low.iter().map(|[x, y]| [*x, 92.0 - y]).collect::<Vec<_>>();
    for outer in [low, high] {
        let at = |tip: f64| with_a_wide_shank(round(92.0, 10.0, 46.0 - tip, outer.clone()));
        let is_reached = |p: &Project| assert_eq!(build(p, "cut", Part::Pocket).unwrap_err(), [would_reach(p, 10.0)]);
        is_reached(&at(26.8));
        is_built(&at(26.9));
        // The edges alone pass as deep.
        let mut p = at(26.8);
        p.tools[0].shank_diameter = 1.0;
        is_built(&p);
        // A shank that begins higher passes.
        let mut p = at(26.8);
        p.tools[0].shoulder_length = Some(3.1);
        is_built(&p);
        // Where it begins is not known: as low as the tip.
        let mut p = at(26.9);
        p.tools[0].shoulder_length = None;
        assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [may_reach(&p, 10.0)]);
        // With no shoulder said it begins where the edges end. The moves are
        // given to the check: the bit comes down 38 off the bar's middle and
        // goes along it.
        let y = if outer[0][1] < 46.0 { 8.0 } else { 84.0 };
        let hits = |tip: f64, edges: f64| {
            let mut p = at(tip);
            (p.tools[0].flute_length, p.tools[0].shoulder_length) = (Some(edges), None);
            let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
            let along = moves(&[[3.0, y, 5.0], [3.0, y, tip - 46.0], [8.0, y, tip - 46.0]], false);
            Places::of(&p, [60.0, 92.0, 92.0]).unwrap().unwrap().too_near(&along, &tools)
        };
        assert_eq!((hits(26.9, 3.0), hits(26.8, 3.1)), (Vec::new(), Vec::new()));
        let mut named = at(26.8);
        (named.tools[0].flute_length, named.tools[0].shoulder_length) = (Some(3.0), None);
        assert_eq!(hits(26.8, 3.0), [would_reach(&named, 10.0)]);
    }
}

/// Along the bar the same: the edges keep past the jaws, at 10, and the shank
/// reaches 2.5 further back. Over the crown it is in the bar once the cut is
/// deeper than where it begins.
#[test]
fn a_shank_that_reaches_back_over_the_jaws_is_refused_below_the_crown() {
    let _open = no_walls();
    let at = |x: f64, depth: f64| with_a_wide_shank(round(92.0, 10.0, depth, across_the_page(from_x(x), 38.0)));
    is_built(&at(10.0, 2.9));
    let p = at(10.0, 3.1);
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [would_reach(&p, 10.0)]);
    is_built(&at(12.51, 3.1));
}

/// A V-bit's shank begins no lower than its cone ends, also where the length
/// of its edges is not known: 3 over the tip of one 6 across at 90 degrees.
/// Its shank is 12 across here, and the bit comes along the crown of a bar 92
/// across with its middle at least 14 along it, 10 of it in the jaws. The
/// edges reach back 3 at the most, to 11, and are never over the jaws. The
/// shank reaches back to 8, and it is in the bar where it begins below the
/// crown, 46 over the axis: with the tip 2.99 deep it begins at 46.01 and
/// passes, 3.01 deep at 45.99. One that began at the tip would be in the bar
/// at 2.99, and one that began higher than the cone ends would pass at 3.01.
#[test]
fn the_shank_of_a_v_bit_begins_where_its_cone_ends() {
    let _open = no_walls();
    let mut tool = crate::tools::Tool::new("V", crate::tools::ToolKind::VBit, 6.0);
    tool.tip_angle = Some(90.0);
    tool.shank_diameter = 12.0;
    let mut p = round(92.0, 10.0, 1.0, across_the_page(from_x(12.0), 38.0));
    p.tools[0] = tool.clone();
    let places = Places::of(&p, [60.0, 92.0, 92.0]).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool }];
    let along = |deep: f64| places.too_near(&moves(&[[14.0, 40.0, -deep], [30.0, 47.0, -deep]], false), &tools);
    assert_eq!(along(2.99), Vec::<String>::new());
    assert_eq!(along(3.01), [may_reach(&p, 10.0)]);
}

/// A neck on a round bar, of a bit 1 across with its middle 38 off the bar's:
/// the neck, 4 across, reaches in to 36, where the bar is sqrt(46^2 - 36^2) =
/// 28.64 over the axis. It is taken from the tip, so a tip at 28.6 has it in
/// the bar and one at 28.7 does not. The edges, in to 37.5, are over the bar
/// at both, and the shank, from 20 up, is over the crown. A neck wider than
/// the edges is no tool the list takes: it is given to the check as it is.
#[test]
fn a_neck_that_reaches_into_a_round_bar_in_the_jaws_is_said_as_the_neck() {
    let _open = no_walls();
    let p = with_a_wide_shank(round(92.0, 10.0, 1.0, across_the_page(from_x(12.0), 38.0)));
    let mut tool = p.tools[0].clone();
    (tool.shoulder_length, tool.neck_diameter) = (Some(20.0), Some(4.0));
    let places = Places::of(&p, [60.0, 92.0, 92.0]).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool }];
    for y in [8.0, 84.0] {
        let at = |tip: f64| places.too_near(&moves(&[[3.0, y, tip - 46.0], [8.0, y, tip - 46.0]], false), &tools);
        assert_eq!(at(28.7), Vec::<String>::new());
        assert_eq!(at(28.6), [format!("The neck of {} would reach into the 10 mm of the bar that the chuck's jaws hold.", name(&p))]);
    }
}
