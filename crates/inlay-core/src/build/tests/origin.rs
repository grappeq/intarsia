use super::*;

/// The point of a board every file is measured from, top right with Z0
/// on the bed under the stock.
fn top_right_on_the_bed(mut p: Project) -> Project {
    p.base.origin = WorkOrigin {
        x: OriginX::Right,
        y: OriginY::Top,
        z: OriginZ::Bed,
    };
    p
}

/// The words of a motion line, by letter.
fn motion_words(line: &str) -> Vec<(char, f64)> {
    line.split(' ')
        .skip(1)
        .map(|w| (w.chars().next().unwrap(), w[1..].parse().unwrap()))
        .collect()
}

/// `moved` is the file of `usual` measured from `by` on its board: every
/// line the same but for X, Y and Z, which are less `by`; and read back,
/// simulated and checked, it comes to the same as `usual`.
fn assert_measured_from(usual: &Preview, moved: &Preview, by: [f64; 3]) {
    let (a, b) = (&usual.built, &moved.built);
    assert!(by != [0.0; 3]);
    assert_eq!(a.gcode.lines().count(), b.gcode.lines().count());
    assert_eq!(carvera::lint(&b.gcode), Vec::<String>::new());
    let mut moves = 0;
    for (x, y) in a.gcode.lines().zip(b.gcode.lines()) {
        // The header says where the file's zero is, which differs.
        if x.starts_with("(Z0 = ") {
            assert!(y.starts_with("(Z0 = "));
            continue;
        }
        if !["G0 ", "G1 ", "G2 ", "G3 "].iter().any(|g| x.starts_with(g)) {
            assert_eq!(x, y);
            continue;
        }
        moves += 1;
        assert_eq!(x.split(' ').next(), y.split(' ').next());
        let (wx, wy) = (motion_words(x), motion_words(y));
        assert_eq!(
            wx.iter().map(|w| w.0).collect::<String>(),
            wy.iter().map(|w| w.0).collect::<String>(),
            "{x} / {y}"
        );
        for ((letter, v), (_, w)) in wx.iter().zip(&wy) {
            let shift = match letter {
                'X' => by[0],
                'Y' => by[1],
                'Z' => by[2],
                _ => 0.0,
            };
            assert!((v - shift - w).abs() < 1e-9, "{x} / {y}");
        }
    }
    assert!(moves >= 3, "{moves} moves");

    // Read back, the moves are exactly where they were.
    assert_eq!(a.interpreted, b.interpreted);
    assert_eq!(a.stock, b.stock);
    assert_eq!(a.stats, b.stats);
    assert_eq!(a.warnings, b.warnings);
    assert_eq!(a.notes, b.notes);
    assert_eq!(a.pocket, b.pocket);
    assert_eq!(a.shapes, b.shapes);
    // The program is the same but for what its header says of the origin.
    assert_eq!(
        Program { origin: None, ..a.program.clone() },
        Program { origin: None, ..b.program.clone() }
    );

    // Simulated, the board comes out the same, with the same problems.
    assert_eq!(usual.problems, moved.problems);
    assert_eq!(usual.map, moved.map);
}

/// The board's sizes are worked out in floating point: the origin is
/// the micrometre nearest.
fn assert_near(by: [f64; 3], board: [f64; 3]) {
    for k in 0..3 {
        assert!((by[k] - board[k]).abs() <= 5e-4, "{by:?} {board:?}");
    }
}

/// Both previews of a step's part, with the origin at the corner and
/// moved, and where the moved one lies on the part's board.
fn both_ways(p: &Project, step: &str, part: Part, origin: WorkOrigin) -> (Preview, Preview, [f64; 3]) {
    let usual = preview(p, step, part).unwrap();
    let mut q = p.clone();
    q.base.origin = origin;
    let moved = preview(&q, step, part).unwrap();
    let s = usual.built.stock;
    (usual, moved, origin.offset(s.width, s.height, s.thickness))
}

