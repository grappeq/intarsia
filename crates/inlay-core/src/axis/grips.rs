//! How far the jaws of each chuck reach over the bar past their tips: how much of
//! it they take in, worked out from the jaws and the way they hold it, since the
//! project says nothing of what they hold.
//!
//! The usual way in the bar goes to the chuck's face, and reversed to the step
//! its end stands on. It is no stock: a picture draws it as the bar's held ends,
//! and it is counted where the machine is asked how long a bar it takes.

use serde::Serialize;

use super::{module_of, FarEnd, HeldOn, Jaws, Tips};
use crate::project::Project;

/// How much of a bar each chuck's jaws take in past their tips, mm. None where
/// the bar is in no such chuck, and where it is not known: the machine says its
/// chucks have no jaws, or they have no such face as is said to hold the bar.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JawsGrip {
    pub chuck: Option<f64>,
    pub second_chuck: Option<f64>,
}

impl JawsGrip {
    /// Of the bar of `project`: nothing on the bed.
    pub fn of(project: &Project) -> JawsGrip {
        let Some((bar, tips)) = project.base.held.bar().zip(Tips::of(project)) else {
            return JawsGrip::default();
        };
        let each = module_of(project).jaws.and_then(|jaws| takes_in(&jaws, bar.held_on));
        JawsGrip { chuck: each, second_chuck: each.filter(|_| tips.far_end() == FarEnd::Chuck) }
    }

    /// What both take in together, mm: nothing of what is not known.
    pub(super) fn both(&self) -> f64 {
        self.chuck.unwrap_or(0.0) + self.second_chuck.unwrap_or(0.0)
    }
}

/// How much of a bar `jaws` take in from their tips where `on` holds it, mm, to
/// the thousandth. None where the jaw has no such face.
pub(super) fn takes_in(jaws: &Jaws, on: HeldOn) -> Option<f64> {
    let long = jaws.steps()[0].out;
    let before = jaws.before(on)?;
    let behind = if before == 0 { 0.0 } else { jaws.steps()[before].out };
    Some(((long - behind) * 1000.0).round() / 1000.0)
}
