//! The height a file travels at, and the moves at it over the bar to the back,
//! with the jaws stepped. The
//! bar here travels at 28.427 over the axis. What holds it does not raise that:
//! a rapid ends where a cut begins or ended, so that beside the jaws the cut
//! under it asks for more, and it is the bit that must stick out.

use super::crossings::crossed_at;
use super::holder::one;
use super::jaws_scene::{beside, corner, tip, End, GRIPPED};
use super::places::{name, refused, SIDES};
use super::run::UP;
use super::*;
use crate::build::{build, Built, Part};
use crate::gcode::Segment;
use crate::stick_out::OnAxis;
use crate::toolpath::ProgramTool;
use crate::turn::tests::edges::SIZE;

/// The lines of a file that are no comment: how far the bit sticks out is one.
fn moves(built: &Built) -> Vec<&str> {
    built.gcode.lines().filter(|line| !line.starts_with('(')).collect()
}

/// The moves are the ones made with no jaw typed, at the same heights, and the
/// rapids alone never ask for more than the whole file does, but ask.
#[test]
fn the_jaws_change_no_move_and_the_rapids_ask_no_more_than_the_cuts() {
    for end in End::BOTH {
        for side in SIDES {
            for off in [5.0, 16.9, 23.9, 31.9] {
                let p = beside(end, side, off, 80.0, HeldOn::Tip);
                let built = build(&p, "cut", Part::Pocket).unwrap();
                let mut bare = p.clone();
                let axis = bare.machine.axis.as_mut().unwrap();
                (axis.jaws, axis.chuck_diameter, axis.far_chuck_diameter) = (Some(SaidJaws::None), Some(4.0), Some(4.0));
                assert_eq!(moves(&built), moves(&build(&bare, "cut", Part::Pocket).unwrap()));

                let places = Places::lying(&p, crate::turn::lyings(&p)[1]).unwrap().unwrap();
                let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
                let asked = |segments: Vec<&Segment>| {
                    segments.into_iter().filter_map(|s| places.housing_over[end as usize].unwrap().least_out(places.keep, s.from, s.to, 0.0)).fold(0.0, f64::max)
                };
                let all = &built.interpreted.segments;
                let (rapids, cuts) = (asked(all.iter().filter(|s| s.rapid).collect()), asked(all.iter().filter(|s| !s.rapid).collect()));
                assert!(rapids > 0.0 && rapids <= cuts + 1e-9, "{end:?} {side:?} {off}: {rapids} {cuts}");
                let mut on_axis = OnAxis::of(&places);
                on_axis.keep_off(&places, all, &tools, &p.machine).unwrap();
                assert!((one(&built.stick_out).0.unwrap() - cuts).abs() < 0.01 + 1e-9);
            }
        }
    }
}

/// The bit is to stick out what the housing needs over the jaws, and no more
/// than leaves it room to be lifted to 28.427 with Z fully up: a machine a
/// tenth too low for both gives no file.
#[test]
fn past_the_top_of_z_there_is_no_file() {
    for end in End::BOTH {
        for (side, off, past) in [(SIDES[0], end.reach() + 1.9, 6.0), (SIDES[3], end.reach() - 13.1, 22.0)] {
            let least = corner(GRIPPED, past) - tip(side.0);
            let at = |top: f64| {
                let mut p = beside(end, side, off, 80.0, HeldOn::Tip);
                p.machine.axis.as_mut().unwrap().axis_below_top = Some(top);
                p
            };
            let just = 28.427 + least;
            build(&at(just + 0.02), "cut", Part::Pocket).unwrap();
            let p = at(just - 0.1);
            let [why] = refused(&p).try_into().unwrap();
            assert!(why.starts_with(&format!("The housing over {} would pass nearer than the 2 mm kept off {}: the bit must stick out at least ", name(&p), end.words())), "{why}");
            assert!(why.contains(" for the Carvera Air to lift it 28.43 mm over the 4th axis"), "{why}");
        }
    }
}

/// On the way over the bar to the back the housing is held to each stretch by
/// its side that faces the chuck, and to the chuck's body behind: how far the
/// bit must stick out for it, and no file where the machine cannot lift it so.
#[test]
fn over_the_bar_to_the_back_the_housing_is_asked_stretch_by_stretch() {
    for end in End::BOTH {
        let p = beside(end, SIDES[0], 20.0, 80.0, HeldOn::Tip);
        let near = |off: f64, top: f64, body: f64| {
            let mut p = p.clone();
            p.machine.holder_height = Some(1.0);
            let axis = p.machine.axis.as_mut().unwrap();
            (axis.axis_below_top, axis.chuck_diameter, axis.far_chuck_diameter) = (Some(top), Some(body), Some(body));
            crossed_at(&p, SIZE, if end == End::First { off } else { SIZE[0] - off }, UP)
        };
        // The housing 1 over the collet is to be 2 over the circle.
        for (from, radius, body) in [(0.0, corner(GRIPPED, 6.0), 50.0), (8.0, corner(GRIPPED, 13.0), 50.0), (15.0, corner(GRIPPED, 22.0), 50.0), (20.0, 60.0, 120.0)] {
            let off = end.reach() + 2.0 - from;
            let [why] = near(off - 0.1, radius + 0.9, body).unwrap_err().try_into().unwrap();
            let line = format!("The housing over {} would pass nearer than the 2 mm kept off {}: the bit must stick out at least ", name(&p), end.words());
            assert!(why.starts_with(&line), "{end:?} {from}: {why}");
            let least = near(off - 0.1, radius + 1.02, body).unwrap().0.unwrap();
            assert!((least - (radius + 1.0 - UP)).abs() < 0.011, "{end:?} {from}: {least}");
            assert!(near(off, radius + 0.9, body).unwrap().0.unwrap() < least - 0.5, "{end:?} {from}");
        }
    }
}