#[test]
fn a_moved_origin_moves_the_stocks_file_and_nothing_it_cuts() {
    let p = project();
    let origin = top_right_on_the_bed(project()).base.origin;
    let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, origin);
    // The page is 60 × 40 mm, the stock 18 mm thick.
    assert_eq!(by, [60.0, 40.0, -18.0]);
    assert_measured_from(&usual, &moved, by);
    // The first cut down: Z counts from the bed, 18 mm below the top.
    let first = |b: &Built| {
        b.gcode
            .lines()
            .find(|l| l.starts_with("G0 X"))
            .unwrap()
            .to_string()
    };
    let (x0, x1) = (motion_words(&first(&usual.built)), motion_words(&first(&moved.built)));
    assert!((x0[0].1 - 60.0 - x1[0].1).abs() < 1e-9 && x1[0].1 < 0.0);
    assert!((x0[1].1 - 40.0 - x1[1].1).abs() < 1e-9 && x1[1].1 < 0.0);
    // The travel height is above the bed by the board's thickness and more.
    let travel = |b: &Built| {
        b.gcode
            .lines()
            .filter(|l| l.starts_with("G0 Z"))
            .map(|l| motion_words(l)[0].1)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    assert_eq!(travel(&moved.built), travel(&usual.built) + 18.0);
    assert!(travel(&usual.built) > 0.0);

    // The middle of the board, Z0 still on its top face.
    let middle = WorkOrigin {
        x: OriginX::Middle,
        y: OriginY::Middle,
        z: OriginZ::Top,
    };
    let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, middle);
    assert_eq!(by, [30.0, 20.0, 0.0]);
    assert_measured_from(&usual, &moved, by);
    assert_eq!(usual.built.before, moved.built.before);
    // One edge only.
    let left_top = WorkOrigin {
        y: OriginY::Top,
        ..WorkOrigin::default()
    };
    let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, left_top);
    assert_eq!(by, [0.0, 40.0, 0.0]);
    assert_measured_from(&usual, &moved, by);
}

/// At the corner and on the top face, the file is what it always was.
#[test]
fn the_usual_origin_writes_the_file_as_it_was() {
    let p = project();
    let built = build_pocket(&p, "j").unwrap();
    let again = gcode::interpret(&built.gcode).unwrap();
    assert_eq!(again, built.interpreted);
    let mut q = project();
    q.base.origin = WorkOrigin::default();
    assert_eq!(build_pocket(&q, "j").unwrap(), built);
    assert!(!built.before.iter().any(|b| b.contains("Z0")));
}

/// A plug or insert board takes the same point, of its own board: its
/// own size and thickness.
#[test]
fn a_moved_origin_is_the_same_point_of_a_plugs_own_board() {
    let origin = top_right_on_the_bed(project()).base.origin;

    // Loose inserts, on a 4 mm board of their own.
    let p = project();
    let (usual, moved, by) = both_ways(&p, "j", Part::Plug, origin);
    let s = usual.built.stock;
    assert_eq!(s.thickness, 4.0);
    assert!(s.width != 60.0 && s.height != 40.0);
    assert_near(by, [s.width, s.height, -4.0]);
    assert_measured_from(&usual, &moved, by);
    let extra: Vec<String> = moved
        .built
        .before
        .iter()
        .filter(|b| !usual.built.before.contains(b))
        .cloned()
        .collect();
    assert_eq!(
        extra,
        [
            "Check that the board is 4 mm thick, as Z0 is on the bed under it and every depth counts on that thickness."
                .to_string(),
            origin_probe_before(&top_right_on_the_bed(project()), true).unwrap(),
            format!(
                "Cut the board to exactly {} × {} mm, as the work origin is its top right corner.",
                num((s.width * 100.0).round() / 100.0),
                num((s.height * 100.0).round() / 100.0)
            ),
        ]
    );

    // A flat plug on a backer.
    let mut backer = project();
    if let Task::Flat { insert_style, .. } = &mut backer.steps[0].task {
        *insert_style = InsertStyle::Backer;
    }
    let (usual, moved, by) = both_ways(&backer, "j", Part::Plug, origin);
    let s = usual.built.stock;
    assert_near(by, [s.width, s.height, -4.0]);
    assert_measured_from(&usual, &moved, by);

    // A V-carved plug, on an 8 mm blank; and cut out of a larger board.
    let mut vcarve = vcarve_project(true);
    let (usual, moved, by) = both_ways(&vcarve, "j", Part::Plug, origin);
    let s = usual.built.stock;
    assert_near(by, [s.width, s.height, -8.0]);
    assert_measured_from(&usual, &moved, by);
    if let Task::Vcarve { cut_out, .. } = &mut vcarve.steps[0].task {
        *cut_out = true;
    }
    let (usual, moved, by) = both_ways(&vcarve, "j", Part::Plug, origin);
    let s = usual.built.stock;
    assert!(usual.built.piece.is_some());
    assert_near(by, [s.width, s.height, -8.0]);
    assert_measured_from(&usual, &moved, by);
}

