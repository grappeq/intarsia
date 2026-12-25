//! A bar, or a chuck that turns with it, that would hit the bed.
//!
//! No setting says how far the axis stands over the bed, but two say it
//! between them: how far the holder's underside is over the bed with Z fully
//! up (`machine.holderAboveBed`), and how far over the axis (`axisBelowTop`).
//! Both are measured to the same spot, so that the one less the other is it.
//! Neither has a default: with either missing nothing is known, and nothing
//! is asked.
//!
//! What turns is the bar, the chuck, and a second chuck wherever the machine
//! has one: a bar not held in it is refused before this is asked
//! ([`super::far_end::unsaid`]). The widest of them is held
//! against the bed. A chuck reaches as far as its jaws' furthest corner on this
//! bar where they are typed and that is further than what is typed of the
//! chuck. A tailstock does not turn.

use super::{module_of, said, set_on, sweeps_with, swept, FarEnd, Widest, JAWS, SECOND_JAWS};
use crate::heights::capital;
use crate::project::Project;

/// Why no step is cut on the bar of `project`, in words, where the widest
/// of what turns reaches as far from the axis as the bed is. None on the bed,
/// where all of it turns clear, and where either height is not typed.
pub(super) fn hits_the_bed(project: &Project) -> Option<String> {
    let module = module_of(project);
    let jaws = set_on(project);
    let second = (module.far_end == FarEnd::Chuck).then_some((Widest::SecondChuck, sweeps_with(jaws.as_ref(), module.far_chuck_diameter)));
    let (what, reaches) = Widest::of(swept::of(project)?, sweeps_with(jaws.as_ref(), module.chuck_diameter), second);
    let (over_bed, over_axis) = (project.machine.holder_above_bed?, module.axis_below_top?);
    let stands = over_bed - over_axis;
    if reaches < stands - super::refused::SAME {
        return None;
    }
    let heights = format!("with Z fully up the flat bottom of the collet is {} mm over the bed and {} mm over the axis", said(over_bed), said(over_axis));
    Some(if stands <= 0.0 {
        format!("The machine's settings put the 4th axis no higher than the bed: {heights}. Measure both again.")
    } else {
        let hits = match what {
            Widest::Chuck => format!("{} would hit the bed as they turn: they reach", capital(JAWS)),
            Widest::SecondChuck => format!("{} would hit the bed as they turn: they reach", capital(SECOND_JAWS)),
            Widest::Bar | Widest::Tailstock => "The bar would hit the bed as it turns: it reaches".to_string(),
        };
        format!(
            "{hits} {} mm from the 4th axis, which stands {} mm over the bed by the machine's settings: {heights}.",
            said((reaches * 100.0 - 1e-6).ceil() / 100.0),
            said(stands)
        )
    })
}
