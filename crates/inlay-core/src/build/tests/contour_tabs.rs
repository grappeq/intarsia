use super::*;

#[test]
fn a_contour_without_a_depth_goes_through_the_stock_and_can_leave_tabs() {
    let mut p = op_project(Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side: Side::Outside,
        depth: None,
        start_depth: 0.0,
        tabs: true,
        tool_id: Some("t-endmill".into()),
    });
    p.base.thickness = 6.0;
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(preview.built.stock.through, 0.2);
    let cuts = cuts(&preview.built);
    let bottom = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!((bottom + 6.2).abs() < 1e-9, "bottom at {bottom}");
    let notes = preview.built.notes.join(" | ");
    assert!(notes.contains("tabs 4 mm wide and 1 mm thick"), "{notes}");
    let to_do = preview.built.before.join(" | ");
    assert!(to_do.contains("spoilboard"), "{to_do}");
    // Tabs: level cuts 1.2 mm above the bottom of the cut.
    assert!(cuts.iter().any(|q| (q[2] + 5.0).abs() < 1e-9));

    // A depth of the whole stock or more is not a through cut by accident.
    p.steps[0].task = Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side: Side::Outside,
        depth: Some(6.0),
        start_depth: 0.0,
        tabs: false,
        tool_id: Some("t-endmill".into()),
    };
    let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("through the stock"), "{reasons}");
}

/// A through contour with tabs on the test board's rectangle, 6 mm stock.
pub(super) fn tabbed_through(side: Side) -> Project {
    let mut p = op_project(Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side,
        depth: None,
        start_depth: 0.0,
        tabs: true,
        tool_id: Some("t-endmill".into()),
    });
    p.base.thickness = 6.0;
    p
}

/// A square hole `side` mm wide in the middle of the rectangle.
pub(super) fn square_hole(p: &mut Project, side: f64) {
    let (x0, x1, y0, y1) = (
        20.0 - side / 2.0,
        20.0 + side / 2.0,
        15.0 - side / 2.0,
        15.0 + side / 2.0,
    );
    p.design.as_mut().unwrap().regions[0].holes =
        vec![vec![[x0, y0], [x0, y1], [x1, y1], [x1, y0]]];
}

fn tape(p: &Project) -> Option<String> {
    build(p, "j", Part::Pocket)
        .unwrap()
        .before
        .into_iter()
        .find(|w| w.contains("tape"))
}

#[test]
fn a_tabbed_contour_through_the_stock_says_what_it_cuts_free_without_a_tab() {
    // The part alone is held by its tabs.
    assert_eq!(tape(&tabbed_through(Side::Outside)), None);
    // The waste in its hole, cut outside, and the island in it, cut
    // inside, are cut round without one: the waste wider than the tool
    // twice over, the island narrow enough to leave the material round it
    // whole, and held.
    for (side, width) in [(Side::Outside, 10.0), (Side::Inside, 4.0)] {
        let mut p = tabbed_through(side);
        square_hole(&mut p, width);
        assert_eq!(
            tape(&p).as_deref(),
            Some("Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass."),
            "{side:?}"
        );
    }
    // A hole the tool takes out whole leaves nothing to come loose.
    let mut p = tabbed_through(Side::Outside);
    square_hole(&mut p, 4.0);
    assert_eq!(tape(&p), None);
    // A part too small for tabs, beside one that has them: with the
    // waste in the hole, two pieces.
    let mut p = tabbed_through(Side::Outside);
    square_hole(&mut p, 10.0);
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 2,
        color: None,
        layer: 0,
        outer: vec![[52.0, 30.0], [55.0, 30.0], [55.0, 33.0], [52.0, 33.0]],
        holes: vec![],
        feature: None,
    });
    p.steps[0].region_ids = vec![0, 2];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(
        built.notes.iter().any(|w| w.contains("tabs 4 mm wide")),
        "{:?}",
        built.notes
    );
    assert_eq!(
        tape(&p).as_deref(),
        Some("Hold what the cut frees down with tape: 2 pieces are cut round without a tab and will come loose on the last pass.")
    );
    // Not right through, nothing comes loose.
    if let Task::Contour { depth, .. } = &mut p.steps[0].task {
        *depth = Some(3.0);
    }
    assert_eq!(tape(&p), None);
}

// Tabs put where they are wanted.

/// The contour right through the stock round the rectangle, with tabs
/// put at the places `at` of its outline and stretches `free` kept
/// free: by hand where any is put, else worked out.
fn tabs_put(at: &[f64], free: &[(f64, f64)]) -> Project {
    let mut p = tabbed_through(Side::Outside);
    if let Task::Contour {
        tabs_by,
        tabs_at,
        tabs_free,
        ..
    } = &mut p.steps[0].task
    {
        *tabs_by = if at.is_empty() { TabsBy::Spacing } else { TabsBy::Hand };
        *tabs_at = at.iter().map(|&at| crate::project::TabAt { shape: 0, ring: 0, at }).collect();
        *tabs_free = free
            .iter()
            .map(|&(from, to)| crate::project::TabFree { shape: 0, ring: 0, from, to })
            .collect();
    }
    p
}

/// The deepest the tool's centre goes where it passes within a hundredth
/// of `q`, in the file's board.
fn deepest_at(built: &Built, q: Point) -> f64 {
    built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
        .filter(|s| point_segment_distance(q, [s.from[0], s.from[1]], [s.to[0], s.to[1]]) < 0.01)
        .map(|s| s.from[2].min(s.to[2]))
        .fold(f64::INFINITY, f64::min)
}

/// How wide a ring is where the line Y = `y` crosses it.
fn span_across(ring: &[Point], y: f64) -> f64 {
    let n = ring.len();
    let xs: Vec<f64> = (0..n)
        .filter_map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            ((a[1] - y) * (b[1] - y) <= 0.0 && a[1] != b[1])
                .then(|| a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
        })
        .collect();
    xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - xs.iter().copied().fold(f64::INFINITY, f64::min)
}

/// The inlay's inserts, cut out with tabs, and those put by hand on
/// them: `at` places and `free` stretches, each on its shape; by hand
/// where any is put, else worked out.
fn inserts_with_tabs(mut p: Project, at: &[(u32, f64)], free: &[(u32, f64, f64)]) -> Project {
    if let Task::Flat {
        tabs,
        tabs_by,
        tabs_at,
        tabs_free,
        ..
    } = &mut p.steps[0].task
    {
        *tabs = true;
        *tabs_by = if at.is_empty() { TabsBy::Spacing } else { TabsBy::Hand };
        *tabs_at = at.iter().map(|&(shape, at)| crate::project::TabAt { shape, ring: 0, at }).collect();
        *tabs_free = free
            .iter()
            .map(|&(shape, from, to)| crate::project::TabFree { shape, ring: 0, from, to })
            .collect();
    }
    p
}

