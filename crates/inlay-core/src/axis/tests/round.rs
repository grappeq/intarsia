//! A round bar in the project file, what a step cut into it is built as and
//! says, and how large it is.

use serde_json::json;

use super::*;
use crate::build::{build, Part};
use crate::project::{project_from_file_json, project_to_file_json, DesignRegion};
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline, timeline_with, Cache};
use crate::views::Shape;

/// A round bar 60 mm long and `across` mm across, 2 mm of it in the chuck,
/// with outlines to cut, by their place in the list, and steps.
pub(crate) fn round_bar(across: f64, outlines: Vec<Vec<[f64; 2]>>, steps: Vec<Step>) -> Project {
    let mut p = sized(bar(steps));
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(2.0), tailstock: false, slanted: None });
    p.base.thickness = across;
    let design = p.design.as_mut().unwrap();
    design.height = across;
    let like = design.regions[0].clone();
    design.regions = outlines.into_iter().zip(0..).map(|(outer, id)| DesignRegion { id, outer, ..like.clone() }).collect();
    p.validate().unwrap();
    p
}

/// The four corners of a rectangle.
pub(crate) fn rect([x0, y0, x1, y1]: [f64; 4]) -> Vec<[f64; 2]> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// How far below the crown a round bar reaches, `off` the middle.
fn below(across: f64, off: f64) -> f64 {
    let r = across / 2.0;
    r - (r * r - off * off).sqrt()
}

/// Version 25 holds it already: read, and written back as it was.
#[test]
fn a_round_bar_is_read_and_written_back() {
    let p = round_bar(40.0, vec![rect([20.0, 22.0, 40.0, 30.0])], vec![pocket("a", 0, 4.0), to("t", 180.0)]);
    let text = project_to_file_json(&p);
    assert!(text.contains(&format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION)) && text.contains("\"bar\": \"round\""), "{text}");
    let read = project_from_file_json(&text).unwrap();
    assert_eq!((&read, project_to_file_json(&read)), (&p, text));
}

/// Its page is as deep as its diameter, and the diameter is held against
/// what the module takes, in words of a round bar.
#[test]
fn a_round_bar_the_axis_does_not_take_is_refused_in_words() {
    let mut p = round_bar(92.0, Vec::new(), Vec::new());
    p.base.thickness = 92.5;
    assert_eq!(p.validate().unwrap_err(), "a round bar's page is as deep as its diameter: the page is 92 mm deep and the bar 92.5 mm across");
    p.design.as_mut().unwrap().height = 92.5;
    assert_eq!(p.validate().unwrap_err(), "the bar is 92.5 mm across, and the 4th axis takes one of 92 mm across at most");
    p.machine.axis.as_mut().unwrap().widest_bar = Some(100.0);
    assert!(p.validate().is_ok());
}

/// The one that guards a wrong cut. A pocket whose outer wall is 10 mm off
/// the middle of a bar 40 mm across, 4 mm deep: the file goes 4 mm below the
/// crown and no deeper, and the stock loses 1.3 mm at that wall, below 2.7 mm
/// of air.
#[test]
fn a_pocket_off_the_middle_is_cut_at_its_depth_below_the_crown() {
    let p = round_bar(40.0, vec![rect([20.0, 22.0, 40.0, 30.0])], vec![pocket("a", 0, 4.0)]);
    let built = build(&p, "a", Part::Pocket).unwrap();
    let lowest = |segments: &[crate::gcode::Segment]| segments.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    assert_eq!(lowest(&built.interpreted.segments), -4.0);
    // The file's Z is counted from the axis: the crown is at 20, and 4 mm
    // below it is the lowest the file says.
    let moves = built.gcode.lines().filter(|line| line.starts_with('G'));
    let said: Vec<f64> = moves.flat_map(str::split_whitespace).filter_map(|word| word.strip_prefix('Z')?.parse().ok()).collect();
    assert!(built.gcode.contains("Z16.000"), "{}", built.gcode);
    assert_eq!(said.iter().copied().fold(f64::INFINITY, f64::min), 16.0, "{}", built.gcode);
    // The same file twice.
    assert_eq!(built.gcode, build(&p, "a", Part::Pocket).unwrap().gcode);

    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    let went = &t.steps[0];
    assert!(went.errors.is_empty() && went.problems.is_empty(), "{:?} {:?}", went.errors, went.problems);
    assert_eq!(lowest(&went.segments), -4.0);
    let part = went.part.as_ref().unwrap().as_ref().as_ref().unwrap();
    assert_eq!(part.notes.iter().filter(|note| *note == FROM_THE_CROWN).count(), 1, "{:?}", part.notes);

    let stock = stock_after(&cache, &p, 0).unwrap();
    let fresh = stock.fresh().unwrap();
    let cell = stock.map.cell;
    for (y, air, cut) in [(30.0 - cell / 2.0, 2.679, 1.321), (22.0 + cell / 2.0, 0.1, 3.9)] {
        let at = [stock.map.column_of(30.0) as usize, stock.map.row_of(y) as usize];
        let z = f64::from(stock.map.at(at[0], at[1]));
        let was = f64::from(fresh.top[at[1]]);
        assert!((z + 4.0).abs() < 1e-6, "{y}: {z}");
        assert!((-was - air).abs() < 0.05 && (was - z - cut).abs() < 0.05, "{y}: {was} {z}");
        assert!((-was - below(40.0, y - 20.0)).abs() < 0.05, "{y}");
    }
    // Beside the pocket the bar stands as it was, on both sides.
    for y in [21.9, 30.1, 0.01, 39.99] {
        let j = stock.map.row_of(y) as usize;
        assert_eq!(stock.map.at(stock.map.column_of(30.0) as usize, j), fresh.top[j], "{y}");
    }
}

