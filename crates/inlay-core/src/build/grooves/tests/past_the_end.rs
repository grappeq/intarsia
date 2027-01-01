//! What of a mill does not cut, its shank and its side over its cutting edges, against what stands of the
//! bar: past an end of the grooves, where a profile leaves the bar thick beyond as far as its mill is wide,
//! and beside the grooves where the bar was not turned to size. That refuses the step, as the list's
//! simulation would find it; a shank of which no length is typed is warned of.

use super::super::lathe_roughed::mill_of;
use super::super::turning_tasks::lathe;
use super::judged::is_sound;
use super::*;
use ToolKind::{BallEnd, FlatEnd, VBit};

/// A mill whose cutting edges are so long and that has a shank so wide, from where those end on.
pub(super) fn of(id: &str, kind: ToolKind, diameter: f64, edges: impl Into<Option<f64>>, shank: f64) -> Tool {
    Tool { flute_length: edges.into(), shank_diameter: shank, ..mill(id, kind, diameter) }
}

/// A ball of 2 on a shank of 6.
fn on_six(edges: impl Into<Option<f64>>) -> Tool {
    of("on six", BallEnd, 2.0, edges, 6.0)
}

/// A V of 90° whose tip is 0.1 wide.
fn v(id: &str, diameter: f64, edges: impl Into<Option<f64>>, shank: f64) -> Tool {
    Tool { tip_diameter: Some(0.1), tip_angle: Some(90.0), ..of(id, VBit, diameter, edges, shank) }
}

/// A groove 0.4 deep over all of a part 10 long: its floor is 4.6 from the axis.
fn short() -> Vec<Triangle> {
    on(|_| R, SHORT, 1, Section::Ball(1.0), 0.4, 40.0)
}

/// The grooves of a part in a bar that is not turned.
pub(super) fn as_put_in(shape: BarShape, part: &[Triangle], thick: f64, tools: &[Tool]) -> Scene {
    let mut scene = in_a(shape, Far::Tailstock, thick, part, LOW, &tools.iter().map(|tool| tool.id.as_str()).collect::<Vec<_>>());
    scene.p.tools.extend(tools.iter().cloned());
    scene
}

/// The same in a round bar that is turned down to the part first, with a mill so wide: so far past its ends.
pub(super) fn turned_with(wide: f64, part: &[Triangle], thick: f64, tools: &[Tool]) -> Scene {
    let mut scene = as_put_in(BarShape::Round, part, thick, tools);
    scene.p.tools.push(mill_of("turns", wide));
    scene.p.steps.insert(0, lathe("turned", |task| task.clearing_tool_ids = vec!["turns".into()]));
    scene
}

fn turned_in(part: &[Triangle], thick: f64, tools: &[Tool]) -> Scene {
    turned_with(3.175, part, thick, tools)
}

pub(super) fn why(scene: &Scene) -> String {
    file_of(scene).map(|_| ()).expect_err("it is cut").join("\n")
}

/// Whether it is cut. One that is, is sound by the list.
pub(super) fn cut_soundly(scene: &Scene) -> bool {
    let cut = file_of(scene).is_ok();
    if cut {
        is_sound(scene);
    }
    cut
}

const TURN: &str = "Turn the bar down further there by a lathe profile with a wider mill above this step";

/// The shank comes 3 past the mill's middle, which goes on past the end until nothing of the part is under it.
#[test]
fn a_shank_that_comes_past_the_stem_is_refused() {
    let said = format!("The bar still stands 14 mm thick 3.16 mm past the grooves' low end, and the shank of \"on six\", 6 mm wide from 1 mm over its tip on, would run into it. {TURN}, or take a mill with more room over its tip.");
    assert_eq!(why(&turned_in(&short(), 14.0, &[on_six(1.0)])), said);
    assert_eq!(why(&turned_in(&short(), 14.0, &[Tool { shoulder_length: Some(1.0), flute_length: None, ..on_six(1.0) }])), said);
}

