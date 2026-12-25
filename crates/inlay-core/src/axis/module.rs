//! The sizes of the machine's 4th-axis module: as the project file holds
//! them (`machine.axis`), and as they are read, with the defaults of the
//! Carvera Air's module where the file says none.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{FarEnd, Jaws, SaidJaws};
use crate::project::Project;

/// The module as the file has it. A size left out is None, and is written
/// back left out: it has the default of [`Module::AIR`], and a size that was
/// typed is told from it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "Value")]
pub struct MachineAxis {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jaws_face: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chuck_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tailstock_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub far_end: Option<FarEnd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub far_chuck_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jaws: Option<SaidJaws>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jaws_from: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jaws_to: Option<f64>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back_y: Option<f64>,
}

/// The module's sizes, each as the machine has it or its default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Module {
    /// How far the face of the chuck's jaws stands from X0, the
    /// Controller's own point by the headstock, mm.
    pub jaws_face: f64,
    /// How wide the circle is that the chuck sweeps as it turns with its jaws
    /// set on this bar, mm. The jaws stand out past the body, the more the
    /// thicker the bar: it is the sweep, not how wide the body is. Where
    /// `jaws` are known they are asked of those, and this is what stands behind
    /// them. Not typed it is the body alone, and with no jaws no step is cut
    /// ([`super::NO_SWEEP`]).
    pub chuck_diameter: f64,
    /// How wide the tailstock's body is, mm.
    pub tailstock_diameter: f64,
    /// What the module has at the bar's far end.
    pub far_end: FarEnd,
    /// How wide the second chuck sweeps, as `chuck_diameter` is of the first,
    /// mm, where that is what is at the far end. Not typed it is taken as wide
    /// as the first, typed or not, and with no jaws no step is cut
    /// ([`super::NO_FAR_SWEEP`]).
    pub far_chuck_diameter: f64,
    /// The jaws of the chuck, and of a second one alike. None where the machine
    /// says there are none ([`SaidJaws::None`]).
    pub jaws: Option<Jaws>,
    /// The nearest and the furthest a jaw's inner end comes to the axis, mm,
    /// whichever way in it is. None until they are typed.
    pub jaws_from: Option<f64>,
    pub jaws_to: Option<f64>,
    /// The longest bar the module takes, mm.
    pub longest_bar: f64,
    /// The widest circle a bar may sweep as it turns with nothing said of it,
    /// mm ([`super::swing_warning`]).
    pub widest_bar: f64,
    /// How much is kept between the tool and the chuck or the tailstock, mm.
    pub clearance: f64,
    /// The sign of the A that brings the back face up: 1 where that is
    /// `A90`, -1 where it is `A-90`.
    pub a_sign: i8,
    /// How fast A turns, degrees a minute.
    pub turn_rate: f64,
    /// How far the axis lies below the flat bottom of the nut that grips the
    /// tool, where the tool comes out, with Z fully up, mm: the holder's
    /// underside. It has no default: None until it is typed.
    pub axis_below_top: Option<f64>,
    /// Where the back is: the machine's own Y behind the module, as the
    /// Controller shows it, mm, 0 or less. A file takes the tool straight
    /// there before each change of tool and at its end.
    pub back_y: f64,
}

impl Module {
    /// The Carvera Air's module. The jaws' face, the tailstock, the jaws and the
    /// back are as measured on one machine; the rest is the Controller's drawing
    /// and the maker's own limits, not measured. The chuck's is how wide its
    /// body is: jaws that stand out past it sweep more, and are not covered by
    /// it.
    pub const AIR: Module = Module {
        jaws_face: 39.4,
        chuck_diameter: 50.0,
        tailstock_diameter: 47.0,
        far_end: FarEnd::Tailstock,
        far_chuck_diameter: 50.0,
        jaws: Some(Jaws::AIR),
        jaws_from: None,
        jaws_to: None,
        longest_bar: 200.0,
        widest_bar: 92.0,
        clearance: 2.0,
        a_sign: 1,
        turn_rate: 1800.0,
        axis_below_top: None,
        back_y: -21.0,
    };
}

