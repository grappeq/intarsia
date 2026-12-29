//! The file held against the part and the bar, over parts of many shapes.

use super::super::lathe_roughed::{moves_of, whole};
use super::super::turning_tasks::lathe;
use super::judged::stands;
use super::*;
use crate::axis::module_of;
use crate::build::turning_tasks::OnTheAxis;

const NONE: [&str; 0] = [];

/// What the others are held to: of a part a hair thicker the same file is told to cut into it.
#[test]
fn a_cut_into_the_part_is_seen() {
    let part = wound(Section::Ball(1.0), 0.4, 20.0);
    let scene = scene(&part, 12.0, &["ball 2"]);
    let thicker: Vec<Triangle> = moved(&part, LOW).iter().map(|t| t.map(|[x, y, z]| [x, y * 1.01, z * 1.01])).collect();
    let into = judged(&scene, &file_of(&scene).unwrap(), &thicker, None).into;
    assert!((0.03..0.05).contains(&into), "{into}");
}

#[test]
fn a_ball_as_wide_as_its_groove() {
    for lead in [20.0, -20.0] {
        assert_eq!(cut_out(&wound(Section::Ball(1.0), 0.4, lead), &["ball 2"]), NONE);
    }
}

#[test]
fn a_steep_groove() {
    assert_eq!(cut_out(&wound(Section::Ball(1.0), 0.4, 8.0), &["ball 2"]), NONE);
}

#[test]
fn a_ball_narrower_than_its_groove_goes_side_by_side() {
    assert_eq!(cut_out(&on(|_| R, SHORT, 1, Section::Ball(1.5), 1.0, 30.0), &["ball 1"]), NONE);
}

/// A V-bit's tip is flat, and a V's floor is not.
#[test]
fn a_v() {
    let left = cut_out(&wound(Section::V, 1.2, 40.0), &["v 90"]);
    assert_eq!(left, ["Up to 0.1 mm is left in 2 places from 0 to 10 mm: no mill of this step comes down there. A narrower one after the others may."]);
}

/// The second mill leaves out what the first took, and takes no more at once for it.
#[test]
fn two_mills_one_after_the_other() {
    let part = on(|_| R, SHORT, 1, Section::Ball(1.5), 1.0, 40.0);
    assert_eq!(cut_out(&part, &["flat 1", "ball 2"]), NONE);
}

/// Its walls stand straight out from the axis, further apart at the top: a mill over the axis leaves
/// some of that, however wide it is.
#[test]
fn a_flat_mill_in_a_groove_twice_as_wide() {
    let said = cut_out(&slot(3.5, 1.5, 60.0, |_| true, SHORT), &["flat 2"]);
    assert!(said.len() == 1 && said[0].starts_with("Up to 0.3 mm is left from 0 to 10 mm: no mill"), "{said:?}");
}

#[test]
fn a_flat_mill_as_wide_as_its_groove() {
    let said = cut_out(&slot(2.0, 1.0, 60.0, |_| true, SHORT), &["flat 2"]);
    assert!(said.len() == 1 && ["Up to 0.1 mm is left ", "Up to 0.2 mm is left "].iter().any(|most| said[0].starts_with(most)) && said[0].contains(" from 0 to 10 mm: no mill"), "{said:?}");
    for lead in [60.0, 20.0, f64::INFINITY] {
        assert_eq!(cut_out(&walled(2.05 * slant(lead, R), 1.0, lead), &["flat 2"]), NONE, "{lead}");
    }
}

/// The ways beside the middle go out past an open end like the middle's own: a flank they stand on
/// there is not the land. A groove that goes more round the bar than along it has walls as good as
/// upright.
#[test]
fn the_corners_of_an_open_end_are_cut() {
    let part = slot(3.0, 1.0, 15.0, |_| true, &[(0.0, 5.0, 25)]);
    let scene = scene(&part, 12.0, &["flat 2"]);
    let file = holds(&scene, &moved(&part, LOW), None);
    assert_eq!(file.warnings, NONE);
    for (x, side) in [(0.2, -35.0), (0.2, 35.0), (4.8, -35.0), (4.8, 35.0)] {
        let out = stands(&scene, &file, LOW + x, 90.0 - x / 15.0 * 360.0 + side);
        assert!(out < 4.15, "{x} {side}: {out}");
    }
}

#[test]
fn walls_at_both_ends() {
    let along: &[Stretch] = &[(0.0, 4.0, 20), (4.0, 15.0, 100), (15.0, 20.0, 25)];
    for lead in [60.0, 15.0] {
        cut_out(&slot(2.0, 1.0, lead, |x| (4.0..15.0).contains(&x), along), &["flat 1.2"]);
    }
}

