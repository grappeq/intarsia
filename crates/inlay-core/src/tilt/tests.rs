//! Parts turned by any angle: how a placing says it, that every point lies
//! where it says, and that turning one keeps the point it is turned about.

use super::*;
use crate::against::{map_key, Grid};
use crate::features::{features_with, Found};
use crate::model::fixtures::{moved, plate_with_pocket};
use crate::parts::{part_key, sized};
use crate::project::tests::sample_with_model;
use crate::project::{project_from_file_json, project_to_file_json, FeatureKind, Project, PROJECT_FORMAT_VERSION};
use crate::turn::place::{placed_as_lying, triangles_as_lying};
use crate::turn::shapes::features_of_face;
use crate::turn::tests::flat::{flat_part, BOX, HOLE};
use crate::turn::tests::place::{lies_over, recessed};
use crate::turn::{Axis, Face, Lie, Turn};

mod leaning;

fn part_of(triangles: &[Triangle], up: Up, tilt: Option<[f64; 2]>, turn: f64) -> PlacedModel {
    let placed = PlacedModel { id: 1, fingerprint: "7".repeat(64), name: "bracket".into(), body: None, up, tilt, turn, at: [12.5, 9.25], lift: 3.0, size: [1.0; 3] };
    sized(triangles, &placed)
}

fn tilted(triangles: &[Triangle], x: f64, y: f64, turn: f64) -> PlacedModel {
    part_of(triangles, Up::PlusZ, Some([x, y]), turn)
}

/// A part with no two sides alike, away from its file's origin.
fn part() -> Vec<Triangle> {
    moved(&recessed(), [3.0, -7.0, 11.0])
}

fn far(a: P3, b: P3) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max)
}

/// The rotation the plan names for three angles, `Rz · Ry · Rx`, made step by
/// step from the sines and cosines, on a point.
fn turned_by([x, y, z]: P3, p: P3) -> P3 {
    let turn = |degrees: f64, a: f64, b: f64| {
        let (s, c) = degrees.to_radians().sin_cos();
        (c * a - s * b, s * a + c * b)
    };
    let (py, pz) = turn(x, p[1], p[2]);
    let (pz, px) = turn(y, pz, p[0]);
    let (px, py) = turn(z, px, py);
    [px, py, pz]
}

/// How a part placed so points a direction of its file.
fn points(placed: &PlacedModel, d: P3) -> P3 {
    let [x, y, z] = placed.stance().stand(d);
    turned_by([0.0, 0.0, placed.turn], [x, y, z])
}

const AXES: [P3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Numbers that look like chance and are the same each run.
struct Chance(u64);

impl Chance {
    fn next(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 33) as f64 / (1u64 << 31) as f64)
    }

    fn angles(&mut self) -> P3 {
        [self.next(-400.0, 400.0), self.next(-400.0, 400.0), self.next(-400.0, 400.0)]
    }
}

/// The part a set of angles is written as.
fn of_angles(triangles: &[Triangle], angles: P3) -> PlacedModel {
    let (up, tilt, turn) = written(angles);
    part_of(triangles, up, tilt, turn)
}

/// Any three angles are written as a placing that turns the part as they do,
/// that a project takes, and that says angles of the same turn. If this
/// fails, a part is cut lying another way than the angles say.
#[test]
fn a_placing_turns_the_part_as_its_angles_say() {
    let part = part();
    let mut chance = Chance(5);
    let mut cases: Vec<P3> = (0..400).map(|_| chance.angles()).collect();
    // A quarter turn about Y with any X, where X and Z are one turn.
    for x in [0.0, 30.0, -77.7, 180.0] {
        cases.extend([[x, 90.0, 12.0], [x, -90.0, 12.0], [x, 270.0, 200.0]]);
    }
    cases.extend([[30.0, 0.0, 0.0], [0.0, 30.0, 0.0], [90.0, 30.0, 5.0], [0.0, 179.0, 0.0], [45.0, 180.0, 0.0]]);
    for angles in cases {
        let placed = of_angles(&part, angles);
        placed.validate().unwrap_or_else(|e| panic!("{angles:?}: {e}"));
        let again = angles_of(&placed);
        for d in AXES {
            assert!(far(points(&placed, d), turned_by(angles, d)) < 1e-9, "{angles:?} written as {placed:?}");
            assert!(far(turned_by(again, d), turned_by(angles, d)) < 1e-9, "{angles:?} said as {again:?}");
        }
        assert!(again[0].abs() <= 180.0 && again[1].abs() <= 90.0 && again[2].abs() <= 180.0, "{again:?}");
        // What is said is written the same again.
        assert_eq!(written(again), (placed.up, placed.tilt, placed.turn), "{angles:?}");
    }
}

