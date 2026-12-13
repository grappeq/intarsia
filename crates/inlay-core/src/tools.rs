//! Cutting tools and the tool-library file.
//!
//! Lengths are mm, angles are degrees, feeds are mm/min.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::file::{self, FileError, Migration};

/// Current version of the tool-library file. Raise it, and add a migration,
/// whenever an old file could no longer be read as written. Fields added with
/// a default keep the version (see `file.rs`).
pub const TOOL_LIBRARY_FORMAT_VERSION: u32 = 4;
pub const TOOL_LIBRARY_KIND: &str = "tool-library";

/// Migrations for tool-library files: entry `i` upgrades version `i + 1`.
const MIGRATIONS: &[Migration] = &[ramp_angles, runs, tapered_balls];

/// Version 3 to 4. A tool may be a tapered ball (`tapered_ball`). Nothing in
/// a version 3 file changes: the version is raised so that an older app,
/// which knows no such kind, says the list is from a newer version instead
/// of calling it damaged.
fn tapered_balls(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 4.into();
    Ok(file)
}

/// Version 2 to 3. A log entry may hold a run logged from a project's files:
/// its running `minutes` and where it came from (`run`). Nothing in a version
/// 2 file changes: the version is raised so that an older app, which would
/// read the log without them and write it back so, refuses it instead.
fn runs(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 3.into();
    Ok(file)
}

/// Version 1 to 2. A material may say the angle an end mill ramps down
/// into it at (`rampAngle`). Nothing in a version 1 file changes: the version
/// is raised so that an older app, which would read the library without the
/// angles and write it back so, refuses it instead.
fn ramp_angles(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 2.into();
    Ok(file)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    FlatEnd,
    VBit,
    /// A corner-rounding (fillet) bit: its cutting edge is a quarter circle
    /// that rounds over the top edge it is run along.
    CornerRound,
    /// A ball end mill: its tip is a half ball as wide as the tool, of radius
    /// `diameter / 2`, and it has no other measure of its shape. Its
    /// `tip_angle`, where it has one, is the value the Makera apps store on
    /// every end mill (see `docs/formats.md`), never a taper.
    BallEnd,
    /// A tapered ball-nosed bit: a ball of `tip_diameter` at the tip, and
    /// above it a cone of the included angle `tip_angle`, which meets the
    /// ball tangentially and widens to `diameter`. With ball radius R and
    /// half angle α the ball ends R·cos α from the axis, R·(1 − sin α) above
    /// the tip, and the cone rises 1 / tan α per mm of radius from there.
    TaperedBall,
    /// Drills holes, straight down.
    Drill,
    /// As for a ball end mill.
    ThreadMill,
}

impl ToolKind {
    /// Whether any operation of this app can cut with such a tool. A ball
    /// end mill and a tapered ball are, for the contour takes them.
    pub fn is_used_by_operations(self) -> bool {
        matches!(
            self,
            ToolKind::FlatEnd
                | ToolKind::VBit
                | ToolKind::CornerRound
                | ToolKind::Drill
                | ToolKind::BallEnd
                | ToolKind::TaperedBall
        )
    }
}

/// What is being cut, as a key such as `hardwood` or `aluminum`. It chooses
/// which cutting settings of a tool are used. Hardwood and softwood are always
/// known; any other key is described in the tool library's material list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Material(Cow<'static, str>);

/// The ramp angle of a material the library gives none for, degrees from
/// level, by the material's key. The screens read this table from
/// `web/src/core/core-values.json`, which a test holds to it. Never written
/// into a tool library: that holds only what the user set.
pub const DEFAULT_RAMP_ANGLES: [(&str, f64); 12] = [
    ("aluminum", 2.0),
    ("bakelite", 4.0),
    ("brass", 2.0),
    ("carbon_fiber", 3.0),
    ("copper", 2.0),
    ("epoxy_tooling", 5.0),
    ("hardwood", 5.0),
    ("pcb", 3.0),
    ("plastic", 5.0),
    ("softwood", 5.0),
    ("synthetic_stone", 3.0),
    ("titanium", 1.0),
];

/// The built-in ramp angle of the material with this key, if it has one.
pub fn default_ramp_angle(key: &str) -> Option<f64> {
    DEFAULT_RAMP_ANGLES
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, angle)| *angle)
}

impl Material {
    pub const HARDWOOD: Material = Material(Cow::Borrowed("hardwood"));
    pub const SOFTWOOD: Material = Material(Cow::Borrowed("softwood"));

    pub fn new(key: impl Into<String>) -> Self {
        Material(Cow::Owned(key.into()))
    }

    pub fn key(&self) -> &str {
        &self.0
    }

    /// Hardwood and softwood need no entry in a library's material list.
    pub fn is_built_in(&self) -> bool {
        *self == Self::HARDWOOD || *self == Self::SOFTWOOD
    }

    /// The angle an end mill ramps down into this material at where the
    /// library gives none of its own, in degrees from level: only for the
    /// materials of [`DEFAULT_RAMP_ANGLES`].
    pub fn default_ramp_angle(&self) -> Option<f64> {
        default_ramp_angle(self.key())
    }
}

/// How a stepover was entered. The value is always kept in mm; this says
/// which unit to show and write it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepoverUnit {
    #[default]
    Mm,
    /// A share of the tool's diameter.
    Percent,
}

impl StepoverUnit {
    fn is_mm(&self) -> bool {
        *self == StepoverUnit::Mm
    }
}

/// Ids a group, tool or cutting row has in the Makera apps' own libraries.
/// Kept so that a library written for those apps matches what they hold.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cam: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub studio: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    /// Worked, still to confirm.
    Provisional,
    Failed,
}

/// The numbers of a cutting row, as they were for one cut.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CutValues {
    pub rpm: u32,
    pub feed: f64,
    pub plunge: f64,
    /// mm, whatever the unit.
    pub stepover: f64,
    #[serde(default, skip_serializing_if = "StepoverUnit::is_mm")]
    pub stepover_unit: StepoverUnit,
    pub stepdown: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passes: Option<u32>,
}

/// One dated result of cutting with a row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CutResult {
    /// `YYYY-MM-DD`.
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    /// The row's numbers for that cut. `None` for an entry from before
    /// entries recorded them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<CutValues>,
    /// Of a run logged from a project's files: how long the row ran, in
    /// minutes (rapids included), above 0 and at most [`CutResult::MOST_MINUTES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<f64>,
    /// Of a run logged from a project's files: where it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<CutRun>,
    /// What happened. Empty only for a run, which may have no note.
    pub text: String,
}

impl CutResult {
    /// The longest running time an entry holds, minutes: a week of cutting,
    /// far beyond any one file, to keep a typo out.
    pub const MOST_MINUTES: f64 = 10_000.0;
}

/// Where a run logged with a row came from: the names of the project, of the
/// step and of the files that ran, as they were then. Names, not ids: they
/// are read by people, in the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CutRun {
    pub project: String,
    pub step: String,
    /// At least one, none empty.
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuttingSettings {
    pub material: Material,
    /// Key of the toolpath profile this row is tuned for. `None` for the
    /// plain row, which is safe for any toolpath, a full-width slot included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Spindle speed, rev/min.
    pub rpm: u32,
    /// Feed rate while cutting sideways, mm/min.
    pub feed: f64,
    /// Feed rate while cutting straight down, mm/min.
    pub plunge: f64,
    /// Sideways distance between passes, mm.
    pub stepover: f64,
    #[serde(default, skip_serializing_if = "StepoverUnit::is_mm")]
    pub stepover_unit: StepoverUnit,
    /// Depth per pass, mm.
    pub stepdown: f64,
    /// Thread mill only: radial passes to cut the thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passes: Option<u32>,
    /// What happened when this row was used, in the order written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<CutResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<AppIds>,
    /// Makera CAM only: a number the app stores with each setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cam_flag: Option<i64>,
    /// Makera CAM only: a string the app stores with each setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cam_extra: Option<String>,
    /// Makera Studio only: when the setting was changed, ISO-8601 UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
}

impl CuttingSettings {
    /// A plain row with a stepover in mm and nothing logged.
    pub fn new(
        material: Material,
        rpm: u32,
        feed: f64,
        plunge: f64,
        stepover: f64,
        stepdown: f64,
    ) -> Self {
        CuttingSettings {
            material,
            profile: None,
            rpm,
            feed,
            plunge,
            stepover,
            stepover_unit: StepoverUnit::Mm,
            stepdown,
            passes: None,
            log: Vec::new(),
            ids: None,
            cam_flag: None,
            cam_extra: None,
            modified: None,
        }
    }

    /// The row's numbers as a log entry records them.
    pub fn values(&self) -> CutValues {
        CutValues {
            rpm: self.rpm,
            feed: self.feed,
            plunge: self.plunge,
            stepover: self.stepover,
            stepover_unit: self.stepover_unit,
            stepdown: self.stepdown,
            passes: self.passes,
        }
    }

    /// The newest log entry that was cut at the row's present numbers (of one
    /// date, the one written last). Entries at other numbers, or without
    /// numbers, say nothing about the row as it is now, and neither does a
    /// run logged without an outcome: it says the files ran, not how the
    /// numbers held, and must not hide a failure.
    pub fn current_result(&self) -> Option<&CutResult> {
        let now = self.values();
        self.log
            .iter()
            .filter(|entry| entry.at.as_ref() == Some(&now))
            .filter(|entry| entry.run.is_none() || entry.outcome.is_some())
            .fold(None, |best: Option<&CutResult>, entry| match best {
                Some(b) if b.date > entry.date => Some(b),
                _ => Some(entry),
            })
    }
}

/// A Makera library a tool can be written into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MakeraApp {
    Cam,
    Studio,
}

/// The Fusion 360 tool type a V-bit is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FusionType {
    ChamferMill,
    RadiusMill,
}

/// Where a tool came from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invoice: Option<String>,
    /// The size as the shop lists it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WearKind {
    Broken,
    Worn,
}

/// One cutter that broke or wore out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WearEntry {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub kind: WearKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// How many cutters there are, what one cost, and which ones were lost.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    /// Pieces on hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    /// Price per piece, in `currency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    /// Three capital letters, such as `EUR`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Date of the most recent purchase, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchased: Option<String>,
    /// Oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<WearEntry>,
}

