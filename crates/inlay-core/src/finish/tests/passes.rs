//! The passes held against the part by brute force: how near the ball comes
//! to every triangle, and how much is left at places thrown over it. Neither
//! asks what laid them.

use super::parts::{drawn_out, irregular, less, nearest, seen, size, Chance, Put};
use crate::finish::kernel::Kernel;
use crate::finish::left::Why;
use crate::finish::passes::{lay, Along, Asked, Kind, Passes, Refused, Way, TOLERANCE};
use crate::geom::fixtures::{circle, rect};
use crate::geom::{point_segment_distance, Region};
use crate::model::fixtures::{band, cap, hill, inside_out, moved, plate_with_pocket, rebate, slot_under_a_shelf};
use crate::model::Triangle;
use crate::toolpath::P3;

fn all(part: &[Triangle]) -> Vec<usize> {
    (0..part.len()).collect()
}

/// A ball of 1 mm and a ridge of 0.02 mm, along X.
fn asked<'a>(part: &'a [Triangle], shapes: &'a [usize]) -> Asked<'a> {
    Asked {
        part,
        shapes,
        everything: None,
        along: Along::X,
        ridge: 0.02,
        radius: 1.0,
        lowest: -50.0,
        keep_out: &[],
        tolerance: TOLERANCE,
        zero: [0.0; 3],
    }
}

/// All the runs of the path that are cut without going up, the ways between
/// passes with them.
fn cut(passes: &Passes) -> Vec<Vec<P3>> {
    let mut runs: Vec<Vec<P3>> = Vec::new();
    for pass in &passes.passes {
        assert!(pass.points.len() > 1);
        match &pass.way {
            Way::Over => runs.push(pass.points.clone()),
            Way::On(way) => {
                let run = runs.last_mut().expect("the first pass is come to from above");
                run.extend(way);
                run.extend(&pass.points);
            }
        }
    }
    runs
}

fn point_to_line(p: P3, a: P3, b: P3) -> f64 {
    let (e, w) = (less(b, a), less(p, a));
    let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let t = if dot(e, e) > 0.0 { (dot(e, w) / dot(e, e)).clamp(0.0, 1.0) } else { 0.0 };
    size([0, 1, 2].map(|i| w[i] - t * e[i]))
}

/// Every stretch keeps off the part: the ball, by its distance from each
/// triangle at places along it, and the shank over it, by the kernel.
fn keeps_off(name: &str, asked: &Asked, passes: &Passes) {
    let kernel = Kernel::new(asked.part, asked.radius).unwrap();
    let every = passes.passes.iter().map(|p| p.points.len()).sum::<usize>().div_ceil(1500).max(1);
    for run in cut(passes) {
        for p in &run {
            assert!(p[2] >= asked.lowest, "{name}: {p:?} is too low");
            for i in 0..3 {
                let grains = (p[i] - asked.zero[i]) * 1000.0;
                assert!((grains - grains.round()).abs() < 1e-6, "{name}: {p:?} is not as a file has it");
            }
        }
        for (i, pair) in run.windows(2).enumerate() {
            if let Some(deepest) = kernel.deepest(pair[0], pair[1]) {
                assert!(deepest.into <= 0.0, "{name}: {pair:?} goes in by {deepest:?}");
            }
            if i % every == 0 {
                for t in [0.0, 0.21, 0.5, 0.83] {
                    let middle = [0, 1, 2].map(|k| pair[0][k] + t * (pair[1][k] - pair[0][k]) + if k == 2 { asked.radius } else { 0.0 });
                    let off = nearest(middle, asked.part);
                    assert!(off >= asked.radius, "{name}: the ball is {} into the part at {middle:?}", asked.radius - off);
                }
            }
        }
    }
}

