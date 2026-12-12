//! The placed parts at hand while a step is built.
//!
//! A pocket that clears down to the part works from the part's triangles,
//! set in the stock as the project places it. The core is not given a
//! part's file with the project: whoever builds hands over the parts it
//! holds, each as a [`Model`] made by [`placed`], under the placed model's
//! id in the project. A step that needs a part that is not at hand is
//! refused in words, never cut otherwise.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::model::{extent, Model, Triangle};
use crate::project::{FeatureKind, PlacedModel, Project, Step, Task, Up};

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
    /// it was refused for where there is one, else [`not_at_hand`].
    pub fn why_not(&self, placed: &PlacedModel) -> String {
        self.refused.get(&placed.id).cloned().unwrap_or_else(|| not_at_hand(placed))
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
    /// The part handed over has its lower corner where the project places
    /// it, and its height and the box round it as the project has them
    /// ([`PlacedModel::bounds`]): so one stood on another side, or turned
    /// another way, is not taken though it lies at the same corner. Turned
    /// off the square, a part is only within its box, which it need not
    /// fill.
    pub(crate) fn of(&self, placed: &PlacedModel) -> Option<&Model> {
        let model = self.get(placed.id)?;
        let (low, high) = extent(model.triangles())?;
        let near = |a: f64, b: f64| (a - b).abs() <= PLACED_WITHIN;
        let within = |a: f64, b: f64| a <= b + PLACED_WITHIN;
        let [_, _, x1, y1] = placed.bounds();
        let square = (placed.turn / 90.0 - (placed.turn / 90.0).round()).abs() < 1e-9;
        let sides = if square {
            near(high[0], x1) && near(high[1], y1)
        } else {
            within(high[0], x1) && within(high[1], y1)
        };
        let lies = near(low[0], placed.at[0]) && near(low[1], placed.at[1]) && near(low[2], placed.lift);
        (lies && sides && near(high[2] - low[2], placed.size[2])).then_some(model)
    }
}

/// The part of `triangles`, the file's own, set in the stock as `placed`
/// says: stood, turned and moved, with z in mm above the stock's bottom.
pub fn placed(triangles: &[Triangle], placed: &PlacedModel) -> Model {
    Model::new(&placed.place(triangles))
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
/// file's fingerprint, the body, the side up, the turn, where it lies and
/// how high it is lifted. As [`crate::against::map_key`] is made, without
/// the grid and the stock's thickness, which the triangles do not hang on.
pub fn part_key(placed: &PlacedModel) -> String {
    let n = |v: f64| v + 0.0;
    let up = match placed.up {
        Up::PlusZ => "+z",
        Up::MinusZ => "-z",
        Up::PlusY => "+y",
        Up::MinusY => "-y",
        Up::PlusX => "+x",
        Up::MinusX => "-x",
    };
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

/// The ids of the placed models whose triangles a build of `step` needs:
/// those whose outline it holds, of a pocket that clears down to the part.
/// None for any other step. Each once, in the order of the step's shapes.
pub fn wanted_by(project: &Project, step: &Step) -> Vec<u32> {
    let down_to_the_part = matches!(step.task, Task::Pocket { .. })
        && step.from_model.as_ref().is_some_and(|tie| tie.to_model.is_some());
    let Some(design) = project.design.as_ref().filter(|_| down_to_the_part) else {
        return Vec::new();
    };
    let mut ids: Vec<u32> = Vec::new();
    for id in &step.region_ids {
        let Some(feature) = design.regions.iter().find(|r| r.id == *id).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        let known = design.models.iter().any(|m| m.id == feature.model);
        if feature.kind == FeatureKind::Outline && !feature.lost && known && !ids.contains(&feature.model) {
            ids.push(feature.model);
        }
    }
    ids
}

/// The ids of the placed models whose triangles a build of `project` needs:
/// those of the parts whose outline a pocket that clears down to the part
/// holds, suppressed or not, since whoever asks does not know beforehand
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
/// needs is at hand. None for a step that needs none, whose keys stay as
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
            let why = parts.refused.get(id).filter(|_| !here);
            format!("{id}:{}", if here { "here".to_string() } else { format!("not here {}", why.map_or("", |w| w.as_str())) })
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
        // Turned off the square, it is taken within its box.
        let parts = Parts::none().with(flat.id, Rc::new(placed(&triangles, &at_an_angle)));
        assert!(parts.of(&at_an_angle).is_some());
        assert!(parts.of(&flat).is_none());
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
