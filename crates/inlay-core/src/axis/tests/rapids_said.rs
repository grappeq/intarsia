//! A rapid below the bar's own surface where the jaws hold it is refused in
//! words, in a step's file and in the joined one, though no kind of step
//! makes one. The bars are 80 deep and 60 thick, and round, 92 across, on a
//! chuck 4 across, so that the chuck itself is not in the way. Of each 10 mm
//! are in the jaws.

use super::in_the_jaws_shank::{may_reach, would_reach};
use super::no_walls::no_walls;
use super::places::{from_x, moves, name};
use super::rapids::broken;
use super::round::round_bar;
use super::was::from_the_tips;
use super::*;
use crate::build::{build, join_at, Part};
use crate::toolpath::{Move, ProgramTool, P3};
use crate::tools::{Tool, ToolKind};

fn wide(shape: BarShape, steps: Vec<Step>) -> Project {
    let (deep, thick) = if shape == BarShape::Round { (92.0, 92.0) } else { (80.0, 60.0) };
    let outer = from_x(20.0).into_iter().map(|[x, y]| [x, y + deep / 2.0 - 8.0]).collect();
    let mut p = round_bar(deep, vec![outer], steps);
    p.base.held = Held::Axis(Bar { shape, ..Bar::default() });
    p.base.thickness = thick;
    p.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    super::was::holding(p, 10.0)
}

/// What is said of the moves `through`, told from the end of the bar in the chuck,
/// all rapids, of the first tool.
fn said(p: &Project, through: &[P3]) -> Vec<String> {
    let [deep, thick] = [p.design.as_ref().unwrap().height, p.base.thickness];
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    Places::of(p, [60.0, deep, thick]).unwrap().unwrap().too_near(&moves(&from_the_tips(through, 10.0), true), &tools)
}

fn reaches_in(p: &Project) -> String {
    format!("{} would reach into the bar that the chuck's jaws hold.", name(p))
}

/// Straight down, across and aslant: into it, and no lower than its surface.
/// The end mill is 3.175 across: at 12 along the bar it is clear of the jaws'
/// stretch by 0.41.
#[test]
fn a_rapid_below_the_held_bars_surface_is_refused() {
    let _open = no_walls();
    let p = wide(BarShape::Rectangular, vec![pocket("cut", 0, 2.0)]);
    let (y, up) = (40.0, 30.0);
    for (to, reaches) in [([5.0, y, -0.01], true), ([5.0, y, 0.0], false), ([5.0, y, 1.0], false), ([11.0, y, -2.0], true), ([12.0, y, -2.0], false)] {
        let want = if reaches { vec![reaches_in(&p)] } else { Vec::new() };
        assert_eq!(said(&p, &[[to[0], y, up], to]), want, "{to:?}");
        assert_eq!(said(&p, &[to, [to[0], y, up]]), want, "{to:?}");
        assert_eq!(said(&p, &[[30.0, y - 9.0, up], to, [30.0, y + 7.0, up]]), want, "{to:?}");
    }
    // Over the edge of the bar and off the side of it.
    assert_eq!(said(&p, &[[5.0, 81.0, up], [5.0, 81.0, -2.0]]), [reaches_in(&p)]);
    assert_eq!(said(&p, &[[5.0, 82.0, up], [5.0, 82.0, -2.0]]), Vec::<String>::new());
    // Low across the whole stretch, both ends clear of it.
    assert_eq!(said(&p, &[[20.0, 50.0, -1.0], [-8.0, 50.0, -1.0]]), [reaches_in(&p)]);
}

/// On the round bar 37 off the middle the surface is 18.67 below the crown.
#[test]
fn a_rapid_beside_a_round_bars_crown_is_asked_of_the_bar_itself() {
    let _open = no_walls();
    let p = wide(BarShape::Round, vec![pocket("cut", 0, 2.0)]);
    let at = |deep: f64| said(&p, &[[5.0, 9.0 - 3.175 / 2.0, 30.0], [5.0, 9.0 - 3.175 / 2.0, -deep]]);
    assert_eq!((at(18.6), at(18.8)), (Vec::new(), vec![reaches_in(&p)]));
}

/// At 30 degrees the wide bar is highest at its corner, 40 sin 30 + 30 cos 30
/// over the axis, 40 cos 30 - 30 sin 30 = 19.64 behind it: there at the top of
/// the box round it, and well below that before the axis.
#[test]
fn a_rapid_over_a_bar_at_a_slant_is_asked_of_the_bar_as_it_stands() {
    let _open = no_walls();
    let p = wide(BarShape::Rectangular, vec![to("t", 30.0), pocket("cut", 0, 2.0)]);
    let lying = crate::turn::lyings(&p)[1];
    let [_, across, _] = lying.size_in(&p);
    let places = Places::lying(&p, lying).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let at = |off: f64, deep: f64| places.too_near(&moves(&from_the_tips(&[[5.0, across / 2.0 + off, 30.0], [5.0, across / 2.0 + off, -deep]], 10.0), true), &tools);
    assert_eq!(at(19.64, 0.1), [reaches_in(&p)]);
    // With its middle 10 before the axis the bit reaches in to 8.41 before it,
    // where the face first up is (30 - 8.41 sin 30) / cos 30 over the axis.
    let c = 0.75f64.sqrt();
    let top = (30.0 + (3.175 / 2.0 - 10.0) * 0.5) / c;
    let below = 20.0 + 30.0 * c - top;
    assert_eq!((at(-10.0, below - 0.05), at(-10.0, below + 0.05)), (Vec::new(), vec![reaches_in(&p)]));
}

