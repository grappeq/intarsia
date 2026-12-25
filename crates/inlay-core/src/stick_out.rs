//! How far each bit of a file must stick out of the holder.
//!
//! A bit is seated anew at every tool change, so no stick-out is kept with a
//! tool: each file says, for each of its bits, the range it must stick out
//! within, and is refused, or has a problem, only where no seating works.
//!
//! - The least keeps the holder, and a spindle wider than it, off the wood
//!   (the simulation's [`crate::sim::Least`], with the holder's diameter
//!   set), lets the tip reach the file's lowest point with the holder at
//!   the bottom of its Z travel (with its height over the bed set), and
//!   keeps the bit's cutting edges, and a neck narrower than its shank, out
//!   of the collet (where their length is known).
//! - The most lets the machine lift the tip to the file's highest point with
//!   Z fully up (with the holder's height over the bed set), and leaves the
//!   holder its grip of a bit whose length is known.
//!
//! Heights are as the simulation sees them: from the top of the board the
//! file is cut on, which lies on the bed and is `thickness` thick, whatever
//! the work origin. A file on the 4th axis holds steps of several sides, and
//! each of its lines is then of a board as thick as the bar is as it lies
//! there ([`Thick`]). Its heights are over the axis, not the bed, and more
//! bounds a bit there ([`OnAxis`]).

use std::collections::HashMap;

use serde::Serialize;

use crate::build::{blank_word, Built};
use crate::gcode::Interpreted;
use crate::project::{Machine, Project};
use crate::sim::{Holder, Least, ProblemKind, SimProblem};
use crate::toolpath::ProgramTool;
use crate::tools::Tool;

mod housing_side;
mod on_axis;

pub(crate) use housing_side::{round_on_axis, towards, validate as validate_housing, Side};
pub(crate) use on_axis::OnAxis;

/// The holder the simulation keeps off the wood on the bed: none until its
/// diameter is set. A spindle counts only where its diameter and the holder's
/// height are set and it is wider than the holder; otherwise it is taken as
/// wide as the holder, and only the holder can touch. On the 4th axis it is
/// [`round_on_axis`].
pub fn holder_of(machine: &Machine) -> Option<Holder> {
    let diameter = machine.holder_diameter?;
    let spindle = match (machine.holder_height, machine.spindle_diameter) {
        (Some(height), Some(spindle)) if spindle > diameter => Some((height, spindle / 2.0)),
        _ => None,
    };
    Some(Holder {
        radius: diameter / 2.0,
        spindle,
    })
}

/// The holder the simulation of `project` keeps off the material.
pub(crate) fn holder_in(project: &Project) -> Option<Holder> {
    if project.base.held.on_axis() { Some(round_on_axis(&project.machine)) } else { holder_of(&project.machine) }
}

/// What the simulation found a bit must stick out over a stretch of a file,
/// by the bit itself rather than the number one file calls it by, so that
/// it is found again in another file of some of the same steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub tool: Tool,
    pub least: f64,
    /// The line of the move that asks it, of the file simulated.
    pub line: u32,
}

/// The simulation's leasts, by the file's tool numbers, as [`Held`].
pub fn held(leasts: &[Least], tools: &HashMap<u32, Tool>) -> Vec<Held> {
    leasts
        .iter()
        .filter_map(|l| {
            tools.get(&l.tool).map(|tool| Held {
                tool: tool.clone(),
                least: l.least,
                line: l.line,
            })
        })
        .collect()
}

/// How far one bit of a file must stick out of the holder, mm: at least
/// `least`, at most `most`, each `None` where nothing sets it. `said` is
/// what the file says of it among what to do before a run, if anything;
/// `fits` is false where no seating works, and nothing is said.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StickOut {
    /// The number the file calls the bit by.
    pub number: u32,
    pub tool_id: String,
    pub name: String,
    pub least: Option<f64>,
    pub most: Option<f64>,
    pub said: Option<String>,
    pub fits: bool,
}

/// What sets the least.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Why {
    /// The holder, or the spindle, kept off the wood.
    Holder,
    /// The tip reaching the file's lowest point, `low`, with Z fully down.
    Reach { low: f64 },
    /// The cutting edges kept out of the collet, and the neck where the
    /// bit has one narrower than its shank: `neck`.
    Edges { neck: bool },
    /// On the 4th axis, the spindle's housing kept off the chuck, the
    /// tailstock or the second chuck.
    Place,
}

/// What sets the most.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cap {
    /// The tip lifted to the file's highest point, `high`, with Z fully up:
    /// from the board's top, or on the 4th axis from the axis.
    Room { high: f64 },
    /// The bit's length less the grip.
    Grip { length: f64, grip: Option<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounds {
    least: Option<(f64, Why)>,
    most: Option<(f64, Cap)>,
}

/// How thick the board is under each line of a file: `whole`, but for the
/// lines from each of `from` on, up to the next of them.
pub(crate) struct Thick<'a> {
    pub whole: f64,
    pub from: &'a [(u32, f64)],
}

impl Thick<'_> {
    fn at(&self, line: u32) -> f64 {
        self.from.iter().rev().find(|(from, _)| *from <= line).map_or(self.whole, |(_, thick)| *thick)
    }
}

/// A height a file sends a tip to: `z`, mm from the top of the board, which
/// is `thick` thick there. `over`: over the bed, or on the 4th axis over the
/// axis, which the bar lies half over.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tip {
    z: f64,
    thick: f64,
    over: f64,
}

impl Tip {
    fn new(z: f64, thick: f64, on_axis: bool) -> Tip {
        Tip { z, thick, over: if on_axis { thick / 2.0 } else { thick } + z }
    }

    fn is_under(self, other: Tip) -> bool {
        (self.over, self.z) < (other.over, other.z)
    }
}

/// The lowest and the highest over the bed, or the 4th axis, that a file
/// sends the tip of tool `number`: of the heights its moves go to, those over
/// the bar to the back and out from it too. The height a tool change parks the
/// tool at, which no move of the file names, is not one.
fn heights(interpreted: &Interpreted, number: u32, thick: &Thick, on_axis: bool) -> Option<(Tip, Tip)> {
    let moves = interpreted.segments.iter().filter(|s| s.tool == number).map(|s| (s.to[2], s.line));
    let crossings = interpreted.crossings.iter().filter(|c| c.tool == number).map(|c| (c.z, c.line));
    moves
        .chain(crossings)
        .map(|(z, line)| Tip::new(z, thick.at(line), on_axis))
        .fold(None, |range: Option<(Tip, Tip)>, tip| {
            Some(range.map_or((tip, tip), |(low, high)| {
                (if tip.is_under(low) { tip } else { low }, if high.is_under(tip) { tip } else { high })
            }))
        })
}

