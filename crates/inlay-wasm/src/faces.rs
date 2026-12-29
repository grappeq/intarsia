//! A part seen from each face of the material, for the page: its shapes
//! seen from the face up on a side, and what no side reaches. Worked out in
//! `inlay_core::turn`; this only says it in JSON.

use inlay_core::project::{PlacedModel, Project};
use inlay_core::turn::Face;
use wasm_bindgen::prelude::*;

/// The shapes of a part seen from `face` of the material: `top` (the face
/// first up), `bottom` (the face first underneath), or an edge as the
/// material first lay, `front`, `back`, `left` or `right`; as
/// `modelFeaturesNoted` gives them: `{"shapes": FoundShape[], "notes":
/// ["…"], "unreached": mm²}`. `triangles`, `placed_json` and `faces_json` as
/// there; `project_json` the project, for the material's size. Each shape's
/// outline is as the material first lay for the top and the bottom, as the
/// drawing keeps every shape, and on the edge's own page for an edge
/// (`facePage` says how large that page is and how it lies); its key, and
/// its levels' keys, say the face (`bottom:…`, `front:…`), but for the face
/// first up, whose shapes are `modelFeaturesNoted`'s to the bit; its
/// heights are above the bottom the material lies on with that face up.
/// A face other than the first up, of a project with no drawing, whose
/// material has no size, is refused in words; so is an edge of a part
/// turned in its place by an angle that is not a whole number of quarter
/// turns, or one that does not stand inside the material with that edge up.
#[wasm_bindgen(js_name = modelFeaturesOfFace)]
pub fn model_features_of_face(
    triangles: &[f32],
    placed_json: &str,
    faces_json: Option<String>,
    project_json: &str,
    face: &str,
) -> Result<String, JsError> {
    crate::watched(|| features_of_face(triangles, placed_json, faces_json.as_deref().unwrap_or(""), project_json, face)).map_err(|e| JsError::new(&e))
}

/// [`model_features_of_face`], its error in words.
pub(crate) fn features_of_face(triangles: &[f32], placed_json: &str, faces_json: &str, project_json: &str, face: &str) -> Result<String, String> {
    let placed: PlacedModel = serde_json::from_str(placed_json).map_err(|e| format!("Internal error: bad model data ({e})"))?;
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let face = face_named(face)?;
    let mut notes = Vec::new();
    let faces = match inlay_core::holes::parse_faces(faces_json) {
        Ok(faces) => faces,
        Err(e) => {
            notes.push(format!("The part's faces could not be read: {e}. Its holes are told from its triangles alone."));
            None
        }
    };
    // The material's size lays the part over: a project with no drawing has
    // none to say.
    if face != Face::Top && project.design.is_none() {
        return Err(format!(
            "The project has no drawing, so the material's size is not known: the part's shapes seen from {} cannot be found. Bring in a drawing or a part first.",
            face.words()
        ));
    }
    let size = inlay_core::views::size_of(&project);
    let found = inlay_core::turn::shapes::features_of_face_held(&crate::triangles_of(triangles), faces.as_deref(), &placed, size, face, project.base.held.on_axis())?;
    notes.extend(found.notes);
    let shapes: Vec<serde_json::Value> = found
        .shapes
        .into_iter()
        .map(|f| serde_json::json!({ "outer": f.region.outer, "holes": f.region.holes, "feature": f.feature }))
        .collect();
    Ok(crate::to_json(&serde_json::json!({ "shapes": shapes, "notes": notes, "unreached": found.unreached })))
}

/// What no side of the project's list reaches of its part `model`, whose
/// file has `triangles` and, where the reader gave them, `faces_json`: JSON
/// `null` for a list with no turn that counts, for a part the drawing does
/// not place, and for one with no triangles; otherwise `Unreached`:
/// `{ model, from: ["top", "front", ...], byFaces, faces: [{ face?, area,
/// at: [x, y], low, high }], area }`. `from` the faces of the material the
/// part was asked from, as the material first lay: the face first up, then
/// each face the list brings up in the order it first comes up, the bottom
/// and the edges among them (an edge only of a part turned in its place by
/// whole quarter turns), `byFaces` whether each entry is a face of the file (its
/// index in `face`) or, without faces, a patch of triangles joined along
/// their edges; `area` mm², `at` in the stock as the material first lay,
/// `low` and `high` above its bottom, the largest first; `area` of all.
#[wasm_bindgen(js_name = modelUnreached)]
pub fn model_unreached(triangles: &[f32], faces_json: Option<String>, project_json: &str, model: u32) -> Result<String, JsError> {
    unreached(triangles, faces_json.as_deref().unwrap_or(""), project_json, model).map_err(|e| JsError::new(&e))
}

