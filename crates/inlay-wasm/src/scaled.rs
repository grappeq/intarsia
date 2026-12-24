//! Making a part another size, for the handles and the percentage: worked out
//! in `inlay_core::scaled`; this only says it in JSON. The triangles and faces
//! the core is handed are of the scaled part already: the page makes them
//! where it reads the file (`web/src/model/scaledPart.ts`).

use inlay_core::project::{PlacedModel, Project};
use inlay_core::scaled::carried::{carried, Scaling};
use wasm_bindgen::prelude::*;

/// The part placed as `placed_json`, its `PlacedModel`, made `scale` times the
/// size in its file, 1 being that size. `before` are the triangles of the part
/// as it is, of its present scale, and `after` those of the part at the new
/// one, nine numbers each. `about`, `[x, y, z]` mm as JSON from the stock's
/// lower left corner and above its bottom, is the point that stays where it
/// is. A part that `stands` on the stock's bottom stands on it after; one that
/// does not keeps the point as high as it was, or is put down on the bottom
/// where it would reach below.
///
/// Returns `{ "placed": PlacedModel, "about": [x, y, z] }` as JSON, as
/// `modelTurned` does: the part with `scale` (left out for 1), `at`, `lift` and
/// `size` anew, and where the point now is. Fails in words for a scale out of
/// 0.1 to 10, a part with no triangles and a place the project does not take.
#[wasm_bindgen(js_name = modelScaled)]
pub fn model_scaled(before: &[f32], after: &[f32], placed_json: &str, scale: f64, about: &str, stands: bool) -> Result<String, JsError> {
    scaled(before, after, placed_json, scale, about, stands).map_err(|e| JsError::new(&e))
}

/// The shapes of a part carried to its new size and known again there.
/// `project_json` is the project as it was, whose stock says where each page
/// lies; `old_json` the drawing's shapes of the part, `[{outer, holes,
/// feature}]`, and `new_json` those found of it at the new size, as
/// `matchFeatures` takes them; `before_json` and `after_json` the part's
/// `PlacedModel` as it was and as `modelScaled` gives it; `from` and `to`
/// where the point it was scaled about was and is, `[x, y, z]` as JSON.
///
/// Returns `{ "shapes", "matches", "levels" }` as JSON, each as long as the
/// old shapes: the old ones scaled; the index of the new shape each is, or
/// null; and of an outline `[[key, [new keys]]]`, what the key of each of its
/// levels is now.
#[wasm_bindgen(js_name = matchScaled)]
pub fn match_scaled(project_json: &str, old_json: &str, new_json: &str, before_json: &str, after_json: &str, from: &str, to: &str) -> Result<String, JsError> {
    matched(project_json, old_json, new_json, [before_json, after_json], [from, to]).map_err(|e| JsError::new(&e))
}

fn read<T: serde::de::DeserializeOwned>(json: &str, what: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| format!("Internal error: bad {what} ({e})"))
}

/// [`model_scaled`], its error in words.
fn scaled(before: &[f32], after: &[f32], placed_json: &str, scale: f64, about: &str, stands: bool) -> Result<String, String> {
    let (before, after) = (crate::triangles_of(before), crate::triangles_of(after));
    let now = inlay_core::scaled::scaled_about(&before, &after, &read::<PlacedModel>(placed_json, "model data")?, scale, read(about, "point")?, stands)?;
    Ok(crate::to_json(&now))
}

