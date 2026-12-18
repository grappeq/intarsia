use super::*;

/// A Ø3 mm drill with a 118° point and 20 mm of flutes.
pub(super) fn twist_drill() -> Tool {
    Tool {
        id: "t-drill".into(),
        tip_angle: Some(118.0),
        flute_length: Some(20.0),
        length: Some(50.0),
        flutes: Some(2),
        cutting: vec![CuttingSettings::new(
            Material::HARDWOOD,
            8000,
            300.0,
            100.0,
            1.0,
            2.0,
        )],
        ..Tool::new("Ø3 Drill", ToolKind::Drill, 3.0)
    }
}

/// A circle drawn with 64 sides.
pub(super) fn drawn_circle(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
    DesignRegion {
        open: false,
        id,
        color: None,
        layer: 0,
        outer: (0..64)
            .map(|k| {
                let a = k as f64 / 64.0 * std::f64::consts::TAU;
                [
                    at[0] + diameter / 2.0 * a.cos(),
                    at[1] + diameter / 2.0 * a.sin(),
                ]
            })
            .collect(),
        holes: vec![],
        feature: None,
    }
}

/// The length of the test drill's point.
fn point() -> f64 {
    1.5 / 59.0_f64.to_radians().tan()
}

#[test]
fn a_drilling_pecks_a_hole_at_the_centre_of_each_shape() {
    let p = drill_project(Some(5.0), 0.0);
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(built.stock.through, 0.0);
    assert_eq!(built.stats.tools, ["Ø3 Drill"]);
    assert!(built.gcode.contains("S8000 M3"));

    // Every cut is straight down at a centre, at the plunge feed, and the
    // holes are taken nearest first from the origin.
    let centres = [[10.0, 10.0], [30.0, 10.0], [50.0, 30.0]];
    let feeds: Vec<_> = built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
        .collect();
    let mut visited: Vec<[f64; 2]> = Vec::new();
    for s in &feeds {
        assert_eq!([s.from[0], s.from[1]], [s.to[0], s.to[1]]);
        assert!(s.to[2] < s.from[2]);
        assert_eq!(s.feed, 100.0);
        let at = centres
            .iter()
            .find(|c| distance(**c, [s.to[0], s.to[1]]) < 0.002)
            .expect("a cut away from every centre");
        if visited.last() != Some(at) {
            visited.push(*at);
        }
    }
    assert_eq!(visited, centres);
    // The holes as drilled are given to the drawing: circles as wide
    // as the drill, in the order they are drilled.
    assert_eq!(built.cuttable.len(), 3);
    for (ring, centre) in built.cuttable.iter().zip(centres) {
        assert!(ring
            .iter()
            .all(|q| (distance(*q, centre) - 1.5).abs() < 0.01));
    }

    // Each hole in pecks of the row's 2 mm, ending at the depth: from
    // the plunge clearance above the surface, then from 0.5 mm above
    // where the last peck stopped, after a lift out of the hole.
    let first: Vec<(f64, f64)> = feeds
        .iter()
        .filter(|s| distance([s.to[0], s.to[1]], centres[0]) < 0.002)
        .map(|s| (s.from[2], s.to[2]))
        .collect();
    assert_eq!(first, [(1.0, -2.0), (-1.5, -4.0), (-3.5, -5.0)]);
    let lifts = built
        .interpreted
        .segments
        .iter()
        .filter(|s| s.rapid && s.from[2] < 0.0 && s.to[2] == 1.0)
        .count();
    assert_eq!(lifts, 6, "two lifts out of each hole between its pecks");
    let notes = built.notes.join(" | ");
    assert!(notes.contains("drills 2 mm at a time"), "{notes}");
    assert!(notes.contains("the holes are full width down to 4.1 mm"), "{notes}");
    let checks = built.warnings.join(" | ");
    assert!(!checks.contains("drawn") && !checks.contains("circle"), "{checks}");

    // The simulated hole has the drill's point at its bottom, and is as
    // wide as the drill above it.
    let map = &preview.map;
    let deep = map.sample(10.0, 10.0).unwrap() as f64;
    assert!((deep + 5.0).abs() < 0.05, "{deep}");
    let wall = map.sample(11.4, 10.0).unwrap() as f64;
    let cone = -5.0 + 1.4 / 59.0_f64.to_radians().tan();
    assert!((wall - cone).abs() < 0.06, "{wall} for {cone}");
    assert_eq!(map.sample(11.6, 10.0).unwrap(), 0.0);

    // A depth per pass as deep as the hole is one go, without a lift.
    let mut once = p.clone();
    once.tools[2].cutting[0].stepdown = 5.0;
    let built = build(&once, "j", Part::Pocket).unwrap();
    assert_eq!(built.interpreted.segments.iter().filter(|s| !s.rapid).count(), 3);
    assert!(!built.warnings.join(" ").contains("at a time"));
    // The step's own numbers are the ones run.
    let mut changed = p.clone();
    changed.steps[0].cut_overrides.insert(
        "t-drill".into(),
        crate::project::CutOverride {
            stepdown: Some(1.0),
            plunge: Some(60.0),
            ..Default::default()
        },
    );
    let built = build(&changed, "j", Part::Pocket).unwrap();
    let feeds: Vec<_> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
    assert_eq!(feeds.len(), 15);
    assert!(feeds.iter().all(|s| s.feed == 60.0));
}

