//! The check against the parts in a list that turns the material: the part
//! as each side sees it, and what is left between two sides.
//!
//! - **The part as a side sees it** is the part's own map, made as the
//!   material first lay ([`ModelMap`]), brought into the frame of the side up
//!   by the very cell-to-cell rule the stock's views are brought across by
//!   ([`crate::views::Flip`]), so that part and stock agree cell for cell.
//!   With the face first underneath up, the part's underside, as its map
//!   holds it, is its top, upside down. A part is its top and its underside
//!   over a cell: what lies between them, an undercut, is not seen. The maps
//!   are kept from one taking through of the list to the next ([`Seen`]).
//! - **The check goes on after a turn**, against the part as the side up sees
//!   it, as it went before: what the stock holds over it, what each step cut
//!   into it, who cut. Every place said (`at`) is in the drawing's frame, the
//!   first lie, with the face first up or underneath up; with an edge up, on
//!   that edge's page ([`edge_maps::page_point`]); at a slant, on the page of
//!   the bar as it lies there ([`slant_maps`]).
//! - **With an edge up** the check is made against the part's map for that
//!   lie, made from its triangles and given with the maps
//!   ([`edge_maps`]), with its limits said there. Where that map is not at
//!   hand, the part is not checked on that side, and names it as not checked
//!   to the end of the list ([`end`]). What is left between the sides, what
//!   still joins and the tabs held are not said with an edge up at the end.
//! - **After a cut on an edge** they are said once a face is up again, from
//!   the stretches of material that cut leaves of each column ([`stands`]).
//!   An end of a stretch that an edge's cut made is known to a cell, so a
//!   thickness read from one is given with what it is said to
//!   ([`WebPlace::said_to`]), and is perhaps cut through where it is no more
//!   than that. The side of an edge's cut is said, not its step
//!   ([`edge_cuts`]). A place left between with such an end is said by its
//!   least ([`WebPlace::thinnest`]). Where a face's cut has broken into the
//!   edge's, all that stands beside the break is said on the part, with that
//!   fact, the hole's own wall too: no rule guesses which of it is a web. No
//!   step is told it stops short there, its cut having met the edge's
//!   ([`broken`]). A part those cuts leave
//!   joined nowhere is said to be free on the last step that cut on an edge
//!   ([`freed`]).
//! - **In a list with a slant** the stock is laid from the axis and read by
//!   the walk, which makes no stretches of a column: what is left between,
//!   what still joins and the tabs held are not said, at its quarter angles
//!   either ([`Unsaid::HasSlant`]). The check against the parts is made on the
//!   stock's own grids ([`laying`]), at its quarter angles and at each slant a
//!   step cuts on, there against the part's map for that slant
//!   ([`slant_maps`], with its limits; its end in [`slant_end`]); a side at a
//!   slant with no such map at hand is named as not checked.
//! - **Left between two sides** (`web`): a cell counts where a stretch of it
//!   is cut at both ends, from both faces or from an edge, material still
//!   stands, and no part checked holds material. Cells that count make places, a place a part's where it lies
//!   in a way through of the part, touches it, or reaches it through one cell
//!   that stands, not a tab's (a ledge a cell wide). The stock is read cell by
//!   cell ([`stands`]). Of each place, the later
//!   step of the list that cut there is found from the steps' own moves, as
//!   the simulation cuts them, and told how far it stops short.
//! - **What still joins a part** after the last step ([`joins`]), and **the
//!   tabs held against the stock** ([`tabs`]): which a later step cut into,
//!   and what is left of each.

use std::borrow::Cow;
use std::rc::Rc;

use serde::Serialize;

use crate::against::{Compared, Found, Grid, ModelMap, Places};
use crate::project::Project;
use crate::timeline::Worst;
use crate::turn::{Face, Lie, Lying, Slant};
use crate::views::Flip;
use laying::Laying;

pub(crate) mod asked;
mod broken;
mod edge_cuts;
pub mod edge_maps;
pub(crate) mod end;
mod freed;
pub(crate) mod joins;
pub mod laying;
pub mod round_maps;
pub(crate) mod shot;
mod slant;
mod slant_end;
pub(crate) mod slant_maps;
mod stands;
pub(crate) mod tabs;
pub(crate) mod web;

