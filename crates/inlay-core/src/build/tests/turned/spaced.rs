//! Tabs laid by spacing on a contour round a part's outline after a turn.
//!
//! - **Seen from the face first underneath** (after a turn over about Y or
//!   about X): the tabs stand where the same contour lays them on the part
//!   as that side sees it with no turn, the part placed so that, turned, it
//!   lies so. The shapes of that face have no first lie to keep places from.
//! - **Seen from the face first up again** (about X then Y): the tabs stand
//!   at the material's places where the same contour lays them before the
//!   turns, as a drawn shape's do: the part's shapes of that face are of the
//!   first lie.
//!
//! As many tabs, as long and as high, the cut coming in off them, and
//! nothing said of tabs spaced anew. The plate of [`super::asked`] standing
//! on the bottom, on a material of a whole number of cells and on one that
//! is not.

use super::asked::{listed, outline, plate, sized, upright, T};
use super::Size;
use crate::build::{build_given, Built, Part};
use crate::features::Found;
use crate::geom::Point;
use crate::project::{PlacedModel, Step};
use crate::turn::place::placed_as_lying;
use crate::turn::tests::tabs::{kept_off, lifts, same_tabs};
use crate::turn::{Axis, Face, Lie, Turn};

/// A contour round the outline, tied to the part, with tabs laid by
/// spacing.
fn ring(found: &[Found]) -> Vec<Step> {
    vec![super::super::tied_pocket_contour::tied_contour("ring", vec![outline(found)], true)]
}

/// The contour of the list with `part` placed as `placing` says, its
/// shapes seen from `face`, after the turns `over`.
fn contour(size: Size, placing: &PlacedModel, face: Face, over: &[Axis]) -> Built {
    let part = plate(false, 8.0);
    let (p, _, parts) = listed(size, &part, placing, face, over, &ring);
    build_given(&p, "ring", Part::Pocket, None, None, &parts).unwrap_or_else(|e| panic!("{size:?} {over:?}: {e:?}"))
}

/// Nothing said of tabs spaced anew.
fn none_anew(built: &Built, case: &str) {
    let said = [crate::turn::tabs::SPACED_ANEW, crate::turn::tabs::SPACED_SOME];
    assert!(!built.warnings.iter().any(|w| said.contains(&w.as_str())), "{case}: {:?}", built.warnings);
}

/// The case of `over`, on material `size`.
fn spaced(size: Size, over: &[Axis]) {
    let [w, h] = sized(size);
    let lie = over.iter().fold(Lie::FIRST, |lie, &about| lie.turned(Turn::over(about)));
    // On the bottom, so that the contour goes right through and lays tabs.
    let seen = PlacedModel { lift: 0.0, ..upright(&plate(false, 8.0).0) };
    let under = placed_as_lying(&seen, lie, [w, h, T]).unwrap();
    let after = contour(size, &under, lie.up(), over);
    let case = format!("{size:?} about {over:?}");
    assert!(lifts(&after).len() >= 2, "{case}: {} tabs", lifts(&after).len());
    none_anew(&after, &case);
    if let Err(why) = kept_off(&after) {
        panic!("{case}: {why}");
    }
    let same = |q: Point| q;
    let moved = |q: Point| lie.plan_point(q, w, h);
    let (known, to): (Built, &dyn Fn(Point) -> Point) = if lie.up() == Face::Bottom {
        // The part as the side sees it, with no turn.
        (contour(size, &seen, Face::Top, &[]), &same)
    } else {
        // The same contour before the turns, its places where the turns
        // take them.
        (contour(size, &under, Face::Top, &[]), &moved)
    };
    none_anew(&known, &case);
    if let Err(why) = same_tabs(&known, &after, to, to) {
        panic!("{case}: {why}");
    }
}

#[test]
fn whole_about_y() {
    spaced(Size::Whole, &[Axis::Y]);
}

#[test]
fn off_about_y() {
    spaced(Size::Off, &[Axis::Y]);
}

#[test]
fn whole_about_x() {
    spaced(Size::Whole, &[Axis::X]);
}

#[test]
fn off_about_x() {
    spaced(Size::Off, &[Axis::X]);
}

#[test]
fn off_about_x_then_y() {
    spaced(Size::Off, &[Axis::X, Axis::Y]);
}

#[test]
fn whole_about_x_then_y() {
    spaced(Size::Whole, &[Axis::X, Axis::Y]);
}
