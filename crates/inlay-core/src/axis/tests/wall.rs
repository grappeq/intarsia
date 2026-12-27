//! The wall of the chuck by the headstock: no cut and no rapid of a file goes
//! past the jaws' tips, nor nearer them than is kept, at any height, at any
//! angle. On `run`'s bar, 60.04 long, 44.03 deep and 16.02 thick, cut 4 deep
//! with a bit 3.175 across in a collet no wider: its middle stays 3.5875 off
//! the jaws' tips. That a file was given before is asked with the walls left
//! out ([`super::no_walls`]).

use super::no_walls::no_walls;
use super::places::{from_x, is_built, moves, pocketed, pocketed_from_the_tips, refused, up_to_x, HELD, SIDES};
use super::round::round_bar;
use super::run::{turned_bar, DRAWN};
use super::slant::facing;
use super::slant_tied::{clearing, drilling, held, tied, with, Way, PLAIN, ROUND};
use super::*;
use crate::build::{build, Part};
use crate::gcode::{interpret_on_axis, Segment};
use crate::project::Setup;
use crate::timeline::timeline;
use crate::toolpath::{ProgramTool, P3};
use crate::turn::tests::contour;
use crate::turn::tests::flat::{turn_to, BAR};

/// What is said of a wall `what`: of which part of the tool `name`, and how
/// far its middle is to stay.
pub(super) fn line(over: &str, name: &str, what: &str, mm: &str) -> String {
    let whose = if over.is_empty() { "its" } else { "the tool's" };
    let (rule, from) = match what {
        "the tailstock" => ("no move goes past the bar's end there, at any height", "the bar's end"),
        _ => ("no move goes there, at any height", "the jaws' tips"),
    };
    format!("{over}\"{name}\" would pass over {what}: {rule}. Keep {whose} middle {mm} mm or more from {from}.")
}

/// As [`line`], where it comes nearer than the 2 mm kept and not over it.
pub(super) fn near(over: &str, name: &str, what: &str, mm: &str) -> String {
    within("2", over, name, what, mm)
}

/// As [`near`], `kept` mm being kept.
fn within(kept: &str, over: &str, name: &str, what: &str, mm: &str) -> String {
    let whose = if over.is_empty() { "its" } else { "the tool's" };
    let from = if what == "the tailstock" { "the bar's end" } else { "the jaws' tips" };
    format!("{over}\"{name}\" would come within {kept} mm of {what}: no move goes that near, at any height. Keep {whose} middle {mm} mm or more from {from}.")
}

pub(super) const CHUCK: &str = "the chuck's jaws";

/// `p` with everything at the bar's ends no wider than a bit, so that a cut
/// passes high over it.
pub(super) fn low_ends(mut p: Project) -> Project {
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.tailstock_diameter) = (Some(4.0), Some(4.0));
    p.validate().unwrap();
    p
}

/// `p` with `mm` more of its bar in the chuck.
pub(super) fn holding(p: Project, mm: f64) -> Project {
    super::was::holding(p, mm)
}

/// Step 1 of `p` was given before the walls, or said to cut the bar in the jaws and
/// nothing else, and is now refused in `want` alone, by itself and in the list,
/// with no file.
pub(super) fn refused_now(p: &Project, want: &[String]) {
    let id = p.steps[1].id.clone();
    {
        let _open = no_walls();
        if let Err(why) = build(p, &id, Part::Pocket) {
            assert!(why.iter().all(|line| line.contains(" would cut the bar that ")), "not given before: {why:?}");
        }
    }
    assert_eq!(build(p, &id, Part::Pocket).unwrap_err(), want);
    let t = timeline(p).unwrap();
    assert_eq!(t.steps[1].errors, want);
    assert!(t.steps[1].segments.is_empty() && t.files[0].built.is_none() && !t.files[0].complete);
}

