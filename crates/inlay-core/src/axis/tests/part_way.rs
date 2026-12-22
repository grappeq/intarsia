//! A run on the 4th axis that does not go through evenly: the tool changed
//! between two sides, and a step that cannot be made among steps cut from
//! other sides. Held to the same list on the bed, turned by hand.

use super::run::{by_hand, cuts, held_to_hand, turned_bar, BACK, DRAWN, FRONT, UNDER};
use super::*;
use crate::build::{build, Part, Stock};
use crate::geom::fixtures::circle;
use crate::timeline::{timeline, Timeline};
use crate::turn::tests::edges::SIZE;

/// `step` cleared with the bar's second end mill, 2 mm across.
fn with_the_small(mut step: Step) -> Step {
    let Task::Pocket { clearing_tool_ids, .. } = &mut step.task else { panic!() };
    *clearing_tool_ids = vec!["t-small".into()];
    step
}

/// The tool changed at a turn, on one side, and kept through a turn: still
/// one file, as on the bed a change of tool ends none. Each step is in the
/// frame of its own side, and the stock is the one turned by hand.
#[test]
fn a_change_of_tool_between_two_sides_keeps_each_step_in_its_own_frame() {
    let steps = vec![
        pocket("top", DRAWN, 4.0),
        to("t90", 90.0),
        with_the_small(pocket("back", BACK, 6.0)),
        pocket("deeper", BACK, 9.0),
        to("t180", 180.0),
        pocket("under", UNDER, 6.0),
        to("t270", 270.0),
        with_the_small(pocket("front", FRONT, 7.0)),
    ];
    let mut p = turned_bar(steps);
    let small = crate::tools::Tool { id: "t-small".into(), name: "2 mm end mill".into(), diameter: 2.0, ..p.tools[0].clone() };
    p.tools.push(small);
    let (axis, t) = held_to_hand(p);
    assert_eq!(t.files.len(), 1);
    assert_eq!(t.files[0].step_ids, ["top", "back", "deeper", "under", "front"]);
    let file = t.files[0].built.as_ref().unwrap();
    // The first tool, and a change at the first turn, on the side at 90 and
    // at the last turn: none where the tool stays in.
    assert_eq!(file.interpreted.tool_changes.len(), 4);
    assert_eq!(file.program.tools.len(), 2);
    for went in t.steps.iter().filter(|went| went.cuts()) {
        let own = build(&axis, &went.step_id, Part::Pocket).unwrap();
        assert_eq!(cuts(&went.segments), cuts(&own.interpreted.segments), "{}", went.step_id);
        // The tool is up when the step ends, a turn or a change after it.
        let last = went.segments.last().unwrap();
        assert!(last.rapid && last.to[2] >= own.program.safe_z - 1e-6, "{}: {last:?}", went.step_id);
    }
    // Made twice, the same file.
    assert_eq!(file.gcode, timeline(&axis).unwrap().files[0].built.as_ref().unwrap().gcode);
}

/// The bar with `steps`, the shape `region` of it a round 2 mm across: no
/// tool of the bar goes into it.
fn with_a_shape_too_narrow(region: u32, steps: Vec<Step>) -> Project {
    let mut p = turned_bar(steps);
    let shape = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == region).unwrap();
    shape.outer = circle(30.0, 8.0, 1.0, 24);
    p
}

/// The list on the axis with the step `failed` not made, and the same list
/// by hand: the same step fails, in the same words, every other is cut as
/// it is by hand, and the stock is the same after each.
fn with_one_failed(axis: &Project, failed: &str) -> (Timeline, Timeline) {
    let (a, h) = (timeline(axis).unwrap(), timeline(&by_hand(axis)).unwrap());
    for (a, h) in a.steps.iter().zip(&h.steps) {
        assert_eq!(a.errors, h.errors, "{}", a.step_id);
        assert_eq!(a.errors.is_empty(), a.step_id != failed, "{}: {:?}", a.step_id, a.errors);
        assert_eq!(cuts(&a.segments), cuts(&h.segments), "{}", a.step_id);
        assert_eq!(a.segments.is_empty(), !a.cuts() || a.step_id == failed, "{}", a.step_id);
        assert!(a.problems.is_empty(), "{}: {:?}", a.step_id, a.problems);
    }
    assert_eq!(a.snapshots, h.snapshots);
    assert_eq!(a.files.len(), 1);
    assert!(!a.files[0].complete && a.files[0].errors.is_empty(), "{:?}", a.files[0].errors);
    (a, h)
}

#[test]
fn a_step_that_fails_leaves_the_others_in_the_frames_of_their_own_sides() {
    let all = || super::run::all_round();
    for (region, failed) in [(BACK, "back"), (UNDER, "under"), (FRONT, "front")] {
        let axis = with_a_shape_too_narrow(region, all());
        let (t, _) = with_one_failed(&axis, failed);
        let file = t.files[0].built.as_ref().unwrap();
        assert_eq!((file.stock.width, file.stock.height, file.stock.thickness), (SIZE[0], SIZE[1], SIZE[2]), "{failed}");
        assert_eq!(file.gcode.matches("(Step ").count(), 3, "{failed}");
    }
}

/// The first step fails, at 0, and the first that is cut is at 90: the file
/// is of the bar as it lies there, 44.03 thick, and not as the failed step
/// has it.
#[test]
fn a_file_whose_first_step_fails_is_of_the_stock_as_the_first_one_cut_has_it() {
    use crate::project::OriginZ;
    for z in [OriginZ::Top, OriginZ::Bed] {
        let mut axis = with_a_shape_too_narrow(DRAWN, super::run::all_round());
        axis.base.origin.z = z;
        let (t, h) = with_one_failed(&axis, "top");
        let file = t.files[0].built.as_ref().unwrap();
        let own = build(&axis, "back", Part::Pocket).unwrap();
        assert_eq!(file.stock, Stock { through: file.stock.through, ..own.stock });
        assert_eq!((file.stock.width, file.stock.height, file.stock.thickness), (SIZE[0], SIZE[2], SIZE[1]));
        // What the whole file says of the thickness is of that side's, as by
        // hand; a step on another side says its own, by its name.
        let by_hand = h.files.iter().find(|f| f.step_ids == ["back"]).unwrap().built.as_ref().unwrap();
        let thick = |lines: &[String]| lines.iter().filter(|l| l.starts_with("Check") && l.contains(" thick")).cloned().collect::<Vec<_>>();
        assert_eq!(thick(&file.before), thick(&by_hand.before));
        assert_eq!(thick(&file.before).is_empty(), z == OriginZ::Top, "{:?}", file.before);
    }
}
