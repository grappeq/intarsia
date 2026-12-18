use super::*;

#[test]
fn a_contour_keeps_the_tool_on_its_side_of_the_outline() {
    let shape = rectangle();
    for (side, inside, away) in [
        (Side::Outside, false, 1.5875),
        (Side::Inside, true, 1.5875),
        (Side::On, true, 0.0),
    ] {
        let p = op_project(Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side,
            depth: Some(3.0),
            start_depth: 0.0,
            tabs: false,
            tool_id: Some("t-endmill".into()),
        });
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(preview.built.stock.through, 0.0);
        let cuts = cuts(&preview.built);
        assert!(cuts.iter().any(|q| (q[2] + 3.0).abs() < 1e-9));
        for q in cuts {
            let xy = [q[0], q[1]];
            let edge = shape.distance_to_boundary(xy);
            // On its track, or 0.1 mm further from the material that stays
            // while cutting down, before the edge is finished.
            assert!(
                (edge - away).abs() < 0.01 || (away > 0.0 && (edge - away - 0.1).abs() < 0.01),
                "{side:?}: {edge} from the outline"
            );
            if away > 0.0 {
                assert_eq!(shape.contains(xy), inside, "{side:?}: wrong side at {xy:?}");
            }
            assert!(q[2] >= -3.0 - 1e-9);
        }
    }
}

/// A contour 2 mm deep with the 60° V-bit, whose tip is 0.1 mm wide.
pub(super) fn engraving(side: Side, depth: Option<f64>, start_depth: f64, tabs: bool) -> Project {
    op_project(Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side,
        depth,
        start_depth,
        tabs,
        tool_id: Some("t-vbit".into()),
    })
}

#[test]
fn a_contour_with_a_v_bit_cuts_a_line_as_wide_as_its_depth_makes_it() {
    let shape = rectangle();
    // Half the line at the surface: the tip's 0.05 and 2 mm of a 30° slope.
    let half = 0.05 + 2.0 * 30f64.to_radians().tan();
    for (side, inside, away) in [
        (Side::Outside, false, half),
        (Side::Inside, true, half),
        (Side::On, true, 0.0),
    ] {
        let preview = preview(&engraving(side, Some(2.0), 0.0, false), "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{side:?}");
        let cuts = cuts(&preview.built);
        for q in &cuts {
            let xy = [q[0], q[1]];
            let edge = shape.distance_to_boundary(xy);
            assert!((edge - away).abs() < 0.01, "{side:?}: {edge} from the outline");
            if away > 0.0 {
                assert_eq!(shape.contains(xy), inside, "{side:?}: wrong side at {xy:?}");
            }
        }
        // Two passes of the row's 1 mm, each gone straight down into:
        // a V-bit does not ramp.
        let mut levels: Vec<i64> = preview
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && s.from[2] == s.to[2])
            .map(|s| (s.to[2] * 1000.0).round() as i64)
            .collect();
        levels.dedup();
        assert_eq!(levels, [-1000, -2000], "{side:?}");
        let descents: Vec<_> = preview
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && s.from[2] != s.to[2])
            .collect();
        assert!(descents.len() >= 2, "{side:?}");
        assert!(descents.iter().all(|s| s.from[0] == s.to[0] && s.from[1] == s.to[1]));
        // The groove is there in the stock: full depth on the track,
        // and the surface untouched beyond the line's width.
        let map = &preview.map;
        let mut deepest = 0.0f64;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let p = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                deepest = deepest.min(z);
                let from_track = (shape.distance_to_boundary(p) - away).abs();
                if away == 0.0 && from_track > half + 2.0 * map.cell {
                    assert_eq!(z, 0.0, "cut beside the line at {p:?}");
                }
            }
        }
        assert!(deepest < -1.7, "{side:?}: {deepest}");
    }
}

#[test]
fn a_contour_with_a_v_bit_is_held_to_what_a_v_bit_can_do() {
    let reasons = |p: &Project| build(p, "j", Part::Pocket).unwrap_err().join(" | ");
    // Not through the stock, and without tabs.
    let said = reasons(&engraving(Side::On, None, 0.0, true));
    assert!(said.contains("does not cut through the stock"), "{said}");
    assert!(said.contains("leaves no tabs"), "{said}");
    // Deeper than the stock, it is not offered a cut through it.
    let mut deep = engraving(Side::On, Some(20.0), 0.0, false);
    deep.base.thickness = 18.0;
    assert_eq!(
        reasons(&deep),
        "The cut is 20 mm deep but the stock is only 18 mm thick. \"60° V-groove Ø12 S6\" is a V-bit, which does not cut through the stock: make the cut shallower."
    );
    // An end mill is.
    let mut milled = deep.clone();
    if let Task::Contour { tool_id, .. } = &mut milled.steps[0].task {
        *tool_id = Some("t-endmill".into());
    }
    let said = reasons(&milled);
    assert!(
        said.contains("To cut right through, choose \"through the stock\"."),
        "{said}"
    );
    // No deeper than its cone is high: 1.45 mm of slope at 30° a side.
    let mut narrow = engraving(Side::On, Some(3.0), 0.0, false);
    narrow.tools[1].diameter = 3.0;
    assert_eq!(
        reasons(&narrow),
        "The cut goes 3 mm deep, but the cutting edges of \"60° V-groove Ø12 S6\" only reach 2.51 mm up from its tip."
    );
    narrow.steps[0].task = Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side: Side::On,
        depth: Some(2.5),
        start_depth: 0.0,
        tabs: false,
        tool_id: Some("t-vbit".into()),
    };
    assert!(build(&narrow, "j", Part::Pocket).is_ok());
    // Nor deeper than its cutting edges are long.
    narrow.tools[1].flute_length = Some(2.0);
    assert!(reasons(&narrow).contains("only reach 2 mm up"));
    // Shapes closer than the line is wide cannot be told apart.
    let mut close = engraving(Side::Outside, Some(2.0), 0.0, false);
    let design = close.design.as_mut().unwrap();
    let mut second = design.regions[0].clone();
    second.id = 7;
    for p in &mut second.outer {
        p[0] += 31.5;
    }
    design.regions.push(second);
    design.width += 40.0;
    close.steps[0].region_ids = vec![0, 7];
    let said = reasons(&close);
    assert!(said.contains("closer together than the line \"60° V-groove Ø12 S6\" cuts is wide (2.409 mm)"), "{said}");
}

#[test]
fn a_contour_with_a_v_bit_can_start_below_the_surface() {
    let mut p = engraving(Side::On, Some(3.0), 1.0, false);
    p.base.thickness = 8.0;
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let cuts = cuts(&preview.built);
    let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((lowest + 3.0).abs() < 1e-9, "{lowest}");
    // The file says how wide the material above has to be gone: the cone
    // at the surface, 3 mm above its 0.1 mm tip at 30° a side.
    assert_eq!(
        preview.built.before,
        ["Make sure the material above the start is gone at least 3.57 mm wide along the line: \"60° V-groove Ø12 S6\" is that wide at the surface."]
    );
    // No wider than the bit itself.
    let mut narrow = p.clone();
    narrow.tools[1].diameter = 3.0;
    if let Task::Contour { depth, start_depth, .. } = &mut narrow.steps[0].task {
        (*depth, *start_depth) = (Some(6.0), 4.0);
    }
    let before = build(&narrow, "j", Part::Pocket).unwrap().before.join(" | ");
    assert!(before.contains("at least 3 mm wide"), "{before}");
    // From the surface nothing has to be gone.
    assert!(build(&engraving(Side::On, Some(2.0), 0.0, false), "j", Part::Pocket)
        .unwrap()
        .before
        .is_empty());
    // It has to start above where it ends.
    let mut flat = engraving(Side::On, Some(3.0), 3.0, false);
    flat.base.thickness = 8.0;
    let reasons = build(&flat, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("starts 3 mm deep"), "{reasons}");
}

/// A 3 mm ball end mill whose flutes are 8 mm long, 1 mm a pass.
pub(super) fn ball_end() -> Tool {
    Tool {
        id: "t-ball".into(),
        flute_length: Some(8.0),
        length: Some(38.0),
        flutes: Some(2),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 600.0, 150.0, 0.3, 1.0)],
        ..Tool::new("Ø3 Ball", ToolKind::BallEnd, 3.0)
    }
}

/// The test board with the ball end mill, 18 mm thick, and one step on
/// the rectangle: a contour with `tool`.
fn ball_contour(side: Side, depth: Option<f64>, start_depth: f64, tabs: bool, tool: &str) -> Project {
    let mut p = op_project(Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side,
        depth,
        start_depth,
        tabs,
        tool_id: Some(tool.into()),
    });
    p.tools.push(ball_end());
    p.base.thickness = 18.0;
    p
}

fn tool_of<'a>(p: &'a Project, id: &str) -> &'a Tool {
    p.tools.iter().find(|t| t.id == id).unwrap()
}

/// The depths below the surface the cutting moves of a file run level
/// at, in thousandths, in their order, each once in a row.
fn levels_of(built: &Built) -> Vec<i64> {
    let mut levels: Vec<i64> = built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid && s.from[2] == s.to[2])
        .map(|s| (s.to[2] * 1000.0).round() as i64)
        .collect();
    levels.dedup();
    levels
}

