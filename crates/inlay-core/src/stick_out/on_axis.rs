//! How far a bit must stick out in a file of a bar on the 4th axis.
//!
//! Heights are counted from the axis there: the holder stands
//! `axisBelowTop` over it with Z fully up, and the top of the bar half as
//! high as the bar lies. How high the holder stands over the bed is not
//! read. Beside what bounds a bit on the bed:
//!
//! - The holder, and the spindle, keep off the chuck and the tailstock as
//!   far as the tool does, on every move ([`OnAxis::keep_off`]). It is known
//!   as the file is built, with nothing simulated.
//! - A tool put in goes across with Z fully up, over the bar, the chuck and
//!   the tailstock, and keeps as much off the widest of them.

use super::{ceil_to, crossed, down, edges_words, fault, floor_to, height_words, holder_of, mm, up, Bounds, Cap, Why};
use crate::axis::{Places, Widest, HOLDER};
use crate::gcode::Segment;
use crate::project::Machine;
use crate::toolpath::ProgramTool;
use crate::tools::Tool;

/// The material, in words.
const BAR: &str = "bar";

/// Which of the two places the holder is kept off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Off {
    Chuck,
    Tailstock,
}

impl Off {
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Off::Chuck => ("the chuck's jaws", "them"),
            Off::Tailstock => ("the tailstock", "it"),
        }
    }
}

/// What the stick-outs of a file on the axis hang on. Kept with the file, so
/// that it is all there again when the simulation's leasts are taken in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OnAxis {
    /// How far over the axis the holder's underside is with Z fully up, mm.
    pub(super) top: f64,
    /// What reaches the furthest from the axis, and how far.
    widest: (Widest, f64),
    /// How much is kept off the chuck and the tailstock.
    keep: f64,
    /// What each tool must stick out for its holder to keep off them, by the
    /// number the file calls it by: the most any of its moves asks.
    asked: Vec<(u32, f64, Off)>,
}

impl OnAxis {
    /// Of a file on the bar of `places`, with no move of it taken in.
    pub(crate) fn of(places: &Places) -> OnAxis {
        OnAxis { top: places.top, widest: places.widest, keep: places.keep, asked: Vec::new() }
    }

    /// Takes in the moves `segments` of the file, made by `tools` in the
    /// frame of `places`.
    pub(crate) fn keep_off<'a>(
        &mut self,
        places: &Places,
        segments: impl IntoIterator<Item = &'a Segment>,
        tools: &[ProgramTool],
        machine: &Machine,
    ) -> Result<(), Vec<String>> {
        let holder = holder_of(machine).ok_or_else(|| vec![HOLDER.to_string()])?;
        for s in segments {
            let Some(tool) = tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else {
                return Err(vec![format!("Internal error: line {} moves with a tool the file does not name.", s.line)]);
            };
            for (place, off) in [(Some(places.chuck), Off::Chuck), (places.tailstock, Off::Tailstock)] {
                let Some(place) = place else { continue };
                let known = self.asked.iter().position(|(number, ..)| *number == s.tool);
                let than = known.map_or(0.0, |k| self.asked[k].1);
                let Some(least) = place.least_out(places.keep, holder, tool.shank_diameter, s.from, s.to, than) else {
                    continue;
                };
                match known {
                    Some(k) => self.asked[k] = (s.tool, least, off),
                    None => self.asked.push((s.tool, least, off)),
                }
            }
        }
        Ok(())
    }

    /// The least that tool `number` must stick out for its holder to keep
    /// off the chuck and the tailstock, where it comes near either.
    pub(super) fn least(&self, number: u32) -> Option<(f64, Why)> {
        self.asked.iter().find(|(of, ..)| *of == number).map(|(_, least, off)| (*least, Why::Place(*off)))
    }

    /// The most a tool may stick out to be put in: with Z fully up it goes
    /// across over the widest there is.
    pub(super) fn change(&self) -> (f64, Cap) {
        (self.top - self.widest.1 - self.keep, Cap::Change)
    }

    /// Why no seating of the bit works, where none does. The height of a
    /// [`Cap::Room`] is over the axis.
    pub(super) fn fault(&self, bounds: &Bounds, tool: &Tool, machine: &Machine) -> Option<String> {
        let (most, cap) = bounds.most.filter(|_| crossed(bounds))?;
        let (least, why) = bounds.least.unwrap_or((0.0, Why::Holder));
        let none = floor_to(most, 100.0) <= 0.0;
        let (name, machine_name, what) = (&tool.name, &machine.name, self.widest.0.words());
        let at_most = match cap {
            Cap::Room { high } if none => return Some(self.too_low(name, machine_name, high)),
            Cap::Change if none => return Some(self.too_low(name, machine_name, self.widest.1 + self.keep)),
            Cap::Room { high } => format!(
                "and at most {} mm for the {machine_name} to lift it {} mm over the 4th axis, clear of {what}, with Z fully up",
                down(most),
                mm(high)
            ),
            Cap::Change => format!(
                "and at most {} mm to pass {} mm over {what} when it is put in, as it goes across with Z fully up",
                down(most),
                mm(self.keep)
            ),
            Cap::Grip { length, grip } => match why {
                Why::Place(_) if !none => {
                    let grips = grip.map_or(String::new(), |grip| format!(" and the holder grips at least {} mm", mm(grip)));
                    format!("but it is {} mm long{grips}", mm(length))
                }
                // Nothing of the bed in what is said of these.
                _ => return fault(bounds, tool, machine, 0.0, BAR),
            },
        };
        let least = up(least);
        Some(match why {
            Why::Place(off) => {
                let (off, it) = off.words();
                format!(
                    "The holder of \"{name}\" would hit {off}, or pass nearer than the {} mm kept off {it}: the bit must stick out at least {least} mm, {at_most}.",
                    mm(self.keep)
                )
            }
            Why::Holder => format!("\"{name}\" must stick out at least {least} mm to keep the holder off the {BAR}, {at_most}."),
            Why::Reach { low } => {
                let spans = match cap {
                    Cap::Room { .. } => format!(": the file spans more height than the {machine_name}'s Z travel ({} mm)", mm(machine.travel_z)),
                    _ => String::new(),
                };
                format!("\"{name}\" must stick out at least {least} mm for its tip to reach {} with Z fully down, {at_most}{spans}.", height_words(low, BAR))
            }
            Why::Edges { neck } => {
                format!("\"{name}\" must stick out at least {least} mm to keep its {} out of the holder, {at_most}.", edges_words(neck))
            }
        })
    }

    /// What is said where even a bit that sticks out nothing is not lifted
    /// `high` over the axis.
    fn too_low(&self, name: &str, machine: &str, high: f64) -> String {
        let (what, widest) = self.widest;
        if what == Widest::Bar && widest + self.keep >= self.top {
            return format!(
                "The bar is too tall for the {machine}: as it turns it reaches {} mm from the 4th axis, and \"{name}\" must be lifted {} mm over the axis to clear it, where with Z fully up the holder itself is {} mm over it.",
                mm(ceil_to(widest, 100.0)),
                mm(high),
                mm(self.top)
            );
        }
        format!(
            "With Z fully up the holder is {} mm over the 4th axis, too low for the {machine} to lift \"{name}\" {} mm over it, clear of {}.",
            mm(self.top),
            mm(high),
            what.words()
        )
    }
}
