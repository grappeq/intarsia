//! Room for a part's maps for an edge (`between::edge_maps`): wanted after
//! the parts' own maps (`Maps::want_beside`), so that one never keeps a
//! part's own map out.

use super::*;
use crate::against::Unchecked;
use crate::between::edge_maps::{edge_map, give, keys};
use crate::turn::shapes::lie_of;
use crate::turn::{Face, Turn};

/// Two plates 40 by 20 on the material of the brass case, stood on the
/// front edge with a step that cuts there: each wants its map for that edge.
fn two_on_an_edge() -> (Project, [(PlacedModel, Vec<Triangle>); 2]) {
    let a = (placed(1, [10.0, 10.0], [40.0, 20.0, T]), plate(40.0, 20.0, T));
    let b = (placed(2, [60.0, 30.0], [40.0, 20.0, T]), plate(40.0, 20.0, T));
    let (mut p, _) = material(&[a.clone(), b.clone()], vec![shape(10, LEFT)], Vec::new());
    let mut up = turn("up", Axis::X);
    up.task = Task::Turn(Turn::by(Axis::X, 270));
    let mut cut = pocket("two", vec![10], 1.0);
    cut.region_ids = Vec::new();
    p.steps = vec![up, cut];
    p.validate().unwrap();
    (p, [a, b])
}

/// The parts' own maps, in their order, and the bytes of the first's map for
/// the front edge, no more than the second's.
fn own_maps(p: &Project, parts: &[(PlacedModel, Vec<Triangle>); 2]) -> (Vec<ModelMap>, usize) {
    let (own, edges) = maps_of(p, parts);
    assert!(edges[0] <= edges[1], "{edges:?}");
    (own, edges[0])
}

/// The parts' own maps, and the bytes of each one's map for the front edge.
fn maps_of(p: &Project, parts: &[(PlacedModel, Vec<Triangle>); 2]) -> (Vec<ModelMap>, Vec<usize>) {
    let grid = Grid::of(p).unwrap();
    let own: Vec<ModelMap> = parts.iter().map(|(placed, part)| ModelMap::new(part, placed, grid, T).unwrap()).collect();
    let size = crate::views::size_of(p);
    let edges = parts.iter().map(|(placed, part)| edge_map(part, placed, grid, size, lie_of(Face::Front).unwrap()).unwrap().bytes()).collect();
    (own, edges)
}

/// Room for both parts' own maps and one map for an edge, a byte short of
/// more: the first part's map for the edge, kept, gives way to the second
/// part's own map, and is said to have found no room; the second part's map
/// for the edge finds none either. Both parts are checked, the first named
/// as not checked on side 2. Every map wanted alike, as before, the second
/// part's own map found no room, and that part was not checked at all.
#[test]
fn a_parts_own_map_comes_before_the_maps_for_an_edge() {
    let (p, parts) = two_on_an_edge();
    let (own, edge_bytes) = own_maps(&p, &parts);
    let bound = own[0].bytes() + own[1].bytes() + edge_bytes - 1;
    let own_keys: Vec<String> = own.iter().map(|m| m.key().to_string()).collect();
    let edge_keys: Vec<String> = parts.iter().flat_map(|(placed, _)| keys(&p, placed)).collect();
    assert_eq!(edge_keys.len(), 2);
    let fill = |maps: &mut Maps| {
        let first = maps.keep(own[0].clone());
        give(maps, &p, &parts[0].1, &parts[0].0);
        let edge_kept = maps.get(&edge_keys[0]).is_some();
        let second = maps.keep(own[1].clone());
        give(maps, &p, &parts[1].1, &parts[1].0);
        (first.is_ok(), edge_kept, second.is_ok())
    };
    // Every map wanted alike, as before.
    let mut alike = Maps::bounded(bound);
    alike.want(own_keys.iter().chain(&edge_keys).cloned());
    assert_eq!(fill(&mut alike), (true, true, false), "as before: the second part's own map finds no room");
    // The maps for an edge wanted after the parts' own.
    let mut maps = Maps::bounded(bound);
    maps.want_beside(own_keys.clone(), edge_keys.clone());
    assert_eq!(fill(&mut maps), (true, true, true));
    assert!(own_keys.iter().all(|key| maps.get(key).is_some()));
    for key in &edge_keys {
        assert!(maps.get(key).is_none() && matches!(maps.why_none(key), Some(Unchecked::NoRoom)), "{key}: {:?}", maps.why_none(key));
    }
    // Both parts checked; each named as not checked on the edge.
    let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
    assert!(t.models.iter().all(|m| m.unchecked.is_none()), "{:?}", t.models.iter().map(|m| &m.unchecked).collect::<Vec<_>>());
    assert!(t.models.iter().all(|m| m.turned.not_checked_on == [2]), "{:?}", t.models.iter().map(|m| &m.turned.not_checked_on).collect::<Vec<_>>());
}

/// With room for every map, every map is kept, as before; and with no map
/// for an edge wanted, a store as tight as both own maps less a byte keeps
/// the first and finds no room for the second, as `want` did.
#[test]
fn with_room_or_no_edge_the_maps_kept_are_as_before() {
    let (p, parts) = two_on_an_edge();
    let (own, edges) = maps_of(&p, &parts);
    let own_keys: Vec<String> = own.iter().map(|m| m.key().to_string()).collect();
    let edge_keys: Vec<String> = parts.iter().flat_map(|(placed, _)| keys(&p, placed)).collect();
    let mut roomy = Maps::bounded(own[0].bytes() + own[1].bytes() + edges.iter().sum::<usize>());
    roomy.want_beside(own_keys.clone(), edge_keys.clone());
    for (map, (placed, part)) in own.iter().zip(&parts) {
        roomy.keep(map.clone()).unwrap();
        give(&mut roomy, &p, part, placed);
    }
    assert_eq!(roomy.len(), 4);
    assert!(edge_keys.iter().all(|key| roomy.get(key).is_some()));
    for beside in [false, true] {
        let mut tight = Maps::bounded(own[0].bytes() + own[1].bytes() - 1);
        if beside {
            tight.want_beside(own_keys.clone(), Vec::new());
        } else {
            tight.want(own_keys.clone());
        }
        assert!(tight.keep(own[0].clone()).is_ok());
        assert!(tight.keep(own[1].clone()).is_err());
        assert!(matches!(tight.why_none(&own_keys[1]), Some(Unchecked::NoRoom)));
        assert!(tight.get(&own_keys[0]).is_some());
    }
}

/// The maps for an edge given after both own maps, with room for one of
/// them: the first is kept, the second finds no room, and neither own map
/// goes.
#[test]
fn a_map_for_an_edge_never_lets_an_own_map_go() {
    let (p, parts) = two_on_an_edge();
    let (own, edge_bytes) = own_maps(&p, &parts);
    let own_keys: Vec<String> = own.iter().map(|m| m.key().to_string()).collect();
    let edge_keys: Vec<String> = parts.iter().flat_map(|(placed, _)| keys(&p, placed)).collect();
    let mut maps = Maps::bounded(own[0].bytes() + own[1].bytes() + edge_bytes);
    maps.want_beside(own_keys.clone(), edge_keys.clone());
    for map in &own {
        maps.keep(map.clone()).unwrap();
    }
    for (placed, part) in &parts {
        give(&mut maps, &p, part, placed);
    }
    assert!(own_keys.iter().all(|key| maps.get(key).is_some()));
    assert!(maps.get(&edge_keys[0]).is_some());
    assert!(maps.get(&edge_keys[1]).is_none() && matches!(maps.why_none(&edge_keys[1]), Some(Unchecked::NoRoom)));
}