/// A V-carve inlay fits the same, wherever its files are measured from.
#[test]
fn a_moved_origin_leaves_a_fit_as_it_was() {
    let usual = check_fit(&vcarve_project(true), "j").unwrap();
    let moved = check_fit(&top_right_on_the_bed(vcarve_project(true)), "j").unwrap();
    assert_eq!(usual.fit, moved.fit);
    assert_eq!(usual.pocket.problems, moved.pocket.problems);
    assert_eq!(usual.plug.problems, moved.plug.problems);
}

/// With Z0 on the bed, the file says first to check the board's
/// thickness: the stock's, in a file of several steps once.
#[test]
fn z0_on_the_bed_asks_for_the_stocks_thickness_once() {
    let item = "Check that the stock is 6 mm thick, as Z0 is on the bed under it and every depth counts on that thickness.";
    let p = top_right_on_the_bed(three_ops());
    for id in ["j", "c", "v"] {
        let built = build_pocket(&p, id).unwrap();
        assert_eq!(built.before.iter().filter(|b| *b == item).count(), 1, "{id}");
    }
    let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
    let joined = build_combined(&p, &ids).unwrap();
    assert_eq!(joined.before.iter().filter(|b| b.contains("Z0")).count(), 2);
    assert!(joined.before.contains(&item.to_string()));
    let usual = build_combined(&three_ops(), &ids).unwrap();
    assert!(!usual.before.iter().any(|b| b.contains("Z0")));
    assert_eq!(usual.before.len() + 2, joined.before.len());
}

/// A list of steps cuts the stock the same, and finds the same, wherever
/// its files are measured from; a contour right through the stock too.
#[test]
fn a_moved_origin_leaves_the_list_as_it_was() {
    let usual = crate::timeline::timeline(&three_ops()).unwrap();
    let moved = crate::timeline::timeline(&top_right_on_the_bed(three_ops())).unwrap();
    assert_eq!(usual.snapshots.len(), moved.snapshots.len());
    assert_eq!(usual.snapshots, moved.snapshots);
    for (a, b) in usual.steps.iter().zip(&moved.steps) {
        assert_eq!(a.problems, b.problems);
        assert_eq!(a.warnings, b.warnings);
        assert_eq!(a.errors, b.errors);
    }
    assert_eq!(usual.files.len(), moved.files.len());
    for (a, b) in usual.files.iter().zip(&moved.files) {
        assert_eq!(a.problems, b.problems);
        assert_eq!(a.errors, b.errors);
        let (a, b) = (a.built.as_ref().unwrap(), b.built.as_ref().unwrap());
        assert_ne!(a.gcode, b.gcode);
        assert_eq!(a.warnings, b.warnings);
    }

    let p = three_ops();
    let origin = top_right_on_the_bed(three_ops()).base.origin;
    let (usual, moved, by) = both_ways(&p, "c", Part::Pocket, origin);
    assert!(usual.built.stock.through > 0.0);
    assert_eq!(by, [60.0, 40.0, -6.0]);
    assert_measured_from(&usual, &moved, by);
    // Cut through the board, it goes below the bed's zero by the cut past its bottom.
    let lowest = moved
        .built
        .gcode
        .lines()
        .filter(|l| l.starts_with('G') && l.contains(" Z"))
        .flat_map(motion_words)
        .filter(|w| w.0 == 'Z')
        .map(|w| w.1)
        .fold(f64::INFINITY, f64::min);
    assert!((lowest + usual.built.stock.through).abs() < 1e-6, "{lowest}");
}

