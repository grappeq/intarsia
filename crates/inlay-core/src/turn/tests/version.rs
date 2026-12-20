//! The project file of version 23: a part's shapes seen from the face of
//! the material first underneath, `bottom:` before their keys.

use super::*;
use crate::project::tests::*;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};

/// The key of a shape or a level seen from the face first underneath: an
/// empty key (a level of an older app) stays empty.
fn bottom(key: &str) -> String {
    if key.is_empty() { String::new() } else { crate::turn::shapes::keyed(Face::Bottom, key) }
}

/// [`sample_with_level_ends`] with a turn over about Y at the end of its
/// list, the first part's shapes seen from the face first underneath beside
/// those of the face first up (ids 112 to 115, the same outlines, their keys
/// and their levels' keys with `bottom:` before them), and after the turn
/// the first part's steps again on those shapes, what they keep of each
/// shape and level keyed the same: what the version 23 fixture holds.
pub(crate) fn sample_with_bottom_shapes() -> Project {
    let mut p = sample_with_level_ends();
    let design = p.design.as_mut().unwrap();
    let under: Vec<_> = design
        .regions
        .iter()
        .filter(|r| r.feature.as_ref().is_some_and(|f| f.model == 1))
        .map(|r| {
            let mut r = r.clone();
            r.id += 100;
            let f = r.feature.as_mut().unwrap();
            f.key = bottom(&f.key);
            for area in &mut f.areas {
                area.key = bottom(&area.key);
            }
            r
        })
        .collect();
    assert_eq!(under.iter().map(|r| r.id).collect::<Vec<_>>(), vec![112, 113, 114, 115]);
    design.regions.extend(under);
    p.steps.push(turn("t-y", Axis::Y));
    let again: Vec<_> = ["m-pocket", "m-chamfer", "m-drill", "m-levels"]
        .iter()
        .map(|id| {
            let mut s = p.steps.iter().find(|s| s.id == *id).unwrap().clone();
            s.id = format!("b{}", &id[1..]);
            s.region_ids = s.region_ids.iter().map(|r| r + 100).collect();
            if let Some(tie) = s.from_model.as_mut() {
                tie.built = tie.built.iter().map(|(r, v)| (r + 100, *v)).collect();
                tie.levels = tie.levels.iter().map(|(r, keys)| (r + 100, keys.iter().map(|k| bottom(k)).collect())).collect();
                tie.level_cuts = tie
                    .level_cuts
                    .iter()
                    .map(|(r, cuts)| (r + 100, cuts.iter().map(|(k, v)| (bottom(k), *v)).collect()))
                    .collect();
            }
            s
        })
        .collect();
    p.steps.extend(again);
    p.validate().unwrap();
    p
}