/// Checks the simulated stock across a groove `tool` cut with its tip
/// `depth` deep along Y = `y`, between X `x0` and `x1`: every cell as
/// deep as the tool's underside leaves it, within what that changes
/// across a cell, and the surface untouched past the groove's width.
/// Returns the deepest of them.
fn groove_across(map: &HeightMap, tool: &Tool, depth: f64, y: f64, x0: f64, x1: f64) -> f64 {
    let left = |r: f64| -(depth - tool.underside_height(r).unwrap_or(f64::INFINITY)).max(0.0);
    let half = tool.cutting_width_at(depth) / 2.0;
    let mut deepest = 0.0f64;
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let p = map.centre(ix, iy);
            if p[0] < x0 || p[0] > x1 {
                continue;
            }
            let r = (p[1] - y).abs();
            let z = map.at(ix, iy) as f64;
            let room = [-0.5, 0.5].map(|d| (left((r + d * map.cell).max(0.0)) - left(r)).abs()).into_iter().fold(0.0, f64::max);
            assert!((z - left(r)).abs() <= room + 0.003, "at {p:?}, {r} mm across: {z}, not {}", left(r));
            if r > half + map.cell {
                assert_eq!(z, 0.0, "cut beside the groove at {p:?}");
            }
            deepest = deepest.min(z);
        }
    }
    deepest
}

/// A ball end mill on an open line, 0.5 mm deep: one pass along the line
/// at Z -0.5, and a groove with a round bottom, as wide at the surface as
/// the ball is 0.5 mm up from its tip. If this fails, a ball is cut with
/// as a flat end mill, or its groove is not where it is drawn.
#[test]
fn a_ball_end_mill_cuts_a_round_bottomed_groove_along_a_line() {
    let p = with_line(ball_contour(Side::On, Some(0.5), 0.0, false, "t-ball"), vec![[8.0, 15.0], [32.0, 15.0]], &[5]);
    let preview_of_step = |p: &Project| preview(p, "j", Part::Pocket).unwrap();
    let preview = preview_of_step(&p);
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(levels_of(built), [-500]);
    for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
        for q in [s.from, s.to] {
            assert!((q[1] - 15.0).abs() < 1e-9 && q[0] >= 8.0 - 1e-9 && q[0] <= 32.0 + 1e-9, "off the line at {q:?}");
        }
    }
    assert!(built.gcode.contains("Z-0.5"), "{}", built.gcode);
    let ball = tool_of(&p, "t-ball");
    assert!((ball.cutting_width_at(0.5) - 2.0 * 1.25f64.sqrt()).abs() < 1e-12);
    let deepest = groove_across(&preview.map, ball, 0.5, 15.0, 10.0, 30.0);
    assert!((deepest + 0.5).abs() < 0.003, "{deepest}");
    // Neither ramped nor finished: straight down, as a V-bit goes.
    assert!(built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid && s.from[2] != s.to[2])
        .all(|s| s.from[0] == s.to[0] && s.from[1] == s.to[1]));
    assert!(built.tabs.is_empty());
    // Deeper than its ball, as wide as the tool, in passes of the row's 1 mm.
    let mut p = p;
    if let Task::Contour { depth, .. } = &mut p.steps[0].task {
        *depth = Some(2.5);
    }
    let deeper = preview_of_step(&p);
    assert_eq!(deeper.problems, []);
    assert_eq!(levels_of(&deeper.built), [-833, -1667, -2500]);
    let ball = tool_of(&p, "t-ball");
    assert_eq!(ball.cutting_width_at(2.5), 3.0);
    let deepest = groove_across(&deeper.map, ball, 2.5, 15.0, 10.0, 30.0);
    assert!((deepest + 2.5).abs() < 0.003, "{deepest}");
}

/// Outside and inside the rectangle the centre of a ball runs half the
/// width it cuts at its depth from the outline, on that side. If this
/// fails, the groove is cut into the shape it is to go round, or away
/// from its edge.
#[test]
fn a_ball_runs_half_its_cut_off_the_outline() {
    let shape = rectangle();
    for (id, depth) in [("t-ball", 0.5), ("t-ball", 2.5)] {
        let p = ball_contour(Side::On, Some(depth), 0.0, false, id);
        let half = tool_of(&p, id).cutting_width_at(depth) / 2.0;
        for (side, inside, away) in [(Side::Outside, false, half), (Side::Inside, true, half), (Side::On, true, 0.0)] {
            let mut p = p.clone();
            if let Task::Contour { side: s, .. } = &mut p.steps[0].task {
                *s = side;
            }
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{id} {depth} {side:?}");
            for q in cuts(&preview.built) {
                let xy = [q[0], q[1]];
                let edge = shape.distance_to_boundary(xy);
                assert!((edge - away).abs() < 0.01, "{id} {depth} {side:?}: {edge} from the outline, not {away}");
                if away > 0.0 {
                    assert_eq!(shape.contains(xy), inside, "{id} {side:?}: wrong side at {xy:?}");
                }
                assert!(q[2] >= -depth - 1e-9);
            }
            assert_eq!(*levels_of(&preview.built).last().unwrap(), -(depth * 1000.0).round() as i64);
        }
    }
}

/// What a ball cannot do is refused in its own words, and what is too
/// deep for it. If this fails, a ball is sent through the stock or past
/// its flutes.
#[test]
fn a_contour_with_a_ball_is_held_to_what_a_ball_can_do() {
    let reasons = |p: &Project| build(p, "j", Part::Pocket).unwrap_err();
    for (id, name, kind) in [("t-ball", "Ø3 Ball", "a ball end mill")] {
        assert_eq!(
            reasons(&ball_contour(Side::On, None, 0.0, true, id)),
            [
                format!("\"{name}\" is {kind}, which does not cut through the stock. Give the cut a depth."),
                format!("\"{name}\" is {kind}, which leaves no tabs. Turn the tabs off."),
            ]
        );
        assert_eq!(
            reasons(&ball_contour(Side::Outside, Some(2.0), 0.0, true, id)),
            [format!("\"{name}\" is {kind}, which leaves no tabs. Turn the tabs off.")]
        );
        let said = reasons(&ball_contour(Side::On, Some(20.0), 0.0, false, id));
        assert_eq!(
            said[0],
            format!("The cut is 20 mm deep but the stock is only 18 mm thick. \"{name}\" is {kind}, which does not cut through the stock: make the cut shallower.")
        );
    }
    // A ball end mill deeper than its flutes are long, as an end mill.
    let mut p = ball_contour(Side::On, Some(2.5), 0.0, false, "t-ball");
    p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().flute_length = Some(2.0);
    assert_eq!(reasons(&p), ["The cut goes 2.5 mm deep, but the cutting edges of \"Ø3 Ball\" are only 2 mm long."]);
    // Shapes closer than the groove is wide cannot be told apart.
    let mut close = ball_contour(Side::Outside, Some(2.0), 0.0, false, "t-ball");
    let design = close.design.as_mut().unwrap();
    let mut second = design.regions[0].clone();
    second.id = 7;
    for p in &mut second.outer {
        p[0] += 32.0;
    }
    design.regions.push(second);
    design.width += 40.0;
    close.steps[0].region_ids = vec![0, 7];
    let said = reasons(&close).join(" | ");
    assert!(said.contains("closer together than the line \"Ø3 Ball\" cuts is wide (3 mm)"), "{said}");
}

/// A ball below a start: what has to be gone above it is as wide as the
/// ball cuts at the surface.
#[test]
fn a_ball_can_start_below_the_surface() {
    let mut p = with_line(ball_contour(Side::On, Some(1.2), 0.5, false, "t-ball"), vec![[8.0, 15.0], [32.0, 15.0]], &[5]);
    p.base.thickness = 8.0;
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(levels_of(&preview.built), [-1200]);
    // 2 sqrt(1.2 × 1.8) = 2.939 mm.
    assert_eq!(
        preview.built.before,
        ["Make sure the material above the start is gone at least 2.94 mm wide along the line: \"Ø3 Ball\" is that wide at the surface."]
    );
}

/// Every operation but a contour refuses a ball end mill, saying why; other wrong kinds are told as they were. If this
/// fails, a ball is run as a flat end mill, a drill or a V-bit.
#[test]
fn every_other_operation_refuses_a_ball() {
    let said = |p: &Project, part: Part| build(p, "j", part).unwrap_err().join(" | ");
    let ball = "\"Ø3 Ball\" is a ball end mill";
    let with = |task: Task| {
        let mut p = op_project(task);
        p.tools.push(ball_end());
        p.base.thickness = 18.0;
        p
    };
    let pocket = |id: &str| {
        with(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth: 2.0,
            clearing_tool_ids: vec![id.into()],
            rest: false,
        })
    };
    let facing = |id: &str| {
        with(Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 2.0,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some(id.into()),
        })
    };
    let drilling = |id: &str| {
        let mut p = with(Task::Drill {
            depth: Some(3.0),
            depth_of: DrillDepth::Point,
            start_depth: 0.0,
            pause: 0,
            tool_id: Some(id.into()),
        });
        p.design.as_mut().unwrap().regions.push(drawn_circle(10, [50.0, 30.0], 3.0));
        p.steps[0].region_ids = vec![10];
        p
    };
    let chamfer = |id: &str| {
        with(Task::Chamfer {
            side: Side::Outside,
            width: 1.0,
            start_depth: 0.0,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some(id.into()),
        })
    };
    for (p, why) in [
        (pocket("t-ball"), format!("{ball}, which leaves no flat floor: a pocket takes a flat end mill.")),
        (facing("t-ball"), format!("{ball}, which leaves no flat floor: a facing takes a flat end mill.")),
        (drilling("t-ball"), format!("{ball}, which leaves a round bottom: a drilling takes a drill or a flat end mill.")),
        (chamfer("t-ball"), format!("{ball}, which cuts no bevel or rounded edge: a chamfer takes a V-bit or a corner-rounding bit.")),
    ] {
        let got = said(&p, Part::Pocket);
        assert!(got.contains(&why), "{why} — {got}");
    }
    // The inlays: a flat one's end mills, a V-carve's end mills and V-bit,
    // and what cuts a plug out.
    let mut flat = project();
    flat.tools.push(ball_end());
    if let Task::Flat { clearing_tool_ids, .. } = &mut flat.steps[0].task {
        *clearing_tool_ids = vec!["t-ball".into()];
    }
    assert!(said(&flat, Part::Pocket).contains(&format!("{ball}, which leaves no flat floor: an inlay takes a flat end mill.")));
    let mut vcarve = vcarve_project(true);
    vcarve.tools.push(ball_end());
    if let Task::Vcarve { vbit_tool_id, clearing_tool_ids, .. } = &mut vcarve.steps[0].task {
        *vbit_tool_id = Some("t-ball".into());
        *clearing_tool_ids = vec!["t-ball".into()];
    }
    let got = said(&vcarve, Part::Pocket);
    assert!(got.contains(&format!("{ball}, which has no point for sharp corners: a V-carve takes a V-bit.")), "{got}");
    assert!(got.contains(&format!("{ball}, which leaves no flat floor: an inlay takes a flat end mill.")), "{got}");
    let mut plug = vcarve_project(false);
    plug.tools.push(ball_end());
    set_cut_out(&mut plug, true, true);
    plug.steps[0].cut_out_tool_id = Some("t-ball".into());
    let got = said(&plug, Part::Plug);
    assert!(got.contains(&format!("{ball}, which does not cut a square wall to the bottom: a plug is cut out with a flat end mill.")), "{got}");
    // Other kinds are told as before.
    assert!(said(&pocket("t-vbit"), Part::Pocket).contains("\"60° V-groove Ø12 S6\" is not an end mill."));
    plug.steps[0].cut_out_tool_id = Some("t-vbit".into());
    assert!(said(&plug, Part::Plug).contains("is not an end mill to cut the plug out"));
    // A contour asks for any of its three kinds.
    let mut drill = ball_contour(Side::On, Some(1.0), 0.0, false, "t-drill");
    drill.tools.push(twist_drill());
    assert_eq!(
        said(&drill, Part::Pocket),
        "\"Ø3 Drill\" is not an end mill, a ball end mill or a V-bit."
    );
    let mut none = drill;
    if let Task::Contour { tool_id, .. } = &mut none.steps[0].task {
        *tool_id = None;
    }
    assert_eq!(said(&none, Part::Pocket), "Choose an end mill, a ball end mill or a V-bit.");
}

