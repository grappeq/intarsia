//! The material turned over by hand, as a step of the list, and how it lies
//! for every other step.
//!
//! A turn by hand is a step with no file, as a glue-up is: it ends the file
//! before it. A turn on the 4th axis ([`Turn::to`]) is made by the machine
//! inside a file, which then holds steps of several sides
//! ([`FileSide::of_steps`]). How the material lies at a step is worked out by taking
//! the turns above it in order from the first lie ([`lyings`]): one of the 24
//! lies, or on the axis a slant ([`Lying`]); a turn that is
//! suppressed does nothing, as any suppressed step does. The steps between
//! two turns are a stretch ([`stretches`]), and a side by its number
//! ([`side_numbers`]): side 1, side 2, side 3, counted by the turns, apart
//! from which face of the material is up ([`Face`]).
//!
//! The drawing stays the page of the first lie: a drawn shape keeps its place
//! in the material. A step after a turn is built from the project as it lies
//! ([`as_it_lies`]): the drawing turned into the frame of the material as it
//! lies then, with X to the right and Y to the back from the lower left
//! corner of the material as it lies and Z0 on the face now up, and the steps
//! of every other stretch left out. The builders there are then cut the
//! shapes as they cut any shape, the way round they always go; the finished
//! file is never mirrored, which would turn a climb cut into a conventional
//! one. Tabs laid by spacing are worked out as the material first lay, and
//! given to the step as they stand there ([`tabs`]).

mod at_slant;
mod beside;
pub mod brought_up;
pub mod direction;
pub(crate) mod hangs_out;
pub(crate) mod in_the_way;
mod kept_place;
pub(crate) use kept_place::stands_scaled;
mod lie;
mod lying;
pub mod moves;
pub mod nearest;
pub(crate) mod page;
pub mod place;
mod room;
mod seen_from;
pub mod shapes;
mod slant;
pub(crate) mod stood;
pub(crate) use stood::on_page;
pub mod unbuilt;
pub mod unreached;
mod wholly_out;
pub use lie::{Axis, Face, Lie, Turn};
pub use lying::{Lying, Rotation};
pub use moves::{Move, MoveSaid, TurnSaid};
pub use seen_from::{keyed_at, SeenFrom};
pub use slant::Slant;
pub(crate) mod tabs;

use std::borrow::Cow;

use serde::Serialize;

use crate::project::{Design, OriginZ, Project, Step, Task};

/// What a heading, a file's header, a file's name and a problem call the
/// side numbered `number` ([`side_numbers`]): "side 2". The one place that
/// says it.
pub fn side_name(number: usize) -> String {
    format!("side {number}")
}

/// For each step of the list, the number of the side it is cut from: the
/// turns that count at or above it, plus one. So "side 1" before the first
/// turn, and one more after each turn that counts, whichever face that
/// brings up: after a second turn over, side 3 is the face first up again.
/// A turn's own is the side it begins. Which face is up is [`Lie::up`].
pub fn side_numbers(project: &Project) -> Vec<usize> {
    stretches(project).into_iter().map(|stretch| stretch + 1).collect()
}

/// The turn a step makes, where it is one that counts: a turn that is not
/// suppressed, of the kind the stock takes as it is held. One it does not
/// take is refused and not made ([`crate::axis::refusal`]).
fn turn_of(project: &Project, step: &Step) -> Option<Turn> {
    match step.task {
        Task::Turn(turn) if !project.is_suppressed(step) && crate::axis::takes(project, turn) => Some(turn),
        _ => None,
    }
}

/// For each step of the list, whether it is a turn that begins a side, and
/// how the material lies as it is cut. Every turn by hand that counts begins
/// one, a turn of no change too: the operator took the material off. On the
/// 4th axis only a turn that moves the bar does: one to the angle the bar is
/// at stays in the list and changes nothing.
fn walked(project: &Project) -> Vec<(bool, Lying)> {
    let mut lie = Lying::FIRST;
    project
        .steps
        .iter()
        .map(|step| {
            let Some(turn) = turn_of(project, step) else {
                return (false, lie);
            };
            let before = lie;
            lie = lie.turned(turn);
            (turn.on_axis().is_none() || lie != before, lie)
        })
        .collect()
}

/// Whether step `index` is a turn that begins a side.
pub fn begins_side(project: &Project, index: usize) -> bool {
    walked(project).get(index).is_some_and(|(begins, _)| *begins)
}

