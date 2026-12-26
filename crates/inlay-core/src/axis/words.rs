//! What a file of a bar on the 4th axis says in words: its header, and what
//! is to be done before it is run.
//!
//! The Controller sets Y0 and Z0 on the axis and X0 by the headstock, and
//! only where the operator asks it to: nothing in the file can tell whether
//! that was done. So the file says it, in its header and among the lines
//! before a run ([`BEFORE_RUN`]), the Z probe first, as it alone keeps the
//! cuts from being made at the height the last job left.
//!
//! The Controller takes a file for the 4th axis by an A word outside a
//! comment. Every line here is written as one comment, and holds only
//! characters [`crate::post::carvera::comment_line`] keeps, so that it is
//! read in the file as it stands here.

use super::{far_end, module_of, said, step_angles, Bar, BarShape, Module};
use crate::project::Project;

/// Before a run: the Controller's Z probe, which is off until it is ticked.
pub const TICK_Z_PROBE: &str = "Tick the Z probe in the Controller: it touches the module and puts Z0 on the axis.";
/// Before a run: the Controller's soft limits, which are off as the machine is
/// shipped: a bit that sticks out too far or too little is the machine's to stop.
pub const SOFT_LIMITS: &str = "Switch on Soft Limits in the Controller: the machine then stops before a height it cannot reach.";
/// Before a run: the Controller's origin, which puts X0 by the headstock and
/// Y0 on the axis.
pub const TYPE_ORIGIN: &str = "Set the origin for the 4th axis in the Controller with 0 and 0 typed: it opens with those of the last job.";
/// Before a run: a levelling grid the machine kept.
pub const CLEAR_LEVELLING: &str = "Clear any levelling kept in the machine.";
/// Before a run: A0, as the bar is held.
pub const SET_A0: &str = "Have A0 set with the bar as it first lay, the face first up level.";
/// [`SET_A0`] of a round bar, which has no face.
pub const SET_A0_ROUND: &str = "Have A0 set with the bar as it first lay.";
/// Before a run of a file that does not begin at the list's first step that
/// cuts: its cuts meet the earlier ones only with A0 where it was.
pub const KEEP_A0: &str = "Leave A0 where it was for the cuts before: the bar not taken out, A0 not set again.";

/// Before a run: where the spindle is to be, since no file steers what the
/// machine does before its first line, nor a homing.
pub const SPINDLE_AT_BACK: &str = "Have the spindle at the back, behind the module, before the run starts and before the machine is homed or reset.";
/// Before a run: why, and what the file's own first move asks.
pub const STRAIGHT_BACK: &str = "From elsewhere those go in a slant, and the file first goes straight back: clear only from beside the bar out of the jaws.";

/// Before a run of a file that calls the angle of a wound bar back within one turn
/// ([`crate::gcode::CALL_BACK`]): what the machine has to run for it.
pub const NEWER_FIRMWARE: &str = "Have the community firmware 2.2.0c or later on the machine: an older one takes the turns of this file otherwise.";

/// What is to be done before any file on the axis is run, in its order: where
/// the spindle is to be comes last, since all of the others may move it. Of a
/// round bar [`SET_A0_ROUND`] stands for [`SET_A0`].
pub const BEFORE_RUN: [&str; 7] = [TICK_Z_PROBE, SOFT_LIMITS, TYPE_ORIGIN, CLEAR_LEVELLING, SET_A0, SPINDLE_AT_BACK, STRAIGHT_BACK];

/// The line of the header that those stand under.
const IN_THIS_ORDER: &str = "Before a run, in this order";

/// Why there is no file of steps that find nothing to cut: it would hold no
/// A, and the Controller would run it as a flat job and probe Z on the bar.
pub const NOTHING_TO_RUN: &str = "None of its steps finds anything to cut: there is no file to run.";

/// What is to be done before the file is run that holds the steps at
/// `places` in the list, in its order.
pub(crate) fn before_run(project: &Project, places: &[usize]) -> Vec<String> {
    let kept = places.first().is_some_and(|&at| !is_first_cut(project, at));
    let round = project.base.held.bar().is_some_and(|bar| bar.shape == BarShape::Round);
    let held = BEFORE_RUN.into_iter().map(|line| if round && line == SET_A0 { SET_A0_ROUND } else { line });
    held.chain(kept.then_some(KEEP_A0)).map(str::to_string).collect()
}

/// Whether step `index` is the first of the list that cuts, those
/// suppressed left out.
pub(crate) fn is_first_cut(project: &Project, index: usize) -> bool {
    project.steps.iter().position(|step| step.task.cuts() && !project.is_suppressed(step)) == Some(index)
}

/// Whether `line` is one of those of [`before_run`].
pub(crate) fn is_before_run(line: &str) -> bool {
    line == KEEP_A0 || line == SET_A0_ROUND || line == NEWER_FIRMWARE || BEFORE_RUN.contains(&line)
}

/// `lines` with those of [`before_run`] put first, all else in its order.
/// The lines of a file on the bed are as they were.
pub(crate) fn before_run_first(lines: Vec<String>) -> Vec<String> {
    let (mut first, rest): (Vec<String>, Vec<String>) = lines.into_iter().partition(|line| is_before_run(line));
    first.extend(rest);
    first
}

