//! Bits that are not a narrow end mill: one wider than the collet, which goes
//! into its cut; a ball and a V-bit, which cut a contour; and a drill. What is
//! said of a cut before its step is held to the step in the list: where nothing
//! is said, none is refused.

use super::reach_scene::{ask, bar_of, list_says, Far, Lies};
use super::*;
use crate::project::CutOverride;
use crate::tools::{Tool, ToolKind};
use crate::geom::fixtures::circle;

const AT: [f64; 2] = [90.0, 96.0];

/// A bar whose cut is by `tool`, `length` long with 10 gripped, with rows `pass`
/// deep, and is what a tool of its kind cuts: the bit's middle over [`AT`].
fn cut_by(tool: Tool, out: f64, pass: f64, depth: f64) -> Project {
    let mut p = bar_of(Lies::Flat, Far::Free, Some(HeldOn::Tip), 20.0);
    let mut cutting = p.tools[0].cutting.clone();
    cutting[0].stepdown = pass;
    let r = tool.diameter / 2.0;
    let region = &mut p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == super::run::DRAWN).unwrap().outer;
    let (from, to, y) = (AT[0], AT[1], 22.015);
    let (outer, task) = match tool.kind {
        ToolKind::FlatEnd => (vec![[from - r, y - r - 2.0], [to + r, y - r - 1.0], [to + r, y + r + 1.5], [from - r, y + r + 2.2]], None),
        ToolKind::Drill => (circle((from + to) / 2.0, y, r, 60), Some(serde_json::json!({ "type": "drill", "depth": depth, "toolId": "bit" }))),
        _ => (vec![[from, y - 3.0], [to, y - 2.0], [to, y + 2.5], [from, y + 4.0]], Some(serde_json::json!({ "type": "contour", "side": "on", "depth": depth, "toolId": "bit" }))),
    };
    *region = outer;
    match (task, &mut p.steps[1].task) {
        (Some(task), own) => *own = serde_json::from_value(task).unwrap(),
        (None, Task::Pocket { depth: own, clearing_tool_ids, .. }) => (*own, clearing_tool_ids[0]) = (depth, "bit".into()),
        _ => panic!(),
    }
    p.tools[0] = Tool { id: "bit".into(), length: Some(10.0 + out), cutting, ..tool };
    p.validate().unwrap();
    p
}

/// `p` with its pocket no wider than its bit but by a little, askew: the bit has
/// no room for a ramp there, and plunges pass by pass.
fn plunged(mut p: Project) -> Project {
    let (r, x, y) = (p.tools[0].diameter / 2.0 + 0.02, (AT[0] + AT[1]) / 2.0, 22.015);
    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == super::run::DRAWN).unwrap();
    region.outer = vec![[x - r, y - r], [x + r, y - r - 0.05], [x + r, y + r + 0.05], [x - r, y + r]];
    p
}

fn said(p: &Project, depth: f64, pass: Option<f64>) -> AtSpot {
    let way = if p.tools[0].kind == ToolKind::Drill { [93.0; 2] } else { AT };
    at_a_spot(p, &ReachAsk { pass, ..ask(p, 0.0) }, Spot { from: way[0], to: way[1], across: None, depth, through: false }).unwrap()
}

fn mill(wide: f64) -> Tool {
    Tool { shank_diameter: wide.min(8.0), ..Tool::new("Wide mill", ToolKind::FlatEnd, wide) }
}

