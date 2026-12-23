//! A part turned in its place that hangs out of the front or the back of the
//! bar at a slant: refused where it surely does, and else built with a word of
//! how far it may. `slant_past_back` has the hole's place there.
//!
//! **By hand.** The part of `flat`, at the angle a, has its points y from 0 to
//! 18 across the page and z from 0 to 10 up it (20 of the tall one). As the bar
//! first lay such a point is y cos a + z sin a back. The part is turned by 23
//! in its place, its file turned back by as much, so that the box round its box
//! is larger than it is: by 40 sin 23 cos 23 = 14.39 at the front and as much
//! at the back.
//!
//! **What is sure** is a point seen at an end of the part, wherever between the
//! part's bottom and the height of its box it is, and all of the part, by its
//! outline and the areas that keeps. **What may be** is as far as
//! the box goes and what is seen across and over the bottom allows.

use super::slant_tied::{drilling, held, made, with, Way, PLAIN};
use super::*;
use crate::build::{build, Part};
use crate::project::PlacedModel;
use crate::timeline::timeline;
use crate::turn::hangs_out::warnings;
use crate::turn::refusals;
use crate::turn::tests::flat::{bar_with, flat_of, flat_placed, turn_to};

/// The bar: room for the part and the box round it, but for where a test has
/// it hang out.
const DEEP: [f64; 3] = [120.0, 50.0, 40.0];

/// How much further than the part the box round its box reaches, at the front
/// and at the back.
fn excess() -> f64 {
    let (s, c) = 23f64.to_radians().sin_cos();
    40.0 * s * c
}

/// `p` turned to `degrees` with its part's hole drilled, by a bit long enough
/// for it.
fn drilled(p: &Project, degrees: f64) -> Project {
    let mut p = with(p, vec![turn_to("t", degrees), drilling(p)]);
    for tool in &mut p.tools {
        (tool.flute_length, tool.length) = (Some(60.0), Some(75.0));
    }
    p
}

/// How far from the front the part of `p` reaches, by its triangles.
fn from_to(part: &[crate::model::Triangle], placed: &PlacedModel) -> [f64; 2] {
    let ys = || placed.place(part).into_iter().flatten().map(|p| p[1]).collect::<Vec<_>>();
    [ys().into_iter().fold(f64::INFINITY, f64::min), ys().into_iter().fold(f64::NEG_INFINITY, f64::max)]
}

/// The part of `p` and its shapes seen at `degrees` moved by `by` back, as they
/// would be found there: on the page by `by` cos a, and up by `by` sin a.
fn moved(p: &mut Project, degrees: f64, by: f64) {
    let (s, c) = degrees.to_radians().sin_cos();
    let design = p.design.as_mut().unwrap();
    design.models[0].at[1] += by;
    let across = |ring: &mut Vec<[f64; 2]>| ring.iter_mut().for_each(|p| p[1] += by * c);
    for r in &mut design.regions {
        across(&mut r.outer);
        r.holes.iter_mut().for_each(across);
        let f = r.feature.as_mut().unwrap();
        f.floor += by * s;
        f.top = f.top.map(|top| top + by * s);
        for area in &mut f.areas {
            across(&mut area.outer);
            area.holes.iter_mut().for_each(across);
            area.floor += by * s;
            area.top = area.top.map(|top| top + by * s);
        }
    }
}

/// How high the part is lifted at `degrees`: so that it hangs out of the bar
/// before it hangs out of what is seen of the bar on the page, which refuses it
/// by itself.
fn lifted(degrees: f64) -> f64 {
    match degrees {
        30.0 => 2.0,
        120.0 => 18.0,
        210.0 => 15.0,
        _ => 4.0,
    }
}

/// The part hanging out of one side by `by`.
fn hanging(degrees: f64, back: bool, by: f64) -> Project {
    let way = Way { degrees, turn: 23.0, at: [20.0, 1.0], lift: lifted(degrees), ..PLAIN };
    let ((part, _), placed) = way.part();
    let [front, rear] = from_to(&part, &placed);
    let mut p = drilled(&held(way, DEEP), degrees);
    moved(&mut p, degrees, if back { DEEP[1] - rear + by } else { -front - by });
    p
}

fn outside(degrees: f64) -> String {
    format!("\"flat.step\" does not stand inside the bar: it has no shapes seen with the bar turned to {degrees}°. Place it inside the bar.")
}

/// To the next tenth, but for a hundredth.
fn tenth(by: f64) -> f64 {
    (by * 10.0 - 0.1).ceil() / 10.0
}

/// What is said of the part that hangs out.
fn said(by: f64, side: &str) -> String {
    format!("\"flat.step\" may reach up to {} mm out of the {side} of the bar, where there is no material.", tenth(by))
}

