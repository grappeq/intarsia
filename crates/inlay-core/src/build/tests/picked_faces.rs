//! A lathe profile on picked faces: in the file, what refuses it, and that no step beside it
//! takes from it what one all round leaves. Its moves are `picked_faces_along`'s.

use std::ops::Range;

use super::driven::{hole_of, holed_at, of_necks};
use super::driven_stems::{into, into_far, stems, THICK};
use super::lathe_roughed::{mill_of, whole};
use super::turning_tasks::{lathe, part_off, to, Far, Scene, NOTHING};
use super::*;
use crate::axis::BarShape;
use crate::build::{build_listed, driven, turning_key};
use crate::lathe::faces::tests::shapes::{slotted, tapered_hexagon};
use crate::lathe::faces::{Faces, Moves, Picked};
use crate::lathe::tests::shapes::turned;
use crate::model::{fixtures::moved, Model, Triangle};
use crate::parts::placed;
use crate::project::{project_from_file_json, project_to_file_json, PlacedModel, Up};
use crate::timeline::{export_given, Cache};
use crate::turn::unreached::unreached;

/// How far from the origin of its file the hexagon is drawn, and so how far to place it back.
const DRAWN: [f64; 3] = [120.0, -45.5, 8.25];
const BACK: [f64; 2] = [45.5, -8.25];

/// The run of `file`'s triangles as the page picks it.
pub(super) fn pick(file: &[Triangle], run: Range<usize>) -> Picked {
    let (mut area, mut middle) = (0.0, [0.0; 3]);
    for [a, b, c] in &file[run.clone()] {
        let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        let own = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].iter().map(|v| v * v).sum::<f64>().sqrt() / 2.0;
        area += own;
        (0..3).for_each(|k| middle[k] += own * (a[k] + b[k] + c[k]) / 3.0);
    }
    Picked { first: run.start as u32, count: run.len() as u32, area, middle: middle.map(|v| v / area) }
}

/// A hexagon in a round bar of 14, its low end at 30, drawn far from its file's origin, with
/// the step "x" on the faces `picked`.
pub(super) fn hexagon_with(picked: &[[usize; 2]], change: impl Fn(&mut Lathe)) -> Scene {
    let part = tapered_hexagon();
    let file = moved(&part.triangles, DRAWN);
    let picked = picked.iter().map(|[band, side]| pick(&file, part.faces[*band][*side].clone())).collect();
    let faces = Faces { moves: Moves::Along, picked };
    let step = lathe("x", |task| {
        task.faces = Some(faces.clone());
        change(task);
    });
    Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 14.0]).with(&file, 30.0, BACK).steps(vec![step])
}

pub(super) fn faces_of(scene: &mut Scene) -> &mut Faces {
    match &mut scene.p.steps[0].task {
        Task::Lathe(lathe) => lathe.faces.as_mut().unwrap(),
        _ => unreachable!(),
    }
}

/// The sample is written once, by the version that brought the faces, and never again.
#[test]
fn a_file_with_picked_faces_goes_round() {
    let v33 = include_str!("../../../tests/fixtures/project-v33-faces.json");
    let project = project_from_file_json(v33).unwrap();
    let of = |at: usize| match &project.steps[at].task {
        Task::Lathe(lathe) => lathe.faces.clone(),
        _ => None,
    };
    let picked = vec![Picked { first: 12, count: 8, area: 3.21, middle: [1.5, -2.25, 40.0] }, Picked { first: 40, count: 2, area: 10.0, middle: [0.0, 0.0, 0.5] }];
    assert_eq!(of(0), Some(Faces { moves: Moves::Round, picked }));
    assert_eq!(of(1), Some(Faces { moves: Moves::Along, picked: Vec::new() }));
    assert_eq!(of(2), None);
    let written = project_to_file_json(&project);
    assert_eq!(project_from_file_json(&written).unwrap(), project);
    let (mut file, now): (serde_json::Value, serde_json::Value) = (serde_json::from_str(v33).unwrap(), serde_json::from_str(&written).unwrap());
    // But for the neck, which went with version 35.
    file["project"]["steps"].as_array_mut().unwrap().iter_mut().for_each(|step| assert!(step["task"].as_object_mut().unwrap().remove("neck").is_some()));
    assert_eq!(file["project"], now["project"]);
    assert_eq!(file["project"]["steps"][0]["task"]["faces"]["moves"], "round");
    assert!(file["project"]["steps"][2]["task"].get("faces").is_none());
}

