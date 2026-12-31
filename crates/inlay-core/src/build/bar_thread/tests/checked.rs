//! A sound thread is said to be sound by the list: held against the part, whose peg is plain, its
//! own groove is no cut into it, as the step is checked, as each side of the bar shows it and at
//! the end of the list. And only its own: what else cuts into the peg is found as ever.

use super::super::turning_tasks::{lathe, to};
use super::*;
use crate::timeline::tests::maps_of;
use crate::timeline::{timeline_given, Cache, Timeline};

/// The list of a part turned to a profile, taken through with every map of the part.
fn listed(scene: &Scene, profile: &[[f64; 2]]) -> Timeline {
    listed_of(scene, turned(profile, 120))
}

/// The same of any part.
pub(super) fn listed_of(scene: &Scene, part: Vec<Triangle>) -> Timeline {
    let mut maps = maps_of(&scene.p, &[(1, part.clone())]);
    let placed = &scene.p.design.as_ref().unwrap().models[0];
    crate::between::edge_maps::give(&mut maps, &scene.p, &part, placed);
    crate::between::round_maps::give_round(&mut maps, &scene.p, &part, placed);
    timeline_given(&scene.p, &mut Cache::default(), Some(&maps), &scene.parts).unwrap()
}

/// How deep the part is cut into, as anything of the list says it.
pub(super) fn cuts(t: &Timeline) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let mut add = |what: String, found: Option<f64>| out.extend(found.map(|most| (what, most)));
    for went in &t.steps {
        for a in &went.against {
            add(format!("{} round", went.step_id), a.round.cut_round.map(|cut| cut.most));
            add(format!("{} took", went.step_id), a.cut_into.as_ref().map(|cut| cut.most));
            add(format!("{} holds", went.step_id), a.held.cut_into.as_ref().map(|cut| cut.most));
        }
    }
    let shown = |against: &[f32]| against.iter().copied().fold(0.0f32, f32::min);
    for (i, snapshot) in t.snapshots.iter().enumerate() {
        add(format!("snapshot {i}"), Some(-f64::from(shown(&snapshot.against))).filter(|most| *most > 0.0));
        add(format!("snapshot {i} below"), snapshot.below.as_ref().map(|below| -f64::from(shown(&below.against))).filter(|most| *most > 0.0));
        add(format!("snapshot {i} round"), snapshot.round.as_ref().map(|round| -f64::from(shown(&round.against))).filter(|most| *most > 0.0));
    }
    let model = &t.models[0];
    add("the end".into(), model.end.cut_into.as_ref().map(|cut| cut.most));
    add("the end round".into(), model.round.drawn_round.as_ref().map(|by| by.cut.most));
    for side in &model.turned.sides {
        add(format!("side {}", side.side), side.end.as_ref().and_then(|end| end.cut_into.as_ref()).map(|cut| cut.most));
    }
    out
}

/// A thread is sound where nothing is said of it: on a bar turned down to the part first, looked at
/// from every side after it, at no quarter turn too.
fn sound(profile: &[[f64; 2]], far: Far, step: Step) -> Timeline {
    let thick = 2.0 * profile.iter().map(|p| p[1]).fold(0.0, f64::max) + 2.0;
    let mut scene = in_a(far, thick, profile, step);
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    scene.p.steps.extend([to("aslant", 37.0), to("edge", 90.0), to("under", 180.0)]);
    let t = listed(&scene, profile);
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
        assert!(!went.warnings.iter().any(|line| line.starts_with("Cuts into") || line.contains("not checked")), "{:?}", went.warnings);
    }
    assert_eq!(cuts(&t), []);
    // It was cut, and so deep that it would be found.
    assert!(t.steps[1].part.as_deref().unwrap().is_ok());
    t
}

fn peg(thick: f64) -> [[f64; 2]; 4] {
    [[0.0, thick / 2.0], [10.0, thick / 2.0], [10.0, thick / 2.0 - 1.0], [13.0, thick / 2.0 - 1.0]]
}

#[test]
fn m3() {
    sound(&peg(2.97), Far::Tailstock, thread(0.0, 10.0, |task| (task.diameter, task.pitch) = (3.0, 0.5)));
}

#[test]
fn m6() {
    sound(&peg(5.94), Far::Tailstock, thread(0.0, 10.0, |_| ()));
}