/// The warnings the hole is drilled with that say it, alone and in the list:
/// it is not refused, and has a file.
fn warned(p: &Project) -> Vec<String> {
    let its = |all: &[String]| all.iter().filter(|w| w.contains("may reach up to")).cloned().collect::<Vec<_>>();
    let built = made(p, "drill");
    assert_eq!(built.gcode, made(p, "drill").gcode);
    let t = timeline(p).unwrap();
    assert!(t.steps[1].errors.is_empty(), "{:?}", t.steps[1].errors);
    let listed = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap();
    assert_eq!(its(&listed.warnings), its(&built.warnings));
    its(&built.warnings)
}

/// As [`warned`], of a part so far out that its hole may be too, which has
/// words of its own: the part is not what refuses it.
fn not_refused(p: &Project) -> Vec<String> {
    assert!(refusals(p, 1).is_empty());
    let said = warnings(p, 1);
    match build(p, "drill", Part::Pocket) {
        Ok(built) => assert!(said.iter().all(|w| built.warnings.contains(w))),
        Err(why) => assert!(!why.iter().any(|w| w.contains("stand inside the bar")), "{why:?}"),
    }
    said
}

/// The claim that was read off the code: a part 20 tall at 60 has its flat's
/// back corner 20 over its bottom, and taken to be at the bottom that is
/// 20 sin 60 = 17.32 less far back than it is. It hung out by as much with no
/// word. Its back is at 18 cos 60 + 20 sin 60 = 26.32 from its front, the bar
/// made shallower, which does not move the page at 60. Its hole is 15 deep at
/// 3 from the front of the flat, so that its floor is in the bar still.
#[test]
fn a_tall_part_that_hangs_out_of_the_back_by_17_says_so() {
    let (part, faces) = flat_of([40.0, 18.0, 20.0], [13.0, 3.0, 2.5, 15.0], 60.0);
    let (s, c) = (-23f64).to_radians().sin_cos();
    let back = |[x, y, z]: [f64; 3]| [x * c - y * s, x * s + y * c, z];
    let part: Vec<_> = part.iter().map(|t| t.map(back)).collect();
    let faces: Vec<_> = faces.into_iter().map(|f| crate::holes::PartFace { normal: f.normal.map(back), axis: f.axis.map(back), at: f.at.map(back), ..f }).collect();
    let placed = crate::parts::sized(&part, &PlacedModel { turn: 23.0, at: [20.0, 1.0], lift: 8.0, ..flat_placed(&part) });
    let [front, rear] = from_to(&part, &placed);
    let hidden = 20.0 * 0.75f64.sqrt();
    assert!((front - 1.0 - excess()).abs() < 1e-3 && (rear - front - 9.0 - hidden).abs() < 1e-3, "{front} {rear}");
    let p = bar_with(&(part, faces), placed, [120.0, 50.0, 50.0], BarShape::Rectangular, &[], &[60.0], Vec::new());
    let p = Project { tools: held(PLAIN, DEEP).tools, ..p };
    let shallower = |by: f64| {
        let mut p = drilled(&p, 60.0);
        p.design.as_mut().unwrap().height = rear - by;
        p
    };
    // The box goes on 14.39 behind the part, and what is seen of it allows
    // that: the page's edge of the part leans back by tan 60 a mm up.
    for by in [0.51, 5.0, 10.0, 17.26] {
        assert_eq!(warned(&shallower(by)), [said(by + excess(), "back")], "{by}");
    }
    for by in [17.36, 20.0] {
        assert_eq!(build(&shallower(by), "drill", Part::Pocket).unwrap_err(), [outside(60.0)], "{by}");
    }
    // With the box inside the bar as well there is nothing to say.
    assert_eq!(warned(&shallower(-excess() - 0.01)), Vec::<String>::new());
}