/// The rectangle cut right through on `side` with a square hole `width`
/// mm wide in it, the tabs put by hand at these places: (ring, at), ring
/// 0 the rectangle's outline and 1 the hole.
fn holed_by_hand(side: Side, width: f64, at: &[(u32, f64)]) -> Project {
    let mut p = tabbed_through(side);
    square_hole(&mut p, width);
    if let Task::Contour { tabs_by, tabs_at, .. } = &mut p.steps[0].task {
        *tabs_by = TabsBy::Hand;
        *tabs_at = at
            .iter()
            .map(|&(ring, at)| crate::project::TabAt { shape: 0, ring, at })
            .collect();
    }
    p
}

/// A tab put on the hole of a shape is left on the cut round the hole,
/// cut outside (the waste in it) and inside (the island in it); by
/// hand the tabs left are exactly those put, also where only the hole
/// has one, and then the outline with none is said. Held both ways,
/// nothing is to be taped. If this fails, a tab put on a hole is lost
/// or lands on the outer outline, the owner's complaint.
#[test]
fn a_tab_put_on_a_hole_stands_on_the_cut_round_it() {
    // The hole's first edge is its left side, its middle (20 - w / 2,
    // 15). Cut inside, a narrow hole, so that the material round it stays
    // whole between the two cuts.
    let on_outline = |t: &TabLeft| (t.at[0] - 20.0).abs() < 0.5 && (t.at[1] - 5.0).abs() < 2.5;
    for (side, width) in [(Side::Outside, 10.0), (Side::Inside, 4.0)] {
        let on_hole = |t: &TabLeft| (t.at[0] - (20.0 - width / 2.0)).abs() < 2.5 && (t.at[1] - 15.0).abs() < 0.5;
        let built = build(&holed_by_hand(side, width, &[(0, 0.5), (1, 0.5)]), "j", Part::Pocket).unwrap();
        assert_eq!(built.tabs.len(), 2, "{side:?}: {:?}", built.tabs);
        assert!(built.tabs.iter().all(|t| t.placed));
        assert!(built.tabs.iter().any(on_hole), "{side:?}: {:?}", built.tabs);
        assert!(built.tabs.iter().any(on_outline), "{side:?}: {:?}", built.tabs);
        assert!(!built.warnings.iter().any(|w| w.contains("placed")), "{side:?}: {:?}", built.warnings);
        assert!(!built.before.iter().any(|b| b.contains("tape")), "{side:?}: {:?}", built.before);
        assert!(built.notes.iter().any(|n| n.contains("2 tabs")), "{side:?}: {:?}", built.notes);
        // The tool goes up over the tab on the hole's cut, and not
        // across from it, on the hole's right side.
        let tab = built.tabs.iter().find(|t| on_hole(t)).unwrap();
        let full = deepest_at(&built, [40.0 - tab.at[0], 15.0]);
        assert!(full.is_finite(), "{side:?}");
        assert!(deepest_at(&built, tab.at) > full + 0.5, "{side:?}");

        // Only the hole has one: that one, and the outline said.
        let built = build(&holed_by_hand(side, width, &[(1, 0.5)]), "j", Part::Pocket).unwrap();
        assert_eq!(built.tabs.len(), 1, "{side:?}");
        assert!(on_hole(&built.tabs[0]), "{side:?}: {:?}", built.tabs);
        assert!(
            built.warnings.contains(&"An outline has no tab placed on it: nothing holds what it frees.".to_string()),
            "{side:?}: {:?}",
            built.warnings
        );
    }
}

/// A place on a hole the shape does not have, or past the end of the
/// hole's ring, is said as a stale place is, and nothing is left for
/// it. If this fails, such a place lands elsewhere, or is quietly
/// dropped.
#[test]
fn a_place_on_a_hole_the_shape_has_not_is_said() {
    let said = "A placed tab is on a shape this step no longer cuts, or past the end of its outline: place it again.";
    for at in [(2, 0.5), (1, 4.0)] {
        let built = build(&holed_by_hand(Side::Outside, 10.0, &[(0, 0.5), at]), "j", Part::Pocket).unwrap();
        assert_eq!(built.tabs.len(), 1, "{at:?}");
        assert!(built.warnings.contains(&said.to_string()), "{at:?}: {:?}", built.warnings);
    }
    // A stretch kept free on such a hole likewise.
    let mut p = tabs_put(&[], &[]);
    square_hole(&mut p, 10.0);
    if let Task::Contour { tabs_free, .. } = &mut p.steps[0].task {
        tabs_free.push(crate::project::TabFree { shape: 0, ring: 2, from: 0.0, to: 1.0 });
    }
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(
        built.warnings.iter().any(|w| w.starts_with("A stretch kept free of tabs is on a shape this step no longer cuts")),
        "{:?}",
        built.warnings
    );
}

/// A tab put on a hole that another shape of the step fills, so that
/// the step cuts neither, is said, and left nowhere: not on the outline
/// round it, though that is within the tool's reach. If this fails, a
/// tab placed on a hole that is not cut lands on the outer outline.
#[test]
fn a_tab_put_on_a_hole_another_shape_fills_is_said_and_left_nowhere() {
    // The hole 2 mm in from the outline at the bottom; a tab in the
    // middle of its bottom side, (20, 7), within the tool's reach of
    // the outline's track.
    let mut p = holed_by_hand(Side::Outside, 16.0, &[(1, 3.5)]);
    let design = p.design.as_mut().unwrap();
    let mut filling = design.regions[0].clone();
    filling.id = 1;
    filling.outer = design.regions[0].holes[0].iter().rev().copied().collect();
    filling.holes = Vec::new();
    design.regions.push(filling);
    p.steps[0].region_ids = vec![0, 1];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.tabs.is_empty(), "{:?}", built.tabs);
    assert!(
        built.warnings.contains(&"A placed tab is on a hole this step does not cut, as another of its shapes covers it: place it again.".to_string()),
        "{:?}",
        built.warnings
    );
    // The frame alone: its hole is cut, and the tab stands on it.
    p.steps[0].region_ids = vec![0];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(built.tabs.len(), 1, "{:?}", built.tabs);
    assert!((built.tabs[0].at[0] - 20.0).abs() < 0.5 && built.tabs[0].at[1] > 7.0, "{:?}", built.tabs);
}

