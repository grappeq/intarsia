use super::*;
use crate::project::{
    BaseStock, Design, DesignRegion, OriginX, OriginY, Step, WorkOrigin, DEFAULT_TIP_CLEARANCE,
};
use crate::tools::fixtures::{end_mill, v_bit};
use crate::tools::CuttingSettings;
mod thread;
use self::thread::*;
mod origin;
use self::origin::*;
mod golden;
use self::golden::*;
mod down_to_part;
mod reach;
mod levels;
mod tied_pocket_contour;
mod tied_drill_chamfer;
mod drill;
mod contour_tabs;
mod contour;
use self::levels::*;
use self::reach::*;
use self::tied_pocket_contour::*;
use self::tied_drill_chamfer::*;
use self::drill::*;
use self::contour_tabs::*;
use self::contour::*;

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