/// [`match_scaled`], its error in words.
fn matched(project_json: &str, old_json: &str, new_json: &str, placed: [&str; 2], about: [&str; 2]) -> Result<String, String> {
    let shapes = |json: &str, what: &str| read::<Vec<crate::GivenShape>>(json, what).map(|all| all.into_iter().map(crate::GivenShape::taken).collect::<Vec<_>>());
    let project: Project = read(project_json, "project data")?;
    let (old, new) = (shapes(old_json, "old shapes")?, shapes(new_json, "new shapes")?);
    let new: Vec<inlay_core::features::Found> = new.into_iter().map(|(region, feature)| inlay_core::features::Found { region, feature }).collect();
    let (before, after): (PlacedModel, PlacedModel) = (read(placed[0], "model data")?, read(placed[1], "model data")?);
    let scaling = Scaling { before: &before, after: &after, from: read(about[0], "point")?, to: read(about[1], "point")? };
    let got = carried(&project, &scaling, &old, &new);
    let shapes: Vec<serde_json::Value> = got
        .shapes
        .into_iter()
        .map(|(region, feature)| serde_json::json!({ "outer": region.outer, "holes": region.holes, "feature": feature }))
        .collect();
    Ok(crate::to_json(&serde_json::json!({ "shapes": shapes, "matches": got.matches, "levels": got.levels })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// One corner of a box 10 by 20 by 30 cut off: its box is what is asked.
    const PART: [f32; 18] = [0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 20.0, 0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 0.0, 30.0];
    const PLACED: &str = r#"{"id":1,"fingerprint":"0000000000000000000000000000000000000000000000000000000000000001","name":"corner","up":"+z","at":[5.0,5.0],"size":[10.0,20.0,30.0]}"#;

    #[test]
    fn a_part_is_scaled_and_there_and_back_as_it_was() {
        let read = |text: &str| -> Value { serde_json::from_str(text).unwrap() };
        let large = PART.map(|v| v * 1.5);
        let now = read(&scaled(&PART, &large, PLACED, 1.5, "[7, 5, 0]", true).unwrap());
        assert_eq!((&now["placed"]["scale"], &now["placed"]["at"], &now["placed"]["size"], &now["about"]), (&json!(1.5), &json!([4.0, 5.0]), &json!([15.0, 30.0, 45.0]), &json!([7.0, 5.0, 0.0])));
        let back = read(&scaled(&large, &PART, &now["placed"].to_string(), 1.0, "[7, 5, 0]", true).unwrap());
        // A part of its file's size says no scale.
        assert_eq!(back, json!({ "placed": read(PLACED), "about": [7.0, 5.0, 0.0] }));
    }

    #[test]
    fn a_scaled_shape_is_known_again_and_its_level_with_it() {
        let project = include_str!("../../inlay-core/tests/fixtures/project-v27-model.json");
        let project = serde_json::from_str::<Value>(project).unwrap()["project"].to_string();
        let shape = |k: f64| {
            let ring = json!([[5.0, 5.0], [5.0 + 10.0 * k, 5.0], [5.0, 5.0 + 20.0 * k]]);
            let key = |v: f64| format!("{:.2}", v * k);
            json!([{ "outer": ring, "holes": [], "feature": { "model": 1, "key": format!("outline@{},{},0.00", key(3.33), key(6.67)), "kind": "outline", "floor": 0.0,
                "areas": [{ "key": format!("area@{},{},{}", key(3.33), key(6.67), key(4.0)), "outer": ring, "floor": 4.0 * k }] } }])
        };
        let large = PART.map(|v| v * 1.5);
        let now: Value = serde_json::from_str(&scaled(&PART, &large, PLACED, 1.5, "[5, 5, 0]", true).unwrap()).unwrap();
        // The found key a hundredth off the old one scaled, as rounding leaves it.
        let new = shape(1.5).to_string().replace("10.01", "10.00");
        assert!(new.contains("area@5.00,10.00,6.00"), "{new}");
        let got: Value = serde_json::from_str(&matched(&project, &shape(1.0).to_string(), &new, [PLACED, &now["placed"].to_string()], ["[5, 5, 0]", "[5, 5, 0]"]).unwrap()).unwrap();
        assert_eq!(got["matches"], json!([0]));
        assert_eq!(got["levels"], json!([[["area@3.33,6.67,4.00", ["area@5.00,10.00,6.00"]]]]));
        assert_eq!(got["shapes"][0]["outer"], json!([[5.0, 5.0], [20.0, 5.0], [5.0, 35.0]]));
        assert_eq!(got["shapes"][0]["feature"]["areas"][0]["floor"], json!(6.0));
    }

    #[test]
    fn what_cannot_be_read_or_scaled_is_said() {
        assert!(scaled(&PART, &PART, PLACED, 1.0, "5", true).unwrap_err().starts_with("Internal error: bad point"));
        assert!(scaled(&PART, &PART, "{}", 1.0, "[5, 5, 0]", true).unwrap_err().starts_with("Internal error: bad model data"));
        assert_eq!(scaled(&PART, &PART, PLACED, 20.0, "[5, 5, 0]", true).unwrap_err(), "part \"corner\": its scale must be a number from 0.1 to 10, 1 being the size in its file");
        assert!(matched("{}", "[]", "[]", [PLACED, PLACED], ["[0,0,0]", "[0,0,0]"]).unwrap_err().starts_with("Internal error: bad project data"));
    }
}
