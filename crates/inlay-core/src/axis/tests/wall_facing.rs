//! A facing of all of a bar is laid over the stretch between the walls of
//! what holds it ([`crate::axis::free_stretch`]): its file read back word by
//! word here, not by the check of the walls, at quarter angles and slants, in
//! rectangular bars and round ones, held in every way there is. The bars are
//! 60 long, the bit 3.175 across.

use super::round::round_bar;
use super::second_chuck::{between_the_jaws, in_second};
use super::slant::facing;
use super::wall::{line, CHUCK};
use super::*;
use crate::build::{build, preview, Built, Part};
use crate::project::{FacingStop, Pattern};
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline, timeline_with, Cache};

const LONG: f64 = 60.0;
const RADIUS: f64 = 1.5875;
/// How much of the bar is in the chuck, and in a second one.
const HELD: f64 = 10.0;
const FAR: f64 = 8.0;

/// What is at the bar's far end.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Free,
    Tailstock,
    Second,
}

/// A bar 40 deep, 24 thick or round, turned to `degrees` and faced 2 deep.
fn faced(shape: BarShape, degrees: f64, end: End) -> Project {
    let mut p = round_bar(40.0, Vec::new(), vec![to("t", degrees), facing("f", 2.0)]);
    let bar = p.base.held.bar_mut().unwrap();
    (bar.shape, bar.in_chuck, bar.tailstock) = (shape, Some(HELD), end == End::Tailstock);
    if shape == BarShape::Rectangular {
        p.base.thickness = 24.0;
    }
    if end == End::Second {
        p = in_second(p, FAR);
    }
    p.validate().unwrap();
    p
}

/// `p` in a collet `collet` across, 20 under a housing `housing` across, or
/// one no wider than the collet.
fn under(mut p: Project, collet: f64, housing: Option<f64>) -> Project {
    over_the_bit(&mut p, collet, 20.0, housing.unwrap_or(collet));
    p.validate().unwrap();
    p
}

fn stopping(mut p: Project, at: FacingStop, by: Pattern) -> Project {
    let Task::Facing { stop, stop_past, pattern, .. } = &mut p.steps[1].task else { panic!() };
    (*stop, *stop_past, *pattern) = (at, 2.5, by);
    p
}

fn built(p: &Project) -> Built {
    build(p, "f", Part::Pocket).unwrap_or_else(|why| panic!("{why:?}"))
}

/// The least and the most X the words of a file go to, along the bar: every
/// move's, cut or rapid. It goes in straight lines alone.
fn read(p: &Project, gcode: &str) -> [f64; 2] {
    let jaws = module_of(p).jaws_face;
    let zero = p.base.held.bar().unwrap().in_chuck.unwrap() - jaws;
    let mut all = [f64::INFINITY, f64::NEG_INFINITY];
    for text in gcode.lines().filter(|line| !line.starts_with('(')) {
        assert!(!text.starts_with("G2 ") && !text.starts_with("G3 "), "{text}");
        for x in text.split(' ').filter_map(|word| word.strip_prefix('X')) {
            let x: f64 = x.parse::<f64>().unwrap() + zero;
            all = [all[0].min(x), all[1].max(x)];
        }
    }
    all
}

const SHAPES: [BarShape; 2] = [BarShape::Rectangular, BarShape::Round];
const ANGLES: [f64; 6] = [0.0, 90.0, 180.0, 270.0, 30.0, 247.5];

/// However the bar is held and turned, whichever of the bit and the collet is
/// the wider, and however wide the housing: every X of the file keeps half of that and the 2 mm off each
/// wall, comes that near, and goes past a free end as far as it did.
#[test]
fn a_facing_of_all_of_the_bar_stays_between_the_walls() {
    for shape in SHAPES {
        for degrees in ANGLES {
            for end in [End::Free, End::Tailstock, End::Second] {
                for (holder, spindle, widest) in [(3.0, None, 3.175), (20.0, None, 20.0), (20.0, Some(33.0), 20.0), (3.0, Some(60.0), 3.175)] {
                    let p = under(faced(shape, degrees, end), holder, spindle);
                    let file = built(&p);
                    assert_eq!(file.gcode, built(&p).gcode);
                    let [least, most] = read(&p, &file.gcode);
                    let off = widest / 2.0 + 2.0;
                    let what = format!("{shape:?} {degrees} {end:?} {widest}: {least} {most}");
                    assert!(least >= HELD + off - 1e-6 && least < HELD + off + 0.011, "{what}");
                    let wall = match end {
                        End::Free => {
                            assert!((most - LONG).abs() < 1e-6, "{what}");
                            continue;
                        }
                        End::Tailstock => LONG,
                        End::Second => LONG - FAR,
                    };
                    assert!(most <= wall - off + 1e-6 && most > wall - off - 0.011, "{what}");
                }
            }
        }
    }
}