/// A file measured from another point reads back as it was meant.
#[test]
fn a_file_measured_from_another_point_reads_back_on_the_board() {
    let text = "G90 G94\nG17\nG21\nM6 T1\nS10000 M3\nG54\nG0 X-50.000 Y-30.000\nG0 Z23.000\nG1 Z16.000 F100\nG2 X-40.000 Y-30.000 I5.000 J0.000 F200\nG0 Z23.000\nM5\nG28\nM30\n";
    let usual = gcode::interpret(text).unwrap();
    let moved = gcode::interpret_at(text, [60.0, 40.0, -18.0]).unwrap();
    assert_eq!(usual.segments.len(), moved.segments.len());
    // The first cut goes down to 2 mm below the top face, 10 mm from the corner.
    assert_eq!(moved.segments[1].to, [10.0, 10.0, -2.0]);
    // The rapid up after a tool change is from the height it parks at.
    assert_eq!(moved.segments[0].from, [10.0, 10.0, gcode::TOOL_CHANGE_Z]);
    assert_eq!(moved.segments.last().unwrap().to, [20.0, 10.0, 5.0]);
    // The arc keeps its centre, 5 mm along from its start.
    for s in &moved.segments[2..moved.segments.len() - 1] {
        let r = (s.to[0] - 15.0).hypot(s.to[1] - 10.0);
        assert!((r - 5.0).abs() < 1e-6);
    }
}

/// A plug blank, or the board a plug is cut out of, is given as a size
/// to use at least or to trim to: with the origin away from the
/// bottom-left corner, the file asks for that size exactly, once.
#[test]
fn a_moved_origin_asks_for_a_plug_board_of_exactly_its_size() {
    let at = |p: &Project, x, y, z| {
        let mut q = p.clone();
        q.base.origin = WorkOrigin { x, y, z };
        build(&q, "j", Part::Plug).unwrap()
    };
    let exact = |b: &Built| -> Vec<String> {
        b.before.iter().filter(|w| w.starts_with("Cut the board to exactly")).cloned().collect()
    };
    let size = |b: &Built| {
        let r = |v: f64| num((v * 100.0).round() / 100.0);
        format!("{} × {} mm", r(b.stock.width), r(b.stock.height))
    };

    // A V-carved plug's blank.
    let mut vcarve = vcarve_project(true);
    let b = at(&vcarve, OriginX::Right, OriginY::Top, OriginZ::Bed);
    assert_eq!(
        exact(&b),
        [format!("Cut the board to exactly {}, as the work origin is its top right corner.", size(&b))]
    );
    assert!(b.before.iter().any(|w| w.contains("use a blank of")));
    let b = at(&vcarve, OriginX::Middle, OriginY::Middle, OriginZ::Top);
    assert_eq!(exact(&b), [format!("Cut the board to exactly {}, as the work origin is its centre.", size(&b))]);
    let b = at(&vcarve, OriginX::Left, OriginY::Middle, OriginZ::Top);
    assert_eq!(
        exact(&b),
        [format!("Cut the board to exactly {}, as the work origin is the middle of its left edge.", size(&b))]
    );
    let b = at(&vcarve, OriginX::Middle, OriginY::Top, OriginZ::Top);
    assert_eq!(
        exact(&b),
        [format!("Cut the board to exactly {}, as the work origin is the middle of its top edge.", size(&b))]
    );
    let b = at(&vcarve, OriginX::Right, OriginY::Bottom, OriginZ::Top);
    assert_eq!(
        exact(&b),
        [format!("Cut the board to exactly {}, as the work origin is its bottom right corner.", size(&b))]
    );
    // At the bottom-left corner the board may be larger: nothing new, Z0 on the bed or not.
    assert!(exact(&at(&vcarve, OriginX::Left, OriginY::Bottom, OriginZ::Bed)).is_empty());
    assert!(exact(&build(&vcarve, "j", Part::Plug).unwrap()).is_empty());

    // Cut out of a larger board: that board's size, said once.
    if let Task::Vcarve { cut_out, .. } = &mut vcarve.steps[0].task {
        *cut_out = true;
    }
    let b = at(&vcarve, OriginX::Right, OriginY::Top, OriginZ::Top);
    assert!(b.before.iter().any(|w| w.contains("Use a board of at least")));
    assert_eq!(
        exact(&b),
        [format!("Cut the board to exactly {}, as the work origin is its top right corner.", size(&b))]
    );

    // Loose inserts' board.
    let loose = project();
    let b = at(&loose, OriginX::Right, OriginY::Middle, OriginZ::Top);
    assert_eq!(
        exact(&b),
        [format!("Cut the board to exactly {}, as the work origin is the middle of its right edge.", size(&b))]
    );
    assert!(exact(&at(&loose, OriginX::Left, OriginY::Bottom, OriginZ::Bed)).is_empty());
    assert!(exact(&build(&loose, "j", Part::Plug).unwrap()).is_empty());

    // A flat plug on a backer.
    let mut backer = project();
    if let Task::Flat { insert_style, .. } = &mut backer.steps[0].task {
        *insert_style = InsertStyle::Backer;
    }
    let b = at(&backer, OriginX::Middle, OriginY::Middle, OriginZ::Bed);
    assert_eq!(exact(&b), [format!("Cut the board to exactly {}, as the work origin is its centre.", size(&b))]);

    // The stock, and a file of several of its steps, are the size the project says.
    let p = top_right_on_the_bed(three_ops());
    assert!(exact(&build_pocket(&p, "j").unwrap()).is_empty());
    let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
    assert!(exact(&build_combined(&p, &ids).unwrap()).is_empty());
    assert!(exact(&build_pocket(&top_right_on_the_bed(project()), "j").unwrap()).is_empty());
}

