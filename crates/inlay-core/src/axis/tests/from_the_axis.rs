//! Where a file on the axis is measured from, how high its tool travels, and
//! what is refused while where the bar lies is not said. Every number is
//! worked out by hand from the bar's size: `run`'s bar is 44.03 deep and
//! 16.02 thick, 2 mm of it in the chuck, and the jaws' face 44 mm from X0.

use super::run::{turned_bar, BACK, DRAWN, FRONT, UNDER, UP, WIDE};
use super::*;
use crate::build::{build, join_at, Built, Part};
use crate::gcode::{interpret_on_axis, Interpreted, Segment};
use crate::geom::fixtures::{circle, rect};
use crate::project::Setup;
use crate::timeline::timeline;
use crate::turn::refusals;

/// A file's moves as its text has them, counted from the axis.
fn text_of(built: &Built, travel: f64) -> Interpreted {
    interpret_on_axis(&built.gcode, [0.0; 3], travel).unwrap_or_else(|e| panic!("{e}\n{}", built.gcode))
}

fn file_of(p: &Project) -> Built {
    let t = timeline(p).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    assert_eq!(t.files.len(), 1);
    t.files[0].built.clone().unwrap()
}

/// The least and the most of `axis` the tool's middle is at while it cuts
/// below `under`.
fn span<'a>(segments: impl IntoIterator<Item = &'a Segment>, axis: usize) -> (f64, f64) {
    let at = segments.into_iter().filter(|s| !s.rapid).flat_map(|s| [s.from[axis], s.to[axis]]);
    at.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| (low.min(v), high.max(v)))
}

fn close(got: (f64, f64), want: (f64, f64)) {
    assert!((got.0 - want.0).abs() < 2e-3 && (got.1 - want.1).abs() < 2e-3, "{got:?} against {want:?}");
}

/// The bar with its shapes of the face up and of the back made rectangles,
/// `at` along the bar.
fn with_squares(at: f64, steps: Vec<Step>) -> Project {
    let mut p = turned_bar(steps);
    for region in &mut p.design.as_mut().unwrap().regions {
        match region.id {
            DRAWN => region.outer = rect(at, 5.0, at + 20.0, 17.0),
            BACK => region.outer = rect(at, 2.0, at + 15.0, 10.0),
            _ => {}
        }
    }
    p
}

fn two_sides() -> Vec<Step> {
    vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)]
}

/// The floor of a pocket 4 deep at 0 lies 8.01 - 4 from the axis, of one 9
/// deep at 90 22.015 - 9; across, the first begins 22.015 - 5 before the
/// axis, the second 8.01 - 2. Each step's own file has it so too, and the
/// stock has the pockets there.
#[test]
fn each_sides_cuts_are_counted_from_the_axis() {
    let p = with_squares(20.0, two_sides());
    let r = p.tools[0].diameter / 2.0;
    let file = file_of(&p);
    let text = text_of(&file, UP);
    let turn = text.turns[1].before;
    let back = build(&p, "back", Part::Pocket).unwrap();
    let top = build(&p, "top", Part::Pocket).unwrap();
    for (segments, across, floor) in [
        (&text.segments[..turn], (5.0 - 22.015, 17.0 - 22.015), 8.01 - 4.0),
        (&text.segments[turn..], (2.0 - 8.01, 10.0 - 8.01), 22.015 - 9.0),
        (&text_of(&top, UP).segments[..], (5.0 - 22.015, 17.0 - 22.015), 8.01 - 4.0),
        (&text_of(&back, UP).segments[..], (2.0 - 8.01, 10.0 - 8.01), 22.015 - 9.0),
    ] {
        close(span(segments, 1), (across.0 + r, across.1 - r));
        assert!((span(segments, 2).0 - floor).abs() < 1e-9, "{:?} {floor}", span(segments, 2));
    }
    // Where the simulation cut them, on the view of each side: a cell inside
    // the walls at the floor, a cell outside them not cut.
    let t = timeline(&p).unwrap();
    for (at, half, thick, across, floor) in [(1, 22.015, 16.02, -17.015, 4.01), (3, 8.01, 44.03, -6.01, 13.015)] {
        let shot = &t.snapshots[at];
        assert_eq!(shot.thickness, thick);
        let height = |y: f64| f64::from(shot.heights[((y + half) / t.cell) as usize * shot.nx + (27.0 / t.cell) as usize]) + thick / 2.0;
        assert!((height(across + 1.0) - floor).abs() < 1e-3, "{at}: {}", height(across + 1.0));
        assert!((height(across - 1.0) - thick / 2.0).abs() < 1e-3, "{at}");
    }
}