/// The test board's project with an open line added to its drawing, id
/// 5, and the step set to cut `ids`.
pub(super) fn with_line(mut p: Project, points: Vec<[f64; 2]>, ids: &[u32]) -> Project {
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: true,
        id: 5,
        color: None,
        layer: 0,
        outer: points,
        holes: vec![],
        feature: None,
    });
    p.steps[0].region_ids = ids.to_vec();
    p
}

pub(super) fn line_contour(depth: Option<f64>, start_depth: f64, tabs: bool, tool: &str) -> Project {
    with_line(
        op_project(Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::Outside,
            depth,
            start_depth,
            tabs,
            tool_id: Some(tool.into()),
        }),
        vec![[8.0, 15.0], [32.0, 15.0]],
        &[5],
    )
}

#[test]
fn a_contour_from_a_start_depth_with_a_finishing_pass_simulates_clean_on_every_side() {
    for side in [Side::Outside, Side::Inside, Side::On] {
        for depth in [None, Some(3.0)] {
            for tabs in [false, true] {
                for start_depth in [0.5, 1.0, 2.5] {
                    let p = op_project(Task::Contour {
                        tabs_at: Vec::new(),
                        tabs_free: Vec::new(),
                        tabs_by: Default::default(),
                        side,
                        depth,
                        start_depth,
                        tabs,
                        tool_id: Some("t-endmill".into()),
                    });
                    assert!(p.setup.finish_allowance > 0.0);
                    let preview = preview(&p, "j", Part::Pocket).unwrap();
                    assert_eq!(
                        preview.problems,
                        [],
                        "{side:?} depth {depth:?} tabs {tabs} start {start_depth}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_contour_round_a_curve_from_a_start_depth_simulates_clean() {
    // Round shapes, whose tracks are written as arcs fitted to them.
    for (radius, corners) in [(8.0, 64), (5.0, 180), (9.5, 24)] {
        for side in [Side::Outside, Side::Inside, Side::On] {
            for start_depth in [1.5, 2.5] {
                let mut p = op_project(Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side,
                    depth: None,
                    start_depth,
                    tabs: false,
                    tool_id: Some("t-endmill".into()),
                });
                p.design.as_mut().unwrap().regions[0].outer = (0..corners)
                    .map(|i| {
                        let a = i as f64 * std::f64::consts::TAU / corners as f64;
                        [20.0 + radius * a.cos(), 15.0 + radius * a.sin()]
                    })
                    .collect();
                let preview = preview(&p, "j", Part::Pocket).unwrap();
                assert_eq!(
                    preview.problems,
                    [],
                    "{side:?} radius {radius} of {corners} start {start_depth}"
                );
            }
        }
    }
}

fn cuts_of(preview: &Preview) -> Vec<[f64; 3]> {
    cuts(&preview.built)
}

/// How deep the simulated stock is cut at a point.
fn depth_at(map: &HeightMap, at: [f64; 2]) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let d = distance(map.centre(ix, iy), at);
            if d < best.0 {
                best = (d, map.at(ix, iy) as f64);
            }
        }
    }
    best.1
}

#[test]
fn a_contour_runs_an_end_mill_along_an_open_line_and_back() {
    let preview = preview(&line_contour(Some(3.0), 0.0, false, "t-endmill"), "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(preview.built.warnings, Vec::<String>::new());
    // On the line whatever the side says: a line has no inside.
    let cuts = cuts(&preview.built);
    for q in &cuts {
        assert!((q[1] - 15.0).abs() < 1e-9 && q[0] > 8.0 - 1e-9 && q[0] < 32.0 + 1e-9, "{q:?}");
        assert!(q[2] >= -3.0 - 1e-9);
    }
    // Five passes of the row's 0.62 mm, one way and then the other.
    let ends: Vec<(i64, i64)> = preview
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid && s.from[2] == s.to[2] && (s.from[0] - s.to[0]).abs() > 20.0)
        .map(|s| (s.to[0].round() as i64, (s.to[2] * 1000.0).round() as i64))
        .collect();
    assert_eq!(ends, [(32, -600), (8, -1200), (32, -1800), (8, -2400), (32, -3000)]);
    // The tool goes down along the line, not straight into the material.
    let descents: Vec<_> = preview
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid && s.to[2] < s.from[2] && s.to[2] < -0.6 - 1e-9)
        .collect();
    assert!(descents.len() >= 4, "{}", descents.len());
    assert!(descents.iter().all(|s| (s.from[0] - s.to[0]).abs() > 1e-6));
    // A slot as wide as the tool, to its depth from end to end: the
    // way down leaves no wedge at either end.
    let map = &preview.map;
    for x in [8.0, 9.0, 20.0, 31.0, 32.0] {
        assert!((depth_at(map, [x, 15.0]) + 3.0).abs() < 0.01, "at {x}");
    }
    assert!((depth_at(map, [20.0, 16.4]) + 3.0).abs() < 0.01);
    assert_eq!(depth_at(map, [20.0, 17.0]), 0.0);
    assert_eq!(depth_at(map, [5.0, 15.0]), 0.0);
    assert_eq!(preview.built.shapes, Some([8.0, 15.0, 32.0, 15.0]));
}