/// For each step of the list, how many turns that begin a side stand at or
/// above it: 0 before the first. Such a turn is the first step of the
/// stretch it begins.
pub fn stretches(project: &Project) -> Vec<usize> {
    let mut turns = 0;
    walked(project)
        .into_iter()
        .map(|(begins, _)| {
            turns += usize::from(begins);
            turns
        })
        .collect()
}

/// For each step of the list, how the material lies as it is cut: the turns
/// that count above it taken in order from the first lie. A turn's own is
/// how the material lies once it is done.
pub fn lyings(project: &Project) -> Vec<Lying> {
    walked(project).into_iter().map(|(_, lying)| lying).collect()
}

/// Whether the list turns the bar to a slant: by a turn it makes, so not by
/// one that is suppressed or that the stock does not take.
pub fn has_slant(project: &Project) -> bool {
    lyings(project).iter().any(|lying| lying.slant().is_some())
}

/// Whether the stock of the list is laid from the axis, whatever its angles:
/// that of one with a slant ([`has_slant`]), and of one on the axis with a step
/// that turns the bar in its cuts and is not suppressed. Asked of the list, not
/// of the project as the material lies at a step ([`as_it_lies`]).
pub fn laid_from_the_axis(project: &Project) -> bool {
    let turns = || project.steps.iter().any(|step| step.task.cuts_while_turning() && !project.is_suppressed(step));
    has_slant(project) || (project.base.held.on_axis() && turns())
}

/// What tells a list whose stock is laid from the axis
/// ([`laid_from_the_axis`]) from one laid on the one sheet: nothing for the
/// latter.
pub(crate) fn laying_key(project: &Project) -> &'static str {
    if laid_from_the_axis(project) { "|laid from the axis" } else { "" }
}

/// For each step of the list, how the material lies as it is cut, one of the
/// 24: [`lyings`] in a list with no slant. A slant is none of them: there it
/// is the last lie before it, which is **not** how the bar lies. What can be
/// asked at a slant asks [`lyings`].
pub fn lies(project: &Project) -> Vec<Lie> {
    let mut last = Lie::FIRST;
    lyings(project)
        .into_iter()
        .map(|lying| {
            last = lying.lie().unwrap_or(last);
            last
        })
        .collect()
}

/// The place of the first turn that begins a side, if any.
pub fn first_turn(project: &Project) -> Option<usize> {
    walked(project).iter().position(|(begins, _)| *begins)
}

/// Where the stretch of step `index` begins: the place of the last turn at
/// or above it that begins a side, or 0.
pub fn stretch_start(project: &Project, index: usize) -> usize {
    walked(project).iter().take(index + 1).rposition(|(begins, _)| *begins).unwrap_or(0)
}

/// What the cuts of step `index` hang on of the turns above it, for keeping
/// what it came to: nothing before the first turn.
pub fn key(project: &Project, index: usize) -> String {
    let turned = match stretches(project).get(index) {
        Some(&stretch) if stretch > 0 => format!("|turned {stretch} {}", lyings(project)[index].key()),
        _ => String::new(),
    };
    // A step refused as the stock is held is not one that is built.
    if let Some(refused) = crate::axis::refusal(project, index) {
        return format!("{turned}|{refused}");
    }
    // And where its file is measured from, and what pin holes mirror about:
    // nothing for a step the lie refuses, where no file is made.
    if unbuilt::refusal(project, index).is_some() {
        return turned;
    }
    turned + &at_slant::key(project, index) + &crate::locate::key(project, index) + &crate::build::turning_key(project, index)
}

/// The word the file of step `index` is kept by in the timeline's cache,
/// beside what [`key`] says: "part", and before the first turn of a list
/// that has one, the side too, which the file's name and header say
/// ([`FileSide`]) though its cuts are the same. After the first turn [`key`]
/// holds the side already. On the 4th axis, whether the step is the first
/// that cuts as well, which its file says too ([`crate::axis::KEEP_A0`]).
pub fn part_key(project: &Project, index: usize) -> String {
    let stretches = stretches(project);
    let turned = stretches.last().is_some_and(|last| *last > 0);
    let word = match stretches.get(index) {
        Some(0) if turned => format!("part|{}", side_name(1)),
        _ => "part".to_string(),
    };
    if project.base.held.on_axis() && crate::axis::is_first_cut(project, index) { word + "|first" } else { word }
}