/// A groove that is open at one end and ends at a wall in the part at the other.
#[test]
fn at_one_end_alone() {
    for (within, end) in [(0.0..10.0, "low"), (10.0..20.0, "far")] {
        let part = bar(&[(0.0, 10.0, 50), (10.0, 20.0, 50)], ROUND, |x| x * TAU / 40.0, |x, a| if within.contains(&x) { cut(Section::Ball(1.0), 0.4, R, a * R / slant(40.0, R)) } else { R });
        let said = why(&turned_in(&part, 14.0, &[on_six(1.0)]));
        assert!(said.starts_with("The bar still stands 14 mm thick 3.1") && said.contains(&format!(" mm past the grooves' {end} end, and the shank of ")), "{said}");
        assert!(cut_soundly(&turned_with(6.0, &part, 14.0, &[on_six(1.0)])));
    }
}

/// Each thing it says to do is enough.
#[test]
fn what_it_says_to_do_mends_it() {
    assert!(cut_soundly(&turned_with(6.0, &short(), 14.0, &[on_six(1.0)])));
    assert!(cut_soundly(&turned_in(&short(), 14.0, &[on_six(2.5)])));
    assert!(cut_soundly(&turned_in(&short(), 14.0, &[Tool { shoulder_length: Some(2.5), ..on_six(1.0) }])));
}

/// The bar's skin is 2.4 over the floor in a bar of 14, and the list lets a shank go 0.05 in.
#[test]
fn from_where_it_meets_the_bar() {
    assert_eq!([2.34, 2.36].map(|from| cut_soundly(&turned_in(&short(), 14.0, &[on_six(from)]))), [false, true]);
    assert_eq!([11.34, 11.28].map(|thick| cut_soundly(&turned_in(&short(), thick, &[on_six(1.0)]))), [false, true]);
}

#[test]
fn a_flat_mill_and_a_v() {
    let (slot, v_groove) = (walled(2.05 * slant(40.0, R), 1.0, 40.0), wound(Section::V, 0.8, 40.0));
    for (part, tool) in [(&slot, of("flat", FlatEnd, 2.0, 1.5, 6.0)), (&v_groove, v("v", 2.0, 1.5, 6.0))] {
        assert!(why(&turned_in(part, 14.0, std::slice::from_ref(&tool))).contains(&format!("and the shank of \"{}\", 6 mm wide from 1.5 mm over its tip on, would", tool.id)));
        assert!(cut_soundly(&turned_with(6.0, part, 14.0, std::slice::from_ref(&tool))));
        assert!(cut_soundly(&turned_in(part, 14.0, &[Tool { flute_length: Some(3.2), ..tool }])));
    }
}

/// A V as wide as its shank goes further past the end than the profile's mill. With no length typed it cuts as
/// high as its slanted side.
#[test]
fn the_side_of_a_v_past_the_end() {
    let part = wound(Section::V, 0.8, 40.0);
    let side = |thick: f64, edges: Option<f64>| turned_in(&part, thick, &[v("wide", 6.0, edges, 6.0)]);
    assert_eq!(why(&side(20.0, Some(1.0))), format!("The bar still stands 20 mm thick 3.16 mm past the grooves' low end, and the side of \"wide\", which cuts no higher than 1 mm over its tip, would run into it. {TURN}, or take a mill with longer cutting edges."));
    assert_eq!(why(&side(20.0, None)), format!("The bar still stands 20 mm thick 3.16 mm past the grooves' low end, and the side of \"wide\" may run into it. The flute length of \"wide\" is not typed, and it is taken to cut no higher than its slanted side, 2.95 mm over its tip. Type that length, or t{}.", &TURN[1..]));
    for (thick, edges) in [(12.0, Some(2.0)), (12.0, None), (20.0, Some(6.0))] {
        assert!(cut_soundly(&side(thick, edges)), "{thick} {edges:?}");
    }
}

/// For the ways of a narrow mill beside the middle a square bar is turned further, and a corner of it comes
/// nearer: the shank that keeps out on the one way of a narrow groove goes in on the outermost of a wide one.
#[test]
fn the_outermost_of_the_ways_side_by_side() {
    let with = |wide: f64, shoulder: f64| as_put_in(BarShape::Rectangular, &walled(wide, 0.5, f64::INFINITY), 12.0, &[Tool { shoulder_length: Some(shoulder), ..of("narrow", FlatEnd, 1.0, 22.0, 3.0) }]);
    assert!(cut_soundly(&with(1.05, 1.8)));
    assert!(why(&with(3.5, 1.8)).contains(", and the shank of \"narrow\", 3 mm wide from 1.8 mm over its tip on, would run into it. "));
    assert!(cut_soundly(&with(3.5, 3.0)));
}

