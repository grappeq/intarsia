use super::*;

// A part's floor split at its necks (crate::necks): each notch a level of
// its own, and a pocket that clears them all cutting what it cut before.

/// A plate 60 by 30, 10 high, with a floor at height 6 from (10, 8) to
/// (50, 22), notches in its walls at the floor's height (5 wide and 6 deep,
/// 4 wide and 4 deep in the top wall, 5 wide and 5 deep in the bottom one)
/// and a pocket at height 3 in the floor.
fn notched_part() -> Vec<crate::model::Triangle> {
    part_of_steps(
        [60.0, 30.0],
        &[
            ([0.0, 0.0, 60.0, 30.0], 10.0),
            ([10.0, 8.0, 50.0, 22.0], 6.0),
            ([14.0, 22.0, 19.0, 28.0], 6.0),
            ([30.0, 22.0, 34.0, 26.0], 6.0),
            ([24.0, 3.0, 29.0, 8.0], 6.0),
            ([36.0, 12.0, 44.0, 18.0], 3.0),
        ],
    )
}

/// The part placed at (20, 20), turned `turn`, in a stock 12 thick: its
/// project, its shapes and its outline's id; and the same project with the
/// outline's areas each kept whole, as before areas were split.
fn split_and_whole(turn: f64) -> (Project, Project, Vec<crate::features::Found>, u32) {
    split_and_whole_of(&notched_part(), turn, [20.0, 20.0])
}

