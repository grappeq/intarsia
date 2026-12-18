use super::*;

#[test]
fn flat_parts_are_cut_to_a_shape_the_tool_can_make_and_say_how_it_differs() {
    let built = build_pocket(&project(), "j").unwrap();
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.contains("cannot follow the drawing exactly")
                && w.contains("1.588 mm radius")),
        "{:?}",
        built.warnings
    );
    let fit = built.flat_fit.unwrap();
    // Five sharp outward corners of the rectangle and four of the L are
    // rounded off; the L's one inward corner is filled in.
    let corner = (1.0 - std::f64::consts::FRAC_PI_4) * 1.5875 * 1.5875;
    assert!(
        (fit.removed_area - 9.0 * corner).abs() < 0.1,
        "removed {}",
        fit.removed_area
    );
    assert!(
        (fit.added_area - corner).abs() < 0.05,
        "added {}",
        fit.added_area
    );
    assert_eq!(built.cuttable.len(), 2);
    // The insert is 0.1 mm smaller than the pocket all round and stands
    // 2 mm proud of a 2 mm deep pocket in a 4 mm board.
    assert!((fit.gap_min - 0.1).abs() < 0.02, "gap min {}", fit.gap_min);
    assert!((fit.gap_max - 0.1).abs() < 0.02, "gap max {}", fit.gap_max);
    assert!(fit.interference_area < 1e-6);
    assert!((fit.proud - 2.0).abs() < 1e-9);
}

#[test]
fn insert_is_cut_out_of_its_own_board_and_fits_the_pocket() {
    let project = project();
    let built = build(&project, "j", Part::Plug).unwrap();
    assert_eq!(built.file_name, "Test-board-01-Flat-inlay-1-insert.cnc");
    // Shapes span X 5..55 and Y 5..35, less 0.05 allowance each side,
    // plus an 8 mm margin all round.
    assert!((built.stock.width - 65.9).abs() < 0.01, "{:?}", built.stock);
    assert!((built.stock.height - 45.9).abs() < 0.01);
    assert_eq!(built.stock.thickness, 4.0);
    assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
    assert!(built.before.iter().any(|w| w.contains("without tabs")));
    assert!(built.before.iter().any(|w| w.contains("spoilboard")));
    // The same fit either way round.
    let pocket = build_pocket(&project, "j").unwrap();
    assert_eq!(built.flat_fit, pocket.flat_fit);

    // Simulated: the inserts stand untouched, the tool went right through
    // around them, and going through is not reported as a problem.
    let preview = preview(&project, "j", Part::Plug).unwrap();
    assert_eq!(preview.problems, []);
    let map = &preview.map;
    let (mut kept, mut through) = (0, 0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let p = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            let inside = built.pocket.iter().any(|r| r.contains(p));
            let edge = built
                .pocket
                .iter()
                .map(|r| r.distance_to_boundary(p))
                .fold(f64::INFINITY, f64::min);
            if inside && edge > map.cell {
                assert_eq!(z, 0.0, "insert cut into at {p:?}");
                kept += 1;
            }
            if !inside && edge > map.cell && edge < 3.175 - map.cell {
                assert!((z + 4.2).abs() < 1e-4, "not cut through at {p:?}: {z}");
                through += 1;
            }
        }
    }
    assert!(kept > 10_000 && through > 1_000);
}

#[test]
fn insert_tabs_and_reasons() {
    let mut p = project();
    if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
        *tabs = true;
    }
    let built = build(&p, "j", Part::Plug).unwrap();
    assert!(
        built
            .notes
            .iter()
            .any(|w| w.contains("tabs 4 mm wide and 1 mm thick")),
        "{:?}",
        built.notes
    );
    // Tabs: level moves 1 mm above the bottom of the board.
    assert!(built.gcode.contains("Z-3.000"));

    let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");
    let mut p = project();
    if let Task::Flat {
        insert_thickness, ..
    } = &mut p.steps[0].task
    {
        *insert_thickness = 1.0;
    }
    assert!(reasons(&p).contains("would sit below the surface"));
    let mut p = project();
    if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
        *insert_margin = 2.0;
    }
    assert!(reasons(&p).contains("board beyond the shapes, 2 mm, is too small"));
    // Rectangle and L are 5 mm apart: fine for a 3.175 mm tool, not for 6.
    let mut p = project();
    p.tools[0].diameter = 6.0;
    if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
        *insert_margin = 10.0;
    }
    assert!(
        reasons(&p).contains("cannot be cut apart"),
        "{}",
        reasons(&p)
    );
}