pub use joins::{Joint, JointKind, StillJoined, TabOf};
pub use tabs::{TabCut, TabsHeld};

/// The bit of a thinned cell of a snapshot's difference, beside those of
/// `crate::against` (`THIN_ON_PART` and the rest): its value is material
/// left between two sides, its thickness.
pub const THIN_BETWEEN: u8 = 16;

/// A part as the list leaves it, where the list turns the material. Nothing
/// of it in a list with no turn that counts.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnedCheck {
    /// One for each side of the list, by its number: side 1, side 2, and
    /// after a second turn over side 3, the face first up again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sides: Vec<SideCheck>,
    /// What is left between two sides at the part, where anything is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_between: Option<LeftBetween>,
    /// What still joins it to the rest of the stock after the last step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still_joined: Option<StillJoined>,
    /// What is not said of it where the material stood on an edge, or was
    /// turned to a slant, each in one short line ([`end`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_said: Vec<String>,
    /// The sides, by number, whose cuts it was not checked against: those
    /// the material stood on an edge on and a step cut on, where its map for
    /// that lie was not at hand ([`edge_maps`]: not given, refused, no room),
    /// and those cut with the bar at a slant where its map for that slant was
    /// not ([`slant_maps`]), or where no step cut anything from it and the bar
    /// has left it, so that how it stood there is not kept; named to the end of the list, whatever
    /// lie it ends on, since laid down again the faces see such a cut only where
    /// it breaks out of them. Their `sides` find nothing because nothing was
    /// looked for. Empty where every cut was checked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_checked_on: Vec<usize>,
    /// Why what is left between the sides, what still joins and the tabs
    /// held are not said, where they are not: `left_between` and
    /// `still_joined` are then empty because nothing was looked for. A fact,
    /// not a problem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub between_unsaid: Option<Unsaid>,
}

/// Why what is left between the sides is not said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unsaid {
    /// The material ends standing on an edge.
    EndsOnEdge,
    /// The list turns the bar to a slant, wherever in it, or as a step cuts:
    /// its stock is laid from the axis.
    HasSlant,
}

/// A part as one side of the list cuts it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideCheck {
    /// The side's number and what it is called, and the face of the
    /// material, as it first lay, that is up: None at a slant, where none is.
    pub side: usize,
    pub side_name: String,
    pub face: Option<Face>,
    /// The angle the bar is turned to on the side, in a list with a slant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<crate::axis::Angle>,
    /// The worst any step tied to the model of this side took of the part,
    /// the worst any facing of it did, and the worst any other drawn step of
    /// it did, each with the step.
    pub tied: Option<Worst>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faced: Option<Worst>,
    pub drawn: Option<Worst>,
    /// On the last side of its face: what the stock holds over the part seen
    /// from that face at the end of the list, a cell open where every view
    /// has it open, and where material is left on its level faces. Of an
    /// edge, material left only where more than a cell of it stands
    /// ([`edge_maps::least_left_on_edge`]), and in a list with a slant, of
    /// any face, only where more than two do
    /// ([`edge_maps::least_said_with_a_slant`]); places on the edge's page;
    /// where the last side of an edge is not checked, on the side whose map
    /// for that edge the end was read against, and of every cut on the edge.
    /// Of a slant, on the last side at it, as the bar stood when it was last
    /// turned there; places on the page of the bar as it lies so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<Compared>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub places: Option<Places>,
    /// The material stands on an edge on this side, a step cuts on it, and
    /// the part's map for that lie is not at hand; or the bar is at a slant
    /// and a step cuts on it, and that map is not, or nothing was cut from the
    /// slant and the bar has left it: what it cut is not checked against the part, here nor on a later
    /// side, so `tied`, `faced`, `drawn`, `end` and `places` are empty because nothing
    /// was looked for.
    /// False on an edge where no step cuts, and where the map is at hand.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_checked: bool,
}

