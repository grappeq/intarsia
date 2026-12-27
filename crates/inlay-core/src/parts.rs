//! The placed parts at hand while a step is built.
//!
//! A pocket that clears down to the part, and a step that finishes to the
//! model, work from the part's triangles,
//! set in the stock as the project places it. The core is not given a
//! part's file with the project: whoever builds hands over the parts it
//! holds, each as a [`Model`] made by [`placed`], under the placed model's
//! id in the project. A step that needs a part that is not at hand is
//! refused in words, never cut otherwise.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::model::{Model, Triangle};
#[cfg(test)]
use crate::model::extent;
use crate::project::{FeatureKind, PlacedModel, Project, Step, Task};

/// How far a part handed over may lie from where the project places it
/// before it is taken for another placing of the part, mm.
const PLACED_WITHIN: f64 = 0.01;

/// The placed parts at hand, by the placed model's id in the project. Each
/// is the part set in the stock, as [`placed`] makes it.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    held: BTreeMap<u32, Rc<Model>>,
    /// Why a part that is not at hand cannot be: the reason in words, by id.
    refused: BTreeMap<u32, String>,
}

impl Parts {
    /// No part at hand.
    pub fn none() -> Self {
        Self::default()
    }

    /// These parts and `model`, the placed model `id` set in the stock.
    pub fn with(mut self, id: u32, model: Rc<Model>) -> Self {
        self.insert(id, model);
        self
    }

    /// Says why the placed model `id` is not at hand though its file is
    /// fine, in words, as a build says it of a step that needs it.
    pub fn refuse(&mut self, id: u32, reason: String) {
        self.refused.insert(id, reason);
    }

    /// What a build says of a part it needs that is not at hand: the reason
    /// it was refused for where there is one; where a part was handed over
    /// that does not match its placing ([`Parts::of`]), how it differs; else
    /// [`not_at_hand`].
    pub fn why_not(&self, placed: &PlacedModel) -> String {
        if let Some(reason) = self.refused.get(&placed.id) {
            return reason.clone();
        }
        match self.get(placed.id).and_then(|model| unlike(model, placed)) {
            Some(unlike) => unlike,
            None => not_at_hand(placed),
        }
    }

    /// Puts `model`, the placed model `id` set in the stock, at hand, in
    /// place of any it had under that id.
    pub fn insert(&mut self, id: u32, model: Rc<Model>) {
        self.held.insert(id, model);
    }

    /// The placed model `id`, where it is at hand.
    pub fn get(&self, id: u32) -> Option<&Model> {
        self.held.get(&id).map(Rc::as_ref)
    }

    /// Whether no part is at hand.
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// The placed model `placed` as the project has it set in the stock,
    /// where it is at hand and lies where the project places it: one handed
    /// over for another placing of the part is not taken.
    ///
    /// The part handed over is turned back by the placing's turn, and the
    /// box round it then is the part's own box as it stands: it has the
    /// size the project keeps ([`PlacedModel::size`]), and lies where the
    /// placing puts it. So one stood on another side, or turned another
    /// way, or lying elsewhere, is not taken, whatever its outline: a round
    /// part, which fills the corners of no box, is known as a square one
    /// is.
    pub(crate) fn of(&self, placed: &PlacedModel) -> Option<&Model> {
        let model = self.get(placed.id)?;
        unlike(model, placed).is_none().then_some(model)
    }
}

