//! A second chuck at the bar's far end: what comes too near its jaws gives no
//! file, in words, and what keeps off them does. On `run`'s bar, 60.04 long,
//! 44.03 deep and 16.02 thick, as in `places`, 10 mm of it in the second
//! chuck: its jaws' tips are at 50.04. No shape is a rectangle.

use super::no_walls::no_walls;
use super::places::{as_it_lies, from_x, is_built, moves, name, pocketed, pocketed_from_the_tips, refused, up_to_x, HELD, SIDES};
use super::run::{all_round, turned_bar, BACK, DRAWN, UNDER, UP};
use super::wall::lying_at;
use super::was::shorten;
use super::words::whole;
use super::*;
use crate::build::{build, join_at, Part};
use crate::project::Setup;
use crate::timeline::timeline;
use crate::toolpath::ProgramTool;
use crate::turn::refusals;
use crate::turn::tests::contour;
use crate::turn::tests::edges::SIZE;

/// How much of the bar the second chuck holds here, and where its jaws' tips
/// lie along it.
pub(super) const FAR: f64 = 10.0;
pub(super) const TIPS: f64 = SIZE[0] - FAR;

/// `p` with `holds` more of the bar's far end in a second chuck, which sweeps as much
/// as the first where the test says nothing of it.
pub(super) fn in_second(mut p: Project, holds: f64) -> Project {
    let axis = p.machine.axis.as_mut().unwrap();
    axis.far_end = Some(FarEnd::Chuck);
    axis.far_chuck_diameter = axis.far_chuck_diameter.or(axis.chuck_diameter);
    p.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Chuck);
    shorten(&mut p, 0.0, holds);
    p.validate().unwrap();
    p
}

/// `p` with none of the bar in either chuck: the drawing is the stretch
/// between their jaws.
pub(super) fn between_the_jaws(p: Project) -> Project {
    in_second(p, 0.0)
}

/// The bar turned to `degrees`, a pocket there that ends at `x`, in two
/// chucks.
fn up_to(degrees: f64, region: u32, x: f64) -> Project {
    in_second(pocketed(degrees, region, up_to_x(x), false), FAR)
}

#[test]
fn a_pocket_into_the_second_chuck_gives_no_file_and_one_clear_of_it_does() {
    let _open = no_walls();
    for (degrees, region) in SIDES {
        let p = |x: f64| up_to(degrees, region, x);
        let tool = name(&p(TIPS));
        assert_eq!(refused(&p(TIPS + 3.0)), [format!("{tool} would hit the second chuck's jaws: 2 mm are kept off them.")], "{degrees}");
        assert_eq!(refused(&p(TIPS - 0.8)), [format!("{tool} passes 0.8 mm from the second chuck's jaws, and 2 mm are kept off them.")], "{degrees}");
        // As near as is kept, and 1 mm outside it.
        is_built(&p(TIPS - 2.0));
        is_built(&p(TIPS - 3.0));
    }
}

/// It reaches outward past the bar's far end with no end of its own.
#[test]
fn a_cut_past_the_bars_far_end_is_in_the_second_chuck() {
    let _open = no_walls();
    for (degrees, region) in SIDES {
        for (begins, holds) in [(1.0, FAR), (25.0, FAR), (1.0, 0.0)] {
            let p = in_second(pocketed(degrees, region, from_x(SIZE[0] + begins), false), holds);
            assert_eq!(refused(&p), [format!("{} would hit the second chuck's jaws: 2 mm are kept off them.", name(&p))], "{degrees} {begins} {holds}");
        }
    }
}

/// One error of each chuck, not one a move, the first chuck's first.
#[test]
fn a_cut_from_one_chuck_to_the_other_says_each_once() {
    let _open = no_walls();
    let across = vec![[HELD - 3.0, 3.0], [TIPS + 1.0, 4.5], [TIPS + 1.0, 12.0], [HELD - 3.0, 13.0]];
    let p = in_second(pocketed(0.0, DRAWN, across, false), FAR);
    let hit = |what: &str| format!("{} would hit {what}: 2 mm are kept off them.", name(&p));
    assert_eq!(refused(&p), [hit("the chuck's jaws"), hit("the second chuck's jaws")]);
}