#[test]
fn a_drilling_through_the_stock_goes_on_by_the_drills_point() {
    let p = drill_project(None, 0.0);
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    let lowest = cuts(built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    // Past the bottom by the usual 0.2 mm, and by the point: the hole
    // is full width where it leaves the stock.
    assert!((lowest + 8.2 + point()).abs() < 1e-3, "{lowest}");
    assert!((built.stock.through - 0.2 - point()).abs() < 1e-3);
    let before = built.before.join(" | ");
    assert!(before.contains("spoilboard") && before.contains("1.1 mm past"), "{before}");
    assert!(!built.warnings.join(" ").contains("full width"));

    // A point whose length does not end on a thousandth is cut as deep
    // as the file is said to go, not a hair deeper: with a 100° point
    // the bottom is at 9.45865 mm.
    let mut blunt = p.clone();
    blunt.tools[2].tip_angle = Some(100.0);
    let preview = super::preview(&blunt, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let lowest = cuts(&preview.built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((lowest + 9.459).abs() < 1e-9, "{lowest}");

    // The cutting edges have to reach all the way.
    let mut short = p.clone();
    short.tools[2].flute_length = Some(9.0);
    let reasons = build(&short, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("cutting edges of \"Ø3 Drill\" are only 9 mm"), "{reasons}");

    // A hole with a depth has to end in the stock.
    let reasons = build(&drill_project(Some(8.0), 0.0), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert!(reasons.contains("only 8 mm thick"), "{reasons}");
    assert!(reasons.contains("through the stock"), "{reasons}");
}

#[test]
fn a_drilling_can_start_below_the_surface() {
    let p = drill_project(Some(6.0), 3.0);
    // Its file alone is simulated with the material above the start gone
    // over each hole: the drill comes down there fast.
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let cuts = cuts(&preview.built);
    let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
    let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((highest + 2.0).abs() < 1e-9, "{highest}");
    assert!((lowest + 6.0).abs() < 1e-9, "{lowest}");
    // Between pecks it lifts to above where the holes start, no higher.
    assert!(preview
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| s.rapid && s.from[2] < -3.0)
        .all(|s| s.to[2] == -2.0 || s.to[2] > 0.0));
    let through = drill_project(None, 3.0);
    assert_eq!(super::preview(&through, "j", Part::Pocket).unwrap().problems, []);

    // It has to start above where it ends, which is the file's fault and
    // not the project's.
    let level = drill_project(Some(3.0), 3.0);
    assert!(level.validate().is_ok());
    let reasons = build(&level, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("they go only 3 mm deep"), "{reasons}");
    let reasons = build(&drill_project(None, 8.0), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert!(reasons.contains("the stock is only 8 mm thick"), "{reasons}");
    // The start is kept in the project's file.
    use crate::project::{project_from_file_json, project_to_file_json};
    let text = project_to_file_json(&p);
    assert!(text.contains("\"startDepth\": 3") || text.contains("\"startDepth\":3"), "{text}");
    assert_eq!(project_from_file_json(&text).unwrap().steps[0].task, p.steps[0].task);
    assert!(drill_project(None, -1.0).validate().is_err());
    assert!(drill_project(Some(0.0), 0.0).validate().is_err());
}

#[test]
fn a_drilling_says_what_is_not_drawn_as_it_is_drilled() {
    // A rectangle is drilled at its centre of area.
    let mut p = drill_project(Some(4.0), 0.0);
    p.steps[0].region_ids = vec![0];
    let built = build(&p, "j", Part::Pocket).unwrap();
    let notes = built.warnings.join(" | ");
    assert!(
        notes.contains("The shape is not a circle: it is drilled at its centre of area, 3 mm wide."),
        "{notes}"
    );
    assert!(built.notes.join(" | ").contains("the hole is full width"), "{:?}", built.notes);
    assert!(cuts(&built).iter().all(|q| distance([q[0], q[1]], [20.0, 15.0]) < 0.002));

    // Circles of another width come out as wide as the drill.
    let mut p = drill_project(Some(4.0), 0.0);
    let design = p.design.as_mut().unwrap();
    design.regions.push(drawn_circle(13, [20.0, 32.0], 5.0));
    p.steps[0].region_ids.push(13);
    let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
    assert!(
        notes.contains("One of the holes is drawn 5 mm wide, but \"Ø3 Drill\" is 3 mm: it comes out as wide as the drill."),
        "{notes}"
    );
    p.steps[0].region_ids = vec![13, 0];
    let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
    assert!(notes.contains("One of the shapes is not a circle"), "{notes}");
    assert!(notes.contains("One of the holes is drawn 5 mm wide"), "{notes}");

    // A hole no deeper than the point never gets its width.
    let checks = build(&drill_project(Some(0.5), 0.0), "j", Part::Pocket)
        .unwrap()
        .warnings
        .join(" | ");
    assert!(checks.contains("The drill's point is 0.9 mm long"), "{checks}");

    // Shapes that overlap are a hole each, not one in the middle of both.
    let mut p = drill_project(Some(4.0), 0.0);
    let design = p.design.as_mut().unwrap();
    design.regions.push(drawn_circle(13, [20.0, 20.0], 6.0));
    design.regions.push(drawn_circle(14, [23.0, 20.0], 6.0));
    p.steps[0].region_ids = vec![13, 14];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(built.cuttable.len(), 2);
    let notes = built.warnings.join(" | ");
    assert!(!notes.contains("not a circle"), "{notes}");
    assert!(notes.contains("The holes are drawn 6 mm wide"), "{notes}");
    let cut = cuts(&built);
    for centre in [[20.0, 20.0], [23.0, 20.0]] {
        assert!(cut.iter().any(|q| distance([q[0], q[1]], centre) < 0.002));
    }

    // A shape bent round its centre of area is told that its hole
    // lands outside it.
    let mut p = drill_project(Some(4.0), 0.0);
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 15,
        color: None,
        layer: 0,
        outer: vec![
            [10.0, 10.0],
            [30.0, 10.0],
            [30.0, 14.0],
            [14.0, 14.0],
            [14.0, 26.0],
            [30.0, 26.0],
            [30.0, 30.0],
            [10.0, 30.0],
        ],
        holes: vec![],
        feature: None,
    });
    p.steps[0].region_ids = vec![15];
    let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
    assert!(
        notes.contains("The shape is bent round its centre of area, so its hole lands outside it."),
        "{notes}"
    );
    assert!(!build(&drill_project(Some(4.0), 0.0), "j", Part::Pocket)
        .unwrap()
        .warnings
        .join(" ")
        .contains("bent round"));

    // A shape with a hole of its own round its centre of area, a frame,
    // is drilled there, in the hole, and is told so.
    let mut p = drill_project(Some(4.0), 0.0);
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 16,
        color: None,
        layer: 0,
        outer: crate::geom::fixtures::rect(10.0, 10.0, 40.0, 30.0),
        holes: vec![crate::geom::fixtures::rect_cw(20.0, 15.0, 30.0, 25.0)],
        feature: None,
    });
    p.steps[0].region_ids = vec![16];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(cuts(&built)
        .iter()
        .all(|q| distance([q[0], q[1]], [25.0, 20.0]) < 0.002));
    let notes = built.warnings.join(" | ");
    assert!(
        notes.contains("The shape is hollow at its centre of area, so its hole lands in the hollow, outside it."),
        "{notes}"
    );
    assert!(!notes.contains("bent round"), "{notes}");
    // A hole beside the centre of area is not in the way.
    let design = p.design.as_mut().unwrap();
    let frame = design.regions.iter_mut().find(|r| r.id == 16).unwrap();
    frame.holes = vec![crate::geom::fixtures::rect_cw(12.0, 12.0, 16.0, 16.0)];
    let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
    assert!(!notes.contains("hollow"), "{notes}");

    // Two shapes round one centre are one hole.
    let twice = [
        Region::new(drawn_circle(0, [10.0, 10.0], 3.0).outer),
        Region::new(drawn_circle(1, [10.0, 10.0], 6.0).outer),
        Region::new(drawn_circle(2, [4.0, 4.0], 3.0).outer),
    ];
    let holes = holes_in_order(&twice);
    assert_eq!(holes.len(), 2);
    assert!(distance(holes[0].at, [4.0, 4.0]) < 0.002);
}

