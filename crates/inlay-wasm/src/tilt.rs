//! Turning a part by any angle, for the rings and the X, Y and Z fields:
//! worked out in `inlay_core::tilt`; this only says it in JSON.

use inlay_core::project::PlacedModel;
use wasm_bindgen::prelude::*;

/// The part placed as `placed_json`, its `PlacedModel`, turned to the angles
/// `angles`, `[x, y, z]` degrees as JSON: about the stock's X, then its Y, then
/// its Z, from how the part's file has it. `triangles` are those of the model's
/// file, or of the body placed, nine numbers each. `about`, `[x, y, z]` mm as
/// JSON from the stock's lower left corner and above its bottom, is the point
/// of the part that stays where it is. A part that `stands` on the stock's
/// bottom stands on it after; one that does not keeps the point as high as it
/// was, or is put down on the bottom where it would reach below.
///
/// Returns `{ "placed": PlacedModel, "about": [x, y, z] }` as JSON: the part
/// with `up`, `tilt` (left out where one of the sides is squarely up), `turn`,
/// `at`, `lift` and `size` anew; and where the point now is, X and Y as given
/// and Z another where the part was put on the bottom. Given to the next turn
/// about the same point of the part, turns there and back end where they began. Fails in
/// words for a part with no triangles and a place the project does not take.
#[wasm_bindgen(js_name = modelTurned)]
pub fn model_turned(triangles: &[f32], placed_json: &str, angles: &str, about: &str, stands: bool) -> Result<String, JsError> {
    turned(triangles, placed_json, angles, about, stands).map_err(|e| JsError::new(&e))
}

/// The angles a part placed as `placed_json` is turned by, `[x, y, z]` degrees
/// as JSON, as [`model_turned`] takes them: X and Z more than -180 and up to
/// 180, Y from -90 to 90.
#[wasm_bindgen(js_name = modelAngles)]
pub fn model_angles(placed_json: &str) -> Result<String, JsError> {
    angles_of(placed_json).map_err(|e| JsError::new(&e))
}

fn placed(json: &str) -> Result<PlacedModel, String> {
    serde_json::from_str(json).map_err(|e| format!("Internal error: bad model data ({e})"))
}

/// [`model_turned`], its error in words.
fn turned(triangles: &[f32], placed_json: &str, angles: &str, about: &str, stands: bool) -> Result<String, String> {
    let three = |text: &str, what: &str| -> Result<[f64; 3], String> { serde_json::from_str(text).map_err(|e| format!("Internal error: bad {what} ({e})")) };
    let (angles, about) = (three(angles, "angles")?, three(about, "point")?);
    let now = inlay_core::tilt::turned_about(&crate::triangles_of(triangles), &placed(placed_json)?, angles, about, stands)?;
    Ok(crate::to_json(&now))
}

/// [`model_angles`], its error in words.
fn angles_of(placed_json: &str) -> Result<String, String> {
    Ok(crate::to_json(&inlay_core::tilt::angles_of(&placed(placed_json)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One corner of a box 10 by 20 by 30 cut off: its box is what is asked.
    const PART: [f32; 18] = [0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 20.0, 0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 0.0, 30.0];
    const PLACED: &str = r#"{"id":1,"fingerprint":"0000000000000000000000000000000000000000000000000000000000000001","name":"corner","up":"+z","at":[5.0,5.0],"size":[10.0,20.0,30.0]}"#;

    #[test]
    fn a_part_is_turned_and_says_its_angles() {
        let read = |text: &str| -> serde_json::Value { serde_json::from_str(text).unwrap() };
        assert_eq!(read(&angles_of(PLACED).unwrap()), serde_json::json!([0.0, 0.0, 0.0]));
        // About its corner, by a quarter: another side up, and no tilt.
        let side = &read(&turned(&PART, PLACED, "[90, 0, 0]", "[5, 5, 0]", true).unwrap())["placed"];
        assert_eq!((&side["up"], side.get("tilt"), side.get("turn")), (&serde_json::json!("+y"), None, None));
        assert_eq!((&side["at"], &side["size"]), (&serde_json::json!([5.0, -25.0]), &serde_json::json!([10.0, 30.0, 20.0])));
        // By any angle: a tilt, said back by its angles, and turned back it is as it was.
        let now = read(&turned(&PART, PLACED, "[30, 20, 10]", "[5, 5, 0]", true).unwrap());
        let tilted = now["placed"].to_string();
        // The corner was put up from the bottom by what the rest reaches lower.
        let about = now["about"].to_string();
        assert!(now["about"][0] == 5.0 && now["about"][1] == 5.0 && (now["about"][2].as_f64().unwrap() - 10.0 * 20f64.to_radians().sin()).abs() < 1e-9, "{about}");
        assert_eq!((&read(&tilted)["tilt"], &read(&tilted)["turn"], &read(&tilted)["up"]), (&serde_json::json!([30.0, 20.0]), &serde_json::json!(10.0), &serde_json::json!("+z")));
        assert_eq!(read(&angles_of(&tilted).unwrap()), serde_json::json!([30.0, 20.0, 10.0]));
        assert_eq!(read(&turned(&PART, &tilted, "[0, 0, 0]", &about, true).unwrap()), serde_json::json!({ "placed": read(PLACED), "about": [5.0, 5.0, 0.0] }));
    }

    #[test]
    fn what_cannot_be_read_or_turned_is_said() {
        assert!(turned(&PART, PLACED, "[30, 20]", "[5, 5, 0]", true).unwrap_err().starts_with("Internal error: bad angles"));
        assert!(turned(&PART, PLACED, "[30, 20, 0]", "5", true).unwrap_err().starts_with("Internal error: bad point"));
        assert!(turned(&PART, "{}", "[30, 20, 0]", "[5, 5, 0]", true).unwrap_err().starts_with("Internal error: bad model"));
        assert_eq!(turned(&[], PLACED, "[30, 20, 0]", "[5, 5, 0]", true).unwrap_err(), "part \"corner\" has no triangles");
        assert!(angles_of("nonsense").unwrap_err().starts_with("Internal error"));
    }
}