#[test]
fn two_end_mills_cut_the_same_flat_pocket_as_the_small_one_alone_in_less_time() {
    let mut p = project();
    p.tools.push(big_end_mill());
    let alone = preview(&p, "j", Part::Pocket).unwrap();

    set_clearing(&mut p, &["t-big", "t-endmill"]);
    let both = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(both.problems, vec![]);
    assert_eq!(both.built.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
    assert!(both.built.gcode.contains("M6 T1\n") && both.built.gcode.contains("M6 T2\n"));
    assert!(both.built.warnings.iter().all(|w| !w.contains("not used")));

    // Same pocket: walls where the two tools meet may differ by a cell.
    let (_, differing) = compare(&alone.map, &both.map, 0.05);
    assert!(differing < 0.002, "{differing} of the cells differ");
    // Same fit and the same outline to cut to.
    assert_eq!(alone.built.cuttable, both.built.cuttable);
    assert_eq!(alone.built.flat_fit, both.built.flat_fit);

    // Clearly quicker, and the times per tool add up.
    assert!(
        both.built.stats.minutes < 0.8 * alone.built.stats.minutes,
        "{} against {}",
        both.built.stats.minutes,
        alone.built.stats.minutes
    );
    let per_tool = &both.built.stats.per_tool;
    assert_eq!(per_tool.len(), 2);
    assert_eq!((per_tool[0].number, per_tool[1].number), (1, 2));
    // Each by the id of the tool it is, as a run is logged with.
    assert_eq!((per_tool[0].tool_id.as_str(), per_tool[1].tool_id.as_str()), ("t-big", "t-endmill"));
    assert_eq!(alone.built.stats.per_tool[0].tool_id, "t-endmill");
    let sum: f64 = per_tool.iter().map(|t| t.minutes).sum();
    assert!((sum - both.built.stats.minutes).abs() < 1e-6);
    // The small tool does the lesser share.
    assert!(per_tool[1].cutting_length < alone.built.stats.cutting_length * 0.5);
}

#[test]
fn a_tool_with_nothing_to_do_is_left_out_with_a_reason() {
    // Small before large: the large one finds nothing left.
    let mut p = project();
    p.tools.push(big_end_mill());
    set_clearing(&mut p, &["t-endmill", "t-big"]);
    let built = build_pocket(&p, "j").unwrap();
    assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
    assert!(!built.gcode.contains("M6 T2"));
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.contains("\"Big 6 mm\" finds nothing left")
                && w.contains("Put larger tools first")),
        "{:?}",
        built.warnings
    );

    // A tool wider than every shape: the L is 7 mm wide, the rectangle 20.
    let mut p = project();
    let mut huge = big_end_mill();
    huge.diameter = 25.0;
    p.tools.push(huge);
    set_clearing(&mut p, &["t-big", "t-endmill"]);
    let built = build_pocket(&p, "j").unwrap();
    assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
    assert!(built
        .warnings
        .iter()
        .any(|w| w.contains("too wide to fit anywhere in the pocket")));
}

#[test]
fn the_smallest_end_mill_sets_the_corners_and_cuts_the_insert() {
    let mut p = project();
    p.tools.push(big_end_mill());
    let alone = build(&p, "j", Part::Plug).unwrap();
    // Whatever the order.
    for ids in [["t-big", "t-endmill"], ["t-endmill", "t-big"]] {
        set_clearing(&mut p, &ids);
        let insert = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(insert.stats.tools, ["Ø3.175×22 1F Downcut"]);
        assert_eq!(insert.gcode, alone.gcode);
    }
}