/// Version 23 lets a part's shape be one seen from the face first
/// underneath (`bottom:` before its key and its levels' keys). The fixtures
/// load as the samples and are written back as they were; a version 22 file
/// becomes the same but for the version. The one test of this version's
/// fixtures: to renumber it, rename the fixtures and the numbers here.
#[test]
fn version_23_fixtures_load_and_are_what_version_22_becomes() {
    macro_rules! both {
        ($name:literal) => {
            (
                include_str!(concat!("../../../tests/fixtures/project-v23", $name, ".json")),
                Some(include_str!(concat!("../../../tests/fixtures/project-v22", $name, ".json"))),
            )
        };
    }
    for ((v23, v22), sample) in [
        (both!(""), sample()),
        (both!("-model"), sample_with_model()),
        (both!("-model-shapes"), sample_with_outline_shapes()),
        (both!("-levels"), sample_with_level_ends()),
        (both!("-tabs"), sample_with_placed_tabs()),
        (both!("-hole-tabs"), sample_with_hole_tabs()),
        (both!("-depths"), sample_with_depths()),
        (both!("-widths"), sample_with_widths()),
        (both!("-plain-edges"), sample_with_plain_edges()),
        (both!("-partial-edges"), sample_with_partial_edges()),
        (both!("-to-model"), sample_with_to_model()),
        (both!("-typed-ends"), sample_with_typed_ends()),
        (both!("-threads"), sample_with_threads()),
        (both!("-turns"), file::sample_with_turns()),
        (both!("-locate"), crate::locate::tests::file::sample_with_locating_holes()),
        ((include_str!("../../../tests/fixtures/project-v23-bottom-shapes.json"), None), sample_with_bottom_shapes()),
    ] {
        assert!(v23.contains("\"formatVersion\": 23"));
        let project = project_from_file_json(v23).unwrap();
        assert_eq!(project, sample);
        assert_eq!(project_to_file_json(&project).trim(), v23.trim());
        if let Some(v22) = v22 {
            // A version 22 file has no shape of the face underneath, and
            // reads as it is.
            assert_eq!(project_from_file_json(v22).unwrap(), sample);
            assert_eq!(v22.replace("\"formatVersion\": 22", "\"formatVersion\": 23").trim(), v23.trim());
            assert!(!v22.contains("bottom:"));
        }
    }
    // The shapes of the face underneath as the file has them: the key and
    // the levels' keys with the face before them, a step's levels and
    // level ends keyed the same.
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/project-v23-bottom-shapes.json")).unwrap();
    let region = |id: u32| file["project"]["design"]["regions"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap().clone();
    assert_eq!(region(113)["feature"]["key"], "bottom:outline@20.00,0.00,-10.00");
    assert_eq!(region(13)["feature"]["key"], "outline@20.00,0.00,-10.00");
    let levels: Vec<_> = region(113)["feature"]["areas"].as_array().unwrap().iter().map(|a| a["key"].clone()).collect();
    assert_eq!(levels, vec!["bottom:area@20.00,0.00,-4.00", "bottom:area@15.00,0.00,-7.00"]);
    let step = |id: &str| file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone();
    assert_eq!(step("b-levels")["task"]["fromModel"]["levels"]["113"], serde_json::json!(["bottom:area@15.00,0.00,-7.00"]));
    assert!(step("b-pocket")["task"]["fromModel"]["levelCuts"]["113"]["bottom:area@20.00,0.00,-4.00"].is_object());
    assert_eq!(PROJECT_FORMAT_VERSION, 23);
}

/// A project holding shapes of the face underneath, and steps on them after
/// the turn, is saved and read back as it was, and its steps stand where
/// they stood: those after the turn on the shapes of the face then up.
#[test]
fn shapes_of_the_face_underneath_are_saved_and_read_back() {
    let p = sample_with_bottom_shapes();
    let back = project_from_file_json(&project_to_file_json(&p)).unwrap();
    assert_eq!(back, p);
    let at = |id: &str| back.steps.iter().position(|s| s.id == id).unwrap();
    for id in ["b-pocket", "b-chamfer", "b-drill", "b-levels"] {
        let said = refusals(&back, at(id));
        assert!(!said.iter().any(|s| s.contains("seen from")), "{id}: {said:?}");
    }
    // The same steps above the turn hold shapes of a face that is not up.
    let mut before = back.clone();
    let turn = before.steps.iter().position(|s| s.id == "t-y").unwrap();
    let moved = before.steps.remove(turn);
    before.steps.push(moved);
    let at = before.steps.iter().position(|s| s.id == "b-pocket").unwrap();
    let said = refusals(&before, at);
    assert!(said.iter().any(|s| s.contains("seen from the face first underneath, which is not up")), "{said:?}");
}

/// A file from a newer version of the app is refused in words, never read
/// as far as this one understands it: a file at version 24 is said to be
/// from a newer version, with the version this one reads up to. So an app
/// at version 22 says the same of a file at 23 (format 23; up to 22), in
/// place of taking its shapes of the face underneath for shapes of the face
/// first up.
#[test]
fn a_file_from_a_newer_version_is_refused_in_words() {
    let v23 = include_str!("../../../tests/fixtures/project-v23-bottom-shapes.json");
    let v24 = v23.replace("\"formatVersion\": 23", "\"formatVersion\": 24");
    assert_ne!(v24, v23);
    match project_from_file_json(&v24) {
        Err(e @ crate::file::FileError::NewerVersion { found: 24, supported: 23 }) => assert_eq!(
            e.to_string(),
            "This file was written by a newer version of the app (format 24; this version reads up to 23)."
        ),
        other => panic!("{other:?}"),
    }
    // And so with a file that holds nothing new at all.
    let plain = include_str!("../../../tests/fixtures/project-v23.json").replace("\"formatVersion\": 23", "\"formatVersion\": 24");
    assert!(matches!(project_from_file_json(&plain), Err(crate::file::FileError::NewerVersion { found: 24, supported: 23 })));
}

/// A key of a shape seen from the face first underneath counts `bottom:` in
/// its length: at 255 characters with it, shape key and level key alike,
/// and the levels a step keeps by it, the project is valid; one more and it
/// is refused in words, as any key longer than 255 is. The face is still
/// read from a key at the limit.
#[test]
fn a_bottom_key_at_the_limit_is_valid_and_one_more_is_refused() {
    let most = crate::project::Feature::MOST_KEY;
    let long = |n: usize| bottom(&"k".repeat(n - "bottom:".len()));
    assert_eq!(long(most).chars().count(), 255);
    assert_eq!(crate::turn::shapes::face_of(&long(most)), Face::Bottom);
    let shape = |p: &mut Project| p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 112).unwrap().feature.as_mut().unwrap().key = long(most);
    let mut p = sample_with_bottom_shapes();
    shape(&mut p);
    p.validate().unwrap();
    p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 112).unwrap().feature.as_mut().unwrap().key = long(most + 1);
    let said = p.validate().unwrap_err();
    assert!(said.contains("its key is longer than 255 characters"), "{said}");
    // A level's key, and the level a step keeps by it.
    let level = |p: &mut Project, key: String| {
        let design = p.design.as_mut().unwrap();
        let region = design.regions.iter_mut().find(|r| r.feature.as_ref().is_some_and(|f| f.key.starts_with("bottom:") && f.areas.iter().any(|a| !a.key.is_empty()))).unwrap();
        let id = region.id;
        let area = region.feature.as_mut().unwrap().areas.iter_mut().find(|a| !a.key.is_empty()).unwrap();
        let old = std::mem::replace(&mut area.key, key.clone());
        for step in &mut p.steps {
            if let Some(tie) = step.from_model.as_mut() {
                for k in tie.levels.get_mut(&id).into_iter().flatten() {
                    if *k == old {
                        *k = key.clone();
                    }
                }
                if let Some(cuts) = tie.level_cuts.get_mut(&id) {
                    if let Some(v) = cuts.remove(&old) {
                        cuts.insert(key.clone(), v);
                    }
                }
            }
        }
    };
    let mut p = sample_with_bottom_shapes();
    level(&mut p, long(most));
    p.validate().unwrap();
    let back = project_from_file_json(&project_to_file_json(&p)).unwrap();
    assert_eq!(back, p);
    let mut p = sample_with_bottom_shapes();
    level(&mut p, long(most + 1));
    let said = p.validate().unwrap_err();
    assert!(said.contains("longer than 255"), "{said}");
}
