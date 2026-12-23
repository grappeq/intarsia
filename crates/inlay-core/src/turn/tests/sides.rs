//! A side by its number: counted by the turns that count, said alike in the
//! headers, the files' names and what the page reads, apart from which face
//! of the material is up.

use super::*;
use crate::build::{build, build_combined, Part};
use crate::timeline::{listed_part, timeline, timeline_with, Cache, Timeline};

/// The stock's height at a point as the material lies, after entry `at`.
fn height(t: &Timeline, at: usize, [x, y]: [f64; 2]) -> f32 {
    let shot = &t.snapshots[at + 1];
    shot.heights[(y / t.cell) as usize * t.nx + (x / t.cell) as usize]
}

/// Where a point of the drawing lies at step `at`.
fn lying(p: &Project, at: usize, point: [f64; 2]) -> [f64; 2] {
    lies(p)[at].plan_point(point, 60.0, 40.0)
}

/// The names and the texts of a list's files.
fn files_of(t: &Timeline) -> Vec<Option<(String, String)>> {
    t.files.iter().map(|f| f.built.as_ref().map(|b| (b.file_name.clone(), b.gcode.clone()))).collect()
}

/// The L pocketed from the top, then about X, about Y and about X again,
/// a pocket on each side between.
fn four_sides() -> Project {
    board(vec![
        pocket("a", 1, 2.0),
        turn("t1", Axis::X),
        pocket("b", 0, 1.0),
        turn("t2", Axis::Y),
        pocket("c", 0, 0.5),
        turn("t3", Axis::X),
        pocket("d", 1, 1.0),
    ])
}

/// About X, about Y and about X again make sides 1, 2, 3 and 4, though the
/// face first up is up on the first and the third: each file says its side
/// in its name and its header, as each step's own file and a file of it
/// joined alone do, and the page reads the same numbers with the face up.
#[test]
fn three_turns_make_four_sides_in_headers_names_and_for_the_page() {
    let p = four_sides();
    let t = timeline(&p).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    let said = [
        ("a", "Test-board-01-side-1-a.cnc", "(Side 1 up)"),
        ("b", "Test-board-03-side-2-b.cnc", "(Side 2 up, turned over about X: the front edge is now at the back)"),
        ("c", "Test-board-05-side-3-c.cnc", "(Side 3 up, spun half round: the left edge is now on the right, the front edge at the back)"),
        ("d", "Test-board-07-side-4-d.cnc", "(Side 4 up, turned over about Y: the left edge is now on the right)"),
    ];
    assert_eq!(t.files.len(), 4);
    for (file, (id, name, line)) in t.files.iter().zip(said) {
        let built = file.built.as_ref().unwrap();
        assert_eq!(built.file_name, name);
        let header: Vec<&str> = built.gcode.lines().take_while(|l| l.starts_with('(')).collect();
        assert!(header.contains(&line), "{line} not in {header:?}");
        assert_eq!(header.iter().filter(|l| l.contains("Side ")).count(), 1, "{header:?}");
        let own = build(&p, id, Part::Pocket).unwrap();
        assert_eq!(own.file_name, name);
        assert!(own.gcode.contains(line), "{id}");
        let joined = build_combined(&p, &[id.to_string()]).unwrap();
        assert_eq!(joined.file_name, name);
        assert!(joined.gcode.contains(line), "{id}");
    }
    // Only the first side says nothing of a turn.
    let first = t.files[0].built.as_ref().unwrap();
    assert!(!first.gcode.contains("as it lies") && !first.gcode.contains("Its depths count"));
    // What the page reads.
    let sides = step_sides(&p);
    let numbers: Vec<usize> = sides.iter().map(|s| s.side).collect();
    assert_eq!(numbers, vec![1, 2, 2, 3, 3, 4, 4]);
    assert_eq!(numbers, side_numbers(&p));
    let names: Vec<&str> = sides.iter().map(|s| s.side_name.as_str()).collect();
    assert_eq!(names, vec!["side 1", "side 2", "side 2", "side 3", "side 3", "side 4", "side 4"]);
    let faces: Vec<Face> = sides.iter().map(|s| s.face.unwrap()).collect();
    use Face::{Bottom, Top};
    assert_eq!(faces, vec![Top, Bottom, Bottom, Top, Top, Bottom, Bottom]);
}

/// The stock is kept by the face: on side 3 the L side 1 pocketed is there,
/// spun to where the material's place lies, and on side 4 the rectangle side
/// 2 pocketed, each as deep as it was cut.
#[test]
fn the_third_side_finds_the_cuts_of_the_first_and_the_fourth_those_of_the_second() {
    let p = four_sides();
    let t = timeline(&p).unwrap();
    // The L's upright, as drawn 40 to 47 across: on side 1, and on side 3.
    assert!((height(&t, 0, [43.5, 20.0]) + 2.0).abs() < 1e-3);
    let spun = lying(&p, 3, [43.5, 20.0]);
    assert!(spun[0] < 20.0 && spun[1] > 19.0, "{spun:?}");
    for at in [3, 4] {
        assert!((height(&t, at, spun) + 2.0).abs() < 1e-3, "after step {at}: {}", height(&t, at, spun));
    }
    // The rectangle, cut from side 2 about X: on side 4, where it lies.
    let on_two = lying(&p, 2, [20.0, 15.0]);
    assert!((height(&t, 2, on_two) + 1.0).abs() < 1e-3);
    let on_four = lying(&p, 5, [20.0, 15.0]);
    assert_ne!(on_two, on_four);
    assert!((height(&t, 5, on_four) + 1.0).abs() < 1e-3, "{}", height(&t, 5, on_four));
    // Side 3's own cut stands beside side 1's.
    assert!((height(&t, 4, lying(&p, 4, [20.0, 15.0])) + 0.5).abs() < 1e-3);
}

