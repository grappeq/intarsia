//! The threads drawn on a part as the page lists them: what is picked from the list is what the step
//! cuts, and the grooves they are made of are those of the grooves' own list.

use super::super::turning_tasks::lathe;
use super::drawn_cut::{drawn, task};
use super::*;
use crate::build::bar_thread::listed::ListedThread;
use crate::build::facts::facts;
use crate::build::grooves::listed::{listed, Listed};
use crate::drawn_threads::tests::{End, Screw};
use crate::grooves::tests::shapes::{bar, from_nearest};
use std::f64::consts::{PI, TAU};

fn list(part: &[Triangle]) -> Listed {
    let out = part.iter().flatten().map(|p| p[1].hypot(p[2])).fold(0.0, f64::max);
    let scene = of_the(part.to_vec(), Far::Tailstock, 2.0 * out + 2.0, thread(0.0, 1.0, |_| ()));
    listed(&scene.p, 1, part).unwrap()
}

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

fn is_listed(screw: Screw, name: Option<&str>) {
    let part = screw.part(0.02);
    let list = list(&part);
    let [one] = &list.threads[..] else { panic!("{screw:?}: {:?}", list.threads) };
    let lead = screw.pitch * f64::from(screw.starts);
    assert!(near(one.lead, lead, 0.002 * lead) && near(one.pitch, screw.pitch, 0.002 * screw.pitch), "{one:?}");
    assert!(near(one.crest, screw.diameter, 0.02) && near(one.root, screw.diameter - 1.2268 * screw.pitch, 0.02), "{one:?}");
    assert_eq!((one.starts, one.hand, one.name), (screw.starts, screw.hand, name), "{screw:?}");
    // Each groove of the list is one of its starts, and it is held by the first.
    assert_eq!(one.grooves, (0..screw.starts as usize).collect::<Vec<_>>());
    assert_eq!((one.at, list.grooves.len()), (list.grooves[0].at, screw.starts as usize));
    // Every triangle of a groove is one of the thread's, and there are some of each.
    assert!(one.grooves.iter().all(|i| list.of.iter().any(|of| usize::from(*of) == i + 1)));

    // The point of any of its grooves picks it, and it goes from where to where the list says.
    let mut scene = drawn(&part, Far::Tailstock, |_| ());
    let mut files = Vec::new();
    for i in &one.grooves {
        task(&mut scene).drawn = Some(list.grooves[*i].at);
        let is = facts(&scene.p, "x", &part).unwrap();
        let (peg, numbers) = (is.peg.unwrap(), is.numbers.unwrap());
        assert!(near(peg.from, one.from, 1e-6) && near(peg.to, one.to, 1e-6) && near(peg.across, one.crest, 0.03), "{peg:?} {one:?}");
        assert_eq!((numbers.starts, numbers.hand, numbers.root, numbers.pitch), (one.starts, one.hand, one.root, one.pitch));
        files.push(file_of(&scene).unwrap().gcode);
    }
    assert!(files.iter().all(|file| *file == files[0]));
}

#[test]
fn an_m6_with_chamfers() {
    is_listed(Screw { chamfer: true, end: End::Chamfer, turned: 0.31, ..Screw::of(6.0, 1.0) }, Some("M6×1"));
}

#[test]
fn two_starts_of_a_left_hand_by_a_shoulder() {
    is_listed(Screw { starts: 2, hand: Hand::Left, end: End::Shoulder, ..Screw::of(10.0, 1.5) }, Some("M10×1.5"));
}

#[test]
fn a_unified_one_into_a_relief_groove() {
    is_listed(Screw { end: End::Relief, turned: 0.7, ..Screw::of(0.19 * 25.4, 25.4 / 32.0) }, Some("#10-32"));
}

/// Drawn as thin as a bought screw it has its name, and one of no table's has none.
#[test]
fn a_name_only_where_a_table_has_one() {
    let name = |diameter: f64, pitch: f64| list(&Screw::of(diameter, pitch).part(0.02)).threads[0].name;
    assert_eq!([name(5.0, 0.8), name(5.85, 1.0), name(8.0, 1.0)], [Some("M5×0.8"), Some("M6×1"), Some("M8×1")]);
    assert_eq!([name(9.0, 1.0), name(6.5, 1.0), name(6.0, 1.1)], [None; 3]);
}

/// Two threads on one part with a groove between them that is none: each has its own grooves by their
/// numbers in the list, and either is picked by its point.
#[test]
fn two_threads_and_a_groove() {
    let v = |off: f64, pitch: f64, skin: f64| (skin - 0.6134 * pitch + ((off - pitch / 12.0) * 3f64.sqrt()).max(0.0)).min(skin);
    // M6 to 9 mm, a slot along the bar from 11 to 19, and two starts of M10 x 1.5 of a left hand from 21 on.
    let along = [(0.0, 9.0, 270), (9.0, 11.0, 4), (11.0, 19.0, 16), (19.0, 21.0, 4), (21.0, 36.0, 300)];
    let part = bar(&along, &[(-PI, PI, 360)], |_| 0.0, |x, a| match x {
        _ if x <= 9.0 => v(from_nearest(1, a - x * TAU).abs() / TAU, 1.0, 3.0),
        _ if x >= 21.0 => v(from_nearest(2, a + x * TAU / 3.0).abs() * 3.0 / TAU, 1.5, 5.0),
        _ if (11.0..=19.0).contains(&x) && from_nearest(1, a).abs() < 0.2 => 4.0,
        _ => 5.0,
    });
    let list = list(&part);
    assert_eq!((list.grooves.len(), list.threads.len()), (4, 2), "{:?} {:?}", list.threads, list.cannot);
    let [small, large] = ["M6×1", "M10×1.5"].map(|name| list.threads.iter().find(|one| one.name == Some(name)).unwrap());
    let from_to = |one: &ListedThread| one.grooves.iter().map(|i| [list.grooves[*i].from, list.grooves[*i].to]).fold([f64::MAX, f64::MIN], |[a, b], [c, d]| [a.min(c), b.max(d)]);
    assert!(small.grooves.len() == 1 && from_to(small)[1] < 9.2 && large.grooves.len() == 2 && from_to(large)[0] > 20.8);
    assert_eq!((small.hand, large.hand, large.starts), (Hand::Right, Hand::Left, 2));
    // The slot is of none.
    assert_eq!(list.grooves.iter().enumerate().filter(|(i, _)| list.threads.iter().all(|one| !one.grooves.contains(i))).count(), 1);
    let mut scene = of_the(part.clone(), Far::Tailstock, 12.0, thread(0.0, 1.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    for one in [small, large] {
        task(&mut scene).drawn = Some(one.at);
        let is = facts(&scene.p, "x", &part).unwrap();
        assert_eq!((is.numbers.unwrap().root, is.why), (one.root, Vec::<String>::new()));
    }
}
