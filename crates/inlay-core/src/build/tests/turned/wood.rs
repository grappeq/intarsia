//! The wood before a step tied to the model that stands after a turn
//! ([`wood_before`]): read from the stock as the material lies there.
//!
//! The round plate of [`super::kinds`] placed so that, the material turned,
//! it lies as it lies in a list with no turn, at [`AT`], well off the
//! material's middle, so that a mirrored or shifted reading would show. The
//! steps tied to it hold its shapes seen from the face then up. The known
//! answer is the list with no turn: the same cuts at the same places of the
//! material as it lies give the same wood.

use std::rc::Rc;

use super::kinds::{bevelled_plate, T};
use super::scenes::{scene, Scene};
use super::{Over, Size, EVERY};
use crate::between::edge_maps::page_point;
use crate::build::tests::tied_drill_chamfer::{tied_drilling, with_holes_and_edges};
use crate::build::tests::tied_pocket_contour::{tied_contour, tied_pocket};
use crate::geom::fixtures::rect;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, Layer, PassDirection, Pattern, PlacedModel, Project, Step, Task, Up};
use crate::timeline::{timeline_given, wood_before, Cache, WoodBefore};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::features_of_face;
use crate::turn::{Axis, Face, Lie, Turn};

/// Where the plate's box's corner lies, seen from above as the material lies.
const AT: [f64; 2] = [8.0, 5.0];

/// The plate's middle there, which is its hole's.
const MIDDLE: [f64; 2] = [23.0, 20.0];

/// The material seen from above as it lies.
fn plan(size: Size) -> [f64; 2] {
    if size == Size::Whole { [70.0, 50.0] } else { [70.02, 50.03] }
}

/// A list: the turns, and what is cut before them and after.
struct Listed {
    p: Project,
    parts: Parts,
    lie: Lie,
    /// The material's size as it first lay.
    first: [f64; 3],
}

impl Listed {
    /// A place of the material as it lies, on the page the part's shapes of
    /// the face up are kept on: the drawing's, or an edge's.
    fn page(&self, at: [f64; 2]) -> [f64; 2] {
        if matches!(self.lie.up(), Face::Top | Face::Bottom) {
            let [w, h, _] = self.lie.size(self.first);
            self.lie.inverse().plan_point(at, w, h)
        } else {
            page_point(self.lie, self.first, at)
        }
    }

    /// The wood before `step` along `line`, given as the material lies; a
    /// level's key without the face its shapes are seen from, which says
    /// only whose shapes they are.
    fn wood(&self, step: &str, line: Option<[[f64; 2]; 2]>) -> WoodBefore {
        let line = line.map(|ends| ends.map(|at| self.page(at)));
        let mut wood = wood_before(&self.p, step, line, &mut Cache::default(), &self.parts).unwrap_or_else(|| panic!("no wood before {step}"));
        for levels in wood.levels.values_mut() {
            *levels = std::mem::take(levels).into_iter().map(|(key, wood)| (without_face(&key), wood)).collect();
        }
        wood
    }

    /// The hole's shape.
    fn hole(&self) -> u32 {
        let regions = &self.p.design.as_ref().unwrap().regions;
        regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.hole.is_some())).expect("the hole").id
    }
}

fn without_face(key: &str) -> String {
    match key.split_once(':') {
        Some((_, rest)) => rest.to_string(),
        None => key.to_string(),
    }
}

/// A drawn pocket of a square 5 across round [`MIDDLE`], `depth` deep.
struct Drawn {
    id: &'static str,
    depth: f64,
}

/// What a list cuts: drawn pockets before the turns, drawn pockets after
/// them, and the tied steps after those, by id.
#[derive(Default)]
struct Cuts {
    before: Vec<Drawn>,
    after: Vec<Drawn>,
    tied: &'static [&'static str],
}

