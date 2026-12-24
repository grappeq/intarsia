//! What the levels a step picked of an outline are once its part is another
//! size: each the level it was, or none, and never another.

use super::*;
use crate::geom::fixtures::rect;
use crate::geom::Point;
use crate::project::FlatArea;

/// Half a round of radius `r` about (x, y), above it, at `scale` read as the
/// page reads a part of that size: no chord farther off than 0.01 mm of the
/// scaled part, nor turned by more than 0.1. From its right end to its left.
fn half_round([x, y]: Point, r: f64, scale: f64) -> Vec<Point> {
    let turn = (2.0 * (1.0 - 0.01 / (r * scale)).acos()).min(0.1);
    let n = (std::f64::consts::PI / turn).ceil() as usize;
    (0..=n)
        .map(|k| match k {
            0 => [x + r, y],
            k if k == n => [x - r, y],
            k => {
                let a = std::f64::consts::PI * k as f64 / n as f64;
                [x + r * a.cos(), y + r * a.sin()]
            }
        })
        .collect()
}

/// A plate 60 by 40, 3 high, a slot right through it, and round notches open to
/// the slot, `(middle, radius)`, their floors at 0.9: the only floors of their
/// height, so that each is a level of its own. Its file's part, `scale` times
/// as large. Caps alone.
fn round_notches(notches: &[(f64, f64)], scale: f64) -> Vec<Triangle> {
    use crate::model::fixtures::{band, cap};
    let mut part = Vec::new();
    // No corner of one along another's side: turned, the two would part there.
    for b in [[0.0, 0.0, 10.0, 15.0], [10.0, 0.0, 50.0, 15.0], [50.0, 0.0, 60.0, 15.0], [0.0, 15.0, 10.0, 25.0], [50.0, 15.0, 60.0, 25.0], [0.0, 25.0, 10.0, 40.0], [50.0, 25.0, 60.0, 40.0]] {
        part.extend(cap(&rect(b[0], b[1], b[2], b[3]), 3.0));
    }
    let mut from = 10.0;
    for &(x, r) in notches {
        let arc = half_round([x, 25.0], r, scale);
        part.extend(cap(&arc, 0.9));
        // The top from the notch's rim to the plate's edge, a strip a chord.
        for w in arc.windows(2) {
            part.extend(cap(&[w[1], w[0], [w[0][0], 40.0], [w[1][0], 40.0]], 3.0));
        }
        part.extend(cap(&rect(from, 25.0, x - r, 40.0), 3.0));
        from = x + r;
    }
    part.extend(cap(&rect(from, 25.0, 50.0, 40.0), 3.0));
    let outer = rect(0.0, 0.0, 60.0, 40.0);
    part.extend(band(&outer, 3.0, &outer, 0.0));
    larger(&part, scale)
}

const ROUND: [(f64, f64); 4] = [(14.0, 2.0), (22.0, 1.2), (30.0, 3.0), (40.0, 2.0)];

/// Of an outline's areas the keys that each old one goes on to, held against
/// where it lies: the new area that is over the old one's middle, scaled.
fn each_its_own(from: f64, to: f64, turn: f64) {
    let (small, large) = (round_notches(&ROUND, from), round_notches(&ROUND, to));
    let was = sized(&small, &PlacedModel { scale: from, ..placed(&small, Up::PlusZ, None, turn, 0.0) });
    let about = [40.0, 35.0, 0.0];
    let got = scaled_about(&small, &large, &was, to, about, true).unwrap();
    let (old, new) = (as_old(&features_with(&small, None, &was).unwrap().shapes), features_with(&large, None, &got.placed).unwrap().shapes);
    let there = carried(&sample_with_model(), &Scaling { before: &was, after: &got.placed, from: about, to: got.about }, &old, &new);
    let i = old.iter().position(|(_, f)| f.kind == FeatureKind::Outline).unwrap();
    let (areas, found) = (&there.shapes[i].1.areas, &new[there.matches[i].unwrap()].feature.areas);
    // The four notches and the slot between them, and the top.
    assert_eq!((areas.len(), found.len()), (6, 6), "{from} to {to}");
    let mut taken = Vec::new();
    for (area, (_, keys)) in areas.iter().zip(&there.levels[i]) {
        let [key] = &keys[..] else { panic!("{keys:?}") };
        let now = found.iter().find(|a| &a.key == key).unwrap_or_else(|| panic!("{from} to {to}, turned {turn}: {key} is no level of {:?}", found.iter().map(|a| &a.key).collect::<Vec<_>>()));
        assert!((now.floor - area.floor).abs() < 1e-3);
        assert!((now.region().area() / area.region().area() - 1.0).abs() < 0.03, "{key}");
        let there = now.region();
        assert!(area.outer.iter().all(|p| there.distance_to_boundary(*p) < 0.02 * (to / from).max(1.0)), "{key}");
        taken.push(key.clone());
    }
    taken.sort();
    taken.dedup();
    assert_eq!(taken.len(), 6);
}

