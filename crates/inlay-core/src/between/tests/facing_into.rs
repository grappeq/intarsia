//! A facing that cuts into a part in a list that turns the material: it warns
//! turned over, on an edge and at every angle of the 4th axis, and names the
//! depth that stays clear of the part but at a slant. How deep the part begins
//! is worked out here from its own corners, turned by hand.

use super::slant::{held_free, DEEP, THICK};
use super::slant_checked::{holding, tilted, Block, AT_30, SIZE};
use super::*;
use crate::axis::tests::slant::facing;
use crate::axis::Angle;
use crate::between::edge_maps::{give, lacking};
use crate::timeline::facing_into::tests::{is_clear, named, said, set_depth};
use crate::turn::{Face, Turn};
use crate::views::tests::round::to;

/// The two ways a list is tried: the part's top level with the side up, and
/// tilted from it, so that it comes to a corner.
const TILTS: [f64; 2] = [0.0, 22.5];

/// `p` with the part in it and every map its list wants.
fn all(p: Project, part: &[Triangle], placed: &PlacedModel) -> (Project, Maps) {
    let (p, mut maps) = holding(p, part, placed);
    give(&mut maps, &p, part, placed);
    assert!(!lacking(&maps, &p, placed));
    (p, maps)
}

/// The facing `f`, the last of the list but what `after` adds, given `top` and
/// no more says nothing; 0.4 deeper it says so and names a depth that is clear.
fn told(p: Project, part: &[Triangle], placed: &PlacedModel, top: f64, tilted: bool, page: &str, why: &str) {
    let mut p = p;
    // Files are written to a thousandth.
    set_depth(&mut p, "f", (top * 1000.0).floor() / 1000.0);
    let (mut p, maps) = all(p, part, placed);
    let quiet = run(&p, &maps);
    assert!(said(&quiet, "f").is_empty() && quiet.models[0].faced.is_none(), "{why}: {:?}", said(&quiet, "f"));
    set_depth(&mut p, "f", top + 0.4);
    let t = is_clear(&p, &maps, "f", top, tilted, why);
    assert!(said(&t, "f")[0].contains(&format!(" mm{page}, over ")), "{why}: {:?}", said(&t, "f"));
    let side = t.models[0].turned.sides.iter().find(|side| side.faced.is_some()).unwrap_or_else(|| panic!("{why}: no side has it"));
    assert_eq!((side.faced.as_ref(), side.drawn.as_ref(), side.side), (t.models[0].faced.as_ref(), None, crate::turn::side_numbers(&p)[p.steps.iter().position(|s| s.id == "f").unwrap()]), "{why}");
}

/// The block tilted `tilt` from level with the bar turned to `degrees`, its
/// middle `far` from the axis towards the tool; what the list does `after`.
fn at_a_quarter(degrees: f64, far: f64, page: &str, after: &[Step]) {
    for tilt in TILTS {
        let (s, c) = degrees.to_radians().sin_cos();
        let (part, placed) = tilted(&plate(SIZE[0], SIZE[1], SIZE[2]), 17.0, degrees + tilt, [40.0, far * s, far * c], [DEEP, THICK]);
        let up = part.iter().flatten().map(|p| (p[1] - DEEP / 2.0) * s + (p[2] - THICK / 2.0) * c).fold(f64::NEG_INFINITY, f64::max);
        let high = DEEP * s.abs() + THICK * c.abs();
        let steps = [&[to("t", degrees), facing("f", 1.0)][..], after].concat();
        told(held_free(steps), &part, &placed, high / 2.0 - up, tilt > 0.0, page, &format!("{degrees}, tilted {tilt}"));
    }
}

#[test]
fn at_90_a_facing_into_the_part_warns_and_names_a_depth() {
    at_a_quarter(90.0, 15.0, " on the back face as it stands", &[]);
}

#[test]
fn at_180_a_facing_into_the_part_warns_and_names_a_depth() {
    at_a_quarter(180.0, 2.0, "", &[]);
}

#[test]
fn at_270_a_facing_into_the_part_warns_and_names_a_depth() {
    at_a_quarter(270.0, 14.0, " on the front face as it stands", &[]);
}

/// Its stock laid from the axis, the grid begun elsewhere.
#[test]
fn at_90_in_a_list_that_goes_on_to_a_slant_it_names_a_depth_too() {
    at_a_quarter(90.0, 15.0, " on the back face as it stands", &[to("s", 30.0), facing("g", 0.5)]);
}