fn listed(size: Size, turns: &[Turn], cuts: &Cuts) -> Listed {
    let [w, h] = plan(size);
    let lie = turns.iter().fold(Lie::FIRST, |lie, &turn| lie.turned(turn));
    let lying = [w, h, T];
    let first = lie.inverse().size(lying);
    let seen = PlacedModel { id: 1, fingerprint: "5".repeat(64), name: "plate.step".into(), body: None, up: Up::PlusZ, tilt: None, scale: 1.0, turn: 0.0, at: AT, lift: 0.0, size: [1.0; 3] };
    let (part, faces) = bevelled_plate();
    let seen = crate::parts::sized(&part, &seen);
    let placing = placed_as_lying(&seen, lie.inverse(), lying).unwrap();

    let mut p = with_holes_and_edges(Vec::new());
    p.base.thickness = first[2];
    p.machine.travel = [first[0].max(w) + 10.0, first[1].max(h) + 10.0];
    let drill = p.tools.iter().find(|t| t.id == "t-drill").unwrap().clone();
    p.tools.push(crate::tools::Tool { id: "t-drill33".into(), diameter: 3.3, name: "Ø3.3 Drill".into(), ..drill });
    let found = features_of_face(&part, Some(&faces), &placing, first, lie.up()).unwrap().shapes;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (first[0], first[1]);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "plate".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placing.clone()];
    design.regions = found
        .iter()
        .enumerate()
        .map(|(i, f)| DesignRegion { id: 100 + i as u32, color: None, layer: 1, outer: f.region.outer.clone(), holes: f.region.holes.clone(), open: false, feature: Some(f.feature.clone()) })
        .collect();
    let id_of = |what: &dyn Fn(&crate::project::Feature) -> bool| 100 + found.iter().position(|f| what(&f.feature)).expect("the shape") as u32;
    let hole = id_of(&|f| f.hole.is_some());
    let outline = id_of(&|f| f.kind == FeatureKind::Outline);

    let template = crate::build::tests::project().steps[0].clone();
    let step = |id: &str, regions: Vec<u32>, task: Task| Step { id: id.into(), name: id.into(), region_ids: regions, from_model: None, task, ..template.clone() };
    let mut steps = Vec::new();
    let mut drawn = |steps: &mut Vec<Step>, cut: &Drawn, at_first: &dyn Fn([f64; 2]) -> [f64; 2], id: u32| {
        let [a, b] = [[MIDDLE[0] - 2.5, MIDDLE[1] - 2.5], [MIDDLE[0] + 2.5, MIDDLE[1] + 2.5]].map(at_first);
        let outer = rect(a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1]));
        design.regions.push(DesignRegion { open: false, id, color: None, layer: 0, outer, holes: vec![], feature: None });
        let pocket = Task::Pocket {
            depth: cut.depth,
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        };
        steps.push(step(cut.id, vec![id], pocket));
    };
    // A drawn shape is kept as the material first lay: before the turns that
    // is the frame it is cut in, after them it is brought back to it.
    for (k, cut) in cuts.before.iter().enumerate() {
        // Where the place lies in the first lie, seen from above.
        drawn(&mut steps, cut, &|at| lie.inverse().plan_point(at, w, h), 10 + k as u32);
    }
    for (k, &turn) in turns.iter().enumerate() {
        steps.push(step(["t", "u"][k], Vec::new(), Task::Turn(turn)));
    }
    for (k, cut) in cuts.after.iter().enumerate() {
        drawn(&mut steps, cut, &|at| lie.inverse().plan_point(at, w, h), 20 + k as u32);
    }
    for &id in cuts.tied {
        let mut made = match id.split('-').next().unwrap() {
            "drill" => tied_drilling(id, vec![hole], "t-drill33"),
            "ring" => tied_contour(id, vec![outline], false),
            _ => tied_pocket(id, vec![outline], &["t-endmill"]),
        };
        made.name = id.into();
        steps.push(made);
    }
    p.steps = steps;
    p.validate().unwrap();
    let parts = Parts::none().with(placing.id, Rc::new(crate::parts::placed(&part, &placing)));
    Listed { p, parts, lie, first }
}

/// Across the material as it lies, through [`MIDDLE`].
fn across(size: Size) -> [[f64; 2]; 2] {
    [[0.0, MIDDLE[1]], [plan(size)[0], MIDDLE[1]]]
}

