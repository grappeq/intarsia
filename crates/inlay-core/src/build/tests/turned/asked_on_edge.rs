//! What a step asks of a part beyond what the part has, from an edge, and a
//! real cut into the part from an edge: held against the part's map for
//! that lie (`between::edge_maps`), its floors asked kept as the edge's page
//! lays the material (`asked::Asked::add_seen`).
//!
//! The known answer is the same list with no turn, as in [`super::asked`]:
//! the round plate of that file placed so that, once the material is stood
//! on its front edge, it lies as it lies in the list with no turn, each step
//! on its shapes seen from the front edge. The material with no turn is 70
//! by 50, 12 thick; turned, 70 by 12, 50 thick, so that stood on its front
//! edge it is 70 by 50, 12 thick. Stood so, the front edge's page is the
//! frame of the material as it lies; spun a quarter round on the bed after,
//! it is not, and a place said on the page is held as far from the plate's
//! middle on that page as with no turn.

use std::rc::Rc;

use super::asked::{bevel, chamfered, cleared, cut, cut_into_said, notes, plain, plate, sized, went, T};
use super::Size;
use crate::against::{Grid, Maps, ModelMap};
use crate::features::Found;
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, Layer, PlacedModel, Project, Side, Step, Task, Up};
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::features_of_face;
use crate::turn::{Axis, Face, Lie, Turn};

/// A project of material `size` with `part` placed as `placing` says, its
/// shapes seen from `face`, ids from 100, the steps `turns` first and then
/// those `steps` makes of the shapes; the part at hand, its own map and, for
/// a list that stands the material on an edge, its maps for that edge.
fn listed(size: [f64; 3], part: &(Vec<Triangle>, Vec<PartFace>), placing: &PlacedModel, face: Face, turns: Vec<Step>, steps: &dyn Fn(&[Found]) -> Vec<Step>) -> (Project, Maps, Parts) {
    let mut p = super::super::tied_drill_chamfer::with_holes_and_edges(Vec::new());
    p.base.thickness = size[2];
    p.machine.travel = [size[0] + 10.0, size[1].max(size[2]) + 10.0];
    let found = features_of_face(&part.0, Some(&part.1), placing, size, face).unwrap().shapes;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (size[0], size[1]);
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
    let mut list = turns;
    list.extend(steps(&found));
    p.steps = list;
    p.validate().unwrap();
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&part.0, placing, Grid::of(&p).unwrap(), size[2]).unwrap()).unwrap();
    crate::between::edge_maps::give(&mut maps, &p, &part.0, placing);
    let parts = Parts::none().with(placing.id, Rc::new(crate::parts::placed(&part.0, placing)));
    (p, maps, parts)
}

/// The front edge up, and spun a quarter round on the bed after: then the
/// floors asked are brought from the lie to the edge's page and back.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stood {
    Up,
    Spun,
}

impl Stood {
    fn turns(self) -> Vec<(&'static str, Turn)> {
        match self {
            Stood::Up => vec![("up", Turn::by(Axis::X, 270))],
            Stood::Spun => vec![("up", Turn::by(Axis::X, 270)), ("spin", Turn::by(Axis::Z, 90))],
        }
    }

    fn lie(self) -> Lie {
        self.turns().into_iter().fold(Lie::FIRST, |lie, (_, turn)| lie.turned(turn))
    }
}

/// The plate's middle as the material lies stood, and the plate placed in
/// the list with no turn.
const MIDDLE: [f64; 2] = [33.0, 24.0];

/// The lists with no turn and stood on the front edge as `stood` says, each
/// taken through; and the plate's middle on the front edge's page.
fn both(size: Size, stood: Stood, part: &(Vec<Triangle>, Vec<PartFace>), steps: &dyn Fn(&[Found]) -> Vec<Step>) -> (Timeline, Timeline, [f64; 2]) {
    let [w, h] = sized(size);
    let flat_size = [w, h, T];
    let lie = stood.lie();
    assert_eq!(lie.up(), Face::Front);
    let turned_size = lie.inverse().size(flat_size);
    let placing = PlacedModel { id: 1, fingerprint: "6".repeat(64), name: "plate.step".into(), body: None, up: Up::PlusZ, tilt: None, scale: 1.0, turn: 0.0, at: [18.0, 9.0], lift: 1.5, size: [1.0; 3] };
    let seen = crate::parts::sized(&part.0, &placing);
    let under = placed_as_lying(&seen, lie.inverse(), flat_size).unwrap();
    let template = crate::build::tests::project().steps[0].clone();
    let turns = stood.turns().into_iter().map(|(id, turn)| Step { id: id.into(), name: id.into(), region_ids: Vec::new(), from_model: None, task: Task::Turn(turn), ..template.clone() }).collect();
    let take = |size: [f64; 3], placing: &PlacedModel, face: Face, turns: Vec<Step>| {
        let (p, maps, parts) = listed(size, part, placing, face, turns, steps);
        timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"))
    };
    let middle = crate::between::edge_maps::page_point(lie, turned_size, MIDDLE);
    (take(flat_size, &seen, Face::Top, Vec::new()), take(turned_size, &under, Face::Front, turns), middle)
}

