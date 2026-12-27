//! The bar on the 4th axis: what the project file holds of it, read and
//! refused, and what is refused of a step.

use super::*;
use crate::project::{Project, Step, Task};
use crate::turn::tests::{board, pocket, step};
use crate::turn::Turn;

mod a_word;
mod air;
mod angles;
mod as_written;
pub(super) mod back_first;
mod back_first_heights;
mod crossings;
mod back_first_read;
mod between_the_jaws;
mod clearance;
mod clearances;
mod clearances_tied;
mod collet;
mod controllers_a;
mod defaults;
mod defaults_file;
mod directions;
mod engraved;
pub(crate) mod file;
mod from_the_axis;
mod goes_on;
mod grips;
mod holder;
mod holes;
mod holes_refused;
mod housing_corners;
mod housing_sides;
mod in_the_jaws;
mod in_the_jaws_shank;
mod jaw_steps;
mod jaws_file;
mod jaws_housing;
mod jaws_in;
mod jaws_not_said;
mod jaws_range;
mod jaws_scene;
mod jaws_stretches;
mod jaws_travel;
mod joined;
mod large_part;
mod module;
mod near_a_place;
mod no_a;
mod no_height;
pub(crate) mod no_walls;
mod other_steps;
mod part_way;
mod past_machine;
mod past_the_tips;
mod past_the_tips_tied;
mod places;
mod rapids;
mod rapids_drawn;
mod rapids_joined;
mod rapids_said;
mod rapids_tied;
mod reach;
mod reach_across;
mod reach_bits;
mod reach_cuts;
mod reach_scene;
mod reach_through;
mod reach_words;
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
mod tips;
pub(crate) mod was;
mod wall;
mod wall_facing;
mod wall_far_end;
mod wall_holder;
mod wall_housing;
mod wall_housing_joined;
mod while_turning;
mod words;

/// A turn to an angle, as a step.
fn to(id: &str, degrees: f64) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::to(degrees).unwrap()))
}

/// The test board, 60 long, 40 deep and 6 thick, as a bar on the axis, all of it
/// out of the jaws.
fn bar(steps: Vec<Step>) -> Project {
    let mut p = board(steps);
    p.base.held = Held::Axis(Bar::default());
    p
}

/// The text of an older file as it is written now but for its version: without
/// `axisBelowTop`, which nothing reads any more.
pub(crate) fn without_the_height(file: &str) -> String {
    file.lines().filter(|line| !line.trim_start().starts_with("\"axisBelowTop\"")).map(|line| format!("{line}\n")).collect()
}

/// The module of these tests. Its
/// sizes are typed and made up, so that none of them is a default's: its chuck
/// has no jaws and sweeps 50.
pub(crate) fn typed() -> MachineAxis {
    MachineAxis {
        jaws_face: Some(44.0),
        chuck_diameter: Some(50.0),
        tailstock_diameter: Some(70.0),
        jaws: Some(SaidJaws::None),
        back_y: Some(-20.0),
        ..MachineAxis::default()
    }
}

/// `p` with the module of these tests ([`typed`]) and with sizes of what stands
/// over a bit. The collet is no wider
/// than the bits of these tests are, so that on bars this short it is the bit that comes first to
/// a wall. Nor is the housing, which so is over nothing the bit is not over.
fn sized(mut p: Project) -> Project {
    p.machine.axis = Some(typed());
    over_the_bit(&mut p, 3.0, 20.0, 3.0);
    p
}

/// `p` with a collet `collet` across whose bottom is `below` under a housing
/// `housing` across.
pub(crate) fn over_the_bit(p: &mut Project, collet: f64, below: f64, housing: f64) {
    (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (Some(collet), Some(below), Some(housing));
}
