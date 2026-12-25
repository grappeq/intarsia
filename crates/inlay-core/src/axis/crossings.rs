//! The moves a file makes in Y alone over the bar, to the back behind the
//! module and out from it, as they are held against what holds the bar.
//!
//! The reader gives each apart from the segments ([`Crossing`]): what is known
//! of it is its X and its Z, the height of travel, and it goes over every Y
//! from where the file has the tool to the back. So it is asked where it is the
//! worst, over the axis, as a move that stays there, and it is held to all that
//! every other move of a file is: the walls and the places
//! ([`Places::too_near`]), and through how far the bit sticks out the collet and
//! the housing over them ([`crate::stick_out::OnAxis::keep_off`]). How high the
//! machine's own Z goes is not known: a bit that sticks out too far to be lifted
//! to that height is the machine's own limit to stop.

use super::Places;
use crate::gcode::{Crossing, Segment};

impl Places {
    /// `crossings`, read in the frame of these places, as moves over the axis.
    pub(crate) fn crossed<'a>(&self, crossings: impl IntoIterator<Item = &'a Crossing>) -> Vec<Segment> {
        let over_the_axis = |c: &Crossing| {
            let at = [c.x, self.chuck.middle[0], c.z];
            Segment { from: at, to: at, rapid: true, feed: 0.0, tool: c.tool, rpm: 0, line: c.line, turns: None }
        };
        crossings.into_iter().map(over_the_axis).collect()
    }
}