/// How deep the wood stands at `x` mm along a line.
fn at(wood: &WoodBefore, x: f64) -> f64 {
    let line = wood.line.as_ref().expect("a line");
    line.wood[(x / line.length * (line.wood.len() - 1) as f64).round() as usize]
}

/// Over the hole, after `turns`: the material side 1 left as it stands
/// there, and what this side cut, named; the same wood as with no turn.
fn as_the_material_stands(turns: &[Turn]) {
    let lie = turns.iter().fold(Lie::FIRST, |lie, &turn| lie.turned(turn));
    let under = lie.up() == Face::Bottom;
    for size in [Size::Whole, Size::Off] {
        let asked = |before: Vec<Drawn>, after: Vec<Drawn>| {
            let list = listed(size, turns, &Cuts { before, after, tied: &["drill"] });
            let wood = list.wood("drill", Some(across(size)));
            (wood.shapes[&list.hole()].over, wood)
        };
        let case = format!("{size:?} {turns:?}");

        // Nothing cut before: fresh material.
        let (over, wood) = asked(vec![], vec![]);
        assert_eq!((over, wood.after.len()), (0.0, 0), "{case}");
        // All but the last place: on a material of no whole number of
        // cells the sheet may stop a hair short of the far edge.
        let line = &wood.line.as_ref().unwrap().wood;
        let line = &line[..line.len() - 1];
        let not: Vec<(usize, f64)> = line.iter().copied().enumerate().filter(|(_, w)| *w != 0.0).collect();
        assert!(not.is_empty(), "{case}: {not:?} of {}", line.len());

        // Side 1 cut right through there: no material, and side 1's steps are
        // not of this side.
        let (over, wood) = asked(vec![Drawn { id: "through", depth: T }], vec![]);
        assert_eq!((over, wood.after.len()), (T, 0), "{case}");
        assert_eq!((at(&wood, MIDDLE[0]), at(&wood, 4.0), at(&wood, 50.0)), (T, 0.0, 0.0), "{case}: {:?}", wood.line);

        // Side 1 cut 3 deep: seen from underneath the material is whole, from
        // the top, spun as it may be, lowered.
        let (over, wood) = asked(vec![Drawn { id: "shallow", depth: 3.0 }], vec![]);
        let stands = if under { 0.0 } else { 3.0 };
        assert_eq!((over, at(&wood, MIDDLE[0]), wood.after.len()), (stands, stands, 0), "{case}");

        // A cut of this side: lowered, and named.
        let (over, wood) = asked(vec![], vec![Drawn { id: "here", depth: 4.0 }]);
        assert_eq!((over, &wood.after[..]), (4.0, &["here".to_string()][..]), "{case}");
        assert_eq!((at(&wood, MIDDLE[0]), at(&wood, 4.0), at(&wood, 50.0)), (4.0, 0.0, 0.0), "{case}");
    }
    // As the same cut of a list with no turn, to every shape and level.
    let cuts = || Cuts { before: vec![], after: vec![Drawn { id: "here", depth: 4.0 }], tied: &["levels", "ring", "drill"] };
    let (turned, flat) = (listed(Size::Whole, turns, &cuts()), listed(Size::Whole, &[], &cuts()));
    for step in ["levels", "ring", "drill"] {
        let line = Some(across(Size::Whole));
        let (a, b) = (flat.wood(step, line), turned.wood(step, line));
        assert!(!a.shapes.is_empty(), "{turns:?} {step}");
        assert_eq!(b, a, "{turns:?} {step}");
    }
}

#[test]
fn after_a_turn_over_about_y_the_wood_is_as_the_material_stands() {
    as_the_material_stands(&[Turn::over(Axis::Y)]);
}

#[test]
fn after_a_turn_over_about_x_the_wood_is_as_the_material_stands() {
    as_the_material_stands(&[Turn::over(Axis::X)]);
}

#[test]
fn after_two_turns_over_the_wood_is_as_the_material_stands() {
    as_the_material_stands(&[Turn::over(Axis::X), Turn::over(Axis::Y)]);
}

#[test]
fn after_a_spin_on_the_bed_the_wood_is_as_the_material_stands() {
    as_the_material_stands(&[Turn::by(Axis::Z, 90)]);
}

