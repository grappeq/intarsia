//! The 4th axis, held at an angle: a bar of material on a module that turns
//! it about X, and what the project file holds of it (slice 6 of
//! `docs/design/setups-plan.md`).
//!
//! The material is held on the bed or on the axis ([`Held`], `base.held`).
//! On the axis it is a bar along X, the material between the jaws alone
//! ([`Bar`]), and a turn says the angle it is turned to
//! ([`Angle`], [`crate::turn::Turn::to`]), not a turn by hand. What the
//! machine's module measures is kept with the machine ([`MachineAxis`]) and
//! answered with its defaults by [`module_of`].
//!
//! What its files are measured from, how high the tool travels and the
//! angles they say are worked out in one place ([`InFile`]), and what they
//! say in words, in the header and before a run, in another
//! ([`BEFORE_RUN`]). A file that turns no A is none to run ([`not_to_run`]),
//! and none is given whose tool comes too near the chuck or the tailstock
//! ([`Places`]), or the second chuck a machine may have in its place
//! ([`FarEnd`]), nor one that passes over any of them, however high (`wall`).
//! Whether the text of a file that cuts while the bar turns is given out is
//! one constant's to say ([`not_given_out`]): it is, as the bed's are.
//!
//! Where along the bar what holds it ends is said in one place ([`Tips`]), which
//! alone reads how it is held: X 0 is the jaws' tips. What the jaws take in past
//! those is worked out from them ([`JawsGrip`]), and is no stock.
//!
//! The chucks' jaws are a staircase ([`Jaws`]) and stand on the bar as the
//! face says that holds it ([`Set`]): the spindle's housing is kept above them
//! step by step (`housing_over`). How they are set is the user's to see to; what
//! is said of it is in `jaws_words`, and the jaws' steps as a picture draws them
//! in [`jaws_drawn`].
//!
//! What a project may not hold is refused as it is read ([`validate`]); what
//! a step may not do on the axis, or on the bed, is refused of the step
//! ([`refusal`]). Which goes where follows the lies of slice 5
//! ([`crate::turn::unbuilt`]): a kind of step the axis does not take is
//! read, and refused where it stands.
//!
//! The tests of this crate can leave the walls of what holds a bar out, for
//! the older checks that stand behind them. What is built without those tests
//! has no such switch: a test beside it reads these sources for that
//! (`tests/no_walls.rs`).

mod against_material;
mod air;
mod angle;
mod angles;
mod before_defaults;
mod between_the_jaws;
mod clearances;
mod crossings;
mod crown;
mod directions;
mod far_end;
mod free_stretch;
mod goes_on;
mod grips;
mod held;
mod holes;
mod housing_over;
mod in_file;
mod jaw_steps;
mod jaws;
mod jaws_words;
mod lock;
mod module;
mod near_an_end;
mod no_a;
mod over_the_bit;
mod own_angles;
mod past_machine;
mod places;
mod reach;
mod reach_bounds;
mod refused;
mod said_jaws;
mod slanted;
mod swept;
mod swing;
mod round_tabs;
mod tips;
mod wall;
mod words;