/// Its edges cut a bar that was never turned to size, and where they are too short for that it is refused.
#[test]
fn a_bar_that_is_not_turned() {
    let with = |edges: f64| as_put_in(BarShape::Round, &short(), 14.0, &[of("ball", BallEnd, 2.0, edges, 2.0)]);
    assert_eq!([2.36, 2.39, 22.0].map(|edges| cut_soundly(&with(edges))), [false, true, true]);
    let said = why(&with(1.0));
    assert!(said.starts_with("The bar still stands 14 mm thick at 0") && said.ends_with(" mm from the part's low end, and the side of \"ball\", which cuts no higher than 1 mm over its tip, would run into it. Turn the bar down further there by a lathe profile above this step, or take a mill with longer cutting edges."), "{said}");
    assert!(cut_soundly(&turned_in(&short(), 14.0, &[of("ball", BallEnd, 2.0, 1.0, 2.0)])));
}

/// Edges shorter than the groove is deep: there turning the bar is no help, turned down already or not.
#[test]
fn edges_shorter_than_the_groove_is_deep() {
    let ball = |edges: f64| of("ball", BallEnd, 2.0, edges, 2.0);
    for scene in [turned_in(&short(), 14.0, &[ball(0.3)]), as_put_in(BarShape::Round, &short(), 14.0, &[ball(0.3)])] {
        let said = why(&scene);
        assert!(said.ends_with(" mm from the part's low end, and the side of \"ball\", which cuts no higher than 0.3 mm over its tip, would run into it. To turn the bar down to the part is not enough there: take a mill with longer cutting edges."), "{said}");
    }
    assert!(cut_soundly(&turned_in(&short(), 14.0, &[ball(0.4)])));
}

/// A square bar that is not turned, 6 out at its sides and 8.49 at its corners: wherever those come up.
#[test]
fn the_corners_of_a_square_bar() {
    for k in 0..6 {
        let part = bar(SHORT, ROUND, |x| x * TAU / 10.0 + 0.1 * f64::from(k), |_, a| cut(Section::Ball(1.0), 0.4, R, a * R / slant(10.0, R)));
        let with = |over: f64| as_put_in(BarShape::Rectangular, &part, 12.0, &[Tool { shoulder_length: Some(over), ..on_six(22.0) }]);
        let said = why(&with(3.8));
        assert!(said.starts_with("The bar still stands 16.97 mm thick at "), "{said}");
        assert!(cut_soundly(&with(3.9)), "{k}");
    }
}

/// A straight groove under the flat of a square bar, and one that is not under its middle: a corner beside
/// the shank is not under it.
#[test]
fn a_straight_groove_in_a_square_bar() {
    for (degrees, over) in [(0.0, 1.4), (20.0, 2.8), (45.0, 3.8)] {
        let part = bar(SHORT, ROUND, |_| f64::to_radians(degrees), |_, a| cut(Section::Ball(1.0), 0.4, R, a * R));
        let with = |over: f64| as_put_in(BarShape::Rectangular, &part, 12.0, &[Tool { shoulder_length: Some(over), ..on_six(22.0) }]);
        assert_eq!([over - 0.1, over + 0.1].map(|over| cut_soundly(&with(over))), [false, true], "{degrees}");
    }
}

/// A groove that ends at walls in the middle of a longer part, in a bar that is turned down no further than a
/// little past it.
#[test]
fn a_stretch_in_the_middle() {
    let part = bar(&[(0.0, 8.0, 40), (8.0, 16.0, 40), (16.0, 24.0, 40)], ROUND, |x| x * TAU / 40.0, |x, a| if (8.0..16.0).contains(&x) { cut(Section::Ball(1.0), 0.4, R, a * R / slant(40.0, R)) } else { R });
    let to = |to: f64| {
        let mut scene = turned_in(&part, 14.0, &[on_six(1.0)]);
        scene.p.steps[0] = lathe("turned", |task| task.to = Some(to));
        scene
    };
    let said = why(&to(16.5));
    assert!(said.starts_with("The bar still stands 14 mm thick 1.2") && said.contains(" mm past the grooves' far end, and the shank of ") && said.contains(" by a lathe profile above this step, or "), "{said}");
    assert!(cut_soundly(&to(20.0)));
}

