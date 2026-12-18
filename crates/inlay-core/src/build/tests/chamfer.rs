use super::*;

#[test]
fn a_chamfer_can_shape_an_edge_below_the_surface() {
    let chamfer = |start_depth: f64, side: Side| {
        let mut p = op_project(Task::Chamfer {
            side,
            width: 1.5,
            start_depth,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-vbit".into()),
        });
        p.base.thickness = 15.0;
        p
    };
    let lowest = |p: &Project| {
        cuts(&build(p, "j", Part::Pocket).unwrap())
            .iter()
            .map(|q| q[2])
            .fold(f64::INFINITY, f64::min)
    };
    for side in [Side::Outside, Side::Inside] {
        let p = chamfer(4.0, side);
        // Its file alone is simulated with the material above the edge gone
        // on both sides of it.
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{side:?}");
        // The same bevel, as much lower as the edge is.
        let at_top = lowest(&chamfer(0.0, side));
        assert!((lowest(&p) - (at_top - 4.0)).abs() < 1e-9, "{side:?}");
    }
    // The tip must stay in the stock.
    let reasons = build(&chamfer(14.5, Side::Outside), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert!(reasons.contains("stock is only 15 mm thick"), "{reasons}");
    assert!(chamfer(-1.0, Side::Outside).validate().is_err());
    use crate::project::project_to_file_json;
    assert!(!project_to_file_json(&chamfer(0.0, Side::Outside)).contains("startDepth"));
}

#[test]
fn a_chamfer_bevels_the_edge_to_its_width() {
    let tan = 30f64.to_radians().tan();
    // 1.5 mm is cut from one track; 6 mm is wider than the 60° bit's
    // flank and is cut in layers.
    for (width, side) in [
        (1.5, Side::Outside),
        (1.5, Side::Inside),
        (6.0, Side::Outside),
    ] {
        let mut p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side,
            width,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-vbit".into()),
        });
        p.base.thickness = p.base.thickness.max(15.0);
        let shape = if width > 3.0 {
            // Flutes shorter than the tip goes: the layers keep the
            // material off the bit above them, and the simulation agrees.
            // The shape fills the stock, so that beside its edge the
            // material is gone, as a chamfer needs.
            p.tools[1].flute_length = Some(5.0);
            let design = p.design.as_mut().unwrap();
            let whole = vec![[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]];
            design.regions[0].outer = whole.clone();
            Region::new(whole)
        } else {
            rectangle()
        };
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let layered = preview.built.notes.iter().any(|w| w.contains("layers"));
        assert_eq!(layered, width > 3.0, "{:?}", preview.built.notes);
        let map = &preview.map;
        // The grid's own step, up the slope of the bevel.
        let slack = 0.15 + map.cell / tan;
        let mut checked = 0;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                // Away from the corners, where the bevels of two edges meet.
                if !(q[0] > 12.0 && q[0] < 28.0) {
                    continue;
                }
                // On the side of the outline where the material stays.
                if shape.contains(q) != (side == Side::Outside) {
                    continue;
                }
                let d = shape.distance_to_boundary(q);
                let z = map.at(ix, iy) as f64;
                let ideal = if d < width { -(width - d) / tan } else { 0.0 };
                assert!(
                    (z - ideal).abs() < slack,
                    "{side:?} {width}: {z} at {d} mm from the edge, wanted {ideal}"
                );
                checked += 1;
            }
        }
        assert!(checked > 1000);
    }
}