/// How far the part hangs out before it is refused, and how much further than
/// it does it is said to reach, by hand, for each side at an angle of every
/// quarter: c and s the angle's.
///
/// The front of the part is its least y c + z s, and what is sure of it is at
/// an end of y with z the worst of 0 and as high as the box goes, h; the back
/// the other way about. h is how high the box round the box, 28.78 deeper than
/// the part, stands on the page over the part's bottom.
///
/// What is allowed further than the part, where its end is not at its bottom:
/// along the leaning edge of what is seen, tan a a mm of height, as far as the
/// box goes up or down from there, and never more than 14.39.
fn sides(degrees: f64) -> [(bool, f64, f64); 2] {
    let (s, c) = degrees.to_radians().sin_cos();
    let ends = [0.0, 18.0].map(|y: f64| y * c);
    let least = |z: f64| ends[0].min(ends[1]) + z * s;
    let most = |z: f64| ends[0].max(ends[1]) + z * s;
    let true_front = least(0.0).min(least(10.0));
    let true_back = most(0.0).max(most(10.0));
    // The box on the page, from its corners as the bar first lay.
    let heights = [0.0, 18.0].into_iter().flat_map(|y: f64| [0.0, 10.0].map(|z| z * c - y * s));
    let (low, high) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| (l.min(z), h.max(z)));
    let up = [true_front - excess(), true_back + excess()].into_iter().flat_map(|y| [low, high].map(|z| y * s + z * c)).fold(f64::NEG_INFINITY, f64::max);
    // Or once all of the part is out: with its outline's areas at hand it is
    // known whole.
    let sure_front = least(0.0).max(least(up)).min(true_back);
    let sure_back = most(0.0).min(most(up)).max(true_front);
    let further = |back: bool, y: f64, z: f64| {
        // The end of the part, and whether what is seen lets it go on.
        if z == 0.0 {
            return 0.0;
        }
        let at = z * c - y * s;
        let room = if back == (s * c > 0.0) { high - at } else { at - low };
        (room * (s / c).abs()).min(excess())
    };
    let (front_y, back_y) = if c > 0.0 { (0.0, 18.0) } else { (18.0, 0.0) };
    let (front_z, back_z) = if s > 0.0 { (0.0, 10.0) } else { (10.0, 0.0) };
    [(false, sure_front - true_front, further(false, front_y, front_z)), (true, true_back - sure_back, further(true, back_y, back_z))]
}

fn at(degrees: f64, hidden: [f64; 2], further: [f64; 2]) {
    let by_hand = sides(degrees);
    for (k, (back, sure, more)) in by_hand.into_iter().enumerate() {
        let side = if back { "back" } else { "front" };
        assert!((sure - hidden[k]).abs() < 0.01 && (more - further[k]).abs() < 0.01, "{degrees} {side}: {sure} {more}");
        assert_eq!(warned(&hanging(degrees, back, 0.02)), [said(0.02 + more, side)], "{degrees} {side}");
        for by in [sure / 2.0, sure - 0.03] {
            assert_eq!(not_refused(&hanging(degrees, back, by)), [said(by + more, side)], "{degrees} {side} {by}");
        }
        for by in [sure + 0.03, sure + 4.0] {
            assert_eq!(build(&hanging(degrees, back, by), "drill", Part::Pocket).unwrap_err(), [outside(degrees)], "{degrees} {side} {by}");
        }
    }
}

/// At 30: the front is the part's bottom front corner, known to a hundredth
/// once it hangs out, and refused from 24.99 sin 30 = 12.49 on, 24.99 being how
/// high the box goes. The back is `slant_past_back`'s: 10 sin 30, and the box
/// goes 9 higher than that corner, 9 tan 30 = 5.20 further back.
#[test]
fn a_part_hanging_out_at_30_is_refused_or_says_so() {
    at(30.0, [12.49, 5.0], [0.0, 5.2]);
}

/// The cosine below 0: the back is a corner 10 up the page, hidden by
/// 10 sin 120, and the front one at the bottom. By an end of it the front is
/// sure from 26.2 on, and all of the part is out before that, by its depth,
/// 18 cos 60 + 10 sin 60 = 17.66.
#[test]
fn a_part_hanging_out_at_120_is_refused_or_says_so() {
    at(120.0, [17.66, 8.66], [0.0, 14.39]);
}

/// Both below 0: as at 30, front and back changed.
#[test]
fn a_part_hanging_out_at_210_is_refused_or_says_so() {
    at(210.0, [5.0, 12.49], [5.2, 0.0]);
}

/// The sine below 0: the front is a corner 10 up the page, and the back is as
/// the front at 120.
#[test]
fn a_part_hanging_out_at_300_is_refused_or_says_so() {
    at(300.0, [8.66, 17.66], [14.39, 0.0]);
}

/// A part turned by 23 whose box is past the back and which itself is not, by
/// more than what is seen of it leaves open, has nothing said of it, nor has
/// one that stands well inside.
#[test]
fn a_part_that_cannot_hang_out_has_nothing_said_of_it() {
    for by in [-5.21, -9.0, -20.0] {
        assert_eq!(warned(&hanging(30.0, true, by)), Vec::<String>::new(), "{by}");
    }
    assert_eq!(warned(&hanging(30.0, true, -5.0)), [said(0.2, "back")]);
    assert_eq!(warned(&hanging(30.0, false, 0.0)), Vec::<String>::new());
}

/// In a bar shallower than the part is deep it may be out of both.
#[test]
fn a_part_out_of_both_sides_names_both() {
    let mut p = hanging(30.0, false, 2.0);
    // 20.59 deep, 2 of it out of the front and 1 out of the back.
    p.design.as_mut().unwrap().height = 18.0 * 0.75f64.sqrt() + 5.0 - 3.0;
    let further = 1.0 + 9.0 * (1.0 / 3f64.sqrt());
    assert_eq!(warned(&p), [format!("\"flat.step\" may reach up to 2 mm out of the front and {} mm out of the back of the bar, where there is no material.", tenth(further))]);
}