/// In a bar that is not turned a V opens the groove wider than the ball after it is, whose edges are short.
#[test]
fn a_later_mill_goes_where_one_before_it_cleared() {
    let part = on(|_| R, SHORT, 1, Section::Ball(1.5), 0.6, 40.0);
    let (opens, narrow) = (v("opens", 6.0, 22.0, 6.0), mill("narrow", FlatEnd, 1.0));
    let after = of("after", BallEnd, 2.0, 1.0, 2.0);
    let with = |tools: &[&Tool]| as_put_in(BarShape::Round, &part, 12.0, &tools.iter().map(|tool| (*tool).clone()).collect::<Vec<_>>());
    for tools in [&[&after][..], &[&narrow, &after]] {
        assert!(why(&with(tools)).contains(", and the side of \"after\", which cuts no higher than 1 mm over its tip, would run into it. "));
    }
    let both = with(&[&opens, &after]);
    assert!(cut_soundly(&both));
    let file = file_of(&both).unwrap();
    assert_eq!(file.program.tools.len(), 2);
    assert_eq!(file.gcode, file_of(&both).unwrap().gcode);
}

/// A mill that finds nothing left to cut goes nowhere.
#[test]
fn a_later_mill_that_cuts_nothing() {
    let scene = as_put_in(BarShape::Round, &wound(Section::Ball(1.0), 0.4, 25.0), 12.0, &[mill("first", BallEnd, 2.0), on_six(1.0)]);
    assert!(cut_soundly(&scene));
    assert!(file_of(&scene).unwrap().notes.contains(&"\"on six\" finds nothing left to cut.".to_string()));
}

/// The part's land alone holds the shank up, and what the profile leaves stands no more over it than is let
/// off.
#[test]
fn a_shank_that_stands_on_the_part() {
    let steep = on(|_| R, SHORT, 1, Section::Ball(1.0), 0.4, 8.0);
    for from in [0.1, 0.36, 0.4] {
        assert!(cut_soundly(&turned_with(6.0, &steep, 14.0, &[Tool { shoulder_length: Some(from), ..on_six(1.0) }])), "{from}");
    }
    assert!(cut_soundly(&turned_with(6.0, &on(|x| 5.0 - x / 10.0, LONG, 1, Section::Ball(1.0), 0.4, 50.0), 14.0, &[on_six(0.5)])));
}

const UNKNOWN: &str = "where the shank begins is not known. Type the mill's flute length or its shoulder length.";

/// With no length typed the shank is taken to begin where the mill is at its full width, and the mill cuts as
/// one with no shank does.
#[test]
fn a_shank_of_which_no_length_is_typed_is_warned_of() {
    let (slot, v_groove) = (walled(2.05 * slant(40.0, R), 1.0, 40.0), wound(Section::V, 0.8, 40.0));
    for (part, tool) in [(&short(), on_six(None)), (&slot, of("flat", FlatEnd, 2.0, None, 6.0)), (&v_groove, v("v", 2.0, None, 6.0))] {
        let file = file_of(&turned_in(part, 14.0, std::slice::from_ref(&tool))).unwrap();
        let bare = file_of(&turned_in(part, 14.0, &[Tool { shank_diameter: 2.0, ..tool.clone() }])).unwrap();
        assert_eq!(unknown(&file).len(), 1);
        assert_eq!(unknown(&bare), NONE);
        assert_eq!(file.program.moves, bare.program.moves);
        assert_eq!(file.warnings.iter().filter(|line| !line.ends_with(UNKNOWN)).collect::<Vec<_>>(), bare.warnings.iter().collect::<Vec<_>>());
    }
}

const NONE: [&str; 0] = [];

fn unknown(file: &Built) -> Vec<&str> {
    file.warnings.iter().map(String::as_str).filter(|line| line.ends_with(UNKNOWN)).collect()
}