/// The two sides the first test leaves. At 180 the page is seen from
/// underneath: a shape from 2 to 10 up the drawing lies from 44.03 - 10 to
/// 44.03 - 2 there, its floor 8.01 - 6 from the axis. At 270 the front's page
/// begins at the face first underneath: one from 5 to 13 up it lies from
/// 5 - 8.01, its floor 22.015 - 12 from the axis.
#[test]
fn the_cuts_at_180_and_270_are_counted_from_the_axis() {
    let mut p = turned_bar(vec![to("t180", 180.0), pocket("under", UNDER, 6.0), to("t270", 270.0), pocket("front", FRONT, 12.0)]);
    for region in &mut p.design.as_mut().unwrap().regions {
        match region.id {
            UNDER => region.outer = rect(20.0, 2.0, 40.0, 10.0),
            FRONT => region.outer = rect(20.0, 5.0, 35.0, 13.0),
            _ => {}
        }
    }
    let r = p.tools[0].diameter / 2.0;
    let text = text_of(&file_of(&p), UP);
    let turn = text.turns[1].before;
    let (under, front) = (build(&p, "under", Part::Pocket).unwrap(), build(&p, "front", Part::Pocket).unwrap());
    let (at_180, at_270) = ((12.015, 20.015, 2.01), (-3.01, 4.99, 10.015));
    for (segments, (from, to, floor)) in [
        (&text.segments[..turn], at_180),
        (&text.segments[turn..], at_270),
        (&text_of(&under, UP).segments[..], at_180),
        (&text_of(&front, UP).segments[..], at_270),
    ] {
        close(span(segments, 1), (from + r, to - r));
        assert!((span(segments, 2).0 - floor).abs() < 1e-9, "{:?} {floor}", span(segments, 2));
    }
    // Where the simulation of each side has them: at the floor a millimetre
    // inside either wall, not cut a millimetre outside.
    let t = timeline(&p).unwrap();
    for (at, half, thick, (from, to, floor)) in [(2, 22.015, 16.02, at_180), (4, 8.01, 44.03, at_270)] {
        let shot = &t.snapshots[at];
        assert_eq!(shot.thickness, thick);
        let height = |y: f64| f64::from(shot.heights[((y + half) / t.cell) as usize * shot.nx + (27.0 / t.cell) as usize]) + thick / 2.0;
        for y in [from + 1.0, to - 1.0] {
            assert!((height(y) - floor).abs() < 1e-3, "{at}: {}", height(y));
        }
        for y in [from - 1.0, to + 1.0] {
            assert!((height(y) - thick / 2.0).abs() < 1e-3, "{at}: {}", height(y));
        }
    }
}

/// Shapes that are no rectangles, at every quarter: each part in the text is
/// the step's own moves less the zero worked out here.
#[test]
fn a_step_alone_is_measured_from_the_axis_at_every_quarter() {
    let p = turned_bar(super::run::all_round());
    for (id, half, high) in [("top", 22.015, 8.01), ("back", 8.01, 22.015), ("under", 22.015, 8.01), ("front", 8.01, 22.015)] {
        let built = build(&p, id, Part::Pocket).unwrap();
        let text = text_of(&built, UP);
        assert_eq!(text.segments.len(), built.interpreted.segments.len());
        for (text, own) in text.segments.iter().zip(&built.interpreted.segments) {
            for (k, by) in [42.0, -half, high].into_iter().enumerate() {
                assert!((text.to[k] - own.to[k] - by).abs() < 1e-6, "{id}: {text:?} {own:?}");
            }
        }
    }
}