/// The project as the material lies at step `index`, to build that step
/// from: the drawing turned into the frame as it lies, every step of another
/// stretch left out (suppressed, with no shapes and nothing from the part),
/// the turns taken as done (suppressed, so that this is the first lie), and
/// the parts placed as the material lies ([`place::placed_as_lying`]), so that
/// a part's shapes of the face up are cut from where the part lies, and the
/// part's shapes of every other face left out ([`shapes::of_face`]). The
/// project itself where the list has no turn that counts and holds no shape
/// of a face but the face first up.
///
/// A drawn shape keeps its place in the material: turned over about Y, a
/// point `x, y` of a drawing `w` wide comes to `w - x, y`; about X, to
/// `x, h - y`; spun a quarter on the bed (about Z by 90), to `h - y, x` on a
/// page `h` wide and `w` deep. The outlines keep their winding and their
/// points' order, so that tabs placed on them stay where they were put, and
/// every builder cuts them as it cuts any shape.
///
/// With any lie the page is as wide and deep, and the material as thick
/// (`base.thickness`), as [`Lie::size`] has them, so that every builder and
/// every check of a step reads them as the material lies. With an edge up
/// the page is the edge's ([`page`]), and only the part's shapes of that
/// edge are on it. At a slant the page is as wide as the bar is seen and the
/// material as thick as it stands there, with the part's shapes of that very
/// angle and the parts as they then lie on it ([`Slant::lay`]).
pub fn as_it_lies(project: &Project, index: usize) -> Cow<'_, Project> {
    of_stretch(project, index, true)
}

/// As [`as_it_lies`], but the drawing left as the material first lay: the
/// step as it would be cut with the turns above it taken out of account.
pub(crate) fn as_first_lay(project: &Project, index: usize) -> Cow<'_, Project> {
    of_stretch(project, index, false)
}

/// The project of the stretch of step `index`, as [`as_it_lies`] has it,
/// the drawing turned into the frame as the material lies where `lay`.
fn of_stretch(project: &Project, index: usize, lay: bool) -> Cow<'_, Project> {
    let stretches = stretches(project);
    let lying = lyings(project).get(index).copied().unwrap_or(Lying::FIRST);
    if stretches.last().is_none_or(|last| *last == 0) {
        return shapes::of_face(project, Face::Top);
    }
    let mine = stretches.get(index).copied().unwrap_or(0);
    let mut out = project.clone();
    for (step, stretch) in out.steps.iter_mut().zip(&stretches) {
        if matches!(step.task, Task::Turn(_)) {
            step.suppressed = true;
        } else if *stretch != mine {
            step.suppressed = true;
            step.region_ids.clear();
            step.from_model = None;
        }
    }
    let lie = match lying {
        Lying::Lie(lie) => lie,
        Lying::Slant(slant) if lay => {
            slant.lay(&mut out);
            return Cow::Owned(out);
        }
        // The drawing as the material first lay has the shapes of the face
        // first up.
        Lying::Slant(_) => Lie::FIRST,
    };
    let size = crate::views::size_of(project);
    if let Some(design) = out.design.as_mut().filter(|_| lay) {
        match lie.plan_flips() {
            Some(flips) => self::lay(design, flips),
            // Spun a quarter, or stood on an edge: the page turned, or the
            // edge's page ([`page::lay`]).
            None => page::lay(design, lie, size),
        }
        // The parts placed as the material lies, so that a part's shapes of
        // the face up are cut from its heights there. One that cannot be
        // placed so stands as it was, and a step on its shapes is refused
        // ([`place::unlaid`]).
        for placed in &mut design.models {
            if let Some(lying) = place::placed_as_lying(placed, lie, size) {
                *placed = lying;
            }
        }
    }
    // The material as thick as it lies: stood on an edge, its width or its
    // depth. The lies of the turns over keep the thickness as it is.
    if lay && lie.plan_flips().is_none() {
        out.base.thickness = lie.size(size)[2];
    }
    if let Cow::Owned(kept) = shapes::of_face(&out, lie.up()) {
        out = kept;
    }
    Cow::Owned(out)
}

