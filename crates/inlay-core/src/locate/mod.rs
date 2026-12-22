//! Finding the origin again after a turn of the material: locating holes,
//! and the files after a turn measured from one of them.
//!
//! The app makes what the origin is found on and says where it is; the
//! operator finds it. No probing is written into a file.
//!
//! - **Locating holes** are a step ([`Locate`]): a hole at the centre of each
//!   of its shapes, `diameter` wide. They are cut by the builders there are
//!   ([`build`]): the step is built as a drilling where its tool is a drill
//!   as wide as the holes, and as a pocket on circles of the holes' size
//!   where it is a flat end mill.
//! - **With the probe**: locator holes, right through or blind. A turn may
//!   measure the files of the stock after it, up to the next turn, from the
//!   centre of one in X and Y ([`TurnOrigin`]); Z0 stays as the stock's
//!   origin says. Their header names the hole and where a second one lies,
//!   to set the angle by ([`side_origin`]). The turn says, from the stock,
//!   where the hole is not there to be found ([`at_turn`]).
//! - **With pins**: pin holes, always right through, each beside its mirror
//!   about the line of the next turn below the step, so that the material
//!   turned over lies on the same pins. The same holes for the board under
//!   the material are the step's second file, cut before the material is
//!   laid on, with the same X0 Y0 and Z0 on the board's top.
//! - **How the origin is found again**, side by side, and what an error in
//!   the stock's size then does: [`found_again`].

mod build;
mod check;
mod found;
pub(crate) use build::build;
pub use check::{at_turn, WALL};
pub use found::{found_again, FoundAgain, FoundBy, LocatorPlace, Share, SizeError, NOT_SAID_REFUSED, NOT_WORKED_OUT};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::geom::{Point, Region};
use crate::project::{OriginZ, Project, Task};
use crate::turn::{lies, stretch_start, stretches, Axis};

/// How wide locator holes for the probe are where the file does not say.
pub const PROBE_DIAMETER: f64 = 6.0;
/// How wide pin holes are where the file does not say: for pins of 4 mm.
pub const PIN_DIAMETER: f64 = 4.1;
/// How deep the pins' holes go into the board under the material, at their
/// full width, where the file does not say.
pub const BOARD_DEPTH: f64 = 6.0;

/// What locating holes are found again with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum With {
    /// The machine's probe, in a locator hole.
    Probe,
    /// Dowel pins, through the material into a board under it.
    Pins,
}

/// A step that cuts locating holes: one at the centre of each of its shapes,
/// `diameter` wide, whatever the shape's own size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "LocateInFile")]
pub struct Locate {
    pub with: With,
    /// How wide the holes are, mm.
    pub diameter: f64,
    /// How deep the holes go at their full width, mm. None right through,
    /// which pin holes always are.
    pub depth: Option<f64>,
    /// Pin holes: how deep the same holes go into the board under the
    /// material, at their full width, mm. Written for both, used for pins.
    pub board_depth: f64,
    /// A drill as wide as the holes, or a flat end mill narrower.
    pub tool_id: Option<String>,
}

impl Locate {
    /// Locating holes found again `with`, at their usual size, right through.
    pub fn new(with: With) -> Locate {
        Locate {
            with,
            diameter: match with {
                With::Probe => PROBE_DIAMETER,
                With::Pins => PIN_DIAMETER,
            },
            depth: None,
            board_depth: BOARD_DEPTH,
            tool_id: None,
        }
    }
}

/// Locating holes as a file or the page may give them, before what is not
/// built is refused in words.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocateInFile {
    #[serde(default)]
    with: Option<Value>,
    #[serde(default)]
    diameter: Option<Value>,
    #[serde(default)]
    depth: Option<Value>,
    #[serde(default)]
    board_depth: Option<Value>,
    #[serde(default)]
    tool_id: Option<Value>,
}

/// A length greater than 0, as `what` is written; None where none is.
fn length(value: Option<&Value>, what: &str) -> Result<Option<f64>, String> {
    match value.map(Value::as_f64) {
        None => Ok(None),
        Some(Some(v)) if v.is_finite() && v > 0.0 => Ok(Some(v)),
        Some(Some(_)) => Err(format!("{what} must be greater than 0")),
        Some(None) => Err(format!("{what} is a number of mm")),
    }
}

