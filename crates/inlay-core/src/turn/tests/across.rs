//! A turn among the other steps of a list: an inlay whole on side 2, a
//! sawing and a facing on either side, a file of several steps, what a step
//! counts on being gone, and the cache when the turn changes.

use super::builds::{drawn_turned, turnings};
use super::*;
use crate::build::{build, build_combined_given, Part};
use crate::parts::Parts;
use crate::timeline::{timeline, timeline_with, Cache, Timeline};

/// A file's lines without its comments.
fn body(gcode: &str) -> Vec<&str> {
    gcode.lines().filter(|l| !l.starts_with('(')).collect()
}

fn glue_up(inlay: &str) -> crate::project::Step {
    step(&format!("glue {inlay}"), Vec::new(), Task::Glue { inlay_id: inlay.into() })
}

/// A flat inlay cut whole on side 2, its pocket, its insert and its glue-up
/// after a turn, is what it is with no turn on the drawing turned by hand:
/// the insert's file is the one that fits the pocket as it is cut, says no
/// side, and the insert seats in the pocket as it does there.
#[test]
fn a_flat_inlay_whole_on_side_two_fits_its_pocket_as_cut() {
    for (turns, flips) in turnings() {
        let mut p = crate::build::tests::project();
        let inlay = p.steps[0].clone();
        p.steps = vec![inlay.clone(), glue_up("j")];
        let by_hand = drawn_turned(&p, flips);
        p.steps = turns;
        p.steps.extend([inlay, glue_up("j")]);
        for part in [Part::Pocket, Part::Plug] {
            let (a, b) = (build(&p, "j", part).unwrap(), build(&by_hand, "j", part).unwrap());
            assert_eq!(body(&a.gcode), body(&b.gcode), "{flips:?} {part:?}");
            assert_eq!(a.flat_fit, b.flat_fit, "{flips:?} {part:?}");
            assert_eq!(a.file_name.contains("side"), part == Part::Pocket, "{}", a.file_name);
        }
        let (t, alone) = (timeline(&p).unwrap(), timeline(&by_hand).unwrap());
        let (glued, was) = (t.steps.last().unwrap(), alone.steps.last().unwrap());
        assert!(glued.errors.is_empty() && glued.problems.is_empty(), "{flips:?}: {:?} {:?}", glued.errors, glued.problems);
        let (seat, seated) = (glued.seat.unwrap(), was.seat.unwrap());
        assert!((seat.proud - seated.proud).abs() < 1e-6 && seat.proud.abs() < 0.02, "{flips:?}: {seat:?} {seated:?}");
        assert_eq!(t.snapshots.last().unwrap().heights, alone.snapshots.last().unwrap().heights, "{flips:?}");
    }
}

/// A sawing a turn stands between its glue-up and itself is refused, as the
/// glued piece lies on a side the sawing cannot reach, and is never said to
/// have nothing to saw off: also two turns on, with the face first up up
/// again as side 3, spun or as it first lay. So no sawing ever meets a
/// piece glued in on the side that is down.
#[test]
fn a_sawing_over_a_turn_is_refused_and_never_finds_nothing_to_saw() {
    for turns in [vec![Axis::Y], vec![Axis::X, Axis::Y], vec![Axis::Y, Axis::Y], vec![Axis::X, Axis::X]] {
        let mut p = crate::build::tests::backer_project();
        p.base.thickness = 6.0;
        p.steps.push(glue_up("j"));
        p.steps.push(step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave: 0.0 }));
        let before = timeline(&p).unwrap();
        assert!(before.steps[2].errors.is_empty() && before.steps[2].warnings.is_empty(), "{:?}", before.steps[2]);
        for (k, about) in turns.iter().enumerate() {
            p.steps.insert(2 + k, turn(&format!("t{k}"), *about));
        }
        let t = timeline(&p).unwrap();
        let saw = t.steps.last().unwrap();
        assert!(saw.errors.len() == 1 && saw.errors[0].starts_with("A turn stands between the pocket of \"Flat inlay 1\""), "{turns:?}: {:?}", saw.errors);
        assert!(saw.warnings.iter().all(|w| !w.contains("nothing to saw off")), "{turns:?}: {:?}", saw.warnings);
    }
}

