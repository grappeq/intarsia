//! A part at the end of a list that turns the material: side by side, and
//! what is left between two sides, with the step told it stops short.

use std::rc::Rc;

use super::edge_cuts::EdgeCuts;
use super::freed::Freed;
use super::joins::{still_joined, Joins};
use super::slant;
use super::slant_end;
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
    /// What else a step is warned of, by its place in the list: that its
    /// tabs, cut standing on an edge, are not held, that those of a list with
    /// a slant are not checked, and that the cuts on an edge left a part
    /// joined nowhere.
    warned: Vec<(usize, String)>,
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
    ///
    /// A step short of another face's cut and of an edge's is warned of both,
    /// and keeps as its data the one whose depth that meets is the greater:
    /// cut to it, the step meets the other too.
    pub(crate) fn tell(&self, steps: &mut [StepRun]) {
        for (index, short, said) in &self.short {
            let deepest = self.short.iter().filter(|(of, ..)| of == index).all(|(_, other, _)| other.meets <= short.meets);
            if let Some(went) = steps.get_mut(*index) {
                went.warnings.push(said.clone());
                if deepest {
                    went.short_of = Some(short.clone());
                }
            }
        }
        for (index, held, said) in &self.tabs {
            if let Some(went) = steps.get_mut(*index) {
                went.warnings.extend(said.iter().cloned());
                went.tabs_held = Some(held.clone());
            }
        }
        for (index, said) in &self.warned {
            if let Some(went) = steps.get_mut(*index) {
                went.warnings.push(said.clone());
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
/// later steps that cut there: of a place between two faces the one said on
/// it, or none; where an end is an edge's, each that is the later at any of
/// its cells, in the order of the list, and none where a face's cut has
/// broken into the edge's beside it.
struct Found {
    place: Place,
    out: WebPlace,
    laters: Vec<Later>,
    /// The two sides, and the later step, where its thickest stands: those of
    /// `out` for a place between two faces.
    thickest_between: [usize; 2],
    thickest_cut: Option<LastCut>,
}

impl Found {
    /// Whether an end of it is an edge's: it is said by its least.
    fn on_edge(&self) -> bool {
        self.out.thinnest.is_some()
    }

    /// What is found of step `index` there.
    fn later(&self, index: usize) -> Option<Later> {
        self.laters.iter().copied().find(|l| l.index == index)
    }
}

/// The later step that cut at a place, from the face up or the one
/// underneath, by its index: the side of the other cut, how far it stops
/// short of it and how far that is said to, the depth that meets, and where
/// that is.
#[derive(Clone, Copy)]
struct Later {
    index: usize,
    other: usize,
    short_by: f64,
    said_to: Option<f64>,
    meets: f64,
    at: [f64; 2],
}

fn made(sides: &Sides, at: &End) -> Ends {
    let (project, stock) = (at.project, at.stock);
    let stretches = crate::turn::stretches(project);
    let now = sides.stretch(at.steps.len() - 1);
    let size = sides.kept.size;
    let Some(stands) = Stands::of(stock) else {
        return Ends::default();
    };
    // Where the material stood on an edge or was turned to a slant: what is
    // not said.
    let unsaid = not_said(sides, at, now);
    let quiet = unsaid.why.is_some();
    // The tabs of the steps, held against the stock: not left between the
    // sides. Those of a step cut standing on an edge are not held.
    let step_lies = crate::turn::lies(project);
    let list = List { lies: &step_lies, steps: at.steps, files: at.files, size };
    let tabs = if quiet { Vec::new() } else { tabs::tabs(&list, &stands, sides.lie(now)) };
    let held = tabs::of_steps(&tabs, project, at.steps);
    // In a list with a slant no step's are: each says so once.
    let tabbed = if sides.laid_from_the_axis() { slant::tabbed(at.steps) } else { tabs_on_edge(&list) };
    let own_tabs = if sides.laid_from_the_axis() { sides.unsaid_words().1 } else { OWN_TABS_ON_EDGE };
    let mut warned: Vec<(usize, String)> = tabbed.iter().map(|&index| (index, own_tabs.to_string())).collect();
    if sides.lists[0].is_empty() {
        return Ends { tabs: held, warned, ..Ends::default() };
    }
    let on_edge: Vec<&str> = if quiet { Vec::new() } else { tabbed.iter().map(|&index| project.steps[index].name.as_str()).collect() };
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
    // side at or before `now` is up or aside. In a list with a slant how an
    // edge stood is kept too where its steps found nothing left to cut.
    let edges: Vec<(Face, Option<(Lie, HeightMap)>)> = Face::ALL
        .into_iter()
        .filter(|&face| crate::turn::shapes::is_edge(face) && unsaid.stood.iter().any(|&s| sides.up(s - 1) == Some(face)))
        .map(|face| (face, stock.as_last_up(face).or_else(|| stock.as_passed(face))))
        .collect();
    // And from each slant a step cut on, as the bar stood when it was last
    // turned there.
    let slants = slant_end::slants(sides, &unsaid.stood, now, stock);
    let found = if quiet { Vec::new() } else { left_between(sides, at, now, &list, &stands, &tabs::mask(&tabs, stock.map.z.len())) };
    let tab_of: std::collections::HashMap<usize, usize> =
        tabs.iter().enumerate().flat_map(|(k, tab)| tab.cells.iter().map(move |&c| (c, k))).collect();
    let ids: Vec<String> = at.steps.iter().map(|went| went.step_id.clone()).collect();
    let numbers = crate::turn::side_numbers(project);
    let joins = Joins { stock: &stands, sides, now, tabs: &tabs, tab_of: &tab_of, ids: &ids, numbers: &numbers };
    // What the cuts on an edge freed, looked for once, where a part is joined
    // nowhere; and the step it is said on, the last that cut on an edge.
    let last_on_edge = EdgeCuts::of(&list).latest();
    let mut freed: Option<Freed> = None;
    let mut parts = Vec::new();
    let mut end = Vec::new();
    for (k, &(model, name, own)) in sides.lists[0].iter().enumerate() {
        let floors = at.asked.of(model);
        let held = against::check_part(at.first, own, at.smallest, floors, None, None, |_, _, _| {}).0;
        end.push(sides.held(0, at.first, own, at.smallest, floors, held));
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
            let Some(last) = (0..=now).rev().find(|&s| sides.up(s) == Some(*face)) else { continue };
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
        // The same of each slant a step cut on, by its last side; and the sides,
        // by number, of those that could not be read.
        let mut blind_sides: Vec<usize> = Vec::new();
        for one in &slants {
            match one.read(sides, at, k, model) {
                Some((read_on, Ok((end, places)))) => edge_ends.push((read_on, end, places)),
                Some((_, Err(()))) => blind_sides.extend((0..=now).filter(|&s| one.is_at(sides, s)).map(|s| s + 1)),
                None => {}
            }
        }
        for stretch in 0..=now {
            // None at a slant, whose end is among `edge_ends`.
            let face = sides.up(stretch);
            let worst = |tied: bool| {
                at.steps
                    .iter()
                    .enumerate()
                    .filter(|(i, went)| stretches.get(*i) == Some(&stretch) && went.cuts() && went.tied == tied)
                    .filter_map(|(_, went)| {
                        let cut = went.against.iter().find(|a| a.model == model)?.cut_into?;
                        Some(Worst { found: cut, step_id: went.step_id.clone() })
                    })
                    .fold(None, |most: Option<Worst>, w| match most {
                        Some(m) if m.found.most >= w.found.most => Some(m),
                        _ => Some(w),
                    })
            };
            let last_of_face = !(stretch + 1..=now).any(|later| sides.up(later) == face);
            // After a cut standing on an edge, a face read here is up to a
            // cell fuller than the material where that cut shows through it,
            // and does not show it at all where it stays inside: that cut is
            // held against the part from its own edge, where the part's map
            // for it is at hand, and is not checked where it is not
            // (`not_checked`). With an edge up, the part as that lie sees it
            // (`super::edge_maps`), read once for the edge above, on the
            // side found there ([`edge_end`]).
            let named = unsaid.stood.contains(&(stretch + 1)) && sides.missing(stretch, k);
            let (end, places) = if face.is_none_or(crate::turn::shapes::is_edge) {
                match edge_ends.iter().position(|(on, ..)| *on == stretch) {
                    Some(said_on) => {
                        let (_, end, places) = edge_ends.swap_remove(said_on);
                        (Some(end), Some(places))
                    }
                    None => (None, None),
                }
            } else {
                let seen = faces.iter().find(|(f, _)| Some(*f) == face).and_then(|(f, seen)| Some((*f, seen.as_ref()?)));
                match seen.filter(|_| last_of_face) {
                    Some((face, (lie, from, _))) => {
                        let map = sides.lists[stretch][k].2;
                        let floors = asked_as(*lie, face, at.asked.of_face(model, face), sides.kept.grid, size);
                        let held = against::check_part(from, map, at.smallest, &floors, None, None, |_, _, _| {}).0;
                        let held = sides.held(stretch, from, map, at.smallest, &floors, held);
                        let mut places = against::places(from, map, sides.least(stretch, at.smallest, from.cell));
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
                angle: sides.angle(stretch),
                tied: worst(true),
                drawn: worst(false),
                end,
                places,
                not_checked: named,
            });
        }
        // The sides on an edge whose cuts this part was not checked against:
        // its map for that lie not at hand, or that edge blind at the end;
        // and those at a slant of which the same holds.
        let blind_at = |s: usize| blind_sides.contains(&s) || sides.up(s - 1).is_some_and(|up| blind.contains(&up));
        let not_checked_on: Vec<usize> = unsaid.stood.iter().copied().filter(|&s| sides.missing(s - 1, k) || blind_at(s)).collect();
        for side in side_checks.iter_mut().filter(|side| not_checked_on.contains(&side.side)) {
            side.not_checked = true;
        }
        let loose = at.steps.iter().any(|went| went.cut_loose.iter().any(|l| l.model == model));
        let joined = (!quiet).then(|| still_joined(sides.lists[now][k].2, loose, &joins));
        if let Some(index) = last_on_edge.filter(|_| !loose && joined.as_ref().is_some_and(|j| j.places == 0)) {
            let freed = freed.get_or_insert_with(|| Freed::of(&list, &stands, sides.lie(now)));
            if freed.holds(sides.lists[now][k].2, stands.nx) {
                warned.push((index, joined_nowhere(name)));
            }
        }
        parts.push(TurnedCheck {
            sides: side_checks,
            left_between: of_part(&found, k),
            still_joined: joined,
            not_said: unsaid.lines(sides, &not_checked_on, &on_edge),
            not_checked_on,
            between_unsaid: unsaid.why,
        });
    }
    let short = told(&found, at.steps);
    Ends { parts, end, short, tabs: held, warned }
}

/// What an edge's end comes to and its places, or Err where it could not be
/// read ([`edge_end`]).
pub(super) type EdgeRead = Result<(Compared, Places), ()>;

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
    let size = sides.kept.size;
    let at_hand = |s: &usize| sides.up(*s) == Some(face) && !sides.missing(*s, k);
    let stretch = (0..=now).rev().filter(at_hand).find(|&s| sides.lie(s) == *up).or_else(|| (0..=now).rev().find(at_hand))?;
    let (lie, map) = (sides.lie(stretch), sides.lists[stretch][k].2);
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

/// The same, as the step that made them is warned: whatever the list ends on.
pub const OWN_TABS_ON_EDGE: &str = "Its tabs are not held against the stock: they are cut standing on an edge.";

/// What the last step that cut on an edge is warned of where a part is joined
/// nowhere after such cuts, and no step was found to cut it loose.
fn joined_nowhere(name: &str) -> String {
    format!("Nothing joins the part \"{name}\" to the rest of the material after the cuts made standing on an edge: it is free, or held by less than a cell.")
}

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
/// nothing, and is not named. A side at a slant is one of them, named where
/// the part's map for that slant was not at hand; and in a list with a slant
/// those three go unsaid whatever it ends on.
fn not_said(sides: &Sides, at: &End, now: usize) -> Unsaid {
    use crate::turn::unbuilt::on_edge;
    let project = at.project;
    let stretches = crate::turn::stretches(project);
    // A step that cuts on side `s`, counted as `unbuilt::edge_cut` counts it.
    let cut_on = |s: usize| {
        project.steps.iter().zip(&stretches).any(|(step, &of)| of == s && step.task.cuts() && !project.is_suppressed(step))
    };
    let stood: Vec<usize> = (0..=now).filter(|&s| sides.up(s).is_none_or(crate::turn::shapes::is_edge) && cut_on(s)).map(|s| s + 1).collect();
    let ends_on_edge = || on_edge(sides.lie(now)).then_some(super::Unsaid::EndsOnEdge);
    Unsaid { stood, why: sides.laid_from_the_axis().then_some(super::Unsaid::HasSlant).or_else(ends_on_edge) }
}

/// The steps that cut tabs standing on an edge, by their places in the list.
fn tabs_on_edge(list: &List) -> Vec<usize> {
    slant::tabbed(list.steps).into_iter().filter(|&index| list.lies.get(index).is_some_and(|&lie| crate::turn::unbuilt::on_edge(lie))).collect()
}

/// What [`not_said`] finds: the sides the material stood on an edge on, or at
/// a slant, and a step cut on, by number, and why what is left between the sides is not
/// said, where it is not.
struct Unsaid {
    stood: Vec<usize>,
    why: Option<super::Unsaid>,
}

impl Unsaid {
    /// What a part says is not said, a line each: the sides of `not_checked`
    /// it was not checked on, by number, those at a slant in a line of their
    /// own ([`slant::not_checked`]), why what is left between the sides
    /// is not said, and the steps of `tabs_on_edge` whose tabs are not held,
    /// by name.
    fn lines(&self, sides: &Sides, not_checked: &[usize], tabs_on_edge: &[&str]) -> Vec<String> {
        let mut lines = Vec::new();
        let (at_a_slant, on_edge): (Vec<usize>, Vec<usize>) = not_checked.iter().partition(|&&s| sides.up(s - 1).is_none());
        if !on_edge.is_empty() {
            let names: Vec<String> = on_edge.iter().map(|&s| side_name(s)).collect();
            lines.push(format!("{NOT_CHECKED_ON_EDGE}: {}.", names.join(", ")));
        }
        lines.extend(slant::not_checked(&at_a_slant));
        match self.why {
            Some(super::Unsaid::EndsOnEdge) => lines.push(NOT_SAID_ON_EDGE.to_string()),
            Some(super::Unsaid::HasSlant) => lines.push(sides.unsaid_words().0.to_string()),
            None => {}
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
/// **Between two faces**, how far the later step stops short is the thickest
/// that stands where it cut last, and the depth that meets is the other side's cut from its own
/// face, the deepest over those cells: the depth a flat end mill's floor
/// must reach. A V-bit or a ball end cuts less with its flank than with its
/// tip, so where one is the later step, the cells its flank grazes at the
/// groove's edge count: it is said short by up to the other side's floor
/// beside the groove, never more, and by at least what stands under its
/// tip. Cut to the depth said, its tip meets the other side, and its flank
/// still leaves material either side of the groove.
///
/// **Where an end is an edge's** the place is said by its least, and so is how
/// far a step stops short: over a round hole what stands beside the hole's
/// axis is its wall falling away, and says nothing of how near the two cuts
/// come. The depth that meets is the one that first does. The two sides and
/// the step said on the place are those of the cell its least is said at;
/// every other step that is the later at some of its cells is told by the
/// least there. Where its thickest stands is given beside it, with the sides
/// and the step there for the part's own figure ([`of_part`]).
///
/// **A step that finishes to the model** is told of no place: it goes as deep as
/// the part asks, has no depth to type, and is not there to free the part. Where
/// it cut last, the last other step from that face that lowered the cell is the
/// one told, where that too was cut after the other side; else the place is said
/// with no step.
///
/// **Where a face's cut has broken into the edge's beside the place** no step
/// is found of it, nor told: that cut has met the edge's, and what stands
/// beside the break, a hole's own wall or a web, is said on the part. Which of
/// the two it is, is not guessed ([`super::broken`]).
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
    let finishes = |index: usize| at.project.steps.get(index).is_some_and(|step| matches!(step.task, crate::project::Task::Finish(_)));
    let lasts = [up, opposite(up)].map(|face| web::last_lowered_but(list, &cells, lie, face, grid, finishes));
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
        let last = |k: usize, face: usize| lasts[face][0][range.start + k];
        // Whether an end of it is an edge's, and of its thickest cells, and
        // its thinnest then, by which it is said, the one nearest their middle.
        let on_edge = left.iter().any(|s| s.over != EndAt::Exact || s.beneath != EndAt::Exact);
        let to = |k: usize| left[k].said_to(map.cell);
        let thickest = left.iter().map(Stretch::thick).fold(f32::NEG_INFINITY, f32::max);
        let thinnest = left.iter().map(Stretch::thick).fold(f32::INFINITY, f32::min);
        let as_thick: Vec<usize> = (0..n).filter(|&k| left[k].thick() >= thickest - MOST_HAIR).collect();
        let as_thin: Option<Vec<usize>> = on_edge.then(|| (0..n).filter(|&k| left[k].thick() <= thinnest + MOST_HAIR).collect());
        let nearest = |of: &[usize]| {
            let at_cell = middle(&of.iter().map(|&k| place.cells[k]).collect::<Vec<_>>(), map.nx);
            place.cells.binary_search(&at_cell).unwrap_or(0)
        };
        let furthest_to = |of: &[usize]| some_to(of.iter().map(|&k| to(k)).fold(0.0, f64::max));
        let at_thickest = nearest(&as_thick);
        let read = as_thin.as_ref().unwrap_or(&as_thick);
        let here = nearest(read);
        // Any of its cells no thicker than that cell is itself said to: one
        // a little thicker than the least can be known to two ends.
        let through = left.iter().any(|s| perhaps(rounded(f64::from(s.thick()), 4), some_to(s.said_to(map.cell))));
        let point = |k: usize| {
            let centre = map.centre(place.cells[k] % map.nx, place.cells[k] / map.nx);
            sides.point(now, [rounded(centre[0], 2), rounded(centre[1], 2)])
        };
        // The last step from each face, over the cells that face cut.
        let whole = [0, 1].map(|face| (0..n).filter(|&k| end(&left[k], face) == EndAt::Exact).filter_map(|k| last(k, face)).max());
        // The side the end at cell `k` towards a face is said to be of: where
        // an end of the place is an edge's, by that cell alone.
        let side_at = |k: usize, face: usize| match end(&left[k], face) {
            EndAt::Exact if on_edge => side_of(last(k, face), faces[face]),
            EndAt::Exact => side_of(whole[face], faces[face]),
            EndAt::Cell(edge) => side_of(edges.last(edge), edge),
        };
        let between_at = |k: usize| {
            let mut between = [side_at(k, 0), side_at(k, 1)];
            between.sort_unstable();
            between
        };
        // The step of `face` that is the later of the two that cut cell `k`, a
        // finishing left out: None where the other end was cut later, or by no
        // step found.
        let later_at = |k: usize, face: usize| {
            let index = lasts[face][1][range.start + k].filter(|_| end(&left[k], face) == EndAt::Exact)?;
            let after = match end(&left[k], 1 - face) {
                EndAt::Exact => whole[1 - face].is_some() && last(k, 1 - face).is_none_or(|other| index > other),
                EndAt::Cell(edge) => edges.last(edge).is_some_and(|other| index > other),
            };
            after.then_some(index)
        };
        // The other cut at cell `k`, from the step's own face.
        let meets_at = |k: usize, face: usize| if face == 0 { -left[k].bottom } else { t + left[k].top };
        let later_of = |index: usize, face: usize, k: usize, meets: f32, at: [f64; 2]| Later {
            index,
            other: side_at(k, 1 - face),
            short_by: rounded(f64::from(left[k].thick()), 4),
            said_to: some_to(to(k)),
            meets: rounded(f64::from(meets), 4),
            at,
        };
        // Of a step and its face, the cells it is the later at.
        let cells_of = |index: usize, face: usize| (0..n).filter(move |&k| later_at(k, face) == Some(index));
        let step_at = |k: usize| later_at(k, 0).max(later_at(k, 1));
        // The steps told, the one said on the place, and the one where its
        // thickest stands.
        let (laters, said): (Vec<Later>, [Option<usize>; 2]) = if place.broken_into_beside {
            (Vec::new(), [None; 2])
        } else if on_edge {
            let mut told: Vec<(usize, usize)> = (0..n).flat_map(|k| [0, 1].map(|face| later_at(k, face).map(|index| (index, face)))).flatten().collect();
            told.sort_unstable();
            told.dedup();
            let laters = told.into_iter().map(|(index, face)| {
                // Its least, of those as thin the one said to the furthest;
                // the cell the place is said at where it is as thin there.
                let least = cells_of(index, face).reduce(|m, k| {
                    let (a, b) = (left[m].thick(), left[k].thick());
                    if b < a || (b == a && to(k) > to(m)) { k } else { m }
                });
                let least = least.unwrap_or(here);
                let k = if later_at(here, face) == Some(index) && left[here].thick() <= left[least].thick() + MOST_HAIR { here } else { least };
                later_of(index, face, k, meets_at(k, face), point(k))
            });
            (laters.collect(), [step_at(here), step_at(at_thickest)])
        } else {
            let told = [0, 1].map(|face| (0..n).filter_map(|k| later_at(k, face)).max());
            let later = told[0].max(told[1]).map(|index| {
                let face = usize::from(told[0] != Some(index));
                let worst = cells_of(index, face).reduce(|m, k| if left[k].thick() > left[m].thick() { k } else { m });
                let meets = cells_of(index, face).map(|k| meets_at(k, face)).fold(0.0f32, f32::max);
                later_of(index, face, worst.unwrap_or(0), meets, point(here))
            });
            (later.into_iter().collect(), [later.map(|l| l.index); 2])
        };
        let [last_cut, thickest_cut] = said.map(|said| {
            said.and_then(|index| laters.iter().find(|l| l.index == index)).map(|l| LastCut {
                step_id: at.steps[l.index].step_id.clone(),
                side: numbers.get(l.index).copied().unwrap_or(1),
                short_by: l.short_by,
                said_to: l.said_to,
                meets: l.meets,
            })
        });
        let out_place = WebPlace {
            thickest: rounded(f64::from(thickest), 4),
            thinnest: on_edge.then(|| rounded(f64::from(thinnest), 4)),
            thickest_at: on_edge.then(|| point(at_thickest)),
            thickest_said_to: furthest_to(&as_thick),
            said_to: furthest_to(read),
            perhaps_cut_through: through,
            broken_into_beside: place.broken_into_beside,
            at: point(here),
            area: rounded(n as f64 * map.cell * map.cell, 2),
            cells: n,
            between: between_at(here),
            last_cut,
        };
        let thickest_between = between_at(at_thickest);
        out.push(Found { place, out: out_place, laters, thickest_between, thickest_cut });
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

/// What is left between the sides at part `k`: None where nothing is. Read
/// from its thickest place, of whichever kind, where the thickest stands; and
/// beside it the least of its places with an end that is an edge's, with a
/// place of its own.
fn of_part(found: &[Found], k: usize) -> Option<LeftBetween> {
    let mut mine: Vec<&Found> = found.iter().filter(|f| f.place.parts.contains(&k)).collect();
    mine.sort_by(|a, b| b.out.cells.cmp(&a.out.cells).then(b.out.thickest.total_cmp(&a.out.thickest)));
    let thickest = mine.iter().copied().reduce(|m, f| if f.out.thickest > m.out.thickest { f } else { m })?;
    let thinnest = mine.iter().copied().filter(|f| f.on_edge()).reduce(|m, f| if f.out.thinnest < m.out.thinnest { f } else { m });
    let last_cut = if thickest.on_edge() {
        thickest.thickest_cut.clone()
    } else {
        // The later step at the thickest place, over every place of the part
        // between two faces it cut last at.
        thickest.laters.first().map(|later| {
            let of_it: Vec<Later> = mine.iter().filter(|f| !f.on_edge()).filter_map(|f| f.later(later.index)).collect();
            let worst = of_it.iter().copied().reduce(further_short).unwrap_or(*later);
            let meets = of_it.iter().map(|l| l.meets).fold(0.0, f64::max);
            LastCut { short_by: worst.short_by, said_to: worst.said_to, meets, ..thickest.out.last_cut.clone().expect("found with the later step") }
        })
    };
    let cells: usize = mine.iter().map(|f| f.out.cells).sum();
    let cell_area = thickest.out.area / thickest.out.cells.max(1) as f64;
    Some(LeftBetween {
        places: mine.len(),
        thickest: thickest.out.thickest,
        thickest_said_to: thickest.out.thickest_said_to,
        thinnest: thinnest.and_then(|f| f.out.thinnest),
        said_to: thinnest.and_then(|f| f.out.said_to),
        perhaps_cut_through: mine.iter().any(|f| f.out.perhaps_cut_through),
        thinnest_at: thinnest.map(|f| f.out.at),
        at: thickest.out.thickest_at.unwrap_or(thickest.out.at),
        area: rounded(cells as f64 * cell_area, 2),
        between: thickest.thickest_between,
        last_cut,
        largest: mine.iter().take(MOST_PLACES).map(|f| f.out.clone()).collect(),
    })
}

/// Of two, the one further short; of two as far, the first.
fn further_short(a: Later, b: Later) -> Later {
    if b.short_by > a.short_by { b } else { a }
}

/// What each step that stops short of another side's cut is told, by its
/// place in the list: over every place between two faces it cut last at, how
/// many, how far short at most, the depth that meets everywhere, and the
/// other side and the place of the thickest; and over every place with an end
/// that is an edge's, how far short at least, the depth that first meets, and
/// the other side and the place there: none of a place that a cut has broken
/// into the edge's beside ([`left_between`]). A step told of both is told of the
/// edge's last ([`Ends::tell`] says which it keeps as its data).
fn told(found: &[Found], steps: &[StepRun]) -> Vec<(usize, ShortOf, String)> {
    let mut told: Vec<(usize, bool)> = found.iter().flat_map(|f| f.laters.iter().map(|l| (l.index, f.on_edge()))).collect();
    told.sort_unstable();
    told.dedup();
    told.into_iter()
        .filter(|&(index, _)| index < steps.len())
        .filter_map(|(index, on_edge)| {
            let of_it: Vec<Later> = found.iter().filter(|f| f.on_edge() == on_edge).filter_map(|f| f.later(index)).collect();
            let l = if on_edge {
                of_it.iter().copied().reduce(|m, l| if l.short_by < m.short_by { l } else { m })?
            } else {
                of_it.iter().copied().reduce(further_short)?
            };
            let meets = if on_edge { l.meets } else { of_it.iter().map(|l| l.meets).fold(0.0, f64::max) };
            let short = ShortOf { from_side: l.other, places: of_it.len(), short_by: l.short_by, said_to: l.said_to, meets, at: l.at };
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