/// A suppressed turn does not count: the side after it is the one before
/// it, and the next turn that counts makes side 2. With only suppressed
/// turns, every file and name is that of the list with no turn.
#[test]
fn a_suppressed_turn_does_not_count() {
    let mut p = board(vec![pocket("a", 0, 1.0), turn("t1", Axis::X), pocket("b", 1, 1.0), turn("t2", Axis::Y), contour("c", 0, Vec::new())]);
    p.steps[1].suppressed = true;
    assert_eq!(side_numbers(&p), vec![1, 1, 1, 2, 2]);
    let t = timeline(&p).unwrap();
    let names: Vec<String> = t.files.iter().map(|f| f.built.as_ref().unwrap().file_name.clone()).collect();
    assert_eq!(names, ["Test-board-01-side-1-stock.cnc", "Test-board-05-side-2-c.cnc"]);
    assert!(t.files[1].built.as_ref().unwrap().gcode.contains("(Side 2 up, turned over about Y:"));
    // Both suppressed: the list of no turn, byte for byte.
    p.steps[3].suppressed = true;
    let none = board(vec![pocket("a", 0, 1.0), pocket("b", 1, 1.0), contour("c", 0, Vec::new())]);
    let (t, alone) = (timeline(&p).unwrap(), timeline(&none).unwrap());
    assert_eq!(files_of(&t), files_of(&alone));
    assert!(files_of(&t).iter().flatten().all(|(name, gcode)| !name.contains("side") && !gcode.contains("Side")));
    // A step's own file is numbered by its place, which the suppressed turns
    // keep: its text is the same, and its name says no side.
    for id in ["a", "b", "c"] {
        let (now, was) = (build(&p, id, Part::Pocket).unwrap(), build(&none, id, Part::Pocket).unwrap());
        assert_eq!(now.gcode, was.gcode, "{id}");
        assert!(!now.file_name.contains("side"), "{}", now.file_name);
    }
    assert_eq!(build(&p, "c", Part::Pocket).unwrap().file_name, "Test-board-05-c.cnc");
    assert!(step_sides(&p).iter().all(|s| s.side == 1 && s.face == Some(Face::Top)));
}

/// A turn added at the end of a list with the cache warm from it gives the
/// first side's files their side, the stock's files and each step's own, as
/// the list taken through anew does, and cuts nothing again; taken out
/// again, the side goes, as anew. A pocket of what is left, whose file the
/// list hands out, too.
#[test]
fn a_first_turn_added_or_taken_out_with_a_warm_cache_names_the_files_as_anew() {
    let mut rest = pocket("r", 0, 2.0);
    if let Task::Pocket { rest: r, .. } = &mut rest.task {
        *r = true;
    }
    let plain = board(vec![pocket("a", 0, 1.0), contour("c", 1, Vec::new())]);
    let with_rest = board(vec![pocket("a", 0, 1.0), rest, contour("c", 1, Vec::new())]);
    for base in [plain, with_rest] {
        let mut turned = base.clone();
        turned.steps.push(turn("t", Axis::Y));
        let mut cache = Cache::default();
        let was = timeline_with(&base, &mut cache, None).unwrap();
        assert!(files_of(&was).iter().flatten().all(|(name, gcode)| !name.contains("side") && !gcode.contains("Side")));
        let cuts = cache.cuts;
        let warm = timeline_with(&turned, &mut cache, None).unwrap();
        let anew = timeline_with(&turned, &mut Cache::default(), None).unwrap();
        assert_eq!(files_of(&warm), files_of(&anew));
        assert_eq!(warm.steps, anew.steps);
        assert_eq!(warm.snapshots, anew.snapshots);
        assert_eq!(warm.files[0].built.as_ref().unwrap().file_name, "Test-board-01-side-1-stock.cnc");
        for went in warm.steps.iter().filter(|went| went.part.is_some()) {
            let own = went.part.as_deref().unwrap().as_ref().unwrap();
            assert!(own.file_name.contains("-side-1-") && own.gcode.contains("\n(Side 1 up)\n"), "{}", own.file_name);
            assert_eq!(own.file_name, build(&turned, &went.step_id, Part::Pocket).unwrap().file_name);
        }
        if base.steps.len() == 2 {
            assert_eq!(cache.cuts, cuts, "nothing is cut again for the side's name");
        } else {
            let listed = listed_part(&turned, "r", &mut cache).unwrap().unwrap();
            assert_eq!(listed.file_name, "Test-board-02-side-1-r.cnc");
        }
        let back = timeline_with(&base, &mut cache, None).unwrap();
        let first = timeline_with(&base, &mut Cache::default(), None).unwrap();
        assert_eq!(files_of(&back), files_of(&first));
        assert_eq!(files_of(&back), files_of(&was));
        assert_eq!(back.steps, first.steps);
        if base.steps.len() == 3 {
            assert_eq!(listed_part(&base, "r", &mut cache).unwrap().unwrap().file_name, "Test-board-02-r.cnc");
        }
    }
}