/// Turns a drawing into the frame of a material turned end for end along X
/// (`flips.0`) and along Y (`flips.1`), seen from above. The drawing's own
/// mirror does the first, as it always has, outlines' winding restored where
/// they are placed; the second is the first with the drawing spun half round,
/// which turns every point it keeps and keeps their order and winding.
///
/// A part's shapes are mirrored where they are kept, each point, their
/// rings' order kept ([`Design::laid_mirror`]): what reads them as they are
/// kept, as the builders of steps tied to a part do, finds them where they
/// lie, and placing them gives what placing them mirrored gave, to the bit.
fn lay(design: &mut Design, (along_x, along_y): (bool, bool)) {
    let (w, h) = (design.width, design.height);
    let each = |region: &mut crate::project::DesignRegion, to: &dyn Fn(crate::geom::Point) -> crate::geom::Point| {
        let all = |ring: &mut Vec<crate::geom::Point>| ring.iter_mut().for_each(|p| *p = to(*p));
        all(&mut region.outer);
        region.holes.iter_mut().for_each(all);
        if let Some(feature) = &mut region.feature {
            for area in &mut feature.areas {
                all(&mut area.outer);
                area.holes.iter_mut().for_each(all);
            }
        }
    };
    if along_y {
        for region in &mut design.regions {
            each(region, &|p| [w - p[0], h - p[1]]);
        }
    }
    if along_x != along_y {
        design.mirror = !design.mirror;
        design.laid_mirror = true;
        for region in design.regions.iter_mut().filter(|r| r.feature.is_some()) {
            each(region, &|p| [w - p[0], p[1]]);
        }
    }
}

/// What keeps step `index` from being cut where it stands, of the turns, in
/// words: a glue-up, a sawing off or an inlay's step with an edge up or
/// after a cut on an edge, that alone ([`unbuilt::refusal`]); pin holes before a turn that is not a turn over
/// ([`unbuilt::pins`]); drawn shapes with an edge up
/// ([`unbuilt::step_refusal`]); after a turn, a step on
/// the part's shapes of a kind not built there yet (all but pockets,
/// contours, drillings, threads, chamfers and finishing to the model), and a step on the shapes of
/// a part that cannot be placed as the material lies; anywhere, a
/// part's shapes of a face of the material that is not up where the step
/// stands ([`shapes::face_of`]), as a step dragged across a turn holds, and
/// those of a direction ([`direction::refusal`]); and
/// a locator hole its file cannot be measured from. Empty for every other
/// step, and for every step of a list with no turn whose shapes are of the
/// face first up, as every shape written before slice 3 is.
pub fn refusals(project: &Project, index: usize) -> Vec<String> {
    match unbuilt::refusal(project, index) {
        Some(refused) => vec![refused],
        None => step_refusals(project, index),
    }
}

/// [`refusals`], the stock aside: what keeps step `index` from being cut on
/// the lie it stands on, of its shapes and its kind.
pub(crate) fn step_refusals(project: &Project, index: usize) -> Vec<String> {
    let Some(step) = project.steps.get(index) else {
        return Vec::new();
    };
    let after = stretches(project).get(index).is_some_and(|stretch| *stretch > 0);
    let lie = match lyings(project).get(index).copied().unwrap_or(Lying::FIRST) {
        Lying::Lie(lie) => lie,
        // No face is up at a slant: what is refused there is all of it, but
        // for what is read off the file once it is made (`build::in_the_bar`, [`in_the_way`]).
        Lying::Slant(_) => return unbuilt::at_a_slant(project, index).into_iter().collect(),
    };
    let mut out: Vec<String> = unbuilt::pins(project, index).into_iter().collect();
    // What the lie it stands on refuses of the step, the stock aside.
    out.extend(unbuilt::step_refusal(project, index));
    let up = lie.up();
    let mut others: Vec<Face> = Vec::new();
    for region in project.design.iter().flat_map(|d| &d.regions).filter(|r| step.region_ids.contains(&r.id)) {
        let Some(feature) = &region.feature else { continue };
        let SeenFrom::Face(face) = shapes::face_of(&feature.key) else { continue };
        if face != up && !others.contains(&face) {
            others.push(face);
        }
    }
    let of_part = project.design.iter().flat_map(|d| &d.regions).any(|r| r.feature.is_some() && step.region_ids.contains(&r.id));
    let built = matches!(
        step.task,
        Task::Pocket { .. } | Task::Contour { .. } | Task::Drill { .. } | Task::Thread { .. } | Task::Chamfer { .. } | Task::Finish(_)
    );
    if after && of_part && !built && !step.task.is_inlay() {
        out.push("A step of this kind on the part's shapes after a turn is not built yet: draw the shapes, or move the step above the turn.".to_string());
    }
    // A part that cannot be placed as the material lies: of a step on shapes
    // of a direction said in its own words, once.
    let of_a_direction = direction::refusal(project, index);
    if after && of_a_direction.is_none() {
        out.extend(place::unlaid(project, step, lie));
    }
    if let Some(face) = others.first() {
        out.push(format!(
            "Its shapes are the part's seen from {}, which is not up on this side: choose the part's shapes seen from {}, or move the step.",
            face.words_held(project.base.held.on_axis()),
            up.words_held(project.base.held.on_axis())
        ));
    }
    out.extend(of_a_direction);
    // A locator hole its file is to be measured from that cannot be.
    if after {
        out.extend(crate::locate::origin_refusals(project, index));
    }
    out
}

