//! A step after a turn that cuts into a part is said to, on a material that
//! is not a whole number of cells as on one that is: the part's map as the
//! side up sees it is on the grid of that side, its start counted, so no
//! check of a cut into it is passed over for want of a grid that fits.
//!
//! The scene of the pocket of only what is left, with one more pocket on
//! the side after the turns: 1 deep, over the middle of plate A, which goes
//! right through the material, so that it cuts 1 into the plate from the
//! face first underneath (about X, about Y) or, after a turn about X then
//! about Y, from the face first up.

use super::scenes::{scene, Scene};
use super::{Over, Size};
use crate::against::{THIN_DRAWN, THIN_TIED};
use crate::project::DesignRegion;
use crate::timeline::{timeline_given, Cache};

/// Where the pocket over plate A lies, in the drawing's frame.
const OVER_A: [f64; 4] = [20.03, 18.02, 24.01, 22.04];

/// What the list says of the pocket into plate A: of the step, what it took
/// of the plate, how deep and where; of the plate, the worst a drawn step
/// of its side took, and by which step; and whether the 3D view's
/// difference after it shows a cut by a drawn step.
fn said(size: Size, over: Over) -> (Option<(f64, [f64; 2])>, Option<(f64, String)>, bool) {
    let Scene { mut p, parts, maps } = scene("rest", size, over);
    let design = p.design.as_mut().unwrap();
    let [x0, y0, x1, y1] = OVER_A;
    design.regions.push(DesignRegion { id: 40, outer: crate::geom::fixtures::rect(x0, y0, x1, y1), ..design.regions[0].clone() });
    let webs = p.steps.iter().position(|s| s.id == "webs").unwrap();
    let mut into = p.steps[webs].clone();
    (into.id, into.name, into.region_ids) = ("into".into(), "into".into(), vec![40]);
    if let crate::project::Task::Pocket { depth, .. } = &mut into.task {
        *depth = 1.0;
    }
    p.steps.insert(webs + 1, into);
    p.validate().unwrap();
    let t = timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"));
    let at = webs + 1;
    let went = &t.steps[at];
    assert_eq!(went.step_id, "into");
    let took = went.against.iter().find(|a| a.model == 1).and_then(|a| a.cut_into).map(|f| (f.most, f.at));
    let side = crate::turn::side_numbers(&p)[at];
    let plate = t.models.iter().find(|m| m.model == 1).unwrap();
    let worst = plate.turned.sides[side - 1].drawn.as_ref().map(|w| (w.found.most, w.step_id.clone()));
    let shot = &t.snapshots[at + 1];
    let shown = shot.against.iter().zip(&shot.against_kinds).any(|(&d, &k)| d < 0.0 && k & THIN_DRAWN != 0 && k & THIN_TIED == 0);
    (took, worst, shown)
}

fn is_said(over: Over) {
    for size in [Size::Whole, Size::Off] {
        let (took, worst, shown) = said(size, over);
        let (most, at) = took.unwrap_or_else(|| panic!("{size:?} {over:?}: the pocket's cut into plate A is not said"));
        assert!((most - 1.0).abs() < 0.01, "{size:?} {over:?}: {most}");
        let [x0, y0, x1, y1] = OVER_A;
        assert!(at[0] > x0 - 0.1 && at[0] < x1 + 0.1 && at[1] > y0 - 0.1 && at[1] < y1 + 0.1, "{size:?} {over:?}: at {at:?}");
        let (worst, by) = worst.unwrap_or_else(|| panic!("{size:?} {over:?}: plate A's side says no cut"));
        assert!((worst - 1.0).abs() < 0.01 && by == "into", "{size:?} {over:?}: {worst} by {by}");
        assert!(shown, "{size:?} {over:?}: the 3D view shows no cut");
    }
}

#[test]
fn a_pocket_into_a_part_after_a_turn_about_x_is_said_on_every_size() {
    is_said(Over::X);
}

#[test]
fn a_pocket_into_a_part_after_a_turn_about_y_is_said_on_every_size() {
    is_said(Over::Y);
}

#[test]
fn a_pocket_into_a_part_after_turns_about_x_then_y_is_said_on_every_size() {
    is_said(Over::XThenY);
}

/// On a drawing scaled and turned over left to right as it is placed on the
/// stock, the stock's grid after each turn starts where the parts as that
/// side sees them are made (`Grid::as_lying`, of the project's grid and
/// size), off the corner along each axis the turn reverses: both read the
/// size of the drawing as placed.
#[test]
fn the_grid_after_a_turn_is_that_of_the_parts_seen_on_a_scaled_mirrored_drawing() {
    for over in [Over::X, Over::Y, Over::XThenY] {
        let Scene { mut p, parts, .. } = scene("rest", Size::Off, over);
        let design = p.design.as_mut().unwrap();
        (design.scale, design.mirror) = (1.0013, true);
        p.validate().unwrap();
        let t = timeline_given(&p, &mut Cache::default(), None, &parts).unwrap_or_else(|e| panic!("{e:?}"));
        let (grid, size, lies) = (crate::against::Grid::of(&p).unwrap(), crate::views::size_of(&p), crate::turn::lies(&p));
        assert_eq!(t.grid, grid);
        for (at, step) in p.steps.iter().enumerate() {
            let seen = grid.as_lying(lies[at], size).start;
            assert_eq!(t.snapshots[at + 1].start, seen, "{over:?} {}", step.id);
            let (x, y) = lies[at].plan_flips().unwrap();
            assert_eq!([seen[0] != 0.0, seen[1] != 0.0], [x, y], "{over:?} {}: {seen:?}", step.id);
        }
    }
}
