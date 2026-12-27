//! The spindle's housing reaches further to one side of the tool than to the
//! other: its left faces the first chuck, at low X, and its right what is at
//! the bar's far end. On `run`'s bar, as in `wall_housing`, cut 4 deep: the
//! tip is 4.01 over the axis at 0 and 180 and 18.015 at 90 and 270. What holds
//! the bar grips none of it here, so that the whole of its 60.04 mm is left
//! for a cut far from an end, and the collet is as narrow as the bit. No shape
//! is a rectangle. The sizes are made up: 30 to the left and 40 to the right.

use super::crossings::crossed_at;
use super::holder::{one, over_the_middle};
use super::places::{name, pocketed_from_the_tips, refused, SIDES};
use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN, UP};
use super::second_chuck::in_second;
use super::slant::facing;
use super::was::holding;
use super::*;
use crate::build::{build, preview, Part};
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::timeline;
use crate::turn::tests::edges::SIZE;

const LEFT: f64 = 30.0;
const RIGHT: f64 = 40.0;

/// A shape 9 long that begins straight across at `x`, and one that ends there.
pub(super) fn on_from(x: f64) -> Vec<[f64; 2]> {
    vec![[x, 3.0], [x + 9.0, 4.5], [x + 7.0, 12.0], [x, 13.0]]
}

pub(super) fn back_from(x: f64) -> Vec<[f64; 2]> {
    vec![[x - 9.0, 4.5], [x, 3.0], [x, 13.0], [x - 7.0, 12.0]]
}

/// What holds the bar at the end a cut is beside.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Chuck,
    Second,
    Tailstock,
}

use End::*;

const ENDS: [End; 3] = [Chuck, Second, Tailstock];

impl End {
    fn words(self) -> &'static str {
        match self {
            Chuck => "the chuck's jaws",
            Second => "the second chuck's jaws",
            Tailstock => "the tailstock",
        }
    }

    /// Which of the two sides faces it.
    fn of(self, left: f64, right: f64) -> f64 {
        if self == Chuck { left } else { right }
    }
}

/// The housing as it is typed: its width, its left and its right.
pub(super) type Typed = [Option<f64>; 3];

pub(super) fn typed(mut p: Project, [wide, left, right]: Typed) -> Project {
    (p.machine.spindle_diameter, p.machine.spindle_left, p.machine.spindle_right) = (wide, left, right);
    p
}

/// The shape `outer` pocketed at `degrees`, `reaches` from the axis of what is
/// at `end` and next to nothing at the other, with a bit that sticks out `out`
/// at the most and a collet 2 under the housing.
fn held(end: End, (degrees, region): (f64, u32), outer: Vec<[f64; 2]>, reaches: f64, out: f64) -> Project {
    let mut p = pocketed_from_the_tips(degrees, region, outer, end == Tailstock);
    let axis = p.machine.axis.as_mut().unwrap();
    let wide = |here: bool| Some(if here { 2.0 * reaches } else { 4.0 });
    (axis.chuck_diameter, axis.far_chuck_diameter, axis.tailstock_diameter) = (wide(end == Chuck), wide(end == Second), wide(end == Tailstock));
    if end == Second {
        p = in_second(p, 0.0);
    }
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(10.0 + out));
    over_the_bit(&mut p, 3.0, 2.0, 3.0);
    p.machine.min_grip = Some(10.0);
    p
}

/// A pocket over the middle of the axis whose bit's middle comes `off` what is
/// at `end`, 32 from the axis.
fn beside(end: End, side: (f64, u32), off: f64, out: f64, housing: Typed) -> Project {
    let r = 3.175 / 2.0;
    let outer = if end == Chuck { on_from(off - r) } else { back_from(SIZE[0] - off + r) };
    let p = typed(held(end, side, over_the_middle(side.0, outer), 32.0, out), housing);
    p.validate().unwrap();
    p
}

fn least(p: &Project) -> f64 {
    one(&build(p, "cut", Part::Pocket).unwrap().stick_out).0.unwrap_or(0.0)
}

