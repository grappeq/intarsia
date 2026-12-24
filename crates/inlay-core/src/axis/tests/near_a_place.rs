//! Moves near the chuck and the tailstock that no straight cut makes: a
//! curve that comes near in its middle, and the way from one side of a joined
//! file to the next. On `run`'s bar, as in `places`.

use super::holder::{bit, one};
use super::no_walls::no_walls;
use super::places::{is_built, name, places_at, pocketed, refused, HELD};
use super::run::{turned_bar, BACK, DRAWN};
use super::*;
use crate::build::{build, join_at, Built, Part};
use crate::gcode::interpret_on_axis;
use crate::toolpath::Move;

/// A curve of the file, G2 or G3, round X 30, 15 in radius, from 60 degrees
/// off the way to the chuck to 60 the other side: its ends are at X 22.5 and
/// its middle at 15, where the tool, 1.5875 in radius, is 1.41 from jaws that
/// end at 12. Round X 31 it is 2.41 off.
#[test]
fn a_curve_that_comes_near_in_its_middle_is_too_near() {
    let _open = no_walls();
    let (places, tools, high) = places_at(0.0);
    let up = 15.0 * 60f64.to_radians().sin();
    for (code, from, to) in [("G3", up, -up), ("G2", -up, up)] {
        let near = |x: f64| {
            let text = format!(
                "G90\nG21\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T1\nM3 S12000\nG0 X{:.3}\nG0 Y{from:.3}\nG0 Z60\nG1 Z5 F300\n{code} X{:.3} Y{to:.3} I7.5 J{:.3} F600\nM5\nM30\n",
                x - 7.5, x - 7.5, -from
            );
            let read = interpret_on_axis(&text, [0.0, 22.015, -high / 2.0], 60.0).unwrap();
            assert!(read.segments.len() > 10, "{text}");
            places.too_near(&read.segments, &tools)
        };
        assert_eq!(near(30.0), [format!("\"{}\" passes 1.4 mm from the chuck's jaws, and 2 mm are kept off them.", tools[0].tool.name)], "{code}");
        assert!(near(31.0).is_empty(), "{code}");
    }
}

/// The same through a build: a pocket with a round end towards the chuck,
/// 17 in radius round X 30 and so 1 from the jaws at its furthest.
#[test]
fn a_pocket_with_a_round_end_near_the_chuck_is_held_by_the_middle_of_the_curve() {
    let _open = no_walls();
    let at = |x: f64| {
        let arc = (0..=48).map(|k| (120.0 + 2.5 * f64::from(k)).to_radians());
        let outer = arc.map(|a| [x + 17.0 * a.cos(), 22.0 + 17.0 * a.sin()]).collect();
        pocketed(0.0, DRAWN, outer, false)
    };
    let p = at(30.0);
    let [why] = refused(&p).try_into().unwrap();
    assert!(why == format!("{} passes 1 mm from the chuck's jaws, and 2 mm are kept off them.", name(&p)), "{why}");
    is_built(&at(31.1));
    // It is a curve in the file, and one that ends out of reach.
    let gcode = build(&at(31.1), "cut", Part::Pocket).unwrap().gcode;
    let word = |line: &str, of: char| line.split_whitespace().find_map(|w| w.strip_prefix(of)?.parse::<f64>().ok());
    let mut x = 0.0;
    let passes = gcode.lines().filter(|line| {
        let from = x;
        x = word(line, 'X').unwrap_or(x);
        (line.starts_with("G2 ") || line.starts_with("G3 ")) && from.min(x) + HELD - 44.0 > HELD + 2.0 + 1.5875 + 1.0
    });
    assert!(passes.count() > 0, "{gcode}");
}

/// The way from one side to the next is held as every move is. A built part
/// goes there at the height of travel, where the housing is over everything:
/// here the second side comes down beside the tailstock on its way to its
/// pocket, as no step does, and that alone asks what the file says.
///
/// At 90 the bar is 44.03 high: the tip at -10 is 12.015 over the axis, 5 mm
/// from the tailstock, and the housing, 10 in radius and 2 over the collet,
/// must be 37 over it: 22.985. Read as of the side at 0, 16.02 high, it would
/// be 36.99.
#[test]
fn only_a_move_between_two_sides_asks_for_the_housing_to_be_over_the_tailstock() {
    let mut p = turned_bar(vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 4.0)]);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), tailstock: true, ..Bar::default() });
    // Its middle, 13 mm and more from either end, out of the housing's reach.
    for region in &mut p.design.as_mut().unwrap().regions {
        region.outer = vec![[22.0, 3.0], [36.0, 4.5], [34.0, 12.0], [23.0, 13.0]];
    }
    let p = bit(p, 60.0, 120.0);
    let own = ["top", "back"].map(|id| build(&p, id, Part::Pocket).unwrap());
    for one_side in &own {
        assert_eq!(one(&one_side.stick_out), (Some(0.0), Some(50.0), true));
    }
    let file = |back: &Built| {
        let joined = || join_at(&p, &[("top", &own[0]), ("back", back)], &[0, 2], 0, "stock").unwrap().built;
        assert_eq!(joined().gcode, joined().gcode);
        joined()
    };
    assert_eq!(one(&file(&own[1]).stick_out), (Some(0.0), Some(50.0), true));

    let mut low = own[1].clone();
    let there = low.program.moves.iter().position(|m| matches!(m, Move::RapidXy { .. })).unwrap() + 1;
    let x = 60.04 - 5.0 - 1.5875;
    let up = own[1].program.safe_z;
    let detour = [[x, 8.01, up], [x, 8.01, -10.0], [x, 8.01, up]].map(|to| Move::Rapid { to });
    low.program.moves.splice(there..there, detour);
    let joined = file(&low);
    assert_eq!(one(&joined.stick_out), (Some(22.99), Some(50.0), true));
    // The bit too short for it, the file is refused, and neither side alone.
    let mut short = p.clone();
    short.tools[0].length = Some(32.0);
    let own = ["top", "back"].map(|id| build(&short, id, Part::Pocket).unwrap());
    (low.program.tools, low.machine) = (own[1].program.tools.clone(), own[1].machine.clone());
    let why = join_at(&short, &[("top", &own[0]), ("back", &low)], &[0, 2], 0, "stock").unwrap_err();
    assert_eq!(why, [format!("The housing over {} would pass nearer than the 2 mm kept off the tailstock: the bit must stick out at least 23 mm, but it is 32 mm long and the collet grips at least 10 mm.", name(&short))]);
}
