//! How the material is held, as `base` of the project file says it: `held`,
//! `bar`, `farEnd`, `lengthNotSaid` and `heldOn`, all left out on the bed.
//!
//! Nothing is said of what the jaws hold: the stock is the material between them.
//! A file from before version 32 said it (`inChuck`, `inFarChuck`), and counted the
//! bar's length and all that lies on it from its end in the chuck: it is made one of
//! these in [`super::between_the_jaws`].

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{HeldOn, Slanted};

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
/// its section, its low end in the chuck. The page's width is what of it is free:
/// from the chuck's jaws' tips, at X 0, to those of a second chuck, to the
/// tailstock or to its free end ([`super::Tips`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bar {
    pub shape: BarShape,
    /// What its far end was set up on; None where that is free. Where the
    /// machine has something else there now ([`super::FarEnd`]) no step is cut.
    pub far_end: Option<SetUpOn>,
    /// How long it is between the jaws is still to be said, whatever the page's
    /// width is: as of a board just put on the axis. No step is cut until then.
    pub length_not_said: bool,
    /// Which face of the chucks' jaws holds it, at both alike. Of no account
    /// where the machine says no jaws.
    pub held_on: HeldOn,
    /// Of a project as its bar lies at a slant ([`crate::turn::as_it_lies`])
    /// alone: the bar's own section, whose page and thickness are then those
    /// of the box round it. Never read from a file nor written.
    pub slanted: Option<Slanted>,
}

/// What a bar's far end is set up on, of what a machine may have there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetUpOn {
    Tailstock,
    /// In a second chuck like the first.
    Chuck,
}

impl SetUpOn {
    /// As a project's file says it.
    pub fn name(self) -> &'static str {
        match self {
            SetUpOn::Tailstock => "tailstock",
            SetUpOn::Chuck => "chuck",
        }
    }

    fn read(value: &Value) -> Result<SetUpOn, String> {
        match value.as_str() {
            Some("tailstock") => Ok(SetUpOn::Tailstock),
            Some("chuck") => Ok(SetUpOn::Chuck),
            _ => Err("what the bar's far end is set up on is \"tailstock\" or \"chuck\", and is left out where it is free".into()),
        }
    }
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
    far_end: Option<Value>,
    #[serde(default)]
    length_not_said: Option<Value>,
    #[serde(default)]
    held_on: Option<Value>,
    /// What a bar said before version 32, when its length counted what the jaws
    /// hold. None of it is read past: the same number would be another length, and
    /// all that lies on the bar in another place.
    #[serde(default)]
    in_chuck: Option<Value>,
    #[serde(default)]
    in_far_chuck: Option<Value>,
    #[serde(default)]
    tailstock: Option<Value>,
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
    far_end: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    length_not_said: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    held_on: Option<&'static str>,
}

impl TryFrom<HeldInFile> for Held {
    type Error = String;

    fn try_from(file: HeldInFile) -> Result<Held, String> {
        for (given, name) in [(&file.in_chuck, "inChuck"), (&file.in_far_chuck, "inFarChuck"), (&file.tailstock, "tailstock")] {
            if given.is_some() {
                return Err(format!("\"{name}\" is no longer said of a bar: its length is the material between the jaws, and \"farEnd\" says what its far end is set up on"));
            }
        }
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
                let far_end = file.far_end.as_ref().map(SetUpOn::read).transpose()?;
                let length_not_said = match &file.length_not_said {
                    None => false,
                    Some(not) => not.as_bool().ok_or("whether the bar's length between the jaws is not said is true or false")?,
                };
                let held_on = file.held_on.as_ref().map_or(Ok(HeldOn::default()), HeldOn::read)?;
                return Ok(Held::Axis(Bar { shape, far_end, length_not_said, held_on, slanted: None }));
            }
            Some(_) => return Err("the stock is held on the \"bed\" or on the \"axis\"".into()),
        }
        for (given, name) in [
            (&file.bar, "bar"),
            (&file.far_end, "farEnd"),
            (&file.length_not_said, "lengthNotSaid"),
            (&file.held_on, "heldOn"),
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
            Held::Bed => HeldOut { held: None, bar: None, far_end: None, length_not_said: None, held_on: None },
            Held::Axis(bar) => HeldOut {
                held: Some("axis"),
                bar: (bar.shape == BarShape::Round).then_some("round"),
                far_end: bar.far_end.map(SetUpOn::name),
                length_not_said: bar.length_not_said.then_some(true),
                held_on: (bar.held_on != HeldOn::Tip).then(|| bar.held_on.name()),
            },
        }
    }
}
