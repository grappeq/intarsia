//! Where a line lies in a tool, held against the tool's own shape point by
//! point, in more ways to stand than a cut comes to.

use super::super::body::{Beside, Body};
use super::*;

fn tools() -> Vec<ToolProfile> {
    vec![
        ToolProfile::flat(6.0),
        ToolProfile::ball(6.0),
        ToolProfile::v_bit(8.0, 0.0, 60.0),
        ToolProfile::v_bit(6.0, 1.0, 90.0),
        ToolProfile::v_bit(6.0, 0.0, 150.0),
        ToolProfile::corner_round(8.0, 2.0, 3.0),
        ToolProfile::corner_round(9.0, 1.5, 2.0),
        ToolProfile::corner_round(6.0, 2.0, 4.0),
    ]
}

/// Every stretch said is in the body, and all of the body is said, for tools
/// whole and cut off at a height, and for lines at every angle, the upright
/// and the level with them. No line in the body is passed over.
#[test]
fn a_line_is_in_a_tool_where_its_shape_says() {
    const OUT: f64 = 10.0;
    let mut met = 0;
    for tool in &tools() {
        let bodies = [(Body::whole(tool), 0.0, f64::INFINITY), (Body::edges(tool, 2.5), 0.0, 2.5), (Body::above_edges(tool, 1.5), 1.5, f64::INFINITY)];
        for (body, from, to) in &bodies {
            for tip in [[0.0, 0.0, 4.0], [0.0, 0.0, -3.0], [0.0, 3.1, 2.0], [0.0, -5.0, -6.0], [0.0, 1.0, 0.0], [0.0, 3.0, 0.0], [0.0, -7.5, 1.0]] {
                let seen = body.seen(tip, OUT);
                for degrees in (0..360).step_by(3).map(f64::from) {
                    let (s, c) = degrees.to_radians().sin_cos();
                    for off in [0.0, 0.7, -2.1, 2.9] {
                        let beside = Beside::of(tool.radius, off).unwrap();
                        let ray = body.ray(s, c, tip);
                        let mut said: Vec<[f64; 2]> = Vec::new();
                        body.held(&ray, &beside, tip, OUT, |lo, hi| said.push([lo, hi]));
                        assert!(said.iter().all(|[lo, hi]| lo < hi && *lo >= 0.0 && *hi <= OUT));
                        assert!(said.windows(2).all(|two| two[1][1] <= two[0][0]), "from the outside in: {said:?}");
                        let within = said.iter().any(|[lo, hi]| hi - lo > 1e-3);
                        if within {
                            met += 1;
                            let (a, b) = seen.unwrap();
                            assert!((degrees - a).rem_euclid(360.0) <= b - a + 1e-6 || (a - degrees).rem_euclid(360.0) < 1e-6, "{tool:?} {tip:?} {degrees}: seen {a} to {b}");
                        }
                        for k in 0..500 {
                            let r = (f64::from(k) + 0.5) * OUT / 500.0;
                            let (across, up) = ((r * s - tip[1]).hypot(off), r * c - tip[2]);
                            // By how much the point is in the body, or out of it.
                            let deep = |across: f64, up: f64| {
                                let under = tool.height(across.clamp(0.0, tool.radius)).unwrap();
                                (tool.radius - across).min(up - under.max(*from)).min(to - up)
                            };
                            let is = said.iter().any(|[lo, hi]| *lo <= r && r <= *hi);
                            // What is within a sliver of the body may be said to be in it.
                            let (deep, near) = (deep(across, up), deep(across - 2e-4, up + 2e-4).max(deep(across, up)));
                            assert!(is || deep < 1e-3, "{tool:?} {tip:?} {degrees} {off}: {r} is {deep} in, and {said:?}");
                            assert!(!is || near >= 0.0, "{tool:?} {tip:?} {degrees} {off}: {r} is {deep} out, and {said:?}");
                        }
                    }
                }
            }
        }
    }
    assert!(met > 10_000, "{met}");
}

/// A line that goes up under the wing of a rounding bit past its tip is in it
/// twice.
#[test]
fn a_line_may_leave_a_rounding_bit_and_come_in_again() {
    let body = Body::whole(&ToolProfile::corner_round(8.0, 2.0, 3.0));
    let tip = [0.0, 3.0, 4.0];
    let twice = (0..90).filter(|degrees| {
        let (s, c) = f64::from(*degrees).to_radians().sin_cos();
        let mut count = 0;
        body.held(&body.ray(s, c, tip), &Beside::of(4.0, 0.0).unwrap(), tip, 20.0, |_, _| count += 1);
        assert!(count <= 2);
        count == 2
    });
    assert!(twice.count() > 3);
}
