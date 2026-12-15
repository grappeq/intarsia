use super::*;

#[test]
fn file_names_are_safe_for_the_machine() {
    assert_eq!(file_stem("Żółw / coaster #2 (final)"), "w-coaster-2-final");
    assert_eq!(file_stem("???"), "inlay");
}

/// A pocket in the rectangle, a contour round it and a chamfer on it.
#[test]
fn a_part_with_no_moves_first_between_or_last_leaves_the_tool_in_and_turning() {
    // As a pocket that finds nothing left to clear: no tool, no moves.
    let p = three_ops();
    let full = build(&p, &p.steps[0].id, Part::Pocket).unwrap();
    let mut empty = full.clone();
    empty.program.moves.clear();
    empty.program.tools.clear();
    let parts = [("E1", &empty), ("A", &full), ("E2", &empty), ("B", &full), ("E3", &empty)];
    let joined = join(&p, &parts, 0, "pockets").unwrap().built;
    let gcode = &joined.gcode;
    assert_eq!(gcode.matches("M6 ").count(), 1, "{gcode}");
    assert_eq!(gcode.lines().filter(|l| l.ends_with(" M3")).count(), 1, "{gcode}");
    assert_eq!(gcode.matches("M5").count(), 1, "{gcode}");
    assert_eq!(carvera::lint(gcode), Vec::<String>::new());
    // Every part says where it stands, in order.
    let at: Vec<usize> = parts
        .iter()
        .enumerate()
        .map(|(i, (name, _))| gcode.find(&marker_text(i, name)).unwrap_or_else(|| panic!("{name}: {gcode}")))
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
    // The spindle stops after the last cut, not before the second.
    let stop = gcode.find("M5").unwrap();
    assert!(stop > at[3], "{gcode}");
    // The moves are the two parts' own.
    let cuts = |b: &Built| b.program.moves.iter().filter(|m| matches!(m, Move::Feed { .. })).count();
    assert_eq!(cuts(&joined), 2 * cuts(&full));
}

