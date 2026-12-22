//! A part at the end of a list that turns the material: side by side, and
//! what is left between two sides, with the step told it stops short.

use std::rc::Rc;

use super::edge_cuts::EdgeCuts;
use super::joins::{still_joined, Joins};
use super::stands::{EndAt, Stands, Stretch};
use super::tabs::{self, TabsHeld};
use super::web::{self, List, Place};
use super::{asked_as, first_frame, perhaps, rounded, said, said_to, said_up, some_to, LastCut, LeftBetween, Seen, ShortOf, SideCheck, Sides, TurnedCheck, WebPlace};
use crate::against::{self, Compared, Place as LeftPlace, Places, MOST_PLACES};
use crate::asked::Asked;
use crate::project::Project;
use crate::sim::HeightMap;
use crate::timeline::{StepRun, StockFile, Workpiece, Worst};
use crate::turn::{side_name, Face, Lie};
use crate::views::opposite;

/// Cells within this of the thickest, mm, are where it is thickest.
const MOST_HAIR: f32 = 1e-4;

/// What the end of a list that turns the material came to. Nothing of it in
/// a list with no turn that counts.
#[derive(Debug, Default, Clone)]
pub(crate) struct Ends {
    /// Of each part checked, in their order: what is said of it side by
    /// side, and what the stock holds over it seen from the face first up.
    parts: Vec<TurnedCheck>,
    end: Vec<Compared>,
    /// The steps that stop short of another side's cut, by their places in
    /// the list: what each is told, as data and in words.
    short: Vec<(usize, ShortOf, String)>,
    /// The steps with tabs, by their places in the list: what is held of
    /// them, and what each is warned of.
    tabs: Vec<(usize, TabsHeld, Vec<String>)>,
}

impl Ends {
    /// What is said of part `k` of those checked.
    pub(crate) fn part(&self, k: usize) -> TurnedCheck {
        self.parts.get(k).cloned().unwrap_or_default()
    }

    /// What the stock holds over part `k` at the end, seen from the face
    /// first up; None in a list with no turn that counts.
    pub(crate) fn end(&self, k: usize) -> Option<Compared> {
        self.end.get(k).copied()
    }

    /// Tells each step that stops short of another side's cut so, at the
    /// end of the list: not kept with what the step came to, since a later
    /// step can cut what stands away.
    pub(crate) fn tell(&self, steps: &mut [StepRun]) {
        for (index, short, said) in &self.short {
            if let Some(went) = steps.get_mut(*index) {
                went.warnings.push(said.clone());
                went.short_of = Some(short.clone());
            }
        }
        for (index, held, said) in &self.tabs {
            if let Some(went) = steps.get_mut(*index) {
                went.warnings.extend(said.iter().cloned());
                went.tabs_held = Some(held.clone());
            }
        }
    }
}

/// What [`ends`] reads: the list as it went and the stock it left.
pub(crate) struct End<'a> {
    pub project: &'a Project,
    pub stock: &'a Workpiece,
    /// The stock at the end seen from the face first up, in the drawing's
    /// frame (`super::first_face`).
    pub first: &'a HeightMap,
    pub steps: &'a [StepRun],
    pub files: &'a [StockFile],
    pub asked: &'a Asked,
    pub smallest: f64,
}

/// What the end of the list comes to, for the parts as `sides` sees them:
/// kept in `cache` by `key`, which names the list and the check. Nothing in
/// a list that has not turned the material by its end; of the parts nothing
/// where it checks none.
pub(crate) fn ends(cache: &mut Seen, key: u64, sides: &Sides, at: End) -> Rc<Ends> {
    if !sides.turns() || at.steps.is_empty() || at.stock.underside().is_none() {
        return Rc::new(Ends::default());
    }
    if let Some((_, kept)) = cache.ends.as_ref().filter(|(k, _)| *k == key) {
        return kept.clone();
    }
    let made = Rc::new(made(sides, &at));
    cache.ends = Some((key, made.clone()));
    made
}

/// A place left between the sides as it is said, with what is found of the
/// later step that cut there.
struct Found {
    place: Place,
    out: WebPlace,
    later: Option<Later>,
}