/// For a glue-up or a sawing at `index`: what is to be said where a turn
/// stands between it and its inlay, whose pocket, glue-up and sawing are made
/// on one side. None for any other step.
pub fn over_a_turn(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    let (Task::Glue { inlay_id } | Task::Saw { inlay_id, .. }) = &step.task else {
        return None;
    };
    let at = project.steps.iter().position(|s| &s.id == inlay_id)?;
    let stretches = stretches(project);
    (stretches[at] != stretches[index]).then(|| {
        format!(
            "A turn stands between the pocket of \"{}\" and this step: an inlay's pocket, its glue-up and its sawing are made on one side.",
            project.steps[at].name
        )
    })
}

/// Refuses steps that a turn stands between, which cannot be one file.
pub fn one_stretch(project: &Project, step_ids: &[String]) -> Result<(), Vec<String>> {
    let stretches = stretches(project);
    let of = |id: &String| project.steps.iter().position(|s| &s.id == id).map(|at| stretches[at]);
    let mut found = step_ids.iter().filter_map(of);
    let first = found.next();
    if found.any(|stretch| Some(stretch) != first) {
        return Err(vec!["A turn stands between these: they cannot be one file.".to_string()]);
    }
    Ok(())
}

/// What a file of the stock says of the side up, in its header and its
/// name, in a list with a turn that counts: before the first turn the side
/// alone ("Side 1 up"); after it the side, how the material lies, where the
/// origin is taken and what the depths count on. How the material lies is
/// one line for a lie the turns over and the half spin reach, as it always
/// was; for any other, where the material ends up and the moves of the turn
/// that began the side, numbered ([`moves::header`]). Nothing in a list with no
/// turn that counts, and nothing for a plug's or an insert's board, which is
/// not the stock.
///
/// After a turn whose origin is a locator hole, the file of the stock is
/// measured from the hole in X and Y, and says so ([`crate::locate`]).
///
/// A file on the 4th axis says what is true of a bar there instead, in a
/// list with no turn too ([`crate::axis::header`]), and what is to be done
/// before it is run ([`crate::axis::BEFORE_RUN`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileSide {
    lines: Vec<String>,
    name: Option<String>,
    origin: Option<crate::locate::SideOrigin>,
    /// Of a file on the 4th axis whose steps are all cut from one side: the
    /// angle the bar is at.
    angle: Option<crate::axis::Angle>,
    /// Of a file on the 4th axis: what is to be done before it is run.
    before_run: Vec<String>,
}