/// What is left between two sides at a part, at the end of the list.
/// Lengths mm to a ten-thousandth, places and areas to a hundredth.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftBetween {
    /// How many places, the thickest of what stands over all of them, of
    /// either kind, and the area of all. `thickest_said_to`, `at`, `between`
    /// and `last_cut` are of where it stands.
    pub places: usize,
    pub thickest: f64,
    /// How far `thickest` is said to, where an end of it is a cut from an
    /// edge ([`WebPlace::thickest_said_to`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickest_said_to: Option<f64>,
    /// The least of what stands at the places an end of which is a cut from
    /// an edge ([`WebPlace::thinnest`]): the one to read of those, beside
    /// `thickest`, the one to read of places between two faces. `said_to` and
    /// `thinnest_at` are of it. None, and left out with them, where every place
    /// is between two faces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinnest: Option<f64>,
    /// How far `thinnest` is said to ([`WebPlace::said_to`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_to: Option<f64>,
    /// Any of its places is perhaps cut through
    /// ([`WebPlace::perhaps_cut_through`]). Left out where none is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub perhaps_cut_through: bool,
    /// Where `thinnest` stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinnest_at: Option<[f64; 2]>,
    /// Where `thickest` stands ([`WebPlace::thickest_at`], or
    /// [`WebPlace::at`] between two faces).
    pub at: [f64; 2],
    pub area: f64,
    /// The two sides that cut over one another there, by their numbers, the
    /// lower first: the same twice between two holes from one edge.
    pub between: [usize; 2],
    /// The later step of the list that cut there. Where that place is between
    /// two faces, with how far it stops short over every such place of the
    /// part it cut last at; with an edge's cut at an end, with how far it does
    /// at that place ([`LastCut`]), and none where a cut has broken into the
    /// edge's beside it.
    pub last_cut: Option<LastCut>,
    /// The largest places, at most [`crate::against::MOST_PLACES`].
    pub largest: Vec<WebPlace>,
}

/// One place left between two sides.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPlace {
    /// The thickest of what is left at it: the one to read between two faces.
    /// Where an end is a cut from an edge it is what stands beside a round
    /// hole's axis, where the hole's wall falls away, and says nothing of
    /// how near the two cuts come.
    pub thickest: f64,
    /// Where an end of it is a cut from an edge, the least of what is left
    /// at it, over a round hole's axis: the one to read there. None, and left
    /// out, of a place between two faces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinnest: Option<f64>,
    /// Beside `thinnest`, where `thickest` stands: of the cells as thick, the
    /// one nearest their middle. And how far it is said to, as `said_to` is
    /// of the one to read: none where both ends are exact there. Both left out
    /// of a place between two faces, whose `at` is of its thickest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickest_at: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickest_said_to: Option<f64>,
    /// How far the one to read is said to, mm: what stands may be thicker or
    /// thinner by as much. A cell of the stock for each end of it that a cut
    /// from an edge made, known to a cell only. None, and left out, where
    /// both ends are exact. The same beside every thickness said so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_to: Option<f64>,
    /// The place is perhaps cut through: at a cell of it, not only where the
    /// one to read is, what is left is no more than what that cell is said to.
    /// Left out where it is not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub perhaps_cut_through: bool,
    /// The face's cut has broken into the edge's cut beside it: what is left
    /// here stands beside an opening ([`broken`]), the hole's own wall falling
    /// away from it included, and has no `last_cut`: no step is told of it.
    /// Left out where it has not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub broken_into_beside: bool,
    /// Of the cells where it is as thick as the one to read, the one nearest
    /// their middle; `between` and `last_cut` of a place with an edge's cut
    /// at an end are read there.
    pub at: [f64; 2],
    pub area: f64,
    pub cells: usize,
    pub between: [usize; 2],
    pub last_cut: Option<LastCut>,
}

/// The later step of the list that cut at a place left between two sides.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastCut {
    pub step_id: String,
    pub side: usize,
    /// How far it stops short: the thickest of what stands where it cut
    /// last. And the depth from its own face that would meet the other
    /// side's cut everywhere there. At a place with an edge's cut at an end,
    /// the least of what stands where it cut last, and the depth that first
    /// meets the other side's cut there, as the cells have it.
    pub short_by: f64,
    /// How far that is said to ([`WebPlace::said_to`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_to: Option<f64>,
    pub meets: f64,
}

/// Of a step that stops short of another side's cut, what it is told: the
/// other side, in how many places, how far short at most, the depth that
/// would meet it everywhere, and where the thickest is. Of the places with an
/// edge's cut at an end that no cut has broken into beside them, where it cut last at any: how far short at least, the
/// depth that first meets it, and where that is. Of a step short of both,
/// the one whose `meets` is the greater; its warnings say both.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortOf {
    pub from_side: usize,
    pub places: usize,
    pub short_by: f64,
    /// How far that is said to ([`WebPlace::said_to`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_to: Option<f64>,
    pub meets: f64,
    pub at: [f64; 2],
}