/// The shank and the neck on a rapid are said in the words of a cut; where the
/// edges reach in as well the tool is named.
#[test]
fn a_shank_or_a_neck_on_a_rapid_is_refused_in_the_words_it_has() {
    let _open = no_walls();
    let mut p = wide(BarShape::Rectangular, vec![pocket("cut", 0, 2.0)]);
    let tool = &mut p.tools[0];
    (tool.diameter, tool.shank_diameter, tool.flute_length, tool.shoulder_length) = (1.0, 6.0, None, Some(3.0));
    let down = |p: &Project, x: f64, deep: f64| said(p, &[[x, 40.0, 30.0], [x, 40.0, -deep]]);
    assert_eq!((down(&p, 12.0, 2.99), down(&p, 12.0, 3.01)), (Vec::new(), vec![would_reach(&p)]));
    assert_eq!(down(&p, 13.1, 9.0), Vec::<String>::new());
    assert_eq!(down(&p, 5.0, 9.0), [reaches_in(&p)]);
    p.tools[0].shoulder_length = None;
    assert_eq!(down(&p, 12.0, 0.1), [may_reach(&p)]);
    let mut p = wide(BarShape::Rectangular, vec![pocket("cut", 0, 2.0)]);
    p.tools[0].neck_diameter = Some(5.0);
    assert_eq!(down(&p, 12.0, 1.0), [format!("The neck of {} would reach into the bar that the chuck's jaws hold.", name(&p))]);
    // A V-bit's edges are as wide as they are at the top of the bar.
    let mut p = wide(BarShape::Rectangular, vec![pocket("cut", 0, 2.0)]);
    p.tools[0] = Tool { tip_angle: Some(90.0), shank_diameter: 6.0, ..Tool::new("V", ToolKind::VBit, 6.0) };
    assert_eq!((down(&p, 12.0, 1.9), down(&p, 12.0, 2.1)), (Vec::new(), vec![reaches_in(&p)]));
}

/// A cut there is said before a rapid that comes to it, as it was.
#[test]
fn a_cut_in_the_jaws_is_still_said_as_a_cut() {
    let _open = no_walls();
    let p = wide(BarShape::Rectangular, vec![pocket("cut", 0, 2.0)]);
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let mut there = moves(&from_the_tips(&[[5.0, 40.0, 30.0], [5.0, 40.0, -1.0]], 10.0), true);
    there.extend(moves(&from_the_tips(&[[5.0, 40.0, -1.0], [6.0, 40.0, -1.0]], 10.0), false));
    let places = Places::of(&p, [60.0, 80.0, 60.0]).unwrap().unwrap();
    assert_eq!(places.too_near(&there, &tools), [format!("{} would cut the bar that the chuck's jaws hold, and no step may cut there.", name(&p))]);
}

/// A joined file one of whose parts has such a rapid is not given, and says
/// which: what the check is asked of is the file's own text. A rapid across
/// over the jaws at the height of travel, put in the same way, is where the wall
/// is left out. Each goes back to beside the free stretch, as every file does.
#[test]
fn a_joined_file_with_such_a_rapid_is_refused_by_the_step() {
    let _open = no_walls();
    let p = wide(BarShape::Rectangular, vec![pocket("first", 0, 2.0), to("t", 180.0), pocket("cut", 0, 3.0)]);
    let whole = ["first", "cut"].map(|id| build(&p, id, Part::Pocket).unwrap());
    let joined = |low: f64| {
        let mut parts = whole.clone();
        let travel = parts[1].program.safe_z;
        let moves = &mut parts[1].program.moves;
        let last = moves.iter().rposition(|m| matches!(m, Move::SpindleOff)).unwrap();
        let there = |z: f64| Move::Rapid { to: [-6.0, 41.0, z] };
        moves.splice(last..last, [there(travel), there(low), there(travel), Move::Rapid { to: [30.0, 41.0, travel] }]);
        let parts: Vec<_> = ["first", "cut"].into_iter().zip(&parts).collect();
        join_at(&p, &parts, &[0, 2], 0, "stock")
    };
    assert_eq!(joined(-0.5).unwrap_err(), [format!("cut: {}", reaches_in(&p))]);
    // Down to over the bar it is not in it; the rule of `rapids` finds it.
    let over = joined(1.0).unwrap().built;
    let why = broken(&p, &over, false).unwrap_err();
    assert!(why.starts_with("down to where nothing is cut"), "{why}");
    let up = joined(crate::axis::InFile::of(&p).unwrap().unwrap().travel(5.0) - 30.0).unwrap().built;
    broken(&p, &up, false).unwrap();
}