#[test]
fn a_longer_end_mill_cuts_the_inserts_out_where_the_smallest_is_too_short() {
    // Long enough, the small tool does it alone, the way up they go in.
    let mut usual = short_and_long();
    usual.tools[0].flute_length = Some(22.0);
    let usual_pocket = build_pocket(&usual, "j").unwrap();
    let usual = build(&usual, "j", Part::Plug).unwrap();
    assert_eq!(usual.stats.tools, ["Ø3.175×22 1F Downcut"]);
    assert!(usual.origin.is_some() && usual.frame.is_none());

    // Too short: the long one cuts round the end that goes into the
    // pocket, the short one cuts the corners there, and the long one
    // comes back to go through.
    let p = short_and_long();
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);
    let insert = &cut.built;
    assert_eq!(carvera::lint(&insert.gcode), Vec::<String>::new());
    assert_eq!(insert.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
    assert_eq!(insert.stats.tool_changes, 3);
    let loads: Vec<usize> = ["M6 T1\n", "M6 T2\n"]
        .iter()
        .flat_map(|load| insert.gcode.match_indices(load).map(|(at, _)| at))
        .collect();
    assert!(
        loads.len() == 3 && loads[0] < loads[2] && loads[2] < loads[1],
        "{loads:?}"
    );
    // Mirrored, to go in face down.
    assert!(insert.frame.is_some() && insert.origin.is_none());
    assert!(
        insert
            .notes
            .contains(&"The inserts are mirrored: glue them in face down.".to_string())
            && insert.notes.iter().any(|w| w.contains(
                "\"Big 6 mm\" cuts the inserts out. Below the first 2.5 mm it leaves inward corners rounded to 2.25 mm."
            )),
        "{:?}",
        insert.notes
    );
    // Both parts keep the small tool's corners, and their fit.
    let pocket = build_pocket(&p, "j").unwrap();
    assert_eq!(pocket.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
    assert_eq!(pocket.cuttable, usual_pocket.cuttable);
    assert_eq!(insert.cuttable, usual.cuttable);
    assert_eq!(pocket.flat_fit, insert.flat_fit);
    assert_eq!(insert.flat_fit, usual.flat_fit);

    // Simulated: the inserts stand untouched; all round them, the L's
    // inward corner included, the material is gone as deep as the end that
    // goes into the pocket; in that corner it is gone no deeper, as the
    // long tool does not fit there; and elsewhere it is cut through.
    let map = &cut.map;
    let (mut kept, mut fitted, mut through) = (0, 0, 0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let q = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            let inside = insert.pocket.iter().any(|r| r.contains(q));
            let edge = insert
                .pocket
                .iter()
                .map(|r| r.distance_to_boundary(q))
                .fold(f64::INFINITY, f64::min);
            if inside && edge > map.cell {
                assert_eq!(z, 0.0, "insert cut into at {q:?}");
                kept += 1;
            }
            if !inside && edge > map.cell && edge < 1.0 {
                assert!(z < -2.5 + 1e-3, "material left beside the insert at {q:?}: {z}");
                if (z + 2.5).abs() < 1e-3 {
                    fitted += 1;
                }
                if (z + 4.2).abs() < 1e-3 {
                    through += 1;
                }
            }
        }
    }
    assert!(kept > 10_000 && through > 1_000, "{kept} {through}");
    assert!(fitted > 20 && fitted < through / 10, "{fitted} {through}");

    // How far past the pocket's depth that end is cut can be set, and is
    // held to what the short tool reaches.
    let first = |p: &Project| {
        let built = build(p, "j", Part::Plug).unwrap();
        let note = built.notes.iter().find(|w| w.contains("Below the first"));
        let note = note.unwrap();
        let from = note.find("the first ").unwrap() + "the first ".len();
        note[from..note[from..].find(" mm").unwrap() + from].to_string()
    };
    let mut q = p.clone();
    q.setup.insert_fit_extra = 0.0;
    assert_eq!(first(&q), "2");
    q.setup.insert_fit_extra = 0.75;
    assert_eq!(first(&q), "2.75");
    q.setup.insert_fit_extra = 5.0;
    assert_eq!(first(&q), "3");
    // Tabs 1 mm thick keep it out of the last millimetre of the board.
    if let Task::Flat { tabs, .. } = &mut q.steps[0].task {
        *tabs = true;
    }
    q.tools[0].flute_length = Some(3.9);
    assert_eq!(first(&q), "3");
    let tabbed = preview(&q, "j", Part::Plug).unwrap();
    assert_eq!(tabbed.problems, []);
    assert!(
        tabbed
            .built
            .notes
            .iter()
            .any(|w| w.contains("tabs 4 mm wide and 1 mm thick")),
        "{:?}",
        tabbed.built.notes
    );

    // Cutting edges just as long as the cut is deep reach.
    let mut p = short_and_long();
    p.tools[0].flute_length = Some(4.2);
    let exact = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(exact.stats.tools, ["Ø3.175×22 1F Downcut"]);

    // A tool of unknown length is taken to reach, with the usual warning.
    p.tools[0].flute_length = None;
    let unknown = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(unknown.stats.tools, ["Ø3.175×22 1F Downcut"]);
    assert!(unknown.warnings.iter().any(|w| w.contains("is unknown")));

    // No tool that reaches: the insert says so, and the pocket is made.
    let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");
    let mut p = short_and_long();
    p.tools[2].flute_length = Some(4.0);
    assert!(
        reasons(&p).contains("None of the inlay's end mills has cutting edges long enough to cut the inserts out of a 4 mm board: 4.2 mm are needed"),
        "{}",
        reasons(&p)
    );
    assert!(build_pocket(&p, "j").is_ok());
    set_clearing(&mut p, &["t-endmill"]);
    assert!(
        reasons(&p).contains("The cutting edges of \"Ø3.175×22 1F Downcut\" are 3 mm long, too short to cut the inserts out of a 4 mm board: 4.2 mm are needed"),
        "{}",
        reasons(&p)
    );
    // A short tool that does not reach the pocket's floor either.
    let mut p = short_and_long();
    p.tools[0].flute_length = Some(1.5);
    assert!(
        reasons(&p).contains("The pocket is 2 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 1.5 mm long"),
        "{}",
        reasons(&p)
    );
    // Shapes closer together than the long tool is wide.
    let mut p = short_and_long();
    p.tools[2].diameter = 6.0;
    if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
        *insert_margin = 10.0;
    }
    assert!(reasons(&p).contains("closer together than \"Big 6 mm\" is wide"));

    // A plug on a backer is not cut through: nothing changes for it.
    let mut p = backer_project();
    p.tools.push(big_end_mill());
    p.tools[2].diameter = 4.5;
    set_clearing(&mut p, &["t-big", "t-endmill"]);
    let was = build(&p, "j", Part::Plug).unwrap();
    p.tools[0].flute_length = Some(4.0);
    let now = build(&p, "j", Part::Plug).unwrap();
    assert!(was.program.moves == now.program.moves && was.cuttable == now.cuttable);
}