/// After a turn, the difference from the parts of the face underneath, in
/// the frame of the side up and thinned as the underside is: per cell the
/// worst of its block, as seen from that face, and its bits, as
/// `against::thinned` gives them, with [`THIN_BETWEEN`].
#[derive(Debug, Clone)]
pub struct Below {
    pub against: Vec<f32>,
    pub kinds: Vec<u8>,
}

/// Two are the same when every cell is: "nothing here" is the same as itself.
impl PartialEq for Below {
    fn eq(&self, other: &Self) -> bool {
        self.kinds == other.kinds
            && self.against.len() == other.against.len()
            && self.against.iter().zip(&other.against).all(|(a, b)| a.to_bits() == b.to_bits())
    }
}

/// The parts as each side sees them, kept from one taking through of the
/// list to the next, and what the end of the list came to.
#[derive(Debug, Default, Clone)]
pub struct Seen {
    maps: Vec<SeenMap>,
    ends: Option<(u64, Rc<end::Ends>)>,
}

/// A part as a lie sees it, by the part's map's key, the lie, the face of
/// the part up, and the material's size as it first lay, to the bit: the
/// mirror reads the true size.
type SeenMap = (String, Lie, Face, [u64; 3], Rc<ModelMap>);

impl Seen {
    /// The part of `map` as the material lying as `lie` sees it with
    /// `face` of it up, of a material `size` large as it first lay: kept,
    /// or made; `used` keeps it.
    fn map(&mut self, used: &mut Vec<SeenMap>, map: &ModelMap, lie: Lie, face: Face, laying: &Laying) -> Rc<ModelMap> {
        let size = laying.size();
        let bits = size.map(f64::to_bits);
        let same = |(key, l, f, s, _): &&SeenMap| key == map.key() && *l == lie && *f == face && *s == bits;
        if let Some(made) = used.iter().find(same) {
            return made.4.clone();
        }
        let found = self.maps.iter().find(same).map(|kept| kept.4.clone());
        let seen = found.unwrap_or_else(|| {
            let grid = map.grid();
            let flip = Flip::on(Lie::FIRST, lie, grid.nx, grid.ny);
            let key = format!("{}|seen {:?} {face:?} {bits:?}", map.key(), lie.rotation());
            let lying = laying.at(lie.into());
            Rc::new(map.seen(key, lying, flip.window(map.window()), |i, j| flip.read(i, j), face == Face::Bottom, size[2] as f32))
        });
        used.push((map.key().to_string(), lie, face, bits, seen.clone()));
        seen
    }
}

/// The parts checked as each stretch of the list sees them: see [`seen`].
pub(crate) struct Kept<'m> {
    size: [f64; 3],
    grid: Option<Grid>,
    /// The list's stock is laid from the axis ([`crate::turn::laid_from_the_axis`]).
    from_the_axis: bool,
    /// The stock is a bar on the 4th axis: its sides are faces in words.
    on_axis: bool,
    /// Of each stretch, how the material lies; of each step, its stretch.
    lyings: Vec<Lying>,
    stretches: Vec<usize>,
    /// Of each stretch, each part with the face up, every part in every
    /// stretch, in the order of the parts checked; and with the face
    /// underneath, after a turn, none with an edge up.
    up: Vec<Vec<Up<'m>>>,
    below: Vec<Vec<Rc<ModelMap>>>,
    /// The parts as the round stock sees them, those at hand.
    round: Vec<(u32, &'m ModelMap)>,
}

/// A part as one stretch sees it with the face up.
enum Up<'m> {
    /// The part's own map, as the material first lies.
    Own,
    /// The part's own map read cell for cell: the face first up or the one
    /// underneath up, spun or not.
    Seen(Rc<ModelMap>),
    /// With an edge up or at a slant, its map for that, given with the maps
    /// ([`edge_maps`]).
    Given(&'m ModelMap),
    /// With an edge up or at a slant, no map for that at hand: the part is not
    /// checked in this stretch. A map of no cells on the grid as the material
    /// lies stands in its place, so that every stretch lists the same parts.
    Missing(Rc<ModelMap>),
}