/// An end mill 16 across in a collet of 8, passes 6 deep: it needs a pass and 1
/// where it plunges. Cut in passes shallower than the row's, or down a ramp, a
/// cut asks less than is said of it, and none asks more.
#[test]
fn a_bit_wider_than_the_collet_needs_a_pass_and_a_little() {
    let mut refused = [0; 2];
    for out in [5.0, 6.9, 7.0, 8.0] {
        for (depth, as_the_row) in [(3.0, true), (4.5, true), (6.0, true), (8.0, false), (12.0, true)] {
            let wide = cut_by(mill(16.0), out, 6.0, depth);
            let p = plunged(wide.clone());
            let (got, (says, _)) = (said(&p, depth, None), list_says(&p));
            assert!(list_says(&wide).0.is_empty() || !got.refused.is_empty(), "{out} {depth}, down a ramp");
            let what = format!("{out} {depth}: {got:?} {says:?}");
            assert!(says.is_empty() || !got.refused.is_empty(), "{what}");
            if as_the_row {
                assert_eq!(got.refused, says, "{what}");
            }
            assert!(got.stick_out.unwrap() <= 7.0 || depth == 12.0, "{what}");
            refused[usize::from(got.refused.is_empty())] += 1;
        }
    }
    assert!(refused.iter().all(|n| *n > 3), "{refused:?}");
    // The stretch: a mill 5 out cuts 4, and one that has a pass and 1 the axis.
    let far = |out: f64| {
        let p = cut_by(mill(16.0), out, 6.0, 3.0);
        let last = reach(&p, &ask(&p, 0.0)).unwrap().stretches.pop().unwrap();
        (last.deepest.unwrap(), last.bound_by.unwrap(), last.to_the_axis)
    };
    assert_eq!(far(5.0), (4.0, BoundBy::Collet, Some(7.0)));
    assert_eq!(far(6.99), (5.99, BoundBy::Collet, Some(7.0)));
    assert_eq!(far(7.0), (8.01, BoundBy::Axis, Some(7.0)));
}

/// A pass of the step's own stands in the place of the row's; and with no row
/// for the bar's material all of the cut is asked, as in one pass.
#[test]
fn the_pass_is_the_steps_or_the_deepest_row() {
    let mut p = plunged(cut_by(mill(16.0), 4.0, 6.0, 6.0));
    assert_eq!(said(&p, 6.0, None).refused, list_says(&p).0);
    assert!(!said(&p, 6.0, None).refused.is_empty());
    p.steps[1].cut_overrides.insert("bit".into(), CutOverride { stepdown: Some(2.0), ..CutOverride::default() });
    assert_eq!((said(&p, 6.0, Some(2.0)).refused, list_says(&p).0), (vec![], vec![]));
    assert_eq!(said(&p, 6.0, Some(2.0)).stick_out, Some(3.0));
    let mut other = p.tools[0].cutting[0].clone();
    other.stepdown = 3.0;
    other.material = crate::tools::Material::SOFTWOOD;
    p.tools[0].cutting.push(other);
    assert_eq!(said(&p, 8.0, None).stick_out, Some(7.0));
    p.tools[0].cutting.remove(0);
    assert_eq!(said(&p, 8.0, None).stick_out, Some(9.0));
}

/// A collet just inside the bit's edge meets what is left on the walls for the
/// last pass, or the cell beside them: all of the cut is asked.
#[test]
fn a_collet_as_wide_as_the_cut_is_not_let_into_it() {
    let mut kinds = [0; 2];
    for wide in [8.0, 8.1, 8.3, 8.5, 9.0, 10.0] {
        for allowance in [0.0, 0.1, 1.0] {
            let mut p = plunged(cut_by(mill(wide), 5.0, 3.0, 7.0));
            p.setup.finish_allowance = allowance;
            let (got, (says, _)) = (said(&p, 7.0, None), list_says(&p));
            assert!(says.is_empty() || !got.refused.is_empty(), "{wide} {allowance}: {says:?}");
            kinds[usize::from(got.stick_out == Some(4.0))] += 1;
        }
    }
    assert!(kinds.iter().all(|n| *n > 3), "{kinds:?}");
}

/// A bar long and wide enough that a cell of the simulation is more than 0.1:
/// whether the collet goes into the cut hangs on that cell.
#[test]
fn a_large_bars_coarser_cell_is_counted() {
    let mut said = 0;
    for wide in [8.2, 8.3, 8.4, 8.5, 8.6, 8.8] {
        let mut p = plunged(cut_by(mill(wide), 5.0, 3.0, 7.0));
        let design = p.design.as_mut().unwrap();
        (design.width, p.setup.finish_allowance) = (239.0, 0.0);
        (design.height, p.base.thickness) = (160.0, 16.02);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.longest_bar, axis.axis_below_top) = (Some(260.0), Some(160.0));
        let p = super::jaws_scene::ticked(p);
        p.validate().unwrap();
        assert!(crate::against::Grid::of(&p).unwrap().cell > 0.13);
        let got = at_a_spot(&p, &ask(&p, 0.0), Spot { from: AT[0], to: AT[1], across: Some([22.0, 24.0]), depth: 7.0, through: false }).unwrap();
        let says = list_says(&p).0;
        assert!(says.is_empty() || !got.refused.is_empty(), "{wide}: {says:?}");
        said += usize::from(!says.is_empty());
    }
    assert!(said > 0);
}

