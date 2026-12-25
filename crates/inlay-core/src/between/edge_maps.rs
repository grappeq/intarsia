//! A part as the material stood on an edge sees it: a map made from the
//! part's triangles turned as the material is, and the check against it from
//! the side a cut was made on.
//!
//! - **Made from the triangles.** A part's own map is the part seen from the
//!   face first up, and a face up or underneath reads it cell for cell
//!   (`crate::views::Flip`). An edge sees what no cell of it holds: the part's
//!   side. So the part is set in the stock as it is placed, its triangles
//!   turned by the lie's rotation ([`triangles_turned`], which takes a
//!   rotation of any numbers), and a map made of them on the grid as the
//!   material then lies, with its thickness as it lies ([`edge_map`]). A part
//!   turned in its place by an angle that is no quarter turn needs no placing
//!   for it, and is checked from an edge as any other; its shapes seen from
//!   an edge stay refused (`crate::turn::place::Unlaid::Turned`).
//! - **Who makes it.** The list has no triangles when it checks: the page
//!   makes each part's map through `inlay-wasm`'s `model_map`, from the file's
//!   triangles, the placing and the project. In that same call the maps of
//!   the lies with an edge up the list cuts on ([`edge_lies`]) are made and
//!   kept beside it, each under a key of its own ([`edge_key`], [`give`]), and
//!   a part lacks its maps while one of them is neither kept nor refused
//!   ([`lacking`]). The list then finds them by their keys ([`EdgeMaps`]).
//!   They are wanted after the parts' own maps (`Maps::want_beside`): one
//!   gives way, as having no room, to a part's own map that would not fit
//!   beside it. Where one is not at hand (not given, refused, no room, or on
//!   another grid than the material as it lies), the part is not checked on
//!   that side, and says so (`crate::between::end`).
//! - **What the check says from an edge is what it says from a face**: what
//!   the stock holds over the part, and what each step cut into it, the view
//!   up and the part's map on one grid (`crate::against::check_part`). A cut
//!   said is a true cut: the view of the edge holds the cut to its grid, and
//!   what it took from the other views at the turn is rounded up, never
//!   down. Its limits, kept as the design names them:
//!   - **The step named may be the wrong one** where another side's cut shows
//!     in the view up: that view stands up to a cell fuller there, so a step
//!     that passes over it is told it took of the part what the other step
//!     took. The cut is true, and said from the other side too.
//!   - **How deep** is counted down from the part's top in that direction:
//!     where the part is hollow under that top, the depth said counts the
//!     hollow. At the part's edge as it is seen from there, where another
//!     face's cut can leave the columns empty, it is all the height of the
//!     part from its top there down to its lowest point.
//!   - **No second look at a face's cut.** A cut from above that goes
//!     sideways into an upright wall of the part is not seen from above (a
//!     wall between two cells gives nothing), and the edge's view holds the
//!     cut from above only to a cell, rounded up: it is still not said.
//!   - **Material left** seen from an edge is said, and shown in the picture
//!     of the stock, only where more than a cell of it stands
//!     ([`least_left_on_edge`], read through [`least_said_on_edge`]): read
//!     as it stands it would be said along every wall another side cut,
//!     since that side's cut shows up to a cell fuller.
//!   - **Cuts made before the edge came up** are taken into the edge's view
//!     at the turn, up to a cell more material, and so are said from the edge
//!     too, their depth counted along the edge's direction: a face's cut into
//!     the part shows in the edge's check of the stretch and at its end.
//! - **The end of the list** reads each edge a step cut on as it stood when
//!   it was last up (`Workpiece::as_last_up`), against the part's map for a
//!   lie with that edge up a step cut on, brought there by a spin on the bed
//!   where it was last up in another (`crate::between::end`). So a cut from
//!   another face after the edge went down is said on that face's side only,
//!   never as the edge's. It is said on the edge's last side; where that side
//!   lacks its map, on the side whose map it was read against, the side
//!   lacking it still named as not checked.
//! - **Where a place is said**: on the page of the edge it was cut on, the
//!   material seen from above after the one quarter turn that brings that
//!   edge up (`crate::turn::shapes::lie_of`), also where the edge is up and
//!   spun ([`page_point`]). Of the face first up and the one underneath, in
//!   the drawing's frame, as before.
//!
//! - **In a list with a slant** the same is made at 90 and 270 degrees, on the
//!   grids of a stock laid from the axis ([`super::laying`]), and material left
//!   is said, there and at 0 and 180, only where more than
//!   [`least_said_with_a_slant`] of it stands. The map for each slant a step
//!   cuts on is wanted, given and found here with those for the edges, and is
//!   made in [`super::slant_maps`].
//!
//! What is left between the sides, what still joins and the tabs held are
//! said after a cut on an edge once a face is up again, and are not with an
//! edge up at the end (`crate::between::end`); a glue-up, a sawing off and an
//! inlay's steps stay refused with an edge up and once an edge has been cut
//! (`crate::turn::unbuilt`).