/// Something about a tool that is still to be checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyItem {
    /// A geometry field, or a free label such as "pilot diameter".
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// Unique within a tool list. Assigned by the app, never shown.
    pub id: String,
    pub name: String,
    pub kind: ToolKind,
    /// Cutting diameter. For a V-bit, the diameter at the top of the cone;
    /// for a tapered ball, the widest it cuts, at the top of its taper.
    pub diameter: f64,
    /// V-bit: diameter of the flat at the tip, 0 for a perfect point.
    /// Corner-rounding bit: diameter of the tip below the rounded edge.
    /// Tapered ball: diameter of the ball at the tip, twice its radius.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_diameter: Option<f64>,
    /// Corner-rounding bit only: radius of the rounded edge it cuts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<f64>,
    /// V-bit and tapered ball: included angle between the two cutting
    /// edges, twice the angle of each to the axis. Drill: of its point.
    /// On the other kinds it is kept for the Makera apps and means nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_angle: Option<f64>,
    /// Length of the cutting edges along the tool axis. `None` when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flute_length: Option<f64>,
    /// From the tip to where the body widens to the shank. `None` when it is
    /// the flute length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shoulder_length: Option<f64>,
    pub shank_diameter: f64,
    /// Overall length. `None` when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flutes: Option<u32>,
    /// Thread mill only: diameter of the thread, such as 2.5 for M2.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_diameter: Option<f64>,
    /// Thread mill only: thread pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    /// Thread mill only: diameter of the hole drilled before threading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drill_diameter: Option<f64>,
    /// Makera Studio only: a stored value the app does not show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub studio_unknown_1: Option<f64>,
    /// Where the tool is filed, with "/" between nested groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The tool number other CAM programs list it under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coating: Option<String>,
    /// A word or two that sets the tool apart from others of its size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// One line about the whole tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Longer remarks, of any number of lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Materials the tool suits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recommended_for: Vec<Material>,
    /// The Makera libraries the tool goes into. `None` means both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps: Option<Vec<MakeraApp>>,
    /// Set only when the Fusion 360 type was chosen by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fusion_type: Option<FusionType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<AppIds>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory: Option<Inventory>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verify: Vec<VerifyItem>,
    /// At most one row per material and profile.
    #[serde(default)]
    pub cutting: Vec<CuttingSettings>,
}

impl Tool {
    /// Whether the two are one bit to whoever loads the machine: the same
    /// entry, or entries alike in name, kind and every measure. A project
    /// can carry a tool twice under two ids, as a copy from another tool
    /// list beside the list's own; a file names such a bit once.
    pub fn same_bit(&self, other: &Tool) -> bool {
        self.id == other.id
            || (self.name == other.name
                && self.kind == other.kind
                && self.diameter == other.diameter
                && self.tip_diameter == other.tip_diameter
                && self.corner_radius == other.corner_radius
                && self.tip_angle == other.tip_angle
                && self.flute_length == other.flute_length
                && self.shoulder_length == other.shoulder_length
                && self.shank_diameter == other.shank_diameter
                && self.length == other.length
                && self.flutes == other.flutes
                && self.thread_diameter == other.thread_diameter
                && self.pitch == other.pitch
                && self.drill_diameter == other.drill_diameter)
    }

    /// A tool with a shank as wide as its cutting diameter and nothing else
    /// known about it. Its id is empty.
    pub fn new(name: impl Into<String>, kind: ToolKind, diameter: f64) -> Self {
        Tool {
            id: String::new(),
            name: name.into(),
            kind,
            diameter,
            tip_diameter: None,
            corner_radius: None,
            tip_angle: None,
            flute_length: None,
            shoulder_length: None,
            shank_diameter: diameter,
            length: None,
            flutes: None,
            thread_diameter: None,
            pitch: None,
            drill_diameter: None,
            studio_unknown_1: None,
            group: None,
            number: None,
            coating: None,
            style: None,
            note: None,
            description: None,
            recommended_for: Vec::new(),
            apps: None,
            fusion_type: None,
            ids: None,
            source: None,
            inventory: None,
            verify: Vec::new(),
            cutting: Vec::new(),
        }
    }

    /// The plain row for a material: the one safe for any toolpath.
    pub fn cutting_for(&self, material: &Material) -> Option<&CuttingSettings> {
        self.cutting_row(material, None)
    }

    /// The row for a material and a toolpath profile; `None` asks for the
    /// plain row.
    pub fn cutting_row(
        &self,
        material: &Material,
        profile: Option<&str>,
    ) -> Option<&CuttingSettings> {
        self.cutting
            .iter()
            .find(|c| c.material == *material && c.profile.as_deref() == profile)
    }

    /// The tool as a project file carries it: what is needed to cut with it,
    /// without the owner's remarks on it, where it was bought, what it cost,
    /// how many are left, what was logged about it, or its ids in other
    /// programs. A project file is
    /// made to be passed on; those belong to the owner's tool list.
    pub fn for_sharing(&self) -> Tool {
        let mut tool = self.clone();
        tool.description = None;
        tool.source = None;
        tool.inventory = None;
        tool.verify.clear();
        tool.ids = None;
        for row in &mut tool.cutting {
            row.log.clear();
            row.ids = None;
            row.cam_flag = None;
            row.cam_extra = None;
            row.modified = None;
        }
        tool
    }

    /// The radius of the ball at the tip: half the diameter of a ball end
    /// mill, half the tip diameter of a tapered ball. `None` for any other
    /// kind, and for a tapered ball whose tip is not given.
    pub fn ball_radius(&self) -> Option<f64> {
        match self.kind {
            ToolKind::BallEnd => Some(self.diameter / 2.0),
            ToolKind::TaperedBall => self.tip_diameter.map(|tip| tip / 2.0),
            _ => None,
        }
    }

    /// The tool's shape as the simulation sees it. The helpers below all
    /// read it, so that they and the simulation agree to the last digit.
    pub fn profile(&self) -> crate::sim::ToolProfile {
        crate::sim::ToolProfile::of(self)
    }

    /// How high the tool's underside is above its tip at `r` mm from its
    /// axis, or `None` beyond half its diameter. On a ball of radius R it is
    /// `R − sqrt(R² − r²)`; on a tapered ball's cone, past `R · cos α`, it
    /// rises `1 / tan α` per mm.
    pub fn underside_height(&self, r: f64) -> Option<f64> {
        self.profile().height(r)
    }

    /// How wide the tool cuts with its tip `depth` below the surface: twice
    /// the radius at which its underside reaches the surface, never more
    /// than its diameter. On a ball of radius R, `2 · sqrt(d · (2R − d))`;
    /// on a tapered ball's cone beyond it, along the cone. 0 when the tip is
    /// above the surface; a flat end mill cuts its whole width at any depth.
    pub fn cutting_width_at(&self, depth: f64) -> f64 {
        2.0 * self.profile().radius_at(depth)
    }

    /// The least depth of the tip at which the tool cuts `width` wide: the
    /// inverse of [`Tool::cutting_width_at`]. 0 for a width the tool cuts
    /// at its very tip (any, for a flat end mill); `None` for one wider than
    /// the tool.
    pub fn depth_for_width(&self, width: f64) -> Option<f64> {
        if !(width > 0.0) {
            return Some(0.0);
        }
        // `height` is `None` beyond the tool's radius.
        self.profile().height(width / 2.0)
    }

    /// The height of the ridges that passes `stepover` mm apart leave on a
    /// flat floor, for a ball end mill or a tapered ball: the height of the
    /// underside halfway between them, `underside_height(stepover / 2)`. On a
    /// ball of radius R, `R − sqrt(R² − (s/2)²)`; on a tapered ball whose
    /// passes are so far apart that the cone meets the ridge, along the cone.
    ///
    /// `None` for any other kind, for a stepover below 0 or not a number, and
    /// for one wider than the tool: passes that far apart do not meet, and
    /// what stands between them is as high as the cut is deep, which the
    /// stepover alone does not tell. A stepover as wide as a ball end mill
    /// leaves ridges as high as its radius.
    pub fn scallop_height(&self, stepover: f64) -> Option<f64> {
        if self.ball_radius().is_none() || !(stepover >= 0.0) {
            return None;
        }
        self.underside_height(stepover / 2.0)
    }

    /// The stepover whose ridges on a flat floor are `height` mm high, for a
    /// ball end mill or a tapered ball: the inverse of
    /// [`Tool::scallop_height`]. On a ball of radius R, `2 · sqrt(h · (2R − h))`;
    /// beyond the ball of a tapered ball, along its cone. That is the width
    /// the tool cuts at that depth, so a height the tool's whole width does
    /// not reach gives the tool's diameter: no stepover wider than that is
    /// one whose passes meet.
    ///
    /// `None` for any other kind, and for a height below 0 or not a number.
    pub fn stepover_for_scallop(&self, height: f64) -> Option<f64> {
        if self.ball_radius().is_none() || !(height >= 0.0) || !height.is_finite() {
            return None;
        }
        Some(self.cutting_width_at(height))
    }