pub use against_material::against_material;
pub(crate) use air::runs_in_air;
pub use angle::Angle;
pub use angles::{step_angles, StepAngle};
pub use before_defaults::measured_defaults;
pub use between_the_jaws::between_the_jaws;
pub use clearances::{clearances, Along, Clearances, DeepAlong, Depth};
pub(crate) use crown::crown_said;
pub use crown::FROM_THE_CROWN;
pub use directions::MANY_DIRECTIONS;
pub(crate) use directions::warn_of_many;
pub use far_end::{FarEnd, NOT_IN_SECOND_CHUCK, NO_FAR_END, ON_A_TAILSTOCK};
pub(crate) use free_stretch::FreeStretch;
pub(crate) use goes_on::WholeStock;
pub use grips::JawsGrip;
pub use held::{Bar, BarShape, Held, SetUpOn};
pub use holes::{as_the_step, drilled_on_bar, HoleOnBar};
pub(crate) use housing_over::HousingOver;
pub use in_file::InFile;
pub(crate) use in_file::{highest_rapid, misturned, misturned_at, turns_between};
pub(crate) use own_angles::{otherwise_turned, turned_otherwise};
pub use jaw_steps::{jaws_drawn, JawBlock, JawsDrawn};
pub use jaws::{set_on, starts_on, sweeps_with, swept_by_chucks, HeldOn, JawStep, JawStretch, Jaws, Readings, Set, LEAST_STEPS, MOST_STEPS};
pub use jaws_words::{range_warning, NO_FAR_SWEEP, NO_SUCH_FACE, NO_SWEEP};
pub use lock::{cuts_while_turning, not_given_out, TURNING_CUTS_GIVEN_OUT, TURNING_CUT_NOT_GIVEN_OUT};
pub use module::{module_of, MachineAxis, Module, HOUSING_LEFT, HOUSING_RIGHT};
pub(crate) use near_an_end::{far_end_held, off_the_ends, too_near_an_end};
pub use no_a::not_to_run;
pub use over_the_bit::{collet, COLLET_DIAMETER, COLLET_HEIGHT};
pub(crate) use past_machine::past_the_machine;
pub(crate) use places::{over_the_edges, widest, Places, JAWS, SECOND_JAWS};
pub use said_jaws::SaidJaws;
pub use slanted::Slanted;
pub use swing::swing_warning;
pub use tips::Tips;
pub use reach::{at_a_hole, at_a_spot, reach, AtSpot, Reach, ReachAsk, ReachStretch, Spot};
pub use reach_bounds::BoundBy;
pub use refused::{refusal, takes, validate};
pub use refused::{BY_HAND_ON_AXIS, FINISH, INLAY, LENGTH_NOT_SAID, LOCATING, MEASURED, TO_ON_BED, UNDER_BY_HAND, UNDER_TO};
pub(crate) use round_tabs::RoundTabs;
pub use words::{BEFORE_RUN, CLEAR_LEVELLING, INTO_AIR, KEEP_A0, NEWER_FIRMWARE, NOTHING_TO_RUN, SET_A0, SET_A0_ROUND, SOFT_LIMITS, SPINDLE_AT_BACK, STRAIGHT_BACK, TICK_Z_PROBE, TYPE_ORIGIN};
pub(crate) use words::{before_run, before_run_first, before_run_of, header, is_before_run, is_first_cut, true_of_the_bar, with_firmware};
#[cfg(test)]
pub(crate) use words::SPOILBOARD;

/// How a length or an angle is said: to a thousandth, without zeros that
/// say nothing.
fn said(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// What a step on the bar of `project` warns of whatever it cuts: that the bar
/// sweeps more than the module is said to take, and that the jaws do not reach
/// it as they are typed to travel.
pub(crate) fn warnings_of_the_bar(project: &crate::project::Project) -> Vec<String> {
    swing_warning(project).into_iter().chain(range_warning(project)).collect()
}

/// How what is kept off the chuck and the tailstock is said: with as many
/// places as it has, so that a small one is neither 0 nor more than it is.
pub(crate) fn said_kept(value: f64) -> String {
    let places = (0..=20).map(|places| format!("{value:.places$}"));
    let same = |text: &String| text.parse::<f64>().is_ok_and(|read| (read - value).abs() <= value.abs() * 1e-9);
    places.into_iter().find(same).unwrap_or_else(|| value.to_string())
}

impl crate::project::Task {
    /// Whether the step is a turn on the 4th axis, to an angle: the machine
    /// makes it inside a file. It is neither done by hand
    /// ([`crate::project::Task::is_by_hand`]) nor a step that cuts
    /// ([`crate::project::Task::cuts`]).
    pub fn turns_on_axis(&self) -> bool {
        matches!(self, crate::project::Task::Turn(turn) if turn.on_axis().is_some())
    }

    /// Whether the step cuts: it has moves of its own in a file. Neither a
    /// step done by hand nor a turn on the 4th axis does.
    pub fn cuts(&self) -> bool {
        !self.is_by_hand() && !self.turns_on_axis()
    }
}

/// Whether step `index` is a turn on the 4th axis to the angle the bar is at
/// already: made, it turns nothing and begins no side.
pub(crate) fn stays(project: &crate::project::Project, index: usize) -> bool {
    project.steps.get(index).is_some_and(|step| match step.task {
        crate::project::Task::Turn(turn) => {
            turn.on_axis().is_some() && takes(project, turn) && !project.is_suppressed(step) && !crate::turn::begins_side(project, index)
        }
        _ => false,
    })
}

/// Why there is no file of the steps `ids`, in words, where a turn on the
/// 4th axis is among them and none of them cuts.
pub(crate) fn only_turns(project: &crate::project::Project, ids: &[String]) -> Option<String> {
    project.steps.iter().find(|step| ids.contains(&step.id) && step.task.turns_on_axis()).and_then(no_file)
}

/// Why a step that does not cut has no file of its own, in words; None for
/// one that cuts.
pub(crate) fn no_file(step: &crate::project::Step) -> Option<String> {
    if step.task.turns_on_axis() {
        return Some(format!("\"{}\" turns the bar on the 4th axis: it has no file of its own.", step.name));
    }
    step.task.is_by_hand().then(|| format!("\"{}\" is done by hand: it has no file.", step.name))
}

#[cfg(test)]
pub(crate) mod tests;
