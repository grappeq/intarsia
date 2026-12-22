//! `modelMapsLacking` asks for the maps of the edges the list cuts on after
//! the parts' own (`Maps::want_beside`): with more maps than the store takes,
//! the edges' give way and no part's own does. The store's bound is its real
//! one, so the parts are large.

use inlay_core::against::{Grid, Maps, ModelMap, Unchecked};
use inlay_core::between::edge_maps::{edge_key, edge_lies, edge_map};
use inlay_core::project::{PlacedModel, Project};

use crate::{model_map_of, model_maps_lacking_of, MODEL_MAPS};

/// The material: 400 by 400, 200 thick, so that a part over all of it has
/// about 2 million cells, and about half as many seen from an edge.
const SIZE: [f64; 3] = [400.0, 400.0, 200.0];

/// A box as large as the material, as nine numbers to a triangle.
fn block() -> Vec<f32> {
    let [w, h, t] = SIZE.map(|v| v as f32);
    let corner = |i: usize| [if i & 1 == 0 { 0.0 } else { w }, if i & 2 == 0 { 0.0 } else { h }, if i & 4 == 0 { 0.0 } else { t }];
    let faces = [[4, 5, 7, 6], [0, 2, 3, 1], [0, 1, 5, 4], [1, 3, 7, 5], [3, 2, 6, 7], [2, 0, 4, 6]];
    faces.iter().flat_map(|&[a, b, c, d]| [a, b, c, a, c, d]).flat_map(corner).collect()
}

/// Part `id` over the whole material, from a file of its own.
fn placed(id: u32) -> String {
    format!(r#"{{"id": {id}, "fingerprint": "{id:064x}", "name": "part {id}", "up": "+z", "at": [0, 0], "size": [400, 400, 200]}}"#)
}

/// `parts` such parts in one list that stands the material on its front edge
/// and faces it there.
fn project(parts: u32) -> String {
    let models = (1..=parts).map(placed).collect::<Vec<_>>().join(",");
    format!(
        r#"{{"id": "p", "name": "p", "base": {{"thickness": 200}},
            "design": {{"sourceName": "d.svg", "width": 400, "height": 400, "regions": [], "models": [{models}]}},
            "steps": [{{"id": "up", "name": "up", "material": "hardwood", "regionIds": [], "task": {{"type": "turn", "about": "x", "angle": 270}}}},
                {{"id": "face", "name": "face", "material": "hardwood", "regionIds": [],
                    "task": {{"type": "facing", "above": 0.0, "depth": 0.5, "margin": 2.0, "pattern": "raster", "toolId": null}}}}]}}"#
    )
}

/// The keys of each part's own map and of its map for the front edge.
fn keys(project: &Project) -> Vec<(u32, String, String)> {
    let grid = Grid::of(project).unwrap();
    let lies = edge_lies(project);
    assert_eq!(lies.len(), 1);
    let models = &project.design.as_ref().unwrap().models;
    models
        .iter()
        .map(|placed| (placed.id, inlay_core::against::valid_key(placed, grid, SIZE[2]).unwrap(), edge_key(placed, grid, SIZE, lies[0])))
        .collect()
}

fn lacking(project: &str) -> Vec<u32> {
    serde_json::from_str(&model_maps_lacking_of(project).unwrap()).unwrap()
}

/// The bytes of one part's own map and of its map for the front edge.
fn bytes(project: &Project) -> (usize, usize) {
    let placed: PlacedModel = serde_json::from_str(&placed(1)).unwrap();
    let triangles = crate::triangles_of(&block());
    let grid = Grid::of(project).unwrap();
    let own = ModelMap::new(&triangles, &placed, grid, SIZE[2]).unwrap().bytes();
    let edge = edge_map(&triangles, &placed, grid, SIZE, edge_lies(project)[0]).unwrap().bytes();
    (own, edge)
}

/// The parts whose map for the edge is kept, every own map being kept: each
/// of the rest is one that found no room.
fn kept_on_the_edge(keys: &[(u32, String, String)]) -> Vec<u32> {
    MODEL_MAPS.with(|maps| {
        let maps = maps.borrow();
        let mut kept = Vec::new();
        for (id, own, edge) in keys {
            assert!(maps.get(own).is_some(), "part {id}'s own map is not kept");
            if maps.get(edge).is_some() {
                kept.push(*id);
            } else {
                assert!(matches!(maps.why_none(edge), Some(Unchecked::NoRoom)), "part {id}: {:?}", maps.why_none(edge));
            }
        }
        assert_eq!(maps.len(), keys.len() + kept.len());
        kept
    })
}

/// As many parts as that all their own maps fit, and not all their maps for
/// the edge beside them: each given in turn, own map and then the edge's, as
/// the page gives them. Every own map is kept, maps for the edge that were
/// kept give way to the later parts' own, and a part whose edge map found no
/// room lacks nothing until the maps are next asked for. Asked again, the
/// parts without a map for the edge are named, and giving them again leaves
/// the store as it was. If this fails, a part of a large project goes
/// unchecked from every face because of a map for an edge.
#[test]
fn a_map_for_an_edge_gives_way_to_a_parts_own_and_never_the_other_way() {
    let one: Project = serde_json::from_str(&project(1)).unwrap();
    let (own, edge) = bytes(&one);
    // The first count at which the two together do not fit, and one more, so
    // that a part's own map has to push out maps for the edge already kept.
    let parts = (Maps::MOST_BYTES / (own + edge)) as u32 + 2;
    assert!(parts as usize * own <= Maps::MOST_BYTES, "{parts} parts, {own} and {edge} bytes");
    let room = (Maps::MOST_BYTES - parts as usize * own) / edge;
    assert!(room > 0 && room + 1 < parts as usize, "{parts} parts, room for {room} edges");
    assert!(MODEL_MAPS.with(|maps| maps.borrow().is_empty()));

    let json = project(parts);
    let project: Project = serde_json::from_str(&json).unwrap();
    let keys = keys(&project);
    let ids: Vec<u32> = (1..=parts).collect();
    assert_eq!(lacking(&json), ids);
    let triangles = block();
    for &id in &ids {
        model_map_of(&triangles, &placed(id), &json).unwrap();
    }
    let kept = kept_on_the_edge(&keys);
    assert_eq!(kept.len(), room, "{kept:?}");
    let without: Vec<u32> = ids.iter().copied().filter(|id| !kept.contains(id)).collect();
    MODEL_MAPS.with(|maps| {
        let maps = maps.borrow();
        let wanted: Vec<String> = keys.iter().flat_map(|(_, own, edge)| [own.clone(), edge.clone()]).collect();
        assert!(maps.lacking(&wanted).is_empty());
    });

    // Asked for again, what found no room is tried again.
    assert_eq!(lacking(&json), without);
    for &id in &without {
        model_map_of(&triangles, &placed(id), &json).unwrap();
    }
    assert_eq!(kept_on_the_edge(&keys).len(), room);
}