/// The bounds of a bit with its moves at `heights` and, where the simulation
/// has worked it out, the least it needs to keep the holder off the wood,
/// `holder`. `axis`: of a file on the 4th axis, what it hangs on there, and
/// the number the file calls the bit by.
fn bounds(machine: &Machine, tool: &Tool, heights: Option<(Tip, Tip)>, holder: Option<f64>, axis: Option<(&OnAxis, u32)>) -> Bounds {
    if axis.is_none() && !machine.holding_known() {
        return Bounds {
            least: None,
            most: None,
        };
    }
    // Where the holder is with Z fully up, over what the heights are over.
    let top = axis.map_or(machine.holder_above_bed, |(axis, _)| Some(axis.top));
    let reach = top
        .zip(heights)
        .map(|(above, (low, _))| (above - machine.travel_z - low.over, Why::Reach { low: low.z }));
    let place = axis.and_then(|(axis, number)| axis.least(number));
    let least = [holder.map(|l| (l, Why::Holder)), place, reach, edges(tool)]
        .into_iter()
        .flatten()
        .fold(None, |most: Option<(f64, Why)>, l| match most {
            Some(m) if m.0 >= l.0 => Some(m),
            _ => Some(l),
        })
        // Never less than nothing.
        .map(|(l, why)| (l.max(0.0), why));
    let room = top
        .zip(heights)
        .map(|(above, (_, high))| (above - high.over, Cap::Room { high: if axis.is_some() { high.over } else { high.z } }));
    let grip = tool.length.map(|length| {
        (
            length - machine.min_grip.unwrap_or(0.0),
            Cap::Grip {
                length,
                grip: machine.min_grip,
            },
        )
    });
    let most = [room, grip]
        .into_iter()
        .flatten()
        .fold(None, |least: Option<(f64, Cap)>, m| match least {
            Some(l) if l.0 <= m.0 => Some(l),
            _ => Some(m),
        });
    Bounds { least, most }
}

/// How far a length may be past a step of rounding and still be rounded to
/// it: the heights the simulation works with are kept to a float's
/// precision, some hundred-thousandths of a mm on a tall stock, and a least
/// 0.0000005 mm over 1.6 is 1.6.
const SLACK: f64 = 1e-4;

/// A length rounded up to `1 / per_mm` mm, past the [`SLACK`].
pub(crate) fn ceil_to(v: f64, per_mm: f64) -> f64 {
    ((v - SLACK) * per_mm).ceil() / per_mm
}

/// A length rounded down to `1 / per_mm` mm, short of the [`SLACK`].
fn floor_to(v: f64, per_mm: f64) -> f64 {
    ((v + SLACK) * per_mm).floor() / per_mm
}

/// How far the bit must stick out for none of its cutting edges, nor its
/// neck, to be in the collet: the greater of its flute and shoulder
/// lengths, where either is known.
fn edges(tool: &Tool) -> Option<(f64, Why)> {
    let neck = tool.shoulder_length.filter(|s| tool.flute_length.is_none_or(|f| *s > f));
    match neck {
        Some(neck) => Some((neck, Why::Edges { neck: true })),
        None => tool.flute_length.map(|f| (f, Why::Edges { neck: false })),
    }
}

/// A least rounded up and a most rounded down to the coarsest of whole mm,
/// tenths and hundredths that keeps them in order and the most above 0.
/// Asked only where a seating works, [`crossed`], which the hundredths
/// keep.
fn rounded(least: Option<f64>, most: Option<f64>) -> (Option<f64>, Option<f64>) {
    for per_mm in [1.0, 10.0, 100.0] {
        let l = least.map(|l| ceil_to(l, per_mm));
        let m = most.map(|m| floor_to(m, per_mm));
        let ordered = match (l, m) {
            (Some(l), Some(m)) => l <= m + 1e-9,
            _ => true,
        };
        if ordered && m.is_none_or(|m| m > 0.0) {
            return (l, m);
        }
    }
    (least.map(|l| ceil_to(l, 100.0)), most.map(|m| floor_to(m, 100.0)))
}

/// A length as said: to the hundredth at most.
fn mm(v: f64) -> String {
    let s = format!("{:.2}", (v * 100.0).round() / 100.0 + 0.0);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A least rounded up and a most rounded down, to a tenth, for a fault.
fn up(v: f64) -> String {
    mm(ceil_to(v, 10.0))
}

fn down(v: f64) -> String {
    mm(floor_to(v, 10.0))
}

/// The least as it is said, or `None` where it asks no more than any
/// seating does: no more than the bit's cutting edges and neck, which are
/// left out of the collet anyway, or nothing.
fn said_least(bounds: &Bounds, tool: &Tool) -> Option<f64> {
    let (least, _) = bounds.least?;
    let anyway = edges(tool).map_or(0.0, |(e, _)| e);
    (least > anyway + 1e-9 && ceil_to(least, 100.0) > 0.0).then_some(least)
}

/// No seating of the bit works: to the hundredth of a mm it must stick out
/// more than it can, or it can stick out nothing. Never said is a least
/// below the true one, nor a most above it.
fn crossed(bounds: &Bounds) -> bool {
    let least = bounds.least.map_or(0.0, |(l, _)| l);
    bounds.most.is_some_and(|(m, _)| {
        let m = floor_to(m, 100.0);
        m <= 0.0 || ceil_to(least, 100.0) > m
    })
}

/// The range in words, `14 to 46`, `at least 14`, `at most 46`, without the
/// unit; `None` when nothing is said, and where no seating works, which is
/// said as a fault instead.
fn range_words(bounds: &Bounds, tool: &Tool) -> Option<String> {
    if crossed(bounds) {
        return None;
    }
    let least = said_least(bounds, tool);
    let most = bounds.most.map(|(m, _)| m);
    let (l, m) = rounded(least, most);
    match (l, m) {
        (Some(l), Some(m)) => Some(format!("{} to {}", mm(l), mm(m))),
        (Some(l), None) => Some(format!("at least {}", mm(l))),
        (None, Some(m)) => Some(format!("at most {}", mm(m))),
        (None, None) => None,
    }
}

/// What a file says of a bit before a run: how far to seat it.
fn said(bounds: &Bounds, tool: &Tool) -> Option<String> {
    range_words(bounds, tool).map(|range| format!("\"{}\" must stick out {range} mm.", tool.name))
}

/// A height of the file in words: how far above the board's top it is, or
/// below it.
fn height_words(z: f64, word: &str) -> String {
    if z > 0.0 {
        format!("{} mm above the {word}", mm(z))
    } else if z < 0.0 {
        format!("{} mm below the top of the {word}", mm(-z))
    } else {
        format!("to the top of the {word}")
    }
}

/// What stands over a bit and is kept off the material, in words: the housing
/// too where it is wider than the collet, as the simulation does not say which
/// of the two came near. `word` is the material's: a bar is on the 4th axis.
fn over_the_bit(machine: &Machine, word: &str) -> &'static str {
    let holder = if word == on_axis::BAR { Some(round_on_axis(machine)) } else { holder_of(machine) };
    if holder.is_some_and(|holder| holder.spindle.is_some()) { "the collet and the housing" } else { "the collet" }
}

