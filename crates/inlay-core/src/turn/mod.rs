//! The material turned over by hand, as a step of the list, and how it lies
//! for every other step.
//!
//! A turn is a step done by hand with no file, as a glue-up is: it ends the
//! file before it. How the material lies at a step is worked out by taking
//! the turns above it in order from the first lie ([`lies`]); a turn that is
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

mod lie;
pub use lie::{Axis, Face, Lie, Turn};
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
/// suppressed.
fn turn_of(project: &Project, step: &Step) -> Option<Turn> {
    match step.task {
        Task::Turn(turn) if !project.is_suppressed(step) => Some(turn),
        _ => None,
    }
}

/// For each step of the list, how many turns that count stand at or above
/// it: 0 before the first. A turn is the first step of the stretch it begins.
pub fn stretches(project: &Project) -> Vec<usize> {
    let mut turns = 0;
    project
        .steps
        .iter()
        .map(|step| {
            turns += usize::from(turn_of(project, step).is_some());
            turns
        })
        .collect()
}

/// For each step of the list, how the material lies as it is cut: the turns
/// that count above it taken in order from the first lie. A turn's own is
/// how the material lies once it is done.
pub fn lies(project: &Project) -> Vec<Lie> {
    let mut lie = Lie::FIRST;
    project
        .steps
        .iter()
        .map(|step| {
            if let Some(turn) = turn_of(project, step) {
                lie = lie.turned(turn);
            }
            lie
        })
        .collect()
}

/// The place of the first turn that counts, if any.
pub fn first_turn(project: &Project) -> Option<usize> {
    project.steps.iter().position(|step| turn_of(project, step).is_some())
}

/// Where the stretch of step `index` begins: the place of the last turn that
/// counts at or above it, or 0.
pub fn stretch_start(project: &Project, index: usize) -> usize {
    project.steps[..=index.min(project.steps.len().saturating_sub(1))]
        .iter()
        .rposition(|step| turn_of(project, step).is_some())
        .unwrap_or(0)
}

/// What the cuts of step `index` hang on of the turns above it, for keeping
/// what it came to: nothing before the first turn.
pub fn key(project: &Project, index: usize) -> String {
    let turned = match stretches(project).get(index) {
        Some(&stretch) if stretch > 0 => format!("|turned {stretch} {:?}", lies(project)[index].rotation()),
        _ => String::new(),
    };
    // And where its file is measured from, and what pin holes mirror about.
    turned + &crate::locate::key(project, index)
}

/// The word the file of step `index` is kept by in the timeline's cache,
/// beside what [`key`] says: "part", and before the first turn of a list
/// that has one, the side too, which the file's name and header say
/// ([`FileSide`]) though its cuts are the same. After the first turn [`key`]
/// holds the side already.
pub fn part_key(project: &Project, index: usize) -> String {
    let stretches = stretches(project);
    let turned = stretches.last().is_some_and(|last| *last > 0);
    match stretches.get(index) {
        Some(0) if turned => format!("part|{}", side_name(1)),
        _ => "part".to_string(),
    }
}

/// The project as the material lies at step `index`, to build that step
/// from: the drawing turned into the frame as it lies, every step of another
/// stretch left out (suppressed, with no shapes and nothing from the part),
/// the turns taken as done (suppressed, so that this is the first lie), and
/// after a turn the parts' models left out, which stand as the material first
/// lay. The project itself where the list has no turn that counts.
///
/// A drawn shape keeps its place in the material: turned over about Y, a
/// point `x, y` of a drawing `w` wide comes to `w - x, y`; about X, to
/// `x, h - y`. The outlines keep their winding and their points' order, so
/// that tabs placed on them stay where they were put, and every builder cuts
/// them as it cuts any shape.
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
    if stretches.last().is_none_or(|last| *last == 0) {
        return Cow::Borrowed(project);
    }
    let lie = lies(project).get(index).copied().unwrap_or(Lie::FIRST);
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
    if let Some(design) = &mut out.design {
        if let Some(flips) = lie.plan_flips().filter(|_| lay) {
            self::lay(design, flips);
        }
        if mine > 0 {
            design.models.clear();
        }
    }
    Cow::Owned(out)
}

/// Turns a drawing into the frame of a material turned end for end along X
/// (`flips.0`) and along Y (`flips.1`), seen from above. The drawing's own
/// mirror does the first, as it always has, outlines' winding restored where
/// they are placed; the second is the first with the drawing spun half round,
/// which turns every point it keeps and keeps their order and winding.
fn lay(design: &mut Design, (along_x, along_y): (bool, bool)) {
    if along_x != along_y {
        design.mirror = !design.mirror;
    }
    if !along_y {
        return;
    }
    let (w, h) = (design.width, design.height);
    let spin = |ring: &mut Vec<crate::geom::Point>| {
        for p in ring.iter_mut() {
            *p = [w - p[0], h - p[1]];
        }
    };
    for region in &mut design.regions {
        spin(&mut region.outer);
        region.holes.iter_mut().for_each(spin);
        if let Some(feature) = &mut region.feature {
            for area in &mut feature.areas {
                spin(&mut area.outer);
                area.holes.iter_mut().for_each(spin);
            }
        }
    }
}

