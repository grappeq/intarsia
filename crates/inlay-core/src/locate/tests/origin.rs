//! The files after a turn measured from the centre of a locator hole.

use super::*;

/// Locator holes for the probe at shapes 2 and 3, a pocket on side 1, a turn
/// `about` with its files measured from hole 2 (the second 3 where `second`),
/// and pockets in the rectangle and the L after it.
fn located(about: Axis, second: bool) -> Project {
    plate(vec![
        locate("l", vec![2, 3], With::Probe, "t-d6"),
        pocket("a", 0, 1.0),
        turned("t", about, 2, second.then_some(3)),
        pocket("b", 0, 1.5),
        pocket("c", 1, 2.0),
    ])
}

/// The same project with the turn's origin on the stock, as before.
fn on_the_corner(p: &Project) -> Project {
    let mut corner = p.clone();
    for step in &mut corner.steps {
        if let Task::Turn(turn) = &mut step.task {
            turn.origin = None;
        }
    }
    corner
}

/// Where hole 2 lies after a turn `about`.
fn hole_lies(about: Axis) -> [f64; 2] {
    match about {
        Axis::Y => [60.0 - SHAPE_2[0], SHAPE_2[1]],
        Axis::X => [SHAPE_2[0], 40.0 - SHAPE_2[1]],
        Axis::Z => unreachable!("a locator hole is an origin after a turn over only"),
    }
}

/// Every move of a file in the frame of the board, read from its numbers
/// with X0 Y0 at `at`.
fn moves(gcode: &str, at: [f64; 2]) -> Vec<[f64; 6]> {
    let read = crate::gcode::interpret_at(gcode, [at[0], at[1], 0.0]).unwrap();
    read.segments.iter().map(|s| [s.from[0], s.from[1], s.from[2], s.to[0], s.to[1], s.to[2]]).collect()
}

#[test]
fn files_after_a_turn_on_a_locator_hole_are_measured_from_its_centre_and_cut_where_they_did() {
    for about in [Axis::Y, Axis::X] {
        let p = located(about, true);
        let (t, corner) = (through(&p), through(&on_the_corner(&p)));
        let hole = hole_lies(about);
        for id in ["b", "c"] {
            let (here, there) = (file_of(&t, id), file_of(&corner, id));
            // Read back in the frame of the board, the cuts are the same:
            // only the numbers moved, by where the hole lies.
            let (a, b) = (moves(&here.gcode, hole), moves(&there.gcode, [0.0, 0.0]));
            assert_eq!(a.len(), b.len(), "{about:?} {id}");
            for (m, n) in a.iter().zip(&b) {
                assert!(m.iter().zip(n).all(|(u, v)| (u - v).abs() <= 0.0015), "{about:?} {id}: {m:?} {n:?}");
            }
            assert_ne!(here.gcode, there.gcode);
            // The list reads them back where they cut: on the stock as it is.
            assert_eq!(went(&t, id).problems, went(&corner, id).problems, "{about:?} {id}");
        }
        // The stock after the list is the same, cell for cell.
        assert!(**t.snapshots.last().unwrap() == **corner.snapshots.last().unwrap(), "{about:?}");
    }
}

