//! The path of a mill over a bar that turns under it (8b of
//! `docs/design/turning-plan.md`): where it stands, which way the bar turns and
//! how fast. The steps that turn the bar in their cuts are made of its moves.
//!
//! - **Places are from the axis**: X along the bar from its low end, the height
//!   of the tip over the axis. They are kept as the file says them, to the
//!   thousandth, a height never under the one asked for.
//! - **The mill stands beside the axis towards the back**, at plus Y, and the
//!   bar's angle counts down: its top goes to the back, to the mill. Going along
//!   the bar towards the chuck the mill then climbs. Onto the axis it goes to
//!   square up a corner, and from there it comes back to the same side.
//! - **The bar turns so fast** that the material furthest out in a cut goes at the
//!   row's feed, and never faster than the axis can.
//! - **A rapid is made over the bar alone**, clear of the circle it sweeps. All that
//!   goes down from there is a cut.
//! - **Or it stands still in every cut**, and turns with the mill at the height of travel
//!   ([`TurnedPath::face`]): then the mill is wherever across the bar it is put
//!   ([`TurnedPath::across`]), and cuts straight ([`TurnedPath::cut`]).
//! - **Or it rocks to and fro** within one turn, the mill going across it meanwhile
//!   ([`TurnedPath::sweep`]). What the two come to together is no faster than the row's feed
//!   either ([`Under`]).

use crate::axis::{against_material, module_of, Angle, InFile};
use crate::geom::length;
use crate::project::{Project, Setup};
use crate::toolpath::{Move, PathBuilder, P3};
use crate::tools::{CuttingSettings, Tool};

/// How much of the axis's own speed a cut asks for at the most: a file says a
/// time to four digits, and none of them is to ask for more than there is.
const OF_THE_RATE: f64 = 0.999;

/// How the cut goes that is the slowest against its row's feed.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Slowest {
    /// How fast the material furthest out in it goes, as a share of the feed.
    pub(super) share: f64,
    /// The same, mm a minute.
    pub(super) speed: f64,
    /// The feed's own, and the mill's name.
    pub(super) feed: f64,
    pub(super) tool: String,
    /// Whether a cut nearer the axis than the mill's radius went slower, which is not
    /// counted: the axis turns no faster there, and the cut takes next to nothing.
    pub(super) but_the_axis: bool,
}

/// The mill in the spindle.
struct Mill {
    name: String,
    /// How far beside the axis its middle stands, as the file says it.
    off: f64,
    radius: f64,
    feed: f64,
    plunge: f64,
}

pub(super) struct TurnedPath {
    path: PathBuilder,
    zero: P3,
    /// The number the file says for the angle the step begins at, and what a
    /// whole turn of a cut adds to it.
    start: f64,
    turn: f64,
    /// The fastest a cut turns the bar, degrees a minute.
    rate: f64,
    /// As low as a rapid comes over the bar.
    clear: f64,
    mill: Option<Mill>,
    /// How far beside the axis the mill's middle is, or is to be when it next goes
    /// over the bar.
    beside: f64,
    /// Where the tip is: along the bar, and over the axis.
    at: [f64; 2],
    /// Of the cuts whose material reaches as far from the axis as the mill's radius,
    /// and of the others.
    slowest: [Option<Slowest>; 2],
    /// The minutes of the cuts made past this place along the bar.
    past: (f64, f64),
}

/// To the thousandth, as a file says it.
pub(super) fn thousandth(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0 + 0.0
}

/// The same, and never less.
pub(super) fn thousandth_up(value: f64) -> f64 {
    (value * 1000.0 - 1e-6).ceil() / 1000.0 + 0.0
}

/// What of the bar is under a mill on its way: from where to where across it, no lower than the
/// tip and no further from the axis than the material that is cut.
struct Under {
    across: [f64; 2],
    low: f64,
    furthest: f64,
}

impl Under {
    /// The furthest any of it goes against the mill while that goes `way` and the bar turns by
    /// `turned`, plus as [`crate::lathe::faces::Turned`] has it: what is up then goes to the front.
    ///
    /// A place goes `turned` times as far as it is from the axis, square to the way out to it. With
    /// the mill's own way that is the longest at one of the corners of what is under the mill, or
    /// on its round side where the two go straight against one another.
    fn longest(&self, [along, across, up]: P3, turned: f64) -> f64 {
        let Under { across: [front, back], low, furthest } = *self;
        let round = |y: f64| (furthest * furthest - y * y).max(0.0).sqrt();
        let mut places = vec![[front, low], [back, low], [front, round(front)], [back, round(back)]];
        // With the tip under the axis the material goes round below that too.
        places.extend([[front, -round(front)], [back, -round(back)]]);
        places.extend([-round(low), round(low)].map(|y| [y.clamp(front, back), low]));
        let own = length(across, up);
        if own > 0.0 {
            let out = furthest * turned.signum() / own;
            places.push([-up * out, across * out]);
        }
        let there = places.into_iter().filter(|[y, z]| (front..=back).contains(y) && *z >= low && length(*y, *z) <= furthest + 1e-9);
        there.map(|[y, z]| length(length(along, across + turned * z), up - turned * y)).fold(0.0, f64::max)
    }
}