#[test]
fn a_line_cut_through_the_stock_is_a_slot_without_tabs() {
    let p = line_contour(None, 0.0, true, "t-endmill");
    let bottom = p.base.thickness + Setup::of(&p, &p.steps[0]).through_cut;
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let lowest = cuts(&preview.built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((lowest + bottom).abs() < 1e-9, "{lowest}");
    // Nothing is said of tabs or of a part coming loose: a line frees none.
    assert_eq!(preview.built.warnings, Vec::<String>::new());
    let before = preview.built.before.join(" | ");
    assert!(before.contains("Put a spoilboard under the stock"), "{before}");
    assert!(!before.contains("tape"), "{before}");
}

#[test]
fn a_v_bit_engraves_an_open_line() {
    let p = with_line(
        engraving(Side::Inside, Some(2.0), 0.0, false),
        vec![[8.0, 8.0], [20.0, 8.0], [20.0, 20.0]],
        &[5],
    );
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    // Straight down at an end, then along the line and back.
    let segments = &preview.built.interpreted.segments;
    let descents: Vec<_> = segments
        .iter()
        .filter(|s| !s.rapid && s.from[2] != s.to[2])
        .collect();
    assert_eq!(descents.len(), 2);
    assert!(descents.iter().all(|s| s.from[0] == s.to[0] && s.from[1] == s.to[1]));
    let levels: Vec<i64> = segments
        .iter()
        .filter(|s| !s.rapid && s.from[2] == s.to[2])
        .map(|s| (s.to[2] * 1000.0).round() as i64)
        .collect();
    assert_eq!(levels, [-1000, -1000, -2000, -2000]);
    let map = &preview.map;
    for at in [[8.0, 8.0], [14.0, 8.0], [20.0, 8.0], [20.0, 14.0], [20.0, 20.0]] {
        assert!(depth_at(map, at) < -1.9, "at {at:?}");
    }
    assert_eq!(depth_at(map, [14.0, 10.0]), 0.0);
}

#[test]
fn a_contour_cuts_shapes_and_lines_together_and_a_line_can_start_lower() {
    let mut p = line_contour(Some(3.0), 0.0, false, "t-endmill");
    p.design.as_mut().unwrap().regions[2].outer = vec![[2.0, 28.0], [38.0, 28.0]];
    p.steps[0].region_ids = vec![0, 5];
    let both = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(both.problems, []);
    let cuts = cuts(&both.built);
    assert!(cuts.iter().any(|q| (q[1] - 28.0).abs() < 1e-9));
    // The shape is cut on its outline too, though the step says outside:
    // with a line among them there is one way to cut, on the line.
    let on_shape: Vec<f64> = cuts
        .iter()
        .filter(|q| (q[1] - 28.0).abs() > 1e-9)
        .map(|q| rectangle().distance_to_boundary([q[0], q[1]]))
        .collect();
    assert!(!on_shape.is_empty() && on_shape.iter().all(|d| *d < 0.01), "{on_shape:?}");
    // Without the line the same step keeps to the outside of the shape.
    p.steps[0].region_ids = vec![0];
    let alone = preview(&p, "j", Part::Pocket).unwrap();
    assert!(cuts_of(&alone).iter().all(|q| (rectangle().distance_to_boundary([q[0], q[1]]) - 1.5875).abs() < 0.11));

    // Below the surface the file alone is simulated with the material over
    // the line gone, as over an outline.
    let mut lowered = line_contour(Some(5.0), 3.0, false, "t-endmill");
    lowered.base.thickness = 8.0;
    let preview = preview(&lowered, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert!((depth_at(&preview.map, [20.0, 15.0]) + 5.0).abs() < 0.01);
}

#[test]
fn only_a_contour_takes_open_lines() {
    let pocket = |ids: &[u32]| {
        with_line(
            op_project(Task::Pocket {
                start_depth: 0.0,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                depth: 2.0,
                clearing_tool_ids: vec!["t-endmill".into()],
                rest: false,
            }),
            vec![[8.0, 15.0], [32.0, 15.0]],
            ids,
        )
    };
    let reasons = build(&pocket(&[5]), "j", Part::Pocket).unwrap_err().join(" | ");
    assert_eq!(
        reasons,
        "What is chosen is an open line, which only a contour can run along. Choose shapes with an area."
    );
    // Beside a shape it is left out, and said to be.
    let built = build(&pocket(&[0, 5]), "j", Part::Pocket).unwrap();
    assert!(built
        .warnings
        .contains(&"An open line is left out: only a contour can run along it.".to_string()));
    let alone = build(&pocket(&[0]), "j", Part::Pocket).unwrap();
    assert_eq!(built.gcode.lines().count(), alone.gcode.lines().count());
    // A facing of lines alone does not face the whole stock instead,
    // as one without any shapes does.
    let facing = |ids: &[u32]| {
        with_line(
            op_project(Task::Facing {
                start_depth: 0.0,
                pattern: Pattern::Raster,
                direction: PassDirection::Longer,
                above: 0.0,
                above_auto: false,
                depth: 0.5,
                margin: 0.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                tool_id: Some("t-endmill".into()),
            }),
            vec![[8.0, 15.0], [32.0, 15.0]],
            ids,
        )
    };
    assert_eq!(build(&facing(&[5]), "j", Part::Pocket).unwrap_err().join(" | "), reasons);
    assert!(build(&facing(&[]), "j", Part::Pocket).is_ok());
    // Two lines are said as two.
    let mut two = pocket(&[5, 6]);
    let design = two.design.as_mut().unwrap();
    let mut second = design.regions[2].clone();
    second.id = 6;
    design.regions.push(second);
    assert!(build(&two, "j", Part::Pocket)
        .unwrap_err()
        .join(" | ")
        .starts_with("All that is chosen are open lines"));
    assert!(build(&pocket(&[]), "j", Part::Pocket).unwrap_err().join(" ").contains("no shapes"));
}

#[test]
fn a_contour_of_shapes_and_lines_through_the_stock_keeps_its_tabs_and_says_it_cuts_on_the_line() {
    let mut p = line_contour(None, 0.0, true, "t-endmill");
    p.steps[0].region_ids = vec![0, 5];
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let warnings = preview.built.warnings.join(" | ");
    // The step says outside, and is cut on the outline: that is said.
    assert!(
        warnings.contains("The shapes are cut on their outlines, not outside them: an open line is among them"),
        "{warnings}"
    );
    // The shape's tabs are left, the line has none, and the part is held.
    let notes = preview.built.notes.join(" | ");
    assert!(notes.contains("tabs 4 mm wide") || notes.contains("tabs "), "{notes}");
    let before = preview.built.before.join(" | ");
    assert!(before.contains("Put a spoilboard under the stock"), "{before}");
    assert!(!before.contains("tape"), "{before}");
    // On the line already, or with lines alone, there is nothing to say.
    if let Task::Contour { side, .. } = &mut p.steps[0].task {
        *side = Side::On;
    }
    assert!(!build(&p, "j", Part::Pocket).unwrap().warnings.join(" ").contains("not outside"));
    let alone = line_contour(Some(2.0), 0.0, false, "t-endmill");
    assert_eq!(build(&alone, "j", Part::Pocket).unwrap().warnings, Vec::<String>::new());
    // A V-bit cuts shapes and lines together, each to its depth.
    let mut engraved = with_line(engraving(Side::Inside, Some(2.0), 0.0, false), vec![[8.0, 28.0], [32.0, 28.0]], &[0, 5]);
    engraved.design.as_mut().unwrap().height = 30.0;
    let both = super::preview(&engraved, "j", Part::Pocket).unwrap();
    assert_eq!(both.problems, []);
    assert!(both.built.warnings.join(" ").contains("not inside them"));
    assert!(depth_at(&both.map, [20.0, 28.0]) < -1.9);
    assert!(depth_at(&both.map, [20.0, 5.0]) < -1.9);
}

#[test]
fn a_contour_can_start_below_the_surface() {
    let contour = |start_depth: f64, depth: Option<f64>, tabs: bool| {
        let mut p = op_project(Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::Outside,
            depth,
            start_depth,
            tabs,
            tool_id: Some("t-endmill".into()),
        });
        p.base.thickness = 8.0;
        p
    };
    let length = |p: &Project| build(p, "j", Part::Pocket).unwrap().stats.cutting_length;
    for (depth, tabs, bottom) in [(Some(5.0), false, 5.0), (None, true, 8.2)] {
        let p = contour(3.0, depth, tabs);
        // The file alone is simulated with the material above the start gone
        // where the tool runs: it comes down there fast, and that is no fault.
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{depth:?}");
        let cuts = cuts(&preview.built);
        let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + bottom).abs() < 1e-9, "{lowest}");
        // Nothing is cut above the start but the way down to it, from
        // the plunge clearance above.
        let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!((highest + 2.0).abs() < 1e-9, "{depth:?}: {highest}");
        // Less to cut than from the surface.
        assert!(length(&p) < length(&contour(0.0, depth, tabs)) - 50.0);
    }

    // It has to start above where it ends.
    let reasons = build(&contour(8.0, None, false), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert!(reasons.contains("starts 8 mm deep"), "{reasons}");
    // Not a fault of the project, which is saved as it is: of its file.
    assert!(contour(5.0, Some(5.0), false).validate().is_ok());
    let reasons = build(&contour(5.0, Some(5.0), false), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert!(reasons.contains("it goes only 5 mm deep"), "{reasons}");
    assert!(contour(-1.0, None, false).validate().is_err());
    // A file written before there was a start depth starts at the surface.
    use crate::project::project_to_file_json;
    let text = project_to_file_json(&contour(0.0, None, false));
    assert!(!text.contains("startDepth"));
    assert!(project_to_file_json(&contour(3.0, None, false)).contains("\"startDepth\": 3"));
}
// A contour never bites into the outline it runs round.

/// The tester's ring: a vertex on a straight side, 4 mm from a corner,
/// first, and a hole.
fn bitten_ring() -> (Vec<Point>, Vec<Point>) {
    let outer = vec![
        [33.194542, 72.339036],
        [29.999999977, 69.931775],
        [60.090751, 30.000000030],
        [108.008881, 66.108901],
        [77.918131, 106.040677],
    ];
    let mut hole = vec![[48.4027, 68.7736], [73.9590, 88.0316], [89.6062, 67.2671], [64.0499, 48.0090]];
    hole.reverse();
    (outer, hole)
}

/// A drawn region cut by a pocket (`side` None) or a contour on its
/// side, with a tool and numbers of its own.
struct BiteCase {
    name: &'static str,
    outer: Vec<Point>,
    holes: Vec<Vec<Point>>,
    side: Option<Side>,
    tabs: bool,
    /// None: right through.
    depth: Option<f64>,
    thickness: f64,
    /// Diameter, feed, plunge, stepover and stepdown.
    tool: (f64, f64, f64, f64, f64),
    finish: f64,
    ramp: f64,
}

impl BiteCase {
    /// A contour round `outer` and `holes`, right through 14 mm, with
    /// the 3.175 mm end mill and the usual numbers.
    fn contour(outer: Vec<Point>, holes: Vec<Vec<Point>>, side: Side, tabs: bool) -> BiteCase {
        BiteCase {
            name: "ring",
            outer,
            holes,
            side: Some(side),
            tabs,
            depth: None,
            thickness: 14.0,
            tool: (3.175, 600.0, 90.0, 1.27, 0.62),
            finish: Setup::default().finish_allowance,
            ramp: Setup::default().ramp_angle,
        }
    }

    /// The same shape cleared by a pocket 2 mm deep.
    fn pocket(self) -> BiteCase {
        BiteCase {
            side: None,
            depth: Some(2.0),
            ..self
        }
    }

    /// How much nearer the shape's outline than the tool's radius a
    /// cutting move of its file ends, on the side the tool is to keep
    /// to, or how far on the other side; 0 when none does.
    fn bite(&self) -> f64 {
        let region = Region::with_holes(self.outer.clone(), self.holes.clone());
        let shape = union(std::slice::from_ref(&region));
        let mut p = project();
        p.base.thickness = self.thickness;
        p.setup.finish_allowance = self.finish;
        p.setup.ramp_angle = self.ramp;
        let (diameter, feed, plunge, stepover, stepdown) = self.tool;
        p.tools[0] = Tool {
            id: "t-bite".into(),
            flute_length: Some(30.0),
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, feed, plunge, stepover, stepdown)],
            ..Tool::new("bite", ToolKind::FlatEnd, diameter)
        };
        let design = p.design.as_mut().unwrap();
        design.width = 240.0;
        design.height = 160.0;
        design.regions.truncate(1);
        design.regions[0].outer = self.outer.clone();
        design.regions[0].holes = self.holes.clone();
        p.steps[0].region_ids = vec![0];
        p.steps[0].task = match self.side {
            Some(side) => Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side,
                depth: self.depth,
                start_depth: 0.0,
                tabs: self.tabs,
                tool_id: Some("t-bite".into()),
            },
            None => Task::Pocket {
                depth: self.depth.unwrap_or(2.0),
                start_depth: 0.0,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                clearing_tool_ids: vec!["t-bite".into()],
                rest: false,
            },
        };
        let built = build(&p, "j", Part::Pocket).unwrap_or_else(|e| panic!("{}: {e:?}", self.name));
        let radius = diameter / 2.0;
        let inside = self.side != Some(Side::Outside);
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && s.to[2] < 0.0)
            .map(|s| {
                let q = [s.to[0], s.to[1]];
                let near = shape
                    .iter()
                    .map(|r| r.distance_to_boundary(q))
                    .fold(f64::INFINITY, f64::min);
                let on_its_side = shape.iter().any(|r| r.contains(q)) == inside;
                if on_its_side {
                    radius - near
                } else {
                    radius + near
                }
            })
            .fold(0.0, f64::max)
    }
}

