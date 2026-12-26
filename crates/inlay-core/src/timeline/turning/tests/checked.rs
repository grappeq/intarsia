//! What a step cut into a part while the bar turned: how deep, and where along
//! the bar and round it.

use super::*;

fn said(t: &Timeline) -> Vec<&String> {
    step_of(t, TURNED).warnings.iter().filter(|w| w.starts_with("Cuts into the part ")).collect()
}

/// Turned to 7 from the axis, against a part of `radius`: cut into by `deep`.
fn a_part_of(radius: f64, deep: Option<f64>) {
    let (p, maps) = with_part(bar(faced_then_turned()), &prism(&round(radius), [20.0, 50.0]));
    let t = run_with(&p, Some(&maps), &mut Cache::default(), &turned(7.0, 34.0, 36.0));
    went_well(&t);
    assert_eq!(t.steps[3].against[0].cut_into, None);
    match deep {
        Some(deep) => {
            let cut = cut_round(&t).unwrap();
            assert!((cut.most - deep).abs() < 3e-3 && (32.0..38.0).contains(&cut.along), "{cut:?}");
            assert_eq!(said(&t), [&cut.said("knob")]);
        }
        None => assert!(cut_round(&t).is_none() && said(&t).is_empty(), "{:?}", cut_round(&t)),
    }
    // The step at a fixed angle is checked as it was, and says nothing.
    assert!(step_of(&t, "f").against[0].round.cut_round.is_none());
}

#[test]
fn a_part_half_a_millimetre_larger_than_it_was_turned_to_is_cut_into() {
    a_part_of(7.5, Some(0.5));
}

#[test]
fn a_part_a_little_larger_than_it_was_turned_to_is_cut_into() {
    a_part_of(7.2, Some(0.2));
}

#[test]
fn a_part_as_large_as_it_was_turned_to_is_not_cut_into() {
    a_part_of(7.0, None);
}

#[test]
fn a_part_smaller_than_it_was_turned_to_is_not_cut_into() {
    a_part_of(6.5, None);
}

/// The end of the list names the step that cut deepest into the part while the
/// bar turned, where that is, and whether it is tied to the model.
#[test]
fn the_worst_cut_while_turning_is_in_the_summary_of_the_part() {
    let (p, maps) = with_part(bar(faced_then_turned()), &prism(&round(7.5), [20.0, 50.0]));
    let t = run_with(&p, Some(&maps), &mut Cache::default(), &turned(7.0, 34.0, 36.0));
    let by = RoundBy { cut: cut_round(&t).unwrap(), step_id: TURNED.into() };
    assert_eq!(t.models[0].round, WorstRound { drawn_round: Some(by.clone()), left_round: t.models[0].round.left_round, ..WorstRound::default() });
    assert_eq!((&t.models[0].tied, &t.models[0].drawn), (&None, &None));
    // As the page has it.
    let page = serde_json::to_value(&t.models[0]).unwrap();
    assert!(page.get("tiedRound").is_none());
    assert_eq!((&page["drawnRound"]["stepId"], page["drawnRound"]["most"].as_f64()), (&TURNED.into(), Some(by.cut.most)));
    assert!(["along", "round", "area"].iter().all(|key| page["drawnRound"][key].is_number()), "{page}");

    // Of a step tied to the model, and of the deepest of several.
    let mut steps = t.steps.clone();
    steps[3].tied = true;
    let of = |steps: &[StepRun]| WorstRound::of(steps, 1);
    assert_eq!(of(&steps), WorstRound { tied_round: Some(by.clone()), ..WorstRound::default() });
    let mut deeper = steps[3].clone();
    deeper.step_id = "deeper".into();
    deeper.against[0].round.cut_round = Some(CutRound { most: by.cut.most + 0.1, ..by.cut });
    let same = StepRun { step_id: "same".into(), ..steps[3].clone() };
    steps.extend([deeper, same]);
    assert_eq!(of(&steps).tied_round.unwrap().step_id, "deeper");
    assert_eq!(WorstRound::of(&steps, 2), WorstRound::default());

    // A list that cut nothing of the part says neither.
    let t = run_with(&p, Some(&maps), &mut Cache::default(), &turned(7.6, 34.0, 36.0));
    assert_eq!((&t.models[0].round.tied_round, &t.models[0].round.drawn_round), (&None, &None));
}

/// A flat 5.5 from the axis, square to the direction `middle`, on a round of
/// 7.5: the section of a part.
fn flatted(middle: f64) -> Vec<[f64; 2]> {
    let (s, c) = middle.to_radians().sin_cos();
    let half = (7.5f64 * 7.5 - 5.5 * 5.5).sqrt().atan2(5.5);
    let steps = 200;
    let sweep = std::f64::consts::TAU - 2.0 * half;
    (0..=steps)
        .map(|k| half + sweep * f64::from(k) / f64::from(steps))
        .map(|a| [7.5 * a.sin(), 7.5 * a.cos()])
        .map(|[u, v]| [u * c + v * s, v * c - u * s])
        .collect()
}