/// Every turn by quarters is a side up and a turn, exact, with no tilt; and a
/// side up with any turn is said by its angles and written as it was. If this
/// fails, a part turned by quarters has other keys and other files than today.
#[test]
fn a_side_squarely_up_is_written_as_it_always_was() {
    let part = part();
    let quarters = [-180.0, -90.0, 0.0, 90.0, 180.0, 270.0];
    for x in quarters {
        for y in quarters {
            for z in quarters {
                let (up, tilt, turn) = written([x, y, z]);
                assert_eq!(tilt, None, "{x} {y} {z}");
                assert!([-90.0, 0.0, 90.0, 180.0].contains(&turn), "{x} {y} {z}: {turn}");
                let placed = part_of(&part, up, None, turn);
                for d in AXES {
                    assert!(far(points(&placed, d), turned_by([x, y, z], d)) < 1e-12, "{x} {y} {z}: {up:?} {turn}");
                }
            }
        }
    }
    for up in Up::ALL {
        for turn in [0.0, 90.0, 180.0, -90.0, 37.0, -123.4, 0.1, 33.333333] {
            let placed = part_of(&part, up, None, turn);
            assert_eq!(written(angles_of(&placed)), (up, None, turn), "{up:?} {turn}");
        }
    }
    // Typed about Z on a part stood on its side: the sum of the two, no dust.
    assert_eq!(written([-30.2, 90.0, 37.1]), (Up::MinusX, None, 67.3));
    // A hair off squarely up is squarely up; more is a tilt.
    assert_eq!(written([90.0 + 1e-7, -1e-7, 20.0]), (Up::PlusY, None, 20.0));
    assert_eq!(written([90.0001, 0.0, 20.0]), (Up::PlusZ, Some([90.0001, 0.0]), 20.0));
}

/// A tilt a project does not take is refused in words, one with another side
/// up or that a side squarely up says among them.
#[test]
fn a_tilt_written_another_way_is_refused() {
    let part = part();
    let refused = |tilt: [f64; 2], up: Up| PlacedModel { tilt: Some(tilt), up, ..tilted(&part, 30.0, 20.0, 0.0) }.validate();
    assert_eq!(refused([30.0, 20.0], Up::PlusZ), Ok(()));
    assert_eq!(refused([0.0, 0.001], Up::PlusZ), Ok(()));
    for tilt in [[f64::NAN, 1.0], [1.0, f64::INFINITY], [400.0, 1.0]] {
        assert_eq!(refused(tilt, Up::PlusZ).unwrap_err(), "part \"bracket\": its tilt must be from -360 to 360 degrees each way");
    }
    // The same turn has one way of being written: Y within a quarter turn.
    for tilt in [[0.0, 135.0], [30.0, -90.001], [10.0, 200.0], [-5.0, 359.0]] {
        assert_eq!(
            refused(tilt, Up::PlusZ).unwrap_err(),
            "part \"bracket\": its tilt about Y must be from -90 to 90 degrees: past that, the same turn is written with other angles"
        );
        let [x, y] = tilt;
        assert_eq!(of_angles(&part, [x, y, 0.0]).validate(), Ok(()));
    }
    for up in Up::ALL.into_iter().filter(|up| *up != Up::PlusZ) {
        assert!(refused([30.0, 20.0], up).unwrap_err().contains("is kept with +z up"));
    }
    for tilt in [[0.0, 0.0], [90.0, 0.0], [-180.0, 0.0], [30.0, 90.0], [30.0, -90.0], [1e-7, 0.0], [90.0, 1e-7], [360.0, 0.0]] {
        assert!(refused(tilt, Up::PlusZ).unwrap_err().contains("one of its sides squarely up"), "{tilt:?}");
    }
}