/// Where the finder's middle bends off at the end.
#[test]
fn a_steep_groove_at_a_square_wall() {
    for lead in [8.0, 10.0] {
        let part = bar(&[(0.0, 5.0, 35), (5.0, 8.0, 15)], ROUND, |x| x * TAU / lead, |x, a| if x < 5.0 { cut(Section::Ball(1.0), 0.4, R, from_nearest(1, a) * R / slant(lead, R)) } else { R });
        assert_eq!(cut_out(&part, &["ball 2"]), ["Up to 0.3 mm is left from 4.3 to 5 mm: no mill of this step comes down there. A narrower one after the others may."]);
    }
}

#[test]
fn a_steep_groove_that_ends_at_a_step() {
    for lead in [8.0, 10.0] {
        let part = bar(&[(0.0, 12.0, 80), (12.0, 20.0, 40)], ROUND, |x| x * TAU / lead, |x, a| if x < 12.0 { cut(Section::Ball(1.0), 0.4, R, from_nearest(1, a) * R / slant(lead, R)) } else { 4.0 });
        assert_eq!(cut_out(&part, &["ball 2"]), NONE);
    }
}

#[test]
fn through_a_chamfer() {
    let fine: &[Stretch] = &[(0.0, 6.0, 120), (6.0, 20.0, 70)];
    assert_eq!(cut_out(&bar(fine, ROUND, |x| x * TAU / 25.0, |x, a| cut(Section::Ball(1.0), 0.4, R, from_nearest(2, a) * R / slant(25.0, R)).min(3.5 + x)), &["ball 2"]), NONE);
}

/// The groove is narrower than its mill where the cone is thin.
#[test]
fn along_a_cone() {
    for tools in [&["ball 2"][..], &["ball 2", "ball 2 again"]] {
        let left = cut_out(&on(|x| 5.0 - x / 10.0, LONG, 1, Section::Ball(1.0), 0.4, 50.0), tools);
        assert_eq!(left, ["Up to 0.2 mm is left from 5.2 to 20 mm: no mill of this step comes down there. A narrower one after the others may."]);
    }
}

#[test]
fn over_a_step_of_the_part() {
    let part = on(|x| if x < 9.0 { 5.0 } else { 4.0 }, &[(0.0, 9.0, 45), (9.0, 20.0, 55)], 1, Section::Ball(1.0), 0.4, 50.0);
    let all = middles(&part);
    assert_eq!(all.len(), 2);
    for one in all {
        let mut scene = scene(&part, 12.0, &["ball 2"]);
        scene.p.steps = vec![grooves("x", vec![one], &["ball 2"])];
        holds(&scene, &moved(&part, LOW), None);
    }
}

/// Of a groove a hole goes across, the piece before it.
#[test]
fn a_hole_across() {
    let (along, round) = ([(0.0, 8.0, 40), (8.0, 10.0, 12), (10.0, 20.0, 50)], [(-0.2, 0.2, 30), (0.2, TAU - 0.2, 260)]);
    let part = bar(&along, &round, |x| x * TAU / 40.0, |x, a| if (8.0..10.0).contains(&x) && a.abs() < 0.2 { 2.0 } else { cut(Section::Ball(1.0), 0.4, R, from_nearest(1, a) * R) });
    for one in middles(&part) {
        let mut scene = scene(&part, 12.0, &["ball 1"]);
        scene.p.steps = vec![grooves("x", vec![one], &["ball 1"])];
        holds(&scene, &moved(&part, LOW), None);
    }
}

/// Flats are no grooves, and are offered as some.
#[test]
fn flats_of_a_twisted_hexagon() {
    let part = bar(&[(0.0, 15.0, 150)], &[(0.0, TAU, 360)], |x| x * TAU / 25.0, |_, a| R * (PI / 6.0).cos() / from_nearest(6, a).cos());
    let mut scene = scene(&part, 11.0, &["flat 2"]);
    scene.p.steps = vec![grooves("x", middles(&part)[..1].to_vec(), &["flat 2"])];
    holds(&scene, &moved(&part, LOW), None);
}

