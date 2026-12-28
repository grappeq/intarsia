//! Where a way along the turning bar bends upwards, at the foot of a leaning wall or where a slope
//! goes level, the bar turns once: else a strip stays on part of the way round, up to 1 mm high,
//! that nothing reckons with. Each case is asked how much its last mill then takes at once, by the
//! file. What it took without those turns stands beside it, where that was too much.

use super::golden::sha256_hex;
use super::lathe_at_once::{most, round_at, Case};
use super::lathe_roughed::{moves_of, outline, reads_back, whole, CELL, LOW};
use crate::lathe::tests::shapes::{about_the_axis, turned};

fn case(profile: Vec<[f64; 2]>, mills: &[[f64; 2]]) -> Case {
    Case { thick: 16.0, ..Case::lathe(profile, mills, |_| ()) }
}

/// The last mill of a step takes no more than its row says, from a little past the part's low end
/// to the bar's own.
fn is_held(profile: Vec<[f64; 2]>, mills: &[[f64; 2]]) {
    let case = case(profile, mills);
    let scene = case.scene();
    let file = whole(&scene, "x");
    assert_eq!(file.program.tools.len(), mills.len());
    let by = most(&case, &scene, &file, [2.0, case.profile[case.profile.len() - 1][0] + 4.0]);
    println!("{by:.2} mm, {:.2} minutes", file.stats.minutes);
    assert_eq!(by, 0.0);
}

/// An end whose wall leans by so much over its height.
fn end(lean: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 6.0], [6.0 - lean, 6.0], [6.0, 0.4]]
}

/// A collar with both its walls so.
fn collar(lean: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 3.0], [8.0, 3.0], [8.0 + lean, 6.0], [11.0, 6.0], [11.0 + lean, 3.0], [18.0, 3.0]]
}

/// From a wall that leans, by a quarter of a circle in so many pieces, onto a cylinder of 3.
fn fillet(radius: f64, pieces: u32) -> Vec<[f64; 2]> {
    let arc = (0..=pieces).rev().map(|i| std::f64::consts::FRAC_PI_2 * 0.97 * f64::from(i) / f64::from(pieces));
    let arc = arc.map(|t| [4.0 + radius * (1.0 - t.sin()), 3.0 + radius * (1.0 - t.cos())]);
    [[0.0, 6.0], [3.95, 6.0]].into_iter().chain(arc).chain([[12.0 + radius, 3.0]]).collect()
}

/// 1.28 mm.
#[test]
fn at_an_end_that_leans_by_a_tenth() {
    is_held(vec![[0.0, 6.0], [11.9, 6.0], [12.0, 0.4]], &[[6.0, 1.0]]);
}

/// 1.07 mm.
#[test]
fn at_a_collar_that_leans_by_a_tenth() {
    is_held(collar(0.1), &[[6.0, 1.0]]);
}

/// 1.06 mm.
#[test]
fn at_a_collar_that_leans_by_a_twentieth() {
    is_held(collar(0.05), &[[6.0, 1.0]]);
}

#[test]
fn at_a_collar_that_leans_by_a_fifth() {
    is_held(collar(0.2), &[[6.0, 1.0]]);
}

#[test]
fn at_a_collar_that_leans_by_a_half() {
    is_held(collar(0.5), &[[10.0, 2.0]]);
}

/// 1.13 mm.
#[test]
fn at_an_end_that_leans_by_a_half() {
    is_held(end(0.5), &[[6.0, 1.0]]);
}

#[test]
fn at_an_end_that_leans_by_a_fifth_with_a_thin_mill() {
    is_held(end(0.2), &[[2.0, 0.3]]);
}

/// The way comes down a wall and goes level.
#[test]
fn after_a_steep_drop() {
    is_held(vec![[0.0, 3.0], [8.0, 3.0], [8.35, 6.0], [12.0, 6.0]], &[[10.0, 2.0]]);
}

/// 0.57 mm.
#[test]
fn where_a_gentle_slope_goes_on_as_a_steep_wall() {
    is_held(vec![[0.0, 6.0], [4.0, 6.0], [4.1, 3.2], [4.5, 3.0], [12.5, 3.0]], &[[4.0, 0.5]]);
}

/// 0.57 mm.
#[test]
fn at_a_small_fillet() {
    is_held(fillet(0.5, 16), &[[4.0, 0.5]]);
}

/// 0.46 mm.
#[test]
fn a_second_mill_in_a_valley_with_a_level_floor() {
    is_held(vec![[0.0, 6.0], [4.0, 6.0], [5.0, 4.0], [8.0, 4.0], [9.0, 6.0], [12.0, 6.0]], &[[10.0, 2.0], [2.0, 0.3]]);
}

