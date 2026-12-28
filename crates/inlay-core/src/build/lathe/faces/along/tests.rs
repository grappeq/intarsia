use super::super::OnFaces;
use super::{bar_turns, stays, Group};
use crate::lathe::faces::tests::shapes::stair;
use crate::lathe::faces::{groups, Cut, Over, Tip};

#[test]
fn the_bar_turns_all_round_where_lines_go_all_round() {
    let group = |turns: f64| Group { faces: Vec::new(), from: 0.0, turns };
    let all: Vec<f64> = (0..36).map(|i| f64::from(i) * 10.0).collect();
    assert_eq!(bar_turns(&group(360.0), all.clone()), Some(360.0));
    // In the order of the finish, and the last line nearer the first than others are.
    assert_eq!(bar_turns(&group(360.0), all.iter().rev().copied().chain([355.0]).collect()), Some(360.0));
    // Some of it alone was cut, or the faces are not all round.
    assert_eq!(bar_turns(&group(360.0), all[..30].to_vec()), Some(290.0));
    assert_eq!(bar_turns(&group(350.0), all), Some(350.0));
    assert_eq!(bar_turns(&group(0.0), vec![33.0]), Some(0.0));
    assert_eq!(bar_turns(&group(360.0), Vec::new()), None);
}

/// Lines over both steps of a stair leave nothing at the foot of the one between them. Where
/// those to one side stop short what stays is named there, and not at the step.
#[test]
fn what_stays_is_named_where_it_stays_and_not_at_a_step() {
    for [first, last] in [[6.0, 4.0], [4.0, 6.0]] {
        let part = stair(first, last);
        let faces = part.of(&[[0, 0], [2, 0]]);
        let on = OnFaces { tip: Tip::new(&part.triangles), groups: groups(&faces), faces, within: Vec::new() };
        let over = Over::new(&on.tip, &on.faces);
        let mut cuts: Vec<Cut> = Vec::new();
        for i in -16..=16 {
            let across = f64::from(i) * 0.25;
            cuts.extend(over.ways(0.0, across, 2.0, [-2.0, 22.0], 0.001).into_iter().map(|way| Cut { angle: 0.0, across, radius: 2.0, way }));
        }
        let said = |cuts: &[Cut]| stays(cuts, &over.places([2.0; 2], [-9.0, 29.0]), &on);
        assert_eq!(said(&cuts), None);
        cuts.iter_mut().filter(|cut| cut.across > 1.8).for_each(|cut| cut.way.retain(|p| p[0] < 14.0));
        let said = said(&cuts).unwrap();
        let at: f64 = said.strip_prefix("0.25 mm of material stays on a picked face, ").unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!(at > 14.0, "{said}");
    }
}