/// As [`split_and_whole`], of `part` placed at `at`.
fn split_and_whole_of(part: &[crate::model::Triangle], turn: f64, at: [f64; 2]) -> (Project, Project, Vec<crate::features::Found>, u32) {
    let (split, found) = with_features(part, placing(turn, at), 12.0);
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

#[test]
fn a_notched_floor_is_kept_as_its_floor_and_each_notch_keyed_after_it() {
    let (split, whole, _, outline) = split_and_whole(0.0);
    let (pieces, kept) = (areas_of(&split, outline), areas_of(&whole, outline));
    let floor = kept.iter().find(|a| (a.floor - 6.0).abs() < 1e-9).unwrap();
    let at_six: Vec<&crate::project::FlatArea> = pieces.iter().filter(|a| (a.floor - 6.0).abs() < 1e-9).collect();
    assert_eq!(at_six.len(), 4, "{:?}", pieces.iter().map(|a| &a.key).collect::<Vec<_>>());
    // Each keyed after the floor whole, by its own centre in the file's
    // axes; the floor first; the others not cut.
    let keys: Vec<&str> = at_six.iter().map(|a| a.key.as_str()).collect();
    assert_eq!(keys[0], format!("{}/p@30.00,15.00", floor.key));
    let mut rest: Vec<&str> = keys[1..].to_vec();
    rest.sort();
    let mut want = vec![format!("{}/p@16.50,25.00", floor.key), format!("{}/p@32.00,24.00", floor.key), format!("{}/p@26.50,5.50", floor.key)];
    want.sort();
    assert_eq!(rest, want);
    assert_eq!(pieces.len(), kept.len() + 3);
    assert!(at_six.iter().all(|a| a.top == floor.top && !a.open));
    // The pieces stand where the floor stood, and nothing else moves.
    let place = kept.iter().position(|a| a.key == floor.key).unwrap();
    assert_eq!(pieces[place].key, keys[0]);
    for (k, a) in kept.iter().enumerate().filter(|(k, _)| *k != place) {
        let now = if k < place { k } else { k + 3 };
        assert_eq!(&pieces[now], a);
    }
    // The deeper pocket begins at the floor.
    let deeper = pieces.iter().find(|a| (a.floor - 3.0).abs() < 1e-9).unwrap();
    assert_eq!(deeper.top, Some(6.0));
    // Lettered as the floor whole was: the floor's letter, then numbered.
    let letters = crate::heights::level_letters(&split, split.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap());
    let called: Vec<&str> = letters.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(called, ["Top", "A", "A1", "A2", "A3", "B"]);
    let whole_letters = crate::heights::level_letters(&whole, whole.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap());
    assert_eq!(whole_letters.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>(), ["Top", "A", "B"]);
}

/// The G-code of a pocket on the outline that clears every level, with
/// the floor split at its necks, is the G-code it had with the floor kept
/// whole, with every warning and note. If this fails, splitting a floor
/// changed what a pocket that clears it all cuts.
#[test]
fn a_pocket_that_clears_every_piece_cuts_what_it_cut_with_the_floor_whole() {
    for turn in [0.0, 30.0] {
        let (mut split, mut whole, _, outline) = split_and_whole(turn);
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

/// Two floors 20 square joined by a neck 4 wide and 3 long, a notch in
/// each, in a plate 60 by 30, 10 high: the neck is cut once across its
/// middle, at points put on its walls.
fn two_floors_part() -> Vec<crate::model::Triangle> {
    part_of_steps(
        [60.0, 30.0],
        &[
            ([0.0, 0.0, 60.0, 30.0], 10.0),
            ([5.0, 5.0, 25.0, 25.0], 6.0),
            ([28.0, 5.0, 48.0, 25.0], 6.0),
            ([25.0, 13.0, 28.0, 17.0], 6.0),
            ([10.0, 25.0, 14.0, 29.0], 6.0),
            ([40.0, 1.0, 44.0, 5.0], 6.0),
        ],
    )
}

/// As [`a_pocket_that_clears_every_piece_cuts_what_it_cut_with_the_floor_whole`],
/// where the pieces' outlines would not come to the floor's: across a short
/// neck, cut at points on its walls, with the part past the stock's edge
/// and another part beside it. If this fails, the pieces cleared alike are
/// not cut as the area whole.
#[test]
fn pieces_cleared_alike_are_cut_as_the_area_whole_past_the_stocks_edge_and_beside_another_part() {
    for (turn, at) in [(0.0, [20.0, 20.0]), (17.0, [-12.0, 30.0]), (0.0, [60.0, -8.0])] {
        let (mut split, mut whole, found, outline) = split_and_whole_of(&two_floors_part(), turn, at);
        let floor: Vec<String> = areas_of(&split, outline).iter().filter(|a| (a.floor - 6.0).abs() < 1e-9).map(|a| a.key.clone()).collect();
        assert_eq!(floor.len(), 4, "two floors and two notches: {floor:?}");
        let _ = found;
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

/// A notch picked alone is cleared alone, its mouth a wall: the tool
/// keeps its radius off the line across the mouth, so the two corners
/// where the notch's walls meet that line are left round, as any corner
/// of a pocket is. The floor cut whole runs out through the mouth.
#[test]
fn a_notch_picked_alone_is_cleared_with_its_mouth_a_wall() {
    let (mut p, _, _, outline) = split_and_whole(0.0);
    let notch = areas_of(&p, outline).into_iter().find(|a| a.key.ends_with("/p@16.50,25.00")).unwrap();
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    tie_of(&mut p, "p").levels = [(outline, vec![notch.key.clone()])].into();
    let built = build(&p, "p", Part::Pocket).unwrap();
    let radius = 3.175 / 2.0;
    // The notch lies from (34, 42) to (39, 48) on the stock, its mouth along y = 42.
    let below: Vec<[f64; 3]> = cuts(&built).into_iter().filter(|q| q[2] < -0.01).collect();
    assert!(!below.is_empty());
    for q in &below {
        assert!(q[1] >= 42.0 + radius - 1e-3 && q[1] <= 48.0 - radius + 1e-3, "{q:?}");
        assert!(q[0] >= 34.0 + radius - 1e-3 && q[0] <= 39.0 - radius + 1e-3, "{q:?}");
    }
    // Every level cut: the tool crosses the mouth into the notch.
    tie_of(&mut p, "p").levels.clear();
    let built = build(&p, "p", Part::Pocket).unwrap();
    assert!(cuts(&built).iter().any(|q| q[2] < -3.9 && q[1] > 42.0 + radius + 0.1 && q[0] > 34.0 && q[0] < 39.0));
}

/// A deeper level in the floor's piece starts where that piece is cleared
/// to when the step clears it too, and at the surface when it clears a
/// notch beside it in its place: the pieces share an edge, and only the one
/// it lies in is round it.
#[test]
fn a_deeper_level_starts_on_the_piece_it_lies_in() {
    let (mut p, _, _, outline) = split_and_whole(0.0);
    let areas = areas_of(&p, outline);
    let key = |suffix: &str| areas.iter().find(|a| a.key.ends_with(suffix)).unwrap().key.clone();
    let deeper = areas.iter().find(|a| (a.floor - 3.0).abs() < 1e-9).unwrap().key.clone();
    let start = |p: &mut Project, picked: Vec<String>| -> f64 {
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        tie_of(p, "p").levels = [(outline, picked)].into();
        let step = p.steps[0].clone();
        let cut = crate::heights::shape_cuts(p, &step).unwrap().into_iter().find(|c| c.shape == outline).unwrap();
        cut.levels.iter().find(|l| l.key == deeper).unwrap().start
    };
    // The stock is 12 thick and the part 10 high: the floor is 6 down.
    assert!((start(&mut p, vec![key("/p@30.00,15.00"), deeper.clone()]) - 6.0).abs() < 1e-9);
    assert!(start(&mut p, vec![key("/p@16.50,25.00"), deeper.clone()]).abs() < 1e-9);
}

/// The letter of each level a pocket cuts is the one the outline's list
/// gives it, whatever the step picks and in whatever order: every level,
/// the floor without one notch, the keys backwards, one notch alone. If
/// this fails, a notch is called otherwise as others are picked.
#[test]
fn a_levels_letter_is_the_same_whatever_the_step_picks() {
    for turn in [0.0, 30.0] {
        let (mut p, _, _, outline) = split_and_whole(turn);
        let feature = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.clone().unwrap();
        let letters = crate::heights::level_letters(&p, &feature);
        let keys: Vec<String> = areas_of(&p, outline).iter().map(|a| a.key.clone()).collect();
        let notch = keys.iter().find(|k| k.ends_with("/p@32.00,24.00")).unwrap().clone();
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

/// The pieces of a split floor stand in the outline's list in the same
/// order however the part is turned and wherever it stands, each keyed
/// where it is in the file: so their letters do not move with the part.
#[test]
fn the_order_of_the_pieces_is_the_same_however_the_part_is_turned() {
    let keys = |turn: f64, at: [f64; 2]| -> Vec<String> {
        let (p, _, _, outline) = split_and_whole_of(&notched_part(), turn, at);
        areas_of(&p, outline).iter().map(|a| a.key.clone()).collect()
    };
    let square = keys(0.0, [20.0, 20.0]);
    assert_eq!(square.iter().filter(|k| k.contains("/p@")).count(), 4);
    for (turn, at) in [(30.0, [20.0, 20.0]), (90.0, [10.0, 5.0]), (180.0, [20.0, 20.0]), (217.0, [30.0, 25.0])] {
        assert_eq!(keys(turn, at), square, "turned {turn}");
    }
    let (p, _, _, _) = split_and_whole_of(&two_floors_part(), 0.0, [20.0, 20.0]);
    let outline = p.design.as_ref().unwrap().regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Outline)).unwrap().id;
    let two: Vec<String> = areas_of(&p, outline).iter().map(|a| a.key.clone()).collect();
    for turn in [33.0, 90.0, 270.0] {
        let (q, _, _, outline) = split_and_whole_of(&two_floors_part(), turn, [20.0, 20.0]);
        assert_eq!(areas_of(&q, outline).iter().map(|a| a.key.clone()).collect::<Vec<_>>(), two, "two floors turned {turn}");
    }
}

/// The band a pocket cuts a joined floor in holds every level of it, and
/// of another area cut alike beside it, however the areas stand in the
/// list: what the reach is said of starts from them. The G-code is as it
/// was. If this fails, a level of a joined floor is said of from the
/// stock's top.
#[test]
fn the_band_of_a_joined_floor_holds_all_its_levels_and_another_cut_alike() {
    let part = part_of_steps(
        [60.0, 30.0],
        &[
            ([0.0, 0.0, 60.0, 30.0], 10.0),
            ([2.0, 2.0, 7.0, 6.0], 6.0),
            ([10.0, 8.0, 50.0, 22.0], 6.0),
            ([14.0, 22.0, 19.0, 28.0], 6.0),
            ([24.0, 3.0, 29.0, 8.0], 6.0),
            ([53.0, 24.0, 58.0, 28.0], 6.0),
        ],
    );
    let (mut p, found) = with_features(&part, placing(0.0, [20.0, 20.0]), 12.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    let at_six: Vec<String> = areas_of(&p, outline).iter().filter(|a| (a.floor - 6.0).abs() < 1e-9).map(|a| a.key.clone()).collect();
    assert_eq!(at_six.len(), 5, "the floor, two notches and two areas apart: {at_six:?}");
    p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
    let step = p.steps[0].clone();
    let cuts = crate::heights::shape_cuts(&p, &step).unwrap();
    let (bands, _) = crate::build::tied::tied_bands(&p, &step, &cuts, 0.5).unwrap();
    let band = bands.iter().find(|b| b.levels.contains(&(outline, at_six[0].clone()))).unwrap();
    for key in &at_six {
        assert!(band.levels.contains(&(outline, key.clone())), "{key} not in {:?}", band.levels);
    }
    assert!(build(&p, "p", Part::Pocket).unwrap().gcode == build(&p, "p", Part::Pocket).unwrap().gcode);
}
