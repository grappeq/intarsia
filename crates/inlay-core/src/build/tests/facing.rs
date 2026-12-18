use super::*;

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

/// A facing whose end mill steps down by no number above 0 is refused in
/// words, and nothing is built.
#[test]
fn a_facing_refuses_a_stepdown_that_is_not_above_0() {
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
    assert!(build(&p, "j", Part::Pocket).is_ok());
    refuses_bad_stepdowns(&p, "j", Part::Pocket, "t-endmill");
}