#[test]
fn a_file_after_a_turn_on_a_locator_hole_names_the_hole_and_the_second() {
    let p = located(Axis::Y, true);
    let built = own(&p, "b");
    let head = header(&built.gcode);
    let has = |line: &str| head.iter().any(|h| h.contains(line));
    assert!(has("X0 Y0 on the centre of the locator hole, 6 mm wide"), "{head:#?}");
    assert!(has("The hole is 50 mm from the left edge and 32 mm from the front edge of the stock as it lies now"), "{head:#?}");
    assert!(has("Z0 is taken on the stock as it lies now"), "{head:#?}");
    // Shape 3 at 28, 33 lies at 32, 33 turned about Y: 18 to the left of
    // the hole and 1 behind it.
    assert!(has("Set the angle by the second locator hole, at X -18 Y 1 from the first"), "{head:#?}");
    assert!(!has("X0 Y0 and Z0 are taken on the stock as it lies now"), "{head:#?}");
    assert!(has("Z0 = top of the stock, X0 Y0 = centre of the locator hole"), "{head:#?}");
    let before = built.before.join("\n");
    assert!(before.contains("Set X0 Y0 on the centre of the locator hole, 6 mm wide, 50 mm from the left edge and 32 mm from the front edge"), "{before}");
    assert!(before.contains("Set the angle by the second hole, -18 mm in X and 1 mm in Y from it."), "{before}");
    assert!(!before.to_lowercase().contains("exact"), "{before}");
    // Every line of the header is one the machine takes as a comment.
    for line in &head {
        assert!(line.chars().all(|c| c.is_ascii_alphanumeric() || " .,=+-_/:".contains(c)), "{line}");
    }
}

#[test]
fn without_a_second_hole_the_angle_is_set_against_an_edge() {
    let p = located(Axis::X, false);
    let built = own(&p, "c");
    let head = header(&built.gcode).join("\n");
    assert!(head.contains("The hole is 10 mm from the left edge and 8 mm from the front edge of the stock as it lies now"), "{head}");
    assert!(head.contains("There is no second locator hole: set the angle against an edge of the stock"), "{head}");
    assert!(built.before.join("\n").contains("Set the angle against an edge of the stock: there is no second hole."));
}

#[test]
fn with_z0_on_the_bed_the_hole_still_gives_x0_y0() {
    let mut p = located(Axis::Y, false);
    p.base.origin.z = crate::project::OriginZ::Bed;
    let mut corner = on_the_corner(&p);
    corner.base.origin.z = crate::project::OriginZ::Bed;
    let (here, there) = (own(&p, "b"), own(&corner, "b"));
    let (a, b) = (moves(&here.gcode, hole_lies(Axis::Y)), moves(&there.gcode, [0.0, 0.0]));
    assert!(a.iter().zip(&b).all(|(m, n)| m.iter().zip(n).all(|(u, v)| (u - v).abs() <= 0.0015)));
    let head = header(&here.gcode).join("\n");
    assert!(head.contains("Z0 = bed under the stock, X0 Y0 = centre of the locator hole"), "{head}");
}

#[test]
fn the_work_origin_of_the_stock_does_not_move_the_files_measured_from_the_hole() {
    use crate::project::{OriginX, OriginY};
    for about in [Axis::Y, Axis::X] {
        let corner = through(&on_the_corner(&located(about, true)));
        for (x, y, at) in [
            (OriginX::Right, OriginY::Bottom, [60.0, 0.0]),
            (OriginX::Left, OriginY::Top, [0.0, 40.0]),
            (OriginX::Right, OriginY::Top, [60.0, 40.0]),
            (OriginX::Middle, OriginY::Middle, [30.0, 20.0]),
        ] {
            let mut p = located(about, true);
            (p.base.origin.x, p.base.origin.y) = (x, y);
            let t = through(&p);
            // After the turn: from the hole's centre, whatever the stock's
            // origin, each cut where it lies with the corner as origin.
            for id in ["b", "c"] {
                let (a, b) = (moves(&file_of(&t, id).gcode, hole_lies(about)), moves(&file_of(&corner, id).gcode, [0.0, 0.0]));
                assert_eq!(a.len(), b.len(), "{about:?} {x:?} {y:?} {id}");
                for (m, n) in a.iter().zip(&b) {
                    assert!(m.iter().zip(n).all(|(u, v)| (u - v).abs() <= 0.0015), "{about:?} {x:?} {y:?} {id}: {m:?} {n:?}");
                }
                let before = file_of(&t, id).before.join("\n");
                assert!(!before.contains("exactly"), "{before}");
            }
            // The very file it is with the origin at the left front corner.
            assert_eq!(file_of(&t, "b").gcode, file_of(&through(&located(about, true)), "b").gcode, "{about:?} {x:?} {y:?}");
            // Before it, from the point of the stock its origin names.
            for id in ["l", "a"] {
                let (a, b) = (moves(&file_of(&t, id).gcode, at), moves(&file_of(&corner, id).gcode, [0.0, 0.0]));
                assert!(a.iter().zip(&b).all(|(m, n)| m.iter().zip(n).all(|(u, v)| (u - v).abs() <= 0.0015)), "{about:?} {x:?} {y:?} {id}");
            }
            assert!(**t.snapshots.last().unwrap() == **corner.snapshots.last().unwrap(), "{about:?} {x:?} {y:?}");
        }
    }
}