/// The tester's cases that bit: rings with spikes of no width whose
/// tips are two points a hair apart, islands among them, and a hole too
/// narrow for the tool that the offset left as a ring of no area.
fn bite_cases() -> Vec<BiteCase> {
    vec![
        BiteCase {
            name: "b9_island_offset",
            outer: vec![
                [60.0, 55.0], [105.0, 55.0], [105.0, 95.0],
                [60.0, 95.0],
            ],
            holes: vec![vec![
                [79.03283529095438, 75.0496464597136], [78.55036338078524, 76.11613099813626], [78.5127434216962, 77.28606824152797],
                [78.84366183679933, 78.16375168232038], [78.92570271143283, 78.38134585008986], [79.4876012345033, 78.96596171263737],
                [79.72637194161798, 79.23521773663464], [80.4582960542606, 79.56633629672913], [80.79285648004064, 79.71768964680379],
                [81.96279372343234, 79.75530960589282], [82.16156933258185, 79.68036400878604], [82.71561131535937, 79.47147013393318],
                [83.05807133199423, 79.3423503161562], [83.91194321853901, 78.54168108597104], [84.39441512870818, 77.47519654754839],
                [84.42089961320595, 76.71378952809903], [84.41155785546025, 76.94207756054831], [84.41318969937272, 76.95355893655301],
                [84.4320350877972, 76.30525930415668], [84.27162113994781, 75.87979895117003], [84.14144675013611, 75.53451358447148],
                [84.01907579806057, 75.20998169559479], [83.8024207714702, 74.97600652446826], [83.21840656787542, 74.35610980905001],
                [82.15192202945278, 73.87363789888086], [82.02152483472348, 73.87144594090933], [81.31463961044298, 73.85671980251291],
                [81.46453111265704, 73.86153964410094], [80.98198478606105, 73.83601793979182], [80.60264664774216, 73.97904214383436],
                [79.88670717749916, 74.24897722952846], [79.35678445454296, 74.74586806281786],
            ]],
            side: None,
            tabs: false,
            depth: Some(2.0),
            thickness: 12.0,
            tool: (2.0, 600.0, 60.0, 0.5, 1.0),
            finish: 0.1,
            ramp: 15.0,
        },
        BiteCase {
            name: "b5_2799",
            outer: vec![
                [102.60199353351297, 70.77292433542962], [102.57095517859179, 70.85401318141083], [102.33213174701903, 71.50617373222009],
                [102.04103957272841, 72.23894294998496], [101.88312499903778, 72.52632876963607], [101.90822820364988, 72.4631772871622],
                [101.72152767393496, 72.83311395504545], [101.29353082335963, 73.61920038755221], [100.37225736735694, 74.89008006069498],
                [100.00046301839154, 75.28125515154628], [99.2929824489778, 76.02983686585137], [98.35251005444886, 76.79050718148866],
                [98.07417276130721, 77.01896924808486], [96.73668247601907, 77.84055287809612], [95.30339642271709, 78.48053023218968],
                [93.79883852315517, 78.92795112040172], [93.6934523557603, 78.9437455478276], [92.24875218013712, 79.17516004728644],
                [90.67965980075708, 79.2179271995656], [89.11840899066082, 79.05552081940635], [87.59171318406963, 78.69071972500083],
                [86.1256945695143, 78.12976576421624], [85.77033082874205, 77.93731072053696], [84.74543713194704, 77.38225701484748],
                [84.59894422694782, 77.27605048367704], [83.47455745880428, 76.4609835588448], [82.8989188581819, 75.91313716645588],
                [82.33480065364789, 75.38170864046565], [81.396253983731, 74.22523070670042], [81.3456682714144, 74.16289895279506],
                [80.52408464140314, 72.82540866750692], [79.88410728730958, 71.39212261420494], [79.88420728730958, 71.39512261420494],
                [79.43668639909754, 69.88756471464302], [79.1894774722128, 68.33747837162497], [79.14671031993366, 66.76838599224492],
                [79.30911670009289, 65.20713518214868], [79.31411670009288, 65.21013518214868], [79.67391779449844, 63.68043937555748],
                [80.234871755283, 62.21442076100215], [80.64297155494434, 61.46507376804423], [80.98238050465177, 60.83416332343489],
                [81.62132714061416, 59.96978637252664], [81.90365396065445, 59.563283650292135], [82.98292887903361, 58.42352684513574],
                [84.2017385667042, 57.434394462902254], [85.53922885199233, 56.612810832890986], [86.97251490529432, 55.97283347879744],
                [88.47707280485623, 55.52541259058539], [88.47717280485624, 55.52841259058539], [90.0271591478743, 55.278203663700666],
                [91.59625152725432, 55.23543651142151], [91.90439972740778, 55.27754504666108], [93.15750233735058, 55.39784289158075],
                [94.68419814394177, 55.76264398598628], [94.68919814394177, 55.76564398598628], [96.15021675849711, 56.32359794677086],
                [97.53047419606435, 57.07110669613961], [98.80135386920712, 57.9923801521423], [99.94111067436351, 59.07165507052146],
                [100.81155196382936, 60.14422937094514], [100.53169014052853, 59.79936754625288], [100.93024305659698, 60.290464758192044],
                [101.75182668660827, 61.627955043480185], [102.39180404070181, 63.061241096782176], [102.4278482503605, 63.182448223682634],
                [102.66013168262478, 63.967064135235084], [102.83922492891386, 64.56579899634409], [102.88473022567352, 64.85748269503706],
                [103.08643385579859, 66.11588533936215], [103.0968267493974, 66.49755926495035], [103.11496422886867, 66.79561355133556],
                [103.1130014832868, 67.09099722683992], [103.12920100807774, 67.68497771874218], [102.96679462791852, 69.24622852883843],
            ],
            holes: vec![vec![
                [96.13430789070239, 67.41763846518049], [96.05233097254872, 66.53583931964417], [96.02259176180601, 66.21594426610382],
                [96.02836040643462, 66.27799570715533], [96.0134845243841, 66.11798066418127], [95.62547456842093, 65.06965817779718],
                [95.68858209698985, 65.23730491637633], [95.56040192342343, 64.89387901715465], [95.27748292929289, 64.47716424903216],
                [94.80593691832146, 63.828754028421855], [93.80150505236348, 62.99519220576274], [92.6155566973124, 62.449999409865526],
                [91.98329310844375, 62.34204242173908], [91.32891227369264, 62.23032962879687], [91.33391227369263, 62.23042962879688],
                [90.02925447269342, 62.35115299511514], [88.8051528256668, 62.80423559607582], [87.74002783693399, 63.5587006011778],
                [86.90646601427488, 64.56313246713577], [86.36127321837768, 65.74908082218685], [86.14160343730902, 67.03572524580662],
                [86.18648824738493, 67.41050601644194], [86.18456944155824, 67.49789663120866], [86.17371856498856, 67.27314668067409],
                [86.2624268036273, 68.33538304680583], [86.4986082587319, 68.97924054964646], [86.63405356322247, 69.33941393992568],
                [86.71550940458798, 69.55948469383246], [87.46997440968994, 70.62460968256525], [88.47440627564792, 71.45817150522436],
                [89.660354630699, 72.00336430112158], [90.94699905431877, 72.22303408219022], [91.81585193865243, 72.143265031969],
                [91.36023094976724, 72.19466088316213], [92.24665685531798, 72.10221071587196], [93.47075850234461, 71.64912811491128],
                [93.71844009516516, 71.47613755296246], [94.53588349107741, 70.89466310980931], [94.77545864782076, 70.60284618758833],
                [95.30041541750508, 69.97341142988415], [95.36944531373652, 69.89023124385133], [95.80549694081076, 68.9416957647737],
                [95.91463810963373, 68.70428288880025],
            ]],
            side: Some(Side::Outside),
            tabs: true,
            depth: Some(3.0),
            thickness: 18.0,
            tool: (3.175, 1200.0, 60.0, 2.0, 0.3),
            finish: 0.0,
            ramp: 2.0,
        },
        BiteCase {
            name: "b5_0895",
            outer: vec![
                [85.2471601736066, 77.09834245572708], [84.60873649235441, 76.71437312091767], [84.56383455259994, 76.67569830883043],
                [83.90202627287147, 76.28933398022407], [82.67399697490904, 75.31167147828974], [82.67499697490905, 75.31177147828974],
                [81.58408420148155, 74.18208302639134], [81.4292985243388, 73.97271801710234], [80.6509366623232, 72.91989619612202],
                [79.8905207705464, 71.54670735409195], [79.31584745288657, 70.08601214210813], [79.2088055819513, 69.64763871158874],
                [78.93674952913838, 68.56280346022886], [78.88736561179421, 68.03907482774248], [78.78550072832545, 67.21259266273314],
                [78.759713469883, 67.00314383131429], [78.78776841117794, 65.43371946403451], [79.02043432519932, 63.88138364444032],
                [79.45373023365111, 62.37269726879376], [79.55814379205904, 62.132838556257354], [80.08024232340733, 60.933474379269036],
                [80.88925079891033, 59.588340478533894], [81.86691330084467, 58.36031118057147], [82.99650175274304, 57.27039840714398],
                [84.25868858301237, 56.33725086798564], [85.63187742504245, 55.576834976208836], [85.81144023347869, 55.49544448153737],
                [85.75978432690798, 55.52652401038057], [87.09257263702627, 55.002161658549], [88.2558087520129, 54.7147151313423],
                [88.61578131890555, 54.623063734800816], [90.17544094782012, 54.44602767554542], [90.84614304067581, 54.45601678872938],
                [91.28778288909349, 54.46591183722466], [91.74486531509989, 54.47408261684036], [93.29720113469408, 54.70674853086175],
                [94.80588751034064, 55.14004443931354], [95.82231002736411, 55.571599724267024], [95.98742802896156, 55.65438410472652],
                [95.07572512238686, 55.2575081952393], [96.24511039986537, 55.76655652906976], [97.5902443006005, 56.57556500457275],
                [98.81827359856293, 57.553227506507106], [99.90818637199044, 58.68281595840548], [99.91318637199043, 58.68281595840548],
                [100.84133391114877, 59.94500278867481], [101.60174980292557, 61.31819163070488], [102.17642312058541, 62.778886842688685],
                [102.55552104433359, 64.30209552456797], [102.55562104433359, 64.30509552456797], [102.73255710358899, 65.86175515348255],
                [102.7118307996216, 66.90930738244856], [102.70450216229405, 67.43117952076233], [102.70460216229405, 67.43117952076233],
                [102.47183624827265, 68.98351534035652], [102.03854033982087, 70.49220171600308], [101.41202825006465, 71.93142460552781],
                [100.60301977456166, 73.27655850626294], [99.62535727262731, 74.50458780422535], [98.49576882072893, 75.59450057765285],
                [97.68563783099478, 76.19592587497384], [97.81945786978602, 76.09450413056865], [97.23358199045958, 76.52764811681119],
                [96.2247108498787, 77.07488887062223], [96.91506734543398, 76.70401708637844], [95.86039314842952, 77.28806400858798],
                [95.58136458696637, 77.39676607917308], [94.51938529683461, 77.8135001670584], [95.50417811452911, 77.42605852207383],
                [94.3996979364457, 77.86273732624784], [93.83210303973989, 78.00399069007109], [92.87648925456642, 78.24183524999603],
                [92.87748925456643, 78.24183524999603], [91.31682962565186, 78.4188713092514], [91.14983774069749, 78.41587617015573],
                [90.5588778758062, 78.40432204684419], [90.45256873179811, 78.41342342797493], [89.74740525837208, 78.39081636795648],
                [88.78541480147929, 78.24562093975766], [88.19506943877789, 78.1581504539351], [86.68638306313133, 77.7248545454833],
            ],
            holes: vec![vec![
                [89.6831911834201, 71.31815822637203], [90.9839245946176, 71.42679191608717], [92.26845305744837, 71.195069423169],
                [93.29923524845286, 70.70724020667087], [92.62398496525425, 71.03862670386958], [92.60334890478347, 71.03950533994151],
                [93.44923807995416, 70.63878225257041], [93.96387411312513, 70.2034822718836], [94.4458111141907, 69.79584045565964],
                [95.1902573547896, 68.72368912286899], [95.6318440207096, 67.49539359571429], [95.74047771042473, 66.19466018451679],
                [95.644273282387, 65.65009565683496], [95.50875521750659, 64.91013172168604], [95.15367878165326, 64.15174741328865],
                [94.95246804690798, 63.72934669918024], [94.1095262499972, 62.73277366494371], [94.1145262499972, 62.73277366494371],
                [93.03737491720656, 61.98832742434481], [93.04237491720656, 61.98832742434481], [91.80907939005186, 61.546740758424804],
                [90.50834597885436, 61.43810706870967], [90.50844597885437, 61.44110706870967], [89.2238175160236, 61.66982956162783],
                [88.42508917255509, 62.05717775860648], [88.2269540251198, 62.150522472895794], [88.46209628590155, 62.02867785932308],
                [88.04303249351781, 62.22611673222642], [87.17554948518801, 62.95986896182718], [87.04645945928127, 63.06905852913718],
                [86.30201321868239, 64.14120986192785], [85.86042655276238, 65.36950538908253], [85.75179286304724, 66.67023880028003],
                [85.8263806283204, 67.08370797310718], [85.95504202533203, 67.78566271490288], [85.95713807420303, 67.80854766755424],
                [85.98351535596538, 67.9547672631108], [86.53980252656399, 69.13555228561658], [87.38274432347477, 70.13212531985313],
                [88.4548956562654, 70.87657156045202], [88.76978527110981, 71.00040468612197], [89.59173836071294, 71.2831545404006],
            ]],
            side: Some(Side::Outside),
            tabs: false,
            depth: Some(3.0),
            thickness: 18.0,
            tool: (1.5, 800.0, 200.0, 1.35, 1.0),
            finish: 0.2,
            ramp: 15.0,
        },
        BiteCase {
            name: "b5_2151",
            outer: vec![
                [85.66288906671565, 74.990555592726], [84.6382683359983, 76.17968648649963], [83.46720065005603, 77.22490435818209],
                [82.16972330167657, 78.10832524019972], [80.7680364880194, 78.8148335563307], [80.11327660084683, 79.03289372358957],
                [79.94528919228637, 79.10003133006015], [79.28612345908722, 79.33234075340489], [77.74934015766893, 79.65199213980026],
                [76.18398137212861, 79.76831839167147], [74.61683082528637, 79.67932913459728], [73.3631287282639, 79.44028849129057],
                [74.28255740979635, 79.62604397464537], [73.07470289749483, 79.38654699943872], [71.99462106769008, 79.02933646004156],
                [71.58398382515719, 78.89498156970288], [70.17018022490653, 78.21304366618023], [69.28622396249253, 77.63349654527636],
                [69.44746321698305, 77.73681810688036], [68.85748266832356, 77.35240143546893], [67.66835177454992, 76.3277807047516],
                [66.68053179788753, 75.21801839028456], [67.04223536756443, 75.62477476994326], [66.62313390286747, 75.15671301880931],
                [65.73971302084982, 73.85923567042988], [65.03320470471886, 72.45754885677269], [64.51569750764466, 70.9756358278405],
                [64.1960461212493, 69.4388525264222], [64.16385486001822, 69.00553184836474], [64.07971986937808, 67.8734937408819],
                [64.13991838653992, 66.81336421299285], [64.16870912645227, 66.30634319403964], [64.16970912645228, 66.30644319403964],
                [64.46149126161085, 64.76421526624813], [64.95305669134667, 63.273496193910475], [65.01365041558044, 63.1478724017268],
                [65.63499459486934, 61.85969259365982], [65.79361865077789, 61.617750700529214], [66.49563682558062, 60.54699503707684],
                [67.31309539492553, 59.61360723854653], [67.52025755629796, 59.35786414330321], [68.69132524224024, 58.31264627162075],
                [69.98880259061968, 57.429225389603104], [69.99380259061968, 57.432225389603104], [71.39048940427686, 56.72271707347213],
                [72.13668298303159, 56.46319383236012], [72.6914829875106, 56.26627133092997], [71.48945267697526, 56.689216773659204],
                [72.87240243320905, 56.20520987639794], [72.87340243320905, 56.20530987639794], [74.40918573462733, 55.885558490002566],
                [75.97454452016765, 55.769232238131366], [77.13116546516011, 55.83591154595115], [76.07311422149893, 55.775831042320185],
                [77.5416950670099, 55.85822149520555], [78.65523647948665, 56.079812568935125], [78.91011024756038, 56.118023234817876],
                [78.78717688990065, 56.09469378624331], [79.08382299480144, 56.15100363036414], [80.57454206713908, 56.64256906009996],
                [81.98834566738974, 57.32450696362262], [82.18745201328498, 57.45504680413707], [82.7107238682049, 57.79572733945228],
                [83.30104322397271, 58.1851491943339], [84.49017411774635, 59.20976992505124], [85.53539198942879, 60.38083761099351],
                [86.41881287144645, 61.678314959372955], [87.12532118757741, 63.08000177303014], [87.64282838465161, 64.56191480196233],
                [87.6478283846516, 64.56191480196233], [87.96247977104697, 66.09869810338063], [88.06340469513155, 67.45680699156777],
                [87.97816036913144, 66.30984097379891], [88.07880602291819, 67.66405688892094], [87.989816765844, 69.23120743576318],
                [87.990816765844, 69.23120743576318], [87.69703463068544, 70.77333536355472], [87.2054692009496, 72.26405443589236],
                [86.52353129742693, 73.67785803614302], [86.28442252712529, 74.04255951990953], [86.1398113907192, 74.2631281588178],
                [85.95787796978509, 74.536975058851],
            ],
            holes: vec![vec![
                [80.71518221898208, 69.64180828198097], [81.04199370435475, 68.37812203192716], [81.03060328985599, 67.0729098101011],
                [80.68178721341033, 65.81511967245505], [80.01931671418174, 64.69046793827313], [79.08833806190837, 63.77559776466495],
                [77.95229591322769, 63.13285604206747], [76.68860966317388, 62.8060445566948], [75.38339744134781, 62.81743497119356],
                [74.12560730370177, 63.166251047639214], [73.00095556951985, 63.82872154686781], [72.08608539591167, 64.75970019914118],
                [71.44334367331419, 65.89574234782187], [71.11653218794152, 67.15942859787567], [71.12792260244028, 68.46464081970174],
                [71.47673867888594, 69.72243095734778], [72.13920917811453, 70.8470826915297], [73.0701878303879, 71.76195286513789],
                [74.20622997906858, 72.40469458773536], [75.46991622912239, 72.73150607310804], [76.77512845094846, 72.72011565860927],
                [78.0329185885945, 72.37129958216362], [79.15757032277642, 71.70882908293503], [80.0724404963846, 70.77785043066166],
            ]],
            side: None,
            tabs: false,
            depth: Some(2.0),
            thickness: 12.0,
            tool: (2.0, 600.0, 200.0, 0.5, 0.3),
            finish: 0.1,
            ramp: 5.0,
        },
        BiteCase {
            name: "b5_2382",
            outer: vec![
                [89.89389937712718, 85.14349859615822], [89.66785078453309, 85.411566569135], [89.13989334696439, 86.04808337653287],
                [88.38976125886262, 86.78683228060183], [88.84666389454213, 86.33406151115526], [88.30085324856968, 86.87440681907403],
                [87.77382643442107, 87.31308991893083], [87.98971418237059, 87.12578794475066], [88.11367140990957, 87.02564590434666],
                [87.38485949675655, 87.61451097731572], [86.87920022613449, 87.94443173668752], [87.31040680597314, 87.66583374802578],
                [86.48860173324073, 88.20351026473881], [86.4007336120881, 88.26126824363195], [85.43246510965011, 88.78064425153396],
                [86.13727533359211, 88.38822050155974], [86.04566594752183, 88.45887724907706], [85.35795326481164, 88.80844999199464],
                [85.36295326481164, 88.80844999199464], [84.2665609997131, 89.25078656304706], [83.72805668860471, 89.40966005474846],
                [83.13706752092115, 89.58401801380421], [83.13806752092115, 89.58401801380421], [81.98035046808046, 89.80493514323248],
                [81.04071020803372, 89.8892383016885], [81.34181994797488, 89.86089729068654], [80.80754965873574, 89.91141039860989],
                [79.62995980579915, 89.90241836502183], [78.45892174329052, 89.77804564066733], [77.30571320790636, 89.53949000287095],
                [76.28515868954308, 89.22137840083765], [76.53310426334848, 89.29866419231774], [76.18144022825034, 89.18904887283244],
                [75.09693016770665, 88.7300971902047], [74.80851744013017, 88.58447993972491], [74.8332579390582, 88.58655083135122],
                [74.39235867003804, 88.33516466469622], [74.06262745101186, 88.16705491057994], [73.08849297873509, 87.50534443890116],
                [72.65481789858772, 87.14385966416614], [72.18390819836044, 86.75133840873835], [71.72656863490478, 86.28696064506077],
                [71.35758475581927, 85.91229831034366], [70.6174805975776, 84.99630455853054], [70.59155432668865, 84.93864620963295],
                [69.97072333126135, 84.0121786738621], [69.42354158289868, 82.96939832658563], [68.98120501184626, 81.87800606148708],
                [68.6479735610891, 80.74851258269513], [68.42705643166083, 79.59179552985444], [68.32058117628343, 78.41899472050972],
                [68.32957320987148, 77.24140486757312], [68.453945934226, 76.0703668050645], [68.69250157202238, 74.91715826968036],
                [69.04294270206088, 73.79288529002432], [69.23056695909615, 73.34439441284529], [69.4601497959056, 72.80188655053085],
                [69.23626481740585, 73.33862798424505], [69.50189438468861, 72.70837522948065], [70.06493666431336, 71.67407251278584],
                [70.06593666431337, 71.67707251278584], [70.72664713599215, 70.69993804050907], [71.48065316615495, 69.79535326013442],
                [72.31969326454966, 68.96902981759327], [73.23568701636279, 68.22892565935157], [73.4387884412139, 68.09305628250411],
                [74.21981290103122, 67.58216839303533], [74.38502782524495, 67.49547459282805], [74.45500372428829, 67.45649727295847],
                [75.2625932483077, 67.03498664467266], [75.2635932483077, 67.03498664467266], [76.35398551340622, 66.59265007362022],
                [77.3019669471645, 66.31296963774912], [76.92804366673542, 66.42537245189617], [77.48347899219819, 66.25941862286308],
                [78.64019604503888, 66.03850149343481], [79.8129968543836, 65.9320262380574], [80.50047615881203, 65.93827583435107],
                [80.44776770759293, 65.92687303383212], [80.99058670732019, 65.94101827164546], [81.41446290046603, 65.98402574524965],
                [82.16162476982882, 66.06539099599996], [82.61194313555316, 66.15854499343462], [83.31483330521296, 66.30394663379636],
                [83.31493330521296, 66.30694663379636], [84.439106284869, 66.65438776383485], [85.52361634541266, 67.11333944646259],
                [86.55791906210749, 67.67638172608737], [86.88566530440978, 67.8990254195394], [87.16066347505614, 68.08581420296278],
                [87.1022554933699, 68.04615089366703], [87.53205353438425, 68.33809219776613], [88.43663831475888, 69.09209822792893],
                [89.26296175730006, 69.93113832632363], [90.00306591554174, 70.84713207813675], [90.5752127144539, 71.71408673867822],
                [90.64982318185798, 71.8312579628052], [91.19700493022066, 72.87403831008166], [91.28752871484458, 73.0973907634204],
                [91.63934150127307, 73.96543057518019], [91.77349003335688, 74.45546875628746], [91.8470933552573, 74.70494842549351],
                [91.89008166255202, 74.80825056720066], [91.97257295203023, 75.09492405397216], [92.1934900814585, 76.25164110681285],
                [92.29996533683591, 77.42444191615758], [92.29097330324785, 78.60203176909417], [92.16660057889334, 79.7730698316028],
                [91.96699959322764, 80.74783953671859], [91.92804494109696, 80.92627836698693], [91.57760381105845, 82.05055134664298],
                [91.11865212843072, 83.13506140718664], [91.012662491897, 83.32976324926034], [90.55560984880596, 84.16936412388146],
                [90.55570984880596, 84.17236412388147],
            ],
            holes: vec![],
            side: Some(Side::Inside),
            tabs: true,
            depth: Some(3.0),
            thickness: 18.0,
            tool: (2.0, 1200.0, 90.0, 1.8, 1.0),
            finish: 0.1,
            ramp: 2.0,
        },
        BiteCase {
            name: "b5_2436",
            outer: vec![
                [78.90971067856981, 87.81531342767273], [65.69569336817369, 66.59292556672382], [65.70069336817369, 66.59302556672382],
                [86.9180812291226, 53.378908256327705], [100.13209853951872, 74.60129611727662], [97.00614181277584, 76.54765797671361],
            ],
            holes: vec![vec![
                [79.03283529095438, 75.0496464597136], [78.55036338078524, 76.11613099813626], [78.5127434216962, 77.28606824152797],
                [78.84366183679933, 78.16375168232038], [78.92570271143283, 78.38134585008986], [79.4876012345033, 78.96596171263737],
                [79.72637194161798, 79.23521773663464], [80.4582960542606, 79.56633629672913], [80.79285648004064, 79.71768964680379],
                [81.96279372343234, 79.75530960589282], [82.16156933258185, 79.68036400878604], [82.71561131535937, 79.47147013393318],
                [83.05807133199423, 79.3423503161562], [83.91194321853901, 78.54168108597104], [84.39441512870818, 77.47519654754839],
                [84.42089961320595, 76.71378952809903], [84.41155785546025, 76.94207756054831], [84.41318969937272, 76.95355893655301],
                [84.4320350877972, 76.30525930415668], [84.27162113994781, 75.87979895117003], [84.14144675013611, 75.53451358447148],
                [84.01907579806057, 75.20998169559479], [83.8024207714702, 74.97600652446826], [83.21840656787542, 74.35610980905001],
                [82.15192202945278, 73.87363789888086], [82.02152483472348, 73.87144594090933], [81.31463961044298, 73.85671980251291],
                [81.46453111265704, 73.86153964410094], [80.98198478606105, 73.83601793979182], [80.60264664774216, 73.97904214383436],
                [79.88670717749916, 74.24897722952846], [79.35678445454296, 74.74586806281786],
            ], vec![
                [88.48777127350712, 65.35956237722445], [86.49331316446491, 62.15636061289744], [86.51594613427783, 62.192691401070164],
                [85.31640711901206, 60.26618929059671], [80.73201583892497, 63.122994383875636], [80.22303403238432, 63.43755344509177],
                [83.39439818687939, 68.53092653171952],
            ]],
            side: Some(Side::Inside),
            tabs: false,
            depth: Some(3.0),
            thickness: 12.0,
            tool: (2.0, 600.0, 60.0, 0.5, 1.0),
            finish: 0.1,
            ramp: 15.0,
        },
    ]
}

