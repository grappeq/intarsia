//! A stretch along the bar that a step is to cut all of, held against the walls
//! of what holds the bar ([`super::wall`]) before the step has a move.
//!
//! Beside a wall a tool's middle stays as far off as the check of a file's moves
//! asks at the least ([`Reach::least`], the one place that answers it), so its
//! edge ends that much less its radius from there, as beside a facing of all of
//! the bar ([`super::FreeStretch`]). A stretch that begins nearer is refused with
//! how much is missing, and never cut short without a word. The moves of the
//! file are asked again once there is one.

use super::wall::Reach;
use super::{far_end, module_of, said, Places};
use crate::project::Project;
use crate::tools::Tool;
use crate::turn::Lying;

/// How much nearer than it may a stretch is to begin to be refused, mm: less
/// than a file says of a place.
const SLACK: f64 = 1e-6;

/// What is wrong with a cut of the bar of `project` whose edges are to reach all
/// of `span` along it with each of `tools`, in words: a line of each wall it
/// comes too near, for the tool that asks the most. `what` is what is cut, as
/// the first words. Empty where it keeps off them all.
pub(crate) fn too_near_an_end(project: &Project, tools: &[&Tool], span: [f64; 2], what: &str) -> Vec<String> {
    let places = match Places::lying(project, Lying::FIRST) {
        Ok(Some(places)) => places,
        // On the bed nothing holds a bar.
        Ok(None) => return Vec::new(),
        Err(why) => return vec![why],
    };
    let of_wall = |wall: &super::wall::Wall| {
        let short = |tool: &Tool| {
            let reach = Reach::of(tool, places.holder, places.keep);
            let [low, high] = wall.off_from(span, reach.least() - tool.diameter / 2.0);
            ((low - span[0]) + (span[1] - high), reach.of)
        };
        let worst = tools.iter().map(|tool| (short(tool), tool)).reduce(|most, one| if one.0 .0 > most.0 .0 { one } else { most });
        worst.filter(|((missing, _), _)| *missing > SLACK).map(|((missing, of), tool)| {
            let missing = said((missing * 100.0 - 1e-4).ceil() / 100.0);
            format!("{what} is {missing} mm too near {} for {}\"{}\".", wall.what(), of.replacen('T', "t", 1), tool.name)
        })
    };
    places.walls.iter().flatten().filter_map(of_wall).collect()
}

/// Where along the bar of `project` the middle of `tool` may be, by the walls of
/// what holds it: without end where nothing does.
pub(crate) fn off_the_ends(project: &Project, tool: &Tool) -> Result<[f64; 2], String> {
    off_the_walls(project, |places| Reach::of(tool, places.holder, places.keep))
}

/// As [`off_the_ends`], of any bit: the middle of none may be nearer an end.
pub(super) fn any_off_the_ends(project: &Project) -> Result<[f64; 2], String> {
    off_the_walls(project, |places| Reach::of_any(places.holder, places.keep))
}

fn off_the_walls(project: &Project, reach: impl Fn(&Places) -> Reach) -> Result<[f64; 2], String> {
    let all = [f64::NEG_INFINITY, f64::INFINITY];
    let Some(places) = Places::lying(project, Lying::FIRST)? else { return Ok(all) };
    let least = reach(&places).least();
    Ok(places.walls.iter().flatten().fold(all, |span, wall| wall.off_from(span, least)))
}

/// Whether something holds the far end of the bar of `project`.
pub(crate) fn far_end_held(project: &Project) -> bool {
    project.base.held.bar().is_some_and(|bar| far_end::standing(bar, &module_of(project)).is_some())
}
