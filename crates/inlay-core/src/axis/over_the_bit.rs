//! What stands over a bit on the 4th axis, and which of its sizes are to be
//! typed. The owner's spindle: below its wide housing a narrow round shaft
//! stands out and ends in the collet, and the tool comes out of that. The
//! collet is what the machine calls its holder (`holderDiameter` wide, its
//! flat bottom `holderHeight` below the housing's underside), and the housing
//! what it calls its spindle (`spindleDiameter` wide).
//!
//! The collet is kept off a wall of what holds the bar at any height, as the
//! tool is ([`super::wall`]). The housing may stand over a chuck or a
//! tailstock, where it is higher than that by what is kept
//! ([`crate::stick_out::OnAxis`]). A housing whose sizes are not known could
//! pass over a jaw unseen, so that no step cuts without them.

use super::HOLDER;
use crate::project::Machine;

/// What refuses a step that cuts on the axis where how far the collet stands
/// out below the housing is not typed: the machine's `holderHeight`.
pub const COLLET_STANDS_OUT: &str = "How far the collet's flat bottom stands below the underside of the spindle's housing is not known: measure it and type it in the machine's settings. No step is cut on the axis without it.";

/// What refuses a step that cuts on the axis where how wide the housing is
/// is not typed: the machine's `spindleDiameter`.
pub const HOUSING: &str = "How wide the spindle's housing is, twice the furthest its underside reaches sideways from the tool's middle, is not known: measure it and type it in the machine's settings. No step is cut on the axis without it.";

/// The first size of what stands over a bit that is not typed, in words.
pub(crate) fn unsaid(machine: &Machine) -> Option<&'static str> {
    let sizes = [(machine.holder_diameter, HOLDER), (machine.holder_height, COLLET_STANDS_OUT), (machine.spindle_diameter, HOUSING)];
    sizes.into_iter().find_map(|(size, why)| size.is_none().then_some(why))
}
