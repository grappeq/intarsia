//! Ways of a mill along the bar put together and taken apart: a way at one
//! height, a part of one, and over which stretches one is low or stands over
//! another.
//!
//! A stretch is where the mill's middle is, from one place to another, and may
//! be one place only: the middle of a groove as wide as the mill.

use super::chain::{along, beside, pieces, At};
use super::reach::Heights;

/// Heights nearer than this are one.
const ONE: f64 = 1e-9;

impl Heights {
    /// At one height from one place to another, or at one place.
    pub fn level(from: f64, to: f64, height: f64) -> Heights {
        let mut points = vec![[from, height]];
        if to > from {
            points.push([to, height]);
        }
        Heights { points }
    }

    /// Through points in order along the bar.
    pub fn along(points: Vec<[f64; 2]>) -> Heights {
        Heights { points }
    }

    /// The part of the way from one place to another, both on it. At an upright
    /// step at either end it begins at the lower height.
    pub fn between(&self, from: f64, to: f64) -> Heights {
        if to <= from {
            return Heights::level(from, from, self.at(from).unwrap_or(0.0));
        }
        let ends = [from, to].map(|x| self.points.iter().any(|p| p[0] == x).then_some(x));
        let mut points: Vec<At> = self.points.iter().filter(|p| (from..=to).contains(&p[0])).copied().collect();
        if ends[0].is_none() {
            points.insert(0, [from, self.at(from).unwrap_or(0.0)]);
        }
        if ends[1].is_none() {
            points.push([to, self.at(to).unwrap_or(0.0)]);
        }
        // Up a wall that is met from below only.
        while points.len() > 1 && points[0][0] == points[1][0] && points[0][1] > points[1][1] {
            points.remove(0);
        }
        while let [.., p, q] = points[..] {
            if !(p[0] == q[0] && q[1] > p[1]) {
                break;
            }
            points.pop();
        }
        Heights { points }
    }

    /// The stretches where the tip may go as low as `height`, in order along the
    /// bar.
    pub fn low(&self, height: f64) -> Vec<[f64; 2]> {
        let under = |v: f64| v <= height + ONE;
        let mut found: Vec<[f64; 2]> = Vec::new();
        let mut add = |from: f64, to: f64| match found.last_mut() {
            Some(last) if from <= last[1] + ONE => last[1] = last[1].max(to),
            _ => found.push([from, to]),
        };
        if let [one] = self.points[..] {
            if under(one[1]) {
                add(one[0], one[0]);
            }
        }
        for w in self.points.windows(2) {
            let [a, b] = [w[0], w[1]];
            if a[0] == b[0] {
                if under(a[1]) || under(b[1]) {
                    add(a[0], a[0]);
                }
                continue;
            }
            let cross = || a[0] + (b[0] - a[0]) * ((height - a[1]) / (b[1] - a[1]));
            match (under(a[1]), under(b[1])) {
                (true, true) => add(a[0], b[0]),
                (true, false) => add(a[0], cross().clamp(a[0], b[0])),
                (false, true) => add(cross().clamp(a[0], b[0]), b[0]),
                (false, false) => {}
            }
        }
        found
    }

    /// The stretches where this way stands more than `by` over `under`, in order
    /// along the bar, over all that both have. A place where `under` alone goes
    /// down, a groove as wide as the mill, counts by itself.
    pub fn over(&self, under: &Heights, by: f64) -> Vec<[f64; 2]> {
        let mut places: Vec<f64> = self.points.iter().chain(&under.points).map(|p| p[0]).collect();
        places.sort_by(f64::total_cmp);
        places.dedup();
        let mut found: Vec<[f64; 2]> = Vec::new();
        let mut add = |from: f64, to: f64| match found.last_mut() {
            Some(last) if from <= last[1] + ONE => last[1] = last[1].max(to),
            _ => found.push([from, to]),
        };
        let at = |x: f64, after: bool| {
            let of = |way: &Heights| if let [one] = way.points[..] { (one[0] == x).then_some(one[1]) } else { beside(&way.points, x).map(|(p, q)| if after { q } else { p }) };
            Some(of(self)? - of(under)? - by)
        };
        for (i, &x) in places.iter().enumerate() {
            if let (Some(mine), Some(low)) = (self.at(x), under.at(x)) {
                if mine - low > by {
                    add(x, x);
                }
            }
            let Some(&next) = places.get(i + 1) else { break };
            let (Some(a), Some(b)) = (at(x, true), at(next, false)) else { continue };
            if a <= 0.0 && b <= 0.0 {
                continue;
            }
            let cross = x + (next - x) * (a / (a - b));
            add(if a > 0.0 { x } else { cross }, if b > 0.0 { next } else { cross });
        }
        found
    }

    /// The way with the stretches `at` of it no higher than `height`: where a tip
    /// would come to rest once a mill went over them so low. Beside them it may come
    /// to rest lower than this says, never higher.
    pub fn lowered(&self, at: &[[f64; 2]], height: f64) -> Heights {
        let mut points = self.points.clone();
        for &[from, to] in at {
            let (Some((before, first)), Some((last, after))) = (beside(&points, from), beside(&points, to)) else { continue };
            let mut within = vec![[from, before]];
            if to > from {
                within.push([from, first.min(height)]);
                for line in pieces(&points).map(|[a, b]| [a[0].max(from), b[0].min(to)].map(|x| [x, along(&[a, b], x)])).filter(|[a, b]| b[0] > a[0]) {
                    let [a, b] = line;
                    within.push([a[0], a[1].min(height)]);
                    if (a[1] - height) * (b[1] - height) < 0.0 {
                        within.push([a[0] + (b[0] - a[0]) * ((height - a[1]) / (b[1] - a[1])), height]);
                    }
                    within.push([b[0], b[1].min(height)]);
                }
                within.push([to, last.min(height)]);
            } else {
                within.push([from, self.at(from).unwrap_or(height).min(height)]);
            }
            within.push([to, after]);
            within.dedup();
            let (start, end) = (points.partition_point(|p| p[0] < from), points.partition_point(|p| p[0] <= to));
            points.splice(start..end, within);
        }
        // A point between two at its own height says nothing.
        let mut out: Vec<At> = Vec::with_capacity(points.len());
        for p in points {
            while let [.., a, b] = out[..] {
                if !(a[1] == b[1] && b[1] == p[1]) {
                    break;
                }
                out.pop();
            }
            out.push(p);
        }
        Heights { points: out }
    }

    /// The highest from one place to another.
    pub fn highest(&self, from: f64, to: f64) -> f64 {
        let within = self.points.iter().filter(|p| (from..=to).contains(&p[0])).map(|p| p[1]);
        let crossed = pieces(&self.points).filter(|[a, b]| a[0] < to && b[0] > from).flat_map(|line| [along(&line, from), along(&line, to)]);
        within.chain(crossed).fold(0.0, f64::max)
    }

    /// The lowest anywhere on it.
    pub fn lowest(&self) -> f64 {
        self.points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min)
    }
}