#[test]
fn a_drilling_takes_a_drill_and_nothing_else() {
    let mut p = drill_project(Some(4.0), 0.0);
    if let Task::Drill { tool_id, .. } = &mut p.steps[0].task {
        *tool_id = Some("t-vbit".into());
    }
    let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("is not a drill or an end mill"), "{reasons}");
    if let Task::Drill { tool_id, .. } = &mut p.steps[0].task {
        *tool_id = None;
    }
    assert_eq!(
        build(&p, "j", Part::Pocket).unwrap_err(),
        ["Choose a drill or an end mill."]
    );
    let mut p = drill_project(Some(4.0), 0.0);
    p.steps[0].region_ids.clear();
    let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("has no shapes"), "{reasons}");
    assert_eq!(build(&p, "j", Part::Plug).unwrap_err().len(), 1);
}

#[test]
fn a_drilling_goes_into_one_file_with_other_steps() {
    let mut p = drill_project(Some(4.0), 0.0);
    let mut pocket = p.steps[0].clone();
    pocket.id = "pocket".into();
    pocket.name = "Pocket".into();
    pocket.region_ids = vec![0];
    pocket.task = Task::Pocket {
        depth: 2.0,
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    };
    p.steps.insert(0, pocket);
    let both = preview_combined(&p, &["pocket".into(), "j".into()]).unwrap();
    assert_eq!(both.problems, []);
    assert_eq!(both.built.stats.tool_changes, 2);
    assert_eq!(both.built.stats.tools, ["Ø3.175×22 1F Downcut", "Ø3 Drill"]);
    assert!(both.built.gcode.contains("- drill)"));
}