/// A file of several parts says each thing that is for the whole file once.
#[test]
fn what_is_said_for_the_whole_file_is_said_once() {
    let mut p = top_right_on_the_bed(three_ops());
    p.base.origin.y = OriginY::Middle;
    let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
    let joined = build_combined(&p, &ids).unwrap();
    let thickness = origin_before(&p, 6.0, false).unwrap();
    assert_eq!(joined.before.iter().filter(|w| **w == thickness).count(), 1);
    assert!(!joined.before.iter().any(|w| w.contains(&thickness) && *w != thickness));
    assert_eq!(
        exact_board_before(&p, 60.0, 40.0, false).unwrap(),
        "Cut the stock to exactly 60 × 40 mm, as the work origin is the middle of its right edge."
    );
}

/// Every file says in its header where its Z0 and X0 Y0 are, and a Z0 on
/// the bed is said once among what to do before a run, since the Carvera's Z probe sets Z0 on the
/// board's top. If this fails, a file is run from a Z0 nobody told of, or
/// the note is lost, repeated for each part, or given for Z0 on top.
#[test]
fn the_header_says_where_the_origin_is_and_z0_on_the_bed_is_said_before_a_run() {
    let probe = |w: &String| w.contains("automatic Z probe off");
    let header = |b: &Built| {
        b.gcode
            .lines()
            .find(|l| l.starts_with("(Z0 = "))
            .map(str::to_string)
    };
    let mut p = project();
    let b = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(
        header(&b).as_deref(),
        Some("(Z0 = top of the stock, X0 Y0 = left bottom corner of the stock)")
    );
    assert!(!b.before.iter().any(probe), "{:?}", b.before);

    for (x, y, said) in [
        (OriginX::Right, OriginY::Top, "right top corner"),
        (OriginX::Middle, OriginY::Middle, "centre"),
        (OriginX::Middle, OriginY::Bottom, "middle of the bottom edge"),
        (OriginX::Left, OriginY::Middle, "middle of the left edge"),
        (OriginX::Middle, OriginY::Top, "middle of the top edge"),
        (OriginX::Right, OriginY::Middle, "middle of the right edge"),
        (OriginX::Left, OriginY::Top, "left top corner"),
        (OriginX::Right, OriginY::Bottom, "right bottom corner"),
    ] {
        p.base.origin = WorkOrigin { x, y, z: OriginZ::Bed };
        let b = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(
            header(&b).unwrap(),
            format!("(Z0 = bed under the stock, X0 Y0 = {said} of the stock)")
        );
        assert_eq!(b.before.iter().filter(|w| probe(w)).count(), 1);
        assert!(!b.warnings.iter().any(probe));
        // The thickness is still asked to be checked.
        assert!(b.before.iter().any(|w| w.contains("mm thick")));
        // The header holds nothing a comment may not.
        assert_eq!(crate::post::carvera::lint(&b.gcode), Vec::<String>::new());
    }

    // A file of several parts says it once.
    let mut p = top_right_on_the_bed(three_ops());
    let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
    let joined = build_combined(&p, &ids).unwrap();
    assert_eq!(joined.before.iter().filter(|w| probe(w)).count(), 1);
    assert!(!joined.warnings.iter().any(probe));
    assert_eq!(joined.gcode.matches("(Z0 = bed").count(), 1);
    p.base.origin.z = OriginZ::Top;
    let joined = build_combined(&p, &ids).unwrap();
    assert!(!joined.before.iter().any(probe));
    assert_eq!(joined.gcode.matches("(Z0 = top").count(), 1);
}

