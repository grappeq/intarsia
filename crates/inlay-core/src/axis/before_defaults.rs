//! What a project file from before the module's measured defaults (version 28
//! and lower) becomes in version 29.

use serde_json::{json, Value};

/// What was read then where a file says nothing of it, mm.
const JAWS_FACE: f64 = 44.0;
const TAILSTOCK_DIAMETER: f64 = 70.0;

/// Version 28 to 29. A size left out of `machine.axis` is read as measured on
/// one Carvera Air: the jaws' face and the tailstock's body as other numbers
/// than before, and the jaws, which had no default, as a jaw.
///
/// A step on the axis was cut only where the file said how far its chuck
/// reaches as it turns: the jaws' steps, or a sweep. Such a file is held to the
/// numbers it was read by: `jaws` is written as `none` where it says none, since
/// the default jaw is lower along its steps than the one cylinder of its sweep,
/// and the other two as they were. Every other file cut nothing on the axis,
/// says nothing here, and is left as it is.
pub fn measured_defaults(mut file: Value) -> Result<Value, String> {
    if let Some(axis) = file.pointer_mut("/project/machine/axis").and_then(Value::as_object_mut) {
        let says = |key: &str| axis.get(key).is_some_and(|value| !value.is_null());
        if ["jaws", "chuckDiameter", "farChuckDiameter"].into_iter().any(says) {
            for (key, was) in [("jaws", json!("none")), ("jawsFace", json!(JAWS_FACE)), ("tailstockDiameter", json!(TAILSTOCK_DIAMETER))] {
                if axis.get(key).is_none_or(Value::is_null) {
                    axis.insert(key.into(), was);
                }
            }
        }
    }
    file["formatVersion"] = 29.into();
    Ok(file)
}
