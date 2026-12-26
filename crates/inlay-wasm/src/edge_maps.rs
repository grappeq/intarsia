//! A part's maps for the edges and the slants its list cuts on, given and asked for beside
//! its own map: made in the same call the page makes its own map with
//! (`model_map`), from the same triangles, and asked for by the same list of
//! ids (`modelMapsLacking`). The page needs no change. What they are and how
//! they are checked: `inlay_core::between::edge_maps`. The part's lines round a
//! bar that turns as it is cut go with them ([`crate::round_maps`]). So do the maps of a
//! list whose steps that turn are all suppressed, as it is with them in it: each is shown
//! by itself out of that list ([`with_what_turns`]).

use inlay_core::against::{valid_key, Maps, ModelMap};
use inlay_core::between::edge_maps;
use inlay_core::between::laying::Laying;
use inlay_core::between::round_maps::with_what_turns;
use inlay_core::model::Triangle;
use inlay_core::project::{PlacedModel, Project};

use crate::round_maps;

/// Makes and keeps in `maps` the maps of a part placed as `placed` for each
/// edge and each slant the list of `project` cuts on, those neither kept nor refused, from
/// the model's `triangles`; and its lines round the bar. None for a list that never
/// cuts on either nor turns the bar in its cuts.
pub(crate) fn give(maps: &mut Maps, project: &Project, triangles: &[Triangle], placed: &PlacedModel) {
    edge_maps::give(maps, project, triangles, placed);
    round_maps::give(maps, project, triangles, placed);
    if let Some(with) = with_what_turns(project) {
        give_own(maps, &with, triangles, placed);
        edge_maps::give(maps, &with, triangles, placed);
        round_maps::give(maps, &with, triangles, placed);
    }
}

/// The key of a part's own map in the list of `project`, on the grid that is laid on.
fn own_key(project: &Project, placed: &PlacedModel) -> Option<String> {
    valid_key(placed, Laying::of(project)?.first(), project.base.thickness).ok()
}

/// Makes and keeps in `maps` the part's own map for the list of `project`, unless it is there
/// or known not to be had.
fn give_own(maps: &mut Maps, project: &Project, triangles: &[Triangle], placed: &PlacedModel) {
    let (Some(key), Some(laying)) = (own_key(project, placed), Laying::of(project)) else { return };
    if maps.get(&key).is_some() || maps.why_none(&key).is_some() {
        return;
    }
    match ModelMap::new(triangles, placed, laying.first(), project.base.thickness) {
        // No room is remembered by `maps` itself.
        Ok(map) => drop(maps.keep(map)),
        Err(why) => maps.refuse(key, why),
    }
}

/// The keys of the maps every part of `project` wants for an edge or a slant, and of
/// its lines round the bar, by its id: none in a list that never cuts on either nor
/// holds a step that turns the bar in its cuts.
pub(crate) fn keys(project: &Project) -> Vec<(u32, Vec<String>)> {
    let models = project.design.as_ref().map_or(&[][..], |d| &d.models[..]);
    let with = with_what_turns(project);
    let of = |list: &Project, placed: &PlacedModel| edge_maps::keys(list, placed).into_iter().chain(round_maps::key(list, placed)).collect::<Vec<_>>();
    models
        .iter()
        .map(|placed| {
            let mut keys = of(project, placed);
            if let Some(with) = &with {
                keys.extend(own_key(with, placed).into_iter().chain(of(with, placed)));
            }
            (placed.id, keys)
        })
        .filter(|(_, keys)| !keys.is_empty())
        .collect()
}

/// Whether part `id`, its own map kept by `own`, lacks a map for an edge or a
/// slant, or its lines round the bar, it can still be given, of those `keys` names: only where its own map is
/// kept, since the call that gives them makes its own map first and fails
/// where that cannot be made.
pub(crate) fn lacking(maps: &Maps, keys: &[(u32, Vec<String>)], id: u32, own: &str) -> bool {
    let Some((_, wanted)) = keys.iter().find(|(of, _)| *of == id) else {
        return false;
    };
    maps.get(own).is_some() && !maps.lacking(wanted).is_empty()
}

#[cfg(test)]
mod room;
#[cfg(test)]
mod slant;

#[cfg(test)]
mod tests {
    use crate::{model_map_of, model_maps_lacking_of, MODEL_MAPS};