/// Worked out, a hole has no tabs: a stretch of it kept free changes
/// nothing in the file and is not said to be lost, and the file is as
/// it was without it. If this fails, keeping a hole's edge free adds
/// or moves tabs, or the G-code of a project with nothing on a hole
/// changes.
#[test]
fn worked_out_a_hole_has_no_tabs_and_keeping_it_free_changes_nothing() {
    let mut p = tabs_put(&[], &[]);
    square_hole(&mut p, 10.0);
    let before = build(&p, "j", Part::Pocket).unwrap();
    assert!(!before.tabs.is_empty());
    assert!(before.tabs.iter().all(|t| !(t.at[0] > 13.0 && t.at[0] < 27.0 && t.at[1] > 8.0 && t.at[1] < 22.0)), "{:?}", before.tabs);
    if let Task::Contour { tabs_free, .. } = &mut p.steps[0].task {
        tabs_free.push(crate::project::TabFree { shape: 0, ring: 1, from: 0.0, to: 1.0 });
    }
    let after = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(after.gcode, before.gcode);
    assert_eq!(after.warnings, before.warnings);
}

/// The inserts of a flat inlay: a tab put on a hole of an insert stands
/// on the cut round it, on the inserts' own board. If this fails, the
/// waste in an insert's hole cannot be held.
#[test]
fn a_tab_put_on_an_inserts_hole_stands_there() {
    let mut p = inserts_with_tabs(project(), &[(0, 0.5)], &[]);
    p.steps[0].region_ids = vec![0];
    p.design.as_mut().unwrap().regions[0].holes = vec![vec![[15.0, 10.0], [15.0, 20.0], [25.0, 20.0], [25.0, 10.0]]];
    let without = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(without.tabs.len(), 1);
    assert!(without.before.iter().any(|b| b.starts_with("Hold the waste in the inserts' holes down with tape")), "{:?}", without.before);
    if let Task::Flat { tabs_at, .. } = &mut p.steps[0].task {
        tabs_at.push(crate::project::TabAt { shape: 0, ring: 1, at: 0.5 });
    }
    let built = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(built.tabs.len(), 2, "{:?}", built.tabs);
    assert!(built.tabs.iter().all(|t| t.placed));
    // In the drawing's coordinates: one by the hole's left side.
    assert!(
        built.tabs.iter().any(|t| (t.at[0] - 15.0).abs() < 2.5 && (t.at[1] - 15.0).abs() < 0.5),
        "{:?}",
        built.tabs
    );
    assert!(!built.before.iter().any(|b| b.contains("tape")), "{:?}", built.before);

    // Another insert filling the hole: the hole is not cut, and the tab
    // on it is said, and left nowhere.
    let design = p.design.as_mut().unwrap();
    let mut filling = design.regions[0].clone();
    filling.id = 7;
    filling.outer = design.regions[0].holes[0].iter().rev().copied().collect();
    filling.holes = Vec::new();
    design.regions.push(filling);
    p.steps[0].region_ids = vec![0, 7];
    let built = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(built.tabs.len(), 1, "{:?}", built.tabs);
    assert!(
        built.warnings.iter().any(|w| w.starts_with("A placed tab is on a hole this step does not cut")),
        "{:?}",
        built.warnings
    );
}

/// An outline kept free of tabs all round is said to be so, not too
/// short for them, and what it frees is still to be held down with
/// tape; one truly too short is said to be. The inserts likewise. If
/// this fails, the file says the wrong reason for having no tabs, or
/// leaves a part loose without saying so.
#[test]
fn an_outline_kept_free_all_round_is_said_so_and_still_taped() {
    let built = build(&tabs_put(&[], &[(0.0, 0.0)]), "j", Part::Pocket).unwrap();
    assert!(built.tabs.is_empty());
    assert!(
        built.warnings.contains(&"No tabs are left: the outlines are kept free of them.".to_string()),
        "{:?}",
        built.warnings
    );
    assert!(!built.warnings.iter().any(|w| w.contains("too short")));
    assert!(!built.notes.iter().any(|n| n.contains("mm wide")), "{:?}", built.notes);
    assert!(built.before.iter().any(|b| b.starts_with("Hold what the cut frees down with tape")), "{:?}", built.before);
    // Too short, with nothing kept free.
    let mut p = tabs_put(&[], &[]);
    p.design.as_mut().unwrap().regions[0].outer = vec![[5.0, 5.0], [9.0, 5.0], [9.0, 9.0], [5.0, 9.0]];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.warnings.contains(&"The outlines are too short for tabs, so none are left.".to_string()), "{:?}", built.warnings);
    assert!(!built.warnings.iter().any(|w| w.contains("kept free")));
    assert!(built.before.iter().any(|b| b.starts_with("Hold what the cut frees down with tape")));

    // The insert kept free all round.
    let mut p = inserts_with_tabs(project(), &[], &[(0, 0.0, 0.0)]);
    p.steps[0].region_ids = vec![0];
    let built = build(&p, "j", Part::Plug).unwrap();
    assert!(built.tabs.is_empty());
    assert!(
        built.before.contains(&"Hold it down with tape: the insert is left without tabs and will come loose on the last pass.".to_string()),
        "{:?}",
        built.before
    );
    assert!(!built.before.iter().any(|b| b.contains("too small")));
    // One of two kept free, the other held.
    let built = build(&inserts_with_tabs(project(), &[], &[(0, 0.0, 0.0)]), "j", Part::Plug).unwrap();
    assert!(!built.tabs.is_empty());
    assert!(
        built.before.contains(&"Hold it down with tape: 1 of the 2 inserts are left without tabs and will come loose on the last pass.".to_string()),
        "{:?}",
        built.before
    );
    assert!(!built.before.iter().any(|b| b.contains("too small")));
}

/// A tab put on inserts with no board left under their tabs does
/// nothing, and is said; with board left it stands, and nothing is
/// said of it. If this fails, a place put by hand is quietly dropped.
#[test]
fn a_tab_put_where_the_cut_leaves_no_tabs_is_said() {
    let idle = "A placed tab is on a cut that leaves no tabs.".to_string();
    let mut p = inserts_with_tabs(short_and_long(), &[(0, 0.5)], &[(1, 0.2, 0.4)]);
    let built = build(&p, "j", Part::Plug).unwrap();
    assert!(!built.warnings.contains(&idle), "{:?}", built.warnings);
    assert_eq!(built.tabs.iter().filter(|t| t.placed).count(), 1);
    // The pocket as deep as the inserts are thick: the end that goes
    // into it is cut first, through all of them.
    if let Task::Flat {
        insert_thickness,
        pocket_depth,
        tabs_at,
        ..
    } = &mut p.steps[0].task
    {
        (*insert_thickness, *pocket_depth) = (3.0, 3.0);
        tabs_at.push(crate::project::TabAt { shape: 1, ring: 0, at: 1.5 });
    }
    let built = build(&p, "j", Part::Plug).unwrap();
    assert!(built.tabs.is_empty());
    assert!(
        built.warnings.contains(&"2 placed tabs are on cuts that leave no tabs.".to_string()),
        "{:?}",
        built.warnings
    );
    // A stretch kept free there needs no word.
    assert!(!built.warnings.iter().any(|w| w.contains("kept free")));
}

