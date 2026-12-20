//! Pin holes: each beside its mirror about the line of the turn below, and
//! the same holes in the board under the stock, the step's second file.

use super::*;
use crate::turn::lies;

/// Pin holes at shape 4 and the triangle, shape 5, then a pocket, a turn
/// `about` and a pocket after it.
fn pinned(about: Axis) -> Project {
    plate(vec![
        locate("p", vec![4, 5], With::Pins, "t-d41"),
        pocket("a", 0, 1.0),
        turn("t", about),
        pocket("b", 0, 1.0),
    ])
}

/// The holes of the stock, as the material first lay: each and its mirror.
fn mirrored(about: Axis) -> Vec<[f64; 2]> {
    let centres = [SHAPE_4, [51.0, 22.0]];
    let mut out = centres.to_vec();
    out.extend(centres.iter().map(|c| match about {
        Axis::Y => [60.0 - c[0], c[1]],
        Axis::X => [c[0], 40.0 - c[1]],
        Axis::Z => unreachable!("pin holes are mirrored about a turn over only"),
    }));
    out
}

#[test]
fn pin_holes_are_cut_beside_their_mirror_about_the_line_of_the_turn_right_through() {
    for about in [Axis::Y, Axis::X] {
        let p = pinned(about);
        let built = own(&p, "p");
        assert!(same_places(&plunges(&built.gcode), &mirrored(about), 0.001), "{about:?}: {:?}", plunges(&built.gcode));
        let through_cut = crate::project::Setup::of(&p, &p.steps[0]).through_cut;
        assert!((deepest(&built.gcode) + 6.0 + through_cut + point(4.1)).abs() < 0.002);
        let line = match about {
            Axis::Y => "the line of the turn over about Y is cut: X 30 mm, the middle of the stock as it lies",
            Axis::X => "the line of the turn over about X is cut: Y 20 mm, the middle of the stock as it lies",
            Axis::Z => unreachable!("pin holes are mirrored about a turn over only"),
        };
        assert!(built.notes.iter().any(|n| n.contains(line)), "{:?}", built.notes);
    }
}

#[test]
fn the_board_holds_a_hole_where_each_hole_of_the_turned_stock_comes_to_lie() {
    for about in [Axis::Y, Axis::X] {
        let p = pinned(about);
        let board = build(&p, "p", Part::Plug).unwrap();
        assert_eq!(board.part, Part::Plug);
        let holes = plunges(&board.gcode);
        // The same holes, as numbers from the same X0 Y0.
        assert!(same_places(&holes, &plunges(&own(&p, "p").gcode), 0.0), "{about:?}");
        // Each hole of the stock, turned over, lies over a hole of the board.
        let lie = lies(&p)[2];
        for at in mirrored(about) {
            let lies_at = lie.plan_point(at, 60.0, 40.0);
            assert!(same_places(&[lies_at], &holes.iter().copied().filter(|h| (h[0] - lies_at[0]).hypot(h[1] - lies_at[1]) < 0.01).collect::<Vec<_>>(), 0.001), "{about:?} {at:?} lies at {lies_at:?}: {holes:?}");
        }
        // Its depth at full width into the board, Z0 on the board's top.
        assert!((deepest(&board.gcode) + 6.0 + point(4.1)).abs() < 0.002, "{}", deepest(&board.gcode));
    }
}

#[test]
fn the_boards_file_says_it_is_cut_before_the_stock_is_laid_on() {
    let mut p = pinned(Axis::Y);
    p.base.origin.z = crate::project::OriginZ::Bed;
    let board = build(&p, "p", Part::Plug).unwrap();
    let head = header(&board.gcode).join("\n");
    assert!(head.contains("Holes for the pins, in the board the stock lies on"), "{head}");
    assert!(head.contains("Cut before the stock is laid on, with X0 Y0 where the files of the stock have it"), "{head}");
    assert!(head.contains("Z0 = top of the board, X0 Y0 = where the left bottom corner of the stock will lie"), "{head}");
    assert!(!head.contains("side"), "{head}");
    assert!(!board.file_name.contains("side"), "{}", board.file_name);
    let before = board.before.join("\n");
    assert!(before.contains("before the stock is laid on: set X0 Y0 where the files of the stock have it"), "{before}");
    assert!(before.contains("Set Z0 on the top of the board, not on the bed"), "{before}");
    // Its Z0 is on the board's top whatever the stock's origin says.
    assert!((deepest(&board.gcode) + 6.0 + point(4.1)).abs() < 0.002);
    // The list keeps it as the step's second file, named as the board's.
    let t = through(&pinned(Axis::Y));
    let file = t.parts.iter().find(|f| f.step_id == "p").unwrap();
    let built = file.built.as_ref().unwrap();
    assert!(built.file_name.contains("p-board"), "{}", built.file_name);
    assert!(!built.file_name.contains("plug"), "{}", built.file_name);
    assert!(file.problems.is_empty(), "{:?}", file.problems);
}

