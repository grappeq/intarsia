//! The angles the page winds a path round the bar by, of files that wind: a profile, grooves
//! and a parting off, joined in one file and each by itself.

use super::super::turning_tasks::{lathe, part_off};
use super::*;
use crate::around::bar_angles_tests::{of_its_file, of_the_list};
use crate::timeline::{timeline_given, Cache};

/// The angles of each step of the list of a scene, then of the grooves' own file.
fn angles(scene: &Scene) -> Vec<Vec<[f64; 2]>> {
    let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.file == Some(0)), "{:?}", t.steps.iter().map(|went| &went.errors).collect::<Vec<_>>());
    let mut all: Vec<_> = (0..t.steps.len()).map(|index| of_the_list(&scene.p, &t, index)).collect();
    all.push(of_its_file(&scene.p, "x", &file_of(scene).unwrap()));
    all
}

/// How far apart the least and the most of the angles are.
fn spread(turned: &[[f64; 2]]) -> f64 {
    let ends = || turned.iter().flatten().copied();
    ends().fold(f64::NEG_INFINITY, f64::max) - ends().fold(f64::INFINITY, f64::min)
}

/// Each of a joined file's steps begins at the angle that file says, and on a machine that
/// counts A the other way the angles are the same.
#[test]
fn a_file_that_winds_says_the_angles_of_every_move() {
    let mut scene = scene(&wound(Section::Ball(1.0), 0.4, 13.0), 12.0, &["ball 2"]);
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    scene.p.steps.push(part_off("off", |_| ()));
    let all = angles(&scene);
    // Round and round for the profile, along the lead for the grooves.
    assert!(spread(&all[0]) > 3600.0 && spread(&all[1]) > 200.0 && spread(&all[2]) >= 360.0, "{:?}", all.iter().map(|a| spread(a)).collect::<Vec<_>>());
    scene.p.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    let other = angles(&scene);
    for (one, other) in all.iter().zip(&other) {
        assert_eq!(one.len(), other.len());
        assert!(one.iter().flatten().zip(other.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}

/// Straight grooves are cut with the bar standing: no cut turns it, and each move still has
/// the angle it stands at.
#[test]
fn grooves_cut_with_the_bar_standing_have_their_angles() {
    let scene = scene(&on(|_| R, SHORT, 2, Section::Ball(1.0), 0.4, f64::INFINITY), 12.0, &["ball 2"]);
    let all = angles(&scene);
    assert!(all[0].iter().all(|[from, to]| from == to));
    assert!((spread(&all[0]) - 180.0).abs() < 1.0, "{}", spread(&all[0]));
}
