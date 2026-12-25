//! The moves of a file on the axis in the machine's coordinates, read from its
//! text alone: before each change of tool and before the `G28` at the end Y
//! alone to the back at the height of travel, beside the free stretch of the
//! bar, and the tool up there, with nothing between; before the first tool up
//! and then back; and after a change along the back in X alone, to the height
//! of travel in Z alone and straight out in Y alone.
//!
//! [`goes_back`] asks it of any file; every file of `rapids` is put to it too.

use super::places::HELD;
use super::rapids_drawn::{drawn, of_kind, KINDS, NARROW, ROUND};
use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN};
use super::second_chuck::in_second;
use super::slant::facing;
use super::slant_tied::{drilling, held, hole, tied, with, Way, PLAIN};
use super::*;
use crate::build::{build, Built, Part};
use crate::timeline::{export, timeline, Cache};
use crate::turn::tests::flat::{turn_to, BAR};

/// The lines a file goes to the back by, where that is 20 mm behind the
/// machine's Y0.
const UP: &str = "G53 G0 Z-3.000";
const STRAIGHT: &str = "G53 G0 Y-20.000";

/// The one number of a line that is `G0` and `letter` alone.
fn alone(line: Option<&&str>, letter: char) -> Option<f64> {
    line?.strip_prefix("G0 ")?.strip_prefix(letter)?.parse().ok()
}

/// The height a file crosses over the bar at, a Z of it: the first it says.
pub(crate) fn height_of(gcode: &str) -> f64 {
    gcode.lines().find_map(|line| alone(Some(&line), 'Z')).unwrap()
}

/// What is wrong with how `built`, a file of `p`, goes to the back and comes
/// from it; and how often it goes there.
pub(in crate::axis::tests) fn goes_back(p: &Project, built: &Built) -> Result<usize, String> {
    let lines: Vec<&str> = built.gcode.lines().collect();
    let leaves: Vec<usize> = (0..lines.len()).filter(|&at| lines[at].starts_with("M6 ") || lines[at].contains("G28")).collect();
    let end = lines.len() - 2;
    if lines[end..] != ["G28", "M30"] || leaves.last() != Some(&end) || lines.iter().filter(|l| l.contains("G28")).count() != 1 {
        return Err("it does not end with its one G28 and M30".into());
    }
    if lines.iter().filter(|line| line.contains("G53")).count() != 2 * leaves.len() {
        return Err("a move in the machine's coordinates that goes nowhere".into());
    }
    // Where the walls stand, an X of the file.
    let bar = p.base.held.bar().unwrap();
    let axis = p.machine.axis.unwrap();
    let from = axis.jaws_face.unwrap_or(44.0) - bar.in_chuck.unwrap();
    let to = from + p.design.as_ref().unwrap().placed_size().0 - bar.in_far_chuck.unwrap_or(0.0);
    let (low, high) = (from + bar.in_chuck.unwrap(), if bar.tailstock { to } else { f64::INFINITY });
    let beside = |x: f64, number: u32| {
        let tool = &built.program.tools.iter().find(|t| t.number == number).unwrap().tool;
        let wide = tool.diameter.max(tool.shank_diameter).max(tool.neck_diameter.unwrap_or(0.0)).max(p.machine.holder_diameter.unwrap());
        let off = wide / 2.0 + axis.clearance.unwrap_or(2.0) - 0.002;
        x >= low + off && x <= high - off
    };
    // The tool in the spindle, the X and the Z the file last said with it, and
    // the one height it goes over the bar at.
    let mut said: Option<(u32, f64)> = None;
    let (mut height, mut travel): (Option<&str>, Option<&str>) = (None, None);
    let mut tool = 0;
    for (at, line) in lines.iter().enumerate() {
        let fail = |why: &str| Err(format!("line {}, {line}: {why}", at + 1));
        if leaves.contains(&at) {
            if lines[at - 2..at] != if said.is_some() { [STRAIGHT, UP] } else { [UP, STRAIGHT] } {
                return fail("not right after the tool goes straight back and up there");
            }
            if let Some((tool, x)) = said {
                if height != travel {
                    return fail("back at another height than that of travel");
                }
                if !beside(x, tool) {
                    return fail("back from a place that is not beside the free stretch");
                }
            }
            said = None;
        }
        if let Some(number) = line.strip_prefix("M6 T") {
            tool = number.parse().unwrap();
            let mut after = lines[at + 1..].iter().filter(|l| l.starts_with('G'));
            if after.next().is_none_or(|l| !l.starts_with("G0 A")) {
                return fail("the bar is not turned first");
            }
            let (x, down) = (alone(after.next(), 'X'), after.next());
            if alone(down, 'Z').is_none() || alone(after.next(), 'Y').is_none() || x.is_none_or(|x| !beside(x, tool)) {
                return fail("it does not come out along the back, down there and straight beside the free stretch");
            }
            let down = down.and_then(|line| line.strip_prefix("G0 Z"));
            if *travel.get_or_insert(down.unwrap()) != down.unwrap() {
                return fail("out at another height than before");
            }
        } else if let Some(x) = line.split(' ').skip(1).find_map(|word| word.strip_prefix('X')).filter(|_| !line.starts_with('(')) {
            said = Some((tool, x.parse().unwrap()));
        }
        if !line.starts_with('(') && !line.contains("G53") {
            height = line.split(' ').skip(1).find_map(|word| word.strip_prefix('Z')).or(height);
        }
    }
    Ok(leaves.len())
}

