//! A step below one that turns the bar is built from that one's part: the page is asked
//! for it, and what was said by the box round the part is not kept once it comes.

use serde_json::{json, Value};

use super::scene::{far_off, part, step, turned, LOW};
use crate::{build_part_keep_of, build_parts_lacking_of, preview_part_now, stock_timeline_now, triangles_of, BuildParts, BUILD_PARTS};

/// The part as a file has it that draws it 30 degrees off the bar, and `project` with it
/// set straight, in a bar long enough for a neck to be cut past it.
fn askew(mut project: Value) -> (Value, Vec<f32>) {
    let (s, c) = 30f32.to_radians().sin_cos();
    let drawn: Vec<f32> = part().chunks(3).flat_map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]).collect();
    let ends = |points: &mut dyn Iterator<Item = f64>| points.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], v| [low.min(v), high.max(v)]);
    project["design"]["width"] = json!(60.0);
    let model = &mut project["design"]["models"][0];
    let size: Vec<f64> = (0..3).map(|k| ends(&mut drawn.iter().skip(k).step_by(3).map(|v| f64::from(*v)))).map(|[low, high]| high - low).collect();
    (model["size"], model["turn"], model["at"]) = (json!(size), json!(-30.0), json!([0.0, 0.0]));
    let own = inlay_core::parts::placed(&triangles_of(&drawn), &serde_json::from_value(model.clone()).unwrap());
    let along = |k: usize| ends(&mut own.triangles().iter().flatten().map(|p| p[k]));
    model["at"] = json!([LOW - along(0)[0], 7.0 - (along(1)[0] + along(1)[1]) / 2.0]);
    (project, drawn)
}

fn of_the_neck(warnings: &Value) -> Vec<String> {
    let lines = warnings.as_array().unwrap().iter().map(|line| line.as_str().unwrap().to_string());
    lines.filter(|line| line.contains("drives the bar")).collect()
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_step_below_one_that_turns_the_bar_waits_for_its_part_and_keeps_nothing_said_without_it() {
    for above_auto in [false, true] {
        BUILD_PARTS.with(|store| *store.borrow_mut() = BuildParts::default());
        let flat = step("flat", json!({ "type": "facing", "depth": 0.5, "aboveAuto": above_auto, "toolId": "t-endmill" }));
        let (project, drawn) = askew(turned(vec![far_off(), flat]));
        let text = project.to_string();
        // By itself and through the list.
        let own = || of_the_neck(&parsed(&preview_part_now(&text, "flat", "pocket").ok().unwrap().info())["built"]["warnings"]);
        let listed = || stock_timeline_now(&text).ok().map(|list| parsed(&list.info())).unwrap();
        assert_eq!(build_parts_lacking_of(&text, Some("flat")).unwrap(), "[1]");
        let by_the_box = own();
        assert!(by_the_box.len() == 1 && !by_the_box[0].contains(" at 28 mm "), "{by_the_box:?}");
        assert!(listed()["steps"][0]["errors"].as_array().unwrap().len() == 1);

        build_part_keep_of(&drawn, &project["design"]["models"][0].to_string()).unwrap();
        assert_eq!(build_parts_lacking_of(&text, Some("flat")).unwrap(), "[]");
        let by_the_part = own();
        assert!(by_the_part.len() == 1 && by_the_part[0].contains(" at 28 mm "), "{by_the_part:?}");
        let list = listed();
        assert_eq!(list["steps"][0]["errors"], json!([]));
        let said = of_the_neck(&list["files"][0]["built"]["warnings"]);
        assert!(said.len() == 1 && said[0].ends_with(&by_the_part[0]), "{said:?}");
    }
}