/// Every step on drawn shapes says it, and none on a rectangular bar.
#[test]
fn a_step_on_drawn_shapes_of_a_round_bar_says_where_its_depth_is_from() {
    let circle = crate::geom::fixtures::circle(30.0, 17.0, 2.5, 48);
    let mut chamfer = pocket("chamfer", 0, 1.0);
    chamfer.task = serde_json::from_value(json!({"type": "chamfer", "width": 0.5, "toolId": "t-vbit"})).unwrap();
    let mut drill = pocket("drill", 0, 1.0);
    drill.task = serde_json::from_value(json!({"type": "drill", "depth": 5.0, "toolId": "t-endmill"})).unwrap();
    let mut facing = pocket("facing", 0, 1.0);
    facing.task = serde_json::from_value(json!({"type": "facing", "depth": 1.0, "startDepth": 0.0, "pattern": "offset", "toolId": "t-endmill"})).unwrap();
    let mut thread = pocket("thread", 0, 1.0);
    thread.task = serde_json::from_value(json!({"type": "thread", "diameter": 4.0, "pitch": 0.7, "depth": 5.0, "toolId": "t-m4"})).unwrap();
    let steps = vec![thread, pocket("pocket", 0, 3.0), crate::turn::tests::contour("contour", 0, Vec::new()), drill, chamfer, facing];
    let mut p = round_bar(40.0, vec![circle], steps.clone());
    let cutting = crate::tools::fixtures::end_mill().cutting;
    p.tools.push(crate::tools::Tool { id: "t-m4".into(), thread_diameter: Some(4.0), pitch: Some(0.7), drill_diameter: Some(3.3), flute_length: Some(12.0), tip_angle: Some(60.0), flutes: Some(3), ..crate::tools::Tool::new("M4", crate::tools::ToolKind::ThreadMill, 3.15) });
    for tool in p.tools.iter_mut().filter(|tool| tool.cutting.is_empty()) {
        tool.cutting = cutting.clone();
    }
    let mut flat = p.clone();
    flat.base.held = Held::Axis(Bar { in_chuck: Some(2.0), ..Bar::default() });
    for step in &steps {
        let said = |p: &Project| build(p, &step.id, Part::Pocket).unwrap_or_else(|e| panic!("{}: {e:?}", step.id)).notes.iter().filter(|note| *note == FROM_THE_CROWN).count();
        assert_eq!((said(&p), said(&flat)), (1, 0), "{}", step.id);
    }
    assert!(!FROM_THE_CROWN.contains("wood"));
}

/// With the bar at 90 a step on drawn shapes is refused as on any bar.
#[test]
fn a_drawn_step_at_90_on_a_round_bar_is_refused_in_words() {
    let p = round_bar(40.0, vec![rect([20.0, 12.0, 40.0, 24.0])], vec![to("t", 90.0), pocket("a", 0, 4.0)]);
    let t = timeline(&p).unwrap();
    assert!(t.steps[1].errors[0].starts_with("An edge has no page to draw on yet"), "{:?}", t.steps[1].errors);
    assert!(t.steps[1].segments.is_empty());
}