/// What is to be done before the file `gcode` is run, of `lines`: [`before_run_first`],
/// and before all of them [`NEWER_FIRMWARE`] where the text itself asks it.
pub(crate) fn before_run_of(gcode: &str, lines: Vec<String>) -> Vec<String> {
    let mut lines = before_run_first(lines);
    if needs_firmware(gcode) {
        lines.insert(0, NEWER_FIRMWARE.to_string());
    }
    lines
}

/// Whether a line of the file asks for [`NEWER_FIRMWARE`].
fn needs_firmware(gcode: &str) -> bool {
    gcode.lines().any(crate::gcode::call_back_line)
}

/// The file `gcode` with [`NEWER_FIRMWARE`] in its header, first of what is to be done
/// before a run, where a line of it asks that; and by how many lines the header grew.
pub(crate) fn with_firmware(gcode: String) -> (String, usize) {
    if !needs_firmware(&gcode) {
        return (gcode, 0);
    }
    let heading = crate::post::carvera::comment_line(IN_THIS_ORDER);
    let under = gcode.lines().position(|line| line == heading).map(|at| at + 1);
    // Every header on the axis has the heading: without it, where the header ends.
    let at = under.or_else(|| gcode.lines().position(|line| !line.starts_with('('))).unwrap_or(0);
    let mut lines: Vec<&str> = gcode.lines().collect();
    let line = crate::post::carvera::comment_line(NEWER_FIRMWARE);
    lines.insert(at, &line);
    (lines.join("\n") + "\n", 1)
}

/// How every line begins that asks for a spoilboard under the stock, of
/// whatever kind of step cuts to its bottom or past it.
pub(crate) const SPOILBOARD: &str = "Put a spoilboard under ";

/// Said of a cut that goes to the bottom of a bar or past it, in the place of
/// a spoilboard under it: nothing goes under one held in a chuck.
pub const INTO_AIR: &str = "This cut comes out into air under the bar: what it frees is loose once it is through.";

/// What a step of `project` says before a run, `lines`, with what is not true
/// of a bar on the axis put right: where a spoilboard is asked for first,
/// [`INTO_AIR`] once, and nothing where it is asked for again. The lines of a
/// file on the bed are as they were.
pub(crate) fn true_of_the_bar(project: &Project, mut lines: Vec<String>) -> Vec<String> {
    if !project.base.held.on_axis() {
        return lines;
    }
    if let Some(first) = lines.iter().position(|line| line.starts_with(SPOILBOARD)) {
        lines[first] = INTO_AIR.to_string();
        lines.retain(|line| !line.starts_with(SPOILBOARD));
    }
    lines
}

/// The lines of the header of the file that holds the steps at `places` in
/// the list, after its tools. Empty for a project on the bed.
pub(crate) fn header(project: &Project, places: &[usize]) -> Vec<String> {
    let Some(bar) = project.base.held.bar() else {
        return Vec::new();
    };
    let mut lines = vec![
        "X0 at the Controller point by the headstock, Y0 and Z0 on the axis".to_string(),
        match bar.shape {
            BarShape::Rectangular => "For the 4th axis. A0 is the bar as it first lay, the face first up level",
            BarShape::Round => "For the 4th axis. A0 is the bar as it first lay",
        }
        .to_string(),
    ];
    lines.extend(of_the_bar(bar, crate::views::size_of(project), far_end::in_two_chucks(project)));
    lines.extend(of_the_sides(project, places));
    lines.push(IN_THIS_ORDER.to_string());
    lines.extend(before_run(project, places));
    lines
}

/// The bar `long` by `wide` by `thick` as it first lay, and how it is held,
/// in a chuck at each end where `two_chucks`.
fn of_the_bar(bar: &Bar, [long, wide, thick]: [f64; 3], two_chucks: bool) -> Vec<String> {
    let mut lines = vec![match bar.shape {
        BarShape::Rectangular => format!("Bar: rectangular, {} mm long, {} wide, {} thick", said(long), said(wide), said(thick)),
        BarShape::Round => format!("Bar: round, {} mm long, {} across", said(long), said(thick)),
    }];
    // A step is refused, and gives no file, while either is not said.
    let far = bar.in_far_chuck.filter(|_| two_chucks);
    if let (Some(held), Some(far)) = (bar.in_chuck, far) {
        lines.push(format!("{} mm of it in the chuck, {} mm of it in the second chuck, {} mm between the jaws", said(held), said(far), said(long - held - far)));
    } else if let Some(held) = bar.in_chuck {
        lines.push(format!("{} mm of it in the chuck, {} mm out of the jaws", said(held), said(long - held)));
    }
    lines
}

/// Each side the steps at `places` are cut from, once, with the bar's angle,
/// and the A the file says where the machine's sign makes that another.
fn of_the_sides(project: &Project, places: &[usize]) -> Vec<String> {
    let numbers = crate::turn::side_numbers(project);
    let angles = step_angles(project).unwrap_or_default();
    let Module { a_sign, .. } = module_of(project);
    let mut told: Vec<usize> = Vec::new();
    let mut lines = Vec::new();
    for &at in places {
        let (Some(&number), Some(step)) = (numbers.get(at), angles.get(at)) else {
            continue;
        };
        if told.contains(&number) {
            continue;
        }
        told.push(number);
        let degrees = step.angle.degrees();
        let side = crate::heights::capital(&crate::turn::side_name(number));
        let a = if a_sign < 0 && degrees != 0.0 { format!(", A-{} in this file", said(degrees)) } else { String::new() };
        lines.push(format!("{side}: the bar at {} degrees{a}", said(degrees)));
    }
    lines
}