/// Locator holes at shapes 2 and 3, a turn about Y measured from hole 2, a
/// pocket, a second turn about X, measured from hole `second` where given,
/// and pockets after it.
fn turned_twice(second: Option<u32>) -> Project {
    plate(vec![
        locate("l", vec![2, 3], With::Probe, "t-d6"),
        turned("t", Axis::Y, 2, None),
        pocket("b", 0, 1.5),
        match second {
            Some(hole) => turned("u", Axis::X, hole, None),
            None => turn("u", Axis::X),
        },
        pocket("d", 1, 1.0),
        pocket("e", 0, 2.0),
    ])
}

#[test]
fn after_a_second_turn_the_files_are_measured_from_its_own_origin() {
    let corner = through(&on_the_corner(&turned_twice(None)));
    let same = |t: &Timeline, id: &str, at: [f64; 2]| {
        let (a, b) = (moves(&file_of(t, id).gcode, at), moves(&file_of(&corner, id).gcode, [0.0, 0.0]));
        a.len() == b.len() && a.iter().zip(&b).all(|(m, n)| m.iter().zip(n).all(|(u, v)| (u - v).abs() <= 0.0015))
    };
    // With none of its own, from the stock's own point again.
    let plain = through(&turned_twice(None));
    for id in ["d", "e"] {
        assert_eq!(file_of(&plain, id).gcode, file_of(&corner, id).gcode, "{id}");
    }
    assert!(same(&plain, "b", hole_lies(Axis::Y)));
    // With its own, hole 3: spun half round, shape 3 at 28, 33 lies at 32, 7.
    let own_hole = through(&turned_twice(Some(3)));
    for id in ["d", "e"] {
        assert!(same(&own_hole, id, [32.0, 7.0]), "{id}");
        let head = header(&file_of(&own_hole, id).gcode).join("\n");
        assert!(head.contains("The hole is 32 mm from the left edge and 7 mm from the front edge of the stock as it lies now"), "{head}");
    }
    assert_eq!(file_of(&own_hole, "b").gcode, file_of(&plain, "b").gcode);
    // Hole 2 again, as the material lies then: at 50, 8.
    let again = through(&turned_twice(Some(2)));
    assert!(same(&again, "d", [50.0, 8.0]));
    assert!(header(&file_of(&again, "d").gcode).join("\n").contains("The hole is 50 mm from the left edge and 8 mm from the front edge"));
    // Its hole is open on side 3, right through: nothing is said of it.
    assert!(went(&own_hole, "u").problems.iter().all(|s| s.kind != crate::sim::ProblemKind::Locator), "{:?}", went(&own_hole, "u").problems);
    // What a file is kept by differs with the origin it is measured from,
    // and not before the second turn.
    let (p, q, r) = (turned_twice(None), turned_twice(Some(3)), turned_twice(Some(2)));
    for index in [4, 5] {
        let keys = [key(&p, index), key(&q, index), key(&r, index)];
        assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2], "{keys:?}");
    }
    assert!(key(&p, 2) == key(&q, 2) && key(&q, 2) == key(&r, 2));
}