/// The drilling of `drill_project` with its settings changed.
fn drilling(
    depth: Option<f64>,
    change: impl FnOnce(&mut DrillDepth, &mut u32, &mut Option<String>),
) -> Project {
    let mut p = drill_project(depth, 0.0);
    if let Task::Drill {
        depth_of,
        pause,
        tool_id,
        ..
    } = &mut p.steps[0].task
    {
        change(depth_of, pause, tool_id);
    }
    p
}

#[test]
fn a_drilling_waits_out_of_the_hole_between_pecks_when_asked() {
    let p = drilling(Some(5.0), |_, pause, _| *pause = 2);
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    // Two lifts in each of the three holes, each with its wait, written
    // in whole seconds on a line of its own, after the lift and before
    // the way back down.
    assert_eq!(built.gcode.matches("G4 S2\n").count(), 6);
    assert!(built.gcode.contains("G1 Z-2.000 F100\nG0 Z1.000\nG4 S2\nG0 Z-1.500\nG1 Z-4.000 F100\n"));
    assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
    assert_eq!(built.interpreted.dwells, [(1, 2.0); 6]);
    // The spindle keeps its speed: the S of a wait is its time.
    assert!(built.interpreted.segments.iter().all(|s| s.rpm == 8000));
    let notes = built.notes.join(" | ");
    assert!(notes.contains("waiting 2 seconds there"), "{notes}");

    // The waits are in the file's time, and in the drill's.
    let plain = build(&drill_project(Some(5.0), 0.0), "j", Part::Pocket).unwrap();
    assert_eq!(plain.gcode.matches("G4").count(), 0);
    assert!(!plain.warnings.join(" ").contains("waiting"));
    assert!((built.stats.minutes - plain.stats.minutes - 12.0 / 60.0).abs() < 1e-9);
    assert!(
        (built.stats.per_tool[0].minutes - plain.stats.per_tool[0].minutes - 0.2).abs() < 1e-9
    );
    // A hole drilled in one go has no lift, and so no wait.
    let mut once = p.clone();
    once.tools[2].cutting[0].stepdown = 5.0;
    assert_eq!(build(&once, "j", Part::Pocket).unwrap().gcode.matches("G4").count(), 0);
    // No more than half a minute.
    assert!(drilling(Some(5.0), |_, pause, _| *pause = 30).validate().is_ok());
    assert!(drilling(Some(5.0), |_, pause, _| *pause = 31).validate().is_err());
    // In a file joined with another step the waits are kept.
    let mut two = p.clone();
    let mut again = two.steps[0].clone();
    again.id = "k".into();
    two.steps.push(again);
    let both = preview_combined(&two, &["j".into(), "k".into()]).unwrap();
    assert_eq!(both.problems, []);
    assert_eq!(both.built.gcode.matches("G4 S2\n").count(), 12);
}