/// Stood on the front edge, and spun on the bed after: the wood is read
/// against the thickness as the material lies, 12, not the one it first had,
/// and along a line of the edge's page, as with no turn.
#[test]
fn with_an_edge_up_the_wood_is_read_against_the_thickness_as_it_lies() {
    let stood = [Turn::by(Axis::X, 270)];
    let spun = [Turn::by(Axis::X, 270), Turn::by(Axis::Z, 90)];
    let cuts = || Cuts { before: vec![], after: vec![], tied: &["ring-first", "ring", "levels", "drill"] };
    let flat = listed(Size::Whole, &[], &cuts());
    for turns in [&stood[..], &spun[..]] {
        let turned = listed(Size::Whole, turns, &cuts());
        // What was 50 or 70 thick is 12 thick as it lies.
        assert_eq!(turned.lie.up(), Face::Front, "{turns:?}");
        assert!(turned.p.base.thickness >= 50.0, "{turns:?}: {}", turned.p.base.thickness);
        for step in ["ring-first", "ring", "levels", "drill"] {
            let line = Some(across(Size::Whole));
            let (a, b) = (flat.wood(step, line), turned.wood(step, line));
            assert_eq!(b, a, "{turns:?} {step}");
        }
        // The second contour round the outline stands where the first cut,
        // and the first is named; the turn never is.
        assert_eq!(turned.wood("ring", None).after, ["ring-first"], "{turns:?}");
        // Past the material's edge there is none: its thickness as it lies.
        let past = turned.wood("drill", Some([[-10.0, MIDDLE[1]], [80.0, MIDDLE[1]]]));
        let line = past.line.unwrap();
        assert_eq!((line.wood[0], *line.wood.last().unwrap()), (T, T), "{turns:?}");
    }
}

/// The wood asked of a step after a turn leaves the list as from a fresh
/// start, and only the steps from it on have cut anew.
#[test]
fn asking_after_a_turn_leaves_the_list_as_from_a_fresh_start() {
    let cuts = Cuts { before: vec![Drawn { id: "shallow", depth: 3.0 }], after: vec![Drawn { id: "here", depth: 4.0 }], tied: &["drill", "levels"] };
    let list = listed(Size::Off, &[Turn::over(Axis::Y)], &cuts);
    let through = |cache: &mut Cache| timeline_given(&list.p, cache, None, &list.parts).unwrap();
    let mut alone = Cache::default();
    let fresh = through(&mut alone);
    assert!(fresh.steps.iter().all(|s| s.errors.is_empty()), "{:?}", fresh.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
    let mut cache = Cache::default();
    let wood = |cache: &mut Cache| wood_before(&list.p, "drill", None, cache, &list.parts).unwrap();
    let told = wood(&mut cache);
    assert!(cache.cuts > 0);
    assert_eq!(through(&mut cache), fresh);
    assert_eq!(cache.cuts, alone.cuts);
    assert_eq!(wood(&mut alone), told);
    assert_eq!(alone.cuts, cache.cuts);
}

/// Before the turn a step is answered as with no turn below it. After it,
/// one that holds shapes of the face that is not up waits and has no wood;
/// with that face up again it has.
#[test]
fn a_step_before_the_turn_answers_as_it_did_and_a_refused_one_has_no_wood() {
    for (size, over) in EVERY.into_iter().chain([(Size::Whole, Over::XThenY)]) {
        let Scene { p, parts, .. } = scene("down_to_part", size, over);
        let first = p.steps[0].id.clone();
        let line = Some([[1.0, 30.0], [70.0, 30.0]]);
        let ask = |p: &Project, id: &str| wood_before(p, id, line, &mut Cache::default(), &parts);
        let mut alone = p.clone();
        alone.steps.truncate(alone.steps.iter().position(|s| matches!(s.task, Task::Turn(_))).unwrap());
        let before = ask(&p, &first).expect("before the turn");
        assert_eq!(Some(before), ask(&alone, &first), "{size:?} {over:?}");
        let again = ask(&p, "p-again");
        assert_eq!(again.is_some(), over == Over::XThenY, "{size:?} {over:?}: {again:?}");
    }
}
