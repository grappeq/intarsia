//! What refuses the moves of a file for what holds a bar on the 4th axis and
//! for how far its bits must stick out: the one check that a step's file goes
//! through ([`super::finish`]), and that is asked before there is a file how
//! deep a bit reaches along the bar ([`crate::axis::reach`]).

use crate::axis::Places;
use crate::gcode::Interpreted;
use crate::project::Machine;
use crate::stick_out::{of_heights, OnAxis, StickOut, Thick};
use crate::toolpath::ProgramTool;

/// How far each of `tools` must stick out in the file `gcode`, read back as
/// `read`, cut on a board `thickness` thick (`blank`: one of its own, not the
/// stock), and what that hangs on on the axis: put in the file's header. Why
/// there is no such file, in words, where a tool comes too near one of `places`
/// or no seating of a bit works.
pub(crate) fn kept_off(
    gcode: &mut String,
    read: &Interpreted,
    tools: &[ProgramTool],
    machine: &Machine,
    thickness: f64,
    blank: bool,
    places: Option<&Places>,
) -> Result<(Vec<StickOut>, Option<OnAxis>), Vec<String>> {
    // The moves over the bar, to the back and out from there, are held to all
    // that every other move is.
    let crossed = places.map_or_else(Vec::new, |places| places.crossed(&read.crossings));
    let moves = read.segments.iter().chain(&crossed);
    let too_near = places.map_or_else(Vec::new, |places| places.too_near(moves.clone(), tools));
    if !too_near.is_empty() {
        return Err(too_near);
    }
    let mut on_axis = None;
    if let Some(places) = places {
        on_axis.insert(OnAxis::of(places)).keep_off(places, moves, tools, machine)?;
    }
    let thick = Thick { whole: thickness, from: &[] };
    let stick_out = of_heights(gcode, machine, tools, read, thick, blank, on_axis.as_ref())?;
    Ok((stick_out, on_axis))
}