/// The most left at places thrown over the triangles asked for that the ball
/// can touch, and how many those are.
fn most_left(asked: &Asked, passes: &Passes, places: usize, skip: impl Fn(P3) -> bool) -> (f64, P3, usize) {
    let mut chance = Chance(9);
    let runs = cut(passes);
    let kernel = Kernel::new(asked.part, asked.radius).unwrap();
    let faces: Vec<(Triangle, P3, f64)> = asked
        .shapes
        .iter()
        .filter_map(|&i| {
            let t = asked.part[i];
            let (u, v) = (less(t[1], t[0]), less(t[2], t[0]));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let long = size(n).copysign(n[2]);
            let n = n.map(|v| v / long);
            (n[2] > 1e-3 && (n[2] < 0.999_999 || asked.everything.is_some())).then_some((t, n, long.abs()))
        })
        .collect();
    let whole: f64 = faces.iter().map(|f| f.2).sum();
    let mut worst = (0.0, [0.0; 3], 0);
    for (t, n, area) in faces {
        let share = places as f64 * area / whole;
        let count = share.floor() as usize + usize::from(chance.next() < share.fract());
        for _ in 0..count {
            let (mut s, mut w) = (chance.next(), chance.next());
            if s + w > 1.0 {
                (s, w) = (1.0 - s, 1.0 - w);
            }
            let p = [0, 1, 2].map(|i| t[0][i] + s * (t[1][i] - t[0][i]) + w * (t[2][i] - t[0][i]));
            let tip = [0, 1, 2].map(|i| p[i] + asked.radius * n[i] - if i == 2 { asked.radius } else { 0.0 });
            // Only where a ball a little off the part has room, and may be.
            let room = kernel.tip(tip[0], tip[1]).is_none_or(|z| z <= tip[2] + 1e-5 / n[2]);
            if !room || tip[2] < asked.lowest || skip(p) {
                continue;
            }
            worst.2 += 1;
            // As far below the ball's middle as its tip is.
            let below = [p[0], p[1], p[2] - asked.radius];
            let left = runs
                .iter()
                .flat_map(|run| run.windows(2))
                .map(|w| point_to_line(below, w[0], w[1]))
                .fold(f64::INFINITY, f64::min)
                - asked.radius;
            if left > worst.0 {
                (worst.0, worst.1) = (left, p);
            }
        }
    }
    worst
}

/// Lays the passes, and holds them against the part and the ridge.
fn holds(name: &str, asked: &Asked) -> Passes {
    let passes = lay(asked).unwrap();
    keeps_off(name, asked, &passes);
    let (left, at, places) = most_left(asked, &passes, 1500, |_| false);
    assert!(places > 100, "{name}: {places} places");
    assert!(left <= asked.ridge, "{name}: {left} left at {at:?}");
    assert!(passes.ridge <= asked.ridge, "{name}: {} measured", passes.ridge);
    passes
}

fn kinds(passes: &Passes) -> (usize, usize) {
    let level = passes.passes.iter().filter(|p| p.kind == Kind::Level).count();
    (passes.passes.len() - level, level)
}

/// Two floors at 0 and at `up` with a slope of `degrees` between them.
fn ramp(degrees: f64, up: f64) -> Vec<Triangle> {
    let far = up / degrees.to_radians().tan();
    drawn_out(&[[-8.0, 0.0], [0.0, 0.0], [far, up], [far + 8.0, up]], 5.0)
}

/// A round top on a floor: a slice of a ball, or half of one.
fn dome(radius: f64, sunk: f64, sides: usize) -> Vec<Triangle> {
    let rings = sides / 4;
    let most = (sunk / radius).acos();
    let ring = |i: usize| {
        let (sin, cos) = (most * i as f64 / rings as f64).sin_cos();
        (circle(0.0, 0.0, radius * sin, sides), radius * cos - sunk)
    };
    let mut part = cap(&ring(1).0, ring(1).1);
    for i in 1..rings {
        let ((a, za), (b, zb)) = (ring(i), ring(i + 1));
        part.extend(band(&a, za, &b, zb));
    }
    let foot = ring(rings).0;
    part.extend(band(&foot, 0.0, &circle(0.0, 0.0, radius + 6.0, sides), 0.0));
    part
}

#[test]
fn the_ridge_holds_on_a_slope_of_any_angle_whichever_way_it_falls() {
    for degrees in [8.0, 30.0, 44.0, 46.0, 70.0, 88.0] {
        for turn in [0.0, 90.0, 27.0] {
            let part = Put(turn, [3.0, -2.0]).part(&ramp(degrees, 3.0));
            let shapes = all(&part);
            let passes = holds(&format!("{degrees} degrees turned {turn}"), &asked(&part, &shapes));
            let (side, level) = kinds(&passes);
            assert_eq!((side > 0, level > 0), (degrees < 45.0, degrees > 45.0));
            // At its foot the ball lies on the floor before it touches it.
            assert!(passes.left.iter().all(|l| l.why == Why::Tight), "{:?}", passes.left);
        }
    }
}