use super::laying::Laying;
use super::slant_maps::{lyings_cut_on, slant_key, slant_map};
use crate::against::{self, map_key, valid_key, Compared, Grid, Maps, ModelMap, Window};
use crate::model::Triangle;
use crate::project::{PlacedModel, Project};
use crate::sim::HeightMap;
use crate::turn::place::{point_as_lying, triangles_turned};
use crate::turn::{Lie, Lying};

/// The lies with an edge up the list of `project` cuts on, each once, in the
/// order of the list: the lie of each step that cuts (not done by hand, no turn
/// on the 4th axis, not suppressed) with an edge up. A stretch on an edge where no step cuts took
/// nothing of the part and wants no map. None in a list that never stands
/// the material on an edge; a slant is none of them.
pub fn edge_lies(project: &Project) -> Vec<Lie> {
    lyings_cut_on(project).into_iter().filter_map(Lying::lie).collect()
}

/// The key the map of a part placed as `placed` is kept by, as the material
/// lying as `lie` sees it: the key of its own map on the first lie's `grid`
/// in a stock `size` large as it first lay ([`map_key`]), with the lie and
/// the size to the bit, which the turned frame hangs on.
pub fn edge_key(placed: &PlacedModel, grid: Grid, size: [f64; 3], lie: Lie) -> String {
    format!("{}|lie {:?}|size {:?}", map_key(placed, grid, size[2]), lie.rotation(), size.map(f64::to_bits))
}

/// The map of a part as the material lying as `lie` sees it: `triangles` are
/// those of the model's file, or of the body placed, as [`PlacedModel::place`]
/// takes them; `grid` is the stock's as it first lies and `size` its size
/// then. On the grid as the material lies ([`Grid::as_lying`]), its heights
/// below the face up, the material as thick as it lies. Fails as
/// [`ModelMap::new`] does.
pub fn edge_map(triangles: &[Triangle], placed: &PlacedModel, grid: Grid, size: [f64; 3], lie: Lie) -> Result<ModelMap, String> {
    map_on(triangles, placed, grid.as_lying(lie, size), size, lie, edge_key(placed, grid, size, lie))
}

/// [`edge_map`] on `grid`, the grid as the material lies as `lie`, kept by
/// `key`.
fn map_on(triangles: &[Triangle], placed: &PlacedModel, grid: Grid, size: [f64; 3], lie: Lie, key: String) -> Result<ModelMap, String> {
    let part = set_in_the_stock(triangles, placed)?;
    let rotation = lie.rotation().map(|row| row.map(f64::from));
    Ok(turned_map(&part, rotation, size, grid, lie.size(size)[2], key))
}

/// The triangles of a part placed as `placed`, set in the stock as it first
/// lay. Fails as [`ModelMap::new`] does.
pub(super) fn set_in_the_stock(triangles: &[Triangle], placed: &PlacedModel) -> Result<Vec<Triangle>, String> {
    placed.validate()?;
    let part = placed.place(triangles);
    if part.is_empty() && !triangles.is_empty() {
        return Err(format!("part \"{}\": a corner of its triangles is not a number, so it has no map", placed.name));
    }
    Ok(part)
}

/// The map of `part`, triangles set in the stock mm above its bottom as the
/// material first lay, turned by `rotation`, any turn, with the material
/// `size` large as it first lay ([`triangles_turned`]): on `grid`, the grid
/// of the material as it then lies, in a stock `thickness` thick as it lies,
/// kept by `key`. What a map is made of, at any angle.
pub fn turned_map(part: &[Triangle], rotation: [[f64; 3]; 3], size: [f64; 3], grid: Grid, thickness: f64, key: String) -> ModelMap {
    ModelMap::of_placed(&triangles_turned(part, rotation, size), grid, thickness, key)
}

/// The key of the map a list laid as `laying` wants of a part as the material
/// lies as `lying`: of an edge [`edge_key`], and in a list with a slant one of
/// its own, its grid being another; of a slant [`slant_key`].
fn key_in(laying: &Laying, placed: &PlacedModel, lying: Lying) -> String {
    let lie = match lying {
        Lying::Lie(lie) => lie,
        Lying::Slant(slant) => return slant_key(laying, placed, slant),
    };
    let key = edge_key(placed, laying.first(), laying.size(), lie);
    if laying.from_the_axis() { key + "|laid from the axis" } else { key }
}