/// How wide it sweeps, not typed, is what the first does, typed or not; typed
/// it is its own.
#[test]
fn a_sweep_not_typed_is_no_smaller_than_the_first_chucks() {
    let wide = |first: Option<f64>, second: Option<f64>| {
        let mut p = up_to(90.0, BACK, TIPS - 3.0);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.far_chuck_diameter) = (first, second);
        let size = as_it_lies(&p);
        let places = Places::of(&p, size).unwrap().unwrap();
        assert!(places.tailstock.is_none());
        let second = places.second_chuck.unwrap();
        assert!((second.from - (TIPS - HELD)).abs() < 1e-9 && second.to == f64::INFINITY && second.middle == places.chuck.middle);
        (2.0 * places.chuck.radius, 2.0 * second.radius)
    };
    assert_eq!(wide(None, None), (50.0, 50.0));
    assert_eq!(wide(Some(83.0), None), (83.0, 83.0));
    assert_eq!(wide(Some(20.0), None), (20.0, 20.0));
    assert_eq!(wide(Some(83.0), Some(48.5)), (83.0, 48.5));
    assert_eq!(wide(None, Some(64.0)), (50.0, 64.0));
}

/// A move past its jaws' tips goes 10.01 over the axis, 2 over the bar they hold, and
/// passes over a chuck that reaches no higher than 8.
#[test]
fn a_move_over_a_second_chuck_as_wide_as_typed_is_held_to_that() {
    let _open = no_walls();
    let at = |wide: f64| {
        let mut p = up_to(180.0, UNDER, TIPS - 3.0);
        p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(wide);
        let (places, tools, [long, deep, _]) = lying_at(&p, 180.0);
        let over = moves(&[[long + 3.0, deep / 2.0, 60.0], [long + 3.0, deep / 2.0, 2.0], [long + 5.0, deep / 2.0 - 1.0, 2.0]], true);
        (places.too_near(&over, &tools), name(&p))
    };
    assert_eq!(at(16.0).0, Vec::<String>::new());
    let (said, name) = at(17.0);
    assert_eq!(said, [format!("{name} passes 1.5 mm from the second chuck's jaws, and 2 mm are kept off them.")]);
    assert_eq!(at(50.0).0, [format!("{name} would hit the second chuck's jaws: 2 mm are kept off them.")]);
}

/// The tool travels over the bar's circle alone, 23.43, however wide what
/// stands at either end sweeps.
#[test]
fn the_height_of_travel_is_not_raised_by_the_second_chuck() {
    for (first, second) in [(50.0, 50.0), (50.0, 64.0), (50.0, 49.0), (20.0, 30.0), (83.0, 83.0)] {
        let mut p = up_to(90.0, BACK, TIPS - 3.0);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.far_chuck_diameter) = (Some(first), Some(second));
        let file = InFile::of(&p).unwrap().unwrap();
        assert_eq!(file.travel(5.0), UP);
        let gcode = build(&p, "cut", Part::Pocket).unwrap().gcode;
        assert!(gcode.contains(&format!("\nG0 Z{UP:.3}\n")), "{gcode}");
    }
    // The bar's far end free, no height is over a chuck that stands who knows
    // where: no step is cut.
    let mut p = up_to(90.0, BACK, TIPS - 3.0);
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
    p.base.held.bar_mut().unwrap().far_end = None;
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [NOT_IN_SECOND_CHUCK]);
}

/// No tool goes over it after a change of tool: a height of travel far under
/// what it sweeps is no fault.
#[test]
fn a_low_safe_height_is_given_beside_a_wide_second_chuck() {
    let at = |safe_height: f64| {
        let mut p = in_second(pocketed(90.0, BACK, from_x(30.0), false), FAR);
        p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
        p.steps[1].setup = Some(Setup { safe_height, ..Setup::default() });
        p
    };
    is_built(&at(1.0));
    is_built(&at(2.0));
}

/// A rapid is held as a cut is: its top is 25 over the axis, and the axis half
/// the bar's height under the bar's top.
#[test]
fn a_rapid_low_over_the_second_chuck_is_too_near() {
    let _open = no_walls();
    for degrees in [0.0, 90.0, 180.0, 270.0] {
        let p = in_second(pocketed(degrees, DRAWN, from_x(25.0), false), FAR);
        let size = as_it_lies(&p);
        let places = Places::of(&p, size).unwrap().unwrap();
        let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
        // Past the jaws' tips and over the bar they hold.
        let over = |over: f64| {
            let (y, z) = (size[1] / 2.0, over - size[2] / 2.0);
            places.too_near(&moves(&[[70.0, y, 60.0], [70.0, y, z], [69.0, y + 1.0, z]], true), &tools)
        };
        assert_eq!(over(26.5), [format!("{} passes 1.5 mm from the second chuck's jaws, and 2 mm are kept off them.", name(&p))], "{degrees}");
        assert_eq!(over(24.0), [format!("{} would hit the second chuck's jaws: 2 mm are kept off them.", name(&p))], "{degrees}");
        assert!(over(27.0).is_empty(), "{degrees}");
    }
}

