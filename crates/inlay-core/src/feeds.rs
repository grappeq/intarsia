//! Starting feeds and speeds for a tool and material, sized for the Carvera
//! Air.
//!
//! The default stop is a slot-safe rule set reviewed by a machinist
//! (2026-10-20) for a Carvera Air cutting dry: no air assist or coolant, any
//! cut may be a full slot (the whole diameter engaged, no chip thinning) and
//! the plunge may be a straight drop into the material. Dry, the bigger risk
//! is a chip too thin (rubbing, built-up edge, melted plastic, burnt wood),
//! not too much force, so chip loads have floors, and the power estimate
//! (removal rate times specific cutting energy, for a full-width slot) is
//! held to a cap that falls with spindle speed.
//!
//! Four more stops move only what trades safety for removal rate: the power
//! cap, the feed cap, the depth per pass and the target chip load. Everything
//! else is the same at every stop. A ramped entry frees the plunge from the
//! drill-feed cap; the adaptive strategy reshapes an end mill's cut for
//! adaptive clearing, which this app has no toolpath for but other programs
//! have.
//!
//! These are rough starting points, never applied without the user accepting
//! them. Not modelled: coatings, helix angle, HSS cutters, workholding,
//! coolant. Titanium is a provisional class with no test cut behind it.
//!
//! This is the feeds model of `cnc-tooling-library`, kept number for number:
//! `tests/fixtures/feeds-reference.json` holds that model's answers for a
//! spread of tools, and the tests require the same ones here.
//!
//! But for balls. The tooling library sizes a ball end mill as a flat one of
//! its whole width, at a depth held to its radius. Here a ball end mill and
//! a tapered ball are sized by the width they cut at the depth of the cut:
//! speed, chip and power are those of a cutter that wide, and the feed per
//! tooth is raised for the ball's curve, which thins the chip at the edge
//! (by no more than twice). The depth is the class's share of the diameter
//! the tool bends as, never deeper than the ball's radius; the stepover
//! leaves ridges `SCALLOP_HEIGHT` high. A tapered ball is this app's own and
//! untested. An adaptive cut with a ball end mill goes as deep as its
//! radius, where it cuts its whole width: the library's numbers still.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::tools::{Level, Profile, Tool, ToolKind};

pub const SPINDLE_W: f64 = 200.0;
/// The range the model was made for, and the one it uses when it is not
/// told the machine's: the tooling library's figures for a Carvera Air.
const RPM_MIN: i64 = 5000;
const RPM_MAX: i64 = 12000;

/// The spindle speeds a suggestion may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spindle {
    /// The lowest speed suggested, rpm.
    pub rpm_min: i64,
    /// The machine's top speed, rpm. Woods and plastics run at it.
    pub rpm_max: i64,
}

impl Default for Spindle {
    fn default() -> Self {
        Spindle {
            rpm_min: RPM_MIN,
            rpm_max: RPM_MAX,
        }
    }
}

impl Spindle {
    /// A machine's range. A lowest speed over the top speed is held to it.
    pub fn of(machine: &crate::project::Machine) -> Self {
        let rpm_max = i64::from(machine.max_rpm).max(1);
        Spindle {
            rpm_min: i64::from(machine.min_rpm).clamp(1, rpm_max),
            rpm_max,
        }
    }
}
/// The reviewed metals' floor: below it the spindle has too little power.
const METAL_RPM_MIN: i64 = 8000;
/// A class with a hard speed limit may run over it by this much.
const SPEED_TOLERANCE: f64 = 1.05;
/// A shoulder past this many diameters cuts shallower.
const REACH_LD: f64 = 3.0;
/// The reach factor below which a tool is too slender for metal.
const SLENDER_FACTOR: f64 = 0.6;
const DIAMETER_RANGE: (f64, f64) = (0.1, 25.0);
const FLUTES_RANGE: (f64, f64) = (1.0, 8.0);
/// A V-bit this sharp engraves rather than chamfers.
const ENGRAVER_MAX_ANGLE: f64 = 45.0;
/// A 1-flute cutter in this range of diameters takes its class's own chip.
const ONE_FLUTE_D: (f64, f64) = (3.0, 4.0);
/// A thread under this major diameter is untested.
const SMALL_THREAD_D: f64 = 2.0;
/// Flute and shoulder lengths beyond this are not a real cutter.
const LENGTH_MAX: f64 = 500.0;
/// Chamfer and V-groove bits in wood and plastic: full-profile engagement.
const V_DEPTH_SHARE: f64 = 0.5;
/// A V-bit with a flat tip this wide is a corner rounder.
const CORNER_ROUNDER_TIP: f64 = 1.0;
const CORNER_ROUNDER_FEED_MAX: f64 = 1200.0;
const CORNER_ROUNDER_METAL_FEED_MAX: f64 = 450.0;
/// Brazed V-groove heads on a 6 mm shank.
const BIG_V_DIAMETER: f64 = 10.0;
const BIG_V_FEED_MAX: f64 = 1500.0;
/// A straight plunge: at most this share of a drill's feed per revolution.
const PLUNGE_SHARE: f64 = 0.5;
/// Slower than this per revolution and a small tool rubs on the way down.
const PLUNGE_MIN_PER_REV: f64 = 0.004;
/// Under this a drill's feed per revolution and peck shrink with it.
const SMALL_DRILL_D: f64 = 1.0;
/// Of the class surface speed: thread milling is a light cut.
const THREAD_SPEED_SHARE: f64 = 0.8;
const METALS: [&str; 4] = ["aluminum", "brass", "copper", "titanium"];

const ADAPTIVE_STEPOVER_PCT: f64 = 12.0;
const ADAPTIVE_DEPTH_D: f64 = 2.0;
const ADAPTIVE_DEPTH_FLUTE: f64 = 0.8;
const ADAPTIVE_THINNING_MAX: f64 = 2.0;
// Dry aluminium on the Carvera Air is limited by heat, not by the power cap.
const ALU_ADAPTIVE_DEPTH_D: f64 = 0.5;
const ALU_ADAPTIVE_DEPTH_MAX: f64 = 3.0;
const ALU_ADAPTIVE_CHIP_MIN: f64 = 0.02;
const ALU_ADAPTIVE_CHIP_D: f64 = 6.0;
const ALU_ADAPTIVE_POWER_W: f64 = 30.0;

/// What a material is to the model.
struct MaterialClass {
    name: &'static str,
    label: &'static str,
    /// Target, m/min.
    surface_speed: f64,
    /// Target chip load per mm of cutting diameter.
    chip_per_mm: f64,
    /// mm/tooth.
    chip_max: f64,
    /// Chip load floor: under 2 mm, from `.2` mm up, linear between.
    chip_floor: (f64, f64, f64),
    /// Depth per pass for a full slot, as a share of the cutting diameter.
    depth_per_d: f64,
    stepover_pct: f64,
    /// Plunge as a share of the feed.
    plunge_ratio: f64,
    /// Specific cutting energy, J/mm³.
    energy: f64,
    engrave_chip: f64,
    engrave_depth: f64,
    drill_feed_per_rev: f64,
    drill_peck: f64,
    thread_chip_min: f64,
    /// Chamfers in metal cut this fixed depth per pass.
    chamfer_depth: Option<f64>,
    rpm_min: i64,
    surface_speed_lubricated: Option<f64>,
    /// The surface speed is a hard limit.
    speed_limit: bool,
    /// A class that is itself untested: every result carries this.
    caution: Option<&'static str>,
    // Field-calibrated rules, from a first step in aluminium.
    drill_peck_per_d: Option<f64>,
    one_flute_chip: Option<(f64, f64)>,
    chamfer_chip: Option<f64>,
    adaptive_depth_d_lubricated: Option<f64>,
}

#[allow(clippy::too_many_arguments)]
const fn class(
    name: &'static str,
    label: &'static str,
    surface_speed: f64,
    chip_per_mm: f64,
    chip_max: f64,
    chip_floor: (f64, f64, f64),
    depth_per_d: f64,
    stepover_pct: f64,
    plunge_ratio: f64,
    energy: f64,
    engrave: (f64, f64),
    drill: (f64, f64),
    thread_chip_min: f64,
    chamfer_depth: Option<f64>,
) -> MaterialClass {
    MaterialClass {
        name,
        label,
        surface_speed,
        chip_per_mm,
        chip_max,
        chip_floor,
        depth_per_d,
        stepover_pct,
        plunge_ratio,
        energy,
        engrave_chip: engrave.0,
        engrave_depth: engrave.1,
        drill_feed_per_rev: drill.0,
        drill_peck: drill.1,
        thread_chip_min,
        chamfer_depth,
        rpm_min: METAL_RPM_MIN,
        surface_speed_lubricated: None,
        speed_limit: false,
        caution: None,
        drill_peck_per_d: None,
        one_flute_chip: None,
        chamfer_chip: None,
        adaptive_depth_d_lubricated: None,
    }
}

const TITANIUM_CAUTION: &str = "Untested: titanium (Grade 5) is a provisional model with no test cut behind it. Carbide, light cuts; stop at the first sign of a blued chip or a welded edge.";

#[rustfmt::skip]
const CLASSES: [MaterialClass; 9] = [
    class("softwood", "Softwood", 400.0, 0.015, 0.12, (0.01, 0.02, 2.0), 0.33, 40.0, 0.30, 0.06, (0.04, 0.3), (0.03, 1.0), 0.008, None),
    class("hardwood", "Hardwood", 300.0, 0.012, 0.10, (0.01, 0.02, 2.0), 0.30, 40.0, 0.30, 0.10, (0.04, 0.3), (0.03, 1.0), 0.008, None),
    class("plastic", "Plastic", 250.0, 0.012, 0.10, (0.01, 0.02, 2.0), 0.25, 40.0, 0.30, 0.20, (0.03, 0.3), (0.03, 1.0), 0.008, None),
    class("laminate", "Laminate", 200.0, 0.008, 0.05, (0.005, 0.005, 2.0), 0.15, 40.0, 0.30, 0.40, (0.02, 0.1), (0.02, 1.0), 0.008, None),
    class("stone", "Stone", 150.0, 0.006, 0.04, (0.004, 0.004, 2.0), 0.10, 30.0, 0.25, 0.50, (0.015, 0.1), (0.015, 0.5), 0.008, None),
    // Aluminium's field rules come from a first faceplate in 6082, all
    // lubricated by hand: a Ø1.15 drill at 0.2 mm pecks (0.29 dry snapped
    // it); a Ø3.175 1F slotting 8.5 deep at 500 mm/min, 0.2 a pass; a 90°
    // Ø3.175 2F chamfer at 600 mm/min in passes of about 0.14 mm; adaptive
    // 1 mm deep on a Ø1 and 3 mm on a Ø3.175.
    MaterialClass {
        drill_peck_per_d: Some(0.18),
        one_flute_chip: Some((2.0, 0.045)),
        chamfer_chip: Some(0.02),
        adaptive_depth_d_lubricated: Some(1.0),
        ..class("aluminum", "Aluminum", 300.0, 0.0035, 0.03, (0.005, 0.012, 3.0), 0.05, 30.0, 0.25, 1.0, (0.016, 0.05), (0.01, 1.0), 0.007, Some(0.15))
    },
    // Brass and copper run fast enough that tools up to 6 mm stay at 12 000 rpm.
    class("brass", "Brass", 300.0, 0.004, 0.02, (0.004, 0.01, 3.0), 0.04, 25.0, 0.25, 1.8, (0.016, 0.05), (0.01, 1.0), 0.005, Some(0.2)),
    class("copper", "Copper", 220.0, 0.003, 0.015, (0.004, 0.01, 3.0), 0.03, 25.0, 0.20, 2.8, (0.012, 0.03), (0.01, 1.0), 0.004, Some(0.2)),
    // Grade 5, carbide, provisional: the speed is a hard limit because
    // titanium keeps the heat in the edge; light lubrication buys 60 m/min
    // instead of 40.
    MaterialClass {
        rpm_min: RPM_MIN,
        surface_speed_lubricated: Some(60.0),
        speed_limit: true,
        caution: Some(TITANIUM_CAUTION),
        ..class("titanium", "Titanium", 40.0, 0.004, 0.03, (0.004, 0.010, 3.0), 0.03, 20.0, 0.15, 3.5, (0.010, 0.02), (0.008, 0.5), 0.005, Some(0.2))
    },
];

/// The class a material key belongs to. A material missing here gets no
/// suggestion.
fn class_of(material: &str) -> Option<&'static MaterialClass> {
    let name = match material {
        "softwood" => "softwood",
        "hardwood" | "epoxy_tooling" => "hardwood",
        "plastic" => "plastic",
        "pcb" | "bakelite" | "carbon_fiber" => "laminate",
        "synthetic_stone" => "stone",
        "aluminum" => "aluminum",
        "brass" => "brass",
        "copper" => "copper",
        "titanium" => "titanium",
        _ => return None,
    };
    CLASSES.iter().find(|c| c.name == name)
}

fn is_metal(cls: &MaterialClass) -> bool {
    METALS.contains(&cls.name)
}

/// An aggressiveness stop: the four knobs that trade safety for removal rate.
struct Stop {
    label: &'static str,
    /// Cap at the top spindle speed, proportionally less below it.
    power_w: f64,
    feed_max: f64,
    /// On the class's depth per pass.
    depth_factor: f64,
    /// On the target chip load.
    chip_factor: f64,
    untested: bool,
}

fn stop(level: Level) -> Stop {
    let (label, power_w, feed_max, depth_factor, chip_factor, untested) = match level {
        Level::Gentle => ("Gentle", 60.0, 1500.0, 0.85, 0.75, true),
        Level::SlotSafe => ("Slot-safe", 80.0, 2000.0, 1.0, 1.0, false),
        Level::Standard => ("Standard", 100.0, 2500.0, 1.5, 1.5, false),
        Level::Firm => ("Firm", 110.0, 2750.0, 1.75, 1.75, true),
        Level::Aggressive => ("Aggressive", 120.0, 3000.0, 2.0, 2.0, true),
    };
    Stop {
        label,
        power_w,
        feed_max,
        depth_factor,
        chip_factor,
        untested,
    }
}

/// The kinds of cutter the model tells apart. A corner-rounding bit is a
/// V-bit with a wide flat tip to it. A tapered ball is a ball of its tip
/// diameter on a cone of its tip angle, out to its diameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cutter {
    FlatEnd,
    BallEnd,
    TaperedBall,
    VBit,
    Drill,
    ThreadMill,
}

/// The ridges a ball's suggested stepover leaves on a flat floor, mm: fine
/// enough for a finished face in wood, where the grain stands higher, and a
/// light polish from a finished one in metal.
pub const SCALLOP_HEIGHT: f64 = 0.01;
/// A tapered ball bends as a cylinder of its width this far up its reach.
/// A cone held at its wide end bends under a load at its tip as a cylinder
/// of its width about 0.6 to 0.65 of the way up: the lower share, a little
/// weaker than that.
const TAPER_STIFF_SHARE: f64 = 0.6;