#[test]
fn the_ridge_holds_on_a_dome_of_both_kinds_and_upright_at_its_rim() {
    for (radius, sunk, sides) in [(5.0, 0.0, 96), (7.0, 3.0, 64)] {
        for along in [Along::X, Along::Y] {
            let part = Put(13.0, [1.0, 2.0]).part(&dome(radius, sunk, sides));
            let shapes = all(&part);
            let passes = holds("a dome", &Asked { along, ..asked(&part, &shapes) });
            let (side, level) = kinds(&passes);
            assert!(side > 5 && level > 3, "{side} and {level}");
            // Its level top is a facet of it, and gone over.
            assert!(cut(&passes).iter().flatten().any(|p| p[2] > radius - sunk - 0.02 && p[0].hypot(p[1]) < 3.0));
        }
    }
}

/// A line along x drawn out along y, in facets fine enough to pass for round.
fn along_x(from: f64, to: f64, z: impl Fn(f64) -> f64) -> Vec<Triangle> {
    let line: Vec<[f64; 2]> = (0..=160).map(|i| from + (to - from) * f64::from(i) / 160.0).map(|x| [x, z(x)]).collect();
    drawn_out(&line, 5.0)
}

fn holds_in_a_groove_and_over_a_wave(turn: f64) {
    // Grooves near the ball's own size are the hard ones.
    for radius in [1.05_f64, 1.4, 4.0] {
        let part = Put(turn, [0.0, 0.0]).part(&along_x(-0.97 * radius, 0.97 * radius, |x| 6.0 - (radius * radius - x * x).sqrt()));
        let shapes = all(&part);
        holds(&format!("a groove of {radius}"), &asked(&part, &shapes));
    }
    let part = Put(turn, [0.0, 0.0]).part(&along_x(-7.0, 7.0, |x| 2.0 * x.sin()));
    let shapes = all(&part);
    holds("a wave", &asked(&part, &shapes));
}

#[test]
fn the_ridge_holds_in_a_groove_and_over_a_wave() {
    holds_in_a_groove_and_over_a_wave(0.0);
}

#[test]
fn the_ridge_holds_in_a_groove_and_over_a_wave_a_quarter_round() {
    holds_in_a_groove_and_over_a_wave(90.0);
}

#[test]
fn the_ridge_holds_in_a_groove_and_over_a_wave_at_a_slant() {
    holds_in_a_groove_and_over_a_wave(35.0);
}

/// A hollow in facets, as a reader of a CAD file gives it: a pass right
/// beside a crease leaves the other side of it to the next.
#[test]
fn the_ridge_holds_in_a_hollow_of_coarse_facets() {
    for facet in [0.3_f64, 0.45, 0.7] {
        let line: Vec<[f64; 2]> = (-7..=7).map(|i| (f64::from(i) * facet / 9.0).sin_cos()).map(|(s, c)| [9.0 * s, 9.0 - 9.0 * c]).collect();
        let part = Put(90.0, [0.0, 0.0]).part(&drawn_out(&line, 4.0));
        let shapes = all(&part);
        holds(&format!("facets of {facet}"), &asked(&part, &shapes));
        holds(&format!("facets of {facet}, a finer ridge"), &Asked { ridge: 0.01, ..asked(&part, &shapes) });
    }
}

#[test]
fn a_corner_tighter_than_the_ball_is_left_and_said_so() {
    // A groove with sides at 40 degrees and one with sides at 65, sharp at
    // the bottom: the ball touches both sides and not what is under it.
    for (degrees, turn) in [(40.0_f64, 0.0), (40.0, 63.0), (65.0, 20.0)] {
        let up = 4.0 * degrees.to_radians().tan();
        let part = Put(turn, [0.0, 0.0]).part(&drawn_out(&[[-4.0, up], [0.0, 0.0], [4.0, up]], 5.0));
        let shapes = all(&part);
        let passes = holds("a sharp groove", &asked(&part, &shapes));
        let tight = passes.left.iter().find(|l| l.why == Why::Tight).unwrap();
        // Each side below where the ball touches it, 10 long.
        let below = degrees.to_radians().tan();
        assert!((tight.area - 20.0 * below).abs() < 0.3 * 20.0 * below, "{tight:?} of {}", 20.0 * below);
        assert!(passes.left.iter().all(|l| l.why == Why::Tight), "{:?}", passes.left);
    }
}