/// 1.07 mm with no turn at the lowest place.
#[test]
fn a_second_mill_in_a_valley_of_many_slopes() {
    is_held(vec![[0.0, 6.0], [4.0, 6.0], [4.5, 4.0], [6.5, 3.0], [7.0, 3.0], [9.0, 3.6], [9.6, 6.0], [12.6, 6.0]], &[[6.0, 0.5], [4.0, 1.0]]);
}

/// On a curve the bar turns again only a tenth of the mill's diameter further on, of however
/// many pieces the curve is.
#[test]
fn a_fillet_gets_no_turn_at_each_of_its_corners() {
    let most = [16, 64].map(|pieces| {
        let case = case(fillet(2.8, pieces), &[[6.0, 1.0]]);
        let scene = case.scene();
        let file = whole(&scene, "x");
        // The turns the bar makes over the fillet with the mill standing, pass by pass.
        let mut passes = vec![0];
        for m in moves_of(&scene.p, &file, 1) {
            let (from, to, [a, b]) = (m.stroke.from, m.stroke.to, m.stroke.turned);
            if m.rapid {
                passes.push(0);
            } else if from == to && (a - b - 360.0).abs() < 0.01 && (6.9..9.9).contains(&(to[0] - LOW)) {
                *passes.last_mut().unwrap() += 1;
            }
        }
        println!("{pieces}: {passes:?}, {:.2} minutes", file.stats.minutes);
        passes.into_iter().max().unwrap()
    });
    assert!(most.iter().all(|most| (2..=6).contains(most)), "{most:?}");
}

/// Between two walls that lean the mill comes no lower than where they are as far apart as it is
/// wide. There, and on the cylinder at the foot of a wall, the bar stands as the build says.
#[test]
fn what_stays_between_leaning_walls_is_what_is_said() {
    let case = case(vec![[0.0, 6.0], [4.0, 6.0], [4.5, 3.0], [9.5, 3.0], [10.0, 6.0], [13.0, 6.0], [13.2, 4.0], [21.0, 4.0]], &[[5.5, 1.0]]);
    let scene = case.scene();
    let file = whole(&scene, "x");
    let part = outline(&about_the_axis(&turned(&case.profile, 90), 11.0));
    let stock = case.stock(&scene, &file);
    println!("{:?}", file.left_standing);
    let over = |from: f64, to: f64| {
        let columns = ((LOW + from) / CELL).ceil() as usize..((LOW + to) / CELL) as usize;
        columns.map(|column| round_at(&stock, column)[0] - part.at((column as f64 + 0.5) * CELL)).fold(f64::NEG_INFINITY, f64::max)
    };
    // The most stays at the foot of a wall, from where it falls by up to 0.65 a mm.
    let [groove, foot] = [over(4.3, 9.7), over(13.4, 19.0)];
    println!("{groove} {foot}");
    let said = file.left_standing.iter().filter(|place| place.from < 9.0 && place.to > 5.0).map(|place| place.deep).fold(0.0, f64::max);
    assert!(said > 0.9 && (-0.012..0.07).contains(&(said - groove)), "{groove} where {said} is said");
    assert!(!file.left_standing.iter().any(|place| place.from < 19.0 && place.to > 13.4) && foot < 0.05, "{foot}: {:?}", file.left_standing);
}

/// A part of cylinders, with walls between them that stand straight and high, is built as it was
/// before the bar turned at a bend, to the byte: the hash is that core's. A low shoulder the
/// mill's round edge climbs in a curve, and at the foot of that the bar does turn.
#[test]
fn a_part_with_no_slope_gives_the_file_it_did() {
    let profile = vec![[0.0, 3.0], [8.0, 3.0], [8.0, 6.0], [11.0, 6.0], [11.0, 4.0], [18.0, 4.0]];
    let file = whole(&case(profile, &[[6.0, 1.0]]).scene(), "x");
    assert_eq!(sha256_hex(file.gcode.as_bytes()), "2ea472592194c6d391b505441421566235dc8d724c4ee8d93ab1d7ace65bae25");
}

#[test]
fn a_file_with_turns_at_bends_is_the_same_twice_and_reads_back() {
    let scene = case(collar(0.1), &[[6.0, 1.0]]).scene();
    let [first, second] = [0, 1].map(|_| whole(&scene, "x"));
    reads_back(&first);
    assert_eq!(first, second);
}