/// A facing whose margin comes from the inlays on its shapes takes those of
/// its own side alone: on each side of a list with a turn and inlays on
/// both, its rectangle is the one it has with that side's inlay only.
#[test]
fn a_facing_takes_its_margin_from_the_inlays_of_its_own_side() {
    let facing = |id: &str| {
        step(
            id,
            vec![0, 1],
            Task::Facing {
                depth: 0.5,
                start_depth: 0.0,
                above: 0.0,
                above_auto: false,
                margin: 1.0,
                margin_auto: true,
                pattern: Pattern::Raster,
                direction: PassDirection::Longer,
                stop: Default::default(),
                stop_past: 0.0,
                tool_id: Some("t-endmill".into()),
            },
        )
    };
    let base = crate::build::tests::backer_project();
    let inlay = |id: &str, margin: f64| {
        let mut j = base.steps[0].clone();
        j.id = id.into();
        if let Task::Flat { insert_margin, .. } = &mut j.task {
            *insert_margin = margin;
        }
        j
    };
    let list = |steps: Vec<crate::project::Step>| Project { steps, ..base.clone() };
    let both = list(vec![inlay("one", 3.0), facing("f1"), turn("t", Axis::Y), inlay("two", 7.0), facing("f2")]);
    let first = list(vec![inlay("one", 3.0), facing("f1"), turn("t", Axis::Y), facing("f2")]);
    let second = list(vec![facing("f1"), turn("t", Axis::Y), inlay("two", 7.0), facing("f2")]);
    let rect = |p: &Project, id: &str| crate::build::facing_start(p, id).unwrap().0;
    assert_eq!(rect(&both, "f1"), rect(&first, "f1"));
    assert_eq!(rect(&both, "f2"), rect(&second, "f2"));
    assert_ne!(rect(&both, "f1"), rect(&both, "f2"), "the two margins differ");
    // Its file as well, and through the list.
    for (p, alone, id) in [(&both, &first, "f1"), (&both, &second, "f2")] {
        assert_eq!(build(p, id, Part::Pocket).unwrap().gcode, build(alone, id, Part::Pocket).unwrap().gcode, "{id}");
        let t = timeline(p).unwrap();
        let went = t.steps.iter().find(|s| s.step_id == id).unwrap();
        assert!(went.errors.is_empty(), "{id}: {:?}", went.errors);
    }
}

/// A file of several steps after a turn says the side in its name and its
/// header; of one step, it is that step's own file.
#[test]
fn a_file_of_steps_after_a_turn_says_the_side_as_one_step_does() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 1, 1.0), contour("c", 0, Vec::new())]);
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let both = build_combined_given(&p, &ids(&["b", "c"]), &Parts::none()).unwrap();
    // Both steps of the side's file: it is named as the stock's file is.
    assert_eq!(both.file_name, "Test-board-03-side-2-stock.cnc");
    assert!(both.gcode.contains("(Side 2 up, turned over about Y: the left edge is now on the right)"));
    let (one, alone) = (build_combined_given(&p, &ids(&["b"]), &Parts::none()).unwrap(), build(&p, "b", Part::Pocket).unwrap());
    assert_eq!(one.file_name, alone.file_name);
    assert_eq!(body(&one.gcode), body(&alone.gcode));
    assert!(one.gcode.contains("(Side 2 up,"));
    // Before the turn, the file of no turn but for the side, which it says
    // as the step's own file does.
    let first = build_combined_given(&p, &ids(&["a"]), &Parts::none()).unwrap();
    let none = build_combined_given(&board(vec![pocket("a", 0, 1.0)]), &ids(&["a"]), &Parts::none()).unwrap();
    assert_eq!(without_side_one(&first.gcode), none.gcode);
    assert_eq!((first.file_name.as_str(), none.file_name.as_str()), ("Test-board-01-side-1-a.cnc", "Test-board-01-a.cnc"));
    let own = build(&p, "a", Part::Pocket).unwrap();
    assert_eq!(own.file_name, first.file_name);
    assert_eq!(body(&own.gcode), body(&first.gcode));
    assert!(own.gcode.contains("\n(Side 1 up)\n") && first.gcode.contains("\n(Side 1 up)\n"));
}

/// The stocks and the files of a list taken through.
fn files_of(t: &Timeline) -> Vec<Option<(String, String)>> {
    t.files.iter().map(|f| f.built.as_ref().map(|b| (b.file_name.clone(), b.gcode.clone()))).collect()
}