/// One tab is said as one: "1 tab … is left", "holds"; more as before.
/// If this fails, the file speaks of "1 tabs".
#[test]
fn one_tab_is_said_as_one() {
    assert_eq!(
        tabs_note(1, "4", "1", CONTOUR_TABS),
        "1 tab 4 mm wide and 1 mm thick is left across the cut. Cut it and trim the edge afterwards."
    );
    assert_eq!(
        tabs_note(3, "4", "1", CONTOUR_TABS),
        "3 tabs 4 mm wide and 1 mm thick are left across the cut. Cut them and trim the edge afterwards."
    );
    assert_eq!(
        tabs_note(1, "4", "1.5", PLUG_TABS),
        "1 tab 4 mm wide and 1.5 mm thick holds the plug to its board. Cut it and trim the edge before use."
    );
    assert_eq!(
        tabs_note(4, "4", "1.5", PLUG_TABS),
        "4 tabs 4 mm wide and 1.5 mm thick hold the plug to its board. Cut them and trim the edge before use."
    );
    assert_eq!(
        tabs_note(6, "4", "1", INSERT_TABS),
        "6 tabs 4 mm wide and 1 mm thick hold the inserts to their board. Cut them and sand the edge flush before fitting."
    );
    // An insert too small for tabs, held by the one put on it.
    let mut p = inserts_with_tabs(project(), &[(0, 0.5)], &[]);
    p.steps[0].region_ids = vec![0];
    p.design.as_mut().unwrap().regions[0].outer = vec![[5.0, 5.0], [9.0, 5.0], [9.0, 9.0], [5.0, 9.0]];
    let built = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(built.tabs.len(), 1, "{:?} {:?}", built.warnings, built.notes);
    assert!(
        built.notes.iter().any(|n| n.starts_with("1 tab ")
            && n.ends_with(" mm thick holds the insert to its board. Cut it and sand the edge flush before fitting.")),
        "{:?}",
        built.notes
    );
    assert!(!built.before.iter().any(|b| b.contains("tape")), "{:?}", built.before);
}

/// The tabs of each file joined into one, in the list and as the
/// timeline joins them, are all given with the joined file. If this
/// fails, the page loses the tabs of a file once it is joined.
#[test]
fn the_tabs_are_given_with_the_joined_file() {
    let mut p = tabs_put(&[0.5], &[]);
    let mut second = p.steps[0].clone();
    second.id = "k".into();
    second.name = "Again".into();
    if let Task::Contour { tabs_at, .. } = &mut second.task {
        tabs_at[0].at = 2.5;
    }
    p.steps.push(second);
    let (j, k) = (build(&p, "j", Part::Pocket).unwrap(), build(&p, "k", Part::Pocket).unwrap());
    assert!(!j.tabs.is_empty() && !k.tabs.is_empty());
    let both: Vec<TabLeft> = j.tabs.iter().chain(&k.tabs).cloned().collect();
    let joined = build_combined(&p, &["j".to_string(), "k".to_string()]).unwrap();
    assert_eq!(joined.tabs, both);
    let t = crate::timeline::timeline(&p).unwrap();
    let file = t
        .files
        .iter()
        .find(|f| f.step_ids == ["j", "k"])
        .unwrap_or_else(|| panic!("{:?}", t.files.iter().map(|f| &f.step_ids).collect::<Vec<_>>()));
    let parts: Vec<TabLeft> = t
        .steps
        .iter()
        .filter_map(|s| s.part.as_deref().and_then(|b| b.as_ref().ok()))
        .flat_map(|b| b.tabs.clone())
        .collect();
    assert_eq!(parts.len(), both.len());
    assert_eq!(file.built.as_ref().unwrap().tabs, parts);
}

/// The count of tabs the file's note says it leaves.
fn tabs_said(built: &Built) -> usize {
    built
        .notes
        .iter()
        .find_map(|n| n.split(' ').next().filter(|_| n.contains(" tab")).and_then(|n| n.parse().ok()))
        .expect("the file says its tabs")
}

/// A tab put in the middle of the rectangle's bottom edge stands there:
/// the tool goes over it at the tab's top and through the board beside
/// it. The page is told it, placed, with its true shape: the tab's width
/// in the middle of the cut and nearly the tool's diameter more by the
/// walls, as the simulated stock has it too, to within its grid. If
/// this fails, a tab put by hand is left elsewhere, or drawn otherwise
/// than the tool leaves it.
#[test]
fn a_placed_tab_stands_where_it_was_put_and_the_page_is_given_its_shape() {
    let p = tabs_put(&[0.5], &[]);
    let made = preview(&p, "j", Part::Pocket).unwrap();
    let built = &made.built;
    let setup = Setup::of(&p, &p.steps[0]);
    let (w, r, thickness) = (setup.tab_width, 3.175 / 2.0, p.base.thickness);
    let centre = [20.0, 5.0 - r];
    let placed: Vec<&TabLeft> = built.tabs.iter().filter(|t| t.placed).collect();
    assert_eq!(placed.len(), 1, "{:?}", built.tabs);
    assert!(distance(placed[0].at, centre) < 0.01, "{:?}", placed[0].at);
    assert_eq!(tabs_said(built), built.tabs.len());
    // The only one, put by hand.
    assert_eq!(built.warnings, ["A part is held by one tab only."]);
    // Over it at the tab's top, through the board beside it.
    let top = deepest_at(built, centre);
    assert!(top > -thickness + 0.1 && top < -thickness / 2.0, "{top}");
    assert!(deepest_at(built, [20.0 - w / 2.0 - r - 1.0, centre[1]]) < -thickness);
    // Its shape, by how far from the tool's centre line across the cut.
    let width_at = |y: f64| {
        let d = (y - centre[1]).abs().min(r);
        w + 2.0 * (r - (r * r - d * d).sqrt())
    };
    let outline = &placed[0].outline;
    let map = &made.map;
    let mut widths = Vec::new();
    for y in [centre[1], 5.0 - 0.06, 5.0 - 2.0 * r + 0.06] {
        assert!((span_across(outline, y) - width_at(y)).abs() < 0.02, "{y}: {}", span_across(outline, y));
        // The row of cells there: material standing above the board's bottom.
        let iy = (y / map.cell) as usize;
        let yc = map.centre(0, iy)[1];
        let ix = (20.0 / map.cell) as usize;
        let stands = |ix: usize| map.at(ix, iy) as f64 > -thickness + 0.01;
        assert!(stands(ix), "{y}");
        let (mut lo, mut hi) = (ix, ix);
        while stands(lo - 1) {
            lo -= 1;
        }
        while stands(hi + 1) {
            hi += 1;
        }
        let got = (hi - lo + 1) as f64 * map.cell;
        assert!((got - width_at(yc)).abs() <= 2.5 * map.cell, "{y}: {got} for {}", width_at(yc));
        widths.push(got);
    }
    // By the walls, wider by most of the tool's diameter: 0.06 mm in
    // from them, by 2.3 mm of its 3.175, as its round leaves it there.
    assert!(widths[1] - widths[0] > 2.0 && widths[2] - widths[0] > 2.0, "{widths:?}");
    // Put by hand, it is the only one.
    assert_eq!(built.tabs.len(), 1);
}