/// Why no seating of the bit works, where none does. `thickness`: the
/// board's, where the file lifts the bit the highest.
fn fault(bounds: &Bounds, tool: &Tool, machine: &Machine, thickness: f64, word: &str) -> Option<String> {
    let (most, cap) = bounds.most?;
    let (least, why) = bounds.least.unwrap_or((0.0, Why::Holder));
    if !crossed(bounds) {
        return None;
    }
    // Nothing, to the hundredth.
    let none = floor_to(most, 100.0) <= 0.0;
    let name = &tool.name;
    let machine_name = &machine.name;
    let grips = |length: f64, grip: Option<f64>| match grip {
        Some(g) => format!("it is {} mm long and the collet grips at least {} mm", mm(length), mm(g)),
        None => format!("it is {} mm long", mm(length)),
    };
    Some(match (why, cap) {
        (_, Cap::Grip { length, grip }) if none => {
            format!(
                "\"{name}\" is too short for the collet: {}.",
                grips(length, grip)
            )
        }
        (_, Cap::Room { high }) if least <= 0.0 || none => {
            let holder = machine.holder_above_bed.unwrap_or(0.0) - thickness;
            let stands = if holder == 0.0 {
                format!("level with the top of the {word}")
            } else {
                height_words(holder, word)
            };
            format!(
                "With Z fully up the collet is {stands}, too low for the {machine_name} to lift \"{name}\" {}.",
                height_words(high, word)
            )
        }
        (Why::Holder, Cap::Room { high }) => format!(
            "\"{name}\" must stick out at least {} mm to keep {} off the {word}, and at most {} mm for the {machine_name} to lift it {}.",
            up(least),
            over_the_bit(machine, word),
            down(most),
            height_words(high, word)
        ),
        (Why::Reach { low }, Cap::Room { high }) => format!(
            "\"{name}\" must stick out at least {} mm for its tip to reach {} with Z fully down, and at most {} mm for the {machine_name} to lift it {} with Z fully up: the file spans more height than the {machine_name}'s Z travel ({} mm).",
            up(least),
            height_words(low, word),
            down(most),
            height_words(high, word),
            mm(machine.travel_z)
        ),
        (Why::Edges { neck }, Cap::Room { high }) => format!(
            "\"{name}\" must stick out at least {} mm to keep its {} out of the collet, and at most {} mm for the {machine_name} to lift it {}.",
            up(least),
            edges_words(neck),
            down(most),
            height_words(high, word)
        ),
        (Why::Edges { neck }, Cap::Grip { length, grip }) => format!(
            "\"{name}\" is too short for the collet: its {}, {} mm, must stay out of it, but {}.",
            edges_words(neck),
            mm(least),
            grips(length, grip)
        ),
        (Why::Holder, Cap::Grip { length, grip }) => format!(
            "\"{name}\" must stick out {} mm to keep {} off the {word}, but {}.",
            up(least),
            over_the_bit(machine, word),
            grips(length, grip)
        ),
        (Why::Reach { low }, Cap::Grip { length, grip }) => format!(
            "The collet of \"{name}\" cannot get low enough for it to reach {}: at the bottom of the {machine_name}'s Z travel it must stick out {} mm, but {}.",
            height_words(low, word),
            up(least),
            grips(length, grip)
        ),
        // It bounds no bit on the bed, and on the axis it is said there.
        (Why::Place, _) => {
            format!("Internal error: no seating of \"{name}\" works, for what holds on the 4th axis alone.")
        }
    })
}

/// The part of a bit kept out of the collet, in words.
fn edges_words(neck: bool) -> &'static str {
    if neck {
        "cutting edges and neck"
    } else {
        "cutting edges"
    }
}

/// One bit's range, as data and in words.
fn stick_out(number: u32, tool: &Tool, bounds: &Bounds) -> StickOut {
    let hundredth = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
    StickOut {
        number,
        tool_id: tool.id.clone(),
        name: tool.name.clone(),
        least: bounds.least.map(|(l, _)| hundredth(ceil_to(l, 100.0)).max(0.0) + 0.0),
        most: bounds.most.map(|(m, _)| hundredth(floor_to(m, 100.0))),
        said: said(bounds, tool),
        fits: !crossed(bounds),
    }
}

/// The header's line for a bit: `(T1 stick out 14 to 46 mm)`.
fn header_line(number: u32, bounds: Option<(&Bounds, &Tool)>) -> String {
    let text = match bounds.and_then(|(b, tool)| range_words(b, tool)) {
        Some(range) => format!("T{number} stick out {range} mm"),
        None if bounds.is_some_and(|(b, _)| crossed(b)) => format!("T{number} stick out: no seating fits"),
        None => format!("T{number} stick out: no limit found"),
    };
    crate::post::carvera::comment_line(&text)
}

/// The start of a bit's line in the header, by which it is found again.
fn header_start(number: u32) -> String {
    format!("(T{number} stick out")
}