/// The later step that cut at a place, from the face up or the one
/// underneath, by its index: the side of the other cut, how far it stops
/// short of it and how far that is said to, and the depth that meets.
#[derive(Clone, Copy)]
struct Later {
    index: usize,
    other: usize,
    short_by: f64,
    said_to: Option<f64>,
    meets: f64,
}

fn made(sides: &Sides, at: &End) -> Ends {
    let (project, stock) = (at.project, at.stock);
    let stretches = crate::turn::stretches(project);
    let now = sides.stretch(at.steps.len() - 1);
    let size = sides.kept.size;
    let lies = &sides.kept.lies;
    let Some(stands) = Stands::of(stock) else {
        return Ends::default();
    };
    // Where the material stood on an edge: what is not said.
    let unsaid = not_said(sides, at, now);
    let quiet = unsaid.why.is_some();
    // The tabs of the steps, held against the stock: not left between the
    // sides. Those of a step cut standing on an edge are not held.
    let step_lies = crate::turn::lies(project);
    let list = List { lies: &step_lies, steps: at.steps, files: at.files, size };
    let tabs = if quiet { Vec::new() } else { tabs::tabs(&list, &stands, sides.lie(now)) };
    let held = tabs::of_steps(&tabs, project, at.steps);
    let on_edge: Vec<&str> = if quiet { Vec::new() } else { tabs_on_edge(project, &list) };
    if sides.lists[0].is_empty() {
        return Ends { tabs: held, ..Ends::default() };
    }
    // The stock seen from the face first up and the one underneath, as it
    // was last cut from there, every view counted; and from each edge a step
    // cut on, as it stood when that edge was last up: what each edge's cuts
    // took, and no later cut from another face, which is said on its own
    // side.
    let faces: Vec<(Face, Option<(Lie, HeightMap, Vec<u8>)>)> = [Face::Top, Face::Bottom].into_iter().map(|face| (face, stock.seen_from(face))).collect();
    // An edge a step cut on is never dropped for want of its view: where
    // there is none, its sides are named as not checked (`blind`). None is
    // not met through a list: every turn puts the view of the face going
    // down aside and keeps it until that face comes up again
    // (`Workpiece::turn`), and a turn is never refused, so a face up on a
    // side at or before `now` is up or aside.
    let edges: Vec<(Face, Option<(Lie, HeightMap)>)> = Face::ALL
        .into_iter()
        .filter(|&face| crate::turn::shapes::is_edge(face) && unsaid.stood.iter().any(|&s| lies[s - 1].up() == face))
        .map(|face| (face, stock.as_last_up(face)))
        .collect();
    let found = if quiet { Vec::new() } else { left_between(sides, at, now, &list, &stands, &tabs::mask(&tabs, stock.map.z.len())) };
    let tab_of: std::collections::HashMap<usize, usize> =
        tabs.iter().enumerate().flat_map(|(k, tab)| tab.cells.iter().map(move |&c| (c, k))).collect();
    let ids: Vec<String> = at.steps.iter().map(|went| went.step_id.clone()).collect();
    let numbers = crate::turn::side_numbers(project);
    let joins = Joins { stock: &stands, sides, now, tabs: &tabs, tab_of: &tab_of, ids: &ids, numbers: &numbers };
    let mut parts = Vec::new();
    let mut end = Vec::new();
    for (k, &(model, _, own)) in sides.lists[0].iter().enumerate() {
        let floors = at.asked.of(model);
        end.push(against::check_part(at.first, own, at.smallest, floors, None, None, |_, _, _| {}).0);
        let mut side_checks = Vec::new();
        // The edges whose end could not be read against the part's map for
        // them: on another grid than the stock seen from there, or with no
        // view of them.
        let mut blind: Vec<Face> = Vec::new();
        // Of each edge a step cut on, what its end comes to and the side it
        // is said on: the last side of that edge; or, where that side is
        // named as not checked, the side whose map it was read against, so
        // that the end is read wherever a map for the edge is at hand, and
        // said on a side that is checked. The side named stays named: its
        // steps were not checked one by one.
        let mut edge_ends: Vec<(usize, Compared, Places)> = Vec::new();
        for (face, view) in &edges {
            let Some(last) = (0..=now).rev().find(|&s| lies[s].up() == *face) else { continue };
            let read = match view {
                Some(view) => edge_end(sides, at, k, model, *face, view, now),
                None => Some((last, Err(()))),
            };
            match read {
                Some((read_on, Ok((end, places)))) => {
                    let named = unsaid.stood.contains(&(last + 1)) && sides.missing(last, k);
                    edge_ends.push((if named { read_on } else { last }, end, places));
                }
                Some((_, Err(()))) => blind.push(*face),
                None => {}
            }
        }
        for (stretch, lie) in lies.iter().enumerate().take(now + 1) {
            let face = lie.up();
            let worst = |tied: bool| {
                at.steps
                    .iter()
                    .enumerate()
                    .filter(|(i, went)| stretches.get(*i) == Some(&stretch) && !went.by_hand && went.tied == tied)
                    .filter_map(|(_, went)| {
                        let cut = went.against.iter().find(|a| a.model == model)?.cut_into?;
                        Some(Worst { found: cut, step_id: went.step_id.clone() })
                    })
                    .fold(None, |most: Option<Worst>, w| match most {
                        Some(m) if m.found.most >= w.found.most => Some(m),
                        _ => Some(w),
                    })
            };
            let last_of_face = !lies[stretch + 1..=now].iter().any(|later| later.up() == face);
            // After a cut standing on an edge, a face read here is up to a
            // cell fuller than the material where that cut shows through it,
            // and does not show it at all where it stays inside: that cut is
            // held against the part from its own edge, where the part's map
            // for it is at hand, and is not checked where it is not
            // (`not_checked`). With an edge up, the part as that lie sees it
            // (`super::edge_maps`), read once for the edge above, on the
            // side found there ([`edge_end`]).
            let named = unsaid.stood.contains(&(stretch + 1)) && sides.missing(stretch, k);
            let (end, places) = if crate::turn::unbuilt::on_edge(*lie) {
                match edge_ends.iter().position(|(on, ..)| *on == stretch) {
                    Some(said_on) => {
                        let (_, end, places) = edge_ends.swap_remove(said_on);
                        (Some(end), Some(places))
                    }
                    None => (None, None),
                }
            } else {
                let seen = faces.iter().find(|(f, _)| *f == face).and_then(|(_, seen)| seen.as_ref());
                match seen.filter(|_| last_of_face) {
                    Some((lie, from, _)) => {
                        let map = sides.lists[stretch][k].2;
                        let floors = asked_as(*lie, face, at.asked.of_face(model, face), sides.kept.grid, size);
                        let held = against::check_part(from, map, at.smallest, &floors, None, None, |_, _, _| {}).0;
                        let mut places = against::places(from, map, at.smallest);
                        places.largest = places.largest.iter().map(|p| LeftPlace { at: first_frame(*lie, size, p.at), ..*p }).collect();
                        (Some(sides.drawn(stretch, held, None).0), Some(places))
                    }
                    None => (None, None::<Places>),
                }
            };
            side_checks.push(SideCheck {
                side: stretch + 1,
                side_name: side_name(stretch + 1),
                face,
                tied: worst(true),
                drawn: worst(false),
                end,
                places,
                not_checked: named,
            });
        }
        // The sides on an edge whose cuts this part was not checked against:
        // its map for that lie not at hand, or that edge blind at the end.
        let not_checked_on: Vec<usize> = unsaid.stood.iter().copied().filter(|&s| sides.missing(s - 1, k) || blind.contains(&lies[s - 1].up())).collect();
        for side in side_checks.iter_mut().filter(|side| not_checked_on.contains(&side.side)) {
            side.not_checked = true;
        }
        let loose = at.steps.iter().any(|went| went.cut_loose.iter().any(|l| l.model == model));
        let joined = (!quiet).then(|| still_joined(sides.lists[now][k].2, loose, &joins));
        parts.push(TurnedCheck {
            sides: side_checks,
            left_between: of_part(&found, k),
            still_joined: joined,
            not_said: unsaid.lines(&not_checked_on, &on_edge),
            not_checked_on,
            between_unsaid: unsaid.why,
        });
    }
    let short = told(&found, at.steps);
    Ends { parts, end, short, tabs: held }
}