/// A ball end mill or a tapered ball, as the model sizes its cut: by the
/// width it cuts at the depth of the cut, not by its diameter.
struct Ball {
    /// The tool, made again from the geometry, whose helpers give the width
    /// cut at a depth.
    tool: Tool,
    /// The ball's radius.
    radius: f64,
    /// The diameter of the cylinder the tool bends as: a ball end mill's
    /// own; a tapered ball's width `TAPER_STIFF_SHARE` of the way up its
    /// reach, or, its reach unknown, halfway between its tip and its top.
    stiff_d: f64,
    /// How thin the chip is to the feed per tooth on the cone: cos of half
    /// the taper's angle; 1 on a ball end mill's straight side.
    side: f64,
    tapered: bool,
}

impl Ball {
    /// The width cut with the tip `depth` below the surface.
    fn width_at(&self, depth: f64) -> f64 {
        self.tool.cutting_width_at(depth)
    }

    /// The width cut at a row's `depth`, or the tool's whole width for a
    /// row whose depth is not yet given (0, or no number): a row half typed
    /// is not read as a cut of no width.
    fn width_at_or_whole(&self, depth: f64) -> f64 {
        if depth > 0.0 {
            self.width_at(depth)
        } else {
            self.tool.diameter
        }
    }

    /// How thin the chip is to the feed per tooth where the cut is widest,
    /// `width` across: a ball's curve leans its edge there, `r / R` from the
    /// axis, and the cone leans it by its angle. The model counts it as
    /// thinning the chip by no more than it lets adaptive clearing count
    /// (`ADAPTIVE_THINNING_MAX`).
    fn slant(&self, width: f64) -> f64 {
        (width / (2.0 * self.radius))
            .min(self.side)
            .max(1.0 / ADAPTIVE_THINNING_MAX)
    }
}

/// The ball of a ball end mill or a tapered ball, for a geometry with no
/// problem (`geometry_problem`); `None` for any other cutter.
fn ball_of(cutter: Cutter, geometry: &Geometry) -> Option<Ball> {
    let d = geometry.diameter;
    match cutter {
        Cutter::BallEnd => Some(Ball {
            tool: Tool::new("", ToolKind::BallEnd, d),
            radius: d / 2.0,
            stiff_d: d,
            side: 1.0,
            tapered: false,
        }),
        Cutter::TaperedBall => {
            let tool = Tool {
                tip_diameter: Some(geometry.tip_diameter),
                tip_angle: Some(geometry.tip_angle),
                ..Tool::new("", ToolKind::TaperedBall, d)
            };
            let stiff_d = if geometry.shoulder_length > 0.0 {
                tool.cutting_width_at(TAPER_STIFF_SHARE * geometry.shoulder_length)
            } else {
                (geometry.tip_diameter + d) / 2.0
            };
            Some(Ball {
                radius: geometry.tip_diameter / 2.0,
                stiff_d,
                side: (geometry.tip_angle / 2.0).to_radians().cos(),
                tapered: true,
                tool,
            })
        }
        _ => None,
    }
}

/// A tool's shape as the model reads it. 0 means unknown or not set, as in
/// the tooling library.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    pub diameter: f64,
    pub tip_diameter: f64,
    pub tip_angle: f64,
    pub flutes: f64,
    pub flute_length: f64,
    pub shoulder_length: f64,
    pub thread_diameter: f64,
    pub pitch: f64,
}

/// What a tool of the app's list is to the model.
pub fn cutter_of(tool: &Tool) -> (Cutter, Geometry) {
    let (cutter, tip, angle) = match tool.kind {
        ToolKind::FlatEnd => (Cutter::FlatEnd, tool.tip_diameter, tool.tip_angle),
        // A ball end mill's stored angle is no taper: the Makera apps keep
        // 60 on end mills.
        ToolKind::BallEnd => (Cutter::BallEnd, tool.tip_diameter, tool.tip_angle),
        ToolKind::TaperedBall => (Cutter::TaperedBall, tool.tip_diameter, tool.tip_angle),
        ToolKind::Drill => (Cutter::Drill, tool.tip_diameter, tool.tip_angle),
        ToolKind::ThreadMill => (Cutter::ThreadMill, tool.tip_diameter, tool.tip_angle),
        // A V-bit without a tip is a perfect point.
        ToolKind::VBit => (
            Cutter::VBit,
            Some(tool.tip_diameter.unwrap_or(0.0)),
            tool.tip_angle,
        ),
        // The quarter circle of a corner-rounding bit rises as a 90° cone
        // of its height would, which is what the tooling library stores.
        ToolKind::CornerRound => (
            Cutter::VBit,
            Some(tool.tip_diameter.unwrap_or(0.0)),
            Some(tool.tip_angle.unwrap_or(90.0)),
        ),
    };
    let flute_length = tool.flute_length.unwrap_or(0.0);
    let geometry = Geometry {
        diameter: tool.diameter,
        tip_diameter: tip.unwrap_or(tool.diameter),
        tip_angle: angle.unwrap_or(0.0),
        flutes: tool.flutes.map_or(0.0, f64::from),
        flute_length,
        shoulder_length: tool.shoulder_length.unwrap_or(flute_length),
        thread_diameter: tool.thread_diameter.unwrap_or(0.0),
        pitch: tool.pitch.unwrap_or(0.0),
    };
    (cutter, geometry)
}

/// Which suggestion is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub level: Level,
    /// The tool goes down along a ramp, not straight.
    pub ramping: bool,
    /// For adaptive clearing.
    pub adaptive: bool,
    /// The cut gets light lubrication.
    pub lubricated: bool,
    /// The machine's spindle speeds. Without them, the range the model was
    /// made for.
    #[serde(default)]
    pub spindle: Spindle,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            level: Level::SlotSafe,
            ramping: false,
            adaptive: false,
            lubricated: false,
            spindle: Spindle::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    /// There are values, and a reason to distrust them.
    Caution,
    /// No values; the reason says why.
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Values {
    pub rpm: i64,
    pub feed: i64,
    pub plunge: i64,
    pub stepover_pct: f64,
    pub stepover_mm: f64,
    pub stepdown: f64,
}

/// Which of the values a suggestion stands behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Rpm,
    Feed,
    Plunge,
    Stepover,
    Stepdown,
}

const FIELDS: [Field; 5] = [
    Field::Rpm,
    Field::Feed,
    Field::Plunge,
    Field::Stepover,
    Field::Stepdown,
];
const DRILL_FIELDS: [Field; 2] = [Field::Rpm, Field::Plunge];

/// What a row of values comes to at the cutting edge.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Readouts {
    /// mm per tooth.
    pub chip_load: f64,
    /// m/min.
    pub surface_speed: f64,
    /// W, for a full-width slot.
    pub power_w: f64,
    pub class_label: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub status: Status,
    /// Why there is no suggestion, or why to distrust this one.
    pub reason: Option<String>,
    pub values: Option<Values>,
    pub fields: Vec<Field>,
    pub class_label: Option<&'static str>,
    pub chip_load: Option<f64>,
    pub surface_speed: Option<f64>,
    pub power_w: Option<f64>,
    pub power_limit_w: Option<f64>,
    pub spindle_w: f64,
    pub notes: Vec<String>,
    pub untested: bool,
    pub options: Options,
}

const NOTE_FLUTE_UNKNOWN: &str = "Flute length unknown: stepdown not checked against it.";
const NOTE_SMALL_PLUNGE: &str =
    "Plunge lowered to half the feed per revolution of a drill this size.";
const NOTE_FIXED: &str =
    "Drills, thread mills and engravers follow one rule at every stop; only the stop's caps apply.";
const NO_THREAD: &str =
    "No suggestion: enter the thread diameter and pitch (or name the tool M<diameter>x<pitch>).";
const THREAD_TOO_SMALL: &str = "No suggestion: the tool diameter is not below the thread diameter.";
const NO_NUMBERS: &str = "No suggestion: the model can't work with this geometry.";
const ADAPTIVE_CAUTION: &str = "Untested: a chip-thinning starting point for Adaptive clearing (12% stepover, deep stepdown, faster feed; spindle and plunge as the conventional suggestion). Test-cut it before relying on it.";

/// A number as `%g` writes it: six significant digits, no trailing zeros.
pub(crate) fn g(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return format!("{value}");
    }
    let exponent = value.abs().log10().floor() as i32;
    if !(-5..6).contains(&exponent) {
        return format!("{value:e}");
    }
    let decimals = (5 - exponent).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// Rounds to `decimals` places as the decimal expansion of the number says,
/// ties to even.
fn round_to(value: f64, decimals: usize) -> f64 {
    format!("{value:.decimals$}").parse().unwrap_or(value)
}

/// The epsilon keeps 0.3 / 0.01 from flooring to 29.
fn floor_to(x: f64, step: f64) -> f64 {
    (x / step + 1e-9).floor() * step
}

/// A whole number out of the arithmetic, or the model has no numbers.
fn whole(value: f64) -> Result<i64, String> {
    if value.is_finite() {
        Ok(value as i64)
    } else {
        Err(NO_NUMBERS.into())
    }
}

/// A feed or plunge rate, rounded down: to 10 above 100 mm/min, else to 1.
fn rate(v: f64) -> Result<i64, String> {
    if v.is_nan() {
        return Err(NO_NUMBERS.into());
    }
    let v = v.max(1.0);
    whole(if v >= 100.0 {
        floor_to(v, 10.0)
    } else {
        v.floor()
    })
}

fn rpm_for(surface_speed: f64, diameter: f64, range: &Spindle) -> Result<i64, String> {
    let rpm = floor_to(
        surface_speed * 1000.0 / (std::f64::consts::PI * diameter),
        100.0,
    );
    if rpm.is_nan() {
        return Err(NO_NUMBERS.into());
    }
    whole(rpm.max(range.rpm_min as f64).min(range.rpm_max as f64))
}

/// The class's target surface speed: its lubricated one when asked for and
/// it has one.
fn surface_speed(cls: &MaterialClass, lubricated: bool) -> f64 {
    match cls.surface_speed_lubricated {
        Some(speed) if lubricated => speed,
        _ => cls.surface_speed,
    }
}

/// A class whose speed is a hard limit refuses a tool that runs more than
/// the tolerance over its target, and says by how much.
fn check_speed(
    cls: &MaterialClass,
    lubricated: bool,
    cut_d: f64,
    rpm: i64,
    share: f64,
) -> Result<(), String> {
    let speed = surface_speed(cls, lubricated) * share;
    let vc = std::f64::consts::PI * cut_d * rpm as f64 / 1000.0;
    if cls.speed_limit && vc > speed * SPEED_TOLERANCE {
        let mode = if lubricated && cls.surface_speed_lubricated.is_some() {
            "lubricated"
        } else {
            "dry"
        };
        let mut reason = format!(
            "No suggestion: at {rpm} rpm a {} mm tool runs {vc:.0} m/min; {} is covered to {} m/min {mode}.",
            g(round_to(cut_d, 3)),
            cls.label.to_lowercase(),
            g(speed),
        );
        if let (false, Some(lube)) = (lubricated, cls.surface_speed_lubricated) {
            reason.push_str(&format!(
                " With light lubrication (tick Lubricated) it is covered to {} m/min.",
                g(lube * share)
            ));
        }
        return Err(reason);
    }
    Ok(())
}

/// Non-metals always run at full speed; metals follow the surface speed,
/// never below the class's floor and never over a hard limit.
fn spindle(
    cls: &MaterialClass,
    lubricated: bool,
    cut_d: f64,
    share: f64,
    range: &Spindle,
) -> Result<i64, String> {
    if !is_metal(cls) {
        return Ok(range.rpm_max);
    }
    let rpm = cls
        .rpm_min
        .max(rpm_for(
            surface_speed(cls, lubricated) * share,
            cut_d,
            range,
        )?)
        .min(range.rpm_max);
    check_speed(cls, lubricated, cut_d, rpm, share)?;
    Ok(rpm)
}

/// The stop's cap at this speed: the spindle's power falls with it.
fn power_limit(stop: &Stop, rpm: i64, range: &Spindle) -> f64 {
    stop.power_w * (rpm as f64 / range.rpm_max as f64).min(1.0)
}

fn chip_floor(cls: &MaterialClass, d: f64) -> f64 {
    let (small, large, full) = cls.chip_floor;
    if d < 2.0 {
        small
    } else if d >= full {
        large
    } else {
        small + (large - small) * (d - 2.0) / (full - 2.0)
    }
}

fn reach_factor(geometry: &Geometry) -> f64 {
    let reach = geometry.shoulder_length / geometry.diameter;
    if reach > 0.0 {
        (REACH_LD / reach).min(1.0)
    } else {
        1.0
    }
}

/// Whether `name` holds the word "engraver" or "engravers", in any case.
fn named_engraver(name: &str) -> bool {
    let lower = name.to_lowercase();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    lower.match_indices("engraver").any(|(at, found)| {
        let before = lower[..at].chars().next_back();
        let mut after = lower[at + found.len()..].chars();
        let mut next = after.next();
        if next == Some('s') {
            next = after.next();
        }
        !before.is_some_and(word) && !next.is_some_and(word)
    })
}

/// A V-bit that engraves rather than chamfers: sharp enough, or named an
/// engraver.
pub fn is_engraver(cutter: Cutter, geometry: &Geometry, name: Option<&str>) -> bool {
    cutter == Cutter::VBit
        && (geometry.tip_angle <= ENGRAVER_MAX_ANGLE || name.is_some_and(named_engraver))
}

fn corner_rounder(cutter: Cutter, geometry: &Geometry) -> bool {
    cutter == Cutter::VBit
        && geometry.tip_diameter >= CORNER_ROUNDER_TIP
        && geometry.tip_angle > ENGRAVER_MAX_ANGLE
}

fn tan_half(geometry: &Geometry) -> f64 {
    (geometry.tip_angle / 2.0).to_radians().tan()
}

/// The cut a tool's row is sized for, in section, mm²: full width, `ap`
/// deep. For a V-bit a full V groove. A corner-rounding bit is read as the
/// model reads it, as a 90° cone of its height (`cutter_of`): the groove of
/// that, flat tip and all. By the kind of tool, not by its shape, which can
/// take a V-bit with a wide flat for a corner rounder.
pub fn groove_area(tool: &Tool, ap: f64) -> f64 {
    match tool.kind {
        ToolKind::CornerRound => ap * (tool.tip_diameter.unwrap_or(0.0) + ap),
        ToolKind::VBit => {
            let (_, geometry) = cutter_of(tool);
            ap * (tool.tip_diameter.unwrap_or(0.0) + ap * tan_half(&geometry))
        }
        _ => {
            let (cutter, geometry) = cutter_of(tool);
            slot_area(cutter, &geometry, ap)
        }
    }
}

/// Cross-section of a full-width cut: the quarter-round corner a corner
/// rounder removes, a V groove for other V-bits, a rectangle otherwise.
fn slot_area(cutter: Cutter, geometry: &Geometry, ap: f64) -> f64 {
    if corner_rounder(cutter, geometry) {
        (1.0 - std::f64::consts::PI / 4.0) * ap * ap
    } else if cutter == Cutter::VBit {
        ap * (geometry.tip_diameter + ap * tan_half(geometry))
    } else {
        geometry.diameter * ap
    }
}

/// A drill under 1 mm is weaker and has less room for chips, so its feed
/// per revolution and peck shrink with its diameter.
fn drill_scale(d: f64) -> f64 {
    (d / SMALL_DRILL_D).min(1.0)
}

