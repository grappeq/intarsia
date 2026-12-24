//! What a step says that runs mostly where it cuts nothing: of a flat block
//! that the material is gone already, and of a bar at a slant or a round one,
//! whose box is not full to begin with, that there is none.

use super::no_walls::no_walls;
use super::round::{rect, round_bar};
use super::run::turned_bar;
use super::slant::facing;
use super::*;
use crate::timeline::{timeline, StepRun, Timeline};

const GONE: &str = "where the material is gone already";
const NONE: &str = "where there is no material";

/// The bar, 60.04 long, 44.03 deep and 16.02 thick, on a chuck that holds
/// none of it.
fn listed(steps: Vec<Step>) -> Project {
    free(turned_bar(steps))
}

fn free(mut p: Project) -> Project {
    p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    p.validate().unwrap();
    p
}

fn step_of<'a>(t: &'a Timeline, id: &str) -> &'a StepRun {
    let went = t.steps.iter().find(|went| went.step_id == id).unwrap();
    assert!(went.errors.is_empty() && went.problems.is_empty(), "{id}: {:?} {:?}", went.errors, went.problems);
    went
}

/// What the step says of its minutes, `place` being where they run.
#[track_caller]
fn says(went: &StepRun, place: &str, more: &str) {
    let [feed, air] = [went.feed_minutes, went.air_minutes].map(|minutes| (minutes.unwrap() * 100.0).round() / 100.0);
    let said: Vec<&String> = went.warnings.iter().filter(|line| line.contains("minutes of cutting")).collect();
    assert_eq!(said, [&format!("{air} of its {feed} minutes of cutting run {place} when the list gets here.{more}")], "{}", went.step_id);
}

/// Faced at 30 with nothing cut before: the corners of the box round the bar
/// never held any. Faced again there both are so, and the words are true of both.
#[test]
fn a_first_facing_at_a_slant_runs_where_there_is_no_material() {
    let _open = no_walls();
    for degrees in [30.0, 212.5] {
        let t = timeline(&listed(vec![to("t", degrees), facing("f", 5.0), facing("again", 5.0)])).unwrap();
        says(step_of(&t, "f"), NONE, "");
        says(step_of(&t, "again"), NONE, "");
    }
}

/// At a quarter angle the bar is a flat block, and it is said as ever, in a
/// list with a slant too.
#[test]
fn at_a_quarter_angle_the_material_is_gone_already() {
    let _open = no_walls();
    for degrees in [90.0, 180.0] {
        for slant in [false, true] {
            let mut steps = vec![to("t", degrees), facing("f", 5.0), facing("again", 5.0)];
            if slant {
                steps.insert(0, to("t30", 30.0));
            }
            let t = timeline(&listed(steps)).unwrap();
            assert!(step_of(&t, "f").warnings.iter().all(|line| !line.contains("minutes of cutting")), "{:?}", step_of(&t, "f").warnings);
            says(step_of(&t, "again"), GONE, "");
        }
    }
}

/// A round bar has no material beside its arch, at any angle. A pocket there
/// that clears only what is left goes only where the bar stands, as it says.
#[test]
fn on_a_round_bar_there_is_no_material_beside_its_arch() {
    let across = 60.0;
    // By the bar's front, where its arch is 7.6 and more below the crown.
    let beside = |rest: bool| {
        let mut cut = pocket("cut", 0, 11.0);
        let Task::Pocket { rest: only, .. } = &mut cut.task else { unreachable!() };
        *only = rest;
        let p = free(round_bar(across, vec![rect([5.0, 0.0, 55.0, 10.0])], vec![cut]));
        timeline(&p).unwrap()
    };
    let (whole, rest) = (beside(false), beside(true));
    let (whole, rest) = (step_of(&whole, "cut"), step_of(&rest, "cut"));
    says(whole, NONE, " Set to Only what is left, the pocket goes only where material stands.");
    assert!(rest.air_minutes.unwrap() < 0.5 * whole.air_minutes.unwrap(), "{:?} {:?}", rest.air_minutes, whole.air_minutes);
}
