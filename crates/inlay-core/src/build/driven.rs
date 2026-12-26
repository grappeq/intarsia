//! What drives the bar where a step cuts it. The chuck turns it at its low end, and
//! holds it there while it stands: past a neck that a step above left, the neck alone
//! does. Asked of the moves of the step's own file, whatever it cuts: a part's
//! shapes, drawn ones, a facing or a profile.
//!
//! - **Past the slot of a parting off** the step is refused. One that cut the bar
//!   right through leaves nothing to drive it: that is refused before there is a file
//!   (`turning_tasks::parted_off`).
//! - **Past the neck a lathe profile leaves** at a held far end it is said how thick
//!   that is, and no more: it may have been set thick for this.

use super::lathe::far_neck;
use super::turning_tasks::{part_of, SAME_PLACE};
use super::{num, Built};
use crate::project::{Project, Task};

/// The file `built` of step `index`, with what is to be said of it, or why it is not
/// given.
pub(super) fn checked(project: &Project, index: usize, mut built: Built) -> Result<Built, Vec<String>> {
    let above = || project.steps[..index].iter().filter(|above| !project.is_suppressed(above));
    if !above().any(|above| above.task.cuts_while_turning()) {
        return Ok(built);
    }
    let reaches = furthest_cut(&built);
    let past = |x: f64| reaches > x + SAME_PLACE;
    let parted = above().find_map(|above| match &above.task {
        Task::PartOff(off) => part_of(project, off.model).filter(|part| past(part.bounds()[0])).map(|_| above),
        _ => None,
    });
    if let Some(parted) = parted {
        return Err(vec![format!("\"{}\" above leaves only a neck to drive the bar past its slot, and this step cuts there: move this step above it.", parted.name)]);
    }
    for above in above() {
        let Task::Lathe(lathe) = &above.task else { continue };
        let Some(neck) = far_neck(project, lathe).filter(|neck| past(neck.to)) else { continue };
        built.warnings.push(format!("This step cuts past the neck that \"{}\" above leaves, {} mm thick at {} mm from the bar's end in the chuck: only that neck drives the bar there. Move this step above it.", above.name, num(neck.across), super::lathe::hundredth(neck.from)));
    }
    Ok(built)
}

/// How far along the bar an edge of a tool comes on a cut of the file.
fn furthest_cut(built: &Built) -> f64 {
    let radius = |number: u32| built.program.tools.iter().find(|tool| tool.number == number).map_or(0.0, |tool| tool.tool.diameter / 2.0);
    let cuts = built.interpreted.segments.iter().filter(|s| !s.rapid);
    cuts.map(|s| s.from[0].max(s.to[0]) + radius(s.tool)).fold(f64::NEG_INFINITY, f64::max)
}