#[test]
fn the_end_mills_between_cut_the_fitted_end_in_their_order() {
    // 4.5 mm reaches through, 3.175 and 2 mm do not: both cut the end
    // that goes into the pocket, the larger first.
    let mut p = short_and_long();
    let mut fine = end_mill();
    fine.id = "t-fine".into();
    fine.name = "Fine 2 mm".into();
    fine.diameter = 2.0;
    fine.shank_diameter = 2.0;
    fine.flute_length = Some(3.0);
    fine.cutting[0].stepover = 0.8;
    p.tools.push(fine);
    set_clearing(&mut p, &["t-big", "t-endmill", "t-fine"]);
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);
    assert_eq!(
        cut.built.stats.tools,
        ["Big 6 mm", "Ø3.175×22 1F Downcut", "Fine 2 mm"]
    );
    let pocket = build_pocket(&p, "j").unwrap();
    assert_eq!(pocket.cuttable, cut.built.cuttable);
    assert_eq!(pocket.flat_fit, cut.built.flat_fit);
    let fit = pocket.flat_fit.unwrap();
    assert!(
        fit.interference_area < 1e-6 && (fit.gap_min - 0.1).abs() < 0.02,
        "{fit:?}"
    );

    // A tool wider than the one that cuts the inserts out has no part.
    let mut wide = big_end_mill();
    wide.id = "t-wide".into();
    wide.name = "Wide 6 mm".into();
    wide.flute_length = Some(3.0);
    p.tools.push(wide);
    set_clearing(&mut p, &["t-wide", "t-big", "t-endmill", "t-fine"]);
    let built = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(
        built.stats.tools,
        ["Big 6 mm", "Ø3.175×22 1F Downcut", "Fine 2 mm"]
    );
}

#[test]
fn mirrored_inserts_come_down_into_their_own_trench_and_say_only_what_is_so() {
    // An end that goes into the pocket nearly as deep as the board: the
    // long tool comes back to its own track, whatever is left to cut.
    for (board, flute) in [(4.0, 3.95), (4.0, 3.9), (4.0, 3.7), (10.0, 9.95)] {
        let mut p = short_and_long();
        p.tools[0].flute_length = Some(flute);
        p.tools[0].diameter = 2.0;
        p.tools[0].cutting[0].stepover = 0.8;
        p.setup.insert_fit_extra = 10.0;
        if let Task::Flat {
            insert_thickness, ..
        } = &mut p.steps[0].task
        {
            *insert_thickness = board;
        }
        for q in &mut p.design.as_mut().unwrap().regions[0].outer {
            if q[0] > 30.0 {
                q[0] = 28.0;
            }
        }
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, [], "board {board}, flute {flute}");
    }

    // Shapes with no inward corner: the short tool has only the walls to
    // take, and is not said to be out of place in the list.
    let mut p = short_and_long();
    p.steps[0].region_ids = vec![0];
    let built = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(built.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
    assert!(
        built.warnings.iter().all(|w| !w.contains("nothing left")),
        "{:?}",
        built.warnings
    );
    // With nothing left for the walls either, it is not loaded at all.
    p.setup.finish_allowance = 0.0;
    let built = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(built.stats.tools, ["Big 6 mm"]);
    assert!(
        built.warnings.iter().all(|w| !w.contains("nothing left")),
        "{:?}",
        built.warnings
    );
    // No finishing allowance, and corners to cut.
    let mut p = short_and_long();
    p.setup.finish_allowance = 0.0;
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);
    assert_eq!(
        cut.built.stats.tools,
        ["Big 6 mm", "Ø3.175×22 1F Downcut"]
    );

    // Shapes a hair further apart than the long tool is wide: the
    // finishing allowance would close the way between them, so it is
    // done without, as it is where one tool cuts them out.
    let mut p = short_and_long();
    p.tools[2].diameter = 4.85;
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);

    // A pocket as deep as the board leaves nothing under the end that
    // goes into it for tabs: no tabs are promised.
    let mut p = short_and_long();
    if let Task::Flat {
        tabs, pocket_depth, ..
    } = &mut p.steps[0].task
    {
        *tabs = true;
        *pocket_depth = 3.0;
    }
    p.tools[0].flute_length = Some(4.1);
    if let Task::Flat { pocket_depth, .. } = &mut p.steps[0].task {
        *pocket_depth = 4.0;
    }
    let built = build(&p, "j", Part::Plug).unwrap();
    assert!(built.warnings.iter().all(|w| !w.contains("tabs")));
    assert!(built.before.iter().any(|w| w.contains("without tabs")));
}