#[test]
fn a_chamfers_own_file_is_simulated_with_the_edge_already_cut() {
    // A small 90° bit whose flank is 1.54 mm high bevels 2 mm in layers,
    // its tip 2.2 mm deep beside the edge. That is no fault where the
    // material beside the edge is gone, as the file expects.
    for side in [Side::Outside, Side::Inside] {
        let mut p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side,
            width: 2.0,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-vbit".into()),
        });
        p.tools[1].diameter = 3.175;
        p.tools[1].tip_angle = Some(90.0);
        p.tools[1].flute_length = Some(1.54);
        // Necked to 4 mm: the fixture's 6 mm shank from where the flutes
        // end, 1.54 mm above a tip 2.2 mm deep, would truly meet the
        // material at the bevel's top, 2.25 mm from the axis, and the
        // simulation says so.
        p.tools[1].shoulder_length = Some(4.0);
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert!(preview.built.notes.iter().any(|w| w.contains("layers")));
        assert_eq!(preview.problems, [], "{side:?}");
        // The bevel is cut, and the material beyond it is left alone.
        let shape = rectangle();
        let map = &preview.map;
        let mut checked = 0;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                if !(q[0] > 12.0 && q[0] < 28.0) || shape.contains(q) != (side == Side::Outside)
                {
                    continue;
                }
                let d = shape.distance_to_boundary(q);
                let ideal = if d < 2.0 { -(2.0 - d) } else { 0.0 };
                let z = map.at(ix, iy) as f64;
                assert!(
                    (z - ideal).abs() < 0.2,
                    "{side:?}: {z} at {d}, wanted {ideal}"
                );
                checked += 1;
            }
        }
        assert!(checked > 1000);

        // In uncut material the bit's body would run through it, and that is said.
        let built = &preview.built;
        let tools = built
            .program
            .tools
            .iter()
            .map(|t| (t.number, t.tool.clone()))
            .collect();
        let fresh = sim::simulate(
            &built.interpreted,
            &tools,
            built.stock.width,
            built.stock.height,
            built.stock.thickness,
            map.cell,
        );
        assert!(fresh.problems[0].message.contains("only 1.54 mm long"));
    }
}

#[test]
fn a_chamfer_goes_down_in_steps_that_get_shallower() {
    // The row's stepdown is 1 mm; the bevel widens as it deepens, so the
    // steps shrink to keep each pass within a 1 mm groove.
    let p = op_project(Task::Chamfer {
        start_depth: 0.0,
        side: Side::Outside,
        width: 2.5,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: Some("t-vbit".into()),
    });
    let built = build(&p, "j", Part::Pocket).unwrap();
    let mut depths: Vec<f64> = cuts(&built)
        .iter()
        .map(|q| -q[2])
        .filter(|z| *z > 1e-6)
        .collect();
    depths.sort_by(f64::total_cmp);
    depths.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let steps: Vec<f64> = std::iter::once(0.0)
        .chain(depths.iter().copied())
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| w[1] - w[0])
        .collect();
    assert!((steps[0] - 1.0).abs() < 1e-3, "{steps:?}");
    assert!(steps.windows(2).all(|w| w[1] <= w[0] + 1e-3), "{steps:?}");
    assert!(steps.len() > 5, "{steps:?}");
    let deepest = depths.last().unwrap();
    assert!((deepest - 2.7 / 30f64.to_radians().tan()).abs() < 1e-3);
}

#[test]
fn a_corner_rounding_bit_rounds_the_edge_to_its_radius() {
    use crate::tools::fixtures::fillet_bit;
    for side in [Side::Outside, Side::Inside] {
        let mut p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side,
            // Ignored: the bit cuts its own radius.
            width: 0.5,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-fillet".into()),
        });
        p.tools.push(fillet_bit());
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert!(preview
            .built
            .gcode
            .contains("CR=3 SD=6 TD=2 FL=6 - radius mill"));
        let shape = rectangle();
        let map = &preview.map;
        let mut checked = 0;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                if !(q[0] > 12.0 && q[0] < 28.0) || shape.contains(q) != (side == Side::Outside)
                {
                    continue;
                }
                let d = shape.distance_to_boundary(q);
                let z = map.at(ix, iy) as f64;
                // A quarter circle of radius 3 from the wall up to the surface.
                let ideal = if d < 3.0 {
                    -3.0 + (9.0 - (3.0 - d) * (3.0 - d)).sqrt()
                } else {
                    0.0
                };
                // Steep at the wall, so a cell's width counts for much there.
                let slack = if d < 0.3 { 0.8 } else { 0.15 };
                assert!(
                    (z - ideal).abs() < slack,
                    "{side:?}: {z} at {d} mm from the edge, wanted {ideal}"
                );
                checked += 1;
            }
        }
        assert!(checked > 1000);
    }
    // An end mill shapes no edges.
    let p = op_project(Task::Chamfer {
        start_depth: 0.0,
        side: Side::Outside,
        width: 1.0,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: Some("t-endmill".into()),
    });
    let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(
        reasons.contains("is not a V-bit or a corner-rounding bit"),
        "{reasons}"
    );
}