/// No cutting move of a contour or a pocket ends nearer the shape than
/// the tool's radius, less what the file's arcs and its places rounded
/// to a thousandth take: on the tester's ring, whose first vertex lies
/// on a straight side; on rings like it, with a vertex on a side at
/// several distances from a corner, on each side, cut outside and
/// inside, with tabs and without, and cleared round as islands in a
/// pocket; and on the tester's cases of islands and rings drawn with
/// points a hair apart. If this fails, the tool bites into the wall at
/// every depth, which the simulation does not flag.
#[test]
fn a_contour_never_comes_nearer_the_outline_than_the_tools_radius() {
    let slack = ARC_FIT_TOLERANCE + 2.0 * THIN_TOLERANCE + 0.002;
    let (outer, hole) = bitten_ring();
    for side in [Side::Outside, Side::Inside] {
        for tabs in [false, true] {
            let bite = BiteCase::contour(outer.clone(), vec![hole.clone()], side, tabs).bite();
            assert!(bite < slack, "{side:?} {tabs}: {bite}");
        }
    }
    let bite = BiteCase::contour(outer.clone(), vec![hole.clone()], Side::Inside, false)
        .pocket()
        .bite();
    assert!(bite < slack, "pocket: {bite}");
    // A turned rectangle, as a part turned off the square gives, with a
    // vertex added on each side in turn, at several distances from the
    // corner it follows, first in the ring or not; and the same as an
    // island in a pocket.
    let (c, s) = (37f64.to_radians().cos(), 37f64.to_radians().sin());
    let at = |x: f64, y: f64| [60.0 + x * c - y * s, 50.0 + x * s + y * c];
    let corners = [at(-25.0, -15.0), at(25.0, -15.0), at(25.0, 15.0), at(-25.0, 15.0)];
    let frame = vec![[10.0, 0.0], [110.0, 0.0], [110.0, 100.0], [10.0, 100.0]];
    for k in 0..4 {
        for along in [0.5, 2.0, 4.0, 12.5] {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            let length = distance(a, b);
            let t = along / length;
            let extra = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let mut ring = corners.to_vec();
            ring.insert(k + 1, extra);
            for first in [0, k + 1] {
                let mut turned = ring.clone();
                turned.rotate_left(first);
                for side in [Side::Outside, Side::Inside] {
                    let bite = BiteCase::contour(turned.clone(), Vec::new(), side, false).bite();
                    assert!(bite < slack, "side {k}, {along} from the corner, {side:?}: {bite}");
                }
                let island: Vec<Point> = turned.iter().rev().copied().collect();
                let bite = BiteCase::contour(frame.clone(), vec![island], Side::Inside, false)
                    .pocket()
                    .bite();
                assert!(bite < slack, "island, side {k}, {along} from the corner: {bite}");
            }
        }
    }
    for case in bite_cases() {
        let bite = case.bite();
        assert!(bite < slack, "{}: {bite}", case.name);
    }
}