fn asked(p: &Project, built: &Built, what: &str) -> usize {
    goes_back(p, built).unwrap_or_else(|why| panic!("{what}: {why}\n{}", built.gcode))
}

/// The list all round with the pocket of the back cut by a small bit first.
fn with_two_tools() -> Project {
    let mut p = turned_bar(all_round());
    p.tools.push(crate::tools::Tool { id: "t-small".into(), name: "Small".into(), diameter: 2.0, ..p.tools[0].clone() });
    let back = p.steps.iter_mut().find(|s| s.region_ids == [BACK]).unwrap();
    let Task::Pocket { clearing_tool_ids, .. } = &mut back.task else { panic!() };
    clearing_tool_ids.push("t-small".into());
    p
}

/// Every kind of step, alone, on a bar flat and round.
#[test]
fn a_file_of_any_kind_of_step_goes_to_the_back_before_each_change_and_its_end() {
    for section in [NARROW, ROUND] {
        for kind in KINDS {
            let p = drawn(section, false, 60.0, vec![to("t", 180.0), of_kind(kind)]);
            let built = build(&p, kind, Part::Pocket).unwrap();
            assert_eq!(asked(&p, &built, kind), built.interpreted.tool_changes.len() + 1);
            assert_eq!(built.gcode, build(&p, kind, Part::Pocket).unwrap().gcode);
        }
    }
}

/// The text of a file from one end to the other: what it says between its cuts
/// and a change of tool, and after its last cut.
#[test]
fn the_lines_at_a_change_of_tool_and_at_the_end_are_these() {
    let p = with_two_tools();
    let built = build(&p, "back", Part::Pocket).unwrap();
    let lines: Vec<&str> = built.gcode.lines().collect();
    let second = lines.iter().rposition(|line| line.starts_with("M6 ")).unwrap();
    assert!(lines[second - 4].starts_with("G0 Z28.427"), "{:?}", lines[second - 4]);
    assert_eq!(lines[second - 3..second], ["M5", STRAIGHT, UP]);
    assert!(lines[second + 1].ends_with(" M3") && lines[second + 2] == "G0 A90.000", "{:?}", &lines[second..second + 7]);
    assert!(lines[second + 3].starts_with("G0 X") && lines[second + 4] == "G0 Z28.427" && lines[second + 5].starts_with("G0 Y"));
    assert_eq!(lines[lines.len() - 6..], ["G0 Z28.427", "M5", STRAIGHT, UP, "G28", "M30"]);
    // Before the first tool too, straight after the header.
    let first = lines.iter().position(|line| line.starts_with("M6 ")).unwrap();
    assert_eq!(lines[first - 3..first], ["G21", UP, STRAIGHT]);
}