/// With the bit no longer than its cut asks, `reach` and the 2 kept is the
/// nearest the bit's middle comes: a tenth nearer the step is refused, and
/// with a long bit given with what the housing asks.
fn reaches_to(end: End, housing: Typed, reach: f64) {
    for side in SIDES {
        let what = format!("{end:?} {housing:?} {side:?}");
        let p = beside(end, side, reach + 2.0, 6.0, housing);
        let built = build(&p, "cut", Part::Pocket).unwrap_or_else(|why| panic!("{what}: {why:?}"));
        assert_eq!(one(&built.stick_out), (None, Some(6.0), true), "{what}");
        assert_eq!(built.gcode, build(&p, "cut", Part::Pocket).unwrap().gcode, "{what}");
        let t = timeline(&p).unwrap();
        assert!(t.steps[1].errors.is_empty() && t.files[0].complete && t.files[0].problems.is_empty(), "{what}: {:?} {:?}", t.steps[1].errors, t.files[0].problems);

        let p = beside(end, side, reach + 1.9, 6.0, housing);
        let [why] = refused(&p).try_into().unwrap();
        assert!(why.starts_with(&format!("The housing over {} would pass nearer than the 2 mm kept off {}: the bit must stick out at least ", name(&p), end.words())), "{what}: {why}");
        assert!(least(&beside(end, side, reach + 1.9, 50.0, housing)) > 6.0, "{what}");
    }
}

#[test]
fn the_left_of_the_housing_is_kept_off_the_first_chuck() {
    reaches_to(Chuck, [None, Some(LEFT), Some(RIGHT)], LEFT);
}

#[test]
fn the_right_of_the_housing_is_kept_off_the_second_chuck() {
    reaches_to(Second, [None, Some(LEFT), Some(RIGHT)], RIGHT);
}

#[test]
fn the_right_of_the_housing_is_kept_off_the_tailstock() {
    reaches_to(Tailstock, [None, Some(LEFT), Some(RIGHT)], RIGHT);
}

/// With one side typed alone the other is the Carvera Air's.
#[test]
fn a_side_not_typed_is_the_carvera_airs() {
    assert_eq!((HOUSING_LEFT, HOUSING_RIGHT), (35.0, 45.0));
    for end in ENDS {
        reaches_to(end, [None, None, None], end.of(35.0, 45.0));
        reaches_to(end, [None, Some(LEFT), None], end.of(LEFT, 45.0));
        reaches_to(end, [None, None, Some(RIGHT)], end.of(35.0, RIGHT));
    }
}

/// A side typed stands before the width, and the other is half of that.
#[test]
fn a_side_not_typed_is_half_the_width_where_that_is_typed() {
    for end in ENDS {
        reaches_to(end, [Some(66.0), Some(LEFT), None], end.of(LEFT, 33.0));
        reaches_to(end, [Some(66.0), None, Some(RIGHT)], end.of(33.0, RIGHT));
        reaches_to(end, [Some(66.0), None, None], 33.0);
    }
}

/// How far it reaches across the bar is not said by a side: a cut beside the
/// middle asks what one over it asks, up to where the side ends. Half of a
/// width is round, and asks less there.
#[test]
fn a_side_of_its_own_is_straight_across_the_bar() {
    let off = LEFT - 0.5;
    let r = 3.175 / 2.0;
    for end in [Chuck, Second, Tailstock] {
        // 9 mm and more from the middle of the bar, which is 44.03 deep.
        let outer = if end == Chuck { on_from(off - r) } else { back_from(SIZE[0] - off + r) };
        let p = |housing: Typed| typed(held(end, (0.0, DRAWN), outer.clone(), 32.0, 50.0), housing);
        let side = [None, Some(end.of(LEFT, 1.0)), Some(end.of(1.0, LEFT))];
        // 32 and 2 over the axis, less the 2 under the housing and the tip's.
        assert_eq!(least(&p(side)), 27.99, "{end:?}");
        assert_eq!(least(&beside(end, (0.0, DRAWN), off, 50.0, side)), 27.99, "{end:?}");
        assert!(least(&p([Some(2.0 * LEFT), None, None])) < 27.9, "{end:?}");
        assert_eq!(least(&beside(end, (0.0, DRAWN), off, 50.0, [Some(2.0 * LEFT), None, None])), 27.99, "{end:?}");
    }
}

