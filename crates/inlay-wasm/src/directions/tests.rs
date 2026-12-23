//! What the page is given of a bar turned to any angle is what the core has,
//! and what is no angle or direction is refused in words.

use super::*;
use inlay_core::model::Triangle;
use inlay_core::axis::Held;
use inlay_core::turn::Lying;
use serde_json::{json, Value};

/// A wedge: a block 40 long, 20 deep and 6 high in front, its top sloping up
/// to the back by 30 degrees, so that it looks to the front and 330 brings it
/// up.
fn wedge() -> Vec<f32> {
    let high = 6.0 + 20.0 * 30f64.to_radians().tan();
    let ends = [[0.0, 0.0], [20.0, 0.0], [20.0, high], [0.0, 6.0]];
    let at = |x: f64, [y, z]: [f64; 2]| [x, y, z];
    let mut part: Vec<Triangle> = Vec::new();
    for (k, a) in ends.iter().enumerate() {
        let b = ends[(k + 1) % 4];
        part.push([at(0.0, *a), at(0.0, b), at(40.0, b)]);
        part.push([at(0.0, *a), at(40.0, b), at(40.0, *a)]);
    }
    for [i, j, k] in [[0, 1, 2], [0, 2, 3]] {
        part.push([at(40.0, ends[i]), at(40.0, ends[j]), at(40.0, ends[k])]);
        part.push([at(0.0, ends[i]), at(0.0, ends[k]), at(0.0, ends[j])]);
    }
    part.iter().flatten().flatten().map(|v| *v as f32).collect()
}

fn placed() -> String {
    let high = 6.0 + 20.0 * 30f64.to_radians().tan();
    json!({
        "id": 1, "fingerprint": "0".repeat(64), "name": "wedge", "up": "+z", "turn": 0, "at": [12, 9], "lift": 8, "size": [40, 20, high]
    })
    .to_string()
}

/// The project with turns of the core's tests, its material a bar 90 long and
/// `across` deep and thick, on the axis or on the bed, with no steps.
pub(crate) fn project(held: Value, across: [f64; 2]) -> Value {
    let text = include_str!("../../../inlay-core/tests/fixtures/project-v23-turns.json");
    let project = inlay_core::project::project_from_file_json(text).unwrap();
    let mut p = serde_json::to_value(&project).unwrap();
    for (key, value) in held.as_object().unwrap() {
        p["base"][key] = value.clone();
    }
    p["base"]["thickness"] = across[1].into();
    p["design"]["width"] = 90.0.into();
    p["design"]["height"] = across[0].into();
    p["design"]["scale"] = 1.0.into();
    p["design"]["mirror"] = false.into();
    p["steps"] = json!([]);
    p
}

pub(crate) fn rectangular() -> Value {
    project(json!({ "held": "axis" }), [44.0, 30.0])
}

pub(crate) fn round() -> Value {
    project(json!({ "held": "axis", "bar": "round" }), [44.0, 44.0])
}

#[test]
fn the_angle_that_brings_a_face_up_is_said_in_json() {
    let said = |angle: f64, direction: &str| -> Value { serde_json::from_str(&bringing_up(angle, direction).unwrap()).unwrap() };
    let (s, c) = 30f64.to_radians().sin_cos();
    assert_eq!(said(0.0, &format!("[0, {s}, {c}]")), json!({ "angle": 30, "there": false }));
    assert_eq!(said(390.0, &format!("[0, {s}, {c}]")), json!({ "angle": 30, "there": true }));
    let leans = said(0.0, "[1, 0, -1]");
    assert_eq!((&leans["nearest"], &leans["degreesOff"]), (&json!(180), &json!(45.0)));
    assert!(leans["refused"].as_str().unwrap().contains("Turned to 180° it comes nearest, and stays 45° off level."), "{leans}");
    // What is no direction or no angle.
    assert_eq!(bringing_up(0.0, "[1,0,0]").unwrap_err(), inlay_core::turn::brought_up::ALONG_THE_BAR);
    assert!(bringing_up(0.0, "[0,0,0]").unwrap_err().contains("has a length"));
    assert!(bringing_up(0.0, "[0,0]").unwrap_err().starts_with("Internal error: bad direction"));
    assert!(bringing_up(f64::NAN, "[0,0,1]").unwrap_err().starts_with("Internal error: bad angle"));
}