/// A round notch picked is that notch at every size, though a part grown is read
/// so much finer that the notch is larger by more than the grid of a new file.
/// If this fails, a pocket on one notch cuts nothing once its part is scaled.
#[test]
fn a_round_notch_is_the_notch_it_was_at_every_size() {
    for turn in [0.0, 33.0] {
        for (from, to) in [(1.0, 10.0), (1.0, 3.0), (1.0, 1.01), (1.0, 0.5), (0.5, 10.0), (10.0, 1.0), (10.0, 0.5), (3.0, 0.7)] {
            each_its_own(from, to, turn);
        }
    }
}

/// An outline with these areas, of a part scaled about the stock's corner.
fn outline_with(areas: Vec<FlatArea>) -> (Region, Feature) {
    let mut found = as_old(&features_with(&part(), None, &placed(&part(), Up::PlusZ, None, 0.0, 0.0)).unwrap().shapes);
    let (region, mut feature) = found.swap_remove(found.iter().position(|(_, f)| f.kind == FeatureKind::Outline).unwrap());
    feature.areas = areas;
    (region, feature)
}

fn area(key: &str, [x0, y0, x1, y1]: [f64; 4], floor: f64) -> FlatArea {
    FlatArea { key: key.into(), outer: rect(x0, y0, x1, y1), holes: Vec::new(), top: Some(floor + 5.0), floor, open: false }
}

/// What becomes of the levels `old`, and the shape scaled, where the part `by`
/// times as large has `new`, or its outline is not found.
fn levels(old: Vec<FlatArea>, new: Option<Vec<FlatArea>>, by: f64) -> (Vec<Vec<String>>, (Region, Feature)) {
    let was = placed(&part(), Up::PlusZ, None, 0.0, 0.0);
    let after = PlacedModel { scale: by, ..was.clone() };
    let old = vec![outline_with(old)];
    let found: Vec<Found> = new
        .into_iter()
        .map(|areas| {
            let (region, feature) = outline_with(areas);
            let key = feature.key.clone();
            let grown = Region::with_holes(region.outer.iter().map(|p| p.map(|v| v * by)).collect(), Vec::new());
            Found { region: grown, feature: Feature { key, ..feature } }
        })
        .collect();
    let mut got = carried(&sample_with_model(), &Scaling { before: &was, after: &after, from: [0.0; 3], to: [0.0; 3] }, &old, &found);
    assert_eq!(got.matches[0].is_some(), !found.is_empty());
    (got.levels[0].iter().map(|(_, now)| now.clone()).collect(), got.shapes.remove(0))
}

fn none_of(keys: &[String], new: &[FlatArea]) {
    assert_eq!(keys.len(), 1);
    assert!(new.iter().all(|a| a.key != keys[0]), "{keys:?} is a level of the part");
}

/// A piece is no area that reaches past it, though it has the very key the piece
/// comes to, or lies over nearly all of it: up and down in size. If this fails, a
/// step that picked one notch clears more than it.
#[test]
fn a_piece_is_never_an_area_that_reaches_past_it() {
    for by in [0.1f64, 0.5, 1.2, 10.0] {
        let k = |v: f64| hundredths_of(v * by);
        let key = |x: f64, y: f64| format!("area@{},{},{}/p@{},{}", k(30.0), k(20.0), k(4.0), k(x), k(y));
        let old = area("area@30.00,20.00,4.00/p@30.00,20.00", [10.0, 10.0, 50.0, 30.0], 4.0);
        let at = |b: [f64; 4]| b.map(|v| v * by);
        // The same key, and half a millimetre of the scaled part wider all round.
        let [x0, y0, x1, y1] = at([10.0, 10.0, 50.0, 30.0]);
        let wider = area(&key(30.0, 20.0), [x0 - 0.5, y0 - 0.5, x1 + 0.5, y1 + 0.5], 4.0 * by);
        let (got, _) = levels(vec![old.clone()], Some(vec![wider.clone()]), by);
        none_of(&got[0], &[wider]);
        // The floor whole, with a notch as large as a thousandth of it.
        let mut whole = area(&format!("area@{},{},{}", k(30.0), k(20.0), k(4.0)), at([10.0, 10.0, 50.0, 30.0]), 4.0 * by);
        whole.outer = [[10.0, 10.0], [50.0, 10.0], [50.0, 30.0], [31.0, 30.0], [31.0, 30.8], [30.0, 30.8], [30.0, 30.0], [10.0, 30.0]].map(|p| p.map(|v| v * by)).to_vec();
        let (got, _) = levels(vec![old.clone()], Some(vec![whole.clone()]), by);
        none_of(&got[0], &[whole]);
        // As it is, it is itself.
        let same = area(&key(30.0, 20.0), at([10.0, 10.0, 50.0, 30.0]), 4.0 * by);
        assert_eq!(levels(vec![old], Some(vec![same.clone()]), by).0, [[same.key]]);
    }
}