#[test]
fn the_boards_file_with_the_origin_off_the_corner_is_not_cut_to_the_stocks_size() {
    use crate::project::{OriginX, OriginY};
    for (x, y, at, point) in [
        (OriginX::Right, OriginY::Top, [60.0, 40.0], "right top corner"),
        (OriginX::Middle, OriginY::Middle, [30.0, 20.0], "centre"),
        (OriginX::Left, OriginY::Top, [0.0, 40.0], "left top corner"),
    ] {
        let mut p = pinned(Axis::Y);
        (p.base.origin.x, p.base.origin.y) = (x, y);
        let board = build(&p, "p", Part::Plug).unwrap();
        // The board is no size the file knows: nothing asks for it cut to
        // the stock's.
        let before = board.before.join("\n");
        assert!(!before.contains("exactly") && !before.contains("Cut the stock"), "{x:?} {y:?}: {before}");
        let head = header(&board.gcode).join("\n");
        assert!(head.contains(&format!("X0 Y0 = where the {point} of the stock will lie")), "{x:?} {y:?}: {head}");
        // Its holes as numbers from where the stock's point will lie: the
        // stock's own file's, and where they lie with the corner as origin.
        let holes = plunges(&board.gcode);
        assert!(same_places(&holes, &plunges(&own(&p, "p").gcode), 0.0), "{x:?} {y:?}");
        let from = |c: [f64; 2]| [thousandth(c[0] - at[0]), thousandth(c[1] - at[1])];
        let lying: Vec<[f64; 2]> = mirrored(Axis::Y).into_iter().map(from).collect();
        assert!(same_places(&holes, &lying, 0.001), "{x:?} {y:?}: {holes:?}");
    }
}

#[test]
fn the_boards_file_says_it_is_cut_with_the_rows_for_the_stocks_material() {
    let p = pinned(Axis::Y);
    let board = build(&p, "p", Part::Plug).unwrap();
    assert!(board.notes.iter().any(|n| n == "The board is cut with the tools' rows for the stock's material, hardwood, whatever it is made of."), "{:?}", board.notes);
    // Said of the board alone.
    assert!(own(&p, "p").notes.iter().all(|n| !n.contains("whatever it is made of")));
}

#[test]
fn pin_holes_after_a_turn_are_mirrored_about_the_next_turn_as_the_material_lies() {
    // Turned about Y, then pin holes at shape 4 and the triangle, then a
    // turn about X and a pocket.
    let p = plate(vec![
        pocket("a", 0, 1.0),
        turn("t", Axis::Y),
        locate("p", vec![4, 5], With::Pins, "t-d41"),
        turn("u", Axis::X),
        pocket("b", 0, 1.0),
    ]);
    // As the material lies on side 2: shape 4 at 48, 37 and the triangle's
    // centre at 9, 22; each beside its mirror about Y 20.
    let side_2 = [[48.0, 37.0], [9.0, 22.0]];
    let mut want: Vec<[f64; 2]> = side_2.to_vec();
    want.extend(side_2.iter().map(|c| [c[0], 40.0 - c[1]]));
    let stock = plunges(&own(&p, "p").gcode);
    assert!(same_places(&stock, &want, 0.001), "{stock:?}");
    assert!(own(&p, "p").notes.iter().any(|n| n.contains("the line of the turn over about X is cut: Y 20 mm")), "{:?}", own(&p, "p").notes);
    // The board's holes are the same, and each hole of the stock turned
    // over about X comes to lie over one of them.
    let board = plunges(&build(&p, "p", Part::Plug).unwrap().gcode);
    assert!(same_places(&board, &stock, 0.0), "{board:?}");
    for at in &stock {
        let lies_at = [at[0], thousandth(40.0 - at[1])];
        assert!(board.iter().any(|h| (h[0] - lies_at[0]).abs() < 0.001 && (h[1] - lies_at[1]).abs() < 0.001), "{at:?} lies at {lies_at:?}: {board:?}");
    }
    // The files after the second turn lie on its pins, and are found on them.
    assert!(header(&own(&p, "b").gcode).join("\n").contains("The stock lies on the pins of p"));
    assert_eq!(found_again(&p)[4].by, FoundBy::Pins);
    assert!(!header(&own(&p, "p").gcode).join("\n").contains("pins of"));
}