impl TurnedPath {
    /// Of a step cut from the bar at `angle`, the file's zero at `zero` in the
    /// step's frame. The minutes past `past` along the bar are counted.
    pub(super) fn new(project: &Project, setup: Setup, file: &InFile, zero: P3, angle: Angle, past: f64) -> TurnedPath {
        let travel = file.travel(setup.safe_height);
        TurnedPath {
            path: PathBuilder::new(travel + zero[2]),
            zero,
            start: file.said(angle),
            turn: -360.0 * f64::from(module_of(project).a_sign),
            rate: file.turn_rate() * OF_THE_RATE,
            clear: thousandth_up(file.sweeps() + setup.plunge_clearance.max(0.0)).min(travel),
            mill: None,
            beside: 0.0,
            at: [0.0, travel],
            slowest: [None, None],
            past: (past, 0.0),
        }
    }

    /// Puts `tool` in, to stand `off` beside the axis, and turns the bar to the
    /// step's angle.
    pub(super) fn start(&mut self, number: u32, tool: &Tool, cutting: &CuttingSettings, off: f64) {
        let off = thousandth_up(off);
        self.path.start_tool(number, cutting.rpm);
        self.path.turn_to(self.start);
        self.mill = Some(Mill { name: tool.name.clone(), off, radius: tool.diameter / 2.0, feed: cutting.feed, plunge: cutting.plunge });
        self.beside = off;
    }

    /// Puts `tool` in with the bar turned to `degrees`, and not to the step's angle.
    pub(super) fn start_at(&mut self, number: u32, tool: &Tool, cutting: &CuttingSettings, degrees: f64) {
        self.path.start_tool(number, cutting.rpm);
        self.path.turn_to(self.said(degrees));
        self.mill = Some(Mill { name: tool.name.clone(), off: 0.0, radius: tool.diameter / 2.0, feed: cutting.feed, plunge: cutting.plunge });
        self.beside = 0.0;
    }

    /// The number the file says for the bar turned to `degrees`, which are to the
    /// thousandth and no more than one turn either way.
    fn said(&self, degrees: f64) -> f64 {
        thousandth(-self.turn / 360.0 * degrees)
    }

    /// Lifts the mill to the height of travel and turns the bar to `degrees` there.
    pub(super) fn face(&mut self, degrees: f64) {
        let a = self.said(degrees);
        if self.path.angle() != Some(a) {
            self.path.turn_to(a);
            self.at[1] = self.clear;
        }
    }

    /// Has the mill's middle stand so far across the bar, plus to the back, from the next
    /// [`TurnedPath::over`] on.
    pub(super) fn across(&mut self, across: f64) {
        self.beside = thousandth(across);
    }

    /// Straight to a place with the bar standing, through material: at the row's feed, and
    /// never faster down than its plunge.
    pub(super) fn cut(&mut self, x: f64, height: f64) {
        let to = [thousandth(x), thousandth_up(height)];
        let (way, down) = (length(to[0] - self.at[0], to[1] - self.at[1]), self.at[1] - to[1]);
        let mill = self.mill();
        let feed = if down > 0.0 { mill.feed.min(mill.plunge * way / down) } else { mill.feed };
        self.path.feed_to(self.place(to), feed);
        self.at = to;
    }

    /// The angle the bar is turned to, as [`TurnedPath::face`] counts it.
    pub(super) fn turned(&self) -> f64 {
        thousandth(self.path.angle().unwrap_or(self.start) / (-self.turn / 360.0))
    }

    /// Where the tip is along the bar.
    pub(super) fn along(&self) -> f64 {
        self.at[0]
    }

    /// Has the mill stand with its middle over the axis from the next
    /// [`TurnedPath::over`] on, or beside it again.
    pub(super) fn onto_the_axis(&mut self, onto: bool) {
        self.beside = if onto { 0.0 } else { self.mill().off };
    }

    fn mill(&self) -> &Mill {
        self.mill.as_ref().expect("a cut before a mill was put in")
    }

    /// The tip's place in the numbers of the step's frame.
    fn place(&self, [x, z]: [f64; 2]) -> P3 {
        [x, self.beside + self.zero[1], z + self.zero[2]]
    }

    /// How high over the axis the tip is.
    pub(super) fn height(&self) -> f64 {
        self.at[1]
    }

    /// Over the bar at `x`, at the height of travel, and down to just over the
    /// circle the bar sweeps.
    pub(super) fn over(&mut self, x: f64) {
        self.at = [thousandth(x), self.clear];
        let to = self.place(self.at);
        self.path.rapid_to([to[0], to[1]], to[2]);
    }

    /// Straight to a place with the bar standing: through what is cut already or
    /// where there is no bar.
    pub(super) fn straight(&mut self, x: f64, height: f64) {
        let to = [thousandth(x), thousandth_up(height)];
        let feed = if to[1] < self.at[1] { self.mill().plunge } else { self.mill().feed };
        let minutes = length(to[0] - self.at[0], to[1] - self.at[1]) / feed;
        self.count(to, minutes);
        self.path.feed_to(self.place(to), feed);
        self.at = to;
    }

