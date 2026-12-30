//! What the cuts of a step tied to the model come to, as a text to keep its file by.

use super::{cleared_levels, left_under_shape, shape_cuts};
use crate::project::{Feature, FeatureKind, Project, Step, Task};

/// What a step tied to the model cuts that its own numbers and the steps
/// before it do not say, as a text: from where to where, which an end typed in
/// a step after it may move ([`super::left_on_the_floor`]). What is kept of a
/// step is kept by it too. Empty for a step that is not tied.
///
/// It is what the build asks for and nothing worked out here: each shape's cut, what is
/// left under each, and of an outline a pocket clears each level as [`cleared_levels`] has
/// it. The shape's cut does not say all of that: of the levels of a part from before
/// version 10, which have no keys, it holds the highest start and the lowest end alone.
pub(crate) fn hangs_on(project: &Project, step: &Step) -> String {
    if step.from_model.is_none() || !step.task.can_take_heights_from_the_model() {
        return String::new();
    }
    let left: Vec<f64> = step.region_ids.iter().map(|id| left_under_shape(project, step, *id)).collect();
    format!("{:?} {left:?}{}", shape_cuts(project, step), levels(project, step))
}

/// The levels of each outline that `step` clears level by level, as a text: empty for a step
/// that clears none.
fn levels(project: &Project, step: &Step) -> String {
    let Some(tie) = step.from_model.as_ref().filter(|tie| matches!(step.task, Task::Pocket { .. }) && tie.to_model.is_none()) else {
        return String::new();
    };
    let regions = project.design.iter().flat_map(|design| &design.regions).filter(|region| step.region_ids.contains(&region.id));
    let of = |(id, outline): (u32, &Feature)| match cleared_levels(project, step, id, outline, tie.leave) {
        Ok(levels) => levels
            .iter()
            .map(|level| format!("|{id} {:?} {} {} {:?} {} {:?}", level.area.key, level.area.floor, level.by_typing, level.feature.top, level.above, level.cut))
            .collect(),
        Err(why) => format!("|{id} {why}"),
    };
    regions.filter_map(|region| Some((region.id, region.feature.as_ref()?))).filter(|(_, feature)| feature.kind == FeatureKind::Outline).map(of).collect()
}