/// How `model`, a part handed over, differs from where and how large the
/// project has it, `placed`, in words: none where it matches, as
/// [`Parts::of`] takes it.
///
/// The page hands over the part read from the file the placing's
/// fingerprint names, of the body it names, and the project keeps the size
/// the page read of it when it was placed. They differ where the size is
/// stale, as in a file written by hand or by another app, or where the file
/// is read otherwise than when it was placed. Placing the part again writes
/// its size anew; bringing the file again changes nothing.
fn unlike(model: &Model, placed: &PlacedModel) -> Option<String> {
    let Some((here, at)) = as_it_lies(model, placed.turn) else {
        return Some(not_at_hand(placed));
    };
    let near = |a: f64, b: f64| (a - b).abs() <= PLACED_WITHIN;
    let there = placed.size;
    let place = |v: [f64; 3]| v.iter().map(|&n| mm(n)).collect::<Vec<_>>();
    if !(near(here[0], there[0]) && near(here[1], there[1]) && near(here[2], there[2])) {
        let (a, b) = (place(here), place(there));
        return Some(format!(
            "\"{}\" does not match its place in the project: it is {} by {} by {} mm here and {} by {} by {} mm in the project. Place it again.",
            placed.name, a[0], a[1], a[2], b[0], b[1], b[2]
        ));
    }
    let lies = near(at[0], placed.at[0]) && near(at[1], placed.at[1]) && near(at[2], placed.lift);
    if !lies {
        let (a, b) = (place(at), place([placed.at[0], placed.at[1], placed.lift]));
        return Some(format!(
            "\"{}\" does not match its place in the project: its lowest corner is at {}, {}, {} mm here and at {}, {}, {} mm in the project. Place it again.",
            placed.name, a[0], a[1], a[2], b[0], b[1], b[2]
        ));
    }
    None
}

/// What a placing of `model`, a part set in the stock, turned by `turn`
/// degrees, would say of it: its size ([`PlacedModel::size`]), and where it
/// lies and how high it is lifted ([`PlacedModel::at`] and `lift`). None of
/// a part with no triangles, or with a corner that is not a number.
///
/// The part is turned back about the stock's corner, where the box round it
/// is its own box as it stands; that box turned again has the box round it
/// whose lower left corner a placing names: [`PlacedModel::place`] undone.
/// The box round the part as it lies says neither its size nor its place
/// once it is turned off the square, as a part reaches the sides of that
/// box only where it fills the corners of its own: a round part never does.
fn as_it_lies(model: &Model, turn: f64) -> Option<([f64; 3], [f64; 3])> {
    let (sin, cos) = turn.to_radians().sin_cos();
    let back = |p: [f64; 3]| [p[0] * cos + p[1] * sin, p[1] * cos - p[0] * sin, p[2]];
    let (low, high) = extent_of(model.triangles().iter().flatten().map(|&p| back(p)))?;
    let size = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
    // The least of the corners of its own box, turned about the first.
    let turned = |x: f64, y: f64| [x * cos - y * sin, x * sin + y * cos];
    let corners = [turned(0.0, 0.0), turned(size[0], 0.0), turned(size[0], size[1]), turned(0.0, size[1])];
    let corner = corners.iter().fold([f64::INFINITY; 2], |least, c| [least[0].min(c[0]), least[1].min(c[1])]);
    let [x, y] = turned(low[0], low[1]);
    Some((size, [x + corner[0], y + corner[1], low[2]]))
}

/// The box round `points`: its least and greatest corner. None of no
/// point, or where one is not a number, as [`crate::model::extent`] has it.
fn extent_of(mut points: impl Iterator<Item = [f64; 3]>) -> Option<([f64; 3], [f64; 3])> {
    let first = points.next()?;
    std::iter::once(first).chain(points).try_fold((first, first), |(low, high), p| {
        p.iter().all(|n| n.is_finite()).then(|| {
            (
                [low[0].min(p[0]), low[1].min(p[1]), low[2].min(p[2])],
                [high[0].max(p[0]), high[1].max(p[1]), high[2].max(p[2])],
            )
        })
    })
}

/// A length as a sentence says it: to a hundredth, without zeros that say
/// nothing.
fn mm(value: f64) -> String {
    let text = format!("{:.2}", value + 0.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_string() } else { text.to_string() }
}

/// The part of `triangles`, the file's own, set in the stock as `placed`
/// says: stood, turned and moved, with z in mm above the stock's bottom.
pub fn placed(triangles: &[Triangle], placed: &PlacedModel) -> Model {
    Model::of_a_part(&placed.place(triangles), placed.own_box(triangles))
}

