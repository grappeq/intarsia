//! A project file's lathe profiles without the neck they held up to version 34.

use serde_json::Value;

/// Version 34 to 35. A lathe profile holds no `neck`: at a held far end it leaves a stem as at
/// its part's low end, and parting off there is a step of its own ([`crate::build::PartOff`]).
/// The `neck` of every lathe profile goes, one on picked faces and a suppressed one too, and
/// nothing else changes: the neck of a parting off stays. The profile then leaves no less on the
/// bar than with a neck of the default; one that was typed thicker than half the part beside it
/// may have left more. The version is raised so that an
/// older app does not cut a neck of its default where none is said.
pub(crate) fn without_neck(mut file: Value) -> Result<Value, String> {
    let steps = file.pointer_mut("/project/steps").and_then(Value::as_array_mut);
    for task in steps.into_iter().flatten().filter_map(|step| step.get_mut("task")).filter_map(Value::as_object_mut) {
        if task.get("type").and_then(Value::as_str) == Some("lathe") {
            task.remove("neck");
        }
    }
    file["formatVersion"] = 35.into();
    Ok(file)
}