/// The parts `checked` as each stretch of the list sees them, kept in
/// `cache` from the last time; with an edge up or at a slant, their maps
/// `edges` holds for that. In a list with no turn that counts, the
/// parts' own maps and nothing made.
pub(crate) fn seen<'m>(cache: &mut Seen, project: &Project, checked: &[(u32, &str, &'m ModelMap)], edges: &edge_maps::EdgeMaps<'m>) -> Kept<'m> {
    let stretches = crate::turn::stretches(project);
    let count = stretches.last().map_or(1, |last| last + 1);
    let mut lyings = vec![Lying::FIRST; count];
    for (stretch, lying) in stretches.iter().zip(crate::turn::lyings(project)) {
        lyings[*stretch] = lying;
    }
    let size = crate::views::size_of(project);
    let laying = Laying::of(project);
    let mut used = Vec::new();
    let (mut up, mut below) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for (stretch, lying) in lyings.iter().enumerate() {
        // No part is checked in a project with no drawing.
        let Some(laying) = &laying else {
            (up.push(Vec::new()), below.push(Vec::new()));
            continue;
        };
        // With an edge up or at a slant, the part's map for that, or none.
        let flat = lying.lie().filter(|lie| !crate::turn::unbuilt::on_edge(*lie));
        let Some(lie) = flat else {
            let grid = laying.at(*lying);
            let mut none: Option<Rc<ModelMap>> = None;
            let mut missing = || {
                let made = none.get_or_insert_with(|| Rc::new(ModelMap::of_placed(&[], grid, lying.size_in(project)[2], "none".into())));
                Up::Missing(made.clone())
            };
            // A map on another grid than the material's as it lies is none:
            // the part is named as not checked there, not read cell for cell
            // against a stock it does not fit.
            let of = |id: u32| edges.of(id, *lying).filter(|given| given.grid() == grid);
            up.push(checked.iter().map(|(id, _, _)| of(*id).map_or_else(&mut missing, Up::Given)).collect());
            below.push(Vec::new());
            continue;
        };
        let face = lie.up();
        up.push(checked.iter().map(|(_, _, map)| if lie == Lie::FIRST { Up::Own } else { Up::Seen(cache.map(&mut used, map, lie, face, laying)) }).collect());
        let under = crate::views::opposite(face);
        below.push(if stretch == 0 { Vec::new() } else { checked.iter().map(|(_, _, map)| cache.map(&mut used, map, lie, under, laying)).collect() });
    }
    // What this list does not see is let go; what the end came to stays,
    // under the key of the list it came from.
    cache.maps = used;
    let grid = checked.first().map(|(_, _, map)| map.grid());
    let on_axis = project.base.held.on_axis();
    Kept { size, grid, from_the_axis: crate::turn::laid_from_the_axis(project), on_axis, lyings, stretches, up, below, round: edges.round().to_vec() }
}

impl<'m> Kept<'m> {
    /// The parts checked with the face up of each stretch, as the check
    /// takes them: of each, its id, its name and its map.
    pub(crate) fn sides<'a>(&'a self, checked: &[(u32, &'a str, &'a ModelMap)]) -> Sides<'a>
    where
        'm: 'a,
    {
        let lists = self
            .up
            .iter()
            .map(|maps| {
                checked
                    .iter()
                    .zip(maps)
                    .map(|(&(id, name, own), seen)| {
                        let map: &'a ModelMap = match seen {
                            Up::Own => own,
                            Up::Seen(map) | Up::Missing(map) => map,
                            Up::Given(map) => map,
                        };
                        (id, name, map)
                    })
                    .collect()
            })
            .collect();
        Sides { kept: self, lists }
    }
}

/// The parts checked as each stretch sees them, for the timeline.
pub(crate) struct Sides<'a> {
    kept: &'a Kept<'a>,
    lists: Vec<Vec<(u32, &'a str, &'a ModelMap)>>,
}

impl<'a> Sides<'a> {
    /// The stretch of step `index`: that of the last step where `index` is
    /// past the end of the list.
    pub(crate) fn stretch(&self, index: usize) -> usize {
        let stretches = &self.kept.stretches;
        stretches.get(index.min(stretches.len().saturating_sub(1))).copied().unwrap_or(0)
    }

