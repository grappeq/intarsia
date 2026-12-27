//! What a project file with a bar on the 4th axis from before version 32 becomes
//! in it: the bar's length is the material between the jaws, and all that lies
//! along it counts from the first chuck's jaws' tips.
//!
//! Until then the page was as wide as the whole bar, and said how much of it each
//! chuck held (`base.inChuck` and, of a second one, `base.inFarChuck`): every place
//! along it counted from its end inside the chuck. Both are taken off here, so
//! that every cut stays where it was on the bar.

use serde_json::{Map, Value};

use super::grips::takes_in;
use super::refused::SAME;
use super::{said, FarEnd, HeldOn, MachineAxis, Module, SaidJaws, SetUpOn};

/// Version 31 to 32. A bar's width loses what its chucks hold, its shapes, the
/// areas its parts' outlines keep and its parts move by it, and what its far end
/// is set up on (`base.farEnd`) takes the place of `tailstock` and `inFarChuck`.
///
/// Where what a chuck holds is not said, or what is said cannot be, how long the
/// bar is between the jaws is not known: what is known is taken off all the same,
/// and `base.lengthNotSaid` keeps every step from being cut, as each was refused
/// before. A bar that no version read is refused still.
///
/// Nothing else in a project holds a place along the bar: tabs are places along an
/// outline, a turned stretch counts from its part's low end, a step's typed and
/// kept heights are heights, and the stock's origin is one of its points by name.
/// A stock on the bed is left as it is.
pub fn between_the_jaws(mut file: Value) -> Result<Value, String> {
    if file.pointer("/project/base/held").and_then(Value::as_str) == Some("axis") {
        let was = Was::of(&file)?;
        if let Some(design) = file.pointer_mut("/project/design").and_then(Value::as_object_mut) {
            was.lay(design);
        }
        if let Some(base) = file.pointer_mut("/project/base").and_then(Value::as_object_mut) {
            was.say(base);
        }
    }
    file["formatVersion"] = 32.into();
    Ok(file)
}

/// How the bar was said to be held.
struct Was {
    /// What of its length is not free, mm: in the first chuck, and at its far end.
    near: f64,
    far: f64,
    far_end: Option<SetUpOn>,
    not_said: bool,
}

/// `mm` with `by` taken off, without the last digits that leaves; itself where nothing
/// is taken off.
fn less(mm: f64, by: f64) -> f64 {
    if by == 0.0 { mm } else { ((mm - by) * 1e12).round() / 1e12 + 0.0 }
}

/// The length `key` of `base`, None where it is not said.
fn length(base: &Value, key: &str, whose: &str) -> Result<Option<f64>, String> {
    let Some(value) = base.get(key).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let mm = value.as_f64().ok_or(format!("how much of the bar is in {whose} is a number of mm"))?;
    if mm < 0.0 {
        return Err(format!("how much of the bar is in {whose} must be 0 mm or more"));
    }
    Ok(Some(mm))
}

