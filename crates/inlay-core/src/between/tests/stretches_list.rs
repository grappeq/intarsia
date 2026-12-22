//! The stretches of a column through a whole list: the block with the hole
//! in its front face, the hole milled from the front edge, the plate laid
//! down again and pocketed from above over the hole.

use super::*;
use crate::between::stands::{EndAt, Stretch};
use crate::parts::Parts;
use crate::project::FromModel;
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline_given, Workpiece};
use crate::turn::shapes::face_of;
use crate::turn::tests::edges::{block, placed as placed_block, with_block, HOLE, SIZE};
use crate::turn::{Face, Turn};
use crate::between::stands::Stands;

fn by(id: &str, about: Axis, angle: u16) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::by(about, angle)))
}

/// The hole's axis on the front edge's page: 11.2 from the block's left at
/// 12.3, and 6.1 above its bottom, lifted 1.5.
const ACROSS: f64 = 12.3 + 11.2;
const UP: f64 = 1.5 + 6.1;

/// The list, the pocket from above `deep`, taken through with the block at
/// hand: its files, and the stock after each step.
fn list(deep: f64) -> (Vec<String>, Vec<Rc<Workpiece>>) {
    let on_edge = crate::parts::sized(&block(), &PlacedModel { at: [12.3, 0.0], ..placed_block(0.0) });
    let mut p = with_block(&on_edge, &[Face::Front], Vec::new());
    let design = p.design.as_mut().unwrap();
    design.regions[0].outer = rect(ACROSS - 6.0, 1.0, ACROSS + 6.0, 14.0);
    let hole = design.regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.hole.is_some() && face_of(&f.key) == Face::Front)).unwrap().id;
    let mut mill = pocket("mill", vec![hole], 1.0);
    mill.from_model = Some(FromModel::default());
    p.steps = vec![by("up", Axis::X, 270), mill, by("down", Axis::X, 90), pocket("above", vec![0], deep)];
    p.validate().unwrap();
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), &on_edge)));
    let mut cache = Cache::default();
    let t = timeline_given(&p, &mut cache, None, &parts).unwrap();
    assert!(t.steps.iter().all(|s| s.errors.is_empty() && s.problems.is_empty()), "{:?}", t.steps.iter().map(|s| (&s.errors, &s.problems)).collect::<Vec<_>>());
    let files = t.files.iter().filter_map(|f| f.built.as_ref()).map(|b| b.gcode.clone()).collect();
    (files, (0..4).map(|k| stock_after(&cache, &p, k).unwrap()).collect())
}

/// The stretches of the column at `x`, `y` of the plate laid down.
fn over(stock: &Workpiece, x: f64, y: f64) -> Vec<Stretch> {
    let map = &stock.map;
    let c = map.row_of(y).floor() as usize * map.nx + map.column_of(x).floor() as usize;
    Stands::of(stock).unwrap().stretches(c).collect()
}

/// The hole runs from 5.92 to 10.92 below the face first up, 7.3 in. Laid
/// down, the column over its axis holds what is above it and what is below;
/// a pocket 5.5 deep leaves 0.42 over it, to a cell; one 7 deep breaks in,
/// and leaves what is below. The hole's wall is where the edge's view has it,
/// in cells cut where their middles are: half a cell either way, beside the
/// cell a cube rounds to. Past the hole's floor the column is whole. The
/// list taken through twice gives the same files and the same stocks.
#[test]
fn a_hole_milled_from_the_front_edge_is_read_from_above() {
    let cell = 0.05;
    let (from, to) = (SIZE[2] - UP - HOLE[2], SIZE[2] - UP + HOLE[2]);
    for deep in [5.5, 7.0] {
        let (files, stocks) = list(deep);
        let again = list(deep);
        assert!(!files.is_empty() && files == again.0 && stocks == again.1);
        let laid = &stocks[2];
        assert_eq!(laid.map.cell, cell);
        let [upper, lower] = over(laid, ACROSS, 4.0)[..] else { panic!("{:?}", over(laid, ACROSS, 4.0)) };
        assert_eq!((upper.top, upper.over, upper.beneath), (0.0, EndAt::Exact, EndAt::Cell(Face::Front)));
        assert_eq!((lower.over, lower.beneath), (EndAt::Cell(Face::Front), EndAt::Exact));
        let (a, b) = (-f64::from(upper.bottom), -f64::from(lower.top));
        assert!(a > from - cell / 2.0 - 0.01 && a < from + cell + 0.01, "{a} against {from}");
        assert!(b < to + cell / 2.0 + 0.01 && b > to - cell - 0.01, "{b} against {to}");
        assert_eq!(over(laid, ACROSS, 9.0).len(), 1);
        let cut = over(&stocks[3], ACROSS, 4.0);
        if deep < from {
            assert_eq!(cut, [Stretch { top: -deep as f32, ..upper }, lower]);
            assert!((cut[0].thick() - 0.42).abs() < 0.07, "{cut:?}");
        } else {
            assert_eq!(cut, [lower]);
        }
    }
}