/// A contour without tabs, or with nothing put by hand, gives the page
/// its worked-out tabs or none; a file without tabs has none.
#[test]
fn the_worked_out_tabs_are_given_too_and_none_without_tabs() {
    let built = build(&tabbed_through(Side::Outside), "j", Part::Pocket).unwrap();
    assert!(!built.tabs.is_empty() && built.tabs.iter().all(|t| !t.placed));
    assert_eq!(tabs_said(&built), built.tabs.len());
    let mut p = tabs_put(&[0.5], &[]);
    if let Task::Contour { tabs, .. } = &mut p.steps[0].task {
        *tabs = false;
    }
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.tabs.is_empty());
    let json = serde_json::to_value(&built).unwrap();
    assert_eq!(json["tabs"], serde_json::json!([]));
    let built = build(&tabs_put(&[0.5], &[]), "j", Part::Pocket).unwrap();
    let json = serde_json::to_value(&built).unwrap();
    let first = &json["tabs"][0];
    assert!(first["outline"].is_array() && first["at"].is_array() && first["placed"].is_boolean(), "{first}");
}

/// A place on a shape the step does not cut, or past the end of its
/// outline, is skipped and said, as is a stretch kept free; a part
/// held by one tab is said. If this fails, a stale place is quietly
/// lost, or a part held by one tab is not pointed out.
#[test]
fn a_place_the_build_cannot_find_is_said_and_so_is_a_part_on_one_tab() {
    let mut p = tabs_put(&[0.5, 9.0], &[]);
    if let Task::Contour { tabs_at, .. } = &mut p.steps[0].task {
        tabs_at.push(crate::project::TabAt { shape: 1, ring: 0, at: 0.5 });
    }
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(
        built.warnings.contains(&"2 placed tabs are on shapes this step no longer cuts, or past the ends of their outlines: place them again.".to_string()),
        "{:?}",
        built.warnings
    );
    // The one that was found stands, alone.
    assert_eq!(built.tabs.len(), 1);
    assert!(built.tabs[0].placed);
    let built = build(&tabs_put(&[], &[(4.5, 1.0)]), "j", Part::Pocket).unwrap();
    assert!(built.warnings.contains(&"A stretch kept free of tabs is on a shape this step no longer cuts, or past the end of its outline: set it again.".to_string()));
    let built = build(&tabs_put(&[9.0], &[]), "j", Part::Pocket).unwrap();
    assert!(built.warnings.contains(&"A placed tab is on a shape this step no longer cuts, or past the end of its outline: place it again.".to_string()));

    // A small square too short for tabs, with one put on it.
    let mut p = tabs_put(&[0.5], &[]);
    p.design.as_mut().unwrap().regions[0].outer = vec![[5.0, 5.0], [9.0, 5.0], [9.0, 9.0], [5.0, 9.0]];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(built.tabs.len(), 1);
    assert!(built.warnings.contains(&"A part is held by one tab only.".to_string()), "{:?}", built.warnings);
    assert!(built.notes.iter().any(|n| n.starts_with("1 tab 4 mm wide") && n.contains(" is left across the cut. Cut it and trim")), "{:?}", built.notes);
    let made = preview(&p, "j", Part::Pocket).unwrap();
    assert!(made.checks.is_empty(), "{:?}", made.checks);
}

/// A stretch kept free has no tab: the tool goes through the board all
/// along it. If this fails, a tab is left where the user asked for none.
#[test]
fn a_stretch_kept_free_is_cut_through_all_along() {
    let r = 3.175 / 2.0;
    let before = build(&tabs_put(&[], &[]), "j", Part::Pocket).unwrap();
    // Of the whole outline but the top edge, from (35, 25) round to (5, 25).
    let built = build(&tabs_put(&[], &[(3.0, 2.0)]), "j", Part::Pocket).unwrap();
    let thickness = 6.0;
    for k in 0..=60 {
        for q in [[5.0 + k as f64 * 0.5, 5.0 - r], [5.0 - r, 5.0 + k as f64 / 3.0], [35.0 + r, 5.0 + k as f64 / 3.0]] {
            assert!(deepest_at(&built, q) < -thickness, "{q:?}");
        }
    }
    // The tabs that were there stand on the top edge, or go.
    assert!(built.tabs.iter().all(|t| t.at[1] > 25.0), "{:?}", built.tabs);
    assert!(!built.tabs.is_empty() && built.tabs.len() <= before.tabs.len());
}