/// The depth is counted from the bar's crown.
#[test]
fn in_a_round_bar_turned_to_90_it_names_a_depth() {
    let block = Block { degrees: 90.0, middle: [30.0, 2.5, 1.0], round: true };
    let (p, maps) = block.all(block.faced(0.3));
    is_clear(&p, &maps, "f", block.depth(), false, "round, at 90");
    let (p, maps) = block.all(block.faced(0.0));
    assert!(said(&run(&p, &maps), "f").is_empty());
}

#[test]
fn at_a_slant_it_warns_and_names_no_depth() {
    for (block, degrees) in [(AT_30, 30.0), (Block { degrees: 337.5, middle: [40.0, -12.0, 1.0], round: false }, 337.5)] {
        assert_eq!(Angle::of(degrees), Angle::of(block.degrees));
        for past in [0.0, 0.3] {
            let (p, maps) = block.all(block.faced(past));
            let lines = said(&run(&p, &maps), "f");
            assert_eq!(lines.len(), usize::from(past > 0.0), "{degrees} {past}: {lines:?}");
            for line in lines {
                assert!(line.contains(&format!(" mm with the bar turned to {degrees}°, over about ")) && line.ends_with(" mm²."), "{line}");
                assert_eq!(named(&line), None);
            }
        }
    }
}

/// A material on the bed, `H` deep and `BED` thick, turned by `turned` and
/// faced there, with the block tilted off level with the side then up; `begins`
/// is how deep below that side a point of the material lies.
fn on_the_bed(turned: Turn, up: Face, level: f64, middle: [f64; 3], page: &str, begins: fn([f64; 3]) -> f64) {
    for tilt in TILTS {
        let (part, placed) = tilted(&plate(SIZE[0], SIZE[1], SIZE[2]), 17.0, level + tilt, middle, [40.0, BED]);
        let mut p = crate::build::tests::project();
        p.base.thickness = BED;
        p.design.as_mut().unwrap().regions.clear();
        p.steps = vec![step("t", Vec::new(), Task::Turn(turned)), facing("f", 1.0)];
        assert_eq!(crate::turn::lies(&p)[1].up(), up);
        let top = part.iter().flatten().map(|p| begins(*p)).fold(f64::INFINITY, f64::min);
        told(p, &part, &placed, top, tilt > 0.0, page, &format!("{up:?} up, tilted {tilt}"));
    }
}

const BED: f64 = 16.0;

#[test]
fn turned_over_about_x_it_names_a_depth() {
    on_the_bed(Turn::over(Axis::X), Face::Bottom, 180.0, [25.0, 3.0, -3.0], "", |p| p[2]);
}

#[test]
fn turned_over_about_y_it_names_a_depth() {
    on_the_bed(Turn::over(Axis::Y), Face::Bottom, 180.0, [25.0, 3.0, -3.0], "", |p| p[2]);
}

#[test]
fn stood_on_an_edge_it_names_a_depth() {
    on_the_bed(Turn::by(Axis::X, 270), Face::Front, 270.0, [25.0, -14.0, 0.5], " on the front edge as it stands", |p| p[1]);
}

/// Over a pocket cut from the other side up into the part, a facing 0.3 too deep
/// opens it: it took 0.3 of the part and no more, though nothing stands there now;
/// to the part's face it took nothing.
#[test]
fn what_a_facing_opens_that_the_other_side_cut_is_not_its_own() {
    // The plate from 3 to 7 up in the 16 of the bed: 9 below the face first up.
    let (part, by) = tilted(&plate(20.0, 14.0, 4.0), 17.0, 0.0, [25.0, 0.0, 5.0 - BED / 2.0], [40.0, BED]);
    for (past, took) in [(0.3, Some(0.3)), (0.0, None)] {
        let mut p = crate::build::tests::project();
        p.base.thickness = BED;
        p.design.as_mut().unwrap().regions = vec![shape(10, [21.0, 17.0, 29.0, 23.0])];
        // From underneath to 0.1 under the plate's top, then the face first up.
        p.steps = vec![turn("t", Axis::X), pocket("under", vec![10], 6.9), turn("back", Axis::X), facing("f", 9.0 + past)];
        let (p, maps) = all(p, &part, &by);
        let t = run(&p, &maps);
        let most = t.steps[3].against[0].cut_into.map(|cut| (cut.most * 1000.0).round() / 1000.0);
        assert_eq!(most, took);
        assert_eq!(said(&t, "f").len(), usize::from(past > 0.0));
        if past > 0.0 {
            is_clear(&p, &maps, "f", 9.0, false, "over the pocket");
        }
    }
}