/// What hits it is refused at any clearance, down to far less than a file is
/// written to, and what just keeps off is built.
#[test]
fn a_cut_into_the_second_chuck_is_refused_at_any_clearance() {
    let _open = no_walls();
    for clearance in [2.0, 0.002, 0.001, 0.0005, 1e-4, 1e-6] {
        let at = |x: f64| {
            let mut p = up_to(0.0, DRAWN, x);
            p.machine.axis.as_mut().unwrap().clearance = Some(clearance);
            p
        };
        for p in [at(TIPS + 0.01), {
            // A contour round the outside goes 3.175 past the shape's end.
            let mut p = at(TIPS);
            p.steps[1] = contour("cut", DRAWN, Vec::new());
            p
        }] {
            let [why] = refused(&p).try_into().unwrap();
            assert!(why.starts_with(&format!("{} would hit the second chuck's jaws: ", name(&p))), "{clearance}: {why}");
        }
        if clearance < 0.01 {
            is_built(&at(TIPS - 0.01));
        }
    }
}

/// None of the bar in either chuck, the drawing being what is between their
/// jaws: a cut keeps 2 off both ends of it at every side, and the first X of
/// the drawing is where the first chuck's jaws' face stands.
#[test]
fn a_bar_said_to_be_only_what_is_between_the_jaws_is_cut_clear_of_both() {
    for (degrees, region) in SIDES {
        let at = |from: f64, to: f64| {
            let outer = vec![[from, 3.0], [to, 3.0], [to, 12.0], [from + 1.0, 13.0], [from, 11.0]];
            between_the_jaws(pocketed_from_the_tips(degrees, region, outer, false))
        };
        let p = at(2.0, SIZE[0] - 2.0);
        is_built(&p);
        // In the file the drawing begins at the jaws' face, 44 from X0.
        let gcode = build(&p, "cut", Part::Pocket).unwrap().gcode;
        let xs: Vec<f64> = gcode.lines().filter(|l| l.starts_with("G1")).flat_map(|l| l.split(' ')).filter_map(|w| w.strip_prefix('X')?.parse().ok()).collect();
        let (low, high) = xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
        let r = p.tools[0].diameter / 2.0;
        assert!((low - (46.0 + r)).abs() < 0.01 && (high - (44.0 + SIZE[0] - 2.0 - r)).abs() < 0.01, "{degrees}: {low} {high}");
        assert!(gcode.contains("(Bar: rectangular, 60.04 mm between the jaws, 44.03 wide, 16.02 thick)"), "{gcode}");

        // Nearer is said by what stands behind the walls.
        let _open = no_walls();
        let near = |what: &str| format!("{} passes 0.8 mm from {what}, and 2 mm are kept off them.", name(&p));
        assert_eq!(refused(&at(0.8, 40.0)), [near("the chuck's jaws")]);
        assert_eq!(refused(&at(20.0, SIZE[0] - 0.8)), [near("the second chuck's jaws")]);
        assert_eq!(refused(&at(0.8, SIZE[0] - 0.8)), [near("the chuck's jaws"), near("the second chuck's jaws")]);
        let hit = |what: &str| format!("{} would hit {what}: 2 mm are kept off them.", name(&p));
        assert_eq!(refused(&at(-1.0, SIZE[0] + 1.0)), [hit("the chuck's jaws"), hit("the second chuck's jaws")]);
    }
}

/// The one file of a list cut from every side, between two chucks, is given,
/// the same twice; each part of it is held against the second chuck, and says
/// which step it is.
#[test]
fn a_joined_file_is_held_off_the_second_chuck_part_by_part() {
    let p = between_the_jaws(turned_bar(all_round()));
    assert_eq!(whole(&p).gcode, whole(&p).gcode);
    let ids = ["top", "back", "under", "front"];
    let built: Vec<_> = ids.map(|id| build(&p, id, Part::Pocket).unwrap()).into();
    let parts: Vec<_> = ids.into_iter().zip(&built).collect();
    let join = |holds: f64| join_at(&in_second(p.clone(), holds), &parts, &[0, 2, 4, 6], 0, "stock");
    join(0.0).unwrap();
    let _open = no_walls();
    // The round shape cut from under ends at 49 along the bar.
    let why = join(10.0).unwrap_err();
    assert!(why.len() == 1 && why[0].starts_with("under: \"") && why[0].ends_with("mm from the second chuck's jaws, and 2 mm are kept off them."), "{why:?}");
}

