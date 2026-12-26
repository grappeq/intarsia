//! Why material stays, in the words of the file: the tab thickness is named only
//! where a thinner one would let the ball in.

use super::file::lying;
use super::*;
use crate::finish::tests::parts::drawn_out;
use crate::geom::fixtures::circle;
use crate::model::fixtures::{band, cap};

const TAB: &str = "the step's tab thickness";

/// `part` finished alone at `turn` with a ball `wide` mm across, in 10 mm.
fn alone(part: &[Triangle], turn: f64, wide: f64) -> (Project, Parts) {
    let (p, parts) = down_placed(part, placing(turn, [21.37, 17.803]), 10.0, &["t-endmill"], to(0.0));
    let mut p = finished(&p, true);
    let ball = p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap();
    (ball.diameter, ball.flute_length) = (wide, Some(20.0));
    (p, parts)
}

fn built(p: &Project, parts: &Parts) -> Built {
    build_given(p, "f", Part::Pocket, None, None, parts).unwrap()
}

/// Half a ball, upright at its rim, on a round plate `plate` mm thick.
fn dome_on(plate: f64) -> Vec<Triangle> {
    let (rings, sides, radius) = (12, 48, 7.0);
    let ring = |i: usize| {
        let (sin, cos) = (std::f64::consts::FRAC_PI_2 * i as f64 / rings as f64).sin_cos();
        (circle(12.0, 12.0, radius * sin, sides), plate + radius * cos)
    };
    let mut part = cap(&ring(1).0, ring(1).1);
    for i in 1..rings {
        let ((a, za), (b, zb)) = (ring(i), ring(i + 1));
        part.extend(band(&a, za, &b, zb));
    }
    let rim = circle(12.0, 12.0, 12.0, sides);
    part.extend(band(&ring(rings).0, plate, &rim, plate));
    part.extend(band(&rim, plate, &rim, 0.0));
    part.extend(cap_down(&rim, 0.0));
    part
}

/// A plate 2 mm thick holds the ball over the least it may go: what stays at the
/// dome's foot is no tab's. One of 0.3 mm lets it lower than it may go.
#[test]
fn the_tab_is_named_only_where_it_holds_the_ball() {
    let notes = |plate: f64, turn: f64| {
        let (p, parts) = alone(&dome_on(plate), turn, 3.0);
        let built = built(&p, &parts);
        assert!(built.warnings.iter().all(|w| !w.contains("does not get in")), "{plate}: {:?}", built.warnings);
        built.notes.iter().filter(|n| n.contains(TAB)).count()
    };
    assert_eq!(notes(2.0, 13.0), 0);
    assert_eq!(notes(0.3, 13.0), 1);
    // With no tab to speak of the plate of 0.3 mm holds it too.
    let (mut p, parts) = alone(&dome_on(0.3), 13.0, 3.0);
    p.setup.tab_thickness = 0.1;
    assert!(built(&p, &parts).notes.iter().all(|n| !n.contains(TAB)));
}

/// A ball wider than a groove lies on its edges, and no tab changes that; nor
/// does another part beside it.
#[test]
fn a_ball_too_wide_is_told_so_and_not_of_the_tab() {
    let groove = drawn_out(&[[0.0, 0.0], [40.0, 0.0], [40.0, 10.0], [24.0, 10.0], [20.0, 4.0], [16.0, 10.0], [0.0, 10.0], [0.0, 0.0]], 12.0);
    for turn in [0.0, 24.0] {
        let (p, parts) = alone(&groove, turn, 60.0);
        assert!(lying(&p, &parts).iter().flatten().all(|q| q[2] < 10.001));
        let said = refused(&p, &parts);
        assert!(said.len() == 1 && said[0].ends_with(" has slopes only where \"Ø3 Ball\" (60 mm) does not get in. Choose a smaller ball."), "{said:?}");
    }
}

/// Two parts side by side, a slope of the first ending on a narrow foot beside the
/// other. The ball does not get to the bottom of the slope for the foot, and where
/// the other part stands right beside it neither does a smaller one: that is said.
/// Further off a smaller ball is all it takes there.
#[test]
fn another_part_in_the_way_of_a_smaller_ball_is_named() {
    let part = super::checked::block(&[[-12.0, 9.0], [4.6, 9.0], [11.6, 2.0], [12.0, 2.0]]);
    let both = |gap: f64| {
        let (mut p, parts) = super::stock::two_of(&part, gap);
        p.steps.retain(|s| s.id == "f");
        p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().flute_length = Some(20.0);
        built(&p, &parts).warnings.iter().filter(|w| w.contains("\"Ø3 Ball\" (3 mm) does not get in, and another part holds a smaller one off too. Move the parts apart")).count()
    };
    assert_eq!((both(0.2), both(8.0)), (1, 0));
}