/// At every quarter with two tools, alone, joined as the list and exported of
/// some of its steps, the machine's A the one way and the other.
#[test]
fn a_file_of_several_sides_and_tools_goes_to_the_back_each_time() {
    let p = with_two_tools();
    let mut other = p.clone();
    other.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    for p in [&p, &other] {
        for id in ["top", "back", "under", "front"] {
            let built = build(p, id, Part::Pocket).unwrap();
            assert_eq!(asked(p, &built, id), if id == "back" { 3 } else { 2 });
        }
        let whole = |p: &Project| timeline(p).unwrap().files[0].built.clone().unwrap();
        let built = whole(p);
        assert_eq!(asked(p, &built, "the list"), built.interpreted.tool_changes.len() + 1);
        assert!(built.interpreted.tool_changes.len() > 2);
        assert_eq!(built.gcode, whole(p).gcode);
        let some = export(p, &["back".to_string(), "front".to_string()], &mut Cache::default()).unwrap();
        asked(p, &some, "exported");
    }
}

/// At a slant: a drilling, a pocket on a part's shape and a facing from wall to
/// wall, alone and joined, the bar between two chucks or its end free.
#[test]
fn a_file_at_a_slant_goes_to_the_back() {
    for degrees in [30.0, 212.5] {
        let p = held(Way { degrees, at: [20.0, 12.0], lift: 7.0, ..PLAIN }, BAR);
        let hole = hole(&p);
        let p = with(&p, vec![turn_to("t", degrees), drilling(&p), tied(pocket("pocket", hole, 1.0)), turn_to("u", 101.5), facing("f", 1.0)]);
        for p in [p.clone(), in_second(p, 10.0)] {
            for id in ["drill", "pocket", "f"] {
                asked(&p, &build(&p, id, Part::Pocket).unwrap(), &format!("{id} {degrees}"));
            }
            let t = timeline(&p).unwrap();
            let built = t.files[0].built.as_ref().unwrap_or_else(|| panic!("{:?}", t.files[0].errors));
            asked(&p, built, &format!("joined {degrees}"));
        }
    }
}

/// What [`goes_back`] is there to find, it finds.
#[test]
fn a_file_that_does_not_go_to_the_back_is_found() {
    let p = with_two_tools();
    let built = build(&p, "back", Part::Pocket).unwrap();
    let with = |from: &str, to: &str| {
        assert!(built.gcode.contains(from), "{from}");
        goes_back(&p, &Built { gcode: built.gcode.replacen(from, to, 1), ..built.clone() })
    };
    assert_eq!(goes_back(&p, &built), Ok(3));
    let (first, both) = (format!("{UP}\n{STRAIGHT}\n"), format!("{STRAIGHT}\n{UP}\n"));
    let x = built.interpreted.crossings[0].x + 42.0;
    for (from, to) in [
        (first.as_str(), String::new()),
        (first.as_str(), both.clone()),
        (both.as_str(), String::new()),
        (both.as_str(), first.clone()),
        ("G0 Z28.427\nM5\n", "G0 Z28.426\nM5\n".into()),
        ("G0 Z28.427\nG0 Y", "G0 Z28.426\nG0 Y".into()),
        (STRAIGHT, format!("{STRAIGHT}\nG4 S1")),
        ("G28\n", "G28\nG28\n".into()),
        (&format!("G0 X{x:.3}\n"), format!("G0 X{:.3}\n", 44.0 + 3.0)),
    ] {
        assert!(with(from, &to).is_err(), "{from}");
    }
    // Turned over the bar at its end, X changed past a wall.
    let last = built.gcode.rfind("M5\n").unwrap();
    let gcode = format!("{}G0 X46.000\n{}", &built.gcode[..last], &built.gcode[last..]);
    assert!(goes_back(&p, &Built { gcode, ..built.clone() }).unwrap_err().contains("beside the free stretch"));
}

/// The same lists turned by hand on the bed say none of it.
#[test]
fn a_file_on_the_bed_says_nothing_of_the_back() {
    let bed = by_hand(&with_two_tools());
    let mut axis_typed = bed.clone();
    axis_typed.machine.axis.as_mut().unwrap().back_y = None;
    let texts = |p: &Project| timeline(p).unwrap().files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect::<Vec<_>>();
    let files = texts(&bed);
    assert!(files.iter().all(|text| !text.contains("G53") && text.ends_with("M5\nG28\nM30\n") && text.contains("G54")));
    assert_eq!(files, texts(&axis_typed));
}