    /// Checks that the tool describes something that can exist and cut.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("name must not be empty".into());
        }
        positive(self.diameter, "diameter")?;
        positive(self.shank_diameter, "shank diameter")?;
        if let Some(v) = self.flute_length {
            positive(v, "flute length")?;
        }
        if let Some(v) = self.length {
            positive(v, "overall length")?;
        }
        if let Some(v) = self.shoulder_length {
            positive(v, "shoulder length")?;
            if self.flute_length.is_some_and(|flutes| v < flutes) {
                return Err("shoulder length must be at least the flute length".into());
            }
        }
        for (value, what) in [
            (self.thread_diameter, "thread diameter"),
            (self.pitch, "pitch"),
            (self.drill_diameter, "drill diameter"),
        ] {
            if let Some(v) = value {
                positive(v, what)?;
            }
        }
        match self.kind {
            ToolKind::FlatEnd | ToolKind::BallEnd => {}
            ToolKind::Drill => {
                let angle = self.tip_angle.ok_or("a drill needs a tip angle")?;
                if !(angle.is_finite() && angle > 0.0 && angle < 180.0) {
                    return Err("tip angle must be between 0 and 180 degrees".into());
                }
            }
            ToolKind::ThreadMill => {
                if let Some(thread) = self.thread_diameter {
                    for (value, what) in [
                        (self.pitch, "pitch"),
                        (self.drill_diameter, "drill diameter"),
                    ] {
                        if value.is_some_and(|v| v >= thread) {
                            return Err(format!("{what} must be smaller than the thread diameter"));
                        }
                    }
                }
            }
            ToolKind::TaperedBall => {
                let angle = self
                    .tip_angle
                    .ok_or("a tapered ball needs the included angle of its taper")?;
                if !(angle.is_finite() && angle > 0.0 && angle < 180.0) {
                    return Err("the taper's angle must be between 0 and 180 degrees".into());
                }
                let tip = self
                    .tip_diameter
                    .ok_or("a tapered ball needs the diameter of the ball at its tip")?;
                positive(tip, "the diameter of the ball at the tip")?;
                // Where the ball meets the cone: R cos α from the axis.
                let reach = tip / 2.0 * (angle / 2.0).to_radians().cos();
                if reach > self.diameter / 2.0 + 1e-9 {
                    return Err(
                        "the ball at the tip would be wider than the tool: make the ball smaller or the diameter larger"
                            .into(),
                    );
                }
                if tip >= self.diameter {
                    return Err(
                        "the diameter of the ball at the tip must be smaller than the diameter".into(),
                    );
                }
            }
            ToolKind::VBit => {
                let angle = self.tip_angle.ok_or("a V-bit needs a tip angle")?;
                if !(angle.is_finite() && angle > 0.0 && angle < 180.0) {
                    return Err("tip angle must be between 0 and 180 degrees".into());
                }
                let tip = self.tip_diameter.unwrap_or(0.0);
                if !(tip.is_finite() && tip >= 0.0 && tip < self.diameter) {
                    return Err(
                        "tip diameter must be 0 or more and smaller than the diameter".into(),
                    );
                }
            }
            ToolKind::CornerRound => {
                let radius = self
                    .corner_radius
                    .ok_or("a corner-rounding bit needs a corner radius")?;
                positive(radius, "corner radius")?;
                let tip = self.tip_diameter.unwrap_or(0.0);
                if !(tip.is_finite() && tip >= 0.0) {
                    return Err("tip diameter must be 0 or more".into());
                }
                if tip + 2.0 * radius > self.diameter + 1e-6 {
                    return Err(
                        "the diameter must be at least the tip diameter plus twice the corner radius"
                            .into(),
                    );
                }
            }
        }
        if has_duplicates(&self.recommended_for) {
            return Err("a material is listed twice under recommended for".into());
        }
        if let Some(inventory) = &self.inventory {
            inventory.validate()?;
        }
        for (i, item) in self.verify.iter().enumerate() {
            if item.field.trim().is_empty() {
                return Err("an item to verify needs a field".into());
            }
            if self.verify[..i].iter().any(|o| o.field == item.field) {
                return Err(format!("\"{}\" is listed twice to verify", item.field));
            }
        }
        for (i, c) in self.cutting.iter().enumerate() {
            if c.material.key().trim().is_empty() {
                return Err("cutting settings need a material".into());
            }
            if c.rpm == 0 {
                return Err("spindle speed must be greater than 0".into());
            }
            positive(c.feed, "feed")?;
            positive(c.plunge, "plunge")?;
            positive(c.stepover, "stepover")?;
            positive(c.stepdown, "stepdown")?;
            // A percentage that comes to exactly the diameter may be off by rounding.
            if c.stepover > self.diameter * (1.0 + 1e-9) {
                return Err(format!(
                    "the stepover for {}{} must not be larger than the diameter",
                    c.material.0,
                    c.profile
                        .as_ref()
                        .map_or(String::new(), |p| format!(" ({p})"))
                ));
            }
            if c.passes == Some(0) {
                return Err("passes must be greater than 0".into());
            }
            if self.cutting[..i]
                .iter()
                .any(|other| other.material == c.material && other.profile == c.profile)
            {
                return Err(match &c.profile {
                    None => "only one set of cutting settings per material".into(),
                    Some(profile) => format!(
                        "only one set of cutting settings per material for the profile \"{profile}\""
                    ),
                });
            }
            for entry in &c.log {
                real_date(&entry.date)?;
                if entry.text.trim().is_empty() && entry.run.is_none() {
                    return Err("a log entry needs a text".into());
                }
                if let Some(minutes) = entry.minutes {
                    if !(minutes.is_finite() && minutes > 0.0 && minutes <= CutResult::MOST_MINUTES) {
                        return Err(format!(
                            "a log entry's minutes must be greater than 0 and at most {}",
                            CutResult::MOST_MINUTES
                        ));
                    }
                }
                if let Some(run) = &entry.run {
                    if run.files.is_empty() || run.files.iter().any(|f| f.trim().is_empty()) {
                        return Err("a logged run needs the names of its files".into());
                    }
                }
            }
        }
        Ok(())
    }
}

impl Inventory {
    fn validate(&self) -> Result<(), String> {
        if let Some(price) = self.price {
            if !(price.is_finite() && price >= 0.0) {
                return Err("price must be 0 or more".into());
            }
        }
        match (&self.price, &self.currency) {
            (Some(_), None) => return Err("a price needs a currency".into()),
            (None, Some(_)) => return Err("a currency needs a price".into()),
            _ => {}
        }
        if let Some(currency) = &self.currency {
            if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
                return Err("currency must be three capital letters, such as EUR".into());
            }
        }
        if let Some(date) = &self.purchased {
            real_date(date)?;
        }
        for entry in &self.log {
            real_date(&entry.date)?;
        }
        Ok(())
    }
}

fn positive(value: f64, what: &str) -> Result<(), String> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(format!("{what} must be greater than 0"))
    }
}

fn has_duplicates<T: PartialEq>(items: &[T]) -> bool {
    items
        .iter()
        .enumerate()
        .any(|(i, item)| items[..i].contains(item))
}

/// Checks a `YYYY-MM-DD` date that exists in the calendar.
fn real_date(text: &str) -> Result<(), String> {
    let wrong = || format!("\"{text}\" is not a date written as YYYY-MM-DD");
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        });
    if !shaped {
        return Err(wrong());
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0..4), number(5..7), number(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(wrong()),
    };
    if day == 0 || day > days {
        return Err(wrong());
    }
    Ok(())
}

/// Checks every tool and that ids are unique.
pub fn validate_tools(tools: &[Tool]) -> Result<(), String> {
    for (i, tool) in tools.iter().enumerate() {
        tool.validate()
            .map_err(|e| format!("tool \"{}\": {e}", tool.name))?;
        if tool.id.is_empty() {
            return Err(format!("tool \"{}\" has no id", tool.name));
        }
        if tools[..i].iter().any(|other| other.id == tool.id) {
            return Err(format!("two tools share the id \"{}\"", tool.id));
        }
    }
    Ok(())
}

/// A material's record in Makera CAM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CamMaterial {
    pub id: String,
    pub name: String,
}

/// A material's record in Makera Studio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioMaterial {
    pub id: String,
    pub category_id: String,
    pub name: String,
    /// `Some(false)` for a material added in the app by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<bool>,
    /// For a material added by hand: its creation time, ISO-8601 UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
}

/// A material that cutting settings can be given for, and the records the
/// Makera apps hold for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialInfo {
    pub key: Material,
    /// What the material is called. Without one, its name in the Makera
    /// apps is shown, or its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The material whose suggested feeds and speeds this one takes, for a
    /// material the feeds model does not know by its own key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feeds_as: Option<Material>,
    /// How steeply an end mill goes down into it, in degrees from level, 0
    /// to 45: a project that ramps by material takes a copy. Without one, the
    /// material's built-in angle ([`DEFAULT_RAMP_ANGLES`]) where it has one,
    /// which is never written here; else a project's own ramp angle is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cam: Option<CamMaterial>,
    /// Makera Studio splits some materials into several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub studio: Vec<StudioMaterial>,
}

/// How hard a suggested cut is, from the feeds model's five stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Gentle,
    SlotSafe,
    Standard,
    Firm,
    Aggressive,
}

/// A kind of toolpath a tool can keep a second row per material for, such as
/// adaptive clearing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// 1 to 40 lowercase letters, digits or `_`. Never changes.
    pub key: String,
    /// What is shown, such as "Adaptive".
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Where suggestions for this profile's rows start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Level>,
    /// The suggested plunge is for a ramped entry.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ramping: bool,
    /// Suggestions are shaped for adaptive clearing: a light sideways cut
    /// and a deep stepdown, unsafe as a full-width slot. `None` means yes for
    /// the key `adaptive` and no for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive: Option<bool>,
    /// The cut gets light lubrication.
    #[serde(default, skip_serializing_if = "is_false")]
    pub lubricated: bool,
    /// A full-width cut, such as a slot or a contour.
    #[serde(default, skip_serializing_if = "is_false")]
    pub slot: bool,
}

impl Profile {
    pub fn is_adaptive(&self) -> bool {
        self.adaptive.unwrap_or(self.key == "adaptive")
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A group whose ids in the Makera apps are pinned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<AppIds>,
}

/// Everything a tool-library file holds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolLibrary {
    /// In the order they are shown. Hardwood and softwood need no entry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<MaterialInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    pub tools: Vec<Tool>,
}

impl ToolLibrary {
    pub fn knows_material(&self, material: &Material) -> bool {
        material.is_built_in() || self.materials.iter().any(|m| m.key == *material)
    }