    /// To a place while the bar turns `turns` times. `furthest` is how far out
    /// from the axis the material reaches that is cut on the way; None where none
    /// is.
    pub(super) fn turn(&mut self, x: f64, height: f64, turns: f64, furthest: Option<f64>) {
        self.turn_across(x, height, self.beside, turns, furthest);
    }

    /// Onto the axis where the mill stands beside it, over one turn of the bar; one
    /// turn more there; and back beside it with the bar standing, over what is cut.
    /// The material it cuts reaches `furthest` from the axis.
    pub(super) fn slide(&mut self, furthest: Option<f64>) {
        let [x, height] = self.at;
        self.turn_across(x, height, 0.0, 1.0, furthest);
        self.turn(x, height, 1.0, furthest);
        let (off, feed) = (self.mill().off, self.mill().feed);
        self.count(self.at, off / feed);
        self.beside = off;
        self.path.feed_to(self.place(self.at), feed);
    }

    /// To a place while the bar turns to `degrees`, as [`TurnedPath::face`] counts them, and the
    /// mill's middle goes to `across` the bar, plus to the back. `furthest` is how far out from
    /// the axis the material reaches that is cut on the way, and `counts` whether the cut is one
    /// by which the slowest is told.
    pub(super) fn sweep(&mut self, x: f64, height: f64, across: f64, degrees: f64, furthest: f64, counts: bool) {
        let (across, a) = (thousandth(across), self.said(degrees));
        let to = [thousandth(x), thousandth_up(height)];
        let way = [to[0] - self.at[0], across - self.beside, to[1] - self.at[1]];
        let turned = self.path.angle().map_or(0.0, |from| (a - from) / (-self.turn / 360.0)).to_radians();
        let under = Under { across: [self.beside.min(across) - self.mill().radius, self.beside.max(across) + self.mill().radius], low: to[1].min(self.at[1]), furthest };
        let least = under.longest(way, turned) / self.mill().feed;
        self.turn_to(x, height, across, a, counts.then_some(furthest), least);
    }

    /// As [`TurnedPath::turn`], the mill's middle going to `beside` the axis.
    fn turn_across(&mut self, x: f64, height: f64, beside: f64, turns: f64, furthest: Option<f64>) {
        let Some(from) = self.path.angle() else { return };
        self.turn_to(x, height, beside, thousandth(from + self.turn * turns), furthest, 0.0);
    }

    /// The same, the bar turning to where the file says `a`, in no less than `least` minutes.
    fn turn_to(&mut self, x: f64, height: f64, beside: f64, a: f64, furthest: Option<f64>, least: f64) {
        let to = [thousandth(x), thousandth_up(height)];
        let Some(from) = self.path.angle() else { return };
        let degrees = (a - from).abs();
        let (feed, plunge) = (self.mill().feed, self.mill().plunge);
        let round = furthest.unwrap_or(to[1].max(self.at[1])).max(1e-3) * std::f64::consts::TAU;
        let rate = self.rate.min(feed / round * 360.0);
        let down = (self.at[1] - to[1]).max(0.0);
        let way = length(length(to[0] - self.at[0], to[1] - self.at[1]), beside - self.beside);
        let minutes = (degrees / rate).max(down / plunge).max(way / feed).max(least);
        if minutes <= 0.0 {
            return;
        }
        if let Some(furthest) = furthest {
            // Where the mill's own way adds to it, by what the two come to.
            let speed = (degrees / 360.0 * round).max(least * feed) / minutes;
            let kept = usize::from(furthest < self.mill().radius);
            if self.slowest[kept].as_ref().is_none_or(|slowest| speed / feed < slowest.share) {
                self.slowest[kept] = Some(Slowest { share: speed / feed, speed, feed, tool: self.mill().name.clone(), but_the_axis: false });
            }
        }
        self.count(to, minutes);
        let long = against_material([self.at[0], self.beside, self.at[1]], [to[0], beside, to[1]], [from, a]);
        self.beside = beside;
        self.path.feed_turn_to(self.place(to), a, long / minutes);
        self.at = to;
    }

    fn count(&mut self, to: [f64; 2], minutes: f64) {
        if to[0].min(self.at[0]) >= self.past.0 {
            self.past.1 += minutes;
        }
    }

    /// Up to the height of travel, where the whole turns are called off.
    pub(super) fn up(&mut self) {
        self.path.unwind();
        self.at[1] = self.clear;
    }

    /// The minutes so far of the cuts past the place asked.
    pub(super) fn past(&self) -> f64 {
        self.past.1
    }

    /// The moves, and the cut that went the slowest against its feed: of those next to
    /// the axis only where there is no other.
    pub(super) fn finish(self) -> (Vec<Move>, Option<Slowest>) {
        let [counted, near] = self.slowest;
        let slower = counted.as_ref().zip(near.as_ref()).is_some_and(|(counted, near)| near.share < counted.share);
        let slowest = counted.map(|counted| Slowest { but_the_axis: slower, ..counted }).or(near);
        (self.path.finish(), slowest)
    }
}

#[cfg(test)]
mod tests;