/// Put by hand, the tabs are those placed and no others, and a stretch
/// kept free is not used; worked out, a place put by hand is not used,
/// and the file is as with nothing placed. Both lists are kept in the
/// project either way. If this fails, three placed come out as five, as
/// the owner found, or switching the way loses what was set.
#[test]
fn by_hand_three_placed_are_three_and_evenly_the_placed_are_not_used() {
    let mut p = tabs_put(&[0.5, 1.5, 2.5], &[(0.0, 0.0)]);
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(built.tabs.len(), 3, "{:?}", built.tabs);
    assert!(built.tabs.iter().all(|t| t.placed));
    assert_eq!(tabs_said(&built), 3);
    assert!(!built.warnings.iter().any(|w| w.contains("kept free")), "{:?}", built.warnings);
    // Evenly: as with nothing placed, the whole outline kept free.
    if let Task::Contour { tabs_by, .. } = &mut p.steps[0].task {
        *tabs_by = TabsBy::Spacing;
    }
    let even = build(&p, "j", Part::Pocket).unwrap();
    let free_only = build(&tabs_put(&[], &[(0.0, 0.0)]), "j", Part::Pocket).unwrap();
    assert_eq!(even.gcode, free_only.gcode);
    assert!(even.tabs.is_empty());
    // Evenly with nothing kept free: the file of a contour with nothing placed.
    if let Task::Contour { tabs_free, .. } = &mut p.steps[0].task {
        tabs_free.clear();
    }
    let plain = build(&tabbed_through(Side::Outside), "j", Part::Pocket).unwrap();
    assert_eq!(build(&p, "j", Part::Pocket).unwrap().gcode, plain.gcode);
    if let Task::Contour { tabs_at, .. } = &p.steps[0].task {
        assert_eq!(tabs_at.len(), 3);
    }
    // The inserts likewise: two placed on the first, by hand, and the
    // second has none.
    let p = inserts_with_tabs(project(), &[(0, 0.5), (0, 2.5)], &[(0, 0.0, 0.0)]);
    let built = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(built.tabs.len(), 2, "{:?}", built.tabs);
    assert!(built.tabs.iter().all(|t| t.placed));
}

/// The tabs a 30 mm square gets evenly, each put by hand at the nearest
/// point of its outline, as the page's "Start from the even ones" puts
/// them, stand where they stood, or for one on the arc the track goes
/// round a corner with, no further than to the middle of that arc: the
/// corner it is put on. If this fails, a tab taken from the even ones
/// jumps to the far end of a corner's arc when it is put by hand.
#[test]
fn the_even_tabs_put_by_hand_stay_where_they_were() {
    let square: Vec<Point> = vec![[10.0, 10.0], [40.0, 10.0], [40.0, 40.0], [10.0, 40.0]];
    let mut p = tabs_put(&[], &[]);
    p.design.as_mut().unwrap().regions[0].outer = square.clone();
    p.setup.tab_spacing = 6.0;
    let r = 3.175 / 2.0;
    let even = build(&p, "j", Part::Pocket).unwrap();
    // One stands on a corner's arc, beyond the square both ways.
    let off = |v: f64| !(10.0..=40.0).contains(&v);
    assert!(even.tabs.iter().any(|t| off(t.at[0]) && off(t.at[1])), "{:?}", even.tabs);
    // Each at the nearest point of the outline, as an edge and a
    // fraction along it.
    let place = |q: Point| {
        let mut best = (0.0, f64::INFINITY);
        for i in 0..4 {
            let (a, b) = (square[i], square[(i + 1) % 4]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let d = distance(q, [a[0] + dx * t, a[1] + dy * t]);
            if d < best.1 {
                best = ((i as f64 + t) % 4.0, d);
            }
        }
        best.0
    };
    let places: Vec<f64> = even.tabs.iter().map(|t| place(t.at)).collect();
    assert!(places.contains(&2.0), "{places:?}");
    let mut hand = p.clone();
    if let Task::Contour { tabs_by, tabs_at, .. } = &mut hand.steps[0].task {
        *tabs_by = TabsBy::Hand;
        *tabs_at = places.iter().map(|&at| crate::project::TabAt { shape: 0, ring: 0, at }).collect();
    }
    let by_hand = build(&hand, "j", Part::Pocket).unwrap();
    assert_eq!(by_hand.tabs.len(), even.tabs.len(), "{:?}", by_hand.tabs);
    let half_arc = r * std::f64::consts::FRAC_PI_4;
    for t in &even.tabs {
        let moved = by_hand.tabs.iter().map(|h| distance(h.at, t.at)).fold(f64::INFINITY, f64::min);
        assert!(moved <= half_arc + 0.01, "{:?} moved {moved}", t.at);
    }
    // The one put on the corner stands in the middle of its arc.
    let middle = [40.0 + r / 2f64.sqrt(), 40.0 + r / 2f64.sqrt()];
    assert!(by_hand.tabs.iter().any(|h| distance(h.at, middle) < 0.01), "{:?}", by_hand.tabs);
}

/// Put by hand with none placed, nothing holds what a cut right through
/// frees, and the build says so: once where none is placed at all, by
/// outline where some have none. If this fails, a part comes loose with
/// no word, or is said to be too short for tabs.
#[test]
fn by_hand_with_none_placed_the_build_warns() {
    let mut p = tabs_put(&[], &[]);
    if let Task::Contour { tabs_by, .. } = &mut p.steps[0].task {
        *tabs_by = TabsBy::Hand;
    }
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.tabs.is_empty());
    assert!(
        built.warnings.contains(&"No tabs are placed: nothing holds what the cut frees.".to_string()),
        "{:?}",
        built.warnings
    );
    assert!(!built.warnings.iter().any(|w| w.contains("too short") || w.contains("outline has")), "{:?}", built.warnings);
    assert!(!built.notes.iter().any(|n| n.contains("mm wide")), "{:?}", built.notes);
    assert!(built.before.iter().any(|b| b.starts_with("Hold what the cut frees down with tape")), "{:?}", built.before);
    // Not cut through: a groove needs no word.
    if let Task::Contour { depth, .. } = &mut p.steps[0].task {
        *depth = Some(3.0);
    }
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(!built.warnings.iter().any(|w| w.contains("tab")), "{:?}", built.warnings);
    // The inserts: one of two has a tab placed.
    let mut p = inserts_with_tabs(project(), &[(0, 0.5)], &[]);
    let built = build(&p, "j", Part::Plug).unwrap();
    assert!(
        built.warnings.contains(&"An outline has no tab placed on it: nothing holds what it frees.".to_string()),
        "{:?}",
        built.warnings
    );
    assert!(
        built.before.contains(&"Hold it down with tape: 1 of the 2 inserts are left without tabs and will come loose on the last pass.".to_string()),
        "{:?}",
        built.before
    );
    // None on either.
    if let Task::Flat { tabs_at, .. } = &mut p.steps[0].task {
        tabs_at.clear();
    }
    let built = build(&p, "j", Part::Plug).unwrap();
    assert!(built.warnings.contains(&"No tabs are placed: nothing holds what the cut frees.".to_string()), "{:?}", built.warnings);
}