/// A pocket that begins 10 mm out of the jaws is cut from 10 mm past their
/// face, on every side; the jaws' face elsewhere, or the bar held otherwise
/// with the drawing where it was, moves the X by as much.
#[test]
fn x_is_the_place_along_the_bar_from_the_jaws_face() {
    let mut p = with_squares(12.0, two_sides());
    let r = p.tools[0].diameter / 2.0;
    let from = |p: &Project| {
        let file = file_of(p);
        let text = text_of(&file, UP);
        let (a, b) = text.segments.split_at(text.turns[1].before);
        [span(a, 0).0 - r, span(b, 0).0 - r]
    };
    let near = |got: [f64; 2], want: f64| assert!(got.iter().all(|x| (x - want).abs() < 2e-3), "{got:?} {want}");
    near(from(&p), 44.0 + 10.0);
    p.machine.axis.as_mut().unwrap().jaws_face = Some(47.5);
    near(from(&p), 47.5 + 10.0);
    p.base.held = Held::Axis(Bar { in_chuck: Some(9.0), ..Bar::default() });
    near(from(&p), 47.5 + 3.0);
    // Said to be 0, it is 0.
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    near(from(&p), 47.5 + 12.0);
}

/// The stock's origin says nothing on the axis: the same file, wherever it
/// is, and before a run only what any file on the axis says.
#[test]
fn the_stocks_origin_says_nothing_on_the_axis() {
    use crate::project::{OriginX, OriginY, OriginZ, WorkOrigin};
    let p = turned_bar(two_sides());
    let mut other = p.clone();
    other.base.origin = WorkOrigin { x: OriginX::Right, y: OriginY::Middle, z: OriginZ::Bed };
    let (a, b) = (file_of(&p), file_of(&other));
    assert_eq!((&a.gcode, &a.before), (&b.gcode, &b.before));
    assert!(!a.gcode.contains("Z0 = "));
    assert_eq!(a.before[..7], BEFORE_RUN);
    assert_eq!(a.before[7..], [super::words::STICK_OUT]);
}

/// A bar `deep` by `thick` with a round pocketed at 0 and at 180.
fn sized_bar(deep: f64, thick: f64, tailstock: bool) -> Project {
    let mut p = sized(bar(vec![pocket("a", 0, 2.0), to("t180", 180.0), pocket("b", 0, 2.0)]));
    p.base.thickness = thick;
    p.base.held = Held::Axis(Bar { in_chuck: Some(15.0), tailstock, ..Bar::default() });
    let design = p.design.as_mut().unwrap();
    design.height = deep;
    design.regions.truncate(1);
    design.regions[0].outer = circle(35.0, deep / 2.0, 6.0, 40);
    p.validate().unwrap();
    p
}

/// The safe height over the bar's circle, whatever holds it: half the diagonal
/// of 80 by 60 is 50, and of 24 by 18 it is 15, under the chuck's 25 and the
/// tailstock's 35. The setup's safe
/// height, where a step has none of its own, else the step's.
#[test]
fn the_height_of_travel_is_over_the_bar_alone() {
    for (deep, thick, tailstock, widest) in [(24.0, 18.0, true, 15.0), (24.0, 18.0, false, 15.0), (80.0, 60.0, true, 50.0), (80.0, 60.0, false, 50.0)] {
        let mut p = sized_bar(deep, thick, tailstock);
        for (own, safe) in [(None, Setup::default().safe_height), (Some(3.0), 3.0)] {
            p.steps.iter_mut().for_each(|s| s.setup = own.map(|safe_height| Setup { safe_height, ..Setup::default() }));
            let file = InFile::of(&p).unwrap().unwrap();
            assert_eq!(file.travel(safe), widest + safe);
            let built = file_of(&p);
            let text = text_of(&built, widest + safe);
            let highest = text.segments.iter().map(|s| s.to[2]).fold(0.0, f64::max);
            assert_eq!(highest, widest + safe);
            assert!(built.gcode.contains(&format!("\nG0 A0.000\nG0 X{:.3}\nG0 Z{:.3}\nG0 Y{:.3}\n", text.segments[0].from[0], widest + safe, text.segments[0].from[1])), "{}", built.gcode);
        }
    }
    // Sizes typed for the machine, and a diagonal that is no round number:
    // never lower than it is.
    let mut p = sized_bar(44.03, 16.02, true);
    p.machine.axis = Some(MachineAxis { chuck_diameter: Some(20.0), tailstock_diameter: Some(46.0), ..p.machine.axis.unwrap() });
    let over = InFile::of(&p).unwrap().unwrap().travel(3.0) - 3.0 - 44.03f64.hypot(16.02) / 2.0;
    assert!((0.0..0.001).contains(&over), "{over}");
}