/// The file `gcode` with the header lines of its bits put in after its first
/// `after` lines: one a bit, where enough of the holder is `known`, to say later how far it sticks out. They are written now, before the file
/// is read back, so that its lines are counted with them; what they say is
/// put in once it is known, [`put_header`].
pub(crate) fn with_header_lines(gcode: String, known: bool, tools: &[ProgramTool], after: usize) -> String {
    if !known || tools.is_empty() {
        return gcode;
    }
    let mut out = String::with_capacity(gcode.len() + 32 * tools.len());
    for (k, line) in gcode.lines().enumerate() {
        if k == after {
            for t in tools {
                out.push_str(&header_line(t.number, None));
                out.push('\n');
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Puts what each bit's header line says in place of what it said: the
/// file's lines stay as they were counted.
fn put_header(gcode: &mut String, lines: &[(u32, String)]) {
    let mut out = String::with_capacity(gcode.len() + 64);
    let mut header = true;
    for line in gcode.lines() {
        header &= line.starts_with('(');
        let new = header
            .then(|| {
                lines.iter().find(|(n, _)| {
                    line.strip_prefix(header_start(*n).as_str())
                        .is_some_and(|rest| rest.starts_with([' ', ':', ')']))
                })
            })
            .flatten();
        out.push_str(new.map_or(line, |(_, text)| text.as_str()));
        out.push('\n');
    }
    *gcode = out;
}

/// The bounds of the bit `t` of a file read back as `interpreted`, and why no
/// seating of it works, where none does. `holder`: the least the simulation
/// found it needs to keep the holder off the material, where that is known.
fn of_bit(
    machine: &Machine,
    t: &ProgramTool,
    interpreted: &Interpreted,
    thick: &Thick,
    word: &str,
    holder: Option<f64>,
    axis: Option<&OnAxis>,
) -> (Bounds, Option<String>) {
    let heights = heights(interpreted, t.number, thick, axis.is_some());
    let b = bounds(machine, &t.tool, heights, holder, axis.map(|axis| (axis, t.number)));
    let why = match axis {
        Some(axis) => axis.fault(&b, t, machine),
        None => fault(&b, &t.tool, machine, heights.map_or(thick.whole, |(_, high)| high.thick), word),
    };
    (b, why)
}

/// What the moves `read` ask of the bit `t` on a bar that lies `high` high on
/// the 4th axis, and why no seating of it works, as a file with those moves
/// says both ([`of_bit`]).
pub(crate) fn asked_on_axis(machine: &Machine, t: &ProgramTool, read: &Interpreted, high: f64, holder: Option<f64>, axis: &OnAxis) -> (StickOut, Option<String>) {
    let (b, why) = of_bit(machine, t, read, &Thick { whole: high, from: &[] }, on_axis::BAR, holder, Some(axis));
    (stick_out(t.number, &t.tool, &b), why)
}

/// The range of each bit of a file just read back, from its heights alone,
/// and its header lines put in; or why no seating of some bit works, which
/// the heights alone show. The board is as thick as `thick` has it, and
/// `interpreted` in the frame of the board as it lies at each line. `blank`:
/// the file is cut on a board of its own. `axis`: of a file on the 4th axis,
/// with all its moves taken in.
pub(crate) fn of_heights(
    gcode: &mut String,
    machine: &Machine,
    tools: &[ProgramTool],
    interpreted: &Interpreted,
    thick: Thick,
    blank: bool,
    axis: Option<&OnAxis>,
) -> Result<Vec<StickOut>, Vec<String>> {
    if axis.is_none() && !machine.holding_known() {
        return Ok(Vec::new());
    }
    let word = blank_word(blank);
    let mut faults = Vec::new();
    let mut list = Vec::new();
    let mut lines = Vec::new();
    for t in tools {
        let (b, why) = of_bit(machine, t, interpreted, &thick, word, None, axis);
        faults.extend(why);
        lines.push((t.number, header_line(t.number, Some((&b, &t.tool)))));
        list.push(stick_out(t.number, &t.tool, &b));
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    put_header(gcode, &lines);
    Ok(list)
}

/// Takes in what the simulation found of the holder, `held`, with the lines
/// of the file simulated: each bit's range, what is said of it before a run
/// and in the header. A bit found is the file's tool of its id, or else
/// the one it is the same bit as ([`Tool::same_bit`]), whatever number the
/// file it was found in called it. Returns, as problems of the simulation,
/// the bits that no seating works for now, each at the line of the move
/// that asks the most of it. Nothing changes where the holder's diameter is
/// not set: the simulation found nothing of it. On the 4th axis what the
/// chuck and the tailstock ask, known since the file was built, still holds
/// beside it.
pub(crate) fn settle(built: &mut Built, held: &[Held]) -> Vec<SimProblem> {
    let machine = &built.machine;
    if (built.on_axis.is_none() && machine.holder_diameter.is_none()) || built.stick_out.is_empty() {
        return Vec::new();
    }
    let word = blank_word(built.part == crate::build::Part::Plug);
    let thick = Thick { whole: built.stock.thickness, from: &built.thick_from };
    let axis = built.on_axis.as_ref();
    let mut problems = Vec::new();
    let mut lines = Vec::new();
    let (mut olds, mut news) = (Vec::new(), Vec::new());
    // The greatest least of each of the file's tools, and its line.
    let mut greatest: Vec<(u32, f64, u32)> = Vec::new();
    for h in held {
        let tools = &built.program.tools;
        let Some(t) = tools
            .iter()
            .find(|t| t.tool.id == h.tool.id)
            .or_else(|| tools.iter().find(|t| t.tool.same_bit(&h.tool)))
        else {
            continue;
        };
        match greatest.iter_mut().find(|(n, ..)| *n == t.number) {
            Some(g) if g.1 < h.least => (g.1, g.2) = (h.least, h.line),
            Some(_) => {}
            None => greatest.push((t.number, h.least, h.line)),
        }
    }
    for t in &built.program.tools {
        let Some(at) = built.stick_out.iter().position(|s| s.number == t.number) else {
            continue;
        };
        let found = greatest.iter().find(|(n, ..)| *n == t.number);
        let holder = found.map_or(0.0, |g| g.1);
        let (b, why) = of_bit(machine, t, &built.interpreted, &thick, word, Some(holder), axis);
        if let Some(message) = why {
            problems.push(SimProblem::new(ProblemKind::StickOut, found.map_or(1, |g| g.2), message));
        }
        let new = stick_out(t.number, &t.tool, &b);
        let old = std::mem::replace(&mut built.stick_out[at], new.clone());
        olds.extend(old.said);
        news.extend(new.said);
        lines.push((t.number, header_line(t.number, Some((&b, &t.tool)))));
    }
    // What was said of the bits gives way to what is, where the first of it
    // stood: one line for each, so that two bits of one name keep a line each.
    let mut first: Option<usize> = None;
    for was in &olds {
        if let Some(k) = built.before.iter().position(|l| l == was) {
            built.before.remove(k);
            first = Some(first.map_or(k, |f| f.min(k)));
        }
    }
    let first = first.unwrap_or(built.before.len());
    built.before.splice(first..first, news);
    put_header(&mut built.gcode, &lines);
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{build, preview, Part, Preview};
    use crate::post::carvera;
    use crate::project::{OriginZ, PassDirection, Pattern, Task};

    const BIT: &str = "Ø3.175×22 1F Downcut";

    /// The test board with a pocket `depth` deep in its rectangle, 30 by 20
    /// mm, cut on the 18 mm stock by the 3.175 mm end mill, 45 mm long, whose
    /// cutting edges are not known: any least is said.
    fn pocket(depth: f64) -> Project {
        let mut p = crate::build::tests::project();
        p.steps[0].name = "Op".into();
        p.steps[0].region_ids = vec![0];
        p.steps[0].task = Task::Pocket {
            depth,
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        };
        p.tools[0].flute_length = None;
        p
    }

    fn previewed(p: &Project) -> Preview {
        preview(p, "j", Part::Pocket).unwrap()
    }

    /// The text of a line of a file, counted from 1.
    fn line(gcode: &str, n: u32) -> &str {
        gcode.lines().nth(n as usize - 1).unwrap()
    }

    #[test]
    fn a_pocket_says_how_far_its_end_mill_sticks_out_for_the_holder_to_keep_off_the_stock() {
        let mut p = pocket(2.5);
        p.machine.holder_diameter = Some(20.0);
        // Built, before the simulation: only the bit's length bounds it.
        let built = build(&p, "j", Part::Pocket).unwrap();
        let said = format!("\"{BIT}\" must stick out at most 45 mm.");
        assert_eq!(built.before.last(), Some(&said));
        assert_eq!(line(&built.gcode, 4), "(T1 stick out at most 45 mm)");
        // Simulated: the holder, 10 mm in radius, is wider than the pocket is
        // narrow, so it needs the depth and the clearance, 3.5 mm.
        let preview = previewed(&p);
        let built = &preview.built;
        assert_eq!(preview.problems, []);
        assert_eq!(
            built.stick_out,
            [StickOut {
                number: 1,
                tool_id: "t-endmill".into(),
                name: BIT.into(),
                least: Some(3.5),
                most: Some(45.0),
                said: Some(format!("\"{BIT}\" must stick out 4 to 45 mm.")),
                fits: true,
            }]
        );
        assert_eq!(built.before.iter().filter(|b| b.contains("stick out")).count(), 1);
        assert_eq!(built.before.last().unwrap(), &format!("\"{BIT}\" must stick out 4 to 45 mm."));
        // In the header, after the program's name, its tool and its origin.
        assert_eq!(line(&built.gcode, 2).get(..4), Some("(T1 "));
        assert_eq!(line(&built.gcode, 3).get(..4), Some("(Z0 "));
        assert_eq!(line(&built.gcode, 4), "(T1 stick out 4 to 45 mm)");
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        assert_eq!(crate::gcode::interpret(&built.gcode).unwrap().segments.len(), built.interpreted.segments.len());
        // What reaches the page and an agent.
        let json = serde_json::to_value(built).unwrap();
        assert_eq!(
            json["stickOut"],
            serde_json::json!([{
                "number": 1, "toolId": "t-endmill", "name": BIT, "least": 3.5, "most": 45.0,
                "said": format!("\"{BIT}\" must stick out 4 to 45 mm."), "fits": true,
            }])
        );
    }

    #[test]
    fn the_header_line_moves_every_line_after_it_by_one_and_nothing_else() {
        let p = pocket(2.5);
        let mut held = p.clone();
        held.machine.holder_diameter = Some(20.0);
        let (bare, held) = (previewed(&p), previewed(&held));
        let lines = |b: &Built| b.gcode.lines().count();
        assert_eq!(lines(&held.built), lines(&bare.built) + 1);
        let mut moved = bare.built.gcode.lines().collect::<Vec<_>>();
        moved.insert(3, "(T1 stick out 4 to 45 mm)");
        assert_eq!(held.built.gcode.lines().collect::<Vec<_>>(), moved);
        for (a, b) in bare.built.interpreted.segments.iter().zip(&held.built.interpreted.segments) {
            assert_eq!((a.from, a.to, a.line + 1), (b.from, b.to, b.line));
        }
        assert_eq!(bare.map, held.map);
    }

    #[test]
    fn nothing_is_said_of_a_stick_out_while_the_holder_is_not_known() {
        let mut p = pocket(2.5);
        // The grip alone, or a Z travel of another machine, asks nothing.
        p.machine.min_grip = Some(10.0);
        p.machine.travel_z = 100.0;
        let preview = previewed(&p);
        assert!(preview.built.stick_out.is_empty());
        assert!(!preview.built.gcode.contains("stick out"));
        assert!(!preview.built.before.iter().any(|b| b.contains("stick out")));
        assert!(serde_json::to_value(&preview.built).unwrap().get("stickOut").is_none());
    }

    #[test]
    fn the_z_travel_gives_a_least_and_a_most_and_z0_on_the_bed_changes_neither() {
        let mut p = pocket(2.5);
        p.machine.holder_above_bed = Some(150.0);
        p.tools[0].length = None;
        let preview = previewed(&p);
        // Z fully down the holder is 20 mm over the bed, the floor 15.5 over
        // it: 4.5 mm. Z fully up it is 150 over the bed and the tool goes 5
        // mm over the stock's top, 23 over the bed: at most 127.
        let s = &preview.built.stick_out[0];
        assert_eq!((s.least, s.most), (Some(4.5), Some(127.0)));
        assert_eq!(s.said.as_deref(), Some(format!("\"{BIT}\" must stick out 5 to 127 mm.").as_str()));
        assert_eq!(preview.problems, []);
        let mut bed = p.clone();
        bed.base.origin.z = OriginZ::Bed;
        let on_bed = previewed(&bed);
        assert_ne!(on_bed.built.gcode, preview.built.gcode);
        assert_eq!(on_bed.built.stick_out, preview.built.stick_out);
        assert!(on_bed.built.before.contains(s.said.as_ref().unwrap()));
        assert!(on_bed.built.gcode.contains("\n(T1 stick out 5 to 127 mm)\n"));
        // The holder's diameter too: the greater least, the holder's 3.5 or the reach's 4.5.
        p.machine.holder_diameter = Some(20.0);
        assert_eq!(previewed(&p).built.stick_out[0].least, Some(4.5));
        p.machine.holder_above_bed = Some(140.0);
        assert_eq!(previewed(&p).built.stick_out[0].least, Some(3.5));
    }

    #[test]
    fn an_insert_on_its_own_board_reaches_down_through_that_board() {
        let mut p = crate::build::tests::project();
        p.machine.holder_above_bed = Some(150.0);
        let insert = preview(&p, "j", Part::Plug).unwrap();
        let built = &insert.built;
        assert!(built.stock.thickness < 18.0);
        let low = built.interpreted.segments.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
        let high = built.interpreted.segments.iter().map(|s| s.to[2]).fold(f64::NEG_INFINITY, f64::max);
        let s = &built.stick_out[0];
        let reach = 150.0 - 130.0 - (built.stock.thickness + low);
        // The least is that, or the cutting edges, 22 mm, kept out of the
        // collet, whichever is more; what is said leaves the edges out.
        assert!((s.least.unwrap() - reach.max(22.0)).abs() < 0.01, "{s:?} {reach}");
        assert!(reach > 20.0, "{reach}");
        // The most is the bit's length, under the room of 150 - (4 + 5).
        assert!(150.0 - (built.stock.thickness + high) > 45.0);
        assert_eq!(s.most, Some(45.0));
    }

    #[test]
    fn a_bit_too_short_for_the_holder_is_a_problem_of_the_simulation_at_its_line() {
        let mut p = pocket(2.5);
        p.machine.holder_diameter = Some(20.0);
        p.machine.min_grip = Some(10.0);
        p.tools[0].length = Some(13.0);
        // From the heights alone it can be seated: the file is made.
        assert!(build(&p, "j", Part::Pocket).is_ok());
        let preview = previewed(&p);
        assert_eq!(preview.problems.len(), 1, "{:?}", preview.problems);
        let problem = &preview.problems[0];
        assert_eq!(
            problem.message,
            format!("\"{BIT}\" must stick out 3.5 mm to keep the collet off the stock, but it is 13 mm long and the collet grips at least 10 mm.")
        );
        assert!(line(&preview.built.gcode, problem.line).starts_with('G'), "{problem:?}");
        // Where no seating works, none is said: the problem says why.
        assert!(!preview.built.before.iter().any(|b| b.contains("must stick out")), "{:?}", preview.built.before);
        assert_eq!(preview.built.stick_out[0].said, None);
        assert_eq!(line(&preview.built.gcode, 4), "(T1 stick out: no seating fits)");
        // Without the grip it is long enough.
        p.machine.min_grip = None;
        assert_eq!(previewed(&p).problems, []);
        // As long as the holder grips, nothing of it is left: the heights
        // alone show it, and the file is refused.
        p.machine.min_grip = Some(13.0);
        assert_eq!(
            build(&p, "j", Part::Pocket).unwrap_err(),
            [format!("\"{BIT}\" is too short for the collet: it is 13 mm long and the collet grips at least 13 mm.")]
        );
    }

    #[test]
    fn a_holder_kept_off_the_stock_that_cannot_lift_the_tool_high_enough_is_a_problem() {
        let mut p = pocket(2.5);
        p.machine.holder_diameter = Some(20.0);
        // Z fully up the holder is 8 mm over the stock, the tool goes 5 over it.
        p.machine.holder_above_bed = Some(26.0);
        let preview = previewed(&p);
        assert_eq!(
            preview.problems.iter().map(|p| p.message.as_str()).collect::<Vec<_>>(),
            [format!("\"{BIT}\" must stick out at least 3.5 mm to keep the collet off the stock, and at most 3 mm for the Carvera Air to lift it 5 mm above the stock.")]
        );
        assert!(preview.problems.iter().all(|p| p.kind == crate::sim::ProblemKind::StickOut && p.at.is_none()));
    }

    /// The simulation keeps a housing wider than the collet off too, and does
    /// not say which came near: both are named, and one no wider is not.
    #[test]
    fn a_housing_that_is_kept_off_the_stock_is_named_beside_the_collet() {
        for (housing, what) in [(None, "the collet"), (Some(20.0), "the collet"), (Some(60.0), "the collet and the housing")] {
            let mut p = pocket(2.5);
            (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (Some(20.0), Some(30.0), housing);
            let said = |p: &Project| previewed(p).problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>();
            p.machine.holder_above_bed = Some(26.0);
            assert_eq!(said(&p), [format!("\"{BIT}\" must stick out at least 3.5 mm to keep {what} off the stock, and at most 3 mm for the Carvera Air to lift it 5 mm above the stock.")]);
            p.machine.holder_above_bed = None;
            (p.tools[0].length, p.machine.min_grip) = (Some(13.0), Some(10.0));
            assert_eq!(said(&p), [format!("\"{BIT}\" must stick out 3.5 mm to keep {what} off the stock, but it is 13 mm long and the collet grips at least 10 mm.")]);
        }
    }

    #[test]
    fn what_the_heights_alone_show_cannot_be_seated_is_refused_with_why() {
        let refused = |change: &dyn Fn(&mut Project)| {
            let mut p = pocket(2.5);
            change(&mut p);
            let reasons = build(&p, "j", Part::Pocket).unwrap_err();
            assert_eq!(reasons.len(), 1, "{reasons:?}");
            reasons[0].clone()
        };
        // The holder Z fully down is 70 mm over the bed: the bit needs 54.5,
        // and gives 35.
        assert_eq!(
            refused(&|p| {
                p.machine.holder_above_bed = Some(200.0);
                p.machine.min_grip = Some(10.0);
            }),
            format!("The collet of \"{BIT}\" cannot get low enough for it to reach 2.5 mm below the top of the stock: at the bottom of the Carvera Air's Z travel it must stick out 54.5 mm, but it is 45 mm long and the collet grips at least 10 mm.")
        );
        // The file spans 7.5 mm of height, more than the Z travel.
        assert_eq!(
            refused(&|p| {
                p.machine.holder_above_bed = Some(150.0);
                p.machine.travel_z = 5.0;
                p.tools[0].length = None;
            }),
            format!("\"{BIT}\" must stick out at least 129.5 mm for its tip to reach 2.5 mm below the top of the stock with Z fully down, and at most 127 mm for the Carvera Air to lift it 5 mm above the stock with Z fully up: the file spans more height than the Carvera Air's Z travel (5 mm).")
        );
        // Z fully up the holder is 3 mm over the stock.
        assert_eq!(
            refused(&|p| p.machine.holder_above_bed = Some(21.0)),
            format!("With Z fully up the collet is 3 mm above the stock, too low for the Carvera Air to lift \"{BIT}\" 5 mm above the stock.")
        );
        // And the machine's own name.
        assert!(refused(&|p| {
            p.machine.holder_above_bed = Some(21.0);
            p.machine.name = "Small mill".into();
        })
        .contains("too low for the Small mill to lift"));
    }

    #[test]
    fn ranges_are_said_in_whole_millimetres_where_they_can_be() {
        assert_eq!(rounded(Some(14.05), Some(46.9)), (Some(15.0), Some(46.0)));
        assert_eq!(rounded(Some(14.05), Some(14.9)), (Some(14.1), Some(14.9)));
        assert_eq!(rounded(Some(14.05), Some(14.08)), (Some(14.05), Some(14.08)));
        assert_eq!(rounded(Some(14.0), None), (Some(14.0), None));
        assert_eq!(rounded(None, Some(0.6)), (None, Some(0.6)));
        let bit = crate::tools::fixtures::end_mill();
        let b = |least: f64, most: Option<f64>| Bounds {
            least: Some((least, Why::Holder)),
            most: most.map(|m| (m, Cap::Room { high: 5.0 })),
        };
        // A least no more than the cutting edges, 22 mm, asks nothing of a seating.
        assert_eq!(said(&b(20.0, Some(46.0)), &bit).as_deref(), Some(format!("\"{BIT}\" must stick out at most 46 mm.").as_str()));
        assert_eq!(said(&b(20.0, None), &bit), None);
        assert_eq!(said(&b(23.2, None), &bit).as_deref(), Some(format!("\"{BIT}\" must stick out at least 24 mm.").as_str()));
        assert_eq!(header_line(3, Some((&b(20.0, None), &bit))), "(T3 stick out: no limit found)");
        assert_eq!(header_line(3, Some((&b(23.2, Some(40.0)), &bit))), "(T3 stick out 24 to 40 mm)");
    }

    #[test]
    fn the_header_lines_are_found_again_by_their_tool_alone() {
        let mut gcode = "(name)\n(T1  stick out  D=3 CR=0 SD=3 - flat end mill)\n(T12 stick out: no limit found)\n(T1 stick out: no limit found)\nG90 G94\n(T1 stick out: no limit found)\n".to_string();
        put_header(&mut gcode, &[(1, "(T1 stick out 4 to 5 mm)".into())]);
        assert_eq!(gcode, "(name)\n(T1  stick out  D=3 CR=0 SD=3 - flat end mill)\n(T12 stick out: no limit found)\n(T1 stick out 4 to 5 mm)\nG90 G94\n(T1 stick out: no limit found)\n");
    }

    /// The pocket, and after it one 5 mm deep in the L, 7 mm wide, as the
    /// step "k", with a holder 20 mm across.
    fn two_pockets() -> Project {
        let mut p = pocket(2.5);
        let mut deep = p.steps[0].clone();
        deep.id = "k".into();
        deep.name = "Deep".into();
        deep.region_ids = vec![1];
        if let Task::Pocket { depth, .. } = &mut deep.task {
            *depth = 5.0;
        }
        p.steps.push(deep);
        p.machine.holder_diameter = Some(20.0);
        p
    }

    #[test]
    fn a_file_of_the_list_says_the_greatest_its_steps_ask_and_a_file_of_some_of_them_theirs() {
        let p = two_pockets();
        let mut cache = crate::timeline::Cache::default();
        let t = crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(t.files.len(), 1);
        let least = |run: &crate::timeline::StepRun| run.leasts.iter().map(|l| l.least).collect::<Vec<_>>();
        assert_eq!((least(&t.steps[0]), least(&t.steps[1])), (vec![3.5], vec![6.0]));
        let file = t.files[0].built.as_ref().unwrap();
        assert_eq!(file.stick_out[0].least, Some(6.0));
        let said = format!("\"{BIT}\" must stick out 6 to 45 mm.");
        assert_eq!(file.before.iter().filter(|b| b.contains("stick out")).collect::<Vec<_>>(), [&said]);
        assert!(file.gcode.contains("
(T1 stick out 6 to 45 mm)
"));
        assert_eq!(t.files[0].problems, []);
        // The first alone, from the stock as the list has it.
        let first = crate::timeline::export(&p, &["j".to_string()], &mut cache).unwrap();
        assert_eq!(first.stick_out[0].least, Some(3.5));
        assert!(first.before.contains(&format!("\"{BIT}\" must stick out 4 to 45 mm.")));
        assert!(first.gcode.contains("
(T1 stick out 4 to 45 mm)
"));
    }

    #[test]
    fn a_bit_the_list_finds_too_short_is_a_problem_of_its_step_and_of_the_file() {
        let mut p = two_pockets();
        p.machine.min_grip = Some(10.0);
        p.tools[0].length = Some(15.0);
        let mut cache = crate::timeline::Cache::default();
        let message = format!("\"{BIT}\" must stick out 6 mm to keep the collet off the stock, but it is 15 mm long and the collet grips at least 10 mm.");
        for _ in 0..2 {
            // Done anew, then as it was kept.
            let t = crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
            assert_eq!(t.steps[0].problems, []);
            assert_eq!(t.steps[1].problems.iter().map(|p| &p.message).collect::<Vec<_>>(), [&message]);
            assert_eq!(t.files[0].problems, t.steps[1].problems);
            let file = t.files[0].built.as_ref().unwrap();
            let at = t.files[0].problems[0].line;
            assert!(t.steps[1].segments.iter().any(|s| s.line == at));
            assert!(file.gcode.lines().nth(at as usize - 1).unwrap().starts_with('G'));
        }
        assert_eq!(cache.redone, 0);
        // The deep pocket made shallower, only it is done anew.
        if let Task::Pocket { depth, .. } = &mut p.steps[1].task {
            *depth = 3.0;
        }
        let t = crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(cache.redone, 1);
        assert_eq!(t.files[0].problems, []);
        assert_eq!(t.files[0].built.as_ref().unwrap().stick_out[0].least, Some(4.0));
    }

    #[test]
    fn a_least_a_float_past_a_step_of_rounding_is_rounded_to_it() {
        let bit = crate::tools::fixtures::end_mill();
        let at = |least: f64| {
            let b = Bounds { least: Some((least, Why::Holder)), most: Some((44.99999995, Cap::Room { high: 5.0 })) };
            let s = stick_out(1, &bit, &b);
            (s.least, s.most)
        };
        // The heights are kept as floats: 1.6 comes back a little over it.
        assert_eq!(at(1.6000000476837157), (Some(1.6), Some(45.0)));
        assert_eq!(at(1.601), (Some(1.61), Some(45.0)));
        assert_eq!(rounded(Some(23.000001), Some(45.0)), (Some(23.0), Some(45.0)));
        assert_eq!(up(3.5000001), "3.5");
    }

    #[test]
    fn a_bit_that_can_stick_out_no_more_than_nothing_has_no_seating() {
        let bit = crate::tools::fixtures::end_mill();
        let p = pocket(2.5);
        // As long as the holder grips, with nothing asked of a least.
        let grip = Bounds { least: None, most: Some((0.0, Cap::Grip { length: 13.0, grip: Some(13.0) })) };
        assert!(crossed(&grip));
        assert_eq!(said(&grip, &bit), None);
        assert_eq!(header_line(1, Some((&grip, &bit))), "(T1 stick out: no seating fits)");
        assert_eq!(
            fault(&grip, &bit, &p.machine, 18.0, "stock").as_deref(),
            Some(format!("\"{BIT}\" is too short for the collet: it is 13 mm long and the collet grips at least 13 mm.").as_str())
        );
        // The holder Z fully up under the highest the tool goes, and a least
        // asked: why is the room, not a length below nothing.
        let mut machine = p.machine.clone();
        machine.holder_above_bed = Some(19.5);
        let room = Bounds { least: Some((3.5, Why::Holder)), most: Some((-3.5, Cap::Room { high: 5.0 })) };
        assert_eq!(
            fault(&room, &bit, &machine, 18.0, "stock").as_deref(),
            Some(format!("With Z fully up the collet is 1.5 mm above the stock, too low for the Carvera Air to lift \"{BIT}\" 5 mm above the stock.").as_str())
        );
        // Built: the heights alone show it, and the file is refused.
        let mut p = pocket(2.5);
        p.machine.holder_above_bed = Some(140.0);
        p.machine.min_grip = Some(13.0);
        p.tools[0].length = Some(13.0);
        assert_eq!(
            build(&p, "j", Part::Pocket).unwrap_err(),
            [format!("\"{BIT}\" is too short for the collet: it is 13 mm long and the collet grips at least 13 mm.")]
        );
    }

    #[test]
    fn two_bits_of_one_name_keep_a_line_each_of_what_is_said_before_a_run() {
        let mut p = two_pockets();
        let mut twin = p.tools[0].clone();
        twin.id = "t-endmill-2".into();
        // Another bit, as far as the file is told, by its flutes alone.
        twin.flutes = Some(twin.flutes.unwrap_or(1) + 1);
        p.tools.push(twin);
        if let Task::Pocket { clearing_tool_ids, .. } = &mut p.steps[1].task {
            *clearing_tool_ids = vec!["t-endmill-2".into()];
        }
        let t = crate::timeline::timeline(&p).unwrap();
        let file = t.files[0].built.as_ref().unwrap();
        assert_eq!(t.files[0].problems, []);
        assert_eq!(
            file.stick_out.iter().map(|s| (s.number, s.least)).collect::<Vec<_>>(),
            [(1, Some(3.5)), (2, Some(6.0))]
        );
        assert_eq!(
            file.before.iter().filter(|b| b.contains("stick out")).collect::<Vec<_>>(),
            [&format!("\"{BIT}\" must stick out 4 to 45 mm."), &format!("\"{BIT}\" must stick out 6 to 45 mm.")]
        );
        assert!(file.gcode.contains("
(T1 stick out 4 to 45 mm)
(T2 stick out 6 to 45 mm)
"));
    }

    /// A second end mill, 6 mm across, as the tool "t-endmill-2".
    fn six(p: &Project) -> crate::tools::Tool {
        let mut six = p.tools[0].clone();
        six.id = "t-endmill-2".into();
        six.name = "Ø6 end mill".into();
        six.diameter = 6.0;
        six.shank_diameter = 6.0;
        six
    }

    /// Of each tool of a built file by its id, the least it says, and the
    /// greatest the steps found, rounded up to the hundredth as it is said.
    fn leasts_by_id(built: &Built, steps: &[&crate::timeline::StepRun]) -> Vec<(String, Option<f64>, Option<f64>)> {
        built
            .stick_out
            .iter()
            .map(|s| {
                let found = steps
                    .iter()
                    .flat_map(|run| run.leasts.iter())
                    .filter(|h| h.tool.id == s.tool_id)
                    .map(|h| ceil_to(h.least, 100.0))
                    .fold(None, |most: Option<f64>, l| Some(most.map_or(l, |m| m.max(l))));
                (s.tool_id.clone(), s.least, found)
            })
            .collect()
    }

    #[test]
    fn a_file_of_some_steps_finds_each_bit_by_the_bit_not_by_the_lists_number() {
        // The first pocket cleared with the 6 mm end mill and then the 3.175:
        // the list calls the 6 mm T1 and the 3.175 T2. The deep pocket alone
        // calls the 3.175 T1.
        let mut p = two_pockets();
        p.tools.push(six(&p));
        if let Task::Pocket { clearing_tool_ids, .. } = &mut p.steps[0].task {
            *clearing_tool_ids = vec!["t-endmill-2".into(), "t-endmill".into()];
        }
        let mut cache = crate::timeline::Cache::default();
        let t = crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
        let file = t.files[0].built.as_ref().unwrap();
        assert_eq!(
            file.program.tools.iter().map(|t| (t.number, t.tool.id.as_str())).collect::<Vec<_>>(),
            [(1, "t-endmill-2"), (2, "t-endmill")]
        );
        assert_eq!(file.stick_out[1].least, Some(6.0));
        let deep = crate::timeline::export(&p, &["k".to_string()], &mut cache).unwrap();
        assert_eq!(
            deep.stick_out.iter().map(|s| (s.number, s.tool_id.as_str(), s.least)).collect::<Vec<_>>(),
            [(1, "t-endmill", Some(6.0))]
        );
        assert!(deep.before.contains(&format!("\"{BIT}\" must stick out 6 to 45 mm.")), "{:?}", deep.before);
        assert!(deep.gcode.contains("\n(T1 stick out 6 to 45 mm)\n"));
    }

    #[test]
    fn a_file_of_some_steps_whose_numbers_are_the_other_way_round_keeps_each_bits_least() {
        // The 6 mm end mill in the first pocket, the 3.175 in the deep one,
        // and the 6 mm again in the first made deeper: the list calls the
        // 6 mm T1, the last two alone call the 3.175 T1 and the 6 mm T2.
        let mut p = two_pockets();
        p.tools.push(six(&p));
        if let Task::Pocket { clearing_tool_ids, .. } = &mut p.steps[0].task {
            *clearing_tool_ids = vec!["t-endmill-2".into()];
        }
        let mut deeper = p.steps[0].clone();
        deeper.id = "m".into();
        deeper.name = "Deeper".into();
        if let Task::Pocket { depth, start_depth, .. } = &mut deeper.task {
            (*depth, *start_depth) = (4.0, 2.5);
        }
        p.steps.push(deeper);
        let mut cache = crate::timeline::Cache::default();
        let t = crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
        assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
        let file = t.files[0].built.as_ref().unwrap();
        assert_eq!(file.program.tools[0].tool.id, "t-endmill-2");
        let picked = crate::timeline::export(&p, &["k".to_string(), "m".to_string()], &mut cache).unwrap();
        assert_eq!(
            picked.program.tools.iter().map(|t| (t.number, t.tool.id.as_str())).collect::<Vec<_>>(),
            [(1, "t-endmill"), (2, "t-endmill-2")]
        );
        let found = leasts_by_id(&picked, &[&t.steps[1], &t.steps[2]]);
        assert_eq!(found.len(), 2);
        for (id, said, steps) in &found {
            assert!(steps.is_some(), "{id}: {found:?}");
            // Never below what the steps found, and no more than the cutting
            // edges where the bit's are known.
            assert_eq!(said, steps, "{id}: {found:?}");
        }
        // The whole list says the same of each bit, the greatest of all three.
        let whole = leasts_by_id(file, &t.steps.iter().collect::<Vec<_>>());
        for (id, said, steps) in &whole {
            assert_eq!(said, steps, "{id}: {whole:?}");
        }
    }

    #[test]
    fn a_bit_whose_cutting_edges_do_not_fit_out_of_the_holder_has_no_seating() {
        let mut p = pocket(2.5);
        p.machine.holder_diameter = Some(20.0);
        p.machine.min_grip = Some(10.0);
        p.tools[0].length = Some(15.0);
        p.tools[0].flute_length = Some(12.0);
        // 5 mm out of the holder, 12 of cutting edges: refused from the
        // heights alone.
        assert_eq!(
            build(&p, "j", Part::Pocket).unwrap_err(),
            [format!("\"{BIT}\" is too short for the collet: its cutting edges, 12 mm, must stay out of it, but it is 15 mm long and the collet grips at least 10 mm.")]
        );
        // A neck to 14 mm, of a bit 30 long: 14 to 20, the least not said,
        // as any seating keeps it.
        p.tools[0].length = Some(30.0);
        p.tools[0].shoulder_length = Some(14.0);
        let preview = previewed(&p);
        let s = &preview.built.stick_out[0];
        assert_eq!((s.least, s.most, s.fits), (Some(14.0), Some(20.0), true));
        assert_eq!(s.said.as_deref(), Some(format!("\"{BIT}\" must stick out at most 20 mm.").as_str()));
        p.tools[0].length = Some(22.0);
        assert_eq!(
            build(&p, "j", Part::Pocket).unwrap_err(),
            [format!("\"{BIT}\" is too short for the collet: its cutting edges and neck, 14 mm, must stay out of it, but it is 22 mm long and the collet grips at least 10 mm.")]
        );
        // Against the room Z fully up: the holder 10 mm over the stock, the
        // tool lifted 5 over it.
        let mut p = pocket(2.5);
        p.machine.holder_above_bed = Some(33.0);
        p.tools[0].length = None;
        p.tools[0].flute_length = Some(12.0);
        assert_eq!(
            build(&p, "j", Part::Pocket).unwrap_err(),
            [format!("\"{BIT}\" must stick out at least 12 mm to keep its cutting edges out of the collet, and at most 10 mm for the Carvera Air to lift it 5 mm above the stock.")]
        );
    }

    #[test]
    fn no_least_is_said_below_its_own_nor_a_most_above_its_own_nor_a_nothing() {
        let bit = crate::tools::fixtures::end_mill();
        let p = pocket(2.5);
        let bare = |least: Option<f64>, most: Option<(f64, Cap)>| Bounds { least: least.map(|l| (l, Why::Holder)), most };
        // A most of 0.004 is none, to the hundredth.
        let thin = bare(None, Some((0.004, Cap::Grip { length: 10.004, grip: Some(10.0) })));
        assert!(crossed(&thin));
        assert_eq!(said(&thin, &bit), None);
        assert!(!stick_out(1, &bit, &thin).fits);
        assert_eq!(header_line(1, Some((&thin, &bit))), "(T1 stick out: no seating fits)");
        assert_eq!(
            fault(&thin, &bit, &p.machine, 18.0, "stock").as_deref(),
            Some(format!("\"{BIT}\" is too short for the collet: it is 10 mm long and the collet grips at least 10 mm.").as_str())
        );
        // 3.504 to 3.5049 is no range a hundredth can say.
        let narrow = bare(Some(33.504), Some((33.5049, Cap::Room { high: 5.0 })));
        assert!(crossed(&narrow));
        assert_eq!(said(&narrow, &bit), None);
        let s = stick_out(1, &bit, &narrow);
        assert_eq!((s.least, s.most, s.fits), (Some(33.51), Some(33.5), false));
        // 0.0001 is nothing to say, and 0.004 is said as 1, not 0.
        let mut short = bit.clone();
        short.flute_length = None;
        assert_eq!(said(&bare(Some(0.0001), None), &short), None);
        assert_eq!(said(&bare(Some(0.004), None), &short).as_deref(), Some(format!("\"{BIT}\" must stick out at least 1 mm.").as_str()));
        // Where whole millimetres and tenths cross, hundredths.
        assert_eq!(
            said(&bare(Some(34.051), Some((34.068, Cap::Room { high: 5.0 }))), &bit).as_deref(),
            Some(format!("\"{BIT}\" must stick out 34.06 to 34.06 mm.").as_str())
        );
        // A seating that fits says so.
        assert!(stick_out(1, &bit, &bare(Some(23.0), Some((40.0, Cap::Room { high: 5.0 })))).fits);
    }

    #[test]
    fn a_drilling_asks_its_depth_and_the_clearance() {
        let mut p = crate::build::tests::drill_project(Some(4.0), 0.0);
        p.machine.holder_diameter = Some(20.0);
        let drill = p.tools.iter_mut().find(|t| t.id == "t-drill").unwrap();
        drill.flute_length = None;
        let preview = preview(&p, &p.steps[0].id, Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let s = &preview.built.stick_out[0];
        let low = preview.built.interpreted.segments.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
        assert!((low + 4.0).abs() < 1e-6, "{low}");
        // The holes are narrower than the holder: the board's top, 4 mm over
        // the point, and 1 mm.
        assert_eq!((s.least, s.most), (Some(5.0), Some(50.0)));
        assert!(preview.built.gcode.contains("\n(T1 stick out 5 to 50 mm)\n"));
    }

    #[test]
    fn a_file_of_some_steps_whose_bit_has_no_seating_warns_of_it() {
        let mut p = two_pockets();
        p.machine.min_grip = Some(10.0);
        p.tools[0].length = Some(15.0);
        let mut cache = crate::timeline::Cache::default();
        crate::timeline::timeline_with(&p, &mut cache, None).unwrap();
        let deep = crate::timeline::export(&p, &["k".to_string()], &mut cache).unwrap();
        assert_eq!(
            deep.warnings.iter().filter(|w| w.contains("stick out")).collect::<Vec<_>>(),
            [&format!("\"{BIT}\" must stick out 6 mm to keep the collet off the stock, but it is 15 mm long and the collet grips at least 10 mm.")]
        );
        assert!(deep.gcode.contains("
(T1 stick out: no seating fits)
"));
        // The first asks no more than the bit gives.
        let first = crate::timeline::export(&p, &["j".to_string()], &mut cache).unwrap();
        assert!(!first.warnings.iter().any(|w| w.contains("stick out")), "{:?}", first.warnings);
        assert!(first.before.contains(&format!("\"{BIT}\" must stick out 4 to 5 mm.")));
    }
}