#[test]
fn a_chamfers_tip_clearance_moves_the_bit_and_not_the_bevel() {
    // A 60 degree V-bit with a pointed tip: its axis runs the clearance
    // from the edge, with the tip (width + clearance) / tan 30 deep.
    let tan = 30f64.to_radians().tan();
    let chamfer = |tip_clearance: f64| {
        let p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side: Side::Outside,
            width: 1.5,
            tip_clearance,
            tool_id: Some("t-vbit".into()),
        });
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let deepest = preview
            .built
            .interpreted
            .segments
            .iter()
            .map(|s| s.to[2])
            .fold(0.0, f64::min);
        assert!(
            (deepest + (1.5 + tip_clearance) / tan).abs() < 1e-3,
            "clearance {tip_clearance}: tip at {deepest}"
        );
        (p, preview.map)
    };
    let (p, usual) = chamfer(DEFAULT_TIP_CLEARANCE);
    let (wide, far) = chamfer(1.0);
    // The bevel on the material that stays is the same.
    let shape = rectangle();
    for iy in 0..usual.ny {
        for ix in 0..usual.nx {
            let q = usual.centre(ix, iy);
            if shape.contains(q) {
                let (a, b) = (usual.at(ix, iy), far.at(ix, iy));
                assert!((a - b).abs() < 0.1, "{a} and {b} at {q:?}");
            }
        }
    }
    // The usual clearance is not written to a file, another is, and a
    // file without one means the usual.
    let text = crate::project::project_to_file_json(&p);
    assert!(!text.contains("tipClearance"));
    assert_eq!(crate::project::project_from_file_json(&text).unwrap(), p);
    let text = crate::project::project_to_file_json(&wide);
    assert!(text.contains("\"tipClearance\": 1.0"), "{text}");
    assert_eq!(crate::project::project_from_file_json(&text).unwrap(), wide);
}

/// A chamfer whose V-bit or corner-rounding bit steps down by no number
/// above 0 is refused in words that name the bit, and so is the plan of
/// its passes the page shows, also where the step changes the stepdown.
#[test]
fn a_chamfer_refuses_a_stepdown_that_is_not_above_0() {
    use crate::tools::fixtures::fillet_bit;
    let chamfer = |id: &str| {
        let mut p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side: Side::Outside,
            width: 1.5,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some(id.into()),
        });
        p.tools.push(fillet_bit());
        p
    };
    for id in ["t-vbit", "t-fillet"] {
        let p = chamfer(id);
        assert!(build(&p, "j", Part::Pocket).is_ok(), "{id}");
        assert!(matches!(chamfer_plan(&p, "j"), Some(Ok(_))), "{id}");
        refuses_bad_stepdowns(&p, "j", Part::Pocket, id);
        let name = p.tools.iter().find(|t| t.id == id).unwrap().name.clone();
        for stepdown in BAD_STEPDOWNS {
            let words = stepdown_words(&name, stepdown);
            let plan = chamfer_plan(&with_stepdown(&p, id, stepdown), "j").unwrap().map(|_| ());
            assert_eq!(plan, Err(words.clone()), "{id} {stepdown}");
            let mut changed = p.clone();
            changed.steps[0].cut_overrides.insert(
                id.into(),
                crate::project::CutOverride { stepdown: Some(stepdown), ..Default::default() },
            );
            assert_eq!(chamfer_plan(&changed, "j").unwrap().map(|_| ()), Err(words.clone()), "{id} {stepdown}");
            assert_eq!(build(&changed, "j", Part::Pocket).map(|_| ()), Err(vec![words]), "{id} {stepdown}");
        }
    }
}
