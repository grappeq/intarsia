//! What refuses a thread on the bar for its cutter or its numbers, and what is said of its peg.

use super::super::thread::article;
use super::super::turning_tasks::up;
use super::super::{checked_tool, num};
use super::numbers::Numbers;
use super::BarThread;
use crate::project::{Project, Task};
use crate::screws::{Screw, Thin, FLANKS, WIDEST_TIP};
use crate::tools::{Tool, ToolKind};

/// What the step cuts with.
pub(super) const WHAT: &str = "a V cutter of 60° or a sharper one";
pub(super) const NO_PEG: &str = "No peg is picked: pick the peg the thread goes on, or type from where to where it goes.";

/// To a hundredth, down.
pub(super) fn down(value: f64) -> String {
    num((value * 100.0 + 1e-6).floor() / 100.0)
}

/// What a thickness of a part or of the bar comes out off by counts for nothing under this, mm: a part's
/// places are held no finer than a few millionths, and 6 mm may come out a hair over or under.
const HAIR: f64 = 0.001;

/// How thick something stands, to a hundredth: up, and never under what it is by more than a [`HAIR`].
pub(super) fn thickness(value: f64) -> String {
    up(value - HAIR)
}

/// The same, down, and never over it by more.
pub(super) fn thickness_down(value: f64) -> String {
    down(value + HAIR)
}

/// The greatest hundredth that is under a value, and 0 where that would be less.
fn under(value: f64) -> f64 {
    (((value * 100.0 - 1e-6).ceil() - 1.0) / 100.0).max(0.0)
}

/// "an M6 thread".
pub(super) fn named(screw: &Screw, what: &str) -> String {
    let name = screw.thread.short_name();
    format!("{} {name} {what}", article(&name))
}

/// "an M6 thread", or that it is the one drawn.
fn the_thread(numbers: &Numbers) -> String {
    numbers.screw.as_ref().map_or("the drawn thread".to_string(), |screw| named(screw, "thread"))
}

/// How wide the flat at a V's tip is, mm.
pub(super) fn tip_of(tool: &Tool) -> f64 {
    tool.tip_diameter.unwrap_or(0.0)
}

/// What refuses the step's cutter, and the V where it is one.
fn cutter<'a>(project: &'a Project, task: &BarThread, errors: &mut Vec<String>) -> Option<&'a Tool> {
    let id = task.tool_id.as_deref();
    let why = project.tools.iter().find(|tool| Some(tool.id.as_str()) == id).and_then(|tool| {
        let [kind, why] = match tool.kind {
            ToolKind::ThreadMill => ["a thread mill", "which cuts threads that stand upright"],
            ToolKind::FlatEnd => ["a flat end mill", "whose sides stand upright and leave no flanks of 60°"],
            ToolKind::BallEnd => ["a ball end mill", "which leaves a round groove and no flanks of 60°"],
            _ => return None,
        };
        Some(format!("\"{}\" is {kind}, {why}: on the bar a thread takes {WHAT}.", tool.name))
    });
    if let Some(why) = why {
        errors.push(why);
        return None;
    }
    let tool = checked_tool(project, &Task::BarThread(task.clone()), id, ToolKind::VBit, WHAT, errors)?;
    // As the cutter's shape is taken everywhere: one with no angle is of 90°.
    let angle = tool.tip_angle.unwrap_or(90.0);
    if angle > FLANKS + 1e-9 {
        errors.push(format!("\"{}\" is a V of {}°, and the flanks of a thread stand at 60°: it would cut them away. On the bar a thread takes {WHAT}.", tool.name, num(angle)));
    }
    errors.extend(tip_too_wide(tool, task.pitch).filter(|_| task.drawn.is_none()));
    Some(tool)
}

/// What refuses a tip so wide that a nut would not go on a thread of a pitch.
pub(super) fn tip_too_wide(tool: &Tool, pitch: f64) -> Option<String> {
    let tip = tip_of(tool);
    (tip > WIDEST_TIP * pitch + 1e-9).then(|| format!("The tip of \"{}\" is {} mm wide, and a thread with a pitch of {} mm takes one of {} mm at the most: the finest pitch it cuts is {} mm.", tool.name, num(tip), num(pitch), down(WIDEST_TIP * pitch), up(tip / WIDEST_TIP)))
}

/// What refuses the step by its settings alone, and its cutter where nothing does. Of a drawn thread
/// that is the cutter: its numbers are not known without the part.
pub(super) fn checked<'a>(project: &'a Project, task: &BarThread) -> Result<&'a Tool, Vec<String>> {
    let (mut errors, screw) = (Vec::new(), task.screw());
    let tool = cutter(project, task, &mut errors);
    if task.drawn.is_some() {
        return tool.filter(|_| errors.is_empty()).ok_or(errors);
    }
    if task.from.is_none() || task.to.is_none() {
        errors.push(NO_PEG.to_string());
    }
    if screw.root() <= 0.0 {
        errors.push(format!("Cut that thin, {} leaves nothing of the peg: its root would be {} mm thick.", named(&screw, "thread"), down(screw.root())));
    }
    tool.filter(|_| errors.is_empty()).ok_or(errors)
}