/// The steepest a G-code file goes down while it travels: the most
/// depth gained per mm along a straight cut, of those that go down.
fn steepest_ramp(gcode: &str) -> f64 {
    let (mut at, mut steepest) = ([0.0_f64; 3], 0.0_f64);
    for line in gcode.lines() {
        let word = |c: char| {
            line.split(' ')
                .find_map(|w| w.strip_prefix(c))
                .and_then(|v| v.parse::<f64>().ok())
        };
        let to = [
            word('X').unwrap_or(at[0]),
            word('Y').unwrap_or(at[1]),
            word('Z').unwrap_or(at[2]),
        ];
        let along = distance([at[0], at[1]], [to[0], to[1]]);
        if line.starts_with("G1 ") && to[2] < at[2] && along > 0.05 {
            steepest = steepest.max((at[2] - to[2]) / along);
        }
        if line.starts_with('G') {
            at = to;
        }
    }
    steepest
}

/// A flat inlay with a brass insert in a hardwood stock, the end mill
/// with a row for each.
fn brass_in_hardwood() -> Project {
    let mut p = project();
    let brass = Material::new("brass");
    p.steps[0].material = brass.clone();
    let tool = p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap();
    let mut row = tool.cutting[0].clone();
    row.material = brass;
    tool.cutting.push(row);
    p.ramp_angles = [("brass".to_string(), 2.0), ("hardwood".to_string(), 10.0)].into();
    p
}

#[test]
fn the_pocket_and_the_insert_ramp_at_the_angles_of_their_own_materials() {
    let slope = |degrees: f64| degrees.to_radians().tan();
    let steepest = |p: &Project, part: Part| steepest_ramp(&build(p, "j", part).unwrap().gcode);
    let near = |found: f64, degrees: f64| (found - slope(degrees)).abs() < slope(degrees) * 0.02;
    let p = brass_in_hardwood();
    assert!(p.setup.ramp_by_material);
    // The pocket is in the stock's hardwood, the insert in brass.
    let (pocket, insert) = (steepest(&p, Part::Pocket), steepest(&p, Part::Plug));
    assert!(near(pocket, 10.0), "{} degrees", pocket.atan().to_degrees());
    assert!(near(insert, 2.0), "{} degrees", insert.atan().to_degrees());

    // A material without an angle ramps at the setup's.
    let mut p = brass_in_hardwood();
    p.ramp_angles.remove("brass");
    let insert = steepest(&p, Part::Plug);
    assert!(near(insert, 5.0), "{} degrees", insert.atan().to_degrees());
    assert!(near(steepest(&p, Part::Pocket), 10.0));

    // Not by material: the setup's angle everywhere, the map passed over.
    let mut p = brass_in_hardwood();
    p.setup.ramp_by_material = false;
    p.setup.ramp_angle = 4.0;
    for part in [Part::Pocket, Part::Plug] {
        let found = steepest(&p, part);
        assert!(near(found, 4.0), "{part:?}: {} degrees", found.atan().to_degrees());
    }
    // A step's own setup is the one that says.
    let mut p = brass_in_hardwood();
    p.steps[0].setup = Some(Setup {
        ramp_by_material: false,
        ramp_angle: 3.0,
        ..Setup::default()
    });
    assert!(near(steepest(&p, Part::Plug), 3.0));
    assert!(near(steepest(&p, Part::Pocket), 3.0));
}

