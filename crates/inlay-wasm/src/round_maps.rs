//! A part's lines round a bar that turns as it is cut, given and asked for with its maps
//! for the edges ([`crate::edge_maps`]): made in the call the page makes the part's own
//! map with (`modelMap`) and asked for by the same list of ids (`modelMapsLacking`), so
//! that the page needs no change. What they are: `inlay_core::between::round_maps`.

use inlay_core::against::Maps;
use inlay_core::between::round_maps;
use inlay_core::model::Triangle;
use inlay_core::project::{PlacedModel, Project};

/// Makes and keeps in `maps` the lines of a part placed as `placed`, from the model's
/// `triangles`, where the list of `project` wants them and they are neither kept nor
/// refused.
pub(crate) fn give(maps: &mut Maps, project: &Project, triangles: &[Triangle], placed: &PlacedModel) {
    if round_maps::wanted_key(project, placed).is_some() {
        round_maps::give_round(maps, project, triangles, placed);
    }
}

/// The key of the lines a part wants: none in a list where no step turns the bar in its
/// cuts.
pub(crate) fn key(project: &Project, placed: &PlacedModel) -> Option<String> {
    round_maps::wanted_key(project, placed)
}

#[cfg(test)]
pub(crate) mod scene;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod below;