/// So are slivers of a steep wall, here only of a part near the chuck. Which there are hangs on the
/// last digit of the part's points, and so on the machine: some ways the part lies have none.
#[test]
fn slivers_of_a_wall() {
    let low = 5.0;
    let mut tried = 0;
    for start in 0..12 {
        let part = bar(LONG, &[(0.0, TAU, 360)], |x| f64::from(start) - x * TAU / 5.0, |_, a| cut(Section::Flat(3.0), 1.0, R, from_nearest(1, a) * R / slant(5.0, R)));
        let mut scene = in_a(BarShape::Round, Far::Tailstock, 12.0, &part, low, &["flat 1"]);
        let whole = OnTheAxis::about(&scene.p, &scene.parts.of(&scene.p.design.as_ref().unwrap().models[0]).unwrap().as_given());
        for sliver in grooves_of(&whole).unwrap().grooves.into_iter().filter(|groove| groove.width < 1.0) {
            let [x, y, z] = middle_of(&whole, &sliver);
            scene.p.steps = vec![grooves("x", vec![[x - low, y, z]], &["flat 1"])];
            match file_of(&scene) {
                Ok(_) => drop(holds(&scene, &moved(&part, low), None)),
                Err(why) => assert_eq!(why, ["\"flat 1\" is too wide for these grooves and cuts nothing: take a narrower one."]),
            }
            tried += 1;
        }
        if tried >= 3 {
            return;
        }
    }
    assert!(tried > 0);
}

#[test]
fn out_of_a_square_bar_with_two_mills() {
    let part = on(|_| R, SHORT, 1, Section::Ball(1.5), 0.8, 60.0);
    holds(&in_a(BarShape::Rectangular, Far::Tailstock, 12.0, &part, LOW, &["flat 2", "ball 1"]), &moved(&part, LOW), None);
}

/// A lathe profile above turned the first 10 mm of the part: the mill begins on what it left
/// there, and on the bar behind it.
#[test]
fn over_a_step_in_the_bar() {
    let part = on(|_| R, LONG, 1, Section::Ball(1.0), 0.4, 40.0);
    let mut one = scene(&part, 14.0, &["ball 2"]);
    let bare = file_of(&one).unwrap();
    one.p.steps.insert(0, lathe("turned", |task| task.to = Some(10.0)));
    let file = holds(&one, &moved(&part, LOW), Some(&whole(&one, "turned")));
    assert!(file.stats.cutting_length < bare.stats.cutting_length);
}

/// Turned round on the bar the picked points go with the part.
#[test]
fn of_a_part_that_is_turned() {
    let part = wound(Section::Ball(1.0), 0.4, 25.0);
    let mut scene = scene(&part, 12.0, &["ball 2"]);
    let mut placed = scene.p.design.as_ref().unwrap().models[0].clone();
    placed.turn = 180.0;
    scene.parts.insert(1, std::rc::Rc::new(crate::parts::placed(&part, &placed)));
    scene.p.design.as_mut().unwrap().models[0] = placed;
    scene.p.steps = vec![grooves("x", middles(&part)[..1].to_vec(), &["ball 2"])];
    let turned: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [LOW + 10.0 - x, -y, z])).collect();
    holds(&scene, &turned, None);
}

/// The last pass once more, and no other.
#[test]
fn the_last_pass_twice() {
    let mut scene = scene(&wound(Section::Ball(1.0), 0.4, 25.0), 12.0, &["ball 2"]);
    let once = whole(&scene, "x").stats.cutting_length;
    let Task::Grooves(task) = &mut scene.p.steps[0].task else { panic!() };
    task.twice = true;
    let twice = whole(&scene, "x").stats.cutting_length;
    assert!(twice > once * 1.2 && twice < once * 1.5, "{once} {twice}");
}

/// Along the bar, down and round together: the outside of the bar goes by at the row's feed and no
/// faster, but for what the thousandths of the file add to a short move.
#[test]
fn a_groove_is_cut_at_the_rows_feed() {
    for lead in [8.0, 60.0] {
        let mut scene = scene(&wound(Section::Ball(1.0), 0.4, lead), 12.0, &["ball 2"]);
        // One that the axis turns fast enough for.
        scene.p.tools.iter_mut().flat_map(|tool| &mut tool.cutting).for_each(|row| row.feed = 120.0);
        let (feed, plunge) = scene.p.tools.iter().find(|tool| tool.id == "ball 2").map(|tool| (tool.cutting[0].feed, tool.cutting[0].plunge)).unwrap();
        let (module, mut fastest) = (module_of(&scene.p), 0.0f64);
        for m in moves_of(&scene.p, &file_of(&scene).unwrap(), module.a_sign) {
            let ([from, _, high], [to, _, low], [before, after]) = (m.stroke.from, m.stroke.to, m.stroke.turned);
            let Some(minutes) = m.minutes(module.turn_rate).filter(|_| before != after) else { continue };
            let against = (to - from).hypot(high - low).hypot((after - before).to_radians() * 6.0);
            assert!((against - 0.002) / minutes <= feed * 1.002 && (high - low - 0.001) / minutes <= plunge * 1.002, "{lead}: {against} in {minutes} min, line {}", m.line);
            fastest = fastest.max((against - 0.002) / minutes);
        }
        assert!(fastest > feed * 0.95, "{lead}: {fastest} of {feed}");
    }
}
