//! How far each bit of a file must stick out of the holder.
//!
//! A bit is seated anew at every tool change, so no stick-out is kept with a
//! tool: each file says, for each of its bits, the range it must stick out
//! within, and is refused, or has a problem, only where no seating works.
//!
//! - The least keeps the holder, and a spindle wider than it, off the wood
//!   (the simulation's [`crate::sim::Least`], with the holder's diameter
//!   set), and lets the tip reach the file's lowest point with the holder at
//!   the bottom of its Z travel (with its height over the bed set).
//! - The most lets the machine lift the tip to the file's highest point with
//!   Z fully up (with the holder's height over the bed set), and leaves the
//!   holder its grip of a bit whose length is known.
//!
//! Heights are as the simulation sees them: from the top of the board the
//! file is cut on, which lies on the bed and is `thickness` thick, whatever
//! the work origin.

use serde::Serialize;

use crate::build::{blank_word, Built};
use crate::gcode::Interpreted;
use crate::project::Machine;
use crate::sim::{Holder, Least, SimProblem};
use crate::toolpath::ProgramTool;
use crate::tools::Tool;

/// The holder the simulation keeps off the wood: none until its diameter is
/// set. A spindle counts only where its diameter and the holder's height are
/// set and it is wider than the holder; otherwise it is taken as wide as the
/// holder, and only the holder can touch.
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

/// How far one bit of a file must stick out of the holder, mm: at least
/// `least`, at most `most`, each `None` where nothing sets it. `said` is
/// what the file says of it among what to do before a run, if anything.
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
}

/// What sets the least.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Why {
    /// The holder, or the spindle, kept off the wood.
    Holder,
    /// The tip reaching the file's lowest point, `low`, with Z fully down.
    Reach { low: f64 },
}