/// A side no wider than the collet is none, whatever the other is: faced from
/// wall to wall at slants, a long side over the wide chuck is asked and the
/// same side turned from it is not.
#[test]
fn at_a_slant_each_side_is_asked_of_its_own_end() {
    for degrees in [30.0, 101.5, 247.5] {
        let at = |far_wide: bool, left: f64, right: f64| {
            let mut p = in_second(turned_bar(vec![to("t", degrees), facing("f", 2.0)]), 0.0);
            let axis = p.machine.axis.as_mut().unwrap();
            let wide = |here: bool| Some(if here { 70.0 } else { 4.0 });
            (axis.chuck_diameter, axis.far_chuck_diameter) = (wide(!far_wide), wide(far_wide));
            (p.tools[0].flute_length, p.tools[0].length) = (None, Some(60.0));
            over_the_bit(&mut p, 3.0, 1.0, 3.0);
            let p = typed(p, [None, Some(left), Some(right)]);
            p.validate().unwrap();
            let built = build(&p, "f", Part::Pocket).unwrap();
            assert_eq!(built.gcode, build(&p, "f", Part::Pocket).unwrap().gcode);
            one(&built.stick_out).0.unwrap_or(0.0)
        };
        let (s, c) = f64::to_radians(degrees).sin_cos();
        let over = (SIZE[1] * s.abs() + SIZE[2] * c.abs()) / 2.0 - 2.0;
        // 2 over the 35 of the jaws, the collet 1 lower.
        let want = 37.0 - 1.0 - over;
        assert!(want > 5.0);
        for far_wide in [false, true] {
            let (near, far) = (at(far_wide, 40.0, 1.5), at(far_wide, 1.5, 40.0));
            let (asked, none) = if far_wide { (far, near) } else { (near, far) };
            assert!((asked - want).abs() < 0.011, "{degrees} {far_wide}: {asked} {want}");
            assert_eq!(none, 0.0, "{degrees} {far_wide}");
        }
    }
}

/// On the way over the bar to the back each side stands for itself, as on every
/// other move: the left with the 2 kept off the first chuck, the right off the
/// second. It would be 77 over the axis, for which the bit is to stick out 45.2, and has 44 to give.
#[test]
fn over_the_bar_to_the_back_each_side_stands_for_itself() {
    for (housing, left, right) in [
        ([None, Some(LEFT), Some(RIGHT)], LEFT, RIGHT),
        ([None, Some(RIGHT), Some(LEFT)], RIGHT, LEFT),
        ([None, None, None], 35.0, 45.0),
        ([Some(66.0), Some(LEFT), None], LEFT, 33.0),
    ] {
        let mut p = beside(Second, SIDES[0], 20.0, 44.0, housing);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.far_chuck_diameter) = (Some(150.0), Some(150.0));
        // A bar long enough to be beside both.
        let at = |x: f64| crossed_at(&p, [200.0, SIZE[1], SIZE[2]], x, UP);
        let refused = |x: f64, what: &str| {
            let [why] = at(x).unwrap_err().try_into().unwrap();
            assert!(why.starts_with(&format!("The housing over {} would pass nearer than the 2 mm kept off {what}: the bit must stick out at least ", name(&p))), "{housing:?}: {why}");
        };
        refused(left + 1.9, "the chuck's jaws");
        assert_eq!(at(left + 2.0).unwrap().0, None, "{housing:?}");
        assert_eq!(at(200.0 - right - 2.0).unwrap().0, None, "{housing:?}");
        refused(200.0 - right - 1.9, "the second chuck's jaws");
    }
}

/// The bar itself is kept off by one round housing, as wide as the wider side,
/// alone and in the list: over the top of the bar beside a pocket 9 deep it is
/// 1 up, 2 of them the collet's. The collet and the shank are far narrower
/// than the cut, and ask only what a pass leaves.
#[test]
fn the_simulation_keeps_the_wider_side_off_the_bar() {
    let at = |housing: Typed| {
        let mut p = turned_bar(vec![to("t", 90.0), pocket("cut", BACK, 9.0)]);
        (p.tools[0].flute_length, p.tools[0].length, p.tools[0].shank_diameter) = (None, Some(60.0), 1.0);
        over_the_bit(&mut p, 1.0, 2.0, 1.0);
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.chuck_diameter, axis.tailstock_diameter) = (Some(4.0), Some(4.0));
        let p = typed(p, housing);
        p.validate().unwrap();
        let alone = one(&preview(&p, "cut", Part::Pocket).unwrap().built.stick_out).0.unwrap();
        let list = one(&timeline(&p).unwrap().files[0].built.as_ref().unwrap().stick_out).0.unwrap();
        assert_eq!(alone, list, "{housing:?}");
        alone
    };
    for housing in [[None, None, None], [None, Some(0.5), Some(20.0)], [None, Some(20.0), Some(0.5)], [Some(40.0), None, None], [Some(1.0), None, Some(20.0)]] {
        assert_eq!(at(housing), 8.0, "{housing:?}");
    }
    for housing in [[None, Some(0.5), Some(0.5)], [Some(1.0), None, None], [Some(40.0), Some(0.5), Some(0.5)]] {
        assert!(at(housing) < 8.0, "{housing:?}");
    }
}

