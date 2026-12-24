//! The moves of a file on the 4th axis in the machine's own coordinates: the
//! tool up, then straight back behind the module, before each change of tool
//! and before the `G28` at the end; and the way out again after a change.
//!
//! How the reader carries them: none is a [`super::Segment`]. A segment is in
//! the frame of the bar, and where the machine's Y or the top of its Z lies
//! there no file says. What is known of them is all that is asked: the lift
//! is straight up from where the last segment ended, and each move between
//! there and the back is of Y alone at the top of Z, at an X the file has
//! said ([`AtTop`]). The rest is made behind the module, where nothing of it
//! stands.
//!
//! The order is the reader's to hold ([`Stands`]): from its cuts the file
//! goes up, back, and only there changes the tool or ends; after a change it
//! goes along the back in X alone, straight out in Y alone, and down. So no
//! move at the top goes across in a slant, whatever X the change left the
//! tool at, which for the first tool of a file is not known.

use crate::axis::MachineAxis;

/// Where a file lifts the tool to, a Z of the machine: where the firmware
/// itself lifts to before a move of its own. Under the top of Z by as much.
pub const LIFT_Z: f64 = -3.0;

/// A line in the machine's coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MachineLine {
    /// The tool up, X and Y as they were.
    Up,
    /// Straight back, to a Y of the machine.
    Back(f64),
}

/// The lines that lift the tool and take it to the machine's Y `back`.
pub(crate) fn machine_lines(back: f64) -> [String; 2] {
    let y = (back * 1000.0).round() / 1000.0 + 0.0;
    [format!("G53 G0 Z{LIFT_Z:.3}"), format!("G53 G0 Y{y:.3}")]
}

/// The line as one in the machine's coordinates, where it is as the post
/// writes one: `G53 G0` and Z alone, to [`LIFT_Z`], or Y alone, to a place
/// of three decimals the module's back may be at. None for every other.
pub(crate) fn machine_line(line: &str) -> Option<MachineLine> {
    let number = line.strip_prefix("G53 G0 Y").filter(|n| super::is_plain_number(n));
    let y = number.and_then(|n| n.parse::<f64>().ok()).filter(|y| MachineAxis::is_back(*y));
    let [up, back] = machine_lines(y.unwrap_or(0.0));
    if line == up {
        return Some(MachineLine::Up);
    }
    y.filter(|_| line == back).map(MachineLine::Back)
}

/// Where a file on the axis has the tool, as far as its order goes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum Stands {
    /// Among its own moves, or before the first tool.
    #[default]
    Out,
    /// Lifted by a line of the machine's coordinates.
    Up,
    /// At the back since: the tool may be changed, or the file end.
    Back,
    /// At the back, a tool just put in, at the top of Z.
    Changed,
    /// At the back still, at the X the file has said since.
    Along,
    /// Straight out from there, at the top of Z yet.
    Over,
}

/// A move of Y alone at the top of Z, between the bar and the back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtTop {
    /// The X it is made at, all of the way, in the frame the file is read in.
    pub x: f64,
    /// The tool in the spindle.
    pub tool: u32,
    /// Line of the file, starting at 1.
    pub line: u32,
}