impl TryFrom<LocateInFile> for Locate {
    type Error = String;

    fn try_from(file: LocateInFile) -> Result<Self, String> {
        let with = match file.with.as_ref().map(Value::as_str) {
            Some(Some("probe")) => With::Probe,
            Some(Some("pins")) => With::Pins,
            Some(Some(other)) => {
                return Err(format!("locating holes are found again with \"probe\" or \"pins\", not \"{other}\""))
            }
            Some(None) => return Err("locating holes say what finds them again as text: \"probe\" or \"pins\"".into()),
            None => return Err("locating holes say what finds them again: \"with\" is \"probe\" or \"pins\"".into()),
        };
        let mut locate = Locate::new(with);
        if let Some(diameter) = length(file.diameter.as_ref(), "the diameter of locating holes")? {
            locate.diameter = diameter;
        }
        if with == With::Pins && file.depth.is_some() {
            return Err("pin holes go right through the stock: they take no depth".into());
        }
        locate.depth = length(file.depth.as_ref(), "the depth of locating holes")?;
        if let Some(depth) = length(file.board_depth.as_ref(), "how deep the pins' holes go into the board")? {
            locate.board_depth = depth;
        }
        locate.tool_id = match file.tool_id {
            None => None,
            Some(Value::String(id)) => Some(id),
            Some(_) => return Err("the tool of locating holes is named by its id, as text".into()),
        };
        Ok(locate)
    }
}

/// Where the files of the stock after a turn are measured from in X and Y:
/// the centre of the locator hole cut for shape `hole`, and a second hole,
/// where there is one, to set the angle by. Shapes are named by their ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct TurnOrigin {
    pub hole: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second: Option<u32>,
}

impl TurnOrigin {
    /// A turn's origin as the file writes it, refused in words where it is
    /// of another form. None where the file has none.
    pub(crate) fn read(value: Option<&Value>) -> Result<Option<TurnOrigin>, String> {
        let shape = |v: &Value| {
            v.as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .ok_or_else(|| "a locator hole is named by the id of its shape, a whole number".to_string())
        };
        let map = match value {
            None | Some(Value::Null) => return Ok(None),
            Some(Value::Object(map)) => map,
            Some(_) => {
                return Err(
                    "a turn's origin is a locator hole, written as { \"hole\": the id of its shape }: no other origin is built yet"
                        .into(),
                )
            }
        };
        if let Some(other) = map.keys().find(|k| !matches!(k.as_str(), "hole" | "second")) {
            return Err(format!("a turn's origin holds \"hole\" and \"second\" only, not \"{other}\""));
        }
        let hole = match map.get("hole") {
            None | Some(Value::Null) => {
                return Err("a turn's origin is a locator hole: it names the hole's shape, as { \"hole\": 3 }".into())
            }
            Some(v) => shape(v)?,
        };
        let second = match map.get("second") {
            None | Some(Value::Null) => None,
            Some(v) => Some(shape(v)?),
        };
        Ok(Some(TurnOrigin { hole, second }))
    }
}

/// Two holes closer than this, mm, are one: as a drilling takes two shapes
/// with one centre. A centre this near the line of a turn is cut once.
pub(crate) const SAME: f64 = 0.005;

/// The centre of area of a shape's outer outline, where a drilling drills
/// it; the middle of the rectangle round it for an outline without area.
pub(crate) fn centre(region: &Region) -> Point {
    let ring = &region.outer;
    let (mut area, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let cross = a[0] * b[1] - b[0] * a[1];
        area += cross;
        cx += (a[0] + b[0]) * cross;
        cy += (a[1] + b[1]) * cross;
    }
    if area.abs() > 1e-12 {
        return [cx / (3.0 * area), cy / (3.0 * area)];
    }
    let xs = ring.iter().map(|p| p[0]);
    let ys = ring.iter().map(|p| p[1]);
    let (x0, x1) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (y0, y1) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
}

/// The turn that counts at `index`, if there is one.
fn turn_at(project: &Project, index: usize) -> Option<crate::turn::Turn> {
    let step = project.steps.get(index)?;
    match step.task {
        Task::Turn(turn) if !project.is_suppressed(step) && crate::axis::takes(project, turn) => Some(turn),
        _ => None,
    }
}

