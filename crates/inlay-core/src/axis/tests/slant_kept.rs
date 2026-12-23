//! What the list keeps of a drilling tied to a part, from one run to the next:
//! an end typed in a step above it, short of the floor it begins on, moves
//! where it begins, and its file is made anew each time that changes. On a
//! round bar at a slant, which is seen as thick at every angle; where a step
//! of another side leaves more on the same floor; and with an edge up on the
//! bed.

use super::slant_tied::{clearing, drilling, held, held_from, shape, with, Way, PLAIN, ROUND};
use super::*;
use crate::parts::Parts;
use crate::project::{FeatureKind, FromModel, LevelEnds};
use crate::timeline::{timeline_given, timeline_with, Cache, Timeline};
use crate::turn::tests::flat::{turn_to, BAR};
use crate::turn::{Axis, Face, Lying};

/// The flat of the part of `p`, the material `high` as it lies there, cleared
/// to `short` above it.
fn short_of_the_flat(p: &Project, high: f64, short: f64) -> Step {
    let outline = shape(p, FeatureKind::Outline);
    let areas = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    let level = areas.iter().max_by(|a, b| a.floor.total_cmp(&b.floor)).unwrap();
    let mut clear = clearing(p);
    let tie = clear.from_model.as_mut().unwrap();
    tie.margin = 0.0;
    if short > 0.0 {
        let ends = LevelEnds { start: None, depth: Some(FromModel::to_thousandths(high - level.floor - short)) };
        tie.level_cuts.entry(outline).or_default().insert(level.key.clone(), ends);
    }
    clear
}

fn drilled(t: &Timeline) -> String {
    let at = t.steps.iter().rposition(|s| s.step_id == "drill").unwrap();
    assert!(t.steps[at].errors.is_empty(), "{:?}", t.steps[at].errors);
    t.steps[at].part.as_ref().unwrap().as_ref().as_ref().unwrap().gcode.clone()
}

/// The lists run one after another with one cache: each drilling is the one a
/// fresh run gives, and those of `alike` places are one file, no others.
fn kept_as_fresh(lists: &[Project], alike: [usize; 2]) {
    let mut cache = Cache::default();
    let mut files = Vec::new();
    for (k, p) in lists.iter().enumerate() {
        let kept = drilled(&timeline_with(p, &mut cache, None).unwrap());
        let fresh = drilled(&timeline_given(p, &mut Cache::default(), None, &Parts::none()).unwrap());
        assert!(kept == fresh, "list {k}");
        files.push(kept);
    }
    for (i, a) in files.iter().enumerate() {
        for (j, b) in files.iter().enumerate().skip(i + 1) {
            assert_eq!(a == b, [i, j] == alike, "{i} {j}");
        }
    }
}

#[test]
fn on_a_round_bar_an_end_typed_above_the_drilling_builds_it_anew() {
    let base = held(Way { lift: 13.0, ..PLAIN }, ROUND);
    let list = |short: f64| with(&base, vec![turn_to("t", 30.0), short_of_the_flat(&base, 44.0, short), drilling(&base)]);
    kept_as_fresh(&[0.0, 0.5, 2.0, 0.0].map(list), [0, 3]);
}

/// The flat is cleared to 2 above it, the bar turned away and back, and it is
/// cleared again: the drilling begins at what the second clearing leaves, and
/// the list as a whole says 2 of the first each time.
fn another_side_leaves_more(size: [f64; 3], lift: f64) {
    let base = held(Way { lift, ..PLAIN }, size);
    let high = Lying::at(Angle::of(30.0).unwrap()).size_in(&base)[2];
    let list = |short: f64| {
        let first = Step { id: "first".into(), ..short_of_the_flat(&base, high, 2.0) };
        with(&base, vec![turn_to("t", 30.0), first, turn_to("u", 0.0), turn_to("v", 30.0), short_of_the_flat(&base, high, short), drilling(&base)])
    };
    kept_as_fresh(&[0.5, 1.5, 0.5].map(list), [0, 2]);
}

#[test]
fn what_another_side_leaves_does_not_hide_an_end_typed_on_this_one() {
    another_side_leaves_more(BAR, 5.0);
}

#[test]
fn what_another_side_leaves_does_not_hide_an_end_typed_on_this_one_of_a_round_bar() {
    another_side_leaves_more(ROUND, 13.0);
}

/// On the bed, another side leaves more on the flat, as at a slant: the board
/// is stood on its front edge, laid back and stood so again.
#[test]
fn with_an_edge_up_on_the_bed_what_another_side_leaves_does_not_hide_an_end_typed_on_this_one() {
    let mut base = held_from(Way { degrees: 90.0, ..PLAIN }, BAR, &[Face::Back], &[]);
    base.base.held = Held::Bed;
    let turn = |id: &str, by: u16| step(id, Vec::new(), Task::Turn(Turn::by(Axis::X, by)));
    let list = |short: f64| {
        let first = Step { id: "first".into(), ..short_of_the_flat(&base, 44.0, 2.0) };
        with(&base, vec![turn("t", 90), first, turn("u", 270), turn("v", 90), short_of_the_flat(&base, 44.0, short), drilling(&base)])
    };
    kept_as_fresh(&[0.5, 1.5, 0.5].map(list), [0, 2]);
}

/// On the bed, stood on its front edge: 44 high there and 30 as it first lay.
#[test]
fn with_an_edge_up_on_the_bed_an_end_typed_above_the_drilling_builds_it_anew() {
    let mut base = held_from(Way { degrees: 90.0, ..PLAIN }, BAR, &[Face::Back], &[]);
    base.base.held = Held::Bed;
    let list = |short: f64| {
        let stand = step("t", Vec::new(), Task::Turn(Turn::by(Axis::X, 90)));
        with(&base, vec![stand, short_of_the_flat(&base, 44.0, short), drilling(&base)])
    };
    kept_as_fresh(&[0.0, 0.5, 2.0, 0.0].map(list), [0, 3]);
}