/// A value as JSON text says it, read as an answer is.
fn read_back(value: &impl serde::Serialize) -> Value {
    serde_json::from_str(&serde_json::to_string(value).unwrap()).unwrap()
}

/// The shapes the core finds, whole, on either bar, at a slant and at a quarter
/// angle; the slope brought up is a level there.
#[test]
fn the_shapes_of_an_angle_are_the_cores() {
    let part: PlacedModel = serde_json::from_str(&placed()).unwrap();
    for project in [rectangular(), round()] {
        let read: Project = serde_json::from_value(project.clone()).unwrap();
        let Held::Axis(bar) = &read.base.held else { panic!("on the axis") };
        let size = inlay_core::views::size_of(&read);
        for degrees in [330.0, 0.0, 90.0, 22.5] {
            let said: Value = serde_json::from_str(&features_of_angle(&wedge(), &placed(), "", &project.to_string(), degrees).unwrap()).unwrap();
            let angle = Angle::of(degrees).unwrap();
            let found = features_of_direction(&crate::triangles_of(&wedge()), None, &part, size, bar.shape, angle).unwrap();
            let shapes = said["shapes"].as_array().unwrap();
            assert_eq!(shapes.len(), found.shapes.len());
            for (s, f) in shapes.iter().zip(&found.shapes) {
                assert_eq!(s["feature"], read_back(&f.feature));
                assert_eq!(s["outer"], read_back(&f.region.outer));
                assert!(s["feature"]["key"].as_str().unwrap().starts_with(&format!("a{degrees}:")), "{s}");
            }
        }
        let said: Value = serde_json::from_str(&features_of_angle(&wedge(), &placed(), "", &project.to_string(), 330.0).unwrap()).unwrap();
        let outline = said["shapes"].as_array().unwrap().iter().find(|s| s["feature"]["kind"] == "outline").unwrap();
        // The slope brought up is flat, a level: its front, 9 across the bar and
        // 8 + 6 up it, is as far above the axis as half its place in front of it
        // and cos 30 of its place above.
        let top = outline["feature"]["areas"].as_array().unwrap().iter().map(|a| a["floor"].as_f64().unwrap()).fold(0.0, f64::max);
        let high = Lying::at(Angle::of(330.0).unwrap()).size(size, bar.shape)[2];
        let want = high / 2.0 + (size[1] / 2.0 - 9.0) / 2.0 + (14.0 - size[2] / 2.0) * 0.75f64.sqrt();
        assert!((top - want).abs() < 1e-5, "{top} is not {want}");
    }
}

/// On the bed, with no drawing, out of the bar and of no angle: refused in
/// words. Faces that cannot be read are left aside, in a note.
#[test]
fn where_no_bar_is_turned_it_is_refused() {
    let of = |project: &Value, degrees: f64| features_of_angle(&wedge(), &placed(), "", &project.to_string(), degrees);
    assert_eq!(of(&project(json!({}), [44.0, 30.0]), 30.0).unwrap_err(), ON_THE_BED);
    let mut undrawn = rectangular();
    undrawn.as_object_mut().unwrap().remove("design");
    assert!(of(&undrawn, 30.0).unwrap_err().starts_with("The project has no drawing, so the bar's size is not known"));
    assert!(of(&project(json!({ "held": "axis" }), [44.0, 16.0]), 30.0).unwrap_err().starts_with("\"wedge\" does not stand inside the bar"));
    assert!(of(&rectangular(), f64::INFINITY).unwrap_err().starts_with("Internal error: bad angle"));
    assert!(features_of_angle(&wedge(), "{}", "", &rectangular().to_string(), 30.0).unwrap_err().starts_with("Internal error: bad model data"));
    let noted: Value = serde_json::from_str(&features_of_angle(&wedge(), &placed(), "[{", &rectangular().to_string(), 30.0).unwrap()).unwrap();
    assert!(noted["notes"][0].as_str().unwrap().starts_with("The part's faces could not be read"), "{noted}");
}
