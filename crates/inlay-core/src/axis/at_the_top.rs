//! The moves a file makes in Y alone at the top of Z, to the back behind the
//! module and out from it, against what holds the bar.
//!
//! They are no segments ([`crate::gcode::AtTop`]): what is known of each is
//! the X it is made at and that Z is as high as the file lifts it. That is
//! all that is to be asked. The tool and its collet are to be off each wall
//! there as they are on every other move ([`super::wall`]). The spindle's
//! housing may be over a chuck or a tailstock, and is then to pass over it by
//! what is kept: how high it is at the top of Z does not hang on how far the
//! bit sticks out. Over a chuck whose jaws are typed it is asked step by step
//! of its side that faces them ([`super::HousingOver`]); otherwise it is taken
//! as round and as wide as its wider side
//! ([`crate::stick_out::round_on_axis`]). The bar itself bounds the bit
//! ([`crate::stick_out::OnAxis::change`]).
//!
//! The X of each is where a segment of the same file ended or the next one
//! begins, so a file its other checks let through is let through here too but
//! where Z is lifted to less than the file travels at.

use super::{said_kept, Places, JAWS, SECOND_JAWS};
use crate::gcode::{AtTop, Segment, LIFT_Z};
use crate::sim::{kept, over_a_bit};
use crate::toolpath::ProgramTool;

impl Places {
    /// What is wrong with the moves `at_top` made with `tools`, in words.
    /// Empty where all of them are beside what holds the bar, or over it by
    /// what is kept where that is the housing.
    pub(crate) fn too_near_at_top<'a>(&self, at_top: impl IntoIterator<Item = &'a AtTop>, tools: &[ProgramTool]) -> Vec<String> {
        let moves: Vec<Segment> = at_top
            .into_iter()
            // A wall asks nothing but where along the bar a move is.
            .map(|at| Segment { from: [at.x, 0.0, 0.0], to: [at.x, 0.0, 0.0], rapid: true, feed: 0.0, tool: at.tool, rpm: 0, line: at.line, turns: None })
            .collect();
        let passed = self.walls.iter().flatten().filter_map(|wall| wall.passed(&moves, tools, self.holder, self.keep));
        passed.chain(self.housing_at_top(&moves, tools)).collect()
    }

    /// The first of `moves` whose housing passes too near what holds the bar.
    fn housing_at_top(&self, moves: &[Segment], tools: &[ProgramTool]) -> Option<String> {
        let [chuck, second] = self.housing_over;
        let places = [(Some(self.chuck), chuck, JAWS), (self.tailstock, None, "the tailstock"), (self.second_chuck, second, SECOND_JAWS)];
        moves.iter().find_map(|s| {
            let tool = &tools.iter().find(|t| t.number == s.tool)?.tool;
            let [_, housing] = over_a_bit(self.holder, tool.shank_diameter);
            let collet = self.top + LIFT_Z;
            places.iter().find_map(|(place, over, what)| {
                let place = (*place)?;
                let too_low = match over {
                    Some(over) => over.too_low(self.keep, s.from[0], collet),
                    None => housing.is_some_and(|(radius, up)| {
                        let past = (place.from - s.from[0]).max(s.from[0] - place.to) - radius;
                        past < kept(self.keep) && collet + up < place.radius + kept(self.keep)
                    }),
                };
                too_low.then(|| {
                    format!(
                        "The housing over \"{}\" would pass nearer than the {} mm kept off {what} at the top of Z, on the way to the back or from there.",
                        tool.name,
                        said_kept(self.keep)
                    )
                })
            })
        })
    }
}