/// Step 1 of `p` is given, twice the same, and as it was before the walls.
pub(super) fn given_still(p: &Project) {
    let id = p.steps[1].id.clone();
    let file = || build(p, &id, Part::Pocket).unwrap().gcode;
    let now = file();
    assert_eq!(now, file());
    let _open = no_walls();
    assert_eq!(now, file());
}

/// A pocket past the bar's end goes 4.01 over the axis at the least, over a
/// chuck that reaches 2: high enough before. Ended the bound short it is
/// given, and a hundredth further in it is not.
#[test]
fn a_pocket_past_the_bars_end_over_the_jaws_is_refused_however_high() {
    for (degrees, region) in SIDES {
        let p = |x: f64| low_ends(pocketed_from_the_tips(degrees, region, from_x(x), false));
        let name = &p(0.0).tools[0].name;
        refused_now(&p(-3.0), &[line("", name, CHUCK, "3.59")]);
        for x in [0.0, 0.5, 1.99] {
            refused_now(&p(x), &[near("", name, CHUCK, "3.59")]);
        }
        given_still(&p(2.0));
        is_built(&p(2.0));
    }
}

/// A bar wider than the chuck, 80 deep and 60 thick or 60 across, faced 2
/// deep: 28 over the axis at the least, 3 over the jaws. Of all of the bar
/// it is laid clear of them (`wall_facing`).
fn faced(shape: BarShape, degrees: f64) -> Project {
    let across = if shape == BarShape::Round { 60.0 } else { 80.0 };
    let mut p = round_bar(across, Vec::new(), vec![to("t", degrees), facing("cut", 2.0)]);
    p.base.held = Held::Axis(Bar { shape, ..Bar::default() });
    p.base.thickness = 60.0;
    p.validate().unwrap();
    p
}

/// Round a shape its middle goes to the edge of the rectangle round it: one
/// that begins 3.5875 off the jaws' tips is given, and one that begins nearer
/// is not.
#[test]
fn a_facing_that_ends_the_bound_short_of_the_jaws_is_given() {
    for degrees in [0.0, 180.0] {
        let at = |x: f64| {
            let mut p = faced(BarShape::Rectangular, degrees);
            p.design.as_mut().unwrap().regions = round_bar(80.0, vec![vec![[x, 20.0], [x + 30.0, 24.0], [x + 26.0, 55.0]]], Vec::new()).design.unwrap().regions;
            p.steps[1].region_ids = vec![0];
            holding(p, 5.0)
        };
        given_still(&at(8.5875));
        let p = at(8.5775);
        assert_eq!(refused(&p), [near("", &p.tools[0].name, CHUCK, "3.59")], "{degrees}");
    }
}

/// The least X that the step's file goes to, and the most, along the bar.
pub(super) fn reaches(p: &Project) -> [f64; 2] {
    let _open = no_walls();
    let t = timeline(p).unwrap();
    assert!(t.steps[1].errors.is_empty(), "{:?}", t.steps[1].errors);
    let xs = || t.steps[1].segments.iter().flat_map(|s| [s.from[0], s.to[0]]);
    [xs().fold(f64::INFINITY, f64::min), xs().fold(f64::NEG_INFINITY, f64::max)]
}

