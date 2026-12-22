//! What a file on the axis says in words: its header, the lines before a
//! run and its name, and a file that is none to run.
//!
//! `run`'s bar is 60.04 long, 44.03 deep and 16.02 thick, 2 mm of it in the
//! chuck.

use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN};
use super::*;
use crate::build::{build, build_combined, Built, Part};
use crate::post::carvera::{comment_line, lint_on_axis, MAX_LINE_LENGTH};
use crate::project::{OriginX, OriginY, OriginZ, WorkOrigin};
use crate::timeline::{export, timeline, timeline_with, Cache};

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The file of the whole list.
fn whole(p: &Project) -> Built {
    let t = timeline(p).unwrap();
    assert!(t.files.len() == 1 && t.files[0].complete, "{:?}", t.files[0].errors);
    t.files[0].built.clone().unwrap()
}

/// The comments a file begins with.
fn header_of(built: &Built) -> Vec<&str> {
    built.gcode.lines().take_while(|line| line.starts_with('(')).collect()
}

/// The lines an A word stands on outside a comment, which is how the
/// Controller tells a file for the 4th axis: an A and a number, in what is
/// left of a line with what is between brackets taken out.
fn a_words(gcode: &str) -> Vec<&str> {
    let holds = |line: &&str| {
        let mut left = String::new();
        let mut rest = *line;
        while let Some((before, after)) = rest.split_once('(') {
            left += before;
            rest = after.split_once(')').map_or("", |(_, after)| after);
        }
        left += rest;
        let left = left.to_uppercase().replace(' ', "");
        left.match_indices('A').any(|(at, _)| left[at + 1..].starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)))
    };
    gcode.lines().filter(holds).collect()
}

/// `p` with the sign of its machine's A the other way.
fn other_sign(mut p: Project) -> Project {
    p.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    p
}

/// The whole header, as it is written.
#[test]
fn the_header_says_how_the_bar_is_held_and_each_side() {
    let p = turned_bar(all_round());
    let built = whole(&p);
    let header = header_of(&built);
    assert_eq!(
        header[2..],
        [
            "(X0 at the Controller point by the headstock, Y0 and Z0 on the axis)",
            "(For the 4th axis. A0 is the bar as it first lay, the face first up level)",
            "(Bar: rectangular, 60.04 mm long, 44.03 deep, 16.02 thick)",
            "(2 mm of it in the chuck, 58.04 mm out of the jaws)",
            "(Side 1: the bar at 0 degrees)",
            "(Side 2: the bar at 90 degrees)",
            "(Side 3: the bar at 180 degrees)",
            "(Side 4: the bar at 270 degrees)",
            "(Before a run, in this order)",
            "(Tick the Z probe in the Controller: it touches the module and puts Z0 on the axis.)",
            "(Set the origin for the 4th axis in the Controller with 0 and 0 typed: it opens with those of the last job.)",
            "(Clear any levelling kept in the machine.)",
            "(Have A0 set with the bar as it first lay, the face first up level.)",
        ]
    );
    assert!(header[1].starts_with("(T"), "{}", header[1]);
    assert_eq!(whole(&p).gcode, built.gcode);
    // Built alone or exported alone, a step says its one side.
    let sides = |built: &Built| header_of(built).into_iter().filter(|l| l.starts_with("(Side ")).map(str::to_string).collect::<Vec<_>>();
    for alone in [build(&p, "under", Part::Pocket).unwrap(), export(&p, &ids(&["under"]), &mut Cache::default()).unwrap()] {
        assert_eq!(sides(&alone), ["(Side 3: the bar at 180 degrees)"]);
    }
    assert_eq!(sides(&export(&p, &ids(&["back", "front"]), &mut Cache::default()).unwrap()), ["(Side 2: the bar at 90 degrees)", "(Side 4: the bar at 270 degrees)"]);
    // In a list with no turn too, and a side cut by two steps once.
    let still = whole(&turned_bar(vec![pocket("top", DRAWN, 4.0), pocket("deeper", DRAWN, 5.0)]));
    assert_eq!(sides(&still), ["(Side 1: the bar at 0 degrees)"]);
    assert_eq!(still.file_name, "Test-board-01-stock.cnc");
}