    pub fn profile(&self, key: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.key == key)
    }

    /// Checks the tools, and that everything they refer to is in the library.
    pub fn validate(&self) -> Result<(), String> {
        validate_tools(&self.tools)?;
        self.validate_lists()
    }

    /// Checks the materials, profiles and groups, and that every material
    /// and profile a tool refers to is among them. The tools themselves are
    /// not checked.
    pub fn validate_lists(&self) -> Result<(), String> {
        for (i, material) in self.materials.iter().enumerate() {
            let key = material.key.key();
            if key.trim().is_empty() || key != key.trim() {
                return Err("a material needs a key without spaces around it".into());
            }
            if key.contains('@') {
                // A row on a profile is named material@profile.
                return Err(format!("the material key \"{key}\" may not hold \"@\""));
            }
            if self.materials[..i].iter().any(|o| o.key == material.key) {
                return Err(format!("the material \"{key}\" is listed twice"));
            }
            if let Some(angle) = material.ramp_angle {
                use crate::project::Setup;
                let range = Setup::LOWEST.ramp_angle..=Setup::HIGHEST.ramp_angle;
                if !(angle.is_finite() && range.contains(&angle)) {
                    return Err(format!(
                        "the ramp angle of the material \"{key}\" must be from 0 to 45 degrees"
                    ));
                }
            }
        }
        for (i, profile) in self.profiles.iter().enumerate() {
            let key = &profile.key;
            let well_formed = (1..=40).contains(&key.len())
                && key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !well_formed {
                return Err(format!(
                    "the profile key \"{key}\" must be 1 to 40 lowercase letters, digits or _"
                ));
            }
            if profile.label.trim().is_empty() {
                return Err(format!("the profile \"{key}\" needs a label"));
            }
            for other in &self.profiles[..i] {
                if other.key == *key {
                    return Err(format!("the profile \"{key}\" is listed twice"));
                }
                if other.label.to_lowercase() == profile.label.to_lowercase() {
                    return Err(format!("two profiles are labelled \"{}\"", profile.label));
                }
            }
        }
        for (i, group) in self.groups.iter().enumerate() {
            if self.groups[..i].iter().any(|o| o.path == group.path) {
                return Err(format!("the group \"{}\" is listed twice", group.path));
            }
        }
        for tool in &self.tools {
            let wear = tool.inventory.iter().flat_map(|inventory| &inventory.log);
            let materials = tool
                .cutting
                .iter()
                .map(|c| &c.material)
                .chain(&tool.recommended_for)
                .chain(wear.filter_map(|entry| entry.material.as_ref()));
            for material in materials {
                if !self.knows_material(material) {
                    return Err(format!(
                        "tool \"{}\": the material \"{}\" is not in the material list",
                        tool.name,
                        material.key()
                    ));
                }
            }
            for profile in tool.cutting.iter().filter_map(|c| c.profile.as_deref()) {
                if self.profile(profile).is_none() {
                    return Err(format!(
                        "tool \"{}\": the profile \"{profile}\" is not in the profile list",
                        tool.name
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Writes a tool library as a tool-library file.
pub fn library_to_file_json(library: &ToolLibrary) -> String {
    file::write(TOOL_LIBRARY_KIND, TOOL_LIBRARY_FORMAT_VERSION, library)
}

/// Reads a tool-library file written by this or any earlier version of the app.
pub fn library_from_file_json(text: &str) -> Result<ToolLibrary, FileError> {
    let library: ToolLibrary = file::read(
        text,
        TOOL_LIBRARY_KIND,
        TOOL_LIBRARY_FORMAT_VERSION,
        MIGRATIONS,
    )?;
    library.validate().map_err(FileError::Invalid)?;
    Ok(library)
}

/// Writes a tool list alone as a tool-library file.
pub fn tools_to_file_json(tools: &[Tool]) -> String {
    library_to_file_json(&ToolLibrary {
        tools: tools.to_vec(),
        ..ToolLibrary::default()
    })
}

/// Reads the tools of a tool-library file.
pub fn tools_from_file_json(text: &str) -> Result<Vec<Tool>, FileError> {
    library_from_file_json(text).map(|library| library.tools)
}

/// Why a tool is on the list of things to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttentionKind {
    /// A row whose latest result at its present numbers is a failure.
    Failed,
    /// A row whose latest result at its present numbers is still to confirm.
    Provisional,
    /// Something noted as still to check.
    Verify,
    /// A tool this app cuts with that has no cutting settings at all.
    NoCutting,
    /// A tool this app cuts with whose flute length is unknown, so no depth
    /// can be checked against it.
    FluteLength,
}

/// One thing about one tool that wants looking at.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    pub tool_id: String,
    pub tool_name: String,
    pub kind: AttentionKind,
    /// For a row's result: the row.
    pub material: Option<Material>,
    pub profile: Option<String>,
    /// For a row's result: when it was logged.
    pub date: Option<String>,
    /// For a row's result, what was logged; for something to check, the
    /// field and its note.
    pub text: Option<String>,
}

/// What wants looking at in a tool list: failures first, then results still
/// to confirm, things to check, and what is missing. Within a kind, in the
/// order of the list.
///
/// A failed or provisional result counts only while the row still has the
/// numbers it was cut at: change them and the row is untested, which is not
/// by itself something to look at.
pub fn needs_attention(tools: &[Tool]) -> Vec<Attention> {
    let mut out = Vec::new();
    for tool in tools {
        let item = |kind| Attention {
            tool_id: tool.id.clone(),
            tool_name: tool.name.clone(),
            kind,
            material: None,
            profile: None,
            date: None,
            text: None,
        };
        for row in &tool.cutting {
            let Some(result) = row.current_result() else {
                continue;
            };
            let kind = match result.outcome {
                Some(Outcome::Failed) => AttentionKind::Failed,
                Some(Outcome::Provisional) => AttentionKind::Provisional,
                Some(Outcome::Ok) | None => continue,
            };
            out.push(Attention {
                material: Some(row.material.clone()),
                profile: row.profile.clone(),
                date: Some(result.date.clone()),
                text: Some(result.text.clone()),
                ..item(kind)
            });
        }
        for check in &tool.verify {
            out.push(Attention {
                text: Some(match &check.note {
                    Some(note) => format!("{}: {note}", check.field),
                    None => check.field.clone(),
                }),
                ..item(AttentionKind::Verify)
            });
        }
        if tool.kind.is_used_by_operations() {
            if tool.cutting.is_empty() {
                out.push(item(AttentionKind::NoCutting));
            }
            if tool.flute_length.is_none() {
                out.push(item(AttentionKind::FluteLength));
            }
        }
    }
    // Stable: tools keep their order within a kind.
    out.sort_by_key(|item| item.kind);
    out
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    pub fn end_mill() -> Tool {
        Tool {
            id: "t-endmill".into(),
            flute_length: Some(22.0),
            length: Some(45.0),
            flutes: Some(1),
            cutting: vec![CuttingSettings::new(
                Material::HARDWOOD,
                12000,
                600.0,
                90.0,
                1.27,
                0.62,
            )],
            ..Tool::new("Ø3.175×22 1F Downcut", ToolKind::FlatEnd, 3.175)
        }
    }

    /// A 3 mm corner-rounding bit with a 2 mm tip.
    pub fn fillet_bit() -> Tool {
        Tool {
            id: "t-fillet".into(),
            tip_diameter: Some(2.0),
            corner_radius: Some(3.0),
            flute_length: Some(6.0),
            shank_diameter: 6.0,
            length: Some(40.0),
            flutes: Some(2),
            cutting: vec![CuttingSettings::new(
                Material::HARDWOOD,
                12000,
                500.0,
                150.0,
                0.5,
                1.5,
            )],
            ..Tool::new("R3 corner rounding", ToolKind::CornerRound, 8.0)
        }
    }

    pub fn v_bit() -> Tool {
        Tool {
            id: "t-vbit".into(),
            tip_diameter: Some(0.1),
            tip_angle: Some(60.0),
            flute_length: Some(15.5),
            shank_diameter: 6.0,
            length: Some(46.5),
            flutes: Some(2),
            ..Tool::new("60° V-groove Ø12 S6", ToolKind::VBit, 12.0)
        }
    }

    /// A tapered ball-nosed bit: a 0.5 mm ball, a 30° taper, 3.175 mm at
    /// the top of the taper.
    pub fn tapered_ball() -> Tool {
        Tool {
            id: "t-tapered".into(),
            tip_diameter: Some(0.5),
            tip_angle: Some(30.0),
            flute_length: Some(20.0),
            length: Some(50.0),
            flutes: Some(2),
            ..Tool::new("R0.25 30° Tapered Ball Ø3.175 2F", ToolKind::TaperedBall, 3.175)
        }
    }

    /// A library that uses every field a tool-library file can hold. The
    /// names, ids, shop and prices are made up.
    pub fn full_library() -> ToolLibrary {
        let aluminum = Material::new("aluminum");
        let slot_safe = CuttingSettings {
            stepover: 2.4,
            stepover_unit: StepoverUnit::Percent,
            ids: Some(AppIds {
                cam: Some("{00000000-0000-4000-8000-0000000000c1}".into()),
                studio: Some("00000000-0000-7000-8000-0000000000d1".into()),
            }),
            cam_flag: Some(1),
            cam_extra: Some("1".into()),
            modified: Some("2026-01-02T03:04:05Z".into()),
            ..CuttingSettings::new(Material::HARDWOOD, 12000, 2000.0, 180.0, 2.4, 1.75)
        };
        let mut adaptive = CuttingSettings::new(aluminum.clone(), 12000, 800.0, 180.0, 0.72, 3.0);
        adaptive.profile = Some("adaptive".into());
        adaptive.log = vec![
            CutResult {
                date: "2026-02-01".into(),
                outcome: Some(Outcome::Failed),
                at: Some(CutValues {
                    feed: 550.0,
                    stepdown: 6.0,
                    ..adaptive.values()
                }),
                minutes: None,
                run: None,
                text: "Spindle alarm after a few minutes.".into(),
            },
            CutResult {
                date: "2026-02-02".into(),
                outcome: Some(Outcome::Provisional),
                at: Some(adaptive.values()),
                minutes: None,
                run: None,
                text: "Edges clean.".into(),
            },
            CutResult {
                date: "2025-12-24".into(),
                outcome: None,
                at: None,
                minutes: None,
                run: None,
                text: "From before entries recorded their numbers.".into(),
            },
        ];
        let end_mill = Tool {
            id: "t-alu".into(),
            flute_length: Some(18.0),
            shoulder_length: Some(19.0),
            length: Some(50.0),
            flutes: Some(3),
            studio_unknown_1: Some(0.5),
            group: Some("End mills/Metal".into()),
            number: Some(4),
            coating: Some("DLC".into()),
            style: Some("Alu".into()),
            note: Some("Ramp every aluminium operation.".into()),
            recommended_for: vec![Material::HARDWOOD, aluminum.clone()],
            apps: Some(vec![MakeraApp::Cam]),
            ids: Some(AppIds {
                cam: Some("{00000000-0000-4000-8000-0000000000a1}".into()),
                studio: None,
            }),
            source: Some(Source {
                url: Some("https://example.com/end-mill".into()),
                invoice: Some("1/2026".into()),
                size_note: Some("6x18x6Dx50L".into()),
            }),
            inventory: Some(Inventory {
                quantity: Some(1),
                price: Some(24.5),
                currency: Some("EUR".into()),
                purchased: Some("2026-01-15".into()),
                log: vec![WearEntry {
                    date: "2026-02-01".into(),
                    kind: WearKind::Broken,
                    material: Some(aluminum.clone()),
                    note: Some("Snapped on a plunge.".into()),
                }],
            }),
            verify: vec![VerifyItem {
                field: "length".into(),
                note: Some("The shop lists two lengths. Measure it.".into()),
            }],
            cutting: vec![slot_safe, adaptive],
            ..Tool::new("Ø6×18 3F Alu", ToolKind::FlatEnd, 6.0)
        };
        let chamfer = Tool {
            id: "t-chamfer".into(),
            tip_diameter: Some(0.0),
            tip_angle: Some(90.0),
            fusion_type: Some(FusionType::ChamferMill),
            apps: Some(vec![]),
            ..Tool::new("90° Chamfer Ø6", ToolKind::VBit, 6.0)
        };
        ToolLibrary {
            materials: vec![MaterialInfo {
                key: aluminum,
                label: None,
                feeds_as: None,
                ramp_angle: None,
                cam: Some(CamMaterial {
                    id: "{00000000-0000-4000-8000-0000000000b1}".into(),
                    name: "Aluminum".into(),
                }),
                studio: vec![StudioMaterial {
                    id: "00000000-0000-7000-8000-0000000000b2".into(),
                    category_id: "00000000-0000-7000-8000-0000000000b3".into(),
                    name: "6061 Aluminum".into(),
                    builtin: Some(false),
                    modified: Some("2026-01-02T03:04:05Z".into()),
                }],
            }],
            profiles: vec![Profile {
                key: "adaptive".into(),
                label: "Adaptive".into(),
                note: Some("Stepover is the optimal load.".into()),
                level: Some(Level::Standard),
                ramping: true,
                adaptive: Some(true),
                lubricated: true,
                slot: false,
            }],
            groups: vec![Group {
                path: "End mills".into(),
                ids: Some(AppIds {
                    cam: Some("{00000000-0000-4000-8000-0000000000e1}".into()),
                    studio: None,
                }),
            }],
            tools: vec![end_mill, chamfer],
        }
    }
}

#[cfg(test)]
mod tests {
    /// The built-in ramp angles: the twelve materials, each within the range
    /// a ramp angle may have; a material of the user's own has none.
    #[test]
    fn the_built_in_ramp_angles() {
        let table: Vec<(&str, f64)> = DEFAULT_RAMP_ANGLES.to_vec();
        assert_eq!(table.len(), 12);
        for (key, angle) in &table {
            assert!((0.0..=45.0).contains(angle), "{key}");
            assert_eq!(default_ramp_angle(key), Some(*angle));
            assert_eq!(Material::new(*key).default_ramp_angle(), Some(*angle));
        }
        let keys: std::collections::BTreeSet<_> = table.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys.len(), 12, "a key twice");
        let get = |k: &str| default_ramp_angle(k).unwrap();
        assert_eq!(
            [get("softwood"), get("hardwood"), get("epoxy_tooling"), get("plastic"), get("bakelite"), get("pcb")],
            [5.0, 5.0, 5.0, 5.0, 4.0, 3.0]
        );
        assert_eq!(
            [get("carbon_fiber"), get("synthetic_stone"), get("aluminum"), get("brass"), get("copper"), get("titanium")],
            [3.0, 3.0, 2.0, 2.0, 2.0, 1.0]
        );
        assert_eq!(Material::new("oak").default_ramp_angle(), None);
    }

    /// A library never holds the built-in angles: of materials with the
    /// built-in kind, one with an angle of its own is written and read back
    /// with it, an own angle that equals the built-in one stays the user's
    /// own, and the rest come back with none.
    #[test]
    fn a_library_written_holds_only_the_ramp_angles_set() {
        let mut library = fixtures::full_library();
        let entry = |key: &str, angle: Option<f64>| MaterialInfo {
            key: Material::new(key),
            label: None,
            feeds_as: None,
            ramp_angle: angle,
            cam: None,
            studio: Vec::new(),
        };
        library.materials.retain(|m| m.key.key() != "aluminum");
        library.materials.extend([
            entry("aluminum", Some(1.5)),
            entry("brass", None),
            entry("copper", Some(2.0)),
            entry("titanium", None),
        ]);
        let angles = |l: &ToolLibrary| -> Vec<(String, Option<f64>)> {
            l.materials.iter().map(|m| (m.key.key().to_string(), m.ramp_angle)).collect()
        };
        let want = angles(&library);
        let json = library_to_file_json(&library);
        assert_eq!(json.matches("\"rampAngle\"").count(), 2, "{json}");
        let back = library_from_file_json(&json).unwrap();
        assert_eq!(angles(&back), want);
        // The tool file holds none of them either.
        assert!(!tools_to_file_json(&library.tools).contains("rampAngle"));
    }

    /// Each key of the table is one the feeds model knows, so a mistyped key
    /// is caught: a material of no use is not given an angle.
    #[test]
    fn the_built_in_ramp_angles_are_for_materials_the_app_knows() {
        for (key, _) in DEFAULT_RAMP_ANGLES {
            assert!(crate::feeds::covers(key), "{key}");
        }
    }

    use super::fixtures::*;
    use super::*;

    #[test]
    fn a_corner_rounding_bit_needs_a_radius_that_fits_its_body() {
        let mut bit = fillet_bit();
        assert_eq!(bit.validate(), Ok(()));
        let text = tools_to_file_json(std::slice::from_ref(&bit));
        assert!(text.contains("corner_round") && text.contains("cornerRadius"));
        assert_eq!(tools_from_file_json(&text).unwrap(), vec![bit.clone()]);
        bit.corner_radius = Some(4.0);
        assert!(bit
            .validate()
            .unwrap_err()
            .contains("twice the corner radius"));
        bit.corner_radius = None;
        assert!(bit
            .validate()
            .unwrap_err()
            .contains("needs a corner radius"));
    }

    #[test]
    fn valid_tools_pass() {
        assert_eq!(end_mill().validate(), Ok(()));
        assert_eq!(v_bit().validate(), Ok(()));
    }

    #[test]
    fn v_bit_needs_an_angle_and_a_tip_smaller_than_the_body() {
        let mut tool = v_bit();
        tool.tip_angle = None;
        assert!(tool.validate().is_err());

        let mut tool = v_bit();
        tool.tip_diameter = Some(12.0);
        assert!(tool.validate().is_err());

        let mut tool = v_bit();
        tool.tip_diameter = None;
        assert_eq!(
            tool.validate(),
            Ok(()),
            "a missing tip means a perfect point"
        );
    }

    #[test]
    fn duplicate_material_rows_are_rejected() {
        let mut tool = end_mill();
        tool.cutting.push(tool.cutting[0].clone());
        assert!(tool.validate().is_err());
    }

    #[test]
    fn a_material_takes_one_plain_row_and_one_per_profile() {
        let mut tool = end_mill();
        let mut adaptive = tool.cutting[0].clone();
        adaptive.profile = Some("adaptive".into());
        adaptive.feed = 900.0;
        tool.cutting.insert(0, adaptive.clone());
        assert_eq!(tool.validate(), Ok(()));

        // The plain row is the one used unless a profile is asked for.
        assert_eq!(tool.cutting_for(&Material::HARDWOOD).unwrap().feed, 600.0);
        let row = tool.cutting_row(&Material::HARDWOOD, Some("adaptive"));
        assert_eq!(row.unwrap().feed, 900.0);
        assert_eq!(tool.cutting_row(&Material::HARDWOOD, Some("finish")), None);
        assert_eq!(tool.cutting_for(&Material::SOFTWOOD), None);

        tool.cutting.push(adaptive);
        assert!(tool.validate().unwrap_err().contains("adaptive"));
    }

    #[test]
    fn the_current_result_is_the_newest_one_at_the_rows_numbers() {
        let mut row = end_mill().cutting.remove(0);
        assert_eq!(row.current_result(), None);
        let entry = |date: &str, outcome, at, text: &str| CutResult {
            date: date.into(),
            outcome: Some(outcome),
            at,
            minutes: None,
            run: None,
            text: text.into(),
        };
        let faster = CutValues {
            feed: 900.0,
            ..row.values()
        };
        row.log = vec![
            entry("2026-03-02", Outcome::Failed, Some(row.values()), "first"),
            entry("2026-03-02", Outcome::Ok, Some(row.values()), "second"),
            entry("2026-03-01", Outcome::Failed, Some(row.values()), "older"),
            entry("2026-03-09", Outcome::Failed, Some(faster), "other numbers"),
            entry("2026-03-10", Outcome::Failed, None, "numbers unknown"),
        ];
        assert_eq!(row.current_result().unwrap().text, "second");

        // Changing the row's numbers leaves it untested.
        row.feed = 900.0;
        assert_eq!(row.current_result().unwrap().text, "other numbers");
        row.stepover_unit = StepoverUnit::Percent;
        assert_eq!(row.current_result(), None);
    }

    #[test]
    fn a_run_without_an_outcome_does_not_hide_a_failure() {
        let mut row = end_mill().cutting.remove(0);
        let run = Some(CutRun {
            project: "Rose".into(),
            step: "Chessboard".into(),
            files: vec!["Rose-pocket.nc".into()],
        });
        let failed = CutResult {
            date: "2026-03-02".into(),
            outcome: Some(Outcome::Failed),
            at: Some(row.values()),
            minutes: None,
            run: None,
            text: "burnt".into(),
        };
        let ran = CutResult {
            date: "2026-03-05".into(),
            outcome: None,
            minutes: Some(11.5),
            run,
            text: String::new(),
            ..failed.clone()
        };
        row.log = vec![failed.clone(), ran.clone()];
        assert_eq!(row.current_result(), Some(&failed));
        let tool = Tool {
            cutting: vec![row.clone()],
            ..end_mill()
        };
        let attention = needs_attention(std::slice::from_ref(&tool));
        assert!(attention.iter().any(|a| a.kind == AttentionKind::Failed));

        // With an outcome it counts, as any entry does.
        row.log[1].outcome = Some(Outcome::Ok);
        assert_eq!(row.current_result(), Some(&row.log[1]));
        // A note without an outcome that is not a run counts as before.
        row.log[1] = CutResult {
            outcome: None,
            run: None,
            text: "looked fine".into(),
            ..ran
        };
        assert_eq!(row.current_result(), Some(&row.log[1]));
    }

    #[test]
    fn what_needs_attention_is_listed_worst_first() {
        // The full library's end mill has an adaptive row whose latest result
        // at its present numbers is provisional, and a length to verify.
        let mut tools = full_library().tools;
        let mut bare = Tool::new("Bare V", ToolKind::VBit, 6.0);
        bare.id = "t-bare".into();
        bare.tip_angle = Some(60.0);
        tools.insert(0, bare);
        let mut drill = Tool::new("Drill", ToolKind::Drill, 2.0);
        drill.id = "t-drill".into();
        tools.push(drill);

        let list = needs_attention(&tools);
        let kinds: Vec<(AttentionKind, &str)> =
            list.iter().map(|a| (a.kind, a.tool_id.as_str())).collect();
        assert_eq!(
            kinds,
            [
                (AttentionKind::Provisional, "t-alu"),
                (AttentionKind::Verify, "t-alu"),
                (AttentionKind::NoCutting, "t-bare"),
                (AttentionKind::NoCutting, "t-chamfer"),
                (AttentionKind::NoCutting, "t-drill"),
                (AttentionKind::FluteLength, "t-bare"),
                (AttentionKind::FluteLength, "t-chamfer"),
                (AttentionKind::FluteLength, "t-drill"),
            ],
            "a drill is cut with, so what it lacks is listed too"
        );
        // A ball end mill and a tapered ball are cut with too; a thread mill is not.
        for (kind, listed) in [
            (ToolKind::BallEnd, true),
            (ToolKind::TaperedBall, true),
            (ToolKind::ThreadMill, false),
        ] {
            let mut tools = tools.clone();
            tools.last_mut().unwrap().kind = kind;
            let lacks: Vec<AttentionKind> = needs_attention(&tools)
                .iter()
                .filter(|a| a.tool_id == "t-drill")
                .map(|a| a.kind)
                .collect();
            let want = if listed {
                vec![AttentionKind::NoCutting, AttentionKind::FluteLength]
            } else {
                vec![]
            };
            assert_eq!(lacks, want, "{kind:?}");
        }
        let provisional = &list[0];
        assert_eq!(provisional.material, Some(Material::new("aluminum")));
        assert_eq!(provisional.profile.as_deref(), Some("adaptive"));
        assert_eq!(provisional.date.as_deref(), Some("2026-02-02"));
        assert_eq!(provisional.text.as_deref(), Some("Edges clean."));
        assert!(list[1].text.as_deref().unwrap().starts_with("length: "));

        // A failure comes first; a later ok at the same numbers clears it;
        // changing the row's numbers leaves it untested, and off the list.
        fn row(tools: &mut [Tool]) -> &mut CuttingSettings {
            &mut tools[1].cutting[1]
        }
        let at = row(&mut tools).values();
        row(&mut tools).log.push(CutResult {
            date: "2026-02-03".into(),
            outcome: Some(Outcome::Failed),
            at: Some(at.clone()),
            minutes: None,
            run: None,
            text: "Welded a flute.".into(),
        });
        let list = needs_attention(&tools);
        assert_eq!(list[0].kind, AttentionKind::Failed);
        assert_eq!(list[0].text.as_deref(), Some("Welded a flute."));
        row(&mut tools).log.push(CutResult {
            date: "2026-02-04".into(),
            outcome: Some(Outcome::Ok),
            at: Some(at),
            minutes: None,
            run: None,
            text: "Fine with lubricant.".into(),
        });
        assert_eq!(needs_attention(&tools)[0].kind, AttentionKind::Verify);
        row(&mut tools).log.pop();
        row(&mut tools).feed += 50.0;
        assert_eq!(needs_attention(&tools)[0].kind, AttentionKind::Verify);
    }

    #[test]
    fn dates_must_exist() {
        for good in ["2026-01-31", "2024-02-29", "2000-02-29"] {
            assert_eq!(real_date(good), Ok(()), "{good}");
        }
        for bad in [
            "2026-02-29",
            "1900-02-29",
            "2026-13-01",
            "2026-04-31",
            "2026-00-10",
            "2026-01-00",
            "2026-1-1",
            "26-01-01",
            "2026/01/01",
            "",
        ] {
            assert!(real_date(bad).is_err(), "{bad}");
        }
        let mut tool = end_mill();
        tool.cutting[0].log.push(CutResult {
            date: "yesterday".into(),
            outcome: None,
            at: None,
            minutes: None,
            run: None,
            text: "Fine.".into(),
        });
        assert!(tool.validate().unwrap_err().contains("yesterday"));
    }

    #[test]
    fn a_price_and_its_currency_come_together() {
        let mut tool = end_mill();
        tool.inventory = Some(Inventory {
            price: Some(10.0),
            ..Inventory::default()
        });
        assert!(tool.validate().unwrap_err().contains("currency"));
        tool.inventory.as_mut().unwrap().currency = Some("eur".into());
        assert!(tool.validate().unwrap_err().contains("capital"));
        tool.inventory.as_mut().unwrap().currency = Some("EUR".into());
        assert_eq!(tool.validate(), Ok(()));
        tool.inventory.as_mut().unwrap().price = None;
        assert!(tool.validate().unwrap_err().contains("price"));
    }

    #[test]
    fn a_library_must_hold_what_its_tools_refer_to() {
        assert_eq!(full_library().validate(), Ok(()));

        let mut library = full_library();
        library.materials.clear();
        assert!(library
            .validate()
            .unwrap_err()
            .contains("\"aluminum\" is not in the material list"));

        let mut library = full_library();
        library.profiles.clear();
        assert!(library
            .validate()
            .unwrap_err()
            .contains("\"adaptive\" is not in the profile list"));

        let mut library = full_library();
        library.profiles.push(Profile {
            key: "rest".into(),
            label: "ADAPTIVE".into(),
            ..library.profiles[0].clone()
        });
        assert!(library.validate().unwrap_err().contains("labelled"));
        library.profiles[1].label = "Rest".into();
        assert_eq!(library.validate(), Ok(()));
        library.profiles[1].key = "Rest machining".into();
        assert!(library.validate().unwrap_err().contains("profile key"));
    }

    #[test]
    fn a_materials_ramp_angle_is_kept_and_checked() {
        let mut library = full_library();
        // Without one, nothing is written.
        assert!(!library_to_file_json(&library).contains("rampAngle"));
        library.materials[0].ramp_angle = Some(1.5);
        let text = library_to_file_json(&library);
        assert!(text.contains("\"rampAngle\": 1.5"), "{text}");
        assert_eq!(library_from_file_json(&text).unwrap(), library);
        for (angle, ok) in [(0.0, true), (45.0, true), (45.5, false), (-1.0, false), (f64::NAN, false)] {
            library.materials[0].ramp_angle = Some(angle);
            assert_eq!(library.validate().is_ok(), ok, "{angle}");
        }
        library.materials[0].ramp_angle = Some(90.0);
        assert_eq!(
            library.validate().unwrap_err(),
            "the ramp angle of the material \"aluminum\" must be from 0 to 45 degrees"
        );
    }

    #[test]
    fn a_profile_called_adaptive_is_adaptive_unless_it_says_otherwise() {
        let mut profile = full_library().profiles.remove(0);
        profile.adaptive = None;
        assert!(profile.is_adaptive());
        profile.adaptive = Some(false);
        assert!(!profile.is_adaptive());
        profile.adaptive = None;
        profile.key = "finish".into();
        assert!(!profile.is_adaptive());
    }

    #[test]
    fn thread_mills_are_kept_but_not_cut_with_and_ball_end_mills_are_cut_with() {
        let ball = Tool::new("Ø1 Ball", ToolKind::BallEnd, 1.0);
        let mut drill = Tool::new("Ø2.7 Drill", ToolKind::Drill, 2.7);
        let mut thread = Tool::new("M3 Thread Mill", ToolKind::ThreadMill, 2.42);
        assert_eq!(ball.validate(), Ok(()));
        assert!(drill.validate().unwrap_err().contains("tip angle"));
        drill.tip_angle = Some(118.0);
        assert_eq!(drill.validate(), Ok(()));
        assert_eq!(thread.validate(), Ok(()));
        thread.thread_diameter = Some(3.0);
        thread.pitch = Some(0.5);
        thread.drill_diameter = Some(2.5);
        assert_eq!(thread.validate(), Ok(()));
        thread.pitch = Some(3.0);
        assert!(thread.validate().unwrap_err().contains("pitch"));
        thread.pitch = Some(0.5);

        let mut tools = vec![ball, drill, thread];
        for (i, tool) in tools.iter_mut().enumerate() {
            tool.id = format!("t{i}");
            assert_eq!(
                tool.kind.is_used_by_operations(),
                tool.kind != ToolKind::ThreadMill
            );
        }
        let text = tools_to_file_json(&tools);
        assert!(["ball_end", "drill", "thread_mill"]
            .iter()
            .all(|kind| text.contains(&format!("\"kind\": \"{kind}\""))));
        assert_eq!(tools_from_file_json(&text).unwrap(), tools);
        assert!(ToolKind::CornerRound.is_used_by_operations());
        assert!(ToolKind::TaperedBall.is_used_by_operations());
    }

    #[test]
    fn a_shared_tool_keeps_what_cuts_and_drops_what_is_the_owners() {
        let full = full_library().tools.remove(0);
        let shared = full.for_sharing();
        assert_eq!(
            (&shared.source, &shared.inventory, &shared.ids),
            (&None, &None, &None)
        );
        assert!(shared.verify.is_empty());
        assert!(shared.cutting.iter().all(|row| row.log.is_empty()
            && row.ids.is_none()
            && row.cam_flag.is_none()
            && row.cam_extra.is_none()
            && row.modified.is_none()));

        // Geometry, the note and every row's numbers stay.
        assert_eq!(shared.note, full.note);
        assert_eq!(shared.shoulder_length, full.shoulder_length);
        let values = |tool: &Tool| {
            tool.cutting
                .iter()
                .map(|row| (row.material.clone(), row.profile.clone(), row.values()))
                .collect::<Vec<_>>()
        };
        assert_eq!(values(&shared), values(&full));
        assert_eq!(end_mill().for_sharing(), end_mill());
    }

    #[test]
    fn library_round_trips() {
        let tools = vec![end_mill(), v_bit()];
        let text = tools_to_file_json(&tools);
        assert_eq!(tools_from_file_json(&text).unwrap(), tools);

        let library = full_library();
        let text = library_to_file_json(&library);
        assert_eq!(library_from_file_json(&text).unwrap(), library);
    }

    #[test]
    fn duplicate_ids_are_rejected_on_load() {
        let text = tools_to_file_json(&[end_mill(), end_mill()]);
        assert!(matches!(
            tools_from_file_json(&text),
            Err(FileError::Invalid(_))
        ));
    }

    /// Files from every released format version must keep loading.
    #[test]
    fn version_1_fixture_loads() {
        let text = include_str!("../tests/fixtures/tool-library-v1.json");
        let tools = tools_from_file_json(text).unwrap();
        assert_eq!(tools, vec![end_mill(), v_bit()]);
        assert_eq!(
            tools[0].cutting_for(&Material::HARDWOOD).unwrap().feed,
            600.0
        );
    }

    /// Tools that use none of the fields added later are written exactly as
    /// they were before those fields existed, but for the version.
    #[test]
    fn plain_tools_are_written_as_before() {
        let now = format!("\"formatVersion\": {TOOL_LIBRARY_FORMAT_VERSION}");
        let text = include_str!("../tests/fixtures/tool-library-v1.json")
            .replace("\"formatVersion\": 1", &now);
        let lines = |text: &str| text.lines().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(
            lines(&tools_to_file_json(&[end_mill(), v_bit()])),
            lines(&text)
        );
        for (version, kept) in [
            (2, include_str!("../tests/fixtures/tool-library-v2.json")),
            (3, include_str!("../tests/fixtures/tool-library-v3.json")),
            (4, include_str!("../tests/fixtures/tool-library-v4.json")),
        ] {
            assert_eq!(
                lines(&kept.replace(&format!("\"formatVersion\": {version}"), &now)),
                lines(&text)
            );
        }
    }

    /// The full library as version 2 holds it: a material with a ramp angle.
    fn full_library_v2() -> ToolLibrary {
        let mut library = full_library();
        library.materials[0].ramp_angle = Some(2.0);
        library
    }

    /// Version 2 lets a material say its ramp angle. A version 1 file means
    /// what it meant, and is written back as version 2; the fixture loads
    /// and is written back as it was.
    #[test]
    fn version_2_fixture_loads_and_is_what_version_1_becomes() {
        let text = include_str!("../tests/fixtures/tool-library-v2-full.json");
        assert!(text.contains("\"formatVersion\": 2") && text.contains("\"rampAngle\": 2.0"));
        let library = library_from_file_json(text).unwrap();
        assert_eq!(library, full_library_v2());
        assert_eq!(
            library_to_file_json(&library),
            text.replace("\"formatVersion\": 2", "\"formatVersion\": 4")
        );
        let v1 = include_str!("../tests/fixtures/tool-library-v1-full.json");
        let old = library_from_file_json(v1).unwrap();
        assert_eq!(old, full_library());
        assert_eq!(
            library_to_file_json(&old),
            v1.replace("\"formatVersion\": 1", "\"formatVersion\": 4")
        );
    }

    /// The full library as version 3 holds it: a run logged with a row, with
    /// its running minutes and where it came from, and one without a note.
    fn full_library_v3() -> ToolLibrary {
        let mut library = full_library_v2();
        let row = &mut library.tools[0].cutting[1];
        let at = row.values();
        row.log.push(CutResult {
            date: "2026-02-03".into(),
            outcome: Some(Outcome::Ok),
            at: Some(at.clone()),
            minutes: Some(11.5),
            run: Some(CutRun {
                project: "Chessboard".into(),
                step: "Rose".into(),
                files: vec!["Rose - pocket.nc".into(), "Rose - plug.nc".into()],
            }),
            text: "Clean edges.".into(),
        });
        row.log.push(CutResult {
            date: "2026-02-04".into(),
            outcome: None,
            at: Some(at),
            minutes: None,
            run: Some(CutRun {
                project: "Chessboard".into(),
                step: "Rose".into(),
                files: vec!["Rose - plug.nc".into()],
            }),
            text: String::new(),
        });
        library
    }

    /// Version 3 lets a log entry hold a run: its minutes and where it came
    /// from. A version 2 file means what it meant, and is written back as
    /// version 3; the fixture loads and is written back as it was.
    #[test]
    fn version_3_fixture_loads_and_is_what_version_2_becomes() {
        let text = include_str!("../tests/fixtures/tool-library-v3-full.json");
        assert!(text.contains("\"formatVersion\": 3") && text.contains("\"minutes\": 11.5") && text.contains("\"run\": {"));
        let library = library_from_file_json(text).unwrap();
        assert_eq!(library, full_library_v3());
        assert_eq!(
            library_to_file_json(&library),
            text.replace("\"formatVersion\": 3", "\"formatVersion\": 4")
        );
    }

    /// The full library as version 4 holds it: a tapered ball, and a ball
    /// end mill with the angle the Makera apps store on it.
    fn full_library_v4() -> ToolLibrary {
        let mut library = full_library_v3();
        library.tools.push(Tool {
            id: "t-ball".into(),
            tip_angle: Some(60.0),
            flute_length: Some(12.0),
            flutes: Some(2),
            ..Tool::new("Ø6 Ball 2F", ToolKind::BallEnd, 6.0)
        });
        library.tools.push(tapered_ball());
        library
    }

    /// Version 4 lets a tool be a tapered ball. A version 3 file means what
    /// it meant, and is written back as version 4; the fixture loads and is
    /// written back as it was. An app of version 3 refuses a version 4 list
    /// as newer, where it would have called a tapered ball damage.
    #[test]
    fn version_4_fixture_loads_and_is_what_version_3_becomes() {
        let text = include_str!("../tests/fixtures/tool-library-v4-full.json");
        assert!(text.contains("\"formatVersion\": 4") && text.contains("\"kind\": \"tapered_ball\""));
        let library = library_from_file_json(text).unwrap();
        assert_eq!(library, full_library_v4());
        assert_eq!(library_to_file_json(&library), text);
        // A newer file is refused, not read without what it holds.
        let newer = text.replace("\"formatVersion\": 4", "\"formatVersion\": 5");
        assert!(matches!(
            library_from_file_json(&newer),
            Err(FileError::NewerVersion { found: 5, supported: 4 })
        ));
        // What an older app made of a tapered ball: an unknown kind is damage.
        let older = crate::file::read::<ToolLibrary>(
            &text.replace("tapered_ball", "lollipop"),
            TOOL_LIBRARY_KIND,
            TOOL_LIBRARY_FORMAT_VERSION,
            MIGRATIONS,
        );
        match older {
            Err(FileError::Invalid(e)) => assert!(e.contains("unknown variant `lollipop`"), "{e}"),
            other => panic!("{other:?}"),
        }
    }

    /// A tapered ball needs its ball and its taper, the ball no wider than
    /// the tool; it goes through the file as it is.
    #[test]
    fn a_tapered_ball_needs_its_ball_and_its_taper() {
        let bit = tapered_ball();
        assert_eq!(bit.validate(), Ok(()));
        let text = tools_to_file_json(std::slice::from_ref(&bit));
        assert!(text.contains("\"kind\": \"tapered_ball\""), "{text}");
        assert_eq!(tools_from_file_json(&text).unwrap(), vec![bit.clone()]);

        let refused = |change: &dyn Fn(&mut Tool)| {
            let mut tool = tapered_ball();
            change(&mut tool);
            tool.validate().unwrap_err()
        };
        assert_eq!(refused(&|t| t.tip_angle = None), "a tapered ball needs the included angle of its taper");
        for angle in [0.0, 180.0, -5.0, f64::NAN] {
            assert_eq!(refused(&|t| t.tip_angle = Some(angle)), "the taper's angle must be between 0 and 180 degrees");
        }
        assert_eq!(refused(&|t| t.tip_diameter = None), "a tapered ball needs the diameter of the ball at its tip");
        assert_eq!(refused(&|t| t.tip_diameter = Some(0.0)), "the diameter of the ball at the tip must be greater than 0");
        // A ball whose widest, where the cone takes over, is wider than the tool.
        assert_eq!(
            refused(&|t| t.tip_diameter = Some(4.0)),
            "the ball at the tip would be wider than the tool: make the ball smaller or the diameter larger"
        );
        // Narrower there, but as wide as the tool or wider all the same.
        assert_eq!(
            refused(&|t| t.tip_diameter = Some(3.2)),
            "the diameter of the ball at the tip must be smaller than the diameter"
        );
        // A flute length shorter than the taper is left alone, as a V-bit's is.
        let mut short = tapered_ball();
        short.flute_length = Some(2.0);
        assert!(short.underside_height(short.diameter / 2.0).unwrap() > 2.0);
        assert_eq!(short.validate(), Ok(()));

        // A ball end mill's stored angle is no taper, and it needs no tip.
        let ball = Tool { tip_angle: Some(60.0), ..Tool::new("Ø6 Ball", ToolKind::BallEnd, 6.0) };
        assert_eq!(ball.validate(), Ok(()));
        assert_eq!(ball.profile(), crate::sim::ToolProfile::ball(6.0));
    }

    /// The geometry the feeds and the contour read: the ball's radius, the
    /// underside, the width cut at a depth and its inverse, worked out here
    /// from the ball and the cone and held to the helpers.
    #[test]
    fn a_balls_width_at_a_depth_and_its_inverse() {
        let ball = Tool::new("Ø6 Ball", ToolKind::BallEnd, 6.0);
        let bit = tapered_ball();
        assert_eq!(ball.ball_radius(), Some(3.0));
        assert_eq!(bit.ball_radius(), Some(0.25));
        assert_eq!(fixtures::v_bit().ball_radius(), None);
        assert_eq!(fixtures::end_mill().ball_radius(), None);

        // A ball: 2 sqrt(d (2R − d)), then its whole width.
        for (depth, width) in [(0.0, 0.0), (0.5, 2.0 * 2.75f64.sqrt()), (1.0, 2.0 * 5f64.sqrt()), (3.0, 6.0), (4.0, 6.0)] {
            assert!((ball.cutting_width_at(depth) - width).abs() < 1e-12, "{depth}");
        }
        assert_eq!(ball.cutting_width_at(-0.1), 0.0);
        // A tapered ball: on the ball below R (1 − sin α), then along the
        // cone, whose apex is R / sin α below the ball's centre.
        let (r, a) = (0.25, 15f64.to_radians());
        let joint = r * (1.0 - a.sin());
        let cone = |z: f64| 2.0 * (z - r + r / a.sin()) * a.tan();
        for depth in [0.01, 0.1, joint, 0.5, 1.0, 3.0, 5.0] {
            let want = if depth <= joint { 2.0 * (depth * (2.0 * r - depth)).sqrt() } else { cone(depth) };
            let got = bit.cutting_width_at(depth);
            assert!((got - want.min(bit.diameter)).abs() < 1e-12, "{depth}: {got} and {want}");
        }
        // 1 mm deep: about 0.92 mm wide.
        assert!((bit.cutting_width_at(1.0) - 0.919_562).abs() < 1e-6);
        // Never wider than the tool, which this one is from about 5.2 mm down.
        assert_eq!(bit.cutting_width_at(20.0), bit.diameter);

        // The inverse.
        for tool in [&ball, &bit] {
            for k in 1..=50 {
                let width = tool.diameter * k as f64 / 50.0;
                let depth = tool.depth_for_width(width).unwrap();
                assert!((tool.cutting_width_at(depth) - width).abs() < 1e-9, "{} {width}", tool.name);
                assert_eq!(tool.underside_height(width / 2.0), Some(depth));
            }
            assert_eq!(tool.depth_for_width(tool.diameter * 1.01), None);
            assert_eq!(tool.depth_for_width(0.0), Some(0.0));
        }
        // Other kinds read the same way: a flat end mill cuts its width at
        // once, a V-bit along its cone.
        let mill = fixtures::end_mill();
        assert_eq!((mill.cutting_width_at(0.0), mill.depth_for_width(3.0)), (3.175, Some(0.0)));
        let vee = fixtures::v_bit();
        let along = 0.1 + 2.0 * 2.0 * 30f64.to_radians().tan();
        assert!((vee.cutting_width_at(2.0) - along).abs() < 1e-12);
        assert!((vee.depth_for_width(along).unwrap() - 2.0).abs() < 1e-12);
    }

    /// The ridges a stepover leaves, and the stepover a height of ridge
    /// asks for, worked out here from the ball and the cone and held to the
    /// helpers: each the other's inverse, and sensible at the edges.
    #[test]
    fn a_balls_scallop_and_the_stepover_that_leaves_it() {
        let ball = Tool::new("Ø3 Ball", ToolKind::BallEnd, 3.0);
        let bit = tapered_ball();
        // On a ball of radius R: h = R − sqrt(R² − (s/2)²) and s = 2 sqrt(h (2R − h)).
        let r: f64 = 1.5;
        for s in [0.1, 0.3458, 1.0, 2.0, 3.0] {
            let h = r - (r * r - (s / 2.0) * (s / 2.0)).sqrt();
            assert!((ball.scallop_height(s).unwrap() - h).abs() < 1e-12, "{s}");
            assert!((ball.stepover_for_scallop(h).unwrap() - s).abs() < 1e-9, "{s}");
        }
        // 0.01 mm ridges from a Ø3 ball: passes 0.3458 mm apart.
        let s = ball.stepover_for_scallop(0.01).unwrap();
        assert!((s - 2.0 * (0.01f64 * 2.99).sqrt()).abs() < 1e-12);
        assert!((s - 0.345_832).abs() < 1e-6);

        // A tapered ball: on its ball while the passes are close, then on the
        // cone, whose apex is R / sin α below the ball's centre.
        let (r, a) = (0.25, 15f64.to_radians());
        let joint = 2.0 * r * a.cos();
        for s in [0.05, 0.2, joint, 0.6, 1.0, 2.0, 3.175] {
            let half = s / 2.0;
            let want = if half <= r * a.cos() {
                r - (r * r - half * half).sqrt()
            } else {
                r * (1.0 - a.sin()) + (half - r * a.cos()) / a.tan()
            };
            let got = bit.scallop_height(s).unwrap();
            assert!((got - want).abs() < 1e-12, "{s}: {got} and {want}");
            assert_eq!(Some(got), bit.underside_height(half));
        }
        // Each the other's inverse, on both tools, out to their whole width.
        for tool in [&ball, &bit] {
            for k in 0..=60 {
                let s = tool.diameter * k as f64 / 60.0;
                let h = tool.scallop_height(s).unwrap();
                assert!((tool.stepover_for_scallop(h).unwrap() - s).abs() < 1e-9, "{} {s}", tool.name);
            }
            let top = tool.scallop_height(tool.diameter).unwrap();
            for k in 0..=60 {
                let h = top * k as f64 / 60.0;
                let s = tool.stepover_for_scallop(h).unwrap();
                assert!((tool.scallop_height(s).unwrap() - h).abs() < 1e-9, "{} {h}", tool.name);
            }
            // The edges: nothing between passes that meet at the tip; no
            // ridge to speak of for passes that do not meet, or a stepover
            // that is no number; and no stepover wider than the tool, however
            // high the ridges may be.
            assert_eq!(tool.scallop_height(0.0), Some(0.0));
            assert_eq!(tool.stepover_for_scallop(0.0), Some(0.0));
            assert_eq!(tool.scallop_height(tool.diameter * 1.001), None);
            assert_eq!(tool.scallop_height(-0.1), None);
            assert_eq!(tool.scallop_height(f64::NAN), None);
            assert_eq!(tool.stepover_for_scallop(-0.01), None);
            assert_eq!(tool.stepover_for_scallop(f64::NAN), None);
            assert_eq!(tool.stepover_for_scallop(f64::INFINITY), None);
            assert_eq!(tool.stepover_for_scallop(top * 2.0), Some(tool.diameter));
        }
        // A ball's passes its whole width apart leave ridges as high as its radius.
        assert!((ball.scallop_height(3.0).unwrap() - 1.5).abs() < 1e-12);

        // Other kinds leave no scallop the model knows of; nor does a tapered
        // ball whose tip is not given.
        for tool in [fixtures::end_mill(), fixtures::v_bit()] {
            assert_eq!((tool.scallop_height(1.0), tool.stepover_for_scallop(0.01)), (None, None));
        }
        let mut bare = tapered_ball();
        bare.tip_diameter = None;
        assert_eq!((bare.scallop_height(0.1), bare.stepover_for_scallop(0.01)), (None, None));
    }

    /// A run's minutes are above 0 and at most a week's; its files are named;
    /// only a run may go without a note.
    #[test]
    fn a_runs_entry_is_checked() {
        let mut library = full_library_v3();
        library.validate().unwrap();
        fn entry(library: &mut ToolLibrary) -> &mut CutResult {
            &mut library.tools[0].cutting[1].log[3]
        }
        for (minutes, ok) in [(0.0, false), (-1.0, false), (f64::NAN, false), (0.1, true), (10_000.0, true), (10_000.1, false)] {
            entry(&mut library).minutes = Some(minutes);
            assert_eq!(library.tools[0].validate().is_ok(), ok, "{minutes}");
        }
        entry(&mut library).minutes = Some(1.0);
        entry(&mut library).run.as_mut().unwrap().files = vec![];
        assert_eq!(library.tools[0].validate().unwrap_err(), "a logged run needs the names of its files");
        entry(&mut library).run.as_mut().unwrap().files = vec![" ".into()];
        assert!(library.tools[0].validate().is_err());
        entry(&mut library).run = None;
        entry(&mut library).text = " ".into();
        assert_eq!(library.tools[0].validate().unwrap_err(), "a log entry needs a text");
        entry(&mut library).text = "Fine.".into();
        library.tools[0].validate().unwrap();
    }

    /// A version 1 file from after materials, profiles, logs and the rest
    /// were added.
    #[test]
    fn full_version_1_fixture_loads() {
        let text = include_str!("../tests/fixtures/tool-library-v1-full.json");
        assert_eq!(library_from_file_json(text).unwrap(), full_library());
    }

    /// Writes the current version's full fixture from the sample. Run by
    /// hand, once per format version, never to "fix" a failing fixture test:
    /// `cargo test -p inlay-core write_full_tool_fixture -- --ignored`
    #[test]
    #[ignore]
    fn write_full_tool_fixture() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        std::fs::write(
            format!("{dir}/tool-library-v{TOOL_LIBRARY_FORMAT_VERSION}-full.json"),
            library_to_file_json(&full_library_v4()),
        )
        .unwrap();
    }
}