/// What an edge's end comes to and its places, or Err where it could not be
/// read ([`edge_end`]).
type EdgeRead = Result<(Compared, Places), ()>;

/// What the stock holds over part `k`, of id `model`, seen from the edge
/// `face` at the end of the list: `view` is the stock as that edge stood
/// when it was last up, and the lie it was up in. Read against the part's
/// map for a lie with that edge up, at hand, which only a lie a step cut on
/// has: that of `view` where it is one, else the last such, the view
/// brought into its frame by the spin on the bed between them. The places on
/// the edge's page, material left from [`super::edge_maps::least_said_on_edge`].
/// With the side whose map it was read against, by its index in the list's
/// stretches. None where no map for that edge is at hand: each side a step
/// cut on with it up then names the part as not checked. Err where the view
/// is not on the map's grid: to be named so too. Err is not met through a
/// list: a map at hand is on the part's own grid as the material lies
/// (`Sides`), and the part's own map on the stock's (`crate::timeline`).
fn edge_end(sides: &Sides, at: &End, k: usize, model: u32, face: Face, (up, view): &(Lie, HeightMap), now: usize) -> Option<(usize, EdgeRead)> {
    let (lies, size) = (&sides.kept.lies, sides.kept.size);
    let at_hand = |s: &usize| lies[*s].up() == face && !sides.missing(*s, k);
    let stretch = (0..=now).rev().filter(at_hand).find(|&s| lies[s] == *up).or_else(|| (0..=now).rev().find(at_hand))?;
    let (lie, map) = (lies[stretch], sides.lists[stretch][k].2);
    let spun;
    let from = if lie == *up {
        view
    } else {
        let flip = crate::views::Flip::on(*up, lie, view.nx, view.ny);
        let (nx, ny) = flip.size();
        let start = sides.kept.grid.map_or(view.start, |grid| grid.as_lying(lie, size).start);
        spun = HeightMap { z: flip.cells(&view.z), cell: view.cell, nx, ny, start };
        &spun
    };
    if !map.grid().fits(from) {
        return Some((stretch, Err(())));
    }
    let floors = asked_as(lie, face, at.asked.of_face(model, face), sides.kept.grid, size);
    let held = against::check_part(from, map, at.smallest, &floors, None, None, |_, _, _| {}).0;
    let held = sides.held(stretch, from, map, at.smallest, &floors, held);
    let mut places = against::places(from, map, sides.least(stretch, at.smallest, from.cell));
    places.largest = places.largest.iter().map(|p| LeftPlace { at: first_frame(lie, size, p.at), ..*p }).collect();
    Some((stretch, Ok((sides.drawn(stretch, held, None).0, places))))
}

