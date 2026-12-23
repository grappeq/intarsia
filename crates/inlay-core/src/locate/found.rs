//! How the origin is found again for each side, and what an error in the
//! stock's size then does to the side, for the side's heading.

use serde::Serialize;

use super::{located, pins_under, said};
use crate::project::{OriginX, OriginY, Project};
use crate::turn::{lyings, stretch_start, stretches};

/// What the origin of a side is found again by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FoundBy {
    /// The stock's own point, against the L-bracket: the stock's origin.
    Corner,
    /// The centre of a locator hole, with the probe.
    Locator,
    /// Pins in the board under the stock, through holes mirrored about the
    /// line of the turn.
    Pins,
    /// Nothing: the turn above names a locator hole the files of the side
    /// cannot be measured from, and they are refused; or the step is a
    /// glue-up, a sawing off or an inlay's step, refused as the material
    /// lies (an edge up, or after a cut standing on an edge), so that it has
    /// no file to find an origin for.
    Nothing,
}

/// What is said of a glue-up, a sawing off or an inlay's step refused as the
/// material lies: it has no file, so no origin.
pub const NOT_SAID_REFUSED: &str = "The origin is not said: this step is refused as the material lies";

/// What is said of the corner after a quarter turn, onto an edge or spun a
/// quarter on the bed, where what an error in the stock's size does is not
/// worked out.
pub const NOT_WORKED_OUT: &str = "Found on the stock's corner: what an error in its size does is not worked out for this lie";

/// How much of an error in the stock's size moves a side, along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Share {
    All,
    Half,
    None,
}

impl Share {
    fn words(self) -> &'static str {
        match self {
            Share::All => "all of it",
            Share::Half => "half of it",
            Share::None => "none of it",
        }
    }
}

/// How much of an error in the stock's width (`x`) and in its depth (`y`)
/// moves a side, against how the material first lay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SizeError {
    pub x: Share,
    pub y: Share,
}

/// The locator hole a side is found on, as numbers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocatorPlace {
    /// Its shape.
    pub hole: u32,
    /// Its centre as the material lies on the side: X and Y from the
    /// stock's left and front edges, mm.
    pub at: [f64; 2],
    /// How wide it is, mm.
    pub diameter: f64,
    /// The second hole's shape, and where its centre lies from the first in
    /// X and Y, mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second_at: Option<[f64; 2]>,
}

/// How the origin of the side of one step is found again.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundAgain {
    pub step_id: String,
    pub by: FoundBy,
    /// None where the origin cannot be found, and on the corner after a
    /// quarter turn, onto an edge or spun a quarter, where it is not worked
    /// out: nothing is said of what an error in the stock's size does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_error: Option<SizeError>,
    /// One short line for the side's heading.
    pub words: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locator: Option<LocatorPlace>,
    /// Where the origin cannot be found, why: the words the files of the
    /// side are refused with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
}

/// What an error in the stock's size does along an axis, with the origin
/// at a point of it (`middle`, or else an edge), where the lie turns the
/// axis end for end (`flipped`): all of it with the origin at an edge, half
/// in the middle, none along the line of the turn.
fn share(flipped: bool, middle: bool) -> Share {
    match (flipped, middle) {
        (false, _) => Share::None,
        (true, true) => Share::Half,
        (true, false) => Share::All,
    }
}

/// For each step of the list, in its order, how the origin of its side is
/// found again: before the first turn on the stock's own point, which
/// nothing moves; after a turn on a locator hole where the turn names one,
/// else on pins where a step with pins stands in the stretch before the
/// turn, else on the stock's own point, against the L-bracket. Where the
/// turn names a locator hole the files cannot be measured from, nothing:
/// the origin cannot be found, and the refusal's words are given; the same
/// for a step refused as the material lies. What an error in the stock's
/// size does on the corner is worked out for the face first up or
/// underneath, spun half round or not, alone.
pub fn found_again(project: &Project) -> Vec<FoundAgain> {
    let stretches = stretches(project);
    let lyings = lyings(project);
    let origin = project.base.origin;
    project
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let none = SizeError { x: Share::None, y: Share::None };
            let found = |by, size_error, words: &str, locator| FoundAgain {
                step_id: step.id.clone(),
                by,
                size_error: Some(size_error),
                words: words.to_string(),
                locator,
                refused: Vec::new(),
            };
            if stretches[index] == 0 {
                return found(FoundBy::Corner, none, "As the material first lay: nothing to find again", None);
            }
            // A glue-up, a sawing off or an inlay's step refused as the
            // material lies has no file: its origin is not said.
            if let Some(refused) = crate::turn::unbuilt::refusal(project, index) {
                return FoundAgain {
                    step_id: step.id.clone(),
                    by: FoundBy::Nothing,
                    size_error: None,
                    words: NOT_SAID_REFUSED.to_string(),
                    locator: None,
                    refused: vec![refused],
                };
            }
            let located = located(project, stretch_start(project, index));
            if let Some(Err(refused)) = located {
                return FoundAgain {
                    step_id: step.id.clone(),
                    by: FoundBy::Nothing,
                    size_error: None,
                    words: "The origin cannot be found: the locator hole it is measured from is refused".to_string(),
                    locator: None,
                    refused,
                };
            }
            if let Some(Ok(located)) = located {
                // To the thousandth, as the files say them.
                let micro = |v: f64| (v * 1000.0).round() / 1000.0 + 0.0;
                let (hole, second) = (located.hole, located.second);
                let place = LocatorPlace {
                    hole: hole.shape,
                    at: [micro(hole.at[0]), micro(hole.at[1])],
                    diameter: hole.diameter,
                    second: second.map(|s| s.shape),
                    second_at: second.map(|s| [micro(s.at[0] - hole.at[0]), micro(s.at[1] - hole.at[1])]),
                };
                let words = format!(
                    "Found on the locator hole, {} mm wide: an error in the stock's size does not move this side",
                    said(located.hole.diameter)
                );
                return found(FoundBy::Locator, none, &words, Some(place));
            }
            // Pin holes refused before a turn that is not a turn over hold
            // nothing.
            if pins_under(project, index).is_some_and(|at| crate::turn::unbuilt::pins(project, at).is_none()) {
                return found(FoundBy::Pins, none, "Found on the pins: an error in the stock's size does not move this side", None);
            }
            // After a turn to a slant, or a quarter turn, onto an edge or spun a quarter, which of
            // the stock's sizes lies along X and Y, and which way, is not
            // worked out here: nothing is said of what an error does.
            let Some((along_x, along_y)) = lyings[index].lie().and_then(|lie| lie.plan_flips()) else {
                return FoundAgain { size_error: None, ..found(FoundBy::Corner, none, NOT_WORKED_OUT, None) };
            };
            let error = SizeError {
                x: share(along_x, origin.x == OriginX::Middle),
                y: share(along_y, origin.y == OriginY::Middle),
            };
            let words = if error == none {
                "Found on the stock's corner: an error in its size does not move this side".to_string()
            } else {
                format!(
                    "Found on the stock's corner: an error in its width moves this side by {}, one in its depth by {}",
                    error.x.words(),
                    error.y.words()
                )
            };
            found(FoundBy::Corner, error, &words, None)
        })
        .collect()
}
