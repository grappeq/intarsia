//! The grooves of a part on the 4th axis, for the page to have them picked: worked out in
//! `inlay_core::build::listed`; this only says it in JSON.

use inlay_core::project::Project;
use wasm_bindgen::prelude::*;

/// The grooves of the project's part `model`, whose file has `triangles`, nine numbers each, at the
/// size it is placed at: `{ grooves: [{ at: [x, y, z], from, to, length, width, depth, alike }],
/// of, cannot: [{ from, to, why }], threads }`. `at` is a point of the groove's middle in the axes of the
/// model's file, what a step's `task.picked` holds of it; `from` and `to` where it lies along the
/// bar, counted from the part's low end; `alike` the number of its kind, from 0: any grooves of one
/// number are cut in one step. `of` has for each triangle the groove it is of, counted from 1, or 0
/// for none. `cannot` is the hollows that are not cut, in the same count, `why` in words. Lengths
/// are mm.
///
/// `threads` is the threads drawn on the part: `[{ at: [x, y, z], grooves, from, to, lead, pitch,
/// starts, hand, root, crest, name }]`. `grooves` has the places in the list above, from 0, of the
/// grooves that are its starts, and `at` is the point of the first of them, what a thread's
/// `task.drawn` holds; that of any other picks the thread too. `from` and `to` are where its crests
/// begin and end, `hand` "right" or "left", `root` and `crest` how thick it is there, and `name` the table's
/// thread that it is, as "M6×1", or null.
///
/// A part the step would refuse is refused in the step's words.
#[wasm_bindgen(js_name = modelGrooves)]
pub fn model_grooves(triangles: &[f32], project_json: &str, model: u32) -> Result<String, JsError> {
    grooves(triangles, project_json, model).map_err(|e| JsError::new(&e))
}

/// [`model_grooves`], its error in words.
pub(crate) fn grooves(triangles: &[f32], project_json: &str, model: u32) -> Result<String, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    Ok(crate::to_json(&inlay_core::build::listed::listed(&project, model, &crate::triangles_of(triangles))?))
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    /// A bar 10 across and 20 long with one straight groove along it, 1 deep.
    fn grooved() -> Vec<f32> {
        // Round the bar: a place each 5 degrees, and the groove's two walls.
        let floor = (-2..=2).map(|k| (4.0, k));
        let ring: Vec<[f32; 2]> = floor.chain((2..=70).map(|k| (5.0, k))).map(|(r, k)| (r, (k as f32 * 5.0).to_radians())).map(|(r, a)| [r * a.cos(), r * a.sin()]).collect();
        let mut out = Vec::new();
        for (k, [y, z]) in ring.iter().enumerate() {
            let [v, w] = ring[(k + 1) % ring.len()];
            out.extend([0.0, *y, *z, 20.0, v, w, 20.0, *y, *z, 0.0, *y, *z, 0.0, v, w, 20.0, v, w]);
            out.extend([0.0, 0.0, 0.0, 0.0, v, w, 0.0, *y, *z, 20.0, 0.0, 0.0, 20.0, *y, *z, 20.0, v, w]);
        }
        out
    }

    #[test]
    fn the_grooves_of_a_part_are_said_in_json() {
        let part = grooved();
        let mut project = crate::gate::scene::on_axis();
        let [deep, thick] = [&project["design"]["height"], &project["base"]["thickness"]].map(|v| v.as_f64().unwrap());
        let low = |k: usize| part.iter().skip(k).step_by(3).fold(0.0f64, |low, v| low.min(f64::from(*v)));
        let high = |k: usize| part.iter().skip(k).step_by(3).fold(0.0f64, |high, v| high.max(f64::from(*v)));
        project["design"]["models"] = json!([{
            "id": 4, "fingerprint": "0".repeat(64), "name": "bar", "up": "+z", "turn": 0, "at": [3.0, deep / 2.0 + low(1)], "lift": thick / 2.0 + low(2),
            "size": [20.0, high(1) - low(1), high(2) - low(2)]
        }]);
        let said: Value = serde_json::from_str(&grooves(&part, &project.to_string(), 4).unwrap()).unwrap();
        let names = |value: &Value| value.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&said), ["cannot", "grooves", "of", "threads"]);
        assert_eq!((&said["cannot"], &said["threads"]), (&json!([]), &json!([])));
        assert_eq!(said["of"].as_array().unwrap().len(), part.len() / 9);
        let [groove] = &said["grooves"].as_array().unwrap()[..] else { panic!("{said}") };
        assert_eq!(names(groove), ["alike", "at", "depth", "from", "length", "to", "width"]);
        let near = |value: &Value, to: f64| (value.as_f64().unwrap() - to).abs() < 0.13;
        assert!(near(&groove["at"][0], 10.0) && near(&groove["at"][1], 4.0) && near(&groove["at"][2], 0.0), "{groove}");
        assert!(near(&groove["from"], 0.0) && near(&groove["to"], 20.0) && near(&groove["depth"], 1.0) && groove["alike"] == 0, "{groove}");
        assert!(grooves(&part, &project.to_string(), 5).unwrap_err().starts_with("The part of this step is not in the drawing"));
    }
}