/// What a step cut on a side the material stands on an edge on is not held
/// against the part, there nor once laid down again, where the part's map
/// for that lie is not at hand (`super::edge_maps`): the faces see such a
/// cut only where it breaks out of them, and then to a cell.
pub const NOT_CHECKED_ON_EDGE: &str = "What was cut standing on an edge is not checked against the part where the part as that edge sees it was not at hand";

/// What is left between the sides, what still joins a part and the tabs held
/// are not said with an edge up at the end of the list.
pub const NOT_SAID_ON_EDGE: &str = "What is left between the sides, what still joins and the tabs held are not said: the material ends standing on an edge.";

/// The tabs a step cut standing on an edge are not held against the stock
/// once a face is up: they are no columns of a face's view.
pub const TABS_ON_EDGE: &str = "The tabs cut standing on an edge are not held against the stock";

/// Of a list as the end sees it: the sides the material stood on an edge on
/// and a step cut on, and whether what is left between the sides, what
/// still joins and the tabs held go unsaid: with an edge up at the end. Of
/// those sides, each part names as
/// not checked, to the end of the list whatever lie it ends on, those where
/// its map for that lie was not at hand: the check against the part, made
/// on the face first up or underneath after a cut from an edge, reads a
/// stock up to a cell fuller than it is where that cut shows
/// ([`crate::views`]), and nothing of it where it does not. A side on an
/// edge where no step cuts (none but turns, or every step suppressed) took
/// nothing, and is not named.
fn not_said(sides: &Sides, at: &End, now: usize) -> Unsaid {
    use crate::turn::unbuilt::on_edge;
    let project = at.project;
    let stretches = crate::turn::stretches(project);
    // A step that cuts on side `s`, counted as `unbuilt::edge_cut` counts it.
    let cut_on = |s: usize| {
        project.steps.iter().zip(&stretches).any(|(step, &of)| of == s && !step.task.is_by_hand() && !project.is_suppressed(step))
    };
    let stood: Vec<usize> = (0..=now).filter(|&s| on_edge(sides.lie(s)) && cut_on(s)).map(|s| s + 1).collect();
    Unsaid { stood, why: on_edge(sides.lie(now)).then_some(super::Unsaid::EndsOnEdge) }
}

