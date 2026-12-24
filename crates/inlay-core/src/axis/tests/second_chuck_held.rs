//! The stretch of the bar in the second chuck's jaws is material no step
//! cuts, nor its neck, its shank or a rapid reaches into, as the first's is
//! (`in_the_jaws`, `in_the_jaws_shank`, `rapids_said`): said only of what goes
//! below the bar's own surface there. The bars are 60 long, 80 deep and 60
//! thick, and round, 92 across, 10 mm of each in the second chuck, whose
//! jaws' tips are at 50. They are cut over both chucks.

use super::no_walls::no_walls;
use super::places::{from_x, moves, name, up_to_x};
use super::round::round_bar;
use super::second_chuck::in_second;
use super::slant::facing;
use super::*;
use crate::build::{build, join_at, Part};
use crate::timeline::timeline;
use crate::toolpath::{Move, ProgramTool, P3};

/// `outer`, drawn up the page from 0, pocketed `depth` deep over the middle.
fn cut(shape: BarShape, holds: f64, depth: f64, outer: Vec<[f64; 2]>) -> Project {
    let (deep, thick) = if shape == BarShape::Round { (92.0, 92.0) } else { (80.0, 60.0) };
    let outer = outer.into_iter().map(|[x, y]| [x, y + deep / 2.0 - 8.0]).collect();
    drawn(shape, deep, thick, holds, depth, outer)
}

fn drawn(shape: BarShape, deep: f64, thick: f64, holds: f64, depth: f64, outer: Vec<[f64; 2]>) -> Project {
    let mut p = round_bar(deep, vec![outer], vec![pocket("cut", 0, depth)]);
    p.base.held = Held::Axis(Bar { shape, in_chuck: Some(0.0), ..Bar::default() });
    p.base.thickness = thick;
    in_second(p, holds)
}

/// With a bit 1 across on a shank 6 across that begins `up` over its tip.
fn on_a_shank(mut p: Project, up: Option<f64>) -> Project {
    let tool = &mut p.tools[0];
    (tool.diameter, tool.shank_diameter, tool.flute_length, tool.shoulder_length) = (1.0, 6.0, None, up);
    tool.cutting.iter_mut().for_each(|row| row.stepover = 0.4);
    p.validate().unwrap();
    p
}

const BOTH: [BarShape; 2] = [BarShape::Rectangular, BarShape::Round];

fn is_built(p: &Project) {
    let text = || {
        let t = timeline(p).unwrap();
        assert!(t.steps[0].errors.is_empty() && t.files[0].complete, "{:?}", t.steps[0].errors);
        build(p, "cut", Part::Pocket).unwrap().gcode
    };
    assert_eq!(text(), text());
}

fn is_refused(p: &Project, want: &str) {
    let why = build(p, "cut", Part::Pocket).unwrap_err();
    assert_eq!(why, [want]);
    let t = timeline(p).unwrap();
    assert!(t.steps[0].errors == why && t.files[0].built.is_none());
}

fn held(holds: f64) -> String {
    format!("the {holds} mm of the bar that the second chuck's jaws hold")
}

fn cuts_it(p: &Project, holds: f64) -> String {
    format!("{} would cut {}, and no step may cut there.", name(p), held(holds))
}

fn reaches_in(p: &Project) -> String {
    format!("{} would reach into {}.", name(p), held(10.0))
}

#[test]
fn the_stretch_in_the_second_chuck_is_not_cut_where_the_tool_passes_over_it() {
    let _open = no_walls();
    for shape in BOTH {
        let at = |x: f64| cut(shape, 10.0, 2.0, up_to_x(x));
        is_refused(&at(51.0), &cuts_it(&at(51.0), 10.0));
        is_built(&at(50.0));
        // Wholly in it, and half a millimetre held.
        is_refused(&at(59.0), &cuts_it(&at(59.0), 10.0));
        let p = cut(shape, 0.5, 2.0, up_to_x(60.0));
        is_refused(&p, &cuts_it(&p, 0.5));
        is_built(&cut(shape, 0.5, 2.0, up_to_x(59.5)));
    }
}