impl FileSide {
    /// Of the file whose first step stands at `index`.
    pub fn of(project: &Project, index: usize) -> FileSide {
        if project.base.held.on_axis() {
            return FileSide::on_axis(project, &[index]);
        }
        let stretches = stretches(project);
        if stretches.last().is_none_or(|last| *last == 0) {
            return FileSide::default();
        }
        let stretch = stretches.get(index).copied().unwrap_or(0);
        let side = side_name(stretch + 1);
        let up = format!("{} up", crate::heights::capital(&side));
        // Nothing of a turn is true of the first side.
        if stretch == 0 {
            return FileSide { lines: vec![up], name: Some(side), ..FileSide::default() };
        }
        let lies = lies(project);
        let lie = lies[index];
        // The lies the turns over and the half spin reach keep the line they
        // always had; every other says where the material ends up and the
        // moves of the turn that began the side.
        let start = stretch_start(project, index);
        let mut lines = match turn_of(project, &project.steps[start]).filter(|_| lie.plan_flips().is_none()) {
            Some(turn) => {
                let before = start.checked_sub(1).map_or(Lie::FIRST, |at| lies[at]);
                moves::header(&side, &side_name(stretch), before, turn)
            }
            None => {
                let how = lie.words().unwrap_or_else(|| "as it first lay".to_string());
                vec![format!("{up}, {how}")]
            }
        };
        let origin = crate::locate::side_origin(project, index);
        match &origin {
            Some(origin) => lines.extend(origin.lines.iter().cloned()),
            None => lines.push("X0 Y0 and Z0 are taken on the stock as it lies now".to_string()),
        }
        // With Z0 on the bed every file says to check the thickness already.
        // The thickness as the material lies: its width or its depth where
        // it stands on an edge.
        if project.base.origin.z == OriginZ::Top {
            let thick = said(lie.size(crate::views::size_of(project))[2]);
            lines.push(match lie.up() {
                Face::Top | Face::Bottom => format!("Its depths count on the stock being {thick} mm thick, as the project says"),
                Face::Left | Face::Right => format!("Its depths count on the stock being {thick} mm thick as it stands, its width as the project says"),
                Face::Front | Face::Back => format!("Its depths count on the stock being {thick} mm thick as it stands, its depth as the project says"),
            });
        }
        lines.extend(crate::locate::on_pins(project, index));
        FileSide { lines, name: Some(side), origin, ..FileSide::default() }
    }

    /// Of the file on the 4th axis that holds the steps at `places`: named by
    /// their side where all are cut from one and the list has a turn that
    /// counts. Nothing of a turn by hand, nor of an origin taken anew, is
    /// true of it.
    fn on_axis(project: &Project, places: &[usize]) -> FileSide {
        let stretches = stretches(project);
        let turned = stretches.last().is_some_and(|last| *last > 0);
        let mut sides = places.iter().filter_map(|&at| stretches.get(at));
        let one = sides.next().filter(|first| sides.all(|side| side == *first));
        let angles = crate::axis::step_angles(project);
        FileSide {
            lines: crate::axis::header(project, places),
            name: one.filter(|_| turned).map(|side| side_name(side + 1)),
            origin: None,
            angle: one.and_then(|_| angles?.get(*places.first()?).map(|step| step.angle)),
            before_run: crate::axis::before_run(project, places),
        }
    }

    /// Of the file that holds the steps at `places` in the list: that of its
    /// first ([`FileSide::of`]), all cut from one side. A file on the 4th
    /// axis may hold steps of several: it says each in its header, and none
    /// in its name.
    pub fn of_steps(project: &Project, places: &[usize]) -> FileSide {
        if project.base.held.on_axis() {
            return FileSide::on_axis(project, places);
        }
        FileSide::of(project, places.first().copied().unwrap_or(0))
    }

    /// The file of a board of its own that is measured as the stock's files
    /// are: with these lines in its header and no side, its origin `origin`.
    pub(crate) fn of_board(lines: Vec<String>, origin: crate::locate::SideOrigin) -> FileSide {
        FileSide { lines, origin: Some(origin), ..FileSide::default() }
    }

    /// The angle the bar is at as the file's steps are cut, on the 4th axis:
    /// None on the bed, and for a file with steps of several sides.
    pub fn angle(&self) -> Option<crate::axis::Angle> {
        self.angle
    }

    /// The origin's own line of the header, `Z0 = ..., X0 Y0 = ...`, of a
    /// file whose work origin is `origin`, on a board of its own (`blank`)
    /// or the stock.
    pub fn origin(&self, origin: &crate::project::WorkOrigin, blank: bool) -> String {
        match &self.origin {
            Some(moved) if !blank => moved.line.clone(),
            _ => origin.describe(blank),
        }
    }

    /// Where the file's zero lies on a board `size` large, in the board's
    /// frame, as [`crate::project::WorkOrigin::offset`] has it: in X and Y
    /// at the place the origin is moved to, where it is. Of a file on the bed:
    /// one on the 4th axis is measured from the axis ([`crate::axis::InFile::zero`]).
    pub fn offset(&self, origin: &crate::project::WorkOrigin, [w, h, t]: [f64; 3], blank: bool) -> [f64; 3] {
        let mut at = origin.offset(w, h, t);
        if let Some(place) = self.origin.as_ref().filter(|_| !blank).and_then(|moved| moved.at) {
            let micro = |v: f64| {
                let r = (v * 1000.0).round() / 1000.0;
                if r == 0.0 { 0.0 } else { r }
            };
            (at[0], at[1]) = (micro(place[0]), micro(place[1]));
        }
        at
    }

