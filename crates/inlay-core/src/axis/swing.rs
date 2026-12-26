//! A bar that sweeps more, as it turns, than the 4th axis is said to take:
//! said, and built all the same.
//!
//! The maker publishes 92 mm across for the Carvera Air's module and not what
//! that bounds, so it is held against the widest it can mean, the circle the
//! bar sweeps, and refuses nothing: the owner goes on at their own measure.
//! What keeps the tool, its holder and the spindle off the bar as it turns is
//! asked elsewhere, of how far each bit sticks out (`crate::stick_out`).
//! Nothing asks whether the bar or a chuck's jaws clear the bed as they turn: how
//! high the axis stands over it is not known.

use super::{module_of, said, swept};
use crate::project::Project;

/// What is said of the bar of `project` where the circle it sweeps is wider
/// than the module's `widest_bar`: how wide each is, in one line. None on the
/// bed, with no drawing to say how deep the bar is, and for a bar within it.
pub fn swing_warning(project: &Project) -> Option<String> {
    project.design.as_ref()?;
    let across = 2.0 * swept::of(project)?;
    let widest = module_of(project).widest_bar;
    if across <= widest + super::refused::SAME {
        return None;
    }
    // To a tenth, but never so that it is said to be no more than the limit.
    let tenth = (across * 10.0).round() / 10.0;
    let (sweeps, widest) = (said(if tenth > widest { tenth } else { across }), said(widest));
    Some(if project.machine.axis.is_some_and(|axis| axis.widest_bar.is_some()) {
        format!("The bar sweeps {sweeps} mm across as it turns, and the machine's settings give the 4th axis {widest} mm. Go on at your own measure.")
    } else {
        format!("The bar sweeps {sweeps} mm across as it turns, and the 4th axis is said to take {widest} mm: what that bounds is not published. Go on at your own measure.")
    })
}