/// A facing that trims a glued-in plug ramps at the plug's angle, as it
/// cuts with the plug's rows.
#[test]
fn a_facing_over_a_plug_ramps_at_the_plugs_angle() {
    let p = brass_in_hardwood();
    let facing = |above: f64| Step {
        id: "f".into(),
        name: "Facing".into(),
        material: Material::HARDWOOD,
        region_ids: vec![0],
        setup: None,
        color: None,
        cut_out_tool_id: None,
        row_profiles: Default::default(),
        cut_overrides: Default::default(),
        suppressed: false,
        task: Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            above,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        },
        from_model: None,
    };
    let mut trims = p.clone();
    trims.steps.push(facing(1.0));
    assert_eq!(trims.cut_material(&trims.steps[1], false).key(), "brass");
    let mut plain = p.clone();
    plain.steps.push(facing(0.0));
    assert_eq!(plain.cut_material(&plain.steps[1], false).key(), "hardwood");
    let ramps = |p: &Project| {
        let built = build(p, "f", Part::Pocket).unwrap();
        steepest_ramp(&built.gcode).atan().to_degrees()
    };
    let (trimmed, faced) = (ramps(&trims), ramps(&plain));
    assert!((trimmed - 2.0).abs() < 0.05, "{trimmed} degrees");
    assert!((faced - 10.0).abs() < 0.2, "{faced} degrees");
}

#[test]
fn a_flat_insert_can_be_one_mirrored_plug_on_a_backer() {
    let p = backer_project();
    let plug = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(plug.problems, vec![]);
    let stock = plug.built.stock;
    // Shapes span x 5..55 and y 5..35 less half the allowance, plus 8 mm all round.
    assert!(
        (stock.width - 65.9).abs() < 0.01 && (stock.height - 45.9).abs() < 0.01,
        "{stock:?}"
    );
    assert_eq!(stock.through, 0.0);
    assert_eq!(stock.thickness, 4.0);
    assert!(plug
        .built
        .notes
        .iter()
        .any(|w| w.contains("glue it in face down")));

    // Pocket 2 mm deep plus the 1.5 mm saw gap.
    let floor = -3.5;
    let map = &plug.map;
    let at = |x: f64, y: f64| map.at((x / map.cell) as usize, (y / map.cell) as usize) as f64;
    // Mirrored: the 30 x 20 rectangle drawn on the left stands on the right.
    assert_eq!(at(65.9 - 8.0 - 15.0, 8.0 + 10.0), 0.0);
    // The L drawn on the right stands on the left; its notch is floor.
    assert_eq!(at(19.0, 33.0), 0.0);
    assert_eq!(at(11.0, 11.0), 0.0);
    // Its notch, between the shapes, round them, and the blank's very corners.
    for (x, y) in [
        (11.0, 33.0),
        (25.5, 20.0),
        (32.9, 4.0),
        (0.3, 0.3),
        (65.6, 45.6),
    ] {
        assert!(
            (at(x, y) - floor).abs() < 0.01,
            "({x}, {y}) is at {}",
            at(x, y)
        );
    }
    // Standing material is the insert, exactly: the same area as the loose inserts.
    let standing = map.z.iter().filter(|z| **z > -0.01).count() as f64 * map.cell * map.cell;
    let loose = build(&project(), "j", Part::Plug).unwrap();
    let wanted: f64 = loose.pocket.iter().map(|r| r.area()).sum();
    assert!(
        (standing - wanted).abs() < 0.01 * wanted,
        "{standing} against {wanted}"
    );
    assert_eq!(
        plug.built.flat_fit.unwrap().gap_min,
        loose.flat_fit.unwrap().gap_min
    );
}

#[test]
fn a_backer_plug_can_be_cut_out_with_and_without_tabs() {
    let mut p = backer_project();
    let plain = build(&p, "j", Part::Plug).unwrap();
    for tabs in [true, false] {
        set_cut_out(&mut p, true, tabs);
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, vec![], "tabs: {tabs}");
        assert!((cut.built.stock.width - plain.stock.width - GROWN).abs() < 1e-9);
        assert_eq!(cut.built.stock.through, Setup::default().through_cut);
        assert_eq!(cut.built.stats.tool_changes, 2);
        assert_eq!(
            cut.built
                .notes
                .iter()
                .any(|w| w.contains("tabs 4 mm wide")),
            tabs
        );
        assert!(cut
            .built
            .warnings
            .iter()
            .all(|w| !w.contains("beyond the edges")));
        // One piece: the inserts inside it still stand at full height.
        let [x0, y0, ..] = cut.built.piece.unwrap();
        let map = &cut.map;
        let at = |x: f64, y: f64| map.at((x / map.cell) as usize, (y / map.cell) as usize);
        assert_eq!(at(x0 + 19.0, y0 + 33.0), 0.0);
        assert!(at(x0 + 11.0, y0 + 33.0) < -3.4);
    }
}