/// Wherever it stops and in rings or straight passes; at a free end it stops
/// where it is told to.
#[test]
fn every_stop_and_pattern_stays_between_the_walls() {
    for degrees in [90.0, 30.0] {
        for by in [Pattern::Raster, Pattern::Offset] {
            for (at, past) in [(FacingStop::Edge, 0.0), (FacingStop::Past, 2.5), (FacingStop::Inside, -RADIUS)] {
                for end in [End::Free, End::Second] {
                    let p = stopping(faced(BarShape::Rectangular, degrees, end), at, by);
                    let [least, most] = read(&p, &built(&p).gcode);
                    let what = format!("{degrees} {by:?} {at:?} {end:?}: {least} {most}");
                    assert!((least - HELD - 3.59).abs() < 2e-3, "{what}");
                    let want = if end == End::Free { LONG + past } else { LONG - FAR - 3.59 };
                    assert!((most - want).abs() < 2e-3, "{what}");
                }
            }
        }
    }
}

/// The bar said to be only what is between the jaws, 0 of it in either.
#[test]
fn a_bar_that_is_what_is_between_the_jaws_is_faced_off_both() {
    for shape in SHAPES {
        for degrees in ANGLES {
            let p = between_the_jaws(faced(shape, degrees, End::Free));
            let file = built(&p);
            let [least, most] = read(&p, &file.gcode);
            assert!((least - 3.59).abs() < 2e-3 && (most - LONG + 3.59).abs() < 2e-3, "{degrees}: {least} {most}");
            assert!(file.warnings.contains(&"The facing stops 2 mm short of the chuck's jaws and 2 mm short of the second chuck's: no move goes over them.".to_string()), "{:?}", file.warnings);
        }
    }
}

/// What is kept off is what the check asks, whatever the sizes: none laid is
/// refused.
#[test]
fn what_is_laid_is_what_the_check_lets_through() {
    for clearance in [1e-6, 0.0015, 0.002, 0.5, 2.0, 3.2504] {
        for diameter in [1.0, 3.175, 6.0013, 9.7] {
            for shank in [3.0, 6.35, 11.1117] {
                for degrees in [180.0, 77.7] {
                    let mut p = faced(BarShape::Rectangular, degrees, End::Second);
                    p.machine.axis.as_mut().unwrap().clearance = Some(clearance);
                    (p.tools[0].diameter, p.tools[0].shank_diameter) = (diameter, shank);
                    p.tools[0].cutting.iter_mut().for_each(|row| row.stepover = row.stepover.min(diameter / 2.0));
                    let [least, most] = read(&p, &built(&p).gcode);
                    let off = diameter.max(shank) / 2.0 + clearance;
                    assert!(least >= HELD + off - 1e-3 && most <= LONG - FAR - off + 1e-3, "{clearance} {diameter} {shank}: {least} {most}");
                }
            }
        }
    }
}

/// The lengths left beside each wall are said, in one line, on the step and
/// in the list, and that the tool runs out over the edges it does.
#[test]
fn what_is_left_beside_each_wall_is_said() {
    for degrees in [0.0, 30.0] {
        for (end, holder, want, out) in [
            (End::Free, 3.175 + 20.0, "The facing stops 12 mm short of the chuck's jaws: no move goes over them.", "The tool runs 1.588 mm out over the bar's sides and its free end."),
            (End::Tailstock, 3.175 + 20.0, "The facing stops 12 mm short of the chuck's jaws and 12 mm short of the tailstock: no move goes over them.", "The tool runs 1.588 mm out over the bar's sides."),
            (End::Second, 3.175 + 20.0, "The facing stops 12 mm short of the chuck's jaws and 12 mm short of the second chuck's: no move goes over them.", "The tool runs 1.588 mm out over the bar's sides."),
            (End::Second, 20.0, "The facing stops 10.41 mm short of the chuck's jaws and 10.41 mm short of the second chuck's: no move goes over them.", "The tool runs 1.588 mm out over the bar's sides."),
        ] {
            let p = under(faced(BarShape::Rectangular, degrees, end), holder, None);
            let file = built(&p);
            let t = timeline(&p).unwrap();
            assert!(t.steps[1].errors.is_empty() && t.files[0].complete, "{:?}", t.steps[1].errors);
            let listed = t.steps[1].part.as_deref().unwrap().as_ref().unwrap();
            // The list's file names the step.
            let named = format!("f: {want}");
            for (warnings, want) in [(&file.warnings, want), (&listed.warnings, want), (&t.files[0].built.as_ref().unwrap().warnings, &named)] {
                assert_eq!(warnings.iter().filter(|line| line.contains("The facing stops")).collect::<Vec<_>>(), [want], "{degrees}");
            }
            assert!(file.notes.iter().any(|line| line == out), "{:?}", file.notes);
            assert!(file.before.iter().all(|line| !line.contains("clamps")), "{:?}", file.before);
            assert_eq!(preview(&p, "f", Part::Pocket).unwrap().built.gcode, file.gcode);
        }
    }
}

