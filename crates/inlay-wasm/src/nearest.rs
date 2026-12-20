//! The face of the material nearest a direction, and the turn by hand that
//! brings it up, for "Bring this face up": worked out in
//! `inlay_core::turn::nearest`; this only says it in JSON.

use inlay_core::turn::Lie;
use wasm_bindgen::prelude::*;

/// For the material lying as `rotation` (a `StepSide`'s `rotation`, row by
/// row, as JSON: `[[1,0,0],[0,1,0],[0,0,1]]` for the first lie) and a
/// direction `direction` in the material as it first lay, `[x, y, z]` as
/// JSON (a part's face's normal, pointing out of the part): the nearest face
/// of the material, as `Nearest` JSON:
/// `{ face, degreesOff, turn: null | { moves: [{ about, angle, words }], ends } }`.
/// `face` is the face as the material first lay (`top`, `bottom`, `front`,
/// `back`, `left`, `right`); `degreesOff` how far the direction is off it, to
/// a thousandth, 0 for a face square to the material; `turn` the turn by
/// hand that brings that face up from the lie given, its fewest moves (one)
/// as the file writes them and in the operator's words, and where the
/// material ends up ("Up: ... At the front: ..."), null where it is up
/// already. A direction midway between faces goes to the first of top,
/// bottom, front, right, back, left. Refusing a sloped face is the page's.
#[wasm_bindgen(js_name = nearestFace)]
pub fn nearest_face(rotation: &str, direction: &str) -> Result<String, JsError> {
    nearest(rotation, direction).map_err(|e| JsError::new(&e))
}

/// [`nearest_face`], its error in words.
pub(crate) fn nearest(rotation: &str, direction: &str) -> Result<String, String> {
    let m: [[i8; 3]; 3] =
        serde_json::from_str(rotation).map_err(|e| format!("Internal error: bad rotation ({e})"))?;
    let lie = Lie::of_rotation(m).ok_or("Internal error: the rotation is not one of the 24 ways the material can lie")?;
    let d: [f64; 3] =
        serde_json::from_str(direction).map_err(|e| format!("Internal error: bad direction ({e})"))?;
    let found = inlay_core::turn::nearest::nearest(lie, d)?;
    Ok(serde_json::to_string(&found).expect("the nearest face always serializes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "[[1,0,0],[0,1,0],[0,0,1]]";

    #[test]
    fn a_direction_finds_the_nearest_face_and_the_turn_that_brings_it_up() {
        let said: serde_json::Value = serde_json::from_str(&nearest(FIRST, "[0, -1, 0]").unwrap()).unwrap();
        assert_eq!(said["face"], "front");
        assert_eq!(said["degreesOff"], 0.0);
        assert_eq!(said["turn"]["moves"], serde_json::json!([{ "about": "x", "angle": 270, "words": "Tip it away: the front edge comes up." }]));
        assert_eq!(said["turn"]["ends"], "Up: the front edge. At the front: the face first underneath.");
        // At 30 degrees off the right edge, towards the top.
        let (s, c) = (30f64.to_radians().sin(), 30f64.to_radians().cos());
        let said: serde_json::Value = serde_json::from_str(&nearest(FIRST, &format!("[{c}, 0, {s}]")).unwrap()).unwrap();
        assert_eq!((said["face"].as_str(), said["degreesOff"].as_f64()), (Some("right"), Some(30.0)));
        // The face up already: no turn.
        let said: serde_json::Value = serde_json::from_str(&nearest(FIRST, "[0, 0, 2]").unwrap()).unwrap();
        assert_eq!(said["face"], "top");
        assert!(said["turn"].is_null(), "{said}");
    }

    #[test]
    fn what_is_not_a_lie_nor_a_direction_is_refused() {
        assert!(nearest("[[1,0,0],[0,1,0],[0,0,-1]]", "[0,0,1]").unwrap_err().contains("not one of the 24"));
        assert!(nearest("nonsense", "[0,0,1]").unwrap_err().starts_with("Internal error"));
        assert!(nearest(FIRST, "[0,0]").unwrap_err().starts_with("Internal error"));
        assert!(nearest(FIRST, "[0,0,0]").unwrap_err().contains("has a length"));
    }
}
