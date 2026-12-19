use super::*;

// A part's area cut by height (crate::pieces): floors of one height that
// lie apart each a level of their own, and a pocket that clears them all
// cutting what it cut with the area whole.

/// A part of flat steps, `size` wide and deep, as [`part_of_steps`] makes
/// one, with ways right through it: over each box `[x0, y0, x1, y1]` of
/// `steps` its height is the last one given for it, and in each box of
/// `ways` there is nothing. Caps alone.
pub(super) fn part_with_ways(size: [f64; 2], steps: &[([f64; 4], f64)], ways: &[[f64; 4]]) -> Vec<crate::model::Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let boxes: Vec<[f64; 4]> = steps.iter().map(|(b, _)| *b).chain(ways.iter().copied()).collect();
    let cuts = |axis: usize| {
        let mut at: Vec<f64> = boxes.iter().flat_map(|b| [b[axis], b[axis + 2]]).chain([0.0, size[axis]]).collect();
        at.sort_by(f64::total_cmp);
        at.dedup();
        at
    };
    let (xs, ys) = (cuts(0), cuts(1));
    let mut part = Vec::new();
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            let (mx, my) = ((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0);
            let over = |b: &[f64; 4]| b[0] < mx && mx < b[2] && b[1] < my && my < b[3];
            if ways.iter().any(over) {
                continue;
            }
            if let Some((_, z)) = steps.iter().rev().find(|(b, _)| over(b)) {
                let cell = rect(x[0], y[0], x[1], y[1]);
                part.extend(cap(&cell, *z));
                part.extend(cap_down(&cell, 0.0));
            }
        }
    }
    part
}

/// A plate 60 by 40, 3 high, with a slot right through it from (10, 15)
/// to (50, 25), three notches 4 wide and 4 deep along each of its long
/// sides, their floors 2.1 down at height 0.9 and open to the slot, and a
/// shallower pocket apart from them, 1 down: as a part whose notches are the
/// only floors of their height, joined over the slot.
pub(super) fn slotted_part() -> Vec<crate::model::Triangle> {
    let mut steps = vec![([0.0, 0.0, 60.0, 40.0], 3.0), ([5.0, 32.0, 25.0, 37.0], 2.0)];
    for x in NOTCH_XS {
        steps.push(([x, 11.0, x + 4.0, 15.0], 0.9));
        steps.push(([x, 25.0, x + 4.0, 29.0], 0.9));
    }
    part_with_ways([60.0, 40.0], &steps, &[[10.0, 15.0, 50.0, 25.0]])
}

/// Where the notches of [`slotted_part`] start along x.
pub(super) const NOTCH_XS: [f64; 3] = [14.0, 26.0, 38.0];

/// The keys' ends of the slot's piece and of the notches, in the order the
/// outline keeps them: by their centres in the file's axes, x then y.
pub(super) const SLOT: &str = "/p@30.00,20.00";
pub(super) const NOTCHES: [&str; 6] = ["/p@16.00,13.00", "/p@16.00,27.00", "/p@28.00,13.00", "/p@28.00,27.00", "/p@40.00,13.00", "/p@40.00,27.00"];

/// `part` placed at `at`, turned `turn`, in a stock `thickness` thick: its
/// project, its shapes and its outline's id; and the same project with the
/// outline's areas each kept whole, as before areas were split.
fn split_and_whole_of(part: &[crate::model::Triangle], turn: f64, at: [f64; 2], thickness: f64) -> (Project, Project, Vec<crate::features::Found>, u32) {
    let (split, found) = with_features(part, placing(turn, at), thickness);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let placed = split.design.as_ref().unwrap().models[0].clone();
    let unsplit = crate::features::features_unsplit(part, &placed);
    let areas = unsplit.iter().find(|f| f.feature.kind == FeatureKind::Outline).unwrap().feature.areas.clone();
    let mut whole = split.clone();
    let region = whole.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == outline).unwrap();
    region.feature.as_mut().unwrap().areas = areas;
    whole.validate().unwrap();
    (split, whole, found, outline)
}

fn areas_of(p: &Project, outline: u32) -> Vec<crate::project::FlatArea> {
    p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas.clone()
}

fn letters_of(p: &Project, outline: u32) -> Vec<String> {
    let feature = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.clone().unwrap();
    crate::heights::level_letters(p, &feature).into_iter().map(|(_, l)| l).collect()
}