/// With less room than a pass takes there is no file, and one line that says
/// how long the stretch is and what it takes; with that much there is one.
#[test]
fn a_stretch_too_short_to_face_is_refused_and_says_how_long_it_is() {
    for shape in SHAPES {
        for degrees in [0.0, 90.0, 30.0] {
            // A stretch `free` long from the chuck's jaws.
            let at = |end: End, free: f64| {
                let mut p = faced(shape, degrees, end);
                p.base.held.bar_mut().unwrap().in_chuck = Some(LONG - free - if end == End::Second { FAR } else { 0.0 });
                p.validate().unwrap();
                p
            };
            let name = at(End::Free, 9.0).tools[0].name.clone();
            let two = "the chuck's jaws and the second chuck's jaws";
            let cases = [
                (at(End::Second, 7.18), Some(("7.18", String::new(), "7.19", two))),
                (at(End::Second, 0.5), Some(("0.5", String::new(), "7.19", two))),
                (at(End::Second, 7.19), None),
                (at(End::Tailstock, 6.0), Some(("6", String::new(), "7.19", "the chuck's jaws and the tailstock"))),
                (at(End::Free, 3.59), Some(("3.59", String::new(), "3.6", CHUCK))),
                (at(End::Free, 3.6), None),
                (stopping(at(End::Free, 5.0), FacingStop::Inside, Pattern::Raster), Some(("5", String::new(), "5.19", CHUCK))),
                (stopping(at(End::Free, 5.19), FacingStop::Inside, Pattern::Offset), None),
                (under(at(End::Second, 24.0), 20.0, None), Some(("24", "the collet of ".into(), "24.01", two))),
                (under(at(End::Second, 24.01), 20.0, None), None),
                // The housing shortens nothing.
                (under(at(End::Second, 24.0), 20.0, Some(33.0)), Some(("24", "the collet of ".into(), "24.01", two))),
                (under(at(End::Second, 24.01), 20.0, Some(33.0)), None),
            ];
            for (p, want) in cases {
                let t = timeline(&p).unwrap();
                let Some((free, whose, needs, what)) = want else {
                    assert!(t.steps[1].errors.is_empty() && t.files[0].complete, "{:?}", t.steps[1].errors);
                    continue;
                };
                let why = [format!("The free stretch of the bar is {free} mm long, too short to face: {whose}\"{name}\" needs {needs} mm or more to keep off {what}.")];
                assert_eq!(build(&p, "f", Part::Pocket).unwrap_err(), why, "{degrees}");
                assert_eq!(t.steps[1].errors, why);
                assert!(t.files[0].built.is_none() && !t.files[0].complete);
            }
        }
    }
}