fn sample_with_tilt() -> Project {
    let mut p = sample_with_model();
    let placed = &mut p.design.as_mut().unwrap().models[0];
    (placed.up, placed.tilt, placed.turn) = (Up::PlusZ, Some([30.0, -12.5]), 45.0);
    p
}

/// Version 26 holds a tilted part. A version 25 file becomes the same but for
/// the version, and says nothing of a tilt. The one test of this version's
/// fixtures: to renumber it, rename the fixtures and the numbers here.
/// It is written back as it was but for the version of now.
#[test]
fn version_26_fixtures_load_and_are_what_version_25_becomes() {
    macro_rules! both {
        ($($name:literal)*) => {
            [$((
                include_str!(concat!("../../tests/fixtures/project-v26", $name, ".json")),
                include_str!(concat!("../../tests/fixtures/project-v25", $name, ".json")),
            )),*]
        };
    }
    let now = |v26: &str| v26.replace("\"formatVersion\": 26", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
    for (v26, v25) in both!("" "-axis" "-bottom-shapes" "-depths" "-hole-tabs" "-levels" "-locate" "-model" "-model-shapes" "-partial-edges" "-plain-edges" "-quarter-turns" "-tabs" "-threads" "-to-model" "-turns" "-typed-ends" "-widths") {
        assert_eq!(v25.replace("\"formatVersion\": 25", "\"formatVersion\": 26"), v26);
        let project = project_from_file_json(v26).unwrap();
        assert_eq!(project_from_file_json(v25).unwrap(), project);
        assert_eq!(project_to_file_json(&project).trim(), now(v26).trim());
        assert!(!v26.contains("\"tilt\""));
    }
    let v26 = include_str!("../../tests/fixtures/project-v26-tilt.json");
    let project = project_from_file_json(v26).unwrap();
    assert_eq!(project, sample_with_tilt());
    assert_eq!(project_to_file_json(&project).trim(), now(v26).trim());
    // A tilt that is none squarely up is refused on reading.
    let square = v26.replace("30.0,\n            -12.5", "90.0,\n            0.0");
    assert_ne!(square, v26);
    assert!(project_from_file_json(&square).unwrap_err().to_string().contains("squarely up"));
}

/// The keys of a part with a side squarely up are the ones they were, to the
/// byte, and no two tilts share one. If this fails, a part tilted is cut or
/// checked by what was kept of it lying another way.
#[test]
fn keys_are_as_they_were_without_a_tilt_and_tell_every_two_tilts_apart() {
    let grid = Grid { start: [0.0; 2], cell: 0.05, nx: 100, ny: 80 };
    let part = part();
    let print = "7".repeat(64);
    let plain = part_of(&part, Up::MinusY, None, 37.5);
    assert_eq!(part_key(&plain), format!("{print}|all|-y|37.5|12.5|9.25|3.0"));
    assert_eq!(map_key(&plain, grid, 18.0), format!("{print}|all|-y|37.5|12.5|9.25|3.0|0.05|100|80|18.0"));
    let placings = [
        part_of(&part, Up::PlusZ, None, 10.0),
        tilted(&part, 30.0, 20.0, 10.0),
        tilted(&part, 20.0, 30.0, 10.0),
        tilted(&part, -30.0, 20.0, 10.0),
        tilted(&part, 30.0, -20.0, 10.0),
        tilted(&part, 30.0 + 1e-12, 20.0, 10.0),
        tilted(&part, 30.0, 0.0, 10.0),
        tilted(&part, 0.0, 30.0, 10.0),
    ];
    let lie = Lie::FIRST.turned(Turn::by(Axis::X, 90));
    let keys = |of: &dyn Fn(&PlacedModel) -> String| {
        let mut keys: Vec<String> = placings.iter().map(of).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), placings.len(), "{keys:?}");
    };
    keys(&part_key);
    keys(&|p| map_key(p, grid, 18.0));
    keys(&|p| crate::between::edge_maps::edge_key(p, grid, [100.0, 80.0, 18.0], lie));
    // -0 is 0.
    assert_eq!(part_key(&tilted(&part, 30.0, -0.0, 10.0)), part_key(&placings[6]));
}