#[test]
fn no_file_probes() {
    for about in [Axis::Y, Axis::X] {
        let t = through(&located(about, true));
        for file in t.files.iter().filter_map(|f| f.built.as_ref()) {
            assert!(!file.gcode.contains("M46") && !file.gcode.contains("G38"), "{}", file.gcode);
        }
    }
}

#[test]
fn the_files_before_the_turn_and_after_the_next_are_as_on_the_corner() {
    let mut p = located(Axis::Y, true);
    p.steps.push(turn("u", Axis::X));
    p.steps.push(pocket("d", 1, 1.0));
    let (t, corner) = (through(&p), through(&on_the_corner(&p)));
    for id in ["l", "a", "d"] {
        assert_eq!(file_of(&t, id).gcode, file_of(&corner, id).gcode, "{id}");
    }
}

#[test]
fn a_locator_hole_that_cannot_be_found_is_refused_in_words() {
    let refused = |p: &Project| build(p, "b", Part::Pocket).unwrap_err().join("\n");
    let mut gone = located(Axis::Y, false);
    gone.design.as_mut().unwrap().regions.retain(|r| r.id != 2);
    assert!(refused(&gone).contains("The locator hole the files after the turn are measured from, shape 2, is no longer in the drawing."), "{}", refused(&gone));
    // An open line has no centre a hole is cut at.
    let mut line = located(Axis::Y, false);
    line.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 2).unwrap().open = true;
    assert!(
        refused(&line).contains("The locator hole the files after the turn are measured from, shape 2, is an open line: a hole is cut at the centre of a closed shape. Choose a closed shape."),
        "{}",
        refused(&line)
    );
    let mut not_cut = located(Axis::Y, false);
    not_cut.steps[0].suppressed = true;
    assert!(
        refused(&not_cut).contains("No locating holes for the probe above the turn are cut for shape 2, the locator hole the files after it are measured from."),
        "{}",
        refused(&not_cut)
    );
    // Holes for pins are not locator holes.
    let mut pins = located(Axis::Y, false);
    let Task::Locate(l) = &mut pins.steps[0].task else { panic!() };
    l.with = With::Pins;
    assert!(refused(&pins).contains("No locating holes for the probe above the turn"), "{}", refused(&pins));
    // Nor are holes cut after the turn.
    let mut after = located(Axis::Y, false);
    let l = after.steps.remove(0);
    after.steps.push(l);
    assert!(refused(&after).contains("No locating holes for the probe above the turn"), "{}", refused(&after));
    let mut same = located(Axis::Y, true);
    let Task::Turn(turn) = &mut same.steps[2].task else { panic!() };
    turn.origin = Some(TurnOrigin { hole: 2, second: Some(2) });
    assert!(refused(&same).contains("The second locator hole is the shape of the first: choose another shape, or none."), "{}", refused(&same));
    let mut second_gone = located(Axis::Y, true);
    let Task::Turn(turn) = &mut second_gone.steps[2].task else { panic!() };
    turn.origin = Some(TurnOrigin { hole: 2, second: Some(4) });
    assert!(refused(&second_gone).contains("the second locator hole the files after it are measured from"), "{}", refused(&second_gone));
    // The list says so on the file, and the steps before the turn stand.
    let t = through(&gone);
    let file = t.files.iter().find(|f| f.step_ids.contains(&"b".to_string())).unwrap();
    assert!(!file.complete);
    assert!(went(&t, "b").errors.join("\n").contains("no longer in the drawing"), "{:?}", went(&t, "b").errors);
    assert!(file_of(&t, "a").gcode.contains("G1"));
}

#[test]
fn a_suppressed_turn_names_no_hole() {
    let mut p = located(Axis::Y, true);
    p.steps[2].suppressed = true;
    let corner = on_the_corner(&p);
    assert_eq!(own(&p, "b").gcode, own(&corner, "b").gcode);
}
