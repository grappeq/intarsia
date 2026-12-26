//! What the simulation says is wrong with a file: each problem, what kind
//! it is, and, for a rapid move through material, where.
//!
//! The numbers of a place are in the frame of the board the file is cut on:
//! the stock, or for a plug or insert file the blank of that part.
//!
//! - x and y are mm from the board's lower-left corner, as the height map
//!   has them.
//! - z is mm from the board's uncut top face: 0 there, negative below it,
//!   positive where material stands above it, as an inlay glued in and not
//!   yet levelled does. So `-bit` is how far below the top face the bit came.
//!
//! A file with its work origin moved is read back shifted by it
//! ([`crate::gcode::interpret_at`]): the moves simulated, and so `from` and
//! `to` here, are in the board's frame, not the numbers written in the file.

use crate::toolpath::P3;

/// What a problem is about: one for each problem the simulation and the
/// holder's check ([`crate::stick_out::settle`]) give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    /// A rapid move goes through material.
    Rapid,
    /// A cut goes below the bottom of the stock.
    Bottom,
    /// Material stands above where the tool's cutting edges end.
    Flutes,
    /// The shank, wider than the tool cuts, meets material.
    Shank,
    /// The file uses a tool it does not define.
    NoTool,
    /// No seating of a bit in the holder works for the file.
    StickOut,
    /// Material stands above the face that a turn puts down: the stock
    /// would not lie flat. Said on the turn, which has no file: line 0.
    NotFlat,
    /// A cut from one side reaches a piece glued in from another, which is
    /// not worked out.
    GluedIn,
    /// A locator hole the files after a turn are measured from is not
    /// there to be found as the turn's side comes up, or has too little
    /// wall. Said on the turn: line 0.
    Locator,
    /// A cut made while the 4th axis turns was given to a flat stock, which
    /// cannot hold what it takes off: a fault of the app's own.
    Turning,
    /// A cut made while the 4th axis turns the bar, or in the same step, goes
    /// down to the axis or past it with the tool over it: the bar is cut
    /// through. Or a step of such a list left the bar cut through at a place, with
    /// material on both sides of it along the bar.
    ToAxis,
    /// A neck that a step was to leave between a part and the rest of a bar that
    /// turns stands thinner than it was asked for.
    ThinNeck,
}

impl ProblemKind {
    /// Its name as the page reads it: short, lowercase, and never changed.
    pub fn name(self) -> &'static str {
        match self {
            ProblemKind::Rapid => "rapid",
            ProblemKind::Bottom => "bottom",
            ProblemKind::Flutes => "flutes",
            ProblemKind::Shank => "shank",
            ProblemKind::NoTool => "no-tool",
            ProblemKind::StickOut => "stick-out",
            ProblemKind::NotFlat => "not-flat",
            ProblemKind::GluedIn => "glued-in",
            ProblemKind::Locator => "locator",
            ProblemKind::Turning => "turning",
            ProblemKind::ToAxis => "to-axis",
            ProblemKind::ThinNeck => "thin-neck",
        }
    }
}

/// What is said of a cut made while the 4th axis turns, given to a flat stock.
pub const TURNS_ON_FLAT: &str = "Internal error: a cut made while the 4th axis turns was given to a flat stock. Nothing is taken off for it, and it is not checked.";

/// What is said of a rapid move through material.
pub const RAPID: &str = "a rapid move goes through the stock";

/// The cell where a rapid move went deepest into material: of the cells the
/// move judged went through, the one where material stood furthest above
/// the bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deepest {
    /// The middle of the cell, mm from the board's lower-left corner.
    pub x: f64,
    pub y: f64,
    /// How high the material stood there before the move, mm from the
    /// board's top face.
    pub stood: f64,
    /// How low the bit came there on the move, mm from the board's top face:
    /// the underside, over the cell's middle, of the bit as the move is
    /// judged with it, [`super::RAPID_SLACK`] narrower all round where it is
    /// wide enough for that. Always below `stood`.
    pub bit: f64,
}

/// Where a rapid move went through material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RapidAt {
    /// The tool tip at the move's start and end, mm, in the board's frame.
    pub from: P3,
    pub to: P3,
    /// The file's number of the tool (its T), not the tool list's id.
    pub tool: u32,
    pub deepest: Deepest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimProblem {
    /// Line of the G-code file, starting at 1.
    pub line: u32,
    pub message: String,
    pub kind: ProblemKind,
    /// Where, for a rapid move through material; `None` for every other
    /// kind. Only one problem is kept for a line and message, so for a line
    /// read as several moves it is the first of them that went through.
    pub at: Option<RapidAt>,
}

impl SimProblem {
    /// A problem of `kind` with no place.
    pub fn new(kind: ProblemKind, line: u32, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
            kind,
            at: None,
        }
    }

    /// A rapid move through material, at `at`.
    pub fn rapid(line: u32, at: RapidAt) -> Self {
        Self {
            at: Some(at),
            ..Self::new(ProblemKind::Rapid, line, RAPID)
        }
    }
}

#[cfg(test)]
mod tests;