/// The next turn that counts below step `index`, its place, and the axis
/// of its line where it is one turn over about X or Y: what pin holes are
/// mirrored about. None for the axis of any other turn.
pub(crate) fn next_turn(project: &Project, index: usize) -> Option<(usize, Option<Axis>)> {
    (index + 1..project.steps.len()).find_map(|at| turn_at(project, at).map(|turn| (at, turn.over_about())))
}

/// A locator hole as the files after a turn find it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    /// Its shape.
    pub shape: u32,
    /// Its centre as the material lies once the turn is done: X and Y from
    /// the stock's left and front edges, mm.
    pub at: Point,
    /// How wide the locating holes that cut it are, mm.
    pub diameter: f64,
}

/// The locator holes the files after a turn are measured from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Located {
    pub hole: Hole,
    pub second: Option<Hole>,
}

/// Of the turn at `turn`, where its origin is a locator hole: the holes as
/// the material lies once it is done, or why the files after it cannot be
/// measured from them. None for a turn without such an origin, a turn that
/// does not count, and any other step.
pub fn located(project: &Project, turn: usize) -> Option<Result<Located, Vec<String>>> {
    let origin = turn_at(project, turn)?.origin?;
    let find = |shape: u32, label: &str| -> Result<Hole, String> {
        let design = project.design.as_ref();
        let open = design.is_some_and(|d| d.regions.iter().any(|r| r.id == shape && r.open));
        let region = design
            .map(|d| d.placed_regions(&[shape]))
            .and_then(|found| found.into_iter().next())
            .ok_or_else(|| match open {
                true => format!(
                    "The {label} the files after the turn are measured from, shape {shape}, is an open line: a hole is cut at the centre of a closed shape. Choose a closed shape."
                ),
                false => format!(
                    "The {label} the files after the turn are measured from, shape {shape}, is no longer in the drawing."
                ),
            })?;
        let cut = project.steps[..turn].iter().rev().find_map(|s| match &s.task {
            Task::Locate(l) if l.with == With::Probe && !project.is_suppressed(s) && s.region_ids.contains(&shape) => {
                Some(l.diameter)
            }
            _ => None,
        });
        let diameter = cut.ok_or_else(|| {
            format!("No locating holes for the probe above the turn are cut for shape {shape}, the {label} the files after it are measured from.")
        })?;
        let (w, h) = design.map_or((0.0, 0.0), |d| d.placed_size());
        Ok(Hole { shape, at: lies(project)[turn].plan_point(centre(&region), w, h), diameter })
    };
    let mut refused = Vec::new();
    let hole = find(origin.hole, "locator hole").map_err(|e| refused.push(e)).ok();
    let second = match origin.second {
        Some(second) if second == origin.hole => {
            refused.push("The second locator hole is the shape of the first: choose another shape, or none.".to_string());
            None
        }
        Some(second) => find(second, "second locator hole").map_err(|e| refused.push(e)).ok(),
        None => None,
    };
    Some(match hole {
        Some(hole) if refused.is_empty() => Ok(Located { hole, second }),
        _ => Err(refused),
    })
}

/// Of step `index`, cut after a turn whose origin is a locator hole, the
/// holes; or why its file cannot be measured from them. None before the
/// first turn and after a turn without such an origin.
fn located_at(project: &Project, index: usize) -> Option<Result<Located, Vec<String>>> {
    if stretches(project).get(index).is_none_or(|stretch| *stretch == 0) {
        return None;
    }
    located(project, stretch_start(project, index))
}

/// Why the file of step `index` cannot be measured from the locator hole
/// the turn above it names. Empty where it can, or names none.
pub fn origin_refusals(project: &Project, index: usize) -> Vec<String> {
    match located_at(project, index) {
        Some(Err(refused)) => refused,
        _ => Vec::new(),
    }
}

/// Where a file's X0 Y0 is, where it is not the point of the stock its
/// origin names, and what its header and the list of what to do before it
/// say of it.
#[derive(Debug, Clone, PartialEq)]
pub struct SideOrigin {
    /// X0 Y0 in the frame of the board the file is cut on, mm. None for the
    /// point the stock's origin names.
    pub(crate) at: Option<Point>,
    /// The origin's own line of the header: `Z0 = ..., X0 Y0 = ...`.
    pub(crate) line: String,
    /// The lines of the header that say where X0 Y0 and Z0 are taken.
    pub(crate) lines: Vec<String>,
    pub(crate) before: Vec<String>,
}

