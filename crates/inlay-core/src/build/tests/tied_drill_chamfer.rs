use super::*;
use crate::ops::chamfer;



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

pub(super) fn circle_ring(at: [f64; 2], diameter: f64) -> Vec<Point> {
    crate::geom::fixtures::circle(at[0], at[1], diameter / 2.0, 64)
}

/// A model's shape like `like`, as another of the same part or another.
pub(super) fn another_shape(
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
pub(super) fn with_holes_and_edges(steps: Vec<Step>) -> Project {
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

pub(super) fn tied_drilling(id: &str, shapes: Vec<u32>, tool: &str) -> Step {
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

pub(super) fn tied_chamfer(id: &str, shapes: Vec<u32>, tool: &str) -> Step {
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
pub(super) fn cut_over(built: &Built, at: [f64; 2], r: f64) -> (f64, f64) {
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
pub(super) fn with_plain_edges(steps: Vec<Step>) -> Project {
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

pub(super) fn flat_hole(p: &mut Project, id: u32, at: [f64; 2], diameter: f64, top: f64, floor: f64) {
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

pub(super) fn through_hole(p: &mut Project, id: u32, at: [f64; 2], diameter: f64, top: f64) {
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