/// The class's plunge share of the feed, at least 0.004 mm/rev, never above
/// the feed. A straight plunge is a drilling cut with the wrong tool: it
/// stays under half the feed per revolution of a drill its size.
fn plunge_rate(cls: &MaterialClass, rpm: i64, feed: i64, ramping: bool, scale: f64) -> f64 {
    let (rpm, feed) = (rpm as f64, feed as f64);
    let mut plunge = (cls.plunge_ratio * feed).max(PLUNGE_MIN_PER_REV * rpm);
    if !ramping {
        plunge = plunge.min(PLUNGE_SHARE * cls.drill_feed_per_rev * scale * rpm);
    }
    feed.min(plunge)
}

/// Reads `M<diameter>x<pitch>` off the start of a name.
fn thread_in_name(name: &str) -> Option<(f64, f64)> {
    fn number(text: &str) -> Option<(f64, &str)> {
        let digits = |t: &str| t.bytes().take_while(u8::is_ascii_digit).count();
        let mut end = digits(text);
        if end == 0 {
            return None;
        }
        if text[end..].starts_with('.') {
            let fraction = digits(&text[end + 1..]);
            if fraction > 0 {
                end += 1 + fraction;
            }
        }
        Some((text[..end].parse().ok()?, &text[end..]))
    }
    let (major, rest) = number(name.strip_prefix('M')?)?;
    let (pitch, _) = number(rest.strip_prefix('x')?)?;
    Some((major, pitch))
}

/// The major diameter and pitch of a thread mill: from its geometry, else
/// from its name.
fn thread_of(geometry: &Geometry, name: Option<&str>) -> Result<(f64, f64), String> {
    if geometry.thread_diameter > 0.0 && geometry.pitch > 0.0 {
        return Ok((geometry.thread_diameter, geometry.pitch));
    }
    let (major, pitch) = name.and_then(thread_in_name).ok_or(NO_THREAD)?;
    // The name is held to the relations the geometry is checked for.
    if !(0.0 < pitch && pitch < major && major <= LENGTH_MAX) {
        return Err(NO_THREAD.into());
    }
    Ok((major, pitch))
}

/// Why this geometry gets no suggestion in any material.
pub fn geometry_problem(cutter: Cutter, geometry: &Geometry, name: Option<&str>) -> Option<String> {
    let gm = geometry;
    if gm.flutes == 0.0 {
        return Some("No suggestion: flutes is 0. Enter the flute count.".into());
    }
    if !(DIAMETER_RANGE.0 <= gm.diameter && gm.diameter <= DIAMETER_RANGE.1) {
        return Some(format!(
            "No suggestion: diameter {} mm is outside the {}–{} mm the model covers.",
            g(gm.diameter),
            g(DIAMETER_RANGE.0),
            g(DIAMETER_RANGE.1)
        ));
    }
    if !(FLUTES_RANGE.0 <= gm.flutes && gm.flutes <= FLUTES_RANGE.1) {
        return Some(format!(
            "No suggestion: {} flutes is outside the {}–{} the model covers.",
            g(gm.flutes),
            FLUTES_RANGE.0,
            FLUTES_RANGE.1
        ));
    }
    if gm.flutes.fract() != 0.0 {
        return Some("No suggestion: flutes must be a whole number.".into());
    }
    if gm.flute_length.max(gm.shoulder_length) > LENGTH_MAX {
        return Some(format!(
            "No suggestion: flute or shoulder length is over the {} mm the model covers.",
            g(LENGTH_MAX)
        ));
    }
    if cutter == Cutter::VBit && gm.tip_diameter >= gm.diameter {
        return Some("No suggestion: the tip diameter is not below the diameter.".into());
    }
    if cutter == Cutter::TaperedBall {
        if !(gm.tip_diameter > 0.0 && gm.tip_diameter < gm.diameter) {
            return Some(
                "No suggestion: enter the diameter of the ball at the tip, below the diameter."
                    .into(),
            );
        }
        if !(gm.tip_angle > 0.0 && gm.tip_angle < 180.0) {
            return Some("No suggestion: enter the included angle of the taper.".into());
        }
    }
    if cutter == Cutter::ThreadMill {
        match thread_of(gm, name) {
            Err(reason) => return Some(reason),
            Ok((major, _)) if major <= gm.diameter => return Some(THREAD_TOO_SMALL.into()),
            Ok(_) => {}
        }
    }
    None
}

/// Values before they are finished, and what goes with them.
struct Cut {
    rpm: i64,
    feed: i64,
    plunge: i64,
    stepover_pct: f64,
    /// The stepover in mm where it is not a share of the diameter: a ball's,
    /// from the height of its scallop.
    stepover_mm: Option<f64>,
    stepdown: f64,
}

/// Chip load, surface speed and full-slot power for a row of values. A
/// ball's surface speed and power are for the width it cuts at `stepdown`:
/// its slot is that wide.
#[allow(clippy::too_many_arguments)]
pub fn readouts(
    cutter: Cutter,
    geometry: &Geometry,
    material: &str,
    rpm: i64,
    feed: f64,
    plunge: f64,
    stepdown: f64,
    name: Option<&str>,
) -> Option<Readouts> {
    readouts_as(
        cutter, geometry, material, rpm, feed, plunge, stepdown, name, false,
    )
}

/// `readouts`; with `full_width`, a ball end mill's are those of a slot as
/// wide as its diameter, as the tooling library has them.
#[allow(clippy::too_many_arguments)]
fn readouts_as(
    cutter: Cutter,
    geometry: &Geometry,
    material: &str,
    rpm: i64,
    feed: f64,
    plunge: f64,
    stepdown: f64,
    name: Option<&str>,
    full_width: bool,
) -> Option<Readouts> {
    let cls = class_of(material)?;
    let z = (geometry.flutes as i64).max(1) as f64;
    let mut chip = feed / (rpm as f64 * z);
    if cutter == Cutter::ThreadMill {
        // At the cutting edge, not the programmed tool centre.
        let (major, _) = thread_of(geometry, name).ok()?;
        chip *= major / (major - geometry.diameter);
    }
    let ball = if full_width {
        None
    } else {
        ball_of(cutter, geometry)
    };
    let cut_d = ball
        .as_ref()
        .map_or(geometry.diameter, |b| b.width_at_or_whole(stepdown));
    let vc = std::f64::consts::PI * cut_d * rpm as f64 / 1000.0;
    let power = match cutter {
        Cutter::Drill => {
            cls.energy * std::f64::consts::PI * geometry.diameter.powi(2) / 4.0 * plunge / 60.0
        }
        Cutter::ThreadMill => 0.0,
        _ if ball.is_some() => cls.energy * cut_d * stepdown * feed / 60.0,
        _ => cls.energy * slot_area(cutter, geometry, stepdown) * feed / 60.0,
    };
    Some(Readouts {
        chip_load: round_to(chip, 4),
        surface_speed: round_to(vc, 1),
        power_w: round_to(power, 1),
        class_label: cls.label,
    })
}

/// The largest whole number not above `value` that Makera CAM reads back:
/// one with no byte of value 13 in it.
fn cam_readable(value: i64) -> i64 {
    let mut bytes = (value.clamp(0, u32::MAX as i64) as u32).to_be_bytes();
    if let Some(at) = bytes.iter().position(|b| *b == 13) {
        bytes[at] = 12;
        for byte in &mut bytes[at + 1..] {
            *byte = 0xff;
        }
    }
    u32::from_be_bytes(bytes) as i64
}

/// A feed or plunge rate rounded up, where `rate` rounds down: to 10 above
/// 100 mm/min, else to 1.
fn rate_up(v: f64) -> Result<i64, String> {
    if v.is_nan() {
        return Err(NO_NUMBERS.into());
    }
    let v = v.max(1.0);
    whole(if v >= 100.0 {
        (v / 10.0 - 1e-9).ceil() * 10.0
    } else {
        (v - 1e-9).ceil()
    })
}

/// A ball end mill's or a tapered ball's cut, sized by the width it cuts at
/// the depth of the cut: that width, the chip at the edge, the depth (final)
/// and how thin the chip is to the feed per tooth (`Ball::slant`).
///
/// The depth is the model's share of the diameter the tool bends as, eased
/// for a long reach, and never deeper than the ball's radius: a ball end
/// mill's straight side and a tapered ball's cone are not what it is made
/// to cut with. The chip is the class's for a cutter as wide as the cut.
fn ball_cut(
    ball: &Ball,
    geometry: &Geometry,
    cls: &MaterialClass,
    level: &Stop,
    notes: &mut Vec<String>,
) -> Result<(f64, f64, f64, f64), String> {
    let stiff = ball.stiff_d;
    let mut depth = cls.depth_per_d * level.depth_factor * stiff;
    let ld = geometry.shoulder_length / stiff;
    let f = if ld > 0.0 {
        (REACH_LD / ld).min(1.0)
    } else {
        1.0
    };
    let mut ease = 1.0;
    if f < 1.0 {
        if is_metal(cls) {
            if f < SLENDER_FACTOR {
                return Err(format!(
                    "No suggestion: reach {ld:.1} × D is too slender to cut metal dry."
                ));
            }
            depth *= f * f;
            notes.push(format!("Long reach ({ld:.1} × D): depth eased."));
        } else {
            depth *= f.sqrt();
            ease = f.sqrt();
            notes.push(format!("Long reach ({ld:.1} × D): depth and chip eased."));
        }
    }
    depth = depth.min(ball.radius);
    if geometry.flute_length > 0.0 {
        depth = depth.min(geometry.flute_length);
    }
    if depth.is_nan() {
        return Err(NO_NUMBERS.into());
    }
    let depth = round_to(floor_to(depth, 0.01), 2).max(0.01);
    let width = ball.width_at(depth);
    let mut chip = cls
        .chip_max
        .min(chip_floor(cls, width).max(cls.chip_per_mm * width * level.chip_factor));
    if ease < 1.0 {
        chip = chip_floor(cls, width).max(chip * ease);
    }
    Ok((width, chip, depth, ball.slant(width)))
}

/// End mills, ball ends, tapered balls, chamfer, V-groove and
/// corner-rounding bits and engravers. The last value is the chip-limited
/// feed without the field-calibrated raises, which the adaptive cut starts
/// from. With `full_width`, a ball end mill is sized as the tooling library
/// sizes it, as a slot as wide as its diameter, which is what it cuts as
/// deep as its radius.
fn mill(
    cutter: Cutter,
    geometry: &Geometry,
    cls: &MaterialClass,
    level: &Stop,
    options: &Options,
    name: Option<&str>,
    full_width: bool,
) -> Result<(Cut, Vec<String>, f64, i64), String> {
    let (d, tip) = (geometry.diameter, geometry.tip_diameter);
    let z = geometry.flutes as i64;
    let v_bit = cutter == Cutter::VBit;
    let tan = if v_bit { tan_half(geometry) } else { 0.0 };
    let rounder = corner_rounder(cutter, geometry);
    let mut feed_max = level.feed_max;
    let mut notes = Vec::new();
    let engraver = is_engraver(cutter, geometry, name);
    let ball = if full_width {
        None
    } else {
        ball_of(cutter, geometry)
    };
    // The chip before a field-calibrated raise, where one applies.
    let mut base_chip = None;
    let (cut_d, mut chip, mut depth);
    // How thin a ball's chip is at its edge to the feed per tooth.
    let mut slant = 1.0;
    if engraver {
        chip = cls.engrave_chip;
        depth = cls.engrave_depth;
        // Width of the groove it cuts.
        cut_d = tip + 2.0 * depth * tan;
        notes.push(NOTE_FIXED.to_string());
    } else if let Some(ball) = &ball {
        let (width, edge_chip, ball_depth, ball_slant) =
            ball_cut(ball, geometry, cls, level, &mut notes)?;
        (cut_d, depth, slant) = (width, ball_depth, ball_slant);
        // The feed per tooth that gives that chip at the edge.
        chip = edge_chip / slant;
        if width < d - 0.005 {
            notes.push(format!(
                "At {} mm deep it cuts {} mm wide: speed, chip load and power are for that width.",
                g(depth),
                g(round_to(width, 2))
            ));
        }
        if slant < 0.995 {
            notes.push(format!(
                "The ball's curve thins the chip at that width: feed per tooth raised {}× to make up for it, at most {}×.",
                g(round_to(1.0 / slant, 2)),
                g(ADAPTIVE_THINNING_MAX)
            ));
        }
        if let (false, 1, true, Some((factor, one_max))) = (
            ball.tapered,
            z,
            ONE_FLUTE_D.0 <= d && d <= ONE_FLUTE_D.1,
            cls.one_flute_chip,
        ) {
            // Raised to the field result's cap at most, and never lowered
            // by it: a feed raised for the curve may be over it already.
            base_chip = Some(chip);
            chip = chip.max(one_max.min(chip * factor));
            notes.push("A 1-flute cutter clears its chip easily: chip load raised. A Ø3.175 1F slotted 6082 8.5 mm deep at 500 mm/min, 0.2 mm a pass (0.042 mm/tooth).".into());
        }
    } else {
        cut_d = if v_bit { (d + tip) / 2.0 } else { d };
        chip = cls
            .chip_max
            .min(chip_floor(cls, cut_d).max(cls.chip_per_mm * cut_d * level.chip_factor));
        depth = cls.depth_per_d * level.depth_factor * cut_d;
        let f = reach_factor(geometry);
        if f < 1.0 {
            // A long reach deflects: cut shallower, and never below the chip
            // floor. In wood and plastic the chip eases off too.
            let ld = geometry.shoulder_length / d;
            if is_metal(cls) {
                if f < SLENDER_FACTOR {
                    return Err(format!(
                        "No suggestion: reach {ld:.1} × D is too slender to cut metal dry."
                    ));
                }
                depth *= f * f;
                notes.push(format!("Long reach ({ld:.1} × D): depth eased."));
            } else {
                depth *= f.sqrt();
                chip = chip_floor(cls, cut_d).max(chip * f.sqrt());
                notes.push(format!("Long reach ({ld:.1} × D): depth and chip eased."));
            }
        }
        if cutter == Cutter::BallEnd {
            depth = depth.min(d / 2.0);
        }
        if v_bit {
            let v_height = (d - tip) / 2.0 / tan;
            if rounder {
                // A form tool cuts its whole radius.
                depth = v_height;
                feed_max = if is_metal(cls) {
                    CORNER_ROUNDER_METAL_FEED_MAX
                } else {
                    CORNER_ROUNDER_FEED_MAX
                };
            } else if let Some(chamfer_depth) = cls.chamfer_depth {
                depth = chamfer_depth.min(v_height);
                if let Some(chamfer_chip) = cls.chamfer_chip {
                    base_chip = Some(chip);
                    chip = cls.chip_max.min(chip.max(chamfer_chip * level.chip_factor));
                    notes.push("A chamfer in metal cuts a shallow edge: chip load from a field result. A 90° Ø3.175 2F chamfered 6082 at 600 mm/min in passes of about 0.14 mm.".into());
                }
            } else {
                depth = (depth * V_DEPTH_SHARE).min(v_height);
            }
            if d > BIG_V_DIAMETER {
                feed_max = feed_max.min(BIG_V_FEED_MAX);
            }
        } else if let (1, true, Some((factor, one_max))) = (
            z,
            ONE_FLUTE_D.0 <= d && d <= ONE_FLUTE_D.1,
            cls.one_flute_chip,
        ) {
            base_chip = Some(chip);
            chip = one_max.min(chip.max(chip * factor));
            notes.push("A 1-flute cutter clears its chip easily: chip load raised. A Ø3.175 1F slotted 6082 8.5 mm deep at 500 mm/min, 0.2 mm a pass (0.042 mm/tooth).".into());
        }
    }
    if geometry.flute_length > 0.0 {
        depth = depth.min(geometry.flute_length);
    } else if !engraver {
        notes.push(NOTE_FLUTE_UNKNOWN.to_string());
    }
    let rpm = spindle(cls, options.lubricated, cut_d, 1.0, &options.spindle)?;
    // A narrow cut in metal wants more speed than a spindle has. Wood and
    // plastic run at the spindle's most whatever the width.
    if ball.is_some() && cut_d < d - 0.005 && is_metal(cls) {
        let wanted = floor_to(
            surface_speed(cls, options.lubricated) * 1000.0 / (std::f64::consts::PI * cut_d),
            100.0,
        );
        if wanted > options.spindle.rpm_max as f64 && rpm == options.spindle.rpm_max {
            notes.push(format!(
                "That narrow a cut would want {} rpm: the spindle's most, {}, is suggested.",
                wanted as i64, options.spindle.rpm_max
            ));
        }
    }
    // What the edge allows, before the full slot's power.
    let mut feed = (chip * z as f64 * rpm as f64).min(feed_max);
    let chip_feed = match base_chip {
        None => feed,
        Some(base) => (base * z as f64 * rpm as f64).min(feed_max),
    };
    if depth.is_nan() {
        return Err(NO_NUMBERS.into());
    }
    let depth = round_to(floor_to(depth, 0.01), 2).max(0.01);
    let cap = power_limit(level, rpm, &options.spindle);
    // A ball's slot is as wide as it cuts at that depth.
    let area = if ball.is_some() {
        cut_d * depth
    } else {
        slot_area(cutter, geometry, depth)
    };
    let power = cls.energy * area * feed / 60.0;
    let lowered = power > cap;
    if lowered {
        feed *= cap / power;
        notes.push(format!(
            "Feed lowered to stay within the {} W cap of the ~{} W spindle.",
            g(cap),
            SPINDLE_W
        ));
    }
    let mut feed_out = rate(feed)?;
    if ball.is_some() && !lowered {
        // Rounded down, a ball's chip at its edge, which the curve thins,
        // may come out a hair under the floor that was asked for: rounded
        // up instead, where the caps allow.
        let edge = |feed: i64| round_to(feed as f64 / (rpm * z) as f64 * slant, 4);
        let up = rate_up(feed)?;
        if edge(feed_out) < round_to(chip_floor(cls, cut_d), 4)
            && up as f64 <= feed_max
            && cls.energy * area * up as f64 / 60.0 <= cap
        {
            feed_out = up;
        }
    }
    let feed = feed_out;
    // A straight plunge goes in on the ball at the tip.
    let plunge_d = ball.as_ref().map_or(d, |b| 2.0 * b.radius);
    let plunge = rate(plunge_rate(
        cls,
        rpm,
        feed,
        options.ramping,
        drill_scale(plunge_d),
    ))?;
    if plunge < rate(plunge_rate(cls, rpm, feed, options.ramping, 1.0))? {
        notes.push(NOTE_SMALL_PLUNGE.to_string());
    }
    // A ball's stepover is the one that leaves ridges of `SCALLOP_HEIGHT`,
    // a hair under it rather than over.
    let stepover_mm = ball.as_ref().and_then(|b| {
        let mm = round_to(
            floor_to(b.tool.stepover_for_scallop(SCALLOP_HEIGHT)?, 0.0001),
            4,
        );
        Some(mm.max(0.0001))
    });
    if stepover_mm.is_some() {
        notes.push(scallop_note());
    }
    let cut = Cut {
        rpm,
        feed,
        plunge,
        stepover_pct: match stepover_mm {
            Some(mm) => round_to(floor_to(100.0 * mm / d, 0.01), 2),
            None if v_bit => 50.0,
            None => cls.stepover_pct,
        },
        stepover_mm,
        stepdown: depth,
    };
    Ok((cut, notes, cap, rate(chip_feed)?))
}

