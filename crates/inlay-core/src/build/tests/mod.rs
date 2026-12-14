use super::*;
use crate::project::{
    BaseStock, Design, DesignRegion, OriginX, OriginY, Step, WorkOrigin, DEFAULT_TIP_CLEARANCE,
};
use crate::tools::fixtures::{end_mill, v_bit};
use crate::tools::CuttingSettings;

/// A 60 x 40 mm page with a 30 x 20 mm rectangle and an L shape.
pub(crate) fn project() -> Project {
    Project {
        id: "p".into(),
        name: "Test board".into(),
        design: Some(Design {
            source_name: "t.svg".into(),
            width: 60.0,
            height: 40.0,
            scale: 1.0,
            mirror: false,
            layers: Vec::new(),
            models: Vec::new(),
            regions: vec![
                DesignRegion {
                    open: false,
                    id: 0,
                    color: None,
                    layer: 0,
                    outer: vec![[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]],
                    holes: vec![],
                    feature: None,
                },
                DesignRegion {
                    open: false,
                    id: 1,
                    color: None,
                    layer: 0,
                    outer: vec![
                        [40.0, 5.0],
                        [55.0, 5.0],
                        [55.0, 12.0],
                        [47.0, 12.0],
                        [47.0, 35.0],
                        [40.0, 35.0],
                    ],
                    holes: vec![],
                    feature: None,
                },
            ],
        }),
        steps: vec![Step {
            id: "j".into(),
            name: "Flat inlay 1".into(),
            material: Material::HARDWOOD,
            region_ids: vec![0, 1],
            setup: None,
            color: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task: Task::Flat {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                start_depth: 0.0,
                pocket_depth: 2.0,
                allowance: 0.1,
                tabs: false,
                clearing_tool_ids: vec!["t-endmill".into()],
                insert_thickness: 4.0,
                insert_margin: 8.0,
                insert_style: InsertStyle::Loose,
                saw_gap: 1.5,
                cut_out: false,
            },
            from_model: None,
        }],
        tools: vec![end_mill(), v_bit()],
        tool_numbers: Default::default(),
        profiles: Vec::new(),
        base: BaseStock::default(),
        machine: Machine::default(),
        setup: Setup::default(),
        ramp_angles: Default::default(),
        ramp_defaults: false,
        check: Default::default(),
    }
}

fn with_inlay(task: Task) -> Project {
    let mut p = project();
    p.steps[0].task = task;
    p
}

#[test]
fn builds_a_file_that_obeys_the_firmware_rules_and_reads_back() {
    let built = build_pocket(&project(), "j").unwrap();
    assert_eq!(built.file_name, "Test-board-01-Flat-inlay-1-pocket.cnc");
    assert!(built.gcode.starts_with("(Test board - Flat inlay 1 - pocket)\n(T1  D3.175x22 1F Downcut  D=3.175 CR=0 SD=3.175 FL=22 - flat end mill)\n(Z0 = top of the stock, X0 Y0 = left bottom corner of the stock)\nG90 G94\nG17\nG21\nM6 T1\nS12000 M3\nG54\n"));
    assert!(built.gcode.ends_with("M5\nG28\nM30\n"));
    assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
    assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
    assert!(built.stats.cutting_length > 500.0);
    assert!(built.stats.minutes > 1.0);
}

#[test]
fn a_model_placed_in_the_stock_changes_nothing_of_what_is_built() {
    // A project names its models by their fingerprints, and the core
    // never has the models themselves: what is built from the drawing
    // is built the same with a part placed, also one whose model is
    // nowhere, that does not fit the stock and lies off the board.
    let plain = build_pocket(&project(), "j").unwrap();
    let mut with_part = project();
    with_part
        .design
        .as_mut()
        .unwrap()
        .models
        .push(crate::project::PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "missing.step".into(),
            body: None,
            up: crate::project::Up::MinusZ,
            turn: 30.0,
            at: [-500.0, 900.0],
            lift: 4.0,
            size: [40.0, 20.0, 600.0],
        });
    with_part.validate().unwrap();
    assert!(!with_part.model_checks().is_empty());
    let built = build_pocket(&with_part, "j").unwrap();
    assert_eq!(built.gcode, plain.gcode);
    assert_eq!(built.file_name, plain.file_name);
}

/// The move list survives being written as G-code and read back.
#[test]
fn interpreted_file_matches_the_moves_it_was_written_from() {
    use crate::toolpath::Move;
    let built = build_pocket(&project(), "j").unwrap();
    // Moves too short to show in three decimals are not written, so the
    // count may differ; the cutting done may not.
    let mut written = 0.0;
    let mut at: Option<[f64; 3]> = None;
    for m in &built.program.moves {
        let to = match m {
            Move::Feed { to, .. } | Move::Rapid { to } => *to,
            Move::ToolChange { .. } => {
                at = None;
                continue;
            }
            _ => continue,
        };
        if let (Some(a), Move::Feed { .. }) = (at, m) {
            written += (0..3).map(|k| (to[k] - a[k]).powi(2)).sum::<f64>().sqrt();
        }
        at = Some(to);
    }
    let read = built.interpreted.cutting_length();
    assert!(written > 500.0);
    // Curves are written as arcs, a hair longer than the straight cuts they replace.
    assert!(
        (written - read).abs() < 2e-3 * written,
        "{written} mm written, {read} mm read back"
    );
    // The file ends where the moves end, and goes no deeper.
    let last = built
        .interpreted
        .segments
        .iter()
        .rfind(|s| !s.rapid)
        .unwrap();
    let end = built
        .program
        .moves
        .iter()
        .rev()
        .find_map(|m| match m {
            Move::Feed { to, .. } => Some(*to),
            _ => None,
        })
        .unwrap();
    for k in 0..3 {
        assert!((last.to[k] - end[k]).abs() <= 0.0005 + 1e-9);
    }
    let lowest = |zs: &mut dyn Iterator<Item = f64>| zs.fold(f64::INFINITY, f64::min);
    let deepest_read = lowest(&mut built.interpreted.segments.iter().map(|s| s.to[2]));
    assert!((deepest_read + 2.0).abs() < 1e-9);
}

/// The simulated pocket matches the shape the tool can reach: full depth
/// everywhere inside it, untouched everywhere outside.
#[test]
fn simulated_pocket_has_no_gouges_and_no_leftover_material() {
    let project = project();
    let preview = preview_pocket(&project, "j").unwrap();
    assert_eq!(preview.problems, []);

    // The pocket the tool is asked for: the cuttable shape plus half the
    // allowance. Nothing may be cut outside it, and all of it must be cut.
    let wanted = preview.built.pocket.clone();
    let reachable = wanted.clone();
    let map = &preview.map;
    // A cell's centre can sit up to 0.71 cells from a boundary it straddles.
    let margin = map.cell;
    let (mut inside, mut outside) = (0, 0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let p = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            let in_design = wanted.iter().any(|r| r.contains(p));
            let edge_distance = wanted
                .iter()
                .map(|r| r.distance_to_boundary(p))
                .fold(f64::INFINITY, f64::min);
            if !in_design && edge_distance > margin {
                assert_eq!(z, 0.0, "gouge outside the shape at {p:?}");
                outside += 1;
            }
            let reach = reachable.iter().any(|r| r.contains(p));
            let reach_edge = reachable
                .iter()
                .map(|r| r.distance_to_boundary(p))
                .fold(f64::INFINITY, f64::min);
            if reach && reach_edge > margin {
                assert!((z + 2.0).abs() < 1e-4, "material left at {p:?}: height {z}");
                inside += 1;
            }
            assert!(z >= -2.0 - 1e-4, "cut too deep at {p:?}");
        }
    }
    assert!(inside > 10_000 && outside > 10_000);
}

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
fn explains_every_reason_a_step_cannot_be_built() {
    let reasons = |p: &Project| build_pocket(p, "j").unwrap_err().join(" | ");

    let p = with_inlay(Task::Flat {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        start_depth: 0.0,
        pocket_depth: 2.0,
        allowance: 0.1,
        tabs: false,
        clearing_tool_ids: vec![],
        insert_thickness: 4.0,
        insert_margin: 8.0,
        insert_style: InsertStyle::Loose,
        saw_gap: 1.5,
        cut_out: false,
    });
    assert!(reasons(&p).contains("Choose an end mill"));

    let p = with_inlay(Task::Flat {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        start_depth: 0.0,
        pocket_depth: 2.0,
        allowance: 0.1,
        tabs: false,
        clearing_tool_ids: vec!["t-vbit".into()],
        insert_thickness: 4.0,
        insert_margin: 8.0,
        insert_style: InsertStyle::Loose,
        saw_gap: 1.5,
        cut_out: false,
    });
    assert!(reasons(&p).contains("is not an end mill"));

    let p = with_inlay(Task::Flat {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        start_depth: 0.0,
        pocket_depth: 25.0,
        allowance: 0.1,
        tabs: false,
        clearing_tool_ids: vec!["t-endmill".into()],
        insert_thickness: 4.0,
        insert_margin: 8.0,
        insert_style: InsertStyle::Loose,
        saw_gap: 1.5,
        cut_out: false,
    });
    let text = reasons(&p);
    assert!(
        text.contains("only 18 mm thick") && text.contains("only 22 mm long"),
        "{text}"
    );

    let mut p = project();
    p.base.material = Material::SOFTWOOD;
    assert!(reasons(&p).contains("no cutting settings for softwood"));

    let mut p = project();
    p.tools[0].cutting[0].rpm = 15000;
    assert!(reasons(&p).contains("tops out at 13000 rpm"));

    let mut p = project();
    p.steps[0].region_ids.clear();
    assert!(reasons(&p).contains("has no shapes"));

    let mut p = project();
    p.tools[0].diameter = 30.0;
    p.tools[0].cutting[0].stepover = 10.0;
    assert!(reasons(&p).contains("too wide to fit"));

    assert!(reasons(&with_inlay(Task::default_vcarve())).contains("Choose a V-bit"));
    assert!(build_pocket(&project(), "nope").unwrap_err()[0].contains("no longer exists"));
}

#[test]
fn scale_and_mirror_are_applied_before_cutting() {
    let mut p = project();
    let design = p.design.as_mut().unwrap();
    design.scale = 2.0;
    design.mirror = true;
    p.steps[0].region_ids = vec![0];
    let built = build_pocket(&p, "j").unwrap();
    // The rectangle spans X 5..35 of a 60 mm page: mirrored 25..55, doubled 50..110.
    let xs: Vec<f64> = built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
        .map(|s| s.to[0])
        .collect();
    let (min, max) = (
        xs.iter().cloned().fold(f64::INFINITY, f64::min),
        xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    );
    // The pocket is half the 0.1 mm allowance larger all round.
    let r = 3.175 / 2.0 - 0.05;
    assert!(
        (min - (50.0 + r)).abs() < 0.01 && (max - (110.0 - r)).abs() < 0.01,
        "cut spans X {min}..{max}"
    );
}

/// 2 mm engagement plus 0.3 mm glue gap with the 60 degree bit and the
/// 3.175 mm end mill.
pub(crate) fn vcarve_project(clearing: bool) -> Project {
    let mut p = with_inlay(Task::Vcarve {
        start_depth: 0.0,
        engagement_depth: 2.0,
        glue_gap: 0.3,
        saw_gap: 1.5,
        plug_margin: 6.0,
        plug_thickness: 8.0,
        cut_out: false,
        tabs: false,
        clearing_tool_ids: if clearing {
            vec!["t-endmill".into()]
        } else {
            vec![]
        },
        vbit_tool_id: Some("t-vbit".into()),
        relief: false,
        tuning: Default::default(),
    });
    p.tools[1].cutting = vec![CuttingSettings::new(
        Material::HARDWOOD,
        12000,
        500.0,
        150.0,
        0.2,
        1.0,
    )];
    p
}

/// Compares the simulated V-carved pocket with the surface it should be:
/// at each point as deep as its distance to the outline allows, down to
/// the floor. Returns the largest amount cut too deep and left too high.
fn deviation_from_ideal(project: &Project, preview: &Preview) -> (f64, f64) {
    let design = project.design.as_ref().unwrap();
    let shapes = union(&design.placed_regions(&[0, 1]));
    let tan = 30f64.to_radians().tan();
    let map = &preview.map;
    let (mut too_deep, mut too_high): (f64, f64) = (0.0, 0.0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let p = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            let inside = shapes.iter().any(|r| r.contains(p));
            let d = shapes
                .iter()
                .map(|r| r.distance_to_boundary(p))
                .fold(f64::INFINITY, f64::min);
            let ideal = if inside { -(d / tan).min(2.3) } else { 0.0 };
            too_deep = too_deep.max(ideal - z);
            too_high = too_high.max(z - ideal);
        }
    }
    (too_deep, too_high)
}

#[test]
fn vcarve_pocket_uses_the_end_mill_then_the_v_bit() {
    let built = build_pocket(&vcarve_project(true), "j").unwrap();
    assert_eq!(
        built.stats.tools,
        ["Ø3.175×22 1F Downcut", "60° V-groove Ø12 S6"]
    );
    assert!(built.gcode.contains("M6 T1\nS12000 M3\nG54\n"));
    assert!(built.gcode.contains("M5\nM6 T2\nS12000 M3\n"));
    assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
    assert_eq!(built.warnings, Vec::<String>::new());
    assert!(built.narrow.is_empty());
}

#[test]
fn simulated_vcarve_pocket_matches_the_ideal_surface() {
    let project = vcarve_project(true);
    let preview = preview_pocket(&project, "j").unwrap();
    assert_eq!(preview.problems, []);
    let (too_deep, too_high) = deviation_from_ideal(&project, &preview);
    // Nothing may be cut that should stay. What is left over is bounded by
    // the ridges between the V-bit's floor rings (0.2 mm apart with a
    // 0.1 mm tip: 0.087 mm) and the tip flat's reach into sharp corners.
    assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
    assert!(too_high < 0.12, "left {too_high} mm too high");
}

#[test]
fn vcarve_pocket_without_an_end_mill_is_cut_by_the_v_bit_alone() {
    let project = vcarve_project(false);
    let preview = preview_pocket(&project, "j").unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(preview.built.stats.tools, ["60° V-groove Ø12 S6"]);
    assert!(preview
        .built
        .notes
        .iter()
        .any(|w| w.contains("No end mill is chosen")));
    let (too_deep, too_high) = deviation_from_ideal(&project, &preview);
    assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
    assert!(too_high < 0.12, "left {too_high} mm too high");
}

#[test]
fn a_shape_that_cannot_be_carved_is_told_where_it_is_on_the_drawing() {
    let crossing = VcarveError::Crossing([12.3456, -0.001]);
    assert_eq!(
        carving_error(&crossing, |q| q),
        "A shape's outlines cross near X 12.35 Y 0 mm, by more than rounding to a thousandth of a millimetre can account for, so that it cannot be carved. Redraw it there so that they do not."
    );
    // Anything else is told without the program's own words for it.
    assert_eq!(
        carving_error(&VcarveError::Geometry("x".into()), |q| q),
        "A shape could not be carved: its outline may cross itself or be too small to work out."
    );

    // A place in the plug's blank is told where it is on the drawing:
    // the plug's shapes come back onto the pocket's.
    let project = vcarve_project(false);
    let pocket = build(&project, "j", Part::Pocket).unwrap();
    let plug = build(&project, "j", Part::Plug).unwrap();
    let frame = plug.frame.unwrap();
    for q in plug.pocket.iter().flat_map(|r| r.rings().flatten()) {
        let on = frame.to_base(*q);
        let off = pocket
            .pocket
            .iter()
            .map(|r| r.distance_to_boundary(on))
            .fold(f64::INFINITY, f64::min);
        assert!(off < 1e-9, "{q:?} comes to {on:?}, {off} mm off the pocket's outline");
    }
    let told = carving_error(&VcarveError::Crossing([12.3456, 7.0]), |q| frame.to_base(q));
    let [x, y] = frame.to_base([12.3456, 7.0]);
    let place = |v: f64| num((v * 100.0).round() / 100.0);
    assert!(
        told.contains(&format!("near X {} Y {} mm", place(x), place(y))),
        "{told}"
    );
}

/// A V-carve inlay of these shapes, as drawn.
fn vcarve_of(shapes: Vec<(Vec<Point>, Vec<Vec<Point>>)>) -> Project {
    let mut p = vcarve_project(false);
    p.design.as_mut().unwrap().regions = shapes
        .into_iter()
        .enumerate()
        .map(|(i, (outer, holes))| DesignRegion {
            open: false,
            id: i as u32 + 1,
            color: None,
            layer: 0,
            outer,
            holes,
            feature: None,
        })
        .collect();
    p.steps[0].region_ids = (1..=p.design.as_ref().unwrap().regions.len() as u32).collect();
    p
}

/// The rule a V-carve rests on, checked on what the file does: wherever
/// the V-bit cuts, sampled every 0.02 mm, the bit is no wider where it
/// crosses the level of the outline than the room the shapes as drawn
/// leave it, inside them for a pocket and outside for a plug. Where it is
/// wider, what of its disc lies on the wrong side of the outline must be
/// a hair's worth, under 0.003 mm²: a crack of the drawing that the grid
/// closes, which the bit may cut across.
fn assert_the_cone_keeps_to_the_shapes(built: &Built, start: f64) {
    let (tan, tip) = (30f64.to_radians().tan(), 0.05);
    let pocket = built.part == Part::Pocket;
    let shapes = &built.pocket;
    let inside = |q: Point| shapes.iter().any(|r| r.contains(q));
    let mut cut = 0;
    for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
        let steps = (s.length() / 0.02).ceil().max(1.0) as usize;
        for j in 0..=steps {
            let t = j as f64 / steps as f64;
            let q = [0, 1, 2].map(|c| s.from[c] + (s.to[c] - s.from[c]) * t);
            let below = -q[2] - start;
            if q[2] >= 0.0 || (pocket && below <= 0.0) {
                continue;
            }
            cut += 1;
            let xy = [q[0], q[1]];
            let near = shapes
                .iter()
                .map(|r| r.distance_to_boundary(xy))
                .fold(f64::INFINITY, f64::min);
            let room = if inside(xy) == pocket { near } else { -near };
            let width = tip + below * tan;
            if width <= room + 0.01 {
                continue;
            }
            let n = (width / 0.02).ceil() as i64;
            let mut off = 0.0;
            for a in -n..=n {
                for b in -n..=n {
                    let p = [xy[0] + a as f64 * 0.02, xy[1] + b as f64 * 0.02];
                    if distance(p, xy) <= width && inside(p) != pocket {
                        off += 0.02 * 0.02;
                    }
                }
            }
            assert!(off < 0.003, "{off} mm² of the bit's disc off the shape at {q:?}");
        }
    }
    assert!(cut > 0);
}

#[test]
fn a_hole_the_grid_lays_on_its_shapes_edge_is_carved_as_a_notch() {
    // The hole's bottom runs 0.3 µm above the shape's: on the micrometre
    // grid the two lie on each other for 6 mm, and the hole opens there.
    let square = vec![[20.0, 20.0], [40.0, 20.0], [40.0, 40.0], [20.0, 40.0]];
    let hole = vec![[22.0, 20.0003], [22.0, 30.0], [28.0, 30.0], [28.0, 20.0003]];
    for relief in [false, true] {
        let mut p = vcarve_of(vec![(square.clone(), vec![hole.clone()])]);
        if let Task::Vcarve { relief: on, .. } = &mut p.steps[0].task {
            *on = relief;
        }
        for part in [Part::Pocket, Part::Plug] {
            let first = build(&p, "j", part).unwrap();
            assert_eq!(build(&p, "j", part).unwrap().gcode, first.gcode);
            let start = if part == Part::Plug { 2.0 } else { 0.0 };
            assert_the_cone_keeps_to_the_shapes(&first, start);
        }
        // The plug carves the hole away, out through the notch: the bit
        // goes down inside the hole, near where the notch opens.
        let plug = build(&p, "j", Part::Plug).unwrap();
        let frame = plug.frame.unwrap();
        let in_the_notch = plug.interpreted.segments.iter().any(|s| {
            let [x, y] = frame.to_base([s.to[0], s.to[1]]);
            !s.rapid && s.to[2] < -2.0 && (22.5..27.5).contains(&x) && (20.0..21.0).contains(&y)
        });
        assert!(in_the_notch, "relief {relief}");
    }
}

#[test]
fn a_pocket_and_a_plug_that_round_otherwise_are_both_made() {
    // Two shapes 0.4 µm apart. On the micrometre grid the pocket's edges
    // stay a unit apart and the plug's, mirrored about a place that is
    // not a whole micrometre, come onto each other: the plug's carving
    // has to mend what the pocket's does not.
    let left = vec![[20.0, 20.0], [25.0002, 20.0], [25.0002, 30.0], [20.0, 30.0]];
    let right = vec![[25.0006, 20.0], [40.0005, 20.0], [40.0005, 30.0], [25.0006, 30.0]];
    let p = vcarve_of(vec![(left, vec![]), (right, vec![])]);
    let pocket = build(&p, "j", Part::Pocket).unwrap();
    let plug = build(&p, "j", Part::Plug).unwrap();
    let mirror = plug.frame.unwrap().mirror_x;
    let grid = |x: f64| (x * 1000.0).round();
    assert_ne!(grid(25.0002), grid(25.0006));
    assert_eq!(grid(mirror - 25.0002), grid(mirror - 25.0006));
    assert_eq!(build(&p, "j", Part::Pocket).unwrap().gcode, pocket.gcode);
    assert_eq!(build(&p, "j", Part::Plug).unwrap().gcode, plug.gcode);
    assert_the_cone_keeps_to_the_shapes(&pocket, 0.0);
    assert_the_cone_keeps_to_the_shapes(&plug, 2.0);
}

#[test]
fn hairs_the_grid_leaves_of_spikes_are_not_carved_round() {
    use crate::geom::fixtures::{folded_spikes, spike_hair};
    // Stars with spikes less than a micrometre wide that cross or fold
    // over themselves: on the grid one leaves a ring of its own beside
    // the outline, a unit wide, which the bit must not plunge beside.
    for shape in [spike_hair(), folded_spikes()] {
        let p = vcarve_of(vec![(shape.outer, vec![])]);
        for part in [Part::Pocket, Part::Plug] {
            let built = build(&p, "j", part).unwrap();
            assert_eq!(build(&p, "j", part).unwrap().gcode, built.gcode);
            let start = if part == Part::Plug { 2.0 } else { 0.0 };
            assert_the_cone_keeps_to_the_shapes(&built, start);
        }
    }
}

#[test]
fn a_piece_the_grid_folds_to_nothing_is_left_out() {
    // A sliver 2 mm long and 0.3 µm high beside a square: on the grid its
    // three corners lie on one line, and there is nothing in it to carve.
    let square = vec![[20.0, 20.0], [40.0, 20.0], [40.0, 40.0], [20.0, 40.0]];
    let sliver = vec![[30.0, 45.0], [32.0, 45.0], [31.0, 45.0003]];
    let with = vcarve_of(vec![(square.clone(), vec![]), (sliver, vec![])]);
    let without = vcarve_of(vec![(square, vec![])]);
    for part in [Part::Pocket, Part::Plug] {
        let built = build(&with, "j", part).unwrap();
        assert_eq!(built.gcode, build(&without, "j", part).unwrap().gcode, "{part:?}");
        assert!(built.narrow.is_empty(), "{part:?}");
    }
}

#[test]
fn a_hole_poking_out_of_its_shape_by_less_than_the_grid_is_a_notch() {
    // The union leaves the 0.1 µm of hole outside the shape as a piece of
    // its own, which the grid folds to nothing. The pocket is the one of
    // the hole 0.1 µm inside the edge, whose wall the grid closes.
    let square = vec![[20.0, 20.0], [40.0, 20.0], [40.0, 40.0], [20.0, 40.0]];
    let hole = |x: f64| vec![[x, 35.0], [30.0, 35.0], [30.0, 25.0], [x, 25.0]];
    let out = vcarve_of(vec![(square.clone(), vec![hole(19.9999)])]);
    let inside = vcarve_of(vec![(square, vec![hole(20.0001)])]);
    let pocket = build(&out, "j", Part::Pocket).unwrap();
    assert_eq!(pocket.gcode, build(&inside, "j", Part::Pocket).unwrap().gcode);
    // Not the plug: there the wall stands between two pieces of waste
    // carved apart, and is cut to as a wall. The hole poking out is an
    // open notch, carved the same every time, and the bit stays outside
    // the shape as it stands at the engagement depth.
    let plug = build(&out, "j", Part::Plug).unwrap();
    assert_eq!(build(&out, "j", Part::Plug).unwrap().gcode, plug.gcode);
    assert_the_cone_keeps_to_the_shapes(&pocket, 0.0);
    assert_the_cone_keeps_to_the_shapes(&plug, 2.0);
}

#[test]
fn a_step_whose_every_piece_the_grid_folds_to_nothing_has_nothing_to_carve() {
    let sliver = vec![[30.0, 45.0], [32.0, 45.0], [31.0, 45.0003]];
    let p = vcarve_of(vec![(sliver, vec![])]);
    for part in [Part::Pocket, Part::Plug] {
        assert_eq!(
            build(&p, "j", part).unwrap_err(),
            ["Every shape of the inlay is narrower than about a thousandth of a millimetre all over: there is nothing to carve."],
            "{part:?}"
        );
    }
}

#[test]
fn a_coarse_v_bit_stepover_does_not_leave_a_ridged_floor() {
    // As imported from a tool library: 40% of the 12 mm body.
    let mut project = vcarve_project(true);
    project.tools[1].cutting[0].stepover = 4.8;
    let preview = preview_pocket(&project, "j").unwrap();
    let (too_deep, too_high) = deviation_from_ideal(&project, &preview);
    assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
    assert!(
        too_high < VcarveTuning::default().floor_ridge + 0.03,
        "left {too_high} mm too high"
    );
}

#[test]
fn vcarve_reports_what_stops_or_limits_it() {
    let reasons = |p: &Project| build_pocket(p, "j").unwrap_err().join(" | ");

    let mut p = vcarve_project(true);
    p.tools[1].cutting.clear();
    assert!(reasons(&p).contains("no cutting settings for hardwood"));

    // 2.3 mm deep needs a bit 2.756 mm wide at the surface.
    let mut p = vcarve_project(true);
    p.tools[1].diameter = 2.0;
    assert!(
        reasons(&p).contains("would have to be 2.756 mm wide"),
        "{}",
        reasons(&p)
    );

    // A 2 mm strip lets the 60 degree bit down only 1.65 mm.
    let mut p = vcarve_project(true);
    p.design.as_mut().unwrap().regions[0].outer =
        vec![[5.0, 5.0], [35.0, 5.0], [35.0, 7.0], [5.0, 7.0]];
    p.steps[0].region_ids = vec![0];
    let built = build_pocket(&p, "j").unwrap();
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.contains("too narrow for the plug to seat")),
        "{:?}",
        built.warnings
    );
    assert_eq!(built.stats.tools, ["60° V-groove Ø12 S6"]);
}

/// Compares the simulated plug with the shape it should be: narrower
/// than the outline at the top, the outline at the engagement depth, wider
/// at the floor. Returns the most cut too deep and left too high.
fn plug_deviation(preview: &Preview) -> (f64, f64) {
    let shapes = &preview.built.pocket;
    let tan = 30f64.to_radians().tan();
    let map = &preview.map;
    let (mut too_deep, mut too_high): (f64, f64) = (0.0, 0.0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let p = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            let d = shapes
                .iter()
                .map(|r| r.distance_to_boundary(p))
                .fold(f64::INFINITY, f64::min);
            let outside = if shapes.iter().any(|r| r.contains(p)) {
                -d
            } else {
                d
            };
            let ideal = -(2.0 + outside / tan).clamp(0.0, 3.5);
            too_deep = too_deep.max(ideal - z);
            too_high = too_high.max(z - ideal);
        }
    }
    (too_deep, too_high)
}

#[test]
fn plug_is_mirrored_in_a_blank_sized_from_the_shapes() {
    let built = build(&vcarve_project(true), "j", Part::Plug).unwrap();
    assert_eq!(built.file_name, "Test-board-01-Flat-inlay-1-plug.cnc");
    assert_eq!(built.part, Part::Plug);
    // Shapes span X 5..55 and Y 5..35; 6 mm margin all round.
    assert_eq!(
        built.stock,
        Stock {
            width: 62.0,
            height: 42.0,
            thickness: 8.0,
            through: 0.0,
        }
    );
    // The rectangle is on the left of the design, so on the right of the plug.
    let rectangle = built
        .pocket
        .iter()
        .find(|r| (r.area() - 600.0).abs() < 1e-6)
        .unwrap();
    let xs: Vec<f64> = rectangle.outer.iter().map(|q| q[0]).collect();
    assert!(xs.iter().all(|x| *x > 25.9 && *x < 56.1), "{xs:?}");
    assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
    assert_eq!(
        built.stats.tools,
        ["Ø3.175×22 1F Downcut", "60° V-groove Ø12 S6"]
    );
}

#[test]
fn simulated_plug_matches_the_ideal_shape() {
    for clearing in [true, false] {
        let preview = preview(&vcarve_project(clearing), "j", Part::Plug).unwrap();
        assert_eq!(preview.problems, []);
        let (too_deep, too_high) = plug_deviation(&preview);
        assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
        assert!(too_high < 0.12, "left {too_high} mm too high");
    }
}

#[test]
fn plug_reports_what_stops_it() {
    let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");

    let mut p = vcarve_project(true);
    if let Task::Vcarve { plug_margin, .. } = &mut p.steps[0].task {
        *plug_margin = 1.0;
    }
    assert!(
        reasons(&p).contains("blank beyond the shapes, 1 mm, is too small"),
        "{}",
        reasons(&p)
    );

    let mut p = vcarve_project(true);
    if let Task::Vcarve { plug_thickness, .. } = &mut p.steps[0].task {
        *plug_thickness = 3.0;
    }
    assert!(reasons(&p).contains("its board is only 3 mm thick"));
}

#[test]
fn fit_of_a_generated_inlay_is_as_designed_with_a_pointed_bit() {
    // A perfect point: pocket and plug match exactly.
    let mut project = vcarve_project(true);
    project.tools[1].tip_diameter = Some(0.0);
    let check = check_fit(&project, "j").unwrap();
    let r = &check.fit.report;
    assert!(r.proud.abs() < 0.03, "proud {}", r.proud);
    assert!(
        (r.glue_gap_mean.unwrap() - 0.3).abs() < 0.03,
        "{:?}",
        r.glue_gap_mean
    );
    assert!(r.wall_contact > 0.9, "wall contact {}", r.wall_contact);
    assert!(r.void_width < 0.15, "void width {}", r.void_width);
    // The face shows plug inside the rectangle and base outside it.
    let at = |x: f64, y: f64| {
        let map = &check.pocket.map;
        check.fit.face[(y / map.cell) as usize * map.nx + (x / map.cell) as usize]
    };
    assert_eq!(at(20.0, 15.0), analysis::Face::Plug as u8);
    assert_eq!(at(2.0, 2.0), analysis::Face::Base as u8);
    assert_eq!(
        at(51.0, 25.0),
        analysis::Face::Base as u8,
        "inside the L's notch"
    );
}

#[test]
fn fit_shows_what_a_tip_flat_costs() {
    // With a 0.1 mm tip flat the pocket's corner ramps are shallower than
    // the plug's corner ridges by 0.05 / tan 30 = 0.087 mm. The strip is
    // only 0.1 mm wide, two cells of the simulation, so part of it is seen.
    let check = check_fit(&vcarve_project(true), "j").unwrap();
    let r = &check.fit.report;
    assert!(r.proud > 0.01 && r.proud < 0.13, "proud {}", r.proud);
    assert!(r.press_overlap > 0.01 && r.press_overlap < 0.13);
    assert!(
        r.press_overlap_area < 5.0,
        "overlap area {}",
        r.press_overlap_area
    );
}

#[test]
fn the_machine_and_the_setup_shape_the_files() {
    let mut p = project();
    if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
        *tabs = true;
    }
    p.machine.first_tool = 7;
    p.setup = Setup {
        safe_height: 8.0,
        plunge_clearance: 2.0,
        through_cut: 0.5,
        tab_width: 6.0,
        tab_spacing: 20.0,
        tab_thickness: 1.5,
        cut_out_border: 5.0,
        ..Setup::default()
    };
    let insert = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(insert.problems, vec![]);
    let built = &insert.built;
    assert!(built.gcode.contains("M6 T7") && !built.gcode.contains("M6 T1"));
    assert_eq!(built.stats.per_tool[0].number, 7);
    // Travel at 8 mm, never at the usual 5.
    assert!(built.gcode.contains("Z8.000") && !built.gcode.contains("Z5.000"));
    // A 4 mm board cut 0.5 mm past its bottom, with tabs 1.5 mm thick.
    assert_eq!(built.stock.through, 0.5);
    assert!(built.gcode.contains("Z-4.500") && built.gcode.contains("Z-2.500"));
    assert!(
        built
            .notes
            .iter()
            .any(|w| w.contains("tabs 6 mm wide and 1.5 mm thick")),
        "{:?}",
        built.notes
    );
    let usual = {
        let mut q = p.clone();
        q.setup.tab_spacing = 40.0;
        build(&q, "j", Part::Plug).unwrap()
    };
    let tabs = |b: &Built| b.gcode.matches("Z-2.500").count();
    assert!(tabs(built) > tabs(&usual), "closer tabs, more of them");

    // The pocket: rapid descents stop 2 mm above the material.
    let pocket = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(pocket.problems, vec![]);
    assert!(
        pocket.built.gcode.contains("G0 Z2.000"),
        "{}",
        pocket.built.gcode
    );

    // The machine's limits and name are the project's.
    p.machine.name = "Small mill".into();
    p.machine.travel = [20.0, 200.0];
    let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
    assert!(
        reasons.contains("The pocket spans")
            && reasons.contains("more than the Small mill can travel (20 mm)"),
        "{reasons}"
    );
    p.machine.travel = [300.0, 200.0];
    p.machine.max_rpm = 8000;
    let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
    assert!(
        reasons.contains("Small mill spindle tops out at 8000 rpm"),
        "{reasons}"
    );
}

#[test]
fn a_wider_border_makes_a_larger_board_for_a_cut_out_plug() {
    let mut p = vcarve_project(true);
    set_cut_out(&mut p, true, true);
    let usual = build(&p, "j", Part::Plug).unwrap();
    p.setup.cut_out_border = 10.0;
    let wide = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(wide.stock.width, usual.stock.width + 10.0);
    assert_eq!(wide.stock.height, usual.stock.height + 10.0);
}

#[test]
fn an_inlay_cuts_with_its_own_clearances() {
    let mut p = vcarve_project(true);
    set_cut_out(&mut p, true, true);
    let usual = build(&p, "j", Part::Plug).unwrap();
    assert!(usual.gcode.contains("Z5.000") && !usual.gcode.contains("Z8.000"));

    // The inlay's own values win over the project's, which stay for
    // inlays that have none.
    p.setup.safe_height = 12.0;
    p.steps[0].setup = Some(Setup {
        safe_height: 8.0,
        cut_out_border: 10.0,
        through_cut: 0.5,
        ..Setup::default()
    });
    let own = build(&p, "j", Part::Plug).unwrap();
    assert!(own.gcode.contains("Z8.000"));
    assert!(!own.gcode.contains("Z5.000") && !own.gcode.contains("Z12.000"));
    assert_eq!(own.stock.width, usual.stock.width + 10.0);
    assert_eq!(own.stock.through, 0.5);
    let pocket = build(&p, "j", Part::Pocket).unwrap();
    assert!(pocket.gcode.contains("Z8.000") && !pocket.gcode.contains("Z12.000"));

    p.steps[0].setup = None;
    let inherited = build(&p, "j", Part::Plug).unwrap();
    assert!(inherited.gcode.contains("Z12.000"));

    p.steps[0].setup = Some(Setup {
        tab_width: 0.0,
        ..Setup::default()
    });
    assert!(p.validate().unwrap_err().contains("tab width"));
}

#[test]
fn end_mills_clear_over_the_edge_of_a_plug_that_is_cut_out() {
    assert_eq!(edge_overrun(6.0, 10.0), 3.0);
    assert_eq!(edge_overrun(6.0, 2.0), 4.25);
    assert_eq!(edge_overrun(6.0, 0.1), 6.0);

    // A margin too narrow for the end mill: 2 mm, less the 0.87 mm the
    // shapes' walls spread at the floor.
    let narrow = |cut_out: bool| {
        let mut p = vcarve_project(true);
        if let Task::Vcarve { plug_margin, .. } = &mut p.steps[0].task {
            *plug_margin = 2.0;
        }
        set_cut_out(&mut p, cut_out, false);
        p
    };
    let vbit_length = |b: &Built| b.stats.per_tool.last().unwrap().cutting_length;

    // Cut to size beforehand, the blank's edge bounds every tool, so the
    // strip along it is left to the V-bit.
    let plain = build(&narrow(false), "j", Part::Plug).unwrap();
    // Cut out of a larger board, the end mill takes the strip, hanging
    // over the edge into material that is waste.
    let p = narrow(true);
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, vec![]);
    assert!(
        vbit_length(&cut.built) < 0.8 * vbit_length(&plain),
        "{} against {}",
        vbit_length(&cut.built),
        vbit_length(&plain)
    );

    // Nothing is left standing along the plug's edge: from 2 mm outside
    // it to well into the strip, all is down to the floor or below.
    let [x0, y0, x1, _] = cut.built.piece.unwrap();
    let map = &cut.map;
    let floor = -(2.0 + 1.5) as f32;
    let mut checked = 0;
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            if x > x0 + 1.0 && x < x1 - 1.0 && y > y0 - 2.0 && y < y0 + 0.8 {
                assert!(
                    map.at(ix, iy) <= floor + 0.02,
                    "{} at {x}, {y}",
                    map.at(ix, iy)
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 1000);
    // The plug still seats.
    let check = check_fit(&p, "j").unwrap();
    assert!(
        check.fit.report.proud.abs() < 0.03,
        "{:?}",
        check.fit.report
    );
    assert!(check.fit.report.wall_contact > 0.95);

    // A wide end mill hangs further over the edge than the cut that frees
    // the plug is wide. The border then starts beyond its reach.
    let mut q = narrow(true);
    let mut wide = end_mill();
    wide.id = "t-wide".into();
    wide.name = "6 mm".into();
    wide.diameter = 6.0;
    q.tools.push(wide);
    if let Task::Vcarve {
        clearing_tool_ids, ..
    } = &mut q.steps[0].task
    {
        *clearing_tool_ids = vec!["t-wide".into(), "t-endmill".into()];
    }
    q.steps[0].cut_out_tool_id = Some("t-endmill".into());
    let wide_cut = preview(&q, "j", Part::Plug).unwrap();
    assert_eq!(wide_cut.problems, vec![]);
    assert_eq!(wide_cut.built.cut_width, Some(3.175));
    // 6 - (2 - 0.87) + 0.25 = 5.12 mm over the edge, plus the 5 mm border, rounded up.
    assert_eq!(wide_cut.built.piece.unwrap()[0], 11.0);
    assert_eq!(wide_cut.built.stock.width, plain.stock.width + 22.0);
    // The board's outermost millimetres are untouched.
    assert_eq!(wide_cut.map.at(2, 2), 0.0);
}

#[test]
fn the_tool_that_cuts_a_plug_out_can_be_chosen() {
    // A second, larger end mill that does nothing else in the inlay.
    let wide = |flutes: Option<f64>| {
        let mut tool = end_mill();
        tool.id = "t-wide".into();
        tool.name = "6 mm upcut".into();
        tool.diameter = 6.0;
        tool.shank_diameter = 6.0;
        tool.flute_length = flutes;
        tool
    };
    let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");

    // Without clearing end mills there is nothing to fall back on.
    let mut p = vcarve_project(false);
    set_cut_out(&mut p, true, true);
    assert!(reasons(&p).contains("Choose one for the cut-out"));

    p.tools.push(wide(Some(20.0)));
    p.steps[0].cut_out_tool_id = Some("t-wide".into());
    assert_eq!(p.steps[0].tool_ids(), vec!["t-vbit", "t-wide"]);
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, vec![]);
    assert_eq!(cut.built.stats.tools.len(), 2);
    assert!(cut
        .built
        .before
        .iter()
        .any(|w| w.contains("is cut out of it last, with \"6 mm upcut\"")));
    // The board grows by the chosen tool's width plus the border.
    let plain = {
        let mut q = p.clone();
        set_cut_out(&mut q, false, false);
        build(&q, "j", Part::Plug).unwrap()
    };
    assert_eq!(cut.built.stock.width, plain.stock.width + 2.0 * 11.0);

    // Chosen over a clearing end mill that would otherwise do it.
    let mut q = vcarve_project(true);
    set_cut_out(&mut q, true, false);
    q.tools.push(wide(Some(20.0)));
    q.steps[0].cut_out_tool_id = Some("t-wide".into());
    let both = build(&q, "j", Part::Plug).unwrap();
    assert_eq!(both.stats.tools.len(), 3);
    assert!(both
        .before
        .iter()
        .any(|w| w.contains("with \"6 mm upcut\"")));

    // The 8 mm board needs 8.2 mm of cutting edge.
    p.tools[2] = wide(Some(8.0));
    let why = reasons(&p);
    assert!(
        why.contains("\"6 mm upcut\" are 8 mm long, too short")
            && why.contains("8.2 mm are needed"),
        "{why}"
    );
    p.tools[2] = wide(Some(8.2));
    assert!(build(&p, "j", Part::Plug).is_ok());
    p.tools[2] = wide(None);
    let unknown = build(&p, "j", Part::Plug).unwrap();
    assert_eq!(
        unknown
            .warnings
            .iter()
            .filter(|w| w.contains("flute length of \"6 mm upcut\" is unknown"))
            .count(),
        1
    );

    // It must be an end mill, in the project, with settings for the material
    // and a speed the spindle reaches.
    p.steps[0].cut_out_tool_id = Some("t-vbit".into());
    assert!(reasons(&p).contains("is not an end mill to cut the plug out"));
    p.steps[0].cut_out_tool_id = Some("gone".into());
    assert!(reasons(&p).contains("missing from the project"));
    p.steps[0].cut_out_tool_id = Some("t-wide".into());
    p.tools[2] = wide(Some(20.0));
    p.tools[2].cutting[0].rpm = 20000;
    assert!(reasons(&p).contains("tops out at 13000 rpm"));
    p.tools[2].cutting.clear();
    assert!(reasons(&p).contains("no cutting settings for hardwood"));
}

#[test]
fn fit_is_only_for_v_carve_inlays_and_cuts_must_fit_the_machine() {
    assert!(check_fit(&project(), "j").unwrap_err()[0].contains("flat inlay"));
    let mut p = project();
    p.design.as_mut().unwrap().scale = 8.0;
    p.steps[0].region_ids = vec![0, 1];
    let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
    assert!(
        reasons.contains("more than the Carvera Air can travel"),
        "{reasons}"
    );
}

/// The 3.175 mm end mill's 6 mm big brother.
pub(crate) fn big_end_mill() -> Tool {
    let mut big = end_mill();
    big.id = "t-big".into();
    big.name = "Big 6 mm".into();
    big.diameter = 6.0;
    big.shank_diameter = 6.0;
    big.cutting[0].stepover = 2.4;
    big
}

fn set_clearing(p: &mut Project, ids: &[&str]) {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    match &mut p.steps[0].task {
        Task::Flat {
            clearing_tool_ids, ..
        }
        | Task::Vcarve {
            clearing_tool_ids, ..
        } => *clearing_tool_ids = ids,
        _ => panic!("not an inlay"),
    }
}

/// Largest difference in height between two simulated boards, mm, and
/// the share of cells that differ by more than `tolerance`.
fn compare(a: &HeightMap, b: &HeightMap, tolerance: f32) -> (f32, f64) {
    assert_eq!((a.nx, a.ny), (b.nx, b.ny));
    let mut worst: f32 = 0.0;
    let mut differing = 0;
    for (x, y) in a.z.iter().zip(&b.z) {
        let d = (x - y).abs();
        worst = worst.max(d);
        if d > tolerance {
            differing += 1;
        }
    }
    (worst, differing as f64 / a.z.len() as f64)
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

/// The fixture with a 4.5 mm end mill before its own, whose 3 mm of
/// cutting edge do for the 2 mm pocket and not for the 4 mm insert board,
/// which is cut 4.2 mm deep. The shapes are 5 mm apart.
pub(crate) fn short_and_long() -> Project {
    let mut p = project();
    let mut big = big_end_mill();
    big.diameter = 4.5;
    p.tools.push(big);
    set_clearing(&mut p, &["t-big", "t-endmill"]);
    p.tools[0].flute_length = Some(3.0);
    p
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

/// A version 8 project ramps at its setup's angle everywhere, as it did,
/// whatever angles its materials are given; said to ramp by material, it
/// takes them.
#[test]
fn a_version_8_project_builds_as_it_did() {
    let mut old = crate::project::project_from_file_json(include_str!("../../../tests/fixtures/project-v8.json")).unwrap();
    assert!(!old.setup.ramp_by_material);
    // Rows for every material each tool cuts, so that every file is made.
    for tool in &mut old.tools {
        for material in [Material::HARDWOOD, Material::SOFTWOOD] {
            if tool.cutting_for(&material).is_none() {
                tool.cutting.push(CuttingSettings::new(material, 12000, 600.0, 90.0, 1.27, 0.62));
            }
        }
    }
    let all = |p: &Project| -> Vec<Option<String>> {
        p.steps
            .iter()
            .flat_map(|s| [Part::Pocket, Part::Plug].map(|part| build(p, &s.id, part).ok().map(|b| b.gcode)))
            .collect()
    };
    let before = all(&old);
    assert_eq!(before.iter().filter(|g| g.is_some()).count(), 4);
    old.ramp_angles = [("hardwood".to_string(), 20.0), ("softwood".to_string(), 1.0)].into();
    assert_eq!(all(&old), before);
    // With the usual setup the angles are taken; without them, the file is
    // the same as before.
    old.setup.ramp_by_material = true;
    assert_ne!(all(&old), before);
    old.ramp_angles.clear();
    assert_eq!(all(&old), before);
}

#[test]
fn ramps_are_straight_cuts_or_arcs_and_not_runs_of_short_ones() {
    // Cuts that go down while they travel, by their length in the plane.
    let ramps = |gcode: &str| -> (usize, usize) {
        let (mut at, mut all, mut short) = ([0.0_f64; 2], 0, 0);
        for line in gcode.lines() {
            let word = |c: char| {
                line.split(' ')
                    .find_map(|w| w.strip_prefix(c))
                    .and_then(|v| v.parse::<f64>().ok())
            };
            let to = [word('X').unwrap_or(at[0]), word('Y').unwrap_or(at[1])];
            let moved = distance(at, to);
            if line.starts_with("G1 ") && word('Z').is_some() && moved > 0.0 {
                all += 1;
                if moved < 0.5 {
                    short += 1;
                }
            }
            if line.starts_with('G') {
                at = to;
            }
        }
        (all, short)
    };
    // One tool round a rectangle and an L, seven passes each, with a
    // pass along the walls: every way down is on a straight side.
    let insert = build(&project(), "j", Part::Plug).unwrap();
    let (all, short) = ramps(&insert.gcode);
    assert!(short == 0 && all > 10 && all < 80, "{all} ramps, {short} short");
    assert!(insert.stats.lines < 400, "{} lines", insert.stats.lines);
    // The three stages of a mirrored insert, tabs and all.
    let mut p = short_and_long();
    if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
        *tabs = true;
    }
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);
    // The long tool's two stages: the short one, between them, clears
    // slivers in the corners, on paths no longer than they are.
    let stages: Vec<&str> = cut.built.gcode.split("M6 T").collect();
    assert_eq!(stages.len(), 4);
    for stage in [stages[1], stages[3]] {
        let (all, short) = ramps(stage);
        assert!(all > 5 && short <= 1, "{all} ramps, {short} short");
    }

    // A disc has no straight side: its ramps go down round it as arcs.
    let mut p = project();
    let design = p.design.as_mut().unwrap();
    design.regions[0].outer = (0..120)
        .map(|i| {
            let a = (i as f64 * 3.0).to_radians();
            [20.0 + 12.0 * a.cos(), 17.0 + 12.0 * a.sin()]
        })
        .collect();
    p.steps[0].region_ids = vec![0];
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);
    let (_, short) = ramps(&cut.built.gcode);
    assert_eq!(short, 0);
    let helical = cut
        .built
        .gcode
        .lines()
        .filter(|l| (l.starts_with("G2 ") || l.starts_with("G3 ")) && l.contains(" Z"))
        .count();
    assert!(helical >= 7, "{helical} helical arcs");
}

#[test]
fn several_end_mills_clear_a_v_carved_floor_before_the_v_bit() {
    let mut p = vcarve_project(true);
    p.tools.push(big_end_mill());
    let one = preview(&p, "j", Part::Pocket).unwrap();
    set_clearing(&mut p, &["t-big", "t-endmill"]);
    for part in [Part::Pocket, Part::Plug] {
        let both = preview(&p, "j", part).unwrap();
        assert_eq!(both.problems, vec![], "{part:?}");
        assert_eq!(
            both.built.stats.tools,
            ["Big 6 mm", "Ø3.175×22 1F Downcut", "60° V-groove Ø12 S6"],
            "{part:?}"
        );
        assert_eq!(both.built.stats.per_tool[2].number, 3);
        if part == Part::Pocket {
            // The V-bit finishes everything, so the result is the same.
            let (worst, differing) = compare(&one.map, &both.map, 0.05);
            assert!(
                differing < 0.002,
                "{differing} of the cells differ, worst {worst}"
            );
        }
    }
    // The fit is still as designed.
    let check = check_fit(&p, "j").unwrap();
    assert!(
        check.fit.report.proud.abs() < 0.03,
        "{:?}",
        check.fit.report
    );
    assert!(check.fit.report.wall_contact > 0.95);
}

fn set_cut_out(p: &mut Project, on: bool, with_tabs: bool) {
    match &mut p.steps[0].task {
        Task::Flat { cut_out, tabs, .. } | Task::Vcarve { cut_out, tabs, .. } => {
            *cut_out = on;
            *tabs = with_tabs;
        }
        _ => panic!("not an inlay"),
    }
}

/// The board grown by the 3.175 mm end mill's width plus the border,
/// rounded up to a millimetre, on both sides.
const GROWN: f64 = 2.0 * 9.0;

#[test]
fn a_v_carve_plug_can_be_cut_out_as_one_piece_and_still_fits() {
    let mut p = vcarve_project(true);
    let plain = preview(&p, "j", Part::Plug).unwrap();
    for tabs in [true, false] {
        set_cut_out(&mut p, true, tabs);
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, vec![], "tabs: {tabs}");
        let (a, b) = (plain.built.stock, cut.built.stock);
        assert!((b.width - a.width - GROWN).abs() < 1e-9);
        assert!((b.height - a.height - GROWN).abs() < 1e-9);
        assert_eq!(b.through, Setup::default().through_cut);
        // Where things are on the board, for the view's dimensions: the
        // plug 9 mm in, cut free with the 3.175 mm tool, and the shapes
        // inside it by about the 6 mm margin.
        let [x0, y0, x1, y1] = cut.built.piece.unwrap();
        assert_eq!([x0, y0], [9.0, 9.0]);
        assert_eq!(cut.built.cut_width, Some(3.175));
        let shapes = cut.built.shapes.unwrap();
        assert!(shapes[0] > x0 && shapes[1] > y0 && shapes[2] < x1 && shapes[3] < y1);
        assert!((shapes[0] - x0 - 6.0).abs() < 1.5, "{shapes:?}");
        assert_eq!(plain.built.piece, None);
        assert_eq!(plain.built.cut_width, None);
        // The end mill comes back after the V-bit, under its own number.
        assert_eq!(cut.built.stats.tools, plain.built.stats.tools);
        assert_eq!(cut.built.stats.tool_changes, 3);
        assert_eq!(cut.built.gcode.matches("M6 T1\n").count(), 2);
        assert!(cut
            .built
            .before
            .iter()
            .any(|w| w.contains("is cut out of it last")));
        assert_eq!(
            cut.built
                .notes
                .iter()
                .any(|w| w.contains("tabs 4 mm wide")),
            tabs
        );

        // One cut right round the plug, through the board except at tabs.
        let [x0, y0, x1, y1] = cut.built.piece.unwrap();
        let map = &cut.map;
        let bottom = -(b.thickness + Setup::default().through_cut) as f32;
        let track_y = y0 - 3.175 / 2.0;
        let through = (0..map.nx)
            .filter(|ix| {
                let x = map.centre(*ix, 0)[0];
                x > x0 && x < x1
            })
            .map(|ix| map.at(ix, (track_y / map.cell) as usize))
            .filter(|z| *z < bottom + 0.05)
            .count() as f64
            * map.cell;
        if tabs {
            assert!(
                through < (x1 - x0) - 3.0 && through > (x1 - x0) * 0.5,
                "{through}"
            );
        } else {
            assert!(through > (x1 - x0) - 0.5, "{through}");
        }
        // The board outside the cut is untouched.
        assert_eq!(map.at(2, 2), 0.0);
        let _ = y1;

        // The plug still seats: what is outside the cut is not part of it.
        let check = check_fit(&p, "j").unwrap();
        assert!(
            check.fit.report.proud.abs() < 0.03,
            "{:?}",
            check.fit.report
        );
        assert!(check.fit.report.wall_contact > 0.95);
    }

    // Without an end mill there is nothing to cut it out with.
    let mut p = vcarve_project(false);
    set_cut_out(&mut p, true, true);
    assert!(build(&p, "j", Part::Plug).unwrap_err()[0].contains("needs an end mill"));
}

#[test]
fn a_v_carve_plug_cut_out_without_tabs_is_cut_free_where_it_lies_on_its_board() {
    let mut p = vcarve_project(true);
    set_cut_out(&mut p, true, true);
    assert_eq!(preview(&p, "j", Part::Plug).unwrap().checks, Vec::<String>::new());
    set_cut_out(&mut p, true, false);
    let plug = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(plug.checks.len(), 1, "{:?}", plug.checks);
    let said = &plug.checks[0];
    assert!(
        said.starts_with("One piece is cut free, about ") && said.contains(" mm on its board: "),
        "{said}"
    );
    // The plug inside the cut, in its board's own millimetres.
    let [x0, y0, x1, y1] = plug.built.piece.unwrap();
    let found = sim::said_size_and_place(said);
    let expected = [x1 - x0, y1 - y0, (x0 + x1) / 2.0, (y0 + y1) / 2.0];
    for (f, e) in found.iter().zip(expected) {
        assert!((f - e).abs() <= 0.2, "{said}: {found:?}, not {expected:?}");
    }
    // Not cut out, the plug is the blank itself: nothing comes loose.
    let whole = vcarve_project(true);
    assert_eq!(preview(&whole, "j", Part::Plug).unwrap().checks, Vec::<String>::new());
}

pub(crate) fn backer_project() -> Project {
    let mut p = project();
    if let Task::Flat { insert_style, .. } = &mut p.steps[0].task {
        *insert_style = InsertStyle::Backer;
    }
    p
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
fn file_names_are_safe_for_the_machine() {
    assert_eq!(file_stem("Żółw / coaster #2 (final)"), "w-coaster-2-final");
    assert_eq!(file_stem("???"), "inlay");
}

// Plain operations on the stock.

/// The test board with one plain operation on the rectangle, and the
/// V-bit given cutting settings.
fn op_project(task: Task) -> Project {
    let mut p = with_inlay(task);
    p.steps[0].name = "Op".into();
    p.steps[0].region_ids = vec![0];
    p.tools[1].cutting = vec![CuttingSettings::new(
        Material::HARDWOOD,
        12000,
        500.0,
        150.0,
        0.2,
        1.0,
    )];
    p
}

fn cuts(built: &Built) -> Vec<[f64; 3]> {
    built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
        .flat_map(|s| [s.from, s.to])
        .collect()
}

/// The rectangle of the test board.
fn rectangle() -> Region {
    Region::new(vec![[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]])
}

/// A pocket whose end mill also has a row for the profile `key`, with a
/// feed of 250, and is set to run it.
fn pocket_on_profile(key: &str, adaptive: Option<bool>) -> Project {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    let mut row = p.tools[0].cutting[0].clone();
    row.profile = Some(key.into());
    row.feed = 250.0;
    p.tools[0].cutting.push(row);
    p.profiles = vec![Profile {
        key: key.into(),
        label: "Face finish".into(),
        note: None,
        level: None,
        ramping: false,
        adaptive,
        lubricated: false,
        slot: false,
    }];
    p.steps[0]
        .row_profiles
        .insert("t-endmill".into(), key.into());
    p
}

#[test]
fn a_tool_runs_the_row_of_the_profile_chosen_for_it() {
    let chosen = pocket_on_profile("face_finish", None);
    let built = build(&chosen, "j", Part::Pocket).unwrap();
    assert!(built.gcode.contains("F250") && !built.gcode.contains("F600"));
    assert!(built
        .notes
        .iter()
        .any(|w| w.contains("runs its Face finish row") && w.contains("feed 250")));

    // Without a choice it runs the plain row, as before.
    let mut plain = chosen.clone();
    plain.steps[0].row_profiles.clear();
    let built = build(&plain, "j", Part::Pocket).unwrap();
    assert!(built.gcode.contains("F600") && !built.gcode.contains("F250"));
    assert!(!built.warnings.iter().any(|w| w.contains("runs its")));

    // A choice for a tool the step does not use changes nothing.
    let key = "t-endmill".to_string();
    let choice = plain.steps[0].row_profiles.insert("t-other".into(), key);
    assert_eq!(choice, None);
    assert!(build(&plain, "j", Part::Pocket)
        .unwrap()
        .gcode
        .contains("F600"));

    // The file keeps the choice and the profile it names.
    let read =
        crate::project::project_from_file_json(&crate::project::project_to_file_json(&chosen))
            .unwrap();
    assert_eq!(read.steps[0].row_profiles, chosen.steps[0].row_profiles);
    assert_eq!(read.profiles, chosen.profiles);
}

#[test]
fn a_row_for_adaptive_clearing_is_refused() {
    // Told by the profile, or by its key when the project has no copy.
    let by_flag = pocket_on_profile("fast", Some(true));
    let mut by_key = pocket_on_profile("adaptive", None);
    by_key.profiles.clear();
    for p in [by_flag, by_key] {
        let errors = build(&p, "j", Part::Pocket).unwrap_err();
        assert!(errors[0].contains("adaptive clearing"), "{errors:?}");
    }
    // A profile called adaptive that says it is not one may be used.
    let allowed = pocket_on_profile("adaptive", Some(false));
    assert!(build(&allowed, "j", Part::Pocket).is_ok());
}

#[test]
fn a_chosen_row_the_tool_lacks_is_an_error_that_names_it() {
    let mut p = pocket_on_profile("face_finish", None);
    p.tools[0].cutting.pop();
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(
        errors[0].contains("has no Face finish row for hardwood"),
        "{errors:?}"
    );
}

/// The lines of a file that go round an arc and down at once.
fn helical_lines(gcode: &str) -> usize {
    gcode
        .lines()
        .filter(|l| (l.starts_with("G2 ") || l.starts_with("G3 ")) && l.contains(" Z"))
        .count()
}

/// How many runs of lines going round an arc and down at once a file has:
/// its helices.
fn helices_in(gcode: &str) -> usize {
    let mut was = false;
    let mut runs = 0;
    for line in gcode.lines() {
        let is = (line.starts_with("G2 ") || line.starts_with("G3 ")) && line.contains(" Z");
        if is && !was {
            runs += 1;
        }
        was = is;
    }
    runs
}

/// The straight cuts of a file that go sideways and down at once.
fn straight_ramps(gcode: &str) -> usize {
    let mut z: Option<f64> = None;
    let mut ramps = 0;
    for line in gcode.lines() {
        let word = |c: char| {
            line.split(' ')
                .find(|w| w.starts_with(c))
                .and_then(|w| w[1..].parse::<f64>().ok())
        };
        let to = word('Z');
        if line.starts_with("G1 ") && (word('X').is_some() || word('Y').is_some()) {
            if let (Some(from), Some(to)) = (z, to) {
                if to < from {
                    ramps += 1;
                }
            }
        }
        if to.is_some() {
            z = to;
        }
    }
    ramps
}

/// A pocket 2.5 mm deep in the test board's rectangle, with the helix
/// asked for or not.
fn helix_pocket(pattern: Pattern, helix: bool) -> Project {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    p.setup.helix = helix;
    p
}

#[test]
fn a_pocket_with_the_helix_goes_down_round_arcs_and_simulates_cleanly() {
    for (pattern, allowance) in [
        (Pattern::Offset, 0.0),
        (Pattern::Raster, 0.0),
        (Pattern::Offset, 0.1),
        (Pattern::Raster, 0.1),
    ] {
        let pocket = |helix: bool| {
            let mut p = helix_pocket(pattern, helix);
            p.setup.finish_allowance = allowance;
            p
        };
        let plain = build(&pocket(false), "j", Part::Pocket).unwrap();
        let preview = preview(&pocket(true), "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, vec![], "{pattern:?}");
        let built = &preview.built;
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        // Down round arcs, each pass: a few lines to each helix, not
        // hundreds of short cuts. Along a straight line only one or two
        // pieces at a helix's foot, which the longest arcs leave as few,
        // and where the walls are finished, which ramps as before.
        let helical = helical_lines(&built.gcode);
        let helices = helices_in(&built.gcode);
        assert!(helices >= 3 && helical <= 3 * helices, "{pattern:?}: {helical} helical arcs in {helices}");
        let (ramps, before) = (straight_ramps(&built.gcode), straight_ramps(&plain.gcode));
        if allowance == 0.0 {
            assert!(ramps <= 2 * helices, "{pattern:?}: {ramps}");
        }
        assert!(before > 0 && helical_lines(&plain.gcode) < helical, "{pattern:?}");
        assert!(
            (built.stats.lines as usize) < plain.stats.lines as usize + 2 * helical + 20,
            "{pattern:?}: {} lines, {} without",
            built.stats.lines,
            plain.stats.lines
        );
        assert!(built.stats.minutes > 0.0 && built.stats.minutes.is_finite());
        // It fitted everywhere: nothing is said of it.
        assert!(!built.notes.iter().any(|n| n.contains("helix")), "{:?}", built.notes);
        // The pocket is the same pocket.
        let floor = cuts(built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((floor + 2.5).abs() < 1e-9, "{floor}");
    }
}

#[test]
fn a_file_without_the_helix_and_one_with_it_false_build_the_same() {
    use crate::project::{project_from_file_json, project_to_file_json};
    for (p, parts) in [
        (helix_pocket(Pattern::Offset, false), &[Part::Pocket][..]),
        (helix_pocket(Pattern::Raster, false), &[Part::Pocket][..]),
        (project(), &[Part::Pocket, Part::Plug][..]),
    ] {
        let text = project_to_file_json(&p);
        assert!(!text.contains("helix"));
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        file["project"]["setup"]["helix"] = serde_json::Value::Bool(false);
        let written = project_from_file_json(&file.to_string()).unwrap();
        let left_out = project_from_file_json(&text).unwrap();
        for part in parts {
            let (a, b) = (
                build(&written, "j", *part).unwrap(),
                build(&left_out, "j", *part).unwrap(),
            );
            assert_eq!(a.gcode, b.gcode);
            assert_eq!(a.notes, b.notes);
        }
    }
}

#[test]
fn where_the_helix_does_not_fit_the_file_says_in_how_many_places() {
    let mut p = helix_pocket(Pattern::Offset, true);
    // A slot a hair wider than the tool, under the rectangle.
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 2,
        color: None,
        layer: 0,
        outer: vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.4], [5.0, 33.4]],
        holes: vec![],
        feature: None,
    });
    p.steps[0].region_ids = vec![0, 2];
    let both = build(&p, "j", Part::Pocket).unwrap();
    let said: Vec<&String> = both.notes.iter().filter(|n| n.contains("helix")).collect();
    assert_eq!(said.len(), 1, "{:?}", both.notes);
    assert!(
        said[0].starts_with("The helix did not fit in ")
            && said[0].contains(" of ")
            && said[0].ends_with(" places the tool goes down: it ramps along its path there."),
        "{}",
        said[0]
    );
    assert!(helical_lines(&both.gcode) >= 3);

    // The slot alone: as without the helix, and said of every place.
    p.steps[0].region_ids = vec![2];
    let slot = build(&p, "j", Part::Pocket).unwrap();
    let mut off = p.clone();
    off.setup.helix = false;
    let plain = build(&off, "j", Part::Pocket).unwrap();
    assert_eq!(slot.gcode, plain.gcode);
    let said: Vec<&String> = slot.notes.iter().filter(|n| n.contains("helix")).collect();
    assert!(
        said.len() == 1
            && said[0].starts_with("The helix did not fit in any of the ")
            && said[0].ends_with(" places the tool goes down: it ramps along its path there."),
        "{said:?}"
    );
    assert!(!plain.notes.iter().any(|n| n.contains("helix")));

    // With no ramp the tool goes straight down, and that is said instead.
    p.steps[0].region_ids = vec![0];
    p.setup.ramp_by_material = false;
    p.setup.ramp_angle = 0.0;
    let flat = build(&p, "j", Part::Pocket).unwrap();
    let said: Vec<&String> = flat.notes.iter().filter(|n| n.contains("helix")).collect();
    assert_eq!(
        said,
        ["The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."]
    );
}

#[test]
fn the_helix_is_said_in_one_line_as_it_went() {
    let said = |h: Helices| helix_notes(h);
    assert_eq!(said(Helices::default()), Vec::<String>::new());
    assert_eq!(said(Helices { fitted: 9, ..Default::default() }), Vec::<String>::new());
    assert_eq!(
        said(Helices { fitted: 7, ramped: 2, ..Default::default() }),
        ["The helix did not fit in 2 of 9 places the tool goes down: it ramps along its path there."]
    );
    assert_eq!(
        said(Helices { ramped: 1, ..Default::default() }),
        ["The helix did not fit where the tool goes down: it ramps along its path there."]
    );
    assert_eq!(
        said(Helices { plunged: 3, ..Default::default() }),
        ["The helix did not fit in any of the 3 places the tool goes down: it plunges straight down there."]
    );
    assert_eq!(
        said(Helices { fitted: 4, ramped: 2, plunged: 1, ..Default::default() }),
        ["The helix did not fit in 3 of 7 places the tool goes down: it ramps along its path in 2 of them and plunges straight down in 1."]
    );
    assert_eq!(
        said(Helices { unsloped: 4, ..Default::default() }),
        ["The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."]
    );
}

#[test]
fn inlays_and_facings_take_the_helix_and_simulate_cleanly() {
    let mut inlay = project();
    inlay.setup.helix = true;
    let pocket = preview(&inlay, "j", Part::Pocket).unwrap();
    assert_eq!(pocket.problems, vec![]);
    assert!(helical_lines(&pocket.built.gcode) >= 1);
    let plug = preview(&inlay, "j", Part::Plug).unwrap();
    assert_eq!(plug.problems, vec![]);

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
    facing.setup.helix = true;
    let faced = preview(&facing, "j", Part::Pocket).unwrap();
    assert_eq!(faced.problems, []);
    assert!(helical_lines(&faced.built.gcode) >= 1);
    for z in &faced.map.z {
        assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
    }
}

/// The test board with a shape added as region 2, and the step on it alone.
fn with_shape(mut p: Project, outer: Vec<Point>) -> Project {
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 2,
        color: None,
        layer: 0,
        outer,
        holes: vec![],
        feature: None,
    });
    p.steps[0].region_ids = vec![2];
    p
}

/// A round hole this wide in the test board, centred at 20, 32.
fn round_hole(wide: f64) -> Vec<Point> {
    (0..720)
        .map(|i| {
            let a = i as f64 / 720.0 * std::f64::consts::TAU;
            [20.0 + wide / 2.0 * a.cos(), 32.0 + wide / 2.0 * a.sin()]
        })
        .collect()
}

/// The slope of each helical arc of a file: drop over length round.
fn helix_slopes(gcode: &str) -> Vec<f64> {
    let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
    let mut slopes = Vec::new();
    for line in gcode.lines() {
        let word = |c: char| {
            line.split(' ')
                .find(|w| w.starts_with(c))
                .and_then(|w| w[1..].parse::<f64>().ok())
        };
        let (nx, ny, nz) = (word('X').unwrap_or(x), word('Y').unwrap_or(y), word('Z').unwrap_or(z));
        let arc = line.starts_with("G2 ") || line.starts_with("G3 ");
        if arc && nz < z {
            let (i, j) = (word('I').unwrap(), word('J').unwrap());
            let (cx, cy) = (x + i, y + j);
            let r = (i * i + j * j).sqrt();
            let from = (y - cy).atan2(x - cx);
            let till = (ny - cy).atan2(nx - cx);
            let mut sweep = if line.starts_with("G3 ") { till - from } else { from - till };
            if sweep <= 0.0 {
                sweep += std::f64::consts::TAU;
            }
            slopes.push((z - nz) / (r * sweep));
        }
        if line.starts_with("G0 ") || line.starts_with("G1 ") || arc {
            (x, y, z) = (nx, ny, nz);
        }
    }
    slopes
}

/// A press-fit hole is cut no wider with the helix: the stock after it is
/// the stock after the file without.
#[test]
fn a_hole_a_little_wider_than_the_tool_is_cut_the_same_with_the_helix() {
    for wide in [4.76, 5.0, 6.35] {
        let mut p = with_shape(helix_pocket(Pattern::Offset, true), round_hole(wide));
        p.setup.finish_allowance = 0.0;
        let with = preview(&p, "j", Part::Pocket).unwrap();
        p.setup.helix = false;
        let without = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(with.problems, vec![], "{wide}");
        let most = with
            .map
            .z
            .iter()
            .zip(&without.map.z)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(most < 1e-4, "{wide} mm: the stock differs by {most} mm");
        if wide > 6.0 {
            assert!(helical_lines(&with.built.gcode) > 0, "{wide}");
        }
    }
}

#[test]
fn a_step_of_its_own_setup_takes_the_helix_from_it_not_from_the_project() {
    // The project asks for it; the step's own setup, which does not name it, does not.
    let mut p = helix_pocket(Pattern::Offset, true);
    p.steps[0].setup = Some(Setup { helix: false, ..p.setup });
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(helical_lines(&built.gcode), 0);
    assert!(!built.notes.iter().any(|n| n.contains("helix")));
    // A step's own setup read from a file without the field has it off too.
    let text = crate::project::project_to_file_json(&p);
    let read = crate::project::project_from_file_json(&text).unwrap();
    assert!(read.setup.helix && !read.steps[0].setup.unwrap().helix);
    assert_eq!(build(&read, "j", Part::Pocket).unwrap().gcode, built.gcode);
    // And the reverse.
    let mut q = helix_pocket(Pattern::Offset, false);
    q.steps[0].setup = Some(Setup { helix: true, ..q.setup });
    let built = preview(&q, "j", Part::Pocket).unwrap();
    assert_eq!(built.problems, vec![]);
    assert!(helical_lines(&built.built.gcode) >= 3);
}

#[test]
fn the_helix_goes_down_at_the_ramp_angle_of_the_material() {
    let mut p = helix_pocket(Pattern::Offset, true);
    p.setup.ramp_by_material = true;
    p.setup.ramp_angle = 5.0;
    p.ramp_angles.insert(p.steps[0].material.key().to_string(), 3.0);
    let built = build(&p, "j", Part::Pocket).unwrap();
    let slopes = helix_slopes(&built.gcode);
    assert!(slopes.len() >= 3, "{slopes:?}");
    let want = 3.0_f64.to_radians().tan();
    for s in &slopes {
        // Ends and centres written to the micrometre.
        assert!((s - want).abs() < 0.02 * want, "{s} against {want}");
    }
    // Without the material's own angle, the setup's.
    p.ramp_angles.clear();
    let want = 5.0_f64.to_radians().tan();
    for s in helix_slopes(&build(&p, "j", Part::Pocket).unwrap().gcode) {
        assert!((s - want).abs() < 0.02 * want, "{s} against {want}");
    }
}

/// Parses the note of a helix that did not fit everywhere: how many
/// places it missed, of how many.
fn helix_missed(notes: &[String]) -> Option<(usize, usize)> {
    let said: Vec<&String> = notes.iter().filter(|n| n.contains("helix")).collect();
    assert!(said.len() <= 1, "{said:?}");
    let note = said.first()?;
    let words: Vec<&str> = note.split(' ').collect();
    let at = words.iter().position(|w| *w == "of")?;
    Some((words[at - 1].parse().ok()?, words[at + 1].parse().ok()?))
}

#[test]
fn the_note_counts_every_tool_of_a_file_in_one_line() {
    // A 6 mm tool fits a helix in the rectangle and nowhere in the slot;
    // the 3.175 mm one after it clears what is left, where none fits.
    let mut p = helix_pocket(Pattern::Offset, true);
    p.setup.finish_allowance = 0.0;
    p.tools.push(six());
    if let Task::Pocket { clearing_tool_ids, .. } = &mut p.steps[0].task {
        *clearing_tool_ids = vec!["t-six".into(), "t-endmill".into()];
    }
    let p = with_shape(p, vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.4], [5.0, 33.4]]);
    let mut both = p.clone();
    both.steps[0].region_ids = vec![0, 2];
    let built = build(&both, "j", Part::Pocket).unwrap();
    assert_eq!(built.stats.tool_changes, 2);
    let (missed, places) = helix_missed(&built.notes).expect("a note");
    // The first tool's helices and the second's misses, in one count.
    assert!(missed > 0 && places > missed, "{missed} of {places}");
    assert!(helices_in(&built.gcode) >= places - missed);

    // An inlay's two files say each its own.
    let mut inlay = project();
    inlay.setup.helix = true;
    inlay.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 2,
        color: None,
        layer: 0,
        outer: vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.6], [5.0, 33.6]],
        holes: vec![],
        feature: None,
    });
    inlay.steps[0].region_ids = vec![0, 2];
    let pocket = build(&inlay, "j", Part::Pocket).unwrap();
    let (missed, places) = helix_missed(&pocket.notes).expect("a note on the pocket");
    assert!(missed > 0 && places > missed, "{missed} of {places}");
    let plug = build(&inlay, "j", Part::Plug).unwrap();
    helix_missed(&plug.notes);
}

#[test]
fn a_pocket_tied_to_a_model_takes_the_helix() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
    p.setup.helix = true;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, vec![]);
    assert!(helical_lines(&preview.built.gcode) >= 1);
    p.setup.helix = false;
    assert_eq!(helical_lines(&build(&p, "p", Part::Pocket).unwrap().gcode), 0);
}

#[test]
fn a_step_in_another_material_uses_its_rows_and_builds_without_a_warning_of_it_being_unproven() {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    let aluminum = Material::new("aluminum");
    p.base.material = aluminum.clone();
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(errors[0].contains("no cutting settings for aluminum"));

    let mut row = p.tools[0].cutting[0].clone();
    row.material = aluminum;
    row.feed = 180.0;
    p.tools[0].cutting.push(row);
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.gcode.contains("F180") && !built.gcode.contains("F600"));
    // Cut in a material other than the woods, it carries no warning that
    // the toolpaths are unproven there.
    assert!(!built.before.iter().chain(&built.warnings).any(|w| w.contains("proven") || w.contains("test piece")), "{:?} {:?}", built.before, built.warnings);
}

/// The stock's material is for what is cut in the stock; an inlay's own
/// is for its plug, which is cut from another board.
#[test]
fn a_pocket_is_cut_in_the_stocks_material_and_a_plug_in_the_inlays() {
    let mut p = project();
    p.steps[0].material = Material::SOFTWOOD;
    assert!(build(&p, "j", Part::Pocket).is_ok());
    let errors = build(&p, "j", Part::Plug).unwrap_err();
    assert!(
        errors[0].contains("no cutting settings for softwood"),
        "{errors:?}"
    );
    // An operation has no material of its own.
    let mut op = op_project(Task::Pocket {
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        start_depth: 0.0,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    op.steps[0].material = Material::SOFTWOOD;
    assert!(build(&op, "j", Part::Pocket).is_ok());
}

#[test]
fn a_step_runs_a_tool_at_the_numbers_it_changes() {
    use crate::project::CutOverride;
    let mut p = pocket_on_profile("face_finish", None);
    let on_row = build(&p, "j", Part::Pocket).unwrap();
    assert!(on_row.gcode.contains("F250") && on_row.gcode.contains("S12000"));
    p.steps[0].cut_overrides.insert(
        "t-endmill".into(),
        CutOverride {
            rpm: Some(9000),
            feed: Some(333.0),
            ..Default::default()
        },
    );
    let changed = build(&p, "j", Part::Pocket).unwrap();
    assert!(changed.gcode.contains("F333") && !changed.gcode.contains("F250"));
    assert!(changed.gcode.contains("S9000") && !changed.gcode.contains("S12000"));
    // A change for a tool the step does not use does nothing.
    let other = p.steps[0].cut_overrides.remove("t-endmill").unwrap();
    p.steps[0].cut_overrides.insert("t-other".into(), other);
    assert_eq!(build(&p, "j", Part::Pocket).unwrap().gcode, on_row.gcode);
    // The numbers are checked as a row's are.
    let wide = CutOverride {
        stepover: Some(50.0),
        ..Default::default()
    };
    p.steps[0].cut_overrides.insert("t-endmill".into(), wide);
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(errors[0].contains("stepover of 50 mm"), "{errors:?}");
    let fast = CutOverride {
        rpm: Some(90000),
        ..Default::default()
    };
    p.steps[0].cut_overrides.insert("t-endmill".into(), fast);
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(errors[0].contains("tops out"), "{errors:?}");
}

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
fn facing_the_whole_stock_starts_above_the_surface_and_leaves_it_flat() {
    let mut p = op_project(Task::Facing {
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
    p.steps[0].region_ids = vec![];
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    // Every cell of the stock ends up at the depth.
    for z in &preview.map.z {
        assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
    }
    let cuts = cuts(&preview.built);
    let top = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
    let bottom = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    assert!(top > 1.0, "nothing is cut above the surface: {top}");
    assert!((bottom + 0.5).abs() < 1e-9);
    // Travel is above the material that stands on the surface.
    let travel = preview
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| s.rapid && s.from[2] == s.to[2] && s.length() > 1.0)
        .map(|s| s.to[2])
        .fold(f64::INFINITY, f64::min);
    assert!(travel >= 7.0 - 1e-9, "travels at {travel}");
}

#[test]
fn facing_over_shapes_covers_them_and_their_margin_only() {
    let p = op_project(Task::Facing {
        start_depth: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        above: 3.0,
        above_auto: false,
        depth: 0.0,
        margin: 2.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    });
    let built = build(&p, "j", Part::Pocket).unwrap();
    // The rectangle is 5..35 by 5..25; the area reaches 2 mm beyond it.
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in cuts(&built) {
        for k in 0..2 {
            low[k] = low[k].min(q[k]);
            high[k] = high[k].max(q[k]);
        }
        assert!(q[2] >= -1e-9, "cut below the surface at {q:?}");
    }
    for (got, wanted) in low.iter().chain(&high).zip([3.0, 3.0, 37.0, 27.0]) {
        assert!(
            (got - wanted).abs() < 0.02,
            "the tool's centre went to {got}, not {wanted}"
        );
    }
    // A depth under 0 ends the cut that far above the surface.
    let mut proud = p.clone();
    proud.steps[0].task = Task::Facing {
        start_depth: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        above: 3.0,
        above_auto: false,
        depth: -0.4,
        margin: 2.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    let built = build(&proud, "j", Part::Pocket).unwrap();
    let heights: Vec<f64> = cuts(&built).iter().map(|q| q[2]).collect();
    let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!((lowest - 0.4).abs() < 1e-9, "ends at {lowest}");
    // The plunge begins its feed 1 mm above the material.
    assert!(highest <= 4.0 + 1e-9, "starts at {highest}");
    assert!(built
        .notes
        .iter()
        .any(|w| w.contains("ends 0.4 mm above")));
    // Nothing to do at all is refused.
    let mut none = p.clone();
    none.steps[0].task = Task::Facing {
        start_depth: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        above: 0.0,
        above_auto: false,
        depth: 0.0,
        margin: 0.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    assert!(build(&none, "j", Part::Pocket).unwrap_err()[0].contains("nothing to face"));
}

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
fn engraving(side: Side, depth: Option<f64>, start_depth: f64, tabs: bool) -> Project {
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
fn ball_end() -> Tool {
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
fn with_line(mut p: Project, points: Vec<[f64; 2]>, ids: &[u32]) -> Project {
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

fn line_contour(depth: Option<f64>, start_depth: f64, tabs: bool, tool: &str) -> Project {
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
fn a_facing_can_start_below_the_surface() {
    let facing = |start_depth: f64, above: f64| {
        let mut p = op_project(Task::Facing {
            start_depth,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above,
            above_auto: false,
            depth: 4.0,
            margin: 2.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        p.base.thickness = 10.0;
        p
    };
    let p = facing(2.5, 0.0);
    // Its file alone is simulated with the material above the start gone
    // over the area.
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let cuts = cuts(&preview.built);
    let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
    let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
    assert!((lowest + 4.0).abs() < 1e-9, "{lowest}");
    // Nothing is cut above the start: the highest feed is where the
    // same facing at the surface comes down from, 2.5 mm lower.
    let (_, at_surface) = cut_range(&build(&facing(0.0, 0.0), "j", Part::Pocket).unwrap());
    assert!(
        (highest - (at_surface - 2.5)).abs() < 1e-9,
        "{highest} {at_surface}"
    );
    let length = |p: &Project| build(p, "j", Part::Pocket).unwrap().stats.cutting_length;
    assert!(length(&p) < length(&facing(0.0, 0.0)));

    // It has to start above where it ends, and not on material above the surface too.
    let reasons = |p: &Project| build(p, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons(&facing(4.0, 0.0)).contains("starts 4 mm deep"));
    assert!(reasons(&facing(1.0, 2.0)).contains("not both"));
    let mut listed = facing(1.0, 0.0);
    if let Task::Facing { above_auto, .. } = &mut listed.steps[0].task {
        *above_auto = true;
    }
    assert!(reasons(&listed).contains("not both"));
    assert!(facing(-1.0, 0.0).validate().is_err());
    use crate::project::project_to_file_json;
    assert!(!project_to_file_json(&facing(0.0, 0.0)).contains("startDepth"));
    assert!(project_to_file_json(&p).contains("\"startDepth\": 2.5"));
}

/// The lowest and highest the moves of a file cut.
fn cut_range(built: &Built) -> (f64, f64) {
    let cuts = cuts(built);
    (
        cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min),
        cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max),
    )
}

fn set_inlay_start(p: &mut Project, start: f64) {
    match &mut p.steps[0].task {
        Task::Vcarve { start_depth, .. } | Task::Flat { start_depth, .. } => {
            *start_depth = start
        }
        _ => unreachable!(),
    }
}

#[test]
fn a_v_carved_inlay_can_be_cut_into_a_lower_surface() {
    let at = |start: f64| {
        let mut p = vcarve_project(true);
        p.base.thickness = 12.0;
        set_inlay_start(&mut p, start);
        p
    };
    let (surface, lowered) = (at(0.0), at(3.0));
    // The pocket is the same, 3 mm lower; the plug is not changed.
    let pocket = |p: &Project| build(p, "j", Part::Pocket).unwrap();
    let (low0, high0) = cut_range(&pocket(&surface));
    let (low3, high3) = cut_range(&pocket(&lowered));
    assert!((low3 - (low0 - 3.0)).abs() < 1e-9, "{low0} {low3}");
    assert!((high3 - (high0 - 3.0)).abs() < 1e-9, "{high0} {high3}");
    assert_eq!(
        build(&surface, "j", Part::Plug).unwrap().gcode,
        build(&lowered, "j", Part::Plug).unwrap().gcode
    );
    // Travel stays at the travel height; every rapid below it, down to
    // where the cut starts, is 3 mm lower.
    let safe = Setup::of(&surface, &surface.steps[0]).safe_height;
    let rapids = |b: &Built| -> Vec<f64> {
        b.interpreted
            .segments
            .iter()
            .filter(|s| s.rapid)
            .map(|s| s.to[2])
            .collect()
    };
    let (r0, r3) = (rapids(&pocket(&surface)), rapids(&pocket(&lowered)));
    assert_eq!(r0.len(), r3.len());
    assert!(r0.iter().any(|z| *z < safe - 1e-9));
    for (a, b) in r0.iter().zip(&r3) {
        let wanted = if *a >= safe - 1e-9 { *a } else { a - 3.0 };
        assert!((b - wanted).abs() < 1e-9, "{a} -> {b}");
    }

    // Its file alone is simulated with the material above gone over the
    // plug's blank, and the plug fits it as it fits one at the surface.
    let check = check_fit(&lowered, "j").unwrap();
    assert_eq!(check.pocket.problems, []);
    let at_surface = check_fit(&surface, "j").unwrap();
    assert!(at_surface.fit.verdict.good);
    assert!(check.fit.verdict.good);
    assert!(
        (check.fit.report.proud - at_surface.fit.report.proud).abs() < 0.02,
        "{} {}",
        check.fit.report.proud,
        at_surface.fit.report.proud
    );

    // It must stay in the stock.
    let reasons = build(&at(10.0), "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(reasons.contains("starts 10 mm deep"), "{reasons}");
    assert!(at(-1.0).validate().is_err());
    use crate::project::project_to_file_json;
    assert!(!project_to_file_json(&surface).contains("startDepth"));
    assert!(project_to_file_json(&lowered).contains("\"startDepth\": 3"));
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
fn tabbed_through(side: Side) -> Project {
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
fn square_hole(p: &mut Project, side: f64) {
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

pub(crate) fn three_ops() -> Project {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.0,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    p.base.thickness = 6.0;
    p.steps[0].name = "Recess".into();
    let mut outline = p.steps[0].clone();
    outline.id = "c".into();
    outline.name = "Outline".into();
    outline.region_ids = vec![0, 1];
    outline.task = Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side: Side::Outside,
        depth: None,
        start_depth: 0.0,
        tabs: true,
        tool_id: Some("t-endmill".into()),
    };
    let mut bevel = p.steps[0].clone();
    bevel.id = "v".into();
    bevel.name = "Bevel".into();
    bevel.task = Task::Chamfer {
        start_depth: 0.0,
        side: Side::Inside,
        width: 1.0,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: Some("t-vbit".into()),
    };
    p.steps.push(outline);
    p.steps.push(bevel);
    p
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

#[test]
fn facing_passes_run_the_way_that_is_asked_for() {
    // The test board is wider than it is deep, so the longer side is X.
    let facing = |direction| {
        let mut p = op_project(Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction,
            above: 0.0,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        p.steps[0].region_ids = vec![];
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        for z in &preview.map.z {
            assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
        }
        // How far the level cuts travel along X, and along Y.
        let level = |axis: usize| {
            preview
                .built
                .interpreted
                .segments
                .iter()
                .filter(|s| !s.rapid && s.from[2] == s.to[2])
                .map(|s| (s.to[axis] - s.from[axis]).abs())
                .sum::<f64>()
        };
        (level(0), level(1))
    };
    let (x, y) = facing(PassDirection::Longer);
    assert!(
        x > 5.0 * y,
        "along the longer side: {x} along X, {y} along Y"
    );
    assert_eq!(facing(PassDirection::X), (x, y));
    let (x, y) = facing(PassDirection::Y);
    assert!(y > 5.0 * x, "along Y: {x} along X, {y} along Y");

    // A file without a direction means the longer side, and one with it keeps it.
    let mut p = op_project(Task::Facing {
        start_depth: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Y,
        above: 0.0,
        above_auto: false,
        depth: 0.5,
        margin: 0.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    });
    let text = crate::project::project_to_file_json(&p);
    assert!(text.contains("\"direction\": \"y\""));
    assert_eq!(crate::project::project_from_file_json(&text).unwrap(), p);
    if let Task::Facing { direction, .. } = &mut p.steps[0].task {
        *direction = PassDirection::Longer;
    }
    assert!(!crate::project::project_to_file_json(&p).contains("direction"));
}

#[test]
fn facing_goes_side_to_side_unless_rings_are_asked_for() {
    let facing = |pattern| {
        let mut p = op_project(Task::Facing {
            start_depth: 0.0,
            pattern,
            direction: PassDirection::Longer,
            above: 0.0,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        p.steps[0].region_ids = vec![];
        preview(&p, "j", Part::Pocket).unwrap()
    };
    let across = facing(Pattern::Raster);
    let rings = facing(Pattern::Offset);
    for preview in [&across, &rings] {
        assert_eq!(preview.problems, []);
        for z in &preview.map.z {
            assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
        }
    }
    // Side to side: the passes run along X, the stock's longer side, and
    // the tool goes down once.
    let cuts = &across.built.interpreted.segments;
    let along_y: f64 = cuts
        .iter()
        .filter(|s| !s.rapid && s.from[0] == s.to[0] && s.from[2] == s.to[2])
        .map(|s| s.length())
        .sum();
    let along_x: f64 = cuts
        .iter()
        .filter(|s| !s.rapid && s.from[1] == s.to[1] && s.from[2] == s.to[2])
        .map(|s| s.length())
        .sum();
    assert!(
        along_x > 20.0 * along_y,
        "{along_x} mm along X, {along_y} along Y"
    );
    // It comes down from above the surface once.
    let entries = cuts
        .iter()
        .filter(|s| !s.rapid && s.from[2] > 0.0 && s.to[2] < s.from[2])
        .count();
    assert_eq!(entries, 1);
}

/// A facing of the test rectangle with a 2 mm margin, 0.5 mm deep, its
/// tool stopping as asked.
fn stopping(stop: FacingStop, stop_past: f64, pattern: Pattern, above: f64) -> Project {
    op_project(Task::Facing {
        start_depth: 0.0,
        pattern,
        direction: PassDirection::Longer,
        above,
        above_auto: false,
        depth: 0.5,
        margin: 2.0,
        margin_auto: false,
        stop,
        stop_past,
        tool_id: Some("t-endmill".into()),
    })
}

/// The lowest and highest X and Y the tool's centre cuts at.
fn centre_extent(built: &Built) -> [f64; 4] {
    let mut e = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for q in cuts(built) {
        e = [e[0].min(q[0]), e[1].min(q[1]), e[2].max(q[0]), e[3].max(q[1])];
    }
    e
}

fn near_rect(got: [f64; 4], wanted: [f64; 4]) -> bool {
    got.iter().zip(wanted).all(|(g, w)| (g - w).abs() < 0.02)
}

#[test]
fn a_facings_tool_stops_inside_the_area_on_its_edge_or_past_it() {
    // The area is 3..37 by 3..27; the end mill's radius is 1.5875.
    let r = 3.175 / 2.0;
    for pattern in [Pattern::Raster, Pattern::Offset] {
        let built = |stop, past| build(&stopping(stop, past, pattern, 0.0), "j", Part::Pocket).unwrap();
        let edge = built(FacingStop::Edge, 0.0);
        let e = centre_extent(&edge);
        assert!(near_rect(e, [3.0, 3.0, 37.0, 27.0]), "{pattern:?} on the edge: {e:?}");
        assert!(edge.notes.iter().any(|n| n == "The tool's centre goes to the edge of the area, so it cuts up to 1.588 mm beyond it."));

        let inside = built(FacingStop::Inside, 0.0);
        let e = centre_extent(&inside);
        assert!(near_rect(e, [3.0 + r, 3.0 + r, 37.0 - r, 27.0 - r]), "{pattern:?} inside: {e:?}");
        assert!(inside.notes.iter().any(|n| n == "The tool stays inside the area: nothing beyond it is cut, and its corners are left round to 1.588 mm."));
        assert!(!inside.notes.iter().any(|n| n.contains("beyond it.")), "{:?}", inside.notes);
        // How far past the edge is only used past it.
        assert_eq!(built(FacingStop::Inside, 4.0).gcode, inside.gcode);
        assert_eq!(built(FacingStop::Edge, 4.0).gcode, edge.gcode);

        let past = built(FacingStop::Past, 1.5);
        let e = centre_extent(&past);
        assert!(near_rect(e, [1.5, 1.5, 38.5, 28.5]), "{pattern:?} past: {e:?}");
        assert!(past.notes.iter().any(|n| n == "The tool's centre goes 1.5 mm past the edge of the area, so it cuts up to 3.088 mm beyond it."));
        for b in [&edge, &inside, &past] {
            assert!(b.before.iter().all(|line| !line.contains("clamps")), "{:?}", b.before);
        }
    }
    // In the floor of another, the material above is taken as gone as far as
    // the tool reaches, wherever it stops: the simulation finds the floor flat.
    for (stop, past) in [(FacingStop::Inside, 0.0), (FacingStop::Edge, 0.0), (FacingStop::Past, 1.0)] {
        let mut p = stopping(stop, past, Pattern::Offset, 0.0);
        if let Task::Facing { start_depth, .. } = &mut p.steps[0].task {
            *start_depth = 0.25;
        }
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{stop:?}");
        let low = preview.map.sample(20.0, 15.0).unwrap() as f64;
        assert!((low + 0.5).abs() < 1e-3, "{stop:?} left at {low}");
    }
}

#[test]
fn a_facing_of_the_whole_stock_says_how_far_its_tool_runs_out() {
    let r = 3.175 / 2.0;
    let whole = |stop, past| {
        let mut p = stopping(stop, past, Pattern::Raster, 0.0);
        p.steps[0].region_ids = vec![];
        preview(&p, "j", Part::Pocket).unwrap()
    };
    let edge = whole(FacingStop::Edge, 0.0);
    assert!(edge.built.before.iter().any(|l| l.contains("the tool runs 1.588 mm out over every edge")));
    let past = whole(FacingStop::Past, 2.0);
    assert!(near_rect(centre_extent(&past.built), [-2.0, -2.0, 62.0, 42.0]));
    assert!(past.built.before.iter().any(|l| l.contains("the tool runs 3.588 mm out over every edge")));
    // Inside, the tool stays on the stock: no clamp is in its way, and
    // only the stock's corners are left.
    let inside = whole(FacingStop::Inside, 0.0);
    assert!(near_rect(centre_extent(&inside.built), [r, r, 60.0 - r, 40.0 - r]));
    assert!(inside.built.before.iter().all(|l| !l.contains("clamps")), "{:?}", inside.built.before);
    assert!(inside.built.notes.iter().any(|n| n == "The tool stays on the stock: it leaves the stock's corners uncut, round to 1.588 mm."));
    let at = |x: f64, y: f64| inside.map.sample(x, y).unwrap() as f64;
    assert!(at(0.2, 0.2).abs() < 1e-4, "the corner is cut: {}", at(0.2, 0.2));
    for (x, y) in [(30.0, 0.2), (0.2, 20.0), (30.0, 20.0), (59.8, 39.8 - r)] {
        assert!((at(x, y) + 0.5).abs() < 1e-3, "left at {} at {x}, {y}", at(x, y));
    }
    for p in [&edge, &inside, &past] {
        assert_eq!(p.problems, []);
    }
}

#[test]
fn a_facing_inside_an_area_its_tool_does_not_fit_in_is_refused() {
    // The rectangle alone, 30 by 20 mm, and a 22 mm end mill.
    let mut p = stopping(FacingStop::Inside, 0.0, Pattern::Raster, 0.0);
    if let Task::Facing { margin, .. } = &mut p.steps[0].task {
        *margin = 0.0;
    }
    let tool = p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap();
    tool.diameter = 22.0;
    let refused = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(
        refused.contains("(22 mm) is too wide to stay inside the area, 30 by 20 mm. Let the tool stop on the edge, or choose a smaller end mill."),
        "{refused}"
    );
    // On the edge it cuts.
    if let Task::Facing { stop, .. } = &mut p.steps[0].task {
        *stop = FacingStop::Edge;
    }
    assert!(build(&p, "j", Part::Pocket).is_ok());
}

#[test]
fn a_facing_inside_an_area_as_wide_as_its_tool_cuts_one_pass_down_the_middle() {
    // The rectangle alone, 30 by 20 mm, and a 20 mm end mill.
    let mut p = stopping(FacingStop::Inside, 0.0, Pattern::Raster, 0.0);
    if let Task::Facing { margin, .. } = &mut p.steps[0].task {
        *margin = 0.0;
    }
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().diameter = 20.0;
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    // Its centre along the middle, 15 to 25 in X at Y 15: its edge on the area's.
    let e = centre_extent(&preview.built);
    assert!(near_rect(e, [15.0, 15.0, 25.0, 15.0]), "{e:?}");
    assert!(preview.built.notes.iter().any(|n| n.contains("stays inside the area")));
    // A hair wider than the area is still refused.
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().diameter = 20.01;
    let refused = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
    assert!(refused.contains("(20.01 mm) is too wide to stay inside the area, 30 by 20 mm"), "{refused}");
}

/// What a facing cuts of its area: all of it on the edge and past it,
/// all but the corners inside it. The simulation finds no problem in any,
/// with shapes or of the whole stock.
#[test]
fn what_a_facing_cuts_of_its_area_is_true_for_each_stop() {
    let r = 3.175 / 2.0;
    let corners = (4.0 - std::f64::consts::PI) * r * r;
    for whole in [false, true] {
        // The area: 3..37 by 3..27 with shapes, the 60 by 40 stock without.
        let area = if whole { 60.0 * 40.0 } else { 34.0 * 24.0 };
        for (stop, past, cut) in [
            (FacingStop::Edge, 0.0, area),
            (FacingStop::Past, 2.0, area),
            (FacingStop::Inside, 0.0, area - corners),
        ] {
            for pattern in [Pattern::Raster, Pattern::Offset] {
                let mut p = stopping(stop, past, pattern, 0.0);
                if whole {
                    p.steps[0].region_ids = vec![];
                }
                let preview = preview(&p, "j", Part::Pocket).unwrap();
                assert_eq!(preview.problems, [], "{stop:?} {pattern:?} whole {whole}");
                let got: f64 = preview.built.pocket.iter().map(|q| q.area()).sum();
                assert!((got - cut).abs() < 0.05, "{stop:?} whole {whole}: {got} for {cut}");
                // Everything said to be cut is cut to the depth.
                for (x, y) in [(3.2, 15.0), (20.0, 15.0)] {
                    let z = preview.map.sample(x, y).unwrap() as f64;
                    assert!((z + 0.5).abs() < 1e-3, "{stop:?} whole {whole} at {x}, {y}: {z}");
                }
            }
        }
    }
}

#[test]
fn a_facing_inside_over_material_standing_above_says_what_it_leaves() {
    let built = build(&stopping(FacingStop::Inside, 0.0, Pattern::Raster, 3.0), "j", Part::Pocket).unwrap();
    assert!(built.notes.iter().any(|n| n == "The material standing above the surface is left in the corners of the area, and wherever it reaches beyond the area."), "{:?}", built.notes);
    for stop in [FacingStop::Edge, FacingStop::Past] {
        let built = build(&stopping(stop, 1.0, Pattern::Raster, 3.0), "j", Part::Pocket).unwrap();
        assert!(!built.notes.iter().any(|n| n.contains("is left in the corners")));
    }
    // The rectangle the list and the timeline read grows with the tool
    // past the edge, and is the area otherwise.
    let rect = |stop, past| facing_start(&stopping(stop, past, Pattern::Raster, 3.0), "j").unwrap().0;
    assert_eq!(rect(FacingStop::Edge, 0.0), [3.0, 3.0, 37.0, 27.0]);
    assert_eq!(rect(FacingStop::Inside, 0.0), [3.0, 3.0, 37.0, 27.0]);
    assert_eq!(rect(FacingStop::Past, 1.5), [1.5, 1.5, 38.5, 28.5]);
}

#[test]
fn where_a_facing_stops_is_kept_in_the_file_only_when_it_is_not_on_the_edge() {
    use crate::project::{project_from_file_json, project_to_file_json};
    let edge = stopping(FacingStop::Edge, 0.0, Pattern::Raster, 0.0);
    let text = project_to_file_json(&edge);
    assert!(!text.contains("\"stop") && !text.contains("stopPast"), "{text}");
    // An older file, with neither, cuts as it did: on the edge.
    let read = project_from_file_json(&text).unwrap();
    assert_eq!(read, edge);
    for (stop, past, said) in [
        (FacingStop::Inside, 0.0, "\"stop\": \"inside\""),
        (FacingStop::Past, 2.5, "\"stopPast\": 2.5"),
    ] {
        let p = stopping(stop, past, Pattern::Raster, 0.0);
        let text = project_to_file_json(&p);
        assert!(text.contains(said), "{text}");
        assert_eq!(project_from_file_json(&text).unwrap(), p);
    }
    // Said as the default, it builds the same file as said not at all.
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let task = value["project"]["steps"][0]["task"].as_object_mut().unwrap();
    task.insert("stop".into(), "edge".into());
    task.remove("stopPast");
    let said = project_from_file_json(&value.to_string()).unwrap();
    assert_eq!(
        build(&said, "j", Part::Pocket).unwrap().gcode,
        build(&edge, "j", Part::Pocket).unwrap().gcode
    );
}

#[test]
fn how_far_a_facing_goes_past_the_edge_is_more_than_0_and_at_most_50_mm() {
    let valid = |stop, past| stopping(stop, past, Pattern::Raster, 0.0).validate();
    assert!(valid(FacingStop::Past, 0.01).is_ok());
    assert!(valid(FacingStop::Past, 50.0).is_ok());
    for past in [0.0, -1.0, 50.5, f64::NAN] {
        let refused = valid(FacingStop::Past, past).unwrap_err();
        assert!(refused.contains("past the edge must be more than 0 and at most 50 mm"), "{refused}");
    }
    // Kept while the tool stops elsewhere, but never below 0.
    assert!(valid(FacingStop::Inside, 3.0).is_ok());
    assert!(valid(FacingStop::Edge, 0.0).is_ok());
    assert!(valid(FacingStop::Edge, -1.0).is_err());
}

#[test]
fn curves_are_written_as_arcs() {
    // A disc of 30 mm in the middle of the board, as a flat pocket.
    let mut p = project();
    let circle: Vec<[f64; 2]> = (0..240)
        .map(|i| {
            let a = (i as f64 * 1.5).to_radians();
            [30.0 + 15.0 * a.cos(), 20.0 + 15.0 * a.sin()]
        })
        .collect();
    p.design.as_mut().unwrap().regions[0].outer = circle;
    p.steps[0].region_ids = vec![0];
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    let arcs = built
        .gcode
        .lines()
        .filter(|l| l.starts_with("G2 ") || l.starts_with("G3 "))
        .count();
    assert!(arcs > 20, "{arcs} arcs");
    // Far fewer lines than the same moves written straight.
    let straight = carvera::write(&built.program).lines().count();
    assert!(
        (built.stats.lines as usize) < straight / 3,
        "{} lines against {straight}",
        built.stats.lines
    );
    // The same cutting, and the same pocket: round, 2 mm deep.
    let written: f64 = gcode::interpret(&carvera::write(&built.program))
        .unwrap()
        .cutting_length();
    assert!((built.stats.cutting_length - written).abs() < 2e-3 * written);
    let map = &preview.map;
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let q = map.centre(ix, iy);
            let d = ((q[0] - 30.0).powi(2) + (q[1] - 20.0).powi(2)).sqrt();
            let z = map.at(ix, iy) as f64;
            if d < 15.0 - 2.0 * map.cell {
                assert!((z + 2.0).abs() < 1e-4, "{z} at {d} mm from the middle");
            } else if d > 15.05 + 2.0 * map.cell {
                assert_eq!(z, 0.0, "cut {d} mm from the middle");
            }
        }
    }
}

#[test]
fn walls_are_left_for_one_pass_at_the_end_and_come_out_the_same() {
    let finished = preview(&project(), "j", Part::Pocket).unwrap();
    let mut plain = project();
    plain.setup.finish_allowance = 0.0;
    let unfinished = preview(&plain, "j", Part::Pocket).unwrap();
    assert_eq!(finished.problems, []);
    // The same pocket either way.
    let (worst, share) = compare(&finished.map, &unfinished.map, 0.05);
    assert!(
        share < 0.002,
        "{share} of the cells differ, by up to {worst} mm"
    );
    assert_eq!(finished.built.cuttable, unfinished.built.cuttable);
    // With the allowance, clearing keeps 0.1 mm from the walls until the
    // floor is reached; only the pass at full depth touches them.
    let wanted = &finished.built.pocket;
    let reach = |q: [f64; 3]| {
        wanted
            .iter()
            .map(|r| r.distance_to_boundary([q[0], q[1]]))
            .fold(f64::INFINITY, f64::min)
    };
    let radius = 3.175 / 2.0;
    let (mut at_wall, mut short) = (0, 0);
    for s in finished
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
    {
        let d = reach(s.to);
        if d < radius + 0.05 {
            at_wall += 1;
            // The way down to the floor is a ramp along the wall: its
            // steps are not level cuts, though the shortest round to one height.
            if s.to[2] > -2.0 + 1e-6 && s.from[2] == s.to[2] && s.length() > 0.05 {
                short += 1;
            }
        }
    }
    assert!(at_wall > 20);
    assert_eq!(short, 0, "level cuts along the wall above the floor");
    // Without it, every depth pass runs along the walls.
    let passes_at_wall = unfinished
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| {
            !s.rapid
                && s.from[2] == s.to[2]
                && s.to[2] > -2.0 + 1e-6
                && reach(s.to) < radius + 0.05
        })
        .count();
    assert!(passes_at_wall > 20);
}

#[test]
fn relief_keeps_a_tip_flat_from_holding_the_plug_up() {
    // The same inlay as in "fit shows what a tip flat costs", where the
    // plug's corner edges ride on the pocket's rounded corners.
    let mut p = vcarve_project(true);
    let before = check_fit(&p, "j").unwrap().fit.report;
    if let Task::Vcarve { relief, .. } = &mut p.steps[0].task {
        *relief = true;
    }
    let check = check_fit(&p, "j").unwrap();
    assert_eq!(check.plug.problems, []);
    let after = &check.fit.report;
    assert!(
        after.press_overlap_area < 0.5 * before.press_overlap_area,
        "{} mm² in the way against {}",
        after.press_overlap_area,
        before.press_overlap_area
    );
    assert!(after.proud <= before.proud + 1e-9);
    // The face is as it was: the cut stays below it.
    assert!(after.void_width < 0.1, "void {}", after.void_width);
    assert!((after.void_area - before.void_area).abs() < 0.05);
    // The file says so, and the V-bit does the cutting.
    let notes = check.plug.built.notes.join(" | ");
    assert!(notes.contains("cut back along"), "{notes}");
    let plain = build(&vcarve_project(true), "j", Part::Plug).unwrap();
    assert!(check.plug.built.stats.cutting_length > plain.stats.cutting_length);
    assert_eq!(check.plug.built.stats.tools, plain.stats.tools);
}

#[test]
fn a_vcarves_finer_points_change_the_cut_and_the_check() {
    // No end mill: the V-bit clears the flat floor itself.
    let usual = vcarve_project(false);
    let before = preview(&usual, "j", Part::Pocket).unwrap();
    assert!(!before.built.warnings.iter().any(|w| w.contains("apart")));

    // A lower ridge puts the passes on the floor closer, and says so.
    let mut fine = usual.clone();
    if let Task::Vcarve { tuning, .. } = &mut fine.steps[0].task {
        tuning.floor_ridge = 0.02;
    }
    let after = preview(&fine, "j", Part::Pocket).unwrap();
    assert!(
        after.built.stats.cutting_length > 1.2 * before.built.stats.cutting_length,
        "{} mm, was {} mm",
        after.built.stats.cutting_length,
        before.built.stats.cutting_length
    );
    let said = after.built.notes.join(" | ");
    assert!(said.contains("0.02 mm") && said.contains("apart"), "{said}");

    // The face is judged where the inlay says.
    let mut deep = usual.clone();
    if let Task::Vcarve { tuning, .. } = &mut deep.steps[0].task {
        tuning.trim_depth = 0.4;
    }
    assert_eq!(check_fit(&usual, "j").unwrap().fit.report.trim_depth, 0.1);
    assert_eq!(check_fit(&deep, "j").unwrap().fit.report.trim_depth, 0.4);

    // A tool change counts for what the machine says it takes.
    assert_eq!(before.built.stats.tool_change_minutes, 0.0);
    let mut timed = usual.clone();
    timed.machine.tool_change_seconds = 90.0;
    let stats = preview(&timed, "j", Part::Pocket).unwrap().built.stats;
    assert_eq!(stats.tool_change_minutes, 1.5 * stats.tool_changes as f64);
    assert_eq!(stats.minutes, before.built.stats.minutes);
}

/// A Ø3 mm drill with a 118° point and 20 mm of flutes.
fn twist_drill() -> Tool {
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
fn drawn_circle(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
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

/// The test board, 8 mm thick, with a drilling of three Ø3 mm circles.
pub(crate) fn drill_project(depth: Option<f64>, start_depth: f64) -> Project {
    let mut p = op_project(Task::Drill {
        depth,
        depth_of: DrillDepth::Point,
        start_depth,
        pause: 0,
        tool_id: Some("t-drill".into()),
    });
    p.base.thickness = 8.0;
    p.tools.push(twist_drill());
    let design = p.design.as_mut().unwrap();
    design.regions.push(drawn_circle(10, [50.0, 30.0], 3.0));
    design.regions.push(drawn_circle(11, [10.0, 10.0], 3.0));
    design.regions.push(drawn_circle(12, [30.0, 10.0], 3.0));
    p.steps[0].region_ids = vec![10, 11, 12];
    p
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


// The files of drawn shapes, held as they are.
//
// Stage 3 of the 3D plan rewrites how a step is turned into toolpaths, so
// that each shape can have a start and a depth of its own. A step on drawn
// shapes is to come out of that as it did before, byte for byte. The
// builds of `golden_builds` take the paths the rewrite goes through, and
// the hash of everything each of them gives is kept in
// `tests/fixtures/gcode-hashes.json`. Nothing built carries a date, a
// version or a random id, and nothing is taken from a hash map in its
// order. Lengths beside the G-code are hashed to a ten-thousandth, and the
// circles drawn here are worked out without sines and cosines, so that
// the hashes hang as little as can be on a machine's maths library; the
// round holes of the fixtures of tied steps and of threads are drawn
// again so. What still works with them is the code's own: a thread's
// helix, a drill's point, a part turned off the square.
//
// The builds hold as well the steps tied to the model, the pockets down
// to the part, threads, a moved work origin and the steps the list makes
// on the stock as it stands, so that the split of this file into smaller
// ones is seen to change no file.

/// What a build of `golden_builds` makes.
enum Golden {
    /// One file of one step, as `build_with` makes it: the step, its
    /// part, and the height a facing that takes it from the list is to
    /// start at.
    File(&'static str, Part, Option<f64>),
    /// One file of several steps, as `build_combined` makes it.
    Joined(&'static [&'static str]),
    /// The stock's file of one step with the part of the project's
    /// first model at hand, as `build_given` makes it: the step, and the
    /// part's triangles as its file has them.
    Given(&'static str, Vec<crate::model::Triangle>),
    /// The file of a step that the list makes on the stock as it stands
    /// when it gets there, as `listed_part_given` makes it: a pocket
    /// that clears only what is left, or a pocket or a contour that
    /// stands on the stock; with the part of the project's first model
    /// at hand where its triangles are given.
    Listed(&'static str, Option<Vec<crate::model::Triangle>>),
}

/// The part `part` at hand, as the project's first model places it.
fn golden_at_hand(project: &Project, part: &[crate::model::Triangle]) -> Parts {
    let placed = &project.design.as_ref().unwrap().models[0];
    Parts::none().with(placed.id, std::rc::Rc::new(crate::parts::placed(part, placed)))
}

/// Draws each of the shapes `circles` of `p`, a circle a fixture of the
/// tests drew with sines and cosines, again round the same centre and
/// as wide with `round_shape`.
fn golden_round(p: &mut Project, circles: &[(u32, [f64; 2], f64)]) {
    for &(id, at, diameter) in circles {
        region_mut(p, id).outer = round_shape(id, at, diameter).outer;
    }
}

/// The round holes of `with_holes_and_edges`.
const HOLES_AND_EDGES: &[(u32, [f64; 2], f64)] = &[(12, [15.0, 12.0], 3.0), (14, [35.0, 12.0], 3.0), (30, [25.0, 18.0], 3.175)];

/// The stock's file of a step.
fn stock_file(step: &'static str) -> Golden {
    Golden::File(step, Part::Pocket, None)
}

/// The second file of an inlay: its plug or its inserts.
fn second_file(step: &'static str) -> Golden {
    Golden::File(step, Part::Plug, None)
}

/// A circle of 64 straight pieces round `at`. Its points are worked out
/// without sines and cosines, whose last bits may differ from one
/// machine's library to another's.
fn round_shape(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
    let r = diameter / 2.0;
    let quarter: Vec<[f64; 2]> = (0..16)
        .map(|k| {
            let t = k as f64 / 16.0;
            let d = 1.0 + t * t;
            [(1.0 - t * t) / d, 2.0 * t / d]
        })
        .collect();
    let mut outer = Vec::new();
    for turn in 0..4 {
        for &[c, s] in &quarter {
            let [x, y] = match turn {
                0 => [c, s],
                1 => [-s, c],
                2 => [-c, -s],
                _ => [s, -c],
            };
            outer.push([at[0] + r * x, at[1] + r * y]);
        }
    }
    shape(id, outer)
}

/// A shape of the drawing, without holes.
fn shape(id: u32, outer: Vec<[f64; 2]>) -> DesignRegion {
    DesignRegion {
        open: false,
        id,
        color: None,
        layer: 0,
        outer,
        holes: vec![],
        feature: None,
    }
}

/// The drawing of `p` with `shapes` added, and its step set to `ids`.
fn with_shapes(mut p: Project, shapes: Vec<DesignRegion>, ids: &[u32]) -> Project {
    p.design.as_mut().unwrap().regions.extend(shapes);
    p.steps[0].region_ids = ids.to_vec();
    p
}

/// A copy of the first step of `p`, as another step.
fn another_step(p: &Project, id: &str, name: &str, task: Task) -> Step {
    let mut step = p.steps[0].clone();
    step.id = id.into();
    step.name = name.into();
    step.task = task;
    step
}

fn pocket_task(
    depth: f64,
    start_depth: f64,
    pattern: Pattern,
    direction: PassDirection,
    tools: &[&str],
) -> Task {
    Task::Pocket {
        depth,
        start_depth,
        pattern,
        direction,
        clearing_tool_ids: tools.iter().map(|t| t.to_string()).collect(),
        rest: false,
    }
}

fn contour_task(
    side: Side,
    depth: Option<f64>,
    start_depth: f64,
    tabs: bool,
    tool: &str,
) -> Task {
    Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side,
        depth,
        start_depth,
        tabs,
        tool_id: Some(tool.into()),
    }
}

fn chamfer_task(side: Side, width: f64, start_depth: f64, tool: &str) -> Task {
    Task::Chamfer {
        side,
        width,
        start_depth,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: Some(tool.into()),
    }
}

fn facing_task(
    above: f64,
    depth: f64,
    start_depth: f64,
    margin: f64,
    pattern: Pattern,
    direction: PassDirection,
) -> Task {
    Task::Facing {
        above,
        above_auto: false,
        depth,
        start_depth,
        margin,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        pattern,
        direction,
        tool_id: Some("t-endmill".into()),
    }
}

/// The test board, 8 mm thick, with a drilling of three Ø3 mm circles.
fn golden_drilling(
    depth: Option<f64>,
    depth_of: DrillDepth,
    start_depth: f64,
    pause: u32,
    tool: &str,
) -> Project {
    let mut p = op_project(Task::Drill {
        depth,
        depth_of,
        start_depth,
        pause,
        tool_id: Some(tool.into()),
    });
    p.base.thickness = 8.0;
    p.tools.push(twist_drill());
    with_shapes(
        p,
        vec![
            round_shape(10, [50.0, 30.0], 3.0),
            round_shape(11, [10.0, 10.0], 3.0),
            round_shape(12, [30.0, 10.0], 3.0),
        ],
        &[10, 11, 12],
    )
}

/// A V-bit of the same angle as the test one, wide and long enough to
/// bevel a wide edge from one track.
fn wide_v_bit() -> Tool {
    let mut wide = v_bit();
    wide.id = "t-vbit-wide".into();
    wide.name = "60° V-groove Ø25".into();
    wide.diameter = 25.0;
    wide.flute_length = Some(20.0);
    wide.cutting = vec![CuttingSettings::new(
        Material::HARDWOOD,
        12000,
        500.0,
        150.0,
        0.2,
        1.0,
    )];
    wide
}

/// A V-carve inlay on the test board with a glue-up after it and a
/// facing of what stands above the surface, from the list, over the
/// plug's blank.
fn faced_after_glue() -> Project {
    let mut p = vcarve_project(true);
    let glue = another_step(
        &p,
        "glue",
        "Glue-up",
        Task::Glue {
            inlay_id: "j".into(),
        },
    );
    let trim = another_step(
        &p,
        "trim",
        "Trim",
        Task::Facing {
            above: 0.0,
            above_auto: true,
            depth: 0.0,
            start_depth: 0.0,
            margin: 2.0,
            margin_auto: true,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            tool_id: Some("t-endmill".into()),
        },
    );
    p.steps.push(glue);
    p.steps.push(trim);
    p
}

/// Projects of drawn shapes that together take every path through the
/// making of a file that stage 3 rewrites (a pocket's clearing with one
/// end mill and with several, a contour, a chamfer and a drilling, each
/// from the surface and from a start depth, as deep as the stock or
/// not, and every inlay, which clears as a pocket does), and what is
/// built of each. A build that is refused is in the list too: what it
/// says is behaviour as well.
fn golden_builds() -> Vec<(&'static str, Project, Golden)> {
    let mut all: Vec<(&'static str, Project, Golden)> = Vec::new();
    let one = ["t-endmill"];
    let two = ["t-big", "t-endmill"];
    let pocket = |task: Task, ids: &[u32]| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p
    };
    let with_big = |mut p: Project| {
        p.tools.push(big_end_mill());
        p
    };
    let strip = || shape(2, crate::geom::fixtures::rect(10.0, 30.0, 40.0, 32.0));
    // Two squares joined by a neck 2 mm wide, narrower than the end mill.
    let neck = || {
        shape(
            2,
            vec![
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
            ],
        )
    };
    // A shape 1 mm from the rectangle and from the L, closer than any tool is wide.
    let squeezed = || shape(2, crate::geom::fixtures::rect(36.0, 5.0, 39.0, 25.0));

    // Pockets: rings and side to side, one end mill and a smaller one
    // after a larger, from the surface and from a start depth, as deep
    // as the stock and deeper.
    let (offset, raster) = (Pattern::Offset, Pattern::Raster);
    let longer = PassDirection::Longer;
    all.push((
        "pocket-offset-one-tool-two-shapes",
        pocket(pocket_task(2.5, 0.0, offset, longer, &one), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-one-tool-two-shapes",
        pocket(pocket_task(2.5, 0.0, raster, longer, &one), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-along-y",
        pocket(pocket_task(2.0, 0.0, raster, PassDirection::Y, &one), &[0]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-along-x",
        pocket(pocket_task(2.0, 0.0, raster, PassDirection::X, &one), &[1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-offset-rest-tool",
        with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0, 1])),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-rest-tool",
        with_big(pocket(pocket_task(3.0, 0.0, raster, longer, &two), &[0, 1])),
        stock_file("j"),
    ));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0, 1]));
    // The end mill without a number of its own takes the lowest free.
    p.tool_numbers = [("t-big".to_string(), 1)].into();
    all.push(("pocket-rest-tool-numbered", p, stock_file("j")));
    all.push((
        "pocket-offset-start-depth",
        pocket(pocket_task(3.0, 1.2, offset, longer, &one), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-start-depth-rest-tool",
        with_big(pocket(pocket_task(3.5, 1.0, raster, longer, &two), &[0, 1])),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(6.0, 0.0, offset, longer, &one), &[0]);
    p.base.thickness = 6.0;
    p.design.as_mut().unwrap().regions[0].holes =
        vec![crate::geom::fixtures::rect_cw(15.0, 10.0, 25.0, 20.0)];
    all.push(("pocket-as-deep-as-stock-island", p, stock_file("j")));
    let mut p = pocket(pocket_task(6.5, 0.0, offset, longer, &one), &[0, 1]);
    p.base.thickness = 6.0;
    all.push(("pocket-past-stock", p, stock_file("j")));
    let mut p = with_big(pocket(pocket_task(6.5, 2.0, raster, longer, &two), &[0, 1]));
    p.base.thickness = 6.0;
    all.push((
        "pocket-past-stock-start-depth-rest-tool",
        p,
        stock_file("j"),
    ));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0]));
    square_hole(&mut p, 8.0);
    all.push(("pocket-island-rest-tool", p, stock_file("j")));
    all.push((
        "pocket-neck-narrower-than-tool",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![neck()],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-too-narrow-for-tool",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![strip()],
            &[2],
        ),
        stock_file("j"),
    ));
    let mut p = pocket(
        pocket_task(2.0, 0.0, offset, longer, &["t-huge", "t-endmill"]),
        &[0, 1],
    );
    let mut huge = big_end_mill();
    huge.id = "t-huge".into();
    huge.name = "Huge 25 mm".into();
    huge.diameter = 25.0;
    p.tools.push(huge);
    all.push(("pocket-tool-too-wide-left-out", p, stock_file("j")));
    all.push((
        "pocket-larger-tool-finds-nothing",
        with_big(pocket(
            pocket_task(2.0, 0.0, offset, longer, &["t-endmill", "t-big"]),
            &[0, 1],
        )),
        stock_file("j"),
    ));
    all.push((
        "pocket-circle-rest-tool",
        with_shapes(
            with_big(pocket(pocket_task(2.5, 0.0, offset, longer, &two), &[])),
            vec![round_shape(2, [30.0, 20.0], 30.0)],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-overlapping-shapes",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![shape(
                2,
                crate::geom::fixtures::rect(30.0, 20.0, 50.0, 32.0),
            )],
            &[0, 1, 2],
        ),
        stock_file("j"),
    ));
    // A strip 3.3 mm wide: the end mill fits in it, and not with the
    // finishing allowance left on both walls, so it is cleared as it is.
    all.push((
        "pocket-strip-the-finisher-only-just-fits",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![shape(2, crate::geom::fixtures::rect(8.0, 30.0, 36.0, 33.3))],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, raster, longer, &two), &[0, 1]));
    p.steps[0].setup = Some(Setup {
        finish_allowance: 0.0,
        ramp_angle: 0.0,
        safe_height: 8.0,
        plunge_clearance: 2.0,
        ..Setup::default()
    });
    all.push(("pocket-step-setup-no-finish-no-ramp", p, stock_file("j")));
    let mut p = pocket_on_profile("face_finish", None);
    p.steps[0].cut_overrides.insert(
        "t-endmill".into(),
        crate::project::CutOverride {
            stepdown: Some(0.8),
            stepover: Some(1.0),
            ..Default::default()
        },
    );
    all.push(("pocket-row-of-a-profile-with-overrides", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
    let acrylic = Material::new("acrylic");
    let mut row = p.tools[0].cutting[0].clone();
    row.material = acrylic.clone();
    row.feed = 300.0;
    p.tools[0].cutting.push(row);
    p.tools[0].flute_length = None;
    p.base.material = acrylic;
    all.push(("pocket-other-material-flutes-unknown", p, stock_file("j")));
    all.push((
        "pocket-shape-outside-stock",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![shape(
                2,
                crate::geom::fixtures::rect(-5.0, 28.0, 20.0, 36.0),
            )],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
    let design = p.design.as_mut().unwrap();
    (design.scale, design.mirror) = (1.5, true);
    all.push(("pocket-scaled-and-mirrored", p, stock_file("j")));
    all.push((
        "pocket-open-line-left-out",
        with_line(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![[8.0, 32.0], [50.0, 32.0]],
            &[0, 5],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-only-an-open-line",
        with_line(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![[8.0, 32.0], [50.0, 32.0]],
            &[5],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-no-tool",
        pocket(pocket_task(2.0, 0.0, offset, longer, &[]), &[0]),
        stock_file("j"),
    ));
    all.push((
        "pocket-no-shapes",
        pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
        stock_file("j"),
    ));
    all.push((
        "pocket-starts-below-its-floor",
        pocket(pocket_task(2.0, 3.0, offset, longer, &one), &[0]),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(1.0, 0.9, offset, longer, &one), &[0]);
    p.base.thickness = 0.8;
    all.push(("pocket-starts-below-the-stock", p, stock_file("j")));
    all.push((
        "pocket-has-no-second-part",
        pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]),
        second_file("j"),
    ));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
    p.machine.travel = [40.0, 300.0];
    all.push(("pocket-wider-than-the-machine-travels", p, stock_file("j")));
    // The holder and the Z travel: how far the bit sticks out, said;
    // a bit too short for the holder, found by the simulation; a file
    // that spans more height than the bit can reach, refused.
    let held = |mut p: Project| {
        p.machine.holder_diameter = Some(20.0);
        p.machine.holder_above_bed = Some(150.0);
        p.machine.min_grip = Some(8.0);
        p
    };
    let p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]));
    all.push(("pocket-holder-and-z-travel-set", p, stock_file("j")));
    let mut p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]));
    (p.tools[0].length, p.tools[0].flute_length) = (Some(10.5), Some(2.5));
    p.machine.holder_above_bed = Some(140.0);
    all.push(("pocket-bit-too-short-for-the-holder", p, stock_file("j")));
    let mut p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]));
    p.machine.travel_z = 5.0;
    all.push(("pocket-holder-cannot-reach-the-floor", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
    p.design = None;
    all.push(("pocket-without-a-drawing", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.5, 0.0, offset, longer, &one), &[0]);
    p.tools[0].flute_length = Some(2.0);
    all.push(("pocket-deeper-than-the-flutes", p, stock_file("j")));
    all.push((
        "pocket-row-for-adaptive-clearing",
        pocket_on_profile("adaptive", Some(true)),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
    p.steps[0].cut_overrides.insert(
        "t-endmill".into(),
        crate::project::CutOverride {
            stepover: Some(5.0),
            ..Default::default()
        },
    );
    all.push(("pocket-stepover-wider-than-the-tool", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
    p.tools[0].cutting[0].rpm = 30000;
    all.push(("pocket-faster-than-the-spindle", p, stock_file("j")));

    // Contours: outside, inside and on the outline, with and without
    // tabs, through the stock or to a depth, from the surface or from a
    // start depth, with an end mill or a V-bit, round shapes and along
    // open lines.
    let (outside, inside, on) = (Side::Outside, Side::Inside, Side::On);
    let contour = |task: Task, ids: &[u32], thickness: f64| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p.base.thickness = thickness;
        p
    };
    all.push((
        "contour-outside-through-tabs",
        tabbed_through(outside),
        stock_file("j"),
    ));
    let mut p = tabbed_through(outside);
    square_hole(&mut p, 10.0);
    p.steps[0].region_ids = vec![0, 1];
    all.push((
        "contour-outside-through-tabs-hole-two-shapes",
        p,
        stock_file("j"),
    ));
    let mut p = tabbed_through(inside);
    square_hole(&mut p, 10.0);
    all.push(("contour-inside-through-tabs-island", p, stock_file("j")));
    all.push((
        "contour-outside-through-no-tabs",
        contour(
            contour_task(outside, None, 0.0, false, "t-endmill"),
            &[0, 1],
            6.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-outside-through-start-depth-tabs",
        contour(
            contour_task(outside, None, 2.0, true, "t-endmill"),
            &[0, 1],
            6.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-inside-depth-start-depth",
        contour(
            contour_task(inside, Some(4.0), 1.5, false, "t-endmill"),
            &[0, 1],
            10.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-inside-depth-start-depth-tabs",
        contour(
            contour_task(inside, Some(4.0), 1.5, true, "t-endmill"),
            &[0],
            10.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-outside-depth-tabs",
        contour(
            contour_task(outside, Some(3.0), 0.0, true, "t-endmill"),
            &[0, 1],
            10.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-outside-circle-start-depth",
        with_shapes(
            contour(
                contour_task(outside, Some(3.0), 1.0, false, "t-endmill"),
                &[],
                10.0,
            ),
            vec![round_shape(2, [30.0, 20.0], 20.0)],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-on-the-outlines",
        contour(
            contour_task(on, Some(2.0), 0.0, false, "t-endmill"),
            &[0, 1],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-on-the-outlines-through-tabs",
        contour(contour_task(on, None, 0.0, true, "t-endmill"), &[0], 6.0),
        stock_file("j"),
    ));
    all.push((
        "contour-open-line",
        line_contour(Some(2.0), 0.0, false, "t-endmill"),
        stock_file("j"),
    ));
    let mut p = line_contour(Some(3.0), 1.0, false, "t-endmill");
    p.base.thickness = 10.0;
    all.push(("contour-open-line-start-depth", p, stock_file("j")));
    let mut p = line_contour(None, 0.0, false, "t-endmill");
    p.base.thickness = 6.0;
    all.push(("contour-open-line-through", p, stock_file("j")));
    all.push((
        "contour-open-line-through-closing-round",
        with_line(
            contour(
                contour_task(outside, None, 0.0, false, "t-endmill"),
                &[],
                6.0,
            ),
            vec![
                [10.0, 10.0],
                [30.0, 10.0],
                [30.0, 30.0],
                [20.0, 30.0],
                [20.0, 5.0],
            ],
            &[5],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-shapes-and-open-line-through-tabs",
        with_line(
            tabbed_through(outside),
            vec![[8.0, 32.0], [50.0, 32.0]],
            &[0, 5],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-on-the-outline",
        engraving(on, Some(2.0), 0.0, false),
        stock_file("j"),
    ));
    let mut p = engraving(outside, Some(3.0), 1.0, false);
    p.base.thickness = 8.0;
    all.push(("contour-v-bit-outside-start-depth", p, stock_file("j")));
    let mut p = engraving(inside, Some(1.5), 0.0, false);
    p.steps[0].region_ids = vec![0, 1];
    all.push(("contour-v-bit-inside-two-shapes", p, stock_file("j")));
    all.push((
        "contour-v-bit-open-line",
        line_contour(Some(1.5), 0.0, false, "t-vbit"),
        stock_file("j"),
    ));
    let mut p = line_contour(Some(2.5), 1.0, false, "t-vbit");
    p.base.thickness = 8.0;
    all.push(("contour-v-bit-open-line-start-depth", p, stock_file("j")));
    all.push((
        "contour-through-tabs-and-a-part-too-small-for-them",
        with_shapes(
            tabbed_through(outside),
            vec![shape(
                2,
                crate::geom::fixtures::rect(51.0, 25.0, 55.0, 29.0),
            )],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    let mut p = contour(
        contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
        &[0],
        18.0,
    );
    square_hole(&mut p, 2.0);
    all.push((
        "contour-outside-hole-too-small-to-enter",
        p,
        stock_file("j"),
    ));
    all.push((
        "contour-inside-neck-too-narrow-to-enter",
        with_shapes(
            contour(
                contour_task(inside, Some(3.0), 0.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![neck()],
            &[2],
        ),
        stock_file("j"),
    ));
    let mut p = contour(
        contour_task(outside, Some(3.0), 0.0, true, "t-endmill"),
        &[0, 1],
        18.0,
    );
    p.setup.finish_allowance = 0.0;
    all.push(("contour-outside-no-finish", p, stock_file("j")));
    // 5 mm wide: room for the end mill, and none for it a finishing
    // allowance further in.
    let mut p = with_shapes(
        contour(
            contour_task(inside, Some(3.0), 1.0, false, "t-endmill"),
            &[],
            18.0,
        ),
        vec![shape(
            2,
            crate::geom::fixtures::rect(10.0, 30.0, 40.0, 35.0),
        )],
        &[2],
    );
    p.setup.finish_allowance = 1.0;
    all.push((
        "contour-inside-no-room-for-the-finishing-pass",
        p,
        stock_file("j"),
    ));
    // 3.5 mm from the rectangle: room for the end mill to pass, and none
    // for it a finishing allowance further out.
    let mut p = with_shapes(
        contour(
            contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
            &[],
            18.0,
        ),
        vec![shape(2, crate::geom::fixtures::rect(38.5, 5.0, 50.0, 25.0))],
        &[0, 2],
    );
    p.setup.finish_allowance = 1.0;
    all.push((
        "contour-outside-finishing-pass-would-close-the-way",
        p,
        stock_file("j"),
    ));
    let mut p = contour(
        contour_task(outside, Some(6.0), 0.0, false, "t-endmill"),
        &[0],
        18.0,
    );
    p.tools[0].flute_length = Some(5.0);
    all.push(("contour-deeper-than-the-flutes", p, stock_file("j")));
    all.push((
        "contour-tool-missing",
        contour(
            contour_task(outside, Some(2.0), 0.0, false, "t-gone"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    let mut p = engraving(on, Some(3.0), 0.0, false);
    p.tools[1].diameter = 3.0;
    all.push(("contour-v-bit-deeper-than-its-cone", p, stock_file("j")));
    all.push((
        "contour-shapes-too-close",
        with_shapes(
            contour(
                contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![squeezed()],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-too-wide-to-run-inside",
        with_shapes(
            contour(
                contour_task(inside, Some(1.0), 0.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![strip()],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-starts-below-its-depth",
        contour(
            contour_task(outside, Some(2.0), 3.0, false, "t-endmill"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-deeper-than-the-stock",
        contour(
            contour_task(outside, Some(20.0), 0.0, false, "t-endmill"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-through-with-tabs",
        engraving(on, None, 0.0, true),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-deeper-than-the-stock",
        engraving(on, Some(20.0), 0.0, false),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-to-a-depth-with-tabs",
        engraving(on, Some(2.0), 0.0, true),
        stock_file("j"),
    ));
    // Through with tabs, on one part too small for any.
    all.push((
        "contour-through-tabs-on-a-part-too-small-for-them",
        with_shapes(
            tabbed_through(outside),
            vec![shape(
                2,
                crate::geom::fixtures::rect(51.0, 25.0, 55.0, 29.0),
            )],
            &[2],
        ),
        stock_file("j"),
    ));
    // Tabs no thicker than half of what is cut: 1.5 mm deep, and 1 mm
    // left to cut through below a start 5 mm down.
    all.push((
        "contour-shallow-cut-with-thinner-tabs",
        contour(
            contour_task(outside, Some(1.5), 0.0, true, "t-endmill"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-through-from-a-deep-start-with-thinner-tabs",
        contour(
            contour_task(outside, None, 5.0, true, "t-endmill"),
            &[0],
            6.0,
        ),
        stock_file("j"),
    ));

    // Chamfers: a V-bit and a corner-rounding bit, outside and inside,
    // from the surface and from a start depth, in one layer and in
    // several.
    let chamfer = |task: Task, ids: &[u32]| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p
    };
    let with_fillet = |mut p: Project| {
        p.tools.push(crate::tools::fixtures::fillet_bit());
        p
    };
    all.push((
        "chamfer-v-bit-outside-two-shapes",
        chamfer(chamfer_task(outside, 1.5, 0.0, "t-vbit"), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "chamfer-v-bit-outside-start-depth-two-shapes",
        chamfer(chamfer_task(outside, 1.0, 2.0, "t-vbit"), &[0, 1]),
        stock_file("j"),
    ));
    let mut p = chamfer(chamfer_task(inside, 4.0, 0.0, "t-vbit"), &[0]);
    p.tools[1].flute_length = Some(5.0);
    p.tools.push(wide_v_bit());
    all.push(("chamfer-v-bit-inside-in-layers", p, stock_file("j")));
    let mut p = chamfer(chamfer_task(outside, 2.0, 1.0, "t-vbit"), &[0]);
    p.tools[1].diameter = 3.175;
    p.tools[1].tip_angle = Some(90.0);
    p.tools[1].flute_length = Some(1.54);
    // Necked to 4 mm: its 6 mm shank from where the flutes end, 1.54 mm
    // above a tip 3.2 mm deep, would truly meet the material beside the
    // bevel, as the simulation says. The shoulder is in no file's text.
    p.tools[1].shoulder_length = Some(4.0);
    all.push((
        "chamfer-small-v-bit-in-layers-start-depth",
        p,
        stock_file("j"),
    ));
    let mut p = chamfer(chamfer_task(outside, 1.5, 0.0, "t-vbit"), &[0]);
    if let Task::Chamfer { tip_clearance, .. } = &mut p.steps[0].task {
        *tip_clearance = 0.5;
    }
    all.push(("chamfer-v-bit-tip-clearance", p, stock_file("j")));
    all.push((
        "chamfer-rounding-inside-start-depth",
        with_fillet(chamfer(chamfer_task(inside, 0.5, 2.0, "t-fillet"), &[0])),
        stock_file("j"),
    ));
    all.push((
        "chamfer-rounding-outside-circle",
        with_shapes(
            with_fillet(chamfer(chamfer_task(outside, 0.5, 0.0, "t-fillet"), &[])),
            vec![round_shape(2, [30.0, 20.0], 20.0)],
            &[2],
        ),
        stock_file("j"),
    ));
    let mut p = chamfer(chamfer_task(outside, 3.0, 0.0, "t-vbit"), &[0]);
    p.base.thickness = 2.0;
    all.push(("chamfer-deeper-than-the-stock", p, stock_file("j")));
    all.push((
        "chamfer-v-bit-inside-a-narrow-shape-in-layers",
        chamfer(chamfer_task(inside, 6.0, 0.0, "t-vbit"), &[1]),
        stock_file("j"),
    ));
    let mut p = with_shapes(
        chamfer(chamfer_task(outside, 6.0, 0.0, "t-vbit"), &[]),
        vec![strip()],
        &[2],
    );
    p.tools[1].flute_length = Some(5.0);
    all.push(("chamfer-bevel-wider-than-the-shape", p, stock_file("j")));
    all.push((
        "chamfer-rounding-inside-a-shape-too-small",
        with_shapes(
            with_fillet(chamfer(chamfer_task(inside, 0.5, 0.0, "t-fillet"), &[])),
            vec![strip()],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "chamfer-with-an-end-mill",
        chamfer(chamfer_task(outside, 1.0, 0.0, "t-endmill"), &[0]),
        stock_file("j"),
    ));
    let mut p = with_fillet(chamfer(chamfer_task(outside, 0.5, 0.0, "t-fillet"), &[0]));
    p.tools[2].corner_radius = None;
    all.push((
        "chamfer-rounding-bit-without-a-corner-radius",
        p,
        stock_file("j"),
    ));

    // Drillings: a drill and an end mill, through the stock and to a
    // depth, from the surface and from a start depth, with and without
    // a wait between pecks.
    let (point_depth, full_width) = (DrillDepth::Point, DrillDepth::FullWidth);
    all.push((
        "drill-through",
        golden_drilling(None, point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-depth-of-the-point",
        golden_drilling(Some(5.0), point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-depth-of-the-full-width-wait",
        golden_drilling(Some(5.0), full_width, 0.0, 1, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-start-depth-wait",
        golden_drilling(Some(6.0), point_depth, 2.0, 2, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-through-start-depth",
        golden_drilling(None, point_depth, 3.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-end-mill-start-depth-wait",
        golden_drilling(Some(5.0), point_depth, 1.5, 2, "t-endmill"),
        stock_file("j"),
    ));
    all.push((
        "drill-end-mill-through",
        golden_drilling(None, full_width, 0.0, 0, "t-endmill"),
        stock_file("j"),
    ));
    all.push((
        "drill-shallower-than-the-point",
        golden_drilling(Some(0.5), point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-shapes-not-drawn-as-drilled",
        with_shapes(
            golden_drilling(Some(4.0), point_depth, 0.0, 0, "t-drill"),
            vec![
                round_shape(13, [20.0, 32.0], 5.0),
                shape(
                    15,
                    vec![
                        [10.0, 10.0],
                        [30.0, 10.0],
                        [30.0, 14.0],
                        [14.0, 14.0],
                        [14.0, 26.0],
                        [30.0, 26.0],
                        [30.0, 30.0],
                        [10.0, 30.0],
                    ],
                ),
                DesignRegion {
                    holes: vec![crate::geom::fixtures::rect_cw(20.0, 15.0, 30.0, 25.0)],
                    ..shape(16, crate::geom::fixtures::rect(10.0, 10.0, 40.0, 30.0))
                },
                round_shape(17, [50.0, 30.0], 6.0),
                round_shape(18, [52.0, 20.0], 6.0),
                round_shape(19, [55.0, 20.0], 6.0),
            ],
            &[0, 10, 11, 12, 13, 15, 16, 17, 18, 19],
        ),
        stock_file("j"),
    ));
    let mut p = golden_drilling(Some(9.0), point_depth, 6.0, 0, "t-drill");
    p.base.thickness = 12.0;
    p.tools[2].flute_length = Some(5.0);
    p.tools[2].shank_diameter = 3.175;
    all.push(("drill-shank-below-the-surface", p, stock_file("j")));
    let mut p = golden_drilling(Some(9.0), point_depth, 0.0, 0, "t-drill");
    p.base.thickness = 12.0;
    p.tools[2].flute_length = Some(5.0);
    all.push(("drill-cutting-edges-too-short", p, stock_file("j")));
    let mut p = golden_drilling(Some(9.0), point_depth, 0.0, 0, "t-drill");
    p.base.thickness = 12.0;
    p.tools[2].flute_length = None;
    p.tools[2].shoulder_length = Some(6.0);
    p.tools[2].shank_diameter = 3.175;
    all.push(("drill-shank-into-the-hole", p, stock_file("j")));
    all.push((
        "drill-point-out-of-the-stock",
        golden_drilling(Some(7.5), full_width, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-starts-below-its-point",
        golden_drilling(Some(3.0), point_depth, 3.5, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-as-deep-as-the-stock",
        golden_drilling(Some(8.0), point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));

    // Facings: the whole stock and the rectangle round shapes, from
    // above the surface and from a start depth, and from the list.
    let facing = |task: Task, ids: &[u32]| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p
    };
    all.push((
        "facing-whole-stock-from-above",
        facing(facing_task(1.0, 0.5, 0.0, 0.0, raster, longer), &[]),
        stock_file("j"),
    ));
    all.push((
        "facing-shapes-in-rings-with-a-margin",
        facing(facing_task(0.0, 1.0, 0.0, 3.0, offset, longer), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "facing-start-depth-along-x",
        facing(
            facing_task(0.0, 2.0, 1.0, 2.0, raster, PassDirection::X),
            &[0],
        ),
        stock_file("j"),
    ));
    all.push((
        "facing-ends-above-the-surface",
        facing(
            facing_task(3.0, -1.0, 0.0, 1.0, raster, PassDirection::Y),
            &[0, 1],
        ),
        stock_file("j"),
    ));
    all.push((
        "facing-from-the-list-after-a-glue-up",
        faced_after_glue(),
        stock_file("trim"),
    ));
    all.push((
        "facing-from-the-list-as-measured",
        faced_after_glue(),
        Golden::File("trim", Part::Pocket, Some(2.5)),
    ));
    all.push((
        "facing-from-a-start-depth-and-above",
        facing(facing_task(1.0, 2.0, 1.0, 0.0, raster, longer), &[0]),
        stock_file("j"),
    ));
    all.push((
        "facing-nothing-to-face",
        facing(facing_task(0.0, 0.0, 0.0, 0.0, raster, longer), &[0]),
        stock_file("j"),
    ));
    all.push((
        "facing-as-deep-as-the-stock",
        facing(facing_task(0.0, 18.0, 0.0, 0.0, raster, longer), &[0]),
        stock_file("j"),
    ));
    let mut p = facing(facing_task(0.0, 0.0, 0.0, 0.0, raster, longer), &[0]);
    if let Task::Facing { above_auto, .. } = &mut p.steps[0].task {
        *above_auto = true;
    }
    all.push((
        "facing-from-the-list-with-nothing-glued",
        p,
        stock_file("j"),
    ));

    // V-carve inlays, both files: with an end mill, two or none, with
    // relief, cut out of a larger board, into a lower surface.
    all.push(("vcarve-pocket", vcarve_project(true), stock_file("j")));
    all.push(("vcarve-plug", vcarve_project(true), second_file("j")));
    all.push(("vcarve-plug-holder-set", held(vcarve_project(true)), second_file("j")));
    all.push((
        "vcarve-v-bit-alone-pocket",
        vcarve_project(false),
        stock_file("j"),
    ));
    all.push((
        "vcarve-v-bit-alone-plug",
        vcarve_project(false),
        second_file("j"),
    ));
    let mut p = with_big(vcarve_project(true));
    set_clearing(&mut p, &two);
    all.push(("vcarve-two-end-mills-pocket", p.clone(), stock_file("j")));
    all.push(("vcarve-two-end-mills-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { relief, tuning, .. } = &mut p.steps[0].task {
        *relief = true;
        tuning.floor_ridge = 0.05;
        tuning.relief_keep = 0.3;
    }
    all.push((
        "vcarve-fine-floor-relief-pocket",
        p.clone(),
        stock_file("j"),
    ));
    all.push(("vcarve-fine-floor-relief-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    set_cut_out(&mut p, true, true);
    all.push(("vcarve-cut-out-tabs-plug", p, second_file("j")));
    let mut p = with_big(vcarve_project(true));
    set_cut_out(&mut p, true, false);
    p.steps[0].cut_out_tool_id = Some("t-big".into());
    all.push(("vcarve-cut-out-by-a-chosen-tool-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    p.base.thickness = 12.0;
    set_inlay_start(&mut p, 3.0);
    all.push(("vcarve-start-depth-pocket", p.clone(), stock_file("j")));
    all.push(("vcarve-start-depth-plug", p, second_file("j")));
    let p = with_shapes(
        vcarve_project(true),
        vec![
            shape(2, crate::geom::fixtures::rect(8.0, 30.0, 32.0, 32.0)),
            round_shape(3, [53.0, 30.0], 8.0),
        ],
        &[0, 1, 2, 3],
    );
    all.push(("vcarve-narrow-and-round-pocket", p.clone(), stock_file("j")));
    all.push(("vcarve-narrow-and-round-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { vbit_tool_id, .. } = &mut p.steps[0].task {
        *vbit_tool_id = None;
    }
    all.push(("vcarve-no-v-bit", p, stock_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { plug_margin, .. } = &mut p.steps[0].task {
        *plug_margin = 0.5;
    }
    all.push(("vcarve-plug-margin-too-small", p, second_file("j")));
    // The large end mill clears a round floor all but whole.
    let mut p = with_shapes(
        with_big(vcarve_project(true)),
        vec![round_shape(2, [30.0, 20.0], 24.0)],
        &[2],
    );
    set_clearing(&mut p, &two);
    all.push((
        "vcarve-round-two-end-mills-pocket",
        p.clone(),
        stock_file("j"),
    ));
    all.push(("vcarve-round-two-end-mills-plug", p, second_file("j")));
    let mut p = vcarve_project(false);
    set_cut_out(&mut p, true, false);
    all.push(("vcarve-cut-out-without-an-end-mill", p, second_file("j")));
    let mut p = vcarve_project(true);
    p.tools[0].flute_length = Some(1.0);
    all.push(("vcarve-deeper-than-the-flutes", p, stock_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { plug_thickness, .. } = &mut p.steps[0].task {
        *plug_thickness = 3.0;
    }
    all.push(("vcarve-plug-board-too-thin", p, second_file("j")));
    // The small end mill takes only the corners of a large floor.
    let mut p = with_shapes(
        with_big(vcarve_project(true)),
        vec![shape(2, crate::geom::fixtures::rect(5.0, 5.0, 55.0, 35.0))],
        &[2],
    );
    set_clearing(&mut p, &two);
    all.push((
        "vcarve-large-floor-two-end-mills-pocket",
        p,
        stock_file("j"),
    ));
    let mut p = with_big(vcarve_project(true));
    set_cut_out(&mut p, true, false);
    p.steps[0].cut_out_tool_id = Some("t-big".into());
    p.tools[2].flute_length = Some(3.0);
    all.push(("vcarve-cut-out-tool-too-short", p, second_file("j")));
    let mut p = vcarve_project(true);
    p.tools[1].diameter = 2.0;
    all.push(("vcarve-v-bit-too-narrow-for-the-depth", p, stock_file("j")));

    // Flat inlays, both files: loose inserts cut by one end mill or
    // mirrored after a longer one, with and without tabs; one plug on a
    // backer, cut out of a larger board or not; into a lower surface.
    let set_tabs = |p: &mut Project, on: bool| {
        if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
            *tabs = on;
        }
    };
    let backer = || {
        let mut p = project();
        if let Task::Flat { insert_style, .. } = &mut p.steps[0].task {
            *insert_style = InsertStyle::Backer;
        }
        p
    };
    all.push(("flat-loose-pocket", project(), stock_file("j")));
    all.push(("flat-loose-insert", project(), second_file("j")));
    let mut p = project();
    set_tabs(&mut p, true);
    square_hole(&mut p, 10.0);
    all.push(("flat-loose-tabs-hole-pocket", p.clone(), stock_file("j")));
    all.push(("flat-loose-tabs-hole-insert", p, second_file("j")));
    all.push((
        "flat-loose-mirrored-pocket",
        short_and_long(),
        stock_file("j"),
    ));
    all.push((
        "flat-loose-mirrored-insert",
        short_and_long(),
        second_file("j"),
    ));
    let mut p = short_and_long();
    set_tabs(&mut p, true);
    all.push(("flat-loose-mirrored-tabs-insert", p, second_file("j")));
    let mut p = project();
    p.base.thickness = 12.0;
    set_inlay_start(&mut p, 2.5);
    all.push(("flat-loose-start-depth-pocket", p, stock_file("j")));
    all.push(("flat-backer-pocket", backer(), stock_file("j")));
    all.push(("flat-backer-plug", backer(), second_file("j")));
    let mut p = backer();
    set_cut_out(&mut p, true, true);
    all.push(("flat-backer-cut-out-tabs-plug", p, second_file("j")));
    let mut p = with_big(backer());
    set_clearing(&mut p, &two);
    set_cut_out(&mut p, true, false);
    all.push((
        "flat-backer-two-end-mills-pocket",
        p.clone(),
        stock_file("j"),
    ));
    all.push((
        "flat-backer-two-end-mills-cut-out-plug",
        p,
        second_file("j"),
    ));
    let mut p = backer();
    p.base.thickness = 12.0;
    set_inlay_start(&mut p, 2.0);
    all.push(("flat-backer-start-depth-pocket", p.clone(), stock_file("j")));
    all.push(("flat-backer-start-depth-plug", p, second_file("j")));
    let mut p = project();
    if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
        *insert_margin = 2.0;
    }
    all.push(("flat-insert-margin-too-small", p, second_file("j")));
    all.push((
        "flat-backer-shape-narrower-than-the-tool-plug",
        with_shapes(backer(), vec![squeezed()], &[0, 1, 2]),
        second_file("j"),
    ));
    all.push((
        "flat-backer-shapes-too-close",
        with_shapes(
            backer(),
            vec![shape(2, crate::geom::fixtures::rect(36.0, 5.0, 46.0, 25.0))],
            &[0, 2],
        ),
        second_file("j"),
    ));
    let mut p = with_big(backer());
    set_cut_out(&mut p, true, true);
    p.steps[0].cut_out_tool_id = Some("t-big".into());
    all.push((
        "flat-backer-cut-out-by-a-wider-tool-plug",
        p,
        second_file("j"),
    ));
    let mut p = project();
    if let Task::Flat {
        insert_thickness, ..
    } = &mut p.steps[0].task
    {
        *insert_thickness = 1.5;
    }
    all.push(("flat-insert-thinner-than-the-pocket", p, second_file("j")));
    let mut p = project();
    p.tools[0].flute_length = Some(3.0);
    all.push((
        "flat-loose-end-mill-too-short-for-the-inserts",
        p,
        second_file("j"),
    ));
    let mut p = project();
    p.base.thickness = 4.0;
    set_inlay_start(&mut p, 2.5);
    all.push(("flat-start-depth-through-the-board", p, stock_file("j")));
    let apart = || shape(2, crate::geom::fixtures::rect(36.0, 5.0, 46.0, 25.0));
    all.push((
        "flat-loose-inserts-too-close",
        with_shapes(project(), vec![apart()], &[0, 2]),
        second_file("j"),
    ));
    all.push((
        "flat-loose-mirrored-inserts-too-close",
        with_shapes(short_and_long(), vec![apart()], &[0, 2]),
        second_file("j"),
    ));
    let mut p = project();
    if let Task::Flat { pocket_depth, .. } = &mut p.steps[0].task {
        *pocket_depth = 18.0;
    }
    all.push(("flat-pocket-as-deep-as-the-stock", p, stock_file("j")));

    // Files of several steps.
    all.push((
        "joined-pocket-contour-chamfer",
        three_ops(),
        Golden::Joined(&["j", "c", "v"]),
    ));
    all.push((
        "joined-pocket-contour-chamfer-holder-set",
        held(three_ops()),
        Golden::Joined(&["j", "c", "v"]),
    ));
    all.push((
        "joined-chamfer-then-pocket",
        three_ops(),
        Golden::Joined(&["v", "j"]),
    ));
    let mut p = three_ops();
    p.tool_numbers = [("t-vbit".to_string(), 4), ("t-endmill".to_string(), 2)].into();
    all.push(("joined-numbered-tools", p, Golden::Joined(&["j", "c", "v"])));
    let mut p = three_ops();
    p.steps[2].task = facing_task(4.0, 0.0, 0.0, 3.0, raster, longer);
    all.push((
        "joined-facing-above-after-a-pocket",
        p,
        Golden::Joined(&["j", "v"]),
    ));
    let mut p = golden_drilling(Some(3.0), point_depth, 0.0, 1, "t-endmill");
    let drilled = golden_drilling(Some(5.0), point_depth, 0.0, 2, "t-drill")
        .steps
        .remove(0);
    p.steps.push(Step {
        id: "k".into(),
        ..drilled
    });
    all.push(("joined-two-drillings", p, Golden::Joined(&["j", "k"])));
    let mut p = vcarve_project(true);
    let recess = another_step(
        &p,
        "k",
        "Recess",
        pocket_task(1.5, 0.0, offset, longer, &one),
    );
    p.steps.push(Step {
        region_ids: vec![1],
        ..recess
    });
    all.push((
        "joined-pocket-and-v-carve-pocket",
        p,
        Golden::Joined(&["k", "j"]),
    ));
    let mut p = three_ops();
    p.steps[2].task = chamfer_task(inside, 1.0, 0.0, "t-endmill");
    all.push(("joined-with-a-step-refused", p, Golden::Joined(&["j", "v"])));
    all.push(("joined-of-nothing", three_ops(), Golden::Joined(&[])));
    let mut p = three_ops();
    p.steps[1].cut_overrides.insert(
        "t-endmill".into(),
        crate::project::CutOverride {
            rpm: Some(10000),
            ..Default::default()
        },
    );
    all.push((
        "joined-one-tool-at-another-speed",
        p,
        Golden::Joined(&["j", "c"]),
    ));
    let mut p = three_ops();
    p.steps[2].task = facing_task(4.0, 0.0, 0.0, 3.0, raster, longer);
    all.push((
        "joined-facing-above-after-two-steps",
        p,
        Golden::Joined(&["j", "c", "v"]),
    ));

    // A project as the app writes it, every file of it.
    let fixture = crate::project::project_from_file_json(include_str!(
        "../../../tests/fixtures/project-v4.json"
    ))
    .unwrap();
    all.push((
        "fixture-v4-vcarve-pocket",
        fixture.clone(),
        stock_file("j1"),
    ));
    all.push(("fixture-v4-vcarve-plug", fixture.clone(), second_file("j1")));
    all.push((
        "fixture-v4-flat-backer-pocket",
        fixture.clone(),
        stock_file("j2"),
    ));
    all.push((
        "fixture-v4-flat-backer-plug",
        fixture.clone(),
        second_file("j2"),
    ));
    // With the rows its tools lack for its stock and its plug's material.
    let mut fixture = fixture;
    for tool in &mut fixture.tools {
        let mut row = CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0);
        if tool.kind == ToolKind::FlatEnd {
            row = tool.cutting[0].clone();
            row.material = Material::SOFTWOOD;
        }
        tool.cutting.push(row);
    }
    all.push((
        "fixture-v4-with-rows-vcarve-pocket",
        fixture.clone(),
        stock_file("j1"),
    ));
    all.push((
        "fixture-v4-with-rows-vcarve-plug",
        fixture.clone(),
        second_file("j1"),
    ));
    all.push((
        "fixture-v4-with-rows-flat-backer-plug",
        fixture,
        second_file("j2"),
    ));

    // Steps that have no file.
    all.push(("glue-up-by-hand", faced_after_glue(), stock_file("glue")));
    all.push(("no-such-step", project(), stock_file("gone")));

    // Pockets tied to the model: a counterbore and the hole through its
    // floor, three heights with two end mills, an open area run to the
    // stock's edge, material left above the floors; a part's outline
    // with a ring round it, with one level picked, with a level typed
    // deeper than the part has it; and a shape the part has lost.
    all.push((
        "tied-pocket-counterbore-and-the-hole-through-it",
        on_a_part(vec![tied_pocket("p", vec![12, 11], &["t-endmill"])]),
        stock_file("p"),
    ));
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
    tie_of(&mut p, "p").margin = 0.0;
    all.push(("tied-pocket-two-end-mills-three-heights", p, stock_file("p")));
    all.push((
        "tied-pocket-open-area-to-the-stocks-edge",
        on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]),
        stock_file("p"),
    ));
    let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
    tie_of(&mut p, "p").leave = 0.5;
    all.push(("tied-pocket-left-above-the-floors", p, stock_file("p")));
    let (mut p, outline, rebate, _, _) = rebated_pocketed();
    tie_of(&mut p, "p").margin = 6.0;
    p.validate().unwrap();
    all.push(("tied-pocket-outline-with-a-ring-round-it", p.clone(), stock_file("p")));
    tie_of(&mut p, "p").levels = [(outline, vec![rebate])].into();
    p.validate().unwrap();
    all.push(("tied-pocket-outline-one-level-picked", p, stock_file("p")));
    let (mut nested, _) = three_deep();
    let typed = nested.pocket("p", &[], &[(9.0, None, Some(4.0))]);
    nested.p.steps = vec![typed];
    nested.p.validate().unwrap();
    all.push(("tied-pocket-outline-level-typed-deeper", nested.p, stock_file("p")));
    all.push((
        "tied-pocket-shape-lost",
        crate::project::tests::sample_with_model_shapes(),
        stock_file("m-lost"),
    ));

    // Contours tied to the model: the part's outline through with tabs
    // and an area inside it to its floor, an area alone, the outline to a
    // depth typed; and drawn and tied shapes in one.
    all.push((
        "tied-contour-outline-through-tabs-and-an-area",
        on_a_part(vec![tied_contour("c", vec![13, 11], true)]),
        stock_file("c"),
    ));
    all.push((
        "tied-contour-area-to-its-floor",
        on_a_part(vec![tied_contour("c", vec![11], false)]),
        stock_file("c"),
    ));
    let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
    tie_of(&mut p, "c").depths = [(13, 6.0)].into();
    all.push(("tied-contour-outline-to-a-depth-typed", p, stock_file("c")));
    let mut p = crate::project::tests::sample_with_model_shapes();
    p.steps.iter_mut().find(|s| s.id == "m-contour").unwrap().region_ids.push(0);
    all.push(("tied-contour-drawn-and-tied-shapes", p, stock_file("m-contour")));

    // Chamfers, drillings and a thread tied to the model, their round
    // holes drawn again by `round_shape`.
    let holes_and_edges = |steps: Vec<Step>| {
        let mut p = with_holes_and_edges(steps);
        golden_round(&mut p, HOLES_AND_EDGES);
        p
    };
    all.push((
        "tied-chamfer-modelled-bevels",
        holes_and_edges(vec![tied_chamfer("c", vec![31, 33], "t-v90")]),
        stock_file("c"),
    ));
    let mut p = with_plain_edges(vec![tied_chamfer("c", vec![42], "t-v90")]);
    golden_round(&mut p, HOLES_AND_EDGES);
    golden_round(&mut p, &[(40, [25.0, 18.0], 3.175), (41, [25.0, 18.0], 3.175), (46, [15.0, 12.0], 3.0)]);
    tie_of(&mut p, "c").widths = [(42, 1.2)].into();
    all.push(("tied-chamfer-plain-edge-width-typed", p, stock_file("c")));
    all.push((
        "tied-drill-through-a-counterbores-floor",
        holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]),
        stock_file("d"),
    ));
    let mut p = holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    tie_of(&mut p, "d").leave = 0.3;
    all.push(("tied-drill-blind-to-its-point", p, stock_file("d")));
    all.push((
        "tied-drill-flat-floor-end-mill",
        holes_and_edges(vec![tied_drilling("d", vec![30], "t-endmill")]),
        stock_file("d"),
    ));
    let mut p = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], false)]);
    golden_round(&mut p, HOLES_AND_EDGES);
    golden_round(&mut p, &[(40, [25.0, 10.0], 3.3), (41, [35.0, 18.0], 3.3), (42, [40.0, 10.0], 3.3)]);
    all.push(("tied-thread-flat-through-and-pointed-holes", p, stock_file("t")));

    // Pockets down to the part, with the part at hand: one end mill
    // over two hollows, two with an allowance, from a start below the
    // surface, held to a sloped face, raster, a part turned off the
    // square; only what is left after a wider step, in the list and by
    // itself; and refused without its part and with a bit too short.
    use down_to_the_part::{down, down_placed, on_faces, then_narrow, to, two_hollows};
    use crate::model::fixtures::{counterbore, drafted_pocket, plate_with_pocket, pocket_with_fillet};
    let given = |made: (Project, Parts), part: Vec<crate::model::Triangle>, step: &'static str| {
        (made.0, Golden::Given(step, part))
    };
    let (p, golden) = given(down(&two_hollows(), 10.0, &["t-endmill"], to(0.0)), two_hollows(), "p");
    all.push(("down-to-the-part-one-tool-two-hollows", p, golden));
    let (p, golden) = given(
        down(&plate_with_pocket(), 12.0, &["t-six", "t-endmill"], to(0.4)),
        plate_with_pocket(),
        "p",
    );
    all.push(("down-to-the-part-two-tools-an-allowance", p, golden));
    let start = crate::project::ToModel { start: 3.0, ..to(0.0) };
    let (p, golden) = given(down(&drafted_pocket(), 12.0, &["t-six", "t-endmill"], start), drafted_pocket(), "p");
    all.push(("down-to-the-part-from-below-the-surface", p, golden));
    let (p, _, _, _) = on_faces(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
    all.push(("down-to-the-part-held-to-a-face", p, Golden::Given("p", pocket_with_fillet())));
    let (mut p, _) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
    if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
        *pattern = raster;
    }
    all.push(("down-to-the-part-raster", p, Golden::Given("p", plate_with_pocket())));
    let (mut p, _) = down_placed(&counterbore(false), placing(30.0, [28.0, 24.0]), 12.0, &["t-six"], to(0.0));
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (110.0, 110.0);
    all.push(("down-to-the-part-turned-off-the-square", p, Golden::Given("p", counterbore(false))));
    let (p, _) = down(&drafted_pocket(), 12.0, &["t-six"], to(0.0));
    let rest = then_narrow(&p, true, offset);
    all.push((
        "down-to-the-part-only-what-is-left-in-the-list",
        rest.clone(),
        Golden::Listed("q", Some(drafted_pocket())),
    ));
    all.push((
        "down-to-the-part-only-what-is-left-by-itself",
        rest,
        Golden::Given("q", drafted_pocket()),
    ));
    let p = crate::project::tests::sample_with_to_model();
    p.validate().unwrap();
    all.push(("down-to-the-part-without-its-part", p, stock_file("m-to-model")));
    let (mut p, _) = down(&two_hollows(), 10.0, &["t-endmill"], to(0.0));
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(3.0);
    all.push(("down-to-the-part-bit-too-short", p, Golden::Given("p", two_hollows())));

    // Drawn threads, their hole drawn by `round_shape`: right hand
    // blind in one pass, right through, left hand from below the
    // surface in passes and the last again, a small mill in many
    // passes, and one whose first pass would cut too deep.
    let round_hole = |mut p: Project| {
        golden_round(&mut p, &[(10, HOLE, 3.3)]);
        p
    };
    all.push((
        "thread-right-hand-blind-one-pass",
        round_hole(thread_project(Some(5.0), Hand::Right)),
        stock_file("j"),
    ));
    all.push((
        "thread-right-hand-right-through",
        round_hole(thread_project(None, Hand::Right)),
        stock_file("j"),
    ));
    let p = with_thread(tick(thread_project(Some(3.0), Hand::Left)), |t| {
        if let Task::Thread { start_depth, passes, spring, .. } = t {
            (*start_depth, *passes, *spring) = (2.0, Some(2), true);
        }
    });
    all.push(("thread-left-hand-below-the-surface-in-passes", round_hole(p), stock_file("j")));
    all.push((
        "thread-small-mill-in-eight-passes",
        round_hole(m8_with_a_small_mill(3.0, 8)),
        stock_file("j"),
    ));
    all.push((
        "thread-first-pass-too-deep-in-the-wall",
        round_hole(m8_with_a_small_mill(3.0, 2)),
        stock_file("j"),
    ));

    // A work origin moved: the stock's file and an insert board's with
    // Z0 on the bed, a plug's from its board's middle, a backer plug cut
    // out of a larger board, a file of several steps and a step tied to
    // the model.
    let [on_the_bed, middle, left_on_the_bed] = moved_origins();
    let from = |mut p: Project, origin: WorkOrigin| {
        p.base.origin = origin;
        p
    };
    all.push(("origin-flat-pocket-top-right-on-the-bed", from(project(), on_the_bed), stock_file("j")));
    all.push(("origin-flat-inserts-top-right-on-the-bed", from(project(), on_the_bed), second_file("j")));
    all.push(("origin-vcarve-plug-from-the-middle", from(vcarve_project(true), middle), second_file("j")));
    let mut p = backer();
    set_cut_out(&mut p, true, true);
    all.push(("origin-backer-plug-cut-out-top-right-on-the-bed", from(p, on_the_bed), second_file("j")));
    all.push((
        "origin-joined-left-middle-on-the-bed",
        from(three_ops(), left_on_the_bed),
        Golden::Joined(&["j", "c", "v"]),
    ));
    all.push((
        "origin-tied-pocket-top-right-on-the-bed",
        from(on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]), on_the_bed),
        stock_file("p"),
    ));

    // Short bits, made as the list gets to them on the stock: a pocket
    // with one after the outer pocket round it and alone; a contour
    // after a pocket all round it and beside material left on one side;
    // and a pocket on drawn shapes set to only what is left after a
    // wider one.
    let (mut nested, _) = Nested::with_short_mills();
    let outer = nested.pocket("outer", &[9.0], &[]);
    let inner = with_tools(nested.pocket("inner", &[6.0], &[]), &["t-short"]);
    nested.p.steps = vec![outer, inner.clone()];
    nested.p.validate().unwrap();
    all.push(("short-bit-pocket-after-the-outer", nested.p.clone(), Golden::Listed("inner", None)));
    nested.p.steps = vec![inner];
    nested.p.validate().unwrap();
    all.push(("short-bit-pocket-alone", nested.p, Golden::Listed("inner", None)));
    let mut p = drawn_board(&square_and_its_sides(outside));
    let cut = drawn_contour(&p, &[0], outside, Some(12.0), false);
    p.steps = vec![drawn_pocket(&p, "pocket", &[1], 8.0), cut.clone()];
    p.validate().unwrap();
    all.push(("short-bit-contour-after-a-pocket-all-round", p.clone(), Golden::Listed("c", None)));
    p.steps[0] = drawn_pocket(&p, "pocket", &[2], 8.0);
    p.validate().unwrap();
    all.push(("short-bit-contour-beside-material-left", p, Golden::Listed("c", None)));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &["t-big"]), &[0, 1]));
    let mut rest = another_step(&p, "k", "Rest", pocket_task(3.0, 0.0, offset, longer, &one));
    if let Task::Pocket { rest, .. } = &mut rest.task {
        *rest = true;
    }
    p.steps.push(rest);
    all.push(("rest-pocket-on-drawn-shapes-after-a-wider-one", p, Golden::Listed("k", None)));

    // Files of several steps that hold steps tied to the model.
    let mut p = holes_and_edges(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_chamfer("c", vec![31], "t-v90"),
    ]);
    tie_of(&mut p, "top").margin = 0.0;
    all.push(("joined-tied-pockets-and-a-tied-chamfer", p, Golden::Joined(&["top", "bore", "c"])));
    all.push((
        "joined-tied-pocket-and-tied-contour",
        on_a_part(vec![
            tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"]),
            tied_contour("c", vec![13, 11], true),
        ]),
        Golden::Joined(&["p", "c"]),
    ));
    all
}

/// The builds of `golden_builds` that are meant to be refused. Every
/// other one is meant to be built: one refused by a slip in its project,
/// a wrong id or a missing tool, would have its refusal hashed and guard
/// nothing.
const GOLDEN_REFUSALS: &[&str] = &[
    "pocket-too-narrow-for-tool",
    "pocket-only-an-open-line",
    "pocket-no-tool",
    "pocket-no-shapes",
    "pocket-starts-below-its-floor",
    "pocket-starts-below-the-stock",
    "pocket-has-no-second-part",
    "pocket-wider-than-the-machine-travels",
    "pocket-holder-cannot-reach-the-floor",
    "pocket-without-a-drawing",
    "pocket-deeper-than-the-flutes",
    "pocket-row-for-adaptive-clearing",
    "pocket-stepover-wider-than-the-tool",
    "pocket-faster-than-the-spindle",
    "contour-deeper-than-the-flutes",
    "contour-tool-missing",
    "contour-v-bit-deeper-than-its-cone",
    "contour-shapes-too-close",
    "contour-too-wide-to-run-inside",
    "contour-starts-below-its-depth",
    "contour-deeper-than-the-stock",
    "contour-v-bit-through-with-tabs",
    "contour-v-bit-deeper-than-the-stock",
    "contour-v-bit-to-a-depth-with-tabs",
    "chamfer-deeper-than-the-stock",
    "chamfer-bevel-wider-than-the-shape",
    "chamfer-rounding-inside-a-shape-too-small",
    "chamfer-with-an-end-mill",
    "chamfer-rounding-bit-without-a-corner-radius",
    "drill-cutting-edges-too-short",
    "drill-shank-into-the-hole",
    "drill-point-out-of-the-stock",
    "drill-starts-below-its-point",
    "drill-as-deep-as-the-stock",
    "facing-from-a-start-depth-and-above",
    "facing-nothing-to-face",
    "facing-as-deep-as-the-stock",
    "facing-from-the-list-with-nothing-glued",
    "vcarve-no-v-bit",
    "vcarve-plug-margin-too-small",
    "vcarve-cut-out-without-an-end-mill",
    "vcarve-deeper-than-the-flutes",
    "vcarve-plug-board-too-thin",
    "vcarve-cut-out-tool-too-short",
    "vcarve-v-bit-too-narrow-for-the-depth",
    "flat-insert-margin-too-small",
    "flat-backer-shapes-too-close",
    "flat-insert-thinner-than-the-pocket",
    "flat-loose-end-mill-too-short-for-the-inserts",
    "flat-start-depth-through-the-board",
    "flat-loose-inserts-too-close",
    "flat-loose-mirrored-inserts-too-close",
    "flat-pocket-as-deep-as-the-stock",
    "joined-with-a-step-refused",
    "joined-of-nothing",
    // The fixture as the app wrote it lacks rows for its V-bit and for
    // its plug's material; it is built with them below as well.
    "fixture-v4-vcarve-pocket",
    "fixture-v4-vcarve-plug",
    "fixture-v4-flat-backer-plug",
    "glue-up-by-hand",
    "no-such-step",
    "tied-pocket-shape-lost",
    "tied-contour-drawn-and-tied-shapes",
    "down-to-the-part-without-its-part",
    "down-to-the-part-bit-too-short",
    "thread-first-pass-too-deep-in-the-wall",
    "short-bit-pocket-alone",
    "short-bit-contour-beside-material-left",
];

/// Builds and simulates what a build of `golden_builds` asks for.
fn golden_made(project: &Project, golden: &Golden) -> Result<Preview, Vec<String>> {
    match golden {
        Golden::File(step, part, standing) => preview_with(project, step, *part, *standing),
        Golden::Joined(steps) => preview_combined(
            project,
            &steps.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        ),
        Golden::Given(step, part) => {
            preview_given(project, step, Part::Pocket, &golden_at_hand(project, part))
        }
        Golden::Listed(step, part) => {
            let parts = part.as_ref().map_or_else(Parts::none, |part| golden_at_hand(project, part));
            let cache = &mut crate::timeline::Cache::default();
            crate::timeline::listed_part_given(project, step, cache, &parts)
                .unwrap_or_else(|| panic!("{step} is not made by the list on the stock"))
                .map(preview_built)
        }
    }
}

/// A length or a depth, mm, to a ten-thousandth: what is drawn and
/// simulated does not hang on a number's last bits, which a machine's
/// library may make otherwise.
fn golden_mm(v: f64) -> String {
    let v = (v * 1e4).round() / 1e4;
    format!("{:.4}", if v == 0.0 { 0.0 } else { v })
}

fn golden_points(ring: &[Point]) -> String {
    ring.iter()
        .map(|q| format!("{},{}", golden_mm(q[0]), golden_mm(q[1])))
        .collect::<Vec<_>>()
        .join(" ")
}

fn golden_regions(regions: &[Region]) -> Vec<String> {
    regions
        .iter()
        .flat_map(|r| {
            std::iter::once(format!("outer {}", golden_points(&r.outer)))
                .chain(r.holes.iter().map(|h| format!("hole {}", golden_points(h))))
        })
        .collect()
}

/// Puts a part of a build's text: its heading after a group separator,
/// and each of its items ended by a record separator. No file, message
/// or number holds either character.
fn golden_put(out: &mut String, heading: &str, items: impl IntoIterator<Item = String>) {
    out.push('\u{1d}');
    out.push_str(heading);
    out.push('\n');
    for item in items {
        out.push_str(&item);
        out.push_str("\u{1e}\n");
    }
}

/// Everything a build gives, as text: the file's G-code as written, what
/// it says before cutting, its warnings and notes, the problems its
/// simulation finds, and the rest of what is built of it (its board, its
/// shapes as cut, the material it expects gone), in that order; or the
/// reasons it is refused. Its stats are left out, being worked out from
/// the G-code.
fn golden_text(made: &Result<Preview, Vec<String>>) -> String {
    let mut out = String::new();
    let (built, problems) = match made {
        Err(reasons) => {
            golden_put(&mut out, "refused", reasons.iter().cloned());
            return out;
        }
        Ok(preview) => (&preview.built, &preview.problems),
    };
    let mm = golden_mm;
    golden_put(
        &mut out,
        "file",
        [format!("{:?}", built.part), built.file_name.clone()],
    );
    golden_put(&mut out, "gcode", [built.gcode.clone()]);
    golden_put(&mut out, "before", built.before.iter().cloned());
    golden_put(&mut out, "warnings", built.warnings.iter().cloned());
    golden_put(&mut out, "notes", built.notes.iter().cloned());
    golden_put(
        &mut out,
        "problems",
        problems
            .iter()
            .map(|p| format!("{}: {}", p.line, p.message)),
    );
    let Stock {
        width,
        height,
        thickness,
        through,
    } = built.stock;
    golden_put(
        &mut out,
        "stock",
        [width, height, thickness, through].map(mm),
    );
    let corners = |b: [f64; 4]| b.map(mm).join(" ");
    golden_put(
        &mut out,
        "board",
        [
            format!("piece {}", built.piece.map_or("-".into(), corners)),
            format!("cut width {}", built.cut_width.map_or("-".into(), mm)),
            format!("shapes {}", built.shapes.map_or("-".into(), corners)),
            format!(
                "frame {}",
                built.frame.map_or("-".into(), |f| format!(
                    "{} {}",
                    mm(f.mirror_x),
                    mm(f.offset_y)
                ))
            ),
            format!(
                "origin {}",
                built.origin.map_or("-".into(), |o| golden_points(&[o]))
            ),
        ],
    );
    golden_put(
        &mut out,
        "flat fit",
        built.flat_fit.map(|f| {
            format!(
                "gap {} to {}, interference {}, proud {}, removed {}, added {}, as drawn {}, interferes {}",
                mm(f.gap_min),
                mm(f.gap_max),
                mm(f.interference_area),
                mm(f.proud),
                mm(f.removed_area),
                mm(f.added_area),
                f.as_drawn,
                f.interferes
            )
        }),
    );
    golden_put(
        &mut out,
        "cuttable",
        built.cuttable.iter().map(|r| golden_points(r)),
    );
    golden_put(
        &mut out,
        "narrow",
        built.narrow.iter().map(|s| golden_points(s)),
    );
    golden_put(&mut out, "pocket", golden_regions(&built.pocket));
    let mut gone = Vec::new();
    if let Some(g) = &built.gone {
        for (regions, width, depth) in &g.strips {
            gone.push(format!("strip {} wide, {} deep", mm(*width), mm(*depth)));
            gone.extend(golden_regions(regions));
        }
        for (regions, depth) in &g.areas {
            gone.push(format!("area {} deep", mm(*depth)));
            gone.extend(golden_regions(regions));
        }
        for (lines, width, depth) in &g.lines {
            gone.push(format!("lines {} wide, {} deep", mm(*width), mm(*depth)));
            gone.extend(lines.iter().map(|l| golden_points(l)));
        }
    }
    golden_put(&mut out, "gone", gone);
    out
}

/// SHA-256 of `data`, in hex. The crate has no hash of its own that
/// would do, and takes on no dependency for a test.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut k] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = k
                .wrapping_add(s1)
                .wrapping_add(choice)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            k = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (sum, v) in h.iter_mut().zip([a, b, c, d, e, f, g, k]) {
            *sum = sum.wrapping_add(v);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

#[test]
fn the_hash_the_files_are_held_by_is_sha_256() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    // 56 bytes: the length no longer fits in the block, and takes another.
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert_eq!(
        sha256_hex(&[b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

/// Where the hashes of the golden builds are kept.
fn gcode_hashes_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gcode-hashes.json")
}

/// The name of every build of `golden_builds` with its text, in the
/// order of the list. Built on several threads at once, each build being
/// a thing of its own. A build that panics has that for its text.
fn golden_texts() -> Vec<(&'static str, String)> {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    let builds = golden_builds();
    let next = AtomicUsize::new(0);
    let texts: Mutex<Vec<String>> = Mutex::new(vec![String::new(); builds.len()]);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            std::thread::Builder::new()
                .stack_size(32 << 20)
                .spawn_scoped(scope, || loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((_, project, golden)) = builds.get(i) else {
                        break;
                    };
                    let text = catch_unwind(AssertUnwindSafe(|| {
                        golden_text(&golden_made(project, golden))
                    }))
                    .unwrap_or_else(|_| "\u{1d}panicked\n".into());
                    texts.lock().unwrap()[i] = text;
                })
                .unwrap();
        }
    });
    let texts = texts.into_inner().unwrap();
    builds.iter().map(|(name, ..)| *name).zip(texts).collect()
}

/// With `GCODE_HASH_TEXTS` set to a name, writes the text of each build,
/// the one that is hashed, to a file of its own in
/// `target/gcode-hash-texts/<name>/`, emptied first so that no text of a
/// build that is gone is left there; set to 1, in `latest/`.
fn write_golden_texts(texts: &[(&str, String)]) {
    let Ok(asked) = std::env::var("GCODE_HASH_TEXTS") else {
        return;
    };
    let name = if asked.is_empty() || asked == "1" {
        "latest"
    } else {
        asked.as_str()
    };
    assert!(
        name.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        "GCODE_HASH_TEXTS names a folder under target/gcode-hash-texts/: letters, digits, - and _ only"
    );
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/gcode-hash-texts")
        .join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    for (name, text) in texts {
        std::fs::write(folder.join(format!("{name}.txt")), text).unwrap();
    }
}

/// The files of every kind of step on drawn shapes, and every file of
/// every inlay, are as they were: their G-code, what they say and the
/// rest of what is built, as `golden_text` gives it, by the hashes kept
/// in `tests/fixtures/gcode-hashes.json`.
#[test]
fn the_files_of_drawn_shapes_are_as_they_were() {
    let kept: std::collections::BTreeMap<String, String> = serde_json::from_str(
        &std::fs::read_to_string(gcode_hashes_file())
            .expect("tests/fixtures/gcode-hashes.json is there"),
    )
    .expect("tests/fixtures/gcode-hashes.json is a map of names to hashes");
    let texts = golden_texts();
    write_golden_texts(&texts);
    let mut names: Vec<&str> = texts.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), texts.len(), "two golden builds have one name");

    let mut wrong: Vec<String> = Vec::new();
    for refused in GOLDEN_REFUSALS {
        if !names.contains(refused) {
            wrong.push(format!("{refused}: said to be refused, but no such build"));
        }
    }
    for (name, text) in &texts {
        if text.starts_with("\u{1d}panicked") {
            wrong.push(format!("{name}: the build panicked"));
            continue;
        }
        // A build refused by a slip in its project would hold nothing.
        let refused = text.starts_with("\u{1d}refused\n");
        if refused != GOLDEN_REFUSALS.contains(name) {
            wrong.push(format!(
                "{name}: {}",
                if refused {
                    "refused, but meant to be built"
                } else {
                    "built, but meant to be refused"
                }
            ));
            continue;
        }
        match kept.get(*name) {
            None => wrong.push(format!("{name}: no hash is kept for it")),
            Some(hash) if *hash != sha256_hex(text.as_bytes()) => {
                wrong.push(format!("{name}: what it gives has changed"))
            }
            Some(_) => {}
        }
    }
    for name in kept.keys() {
        if !names.contains(&name.as_str()) {
            wrong.push(format!(
                "{name}: a hash is kept for it, but it is no longer built"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "The files of drawn shapes are not as they were:\n  {}\n\n\
         To see what changed, run `GCODE_HASH_TEXTS=after cargo test -p inlay-core \
         the_files_of_drawn_shapes`: it writes the text that is hashed, a file to a build, \
         into target/gcode-hash-texts/after/. Write the texts as they were the same way, \
         with `GCODE_HASH_TEXTS=before`, in a checkout of the last commit the test passed \
         on (`git worktree add ../before <commit>`; its texts land in its own target/), or \
         in this one before making the change; then compare the two folders. Only when the \
         change is meant, write the hashes anew with `cargo test -p inlay-core \
         write_gcode_hashes -- --ignored`, and say so in the commit.",
        wrong.join("\n  ")
    );
}

/// Writes `tests/fixtures/gcode-hashes.json` from the code as it is.
/// Run it only when a change to the files of drawn shapes is meant, and
/// then say so in the commit, with what changed and why:
/// `cargo test -p inlay-core write_gcode_hashes -- --ignored`.
#[test]
#[ignore]
fn write_gcode_hashes() {
    let texts = golden_texts();
    write_golden_texts(&texts);
    let mut json = String::from("{\n");
    for (i, (name, text)) in texts.iter().enumerate() {
        assert!(
            !text.starts_with("\u{1d}panicked"),
            "{name}: the build panicked"
        );
        assert_eq!(
            text.starts_with("\u{1d}refused\n"),
            GOLDEN_REFUSALS.contains(name),
            "{name}: refused where it is meant to be built, or the other way round"
        );
        json.push_str(&format!(
            "  {}: \"{}\"{}\n",
            serde_json::to_string(name).unwrap(),
            sha256_hex(text.as_bytes()),
            if i + 1 < texts.len() { "," } else { "" }
        ));
    }
    json.push_str("}\n");
    std::fs::write(gcode_hashes_file(), json).unwrap();
}

/// A chamfer or a drilling tied to the model is refused for what its
/// shapes cannot be, as `heights` says it.
#[test]
fn a_chamfer_or_a_drilling_tied_to_the_model_is_refused_for_what_its_shapes_cannot_be() {
    // What keeps it from being cut is said as `heights` says it, and
    // nothing is made. If this fails, a step with a lost shape is cut.
    let mut p = crate::project::tests::sample_with_model_shapes();
    p.steps.iter_mut().find(|s| s.id == "m-drill").unwrap().region_ids.push(16);
    let said = build(&p, "m-drill", Part::Pocket).unwrap_err();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("not in the part's new STEP file (shape 16)"));
    let ids = vec!["m-drill".to_string()];
    assert!(build_combined(&p, &ids).is_err());
}

// Drillings and chamfers tied to the model.

/// A drill of 3 mm with a point of 118 degrees: 0.901 mm long.
fn drill_point_3() -> f64 {
    1.5 / 59f64.to_radians().tan()
}

fn circle_ring(at: [f64; 2], diameter: f64) -> Vec<Point> {
    crate::geom::fixtures::circle(at[0], at[1], diameter / 2.0, 64)
}

/// A model's shape like `like`, as another of the same part or another.
fn another_shape(
    p: &mut Project,
    like: u32,
    id: u32,
    outer: Vec<Point>,
    change: impl FnOnce(&mut crate::project::Feature),
) {
    let mut shape = region_mut(p, like).clone();
    shape.id = id;
    shape.outer = outer;
    shape.holes.clear();
    let feature = shape.feature.as_mut().unwrap();
    feature.key = format!("shape@{id}");
    feature.hole = None;
    feature.edge = None;
    feature.open = None;
    change(feature);
    p.design.as_mut().unwrap().regions.push(shape);
}

/// `on_a_part`, with round holes and edges of every kind. Of the first
/// part: a hole 3 mm wide right through the counterbore's floor (12, at
/// 15, 12); a hole 3 mm wide from the part's top ending in a point
/// whose angle is a drill's of 118 degrees (14, at 35, 12; full width
/// to 2 mm above the stock's bottom); a hole 3 mm wide with a flat floor
/// at 4 (30, at 25, 18); the bevel round the part's top, 45 degrees, 1
/// mm wide, outside (15); a bevel of 45 degrees, 0.5 mm wide, round the
/// counterbore's rim, inside (31). Of the second, lifted part: a bevel
/// of 45 degrees, 1.5 mm wide, round a block on it, from 7.5 down to 6
/// (33). And the tools: the 3 mm drill, a V-bit of 90 degrees 6 mm
/// wide, one 12 mm wide, and a corner-rounding bit of 2 mm.
fn with_holes_and_edges(steps: Vec<Step>) -> Project {
    use crate::project::{EdgeShape, FeatureKind as Kind, HoleEnd, HoleShape};
    let mut p = on_a_part(steps);
    let hole = |diameter: f64, end: HoleEnd| HoleShape {
        diameter,
        end,
        angle: None,
        tip: None,
    };
    let bevel = |side: Side, width: f64| EdgeShape {
        side,
        width,
        angle: Some(45.0),
        radius: None,
        along: None,
    };
    region_mut(&mut p, 12).outer = circle_ring([15.0, 12.0], 3.0);
    region_mut(&mut p, 12).feature.as_mut().unwrap().hole = Some(hole(3.0, HoleEnd::Through));
    region_mut(&mut p, 14).outer = circle_ring([35.0, 12.0], 3.0);
    region_mut(&mut p, 14).feature.as_mut().unwrap().hole = Some(HoleShape {
        angle: Some(118.0),
        tip: Some(2.0 - drill_point_3()),
        ..hole(3.0, HoleEnd::Point)
    });
    another_shape(&mut p, 11, 30, circle_ring([25.0, 18.0], 3.175), |f| {
        f.floor = 4.0;
        f.hole = Some(hole(3.175, HoleEnd::Flat));
    });
    another_shape(&mut p, 11, 31, square_ring(10.0, 8.0, 20.0, 16.0), |f| {
        f.kind = Kind::Edge;
        f.floor = 5.5;
        f.edge = Some(bevel(Side::Inside, 0.5));
    });
    another_shape(&mut p, 15, 33, square_ring(52.0, 6.0, 68.0, 42.0), |f| {
        f.model = 2;
        f.top = Some(7.5);
        f.floor = 6.0;
        f.edge = Some(bevel(Side::Outside, 1.5));
    });
    region_mut(&mut p, 33).layer = 2;
    let v90 = |id: &str, diameter: f64| Tool {
        id: id.into(),
        tip_angle: Some(90.0),
        tip_diameter: Some(0.1),
        flute_length: Some(diameter / 2.0),
        shank_diameter: diameter,
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)],
        ..Tool::new(format!("90° V Ø{diameter}"), ToolKind::VBit, diameter)
    };
    p.tools[1].cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
    p.tools.push(twist_drill());
    p.tools.push(v90("t-v90", 6.0));
    p.tools.push(v90("t-v90-wide", 12.0));
    let mut round = crate::tools::fixtures::fillet_bit();
    round.id = "t-round2".into();
    round.name = "R2 corner rounding".into();
    round.corner_radius = Some(2.0);
    p.tools.push(round);
    p.tools.push(crate::tools::fixtures::fillet_bit());
    let steps = std::mem::take(&mut p.steps);
    p.validate().unwrap();
    p.steps = steps;
    p
}

fn tied_drilling(id: &str, shapes: Vec<u32>, tool: &str) -> Step {
    tied_step(
        id,
        shapes,
        Task::Drill {
            // Its typed numbers would drill 1 mm deep from the surface.
            depth: Some(1.0),
            depth_of: DrillDepth::Point,
            start_depth: 0.0,
            pause: 0,
            tool_id: Some(tool.into()),
        },
    )
}

fn tied_chamfer(id: &str, shapes: Vec<u32>, tool: &str) -> Step {
    tied_step(
        id,
        shapes,
        Task::Chamfer {
            // Its typed numbers would bevel 3 mm at the surface.
            side: Side::Outside,
            width: 3.0,
            start_depth: 0.0,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some(tool.into()),
        },
    )
}

/// The deepest and the shallowest a built file's cutting moves end at
/// over `at`, within `r` of it.
fn cut_over(built: &Built, at: [f64; 2], r: f64) -> (f64, f64) {
    ends(built)
        .iter()
        .filter(|q| distance([q[0], q[1]], at) <= r)
        .fold((0.0, f64::MIN), |(low, high), q| (low.min(q[2]), high.max(q[2])))
}

/// A hole right through the counterbore's floor is drilled from that
/// floor, right through and the drill's point past it; in the list
/// after the counterbore nothing goes into material, and without it the
/// simulation finds the material above. If this fails, the drill goes down
/// into standing material, stops short of the stock's bottom, or starts a
/// hole from the surface where the model has a counterbore.
#[test]
fn a_hole_right_through_a_counterbore_is_drilled_from_its_floor() {
    let p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]);
    let preview = preview(&p, "d", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    // From 5 mm down, the counterbore's floor, to 8 mm, the
    // stock's bottom, 0.2 past it and the point past that.
    let (low, high) = cut_over(built, [15.0, 12.0], 1e-6);
    let bottom = ((8.0 + 0.2 + drill_point_3()) * 1000.0 - 1e-6).ceil() / 1000.0;
    assert!((low + bottom).abs() < 1e-6, "{low}");
    assert!(high <= -5.0 + 1e-6, "{high}");
    assert!(ends(built).iter().all(|q| distance([q[0], q[1]], [15.0, 12.0]) < 1e-6));
    assert!((built.stock.through - (bottom - 8.0)).abs() < 1e-9);
    assert_eq!(
        built.before,
        [
            "Run this after the material above 5 mm is gone over shape 12, where it starts.",
            &format!("Put a spoilboard under the stock: the drill's point goes {} mm past its bottom.", num(((bottom - 8.0) * 100.0).round() / 100.0)),
        ]
    );
    // After the part's top and the counterbore, nothing in the way;
    // alone in the list, the material above the hole is found.
    let mut list = with_holes_and_edges(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_drilling("d", vec![12], "t-drill"),
    ]);
    tie_of(&mut list, "top").margin = 0.0;
    for step in &crate::timeline::timeline(&list).unwrap().steps {
        assert_eq!(step.problems, [], "{}", step.step_id);
    }
    let alone = crate::timeline::timeline(&p).unwrap();
    assert!(alone.steps[0].problems.iter().any(|p| p.message == "a rapid move goes through the stock"));
}

/// A hole ending in a point is drilled to its point, less what is left
/// above it; a drill with a longer point stops there too, a blunter one
/// short of it, where the hole's full width ends; an end mill leaves a
/// flat floor there. If this fails, a drill goes below the hole's point
/// into the part, or cuts the sides of the hole's point wider than the
/// model has them, or goes through the stock where the hole does not.
#[test]
fn a_hole_ending_in_a_point_is_drilled_to_its_point_less_what_is_left() {
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    tie_of(&mut p, "d").leave = 0.3;
    let point = drill_point_3();
    // The tip at 2 - 0.901 above the bottom, less 0.3 left.
    let tip = 8.0 - (2.0 - point) - 0.3;
    let built = build(&p, "d", Part::Pocket).unwrap();
    let (low, _) = cut_over(&built, [35.0, 12.0], 1e-6);
    assert!((low + tip).abs() < 1e-3, "{low} {tip}");
    assert!(built.notes.contains(&format!("Shape 14 is drilled to 0.3 mm above its point, {} mm deep.", num((tip * 100.0).round() / 100.0))), "{:?}", built.notes);
    assert_eq!(built.stock.through, 0.0);
    assert!(!built.before.iter().any(|b| b.contains("spoilboard")));
    // The hole's own point shorter than the drill's: to its point, the
    // drill's full width ending higher. Longer: short of its point.
    for (its, warned) in [(0.4, false), (1.5, true)] {
        region_mut(&mut p, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().tip = Some(2.0 - its);
        let built = build(&p, "d", Part::Pocket).unwrap();
        let (low, _) = cut_over(&built, [35.0, 12.0], 1e-6);
        let (tip, full) = (8.0 - (2.0 - its) - 0.3, 8.0 - 2.0 - 0.3);
        // Never below the hole's point, never wider than its sides.
        assert!(-low <= tip + 1e-3, "{its}: {low}");
        assert!(-low - point <= full + 1e-3, "{its}: {low}");
        let said = if warned { &built.warnings } else { &built.notes };
        assert!(said.iter().any(|w| w.contains("shape 14") || w.starts_with("Shape 14")), "{its}: {said:?}");
    }
    // An end mill leaves a flat floor where the full width ends: in a
    // hole as wide as it.
    let mut mill = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-endmill")]);
    tie_of(&mut mill, "d").leave = 0.3;
    region_mut(&mut mill, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().diameter = 3.175;
    let built = build(&mill, "d", Part::Pocket).unwrap();
    let (low, _) = cut_over(&built, [35.0, 12.0], 1e-6);
    assert!((low + (8.0 - 2.0 - 0.3)).abs() < 1e-3, "{low}");
    assert!(built.warnings.iter().any(|w| w.contains("leaves a flat floor in shape 14")));
}

/// A hole with a flat floor drilled with a drill: the point ends at the
/// floor, with a word that it is left there. If this fails, the drill's
/// point goes below the floor into the part, or the point left in the
/// floor is not said.
#[test]
fn a_flat_bottomed_hole_drilled_with_a_drill_is_said_to_keep_a_point() {
    let p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
    let built = build(&p, "d", Part::Pocket).unwrap();
    let (low, high) = cut_over(&built, [25.0, 18.0], 1e-6);
    assert!((low + 4.0).abs() < 1e-6, "{low}");
    assert!(high <= -2.0 + 1e-6);
    assert!(built.warnings.contains(&format!(
        "Shape 30 has a flat floor, and \"Ø3 Drill\" leaves a point in it: its full width ends {} mm above the floor. An end mill plunged cuts it flat.",
        num((drill_point_3() * 100.0).round() / 100.0)
    )));
    // With an end mill, flat to the floor and nothing said of a point.
    let p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-endmill")]);
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!((cut_over(&built, [25.0, 18.0], 1e-6).0 + 4.0).abs() < 1e-6);
    assert!(!built.warnings.iter().any(|w| w.contains("leaves a point")));
}

/// A depth typed for a hole of a drilling ends it there, with nothing
/// left above it: a hole ending in a point is moved whole, its point to
/// the depth typed, as its row says it; a flat one has its floor there; a
/// hole right through has its full width end there, the point below it;
/// and typed at or past the stock's thickness, any goes right through. If
/// this fails, a hole is not drilled to the depth the user typed.
#[test]
fn a_depth_typed_for_a_hole_is_drilled_to() {
    let point = drill_point_3();
    let low_of = |p: &Project, at: [f64; 2]| cut_over(&build(p, "d", Part::Pocket).unwrap(), at, 1e-6).0;
    // The point, 6.901 deep as the part has it, typed 7.4: the drill's
    // tip there, nothing left above it.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    tie_of(&mut p, "d").leave = 0.3;
    tie_of(&mut p, "d").depths = [(14, 7.4)].into();
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + 7.4).abs() < 1e-3);
    assert!(built.notes.contains(&"Shape 14 is drilled to its point, 7.4 mm deep.".to_string()), "{:?}", built.notes);
    assert_eq!(built.stock.through, 0.0);
    // The point typed 2.5 deep, less than its 0.901 below the hole's
    // start at 2: drilled to it, and no full width said to be reached.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    tie_of(&mut p, "d").depths = [(14, 2.5)].into();
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + 2.5).abs() < 1e-3);
    let said: Vec<&String> = built.notes.iter().filter(|n| n.starts_with("Shape 14 ")).collect();
    assert_eq!(
        said,
        ["Shape 14 is drilled to its point, 2.5 mm deep. Its full width is not reached: the point is typed to end 2.5 mm deep, less than its own length, 0.9 mm, below where the hole starts."],
        "{:?}",
        built.notes
    );
    assert!(!built.notes.iter().any(|n| n.contains("full width ends")), "{:?}", built.notes);
    // An end mill there: its floor would be where the full width ends,
    // above the start: refused, with no depth above the stock said.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-endmill")]);
    tie_of(&mut p, "d").depths = [(14, 2.5)].into();
    let errors = build(&p, "d", Part::Pocket).unwrap_err();
    assert!(errors.iter().any(|e| e.starts_with("Shape 14 starts 2 mm deep, and the end mill would go only 2 mm deep in it.")), "{errors:?}");
    // A flat floor, 4 deep, typed 5.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
    tie_of(&mut p, "d").depths = [(30, 5.0)].into();
    assert!((low_of(&p, [25.0, 18.0]) + 5.0).abs() < 1e-6);
    // A hole right through typed short: its full width to 6, the point below.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]);
    tie_of(&mut p, "d").depths = [(12, 6.0)].into();
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!((cut_over(&built, [15.0, 12.0], 1e-6).0 + 6.0 + point).abs() < 1e-3);
    assert_eq!(built.stock.through, 0.0);
    // Typed past the bottom of the stock, 8 thick: right through to 9,
    // the point past it; the hole ending in a point too.
    for (shape, at) in [(12, [15.0, 12.0]), (14, [35.0, 12.0]), (30, [25.0, 18.0])] {
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![shape], "t-drill")]);
        tie_of(&mut p, "d").depths = [(shape, 9.0)].into();
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!((cut_over(&built, at, 1e-6).0 + 9.0 + point).abs() < 1e-3, "{shape}");
        assert!((built.stock.through - (1.0 + point)).abs() < 1e-3, "{shape}: {}", built.stock.through);
    }
}

/// A bevel's width typed for an edge of a chamfer is cut: its passes,
/// how deep the tip runs, and the note of a bevel cut in layers follow
/// the width typed, as they follow the part's. If this fails, a bevel is
/// cut as wide as the part has it whatever the user typed.
#[test]
fn a_width_typed_for_a_bevel_is_cut_to() {
    let mut typed = with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]);
    tie_of(&mut typed, "c").widths = [(33, 2.9)].into();
    let mut own = with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]);
    region_mut(&mut own, 33).feature.as_mut().unwrap().edge.as_mut().unwrap().width = 2.9;
    let (a, b) = (build(&typed, "c", Part::Pocket).unwrap(), build(&own, "c", Part::Pocket).unwrap());
    assert_eq!(a.gcode, b.gcode);
    assert_eq!(a.before, b.before);
    assert!(a.notes.iter().any(|n| n.contains("so a 2.9 mm bevel is cut in")), "{:?}", a.notes);
    // Wider than the part's 1.5: said once, as asked for; not of the
    // part's own.
    let wider = "Shape 33 is bevelled wider than the part has it, to the width typed: the check against the part takes that as asked for.";
    assert_eq!(a.notes.iter().filter(|n| *n == wider).count(), 1, "{:?}", a.notes);
    assert!(!b.notes.iter().any(|n| n.contains("bevelled wider")), "{:?}", b.notes);
    // Narrower than the part's 1.5: one track, not as deep.
    tie_of(&mut typed, "c").widths = [(33, 1.0)].into();
    let narrow = build(&typed, "c", Part::Pocket).unwrap();
    let wide = build(&with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]), "c", Part::Pocket).unwrap();
    let deepest = |b: &Built| ends(b).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!(deepest(&narrow) > deepest(&wide) + 0.4, "{} {}", deepest(&narrow), deepest(&wide));
    // Said once, as material left; not as asked for.
    let narrower = "Shape 33 is bevelled narrower than the part has it, to the width typed: material is left there.";
    assert_eq!(narrow.notes.iter().filter(|n| *n == narrower).count(), 1, "{:?}", narrow.notes);
    assert!(!narrow.notes.iter().any(|n| n.contains("bevelled wider")), "{:?}", narrow.notes);
    assert!(!a.notes.iter().chain(&b.notes).chain(&wide.notes).any(|n| n.contains("narrower")), "{:?}", a.notes);
}

/// `with_holes_and_edges`, with plain edges, sharp in the model: round
/// the rim of the flat hole at the part's top (40, at 25, 18, 3.175 mm
/// wide, 2 mm down), round the block on the lifted part (42, its top 0.5
/// mm down), round the counterbore's rim (44, at the part's top) and
/// round the rim of the hole right through the counterbore's floor (46,
/// at 15, 12, 3 mm wide, 5 mm down); and a drawn circle where the first
/// is (41).
fn with_plain_edges(steps: Vec<Step>) -> Project {
    use crate::project::{EdgeShape, FeatureKind as Kind};
    let mut p = with_holes_and_edges(steps);
    let plain = |side: Side| EdgeShape { side, width: 0.0, angle: None, radius: None, along: None };
    another_shape(&mut p, 30, 40, circle_ring([25.0, 18.0], 3.175), |f| {
        f.kind = Kind::Edge;
        (f.top, f.floor) = (Some(6.0), 6.0);
        f.edge = Some(plain(Side::Inside));
    });
    another_shape(&mut p, 12, 46, circle_ring([15.0, 12.0], 3.0), |f| {
        f.kind = Kind::Edge;
        (f.top, f.floor) = (Some(3.0), 3.0);
        f.edge = Some(plain(Side::Inside));
    });
    another_shape(&mut p, 33, 42, square_ring(52.0, 6.0, 68.0, 42.0), |f| {
        f.floor = 7.5;
        f.edge = Some(plain(Side::Outside));
    });
    another_shape(&mut p, 11, 44, square_ring(10.0, 8.0, 20.0, 16.0), |f| {
        f.kind = Kind::Edge;
        f.floor = 6.0;
        f.edge = Some(plain(Side::Inside));
    });
    let mut drawn = region_mut(&mut p, 0).clone();
    (drawn.id, drawn.outer, drawn.holes, drawn.feature) = (41, circle_ring([25.0, 18.0], 3.175), Vec::new(), None);
    p.design.as_mut().unwrap().regions.push(drawn);
    let steps = std::mem::take(&mut p.steps);
    p.validate().unwrap();
    p.steps = steps;
    p
}

/// A chamfer on drawn shapes, as `tied_chamfer` is on the part's.
fn drawn_chamfer(id: &str, shapes: Vec<u32>, side: Side, width: f64, start_depth: f64, tool: &str) -> Step {
    Step {
        from_model: None,
        task: Task::Chamfer {
            side,
            width,
            start_depth,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some(tool.into()),
        },
        ..tied_chamfer(id, shapes, tool)
    }
}

/// A plain hole's rim at the part's top, with the step's width and no
/// width typed for it: the same moves as a chamfer drawn round a circle
/// of its size, from that top, inside, at that width; a width
/// typed for its row, the same as one drawn at that width. The file says
/// once that the check against the part takes the bevel as asked for. If
/// this fails, a plain edge is bevelled elsewhere, deeper or wider than
/// a chamfer drawn on it would be.
#[test]
fn a_plain_rim_is_bevelled_as_a_chamfer_drawn_round_it() {
    let tied = with_plain_edges(vec![tied_chamfer("c", vec![40], "t-v90")]);
    // The tied chamfer's own width is 3: its row's, 1.
    let mut tied_one = tied.clone();
    if let Task::Chamfer { width, .. } = &mut tied_one.steps[0].task {
        *width = 1.0;
    }
    let drawn = |width: f64| with_plain_edges(vec![drawn_chamfer("c", vec![41], Side::Inside, width, 2.0, "t-v90")]);
    let (a, b) = (build(&tied_one, "c", Part::Pocket).unwrap(), build(&drawn(1.0), "c", Part::Pocket).unwrap());
    assert_eq!(a.gcode, b.gcode);
    let said = "Shape 40 is a plain edge of the part, bevelled 1 mm wide as typed: the check against the part takes that as asked for.";
    assert_eq!(a.notes.iter().filter(|n| *n == said).count(), 1, "{:?}", a.notes);
    assert!(!a.notes.iter().any(|n| n.contains("wider than the part") || n.contains("narrower")), "{:?}", a.notes);
    assert!(a.before.iter().any(|n| n.starts_with("Run this after shape 30 has been cut. The V-bit's tip runs 0.25 mm inside the outline of shape 40, ")), "{:?}", a.before);
    // The row's own width, 0.6, over the step's 3.
    let mut row = tied.clone();
    tie_of(&mut row, "c").widths = [(40, 0.6)].into();
    let (a, b) = (build(&row, "c", Part::Pocket).unwrap(), build(&drawn(0.6), "c", Part::Pocket).unwrap());
    assert_eq!(a.gcode, b.gcode);
    assert!(a.notes.iter().any(|n| n.starts_with("Shape 40 is a plain edge of the part, bevelled 0.6 mm wide as typed")), "{:?}", a.notes);
    // Two of them at two widths: said in one line, each with its own.
    let mut two = with_plain_edges(vec![tied_chamfer("c", vec![40, 42], "t-v90")]);
    tie_of(&mut two, "c").widths = [(40, 0.6)].into();
    let built = build(&two, "c", Part::Pocket).unwrap();
    let said: Vec<&String> = built.notes.iter().filter(|n| n.contains("plain edge")).collect();
    assert_eq!(
        said,
        ["Shapes 40 and 42 are plain edges of the part, bevelled as typed, 0.6 mm wide (shape 40) and 3 mm wide (shape 42): the check against the part takes that as asked for."],
        "{:?}",
        built.notes
    );
}

/// A plain outer edge, the lifted part's block (42, its top 0.5 mm down),
/// bevelled by a V-bit to the width typed for its row: the same moves as
/// a chamfer drawn outside a square of the block's size, from that top,
/// at that width. If this fails, a plain outer edge is bevelled on the
/// wrong side of its line, or deeper or wider than one drawn.
#[test]
fn a_plain_outer_edge_is_bevelled_as_a_chamfer_drawn_outside_it() {
    let mut tied = with_plain_edges(vec![tied_chamfer("c", vec![42], "t-v90")]);
    tie_of(&mut tied, "c").widths = [(42, 1.2)].into();
    let cut = crate::heights::shape_cuts(&tied, &tied.steps[0]).unwrap()[0].clone();
    assert_eq!((cut.start, cut.side, cut.width), (0.5, Some(Side::Outside), Some(1.2)));
    assert!((cut.depth.unwrap() - 1.7).abs() < 1e-9, "{cut:?}");
    let built = build(&tied, "c", Part::Pocket).unwrap();
    let mut drawn = tied.clone();
    let mut block = region_mut(&mut drawn, 41).clone();
    (block.id, block.outer) = (45, square_ring(52.0, 6.0, 68.0, 42.0));
    drawn.design.as_mut().unwrap().regions.push(block);
    drawn.steps = vec![drawn_chamfer("c", vec![45], Side::Outside, 1.2, 0.5, "t-v90")];
    assert_eq!(build(&drawn, "c", Part::Pocket).unwrap().gcode, built.gcode);
    assert!(
        built.notes.contains(&"Shape 42 is a plain edge of the part, bevelled 1.2 mm wide as typed: the check against the part takes that as asked for.".to_string()),
        "{:?}",
        built.notes
    );
}

/// Two plain edges at two heights in one chamfer, at one width: each
/// is bevelled from its own top to its own foot, the rim 2 mm down to
/// 3, the block 0.5 mm down to 1.5, as each is alone. If this fails, the
/// edges of one step are cut to one depth, one too deep or not at all.
#[test]
fn plain_edges_at_two_heights_each_get_their_own_foot() {
    let mut p = with_plain_edges(vec![tied_chamfer("c", vec![40, 42], "t-v90")]);
    tie_of(&mut p, "c").widths = [(40, 1.0), (42, 1.0)].into();
    let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
    let feet: Vec<(u32, f64, String)> = cuts.iter().map(|c| (c.shape, c.start, crate::heights::millimetres(c.depth.unwrap()))).collect();
    assert_eq!(feet, [(40, 2.0, "3".to_string()), (42, 0.5, "1.5".to_string())]);
    let deepest = |b: &Built| ends(b).iter().map(|q| q[2]).fold(0.0, f64::min);
    let alone = |id: u32| {
        let mut q = p.clone();
        q.steps[0].region_ids = vec![id];
        build(&q, "c", Part::Pocket).unwrap()
    };
    let (both, rim, block) = (build(&p, "c", Part::Pocket).unwrap(), alone(40), alone(42));
    assert!(deepest(&rim) < deepest(&block) - 1.4, "{} {}", deepest(&rim), deepest(&block));
    assert!((deepest(&both) - deepest(&rim)).abs() < 1e-9);
    // The block's deepest pass, outside the rim's reach, is no deeper
    // than when it is cut alone.
    let near_the_block = |b: &Built| {
        ends(b).iter().filter(|q| q[0] > 45.0).map(|q| q[2]).fold(0.0, f64::min)
    };
    assert!((near_the_block(&both) - deepest(&block)).abs() < 1e-9, "{} {}", near_the_block(&both), deepest(&block));
}

/// A chamfer of edges the model bevels and one plain edge it cannot
/// bevel, its width typed past the stock's bottom: the whole step is
/// refused, with that edge's reason, and nothing is made of the others.
/// Pinned as it is: a step is made whole or not at all.
#[test]
fn a_chamfer_with_one_plain_edge_refused_is_refused_whole() {
    let mut p = with_plain_edges(vec![tied_chamfer("c", vec![31, 33, 40], "t-v90")]);
    tie_of(&mut p, "c").widths = [(40, 50.0)].into();
    let refused = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap_err();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].starts_with("The width typed for shape 40, 50 mm, would take its bevel's foot below the stock's bottom: type at most "), "{refused:?}");
    let errors = build(&p, "c", Part::Pocket).unwrap_err();
    assert!(errors.contains(&refused[0]), "{errors:?}");
    // Without it, the others are made.
    p.steps[0].region_ids = vec![31, 33];
    assert!(build(&p, "c", Part::Pocket).is_ok());
}

/// A corner-rounding bit rounds a plain edge to its own radius, a width
/// typed for its row unused: the same file as without it, and the file
/// says the rounding as asked for. If this fails, a rounding bit is run
/// as for a bevel, or a width typed keeps it from being run.
#[test]
fn a_plain_edge_is_rounded_by_a_corner_rounding_bit() {
    let p = with_plain_edges(vec![tied_chamfer("c", vec![42], "t-round2")]);
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert!(built.before.iter().any(|b| b.contains("The bit rounds the edge to its 2 mm radius")), "{:?}", built.before);
    assert!(
        built.notes.contains(&"Shape 42 is a plain edge of the part, rounded to the bit's 2 mm radius: the check against the part takes that as asked for.".to_string()),
        "{:?}",
        built.notes
    );
    // As a drawn chamfer with that bit round the block, from its top.
    let mut drawn = p.clone();
    let mut block = region_mut(&mut drawn, 41).clone();
    (block.id, block.outer) = (45, square_ring(52.0, 6.0, 68.0, 42.0));
    drawn.design.as_mut().unwrap().regions.push(block);
    drawn.steps = vec![drawn_chamfer("c", vec![45], Side::Outside, 3.0, 0.5, "t-round2")];
    assert_eq!(build(&drawn, "c", Part::Pocket).unwrap().gcode, built.gcode);
    let mut typed = p.clone();
    tie_of(&mut typed, "c").widths = [(42, 0.7)].into();
    assert_eq!(build(&typed, "c", Part::Pocket).unwrap().gcode, built.gcode);
}

/// A plain rim on a counterbore's floor is shaped from that floor, and
/// a bit too wide for it is refused by the counterbore's wall, as for the
/// same rim bevelled in the model. If this fails, a plain edge's bit cuts
/// into a wall of the part round it.
#[test]
fn a_plain_rim_on_a_counterbores_floor_is_held_against_its_wall() {
    use crate::project::EdgeShape;
    let mut p = with_plain_edges(vec![tied_chamfer("c", vec![46], "t-v90-wide")]);
    tie_of(&mut p, "c").widths = [(46, 1.0)].into();
    assert_eq!(crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].start, 5.0);
    let plain = build(&p, "c", Part::Pocket).unwrap_err();
    assert!(plain.iter().any(|e| e.starts_with("Going round shape 46, \"90° V Ø12\" would cut into the wall of shape 11")), "{plain:?}");
    let mut bevelled = p.clone();
    tie_of(&mut bevelled, "c").widths.clear();
    let f = region_mut(&mut bevelled, 46).feature.as_mut().unwrap();
    f.floor = 2.0;
    f.edge = Some(EdgeShape { side: Side::Inside, width: 1.0, angle: Some(45.0), radius: None, along: None });
    let bevel = build(&bevelled, "c", Part::Pocket).unwrap_err();
    assert!(bevel.iter().any(|e| e.starts_with("Going round shape 46, \"90° V Ø12\" would cut into the wall of shape 11")), "{bevel:?}");
}

/// What a round bit leaves of a plain edge's bevel in the corners it
/// cannot reach into is said, as of a bevel the part has. If this fails,
/// material stands in the corners of a chamfered sharp pocket without a
/// word.
#[test]
fn what_a_plain_edges_bevel_leaves_in_its_corners_is_said() {
    let mut p = with_plain_edges(vec![tied_chamfer("c", vec![44], "t-v90")]);
    tie_of(&mut p, "c").widths = [(44, 1.0)].into();
    let built = build(&p, "c", Part::Pocket).unwrap();
    assert!(built.warnings.iter().any(|w| w.contains("of the bevel of shape 44 is left in its corners")), "{:?}", built.warnings);
}

/// Several holes in one drilling: each from its own start to its own
/// depth, one tool, nearest first; two shapes on one centre one hole,
/// the deeper. If this fails, a hole is drilled to another's depth, or
/// twice.
#[test]
fn a_drilling_drills_each_hole_to_its_own_depth() {
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 14, 30], "t-drill")]);
    // A second shape on the through hole's centre, a flat hole there:
    // one hole, drilled through.
    another_shape(&mut p, 11, 32, circle_ring([15.0, 12.0], 3.0), |f| {
        f.top = Some(3.0);
        f.floor = 1.0;
        f.hole = Some(crate::project::HoleShape {
            diameter: 3.0,
            end: crate::project::HoleEnd::Flat,
            angle: None,
            tip: None,
        });
    });
    p.steps[0].region_ids.push(32);
    // Starting higher than the through hole, at 4 mm down: the hole is
    // drilled from there.
    region_mut(&mut p, 32).feature.as_mut().unwrap().top = Some(4.0);
    region_mut(&mut p, 32).feature.as_mut().unwrap().floor = 3.5;
    let preview = preview(&p, "d", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(tool_changes(built), [1]);
    let through = ((8.0 + 0.2 + drill_point_3()) * 1000.0 - 1e-6).ceil() / 1000.0;
    assert!((cut_over(built, [15.0, 12.0], 1e-6).0 + through).abs() < 1e-6);
    assert!(built.before[0].contains("4 mm"), "{:?}", built.before);
    assert!((cut_over(built, [35.0, 12.0], 1e-6).0 + (6.0 + drill_point_3())).abs() < 1e-3);
    assert!((cut_over(built, [25.0, 18.0], 1e-6).0 + 4.0).abs() < 1e-6);
    // Each hole once: the drill comes down over each centre from above
    // once, the pecks aside.
    // Each hole drilled once: the drill comes over each centre once.
    for at in [[15.0, 12.0], [35.0, 12.0], [25.0, 18.0]] {
        assert_eq!(comes_over(built, at), 1, "{at:?}");
    }
    assert!(built.stats.lines > 0 && built.stats.minutes > 0.0);
}

/// Of a drilling: a tool wider than a hole is refused, a hole outside
/// the stock left out with a word, a hole with nothing to drill left
/// out with a word, and the cutting edges held to the deepest hole. If
/// this fails, a drill cuts into the part round a hole, drills air or a
/// hole that is not there, or is buried past its flutes.
#[test]
fn a_drilling_says_what_of_its_holes_it_cannot_drill() {
    // The 6 mm end mill in a hole of 3.
    let p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-six")]);
    assert_eq!(
        build(&p, "d", Part::Pocket).unwrap_err(),
        ["Shape 12 is a hole 3 mm wide, and \"Ø6 end mill\" is 6 mm: it would cut into the part round it. Choose one no wider than the hole."]
    );
    // A hole outside the stock, beside one in it.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 30], "t-drill")]);
    region_mut(&mut p, 30).outer = circle_ring([-5.0, 18.0], 3.0);
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!(built
        .warnings
        .contains(&"The centre of shape 30 lies outside the stock, so it is not drilled. It is left out.".to_string()));
    assert!(ends(&built).iter().all(|q| q[0] > 0.0));
    p.steps[0].region_ids = vec![30];
    assert_eq!(
        build(&p, "d", Part::Pocket).unwrap_err(),
        ["The centre of shape 30 lies outside the stock, so it is not drilled."]
    );
    // One whose rim reaches in, its centre outside, is the same.
    region_mut(&mut p, 30).outer = circle_ring([-0.5, 18.0], 3.0);
    assert_eq!(
        build(&p, "d", Part::Pocket).unwrap_err(),
        ["The centre of shape 30 lies outside the stock, so it is not drilled."]
    );
    // What is left above the floors leaves nothing of the pointed hole.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 14], "t-drill")]);
    tie_of(&mut p, "d").leave = 5.0;
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!(built.warnings.iter().any(|w| w.starts_with("Leaving 5 mm above the floor leaves nothing of shape 14")));
    // A drill whose flutes reach the shallow hole and not the through
    // one is refused for the through one.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 30], "t-drill")]);
    p.tools.iter_mut().find(|t| t.id == "t-drill").unwrap().flute_length = Some(4.5);
    let said = build(&p, "d", Part::Pocket).unwrap_err();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Shape 12 is drilled 9.1 mm deep, 5.1 mm of it below where the drill starts to feed"), "{said:?}");
    p.steps[0].region_ids = vec![30];
    assert!(build(&p, "d", Part::Pocket).is_ok());
}

/// A drilling's pecks lift out to just above where its hole starts and
/// no higher than the stock's surface: in the list, after what is round
/// each hole is cut, no move of it goes into material. If this fails, a peck
/// lifts into the material above a hole and comes down through it.
#[test]
fn a_drillings_pecks_stay_in_the_material_it_has_opened() {
    let mut p = with_holes_and_edges(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_drilling("d", vec![12, 14, 30], "t-drill"),
    ]);
    tie_of(&mut p, "top").margin = 0.0;
    let list = crate::timeline::timeline(&p).unwrap();
    for step in &list.steps {
        assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        assert_eq!(step.problems, [], "{}", step.step_id);
    }
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!(built.notes.iter().any(|n| n.contains("lifts out of the hole")));
}

/// The holes `features()` finds in a plate, drilled after the shapes
/// round them: a round plate with a counterbore and a hole right
/// through it, circles of 64 sides as the reader makes them. If this
/// fails, a part's own round hole is drilled off its centre, at another
/// size, from the wrong height, or into material.
#[test]
fn the_holes_features_finds_are_drilled_through_from_their_counterbore() {
    use crate::model::fixtures::counterbore;
    let (mut p, found) = with_features(&counterbore(true), placing(0.0, [30.0, 30.0]), 12.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let hole = found_id(&found, FeatureKind::Area, 0.0);
    let mut six = twist_drill();
    six.id = "t-drill6".into();
    six.name = "Ø6 Drill".into();
    six.diameter = 6.0;
    p.tools.push(six);
    p.steps = vec![
        tied_pocket("part", vec![outline], &["t-six", "t-endmill"]),
        tied_drilling("d", vec![hole], "t-drill6"),
    ];
    for step in &crate::timeline::timeline(&p).unwrap().steps {
        assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        assert_eq!(step.problems, [], "{}", step.step_id);
    }
    let built = build(&p, "d", Part::Pocket).unwrap();
    // At the plate's centre, from the counterbore's floor, 5 down.
    let (low, high) = cut_over(&built, [50.0, 50.0], 1e-3);
    assert!(high <= -5.0 + 1e-6 && low < -12.0, "{low} {high}");
    assert!(!built.warnings.iter().any(|w| w.contains("wide")), "{:?}", built.warnings);
}

/// Two edges at different heights and widths in one chamfer: each
/// shaped from its own top, as wide as the model has it, on its own
/// side. If this fails, an edge is bevelled at another's height or
/// width, or on the wrong side.
#[test]
fn a_chamfer_shapes_each_edge_from_its_own_height_and_width() {
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31, 33], "t-v90")]);
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(tool_changes(built), [1]);
    // The counterbore's rim, cut away inside, from 2 mm down: 0.25 out
    // into the part's top, the bevel 2.25 deep. The block on the lifted
    // part, cut away outside, from 0.5 down: 0.75 in, 1.25 deep.
    assert!((sampled(&preview, [9.75, 12.0]) + 2.25).abs() < 0.06, "{}", sampled(&preview, [9.75, 12.0]));
    assert!((sampled(&preview, [52.75, 24.0]) + 1.25).abs() < 0.06, "{}", sampled(&preview, [52.75, 24.0]));
    // Untouched further from each edge, into the material that stays.
    assert!(sampled(&preview, [9.0, 12.0]) >= -2.0 - 1e-6);
    assert!(sampled(&preview, [54.0, 24.0]) >= -0.5 - 1e-6);
    // The rim's moves inside the counterbore, the block's outside it.
    let rim = Region::new(square_ring(10.0, 8.0, 20.0, 16.0));
    let block = Region::new(square_ring(52.0, 6.0, 68.0, 42.0));
    for q in ends(built) {
        let at = [q[0], q[1]];
        assert!(rim.contains(at) || !block.contains(at), "{q:?}");
    }
    assert!(built.before[0].starts_with("Run this after "), "{:?}", built.before);
}

/// A chamfer refuses an edge its bit does not fit, in words: a bevel of
/// another angle than its V-bit's, a rounding with a V-bit, a rounding
/// of another radius than its bit's. If this fails, a bevel is cut at
/// the wrong angle into the part, or a rounding as a bevel.
#[test]
fn a_chamfer_refuses_an_edge_its_bit_does_not_fit() {
    // The sample's V-bit is of 60 degrees.
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-vbit")]);
    assert_eq!(
        build(&p, "c", Part::Pocket).unwrap_err(),
        ["Shape 31 is a bevel of 45° off upright, 0.5 mm wide, and \"60° V-groove Ø12 S6\" cuts one of 30°: choose a V-bit of 90°."]
    );
    // The second part's rounding, of 2 mm, with a V-bit, and with a
    // rounding bit of 3.
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![22], "t-v90")]);
    assert_eq!(
        build(&p, "c", Part::Pocket).unwrap_err(),
        ["Shape 22 is rounded to a radius of 2 mm, which a V-bit does not cut: choose a corner-rounding bit of 2 mm."]
    );
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![22], "t-fillet")]);
    assert_eq!(
        build(&p, "c", Part::Pocket).unwrap_err(),
        ["Shape 22 is rounded to a radius of 2 mm, and \"R3 corner rounding\" rounds to 3 mm: choose a corner-rounding bit of 2 mm."]
    );
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-round2")]);
    assert!(build(&p, "c", Part::Pocket).unwrap_err()[0].contains("which \"R2 corner rounding\" does not cut: it rounds"));
    // Of 2 mm, the rounding is cut.
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![22], "t-round2")]);
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
}

/// What a chamfer on several edges asks to be run after names where the
/// tip runs round every one of them: those it runs alike round together,
/// as "shapes 31 and 36", and the others after. If this fails, the note
/// names one edge of four, and the others' places go unsaid.
#[test]
fn a_chamfer_on_several_edges_says_where_its_tip_runs_round_each() {
    use crate::project::{EdgeShape, FeatureKind as Kind};
    // A second counterbore as the first, 11 mm to the right of it, with
    // the same bevel round its rim.
    let mut p = with_holes_and_edges(vec![]);
    another_shape(&mut p, 11, 35, square_ring(21.0, 4.5, 31.0, 12.5), |_| {});
    another_shape(&mut p, 11, 36, square_ring(21.0, 4.5, 31.0, 12.5), |f| {
        f.kind = Kind::Edge;
        f.floor = 5.5;
        f.edge = Some(EdgeShape {
            side: Side::Inside,
            width: 0.5,
            angle: Some(45.0),
            radius: None,
            along: None,
        });
    });
    p.steps = vec![tied_chamfer("c", vec![36, 31], "t-v90")];
    let built = build(&p, "c", Part::Pocket).unwrap();
    let note = built.before.iter().find(|w| w.contains("The V-bit's tip runs")).unwrap();
    assert!(note.starts_with("Run this after shapes 11 and 35 have been cut."), "{note}");
    assert!(note.contains(" inside the outline of shapes 31 and 36, "), "{note}");
    // With the bevel round the part's top, which the tip runs round
    // outside, at another depth: both said, the deepest first.
    p.steps = vec![tied_chamfer("c", vec![15, 31, 36], "t-v90")];
    let built = build(&p, "c", Part::Pocket).unwrap();
    let note = built.before.iter().find(|w| w.contains("The V-bit's tip runs")).unwrap();
    assert!(note.contains(" inside the outline of shapes 31 and 36, "), "{note}");
    assert!(note.contains(" outside the outline of shape 15, "), "{note}");
    assert!(note.contains("the part's outline"), "{note}");
}

#[test]
fn where_a_chamfers_tip_runs_is_said_by_edges_alike() {
    let said = tip_runs(&[
        (12, Side::Inside, 0.25, 1.7, false),
        (7, Side::Inside, 0.25, 1.7, false),
        (0, Side::Outside, 0.25, 1.2, false),
        (11, Side::Inside, 0.251, 1.699, false),
        (9, Side::Inside, 0.25, 1.7, false),
    ]);
    assert_eq!(
        said,
        "0.25 mm inside the outline of shapes 7, 9, 11 and 12, 1.7 mm deep, and 0.25 mm outside the outline of shape 0, 1.2 mm deep"
    );
    assert_eq!(tip_runs(&[(3, Side::Outside, 0.2, 1.0, false)]), "0.2 mm outside the outline of shape 3, 1 mm deep");
    // Along part of the outline: said so, and not named with those that
    // go all round.
    assert_eq!(
        tip_runs(&[(3, Side::Outside, 0.2, 1.0, true), (4, Side::Outside, 0.2, 1.0, false), (5, Side::Outside, 0.2, 1.0, true)]),
        "0.2 mm outside the outline of shapes 3 and 5, along part of each, 1 mm deep, and 0.2 mm outside the outline of shape 4, 1 mm deep"
    );
    assert_eq!(
        tip_runs(&[(3, Side::Outside, 0.2, 1.0, true)]),
        "0.2 mm outside the outline of shape 3, along part of it, 1 mm deep"
    );
}

/// What is unsafe at the machine round an edge: the bit's tip below the
/// floor beside the edge, its body reaching another part, a rounding bit
/// too large for the edge it runs inside. Each is refused in words; and
/// what is to be cut first beside the edge is named. If this fails, the
/// tip cuts into a floor of the part, the bit into the next part, or
/// across a small hole into its far side.
#[test]
fn a_chamfer_refuses_what_would_cut_into_the_part() {
    use crate::project::{EdgeShape, FeatureKind as Kind};
    // A bevel round the counterbore's rim all the way down to its floor.
    let mut p = with_holes_and_edges(vec![]);
    p.steps = vec![tied_chamfer("c", vec![34], "t-v90")];
    another_shape(&mut p, 11, 34, square_ring(10.0, 8.0, 20.0, 16.0), |f| {
        f.kind = Kind::Edge;
        f.floor = 3.0;
        f.edge = Some(EdgeShape {
            side: Side::Inside,
            width: 3.0,
            angle: Some(45.0),
            radius: None,
            along: None,
        });
    });
    let said = build(&p, "c", Part::Pocket).unwrap_err();
    assert!(said[0].starts_with("Going round shape 34, the tip of \"90° V Ø6\" would run"), "{said:?}");
    assert!(said[0].contains("below the floor of shape 11 beside the edge, 5 mm deep"), "{said:?}");
    // The part's top edge with a bit wide enough to reach the part
    // beside, 5 mm away.
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![15], "t-v90-wide")]);
    let said = build(&p, "c", Part::Pocket).unwrap_err();
    assert!(said[0].starts_with("Going round shape 15, \"90° V Ø12\" reaches"), "{said:?}");
    assert!(said[0].ends_with("and another part lies within that: move the parts further apart."));
    // The narrow one goes round it, and says what is to be cut first:
    // the material above the edge, and beside it, the part's outline for the
    // edge round the part, the counterbore for the edge round its rim.
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![15], "t-v90")]);
    let built = build(&p, "c", Part::Pocket).unwrap();
    assert_eq!(built.before[0], "Run this after the material above 2 mm is gone: its shapes start at the part's top.");
    assert!(built.before[1].starts_with("Run this after the part's outline has been cut."), "{:?}", built.before);
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-v90")]);
    let built = build(&p, "c", Part::Pocket).unwrap();
    assert!(built.before[1].starts_with("Run this after shape 11 has been cut."), "{:?}", built.before);
    // A rounding round a hole narrower than the bit's tip, which is 2
    // mm wide. Round a hole of 3 mm it fits: its body goes round
    // within the rounding on every side.
    let mut p = with_holes_and_edges(vec![]);
    p.steps = vec![tied_chamfer("c", vec![35], "t-round2")];
    another_shape(&mut p, 11, 35, circle_ring([15.0, 12.0], 1.5), |f| {
        f.kind = Kind::Edge;
        f.top = Some(3.0);
        f.floor = 1.0;
        f.edge = Some(EdgeShape {
            side: Side::Inside,
            width: 2.0,
            angle: None,
            radius: Some(2.0),
            along: None,
        });
    });
    assert_eq!(
        build(&p, "c", Part::Pocket).unwrap_err(),
        ["Shape 35 is too small for \"R2 corner rounding\" to run inside it."]
    );
    // Round a hole of 3 mm it fits the hole, but its body, 8 mm wide,
    // reaches the counterbore's wall round it, which stands 6 mm up.
    region_mut(&mut p, 35).outer = circle_ring([15.0, 12.0], 3.0);
    let said = build(&p, "c", Part::Pocket).unwrap_err();
    assert!(
        said[0].starts_with("Going round shape 35, \"R2 corner rounding\" would cut into the wall of shape 11,"),
        "{said:?}"
    );
}

/// A hole of a part lifted off the stock's bottom goes through the
/// part, its point on into the waste below it and not through the
/// stock; and a hole starts higher by what a step round it leaves. If
/// this fails, a drill goes through the stock under a part where nothing
/// asks it to, or comes down into material another step left.
#[test]
fn a_hole_through_a_lifted_part_ends_in_the_waste_below_it() {
    let mut p = with_holes_and_edges(vec![]);
    another_shape(&mut p, 12, 36, circle_ring([60.0, 30.0], 3.0), |f| {
        f.model = 2;
        f.top = Some(7.5);
        f.floor = 1.5;
        f.hole = Some(crate::project::HoleShape {
            diameter: 3.0,
            end: crate::project::HoleEnd::Through,
            angle: None,
            tip: None,
        });
    });
    region_mut(&mut p, 36).layer = 2;
    p.steps = vec![tied_drilling("d", vec![36], "t-drill")];
    let built = build(&p, "d", Part::Pocket).unwrap();
    let (low, high) = cut_over(&built, [60.0, 30.0], 1e-6);
    assert!((low + (8.0 - 1.5 + drill_point_3())).abs() < 1e-3, "{low}");
    assert!(high <= -0.5 + 1e-6);
    assert_eq!(built.stock.through, 0.0);
    assert!(!built.before.iter().any(|b| b.contains("spoilboard")));
    // A depth typed for it, shorter than the part's bottom: its full
    // width to there, the point below it, still not through the stock.
    let mut typed = p.clone();
    tie_of(&mut typed, "d").depths = [(36, 5.0)].into();
    let built = build(&typed, "d", Part::Pocket).unwrap();
    let (low, _) = cut_over(&built, [60.0, 30.0], 1e-6);
    assert!((low + 5.0 + drill_point_3()).abs() < 1e-3, "{low}");
    assert_eq!(built.stock.through, 0.0);
    // Typed past the stock's bottom: right through, as typed.
    tie_of(&mut typed, "d").depths = [(36, 9.0)].into();
    let built = build(&typed, "d", Part::Pocket).unwrap();
    let (low, _) = cut_over(&built, [60.0, 30.0], 1e-6);
    assert!((low + 9.0 + drill_point_3()).abs() < 1e-3, "{low}");
    assert!((built.stock.through - (1.0 + drill_point_3())).abs() < 1e-3, "{}", built.stock.through);
    // The through hole of the first part, after a pocket of its
    // counterbore that leaves 0.5 mm on its floor: from 4.5 down.
    let mut p = with_holes_and_edges(vec![
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_drilling("d", vec![12], "t-drill"),
    ]);
    tie_of(&mut p, "bore").leave = 0.5;
    let built = build(&p, "d", Part::Pocket).unwrap();
    // The drill comes down fast to the plunge clearance above that,
    // before it first feeds.
    let moves = &built.program.moves;
    let first_feed = moves.iter().position(|m| matches!(m, Move::Feed { .. })).unwrap();
    let lowest_rapid = moves[..first_feed]
        .iter()
        .filter_map(|m| match m {
            Move::Rapid { to } => Some(to[2]),
            _ => None,
        })
        .fold(f64::INFINITY, f64::min);
    assert!((lowest_rapid + 4.5 - Setup::default().plunge_clearance).abs() < 1e-9, "{lowest_rapid}");
    // Its panel's diagram is for a drawn chamfer only.
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-v90")]);
    assert!(chamfer_plan(&p, "c").is_none());
}

/// How many times the tool comes down over a place from the safe
/// height: once for each hole drilled there, the pecks aside, which lift
/// it only out of the hole.
fn comes_over(built: &Built, at: [f64; 2]) -> usize {
    let safe = Setup::default().safe_height;
    let mut high = false;
    let mut count = 0;
    for m in &built.program.moves {
        let to = match m {
            Move::Rapid { to } | Move::Feed { to, .. } => *to,
            Move::RapidXy { .. } => {
                high = true;
                continue;
            }
            _ => continue,
        };
        if high && to[2] < safe && distance([to[0], to[1]], at) < 1e-6 {
            count += 1;
        }
        high = to[2] >= safe;
    }
    count
}

fn flat_hole(p: &mut Project, id: u32, at: [f64; 2], diameter: f64, top: f64, floor: f64) {
    another_shape(p, 11, id, circle_ring(at, diameter), |f| {
        f.top = Some(top);
        f.floor = floor;
        f.hole = Some(crate::project::HoleShape {
            diameter,
            end: crate::project::HoleEnd::Flat,
            angle: None,
            tip: None,
        });
    });
}

fn through_hole(p: &mut Project, id: u32, at: [f64; 2], diameter: f64, top: f64) {
    another_shape(p, 12, id, circle_ring(at, diameter), |f| {
        f.top = Some(top);
        f.floor = 0.0;
        f.hole = Some(crate::project::HoleShape {
            diameter,
            end: crate::project::HoleEnd::Through,
            angle: None,
            tip: None,
        });
    });
}

/// A wide flat-bottomed hole and a narrow one through its floor, on one
/// centre, in one drilling: holes of their own, the wide one first, each
/// said of as it is. If this fails, a 7 mm hole is drilled as a 3 mm
/// one with nothing said, said to keep a point though it is drilled
/// through, or refused for the narrow one's width.
#[test]
fn a_wide_and_a_narrow_hole_on_one_centre_are_holes_of_their_own() {
    let mut p = with_holes_and_edges(vec![]);
    flat_hole(&mut p, 37, [25.0, 10.0], 7.0, 6.0, 4.0);
    through_hole(&mut p, 38, [25.0, 10.0], 3.0, 4.0);
    p.steps = vec![tied_drilling("d", vec![38, 37], "t-drill")];
    let preview = preview(&p, "d", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(comes_over(built, [25.0, 10.0]), 2);
    assert!(built.warnings.contains(
        &"Shape 37 is a hole wider than \"Ø3 Drill\", which is 3 mm: it comes out 3 mm wide.".to_string()
    ));
    let flat = built.warnings.iter().find(|w| w.contains("flat floor")).unwrap();
    assert!(flat.starts_with("Shape 37 has a flat floor"), "{flat}");
    // The wide one from 2 mm to its floor at 4, then the narrow one from
    // there through.
    let moves = ends(built);
    let first_below = moves.iter().position(|q| q[2] < -4.0 - 1e-6).unwrap();
    assert!(moves[..first_below].iter().any(|q| (q[2] + 4.0).abs() < 1e-6));
    // A drill of 6 mm is refused for the narrow one alone.
    let mut six = twist_drill();
    six.id = "t-drill6".into();
    six.diameter = 6.0;
    p.tools.push(six);
    p.steps = vec![tied_drilling("d", vec![38, 37], "t-drill6")];
    let said = build(&p, "d", Part::Pocket).unwrap_err();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Shape 38 is a hole 3 mm wide"), "{said:?}");
}

/// A lid's top bevelled all round, with a rebate 1.1 mm below it on one
/// side: the floor beside the edge steps up there, and the bevel is
/// judged by the shallowest floor along its whole track, wherever its
/// track begins. If this fails, the tip runs into the rebate's floor
/// because another stretch of the track lay over a deeper one.
#[test]
fn the_floor_beside_an_edge_is_read_all_along_it() {
    use crate::project::{EdgeShape, FeatureKind as Kind};
    let mut p = with_holes_and_edges(vec![]);
    // Nothing else of the part where the lid is: the hole ending in a
    // point, 14, lies across its east side.
    p.design.as_mut().unwrap().regions.retain(|r| ![11, 12, 14, 30, 31].contains(&r.id));
    let lid = square_ring(15.0, 8.0, 35.0, 20.0);
    let island: Vec<Point> = lid.iter().rev().copied().collect();
    // Round the lid, a floor at 3; on its east side, a rebate at 4.9,
    // and the lower floor inside it.
    another_shape(&mut p, 10, 51, square_ring(10.0, 6.0, 40.0, 22.0), |f| {
        f.top = Some(6.0);
        f.floor = 4.9;
    });
    another_shape(&mut p, 10, 52, square_ring(10.0, 6.0, 35.0, 22.0), |f| {
        f.top = Some(4.9);
        f.floor = 3.0;
    });
    for id in [51, 52] {
        region_mut(&mut p, id).holes = vec![island.clone()];
    }
    another_shape(&mut p, 10, 50, lid.clone(), |f| {
        f.kind = Kind::Edge;
        f.top = Some(6.0);
        f.floor = 5.0;
        f.edge = Some(EdgeShape {
            side: Side::Outside,
            width: 1.0,
            angle: Some(45.0),
            radius: None,
            along: None,
        });
    });
    // Every place the track might begin.
    for turn in 0..4 {
        let mut turned = lid.clone();
        turned.rotate_left(turn);
        region_mut(&mut p, 50).outer = turned;
        p.steps = vec![tied_chamfer("c", vec![50], "t-v90")];
        let said = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(
            said[0].contains("below the floor of shape 51 beside the edge, 3.1 mm deep: lessen the step's tip clearance from 0.2 mm to "),
            "{turn}: {said:?}"
        );
    }
    // With what the words say, it is cut.
    let said = build(&p, "c", Part::Pocket).unwrap_err().remove(0);
    let to: f64 = said
        .split("to ")
        .last()
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    if let Task::Chamfer { tip_clearance, .. } = &mut p.steps[0].task {
        *tip_clearance = to;
    }
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
}

/// A boss in a pocket, its top 2 mm below the pocket's rim, bevelled
/// round with a V-bit wide enough to reach the pocket's wall: the bit's
/// cone would shave the wall's top; refused, naming the wall's shape and
/// a bit narrow enough. With the wall low enough, it is cut. If this
/// fails, the cone takes a strip off the pocket's wall all along it,
/// which the simulation cannot hold against the model.
#[test]
fn a_chamfers_bit_is_held_against_the_parts_own_walls() {
    use crate::project::{EdgeShape, FeatureKind as Kind};
    let boss = square_ring(25.0, 9.0, 40.0, 19.0);
    let with_rim = |rim: f64| {
        let mut p = with_holes_and_edges(vec![]);
        p.design.as_mut().unwrap().regions.retain(|r| r.id != 30);
        another_shape(&mut p, 11, 40, square_ring(22.0, 6.0, 43.0, 22.0), |f| {
            f.top = Some(rim);
            f.floor = 2.0;
        });
        region_mut(&mut p, 40).holes = vec![boss.iter().rev().copied().collect()];
        // The boss's top, as the part's shapes have it: the pocket at
        // the height of its top, the boss in it; and the part's top at
        // the pocket's rim.
        another_shape(&mut p, 11, 42, square_ring(22.0, 6.0, 43.0, 22.0), |f| {
            f.top = Some(rim);
            f.floor = 4.0;
        });
        region_mut(&mut p, 10).feature.as_mut().unwrap().floor = rim;
        another_shape(&mut p, 11, 41, boss.clone(), |f| {
            f.kind = Kind::Edge;
            f.top = Some(4.0);
            f.floor = 3.0;
            f.edge = Some(EdgeShape {
                side: Side::Outside,
                width: 1.0,
                angle: Some(45.0),
                radius: None,
                along: None,
            });
        });
        p.steps = vec![tied_chamfer("c", vec![41], "t-v90")];
        p
    };
    let said = build(&with_rim(6.0), "c", Part::Pocket).unwrap_err();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("Going round shape 41, \"90° V Ø6\" would cut into the wall of shape 40, "),
        "{said:?}"
    );
    assert!(said[0].contains("choose a bit no more than 5."), "{said:?}");
    let preview = preview(&with_rim(5.5), "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
}

/// A chamfer after a pocket that leaves 1.5 mm on the floor its edge's
/// top is on, in the list: it comes down from above what was left, and
/// its bevel is where the model has it once the rest is taken. If this
/// fails, the bit comes fast down into the material that was left.
#[test]
fn a_chamfer_after_material_left_on_its_floor_comes_down_above_it() {
    let mut p = with_holes_and_edges(vec![
        tied_pocket("rough", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_chamfer("c", vec![31], "t-v90"),
        tied_pocket("finish", vec![10], &["t-six"]),
    ]);
    for id in ["rough", "finish"] {
        tie_of(&mut p, id).margin = 0.0;
    }
    tie_of(&mut p, "rough").leave = 1.5;
    let list = crate::timeline::timeline(&p).unwrap();
    for step in &list.steps {
        assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        assert_eq!(step.problems, [], "{}", step.step_id);
    }
    // The bevel's depths are the model's: from 2 mm at 0.5 out from the
    // rim to 2.5 at it.
    let built = build(&p, "c", Part::Pocket).unwrap();
    let deepest = ends(&built).iter().map(|q| q[2]).fold(0.0, f64::min);
    let alone = build(&with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-v90")]), "c", Part::Pocket).unwrap();
    let alone_deepest = ends(&alone).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest - alone_deepest).abs() < 1e-6, "{deepest} {alone_deepest}");
}

/// A wide inside bevel with a narrow V-bit: its first layers come down
/// over the material beside the opening, which its own preview takes as
/// gone to the edge's top as far as the bevel and the bit reach. If
/// this fails, the step's own preview says a rapid goes into material the
/// list knows is gone.
#[test]
fn a_wide_inside_bevels_own_preview_takes_the_material_above_it_as_gone() {
    let mut p = with_holes_and_edges(vec![]);
    {
        let f = region_mut(&mut p, 31).feature.as_mut().unwrap();
        let edge = f.edge.as_mut().unwrap();
        edge.angle = Some(60.0);
        edge.width = 3.0;
        f.floor = 6.0 - 3.0 / 60f64.to_radians().tan();
    }
    let mut narrow = p.tools.iter().find(|t| t.id == "t-v90").unwrap().clone();
    narrow.id = "t-v120".into();
    narrow.name = "120° V Ø3.175".into();
    narrow.tip_angle = Some(120.0);
    narrow.diameter = 3.175;
    narrow.shank_diameter = 3.175;
    p.tools.push(narrow);
    p.steps = vec![tied_chamfer("c", vec![31], "t-v120")];
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert!(preview.built.notes.iter().any(|n| n.contains("layers")), "{:?}", preview.built.notes);
}

/// What a step leaves above floors is for floors: a lifted part's
/// outline, and a hole through it, go to the part's bottom whatever is
/// left. If this fails, a hole meets the part's bottom narrower than it
/// is, and the outline leaves the part on a skin of waste.
#[test]
fn what_is_left_above_floors_is_not_left_above_a_parts_bottom() {
    let mut p = with_holes_and_edges(vec![tied_contour("c", vec![20], false)]);
    tie_of(&mut p, "c").leave = 0.5;
    let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
    assert_eq!(cuts[0].depth, Some(8.0 - 1.5));
    through_hole(&mut p, 36, [60.0, 30.0], 3.0, 7.5);
    {
        let f = region_mut(&mut p, 36).feature.as_mut().unwrap();
        f.model = 2;
        f.floor = 1.5;
    }
    region_mut(&mut p, 36).layer = 2;
    p.steps = vec![tied_drilling("d", vec![36], "t-drill")];
    tie_of(&mut p, "d").leave = 0.5;
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!((cut_over(&built, [60.0, 30.0], 1e-6).0 + (6.5 + drill_point_3())).abs() < 1e-3);
}

/// Material left above the floors that is not left on a shape cut right
/// through, on a part's outline or down to its bottom is said once for the
/// step, naming those shapes. If this fails, a leave that does nothing is
/// not said, or is said for a step that has none, or once for each shape.
#[test]
fn a_leave_that_does_nothing_is_said_once_for_the_step() {
    let said = |b: &Built| -> Vec<String> {
        b.notes
            .iter()
            .filter(|n| n.contains("left above the floors was asked for"))
            .cloned()
            .collect()
    };
    // A contour round the lifted part's outline (20), and the first
    // part's (13), cut to their parts' bottoms.
    let mut p = with_holes_and_edges(vec![tied_contour("c", vec![20], false)]);
    tie_of(&mut p, "c").leave = 0.5;
    let notes = said(&build(&p, "c", Part::Pocket).unwrap());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("0.5 mm left above the floors was asked for, and none is left on shape 20:"), "{}", notes[0]);
    assert!(notes[0].contains("draw a shape with its own depth"));
    // Several shapes: still one note, naming each.
    p.steps = vec![tied_contour("c", vec![13, 20], false)];
    tie_of(&mut p, "c").leave = 0.5;
    let notes = said(&build(&p, "c", Part::Pocket).unwrap());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("shapes 13 and 20"), "{}", notes[0]);
    // Nothing asked for, nothing said.
    tie_of(&mut p, "c").leave = 0.0;
    assert!(said(&build(&p, "c", Part::Pocket).unwrap()).is_empty());
    // A pocket on floors that take it.
    let mut p = with_holes_and_edges(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
    tie_of(&mut p, "p").leave = 0.5;
    assert!(said(&build(&p, "p", Part::Pocket).unwrap()).is_empty());
    // A pocket on the outline of a part lifted off the bottom, and one
    // on the first part's outline: its areas take the leave, so none is said.
    for outline in [13, 20] {
        let mut p = with_holes_and_edges(vec![tied_pocket("p", vec![outline], &["t-endmill"])]);
        tie_of(&mut p, "p").leave = 0.5;
        if let Ok(built) = build(&p, "p", Part::Pocket) {
            assert!(said(&built).is_empty(), "{outline}: {:?}", built.notes);
        }
    }
    // A step mixing shapes that take the leave (11) with one that does
    // not (12, right through): only the latter is named.
    let mut p = with_holes_and_edges(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
    tie_of(&mut p, "p").leave = 0.5;
    let notes = said(&build(&p, "p", Part::Pocket).unwrap());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("none is left on shape 12:"), "{}", notes[0]);
    assert!(!notes[0].contains("11"), "{}", notes[0]);
    // A drilling: a hole right through (12) is named, a blind one (14) is not.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 14], "t-drill")]);
    tie_of(&mut p, "d").leave = 0.3;
    let notes = said(&build(&p, "d", Part::Pocket).unwrap());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("none is left on shape 12:"), "{}", notes[0]);
    let mut blind = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    tie_of(&mut blind, "d").leave = 0.3;
    assert!(said(&build(&blind, "d", Part::Pocket).unwrap()).is_empty());
    // Leave 0 on a contour right through: nothing asked, nothing said.
    let mut p = with_holes_and_edges(vec![tied_contour("c", vec![13], false)]);
    tie_of(&mut p, "c").leave = 0.0;
    assert!(said(&build(&p, "c", Part::Pocket).unwrap()).is_empty());
    // A joined file carries the note once, with its part's name.
    let mut p = with_holes_and_edges(vec![
        tied_contour("c", vec![20], false),
        tied_pocket("p", vec![11], &["t-endmill"]),
    ]);
    tie_of(&mut p, "c").leave = 0.5;
    tie_of(&mut p, "p").leave = 0.5;
    let ids = vec!["c".to_string(), "p".to_string()];
    let joined = build_combined(&p, &ids).unwrap();
    let notes = said(&joined);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains(": 0.5 mm left above the floors"), "{}", notes[0]);
    assert!(notes[0].contains("none is left on shape 20:"), "{}", notes[0]);
}

/// A pointed or flat hole whose bottom is the stock's bottom, and no
/// hole right through: refused in words, as a drawn drilling to the
/// bottom is. If this fails, the drill's tip ends on the spoilboard
/// with nothing said, or a pointed hole is said to be of no known depth.
#[test]
fn a_blind_hole_on_the_stocks_bottom_is_refused_in_words() {
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
    region_mut(&mut p, 30).feature.as_mut().unwrap().floor = 0.0;
    assert_eq!(
        build(&p, "d", Part::Pocket).unwrap_err(),
        ["Shape 30 has its flat floor on the stock's bottom, and is no hole right through: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."]
    );
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    region_mut(&mut p, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().tip = Some(0.0);
    assert_eq!(
        build(&p, "d", Part::Pocket).unwrap_err(),
        ["Shape 14 ends in a point on the stock's bottom: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."]
    );
    // With material left above, it is drilled short of the bottom.
    tie_of(&mut p, "d").leave = 0.5;
    assert!(build(&p, "d", Part::Pocket).is_ok());
}

/// The words of a drilling, true in each case: a narrower drill with
/// the hole's angle goes to the point; a hole whose point's depth is not
/// known; a flat floor with material left above it; a drill to a point less
/// what is left. If this fails, the words say what the file does not.
#[test]
fn a_drillings_words_say_what_it_does() {
    // A drill of 2 mm with the hole's angle in a hole of 3: to its point.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill2")]);
    let mut two = twist_drill();
    two.id = "t-drill2".into();
    two.name = "Ø2 Drill".into();
    two.diameter = 2.0;
    p.tools.push(two);
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!(!built.warnings.iter().any(|w| w.contains("blunter")), "{:?}", built.warnings);
    let tip = 8.0 - (2.0 - drill_point_3());
    assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + tip).abs() < 1e-3);
    assert!(built.notes.iter().any(|n| n.starts_with("Shape 14 is drilled to its point")));
    // A hole whose point's depth is not known.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    region_mut(&mut p, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().tip = None;
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!(built.warnings.contains(
        &"Shape 14 ends in a point whose depth is not known: the drill's tip goes down to where the hole's full width ends, 6 mm deep, and no further.".to_string()
    ));
    assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + 6.0).abs() < 1e-3);
    // A flat floor with 0.5 mm left above it.
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
    tie_of(&mut p, "d").leave = 0.5;
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!(built.warnings.iter().any(|w| w.ends_with(&format!(
        "its full width ends {} mm above where it stops, 0.5 mm above the floor. An end mill plunged cuts it flat.",
        num((drill_point_3() * 100.0).round() / 100.0)
    ))), "{:?}", built.warnings);
    assert!((cut_over(&built, [25.0, 18.0], 1e-6).0 + 3.5).abs() < 1e-3);
}

/// Edges with different shapes beside them are each named in what is to
/// be cut first. If this fails, the step names only one, and the other
/// edge's neighbour is not cut first.
#[test]
fn a_chamfer_names_what_is_to_be_cut_beside_each_edge() {
    let p = with_holes_and_edges(vec![tied_chamfer("c", vec![15, 31], "t-v90")]);
    let built = build(&p, "c", Part::Pocket).unwrap();
    let first = built.before.iter().find(|b| b.contains("has been cut") || b.contains("have been cut")).unwrap();
    assert!(first.starts_with("Run this after the part's outline and shape 11 have been cut.") || first.starts_with("Run this after shape 11 and the part's outline have been cut."), "{first}");
}

/// A bevel wider than its bit cuts from one track: in layers, said once
/// for its width; and one on a shape too narrow for it is refused. If
/// this fails, the bit's body runs through material on a wide bevel, or a
/// bevel is cut past the far side of a narrow shape.
#[test]
fn a_wide_bevel_is_cut_in_layers_and_a_narrow_shape_refused() {
    let mut p = with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]);
    {
        let f = region_mut(&mut p, 33).feature.as_mut().unwrap();
        f.edge.as_mut().unwrap().width = 2.9;
        f.floor = 7.5 - 2.9;
    }
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let notes: Vec<&String> = preview.built.notes.iter().filter(|n| n.contains("layers")).collect();
    assert_eq!(notes.len(), 1, "{:?}", preview.built.notes);
    assert!(notes[0].contains("so a 2.9 mm bevel is cut in"), "{notes:?}");
    // The narrowest V-bit the project carries that cuts it from one track
    // is named, whatever their order; the page reads the note so
    // (`withOneTrackBit` in web/src/model/edgeBits.ts, which a test there
    // pins to this sentence: LAYERED in edgeBits.test.ts. Change one, change both).
    assert!(notes[0].starts_with("\"90° V Ø6\" bevels "), "{notes:?}");
    assert!(notes[0].contains(" mm from one track, so a 2.9 mm bevel is cut in "), "{notes:?}");
    assert!(notes[0].ends_with(" times round each outline. \"90° V Ø12\" would cut it from one track."), "{notes:?}");
    let mut wider = p.tools.iter().find(|t| t.id == "t-v90-wide").unwrap().clone();
    wider.id = "t-v90-wider".into();
    wider.name = "90° V Ø20".into();
    wider.diameter = 20.0;
    p.tools.insert(0, wider);
    let again = super::preview(&p, "c", Part::Pocket).unwrap();
    let note = again.built.notes.iter().find(|n| n.contains("layers")).unwrap();
    assert!(note.ends_with("\"90° V Ø12\" would cut it from one track."), "{note}");
    region_mut(&mut p, 33).outer = square_ring(60.0, 20.0, 61.0, 22.0);
    assert_eq!(
        build(&p, "c", Part::Pocket).unwrap_err(),
        ["Shape 33 is too narrow for its bevel, 2.9 mm wide."]
    );
}

/// What the page asks of the tools of the owner's list, which the core
/// does not see, to name one that cuts a bevel from one track: the same
/// width the chamfer itself judges by. If this fails, the page names a
/// bit the core would cut in layers too, or none where one would do.
#[test]
fn the_page_is_told_how_wide_each_v_bit_bevels_from_one_track() {
    let p = with_holes_and_edges(vec![]);
    let tools: Vec<Tool> = ["t-v90", "t-v90-wide", "t-round2", "t-drill"]
        .iter()
        .map(|id| p.tools.iter().find(|t| t.id == *id).unwrap().clone())
        .collect();
    let widths = one_track_widths(&tools, 0.2);
    for (tool, width) in tools.iter().zip(&widths) {
        match edge_bit(tool) {
            Some(bit @ EdgeBit::V { .. }) => {
                assert_eq!(*width, Some(chamfer::one_track_width(&bit, 0.2)), "{}", tool.id)
            }
            _ => assert_eq!(*width, None, "{}", tool.id),
        }
    }
    // A wider V-bit bevels wider; more clearance, narrower.
    assert!(widths[1].unwrap() > widths[0].unwrap());
    assert!(one_track_widths(&tools, 0.6)[0].unwrap() < widths[0].unwrap());
    assert_eq!(one_track_widths(&tools[2..], 0.2), [None, None]);
}

/// A hole through a part lifted less than a drill's point goes through
/// the stock by its point, and says so. If this fails, the drill's point
/// cuts into the spoilboard unsaid.
#[test]
fn a_hole_through_a_part_lifted_less_than_the_point_says_where_the_point_goes() {
    let mut p = with_holes_and_edges(vec![]);
    through_hole(&mut p, 36, [60.0, 30.0], 3.0, 7.5);
    {
        let f = region_mut(&mut p, 36).feature.as_mut().unwrap();
        f.model = 2;
        f.top = Some(6.5);
        f.floor = 0.5;
    }
    region_mut(&mut p, 36).layer = 2;
    p.design.as_mut().unwrap().models[1].lift = 0.5;
    p.steps = vec![tied_drilling("d", vec![36], "t-drill")];
    let built = build(&p, "d", Part::Pocket).unwrap();
    let past = 7.5 + drill_point_3() - 8.0;
    assert!((built.stock.through - past).abs() < 1e-9);
    assert!(built.before.contains(&format!(
        "Put a spoilboard under the stock: the drill's point goes {} mm past its bottom.",
        num((past * 100.0).round() / 100.0)
    )));
}

/// An end mill through a hole as wide as it: the stock's through cut
/// past the bottom, and its words. If this fails, an end mill stops
/// short of the bottom, or its plunge is unsaid.
#[test]
fn an_end_mill_goes_through_a_hole_as_wide_as_it() {
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-endmill")]);
    region_mut(&mut p, 12).outer = circle_ring([15.0, 12.0], 3.175);
    region_mut(&mut p, 12).feature.as_mut().unwrap().hole.as_mut().unwrap().diameter = 3.175;
    let built = build(&p, "d", Part::Pocket).unwrap();
    assert!((cut_over(&built, [15.0, 12.0], 1e-6).0 + 8.2).abs() < 1e-6);
    assert!((built.stock.through - 0.2).abs() < 1e-9);
    assert!(built.before.contains(&"Put a spoilboard under the stock: the end mill goes 0.2 mm past its bottom.".to_string()));
    assert!(built.warnings.iter().any(|w| w.contains("is plunged straight down")));
}

/// A drill as wide as its shank only up to its shoulder is refused for a
/// hole its shank would go into. If this fails, the shank is driven into
/// the material round the hole.
#[test]
fn a_drills_shank_is_held_to_its_shoulder() {
    let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]);
    let drill = p.tools.iter_mut().find(|t| t.id == "t-drill").unwrap();
    drill.shank_diameter = 6.0;
    drill.shoulder_length = Some(4.0);
    let said = build(&p, "d", Part::Pocket).unwrap_err();
    assert_eq!(
        said,
        ["Shape 12 is drilled 9.1 mm deep, but \"Ø3 Drill\" is as wide as its shank, 6 mm, from 4 mm up."]
    );
}

/// A tied chamfer in one file with other steps, and in the list after
/// what is beside its edge. If this fails, a file for the stock refuses
/// it, or the list finds it in material.
#[test]
fn a_tied_chamfer_goes_into_one_file_and_into_the_list() {
    let mut p = with_holes_and_edges(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_chamfer("c", vec![31], "t-v90"),
    ]);
    tie_of(&mut p, "top").margin = 0.0;
    let ids = vec!["top".to_string(), "bore".to_string(), "c".to_string()];
    let joined = preview_combined(&p, &ids).unwrap();
    assert_eq!(joined.problems, []);
    assert_eq!(tool_changes(&joined.built).len(), 3);
    for step in &crate::timeline::timeline(&p).unwrap().steps {
        assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
    }
}

/// A chamfer shapes its edge where the model has it, though a step
/// before leaves material on the face round it: what is left there is not
/// its own to start above. If this fails, a bevel is cut too high by
/// what another step leaves.
#[test]
fn a_chamfer_starts_at_its_edge_whatever_is_left_round_it() {
    let mut p = with_holes_and_edges(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_chamfer("c", vec![31], "t-v90"),
    ]);
    tie_of(&mut p, "top").leave = 0.5;
    let cuts = crate::heights::shape_cuts(&p, &p.steps[1]).unwrap();
    assert_eq!(cuts[0].start, 2.0);
}

/// What keeps a pocket or a contour tied to the model from being cut is
/// said as `heights` says it, and nothing is made. If this fails, a step
/// with a lost shape, a drawn shape or a part that does not fit is cut
/// all the same, or refused for something else.
#[test]
fn a_tied_pocket_or_contour_is_refused_for_what_its_shapes_cannot_be() {
    let p = crate::project::tests::sample_with_model_shapes();
    let said = build(&p, "m-lost", Part::Pocket).unwrap_err();
    assert_eq!(
        said,
        ["1 of its shapes is not in the part's new STEP file (shape 16): take it out, or choose another."]
    );
    let mut mixed = p.clone();
    mixed.steps.iter_mut().find(|s| s.id == "m-contour").unwrap().region_ids.push(0);
    assert!(build(&mixed, "m-contour", Part::Pocket).unwrap_err()[0]
        .starts_with("The part's shapes and drawn shapes: not in one operation."));
    let mut thin = p.clone();
    thin.base.thickness = 5.0;
    assert!(build(&thin, "m-pocket", Part::Pocket).unwrap_err()[0]
        .ends_with("So shapes 10, 11 and 12 are not cut."));
    // A pocket has no second part, tied or not.
    assert!(build(&on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]), "p", Part::Plug).is_err());
}

// Steps tied to the model, on hand-made shapes of a part.

/// An end mill of 6 mm.
fn six() -> Tool {
    Tool {
        id: "t-six".into(),
        flute_length: Some(22.0),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 1000.0, 300.0, 2.4, 2.0)],
        ..Tool::new("Ø6 end mill", ToolKind::FlatEnd, 6.0)
    }
}

/// A square from one corner to the other, counter-clockwise.
fn square_ring(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// The sample with a model's shapes, in a stock 8 mm thick and with
/// `steps` alone. Its first part, 6 mm high, stands on the stock's
/// bottom, its top 2 mm below the surface. Of it: its top (10), open all
/// round, running 6 mm into the waste and past the stock's corner; a
/// counterbore from its top down to 3 mm above the stock's bottom (11,
/// 10 to 20 by 8 to 16); a hole 4 mm square right through the
/// counterbore's floor (12, 13 to 17 by 10 to 14); its outline (13, 5
/// to 45 by 4 to 24), with the hole through it. The second part is
/// lifted 1.5 mm off the stock's bottom: its outline (20). An end mill
/// of 6 mm beside the sample's of 3.175.
fn on_a_part(steps: Vec<Step>) -> Project {
    let mut p = crate::project::tests::sample_with_model_shapes();
    p.base.thickness = 8.0;
    let hole = square_ring(13.0, 10.0, 17.0, 14.0);
    for r in &mut p.design.as_mut().unwrap().regions {
        match r.id {
            12 => r.outer = hole.clone(),
            13 => r.holes.clear(),
            _ => {}
        }
    }
    p.tools.push(six());
    p.steps = steps;
    p
}

/// A step of the sample tied to the model, with nothing left above
/// the floors and the tool let past the part's open edges.
fn tied_step(id: &str, shapes: Vec<u32>, task: Task) -> Step {
    let sample = crate::project::tests::sample_with_model_shapes();
    let template = sample.steps.iter().find(|s| s.id == "m-pocket").unwrap();
    Step {
        id: id.into(),
        name: id.into(),
        region_ids: shapes,
        task,
        from_model: Some(crate::project::FromModel::default()),
        ..template.clone()
    }
}

/// A pocket tied to the model, with these end mills. Its typed depths
/// would cut every shape 1 mm deep from the surface.
fn tied_pocket(id: &str, shapes: Vec<u32>, tools: &[&str]) -> Step {
    tied_step(
        id,
        shapes,
        Task::Pocket {
            depth: 1.0,
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: tools.iter().map(|t| t.to_string()).collect(),
            rest: false,
        },
    )
}

/// A contour tied to the model with the sample's end mill. Its typed
/// numbers would cut inside, 1 mm deep.
fn tied_contour(id: &str, shapes: Vec<u32>, tabs: bool) -> Step {
    tied_step(
        id,
        shapes,
        Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::Inside,
            depth: Some(1.0),
            start_depth: 0.0,
            tabs,
            tool_id: Some("t-endmill".into()),
        },
    )
}

fn tie_of<'a>(p: &'a mut Project, id: &str) -> &'a mut crate::project::FromModel {
    let step = p.steps.iter_mut().find(|s| s.id == id).unwrap();
    step.from_model.as_mut().unwrap()
}

fn area_of(p: &Project, id: u32) -> Region {
    p.design.as_ref().unwrap().placed_regions(&[id]).remove(0)
}

/// Checks the simulated stock against what each shape may be cut to:
/// every cell in the shapes no deeper than the deepest of those it lies
/// in allows, and every cell outside them, where nothing was gone
/// before, uncut. Cells within `edge` of an outline are left out, for
/// the grid and what the file's own simulation takes as gone round a
/// shape. Returns how many cells lie in the shapes.
fn no_deeper_than(preview: &Preview, floors: &[(Region, f64)], edge: f64) -> usize {
    let map = &preview.map;
    let mut inside = 0;
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let q = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            if floors.iter().any(|(r, _)| r.distance_to_boundary(q) < edge) {
                continue;
            }
            let most = floors
                .iter()
                .filter(|(r, _)| r.contains(q))
                .map(|(_, depth)| *depth)
                .fold(None, |most: Option<f64>, d| Some(most.map_or(d, |m| m.max(d))));
            match most {
                Some(depth) => {
                    inside += 1;
                    assert!(z >= -depth - 1e-3, "cut to {z} at {q:?}, below {depth}");
                }
                None => assert_eq!(z, 0.0, "cut outside the shapes at {q:?}"),
            }
        }
    }
    inside
}

fn sampled(preview: &Preview, at: [f64; 2]) -> f64 {
    preview.map.sample(at[0], at[1]).unwrap() as f64
}

/// Where each cutting move of a built file ends, in order.
fn ends(built: &Built) -> Vec<[f64; 3]> {
    built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
        .map(|s| s.to)
        .collect()
}

fn near(a: Option<[f64; 4]>, b: [f64; 4]) -> bool {
    a.is_some_and(|a| (0..4).all(|k| (a[k] - b[k]).abs() < 1e-6))
}

/// The tool changes of a built file, in order: the numbers loaded.
fn tool_changes(built: &Built) -> Vec<u32> {
    built
        .program
        .moves
        .iter()
        .filter_map(|m| match m {
            Move::ToolChange { number } => Some(*number),
            _ => None,
        })
        .collect()
}

/// Decision 8: a counterbore selected alone is cleared as a whole disc,
/// over the hole in its floor as well, down to its own floor and no
/// deeper, from where it starts. If this fails, a shape is cut into what
/// is deeper inside it, or below its floor into the part, or not cut
/// whole.
#[test]
fn a_counterbore_alone_is_cleared_as_a_whole_disc_to_its_floor() {
    let p = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    // Over the hole too, 5 mm down, and no deeper anywhere.
    assert!((sampled(&preview, [15.0, 12.0]) + 5.0).abs() < 1e-4);
    assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
    let deepest = cuts(built).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest + 5.0).abs() < 1e-6, "{deepest}");
    // And from 2 mm down, where the counterbore starts: the material above
    // is the part's top, which this step does not cut.
    let highest = ends(built).iter().map(|q| q[2]).fold(f64::MIN, f64::max);
    assert!((highest + 2.0).abs() < 1e-6, "{highest}");
    assert!(no_deeper_than(&preview, &[(area_of(&p, 11), 5.0)], 0.3) > 1000);
    assert_eq!(built.stock.through, 0.0);
    assert_eq!(
        built.before,
        ["Run this after the material above 2 mm is gone: its shapes start at the part's top."]
    );
    assert!(!built.notes.iter().any(|n| n.contains("right through")));
}

/// With the hole selected as well, it is cut right through, starting
/// from the counterbore's floor, which the same step cut first. If this
/// fails, the tool goes down into the hole through material the step has
/// not taken yet (a rapid move through the stock), the hole is not cut
/// through, or the counterbore is cut deeper than its floor.
#[test]
fn a_hole_in_a_counterbore_goes_right_through_from_the_counterbores_floor() {
    let p = on_a_part(vec![tied_pocket("p", vec![12, 11], &["t-endmill"])]);
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    // The counterbore to 5 mm, the hole through the stock and 0.2 past.
    assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
    assert!(sampled(&preview, [15.0, 12.0]) <= -8.0);
    let floors = [(area_of(&p, 11), 5.0), (area_of(&p, 12), f64::INFINITY)];
    no_deeper_than(&preview, &floors, 0.3);
    // Every cut below the counterbore's floor is in the hole, and none
    // starts above that floor there.
    let hole = offset(&[area_of(&p, 12)], 0.01);
    for q in cuts(built).iter().filter(|q| q[2] < -5.0 - 1e-6) {
        assert!(hole[0].contains([q[0], q[1]]), "{q:?}");
    }
    // The counterbore first, down to its floor, the hole after it.
    let moves = cuts(built);
    let first_in_hole = moves.iter().position(|q| q[2] < -5.0 - 1e-6).unwrap();
    assert!(moves[..first_in_hole].iter().any(|q| (q[2] + 5.0).abs() < 1e-6));
    assert!((moves[first_in_hole - 1][2] + 5.0).abs() < 1e-6);
    assert!((built.stock.through - 0.2).abs() < 1e-9);
    assert!(built
        .notes
        .contains(&"Shape 12 is cut right through the stock, as it goes through the part.".to_string()));
    assert!(built
        .before
        .contains(&"Put a spoilboard under the stock: the pocket goes 0.2 mm past its bottom.".to_string()));
    // Only the counterbore expects material gone above it: the step cuts
    // what is above the hole itself.
    assert_eq!(
        built.before[0],
        "Run this after the material above 2 mm is gone: shape 11 starts at the part's top."
    );
    // The file's own simulation takes only that as gone.
    let gone = built.gone.as_ref().unwrap();
    assert_eq!(gone.areas.len(), 1);
    assert_eq!(gone.areas[0].1, 2.0);
}

/// A shape inside another starts from that one's floor, which must be
/// cut first. Alone, its file is simulated with the material above it gone,
/// and says so before it runs; in the list, where nothing cut it, the
/// simulation finds the material there. If this fails, a step that plunges
/// into standing material goes through the list unsaid, or one after the
/// step that cleared the way is said to.
#[test]
fn an_inner_shape_without_the_one_round_it_is_found_in_the_list() {
    let alone = on_a_part(vec![tied_pocket("hole", vec![12], &["t-endmill"])]);
    let preview = preview(&alone, "hole", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(
        preview.built.before[0],
        "Run this after the material above 5 mm is gone over shape 12, where it starts."
    );
    let list = crate::timeline::timeline(&alone).unwrap();
    assert!(
        list.steps[0]
            .problems
            .iter()
            .any(|p| p.message == "a rapid move goes through the stock"),
        "{:?}",
        list.steps[0].problems
    );
    // After the steps that clear the part's top and the counterbore.
    let mut after = on_a_part(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_pocket("hole", vec![12], &["t-endmill"]),
    ]);
    tie_of(&mut after, "top").margin = 0.0;
    let list = crate::timeline::timeline(&after).unwrap();
    for step in &list.steps {
        assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        assert_eq!(step.problems, [], "{}", step.step_id);
    }
    // After a facing down to the part's top instead of the first.
    let mut faced = after.clone();
    faced.steps[0] = Step {
        from_model: None,
        region_ids: vec![11],
        task: Task::Facing {
            above: 0.0,
            above_auto: false,
            depth: 2.0,
            start_depth: 0.0,
            margin: 3.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            tool_id: Some("t-six".into()),
        },
        ..faced.steps[0].clone()
    };
    let list = crate::timeline::timeline(&faced).unwrap();
    for step in &list.steps {
        assert_eq!(step.problems, [], "{}", step.step_id);
    }
}

/// The tools go round the bands, not the bands round the tools: each
/// tool is loaded once and clears every height it can, the shallowest
/// first, and the smallest takes what the larger left and the walls.
/// If this fails, a tool is changed in the middle of the step's bands,
/// or loaded twice, or a band is cut below its floor, or the time and
/// the lines do not follow the moves.
#[test]
fn two_end_mills_over_several_heights_are_each_loaded_once() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
    tie_of(&mut p, "p").margin = 0.0;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(tool_changes(built), [1, 2]);
    assert_eq!(built.stats.tool_changes, 2);
    assert_eq!(built.stats.tools, ["Ø6 end mill", "Ø3.175×22 1F Downcut"]);
    // The 6 mm clears the top and the counterbore, shallowest first, and
    // does not fit in the hole; the smaller clears all three.
    let depths_of = |tool: u32| -> Vec<f64> {
        let mut seen: Vec<f64> = Vec::new();
        for s in built.interpreted.segments.iter().filter(|s| s.tool == tool && !s.rapid) {
            let z = (s.to[2] * 1000.0).round() / 1000.0;
            if seen.last() != Some(&z) {
                seen.push(z);
            }
        }
        seen
    };
    let floors = |tool: u32| -> Vec<f64> {
        let mut lowest: Vec<f64> = Vec::new();
        for z in depths_of(tool) {
            for floor in [-2.0, -5.0, -8.2] {
                if (z - floor).abs() < 1e-9 && !lowest.contains(&floor) {
                    lowest.push(floor);
                }
            }
        }
        lowest
    };
    assert_eq!(floors(1), [-2.0, -5.0]);
    assert_eq!(floors(2), [-2.0, -5.0, -8.2]);
    let part = area_of(&p, 13);
    let floors = [
        (Region::new(part.outer.clone()), 2.0),
        (area_of(&p, 11), 5.0),
        (area_of(&p, 12), f64::INFINITY),
    ];
    no_deeper_than(&preview, &floors, 0.3);
    // Time and lines, and more of both for more heights.
    assert!(built.stats.lines > 0 && built.stats.minutes > 0.0);
    let one = on_a_part(vec![tied_pocket("p", vec![11], &["t-six", "t-endmill"])]);
    let one = build(&one, "p", Part::Pocket).unwrap();
    assert!(one.stats.lines > 0 && one.stats.minutes > 0.0);
    assert!(built.stats.lines > one.stats.lines);
    assert!(built.stats.minutes > one.stats.minutes);
    assert!(built.stats.cutting_length > one.stats.cutting_length);
}

/// What is left above the floors is left above the floor of each
/// shape, and a shape inside starts where the one round it ends, so
/// that its tool goes down onto material that is there and no lower. If
/// this fails, the floors are cut to the model's numbers less nothing,
/// or the hole is begun inside the material that was left.
#[test]
fn what_is_left_above_the_floors_is_left_above_each() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
    tie_of(&mut p, "p").leave = 0.5;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert!((sampled(&preview, [11.5, 9.5]) + 4.5).abs() < 1e-4);
    assert!(sampled(&preview, [15.0, 12.0]) <= -8.0);
    let built = &preview.built;
    // Nothing in the hole between where the counterbore ends and where
    // the model has the hole begin: the hole's first cut is at 4.5 mm,
    // not 5.
    let moves = cuts(built);
    let first = moves.iter().position(|q| q[2] < -4.5 - 1e-6).unwrap();
    assert!((moves[first - 1][2] + 4.5).abs() < 1e-6, "{:?}", moves[first - 1]);
    // From 1.5 mm, the part's top less what is left above it.
    assert_eq!(
        built.before[0],
        "Run this after the material above 1.5 mm is gone: shape 11 starts at the part's top."
    );
}

/// An open area runs into the waste as far as the stock's edge, and no
/// further, with the tool let past the part's open edges; kept inside
/// the part, it is cut off at the part's outline. If this fails, a tool
/// meant to stay off a clamp beside the part runs past its edge, or an
/// open area is said to lie outside the stock, or cut there.
#[test]
fn an_open_area_is_cut_to_the_stock_or_kept_inside_the_part() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]);
    let outside = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(outside.problems, []);
    // Past the part's outline, to the stock's edge and not past it.
    assert!((sampled(&outside, [2.0, 15.0]) + 2.0).abs() < 1e-4);
    assert!((sampled(&outside, [48.0, 26.0]) + 2.0).abs() < 1e-4);
    assert!((sampled(&outside, [0.05, 15.0]) + 2.0).abs() < 1e-4);
    for q in cuts(&outside.built) {
        assert!(q[0] >= 3.0 - 1e-3 && q[1] >= 3.0 - 1e-3, "{q:?}");
    }
    assert!(
        !outside.built.warnings.iter().any(|w| w.contains("outside the stock")),
        "{:?}",
        outside.built.warnings
    );
    // From the stock's corner; on the right, short of the second part.
    let [x0, y0, x1, y1] = outside.built.shapes.unwrap();
    assert!(x0.abs() < 1e-6 && y0.abs() < 1e-6 && (y1 - 30.0).abs() < 1e-6, "{x0} {y0} {y1}");
    assert!(x1 < 51.0 + 1e-6, "{x1}");
    // Kept inside the part, nothing outside its outline is cut.
    tie_of(&mut p, "p").margin = 0.0;
    let inside = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(inside.problems, []);
    let part = Region::new(area_of(&p, 13).outer.clone());
    assert!(no_deeper_than(&inside, &[(part, 2.0)], 0.3) > 1000);
    assert!((sampled(&inside, [10.0, 15.0]) + 2.0).abs() < 1e-4);
    assert_eq!(sampled(&inside, [2.0, 15.0]), 0.0);
    assert!(near(inside.built.shapes, [5.0, 4.0, 45.0, 24.0]), "{:?}", inside.built.shapes);
    // Neither warns that the tool is wider than the waste.
    for built in [&outside.built, &inside.built] {
        assert!(!built.warnings.iter().any(|w| w.contains("open edges")));
    }
}

/// A tool whose radius is more than an open area runs past the part's
/// edges leaves material on the part there, and is said to; kept inside the
/// part it is by choice. A part with no outline to keep the tool inside
/// is refused. If this fails, a corner is left on a part unsaid, or a
/// tool meant to stay inside a part is let past it.
#[test]
fn a_tool_wider_than_the_waste_is_said_and_a_part_without_an_outline_refused() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]);
    let design = p.design.as_mut().unwrap();
    let top = design.regions.iter_mut().find(|r| r.id == 10).unwrap();
    top.feature.as_mut().unwrap().open = Some(2.0);
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert_eq!(
        built
            .warnings
            .iter()
            .filter(|w| w.contains("open edges"))
            .collect::<Vec<_>>(),
        ["The radius of \"Ø6 end mill\" is 3 mm, and shape 10 runs only 2 mm past the part's open edges: the tool leaves material on the part where those edges meet its walls. Write the part's shapes anew for the tool (in Edit, with the part selected: Its file, Write the shapes anew), or choose a smaller one."]
    );
    // The smallest of two takes the corners: of it alone it is not said.
    p.steps[0] = tied_pocket("p", vec![10], &["t-six", "t-endmill"]);
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(!built.warnings.iter().any(|w| w.contains("open edges")));
    // The same for a contour round the area.
    p.steps[0] = Step {
        task: Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::Inside,
            depth: Some(1.0),
            start_depth: 0.0,
            tabs: false,
            tool_id: Some("t-six".into()),
        },
        ..p.steps[0].clone()
    };
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(built.warnings.iter().any(|w| w.starts_with("The radius of \"Ø6 end mill\" is 3 mm, and shape 10")));
    tie_of(&mut p, "p").margin = 0.0;
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(!built.warnings.iter().any(|w| w.contains("open edges")));
    // Without the part's outline there is nothing to keep it inside.
    p.design.as_mut().unwrap().regions.retain(|r| r.id != 13);
    assert_eq!(
        build(&p, "p", Part::Pocket).unwrap_err(),
        ["Shape 10 runs past the part's open edges, and the step keeps the tool inside the part, but the part's outline is not in the drawing to keep it to: write the part's shapes anew (in Edit, with the part selected: Its file, Write the shapes anew), or set Clear round the part to more than 0."]
    );
    // Let past them, it is cut to the stock's edge.
    tie_of(&mut p, "p").margin = crate::project::FromModel::MARGIN;
    assert!(build(&p, "p", Part::Pocket).is_ok());
}

/// A contour of the part's outline goes right through the stock with
/// tabs, and an area inside the part in the same step is cut inside,
/// from its own top to its own floor, before the part is cut free and
/// without tabs of its own. If this fails, the part is cut free before
/// what is cut inside it, an area is cut deeper than its floor or left
/// with tabs standing in its groove, or the tool is changed.
#[test]
fn a_tied_contour_cuts_the_outline_through_with_tabs_and_an_area_to_its_floor() {
    let p = on_a_part(vec![tied_contour("c", vec![13, 11], true)]);
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(tool_changes(built), [1]);
    assert!((built.stock.through - 0.2).abs() < 1e-9);
    // The area's groove inside it, from 2 mm to 5; then the outline,
    // outside the part, right through.
    let moves = ends(built);
    let area = area_of(&p, 11);
    // The outline from the stock's surface, above where the area starts.
    let outline = moves.iter().position(|q| q[2] > -2.0 + 1e-6).unwrap();
    assert!(outline > 0);
    for q in &moves[..outline] {
        assert!(area.contains([q[0], q[1]]), "{q:?}");
        assert!(q[2] >= -5.0 - 1e-6, "{q:?}");
    }
    assert!(moves[..outline].iter().any(|q| (q[2] + 5.0).abs() < 1e-6));
    let part = Region::new(area_of(&p, 13).outer.clone());
    let hole = area_of(&p, 12);
    for q in &moves[outline..] {
        let at = [q[0], q[1]];
        assert!(!part.contains(at) || hole.contains(at), "{q:?}");
    }
    assert!(moves[outline..].iter().any(|q| q[2] <= -8.2 + 1e-6));
    // Cut free beside the part, but for the tabs.
    let beside = (5..24).filter(|&y| sampled(&preview, [4.0, y as f64]) <= -8.0).count();
    assert!(beside > 10, "{beside}");
    // Inside the area, by its wall, down to its floor and no deeper.
    assert!((sampled(&preview, [10.3, 12.0]) + 5.0).abs() < 1e-4);
    // Tabs on the outline alone, as many as it has by itself.
    let alone = on_a_part(vec![tied_contour("c", vec![13], true)]);
    let alone = build(&alone, "c", Part::Pocket).unwrap();
    let tabs_of = |built: &Built| built.notes.iter().find(|n| n.contains(" tabs ")).cloned();
    assert!(tabs_of(built).is_some());
    assert_eq!(tabs_of(built), tabs_of(&alone));
    assert!(built
        .before
        .contains(&"Put a spoilboard under the stock: the cut goes 0.2 mm past its bottom.".to_string()));
    assert_eq!(
        built.before[0],
        "Run this after the material above 2 mm is gone: shape 11 starts at the part's top."
    );
}

/// A depth typed for the part's outline, which the part has right
/// through, short of the stock's bottom: the contour ends there, leaves
/// no tabs, needs no spoilboard, and its notes say why. Typed past the
/// bottom: it goes right through to the depth typed, with its tabs, and
/// the spoilboard's word says how far past. If this fails, a contour
/// does not end where the user typed, or frees a part with no tabs.
#[test]
fn a_tied_contour_ends_at_the_depth_typed() {
    let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
    tie_of(&mut p, "c").depths = [(13, 6.0)].into();
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    let deepest = cuts(built).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest + 6.0).abs() < 1e-6, "{deepest}");
    assert_eq!(built.stock.through, 0.0);
    assert!(!built.before.iter().any(|b| b.contains("spoilboard") || b.contains("tape")), "{:?}", built.before);
    assert!(built.notes.contains(
        &"Shape 13 goes right through in the part, and is cut to the depth typed, short of the stock's bottom: not through, and with no tabs."
            .to_string()
    ), "{:?}", built.notes);
    assert!(built
        .notes
        .contains(&"No tabs are left: they hold what is cut right through, and nothing is.".to_string()));
    // Past the bottom: through to the depth typed, with the tabs the
    // part's own depth gives, standing as thick as there.
    tie_of(&mut p, "c").depths = [(13, 8.5)].into();
    let past = preview_ok(&p, "c");
    let own = preview_ok(&on_a_part(vec![tied_contour("c", vec![13], true)]), "c");
    let deepest = cuts(&past.built).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest + 8.5).abs() < 1e-6, "{deepest}");
    assert!((past.built.stock.through - 0.5).abs() < 1e-9);
    assert!(past
        .built
        .before
        .contains(&"Put a spoilboard under the stock: the cut goes 0.5 mm past its bottom.".to_string()));
    let tabs_of = |built: &Built| built.notes.iter().find(|n| n.contains(" tabs ")).cloned();
    assert!(tabs_of(&past.built).is_some());
    assert_eq!(tabs_of(&past.built), tabs_of(&own.built));
    assert!(!past.built.notes.iter().any(|n| n.contains("depth typed")), "{:?}", past.built.notes);
    assert_eq!(past.built.tabs.len(), own.built.tabs.len());
    // The tabs stand as high above the stock's bottom as with the part's
    // own depth: their tops 1 mm above it.
    for preview in [&own, &past] {
        assert!(!preview.built.tabs.is_empty());
        for tab in &preview.built.tabs {
            let top = sampled(preview, tab.at);
            assert!((top + 7.0).abs() < 1e-3, "{top} at {:?}", tab.at);
        }
    }
    // A pocket typed past the bottom on an area is cut right through,
    // as typed, and its notes say so.
    let mut q = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
    tie_of(&mut q, "p").depths = [(11, 8.3)].into();
    let pocket = preview_ok(&q, "p");
    let deepest = cuts(&pocket.built).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest + 8.3).abs() < 1e-6, "{deepest}");
    assert!(pocket.built.notes.contains(&"Shape 11 is cut right through the stock, to the depth typed.".to_string()), "{:?}", pocket.built.notes);
    assert!(pocket
        .built
        .before
        .contains(&"Put a spoilboard under the stock: the pocket goes 0.3 mm past its bottom.".to_string()));
    // And short of its floor, to the depth typed, with nothing deeper.
    tie_of(&mut q, "p").depths = [(11, 4.0)].into();
    let pocket = preview_ok(&q, "p");
    let deepest = cuts(&pocket.built).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest + 4.0).abs() < 1e-6, "{deepest}");
    assert!(no_deeper_than(&pocket, &[(area_of(&q, 11), 4.0)], 0.3) > 1000);
    // Typed at the stock's thickness: right through, down to its bottom.
    tie_of(&mut p, "c").depths = [(13, 8.0)].into();
    let bottom = preview_ok(&p, "c");
    assert_eq!(bottom.built.stock.through, 0.0);
    assert!(bottom
        .built
        .before
        .contains(&"Put a spoilboard under the stock: the cut goes down to its bottom.".to_string()), "{:?}", bottom.built.before);
    assert_eq!(bottom.built.tabs.len(), own.built.tabs.len());
    // A through cut of 0 and no depth typed: said as it always was.
    let mut zero = on_a_part(vec![tied_contour("c", vec![13], true)]);
    zero.setup.through_cut = 0.0;
    let zero = preview_ok(&zero, "c");
    assert!(zero
        .built
        .before
        .contains(&"Put a spoilboard under the stock: the cut goes 0 mm past its bottom.".to_string()), "{:?}", zero.built.before);
    // Typed a hair short of the bottom, it is through and goes no
    // distance past it: its tabs stand as high as ever.
    tie_of(&mut p, "c").depths = [(13, 8.0 - 5e-7)].into();
    let hair = preview_ok(&p, "c");
    assert_eq!(hair.built.stock.through, 0.0);
    assert_eq!(hair.built.tabs.len(), own.built.tabs.len());
    for tab in &hair.built.tabs {
        assert!((sampled(&hair, tab.at) + 7.0).abs() < 1e-3);
    }
}

/// A depth typed is judged to the thousandth of a mm the G-code gives
/// it: a hair past the bottom is either through to the thousandth past
/// it, or down to the bottom, and the file, its simulation and its notes
/// say the same. If this fails, a file cuts deeper than the stock the
/// simulation thinks is gone, or a note says "0 mm past".
#[test]
fn a_depth_typed_is_judged_to_the_thousandth_the_file_gives() {
    let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
    for (typed, past) in [(8.0006, 0.001), (8.0004, 0.0), (8.0005, f64::NAN)] {
        tie_of(&mut p, "c").depths = [(13, typed)].into();
        let got = preview_ok(&p, "c");
        let through = got.built.stock.through;
        if !past.is_nan() {
            assert!((through - past).abs() < 1e-12, "{typed}: {through}");
        }
        let deepest = cuts(&got.built).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 8.0 + through).abs() < 1e-9, "{typed}: {deepest}, {through}");
        let spoilboard = got.built.before.iter().find(|b| b.starts_with("Put a spoilboard")).unwrap();
        if through > 0.0 {
            assert_eq!(spoilboard, &format!("Put a spoilboard under the stock: the cut goes {} mm past its bottom.", num(through)));
            assert_ne!(num(through), "0");
        } else {
            assert_eq!(spoilboard, "Put a spoilboard under the stock: the cut goes down to its bottom.");
        }
    }
}

/// Two shapes of one contour right through, one to a depth typed 1.5 mm
/// past the bottom (the lifted part's outline, 20) and one as the part
/// has it (the first part's outline, 13): each keeps its tabs as
/// high above the bottom, the spoilboard's word takes the larger, and
/// so does the stock. With no through cut set, a depth typed past the
/// bottom still goes past it. If this fails, a tab is cut thinner on a
/// deeper shape, or the spoilboard's word is too small.
#[test]
fn shapes_through_to_different_depths_keep_their_tabs() {
    let mut p = on_a_part(vec![tied_contour("c", vec![13, 20], true)]);
    tie_of(&mut p, "c").depths = [(20, 9.5)].into();
    let got = preview_ok(&p, "c");
    assert!((got.built.stock.through - 1.5).abs() < 1e-9);
    assert!(got
        .built
        .before
        .contains(&"Put a spoilboard under the stock: the cut goes 1.5 mm past its bottom.".to_string()), "{:?}", got.built.before);
    let (lifted, outline) = (area_of(&p, 20), area_of(&p, 13));
    let on = |area: &Region, at: Point| area.distance_to_boundary(at) < 3.0;
    assert!(got.built.tabs.iter().any(|t| on(&lifted, t.at)), "no tab on the lifted part");
    assert!(got.built.tabs.iter().any(|t| on(&outline, t.at)), "no tab on the outline");
    let deepest = |area: &Region| {
        cuts(&got.built).iter().filter(|q| on(area, [q[0], q[1]])).map(|q| q[2]).fold(0.0, f64::min)
    };
    assert!((deepest(&lifted) + 9.5).abs() < 1e-6 && (deepest(&outline) + 8.2).abs() < 1e-6);
    for tab in &got.built.tabs {
        let top = sampled(&got, tab.at);
        assert!((top + 7.0).abs() < 1e-3, "{top} at {:?}", tab.at);
    }
    // No through cut of the step's own, and a depth typed past the bottom.
    let mut zero = on_a_part(vec![tied_contour("c", vec![13], true)]);
    zero.setup.through_cut = 0.0;
    tie_of(&mut zero, "c").depths = [(13, 8.5)].into();
    let zero = preview_ok(&zero, "c");
    assert!((zero.built.stock.through - 0.5).abs() < 1e-9);
    assert!(zero
        .built
        .before
        .contains(&"Put a spoilboard under the stock: the cut goes 0.5 mm past its bottom.".to_string()));
    assert!(!zero.built.tabs.is_empty());
    for tab in &zero.built.tabs {
        assert!((sampled(&zero, tab.at) + 7.0).abs() < 1e-3);
    }
}

/// Generated through to a depth typed, 8.5 in 8 mm stock, then the
/// stock made 9 mm thick: the cut is no longer through, keeps no tabs,
/// and its notes say what changed. If this fails, a part is freed with
/// no tabs unsaid, or tabs are cut on a cut that frees nothing.
#[test]
fn a_depth_typed_through_is_not_through_in_thicker_stock() {
    let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
    tie_of(&mut p, "c").depths = [(13, 8.5)].into();
    tie_of(&mut p, "c").built = [(13, [0.0, 8.5])].into();
    tie_of(&mut p, "c").built_stock = Some(8.0);
    assert!(preview_ok(&p, "c").built.notes.iter().all(|n| !n.starts_with("Since it was last generated")));
    p.base.thickness = 9.0;
    let cut = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap().remove(0);
    assert!(!cut.through && cut.depth == Some(8.5), "{cut:?}");
    let got = preview_ok(&p, "c");
    assert!(got.built.tabs.is_empty());
    assert_eq!(got.built.stock.through, 0.0);
    let since = got.built.notes.iter().find(|n| n.starts_with("Since it was last generated")).unwrap();
    assert!(since.contains("the stock is 9 mm thick, was 8; shape 13 no longer goes right through: it is cut 8.5 mm deep"), "{since}");
    assert!(got.built.notes.iter().any(|n| n.contains("not through, and with no tabs")), "{:?}", got.built.notes);
}

/// A V-bit in a tied contour: refused where one shape is typed through,
/// whatever another is typed, and not where both are typed short. If
/// this fails, a V-bit is sent down through the stock.
#[test]
fn a_v_bit_is_refused_a_shape_typed_through() {
    let mut p = on_a_part(vec![tied_contour("c", vec![13, 12], false)]);
    p.tools[1].cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
    if let Task::Contour { tool_id, .. } = &mut p.steps[0].task {
        *tool_id = Some("t-vbit".into());
    }
    tie_of(&mut p, "c").depths = [(13, 3.0), (12, 8.0)].into();
    let said = build(&p, "c", Part::Pocket).unwrap_err();
    assert!(said.iter().any(|e| e.contains("is a V-bit, which does not cut through the stock")), "{said:?}");
    tie_of(&mut p, "c").depths = [(13, 3.0), (12, 6.0)].into();
    let said = build(&p, "c", Part::Pocket).err().unwrap_or_default();
    assert!(!said.iter().any(|e| e.contains("does not cut through")), "{said:?}");
}

/// A ball end mill in a tied contour, as a V-bit:
/// refused a shape typed through, and each shape grooved to its own depth
/// where all are typed short. If this fails, a ball is sent down through
/// the stock, or a part's shapes cannot be grooved with one.
#[test]
fn a_ball_grooves_a_parts_shapes_each_to_its_depth() {
    for id in ["t-ball"] {
        let mut p = on_a_part(vec![tied_contour("c", vec![13, 12], false)]);
        p.tools.push(ball_end());
        if let Task::Contour { tool_id, side, .. } = &mut p.steps[0].task {
            (*tool_id, *side) = (Some(id.into()), Side::On);
        }
        tie_of(&mut p, "c").depths = [(13, 3.0), (12, 8.0)].into();
        let said = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(said.iter().any(|e| e.ends_with(", which does not cut through the stock. Give the cut a depth.")), "{id}: {said:?}");
        tie_of(&mut p, "c").depths = [(13, 3.0), (12, 2.0)].into();
        let got = preview_ok(&p, "c");
        let lowest = cuts(&got.built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 3.0).abs() < 1e-9, "{id}: {lowest}");
        assert!(got.built.tabs.is_empty());
        // A start typed for a shape hangs it on the steps above, as an
        // end mill's does, and not a V-bit's.
        assert!(!stands_on_the_stock(&p, &p.steps[0]));
        tie_of(&mut p, "c").starts = [(13, 1.0)].into_iter().collect();
        assert!(stands_on_the_stock(&p, &p.steps[0]), "{id}");
    }
}

/// The page is told how deep the wood beside a ball's groove stands, what
/// its reach is measured from, as of an end mill's strip. If this fails,
/// the side view measures a ball from the surface, or not at all.
#[test]
fn the_page_is_told_where_a_balls_reach_is_measured_from() {
    let mut n = a_plate_faced_and_cut_out(4.0);
    // The facing keeps its end mill; the groove has a ball as long.
    let ball = Tool { id: "t-ball".into(), kind: ToolKind::BallEnd, ..n.p.tools.last().unwrap().clone() };
    n.p.tools.push(ball);
    let out = n.outline;
    if let Task::Contour { tabs, tool_id, .. } = &mut n.p.steps[1].task {
        (*tabs, *tool_id) = (false, Some("t-ball".into()));
    }
    n.p.steps[1].from_model.as_mut().unwrap().depths = [(out, 20.0)].into();
    let steps = n.p.steps.clone();
    assert_eq!(n.went(steps.clone()).step("out").errors, [""; 0]);
    let from = n.wood(steps, "out", None).unwrap().shapes[&out].reach_from;
    assert!((from - 3.0).abs() < 0.01, "{from}");
}

fn preview_ok(p: &Project, id: &str) -> Preview {
    let preview = preview(p, id, Part::Pocket).unwrap();
    assert_eq!(preview.problems, [], "{id}");
    preview
}

/// The outline of a part lifted off the stock's bottom ends at the
/// part's bottom: it is not cut through, and leaves no tabs, which hold
/// only what is cut free. If this fails, a contour cuts below a part
/// into the material under it, or leaves tabs in a groove.
#[test]
fn a_lifted_parts_outline_is_not_cut_through() {
    let p = on_a_part(vec![tied_contour("c", vec![20], true)]);
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert_eq!(built.stock.through, 0.0);
    let deepest = cuts(built).iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest + 6.5).abs() < 1e-6, "{deepest}");
    assert!(!built.before.iter().any(|b| b.contains("spoilboard") || b.contains("tape")));
    assert!(!built.notes.iter().any(|n| n.contains(" tabs ") && n.contains("wide")));
    assert!(built
        .notes
        .contains(&"No tabs are left: they hold what is cut right through, and nothing is.".to_string()));
    // From the stock's surface: the outline has no top of its own.
    assert!(built.before.iter().all(|b| !b.starts_with("Run this after")));
}

/// A tab put on what a contour tied to the model does not cut right
/// through does nothing, and is said; one on the outline it cuts
/// through stands; a stretch kept free on either needs no word. If this
/// fails, a place put by hand is quietly dropped, or one is said to be
/// idle that holds the part.
#[test]
fn a_tab_put_on_a_tied_cut_that_leaves_none_is_said() {
    let mut p = on_a_part(vec![tied_contour("c", vec![13, 11], true)]);
    if let Task::Contour {
        tabs_by,
        tabs_at,
        tabs_free,
        ..
    } = &mut p.steps[0].task
    {
        *tabs_by = TabsBy::Hand;
        *tabs_at = vec![
            crate::project::TabAt { shape: 11, ring: 0, at: 0.5 },
            crate::project::TabAt { shape: 13, ring: 0, at: 0.5 },
        ];
        *tabs_free = vec![crate::project::TabFree { shape: 11, ring: 0, from: 1.0, to: 2.0 }];
    }
    let built = build(&p, "c", Part::Pocket).unwrap();
    assert!(
        built.warnings.contains(&"A placed tab is on a cut that leaves no tabs.".to_string()),
        "{:?}",
        built.warnings
    );
    assert_eq!(built.tabs.iter().filter(|t| t.placed).count(), 1, "{:?}", built.tabs);
    assert!(!built.warnings.iter().any(|w| w.contains("kept free")));
    // The outline of a lifted part is not cut through: both idle.
    let mut p = on_a_part(vec![tied_contour("c", vec![20], true)]);
    if let Task::Contour { tabs_by, tabs_at, .. } = &mut p.steps[0].task {
        *tabs_by = TabsBy::Hand;
        *tabs_at = vec![
            crate::project::TabAt { shape: 20, ring: 0, at: 0.5 },
            crate::project::TabAt { shape: 20, ring: 0, at: 1.5 },
        ];
    }
    let built = build(&p, "c", Part::Pocket).unwrap();
    assert!(built.tabs.is_empty());
    assert!(
        built.warnings.contains(&"2 placed tabs are on cuts that leave no tabs.".to_string()),
        "{:?}",
        built.warnings
    );
}

/// A contour clears no area, so each of its shapes that starts below
/// the surface needs the material above it gone, said depth by depth; and a
/// tool too wide for a shape is said of that shape. If this fails, a
/// contour round an inner shape runs with no word of the material above
/// it, or a refusal does not say which shape.
#[test]
fn a_tied_contour_says_what_is_to_be_gone_above_each_shape() {
    let p = on_a_part(vec![tied_contour("c", vec![12, 11], false)]);
    let built = build(&p, "c", Part::Pocket).unwrap();
    assert_eq!(
        built.before[0],
        "Run this after the material above its shapes is gone: 2 mm over shape 11, 5 mm over shape 12."
    );
    // Its own simulation takes as gone a strip along each, to its start.
    let gone = built.gone.as_ref().unwrap();
    let starts: Vec<f64> = gone.strips.iter().map(|s| s.2).collect();
    assert!(starts.contains(&2.0) && starts.contains(&5.0), "{starts:?}");
    let mut wide = p.clone();
    if let Task::Contour { tool_id, .. } = &mut wide.steps[0].task {
        *tool_id = Some("t-six".into());
    }
    assert_eq!(
        build(&wide, "c", Part::Pocket).unwrap_err(),
        ["\"Ø6 end mill\" (6 mm) is too wide to run inside shape 12."]
    );
}

/// A tied contour's own simulation takes as gone the material above its
/// shapes; cut through a way through of the part that the tool takes out
/// whole, it frees nothing. If this fails, what is taken as gone, or the
/// hole, is said to be a piece cut free.
#[test]
fn a_tied_contour_on_a_stock_taken_as_cleared_frees_nothing_of_its_hole() {
    let p = on_a_part(vec![tied_contour("c", vec![12, 11], false)]);
    let alone = preview(&p, "c", Part::Pocket).unwrap();
    assert!(alone.built.gone.is_some());
    assert!(sim::reaches_bottom(&alone.built.interpreted.segments, alone.built.stock.thickness));
    assert_eq!(alone.checks, Vec::<String>::new());
}

/// An end mill of 12 mm.
fn twelve() -> Tool {
    Tool {
        id: "t-twelve".into(),
        ..Tool::new("Ø12 end mill", ToolKind::FlatEnd, 12.0)
    }
    .with_cutting(&six())
}

trait WithCutting {
    fn with_cutting(self, like: &Tool) -> Tool;
}

impl WithCutting for Tool {
    /// The tool with the cutting rows and flutes of another.
    fn with_cutting(self, like: &Tool) -> Tool {
        Tool {
            cutting: like.cutting.clone(),
            flute_length: like.flute_length,
            ..self
        }
    }
}

fn region_mut(p: &mut Project, id: u32) -> &mut crate::project::DesignRegion {
    p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap()
}

/// Point 1 of the review: a part's outline is cut round its outer edge,
/// and a window in it, chosen too, is cut out before the part round it
/// is cut free. If this fails, a contour of the outline cuts a window
/// that was not chosen, or cuts the part free before its window, or
/// counts tabs that hold nothing and leaves the core unsaid.
#[test]
fn a_window_chosen_with_the_outline_is_cut_out_before_the_part_is_cut_free() {
    // A window wide enough to leave a core when cut round inside.
    let mut p = on_a_part(vec![tied_contour("c", vec![13, 12], true)]);
    region_mut(&mut p, 12).outer = square_ring(10.5, 8.5, 19.5, 15.5);
    let built = build(&p, "c", Part::Pocket).unwrap();
    let hole = area_of(&p, 12);
    let part = Region::new(area_of(&p, 13).outer.clone());
    let moves = ends(&built);
    let first_outside = moves.iter().position(|q| !part.contains([q[0], q[1]])).unwrap();
    let last_in_window = moves.iter().rposition(|q| hole.contains([q[0], q[1]])).unwrap();
    assert!(last_in_window < first_outside, "{last_in_window} {first_outside}");
    // The window's core is held by tabs of its own, or said to come
    // loose: never counted as held by tabs that are not there.
    let mut alone = p.clone();
    alone.steps[0].region_ids = vec![13];
    let alone = build(&alone, "c", Part::Pocket).unwrap();
    let tabs = |b: &Built| -> usize {
        b.notes
            .iter()
            .find(|n| n.contains(" tabs "))
            .map_or(0, |n| n.split(' ').next().unwrap().parse().unwrap())
    };
    let taped = built
        .before
        .iter()
        .any(|b| b.starts_with("Hold what the cut frees down with tape: one piece is"));
    assert!(taped || tabs(&built) > tabs(&alone), "{:?} {:?}", built.before, built.notes);
    assert!(!alone.before.iter().any(|b| b.starts_with("Hold what the cut frees")));
    // The outline alone does not go into the window, even where an
    // older drawing gives the outline the window as a hole.
    assert!(!ends(&alone).iter().any(|q| hole.contains([q[0], q[1]])));
    let mut old = on_a_part(vec![tied_contour("c", vec![13], true)]);
    region_mut(&mut old, 13).holes = vec![region_mut(&mut old, 12).outer.iter().rev().copied().collect()];
    let old = build(&old, "c", Part::Pocket).unwrap();
    assert!(!ends(&old).iter().any(|q| hole.contains([q[0], q[1]])));
}

/// Point 2: an open area is kept off every other part, and a tool whose
/// radius is more than what is left of its run past the part's open
/// edge, by another part or the stock's edge, is said. If this fails, a
/// pocket cuts a strip off the part beside it, or leaves a corner of
/// material on its own part with no word.
#[test]
fn an_open_area_is_kept_off_the_other_parts_and_a_short_run_is_said() {
    let p = on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]);
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    // Area 10 runs to x = 51; the second part begins at x = 50.
    let other = area_of(&p, 20);
    for y in [5.0, 10.0, 20.0, 29.0] {
        assert_eq!(sampled(&preview, [50.3, y]), 0.0, "{y}");
    }
    assert!(!cuts(&preview.built).iter().any(|q| other.contains([q[0], q[1]])));
    let short = |b: &Built| b.warnings.iter().filter(|w| w.contains("past the part's open edges")).cloned().collect::<Vec<_>>();
    assert_eq!(short(&preview.built), Vec::<String>::new());
    // The second part 2 mm from the first: a run of 2, a radius of 3.
    let mut near = p.clone();
    region_mut(&mut near, 20).outer = square_ring(47.0, 4.0, 70.0, 44.0);
    assert_eq!(
        short(&build(&near, "p", Part::Pocket).unwrap()),
        ["The radius of \"Ø6 end mill\" is 3 mm, and the stock's edge or another part leaves shape 10 less than that past the part's open edges: the tool leaves material on the part where those edges meet its walls. Move the part further from them, or choose a smaller tool."]
    );
    // The stock's edge 2 mm from the part does the same.
    let mut edge = p.clone();
    edge.design.as_mut().unwrap().width = 47.0;
    assert_eq!(short(&build(&edge, "p", Part::Pocket).unwrap()).len(), 1);
    // A tool of 3.175 mm has room in 2.
    near.steps[0] = tied_pocket("p", vec![10], &["t-endmill"]);
    assert_eq!(short(&build(&near, "p", Part::Pocket).unwrap()), Vec::<String>::new());
}

/// Point 3: a model's shape that no end mill of the step fits in is
/// named. If this fails, a hole right through is left uncut with only
/// the general word about corners.
#[test]
fn a_shape_no_end_mill_of_the_step_fits_in_is_named() {
    let p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-six"])]);
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(
        built.warnings.contains(&"No end mill of the step fits in shape 12, so it is not cut: the smallest, \"Ø6 end mill\", is 6 mm wide.".to_string()),
        "{:?}",
        built.warnings
    );
    let p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-six", "t-endmill"])]);
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(!built.warnings.iter().any(|w| w.starts_with("No end mill")));
}

/// Point 5: a level inside another is not roughed where that one leaves
/// material on its wall for the finisher, which stands above the inner
/// level's start until the finisher comes. One level is roughed as it
/// was. If this fails, a tool goes down through that strip.
#[test]
fn an_inner_level_is_not_roughed_where_the_outer_leaves_material_on_its_wall() {
    let finisher = end_mill();
    let outer = vec![Region::new(square_ring(10.0, 8.0, 20.0, 16.0))];
    // A slot only just wider than the tool, along the outer's wall.
    let slot = vec![Region::new(square_ring(10.0, 8.0, 20.0, 11.3))];
    let level = |area: &'static [Region], start: f64, depth: f64| Level {
        area,
        matters: None,
        already: Vec::new(),
        start,
        depth,
        finish_near: None,
    };
    let outer: &'static [Region] = Box::leak(outer.into_boxed_slice());
    let slot: &'static [Region] = Box::leak(slot.into_boxed_slice());
    let both = clearings(vec![level(outer, 0.0, 2.0), level(slot, 2.0, 5.0)], Some(&finisher), 0.1);
    let left: Vec<Region> = both[0]
        .wanted
        .iter()
        .flat_map(|w| difference(w, &both[0].area))
        .collect();
    assert!(total_area(&left) > 0.5);
    let into = |area: &[Region]| -> f64 {
        area.iter().map(|r| total_area(&intersection(r, &left))).sum()
    };
    assert!(into(&both[1].area) < 1e-6, "{}", into(&both[1].area));
    // Alone, the slot is roughed into that strip: the case is real.
    let alone = clearings(vec![level(slot, 2.0, 5.0)], Some(&finisher), 0.1);
    assert!(into(&alone[0].area) > 0.5);
    // One level is as it was.
    let one = clearings(vec![level(outer, 0.0, 2.0)], Some(&finisher), 0.1);
    assert_eq!(one[0].area, Clearing::of(level(outer, 0.0, 2.0), Some(&finisher), 0.1).area);
    // And the pocket is cut all the same, with nothing found in the way.
    let mut p = on_a_part(vec![tied_pocket("p", vec![11, 99], &["t-endmill"])]);
    let mut slot_shape = region_mut(&mut p, 11).clone();
    slot_shape.id = 99;
    slot_shape.outer = square_ring(10.0, 8.0, 20.0, 11.3);
    let f = slot_shape.feature.as_mut().unwrap();
    f.top = Some(3.0);
    f.floor = 1.5;
    f.key = "area@slot".into();
    p.design.as_mut().unwrap().regions.push(slot_shape);
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert!((sampled(&preview, [15.0, 9.7]) + 6.5).abs() < 1e-4);
}

/// Point 6: hairlines left between an outer and an inner shape that run
/// along one curved wall are not material the step expects gone. If this
/// fails, the step says to clear material above a shape that its own band
/// round it clears, and its own simulation takes 0.2 mm off the wall.
#[test]
fn hairlines_along_a_shared_curved_wall_are_no_material_above_a_band() {
    use crate::geom::fixtures::circle;
    let band = |ring: Vec<Point>, start: f64, depth: f64| Band {
        shapes: vec![1],
        regions: vec![Region::new(ring)],
        start,
        depth,
        through: false,
        side: Side::Inside,
        parts: Vec::new(),
        levels: Vec::new(),
        open: Vec::new(),
    };
    // The inner a hair wider than the outer along the whole of its wall.
    let bands = [
        band(circle(50.0, 50.0, 20.0, 256), 0.0, 2.0),
        band(circle(50.0, 50.0, 20.003, 256), 2.0, 5.0),
    ];
    let hair: Vec<Region> = bands[1]
        .regions
        .iter()
        .flat_map(|r| difference(r, &bands[0].regions))
        .collect();
    assert!(total_area(&hair) > SLIVER_AREA, "{}", total_area(&hair));
    assert_eq!(uncovered(&bands, 1, true), Vec::<Region>::new());
    // What really lies outside it still counts.
    let bands = [
        band(circle(50.0, 50.0, 20.0, 256), 0.0, 2.0),
        band(circle(53.0, 50.0, 20.0, 256), 2.0, 5.0),
    ];
    assert!(total_area(&uncovered(&bands, 1, true)) > 10.0);
}

/// Point 7: each end mill is held to the deepest band it cuts, not the
/// deepest of the step. If this fails, a short tool is refused for a
/// hole it does not fit in, or a tool too short for a band it cuts is
/// let in.
#[test]
fn each_end_mill_is_held_to_the_deepest_band_it_cuts() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-six", "t-endmill"])]);
    p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(6.0);
    // The 6 mm clears the counterbore, 5 deep, and does not fit in the
    // hole, which goes through the 8 mm stock.
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    // Shorter than the counterbore, it is refused.
    p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(4.0);
    let said = build(&p, "p", Part::Pocket).unwrap_err();
    assert_eq!(said, ["The cut goes 5 mm deep, but the cutting edges of \"Ø6 end mill\" are only 4 mm long."]);
    // The one that cuts the hole is held to it.
    p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(6.0);
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(8.0);
    let said = build(&p, "p", Part::Pocket).unwrap_err();
    assert_eq!(said, ["The cut goes 8.2 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 8 mm long."]);
}

/// Point 8: a shape with nothing to cut is left out with a word, and
/// the step refused only when nothing else is left. If this fails, one
/// such shape refuses the whole step, or is cut.
#[test]
fn a_shape_with_nothing_to_cut_is_left_out_with_a_word() {
    // The stock as thick as the part: its top has nothing above it.
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-endmill"])]);
    p.base.thickness = 6.0;
    tie_of(&mut p, "p").margin = 0.0;
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(built
        .warnings
        .contains(&"Shape 10 has nothing to cut: its floor is not below its top. It is left out.".to_string()));
    assert!(built.before.iter().all(|b| !b.starts_with("Run this after")), "{:?}", built.before);
    p.steps[0].region_ids = vec![10];
    assert_eq!(
        build(&p, "p", Part::Pocket).unwrap_err(),
        ["Shape 10 has nothing to cut: its floor is not below its top."]
    );
    // What is left above the floors leaves nothing of the part's top.
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11], &["t-endmill"])]);
    tie_of(&mut p, "p").leave = 2.5;
    tie_of(&mut p, "p").margin = 0.0;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert!(preview.built.warnings.iter().any(|w| w.starts_with("Leaving 2.5 mm above the floor leaves nothing of shape 10")));
    // The counterbore from the surface, the part's top and what is left
    // on it being above it, to 2.5 above its floor.
    assert!((sampled(&preview, [15.0, 12.0]) + 2.5).abs() < 1e-4);
}

/// Point 9: an open area of which nothing is left once it is kept in
/// the stock and off the other parts is said to be left out. If this
/// fails, a chosen shape is dropped without a word.
#[test]
fn an_open_area_of_which_nothing_is_left_is_said_to_be_left_out() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11], &["t-endmill"])]);
    region_mut(&mut p, 10).outer = square_ring(-20.0, -20.0, -5.0, -5.0);
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(built.warnings.contains(
        &"Nothing is left of shape 10 once it is kept within the stock and off the other parts, so it is not cut.".to_string()
    ));
    p.steps[0].region_ids = vec![10];
    assert_eq!(
        build(&p, "p", Part::Pocket).unwrap_err(),
        ["Nothing is left of shape 10 once it is kept within the stock and off the other parts, so it is not cut."]
    );
    tie_of(&mut p, "p").margin = 0.0;
    assert!(build(&p, "p", Part::Pocket).unwrap_err()[0].contains("within the stock and the part's outline"));
}

/// A project with one part of `triangles` placed `placed` in a stock
/// `thickness` thick and 100 mm square, with the shapes `features`
/// writes for it, ids from 100 in their order, and no steps.
fn with_features(
    triangles: &[crate::model::Triangle],
    placed: crate::project::PlacedModel,
    thickness: f64,
) -> (Project, Vec<crate::features::Found>) {
    let mut p = on_a_part(Vec::new());
    p.base.thickness = thickness;
    // Of a part stood as its file has it, its size is its file's box.
    let (low, high) = crate::model::extent(triangles).unwrap();
    let placed = crate::project::PlacedModel {
        id: 1,
        size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
        ..placed
    };
    let found = crate::features::features(triangles, &placed).unwrap();
    (with_found(p, placed, &found), found)
}

/// As [`with_features`], with the part's shapes as an app before
/// version 8 wrote them, run into the waste by nothing: each of its
/// areas at flat heights a shape of its own, which the outline does not
/// keep.
fn with_every_shape(
    triangles: &[crate::model::Triangle],
    placed: crate::project::PlacedModel,
    thickness: f64,
) -> (Project, Vec<crate::features::Found>) {
    let mut p = on_a_part(Vec::new());
    p.base.thickness = thickness;
    let (low, high) = crate::model::extent(triangles).unwrap();
    let placed = crate::project::PlacedModel {
        id: 1,
        size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
        ..placed
    };
    let found = crate::features::every_found(triangles, None, &placed);
    (with_found(p, placed, &found), found)
}

/// `p` with the part `placed` and its shapes `found`, ids from 100.
fn with_found(
    mut p: Project,
    placed: crate::project::PlacedModel,
    found: &[crate::features::Found],
) -> Project {
    let design = p.design.as_mut().unwrap();
    design.models = vec![placed];
    design.regions.retain(|r| r.feature.is_none());
    for (i, shape) in found.iter().enumerate() {
        design.regions.push(crate::project::DesignRegion {
            id: 100 + i as u32,
            color: None,
            layer: 1,
            outer: shape.region.outer.clone(),
            holes: shape.region.holes.clone(),
            open: false,
            feature: Some(shape.feature.clone()),
        });
    }
    p.validate().unwrap();
    p
}

/// The id `with_features` gave the one shape of this kind and floor.
fn found_id(found: &[crate::features::Found], kind: FeatureKind, floor: f64) -> u32 {
    let mut it = found
        .iter()
        .enumerate()
        .filter(|(_, s)| s.feature.kind == kind && (s.feature.floor - floor).abs() < 1e-6);
    let (i, _) = it.next().unwrap_or_else(|| panic!("no {kind:?} at {floor}"));
    assert!(it.next().is_none());
    100 + i as u32
}

fn placing(turn: f64, at: [f64; 2]) -> crate::project::PlacedModel {
    crate::project::PlacedModel {
        id: 1,
        fingerprint: "0123456789abcdef".repeat(4),
        name: "part.step".into(),
        body: None,
        up: crate::project::Up::PlusZ,
        turn,
        at,
        lift: 0.0,
        size: [1.0, 1.0, 1.0],
    }
}

/// What `features()` really gives, built and simulated: a round plate
/// with a round counterbore and a round hole right through it, circles
/// of 64 sides as the reader makes them, standing in a stock 12 thick.
/// If this fails, a part's own shapes cut below a floor, plunge or
/// rapid into material, or are not cut through where the part is.
#[test]
fn the_shapes_features_finds_of_a_counterbored_plate_are_cut_safely() {
    use crate::model::fixtures::counterbore;
    let (mut p, found) = with_features(&counterbore(true), placing(0.0, [30.0, 30.0]), 12.0);
    let hole = found_id(&found, FeatureKind::Area, 0.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    // The areas at flat heights, as shapes of their own, to check by.
    let (every, all_found) = with_every_shape(&counterbore(true), placing(0.0, [30.0, 30.0]), 12.0);
    let top = area_of(&every, found_id(&all_found, FeatureKind::Area, 10.0));
    let disc = area_of(&every, found_id(&all_found, FeatureKind::Area, 7.0));
    p.steps = vec![
        tied_pocket("part", vec![outline], &["t-six"]),
        tied_pocket("bore", vec![hole], &["t-six", "t-endmill"]),
        tied_contour("out", vec![outline], true),
    ];
    tie_of(&mut p, "part").margin = 0.0;
    let area = |id: u32| area_of(&p, id);
    // Each alone, against its floors: the top 2 down, the disc 5, the
    // hole through.
    let alone = preview(&p, "bore", Part::Pocket).unwrap();
    assert_eq!(alone.problems, []);
    no_deeper_than(&alone, &[(area(hole), f64::INFINITY)], 0.3);
    assert!(sampled(&alone, [50.0, 50.0]) <= -12.0);
    let first = preview(&p, "part", Part::Pocket).unwrap();
    assert_eq!(first.problems, []);
    let stock = Region::new(square_ring(0.0, 0.0, 100.0, 100.0));
    let within: Vec<Region> = intersection(&top, &[stock]);
    assert_eq!(within.len(), 1);
    no_deeper_than(&first, &[(within[0].clone(), 2.0), (disc.clone(), 5.0)], 0.3);
    assert!((sampled(&first, [50.0, 50.0]) + 5.0).abs() < 1e-4);
    // In the list, one after another, nothing goes into material that is
    // there.
    let list = crate::timeline::timeline(&p).unwrap();
    for step in &list.steps {
        assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        assert_eq!(step.problems, [], "{}", step.step_id);
    }
    // A pocket of the outline and the hole at once is the same.
    p.steps = vec![tied_pocket("all", vec![outline, hole], &["t-six", "t-endmill"])];
    tie_of(&mut p, "all").margin = 0.0;
    let all = preview(&p, "all", Part::Pocket).unwrap();
    assert_eq!(all.problems, []);
    no_deeper_than(
        &all,
        &[(within[0].clone(), 2.0), (disc, 5.0), (area_of(&p, hole), f64::INFINITY)],
        0.3,
    );
    assert!(all.built.before.iter().all(|b| !b.starts_with("Run this after")), "{:?}", all.built.before);
}

/// A plate 50 by 40 by 12 with three pockets one inside another, their
/// floors at 9, 6 and 3, each 5 mm in from the one round it.
fn three_nested_pockets() -> Vec<crate::model::Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let mut part = Vec::new();
    let frame = |part: &mut Vec<crate::model::Triangle>, [x0, y0, x1, y1]: [f64; 4], m: f64, z: f64| {
        for [a, b, c, d] in [
            [x0, y0, x1, y0 + m],
            [x0, y1 - m, x1, y1],
            [x0, y0 + m, x0 + m, y1 - m],
            [x1 - m, y0 + m, x1, y1 - m],
        ] {
            part.extend(cap(&rect(a, b, c, d), z));
        }
    };
    frame(&mut part, [0.0, 0.0, 50.0, 40.0], 5.0, 12.0);
    frame(&mut part, [5.0, 5.0, 45.0, 35.0], 5.0, 9.0);
    frame(&mut part, [10.0, 10.0, 40.0, 30.0], 5.0, 6.0);
    part.extend(cap(&rect(15.0, 15.0, 35.0, 25.0), 3.0));
    part.extend(cap_down(&rect(0.0, 0.0, 50.0, 40.0), 0.0));
    part
}

/// A part that hangs over the stock's edge, its areas one inside
/// another, all in one tied pocket: no band's tool goes down into material a
/// band round it in the same step left at the stock's edge; it is cut
/// with the warning it has today. If this fails, a rapid goes into material
/// along the stock's edge.
#[test]
fn a_part_over_the_stocks_edge_is_cut_with_no_rapid_into_material() {
    for at in [[135.0, 100.0], [135.0, 85.0], [120.0, 100.0], [110.0, 80.0], [-10.0, -10.0]] {
        let (mut p, found) = with_features(&three_nested_pockets(), placing(0.0, at), 16.0);
        let design = p.design.as_mut().unwrap();
        design.width = 160.0;
        design.height = 120.0;
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        assert_eq!(found[(outline - 100) as usize].feature.areas.len(), 4, "{at:?}");
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        for edges in [crate::project::FromModel::MARGIN, 0.0] {
            tie_of(&mut p, "p").margin = edges;
            let preview = preview(&p, "p", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{at:?} {edges:?}");
            let warnings = &preview.built.warnings;
            // Flush with the edges at (110, 80): nothing past them.
            let past = at != [110.0, 80.0];
            assert_eq!(
                warnings.iter().any(|w| w.contains("past the edge of the stock: what of")),
                past,
                "{at:?} {edges:?} {warnings:?}"
            );
            assert!(
                !warnings.iter().any(|w| w.starts_with("Some of the shapes lie outside the stock")),
                "{at:?} {edges:?} {warnings:?}"
            );
            // Nothing is cut outside the stock.
            for q in cuts(&preview.built) {
                assert!(q[0] > -1e-6 && q[1] > -1e-6 && q[0] < 160.0 + 1e-6 && q[1] < 120.0 + 1e-6, "{q:?}");
            }
        }
    }
}

/// A part a thousandth below the stock's top: its shapes start at the
/// surface, with nothing to be gone first. If this fails, a step asks
/// for material to be gone that no machine can tell is there.
#[test]
fn a_part_a_hair_below_the_surface_starts_at_it() {
    let (mut p, found) = with_features(&three_nested_pockets(), placing(0.0, [20.0, 20.0]), 12.001);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert_eq!(built.before, Vec::<String>::new());
    assert_eq!(crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].start, 0.0);
    // A hundredth and more above the part the outline's pocket clears
    // itself, its top too.
    p.base.thickness = 12.02;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.built.before, Vec::<String>::new());
    assert!((sampled(&preview, [22.0, 22.0]) + 0.02).abs() < 1e-3);
    // A ring of the part as a shape of its own leaves it to be gone
    // first, and says so.
    let (mut p, found) = with_every_shape(&three_nested_pockets(), placing(0.0, [20.0, 20.0]), 12.02);
    let ring = found_id(&found, FeatureKind::Area, 9.0);
    p.steps = vec![tied_pocket("p", vec![ring], &["t-endmill"])];
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert_eq!(built.before, ["Run this after the material above 0.02 mm is gone: its shapes start at the part's top."]);
}

/// The triangles of a real part's file under tests/fixtures/faces.
fn real_part(json: &str) -> Vec<crate::model::Triangle> {
    let file: serde_json::Value = serde_json::from_str(json).unwrap();
    let numbers: Vec<f64> = file["triangles"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32 as f64).collect();
    numbers
        .as_chunks::<9>()
        .0
        .iter()
        .map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]])
        .collect()
}

/// The parts the outline's pocket is checked on: made ones and real
/// ones, each with the thickness of the stock it stands in.
fn parts_to_pocket() -> Vec<(&'static str, Vec<crate::model::Triangle>, f64)> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down, counterbore, rebate};
    let mut ell = Vec::new();
    for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 10.0], [0.0, 10.0, 10.0, 30.0]] {
        ell.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        ell.extend(cap_down(&rect(x0, y0, x1, y1), 0.0));
    }
    ell.extend(cap(&rect(30.0, 0.0, 40.0, 10.0), 6.0));
    ell.extend(cap_down(&rect(30.0, 0.0, 40.0, 10.0), 0.0));
    let mut parts = vec![
        ("counterbore", counterbore(true), 12.0),
        ("three nested", three_nested_pockets(), 13.0),
        ("stepped", stepped_pocket(), 10.0),
        ("rebate", rebate(), 10.0),
        ("ell", ell, 11.0),
    ];
    for (name, json) in [
        ("real counterbore", include_str!("../../../tests/fixtures/faces/counterbore.json")),
        ("real coaxial", include_str!("../../../tests/fixtures/faces/coaxial.json")),
        ("real slotted", include_str!("../../../tests/fixtures/faces/slotted.json")),
        ("real holecav", include_str!("../../../tests/fixtures/faces/holecav.json")),
        ("real two halves", include_str!("../../../tests/fixtures/faces/two-halves.json")),
        ("real two bodies", include_str!("../../../tests/fixtures/faces/two-bodies-small.json")),
    ] {
        let part = real_part(json);
        let (_, high) = crate::model::extent(&part).unwrap();
        parts.push((name, part, high[2] + 1.0));
    }
    parts
}

/// A pocket on each part's outline, with no margin, clears the material
/// all its areas at flat heights cleared together as shapes of their
/// own, on made parts and on real ones. If this fails, a part pocketed
/// on its outline is cut otherwise than its areas were.
#[test]
fn a_pocket_on_the_outline_clears_what_its_areas_did_together() {
    for (name, part, thickness) in parts_to_pocket() {
        let place = || placing(0.0, [15.0, 40.0]);
        let sized = |mut p: Project| {
            let design = p.design.as_mut().unwrap();
            design.width = 120.0;
            design.height = 120.0;
            p
        };
        let (p, found) = with_features(&part, place(), thickness);
        let mut p = sized(p);
        let outlines: Vec<u32> = (0..found.len())
            .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
            .map(|i| 100 + i as u32)
            .collect();
        assert!(!outlines.is_empty(), "{name}");
        p.steps = vec![tied_pocket("p", outlines, &["t-six", "t-endmill"])];
        tie_of(&mut p, "p").margin = 0.0;
        let (q, every) = with_every_shape(&part, place(), thickness);
        let mut q = sized(q);
        let areas: Vec<u32> = (0..every.len())
            .filter(|&i| {
                let f = &every[i].feature;
                f.kind == FeatureKind::Area && f.hole.is_none() && f.floor > 1e-3
            })
            .map(|i| 100 + i as u32)
            .collect();
        assert!(!areas.is_empty(), "{name}");
        q.steps = vec![tied_pocket("p", areas, &["t-six", "t-endmill"])];
        tie_of(&mut q, "p").margin = 0.0;
        let new = preview(&p, "p", Part::Pocket).unwrap();
        let old = preview(&q, "p", Part::Pocket).unwrap();
        assert_eq!(new.problems, [], "{name}");
        assert_eq!(old.problems, [], "{name}");
        let (a, b) = (&new.map, &old.map);
        assert_eq!((a.nx, a.ny), (b.nx, b.ny), "{name}");
        let mut cut = 0;
        let mut differ = Vec::new();
        for iy in 0..a.ny {
            for ix in 0..a.nx {
                let (za, zb) = (a.at(ix, iy) as f64, b.at(ix, iy) as f64);
                if zb < -1e-3 {
                    cut += 1;
                }
                if (za - zb).abs() > 0.01 {
                    differ.push((a.centre(ix, iy), za, zb));
                }
            }
        }
        assert!(cut > 100, "{name}: {cut}");
        assert!(differ.is_empty(), "{name}: {} of {cut} differ: {:?}", differ.len(), &differ[..differ.len().min(8)]);
    }
}

/// The outline's pocket with no margin cuts nothing outside the part's
/// outline; with one, the ring round a part open to the side is cut
/// down to its lowest open floor and no further out than the margin,
/// and a wider margin cuts a wider ring; and, checked against the
/// part's map, nothing is cut into the part. If this fails, the margin
/// cuts into the waste where it should not, or not where it should, or
/// the pocket cuts the part.
#[test]
fn the_margin_of_an_outline_pocket_is_the_ring_it_clears_round_the_part() {
    use crate::against::{Grid, Maps, ModelMap};
    let mut open_parts = 0;
    for (name, part, thickness) in parts_to_pocket() {
        let (mut p, found) = with_features(&part, placing(0.0, [15.0, 40.0]), thickness);
        let design = p.design.as_mut().unwrap();
        design.width = 120.0;
        design.height = 120.0;
        let outlines: Vec<u32> = (0..found.len())
            .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
            .map(|i| 100 + i as u32)
            .collect();
        let own: Vec<Region> = outlines.iter().map(|id| Region::new(area_of(&p, *id).outer.clone())).collect();
        let lowest_open = outlines
            .iter()
            .flat_map(|id| found[(id - 100) as usize].feature.areas.iter())
            .filter(|a| a.open)
            .map(|a| a.floor)
            .fold(None, |low: Option<f64>, f| Some(low.map_or(f, |l| l.min(f))));
        let ring_depth = lowest_open.map_or(0.0, |f| thickness - f);
        let open = ring_depth > 0.1;
        open_parts += open as usize;
        p.steps = vec![tied_pocket("p", outlines.clone(), &["t-six", "t-endmill"])];
        let mut maps = Maps::default();
        let grid = Grid::of(&p).unwrap();
        maps.keep(ModelMap::new(&part, &p.design.as_ref().unwrap().models[0], grid, thickness).unwrap()).unwrap();
        let mut rings = Vec::new();
        for margin in [0.0, 6.0, 10.0] {
            tie_of(&mut p, "p").margin = margin;
            let preview = preview(&p, "p", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{name} {margin}");
            let map = &preview.map;
            let (mut ring, mut deepest) = (0, 0.0_f64);
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let q = map.centre(ix, iy);
                    let z = map.at(ix, iy) as f64;
                    if z > -1e-3 || own.iter().any(|r| r.contains(q) || r.distance_to_boundary(q) < 0.3) {
                        continue;
                    }
                    let out = own.iter().map(|r| r.distance_to_boundary(q)).fold(f64::INFINITY, f64::min);
                    assert!(out <= margin + 0.3, "{name} {margin}: cut {out} mm out at {q:?}");
                    assert!(-z <= ring_depth + 1e-3, "{name} {margin}: cut to {z} at {q:?}, below {ring_depth}");
                    ring += 1;
                    deepest = deepest.max(-z);
                }
            }
            if open && margin > 0.0 {
                assert!(ring > 0 && (deepest - ring_depth).abs() < 1e-3, "{name} {margin}: {ring} cells, to {deepest}");
            } else {
                assert_eq!(ring, 0, "{name} {margin}");
            }
            rings.push(ring);
            let t = crate::timeline::timeline_with(&p, &mut crate::timeline::Cache::default(), Some(&maps)).unwrap();
            assert_eq!(t.models.len(), 1, "{name}");
            assert_eq!(t.models[0].tied, None, "{name} {margin}: the pocket cuts into the part");
        }
        if open {
            assert!(rings[2] > rings[1], "{name}: {rings:?}");
        }
    }
    assert!(open_parts >= 3, "{open_parts}");
}

/// Where the ring meets an open area, along the part's outline, the
/// material is gone to the open floor: no strip is left on the seam, on a
/// part as it is or turned. If this fails, a ridge of material stands along
/// the part's open edges.
#[test]
fn the_ring_and_an_open_area_meet_with_no_material_left_between() {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down, rebate};
    let mut ell = Vec::new();
    for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 10.0], [0.0, 10.0, 10.0, 30.0]] {
        ell.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        ell.extend(cap_down(&rect(x0, y0, x1, y1), 0.0));
    }
    ell.extend(cap(&rect(30.0, 0.0, 40.0, 10.0), 6.0));
    ell.extend(cap_down(&rect(30.0, 0.0, 40.0, 10.0), 0.0));
    for (name, part, turn) in [("rebate", rebate(), 0.0), ("rebate", rebate(), 37.0), ("ell", ell.clone(), 0.0), ("ell", ell, 37.0)] {
        let (mut p, found) = with_features(&part, placing(turn, [30.0, 30.0]), 10.0);
        let id = found_id(&found, FeatureKind::Outline, 0.0);
        p.steps = vec![tied_pocket("p", vec![id], &["t-endmill"])];
        let design = p.design.as_ref().unwrap();
        let outline = design.placed_regions(&[id]).remove(0);
        let open = found[(id - 100) as usize].feature.areas.iter().find(|a| a.open && a.floor == 6.0).unwrap();
        let open = design.placed_area(open).region();
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{name} {turn}");
        let mut seen = 0;
        // Along each edge of the outline that the open area runs out
        // to, on both sides of it.
        let ring = &outline.outer;
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if open.distance_to_boundary(at(0.5)) > 1e-6 {
                continue;
            }
            let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let normal = [(b[1] - a[1]) / length, (a[0] - b[0]) / length];
            for t in [0.3, 0.4, 0.5, 0.6, 0.7] {
                for off in [-0.15, -0.05, 0.0, 0.05, 0.15] {
                    let q = at(t);
                    let q = [q[0] + normal[0] * off, q[1] + normal[1] * off];
                    let z = sampled(&preview, q);
                    assert!((z + 4.0).abs() < 1e-3, "{name} {turn}: {z} at {q:?}");
                    seen += 1;
                }
            }
        }
        assert!(seen >= 25, "{name} {turn}: {seen}");
    }
}

/// A part freed by a contour and pocketed by nothing: the stock step by
/// step says what material is left on it, at places on its floors that it
/// names by the outline, the shape whose areas they are. If this fails,
/// material left on a part's levels is said of no shape.
#[test]
fn material_left_on_a_parts_levels_is_named_by_its_outline() {
    use crate::against::{Grid, Maps, ModelMap};
    use crate::model::fixtures::rebate;
    let (mut p, found) = with_features(&rebate(), placing(0.0, [30.0, 30.0]), 12.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    p.steps = vec![tied_contour("out", vec![outline], false)];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&rebate(), &p.design.as_ref().unwrap().models[0], Grid::of(&p).unwrap(), 12.0).unwrap()).unwrap();
    let t = crate::timeline::timeline_with(&p, &mut crate::timeline::Cache::default(), Some(&maps)).unwrap();
    for went in &t.steps {
        assert_eq!(went.errors, Vec::<String>::new());
    }
    let part = &t.models[0];
    assert_eq!(part.tied, None);
    let left = part.end.left.as_ref().expect("material left on the part");
    assert!((left.most - 6.0).abs() < 1e-3, "{left:?}");
    // The top, 2 mm under material, and the rebate, 6, are one place, the
    // whole part, its middle on the top: the outline's.
    let places = &part.places.largest;
    assert_eq!(places.len(), 1, "{places:?}");
    assert_eq!(places[0].shape, Some(outline), "{places:?}");
    assert!((places[0].most - 6.0).abs() < 1e-3 && (places[0].area - 1200.0).abs() < 1.0, "{places:?}");
}

/// Two parts whose outlines overlap: a pocket on the one's outline
/// cuts none of the other's material, its areas and its ring kept off it.
/// If this fails, pocketing one part cuts into the part beside it.
#[test]
fn a_pocket_on_an_outline_keeps_off_a_part_it_overlaps() {
    use crate::against::{Grid, Maps, ModelMap};
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down, rebate};
    // A block 20 by 30 by 10 over the rebate's far end.
    let mut block = cap(&rect(0.0, 0.0, 20.0, 30.0), 10.0);
    block.extend(cap_down(&rect(0.0, 0.0, 20.0, 30.0), 0.0));
    let (mut p, found) = with_features(&rebate(), placing(0.0, [15.0, 40.0]), 10.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let other = crate::project::PlacedModel {
        id: 2,
        size: [20.0, 30.0, 10.0],
        ..placing(0.0, [50.0, 40.0])
    };
    let theirs = crate::features::features(&block, &other).unwrap();
    let design = p.design.as_mut().unwrap();
    design.models.push(other.clone());
    for (i, shape) in theirs.iter().enumerate() {
        design.regions.push(crate::project::DesignRegion {
            id: 200 + i as u32,
            color: None,
            layer: 1,
            outer: shape.region.outer.clone(),
            holes: shape.region.holes.clone(),
            open: false,
            feature: Some(shape.feature.clone()),
        });
    }
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    let grid = Grid::of(&p).unwrap();
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&rebate(), &p.design.as_ref().unwrap().models[0], grid, 10.0).unwrap()).unwrap();
    maps.keep(ModelMap::new(&block, &other, grid, 10.0).unwrap()).unwrap();
    for margin in [0.0, crate::project::FromModel::MARGIN] {
        tie_of(&mut p, "p").margin = margin;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{margin}");
        // The rebate is cut where the block is not.
        assert!((sampled(&preview, [47.0, 55.0]) + 4.0).abs() < 1e-3, "{margin}");
        assert_eq!(sampled(&preview, [53.0, 55.0]), 0.0, "{margin}");
        let t = crate::timeline::timeline_with(&p, &mut crate::timeline::Cache::default(), Some(&maps)).unwrap();
        assert_eq!(t.models.len(), 2);
        for model in &t.models {
            assert_eq!(model.tied, None, "{margin}: the pocket cuts into a part");
        }
    }
}

/// A margin narrower than the tool's radius is said, for the outline,
/// and a wider one is not. If this fails, material left on the part's open
/// edges goes unsaid, or a margin wide enough is warned of.
#[test]
fn a_margin_narrower_than_the_tool_is_said() {
    use crate::model::fixtures::rebate;
    let (mut p, found) = with_features(&rebate(), placing(0.0, [20.0, 20.0]), 10.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    p.steps = vec![tied_pocket("p", vec![outline], &["t-six"])];
    let said = |p: &Project| {
        preview(p, "p", Part::Pocket)
            .unwrap()
            .built
            .warnings
            .into_iter()
            .filter(|w| w.contains("Clear round the part is only"))
            .collect::<Vec<_>>()
    };
    tie_of(&mut p, "p").margin = 2.0;
    assert_eq!(
        said(&p),
        ["The radius of \"Ø6 end mill\" is 3 mm, and Clear round the part is only 2 mm at level A: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool."]
    );
    // As wide as the radius, the tool's edge runs just past the part's:
    // nothing is said, nor of a wider one.
    for margin in [3.0, 4.0] {
        tie_of(&mut p, "p").margin = margin;
        assert_eq!(said(&p), Vec::<String>::new(), "{margin}");
    }
}

/// A plate 40 by 30 by 10 with a rebate from x = 30 on, its floor at 6,
/// open to three sides, and a closed pocket over 8 to 18 by 8 to 22,
/// its floor at 4. Of caps alone.
fn rebated_with_pocket() -> Vec<crate::model::Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let mut part = Vec::new();
    for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 8.0], [0.0, 22.0, 30.0, 30.0], [0.0, 8.0, 8.0, 22.0], [18.0, 8.0, 30.0, 22.0]] {
        part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
    }
    part.extend(cap(&rect(8.0, 8.0, 18.0, 22.0), 4.0));
    part.extend(cap(&rect(30.0, 0.0, 40.0, 30.0), 6.0));
    part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
    part
}

/// [`rebated_with_pocket`] at (30, 30) in a stock as thick as it is
/// high, with a pocket on its outline and the part's map to check the
/// stock against: the project, the outline's id, the keys of the
/// rebate's level and the pocket's, and the maps.
fn rebated_pocketed() -> (Project, u32, String, String, crate::against::Maps) {
    use crate::against::{Grid, Maps, ModelMap};
    let part = rebated_with_pocket();
    let (mut p, found) = with_features(&part, placing(0.0, [30.0, 30.0]), 10.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let areas = &found[(outline - 100) as usize].feature.areas;
    assert_eq!(areas.len(), 3, "{areas:#?}");
    let key_at = |floor: f64| areas.iter().find(|a| (a.floor - floor).abs() < 1e-6).unwrap().key.clone();
    let (rebate, pocket) = (key_at(6.0), key_at(4.0));
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&part, &p.design.as_ref().unwrap().models[0], Grid::of(&p).unwrap(), 10.0).unwrap()).unwrap();
    (p, outline, rebate, pocket, maps)
}

/// The step's levels picked on `outline`, with `margin`, built and
/// simulated, and checked against the part: nothing cut into it.
fn picked_preview(p: &mut Project, outline: u32, keys: &[&str], margin: f64, maps: &crate::against::Maps) -> Preview {
    let tie = tie_of(p, "p");
    tie.margin = margin;
    tie.levels = if keys.is_empty() {
        std::collections::BTreeMap::new()
    } else {
        [(outline, keys.iter().map(|k| k.to_string()).collect())].into()
    };
    p.validate().unwrap();
    let preview = preview(p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, [], "{keys:?} {margin}");
    let t = crate::timeline::timeline_with(p, &mut crate::timeline::Cache::default(), Some(maps)).unwrap();
    assert_eq!(t.models[0].tied, None, "{keys:?} {margin}: the pocket cuts into the part");
    preview
}

/// A pocket on the outline with one level picked clears that level
/// alone, down to its floor and no deeper; a closed level, with no ring
/// round the part whatever the margin. If this fails, a pocket picked
/// for one level clears the others, or the waste round the part.
#[test]
fn a_pocket_on_one_picked_level_clears_it_alone_to_its_floor() {
    let (mut p, outline, rebate, pocket, maps) = rebated_pocketed();
    let pocket_region = Region::new(square_ring(38.0, 38.0, 48.0, 52.0));
    let rebate_region = Region::new(square_ring(60.0, 30.0, 70.0, 60.0));
    for margin in [0.0, 6.0] {
        let preview = picked_preview(&mut p, outline, &[&pocket], margin, &maps);
        let inside = no_deeper_than(&preview, &[(pocket_region.clone(), 6.0)], 0.3);
        assert!(inside > 50, "{inside}");
        assert!((sampled(&preview, [43.0, 45.0]) + 6.0).abs() < 1e-3);
        let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
        assert_eq!((cuts[0].start, cuts[0].depth), (0.0, Some(6.0)));
    }
    // The rebate alone, with no margin: it alone, to its floor 4 down.
    let preview = picked_preview(&mut p, outline, &[&rebate], 0.0, &maps);
    no_deeper_than(&preview, &[(rebate_region.clone(), 4.0)], 0.3);
    assert!((sampled(&preview, [65.0, 45.0]) + 4.0).abs() < 1e-3);
    let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
    assert_eq!((cuts[0].start, cuts[0].depth), (0.0, Some(4.0)));
}

/// The ring round the part, with some levels picked: beside the open
/// picked levels alone, down to the lowest of them, and none where no
/// picked level is open; with none picked, round the whole part as it
/// was. If this fails, a pocket on a rebate clears the waste on the far
/// side of the part, or not beside the rebate.
#[test]
fn the_ring_is_cleared_beside_the_open_picked_levels_alone() {
    let (mut p, outline, rebate, pocket, maps) = rebated_pocketed();
    let rebate_region = Region::new(square_ring(60.0, 30.0, 70.0, 60.0));
    let own = Region::new(square_ring(30.0, 30.0, 70.0, 60.0));
    for keys in [vec![rebate.as_str()], vec![rebate.as_str(), pocket.as_str()]] {
        let preview = picked_preview(&mut p, outline, &keys, 6.0, &maps);
        // Beside the rebate, on its three open sides, to its floor.
        for q in [[73.0, 45.0], [65.0, 27.0], [65.0, 63.0], [58.0, 27.0]] {
            assert!((sampled(&preview, q) + 4.0).abs() < 1e-3, "{keys:?} {q:?}: {}", sampled(&preview, q));
        }
        // Not beside the part's top, which is not picked.
        for q in [[27.0, 45.0], [45.0, 27.0], [40.0, 63.0]] {
            assert_eq!(sampled(&preview, q), 0.0, "{keys:?} {q:?}");
        }
        // Nothing outside the part further than the margin from the
        // rebate, nor deeper than its floor.
        let map = &preview.map;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                if z > -1e-3 || own.contains(q) || own.distance_to_boundary(q) < 0.3 {
                    continue;
                }
                assert!(-z <= 4.0 + 1e-3, "{keys:?}: cut to {z} at {q:?}");
                assert!(rebate_region.distance_to_boundary(q) <= 6.0 + 0.3, "{keys:?}: cut at {q:?}");
            }
        }
    }
    // The pocket alone is closed: no ring.
    let preview = picked_preview(&mut p, outline, &[&pocket], 6.0, &maps);
    for q in [[73.0, 45.0], [65.0, 27.0], [27.0, 45.0]] {
        assert_eq!(sampled(&preview, q), 0.0, "{q:?}");
    }
    // None picked: the ring all round, down to the rebate's floor.
    let preview = picked_preview(&mut p, outline, &[], 6.0, &maps);
    for q in [[73.0, 45.0], [27.0, 45.0], [45.0, 27.0], [40.0, 63.0]] {
        assert!((sampled(&preview, q) + 4.0).abs() < 1e-3, "{q:?}: {}", sampled(&preview, q));
    }
}

/// A level picked that the outline no longer has is said, as a shape
/// lost is, and the others are cut; with none left, the step is
/// refused. If this fails, a step whose level went with a new file
/// cuts on without a word, or cuts what was not picked.
#[test]
fn a_level_picked_and_lost_is_said_and_the_rest_cut() {
    let (mut p, outline, _, pocket, _) = rebated_pocketed();
    let lost = "area@99.00,99.00,6.00".to_string();
    tie_of(&mut p, "p").levels = [(outline, vec![pocket.clone(), lost.clone()])].into();
    let built = build(&p, "p", Part::Pocket).unwrap();
    let said = format!("1 of the levels picked on shape {outline}, the part's outline, is not in the part's new STEP file: take it out, or choose another.");
    assert!(built.warnings.contains(&said), "{:?}", built.warnings);
    assert_eq!(crate::heights::lost_levels(&p.steps[0], outline, area_feature(&p, outline)), [lost.clone()]);
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert!((sampled(&preview, [43.0, 45.0]) + 6.0).abs() < 1e-3);
    assert_eq!(sampled(&preview, [65.0, 45.0]), 0.0);
    // All of them lost: nothing to cut, and nothing else in the step.
    tie_of(&mut p, "p").levels = [(outline, vec![lost, "area@1.00,1.00,1.00".into()])].into();
    let refused = build(&p, "p", Part::Pocket).unwrap_err();
    assert!(
        refused.iter().any(|r| r.contains(&format!("2 of the levels picked on shape {outline}, the part's outline, are not in the part's new STEP file: take them out, or choose others."))),
        "{refused:?}"
    );
    // The same step with the outline's levels unpicked cuts them all.
    tie_of(&mut p, "p").levels = std::collections::BTreeMap::new();
    assert!(build(&p, "p", Part::Pocket).is_ok());
}

/// A pocket on two parts' outlines, with levels of each lost, says each
/// outline's lost levels once: if this fails, a warning is said twice,
/// or not at all for one of them.
#[test]
fn a_lost_level_is_said_once_for_each_outline() {
    let (mut p, outline, rebate, pocket, _) = rebated_pocketed();
    let lost = "area@99.00,99.00,6.00".to_string();
    let said = |shape: u32| format!("1 of the levels picked on shape {shape}, the part's outline, is not in the part's new STEP file: take it out, or choose another.");
    let count = |texts: &[String], text: &str| texts.iter().filter(|t| t.contains(text)).count();
    // Some left: a warning, once.
    tie_of(&mut p, "p").levels = [(outline, vec![pocket.clone(), lost.clone()])].into();
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert_eq!(count(&built.warnings, &said(outline)), 1, "{:?}", built.warnings);
    assert_eq!(count(&built.notes, &said(outline)), 0, "{:?}", built.notes);
    // A second part's outline in the same pocket, with all its picked
    // levels lost: said for it once, as what it has nothing to cut,
    // and for the first once, as before.
    let design = p.design.as_mut().unwrap();
    let mut second = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
    let model = design.models[0].clone();
    let other = crate::project::PlacedModel { id: model.id + 1, at: [model.at[0] + 0.0, model.at[1] + 45.0], ..model };
    second.id = outline + 1000;
    second.feature.as_mut().unwrap().model = other.id;
    let shift = |ring: &mut Vec<[f64; 2]>| ring.iter_mut().for_each(|q| q[1] += 45.0);
    shift(&mut second.outer);
    second.holes.iter_mut().for_each(shift);
    for area in &mut second.feature.as_mut().unwrap().areas {
        shift(&mut area.outer);
        area.holes.iter_mut().for_each(shift);
    }
    design.models.push(other);
    design.regions.push(second);
    p.steps[0].region_ids.push(outline + 1000);
    tie_of(&mut p, "p").levels = [(outline, vec![pocket.clone(), lost.clone()]), (outline + 1000, vec![lost.clone()])].into();
    let _ = rebate;
    let built = build(&p, "p", Part::Pocket).unwrap();
    let all: Vec<String> = built.warnings.iter().chain(built.notes.iter()).cloned().collect();
    assert_eq!(count(&all, &said(outline)), 1, "{all:?}");
    assert_eq!(count(&all, &said(outline + 1000)), 1, "{all:?}");
}

/// A counterbore at 4 in the floor of a rebate at 6, in a part 10 high
/// and stock as thick, picked alone, is cleared from the stock's
/// surface; with the rebate's level, from the rebate's floor, as before.
/// Either way nothing is cut into the part. If this fails, the material above
/// a level picked alone is never cleared, and the tool is fed into it.
#[test]
fn a_nested_level_picked_alone_is_cleared_from_the_surface() {
    use crate::against::{Grid, Maps, ModelMap};
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let mut part = Vec::new();
    part.extend(cap(&rect(0.0, 0.0, 20.0, 30.0), 10.0));
    for [x0, y0, x1, y1] in [[20.0, 0.0, 40.0, 10.0], [20.0, 20.0, 40.0, 30.0], [20.0, 10.0, 25.0, 20.0], [32.0, 10.0, 40.0, 20.0]] {
        part.extend(cap(&rect(x0, y0, x1, y1), 6.0));
    }
    part.extend(cap(&rect(25.0, 10.0, 32.0, 20.0), 4.0));
    part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
    let (mut p, found) = with_features(&part, placing(0.0, [30.0, 30.0]), 10.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let areas = &found[(outline - 100) as usize].feature.areas;
    let at = |floor: f64| areas.iter().find(|a| (a.floor - floor).abs() < 1e-6).unwrap();
    assert_eq!(at(4.0).top, Some(6.0), "{areas:#?}");
    let (rebate, bore) = (at(6.0).key.clone(), at(4.0).key.clone());
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&part, &p.design.as_ref().unwrap().models[0], Grid::of(&p).unwrap(), 10.0).unwrap()).unwrap();
    let starts = |p: &Project| -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = crate::heights::outline_areas(p, &p.steps[0], outline, area_feature(p, outline), 0.0)
            .unwrap()
            .into_iter()
            .map(|a| (a.start, a.depth))
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    };
    picked_preview(&mut p, outline, &[&bore], 0.0, &maps);
    assert_eq!(starts(&p), [(0.0, 6.0)]);
    picked_preview(&mut p, outline, &[&rebate, &bore], 0.0, &maps);
    assert_eq!(starts(&p), [(0.0, 4.0), (4.0, 6.0)]);
}

/// A part of flat steps, `size` wide and deep: over each box `[x0, y0,
/// x1, y1]` its height is the last one given for it. Caps alone, as the
/// parts beside it are made.
fn part_of_steps(size: [f64; 2], steps: &[([f64; 4], f64)]) -> Vec<crate::model::Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let cuts = |axis: usize| {
        let mut at: Vec<f64> = steps.iter().flat_map(|(b, _)| [b[axis], b[axis + 2]]).collect();
        at.sort_by(f64::total_cmp);
        at.dedup();
        at
    };
    let (xs, ys) = (cuts(0), cuts(1));
    let mut part = cap_down(&rect(0.0, 0.0, size[0], size[1]), 0.0);
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            let (mx, my) = ((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0);
            let over = |b: &[f64; 4]| b[0] < mx && mx < b[2] && b[1] < my && my < b[3];
            if let Some((_, z)) = steps.iter().rev().find(|(b, _)| over(b)) {
                part.extend(cap(&rect(x[0], y[0], x[1], y[1]), *z));
            }
        }
    }
    part
}

/// The height of a level's floor, and the start and the end typed for it.
type Ends = (f64, Option<f64>, Option<f64>);

/// A part with pockets one inside another at (20, 20) in a stock 100 mm
/// square, and what to ask of the steps that clear them.
struct Nested {
    p: Project,
    found: Vec<crate::features::Found>,
    outline: u32,
    maps: crate::against::Maps,
}

/// What became of a list of steps.
struct Went {
    list: crate::timeline::Timeline,
}

impl Nested {
    fn of(part: &[crate::model::Triangle], thickness: f64) -> Nested {
        use crate::against::{Grid, Maps, ModelMap};
        let (p, found) = with_features(part, placing(0.0, [20.0, 20.0]), thickness);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        let mut maps = Maps::default();
        let placed = &p.design.as_ref().unwrap().models[0];
        maps.keep(ModelMap::new(part, placed, Grid::of(&p).unwrap(), thickness).unwrap()).unwrap();
        Nested { p, found, outline, maps }
    }

    /// The keys of the levels whose floor is `floor` high, in the order
    /// the outline has them.
    fn keys(&self, floor: f64) -> Vec<String> {
        let areas = &self.found[(self.outline - 100) as usize].feature.areas;
        let keys: Vec<String> = areas.iter().filter(|a| (a.floor - floor).abs() < 1e-6).map(|a| a.key.clone()).collect();
        assert!(!keys.is_empty(), "no level at {floor}: {areas:#?}");
        keys
    }

    /// The key of the level whose floor is `floor` high and that lies at
    /// `at`.
    fn key_at(&self, floor: f64, at: [f64; 2]) -> String {
        let areas = &self.found[(self.outline - 100) as usize].feature.areas;
        areas.iter().find(|a| (a.floor - floor).abs() < 1e-6 && a.region().contains(at)).unwrap().key.clone()
    }

    /// A pocket on the outline, with no margin, that clears the levels
    /// with their floors at these heights, all of them where none is
    /// named, with ends typed for some.
    fn pocket(&self, id: &str, floors: &[f64], typed: &[Ends]) -> Step {
        let mut step = tied_pocket(id, vec![self.outline], &["t-endmill"]);
        let tie = step.from_model.as_mut().unwrap();
        tie.margin = 0.0;
        if !floors.is_empty() {
            tie.levels = [(self.outline, floors.iter().flat_map(|f| self.keys(*f)).collect())].into();
        }
        for &(floor, start, depth) in typed {
            for key in self.keys(floor) {
                tie.level_cuts.entry(self.outline).or_default().insert(key, crate::project::LevelEnds { start, depth });
            }
        }
        step
    }

    /// Takes the stock through the steps, every one of which can be
    /// made, and reads the project back from its file: what is saved is
    /// what is cut.
    fn run(&mut self, steps: Vec<Step>) -> Went {
        self.p.steps = steps;
        self.p.validate().unwrap();
        let read = crate::project::project_from_file_json(&crate::project::project_to_file_json(&self.p)).unwrap();
        let ties = |p: &Project| p.steps.iter().map(|s| s.from_model.clone()).collect::<Vec<_>>();
        assert_eq!(ties(&read), ties(&self.p));
        let list = crate::timeline::timeline_with(&self.p, &mut crate::timeline::Cache::default(), Some(&self.maps)).unwrap();
        for step in &list.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        }
        Went { list }
    }

    /// [`Nested::run`], with no fast move into standing material, nor
    /// any other problem.
    fn safe(&mut self, steps: Vec<Step>) -> Went {
        let went = self.run(steps);
        for step in &went.list.steps {
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        went
    }

    /// What step `id` cuts of shape `shape`.
    fn cut(&self, id: &str, shape: u32) -> crate::heights::ShapeCut {
        let step = self.p.steps.iter().find(|s| s.id == id).unwrap();
        crate::heights::shape_cuts(&self.p, step).unwrap().into_iter().find(|c| c.shape == shape).unwrap()
    }

    /// From where to where step `id` cuts each level of the outline it
    /// clears, with whether there is nothing to cut. Not the part's top
    /// where it is as high as the stock, which is a level of no depth.
    fn levels(&self, id: &str) -> Vec<(f64, f64, bool)> {
        let levels = self.cut(id, self.outline).levels;
        let round = |v: f64| (v * 1e6).round() / 1e6;
        levels.iter().filter(|l| l.depth > 0.0).map(|l| (round(l.start), round(l.depth), l.nothing_to_cut.is_some())).collect()
    }

    /// What step `id` says of the levels with nothing left to cut.
    fn nothing(&self, id: &str) -> Vec<String> {
        self.cut(id, self.outline).levels.iter().filter(|l| l.depth > 0.0).filter_map(|l| l.nothing_to_cut.clone()).collect()
    }
}

impl Went {
    /// How deep the stock is cut at these points at the end of the list,
    /// mm below its surface, to the thousandth. Not a number where
    /// nothing of it is left.
    fn deep(&self, at: &[[f64; 2]]) -> Vec<f64> {
        let last = self.list.snapshots.last().unwrap();
        at.iter()
            .map(|q| {
                let (ix, iy) = ((q[0] / self.list.cell) as usize, (q[1] / self.list.cell) as usize);
                (-last.heights[iy * self.list.nx + ix] as f64 * 1000.0).round() / 1000.0 + 0.0
            })
            .collect()
    }

    /// Whether the list says the steps cut into the part.
    fn into_the_part(&self) -> bool {
        self.list.models[0].tied.is_some()
    }

    fn step(&self, id: &str) -> &crate::timeline::StepRun {
        self.list.steps.iter().find(|s| s.step_id == id).unwrap()
    }

    /// What the files of step `id` say as they are made.
    fn said(&self, id: &str) -> &[String] {
        &self.step(id).part.as_ref().unwrap().as_ref().as_ref().unwrap().warnings
    }

    fn fast_into_wood(&self, id: &str) -> bool {
        self.step(id).problems.iter().any(|p| p.message.contains("rapid"))
    }
}

/// An inlay without shapes, whose plug cannot be made, and its glue-up,
/// which cannot be done then.
fn not_glued(like: &Step) -> [Step; 2] {
    let bare = |id: &str, task: Task| Step {
        id: id.into(),
        name: id.into(),
        region_ids: Vec::new(),
        from_model: None,
        task,
        ..like.clone()
    };
    [bare("inlay", vcarve_project(true).steps[0].task.clone()), bare("glue", Task::Glue { inlay_id: "inlay".into() })]
}

fn left_out(mut step: Step) -> Step {
    step.suppressed = true;
    step
}

/// Three pockets one inside another, 3, 6 and 9 mm deep in a part as
/// high as its stock, and a point in each of them, outermost first, with
/// one beside them on the part's top.
fn three_deep() -> (Nested, [[f64; 2]; 4]) {
    (Nested::of(&three_nested_pockets(), 12.0), [[27.5, 40.0], [32.5, 40.0], [45.0, 40.0], [22.5, 40.0]])
}

/// Cases 1 and 2 of "One pocket inside another" in the plan for depths:
/// the part's numbers. Each level starts at the floor of the one it lies
/// in, where that is cleared too, else of the one round that, and at the
/// surface where none is. If
/// this fails, a level is cut from below the wood that stands over it, or
/// a pocket picked for one level goes deeper or wider than it.
#[test]
fn levels_one_inside_another_are_cleared_outer_first_and_each_alone_from_the_surface() {
    let (mut n, at) = three_deep();
    let went = n.safe(vec![n.pocket("p", &[], &[])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 6.0, false), (6.0, 9.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 9.0, 0.0]);
    assert!(!went.into_the_part());
    // Outer first; the walls are gone round after it.
    let built = went.step("p").part.as_ref().unwrap().as_ref().as_ref().unwrap();
    let on_a_floor = |z: &f64| [-3.0, -6.0, -9.0].iter().any(|f| (f - z).abs() < 1e-6);
    let mut floors: Vec<f64> = ends(built).iter().map(|q| q[2].round()).zip(ends(built)).filter(|(_, q)| on_a_floor(&q[2])).map(|f| f.0).collect();
    floors.dedup();
    assert_eq!(floors[..3], [-3.0, -6.0, -9.0], "{floors:?}");

    for (floors, levels, deep) in [
        (&[9.0, 6.0][..], vec![(0.0, 3.0, false), (3.0, 6.0, false)], [3.0, 6.0, 6.0, 0.0]),
        // The outer alone.
        (&[9.0], vec![(0.0, 3.0, false)], [3.0, 3.0, 3.0, 0.0]),
        // An inner alone, from the surface.
        (&[6.0], vec![(0.0, 6.0, false)], [0.0, 6.0, 6.0, 0.0]),
        (&[3.0], vec![(0.0, 9.0, false)], [0.0, 0.0, 9.0, 0.0]),
        // The one between them left standing: the innermost starts on the
        // outermost's floor, which took the wood over the one between too.
        (&[9.0, 3.0], vec![(0.0, 3.0, false), (3.0, 9.0, false)], [3.0, 3.0, 9.0, 0.0]),
    ] {
        let went = n.safe(vec![n.pocket("p", floors, &[])]);
        assert_eq!(n.levels("p"), levels, "{floors:?}");
        assert_eq!(went.deep(&at), deep, "{floors:?}");
        assert!(!went.into_the_part(), "{floors:?}");
    }
}

/// Cases 3 and 4: an outer level typed shallower or deeper than the part
/// has it. The inner starts on what is left standing there; of one the
/// outer takes all away, nothing is left, and that is said. If this fails,
/// the inner's tool comes fast down into the wood left over it, or the
/// step does not say that the inner pocket is gone.
#[test]
fn an_outer_level_typed_shallower_or_deeper_moves_the_start_of_the_one_in_it() {
    let (mut n, at) = three_deep();
    let taken = |level: &str, to: f64| format!("Level {level} mm deep) has nothing left to cut: level A round it is cleared to {to} mm.");
    for (typed, levels, deep, nothing) in [
        // Shallower: what is left stands over the inner.
        (2.0, [(0.0, 2.0, false), (2.0, 6.0, false), (6.0, 9.0, false)], [2.0, 6.0, 9.0, 0.0], vec![]),
        (0.4, [(0.0, 0.4, false), (0.4, 6.0, false), (6.0, 9.0, false)], [0.4, 6.0, 9.0, 0.0], vec![]),
        // Deeper, short of the inner's floor: it starts there.
        (4.0, [(0.0, 4.0, false), (4.0, 6.0, false), (6.0, 9.0, false)], [4.0, 6.0, 9.0, 0.0], vec![]),
        // At its floor, and below it.
        (6.0, [(0.0, 6.0, false), (3.0, 6.0, true), (6.0, 9.0, false)], [6.0, 6.0, 9.0, 0.0], vec![taken("B (6", 6.0)]),
        (7.0, [(0.0, 7.0, false), (3.0, 6.0, true), (7.0, 9.0, false)], [7.0, 7.0, 9.0, 0.0], vec![taken("B (6", 7.0)]),
        (
            9.5,
            [(0.0, 9.5, false), (3.0, 6.0, true), (6.0, 9.0, true)],
            [9.5, 9.5, 9.5, 0.0],
            vec![taken("B (6", 9.5), taken("C (9", 9.5)],
        ),
    ] {
        let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(typed))])]);
        assert_eq!(n.levels("p"), levels, "{typed}");
        assert_eq!(went.deep(&at), deep, "{typed}");
        assert_eq!(n.nothing("p"), nothing, "{typed}");
        // Cut into the part where it is deeper than that, and said.
        assert_eq!(went.into_the_part(), typed > 3.0, "{typed}");
        let said = went.said("p");
        assert_eq!(said.iter().filter(|w| w.contains("nothing left to cut")).count(), nothing.len(), "{typed}: {said:?}");
        for why in &nothing {
            assert!(said.contains(&format!("{why} It is left out.")), "{typed}: {said:?}");
        }
    }
    // The one between them short: the innermost starts on it, and the
    // outermost is none of its matter.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(4.5))])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 4.5, false), (4.5, 9.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 4.5, 9.0, 0.0]);
    // Right through the stock, the two in it gone by it.
    let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(12.2))])]);
    assert_eq!(n.levels("p").iter().map(|l| l.2).collect::<Vec<_>>(), [false, true, true]);
    let deep = went.deep(&at);
    assert!(deep[..3].iter().all(|d| d.is_nan() || *d >= 12.0) && deep[3] == 0.0, "{deep:?}");
}

/// An inner level typed right through, and one that starts deeper beside
/// a through one: the through cut does not wait till last, where its own
/// wood would stand in the way of the one in it.
#[test]
fn a_level_typed_right_through_is_cut_before_the_one_in_it() {
    let (mut n, at) = three_deep();
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(12.2)), (3.0, Some(6.0), Some(12.5))])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 12.2, false), (6.0, 12.5, false)]);
    let deep = went.deep(&at);
    assert!(deep[0] == 3.0 && deep[1..3].iter().all(|d| d.is_nan() || *d >= 12.0), "{deep:?}");
}

/// Cases 5 and 6: an inner level typed to end above the outer's floor
/// has nothing to cut; one typed to start above that floor cuts air
/// first; one typed to start below it has wood over it, which the fast
/// move down goes into, and the list says so, unless the wood is gone.
/// If this fails, a start typed is not where the cut starts, or wood over
/// it is not told of.
#[test]
fn an_inner_level_typed_to_start_or_end_off_the_outers_floor_is_cut_as_typed() {
    let (mut n, at) = three_deep();
    let two = [9.0, 6.0];
    // Ends above the outer's floor, at it, and below it.
    for (typed, nothing) in [(2.0, true), (3.0, true), (3.5, false)] {
        let went = n.safe(vec![n.pocket("p", &two, &[(6.0, None, Some(typed))])]);
        assert_eq!(n.levels("p")[1].2, nothing, "{typed}");
        assert_eq!(went.deep(&at), [3.0, typed.max(3.0), typed.max(3.0), 0.0], "{typed}");
        assert_eq!(went.said("p").iter().any(|w| w.contains("It is left out.")), nothing, "{typed}");
        assert!(!went.into_the_part());
    }
    // Typed so with the innermost cleared too: that starts no lower than
    // what is really left there.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(2.0))])]);
    assert_eq!(went.deep(&at), [3.0, 3.0, 9.0, 0.0]);
    assert!(n.levels("p")[2].0 <= 3.0);
    // Typed to start where it ends: left out, and the innermost starts on
    // the outermost's floor, as with a level not picked.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, Some(6.0), None)])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (6.0, 6.0, true), (3.0, 9.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 3.0, 9.0, 0.0]);

    // Starts above the outer's floor: air, and the same cut.
    for start in [0.0, 1.0, 3.0] {
        let went = n.safe(vec![n.pocket("p", &two, &[(6.0, Some(start), None)])]);
        assert_eq!(n.levels("p"), [(0.0, 3.0, false), (start, 6.0, false)]);
        assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0], "{start}");
    }
    // Below it: 2 mm of wood over the start. Made as typed, and said.
    let deeper = n.pocket("p", &two, &[(6.0, Some(5.0), None)]);
    let went = n.run(vec![deeper.clone()]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (5.0, 6.0, false)]);
    assert!(went.fast_into_wood("p"), "{:?}", went.step("p").problems);
    // The wood gone first, by another step: none of it.
    let first = n.pocket("first", &two, &[(6.0, None, Some(5.0))]);
    let went = n.safe(vec![first, deeper]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    // Or by the level round it, typed as deep in the same step.
    let went = n.safe(vec![n.pocket("p", &two, &[(9.0, None, Some(5.0)), (6.0, Some(5.0), None)])]);
    assert_eq!(went.deep(&at), [5.0, 6.0, 6.0, 0.0]);
}

/// Case 7: the outer level and the inner in two steps, either one first,
/// with the first one left out of the files, and with the outer typed.
/// If this fails, the inner's tool comes fast down into wood the outer's
/// step was to take away and did not.
#[test]
fn two_levels_in_two_steps_are_safe_in_either_order_and_with_the_first_left_out() {
    let (mut n, at) = three_deep();
    let inner = n.pocket("inner", &[6.0], &[]);
    // What the outer is typed to, where the inner starts after it, and
    // how deep the outer is at the end.
    for (typed, starts, deep) in [(None, 3.0, 3.0), (Some(2.0), 2.0, 2.0), (Some(5.0), 5.0, 5.0), (Some(7.0), 3.0, 7.0)] {
        let ends = typed.map(|depth| (9.0, None, Some(depth)));
        let outer = n.pocket("outer", &[9.0], ends.as_slice());
        let both: [f64; 2] = [deep, f64::max(deep, 6.0)];
        let went = n.safe(vec![outer.clone(), inner.clone()]);
        assert_eq!(n.levels("inner"), [(starts, 6.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at)[..2], both, "{typed:?}");
        // The inner first: from the surface; the outer after it.
        let went = n.safe(vec![inner.clone(), outer.clone()]);
        assert_eq!(n.levels("inner"), [(0.0, 6.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at)[..2], both, "{typed:?}");
        // The outer left out: from the surface, and the outer uncut.
        let went = n.safe(vec![left_out(outer.clone()), inner.clone()]);
        assert_eq!(n.levels("inner"), [(0.0, 6.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [0.0, 6.0, 6.0, 0.0], "{typed:?}");
        // The inner left out.
        let went = n.safe(vec![left_out(inner.clone()), outer]);
        assert_eq!(went.deep(&at)[..2], [deep; 2], "{typed:?}");
    }
    // The outer typed to start below the surface, the wood over that
    // gone by a step before it.
    let first = n.pocket("first", &[9.0], &[(9.0, None, Some(1.0))]);
    let outer = n.pocket("outer", &[9.0], &[(9.0, Some(1.0), Some(2.5))]);
    let went = n.safe(vec![first, outer, inner.clone()]);
    assert_eq!(went.deep(&at)[..2], [2.5, 6.0]);
    // Nothing of the outer is cut, as typed: the inner is none the wiser
    // and starts at the surface.
    n.p.steps = vec![n.pocket("outer", &[9.0], &[(9.0, Some(3.0), None)]), inner];
    assert_eq!(n.levels("inner"), [(0.0, 6.0, false)]);
    // The inner typed to start at the outer's floor: where the outer is
    // not cleared first, there is wood over it, and that is told of.
    let inner = n.pocket("inner", &[6.0], &[(6.0, Some(3.0), Some(5.5))]);
    let outer = n.pocket("outer", &[9.0], &[]);
    let went = n.safe(vec![outer.clone(), inner.clone()]);
    assert_eq!(went.deep(&at)[..2], [3.0, 5.5]);
    assert!(n.run(vec![inner.clone(), outer.clone()]).fast_into_wood("inner"));
    assert!(n.run(vec![left_out(outer), inner]).fast_into_wood("inner"));
}

/// Case 9: two pockets in one, round an island. What is typed for one of
/// the two is its alone, and what is typed for the one round them holds
/// for both; the island stands. If this fails, a level typed moves
/// another, or an island is cut away.
#[test]
fn two_pockets_in_one_round_an_island_are_cut_each_as_typed() {
    let part = part_of_steps(
        [50.0, 40.0],
        &[
            ([0.0, 0.0, 50.0, 40.0], 12.0),
            ([5.0, 5.0, 45.0, 35.0], 9.0),
            ([8.0, 10.0, 18.0, 30.0], 5.0),
            ([32.0, 10.0, 42.0, 30.0], 5.0),
            ([22.0, 15.0, 28.0, 25.0], 12.0),
        ],
    );
    let mut n = Nested::of(&part, 12.0);
    // The floor round them, the left one, the right one, the island.
    let at = [[45.0, 29.0], [33.0, 40.0], [57.0, 40.0], [45.0, 40.0]];
    let went = n.safe(vec![n.pocket("p", &[], &[])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 7.0, false), (3.0, 7.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 7.0, 7.0, 0.0]);

    // The floor round them 1 mm short: both start on it.
    let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(2.0))])]);
    assert_eq!(n.levels("p"), [(0.0, 2.0, false), (2.0, 7.0, false), (2.0, 7.0, false)]);
    assert_eq!(went.deep(&at), [2.0, 7.0, 7.0, 0.0]);
    assert!(!went.into_the_part());
    // 8 mm deep: both are gone by it, and the island is not.
    let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(8.0))])]);
    assert_eq!(n.nothing("p").len(), 2);
    assert_eq!(went.deep(&at), [8.0, 8.0, 8.0, 0.0]);
    // One of the two alone, typed.
    let mut step = n.pocket("p", &[], &[]);
    let ends = crate::project::LevelEnds { start: Some(1.0), depth: Some(4.0) };
    step.from_model.as_mut().unwrap().level_cuts = [(n.outline, [(n.key_at(5.0, at[1]), ends)].into())].into();
    let went = n.safe(vec![step]);
    assert_eq!(went.deep(&at), [3.0, 4.0, 7.0, 0.0]);
    let mut levels = n.levels("p");
    levels.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(levels, [(0.0, 3.0, false), (1.0, 4.0, false), (3.0, 7.0, false)]);
}

/// Case 9, an inner pocket that runs out to the part's side, and so the
/// one round it: with a margin, the waste beside the part is cleared as
/// deep as the levels beside it are really cut. If this fails, the ring
/// round the part is cut deeper than any level, or leaves wood standing
/// where the tool comes in.
#[test]
fn a_level_open_to_the_side_takes_the_ring_round_the_part_as_deep_as_it_is_cut() {
    let part = part_of_steps(
        [50.0, 40.0],
        &[([0.0, 0.0, 50.0, 40.0], 12.0), ([10.0, 5.0, 50.0, 35.0], 9.0), ([20.0, 12.0, 50.0, 28.0], 5.0)],
    );
    let mut n = Nested::of(&part, 12.0);
    // The outer, the inner, and the waste beside the part by the inner.
    let at = [[40.0, 28.5], [55.0, 40.0], [73.0, 40.0]];
    let with_margin = |mut step: Step| {
        step.from_model.as_mut().unwrap().margin = 6.0;
        step
    };
    for (typed, deep) in [
        (&[][..], [3.0, 7.0]),
        (&[(9.0, None, Some(2.0))], [2.0, 7.0]),
        (&[(5.0, None, Some(6.0))], [3.0, 6.0]),
        (&[(5.0, None, Some(8.0))], [3.0, 8.0]),
        (&[(9.0, None, Some(7.5))], [7.5, 7.5]),
        (&[(5.0, None, Some(2.0))], [3.0, 3.0]),
        (&[(9.0, None, Some(2.0)), (5.0, Some(1.0), Some(6.5))], [2.0, 6.5]),
    ] {
        let went = n.safe(vec![n.pocket("p", &[], typed)]);
        assert_eq!(went.deep(&at)[..2], deep, "{typed:?}");
        let went = n.safe(vec![with_margin(n.pocket("p", &[], typed))]);
        assert_eq!(went.deep(&at), [deep[0], deep[1], deep[1]], "{typed:?} with a margin");
    }
    // The inner alone, and the two in two steps.
    let inner = with_margin(n.pocket("inner", &[5.0], &[]));
    let outer = with_margin(n.pocket("outer", &[9.0], &[(9.0, None, Some(2.5))]));
    assert_eq!(n.safe(vec![inner.clone()]).deep(&at), [0.0, 7.0, 7.0]);
    for steps in [vec![outer.clone(), inner.clone()], vec![inner, outer]] {
        assert_eq!(n.safe(steps).deep(&at), [2.5, 7.0, 7.0]);
    }
}

/// Case 11: a round hole with an id of its own in a level of the
/// outline, in one step with it and in two. The hole starts on what the
/// level leaves; of one a level is typed through or past, nothing is
/// left. If this fails, a hole's tool comes fast down into a floor typed
/// short, or a counterbore typed through leaves its wood standing where
/// the hole's tool comes down.
#[test]
fn a_hole_in_a_level_starts_on_what_the_level_leaves() {
    use crate::model::fixtures::counterbore;
    // The stock 12 thick, the part 10: its top 2 down, the disc 5, the
    // hole through.
    let part = crate::model::fixtures::moved(&counterbore(true), [20.0, 20.0, 0.0]);
    let mut n = Nested::of(&part, 12.0);
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let outer = &n.found[(n.outline - 100) as usize].region;
    let middle = outer.outer.iter().fold([0.0, 0.0], |m, q| [m[0] + q[0] / outer.outer.len() as f64, m[1] + q[1] / outer.outer.len() as f64]);
    let at = [middle, [middle[0] + 4.5, middle[1]], [middle[0] + 12.0, middle[1]]];
    let bottom = |d: f64| d.is_nan() || d >= 12.0;
    for (typed, starts, disc) in [(None, 5.0, 5.0), (Some(4.0), 4.0, 4.0), (Some(6.5), 6.5, 6.5)] {
        let ends = typed.map(|depth| (7.0, None, Some(depth)));
        let mut both = n.pocket("both", &[], ends.as_slice());
        both.region_ids = vec![n.outline, hole];
        let went = n.safe(vec![both]);
        assert_eq!(n.cut("both", hole).start, starts, "{typed:?}");
        let deep = went.deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [disc, 2.0], "{typed:?}: {deep:?}");
        // In two steps, the level first.
        let level = n.pocket("level", &[], ends.as_slice());
        let mut bore = tied_pocket("bore", vec![hole], &["t-endmill"]);
        let went = n.safe(vec![level.clone(), bore.clone()]);
        assert_eq!(n.cut("bore", hole).start, starts, "{typed:?}");
        let deep = went.deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [disc, 2.0], "{typed:?}: {deep:?}");
        // The hole first, or with the level left out: a shape of its
        // own starts at its own top, as ever, and the wood over it is
        // told of.
        assert!(n.run(vec![bore.clone(), level.clone()]).fast_into_wood("bore"), "{typed:?}");
        assert!(n.run(vec![left_out(level.clone()), bore.clone()]).fast_into_wood("bore"), "{typed:?}");
        // Typed to start at the surface, it is safe.
        bore.from_model.as_mut().unwrap().starts = [(hole, 0.0)].into();
        let deep = n.safe(vec![bore.clone(), level.clone()]).deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [disc, 2.0], "{typed:?}: {deep:?}");
        let deep = n.safe(vec![left_out(level), bore]).deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [0.0, 0.0], "{typed:?}: {deep:?}");
    }
    // The level typed right through: the hole is gone by it.
    let mut both = n.pocket("both", &[], &[(7.0, None, Some(12.2))]);
    both.region_ids = vec![n.outline, hole];
    let went = n.safe(vec![both]);
    let why = format!(
        "Shape {hole} has nothing left to cut: level A round it is cleared to 12.2 mm."
    );
    // A hole right through goes no deeper than the stock.
    assert_eq!(n.cut("both", hole).nothing_to_cut, Some(why.clone()));
    let said = went.said("both");
    assert!(said.iter().any(|w| w.contains(&why)), "{said:?}");
    let deep = went.deep(&at);
    assert!(deep[..2].iter().all(|d| d.is_nan() || *d >= 12.0) && deep[2] == 2.0, "{deep:?}");
}

/// Case 12: two pockets alike, each in one of its own: two outers of
/// different depths, and two of one depth of which one is typed. Each
/// inner starts by the outer it lies in. If this fails, an end typed for
/// one pocket moves the start of another across the part.
#[test]
fn pockets_alike_in_two_others_start_each_by_the_one_it_lies_in() {
    let two = |right: f64| {
        part_of_steps(
            [60.0, 30.0],
            &[
                ([0.0, 0.0, 60.0, 30.0], 12.0),
                ([4.0, 4.0, 28.0, 26.0], 9.0),
                ([32.0, 4.0, 56.0, 26.0], right),
                ([10.0, 9.0, 22.0, 21.0], 4.0),
                ([38.0, 9.0, 50.0, 21.0], 4.0),
            ],
        )
    };
    // In the left one and its inner, in the right one and its inner.
    let at = [[26.5, 35.0], [36.0, 35.0], [54.5, 35.0], [64.0, 35.0]];
    let by_side = |n: &Nested| -> Vec<(bool, f64, f64)> {
        let areas = &n.found[(n.outline - 100) as usize].feature.areas;
        let mut out: Vec<(bool, f64, f64)> = n
            .cut("p", n.outline)
            .levels
            .iter()
            .filter(|l| l.depth > 0.0)
            .map(|l| {
                let area = areas.iter().find(|a| a.key == l.key).unwrap().region();
                (area.contains(at[2]) || area.contains(at[3]), l.start, l.depth)
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
        out
    };
    let mut n = Nested::of(&two(7.0), 12.0);
    let went = n.safe(vec![n.pocket("p", &[], &[])]);
    assert_eq!(by_side(&n), [(false, 0.0, 3.0), (false, 3.0, 8.0), (true, 0.0, 5.0), (true, 5.0, 8.0)]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 5.0, 8.0]);
    // The deeper outer 1 mm short: its own inner alone starts higher.
    let went = n.safe(vec![n.pocket("p", &[], &[(7.0, None, Some(4.0))])]);
    assert_eq!(by_side(&n), [(false, 0.0, 3.0), (false, 3.0, 8.0), (true, 0.0, 4.0), (true, 4.0, 8.0)]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 4.0, 8.0]);

    // Two outers of one depth, the right one typed short.
    let mut n = Nested::of(&two(9.0), 12.0);
    let right = n.key_at(9.0, at[2]);
    let mut step = n.pocket("p", &[], &[]);
    let ends = crate::project::LevelEnds { start: None, depth: Some(1.5) };
    step.from_model.as_mut().unwrap().level_cuts = [(n.outline, [(right.clone(), ends)].into())].into();
    let went = n.safe(vec![step.clone()]);
    assert_eq!(by_side(&n), [(false, 0.0, 3.0), (false, 3.0, 8.0), (true, 0.0, 1.5), (true, 1.5, 8.0)]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 1.5, 8.0]);
    // The outers in a step of their own, then the inners; and with the
    // left outer alone cleared before them, the right inner starts at the
    // surface.
    let inners = n.pocket("inners", &[4.0], &[]);
    let mut outers = n.pocket("outers", &[9.0], &[]);
    outers.from_model.as_mut().unwrap().level_cuts = step.from_model.unwrap().level_cuts;
    let went = n.safe(vec![outers.clone(), inners.clone()]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 1.5, 8.0]);
    outers.from_model.as_mut().unwrap().levels.get_mut(&n.outline).unwrap().retain(|key| *key != right);
    let went = n.safe(vec![outers, inners]);
    let mut starts: Vec<f64> = n.levels("inners").iter().map(|l| l.0).collect();
    starts.sort_by(f64::total_cmp);
    assert_eq!(starts, [0.0, 3.0]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 0.0, 8.0]);
}

/// A file of version 18 that left material above the floors makes the
/// same files once it is read, line for line: nested levels whole and
/// picked, with a margin and with none, a hole in a level pocketed and
/// drilled, and the contour round the part. If this fails, opening an old
/// project changes its G-code.
#[test]
fn a_version_18_file_that_left_material_makes_the_same_files_once_read() {
    use crate::model::fixtures::{counterbore, moved};
    let gcode = |p: &Project| -> Vec<String> {
        let list = crate::timeline::timeline(p).unwrap();
        assert!(list.steps.iter().all(|s| s.errors.is_empty()), "{:?}", list.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
        list.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect()
    };
    let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
    let same = |n: &Nested, steps: Vec<Step>, leave: f64| {
        let mut p = n.p.clone();
        p.steps = steps;
        for step in &mut p.steps {
            step.from_model.as_mut().unwrap().leave = leave;
        }
        let text = crate::project::project_to_file_json(&p).replace(&now, "\"formatVersion\": 18");
        // As the file has it, its numbers rounded as it writes them.
        let mut before = crate::project::project_from_file_json(&text.replace(&format!("\"leave\": {leave}"), "\"leave\": 0.0")).unwrap();
        for step in &mut before.steps {
            step.from_model.as_mut().unwrap().leave = leave;
        }
        let after = crate::project::project_from_file_json(&text).unwrap();
        assert!(after.steps.iter().all(|s| s.from_model.as_ref().unwrap().leave == 0.0));
        assert_ne!(before.steps, after.steps);
        assert_eq!(gcode(&before), gcode(&after));
    };
    let (n, _) = three_deep();
    let with_margin = {
        let mut step = n.pocket("p", &[], &[]);
        step.from_model.as_mut().unwrap().margin = 3.0;
        step
    };
    for leave in [0.5, 0.25] {
        same(&n, vec![n.pocket("p", &[], &[])], leave);
        same(&n, vec![with_margin.clone()], leave);
        same(&n, vec![n.pocket("p", &[9.0, 3.0], &[])], leave);
        same(&n, vec![n.pocket("a", &[9.0], &[]), n.pocket("b", &[6.0], &[]), n.pocket("c", &[3.0], &[])], leave);
        same(&n, vec![n.pocket("b", &[6.0], &[]), n.pocket("a", &[9.0], &[])], leave);
    }
    let n = Nested::of(&moved(&counterbore(true), [20.0, 20.0, 0.0]), 12.0);
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let mut both = n.pocket("both", &[], &[]);
    both.region_ids = vec![n.outline, hole];
    same(&n, vec![both, tied_contour("out", vec![n.outline], false)], 0.5);
    same(&n, vec![n.pocket("level", &[], &[]), tied_pocket("bore", vec![hole], &["t-endmill"])], 0.5);
}

/// A drilling in a level another step ends short of the part's floor
/// starts on what is left there, whichever comes first in the list; one
/// typed starts as typed. What is kept of a step is made anew when a step
/// after it is typed otherwise, as it starts elsewhere then. If this
/// fails, the drill goes fast down into the wood left, or a file is shown
/// as made that is of the numbers before.
#[test]
fn a_hole_in_a_level_typed_short_is_drilled_from_what_is_left() {
    use crate::model::fixtures::{counterbore, moved};
    let mut n = Nested::of(&moved(&counterbore(true), [20.0, 20.0, 0.0]), 12.0);
    n.p.tools = with_holes_and_edges(Vec::new()).tools;
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let drill = tied_drilling("drill", vec![hole], "t-drill");
    let went = n.safe(vec![n.pocket("level", &[], &[]), drill.clone()]);
    assert_eq!(n.cut("drill", hole).start, 5.0);
    let first = went.said("drill").to_vec();
    let went = n.safe(vec![n.pocket("level", &[], &[(7.0, None, Some(3.5))]), drill.clone()]);
    assert_eq!(n.cut("drill", hole).start, 3.5);
    assert_eq!(went.said("drill"), first);
    let mut typed = drill.clone();
    typed.from_model.as_mut().unwrap().starts = [(hole, 1.0)].into();
    n.safe(vec![n.pocket("level", &[], &[(7.0, None, Some(3.5))]), typed]);
    assert_eq!(n.cut("drill", hole).start, 1.0);

    // The drilling first, and one thing after it typed: its start moves
    // with it, also where what went before is kept.
    let mut cache = crate::timeline::Cache::default();
    for depth in [None, Some(3.5), Some(4.0), None] {
        let ends = depth.map(|depth| (7.0, None, Some(depth)));
        n.p.steps = vec![drill.clone(), n.pocket("level", &[], ends.as_slice())];
        let kept = crate::timeline::timeline_with(&n.p, &mut cache, None).unwrap();
        let anew = crate::timeline::timeline_with(&n.p, &mut crate::timeline::Cache::default(), None).unwrap();
        let again = crate::timeline::timeline_with(&n.p, &mut crate::timeline::Cache::default(), None).unwrap();
        eprintln!("{depth:?} again {}", again == anew);
        for (a, b) in kept.steps.iter().zip(&anew.steps) {
            eprintln!("{} {} | part {} seg {} prob {:?} {:?} warn {:?} {:?} ag {} loose {} min {:?} {:?} {:?} {:?} leasts {}", a.step_id, a == b, a.part == b.part, a.segments == b.segments, a.problems, b.problems, a.warnings, b.warnings, a.against == b.against, a.cut_loose == b.cut_loose, a.feed_minutes, b.feed_minutes, a.air_minutes, b.air_minutes, a.leasts == b.leasts);
        }
        eprintln!("files {} snaps {}", kept.files == anew.files, kept.snapshots == anew.snapshots);
        assert!(kept == anew, "{depth:?}");
        assert_eq!(n.cut("drill", hole).start, depth.unwrap_or(5.0));
    }
}

/// A 2 mm end mill with cutting edges `flutes` long, its shank `shank`
/// wide from where they end.
fn short_mill(id: &str, flutes: f64, shank: f64) -> Tool {
    Tool {
        id: id.into(),
        flute_length: Some(flutes),
        shank_diameter: shank,
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 800.0, 250.0, 0.8, 1.0)],
        ..Tool::new(format!("Ø2×{}", num(flutes)), ToolKind::FlatEnd, 2.0)
    }
}

fn with_tools(mut step: Step, ids: &[&str]) -> Step {
    if let Task::Pocket { clearing_tool_ids, .. } = &mut step.task {
        *clearing_tool_ids = ids.iter().map(|id| id.to_string()).collect();
    }
    step
}

impl Nested {
    /// [`Nested::of`] three pockets 3, 6 and 9 mm deep one in another,
    /// with the short end mills the tests use.
    fn with_short_mills() -> (Nested, [[f64; 2]; 4]) {
        let (mut n, at) = three_deep();
        n.p.tools.extend([
            short_mill("t-short", 4.0, 2.0),
            // Its shank passes beside the 5 mm round each pocket, and not.
            short_mill("t-narrow", 4.0, 11.9),
            short_mill("t-wide", 4.0, 12.5),
        ]);
        (n, at)
    }

    /// The list as it goes, also where a step of it cannot be made.
    fn went(&mut self, steps: Vec<Step>) -> Went {
        self.p.steps = steps;
        self.p.validate().unwrap();
        Went { list: crate::timeline::timeline(&self.p).unwrap() }
    }
}

impl Went {
    fn built(&self, id: &str) -> &Built {
        self.step(id).part.as_ref().unwrap().as_ref().as_ref().unwrap()
    }

    /// The lines before step `id` that name steps above it.
    fn after(&self, id: &str) -> Vec<&str> {
        let said = |line: &&String| line.contains("counts on being gone");
        self.built(id).before.iter().filter(said).map(String::as_str).collect()
    }
}

/// Case 10 of "One pocket inside another": a bit with 4 mm edges clears
/// the inner pocket 6 mm deep where the outer, 3 mm deep, is cleared
/// round it first: by the step itself, or by one above it, and not where
/// it is not. If this fails, a bit is buried past its edges, or a pocket
/// it can clear is refused.
#[test]
fn a_short_bit_reaches_an_inner_floor_only_where_the_outer_is_cleared_round_it_first() {
    let (mut n, at) = Nested::with_short_mills();
    let two = [9.0, 6.0];
    let refused = |deep: &str, reach: &str, from: &str| {
        vec![format!("The cut goes {deep} mm deep, but \"Ø2×4\" reaches only {reach} mm there: the material beside it stands from {from} mm.")]
    };
    // By the step itself.
    let own = with_tools(n.pocket("own", &two, &[]), &["t-short"]);
    let went = n.safe(vec![own.clone()]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    assert_eq!(went.after("own"), [""; 0]);
    assert_eq!(preview_built(went.built("own").clone()).problems, []);
    // By itself, where the stock is not known, as from the surface.
    assert_eq!(
        build_pocket(&n.p, "own").unwrap_err(),
        ["The cut goes 6 mm deep, but the cutting edges of \"Ø2×4\" are only 4 mm long."]
    );

    // By a step above it.
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = with_tools(n.pocket("inner", &[6.0], &[]), &["t-short"]);
    let went = n.safe(vec![outer.clone(), inner.clone()]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    assert_eq!(went.after("inner"), ["Run this after \"outer\" is done: it takes away material this file counts on being gone."]);
    // Its own file, run on a board where that is gone, meets nothing.
    let alone = preview_built(went.built("inner").clone());
    assert_eq!(alone.problems, []);

    // Not at all: the outer not cleared, left out, or cleared after it.
    let errors = |went: &Went| went.step("inner").errors.clone();
    assert_eq!(errors(&n.went(vec![inner.clone()])), refused("6", "4", "0"));
    assert_eq!(errors(&n.went(vec![left_out(outer.clone()), inner.clone()])), refused("6", "4", "0"));
    assert_eq!(errors(&n.went(vec![inner.clone(), outer.clone()])), refused("6", "4", "0"));

    // The outer typed: short of where the edges end, right at it, and
    // deeper than it has to be.
    for (typed, reaches) in [(1.5, false), (1.99, false), (2.0, true), (5.0, true)] {
        let outer = n.pocket("outer", &[9.0], &[(9.0, None, Some(typed))]);
        let steps = vec![outer, inner.clone()];
        if reaches {
            let went = n.safe(steps);
            assert_eq!(went.after("inner").len(), 1, "{typed}");
            assert_eq!(preview_built(went.built("inner").clone()).problems, [], "{typed}");
        } else {
            assert_eq!(errors(&n.went(steps)), refused("6", &num(typed + 4.0), &num(typed)));
        }
    }
    // Three deep in one step: each from the floor of the one round it.
    let all = with_tools(n.pocket("all", &[], &[]), &["t-short"]);
    assert_eq!(n.safe(vec![all]).deep(&at), [3.0, 6.0, 9.0, 0.0]);
    // Without the one between them, the innermost is too deep for it.
    let gap = with_tools(n.pocket("inner", &[9.0, 3.0], &[]), &["t-short"]);
    assert_eq!(errors(&n.went(vec![gap.clone()])), refused("9", "7", "3"));
    // A longer one before it in the step, which clears that one too, is
    // no help to it at the wall.
    let after_a_longer = with_tools(gap, &["t-endmill", "t-short"]);
    assert_eq!(errors(&n.went(vec![after_a_longer])), refused("9", "7", "3"));
}

/// Case 10, with a shank wider than the bit: the outer has to be wide
/// enough for it round the inner. If this fails, the shank rubs along the
/// outer pocket's wall.
#[test]
fn a_short_bit_with_a_wide_shank_goes_into_an_inner_pocket_only_where_the_outer_is_wide_enough() {
    let (mut n, at) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    for (tool, fits) in [("t-narrow", true), ("t-wide", false)] {
        let own = with_tools(n.pocket("p", &[9.0, 6.0], &[]), &[tool]);
        let inner = with_tools(n.pocket("p", &[6.0], &[]), &[tool]);
        for steps in [vec![own], vec![outer.clone(), inner]] {
            if fits {
                let went = n.safe(steps);
                assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0], "{tool}");
                assert_eq!(preview_built(went.built("p").clone()).problems, [], "{tool}");
            } else {
                assert_eq!(
                    n.went(steps).step("p").errors,
                    ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
                );
            }
        }
    }
}

/// What the page is told a bit reaches from is too little exactly where the
/// file is refused, also where only the shank is in the way. If this
/// fails, the row says nothing of a bit that gets no file.
#[test]
fn the_page_is_told_of_the_wood_in_a_wide_shanks_way_where_the_file_is_refused() {
    let (mut n, _) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    for (tool, reaches) in [("t-narrow", true), ("t-wide", false)] {
        let inner = with_tools(n.pocket("p", &[6.0], &[]), &[tool]);
        let steps = vec![outer.clone(), inner];
        assert_eq!(n.went(steps.clone()).step("p").errors.is_empty(), reaches, "{tool}");
        let (over, from) = n.wood_by_level(steps, "p", &[6.0])[0];
        assert_eq!((over, 6.0 - from <= 4.0), (3.0, reaches), "{tool} {from}");
    }
    let mut seen = [0, 0];
    for margin in [2.5, 3.0, 4.0] {
        for shank in [6.0, 9.0, 12.0, 20.0] {
            for shoulder in [None, Some(29.0)] {
                let mut n = a_plate_faced_and_cut_out(margin);
                let tool = n.p.tools.last_mut().unwrap();
                (tool.shank_diameter, tool.shoulder_length) = (shank, shoulder);
                let steps = n.p.steps.clone();
                let reaches = n.went(steps.clone()).step("out").errors.is_empty();
                let from = n.wood(steps, "out", None).unwrap().shapes[&n.outline].reach_from;
                assert_eq!(28.4 - from <= 28.0, reaches, "{margin} {shank} {shoulder:?}: {from}");
                seen[usize::from(reaches)] += 1;
            }
        }
    }
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
}

/// Case 10, with the outer's wall so close beside the inner's that the
/// bit itself runs along it above its edges.
#[test]
fn a_short_bit_does_not_go_into_an_inner_pocket_right_beside_the_outers_wall() {
    for (gap, fits) in [(0.2, false), (0.4, false), (1.5, true)] {
        let part = part_of_steps(
            [50.0, 40.0],
            &[
                ([0.0, 0.0, 50.0, 40.0], 12.0),
                ([5.0, 5.0, 45.0, 35.0], 9.0),
                ([5.0 + gap, 10.0, 40.0, 30.0], 6.0),
            ],
        );
        let mut n = Nested::of(&part, 12.0);
        n.p.tools.push(short_mill("t-short", 4.0, 2.0));
        let outer = n.pocket("outer", &[9.0], &[]);
        let own = with_tools(n.pocket("p", &[9.0, 6.0], &[]), &["t-short"]);
        let inner = with_tools(n.pocket("p", &[6.0], &[]), &["t-short"]);
        for steps in [vec![own], vec![outer, inner]] {
            if fits {
                n.safe(steps);
            } else {
                let said = n.went(steps).step("p").errors.clone();
                assert!(said.len() == 1 && said[0].ends_with("the material beside it stands from 0 mm."), "{gap}: {said:?}");
            }
        }
    }
}

/// Case 8: the second pocket set to only what is left, with a bit too
/// short for its floor from the surface.
#[test]
fn what_is_left_of_an_inner_pocket_is_cleared_by_a_short_bit_after_the_outer() {
    let (mut n, at) = Nested::with_short_mills();
    let rest = |mut step: Step| {
        if let Task::Pocket { rest, .. } = &mut step.task {
            *rest = true;
        }
        step
    };
    let outer = n.pocket("outer", &[9.0], &[]);
    let two = rest(with_tools(n.pocket("p", &[9.0, 6.0], &[]), &["t-short"]));
    let inner = rest(with_tools(n.pocket("p", &[6.0], &[]), &["t-short"]));
    for step in [&two, &inner] {
        let went = n.safe(vec![outer.clone(), step.clone()]);
        assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
        assert_eq!(went.after("p").len(), 1, "{:?}", went.built("p").before);
        assert_eq!(preview_built(went.built("p").clone()).problems, []);
    }
    // The outer left out: the two clear it themselves, the one cannot.
    let went = n.safe(vec![left_out(outer.clone()), two]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    assert_eq!(went.after("p"), [""; 0]);
    let went = n.went(vec![left_out(outer.clone()), inner]);
    assert_eq!(
        went.step("p").errors,
        ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
    );
    // With a bit long enough, its file says what it always said.
    let long = rest(n.pocket("p", &[6.0], &[]));
    let went = n.safe(vec![outer, long]);
    assert_eq!(went.after("p"), [""; 0]);
}

/// A step above that could not be made took no wood: what the others took
/// is gone all the same, and what it was to take still stands.
#[test]
fn a_short_bit_is_measured_from_the_wood_also_where_a_step_above_could_not_be_made() {
    let (mut n, _) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = with_tools(n.pocket("inner", &[6.0], &[]), &["t-short"]);
    let broken = with_tools(n.pocket("broken", &[3.0], &[]), &[]);
    let went = n.went(vec![outer.clone(), broken.clone(), inner.clone()]);
    assert_eq!(went.step("inner").errors, [""; 0]);
    // The one that could not be made is the one the bit counts on.
    let went = n.went(vec![with_tools(outer.clone(), &[]), inner.clone()]);
    assert_eq!(
        went.step("inner").errors,
        ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
    );
    // A glue-up that could not be done: wood may stand that the stock
    // lacks, and the reach is measured from the surface.
    assert_eq!(
        n.went([vec![outer.clone()], not_glued(&outer).to_vec(), vec![inner.clone()]].concat()).step("inner").errors,
        ["The cut goes 6 mm deep, but the cutting edges of \"Ø2×4\" are only 4 mm long."]
    );
    // Below it, or left out, it is none of its matter.
    assert_eq!(n.went(vec![outer.clone(), inner.clone(), broken.clone()]).step("inner").errors, [""; 0]);
    assert_eq!(n.went(vec![outer, left_out(broken), inner]).step("inner").errors, [""; 0]);
}

/// Several end mills in a step: each is held to the bands it fits in,
/// measured by band.
#[test]
fn each_end_mill_of_a_pocket_is_held_to_the_wood_round_the_bands_it_fits_in() {
    // A 6 mm wide well 9 mm deep in a floor 3 mm deep.
    let part = part_of_steps(
        [50.0, 40.0],
        &[([0.0, 0.0, 50.0, 40.0], 12.0), ([5.0, 5.0, 45.0, 35.0], 9.0), ([22.0, 17.0, 28.0, 23.0], 3.0)],
    );
    let mut n = Nested::of(&part, 12.0);
    let wide = Tool { flute_length: Some(3.5), shank_diameter: 8.0, ..Tool { diameter: 8.0, id: "t-eight".into(), name: "Ø8".into(), ..six() } };
    n.p.tools.extend([wide, short_mill("t-short", 4.0, 2.0), short_mill("t-long", 6.0, 2.0)]);
    // The wide one does not fit in the well, and is not held to it.
    let step = with_tools(n.pocket("p", &[], &[]), &["t-eight", "t-long"]);
    let went = n.safe(vec![step]);
    assert_eq!(went.deep(&[[27.0, 27.0], [45.0, 40.0]]), [3.0, 9.0]);
    let step = with_tools(n.pocket("p", &[], &[]), &["t-eight", "t-short"]);
    assert_eq!(
        n.went(vec![step]).step("p").errors,
        ["The cut goes 9 mm deep, but \"Ø2×4\" reaches only 7 mm there: the material beside it stands from 3 mm."]
    );
    // A pocket whose wide mill is short of the deepest it does not cut
    // hangs on nothing above it.
    let plain = with_tools(n.pocket("p", &[], &[]), &["t-eight", "t-endmill"]);
    n.p.steps = vec![plain.clone()];
    assert!(!stands_on_the_stock(&n.p, &plain));
}

/// A start typed below the surface: the file names the steps that took
/// the wood above it, and only where they did.
#[test]
fn a_pocket_with_a_start_typed_names_the_steps_its_start_counts_on() {
    let (mut n, _) = three_deep();
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = |n: &Nested, start: f64| n.pocket("inner", &[6.0], &[(6.0, Some(start), None)]);
    let step = inner(&n, 3.0);
    let went = n.safe(vec![outer.clone(), step.clone()]);
    assert_eq!(went.after("inner"), ["Run this after \"outer\" is done: it takes away material this file counts on being gone."]);
    // Two steps, each of which took its share of the area above it.
    let more = n.pocket("more", &[3.0], &[(3.0, None, Some(5.0))]);
    let round = n.pocket("round", &[6.0], &[(6.0, None, Some(4.0))]);
    let deeper = inner(&n, 4.0);
    let went = n.safe(vec![outer.clone(), more, round, deeper]);
    assert_eq!(went.after("inner"), ["Run this after \"more\" and \"round\" are done: they take away material this file counts on being gone."]);
    // Wood over the start: made as typed, the fast move found, and no
    // step is said to have taken it.
    let wood = inner(&n, 5.0);
    let went = n.run(vec![outer.clone(), wood]);
    assert!(went.fast_into_wood("inner"));
    assert_eq!(went.after("inner"), [""; 0]);
    // Typed at the surface it counts on nothing.
    let top = inner(&n, 0.0);
    assert_eq!(n.safe(vec![outer, top]).after("inner"), [""; 0]);
}

/// Which pockets and contours are built on the stock: no other comes to hang on the
/// steps above it.
#[test]
fn only_a_pocket_or_a_contour_with_a_start_typed_or_a_bit_too_short_stands_on_the_stock() {
    let (mut n, _) = Nested::with_short_mills();
    let plain = n.pocket("p", &[], &[]);
    let typed = n.pocket("p", &[], &[(6.0, Some(3.0), None)]);
    let ended = n.pocket("p", &[], &[(6.0, None, Some(5.0))]);
    let uncleared = n.pocket("p", &[9.0], &[(6.0, Some(3.0), None)]);
    let short = with_tools(plain.clone(), &["t-endmill", "t-short"]);
    let shallow = with_tools(n.pocket("p", &[9.0], &[]), &["t-short"]);
    let mut contour = plain.clone();
    contour.task = tied_contour("c", vec![n.outline], false).task;
    // A contour goes right through the part here: 12 mm, and 0.3 more.
    let on = |tool: Option<&str>, start: Option<f64>| {
        let mut step = contour.clone();
        if let Task::Contour { tool_id, .. } = &mut step.task {
            *tool_id = tool.map(String::from);
        }
        step.from_model.as_mut().unwrap().starts = start.map(|start| (n.outline, start)).into_iter().collect();
        step
    };
    let contours = [
        (on(Some("t-endmill"), None), false),
        (on(Some("t-endmill"), Some(3.0)), true),
        (on(Some("t-short"), None), true),
        (on(Some("t-vbit"), Some(3.0)), false),
        (on(None, Some(3.0)), false),
    ];
    assert!(n.p.tools.iter().any(|t| t.id == "t-vbit" && t.kind == ToolKind::VBit));
    for (step, stands) in
        [(plain, false), (typed, true), (ended, false), (uncleared, false), (short, true), (shallow, false)].into_iter().chain(contours)
    {
        n.p.steps = vec![step.clone()];
        assert_eq!(stands_on_the_stock(&n.p, &step), stands, "{step:#?}");
    }
}

impl Nested {
    /// The wood before the step `id` of `steps`, worked out from nothing.
    fn wood(&mut self, steps: Vec<Step>, id: &str, line: Option<[Point; 2]>) -> Option<crate::timeline::WoodBefore> {
        self.p.steps = steps;
        self.p.validate().unwrap();
        crate::timeline::wood_before(&self.p, id, line, &mut Default::default(), &Parts::none())
    }

    /// Of each level of the outline, outermost first: how deep the wood
    /// over it stands, and what a bit's reach is measured from.
    fn wood_by_level(&mut self, steps: Vec<Step>, id: &str, floors: &[f64]) -> Vec<(f64, f64)> {
        let keys: Vec<String> = floors.iter().flat_map(|f| self.keys(*f)).collect();
        let wood = self.wood(steps, id, None).unwrap();
        let levels = &wood.levels[&self.outline];
        keys.iter().map(|key| (levels[key].over, levels[key].reach_from)).collect()
    }
}

/// The wood over each level and round it, as the step gets to it. If
/// this fails, the page tells of wood over a start that is gone, or of
/// none where the bit goes into it.
#[test]
fn the_wood_before_a_step_is_told_by_level_as_the_step_gets_to_it() {
    let (mut n, _) = three_deep();
    let floors = [9.0, 6.0, 3.0];
    // All three in one step: each from the floor of the one before it.
    let all = n.pocket("p", &[], &[]);
    assert_eq!(n.wood_by_level(vec![all.clone()], "p", &floors), [(0.0, 0.0), (3.0, 3.0), (6.0, 6.0)]);
    // The outer by a step above it, and the one between not cleared: of
    // that one, the wood as it stands.
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = n.pocket("p", &[3.0], &[]);
    assert_eq!(n.wood_by_level(vec![outer.clone(), inner.clone()], "p", &floors), [(3.0, 0.0), (3.0, 3.0), (3.0, 3.0)]);
    // The outer left out, or below it.
    for steps in [vec![left_out(outer.clone()), inner.clone()], vec![inner.clone(), outer.clone()], vec![inner.clone()]] {
        assert_eq!(n.wood_by_level(steps, "p", &floors), [(0.0, 0.0); 3]);
    }
    // A step above that could not be made took nothing: the wood is as
    // the list has it. Where a glue-up could not be done, more may stand
    // than that, and the reach is from the surface, as the build has it.
    let broken = with_tools(n.pocket("broken", &[6.0], &[]), &[]);
    assert_eq!(n.wood_by_level(vec![outer.clone(), broken, inner.clone()], "p", &floors), [(3.0, 0.0), (3.0, 3.0), (3.0, 3.0)]);
    assert_eq!(n.wood_by_level([vec![outer.clone()], not_glued(&outer).to_vec(), vec![inner]].concat(), "p", &floors), [(3.0, 0.0); 3]);
}

/// An inner pocket that runs along a wall of its outer, with its start
/// typed at the outer's floor: the wall beside it is none of what stands
/// over it, but is what a bit's reach is measured from. If this fails,
/// the page says that wood stands over a start that is right.
#[test]
fn a_wall_an_inner_pocket_shares_with_its_outer_counts_for_the_reach_and_not_over_it() {
    let part = part_of_steps(
        [50.0, 40.0],
        &[([0.0, 0.0, 50.0, 40.0], 12.0), ([5.0, 5.0, 45.0, 35.0], 9.0), ([5.0, 10.0, 30.0, 30.0], 6.0)],
    );
    let mut n = Nested::of(&part, 12.0);
    n.p.tools.push(short_mill("t-short", 4.0, 2.0));
    let floors = [9.0, 6.0];
    for tools in [&["t-endmill"][..], &["t-short"], &["t-endmill", "t-short"]] {
        let both = with_tools(n.pocket("p", &floors, &[(6.0, Some(3.0), None)]), tools);
        assert_eq!(n.wood_by_level(vec![both], "p", &floors), [(0.0, 0.0), (3.0, 0.0)], "{tools:?}");
        let outer = n.pocket("outer", &[9.0], &[]);
        let inner = with_tools(n.pocket("p", &[6.0], &[(6.0, Some(3.0), None)]), tools);
        assert_eq!(n.wood_by_level(vec![outer, inner.clone()], "p", &floors)[1], (3.0, 0.0), "{tools:?}");
        // The outer not cleared.
        assert_eq!(n.wood_by_level(vec![inner], "p", &floors)[1], (0.0, 0.0), "{tools:?}");
    }
    // As the build has it: the start is right, and the short bit is not.
    let both = n.pocket("p", &floors, &[(6.0, Some(3.0), None)]);
    n.safe(vec![both.clone()]);
    assert_eq!(
        n.went(vec![with_tools(both, &["t-short"])]).step("p").errors,
        ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
    );
}

/// The whole of the answer, for a pocket, a contour and a drilling, with
/// a line across the stock; and the steps there is none for.
#[test]
fn the_wood_before_a_step_has_its_line_and_the_steps_that_took_it() {
    let (mut n, _) = three_deep();
    let outline = n.outline;
    let outer = n.pocket("outer", &[9.0], &[]);
    let mut pit = n.pocket("pit", &[3.0], &[]);
    pit.name = "The pit".into();
    let inner = n.pocket("p", &[6.0], &[]);
    let contour = tied_contour("c", vec![outline], false);
    let steps = vec![outer, left_out(n.pocket("out", &[6.0], &[])), pit, inner, contour];
    // From the stock's left edge to its right, through the middle.
    let wood = n.wood(steps.clone(), "p", Some([[0.0, 40.0], [100.0, 40.0]])).unwrap();
    assert_eq!(wood.after, ["outer", "The pit"]);
    let line = wood.line.unwrap();
    assert_eq!(line.length, 100.0);
    assert_eq!(line.wood.len(), 601);
    let at = |x: f64| line.wood[(x * 6.0) as usize];
    assert_eq!([at(0.0), at(20.0), at(27.5), at(45.0), at(62.5), at(100.0)], [0.0, 0.0, 3.0, 9.0, 3.0, 0.0]);
    // As JSON, the shape of the plan.
    let said = serde_json::to_value(n.wood(steps.clone(), "p", Some([[21.0, 40.0], [21.1, 40.0]]))).unwrap();
    let key = n.keys(6.0).remove(0);
    assert_eq!(said["levels"][outline.to_string()][key], serde_json::json!({ "over": 3.0, "reachFrom": 3.0 }));
    assert_eq!(said["shapes"][outline.to_string()]["over"], 3.0);
    assert_eq!(said["line"]["length"], 0.1);
    assert_eq!(said["after"], serde_json::json!(["outer", "The pit"]));
    assert!(serde_json::to_value(n.wood(steps.clone(), "p", None)).unwrap().get("line").is_none());
    // Past the stock's edges there is none; along no length, one place.
    let past = n.wood(steps.clone(), "p", Some([[-5.0, 40.0], [-5.0, 40.0]])).unwrap().line.unwrap();
    assert_eq!((past.length, past.wood), (0.0, vec![12.0; 2]));

    // The contour runs round the part outside, where nothing was cut.
    let round = n.wood(steps.clone(), "c", None).unwrap();
    assert_eq!(round.shapes[&outline], Wood { over: 0.0, reach_from: 0.0 });
    assert!(round.levels.is_empty() && round.after.is_empty());

    // A drawn step, one done by hand and none at all.
    let mut drawn = steps.clone();
    drawn[3].from_model = None;
    assert_eq!(n.wood(drawn, "p", None), None);
    assert_eq!(n.wood(steps, "nothing", None), None);
}

/// The wood over the holes of a drilling, after a pocket over one.
#[test]
fn the_wood_before_a_drilling_is_told_hole_by_hole() {
    // The counterbore down to 5 mm, and the hole through its floor, with
    // two beside it.
    let p = with_holes_and_edges(vec![
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_drilling("d", vec![12, 14, 30], "t-drill"),
    ]);
    let wood = crate::timeline::wood_before(&p, "d", None, &mut Default::default(), &Parts::none()).unwrap();
    let shapes: Vec<(u32, f64, f64)> = wood.shapes.iter().map(|(id, w)| (*id, w.over, w.reach_from)).collect();
    assert_eq!(shapes, [(12, 5.0, 0.0), (14, 0.0, 0.0), (30, 0.0, 0.0)]);
    assert!(wood.levels.is_empty());
    assert_eq!(wood.after, ["bore"]);
}

/// Asked of a list that is kept, nothing is built or cut for it, and
/// nothing kept is lost: the page goes on as if it had not asked. If this
/// fails, every look at the panel takes the stock through the list anew.
#[test]
fn the_wood_is_told_from_what_is_kept_and_what_is_kept_stays() {
    use crate::timeline::{timeline_with, wood_before, Cache};
    let (mut n, _) = three_deep();
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = n.pocket("p", &[6.0], &[]);
    // Two steps, then more than the stock is kept after.
    let mut steps = vec![outer.clone(), inner.clone()];
    for k in 0..30 {
        steps.push(left_out(n.pocket(&format!("more-{k}"), &[3.0], &[])));
    }
    n.p.steps = steps;
    let mut cache = Cache::default();
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    let fresh = wood_before(&n.p, "p", None, &mut Cache::default(), &Parts::none()).unwrap();
    assert_eq!(fresh.after, ["outer"]);
    for id in ["p", "p", "more-29"] {
        let told = wood_before(&n.p, id, None, &mut cache, &Parts::none()).unwrap();
        if id == "p" {
            assert_eq!(told, fresh);
        }
        timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
        assert_eq!(cache.redone, 0, "{id}");
    }
    // Kept after the second time it was asked: no more work than a look.
    let turns = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = turns.clone();
    crate::progress::watch(move |_| count.set(count.get() + 1), || wood_before(&n.p, "more-29", None, &mut cache, &Parts::none()));
    assert_eq!(turns.get(), 0);

    // The step above changed: what stands then.
    n.p.steps[0] = n.pocket("outer", &[9.0], &[(9.0, None, Some(2.0))]);
    let key = n.keys(6.0).remove(0);
    let told = wood_before(&n.p, "p", None, &mut cache, &Parts::none()).unwrap();
    assert_eq!(told.levels[&n.outline][&key].over, 2.0);
}

/// A pocket on the stock is made again as a step above it changes; any
/// other keeps its file, the very same, whatever is above it.
#[test]
fn only_what_stands_on_the_stock_is_made_again_as_a_step_above_it_changes() {
    use crate::timeline::{timeline_with, Cache};
    let (mut n, _) = Nested::with_short_mills();
    let outer = |n: &Nested, deep: f64| n.pocket("outer", &[9.0], &[(9.0, None, Some(deep))]);
    // Cut round the part, so that nothing of what it is changes with the
    // outer.
    let plain = tied_contour("plain", vec![n.outline], false);
    let short = with_tools(n.pocket("short", &[6.0], &[(6.0, Some(3.0), None)]), &["t-short"]);
    let mut cache = Cache::default();
    let mut files = |n: &mut Nested, deep: f64| {
        n.p.steps = vec![outer(n, deep), plain.clone(), short.clone()];
        let list = timeline_with(&n.p, &mut cache, None).unwrap();
        let part = |k: usize| list.steps[k].part.clone().unwrap();
        (part(1), part(2))
    };
    let (plain_then, short_then) = files(&mut n, 3.0);
    let (plain_now, short_now) = files(&mut n, 3.5);
    assert!(std::rc::Rc::ptr_eq(&plain_then, &plain_now));
    assert!(!std::rc::Rc::ptr_eq(&short_then, &short_now));
    assert!(short_now.is_ok());
    // Too shallow for the bit now: refused, though nothing of it changed.
    let (plain_now, short_now) = files(&mut n, 1.0);
    assert!(plain_now.is_ok() && short_now.is_err());
    // By itself the plain one is the same file.
    assert_eq!(plain_then.as_ref().as_ref().unwrap().gcode, build_pocket(&n.p, "plain").unwrap().gcode);
}

/// Three levels one in another, 5, 12 and 17 mm deep in a part as high as
/// its stock, and a point in each of them, outermost first, with one
/// beside them on the part's top. The letters are A, B and C.
fn five_twelve_seventeen() -> (Nested, [[f64; 2]; 4]) {
    let part = part_of_steps(
        [50.0, 40.0],
        &[
            ([0.0, 0.0, 50.0, 40.0], 20.0),
            ([5.0, 5.0, 45.0, 35.0], 15.0),
            ([10.0, 10.0, 40.0, 30.0], 8.0),
            ([15.0, 15.0, 35.0, 25.0], 3.0),
        ],
    );
    let mut n = Nested::of(&part, 20.0);
    for (id, flutes) in [("t-long", 30.0), ("t-twelve", 12.0), ("t-eleven", 11.9)] {
        n.p.tools.push(short_mill(id, flutes, 2.0));
    }
    (n, [[27.5, 40.0], [32.5, 40.0], [45.0, 40.0], [22.5, 40.0]])
}

/// The innermost and the outermost of three levels cleared, and the one
/// between them left out: to clear the outermost takes the wood over all
/// that lies in it, so the innermost starts on its floor, as it is really
/// cut, in this step or by one before it, and at the surface only where it
/// is not cleared first. If this fails, a bit that reaches the innermost
/// floor is refused, or one comes fast down into wood that stands.
#[test]
fn a_level_starts_on_the_deepest_level_round_it_that_is_cleared() {
    let (mut n, at) = five_twelve_seventeen();
    let long = |step: Step| with_tools(step, &["t-long"]);
    let all = |n: &Nested| n.levels("p");
    // The outermost really takes the wood over the one between.
    let outer = long(n.pocket("outer", &[15.0], &[]));
    assert_eq!(n.safe(vec![outer.clone()]).deep(&at), [5.0, 5.0, 5.0, 0.0]);

    // In one step, as the part has it and with the outermost typed: less
    // deep, deeper, and deeper than the one left out.
    for (typed, start) in [(None, 5.0), (Some(4.0), 4.0), (Some(7.0), 7.0), (Some(12.5), 12.5)] {
        let ends = typed.map(|depth| (15.0, None, Some(depth)));
        let went = n.safe(vec![long(n.pocket("p", &[15.0, 3.0], ends.as_slice()))]);
        assert_eq!(all(&n), [(0.0, start, false), (start, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, start, 17.0, 0.0], "{typed:?}");

        // In two, either one first, and with the outermost left out.
        let outer = long(n.pocket("outer", &[15.0], ends.as_slice()));
        let inner = long(n.pocket("p", &[3.0], &[]));
        let went = n.safe(vec![outer.clone(), inner.clone()]);
        assert_eq!(all(&n), [(start, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, start, 17.0, 0.0], "{typed:?}");
        let went = n.safe(vec![inner.clone(), outer.clone()]);
        assert_eq!(all(&n), [(0.0, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, start, 17.0, 0.0], "{typed:?}");
        let went = n.safe(vec![left_out(outer.clone()), inner.clone()]);
        assert_eq!(all(&n), [(0.0, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [0.0, 0.0, 17.0, 0.0], "{typed:?}");

        // The one between cleared after them moves nothing; before them,
        // the innermost starts on it, or on the outermost where that is
        // cut deeper.
        let between = long(n.pocket("between", &[8.0], &[]));
        let went = n.safe(vec![outer.clone(), inner.clone(), between.clone()]);
        assert_eq!(all(&n), [(start, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, f64::max(start, 12.0), 17.0, 0.0], "{typed:?}");
        let went = n.safe(vec![outer, between, inner]);
        assert_eq!(all(&n), [(f64::max(start, 12.0), 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, f64::max(start, 12.0), 17.0, 0.0], "{typed:?}");
    }
    // Cleared as deep as the innermost, or deeper: nothing is left of it.
    let went = n.safe(vec![long(n.pocket("p", &[15.0, 3.0], &[(15.0, None, Some(17.5))]))]);
    assert_eq!(n.nothing("p"), ["Level C (17 mm deep) has nothing left to cut: level A round it is cleared to 17.5 mm."]);
    assert_eq!(went.deep(&at), [17.5, 17.5, 17.5, 0.0]);

    // 12 mm of edges reach 17 from 5, and 11.9 do not; from the surface
    // neither does.
    let refused = |tool: &str, reach: &str, from: &str| {
        vec![format!("The cut goes 17 mm deep, but \"{tool}\" reaches only {reach} mm there: the material beside it stands from {from} mm.")]
    };
    let own = |n: &Nested, tool: &str| with_tools(n.pocket("p", &[15.0, 3.0], &[]), &[tool]);
    let inner = |n: &Nested, tool: &str| with_tools(n.pocket("p", &[3.0], &[]), &[tool]);
    assert_eq!(n.safe(vec![own(&n, "t-twelve")]).deep(&at), [5.0, 5.0, 17.0, 0.0]);
    assert_eq!(n.safe(vec![outer.clone(), inner(&n, "t-twelve")]).deep(&at), [5.0, 5.0, 17.0, 0.0]);
    assert_eq!(n.went(vec![own(&n, "t-eleven")]).step("p").errors, refused("Ø2×11.9", "16.9", "5"));
    assert_eq!(n.went(vec![inner(&n, "t-twelve"), outer.clone()]).step("p").errors, refused("Ø2×12", "12", "0"));
    // The wood is told of so too; over the one left out, as the step finds
    // it.
    let floors = [15.0, 8.0, 3.0];
    assert_eq!(n.wood_by_level(vec![own(&n, "t-long")], "p", &floors), [(0.0, 0.0), (0.0, 0.0), (5.0, 5.0)]);
    assert_eq!(n.wood_by_level(vec![outer, inner(&n, "t-long")], "p", &floors), [(5.0, 0.0), (5.0, 5.0), (5.0, 5.0)]);
}

/// A project of version 18 with a level left out between two that are
/// cleared is cut to the same floors, with no fast move into wood: the
/// innermost was cut from the surface, and is from the outermost's floor.
/// With material left above the floors too, which is typed as it is read.
#[test]
fn an_old_project_with_a_level_left_out_between_is_cut_to_the_same_floors() {
    let (mut n, at) = five_twelve_seventeen();
    let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
    for leave in [0.0, 0.5] {
        let one = with_tools(n.pocket("p", &[15.0, 3.0], &[]), &["t-long"]);
        let outer = with_tools(n.pocket("outer", &[15.0], &[]), &["t-long"]);
        let inner = with_tools(n.pocket("p", &[3.0], &[]), &["t-long"]);
        for (mut steps, at_the_surface) in [(vec![one], false), (vec![outer.clone(), inner.clone()], false), (vec![inner, outer], true)] {
            steps.iter_mut().for_each(|s| s.from_model.as_mut().unwrap().leave = leave);
            n.p.steps = steps;
            let text = crate::project::project_to_file_json(&n.p).replace(&now, "\"formatVersion\": 18");
            let read = crate::project::project_from_file_json(&text).unwrap();
            let went = n.safe(read.steps);
            assert_eq!(went.deep(&at), [5.0 - leave, 5.0 - leave, 17.0 - leave, 0.0]);
            let start = if at_the_surface { 0.0 } else { 5.0 - leave };
            assert_eq!(n.levels("p").last(), Some(&(start, 17.0 - leave, false)));
            // No start is typed for it.
            assert!(n.p.steps.iter().all(|s| s.from_model.as_ref().unwrap().level_cuts.values().flat_map(|l| l.values()).all(|e| e.start.is_none())));
        }
    }
}

/// The levels are called by their letters in what a build says of them,
/// the outline's number nowhere: what is to be gone before, what reaches
/// past the stock or lies outside it, what no bit fits in, and what is
/// typed through or into the part. If this fails, the page says "shape 0"
/// of what its table calls G.
#[test]
fn what_a_build_says_of_a_level_calls_it_by_its_letter() {
    let (mut n, _) = three_deep();
    let outline = n.outline;
    let said = |built: &Built| -> Vec<String> {
        let all: Vec<String> = [&built.before, &built.warnings, &built.notes].into_iter().flatten().cloned().collect();
        assert!(all.iter().all(|s| !s.contains(&format!("hape {outline}"))), "{all:?}");
        all
    };
    let has = |all: &[String], what: &str| assert!(all.iter().any(|s| s == what), "{what}: {all:?}");
    // The material over it, gone by a step above.
    let went = n.safe(vec![n.pocket("outer", &[9.0], &[]), n.pocket("p", &[6.0], &[])]);
    has(&said(went.built("p")), "Run this after the material above 3 mm is gone over level B, where it starts.");
    let went = n.safe(vec![n.pocket("outer", &[6.0], &[]), n.pocket("p", &[9.0, 3.0], &[(9.0, Some(0.0), Some(2.0))])]);
    has(&said(went.built("p")), "Run this after the material above 6 mm is gone over level C, where it starts.");
    // Typed right through, one and two of them.
    let went = n.safe(vec![n.pocket("p", &[], &[(3.0, None, Some(12.2))])]);
    has(&said(went.built("p")), "Level C is cut right through the stock, to the depth typed.");
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(12.1)), (3.0, None, Some(12.2))])]);
    has(&said(went.built("p")), "Levels B and C are cut right through the stock, to the depth typed.");
    // Into the part, as the list says it.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(7.0))])]);
    let warned = &went.step("p").warnings;
    assert!(
        warned.iter().any(|w| w.ends_with("Level B has a depth typed deeper than the part has it: cut as typed. Give it the part's own again to keep to the part.")),
        "{warned:?}"
    );

    // A stock that ends in the outermost: it reaches past the edge, and
    // the two in it lie outside.
    n.p.steps = vec![n.pocket("p", &[], &[])];
    let mut small = n.p.clone();
    small.design.as_mut().unwrap().width = 29.0;
    let all = said(&build_pocket(&small, "p").unwrap());
    has(&all, "Level A reaches past the edge of the stock: what of it lies outside it is not cut.");
    has(&all, "Level B (6 mm deep) lies wholly outside the stock, so it is not cut.");
    has(&all, "Level C (9 mm deep) lies wholly outside the stock, so it is not cut.");
    // Another part over the innermost.
    let mut under = n.p.clone();
    let design = under.design.as_mut().unwrap();
    let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
    other.id = outline + 1000;
    other.outer = vec![[34.0, 34.0], [56.0, 34.0], [56.0, 46.0], [34.0, 46.0]];
    other.holes.clear();
    let feature = other.feature.as_mut().unwrap();
    feature.model = 2;
    feature.areas.clear();
    design.models.push(crate::project::PlacedModel { id: 2, ..design.models[0].clone() });
    design.regions.push(other);
    has(&said(&build_pocket(&under, "p").unwrap()), "Level C (9 mm deep) lies wholly under another part, so it is not cut.");

    // A slot too narrow for the bit.
    let part = part_of_steps([50.0, 40.0], &[([0.0, 0.0, 50.0, 40.0], 12.0), ([5.0, 5.0, 45.0, 25.0], 9.0), ([5.0, 30.0, 45.0, 31.0], 6.0)]);
    let mut n = Nested::of(&part, 12.0);
    n.p.steps = vec![n.pocket("p", &[], &[])];
    let all = said(&build_pocket(&n.p, "p").unwrap());
    assert!(all.iter().any(|s| s.starts_with("No end mill of the step fits in level B (6 mm deep), so it is not cut: the smallest, ")), "{all:?}");
}

/// A contour and a drilling of a hole with its start typed at the floor
/// round it, 5 mm down: they run from there, with nothing in their way
/// where the floor is cleared first, and the list tells of the fast move
/// into the wood where it is not. With no start typed, and only the part's
/// top cleared first, the hole starts on that, which is safe. If this
/// fails, a start typed is not the file's, or wood over it goes unsaid.
#[test]
fn a_contour_and_a_drilling_run_from_the_start_typed_for_them() {
    use crate::model::fixtures::{counterbore, moved};
    let mut n = Nested::of(&moved(&counterbore(true), [20.0, 20.0, 0.0]), 12.0);
    n.p.tools = with_holes_and_edges(Vec::new()).tools;
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let both = n.pocket("both", &[], &[]);
    let top = n.pocket("top", &[10.0], &[]);
    for step in [tied_contour("p", vec![hole], false), tied_drilling("p", vec![hole], "t-drill"), tied_pocket("p", vec![hole], &["t-endmill"])] {
        let typed = |start: f64| {
            let mut step = step.clone();
            step.from_model.as_mut().unwrap().starts = [(hole, start)].into();
            step
        };
        let what = &step.task;
        // The highest the file feeds down from lies right over its start.
        let feeds_from = |went: &Went| ends(went.built("p")).iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
        let cleared = n.safe(vec![both.clone(), typed(5.0)]);
        assert_eq!(n.cut("p", hole).start, 5.0, "{what:?}");
        let lower = feeds_from(&cleared);
        let higher = feeds_from(&n.safe(vec![both.clone(), typed(1.0)]));
        assert!((higher - lower - 4.0).abs() < 1e-6, "{what:?}: {higher} {lower}");
        assert!(n.run(vec![typed(5.0)]).fast_into_wood("p"), "{what:?}");
        assert!(n.run(vec![top.clone(), typed(5.0)]).fast_into_wood("p"), "{what:?}");
        // None typed: on what is cleared of the levels round it.
        n.safe(vec![both.clone(), step.clone()]);
        assert_eq!(n.cut("p", hole).start, 5.0, "{what:?}");
        n.safe(vec![top.clone(), step.clone()]);
        assert_eq!(n.cut("p", hole).start, 2.0, "{what:?}");
        n.safe(vec![n.pocket("top", &[10.0], &[(10.0, None, Some(1.5))]), step.clone()]);
        assert_eq!(n.cut("p", hole).start, 1.5, "{what:?}");
    }
}

/// An end typed short in a step left out of the files leaves nothing
/// standing: what lies in that level starts where the steps that are cut
/// leave it. If this fails, a step left out moves the cuts of the others.
#[test]
fn an_end_typed_short_in_a_step_left_out_moves_no_start() {
    let (mut n, at) = three_deep();
    let short = n.pocket("short", &[9.0], &[(9.0, None, Some(1.0))]);
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = n.pocket("p", &[6.0], &[]);
    let went = n.safe(vec![left_out(short.clone()), outer.clone(), inner.clone()]);
    assert_eq!(n.levels("p"), [(3.0, 6.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    n.safe(vec![short.clone(), outer.clone(), inner.clone()]);
    assert_eq!(n.levels("p"), [(1.0, 6.0, false)]);
    // The step left out itself is shown as it would be cut.
    n.p.steps = vec![left_out(n.pocket("p", &[9.0, 6.0], &[(9.0, None, Some(1.0))]))];
    assert_eq!(n.levels("p"), [(0.0, 1.0, false), (1.0, 6.0, false)]);

    // A file of version 18 whose step left out had left 0.5 mm, for which
    // the others started higher: they are cut as they were, and the start
    // they had is typed for them.
    let mut short = left_out(n.pocket("short", &[9.0], &[]));
    short.from_model.as_mut().unwrap().leave = 0.5;
    n.p.steps = vec![short.clone(), outer, inner];
    let files = |p: &Project| -> Vec<String> {
        let list = crate::timeline::timeline(p).unwrap();
        list.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect()
    };
    assert_eq!(n.levels("p"), [(2.5, 6.0, false)]);
    let before = files(&n.p);
    let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
    let text = crate::project::project_to_file_json(&n.p).replace(&now, "\"formatVersion\": 18");
    n.p = crate::project::project_from_file_json(&text).unwrap();
    assert_eq!(n.p.steps[0].from_model.as_ref().unwrap().leave, 0.0);
    assert_eq!(n.levels("p"), [(2.5, 6.0, false)]);
    assert_eq!(files(&n.p), before);
}

/// A level with its start typed, cleared of only what is left by a bit
/// too short for it from the surface, after the one round it: the start,
/// the wood left and the reach all hold in one list. If this fails, one of
/// the three is measured from where another is not.
#[test]
fn a_typed_start_goes_with_only_what_is_left_and_a_short_bit() {
    let (mut n, at) = Nested::with_short_mills();
    let rest = |start: f64| {
        let mut step = with_tools(n.pocket("p", &[6.0], &[(6.0, Some(start), None)]), &["t-short"]);
        if let Task::Pocket { rest, .. } = &mut step.task {
            *rest = true;
        }
        step
    };
    let (at_the_floor, in_air, below) = (rest(3.0), rest(1.0), rest(4.0));
    let outer = n.pocket("outer", &[9.0], &[]);
    let half = n.pocket("half", &[6.0], &[(6.0, None, Some(4.5))]);
    // Typed below where the wood stands, what is left is cut from its top
    // all the same.
    for step in [&at_the_floor, &in_air, &below] {
        assert_eq!(n.safe(vec![outer.clone(), step.clone()]).deep(&at), [3.0, 6.0, 6.0, 0.0]);
        assert_eq!(n.safe(vec![outer.clone(), half.clone(), step.clone()]).deep(&at), [3.0, 6.0, 6.0, 0.0]);
    }
    // Without the outer, the bit does not reach.
    let went = n.went(vec![left_out(outer), at_the_floor]);
    assert_eq!(went.step("p").errors, ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]);
}

/// Two levels typed right through, one in the other, and all three: each
/// is cut, the outer ones first, with no fast move into what stands. If
/// this fails, two cuts right through are made in the wrong order, or one
/// starts below the stock.
#[test]
fn levels_typed_right_through_one_in_the_other_are_cut_without_a_fast_move_into_wood() {
    let (mut n, at) = three_deep();
    for (typed, through) in [
        (&[(6.0, None, Some(12.2)), (3.0, None, Some(12.5))][..], 1),
        (&[(6.0, None, Some(12.5)), (3.0, None, Some(12.2))], 1),
        (&[(9.0, None, Some(12.2)), (3.0, None, Some(12.5))], 0),
        (&[(9.0, None, Some(12.2)), (6.0, None, Some(12.4)), (3.0, None, Some(12.5))], 0),
        (&[(9.0, None, Some(12.2)), (6.0, None, Some(12.2)), (3.0, None, Some(12.2))], 0),
    ] {
        let went = n.safe(vec![n.pocket("p", &[], typed)]);
        assert!(n.levels("p").iter().all(|l| l.0 < 12.0), "{typed:?}: {:?}", n.levels("p"));
        let deep = went.deep(&at);
        for (k, d) in deep[..3].iter().enumerate() {
            assert!(if k < through { *d == 3.0 } else { d.is_nan() || *d >= 12.0 }, "{typed:?}: {deep:?}");
        }
        assert_eq!(deep[3], 0.0, "{typed:?}");
    }
}

/// The wood before a step, with a step above it left out, and with one
/// that cannot be made: neither takes any. If this fails, the page shows
/// wood as gone that no file takes away.
#[test]
fn steps_left_out_and_steps_that_cannot_be_made_take_no_wood() {
    let (mut n, _) = three_deep();
    let floors = [9.0, 6.0, 3.0];
    let outer = n.pocket("outer", &[9.0], &[]);
    let broken = with_tools(outer.clone(), &[]);
    let inner = n.pocket("p", &[3.0], &[]);
    for steps in [vec![broken.clone(), inner.clone()], vec![left_out(outer.clone()), inner.clone()], vec![left_out(broken.clone()), inner.clone()]] {
        assert_eq!(n.wood_by_level(steps, "p", &floors), [(0.0, 0.0); 3]);
    }
    // Left out, the one that cannot be made is in nobody's way: the
    // reach is measured from the wood as it stands.
    let mut off = left_out(broken);
    off.id = "off".into();
    assert_eq!(n.wood_by_level(vec![off, outer, inner], "p", &floors), [(3.0, 0.0), (3.0, 3.0), (3.0, 3.0)]);
}

/// A plate 130 by 80 and 25 high with 13 pockets one in another, each
/// 1.5 mm deeper, their corners round, in a stock 140 by 90, faced 3 mm
/// down by a 1.5 mm bit before the pocket clears them with two.
fn thirteen_in_a_faced_board() -> Project {
    use crate::model::fixtures::{cap, cap_down};
    let ring = |k: usize| -> Vec<Point> {
        // The plate's own edge first.
        let (inset, r) = (if k == 0 { 0.0 } else { 2.6 * k as f64 - 1.6 }, 4.0);
        let (x0, y0, x1, y1) = (inset, inset, 130.0 - inset, 80.0 - inset);
        [(x1 - r, y0 + r, -90.0), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)]
            .into_iter()
            .flat_map(|(x, y, from): (f64, f64, f64)| {
                (0..=24).map(move |i| {
                    let a = (from + 90.0 * i as f64 / 24.0).to_radians();
                    [x + r * a.cos(), y + r * a.sin()]
                })
            })
            .collect()
    };
    let mut part = cap_down(&ring(0), 0.0);
    for k in 0..13 {
        let (out, within) = (ring(k), ring(k + 1));
        for i in 0..out.len() {
            let j = (i + 1) % out.len();
            part.extend(cap(&[out[i], out[j], within[j], within[i]], 25.0 - 1.5 * k as f64));
        }
    }
    part.extend(cap(&ring(13), 25.0 - 1.5 * 13.0));
    let (mut p, found) = with_features(&part, placing(0.0, [5.0, 5.0]), 25.0);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (140.0, 90.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    assert_eq!(found[(outline - 100) as usize].feature.areas.len(), 14);
    // Shorter than the pocket is deep, and long enough from floor to floor.
    for (id, diameter) in [("t-fine", 1.5), ("t-coarse", 3.0)] {
        p.tools.push(short_mill(id, 12.0, diameter));
    }
    let mut face = tied_pocket("face", Vec::new(), &[]);
    face.from_model = None;
    face.name = "Facing 1".into();
    face.task = Task::Facing {
        start_depth: 0.0,
        above: 0.0,
        above_auto: false,
        depth: 3.0,
        margin: 0.0,
        margin_auto: false,
        stop: crate::project::FacingStop::Edge,
        stop_past: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        tool_id: Some("t-fine".into()),
    };
    let mut pocket = tied_pocket("p", vec![outline], &["t-coarse", "t-fine"]);
    pocket.from_model.as_mut().unwrap().margin = 0.0;
    p.steps = vec![face, pocket];
    p.validate().unwrap();
    p
}

/// How deep the wood stands over each of thirteen levels one in another,
/// as the pocket gets to them. If this fails, or takes minutes, the
/// table's side view waits as long for every end that is typed: what is
/// asked of the stock must not be worked out from outlines cut out of
/// one another again and again.
#[test]
fn the_wood_over_many_levels_one_in_another_is_told_from_floor_to_floor() {
    let p = thirteen_in_a_faced_board();
    let wood = crate::timeline::wood_before(&p, "p", None, &mut Default::default(), &Parts::none()).unwrap();
    let outline = p.steps[1].region_ids[0];
    assert_eq!(wood.shapes[&outline], Wood { over: 3.0, reach_from: 3.0 });
    assert_eq!(wood.after, ["Facing 1"]);
    let areas = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    assert_eq!(areas.len(), 14);
    for area in areas {
        // Levels 1.5 mm apart from the plate's top down, the first two
        // gone with the facing.
        let floor: f64 = area.key.rsplit(',').next().unwrap().parse().unwrap();
        let over = (25.0 - floor - 1.5).max(3.0);
        assert_eq!(wood.levels[&outline][&area.key], Wood { over, reach_from: over }, "{}", area.key);
    }
}

/// How long the page waits for the wood before a step: run in release,
/// `cargo test --release -p inlay-core --lib how_long -- --ignored --nocapture`.
#[test]
#[ignore = "a measure of time"]
fn how_long_the_wood_before_a_step_takes_is_printed() {
    fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
        let at = std::time::Instant::now();
        let out = work();
        println!("{what}: {:.0?}", at.elapsed());
        out
    }
    let mut p = thirteen_in_a_faced_board();
    let mut cache = crate::timeline::Cache::default();
    let mut ask = |what: &str, p: &Project, line: Option<[Point; 2]>| {
        timed(what, || crate::timeline::wood_before(p, "p", line, &mut cache, &Parts::none()).unwrap())
    };
    ask("the wood before it, first", &p, None);
    ask("again", &p, None);
    ask("with a line", &p, Some([[0.0, 45.0], [140.0, 45.0]]));
    p.steps[1].from_model.as_mut().unwrap().margin = 1.0;
    ask("the step changed", &p, None);
    let check = crate::against::Maps::default();
    let list = timed("the list after it", || crate::timeline::timeline_with(&p, &mut cache, Some(&check)).unwrap());
    assert!(list.steps.iter().all(|s| s.errors.is_empty()), "{:?}", list.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
    timed("the list alone", || crate::timeline::timeline_with(&p, &mut Default::default(), Some(&check)).unwrap());
}

/// What stands before a step is worked out once, whoever asks for it and
/// in whatever order: the wood before it, its own file, the list with a
/// check or without one. If this fails, the page cuts the facing above a
/// pocket again for every look at the pocket, or again as it generates.
#[test]
fn what_stands_before_a_step_is_cut_once_whoever_asks_for_it() {
    use crate::timeline::{listed_part, timeline_with, wood_before, Cache};
    let (mut n, _) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    let step = |n: &Nested, start: f64| n.pocket("p", &[6.0], &[(6.0, Some(start), None)]);
    let below = n.pocket("below", &[3.0], &[]);
    n.p.steps = vec![outer, step(&n, 3.0), below];
    let wood = |n: &Nested, cache: &mut Cache, line| wood_before(&n.p, "p", line, cache, &Parts::none()).unwrap();
    let fresh = wood(&n, &mut Cache::default(), None);

    // First the wood: the step above is cut once, and no more for
    // another line, another start or a step after it.
    let mut cache = Cache::default();
    assert_eq!(wood(&n, &mut cache, None), fresh);
    assert_eq!(cache.cuts, 1);
    let builds = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = builds.clone();
    crate::progress::watch(
        move |_| count.set(count.get() + 1),
        || {
            wood(&n, &mut cache, Some([[0.0, 40.0], [100.0, 40.0]]));
            n.p.steps[1] = step(&n, 2.0);
            wood(&n, &mut cache, None);
            n.p.steps[2].suppressed = true;
            wood(&n, &mut cache, None);
            n.p.steps.remove(2);
            wood(&n, &mut cache, None);
        },
    );
    assert_eq!((cache.cuts, builds.get()), (1, 0));
    // Then its file, made on the stock that stands: only itself is cut.
    let part = listed_part(&n.p, "p", &mut cache).unwrap().unwrap();
    assert_eq!(part, listed_part(&n.p, "p", &mut Cache::default()).unwrap().unwrap());
    assert_eq!(cache.cuts, 2);
    // And the list with its check, which cuts nothing, nor once more as
    // the parts' maps come.
    for maps in [&crate::against::Maps::default(), &n.maps] {
        let list = timeline_with(&n.p, &mut cache, Some(maps)).unwrap();
        assert_eq!(cache.cuts, 2);
        assert_eq!(list, timeline_with(&n.p, &mut Cache::default(), Some(maps)).unwrap());
    }
    // The other way round, and no check is given up for the wood.
    assert_eq!(wood(&n, &mut cache, None), wood(&n, &mut Cache::default(), None));
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    assert_eq!((cache.cuts, cache.redone), (2, 0));
    // Generated at once after the wood: the step alone is cut.
    let mut cache = Cache::default();
    wood(&n, &mut cache, None);
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    assert_eq!(cache.cuts, 2);
}

/// Of a list longer than the stock is kept after, the wood before steps
/// far up it: each is a copy of the whole block, and they must not pile
/// up. If this fails, the page runs out of memory as steps are looked at
/// one after another.
#[test]
fn the_stocks_kept_for_the_wood_do_not_pile_up() {
    use crate::timeline::{timeline_with, wood_before, Cache};
    let (mut n, _) = three_deep();
    n.p.steps = (0..40).map(|k| n.pocket(&format!("p-{k}"), &[9.0], &[(9.0, None, Some(0.05 * (k + 1) as f64))])).collect();
    let mut cache = Cache::default();
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    let usual = cache.stocks();
    for k in [3, 9, 4, 30, 1] {
        let id = format!("p-{k}");
        let told = wood_before(&n.p, &id, None, &mut cache, &Parts::none()).unwrap();
        assert_eq!(told, wood_before(&n.p, &id, None, &mut Cache::default(), &Parts::none()).unwrap(), "{id}");
        assert!(cache.stocks() <= usual + 1, "{id}: {}", cache.stocks());
        // Asked again, it is there.
        let cuts = cache.cuts;
        wood_before(&n.p, &id, None, &mut cache, &Parts::none()).unwrap();
        assert_eq!(cache.cuts, cuts, "{id}");
    }
    // Every step above changed over and over.
    for k in 0..6 {
        n.p.steps[0] = n.pocket("p-0", &[9.0], &[(9.0, None, Some(0.01 * (k + 1) as f64))]);
        wood_before(&n.p, "p-39", None, &mut cache, &Parts::none()).unwrap();
        assert!(cache.stocks() <= usual + 1, "{}", cache.stocks());
    }
    assert_eq!(
        timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap(),
        timeline_with(&n.p, &mut Cache::default(), Some(&n.maps)).unwrap()
    );
}

/// One cache through random changes of the steps, their order, what is
/// left out, the tools and the stock, asked between them for the wood,
/// for a file and for the list with and without a check: every answer is
/// the one worked out from nothing. If this fails, the page shows the
/// wood of a list that is no more, or runs a file made for it.
#[test]
fn no_old_answer_is_given_after_any_change() {
    use crate::against::Maps;
    use crate::timeline::{listed_part, timeline_with, wood_before, Cache};
    let mut seed = 20261212u64;
    let mut draw = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let (mut n, _) = Nested::with_short_mills();
    let floors = [9.0, 6.0, 3.0];
    let pocket = |n: &Nested, id: &str, draw: &mut dyn FnMut(usize) -> usize| {
        let k = draw(3);
        let typed = match draw(3) {
            0 => vec![],
            1 => vec![(floors[k], None, Some(floors[2 - k] - 0.5 * draw(3) as f64))],
            _ => vec![(floors[k], Some(3.0 * k as f64), None)],
        };
        let step = if draw(4) == 0 { n.pocket(id, &[], &typed) } else { n.pocket(id, &floors[k..k + 1], &typed) };
        let mut step = with_tools(step, [&["t-endmill"][..], &["t-short"], &["t-endmill", "t-short"]][draw(3)]);
        if let Task::Pocket { rest, .. } = &mut step.task {
            *rest = draw(4) == 0;
        }
        step
    };
    n.p.steps = (0..5).map(|k| pocket(&n, &format!("s{k}"), &mut draw)).collect();
    let mut cache = Cache::default();
    let (mut asked, mut spared) = (0, 0);
    for turn in 0..25 {
        let (at, to) = (draw(5), draw(5));
        match draw(8) {
            0..=2 => n.p.steps[at] = pocket(&n, &n.p.steps[at].id.clone(), &mut draw),
            3 => n.p.steps.swap(at, to),
            4 => n.p.steps[at].suppressed ^= true,
            5 => {
                let tool = n.p.tools.iter_mut().find(|t| t.id == "t-short").unwrap();
                tool.diameter = [2.0, 2.5, 3.0][draw(3)];
                tool.flute_length = Some([4.0, 7.0][draw(2)]);
                tool.shank_diameter = tool.diameter;
            }
            6 => n.p.base.thickness = [12.0, 12.5][draw(2)],
            _ => {}
        }
        if n.p.validate().is_err() {
            continue;
        }
        let p = &n.p;
        for _ in 0..2 {
            let id = format!("s{}", draw(5));
            let what = format!("turn {turn}, {id}");
            let (before, mut fresh) = (cache.cuts, Cache::default());
            match draw(4) {
                0 | 1 => assert_eq!(
                    wood_before(p, &id, None, &mut cache, &Parts::none()),
                    wood_before(p, &id, None, &mut fresh, &Parts::none()),
                    "{what}: the wood"
                ),
                2 => assert_eq!(listed_part(p, &id, &mut cache), listed_part(p, &id, &mut fresh), "{what}: its file"),
                _ => {
                    let maps = [Some(&n.maps), None, Some(&Maps::default())][draw(3)].cloned();
                    // Not each step's own file, which is kept by the
                    // step alone, under the name its place gave it as
                    // it was made: all that is run is in the list's.
                    let of = |cache: &mut Cache| {
                        let mut list = timeline_with(p, cache, maps.as_ref()).unwrap();
                        list.steps.iter_mut().for_each(|step| step.part = None);
                        list
                    };
                    let (list, alone) = (of(&mut cache), of(&mut fresh));
                    // Asked without a check, it may say what an earlier
                    // one with a check found.
                    assert!(list.files == alone.files, "{what}: the files");
                    assert!(maps.is_none() || list == alone, "{what}: the list");
                }
            }
            asked += 1;
            assert!(cache.cuts - before <= fresh.cuts, "{what}");
            spared += fresh.cuts - (cache.cuts - before);
        }
    }
    assert!(asked > 30 && spared > 20, "{asked} {spared}");
}

/// A plain plate with round corners, 51.5 by 96.5 and 25 high, lying 5 mm
/// in from each edge of a stock 61.5 by 106.5 by 28: a step that faces it
/// down to its top, `margin` mm round it, with a 6 mm end mill, and one
/// that cuts it out with the same, right through and 0.4 mm further, with
/// tabs. The mill's cutting edges are 28 mm long.
fn a_plate_faced_and_cut_out(margin: f64) -> Nested {
    use crate::model::fixtures::{cap, cap_down};
    let (w, h, r) = (51.5, 96.5, 8.0);
    let edge: Vec<Point> = [(w - r, r, -90.0), (w - r, h - r, 0.0), (r, h - r, 90.0), (r, r, 180.0)]
        .into_iter()
        .flat_map(|(x, y, from): (f64, f64, f64)| {
            (0..=24).map(move |i| {
                let a = (from + 90.0 * i as f64 / 24.0).to_radians();
                [x + r * a.cos(), y + r * a.sin()]
            })
        })
        .collect();
    let mut part = cap_down(&edge, 0.0);
    part.extend(cap(&edge, 25.0));
    let (mut p, found) = with_features(&part, placing(0.0, [5.0, 5.0]), 28.0);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (61.5, 106.5);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    p.tools.push(Tool {
        id: "t-long".into(),
        flute_length: Some(28.0),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 800.0, 250.0, 2.0, 2.4)],
        ..Tool::new("Ø6×28".to_string(), ToolKind::FlatEnd, 6.0)
    });
    let mut face = tied_pocket("face", vec![outline], &[]);
    face.from_model = None;
    face.name = "Facing 1".into();
    face.task = Task::Facing {
        start_depth: 0.0,
        above: 0.0,
        above_auto: false,
        depth: 3.0,
        margin,
        margin_auto: false,
        stop: crate::project::FacingStop::Edge,
        stop_past: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        tool_id: Some("t-long".into()),
    };
    let mut out = tied_contour("out", vec![outline], true);
    out.name = "Cut out".into();
    if let Task::Contour { tool_id, side, .. } = &mut out.task {
        *tool_id = Some("t-long".into());
        *side = Side::Outside;
    }
    let setup = out.setup.get_or_insert_with(Setup::default);
    (setup.through_cut, setup.tab_spacing, setup.tab_width, setup.tab_thickness) = (0.4, 40.0, 4.0, 1.0);
    (setup.finish_allowance, setup.ramp_angle) = (0.1, 5.0);
    p.steps = vec![face, out];
    p.validate().unwrap();
    Nested { p, found, outline, maps: crate::against::Maps::default() }
}

/// What the simulation finds wrong with step 1 of `p`, cut by the same
/// moves as with `flutes` mm of cutting edges and this shank, on the stock
/// as the steps before leave it, whatever a build would say to it.
fn simulated_with(p: &Project, flutes: f64, shank: f64) -> Vec<String> {
    let mut long = p.clone();
    let tool = long.tools.last_mut().unwrap();
    (tool.flute_length, tool.shank_diameter) = (Some(500.0), tool.diameter);
    let list = crate::timeline::timeline(&long).unwrap();
    let file = list.files.last().unwrap().built.as_ref().unwrap();
    let mut tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    for tool in tools.values_mut().filter(|tool| tool.id == p.tools.last().unwrap().id) {
        (tool.flute_length, tool.shank_diameter) = (Some(flutes), shank);
    }
    let design = p.design.as_ref().unwrap();
    let (width, height) = design.placed_size();
    let cell = crate::against::Grid::of(p).unwrap().cell;
    let sim = sim::simulate(&file.interpreted, &tools, width, height, p.base.thickness + 1.0, cell);
    sim.problems.into_iter().map(|p| p.message).collect()
}

/// The plate cut out with its facing at each margin, against what stands:
/// the facing goes 3 mm past the area with the margin, and the strip the
/// mill runs in 6.1, so that at a margin of 0 to 2 mm waste stands from
/// the surface at the stock's corners, right beside the strip, and at more
/// the part's own side stands highest, from 3 mm. If this fails, a part that
/// was faced cannot be cut out with a mill that reaches, or one is buried
/// past its edges at the corners.
#[test]
fn a_faced_part_is_cut_out_by_a_mill_that_reaches_from_the_facing() {
    for (margin, reaches) in [(0.0, false), (1.0, false), (2.0, false), (2.5, true), (7.0, true)] {
        let mut n = a_plate_faced_and_cut_out(margin);
        let steps = n.p.steps.clone();
        let went = n.went(steps.clone());
        let wood = n.wood(steps.clone(), "out", None).unwrap().shapes[&n.outline];
        assert_eq!(went.step("out").problems, [], "{margin}");
        if reaches {
            assert_eq!(went.step("out").errors, [""; 0], "{margin}");
            assert_eq!(simulated(went.built("out").clone()).problems, [], "{margin}");
            assert_eq!((wood.over, wood.reach_from), (3.0, 3.0), "{margin}");
            assert_eq!(
                went.after("out"),
                ["Run this after \"Facing 1\" is done: it takes away material this file counts on being gone."]
            );
        } else {
            let said = &went.step("out").errors;
            assert_eq!(said.len(), 1, "{margin}");
            let sentence = "The cut goes 28.4 mm deep, but \"Ø6×28\" reaches only 28 mm there: the material beside it stands from 0 mm. It stands so high near X 7.";
            assert!(said[0].starts_with(sentence) && said[0].ends_with(" Y 0 mm, and lower elsewhere."), "{margin}: {said:?}");
            assert_eq!((wood.over, wood.reach_from), (0.0, 0.0), "{margin}");
        }
        // Without tabs the laps short of the wall go right down beside
        // that waste, and the simulation says the same.
        if let Task::Contour { tabs, .. } = &mut n.p.steps[1].task {
            *tabs = false;
        }
        let steps = n.p.steps.clone();
        assert_eq!(n.went(steps).step("out").errors.is_empty(), reaches, "{margin}");
        assert_eq!(simulated_with(&n.p, 28.0, 6.0).is_empty(), reaches, "{margin}");
    }
    // Just long enough from the faced top, and a hair too short.
    let mut n = a_plate_faced_and_cut_out(7.0);
    for (flutes, said) in [
        (25.4, None),
        (25.39, Some("The cut goes 28.4 mm deep, but \"Ø6×28\" reaches only 28.39 mm there: the material beside it stands from 3 mm.")),
    ] {
        n.p.tools.last_mut().unwrap().flute_length = Some(flutes);
        let steps = n.p.steps.clone();
        let went = n.went(steps);
        assert_eq!(went.step("out").errors.first().map(|s| &s[..said.map_or(0, str::len)]), said, "{flutes}");
    }
    // The facing left out, below it or not to be made: from where it
    // left the wood. With a glue-up that could not be done: the stock is
    // not known.
    n.p.tools.last_mut().unwrap().flute_length = Some(28.0);
    let [face, out] = [0, 1].map(|k| n.p.steps[k].clone());
    let mut broken = face.clone();
    if let Task::Facing { tool_id, .. } = &mut broken.task {
        *tool_id = None;
    }
    let measured = "The cut goes 28.4 mm deep, but \"Ø6×28\" reaches only 28 mm there: the material beside it stands from 0 mm.";
    let unknown = "The cut goes 28.4 mm deep, but the cutting edges of \"Ø6×28\" are only 28 mm long.";
    for (steps, said) in [
        (vec![left_out(face.clone()), out.clone()], measured),
        (vec![out.clone(), face.clone()], measured),
        (vec![out.clone()], measured),
        (vec![broken, out.clone()], measured),
        ([vec![face.clone()], not_glued(&face).to_vec(), vec![out.clone()]].concat(), unknown),
    ] {
        assert_eq!(n.went(steps.clone()).step("out").errors, [said]);
        assert_eq!(n.wood(steps, "out", None).unwrap().shapes[&n.outline].reach_from, 0.0);
    }
    // Built by itself, where no stock is known.
    n.p.steps = vec![face, out];
    assert_eq!(build(&n.p, "out", Part::Pocket).unwrap_err(), [unknown]);
}

/// A contour kept through a change of the step above it is made again
/// from the stock that leaves. If this fails, a file made for a facing
/// that is no more is run.
#[test]
fn a_contour_made_on_a_faced_stock_is_made_again_as_the_facing_changes() {
    let mut n = a_plate_faced_and_cut_out(7.0);
    let mut cache = crate::timeline::Cache::default();
    let mut errors = |p: &Project| crate::timeline::timeline_with(p, &mut cache, None).unwrap().steps[1].errors.len();
    let with = |n: &mut Nested, to: f64| {
        if let Task::Facing { margin, .. } = &mut n.p.steps[0].task {
            *margin = to;
        }
    };
    for (margin, refused) in [(7.0, 0), (1.0, 1), (7.0, 0), (0.0, 1)] {
        with(&mut n, margin);
        assert_eq!(errors(&n.p), refused, "{margin}");
        let listed = crate::timeline::listed_part(&n.p, "out", &mut Default::default()).unwrap();
        assert_eq!(listed.is_err(), refused == 1, "{margin}");
    }
    with(&mut n, 7.0);
    n.p.steps[0].suppressed = true;
    assert_eq!(errors(&n.p), 1);
}

/// A board 60 by 50 by 14 with these shapes drawn on it, numbered from 0,
/// and no steps: with a 4 mm end mill whose edges are 40 mm long, `t-long`, and
/// last, one whose edges are 5 mm long, `t-short`.
fn drawn_board(shapes: &[Region]) -> Project {
    let mut p = op_project(Task::Saw { inlay_id: String::new(), leave: 0.0 });
    p.base.thickness = 14.0;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (60.0, 50.0);
    let template = design.regions[0].clone();
    design.regions = shapes
        .iter()
        .enumerate()
        .map(|(id, shape)| DesignRegion { id: id as u32, outer: shape.outer.clone(), holes: shape.holes.clone(), ..template.clone() })
        .collect();
    for (id, flutes) in [("t-long", 40.0), ("t-short", 5.0)] {
        p.tools.push(Tool { diameter: 4.0, name: id.into(), ..short_mill(id, flutes, 4.0) });
    }
    // In few passes: what is asked of it is only where it has been.
    let long = p.tools.iter_mut().find(|t| t.id == "t-long").unwrap();
    (long.cutting[0].stepover, long.cutting[0].stepdown) = (2.5, 10.0);
    let setup = &mut p.steps[0].setup.get_or_insert_with(Setup::default);
    (setup.through_cut, setup.finish_allowance, setup.ramp_angle) = (0.4, 0.0, 5.0);
    p
}

/// A pocket on the shapes `ids` of a [`drawn_board`], with its long end mill.
fn drawn_pocket(p: &Project, id: &str, ids: &[u32], depth: f64) -> Step {
    let task = Task::Pocket {
        depth,
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        clearing_tool_ids: vec!["t-long".into()],
        rest: false,
    };
    Step { id: id.into(), name: id.into(), region_ids: ids.to_vec(), task, ..p.steps[0].clone() }
}

/// A contour on the shapes `ids` of a [`drawn_board`], with its short one:
/// right through where it has no depth.
fn drawn_contour(p: &Project, ids: &[u32], side: Side, depth: Option<f64>, tabs: bool) -> Step {
    let task = Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side,
        depth,
        start_depth: 0.0,
        tabs,
        tool_id: Some("t-short".into()),
    };
    Step { id: "c".into(), name: "c".into(), region_ids: ids.to_vec(), task, ..p.steps[0].clone() }
}

/// What the list says against its last step, the contour, where what the
/// simulation finds against it is the same: nothing where nothing is said,
/// and something where it is refused.
fn said_of_the_contour(p: &mut Project, steps: Vec<Step>) -> Vec<String> {
    p.steps = steps;
    p.validate().unwrap();
    let list = crate::timeline::timeline(p).unwrap();
    let last = list.steps.last().unwrap();
    assert_eq!(last.problems, []);
    let tool = p.tools.last().unwrap();
    let found = simulated_with(p, tool.flute_length.unwrap(), tool.shank_diameter);
    assert_eq!(found.is_empty(), last.errors.is_empty(), "{:?} {found:?}", last.errors);
    last.errors.clone()
}

/// A square 20 mm wide, and round it and in it the areas pocketed before
/// it is cut round: all, what lies within the strip the mill runs in, and
/// what lies round it.
fn square_and_its_sides(side: Side) -> Vec<Region> {
    use crate::geom::fixtures::rect;
    // The middle of the strip, from the square's edge out.
    let middle = match side {
        Side::Outside => 2.0,
        Side::Inside => -2.0,
        Side::On => 0.0,
    };
    let square = Region::new(rect(20.0, 15.0, 40.0, 35.0));
    let all = Region::new(rect(8.0, 3.0, 52.0, 47.0));
    let [within, up_to] = [-1.0, 1.0].map(|d| offset(std::slice::from_ref(&square), middle + d));
    let round = difference(&all, &up_to);
    [vec![square, all], within, round].concat()
}

/// A contour deeper than its bit's edges are long, with the wood gone on
/// both sides of its strip, on one and on none. If this fails, the bit is
/// buried past its edges along the one wall, or a cut it can make is
/// refused.
#[test]
fn a_short_bit_cuts_round_a_shape_only_where_neither_side_of_its_way_stands_too_high() {
    for side in [Side::Outside, Side::Inside, Side::On] {
        let mut p = drawn_board(&square_and_its_sides(side));
        let cut = drawn_contour(&p, &[0], side, Some(12.0), false);
        let pocket = |ids: &[u32]| drawn_pocket(&p, "pocket", ids, 8.0);
        let (all, within, round) = (pocket(&[1]), pocket(&[2]), pocket(&[3]));
        let both = Step { id: "both".into(), ..round.clone() };
        let refused = "The cut goes 12 mm deep, but \"t-short\" reaches only 5 mm there: the material beside it stands from 0 mm.";
        assert_eq!(said_of_the_contour(&mut p, vec![cut.clone()]), [refused]);
        assert_eq!(said_of_the_contour(&mut p, vec![all, cut.clone()]), [""; 0]);
        // The strip's own wood is in nobody's way: it goes lap by lap.
        assert_eq!(said_of_the_contour(&mut p, vec![within.clone(), both, cut.clone()]), [""; 0]);
        for (step, outer_stands) in [(within, true), (round, false)] {
            let said = said_of_the_contour(&mut p, vec![step, cut.clone()]);
            assert!(said[0].starts_with(refused) && said[0].ends_with("mm, and lower elsewhere."), "{side:?}: {said:?}");
            // And which side it is.
            let places: Vec<f64> = said[0].split(" near X ").nth(1).unwrap().split([' ', ',']).filter_map(|s| s.parse().ok()).collect();
            let on = |v: f64, lo: f64, hi: f64| (v - lo).min(hi - v);
            let inward = on(places[0], 20.0, 40.0).min(on(places[1], 15.0, 35.0));
            let middle = match side { Side::Outside => -2.0, Side::Inside => 2.0, Side::On => 0.0 };
            assert_eq!(inward < middle, outer_stands, "{side:?}: {said:?}");
        }
    }
}

/// A rib 2 mm wide, all that is left of the board round a square, cut away
/// by a bit whose edges are 5 mm long, from floors 10 mm down on either side: what
/// of the rib the bit meets at once. If this fails, a lap, the pass along
/// the wall or a tab is taller than the edges, and they rub.
#[test]
fn what_a_contour_meets_at_once_of_its_own_way_counts_for_its_edges() {
    let shapes = square_and_its_sides(Side::On);
    let mut p = drawn_board(&shapes);
    let sides = [drawn_pocket(&p, "within", &[2], 10.0), drawn_pocket(&p, "round", &[3], 10.0)];
    let mut said = |tabs: Option<f64>, stepdown: f64| {
        let mut cut = drawn_contour(&p, &[0], Side::On, None, tabs.is_some());
        cut.setup.as_mut().unwrap().tab_thickness = tabs.unwrap_or(1.0);
        p.tools.last_mut().unwrap().cutting[0].stepdown = stepdown;
        let said = said_of_the_contour(&mut p, vec![sides[0].clone(), sides[1].clone(), cut]);
        said.first().cloned().unwrap_or_default()
    };
    let from = |reach: &str, from: &str| {
        format!("The cut goes 14.4 mm deep, but \"t-short\" reaches only {reach} mm there: the material beside it stands from {from} mm.")
    };
    assert_eq!(said(None, 1.0), "");
    assert_eq!(said(None, 4.8), "");
    // Two laps of 7.2 mm: each is as much too deep, and the first is told.
    assert_eq!(said(None, 8.0), from("5", "0"));
    // Tabs whose tops lie 11 and 7.5 mm down.
    assert_eq!(said(Some(3.0), 1.0), "");
    let tall = said(Some(6.5), 1.0);
    assert!(tall.starts_with(&from("12.5", "7.5")), "{tall}");
}

/// What is left on the wall for a finishing pass stands beside the bit from
/// where the stock does, though all round it is gone: as the laps short of
/// the wall go down past it, and as it is taken. If this fails, that skin
/// rubs along the bit above its edges.
#[test]
fn the_skin_left_for_a_finishing_pass_counts_from_where_it_stands() {
    let circle = |r: f64| -> Vec<Point> {
        (0..180).map(|k| (k as f64 * 2.0).to_radians()).map(|a| [30.0 + r * a.cos(), 25.0 + r * a.sin()]).collect()
    };
    let mut hole = circle(13.0);
    hole.reverse();
    let round = Region::with_holes(crate::geom::fixtures::rect(8.0, 3.0, 52.0, 47.0), vec![hole]);
    let mut p = drawn_board(&[Region::new(circle(10.0)), Region::new(circle(10.05)), round]);
    let before = [drawn_pocket(&p, "within", &[1], 10.0), drawn_pocket(&p, "round", &[2], 10.0)];
    // None left, so little that it goes at once, and more, taken by the
    // row's stepdown.
    for (allowance, reaches) in [(0.0, true), (0.3, false), (0.5, false)] {
        let mut cut = drawn_contour(&p, &[0], Side::Outside, None, false);
        cut.setup.as_mut().unwrap().finish_allowance = allowance;
        let said = said_of_the_contour(&mut p, vec![before[0].clone(), before[1].clone(), cut]);
        assert_eq!(said.is_empty(), reaches, "{allowance}: {said:?}");
        assert!(reaches || said[0].contains("reaches only 5 mm there: the material beside it stands from 0 mm."), "{said:?}");
    }
}

/// A bit with a shank wider than it cuts, beside a wall its shank reaches
/// over and one it does not. If this fails, the shank is run into the
/// wood, or a cut it clears is refused.
#[test]
fn a_contours_wider_shank_must_clear_the_wood_within_its_reach() {
    use crate::geom::fixtures::rect;
    let mut p = drawn_board(&[Region::new(rect(20.0, 15.0, 40.0, 35.0)), Region::new(rect(13.0, 8.0, 47.0, 42.0))]);
    let cut = drawn_contour(&p, &[0], Side::Outside, Some(12.0), false);
    let all = drawn_pocket(&p, "pocket", &[1], 8.0);
    // The mill runs 4 mm out, and the pocket's wall is 3 mm further.
    for (shank, clears) in [(4.0, true), (9.8, true), (10.6, false)] {
        p.tools.last_mut().unwrap().shank_diameter = shank;
        let said = said_of_the_contour(&mut p, vec![all.clone(), cut.clone()]);
        assert_eq!(said.is_empty(), clears, "{shank}: {said:?}");
        assert!(clears || said[0].contains("stands from 0 mm. It stands so high near X"), "{said:?}");
    }
    // Where the shank begins higher, further up than the edges end.
    p.tools.last_mut().unwrap().shoulder_length = Some(12.0);
    assert_eq!(said_of_the_contour(&mut p, vec![all, cut]), [""; 0]);
}

/// Open lines, from a step that pocketed all round them and from one that
/// stopped short of an end. If this fails, the slot a line makes is not
/// measured, or is at its middle alone.
#[test]
fn a_short_bit_runs_along_a_line_only_where_all_of_its_way_is_low_enough() {
    use crate::geom::fixtures::rect;
    for (wall, reaches) in [(51.0, true), (41.0, false)] {
        let mut p = drawn_board(&[Region::new(rect(8.0, 10.0, wall, 40.0))]);
        let line = DesignRegion {
            open: true,
            id: 7,
            outer: vec![[15.0, 25.0], [30.0, 30.0], [40.0, 20.0]],
            holes: Vec::new(),
            ..p.design.as_ref().unwrap().regions[0].clone()
        };
        p.design.as_mut().unwrap().regions.push(line);
        let steps = vec![drawn_pocket(&p, "pocket", &[0], 10.0), drawn_contour(&p, &[7], Side::On, None, false)];
        let said = said_of_the_contour(&mut p, steps);
        assert_eq!(said.is_empty(), reaches, "{said:?}");
        assert!(reaches || said[0].contains("from 0 mm. It stands so high near X 41"), "{said:?}");
    }
}

/// A [`drawn_board`] whose last tool is a 4 mm ball end mill with flutes
/// 5 mm long, `t-ball`, and a contour with it on the shapes `ids`, as deep
/// as `depth`.
fn drawn_ball(shapes: &[Region], ids: &[u32], side: Side, depth: f64) -> (Project, Step) {
    let mut p = drawn_board(shapes);
    let short = p.tools.iter().find(|t| t.id == "t-short").unwrap().clone();
    p.tools.push(Tool { id: "t-ball".into(), name: "t-ball".into(), kind: ToolKind::BallEnd, ..short });
    let mut cut = drawn_contour(&p, ids, side, Some(depth), false);
    if let Task::Contour { tool_id, .. } = &mut cut.task {
        *tool_id = Some("t-ball".into());
    }
    (p, cut)
}

/// A ball's groove deeper than its flutes are long, round a square and
/// along a line, with the wood gone beside it and not: held to the wood
/// that stands beside it lap by lap, as an end mill is. If this fails, a
/// ball is buried past its flutes, or a groove it can cut is refused.
#[test]
fn a_short_ball_cuts_a_groove_only_where_the_wood_beside_it_is_low_enough() {
    for side in [Side::On, Side::Outside, Side::Inside] {
        let (mut p, cut) = drawn_ball(&square_and_its_sides(side), &[0], side, 12.0);
        assert!(stands_on_the_stock(&p, &cut));
        let all = drawn_pocket(&p, "pocket", &[1], 8.0);
        let refused = "The cut goes 12 mm deep, but \"t-ball\" reaches only 5 mm there: the material beside it stands from 0 mm.";
        assert_eq!(said_of_the_contour(&mut p, vec![cut.clone()]), [refused], "{side:?}");
        assert_eq!(said_of_the_contour(&mut p, vec![all.clone(), cut.clone()]), [""; 0], "{side:?}");
        // The file names the step it counts on.
        p.steps = vec![all, cut];
        let list = crate::timeline::timeline(&p).unwrap();
        let before = &list.files.last().unwrap().built.as_ref().unwrap().before;
        assert!(before.iter().any(|b| b.ends_with("Run this after \"pocket\" is done: it takes away material this file counts on being gone.")), "{before:?}");
    }
    use crate::geom::fixtures::rect;
    for (wall, reaches) in [(51.0, true), (41.0, false)] {
        let (mut p, cut) = drawn_ball(&[Region::new(rect(8.0, 10.0, wall, 40.0))], &[7], Side::On, 12.0);
        let line = DesignRegion {
            open: true,
            id: 7,
            outer: vec![[15.0, 25.0], [30.0, 30.0], [40.0, 20.0]],
            holes: Vec::new(),
            ..p.design.as_ref().unwrap().regions[0].clone()
        };
        p.design.as_mut().unwrap().regions.push(line);
        let pocket = drawn_pocket(&p, "pocket", &[0], 10.0);
        let said = said_of_the_contour(&mut p, vec![pocket, cut]);
        assert_eq!(said.is_empty(), reaches, "{said:?}");
        assert!(reaches || said[0].contains("from 0 mm. It stands so high near X 41"), "{said:?}");
    }
    // As shallow as its flutes, it stands on nothing.
    let (p, cut) = drawn_ball(&square_and_its_sides(Side::On), &[0], Side::On, 5.0);
    assert!(!stands_on_the_stock(&p, &cut));
}

/// The two kinds of bit a contour holds to its flutes, each with flutes
/// `flutes` mm long, not known where None: an end mill and a ball end
/// mill 2 mm wide.
fn bits_held_to_their_flutes(flutes: Option<f64>) -> [Tool; 2] {
    let mill = Tool { name: "Ø2 end mill".into(), flute_length: flutes, ..short_mill("t-held", 1.0, 2.0) };
    let ball = Tool { id: "t-held-ball".into(), name: "Ø2 ball".into(), kind: ToolKind::BallEnd, ..mill.clone() };
    [mill, ball]
}

/// A contour with `bit` round a square of a [`drawn_board`], 14 mm thick
/// with a through cut of 0.4 mm: `depth` deep, right through where None,
/// from `start`.
fn drawn_held(bit: &Tool, depth: Option<f64>, start: f64) -> Project {
    let mut p = drawn_board(&[Region::new(crate::geom::fixtures::rect(20.0, 15.0, 40.0, 35.0))]);
    p.tools.push(bit.clone());
    let mut cut = drawn_contour(&p, &[0], Side::Outside, depth, false);
    if let Task::Contour { tool_id, start_depth, .. } = &mut cut.task {
        (*tool_id, *start_depth) = (Some(bit.id.clone()), start);
    }
    p.steps = vec![cut];
    p
}

/// A contour with `bit` tied to the part of [`on_a_part`], on `shapes`,
/// with the depths `depths` typed for them.
fn tied_held(bit: &Tool, shapes: &[u32], depths: &[(u32, f64)]) -> Project {
    let mut p = on_a_part(vec![tied_contour("c", shapes.to_vec(), false)]);
    p.tools.push(bit.clone());
    if let Task::Contour { tool_id, .. } = &mut p.steps[0].task {
        *tool_id = Some(bit.id.clone());
    }
    tie_of(&mut p, "c").depths = depths.iter().copied().collect();
    p
}

/// What is said against the contour "c" of `p`, built in each way a file
/// of it is made: by itself, with no stock known; on a whole stock with
/// nothing cut from it, as one that stands on the stock is built; and as
/// the list makes it.
fn said_in_every_way(p: &Project) -> [Vec<String>; 3] {
    p.validate().unwrap();
    let alone = build(p, "c", Part::Pocket).err().unwrap_or_default();
    let (width, height) = p.design.as_ref().unwrap().placed_size();
    let fresh = crate::sim::HeightMap::new(width, height, 0.25);
    let on_a_fresh_stock = build_on(p, "c", Part::Pocket, None, Some(&fresh)).err().unwrap_or_default();
    let list = crate::timeline::timeline(p).unwrap();
    let listed = list.steps.iter().find(|went| went.step_id == "c").unwrap().errors.clone();
    [alone, on_a_fresh_stock, listed]
}

/// Drawn and tied contours deeper than the flutes of an end mill and a
/// ball end mill: typed, from a start, right through, past
/// the stock's bottom, to a shape's own depth, beside a shape as shallow
/// as the flutes or with nothing to cut. Each stands on the stock, and
/// is refused however its file is made: by itself from the surface, on
/// the stock by the wood beside it. If this fails, a bit is buried past
/// its flutes where the check from the surface is let go for the one
/// against the stock and that one does not run.
#[test]
fn a_contour_deeper_than_its_bits_flutes_is_refused_however_its_file_is_made() {
    let through_refused = ", which does not cut through the stock. Give the cut a depth.";
    let check = |p: &Project, bit: &Tool, deep: f64, through: bool, case: &str| {
        let flutes = bit.flute_length.unwrap();
        assert!(stands_on_the_stock(p, &p.steps[0]), "{} {case}", bit.id);
        let said = said_in_every_way(p);
        if through && bit.kind != ToolKind::FlatEnd {
            for said in &said {
                assert!(said.len() == 1 && said[0].ends_with(through_refused), "{} {case}: {said:?}", bit.id);
            }
            return;
        }
        let (deep, flutes, name) = (num(deep), num(flutes), &bit.name);
        let [alone, fresh, listed] = said;
        assert_eq!(alone, [format!("The cut goes {deep} mm deep, but the cutting edges of \"{name}\" are only {flutes} mm long.")], "{case}");
        let reaches = format!("The cut goes {deep} mm deep, but \"{name}\" reaches only {flutes} mm there: the material beside it stands from 0 mm.");
        assert_eq!(fresh, [reaches.clone()], "{case}");
        assert_eq!(listed, [reaches], "{case}");
    };
    for bit in bits_held_to_their_flutes(Some(5.0)) {
        for (depth, start, deep) in [(Some(8.0), 0.0, 8.0), (Some(8.0), 2.0, 8.0), (Some(5.001), 0.0, 5.001), (None, 0.0, 14.4)] {
            check(&drawn_held(&bit, depth, start), &bit, deep, depth.is_none(), &format!("drawn {depth:?} from {start}"));
        }
    }
    // Shape 11 starts 2 mm down, and goes to 5 by the part; 12 goes
    // right through it; 13 is the part's outline.
    for bit in bits_held_to_their_flutes(Some(2.0)) {
        let cases: [(&[u32], &[(u32, f64)], f64, bool); 7] = [
            (&[11], &[], 5.0, false),
            (&[13], &[(13, 3.0)], 3.0, false),
            (&[12], &[], 8.2, true),
            (&[12], &[(12, 9.0)], 9.0, true),
            (&[13, 11], &[(13, 2.0)], 5.0, false),
            (&[11, 13], &[(11, 2.0), (13, 3.0)], 3.0, false),
            (&[13, 12], &[(13, 2.0)], 8.2, true),
        ];
        for (shapes, depths, deep, through) in cases {
            check(&tied_held(&bit, shapes, depths), &bit, deep, through, &format!("tied {shapes:?} {depths:?}"));
        }
    }
}

/// Drawn and tied contours as deep as the flutes of each of the two
/// kinds, or with nothing deeper than them: nothing stands on the stock,
/// and each is made however its file is. If this fails, a cut a bit can
/// make is refused at its flutes' very length.
#[test]
fn a_contour_as_deep_as_its_bits_flutes_is_made_however_its_file_is_made() {
    for bit in bits_held_to_their_flutes(Some(5.0)) {
        for start in [0.0, 2.0] {
            let p = drawn_held(&bit, Some(5.0), start);
            assert!(!stands_on_the_stock(&p, &p.steps[0]), "{}", bit.id);
            assert_eq!(said_in_every_way(&p), <[Vec<String>; 3]>::default(), "{} from {start}", bit.id);
        }
    }
    for bit in bits_held_to_their_flutes(Some(2.0)) {
        let p = tied_held(&bit, &[13], &[(13, 2.0)]);
        assert!(!stands_on_the_stock(&p, &p.steps[0]), "{}", bit.id);
        assert_eq!(said_in_every_way(&p), <[Vec<String>; 3]>::default(), "{}", bit.id);
    }
}

/// The two kinds with no flute length known: an end mill and a ball end
/// mill are made, saying the depth could not be checked. If this fails,
/// a bit whose flutes are not known is refused, or made without a word.
#[test]
fn a_bit_whose_flutes_are_not_known_is_held_as_far_as_is_known_however_its_file_is_made() {
    for bit in bits_held_to_their_flutes(None) {
        let p = drawn_held(&bit, Some(8.0), 0.0);
        assert!(!stands_on_the_stock(&p, &p.steps[0]));
        assert_eq!(said_in_every_way(&p), <[Vec<String>; 3]>::default(), "{}", bit.id);
        let unknown = format!("The flute length of \"{}\" is unknown, so the depth could not be checked against it.", bit.name);
        assert!(build(&p, "c", Part::Pocket).unwrap().warnings.contains(&unknown), "{}", bit.id);
    }
}

/// The part of [`three_deep`], with each of its pockets a shape of its own
/// beside the outline.
fn pockets_as_shapes() -> Nested {
    let (n, _) = three_deep();
    let at = n.p.design.as_ref().unwrap().models[0].at;
    let (p, found) = with_every_shape(&three_nested_pockets(), placing(0.0, at), 12.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    Nested { p, found, outline, ..n }
}

/// A contour tied to the part round two pockets one in the other, the
/// inner deeper than the bit's edges are long: the strip of the outer, cut
/// first by the same step, is gone as the bit gets to the inner, with the
/// middle pocketed by a step above. If this fails, a step does not count
/// what it cuts itself, or counts it where it does not cut it.
#[test]
fn a_contour_counts_what_its_own_shallower_shapes_have_cut_by_then() {
    let mut n = pockets_as_shapes();
    let [outer, inner] = [9.0, 6.0].map(|floor| found_id(&n.found, FeatureKind::Area, floor));
    n.p.tools.push(Tool { diameter: 8.0, shank_diameter: 8.0, ..short_mill("t-wide-short", 4.0, 8.0) });
    let contour = |shapes: &[u32]| {
        let mut step = tied_contour("c", shapes.to_vec(), false);
        if let Task::Contour { tool_id, .. } = &mut step.task {
            *tool_id = Some("t-wide-short".into());
        }
        step
    };
    // The inner lies 5 mm in from the outer. The middle, past 8 mm in
    // from the outer, is pocketed as deep as the outer.
    let mut middle = n.pocket("middle", &[], &[]);
    middle.from_model = None;
    middle.name = "middle".into();
    middle.task = Task::Pocket {
        depth: 3.0,
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    };
    let design = n.p.design.as_mut().unwrap();
    let template = design.regions[0].clone();
    design.regions.push(DesignRegion {
        id: 900,
        outer: crate::geom::fixtures::rect(31.0, 31.0, 59.0, 49.0),
        holes: Vec::new(),
        feature: None,
        ..template
    });
    middle.region_ids = vec![900];
    let both = n.safe(vec![middle.clone(), contour(&[outer, inner])]);
    assert_eq!(both.after("c"), ["Run this after \"middle\" is done: it takes away material this file counts on being gone."]);
    let wood = n.wood(vec![middle.clone(), contour(&[outer, inner])], "c", None).unwrap();
    assert_eq!([outer, inner].map(|id| wood.shapes[&id].reach_from), [0.0, 3.0]);
    // Without the outer in the step, or without the middle gone.
    for steps in [vec![middle, contour(&[inner])], vec![contour(&[outer, inner])]] {
        let went = n.went(steps.clone());
        let said = &went.step("c").errors;
        assert!(said[0].starts_with("The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."), "{said:?}");
        assert_eq!(n.wood(steps, "c", None).unwrap().shapes[&inner].reach_from, 0.0);
    }
}

/// A start typed for a contour tied to the part, with a bit that reaches
/// from there and one that does not. If this fails, the file does not say
/// which step takes away the wood it starts below, or a typed start is
/// taken for wood that is gone.
#[test]
fn a_typed_start_of_a_contour_names_the_step_it_counts_on_and_takes_no_wood_away() {
    let mut n = pockets_as_shapes();
    n.p.tools.push(short_mill("t-short", 4.0, 2.0));
    let inner = found_id(&n.found, FeatureKind::Area, 6.0);
    let outer = tied_pocket("outer", vec![found_id(&n.found, FeatureKind::Area, 9.0)], &["t-endmill"]);
    for tool in ["t-endmill", "t-short"] {
        let mut cut = tied_contour("c", vec![inner], false);
        if let Task::Contour { tool_id, .. } = &mut cut.task {
            *tool_id = Some(tool.into());
        }
        cut.from_model.as_mut().unwrap().starts = [(inner, 3.0)].into();
        assert!(stands_on_the_stock(&n.p, &cut));
        let went = n.safe(vec![outer.clone(), cut.clone()]);
        assert_eq!(went.after("c"), ["Run this after \"outer\" is done: it takes away material this file counts on being gone."], "{tool}");
        // With nothing gone above it, the long one goes fast into wood,
        // as the list says, and the short one does not reach.
        let went = n.went(vec![cut]);
        let said = &went.step("c").errors;
        assert_eq!(said.is_empty(), tool == "t-endmill", "{said:?}");
        assert!(said.is_empty() || said[0].ends_with("reaches only 4 mm there: the material beside it stands from 0 mm."), "{said:?}");
    }
}

/// The moves of a contour are those it has with long edges, whatever the
/// stock it is measured on, and one whose edges are long enough hangs on
/// no step above it. If this fails, how a contour is cut comes to hang on
/// how far its bit reaches.
#[test]
fn a_short_bits_contour_is_cut_by_the_moves_of_a_long_one() {
    let mut p = drawn_board(&square_and_its_sides(Side::Outside));
    let cut = drawn_contour(&p, &[0], Side::Outside, None, true);
    p.steps = vec![drawn_pocket(&p, "pocket", &[1], 11.0), cut.clone()];
    let part = |p: &Project| {
        let list = crate::timeline::timeline(p).unwrap();
        (**list.steps[1].part.as_ref().unwrap()).clone().unwrap()
    };
    let short = part(&p);
    assert!(stands_on_the_stock(&p, &cut));
    p.tools.last_mut().unwrap().flute_length = Some(40.0);
    let long = part(&p);
    assert!(!stands_on_the_stock(&p, &cut));
    assert_eq!(short.program.moves, long.program.moves);
    assert_eq!(long, build(&p, "c", Part::Pocket).unwrap());
    assert!(long.before.iter().all(|said| !said.contains("counts on being gone")));
}

/// Contours of random shapes, on stocks pocketed at random before them,
/// with short edges and wide shanks: none that is made gives a fault of its
/// edges or its shank as it is simulated, and every one that is refused is
/// made with edges longer by what it lacks. If this fails, how far a bit
/// reaches beside a contour is measured otherwise than it is cut.
#[test]
fn every_contour_a_short_bit_is_let_make_simulates_clean_and_one_refused_lacks_what_is_said() {
    use crate::geom::fixtures::{rect, rect_cw};
    let mut seed = 20261213u64;
    let mut draw = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let (mut made, mut refused) = (0, 0);
    for turn in 0..40 {
        let r = |draw: &mut dyn FnMut(usize) -> usize, least: usize, wide: usize| -> [f64; 4] {
            let (w, h) = ((least + draw(wide)) as f64, (least + draw(wide)) as f64);
            let (x, y) = (4.0 + draw(40) as f64, 4.0 + draw(30) as f64);
            [x, y, (x + w).min(57.0), (y + h).min(47.0)]
        };
        let [a, b, c, d] = r(&mut draw, 14, 16);
        let circle: Vec<Point> = (0..72)
            .map(|k| (k as f64 * 5.0).to_radians())
            .map(|t| [30.0 + 9.0 * t.cos(), 25.0 + 9.0 * t.sin()])
            .collect();
        let cut = match draw(3) {
            0 => Region::new(circle),
            1 => Region::with_holes(rect(20.0, 15.0, 42.0, 35.0), vec![rect_cw(26.0, 20.0, 36.0, 30.0)]),
            _ => Region::new(rect(a, b, c, d)),
        };
        // Round all of it, and more of the board.
        let near = |shape: &Region, by: f64| {
            let mut out = offset(std::slice::from_ref(shape), by).remove(0);
            out.holes.clear();
            out
        };
        let grown = [near(&cut, 5.0), near(&cut, 9.0), near(&cut, -2.0)];
        let [e, f, g, h] = r(&mut draw, 10, 40);
        let mut p = drawn_board(&[vec![cut], grown.to_vec(), vec![Region::new(rect(e, f, g, h))]].concat());
        let mut line = p.design.as_ref().unwrap().regions[0].clone();
        (line.open, line.id, line.outer, line.holes) =
            (true, 7, vec![[a, b], [a + 12.0, b + 3.0], [a + 10.0, b + 14.0]], Vec::new());
        p.design.as_mut().unwrap().regions.push(line);
        let side = [Side::Outside, Side::Inside, Side::On][draw(3)];
        let depth = [None, Some(12.0), Some(9.5)][draw(3)];
        let mut contour = drawn_contour(&p, [&[7][..], &[0, 7], &[0], &[0], &[0], &[0], &[0]][draw(7)], side, depth, draw(2) == 0);
        let setup = contour.setup.as_mut().unwrap();
        setup.finish_allowance = [0.0, 0.1, 0.3, 0.6][draw(4)];
        setup.ramp_angle = [0.0, 3.0, 20.0][draw(3)];
        setup.tab_thickness = [1.0, 3.0, 7.0][draw(3)];
        let mut steps: Vec<Step> = (0..1 + draw(3))
            .map(|k| {
                let on = [1, 2, 2, 3, 4][draw(5)];
                drawn_pocket(&p, &format!("p{k}"), &[on], [2.0, 5.0, 8.5, 10.0][draw(4)])
            })
            .collect();
        steps.push(contour);
        let tool = p.tools.last_mut().unwrap();
        tool.flute_length = Some([3.0, 5.0, 7.5, 9.0][draw(4)]);
        tool.shank_diameter = [4.0, 4.0, 6.0, 12.0][draw(4)];
        tool.cutting[0].stepdown = [0.7, 1.5, 4.0, 9.0][draw(4)];
        p.steps = steps;
        p.validate().unwrap();
        for again in [false, true] {
            let list = crate::timeline::timeline(&p).unwrap();
            let last = list.steps.last().unwrap();
            let Some(why) = last.errors.first() else {
                assert_eq!(last.problems, [], "turn {turn}");
                // Nor run by itself, where what it counts on is gone.
                let own = simulated((**last.part.as_ref().unwrap()).clone().unwrap());
                assert_eq!(own.problems, [], "turn {turn}");
                made += usize::from(!again);
                break;
            };
            assert!(!again, "turn {turn}: {why}");
            let Some((goes, rest)) = why.strip_prefix("The cut goes ").and_then(|s| s.split_once(" mm deep, but \"t-short\" reaches only ")) else {
                // Too wide for the shape.
                break;
            };
            let reach: f64 = rest.split(' ').next().unwrap().parse().unwrap();
            let lacks = goes.parse::<f64>().unwrap() - reach;
            assert!(lacks > 0.0, "turn {turn}: {why}");
            let tool = p.tools.last_mut().unwrap();
            tool.flute_length = tool.flute_length.map(|flutes| flutes + lacks + 0.001);
            refused += 1;
        }
    }
    assert!(made > 10 && refused > 10, "{made} {refused}");
}

/// Thirty pegs side by side in one contour, on a floor pocketed round all
/// of them and round some. If this fails, the waste between two of them is
/// counted though the bit has cut it, the file run by itself counts on too
/// little, or the many shapes take minutes.
#[test]
fn a_contour_round_many_shapes_side_by_side_is_measured_at_each() {
    let peg = |k: usize| -> Region {
        let at = [10.0 + 8.0 * (k % 6) as f64, 9.0 + 8.0 * (k / 6) as f64];
        Region::new((0..48).map(|k| (k as f64 * 7.5).to_radians()).map(|a| [at[0] + 1.5 * a.cos(), at[1] + 1.5 * a.sin()]).collect())
    };
    let mut shapes: Vec<Region> = (0..30).map(peg).collect();
    shapes.extend([60.0, 33.0].map(|wide| Region::new(crate::geom::fixtures::rect(-1.0, -1.0, wide + 1.0, 51.0))));
    let mut p = drawn_board(&shapes);
    p.tools.last_mut().unwrap().cutting[0].stepdown = 4.0;
    let cut = drawn_contour(&p, &(0..30).collect::<Vec<_>>(), Side::Outside, Some(12.0), false);
    for (on, reaches) in [(30, true), (31, false)] {
        let steps = vec![drawn_pocket(&p, "pocket", &[on], 8.0), cut.clone()];
        let said = said_of_the_contour(&mut p, steps);
        assert_eq!(said.is_empty(), reaches, "{said:?}");
        if reaches {
            let built = crate::timeline::listed_part(&p, "c", &mut Default::default()).unwrap().unwrap();
            assert_eq!(simulated(built).problems, []);
        } else {
            let x = said[0].split(" near X ").nth(1).and_then(|s| s.split(' ').next()).and_then(|x| x.parse::<f64>().ok());
            assert!(x.is_some_and(|x| x > 34.0), "{said:?}");
        }
    }
}

fn area_feature(p: &Project, id: u32) -> &crate::project::Feature {
    p.design.as_ref().unwrap().regions.iter().find(|r| r.id == id).unwrap().feature.as_ref().unwrap()
}

/// A pocket on a part's outline with no level picked is made as it was
/// before levels could be picked, byte for byte, with no margin and
/// with one, of a file read as version 8 or 9 too. The hashes are of what
/// the app made then, at version 9. If this fails, a project made before
/// levels could be picked is cut otherwise.
#[test]
fn an_outline_pocket_with_no_level_picked_is_made_as_it_was() {
    let kept = [
        ("counterbore", "9d48e399625e01bf5a88eb625625621401b9675ebe60a62f779c1600bbe68f5c", "1e6f9e1a2cf82f58a8f0798d2bc8283c7ebaf2c08010aeaafbce44505f6e0c31"),
        ("three nested", "49d7ae5d0a805896c799d162759f22d43281d2c65c806c53c63c9c30934f3513", "9a818de9405b8218f6d97cbfdde1ea9ddccea0b2b786d7a73c5ceaa882c240e4"),
        ("stepped", "1cbfda4acd1c538003a693948e6d7eb14fa882a5063c555ecdde932f2017759b", "1cbfda4acd1c538003a693948e6d7eb14fa882a5063c555ecdde932f2017759b"),
        ("rebate", "b9e838e3c0753632ced8b94c85d55fc8c67fd46d082e438e9a54e396574a6966", "e415ad59777181e4000812be4595209e7504bfaa2df02601bf44abbd95f7372a"),
        ("ell", "49dd146b9d0518978f786270cf1a744ab9ac4675f0653ab5165be7cb4ac9232e", "297ca0b735026fa90cdf8f6211e1e4b32a795f14f9cf3b0e5c11269b0e8c62ed"),
    ];
    let mut made = Vec::new();
    for (name, part, thickness) in parts_to_pocket().into_iter().filter(|(name, ..)| !name.starts_with("real")) {
        let (mut p, found) = with_features(&part, placing(0.0, [15.0, 40.0]), thickness);
        let design = p.design.as_mut().unwrap();
        design.width = 120.0;
        design.height = 120.0;
        let outlines: Vec<u32> = (0..found.len())
            .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
            .map(|i| 100 + i as u32)
            .collect();
        p.steps = vec![tied_pocket("p", outlines, &["t-six", "t-endmill"])];
        // As a version 8 or 9 file has it, its areas without keys, and as
        // the file of this version has it, each read: what is read of a
        // file is cut, and its numbers may differ in their last bits from
        // those worked out.
        let text = crate::project::project_to_file_json(&p);
        let mut p = crate::project::project_from_file_json(&text).unwrap();
        assert!(text.contains("\"key\": \"area@"), "{name}");
        let mut olds: Vec<Project> = [8, 9]
            .into_iter()
            .map(|version| {
                let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
                old["formatVersion"] = version.into();
                for r in old["project"]["design"]["regions"].as_array_mut().unwrap() {
                    let areas = r.get_mut("feature").and_then(|f| f.get_mut("areas")).and_then(|a| a.as_array_mut());
                    for a in areas.into_iter().flatten() {
                        assert!(a.as_object_mut().unwrap().remove("key").is_some(), "{name}");
                    }
                }
                crate::project::project_from_file_json(&old.to_string()).unwrap()
            })
            .collect();
        let mut hashes = Vec::new();
        for margin in [0.0, 6.0] {
            tie_of(&mut p, "p").margin = margin;
            let text = golden_text(&preview(&p, "p", Part::Pocket));
            for old in &mut olds {
                tie_of(old, "p").margin = margin;
                assert_eq!(golden_text(&preview(old, "p", Part::Pocket)), text, "{name} {margin}");
            }
            hashes.push(sha256_hex(text.as_bytes()));
        }
        made.push((name, hashes));
    }
    let made: Vec<String> = made.iter().map(|(name, h)| format!("{name} {} {}", h[0], h[1])).collect();
    let kept: Vec<String> = kept.iter().map(|(name, a, b)| format!("{name} {a} {b}")).collect();
    assert_eq!(made, kept);
}

/// The areas of a pocket on the outline lie on the stock as the
/// outline does, of a drawing mirrored too. If this fails, a mirrored
/// drawing's part is pocketed where it is not.
#[test]
fn an_outline_pockets_areas_are_placed_as_its_outline_is() {
    let (mut p, found) = with_features(&stepped_pocket(), placing(0.0, [20.0, 20.0]), 10.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    for mirror in [false, true] {
        p.design.as_mut().unwrap().mirror = mirror;
        let own = Region::new(area_of(&p, outline).outer.clone());
        let feature = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.clone().unwrap();
        let areas = crate::heights::outline_areas(&p, &p.steps[0], outline, &feature, 0.0).unwrap();
        assert_eq!(areas.len(), 2, "{mirror}");
        for area in &areas {
            let inside = total_area(&intersection(&area.region, &[own.clone()]));
            assert!((inside - area.region.area()).abs() < 1e-6, "{mirror}: {inside} of {}", area.region.area());
        }
    }
}

/// A plate 40 by 30 by 10 whose pocket steps down: from its top to 6
/// over 10 to 30 by 8 to 22, and on to 3 over its left half, which
/// shares three walls with it. Of caps alone, which is all the areas of
/// upright walls need.
fn stepped_pocket() -> Vec<crate::model::Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let mut part = Vec::new();
    for [x0, y0, x1, y1] in [
        [0.0, 0.0, 40.0, 8.0],
        [0.0, 22.0, 40.0, 30.0],
        [0.0, 8.0, 10.0, 22.0],
        [30.0, 8.0, 40.0, 22.0],
    ] {
        part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
    }
    part.extend(cap(&rect(20.0, 8.0, 30.0, 22.0), 6.0));
    part.extend(cap(&rect(10.0, 8.0, 20.0, 22.0), 3.0));
    part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
    part
}

/// A stepped pocket whose deeper half shares walls with the shallower,
/// from `features()`, built and simulated. If this fails, the deeper
/// half's tool goes down through material the shallower left on their
/// shared walls, or below a floor.
#[test]
fn a_stepped_pocket_from_features_is_cut_safely() {
    let (mut p, found) = with_features(&stepped_pocket(), placing(0.0, [20.0, 20.0]), 10.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let (every, all_found) = with_every_shape(&stepped_pocket(), placing(0.0, [20.0, 20.0]), 10.0);
    let upper = area_of(&every, found_id(&all_found, FeatureKind::Area, 6.0));
    let lower = found_id(&all_found, FeatureKind::Area, 3.0);
    assert_eq!(all_found[(lower - 100) as usize].feature.top, Some(6.0));
    let lower = area_of(&every, lower);
    p.steps = vec![tied_pocket("p", vec![outline], &["t-six", "t-endmill"])];
    for pattern in [Pattern::Offset, Pattern::Raster] {
        if let Task::Pocket { pattern: p_, .. } = &mut p.steps[0].task {
            *p_ = pattern;
        }
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{pattern:?}");
        no_deeper_than(&preview, &[(upper.clone(), 4.0), (lower.clone(), 7.0)], 0.3);
        // The part lies from (20, 20): the upper half of the pocket from
        // x = 40, the lower one from 30.
        assert!((sampled(&preview, [45.0, 35.0]) + 4.0).abs() < 1e-4, "{pattern:?}");
        assert!((sampled(&preview, [35.0, 35.0]) + 7.0).abs() < 1e-4, "{pattern:?}");
        assert_eq!(tool_changes(&preview.built), [1, 2], "{pattern:?}");
    }
}

/// The raster pattern over several levels, each tool loaded once. If
/// this fails, side-to-side passes cut below a floor or into material.
#[test]
fn the_raster_pattern_clears_several_levels() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
    tie_of(&mut p, "p").margin = 0.0;
    if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
        *pattern = Pattern::Raster;
    }
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(tool_changes(&preview.built), [1, 2]);
    let floors = [
        (Region::new(area_of(&p, 13).outer.clone()), 2.0),
        (area_of(&p, 11), 5.0),
        (area_of(&p, 12), f64::INFINITY),
    ];
    assert!(no_deeper_than(&preview, &floors, 0.3) > 1000);
    assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
}

/// End mills listed small before large over several levels: the
/// larger finds nothing left and is not loaded, and the smallest, the
/// one in the spindle, finishes every level without another change. If
/// this fails, a tool is loaded for nothing, or changed again.
#[test]
fn end_mills_listed_small_before_large_load_the_small_one_alone() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-endmill", "t-six"])]);
    tie_of(&mut p, "p").margin = 0.0;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(tool_changes(&preview.built), [1]);
    assert!(preview.built.warnings.iter().any(|w| w.starts_with("\"Ø6 end mill\" finds nothing left to cut in the pocket")));
}

/// Inside containment on a part turned 37 degrees and on one whose
/// outline is concave: nothing outside the part is cut. If this fails,
/// a tool kept off a clamp beside a turned or an L-shaped part runs
/// past its edge.
#[test]
fn inside_containment_keeps_the_tool_in_a_turned_or_concave_part() {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down, rebate};
    // An L of a plate, its top at 10, with a rebate at 6 at the end of
    // its foot, open on three sides.
    let mut ell = Vec::new();
    for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 10.0], [0.0, 10.0, 10.0, 30.0]] {
        ell.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        ell.extend(cap_down(&rect(x0, y0, x1, y1), 0.0));
    }
    ell.extend(cap(&rect(30.0, 0.0, 40.0, 10.0), 6.0));
    ell.extend(cap_down(&rect(30.0, 0.0, 40.0, 10.0), 0.0));
    for (part, turn) in [(rebate(), 37.0), (ell.clone(), 0.0), (ell, 37.0)] {
        let (mut p, found) = with_features(&part, placing(turn, [20.0, 20.0]), 10.0);
        let id = found_id(&found, FeatureKind::Outline, 0.0);
        assert!(found[(id - 100) as usize].feature.areas.iter().any(|a| a.open && a.floor == 6.0));
        let outline = Region::new(area_of(&p, id).outer.clone());
        p.steps = vec![tied_pocket("p", vec![id], &["t-endmill"])];
        tie_of(&mut p, "p").margin = 0.0;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{turn}");
        assert!(no_deeper_than(&preview, &[(outline, 4.0)], 0.3) > 1000, "{turn}");
        // Let past the edges, the cut runs out beyond the part.
        tie_of(&mut p, "p").margin = crate::project::FromModel::MARGIN;
        let past = build(&p, "p", Part::Pocket).unwrap();
        let part_box = Region::new(area_of(&p, found_id(&found, FeatureKind::Outline, 0.0)).outer.clone());
        assert!(cuts(&past).iter().any(|q| !part_box.contains([q[0], q[1]])), "{turn}");
    }
}

/// A V-bit in a contour tied to the model: down from the shape's top
/// to its floor, inside it. If this fails, a V-bit goes below a floor
/// or starts in material unsaid.
#[test]
fn a_v_bit_in_a_tied_contour_cuts_from_the_shapes_top_to_its_floor() {
    let mut p = on_a_part(vec![tied_contour("c", vec![11], false)]);
    p.tools[1].cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
    if let Task::Contour { tool_id, .. } = &mut p.steps[0].task {
        *tool_id = Some("t-vbit".into());
    }
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let ends = ends(&preview.built);
    let deepest = ends.iter().map(|q| q[2]).fold(0.0, f64::min);
    assert!((deepest + 5.0).abs() < 1e-6, "{deepest}");
    assert!(ends.iter().all(|q| q[2] <= -2.0 + 1e-6));
    let area = area_of(&p, 11);
    assert!(ends.iter().all(|q| area.contains([q[0], q[1]])));
    assert!(preview.built.before.iter().any(|b| b.starts_with("Make sure the material above the start is gone")));
}

/// What is left above the floors larger than where a shape starts: it
/// starts at the surface, and the shapes round it have nothing to cut.
/// If this fails, a shape starts above the stock, or is cut in material
/// that was to be left.
#[test]
fn what_is_left_more_than_a_shape_starts_below_starts_it_at_the_surface() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
    tie_of(&mut p, "p").leave = 6.0;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    assert!(built.warnings.iter().any(|w| w.starts_with("Leaving 6 mm above the floor leaves nothing of shape 11")));
    let ends = ends(built);
    let highest = ends.iter().map(|q| q[2]).fold(f64::MIN, f64::max);
    assert!(highest <= 0.0 + 1e-9 && highest > -1.0, "{highest}");
    let hole = offset(&[area_of(&p, 12)], 0.01);
    assert!(ends.iter().all(|q| hole[0].contains([q[0], q[1]])));
    assert!(sampled(&preview, [15.0, 12.0]) <= -8.0);
}

/// Shapes of two parts at the same heights are one band, cut together.
/// If this fails, the tool is changed between them, or one is cut to
/// the other's heights.
#[test]
fn shapes_of_two_parts_at_the_same_heights_are_one_band() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![11, 30], &["t-endmill"])]);
    let mut other = region_mut(&mut p, 11).clone();
    other.id = 30;
    other.layer = 2;
    other.outer = square_ring(55.0, 10.0, 65.0, 18.0);
    let f = other.feature.as_mut().unwrap();
    f.model = 2;
    f.key = "area@other".into();
    p.design.as_mut().unwrap().regions.push(other);
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    assert_eq!(tool_changes(&preview.built), [1]);
    assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
    assert!((sampled(&preview, [60.0, 14.0]) + 5.0).abs() < 1e-4);
    assert_eq!(
        preview.built.before[0],
        "Run this after the material above 2 mm is gone over shapes 11 and 30, where they start."
    );
    no_deeper_than(&preview, &[(area_of(&p, 11), 5.0), (area_of(&p, 30), 5.0)], 0.3);
}

/// A contour tied to the model on an open area: inside it, kept to the
/// stock and off the other part. If this fails, the tool runs off the
/// stock or into the part beside.
#[test]
fn a_tied_contour_on_an_open_area_keeps_to_the_stock_and_off_the_other_part() {
    let p = on_a_part(vec![tied_contour("c", vec![10], false)]);
    let preview = preview(&p, "c", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let other = area_of(&p, 20);
    let r = 3.175 / 2.0;
    for q in ends(&preview.built) {
        assert!(q[0] >= r - 1e-3 && q[1] >= r - 1e-3, "{q:?}");
        assert!(!other.contains([q[0], q[1]]), "{q:?}");
        assert!(q[2] >= -2.0 - 1e-6);
    }
    assert!(!preview.built.warnings.iter().any(|w| w.contains("outside the stock")));
}

/// Point 11: of three end mills, the smallest is the one whose radius
/// is held against the run past the open edges; and a part whose size
/// is the reader's box, not quite its triangles', is said of in the
/// other words. If this fails, the warning names a tool that does not
/// take the corners, or says "at the part's top" of what is not.
#[test]
fn the_smallest_of_three_end_mills_is_held_to_the_open_edges() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![10], &["t-twelve", "t-six", "t-endmill"])]);
    p.tools.push(twelve());
    region_mut(&mut p, 10).feature.as_mut().unwrap().open = Some(1.0);
    let built = build(&p, "p", Part::Pocket).unwrap();
    let said: Vec<&String> = built.warnings.iter().filter(|w| w.contains("open edges")).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("The radius of \"Ø3.175×22 1F Downcut\" is 1.58"), "{said:?}");
    assert!(said[0].contains("mm, and shape 10 runs only 1 mm past"), "{said:?}");
    // A part's height a hair off its shapes' top.
    let mut p = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
    p.design.as_mut().unwrap().models[0].size[2] = 6.001;
    assert_eq!(
        build(&p, "p", Part::Pocket).unwrap().before,
        ["Run this after the material above 2 mm is gone over shape 11, where it starts."]
    );
}

/// A step tied to the model that is cut goes into a file for the stock
/// with others. If this fails, the files of the stock refuse what the
/// step's own file makes.
#[test]
fn a_tied_pocket_goes_into_one_file_with_others() {
    let mut p = on_a_part(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11, 12], &["t-endmill"]),
    ]);
    tie_of(&mut p, "top").margin = 0.0;
    let ids = vec!["top".to_string(), "bore".to_string()];
    let joined = preview_combined(&p, &ids).unwrap();
    assert_eq!(joined.problems, []);
    assert!(joined.built.stats.lines > 0);
}

#[test]
fn an_inlay_holding_a_models_shape_is_not_built() {
    let mut p = crate::project::tests::sample_with_model_shapes();
    p.steps[0].region_ids.push(11);
    for part in [Part::Pocket, Part::Plug] {
        let said = build(&p, "j1", part).unwrap_err();
        assert_eq!(
            said,
            ["Shape 11 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock."]
        );
    }
    // An operation that is not tied, on a part that does not fit.
    let mut p = crate::project::tests::sample_with_model_shapes();
    p.base.thickness = 5.0;
    p.steps[2].from_model = None;
    let said = build(&p, "m-pocket", Part::Pocket).unwrap_err();
    assert!(
        said[0].ends_with("So shapes 10, 11 and 12 are not cut."),
        "{said:?}"
    );
}

#[test]
fn a_drawn_step_beside_a_models_shapes_is_built_as_before() {
    let mut with = crate::project::tests::sample_with_model_shapes();
    // A pocket on a drawn shape, beside the inlays.
    let mut drawn = with.steps[2].clone();
    drawn.id = "d-pocket".into();
    drawn.from_model = None;
    drawn.region_ids = vec![0];
    with.steps.push(drawn);
    let mut without = with.clone();
    let design = without.design.as_mut().unwrap();
    design.regions.retain(|r| r.feature.is_none());
    design.layers.clear();
    design.models.clear();
    without.steps.retain(|s| s.from_model.is_none());
    let files = |p: &Project, id: &str, part: Part| {
        build(p, id, part).map(|b| (b.gcode, b.warnings, b.notes, b.before))
    };
    assert!(files(&with, "d-pocket", Part::Pocket).is_ok());
    for (id, part) in [
        ("d-pocket", Part::Pocket),
        ("j1", Part::Pocket),
        ("j1", Part::Plug),
        ("j2", Part::Pocket),
        ("j2", Part::Plug),
    ] {
        assert_eq!(files(&with, id, part), files(&without, id, part), "{id}");
    }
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
fn moved_origins() -> [WorkOrigin; 3] {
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

/// The parts at hand for [`crate::project::tests::sample_with_to_model`]:
/// its first part, whose outline the pocket down to the part holds, set
/// in the stock as the project places it.
fn bracket_at_hand(p: &Project) -> Parts {
    let placed = &p.design.as_ref().unwrap().models[0];
    let part = crate::parts::placed(&crate::model::fixtures::plate_with_pocket(), placed);
    Parts::none().with(placed.id, std::rc::Rc::new(part))
}

/// Stands the first part of `p` on its bottom, with the size the part
/// [`bracket_at_hand`] hands over has.
fn bracket_standing(p: &mut Project) {
    let first = &mut p.design.as_mut().unwrap().models[0];
    let standing = crate::project::PlacedModel { up: crate::project::Up::PlusZ, ..first.clone() };
    *first = crate::parts::sized(&crate::model::fixtures::plate_with_pocket(), &standing);
}

/// A pocket that clears down to the part needs its part: without it, it
/// has no file, in one plain sentence that names the part's file, by
/// every way to a build, and is never cut as its flat levels.
#[test]
fn a_pocket_down_to_the_part_without_its_part_has_no_file() {
    let mut p = crate::project::tests::sample_with_to_model();
    p.validate().unwrap();
    let missing = vec!["The file of \"bracket.step\" is not read here: bring it, and generate again.".to_string()];
    assert_eq!(build(&p, "m-to-model", Part::Pocket).unwrap_err(), missing);
    assert_eq!(preview(&p, "m-to-model", Part::Pocket).unwrap_err(), missing);
    assert_eq!(preview_given(&p, "m-to-model", Part::Pocket, &Parts::none()).unwrap_err(), missing);
    assert_eq!(
        build_combined(&p, &["m-to-model".to_string()]).unwrap_err(),
        vec![format!("Down to the part: {}", missing[0])]
    );
    // Handed over for another placing of the part, it is not the part,
    // and the build says how it differs.
    let mut q = p.clone();
    bracket_standing(&mut q);
    let placed = q.design.as_ref().unwrap().models[0].clone();
    let elsewhere = crate::project::PlacedModel { at: [placed.at[0] + 3.0, placed.at[1]], ..placed.clone() };
    let stale = Parts::none().with(
        placed.id,
        std::rc::Rc::new(crate::parts::placed(&crate::model::fixtures::plate_with_pocket(), &elsewhere)),
    );
    let said = build_given(&q, "m-to-model", Part::Pocket, None, None, &stale).unwrap_err();
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("\"bracket.step\" does not match its place in the project: its lowest corner is at ") && said[0].ends_with(" in the project. Place it again."),
        "{said:?}"
    );
    // Its shapes are worked out all the same.
    assert!(crate::heights::shape_cuts(&p, &p.steps[p.steps.len() - 1]).is_ok());
    // What keeps it from being cut is said first.
    let step = p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap();
    step.region_ids = vec![13, 12];
    assert!(build(&p, "m-to-model", Part::Pocket).unwrap_err()[0].contains("a pocket clears down to the part only on those"));
    let step = p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap();
    step.region_ids = vec![13];
    // Without toModel it wants no part, and is made.
    step.from_model.as_mut().unwrap().to_model = None;
    assert!(build(&p, "m-to-model", Part::Pocket).is_ok());
}

/// With its part at hand it is built from the part; every other step is
/// built as without the parts.
#[test]
fn a_pocket_down_to_the_part_with_its_part_is_built_from_it() {
    let mut p = crate::project::tests::sample_with_to_model();
    bracket_standing(&mut p);
    let parts = bracket_at_hand(&p);
    let preview = preview_given(&p, "m-to-model", Part::Pocket, &parts).unwrap();
    assert_eq!(preview.problems, []);
    assert!(preview.built.notes.iter().any(|n| n.starts_with("Cleared down to the part in ")), "{:?}", preview.built.notes);
    assert_eq!(
        build_given(&p, "m-to-model", Part::Pocket, None, None, &parts).unwrap().gcode,
        preview.built.gcode
    );
    for step in p.steps.iter().filter(|s| s.id != "m-to-model" && !s.task.is_by_hand()) {
        assert_eq!(
            build_given(&p, &step.id, Part::Pocket, None, None, &parts).map(|b| b.gcode),
            build(&p, &step.id, Part::Pocket).map(|b| b.gcode),
            "{}",
            step.id
        );
    }
}

/// In the list, a pocket down to the part made without its part is made
/// again once the part is at hand, and only it: the steps before it are
/// kept, and the parts change nothing of a list without such a pocket.
#[test]
fn the_list_makes_a_pocket_down_to_the_part_again_once_its_part_is_at_hand() {
    use crate::timeline::{timeline_given, Cache};
    let mut p = crate::project::tests::sample_with_to_model();
    bracket_standing(&mut p);
    let parts = bracket_at_hand(&p);
    let at = p.steps.iter().position(|s| s.id == "m-to-model").unwrap();
    let mut cache = Cache::default();
    let without = timeline_given(&p, &mut cache, None, &Parts::none()).unwrap();
    assert!(without.steps[at].errors[0].contains("is not read here"), "{:?}", without.steps[at].errors);
    let with = timeline_given(&p, &mut cache, None, &parts).unwrap();
    assert_eq!(cache.redone, p.steps.len() - at);
    assert_eq!(with.steps[at].errors, Vec::<String>::new());
    assert!(with.steps[at].part.as_ref().unwrap().is_ok());
    // Given again, nothing is made anew; taken away, it is.
    timeline_given(&p, &mut cache, None, &parts).unwrap();
    assert_eq!(cache.redone, 0);
    let again = timeline_given(&p, &mut cache, None, &Parts::none()).unwrap();
    assert_eq!(cache.redone, p.steps.len() - at);
    assert_eq!(again.steps[at].errors, without.steps[at].errors);
    // Of a list with no such pocket, the parts change no key.
    let mut plain = p.clone();
    plain.steps.retain(|s| s.id != "m-to-model");
    let mut cache = Cache::default();
    timeline_given(&plain, &mut cache, None, &Parts::none()).unwrap();
    timeline_given(&plain, &mut cache, None, &parts).unwrap();
    assert_eq!(cache.redone, 0);
    // Export carries them too.
    let ids = vec!["m-to-model".to_string()];
    let file = crate::timeline::export_given(&p, &ids, &mut Cache::default(), &parts).unwrap();
    assert_eq!(file.stats.cutting_length, with.steps[at].part.as_ref().unwrap().as_ref().as_ref().unwrap().stats.cutting_length);
    assert!(crate::timeline::export(&p, &ids, &mut Cache::default()).unwrap_err()[0].contains("is not read here"));
}
/// A pocket that clears down to the part, built and simulated on parts
/// made by hand: the simulation is the judge of every file.
mod down_to_the_part {
    use super::*;
    use crate::against::{Grid, Maps, ModelMap};
    use crate::model::Triangle;
    use crate::project::ToModel;
    use std::rc::Rc;

    /// The stock's size round each part, mm: the part stands at 15, 15.
    const STOCK: (f64, f64) = (75.0, 65.0);

    /// A project with `part` placed at 15, 15 in a stock `thickness`
    /// thick, a pocket down to the part on its outline with `tools`,
    /// and the part at hand.
    pub(super) fn down(part: &[Triangle], thickness: f64, tools: &[&str], to_model: ToModel) -> (Project, Parts) {
        down_placed(part, placing(0.0, [15.0, 15.0]), thickness, tools, to_model)
    }

    /// As [`down`], with the part placed as `placed` says.
    pub(super) fn down_placed(
        part: &[Triangle],
        placed: crate::project::PlacedModel,
        thickness: f64,
        tools: &[&str],
        to_model: ToModel,
    ) -> (Project, Parts) {
        let (mut p, found) = with_features(part, placed, thickness);
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = STOCK;
        let outlines: Vec<u32> = (0..found.len())
            .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
            .map(|i| 100 + i as u32)
            .collect();
        assert!(!outlines.is_empty());
        p.steps = vec![tied_pocket("p", outlines, tools)];
        tie_of(&mut p, "p").to_model = Some(to_model);
        p.validate().unwrap();
        let parts = at_hand(&p, part);
        (p, parts)
    }

    fn at_hand(p: &Project, part: &[Triangle]) -> Parts {
        let placed = &p.design.as_ref().unwrap().models[0];
        Parts::none().with(placed.id, Rc::new(crate::parts::placed(part, placed)))
    }

    pub(super) fn to(allowance: f64) -> ToModel {
        ToModel { allowance, ..ToModel::default() }
    }

    /// A plate 40 by 30 by 10 with two pockets 10 by 14 in its top, 10
    /// apart, their floors at height 6, drafted by 1 all round.
    pub(super) fn two_hollows() -> Vec<Triangle> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{band, cap, plate_below};
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        let mut part = plate_below(&plate);
        // The top round the two pockets, from upright strips.
        for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 8.0], [0.0, 22.0, 40.0, 30.0], [0.0, 8.0, 5.0, 22.0], [15.0, 8.0, 25.0, 22.0], [35.0, 8.0, 40.0, 22.0]] {
            part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        }
        for [x0, y0, x1, y1] in [[5.0, 8.0, 15.0, 22.0], [25.0, 8.0, 35.0, 22.0]] {
            let floor = rect(x0 + 1.0, y0 + 1.0, x1 - 1.0, y1 - 1.0);
            part.extend(band(&rect(x0, y0, x1, y1), 10.0, &floor, 6.0));
            part.extend(cap(&floor, 6.0));
        }
        part
    }

    /// A dome of radius 15 standing on its own flat bottom: its surface
    /// runs down to the bottom all round.
    fn dome() -> Vec<Triangle> {
        let (rings, n, radius, high) = (12, 48, 15.0, 9.0);
        let at = |i: usize, j: usize| {
            let t = i as f64 / rings as f64 * std::f64::consts::FRAC_PI_2;
            let a = j as f64 / n as f64 * std::f64::consts::TAU;
            let r = radius * t.cos();
            [20.0 + r * a.cos(), 20.0 + r * a.sin(), high * t.sin()]
        };
        let mut part = Vec::new();
        for i in 0..rings {
            for j in 0..n {
                let k = (j + 1) % n;
                part.push([at(i, j), at(i, k), at(i + 1, k)]);
                if i + 1 < rings {
                    part.push([at(i, j), at(i + 1, k), at(i + 1, j)]);
                }
            }
        }
        for j in 0..n {
            part.push([[20.0, 20.0, 0.0], at(0, (j + 1) % n), at(0, j)]);
        }
        part
    }

    /// What the stock holds over the part, measured cell by cell on the
    /// part: the deepest cut into it, the least material left on it, and
    /// the most left above what a round flat tool of `radius`, kept
    /// `allowance` off the part, can reach down to there.
    struct Held {
        cut: f64,
        least: f64,
        most: f64,
        cells: usize,
    }

    fn held(stock: &HeightMap, part: &ModelMap, radius: f64, allowance: f64) -> Held {
        // Blocks of cells, each with the highest of the part in it.
        let per = 6usize;
        let w = part.window();
        let (bx, by) = (w.w.div_ceil(per), w.h.div_ceil(per));
        let bottom = part.bottom();
        let mut high = vec![bottom; bx * by];
        for (ix, iy, cell) in part.cells() {
            let (i, j) = ((ix - w.x0) / per, (iy - w.y0) / per);
            if let Some(top) = cell.top {
                let h = &mut high[j * bx + i];
                *h = h.max(top);
            }
        }
        let block = stock.cell * per as f64;
        // The most of the part within the tool's reach of each block,
        // kept the allowance off, and the least of that over every place
        // of the tool that covers a block wholly.
        let reach = |r: f64| (r / block).ceil() as isize + 1;
        let over = |field: &[f32], r: f64, most: bool| -> Vec<f32> {
            let k = reach(r);
            let mut out = vec![0.0f32; bx * by];
            for j in 0..by as isize {
                for i in 0..bx as isize {
                    let mut v = if most { f32::NEG_INFINITY } else { f32::INFINITY };
                    for dj in -k..=k {
                        for di in -k..=k {
                            let (u, t) = (i + di, j + dj);
                            let gap = ((di.abs() as f64 - 1.0).max(0.0).powi(2) + (dj.abs() as f64 - 1.0).max(0.0).powi(2)).sqrt() * block;
                            let far = ((di.abs() as f64 + 1.0).powi(2) + (dj.abs() as f64 + 1.0).powi(2)).sqrt() * block;
                            let take = if most { gap <= r } else { far <= r };
                            if !take {
                                continue;
                            }
                            let x = if u < 0 || t < 0 || u >= bx as isize || t >= by as isize {
                                if most { bottom } else { f32::INFINITY }
                            } else {
                                field[t as usize * bx + u as usize]
                            };
                            v = if most { v.max(x) } else { v.min(x) };
                        }
                    }
                    out[j as usize * bx + i as usize] = v;
                }
            }
            out
        };
        let reached = over(&over(&high, radius + allowance, true), radius, false);
        let mut found = Held { cut: 0.0, least: f64::INFINITY, most: f64::NEG_INFINITY, cells: 0 };
        for (ix, iy, cell) in part.cells() {
            let Some(top) = cell.top else { continue };
            let z = stock.at(ix, iy) as f64;
            let top = top as f64;
            if let Some(lowest) = cell.lowest {
                found.cut = found.cut.max(lowest as f64 - z);
            }
            found.least = found.least.min(z - top);
            let (i, j) = ((ix - w.x0) / per, (iy - w.y0) / per);
            found.most = found.most.max(z - (reached[j * bx + i] as f64 + allowance));
            found.cells += 1;
        }
        found
    }

    fn map_of(p: &Project, part: &[Triangle]) -> ModelMap {
        let grid = Grid::of(p).unwrap();
        ModelMap::new(part, &p.design.as_ref().unwrap().models[0], grid, p.base.thickness).unwrap()
    }

    /// The levels each tool of the step cut, from its note.
    fn note_of(preview: &Preview) -> &str {
        preview.built.notes.iter().find(|n| n.starts_with("Cleared down to the part in")).unwrap()
    }

    /// One tool and two, with no allowance and with one, on parts with
    /// flat floors, a fillet, drafted walls, a hill and two hollows: the
    /// file simulates with no problem alone and in the list after a
    /// facing; nothing is cut into the part, at least the allowance is
    /// left on it, and no more stands over it than the allowance and a
    /// level where a round tool reaches.
    #[test]
    fn a_part_is_cleared_down_to_level_by_level_with_nothing_cut_into_it() {
        use crate::model::fixtures::{drafted_pocket, hill, plate_with_pocket, pocket_with_fillet};
        let parts: Vec<(&str, Vec<Triangle>)> = vec![
            ("plate", plate_with_pocket()),
            ("fillet", pocket_with_fillet()),
            ("drafted", drafted_pocket()),
            ("hill", hill(30.0, 24)),
            ("two hollows", two_hollows()),
        ];
        for (name, part) in &parts {
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                for allowance in [0.0, 0.4] {
                    let what = format!("{name}, {tools:?}, {allowance}");
                    let (p, at) = down(part, 12.0, tools, to(allowance));
                    let started = std::time::Instant::now();
                    let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                    let took = started.elapsed();
                    assert_eq!(alone.problems, [], "{what}");
                    assert_eq!(alone.built.stats.tool_changes as usize, tools.len(), "{what}");
                    let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
                    let map = map_of(&p, part);
                    let found = held(&alone.map, &map, smallest / 2.0, allowance);
                    let stepdown = 2.0;
                    let slack = 0.15;
                    eprintln!(
                        "{what}: {} ms, {} cells, cut {:.3}, least {:.3}, most {:.3}, {}",
                        took.as_millis(),
                        found.cells,
                        found.cut,
                        found.least,
                        found.most,
                        note_of(&alone)
                    );
                    assert!(found.cells > 1000, "{what}");
                    assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
                    assert!(found.least > allowance - 0.06, "{what}: only {} left", found.least);
                    assert!(found.most < stepdown + slack, "{what}: {} left above what the tool reaches", found.most);
                    // In the list, after a facing down to the part's top, checked
                    // against the part.
                    let mut listed = p.clone();
                    let mut facing = listed.steps[0].clone();
                    facing.id = "f".into();
                    facing.name = "Facing".into();
                    facing.region_ids = Vec::new();
                    facing.from_model = None;
                    facing.task = Task::Facing {
                        start_depth: 0.0,
                        pattern: Pattern::Offset,
                        direction: PassDirection::Longer,
                        above: 0.0,
                        above_auto: false,
                        depth: 2.0,
                        margin: 0.0,
                        margin_auto: false,
                        stop: FacingStop::Edge,
                        stop_past: 0.0,
                        tool_id: Some("t-six".into()),
                    };
                    listed.steps.insert(0, facing);
                    let mut maps = Maps::default();
                    maps.keep(map_of(&listed, part)).unwrap();
                    let t = crate::timeline::timeline_given(&listed, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
                    for step in &t.steps {
                        assert_eq!(step.problems, [], "{what}: {}", step.step_id);
                        assert_eq!(step.errors, Vec::<String>::new(), "{what}: {}", step.step_id);
                    }
                    assert_eq!(t.models[0].tied, None, "{what}: the pocket cuts into the part");
                }
            }
        }
    }
    /// A block bevelled along one side of its top only, its shapes the
    /// outline and, as a part's faces would give it (its triangles alone
    /// give no edge), an edge along part of its rim (200), outside, 1.5
    /// wide at 45°, along that side. A pocket down to the part on the
    /// outline is built and simulates with no problem, nothing is cut
    /// into the part, the bevel's band among it, and the list after it,
    /// with a chamfer of that edge, finds no cut into the part. If this
    /// fails, a pocket down to the part is refused or cuts the bevel
    /// where the part has an edge along part of its rim, or the check
    /// counts the bevel's band as cut into it.
    #[test]
    fn a_part_with_a_bevel_along_part_of_its_rim_is_cleared_down_to() {
        let part = crate::model::fixtures::block_bevelled_along_one_side();
        let (mut p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        let design = p.design.as_mut().unwrap();
        let mut edge = design.regions.iter().find(|r| r.id == 100).unwrap().clone();
        assert_eq!(edge.outer[..2], [[15.0, 15.0], [55.0, 15.0]], "the stretch is the side at y = 15");
        edge.id = 200;
        let feature = edge.feature.as_mut().unwrap();
        feature.key = "edge@35.00,15.75,9.25/w1.50".into();
        feature.kind = FeatureKind::Edge;
        (feature.top, feature.floor) = (Some(10.0), 8.5);
        feature.areas.clear();
        feature.edge = Some(crate::project::EdgeShape {
            side: Side::Outside,
            width: 1.5,
            angle: Some(45.0),
            radius: None,
            along: Some(crate::project::Along { from: 0.0, to: 1.0 }),
        });
        design.regions.push(edge);
        p.validate().unwrap();
        let partial = vec![200];
        let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(alone.problems, []);
        let found = held(&alone.map, &map_of(&p, &part), 3.0, 0.0);
        assert!(found.cells > 1000);
        assert!(found.cut < 0.05, "cut {} into the part", found.cut);
        // In the list, with a chamfer of the bevel after it.
        let cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
        p.tools.push(Tool {
            id: "t-v90".into(),
            tip_angle: Some(90.0),
            tip_diameter: Some(0.1),
            flute_length: Some(3.0),
            cutting,
            ..Tool::new("90° V Ø6", ToolKind::VBit, 6.0)
        });
        p.steps.push(tied_chamfer("c", partial.clone(), "t-v90"));
        p.validate().unwrap();
        let mut maps = Maps::default();
        maps.keep(map_of(&p, &part)).unwrap();
        let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
        for step in &t.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
            assert_eq!(step.against[0].cut_into, None, "{}: {:?}", step.step_id, step.warnings);
        }
        assert_eq!(t.models[0].tied, None);
        assert_eq!(t.models[0].end.cut_into, None);
        let bevel = t.models[0].shapes.iter().find(|s| s.shape == partial[0]).unwrap();
        assert_eq!(bevel.verdict, crate::against::Verdict::Cut, "{bevel:?}");
    }

    /// The second tool cuts only where the first left material: its
    /// share of the file is much shorter than its file alone, and each
    /// tool is loaded once.
    #[test]
    fn a_second_tool_cuts_only_what_the_first_left() {
        use crate::model::fixtures::{drafted_pocket, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("drafted", drafted_pocket())] {
            let (p, at) = down(&part, 12.0, &["t-endmill"], to(0.0));
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
            let (q, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
            let both = preview_given(&q, "p", Part::Pocket, &at).unwrap();
            assert_eq!(both.problems, [], "{name}");
            assert_eq!(both.built.stats.tool_changes, 2, "{name}");
            assert_eq!(both.built.stats.tools.len(), 2, "{name}");
            let narrow = |b: &Built| b.stats.per_tool.iter().find(|t| t.tool_id == "t-endmill").unwrap().cutting_length;
            let (a, b) = (narrow(&alone.built), narrow(&both.built));
            eprintln!("{name}: the narrow tool cuts {a:.0} mm alone, {b:.0} mm after the wide one: {:.0} %", 100.0 * b / a);
            assert!(b < 0.5 * a, "{name}: {b} after the wide one, {a} alone");
            assert!(both.built.stats.minutes < alone.built.stats.minutes, "{name}");
        }
    }

    /// A tool is held to its own deepest level where it cuts: a wide one
    /// too short for the whole pocket but long enough for where it fits
    /// is used, and one too short for that is refused in today's words.
    #[test]
    fn a_tool_is_held_to_its_own_deepest_level() {
        use crate::model::fixtures::counterbore;
        // A counterbore 6 mm round down to 5 mm and a hole 3 mm round to
        // 10 mm: the 6 mm end mill fits in the counterbore alone.
        let part = counterbore(false);
        let (mut p, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(6.0);
        let built = preview_given(&p, "p", Part::Pocket, &at).unwrap();
        assert_eq!(built.problems, []);
        assert_eq!(built.built.stats.tool_changes, 2);
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(4.0);
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(said, ["The cut goes 5 mm deep, but the cutting edges of \"Ø6 end mill\" are only 4 mm long."]);
        // The narrow one goes to the hole's floor, 10 mm down.
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(22.0);
        p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(9.0);
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(said, ["The cut goes 10 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 9 mm long."]);
    }

    /// Two steps, one from the surface to 5 mm and one from 5 mm down,
    /// leave the stock as one step for the whole depth does, with no
    /// problem in the list.
    #[test]
    fn two_bands_in_two_steps_join_as_one() {
        use crate::model::fixtures::{counterbore, plate_with_pocket};
        for (name, part) in [("plate", plate_with_pocket()), ("counterbore", counterbore(false))] {
            let (whole, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
            let mut bands = whole.clone();
            tie_of(&mut bands, "p").to_model = Some(ToModel { deepest: Some(5.0), ..ToModel::default() });
            let mut lower = bands.steps[0].clone();
            lower.id = "q".into();
            lower.name = "q".into();
            lower.from_model.as_mut().unwrap().to_model = Some(ToModel { start: 5.0, ..ToModel::default() });
            bands.steps.push(lower);
            let one = crate::timeline::timeline_given(&whole, &mut crate::timeline::Cache::default(), None, &at).unwrap();
            let two = crate::timeline::timeline_given(&bands, &mut crate::timeline::Cache::default(), None, &at).unwrap();
            for step in one.steps.iter().chain(&two.steps) {
                assert_eq!(step.errors, Vec::<String>::new(), "{name} {}", step.step_id);
                assert_eq!(step.problems, [], "{name} {}", step.step_id);
            }
            // The lower band says what is to be gone before it.
            let lower = build_given(&bands, "q", Part::Pocket, None, None, &at).unwrap();
            assert!(lower.before.iter().any(|b| b.contains("after the material above 5 mm is gone")), "{name}: {:?}", lower.before);
            // Alone, its own simulation takes that as gone.
            assert_eq!(preview_given(&bands, "q", Part::Pocket, &at).unwrap().problems, [], "{name}");
            let (a, b) = (&one.snapshots.last().unwrap(), &two.snapshots.last().unwrap());
            assert_eq!(a.heights.len(), b.heights.len());
            let differ = a.heights.iter().zip(&b.heights).filter(|(x, y)| (**x - **y).abs() > 0.01).count();
            assert!(differ * 1000 < a.heights.len(), "{name}: {differ} of {} cells differ", a.heights.len());
        }
    }

    /// Of two separate hollows, the first is taken to its bottom before
    /// the second is begun.
    #[test]
    fn a_hollow_is_taken_to_its_bottom_before_the_next() {
        let (p, at) = down(&two_hollows(), 10.0, &["t-endmill"], to(0.0));
        let built = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
        // The hollows lie 20 to 30 and 40 to 50 along x on the stock.
        let cutting: Vec<f64> = built
            .interpreted
            .segments
            .iter()
            .filter(|s| s.to[2] < -1e-3 && s.from[2] < -1e-3)
            .map(|s| s.to[0])
            .collect();
        let second = |x: f64| x > 35.0;
        let begun = second(cutting[0]);
        let next = cutting.iter().position(|&x| second(x) != begun).expect("both hollows are cut");
        let back = cutting[next..].iter().position(|&x| second(x) == begun);
        assert_eq!(back, None, "the first hollow is cut again after the second is begun, at move {next}");
    }

    /// Never through the stock: a hill and a dome standing on the
    /// stock's bottom keep the tab thickness under the tool.
    #[test]
    fn a_part_standing_on_the_bottom_keeps_the_tabs_thickness() {
        use crate::model::fixtures::hill;
        for (name, part) in [("hill", hill(30.0, 24)), ("dome", dome())] {
            let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
            let skin = Setup::of(&p, &p.steps[0]).tab_thickness;
            assert!(skin > 0.5);
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
            assert_eq!(alone.problems, [], "{name}");
            let lowest = alone.map.z.iter().fold(f32::INFINITY, |a, &z| a.min(z)) as f64;
            assert!((lowest + 12.0 - skin).abs() < 1e-3, "{name}: down to {lowest}, the tabs {skin} thick");
            let found = held(&alone.map, &map_of(&p, &part), 3.0, 0.0);
            assert!(found.cut < 0.05, "{name}: cut {} into the part", found.cut);
        }
    }

    /// The levels are counted over the tools and each is said done once
    /// it is cut: if this fails, the bar is full before the slow part.
    #[test]
    fn the_levels_are_counted_as_they_are_cut() {
        use crate::model::fixtures::{plate_with_pocket, pocket_with_fillet};
        use crate::progress::{watch, Report};
        let paths_of = |part: &[Triangle], tools: &[&str]| {
            let (p, at) = down(part, 12.0, tools, to(0.0));
            let seen = Rc::new(std::cell::RefCell::new(Vec::<Report>::new()));
            let into = seen.clone();
            let built = watch(move |r| into.borrow_mut().push(r), || preview_given(&p, "p", Part::Pocket, &at).unwrap());
            let paths: Vec<Report> = seen.borrow().iter().filter(|r| r.stage == Stage::Paths && r.total > 0).copied().collect();
            (built, paths)
        };
        let (built, paths) = paths_of(&plate_with_pocket(), &["t-six"]);
        let total = paths[0].total as usize;
        assert_eq!(paths[0].done, 0);
        assert!(paths.iter().all(|r| r.total as usize == total));
        assert_eq!(paths.last().unwrap().done as usize, total);
        assert!(paths.windows(2).all(|w| w[1].done == w[0].done + 1));
        assert_eq!(note_of(&built), format!("Cleared down to the part in {total} levels, each to its edge: there is no finishing pass along the walls."));
        // Over two tools, the levels of both, each said once.
        let (built, paths) = paths_of(&pocket_with_fillet(), &["t-six", "t-endmill"]);
        let total = paths[0].total as usize;
        assert_eq!(paths[0].done, 0);
        assert_eq!(paths.last().unwrap().done as usize, total);
        assert!(paths.windows(2).all(|w| w[1].done > w[0].done && w[1].total == w[0].total));
        assert_eq!(note_of(&built), "Cleared down to the part in 3 levels of \"Ø6 end mill\" and 7 of \"Ø3.175×22 1F Downcut\", each to its edge: there is no finishing pass along the walls.");
        // Its levels with nothing left for it are counted too, done at once.
        assert_eq!(total, 3 + 11);
    }

    /// The file of `p`'s pocket down to `part`, with `at` at hand, built
    /// and simulated alone: no problem, nothing cut into the part, at
    /// least `allowance` left on it, and the tool's centre never off the
    /// stock by less than its radius `radius`.
    fn checked(what: &str, p: &Project, at: &Parts, part: &[Triangle], radius: f64, allowance: f64) -> Preview {
        let alone = preview_given(p, "p", Part::Pocket, at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let found = held(&alone.map, &map_of(p, part), radius, allowance);
        assert!(found.cells > 500, "{what}");
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(found.least > allowance - 0.06, "{what}: only {} left", found.least);
        let (w, h) = p.design.as_ref().unwrap().placed_size();
        for (x, y) in centres_of(&alone.built.gcode) {
            assert!(x > radius - 1e-3 && x < w - radius + 1e-3 && y > radius - 1e-3 && y < h - radius + 1e-3, "{what}: the tool at {x}, {y}");
        }
        alone
    }

    /// Where the tool's centre is at the end of each move that cuts.
    fn centres_of(gcode: &str) -> Vec<(f64, f64)> {
        let (mut x, mut y) = (f64::NAN, f64::NAN);
        let mut out = Vec::new();
        for line in gcode.lines() {
            let word = |c: char| line.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|n| n.parse::<f64>().ok()));
            x = word('X').unwrap_or(x);
            y = word('Y').unwrap_or(y);
            let cuts = ["G1 ", "G2 ", "G3 "].iter().any(|g| line.starts_with(g));
            if cuts && x.is_finite() && y.is_finite() {
                out.push((x, y));
            }
        }
        out
    }

    /// The tool starts where all it stands over is cleared: at its level
    /// above where it swept that, else at the deepest level over which a
    /// tool before it swept it, else at the start. If this fails, a tool
    /// is fed down through standing material from the level above it.
    #[test]
    fn a_tool_starts_where_all_it_stands_over_is_cleared() {
        use crate::geom::fixtures::rect;
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| vec![Region::new(rect(x0, y0, x1, y1))];
        // Its centre over 10..20, a tool of radius 3 over 7..23.
        let to = square(10.0, 10.0, 20.0, 20.0);
        let wide = square(5.0, 5.0, 25.0, 25.0);
        let narrow = square(9.0, 9.0, 21.0, 21.0);
        let above = [1.0, 2.0, 3.0];
        let none: Vec<(f64, &[Region])> = Vec::new();
        // Swept wide at the level just above: there.
        let own = vec![(1.0, &wide[..]), (2.0, &wide[..]), (3.0, &wide[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &none, 0.5), 3.0);
        // Swept narrow at the level above, and wide two above: there.
        let own = vec![(1.0, &wide[..]), (2.0, &wide[..]), (3.0, &narrow[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &none, 0.5), 2.0);
        // Swept nowhere wide enough: from the start.
        let own = vec![(1.0, &narrow[..]), (2.0, &narrow[..]), (3.0, &narrow[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &none, 0.5), 0.5);
        // A tool before it swept it wide at 2.4: from 2, the deepest of
        // its levels at or above that; and at 3.5, from 3.
        let own: Vec<(f64, &[Region])> = vec![(1.0, &narrow[..]), (2.0, &[][..]), (3.0, &narrow[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &[(2.4, &wide[..])], 0.5), 2.0);
        assert_eq!(start_over(&to, 3.0, &above, &own, &[(3.5, &wide[..])], 0.5), 3.0);
        // What the tool swept and what one before it swept, together.
        let left = square(5.0, 5.0, 15.0, 25.0);
        let right = square(15.0, 5.0, 25.0, 25.0);
        let own: Vec<(f64, &[Region])> = vec![(1.0, &[][..]), (2.0, &[][..]), (3.0, &left[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &[(3.0, &right[..])], 0.5), 3.0);
        // At its first level, from the start.
        assert_eq!(start_over(&to, 3.0, &[], &[], &none, 0.5), 0.5);
        // Where it stands over nothing worth the name, from the start,
        // whatever it swept above.
        let speck = square(10.0, 10.0, 10.01, 10.01);
        let own = vec![(1.0, &wide[..]), (2.0, &wide[..]), (3.0, &wide[..])];
        assert_eq!(start_over(&speck, 0.01, &above, &own, &none, 0.5), 0.5);
        assert_eq!(start_over(&[], 3.0, &above, &own, &none, 0.5), 0.5);
    }

    /// Set to what is left, a tool also starts at a level above where
    /// the stock holds nothing higher over all it stands over that is not
    /// swept, and where none such is, on the highest material there, never
    /// on the level; it says over what the stock was counted on. If this
    /// fails, a tool comes down fast into material an earlier step left,
    /// or feeds through air from the start.
    #[test]
    fn set_to_what_is_left_a_tool_starts_on_the_stock() {
        use crate::geom::fixtures::rect;
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| vec![Region::new(rect(x0, y0, x1, y1))];
        // Cells whose middles lie in the box, cut down to `z`.
        let cut = |map: &mut HeightMap, [x0, y0, x1, y1]: [f64; 4], z: f32| {
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if x > x0 && x < x1 && y > y0 && y < y1 {
                        map.z[iy * map.nx + ix] = z;
                    }
                }
            }
        };
        let to = square(10.0, 10.0, 20.0, 20.0);
        let above = [1.0, 2.0, 3.0];
        let none: Vec<(f64, &[Region])> = Vec::new();
        let mut stock = HeightMap::new(40.0, 30.0, 0.1);
        cut(&mut stock, [5.0, 5.0, 25.0, 25.0], -2.0);
        let on = Some((&stock, 4.0));
        // Down to 2 all over: from 2.
        let (start, counted) = start_on(&to, 3.0, &above, &none, &none, 0.0, on);
        assert_eq!(start, 2.0);
        // All the tool stands over, its corners round.
        let over = total_area(&offset(&to, 3.0 - STANDS_WITHIN));
        assert!((total_area(&counted.unwrap()) - over).abs() < 1e-6);
        // A post left standing up to 1: from 1.
        cut(&mut stock, [14.0, 14.0, 16.0, 16.0], -1.0);
        let on = Some((&stock, 4.0));
        assert_eq!(start_on(&to, 3.0, &above, &none, &none, 0.0, on).0, 1.0);
        // Swept by the tool itself at 3: from 2 again, the post not
        // counted on.
        let post = square(13.5, 13.5, 16.5, 16.5);
        let own: Vec<(f64, &[Region])> = vec![(1.0, &[][..]), (2.0, &[][..]), (3.0, &post[..])];
        let (start, counted) = start_on(&to, 3.0, &above, &own, &none, 0.0, on);
        assert_eq!(start, 2.0);
        assert!((total_area(&counted.unwrap()) - (over - 9.0)).abs() < 0.01);
        // Swept all over at 3 by a tool before it: from 3, the stock not
        // counted on.
        let wide = square(5.0, 5.0, 25.0, 25.0);
        assert_eq!(start_on(&to, 3.0, &above, &none, &[(3.0, &wide[..])], 0.0, on), (3.0, None));
        // At its first level, on the highest material, a hair above it.
        let mut low = HeightMap::new(40.0, 30.0, 0.1);
        cut(&mut low, [5.0, 5.0, 25.0, 25.0], -1.537);
        let (start, counted) = start_on(&to, 3.0, &[], &[], &none, 0.5, Some((&low, 4.0)));
        assert_eq!(start, 1.53);
        assert!(counted.is_some());
        // Never on the level itself.
        assert_eq!(start_on(&to, 3.0, &[], &[], &none, 0.5, Some((&low, 1.55))).0, 1.5);
        // Higher than the start: from the start, nothing counted on.
        assert_eq!(start_on(&to, 3.0, &[], &[], &none, 1.6, Some((&low, 4.0))), (1.6, None));
        let fresh = HeightMap::new(40.0, 30.0, 0.1);
        assert_eq!(start_on(&to, 3.0, &above, &none, &none, 0.5, Some((&fresh, 4.0))), (0.5, None));
        // Without the stock, as without it.
        assert_eq!(start_on(&to, 3.0, &above, &own, &none, 0.5, None), (start_over(&to, 3.0, &above, &own, &none, 0.5), None));
    }

    /// On cells coarser than a small tool, what it stands over may hold
    /// no cell's middle: nothing is known of the wood there, and it is
    /// not counted as gone, at a level above or on the highest. If this
    /// fails, a small tool comes down fast over wood nobody measured.
    #[test]
    fn set_to_what_is_left_wood_no_cell_measures_is_not_gone() {
        use crate::geom::fixtures::rect;
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| vec![Region::new(rect(x0, y0, x1, y1))];
        let none: Vec<(f64, &[Region])> = Vec::new();
        // Cells of 0.35 mm, the stock standing whole; a tool of 0.5 mm
        // with its centre on a corner of four cells, 0.247 from their
        // middles: all it stands over is 0.23 round.
        let mut stock = HeightMap::new(40.0, 30.0, 0.35);
        let corner = 30.0 * 0.35;
        let to = square(corner - 0.001, corner - 0.001, corner + 0.001, corner + 0.001);
        assert_eq!(crate::ops::rest::highest(&stock, &offset(&to, 0.25 - STANDS_WITHIN)), None);
        assert_eq!(start_on(&to, 0.25, &[1.0, 2.0], &none, &none, 0.5, Some((&stock, 3.0))), (0.5, None));
        // Over a cell's middle, its height is asked: cut to 2, from 2.
        let to = square(corner + 0.174, corner + 0.174, corner + 0.176, corner + 0.176);
        stock.z.iter_mut().for_each(|z| *z = -2.0);
        assert_eq!(start_on(&to, 0.25, &[1.0, 2.0], &none, &none, 0.5, Some((&stock, 3.0))).0, 2.0);
    }

    /// The stock's heights over an area, cut out and laid on a board of
    /// other cells, lower it where the area is and nowhere else. If this
    /// fails, the file of a pocket down to the part set to what is left,
    /// run by itself, starts from another stock than the one it was made
    /// on.
    #[test]
    fn the_stock_cut_out_over_an_area_is_laid_on_another_grid() {
        use crate::geom::fixtures::rect;
        let mut stock = HeightMap::new(40.0, 30.0, 0.1);
        for iy in 0..stock.ny {
            for ix in 0..stock.nx {
                let [x, y] = stock.centre(ix, iy);
                if x > 5.0 && x < 15.0 && y > 5.0 && y < 15.0 {
                    stock.z[iy * stock.nx + ix] = -2.0;
                }
            }
        }
        let area = vec![Region::new(rect(4.0, 4.0, 12.0, 16.0))];
        assert_eq!(Heights::of(&HeightMap::new(40.0, 30.0, 0.1), &area), None, "nothing is gone");
        let heights = Heights::of(&stock, &area).unwrap();
        let gone = Gone::as_left(heights);
        let mut board = HeightMap::new(40.0, 30.0, 0.07);
        gone.clear(&mut board);
        for iy in 0..board.ny {
            for ix in 0..board.nx {
                let [x, y] = board.centre(ix, iy);
                let inside = |x0: f64, y0: f64, x1: f64, y1: f64, by: f64| x > x0 + by && x < x1 - by && y > y0 + by && y < y1 - by;
                let z = board.at(ix, iy);
                // Within a cell of either grid of an edge, either.
                if inside(5.0, 5.0, 12.0, 15.0, 0.1) {
                    assert_eq!(z, -2.0, "{x} {y}");
                } else if !inside(5.0, 5.0, 12.0, 15.0, -0.1) {
                    assert_eq!(z, 0.0, "{x} {y}");
                }
            }
        }
        // A piece at the stock's edge and running past it, on either
        // side: what lies on the board is lowered, and nothing more.
        for origin in [[37.5, 27.5], [-1.0, -1.0]] {
            let piece = Heights { cell: 0.1, origin, nx: 50, z: vec![-1.0; 50 * 50] };
            let mut board = HeightMap::new(40.0, 30.0, 0.07);
            piece.lower(&mut board);
            let lowered = board.z.iter().filter(|&&z| z == -1.0).count() as f64 * 0.07 * 0.07;
            assert!((lowered - 2.5 * 2.5).abs() < 0.5 || (lowered - 4.0 * 4.0).abs() < 0.8, "{origin:?}: {lowered}");
        }
    }

    /// A shape of the pocket that is no part's outline, or of a part no
    /// longer in the project, is left out in words, and a pocket with
    /// nothing to clear down to is refused in words: if this fails, a
    /// shape is skipped, or no file is made, with nothing said. A step
    /// with such a shape is refused before, by its shapes; this holds the
    /// words of the plan should one come through.
    #[test]
    fn a_shape_that_is_no_outline_is_left_out_in_words() {
        use crate::model::fixtures::plate_with_pocket;
        let (mut p, at) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        let outline = p.steps[0].region_ids[0];
        // The part's pocket as a shape of its own, an area at its floor.
        let area = 999;
        let design = p.design.as_mut().unwrap();
        let shape = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
        let mut feature = shape.feature.clone().unwrap();
        (feature.kind, feature.key, feature.floor) = (FeatureKind::Area, "area@pocket".into(), 6.0);
        feature.areas = Vec::new();
        design.regions.push(crate::project::DesignRegion {
            id: area,
            outer: crate::geom::fixtures::rect(25.0, 23.0, 45.0, 37.0),
            holes: vec![],
            feature: Some(feature),
            ..shape
        });
        let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
        let tm = to(0.0);
        let plan = |p: &Project, shapes: &[u32]| {
            let cuts: Vec<_> = shapes.iter().map(|&id| crate::heights::ShapeCut { shape: id, ..cuts[0].clone() }).collect();
            down_to_the_part_plan(p, &p.steps[0], &cuts, &at, &tm).map(|(_, _, said)| said)
        };
        assert_eq!(
            plan(&p, &[outline, area]).unwrap(),
            [format!("Shape {area} is neither a part's outline nor a sloped or curved face of one, so there is no part to clear down to. It is left out.")]
        );
        assert_eq!(
            plan(&p, &[area]).unwrap_err(),
            [format!("Shape {area} is neither a part's outline nor a sloped or curved face of one, so there is no part to clear down to.")]
        );
        assert_eq!(plan(&p, &[]).unwrap_err(), ["Choose a part's outline to clear down to the part."]);
        // An outline whose part is gone from the project.
        let mut gone = p.clone();
        let design = gone.design.as_mut().unwrap();
        let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
        other.id = 998;
        other.feature.as_mut().unwrap().model = 7;
        design.regions.push(other);
        assert_eq!(
            plan(&gone, &[outline, 998]).unwrap(),
            ["Shape 998 is the outline of a part that is no longer in the project. It is left out."]
        );
        // Through the build, such a step is refused by its shapes.
        p.steps[0].region_ids.push(area);
        assert!(build_given(&p, "p", Part::Pocket, None, None, &at).is_err());
    }

    /// The raster pattern clears down to the part as safely as rings do.
    #[test]
    fn the_raster_pattern_clears_down_to_the_part_safely() {
        use crate::model::fixtures::{drafted_pocket, hill, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("drafted", drafted_pocket()), ("hill", hill(30.0, 24))] {
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                let (mut p, at) = down(&part, 12.0, tools, to(0.0));
                if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
                    *pattern = Pattern::Raster;
                }
                let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
                let raster = checked(&format!("{name}, {tools:?}"), &p, &at, &part, smallest / 2.0, 0.0);
                assert_eq!(raster.built.stats.tool_changes as usize, tools.len(), "{name}");
            }
        }
    }

    /// However a part is turned, a pocket down to it is told of no rapid
    /// move through the stock, in rows or in rings. Its levels' areas lie
    /// up to a hundredth apart along one wall, and the file and the
    /// simulation's arcs round off as much: where the bit comes down
    /// beside the wall of the level above it touches it by that, and not
    /// more. The first places are ones where that was said; the rest go
    /// round in steps of 15 degrees. If this fails, files that are right
    /// are said not to be run.
    #[test]
    fn a_pocket_down_to_a_turned_part_is_told_of_no_rapid_through_the_stock() {
        use crate::model::fixtures::{rebate, slot_under_a_shelf};
        let (slot, rebate) = (slot_under_a_shelf(true), rebate());
        let (rings, rows) = (Pattern::Offset, Pattern::Raster);
        let mut cases = vec![
            ("slot", &slot, 45.0, [28.0, 24.0], rows),
            ("slot", &slot, 60.0, [37.0, 33.0], rows),
            ("slot", &slot, 150.0, [46.0, 24.0], rows),
            ("slot", &slot, 330.0, [37.0, 33.0], rows),
        ];
        for step in 0..24 {
            for (name, part) in [("slot", &slot), ("rebate", &rebate)] {
                for at in [[28.0, 24.0], [35.411, 31.216]] {
                    for pattern in [rows, rings] {
                        cases.push((name, part, 15.0 * step as f64, at, pattern));
                    }
                }
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let said = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
                scope.spawn(|| {
                    while let Some(&(name, part, turn, place, pattern)) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let (mut p, at) = down_placed(part, placing(turn, place), 12.0, &["t-six"], to(0.0));
                        let design = p.design.as_mut().unwrap();
                        (design.width, design.height) = (110.0, 110.0);
                        if let Task::Pocket { pattern: its, .. } = &mut p.steps[0].task {
                            *its = pattern;
                        }
                        let problems = preview_given(&p, "p", Part::Pocket, &at).unwrap().problems;
                        if !problems.is_empty() {
                            said.lock().unwrap().push(format!("{name} turned {turn} at {place:?}, {pattern:?}: {problems:?}"));
                        }
                    }
                });
            }
        });
        assert_eq!(said.into_inner().unwrap(), [""; 0]);
    }

    /// As [`checked`] for a part with upright walls that do not lie
    /// along the grid, where a cell with the wall in it has the part's
    /// top and the floor's stock: no problem, nothing cut into the
    /// part, no more left over it than a level where the tool reaches,
    /// and the tool's centre on the stock.
    fn checked_round(what: &str, p: &Project, at: &Parts, part: &[Triangle]) -> Preview {
        let alone = preview_given(p, "p", Part::Pocket, at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let found = held(&alone.map, &map_of(p, part), 3.0, 0.0);
        assert!(found.cells > 500, "{what}");
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(found.most < 2.15, "{what}: {} left above what the tool reaches", found.most);
        let (w, h) = p.design.as_ref().unwrap().placed_size();
        for (x, y) in centres_of(&alone.built.gcode) {
            assert!(x > 3.0 - 1e-3 && x < w - 3.0 + 1e-3 && y > 3.0 - 1e-3 && y < h - 3.0 + 1e-3, "{what}: the tool at {x}, {y}");
        }
        alone
    }

    /// A disc 30 across and 10 high; a round plate with a counterbore;
    /// a cone's lower part, 30 across at its foot and 20 at its top, 8
    /// high; and a plate 40 by 30 with corners rounded by 8 and a round
    /// hollow down to height 6. None fills the corners of its box.
    fn round_parts() -> Vec<(&'static str, Vec<Triangle>)> {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{band, cap, cap_down, counterbore};
        let disc = circle(15.0, 15.0, 15.0, 64);
        let mut cylinder = band(&disc, 10.0, &disc, 0.0);
        cylinder.extend(cap(&disc, 10.0));
        cylinder.extend(cap_down(&disc, 0.0));
        let (foot, top) = (circle(0.0, 0.0, 15.0, 48), circle(0.0, 0.0, 10.0, 48));
        let mut cone = band(&top, 8.0, &foot, 0.0);
        cone.extend(cap(&top, 8.0));
        cone.extend(cap_down(&foot, 0.0));
        // Twelve points to a corner, 48 in all, as the hollow has.
        let rounded: Vec<crate::geom::Point> = [[32.0, 22.0], [8.0, 22.0], [8.0, 8.0], [32.0, 8.0]]
            .iter()
            .enumerate()
            .flat_map(|(corner, &[cx, cy])| {
                (0..12).map(move |i| {
                    let a = (corner as f64 * 90.0 + i as f64 * 90.0 / 11.0).to_radians();
                    [cx + 8.0 * a.cos(), cy + 8.0 * a.sin()]
                })
            })
            .collect();
        let hollow = circle(20.0, 15.0, 9.0, 48);
        let mut plate = band(&rounded, 10.0, &rounded, 0.0);
        plate.extend(cap_down(&rounded, 0.0));
        plate.extend(band(&rounded, 10.0, &hollow, 10.0));
        plate.extend(band(&hollow, 10.0, &hollow, 6.0));
        plate.extend(cap(&hollow, 6.0));
        vec![("cylinder", cylinder), ("counterbore", counterbore(false)), ("cone", cone), ("rounded plate", plate)]
    }

    /// A pocket down to a round part turned by a third of a turn has
    /// its file. A round part fills no corner of the box round it, and
    /// was taken for one placed elsewhere whenever it was turned off
    /// the square: if this fails, it is refused with "Place it again",
    /// which placing it again does not mend.
    #[test]
    fn a_pocket_down_to_a_round_part_turned_off_the_square_has_its_file() {
        use crate::model::fixtures::counterbore;
        let part = counterbore(false);
        let (mut p, at) = down_placed(&part, placing(30.0, [28.0, 24.0]), 12.0, &["t-six"], to(0.0));
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = (110.0, 110.0);
        checked_round("counterbore turned 30", &p, &at, &part);
        // Handed over for where it lay before it was moved, it is still
        // refused, and said to lie elsewhere.
        let mut moved = p.clone();
        moved.design.as_mut().unwrap().models[0].at = [30.0, 24.0];
        let said = build_given(&moved, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(
            said,
            ["\"part.step\" does not match its place in the project: its lowest corner is at 28, 24, 0 mm here and at 30, 24, 0 mm in the project. Place it again."]
        );
        // And so is one whose size in the project is stale.
        let mut stale = p.clone();
        stale.design.as_mut().unwrap().models[0].size = [40.0, 38.0, 10.0];
        let said = build_given(&stale, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(
            said,
            ["\"part.step\" does not match its place in the project: it is 40 by 40 by 10 mm here and 40 by 38 by 10 mm in the project. Place it again."]
        );
    }

    /// However a round part is turned and wherever it lies, a pocket
    /// down to it has its file, in rows and in rings: the simulation
    /// says no problem of it, nothing is cut into the part, and the
    /// tool stays on the stock. The turns are not all steps of 15
    /// degrees, and go both ways round. If this fails, a round part
    /// turned is refused, or is cut where it does not lie.
    #[test]
    fn a_pocket_down_to_a_round_part_is_cut_safely_however_it_is_turned() {
        let parts = round_parts();
        let (rings, rows) = (Pattern::Offset, Pattern::Raster);
        let turns = [0.0, 7.0, 22.5, 33.3, 45.0, 61.7, 90.0, 100.0, 137.5, 180.0, 200.0, 222.2, 271.0, 301.3, 359.0, -17.9, -123.4];
        let mut cases = Vec::new();
        for (name, part) in &parts {
            for (i, &turn) in turns.iter().enumerate() {
                for (j, at) in [[28.0, 24.0], [35.411, 31.216]].into_iter().enumerate() {
                    cases.push((*name, part, turn, at, if (i + j) % 2 == 0 { rows } else { rings }));
                }
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let said = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
                scope.spawn(|| {
                    while let Some(&(name, part, turn, place, pattern)) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let what = format!("{name} turned {turn} at {place:?}, {pattern:?}");
                        let run = std::panic::catch_unwind(|| {
                            let (mut p, at) = down_placed(part, placing(turn, place), 12.0, &["t-six"], to(0.0));
                            let design = p.design.as_mut().unwrap();
                            (design.width, design.height) = (110.0, 110.0);
                            if let Task::Pocket { pattern: its, .. } = &mut p.steps[0].task {
                                *its = pattern;
                            }
                            checked_round(&what, &p, &at, part);
                        });
                        if let Err(why) = run {
                            let why = why.downcast_ref::<String>().cloned().unwrap_or_else(|| what.clone());
                            said.lock().unwrap().push(why);
                        }
                    }
                });
            }
        });
        assert_eq!(said.into_inner().unwrap(), [""; 0]);
    }

    /// A pocket started below the surface is clean alone, where the
    /// material above its start is taken as gone, and in the list with
    /// nothing cut above it the simulation says it runs into material.
    #[test]
    fn a_pocket_started_below_the_surface() {
        use crate::model::fixtures::drafted_pocket;
        let part = drafted_pocket();
        let (p, at) = down(&part, 12.0, &["t-six", "t-endmill"], ToModel { start: 3.0, ..to(0.0) });
        let alone = checked("alone", &p, &at, &part, 3.175 / 2.0, 0.0);
        // Alone, the material above its start is taken as gone over its
        // first level's area, and not over the part, whose top stands
        // above the start.
        let _ = alone;
        let mut maps = Maps::default();
        maps.keep(map_of(&p, &part)).unwrap();
        let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
        let problems: Vec<String> = t.steps[0].problems.iter().map(|q| q.message.clone()).collect();
        assert!(!problems.is_empty(), "nothing said of the material above the start");
        assert!(problems.iter().all(|q| q == "a rapid move goes through the stock"), "{problems:?}");
    }

    /// The helix the setup asks for goes down inside each level's area
    /// and above what is cleared: the file simulates with no problem,
    /// cuts nothing into the part, and goes down round arcs.
    #[test]
    fn the_helix_goes_down_inside_each_level() {
        use crate::model::fixtures::{drafted_pocket, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("drafted", drafted_pocket())] {
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                for start in [0.0, 1.5] {
                    let what = format!("{name}, {tools:?}, from {start}");
                    let (mut p, at) = down(&part, 12.0, tools, ToModel { start, ..to(0.0) });
                    p.setup.helix = true;
                    if let Some(setup) = &mut p.steps[0].setup {
                        setup.helix = true;
                    }
                    let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
                    let helix = checked(&what, &p, &at, &part, smallest / 2.0, 0.0);
                    assert!(helices_in(&helix.built.gcode) > 0, "{what}");
                    // And in the list, checked against the part.
                    let mut maps = Maps::default();
                    maps.keep(map_of(&p, &part)).unwrap();
                    let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
                    if start == 0.0 {
                        assert_eq!(t.steps[0].problems, [], "{what}");
                    }
                    assert_eq!(t.models[0].tied, None, "{what}: the pocket cuts into the part");
                    p.setup.helix = false;
                    if let Some(setup) = &mut p.steps[0].setup {
                        setup.helix = false;
                    }
                    let plain = preview_given(&p, "p", Part::Pocket, &at).unwrap();
                    assert!(helices_in(&helix.built.gcode) > helices_in(&plain.built.gcode), "{what}");
                }
            }
        }
    }

    /// A narrow tool listed before a wide one clears it all, and the wide
    /// one is left out with a warning.
    #[test]
    fn a_narrow_tool_listed_first_leaves_the_wide_one_nothing() {
        use crate::model::fixtures::plate_with_pocket;
        let part = plate_with_pocket();
        let (p, at) = down(&part, 12.0, &["t-endmill", "t-six"], to(0.0));
        let built = checked("narrow first", &p, &at, &part, 3.175 / 2.0, 0.0);
        assert_eq!(built.built.stats.tool_changes, 1);
        assert!(
            built.built.warnings.iter().any(|w| w.starts_with("\"Ø6 end mill\" finds nothing left to cut") && w.ends_with("Put larger tools first.")),
            "{:?}",
            built.built.warnings
        );
    }

    /// A pocket down to the part with `tools` on two parts' outlines: a
    /// plate with a pocket at 15, 15 and a drafted pocket at 75, 15, on
    /// a stock 135 wide; and both parts at hand.
    fn two_parts(tools: &[&str]) -> (Project, Parts) {
        use crate::model::fixtures::{drafted_pocket, plate_with_pocket};
        let (mut p, _) = down(&plate_with_pocket(), 12.0, tools, to(0.0));
        let second = crate::project::PlacedModel { id: 2, ..placing(0.0, [75.0, 15.0]) };
        let found = crate::features::features(&drafted_pocket(), &second).unwrap();
        let (low, high) = crate::model::extent(&drafted_pocket()).unwrap();
        let second = crate::project::PlacedModel { size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]], ..second };
        let design = p.design.as_mut().unwrap();
        design.width = 135.0;
        design.models.push(second.clone());
        for (i, shape) in found.iter().enumerate() {
            let id = 200 + i as u32;
            design.regions.push(crate::project::DesignRegion {
                id,
                color: None,
                layer: 1,
                outer: shape.region.outer.clone(),
                holes: shape.region.holes.clone(),
                open: false,
                feature: Some(shape.feature.clone()),
            });
            if shape.feature.kind == FeatureKind::Outline {
                p.steps[0].region_ids.push(id);
            }
        }
        p.validate().unwrap();
        let both = at_hand(&p, &plate_with_pocket()).with(2, Rc::new(crate::parts::placed(&drafted_pocket(), &second)));
        (p, both)
    }

    /// Two parts' outlines in one step are each cleared down to, neither
    /// into the other.
    #[test]
    fn two_parts_in_one_step_are_each_cleared_down_to() {
        use crate::model::fixtures::{drafted_pocket, plate_with_pocket};
        let (p, both) = two_parts(&["t-six", "t-endmill"]);
        let built = preview_given(&p, "p", Part::Pocket, &both).unwrap();
        assert_eq!(built.problems, []);
        for (model, part) in [(0, plate_with_pocket()), (1, drafted_pocket())] {
            let grid = Grid::of(&p).unwrap();
            let map = ModelMap::new(&part, &p.design.as_ref().unwrap().models[model], grid, p.base.thickness).unwrap();
            let found = held(&built.map, &map, 3.175 / 2.0, 0.0);
            assert!(found.cut < 0.05 && found.least > -0.06, "part {model}: cut {}, least {}", found.cut, found.least);
            assert!(found.most < 2.0 + 0.15, "part {model}: {} left", found.most);
        }
        // Without the second part at hand, it is refused.
        let missing = build_given(&p, "p", Part::Pocket, None, None, &at_hand(&p, &plate_with_pocket())).unwrap_err();
        assert_eq!(missing, ["The file of \"part.step\" is not read here: bring it, and generate again."]);
    }

    /// A part lifted off the stock's bottom is cleared down to, its
    /// own bottom keeping the tabs' thickness.
    #[test]
    fn a_lifted_part_is_cleared_down_to() {
        use crate::model::fixtures::{hill, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("hill", hill(30.0, 24))] {
            let lifted = crate::project::PlacedModel { lift: 1.5, ..placing(0.0, [15.0, 15.0]) };
            let (p, at) = down_placed(&part, lifted, 12.0, &["t-six", "t-endmill"], to(0.0));
            let built = checked(name, &p, &at, &part, 3.175 / 2.0, 0.0);
            // Never down to the part's own bottom, 1.5 over the stock's.
            let deepest = built.built.gcode.lines().filter_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok())).fold(0.0, f64::min);
            let skin = Setup::of(&p, &p.steps[0]).tab_thickness;
            assert!(deepest >= -(12.0 - 1.5 - skin) - 1e-3, "{name}: down to {deepest}");
        }
    }

    /// A rebate open to three sides, its waste round the part a ring
    /// that runs on down into the rebate, cleared by two tools.
    #[test]
    fn a_rebate_is_cleared_down_to_by_two_tools() {
        use crate::model::fixtures::rebate;
        let part = rebate();
        for margin in [3.5, 6.0] {
            let (mut p, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
            tie_of(&mut p, "p").margin = margin;
            let built = checked(&format!("margin {margin}"), &p, &at, &part, 3.175 / 2.0, 0.0);
            assert_eq!(built.built.stats.tool_changes, 2);
            let found = held(&built.map, &map_of(&p, &part), 3.175 / 2.0, 0.0);
            assert!(found.most < 0.62 + 0.15, "margin {margin}: {} left", found.most);
        }
    }

    /// Where the waste round the part runs off the stock, it is cut
    /// only within the stock.
    #[test]
    fn the_waste_round_the_part_is_clipped_to_the_stock() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (p, at) = down_placed(&part, placing(0.0, [2.0, 15.0]), 12.0, &["t-six", "t-endmill"], to(0.0));
        assert!(tie_of(&mut p.clone(), "p").margin > 2.0);
        checked("at the edge", &p, &at, &part, 3.175 / 2.0, 0.0);
    }

    /// The kept file is made again when a number of the pocket down to
    /// the part changes, and only then.
    #[test]
    fn a_change_of_its_numbers_makes_it_again() {
        use crate::model::fixtures::plate_with_pocket;
        use crate::timeline::{timeline_given, Cache};
        let (p, at) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        let mut cache = Cache::default();
        timeline_given(&p, &mut cache, None, &at).unwrap();
        timeline_given(&p, &mut cache, None, &at).unwrap();
        assert_eq!(cache.redone, 0);
        for change in [to(0.3), ToModel { start: 1.0, ..to(0.0) }, ToModel { deepest: Some(3.0), ..to(0.0) }] {
            let mut q = p.clone();
            tie_of(&mut q, "p").to_model = Some(change.clone());
            timeline_given(&q, &mut cache, None, &at).unwrap();
            assert_eq!(cache.redone, 1, "{change:?}");
        }
    }

    /// A part not at hand is refused.
    #[test]
    fn what_it_refuses() {
        use crate::model::fixtures::plate_with_pocket;
        let (p, _) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        assert_eq!(
            build_given(&p, "p", Part::Pocket, None, None, &Parts::none()).unwrap_err(),
            ["The file of \"part.step\" is not read here: bring it, and generate again."]
        );
        // A part whose size in the project has gone stale is said not to
        // match, and how: bringing its file again would not help.
        let (mut p, at) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        p.design.as_mut().unwrap().models[0].size = [30.0, 40.0, 10.0];
        assert_eq!(
            build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err(),
            ["\"part.step\" does not match its place in the project: it is 40 by 30 by 10 mm here and 30 by 40 by 10 mm in the project. Place it again."]
        );
    }

    /// `p`, its pocket named "Wide", with a second step after it on the
    /// same outline with the narrow end mill alone, set to clear only
    /// what is left or not; both cut in `pattern`.
    pub(super) fn then_narrow(p: &Project, rest: bool, pattern: Pattern) -> Project {
        let mut q = p.clone();
        q.steps[0].name = "Wide".into();
        let mut second = q.steps[0].clone();
        second.id = "q".into();
        second.name = "Narrow".into();
        if let Task::Pocket { clearing_tool_ids, rest: left, .. } = &mut second.task {
            *clearing_tool_ids = vec!["t-endmill".into()];
            *left = rest;
        }
        q.steps.push(second);
        for step in &mut q.steps {
            if let Task::Pocket { pattern: its, .. } = &mut step.task {
                *its = pattern;
            }
        }
        q.validate().unwrap();
        q
    }

    /// The list taken through `q` with `part` checked: no step has an
    /// error or a problem, and nothing is cut into the part.
    fn listed_clean(what: &str, q: &Project, part: &[Triangle], at: &Parts) -> crate::timeline::Timeline {
        let mut maps = Maps::default();
        maps.keep(map_of(q, part)).unwrap();
        let t = crate::timeline::timeline_given(q, &mut crate::timeline::Cache::default(), Some(&maps), at).unwrap();
        for step in &t.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{what}: {}", step.step_id);
            assert_eq!(step.problems, [], "{what}: {}", step.step_id);
        }
        assert_eq!(t.models[0].tied, None, "{what}: the pocket cuts into the part");
        t
    }

    /// The file of `step` as the list made it.
    fn listed(t: &crate::timeline::Timeline, step: &str) -> Built {
        let went = t.steps.iter().find(|s| s.step_id == step).unwrap();
        went.part.as_ref().unwrap().as_ref().clone().unwrap()
    }

    /// `built` run on a copy of `stock`: the stock after it, and what
    /// the simulation found.
    fn run_on(stock: &HeightMap, built: &Built) -> (HeightMap, Vec<crate::sim::SimProblem>, crate::sim::Feeding) {
        let mut map = stock.clone();
        let tools: HashMap<u32, Tool> = built.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
        let thickness = built.stock.thickness + built.stock.through;
        let (problems, feeding) = crate::sim::simulate_segments_timed(&mut map, &built.interpreted.segments, &tools, thickness);
        (map, problems, feeding)
    }

    const AFTER_WIDE: &str = "Run this after \"Wide\" is done: it takes away material this file counts on being gone.";

    /// A narrow end mill set to clear only what is left, after a wide
    /// one down to the part on the same outline, on parts with a fillet,
    /// drafted walls and a hill, in rings and in rows: neither file has a
    /// problem in the list, nor the narrow one's run by itself, which
    /// names the wide step; the narrow one takes less than half the time
    /// it takes set to clear everything, cuts nothing into the part,
    /// leaves no more on it than that one does but for what is thinner
    /// than two cells, and cuts only near where it takes material off.
    /// If this fails, a pocket down to the part set to what is left goes
    /// through material it takes for gone, over what is gone, or leaves
    /// what it should take.
    #[test]
    fn only_what_is_left_is_cleared_after_a_wide_step() {
        use crate::model::fixtures::{drafted_pocket, hill, pocket_with_fillet};
        let radius = 3.175 / 2.0;
        for (name, part) in [("fillet", pocket_with_fillet()), ("drafted", drafted_pocket()), ("hill", hill(30.0, 24))] {
            for pattern in [Pattern::Offset, Pattern::Raster] {
                let what = format!("{name}, {pattern:?}");
                let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
                let rest = then_narrow(&p, true, pattern);
                let plain = then_narrow(&p, false, pattern);
                let t = listed_clean(&what, &rest, &part, &at);
                listed_clean(&format!("{what}, everything"), &plain, &part, &at);
                let narrow = listed(&t, "q");
                assert_eq!(narrow.stats.tool_changes, 1, "{what}");
                assert!(narrow.notes.contains(&rest_thin(t.simulated_cell)), "{what}: {:?}", narrow.notes);
                assert!(narrow.before.contains(&AFTER_WIDE.to_string()), "{what}: {:?}", narrow.before);
                assert!(!narrow.warnings.iter().any(|w| w == REST_NOT_KNOWN), "{what}");
                // Its file run by itself.
                let alone = crate::timeline::listed_part_given(&rest, "q", &mut crate::timeline::Cache::default(), &at).unwrap().unwrap();
                assert_eq!(alone.gcode, narrow.gcode, "{what}");
                let alone = preview_built(alone);
                assert_eq!(alone.problems, [], "{what}: alone");
                // Against the same step clearing everything.
                let every = build_given(&plain, "q", Part::Pocket, None, None, &at).unwrap();
                let (now, was) = (narrow.stats.minutes, every.stats.minutes);
                eprintln!("{what}: the narrow step {now:.2} min set to what is left, {was:.2} min clearing everything");
                assert!(now < 0.5 * was, "{what}: {now:.2} min set to what is left, {was:.2} min clearing everything");
                // The stock after both, at the simulation's cells.
                let first = preview_given(&rest, "p", Part::Pocket, &at).unwrap().map;
                let (after, problems, feeding) = run_on(&first, &narrow);
                assert_eq!(problems, [], "{what}");
                let (after_every, _, feeding_every) = run_on(&first, &every);
                eprintln!(
                    "{what}: in the air {:.2} of {:.2} min set to what is left, {:.2} of {:.2} clearing everything",
                    feeding.air, feeding.minutes, feeding_every.air, feeding_every.minutes
                );
                let model = map_of(&rest, &part);
                let found = held(&after, &model, radius, 0.0);
                assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
                assert!(found.least > -0.06, "{what}: {} below the part", found.least);
                let plainly = held(&after_every, &model, radius, 0.0);
                assert!(found.most < plainly.most + 0.05, "{what}: {} left, {} clearing everything", found.most, plainly.most);
                // Cell by cell, no higher than clearing everything leaves
                // it within two cells.
                let (nx, ny) = (after.nx, after.ny);
                let mut higher = 0;
                for iy in 0..ny {
                    for ix in 0..nx {
                        let z = after.at(ix, iy);
                        let mut top = f32::NEG_INFINITY;
                        for jy in iy.saturating_sub(2)..(iy + 3).min(ny) {
                            for jx in ix.saturating_sub(2)..(ix + 3).min(nx) {
                                top = top.max(after_every.at(jx, jy));
                            }
                        }
                        higher += usize::from(z > top + 0.05);
                    }
                }
                assert_eq!(higher, 0, "{what}: {higher} cells stand higher than clearing everything leaves them");
                // Where it cuts at a feed, it takes material off near by.
                let cell = after.cell;
                let took: Vec<bool> = first.z.iter().zip(&after.z).map(|(a, b)| a - b > 0.01).collect();
                let near = ((radius + 1.0) / cell).ceil() as isize;
                let mut far = Vec::new();
                for s in narrow.interpreted.segments.iter().filter(|s| !s.rapid && s.to[2] < -0.01) {
                    let (cx, cy) = ((s.to[0] / cell - 0.5).round() as isize, (s.to[1] / cell - 0.5).round() as isize);
                    let any = (-near..=near).any(|dy| {
                        (-near..=near).any(|dx| {
                            let (x, y) = (cx + dx, cy + dy);
                            (dx * dx + dy * dy) <= near * near
                                && x >= 0
                                && y >= 0
                                && (x as usize) < nx
                                && (y as usize) < ny
                                && took[y as usize * nx + x as usize]
                        })
                    });
                    if !any {
                        far.push(s.to);
                    }
                }
                assert!(far.is_empty(), "{what}: {} moves at a feed far from what it takes off, the first at {:?}", far.len(), far.first());
            }
        }
    }

    /// Not given the stock, it clears all its levels as without the
    /// tick, and says the stock is not known.
    #[test]
    fn only_what_is_left_without_the_stock_clears_everything() {
        use crate::model::fixtures::pocket_with_fillet;
        let (p, at) = down(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
        let rest = then_narrow(&p, true, Pattern::Offset);
        let plain = then_narrow(&p, false, Pattern::Offset);
        let built = build_given(&rest, "q", Part::Pocket, None, None, &at).unwrap();
        assert!(built.warnings.contains(&REST_NOT_KNOWN.to_string()), "{:?}", built.warnings);
        let every = build_given(&plain, "q", Part::Pocket, None, None, &at).unwrap();
        assert_eq!(built.gcode, every.gcode);
        assert!(!every.warnings.contains(&REST_NOT_KNOWN.to_string()));
        assert_eq!(built.gone, every.gone);
    }

    /// A second step that is the first again, set to what is left, finds
    /// nothing left: no tool, no move, and it says so, with no error.
    #[test]
    fn only_what_is_left_after_the_same_step_cuts_nothing() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        p.steps[0].name = "Wide".into();
        let mut again = p.steps[0].clone();
        again.id = "q".into();
        again.name = "Again".into();
        if let Task::Pocket { rest, .. } = &mut again.task {
            *rest = true;
        }
        p.steps.push(again);
        p.validate().unwrap();
        let t = listed_clean("again", &p, &part, &at);
        let built = listed(&t, "q");
        assert!(built.program.tools.is_empty(), "{:?}", built.program.tools);
        assert!(built.interpreted.segments.iter().all(|s| s.rapid || s.to[2] >= 0.0), "it cuts");
        assert_eq!(built.stats.cutting_length, 0.0);
        assert_eq!(built.warnings, [rest_nothing_left(t.simulated_cell)]);
        assert!(!built.before.iter().any(|b| b.starts_with("Run this after")), "{:?}", built.before);
        // The tools of a step that clears everything are said not used
        // after the steps before, without asking for larger tools first.
        let mut two = p.clone();
        if let Task::Pocket { clearing_tool_ids, .. } = &mut two.steps[1].task {
            *clearing_tool_ids = vec!["t-endmill".into(), "t-six".into()];
        }
        let t = listed_clean("narrow, then wide", &two, &part, &at);
        let built = listed(&t, "q");
        assert_eq!(built.stats.tool_changes, 1);
        assert!(
            built.warnings.contains(&"\"Ø6 end mill\" finds nothing left to cut in the pocket after the steps before and the tools before it, so it is not used.".to_string()),
            "{:?}",
            built.warnings
        );
    }

    /// A round plate of radius 20, 10 thick, with a countersink from
    /// radius 9 at its top down to radius 6 at height 7, and a hole of
    /// radius 6 on down to height 2: a 6 mm end mill clears the hole
    /// whole, and leaves steps on the countersink's slope alone.
    fn countersunk() -> Vec<Triangle> {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{band, cap, cap_down};
        let n = 64;
        let (plate, rim, hole) = (circle(0.0, 0.0, 20.0, n), circle(0.0, 0.0, 9.0, n), circle(0.0, 0.0, 6.0, n));
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &rim, 10.0));
        part.extend(band(&rim, 10.0, &hole, 7.0));
        part.extend(band(&hole, 7.0, &hole, 2.0));
        part.extend(cap(&hole, 2.0));
        part.extend(cap_down(&plate, 0.0));
        part
    }

    /// A narrow end mill too short for the hole of [`countersunk`], but
    /// long enough for the steps a wide one leaves on the countersink,
    /// is refused clearing everything and used set to what is left; and
    /// the list after it finds no problem. If this fails, a tool set to
    /// what is left is held to levels it does not cut.
    #[test]
    fn only_what_is_left_holds_a_tool_to_where_it_really_cuts() {
        let part = countersunk();
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        for rest in [false, true] {
            let mut q = then_narrow(&p, rest, Pattern::Offset);
            q.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(7.0);
            let mut maps = Maps::default();
            maps.keep(map_of(&q, &part)).unwrap();
            let t = crate::timeline::timeline_given(&q, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
            let errors = &t.steps[1].errors;
            if rest {
                assert_eq!(errors, &Vec::<String>::new());
                assert_eq!(t.steps[1].problems, []);
                assert_eq!(t.models[0].tied, None, "the pocket cuts into the part");
                let built = listed(&t, "q");
                assert_eq!(built.stats.tool_changes, 1);
                let deepest = built.interpreted.segments.iter().map(|s| s.to[2]).fold(0.0, f64::min);
                assert!(deepest > -7.0, "down to {deepest}");
            } else {
                assert_eq!(
                    errors,
                    &["The cut goes 10 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 7 mm long.".to_string()]
                );
            }
        }
    }

    /// One set to what is left started below the surface is clean in
    /// the list and run by itself.
    #[test]
    fn only_what_is_left_from_a_start_below_the_surface() {
        use crate::model::fixtures::drafted_pocket;
        let part = drafted_pocket();
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        let mut q = then_narrow(&p, true, Pattern::Offset);
        tie_of(&mut q, "q").to_model = Some(ToModel { start: 3.0, deepest: Some(7.0), ..to(0.0) });
        q.validate().unwrap();
        let t = listed_clean("from 3", &q, &part, &at);
        let built = listed(&t, "q");
        assert!(built.stats.tool_changes == 1, "{:?}", built.warnings);
        let deepest = built.interpreted.segments.iter().map(|s| s.to[2]).fold(0.0, f64::min);
        assert!(deepest >= -7.0 - 1e-6, "down to {deepest}");
        let alone = crate::timeline::listed_part_given(&q, "q", &mut crate::timeline::Cache::default(), &at).unwrap().unwrap();
        assert_eq!(preview_built(alone).problems, []);
    }

    /// The step above suppressed, the list makes the one set to what is
    /// left again, on the fresh stock: it then clears everything, as
    /// without the tick, and names no step. If this fails, its kept file
    /// hangs on a stock that is no longer there.
    #[test]
    fn only_what_is_left_is_made_again_when_the_step_above_changes() {
        use crate::model::fixtures::pocket_with_fillet;
        let (p, at) = down(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
        let mut rest = then_narrow(&p, true, Pattern::Offset);
        let mut cache = crate::timeline::Cache::default();
        let after = crate::timeline::timeline_given(&rest, &mut cache, None, &at).unwrap();
        let after = listed(&after, "q");
        assert!(after.before.contains(&AFTER_WIDE.to_string()));
        rest.steps[0].suppressed = true;
        let alone = crate::timeline::timeline_given(&rest, &mut cache, None, &at).unwrap();
        assert_eq!(alone.steps[1].errors, Vec::<String>::new());
        let alone = listed(&alone, "q");
        assert_ne!(alone.gcode, after.gcode);
        let every = build_given(&then_narrow(&p, false, Pattern::Offset), "q", Part::Pocket, None, None, &at).unwrap();
        assert_eq!(alone.gcode, every.gcode);
        assert!(!alone.before.iter().any(|b| b.starts_with("Run this after")), "{:?}", alone.before);
        assert_eq!(alone.gone, None);
    }

    /// Of a step set to what is left, one end mill too wide to fit
    /// anywhere and one that finds nothing left: no tool, no move, and
    /// both are said, the wide one as too wide. If this fails, such a
    /// step is refused as too wide.
    #[test]
    fn only_what_is_left_with_a_tool_too_wide_and_one_with_nothing_left() {
        use crate::model::fixtures::pocket_with_fillet;
        let (mut p, at) = down(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
        let mut huge = p.tools.iter().find(|t| t.id == "t-six").unwrap().clone();
        (huge.id, huge.name, huge.diameter) = ("t-huge".into(), "Ø80 end mill".into(), 80.0);
        p.tools.push(huge);
        let mut q = then_narrow(&p, true, Pattern::Offset);
        if let Task::Pocket { clearing_tool_ids, .. } = &mut q.steps[1].task {
            *clearing_tool_ids = vec!["t-huge".into(), "t-six".into()];
        }
        let t = crate::timeline::timeline_given(&q, &mut crate::timeline::Cache::default(), None, &at).unwrap();
        assert_eq!(t.steps[1].errors, Vec::<String>::new());
        let built = listed(&t, "q");
        assert!(built.program.tools.is_empty());
        assert_eq!(built.stats.cutting_length, 0.0);
        assert_eq!(
            built.warnings,
            [
                "\"Ø80 end mill\" (80 mm) is too wide to fit anywhere in the pocket, so it is not used.".to_string(),
                rest_nothing_left(t.simulated_cell)
            ]
        );
    }

    /// Two parts' outlines in one step set to what is left, after a wide
    /// step on both: each is cleared of what is left, with no problem in
    /// the list or run by itself. If this fails, what is left of one
    /// outline is taken for the other's.
    #[test]
    fn only_what_is_left_on_two_parts_in_one_step() {
        let (p, both) = two_parts(&["t-six"]);
        let q = then_narrow(&p, true, Pattern::Offset);
        let t = crate::timeline::timeline_given(&q, &mut crate::timeline::Cache::default(), None, &both).unwrap();
        for step in &t.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        let narrow = listed(&t, "q");
        assert!(narrow.before.contains(&AFTER_WIDE.to_string()), "{:?}", narrow.before);
        // It cuts in both: the first part lies left of x = 60, the second
        // right of x = 70.
        let cuts = |s: &&crate::gcode::Segment| !s.rapid && s.to[2] < -0.01;
        let segments = &narrow.interpreted.segments;
        assert!(segments.iter().filter(cuts).any(|s| s.to[0] < 60.0));
        assert!(segments.iter().filter(cuts).any(|s| s.to[0] > 70.0));
        let every = build_given(&then_narrow(&p, false, Pattern::Offset), "q", Part::Pocket, None, None, &both).unwrap();
        assert!(narrow.stats.minutes < 0.5 * every.stats.minutes, "{} of {}", narrow.stats.minutes, every.stats.minutes);
        let alone = crate::timeline::listed_part_given(&q, "q", &mut crate::timeline::Cache::default(), &both).unwrap().unwrap();
        assert_eq!(preview_built(alone).problems, []);
    }

    /// Whether a part's outline is open to the side is known from the
    /// plan, at the pocket's first level: asking for the areas there again,
    /// as the build does for the material gone before it, says nothing
    /// new. If this fails, a step may warn of Clear round the part from a
    /// level no tool of it cuts.
    #[test]
    fn whether_an_outline_is_open_is_known_from_the_plan() {
        use crate::model::fixtures::{plate_with_pocket, rebate};
        for (part, start) in [(rebate(), 0.0), (rebate(), 1.0), (plate_with_pocket(), 0.0)] {
            let (p, at) = down(&part, 12.0, &["t-six"], ToModel { start, ..to(0.0) });
            let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
            let tm = p.steps[0].from_model.as_ref().unwrap().to_model.clone().unwrap();
            let (mut plan, _, _) = down_to_the_part_plan(&p, &p.steps[0], &cuts, &at, &tm).ok().unwrap();
            for part in &mut plan {
                let was = part.open;
                part.kept(start + 1e-4);
                assert_eq!(part.open, was, "from {start}");
            }
        }
    }

    /// A tool whose stepdown would make more levels than are made is
    /// refused at once, in words that name it: if this fails, a mistyped
    /// stepdown looks like a hang.
    #[test]
    fn a_tool_with_too_many_levels_is_refused_at_once() {
        use crate::model::fixtures::plate_with_pocket;
        let part = plate_with_pocket();
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        let with_stepdown = |stepdown: f64| {
            let mut q = p.clone();
            for c in &mut q.tools.iter_mut().find(|t| t.id == "t-six").unwrap().cutting {
                c.stepdown = stepdown;
            }
            q
        };
        let model = crate::parts::placed(&part, &p.design.as_ref().unwrap().models[0]);
        let levels = crate::levels::Levels::new(
            &model,
            crate::levels::Clearing { thickness: 12.0, allowance: 0.0, start: 0.0, deepest: None, margin: 6.0, skin: Setup::of(&p, &p.steps[0]).tab_thickness },
        );
        let deepest = *levels.depths(1.0).last().unwrap();
        let at_most = (1..2000).map(|k| deepest / k as f64).find(|&s| levels.depths(s).len() == MOST_LEVELS).unwrap();
        let past = (1..2000).map(|k| deepest / k as f64).find(|&s| levels.depths(s).len() == MOST_LEVELS + 1).unwrap();
        let built = build_given(&with_stepdown(at_most), "p", Part::Pocket, None, None, &at).unwrap();
        assert!(note_of_built(&built).contains(&format!("{MOST_LEVELS} levels")), "{:?}", built.notes);
        for (stepdown, count) in [(past, MOST_LEVELS + 1), (0.001, levels.depths(0.001).len())] {
            let started = std::time::Instant::now();
            let refused = build_given(&with_stepdown(stepdown), "p", Part::Pocket, None, None, &at).unwrap_err();
            assert!(started.elapsed().as_secs_f64() < 2.0, "{:?}", started.elapsed());
            assert_eq!(
                refused,
                [format!(
                    "\"Ø6 end mill\" would go down in {count} levels at a stepdown of {} mm: at most 500 are made. Give it a larger stepdown.",
                    num(stepdown)
                )]
            );
        }
    }

    fn note_of_built(built: &Built) -> &str {
        built.notes.iter().find(|n| n.starts_with("Cleared down to the part in")).unwrap()
    }

    /// The row and the build agree on the last level over a lifted part
    /// whose surface runs down to its bottom, at a tab thickness of 0
    /// and of a hundredth: if this fails, a later step starts on a floor
    /// the pocket stopped above, or the row says a depth it never cuts.
    #[test]
    fn the_row_and_the_build_agree_on_the_last_level_with_thin_tabs() {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{band, cap, plate_below};
        // A plate 40 by 30 by 10 with a pocket whose floor is 0.005 over
        // the plate's bottom, lifted 1.5 off the stock's.
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        let pocket = rect(10.0, 8.0, 30.0, 22.0);
        let mut part = plate_below(&plate);
        for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 8.0], [0.0, 22.0, 40.0, 30.0], [0.0, 8.0, 10.0, 22.0], [30.0, 8.0, 40.0, 22.0]] {
            part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        }
        part.extend(band(&pocket, 10.0, &pocket, 0.005));
        part.extend(cap(&pocket, 0.005));
        for tabs in [0.0, 0.01, 1.0] {
            let lifted = crate::project::PlacedModel { lift: 1.5, ..placing(0.0, [15.0, 15.0]) };
            let (mut p, at) = down_placed(&part, lifted, 12.0, &["t-six"], to(0.0));
            p.setup.tab_thickness = tabs;
            p.steps[0].setup = None;
            let row = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].depth.unwrap();
            let built = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
            let lowest = built.gcode.lines().filter_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok())).fold(0.0, f64::min);
            assert!((row + lowest).abs() < 0.002, "tabs {tabs}: the row says {row}, the build cuts to {}", -lowest);
            // Down to the floor where the tabs are thinner than what is
            // under it, else the tabs' thickness over the part's bottom.
            let floor = 12.0 - (1.5 + 0.005f64).max(1.5 + tabs);
            assert!((row - floor).abs() < 1e-6, "tabs {tabs}: {row}");
        }
    }

    /// A part as large as the stock, its foot on the stock's edges: in
    /// each corner the first tool leaves what its round end cannot
    /// reach, and the smaller tool after it takes what it can of that.
    #[test]
    fn the_stocks_corners_are_cleared_as_far_as_the_tools_reach() {
        use crate::model::fixtures::hill;
        let part = hill(30.0, 24);
        // What stands at the stock's full height in its lower left corner, mm².
        let corner = |tools: &[&str]| {
            let (mut p, at) = down_placed(&part, placing(0.0, [0.0, 0.0]), 12.0, tools, to(0.0));
            let design = p.design.as_mut().unwrap();
            (design.width, design.height) = (30.0, 30.0);
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
            assert_eq!(alone.problems, [], "{tools:?}");
            let map = &alone.map;
            let reach = (5.0 / map.cell) as usize;
            let mut standing = 0usize;
            for iy in 0..reach.min(map.ny) {
                for ix in 0..reach.min(map.nx) {
                    // Heights from the stock's top, 0 where nothing is cut.
                    if map.z[iy * map.nx + ix] as f64 > -0.01 {
                        standing += 1;
                    }
                }
            }
            standing as f64 * map.cell * map.cell
        };
        let (six, both) = (corner(&["t-six"]), corner(&["t-six", "t-endmill"]));
        let rounding = |r: f64| r * r * (1.0 - std::f64::consts::FRAC_PI_4);
        eprintln!("corner: {six:.3} mm² after the 6 mm tool, {both:.3} after the 3.175 mm one");
        assert!((six - rounding(3.0)).abs() < 0.3, "{six}");
        assert!((both - rounding(3.175 / 2.0)).abs() < 0.2, "{both}");
    }

    /// The row's stand-in for the last level, worked out from the shapes
    /// alone, is never deeper than the last level the build cuts by more
    /// than a hundredth.
    #[test]
    fn the_rows_last_level_is_never_deeper_than_the_builds() {
        use crate::model::fixtures::{counterbore, drafted_pocket, hill, plate_with_pocket, pocket_with_fillet, rebate};
        for (name, part) in [
            ("plate", plate_with_pocket()),
            ("fillet", pocket_with_fillet()),
            ("drafted", drafted_pocket()),
            ("hill", hill(30.0, 24)),
            ("counterbore", counterbore(true)),
            ("rebate", rebate()),
            ("two hollows", two_hollows()),
            ("dome", dome()),
        ] {
            for (allowance, deepest) in [(0.0, None), (0.4, None), (0.0, Some(5.0)), (1.0, Some(7.5))] {
                let (p, _) = down(&part, 12.0, &["t-six"], ToModel { allowance, deepest, ..ToModel::default() });
                let step = &p.steps[0];
                let row = crate::heights::shape_cuts(&p, step).unwrap()[0].depth.unwrap();
                let model = crate::parts::placed(&part, &p.design.as_ref().unwrap().models[0]);
                let levels = crate::levels::Levels::new(
                    &model,
                    crate::levels::Clearing {
                        thickness: 12.0,
                        allowance,
                        start: 0.0,
                        deepest,
                        margin: 6.0,
                        skin: Setup::of(&p, step).tab_thickness,
                    },
                );
                let last = *levels.depths(1.0).last().unwrap();
                assert!(row <= last + 0.011, "{name} {allowance} {deepest:?}: the row says {row}, the build cuts to {last}");
            }
        }
    }

    /// Where the part is open to the side and Clear round the part is
    /// narrower than the smallest tool's radius, today's warning says so.
    #[test]
    fn a_ring_narrower_than_the_tool_is_warned_of() {
        use crate::model::fixtures::rebate;
        let (mut p, at) = down(&rebate(), 12.0, &["t-six"], to(0.0));
        let said = |p: &Project| build_given(p, "p", Part::Pocket, None, None, &at).unwrap().warnings;
        assert!(!said(&p).iter().any(|w| w.contains("Clear round the part is only")), "{:?}", said(&p));
        tie_of(&mut p, "p").margin = 2.0;
        let warnings = said(&p);
        assert!(
            warnings.iter().any(|w| w.starts_with("The radius of \"Ø6 end mill\" is 3 mm, and Clear round the part is only 2 mm at shape")),
            "{warnings:?}"
        );
    }

    /// As [`down`], the part's shapes read with its faces, flat each as
    /// [`crate::edges::plane_faces`] makes them, and the pocket held to
    /// its sloped or curved faces in place of its outline: the project,
    /// the part at hand, the faces' ids and the outline's.
    pub(super) fn on_faces(part: &[Triangle], thickness: f64, tools: &[&str], to_model: ToModel) -> (Project, Parts, Vec<u32>, u32) {
        on_faces_read(part, &crate::edges::plane_faces(part), thickness, tools, to_model)
    }

    /// As [`on_faces`], with the part's faces as `faces` says.
    fn on_faces_read(
        part: &[Triangle],
        faces: &[crate::holes::PartFace],
        thickness: f64,
        tools: &[&str],
        to_model: ToModel,
    ) -> (Project, Parts, Vec<u32>, u32) {
        on_faces_placed(part, faces, placing(0.0, [15.0, 15.0]), STOCK, thickness, tools, to_model)
    }

    /// As [`on_faces_read`], the part placed as `placed` says in a stock
    /// of `stock`.
    fn on_faces_placed(
        part: &[Triangle],
        faces: &[crate::holes::PartFace],
        placed: crate::project::PlacedModel,
        stock: (f64, f64),
        thickness: f64,
        tools: &[&str],
        to_model: ToModel,
    ) -> (Project, Parts, Vec<u32>, u32) {
        let mut p = on_a_part(Vec::new());
        p.base.thickness = thickness;
        let (low, high) = crate::model::extent(part).unwrap();
        let placed = crate::project::PlacedModel {
            id: 1,
            size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
            ..placed
        };
        let found = crate::features::features_with(part, Some(faces), &placed).unwrap().shapes;
        let mut p = with_found(p, placed, &found);
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = stock;
        let of = |kind: FeatureKind| -> Vec<u32> {
            (0..found.len()).filter(|&i| found[i].feature.kind == kind).map(|i| 100 + i as u32).collect()
        };
        let (surfaces, outlines) = (of(FeatureKind::Surface), of(FeatureKind::Outline));
        assert!(!surfaces.is_empty() && outlines.len() == 1, "{:?}", found.iter().map(|f| &f.feature.key).collect::<Vec<_>>());
        p.steps = vec![tied_pocket("p", surfaces.clone(), tools)];
        tie_of(&mut p, "p").to_model = Some(to_model);
        p.validate().unwrap();
        let parts = at_hand(&p, part);
        (p, parts, surfaces, outlines[0])
    }

    /// The places of the tool's tip at the end of each move that cuts
    /// below the stock's top, x, y and z.
    fn cutting(built: &Built) -> Vec<[f64; 3]> {
        built.interpreted.segments.iter().filter(|s| !s.rapid && s.to[2] < -1e-3).map(|s| s.to).collect()
    }

    /// A pocket held to the fillet round a pocket's floor, with one tool
    /// and two, with an allowance and without: simulated, no problem;
    /// nothing cut into the part, the allowance left; every move that
    /// cuts stands within the fillet grown by the widest tool; the stock
    /// far from the fillet is as it was, and it takes less time than the
    /// pocket on the part's outline, which clears the whole part. If
    /// this fails, a pocket held to a face clears where it was not asked
    /// to, or cuts into the part beside it.
    #[test]
    fn a_pocket_held_to_a_fillet_clears_beside_it_and_not_across_the_part() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
            for allowance in [0.0, 0.3] {
                let what = format!("{tools:?}, {allowance}");
                let (p, at, faces, outline) = on_faces(&part, 12.0, tools, to(allowance));
                assert_eq!(faces.len(), 1, "{what}");
                let started = std::time::Instant::now();
                let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                let took = started.elapsed();
                assert_eq!(alone.problems, [], "{what}");
                assert_eq!(alone.built.stats.tool_changes as usize, tools.len(), "{what}");
                let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
                let found = held(&alone.map, &map_of(&p, &part), smallest / 2.0, allowance);
                assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
                assert!(found.least > allowance - 0.06, "{what}: only {} left", found.least);
                // Where it cuts: within the fillet grown by 6, and never
                // below its lowest point less the allowance.
                let design = p.design.as_ref().unwrap();
                let bound = offset(&union(&design.placed_regions(&faces)), 6.0 + 0.01);
                let moves = cutting(&alone.built);
                assert!(!moves.is_empty(), "{what}");
                for m in &moves {
                    assert!(bound.iter().any(|r| r.contains([m[0], m[1]])), "{what}: the tool at {m:?}");
                    assert!(m[2] > -(12.0 - 6.0 - allowance) - 1e-6, "{what}: the tool at {m:?}");
                }
                // The row says the depth it goes down to.
                let row = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].depth.unwrap();
                let lowest = moves.iter().map(|m| m[2]).fold(f64::INFINITY, f64::min);
                assert!((row - (6.0 - allowance)).abs() < 1e-9 && (lowest + row).abs() < 1e-6, "{what}: the row says {row}, the file goes to {lowest}");
                // The plate's top far from the fillet, at its corners, is
                // not touched; over the pocket it is cleared.
                let cell = alone.map.cell;
                let at_xy = |x: f64, y: f64| alone.map.at((x / cell) as usize, (y / cell) as usize);
                for (x, y) in [(16.0, 16.0), (54.0, 16.0), (16.0, 44.0), (54.0, 44.0)] {
                    assert_eq!(at_xy(x, y), 0.0, "{what}: at {x}, {y}");
                }
                assert!(at_xy(35.0, 30.0) < -5.0, "{what}: {}", at_xy(35.0, 30.0));
                // Against the pocket on the outline.
                let mut whole = p.clone();
                whole.steps[0].region_ids = vec![outline];
                let every = build_given(&whole, "p", Part::Pocket, None, None, &at).unwrap();
                eprintln!(
                    "fillet {what}: {} ms, {:.2} min held to the fillet, {:.2} min on the outline, cut {:.3}, least {:.3}",
                    took.as_millis(),
                    alone.built.stats.minutes,
                    every.stats.minutes,
                    found.cut,
                    found.least
                );
                assert!(alone.built.stats.minutes < every.stats.minutes, "{what}");
                assert!(alone.built.notes.iter().any(|n| n.starts_with("Cleared down to the part in")), "{what}: {:?}", alone.built.notes);
            }
        }
    }

    /// The same on a dome whose surface runs down to its bottom, and on
    /// a pocket with drafted walls: nothing cut into the part, no problem.
    #[test]
    fn a_pocket_held_to_a_dome_or_drafted_walls_cuts_nothing_into_the_part() {
        use crate::model::fixtures::drafted_pocket;
        for (name, part) in [("dome", dome()), ("drafted", drafted_pocket())] {
            // The dome is one curved face, as its file has it, not a
            // face for each flat triangle: rings of these all round, of
            // one slope, would be bevels.
            let faces = if name == "dome" {
                let mut faces = crate::edges::plane_faces(&part);
                let bottom = faces.pop().unwrap();
                vec![
                    crate::holes::PartFace {
                        kind: crate::holes::FaceKind::Other,
                        first: 0,
                        count: bottom.first,
                        normal: None,
                        ..bottom.clone()
                    },
                    bottom,
                ]
            } else {
                crate::edges::plane_faces(&part)
            };
            let (p, at, faces, _) = on_faces_read(&part, &faces, 12.0, &["t-six", "t-endmill"], to(0.0));
            assert_eq!(faces.len(), 1, "{name}");
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(alone.problems, [], "{name}");
            let found = held(&alone.map, &map_of(&p, &part), 3.175 / 2.0, 0.0);
            assert!(found.cut < 0.05, "{name}: cut {} into the part", found.cut);
            assert!(found.least > -0.06, "{name}: {}", found.least);
            assert!(!cutting(&alone.built).is_empty(), "{name}");
        }
    }

    /// A face whose own outline is in the step too adds nothing: the
    /// file is the outline's alone, byte for byte. If this fails, a part
    /// cleared whole is cleared again round its faces.
    #[test]
    fn a_face_with_its_own_outline_adds_nothing() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, faces, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        p.steps[0].region_ids = vec![outline];
        let alone = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
        for ids in [vec![outline, faces[0]], vec![faces[0], outline]] {
            p.steps[0].region_ids = ids.clone();
            let both = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
            assert_eq!(both.gcode, alone.gcode, "{ids:?}");
            assert_eq!(both.warnings, alone.warnings, "{ids:?}");
        }
    }

    /// Its start and its deepest are kept to: no move cuts above the
    /// start's first level nor below the deepest.
    #[test]
    fn a_pocket_held_to_a_face_keeps_to_its_start_and_its_deepest() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (p, at, _, _) = on_faces(&part, 12.0, &["t-six"], ToModel { start: 2.0, deepest: Some(5.0), ..to(0.0) });
        let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
        let moves = cutting(&alone.built);
        assert!(!moves.is_empty());
        let lowest = moves.iter().map(|m| m[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 5.0).abs() < 1e-6, "{lowest}");
        // It counts on the wood above its start being gone, and says so.
        assert!(!alone.built.before.is_empty(), "{:?}", alone.built);
        let highest = moves.iter().map(|m| m[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!(highest < -2.0 + 1e-6, "{highest}");
    }

    /// Started below the face's lowest point, it has nothing to cut: the
    /// step is refused in the words of the row. With the outline too,
    /// only the outline is spoken of.
    #[test]
    fn a_face_with_nothing_to_cut_is_refused() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, faces, outline) = on_faces(&part, 12.0, &["t-six"], ToModel { start: 7.0, ..to(0.0) });
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        let words = format!(
            "Shape {}, a sloped or curved face, has nothing to cut down to the part: it starts at 7 mm, and the face ends at 6 mm.",
            faces[0]
        );
        assert_eq!(said, [words]);
        // Leaving more on the part than lies above the face's lowest
        // point: said so, not that the face ends at 0 mm.
        tie_of(&mut p, "p").to_model = Some(to(9.0));
        assert_eq!(
            build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err(),
            [format!(
                "Shape {}, a sloped or curved face, has nothing to cut down to the part: its lowest point is 6 mm down, and leaving 9 mm on the part leaves nothing of it to cut below 0 mm, where it starts.",
                faces[0]
            )]
        );
        tie_of(&mut p, "p").to_model = Some(ToModel { start: 7.0, ..to(0.0) });
        // With the part's outline, the outline's words alone: the face
        // within it adds nothing, so nothing is said of it.
        p.steps[0].region_ids = vec![outline, faces[0]];
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with(&format!("Shape {outline}, the part's outline, has nothing to cut")), "{said:?}");
    }

    /// Its part not at hand, it is refused as the outline's pocket is.
    #[test]
    fn a_pocket_held_to_a_face_without_its_part_is_refused() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, _, _, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        let said = build_given(&p, "p", Part::Pocket, None, None, &Parts::none()).unwrap_err();
        p.steps[0].region_ids = vec![outline];
        let outlines = build_given(&p, "p", Part::Pocket, None, None, &Parts::none()).unwrap_err();
        assert_eq!(said, outlines);
        assert_eq!(said.len(), 1, "{said:?}");
    }

    /// A tool whose cutting edges are too short for the face's depth is
    /// refused in today's words.
    #[test]
    fn a_pocket_held_to_a_face_holds_each_tool_to_its_cutting_edges() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, _, _) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(3.0);
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert!(said.iter().any(|s| s.contains("but the cutting edges of \"Ø6 end mill\" are only 3 mm long")), "{said:?}");
    }

    /// At the end of the list, the fillet held to cut in stairs is judged
    /// cut in part, by what the stairs leave above it; never cut, not cut.
    /// Its material is measured from the stock's surface, as a shape with
    /// no top's: the face's own top is no place where its wood begins. If
    /// this fails, a slope cut down to stairs is said not to be cut at all.
    #[test]
    fn a_face_cut_in_stairs_is_judged_cut_in_part_and_one_never_cut_not_cut() {
        use crate::against::Verdict;
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
            let (mut p, at, faces, _) = on_faces(&part, 12.0, tools, to(0.0));
            let judged = |t: &crate::timeline::Timeline| t.models[0].shapes.iter().find(|j| j.shape == faces[0]).cloned().unwrap();
            let cut = judged(&listed_clean("cut", &p, &part, &at));
            assert_eq!((cut.verdict, cut.share_whole), (Verdict::InPart, Some(0.0)), "{tools:?}: {cut:?}");
            assert!(cut.most.unwrap() < 3.0, "{tools:?}: {cut:?}");
            p.steps[0].suppressed = true;
            let mut maps = Maps::default();
            maps.keep(map_of(&p, &part)).unwrap();
            let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
            let never = judged(&t);
            assert_eq!((never.verdict, never.share_whole), (Verdict::NotCut, Some(1.0)), "{tools:?}: {never:?}");
        }
    }

    /// A fillet round the foot of a boss on a plate, held to with Clear
    /// round the part at 2 and a tool of radius 3: the bound keeps it far
    /// from the plate's open edges, and nothing is said of them. The
    /// slot's floor, which runs out to the part's open edge: it is said.
    /// If this fails, a strip nowhere near an open edge is warned of as
    /// leaving material where open edges meet walls, or one at the edge
    /// is not.
    #[test]
    fn the_open_edge_warning_speaks_only_where_the_faces_run_out_into_the_waste() {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{band, cap, cap_down, slot_under_a_shelf};
        // A plate 40 by 30 by 6, a boss 10 by 10 standing to 12 on it,
        // a fillet 1 wide round its foot from 7 down to the plate's top.
        let mut boss = band(&rect(0.0, 0.0, 40.0, 30.0), 6.0, &rect(0.0, 0.0, 40.0, 30.0), 0.0);
        boss.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 9.0], [0.0, 21.0, 40.0, 30.0], [0.0, 9.0, 14.0, 21.0], [26.0, 9.0, 40.0, 21.0]] {
            boss.extend(cap(&rect(x0, y0, x1, y1), 6.0));
        }
        boss.extend(band(&rect(15.0, 10.0, 25.0, 20.0), 7.0, &rect(14.0, 9.0, 26.0, 21.0), 6.0));
        boss.extend(band(&rect(15.0, 10.0, 25.0, 20.0), 12.0, &rect(15.0, 10.0, 25.0, 20.0), 7.0));
        boss.extend(cap(&rect(15.0, 10.0, 25.0, 20.0), 12.0));
        let said = |part: &[Triangle]| {
            let (mut p, at, faces, _) = on_faces(part, 14.0, &["t-six"], to(0.0));
            assert_eq!(faces.len(), 1);
            tie_of(&mut p, "p").margin = 2.0;
            let built = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
            built.warnings.iter().any(|w| w.contains("Clear round the part is only 2 mm"))
        };
        assert!(!said(&boss), "the boss's fillet");
        assert!(said(&slot_under_a_shelf(true)), "the slot's floor");
    }

    /// The fillet's part turned and lifted, in a larger stock: no problem,
    /// nothing cut into the part, every move within the fillet grown by
    /// the tool. Its part with no outline in the drawing: the same. If
    /// this fails, a face is bounded where the part was before it was
    /// moved, or a face whose part's outline is gone cannot be cut.
    #[test]
    fn a_face_of_a_turned_and_lifted_part_or_of_one_with_no_outline_is_cut_beside_it() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let faces = crate::edges::plane_faces(&part);
        for (turn, lift) in [(37.0, 1.5), (90.0, 0.0), (-123.0, 0.7)] {
            let placed = crate::project::PlacedModel { lift, ..placing(turn, [30.0, 30.0]) };
            let (p, at, ids, _) = on_faces_placed(&part, &faces, placed, (110.0, 110.0), 12.0, &["t-six", "t-endmill"], to(0.2));
            let what = format!("{turn}, {lift}");
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert_eq!(alone.problems, [], "{what}");
            let found = held(&alone.map, &map_of(&p, &part), 3.175 / 2.0, 0.2);
            assert!(found.cut < 0.05 && found.least > 0.2 - 0.06, "{what}: cut {}, least {}", found.cut, found.least);
            let bound = offset(&union(&p.design.as_ref().unwrap().placed_regions(&ids)), 6.0 + 0.01);
            let moves = cutting(&alone.built);
            assert!(!moves.is_empty() && moves.iter().all(|m| bound.iter().any(|r| r.contains([m[0], m[1]]))), "{what}");
            assert!(moves.iter().all(|m| m[2] > -(12.0 - 6.0 - lift - 0.2) - 1e-6), "{what}");
        }
        // No outline of its part in the drawing.
        let (mut p, at, ids, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        p.design.as_mut().unwrap().regions.retain(|r| r.id != outline);
        p.validate().unwrap();
        assert_eq!(owning_outline(p.design.as_ref().unwrap(), ids[0], 1), None);
        clean("no outline", &p, &at, &part, 3.0);
    }

    /// Of a part with two bodies, two outlines: a face belongs to the one
    /// it lies in. With that one in the step, it adds nothing; with the
    /// other alone, it is cut beside, round the face. If this fails, a
    /// face is taken for cleared by the outline of another body.
    #[test]
    fn a_face_belongs_to_the_outline_of_the_body_it_lies_in() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, ids, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        // A second outline of the same part, as a second body's, in the
        // stock's far corner, listed first.
        let design = p.design.as_mut().unwrap();
        let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
        other.id = 99;
        (other.outer, other.holes) = (vec![[60.0, 50.0], [74.0, 50.0], [74.0, 64.0], [60.0, 64.0]], Vec::new());
        if let Some(f) = other.feature.as_mut() {
            f.key = "outline@67.00,57.00,0.00".into();
        }
        design.regions.insert(0, other);
        p.validate().unwrap();
        assert_eq!(owning_outline(p.design.as_ref().unwrap(), ids[0], 1), Some(outline));
        p.steps[0].region_ids = vec![outline];
        let alone = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
        p.steps[0].region_ids = vec![outline, ids[0]];
        assert_eq!(build_given(&p, "p", Part::Pocket, None, None, &at).unwrap().gcode, alone.gcode);
        p.steps[0].region_ids = vec![ids[0]];
        let face = preview_given(&p, "p", Part::Pocket, &at).unwrap();
        assert_eq!(face.problems, []);
        assert!(face.built.stats.minutes < alone.stats.minutes);
    }

    /// The step `p` with the pattern `pattern`.
    fn patterned(p: &Project, pattern: Pattern) -> Project {
        let mut q = p.clone();
        if let Task::Pocket { pattern: its, .. } = &mut q.steps[0].task {
            *its = pattern;
        }
        q
    }

    /// Simulated alone, the pocket of `p` has no problem and cuts
    /// nothing into `part`.
    fn clean(what: &str, p: &Project, at: &Parts, part: &[Triangle], radius: f64) {
        let alone = preview_given(p, "p", Part::Pocket, at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let found = held(&alone.map, &map_of(p, part), radius, 0.0);
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(!cutting(&alone.built).is_empty(), "{what}");
    }

    /// A pocket held to faces whose shapes do not match the part at all,
    /// written by hand: a sharp triangle across the fillet's pocket, a
    /// round patch off to one side, a ring crossing the plate's edge; and
    /// the slot's floor as found, which takes in a strip under the shelf.
    /// In rows and in rings, with one tool and two: no problem in the
    /// simulation, nothing cut into the part. If this fails, a tool comes
    /// down fast through wood at the edge of the bound, which the level
    /// above it passed by a hair (see [`BOUND_STAIR`]). Every rapid move
    /// is judged with no slack: what the guards keep the bit off is less
    /// than the simulation lets off (`RAPID_SLACK`), and with it this
    /// would pass without them.
    #[test]
    fn a_pocket_held_to_any_shape_whatever_never_comes_down_fast_through_wood() {
        crate::sim::with_no_rapid_slack(any_shape_whatever);
    }

    /// The same with no stair at all, and every rapid move judged with no
    /// slack (`RAPID_SLACK` in `sim/mod.rs`): the strict start alone keeps
    /// the bit off the wood past the bound altogether. And with neither,
    /// the slot's floor in rings touches it: what shows the cases test
    /// what each guards. What it touches then is less than the slack, so
    /// the simulation as it judges a file says nothing of it. If the first
    /// fails, the start of a pocket held to faces hangs on the stair,
    /// which runs out past its cap; if the last does, what the guards
    /// stop is more than the simulation lets off, and they are all that
    /// keeps such a file from being told of.
    #[test]
    fn the_strict_start_alone_keeps_a_pocket_held_to_faces_from_coming_down_fast() {
        // Put back whatever comes of it, for a test run after on this thread.
        struct AsItWas;
        impl Drop for AsItWas {
            fn drop(&mut self) {
                STAIR.with(|s| s.set(Stair::AsItIs));
                LOOSE.with(|l| l.set(false));
            }
        }
        let _as_it_was = AsItWas;
        STAIR.with(|s| s.set(Stair::None));
        crate::sim::with_no_rapid_slack(any_shape_whatever);
        LOOSE.with(|l| l.set(true));
        let neither = std::panic::catch_unwind(|| crate::sim::with_no_rapid_slack(any_shape_whatever))
            .expect_err("clean with neither guard");
        let said = neither.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(said.contains("rapid"), "{said}");
        let let_off = std::panic::catch_unwind(any_shape_whatever);
        assert!(let_off.is_ok(), "with neither guard the bit goes further into wood than the simulation lets off");
    }

    /// A pocket down to the part in rows, on a part turned 45 degrees,
    /// held to its sloped face and on its outline: the bit comes down at
    /// the end of a row touching a wall that runs at 45 degrees, at a
    /// place no pass of the level above ended on, some thousandths past
    /// what that level swept. The simulation lets its side off that much
    /// (`RAPID_SLACK` in `sim/mod.rs`). Before it did, 16 of 49 places of
    /// the part showed a rapid move through the stock on the outline, and
    /// 24 of 49 held to the face. If this fails, files that are right are
    /// said not to be run.
    #[test]
    fn a_pocket_in_rows_on_a_part_turned_45_degrees_is_told_of_no_rapid_through_the_stock() {
        let part = crate::model::fixtures::slot_under_a_shelf(true);
        let faces = crate::edges::plane_faces(&part);
        let (p, at, _, outline) =
            on_faces_placed(&part, &faces, placing(45.0, [35.0, 30.0]), (110.0, 110.0), 12.0, &["t-six"], to(0.0));
        let held = preview_given(&patterned(&p, Pattern::Raster), "p", Part::Pocket, &at).unwrap();
        assert_eq!(held.problems, [], "held to the faces");
        let (mut q, at, _, _) =
            on_faces_placed(&part, &faces, placing(45.0, [28.0, 24.0]), (110.0, 110.0), 12.0, &["t-six"], to(0.0));
        q.steps[0].region_ids = vec![outline];
        let whole = preview_given(&patterned(&q, Pattern::Raster), "p", Part::Pocket, &at).unwrap();
        assert_eq!(whole.problems, [], "on the outline");
    }

    /// The cases of [`a_pocket_held_to_any_shape_whatever_never_comes_down_fast_through_wood`].
    fn any_shape_whatever() {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::pocket_with_fillet;
        let fillet = pocket_with_fillet();
        let odd: Vec<(&str, Vec<Point>, Vec<Vec<Point>>)> = vec![
            ("sharp triangle", vec![[22.0, 18.0], [50.0, 26.0], [24.0, 41.0]], vec![]),
            ("round patch", circle(47.0, 36.0, 5.5, 72), vec![]),
            ("ring over the edge", circle(52.0, 20.0, 9.0, 96), vec![circle(52.0, 20.0, 4.0, 48)]),
        ];
        for (name, outer, holes) in &odd {
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                let (mut p, at, faces, _) = on_faces(&fillet, 12.0, tools, to(0.0));
                let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == faces[0]).unwrap();
                (region.outer, region.holes) = (outer.clone(), holes.clone());
                for pattern in [Pattern::Offset, Pattern::Raster] {
                    let radius = if tools.len() == 2 { 3.175 / 2.0 } else { 3.0 };
                    clean(&format!("{name}, {tools:?}, {pattern:?}"), &patterned(&p, pattern), &at, &fillet, radius);
                }
            }
        }
        for split in [false, true] {
            let part = crate::model::fixtures::slot_under_a_shelf(split);
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                let (p, at, _, _) = on_faces(&part, 12.0, tools, to(0.0));
                for pattern in [Pattern::Offset, Pattern::Raster] {
                    let radius = if tools.len() == 2 { 3.175 / 2.0 } else { 3.0 };
                    clean(&format!("slot {split}, {tools:?}, {pattern:?}"), &patterned(&p, pattern), &at, &part, radius);
                }
            }
        }
    }

    /// A pocket held to faces in a hundred levels and more for one tool,
    /// at a stepdown of 0.1 mm, as for brass: the fillet's pocket 10 deep,
    /// the slot's floor, and a round patch half off the part; with the
    /// 3.175 end mill, one of 1 mm, and the two; in rows and rings. Far
    /// past the cap of the stair, no problem in the simulation, nothing
    /// cut into the part. If this fails, a tool comes down fast through
    /// wood past the bound where the stair has run out: the strict start
    /// ([`start_held`]) does not hold. Past the cap such a file is slow,
    /// as the tool feeds down from higher: 110 minutes with the 3.175
    /// end mill on the fillet, in rings, where 47 would do. Judged with
    /// no slack, as what the strict start stops may be less than that.
    #[test]
    fn a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast() {
        crate::sim::with_no_rapid_slack(|| a_hundred_levels(&[&["t-endmill"], &["t-one"]]));
    }

    /// The same with the two tools in one step, which takes a quarter
    /// of an hour to run.
    #[test]
    #[ignore = "slow: about a quarter of an hour"]
    fn a_pocket_held_to_faces_in_a_hundred_levels_with_two_tools_never_comes_down_fast() {
        crate::sim::with_no_rapid_slack(|| a_hundred_levels(&[&["t-endmill", "t-one"]]));
    }

    fn a_hundred_levels(sets: &[&[&str]]) {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{pocket_with_fillet, slot_under_a_shelf};
        let fillet = pocket_with_fillet();
        let slot = slot_under_a_shelf(true);
        let cases: [(&str, &[Triangle], f64, Option<Vec<Point>>); 3] = [
            ("fillet", &fillet, 16.0, None),
            ("slot", &slot, 12.0, None),
            ("round patch", &fillet, 16.0, Some(circle(47.0, 36.0, 5.5, 72))),
        ];
        for (name, part, thickness, outer) in &cases {
            for tools in sets {
                let (mut p, at, faces, _) = on_faces(part, *thickness, tools, to(0.0));
                if let Some(outer) = outer {
                    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == faces[0]).unwrap();
                    (region.outer, region.holes) = (outer.clone(), Vec::new());
                }
                p.tools.push(Tool {
                    id: "t-one".into(),
                    flute_length: Some(12.0),
                    cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 400.0, 100.0, 0.4, 0.1)],
                    ..Tool::new("Ø1 end mill", ToolKind::FlatEnd, 1.0)
                });
                for tool in &mut p.tools {
                    for row in &mut tool.cutting {
                        row.stepdown = 0.1;
                    }
                }
                p.validate().unwrap();
                let radius = if tools.contains(&"t-one") { 0.5 } else { 3.175 / 2.0 };
                for pattern in [Pattern::Offset, Pattern::Raster] {
                    let what = format!("{name}, {tools:?}, {pattern:?}");
                    let q = patterned(&p, pattern);
                    clean(&what, &q, &at, part, radius);
                    let built = build_given(&q, "p", Part::Pocket, None, None, &at).unwrap();
                    // The most levels any one tool cuts: its flat moves'
                    // depths, apart.
                    let mut by_tool: HashMap<u32, std::collections::BTreeSet<i64>> = HashMap::new();
                    for m in built.interpreted.segments.iter().filter(|m| !m.rapid && m.to[2] < -1e-3 && (m.from[2] - m.to[2]).abs() < 1e-9) {
                        by_tool.entry(m.tool).or_default().insert((m.to[2] * 1000.0).round() as i64);
                    }
                    let levels = by_tool.values().map(|depths| depths.len()).max().unwrap_or(0);
                    assert!(levels > 80, "{what}: {levels} depths");
                }
            }
        }
    }

    /// A narrow end mill held to the fillet set to clear only what is
    /// left, after a wide one on the part's outline: no problem in the
    /// list, nothing cut into the part, and less time than clearing
    /// everything round the fillet; not given the stock, it clears
    /// everything and says so.
    #[test]
    fn only_what_is_left_round_a_face_after_a_wide_step() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (p, at, faces, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        let mut wide = p.clone();
        wide.steps[0].region_ids = vec![outline];
        let narrow_on = |rest: bool| {
            let mut q = then_narrow(&wide, rest, Pattern::Offset);
            q.steps[1].region_ids = faces.clone();
            q.validate().unwrap();
            q
        };
        let (rest, plain) = (narrow_on(true), narrow_on(false));
        let t = listed_clean("rest", &rest, &part, &at);
        listed_clean("everything", &plain, &part, &at);
        let narrow = listed(&t, "q");
        assert!(narrow.before.contains(&AFTER_WIDE.to_string()), "{:?}", narrow.before);
        let every = build_given(&plain, "q", Part::Pocket, None, None, &at).unwrap();
        eprintln!("fillet, rest: {:.2} min set to what is left, {:.2} min clearing everything", narrow.stats.minutes, every.stats.minutes);
        assert!(narrow.stats.minutes < every.stats.minutes);
        let first = preview_given(&rest, "p", Part::Pocket, &at).unwrap().map;
        let (after, problems, _) = run_on(&first, &narrow);
        assert_eq!(problems, []);
        let found = held(&after, &map_of(&rest, &part), 3.175 / 2.0, 0.0);
        assert!(found.cut < 0.05, "cut {} into the part", found.cut);
        // Not given the stock.
        let unknown = build_given(&rest, "q", Part::Pocket, None, None, &at).unwrap();
        assert!(unknown.warnings.contains(&REST_NOT_KNOWN.to_string()), "{:?}", unknown.warnings);
        assert_eq!(unknown.gcode, every.gcode);
    }
}

/// A bit named for a stretch too short is never narrower than the
/// narrowest of its kind: twice 2.045 is 4.09, a tenth down 4.0, which
/// no corner-rounding bit of 2.04 rounds with. If this fails, the
/// refusal names a bit that is refused in its turn.
#[test]
fn a_bit_named_for_a_short_stretch_is_one_of_its_kind() {
    assert_eq!(narrower_bit(2.045, 4.08), "no bit of this kind passes there.");
    assert_eq!(narrower_bit(2.1, 4.08), "choose a bit no more than 4.2 mm wide.");
    assert_eq!(narrower_bit(0.45, 0.1), "choose a bit no more than 0.9 mm wide.");
    assert_eq!(narrower_bit(0.04, 0.1), "no bit of this kind passes there.");
}

// Thread milling.

/// The M4×0.7 thread mill of the starter set, with its row for brass:
/// 96 mm/min at its centre on the thread it is sold for.
fn m4_thread_mill() -> Tool {
    Tool {
        id: "t-m4".into(),
        thread_diameter: Some(4.0),
        pitch: Some(0.7),
        drill_diameter: Some(3.3),
        flute_length: Some(12.0),
        shank_diameter: 3.175,
        tip_angle: Some(60.0),
        flutes: Some(3),
        cutting: vec![CuttingSettings::new(Material::new("brass"), 12000, 96.0, 96.0, 0.315, 0.7)],
        ..Tool::new("M4×0.7 Thread Mill 12 reach", ToolKind::ThreadMill, 3.15)
    }
}

/// The test board, 8 mm thick and in brass, with an M4×0.7 thread
/// `depth` deep in one hole drawn 3.3 mm wide at X20 Y15, in one pass
/// and not run twice: the plan's sample.
pub(crate) fn thread_project(depth: Option<f64>, hand: Hand) -> Project {
    let mut p = op_project(Task::Thread {
        diameter: 4.0,
        pitch: 0.7,
        hand,
        depth,
        start_depth: 0.0,
        hole: None,
        holes_there: false,
        passes: Some(1),
        spring: false,
        looser: 0.0,
        tool_id: Some("t-m4".into()),
    });
    p.base.thickness = 8.0;
    p.base.material = Material::new("brass");
    p.tools.push(m4_thread_mill());
    let design = p.design.as_mut().unwrap();
    design.regions.push(drawn_circle(10, [20.0, 15.0], 3.3));
    p.steps[0].region_ids = vec![10];
    p
}

/// Changes the thread step of `p`.
fn with_thread(mut p: Project, change: impl FnOnce(&mut Task)) -> Project {
    change(&mut p.steps[0].task);
    p
}

/// The hole's centre in the thread tests.
const HOLE: [f64; 2] = [20.0, 15.0];

fn thread_built(p: &Project) -> Built {
    build(p, "j", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"))
}

fn thread_refused(p: &Project) -> String {
    build(p, "j", Part::Pocket).unwrap_err().join(" | ")
}

/// The passes of a thread file round the hole, as its moves have them:
/// the radius of each helix and its feed, in order.
fn helices(built: &Built) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut in_helix = false;
    for m in &built.program.moves {
        match m {
            Move::Arc { to, center, feed, .. } if distance(*center, HOLE) < 1e-6 => {
                if !in_helix {
                    out.push((distance(*center, [to[0], to[1]]), *feed));
                }
                in_helix = true;
            }
            _ => in_helix = false,
        }
    }
    out
}

/// The plan's sample: M4×0.7, right hand, 5 mm deep, the hole at X20
/// Y15, its last pass on R = 0.425, line by line. Two things differ from
/// the plan's lines, and neither is a fault of either: the file comes
/// down to the travel height above the hole before "Plunge from", as
/// every file does after a tool change, which the plan leaves out; and
/// the centre of each lead, 20.2125, is written 20.212 (the number a hair
/// under it as the machine holds it), so the lead in says I0.212 and the
/// lead out I-0.213 where the plan, rounding the half up, says I0.213 and
/// I-0.212. Either reads back within a thousandth of the circle.
#[test]
fn the_plans_m4_thread_is_written_as_the_plan_has_it() {
    let built = thread_built(&thread_project(Some(5.0), Hand::Right));
    let lines: Vec<&str> = built.gcode.lines().collect();
    let from = lines.iter().position(|l| *l == "G0 X20.000 Y15.000").unwrap();
    let mut want: Vec<String> = [
        "G0 X20.000 Y15.000",
        "G0 Z5.000",
        "G0 Z1.000",
        "G1 Z-5.000 F96",
        "G3 X20.425 Y15.000 Z-4.825 I0.212 J0.000",
    ]
    .iter()
    .map(|l| l.to_string())
    .collect();
    for k in 1..=14 {
        let z = -4.825 + 0.35 * k as f64;
        want.push(if k % 2 == 1 {
            format!("G3 X19.575 Y15.000 Z{z:.3} I-0.425 J0.000")
        } else {
            format!("G3 X20.425 Y15.000 Z{z:.3} I0.425 J0.000")
        });
    }
    want.push("G3 X20.000 Y15.000 Z0.250 I-0.213 J0.000".into());
    want.push("G0 Z5.000".into());
    want.push("M5".into());
    assert_eq!(lines[from..from + want.len()], want.iter().map(String::as_str).collect::<Vec<_>>()[..]);
    // The plan's own lines, where it gives them.
    for line in [
        "G3 X19.575 Y15.000 Z-4.475 I-0.425 J0.000",
        "G3 X20.425 Y15.000 Z-4.125 I0.425 J0.000",
        "G3 X20.425 Y15.000 Z0.075 I0.425 J0.000",
    ] {
        assert!(lines.contains(&line), "{line}");
    }
    assert!(!built.gcode.contains("G2 "));
    // Built by itself, on a stock not known.
    assert_eq!(built.warnings, ["Whether the holes are there could not be checked: the steps before this one are not built."]);
    assert_eq!(built.before, Vec::<String>::new());
    let notes = built.notes.join(" | ");
    assert!(notes.contains("gives no flat on its teeth"), "{notes}");
    assert!(notes.contains("Flanks still thinned by: 0.034 mm."), "{notes}");
    assert!(notes.contains("the feed at the teeth 452 mm/min"), "{notes}");
    assert!(notes.contains("the hole at the thread's outer width, 4 mm"), "{notes}");
    assert_eq!(built.stock.through, 0.0);
}

/// Every point the file's reader makes of a helix lies on the thread's
/// own helix: at the pass's radius, and as high as its angle says, one
/// pitch to a turn, whatever the pass. Up for a right hand from a
/// quarter pitch above the bottom; down for a left from the top.
#[test]
fn every_point_of_a_thread_lies_on_its_helix() {
    use std::f64::consts::TAU;
    for hand in [Hand::Right, Hand::Left] {
        let p = with_thread(thread_project(Some(5.0), hand), |t| {
            if let Task::Thread { passes, spring, .. } = t {
                *passes = Some(3);
                *spring = true;
            }
        });
        let built = thread_built(&p);
        let radii: Vec<f64> = helices(&built).iter().map(|h| h.0).collect();
        assert_eq!(radii.len(), 4);
        let pitch = 0.7;
        let turns = crate::ops::thread::half_turns(-5.0, 0.0, pitch);
        let top = -5.0 + pitch / 2.0 + turns as f64 * pitch / 2.0;
        let mut points = 0;
        for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
            for q in [s.from, s.to] {
                let off = distance(HOLE, [q[0], q[1]]);
                // On a helix: at a pass's radius, and inside the hole's
                // length, not on a lead.
                let Some(r) = radii.iter().find(|r| (off - **r).abs() < 0.002) else {
                    continue;
                };
                let a = (q[1] - HOLE[1]).atan2(q[0] - HOLE[0]).rem_euclid(TAU);
                let along = pitch * a / TAU;
                let z0 = match hand {
                    Hand::Right => -5.0 + pitch / 4.0 + along,
                    Hand::Left => top - pitch / 4.0 - along,
                };
                let off_helix = (q[2] - z0).rem_euclid(pitch);
                let off_helix = off_helix.min(pitch - off_helix);
                // A lead's end on the wall is on the helix too; its other
                // points are nearer the centre than any pass.
                assert!(off_helix < 0.003, "{hand:?}: {q:?} is {off_helix} off the helix of radius {r}");
                points += 1;
            }
        }
        assert!(points > 4 * 14 * 10, "{points} points");
    }
}

/// The file is written within what the writer and the reader take: no
/// arc anywhere near a whole circle, every arc's ends on its circle, and
/// what is read back ends each arc where the moves do.
#[test]
fn a_thread_file_reads_back_as_its_moves() {
    for hand in [Hand::Right, Hand::Left] {
        for spring in [false, true] {
            let p = with_thread(thread_project(None, hand), |t| {
                if let Task::Thread {
                    passes, spring: s, ..
                } = t
                {
                    *passes = Some(3);
                    *s = spring;
                }
            });
            let built = thread_built(&p);
            let arcs: Vec<([f64; 3], [f64; 2])> = built
                .program
                .moves
                .iter()
                .filter_map(|m| match m {
                    Move::Arc { to, center, clockwise, .. } => {
                        assert!(!clockwise);
                        Some((*to, *center))
                    }
                    _ => None,
                })
                .collect();
            // The arcs of the file, by its lines.
            let mut by_line: Vec<Vec<&gcode::Segment>> = Vec::new();
            let text: Vec<&str> = built.gcode.lines().collect();
            for s in &built.interpreted.segments {
                if !text[s.line as usize - 1].starts_with("G3") {
                    continue;
                }
                match by_line.last_mut() {
                    Some(run) if run[0].line == s.line => run.push(s),
                    _ => by_line.push(vec![s]),
                }
            }
            assert_eq!(by_line.len(), arcs.len());
            for (run, (to, center)) in by_line.iter().zip(&arcs) {
                let end = run.last().unwrap().to;
                for k in 0..3 {
                    assert!((end[k] - to[k]).abs() < 0.0006, "{end:?} for {to:?}");
                }
                let r = distance(*center, [to[0], to[1]]);
                assert!(r >= 0.01, "an arc of radius {r}");
                let swept: f64 = run.iter().map(|s| distance([s.from[0], s.from[1]], [s.to[0], s.to[1]])).sum();
                // Half a circle at most, never a whole one.
                assert!(swept <= std::f64::consts::PI * r + 0.003, "{swept} round a radius of {r}");
                for s in run.iter() {
                    let off = distance(*center, [s.to[0], s.to[1]]);
                    assert!((off - r).abs() < 0.0025, "{off} for {r}");
                }
            }
            assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        }
    }
}

/// The teeth never go past the thread's outer width, and the tool goes
/// down into the hole only at its centre, where it clears the wall: fed
/// or fast, it never moves down off the middle but round the wall as it
/// cuts the thread.
#[test]
fn the_tool_never_goes_past_the_thread_nor_into_the_wall_on_its_way() {
    for hand in [Hand::Right, Hand::Left] {
        for passes in [1, 2, 3] {
            let p = with_thread(thread_project(Some(5.0), hand), |t| {
                if let Task::Thread { passes: n, .. } = t {
                    *n = Some(passes);
                }
            });
            let built = thread_built(&p);
            let last = 0.425;
            for s in &built.interpreted.segments {
                for q in [s.from, s.to] {
                    if q[2] < 1.0 {
                        assert!(distance(HOLE, [q[0], q[1]]) <= last + 0.001, "{q:?}");
                    }
                }
                let at_centre = |q: [f64; 3]| distance(HOLE, [q[0], q[1]]) < 1e-3;
                // Fast below the surface only up or down the middle.
                if s.rapid && s.from[2].min(s.to[2]) < 0.0 {
                    assert!(at_centre(s.from) && at_centre(s.to), "{hand:?}: rapid {s:?}");
                }
                // A right-hand thread goes down only at the centre.
                if hand == Hand::Right && s.to[2] < s.from[2] - 1e-9 {
                    assert!(at_centre(s.from) && at_centre(s.to), "down off the centre: {s:?}");
                }
            }
            // Every way down into the hole is at the centre, where the
            // tool, 3.15 mm wide, clears the hole drilled 3.3 mm.
            let first_down = built
                .interpreted
                .segments
                .iter()
                .find(|s| !s.rapid && s.to[2] < s.from[2])
                .unwrap();
            assert!(at(first_down.to, HOLE));
        }
    }
    fn at(q: [f64; 3], c: [f64; 2]) -> bool {
        distance(c, [q[0], q[1]]) < 1e-3
    }
}

#[test]
fn both_hands_climb_counter_clockwise_over_the_same_length() {
    let right = thread_built(&thread_project(Some(5.0), Hand::Right));
    let left = thread_built(&thread_project(Some(5.0), Hand::Left));
    for built in [&right, &left] {
        assert!(!built.gcode.contains("G2 "));
    }
    let span = |built: &Built| {
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && distance(HOLE, [s.to[0], s.to[1]]) > 0.4)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s.to[2]), hi.max(s.to[2])))
    };
    let (a, b) = (span(&right), span(&left));
    assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9, "{a:?} {b:?}");
    // The right hand's arcs go up, the left's down; the left ends at the
    // bottom and goes up the middle.
    let heights = |built: &Built| -> Vec<f64> {
        built
            .program
            .moves
            .iter()
            .filter_map(|m| match m {
                Move::Arc { to, .. } => Some(to[2]),
                _ => None,
            })
            .collect()
    };
    assert!(heights(&right).windows(2).all(|w| w[1] > w[0]));
    assert!(heights(&left).windows(2).all(|w| w[1] < w[0]));
    assert!((heights(&left).last().unwrap() + 5.0).abs() < 1e-9);
    assert!(left.gcode.contains("G3 X20.425 Y15.000 Z0.075 I0.212 J0.000"), "{}", left.gcode);
    let notes = left.notes.join(" | ");
    assert!(notes.contains("left hand, going down from the top"), "{notes}");
}

#[test]
fn a_thread_goes_right_through_or_stops_where_it_is_told() {
    // Right through: past the bottom by the pitch and the setup's 0.2 mm.
    let through = thread_built(&thread_project(None, Hand::Right));
    let lowest = |built: &Built| {
        built.interpreted.segments.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min)
    };
    assert!((lowest(&through) + 8.9).abs() < 1e-9, "{}", lowest(&through));
    assert!((through.stock.through - 0.9).abs() < 1e-9);
    assert!(through.before.iter().any(|b| b.contains("spoilboard") && b.contains("0.9 mm past")), "{:?}", through.before);
    // Blind, from where the holes start: 3 mm below a start 2 mm deep.
    let blind = thread_built(&with_thread(thread_project(Some(3.0), Hand::Right), |t| {
        if let Task::Thread { start_depth, .. } = t {
            *start_depth = 2.0;
        }
    }));
    assert!((lowest(&blind) + 5.0).abs() < 1e-9);
    assert_eq!(blind.stock.through, 0.0);
    assert!(!blind.before.iter().any(|b| b.contains("spoilboard")));
    // The helix runs out of the top of the hole, 2 mm deep, by less than
    // half a pitch, and comes down fast to the plunge height above it.
    let top = blind
        .program
        .moves
        .iter()
        .filter_map(|m| match m {
            Move::Arc { to, center, .. } if distance(*center, HOLE) < 1e-6 => Some(to[2]),
            _ => None,
        })
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(top >= -2.0 - 1e-9 && top < -2.0 + 0.35, "{top}");
    assert!(blind.gcode.contains("G0 Z-1.000\nG1 Z-5.000"), "{}", blind.gcode);
    // As deep as the stock: refused, with the way to go through.
    let refused = thread_refused(&with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { start_depth, .. } = t {
            *start_depth = 3.0;
        }
    }));
    assert!(refused.contains("The cut is 8 mm deep but the stock is only 8 mm thick. To cut right through"), "{refused}");

}

#[test]
fn passes_are_of_equal_area_and_the_last_runs_twice_when_asked() {
    for passes in [1, 2, 3] {
        for spring in [false, true] {
            let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
                if let Task::Thread { passes: n, spring: s, .. } = t {
                    *n = Some(passes);
                    *s = spring;
                }
            });
            let built = thread_built(&p);
            let found = helices(&built);
            let mut want = crate::threads::pass_radii(3.3, 3.15, 0.425, passes);
            if spring {
                want.push(0.425);
            }
            assert_eq!(found.len(), want.len(), "{passes} {spring}");
            for ((r, feed), w) in found.iter().zip(&want) {
                assert!((r - w).abs() < 1e-9, "{found:?} for {want:?}");
                // The teeth at 452 mm/min whatever the circle.
                let teeth = feed * (r + 3.15 / 2.0) / r;
                assert!((teeth - 96.0 * 4.0 / 0.85).abs() < 1e-6, "{teeth}");
            }
            // An earlier pass, on a smaller circle, is fed slower.
            assert!(found.windows(2).all(|w| w[0].1 <= w[1].1 + 1e-12));
            assert!((found.last().unwrap().1 - 96.0).abs() < 1e-9);
            // Down the middle once fed, and after that fast to 0.5 mm
            // above the bottom.
            let downs = built.gcode.matches("G1 Z-5.000").count();
            assert_eq!(downs, want.len());
            assert_eq!(built.gcode.matches("G0 Z-4.500").count(), want.len() - 1);
        }
    }
    // None given on the step: the row's, else 2.
    let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { passes, .. } = t {
            *passes = None;
        }
    });
    assert_eq!(helices(&thread_built(&p)).len(), 2);
    let mut row = p.clone();
    row.tools[2].cutting[0].passes = Some(4);
    assert_eq!(helices(&thread_built(&row)).len(), 4);
}

/// The owner's M1.4×0.3 bit, 1.05 mm across, in a 1.15 mm hole in three
/// passes. His log ran 0.122, 0.149 and 0.175: the first and the last are
/// the passes of equal area; the second of equal area is 0.152, 0.003
/// out from his, which split the rest of the depth in two.
#[test]
fn the_owners_m1_4_bit_runs_his_first_and_last_radius() {
    let mut p = with_thread(thread_project(Some(3.0), Hand::Right), |t| {
        if let Task::Thread {
            diameter,
            pitch,
            hole,
            passes,
            ..
        } = t
        {
            *diameter = 1.4;
            *pitch = 0.3;
            *hole = Some(1.15);
            *passes = Some(3);
        }
    });
    let bit = &mut p.tools[2];
    bit.name = "M1.4×0.3 Thread Mill".into();
    bit.diameter = 1.05;
    bit.thread_diameter = Some(1.4);
    bit.pitch = Some(0.3);
    bit.drill_diameter = Some(1.1);
    bit.flute_length = Some(4.4);
    bit.shank_diameter = 4.0;
    bit.cutting[0].feed = 20.0;
    bit.cutting[0].plunge = 20.0;
    let built = thread_built(&p);
    let radii: Vec<f64> = helices(&built).iter().map(|h| h.0).collect();
    assert_eq!(radii.len(), 3);
    assert!((radii[0] - 0.122).abs() < 0.0006, "{radii:?}");
    assert!((radii[1] - 0.152).abs() < 0.0006, "{radii:?}");
    assert!((radii[2] - 0.175).abs() < 1e-9, "{radii:?}");
    assert!(built.gcode.contains("I0.175 J0.000") || built.gcode.contains("I-0.175 J0.000"));
}

#[test]
fn a_thread_files_time_is_its_length_over_its_feeds() {
    let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { passes, spring, .. } = t {
            *passes = Some(2);
            *spring = true;
        }
    });
    let built = thread_built(&p);
    // Worked out from the moves: arcs as helices, at their feeds; the
    // reader's are chords of them, a little shorter.
    let rapid = p.machine.rapid_rate;
    let mut at: Option<[f64; 3]> = None;
    let mut minutes = 0.0;
    for m in &built.program.moves {
        match m {
            Move::Rapid { to } => {
                if let Some(from) = at {
                    minutes += (0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f64>().sqrt() / rapid;
                }
                at = Some(*to);
            }
            Move::Feed { to, feed } => {
                let from = at.unwrap();
                minutes += (0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f64>().sqrt() / feed;
                at = Some(*to);
            }
            Move::Arc { to, center, feed, .. } => {
                let from = at.unwrap();
                let r = distance(*center, [to[0], to[1]]);
                let around = std::f64::consts::PI * r;
                minutes += around.hypot(to[2] - from[2]) / feed;
                at = Some(*to);
            }
            // From where the reader takes a tool change to leave it.
            Move::RapidXy { to } => at = Some([to[0], to[1], gcode::TOOL_CHANGE_Z]),
            _ => {}
        }
    }
    let off = (built.stats.minutes - minutes).abs() / minutes;
    assert!(off < 0.01, "{} against {minutes}", built.stats.minutes);
    // Two passes and one more of an M4 5 mm deep: under a minute.
    assert!(built.stats.minutes < 1.0, "{}", built.stats.minutes);
}

#[test]
fn a_thread_is_refused_what_it_cannot_cut() {
    let p = || thread_project(Some(5.0), Hand::Right);
    let change_tool = |change: &dyn Fn(&mut Tool)| {
        let mut p = p();
        change(&mut p.tools[2]);
        thread_refused(&p)
    };
    let change_task = |change: &dyn Fn(&mut Task)| thread_refused(&with_thread(p(), |t| change(t)));
    // A tool of another kind.
    let said = change_task(&|t| {
        if let Task::Thread { tool_id, .. } = t {
            *tool_id = Some("t-endmill".into());
        }
    });
    assert!(said.contains("is not a thread mill"), "{said}");
    // A tool wider than the hole.
    let said = change_task(&|t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.0);
        }
    });
    assert_eq!(
        said,
        "\"M4×0.7 Thread Mill 12 reach\" is 3.15 mm across its teeth, and the hole is 3 mm: it does not go in. Drill the hole 3.3 mm."
    );
    // A hole as wide as the thread.
    let said = change_task(&|t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(4.1);
        }
    });
    assert_eq!(said, "The hole is 4.1 mm wide: nothing is left for an M4 thread.");
    // Deeper than the tool reaches, its shoulder first.
    let mut deep = p();
    deep.base.thickness = 20.0;
    let deep = with_thread(deep, |t| {
        if let Task::Thread { depth, .. } = t {
            *depth = Some(12.5);
        }
    });
    let said = thread_refused(&deep);
    assert!(said.contains("The thread goes 12.5 mm deep, but \"M4×0.7 Thread Mill 12 reach\" reaches only 12 mm."), "{said}");
    let mut shoulder = deep.clone();
    shoulder.tools[2].shoulder_length = Some(14.0);
    shoulder.tools[2].flute_length = Some(1.0);
    assert!(build(&shoulder, "j", Part::Pocket).is_ok());
    // A tooth too flat for the pitch.
    let said = change_tool(&|tool| tool.tip_flat = Some(0.1));
    assert_eq!(
        said,
        "The flat on the teeth of \"M4×0.7 Thread Mill 12 reach\" is 0.1 mm, too wide for a pitch of 0.7 mm: the finest it cuts is 0.8 mm."
    );
    // More than one row of teeth.
    let said = change_tool(&|tool| tool.teeth_rows = Some(3));
    assert!(said.contains("has 3 rows of teeth: a thread mill with more than one is not cut with yet."), "{said}");
    // Teeth of another profile.
    let said = change_tool(&|tool| tool.tip_angle = Some(55.0));
    assert!(said.contains("are 55°, and a thread here has a 60° profile"), "{said}");
    // A cutter as wide as the thread.
    let said = change_tool(&|tool| tool.diameter = 4.0);
    assert!(said.contains("too wide to go round inside an M4 thread"), "{said}");
    // No tool, and no row for the material.
    let said = change_task(&|t| {
        if let Task::Thread { tool_id, .. } = t {
            *tool_id = None;
        }
    });
    assert_eq!(said, "Choose a thread mill.");
    let said = change_tool(&|tool| tool.cutting[0].material = Material::HARDWOOD);
    assert!(said.contains("has no cutting settings for brass"), "{said}");
    // A start below the end.
    let said = change_task(&|t| {
        if let Task::Thread { depth, start_depth, .. } = t {
            *depth = None;
            *start_depth = 8.0;
        }
    });
    assert!(said.contains("The holes start 8 mm deep, but the stock is only 8 mm thick."), "{said}");
}

#[test]
fn a_thread_warns_of_what_comes_out_otherwise_than_meant() {
    let p = || thread_project(Some(5.0), Hand::Right);
    // A sharper tooth takes the loss back, as far as it reaches: the
    // plan's M4 with a flat of 0.07 mm.
    let mut sharp = p();
    sharp.tools[2].tip_flat = Some(0.07);
    let built = thread_built(&sharp);
    let notes = built.notes.join(" | ");
    assert!(notes.contains("Taken back for the cutter's size: 0.015 mm."), "{notes}");
    assert!(notes.contains("Flanks still thinned by: 0.018 mm."), "{notes}");
    assert!((helices(&built)[0].0 - 0.425).abs() < 0.0006);
    // A large cutter leaves more than a twentieth of the pitch.
    let mut large = p();
    large.tools[2].diameter = 3.6;
    large.tools[2].thread_diameter = None;
    let built = thread_built(&with_thread(large, |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.62);
        }
    }));
    let warnings = built.warnings.join(" | ");
    assert!(
        warnings.contains("\"M4×0.7 Thread Mill 12 reach\" is 90% of the thread's width: the flanks come out 0.084 mm thin. A looser fit, not a fault."),
        "{warnings}"
    );
    // A hole wider than the standard allows.
    let built = thread_built(&with_thread(p(), |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.6);
        }
    }));
    assert!(
        built.warnings.contains(&"The hole is 3.6 mm wide, and M4×0.7 wants 3.24 to 3.42 mm: the thread comes out about half as deep as it should.".to_string()),
        "{:?}",
        built.warnings
    );
    // In wood.
    let mut wood = p();
    wood.base.material = Material::HARDWOOD;
    wood.tools[2].cutting[0].material = Material::HARDWOOD;
    let built = thread_built(&wood);
    assert!(built.warnings.contains(&"A thread this fine in hardwood is weak across the grain. Makera gives no feed for it.".to_string()), "{:?}", built.warnings);
    // Longer than is of use.
    let mut long = p();
    long.base.thickness = 20.0;
    long.tools[2].flute_length = Some(20.0);
    let built = thread_built(&with_thread(long, |t| {
        if let Task::Thread { depth, .. } = t {
            *depth = Some(14.0);
        }
    }));
    assert!(built.warnings.contains(&"The thread is 14 mm long, more than 3 times its width: the far end adds little and the tool bends.".to_string()), "{:?}", built.warnings);
    // A circle drawn another width than the hole and the thread.
    let mut wide = p();
    wide.design.as_mut().unwrap().regions.push(drawn_circle(11, [40.0, 15.0], 5.0));
    wide.steps[0].region_ids = vec![10, 11];
    let built = thread_built(&wide);
    assert!(built.warnings.contains(&"1 shape is drawn 5 mm wide, and M4×0.7 is drilled 3.3 mm: the thread is cut at its centre.".to_string()), "{:?}", built.warnings);
    // One drawn as wide as the thread is as meant.
    let mut outer = p();
    outer.design.as_mut().unwrap().regions.push(drawn_circle(11, [40.0, 15.0], 4.0));
    outer.steps[0].region_ids = vec![10, 11];
    assert_eq!(thread_built(&outer).warnings, ["Whether the holes are there could not be checked: the steps before this one are not built."]);
    // "Looser by" moves the last pass out by half of itself.
    let loose = thread_built(&with_thread(p(), |t| {
        if let Task::Thread { looser, .. } = t {
            *looser = 0.1;
        }
    }));
    assert!((helices(&loose)[0].0 - 0.475).abs() < 1e-9, "{:?}", helices(&loose));
}

// The holes of a thread, from the stock.

/// The stock of the test board, 60 by 40 mm on cells of 0.1 mm, with a
/// hole `width` wide and `depth` deep at each of `at`: 8 mm or more is
/// right through.
fn stock_with_holes(at: &[[f64; 2]], width: f64, depth: f64) -> HeightMap {
    let mut map = HeightMap::new(60.0, 40.0, 0.1);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            if at.iter().any(|c| (x - c[0]).hypot(y - c[1]) <= width / 2.0) {
                map.z[iy * map.nx + ix] = -depth as f32;
            }
        }
    }
    map
}

fn on_stock(p: &Project, map: &HeightMap) -> Result<Built, Vec<String>> {
    build_given(p, "j", Part::Pocket, None, Some(map), &Parts::none())
}

fn tick(p: Project) -> Project {
    with_thread(p, |t| {
        if let Task::Thread { holes_there, .. } = t {
            *holes_there = true;
        }
    })
}

const NOT_CHECKED: &str = "Whether the holes are there could not be checked: the steps before this one are not built.";
const MAKE_SURE: &str = "Make sure each hole is there, 3.3 mm wide and at least 5.2 mm deep: the app did not check.";

/// A hole that is there, as wide as the cutter and 0.2 mm deeper than
/// the tool's end, is threaded; one missing, too narrow or too shallow
/// is refused, saying where it is and what to drill. With the tick "The
/// holes are already there" the stock is not asked, and the file says
/// what it counts on.
#[test]
fn a_thread_finds_its_hole_in_the_stock_or_says_what_is_wrong() {
    let p = thread_project(Some(5.0), Hand::Right);
    let at = [HOLE];
    // There, as deep as needed.
    let built = on_stock(&p, &stock_with_holes(&at, 3.3, 5.2)).unwrap();
    assert_eq!(built.warnings, Vec::<String>::new());
    assert!(!built.notes.iter().any(|n| n.starts_with("Make sure")));
    // The 0.2 mm short of the floor is asked for.
    let said = on_stock(&p, &stock_with_holes(&at, 3.3, 5.1)).unwrap_err();
    assert_eq!(said, ["The hole at X 20, Y 15 is 5.1 mm deep, and the thread needs 5.2 mm."]);
    let cases = [
        (
            stock_with_holes(&[], 3.3, 5.2),
            "There is no hole at X 20, Y 15: the stock stands 5 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5.2 mm deep.",
        ),
        (stock_with_holes(&at, 3.3, 4.1), "The hole at X 20, Y 15 is 4.1 mm deep, and the thread needs 5.2 mm."),
        (
            stock_with_holes(&at, 2.9, 6.0),
            "The hole at X 20, Y 15 is about 2.8 mm wide in the stock, and the tool is 3.15 mm.",
        ),
    ];
    for (map, sentence) in &cases {
        assert_eq!(on_stock(&p, map).unwrap_err(), [sentence.to_string()]);
        // With the tick on, a file, and the note.
        let built = on_stock(&tick(p.clone()), map).unwrap();
        assert!(built.notes.contains(&MAKE_SURE.to_string()), "{:?}", built.notes);
        assert!(built.notes.iter().any(|n| n.starts_with("The holes are taken as there")));
        assert_eq!(built.warnings, Vec::<String>::new());
        assert!(!built.before.iter().any(|b| b.starts_with("Run this after")));
    }
    // Not known: a warning and a file; with the tick, the note and no
    // warning.
    let alone = thread_built(&p);
    assert_eq!(alone.warnings, [NOT_CHECKED]);
    let ticked = thread_built(&tick(p.clone()));
    assert_eq!(ticked.warnings, Vec::<String>::new());
    assert!(ticked.notes.contains(&MAKE_SURE.to_string()));
    // What is typed is still checked with the tick on.
    let narrow = tick(with_thread(p.clone(), |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.0);
        }
    }));
    assert!(thread_refused(&narrow).contains("it does not go in"));
    // A hole that starts lower is asked from there: the material above it
    // gone over a wider disc counts as no hole above the start.
    let started = with_thread(p.clone(), |t| {
        if let Task::Thread { start_depth, depth, .. } = t {
            *start_depth = 2.0;
            *depth = Some(3.0);
        }
    });
    let mut map = stock_with_holes(&at, 6.0, 2.0);
    assert_eq!(
        on_stock(&started, &map).unwrap_err(),
        ["There is no hole at X 20, Y 15: the stock stands 3 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5.2 mm deep."]
    );
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            if (x - HOLE[0]).hypot(y - HOLE[1]) <= 1.65 {
                map.z[iy * map.nx + ix] = -5.2;
            }
        }
    }
    assert!(on_stock(&started, &map).is_ok());
}

#[test]
fn a_thread_right_through_needs_its_holes_right_through() {
    let p = thread_project(None, Hand::Left);
    let at = [HOLE];
    assert!(on_stock(&p, &stock_with_holes(&at, 3.3, 8.0)).is_ok());
    assert_eq!(
        on_stock(&p, &stock_with_holes(&at, 3.3, 7.5)).unwrap_err(),
        ["The hole at X 20, Y 15 is 7.5 mm deep, and the thread needs it right through."]
    );
    assert_eq!(
        on_stock(&p, &stock_with_holes(&[], 3.3, 8.0)).unwrap_err(),
        ["There is no hole at X 20, Y 15: the stock stands 8 mm high where the tool goes down. Drill it first, 3.3 mm wide, right through."]
    );
    let built = on_stock(&tick(p), &stock_with_holes(&[], 3.3, 8.0)).unwrap();
    assert!(built
        .notes
        .contains(&"Make sure each hole is there, 3.3 mm wide and right through: the app did not check.".to_string()));
    // A blind thread whose hole would end past the bottom wants it
    // right through.
    let deep = with_thread(thread_project(Some(7.9), Hand::Right), |_| {});
    assert_eq!(
        on_stock(&deep, &stock_with_holes(&[HOLE], 3.3, 7.9)).unwrap_err(),
        ["The hole at X 20, Y 15 is 7.9 mm deep, and the thread needs it right through."]
    );
}

#[test]
fn a_thread_says_the_first_three_holes_that_are_not_ready_and_how_many_more() {
    let mut p = thread_project(Some(5.0), Hand::Right);
    let design = p.design.as_mut().unwrap();
    for k in 0..4 {
        design.regions.push(drawn_circle(20 + k, [8.0 + 8.0 * k as f64, 30.0], 3.3));
    }
    p.steps[0].region_ids = vec![10, 20, 21, 22, 23];
    // The hole at X 20 Y 15 is there; the others are not.
    let said = on_stock(&p, &stock_with_holes(&[HOLE], 3.3, 5.2)).unwrap_err();
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(said[..3].iter().all(|s| s.starts_with("There is no hole at X ")), "{said:?}");
    assert_eq!(said[3], "1 more hole is not ready for the thread either.");
    assert!(!said.iter().any(|s| s.contains("X 20, Y 15")));
}

/// A drill as wide as the M4 thread's hole, with a row for hardwood.
fn m4_drill() -> Tool {
    Tool {
        diameter: 3.3,
        name: "Ø3.3 Drill".into(),
        ..twist_drill()
    }
}

/// The thread project in hardwood, with `before` above the thread step
/// and the tools they take, and the thread mill given a row for
/// hardwood.
fn listed_thread(before: Vec<(Step, Option<Tool>)>, holes_there: bool) -> Project {
    let mut p = thread_project(Some(5.0), Hand::Right);
    p.base.material = Material::HARDWOOD;
    let m4 = p.tools.iter_mut().find(|t| t.id == "t-m4").unwrap();
    m4.cutting[0].material = Material::HARDWOOD;
    p.steps[0].name = "Thread".into();
    if let Task::Thread { holes_there: there, .. } = &mut p.steps[0].task {
        *there = holes_there;
    }
    let thread = p.steps.remove(0);
    for (step, tool) in before {
        p.tools.extend(tool);
        p.steps.push(step);
    }
    p.steps.push(thread);
    p
}

fn step_of(id: &str, name: &str, regions: Vec<u32>, task: Task) -> Step {
    let mut step = op_project(task).steps.remove(0);
    step.id = id.into();
    step.name = name.into();
    step.region_ids = regions;
    step
}

fn drilling_at_the_hole() -> Step {
    step_of(
        "d",
        "Drill",
        vec![10],
        Task::Drill {
            depth: Some(5.2),
            depth_of: DrillDepth::FullWidth,
            start_depth: 0.0,
            pause: 0,
            tool_id: Some("t-drill".into()),
        },
    )
}

/// A pocket over a circle drawn `width` wide at the hole, `depth` deep,
/// with a 1 mm end mill.
fn pocket_at_the_hole(id: &str, name: &str, region: u32, depth: f64) -> Step {
    step_of(
        id,
        name,
        vec![region],
        Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth,
            clearing_tool_ids: vec!["t-small".into()],
            rest: false,
        },
    )
}

fn small_end_mill() -> Tool {
    Tool {
        id: "t-small".into(),
        flute_length: Some(8.0),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 300.0, 60.0, 0.4, 0.3)],
        ..Tool::new("Ø1 End mill", ToolKind::FlatEnd, 1.0)
    }
}

fn went<'a>(timeline: &'a crate::timeline::Timeline, id: &str) -> &'a crate::timeline::StepRun {
    timeline.steps.iter().find(|s| s.step_id == id).unwrap()
}

fn part_of<'a>(run: &'a crate::timeline::StepRun) -> &'a Result<Built, Vec<String>> {
    run.part.as_deref().unwrap()
}

/// A drilling then a thread: the list builds clean, the thread's file
/// names the drilling in "Run this after", and the stock after it is
/// bored to the thread's outer width over its length.
#[test]
fn a_thread_after_a_drilling_in_the_list_finds_its_hole() {
    let p = listed_thread(vec![(drilling_at_the_hole(), Some(m4_drill()))], false);
    assert!(stands_on_the_stock(&p, &p.steps[1]));
    let timeline = crate::timeline::timeline(&p).unwrap();
    let thread = went(&timeline, "j");
    let built = part_of(thread).as_ref().unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(thread.errors, Vec::<String>::new());
    assert_eq!(thread.problems, Vec::<crate::sim::SimProblem>::new());
    assert!(
        built.before.contains(&"Run this after \"Drill\" is done: it takes away material this file counts on being gone.".to_string()),
        "{:?}",
        built.before
    );
    assert!(!built.warnings.iter().any(|w| w == NOT_CHECKED));
    // As the page asks for the step's own file.
    let mut cache = crate::timeline::Cache::default();
    let listed = crate::timeline::listed_part(&p, "j", &mut cache).unwrap().unwrap();
    assert_eq!(listed.gcode, built.gcode);
    // Without the drilling: no hole, refused in the list.
    let alone = listed_thread(vec![], false);
    let timeline = crate::timeline::timeline(&alone).unwrap();
    assert_eq!(
        went(&timeline, "j").errors,
        ["There is no hole at X 20, Y 15: the stock stands 5 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5.2 mm deep."]
    );
    // The drilling suppressed is no hole either.
    let mut off = p.clone();
    off.steps[0].suppressed = true;
    let timeline = crate::timeline::timeline(&off).unwrap();
    assert!(went(&timeline, "j").errors[0].starts_with("There is no hole at X 20, Y 15"));
}

/// With the tick on and no hole in the stock, the list still builds: the
/// thread is a file with the note, and the stock after it is bored out
/// as though the hole had been there.
#[test]
fn a_thread_ticked_as_there_builds_in_the_list_without_a_hole() {
    let p = listed_thread(vec![], true);
    assert!(!stands_on_the_stock(&p, &p.steps[0]));
    let timeline = crate::timeline::timeline(&p).unwrap();
    let thread = went(&timeline, "j");
    let built = part_of(thread).as_ref().unwrap();
    assert_eq!(thread.errors, Vec::<String>::new());
    assert!(built.notes.contains(&MAKE_SURE.to_string()));
    assert!(!built.before.iter().any(|b| b.starts_with("Run this after")));
    // The tool is shown going down where there is no hole.
    assert!(!thread.segments.is_empty());
    assert_eq!(thread.problems, Vec::<crate::sim::SimProblem>::new());
    assert_eq!(thread.warnings, Vec::<String>::new());
}

/// The stock after a thread is bored to its outer width: a later pocket
/// as wide inside it finds nothing there to cut, where after the
/// drilling alone it cuts the ring between the drill and the thread.
#[test]
fn a_later_pocket_counts_the_threads_ring_as_gone() {
    let list = |thread_on: bool| {
        let mut p = listed_thread(vec![(drilling_at_the_hole(), Some(m4_drill()))], false);
        p.tools.push(small_end_mill());
        p.design.as_mut().unwrap().regions.push(drawn_circle(30, HOLE, 3.9));
        p.steps.push(pocket_at_the_hole("q", "Pocket", 30, 4.5));
        p.steps[1].suppressed = !thread_on;
        let timeline = crate::timeline::timeline(&p).unwrap();
        let pocket = went(&timeline, "q");
        assert_eq!(pocket.errors, Vec::<String>::new());
        (pocket.feed_minutes.unwrap(), pocket.air_minutes.unwrap())
    };
    let (feed, air) = list(true);
    assert!(air > 0.97 * feed, "{air} of {feed}");
    let (feed, air) = list(false);
    assert!(air < 0.9 * feed, "{air} of {feed}");
}

/// A hole made by a pocket, or bored round a helix by one, is found as
/// a drilled one is, and the pocket named.
#[test]
fn a_thread_finds_a_hole_a_pocket_made() {
    for helix in [false, true] {
        let mut p = listed_thread(vec![(pocket_at_the_hole("q", "Bore", 31, 5.2), Some(small_end_mill()))], false);
        p.design.as_mut().unwrap().regions.push(drawn_circle(31, HOLE, 3.4));
        p.setup.helix = helix;
        let timeline = crate::timeline::timeline(&p).unwrap();
        let thread = went(&timeline, "j");
        assert_eq!(thread.errors, Vec::<String>::new(), "helix {helix}");
        let built = part_of(thread).as_ref().unwrap();
        assert!(
            built.before.contains(&"Run this after \"Bore\" is done: it takes away material this file counts on being gone.".to_string()),
            "{:?}",
            built.before
        );
        if helix {
            let bore = part_of(went(&timeline, "q")).as_ref().unwrap();
            assert!(bore.gcode.contains("G2 ") || bore.gcode.contains("G3 "), "no helix in the bore");
        }
    }
}

// A thread tied to a part's holes.

/// The thread mill for M4×0.7 with a row for hardwood.
fn m4_in_hardwood() -> Tool {
    let mut tool = m4_thread_mill();
    tool.cutting[0].material = Material::HARDWOOD;
    tool
}

/// A thread step for M4×0.7 tied to the model, of these shapes: its own
/// numbers, which it does not use, would thread 1 mm from the surface in
/// a hole 9 mm wide.
fn tied_thread(id: &str, shapes: Vec<u32>, holes_there: bool) -> Step {
    tied_step(
        id,
        shapes,
        Task::Thread {
            diameter: 4.0,
            pitch: 0.7,
            hand: Hand::Right,
            depth: Some(1.0),
            start_depth: 0.0,
            hole: Some(9.0),
            holes_there,
            passes: Some(1),
            spring: false,
            looser: 0.0,
            tool_id: Some("t-m4".into()),
        },
    )
}

/// `with_holes_and_edges`, with three holes 3.3 mm wide from the first
/// part's top, 2 mm below the surface: one with a flat floor 1 mm above
/// the stock's bottom (40, at 25, 10), one right through (41, at 35,
/// 18), and one ending in a point of 118 degrees, its full width down to
/// 3 mm above the bottom (42, at 40, 10); and the M4 thread mill and the
/// 3.3 mm drill.
fn with_thread_holes(steps: Vec<Step>) -> Project {
    let mut p = with_holes_and_edges(vec![]);
    flat_hole(&mut p, 40, [25.0, 10.0], 3.3, 6.0, 1.0);
    through_hole(&mut p, 41, [35.0, 18.0], 3.3, 6.0);
    another_shape(&mut p, 11, 42, circle_ring([40.0, 10.0], 3.3), |f| {
        f.top = Some(6.0);
        f.floor = 3.0;
        f.hole = Some(crate::project::HoleShape {
            diameter: 3.3,
            end: crate::project::HoleEnd::Point,
            angle: Some(118.0),
            tip: Some(3.0 - 1.65 / 59f64.to_radians().tan()),
        });
    });
    p.tools.push(m4_in_hardwood());
    p.tools.push(Tool { id: "t-drill33".into(), ..m4_drill() });
    p.steps = steps;
    p.validate().unwrap();
    p
}

/// How deep the thread mill goes in the hole at `at`, and how high it
/// comes there while it cuts, mm below the surface.
fn thread_span(built: &Built, at: [f64; 2]) -> (f64, f64) {
    let (mut low, mut high) = (f64::MIN, f64::MAX);
    for m in &built.program.moves {
        if let Move::Arc { to, center, .. } = m {
            if distance(*center, at) < 1e-6 {
                low = low.max(-to[2]);
                high = high.min(-to[2]);
            }
        }
    }
    (low, high)
}

/// A thread tied to the part takes each hole's place, length and width
/// from the part: a flat-bottomed hole threaded to 0.2 mm short of its
/// floor, one right through past the stock's bottom by the pitch, one
/// ending in a point to 0.2 mm short of where its full width ends, each
/// from where its material begins. The numbers typed into the task are
/// not used. If this fails, a thread tied to the part goes to the
/// typed depth, into a hole's point, or short of a hole right through.
#[test]
fn a_thread_tied_to_the_part_takes_its_lengths_from_each_hole() {
    let p = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], false)]);
    let built = build(&p, "t", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
    let through = p.steps[0].setup.as_ref().unwrap_or(&p.setup).through_cut;
    // The tool's end goes down the middle to the bottom; the helix comes
    // up to the start, 2 mm below the surface, or above by less than a
    // pitch.
    let lowest = |at: [f64; 2]| -cut_over(&built, at, 0.01).0;
    assert!((lowest([25.0, 10.0]) - 6.8).abs() < 1e-6, "{}", lowest([25.0, 10.0]));
    assert!((lowest([35.0, 18.0]) - (8.0 + through + 0.7)).abs() < 1e-3, "{}", lowest([35.0, 18.0]));
    assert!((lowest([40.0, 10.0]) - 4.8).abs() < 1e-6, "{}", lowest([40.0, 10.0]));
    for at in [[25.0, 10.0], [35.0, 18.0], [40.0, 10.0]] {
        let (low, high) = thread_span(&built, at);
        assert!(high <= 2.0 + 1e-6 && high > 2.0 - 0.7, "{at:?}: {high}");
        assert!(low <= lowest(at) + 1e-6, "{at:?}: {low}");
    }
    // Not known, the holes are not checked, and the spoilboard is for
    // the hole right through.
    assert!(built.warnings.contains(&NOT_CHECKED.to_string()), "{:?}", built.warnings);
    assert!(built.before.iter().any(|b| b.starts_with("Put a spoilboard under the stock")), "{:?}", built.before);
    assert!(built.before.iter().any(|b| b.contains("2 mm")), "the material above the holes: {:?}", built.before);
    // A depth typed for a hole is where its full width ends: right
    // through when typed past the stock.
    let mut typed = p.clone();
    let tie = typed.steps[0].from_model.as_mut().unwrap();
    tie.depths.insert(40, 5.0);
    tie.depths.insert(42, 9.0);
    let built = build(&typed, "t", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
    let lowest = |at: [f64; 2]| -cut_over(&built, at, 0.01).0;
    assert!((lowest([25.0, 10.0]) - 4.8).abs() < 1e-6, "{}", lowest([25.0, 10.0]));
    assert!((lowest([40.0, 10.0]) - (8.0 + through + 0.7)).abs() < 1e-3, "{}", lowest([40.0, 10.0]));
}

/// Each hole is looked for in the stock as wide and as deep as the part
/// has it; with the tick on, the note says what is counted on. A hole
/// the part has too narrow for the thread mill is refused, naming it.
/// If this fails, a tied thread asks the stock for the typed hole, or
/// threads a hole its tool does not go into.
#[test]
fn a_thread_tied_to_the_part_asks_the_stock_for_the_parts_holes() {
    let p = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], false)]);
    let (width, height) = p.design.as_ref().unwrap().placed_size();
    let map = HeightMap::new(width, height, 0.1);
    assert_eq!(
        build_given(&p, "t", Part::Pocket, None, Some(&map), &Parts::none()).unwrap_err(),
        [
            "There is no hole at X 25, Y 10: the stock stands 6.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 7 mm deep.",
            "There is no hole at X 35, Y 18: the stock stands 8 mm high where the tool goes down. Drill it first, 3.3 mm wide, right through.",
            "There is no hole at X 40, Y 10: the stock stands 4.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5 mm deep.",
        ]
    );
    let ticked = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], true)]);
    let built = build_given(&ticked, "t", Part::Pocket, None, Some(&map), &Parts::none()).unwrap();
    assert!(
        built
            .notes
            .contains(&"Make sure each hole is there, as wide and as deep as the part has it: the app did not check.".to_string()),
        "{:?}",
        built.notes
    );
    // One hole alone: its own numbers.
    let one = with_thread_holes(vec![tied_thread("t", vec![40], true)]);
    let built = build(&one, "t", Part::Pocket).unwrap();
    assert!(
        built.notes.contains(&"Make sure each hole is there, 3.3 mm wide and at least 7 mm deep: the app did not check.".to_string()),
        "{:?}",
        built.notes
    );
    // A hole of the part 3 mm wide: the 3.15 mm thread mill does not go
    // in, and the shape is named.
    let mut narrow = with_thread_holes(vec![]);
    flat_hole(&mut narrow, 43, [30.0, 20.0], 3.0, 6.0, 2.0);
    narrow.steps = vec![tied_thread("t", vec![40, 43], true)];
    assert_eq!(
        build(&narrow, "t", Part::Pocket).unwrap_err(),
        ["Shape 43 is a hole 3 mm wide, and \"M4×0.7 Thread Mill 12 reach\" is 3.15 mm across its teeth: it does not go in."]
    );
    // A hole 0.1 mm deep has no room for a thread 0.2 mm short of its
    // floor.
    let mut shallow = with_thread_holes(vec![]);
    flat_hole(&mut shallow, 44, [30.0, 20.0], 3.3, 6.0, 5.9);
    shallow.steps = vec![tied_thread("t", vec![44], true)];
    assert_eq!(
        build(&shallow, "t", Part::Pocket).unwrap_err(),
        ["Shape 44 is too shallow to thread: it starts 2 mm deep, and the thread would end 1.9 mm deep."]
    );
    // A shape that is no round hole is not threaded.
    let area = with_thread_holes(vec![tied_thread("t", vec![11], true)]);
    assert_eq!(
        build(&area, "t", Part::Pocket).unwrap_err(),
        ["Shape 11 is an area with no round hole, which a thread with depths from the part does not cut."]
    );
}

/// A tied drilling then a tied thread of the same holes: the list builds
/// clean, the thread naming the drilling in "Run this after". Where the
/// drilling could not be made, the thread says so beside "no hole", as
/// a pocket that clears only what is left says what it was worked out
/// without. If this fails, the owner is told only that there is no hole
/// when the drilling above is what failed.
#[test]
fn a_tied_thread_after_a_tied_drilling_in_the_list_and_without_it() {
    let drilling = |tool: &str| Step {
        name: "Drill".into(),
        ..tied_drilling("d", vec![41, 42], tool)
    };
    let p = with_thread_holes(vec![drilling("t-drill33"), tied_thread("t", vec![41, 42], false)]);
    assert!(stands_on_the_stock(&p, &p.steps[1]));
    let timeline = crate::timeline::timeline(&p).unwrap();
    assert_eq!(went(&timeline, "d").errors, Vec::<String>::new());
    let thread = went(&timeline, "t");
    assert_eq!(thread.errors, Vec::<String>::new());
    let built = part_of(thread).as_ref().unwrap();
    assert!(
        built.before.contains(&"Run this after \"Drill\" is done: it takes away material this file counts on being gone.".to_string()),
        "{:?}",
        built.before
    );
    assert!(!built.warnings.iter().any(|w| w == NOT_CHECKED));
    assert_eq!(thread.problems, Vec::<crate::sim::SimProblem>::new());
    // The drilling with no such tool: it fails, and the thread says so.
    let failed = with_thread_holes(vec![drilling("t-none"), tied_thread("t", vec![41, 42], false)]);
    let timeline = crate::timeline::timeline(&failed).unwrap();
    assert!(!went(&timeline, "d").errors.is_empty());
    assert_eq!(
        went(&timeline, "t").errors,
        [
            "There is no hole at X 35, Y 18: the stock stands 8 mm high where the tool goes down. Drill it first, 3.3 mm wide, right through.",
            "There is no hole at X 40, Y 10: the stock stands 4.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5 mm deep.",
            "\"Drill\" further up the list could not be made, so the holes are looked for without it.",
        ]
    );
    // Suppressed, it is no failure: "no hole" alone.
    let mut off = p.clone();
    off.steps[0].suppressed = true;
    let timeline = crate::timeline::timeline(&off).unwrap();
    let errors = &went(&timeline, "t").errors;
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors.iter().all(|e| e.starts_with("There is no hole")), "{errors:?}");
}

// Mends after the review of the thread's core half.

/// The thread project with its thread mill changed.
fn with_mill(p: Project, change: impl FnOnce(&mut Tool)) -> Project {
    let mut p = p;
    change(p.tools.iter_mut().find(|t| t.id == "t-m4").unwrap());
    p
}

/// The thread project as an M8×1.25 thread in a hole `hole` wide, with
/// a thread mill 2 mm across its teeth, in `passes` passes.
fn m8_with_a_small_mill(hole: f64, passes: u32) -> Project {
    let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { diameter, pitch, hole: h, passes: n, .. } = t {
            (*diameter, *pitch, *h, *n) = (8.0, 1.25, Some(hole), Some(passes));
        }
    });
    with_mill(p, |m| {
        m.diameter = 2.0;
        m.thread_diameter = None;
        m.shank_diameter = 3.175;
    })
}

/// A hole much narrower than the thread's bore: a pass that would cut
/// more than half the tool's width into the wall is refused, saying to
/// drill wider or take more passes; one narrower than the smallest bore
/// whose passes the tool can take is warned of, with what the first
/// pass cuts. If this fails, a 2 mm cutter is sent 1.8 mm into the wall
/// of a 3 mm hole for an M8 thread with nothing said.
#[test]
fn a_hole_much_narrower_than_the_threads_bore_is_refused_or_warned_of() {
    assert_eq!(
        thread_refused(&m8_with_a_small_mill(3.0, 2)),
        "The first pass would cut 1.77 mm into the wall of the hole, more than half the width of \"M4×0.7 Thread Mill 12 reach\", 1 mm. Drill the hole wider or take more passes."
    );
    // In enough passes it is cut, and the narrow hole is said.
    let built = thread_built(&m8_with_a_small_mill(3.0, 8));
    assert!(
        built.warnings.contains(&"The hole is 3 mm wide, under the 6.65 mm M8×1.25 wants at the least: the first pass cuts 0.88 mm into the wall.".to_string()),
        "{:?}",
        built.warnings
    );
    // The usual drill: nothing said of it.
    let built = thread_built(&m8_with_a_small_mill(6.8, 2));
    assert!(!built.warnings.iter().any(|w| w.contains("wants at the least")), "{:?}", built.warnings);
}

/// A tip angle given as 0 is none given: the tool is taken as of the
/// profile's 60. Any other angle is refused. A flat of 0 on the teeth
/// is a sharp tooth, run out by its whole reach.
#[test]
fn a_tip_angle_of_0_is_none_and_a_tip_flat_of_0_is_a_sharp_tooth() {
    let p = tick(thread_project(Some(5.0), Hand::Right));
    thread_built(&with_mill(p.clone(), |m| m.tip_angle = Some(0.0)));
    thread_built(&with_mill(p.clone(), |m| m.tip_angle = None));
    assert_eq!(
        thread_refused(&with_mill(p.clone(), |m| m.tip_angle = Some(55.0))),
        "The teeth of \"M4×0.7 Thread Mill 12 reach\" are 55°, and a thread here has a 60° profile."
    );
    let sharp = thread_built(&with_mill(p.clone(), |m| m.tip_flat = Some(0.0)));
    let blunt = thread_built(&p);
    let last = |b: &Built| helices(b).last().unwrap().0;
    // Out by 0.866 × P / 8 less what was taken back for the size.
    assert!(last(&sharp) > last(&blunt) + 0.01, "{} {}", last(&sharp), last(&blunt));
    assert!(sharp.notes.iter().any(|n| n.starts_with("Taken back for the cutter's size: 0.")), "{:?}", sharp.notes);
}

/// "an M4 thread", as the plan says it; and where "Looser by" is what
/// leaves the tool no circle, that is what is said.
#[test]
fn a_thread_is_said_as_the_plan_says_it_and_a_fit_too_tight_is_said_so() {
    let p = with_thread(tick(thread_project(Some(5.0), Hand::Right)), |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(4.0);
        }
    });
    assert_eq!(thread_refused(&p), "The hole is 4 mm wide: nothing is left for an M4 thread.");
    // A tool of 3.9 mm runs on a circle of 0.05 mm, and 0.2 tighter on
    // none.
    let tight = with_mill(
        with_thread(tick(thread_project(Some(5.0), Hand::Right)), |t| {
            if let Task::Thread { hole, looser, .. } = t {
                (*hole, *looser) = (Some(3.95), -0.2);
            }
        }),
        |m| m.diameter = 3.9,
    );
    assert_eq!(
        thread_refused(&tight),
        "Looser by -0.2 mm leaves \"M4×0.7 Thread Mill 12 reach\" no room to go round inside an M4 thread: make the fit less tight."
    );
    let as_drawn = with_thread(tight, |t| {
        if let Task::Thread { looser, .. } = t {
            *looser = 0.0;
        }
    });
    assert!(build(&as_drawn, "j", Part::Pocket).is_ok());
    // A fine thread keeps its pitch in its name.
    let fine = with_mill(
        with_thread(tick(thread_project(Some(5.0), Hand::Right)), |t| {
            if let Task::Thread { diameter, pitch, hole, .. } = t {
                (*diameter, *pitch, *hole) = (8.0, 1.0, Some(8.0));
            }
        }),
        |m| m.diameter = 6.0,
    );
    assert_eq!(thread_refused(&fine), "The hole is 8 mm wide: nothing is left for an M8×1 thread.");
}

/// A neck given that would rub the threaded wall on the last pass is
/// refused; one that clears it, and none given, are not.
#[test]
fn a_neck_that_would_rub_the_wall_is_refused() {
    let p = tick(thread_project(Some(5.0), Hand::Right));
    thread_built(&with_mill(p.clone(), |m| m.neck_diameter = Some(2.4)));
    thread_built(&with_mill(p.clone(), |m| m.neck_diameter = None));
    assert_eq!(
        thread_refused(&with_mill(p.clone(), |m| m.neck_diameter = Some(2.6))),
        "The neck of \"M4×0.7 Thread Mill 12 reach\" is 2.6 mm wide: on the last pass it would rub the wall of the 3.3 mm hole above its teeth. Choose a thread mill with a slimmer neck."
    );
    // A thread no longer than the teeth are tall keeps the neck out.
    let short = with_thread(p, |t| {
        if let Task::Thread { depth, .. } = t {
            *depth = Some(0.6);
        }
    });
    thread_built(&with_mill(short, |m| m.neck_diameter = Some(2.6)));
}

/// A pass whose centre would be fed under 1 mm/min is refused, never
/// written as F0.
#[test]
fn a_feed_too_slow_to_write_is_refused() {
    let p = with_mill(tick(thread_project(Some(5.0), Hand::Right)), |m| m.cutting[0].feed = 0.5);
    assert_eq!(
        thread_refused(&p),
        "On its circle of 0.425 mm, \"M4×0.7 Thread Mill 12 reach\" would be fed only 0.5 mm/min at its centre to keep its teeth at 2 mm/min: choose a narrower thread mill, or give its row a faster feed."
    );
}

/// A left-hand thread starting below the surface, in two passes and the
/// last again: each pass goes down from the top of its helix to the
/// bottom, out of the hole up the middle after it, and the passes widen.
#[test]
fn a_left_hand_thread_from_below_the_surface_in_passes() {
    let p = with_thread(tick(thread_project(Some(3.0), Hand::Left)), |t| {
        if let Task::Thread { start_depth, passes, spring, .. } = t {
            (*start_depth, *passes, *spring) = (2.0, Some(2), true);
        }
    });
    let built = thread_built(&p);
    let radii: Vec<f64> = helices(&built).iter().map(|h| h.0).collect();
    assert_eq!(radii.len(), 3, "{radii:?}");
    assert!(radii[0] < radii[1] && (radii[1] - radii[2]).abs() < 1e-9, "{radii:?}");
    let clearance = p.steps[0].setup.as_ref().unwrap_or(&p.setup).plunge_clearance;
    let mut arcs_since = 0;
    let mut lowest = f64::MAX;
    let mut highest = f64::MIN;
    for m in &built.program.moves {
        match m {
            Move::Arc { to, .. } => {
                arcs_since += 1;
                lowest = lowest.min(to[2]);
                highest = highest.max(to[2]);
            }
            Move::Rapid { to } if arcs_since > 0 => {
                // Up the middle, to above where the holes start.
                assert!((to[2] - (-2.0 + clearance)).abs() < 1e-6 || to[2] >= -2.0 + clearance, "{to:?}");
                arcs_since = 0;
            }
            _ => {}
        }
    }
    assert!((lowest + 5.0).abs() < 1e-6, "{lowest}");
    assert!(highest <= -2.0 + 0.7 && highest >= -2.0 - 1e-6, "{highest}");
}

/// Two drawn holes: the nearer to the origin first, the tool out of the
/// first before it goes to the second, and never sideways at full speed
/// below the surface.
#[test]
fn two_drawn_holes_are_threaded_one_after_the_other_out_of_the_material() {
    let mut p = tick(thread_project(Some(5.0), Hand::Right));
    p.design.as_mut().unwrap().regions.push(drawn_circle(11, [8.0, 6.0], 3.3));
    p.steps[0].region_ids = vec![10, 11];
    let built = thread_built(&p);
    let mut at = [0.0, 0.0, crate::gcode::TOOL_CHANGE_Z];
    let mut order: Vec<[f64; 2]> = Vec::new();
    for m in &built.program.moves {
        match m {
            Move::RapidXy { to } => at = [to[0], to[1], at[2]],
            Move::Rapid { to } => {
                let sideways = (to[0] - at[0]).hypot(to[1] - at[1]) > 1e-9;
                assert!(!sideways || (at[2] > 0.0 && to[2] > 0.0), "a rapid sideways in the material, {at:?} to {to:?}");
                at = *to;
            }
            Move::Feed { to, .. } => at = *to,
            Move::Arc { to, center, .. } => {
                if order.last().is_none_or(|c| distance(*c, *center) > 1.0) {
                    order.push(*center);
                }
                at = *to;
            }
            _ => {}
        }
    }
    // Each centre a lead in's half circle away from the hole's: the
    // nearer hole's arcs first.
    assert!(distance(order[0], [8.0, 6.0]) < 1.0, "{order:?}");
    assert!(distance(*order.last().unwrap(), HOLE) < 1.0, "{order:?}");
    assert!(order.iter().all(|c| distance(*c, [8.0, 6.0]) < 1.0 || distance(*c, HOLE) < 1.0));
    let switches = order.windows(2).filter(|w| distance(w[0], w[1]) > 5.0).count();
    assert_eq!(switches, 1, "{order:?}");
}

/// A hole at an odd place, a fine pitch and the work origin in the
/// stock's middle: the file passes the firmware's rules and reads back
/// with the thread round the hole where it was drawn.
#[test]
fn an_odd_hole_with_a_fine_pitch_reads_back_from_another_origin() {
    let at = [12.3457, 7.8913];
    let mut p = tick(with_thread(thread_project(Some(4.0), Hand::Right), |t| {
        if let Task::Thread { diameter, pitch, .. } = t {
            (*diameter, *pitch) = (2.5, 0.45);
        }
    }));
    p.design.as_mut().unwrap().regions.retain(|r| r.id != 10);
    p.design.as_mut().unwrap().regions.push(drawn_circle(10, at, 2.05));
    p.base.origin = crate::project::WorkOrigin {
        x: crate::project::OriginX::Middle,
        y: crate::project::OriginY::Middle,
        ..Default::default()
    };
    let p = with_mill(p, |m| {
        m.diameter = 1.6;
        m.thread_diameter = Some(2.5);
        m.shank_diameter = 3.175;
    });
    let built = thread_built(&p);
    assert_eq!(crate::post::carvera::lint(&built.gcode), Vec::<String>::new());
    let (w, h) = p.design.as_ref().unwrap().placed_size();
    let read = crate::gcode::interpret_at(&built.gcode, [w / 2.0, h / 2.0, 0.0]).unwrap();
    let cut: Vec<&crate::gcode::Segment> = read.segments.iter().filter(|s| !s.rapid && s.to[2] < 0.0).collect();
    assert!(!cut.is_empty());
    let far = cut.iter().map(|s| distance([s.to[0], s.to[1]], at)).fold(0.0, f64::max);
    let last = helices_round(&built, at).last().unwrap().0;
    assert!((far - last).abs() < 2e-3, "{far} {last}");
    let lowest = cut.iter().map(|s| s.to[2]).fold(f64::MAX, f64::min);
    assert!((lowest + 4.0).abs() < 1e-3, "{lowest}");
}

/// The passes round a hole at `at`, as [`helices`] gives them round the
/// usual one.
fn helices_round(built: &Built, at: [f64; 2]) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut in_helix = false;
    for m in &built.program.moves {
        match m {
            Move::Arc { to, center, feed, .. } if distance(*center, at) < 1e-6 => {
                if !in_helix {
                    out.push((distance(*center, [to[0], to[1]]), *feed));
                }
                in_helix = true;
            }
            _ => in_helix = false,
        }
    }
    out
}

/// A hole at the stock's edge is judged over the cells of the disc that
/// are in the stock; one off the stock altogether has nothing to cut.
#[test]
fn a_hole_at_the_stocks_edge_or_off_it_is_judged_on_the_stock_there() {
    let edge = [0.5, 15.0];
    assert_eq!(hole_in_stock(&stock_with_holes(&[edge], 3.3, 5.2), edge, 1.575, 0.0, 5.2), HoleInStock::Ready);
    assert_eq!(
        hole_in_stock(&stock_with_holes(&[], 3.3, 5.2), edge, 1.575, 0.0, 5.2),
        HoleInStock::Missing { top: 0.0 }
    );
    assert_eq!(
        hole_in_stock(&stock_with_holes(&[edge], 3.3, 4.0), edge, 1.575, 0.0, 5.2),
        HoleInStock::Shallow { depth: 4.0 }
    );
    // At the far corner, half off both ways.
    let corner = [59.9, 39.9];
    assert_eq!(hole_in_stock(&stock_with_holes(&[corner], 3.3, 5.2), corner, 1.575, 0.0, 5.2), HoleInStock::Ready);
    assert_eq!(hole_in_stock(&stock_with_holes(&[], 3.3, 5.2), [-10.0, -10.0], 1.575, 0.0, 5.2), HoleInStock::Ready);
    assert_eq!(hole_in_stock(&stock_with_holes(&[], 3.3, 5.2), [80.0, 15.0], 1.575, 0.0, 5.2), HoleInStock::Ready);
}

/// The list taken through again and again on one cache: an earlier
/// drilling made shallower makes the thread's refusal come, made deep
/// enough again takes it away, and the tick "The holes are already
/// there" does as well. If this fails, a thread keeps a refusal, or a
/// file, from a list that has changed since.
#[test]
fn a_thread_hears_of_an_earlier_drilling_changed_on_a_kept_cache() {
    let mut p = listed_thread(vec![(drilling_at_the_hole(), Some(m4_drill()))], false);
    let mut cache = crate::timeline::Cache::default();
    let errors = |p: &Project, cache: &mut crate::timeline::Cache| {
        let t = crate::timeline::timeline_with(p, cache, None).unwrap();
        went(&t, "j").errors.clone()
    };
    assert_eq!(errors(&p, &mut cache), Vec::<String>::new());
    let depth = |p: &mut Project, d: f64| {
        if let Task::Drill { depth, .. } = &mut p.steps[0].task {
            *depth = Some(d);
        }
    };
    depth(&mut p, 3.0);
    assert_eq!(errors(&p, &mut cache), ["The hole at X 20, Y 15 is 3 mm deep, and the thread needs 5.2 mm."]);
    if let Task::Thread { holes_there, .. } = &mut p.steps[1].task {
        *holes_there = true;
    }
    assert_eq!(errors(&p, &mut cache), Vec::<String>::new());
    if let Task::Thread { holes_there, .. } = &mut p.steps[1].task {
        *holes_there = false;
    }
    assert_eq!(errors(&p, &mut cache), ["The hole at X 20, Y 15 is 3 mm deep, and the thread needs 5.2 mm."]);
    depth(&mut p, 5.2);
    assert_eq!(errors(&p, &mut cache), Vec::<String>::new());
}

/// Tied, a hole whose floor is the stock's bottom is needed only as
/// deep as the tool goes, which a hole can be drilled to; a hole
/// through a part lifted off the stock's bottom is threaded to 0.2 mm
/// short of the part's bottom, and needed down to it.
#[test]
fn a_tied_hole_on_the_stocks_bottom_or_through_a_lifted_part_is_threaded_short_of_it() {
    let mut p = with_thread_holes(vec![]);
    flat_hole(&mut p, 45, [30.0, 20.0], 3.3, 6.0, 0.0);
    another_shape(&mut p, 20, 46, circle_ring([60.0, 22.5], 3.3), |f| {
        f.kind = crate::project::FeatureKind::Area;
        f.top = Some(7.5);
        f.floor = 1.5;
        f.hole = Some(crate::project::HoleShape {
            diameter: 3.3,
            end: crate::project::HoleEnd::Through,
            angle: None,
            tip: None,
        });
    });
    p.steps = vec![tied_thread("t", vec![45, 46], false)];
    p.validate().unwrap();
    let built = build(&p, "t", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
    let lowest = |at: [f64; 2]| -cut_over(&built, at, 0.01).0;
    assert!((lowest([30.0, 20.0]) - 7.8).abs() < 1e-6, "{}", lowest([30.0, 20.0]));
    assert!((lowest([60.0, 22.5]) - 6.3).abs() < 1e-6, "{}", lowest([60.0, 22.5]));
    assert!(!built.before.iter().any(|b| b.starts_with("Put a spoilboard")), "{:?}", built.before);
    let (width, height) = p.design.as_ref().unwrap().placed_size();
    let map = HeightMap::new(width, height, 0.1);
    assert_eq!(
        build_given(&p, "t", Part::Pocket, None, Some(&map), &Parts::none()).unwrap_err(),
        [
            "There is no hole at X 30, Y 20: the stock stands 7.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 7.8 mm deep.",
            "There is no hole at X 60, Y 22.5: the stock stands 6.3 mm high where the tool goes down. Drill it first, 3.3 mm wide and 6.5 mm deep.",
        ]
    );
}

/// A tied shape that gives no hole's width is refused, saying so; and
/// where every shape is left out, the refusal says that and why. If this
/// fails, a tied thread is refused with nothing said.
#[test]
fn a_tied_thread_with_nothing_to_thread_says_why() {
    let mut p = with_thread_holes(vec![]);
    another_shape(&mut p, 11, 47, circle_ring([30.0, 20.0], 3.3), |f| {
        f.kind = crate::project::FeatureKind::Hole;
        f.top = Some(6.0);
        f.floor = 2.0;
    });
    // Refused as the project is read; built as it stands.
    p.steps = vec![tied_thread("t", vec![47], true)];
    assert_eq!(
        build(&p, "t", Part::Pocket).unwrap_err(),
        ["Shape 47 is a hole whose width the part does not give, so it is not threaded."]
    );
    // Its one hole typed to start below where it ends, and one whose
    // centre is off the stock: each said.
    let mut none = with_thread_holes(vec![tied_thread("t", vec![40], true)]);
    none.steps[0].from_model.as_mut().unwrap().starts.insert(40, 7.5);
    assert_eq!(
        build(&none, "t", Part::Pocket).unwrap_err(),
        ["Shape 40 has nothing to cut: the start typed, 7.5 mm, is not above where its cut ends, 7 mm."]
    );
    let mut off = with_thread_holes(vec![]);
    flat_hole(&mut off, 48, [-4.0, 10.0], 3.3, 6.0, 2.0);
    off.steps = vec![tied_thread("t", vec![48], true)];
    assert_eq!(
        build(&off, "t", Part::Pocket).unwrap_err(),
        ["The centre of shape 48 lies outside the stock, so it is not threaded."]
    );
}