#[test]
fn a_pass_ends_at_the_floor_at_the_wall_and_at_the_edge() {
    for (degrees, along) in [(30.0_f64, Along::X), (30.0, Along::Y), (60.0, Along::X)] {
        let slope = degrees.to_radians();
        let far = 3.0 / slope.tan();
        // A floor, a slope up from it at 0, and past its top a drop.
        let part = drawn_out(&[[-8.0, 0.0], [0.0, 0.0], [far, 3.0], [far, -4.0]], 5.0);
        let shapes = all(&part);
        let passes = holds("a slope and a drop", &Asked { along, ..asked(&part, &shapes) });
        // The ball touches the floor and the slope, and at the top the edge.
        let (low, high) = (-(slope / 2.0).tan(), far - slope.sin());
        let x = || cut(&passes).into_iter().flatten().map(|p| p[0]);
        let (least, most) = (x().fold(f64::INFINITY, f64::min), x().fold(f64::NEG_INFINITY, f64::max));
        assert!(least >= low - 0.003 && least < low + 0.02, "{least}, not {low}");
        assert!(most <= high + 0.003 && most > high - 0.02, "{most}, not {high}");
        // Nor does it run out past the slope's ends, where nothing is under it.
        assert!(cut(&passes).iter().flatten().all(|p| p[1].abs() < 5.003));
    }
    // A slope up to a wall: the ball stops beside it, and does not go up it.
    let part = Put(31.0, [0.0, 0.0]).part(&drawn_out(&[[-8.0, 0.0], [0.0, 0.0], [6.0, 2.0], [6.0, 9.0], [12.0, 9.0]], 5.0));
    let shapes = all(&part);
    let passes = holds("a slope and a wall", &asked(&part, &shapes));
    assert!(cut(&passes).iter().flatten().all(|p| p[2] < 2.0));
}

#[test]
fn floors_and_walls_are_left_unless_everything_is_asked_for() {
    let part = Put(19.0, [0.0, 0.0]).part(&plate_with_pocket());
    let shapes = all(&part);
    let without = lay(&asked(&part, &shapes)).unwrap();
    assert_eq!((without.passes.len(), without.left), (0, Vec::new()));

    let turned = |ring: Vec<[f64; 2]>| Region::new(ring.into_iter().map(|p| Put(19.0, [0.0, 0.0]).at(p[0], p[1])).collect());
    let bound = [turned(rect(5.0, 4.0, 25.0, 18.0))];
    let part_asked = Asked { everything: Some(&bound), ridge: 0.05, ..asked(&part, &[]) };
    let passes = lay(&part_asked).unwrap();
    keeps_off("everything", &part_asked, &passes);
    let (side, level) = kinds(&passes);
    assert!(side > 20 && level > 2, "{side} and {level}");
    // The floor and the top are gone over inside the bound and not outside.
    for run in cut(&passes) {
        for p in run {
            let at = [p[0], p[1]];
            assert!(bound[0].contains(at) || bound[0].distance_to_boundary(at) < 0.003, "{p:?}");
        }
    }
    let shapes_in: Vec<usize> = shapes.clone();
    let (left, at, places) = most_left(&Asked { shapes: &shapes_in, ..part_asked }, &passes, 6000, |p| !bound[0].contains([p[0], p[1]]));
    assert!(places > 200 && left <= 0.05, "{left} at {at:?} of {places}");
}

