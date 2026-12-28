//! How low the tip of a flat mill may come over a part on a straight move along the bar, the
//! bar held still: at every place of the move, and not at its ends alone.
//!
//! A place `p` of the part is under the mill while its middle is from `p.x - c` to `p.x + c`,
//! `c` the disc's half chord as far across as `p` is. A move that rises along X is lowest over
//! it where it first comes under the disc. So the move has to start at least at
//! `p.z - slope * max(0, p.x - c - start)`. Over a triangle that has no dent, and nor have the
//! places of it that come under the disc: across the bar its most is closed in on from both
//! sides, and at each place across it is said along X as it is. A move that falls is the same
//! seen the other way.

use super::tip::{Tip, Within, TOUCH};
use super::Turned;
use crate::model::Triangle;

/// How often the stretch across the bar in which a triangle stands the highest is made
/// shorter: to less than a millionth of a millimetre.
const CLOSER: usize = 52;
/// By how much each time.
const GOLDEN: f64 = 0.618_033_988_749_894_9;
/// A triangle no wider than this across the bar is asked for its edges, mm.
const THIN: f64 = 1e-6;

/// A move along the bar, from the lower X to the higher, seen so that it does not fall.
struct Move {
    along: [f64; 2],
    across: f64,
    radius: f64,
    slope: f64,
}

impl Tip {
    /// The least height the tip may start at to go straight along the bar from `along[0]` to
    /// `along[1]`, which is no less, and by `slope` up for each mm of it (down where it is
    /// under 0), and to be nowhere under [`Tip::height`] on the way; `known` where that is no
    /// more. The bar is turned to `angle` and the mill's middle is `across` it.
    pub fn height_going(&self, angle: f64, along: [f64; 2], across: f64, radius: f64, slope: f64, known: f64) -> f64 {
        if self.boxes.is_empty() {
            return known;
        }
        let turned = Turned::to(angle);
        // Seen the other way it starts where it ends, and lower.
        let way = if slope < 0.0 { -1.0 } else { 1.0 };
        let less = if slope < 0.0 { slope * (along[1] - along[0]) } else { 0.0 };
        let seen = if slope < 0.0 { [-along[1], -along[0]] } else { along };
        let m = Move { along: seen, across, radius: radius + TOUCH, slope: slope.abs() };
        let mut best = known + less;
        let mut open = vec![0usize];
        while let Some(at) = open.pop() {
            let Within { low, high, first, count } = self.boxes[at];
            let middle = turned.of([0.0, (low[1] + high[1]) / 2.0, (low[2] + high[2]) / 2.0]);
            let half = [(high[1] - low[1]) / 2.0, (high[2] - low[2]) / 2.0];
            let wide = half[0] * turned.cos.abs() + half[1] * turned.sin.abs() + TOUCH;
            let up = middle[2] + half[0] * turned.sin.abs() + half[1] * turned.cos.abs() + TOUCH;
            let x = if way < 0.0 { [-high[0], -low[0]] } else { [low[0], high[0]] };
            if (middle[1] - across).abs() > wide + m.radius || m.most(x, up).is_none_or(|most| most <= best) {
                continue;
            }
            if count == 0 {
                open.extend([first, at + 1]);
                continue;
            }
            for t in &self.triangles[first..first + count] {
                let t = t.map(|p| turned.of([p[0], p[1], p[2]])).map(|p| [p[0] * way, p[1], p[2]]);
                let range = |k: usize| [t[0][k].min(t[1][k]).min(t[2][k]), t[0][k].max(t[1][k]).max(t[2][k])];
                if m.most(range(0), range(2)[1]).is_none_or(|most| most <= best) {
                    continue;
                }
                if let Some(height) = m.over(&t, range(1)) {
                    best = best.max(height);
                }
            }
        }
        best - less
    }
}

impl Move {
    /// No less than what anything asks for that is in `x` along the bar and no higher than
    /// `up`. None where it does not come under the mill.
    fn most(&self, x: [f64; 2], up: f64) -> Option<f64> {
        let [from, to] = self.along;
        (x[0] <= to + self.radius && x[1] >= from - self.radius).then(|| up - self.slope * (x[0] - self.radius - from).max(0.0))
    }