#[test]
fn notches_open_to_a_slot_through_are_levels_of_their_own() {
    let (split, whole, _, outline) = split_and_whole_of(&slotted_part(), 0.0, [20.0, 20.0], 3.0);
    let (pieces, kept) = (areas_of(&split, outline), areas_of(&whole, outline));
    let area = kept.iter().find(|a| (a.floor - 0.9).abs() < 1e-9).unwrap();
    let low: Vec<&crate::project::FlatArea> = pieces.iter().filter(|a| (a.floor - 0.9).abs() < 1e-9).collect();
    let keys: Vec<String> = low.iter().map(|a| a.key.clone()).collect();
    let want: Vec<String> = std::iter::once(SLOT).chain(NOTCHES).map(|end| format!("{}{end}", area.key)).collect();
    assert_eq!(keys, want);
    assert!(low.iter().all(|a| a.top == area.top && !a.open));
    // Each notch is its floor, 4 by 4; the slot's piece the slot.
    assert!((low[0].region().area() - 400.0).abs() < 1e-3, "{}", low[0].region().area());
    assert!(low[1..].iter().all(|a| (a.region().area() - 16.0).abs() < 1e-3));
    // The pieces stand where the area stood, and nothing else moves.
    let place = kept.iter().position(|a| a.key == area.key).unwrap();
    assert_eq!(pieces.len(), kept.len() + 6);
    for (k, a) in kept.iter().enumerate().filter(|(k, _)| *k != place) {
        let now = if k < place { k } else { k + 6 };
        assert_eq!(&pieces[now], a);
    }
    // Lettered as the area whole was: its letter, then numbered.
    assert_eq!(letters_of(&split, outline), ["Top", "A", "B", "B1", "B2", "B3", "B4", "B5", "B6"]);
    assert_eq!(letters_of(&whole, outline), ["Top", "A", "B"]);
}

/// The G-code of a pocket on the outline that clears every level of the
/// slotted part, with the notches' area split by height, is the G-code it
/// had with the area kept whole, with every warning and note: square and
/// turned 33 degrees, run past the part's open edges or not. If this fails,
/// splitting an area changed what a pocket that clears it all cuts.
#[test]
fn a_pocket_that_clears_every_piece_cuts_what_it_cut_with_the_area_whole() {
    for turn in [0.0, 33.0] {
        let (mut split, mut whole, _, outline) = split_and_whole_of(&slotted_part(), turn, [20.0, 20.0], 3.0);
        assert!(areas_of(&split, outline).len() > areas_of(&whole, outline).len());
        for margin in [crate::project::FromModel::MARGIN, 0.0] {
            for p in [&mut split, &mut whole] {
                p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
                tie_of(p, "p").margin = margin;
            }
            let (a, b) = (build(&split, "p", Part::Pocket).unwrap(), build(&whole, "p", Part::Pocket).unwrap());
            assert!(a.gcode == b.gcode, "turned {turn}, margin {margin}: the G-code differs");
            assert_eq!((&a.warnings, &a.notes, &a.before), (&b.warnings, &b.notes, &b.before), "turned {turn}, margin {margin}");
            // So too with every level picked by its key.
            let keys: Vec<String> = areas_of(&split, outline).iter().map(|a| a.key.clone()).collect();
            tie_of(&mut split, "p").levels = [(outline, keys)].into();
            assert!(build(&split, "p", Part::Pocket).unwrap().gcode == b.gcode, "turned {turn}, margin {margin}: picked");
            tie_of(&mut split, "p").levels.clear();
        }
    }
}

