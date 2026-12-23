//! Whether a file on the axis is one the Controller would set up and the
//! machine could cut.

use super::said;
use crate::gcode::Interpreted;
use crate::project::Machine;

/// Why a file on the axis, `read` back with its zero at `zero`, is none the
/// Controller would set up and the machine could cut, in words: it cuts
/// nothing, or it goes further from its zero than the machine travels. The
/// Controller sends nothing before such a file, the Z probe neither. X0 is a
/// place on the machine here, not on the material, so how far the file spans
/// does not tell it. `name` is what the file cuts.
pub(crate) fn past_the_machine(read: &Interpreted, zero: [f64; 3], machine: &Machine, name: &str) -> Option<String> {
    if read.segments.iter().all(|s| s.rapid) {
        return Some(format!("Internal error: the {name} on the 4th axis puts a tool in and cuts nothing."));
    }
    [(0, "X from the Controller's point by the headstock"), (1, "Y from the 4th axis")].into_iter().find_map(|(k, along)| {
        let furthest = read.segments.iter().flat_map(|s| [s.from[k], s.to[k]]).map(|v| (v - zero[k]).abs()).fold(0.0, f64::max);
        (furthest > machine.travel[k] + 1e-6).then(|| {
            format!(
                "The {name} goes to {} mm in {along}, further than the {} can travel ({} mm).",
                said(furthest.ceil()),
                machine.name,
                said(machine.travel[k])
            )
        })
    })
}