/// A file of version 32 reads as it was, and one of today is told from it by its number alone.
#[test]
fn a_file_of_version_32_turns_all_round() {
    let mut scene = hexagon_with(&[[1, 0]], |_| ());
    scene.p.steps = vec![lathe("x", |_| ())];
    let now = project_to_file_json(&scene.p);
    let before = now.replace("\"formatVersion\": 35", "\"formatVersion\": 32");
    assert_ne!(before, now);
    let read = project_from_file_json(&before).unwrap();
    assert_eq!(read, project_from_file_json(&now).unwrap());
    assert_eq!(read.steps[0].task, scene.p.steps[0].task);
    assert_eq!(project_to_file_json(&read), project_to_file_json(&project_from_file_json(&now).unwrap()));
}

#[test]
fn what_is_left_out_is_the_default_and_a_wrong_number_is_refused() {
    let read = |json: &str| serde_json::from_str::<Task>(json).unwrap();
    assert_eq!(read(r#"{"type":"lathe","model":4,"faces":{}}"#).picked_faces(), Some(&Faces { moves: Moves::Along, picked: Vec::new() }));
    for (area, middle) in [(-1.0, [0.0; 3]), (f64::NAN, [0.0; 3]), (1.0, [0.0, f64::INFINITY, 0.0])] {
        let mut scene = hexagon_with(&[[1, 0]], |_| ());
        faces_of(&mut scene).picked = vec![Picked { first: 0, count: 1, area, middle }];
        assert!(scene.p.validate().unwrap_err().contains("a picked face's area must be 0 mm² or more"));
    }
}

/// Flats, corners and the taper: nothing refuses them, along the bar or round it.
/// The stretch is of no account.
#[test]
fn faces_that_can_be_cut_give_a_file() {
    for picked in [&[[1, 0]][..], &[[1, 0], [1, 1], [1, 2]], &[[0, 1], [0, 2], [1, 7]]] {
        let plain = hexagon_with(picked, |_| ());
        assert_eq!(plain.why("x"), NOTHING);
        let stretched = hexagon_with(picked, |task| (task.from, task.to) = (Some(40.0), Some(900.0)));
        assert_eq!(whole(&stretched, "x").gcode, whole(&plain, "x").gcode);
        let mut round = hexagon_with(picked, |_| ());
        faces_of(&mut round).moves = Moves::Round;
        assert_eq!(round.why("x"), NOTHING);
    }
    // Begun at any angle, and with the drawing mirrored, which is of its own shapes alone.
    let mut scene = hexagon_with(&[[1, 3]], |_| ());
    scene.p.design.as_mut().unwrap().mirror = true;
    scene.p.steps.insert(0, to("t", 37.5));
    assert_eq!(scene.why("x"), NOTHING);
}

#[test]
fn no_face_and_one_that_is_not_as_it_was_read_are_refused() {
    assert_eq!(hexagon_with(&[], |_| ()).why("x"), ["No face is picked: pick the faces this step is to cut."]);
    let changed: [fn(&mut Picked); 7] = [
        |face| face.first += 2,
        |face| face.count += 1,
        |face| face.count = 0,
        |face| (face.first, face.count) = (u32::MAX, u32::MAX),
        |face| face.first = 100_000,
        |face| face.area *= 1.01,
        |face| face.middle[1] += 0.05,
    ];
    for change in changed {
        let mut scene = hexagon_with(&[[1, 0], [1, 4]], |_| ());
        change(&mut faces_of(&mut scene).picked[1]);
        assert_eq!(scene.why("x"), ["A picked face of \"part1.step\" is not as it was read when it was picked: pick the faces again."]);
    }
    // As a file rounds them.
    let mut scene = hexagon_with(&[[1, 0], [1, 4]], |_| ());
    for face in &mut faces_of(&mut scene).picked {
        face.area = (face.area * 100.0).round() / 100.0;
        face.middle = face.middle.map(|v| (v * 100.0).round() / 100.0);
    }
    assert_eq!(scene.why("x"), NOTHING);
}

#[test]
fn a_face_that_looks_along_the_bar_is_refused() {
    let part = tapered_hexagon();
    let mut scene = hexagon_with(&[[1, 0]], |_| ());
    let ends = part.ends.iter().map(|end| pick(&moved(&part.triangles, DRAWN), end.clone()));
    faces_of(&mut scene).picked.extend(ends);
    assert_eq!(scene.why("x"), ["A picked face looks along the bar, 0 mm and 30 mm from the part's low end: no mill comes down on it with the bar turned. Leave it out."]);
}

/// A slot 4 wide and 3 deep: a mill of 3.175 cuts its floor, one of 8 stands on its sides, and
/// the two together cut it.
#[test]
fn a_slot_narrower_than_the_mill_is_refused() {
    let part = slotted().turned(101.3);
    let faces = Faces { moves: Moves::Along, picked: vec![pick(&part.triangles, part.faces[0][2].clone())] };
    let why = |mills: &[&str]| {
        let step = lathe("x", |task| {
            task.faces = Some(faces.clone());
            task.clearing_tool_ids = mills.iter().map(|id| id.to_string()).collect();
        });
        let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 14.0]).with(&part.triangles, 30.0, [0.0; 2]);
        scene.p.tools.push(mill_of("wide", 8.0));
        scene.steps(vec![step]).why("x")
    };
    assert_eq!(why(&["t-endmill"]), NOTHING);
    assert_eq!(why(&["wide", "t-endmill"]), NOTHING);
    let refused = why(&["wide"]);
    assert!(refused.len() == 1 && refused[0].contains(" cannot come down to all of a picked face: ") && refused[0].contains(": 3 mm of material would stay on it "), "{refused:?}");
}