/// With the machine's A the other way the header says the A of the file, and
/// it is the one the file turns to.
#[test]
fn with_the_sign_the_other_way_the_header_says_the_a_of_the_file() {
    let built = whole(&other_sign(turned_bar(all_round())));
    let sides: Vec<&str> = header_of(&built).into_iter().filter(|l| l.starts_with("(Side ")).collect();
    assert_eq!(
        sides,
        [
            "(Side 1: the bar at 0 degrees)",
            "(Side 2: the bar at 90 degrees, A-90 in this file)",
            "(Side 3: the bar at 180 degrees, A-180 in this file)",
            "(Side 4: the bar at 270 degrees, A-270 in this file)",
        ]
    );
    assert_eq!(a_words(&built.gcode), ["G0 A0.000", "G0 A-90.000", "G0 A-180.000", "G0 A-270.000"]);
}

/// How much is in the chuck and how far the bar sticks out follow the bar,
/// and a round one is said by its diameter.
#[test]
fn the_header_says_the_bar_there_is() {
    let mut p = turned_bar(all_round());
    p.base.held = Held::Axis(Bar { in_chuck: Some(15.5), ..Bar::default() });
    assert!(header(&p, &[0]).contains(&"15.5 mm of it in the chuck, 44.54 mm out of the jaws".to_string()));
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), shape: BarShape::Round, ..Bar::default() });
    let said = header(&p, &[0]);
    assert!(said.contains(&"Bar: round, 60.04 mm long, 16.02 across".to_string()), "{said:?}");
    assert!(said.contains(&"0 mm of it in the chuck, 60.04 mm out of the jaws".to_string()), "{said:?}");
    p.base.held = Held::Bed;
    assert!(header(&p, &[0]).is_empty());
}

/// The words are held once, and stand in the file as they stand there.
#[test]
fn the_lines_before_a_run_are_short_and_written_as_they_are() {
    assert_eq!(BEFORE_RUN, [TICK_Z_PROBE, TYPE_ORIGIN, CLEAR_LEVELLING, SET_A0]);
    for line in BEFORE_RUN.into_iter().chain([KEEP_A0]) {
        assert_eq!(comment_line(line), format!("({line})"));
        assert!(!line.contains("wood"));
    }
    for (line, word) in [(TICK_Z_PROBE, "Z probe"), (TYPE_ORIGIN, "0 and 0"), (CLEAR_LEVELLING, "levelling"), (SET_A0, "A0"), (KEEP_A0, "A0")] {
        assert!(line.contains(word));
    }
}

/// The four come first, before what the steps themselves ask, once for the
/// file; nothing of the bed's is among them, wherever the stock's origin is.
#[test]
fn a_file_on_the_axis_asks_the_four_things_first_and_nothing_of_the_bed() {
    let mut steps = all_round();
    steps[0] = pocket("top", DRAWN, 16.02);
    for origin in [WorkOrigin::default(), WorkOrigin { x: OriginX::Right, y: OriginY::Middle, z: OriginZ::Bed }] {
        let mut p = turned_bar(steps.clone());
        p.base.origin = origin;
        let (file, alone) = (whole(&p), build(&p, "top", Part::Pocket).unwrap());
        for built in [&file, &alone] {
            assert_eq!(built.before[..4], BEFORE_RUN);
            // What the step asks is after them.
            assert_eq!(built.before.len(), 5, "{:?}", built.before);
            assert!(built.before[4].contains("goes down to its bottom"), "{:?}", built.before);
            for words in ["on the bed", "automatic", "exactly", "Check that", " thick"] {
                assert!(!built.before.iter().any(|line| line.contains(words)), "{words}: {:?}", built.before);
            }
        }
        // By hand the bed's are said, and none of the axis's.
        for went in &timeline(&by_hand(&p)).unwrap().files {
            let built = went.built.as_ref().unwrap();
            assert!(!built.before.iter().any(|line| line == KEEP_A0 || BEFORE_RUN.contains(&line.as_str())));
            assert_eq!(built.before.iter().any(|line| line.contains("Z0 is on the bed")), origin.z == OriginZ::Bed);
        }
    }
}