#[test]
fn several_steps_go_into_one_file_and_a_shared_tool_stays_in() {
    let p = three_ops();
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    // Pocket then contour, both with the end mill: one tool, loaded once.
    let two = preview_combined(&p, &ids(&["j", "c"])).unwrap();
    assert_eq!(two.problems, []);
    assert_eq!(two.built.interpreted.tool_changes, [1]);
    assert_eq!(two.built.gcode.matches("M6").count(), 1);
    assert_eq!(two.built.file_name, "Test-board-01-stock.cnc");
    assert_eq!(two.built.stock.through, 0.2);
    assert!(two
        .built
        .notes
        .iter()
        .any(|w| w.starts_with("Outline: ")));
    // The file cuts what the two files cut one after the other.
    let alone: f64 = ["j", "c"]
        .iter()
        .map(|id| build(&p, id, Part::Pocket).unwrap().stats.cutting_length)
        .sum();
    assert!((two.built.stats.cutting_length - alone).abs() < 1e-6);
    let lowest = two.map.z.iter().fold(f32::INFINITY, |a, b| a.min(*b));
    assert!((lowest + 6.2).abs() < 1e-4);

    // The same bit under another id, as a project carries a copy from
    // another tool list beside the list's own, is one tool in the file.
    let mut twice = p.clone();
    let mut copy = twice.tools[0].clone();
    copy.id = "t-endmill-copy".into();
    copy.note = Some("from another list".into());
    twice.tools.push(copy);
    if let Task::Contour { tool_id, .. } = &mut twice.steps[1].task {
        *tool_id = Some("t-endmill-copy".into());
    }
    let one = preview_combined(&twice, &ids(&["j", "c"])).unwrap();
    assert_eq!(one.problems, []);
    assert_eq!(one.built.program.tools.len(), 1);
    // Its line is the first id's, which has the time of both.
    assert_eq!(one.built.stats.per_tool.len(), 1);
    assert_eq!(one.built.stats.per_tool[0].tool_id, "t-endmill");
    assert_eq!(one.built.interpreted.tool_changes, [1]);
    assert_eq!(one.built.gcode.matches("M6").count(), 1);
    assert_eq!(one.built.gcode.matches("flat end mill)").count(), 1);
    assert_eq!(one.built.gcode, two.built.gcode);
    // One that differs in a measure is another tool.
    twice.tools[2].flute_length = Some(30.0);
    let other = preview_combined(&twice, &ids(&["j", "c"])).unwrap();
    assert_eq!(other.built.interpreted.tool_changes, [1, 2]);

    // Numbers kept in the project are the numbers in every file: alone
    // or joined, a tool is called for by its own, and one the project
    // has no number for takes the lowest that is free.
    let mut numbered = p.clone();
    numbered.tool_numbers.insert("t-endmill".into(), 4);
    let alone = build(&numbered, "c", Part::Pocket).unwrap();
    assert_eq!(alone.interpreted.tool_changes, [4]);
    assert_eq!(alone.stats.per_tool[0].number, 4);
    assert!(alone.gcode.contains("M6 T4") && alone.gcode.contains("(T4  "));
    let bevel = build(&numbered, "v", Part::Pocket).unwrap();
    assert_eq!(bevel.interpreted.tool_changes, [1]);
    let all = preview_combined(&numbered, &ids(&["j", "v", "c"])).unwrap();
    assert_eq!(all.problems, []);
    assert_eq!(all.built.interpreted.tool_changes, [4, 1, 4]);
    let listed: Vec<u32> = all.built.program.tools.iter().map(|t| t.number).collect();
    assert_eq!(listed, [1, 4]);
    numbered.tool_numbers.insert("t-vbit".into(), 1);
    numbered.tool_numbers.insert("t-other".into(), 2);
    assert!(numbered.validate().is_ok());
    let both = preview_combined(&numbered, &ids(&["j", "v", "c"])).unwrap();
    assert_eq!(both.built.interpreted.tool_changes, [4, 1, 4]);
    numbered.tool_numbers.insert("t-other".into(), 4);
    assert!(numbered
        .validate()
        .unwrap_err()
        .contains("share the number 4"));

    // With the chamfer between them the end mill is loaded twice, under one number.
    let three = preview_combined(&p, &ids(&["j", "v", "c"])).unwrap();
    assert_eq!(three.problems, []);
    assert_eq!(three.built.interpreted.tool_changes, [1, 2, 1]);
    assert_eq!(three.built.stats.per_tool.len(), 2);

    // One step that cannot be built stops the file, and says which.
    let mut bad = p.clone();
    bad.steps[2].task = Task::Chamfer {
        start_depth: 0.0,
        side: Side::Inside,
        width: 1.0,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: None,
    };
    let reasons = build_combined(&bad, &ids(&["j", "v"]))
        .unwrap_err()
        .join(" | ");
    assert!(reasons.starts_with("Bevel: "), "{reasons}");
    assert!(build_combined(&p, &[]).is_err());
}

#[test]
fn a_file_warns_when_material_above_the_surface_is_faced_after_other_steps() {
    let mut p = three_ops();
    p.steps[2].task = Task::Facing {
        start_depth: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        above: 4.0,
        above_auto: false,
        depth: 0.0,
        margin: 3.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    let ids = vec!["j".to_string(), "v".to_string()];
    let built = build_combined(&p, &ids).unwrap();
    assert!(built.before[0].contains("standing above the surface"));
    // The end mill stays in, and crosses to the facing above that material.
    assert_eq!(built.interpreted.tool_changes, [1]);
    let reversed = build_combined(&p, &["v".to_string(), "j".to_string()]).unwrap();
    assert!(!reversed
        .warnings
        .iter()
        .any(|w| w.contains("standing above")));
}