/// As the test above, with the slotted part's file written with its top
/// toward +y and stood on +y, square and turned. If this fails, splitting
/// an area of a part not stood on z changed what a pocket that clears it
/// all cuts.
#[test]
fn a_pocket_that_clears_every_piece_of_a_part_stood_on_y_cuts_what_it_cut_whole() {
    for turn in [0.0, 33.0] {
        let (mut split, outline, _) = super::mouths::slotted_on_y(turn);
        let placed = split.design.as_ref().unwrap().models[0].clone();
        let part: Vec<crate::model::Triangle> = slotted_part().iter().map(|t| t.map(|q| crate::project::Up::PlusY.unstand(q))).collect();
        let unsplit = crate::features::features_unsplit(&part, &placed);
        let mut whole = split.clone();
        let region = whole.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == outline).unwrap();
        region.feature.as_mut().unwrap().areas = unsplit.iter().find(|f| f.feature.kind == FeatureKind::Outline).unwrap().feature.areas.clone();
        assert_eq!(areas_of(&split, outline).len(), areas_of(&whole, outline).len() + 6, "turned {turn}");
        for margin in [crate::project::FromModel::MARGIN, 0.0] {
            for p in [&mut split, &mut whole] {
                p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
                tie_of(p, "p").margin = margin;
            }
            let (a, b) = (build(&split, "p", Part::Pocket).unwrap(), build(&whole, "p", Part::Pocket).unwrap());
            assert!(a.gcode == b.gcode, "turned {turn}, margin {margin}: the G-code differs");
            assert_eq!((&a.warnings, &a.notes, &a.before), (&b.warnings, &b.notes, &b.before), "turned {turn}, margin {margin}");
        }
    }
}

/// As the test above, with the part past the stock's edge and another part
/// beside it. If this fails, the pieces cleared alike are not cut as the
/// area whole.
#[test]
fn pieces_cleared_alike_are_cut_as_the_area_whole_past_the_stocks_edge_and_beside_another_part() {
    for (turn, at) in [(0.0, [20.0, 20.0]), (17.0, [-12.0, 30.0]), (0.0, [60.0, -8.0])] {
        let (mut split, mut whole, _, outline) = split_and_whole_of(&slotted_part(), turn, at, 3.0);
        assert_eq!(areas_of(&split, outline).iter().filter(|a| (a.floor - 0.9).abs() < 1e-9).count(), 7);
        for p in [&mut split, &mut whole] {
            // Another part's outline beside it.
            let design = p.design.as_mut().unwrap();
            let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
            other.id = 900;
            other.outer = other.outer.iter().map(|q| [q[0] + 63.0, q[1]]).collect();
            if let Some(f) = other.feature.as_mut() {
                f.areas.clear();
            }
            design.regions.push(other);
            p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        }
        let (a, b) = (build(&split, "p", Part::Pocket).unwrap(), build(&whole, "p", Part::Pocket).unwrap());
        assert!(a.gcode == b.gcode, "turned {turn} at {at:?}: the G-code differs");
        assert_eq!((&a.warnings, &a.notes), (&b.warnings, &b.notes), "turned {turn} at {at:?}");
    }
}

/// A plate 60 by 30, 10 high, with a pocket from (10, 8) to (50, 22) whose
/// floor is at height 6, and in it `inside`: as parts of one floor each.
fn one_floor(steps: &[([f64; 4], f64)], ways: &[[f64; 4]]) -> Vec<crate::model::Triangle> {
    let mut all = vec![([0.0, 0.0, 60.0, 30.0], 10.0), ([10.0, 8.0, 50.0, 22.0], 6.0)];
    all.extend_from_slice(steps);
    part_with_ways([60.0, 30.0], &all, ways)
}

/// A floor with holes right through it, one with a deeper pocket in it, and
/// a floor in a ring round a hole right through: each one floor, kept whole
/// as before areas were split, key and all, and the G-code of a pocket
/// clearing it the same. If this fails, holes in a floor make it pieces.
#[test]
fn one_floor_with_holes_or_a_deeper_pocket_in_it_stays_whole() {
    let parts = [
        ("holes", one_floor(&[], &[[18.0, 12.0, 22.0, 16.0], [36.0, 13.0, 39.0, 17.0]])),
        ("a deeper pocket", one_floor(&[([24.0, 11.0, 36.0, 19.0], 3.0)], &[])),
        ("a ring round a hole", one_floor(&[], &[[26.0, 12.0, 34.0, 18.0]])),
    ];
    for (what, part) in parts {
        for turn in [0.0, 33.0] {
            let (split, whole, _, outline) = split_and_whole_of(&part, turn, [20.0, 20.0], 12.0);
            assert_eq!(areas_of(&split, outline), areas_of(&whole, outline), "{what}, turned {turn}");
            assert!(areas_of(&split, outline).iter().all(|a| !a.key.contains(crate::pieces::PIECE)), "{what}");
        }
    }
}