/// A place is the same spot of the same edge of the shape's stored
/// outline wherever the shape is moved, however it is scaled, and as
/// the drawing is mirrored. If this fails, a tab moves off its spot
/// when its shape is moved, or a mirrored drawing has it on the far side.
#[test]
fn a_placed_tab_follows_its_shape_moved_scaled_and_mirrored() {
    let r = 3.175 / 2.0;
    let placed_at = |p: &Project| -> Point {
        let built = build(p, "j", Part::Pocket).unwrap();
        let placed: Vec<Point> = built.tabs.iter().filter(|t| t.placed).map(|t| t.at).collect();
        assert_eq!(placed.len(), 1, "{:?} {:?}", built.tabs, built.warnings);
        placed[0]
    };
    let mut p = tabs_put(&[0.25], &[]);
    assert!(distance(placed_at(&p), [12.5, 5.0 - r]) < 0.01);
    // Moved and stretched: a quarter of the way along the first edge still.
    p.design.as_mut().unwrap().regions[0].outer = vec![[10.0, 8.0], [50.0, 8.0], [50.0, 30.0], [10.0, 30.0]];
    assert!(distance(placed_at(&p), [20.0, 8.0 - r]) < 0.01);
    // Scaled with the drawing.
    p.design.as_mut().unwrap().scale = 0.5;
    assert!(distance(placed_at(&p), [10.0, 4.0 - r]) < 0.01);
    // Mirrored: the drawing turned over left to right before it is scaled.
    let d = p.design.as_mut().unwrap();
    d.scale = 1.0;
    d.mirror = true;
    assert!(distance(placed_at(&p), [60.0 - 20.0, 8.0 - r]) < 0.01);
    // The fourth edge, from (10, 30) down to (10, 8), a quarter of the way.
    if let Task::Contour { tabs_at, .. } = &mut p.steps[0].task {
        tabs_at[0].at = 3.25;
    }
    assert!(distance(placed_at(&p), [50.0 + r, 30.0 - 5.5]) < 0.01);
}

/// The inserts of a flat inlay take their placed tabs on their own
/// board, mirrored where they are cut to go in face down, and the page
/// is told them where they sit on the stock. If this fails, an
/// insert cut mirrored has its tab on the wrong side.
#[test]
fn an_inserts_placed_tab_is_where_it_was_put_also_cut_mirrored() {
    for (mut p, radius) in [(project(), 3.175 / 2.0), (short_and_long(), 2.25)] {
        if let Task::Flat {
            tabs, tabs_by, tabs_at, ..
        } = &mut p.steps[0].task
        {
            *tabs = true;
            *tabs_by = TabsBy::Hand;
            *tabs_at = vec![crate::project::TabAt { shape: 0, ring: 0, at: 0.5 }];
        }
        let built = build(&p, "j", Part::Plug).unwrap();
        // The insert is the drawing less half the allowance, 0.05.
        let centre = [20.0, 5.05 - radius];
        let placed: Vec<&TabLeft> = built.tabs.iter().filter(|t| t.placed).collect();
        assert_eq!(placed.len(), 1, "{radius}: {:?}", built.tabs);
        assert!(distance(placed[0].at, centre) < 0.01, "{radius}: {:?}", placed[0].at);
        assert!(built.tabs.iter().all(|t| t.outline.len() > 3));
        // On the insert board, the tool goes over it there.
        let on_board = match (built.frame, built.origin) {
            (Some(frame), None) => [frame.mirror_x - centre[0], centre[1] - frame.offset_y],
            (None, Some(origin)) => [centre[0] - origin[0], centre[1] - origin[1]],
            other => panic!("{other:?}"),
        };
        let top = deepest_at(&built, on_board);
        assert!(top > -built.stock.thickness + 0.1, "{radius}: {top}");
        assert!(deepest_at(&built, [on_board[0] + 8.0, on_board[1]]) < -built.stock.thickness);
        assert_eq!(radius == 2.25, built.frame.is_some());
    }
}

#[test]
fn a_contour_simulated_alone_says_what_it_cuts_free() {
    let mut p = tabbed_through(Side::Outside);
    assert_eq!(preview(&p, "j", Part::Pocket).unwrap().checks, Vec::<String>::new());
    if let Task::Contour { tabs, .. } = &mut p.steps[0].task {
        *tabs = false;
    }
    let alone = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(
        alone.checks,
        ["One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool."]
    );
    assert_eq!(alone.problems, []);
    // Said by the simulation, not among what the file says of itself,
    // which still says to hold it down.
    let built = &alone.built;
    assert!(!built.warnings.iter().chain(&built.notes).any(|w| w.contains("cut free, ")));
    assert_eq!(
        tape(&p).as_deref(),
        Some("Hold what the cut frees down with tape: without tabs it comes loose on the last pass and can be thrown by the tool.")
    );
}

#[test]
fn a_tab_holds_what_runs_beside_it_and_not_what_touches_its_end() {
    let across = vec![vec![[20.0, -1.0], [20.0, 21.0]]];
    let tab =
        |from: f64| -> Vec<Point> { (0..=8).map(|k| [20.0, from + 0.5 * k as f64]).collect() };
    // A slot right across the board leaves two pieces: one comes loose.
    assert_eq!(freed((40.0, 20.0), &[], &across, 1.0, &[]), 1);
    // A tab across it holds them together.
    assert_eq!(freed((40.0, 20.0), &[], &across, 1.0, &[tab(8.0)]), 0);
    // One that only just reaches the board does not.
    assert_eq!(freed((40.0, 20.0), &[], &across, 1.0, &[tab(19.5)]), 1);
    // Nor does a slot that does not cross the board free anything.
    assert_eq!(
        freed(
            (40.0, 20.0),
            &[],
            &[vec![[20.0, 5.0], [20.0, 15.0]]],
            1.0,
            &[]
        ),
        0
    );
}

#[test]
fn tabs_on_two_different_parts_each_hold_their_own_part() {
    let square = |x: f64| vec![[x, 10.0], [x + 10.0, 10.0], [x + 10.0, 20.0], [x, 20.0]];
    let rings = [square(5.0), square(30.0)];
    // A tab along the left side of a square, across the cut that is there.
    let tab = |x: f64| -> Vec<Point> { (0..=8).map(|k| [x, 13.0 + 0.5 * k as f64]).collect() };
    let freed_with = |tabs: &[Vec<Point>]| freed((50.0, 30.0), &rings, &[], 1.0, tabs);
    assert_eq!(freed_with(&[]), 2);
    assert_eq!(freed_with(&[tab(5.0)]), 1);
    assert_eq!(freed_with(&[tab(30.0)]), 1);
    assert_eq!(freed_with(&[tab(5.0), tab(30.0)]), 0);
}

