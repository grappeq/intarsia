//! How far a mill may go along a slope while the bar turns once.
//!
//! The bar's surface at one direction round it is cut once a turn, each time a
//! little further along, and a ridge stands between one cut and the next.

use super::reach::{FlatMill, TOUCH};
use super::search::{Found, Search, Want};

/// A ridge asked to be lower than this is taken as this.
const LEAST: f64 = 0.0001;
/// If the ridge is too high at this way a turn, it is not the way that makes it so.
const NO_WAY: f64 = 1e-5;
/// In how many parts the surface between two turns is looked at.
const HUMPS: usize = 64;

/// A cone with its radius known at the place 0, as the search asks it.
struct Cone {
    mill: FlatMill,
    chain: Vec<[f64; 2]>,
}

impl Cone {
    /// Where the mill touches the cone with its middle at `x`, and its height there.
    fn touches(&self, x: f64) -> Found {
        let reach = self.mill.radius - TOUCH;
        let search = Search {
            mill: self.mill,
            chain: &self.chain,
            want: Want::Height,
            middle: x,
            half: 0.0,
            from: x - reach,
            to: x + reach,
            within: 1e-7,
        };
        search.run().unwrap_or(Found { value: 0.0, at: x })
    }
}

impl FlatMill {
    /// How far the mill may go in one turn of the bar, measured along the surface,
    /// so that the ridge between one turn and the next stands no more than `ridge`
    /// over it, measured square to it; and never further than `stepover`, nor than
    /// the mill is wide.
    ///
    /// `slope` is the angle of the surface to the bar's axis in degrees, 0 on a
    /// cylinder, either way up. `radius` is that of the part where the nearer to the
    /// axis of the two turns touches it. The way is longest at some radius and shorter
    /// on both sides of it, so over a slope from one radius to another it is safe to
    /// take the shorter of the ways at its two ends. A `ridge` under 0.0001 mm is taken as
    /// that, so that the way is never 0.
    ///
    /// The ridge is that of a cone. What a third turn takes off it is not counted.
    /// On an upright wall, which the mill's side cuts all at once, it is `stepover`.
    ///
    /// None where the mill leaves more than the ridge however short its way: beside
    /// the axis it cannot come down to a small radius on a steep slope, as at the
    /// tip of a dome. With its middle over the axis it always can.
    pub fn advance(&self, slope: f64, radius: f64, ridge: f64, stepover: f64) -> Option<f64> {
        let (steep, square) = slope.to_radians().abs().sin_cos();
        if square < 1e-3 {
            return Some(stepover);
        }
        let rise = steep / square;
        let ridge = ridge.max(LEAST);
        let most = stepover.min(2.0 * self.radius / square);
        let on_the_cone = |x: f64| (radius + rise * x).max(0.0);
        let far = 4.0 * self.radius + 2.0 * most;
        let mut chain = vec![[-far, on_the_cone(-far)], [far, on_the_cone(far)]];
        if radius < rise * far {
            chain.insert(1, [-radius / rise, 0.0]);
        }
        let cone = Cone { mill: *self, chain };

        // The middle with which the mill touches the cone at 0, the way up being
        // forwards: it touches at or before its middle's reach.
        let (mut low, mut high) = (-self.radius, self.radius);
        for _ in 0..45 {
            let middle = (low + high) / 2.0;
            if cone.touches(middle).at <= 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        let first = (low, cone.touches(low));
        // Whether the ridge of that way stands over what is asked.
        let too_high = |along: f64| {
            let second = (low + along * square, cone.touches(low + along * square));
            let left = |(middle, touch): &(f64, Found), x: f64| self.leaves(touch.value, x - middle).unwrap_or(f64::INFINITY);
            // Up from where the first turn touches, down to where the second does:
            // the ridge's top is where one takes over from the other.
            let (mut before, mut past) = (first.1.at, second.1.at.max(first.1.at));
            for _ in 0..45 {
                let middle = (before + past) / 2.0;
                if left(&first, middle) <= left(&second, middle) {
                    before = middle;
                } else {
                    past = middle;
                }
            }
            let over = |x: f64| left(&first, x).min(left(&second, x)) - on_the_cone(x);
            let top = (left(&first, before) - on_the_cone(before)).max(left(&second, past) - on_the_cone(past));
            // On a steep slope the mill may leave out what lies between two places it
            // touches at once. That is no ridge of two turns, and stands anywhere.
            let (from, to) = (first.1.at, second.1.at);
            let high = |over: f64| over * square > ridge;
            high(top) || (1..HUMPS).any(|i| high(over(from + (to - from) * i as f64 / HUMPS as f64)))
        };
        if !too_high(most) {
            return Some(most);
        }
        if too_high(NO_WAY) {
            return None;
        }
        let (mut low, mut high) = (0.0, most);
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            if too_high(middle) {
                high = middle;
            } else {
                low = middle;
            }
        }
        Some(low)
    }
}

#[cfg(test)]
mod tests;