/// A bar set up on what the machine no longer has at its far end, either way
/// round, is refused of every step that cuts, in a line of its own, and of no
/// turn.
#[test]
fn a_step_is_refused_while_the_far_end_is_not_what_the_machine_has() {
    let p = in_second(turned_bar(all_round()), FAR);
    let of = |has: FarEnd, on: Option<SetUpOn>| {
        let mut p = p.clone();
        p.machine.axis.as_mut().unwrap().far_end = Some(has);
        p.base.held.bar_mut().unwrap().far_end = on;
        p
    };
    let file = build(&p, "top", Part::Pocket).unwrap();
    for (has, on, line) in [
        (FarEnd::Nothing, SetUpOn::Tailstock, NO_FAR_END),
        (FarEnd::Chuck, SetUpOn::Tailstock, ON_A_TAILSTOCK),
        (FarEnd::Tailstock, SetUpOn::Chuck, "The bar was set up in a second chuck, and the machine's settings have a tailstock at the far end of the 4th axis: pick again what holds the bar's far end, or put the machine's settings right. No step is cut on the axis until then."),
        (FarEnd::Nothing, SetUpOn::Chuck, "The bar was set up in a second chuck, and the machine's settings have nothing at the far end of the 4th axis: pick again what holds the bar's far end, or put the machine's settings right. No step is cut on the axis until then."),
    ] {
        assert!(!line.contains('\n'));
        let p = of(has, Some(on));
        p.validate().unwrap();
        for (at, step) in p.steps.iter().enumerate() {
            let want: Vec<String> = if step.task.cuts() { vec![line.to_string()] } else { Vec::new() };
            assert_eq!(refusals(&p, at), want, "{}", step.id);
        }
        assert_eq!(build(&p, "back", Part::Pocket).unwrap_err(), [line]);
        assert_eq!(join_at(&p, &[("top", &file)], &[0], 0, "stock").unwrap_err(), [line]);
        assert_eq!(Places::of(&p, SIZE), Err(line.to_string()));
        let t = timeline(&p).unwrap();
        assert!(t.steps[0].errors == [line] && t.files[0].built.is_none());
        // Of a bar whose far end is free it is not asked: it is built, but beside a
        // second chuck, where it is refused for that.
        let free = of(has, None);
        if has == FarEnd::Chuck {
            assert_eq!(refusals(&free, 0), [NOT_IN_SECOND_CHUCK]);
        } else {
            assert_eq!(refusals(&free, 0), Vec::<String>::new());
            assert_eq!(whole(&free).gcode, whole(&of(FarEnd::Tailstock, None)).gcode);
        }
    }
    assert_eq!(refusals(&p, 0), Vec::<String>::new());
}

/// How long it is between the jaws is asked before all else of the bar, whatever
/// is at its far end, of every step that cuts.
#[test]
fn a_step_is_refused_while_the_length_between_the_jaws_is_not_said() {
    for has in [None, Some(FarEnd::Tailstock), Some(FarEnd::Chuck), Some(FarEnd::Nothing)] {
        for on in [None, Some(SetUpOn::Tailstock), Some(SetUpOn::Chuck)] {
            let mut p = turned_bar(all_round());
            p.machine.axis.as_mut().unwrap().far_end = has;
            *p.base.held.bar_mut().unwrap() = Bar { far_end: on, length_not_said: true, ..Bar::default() };
            p.validate().unwrap();
            for (at, step) in p.steps.iter().enumerate() {
                let want: Vec<String> = if step.task.cuts() { vec![LENGTH_NOT_SAID.to_string()] } else { Vec::new() };
                assert_eq!(refusals(&p, at), want, "{}", step.id);
            }
            let t = timeline(&p).unwrap();
            assert!(t.steps[0].errors == [LENGTH_NOT_SAID] && t.files[0].built.is_none());
        }
    }
}

/// A project that says nothing of the far end is on a tailstock where it was,
/// and one that says a tailstock gives the same file.
#[test]
fn a_tailstock_said_and_left_out_give_the_same_file() {
    for tailstock in [false, true] {
        let mut p = turned_bar(all_round());
        p.base.held.bar_mut().unwrap().far_end = tailstock.then_some(SetUpOn::Tailstock);
        let left_out = whole(&p);
        let axis = p.machine.axis.as_mut().unwrap();
        // How wide a second chuck sweeps says nothing beside a tailstock.
        (axis.far_end, axis.far_chuck_diameter) = (Some(FarEnd::Tailstock), Some(90.0));
        p.validate().unwrap();
        let said = whole(&p);
        assert_eq!((&said.gcode, &said.before, &said.stick_out), (&left_out.gcode, &left_out.before, &left_out.stick_out));
        assert_eq!(Places::of(&p, SIZE).unwrap().unwrap().tailstock.map(|t| (t.from, 2.0 * t.radius)), tailstock.then_some((SIZE[0], 70.0)));
    }
}