impl Was {
    fn of(file: &Value) -> Result<Was, String> {
        let base = &file["project"]["base"];
        let in_chuck = length(base, "inChuck", "the chuck")?;
        let in_far_chuck = length(base, "inFarChuck", "the second chuck")?;
        let held = match base.get("tailstock").filter(|on| !on.is_null()) {
            None => false,
            Some(on) => on.as_bool().ok_or("whether the bar's free end is on the tailstock is true or false")?,
        };
        let held_on = base.get("heldOn").filter(|on| !on.is_null()).map_or(Ok(HeldOn::default()), HeldOn::read)?;
        let axis = file.pointer("/project/machine/axis").filter(|axis| !axis.is_null());
        let axis = axis.map_or(Ok(MachineAxis::default()), |axis| MachineAxis::try_from(axis.clone()))?;

        let has = axis.far_end.unwrap_or(Module::AIR.far_end);
        let two = held && has == FarEnd::Chuck;
        let (near, mut far) = (in_chuck.unwrap_or(0.0), in_far_chuck.unwrap_or(0.0));
        // Said of a second chuck and of a free far end at once: it was never cut, and
        // where the jaws are is not known.
        let contradicts = in_far_chuck.is_some() && !held;
        let mut not_said = in_chuck.is_none() || (two && in_far_chuck.is_none()) || contradicts;

        // The most the jaws take in: reversed the bar's end stands on a step, and a
        // bar said to be further in was not cut.
        let takes = SaidJaws::of(axis.jaws).and_then(|jaws| takes_in(&jaws, held_on));
        let further = |holds: f64| held_on != HeldOn::Tip && takes.is_some_and(|most| holds > most + SAME);
        not_said |= further(near) || (two && further(far));

        if let Some(long) = placed_length(file) {
            if near >= long && in_chuck.is_some() {
                return Err(format!("{} mm of the bar are in the chuck and the bar is {} mm long: nothing of it sticks out to be cut", said(near), said(long)));
            }
            let longest = axis.longest_bar.unwrap_or(Module::AIR.longest_bar);
            if long > longest + SAME {
                return Err(format!("the bar is {} mm long, and the 4th axis takes one of {} mm at most", said(long), said(longest)));
            }
            if near + far > long - SAME {
                if two {
                    return Err(format!(
                        "{} mm of the bar are in the chuck and {} mm in the second chuck, and the bar is {} mm long: nothing of it is left between them to be cut",
                        said(near),
                        said(far),
                        said(long)
                    ));
                }
                // Where the machine had no second chuck the project was read, and no
                // step of it cut.
                (far, not_said) = (0.0, true);
            }
            // What the jaws take in counts towards the longest bar now, whatever was
            // said to be in them: the file is opened, and asks for the length.
            let jaws = takes.unwrap_or(0.0) * if two { 2.0 } else { 1.0 };
            not_said |= long - near - far + jaws > longest + SAME;
        }
        let far_end = match (in_far_chuck.is_some() || two, held) {
            (true, _) => Some(SetUpOn::Chuck),
            (false, true) => Some(SetUpOn::Tailstock),
            (false, false) => None,
        };
        Ok(Was { near, far, far_end, not_said })
    }

    /// The bar's part of the project as it is said now.
    fn say(&self, base: &mut Map<String, Value>) {
        for gone in ["inChuck", "inFarChuck", "tailstock"] {
            base.remove(gone);
        }
        if let Some(on) = self.far_end {
            base.insert("farEnd".into(), on.name().into());
        }
        if self.not_said {
            base.insert("lengthNotSaid".into(), true.into());
        }
    }

    /// The drawing with X 0 at the first chuck's jaws' tips. A part lies in mm of
    /// the stock. A shape is kept in the drawing's own units, and laid mirrored it
    /// is counted from the page's far side ([`crate::project::Design::placed_size`]
    /// less it): it stays where it was on the bar by what is taken off there.
    fn lay(&self, design: &mut Map<String, Value>) {
        let scale = scale_of(design.get("scale"));
        let Some(width) = design.get("width").and_then(Value::as_f64) else { return };
        design.insert("width".into(), less(width, (self.near + self.far) / scale).into());
        let mirrored = design.get("mirror").and_then(Value::as_bool).unwrap_or(false);
        let by = if mirrored { self.far } else { self.near } / scale;
        let list = |of: Option<&mut Value>, each: &mut dyn FnMut(&mut Value)| {
            of.and_then(Value::as_array_mut).into_iter().flatten().for_each(each);
        };
        let ring = |ring: &mut Value| list(Some(ring), &mut |point| along(point, by));
        let outlines = |of: &mut Value| {
            if let Some(outer) = of.get_mut("outer") {
                ring(outer);
            }
            list(of.get_mut("holes"), &mut |hole| ring(hole));
        };
        list(design.get_mut("regions"), &mut |region| {
            outlines(region);
            list(region.pointer_mut("/feature/areas"), &mut |area| outlines(area));
        });
        list(design.get_mut("models"), &mut |model| {
            if let Some(at) = model.get_mut("at") {
                along(at, self.near);
            }
        });
    }
}

/// Takes `by` off the X of `point`.
fn along(point: &mut Value, by: f64) {
    if let Some(x) = point.get_mut(0) {
        if let Some(was) = x.as_f64() {
            *x = less(was, by).into();
        }
    }
}

/// What a drawing is scaled by; 1 for what the project is refused for as it is read.
fn scale_of(said: Option<&Value>) -> f64 {
    said.and_then(Value::as_f64).filter(|scale| scale.is_finite() && *scale > 0.0).unwrap_or(1.0)
}

/// How long the whole bar was, mm. None with no drawing.
fn placed_length(file: &Value) -> Option<f64> {
    let design = file.pointer("/project/design")?;
    Some(design.get("width")?.as_f64()? * scale_of(design.get("scale")))
}