/// The stock the views and the check carry: beside the walls it stands as it
/// did, to the bit, with a straight side, and between them it is down to the
/// facing's floor. Seen where it was cut and with the bar turned on.
#[test]
fn the_stock_beside_the_walls_is_left_unfaced() {
    let (flat, round) = (BarShape::Rectangular, BarShape::Round);
    for (shape, degrees, on) in [(flat, 90.0, 180.0), (flat, 90.0, 130.0), (flat, 30.0, 0.0), (round, 90.0, 130.0), (round, 157.5, 200.0)] {
        for holder in [3.0, 20.0] {
            let mut p = under(faced(shape, degrees, End::Second), holder, None);
            p.steps.push(to("on", on));
            let mut cache = Cache::default();
            let t = timeline_with(&p, &mut cache, None).unwrap();
            assert!(t.steps[1].errors.is_empty() && t.steps[1].problems.is_empty(), "{:?} {:?}", t.steps[1].errors, t.steps[1].problems);
            let [before, after] = [0, 1].map(|at| stock_after(&cache, &p, at).unwrap());
            let (map, cell) = (&after.map, after.map.cell);
            let left = holder.max(3.175) / 2.0 + 2.0 - RADIUS;
            let [low, high] = [HELD + left, LONG - FAR - left];
            let (mut stood, mut cut) = (0, 0);
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let x = map.start[0] + (ix as f64 + 0.5) * cell;
                    let (was, now) = (before.map.at(ix, iy), map.at(ix, iy));
                    if x < low - cell || x > high + cell {
                        assert_eq!(was.to_bits(), now.to_bits(), "{shape:?} {degrees} at {x}");
                        stood += usize::from(now > -1.0);
                    } else if x > low + 0.05 + cell && x < high - 0.05 - cell {
                        assert!(now <= -2.0 + 1e-3, "{shape:?} {degrees} at {x}: {now}");
                        cut += usize::from(was > -1.0);
                    }
                }
            }
            assert!(stood > 50 && cut > 50, "{stood} {cut}");
            // Turned on, the bar's ends are as a bar's that nothing was cut of.
            let mut fresh = p.clone();
            fresh.steps.remove(1);
            let mut other = Cache::default();
            timeline_with(&fresh, &mut other, None).unwrap();
            let (on, uncut) = (stock_after(&cache, &p, 2).unwrap(), stock_after(&other, &fresh, 1).unwrap());
            let mut lower = 0;
            for iy in 0..on.map.ny {
                for ix in 0..on.map.nx {
                    let x = on.map.start[0] + (ix as f64 + 0.5) * cell;
                    let (now, was) = (on.map.at(ix, iy), uncut.map.at(ix, iy));
                    if x < low - 2.0 * cell || x > high + 2.0 * cell {
                        assert!((now - was).abs() < 1e-3, "{shape:?} {degrees}, turned on, at {x}: {now} {was}");
                    } else {
                        lower += usize::from(now < was - 0.2);
                    }
                }
            }
            assert!(lower > 0, "{shape:?} {degrees}");
        }
    }
}

/// What stands beside the walls is none of what a second facing there cuts,
/// so nothing is said of it; one whose bit reaches nearer the jaws than the
/// first goes into what that left, and says so.
#[test]
fn a_second_facing_is_warned_of_where_it_meets_what_the_first_left() {
    let twice = |shank: f64| {
        let mut p = faced(BarShape::Rectangular, 30.0, End::Second);
        let mut wide = p.tools[0].clone();
        (wide.id, wide.shank_diameter) = ("wide".into(), shank);
        p.tools.push(wide);
        let Task::Facing { tool_id, .. } = &mut p.steps[1].task else { panic!() };
        *tool_id = Some("wide".into());
        let mut again = facing("again", 4.0);
        let Task::Facing { start_depth, .. } = &mut again.task else { panic!() };
        *start_depth = 2.0;
        p.steps.push(again);
        let t = timeline(&p).unwrap();
        assert!(t.steps[2].errors.is_empty(), "{:?}", t.steps[2].errors);
        t.steps[2].warnings.iter().filter(|line| line.starts_with("The material stands")).count()
    };
    assert_eq!(twice(3.175), 0);
    assert_eq!(twice(12.0), 1);
}

/// Round a shape it goes to where the shape says, and is refused at a wall as
/// any step is.
#[test]
fn a_facing_round_a_shape_is_not_cut_short() {
    let at = |x: f64| {
        let mut p = faced(BarShape::Rectangular, 0.0, End::Second);
        p.design.as_mut().unwrap().regions = round_bar(40.0, vec![vec![[x, 10.0], [x + 20.0, 14.0], [x + 16.0, 25.0]]], Vec::new()).design.unwrap().regions;
        p.steps[1].region_ids = vec![0];
        p
    };
    let file = built(&at(HELD + 3.5875));
    assert!(file.warnings.iter().all(|line| !line.starts_with("The facing stops")));
    let p = at(HELD + 1.0);
    assert_eq!(build(&p, "f", Part::Pocket).unwrap_err(), [line("", &p.tools[0].name, CHUCK, "3.59")]);
}
