//! The step of locating holes: how it is read, and its file.

use super::*;

fn read(json: &str) -> Result<Locate, String> {
    serde_json::from_str::<Task>(json).map_err(|e| e.to_string()).and_then(|task| match task {
        Task::Locate(locate) => Ok(locate),
        other => Err(format!("not locating holes: {other:?}")),
    })
}

#[test]
fn locating_holes_read_with_their_usual_sizes() {
    let probe = read(r#"{ "type": "locate", "with": "probe", "toolId": "t-d6" }"#).unwrap();
    assert_eq!(probe, Locate { tool_id: Some("t-d6".into()), ..Locate::new(With::Probe) });
    assert_eq!((probe.diameter, probe.depth, probe.board_depth), (6.0, None, 6.0));
    let pins = read(r#"{ "type": "locate", "with": "pins" }"#).unwrap();
    assert_eq!((pins.diameter, pins.depth, pins.board_depth, pins.tool_id), (4.1, None, 6.0, None));
    let blind = read(r#"{ "type": "locate", "with": "probe", "diameter": 8, "depth": 3, "boardDepth": 5 }"#).unwrap();
    assert_eq!((blind.diameter, blind.depth, blind.board_depth), (8.0, Some(3.0), 5.0));
    let none = read(r#"{ "type": "locate", "with": "probe", "depth": null }"#).unwrap();
    assert_eq!(none.depth, None);
}

#[test]
fn locating_holes_are_written_and_read_back_the_same() {
    for locate in [
        Locate::new(With::Probe),
        Locate { depth: Some(2.5), tool_id: Some("t-d6".into()), ..Locate::new(With::Probe) },
        Locate { board_depth: 8.0, ..Locate::new(With::Pins) },
    ] {
        let text = serde_json::to_string(&Task::Locate(locate.clone())).unwrap();
        assert!(text.contains(r#""type":"locate""#), "{text}");
        assert_eq!(read(&text).unwrap(), locate, "{text}");
    }
}

#[test]
fn what_locating_holes_cannot_be_is_refused_in_words() {
    for (json, words) in [
        (r#"{ "type": "locate", "with": "dowels" }"#, "found again with \"probe\" or \"pins\", not \"dowels\""),
        (r#"{ "type": "locate" }"#, "\"with\" is \"probe\" or \"pins\""),
        (r#"{ "type": "locate", "with": 3 }"#, "as text"),
        (r#"{ "type": "locate", "with": "pins", "depth": 3 }"#, "pin holes go right through the stock: they take no depth"),
        (r#"{ "type": "locate", "with": "probe", "diameter": 0 }"#, "the diameter of locating holes must be greater than 0"),
        (r#"{ "type": "locate", "with": "probe", "diameter": -6 }"#, "the diameter of locating holes must be greater than 0"),
        (r#"{ "type": "locate", "with": "probe", "depth": 0 }"#, "the depth of locating holes must be greater than 0"),
        (r#"{ "type": "locate", "with": "probe", "depth": "deep" }"#, "the depth of locating holes is a number of mm"),
        (r#"{ "type": "locate", "with": "pins", "boardDepth": -1 }"#, "how deep the pins' holes go into the board must be greater than 0"),
    ] {
        let said = read(json).unwrap_err();
        assert!(said.contains(words), "{json}: {said}");
    }
}

#[test]
fn a_turns_origin_of_another_form_is_refused_in_words() {
    let read_turn = |origin: &str| {
        serde_json::from_str::<Task>(&format!(r#"{{ "type": "turn", "about": "y", "angle": 180, "origin": {origin} }}"#))
            .map_err(|e| e.to_string())
    };
    let Task::Turn(t) = read_turn(r#"{ "hole": 2, "second": 3 }"#).unwrap() else { panic!() };
    assert_eq!(t.origin, Some(TurnOrigin { hole: 2, second: Some(3) }));
    let Task::Turn(t) = read_turn(r#"{ "hole": 2 }"#).unwrap() else { panic!() };
    assert_eq!(t.origin, Some(TurnOrigin { hole: 2, second: None }));
    let Task::Turn(t) = read_turn("null").unwrap() else { panic!() };
    assert_eq!(t.origin, None);
    for (origin, words) in [
        (r#""corner""#, "a turn's origin is a locator hole, written as { \"hole\": the id of its shape }"),
        (r#"{ "second": 3 }"#, "it names the hole's shape"),
        (r#"{ "hole": "a" }"#, "named by the id of its shape, a whole number"),
        (r#"{ "hole": 2, "second": -1 }"#, "named by the id of its shape, a whole number"),
        (r#"{ "hole": 2, "x": 5 }"#, "holds \"hole\" and \"second\" only, not \"x\""),
    ] {
        let said = read_turn(origin).unwrap_err();
        assert!(said.contains(words), "{origin}: {said}");
    }
    // Written as it was read; a turn without one writes none.
    let written = serde_json::to_string(&turned("t", Axis::Y, 2, None).task).unwrap();
    assert!(written.contains(r#""origin":{"hole":2}"#), "{written}");
    let plain = serde_json::to_string(&turn("t", Axis::Y).task).unwrap();
    assert!(!plain.contains("origin"), "{plain}");
}

#[test]
fn a_drill_as_wide_as_the_holes_drills_one_at_the_centre_of_each_shape_right_through() {
    let p = plate(vec![locate("l", vec![2, 5], With::Probe, "t-d6")]);
    let built = own(&p, "l");
    assert_eq!(built.part, Part::Pocket);
    // At the centre of area of each shape, whatever its own size: the
    // triangle's is not the middle of the rectangle round it.
    assert!(same_places(&plunges(&built.gcode), &[SHAPE_2, [51.0, 22.0]], 0.001), "{:?}", plunges(&built.gcode));
    let through_cut = crate::project::Setup::of(&p, &p.steps[0]).through_cut;
    let bottom = deepest(&built.gcode);
    assert!((bottom + 6.0 + through_cut + point(6.0)).abs() < 0.002, "{bottom}");
    assert!(!built.gcode.contains("M46") && !built.gcode.contains("G38"));
    // One file, of the stock: no second.
    let second = build(&p, "l", Part::Plug).unwrap_err();
    assert!(second[0].contains("These holes have one file"), "{second:?}");
}

#[test]
fn a_blind_hole_stands_its_depth_at_full_width() {
    let mut p = plate(vec![locate("l", vec![2], With::Probe, "t-d6")]);
    let Task::Locate(l) = &mut p.steps[0].task else { panic!() };
    l.depth = Some(3.0);
    let bottom = deepest(&own(&p, "l").gcode);
    assert!((bottom + 3.0 + point(6.0)).abs() < 0.002, "{bottom}");
}

#[test]
fn a_flat_end_mill_clears_each_hole_to_its_diameter() {
    let mut p = plate(vec![locate("l", vec![2, 3], With::Probe, "t-endmill")]);
    let Task::Locate(l) = &mut p.steps[0].task else { panic!() };
    l.depth = Some(3.0);
    let built = own(&p, "l");
    let read = crate::gcode::interpret_at(&built.gcode, [0.0; 3]).unwrap();
    let r = crate::tools::fixtures::end_mill().diameter / 2.0;
    for centre in [SHAPE_2, SHAPE_3] {
        // The farthest the tool's centre goes from the hole's at the floor:
        // the hole's radius less the tool's, so the hole is its diameter.
        let farthest = read
            .segments
            .iter()
            .filter(|s| !s.rapid && (s.to[2] + 3.0).abs() < 1e-6)
            .map(|s| (s.to[0] - centre[0]).hypot(s.to[1] - centre[1]))
            .filter(|d| *d < 5.0)
            .fold(0.0, f64::max);
        assert!((farthest + r - 3.0).abs() <= 0.002, "{centre:?}: {farthest}");
    }
    assert!((deepest(&built.gcode) + 3.0).abs() < 1e-6);
}

#[test]
fn a_tool_that_cannot_cut_the_holes_is_refused_in_words() {
    for (tool, words) in [
        ("t-d41", "is a drill 4.1 mm wide, and the holes are 6 mm: choose a drill as wide as the holes, 6 mm, or a flat end mill narrower than them."),
        ("t-vbit", "is neither a drill nor a flat end mill"),
        ("t-gone", "Its tool is not in the project's tool list."),
    ] {
        let p = plate(vec![locate("l", vec![2], With::Probe, tool)]);
        let said = build(&p, "l", Part::Pocket).unwrap_err();
        assert!(said[0].contains(words), "{tool}: {said:?}");
    }
    let mut p = plate(vec![locate("l", vec![2], With::Probe, "t-d6")]);
    let Task::Locate(l) = &mut p.steps[0].task else { panic!() };
    l.tool_id = None;
    let said = build(&p, "l", Part::Pocket).unwrap_err();
    assert!(said[0].starts_with("Choose a drill as wide as the holes"), "{said:?}");
    // A drill within a hundredth of the holes' width drills them.
    let mut p = plate(vec![locate("l", vec![2], With::Probe, "t-d6")]);
    p.tools.iter_mut().find(|t| t.id == "t-d6").unwrap().diameter = 6.01;
    assert!(build(&p, "l", Part::Pocket).is_ok());
}

/// The test's end mill, `diameter` wide, called `id`.
fn mill(id: &str, diameter: f64) -> Tool {
    Tool { id: id.into(), diameter, name: format!("Ø{diameter} mill"), ..crate::tools::fixtures::end_mill() }
}

#[test]
fn a_flat_end_mill_as_wide_as_the_holes_or_wider_is_refused_in_words() {
    for (width, said_as) in [(6.0, "6"), (8.0, "8"), (6.002, "6.002")] {
        let mut p = plate(vec![locate("l", vec![2, 3], With::Probe, "t-m")]);
        p.tools.push(mill("t-m", width));
        let said = build(&p, "l", Part::Pocket).unwrap_err();
        assert_eq!(
            said,
            vec![format!("\"Ø{width} mill\" is a flat end mill {said_as} mm wide, too wide for holes of 6 mm: it would leave them uncut. Choose a flat end mill narrower than 6 mm, or a drill of 6 mm.")],
            "{width}"
        );
        // The list refuses its file, and cuts nothing of it.
        let t = through(&p);
        let file = t.files.iter().find(|f| f.step_ids.contains(&"l".to_string())).unwrap();
        assert!(file.built.is_none() && !went(&t, "l").errors.is_empty(), "{width}");
    }
}

#[test]
fn a_flat_end_mill_a_hair_narrower_than_the_holes_cuts_them_whole_or_is_refused() {
    // Never built with a hole left uncut: at the bottom of each, right
    // through, the mill reaches out to the hole's edge, or the step is
    // refused in words.
    for width in [5.9, 5.99, 5.995, 5.997, 5.998, 5.999, 5.9999] {
        let mut p = plate(vec![locate("l", vec![2, 3], With::Probe, "t-m")]);
        p.tools.push(mill("t-m", width));
        let through_cut = crate::project::Setup::of(&p, &p.steps[0]).through_cut;
        // 5.99 and 5.995 cut them; from 5.997 the pocket's builder finds
        // no room in them, and refuses.
        match build(&p, "l", Part::Pocket) {
            Err(said) => assert!(said.iter().any(|s| s.contains(&format!("Ø{width} mill"))), "{width}: {said:?}"),
            Ok(built) => {
                assert!(built.warnings.iter().all(|w| !w.contains("not cut")), "{width}: {:?}", built.warnings);
                let read = crate::gcode::interpret_at(&built.gcode, [0.0; 3]).unwrap();
                for centre in [SHAPE_2, SHAPE_3] {
                    let farthest = read
                        .segments
                        .iter()
                        .filter(|s| !s.rapid && s.to[2] <= -6.0 - through_cut + 1e-6)
                        .map(|s| (s.to[0] - centre[0]).hypot(s.to[1] - centre[1]))
                        .filter(|d| *d < 3.0)
                        .fold(None, |most: Option<f64>, d| Some(most.map_or(d, |m| m.max(d))));
                    let farthest = farthest.unwrap_or_else(|| panic!("{width} {centre:?}: never at the bottom\n{}", built.gcode));
                    assert!(farthest + width / 2.0 >= 3.0 - 0.003, "{width} {centre:?}: {farthest}");
                }
            }
        }
    }
}

#[test]
fn locating_holes_after_a_turn_are_cut_at_their_place_as_the_material_lies() {
    let p = plate(vec![turn("t", Axis::Y), locate("l", vec![2], With::Probe, "t-d6")]);
    let built = own(&p, "l");
    assert_eq!(plunges(&built.gcode), vec![[60.0 - SHAPE_2[0], SHAPE_2[1]]]);
    assert!(built.gcode.contains("Side 2 up"), "{}", header(&built.gcode).join("\n"));
}

#[test]
fn locating_holes_are_never_glued_in_nor_sawn() {
    let mut p = plate(vec![locate("l", vec![2], With::Probe, "t-d6")]);
    p.steps.push(step("g", Vec::new(), Task::Glue { inlay_id: "l".into() }));
    assert!(p.validate().is_err());
}
