//! How far a bit must stick out in a file of a bar on the 4th axis.
//!
//! Heights are counted from the axis there: the holder stands
//! `axisBelowTop` over it with Z fully up, and the top of the bar half as
//! high as the bar lies. How high the holder stands over the bed bounds no
//! stick-out there. Beside what bounds a bit on the bed:
//!
//! - The spindle's housing keeps off the chuck and the tailstock, or the
//!   second chuck in its place, as far as the tool does, on every move
//!   ([`OnAxis::keep_off`]): where it is over one it passes high enough over
//!   it, or the bit must stick out further. It is known as the file is built,
//!   with nothing simulated. The collet, which is the machine's holder, is
//!   asked the same, but a file whose collet is over one of them is refused
//!   before for its wall ([`Places::too_near`]).
//!   How far the housing reaches is asked of its side that faces the place:
//!   the left faces the chuck and the right what is at the far end
//!   ([`super::housing_side`]). Over a chuck whose jaws are typed it is asked
//!   of them step by step ([`crate::axis::HousingOver`]), and otherwise of the
//!   one cylinder the chuck sweeps.
//! - A tool that goes to the back and one that comes from there go across
//!   over the bar where the file lifts them to, [`LIFT_Z`] under the top of Z,
//!   and keep as much off the circle it sweeps. No chuck counts there, nor a
//!   tailstock: no file takes a tool over one.

use super::housing_side::{towards, Side};
use super::{ceil_to, crossed, down, edges_words, fault, floor_to, height_words, mm, over_the_bit, up, Bounds, Cap, Why};
use crate::axis::{said_kept, unsaid_over_the_bit, Places, HOLDER, JAWS, SECOND_JAWS};
use crate::gcode::{Segment, LIFT_Z};
use crate::project::Machine;
use crate::sim::{over_a_bit, SAME};
use crate::toolpath::ProgramTool;

/// The material, in words.
pub(super) const BAR: &str = "bar";

/// Which of the places the collet and the housing are kept off.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Off {
    Chuck,
    Tailstock,
    SecondChuck,
}

/// What stands over a bit.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Over {
    /// The machine's holder.
    Collet,
    /// The machine's spindle.
    Housing,
}

/// What one of them asks of one bit to keep off one of the places.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    /// The number the file calls the bit by.
    number: u32,
    over: Over,
    off: Off,
    /// What the bit must stick out for it to keep off as far as is kept, and
    /// for it not to hit: the most any move asks.
    least: f64,
    clear: f64,
}

impl Off {
    fn words(self) -> &'static str {
        match self {
            Off::Chuck => JAWS,
            Off::Tailstock => "the tailstock",
            Off::SecondChuck => SECOND_JAWS,
        }
    }

    /// Which side of the housing faces it.
    fn side(self) -> Side {
        match self {
            Off::Chuck => Side::Left,
            Off::Tailstock | Off::SecondChuck => Side::Right,
        }
    }
}

/// What the stick-outs of a file on the axis hang on. Kept with the file, so
/// that it is all there again when the simulation's leasts are taken in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OnAxis {
    /// How far over the axis the holder's underside is with Z fully up, mm.
    pub(super) top: f64,
    /// How far from the axis the bar reaches as it turns.
    sweeps: f64,
    /// How much is kept off the chuck, the tailstock and the second chuck.
    keep: f64,
    /// What each tool must stick out for its collet and the housing over it to
    /// keep off them.
    asked: Vec<Asked>,
}

impl OnAxis {
    /// Of a file on the bar of `places`, with no move of it taken in.
    pub(crate) fn of(places: &Places) -> OnAxis {
        OnAxis { top: places.top, sweeps: places.sweeps, keep: places.keep, asked: Vec::new() }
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
        // A housing not known could pass over a place unseen.
        if let Some(why) = unsaid_over_the_bit(machine) {
            return Err(vec![why.to_string()]);
        }
        let mut kept_off = Vec::new();
        let [jaws, second_jaws] = places.housing_over;
        for (place, off, jaws) in [
            (Some(places.chuck), Off::Chuck, jaws),
            (places.tailstock, Off::Tailstock, None),
            (places.second_chuck, Off::SecondChuck, second_jaws),
        ] {
            let Some(place) = place else { continue };
            kept_off.push((place, off, jaws, towards(machine, off.side()).ok_or_else(|| vec![HOLDER.to_string()])?));
        }
        for s in segments {
            let Some(tool) = tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else {
                return Err(vec![format!("Internal error: line {} moves with a tool the file does not name.", s.line)]);
            };
            for (place, off, jaws, towards) in &kept_off {
                let off = *off;
                for (one, over) in over_a_bit(towards.holder, tool.shank_diameter).into_iter().zip([Over::Collet, Over::Housing]) {
                    let Some(one) = one else { continue };
                    let [from, to] = match over {
                        Over::Collet => [s.from, s.to],
                        Over::Housing => [s.from, s.to].map(|at| towards.seen(place, at)),
                    };
                    let known = self.asked.iter().position(|a| (a.number, a.over, a.off) == (s.tool, over, off));
                    let (than, hits) = known.map_or((0.0, 0.0), |k| (self.asked[k].least, self.asked[k].clear));
                    let out = |keep: f64, than: f64| match (over, jaws) {
                        (Over::Housing, Some(jaws)) => jaws.least_out(keep, s.from, s.to, than),
                        _ => place.least_out(keep, one, from, to, than),
                    };
                    let least = out(places.keep, than);
                    let clear = out(places.keep.min(SAME), hits);
                    if least.is_none() && clear.is_none() {
                        continue;
                    }
                    let now = Asked { number: s.tool, over, off, least: least.unwrap_or(than), clear: clear.unwrap_or(hits) };
                    match known {
                        Some(k) => self.asked[k] = now,
                        None => self.asked.push(now),
                    }
                }
            }
        }
        Ok(())
    }