/// The pass that finishes the walls held to its row's stepdown, where it
/// takes more off them than a tenth of its tool, is said once among the
/// notes, of a pocket, of an inlay's pocket and of its insert, of a
/// contour, and of a pocket tied to the model over several levels;
/// with the default allowance nothing is said. If this fails, the user
/// is not told why a pocket takes longer, or is told when nothing
/// changed.
#[test]
fn a_finishing_pass_held_to_its_stepdown_is_said_once() {
    let said = "\"Ø3.175×22 1F Downcut\" finishes the walls 0.62 mm at a time: the 0.4 mm it takes off them is more than a tenth of its 3.175 mm width.";
    let held = |p: &Project, part: Part| -> usize {
        let built = build(p, &p.steps[0].id, part).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(!built.warnings.iter().any(|w| w.contains("finishes the walls")));
        built.notes.iter().filter(|n| n.contains("finishes the walls")).count()
    };
    let mut pocket = project();
    pocket.steps[0].task = pocket_task(2.0, 0.0, Pattern::Offset, PassDirection::Longer, &["t-endmill"]);
    let mut contour = project();
    contour.steps[0].task = contour_task(Side::Outside, Some(3.0), 0.0, false, "t-endmill");
    let inlay = project();
    for (p, part) in [(&pocket, Part::Pocket), (&contour, Part::Pocket), (&inlay, Part::Pocket), (&inlay, Part::Plug)] {
        assert_eq!(held(p, part), 0);
        let mut p = p.clone();
        p.setup.finish_allowance = 0.4;
        assert_eq!(held(&p, part), 1, "{:?} {part:?}", p.steps[0].task);
        let built = build(&p, &p.steps[0].id, part).unwrap();
        assert!(built.notes.contains(&said.to_string()), "{:?}", built.notes);
    }
    // Exactly a tenth of the tool: as it was.
    let mut tenth = pocket.clone();
    tenth.setup.finish_allowance = 0.3175;
    assert_eq!(held(&tenth, Part::Pocket), 0);
    // An insert left standing on a backer: as the loose one.
    let mut backer = inlay.clone();
    if let Task::Flat { insert_style, .. } = &mut backer.steps[0].task {
        *insert_style = crate::project::InsertStyle::Backer;
    }
    for allowance in [0.1, 0.4] {
        backer.setup.finish_allowance = allowance;
        let built = build(&backer, "j", Part::Plug).unwrap();
        assert_eq!(built.notes.iter().filter(|n| n.contains("finishes the walls")).count() > 0, allowance > 0.3175, "{:?}", built.notes);
    }
    // A stepdown wider than the tool, over a tenth: the contour, which
    // took the wall in one pass, goes down by the tool's width and says
    // so; the pocket went by its width already, and says nothing.
    let deep = |p: &Project, depth: f64, stepdown: f64| {
        let mut p = p.clone();
        p.setup.finish_allowance = 0.4;
        p.tools[0].cutting[0].stepdown = stepdown;
        p.steps[0].task = match &p.steps[0].task {
            Task::Pocket { .. } => pocket_task(depth, 0.0, Pattern::Offset, PassDirection::Longer, &["t-endmill"]),
            _ => contour_task(Side::Outside, Some(depth), 0.0, false, "t-endmill"),
        };
        p
    };
    let built = build(&deep(&contour, 6.0, 4.0), "j", Part::Pocket).unwrap();
    assert!(built.notes.iter().any(|n| n.contains("finishes the walls 3.175 mm at a time")), "{:?}", built.notes);
    assert_eq!(held(&deep(&pocket, 6.0, 4.0), Part::Pocket), 0);
    // One pass either way: nothing said.
    assert_eq!(held(&deep(&contour, 0.4, 0.62), Part::Pocket), 0);
    assert_eq!(held(&deep(&pocket, 0.5, 0.62), Part::Pocket), 0);
    // Tied to the model, three levels: said once.
    let mut tied = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-endmill"])]);
    tied.setup.finish_allowance = 0.4;
    assert_eq!(held(&tied, Part::Pocket), 1);
    tied.setup.finish_allowance = 0.1;
    assert_eq!(held(&tied, Part::Pocket), 0);
}

