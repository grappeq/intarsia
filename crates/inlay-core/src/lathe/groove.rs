//! Grooves as wide as the mill. The mill's middle has one place there, so no
//! stretch of its way finds them: they are looked for among the outline's walls.

use super::chain::At;
use super::outline::Outline;
use super::reach::{FlatMill, TOUCH};

/// How much narrower than the mill a groove may be and still count as wide enough.
/// The mill then stands half of it into either wall at most.
const SLACK: f64 = 0.01;

/// The middles of the grooves with upright walls that are as wide as the mill, in
/// order along the bar. What lies between the walls is not looked at.
pub(super) fn as_wide<'a>(mill: &FlatMill, outline: &'a Outline) -> impl Iterator<Item = f64> + 'a {
    let wide = 2.0 * mill.radius;
    let down = outline.steps().filter(|(_, before, after)| before > after);
    down.flat_map(move |(low, ..)| {
        let up = outline.steps().skip_while(move |(x, ..)| x - low < wide - SLACK - TOUCH);
        let up = up.take_while(move |(x, ..)| x - low <= wide + 2.0 * TOUCH).filter(|(_, before, after)| after > before);
        up.map(move |(high, ..)| (low + high) / 2.0)
    })
}

/// How low the tip may go in the middle of such a groove, the walls left out.
pub(super) fn floor(mill: &FlatMill, outline: &Outline, x: f64) -> f64 {
    mill.height_over(outline, x, x, SLACK / 2.0 + TOUCH)
}

/// Has a way go down to `height` at `x` and up again, where it is higher there.
pub(super) fn go_down(points: &mut Vec<At>, x: f64, height: f64) {
    let first = points.partition_point(|p| p[0] < x);
    let past = points.partition_point(|p| p[0] <= x);
    let Some((before, after)) = super::chain::beside(points, x) else { return };
    let lowest = points[first..past].iter().map(|p| p[1]).fold(before.min(after), f64::min);
    if height < lowest - 1e-9 {
        points.splice(first..past, [[x, before], [x, height], [x, after]]);
    }
}
