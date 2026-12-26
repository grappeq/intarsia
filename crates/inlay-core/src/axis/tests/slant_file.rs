//! A file cut at a slant, built by itself, with no list taken through: where it is measured from, how high the
//! tool travels, and how near the chuck's stretch of the bar it comes. The
//! bar is 60.04 long, 44.03 deep and 16.02 thick, not square in section.

use super::no_walls::no_walls;
use super::run::{turned_bar, DRAWN};
use super::slant::facing;
use super::*;
use crate::build::{build, build_lying, join_at, Built, Part};
use crate::gcode::{interpret_on_axis, Segment};
use crate::parts::Parts;
use crate::project::Setup;
use crate::toolpath::ProgramTool;
use crate::turn::{as_it_lies, lyings, FileSide, Lying};

const DEEP: f64 = 44.03;
const THICK: f64 = 16.02;
const SAFE: f64 = 3.0;

/// Pocketed at 0 and faced whole at `degrees`, on a small chuck that holds
/// none of the bar.
fn faced(degrees: f64) -> Project {
    let mut p = turned_bar(vec![pocket("top", DRAWN, 4.0), to("t", degrees), facing("f", 1.0)]);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    for step in &mut p.steps {
        step.setup = Some(Setup { safe_height: SAFE, ..Setup::default() });
    }
    p
}

/// Step 2 built at its slant.
fn at_the_slant(p: &Project) -> Built {
    let (lying, side) = (as_it_lies(p, 2), FileSide::of(p, 2));
    build_lying(&lying, "f", Part::Pocket, None, None, &Parts::none(), &side, None).map(|(built, _)| built).unwrap()
}

/// The Z the tool travels at as the file turns the bar to `a`: where it is, by
/// a rapid, or of a turn made at the back where it comes down to first.
pub(super) fn turned_at(gcode: &str, a: &str) -> f64 {
    let lines: Vec<&str> = gcode.lines().filter(|line| !line.starts_with('(')).collect();
    let at = lines.iter().position(|line| *line == format!("G0 A{a}")).unwrap_or_else(|| panic!("{gcode}"));
    let z = |line: &&str| Some((line.starts_with("G0 ") || line.starts_with("G53 G0 "), line.split(' ').find_map(|word| word.strip_prefix('Z'))?.parse().unwrap()));
    let at_the_back = lines[at - 2].starts_with("M6 ");
    let (rapid, z) = if at_the_back { lines[at..].iter().find_map(z) } else { lines[..at].iter().rev().find_map(z) }.unwrap();
    assert!(rapid, "{gcode}");
    z
}

/// The height of travel is over the circle the bar sweeps, half its
/// diagonal, and not over the box it is seen in at the slant.
#[test]
fn the_tool_travels_over_the_circle_swept_at_a_slant_too() {
    let p = faced(30.0);
    let over = ((DEEP.hypot(THICK) / 2.0 + SAFE) * 1000.0).ceil() / 1000.0;
    for lying in [&p, &*as_it_lies(&p, 0), &*as_it_lies(&p, 2)] {
        assert_eq!(InFile::of(lying).unwrap().unwrap().travel(SAFE), over);
    }
    let [_, wide, high] = lyings(&p)[2].size_in(&p);
    assert!(wide.hypot(high) / 2.0 + SAFE > over + 1.0, "the box tells nothing apart");
    assert_eq!(turned_at(&at_the_slant(&p).gcode, "30.000"), over);
    assert_eq!(turned_at(&build(&p, "top", Part::Pocket).unwrap().gcode, "0.000"), over);
}

