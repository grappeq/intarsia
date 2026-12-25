//! One straight move over a bar that stands or turns.

use crate::gcode::Segment;
use crate::toolpath::P3;

/// A straight move of the tool's tip while the bar turns evenly from one
/// angle to another, or stands. X counts along the bar from its low end, Y
/// and Z from the axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub from: P3,
    pub to: P3,
    /// The angle the bar is turned to at the start and at the end, degrees as
    /// [`crate::axis::Angle`] counts them, but wound on past one turn: the
    /// machine's sign is not in it.
    pub turned: [f64; 2],
}

impl Stroke {
    /// Of a move of a file whose X counts along the bar from its low end and
    /// whose Y and Z count from the axis. `stands` is the A the file stands at
    /// before a move that has none of its own, and `a_sign` the machine's sign
    /// of A ([`crate::axis::Module::a_sign`]).
    pub fn of(segment: &Segment, stands: f64, a_sign: i8) -> Stroke {
        let turned = segment.turns.unwrap_or([stands; 2]).map(|a| a * f64::from(a_sign));
        Stroke { from: segment.from, to: segment.to, turned }
    }

    /// Where the tip is, and how the bar is turned, `t` of the way along.
    pub(super) fn at(&self, t: f64) -> (P3, f64) {
        let part = |a: f64, b: f64| if t >= 1.0 { b } else { a + (b - a) * t };
        ([0, 1, 2].map(|k| part(self.from[k], self.to[k])), part(self.turned[0], self.turned[1]))
    }

    /// Whether neither the tool nor the bar moves.
    pub(super) fn stands(&self) -> bool {
        self.from == self.to && self.turned[0] == self.turned[1]
    }

    /// The furthest any point of the tool may go against a bar that reaches
    /// `sweeps` from the axis, mm: the tool's own way, and the bar's at the
    /// circle it sweeps.
    pub(super) fn reaches(&self, sweeps: f64) -> f64 {
        let [x, y, z] = [0, 1, 2].map(|k| self.to[k] - self.from[k]);
        (x * x + y * y + z * z).sqrt() + (self.turned[1] - self.turned[0]).abs().to_radians() * sweeps
    }
}