/// A ball and a V-bit cut a contour: narrower than the collet, word for word as
/// its step; and one wider never less than its step asks.
#[test]
fn a_ball_and_a_v_bit_are_as_their_contour() {
    let ball = |wide: f64, flutes: Option<f64>| Tool { shank_diameter: wide.min(8.0), flute_length: flutes, ..Tool::new("Ball", ToolKind::BallEnd, wide) };
    let v_bit = |wide: f64, flutes: Option<f64>| Tool { shank_diameter: 6.0, tip_diameter: Some(0.2), tip_angle: Some(60.0), flute_length: flutes, ..Tool::new("V-bit", ToolKind::VBit, wide) };
    let mut kinds = [0; 2];
    for (tool, narrow) in [(ball(4.0, None), true), (ball(4.0, Some(5.0)), true), (v_bit(6.0, None), true), (v_bit(6.0, Some(3.5)), true), (ball(16.0, None), false), (v_bit(12.0, Some(9.0)), false)] {
        for out in [5.5, 12.0] {
            for depth in [1.5, 4.0, 5.2, 7.5, 16.02, 18.0] {
                let p = cut_by(tool.clone(), out, 2.5, depth);
                let (got, (says, _)) = (said(&p, depth, None), list_says(&p));
                let what = format!("{} {out} {depth}: {got:?} {says:?}", tool.name);
                assert!(says.is_empty() || !got.refused.is_empty(), "{what}");
                assert!(!narrow || got.refused == says, "{what}");
                kinds[usize::from(says.is_empty())] += 1;
            }
        }
    }
    assert!(kinds.iter().all(|n| *n > 10), "{kinds:?}");
    // How high the cone is: 2.9 of the bit's side at 30 degrees.
    let of = |tool: Tool| { let p = cut_by(tool, 12.0, 2.0, 1.0); reach(&p, &ask(&p, 0.0)).unwrap() };
    let cone = of(v_bit(6.0, None));
    assert_eq!(cone.cutting_length, Some(5.023));
    let last = cone.stretches.last().unwrap();
    assert_eq!((last.deepest, last.cuts, last.bound_by), (Some(8.01), Some(5.02), Some(BoundBy::CuttingLength)));
    assert_eq!(of(v_bit(6.0, Some(3.5))).cutting_length, Some(3.5));
    assert_eq!(of(ball(4.0, None)).cutting_length, None);
}

/// A drill, by the drilling it makes: past its edges, past its neck, and through
/// the bar, where both lines are said.
#[test]
fn a_drill_is_as_its_drilling() {
    let drill = |shank: f64, flutes: Option<f64>, shoulder: Option<f64>| Tool { shank_diameter: shank, flute_length: flutes, shoulder_length: shoulder, tip_angle: Some(118.0), ..Tool::new("Drill", ToolKind::Drill, 4.0) };
    let mut lines = [0; 3];
    for tool in [drill(4.0, Some(6.0), None), drill(4.0, None, None), drill(6.0, None, Some(5.0)), drill(6.0, Some(6.0), Some(9.0))] {
        for depth in [3.0, 5.5, 7.0, 16.02, 17.0] {
            let p = cut_by(tool.clone(), 20.0, 2.0, depth);
            let (got, says) = (said(&p, depth, None), list_says(&p).0);
            assert_eq!(got.refused, says, "{tool:?} {depth}");
            lines[says.len()] += 1;
        }
    }
    assert!(lines.iter().all(|n| *n > 1), "{lines:?}");
}