/// The names of the steps that cut tabs standing on an edge, in the order
/// of the list.
fn tabs_on_edge<'a>(project: &'a Project, list: &List) -> Vec<&'a str> {
    let steps = project.steps.iter().zip(list.steps).zip(list.lies);
    let tabbed = steps.filter(|((_, went), &lie)| {
        crate::turn::unbuilt::on_edge(lie) && !went.by_hand && !went.suppressed && went.part.as_deref().and_then(|part| part.as_ref().ok()).is_some_and(|built| !built.tabs.is_empty())
    });
    tabbed.map(|((step, _), _)| step.name.as_str()).collect()
}

/// What [`not_said`] finds: the sides the material stood on an edge on and
/// a step cut on, by number, and why what is left between the sides is not
/// said, where it is not.
struct Unsaid {
    stood: Vec<usize>,
    why: Option<super::Unsaid>,
}

impl Unsaid {
    /// What a part says is not said, a line each: the sides of `not_checked`
    /// it was not checked on, by number, why what is left between the sides
    /// is not said, and the steps of `tabs_on_edge` whose tabs are not held,
    /// by name.
    fn lines(&self, not_checked: &[usize], tabs_on_edge: &[&str]) -> Vec<String> {
        let mut lines = Vec::new();
        if !not_checked.is_empty() {
            let names: Vec<String> = not_checked.iter().map(|&s| side_name(s)).collect();
            lines.push(format!("{NOT_CHECKED_ON_EDGE}: {}.", names.join(", ")));
        }
        if let Some(super::Unsaid::EndsOnEdge) = self.why {
            lines.push(NOT_SAID_ON_EDGE.to_string());
        }
        if !tabs_on_edge.is_empty() {
            let names: Vec<String> = tabs_on_edge.iter().map(|name| format!("\"{name}\"")).collect();
            lines.push(format!("{TABS_ON_EDGE}: {}.", names.join(", ")));
        }
        lines
    }
}