/// Which stands over the bit is said as it counts there: a housing that is a
/// default too.
#[test]
fn a_housing_by_its_sides_is_named_beside_the_collet() {
    for (housing, what) in [([None, None, None], "the collet and the housing"), ([None, Some(1.0), Some(20.0)], "the collet and the housing"), ([None, Some(1.0), Some(1.5)], "the collet")] {
        let mut p = turned_bar(vec![to("t", 90.0), pocket("cut", BACK, 9.0)]);
        (p.tools[0].flute_length, p.tools[0].length) = (None, Some(18.0));
        over_the_bit(&mut p, 3.0, 20.0, 3.0);
        p.machine.min_grip = Some(10.0);
        let p = typed(p, housing);
        let problems = preview(&p, "cut", Part::Pocket).unwrap().problems;
        assert_eq!(problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>(), [format!("{} must stick out 10 mm to keep {what} off the bar, but it is 18 mm long and the collet grips at least 10 mm.", name(&p))]);
    }
}

/// On the bed the two sides are read by nothing: the list is cut the same and
/// asks the same of its bits, with and without the width.
#[test]
fn on_the_bed_the_sides_change_nothing() {
    for wide in [None, Some(50.0)] {
        let mut bare = by_hand(&turned_bar(all_round()));
        bare.tools[0].flute_length = None;
        (bare.machine.holder_diameter, bare.machine.holder_height, bare.machine.spindle_diameter) = (Some(6.0), Some(2.0), wide);
        let told = |p: &Project| {
            let t = timeline(p).unwrap();
            let files: Vec<_> = t.files.iter().map(|f| f.built.as_ref().map(|b| (b.gcode.clone(), b.stick_out.clone(), b.before.clone()))).collect();
            let alone = preview(p, "top", Part::Pocket).unwrap();
            (files, t.steps.iter().map(|s| (s.errors.clone(), s.problems.clone())).collect::<Vec<_>>(), alone.built.gcode, alone.problems)
        };
        let first = told(&bare);
        assert!(first.0.iter().any(|file| file.is_some()));
        assert_eq!(told(&typed(bare.clone(), [wide, Some(200.0), Some(120.0)])), first, "{wide:?}");
        assert_eq!(told(&typed(bare.clone(), [wide, Some(1.0), None])), first, "{wide:?}");
    }
}

/// The two are kept in the project's file where they are typed, and left out
/// of it where they are not; what cannot be is refused as it is read.
#[test]
fn the_sides_are_kept_in_the_file_and_refused_out_of_range() {
    let bare = beside(Chuck, SIDES[0], 20.0, 50.0, [None, None, None]);
    let text = project_to_file_json(&bare);
    assert!(!text.contains("spindleLeft") && !text.contains("spindleRight"));
    let p = typed(bare.clone(), [None, Some(LEFT), Some(RIGHT)]);
    let text = project_to_file_json(&p);
    assert!(text.contains("\"spindleLeft\": 30.0") && text.contains("\"spindleRight\": 40.0"), "{text}");
    assert_eq!(project_from_file_json(&text).unwrap().machine, p.machine);
    for wrong in [0.0, -1.0, 250.1, f64::NAN, f64::INFINITY] {
        for (housing, side) in [([None, Some(wrong), None], "left"), ([None, None, Some(wrong)], "right")] {
            let why = typed(bare.clone(), housing).validate().unwrap_err();
            assert_eq!(why, format!("how far the spindle's housing reaches to the {side} of the tool's middle must be greater than 0 and at most 250 mm"));
        }
    }
    typed(bare, [None, Some(250.0), Some(0.01)]).validate().unwrap();
}