/// The keys of the maps a part placed as `placed` wants for the list of
/// `project`: one for each edge and each slant of [`lyings_cut_on`]. None for a
/// part that is not a valid one, and in a project with no drawing.
pub fn keys(project: &Project, placed: &PlacedModel) -> Vec<String> {
    let Some(laying) = Laying::of(project) else {
        return Vec::new();
    };
    if valid_key(placed, laying.first(), laying.size()[2]).is_err() {
        return Vec::new();
    }
    lyings_cut_on(project).into_iter().map(|lying| key_in(&laying, placed, lying)).collect()
}

/// Whether a part placed as `placed` lacks a map its list wants for an edge or
/// a slant that can still be given: one neither kept in `maps` nor known to be
/// impossible to have.
pub fn lacking(maps: &Maps, project: &Project, placed: &PlacedModel) -> bool {
    let keys = keys(project, placed);
    !maps.lacking(&keys).is_empty()
}

/// Makes and keeps in `maps` each map a part placed as `placed` wants for an
/// edge or a slant of the list of `project`, `triangles` being the model's, that `maps`
/// neither keeps nor knows it cannot have. One that cannot be made is
/// remembered as refused, with why; one that finds no room is not kept, and
/// `maps` says so where it is wanted.
pub fn give(maps: &mut Maps, project: &Project, triangles: &[Triangle], placed: &PlacedModel) {
    let Some(laying) = Laying::of(project) else {
        return;
    };
    for lying in lyings_cut_on(project) {
        let key = key_in(&laying, placed, lying);
        if maps.get(&key).is_some() || maps.why_none(&key).is_some() {
            continue;
        }
        let made = match lying {
            Lying::Lie(lie) => map_on(triangles, placed, laying.at(lying), laying.size(), lie, key.clone()),
            Lying::Slant(slant) => slant_map(triangles, placed, &laying, slant, key.clone()),
        };
        match made {
            Ok(map) => {
                // No room is remembered by `maps` itself.
                let _ = maps.keep(map);
            }
            Err(why) => maps.refuse(key, why),
        }
    }
}

