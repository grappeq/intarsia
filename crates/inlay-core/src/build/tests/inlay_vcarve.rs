use super::*;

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

pub(super) fn set_clearing(p: &mut Project, ids: &[&str]) {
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
pub(super) fn compare(a: &HeightMap, b: &HeightMap, tolerance: f32) -> (f32, f64) {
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

pub(super) fn set_cut_out(p: &mut Project, on: bool, with_tabs: bool) {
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
pub(super) const GROWN: f64 = 2.0 * 9.0;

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

/// The lowest and highest the moves of a file cut.
pub(super) fn cut_range(built: &Built) -> (f64, f64) {
    let cuts = cuts(built);
    (
        cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min),
        cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max),
    )
}

pub(super) fn set_inlay_start(p: &mut Project, start: f64) {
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
fn a_vcarves_finer_points_change_the_cut_and_the_check_a_lower_ridge() {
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
}

/// The second part of the one above: the same `usual` project.
#[test]
fn a_vcarves_finer_points_change_the_cut_and_the_check_where_the_face_is_judged() {
    let usual = vcarve_project(false);
    // The face is judged where the inlay says.
    let mut deep = usual.clone();
    if let Task::Vcarve { tuning, .. } = &mut deep.steps[0].task {
        tuning.trim_depth = 0.4;
    }
    assert_eq!(check_fit(&usual, "j").unwrap().fit.report.trim_depth, 0.1);
    assert_eq!(check_fit(&deep, "j").unwrap().fit.report.trim_depth, 0.4);
}

/// The third part of the one above: the same `usual` project.
#[test]
fn a_vcarves_finer_points_change_the_cut_and_the_check_a_tool_change_counts_for_the_machine() {
    let usual = vcarve_project(false);
    let before = preview(&usual, "j", Part::Pocket).unwrap();
    assert!(!before.built.warnings.iter().any(|w| w.contains("apart")));
    // A tool change counts for what the machine says it takes.
    assert_eq!(before.built.stats.tool_change_minutes, 0.0);
    let mut timed = usual.clone();
    timed.machine.tool_change_seconds = 90.0;
    let stats = preview(&timed, "j", Part::Pocket).unwrap().built.stats;
    assert_eq!(stats.tool_change_minutes, 1.5 * stats.tool_changes as f64);
    assert_eq!(stats.minutes, before.built.stats.minutes);
}

/// A V-carve inlay whose V-bit or clearing end mill steps down by no number
/// above 0 is refused in words, for its pocket and its plug, and so is the
/// end mill chosen only to cut the plug out of its board.
#[test]
fn a_v_carve_inlay_refuses_a_stepdown_that_is_not_above_0() {
    for clearing in [false, true] {
        let p = vcarve_project(clearing);
        for part in [Part::Pocket, Part::Plug] {
            assert!(build(&p, "j", part).is_ok(), "{clearing} {part:?}");
            refuses_bad_stepdowns(&p, "j", part, "t-vbit");
            if clearing {
                refuses_bad_stepdowns(&p, "j", part, "t-endmill");
            }
        }
    }
    let mut cut_out = vcarve_project(false);
    let mut wide = big_end_mill();
    wide.flute_length = Some(20.0);
    cut_out.tools.push(wide);
    cut_out.steps[0].cut_out_tool_id = Some("t-big".into());
    set_cut_out(&mut cut_out, true, true);
    assert!(build(&cut_out, "j", Part::Plug).is_ok());
    refuses_bad_stepdowns(&cut_out, "j", Part::Plug, "t-big");
}