#[test]
fn a_whole_part_asked_for_is_not_rolled_off_at_its_edge() {
    let part = moved(&hill(16.0, 10), [0.0, 0.0, 0.0]);
    let bound = [Region::new(rect(0.0, 0.0, 16.0, 16.0))];
    let part_asked = Asked { everything: Some(&bound), ..asked(&part, &[]) };
    let passes = lay(&part_asked).unwrap();
    keeps_off("a hill", &part_asked, &passes);
    // Its slopes at the edge are gentle: a ball that touches them there has
    // its middle less than half its radius outside, and one that rolls off
    // all of it.
    for p in cut(&passes).into_iter().flatten() {
        let at = [p[0], p[1]];
        assert!(bound[0].contains(at) || bound[0].distance_to_boundary(at) < 0.5, "{p:?}");
    }
}

#[test]
fn nothing_goes_below_the_lowest_or_into_what_is_kept_out_of() {
    let part = Put(8.0, [0.0, 0.0]).part(&dome(6.0, 0.0, 64));
    let shapes = all(&part);
    let keep_out = [Region::new(circle(4.0, 3.0, 2.5, 7)), Region::new(rect(-6.0, -1.0, -2.0, 1.0)), Region::new(circle(5.0, 2.0, 2.0, 9))];
    let part_asked = Asked { lowest: 1.2345, keep_out: &keep_out, zero: [0.0, 0.0, 0.0004], ..asked(&part, &shapes) };
    let passes = lay(&part_asked).unwrap();
    keeps_off("a dome kept off", &part_asked, &passes);
    assert!(passes.passes.len() > 10);
    for run in cut(&passes) {
        for pair in run.windows(2) {
            for region in &keep_out {
                for i in 0..=20 {
                    let t = f64::from(i) / 20.0;
                    let at = [0, 1].map(|k| pair[0][k] + t * (pair[1][k] - pair[0][k]));
                    assert!(!region.contains(at), "{at:?} is in {region:?}");
                }
            }
        }
    }
    let why: Vec<Why> = passes.left.iter().map(|l| l.why).collect();
    assert!(why.contains(&Why::Low) && why.contains(&Why::KeptOut), "{:?}", passes.left);
    // What is left stays between the two: the ridge holds up to them.
    let near = |p: P3| {
        let out = (p[0].hypot(p[1]) / 6.0 * 7.0) / p[0].hypot(p[1]).max(1e-9);
        let axis = [p[0] * out, p[1] * out];
        keep_out.iter().any(|r| r.contains(axis) || r.distance_to_boundary(axis) < 0.3)
    };
    let (left, at, places) = most_left(&part_asked, &passes, 1500, |p| near(p) || p[2] < 2.4);
    assert!(places > 100 && left <= 0.02, "{left} at {at:?} of {places}");
}