/// A contour with the end mill whose row steps down by no number above 0
/// is refused in words that name the tool and the stepdown, and nothing is
/// built: at 0 it went round for ever, below 0 or with no number it went
/// the whole depth in one pass. A stepdown the step itself changes to such
/// a number is refused as the row's is.
#[test]
fn a_contour_refuses_a_stepdown_that_is_not_above_0() {
    let p = op_project(contour_task(Side::Outside, Some(3.0), 0.0, false, "t-endmill"));
    let name = "\"Ø3.175×22 1F Downcut\"";
    // Those that went the whole depth at once first, so that the test fails
    // on them, and not by going round for ever, where the build is not mended.
    for (stepdown, said) in [
        (-1.5, format!("{name} is set to a stepdown of -1.5 mm. A stepdown must be greater than 0.")),
        (f64::NAN, format!("{name} is set to a stepdown that is not a number. A stepdown must be greater than 0.")),
        (f64::INFINITY, format!("{name} is set to a stepdown that is not a number. A stepdown must be greater than 0.")),
        (f64::NEG_INFINITY, format!("{name} is set to a stepdown that is not a number. A stepdown must be greater than 0.")),
        (-0.0, format!("{name} is set to a stepdown of 0 mm. A stepdown must be greater than 0.")),
        (-0.0004, format!("{name} is set to a stepdown of 0 mm. A stepdown must be greater than 0.")),
        (0.0, format!("{name} is set to a stepdown of 0 mm. A stepdown must be greater than 0.")),
    ] {
        let mut row = p.clone();
        row.tools[0].cutting[0].stepdown = stepdown;
        assert_eq!(build(&row, "j", Part::Pocket).map(|_| ()), Err(vec![said.clone()]), "{stepdown}");
        let mut changed = p.clone();
        changed.steps[0].cut_overrides.insert(
            "t-endmill".into(),
            crate::project::CutOverride { stepdown: Some(stepdown), ..Default::default() },
        );
        assert_eq!(build(&changed, "j", Part::Pocket).map(|_| ()), Err(vec![said]), "{stepdown}");
    }
    // A small stepdown above 0 is built, and so is the row as it was.
    assert!(build(&p, "j", Part::Pocket).is_ok());
    let mut fine = p.clone();
    fine.tools[0].cutting[0].stepdown = 0.1;
    assert!(build(&fine, "j", Part::Pocket).is_ok());
    // A stepdown of 0 changed by the step to one that will do is built.
    let mut mended = p.clone();
    mended.tools[0].cutting[0].stepdown = 0.0;
    mended.steps[0].cut_overrides.insert(
        "t-endmill".into(),
        crate::project::CutOverride { stepdown: Some(0.5), ..Default::default() },
    );
    assert!(build(&mended, "j", Part::Pocket).is_ok());
}

/// A line cut with the V-bit or with the ball end mill, and an open line,
/// whose row steps down by 0 or by no number above 0: refused in words, and
/// nothing built. At 0 the build panicked.
#[test]
fn an_engraving_refuses_a_stepdown_that_is_not_above_0() {
    let mut open_line = engraving(Side::On, Some(2.0), 0.0, false);
    open_line.design.as_mut().unwrap().regions[0].open = true;
    for (p, id) in [
        (engraving(Side::On, Some(2.0), 0.0, false), "t-vbit"),
        (ball_contour(Side::On, Some(2.0), 0.0, false, "t-ball"), "t-ball"),
        (open_line, "t-vbit"),
    ] {
        for stepdown in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let mut p = p.clone();
            let tool = p.tools.iter_mut().find(|t| t.id == id).unwrap();
            tool.cutting[0].stepdown = stepdown;
            let name = tool.name.clone();
            let errors = build(&p, "j", Part::Pocket).map(|_| ()).unwrap_err();
            assert!(
                errors.len() == 1 && errors[0].starts_with(&format!("\"{name}\" is set to a stepdown ")),
                "{id} {stepdown}: {errors:?}"
            );
        }
    }
}