/// A plate 60 by 30, 10 high, with two shelves at height 6, (5, 5) to (25,
/// 25) and (35, 5) to (55, 25), joined by a pocket at height 3 between them
/// that runs into each: two floors of one height apart, joined only over a
/// deeper pocket.
fn two_shelves() -> Vec<crate::model::Triangle> {
    part_with_ways([60.0, 30.0], &[([0.0, 0.0, 60.0, 30.0], 10.0), ([5.0, 5.0, 25.0, 25.0], 6.0), ([35.0, 5.0, 55.0, 25.0], 6.0), ([20.0, 10.0, 40.0, 20.0], 3.0)], &[])
}

/// Two shelves joined only over a deeper pocket: each shelf a level, and
/// what lies over the pocket at their height a level between them; the
/// pocket a level of its own below. The G-code of a pocket clearing them
/// all is as it was with the area whole.
#[test]
fn two_floors_joined_only_over_a_deeper_pocket_are_three_levels() {
    for turn in [0.0, 33.0] {
        let (mut split, mut whole, _, outline) = split_and_whole_of(&two_shelves(), turn, [20.0, 20.0], 12.0);
        let at_six: Vec<crate::project::FlatArea> = areas_of(&split, outline).into_iter().filter(|a| (a.floor - 6.0).abs() < 1e-9).collect();
        assert_eq!(at_six.len(), 3, "turned {turn}: {:?}", at_six.iter().map(|a| &a.key).collect::<Vec<_>>());
        let sizes: Vec<f64> = at_six.iter().map(|a| a.region().area()).collect();
        // The shelves, 400 less the pocket's 50 in each, and the pocket's
        // 200 between them.
        assert!((sizes[0] - 350.0).abs() < 1e-3 && (sizes[1] - 200.0).abs() < 1e-3 && (sizes[2] - 350.0).abs() < 1e-3, "{sizes:?}");
        assert!(areas_of(&split, outline).iter().any(|a| (a.floor - 3.0).abs() < 1e-9));
        for p in [&mut split, &mut whole] {
            p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        }
        assert!(build(&split, "p", Part::Pocket).unwrap().gcode == build(&whole, "p", Part::Pocket).unwrap().gcode, "turned {turn}");
    }
}

/// A deeper level starts where the piece it lies in is cleared to when the
/// step clears that piece too, and at the surface when it clears a piece
/// beside it in its place: the pieces share an edge, and only the one it
/// lies in is round it.
#[test]
fn a_deeper_level_starts_on_the_piece_it_lies_in() {
    let (mut p, _, _, outline) = split_and_whole_of(&two_shelves(), 0.0, [20.0, 20.0], 12.0);
    let areas = areas_of(&p, outline);
    let at_six: Vec<String> = areas.iter().filter(|a| (a.floor - 6.0).abs() < 1e-9).map(|a| a.key.clone()).collect();
    let (shelf, between) = (at_six[0].clone(), at_six[1].clone());
    let deeper = areas.iter().find(|a| (a.floor - 3.0).abs() < 1e-9).unwrap().key.clone();
    let start = |p: &mut Project, picked: Vec<String>| -> f64 {
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        tie_of(p, "p").levels = [(outline, picked)].into();
        let step = p.steps[0].clone();
        let cut = crate::heights::shape_cuts(p, &step).unwrap().into_iter().find(|c| c.shape == outline).unwrap();
        cut.levels.iter().find(|l| l.key == deeper).unwrap().start
    };
    // The stock is 12 thick and the part 10 high: the shelves are 6 down.
    assert!((start(&mut p, vec![between, deeper.clone()]) - 6.0).abs() < 1e-9);
    assert!(start(&mut p, vec![shelf, deeper.clone()]).abs() < 1e-9);
}