    /// The least that tool `number` must stick out for its collet and the
    /// housing to keep off the places no tool goes, where either comes near
    /// one.
    pub(super) fn least(&self, number: u32) -> Option<(f64, Why)> {
        self.most_asked(number, |asked| asked.least).map(|asked| (asked.least, Why::Place))
    }

    /// What asks the most of tool `number`, by `of`: the first of equals.
    fn most_asked(&self, number: u32, of: impl Fn(&Asked) -> f64) -> Option<&Asked> {
        let own = self.asked.iter().filter(|asked| asked.number == number);
        own.fold(None, |most, one| if most.is_some_and(|most| of(most) >= of(one)) { most } else { Some(one) })
    }

    /// What is wrong with tool `number`, `name`, where it can stick out no
    /// more than `most`: what would then hit a place, or where nothing does,
    /// pass too near one.
    fn too_near(&self, number: u32, name: &str, most: f64) -> String {
        let hits = self.most_asked(number, |asked| asked.clear).filter(|asked| asked.clear > most);
        let Some(asked) = hits.or_else(|| self.most_asked(number, |asked| asked.least)) else {
            return format!("Internal error: nothing keeps the collet of \"{name}\" or the housing off the chuck, the tailstock or the second chuck.");
        };
        let what = match asked.over {
            Over::Collet => format!("The collet of \"{name}\""),
            Over::Housing => format!("The housing over \"{name}\""),
        };
        let off = asked.off.words();
        match hits {
            Some(_) => format!("{what} would hit {off}"),
            None => format!("{what} would pass nearer than the {} mm kept off {off}", said_kept(self.keep)),
        }
    }

    /// The most a tool may stick out to be put in: it goes across over the bar
    /// where the file lifts it to, which is a little under the top of Z.
    pub(super) fn change(&self) -> (f64, Cap) {
        (self.top - self.over_the_bar(), Cap::Change)
    }

    /// How far over the axis the tip must be with Z fully up for it to pass
    /// over the bar on the way to the back and from there.
    fn over_the_bar(&self) -> f64 {
        self.sweeps + self.keep - LIFT_Z
    }

    /// Why no seating of the bit works, where none does. The height of a
    /// [`Cap::Room`] is over the axis.
    pub(super) fn fault(&self, bounds: &Bounds, of: &ProgramTool, machine: &Machine) -> Option<String> {
        let (most, cap) = bounds.most.filter(|_| crossed(bounds))?;
        let (least, why) = bounds.least.unwrap_or((0.0, Why::Holder));
        let tool = &of.tool;
        let none = floor_to(most, 100.0) <= 0.0;
        let (name, machine_name, what) = (&tool.name, &machine.name, "the bar as it turns");
        let at_most = match cap {
            Cap::Room { high } if none => return Some(self.too_low(name, machine_name, high)),
            Cap::Change if none => return Some(self.too_low(name, machine_name, self.over_the_bar())),
            Cap::Room { high } => format!(
                "and at most {} mm for the {machine_name} to lift it {} mm over the 4th axis, clear of {what}, with Z fully up",
                down(most),
                mm(high)
            ),
            Cap::Change => format!(
                "and at most {} mm to pass {} mm over {what} when it is put in, as it goes across {} mm under the top of Z",
                down(most),
                said_kept(self.keep),
                mm(-LIFT_Z)
            ),
            Cap::Grip { length, grip } => match why {
                Why::Place if !none => {
                    let grips = grip.map_or(String::new(), |grip| format!(" and the collet grips at least {} mm", mm(grip)));
                    format!("but it is {} mm long{grips}", mm(length))
                }
                // Nothing of the bed in what is said of these.
                _ => return fault(bounds, tool, machine, 0.0, BAR),
            },
        };
        let least = up(least);
        Some(match why {
            Why::Place => format!("{}: the bit must stick out at least {least} mm, {at_most}.", self.too_near(of.number, name, most)),
            Why::Holder => format!("\"{name}\" must stick out at least {least} mm to keep {} off the {BAR}, {at_most}.", over_the_bit(machine, BAR)),
            Why::Reach { low } => {
                let spans = match cap {
                    Cap::Room { .. } => format!(": the file spans more height than the {machine_name}'s Z travel ({} mm)", mm(machine.travel_z)),
                    _ => String::new(),
                };
                format!("\"{name}\" must stick out at least {least} mm for its tip to reach {} with Z fully down, {at_most}{spans}.", height_words(low, BAR))
            }
            Why::Edges { neck } => {
                format!("\"{name}\" must stick out at least {least} mm to keep its {} out of the collet, {at_most}.", edges_words(neck))
            }
        })
    }

    /// What is said where even a bit that sticks out nothing is not lifted
    /// `high` over the axis.
    fn too_low(&self, name: &str, machine: &str, high: f64) -> String {
        if self.sweeps + self.keep >= self.top {
            return format!(
                "The bar is too tall for the {machine}: as it turns it reaches {} mm from the 4th axis, and \"{name}\" must be lifted {} mm over the axis to clear it, where with Z fully up the flat bottom of the collet is {} mm over it.",
                mm(ceil_to(self.sweeps, 100.0)),
                mm(high),
                mm(self.top)
            );
        }
        format!(
            "With Z fully up the flat bottom of the collet is {} mm over the 4th axis, too low for the {machine} to lift \"{name}\" {} mm over it, clear of the bar as it turns.",
            mm(self.top),
            mm(high)
        )
    }
}