/// A turn suppressed, taken out, and changed from about X to about Y, with
/// the cache warm from the list as it was: the stocks, the steps and the
/// files are what the list gives taken through anew; and so back again.
#[test]
fn a_turn_changed_with_a_warm_cache_gives_what_the_list_gives_anew() {
    let base = board(vec![pocket("a", 0, 2.82), turn("t", Axis::X), pocket("b", 0, 2.82), contour("c", 1, Vec::new())]);
    let mut suppressed = base.clone();
    suppressed.steps[1].suppressed = true;
    let mut removed = base.clone();
    removed.steps.remove(1);
    let mut about_y = base.clone();
    about_y.steps[1].task = Task::Turn(Turn::over(Axis::Y));
    for (name, p) in [("suppressed", &suppressed), ("removed", &removed), ("about Y", &about_y)] {
        let mut cache = Cache::default();
        timeline_with(&base, &mut cache, None).unwrap();
        let warm = timeline_with(p, &mut cache, None).unwrap();
        let anew = timeline_with(p, &mut Cache::default(), None).unwrap();
        assert_eq!(warm.snapshots, anew.snapshots, "{name}");
        assert_eq!(warm.steps, anew.steps, "{name}");
        assert_eq!(files_of(&warm), files_of(&anew), "{name}");
        // And back to the list as it was.
        let (back, first) = (timeline_with(&base, &mut cache, None).unwrap(), timeline_with(&base, &mut Cache::default(), None).unwrap());
        assert_eq!((&back.snapshots, &back.steps, files_of(&back)), (&first.snapshots, &first.steps, files_of(&first)), "{name}, back");
    }
    // Each is a list of its own: about Y the second pocket lies elsewhere.
    let (x, y) = (timeline(&base).unwrap(), timeline(&about_y).unwrap());
    assert_ne!(x.snapshots[3].heights, y.snapshots[3].heights);
}

/// A 2 mm end mill with cutting edges 4 mm long.
fn short_mill() -> crate::tools::Tool {
    use crate::tools::{CuttingSettings, Material, Tool, ToolKind};
    Tool {
        id: "t-short".into(),
        flute_length: Some(4.0),
        shank_diameter: 2.0,
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 800.0, 250.0, 0.8, 1.0)],
        ..Tool::new("Ø2×4", ToolKind::FlatEnd, 2.0)
    }
}

/// A contour 5 mm deep with a bit whose edges are 4 mm long, round a shape
/// inside the rectangle pocketed 2 mm deep, counts on that pocket: before a
/// turn its file says to run it after the pocket. With two turns between,
/// the face first up up again as side 3, as it first lay, the pocket is of
/// another side's run and done before the turns: nothing is said, and never
/// the turn, which takes nothing.
#[test]
fn what_a_step_counts_on_gone_is_never_said_of_a_turn() {
    let mut contour_in = contour("c", 3, Vec::new());
    if let Task::Contour { depth, tool_id, .. } = &mut contour_in.task {
        (*depth, *tool_id) = (Some(5.0), Some("t-short".into()));
    }
    let list = |steps: Vec<crate::project::Step>| {
        let mut p = board(steps);
        p.base.thickness = 8.0;
        p.tools.push(short_mill());
        let design = p.design.as_mut().unwrap();
        let mut inner = design.regions[0].clone();
        (inner.id, inner.outer) = (3, vec![[12.0, 10.0], [28.0, 10.0], [28.0, 20.0], [12.0, 20.0]]);
        design.regions.push(inner);
        p
    };
    let said = |t: &Timeline| -> Vec<String> {
        let went = t.steps.iter().find(|s| s.step_id == "c").unwrap();
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        let built = went.part.as_ref().unwrap().as_ref().as_ref().unwrap();
        built.before.iter().filter(|b| b.contains("counts on being gone")).cloned().collect()
    };
    let plain = timeline(&list(vec![pocket("outer", 0, 2.0), contour_in.clone()])).unwrap();
    assert_eq!(said(&plain), ["Run this after \"outer\" is done: it takes away material this file counts on being gone."]);
    let turned = timeline(&list(vec![pocket("outer", 0, 2.0), turn("t", Axis::Y), turn("u", Axis::Y), contour_in])).unwrap();
    assert_eq!(said(&turned), Vec::<String>::new());
}
