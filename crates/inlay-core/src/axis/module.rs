//! The sizes of the machine's 4th-axis module: as the project file holds
//! them (`machine.axis`), and as they are read, with the defaults of the
//! Carvera Air's module where the file says none.

use serde::{Deserialize, Serialize};

use crate::project::Project;

/// The module as the file has it. A size left out is None, and is written
/// back left out: it has the default of [`Module`], which nobody has
/// measured, and a size that was typed is told from it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MachineAxis {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jaws_face: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chuck_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tailstock_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longest_bar: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widest_bar: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub a_sign: Option<i8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_rate: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_below_top: Option<f64>,
}

/// The module's sizes, each as the machine has it or its default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Module {
    /// How far the face of the chuck's jaws stands from X0, the
    /// Controller's own point by the headstock, mm.
    pub jaws_face: f64,
    /// How wide the chuck and its jaws sweep as they turn, mm.
    pub chuck_diameter: f64,
    /// How wide the tailstock's body is, mm.
    pub tailstock_diameter: f64,
    /// The longest bar the module takes, mm.
    pub longest_bar: f64,
    /// The largest bar across that it takes, mm.
    pub widest_bar: f64,
    /// How much is kept between the tool and the chuck or the tailstock, mm.
    pub clearance: f64,
    /// The sign of the A that brings the back face up: 1 where that is
    /// `A90`, -1 where it is `A-90`.
    pub a_sign: i8,
    /// How fast A turns, degrees a minute.
    pub turn_rate: f64,
    /// How far the axis lies below the top of Z's travel, mm. It has no
    /// default: None until it is typed.
    pub axis_below_top: Option<f64>,
}

impl Module {
    /// The Carvera Air's module: the Controller's drawing and the maker's
    /// own limits, none of them measured.
    pub const AIR: Module = Module {
        jaws_face: 44.0,
        chuck_diameter: 50.0,
        tailstock_diameter: 70.0,
        longest_bar: 200.0,
        widest_bar: 92.0,
        clearance: 2.0,
        a_sign: 1,
        turn_rate: 1800.0,
        axis_below_top: None,
    };
}

/// The sizes of the module of the project's machine: each as `machine.axis`
/// has it, and the Carvera Air's where that says none. The one place that
/// answers them.
pub fn module_of(project: &Project) -> Module {
    let axis = project.machine.axis.unwrap_or_default();
    let air = Module::AIR;
    Module {
        jaws_face: axis.jaws_face.unwrap_or(air.jaws_face),
        chuck_diameter: axis.chuck_diameter.unwrap_or(air.chuck_diameter),
        tailstock_diameter: axis.tailstock_diameter.unwrap_or(air.tailstock_diameter),
        longest_bar: axis.longest_bar.unwrap_or(air.longest_bar),
        widest_bar: axis.widest_bar.unwrap_or(air.widest_bar),
        clearance: axis.clearance.unwrap_or(air.clearance),
        a_sign: axis.a_sign.unwrap_or(air.a_sign),
        turn_rate: axis.turn_rate.unwrap_or(air.turn_rate),
        axis_below_top: axis.axis_below_top,
    }
}

impl MachineAxis {
    /// The most a length of the module may be, mm: far past any desktop
    /// machine.
    pub const MOST_LENGTH: f64 = 1000.0;
    /// The most A may be said to turn at, degrees a minute.
    pub const MOST_TURN_RATE: f64 = 100_000.0;

    pub(super) fn validate(&self) -> Result<(), String> {
        let (length, rate) = (MachineAxis::MOST_LENGTH, MachineAxis::MOST_TURN_RATE);
        for (value, most, unit, what) in [
            (self.jaws_face, length, "mm", "how far the jaws' face stands from X0"),
            (self.chuck_diameter, length, "mm", "how wide the chuck and its jaws sweep"),
            (self.tailstock_diameter, length, "mm", "how wide the tailstock is"),
            (self.longest_bar, length, "mm", "the longest bar"),
            (self.widest_bar, length, "mm", "the largest bar across"),
            (self.clearance, length, "mm", "how much is kept off the chuck and the tailstock"),
            (self.turn_rate, rate, "degrees a minute", "how fast A turns"),
            (self.axis_below_top, length, "mm", "how far the axis lies below the top of Z"),
        ] {
            if value.is_some_and(|v| !(v.is_finite() && v > 0.0 && v <= most)) {
                return Err(format!("the 4th axis: {what} must be greater than 0 and at most {most} {unit}"));
            }
        }
        if self.a_sign.is_some_and(|sign| sign != 1 && sign != -1) {
            return Err("the 4th axis: the sign of the A that brings the back face up is 1 or -1".into());
        }
        Ok(())
    }
}