/// Past the bar's far end there is none of it, and with nothing held none.
#[test]
fn a_cut_past_the_bars_far_end_is_not_a_cut_in_the_jaws() {
    let _open = no_walls();
    for shape in BOTH {
        is_built(&cut(shape, 10.0, 2.0, from_x(62.0)));
        let p = cut(shape, 10.0, 2.0, from_x(59.0));
        is_refused(&p, &cuts_it(&p, 10.0));
        is_built(&cut(shape, 0.0, 2.0, up_to_x(63.0)));
    }
}

/// On the round bar 37 off the middle the surface is 18.67 below the crown, as
/// in `in_the_jaws`: beside it, in the air, there is nothing to cut.
#[test]
fn a_cut_in_the_air_beside_a_round_bar_is_not_a_cut_in_the_jaws() {
    let _open = no_walls();
    let low = vec![[44.0, 1.0], [58.0, 2.5], [56.0, 9.0], [45.0, 9.0]];
    let high = low.iter().map(|[x, y]| [*x, 92.0 - y]).collect::<Vec<_>>();
    for outer in [low, high] {
        let at = |depth: f64| drawn(BarShape::Round, 92.0, 92.0, 10.0, depth, outer.clone());
        is_built(&at(18.6));
        is_refused(&at(18.8), &cuts_it(&at(18.8), 10.0));
    }
}

/// The edges end at the jaws' tips and the shank reaches 2.5 further. The
/// chuck itself is small here, and clear below cuts this deep.
#[test]
fn a_shank_that_reaches_into_the_second_chucks_stretch_is_refused() {
    let _open = no_walls();
    for shape in BOTH {
        let at = |x: f64, depth: f64, up: Option<f64>| {
            let mut p = on_a_shank(cut(shape, 10.0, depth, up_to_x(x)), up);
            p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(4.0);
            p
        };
        let p = at(50.0, 3.1, Some(3.0));
        is_refused(&p, &format!("The shank of {} would reach into {}.", name(&p), held(10.0)));
        is_built(&at(50.0, 2.9, Some(3.0)));
        is_built(&at(47.49, 3.1, Some(3.0)));
        let p = at(50.0, 1.0, None);
        is_refused(
            &p,
            &format!("The shank of {} may reach into {}: where it begins is not known. Give its flute length or shoulder length in the tool list.", name(&p), held(10.0)),
        );
        // The edges there too, it is they that are said.
        let p = at(51.0, 3.1, Some(3.0));
        is_refused(&p, &cuts_it(&p, 10.0));
    }
}

/// What is said of the moves `through` of `p`'s first tool.
fn said(p: &Project, through: &[P3], rapid: bool) -> Vec<String> {
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let size = [60.0, p.design.as_ref().unwrap().height, p.base.thickness];
    Places::of(p, size).unwrap().unwrap().too_near(&moves(through, rapid), &tools)
}

#[test]
fn a_neck_that_reaches_into_the_second_chucks_stretch_is_said_as_the_neck() {
    let _open = no_walls();
    for shape in BOTH {
        let mut p = on_a_shank(cut(shape, 10.0, 1.0, up_to_x(40.0)), Some(20.0));
        p.tools[0].neck_diameter = Some(4.0);
        let middle = p.design.as_ref().unwrap().height / 2.0;
        let to = |x: f64| said(&p, &[[30.0, middle, -2.9], [x, middle + 1.0, -2.9]], false);
        assert_eq!(to(48.1), [format!("The neck of {} would reach into {}.", name(&p), held(10.0))]);
        assert_eq!(to(48.0), Vec::<String>::new());
    }
}