/// The places left between the sides at the end of the list, of the parts
/// as stretch `now`, the last, sees them, each with the later step that cut
/// there, the stock read cell by cell (`stands`); the cells of `not`, the
/// tabs', are not left between.
///
/// Only a step cut from the face up or the one underneath is told, and at a
/// cell whose other end a cut from an edge made, only where it was cut after
/// that edge was last cut ([`EdgeCuts`]). Where the edge was cut later the
/// place is said with no step.
///
/// How far the later step stops short is the thickest that stands where it
/// cut last, and the depth that meets is the other side's cut from its own
/// face, the deepest over those cells: the depth a flat end mill's floor
/// must reach. A V-bit or a ball end cuts less with its flank than with its
/// tip, so where one is the later step, the cells its flank grazes at the
/// groove's edge count: it is said short by up to the other side's floor
/// beside the groove, never more, and by at least what stands under its
/// tip. Cut to the depth said, its tip meets the other side, and its flank
/// still leaves material either side of the groove. A round hole from an edge is
/// the same the other way up: a pocket's floor over it is said short by what
/// stands beside the hole's axis, down to where its wall is widest.
fn left_between(sides: &Sides, at: &End, now: usize, list: &List, stands: &Stands, not: &[bool]) -> Vec<Found> {
    let stock = at.stock;
    let ups: Vec<&crate::against::ModelMap> = sides.lists[now].iter().map(|(_, _, part)| *part).collect();
    let places = web::places(stock, stands, &ups, not);
    if places.is_empty() {
        return Vec::new();
    }
    let Some((_, t)) = stock.underside() else {
        return Vec::new();
    };
    let map = &stock.map;
    let lie = sides.lie(now);
    let numbers = crate::turn::side_numbers(at.project);
    let cells: Vec<usize> = places.iter().flat_map(|p| p.cells.iter().copied()).collect();
    let grid = (map.cell, map.nx, map.ny);
    let up = lie.up();
    let lasts = [web::last_lowered(list, &cells, lie, up, grid), web::last_lowered(list, &cells, lie, opposite(up), grid)];
    // The last side of a face, where no step of it is found.
    let last_side = |face: Face| (0..=now).rev().find(|&s| sides.lie(s).up() == face).map_or(1, |s| s + 1);
    let side_of = |index: Option<usize>, face: Face| index.and_then(|i| numbers.get(i).copied()).unwrap_or_else(|| last_side(face));
    let edges = EdgeCuts::of(list);
    let faces = [up, opposite(up)];
    // How the end of a stretch towards a face is known: 0 the face up.
    let end = |s: &Stretch, face: usize| if face == 0 { s.over } else { s.beneath };
    let mut out = Vec::new();
    let mut from = 0;
    for place in places {
        let n = place.cells.len();
        let range = from..from + n;
        from += n;
        // Of each of its cells, what is left there, and the last step from
        // each face that cut it.
        let left = &place.left;
        let last = |k: usize, face: usize| lasts[face][range.start + k];
        let thickest = left.iter().map(Stretch::thick).fold(f32::NEG_INFINITY, f32::max);
        let most: Vec<usize> = (0..n).filter(|&k| left[k].thick() >= thickest - MOST_HAIR).collect();
        let place_to = some_to(most.iter().map(|&k| left[k].said_to(map.cell)).fold(0.0, f64::max));
        let at_cell = middle(&most.iter().map(|&k| place.cells[k]).collect::<Vec<_>>(), map.nx);
        let centre = map.centre(at_cell % map.nx, at_cell / map.nx);
        let here = place.cells.binary_search(&at_cell).map_or(left[0], |k| left[k]);
        // The last step from each face, over the cells that face cut.
        let whole = [0, 1].map(|face| (0..n).filter(|&k| end(&left[k], face) == EndAt::Exact).filter_map(|k| last(k, face)).max());
        // The step that made an end, and the side it is said to be of.
        let side_at = |s: &Stretch, face: usize| match end(s, face) {
            EndAt::Exact => side_of(whole[face], faces[face]),
            EndAt::Cell(edge) => side_of(edges.last(edge), edge),
        };
        let mut between = [side_at(&here, 0), side_at(&here, 1)];
        between.sort_unstable();
        // The step of `face` that is the later of the two that cut cell `k`:
        // None where the other end was cut later, or by no step found.
        let later_at = |k: usize, face: usize| {
            let index = last(k, face).filter(|_| end(&left[k], face) == EndAt::Exact)?;
            let after = match end(&left[k], 1 - face) {
                EndAt::Exact => whole[1 - face].is_some() && last(k, 1 - face).is_none_or(|other| index > other),
                EndAt::Cell(edge) => edges.last(edge).is_some_and(|other| index > other),
            };
            after.then_some(index)
        };
        let told = [0, 1].map(|face| (0..n).filter_map(|k| later_at(k, face)).max());
        let later = told[0].max(told[1]).map(|index| {
            let face = usize::from(told[0] != Some(index));
            let mine: Vec<usize> = (0..n).filter(|&k| later_at(k, face) == Some(index)).collect();
            // Of those as thick, the one said to the furthest.
            let to = |k: usize| left[k].said_to(map.cell);
            let worst = mine.iter().copied().reduce(|m, k| {
                let (a, b) = (left[m].thick(), left[k].thick());
                if b > a || (b == a && to(k) > to(m)) { k } else { m }
            });
            let worst = worst.unwrap_or(0);
            // The other cut, from the step's own face.
            let meets = mine.iter().map(|&k| if face == 0 { -left[k].bottom } else { t + left[k].top }).fold(0.0f32, f32::max);
            Later {
                index,
                other: side_at(&left[worst], 1 - face),
                short_by: rounded(f64::from(left[worst].thick()), 4),
                said_to: some_to(to(worst)),
                meets: rounded(f64::from(meets), 4),
            }
        });
        let out_place = WebPlace {
            thickest: rounded(f64::from(thickest), 4),
            said_to: place_to,
            perhaps_cut_through: perhaps(rounded(f64::from(thickest), 4), place_to),
            at: sides.point(now, [rounded(centre[0], 2), rounded(centre[1], 2)]),
            area: rounded(n as f64 * map.cell * map.cell, 2),
            cells: n,
            between,
            last_cut: later.map(|l| LastCut {
                step_id: at.steps[l.index].step_id.clone(),
                side: numbers.get(l.index).copied().unwrap_or(1),
                short_by: l.short_by,
                said_to: l.said_to,
                meets: l.meets,
            }),
        };
        out.push(Found { place, out: out_place, later });
    }
    out
}