/// A map kept of a part is not given for the part at another tilt.
#[test]
fn a_map_of_another_tilt_is_not_taken() {
    let part = part();
    let grid = Grid { start: [0.0; 2], cell: 0.5, nx: 200, ny: 160 };
    let mut maps = crate::against::Maps::default();
    let (here, there) = (tilted(&part, 30.0, 20.0, 10.0), tilted(&part, 30.0, 21.0, 10.0));
    maps.keep(crate::against::ModelMap::new(&part, &here, grid, 60.0).unwrap()).unwrap();
    assert!(maps.find(&here, grid, 60.0).is_some());
    assert!(maps.find(&there, grid, 60.0).is_none());
    assert!(maps.find(&PlacedModel { tilt: None, ..here.clone() }, grid, 60.0).is_none());
}

/// Every point of a tilted part lies at `R · p`, moved, its box as large and
/// where the placing says; and comes back to where its file has it. The box of
/// the file's corners does not do. If this fails, shapes change their keys as
/// their part is moved, and steps lose them.
#[test]
fn every_point_of_a_tilted_part_goes_there_and_back() {
    let part = part();
    let mut chance = Chance(11);
    for _ in 0..200 {
        let angles = chance.angles();
        let placed = PlacedModel { at: [chance.next(-50.0, 50.0), chance.next(-50.0, 50.0)], lift: chance.next(0.0, 20.0), ..of_angles(&part, angles) };
        let laid = placed.place(&part);
        let (low, _) = extent(&laid).unwrap();
        assert!((low[2] - placed.lift).abs() < 1e-9);
        let [x0, y0, x1, y1] = placed.bounds();
        let own = placed.own_box(&part).unwrap();
        let (o, o_laid) = (turned_by(angles, part[0][0]), laid[0][0]);
        for (from, to) in part.iter().flatten().zip(laid.iter().flatten()) {
            let turned = turned_by(angles, *from);
            assert!((0..3).all(|k| ((turned[k] - o[k]) - (to[k] - o_laid[k])).abs() < 1e-9), "{angles:?}");
            assert!(to[0] > x0 - 1e-9 && to[0] < x1 + 1e-9 && to[1] > y0 - 1e-9 && to[1] < y1 + 1e-9, "{angles:?}");
            assert!(far(placed.unplace(*to, own), *from) < 1e-9, "{angles:?}");
        }
    }
    // Of a plain part the box in the file is no larger; of a tilted one it is.
    let placed = tilted(&flat_part(30.0).0, 30.0, 0.0, 0.0);
    assert!((0..3).all(|k| (placed.size[k] - BOX[k]).abs() < 1e-9), "{:?}", placed.size);
}