/// The facing goes 1 mm below the ridge, the highest the bar reaches at 30
/// degrees, over all the bar is wide there: counted from the axis. Alone and
/// joined to the step at 0, and the same file twice.
#[test]
fn a_file_at_a_slant_is_measured_from_the_axis() {
    let p = faced(30.0);
    let (s, c) = (0.5, 3f64.sqrt() / 2.0);
    let (wide, high) = (DEEP * c + THICK * s, DEEP * s + THICK * c);
    let (top, face) = (build(&p, "top", Part::Pocket).unwrap(), at_the_slant(&p));
    assert_eq!(face.gcode, at_the_slant(&p).gcode);
    let joined = join_at(&p, &[("top", &top), ("f", &face)], &[0, 2], 0, "stock").unwrap();
    assert_eq!(joined.built.gcode, join_at(&p, &[("top", &top), ("f", &face)], &[0, 2], 0, "stock").unwrap().built.gcode);
    assert_eq!(turned_at(&joined.built.gcode, "30.000"), turned_at(&joined.built.gcode, "0.000"));
    assert!(joined.built.gcode.contains("(Side 2: the bar at 30 degrees)"), "{}", joined.built.gcode);
    for (gcode, from) in [(&face.gcode, 0), (&joined.built.gcode, joined.starts[1])] {
        let read = interpret_on_axis(gcode, [0.0; 3], super::back_first::height_of(gcode)).unwrap();
        let cut: Vec<&Segment> = read.segments.iter().filter(|m| m.line >= from && !m.rapid).collect();
        let least = |k: usize| cut.iter().flat_map(|m| [m.from[k], m.to[k]]).fold(f64::INFINITY, f64::min);
        let most = |k: usize| cut.iter().flat_map(|m| [m.from[k], m.to[k]]).fold(f64::NEG_INFINITY, f64::max);
        assert!((least(2) - (high / 2.0 - 1.0)).abs() < 2e-3, "{} against {}", least(2), high / 2.0 - 1.0);
        assert!((least(1) + wide / 2.0).abs() < 2e-3 && (most(1) - wide / 2.0).abs() < 2e-3, "{} {}", least(1), most(1));
    }
    // At another slant as high and as wide, the other way round.
    let other = at_the_slant(&faced(330.0)).gcode;
    assert!(other.contains("G0 A330.000") && !other.contains("G0 A30.000"));
}

/// The bar's height over the axis at `u` across, turned by `degrees`: the
/// section drawn as its four corners.
fn drawn(degrees: f64, from: f64, to: f64) -> f64 {
    let (s, c) = degrees.to_radians().sin_cos();
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(y, z)| {
        let (y, z) = (y * DEEP / 2.0, z * THICK / 2.0);
        [y * c - z * s, y * s + z * c]
    });
    let mut most = f64::NEG_INFINITY;
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        for n in 0..=20_000 {
            let t = f64::from(n) / 20_000.0;
            let [u, v] = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            if u >= from && u <= to {
                most = most.max(v);
            }
        }
    }
    most
}

/// The stretch in the jaws is not cut where the bar's own surface is, and not
/// where only the box round it is: a bit a tenth over the roof cuts nothing,
/// one a tenth under it does. At slants either way, whose ridge stands on
/// either side of the middle. Asked behind the wall, which refuses both.
#[test]
fn what_the_jaws_hold_is_the_bar_and_not_the_box_round_it() {
    let _open = no_walls();
    let mut p = turned_bar(Vec::new());
    p.base.held = Held::Axis(Bar { in_chuck: Some(15.0), ..Bar::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    let mut tool = p.tools[0].clone();
    tool.shank_diameter = tool.diameter;
    let r = tool.diameter / 2.0;
    let tools = [ProgramTool { number: 1, tool }];
    let (mut asked, mut in_the_box) = (0, 0);
    for degrees in [30.0, 330.0, 112.5, 200.0] {
        let lying = Lying::at(Angle::of(degrees).unwrap());
        let [_, wide, high] = lying.size_in(&p);
        let places = Places::lying(&p, lying).unwrap().unwrap();
        let cuts = |u: f64, over: f64| {
            let at = |x: f64| [x, u + wide / 2.0, over - high / 2.0];
            let moves = [Segment { from: at(8.0), to: at(9.0), rapid: false, feed: 600.0, tool: 1, rpm: 12000, line: 1, turns: None }];
            !places.too_near(&moves, &tools).is_empty()
        };
        for k in -20..=20 {
            let u = f64::from(k) / 20.0 * wide / 2.0;
            let roof = drawn(degrees, u - r, u + r);
            // Clear of the small chuck.
            if roof < 3.0 {
                continue;
            }
            assert!(!cuts(u, roof + 0.1), "{degrees} {u}");
            assert!(cuts(u, roof - 0.1), "{degrees} {u}");
            asked += 1;
            in_the_box += usize::from(roof + 0.1 < high / 2.0 - 1.0);
        }
    }
    assert!(asked > 60 && in_the_box > 30, "{asked} {in_the_box}");
}