/// The letter of each level a pocket cuts is the one the outline's list
/// gives it, whatever the step picks and in whatever order: every level,
/// all but one notch, the keys backwards, one notch alone. If this fails,
/// a notch is called otherwise as others are picked.
#[test]
fn a_levels_letter_is_the_same_whatever_the_step_picks() {
    for turn in [0.0, 30.0] {
        let (mut p, _, _, outline) = split_and_whole_of(&slotted_part(), turn, [20.0, 20.0], 3.0);
        let feature = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.clone().unwrap();
        let letters = crate::heights::level_letters(&p, &feature);
        let keys: Vec<String> = areas_of(&p, outline).iter().map(|a| a.key.clone()).collect();
        let notch = keys.iter().find(|k| k.ends_with(NOTCHES[3])).unwrap().clone();
        let picks: Vec<Option<Vec<String>>> = vec![
            None,
            Some(keys.iter().filter(|k| **k != notch).cloned().collect()),
            Some(keys.iter().rev().cloned().collect()),
            Some(keys.iter().filter(|k| **k != notch).cloned().chain([notch.clone()]).collect()),
            Some(vec![notch.clone()]),
        ];
        for picked in picks {
            p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
            if let Some(picked) = &picked {
                tie_of(&mut p, "p").levels = [(outline, picked.clone())].into();
            }
            let step = p.steps[0].clone();
            let cut = crate::heights::shape_cuts(&p, &step).unwrap().into_iter().find(|c| c.shape == outline).unwrap();
            assert!(!cut.levels.is_empty());
            for level in &cut.levels {
                let want = &letters.iter().find(|(k, _)| *k == level.key).unwrap().1;
                assert_eq!(&level.letter, want, "turned {turn}, {:?}: {}", picked.as_ref().map(Vec::len), level.key);
            }
        }
    }
}

/// The pieces of a split area stand in the outline's list in the same
/// order however the part is turned and wherever it stands, each keyed
/// where it is in the file: so their letters do not move with the part.
#[test]
fn the_order_of_the_pieces_is_the_same_however_the_part_is_turned() {
    for part in [slotted_part(), two_shelves()] {
        let keys = |turn: f64, at: [f64; 2]| -> Vec<String> {
            let (p, _, _, outline) = split_and_whole_of(&part, turn, at, 12.0);
            areas_of(&p, outline).iter().map(|a| a.key.clone()).collect()
        };
        let square = keys(0.0, [20.0, 20.0]);
        assert!(square.iter().filter(|k| k.contains(crate::pieces::PIECE)).count() >= 3);
        for (turn, at) in [(30.0, [20.0, 20.0]), (90.0, [10.0, 5.0]), (180.0, [20.0, 20.0]), (217.0, [30.0, 25.0])] {
            assert_eq!(keys(turn, at), square, "turned {turn}");
        }
    }
}