/// A file that does not begin at the list's first cut says that A0 must be
/// where it was, once, in the header too. The first that counts is the first
/// that cuts and is not suppressed.
#[test]
fn a_file_that_does_not_begin_the_list_keeps_a0() {
    let mut steps = vec![to("t0", 0.0)];
    steps.extend(all_round());
    steps.insert(4, pocket("deeper", BACK, 11.0));
    let mut p = turned_bar(steps);
    let keeps = |built: &Built| {
        assert_eq!(built.before[..4], BEFORE_RUN);
        let said = built.before.iter().filter(|line| line.contains(KEEP_A0)).count();
        let header = header_of(built);
        assert_eq!(header.iter().filter(|line| line.contains(KEEP_A0)).count(), said);
        if said > 0 {
            assert_eq!((built.before[4].as_str(), header.last().unwrap().trim_matches(['(', ')'])), (KEEP_A0, KEEP_A0));
        }
        assert!(said <= 1);
        said == 1
    };
    let picked = |p: &Project, names: &[&str]| export(p, &ids(names), &mut Cache::default()).unwrap();
    assert!(!keeps(&whole(&p)));
    assert!(!keeps(&build(&p, "top", Part::Pocket).unwrap()) && !keeps(&picked(&p, &["top"])) && !keeps(&picked(&p, &["top", "front"])));
    for id in ["back", "deeper", "under", "front"] {
        assert!(keeps(&build(&p, id, Part::Pocket).unwrap()) && keeps(&picked(&p, &[id])), "{id}");
    }
    assert!(keeps(&picked(&p, &["back", "front"])) && keeps(&build_combined(&p, &ids(&["back", "deeper"])).unwrap()));
    p.steps[1].suppressed = true;
    assert!(!keeps(&build(&p, "back", Part::Pocket).unwrap()) && !keeps(&whole(&p)));
    assert!(keeps(&build(&p, "deeper", Part::Pocket).unwrap()));
}

/// A step kept from the last time says what a fresh one says, when the step
/// before it comes or goes.
#[test]
fn no_old_word_is_kept_when_the_first_cut_changes() {
    let steps = vec![pocket("top", DRAWN, 4.0), pocket("deeper", DRAWN, 6.0), to("t90", 90.0), pocket("back", BACK, 9.0)];
    let on = turned_bar(steps);
    let mut off = on.clone();
    off.steps[0].suppressed = true;
    let mut cache = Cache::default();
    for p in [&on, &off, &on, &other_sign(on.clone()), &off] {
        let (kept, fresh) = (timeline_with(p, &mut cache, None).unwrap(), timeline(p).unwrap());
        assert!(kept.steps == fresh.steps && kept.files == fresh.files);
        let own = kept.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap();
        assert_eq!(own.before.contains(&KEEP_A0.to_string()), !p.steps[0].suppressed);
    }
}

/// With names as long as they come, and holding what looks like an A word,
/// no line is longer than the firmware takes, and the A words outside a
/// comment are the turns alone.
#[test]
fn no_name_makes_a_line_too_long_or_an_a_word() {
    let mut p = other_sign(turned_bar(all_round()));
    let long = "A-90 (A1) G0 A45.000; (bar) A30 ".repeat(9);
    p.name = long.clone();
    p.tools.iter_mut().for_each(|tool| tool.name = long.clone());
    p.steps.iter_mut().for_each(|step| step.name = format!("{} {long}", step.id));
    for (built, turns) in [(whole(&p), 4), (build(&p, "back", Part::Pocket).unwrap(), 1)] {
        assert!(built.gcode.lines().all(|line| line.len() <= MAX_LINE_LENGTH));
        assert_eq!(lint_on_axis(&built.gcode), Vec::<String>::new());
        let found = a_words(&built.gcode);
        assert!(found.len() == turns && found.iter().all(|line| line.starts_with("G0 A")), "{found:?}");
        // The header's own lines are whole.
        assert!(built.gcode.contains(&comment_line(TYPE_ORIGIN)));
    }
    // What finds them finds one that is there.
    assert_eq!(a_words("(A90)\nG0 A90.000\n(x) A-5\n(A1\nG0 X1.000 A.5\nM5"), ["G0 A90.000", "(x) A-5", "G0 X1.000 A.5"]);
}