/// Steps `ids` of the list stood on the front edge are checked as in the
/// list with no turn: the same cut into the part or none, to 0.02 mm deep
/// and a tenth of its area, as far from the plate's middle on the edge's
/// page as with no turn from its middle; no cut said where none is; the
/// same notes. What the list with no turn said of each is given back.
fn the_same_check(size: Size, stood: Stood, bevelled: bool, hole: f64, steps: &dyn Fn(&[Found]) -> Vec<Step>, ids: &[&str]) -> Vec<Option<(f64, f64)>> {
    let part = plate(bevelled, hole);
    let (flat, stood_t, middle) = both(size, stood, &part, steps);
    let case = format!("{size:?} {stood:?}");
    let cell = 2.0 * stood_t.cell;
    let stood = stood_t;
    ids.iter()
        .map(|id| {
            let (a, b) = (went(&flat, id), went(&stood, id));
            for w in [a, b] {
                assert!(w.errors.is_empty(), "{case} {id}: {:?}", w.errors);
            }
            assert_eq!(notes(b), notes(a), "{case} {id}");
            assert_eq!(b.against.len(), 1, "{case} {id}: checked from the edge");
            match (cut(a), cut(b)) {
                (None, None) => assert!(cut_into_said(b).is_empty(), "{case} {id}: {:?}", b.warnings),
                (Some((da, aa)), Some((db, ab))) => {
                    assert!((da - db).abs() <= 0.02 && (aa - ab).abs() <= 0.1 * aa.max(0.1), "{case} {id}: {:?} against {:?}", (db, ab), (da, aa));
                    assert_eq!(cut_into_said(a).len(), cut_into_said(b).len(), "{case} {id}");
                    // A cut round the rim is as deep all round: its place is
                    // held as as far from the plate's middle.
                    let off = |at: [f64; 2], from: [f64; 2]| (at[0] - from[0]).hypot(at[1] - from[1]);
                    let (pa, pb) = (a.against[0].cut_into.unwrap().at, b.against[0].cut_into.unwrap().at);
                    assert!((off(pa, MIDDLE) - off(pb, middle)).abs() <= cell + 0.5, "{case} {id}: at {pb:?} on the edge's page, {pa:?} with no turn");
                }
                (x, y) => panic!("{case} {id}: with no turn {x:?}, stood {y:?}: {:?}", b.warnings),
            }
            cut(a)
        })
        .collect()
}

/// The material cleared round the plate down to it, then its plain rim
/// bevelled 1 wide, outside, and the hole's plain rim 1 wide, inside, from
/// the front edge: asked for, no cut into the part, as with no turn.
fn plain_rims(size: Size, stood: Stood) {
    let steps = |found: &[Found]| vec![cleared(found), chamfered("rim", plain(found, Side::Outside), 1.0), chamfered("bore", plain(found, Side::Inside), 1.0)];
    let said = the_same_check(size, stood, false, 8.0, &steps, &["clear", "rim", "bore"]);
    assert_eq!(said, vec![None, None, None], "{size:?} {stood:?}");
}

/// A bevel typed 1.5 wide where the part has it 1 wide, after the material
/// is cleared, from the front edge: asked for, no cut into the part. If this
/// fails, the floors asked from an edge are dropped, and a bevel typed wider
/// there is said as a cut into the part.
fn wider_bevel(size: Size, stood: Stood) {
    let steps = |found: &[Found]| vec![cleared(found), chamfered("bevel", bevel(found), 1.5)];
    let said = the_same_check(size, stood, true, 3.3, &steps, &["clear", "bevel"]);
    assert_eq!(said, vec![None, None], "{size:?} {stood:?}");
}

/// A real cut into the part from the front edge is found: a chamfer drawn on
/// the plain rim after the one tied to the part, 1.5 wide where 1 was
/// asked, from the part's top, cuts below the bevel asked, as with no turn.
fn past_what_is_asked(size: Size, stood: Stood) {
    let steps = |found: &[Found]| {
        let rim = plain(found, Side::Outside);
        let mut drawn = chamfered("wider", rim, 1.5);
        drawn.from_model = None;
        if let Task::Chamfer { width, side, start_depth, .. } = &mut drawn.task {
            (*width, *side, *start_depth) = (1.5, Side::Outside, 0.5);
        }
        vec![cleared(found), chamfered("rim", rim, 1.0), drawn]
    };
    let said = the_same_check(size, stood, false, 8.0, &steps, &["clear", "rim", "wider"]);
    assert_eq!(&said[..2], &[None, None], "{size:?} {stood:?}");
    let wider = said[2].expect("the wider chamfer cuts into the part");
    assert!(wider.0 > 0.3 && wider.0 < 0.65, "{wider:?}");
}


macro_rules! each_case {
    ($($case:ident),* $(,)?) => {$(
        mod $case {
            use super::super::Size;
            use super::Stood;

            #[test]
            fn whole_up() {
                super::$case(Size::Whole, Stood::Up);
            }

            #[test]
            fn off_up() {
                super::$case(Size::Off, Stood::Up);
            }

            #[test]
            fn off_spun() {
                super::$case(Size::Off, Stood::Spun);
            }
        }
    )*};
}

each_case!(plain_rims, wider_bevel, past_what_is_asked);