fn hundredths_of(v: f64) -> String {
    crate::features::hundredths(v)
}

/// Two levels as near as their keys can be told apart, and a key written the
/// same as another's: each goes on to the one where it lies, or to none.
#[test]
fn a_key_written_the_same_is_not_trusted_where_two_may_be_it() {
    // Grown, a level the smaller part had not has the key the one there comes to.
    let old = area("area@1.01,1.00,0.40", [0.0, 0.0, 2.0, 2.0], 0.4);
    let new = vec![area("area@10.10,10.00,4.00", [9.6, 9.5, 10.6, 10.5], 4.0), area("area@10.14,10.00,4.00", [0.0, 0.0, 20.0, 20.0], 4.0)];
    assert_eq!(levels(vec![old], Some(new.clone()), 10.0).0, [[new[1].key.clone()]]);
    // Made small, the one that is left has the key the lost one comes to.
    let old = vec![area("area@4.02,1.00,4.00", [0.0, 0.0, 8.0, 2.0], 4.0), area("area@3.98,1.00,4.10", [0.0, 10.0, 8.0, 14.0], 4.1)];
    let new = vec![area("area@0.40,0.10,0.40", [0.0, 1.0, 0.8, 1.4], 0.41)];
    let (got, _) = levels(old, Some(new.clone()), 0.1);
    none_of(&got[0], &new);
    assert_eq!(got[1], [new[0].key.clone()]);
}

/// A level lost is lost at every size after, and not the one that has the key it
/// came to: twice as large, a floor at 4 has the key of the one at 8.
#[test]
fn a_level_lost_is_no_other_when_the_part_is_scaled_again() {
    let old = vec![area("area@0.00,0.00,4.00", [0.0, 0.0, 8.0, 8.0], 4.0), area("area@0.00,0.00,8.00", [0.0, 0.0, 4.0, 4.0], 8.0)];
    let new = vec![area("area@0.00,0.00,16.00", [0.0, 0.0, 8.0, 8.0], 16.0)];
    let (got, _) = levels(old.clone(), Some(new.clone()), 2.0);
    none_of(&got[0], &old);
    none_of(&got[0], &new);
    assert_eq!(got[1], [new[0].key.clone()]);
}

/// Two levels of a lost outline that come to one key at a tenth of the size stay
/// two, and are each its own again when the part is as large as it was.
#[test]
fn two_levels_that_come_to_one_key_stay_two() {
    let old = vec![area("area@1.01,2.00,4.00", [0.0, 0.0, 2.0, 4.0], 4.0), area("area@1.04,2.00,4.00", [3.0, 0.0, 9.0, 4.0], 4.0), area("area@1.02,2.00,4.00", [0.0, 6.0, 2.0, 9.0], 4.0)];
    let (keys, (region, feature)) = levels(old.clone(), None, 0.1);
    let mut said: Vec<&String> = keys.iter().flatten().collect();
    said.sort();
    said.dedup();
    assert_eq!(said.len(), 3, "{keys:?}");
    assert_eq!(keys.iter().flatten().collect::<Vec<_>>(), feature.areas.iter().map(|a| &a.key).collect::<Vec<_>>());
    feature.validate().unwrap();
    let (before, after) = (PlacedModel { scale: 0.1, ..placed(&part(), Up::PlusZ, None, 0.0, 0.0) }, placed(&part(), Up::PlusZ, None, 0.0, 0.0));
    let (whole, there) = outline_with(old.clone());
    let back = carried(&sample_with_model(), &Scaling { before: &before, after: &after, from: [0.0; 3], to: [0.0; 3] }, &[(region, feature)], &[Found { region: whole, feature: there }]);
    assert_eq!(back.levels[0].iter().map(|(_, now)| now.clone()).collect::<Vec<_>>(), old.iter().map(|a| vec![a.key.clone()]).collect::<Vec<_>>());
}