/// [`model_unreached`], its error in words. Faces that cannot be read are
/// left aside: the part is taken by its triangles.
pub(crate) fn unreached(triangles: &[f32], faces_json: &str, project_json: &str, model: u32) -> Result<String, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let faces = inlay_core::holes::parse_faces(faces_json).ok().flatten();
    let triangles = crate::triangles_of(triangles);
    let faces = faces.filter(|f| inlay_core::holes::fit(f, triangles.len()));
    Ok(crate::to_json(&inlay_core::turn::unreached::unreached(&project, model, &triangles, faces.as_deref())))
}

/// A face of the material by its name in JSON.
pub(crate) fn face_named(face: &str) -> Result<Face, String> {
    [Face::Top, Face::Bottom, Face::Front, Face::Right, Face::Back, Face::Left]
        .into_iter()
        .find(|f| serde_json::to_value(f).ok().and_then(|v| v.as_str().map(|s| s == face)).unwrap_or(false))
        .ok_or_else(|| format!("Internal error: no face of the material is called \"{face}\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plate 40 by 30, 10 thick, with a recess 20 by 14 in its underside up
    /// to 4, as nine numbers a triangle.
    fn recessed() -> Vec<f32> {
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let band = |a: &[[f64; 2]], za: f64, b: &[[f64; 2]], zb: f64| -> Vec<[[f64; 3]; 3]> {
            (0..a.len())
                .flat_map(|i| {
                    let j = (i + 1) % a.len();
                    [[[a[i][0], a[i][1], za], [a[j][0], a[j][1], za], [b[j][0], b[j][1], zb]], [[a[i][0], a[i][1], za], [b[j][0], b[j][1], zb], [b[i][0], b[i][1], zb]]]
                })
                .collect()
        };
        let (plate, recess) = (rect(0.0, 0.0, 40.0, 30.0), rect(10.0, 8.0, 30.0, 22.0));
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.push([[0.0, 0.0, 10.0], [40.0, 0.0, 10.0], [40.0, 30.0, 10.0]]);
        part.push([[0.0, 0.0, 10.0], [40.0, 30.0, 10.0], [0.0, 30.0, 10.0]]);
        part.extend(band(&plate, 0.0, &recess, 0.0));
        part.extend(band(&recess, 4.0, &recess, 0.0));
        part.push([[10.0, 8.0, 4.0], [30.0, 22.0, 4.0], [30.0, 8.0, 4.0]]);
        part.push([[10.0, 8.0, 4.0], [10.0, 22.0, 4.0], [30.0, 22.0, 4.0]]);
        part.iter().flatten().flatten().map(|v| *v as f32).collect()
    }

    fn placed() -> String {
        r#"{"id":1,"fingerprint":"0000000000000000000000000000000000000000000000000000000000000000","name":"plate","up":"+z","turn":0,"at":[10,10],"lift":0,"size":[40,30,10]}"#.to_string()
    }

    /// The project with turns of the core's tests, its material 70 by 50 by
    /// 12, the plate placed, and its list as it is (with a turn over about Y
    /// that counts) or with no steps.
    fn project(turned: bool) -> String {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v23-turns.json");
        let project = inlay_core::project::project_from_file_json(text).unwrap();
        let mut p = serde_json::to_value(&project).unwrap();
        p["base"]["thickness"] = 12.0.into();
        p["design"]["width"] = 70.0.into();
        p["design"]["height"] = 50.0.into();
        p["design"]["scale"] = 1.0.into();
        p["design"]["mirror"] = false.into();
        p["design"]["models"] = serde_json::json!([serde_json::from_str::<serde_json::Value>(&placed()).unwrap()]);
        if !turned {
            p["steps"] = serde_json::json!([]);
        }
        p.to_string()
    }

    /// A part with no shapes of a side is told of an edge of the material on
    /// the bed, and of a face of the bar on the 4th axis.
    #[test]
    fn a_refusal_says_how_the_material_is_held() {
        let turned = placed().replace(r#""turn":0"#, r#""turn":23"#);
        let mut p: serde_json::Value = serde_json::from_str(&project(false)).unwrap();
        let bed = features_of_face(&recessed(), &turned, "", &p.to_string(), "back").unwrap_err();
        assert!(bed.contains("seen from an edge") && bed.contains("the back edge"), "{bed}");
        p["base"]["held"] = "axis".into();
        let axis = features_of_face(&recessed(), &turned, "", &p.to_string(), "back").unwrap_err();
        assert!(axis.contains("seen from a side of the bar") && axis.contains("the back face"), "{axis}");
    }

    /// The face first up gives what modelFeaturesNoted gives; the face
    /// underneath, the recess as a level of the outline, its keys saying the
    /// face; an edge, the plate's outline on the edge's page, its keys saying
    /// the edge; no face at all is said in words.
    #[test]
    fn the_shapes_of_a_face_are_said_in_json() {
        let p = project(false);
        let top = features_of_face(&recessed(), &placed(), "", &p, "top").unwrap();
        let noted = crate::model_features_noted(&recessed(), &placed(), None).ok().unwrap();
        assert_eq!(top, noted);
        let under: serde_json::Value = serde_json::from_str(&features_of_face(&recessed(), &placed(), "", &p, "bottom").unwrap()).unwrap();
        let shapes = under["shapes"].as_array().unwrap();
        assert!(shapes.iter().all(|s| s["feature"]["key"].as_str().unwrap().starts_with("bottom:")), "{shapes:?}");
        let outline = shapes.iter().find(|s| s["feature"]["kind"] == "outline").unwrap();
        let floors: Vec<f64> = outline["feature"]["areas"].as_array().unwrap().iter().map(|a| a["floor"].as_f64().unwrap()).collect();
        assert!(floors.iter().any(|f| (f - 8.0).abs() < 1e-6), "{floors:?}");
        // Seen from the front edge, the page 70 wide and 12 deep: the plate,
        // 10 to 50 along X, stands from the face first underneath (0) up to
        // 10 of it.
        let front: serde_json::Value = serde_json::from_str(&features_of_face(&recessed(), &placed(), "", &p, "front").unwrap()).unwrap();
        let shapes = front["shapes"].as_array().unwrap();
        assert!(!shapes.is_empty() && shapes.iter().all(|s| s["feature"]["key"].as_str().unwrap().starts_with("front:")), "{shapes:?}");
        let outline = shapes.iter().find(|s| s["feature"]["kind"] == "outline").unwrap();
        let xs: Vec<f64> = outline["outer"].as_array().unwrap().iter().map(|p| p[0].as_f64().unwrap()).collect();
        let ys: Vec<f64> = outline["outer"].as_array().unwrap().iter().map(|p| p[1].as_f64().unwrap()).collect();
        let span = |v: &[f64]| (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        let ((x0, x1), (y0, y1)) = (span(&xs), span(&ys));
        assert!((x0 - 10.0).abs() < 1e-6 && (x1 - 50.0).abs() < 1e-6 && y0.abs() < 1e-6 && (y1 - 10.0).abs() < 1e-6, "{xs:?} {ys:?}");
        assert!(features_of_face(&recessed(), &placed(), "", &p, "side").unwrap_err().starts_with("Internal error"));
    }

    /// No turn, null; with a turn over, the plate's faces each reached
    /// from one face or the other: nothing said but the faces asked.
    #[test]
    fn what_no_side_reaches_is_said_in_json() {
        let none = project(false);
        assert_eq!(unreached(&recessed(), "", &none, 1).unwrap(), "null");
        let turned = project(true);
        let said: serde_json::Value = serde_json::from_str(&unreached(&recessed(), "", &turned, 1).unwrap()).unwrap();
        assert_eq!(said["from"], serde_json::json!(["top", "bottom"]));
        assert_eq!(said["byFaces"], false);
        assert_eq!(said["faces"], serde_json::json!([]));
        assert_eq!(said["area"], 0.0);
        assert_eq!(unreached(&recessed(), "", &turned, 9).unwrap(), "null");
        // Stood on its front edge: the faces the list brings up, the edge
        // among them.
        let mut stood: serde_json::Value = serde_json::from_str(&turned).unwrap();
        stood["steps"] = serde_json::json!([{ "id": "q", "name": "q", "material": "hardwood", "regionIds": [], "task": { "type": "turn", "about": "x", "angle": 270 } }]);
        let said: serde_json::Value = serde_json::from_str(&unreached(&recessed(), "", &stood.to_string(), 1).unwrap()).unwrap();
        assert_eq!(said["from"], serde_json::json!(["top", "front"]));
    }

    /// The project with no drawing.
    fn undrawn() -> String {
        let mut p: serde_json::Value = serde_json::from_str(&project(true)).unwrap();
        p.as_object_mut().unwrap().remove("design");
        p.to_string()
    }

    /// With no drawing the material's size is not known: the shapes seen
    /// from the face first underneath are refused in words, never found on a
    /// material of no size; those of the face first up need none and are
    /// given. What no side reaches of a part the drawing does not place is
    /// null. If this fails, the page is given shapes of the underside laid
    /// over on a material 0 wide.
    #[test]
    fn with_no_drawing_the_underside_is_refused_in_words() {
        let p = undrawn();
        let said = features_of_face(&recessed(), &placed(), "", &p, "bottom").unwrap_err();
        assert_eq!(
            said,
            "The project has no drawing, so the material's size is not known: the part's shapes seen from the face first underneath cannot be found. Bring in a drawing or a part first."
        );
        let top = features_of_face(&recessed(), &placed(), "", &p, "top").unwrap();
        assert_eq!(top, crate::model_features_noted(&recessed(), &placed(), None).ok().unwrap());
        assert_eq!(unreached(&recessed(), "", &p, 1).unwrap(), "null");
    }

    /// No triangles at all: the shapes of either face are none or said in
    /// words, as `modelFeaturesNoted` says them, and what no side reaches is
    /// null. Faces that do not fit the triangles are left aside, in a note
    /// for the shapes, unsaid for what no side reaches: the part is taken by
    /// its triangles. Nothing panics.
    #[test]
    fn no_triangles_and_faces_that_do_not_fit_are_said() {
        let turned = project(true);
        for face in ["top", "bottom"] {
            match features_of_face(&[], &placed(), "", &turned, face) {
                Ok(json) => {
                    let said: serde_json::Value = serde_json::from_str(&json).unwrap();
                    assert_eq!(said["shapes"], serde_json::json!([]), "{face}: {said}");
                }
                Err(e) => assert!(!e.is_empty() && !e.starts_with("Internal error"), "{face}: {e}"),
            }
        }
        assert_eq!(unreached(&[], "", &turned, 1).unwrap(), "null");
        // One face that claims more triangles than there are.
        let n = recessed().len() / 9;
        let wrong = format!(r#"[{{"kind":"plane","normal":[0,0,1],"first":0,"count":{}}}]"#, n + 5);
        let plain: serde_json::Value = serde_json::from_str(&features_of_face(&recessed(), &placed(), "", &turned, "bottom").unwrap()).unwrap();
        let read: serde_json::Value = serde_json::from_str(&features_of_face(&recessed(), &placed(), &wrong, &turned, "bottom").unwrap()).unwrap();
        assert_eq!(read["shapes"], plain["shapes"]);
        assert!(read["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("faces do not fit its triangles")), "{read}");
        assert_eq!(unreached(&recessed(), &wrong, &turned, 1).unwrap(), unreached(&recessed(), "", &turned, 1).unwrap());
        // Faces JSON that is no JSON at all.
        let broken: serde_json::Value = serde_json::from_str(&features_of_face(&recessed(), &placed(), "[{", &turned, "bottom").unwrap()).unwrap();
        assert_eq!(broken["shapes"], plain["shapes"]);
        assert_eq!(unreached(&recessed(), "[{", &turned, 1).unwrap(), unreached(&recessed(), "", &turned, 1).unwrap());
    }

    /// The cuts of a step are those of the project as the material lies at
    /// it: a step before the turn on the part's shapes seen from the face
    /// first underneath is refused in words; after the turn, its cuts are
    /// worked out.
    #[test]
    fn a_steps_cuts_are_of_the_face_up() {
        let mut p: serde_json::Value = serde_json::from_str(&project(true)).unwrap();
        let under: serde_json::Value = serde_json::from_str(&features_of_face(&recessed(), &placed(), "", &p.to_string(), "bottom").unwrap()).unwrap();
        let outline = under["shapes"].as_array().unwrap().iter().find(|s| s["feature"]["kind"] == "outline").unwrap().clone();
        p["design"]["layers"] = serde_json::json!([{ "id": 0, "name": "Drawing" }, { "id": 1, "name": "plate", "locked": true, "model": 1 }]);
        let mut region = outline.clone();
        region["id"] = 900.into();
        region["layer"] = 1.into();
        p["design"]["regions"].as_array_mut().unwrap().push(region);
        let pocket = |id: &str| serde_json::json!({ "id": id, "name": id, "regionIds": [900], "fromModel": {}, "task": { "type": "pocket", "depth": 1.0, "startDepth": 0.0, "pattern": "offset", "direction": "longer", "clearingToolIds": ["t-endmill"], "rest": false } });
        let steps = p["steps"].as_array_mut().unwrap();
        steps.insert(0, pocket("before"));
        steps.insert(3, pocket("after"));
        let said = |id: &str| -> serde_json::Value { serde_json::from_str(&crate::step_cuts_of(&p.to_string(), id).unwrap().unwrap()).unwrap() };
        let before = said("before");
        assert!(before["refused"][0].as_str().unwrap().starts_with("Its shapes are the part's seen from the face first underneath"), "{before}");
        let after = said("after");
        assert!(after["cuts"].as_array().is_some_and(|c| !c.is_empty()), "{after}");
    }
}