    /// What a triangle asks for that is in `y` across the bar.
    fn over(&self, t: &Triangle, y: [f64; 2]) -> Option<f64> {
        let (mut low, mut high) = (y[0].max(self.across - self.radius), y[1].min(self.across + self.radius));
        if low > high {
            return None;
        }
        if y[1] - y[0] <= THIN {
            let at = self.across.clamp(y[0], y[1]);
            return (0..3).filter_map(|k| self.along_a_piece(at, t[k], t[(k + 1) % 3]).ok()).reduce(f64::max);
        }
        let asked = |y: f64| {
            let [a, b] = across_at(t, y);
            self.along_a_piece(y, a, b)
        };
        let mut best: Option<f64> = None;
        let mut take = |found: Result<f64, f64>| {
            if let Ok(height) = found {
                best = Some(best.map_or(height, |best: f64| best.max(height)));
            }
            found
        };
        take(asked(low)).ok();
        take(asked(high)).ok();
        let (mut one, mut other) = (high - (high - low) * GOLDEN, low + (high - low) * GOLDEN);
        let (mut at_one, mut at_other) = (take(asked(one)), take(asked(other)));
        for _ in 0..CLOSER {
            let to_the_other = match (at_one, at_other) {
                (Ok(one), Ok(other)) => other > one,
                (Err(one), Err(other)) => other < one,
                (Err(_), Ok(_)) => true,
                (Ok(_), Err(_)) => false,
            };
            if to_the_other {
                (low, one, at_one) = (one, other, at_other);
                other = low + (high - low) * GOLDEN;
                at_other = take(asked(other));
            } else {
                (high, other, at_other) = (other, one, at_one);
                one = high - (high - low) * GOLDEN;
                at_one = take(asked(one));
            }
        }
        best
    }

    /// What a straight piece from `a` to `b` asks for that is all at `y` across the bar; how
    /// far it is from coming under the mill where it does not.
    fn along_a_piece(&self, y: f64, a: [f64; 3], b: [f64; 3]) -> Result<f64, f64> {
        let half = ((self.radius - (y - self.across).abs()) * (self.radius + (y - self.across).abs())).max(0.0).sqrt();
        let [from, to] = self.along;
        let (a, b) = if a[0] <= b[0] { (a, b) } else { (b, a) };
        let off = (a[0] - (to + half)).max(from - half - b[0]);
        if off > 0.0 {
            return Err(off);
        }
        let asks = |x: f64, z: f64| z - self.slope * (x - half - from).max(0.0);
        let long = b[0] - a[0];
        if long <= 0.0 {
            return Ok(asks(a[0], a[2].max(b[2])));
        }
        let at = |x: f64| asks(x, if x <= a[0] { a[2] } else if x >= b[0] { b[2] } else { a[2] + (b[2] - a[2]) * ((x - a[0]) / long) });
        let (low, high) = (a[0].max(from - half), b[0].min(to + half));
        Ok(at(low).max(at(high)).max(at((from + half).clamp(low, high))))
    }
}

/// The two ends of what of a triangle is at `y`, which is within it.
fn across_at(t: &Triangle, y: f64) -> [[f64; 3]; 2] {
    let (mut low, mut high): (Option<[f64; 3]>, Option<[f64; 3]>) = (None, None);
    // Of two at one place along the bar, up an upright wall, the higher.
    let mut take = |p: [f64; 3]| {
        if low.is_none_or(|low| p[0] < low[0] || (p[0] == low[0] && p[2] > low[2])) {
            low = Some(p);
        }
        if high.is_none_or(|high| p[0] > high[0] || (p[0] == high[0] && p[2] > high[2])) {
            high = Some(p);
        }
    };
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        let (a, b) = if a[1] <= b[1] { (a, b) } else { (b, a) };
        if a[1] > y || b[1] < y {
            continue;
        }
        if a[1] == b[1] {
            take(a);
            take(b);
            continue;
        }
        let share = (y - a[1]) / (b[1] - a[1]);
        take([a[0] + (b[0] - a[0]) * share, y, a[2] + (b[2] - a[2]) * share]);
    }
    let low = low.unwrap_or(t[0]);
    [low, high.unwrap_or(low)]
}
