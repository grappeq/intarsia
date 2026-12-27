//! The bar goes on in the jaws: a shape that reaches past their tips is not cut off
//! there, as one past a free end is, and what stands at the tips refuses its step.

use super::second_chuck::in_second;
use super::slant_tied::hole;
use super::*;
use crate::axis::{BarShape, FarEnd, HeldOn, WholeStock};
use crate::build::{build, Part};
use crate::project::{FromModel, PlacedModel, Task};
use crate::turn::tests::flat::{bar_with, flat_part, flat_placed, BAR, HOLE};
use crate::turn::tests::{pocket, step};
use crate::turn::Face;

/// How long the bar of these tests is between what holds it.
const LONG: f64 = BAR[0];

/// Two parts alike in the bar, the middles of their holes at `middles` along it, and
/// the ids of those.
fn lying(middles: [f64; 2]) -> (Project, Vec<u32>) {
    let part = flat_part(0.0);
    let placed = |middle: f64| PlacedModel { at: [middle - HOLE[0], 9.0], ..flat_placed(&part.0) };
    let of = |middle: f64| bar_with(&part, placed(middle), BAR, BarShape::Rectangular, &[Face::Top], &[], Vec::new());
    let [mut p, other] = middles.map(of);
    let ids = vec![hole(&p), hole(&other) + 100];
    let (design, other) = (p.design.as_mut().unwrap(), other.design.unwrap());
    design.models.extend(other.models.into_iter().map(|model| PlacedModel { id: 2, ..model }));
    design.regions.extend(other.regions.into_iter().map(|mut region| {
        region.id += 100;
        region.feature.as_mut().unwrap().model = 2;
        region
    }));
    (p, ids)
}

/// What a pocket and a drilling of both holes are refused for, and what they warn of.
fn both(p: &Project, ids: &[u32]) -> [Result<Vec<String>, Vec<String>>; 2] {
    let drill: Task = serde_json::from_value(serde_json::json!({ "type": "drill", "toolId": "t-endmill" })).unwrap();
    [pocket("it", ids[0], 1.0), step("it", ids.to_vec(), drill)].map(|mut it| {
        (it.region_ids, it.from_model) = (ids.to_vec(), Some(FromModel::default()));
        let p = Project { steps: vec![it], ..p.clone() };
        p.validate().unwrap();
        build(&p, "it", Part::Pocket).map(|built| built.warnings)
    })
}

fn refused_by(whose: &str, p: &Project, ids: &[u32], what: &str) {
    for got in both(p, ids) {
        let why = got.unwrap_err();
        assert!(why.len() == 1 && why[0].contains(&format!(" {whose}'s jaws: no move goes ")), "{what}: {why:?}");
    }
}

/// A hole that reaches past the tips, by more than half of it or less, or lies past
/// them whole, refuses the step. Cut off at the tips nothing of it was left that a mill
/// fits into, and the step was built without it.
#[test]
fn a_hole_past_the_tips_refuses_the_step_and_is_not_left_out_of_it() {
    for middle in [-1.5, -0.4, 1.6, -5.0] {
        let (p, ids) = lying([middle, 60.0]);
        refused_by("the chuck", &p, &ids, &middle.to_string());
        let (p, ids) = lying([40.0, LONG - middle]);
        refused_by("the second chuck", &in_second(p, 0.0), &ids, &middle.to_string());
    }
    let (p, ids) = lying([8.0, LONG - 8.0]);
    assert!(both(&p, &ids).iter().all(Result::is_ok) && both(&in_second(p, 0.0), &ids).iter().all(Result::is_ok));
}

/// Past the bar's free end is air, as past the edge of a board: what of a hole lies
/// there is left out, and said.
#[test]
fn a_hole_past_a_free_end_is_left_out_and_said() {
    let (p, ids) = lying([40.0, LONG + 1.5]);
    let [pocketed, drilled] = both(&p, &ids).map(Result::unwrap);
    assert!(pocketed.iter().any(|line| line.contains("past the edge of the stock")), "{pocketed:?}");
    assert!(drilled.iter().any(|line| line.contains(&format!("The centre of shape {} lies outside the stock", ids[1]))), "{drilled:?}");
}

/// How far it goes on is what the jaws take in; past what is held, and past a free end
/// or a tailstock, is air. A board ends at its edges.
#[test]
fn it_goes_on_as_far_as_the_jaws_take_it_in() {
    let mut p = lying([12.0, 60.0]).0;
    let ends = |p: &Project| {
        let region = WholeStock::of(p).unwrap().region().clone();
        let xs = region.outer.iter().map(|q| q[0]);
        [xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max)]
    };
    p.machine.axis.as_mut().unwrap().jaws = None;
    for (on, mm) in [(HeldOn::Tip, 13.4), (HeldOn::Inner, 10.1), (HeldOn::Outer, 4.9)] {
        for (far, past) in [(None, 0.0), (Some((SetUpOn::Tailstock, FarEnd::Tailstock)), 0.0), (Some((SetUpOn::Chuck, FarEnd::Chuck)), mm)] {
            let mut p = p.clone();
            let bar = p.base.held.bar_mut().unwrap();
            (bar.held_on, bar.far_end) = (on, far.map(|(on, _)| on));
            p.machine.axis.as_mut().unwrap().far_end = far.map(|(_, has)| has);
            assert_eq!(ends(&p), [-mm, LONG + past], "{on:?} {far:?}");
        }
    }
    let whole = WholeStock::of(&p).unwrap();
    assert_eq!((whole.on(&[-13.4000001, -0.1]), whole.on(&[LONG + 0.1, 3.0])), ([-13.4, 0.0], [LONG, 3.0]));
    assert!(whole.holds(&[-13.0, 0.0], 0.0) && !whole.holds(&[-13.5, 0.0], 0.0) && whole.holds(&[-13.5, 0.0], 0.2) && !whole.holds(&[LONG + 0.3, 1.0], 0.2));
    // A shape past the tips is left as it is drawn, and one past a free end is not.
    let long = |from: f64, to: f64| crate::geom::Region::new(vec![[from, 2.0], [to, 3.0], [to, 9.0]]);
    assert!((whole.keeps(&long(-5.0, 9.0))[0].area() - 42.0).abs() < 1e-6 && (whole.keeps(&long(5.0, 19.0))[0].area() - 42.0).abs() < 1e-6);
    assert!(whole.keeps(&long(LONG - 7.0, LONG + 7.0))[0].area() < 21.0);
    p.base.held = Held::Bed;
    assert_eq!(ends(&p), [0.0, LONG]);
    p.design = None;
    assert_eq!(WholeStock::of(&p), None);
}