/// Cuts of several kinds, at the quarters and at slants, in a rectangular bar
/// and a round one, none a rectangle: what each may be brought to a wall with.
pub(super) fn cuts() -> Vec<(String, Project)> {
    let mut all = Vec::new();
    for (degrees, region) in SIDES {
        let p = pocketed_from_the_tips(degrees, region, from_x(25.0), false);
        all.push((format!("pocket {degrees}"), p.clone()));
        if degrees % 180.0 == 0.0 {
            let mut p = p;
            p.steps[1] = contour("cut", region, Vec::new());
            all.push((format!("contour {degrees}"), p));
        }
    }
    for (degrees, x) in [(0.0, 22.0), (180.0, 25.0)] {
        let outer = from_x(x).into_iter().map(|[x, y]| [x, y + 14.0]).collect();
        all.push((format!("round bar {degrees}"), round_bar(44.0, vec![outer], vec![to("t", degrees), pocket("cut", 0, 4.0)])));
    }
    for (degrees, size) in [(30.0, BAR), (337.5, BAR), (112.5, ROUND)] {
        let p = held(Way { degrees, at: [40.0, 12.0], ..PLAIN }, size);
        for step in [clearing(&p), tied(pocket("pocket", super::slant_tied::hole(&p), 1.0)), drilling(&p)] {
            all.push((format!("{} {degrees} {size:?}", step.id), with(&p, vec![turn_to("t", degrees), step])));
        }
    }
    all.into_iter().map(|(what, p)| (what, low_ends(p))).collect()
}

/// The tool `p`'s step cuts with, which is the widest there is of what is kept
/// off a wall here: half of it and the 2 mm.
pub(super) fn bound(p: &Project) -> (String, f64) {
    let built = build(p, &p.steps[1].id, Part::Pocket).unwrap();
    let [ProgramTool { tool, .. }] = built.program.tools.as_slice() else { panic!() };
    (tool.name.clone(), widest(tool) / 2.0 + 2.0)
}

/// A length as a line says it: to a hundredth, up.
pub(super) fn up(mm: f64) -> String {
    said(((mm * 100.0 - 1e-6).ceil()) / 100.0)
}

/// Whatever the cut and the angle, the jaws may come as near the least X of
/// its file as the bound and no nearer.
#[test]
fn every_cut_is_given_at_the_bound_and_refused_a_hundredth_inside_it() {
    for (what, p) in cuts() {
        let (name, off) = bound(&p);
        let [least, _] = reaches(&p);
        given_still(&holding(p.clone(), least - off));
        let inside = holding(p, least - off + 0.01);
        assert_eq!(build(&inside, &inside.steps[1].id, Part::Pocket).unwrap_err(), [near("", &name, CHUCK, &up(off))], "{what}");
    }
}

/// Over the jaws beside the crown of a round bar, 92 across, a cut 2 deep
/// takes nothing of what they hold and passes well over them: it was given.
#[test]
fn a_cut_beside_a_round_bars_crown_over_the_jaws_is_refused() {
    let at = |x: f64| holding(round_bar(92.0, vec![vec![[x, 1.0], [x + 14.0, 2.5], [x + 12.0, 9.0], [x, 9.0]]], vec![to("t", 180.0), pocket("cut", 0, 2.0)]), 10.0);
    let p = at(2.0);
    refused_now(&p, &[line("", &p.tools[0].name, CHUCK, "3.59")]);
    given_still(&at(12.0));
}

/// The places of the bar as it lies at `degrees`, its bit, and how high it
/// lies.
pub(super) fn lying_at(p: &Project, degrees: f64) -> (Places, Vec<ProgramTool>, [f64; 3]) {
    let lying = crate::turn::Lying::at(Angle::of(degrees).unwrap());
    let tools = vec![ProgramTool { number: 1, tool: p.tools[0].clone() }];
    (Places::lying(p, lying).unwrap().unwrap(), tools, lying.size_in(p))
}