/// The band a pocket cuts a joined area in holds every level of it, and of
/// other areas of its height cut alike, however the areas stand in the
/// list: what the reach is said of starts from them. The G-code is the same
/// twice. If this fails, a level of a joined area is said of from the
/// stock's top.
#[test]
fn the_band_of_a_joined_area_holds_all_its_levels_and_others_cut_alike() {
    let mut steps = vec![([0.0, 0.0, 60.0, 40.0], 3.0), ([2.0, 2.0, 7.0, 6.0], 0.9), ([52.0, 33.0, 57.0, 37.0], 0.9)];
    for x in NOTCH_XS {
        steps.push(([x, 11.0, x + 4.0, 15.0], 0.9));
        steps.push(([x, 25.0, x + 4.0, 29.0], 0.9));
    }
    let part = part_with_ways([60.0, 40.0], &steps, &[[10.0, 15.0, 50.0, 25.0]]);
    let (mut p, found) = with_features(&part, placing(0.0, [20.0, 20.0]), 3.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let low: Vec<String> = areas_of(&p, outline).iter().filter(|a| (a.floor - 0.9).abs() < 1e-9).map(|a| a.key.clone()).collect();
    assert_eq!(low.len(), 9, "the slot, six notches and two areas apart: {low:?}");
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    let step = p.steps[0].clone();
    let cuts = crate::heights::shape_cuts(&p, &step).unwrap();
    let (bands, _) = crate::build::tied::tied_bands(&p, &step, &cuts, 0.5).unwrap();
    let band = bands.iter().find(|b| b.levels.contains(&(outline, low[0].clone()))).unwrap();
    for key in &low {
        assert!(band.levels.contains(&(outline, key.clone())), "{key} not in {:?}", band.levels);
    }
    assert!(build(&p, "p", Part::Pocket).unwrap().gcode == build(&p, "p", Part::Pocket).unwrap().gcode);
}

/// A project kept from before the area was split: its stored area whole
/// builds as before; with the part's shapes found anew, a step that picked
/// the whole key holds every piece, with the depth typed for it on each,
/// and cuts each piece so.
#[test]
fn a_pick_of_the_whole_area_holds_every_piece_once_the_shapes_are_found_anew() {
    let (split, mut whole, _, outline) = split_and_whole_of(&slotted_part(), 0.0, [20.0, 20.0], 3.0);
    let kept = areas_of(&whole, outline);
    let key = kept.iter().find(|a| (a.floor - 0.9).abs() < 1e-9).unwrap().key.clone();
    let ends = crate::project::LevelEnds { start: None, depth: Some(1.5) };
    whole.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    tie_of(&mut whole, "p").levels = [(outline, vec![key.clone()])].into();
    tie_of(&mut whole, "p").level_cuts = [(outline, [(key.clone(), ends)].into())].into();
    assert!(build(&whole, "p", Part::Pocket).is_ok());
    let new = areas_of(&split, outline);
    let map = crate::matching::carried_level_map(&kept, &new);
    let tie = crate::matching::carried_tie(whole.steps[0].from_model.as_ref().unwrap(), outline, &map);
    let pieces: Vec<String> = new.iter().filter(|a| crate::pieces::whole_of(&a.key) == Some(key.as_str())).map(|a| a.key.clone()).collect();
    assert_eq!(pieces.len(), 7);
    assert_eq!(tie.levels[&outline], pieces);
    assert!(pieces.iter().all(|k| tie.level_cuts[&outline][k] == ends));
    // Built so, the same G-code as the area whole typed so.
    let mut carried = split.clone();
    carried.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    carried.steps[0].from_model = Some(tie);
    assert!(build(&carried, "p", Part::Pocket).unwrap().gcode == build(&whole, "p", Part::Pocket).unwrap().gcode);
}

/// [`slotted_part`] with the notches along the slot's top side `rise`
/// higher than those along its bottom side.
fn slotted_with_rise(rise: f64) -> Vec<crate::model::Triangle> {
    let mut steps = vec![([0.0, 0.0, 60.0, 40.0], 3.0), ([5.0, 32.0, 25.0, 37.0], 2.0)];
    for x in NOTCH_XS {
        steps.push(([x, 11.0, x + 4.0, 15.0], 0.9));
        steps.push(([x, 25.0, x + 4.0, 29.0], 0.9 + rise));
    }
    part_with_ways([60.0, 40.0], &steps, &[[10.0, 15.0, 50.0, 25.0]])
}

/// The areas of the outline whose floors are within a micron of `floor`.
fn near_floor(p: &Project, outline: u32, floor: f64) -> Vec<crate::project::FlatArea> {
    areas_of(p, outline).into_iter().filter(|a| (a.floor - floor).abs() < 1e-6).collect()
}

/// Notches on the two sides of the slot whose floors are 0.001 mm apart,
/// more than LEVEL: two levels. At the higher, the three higher notches are
/// its floors, each a piece, and the slot with the lower notches, 0.001
/// deeper, one piece; at the lower, its three notches and the slot. Within
/// LEVEL of one another, one level of six notches and the slot. A pocket
/// that clears all of it cuts what it cut with the areas whole. If this
/// fails, floors at nearly one height are split as if they were one level,
/// or not split at all.
#[test]
fn floors_at_nearly_one_height_are_split_by_their_own_levels() {
    let (split, whole, _, outline) = split_and_whole_of(&slotted_with_rise(0.001), 0.0, [20.0, 20.0], 3.0);
    let (high, low) = (near_floor(&split, outline, 0.901), near_floor(&split, outline, 0.9));
    assert_eq!((high.len(), low.len()), (4, 4));
    let sizes = |areas: &[crate::project::FlatArea]| -> Vec<i64> { areas.iter().map(|a| (a.region().area() * 1000.0).round() as i64).collect() };
    assert_eq!(sizes(&high), [448_000, 16_000, 16_000, 16_000]);
    assert_eq!(sizes(&low), [400_000, 16_000, 16_000, 16_000]);
    let (mut split, mut whole) = (split, whole);
    for p in [&mut split, &mut whole] {
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    }
    let (a, b) = (build(&split, "p", Part::Pocket).unwrap(), build(&whole, "p", Part::Pocket).unwrap());
    assert!(a.gcode == b.gcode, "the G-code differs");
    // Within LEVEL: one level.
    let (split, _, _, outline) = split_and_whole_of(&slotted_with_rise(0.00005), 0.0, [20.0, 20.0], 3.0);
    let level: Vec<crate::project::FlatArea> = areas_of(&split, outline).into_iter().filter(|a| (a.floor - 0.9).abs() < 1e-3).collect();
    assert_eq!(level.len(), 7);
    assert_eq!(sizes(&level)[0], 400_000);
}

/// The slotted part with a shelf over half of its first notch, from 1.5 to
/// 2 high: the notch's floor under it cannot be seen from above, and is no
/// floor; the level's area leaves out what the shelf covers. The level is
/// split as before, the notch's piece the half that can be seen, and the
/// pieces tile the area. If this fails, a floor under an overhang makes a
/// piece the tool cannot reach, or pieces that do not tile the level.
#[test]
fn a_floor_under_an_overhang_is_split_as_it_is_seen_from_above() {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let mut part = slotted_part();
    let shelf = rect(14.0, 11.0, 16.0, 15.0);
    part.extend(cap(&shelf, 2.0));
    part.extend(cap_down(&shelf, 1.5));
    for turn in [0.0, 33.0] {
        let (split, whole, _, outline) = split_and_whole_of(&part, turn, [20.0, 20.0], 3.0);
        let level = near_floor(&split, outline, 0.9);
        assert_eq!(level.len(), 7, "turned {turn}");
        let areas: Vec<f64> = level.iter().map(|a| a.region().area()).collect();
        assert_eq!(areas.iter().filter(|a| (**a - 8.0).abs() < 1e-3).count(), 1, "turned {turn}: {areas:?}");
        assert_eq!(areas.iter().filter(|a| (**a - 16.0).abs() < 1e-3).count(), 5, "turned {turn}: {areas:?}");
        let was = near_floor(&whole, outline, 0.9);
        assert_eq!(was.len(), 1);
        let pieces: Vec<Region> = level.iter().map(|a| a.region()).collect();
        let joined = crate::pieces::rejoined(&pieces).expect("the pieces join into the area");
        assert!((joined.area() - was[0].region().area()).abs() < 1e-6, "turned {turn}");
        assert!((areas.iter().sum::<f64>() - was[0].region().area()).abs() < 1e-6, "turned {turn}");
    }
}

/// A pocket that clears the slot right through and the level the slot lies
/// in, typed as deep as the stock: of the slot, nothing is left to cut, as
/// with the area whole, said of the slot's piece where the area is split.
/// A notch picked alone instead takes nothing of the slot, which lies
/// beside it. If this fails, splitting an area makes a shape in it cut in
/// air after the level round it, or taken by a level it does not lie in.
#[test]
fn a_shape_in_a_level_typed_through_is_taken_by_its_piece_as_by_the_area_whole() {
    let deep = crate::project::LevelEnds { start: None, depth: Some(3.0) };
    for turn in [0.0, 33.0] {
        let (mut split, mut whole, found, outline) = split_and_whole_of(&slotted_part(), turn, [20.0, 20.0], 3.0);
        let slot = found_id(&found, FeatureKind::Area, 0.0);
        let taken = |p: &mut Project, key: String| -> Option<String> {
            p.steps = vec![tied_pocket("p", vec![outline, slot], &["t-endmill"])];
            tie_of(p, "p").level_cuts = [(outline, [(key, deep)].into())].into();
            let step = p.steps[0].clone();
            crate::heights::shape_cuts(p, &step).unwrap().into_iter().find(|c| c.shape == slot).unwrap().nothing_to_cut
        };
        let area = areas_of(&whole, outline).into_iter().find(|a| (a.floor - 0.9).abs() < 1e-9).unwrap().key;
        let said_whole = taken(&mut whole, area.clone()).expect("taken by the area whole");
        let said_split = taken(&mut split, format!("{area}{SLOT}")).expect("taken by the slot's piece");
        assert!(said_whole.contains("level B ") && said_split.contains("level B "), "turned {turn}: {said_whole} / {said_split}");
        assert_eq!(taken(&mut split, format!("{area}{}", NOTCHES[0])), None, "turned {turn}");
    }
}