/// No rapid goes across lower than the height of travel, lying flat and
/// standing: from step to step it is the file's, the highest of its steps',
/// and from one shape to the next within a step the step's own. With a step
/// that travels higher the bar is turned at its height.
#[test]
fn no_rapid_goes_across_below_the_height_of_travel() {
    let mut top = pocket("top", DRAWN, 4.0);
    top.region_ids = vec![DRAWN, UNDER, WIDE];
    let mut back = pocket("back", BACK, 9.0);
    for higher in [false, true] {
        if higher {
            back.setup = Some(Setup { safe_height: 12.0, ..Setup::default() });
        }
        let p = turned_bar(vec![top.clone(), to("t90", 90.0), back.clone(), pocket("deeper", BACK, 11.0), to("t0", 0.0), pocket("again", DRAWN, 5.0)]);
        let highest = if higher { UP + 7.0 } else { UP };
        let file = file_of(&p);
        let text = text_of(&file, highest);
        let across: Vec<&Segment> = text.segments.iter().filter(|s| s.rapid && s.from[..2] != s.to[..2]).collect();
        assert!(across.len() >= 4, "{}", across.len());
        assert!(across.iter().all(|s| s.from[2] == s.to[2]), "{across:?}");
        let line_of = |k: usize| file.gcode.lines().position(|l| l.starts_with(&format!("(Step {k}: "))).unwrap() as u32 + 1;
        for (k, own) in [UP, highest, UP, UP].into_iter().enumerate() {
            let to = if k < 3 { line_of(k + 2) } else { u32::MAX };
            let mine: Vec<f64> = across.iter().filter(|s| s.line > line_of(k + 1) && s.line < to).map(|s| s.from[2]).collect();
            // The first step comes from the change of tool, over a place not
            // known; each after it from the step before.
            let (between, within) = mine.split_at(usize::from(k > 0));
            assert!(between.iter().all(|z| *z == highest) && within.iter().all(|z| *z == own), "{k}: {mine:?}");
            assert!(k == 0 || between.len() == 1, "{k}: {mine:?}");
            assert!(k > 0 || within.len() >= 2, "{mine:?}");
        }
        assert_eq!(text.turns.len(), 3);
        for id in ["top", "back", "deeper", "again"] {
            let height = if id == "back" { highest } else { UP };
            let own = text_of(&build(&p, id, Part::Pocket).unwrap(), height);
            assert!(own.segments.iter().filter(|s| s.rapid && s.from[..2] != s.to[..2]).all(|s| s.from[2] == height && s.to[2] == height), "{id}");
        }
        assert_eq!(file.gcode, file_of(&p).gcode);
    }
}

/// How much is in the chuck has no default and is never taken as 0: a step
/// that cuts is refused in a line that names it, a turn is not.
#[test]
fn a_step_is_refused_while_how_much_is_in_the_chuck_is_not_said() {
    let mut p = turned_bar(two_sides());
    let file = file_of(&p);
    p.base.held = Held::Axis(Bar::default());
    p.validate().unwrap();
    assert!(IN_CHUCK.starts_with("How much of the bar is in the chuck is not said") && !IN_CHUCK.contains('\n'));
    let said: Vec<Vec<String>> = (0..3).map(|at| refusals(&p, at)).collect();
    assert_eq!(said, [vec![IN_CHUCK.to_string()], Vec::new(), vec![IN_CHUCK.to_string()]]);
    assert_eq!(build(&p, "back", Part::Pocket).unwrap_err(), [IN_CHUCK]);
    assert_eq!(InFile::of(&p), Err(IN_CHUCK.to_string()));
    assert_eq!(join_at(&p, &[("top", &file)], &[0], 0, "stock").unwrap_err(), [IN_CHUCK]);
    let t = timeline(&p).unwrap();
    assert_eq!((t.steps[0].errors.clone(), t.steps[2].errors.clone()), (vec![IN_CHUCK.to_string()], vec![IN_CHUCK.to_string()]));
    assert!(t.steps[1].errors.is_empty() && t.files[0].built.is_none());
    // On the bed nothing of it is asked.
    p.base.held = Held::Bed;
    assert_eq!((InFile::of(&p), refusal(&p, 0)), (Ok(None), None));
}