/// A rapid, or a cut, that begins, ends or passes over the stretch in the
/// jaws or past it at the height of travel or any other, over the bar or far
/// beside it: one line, and none before. No step makes such a move, so they
/// are given to the check as they are.
#[test]
fn a_move_over_the_jaws_is_refused_at_any_height_and_beside_the_bar_too() {
    for degrees in [0.0, 90.0, 180.0, 270.0, 30.0, 201.5] {
        let (places, tools, [_, wide, high]) = lying_at(&holding(turned_bar(Vec::new()), HELD), degrees);
        let name = &tools[0].tool.name;
        let want = [line("", name, CHUCK, "3.59")];
        for z in [30.0, 60.0, 500.0].map(|over| over - high / 2.0) {
            for y in [wide / 2.0, -300.0] {
                let at = |x: f64| [x, y, z];
                for rapid in [true, false] {
                    let said = |through: &[P3]| {
                        let moves = moves(through, rapid);
                        let _open = no_walls();
                        let (was, _, _) = lying_at(&holding(turned_bar(Vec::new()), HELD), degrees);
                        assert_eq!(was.too_near(&moves, &tools), Vec::<String>::new());
                        places.too_near(&moves, &tools)
                    };
                    for through in [
                        [at(-7.0), at(23.0)],
                        [at(23.0), at(-7.0)],
                        [at(23.0), at(-92.0)],
                        [at(-92.0), at(-72.0)],
                        // Up and down over them, going nowhere.
                        [at(-7.0), [-7.0, y, z + 10.0]],
                    ] {
                        assert_eq!(said(&through), want, "{degrees} {through:?}");
                    }
                    assert_eq!(said(&[at(3.5775), at(23.0)]), [near("", name, CHUCK, "3.59")], "{degrees}");
                    // Over the jaws between two moves clear of them.
                    assert_eq!(said(&[at(28.0), at(18.0), at(-7.0), at(18.0)]), want);
                    assert!(said(&[at(3.5875), at(23.0), [3.5875, y + 9.0, z]]).is_empty(), "{degrees}");
                }
            }
        }
    }
}

/// What is kept is the machine's, and what reaches in is refused with however
/// little of it.
#[test]
fn the_wall_is_kept_off_by_what_the_machine_says() {
    for (clearance, kept, words) in [(3.25, "3.25", "4.84"), (2.0, "2", "3.59"), (0.002, "0.002", "1.59"), (1e-6, "0.000001", "1.59")] {
        let mut p = holding(turned_bar(Vec::new()), HELD);
        p.machine.axis.as_mut().unwrap().clearance = Some(clearance);
        let (places, tools, _) = lying_at(&p, 90.0);
        let over = |x: f64| places.too_near(&moves(&[[x, 0.0, 90.0], [28.0, 0.0, 90.0]], false), &tools);
        assert!(over(1.5875 + clearance).is_empty(), "{clearance}");
        for x in [1.5874, (1.5875 + clearance - 0.002).max(1.5867)] {
            assert_eq!(over(x), [within(kept, "", &tools[0].tool.name, CHUCK, words)], "{clearance}");
        }
        // Its side a hundredth past the jaws' tips.
        assert_eq!(over(1.5775), [line("", &tools[0].tool.name, CHUCK, words)], "{clearance}");
    }
}

/// A curve is held by its middle, which is nearer than its ends.
#[test]
fn a_curve_is_held_off_the_wall_by_its_nearest() {
    let (places, tools, [_, wide, high]) = lying_at(&holding(low_ends(turned_bar(Vec::new())), HELD), 0.0);
    let at = |x: f64| {
        let side = 15.0 * 60f64.to_radians().sin();
        let text = format!("G90\nG21\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T1\nM3 S12000\nG0 X{:.3}\nG0 Z60\nG0 Y{side:.3}\nG1 Z25 F300\nG3 X{:.3} Y{:.3} I7.5 J{:.3} F600\nM5\nM30\n", x - 7.5, x - 7.5, -side, -side);
        let read = interpret_on_axis(&text, [0.0, wide / 2.0, -high / 2.0], 60.0).unwrap();
        places.too_near(&read.segments, &tools)
    };
    // Its nearest is 15 before the middle it goes round.
    assert!(at(18.0 + 0.5975).is_empty());
    assert_eq!(at(18.0 + 0.57), [near("", &tools[0].tool.name, CHUCK, "3.59")]);
}