/// A plug's or insert's file is cut from a board of its own, and its
/// header says "board", as its notes do; the pocket's and every other
/// file's says "stock". If this fails, a header and the notes under it
/// name the same blank in two words.
#[test]
fn a_plugs_header_says_board_and_the_pockets_says_stock() {
    let header = |b: &Built| {
        b.gcode
            .lines()
            .find(|l| l.starts_with("(Z0 = "))
            .map(str::to_string)
            .unwrap()
    };
    let mut p = project();
    p.base.origin = WorkOrigin {
        x: OriginX::Middle,
        y: OriginY::Middle,
        z: OriginZ::Bed,
    };
    let pocket = build(&p, "j", Part::Pocket).unwrap();
    let plug = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(
        header(&pocket),
        "(Z0 = bed under the stock, X0 Y0 = centre of the stock)"
    );
    assert_eq!(
        header(&plug),
        "(Z0 = bed under the board, X0 Y0 = centre of the board)"
    );
    assert!(plug.before.iter().any(|w| w.contains("Check that the board is")));
    p.base.origin = WorkOrigin::default();
    assert_eq!(
        header(&build(&p, "j", Part::Plug).unwrap()),
        "(Z0 = top of the board, X0 Y0 = left bottom corner of the board)"
    );
}

/// Some of the points a file may be measured from, each moved off the
/// usual one in another way.
pub(super) fn moved_origins() -> [WorkOrigin; 3] {
    [
        WorkOrigin {
            x: OriginX::Right,
            y: OriginY::Top,
            z: OriginZ::Bed,
        },
        WorkOrigin {
            x: OriginX::Middle,
            y: OriginY::Middle,
            z: OriginZ::Top,
        },
        WorkOrigin {
            x: OriginX::Left,
            y: OriginY::Middle,
            z: OriginZ::Bed,
        },
    ]
}

/// The step's part is written measured from each moved point, and
/// reads back and simulates as at the usual one.
fn same_from_every_point(p: &Project, step: &str, part: Part) {
    for origin in moved_origins() {
        let (usual, moved, by) = both_ways(p, step, part, origin);
        assert_measured_from(&usual, &moved, by);
    }
}

