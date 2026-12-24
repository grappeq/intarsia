use super::*;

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
        ["1 of its shapes is not on the part as it now is (shape 16): take it out, or choose another."]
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
pub(super) fn six() -> Tool {
    Tool {
        id: "t-six".into(),
        flute_length: Some(22.0),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 1000.0, 300.0, 2.4, 2.0)],
        ..Tool::new("Ø6 end mill", ToolKind::FlatEnd, 6.0)
    }
}

/// A square from one corner to the other, counter-clockwise.
pub(super) fn square_ring(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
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
pub(super) fn on_a_part(steps: Vec<Step>) -> Project {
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
pub(super) fn tied_step(id: &str, shapes: Vec<u32>, task: Task) -> Step {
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
pub(super) fn tied_pocket(id: &str, shapes: Vec<u32>, tools: &[&str]) -> Step {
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
pub(super) fn tied_contour(id: &str, shapes: Vec<u32>, tabs: bool) -> Step {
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

pub(super) fn tie_of<'a>(p: &'a mut Project, id: &str) -> &'a mut crate::project::FromModel {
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

pub(super) fn sampled(preview: &Preview, at: [f64; 2]) -> f64 {
    preview.map.sample(at[0], at[1]).unwrap() as f64
}

/// Where each cutting move of a built file ends, in order.
pub(super) fn ends(built: &Built) -> Vec<[f64; 3]> {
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
pub(super) fn tool_changes(built: &Built) -> Vec<u32> {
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

pub(super) fn region_mut(p: &mut Project, id: u32) -> &mut crate::project::DesignRegion {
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
        run_out: Vec::new(),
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
pub(super) fn with_features(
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
pub(super) fn with_every_shape(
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
pub(super) fn with_found(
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
pub(super) fn found_id(found: &[crate::features::Found], kind: FeatureKind, floor: f64) -> u32 {
    let mut it = found
        .iter()
        .enumerate()
        .filter(|(_, s)| s.feature.kind == kind && (s.feature.floor - floor).abs() < 1e-6);
    let (i, _) = it.next().unwrap_or_else(|| panic!("no {kind:?} at {floor}"));
    assert!(it.next().is_none());
    100 + i as u32
}

pub(super) fn placing(turn: f64, at: [f64; 2]) -> crate::project::PlacedModel {
    crate::project::PlacedModel {
        id: 1,
        fingerprint: "0123456789abcdef".repeat(4),
        name: "part.step".into(),
        body: None,
        up: crate::project::Up::PlusZ,
        tilt: None,
        scale: 1.0,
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
pub(super) fn three_nested_pockets() -> Vec<crate::model::Triangle> {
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
pub(super) fn rebated_pocketed() -> (Project, u32, String, String, crate::against::Maps) {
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
    let said = format!("1 of the levels picked on shape {outline}, the part's outline, is not on the part as it now is: take it out, or choose another.");
    assert!(built.warnings.contains(&said), "{:?}", built.warnings);
    assert_eq!(crate::heights::lost_levels(&p.steps[0], outline, area_feature(&p, outline)), [lost.clone()]);
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert!((sampled(&preview, [43.0, 45.0]) + 6.0).abs() < 1e-3);
    assert_eq!(sampled(&preview, [65.0, 45.0]), 0.0);
    // All of them lost: nothing to cut, and nothing else in the step.
    tie_of(&mut p, "p").levels = [(outline, vec![lost, "area@1.00,1.00,1.00".into()])].into();
    let refused = build(&p, "p", Part::Pocket).unwrap_err();
    assert!(
        refused.iter().any(|r| r.contains(&format!("2 of the levels picked on shape {outline}, the part's outline, are not on the part as it now is: take them out, or choose others."))),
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
    let said = |shape: u32| format!("1 of the levels picked on shape {shape}, the part's outline, is not on the part as it now is: take it out, or choose another.");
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