#[test]
fn the_waste_round_a_cut_out_plug_is_cut_once_and_the_cut_starts_on_its_floor() {
    // A 2 mm end mill follows the 3.175 mm one, finishes the walls and
    // cuts the plug out.
    let mut p = backer_project();
    let mut small = end_mill();
    small.id = "t-small".into();
    small.name = "2 mm end mill".into();
    small.diameter = 2.0;
    p.tools.push(small);
    if let Task::Flat {
        clearing_tool_ids, ..
    } = &mut p.steps[0].task
    {
        clearing_tool_ids.push("t-small".into());
    }
    p.steps[0].cut_out_tool_id = Some("t-small".into());
    set_cut_out(&mut p, true, true);
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, vec![]);

    // Pocket 2 mm deep plus the 1.5 mm saw gap, in a 4 mm board.
    let floor = -3.5;
    let [x0, y0, x1, y1] = cut.built.piece.unwrap();
    let run = crate::gcode::interpret(&cut.built.gcode).unwrap();
    let small_tool = *run.tool_changes.last().unwrap();
    let outside = |q: [f64; 3]| {
        q[0] < x0 - 0.01 || q[0] > x1 + 0.01 || q[1] < y0 - 0.01 || q[1] > y1 + 0.01
    };
    // Beyond the blank's edge the small tool only cuts the plug out, and
    // that from the floor down: it neither goes after what the larger
    // tool left in the corners of the waste nor finishes its edge.
    let mut cut_out = 0.0;
    for s in run
        .segments
        .iter()
        .filter(|s| s.tool == small_tool && !s.rapid)
    {
        if outside(s.from) && outside(s.to) {
            // It comes down to the floor through air, and cuts below it.
            assert!(
                s.to[2] <= floor + 1e-6,
                "line {}: cuts in the waste at {:?}",
                s.line,
                s.to
            );
            cut_out += s.length();
        }
    }
    // Twice round for the 0.7 mm that is left, and the way down: not
    // once for every stepdown of the 4.2 mm from the top.
    let round = 2.0 * ((x1 - x0) + (y1 - y0));
    assert!(
        cut_out > round * 1.8 && cut_out < round * 2.6,
        "{cut_out} of {round}"
    );
    // The shapes still stand, and the floor is cut out to the blank's corners.
    let map = &cut.map;
    let at = |x: f64, y: f64| map.at((x / map.cell) as usize, (y / map.cell) as usize) as f64;
    assert_eq!(at(x0 + 19.0, y0 + 33.0), 0.0);
    assert!((at(x0 + 11.0, y0 + 33.0) - floor).abs() < 0.01);
    assert!((at(x0 + 0.3, y0 + 0.3) - floor).abs() < 0.01);

    // The tabs are as thick as the backer, and that is said.
    assert!(
        cut.built
            .notes
            .iter()
            .any(|w| w.contains("tabs 4 mm wide and 0.5 mm thick")),
        "{:?}",
        cut.built.notes
    );
    assert!(
        cut.built
            .before
            .iter()
            .any(|w| w.contains("tabs are 0.5 mm thick, not 1 mm")),
        "{:?}",
        cut.built.before
    );
}

#[test]
fn a_backer_plug_says_when_material_would_be_left_between_shapes() {
    // Rectangle and L are 5 mm apart: no room for a 6 mm tool.
    let mut p = backer_project();
    p.tools[0].diameter = 6.0;
    if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
        *insert_margin = 10.0;
    }
    let reasons = build(&p, "j", Part::Plug).unwrap_err().join(" | ");
    assert!(reasons.contains("material between their inserts"), "{reasons}");

    // A board too thin to leave a backer.
    let mut p = backer_project();
    if let Task::Flat {
        insert_thickness, ..
    } = &mut p.steps[0].task
    {
        *insert_thickness = 3.0;
    }
    let reasons = build(&p, "j", Part::Plug).unwrap_err().join(" | ");
    assert!(reasons.contains("leaves no backer"), "{reasons}");
}