/// Of cells of a grid `nx` wide, the one nearest their middle.
fn middle(cells: &[usize], nx: usize) -> usize {
    let n = cells.len().max(1) as f64;
    let (mx, my) = cells.iter().fold((0.0, 0.0), |(x, y), &c| (x + (c % nx) as f64 / n, y + (c / nx) as f64 / n));
    let d = |&c: &usize| ((c % nx) as f64 - mx).powi(2) + ((c / nx) as f64 - my).powi(2);
    cells.iter().copied().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(0)
}

/// What is left between the sides at part `k`: None where nothing is.
fn of_part(found: &[Found], k: usize) -> Option<LeftBetween> {
    let mut mine: Vec<&Found> = found.iter().filter(|f| f.place.parts.contains(&k)).collect();
    mine.sort_by(|a, b| b.out.cells.cmp(&a.out.cells).then(b.out.thickest.total_cmp(&a.out.thickest)));
    let thickest = mine.iter().copied().reduce(|m, f| if f.out.thickest > m.out.thickest { f } else { m })?;
    // The later step at the thickest place, over every place of the part it cut last at.
    let last_cut = thickest.later.map(|later| {
        let of_it: Vec<Later> = mine.iter().filter_map(|f| f.later.filter(|l| l.index == later.index)).collect();
        let worst = of_it.iter().copied().reduce(further_short).unwrap_or(later);
        let meets = of_it.iter().map(|l| l.meets).fold(0.0, f64::max);
        LastCut { short_by: worst.short_by, said_to: worst.said_to, meets, ..thickest.out.last_cut.clone().expect("found with the later step") }
    });
    let cells: usize = mine.iter().map(|f| f.out.cells).sum();
    let cell_area = thickest.out.area / thickest.out.cells.max(1) as f64;
    Some(LeftBetween {
        places: mine.len(),
        thickest: thickest.out.thickest,
        said_to: thickest.out.said_to,
        at: thickest.out.at,
        area: rounded(cells as f64 * cell_area, 2),
        between: thickest.out.between,
        last_cut,
        largest: mine.iter().take(MOST_PLACES).map(|f| f.out.clone()).collect(),
    })
}

/// Of two, the one further short; of two as far, the first.
fn further_short(a: Later, b: Later) -> Later {
    if b.short_by > a.short_by { b } else { a }
}

/// What each step that stops short of another side's cut is told, by its
/// place in the list: over every place it cut last at, how many, how far
/// short at most, the depth that meets everywhere, and the other side and
/// the place of the thickest.
fn told(found: &[Found], steps: &[StepRun]) -> Vec<(usize, ShortOf, String)> {
    let mut indexes: Vec<usize> = found.iter().filter_map(|f| f.later.map(|l| l.index)).collect();
    indexes.sort_unstable();
    indexes.dedup();
    indexes
        .into_iter()
        .filter(|&index| index < steps.len())
        .filter_map(|index| {
            let of_it: Vec<(&Found, Later)> = found.iter().filter_map(|f| Some((f, f.later.filter(|l| l.index == index)?))).collect();
            let (worst, l) = of_it.iter().copied().reduce(|m, f| if f.1.short_by > m.1.short_by { f } else { m })?;
            let meets = of_it.iter().map(|(_, l)| l.meets).fold(0.0, f64::max);
            let short = ShortOf { from_side: l.other, places: of_it.len(), short_by: l.short_by, said_to: l.said_to, meets, at: worst.out.at };
            let places = if short.places == 1 { "1 place".to_string() } else { format!("{} places", short.places) };
            let to = short.said_to.map_or(String::new(), |to| format!(", {}", said_to(Some(to))));
            let said = format!(
                "Stops {} mm{to} short of the cut from {}, in {places}: a depth of {} mm meets it.",
                said(short.short_by),
                side_name(short.from_side),
                said_up(short.meets)
            );
            Some((index, short, said))
        })
        .collect()
}