/// Cut at one side only, the bar turned through 40 degrees about 75 and through
/// 80 about 311.25, 5.6 from the axis: it is right on a part whose flat is
/// there, and cuts into one that has it at the mirrored side, whichever sign
/// the machine has of A.
fn a_wrong_hand(a_sign: i8) {
    for (middle, half) in [(75.0, 20.0), (311.25, 40.0)] {
        let path = move |path: &mut Path| {
            path.turn_to(middle - half);
            path.rapid(30.0, 0.0, 25.0);
            // Down at the side the flat is the furthest from.
            let at = |off: f64| 5.6 / f64::cos(f64::to_radians(off)).max(0.78);
            path.feed(30.0, 0.0, at(half) + 1.2);
            for k in 0..=20 {
                let off = -half + half * f64::from(k) / 10.0;
                // The tool's flat end reaches out to both sides of it.
                path.turn(30.0, 0.0, at(off) + 1.2, middle + off);
            }
        };
        let of = |flat: f64| {
            let mut list = bar(faced_then_turned());
            list.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
            let (p, maps) = with_part(list, &prism(&flatted(flat), [20.0, 50.0]));
            let t = run_with(&p, Some(&maps), &mut Cache::default(), &path);
            went_well(&t);
            cut_round(&t)
        };
        assert_eq!(of(middle), None, "sign {a_sign}, {middle}");
        let wrong = of(360.0 - middle).unwrap_or_else(|| panic!("sign {a_sign}, {middle}: not said"));
        let off = (wrong.round - middle + 180.0).rem_euclid(360.0) - 180.0;
        assert!(wrong.most > 0.5 && off.abs() < half + 16.0, "{middle}: {wrong:?}");
    }
}

#[test]
fn a_wrong_hand_is_said() {
    a_wrong_hand(1);
}

#[test]
fn a_wrong_hand_is_said_on_a_machine_that_counts_a_the_other_way() {
    a_wrong_hand(-1);
}

/// A groove turned to 5 where a part has one, and the same 5 mm along from it.
#[test]
fn a_wrong_place_along_the_bar_is_said() {
    // Round 7.5 all along, but for a neck of 5 from 28 to 32.
    let part = [prism(&round(7.5), [15.0, 28.0]), prism(&round(5.0), [28.0, 32.0]), prism(&round(7.5), [32.0, 50.0])].concat();
    let (p, maps) = with_part(bar(faced_then_turned()), &part);
    for (at, right) in [(30.0, true), (35.0, false), (25.0, false)] {
        let t = run_with(&p, Some(&maps), &mut Cache::default(), &turned(5.0, at - 0.2, at + 0.2));
        went_well(&t);
        match cut_round(&t) {
            None => assert!(right, "{at}: not said"),
            Some(cut) => assert!(!right && (cut.most - 2.5).abs() < 3e-3 && (cut.along - at).abs() < 2.0, "{at}: {cut:?}"),
        }
    }
}

/// With a part's lines not at hand the step says so, and what it cut is still
/// seen from the side up.
#[test]
fn a_part_with_no_lines_at_hand_is_named_as_not_checked() {
    let part = prism(&round(7.5), [20.0, 50.0]);
    let (p, maps) = with_part(bar(faced_then_turned()), &part);
    let mut without = maps.clone();
    without.refuse("another".into(), "nothing".into());
    let key = round_key(&p, &p.design.as_ref().unwrap().models[0]).unwrap();
    assert!(maps.get(&key).is_some());
    let own = p.design.as_ref().unwrap().models[0].clone();
    let shifted: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [x, y + DEEP / 2.0, z + THICK / 2.0])).collect();
    let mut without = maps_of(&p, &[(1, shifted.clone())]);
    give(&mut without, &p, &shifted, &own);
    assert!(without.get(&key).is_none());
    let mut cache = Cache::default();
    let t = run_with(&p, Some(&without), &mut cache, &turned(7.0, 34.0, 36.0));
    let not = "What this step cuts while the bar turns is not checked against the part \"knob\".";
    assert!(step_of(&t, TURNED).warnings.iter().any(|w| w == not) && cut_round(&t).is_none());
    assert!(t.steps[3].against[0].held.cut_into.unwrap().most > 0.49);
    // On the step's line for the part and in the part's summary, as the page has them.
    let marked: Vec<bool> = t.steps.iter().map(|went| went.against[0].round.not_checked_round).collect();
    assert_eq!(marked, [false, false, false, true]);
    let page = serde_json::to_value((&t.steps[3].against[0], &t.steps[1].against[0], &t.models[0])).unwrap();
    assert_eq!((&page[0]["notCheckedRound"], page[1].get("notCheckedRound")), (&true.into(), None));
    assert_eq!((&page[2]["notCheckedRoundSteps"], page[2].get("leftRound")), (&serde_json::json!([TURNED]), None));
    // Given later, the list is checked again, with no cut made again.
    let cuts = cache.cuts;
    let t = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
    assert!((cut_round(&t).unwrap().most - 0.5).abs() < 3e-3 && cache.cuts == cuts);
    assert!(step_of(&t, TURNED).warnings.iter().all(|w| w != not));
    let page = serde_json::to_value((&t.steps[3].against[0], &t.models[0])).unwrap();
    assert!(page[0].get("notCheckedRound").is_none() && page[1].get("notCheckedRoundSteps").is_none());
    // And known the next time.
    assert_eq!(cut_round(&timeline_with(&p, &mut cache, Some(&maps)).unwrap()), cut_round(&t));
}