/// Straight down, across and aslant: the end mill is 3.175 across, so that at
/// 48 along the bar it is clear of the stretch by 0.41.
#[test]
fn a_rapid_into_the_second_chucks_stretch_is_refused() {
    let _open = no_walls();
    let (y, up) = (40.0, 30.0);
    let p = cut(BarShape::Rectangular, 10.0, 2.0, up_to_x(40.0));
    for (to, reaches) in [([55.0, y, -0.01], true), ([55.0, y, 0.0], false), ([49.0, y, -2.0], true), ([48.0, y, -2.0], false), ([61.0, y, -2.0], true), ([62.0, y, -2.0], false)] {
        let want = if reaches { vec![reaches_in(&p)] } else { Vec::new() };
        assert_eq!(said(&p, &[[to[0], y, up], to], true), want, "{to:?}");
        // Aslant to past the bar's end it would come down through the stretch.
        if to[0] < 60.0 {
            assert_eq!(said(&p, &[[30.0, y - 9.0, up], to, [30.0, y + 7.0, up]], true), want, "{to:?}");
        }
    }
    // Low across the whole stretch, both ends clear of it.
    assert_eq!(said(&p, &[[40.0, 50.0, -1.0], [68.0, 50.0, -1.0]], true), [reaches_in(&p)]);
    // Beside the crown of the round one it is asked of the bar itself.
    let p = cut(BarShape::Round, 10.0, 2.0, up_to_x(40.0));
    let at = |deep: f64| said(&p, &[[55.0, 9.0 - 3.175 / 2.0, up], [55.0, 9.0 - 3.175 / 2.0, -deep]], true);
    assert_eq!((at(18.6), at(18.8)), (Vec::new(), vec![reaches_in(&p)]));
}

/// A joined file with such a rapid is not given, and says of which step.
#[test]
fn a_joined_file_with_a_rapid_into_the_stretch_is_refused_by_the_step() {
    let _open = no_walls();
    let mut p = cut(BarShape::Rectangular, 10.0, 2.0, up_to_x(40.0));
    p.steps = vec![pocket("first", 0, 2.0), to("t", 180.0), pocket("cut", 0, 3.0)];
    let whole = ["first", "cut"].map(|id| build(&p, id, Part::Pocket).unwrap());
    let joined = |low: f64| {
        let mut parts = whole.clone();
        let travel = parts[1].program.safe_z;
        let moves = &mut parts[1].program.moves;
        let last = moves.iter().rposition(|m| matches!(m, Move::SpindleOff)).unwrap();
        let there = |z: f64| Move::Rapid { to: [56.0, 41.0, z] };
        moves.splice(last..last, [there(travel), there(low), there(travel)]);
        let parts: Vec<_> = ["first", "cut"].into_iter().zip(&parts).collect();
        join_at(&p, &parts, &[0, 2], 0, "stock")
    };
    assert_eq!(joined(-0.5).unwrap_err(), [format!("cut: {}", reaches_in(&p))]);
    joined(1.0).unwrap();
}

/// A facing at a slant reaches over all of the bar: `slant_holder`'s, with
/// the first chuck small and holding none of it. At 30 degrees it is 15.944
/// over the axis: 0.9 over a second chuck 30 across that holds none either.
#[test]
fn a_facing_at_a_slant_is_held_off_the_second_chuck_and_what_it_holds() {
    let _open = no_walls();
    let faced = |degrees: f64, holds: f64, wide: f64| {
        let mut p = super::run::turned_bar(vec![to("t", degrees), facing("f", 2.0)]);
        p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.far_chuck_diameter) = (Some(4.0), Some(wide));
        in_second(p, holds)
    };
    let why = |p: &Project| {
        let why = build(p, "f", Part::Pocket).unwrap_err();
        let t = timeline(p).unwrap();
        assert!(t.steps[1].errors == why && t.files[0].built.is_none());
        let [why] = why.try_into().unwrap();
        why
    };
    for degrees in [30.0, 101.5, 210.0, 337.5] {
        for holds in [12.0, 0.7] {
            let p = faced(degrees, holds, 4.0);
            assert_eq!(why(&p), cuts_it(&p, holds), "{degrees}");
        }
    }
    let p = faced(30.0, 0.0, 30.0);
    assert_eq!(why(&p), format!("{} passes 0.9 mm from the second chuck's jaws, and 2 mm are kept off them.", name(&p)));
    assert_eq!(why(&faced(30.0, 0.0, 32.0)), format!("{} would hit the second chuck's jaws: 2 mm are kept off them.", name(&p)));
    let file = || build(&faced(30.0, 0.0, 27.88), "f", Part::Pocket).unwrap().gcode;
    assert_eq!(file(), file());
}