#[test]
fn a_moved_origin_leaves_every_kind_of_cut_as_it_was() {
    // A facing that starts above the surface and runs out over the edges.
    let mut facing = op_project(Task::Facing {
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
        tool_id: Some("t-endmill".into()),
    });
    facing.steps[0].region_ids = vec![];
    same_from_every_point(&facing, "j", Part::Pocket);

    // A drilling that pecks and waits between pecks.
    let mut drilling = drill_project(Some(5.0), 0.0);
    if let Task::Drill { pause, .. } = &mut drilling.steps[0].task {
        *pause = 2;
    }
    let built = build_pocket(&drilling, "j").unwrap();
    assert!(built.gcode.contains("\nG4 S2\n"));
    same_from_every_point(&drilling, "j", Part::Pocket);
    // Right through the stock, too.
    same_from_every_point(&drill_project(None, 0.0), "j", Part::Pocket);

    // A chamfer and a tabbed contour.
    let ops = three_ops();
    if let Task::Contour { tabs, .. } = &ops.steps[1].task {
        assert!(*tabs);
    }
    same_from_every_point(&ops, "v", Part::Pocket);
    same_from_every_point(&ops, "c", Part::Pocket);

    // A contour on an open line, and an engraving along it with a V-bit.
    same_from_every_point(&line_contour(Some(1.0), 0.0, false, "t-endmill"), "j", Part::Pocket);
    same_from_every_point(&line_contour(None, 0.0, true, "t-endmill"), "j", Part::Pocket);
    same_from_every_point(&line_contour(Some(0.5), 0.0, false, "t-vbit"), "j", Part::Pocket);

    // A mirrored stock.
    let mut mirrored = project();
    mirrored.design.as_mut().unwrap().mirror = true;
    same_from_every_point(&mirrored, "j", Part::Pocket);
    same_from_every_point(&mirrored, "j", Part::Plug);
}

/// A file of several steps on the stock, with a tool that stays in from
/// one to the next, is measured from the point and reads back as it was.
#[test]
fn a_moved_origin_leaves_a_joined_file_as_it_was() {
    let p = three_ops();
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for list in [&["j", "c"][..], &["j", "c", "v"][..]] {
        let usual = preview_combined(&p, &ids(list)).unwrap();
        // Pocket then contour, both with the end mill: loaded once.
        assert_eq!(usual.built.gcode.matches("M6 T1").count(), 1);
        for origin in moved_origins() {
            let mut q = p.clone();
            q.base.origin = origin;
            let moved = preview_combined(&q, &ids(list)).unwrap();
            let by = origin.offset(60.0, 40.0, 6.0);
            assert_measured_from(&usual, &moved, by);
        }
    }
}

/// A backer plug cut out of a larger board asks for that board exactly,
/// and is measured from its point.
#[test]
fn a_backer_plug_cut_out_of_a_larger_board_is_measured_from_that_board() {
    let mut backer = project();
    if let Task::Flat {
        insert_style,
        cut_out,
        ..
    } = &mut backer.steps[0].task
    {
        *insert_style = InsertStyle::Backer;
        *cut_out = true;
    }
    let origin = top_right_on_the_bed(project()).base.origin;
    let (usual, moved, by) = both_ways(&backer, "j", Part::Plug, origin);
    let s = usual.built.stock;
    assert!(usual.built.piece.is_some());
    assert_near(by, [s.width, s.height, -4.0]);
    assert_measured_from(&usual, &moved, by);
    let r = |v: f64| num((v * 100.0).round() / 100.0);
    let item = format!(
        "Cut the board to exactly {} × {} mm, as the work origin is its top right corner.",
        r(s.width),
        r(s.height)
    );
    assert_eq!(moved.built.before.iter().filter(|w| **w == item).count(), 1);
    assert!(moved.built.before.iter().any(|w| w.contains("Use a board of at least")));
    assert!(!usual.built.before.iter().any(|w| w.starts_with("Cut the board to exactly")));
}

/// A board whose middle is not a whole number of micrometres from its
/// corner: the file is measured from the micrometre nearest, and reads
/// back as at the corner.
#[test]
fn an_odd_sized_board_reads_back_as_it_was_from_its_middle() {
    let middle = WorkOrigin {
        x: OriginX::Middle,
        y: OriginY::Middle,
        z: OriginZ::Bed,
    };
    for (width, height) in [(100.0005, 37.3456), (37.3456, 100.0005)] {
        let mut p = project();
        let design = p.design.as_mut().unwrap();
        design.width = width;
        design.height = height;
        p.base.thickness = 17.3456;
        let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, middle);
        assert_eq!(by[2], -17.346);
        assert!(by.iter().all(|v| ((v * 1000.0).round() - v * 1000.0).abs() < 1e-6));
        assert_measured_from(&usual, &moved, by);
    }
}