    /// A plate 40 by 20, 6 thick, as nine numbers to a triangle: its top
    /// and its underside, its four sides.
    fn plate() -> Vec<f32> {
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [a, b, c, a, c, d];
        let (w, h, t) = (40.0, 20.0, 6.0);
        let mut corners: Vec<[f32; 3]> = Vec::new();
        corners.extend(quad([0.0, 0.0, t], [w, 0.0, t], [w, h, t], [0.0, h, t]));
        corners.extend(quad([0.0, 0.0, 0.0], [0.0, h, 0.0], [w, h, 0.0], [w, 0.0, 0.0]));
        corners.extend(quad([0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, 0.0, t], [0.0, 0.0, t]));
        corners.extend(quad([w, 0.0, 0.0], [w, h, 0.0], [w, h, t], [w, 0.0, t]));
        corners.extend(quad([w, h, 0.0], [0.0, h, 0.0], [0.0, h, t], [w, h, t]));
        corners.extend(quad([0.0, h, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, t], [0.0, h, t]));
        corners.into_iter().flatten().collect()
    }

    const PLACED: &str = r#"{"id": 1, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "name": "plate.step", "up": "+z", "at": [20, 30], "size": [40, 20, 6]}"#;

    /// A project of material 100 by 80, 12 thick, with the plate placed, and
    /// the steps `steps`, JSON.
    fn project(steps: &str) -> String {
        format!(
            r#"{{"id": "p", "name": "p", "base": {{"thickness": 12}},
                "design": {{"sourceName": "d.svg", "width": 100, "height": 80, "regions": [],
                    "models": [{PLACED}]}},
                "steps": [{steps}]}}"#
        )
    }

    /// A turn onto the front edge, and a facing there that cuts.
    const UP: &str = r#"{"id": "up", "name": "up", "material": "hardwood", "regionIds": [], "task": {"type": "turn", "about": "x", "angle": 270}},
        {"id": "face", "name": "face", "material": "hardwood", "regionIds": [],
            "task": {"type": "facing", "above": 0.0, "depth": 0.5, "margin": 2.0, "pattern": "raster", "toolId": null}}"#;

    fn parsed(project: &str) -> inlay_core::project::Project {
        serde_json::from_str(project).unwrap()
    }

    fn lacking(project: &str) -> Vec<u32> {
        serde_json::from_str(&model_maps_lacking_of(project).unwrap()).unwrap()
    }

    /// A list with no edge asks for and keeps exactly what it did: the part
    /// once, its own map, and no more.
    #[test]
    fn a_list_with_no_edge_keeps_the_one_map() {
        let project = project("");
        assert!(super::keys(&parsed(&project)).is_empty());
        assert_eq!(lacking(&project), vec![1]);
        model_map_of(&plate(), PLACED, &project).unwrap();
        assert_eq!(lacking(&project), Vec::<u32>::new());
        MODEL_MAPS.with(|maps| assert_eq!(maps.borrow().len(), 1));
    }

    /// A list that stands the material on its front edge and cuts there:
    /// the part's map for that edge is made and kept in the call that makes
    /// its own, and the part lacks nothing more. If this fails, every cut on
    /// an edge is said as not checked though the page gave the part.
    #[test]
    fn the_map_for_an_edge_is_kept_beside_the_parts_own() {
        let project = project(UP);
        let keys = super::keys(&parsed(&project));
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].1.len(), 1);
        assert_eq!(lacking(&project), vec![1]);
        model_map_of(&plate(), PLACED, &project).unwrap();
        assert_eq!(lacking(&project), Vec::<u32>::new());
        MODEL_MAPS.with(|maps| {
            let maps = maps.borrow();
            assert_eq!(maps.len(), 2);
            assert!(maps.get(&keys[0].1[0]).is_some());
        });
    }

    /// The part's own map given before the list gains a turn onto an edge:
    /// the part is named again, so that the page gives it, and once given it
    /// lacks nothing. If this fails, a turn added after the part was given
    /// leaves its edge unchecked until the page is opened again.
    #[test]
    fn a_part_is_named_again_once_its_list_turns_onto_an_edge() {
        let flat = project("");
        model_map_of(&plate(), PLACED, &flat).unwrap();
        assert_eq!(lacking(&flat), Vec::<u32>::new());
        let stood = project(UP);
        assert_eq!(lacking(&stood), vec![1]);
        model_map_of(&plate(), PLACED, &stood).unwrap();
        assert_eq!(lacking(&stood), Vec::<u32>::new());
        // And back to the list with no edge: nothing lacking, as before.
        assert_eq!(lacking(&flat), Vec::<u32>::new());
    }
}