#[test]
fn a_line_cut_through_the_stock_says_what_it_closes_round() {
    let slot = |points: Vec<[f64; 2]>| {
        with_line(
            op_project(Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side: Side::On,
                depth: None,
                start_depth: 0.0,
                tabs: false,
                tool_id: Some("t-endmill".into()),
            }),
            points,
            &[5],
        )
    };
    let one = "Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass.";
    // Round a square and on across its first side: the square comes loose.
    let crossing = slot(vec![
        [10.0, 10.0],
        [30.0, 10.0],
        [30.0, 22.0],
        [18.0, 22.0],
        [18.0, 6.0],
    ]);
    let built = build(&crossing, "j", Part::Pocket).unwrap();
    assert!(cuts(&built).iter().any(|q| q[2] <= -built.stock.thickness));
    assert_eq!(tape(&crossing).as_deref(), Some(one));
    // So does the stock on either side of a slot right across it.
    assert_eq!(
        tape(&slot(vec![[-2.0, 15.0], [62.0, 15.0]])).as_deref(),
        Some(one)
    );
    // Left open, the line frees nothing.
    assert_eq!(
        tape(&slot(vec![
            [10.0, 10.0],
            [30.0, 10.0],
            [30.0, 22.0],
            [18.0, 22.0]
        ])),
        None
    );
}

#[test]
fn a_contour_says_what_it_cannot_reach_of_the_outlines() {
    let contour = |side: Side| {
        op_project(Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side,
            depth: Some(3.0),
            start_depth: 0.0,
            tabs: false,
            tool_id: Some("t-endmill".into()),
        })
    };
    // Square corners rounded to the tool are what a contour does: unsaid.
    for side in [Side::Outside, Side::Inside] {
        let built = build(&contour(side), "j", Part::Pocket).unwrap();
        assert_eq!(built.warnings, Vec::<String>::new(), "{side:?}");
        assert!(built.cuttable.is_empty());
    }
    // Outside, a hole the tool cannot enter is left standing, and said.
    let mut p = contour(Side::Outside);
    square_hole(&mut p, 2.0);
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(!cuts(&built)
        .iter()
        .any(|q| distance([q[0], q[1]], [20.0, 15.0]) < 2.0));
    assert_eq!(
        built.warnings,
        ["4 mm² is left on the shapes: \"Ø3.175×22 1F Downcut\" rounds their inside corners to a 1.588 mm radius and cannot enter a hole or a gap narrower than 3.175 mm. What is cut is dashed on the drawing."]
    );
    // What is cut is drawn: the rectangle, without its hole.
    assert_eq!(built.cuttable.len(), 1);
    // One it can enter is cut.
    let mut p = contour(Side::Outside);
    square_hole(&mut p, 8.0);
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(built.warnings, Vec::<String>::new());
    assert!(cuts(&built)
        .iter()
        .any(|q| distance([q[0], q[1]], [20.0, 15.0]) < 3.0));
    // Inside, a neck narrower than the tool between two squares.
    let mut p = contour(Side::Inside);
    p.design.as_mut().unwrap().regions[0].outer = vec![
        [10.0, 10.0],
        [20.0, 10.0],
        [20.0, 14.0],
        [30.0, 14.0],
        [30.0, 10.0],
        [40.0, 10.0],
        [40.0, 20.0],
        [30.0, 20.0],
        [30.0, 16.0],
        [20.0, 16.0],
        [20.0, 20.0],
        [10.0, 20.0],
    ];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(!cuts(&built).iter().any(|q| q[0] > 21.0 && q[0] < 29.0));
    assert_eq!(built.warnings.len(), 1, "{:?}", built.warnings);
    assert!(
        built.warnings[0].contains(" mm² of the shapes is not cut: \"Ø3.175×22 1F Downcut\" rounds inside corners to a 1.588 mm radius and cannot enter anything narrower than 3.175 mm."),
        "{:?}",
        built.warnings
    );
    assert_eq!(built.cuttable.len(), 2);
}

#[test]
fn the_waste_in_a_loose_insert_s_hole_is_said_to_come_loose() {
    let insert = |hole: bool, with_tabs: bool| {
        let mut p = project();
        if hole {
            square_hole(&mut p, 10.0);
        }
        if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
            *tabs = with_tabs;
        }
        build(&p, "j", Part::Plug).unwrap().before
    };
    let waste = "Hold the waste in the inserts' holes down with tape: one piece is cut round without a tab and will come loose on the last pass.";
    // Held by tabs, the inserts need no tape.
    assert!(!insert(false, true).iter().any(|w| w.contains("tape")));
    let before = insert(true, true);
    assert!(before.iter().any(|w| w == waste), "{before:?}");
    assert_eq!(
        before.iter().filter(|w| w.contains("tape")).count(),
        1,
        "{before:?}"
    );
    // Without tabs, the inserts and the waste in the hole both.
    let before = insert(true, false);
    assert!(before.iter().any(|w| w == waste), "{before:?}");
    assert!(
        before
            .iter()
            .any(|w| w.starts_with("Hold the inserts down with tape")),
        "{before:?}"
    );
    assert!(!insert(false, false)
        .iter()
        .any(|w| w.starts_with("Hold the waste")));
}

#[test]
fn what_may_not_be_cut_as_drawn_is_kept_apart_from_what_the_file_does_as_asked() {
    // A rectangle drilled: that it is no circle is to be checked; how
    // deep the drill goes is only worth knowing.
    let mut p = drill_project(Some(4.0), 0.0);
    p.steps[0].region_ids = vec![0];
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.warnings.iter().any(|w| w.contains("not a circle")), "{:?}", built.warnings);
    assert!(built.warnings.iter().all(|w| !w.contains("The depth is")), "{:?}", built.warnings);
    assert!(built.notes.iter().any(|w| w.contains("The depth is measured to")), "{:?}", built.notes);
    assert!(built.notes.iter().all(|w| !w.contains("circle")), "{:?}", built.notes);

    // A chamfer asks for its edge to be cut first: something to do.
    let p = op_project(Task::Chamfer {
        start_depth: 0.0,
        side: Side::Outside,
        width: 1.5,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: Some("t-vbit".into()),
    });
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.before.iter().any(|w| w.starts_with("Run this after the edge has been cut.")), "{:?}", built.before);
    assert!(built.warnings.iter().chain(&built.notes).all(|w| !w.contains("Run this after")));

    // A joined file keeps the two apart too, each said for its step.
    let joined = preview_combined(&p, &["j".to_string()]).unwrap().built;
    assert_eq!(joined.warnings.len(), built.warnings.len());
    assert_eq!(joined.notes.len(), built.notes.len());
    assert!(joined.notes.iter().all(|w| w.contains(": ")));
}