/// The tool's span is the same from every point: the machine's travel
/// takes the same file or refuses it, the same way.
#[test]
fn the_machines_travel_is_checked_the_same_from_every_point() {
    let mut p = project();
    let usual = build_pocket(&p, "j").unwrap();
    let mut every = Vec::new();
    for x in [OriginX::Left, OriginX::Middle, OriginX::Right] {
        for y in [OriginY::Bottom, OriginY::Middle, OriginY::Top] {
            for z in [OriginZ::Top, OriginZ::Bed] {
                every.push(WorkOrigin { x, y, z });
            }
        }
    }
    for &origin in &every {
        let mut q = p.clone();
        q.base.origin = origin;
        let built = build_pocket(&q, "j").unwrap();
        assert_eq!(built.interpreted, usual.interpreted, "{origin:?}");
    }
    p.machine.name = "Small mill".into();
    p.machine.travel = [20.0, 200.0];
    let refused = build_pocket(&p, "j").unwrap_err();
    assert!(refused.join(" ").contains("more than the Small mill can travel (20 mm)"));
    for &origin in &every {
        let mut q = p.clone();
        q.base.origin = origin;
        assert_eq!(build_pocket(&q, "j").unwrap_err(), refused, "{origin:?}");
    }
    // Just wide enough: taken from every point.
    let span = |axis: usize| {
        let (low, high) = usual
            .interpreted
            .segments
            .iter()
            .flat_map(|s| [s.from[axis], s.to[axis]])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
        high - low
    };
    p.machine.travel = [span(0), span(1)];
    for &origin in &every {
        let mut q = p.clone();
        q.base.origin = origin;
        assert!(build_pocket(&q, "j").is_ok(), "{origin:?}");
    }
}

/// Steps that take their heights from a model are written measured from
/// the point as any other, and read back and simulate as at the corner;
/// and so does the list they are in.
#[test]
fn a_moved_origin_leaves_steps_tied_to_a_model_as_they_were() {
    let pocket = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
    same_from_every_point(&pocket, "p", Part::Pocket);
    let contour = on_a_part(vec![tied_contour("c", vec![13, 11], true)]);
    same_from_every_point(&contour, "c", Part::Pocket);
    let drilling = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    same_from_every_point(&drilling, "d", Part::Pocket);
    let chamfer = with_holes_and_edges(vec![tied_chamfer("c", vec![31, 33], "t-v90")]);
    same_from_every_point(&chamfer, "c", Part::Pocket);

    let both = on_a_part(vec![
        tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"]),
        tied_contour("c", vec![13, 11], true),
    ]);
    let usual = crate::timeline::timeline(&both).unwrap();
    for origin in moved_origins() {
        let mut q = both.clone();
        q.base.origin = origin;
        let moved = crate::timeline::timeline(&q).unwrap();
        assert_eq!(usual.snapshots, moved.snapshots);
        assert_eq!(usual.models, moved.models);
        assert_eq!(usual.overlaps, moved.overlaps);
        for (a, b) in usual.steps.iter().zip(&moved.steps) {
            assert_eq!(a.problems, b.problems);
            assert_eq!(a.warnings, b.warnings);
            assert_eq!(a.errors, b.errors);
            assert_eq!(a.segments, b.segments);
            assert_eq!(a.against, b.against);
            assert_eq!(a.cut_loose, b.cut_loose);
        }
        for (a, b) in usual.files.iter().zip(&moved.files) {
            assert_eq!(a.problems, b.problems);
            let (a, b) = (a.built.as_ref().unwrap(), b.built.as_ref().unwrap());
            assert_ne!(a.gcode, b.gcode);
            assert_eq!(a.interpreted, b.interpreted);
        }
    }
}
