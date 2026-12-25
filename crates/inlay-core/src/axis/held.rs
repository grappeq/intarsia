//! How the material is held, as `base` of the project file says it: `held`,
//! `bar`, `inChuck`, `tailstock`, `inFarChuck`, `heldOn` and `jawsChecked`, all
//! left out on the bed.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{HeldOn, Readings, Slanted};

/// How the material is held: flat on the bed, as every project before
/// version 25 has it, or as a bar on the 4th axis.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "HeldInFile", into = "HeldOut")]
pub enum Held {
    #[default]
    Bed,
    Axis(Bar),
}

/// A bar on the 4th axis. It lies along X, the axis through the middle of
/// its section, its low end in the chuck. Its length is the page's width.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bar {
    pub shape: BarShape,
    /// How much of the bar is in the chuck's jaws, mm, from its low end in
    /// X. None where the file does not say it: it has no default, since
    /// where a file's X lies on the bar is worked out from it.
    pub in_chuck: Option<f64>,
    /// The bar's far end is held by what the machine has there: its tailstock,
    /// or a second chuck ([`super::FarEnd`]).
    pub tailstock: bool,
    /// How much of the bar is in the second chuck's jaws, mm, from its high
    /// end in X. None where the file does not say it: it has no default. Said
    /// where the far end is not in a second chuck, it refuses the steps.
    pub in_far_chuck: Option<f64>,
    /// Which face of the chucks' jaws holds it, at both alike. Of no account
    /// where the machine says no jaws.
    pub held_on: HeldOn,
    /// What a caliper read across the jaws set on it, as it was ticked: it
    /// counts while it is what is worked out of them now
    /// ([`super::Set::readings`]), and refuses the steps otherwise.
    pub jaws_checked: Option<Readings>,
    /// Of a project as its bar lies at a slant ([`crate::turn::as_it_lies`])
    /// alone: the bar's own section, whose page and thickness are then those
    /// of the box round it. Never read from a file nor written.
    pub slanted: Option<Slanted>,
}

/// The section of a bar on the 4th axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarShape {
    /// As deep as the page and as thick as `base.thickness`.
    #[default]
    Rectangular,
    /// Its diameter is `base.thickness`, and its page is as deep.
    Round,
}

impl Held {
    /// The bar, where the material is held on the 4th axis.
    pub fn bar(&self) -> Option<&Bar> {
        match self {
            Held::Bed => None,
            Held::Axis(bar) => Some(bar),
        }
    }

    pub(crate) fn bar_mut(&mut self) -> Option<&mut Bar> {
        match self {
            Held::Bed => None,
            Held::Axis(bar) => Some(bar),
        }
    }

    pub fn on_axis(&self) -> bool {
        self.bar().is_some()
    }
}

/// The fields as a file or the page may give them, before what they cannot
/// be is refused in words. `null` is a field left out.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeldInFile {
    #[serde(default)]
    held: Option<Value>,
    #[serde(default)]
    bar: Option<Value>,
    #[serde(default)]
    in_chuck: Option<Value>,
    #[serde(default)]
    tailstock: Option<Value>,
    #[serde(default)]
    in_far_chuck: Option<Value>,
    #[serde(default)]
    held_on: Option<Value>,
    #[serde(default)]
    jaws_checked: Option<Value>,
}

/// The fields as they are written.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HeldOut {
    #[serde(skip_serializing_if = "Option::is_none")]
    held: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bar: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    in_chuck: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tailstock: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    in_far_chuck: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    held_on: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jaws_checked: Option<Vec<f64>>,
}

impl TryFrom<HeldInFile> for Held {
    type Error = String;

    fn try_from(file: HeldInFile) -> Result<Held, String> {
        match &file.held {
            None => {}
            Some(Value::String(held)) if held == "bed" => {}
            Some(Value::String(held)) if held == "axis" => {
                let shape = match &file.bar {
                    None => BarShape::Rectangular,
                    Some(Value::String(bar)) if bar == "rectangular" => BarShape::Rectangular,
                    Some(Value::String(bar)) if bar == "round" => BarShape::Round,
                    Some(_) => return Err("a bar on the 4th axis is \"round\" or \"rectangular\"".into()),
                };
                let in_chuck = match &file.in_chuck {
                    None => None,
                    Some(length) => Some(length.as_f64().ok_or("how much of the bar is in the chuck is a number of mm")?),
                };
                let tailstock = match &file.tailstock {
                    None => false,
                    Some(on) => on.as_bool().ok_or("whether the bar's free end is on the tailstock is true or false")?,
                };
                let in_far_chuck = match &file.in_far_chuck {
                    None => None,
                    Some(length) => Some(length.as_f64().ok_or("how much of the bar is in the second chuck is a number of mm")?),
                };
                let held_on = file.held_on.as_ref().map_or(Ok(HeldOn::default()), HeldOn::read)?;
                let jaws_checked = file.jaws_checked.as_ref().map(Readings::read).transpose()?;
                return Ok(Held::Axis(Bar { shape, in_chuck, tailstock, in_far_chuck, held_on, jaws_checked, slanted: None }));
            }
            Some(_) => return Err("the stock is held on the \"bed\" or on the \"axis\"".into()),
        }
        for (given, name) in [
            (&file.bar, "bar"),
            (&file.in_chuck, "inChuck"),
            (&file.tailstock, "tailstock"),
            (&file.in_far_chuck, "inFarChuck"),
            (&file.held_on, "heldOn"),
            (&file.jaws_checked, "jawsChecked"),
        ] {
            if given.is_some() {
                return Err(format!("the stock is held on the bed: \"{name}\" is said of a bar on the 4th axis alone"));
            }
        }
        Ok(Held::Bed)
    }
}

impl From<Held> for HeldOut {
    fn from(held: Held) -> HeldOut {
        match held {
            Held::Bed => HeldOut { held: None, bar: None, in_chuck: None, tailstock: None, in_far_chuck: None, held_on: None, jaws_checked: None },
            Held::Axis(bar) => HeldOut {
                held: Some("axis"),
                bar: (bar.shape == BarShape::Round).then_some("round"),
                in_chuck: bar.in_chuck,
                tailstock: bar.tailstock.then_some(true),
                in_far_chuck: bar.in_far_chuck,
                held_on: (bar.held_on != HeldOn::Tip).then(|| bar.held_on.name()),
                jaws_checked: bar.jaws_checked.map(|readings| readings.list().to_vec()),
            },
        }
    }
}