/// How large a bar is seen, and the circle it sweeps.
#[test]
fn a_bars_size_and_the_circle_it_sweeps() {
    let shape = |p: &Project| Shape::of(p).unwrap();
    let round = shape(&round_bar(38.1, Vec::new(), Vec::new()));
    assert_eq!((round, round.swept()), (Shape::Round { diameter: 38.1 }, 38.1));
    for angle in [0.0, 90.0, 33.0, 180.0] {
        assert_eq!(round.seen(angle), [38.1, 38.1]);
    }
    let mut p = bar(Vec::new());
    p.base.thickness = 30.0;
    let flat = shape(&p);
    assert_eq!((flat, flat.swept()), (Shape::Rectangular { deep: 40.0, thick: 30.0 }, 50.0));
    let near = |got: [f64; 2], want: [f64; 2]| got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-9);
    assert!(near(flat.seen(0.0), [40.0, 30.0]) && near(flat.seen(90.0), [30.0, 40.0]));
    let half = 35.0 * std::f64::consts::SQRT_2;
    assert!(near(flat.seen(45.0), [half, half]));
    p.base.held = Held::Bed;
    assert_eq!(Shape::of(&p), None);
}

/// A part's edge pocketed with the bar at 90. Nothing refuses it: it is cut
/// as on any bar, at its depth below the crown now up.
#[test]
fn a_parts_shape_at_90_on_a_round_bar_is_cut_from_the_crown_now_up() {
    let mut p = super::run::turned_bar(vec![to("t", 90.0), pocket("a", super::run::BACK, 9.0)]);
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(2.0), tailstock: false, slanted: None });
    p.base.thickness = p.design.as_ref().unwrap().height;
    p.validate().unwrap();
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    let went = &t.steps[1];
    assert!(went.errors.is_empty() && went.problems.is_empty(), "{:?} {:?}", went.errors, went.problems);
    let lowest = went.segments.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    let stock = stock_after(&cache, &p, 1).unwrap();
    let fresh = stock.fresh().unwrap();
    let cut: Vec<f32> = stock.map.z.iter().enumerate().filter(|(c, z)| **z < fresh.top[c / stock.map.nx]).map(|(_, z)| *z).collect();
    assert_eq!(lowest, -9.0);
    assert!(!cut.is_empty() && cut.iter().all(|z| *z == -9.0));
}

/// A step's file made alone is the text it has as it stands in the list, on
/// a round bar as on any: a pocket, a contour whose tabs lie partly below the
/// bar, and a hole, at 0 and turned over.
#[test]
fn a_steps_file_on_a_round_bar_is_the_same_alone_and_in_the_list() {
    let circle = crate::geom::fixtures::circle(48.0, 22.0, 4.0, 48);
    let mut drill = pocket("drill", 1, 1.0);
    drill.task = serde_json::from_value(json!({"type": "drill", "depth": 5.0, "toolId": "t-endmill"})).unwrap();
    let through = |id: &str| {
        let mut cut = crate::turn::tests::contour(id, 0, vec![crate::project::TabAt { shape: 0, ring: 0, at: 0.5 }]);
        if let Task::Contour { depth, .. } = &mut cut.task {
            *depth = None;
        }
        cut
    };
    let steps = vec![pocket("a", 0, 6.0), through("b"), drill, to("t", 180.0), pocket("c", 1, 4.0), through("d")];
    let mut p = round_bar(38.13, vec![vec![[8.0, 9.0], [36.0, 13.0], [34.0, 27.0], [10.0, 24.0]], circle], steps);
    for tool in &mut p.tools {
        (tool.flute_length, tool.length) = (Some(60.0), Some(90.0));
    }
    let (t, again) = (timeline(&p).unwrap(), timeline(&p).unwrap());
    for (k, went) in t.steps.iter().enumerate().filter(|(_, went)| went.step_id != "t") {
        let of = |t: &crate::timeline::Timeline| t.steps[k].part.as_ref().unwrap().as_ref().as_ref().unwrap().gcode.clone();
        let alone = build(&p, &went.step_id, Part::Pocket).unwrap().gcode;
        assert!(alone.lines().count() > 10);
        assert!(alone == of(&t) && of(&t) == of(&again), "{}", went.step_id);
    }
}