/// A length as it is said: to a thousandth, without zeros that say nothing.
pub(crate) fn said(value: f64) -> String {
    let text = format!("{:.3}", value + 0.0);
    let text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    if text == "-0" {
        "0".into()
    } else {
        text
    }
}

/// What the top of the stock or the bed is called in the origin's line.
fn z_words(project: &Project) -> &'static str {
    match project.base.origin.z {
        OriginZ::Top => "top of the stock",
        OriginZ::Bed => "bed under the stock",
    }
}

/// Of the file of step `index`, after a turn whose origin is a locator
/// hole: X0 Y0 on its centre, and what is said of it. None where the turn
/// above names none, or the hole cannot be found ([`origin_refusals`]).
pub fn side_origin(project: &Project, index: usize) -> Option<SideOrigin> {
    let Located { hole, second } = located_at(project, index)?.ok()?;
    let (x, y, d) = (said(hole.at[0]), said(hole.at[1]), said(hole.diameter));
    let mut lines = vec![
        format!("X0 Y0 on the centre of the locator hole, {d} mm wide"),
        format!("The hole is {x} mm from the left edge and {y} mm from the front edge of the stock as it lies now"),
        "Z0 is taken on the stock as it lies now".to_string(),
    ];
    let mut before = format!(
        "Set X0 Y0 on the centre of the locator hole, {d} mm wide, {x} mm from the left edge and {y} mm from the front edge of the stock as it lies now."
    );
    match second {
        Some(second) => {
            let (dx, dy) = (said(second.at[0] - hole.at[0]), said(second.at[1] - hole.at[1]));
            lines.push(format!("Set the angle by the second locator hole, at X {dx} Y {dy} from the first"));
            before.push_str(&format!(" Set the angle by the second hole, {dx} mm in X and {dy} mm in Y from it."));
        }
        None => {
            lines.push("There is no second locator hole: set the angle against an edge of the stock".to_string());
            before.push_str(" Set the angle against an edge of the stock: there is no second hole.");
        }
    }
    Some(SideOrigin {
        at: Some(hole.at),
        line: format!("Z0 = {}, X0 Y0 = centre of the locator hole", z_words(project)),
        lines,
        before: vec![before],
    })
}

/// The pin holes the stock lies on at step `index`, cut after a turn: a
/// step with pins that counts, in the stretch just before the turn, whose
/// holes are mirrored about its line. Its place in the list.
pub(crate) fn pins_under(project: &Project, index: usize) -> Option<usize> {
    if stretches(project).get(index).is_none_or(|stretch| *stretch == 0) {
        return None;
    }
    let turn = stretch_start(project, index);
    let from = (0..turn).rev().find(|&at| turn_at(project, at).is_some()).map_or(0, |at| at + 1);
    (from..turn).find(|&at| {
        let step = &project.steps[at];
        matches!(&step.task, Task::Locate(l) if l.with == With::Pins) && !project.is_suppressed(step)
    })
}

/// The line of the header of a file after a turn that says the stock lies
/// on pins, where it does.
pub fn on_pins(project: &Project, index: usize) -> Option<String> {
    pins_under(project, index).map(|at| format!("The stock lies on the pins of {}", project.steps[at].name))
}

/// What the file of step `index` hangs on here, for keeping what it came to:
/// where it is measured from after a turn, the pins the stock lies on, and
/// of pin holes the turn they are mirrored about. Empty where none of these
/// is.
pub fn key(project: &Project, index: usize) -> String {
    let mut key = String::new();
    if let Some(Task::Locate(l)) = project.steps.get(index).map(|s| &s.task) {
        if l.with == With::Pins {
            key.push_str(&format!("|mirrored {:?}", next_turn(project, index).and_then(|(_, about)| about)));
        }
    }
    if let Some(found) = located_at(project, index) {
        key.push_str(&format!("|located {found:?}"));
    }
    if let Some(at) = pins_under(project, index) {
        key.push_str(&format!("|on pins {}", project.steps[at].name));
    }
    key
}

#[cfg(test)]
pub(crate) mod tests;
