//! A part checked on a round bar: nothing is cut into one that lies inside
//! the bar's circle until a tool has been there, by the fresh bar, from any
//! direction, nor by a cut that stays clear of it.

use super::*;
use crate::axis::tests::round::{rect, round_bar};
use crate::project::Up;
use crate::timeline::tests::maps_of;
use crate::views::tests::round::to;

/// A bar `across`, a plate `size` lying in its middle, turned `turn` degrees
/// on its page, its middle `lifted` above the axis, and beside it pockets to
/// cut: 0 off the end of the plate, 1 there too.
fn with_part(across: f64, size: [f64; 3], turn: f64, lifted: f64, steps: Vec<Step>) -> (Project, Maps) {
    let r = across / 2.0;
    let mut p = round_bar(across, vec![rect([4.0, r - 4.0, 12.0, r + 5.0]), rect([50.0, r - 6.0, 57.0, r + 2.0])], steps);
    let design = p.design.as_mut().unwrap();
    design.layers = [None, Some(1)].map(|model| Layer { id: model.unwrap_or(0), name: "layer".into(), hidden: false, locked: model.is_some(), color: None, model }).into();
    let (sin, cos) = turn.to_radians().sin_cos();
    let seen = [size[0] * cos.abs() + size[1] * sin.abs(), size[0] * sin.abs() + size[1] * cos.abs(), size[2]];
    design.models = vec![PlacedModel { lift: r - size[2] / 2.0 + lifted, turn, up: Up::PlusZ, ..placed(1, [30.0 - seen[0] / 2.0, r - seen[1] / 2.0], seen) }];
    p.validate().unwrap();
    let maps = maps_of(&p, &[(1, plate(size[0], size[1], size[2]))]);
    (p, maps)
}

/// The bars, the parts and how they lie: each wholly inside its circle, one
/// up to a hair of it at its corners.
const PARTS: [(f64, [f64; 3], f64, f64); 5] = [
    (40.0, [24.0, 10.0, 12.0], 0.0, 0.0),
    (38.13, [24.0, 10.0, 12.0], 30.0, 0.0),
    (40.0, [24.0, 28.0, 28.0], 0.0, 0.0),
    (24.24, [20.0, 8.0, 6.0], 17.0, 4.0),
    (24.24, [20.0, 16.0, 18.0], 0.0, 0.0),
];

fn nothing_cut_into(t: &Timeline, why: &str) {
    for went in &t.steps {
        assert!(went.against.is_empty() || went.against.iter().all(|a| serde_json::to_value(a).unwrap()["took"].is_null()), "{why}: {:?}", went.against);
        assert!(went.warnings.iter().all(|w| !w.contains("cuts") || !w.contains("into")), "{why}: {:?}", went.warnings);
    }
    for (k, shot) in t.snapshots.iter().enumerate() {
        // With an edge up the picture has nothing of the part.
        assert!(k > 0 || !shot.against.is_empty(), "{why}: checked");
        assert!(shot.against.iter().all(|v| v.is_nan() || *v > 0.0), "{why}: the picture after {k}");
        if let Some(below) = &shot.below {
            assert!(below.against.iter().all(|v| v.is_nan() || *v > 0.0), "{why}: the picture of the face underneath after {k}");
        }
    }
}

/// Neither the fresh bar nor what is left of it over the part says a cut into
/// it: what is left is what stands of the arch above the part, no more.
#[test]
fn a_fresh_round_bar_has_nothing_cut_into_a_part_inside_it() {
    for (across, size, turn, lifted) in PARTS {
        let why = format!("{across} {size:?} {turn}");
        for steps in [vec![], vec![to("t", 180.0)], vec![to("t", 90.0)], vec![to("t", 270.0), to("u", 0.0)]] {
            let turns = steps.len();
            let (p, maps) = with_part(across, size, turn, lifted, steps);
            let t = run(&p, &maps);
            nothing_cut_into(&t, &format!("{why}, {turns} turns"));
            let text = serde_json::to_string(&t.models[0]).unwrap();
            assert_eq!(t.models[0].end.cut_into, None, "{why}: {text}");
            assert!(t.models[0].turned.sides.iter().all(|side| side.end.is_none_or(|end| end.cut_into.is_none())), "{why}: {text}");
            assert_eq!(t.models[0].turned.left_between, None, "{why}");
            // Over the part's middle the bar reaches its crown.
            let left = t.models[0].end.left.unwrap();
            assert!((left.most - (across / 2.0 - size[2] / 2.0 - lifted)).abs() < 1e-3, "{why}: {left:?}");
        }
    }
}

/// The same after pockets that stay clear of the part, from 0 and from 180.
#[test]
fn a_pocket_clear_of_a_part_in_a_round_bar_cuts_nothing_into_it() {
    for (across, size, turn, lifted) in PARTS {
        let deep = across / 2.0 - 1.0;
        let (p, maps) = with_part(across, size, turn, lifted, vec![pocket("a", vec![0], deep), to("t", 180.0), pocket("b", vec![1], deep), to("u", 90.0)]);
        // Both off the ends of the part, which is 18 to 42 at most.
        let t = run(&p, &maps);
        nothing_cut_into(&t, &format!("{across} {size:?} {turn}"));
        assert_eq!(t.models[0].end.cut_into, None);
        assert!(t.models[0].turned.sides.iter().all(|side| side.end.is_none_or(|end| end.cut_into.is_none())));
    }
}