/// The floor of a slot, nearer the jaws by and by: too near for the mill's edge, then for its
/// corners, which the mill comes to with its middle over the slot's end, then clear of them.
#[test]
fn a_face_too_near_what_holds_the_bar_is_refused() {
    let part = slotted();
    let faces = Faces { moves: Moves::Along, picked: vec![pick(&part.triangles, part.faces[0][2].clone())] };
    let why = |low: f64| Scene::bar_of(BarShape::Round, Far::Free, [100.0, 14.0]).with(&part.triangles, low, [0.0; 2]).steps(vec![lathe("x", |task| task.faces = Some(faces.clone()))]).why("x").join(" ");
    let first = why(0.0);
    let short: f64 = first.strip_prefix("A picked face is ").unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!(first.contains("mm too near the chuck's jaws"), "{first}");
    let corners = why(short + 0.01);
    assert!(corners.starts_with("A picked face is too near what holds the bar, 0 mm from the part's low end"), "{corners}");
    // 3.175 wide, its middle comes to the face's end.
    assert_eq!(why(short + 1.6), "");
}

/// What refuses every step that turns the bar, and every one of a part, refuses this one.
#[test]
fn the_other_refusals_hold() {
    let base = || hexagon_with(&[[1, 0]], |_| ());
    assert!(hexagon_with(&[[1, 0]], |task| task.clearing_tool_ids.clear()).why("x")[0].contains("mill"));
    let mut parted = base();
    parted.p.steps.insert(0, part_off("off", |_| ()));
    assert!(parted.why("x")[0].contains("is parted off by \"off\" above"));
    let mut bed = base();
    bed.p.base.held = Default::default();
    assert_eq!(bed.why("x"), [crate::build::NEEDS_THE_AXIS]);
    // Another part beside it in the bar, and the part out of the bar.
    let mut two = base().with(&turned(&[[0.0, 5.0], [10.0, 5.0]], 24), 61.0, [0.0; 2]);
    assert!(two.why("x")[0].contains("\"part2.step\" is in the way"), "{:?}", two.why("x"));
    two.p.design.as_mut().unwrap().models[1].at[0] = 63.0;
    assert_eq!(two.why("x"), NOTHING);
    let mut out = base();
    let part = tapered_hexagon();
    let file = moved(&part.triangles, DRAWN);
    out = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 14.0]).with(&file, 30.0, [BACK[0] + 4.0, BACK[1]]).steps(out.p.steps.clone());
    assert!(out.why("x")[0].contains("out of the bar"), "{:?}", out.why("x"));
}

