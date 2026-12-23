//! The maps of a part for the slants its list cuts on, through the page's one
//! call: made with its own, named as lacking until they are kept, and one for
//! each angle to the thousandth of a degree.

use serde_json::{json, Value};

use crate::gate::scene::on_axis;
use crate::held::plate;
use crate::{model_map_of, model_maps_lacking_of, MODEL_MAPS};

/// The bar of the gate's scene with a facing at each of `angles`.
fn faced_at(angles: &[f64]) -> Value {
    let mut project = on_axis();
    let steps = angles.iter().flat_map(|to| {
        let step = |id: String, task: Value| json!({"id": id, "name": id, "material": "hardwood", "regionIds": [], "task": task});
        [step(format!("t{to}"), json!({"type": "turn", "to": to})), step(format!("f{to}"), json!({"type": "facing", "depth": 1.0, "toolId": "t-endmill"}))]
    });
    project["steps"] = steps.collect();
    project
}

fn lacking(project: &Value) -> String {
    model_maps_lacking_of(&project.to_string()).unwrap()
}

fn give(project: &Value) {
    model_map_of(&plate(60.0, 24.0, 20.0), &project["design"]["models"][0].to_string(), &project.to_string()).unwrap();
}

fn kept() -> usize {
    MODEL_MAPS.with(|maps| maps.borrow().len())
}

/// Two slants and an edge: three maps beside the part's own, in one call. A
/// slant a thousandth of a degree aside is another, and the part is named
/// again; back at the first nothing is lacking. If this fails, a slant is never
/// checked in the page, or against a map of another angle.
#[test]
fn the_maps_for_the_slants_are_kept_beside_the_parts_own() {
    let project = faced_at(&[30.0, 90.0, 210.0]);
    let keys = super::keys(&serde_json::from_value(project.clone()).unwrap());
    assert_eq!((keys.len(), keys[0].1.len()), (1, 3));
    assert_eq!(lacking(&project), "[1]");
    give(&project);
    assert_eq!((lacking(&project).as_str(), kept()), ("[]", 4));
    MODEL_MAPS.with(|maps| assert!(keys[0].1.iter().all(|key| maps.borrow().get(key).is_some())));

    let beside = faced_at(&[30.001, 90.0, 210.0]);
    let others = super::keys(&serde_json::from_value(beside.clone()).unwrap());
    let same: Vec<bool> = keys[0].1.iter().zip(&others[0].1).map(|(a, b)| a == b).collect();
    assert_eq!(same, [false, true, true]);
    assert_eq!(lacking(&beside), "[1]");
    give(&beside);
    assert_eq!((lacking(&beside).as_str(), kept()), ("[]", 5));
    assert_eq!(lacking(&project), "[]");
}