/// What a ball's suggestion says of its stepover.
fn scallop_note() -> String {
    format!("Stepover leaves ridges of {} mm.", g(SCALLOP_HEIGHT))
}

fn drill(
    geometry: &Geometry,
    cls: &MaterialClass,
    level: &Stop,
    lubricated: bool,
    range: &Spindle,
) -> Result<(Cut, Vec<String>, f64), String> {
    let d = geometry.diameter;
    let rpm = spindle(cls, lubricated, d, 0.5, range)?;
    let hole = std::f64::consts::PI * d.powi(2) / 4.0;
    let scale = drill_scale(d);
    let mut plunge = cls.drill_feed_per_rev * scale * rpm as f64;
    let mut peck = cls.drill_peck * scale;
    let mut notes = vec![
        "Drills: only spindle and plunge are suggested. Feed, stepover and stepdown are filled in only where this row is empty.".to_string(),
        NOTE_FIXED.to_string(),
    ];
    if let Some(share) = cls.drill_peck_per_d {
        peck = peck.min(share * d);
        notes.push(format!(
            "Peck about {} × D, with a full retract and a 1 s dwell in the clear after each, lubricated. A Ø1.15 in 6082 snapped dry at 0.29 mm pecks; 0.2 mm, lubricated, drilled 20 holes.",
            g(share)
        ));
    }
    let peck = round_to(floor_to(peck, 0.01), 2).max(0.01);
    let cap = power_limit(level, rpm, range);
    if cls.energy * hole * plunge / 60.0 > cap {
        plunge = cap * 60.0 / (cls.energy * hole);
        notes.push(format!(
            "Plunge lowered to stay within the {} W cap of the ~{} W spindle.",
            g(cap),
            SPINDLE_W
        ));
    }
    let plunge = rate(plunge)?;
    let cut = Cut {
        rpm,
        feed: plunge,
        plunge,
        stepover_pct: 50.0,
        stepover_mm: None,
        stepdown: peck,
    };
    Ok((cut, notes, cap))
}

fn thread_mill(
    geometry: &Geometry,
    cls: &MaterialClass,
    level: &Stop,
    name: Option<&str>,
    lubricated: bool,
    range: &Spindle,
) -> Result<(Cut, Vec<String>, f64), String> {
    let d = geometry.diameter;
    let (major, pitch) = thread_of(geometry, name)?;
    if major <= d {
        return Err(THREAD_TOO_SMALL.into());
    }
    // A light cut: 0.8 of the surface speed and no metal floor, but a hard
    // speed limit still holds.
    let rpm = rpm_for(
        surface_speed(cls, lubricated) * THREAD_SPEED_SHARE,
        d,
        range,
    )?;
    check_speed(cls, lubricated, d, rpm, THREAD_SPEED_SHARE)?;
    let chip = cls
        .chip_max
        .min(cls.thread_chip_min.max(cls.chip_per_mm * d));
    let edge_feed = chip * (geometry.flutes as i64) as f64 * rpm as f64;
    // An internal thread: the cutting edge travels farther than the tool
    // centre the feed is programmed at.
    let feed = rate(edge_feed * (major - d) / major)?;
    // The plunge is the descent into a pre-drilled hole.
    let plunge = feed.max(rate(PLUNGE_MIN_PER_REV * rpm as f64)?);
    let cut = Cut {
        rpm,
        feed,
        plunge,
        stepover_pct: 10.0,
        stepover_mm: None,
        stepdown: pitch,
    };
    let notes = vec![
        "Feed at the tool centre of an internal thread; stepdown is the pitch.".to_string(),
        NOTE_FIXED.to_string(),
    ];
    Ok((cut, notes, power_limit(level, rpm, range)))
}

/// Radial chip-thinning factor: how much thinner the chip is than the feed
/// per tooth at this radial engagement (1 at half the diameter or more).
pub fn thinning(stepover_pct: f64) -> f64 {
    let ae = stepover_pct / 100.0;
    if ae >= 0.5 {
        1.0
    } else {
        1.0 / (1.0 - (1.0 - 2.0 * ae).powi(2)).sqrt()
    }
}

/// Reshapes the conventional cut for adaptive clearing: its spindle and
/// plunge, a 12 % radial step, a deep stepdown and the feed raised for chip
/// thinning. Returns the cut, its notes, its power and the cap.
#[allow(clippy::too_many_arguments)]
fn adaptive(
    cutter: Cutter,
    geometry: &Geometry,
    cls: &MaterialClass,
    level: &Stop,
    base: &Cut,
    base_notes: &[String],
    chip_feed: i64,
    lubricated: bool,
    range: &Spindle,
) -> Result<(Cut, Vec<String>, f64, f64), String> {
    let d = geometry.diameter;
    let aluminum = cls.name == "aluminum";
    let mut notes = Vec::new();
    // The conventional feed is for near-full engagement: at 12 % the chip is
    // about 1.54 times thinner. It starts from what the edge allows: the
    // full slot's power limit is not this cut's.
    let factor = ADAPTIVE_THINNING_MAX.min(thinning(ADAPTIVE_STEPOVER_PCT));
    // A ball end stays within its radius, as its conventional depth does.
    let mut depth = if cutter == Cutter::BallEnd {
        d / 2.0
    } else {
        ADAPTIVE_DEPTH_D * d
    };
    if geometry.flute_length > 0.0 {
        depth = depth.min(ADAPTIVE_DEPTH_FLUTE * geometry.flute_length);
    } else if cutter != Cutter::BallEnd {
        notes.push(if aluminum {
            NOTE_FLUTE_UNKNOWN.to_string()
        } else {
            "Flute length unknown: stepdown is 2 × D, not checked against the flutes.".to_string()
        });
    }
    let rpm = base.rpm;
    let cap = power_limit(level, rpm, range);
    let mut feed = (chip_feed as f64 * factor).min(level.feed_max);
    if aluminum {
        let lube_d = cls.adaptive_depth_d_lubricated.filter(|_| lubricated);
        depth = depth
            .min(lube_d.unwrap_or(ALU_ADAPTIVE_DEPTH_D) * d)
            .min(ALU_ADAPTIVE_DEPTH_MAX);
        if lube_d.is_some() {
            notes.push("Lubricated: stepdown up to 1 × D (3 mm at most). A Ø1 ran 1 mm deep at 92 mm/min and a Ø3.175 3 mm at 300, both lubricated, in 6082.".into());
        }
        let chip_min = ALU_ADAPTIVE_CHIP_MIN * (d / ALU_ADAPTIVE_CHIP_D).min(1.0);
        let flutes = (geometry.flutes as i64) as f64;
        feed = feed.max((chip_min * factor * flutes * rpm as f64).min(level.feed_max));
        // Over the heat limit the depth gives way: a lower feed would thin
        // the chip again.
        depth = depth.min(
            ALU_ADAPTIVE_POWER_W * 60.0 / (cls.energy * ADAPTIVE_STEPOVER_PCT / 100.0 * d * feed),
        );
        notes.push(format!(
            "Dry aluminium is limited by heat: stepdown at most {} mm, less to stay within about {} W. Brush on a little lubricant (IPA or WD-40) every few minutes. A 6 mm 3-flute ran at 800 mm/min, 3 mm deep, lubricated; 550 at 6 mm, dry, welded a flute.",
            g(ALU_ADAPTIVE_DEPTH_MAX),
            g(ALU_ADAPTIVE_POWER_W)
        ));
    }
    let area = ADAPTIVE_STEPOVER_PCT / 100.0 * d * depth;
    if cls.energy * area * feed / 60.0 > cap {
        feed *= cap / (cls.energy * area * feed / 60.0);
        notes.push(format!(
            "Feed lowered to stay within the {} W cap of the ~{} W spindle.",
            g(cap),
            SPINDLE_W
        ));
    }
    let feed = rate(feed)?;
    if depth.is_nan() {
        return Err(NO_NUMBERS.into());
    }
    let depth = round_to(floor_to(depth, 0.01), 2).max(0.01);
    // The conventional flute-length note is about its own stepdown.
    notes.extend(
        base_notes
            .iter()
            .filter(|note| *note != NOTE_FLUTE_UNKNOWN)
            .cloned(),
    );
    let cut = Cut {
        rpm,
        // The conventional plunge, never above a feed the power check lowered.
        plunge: base.plunge.min(feed),
        feed,
        stepover_pct: ADAPTIVE_STEPOVER_PCT,
        stepover_mm: None,
        stepdown: depth,
    };
    Ok((cut, notes, cls.energy * area * feed as f64 / 60.0, cap))
}

fn none(reason: String, options: &Options, cls: Option<&MaterialClass>) -> Suggestion {
    Suggestion {
        status: Status::None,
        reason: Some(reason),
        values: None,
        fields: Vec::new(),
        class_label: cls.map(|c| c.label),
        chip_load: None,
        surface_speed: None,
        power_w: None,
        power_limit_w: None,
        spindle_w: SPINDLE_W,
        notes: Vec::new(),
        untested: false,
        options: *options,
    }
}

fn join(first: &str, rest: Option<String>) -> String {
    match rest {
        None => first.to_string(),
        Some(rest) => format!("{first} {rest}"),
    }
}

