//! A part finished from the face first underneath, after a turn by hand.

use super::stock::{file_of, over_the_slopes, RADIUS};
use super::file::most_into;
use super::*;
use crate::build::tests::turned::both_faces::{checked, placed, tied, turns, with_both_faces};
use crate::build::tests::turned::{Over, Size};
use crate::project::ToModel;
use crate::toolpath::P3;

/// The drafted pocket in the part's underside, roughed and finished after a
/// turn over about X and about Y, the part turned askew in its place or not:
/// the file of that side keeps off the part as it lies there, and leaves the
/// ridge asked for.
#[test]
fn a_pocket_underneath_is_finished_after_a_turn_by_hand() {
    // Rolled over about X, it opens downward.
    let part: Vec<Triangle> = drafted_pocket().iter().map(|t| t.map(|[x, y, z]| [x, 40.0 - y, 10.0 - z])).collect();
    for (over, turn) in [(Over::X, 0.0), (Over::Y, 27.0)] {
        let mut placing = placed(&part, [10.0, 6.0], 1.0);
        placing.turn = turn;
        if turn != 0.0 {
            placing.at = [8.0, 1.0];
        }
        let placing = crate::parts::sized(&part, &placing);
        let (mut p, [_, under], _) = with_both_faces(&part, &placing, Size::Whole);
        let mut rough = tied("under", vec![under]);
        rough.from_model.as_mut().unwrap().to_model = Some(ToModel::default());
        p.steps = turns(over);
        p.steps.push(rough);
        p.steps.push(finishing("f", vec![under]));
        of_ridge(&mut p, 0.02);
        p.tools.push(ball_end());
        p.validate().unwrap();
        let (maps, parts) = checked(&p, &part);
        let t = timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap();
        for step in &t.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{turn}: {}", step.step_id);
            assert_eq!(step.problems, [], "{turn}: {}", step.step_id);
        }
        assert!(t.models[0].tied.is_none(), "{turn}");
        let (width, height) = p.design.as_ref().unwrap().placed_size();
        let lies = |[x, y, z]: P3| match over {
            Over::X => [x, height - y, 12.0 - z],
            _ => [width - x, y, 12.0 - z],
        };
        let model = parts.get(1).unwrap();
        let its: Vec<Triangle> = [model.triangles(), model.standing()].concat().iter().map(|t| t.map(lies)).collect();
        let built = file_of(&t, "f");
        assert!(built.stats.cutting_length > 100.0);
        let into = most_into(&built, &its, RADIUS);
        assert!((-0.01..=1e-6).contains(&into), "{turn}: {into}");
        let alone = preview_built(built);
        assert_eq!(alone.problems, [], "{turn}");
        let (left, tight, cut, seen) = over_the_slopes(&alone.map, &its, 12.0, 1.0);
        assert!(seen > 30 && left < 0.024 && tight < 0.1 && cut < 0.002, "{turn}: {left} {tight} {cut} {seen}");
    }
}

fn of_ridge(p: &mut Project, to: f64) {
    if let Task::Finish(how) = &mut p.steps.last_mut().unwrap().task {
        how.ridge = to;
    }
}