/// What sets the most.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cap {
    /// The tip lifted to the file's highest point, `high`, with Z fully up.
    Room { high: f64 },
    /// The bit's length less the grip.
    Grip { length: f64, grip: Option<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounds {
    least: Option<(f64, Why)>,
    most: Option<(f64, Cap)>,
}

/// The lowest and the highest a file sends the tip of tool `number`, mm
/// from the board's top: the heights its moves go to. The height a tool
/// change parks the tool at, which no move of the file names, is not one.
fn heights(interpreted: &Interpreted, number: u32) -> Option<(f64, f64)> {
    interpreted
        .segments
        .iter()
        .filter(|s| s.tool == number)
        .map(|s| s.to[2])
        .fold(None, |range: Option<(f64, f64)>, z| {
            Some(range.map_or((z, z), |(low, high)| (low.min(z), high.max(z))))
        })
}

/// The bounds of a bit cut on a board `thickness` thick, with its moves at
/// `heights` and, where the simulation has worked it out, the least it
/// needs to keep the holder off the wood, `holder`.
fn bounds(
    machine: &Machine,
    tool: &Tool,
    thickness: f64,
    heights: Option<(f64, f64)>,
    holder: Option<f64>,
) -> Bounds {
    if !machine.holding_known() {
        return Bounds {
            least: None,
            most: None,
        };
    }
    let reach = machine
        .holder_above_bed
        .zip(heights)
        .map(|(above, (low, _))| (above - machine.travel_z - (thickness + low), Why::Reach { low }));
    let least = [holder.map(|l| (l, Why::Holder)), reach]
        .into_iter()
        .flatten()
        .fold(None, |most: Option<(f64, Why)>, l| match most {
            Some(m) if m.0 >= l.0 => Some(m),
            _ => Some(l),
        })
        // Never less than nothing.
        .map(|(l, why)| (l.max(0.0), why));
    let room = machine
        .holder_above_bed
        .zip(heights)
        .map(|(above, (_, high))| (above - (thickness + high), Cap::Room { high }));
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
fn ceil_to(v: f64, per_mm: f64) -> f64 {
    ((v - SLACK) * per_mm).ceil() / per_mm
}

/// A length rounded down to `1 / per_mm` mm, short of the [`SLACK`].
fn floor_to(v: f64, per_mm: f64) -> f64 {
    ((v + SLACK) * per_mm).floor() / per_mm
}

/// A least rounded up and a most rounded down to the coarsest of whole mm,
/// tenths and hundredths that keeps them in order and the most above 0.
fn rounded(least: Option<f64>, most: Option<f64>) -> (Option<f64>, Option<f64>) {
    for per_mm in [1.0, 10.0, 100.0] {
        let l = least.map(|l| ceil_to(l, per_mm));
        let m = most.map(|m| floor_to(m, per_mm));
        let ordered = match (l, m) {
            (Some(l), Some(m)) => l <= m + 1e-9,
            _ => true,
        };
        if ordered && m.is_none_or(|m| m > 0.0 || most.is_some_and(|most| most <= 0.0)) {
            return (l, m);
        }
    }
    (least, most)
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
/// seating does: no more than the bit's cutting edges, which are left out
/// of the collet anyway, or nothing.
fn said_least(bounds: &Bounds, tool: &Tool) -> Option<f64> {
    let (least, _) = bounds.least?;
    (least > tool.flute_length.unwrap_or(0.0) && least > 0.0).then_some(least)
}

/// No seating of the bit works: it must stick out more than it can, or it
/// can stick out no more than nothing.
fn crossed(bounds: &Bounds) -> bool {
    let least = bounds.least.map_or(0.0, |(l, _)| l);
    bounds.most.is_some_and(|(m, _)| least > m + 1e-9 || m <= 0.0)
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

/// Why no seating of the bit works, where none does.
fn fault(bounds: &Bounds, tool: &Tool, machine: &Machine, thickness: f64, word: &str) -> Option<String> {
    let (most, cap) = bounds.most?;
    let (least, why) = bounds.least.unwrap_or((0.0, Why::Holder));
    if !crossed(bounds) {
        return None;
    }
    let name = &tool.name;
    let machine_name = &machine.name;
    let grips = |length: f64, grip: Option<f64>| match grip {
        Some(g) => format!("it is {} mm long and the holder grips at least {} mm", mm(length), mm(g)),
        None => format!("it is {} mm long", mm(length)),
    };
    Some(match (why, cap) {
        (_, Cap::Grip { length, grip }) if most <= 0.0 => {
            format!(
                "\"{name}\" is too short for the holder: {}.",
                grips(length, grip)
            )
        }
        (_, Cap::Room { high }) if least <= 0.0 || most <= 0.0 => {
            let holder = machine.holder_above_bed.unwrap_or(0.0) - thickness;
            let stands = if holder == 0.0 {
                format!("level with the top of the {word}")
            } else {
                height_words(holder, word)
            };
            format!(
                "With Z fully up the holder is {stands}, too low for the {machine_name} to lift \"{name}\" {}.",
                height_words(high, word)
            )
        }
        (Why::Holder, Cap::Room { high }) => format!(
            "\"{name}\" must stick out at least {} mm to keep the holder off the {word}, and at most {} mm for the {machine_name} to lift it {}.",
            up(least),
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
        (Why::Holder, Cap::Grip { length, grip }) => format!(
            "\"{name}\" must stick out {} mm to keep the holder off the {word}, but {}.",
            up(least),
            grips(length, grip)
        ),
        (Why::Reach { low }, Cap::Grip { length, grip }) => format!(
            "The holder of \"{name}\" cannot get low enough for it to reach {}: at the bottom of the {machine_name}'s Z travel it must stick out {} mm, but {}.",
            height_words(low, word),
            up(least),
            grips(length, grip)
        ),
    })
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

/// A file written for `machine`, with the header lines of its bits put in
/// after its first `after` lines: one a bit, while the holder is known, to
/// say later how far it sticks out. They are written now, before the file
/// is read back, so that its lines are counted with them; what they say is
/// put in once it is known, [`put_header`].
pub(crate) fn with_header_lines(gcode: String, machine: &Machine, tools: &[ProgramTool], after: usize) -> String {
    if !machine.holding_known() || tools.is_empty() {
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

/// The range of each bit of a file just read back, from its heights alone,
/// and its header lines put in; or why no seating of some bit works, which
/// the heights alone show. `blank`: the file is cut on a board of its own.
pub(crate) fn of_heights(
    gcode: &mut String,
    machine: &Machine,
    tools: &[ProgramTool],
    interpreted: &Interpreted,
    thickness: f64,
    blank: bool,
) -> Result<Vec<StickOut>, Vec<String>> {
    if !machine.holding_known() {
        return Ok(Vec::new());
    }
    let word = blank_word(blank);
    let mut faults = Vec::new();
    let mut list = Vec::new();
    let mut lines = Vec::new();
    for t in tools {
        let b = bounds(machine, &t.tool, thickness, heights(interpreted, t.number), None);
        faults.extend(fault(&b, &t.tool, machine, thickness, word));
        lines.push((t.number, header_line(t.number, Some((&b, &t.tool)))));
        list.push(stick_out(t.number, &t.tool, &b));
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    put_header(gcode, &lines);
    Ok(list)
}

/// Takes in what the simulation of a built file found of the holder,
/// `leasts`, by the file's tool numbers and lines: each bit's range, what is
/// said of it before a run and in the header. Returns, as problems of the
/// simulation, the bits that no seating works for now, each at the line of
/// the move that asks the most of it. Nothing changes where the holder's
/// diameter is not set: the simulation found nothing of it.
pub(crate) fn settle(built: &mut Built, leasts: &[Least]) -> Vec<SimProblem> {
    let machine = &built.machine;
    if machine.holder_diameter.is_none() || built.stick_out.is_empty() {
        return Vec::new();
    }
    let word = blank_word(built.part == crate::build::Part::Plug);
    let thickness = built.stock.thickness;
    let mut problems = Vec::new();
    let mut lines = Vec::new();
    let (mut olds, mut news) = (Vec::new(), Vec::new());
    for t in &built.program.tools {
        let Some(at) = built.stick_out.iter().position(|s| s.number == t.number) else {
            continue;
        };
        let found = leasts.iter().find(|l| l.tool == t.number);
        let holder = found.map_or(0.0, |l| l.least);
        let b = bounds(machine, &t.tool, thickness, heights(&built.interpreted, t.number), Some(holder));
        if let Some(message) = fault(&b, &t.tool, machine, thickness, word) {
            problems.push(SimProblem {
                line: found.map_or(1, |l| l.line),
                message,
            });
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

/// The leasts of several stretches of one file taken together: of each
/// tool, the greatest, with its line.
pub fn greatest(leasts: impl IntoIterator<Item = Least>) -> Vec<Least> {
    let mut all: Vec<Least> = Vec::new();
    for l in leasts {
        match all.iter_mut().find(|a| a.tool == l.tool) {
            Some(a) if a.least < l.least => *a = l,
            Some(_) => {}
            None => all.push(l),
        }
    }
    all.sort_by_key(|l| l.tool);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{build, preview, Part, Preview};
    use crate::post::carvera;
    use crate::project::{OriginZ, PassDirection, Pattern, Project, Task};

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
                "said": format!("\"{BIT}\" must stick out 4 to 45 mm."),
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
        assert!((s.least.unwrap() - reach).abs() < 0.01, "{s:?} {reach}");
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
            format!("\"{BIT}\" must stick out 3.5 mm to keep the holder off the stock, but it is 13 mm long and the holder grips at least 10 mm.")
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
            [format!("\"{BIT}\" is too short for the holder: it is 13 mm long and the holder grips at least 13 mm.")]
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
            [format!("\"{BIT}\" must stick out at least 3.5 mm to keep the holder off the stock, and at most 3 mm for the Carvera Air to lift it 5 mm above the stock.")]
        );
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
            format!("The holder of \"{BIT}\" cannot get low enough for it to reach 2.5 mm below the top of the stock: at the bottom of the Carvera Air's Z travel it must stick out 54.5 mm, but it is 45 mm long and the holder grips at least 10 mm.")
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
            format!("With Z fully up the holder is 3 mm above the stock, too low for the Carvera Air to lift \"{BIT}\" 5 mm above the stock.")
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
        let message = format!("\"{BIT}\" must stick out 6 mm to keep the holder off the stock, but it is 15 mm long and the holder grips at least 10 mm.");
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
            Some(format!("\"{BIT}\" is too short for the holder: it is 13 mm long and the holder grips at least 13 mm.").as_str())
        );
        // The holder Z fully up under the highest the tool goes, and a least
        // asked: why is the room, not a length below nothing.
        let mut machine = p.machine.clone();
        machine.holder_above_bed = Some(19.5);
        let room = Bounds { least: Some((3.5, Why::Holder)), most: Some((-3.5, Cap::Room { high: 5.0 })) };
        assert_eq!(
            fault(&room, &bit, &machine, 18.0, "stock").as_deref(),
            Some(format!("With Z fully up the holder is 1.5 mm above the stock, too low for the Carvera Air to lift \"{BIT}\" 5 mm above the stock.").as_str())
        );
        // Built: the heights alone show it, and the file is refused.
        let mut p = pocket(2.5);
        p.machine.holder_above_bed = Some(140.0);
        p.machine.min_grip = Some(13.0);
        p.tools[0].length = Some(13.0);
        assert_eq!(
            build(&p, "j", Part::Pocket).unwrap_err(),
            [format!("\"{BIT}\" is too short for the holder: it is 13 mm long and the holder grips at least 13 mm.")]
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
            [&format!("\"{BIT}\" must stick out 6 mm to keep the holder off the stock, but it is 15 mm long and the holder grips at least 10 mm.")]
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