#[test]
fn a_drillings_depth_can_be_that_of_the_full_width() {
    let p = drilling(Some(5.0), |of, _, _| *of = DrillDepth::FullWidth);
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    // The point goes its own length deeper than the depth given.
    let lowest = cuts(built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((lowest + 5.0 + point()).abs() < 1e-3, "{lowest}");
    let notes = built.notes.join(" | ");
    assert!(
        notes.contains("The depth is measured to the full width: the drill's point goes on to 5.9 mm."),
        "{notes}"
    );
    // The hole is as wide as the drill at the depth given.
    let wall = preview.map.sample(11.4, 10.0).unwrap() as f64;
    assert!(wall < -5.0 + 0.1, "{wall}");

    // The point has to stay in the stock, and within the cutting edges.
    let reasons = build(
        &drilling(Some(7.5), |of, _, _| *of = DrillDepth::FullWidth),
        "j",
        Part::Pocket,
    )
    .unwrap_err()
    .join(" | ");
    assert!(
        reasons.contains("full width down to 7.5 mm and the drill's point goes on to 8.4 mm, but the stock is only 8 mm thick"),
        "{reasons}"
    );
    let mut short = p.clone();
    short.tools[2].flute_length = Some(5.5);
    let reasons = build(&short, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("cutting edges of \"Ø3 Drill\" are only 5.5 mm"), "{reasons}");
    assert!(reasons.contains("The holes go 5.9 mm deep, but"), "{reasons}");
    // Nothing to a hole right through, which is full width at the bottom anyway.
    let through = |of: DrillDepth| {
        build(&drilling(None, |d, _, _| *d = of), "j", Part::Pocket)
            .unwrap()
            .gcode
    };
    assert_eq!(through(DrillDepth::FullWidth), through(DrillDepth::Point));
    // A start depth is measured against where the point ends.
    let mut low = p.clone();
    if let Task::Drill { start_depth, .. } = &mut low.steps[0].task {
        *start_depth = 5.5;
    }
    assert!(build(&low, "j", Part::Pocket).is_ok());
}

#[test]
fn an_end_mill_can_be_plunged_for_a_hole_with_a_flat_floor() {
    let p = drilling(Some(3.0), |_, _, tool| *tool = Some("t-endmill".into()));
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
    // Straight down at each centre, at the end mill's plunge feed, in
    // pecks of its depth per pass, to the depth and no further.
    let feeds: Vec<_> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
    assert!(feeds.iter().all(|s| s.feed == 90.0
        && [s.from[0], s.from[1]] == [s.to[0], s.to[1]]
        && s.to[2] >= -3.0 - 1e-9));
    assert_eq!(feeds.len(), 3 * 5);
    // A flat floor, as wide as the end mill.
    let map = &preview.map;
    for x in [10.0, 11.4, 8.6] {
        let z = map.sample(x, 10.0).unwrap() as f64;
        assert!((z + 3.0).abs() < 1e-6, "{z} at {x}");
    }
    assert_eq!(map.sample(11.8, 10.0).unwrap(), 0.0);
    let notes = built.notes.join(" | ");
    assert!(built.warnings.join(" | ").contains("only an end mill that cuts at its centre"), "{:?}", built.warnings);
    assert!(built.warnings.join(" | ").contains("The holes have a flat floor"), "{:?}", built.warnings);
    assert!(notes.contains("plunges 0.62 mm at a time"), "{notes}");
    assert!(built.warnings.join(" | ").contains("they come out as wide as the end mill"), "{:?}", built.warnings);
    assert!(!notes.contains("point"), "{notes}");
    // The holes as cut are given to the drawing at the end mill's width.
    assert!(built.cuttable[0]
        .iter()
        .all(|q| (distance(*q, [10.0, 10.0]) - 1.5875).abs() < 0.01));

    // Right through, it goes past the bottom by the through cut alone,
    // and a depth of the full width is its depth: it has no point.
    let through = build(
        &drilling(None, |_, _, tool| *tool = Some("t-endmill".into())),
        "j",
        Part::Pocket,
    )
    .unwrap();
    let lowest = cuts(&through).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((lowest + 8.2).abs() < 1e-9, "{lowest}");
    assert!(through.before.join(" ").contains("the end mill goes 0.2 mm past its bottom"));
    let full = build(
        &drilling(Some(3.0), |of, _, tool| {
            *of = DrillDepth::FullWidth;
            *tool = Some("t-endmill".into());
        }),
        "j",
        Part::Pocket,
    )
    .unwrap();
    assert_eq!(full.gcode, built.gcode);

    // It waits between its pecks as a drill does, and in one file with
    // a drill each wait is counted to the tool that waits.
    let mut two = drilling(Some(3.0), |_, pause, tool| {
        *pause = 1;
        *tool = Some("t-endmill".into());
    });
    let mut drilled = drilling(Some(5.0), |_, pause, _| *pause = 2).steps.remove(0);
    drilled.id = "k".into();
    two.steps.push(drilled);
    let both = preview_combined(&two, &["j".into(), "k".into()]).unwrap();
    assert_eq!(both.problems, []);
    let waits = &both.built.interpreted.dwells;
    assert_eq!(waits.iter().filter(|w| **w == (1, 1.0)).count(), 3 * 4);
    assert_eq!(waits.iter().filter(|w| **w == (2, 2.0)).count(), 3 * 2);
    let stats = &both.built.stats;
    let each: f64 = stats.per_tool.iter().map(|t| t.minutes).sum();
    assert!((each - stats.minutes).abs() < 1e-9);
}

#[test]
fn a_drills_cutting_edges_are_measured_from_where_its_holes_start() {
    // 12 mm stock, a drill with 5 mm of cutting edges, holes 9 mm deep
    // that start 6 mm down: 3 mm to drill.
    let deep = |depth: Option<f64>, start: f64, flutes: f64| {
        let mut p = drill_project(depth, start);
        p.base.thickness = 12.0;
        p.tools[2].flute_length = Some(flutes);
        p
    };
    let p = deep(Some(9.0), 6.0, 5.0);
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    // Simulated with the material above the start gone over each hole, the
    // part of the drill above its cutting edges meets none.
    assert_eq!(preview.problems, []);
    assert!(preview.built.before.is_empty(), "{:?}", preview.built.before);
    // From the surface the same hole is too deep, and so is one that
    // starts too high for what is left to drill.
    let reasons = build(&deep(Some(9.0), 0.0, 5.0), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert_eq!(
        reasons,
        "The holes go 9 mm deep, but the cutting edges of \"Ø3 Drill\" are only 5 mm long."
    );
    // Measured from where the drill starts to feed, the plunge height
    // (1 mm) above the start: material left standing up to there would be
    // drilled without the simulation saying a word.
    let reasons = build(&deep(Some(9.0), 4.5, 5.0), "j", Part::Pocket)
        .unwrap_err()
        .join(" | ");
    assert_eq!(
        reasons,
        "The holes go 9 mm deep, 5.5 mm of it below where the drill starts to feed, but the cutting edges of \"Ø3 Drill\" are only 5 mm long."
    );
    assert!(build(&deep(Some(9.0), 5.0, 5.0), "j", Part::Pocket).is_ok());
    // A start no deeper than the plunge height changes nothing: the
    // drill feeds from the surface, as into uncut material.
    let mut shallow = drill_project(Some(4.0), 1.0);
    shallow.tools[2].flute_length = Some(3.0);
    let reasons = build(&shallow, "j", Part::Pocket).unwrap_err().join(" | ");
    assert_eq!(
        reasons,
        "The holes go 4 mm deep, but the cutting edges of \"Ø3 Drill\" are only 3 mm long."
    );
    // A higher plunge height asks for that much more of the drill.
    let mut high = deep(Some(9.0), 6.0, 5.0);
    high.setup.plunge_clearance = 2.5;
    assert!(build(&high, "j", Part::Pocket).is_err());
    // Right through: the point's length and the through cut count too.
    assert!(build(&deep(None, 6.0, 8.2), "j", Part::Pocket).is_ok());
    assert!(build(&deep(None, 6.0, 8.0), "j", Part::Pocket).is_err());

    // A shank wider than the drill that comes below the surface: the
    // material has to be gone that wide, which is said before cutting.
    let mut wide = deep(Some(9.0), 6.0, 5.0);
    wide.tools[2].shank_diameter = 3.175;
    let before = build(&wide, "j", Part::Pocket).unwrap().before.join(" | ");
    assert!(
        before.contains("gone at least 3.175 mm wide over each hole: the shank of \"Ø3 Drill\", that wide, comes 4 mm below the surface"),
        "{before}"
    );
    // Not while the shank stays above the surface, and from its
    // shoulder where the drill has one.
    wide.tools[2].shoulder_length = Some(9.5);
    assert!(build(&wide, "j", Part::Pocket).unwrap().before.is_empty());
    // A drill whose cutting edges are not known is still held to its
    // shoulder: the shank does not go into the hole.
    let mut blind = deep(Some(9.0), 0.0, 5.0);
    blind.tools[2].flute_length = None;
    blind.tools[2].shoulder_length = Some(6.0);
    assert!(build(&blind, "j", Part::Pocket).is_ok());
    blind.tools[2].shank_diameter = 3.175;
    let reasons = build(&blind, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(
        reasons.contains("The holes go 9 mm deep, but \"Ø3 Drill\" is as wide as its shank, 3.175 mm, from 6 mm up."),
        "{reasons}"
    );
    if let Task::Drill { start_depth, .. } = &mut blind.steps[0].task {
        *start_depth = 5.0;
    }
    let before = build(&blind, "j", Part::Pocket).unwrap().before.join(" | ");
    assert!(before.contains("comes 3 mm below the surface"), "{before}");

    // An end mill is held to the whole depth, as in any other cut.
    let mut mill = deep(Some(9.0), 6.0, 5.0);
    mill.tools[0].flute_length = Some(5.0);
    if let Task::Drill { tool_id, .. } = &mut mill.steps[0].task {
        *tool_id = Some("t-endmill".into());
    }
    let reasons = build(&mill, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(
        reasons.contains("The holes go 9 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 5 mm long."),
        "{reasons}"
    );
}

/// A tied drilling of a shape that gives no hole's width is refused, saying
/// which shape and why, as a tied thread is: alone, and beside a hole that
/// could be drilled. If this fails, a hole the user asked for is left out
/// of the file with nothing said, or the step is refused with no reason.
#[test]
fn a_tied_drilling_of_a_shape_with_no_hole_width_says_so() {
    let mut p = with_holes_and_edges(vec![]);
    for (id, at) in [(47, [30.0, 20.0]), (48, [38.0, 20.0])] {
        another_shape(&mut p, 11, id, circle_ring(at, 3.0), |f| {
            f.kind = crate::project::FeatureKind::Hole;
            f.top = Some(6.0);
            f.floor = 2.0;
        });
    }
    // Refused as the project is read; built as it stands.
    assert!(p.validate().is_err());
    let said = |n: u32| format!("Shape {n} is a hole whose width the part does not give, so it is not drilled.");
    // Every shape left out: the reasons, one for each.
    p.steps = vec![tied_drilling("d", vec![47, 48], "t-drill")];
    assert_eq!(build(&p, "d", Part::Pocket).unwrap_err(), [said(47), said(48)]);
    // Beside a hole right through that the drill fits: no file with a hole
    // missing from it.
    p.steps = vec![tied_drilling("d", vec![12, 47], "t-drill")];
    assert_eq!(build(&p, "d", Part::Pocket).unwrap_err(), [said(47)]);
    // Beside a shape refused for another reason: both are said.
    flat_hole(&mut p, 49, [20.0, 24.0], 3.0, 6.0, 0.0);
    p.steps = vec![tied_drilling("d", vec![49, 47], "t-drill")];
    let reasons = build(&p, "d", Part::Pocket).unwrap_err();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(reasons[0].starts_with("Shape 49 has its flat floor on the stock's bottom"), "{reasons:?}");
    assert_eq!(reasons[1], said(47));
    // Without that shape the step builds, and nothing is said of a width.
    p.steps = vec![tied_drilling("d", vec![12], "t-drill")];
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!(!built.warnings.iter().chain(&built.notes).any(|t| t.contains("does not give")), "{:?}", built.warnings);
    // The same shape in a thread: the same words, of a thread.
    let mut t = with_thread_holes(vec![]);
    another_shape(&mut t, 11, 47, circle_ring([30.0, 20.0], 3.3), |f| {
        f.kind = crate::project::FeatureKind::Hole;
        f.top = Some(6.0);
        f.floor = 2.0;
    });
    t.steps = vec![tied_thread("t", vec![47], true)];
    assert_eq!(
        build(&t, "t", Part::Pocket).unwrap_err(),
        ["Shape 47 is a hole whose width the part does not give, so it is not threaded."]
    );
}

/// A drilling whose drill or end mill goes down by no number above 0 a
/// peck is refused in words, drawn or tied to the model, and nothing is
/// built: at 0 or below it pecked for ever, with no number it went to the
/// bottom in one go.
#[test]
fn a_drilling_refuses_a_stepdown_that_is_not_above_0() {
    let drawn = drill_project(Some(5.0), 0.0);
    let mut milled = drawn.clone();
    if let Task::Drill { tool_id, .. } = &mut milled.steps[0].task {
        *tool_id = Some("t-endmill".into());
    }
    let tied = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    for (p, step, id) in [(&drawn, "j", "t-drill"), (&milled, "j", "t-endmill"), (&tied, "d", "t-drill")] {
        assert!(build(p, step, Part::Pocket).is_ok(), "{id}");
        refuses_bad_stepdowns(p, step, Part::Pocket, id);
    }
}