/// However a part is stood, tilted, turned and scaled, a run of its file is found, and is the
/// same triangles. Those that stand upright are in it, in their places.
#[test]
fn a_run_is_found_however_the_part_lies() {
    let part = tapered_hexagon();
    let file = moved(&part.triangles, [-31.0, 12.0, 77.0]);
    for (up, tilt) in [(Up::PlusZ, None), (Up::MinusZ, None), (Up::PlusY, None), (Up::MinusY, None), (Up::PlusX, None), (Up::MinusX, None), (Up::PlusZ, Some([33.0, -71.5]))] {
        for turn in [0.0, 90.0, 37.25] {
            for scale in [1.0, 1.7] {
                // The page hands the part over at its size.
                let file: Vec<Triangle> = file.iter().map(|t| t.map(|p| p.map(|v| v * scale))).collect();
                let place = PlacedModel { id: 1, fingerprint: "1".repeat(64), name: "a".into(), body: None, up, tilt, scale, turn, at: [12.0, 34.0], lift: 5.0, size: [1.0; 3] };
                let model = placed(&file, &place);
                let given = model.as_given();
                assert_eq!(given, place.place(&file));
                let own = model.own_box().unwrap();
                for run in part.faces.iter().flatten().chain(&part.ends) {
                    let mut face = pick(&file, run.clone());
                    let back = |p| place.unplace(p, own);
                    assert_eq!(face.run(&given, &back), Some(run.clone()));
                    face.middle[0] += 0.03;
                    assert_eq!(face.run(&given, &back), None);
                }
            }
        }
    }
    // The model itself keeps them in two lists.
    let model = Model::new(&file);
    assert!(!model.standing().is_empty() && model.triangles().len() < file.len());
    assert_eq!(model.as_given(), file);
}

/// A round part of 10, from 30 to 60, with the profile "turned" on one of the flats it is made
/// of, or all round, and `below` it.
fn round_with(faces: bool, below: Step) -> Scene {
    let part = turned(&[[0.0, 5.0], [30.0, 5.0]], 48);
    let faces = faces.then(|| Faces { moves: Moves::Along, picked: vec![pick(&part, 0..2)] });
    let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 14.0]).with(&part, 30.0, [0.0; 2]);
    let mut scene = scene.steps(vec![lathe("turned", |task| task.faces = faces.clone()), below]);
    scene.p.tools.push(twist_drill());
    scene
}

/// On the same part, a profile all round leaves a stem at both ends, and says so
/// to the steps below; one on picked faces leaves none of them.
#[test]
fn it_leaves_no_stem() {
    assert_eq!(round_with(true, hole_of(1.0)).why("turned"), NOTHING);
    // Into the stem past the part's far end, at 60, and into the one before its low one, at 30.
    for at in [[62.0, 7.0], [28.4, 7.0]] {
        let said = |faces: bool| {
            let scene = holed_at(round_with(faces, hole_of(13.0)), at);
            [of_necks(&scene), stems(&scene)].concat()
        };
        assert_eq!((said(false).len(), said(true)), (1, vec![]), "{at:?}");
    }
    // A parting off counts from the bar as it was: a neck thicker than the stem is refused
    // below the one all round alone, and its moves are those with nothing above it.
    let off = |above: Option<bool>, neck: f64| {
        let mut scene = round_with(above.unwrap_or(true), part_off("off", |task| task.neck = neck));
        if above.is_none() {
            scene.p.steps.remove(0);
        }
        build_listed(&scene.p, "off", Part::Pocket, None, None, &scene.parts).map(|built| {
            // But for what it says of the cuts above it, whatever they are.
            let moves: Vec<String> = built.gcode.lines().filter(|line| !line.starts_with("(Leave A0")).map(String::from).collect();
            (moves, built.warnings)
        })
    };
    assert!(off(Some(false), 11.0).unwrap_err()[0].contains("cannot be left: \"turned\" above turns the bar down"));
    assert_eq!(off(Some(true), 11.0).unwrap(), off(None, 11.0).unwrap());
    assert_eq!(off(Some(true), 2.0).unwrap(), off(None, 2.0).unwrap());
}