    /// The parts checked as step `index` sees them.
    pub(crate) fn list(&self, index: usize) -> &[(u32, &'a str, &'a ModelMap)] {
        &self.lists[self.stretch(index)]
    }

    /// Part `model` as the round stock sees it ([`round_maps`]). None where that
    /// is not at hand.
    pub(crate) fn round(&self, model: u32) -> Option<&'a ModelMap> {
        self.kept.round.iter().find(|(id, _)| *id == model).map(|(_, map)| *map)
    }

    /// Whether any part is at hand as the round stock sees it.
    pub(crate) fn any_round(&self) -> bool {
        !self.kept.round.is_empty()
    }

    /// Whether the list turns the material.
    pub(crate) fn turns(&self) -> bool {
        self.kept.lyings.len() > 1
    }

    /// Whether part `k` of those checked is not checked in stretch `now`:
    /// with an edge up or at a slant, its map for that not at hand.
    pub(crate) fn missing(&self, now: usize, k: usize) -> bool {
        matches!(self.kept.up.get(now).and_then(|parts| parts.get(k)), Some(Up::Missing(_)))
    }

    /// Whether any part is checked in stretch `now`.
    pub(crate) fn checks(&self, now: usize) -> bool {
        self.kept.up.get(now).is_some_and(|parts| parts.iter().any(|part| !matches!(part, Up::Missing(_))))
    }

    /// What the stock `stock` of stretch `now` holds over part `map`, `held`
    /// as the check found it with `smallest` and the floors `floors`: where
    /// material left is said from more than that ([`Sides::least_there`]),
    /// found again from there; else as found.
    pub(crate) fn held(&self, now: usize, stock: &crate::sim::HeightMap, map: &ModelMap, smallest: f64, floors: &[f32], held: Compared) -> Compared {
        match self.least_there(now, smallest, stock.cell) {
            Some(least) => edge_maps::held_from(stock, map, least, floors, held),
            None => held,
        }
    }

    /// The least material left said in stretch `now`, `smallest` the
    /// smallest difference said, on a grid of `cell` mm:
    /// [`Sides::least_there`]; else `smallest`.
    pub(crate) fn least(&self, now: usize, smallest: f64, cell: f64) -> f64 {
        self.least_there(now, smallest, cell).unwrap_or(smallest)
    }

    /// Where material left is not said from the smallest difference: in a
    /// list with a slant from [`edge_maps::least_said_with_a_slant`], in any
    /// stretch of it, and with an edge up from
    /// [`edge_maps::least_said_on_edge`].
    fn least_there(&self, now: usize, smallest: f64, cell: f64) -> Option<f64> {
        if self.kept.from_the_axis {
            return Some(edge_maps::least_said_with_a_slant(smallest, cell));
        }
        crate::turn::unbuilt::on_edge(self.lie(now)).then(|| edge_maps::least_said_on_edge(smallest, cell))
    }

    /// Whether the list is laid from the axis, and says nothing of what is left
    /// between its sides, of what still joins and of the tabs held.
    pub(crate) fn laid_from_the_axis(&self) -> bool {
        self.kept.from_the_axis
    }

    /// What such a list says of that, and what it tells a step with tabs: by
    /// its slant, or without one by its cuts that turn the bar.
    fn unsaid_words(&self) -> (&'static str, &'static str) {
        let slanted = self.kept.lyings.iter().any(|lying| lying.slant().is_some());
        if slanted { (slant::NOT_SAID, slant::OWN_TABS) } else { (slant::NOT_SAID_TURNING, slant::OWN_TABS_TURNING) }
    }

    /// The difference over `parts` thinned for the picture of the stock
    /// `stock` of stretch `now`, as [`crate::against::thinned`] makes it, or
    /// [`crate::against::rethinned`] over the region of `again`: with an edge
    /// up, and in a list with a slant, material left shown only where it is
    /// said ([`edge_maps::thinned_on_edge`]).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn thinned(
        &self,
        now: usize,
        stock: &crate::sim::HeightMap,
        parts: &[&ModelMap],
        cut_by: &[u8],
        asked: &[&[f32]],
        smallest: f64,
        stride: usize,
        again: Option<((&[f32], &[u8]), crate::against::Window)>,
    ) -> (Vec<f32>, Vec<u8>) {
        use crate::against::{rethinned, thinned};
        if let Some(least) = self.least_there(now, smallest, stock.cell) {
            return edge_maps::thinned_on_edge(stock, parts, cut_by, asked, smallest, least, stride, again);
        }
        match again {
            Some((last, region)) => rethinned(stock, parts, cut_by, asked, smallest, stride, last, region),
            None => thinned(stock, parts, cut_by, asked, smallest, stride),
        }
    }

    /// How the material lies in stretch `now`, one of the 24. A slant is none
    /// of them: whatever may ask at one asks [`Sides::slant`] before, and what
    /// goes unsaid in a list with a slant is given the first lie.
    fn lie(&self, now: usize) -> Lie {
        self.kept.lyings[now].lie().unwrap_or(Lie::FIRST)
    }

    /// How the material lies in stretch `now`, a slant among the ways.
    pub(crate) fn lying(&self, now: usize) -> Lying {
        self.kept.lyings[now]
    }

    /// The face up in stretch `now`: None at a slant.
    fn up(&self, now: usize) -> Option<Face> {
        self.kept.lyings[now].lie().map(Lie::up)
    }

    /// The slant the bar is at in stretch `now`: None in one of the 24 lies.
    fn slant(&self, now: usize) -> Option<Slant> {
        self.kept.lyings[now].slant()
    }

    /// Whether the bar is at a slant in stretch `now`.
    pub(crate) fn at_a_slant(&self, now: usize) -> bool {
        self.slant(now).is_some()
    }

    /// The angle the bar is at in stretch `now` of a list laid from the axis.
    fn angle(&self, now: usize) -> Option<crate::axis::Angle> {
        self.kept.lyings[now].angle().filter(|_| self.kept.from_the_axis)
    }

    /// A place of the material as it lies in stretch `now`, in the drawing's
    /// frame, to a hundredth: as it is before the first turn; with an edge
    /// up, on that edge's page ([`first_frame`]); at a slant, on the page of the
    /// bar as it lies there, where it is ([`slant_maps`]).
    pub(crate) fn point(&self, now: usize, at: [f64; 2]) -> [f64; 2] {
        match self.slant(now) {
            Some(_) => at.map(|v| rounded(v, 2)),
            None => first_frame(self.lie(now), self.kept.size, at),
        }
    }

    /// What follows a place of stretch `now` in a sentence, to say which page
    /// it is on: with an edge up, that edge ([`first_frame`]); at a slant, the
    /// angle; else nothing, the place being in the drawing's frame.
    pub(crate) fn page_said(&self, now: usize) -> String {
        if let Some(slant) = self.slant(now) {
            return format!(" with the bar turned to {}", slant.angle());
        }
        let lie = self.lie(now);
        if crate::turn::unbuilt::on_edge(lie) {
            format!(" on {} as it stands", lie.up().words_held(self.kept.on_axis))
        } else {
            String::new()
        }
    }

    /// What the check found as stretch `now` sees the part, with every place
    /// in the drawing's frame, or on the page of an edge or a slant
    /// ([`Sides::point`]).
    pub(crate) fn drawn(&self, now: usize, held: Compared, took: Option<Found>) -> (Compared, Option<Found>) {
        let found = |f: Option<Found>| f.map(|f| Found { at: self.point(now, f.at), ..f });
        (Compared { left: found(held.left), left_sloped: found(held.left_sloped), cut_into: found(held.cut_into) }, found(took))
    }

    /// The floors steps asked of part `model`, as stretch `now` sees the
    /// part with the face up: those asked from that face, or at that slant.
    pub(crate) fn asked<'x>(&self, now: usize, asked: &'x crate::asked::Asked, model: u32) -> Cow<'x, [f32]> {
        if let Some(slant) = self.slant(now) {
            return Cow::Borrowed(asked.of_slant(model, slant));
        }
        let face = self.lie(now).up();
        asked_as(self.lie(now), face, asked.of_face(model, face), self.kept.grid, self.kept.size)
    }
}

