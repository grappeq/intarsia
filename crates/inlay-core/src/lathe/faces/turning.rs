//! The heights of a mill's tip along a way that turns the bar as it goes along it, the mill's
//! middle over the axis.
//!
//! Every piece of the way is asked outright at five places, and halved where one of them is off
//! the straight line between its ends. What is between them is not proved: measured, the line
//! was up to 0.0020 mm under it, which is why every height is lifted by [`LIFT`]. A height for all of
//! a piece at once ([`Tip::height_through`]) does not do here: it takes X as standing still, so the
//! walls of a groove as wide as the mill would turn in under it.
//!
//! The places asked are at most 0.05 mm apart, so a fin of the part thinner than that can stand
//! unseen between two of them under a sharp V.

use crate::geom::length;
use super::cutter::Cutter;
use super::tip::Tip;

/// How far a place of a piece may be off the straight line, mm.
const STRAIGHT: f64 = 0.0005;
const LIFT: f64 = 0.003;
/// How long a piece is at the most and at the least, mm over the part's skin.
const LONGEST: f64 = 0.2;
const SHORTEST: f64 = 0.002;
/// And at the most as a share of the mill's radius: so a corner that comes under the rim of a flat
/// mill between two places asked is less than a thousandth of the radius inside it.
const SHARE: f64 = 0.3;

/// Places of a way in order, each along the bar, the bar's angle in degrees, and how high the
/// tip is over the axis. Two at one place are an upright step.
pub type Turning = Vec<[f64; 3]>;

/// A place along the bar and the bar's angle there, with the height if anything is under the mill.
type Asked = ([f64; 2], Option<f64>);

struct Walk<'a> {
    tip: &'a Tip,
    cutter: &'a Cutter,
    out: Vec<Turning>,
    /// Whether the last of them goes on.
    on: bool,
}

impl Tip {
    /// How low the mill's tip may go along `way`, places along the bar with the bar's angle in
    /// degrees: straight moves from place to place, X, angle and height together, are not under
    /// [`Tip::height_of`] in between, as far as was measured, and no more than 0.01 mm over it but for a
    /// hair beside an upright step. One for each stretch in which something of the part is
    /// under the mill or its shank: where there is none, nothing is.
    pub fn heights_along(&self, cutter: &Cutter, way: &[[f64; 2]]) -> Vec<Turning> {
        let reach = self.boxes.first().map_or(0.0, |all| length(all.low[1].abs().max(all.high[1].abs()), all.low[2].abs().max(all.high[2].abs())));
        let longest = LONGEST.min(cutter.profile.radius * SHARE).max(SHORTEST);
        let mut walk = Walk { tip: self, cutter, out: Vec::new(), on: false };
        for leg in way.windows(2) {
            let [a, b] = [leg[0], leg[1]];
            let long = length(b[0] - a[0], (b[1] - a[1]).to_radians() * reach);
            let pieces = (long / longest).ceil();
            let mut from = walk.ask(a);
            for i in 1..=pieces as usize {
                let share = i as f64 / pieces;
                let to = walk.ask(if share == 1.0 { b } else { [0, 1].map(|k| a[k] + (b[k] - a[k]) * share) });
                walk.piece([from, walk.between(from, to), to], long / pieces);
                from = to;
            }
        }
        walk.out
    }
}

impl Walk<'_> {
    fn ask(&self, at: [f64; 2]) -> Asked {
        (at, self.tip.height_of(self.cutter, at[0], at[1]))
    }

    fn between(&self, a: Asked, b: Asked) -> Asked {
        self.ask([0, 1].map(|k| (a.0[k] + b.0[k]) / 2.0))
    }

    /// A piece of the way by its ends and its middle.
    fn piece(&mut self, [a, middle, b]: [Asked; 3], long: f64) {
        let (one, other) = (self.between(a, middle), self.between(middle, b));
        let all = [a, one, middle, other, b];
        let Some(highest) = all.iter().filter_map(|asked| asked.1).reduce(f64::max) else {
            self.on = false;
            return;
        };
        // How far each is over the straight line.
        let over = |z: &[f64]| [0, 1, 2, 3, 4].map(|i| z[i] - z[0] - (z[4] - z[0]) * i as f64 / 4.0);
        let ends = match all.iter().map(|asked| asked.1).collect::<Option<Vec<f64>>>() {
            Some(z) if over(&z).iter().all(|off| off.abs() <= STRAIGHT) => {
                let more = over(&z).into_iter().fold(0.0, f64::max);
                [z[0] + more, z[4] + more]
            }
            _ if long > SHORTEST => {
                self.piece([a, one, middle], long / 2.0);
                return self.piece([middle, other, b], long / 2.0);
            }
            // A step is somewhere in it: all of it is as high as its higher side.
            _ => [highest; 2],
        };
        if !std::mem::replace(&mut self.on, true) {
            self.out.push(Vec::new());
        }
        let Some(out) = self.out.last_mut() else { return };
        let [start, end] = [(a.0, ends[0]), (b.0, ends[1])].map(|([x, angle], z)| [x, angle, z + LIFT]);
        match out.last_mut() {
            Some(last) if (last[2] - start[2]).abs() <= STRAIGHT => last[2] = last[2].max(start[2]),
            _ => out.push(start),
        }
        out.push(end);
    }
}