/// `full_width`: a ball end mill sized as a slot as wide as its diameter,
/// as the tooling library sizes it. An adaptive cut with a ball end mill is
/// always so: it goes as deep as the ball's radius, where it cuts its whole
/// width.
fn unchecked(
    cutter: Cutter,
    geometry: &Geometry,
    material: &str,
    options: &Options,
    name: Option<&str>,
    full_width: bool,
) -> Result<Suggestion, String> {
    let full_width = full_width || (options.adaptive && cutter == Cutter::BallEnd);
    let level = stop(options.level);
    if let Some(problem) = geometry_problem(cutter, geometry, name) {
        return Err(problem);
    }
    let cls = class_of(material).ok_or("No suggestion: the model doesn't cover this material.")?;
    let (mut cut, fields, mut notes, mut cap, chip_feed) = match cutter {
        Cutter::Drill => {
            let (cut, notes, cap) =
                drill(geometry, cls, &level, options.lubricated, &options.spindle)?;
            let feed = cut.feed;
            (cut, DRILL_FIELDS.to_vec(), notes, cap, feed)
        }
        Cutter::ThreadMill => {
            let (cut, notes, cap) = thread_mill(
                geometry,
                cls,
                &level,
                name,
                options.lubricated,
                &options.spindle,
            )?;
            let feed = cut.feed;
            (cut, FIELDS.to_vec(), notes, cap, feed)
        }
        _ => {
            let (cut, notes, cap, chip_feed) =
                mill(cutter, geometry, cls, &level, options, name, full_width)?;
            (cut, FIELDS.to_vec(), notes, cap, chip_feed)
        }
    };
    // The geometry's own problems come first.
    if options.adaptive && !matches!(cutter, Cutter::FlatEnd | Cutter::BallEnd) {
        return Err(
            "No suggestion: Adaptive rows are suggested for flat and ball end mills only.".into(),
        );
    }
    let mut caution = level.untested.then(|| {
        format!(
            "Untested: the {} stop follows the model's reasoning but hasn't been test-cut on a Carvera.",
            level.label
        )
    });
    let mut power = None;
    if options.adaptive {
        let (reshaped, reshaped_notes, cut_power, reshaped_cap) = adaptive(
            cutter,
            geometry,
            cls,
            &level,
            &cut,
            &notes,
            chip_feed,
            options.lubricated,
            &options.spindle,
        )?;
        (cut, notes, cap) = (reshaped, reshaped_notes, reshaped_cap);
        power = Some(cut_power);
        caution = Some(join(ADAPTIVE_CAUTION, caution));
    }
    if cutter == Cutter::ThreadMill && thread_of(geometry, name)?.0 < SMALL_THREAD_D {
        caution = Some(join(
            "Untested: the model's feed for a thread under M2 hasn't been cut. An M1.4×0.3 in 6082 ran at 20 mm/min in 3 radial passes, lubricated; start there.",
            caution,
        ));
    }
    if cutter == Cutter::Drill && geometry.diameter < SMALL_DRILL_D {
        caution = Some(join(
            &format!(
                "Untested: under Ø{} mm the feed per revolution and peck shrink with the diameter, with no test cut behind them. These drills snap easily: check the runout first.",
                g(SMALL_DRILL_D)
            ),
            caution,
        ));
    }
    if notes.iter().any(|note| note == NOTE_SMALL_PLUNGE) {
        caution = Some(join(
            &format!(
                "Untested: under Ø{} mm a straight plunge is held to half the feed per revolution of a drill this size, even under the {} mm/rev that keeps a tool from rubbing, with no test cut behind it. Ramp in if the operation can.",
                g(SMALL_DRILL_D),
                g(PLUNGE_MIN_PER_REV)
            ),
            caution,
        ));
    }
    if let Some(ball) = ball_of(cutter, geometry).filter(|b| b.tapered) {
        caution = Some(join(
            &format!(
                "Untested: a tapered ball is this app's own reckoning, with no test cut behind it. It is taken to bend as a cylinder of its width {}% of the way up its reach, Ø{} mm here.",
                g(TAPER_STIFF_SHARE * 100.0),
                g(round_to(ball.stiff_d, 2))
            ),
            caution,
        ));
    }
    // An untested class: its caution comes first.
    if let Some(class_caution) = cls.caution {
        caution = Some(join(class_caution, caution));
    }

    // Makera CAM misreads a byte of value 13: such numbers are rounded down.
    let values = Values {
        rpm: cam_readable(cut.rpm),
        feed: cam_readable(cut.feed),
        plunge: cam_readable(cut.plunge),
        stepover_pct: cut.stepover_pct,
        stepover_mm: cut
            .stepover_mm
            .unwrap_or_else(|| round_to(cut.stepover_pct * geometry.diameter / 100.0, 4)),
        stepdown: cut.stepdown,
    };
    let out = readouts_as(
        cutter,
        geometry,
        material,
        values.rpm,
        values.feed as f64,
        values.plunge as f64,
        values.stepdown,
        name,
        full_width,
    )
    .ok_or(NO_NUMBERS)?;
    Ok(Suggestion {
        status: if caution.is_some() {
            Status::Caution
        } else {
            Status::Ok
        },
        untested: caution.is_some(),
        reason: caution,
        values: Some(values),
        fields,
        class_label: Some(out.class_label),
        chip_load: Some(out.chip_load),
        surface_speed: Some(out.surface_speed),
        // A cut narrower than the full slot has its own power.
        power_w: Some(power.map_or(out.power_w, |p| round_to(p, 1))),
        power_limit_w: Some(round_to(cap, 1)),
        spindle_w: SPINDLE_W,
        notes,
        options: *options,
    })
}

/// A starting point for one tool and material at one stop. A status of
/// `None` says why there is none. What comes back keeps its promises:
/// finite numbers, within the power cap.
pub fn suggest(
    cutter: Cutter,
    geometry: &Geometry,
    material: &str,
    options: &Options,
    name: Option<&str>,
) -> Suggestion {
    suggest_as(cutter, geometry, material, options, name, false)
}

/// `suggest`; with `full_width`, a ball end mill is sized as the tooling
/// library sizes it, as a slot as wide as its diameter (`unchecked`).
fn suggest_as(
    cutter: Cutter,
    geometry: &Geometry,
    material: &str,
    options: &Options,
    name: Option<&str>,
    full_width: bool,
) -> Suggestion {
    let s = match unchecked(cutter, geometry, material, options, name, full_width) {
        Ok(s) => s,
        Err(reason) => return none(reason, options, None),
    };
    let finite = s.values.as_ref().is_some_and(|v| {
        [v.stepover_pct, v.stepover_mm, v.stepdown]
            .iter()
            .chain(&[s.chip_load, s.surface_speed, s.power_w].map(|n| n.unwrap_or(f64::NAN)))
            .all(|n| n.is_finite())
    });
    if !finite {
        return none(NO_NUMBERS.into(), options, None);
    }
    // The feed can't go below 1 mm/min to fit.
    if s.power_w > s.power_limit_w {
        return none(
            "No suggestion: no cut with this geometry stays within the power cap.".into(),
            options,
            None,
        );
    }
    s
}

/// A suggestion for a tool of the app's list.
pub fn suggest_for(tool: &Tool, material: &str, options: &Options) -> Suggestion {
    let (cutter, geometry) = cutter_of(tool);
    suggest(cutter, &geometry, material, options, Some(&tool.name))
}

/// Whether lubrication can change this material's suggestion.
pub fn lubrication_matters(material: &str) -> bool {
    class_of(material).is_some_and(|cls| {
        cls.surface_speed_lubricated.is_some() || cls.adaptive_depth_d_lubricated.is_some()
    })
}

/// Whether the model covers a material at all.
pub fn covers(material: &str) -> bool {
    class_of(material).is_some()
}

/// A conventional end-mill suggestion as a full-width cut: a stepover of
/// the whole diameter. The model already sizes every conventional cut for a
/// full slot, so only the stepover moves; an adaptive one keeps its own.
pub fn as_slot(mut suggestion: Suggestion, geometry: &Geometry) -> Suggestion {
    if suggestion.options.adaptive {
        return suggestion;
    }
    if let Some(values) = &mut suggestion.values {
        values.stepover_pct = 100.0;
        values.stepover_mm = round_to(geometry.diameter, 4);
    }
    // A ball's stepover from its scallop is no longer the one given.
    let scallop = scallop_note();
    suggestion.notes.retain(|note| *note != scallop);
    suggestion
}

/// The suggestion at each of the five stops, gentlest first.
pub fn suggest_stops(
    tool: &Tool,
    material: &str,
    ramping: bool,
    adaptive: bool,
    lubricated: bool,
    spindle: Spindle,
) -> Vec<Suggestion> {
    [
        Level::Gentle,
        Level::SlotSafe,
        Level::Standard,
        Level::Firm,
        Level::Aggressive,
    ]
    .into_iter()
    .map(|level| {
        let options = Options {
            level,
            ramping,
            adaptive,
            lubricated,
            spindle,
        };
        suggest_for(tool, material, &options)
    })
    .collect()
}

/// The cross-section of a full slot as a row's own power is worked out from
/// it: `depth × (width + depth × tan)`, or `round × depth²` for a corner
/// rounder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotShape {
    pub width: f64,
    pub tan: f64,
    pub round: f64,
}

/// What a row's own values are checked against, outside any stop: the
/// class's chip-load band at this cutting diameter, its specific cutting
/// energy with the full slot's cross-section, and the hardest stop's power
/// cap at the top spindle speed (proportionally less below it).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub class_label: &'static str,
    pub chip_floor: f64,
    pub chip_max: f64,
    /// The diameter the band is for: a V-bit's is halfway between its tip
    /// and its body.
    pub cut_diameter: f64,
    pub energy: f64,
    pub slot: SlotShape,
    pub power_cap_w: f64,
    pub rpm_max: i64,
}

/// The limits for a cutter in a material. `None` where there is no model,
/// and for drills, thread mills and engravers, which follow one fixed rule.
/// A ball end mill's are those of its whole width, as deep as its radius:
/// no depth is given here, and the width it cuts is less above that, which
/// `check_row` holds a row to. A tapered ball has none: the width it cuts
/// runs from its tip's to its diameter with the depth.
pub fn limits(
    cutter: Cutter,
    geometry: &Geometry,
    material: &str,
    name: Option<&str>,
    range: &Spindle,
) -> Option<Limits> {
    if !matches!(cutter, Cutter::FlatEnd | Cutter::BallEnd | Cutter::VBit)
        || geometry_problem(cutter, geometry, None).is_some()
    {
        return None;
    }
    let cls = class_of(material)?;
    if is_engraver(cutter, geometry, name) {
        return None;
    }
    let v_bit = cutter == Cutter::VBit;
    let one_flute = !v_bit
        && geometry.flutes as i64 == 1
        && ONE_FLUTE_D.0 <= geometry.diameter
        && geometry.diameter <= ONE_FLUTE_D.1;
    // What the 1-flute suggestion may reach, where it applies.
    let chip_max = cls
        .one_flute_chip
        .filter(|_| one_flute)
        .map_or(cls.chip_max, |(_, one_max)| one_max);
    let cut_d = if v_bit {
        (geometry.diameter + geometry.tip_diameter) / 2.0
    } else {
        geometry.diameter
    };
    let slot = if corner_rounder(cutter, geometry) {
        SlotShape {
            width: 0.0,
            tan: 0.0,
            round: round_to(1.0 - std::f64::consts::FRAC_PI_4, 6),
        }
    } else {
        SlotShape {
            width: if v_bit {
                geometry.tip_diameter
            } else {
                geometry.diameter
            },
            tan: if v_bit {
                round_to((geometry.tip_angle / 2.0).to_radians().tan(), 6)
            } else {
                0.0
            },
            round: 0.0,
        }
    };
    let out = Limits {
        class_label: cls.label,
        chip_floor: round_to(chip_floor(cls, cut_d), 4),
        chip_max,
        cut_diameter: cut_d,
        energy: cls.energy,
        slot,
        power_cap_w: stop(Level::Aggressive).power_w,
        rpm_max: range.rpm_max,
    };
    let finite = [
        out.chip_floor,
        out.chip_max,
        out.energy,
        out.slot.width,
        out.slot.tan,
        out.slot.round,
    ]
    .iter()
    .all(|n| n.is_finite());
    finite.then_some(out)
}

const LEVELS: [Level; 5] = [
    Level::Gentle,
    Level::SlotSafe,
    Level::Standard,
    Level::Firm,
    Level::Aggressive,
];

/// The key of one combination of stop and ways of cutting among a row's
/// suggestions, such as `firm+ramp+adaptive+lube`.
pub fn combo_key(options: &Options) -> String {
    let level = match options.level {
        Level::Gentle => "gentle",
        Level::SlotSafe => "slot_safe",
        Level::Standard => "standard",
        Level::Firm => "firm",
        Level::Aggressive => "aggressive",
    };
    format!(
        "{level}{}{}{}",
        if options.ramping { "+ramp" } else { "" },
        if options.adaptive { "+adaptive" } else { "" },
        if options.lubricated { "+lube" } else { "" }
    )
}

/// Everything the model has for one cutting row, so that a screen can switch
/// between the combinations without asking again.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Whether the model knows the material at all.
    pub covered: bool,
    /// The combination to start from: the profile's, or the plain Slot-safe.
    pub default: String,
    /// Every stop, with and without a ramped entry and adaptive clearing
    /// and, where lubrication changes anything, with and without it: 40
    /// suggestions, else 20, by `combo_key` (without `+lube` in the latter
    /// case).
    pub combos: BTreeMap<String, Suggestion>,
    pub limits: Option<Limits>,
    /// Whether lubrication changes anything for this material.
    pub lubrication: bool,
}

/// The suggestions for a row of a tool: in `material` (one the model knows),
/// on `profile` when it has one. A profile for full-width cuts gives end
/// mills a stepover of the whole diameter.
pub fn suggest_entry(
    tool: &Tool,
    material: &str,
    profile: Option<&Profile>,
    spindle: Spindle,
) -> Entry {
    let (cutter, geometry) = cutter_of(tool);
    let name = Some(tool.name.as_str());
    let lubrication = lubrication_matters(material);
    let slot =
        profile.is_some_and(|p| p.slot) && matches!(cutter, Cutter::FlatEnd | Cutter::BallEnd);
    let mut combos = BTreeMap::new();
    for level in LEVELS {
        for ramping in [false, true] {
            for adaptive in [false, true] {
                for lubricated in [false, true] {
                    if lubricated && !lubrication {
                        continue;
                    }
                    let options = Options {
                        level,
                        ramping,
                        adaptive,
                        lubricated,
                        spindle,
                    };
                    let mut s = suggest(cutter, &geometry, material, &options, name);
                    if slot {
                        s = as_slot(s, &geometry);
                    }
                    combos.insert(combo_key(&options), s);
                }
            }
        }
    }
    let default = profile.map_or_else(Options::default, |p| Options {
        level: p.level.unwrap_or(Level::SlotSafe),
        ramping: p.ramping,
        adaptive: p.is_adaptive(),
        lubricated: p.lubricated,
        spindle,
    });
    Entry {
        covered: covers(material),
        default: combo_key(&default),
        combos,
        limits: limits(cutter, &geometry, material, name, &spindle),
        lubrication,
    }
}

/// What a row's own numbers come to, and what the model has against them.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowCheck {
    /// Whether the model knows the material at all.
    pub covered: bool,
    /// Whether lubrication changes this material's suggestions.
    pub lubrication_matters: bool,
    pub class_label: Option<&'static str>,
    /// mm per tooth.
    pub chip_load: Option<f64>,
    /// m/min.
    pub surface_speed: Option<f64>,
    /// W, were the row run as a full-width slot.
    pub power_w: Option<f64>,
    /// The band a chip load should stay in. `None` for drills, thread mills
    /// and engravers, which follow one fixed rule, and where the model has
    /// nothing to say about the geometry.
    pub chip_floor: Option<f64>,
    pub chip_max: Option<f64>,
    /// The most a full-width slot may take at the row's spindle speed: the
    /// cap of the hardest stop.
    pub power_cap_w: Option<f64>,
    /// What is wrong with the numbers, in plain words.
    pub warnings: Vec<String>,
}