/// The part with every triangle cut in four, and one of each four again in
/// two, in another order and wound any way.
fn split(part: &[Triangle]) -> Vec<Triangle> {
    let middle = |a: P3, b: P3| [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
    let mut out: Vec<Triangle> = part
        .iter()
        .flat_map(|&[a, b, c]| {
            let (d, e, f) = (middle(a, b), middle(b, c), middle(c, a));
            let g = middle(d, e);
            [[a, d, f], [d, b, e], [e, f, c], [f, d, g], [e, g, f]]
        })
        .collect();
    let mut chance = Chance(3);
    for i in (1..out.len()).rev() {
        out.swap(i, (chance.next() * (i + 1) as f64) as usize);
    }
    inside_out(&out)
}

#[test]
fn the_path_is_the_same_every_run_and_however_the_triangles_are_split() {
    let ways = |passes: &Passes| -> Vec<(Kind, bool)> { passes.passes.iter().map(|p| (p.kind, p.way == Way::Over)).collect() };
    for part in [Put(13.0, [1.0, 2.0]).part(&dome(5.0, 1.0, 40)), Put(-20.0, [0.0, 0.0]).part(&ramp(38.0, 3.0))] {
        let shapes = all(&part);
        let once = lay(&asked(&part, &shapes)).unwrap();
        assert_eq!(once, lay(&asked(&part, &shapes)).unwrap());
        let other = split(&part);
        let shapes = all(&other);
        let again = lay(&asked(&other, &shapes)).unwrap();
        assert_eq!(ways(&once), ways(&again));
        for (a, b) in once.passes.iter().zip(&again.passes) {
            for (p, line) in a.points.iter().map(|p| (p, &b.points)).chain(b.points.iter().map(|p| (p, &a.points))) {
                let off = line.windows(2).map(|w| point_to_line(*p, w[0], w[1])).fold(f64::INFINITY, f64::min);
                assert!(off < 0.004, "{p:?} is {off} off");
            }
        }
    }
}

#[test]
fn a_link_stays_on_the_surface_between_passes_of_one_slope() {
    let part = Put(12.0, [0.0, 0.0]).part(&ramp(30.0, 3.0));
    let shapes = all(&part);
    let passes = lay(&asked(&part, &shapes)).unwrap();
    let over = passes.passes.iter().filter(|p| p.way == Way::Over).count();
    assert!(over * 5 < passes.passes.len(), "{over} of {}", passes.passes.len());
    // Round a dome's steep side, a pass closed on itself follows another,
    // the part on its right.
    let part = dome(6.0, 0.0, 64);
    let shapes = all(&part);
    let passes = lay(&Asked { along: Along::Y, ..asked(&part, &shapes) }).unwrap();
    let level: Vec<_> = passes.passes.iter().filter(|p| p.kind == Kind::Level).collect();
    assert!(level.iter().skip(1).all(|p| p.way != Way::Over));
    for pass in &level {
        assert_eq!(pass.points.first(), pass.points.last());
        let turned: f64 = pass.points.windows(2).map(|w| w[0][0] * w[1][1] - w[0][1] * w[1][0]).sum();
        assert!(turned < 0.0, "round the wrong way");
    }
    assert!(level.windows(2).all(|w| w[1].points[0][2] <= w[0].points[0][2]));
}

/// A part of [`irregular`], gone over with a ball of `radius`.
fn is_never_cut_into(place: usize, (radius, everything, along): (f64, bool, Along)) {
    let (name, part) = irregular().swap_remove(place);
    let shapes = all(&part);
    let [x0, y0, x1, y1] = seen(&part, 1.0);
    let bound = [Region::new(rect(x0, y0, x1, y1))];
    let part_asked = Asked {
        everything: everything.then_some(&bound[..]),
        radius,
        along,
        ridge: 0.04,
        zero: [0.123_4, -7.7, 3.000_7],
        ..asked(&part, &shapes)
    };
    let passes = lay(&part_asked).unwrap();
    keeps_off(name, &part_asked, &passes);
    // With everything asked for there is always something to go over.
    assert!(!everything || passes.passes.len() > 10, "{name}: {}", passes.passes.len());
}

/// A test a part and a way of going over it, so that they run side by side.
macro_rules! never_cut_into {
    ($($name:ident: $place:literal,)*) => {
        $(mod $name {
            use super::*;

            #[test]
            fn with_a_small_ball() {
                is_never_cut_into($place, (0.6, false, Along::Y));
            }

            #[test]
            fn with_a_large_ball() {
                is_never_cut_into($place, (2.0, false, Along::X));
            }

            #[test]
            fn over_everything() {
                is_never_cut_into($place, (1.0, true, Along::X));
            }
        })*

        #[test]
        fn every_irregular_part_has_its_test() {
            assert_eq!([$($place),*].len(), irregular().len());
        }
    };
}

never_cut_into! {
    a_drafted_pocket_is_never_cut_into: 0,
    a_counterbore_is_never_cut_into: 1,
    a_tumbled_counterbore_is_never_cut_into: 2,
    a_slot_under_a_shelf_is_never_cut_into: 3,
    a_tumbled_slot_is_never_cut_into: 4,
    a_hill_is_never_cut_into: 5,
    triangles_thrown_about_are_never_cut_into: 6,
    others_thrown_about_are_never_cut_into: 7,
}

#[test]
fn what_lies_under_something_is_said_to() {
    let part = slot_under_a_shelf(false);
    let mut bevelled = part.clone();
    // A slope under the shelf, where no tool from above comes.
    let (low, high) = crate::model::extent(&part).unwrap();
    let top = high[2] + 5.0;
    bevelled.push([[low[0], low[1], low[2]], [high[0], low[1], low[2]], [high[0], high[1], low[2] + 1.0]]);
    bevelled.extend([[[low[0], low[1], top], [high[0], low[1], top], [high[0], high[1], top]]]);
    let shapes = [part.len()];
    let passes = lay(&asked(&bevelled, &shapes)).unwrap();
    assert!(passes.passes.is_empty());
    assert_eq!(passes.left.iter().map(|l| l.why).collect::<Vec<_>>(), [Why::Under]);
}

#[test]
fn what_cannot_be_worked_with_is_refused_and_nothing_is_no_passes() {
    let part = dome(5.0, 1.0, 40);
    let shapes = all(&part);
    let good = asked(&part, &shapes);
    for bad in [
        Asked { ridge: 0.0, ..good },
        Asked { ridge: f64::NAN, ..good },
        Asked { radius: -1.0, ..good },
        Asked { tolerance: 0.0005, ..good },
        Asked { lowest: f64::NAN, ..good },
        Asked { zero: [f64::INFINITY, 0.0, 0.0], ..good },
    ] {
        assert_eq!(lay(&bad), Err(Refused::Number));
    }
    // A ridge or a ball far too fine for the part is told by how many places.
    for fine in [Asked { ridge: 1e-7, ..good }, Asked { radius: 1e-3, ridge: 1e-5, ..good }] {
        assert!(matches!(lay(&fine), Err(Refused::TooMany { places, most }) if places > most as f64), "{fine:?}");
    }
    // One far too large lies on what it can reach, or on nothing.
    for coarse in [Asked { radius: 400.0, ..good }, Asked { ridge: 30.0, ..good }, Asked { ridge: 1.0, radius: 90.0, ..good }] {
        let passes = lay(&coarse).unwrap();
        keeps_off("out of proportion", &coarse, &passes);
    }
    // No part, no shapes, no slopes, one sliver, and one of no size.
    let none = Passes::default();
    assert_eq!(lay(&asked(&[], &[])).unwrap(), none);
    assert_eq!(lay(&asked(&part, &[])).unwrap(), none);
    assert_eq!(lay(&asked(&part, &[90_000])).unwrap(), none);
    let flat = rebate();
    assert_eq!(lay(&asked(&flat, &all(&flat))).unwrap(), none);
    let sliver = [[[0.0, 0.0, 0.0], [9.0, 1.0, 2.0], [4.5, 0.500_000_1, 1.0]], [[1.0; 3]; 3]];
    keeps_off("a sliver", &asked(&sliver, &[0, 1]), &lay(&asked(&sliver, &[0, 1])).unwrap());
}

#[test]
fn a_ball_beside_a_wall_runs_along_it_and_does_not_leap() {
    // A slope that falls along a wall, the wall at a slant to the passes.
    for turn in [0.0, 7.0, 90.0] {
        let foot = [[0.0, 0.0], [20.0, 0.0], [20.0, 6.0], [0.0, 6.0]];
        let z = |p: [f64; 2]| 1.0 + p[0] / 5.0;
        let at = |p: [f64; 2]| [p[0], p[1], z(p)];
        let mut part = vec![[at(foot[0]), at(foot[1]), at(foot[2])], [at(foot[0]), at(foot[2]), at(foot[3])]];
        let up = |p: [f64; 2]| [p[0], p[1], 12.0];
        part.extend([[at(foot[3]), at(foot[2]), up(foot[2])], [at(foot[3]), up(foot[2]), up(foot[3])]]);
        part.extend([[up(foot[3]), up(foot[2]), up([20.0, 15.0])], [up(foot[3]), up([20.0, 15.0]), up([0.0, 15.0])]]);
        let part = Put(turn, [2.0, 1.0]).part(&part);
        let shapes = all(&part);
        let passes = holds("along a wall", &asked(&part, &shapes));
        let wall = [Put(turn, [2.0, 1.0]).at(0.0, 6.0), Put(turn, [2.0, 1.0]).at(20.0, 6.0)];
        let points: Vec<P3> = cut(&passes).into_iter().flatten().collect();
        assert!(points.iter().all(|p| p[2] < 5.5));
        let near = points.iter().map(|p| point_segment_distance([p[0], p[1]], wall[0], wall[1])).fold(f64::INFINITY, f64::min);
        // The last pass lies within half the way between two of the wall.
        assert!((1.0..1.2).contains(&near), "{near} from the wall");
    }
}