/// Where the tool would hit the jaws, or cut what they hold, or passes too
/// near them, there is one line and it is the wall's. A safe height under what
/// is kept adds none, and none is said of it where the wall is kept: the tool
/// comes along behind the module after a change.
#[test]
fn one_line_is_said_of_the_chuck() {
    let name = |p: &Project| p.tools[0].name.clone();
    for (degrees, region) in SIDES {
        for (x, said) in [(HELD - 3.0, line as fn(&str, &str, &str, &str) -> String), (HELD + 0.8, near)] {
            let mut p = pocketed(degrees, region, from_x(x), false);
            assert_eq!(refused(&p), [said("", &name(&p), CHUCK, "3.59")], "{degrees} {x}");
            p.steps[1].setup = Some(Setup { safe_height: 1.0, ..Setup::default() });
            assert_eq!(refused(&p), [said("", &name(&p), CHUCK, "3.59")], "{degrees} {x}");
        }
        let mut p = pocketed(degrees, region, from_x(HELD + 3.0), false);
        if degrees % 180.0 != 0.0 {
            p.steps[1].setup = Some(Setup { safe_height: 1.0, ..Setup::default() });
            is_built(&p);
        }
    }
}

/// Nothing that was refused is let through, and the line of a chuck or a
/// tailstock that said something says something still: moves over all of the
/// bar and past it, at heights from in it to over everything, with bits whose
/// shank is wider than their edges.
#[test]
fn whatever_was_refused_is_refused_still() {
    let bars = [holding(turned_bar(Vec::new()), HELD), holding(round_bar(60.0, Vec::new(), Vec::new()), HELD)];
    let mut asked = 0;
    for p in bars {
        for (far, holds) in [(None, 0.0), (Some(FarEnd::Tailstock), 0.0), (Some(FarEnd::Chuck), 10.0)] {
            let mut p = p.clone();
            p.machine.axis.as_mut().unwrap().far_end = far;
            p.base.held.bar_mut().unwrap().far_end = far.map(|far| if far == FarEnd::Chuck { SetUpOn::Chuck } else { SetUpOn::Tailstock });
            super::was::shorten(&mut p, 0.0, holds);
            p.tools[0].shank_diameter = 6.0;
            for degrees in [0.0, 90.0, 33.0] {
                let (now, tools, [long, wide, high]) = lying_at(&p, degrees);
                let was = {
                    let _open = no_walls();
                    lying_at(&p, degrees).0
                };
                let mut ends: Vec<P3> = Vec::new();
                for x in [-32.0, -9.0, 1.0, 4.99, 5.01, 18.0, long + holds - 15.01, long + holds - 14.99, long - 5.01, long - 4.99, long + 9.0] {
                    for y in [wide / 2.0, -20.0] {
                        ends.extend([-5.0, 0.4, 30.0].map(|z| [x, y, z + if z > 1.0 { 27.0 - high / 2.0 } else { 0.0 }]));
                    }
                }
                for from in &ends {
                    for to in &ends {
                        let moves: Vec<Segment> = moves(&[*from, *to], from[2] == to[2]);
                        let (was, now) = (was.too_near(&moves, &tools), now.too_near(&moves, &tools));
                        for what in [CHUCK, "the tailstock", "the second chuck's jaws"] {
                            let of = |said: &[String]| said.iter().filter(|line| line.contains(what)).count();
                            assert!(of(&now) <= 1 && of(&was) <= of(&now), "{from:?} {to:?}: {was:?} {now:?}");
                            asked += of(&was);
                        }
                    }
                }
            }
        }
    }
    assert!(asked > 1000, "{asked}");
}

/// A cut wholly past the bar's low end is as much over the jaws.
#[test]
fn a_cut_that_ends_before_the_bars_low_end_is_over_the_jaws() {
    let p = low_ends(pocketed_from_the_tips(0.0, DRAWN, up_to_x(-1.0), false));
    refused_now(&p, &[line("", &p.tools[0].name, CHUCK, "3.59")]);
}