/// Holds a cutting row of a tool against the model: its chip load against
/// the material's band, and a full slot's power against the hardest stop's
/// cap. A row within both may still be far from any suggestion; the stops
/// say where it sits.
///
/// A row for adaptive clearing (`adaptive`) is never run as a full slot: its
/// power is that of its own `stepover` (mm), and its chip, thinned by the
/// light sideways cut, is not held to the band.
#[allow(clippy::too_many_arguments)]
pub fn check_row(
    tool: &Tool,
    material: &str,
    rpm: u32,
    feed: f64,
    plunge: f64,
    stepover: f64,
    stepdown: f64,
    adaptive: bool,
    spindle: Spindle,
) -> RowCheck {
    let range = &spindle;
    let (cutter, geometry) = cutter_of(tool);
    let name = Some(tool.name.as_str());
    let mut check = RowCheck {
        covered: covers(material),
        lubrication_matters: lubrication_matters(material),
        class_label: None,
        chip_load: None,
        surface_speed: None,
        power_w: None,
        chip_floor: None,
        chip_max: None,
        power_cap_w: None,
        warnings: Vec::new(),
    };
    let Some(cls) = class_of(material) else {
        return check;
    };
    check.class_label = Some(cls.label);
    if rpm == 0 || geometry_problem(cutter, &geometry, name).is_some() {
        return check;
    }
    // An adaptive cut with a ball end mill is sized at its whole width, as
    // its suggestion is (`unchecked`).
    let Some(out) = readouts_as(
        cutter,
        &geometry,
        material,
        i64::from(rpm),
        feed,
        plunge,
        stepdown,
        name,
        adaptive && cutter == Cutter::BallEnd,
    ) else {
        return check;
    };
    let finite = [out.chip_load, out.surface_speed, out.power_w]
        .iter()
        .all(|n| n.is_finite());
    if !finite {
        return check;
    }
    check.chip_load = Some(out.chip_load);
    check.surface_speed = Some(out.surface_speed);
    let power = if adaptive {
        round_to(cls.energy * stepover * stepdown * feed / 60.0, 1)
    } else {
        out.power_w
    };
    if !power.is_finite() {
        return check;
    }
    check.power_w = Some(power);

    let judged = matches!(
        cutter,
        Cutter::FlatEnd | Cutter::BallEnd | Cutter::TaperedBall | Cutter::VBit
    ) && !is_engraver(cutter, &geometry, name);
    if !judged {
        return check;
    }
    let v_bit = cutter == Cutter::VBit;
    // A ball is held to the band of a cutter as wide as it cuts at the row's
    // depth, with the chip its curve leaves at the edge (`Ball::slant`).
    let ball = ball_of(cutter, &geometry).map(|b| {
        let width = b.width_at_or_whole(stepdown);
        (width, b.slant(width))
    });
    let cut_d = match ball {
        Some((width, _)) => width,
        None if v_bit => (geometry.diameter + geometry.tip_diameter) / 2.0,
        None => geometry.diameter,
    };
    let one_flute = !v_bit
        && cutter != Cutter::TaperedBall
        && geometry.flutes as i64 == 1
        && ONE_FLUTE_D.0 <= geometry.diameter
        && geometry.diameter <= ONE_FLUTE_D.1;
    let floor = round_to(chip_floor(cls, cut_d), 4);
    // What the 1-flute suggestion may reach, where it applies.
    let max = cls
        .one_flute_chip
        .filter(|_| one_flute)
        .map_or(cls.chip_max, |(_, one_max)| one_max);
    let cap = round_to(
        power_limit(&stop(Level::Aggressive), i64::from(rpm), range),
        1,
    );
    check.power_cap_w = Some(cap);
    if adaptive {
        if power > cap {
            check.warnings.push(format!(
                "At this stepover and depth the cut takes about {} W, over the {} W the hardest stop allows at {rpm} rpm. Cut shallower or feed slower.",
                g(power),
                g(cap)
            ));
        }
        return check;
    }
    check.chip_floor = Some(floor);
    check.chip_max = Some(max);

    if let Some((width, slant)) = ball {
        let z = (geometry.flutes as i64).max(1) as f64;
        let edge = round_to(feed / (f64::from(rpm) * z) * slant, 4);
        let wide = g(round_to(width, 2));
        if edge < floor {
            check.warnings.push(format!(
                "Cutting {wide} mm wide, the ball takes a chip of {} mm at its edge, under the {} mm this tool needs in {}: it may rub and burn. Feed faster, or turn the spindle slower.",
                g(edge),
                g(floor),
                cls.label.to_lowercase()
            ));
        } else if edge > max {
            check.warnings.push(format!(
                "Cutting {wide} mm wide, the ball takes a chip of {} mm at its edge, over the {} mm the model allows in {}. Feed slower.",
                g(edge),
                g(max),
                cls.label.to_lowercase()
            ));
        }
    } else if out.chip_load < floor {
        check.warnings.push(format!(
            "The chip is {} mm per tooth, under the {} mm this tool needs in {}: it may rub and burn. Feed faster, or turn the spindle slower.",
            g(out.chip_load),
            g(floor),
            cls.label.to_lowercase()
        ));
    } else if out.chip_load > max {
        check.warnings.push(format!(
            "The chip is {} mm per tooth, over the {} mm the model allows in {}. Feed slower.",
            g(out.chip_load),
            g(max),
            cls.label.to_lowercase()
        ));
    }
    if power > cap {
        check.warnings.push(format!(
            "As a full-width cut this takes about {} W, over the {} W the hardest stop allows at {rpm} rpm. Cut shallower or feed slower.",
            g(power),
            g(cap)
        ));
    }
    check
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_groove_follows_the_kind_of_bit_not_its_shape() {
        // A V-bit with a wide flat is still a V-bit: a V groove, flat and all.
        let mut v = Tool::new("90° V Ø12", ToolKind::VBit, 12.0);
        v.tip_angle = Some(90.0);
        v.tip_diameter = Some(1.0);
        assert!((groove_area(&v, 1.0) - 2.0).abs() < 1e-9);
        // A corner-rounding bit is a 90° cone of its height, whatever its tip.
        let mut r = Tool::new("R3", ToolKind::CornerRound, 9.0);
        r.corner_radius = Some(3.0);
        r.tip_diameter = Some(3.0);
        assert!((groove_area(&r, 1.0) - 4.0).abs() < 1e-9);
        r.tip_diameter = Some(0.5);
        assert!((groove_area(&r, 1.0) - 1.5).abs() < 1e-9);
    }
    use serde_json::Value;

    fn end_mill() -> Tool {
        let mut tool = Tool::new("Ø6×18 3F", ToolKind::FlatEnd, 6.0);
        tool.flutes = Some(3);
        tool.flute_length = Some(18.0);
        tool
    }

    #[test]
    fn the_stops_run_from_gentle_to_aggressive() {
        let stops = suggest_stops(
            &end_mill(),
            "hardwood",
            false,
            false,
            false,
            Spindle::default(),
        );
        let feeds: Vec<i64> = stops
            .iter()
            .map(|s| s.values.as_ref().unwrap().feed)
            .collect();
        assert_eq!(stops.len(), 5);
        assert!(feeds.windows(2).all(|pair| pair[0] <= pair[1]), "{feeds:?}");
        assert_eq!(stops[1].status, Status::Ok);
        assert_eq!(stops[1].options.level, Level::SlotSafe);
        assert_eq!(stops[0].status, Status::Caution);
        // A material the model does not know has no stops to offer.
        let none = suggest_stops(&end_mill(), "oak", false, false, false, Spindle::default());
        assert!(none.iter().all(|s| s.status == Status::None));
    }

    #[test]
    fn a_suggested_row_passes_its_own_check() {
        for material in ["softwood", "hardwood", "plastic", "aluminum", "brass"] {
            for s in suggest_stops(
                &end_mill(),
                material,
                false,
                false,
                false,
                Spindle::default(),
            ) {
                let v = s.values.unwrap();
                let check = check_row(
                    &end_mill(),
                    material,
                    v.rpm as u32,
                    v.feed as f64,
                    v.plunge as f64,
                    2.4,
                    v.stepdown,
                    false,
                    Spindle::default(),
                );
                assert_eq!(check.warnings, Vec::<String>::new(), "{material}");
                assert_eq!(check.chip_load, s.chip_load);
                assert_eq!(check.power_w, s.power_w);
            }
        }
    }

    #[test]
    fn a_row_is_held_to_the_chip_band_and_the_power_cap() {
        let tool = end_mill();
        let rubbing = check_row(
            &tool,
            "hardwood",
            12000,
            300.0,
            100.0,
            2.4,
            1.0,
            false,
            Spindle::default(),
        );
        assert_eq!(rubbing.chip_load, Some(0.0083));
        assert_eq!(
            (rubbing.chip_floor, rubbing.chip_max),
            (Some(0.02), Some(0.1))
        );
        assert!(rubbing.warnings[0].contains("may rub"), "{rubbing:?}");

        let heavy = check_row(
            &tool,
            "hardwood",
            12000,
            2400.0,
            200.0,
            2.4,
            12.0,
            false,
            Spindle::default(),
        );
        assert_eq!(heavy.power_cap_w, Some(120.0));
        assert!(heavy.warnings.iter().any(|w| w.contains("over the 120 W")));

        // At a lower speed the spindle has less to give.
        let slow = check_row(
            &tool,
            "hardwood",
            6000,
            1200.0,
            200.0,
            2.4,
            1.0,
            false,
            Spindle::default(),
        );
        assert_eq!(slow.power_cap_w, Some(60.0));

        let thick = check_row(
            &tool,
            "aluminum",
            12000,
            2000.0,
            200.0,
            2.4,
            0.1,
            false,
            Spindle::default(),
        );
        assert!(thick.warnings[0].contains("Feed slower"), "{thick:?}");
    }

    #[test]
    fn an_adaptive_row_is_judged_at_its_own_stepover() {
        let tool = end_mill();
        // 800 mm/min, 3 mm deep: far over the cap as a slot, well under it
        // at a stepover of 0.72 mm.
        let slot = check_row(
            &tool,
            "aluminum",
            12000,
            800.0,
            180.0,
            0.72,
            3.0,
            false,
            Spindle::default(),
        );
        assert!(slot.warnings.iter().any(|w| w.contains("full-width")));
        let adaptive = check_row(
            &tool,
            "aluminum",
            12000,
            800.0,
            180.0,
            0.72,
            3.0,
            true,
            Spindle::default(),
        );
        assert_eq!(adaptive.power_w, Some(28.8));
        assert_eq!(adaptive.warnings, Vec::<String>::new());
        assert_eq!(
            (adaptive.chip_floor, adaptive.power_cap_w),
            (None, Some(120.0))
        );
        let heavy = check_row(
            &tool,
            "aluminum",
            12000,
            3000.0,
            180.0,
            3.0,
            6.0,
            true,
            Spindle::default(),
        );
        assert!(heavy.warnings[0].contains("At this stepover"), "{heavy:?}");
    }

    #[test]
    fn what_the_model_cannot_judge_gets_numbers_at_most() {
        // A material it does not know.
        let unknown = check_row(
            &end_mill(),
            "oak",
            12000,
            600.0,
            100.0,
            2.4,
            1.0,
            false,
            Spindle::default(),
        );
        assert!(!unknown.covered && unknown.chip_load.is_none());
        assert!(unknown.warnings.is_empty());

        // A drill follows one fixed rule: numbers, no band.
        let mut drill = Tool::new("Ø2.7 Drill", ToolKind::Drill, 2.7);
        drill.flutes = Some(2);
        drill.tip_angle = Some(118.0);
        let check = check_row(
            &drill,
            "aluminum",
            12000,
            100.0,
            100.0,
            2.4,
            0.4,
            false,
            Spindle::default(),
        );
        assert!(check.covered && check.lubrication_matters);
        assert!(check.surface_speed.is_some() && check.chip_floor.is_none());

        // Without a flute count there is no chip to speak of.
        let mut bare = end_mill();
        bare.flutes = None;
        let check = check_row(
            &bare,
            "hardwood",
            12000,
            600.0,
            100.0,
            2.4,
            1.0,
            false,
            Spindle::default(),
        );
        assert!(check.covered && check.chip_load.is_none());
        assert!(
            !check_row(
                &end_mill(),
                "hardwood",
                12000,
                600.0,
                100.0,
                2.4,
                1.0,
                false,
                Spindle::default()
            )
            .lubrication_matters
        );
    }

    #[test]
    fn a_tool_of_the_list_is_read_as_the_tooling_library_stores_it() {
        // A V-bit without a tip is a point; a corner-rounding bit is a V-bit
        // with a flat tip, which the model takes for a corner rounder.
        let mut v_bit = Tool::new("60° V", ToolKind::VBit, 12.0);
        v_bit.tip_angle = Some(60.0);
        let (cutter, geometry) = cutter_of(&v_bit);
        assert_eq!((cutter, geometry.tip_diameter), (Cutter::VBit, 0.0));

        let mut fillet = Tool::new("R1 Corner Round", ToolKind::CornerRound, 4.0);
        fillet.tip_diameter = Some(2.0);
        fillet.corner_radius = Some(1.0);
        fillet.flutes = Some(4);
        let (cutter, geometry) = cutter_of(&fillet);
        assert_eq!((cutter, geometry.tip_angle), (Cutter::VBit, 90.0));
        assert!(corner_rounder(cutter, &geometry));
        // It cuts its whole radius in one pass.
        let s = suggest_for(&fillet, "hardwood", &Options::default());
        assert_eq!(s.values.unwrap().stepdown, 1.0);

        // An end mill's shoulder is its flute length unless it says otherwise.
        let (_, geometry) = cutter_of(&end_mill());
        assert_eq!(geometry.shoulder_length, 18.0);
        assert_eq!(geometry.tip_diameter, 6.0);
    }

    /// The answers of the tooling library's own model for a spread of
    /// made-up tools, in every material class and at every stop.
    const REFERENCE: &str = include_str!("../tests/fixtures/feeds-reference.json");

    fn number(value: &Value) -> f64 {
        value
            .as_f64()
            .unwrap_or_else(|| panic!("not a number: {value}"))
    }

    #[test]
    fn the_model_answers_as_the_tooling_library_does() {
        let reference: Value = serde_json::from_str(REFERENCE).unwrap();
        let strings: Vec<&str> = reference["strings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        let text = |index: &Value| index.as_u64().map(|i| strings[i as usize].to_string());
        let results = reference["results"].as_array().unwrap();
        let rows = reference["rows"].as_array().unwrap();
        assert!(rows.len() > 400);

        let mut wrong = Vec::new();
        let mut count = 0;
        let mut library_balls = 0;
        for row in rows {
            let cutter = match row[0].as_str().unwrap() {
                "flat_end" => Cutter::FlatEnd,
                "ball_end" => Cutter::BallEnd,
                "v_bit" => Cutter::VBit,
                "drill" => Cutter::Drill,
                "thread_mill" => Cutter::ThreadMill,
                other => panic!("unknown cutter {other}"),
            };
            let name = row[1].as_str();
            let shape: Vec<f64> = row[2].as_array().unwrap().iter().map(number).collect();
            let geometry = Geometry {
                diameter: shape[0],
                tip_diameter: shape[1],
                tip_angle: shape[2],
                flutes: shape[3],
                flute_length: shape[4],
                shoulder_length: shape[5],
                thread_diameter: shape[6],
                pitch: shape[7],
            };
            let material = row[3].as_str().unwrap();

            let expected = row[4].as_array().map(|l| Limits {
                class_label: "",
                chip_floor: number(&l[1]),
                chip_max: number(&l[2]),
                cut_diameter: 0.0,
                energy: number(&l[3]),
                slot: SlotShape {
                    width: number(&l[4]),
                    tan: number(&l[5]),
                    round: number(&l[6]),
                },
                power_cap_w: number(&l[7]),
                rpm_max: l[8].as_i64().unwrap(),
            });
            let label = row[4]
                .as_array()
                .map(|l| l[0].as_str().unwrap().to_string());
            let got = limits(cutter, &geometry, material, name, &Spindle::default());
            let got_label = got.as_ref().map(|l| l.class_label.to_string());
            let bare = got.clone().map(|l| Limits {
                class_label: "",
                cut_diameter: 0.0,
                ..l
            });
            if bare != expected || got_label != label {
                wrong.push(format!("limits of {row}\n  got {got:?}"));
            }

            // Every combination, in the order the fixture was written in.
            let mut at = 0;
            for level in LEVELS {
                for ramping in [false, true] {
                    for adaptive in [false, true] {
                        for lubricated in [false, true] {
                            let case = &results[row[5][at].as_u64().unwrap() as usize];
                            at += 1;
                            count += 1;
                            let options = Options {
                                level,
                                ramping,
                                adaptive,
                                lubricated,
                                spindle: Spindle::default(),
                            };
                            // The tooling library sizes a ball end mill as
                            // a slot as wide as its diameter, at any depth:
                            // its conventional cuts are held to that model,
                            // which an adaptive cut, as deep as the ball's
                            // radius, still is. This app's own conventional
                            // ball, sized by the width it cuts, is held to
                            // it in `a_balls_cut_is_sized_by_the_width_it_cuts`.
                            let full_width = cutter == Cutter::BallEnd && !adaptive;
                            if full_width {
                                library_balls += 1;
                            }
                            let got =
                                suggest_as(cutter, &geometry, material, &options, name, full_width);
                            let status = match case[0].as_str().unwrap() {
                                "ok" => Status::Ok,
                                "caution" => Status::Caution,
                                _ => Status::None,
                            };
                            let values = case[2].as_array().map(|v| Values {
                                rpm: v[0].as_i64().unwrap(),
                                feed: v[1].as_i64().unwrap(),
                                plunge: v[2].as_i64().unwrap(),
                                stepover_pct: number(&v[3]),
                                stepover_mm: number(&v[4]),
                                stepdown: number(&v[5]),
                            });
                            let notes: Vec<String> = case[8]
                                .as_array()
                                .unwrap()
                                .iter()
                                .filter_map(text)
                                .collect();
                            let same = got.status == status
                                && got.reason == text(&case[1])
                                && got.values == values
                                && got.fields.len() as u64 == case[3].as_u64().unwrap()
                                && got.chip_load == case[4].as_f64()
                                && got.surface_speed == case[5].as_f64()
                                && got.power_w == case[6].as_f64()
                                && got.power_limit_w == case[7].as_f64()
                                && got.notes == notes
                                && got.untested == case[9].as_bool().unwrap();
                            if !same {
                                wrong.push(format!(
                                    "{} {material} {options:?}: {case}\n  got {got:?}",
                                    row[0]
                                ));
                            }
                        }
                    }
                }
            }
        }
        assert!(count > 16000);
        // 33 rows of ball end mills, 20 conventional combinations each.
        assert_eq!(library_balls, 33 * 20);
        assert!(
            wrong.is_empty(),
            "{} of {} differ, the first:\n{}",
            wrong.len(),
            count,
            wrong[..wrong.len().min(3)].join("\n")
        );
    }

    #[test]
    fn a_row_gets_every_combination_and_starts_at_its_profile() {
        let tool = end_mill();
        let plain = suggest_entry(&tool, "hardwood", None, Spindle::default());
        assert_eq!(
            (plain.default.as_str(), plain.combos.len()),
            ("slot_safe", 20)
        );
        assert!(plain.covered && !plain.lubrication && plain.limits.is_some());
        assert!(plain.combos.contains_key("firm+ramp+adaptive"));
        // Where lubrication changes the answer, every combination comes with and without it.
        let alu = suggest_entry(&tool, "aluminum", None, Spindle::default());
        assert_eq!(alu.combos.len(), 40);
        assert!(alu.lubrication && alu.combos.contains_key("gentle+ramp+adaptive+lube"));

        let profile = |key: &str, slot: bool| Profile {
            key: key.into(),
            label: key.into(),
            note: None,
            level: Some(Level::Firm),
            ramping: true,
            adaptive: None,
            lubricated: false,
            slot,
        };
        // The profile with the key `adaptive` is for adaptive clearing unless it says otherwise.
        let adaptive = suggest_entry(
            &tool,
            "hardwood",
            Some(&profile("adaptive", false)),
            Spindle::default(),
        );
        assert_eq!(adaptive.default, "firm+ramp+adaptive");
        // A profile for full-width cuts takes the whole diameter, except where the cut is adaptive.
        let slot = suggest_entry(
            &tool,
            "hardwood",
            Some(&profile("contour", true)),
            Spindle::default(),
        );
        assert_eq!(slot.default, "firm+ramp");
        let values = |key: &str| slot.combos[key].values.clone().unwrap();
        assert_eq!(
            (
                values("slot_safe").stepover_pct,
                values("slot_safe").stepover_mm
            ),
            (100.0, 6.0)
        );
        assert_eq!(values("slot_safe+adaptive").stepover_pct, 12.0);
        assert_eq!(
            values("slot_safe").feed,
            plain.combos["slot_safe"].values.clone().unwrap().feed
        );

        let unknown = suggest_entry(&tool, "oak", None, Spindle::default());
        assert!(!unknown.covered && unknown.limits.is_none());
        assert!(unknown.combos.values().all(|s| s.status == Status::None));
    }

    /// Everything the model says of every tool of the starter set that is not
    /// a ball, in every material, plain, on each profile and as a slot, and
    /// of every row it has: written down before balls were given widths of
    /// their own, and held to that fingerprint since, so that nothing of a
    /// flat end mill, a V-bit, a drill or a thread mill moves with them.
    #[test]
    fn what_the_model_says_of_every_tool_but_a_ball_is_what_it_said() {
        let library = crate::starter::library();
        let slot = Profile {
            key: "contour".into(),
            label: "Contour".into(),
            note: None,
            level: Some(Level::Firm),
            ramping: false,
            adaptive: None,
            lubricated: false,
            slot: true,
        };
        let mut profiles: Vec<Option<&Profile>> = vec![None, Some(&slot)];
        profiles.extend(library.profiles.iter().map(Some));
        let materials = [
            "softwood",
            "hardwood",
            "plastic",
            "pcb",
            "synthetic_stone",
            "aluminum",
            "brass",
            "copper",
            "titanium",
            "epoxy_tooling",
            "oak",
        ];
        let air = Spindle::of(&crate::project::Machine::default());
        let mut said = Vec::new();
        let mut tools = 0;
        for tool in &library.tools {
            if matches!(tool.kind, ToolKind::BallEnd | ToolKind::TaperedBall) {
                continue;
            }
            tools += 1;
            for material in materials {
                for profile in &profiles {
                    said.push(
                        serde_json::to_value(suggest_entry(tool, material, *profile, air)).unwrap(),
                    );
                }
            }
            for row in &tool.cutting {
                for adaptive in [false, true] {
                    said.push(
                        serde_json::to_value(check_row(
                            tool,
                            row.material.key(),
                            row.rpm,
                            row.feed,
                            row.plunge,
                            row.stepover,
                            row.stepdown,
                            adaptive,
                            air,
                        ))
                        .unwrap(),
                    );
                }
            }
        }
        assert_eq!(tools, 44);
        let text = serde_json::to_string(&said).unwrap();
        assert_eq!(
            crate::model::fingerprint(text.as_bytes()),
            "ff87462efdd362ca8d5d4ac09ce3a837f407744939c3ccae1c762c865c6573ba"
        );
    }

    fn ball(diameter: f64, flutes: u32, flute_length: f64) -> Tool {
        let mut tool = Tool::new(
            &format!("Ø{diameter} Ball {flutes}F"),
            ToolKind::BallEnd,
            diameter,
        );
        tool.flutes = Some(flutes);
        tool.flute_length = Some(flute_length);
        tool
    }

    /// The owner's kind of tapered ball: a 0.5 mm radius at the tip, a 10.4°
    /// taper, 3.175 mm at the top and 15 mm of flutes.
    fn tapered() -> Tool {
        let mut tool = Tool::new(
            "R0.5 10.4° Tapered Ball Ø3.175 2F",
            ToolKind::TaperedBall,
            3.175,
        );
        tool.flutes = Some(2);
        tool.flute_length = Some(15.0);
        tool.tip_diameter = Some(1.0);
        tool.tip_angle = Some(10.4);
        tool
    }

    fn values(s: &Suggestion) -> &Values {
        s.values
            .as_ref()
            .unwrap_or_else(|| panic!("no values: {:?}", s.reason))
    }

    /// The model's rounding of a feed: down to 10 from 100 mm/min, else to 1.
    fn down(feed: f64) -> i64 {
        rate(feed).unwrap()
    }

    #[test]
    fn a_balls_cut_is_sized_by_the_width_it_cuts() {
        let tool = ball(3.0, 2, 9.0);
        let (cutter, geometry) = cutter_of(&tool);
        let plain = Options::default();

        // Hardwood: as deep as before, 0.3 of the diameter, where it cuts
        // 2.75 mm wide. The chip is hardwood's for a 2.75 mm cutter, and the
        // feed per tooth is raised for the ball's curve, which leans the edge
        // to 2.75 / 3 there.
        let s = suggest_for(&tool, "hardwood", &plain);
        let v = values(&s);
        let width = 2.0 * (0.9f64 * 2.1).sqrt();
        let chip = 0.012 * width / (width / 3.0);
        assert_eq!((v.rpm, v.stepdown), (12000, 0.9));
        assert_eq!(v.feed, down(chip * 2.0 * 12000.0));
        assert_eq!(v.feed, 860);
        assert_eq!(
            s.surface_speed,
            Some(round_to(std::f64::consts::PI * width * 12.0, 1))
        );
        assert_eq!(
            s.power_w,
            Some(round_to(0.10 * width * 0.9 * v.feed as f64 / 60.0, 1))
        );
        assert_eq!(
            s.notes,
            [
                "At 0.9 mm deep it cuts 2.75 mm wide: speed, chip load and power are for that width.",
                "The ball's curve thins the chip at that width: feed per tooth raised 1.09× to make up for it, at most 2×.",
                "Stepover leaves ridges of 0.01 mm.",
            ]
        );
        assert_eq!(s.status, Status::Ok);
        // The stepover leaves ridges of 0.01 mm: 2 sqrt(0.01 × 2.99), a hair under.
        assert_eq!((v.stepover_mm, v.stepover_pct), (0.3458, 11.52));
        assert!(tool.scallop_height(v.stepover_mm).unwrap() <= SCALLOP_HEIGHT);

        // Brass cuts shallow, 0.12 mm, and so only 1.18 mm wide: brass's
        // chip for that width, the feed per tooth doubled for the curve (no
        // more is counted), where the full width had more.
        let s = suggest_for(&tool, "brass", &plain);
        let v = values(&s);
        let width = 2.0 * (0.12f64 * 2.88).sqrt();
        let chip = (0.004 * width).max(0.004) * 2.0;
        assert_eq!((v.rpm, v.stepdown), (12000, 0.12));
        assert_eq!(v.feed, down(chip * 2.0 * 12000.0));
        assert_eq!(v.feed, 220);
        assert!(
            s.notes.contains(
                &"That narrow a cut would want 81200 rpm: the spindle's most, 12000, is suggested."
                    .to_string()
            ),
            "{:?}",
            s.notes
        );

        // Flutes shorter than the share of the diameter: no deeper than them.
        let short = suggest_for(&ball(3.0, 2, 0.5), "hardwood", &plain);
        assert_eq!(values(&short).stepdown, 0.5);
        // A 1-flute Ø3.175 ball in aluminium takes the field result's raise
        // on top of the curve's, never less than without it.
        let one = suggest_for(&ball(3.175, 1, 12.0), "aluminum", &plain);
        let two = suggest_for(&ball(3.175, 2, 12.0), "aluminum", &plain);
        assert!(
            one.notes.iter().any(|n| n.starts_with("A 1-flute cutter")),
            "{:?}",
            one.notes
        );
        assert!(
            one.chip_load.unwrap() >= two.chip_load.unwrap(),
            "{one:?} {two:?}"
        );
        let library = suggest_as(cutter, &geometry, "brass", &plain, None, true);
        assert_eq!(
            (values(&library).feed, values(&library).stepdown),
            (280, 0.12)
        );

        // A wide ball in aluminium: the full width ran at 9500 rpm, the
        // 4.36 mm it cuts at 0.5 mm deep wants more than the spindle has.
        let wide = ball(10.0, 2, 20.0);
        let (cutter, geometry) = cutter_of(&wide);
        let library = suggest_as(cutter, &geometry, "aluminum", &plain, None, true);
        assert_eq!(values(&library).rpm, 9500);
        let s = suggest_for(&wide, "aluminum", &plain);
        assert_eq!((values(&s).rpm, values(&s).stepdown), (12000, 0.5));
        assert!(
            s.notes.iter().any(|n| n.contains("would want 21900 rpm")),
            "{:?}",
            s.notes
        );

        // Titanium's speed is a hard limit: a Ø6 ball at the spindle's
        // least ran too fast as its full width; as the 2.05 mm it cuts it
        // does not, and it may run faster, at the 40 m/min it is covered to.
        let six = ball(6.0, 2, 18.0);
        let (cutter, geometry) = cutter_of(&six);
        let library = suggest_as(cutter, &geometry, "titanium", &plain, None, true);
        assert_eq!(library.status, Status::None);
        assert!(library.reason.unwrap().contains("covered to 40 m/min"));
        let s = suggest_for(&six, "titanium", &plain);
        assert!(s.surface_speed.unwrap() <= 40.0, "{s:?}");
        let width = 2.0 * (0.18f64 * 5.82).sqrt();
        assert_eq!(
            values(&s).rpm,
            (40000.0 / (std::f64::consts::PI * width) / 100.0).floor() as i64 * 100
        );
        assert_eq!(values(&s).rpm, 6200);

        // Its depth is the library's in every class and at every stop: the
        // same share of the diameter, never deeper than the radius.
        for tool in [
            ball(1.0, 2, 4.0),
            ball(3.0, 2, 8.0),
            ball(6.0, 2, 0.0),
            ball(6.0, 3, 30.0),
        ] {
            let (cutter, geometry) = cutter_of(&tool);
            for material in CLASSES.iter().map(|c| c.name) {
                for level in LEVELS {
                    let options = Options {
                        level,
                        ..Options::default()
                    };
                    let ours = suggest_for(&tool, material, &options);
                    let library = suggest_as(cutter, &geometry, material, &options, None, true);
                    if let (Some(a), Some(b)) = (&ours.values, &library.values) {
                        assert_eq!(a.stepdown, b.stepdown, "{} {material}", tool.name);
                        assert!(a.stepdown <= tool.diameter / 2.0);
                    }
                }
            }
        }
    }

    #[test]
    fn a_ball_for_a_slot_or_for_adaptive_clearing_cuts_its_whole_width() {
        // Adaptive: as deep as its radius, where it cuts its whole width,
        // the library's numbers.
        let tool = ball(3.0, 2, 9.0);
        let (cutter, geometry) = cutter_of(&tool);
        let options = Options {
            adaptive: true,
            ..Options::default()
        };
        let ours = suggest_for(&tool, "hardwood", &options);
        assert_eq!(
            ours,
            suggest_as(cutter, &geometry, "hardwood", &options, None, true)
        );
        assert_eq!(values(&ours).stepover_pct, 12.0);
        // A profile for slots: the whole diameter across, and no word of a scallop.
        let profile = Profile {
            key: "contour".into(),
            label: "Contour".into(),
            note: None,
            level: None,
            ramping: false,
            adaptive: None,
            lubricated: false,
            slot: true,
        };
        let entry = suggest_entry(&tool, "hardwood", Some(&profile), Spindle::default());
        let s = &entry.combos["slot_safe"];
        assert_eq!(
            (values(s).stepover_pct, values(s).stepover_mm),
            (100.0, 3.0)
        );
        assert!(
            !s.notes.iter().any(|n| n.contains("ridges")),
            "{:?}",
            s.notes
        );
        // A ball's limits are those of its whole width: no depth is given.
        let limits = entry.limits.unwrap();
        assert_eq!((limits.cut_diameter, limits.slot.width), (3.0, 3.0));
    }

    #[test]
    fn a_tapered_ball_is_not_a_cylinder_of_its_top() {
        let tool = tapered();
        let (cutter, geometry) = cutter_of(&tool);
        assert_eq!(cutter, Cutter::TaperedBall);
        assert_eq!(serde_json::to_value(cutter).unwrap(), "tapered_ball");
        let s = suggest_for(&tool, "hardwood", &Options::default());
        let v = values(&s);
        // It bends as a cylinder of its width 9 mm up, 60% of its 15 mm.
        let stiff = tool.cutting_width_at(9.0);
        assert!((stiff - 2.551).abs() < 0.001, "{stiff}");
        // Never deeper than its ball: 0.5 mm, where it cuts about 1 mm wide.
        assert_eq!(v.stepdown, 0.5);
        let width = tool.cutting_width_at(0.5);
        assert!((width - 1.004).abs() < 0.001, "{width}");
        assert_eq!(
            s.surface_speed,
            Some(round_to(std::f64::consts::PI * width * 12.0, 1))
        );
        // Its stepover is from its own ball: 0.01 mm ridges 0.1989 mm apart.
        assert_eq!((v.stepover_mm, v.stepover_pct), (0.1989, 6.26));
        assert!((2.0 * (0.01f64 * 0.99).sqrt() - 0.19899).abs() < 1e-5);
        // Hardwood's chip floor at that width, eased for a 5.9 × D reach,
        // over the 0.9959 the cone's slant leaves of it: the chip at the edge
        // is 0.00996 mm, the floor to four places.
        let chip = 0.01 / (5.2f64).to_radians().cos();
        assert_eq!(v.feed, down(chip * 2.0 * 12000.0));
        assert_eq!(v.feed, 240);
        assert_eq!(s.chip_load, Some(0.01));
        assert_eq!(s.notes[0], "Long reach (5.9 × D): depth and chip eased.");
        assert_eq!(s.status, Status::Caution);
        assert!(s.untested);
        assert_eq!(
            s.reason.as_deref(),
            Some("Untested: a tapered ball is this app's own reckoning, with no test cut behind it. It is taken to bend as a cylinder of its width 60% of the way up its reach, Ø2.55 mm here.")
        );
        // Read as a cylinder of its top, it cut 0.75 mm deep at 720 mm/min.
        let old = suggest_as(
            Cutter::BallEnd,
            &geometry,
            "hardwood",
            &Options::default(),
            None,
            true,
        );
        assert_eq!((values(&old).stepdown, values(&old).feed), (0.75, 720));

        // Too slender to cut metal dry with all 15 mm of its flutes out.
        let s = suggest_for(&tool, "brass", &Options::default());
        assert_eq!(
            s.reason.as_deref(),
            Some("No suggestion: reach 5.9 × D is too slender to cut metal dry.")
        );
        // With 8 mm, it bends as Ø1.79 and cuts brass a little: its share of that, eased.
        let mut short = tapered();
        short.flute_length = Some(8.0);
        let s = suggest_for(&short, "brass", &Options::default());
        let stiff = short.cutting_width_at(4.8);
        let f = 3.0 / (8.0 / stiff);
        let depth = floor_to(0.04 * stiff * f * f, 0.01);
        assert_eq!(values(&s).stepdown, round_to(depth, 2));
        assert!((stiff - 1.787).abs() < 0.001, "{stiff}");
        assert!(
            s.reason.as_deref().unwrap().contains("Ø1.79 mm here"),
            "{s:?}"
        );

        // Its reach unknown, it bends as halfway between its tip and its top.
        let mut bare = tapered();
        bare.flute_length = None;
        let s = suggest_for(&bare, "hardwood", &Options::default());
        assert!(s.reason.as_deref().unwrap().contains("Ø2.09 mm here"));
        assert_eq!(values(&s).stepdown, 0.5);

        // No adaptive clearing, and the geometry it needs.
        let s = suggest_for(
            &tool,
            "hardwood",
            &Options {
                adaptive: true,
                ..Options::default()
            },
        );
        assert!(s.reason.unwrap().contains("flat and ball end mills only"));
        let mut tipless = tapered();
        tipless.tip_diameter = None;
        assert_eq!(
            suggest_for(&tipless, "hardwood", &Options::default())
                .reason
                .as_deref(),
            Some("No suggestion: enter the diameter of the ball at the tip, below the diameter.")
        );
        let mut angleless = tapered();
        angleless.tip_angle = None;
        assert_eq!(
            suggest_for(&angleless, "hardwood", &Options::default())
                .reason
                .as_deref(),
            Some("No suggestion: enter the included angle of the taper.")
        );
        // A slot profile leaves its stepover alone: its diameter is not what it cuts.
        let profile = Profile {
            key: "contour".into(),
            label: "Contour".into(),
            note: None,
            level: None,
            ramping: false,
            adaptive: None,
            lubricated: false,
            slot: true,
        };
        let entry = suggest_entry(&tool, "hardwood", Some(&profile), Spindle::default());
        assert_eq!(values(&entry.combos["slot_safe"]).stepover_mm, 0.1989);
        assert!(entry.limits.is_none());
        // A tip under 1 mm plunges no faster than half what a drill that
        // size feeds: 0.5 × 0.03 mm × 0.5 a turn.
        let mut fine = tapered();
        fine.tip_diameter = Some(0.5);
        let s = suggest_for(&fine, "hardwood", &Options::default());
        assert_eq!(values(&s).stepdown, 0.25);
        assert!(
            values(&s).plunge as f64 <= 0.5 * 0.03 * 0.5 * 12000.0,
            "{s:?}"
        );
    }

    /// Every ball and tapered ball the model suggests for, in every class,
    /// at every stop and every way of cutting, passes its own check.
    #[test]
    fn a_suggested_ball_row_passes_its_own_check() {
        let mut tools = Vec::new();
        for (d, z, flutes) in [
            (0.5, 2, 1.5),
            (1.0, 2, 3.0),
            (3.175, 1, 12.0),
            (3.0, 2, 8.0),
            (6.0, 3, 0.0),
            (12.0, 2, 30.0),
        ] {
            tools.push(ball(d, z, flutes));
        }
        for (tip, angle, flutes) in [
            (1.0, 10.4, 15.0),
            (1.0, 10.4, 6.0),
            (0.5, 30.0, 20.0),
            (0.25, 20.0, 0.0),
            (2.0, 60.0, 10.0),
        ] {
            let mut tool = tapered();
            tool.tip_diameter = Some(tip);
            tool.tip_angle = Some(angle);
            tool.flute_length = (flutes > 0.0).then_some(flutes);
            tools.push(tool);
        }
        let (mut checked, mut held) = (0, 0);
        for tool in &tools {
            for material in CLASSES.iter().map(|c| c.name) {
                for spindle in [
                    Spindle::default(),
                    Spindle::of(&crate::project::Machine::default()),
                ] {
                    for ramping in [false, true] {
                        for lubricated in [false, true] {
                            for s in
                                suggest_stops(tool, material, ramping, false, lubricated, spindle)
                            {
                                let Some(v) = &s.values else { continue };
                                assert!(s.power_w <= s.power_limit_w);
                                let check = check_row(
                                    tool,
                                    material,
                                    v.rpm as u32,
                                    v.feed as f64,
                                    v.plunge as f64,
                                    v.stepover_mm,
                                    v.stepdown,
                                    false,
                                    spindle,
                                );
                                let what = format!("{} {material} {:?}", tool.name, s.options);
                                // The power cap may hold the feed under the
                                // chip floor, as it may a flat end mill's.
                                if s.notes.iter().any(|n| n.starts_with("Feed lowered")) {
                                    assert!(
                                        check.warnings.iter().all(|w| w.contains("may rub")),
                                        "{what}"
                                    );
                                    held += 1;
                                } else {
                                    assert_eq!(check.warnings, Vec::<String>::new(), "{what}");
                                }
                                assert_eq!(check.chip_load, s.chip_load, "{what}");
                                assert_eq!(check.surface_speed, s.surface_speed, "{what}");
                                assert_eq!(check.power_w, s.power_w, "{what}");
                                if tool.kind == ToolKind::TaperedBall {
                                    assert!(
                                        v.stepdown <= tool.tip_diameter.unwrap() / 2.0,
                                        "{what}"
                                    );
                                }
                                checked += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(checked > 2500, "{checked}");
        assert!(held < checked / 10, "{held} of {checked}");
    }

    #[test]
    fn a_balls_row_is_judged_at_the_width_it_cuts() {
        let tool = ball(3.0, 2, 9.0);
        let row = |feed: f64, stepdown: f64| {
            check_row(
                &tool,
                "hardwood",
                12000,
                feed,
                100.0,
                0.35,
                stepdown,
                false,
                Spindle::default(),
            )
        };
        // 0.1 mm deep it cuts 1.08 mm wide: the band of a 1.08 mm cutter,
        // and the chip at its edge half the feed per tooth (all the curve
        // is counted for).
        let width = 2.0 * (0.1f64 * 2.9).sqrt();
        let slow = row(300.0, 0.1);
        assert_eq!(slow.chip_load, Some(0.0125));
        assert_eq!((slow.chip_floor, slow.chip_max), (Some(0.01), Some(0.1)));
        assert_eq!(
            slow.warnings,
            ["Cutting 1.08 mm wide, the ball takes a chip of 0.0063 mm at its edge, under the 0.01 mm this tool needs in hardwood: it may rub and burn. Feed faster, or turn the spindle slower."]
        );
        assert_eq!(
            slow.surface_speed,
            Some(round_to(std::f64::consts::PI * width * 12.0, 1))
        );
        assert_eq!(
            slow.power_w,
            Some(round_to(0.10 * width * 0.1 * 300.0 / 60.0, 1))
        );
        // 0.125 mm per tooth is over the band for a flat end mill; at the
        // ball's edge it is 0.0625.
        assert!(row(3000.0, 0.1).warnings.is_empty());
        let mut flat = tool.clone();
        flat.kind = ToolKind::FlatEnd;
        let check = check_row(
            &flat,
            "hardwood",
            12000,
            3000.0,
            100.0,
            0.35,
            0.1,
            false,
            Spindle::default(),
        );
        assert!(check.warnings[0].contains("over the 0.1 mm"), "{check:?}");
        // As deep as its radius it is judged as its whole width, as before.
        let deep = row(3000.0, 1.5);
        assert_eq!(deep.chip_floor, Some(0.02));
        assert!(
            deep.warnings[0].contains("Cutting 3 mm wide, the ball takes a chip of 0.125 mm"),
            "{deep:?}"
        );

        // A tapered ball is judged too, at the width of its tip.
        let check = check_row(
            &tapered(),
            "hardwood",
            12000,
            100.0,
            50.0,
            0.2,
            0.2,
            false,
            Spindle::default(),
        );
        let width = 2.0 * (0.2f64 * 0.8).sqrt();
        assert_eq!(check.chip_floor, Some(0.01));
        assert!(
            check.warnings[0].starts_with(&format!("Cutting {} mm wide", g(round_to(width, 2)))),
            "{check:?}"
        );
        // An adaptive row with a ball is judged at its own stepover, as any.
        let adaptive = check_row(
            &tool,
            "hardwood",
            12000,
            3000.0,
            100.0,
            0.36,
            1.5,
            true,
            Spindle::default(),
        );
        assert_eq!(
            adaptive.power_w,
            Some(round_to(0.10 * 0.36 * 1.5 * 3000.0 / 60.0, 1))
        );
        // A row whose depth is not given yet reads as the whole width, not as none.
        let blank = row(600.0, 0.0);
        assert_eq!(
            blank.surface_speed,
            Some(round_to(std::f64::consts::PI * 3.0 * 12.0, 1))
        );
        assert_eq!(blank.chip_floor, Some(0.02));

        // An adaptive suggestion with a ball end mill and its own check agree,
        // also where its depth stops short of the radius (aluminium holds it
        // to 3 mm; a Ø10 ball's radius is 5).
        for (tool, material) in [
            (ball(10.0, 2, 30.0), "aluminum"),
            (ball(3.0, 2, 9.0), "hardwood"),
            (ball(6.0, 2, 4.0), "softwood"),
        ] {
            for level in LEVELS {
                let options = Options {
                    level,
                    adaptive: true,
                    ..Options::default()
                };
                let s = suggest_for(&tool, material, &options);
                let v = values(&s);
                assert!(v.stepdown <= tool.diameter / 2.0);
                let check = check_row(
                    &tool,
                    material,
                    v.rpm as u32,
                    v.feed as f64,
                    v.plunge as f64,
                    v.stepover_mm,
                    v.stepdown,
                    true,
                    Spindle::default(),
                );
                let what = format!("{} {material} {level:?}", tool.name);
                assert_eq!(check.surface_speed, s.surface_speed, "{what}");
                assert_eq!(check.chip_load, s.chip_load, "{what}");
                // The adaptive power is the library's, from the depth before
                // it is rounded, for a flat end mill as for a ball: within 0.1 W.
                assert!(
                    (check.power_w.unwrap() - s.power_w.unwrap()).abs() <= 0.11,
                    "{what}"
                );
                assert_eq!(check.warnings, Vec::<String>::new(), "{what}");
            }
        }
    }

    #[test]
    fn suggestions_keep_to_the_machines_spindle_speeds() {
        let tool = end_mill();
        let air = Spindle::of(&crate::project::Machine::default());
        assert_eq!((air.rpm_min, air.rpm_max), (5000, 13000));
        // Wood runs at the machine's top speed, and the limits follow it.
        let entry = suggest_entry(&tool, "hardwood", None, air);
        let s = &entry.combos[&entry.default];
        assert_eq!(s.values.as_ref().unwrap().rpm, 13000);
        assert_eq!(entry.limits.unwrap().rpm_max, 13000);
        // A metal never goes over it, whatever its own floor.
        let slow = Spindle {
            rpm_min: 3000,
            rpm_max: 6000,
        };
        for s in suggest_stops(&tool, "aluminum", false, false, false, slow) {
            if let Some(v) = &s.values {
                assert!(v.rpm <= 6000, "{} rpm", v.rpm);
            }
        }
        // A lowest speed over the top speed is held to it.
        let odd = crate::project::Machine {
            min_rpm: 5000,
            max_rpm: 4000,
            ..Default::default()
        };
        assert_eq!(
            Spindle::of(&odd),
            Spindle {
                rpm_min: 4000,
                rpm_max: 4000
            }
        );
        // Options read from a screen that sends no speeds get the model's own.
        let options: Options = serde_json::from_str(
            r#"{"level":"standard","ramping":false,"adaptive":false,"lubricated":false}"#,
        )
        .unwrap();
        assert_eq!(options.spindle, Spindle::default());
    }
}