/// What refuses a peg so thick across, by the thread's numbers.
pub(super) fn peg_refused(numbers: &Numbers, peg: f64) -> Option<String> {
    let Some(screw) = &numbers.screw else { return drawn_refused(numbers, peg) };
    let thread = named(screw, "thread");
    if peg <= screw.root() {
        return Some(format!("The peg is {} mm thick, and the root of {thread} is {}: there is nothing to cut.", thickness_down(peg), up(screw.root())));
    }
    let none_from = screw.no_crest_from();
    if peg < none_from {
        return None;
    }
    let (is, thinner) = (thickness(peg), screw.thinner);
    // How much thinner it may be cut on this peg: less than brings the two together.
    let may = none_from + thinner - peg;
    if thinner > 0.0 && may > 0.0 {
        return Some(format!("The peg is {is} mm thick, and {thread} cut {} mm thinner leaves no crest between two turns on it. \"Thinner by\" may be {} mm at the most for this peg.", num(thinner), num(under(may))));
    }
    let cut = if thinner > 0.0 { format!(" cut {} mm thinner", num(thinner)) } else { String::new() };
    // No thicker than a bought screw is, nor than leaves a crest: under the place that is said.
    let most = screw.largest().min(under(none_from - HAIR));
    Some(format!("The peg is {is} mm thick: {thread}{cut} leaves no crest between two turns from {} mm on. It takes a peg of {} mm at the most.", thickness(none_from), down(most)))
}

/// What refuses a drawn thread so thick across at its crest for how much thinner it is to be cut.
fn drawn_refused(numbers: &Numbers, crest: f64) -> Option<String> {
    let (root, thinner) = (numbers.root, 2.0 * numbers.nearer);
    if root <= 0.0 {
        return Some(format!("Cut that thin, the drawn thread leaves nothing of the part: its root would be {} mm thick.", down(root)));
    }
    if crest <= root {
        return Some(format!("The drawn thread is {} mm thick, and its root would be {}: there is nothing to cut.", thickness_down(crest), thickness(root)));
    }
    // One drawn with a sharp crest has none to lose, and is cut as it is drawn.
    let most = numbers.across_where(numbers.pitch) + thinner - crest;
    (thinner > 0.0 && thinner >= most).then(|| format!("Cut that thin, the drawn thread leaves no crest between two turns. It may be cut {} mm thinner at the most.", num(under(most))))
}

/// What refuses a tip that is too wide for the groove as shallow as it is in a peg so thick across.
pub(super) fn tip_refused(numbers: &Numbers, tool: &Tool, peg: f64) -> String {
    let Some(screw) = &numbers.screw else {
        return format!("The groove of the drawn thread is {} mm wide at its crest: the tip of \"{}\", {} mm wide, does not go into it. Take a V with a narrower tip.", up(numbers.wide_at(peg)), tool.name, num(tip_of(tool)));
    };
    format!("The peg is {} mm thick, and the groove of {} is {} mm wide at its skin: the tip of \"{}\", {} mm wide, does not go into it. Take a V with a narrower tip.", thickness_down(peg), named(screw, "thread"), up(screw.wide_at(peg)), tool.name, num(tip_of(tool)))
}

/// What is said of a peg so thick across that is cut, whatever the fit.
pub(super) fn of_the_peg(screw: &Screw, peg: f64) -> Option<String> {
    let a_screw = named(screw, "screw");
    if screw.over(peg).is_some() {
        return Some(format!("The peg is {} mm thick, and {a_screw} is {} at the most: a nut may not go on. Draw it thinner.", thickness(peg), down(screw.largest())));
    }
    let Thin { held, least_held } = screw.under(peg)?;
    let least = up(screw.least());
    if held <= 0.0 {
        return Some(format!("The peg is {} mm thick, and {a_screw} is {least} at the least: a nut may hold nothing on it. Draw it thicker.", thickness_down(peg)));
    }
    let share = |held: f64| num((held * 100.0).floor());
    Some(format!("The peg is {} mm thick, and {a_screw} is {least} at the least: a nut may hold on {} % of the thread's height, and holds on {} % of that screw's. Draw it thicker.", thickness_down(peg), share(held), share(least_held)))
}

/// What is said of a root that stays higher than the thread's own: so far from the axis.
pub(super) fn of_the_root(numbers: &Numbers, tool: &Tool, root: f64) -> Option<String> {
    let by = root - numbers.root / 2.0;
    // Under a hundredth it is what a cut along a steep thread is wider than the V.
    (by >= 0.01).then(|| format!("The root stays {} mm high: the tip of \"{}\" is {} mm wide, and the root of {} is {}.", up(by), tool.name, num(tip_of(tool)), the_thread(numbers), down(numbers.wide_at_root)))
}

#[cfg(test)]
mod tests {
    use super::{thickness, thickness_down};

    #[test]
    fn a_hair_counts_for_nothing() {
        for (value, up, down) in [(6.0, "6", "6"), (6.0000004, "6", "6"), (5.9999996, "6", "6"), (6.0009, "6", "6"), (6.0012, "6.01", "6"), (5.9988, "6", "5.99"), (10.00001, "10", "10")] {
            assert_eq!((thickness(value).as_str(), thickness_down(value).as_str()), (up, down), "{value}");
        }
    }

    /// Never under what it is by more than that hair.
    #[test]
    fn what_still_stands_is_not_said_thinner() {
        for k in 0..5000 {
            let value = 5.9 + f64::from(k) * 0.000_037;
            let said: f64 = thickness(value).parse().unwrap();
            assert!(said > value - 0.001_001 && said < value + 0.0091, "{value} {said}");
        }
    }
}