#[test]
fn a_flat_inlay_can_be_cut_into_a_lower_surface() {
    for backer in [false, true] {
        let at = |start: f64| {
            let mut p = if backer { backer_project() } else { project() };
            p.base.thickness = 12.0;
            set_inlay_start(&mut p, start);
            p
        };
        let pocket = |p: &Project| build(p, "j", Part::Pocket).unwrap();
        let (low0, high0) = cut_range(&pocket(&at(0.0)));
        let (low, high) = cut_range(&pocket(&at(2.0)));
        assert!((low - (low0 - 2.0)).abs() < 1e-9, "{backer}: {low0} {low}");
        assert!(
            (high - (high0 - 2.0)).abs() < 1e-9,
            "{backer}: {high0} {high}"
        );
        let preview = preview(&at(2.0), "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{backer}");
        // The floor of the pocket is 2 mm lower than at the surface.
        let floor = preview.map.z.iter().copied().fold(f32::INFINITY, f32::min);
        assert!((floor + 4.0).abs() < 1e-3, "{backer}: {floor}");
    }
}

#[test]
fn a_flat_inlay_from_a_start_depth_comes_down_fast_only_where_the_drawing_is() {
    // An L with arms 5 mm wide, cleared by a 6 mm end mill and then a
    // 3.175 mm one, whose radius rounds the inside corner: the pocket
    // reaches past the drawing there, and the 6 mm one goes into it.
    let drawing = vec![
        [25.0, 5.0],
        [45.0, 5.0],
        [45.0, 10.0],
        [30.0, 10.0],
        [30.0, 35.0],
        [25.0, 35.0],
    ];
    let at = |start: f64| {
        let mut p = project();
        p.base.thickness = 12.0;
        let mut wide = end_mill();
        wide.id = "t-wide".into();
        wide.name = "6 mm".into();
        wide.diameter = 6.0;
        p.tools.push(wide);
        p.design.as_mut().unwrap().regions = vec![DesignRegion {
            open: false,
            id: 1,
            color: None,
            layer: 0,
            outer: drawing.clone(),
            holes: vec![],
            feature: None,
        }];
        p.steps[0].region_ids = vec![1];
        if let Task::Flat {
            clearing_tool_ids, ..
        } = &mut p.steps[0].task
        {
            *clearing_tool_ids = vec!["t-wide".into(), "t-endmill".into()];
        }
        set_inlay_start(&mut p, start);
        p
    };
    assert_eq!(preview(&at(0.0), "j", Part::Pocket).unwrap().problems, []);
    // Its file alone is simulated with the material above gone over the
    // pocket it cuts, rounded corners and all.
    let lowered = preview(&at(2.5), "j", Part::Pocket).unwrap();
    assert_eq!(lowered.problems, []);
    // Were the material above gone over the drawing only, as an earlier
    // pocket with sharp inside corners leaves it, no rapid goes into
    // what stands.
    let mut built = lowered.built.clone();
    built.gone = Some(Gone::over(
        &offset(&[Region::new(drawing.clone())], 0.2),
        2.5,
    ));
    assert_eq!(simulated(built).problems, []);
    // Where the drawing is, the tools still come down fast to 1 mm above
    // the start.
    // Every such rapid comes down over the drawing itself, never into
    // the rounded corner beyond it, and there is one.
    let region = Region::new(drawing.clone());
    let fast: Vec<_> = lowered
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| s.rapid && s.to[2] < s.from[2] && (s.to[2] + 1.5).abs() < 1e-9)
        .collect();
    assert!(!fast.is_empty());
    for s in fast {
        assert!(
            region.contains([s.to[0], s.to[1]]),
            "rapid down to {:?} is off the drawing",
            s.to
        );
    }
}

/// A flat inlay whose end mill steps down by no number above 0 is refused
/// in words, for its pocket, its loose insert and its insert on a backer,
/// and so is the end mill chosen only to cut the insert out of its board.
#[test]
fn a_flat_inlay_refuses_a_stepdown_that_is_not_above_0() {
    for p in [project(), backer_project()] {
        for part in [Part::Pocket, Part::Plug] {
            assert!(build(&p, "j", part).is_ok(), "{part:?}");
            refuses_bad_stepdowns(&p, "j", part, "t-endmill");
        }
    }
    let mut cut_out = backer_project();
    let mut wide = big_end_mill();
    wide.flute_length = Some(20.0);
    cut_out.tools.push(wide);
    cut_out.steps[0].cut_out_tool_id = Some("t-big".into());
    set_cut_out(&mut cut_out, true, true);
    assert!(build(&cut_out, "j", Part::Plug).is_ok());
    refuses_bad_stepdowns(&cut_out, "j", Part::Plug, "t-big");
}