/// How far the Carvera Air's spindle housing reaches from the tool's middle to
/// the left, towards the first chuck, and to the right, towards the bar's far
/// end, seen from the front of the machine, mm: what the machine's
/// `spindleLeft` and `spindleRight` are where neither they nor its
/// `spindleDiameter` is typed. Measured on one machine.
pub const HOUSING_LEFT: f64 = 35.0;
pub const HOUSING_RIGHT: f64 = 45.0;

/// The sizes of the module of the project's machine: each as `machine.axis`
/// has it, and the Carvera Air's where that says none; how wide a second
/// chuck sweeps, not typed, is the first's. The one place that answers them.
pub fn module_of(project: &Project) -> Module {
    let axis = project.machine.axis.unwrap_or_default();
    let air = Module::AIR;
    let chuck_diameter = axis.chuck_diameter.unwrap_or(air.chuck_diameter);
    Module {
        jaws_face: axis.jaws_face.unwrap_or(air.jaws_face),
        chuck_diameter,
        tailstock_diameter: axis.tailstock_diameter.unwrap_or(air.tailstock_diameter),
        far_end: axis.far_end.unwrap_or(air.far_end),
        far_chuck_diameter: axis.far_chuck_diameter.unwrap_or(chuck_diameter),
        jaws: SaidJaws::of(axis.jaws),
        jaws_from: axis.jaws_from,
        jaws_to: axis.jaws_to,
        longest_bar: axis.longest_bar.unwrap_or(air.longest_bar),
        widest_bar: axis.widest_bar.unwrap_or(air.widest_bar),
        clearance: axis.clearance.unwrap_or(air.clearance),
        a_sign: axis.a_sign.unwrap_or(air.a_sign),
        turn_rate: axis.turn_rate.unwrap_or(air.turn_rate),
        axis_below_top: axis.axis_below_top,
        back_y: axis.back_y.unwrap_or(air.back_y),
    }
}

const JAWS_FACE: &str = "how far the jaws' face stands from X0";
const CHUCK_DIAMETER: &str = "how wide the chuck sweeps as it turns, with its jaws set on the bar,";
const TAILSTOCK_DIAMETER: &str = "how wide the tailstock is";
const FAR_CHUCK_DIAMETER: &str = "how wide the second chuck sweeps as it turns, with its jaws set on the bar,";
const JAWS_FROM: &str = "the nearest a jaw's inner end comes to the axis";
const JAWS_TO: &str = "the furthest a jaw's inner end comes from the axis";
const LONGEST_BAR: &str = "the longest bar";
const WIDEST_BAR: &str = "the largest bar across";
const CLEARANCE: &str = "how much is kept off the chuck and the tailstock";
const TURN_RATE: &str = "how fast A turns";
const BELOW_TOP: &str = "how far the axis lies below the flat bottom of the collet, where the tool comes out, with Z fully up,";
const BACK: &str = "where the back is, the machine's own Y behind the module,";
const A_SIGN: &str = "the 4th axis: the sign of the A that brings the back face up is 1 or -1";

/// The sizes as a file or the page may give them, what they cannot be
/// refused in words. `null` is a size left out.
impl TryFrom<Value> for MachineAxis {
    type Error = String;