/// The floors asked of a part from `face`, `floors` as [`crate::asked::Asked`]
/// keeps them for that face (as the material first lay, for the face first
/// up; on the edge's page for an edge), with the material lying as `lie`:
/// each cell brought to where it lies. `grid` is the stock's as it first
/// lies, of a material `size` large then. None for a face no floors are kept
/// of.
pub(crate) fn asked_as<'x>(lie: Lie, face: Face, floors: &'x [f32], grid: Option<Grid>, size: [f64; 3]) -> Cow<'x, [f32]> {
    match (crate::turn::shapes::lie_of(face), grid) {
        _ if floors.is_empty() => Cow::Borrowed(&[]),
        (Some(kept), _) if kept == lie => Cow::Borrowed(floors),
        // An edge's page has a grid of its own.
        (Some(kept), Some(grid)) if crate::turn::shapes::is_edge(face) => {
            let page = grid.as_lying(kept, size);
            Cow::Owned(Flip::on(kept, lie, page.nx, page.ny).cells(floors))
        }
        (Some(kept), Some(grid)) => Cow::Owned(Flip::on(kept, lie, grid.nx, grid.ny).cells(floors)),
        _ => Cow::Borrowed(&[]),
    }
}

/// A place of the material lying as `lie`, of a material `size` large as it
/// first lay, in the drawing's frame, to a hundredth. Unchanged as it first
/// lay. Found by the turn back ([`Lie::inverse`]): a turn over undoes
/// itself, a spin a quarter round is undone by the spin the other way. With
/// an edge up, which has no place in the drawing's frame, on that edge's
/// page ([`edge_maps::page_point`]).
fn first_frame(lie: Lie, size: [f64; 3], at: [f64; 2]) -> [f64; 2] {
    if lie == Lie::FIRST {
        return at;
    }
    let [x, y] = if crate::turn::unbuilt::on_edge(lie) {
        edge_maps::page_point(lie, size, at)
    } else {
        let [w, h, _] = lie.size(size);
        lie.inverse().plan_point(at, w, h)
    };
    [rounded(x, 2), rounded(y, 2)]
}