#[test]
fn m10() {
    sound(&peg(9.95), Far::Tailstock, thread(0.0, 10.0, |task| (task.diameter, task.pitch) = (10.0, 1.5)));
}

#[test]
fn two_starts() {
    sound(&peg(5.94), Far::Tailstock, thread(0.0, 10.0, |task| task.starts = 2));
}

/// Its V cuts the widest beside itself along the helix.
#[test]
fn eight_starts_of_a_left_hand() {
    sound(&peg(5.94), Far::Tailstock, thread(0.0, 10.0, |task| (task.starts, task.hand) = (8, Hand::Left)));
}

#[test]
fn a_left_hand() {
    sound(&peg(5.94), Far::Tailstock, thread(0.0, 10.0, |task| task.hand = Hand::Left));
}

#[test]
fn through_a_chamfer() {
    sound(&[[0.0, 2.2], [0.77, 2.97], [8.0, 2.97], [9.7, 2.0]], Far::Free, thread(0.77, 8.0, |_| ()));
}

#[test]
fn into_a_relief_groove() {
    sound(&[[0.0, 2.97], [7.0, 2.97], [7.0, 2.3], [11.0, 2.3], [11.0, 5.0], [15.0, 5.0]], Far::Tailstock, thread(0.0, 7.0, |_| ()));
}

/// By a shoulder, and from the middle of a peg.
#[test]
fn not_whole_at_its_ends() {
    sound(&[[0.0, 2.97], [12.0, 2.97], [12.0, 5.0], [16.0, 5.0]], Far::Tailstock, thread(3.0, 12.0, |_| ()));
}

#[test]
fn a_tip_wider_than_the_root() {
    sound(&peg(5.94), Far::Tailstock, thread(0.0, 10.0, |task| task.tool_id = Some("blunt".into())));
}

#[test]
fn a_sharp_v_and_large_ridges() {
    sound(&peg(5.94), Far::Tailstock, thread(0.0, 10.0, |task| (task.tool_id, task.ridge) = (Some("sharp".into()), 0.5)));
}

/// The bar turned down, and a pocket drawn over the middle of the peg on one side of the axis that
/// goes so deep into it, above the thread or below it.
fn with_a_pocket(into: f64, first: bool) -> Timeline {
    let mut scene = super::super::driven::drawn(in_a(Far::Tailstock, 7.94, &peg(5.94), thread(0.0, 10.0, |_| ())), LOW + 2.0, LOW + 8.0);
    let pocket = crate::turn::tests::pocket("pocket", 0, 1.0 + into);
    scene.p.steps.insert(usize::from(!first), pocket);
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    listed(&scene, &peg(5.94))
}

/// No deeper than the thread's root, 0.62: over its crests that is a cut into the part all the same.
fn a_pocket_is_found(first: bool) {
    let t = with_a_pocket(0.5, first);
    let found = cuts(&t);
    let of = |what: &str| found.iter().find(|(said, _)| said == what).map_or(0.0, |(_, most)| *most);
    assert!(of("pocket took") > 0.4, "{first} {found:?}");
    assert!(of("the end") > 0.4, "{first} {found:?}");
    assert_eq!((of("x round"), of("x took")), (0.0, 0.0), "{first} {found:?}");
}

#[test]
fn another_steps_cut_in_the_peg_before_it_is_found() {
    a_pocket_is_found(true);
}

#[test]
fn another_steps_cut_in_the_peg_after_it_is_found() {
    a_pocket_is_found(false);
}

/// The same list twice, and one that turns the bar to one more side after the thread was kept.
#[test]
fn again_with_what_was_kept() {
    let mut scene = in_a(Far::Tailstock, 7.94, &peg(5.94), thread(0.0, 10.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let part = turned(&peg(5.94), 120);
    let mut cache = Cache::default();
    let mut run = |scene: &Scene| {
        let mut maps = maps_of(&scene.p, &[(1, part.clone())]);
        let placed = &scene.p.design.as_ref().unwrap().models[0];
        crate::between::edge_maps::give(&mut maps, &scene.p, &part, placed);
        crate::between::round_maps::give_round(&mut maps, &scene.p, &part, placed);
        timeline_given(&scene.p, &mut cache, Some(&maps), &scene.parts).unwrap()
    };
    assert_eq!(cuts(&run(&scene)), []);
    assert_eq!(cuts(&run(&scene)), []);
    scene.p.steps.push(to("aslant", 37.0));
    assert_eq!(cuts(&run(&scene)), []);
}
