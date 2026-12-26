//! Why a place is not gone over, where more than one thing holds the ball off.

use super::parts::{drawn_out, tumbled};
use crate::finish::left::{others, why, Why};
use crate::finish::passes::{Along, Asked, TOLERANCE};
use crate::finish::surface::{facing, Surface};
use crate::geom::fixtures::rect;
use crate::geom::offset::offset;
use crate::geom::Region;

const RADIUS: f64 = 1.5;

/// A slope of 45 degrees down to a foot 0.4 mm wide, another part `gap` mm past
/// that, both turned by `turn`, and why the slope is not gone over `up` mm over the
/// foot.
fn at_the_foot(turn: f64, gap: f64, up: f64) -> Why {
    let part = tumbled(&drawn_out(&[[-5.0, 7.0], [0.0, 2.0], [0.4, 2.0], [0.4, 0.0]], 10.0), [0.0, 0.0, turn]);
    let (sin, cos) = turn.to_radians().sin_cos();
    let turned = |[x, y]: [f64; 2]| [x * cos - y * sin, x * sin + y * cos];
    let other = Region::new(rect(0.4 + gap, -10.0, 10.0, 10.0).into_iter().map(turned).collect());
    let keep_out = offset(&[other], RADIUS);
    let shapes: Vec<usize> = (0..part.len()).collect();
    let asked = Asked {
        part: &part,
        shapes: &shapes,
        everything: None,
        along: Along::X,
        ridge: 0.02,
        radius: RADIUS,
        lowest: 0.5,
        keep_out: &keep_out,
        tolerance: TOLERANCE,
        zero: [0.0; 3],
    };
    let surface = Surface::new(&asked).unwrap();
    let [x, y] = turned([-up, 0.3]);
    why(&surface, &others(&part).unwrap(), [x, y, 2.0 + up], facing(&part[0]).unwrap())
}

/// The foot holds the ball off 0.3 mm up the slope, and not one half as wide, which
/// would then stand 0.17 mm short of the foot's edge.
#[test]
fn what_would_keep_a_smaller_ball_off_is_told_beside_the_part() {
    for turn in [0.0, 31.0, -117.0] {
        assert_eq!(at_the_foot(turn, 0.2, 0.3), Why::TightAndKeptOut, "{turn}");
        assert_eq!(at_the_foot(turn, 0.5, 0.3), Why::TightAndKeptOut, "{turn}");
        // Here the other part is in this ball's way, and not in a smaller one's.
        assert_eq!(at_the_foot(turn, 1.0, 0.3), Why::Tight, "{turn}");
        assert_eq!(at_the_foot(turn, 5.0, 0.3), Why::Tight, "{turn}");
        // Further up the foot is in no ball's way.
        assert_eq!(at_the_foot(turn, 0.2, 1.0), Why::KeptOut, "{turn}");
        assert_eq!(at_the_foot(turn, 5.0, 1.0), Why::Rough, "{turn}");
    }
}