/// The maps of the parts checked for the edges and the slants a list cuts
/// on, those at hand, found by their keys.
#[derive(Default)]
pub(crate) struct EdgeMaps<'m> {
    found: Vec<(u32, Lying, &'m ModelMap)>,
    /// Those for the round stock of a list that cuts while the bar turns
    /// ([`super::round_maps`]).
    round: Vec<(u32, &'m ModelMap)>,
}

impl<'m> EdgeMaps<'m> {
    /// None at hand.
    pub(crate) fn none() -> EdgeMaps<'m> {
        EdgeMaps::default()
    }

    /// Of the parts `checked` of `project`, by their ids, the maps `maps`
    /// keeps for each edge and each slant of [`lyings_cut_on`].
    pub(crate) fn given(project: &Project, maps: Option<&'m Maps>, checked: &[(u32, &str, &ModelMap)]) -> EdgeMaps<'m> {
        let (Some(maps), Some(laying), Some(design)) = (maps, Laying::of(project), project.design.as_ref()) else {
            return EdgeMaps::none();
        };
        let mut found = Vec::new();
        for lying in lyings_cut_on(project) {
            for (id, _, _) in checked {
                let Some(placed) = design.models.iter().find(|m| m.id == *id) else { continue };
                if let Some(map) = maps.get(&key_in(&laying, placed, lying)) {
                    found.push((*id, lying, map));
                }
            }
        }
        EdgeMaps { found, round: super::round_maps::found(project, maps, checked) }
    }

    /// The map of part `model` as the material lying as `lying` sees it, where
    /// it is at hand.
    pub(crate) fn of(&self, model: u32, lying: Lying) -> Option<&'m ModelMap> {
        self.found.iter().find(|(id, l, _)| *id == model && *l == lying).map(|(_, _, map)| *map)
    }

    /// The parts as the round stock sees them, by their ids, those at hand.
    pub(crate) fn round(&self) -> &[(u32, &'m ModelMap)] {
        &self.round
    }

    /// What the check hangs on of them: each at hand, by its part and its
    /// key. Empty where none is.
    pub(crate) fn key(&self) -> String {
        let all = self.found.iter().map(|(id, _, map)| (id, map)).chain(self.round.iter().map(|(id, map)| (id, map)));
        all.map(|(id, map)| format!("{id}:{}", map.key())).collect::<Vec<_>>().join("\n")
    }
}

/// The least material left over a part that is said seen from an edge, on a
/// grid of `cell` mm: more than a cell. Another side's cut shows in the view
/// of an edge up to a cell fuller than it is (`crate::views`, the cubes), so
/// material read as it stands would be said along every wall another side
/// cut. The one place of the rule: to say none of it from an edge, give
/// `f64::INFINITY` here. The owner's choice of 2026-12-21, over saying none
/// of it from an edge.
pub(crate) fn least_left_on_edge(cell: f64) -> f64 {
    cell + 1e-4
}

/// The least material left over a part that is said or shown seen from an
/// edge, `smallest` being the smallest difference said, on a grid of `cell`
/// mm: no less than [`least_left_on_edge`]. Every reader of material left
/// from an edge goes through this: what the check holds, the places, the
/// end of the list and the picture of the stock.
pub(crate) fn least_said_on_edge(smallest: f64, cell: f64) -> f64 {
    smallest.max(least_left_on_edge(cell))
}

/// How many cells of material have to stand over a part to be said, in a list
/// with a slant, whose views are read from one another by the walk. **Measured**
/// (`tests/slant_steep.rs`, and "Measured" in `docs/design/setups-plan.md`):
/// over a part cut exactly to its surface from one direction and seen from
/// another, less than two cells stand falsely, 1.8 at the most, whatever the
/// cell.
///
/// - A box of the walk is a cell high, and a cell cut from another direction
///   sticks out past the surface by up to half its diagonal, 0.71 of a cell.
/// - How steep a wall is does not add to it: material left is counted from the
///   highest of the part's nine cells, which beside a wall is a cell further up
///   it, as far as the stock is said past it.
/// - **What it does not cover**: a sharp edge of the part, its two faces
///   meeting at less than about 45 degrees. It falls between two cells of the
///   part's map, and up to 2.5 cells were found over one of 30 degrees.
const CELLS_LEFT_WITH_A_SLANT: f64 = 2.0;

/// The least material left over a part that is said or shown in a list with a
/// slant, from any direction, `smallest` being the smallest difference said,
/// on a grid of `cell` mm: more than two cells. There what
/// [`least_said_on_edge`] is of an edge, and its quarter angles too, which are
/// read by the walk as well.
pub(crate) fn least_said_with_a_slant(smallest: f64, cell: f64) -> f64 {
    smallest.max(CELLS_LEFT_WITH_A_SLANT * cell + 1e-4)
}

/// What the stock holds over a part where material left is said from `least`
/// up ([`least_said_on_edge`], [`least_said_with_a_slant`]), `held` as the
/// check found it with a smaller difference: its cut into the part as found,
/// its material left found again. `floors` are those asked, as the check took
/// them.
pub(crate) fn held_from(stock: &HeightMap, map: &ModelMap, least: f64, floors: &[f32], held: Compared) -> Compared {
    if held.left.is_none() && held.left_sloped.is_none() {
        return held;
    }
    let again = against::check_part(stock, map, least, floors, None, None, |_, _, _| {}).0;
    Compared { left: again.left, left_sloped: again.left_sloped, ..held }
}

/// The difference over `parts` thinned for the picture of the stock seen
/// from an edge, as [`against::thinned`] makes it, or [`against::rethinned`]
/// over the region of `again` from the picture before: a cut into a part
/// from `smallest`, as the check says it, and material left from `least`,
/// [`least_said_on_edge`], or in a list with a slant from any direction
/// [`least_said_with_a_slant`], so that
/// the picture shows no material the words do not say.
#[allow(clippy::too_many_arguments)]
pub(crate) fn thinned_on_edge(
    stock: &HeightMap,
    parts: &[&ModelMap],
    cut_by: &[u8],
    asked: &[&[f32]],
    smallest: f64,
    least: f64,
    stride: usize,
    again: Option<((&[f32], &[u8]), Window)>,
) -> (Vec<f32>, Vec<u8>) {
    let take = |smallest: f64| match again {
        Some((last, region)) => against::rethinned(stock, parts, cut_by, asked, smallest, stride, last, region),
        None => against::thinned(stock, parts, cut_by, asked, smallest, stride),
    };
    let (mut worst, mut kinds) = take(smallest);
    let (left, left_kinds) = take(least);
    // A block with no cut into a part holds what is left from `least`: the
    // most of it there where that comes to `least`, else nothing.
    for (b, worst) in worst.iter_mut().enumerate() {
        if !(*worst < 0.0) {
            *worst = left[b];
            kinds[b] = left_kinds[b];
        }
    }
    (worst, kinds)
}

/// A place seen from above with the material lying as `lie`, an edge up, of
/// a material `size` large as it first lay, on that edge's page: where it
/// lies once the material is turned to lie as the page lays it
/// ([`crate::turn::shapes::lie_of`]), not spun. Taken through the first lie
/// on the face up; a lie and its page share the face up, so only a spin on
/// the bed lies between them.
pub(crate) fn page_point(lie: Lie, size: [f64; 3], [x, y]: [f64; 2]) -> [f64; 2] {
    let page = crate::turn::shapes::lie_of(lie.up()).unwrap_or(lie);
    if page == lie {
        return [x, y];
    }
    let lying = lie.size(size);
    let first = point_as_lying(lie.inverse(), lying, [x, y, lying[2]]).expect("a lie keeps the axes");
    let [px, py, _] = point_as_lying(page, size, first).expect("a lie keeps the axes");
    [px, py]
}
