//! The bar on the 4th axis: what the project file holds of it, read and
//! refused, and what is refused of a step.

use super::*;
use crate::project::{Project, Step, Task};
use crate::turn::tests::{board, pocket, step};
use crate::turn::Turn;

mod a_word;
mod air;
mod as_written;
mod clearance;
mod controllers_a;
mod directions;
mod engraved;
pub(crate) mod file;
mod from_the_axis;
mod holder;
mod in_the_jaws;
mod in_the_jaws_shank;
mod joined;
mod large_part;
mod lock;
mod module;
mod near_a_place;
mod no_a;
pub(crate) mod no_walls;
mod other_steps;
mod over_bed;
mod over_bed_chucks;
mod part_way;
mod past_machine;
mod places;
mod rapids;
mod rapids_drawn;
mod rapids_joined;
mod rapids_said;
mod rapids_tied;
pub(crate) mod round;
mod round_edge;
mod round_places;
mod round_tabs;
pub(crate) mod run;
mod says_its_angle;
mod second_chuck;
mod second_chuck_contradicted;
mod second_chuck_held;
mod second_chuck_holder;
mod second_chuck_mirrored;
mod second_chuck_not_held;
mod second_chuck_read;
pub(crate) mod slant;
mod slant_beside;
mod slant_file;
mod slant_hangs_out;
mod slant_holder;
mod slant_kept;
pub(crate) mod slant_list;
mod slant_past_back;
mod slant_moved;
mod slant_holes;
mod slant_in_the_way;
mod slant_shank_in_the_way;
mod slant_third_in_the_way;
mod slant_tied;
mod slant_tied_bar;
mod slant_tied_checked;
mod slant_tied_stock;
mod slant_wholly_out;
mod steps;
mod stick_out;
mod swing;
mod threaded;
mod wall;
mod wall_facing;
mod wall_far_end;
mod wall_holder;
mod words;

/// A turn to an angle, as a step.
fn to(id: &str, degrees: f64) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::to(degrees).unwrap()))
}

/// The test board, 60 long, 40 deep and 6 thick, as a bar on the axis with
/// 15 mm of it in the chuck.
fn bar(steps: Vec<Step>) -> Project {
    let mut p = board(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(15.0), ..Bar::default() });
    p
}

/// `p` with the one size of the module that has no default typed, and the
/// holder's diameter: without either no step that cuts is built on the axis.
/// The axis is far enough down for the bits of these tests to be lifted over
/// the tailstock and the largest bar, and the holder is no wider than they
/// are, so that on bars this short it is the bit that comes first to a wall.
fn sized(mut p: Project) -> Project {
    p.machine.axis = Some(MachineAxis { axis_below_top: Some(120.0), ..MachineAxis::default() });
    p.machine.holder_diameter = Some(3.0);
    p
}