/// What keeps step `index` from being cut where it stands after a turn, in
/// words: a step that takes its depths from the part, or that holds a part's
/// shapes, which are the part as the material first lay. Empty before the
/// first turn and for every other step.
pub fn refusals(project: &Project, index: usize) -> Vec<String> {
    let after = stretches(project).get(index).is_some_and(|stretch| *stretch > 0);
    let Some(step) = project.steps.get(index).filter(|_| after) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if lies(project)[index].plan_flips().is_none() {
        out.push("The material lies in a way its drawing is not turned into yet: only a turn over is built.".to_string());
    }
    let part_shapes = project.design.as_ref().is_some_and(|design| {
        design
            .regions
            .iter()
            .any(|r| r.feature.is_some() && step.region_ids.contains(&r.id))
    });
    if step.from_model.is_some() {
        out.push("A step that takes its depths from the part is cut before the first turn only: the part's shapes as the material lies after a turn are not built yet. Move it above the turn.".to_string());
    } else if part_shapes {
        out.push("Its shapes are the part's, as the material first lay: the part's shapes as the material lies after a turn are not built yet. Draw the shapes, or move the step above the turn.".to_string());
    }
    // A locator hole its file is to be measured from that cannot be.
    out.extend(crate::locate::origin_refusals(project, index));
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

/// What a part's check says where the list turns the material: the cuts after
/// the first turn are not held against the part. None for a list with no turn
/// that counts.
pub fn not_held(project: &Project) -> Option<String> {
    first_turn(project).map(|_| {
        format!(
            "Cuts after the turn are not held against it: what is said is the part as {} leaves it.",
            side_name(1)
        )
    })
}

/// What a file of the stock says of the side up, in its header and its
/// name, in a list with a turn that counts: before the first turn the side
/// alone ("Side 1 up"); after it the side, how the material lies, where the
/// origin is taken and what the depths count on. Nothing in a list with no
/// turn that counts, and nothing for a plug's or an insert's board, which is
/// not the stock.
///
/// After a turn whose origin is a locator hole, the file of the stock is
/// measured from the hole in X and Y, and says so ([`crate::locate`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileSide {
    lines: Vec<String>,
    name: Option<String>,
    origin: Option<crate::locate::SideOrigin>,
}

impl FileSide {
    /// Of the file whose first step stands at `index`.
    pub fn of(project: &Project, index: usize) -> FileSide {
        let stretches = stretches(project);
        if stretches.last().is_none_or(|last| *last == 0) {
            return FileSide::default();
        }
        let stretch = stretches.get(index).copied().unwrap_or(0);
        let side = side_name(stretch + 1);
        let up = format!("{} up", crate::heights::capital(&side));
        // Nothing of a turn is true of the first side.
        if stretch == 0 {
            return FileSide { lines: vec![up], name: Some(side), origin: None };
        }
        let lie = lies(project)[index];
        let how = lie.words().unwrap_or_else(|| "as it first lay".to_string());
        let mut lines = vec![format!("{up}, {how}")];
        let origin = crate::locate::side_origin(project, index);
        match &origin {
            Some(origin) => lines.extend(origin.lines.iter().cloned()),
            None => lines.push("X0 Y0 and Z0 are taken on the stock as it lies now".to_string()),
        }
        // With Z0 on the bed every file says to check the thickness already.
        if project.base.origin.z == OriginZ::Top {
            lines.push(format!(
                "Its depths count on the stock being {} mm thick, as the project says",
                said(project.base.thickness)
            ));
        }
        lines.extend(crate::locate::on_pins(project, index));
        FileSide { lines, name: Some(side), origin }
    }

    /// The file of a board of its own that is measured as the stock's files
    /// are: with these lines in its header and no side, its origin `origin`.
    pub(crate) fn of_board(lines: Vec<String>, origin: crate::locate::SideOrigin) -> FileSide {
        FileSide { lines, name: None, origin: Some(origin) }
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
    /// at the place the origin is moved to, where it is.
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
    /// second turn over, side 3 is the top again.
    pub face: Face,
    /// How many turns that count stand at or above it: 0 before the first.
    pub stretch: usize,
    /// How the material lies, in words, against how it first lay. None for
    /// the first lie.
    pub lie: Option<String>,
    /// The rotation of the first lie into this one, row by row: a direction
    /// `v` of the material as it first lay is `rotation · v` now.
    pub rotation: [[i8; 3]; 3],
    /// Of a turn: the turn in words. A turn's side and lie are how the
    /// material lies once it is done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<String>,
}

/// Each step of the list with the side it is cut from and how the material
/// lies, in the order of the list.
pub fn step_sides(project: &Project) -> Vec<StepSide> {
    let stretches = stretches(project);
    project
        .steps
        .iter()
        .zip(lies(project))
        .zip(stretches)
        .map(|((step, lie), stretch)| StepSide {
            step_id: step.id.clone(),
            side: stretch + 1,
            side_name: side_name(stretch + 1),
            face: lie.up(),
            stretch,
            lie: lie.words(),
            rotation: lie.rotation(),
            turn: match step.task {
                Task::Turn(turn) => Some(turn.words()),
                _ => None,
            },
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