/// `placed` with the size its part, of `triangles`, has as it stands: what
/// the page writes of a part it reads.
#[cfg(test)]
pub(crate) fn sized(triangles: &[Triangle], placed: &PlacedModel) -> PlacedModel {
    let standing = PlacedModel { turn: 0.0, ..placed.clone() };
    let (low, high) = extent(&standing.place(triangles)).unwrap_or(([0.0; 3], [0.0; 3]));
    PlacedModel { size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]], ..placed.clone() }
}

/// What the triangles of a placed part, set in the stock, hang on: the
/// file's fingerprint, the body, the side up, the tilt, the turn, where it lies and
/// how high it is lifted. As [`crate::against::map_key`] is made, without
/// the grid and the stock's thickness, which the triangles do not hang on.
pub fn part_key(placed: &PlacedModel) -> String {
    let n = |v: f64| v + 0.0;
    let up = crate::tilt::said(placed);
    let body = placed.body.map_or("all".to_string(), |b| b.to_string());
    format!(
        "{}|{body}|{up}|{:?}|{:?}|{:?}|{:?}",
        placed.fingerprint,
        n(placed.turn),
        n(placed.at[0]),
        n(placed.at[1]),
        n(placed.lift),
    )
}

/// The ids of the placed models whose triangles a build of `step` asks for:
/// those its cuts are made from ([`cut_from`]) first, and the parts of the steps
/// above it that turn the bar in their cuts: where those cut the bar to, and how
/// thin, is said of every step below them that cuts. Without one of the latter the
/// step is built all the same, by the box round the part. Each once.
pub fn wanted_by(project: &Project, step: &Step) -> Vec<u32> {
    let mut ids = cut_from(project, step);
    if step.task.cuts() {
        let at = project.steps.iter().position(|one| one.id == step.id).unwrap_or(0);
        for id in project.turned_above(at) {
            if !ids.contains(&id) && project.design.iter().flat_map(|d| &d.models).any(|m| m.id == id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// The ids of the placed models whose triangles the cuts of `step` are made
/// from: those whose outline or sloped or curved faces it holds, of a pocket that
/// clears down to the part, or of a step that finishes to the model, which
/// always goes down to it, and the part of a step that turns the bar in its
/// cuts. Without one of them the step is refused. None for any other step. Each
/// once, in the order of the step's shapes.
pub(crate) fn cut_from(project: &Project, step: &Step) -> Vec<u32> {
    if let Some(id) = step.task.turned_part() {
        return project.design.iter().flat_map(|d| &d.models).map(|m| m.id).filter(|of| *of == id).collect();
    }
    let down_to_the_part = match step.task {
        Task::Pocket { .. } => step.from_model.as_ref().is_some_and(|tie| tie.to_model.is_some()),
        Task::Finish(_) => true,
        _ => false,
    };
    let Some(design) = project.design.as_ref().filter(|_| down_to_the_part) else {
        return Vec::new();
    };
    let mut ids: Vec<u32> = Vec::new();
    for id in &step.region_ids {
        let Some(feature) = design.regions.iter().find(|r| r.id == *id).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        let known = design.models.iter().any(|m| m.id == feature.model);
        let held = matches!(feature.kind, FeatureKind::Outline | FeatureKind::Surface);
        if held && !feature.lost && known && !ids.contains(&feature.model) {
            ids.push(feature.model);
        }
    }
    ids
}

/// The ids of the placed models whose triangles a build of `project` asks for:
/// those of the parts whose shapes a pocket that clears down to the part or a
/// step that finishes to the model holds, and those a step turns, suppressed or not, since whoever asks does not know beforehand
/// which step is built. Each once, in the order of the list.
pub fn wanted(project: &Project) -> Vec<u32> {
    let mut ids: Vec<u32> = Vec::new();
    for step in &project.steps {
        for id in wanted_by(project, step) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// What a build of `step` hangs on beyond its text: whether each part it
/// asks for is at hand. None for a step that asks for none, whose keys stay as
/// they were.
pub(crate) fn at_hand_key(project: &Project, step: &Step, parts: &Parts) -> Option<String> {
    let wanted = wanted_by(project, step);
    if wanted.is_empty() {
        return None;
    }
    let design = project.design.as_ref()?;
    let said: Vec<String> = wanted
        .iter()
        .map(|id| {
            let here = design.models.iter().find(|m| m.id == *id).and_then(|m| parts.of(m)).is_some();
            let why = design.models.iter().find(|m| m.id == *id).map(|m| parts.why_not(m)).filter(|_| !here);
            format!("{id}:{}", if here { "here".to_string() } else { format!("not here {}", why.unwrap_or_default()) })
        })
        .collect();
    Some(format!("parts {}", said.join(",")))
}

/// What a build says of a part it needs that is not at hand: the part's
/// file, by its name.
pub fn not_at_hand(placed: &PlacedModel) -> String {
    format!("The file of \"{}\" is not read here: bring it, and generate again.", placed.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Up;
    use crate::project::tests::sample_with_to_model;

    #[test]
    fn a_part_is_set_in_the_stock_and_known_by_where_it_lies() {
        let p = sample_with_to_model();
        let design = p.design.as_ref().unwrap();
        let first = &sized(&crate::model::fixtures::plate_with_pocket(), &design.models[0]);
        let part = placed(&crate::model::fixtures::plate_with_pocket(), first);
        let (low, _) = extent(part.triangles()).unwrap();
        assert!((low[0] - first.at[0]).abs() < 1e-9 && (low[1] - first.at[1]).abs() < 1e-9);
        assert!((low[2] - first.lift).abs() < 1e-9);
        let parts = Parts::none().with(first.id, Rc::new(part.clone()));
        assert!(parts.get(first.id).is_some() && parts.of(first).is_some());
        assert!(Parts::none().get(first.id).is_none());
        // Handed over for another placing, it is not the part.
        let moved = PlacedModel { at: [first.at[0] + 1.0, first.at[1]], ..first.clone() };
        assert!(parts.of(&moved).is_none());
        // Its key changes with whatever the triangles hang on, and not
        // with its name or its size.
        let key = part_key(first);
        assert_ne!(part_key(&moved), key);
        assert_ne!(part_key(&PlacedModel { lift: 1.0, ..first.clone() }), key);
        assert_ne!(part_key(&PlacedModel { turn: 90.0, ..first.clone() }), key);
        assert_ne!(part_key(&PlacedModel { body: Some(3), ..first.clone() }), key);
        assert_eq!(part_key(&PlacedModel { name: "other.step".into(), ..first.clone() }), key);
    }

    /// A part handed over turned or stood otherwise than the project has it
    /// is not taken, though its lower corner lies where the project places
    /// it: if this fails, a pocket clears down to a part that is not there.
    #[test]
    fn a_part_turned_or_stood_otherwise_is_not_the_part() {
        let triangles = crate::model::fixtures::plate_with_pocket();
        let (low, high) = extent(&triangles).unwrap();
        let size = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
        assert!((size[0] - size[1]).abs() > 1.0, "the part is not square: {size:?}");
        let flat = PlacedModel {
            up: Up::PlusZ,
            turn: 0.0,
            at: [5.0, 7.0],
            lift: 0.0,
            size,
            ..sample_with_to_model().design.unwrap().models[0].clone()
        };
        let turned = PlacedModel { turn: 90.0, size, ..flat.clone() };
        let side_up = PlacedModel { up: Up::PlusY, ..flat.clone() };
        let (low, high) = extent(&side_up.place(&triangles)).unwrap();
        let on_its_side = PlacedModel { size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]], ..side_up };
        let at_an_angle = PlacedModel { turn: 30.0, ..flat.clone() };
        for (asked, handed) in [(&flat, &turned), (&turned, &flat), (&flat, &on_its_side), (&on_its_side, &flat)] {
            let parts = Parts::none().with(flat.id, Rc::new(placed(&triangles, handed)));
            assert!(parts.of(asked).is_none(), "{:?} {} taken for {:?} {}", handed.up, handed.turn, asked.up, asked.turn);
            assert!(parts.of(handed).is_some(), "{:?} {}", handed.up, handed.turn);
        }
        // Turned off the square, it is known as surely: by its own box,
        // turned back.
        let parts = Parts::none().with(flat.id, Rc::new(placed(&triangles, &at_an_angle)));
        assert!(parts.of(&at_an_angle).is_some());
        assert!(parts.of(&flat).is_none());
    }

    /// A part whose placing has a size gone stale is refused with how it
    /// differs and what mends it: if this fails, it is said to be not read
    /// here, and bringing its file again never helps.
    #[test]
    fn a_part_unlike_its_placing_is_said_so() {
        let triangles = crate::model::fixtures::plate_with_pocket();
        let flat = sized(
            &triangles,
            &PlacedModel { up: Up::PlusZ, turn: 0.0, at: [5.0, 7.0], lift: 0.0, ..sample_with_to_model().design.unwrap().models[0].clone() },
        );
        let parts = Parts::none().with(flat.id, Rc::new(placed(&triangles, &flat)));
        assert_eq!(flat.size, [40.0, 30.0, 10.0]);
        let stale = PlacedModel { size: [30.0, 40.0, 10.0], ..flat.clone() };
        assert!(parts.of(&stale).is_none());
        assert_eq!(
            parts.why_not(&stale),
            format!("\"{}\" does not match its place in the project: it is 40 by 30 by 10 mm here and 30 by 40 by 10 mm in the project. Place it again.", flat.name)
        );
        let lower = PlacedModel { size: [40.0, 30.0, 12.5], ..flat.clone() };
        assert!(parts.why_not(&lower).contains("it is 40 by 30 by 10 mm here and 40 by 30 by 12.5 mm in the project"));
        let moved = PlacedModel { at: [6.0, 7.0], ..flat.clone() };
        assert!(parts.why_not(&moved).contains("its lowest corner is at 5, 7, 0 mm here and at 6, 7, 0 mm in the project. Place it again."));
        // Of a part turned, the sizes said are those of the part as it
        // stands before it is turned, as the project keeps them.
        let quarter = PlacedModel { turn: 90.0, ..flat.clone() };
        let turned = Parts::none().with(flat.id, Rc::new(placed(&triangles, &quarter)));
        assert!(turned.of(&quarter).is_some());
        assert!(turned.why_not(&PlacedModel { size: [30.0, 40.0, 10.0], ..quarter.clone() }).contains("it is 40 by 30 by 10 mm here and 30 by 40 by 10 mm in the project"));
        let askew = PlacedModel { turn: 33.3, ..flat.clone() };
        let turned = Parts::none().with(flat.id, Rc::new(placed(&triangles, &askew)));
        assert!(turned.why_not(&PlacedModel { size: [40.0, 31.0, 10.0], ..askew.clone() }).contains("it is 40 by 30 by 10 mm here and 40 by 31 by 10 mm in the project"));
        assert!(turned.why_not(&PlacedModel { at: [5.0, 9.0], ..askew.clone() }).contains("its lowest corner is at 5, 7, 0 mm here and at 5, 9, 0 mm in the project"));
        // Matching, nothing is said; not handed over, it is not read here.
        assert!(parts.of(&flat).is_some());
        assert_eq!(Parts::none().why_not(&stale), not_at_hand(&stale));
        // A reason it was refused for comes first.
        let mut refused = parts.clone();
        refused.refuse(flat.id, "Too many.".into());
        assert_eq!(refused.why_not(&stale), "Too many.");
    }

    /// A disc of 64 sides, 40 across and 10 high; a cone's lower part, 30
    /// across at its foot and 20 at its top; and a prism on a triangle,
    /// which fills three corners of its box.
    fn round_parts() -> Vec<(&'static str, Vec<Triangle>)> {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{band, cap, cap_down, counterbore};
        let disc = circle(20.0, 20.0, 20.0, 64);
        let mut cylinder = band(&disc, 10.0, &disc, 0.0);
        cylinder.extend(cap(&disc, 10.0));
        cylinder.extend(cap_down(&disc, 0.0));
        let (foot, top) = (circle(0.0, 0.0, 15.0, 48), circle(0.0, 0.0, 10.0, 48));
        let mut cone = band(&top, 8.0, &foot, 0.0);
        cone.extend(cap(&top, 8.0));
        cone.extend(cap_down(&foot, 0.0));
        let three = vec![[0.0, 0.0], [40.0, 0.0], [0.0, 30.0]];
        let mut prism = band(&three, 10.0, &three, 0.0);
        prism.extend(cap(&three, 10.0));
        prism.extend(cap_down(&three, 0.0));
        vec![("cylinder", cylinder), ("counterbore", counterbore(false)), ("cone", cone), ("prism", prism)]
    }

    fn standing(triangles: &[Triangle], turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        let first = sample_with_to_model().design.unwrap().models[0].clone();
        sized(triangles, &PlacedModel { up: Up::PlusZ, turn, at, lift, ..first })
    }

    /// A part that does not fill the corners of its box is taken however it
    /// is turned, at every third of a degree and wherever it lies, and what
    /// its placing says of it is found again to far less than the
    /// hundredth it may differ by. If this fails, a pocket down to a round
    /// part turned off the square is refused, and placing it again does
    /// not help.
    #[test]
    fn a_round_part_is_the_part_however_it_is_turned() {
        let mut most: f64 = 0.0;
        for (name, triangles) in round_parts() {
            for step in 0..=2160 {
                let turn = step as f64 / 3.0 - 360.0;
                for (at, lift) in [([15.0, 15.0], 0.0), ([35.411, 31.216], 2.5), ([99_000.0, 0.0], 0.0)] {
                    let asked = standing(&triangles, turn, at, lift);
                    let part = placed(&triangles, &asked);
                    let (size, lies) = as_it_lies(&part, asked.turn).unwrap();
                    for (here, there) in size.iter().zip(asked.size).chain(lies.iter().zip([at[0], at[1], lift])) {
                        most = most.max((here - there).abs());
                    }
                    let parts = Parts::none().with(asked.id, Rc::new(part));
                    assert!(parts.of(&asked).is_some(), "{name} turned {turn} at {at:?}: {}", parts.why_not(&asked));
                }
            }
        }
        // Measured: 4.4e-11 mm, of a part 99 m from the stock's corner.
        assert!(most < 1e-9, "{most}");
    }

    /// A round part turned off the square that lies elsewhere than its
    /// placing says, is lifted or turned otherwise, or whose size in the
    /// project is stale, is not taken, and is said to differ. If this
    /// fails, a pocket clears down to a part that is not where it cuts.
    #[test]
    fn a_round_part_placed_otherwise_is_not_the_part() {
        for (name, triangles) in round_parts() {
            for turn in [0.0, 7.0, 30.0, 45.0, 90.0, 137.5, 200.0, 301.3, -22.5] {
                let asked = standing(&triangles, turn, [15.0, 15.0], 0.0);
                let parts = Parts::none().with(asked.id, Rc::new(placed(&triangles, &asked)));
                assert!(parts.of(&asked).is_some(), "{name} {turn}");
                let size = asked.size;
                let others = [
                    ("moved along x", PlacedModel { at: [15.05, 15.0], ..asked.clone() }, "its lowest corner is at"),
                    ("moved along y", PlacedModel { at: [15.0, 14.95], ..asked.clone() }, "its lowest corner is at"),
                    ("lifted", PlacedModel { lift: 0.05, ..asked.clone() }, "its lowest corner is at"),
                    ("wider", PlacedModel { size: [size[0] + 0.05, size[1], size[2]], ..asked.clone() }, " mm in the project. Place it again."),
                    ("less deep", PlacedModel { size: [size[0], size[1] - 0.05, size[2]], ..asked.clone() }, " mm in the project. Place it again."),
                    ("higher", PlacedModel { size: [size[0], size[1], size[2] + 0.05], ..asked.clone() }, " mm in the project. Place it again."),
                ];
                for (how, other, says) in others {
                    assert!(parts.of(&other).is_none(), "{name} turned {turn}, {how}: taken");
                    let why = parts.why_not(&other);
                    assert!(why.contains("does not match its place in the project") && why.contains(says), "{name} turned {turn}, {how}: {why}");
                }
                // Turned otherwise, a part that is not round is not taken,
                // but by half a turn, which leaves its box as it was. A
                // disc is: turned, it is the same disc, and its box says
                // nothing of what is in it, as a square plate's does not
                // of a quarter turn.
                if name == "prism" {
                    for by in [-90.0, -30.0, -1.0, 0.5, 2.0, 45.0, 135.0] {
                        let other = PlacedModel { turn: turn + by, ..asked.clone() };
                        assert!(parts.of(&other).is_none(), "{name} turned {turn}, asked {by} more: taken");
                        assert!(parts.why_not(&other).ends_with("Place it again."));
                    }
                }
            }
        }
    }

    /// Where a part lies is said as its placing would say it, not as the
    /// corner of the box round it, which a round part does not reach.
    #[test]
    fn a_round_part_moved_is_said_to_lie_where_its_placing_would_have_it() {
        let (_, cylinder) = round_parts().swap_remove(0);
        let asked = standing(&cylinder, 30.0, [15.0, 15.0], 0.0);
        let parts = Parts::none().with(asked.id, Rc::new(placed(&cylinder, &asked)));
        let moved = PlacedModel { at: [18.0, 15.0], ..asked.clone() };
        assert_eq!(
            parts.why_not(&moved),
            format!("\"{}\" does not match its place in the project: its lowest corner is at 15, 15, 0 mm here and at 18, 15, 0 mm in the project. Place it again.", asked.name)
        );
    }

    #[test]
    fn the_parts_wanted_are_those_a_pocket_down_to_the_part_holds_the_outline_of() {
        let mut p = sample_with_to_model();
        let to_model = p.steps.iter().find(|s| s.id == "m-to-model").unwrap().clone();
        let design = p.design.as_ref().unwrap();
        let outline = design.regions.iter().find(|r| r.id == to_model.region_ids[0]).unwrap();
        let model = outline.feature.as_ref().unwrap().model;
        assert_eq!(wanted(&p), vec![model]);
        assert_eq!(wanted_by(&p, &to_model), vec![model]);
        // No other step wants a part.
        for step in p.steps.iter().filter(|s| s.id != "m-to-model") {
            assert!(wanted_by(&p, step).is_empty(), "{}", step.id);
            assert_eq!(at_hand_key(&p, step, &Parts::none()), None);
        }
        // Suppressed, it still wants it.
        p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap().suppressed = true;
        assert_eq!(wanted(&p), vec![model]);
        // Without toModel, nothing.
        p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap().from_model.as_mut().unwrap().to_model = None;
        assert!(wanted(&p).is_empty());
    }

    /// A pocket down to the part held to a sloped or curved face alone wants
    /// that face's part; once the face is lost from its file, none. If this
    /// fails, such a pocket is built without its part and refused.
    #[test]
    fn a_pocket_held_to_a_sloped_face_wants_its_part() {
        let mut p = sample_with_to_model();
        let step = p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap();
        step.region_ids = vec![21];
        let step = step.clone();
        let design = p.design.as_ref().unwrap();
        let face = design.regions.iter().find(|r| r.id == 21).unwrap().feature.as_ref().unwrap();
        assert_eq!(face.kind, crate::project::FeatureKind::Surface);
        let model = face.model;
        assert_eq!(wanted_by(&p, &step), vec![model]);
        assert_eq!(wanted(&p), vec![model]);
        let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 21).unwrap();
        region.feature.as_mut().unwrap().lost = true;
        assert!(wanted_by(&p, &step).is_empty());
    }

    #[test]
    fn a_part_refused_for_a_reason_is_said_so_and_is_known_by_it() {
        let p = sample_with_to_model();
        let design = p.design.as_ref().unwrap();
        let placed = &design.models[0];
        let step = p.steps.iter().find(|s| s.id == "m-to-model").unwrap();
        let mut parts = Parts::none();
        assert_eq!(parts.why_not(placed), not_at_hand(placed));
        let plain = at_hand_key(&p, step, &parts);
        parts.refuse(placed.id, "Too many parts.".into());
        assert_eq!(parts.why_not(placed), "Too many parts.");
        assert_ne!(at_hand_key(&p, step, &parts), plain);
    }
}