/// A tilted part whose file has changed: what the change left lies where it
/// lay.
#[test]
fn a_tilted_part_refitted_keeps_what_did_not_change_where_it_lay() {
    let before = part();
    let mut after = before.clone();
    after.extend(moved(&plate_with_pocket(), [-20.0, -12.0, 5.0]));
    let placed = tilted(&before, 25.0, -40.0, 70.0);
    let now = placed.refitted(&before, &after).unwrap();
    assert_eq!((now.tilt, now.turn, now.lift), (placed.tilt, placed.turn, placed.lift));
    let (was, is) = (placed.place(&before), now.place(&after));
    // The lift is kept, not the height: a part that grew at its bottom still
    // stands on it.
    for (a, b) in was.iter().flatten().zip(is.iter().flatten()) {
        assert!((a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    }
    let same = sized(&after, &now);
    assert!((0..3).all(|k| (now.size[k] - same.size[k]).abs() < 1e-9));
}

/// Where the point `about` of the part `was` lies once it is `now`.
fn went(triangles: &[Triangle], was: &PlacedModel, now: &PlacedModel, about: P3) -> P3 {
    let from = was.unplace(about, was.own_box(triangles).unwrap());
    Placing::of(now, triangles).unwrap().point(from)
}

/// Turned about a point, inside the part or not, that point of the part stays
/// where it was, X and Y always and Z unless the part stands on the bottom or
/// would reach below it. If this fails, a part leaves the place it was turned
/// about, and is cut out of the stock's edge.
#[test]
fn the_point_a_part_is_turned_about_stays() {
    let part = part();
    let mut chance = Chance(23);
    let (mut sank, mut kept) = (0, 0);
    for _ in 0..300 {
        let was = PlacedModel { lift: chance.next(0.0, 40.0), ..of_angles(&part, chance.angles()) };
        let about = [chance.next(-10.0, 70.0), chance.next(-10.0, 70.0), chance.next(0.0, 40.0)];
        let angles = chance.angles();
        for stands in [false, true] {
            let Turned { placed: now, about: said } = turned_about(&part, &was, angles, about, stands).unwrap();
            assert_eq!((now.id, &now.name, now.body, &now.fingerprint), (was.id, &was.name, was.body, &was.fingerprint));
            for d in AXES {
                assert!(far(points(&now, d), turned_by(angles, d)) < 1e-9, "{angles:?}");
            }
            let to = went(&part, &was, &now, about);
            assert!(far(to, said) < 2e-9 && said[..2] == about[..2], "{to:?} said as {said:?}");
            assert!((to[0] - about[0]).abs() < 2e-9 && (to[1] - about[1]).abs() < 2e-9, "{about:?} went to {to:?}");
            let same = sized(&part, &now);
            assert!((0..3).all(|k| (now.size[k] - same.size[k]).abs() < 1e-9));
            if stands {
                assert_eq!(now.lift, 0.0);
            } else if now.lift == 0.0 {
                // It would have reached below.
                assert!(to[2] > about[2] - 2e-9);
                sank += 1;
            } else {
                assert!((to[2] - about[2]).abs() < 2e-9);
                kept += 1;
            }
        }
    }
    assert!(sank > 10 && kept > 10, "{sank} {kept}");
}

/// Turned there and back about one point, a part is the very part it was. If
/// this fails, a part walks across the stock a little with every turn, and
/// everything kept of it is made again.
#[test]
fn a_part_turned_there_and_back_is_as_it_was() {
    let part = part();
    let mut chance = Chance(31);
    let begin = [
        part_of(&part, Up::PlusZ, None, 0.0),
        part_of(&part, Up::MinusX, None, 37.0),
        tilted(&part, 30.0, 20.0, 10.0),
        tilted(&part, -149.9, 12.345678, -33.3),
    ];
    for was in begin {
        // Lifted enough not to be put down on the bottom on the way.
        for (was, stands) in [(PlacedModel { lift: 80.0, ..was.clone() }, false), (PlacedModel { lift: 0.0, ..was.clone() }, true)] {
            for _ in 0..40 {
                let about = [chance.next(0.0, 60.0), chance.next(0.0, 60.0), chance.next(80.0, 100.0)];
                let there = turned_about(&part, &was, chance.angles(), about, stands).unwrap();
                let on = turned_about(&part, &there.placed, chance.angles(), there.about, stands).unwrap();
                let back = turned_about(&part, &on.placed, angles_of(&was), on.about, stands).unwrap();
                assert_eq!(back.placed, was, "about {about:?} by way of {there:?}");
                assert!(far(back.about, about) < 1e-9);
            }
        }
    }
}

/// A quarter turn about the middle of a part is what the page made of it
/// before there was a tilt: a side up, a turn, the box round its middle, in
/// whole numbers.
#[test]
fn a_quarter_turn_has_no_dust() {
    let part = plate_with_pocket();
    let was = PlacedModel { at: [10.0, 20.0], lift: 0.0, ..part_of(&part, Up::PlusZ, None, 0.0) };
    let middle = [30.0, 35.0, 5.0];
    for (angles, up, turn, at, size) in [
        ([0.0, 0.0, 90.0], Up::PlusZ, 90.0, [15.0, 15.0], [40.0, 30.0, 10.0]),
        ([90.0, 0.0, 0.0], Up::PlusY, 0.0, [10.0, 30.0], [40.0, 10.0, 30.0]),
        ([-90.0, 0.0, 0.0], Up::MinusY, 0.0, [10.0, 30.0], [40.0, 10.0, 30.0]),
        ([0.0, 90.0, 0.0], Up::MinusX, 0.0, [25.0, 20.0], [10.0, 30.0, 40.0]),
        ([0.0, -90.0, 90.0], Up::PlusX, 90.0, [15.0, 30.0], [10.0, 30.0, 40.0]),
        ([180.0, 0.0, 0.0], Up::MinusZ, 0.0, [10.0, 20.0], [40.0, 30.0, 10.0]),
        ([0.0, 180.0, 0.0], Up::MinusZ, 180.0, [10.0, 20.0], [40.0, 30.0, 10.0]),
    ] {
        let now = turned_about(&part, &was, angles, middle, true).unwrap().placed;
        assert_eq!(now, PlacedModel { up, turn, at, size, ..was.clone() }, "{angles:?}");
    }
}

#[test]
fn what_cannot_be_turned_is_said() {
    let part = part();
    let was = tilted(&part, 30.0, 20.0, 10.0);
    let turn = |angles: P3, about: P3| turned_about(&part, &was, angles, about, true).map(|_| ());
    assert!(turn([f64::NAN, 0.0, 0.0], [0.0; 3]).unwrap_err().contains("must be numbers"));
    assert!(turn([0.0; 3], [0.0, f64::INFINITY, 0.0]).unwrap_err().contains("must be numbers"));
    assert_eq!(turned_about(&[], &was, [0.0; 3], [0.0; 3], true).unwrap_err(), "part \"bracket\" has no triangles");
    // A point further off than a place may be, though the part may stay where it is.
    let far_off = "part \"bracket\": the point it is turned about must be within 100000 mm of the stock's corner";
    for about in [[1e300, 0.0, 0.0], [0.0, -100_001.0, 0.0], [0.0, 0.0, 1e300], [1e6, 0.0, 0.0]] {
        for angles in [[30.0, 0.0, 0.0], [30.0, 20.0, 10.0]] {
            assert_eq!(turn(angles, about).unwrap_err(), far_off, "{about:?}");
        }
    }
    assert!(turn([30.0, 20.0, 10.0], [100_000.0, 0.0, 0.0]).is_ok());
    // A place the project does not take.
    assert!(turn([0.0, 0.0, 180.0], [99_990.0, 0.0, 0.0]).unwrap_err().contains("its place must be within"));
}

fn levels(found: &[Found]) -> Vec<f64> {
    let mut out: Vec<f64> = found.iter().flat_map(|f| &f.feature.areas).map(|a| a.floor).collect();
    out.sort_by(f64::total_cmp);
    out
}

/// A block tilted has no flat area, and its hole, no longer upright, is no
/// hole; a block with a slope tilted so that the slope is level has that slope
/// as its flat area, and the hole square to it as a hole. If this fails, a
/// pocket is cut level into a slope, or a hole is drilled askew.
#[test]
fn a_tilt_takes_flats_and_holes_away_and_brings_a_slope_level() {
    let hole = |found: &[Found]| found.iter().filter(|f| f.feature.hole.is_some()).count();
    let square = flat_part(0.0);
    let of = |part: &(Vec<Triangle>, Vec<crate::holes::PartFace>), placed: &PlacedModel| features_with(&part.0, Some(&part.1), placed).unwrap().shapes;
    let flat = of(&square, &part_of(&square.0, Up::PlusZ, None, 23.0));
    assert_eq!((hole(&flat), levels(&flat).len()), (1, 2), "{flat:#?}");
    for tilt in [[5.0, 0.0], [30.0, 0.0], [0.0, -20.0], [40.0, 25.0]] {
        let found = of(&square, &tilted(&square.0, tilt[0], tilt[1], 23.0));
        assert_eq!((hole(&found), levels(&found).len()), (0, 0), "{tilt:?}: {found:#?}");
        assert!(found.iter().all(|f| f.feature.kind != FeatureKind::Area && f.feature.kind != FeatureKind::Hole), "{tilt:?}");
        assert!(found.iter().any(|f| f.feature.kind == FeatureKind::Outline));
    }
    // The same solid drawn with its flat at 30 degrees, tilted back by them.
    for degrees in [30.0, 26.56505117707799, 7.3] {
        let sloped = flat_part(degrees);
        assert_eq!(hole(&of(&sloped, &part_of(&sloped.0, Up::PlusZ, None, 0.0))), 0);
        let placed = tilted(&sloped.0, degrees, 0.0, 23.0);
        let found = of(&sloped, &placed);
        assert_eq!(hole(&found), 1, "{degrees}: {found:#?}");
        let top = levels(&found);
        assert!(top.len() == 2 && (top[1] - (placed.lift + BOX[2])).abs() < 1e-6, "{degrees}: {top:?}");
        let bottom = found.iter().find(|f| f.feature.hole.is_some()).unwrap();
        assert!((bottom.feature.floor - (placed.lift + BOX[2] - HOLE[3])).abs() < 1e-6);
    }
}

/// A pocket with three islands in it, all of one height: its level is split
/// into them and what lies between. The top is at 10, the islands' at 6, one
/// behind the other across Y.
fn islands() -> Vec<Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{band, cap, cap_down};
    let (xs, ys) = ([0.0, 2.0, 5.0, 8.0, 10.0], [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0]);
    let whole = rect(0.0, 0.0, 10.0, 18.0);
    let mut out = band(&whole, 10.0, &whole, 0.0);
    out.extend(cap_down(&whole, 0.0));
    for (i, x) in xs.windows(2).enumerate() {
        for (j, y) in ys.windows(2).enumerate() {
            let height = match (i, j) {
                (0 | 3, _) | (_, 0 | 8) => 10.0,
                (1, 2 | 4 | 6) => 6.0,
                _ => 3.0,
            };
            out.extend(cap(&rect(x[0], y[0], x[1], y[1]), height));
        }
    }
    out
}

/// The shapes of a tilted part, and the pieces of its levels, have the keys
/// they have wherever it is moved, lifted or turned about Z, and no two of one
/// part are alike, tilted by nearly a quarter as well, where two pieces beside
/// each other are at one place seen along the file's Z. If this fails, a step
/// that holds one piece cuts another.
#[test]
fn the_keys_of_a_tilted_parts_shapes_stay_as_it_is_moved_and_turned() {
    // Drawn sloped, so that the tilt brings the levels back.
    let sloped = |part: &[Triangle], x: f64, y: f64| -> Vec<Triangle> { part.iter().map(|t| t.map(|p| turned_by([-x, 0.0, 0.0], turned_by([0.0, -y, 0.0], p)))).collect() };
    for (part, x, y, pieces) in [(flat_part(0.0).0, 24.0, 0.0, 0), (islands(), 24.0, -13.0, 4), (islands(), 89.99, 0.0, 4), (islands(), 0.0, 89.99, 4)] {
        let part = sloped(&part, x, y);
        let keys = |turn: f64, at: [f64; 2], lift: f64| {
            let placed = PlacedModel { at, lift, ..tilted(&part, x, y, turn) };
            let found = features_with(&part, None, &placed).unwrap().shapes;
            assert!(!levels(&found).is_empty(), "{placed:?}");
            let mut keys: Vec<String> = found.iter().flat_map(|f| std::iter::once(&f.feature.key).chain(f.feature.areas.iter().map(|a| &a.key))).cloned().collect();
            assert_eq!(keys.iter().filter(|k| k.contains(crate::pieces::PIECE)).count(), pieces, "{keys:?}");
            // Told apart by where they are, none by the order they were found in.
            assert!(keys.iter().all(|k| !k.contains('#')), "{keys:?}");
            keys.sort();
            let all = keys.len();
            keys.dedup();
            assert_eq!(keys.len(), all, "{keys:?}");
            keys
        };
        let first = keys(0.0, [0.0, 0.0], 0.0);
        for (turn, at, lift) in [(0.0, [31.0, 7.7], 2.0), (90.0, [3.0, 4.0], 0.0), (37.0, [12.5, 30.0], 1.25), (-123.0, [1.0, 2.0], 9.0)] {
            assert_eq!(keys(turn, at, lift), first, "{turn}");
        }
    }
}

/// Turned over with its material, or spun, a tilted part is another tilt that
/// puts every point where the material takes it; its shapes seen from
/// underneath are those of that placing. Stood on an edge it is refused in
/// words. If this fails, the side after a turn is cut where the part is not.
#[test]
fn a_tilted_part_turned_over_with_the_material_lies_where_it_takes_it() {
    let part = part();
    let size = [110.0, 100.0, 90.0];
    for [x, y, turn] in [[30.0, 20.0, 10.0], [-149.9, 60.0, 200.0], [0.0, 5.0, 0.0], [90.0, 45.0, -33.3]] {
        let placed = tilted(&part, x, y, turn);
        let first = placed.place(&part);
        let spun = [90, 180, 270].map(|angle| ("spun", Lie::FIRST.turned(Turn::by(Axis::Z, angle))));
        for (name, lie) in lies_over().into_iter().chain(spun) {
            let lying = placed_as_lying(&placed, lie, size).unwrap();
            lying.validate().unwrap();
            let there = triangles_as_lying(&first, lie, size).unwrap();
            for (a, b) in lying.place(&part).iter().flatten().zip(there.iter().flatten()) {
                assert!(far(*a, *b) < 1e-9, "{name} {placed:?}");
            }
        }
        // Over and over again is the placing itself.
        let (_, over) = lies_over()[0];
        let back = placed_as_lying(&placed_as_lying(&placed, over, size).unwrap(), over, size).unwrap();
        assert_eq!(back.tilt, placed.tilt);
        for about in [Axis::X, Axis::Y] {
            assert_eq!(placed_as_lying(&placed, Lie::FIRST.turned(Turn::by(about, 90)), size), None);
        }
        for face in [Face::Front, Face::Back, Face::Left, Face::Right] {
            let said = features_of_face(&part, None, &placed, size, face).unwrap_err();
            assert!(said.starts_with("\"bracket\" is tilted in its place: seen from an edge it is not built yet"), "{said}");
        }
    }
    // Its slope looks down: with the hole in it, it is found level from
    // underneath, and from above the side that is parallel to it alone.
    let sloped = flat_part(24.0).0;
    let down = tilted(&sloped, -156.0, 0.0, 15.0);
    let above = levels(&features_of_face(&sloped, None, &down, size, Face::Top).unwrap().shapes);
    assert!(above.len() == 1 && (above[0] - (down.lift + BOX[2])).abs() < 1e-6, "{above:?}");
    let under = features_of_face(&sloped, None, &down, size, Face::Bottom).unwrap().shapes;
    let under = levels(&under);
    assert!(under.len() == 2 && (under[0] - (size[2] - down.lift - HOLE[3])).abs() < 1e-6 && (under[1] - (size[2] - down.lift)).abs() < 1e-6, "{under:?}");
}