#[test]
fn a_file_is_named_by_a_side_where_all_its_steps_are_cut_from_it() {
    let mut steps = all_round();
    steps.insert(3, pocket("deeper", BACK, 11.0));
    let p = turned_bar(steps);
    let name = |names: &[&str]| export(&p, &ids(names), &mut Cache::default()).unwrap().file_name;
    assert_eq!(whole(&p).file_name, "Test-board-01-stock.cnc");
    assert_eq!(name(&["back", "deeper"]), "Test-board-03-side-2-back-and-1-more.cnc");
    assert_eq!(name(&["back"]), "Test-board-03-side-2-back.cnc");
    assert_eq!(name(&["back", "under"]), "Test-board-03-back-and-1-more.cnc");
    // The list cut from side 2 alone.
    let second = whole(&turned_bar(vec![to("t90", 90.0), pocket("back", BACK, 9.0), pocket("deeper", BACK, 11.0)]));
    assert_eq!(second.file_name, "Test-board-02-side-2-stock.cnc");
}

/// X0 is a place on the machine: a cut further from it than the machine
/// travels is refused, though the file spans no more than it did. On the bed
/// the same moves pass, wherever the board lies.
#[test]
fn a_cut_further_from_the_axis_s_zero_than_the_machine_travels_is_refused() {
    let steps = vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)];
    let mut p = turned_bar(steps);
    let at = |p: &mut Project, jaws: f64| p.machine.axis.as_mut().unwrap().jaws_face = Some(jaws);
    let refused = |p: &Project| {
        let t = timeline(p).unwrap();
        assert!(t.files[0].built.is_none() || !t.files[0].complete);
        build(p, "back", Part::Pocket).unwrap_err()
    };
    p.machine.travel = [300.0, 200.0];
    whole(&p);
    // The back's pocket ends at 39 along the bar, less the tool's radius.
    let end = 39.0 - 2.0 - p.tools[0].diameter / 2.0;
    at(&mut p, 299.0 - end);
    build(&p, "back", Part::Pocket).unwrap();
    at(&mut p, 302.0 - end);
    let said = refused(&p);
    assert!(said.len() == 1 && said[0].contains("mm in X from the Controller's point by the headstock, further than") && said[0].contains("(300 mm)"), "{said:?}");
    build(&by_hand(&p), "back", Part::Pocket).unwrap();
    // And across, from the axis: a shape 14 to 20 mm off it, spanning 6.
    at(&mut p, 44.0);
    p.design.as_mut().unwrap().regions[0].outer = vec![[8.0, 2.0], [21.0, 2.5], [24.0, 7.0], [12.0, 8.0]];
    p.machine.travel = [300.0, 15.0];
    let said = build(&p, "top", Part::Pocket).unwrap_err();
    assert!(said.len() == 1 && said[0].contains("mm in Y from the 4th axis, further than"), "{said:?}");
    build(&by_hand(&p), "top", Part::Pocket).unwrap();
}

/// A file that puts a tool in and cuts nothing is one the Controller sends no
/// Z probe for.
#[test]
fn a_file_that_cuts_nothing_is_past_the_machine() {
    let p = turned_bar(all_round());
    let built = build(&p, "top", Part::Pocket).unwrap();
    let mut read = built.interpreted.clone();
    let zero = InFile::of(&p).unwrap().unwrap().zero([60.04, 44.03, 16.02]);
    assert_eq!(past_the_machine(&read, zero, &p.machine, "pocket"), None);
    read.segments.retain(|s| s.rapid);
    assert!(past_the_machine(&read, zero, &p.machine, "pocket").unwrap().contains("cuts nothing"));
}

/// A step that finds nothing to cut has no A in its file. Picked alone it is
/// refused, where on the bed it is a file that does nothing; among others it
/// is passed.
#[test]
fn a_file_with_no_a_word_is_not_exported() {
    let mut left = pocket("left", DRAWN, 4.0);
    let Task::Pocket { rest, .. } = &mut left.task else { panic!() };
    *rest = true;
    let p = turned_bar(vec![pocket("top", DRAWN, 4.0), left, to("t90", 90.0), pocket("back", BACK, 9.0)]);
    let t = timeline(&p).unwrap();
    assert!(t.steps.iter().all(|went| went.errors.is_empty()) && t.files[0].complete);
    let own = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap();
    assert!(a_words(&own.gcode).is_empty());
    assert_eq!(export(&p, &ids(&["left"]), &mut Cache::default()).unwrap_err(), [NOTHING_TO_RUN]);
    assert_eq!(a_words(&export(&p, &ids(&["left", "back"]), &mut Cache::default()).unwrap().gcode), ["G0 A90.000"]);
    assert!(export(&by_hand(&p), &ids(&["left"]), &mut Cache::default()).is_ok());
}