/// The back is asked for by no step: left out it is the default's
/// (`defaults`), and how far the axis lies below the collet is asked still.
#[test]
fn the_back_is_written_as_it_is_typed() {
    let mut p = turned_bar(vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)]);
    let mut none = p.clone();
    none.machine.axis.as_mut().unwrap().back_y = None;
    assert!((0..3).all(|at| refusal(&none, at).is_none()));
    none.machine.axis.as_mut().unwrap().axis_below_top = None;
    assert_eq!(refusal(&none, 0).as_deref(), Some(AXIS_BELOW_TOP));
    // Typed, 0 too, it is written as it is, to three places.
    for (y, line) in [(0.0, "G53 G0 Y0.000"), (-0.0, "G53 G0 Y0.000"), (-17.25, "G53 G0 Y-17.250"), (-1000.0, "G53 G0 Y-1000.000")] {
        p.machine.axis.as_mut().unwrap().back_y = Some(y);
        p.validate().unwrap();
        let built = build(&p, "back", Part::Pocket).unwrap();
        assert_eq!(built.gcode.lines().filter(|l| *l == line).count(), 2, "{y}");
    }
}

/// What the check every file goes through says of one whose only move is back
/// over the bar from within the chuck's wall.
fn built_past_a_wall(p: &Project, places: Places) -> Vec<String> {
    let tools = [crate::toolpath::ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let crossings = vec![crate::gcode::Crossing { x: HELD - 5.0, z: 20.0, tool: 1, line: 9 }];
    let read = crate::gcode::Interpreted { crossings, ..Default::default() };
    crate::build::kept_off(&mut String::new(), &read, &tools, &p.machine, 16.02, false, Some(&places)).unwrap_err()
}

/// A move back that is not beside the free stretch is refused by the wall's
/// own line, though every other move of a file is clear. No file makes one: the
/// X of each is where a segment ended or the next begins, which the wall holds
/// already, so the refusal is asked here of moves made up.
#[test]
fn a_move_back_from_over_what_holds_the_bar_is_refused() {
    let p = {
        let mut p = in_second(with_two_tools(), 10.0);
        p.base.held.bar_mut().unwrap().in_chuck = Some(HELD);
        p
    };
    let size = crate::turn::tests::edges::SIZE;
    let places = Places::of(&p, size).unwrap().unwrap();
    let tools = [crate::toolpath::ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let z = super::run::UP - size[2] / 2.0;
    let at = |x: f64| places.too_near(&places.crossed(&[crate::gcode::Crossing { x, z, tool: 1, line: 9 }]), &tools);
    assert_eq!(at(size[0] / 2.0), Vec::<String>::new());
    let name = &p.tools[0].name;
    assert_eq!(at(HELD - 5.0), [super::wall::line("", name, "the chuck's jaws", "3.59")]);
    assert_eq!(at(HELD + 3.0), [super::wall::near("", name, "the chuck's jaws", "3.59")]);
    assert_eq!(at(size[0] - 10.0), [super::wall::line("", name, "the second chuck's jaws", "3.59")]);
    // Every one of a file is where one of its segments ends or begins.
    let past = built_past_a_wall(&p, places);
    assert_eq!(past, [super::wall::line("", name, "the chuck's jaws", "3.59")]);
    let mut p = p;
    p.base.held.bar_mut().unwrap().in_chuck = Some(2.0);
    p.base.held.bar_mut().unwrap().in_far_chuck = Some(0.0);
    let built = timeline(&p).unwrap().files[0].built.clone().unwrap();
    assert_eq!(built.interpreted.crossings.len(), 2 * built.interpreted.tool_changes.len());
    for at in &built.interpreted.crossings {
        let near = |s: &crate::gcode::Segment| s.tool == at.tool && (s.from[0] == at.x || s.to[0] == at.x);
        assert!(built.interpreted.segments.iter().any(near), "{at:?}");
    }
}
