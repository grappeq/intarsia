use super::*;

#[test]
fn a_plain_pocket_is_cleared_to_its_depth_and_nothing_else_is_touched() {
    let p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(preview.built.file_name, "Test-board-01-Op.cnc");
    let map = &preview.map;
    let shape = rectangle();
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let q = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            let edge = shape.distance_to_boundary(q);
            if shape.contains(q) && edge > 1.6 {
                assert!((z + 2.5).abs() < 1e-4, "not at depth at {q:?}: {z}");
            } else if !shape.contains(q) && edge > map.cell {
                assert_eq!(z, 0.0, "cut outside the shape at {q:?}");
            }
        }
    }
    // The corners the tool cannot reach are reported.
    assert!(preview
        .built
        .warnings
        .iter()
        .any(|w| w.contains("is not cut")));
    // Only inlays have a second part.
    assert!(build(&p, "j", Part::Plug).is_err());
}

#[test]
fn a_pocket_can_start_below_the_surface() {
    let pocket = |start_depth: f64| {
        let mut p = op_project(Task::Pocket {
            depth: 5.0,
            start_depth,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        p.base.thickness = 8.0;
        p
    };
    let p = pocket(3.0);
    // Its file alone is simulated with the material above the start gone
    // over the shapes.
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let cuts = cuts(&preview.built);
    let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((lowest + 5.0).abs() < 1e-9, "{lowest}");
    // Nothing is cut above the start but the way down to it.
    let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
    assert!(highest < -3.0 + 2.0 + 1e-9, "{highest}");
    let length = |p: &Project| build(p, "j", Part::Pocket).unwrap().stats.cutting_length;
    assert!(length(&p) < length(&pocket(0.0)));

    // It has to start above its floor.
    let reasons = build(&pocket(5.0), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert!(reasons.contains("starts 5 mm deep"), "{reasons}");
    assert!(pocket(5.0).validate().is_ok());
    assert!(pocket(-1.0).validate().is_err());
    use crate::project::project_to_file_json;
    assert!(!project_to_file_json(&pocket(0.0)).contains("startDepth"));
    assert!(project_to_file_json(&pocket(3.0)).contains("\"startDepth\": 3"));
}

#[test]
fn a_pocket_as_deep_as_the_stock_or_deeper_cuts_holes_with_a_warning() {
    let pocket = |depth: f64, start_depth: f64| {
        let mut p = op_project(Task::Pocket {
            start_depth,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        p.base.thickness = 0.8;
        p
    };
    // 0.2 mm past the bottom: built and simulated without problems.
    let p = pocket(1.0, 0.0);
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert!((preview.built.stock.through - 0.2).abs() < 1e-9);
    let bottom = cuts(&preview.built)
        .iter()
        .map(|q| q[2])
        .fold(f64::INFINITY, f64::min);
    assert!((bottom + 1.0).abs() < 1e-9, "bottom at {bottom}");
    let notes = preview.built.notes.join(" | ");
    assert!(notes.contains("cut right through as holes"), "{notes}");
    let to_do = preview.built.before.join(" | ");
    assert!(to_do.contains("0.2 mm past its bottom"), "{to_do}");
    assert!(!to_do.contains("tape"), "{to_do}");

    // Exactly as deep as the stock: a hole, nothing cut below it, but the
    // tool reaches what is under it.
    let built = build(&pocket(0.8, 0.0), "j", Part::Pocket).unwrap();
    assert_eq!(built.stock.through, 0.0);
    assert!(built.notes.iter().any(|w| w.contains("as holes")));
    let to_do = built.before.join(" | ");
    assert!(
        to_do.contains("spoilboard") && to_do.contains("down to its bottom"),
        "{to_do}"
    );

    // Not as deep: no warning.
    let built = build(&pocket(0.5, 0.0), "j", Part::Pocket).unwrap();
    assert_eq!(built.stock.through, 0.0);
    assert!(!built.notes.iter().any(|w| w.contains("as holes")));
    assert!(!built.before.iter().any(|w| w.contains("spoilboard")));

    // An island in a shape cut through comes loose.
    let mut ring = pocket(1.0, 0.0);
    ring.design.as_mut().unwrap().regions[0].holes =
        vec![vec![[15.0, 10.0], [15.0, 20.0], [25.0, 20.0], [25.0, 10.0]]];
    let built = build(&ring, "j", Part::Pocket).unwrap();
    assert!(
        built.before.iter().any(|w| w.contains("tape")),
        "{:?}",
        built.before
    );
    // So does the stock on either side of a strip right across it, exactly
    // as deep as the stock too.
    for depth in [1.0, 0.8] {
        let mut strip = pocket(depth, 0.0);
        strip.design.as_mut().unwrap().regions[0].outer =
            vec![[-5.0, 10.0], [65.0, 10.0], [65.0, 20.0], [-5.0, 20.0]];
        let built = build(&strip, "j", Part::Pocket).unwrap();
        assert!(
            built.before.iter().any(|w| w.contains("tape")),
            "{:?}",
            built.before
        );
        // Not as deep, nothing comes loose.
        let mut shallow = strip.clone();
        if let Task::Pocket { depth, .. } = &mut shallow.steps[0].task {
            *depth = 0.5;
        }
        let built = build(&shallow, "j", Part::Pocket).unwrap();
        assert!(
            !built.before.iter().any(|w| w.contains("tape")),
            "{:?}",
            built.before
        );
    }
    // A notch in the edge of the stock leaves it whole.
    let mut notch = pocket(1.0, 0.0);
    notch.design.as_mut().unwrap().regions[0].outer =
        vec![[-5.0, 10.0], [20.0, 10.0], [20.0, 20.0], [-5.0, 20.0]];
    let built = build(&notch, "j", Part::Pocket).unwrap();
    assert!(
        !built.before.iter().any(|w| w.contains("tape")),
        "{:?}",
        built.before
    );

    // A start below the bottom of the stock leaves nothing to cut.
    let reasons = build(&pocket(1.0, 0.9), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert!(reasons.contains("stock is only 0.8 mm thick"), "{reasons}");
    // A start inside it is fine.
    assert!(build(&pocket(1.0, 0.5), "j", Part::Pocket).is_ok());
}


#[test]
fn a_pocket_cut_side_to_side_matches_one_cut_in_rings() {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    p.steps[0].region_ids = vec![0, 1];
    let rings = preview(&p, "j", Part::Pocket).unwrap();
    if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
        *pattern = Pattern::Raster;
    }
    let across = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(across.problems, []);
    let (worst, share) = compare(&rings.map, &across.map, 0.05);
    assert!(
        share < 0.002,
        "{share} of the cells differ, by up to {worst} mm"
    );
    // Straight passes along X make up most of the cutting.
    let (mut level, mut all) = (0.0, 0.0);
    for s in across
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
    {
        all += s.length();
        if s.from[1] == s.to[1] && s.from[2] == s.to[2] {
            level += s.length();
        }
    }
    assert!(level > 0.5 * all, "{level} of {all} mm");
}

#[test]
fn pocket_passes_run_the_way_that_is_asked_for() {
    // The test rectangle is wider than it is deep, so its longer side is X.
    let pocket = |direction| {
        let p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction,
            depth: 2.5,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        // How far the level cuts travel along X only, and along Y only.
        let level = |axis: usize| {
            preview
                .built
                .interpreted
                .segments
                .iter()
                .filter(|s| {
                    !s.rapid && s.from[2] == s.to[2] && s.from[1 - axis] == s.to[1 - axis]
                })
                .map(|s| (s.to[axis] - s.from[axis]).abs())
                .sum::<f64>()
        };
        (level(0), level(1), preview.map)
    };
    let (x, y, longer) = pocket(PassDirection::Longer);
    assert!(
        x > 2.0 * y,
        "along the longer side: {x} along X, {y} along Y"
    );
    let (x2, y2, _) = pocket(PassDirection::X);
    assert_eq!((x2, y2), (x, y));
    let (x, y, across) = pocket(PassDirection::Y);
    assert!(y > 2.0 * x, "along Y: {x} along X, {y} along Y");
    // Either way the same material is gone.
    let (worst, share) = compare(&longer, &across, 0.05);
    assert!(
        share < 0.002,
        "{share} of the cells differ, by up to {worst} mm"
    );

    // A file without a direction means the longer side, and one with it keeps it.
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Y,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    let text = crate::project::project_to_file_json(&p);
    assert!(text.contains("\"direction\": \"y\""));
    assert_eq!(crate::project::project_from_file_json(&text).unwrap(), p);
    if let Task::Pocket { direction, .. } = &mut p.steps[0].task {
        *direction = PassDirection::Longer;
    }
    assert!(!crate::project::project_to_file_json(&p).contains("direction"));
}

/// A pocket whose end mill steps down by no number above 0 is refused in
/// words, alone or after a larger end mill that would do, and nothing is
/// built: at 0 it cleared level after level for ever, below 0 or with no
/// number it cleared the whole depth in one level.
#[test]
fn a_pocket_refuses_a_stepdown_that_is_not_above_0() {
    let p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    refuses_bad_stepdowns(&p, "j", Part::Pocket, "t-endmill");
    let mut two = p.clone();
    two.tools.push(big_end_mill());
    if let Task::Pocket { clearing_tool_ids, .. } = &mut two.steps[0].task {
        *clearing_tool_ids = vec!["t-big".into(), "t-endmill".into()];
    }
    assert!(build(&two, "j", Part::Pocket).is_ok());
    refuses_bad_stepdowns(&two, "j", Part::Pocket, "t-endmill");
    refuses_bad_stepdowns(&two, "j", Part::Pocket, "t-big");
}