    /// What is to be done before the file is run of where its origin is.
    pub fn before(&self, blank: bool) -> Vec<String> {
        if !blank && !self.before_run.is_empty() {
            return self.before_run.clone();
        }
        self.origin.as_ref().filter(|_| !blank).map_or_else(Vec::new, |moved| moved.before.clone())
    }

    /// Whether X0 Y0 are moved off the point of the stock its origin names.
    pub fn moved(&self, blank: bool) -> bool {
        !blank && self.origin.as_ref().is_some_and(|moved| moved.at.is_some())
    }

    /// The lines of the header, after where the origin is: of a file of the
    /// stock (`stock`) only.
    pub fn header(&self, stock: bool) -> Vec<String> {
        if stock {
            self.lines.clone()
        } else {
            Vec::new()
        }
    }

    /// What a file cuts, `what`, for its name, with the side before it: of a
    /// file of the stock (`stock`) only.
    pub fn label(&self, what: &str, stock: bool) -> String {
        match (&self.name, stock) {
            (Some(side), true) => format!("{side} {what}"),
            _ => what.to_string(),
        }
    }
}

/// A length as it is said: to a thousandth, without zeros that say nothing.
fn said(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// How one step of the list stands to the turns, for the page and agents.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepSide {
    pub step_id: String,
    /// The number of the side the step is cut from ([`side_numbers`]), and
    /// what it is called.
    pub side: usize,
    pub side_name: String,
    /// The face of the material, as it first lay, that is up as the step is
    /// cut: "top" for the face first up, "bottom" for its opposite. After a
    /// second turn over, side 3 is the top again. The same as `up`. None at a
    /// slant, where no face is.
    pub face: Option<Face>,
    /// The faces of the material, as it first lay, that are up and at the
    /// front as the step is cut. None at a slant.
    pub up: Option<Face>,
    pub front: Option<Face>,
    /// How many turns that begin a side stand at or above it: 0 before the
    /// first.
    pub stretch: usize,
    /// How the material lies, in words, against how it first lay. None for
    /// the first lie.
    pub lie: Option<String>,
    /// The rotation of the first lie into this one, row by row: a direction
    /// `v` of the material as it first lay is `rotation · v` now. Whole
    /// numbers but at a slant.
    pub rotation: Rotation,
    /// How large the material is as it lies at the step: width (X), depth
    /// (Y) and thickness (Z), mm.
    pub size: [f64; 3],
    /// Of a turn: the turn in words. A turn's side and lie are how the
    /// material lies once it is done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<String>,
    /// Of a turn: its fewest moves in order ([`Turn::moves`]), each as the
    /// file writes it (`about`, `angle`) and in the operator's words, from
    /// how the material lies before it; none for a turn of no change, and
    /// none to a slant or from one, which no move by hand makes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moves: Option<Vec<MoveSaid>>,
    /// Of a turn: where the material ends up, "Up: the front edge. At the
    /// front: the face first underneath."; of a turn of no change, that the
    /// material lies as it lay, before that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<String>,
}

/// Each step of the list with the side it is cut from and how the material
/// lies, in the order of the list.
pub fn step_sides(project: &Project) -> Vec<StepSide> {
    let stretches = stretches(project);
    let shape = lying::shape_of(project);
    let lyings = lyings(project);
    project
        .steps
        .iter()
        .enumerate()
        .zip(stretches)
        .map(|((at, step), stretch)| {
            let lying = lyings[at];
            // A turn that counts, made from how the material lay above it;
            // a suppressed turn is said as made from there too, and does
            // nothing.
            let before = at.checked_sub(1).map_or(Lying::FIRST, |above| lyings[above]);
            let said = match step.task {
                Task::Turn(turn) => Some(TurnSaid::from_lying(before, turn, shape)),
                _ => None,
            };
            StepSide {
                step_id: step.id.clone(),
                side: stretch + 1,
                side_name: side_name(stretch + 1),
                face: lying.lie().map(Lie::up),
                up: lying.lie().map(Lie::up),
                front: lying.lie().map(Lie::front),
                stretch,
                lie: lying.words(shape),
                rotation: lying.rotation(),
                size: lying.size_in(project),
                turn: match step.task {
                    Task::Turn(turn) => Some(turn.words()),
                    _ => None,
                },
                moves: said.as_ref().map(|s| s.moves.clone()),
                ends: said.map(|s| s.ends),
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
