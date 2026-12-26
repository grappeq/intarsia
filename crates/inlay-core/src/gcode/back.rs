//! The moves of a file on the 4th axis in the machine's own coordinates:
//! straight back behind the module and up there, before each change of tool
//! and before the `G28` at the end; and the way out again after a change.
//!
//! The tool crosses over the bar at one height alone, the height of travel,
//! which is a Z of the file: the machine reckons it from the tool it has
//! measured. The order is the reader's to hold ([`Stands`]). From its cuts the
//! file goes to that height, back at it, and is lifted only behind the module,
//! and there alone the tool is changed or the file ends. After a change it goes
//! along the back in X alone, to the height of travel in Z alone, still behind
//! the module, and straight out in Y alone. So no move goes across in a slant,
//! whatever X the change left the tool at, and a bit that is too long to be
//! lifted so high meets the machine's limit before it comes out.
//!
//! Before the first tool of a file, and with one that was put in and has moved
//! nowhere, the tool is lifted first and then taken back. What is in the
//! spindle then, and how high it stands, no file says, so there is no height
//! of the file to go back at; nor does the file take anything over the bar.
//!
//! How the reader carries a move over the bar: as a [`Crossing`], which is no
//! [`super::Segment`]. A segment is from one place to another in the frame of
//! the bar, and where the machine's Y lies there no file says. What is known of
//! a crossing is its X and its Z, and it is to be asked at every Y. The moves
//! made behind the module are not given: nothing of the bar stands there.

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

/// The line that lifts the tool, and the one that takes it to the machine's Y
/// `back`: in which order they stand is said above.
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
    /// Straight back from the bar at the height of travel, to be lifted there.
    Back,
    /// Lifted with nothing to cross the bar with, before the first tool or with
    /// one that has moved nowhere, to be taken back.
    Lifted,
    /// At the back and lifted: the tool may be changed, or the file end.
    Behind,
    /// At the back, a tool just put in, at the top of Z.
    Changed,
    /// At the back still, at the X the file has said since.
    Along,
    /// At the back there, down at the height of travel.
    Down,
}

/// A move of Y alone at the height of travel, between the bar and the back:
/// over every Y from where the file has the tool to the back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// The X and the Z it is made at, all of the way, in the frame the file
    /// is read in.
    pub x: f64,
    pub z: f64,
    /// The tool in the spindle.
    pub tool: u32,
    /// Line of the file, starting at 1.
    pub line: u32,
}