#[test]
fn the_files_after_the_turn_say_the_stock_lies_on_the_pins() {
    let p = pinned(Axis::X);
    let head = header(&own(&p, "b").gcode).join("\n");
    assert!(head.contains("The stock lies on the pins of p"), "{head}");
    assert!(!header(&own(&p, "a").gcode).join("\n").contains("pins"));
    // Not after a later turn, whose stretch before has no pins.
    let mut later = pinned(Axis::X);
    later.steps.push(turn("u", Axis::Y));
    later.steps.push(pocket("c", 1, 1.0));
    assert!(!header(&own(&later, "c").gcode).join("\n").contains("pins"));
}

#[test]
fn a_pin_hole_on_the_line_of_the_turn_is_cut_once() {
    let mut p = pinned(Axis::Y);
    p.design.as_mut().unwrap().regions.push(circle(7, [30.0, 10.0], 3.0));
    p.steps[0].region_ids = vec![7];
    assert_eq!(plunges(&own(&p, "p").gcode), vec![[30.0, 10.0]]);
}

#[test]
fn pin_holes_with_no_turn_below_are_refused_in_words() {
    let p = plate(vec![locate("p", vec![4], With::Pins, "t-d41"), pocket("a", 0, 1.0)]);
    for part in [Part::Pocket, Part::Plug] {
        let said = build(&p, "p", part).unwrap_err();
        assert!(said[0].contains("no turn follows this step. Put a turn over below it, or cut locator holes for the probe."), "{said:?}");
    }
    // A suppressed turn is none.
    let mut p = pinned(Axis::Y);
    p.steps[2].suppressed = true;
    assert!(build(&p, "p", Part::Pocket).is_err());
}

/// Before a turn that is not one turn over, the pin holes' own build
/// refuses them in the words the list refuses them with: never with none.
#[test]
fn pin_holes_before_a_turn_that_is_not_a_turn_over_are_refused_by_their_own_build_in_words() {
    use crate::turn::unbuilt::{pins, PINS_BEFORE_NOT_OVER};
    for (about, angle) in [(Axis::Z, 90), (Axis::X, 90), (Axis::Y, 270), (Axis::Z, 180)] {
        let p = plate(vec![locate("p", vec![4], With::Pins, "t-d41"), step("t", Vec::new(), Task::Turn(Turn::by(about, angle))), pocket("b", 0, 1.0)]);
        let Task::Locate(holes) = &p.steps[0].task else { panic!("the pin holes") };
        for part in [Part::Pocket, Part::Plug] {
            let said = crate::locate::build(&p, 0, holes, part, None, &crate::parts::Parts::none()).unwrap_err();
            assert_eq!(said, [PINS_BEFORE_NOT_OVER], "{about:?} {angle} {part:?}");
        }
        assert_eq!(pins(&p, 0).as_deref(), Some(PINS_BEFORE_NOT_OVER), "{about:?} {angle}");
    }
}

#[test]
fn pin_holes_are_never_glued_in_nor_sawn() {
    for task in [Task::Glue { inlay_id: "p".into() }, Task::Saw { inlay_id: "p".into(), leave: 0.5 }] {
        let mut p = pinned(Axis::Y);
        p.steps.insert(1, step("g", Vec::new(), task));
        assert!(p.validate().is_err());
    }
}

#[test]
fn pin_holes_after_a_turn_on_a_locator_hole_are_measured_from_it_and_so_is_the_board() {
    let p = plate(vec![
        locate("l", vec![2], With::Probe, "t-d6"),
        turned("t", Axis::Y, 2, None),
        locate("p", vec![4], With::Pins, "t-d41"),
        turn("u", Axis::X),
        pocket("b", 0, 1.0),
    ]);
    let hole = [60.0 - SHAPE_2[0], SHAPE_2[1]];
    let pin = [60.0 - SHAPE_4[0], SHAPE_4[1]];
    let mirror = [pin[0], 40.0 - pin[1]];
    let from = |at: [f64; 2]| [thousandth(at[0] - hole[0]), thousandth(at[1] - hole[1])];
    let stock = plunges(&own(&p, "p").gcode);
    assert!(same_places(&stock, &[from(pin), from(mirror)], 0.001), "{stock:?}");
    let board = build(&p, "p", Part::Plug).unwrap();
    assert!(same_places(&plunges(&board.gcode), &stock, 0.0));
    let head = header(&board.gcode).join("\n");
    assert!(head.contains("X0 Y0 = where the centre of the locator hole of the stock will lie"), "{head}");
}
