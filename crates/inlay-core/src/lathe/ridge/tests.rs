//! The way a turn as it was worked out with every place between two turns looked at,
//! against the way as it is, which looks at no more once the ridge is too high: the
//! same to the bit.

use super::super::tests::shapes::Chance;
use super::*;

fn as_it_was(this: &FlatMill, slope: f64, radius: f64, ridge: f64, stepover: f64) -> Option<f64> {
    let (steep, square) = slope.to_radians().abs().sin_cos();
    if square < 1e-3 {
        return Some(stepover);
    }
    let rise = steep / square;
    let ridge = ridge.max(LEAST);
    let most = stepover.min(2.0 * this.radius / square);
    let on_the_cone = |x: f64| (radius + rise * x).max(0.0);
    let far = 4.0 * this.radius + 2.0 * most;
    let mut chain = vec![[-far, on_the_cone(-far)], [far, on_the_cone(far)]];
    if radius < rise * far {
        chain.insert(1, [-radius / rise, 0.0]);
    }
    let cone = Cone { mill: *this, chain };

    // The middle with which the mill touches the cone at 0, the way up being
    // forwards: it touches at or before its middle's reach.
    let (mut low, mut high) = (-this.radius, this.radius);
    for _ in 0..45 {
        let middle = (low + high) / 2.0;
        if cone.touches(middle).at <= 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let first = (low, cone.touches(low));
    let stands = |along: f64| {
        let second = (low + along * square, cone.touches(low + along * square));
        let left = |(middle, touch): &(f64, Found), x: f64| this.leaves(touch.value, x - middle).unwrap_or(f64::INFINITY);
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
        (1..HUMPS).map(|i| over(from + (to - from) * i as f64 / HUMPS as f64)).fold(top, f64::max) * square
    };
    if stands(most) <= ridge {
        return Some(most);
    }
    if stands(NO_WAY) > ridge {
        return None;
    }
    let (mut low, mut high) = (0.0, most);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if stands(middle) <= ridge {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(low)
}

#[test]
fn a_ridge_known_to_be_too_high_is_looked_at_no_further_and_changes_nothing() {
    let mut chance = Chance(11);
    let mut none = 0;
    for _ in 0..600 {
        let radius = [1.0, 1.5875, 3.0][(chance.next() * 3.0) as usize];
        let mill = FlatMill { radius, off: [0.0, radius, chance.between(0.0, radius)][(chance.next() * 3.0) as usize] };
        let slope = [0.0, chance.between(0.0, 90.0), chance.between(0.0, 10.0)][(chance.next() * 3.0) as usize];
        let (of, ridge) = (chance.between(0.0, 9.0), [0.02, 0.01, chance.between(0.0, 0.3)][(chance.next() * 3.0) as usize]);
        let stepover = chance.between(0.1, 3.0);
        let [now, was] = [mill.advance(slope, of, ridge, stepover), as_it_was(&mill, slope, of, ridge, stepover)].map(|way| way.map(f64::to_bits));
        assert_eq!(now, was, "{mill:?}, {slope} degrees at {of}, a ridge of {ridge}");
        none += usize::from(now.is_none());
    }
    assert!(none > 5 && none < 300, "{none}");
}
