//! A part as the round stock of its bar sees it: the lines it reaches to round
//! the axis ([`crate::around::lines_of`]), made for a list that cuts while the
//! bar turns, and the key they are kept by among the parts' maps.
//!
//! They are given as a part's map for a slant is ([`super::edge_maps`]): from
//! the model's triangles, set in the stock as the part is placed, and found
//! again by their key. The page gives them with a part's other maps
//! (`inlay-wasm/src/round_maps.rs`) in a list that wants them
//! ([`wanted_key`]). A step that turns with none at hand for a part says so.
//!
//! A list whose steps that turn are all suppressed holds no round stock, but each of them
//! is shown by itself out of the list with it in it (`timeline::by_the_list`). That list is
//! laid from the axis, so its parts want other maps, their own among them:
//! [`with_what_turns`].

use super::laying::Laying;
use crate::against::{map_key, valid_key, Grid, Maps, ModelMap};
use crate::around::{both_lines_of, Around};
use crate::model::Triangle;
use crate::project::{PlacedModel, Project, Step};
use crate::views::Shape;

/// The key the lines of a part placed as `placed` are kept by: that of its own
/// map, with the bar's shape and size to the bit. None in a list not laid from
/// the axis, which has no round stock, and for a part that is not a valid one.
pub fn round_key(project: &Project, placed: &PlacedModel) -> Option<String> {
    let laying = Laying::of(project).filter(Laying::from_the_axis)?;
    let size = laying.size();
    valid_key(placed, laying.first(), size[2]).ok()?;
    let key = map_key(placed, laying.first(), size[2]);
    Some(format!("{key}|round|size {:?}|{:?}|laid from the axis", size.map(f64::to_bits), laying.shape()))
}

/// The key of the lines a part placed as `placed` wants in the list of `project`:
/// [`round_key`] where a step of it turns the bar in its cuts and is not
/// suppressed. A list laid from the axis for its slants alone holds no round
/// stock, and wants none.
pub fn wanted_key(project: &Project, placed: &PlacedModel) -> Option<String> {
    let turns = project.steps.iter().any(|step| step.task.cuts_while_turning() && !project.is_suppressed(step));
    round_key(project, placed).filter(|_| turns)
}

/// The list of `project` with every step in it that turns the bar in its cuts, where all of
/// those are suppressed: its parts' maps are those each of them is checked with as it is shown
/// by itself. None where one is not suppressed, whose maps serve the others too, and where
/// there is none.
pub fn with_what_turns(project: &Project) -> Option<Project> {
    let turns = |step: &&Step| step.task.cuts_while_turning();
    let none_in = project.steps.iter().filter(turns).all(|step| project.is_suppressed(step));
    if !project.base.held.on_axis() || !none_in || !project.steps.iter().any(|step| turns(&step)) {
        return None;
    }
    let mut with = project.clone();
    with.steps.iter_mut().filter(|step| step.task.cuts_while_turning()).for_each(|step| step.suppressed = false);
    Some(with)
}

/// Makes and keeps in `maps` the lines of a part placed as `placed`, `triangles`
/// being the model's, unless `maps` has them or knows it cannot. Nothing in a
/// list that has no round stock.
pub fn give_round(maps: &mut Maps, project: &Project, triangles: &[Triangle], placed: &PlacedModel) {
    let (Some(key), Some(laying), Some(bar)) = (round_key(project, placed), Laying::of(project), Shape::of(project)) else {
        return;
    };
    if maps.get(&key).is_some() || maps.why_none(&key).is_some() {
        return;
    }
    let size = laying.size();
    match super::edge_maps::set_in_the_stock(triangles, placed) {
        Ok(part) => {
            // From the bar's lower corner to its axis, which is its middle.
            let part: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [x, y - size[1] / 2.0, z - size[2] / 2.0])).collect();
            let like = Around::uncut(bar, size[0], laying.first().cell);
            let map = like.map();
            let grid = Grid { cell: map.cell, nx: map.nx, ny: map.ny, start: map.start };
            // No room is remembered by `maps` itself.
            let _ = maps.keep(ModelMap::of_lines(both_lines_of(&part, &like), grid, key));
        }
        Err(why) => maps.refuse(key, why),
    }
}

/// The lines at hand of the parts `checked`, by their ids.
pub(super) fn found<'m>(project: &Project, maps: &'m Maps, checked: &[(u32, &str, &ModelMap)]) -> Vec<(u32, &'m ModelMap)> {
    let models = project.design.as_ref().map_or(&[][..], |design| &design.models);
    let of = |id: u32| maps.get(&round_key(project, models.iter().find(|m| m.id == id)?)?);
    checked.iter().filter_map(|(id, ..)| Some((*id, of(*id)?))).collect()
}