/// Rounds to a number of decimals.
fn rounded(v: f64, decimals: i32) -> f64 {
    let scale = 10f64.powi(decimals);
    (v * scale).round() / scale + 0.0
}

/// How far a thickness is said to, as it is given: None where it is exact.
fn some_to(to: f64) -> Option<f64> {
    (to > 0.0).then(|| rounded(to, 4))
}

/// Whether a thickness, as it is given, is no more than what it is said to:
/// what has it is perhaps cut through. Never of an exact one.
fn perhaps(thick: f64, said_to: Option<f64>) -> bool {
    said_to.is_some_and(|to| thick <= to)
}

/// A length in words: to a hundredth, or to a ten-thousandth where it
/// is less than a hundredth, without zeros that say nothing.
fn said(v: f64) -> String {
    let text = if v < 0.01 { format!("{v:.4}") } else { format!("{v:.2}") };
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A length in words, rounded up to a hundredth: a depth cut to it meets;
/// what lies within a ten-thousandth of a hundredth is that hundredth.
fn said_up(v: f64) -> String {
    said((v * 100.0 - 0.01).ceil() / 100.0)
}

/// How far a thickness is said to in words, to go after it and a comma:
/// "to 0.05 mm,". Nothing where it is exact.
fn said_to(to: Option<f64>) -> String {
    to.map_or(String::new(), |to| format!("to {} mm,", said_up(to)))
}

/// The stock at the end of the list as the face first up sees it, in the
/// drawing's frame, a cell open where every view has it open: the stock's
/// own map before any turn. In a list with a slant on the grid of the stock
/// as it first lay there ([`laying`]).
pub(crate) fn first_face(stock: &crate::timeline::Workpiece) -> Cow<'_, crate::sim::HeightMap> {
    if stock.underside().is_none() || stock.lying() == Lying::FIRST {
        return Cow::Borrowed(&stock.map);
    }
    let Some((lie, map, _)) = stock.seen_from(Face::Top) else {
        return Cow::Borrowed(&stock.map);
    };
    if lie == Lie::FIRST {
        return Cow::Owned(map);
    }
    let flip = Flip::on(lie, Lie::FIRST, map.nx, map.ny);
    let ((nx, ny), z) = (flip.size(), flip.cells(&map.z));
    Cow::Owned(crate::sim::HeightMap { z, nx, ny, start: [0.0; 2], ..map })
}

#[cfg(test)]
mod tests;