    fn try_from(file: Value) -> Result<MachineAxis, String> {
        let Value::Object(file) = file else {
            return Err("the 4th axis: the sizes of its module are fields by their names, as \"jawsFace\", not one value".into());
        };
        let given = |key: &str| file.get(key).filter(|value| !value.is_null());
        let number = |key: &str, unit: &str, what: &str| match given(key) {
            None => Ok(None),
            Some(value) => value.as_f64().map(Some).ok_or(format!("the 4th axis: {what} must be a number of {unit}")),
        };
        let a_sign = match given("aSign") {
            None => None,
            Some(sign) if sign.as_f64() == Some(1.0) => Some(1),
            Some(sign) if sign.as_f64() == Some(-1.0) => Some(-1),
            Some(_) => return Err(A_SIGN.into()),
        };
        Ok(MachineAxis {
            jaws_face: number("jawsFace", "mm", JAWS_FACE)?,
            chuck_diameter: number("chuckDiameter", "mm", CHUCK_DIAMETER)?,
            tailstock_diameter: number("tailstockDiameter", "mm", TAILSTOCK_DIAMETER)?,
            far_end: given("farEnd").map(FarEnd::read).transpose()?,
            far_chuck_diameter: number("farChuckDiameter", "mm", FAR_CHUCK_DIAMETER)?,
            jaws: given("jaws").map(SaidJaws::read).transpose()?,
            jaws_from: number("jawsFrom", "mm", JAWS_FROM)?,
            jaws_to: number("jawsTo", "mm", JAWS_TO)?,
            longest_bar: number("longestBar", "mm", LONGEST_BAR)?,
            widest_bar: number("widestBar", "mm", WIDEST_BAR)?,
            clearance: number("clearance", "mm", CLEARANCE)?,
            a_sign,
            turn_rate: number("turnRate", "degrees a minute", TURN_RATE)?,
            axis_below_top: number("axisBelowTop", "mm", BELOW_TOP)?,
            back_y: number("backY", "mm", BACK)?,
        })
    }
}

impl MachineAxis {
    /// The most a length of the module may be, mm: far past any desktop
    /// machine.
    pub const MOST_LENGTH: f64 = 1000.0;
    /// The most A may be said to turn at, degrees a minute.
    pub const MOST_TURN_RATE: f64 = 100_000.0;

    /// Whether `y`, a Y of the machine, may be where the back is: the machine
    /// counts from its corner at the back, so that none is over 0.
    pub(crate) fn is_back(y: f64) -> bool {
        (-MachineAxis::MOST_LENGTH..=0.0).contains(&y)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        let (length, rate) = (MachineAxis::MOST_LENGTH, MachineAxis::MOST_TURN_RATE);
        for (value, most, unit, what) in [
            (self.jaws_face, length, "mm", JAWS_FACE),
            (self.chuck_diameter, length, "mm", CHUCK_DIAMETER),
            (self.tailstock_diameter, length, "mm", TAILSTOCK_DIAMETER),
            (self.far_chuck_diameter, length, "mm", FAR_CHUCK_DIAMETER),
            (self.jaws_to, length, "mm", JAWS_TO),
            (self.longest_bar, length, "mm", LONGEST_BAR),
            (self.widest_bar, length, "mm", WIDEST_BAR),
            (self.clearance, length, "mm", CLEARANCE),
            (self.turn_rate, rate, "degrees a minute", TURN_RATE),
            (self.axis_below_top, length, "mm", BELOW_TOP),
        ] {
            if value.is_some_and(|v| !(v.is_finite() && v > 0.0 && v <= most)) {
                return Err(format!("the 4th axis: {what} must be greater than 0 and at most {most} {unit}"));
            }
        }
        // The jaws may close on the axis itself.
        if self.jaws_from.is_some_and(|from| !(0.0..=length).contains(&from)) {
            return Err(format!("the 4th axis: {JAWS_FROM} must be between 0 and {length} mm"));
        }
        if self.jaws_from.zip(self.jaws_to).is_some_and(|(from, to)| from > to) {
            return Err(format!("the 4th axis: {JAWS_FROM} must be no more than {JAWS_TO}"));
        }
        if self.back_y.is_some_and(|y| !MachineAxis::is_back(y)) {
            return Err(format!("the 4th axis: {BACK} must be between -{length} and 0 mm"));
        }
        if self.a_sign.is_some_and(|sign| sign != 1 && sign != -1) {
            return Err(A_SIGN.into());
        }
        Ok(())
    }
}