/// A length that is typed is believed either way, and what the warning says is no more than that it may.
#[test]
fn a_length_that_is_typed_settles_it() {
    let with = |tool: Tool| turned_in(&short(), 14.0, &[tool]);
    assert_eq!(unknown(&file_of(&with(on_six(None))).unwrap()), [format!("The shank of \"on six\" may run into the bar, which stands 14 mm thick 3.16 mm past the grooves' low end: {UNKNOWN}")]);
    for typed in [on_six(2.5), Tool { shoulder_length: Some(2.5), ..on_six(None) }] {
        assert!(cut_soundly(&with(typed.clone())));
        assert_eq!(unknown(&file_of(&with(typed)).unwrap()), NONE);
    }
    assert!(why(&with(on_six(1.0))).contains(", and the shank of \"on six\", 6 mm wide from 1 mm over its tip on, would run into it. "));
}

/// As low as it can begin it keeps out: no wider than the bar is turned down past the part, or in a bar
/// turned down far enough.
#[test]
fn a_shank_that_keeps_out_wherever_it_begins_is_not_told_of() {
    for scene in [turned_in(&short(), 14.0, &[Tool { shank_diameter: 3.0, ..on_six(None) }]), turned_with(6.0, &short(), 14.0, &[on_six(None)])] {
        assert_eq!(unknown(&file_of(&scene).unwrap()), NONE);
    }
}

/// Each mill is warned of by itself, and refused is what is known of another.
#[test]
fn two_of_no_known_length() {
    let low = of("low", BallEnd, 1.0, None, 6.0);
    let file = file_of(&turned_in(&short(), 14.0, &[low.clone(), on_six(None)])).unwrap();
    assert_eq!(unknown(&file).iter().map(|line| line.split('"').nth(1).unwrap()).collect::<Vec<_>>(), ["low", "on six"]);
    assert!(why(&turned_in(&short(), 14.0, &[low, on_six(1.0)])).starts_with("The bar still stands 14 mm thick 3.16 mm past the grooves' low end, and the shank of \"on six\", "));
}

/// The V before it opens the groove wider than its shank is.
#[test]
fn a_later_one_of_no_known_length_in_room_that_is_cleared() {
    let part = on(|_| R, SHORT, 1, Section::Ball(1.5), 0.6, 40.0);
    let after = of("after", BallEnd, 2.0, None, 2.4);
    let told = |tools: &[Tool]| unknown(&file_of(&as_put_in(BarShape::Round, &part, 12.0, tools)).unwrap()).len();
    assert_eq!([told(&[after.clone()]), told(&[v("opens", 6.0, 22.0, 6.0), after.clone()])], [1, 0]);
}
/// A round bar is lower beside a straight groove than over its middle, and what of that is ahead of the mill
/// its passes before took: so a shank and a side may be lower over the tip than the groove is deep, where no
/// pass goes deeper at once than that.
#[test]
fn beside_a_straight_groove() {
    let part = walled(3.0, 1.0, f64::INFINITY);
    let with = |edges: f64, shoulder: f64, stepdown: f64| {
        let mut tool = Tool { shoulder_length: Some(shoulder), ..of("m", FlatEnd, 3.0, edges, 6.0) };
        tool.cutting[0].stepdown = stepdown;
        turned_with(6.0, &part, 14.0, &[tool])
    };
    // Under 0.77 the land beside the groove holds the shank up.
    assert_eq!([0.7, 0.8].map(|shoulder| cut_soundly(&with(2.0, shoulder, 0.25))), [true, true]);
    assert_eq!([0.75, 0.85].map(|edges| cut_soundly(&with(edges, 2.0, 0.25))), [false, true]);
    assert!(why(&with(2.0, 0.85, 1.0)).contains(" mm thick at ") && why(&with(0.85, 2.0, 1.0)).contains("is not enough there: take a mill with longer cutting edges."));
}

/// The same under a ball, which takes less the further aside it is.
#[test]
fn beside_a_straight_groove_of_a_ball() {
    let part = on(|_| R, SHORT, 1, Section::Ball(1.0), 0.4, f64::INFINITY);
    let with = |edges: f64| {
        let mut tool = of("m", BallEnd, 2.0, edges, 2.0);
        tool.cutting[0].stepdown = 0.1;
        turned_with(6.0, &part, 14.0, &[tool])
    };
    assert_eq!([0.33, 0.37].map(|edges| cut_soundly(&with(edges))), [false, true]);
}