/// Cutting picked faces into a stem that a profile all round of the same part
/// left is said, as of any other step: it cuts none of its own. Tried with the moves of a
/// profile all round, as it has none yet.
#[test]
fn it_is_told_of_the_stems_of_its_own_part() {
    let of = |radius: f64| {
        let part = turned(&[[0.0, radius], [15.0, radius]], 48);
        Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 14.0]).with(&part, 20.0, [0.0; 2]).steps(vec![lathe("turned", |_| ()), lathe("x", |_| ())])
    };
    // The moves over a thinner part come down past the stems of this one.
    let (mut scene, file) = (of(5.0), whole(&of(4.0), "x"));
    let said = |scene: &Scene| {
        let told = driven::checked(&scene.p, 1, Built { warnings: Vec::new(), ..file.clone() }, &scene.parts, &[]).unwrap();
        told.warnings
    };
    assert_eq!(said(&scene), [""; 0]);
    let Task::Lathe(task) = &mut scene.p.steps[1].task else { unreachable!() };
    task.faces = Some(Faces::default());
    assert_eq!(said(&scene), [into("turned", THICK), into_far("turned", THICK)]);
}

/// It turns the bar as any profile does: a file that has a step below it and not it says so.
#[test]
fn a_file_without_it_says_so_of_the_steps_below() {
    let scene = holed_at(round_with(true, hole_of(1.0)), [40.0, 7.0]);
    let saved = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        export_given(&scene.p, &ids, &mut Cache::default(), &scene.parts).unwrap()
    };
    let line = "\"turned\" above is not in this file, and this step was checked as if it had been cut. Run its file first.";
    let said = |file: &Built| file.warnings.iter().filter(|warning| warning.contains("is not in this file")).cloned().collect::<Vec<_>>();
    assert_eq!(said(&saved(&["x"])), [format!("x: {line}")]);
    assert_eq!(said(&saved(&["turned", "x"])), [""; 0]);
}

/// It hangs on no parting off below it, as one all round does for what its neck covers.
#[test]
fn a_parting_off_below_changes_nothing_of_it() {
    let mut scene = hexagon_with(&[[1, 0]], |_| ());
    let alone = turning_key(&scene.p, 0);
    scene.p.steps.push(part_off("off", |_| ()));
    assert_eq!(turning_key(&scene.p, 0), alone);
    scene.p.steps[0] = lathe("x", |_| ());
    assert_ne!(turning_key(&scene.p, 0), alone);
}

/// Of the faces no side reaches it comes to those picked, and to nothing beside them, though
/// all of them are as far from the axis as the part goes.
#[test]
fn the_picked_faces_alone_are_reached() {
    let part = tapered_hexagon();
    let file = moved(&part.triangles, DRAWN);
    let left = |picked: Option<&[[usize; 2]]>, spoil: bool| {
        let mut scene = hexagon_with(picked.unwrap_or(&[]), |_| ());
        if spoil {
            faces_of(&mut scene).picked[0].area += 1.0;
        }
        scene.p.steps.push(to("t", 11.0));
        unreached(&scene.p, 1, &file, None).unwrap().area
    };
    let none = left(None, false);
    // Flat 6 looks down as the bar first lies, 4.42 by 24.
    let under = pick(&file, part.faces[1][6].clone()).area;
    assert!((none - left(Some(&[[1, 6]]), false) - under).abs() < 0.02, "{none} {under}");
    assert_eq!(left(Some(&[[1, 6]]), true), none);
}
