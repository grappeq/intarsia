//! What stands over a bit on the 4th axis. The Carvera Air's spindle: below its
//! wide housing a narrow round shaft stands out and ends in the collet, and the
//! tool comes out of that. The collet is what the machine calls its holder
//! (`holderDiameter` wide, its flat bottom `holderHeight` below the housing's
//! underside), and the housing what it calls its spindle. How far that reaches
//! to each side has a default (`crate::stick_out::housing_side`), and so has the
//! collet ([`collet`]).
//!
//! The collet is kept off a wall of what holds the bar at any height, as the
//! tool is ([`super::wall`]). The housing may stand over a chuck or a
//! tailstock, where it is higher than that by what is kept
//! ([`crate::stick_out::OnAxis`]).

use crate::project::Machine;

/// How wide the Carvera Air's collet is, with what is round it, and how far its
/// flat bottom stands below the housing's underside, mm. Measured on one
/// machine.
pub const COLLET_DIAMETER: f64 = 16.0;
pub const COLLET_HEIGHT: f64 = 20.0;

/// How wide the collet over a bit is and how far it stands out below the
/// housing, mm, as a bar on the axis is held against them: each as `machine`
/// has it, and the Carvera Air's where it is not typed.
///
/// For the 4th axis alone. On the bed a collet that is not typed is not known:
/// no stick-out is worked out from it there
/// ([`crate::project::Machine::holding_known`]).
pub fn collet(machine: &Machine) -> [f64; 2] {
    [machine.holder_diameter.unwrap_or(COLLET_DIAMETER), machine.holder_height.unwrap_or(COLLET_HEIGHT)]
}