/// FNV-1a of `texts`, 64 bits.
pub(super) fn hash(texts: &[String]) -> u64 {
    texts.iter().flat_map(|text| text.bytes().chain([0])).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn said_of(p: &Project, id: &str) -> Vec<String> {
    let built = build(p, id, Part::Pocket).unwrap();
    vec![built.gcode, format!("{:?}", built.stick_out)]
}

/// `text` with its lines in the order files had before the tool crossed over
/// the bar at the height of travel: lifted and then taken back, and out over the
/// bar before it came down.
fn in_the_order_before(text: &str) -> String {
    let mut lines: Vec<&str> = text.split('\n').collect();
    for at in 1..lines.len() - 1 {
        let is = |by: usize, start: &str| lines[at + by - 1].starts_with(start);
        let back = is(1, "G53 G0 Y") && is(2, "G53 G0 Z") && !is(0, "G53");
        let out = is(0, "G0 X") && is(1, "G0 Z") && is(2, "G0 Y") && at > 1 && lines[at - 2].starts_with("G0 A");
        if back || out {
            lines.swap(at, at + 1);
        }
    }
    lines.join("\n")
}

/// Files with the housing's width alone typed, and how far their bits stick
/// out, are those of the core before it knew of the sides: the hash is that
/// core's, which gave a bit that is asked nothing a least of 0. At the four quarters over the middle and beside it, at slants, and
/// a list in one file.
#[test]
fn a_width_alone_gives_the_files_it_gave() {
    let mut texts = Vec::new();
    for (degrees, region) in SIDES {
        for housing in [3.0, 41.0, 60.0, 96.5] {
            for middle in [true, false] {
                for (far, off) in [(false, 4.0), (false, 29.5), (true, 4.0), (true, 21.0)] {
                    let outer = if far { back_from(SIZE[0] - off) } else { on_from(off) };
                    let outer = if middle { over_the_middle(degrees, outer) } else { outer };
                    let mut p = pocketed_from_the_tips(degrees, region, outer, true);
                    if off == 21.0 {
                        p = in_second(p, 0.0);
                    }
                    p.machine.axis.as_mut().unwrap().chuck_diameter = Some(64.0);
                    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
                    over_the_bit(&mut p, 3.0, 2.0, housing);
                    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(60.0));
                    texts.extend(said_of(&p, "cut"));
                }
            }
        }
    }
    for degrees in [30.0, 101.5, 247.5] {
        let mut p = holding(turned_bar(vec![to("t", degrees), facing("f", 2.0)]), 2.0);
        over_the_bit(&mut p, 3.0, 1.0, 50.0);
        p.tools[0].flute_length = None;
        texts.extend(said_of(&p, "f"));
    }
    let mut p = holding(turned_bar(all_round()), 2.0);
    over_the_bit(&mut p, 3.0, 15.0, 70.0);
    p.tools[0].flute_length = None;
    let t = timeline(&p).unwrap();
    texts.extend(t.files.iter().map(|file| file.built.as_ref().map(|built| format!("{}{:?}", built.gcode, built.stick_out)).unwrap()));
    // The header of that core said all of the bar's length, and in a line of its own
    // how much each chuck held: none here, and 2 mm of the last bars.
    let free = [
        ("60.04 mm from the jaws to the tailstock", "0 mm of it in the chuck, 60.04 mm out of the jaws"),
        ("60.04 mm between the jaws", "0 mm of it in the chuck, 0 mm of it in the second chuck, 60.04 mm between the jaws"),
        ("58.04 mm out of the jaws", "2 mm of it in the chuck, 58.04 mm out of the jaws"),
    ];
    let held_then = |text: &str| {
        free.iter().fold(text.to_string(), |text, (now, then)| {
            text.replace(&format!("(Bar: rectangular, {now}, 44.03 wide, 16.02 thick)"), &format!("(Bar: rectangular, 60.04 mm long, 44.03 wide, 16.02 thick)\n({then})"))
        })
    };
    // It said "deep" of the bar's width and nothing of the
    // soft limits, and its files went to the back and out from it in another
    // order: nothing else of a file differs from its.
    let soft_limits = format!("({SOFT_LIMITS})\n");
    let as_then: Vec<String> = texts.iter().map(|t| held_then(&in_the_order_before(t)).replace(&soft_limits, "").replace(" mm long, 44.03 wide, ", " mm long, 44.03 deep, ").replace("least: None", "least: Some(0.0)")).collect();
    assert_eq!((texts.len(), hash(&as_then)), (263, 0xaa1c_2add_01a8_1350));
}
