//! The threads drawn on a part on the 4th axis, read from its grooves into their numbers
//! ("Reading a drawn thread" of `docs/design/bar-thread-plan.md`).
//!
//! Pure: a part's triangles and what [`crate::grooves::grooves_of`] found in them go in. X
//! counts along the bar, Y to the back and Z up, from the bar's axis, all in millimetres.
//!
//! - **Where a thread lies** is a straight line, X against the angle, and not its groove's
//!   middle, which strays where the groove loses one wall before the other. The line is found by
//!   the middle where that is straight, and laid between the flanks then.
//! - **What it looks like across** is asked of the triangles rolled out flat, in X, the angle
//!   and how far out. A helix's flank is a plane there and a root is level, so that a triangle
//!   lies on them all over and not at its corners alone, however rough the file is.

use std::f64::consts::TAU;

use crate::geom::length;
use crate::grooves::{Found, Groove};
use crate::model::Triangle;
use crate::project::Hand;
use crate::screws::FLANKS;

#[cfg(test)]
pub(crate) mod tests;

/// A place of a middle is on the line within this, along the bar, mm.
const ON_LINE: f64 = 0.02;
/// How far a flank may be off its place where the line is laid between the flanks: at first, and
/// once the line is nearly right, mm.
const NEARS: [f64; 2] = [0.1, 0.02];
/// How far from [`FLANKS`] the flanks may stand, and each from half of it, degrees.
const LEANS: f64 = 1.0;
/// The heights at which the flanks are asked for, as shares of the way from root to crest.
const HEIGHTS: [f64; 3] = [0.25, 0.5, 0.75];
/// A root is level where half of it or more is as far out within this, mm.
const LEVEL: f64 = 0.01;
/// A flank is off its line where it stands further out from the middle by this, mm, and the
/// groove is not straight where a flank is so for more than this share of a turn.
const ASIDE: f64 = 0.05;
const ASIDE_FOR: f64 = 0.1;
/// Starts are alike where root, crest and width differ by no more than this, mm.
const ALIKE: f64 = 0.05;
/// Starts are evenly apart within this, along the bar, mm.
const EVEN: f64 = 0.02;
/// The leads of two pieces of one thread differ by no more than this share of them, both a turn
/// long or longer: a shorter one says its lead badly.
const SAME_LEAD: f64 = 0.15;
/// The corners of what stands square to the bar are at one place along it within this, mm.
const HAIR: f64 = 0.001;
/// Less than a turn beside a thread is a piece of it with a lead under so many of its own.
const SCRAP: f64 = 3.0;
/// Grooves that lie side by side for no more than this follow one another, mm.
const FOLLOWS: f64 = 0.1;

/// A thread as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnThread {
    /// Its grooves in [`Found::grooves`], one for each start.
    pub grooves: Vec<usize>,
    /// From one turn of a groove to its next.
    pub lead: f64,
    pub starts: u32,
    pub hand: Hand,
    /// Where along the bar the middle of one of its grooves is at the back of the bar, the first
    /// such place from `from` on. The others are a pitch apart from there. From the back up to
    /// the top, a right hand goes on towards the far end.
    pub at: f64,
    /// How thick it is at the root and at the crest, across.
    pub root: f64,
    pub crest: f64,
    /// How wide the groove is along the bar between its flanks, drawn on to the root and to the
    /// crest. Of a root that is round the flanks do not come so far: the groove is narrower there.
    pub wide_at_root: f64,
    pub wide_at_crest: f64,
    /// From where to where along the bar its grooves' middles go, all starts together. By a
    /// chamfer that is where the part is 0.05 mm thicker than the root, out from the axis.
    pub from: f64,
    pub to: f64,
}

impl DrawnThread {
    /// From one groove to the next, whichever start that is of.
    pub fn pitch(&self) -> f64 {
        self.lead / f64::from(self.starts)
    }
}

/// Why a groove is no thread that can be cut by its numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoThread {
    /// It goes along the bar by more than half the thickness from each groove to the next.
    Steep,
    /// How far its flank towards the low end leans from square to the bar, and the one towards
    /// the far end, in degrees, where they are the furthest from 30 each.
    Flanks([f64; 2]),
    /// It goes on in another groove or hollow, or lies beside one that does.
    InPieces,
    /// Its straight stretch is less than a whole turn.
    Short,
    /// Its lead or its root is not the same all along, as that of a thread on a cone.
    Changes,
    /// Another groove lies beside it that is not like it.
    Unlike,
    /// The grooves beside one another are not evenly apart.
    Uneven,
}

/// What the grooves of a part are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrawnThreads {
    pub threads: Vec<DrawnThread>,
    /// Of each groove, its thread in `threads`, or why it is none.
    pub of: Vec<Result<usize, NoThread>>,
}

/// The threads among the grooves `found` in all of a part's triangles.
pub fn threads_of(part: &[Triangle], found: &Found) -> DrawnThreads {
    let grooves = &found.grooves;
    let read = grooves.iter().enumerate().map(|(i, groove)| {
        let own: Vec<&Triangle> = part.iter().zip(&found.of).filter(|(_, of)| usize::from(**of) == i + 1).map(|(t, _)| t).collect();
        // With every groove a start of the one thread it would still be too steep.
        let out = own.iter().flat_map(|t| t.iter()).map(|p| length(p[1], p[2])).fold(0.0, f64::max);
        let line = Line::of(&groove.middle, out * grooves.len() as f64).ok_or(NoThread::Steep)?;
        let line = line.between_the_flanks(&own, groove);
        Ok((line, Across::of(&line.rolled(&own), line.turns, groove.depth)))
    });
    let read: Vec<Result<(Line, Result<Across, NoThread>), NoThread>> = read.collect();
    let line = |i: usize| read[i].as_ref().ok().map(|(line, _)| line);
    let across = |i: usize| read[i].as_ref().ok().and_then(|(_, across)| across.as_ref().ok());

    // Those with a line and flanks of a thread get their answer below.
    let of = read.iter().map(|read| match read {
        Err(why) | Ok((_, Err(why))) => Err(*why),
        Ok((_, Ok(_))) => Err(NoThread::InPieces),
    });
    let mut out = DrawnThreads { threads: Vec::new(), of: of.collect() };
    let lined = || (0..grooves.len()).filter(|i| line(*i).is_some());
    let goes_on = |i: usize, j: usize| line(i).zip(line(j)).is_some_and(|(a, b)| a.goes_on_in(b, grooves[i].width) || b.goes_on_in(a, grooves[i].width));
    let tangled = |i: usize| line(i).is_some_and(|line| found.cannot.iter().any(|c| c.from < line.to + line.lead.abs() && c.to > line.from - line.lead.abs()));
    let mut pieces = Vec::new();
    for all in together(lined().collect(), goes_on) {
        if (all.len() > 1 || tangled(all[0])) && all.iter().any(|i| across(*i).is_some()) {
            all.iter().for_each(|i| out.of[*i] = Err(NoThread::InPieces));
            pieces.extend(all);
        }
    }
    // A scrap by one of them, too short to say what it looks like, is of the same thread.
    let by = |i: usize, j: usize| line(i).zip(line(j)).is_some_and(|(a, b)| a.turns < 1.0 && a.is_by(b));
    let scraps: Vec<usize> = lined().filter(|i| !pieces.contains(i) && pieces.iter().any(|j| by(*i, *j))).collect();
    scraps.iter().for_each(|i| out.of[*i] = Err(NoThread::InPieces));
    pieces.extend(scraps);
    let beside = |i: usize, j: usize| line(i).zip(line(j)).is_some_and(|(a, b)| a.to.min(b.to) - a.from.max(b.from) > FOLLOWS);
    for all in together(lined().collect(), beside) {
        // Of a group with a piece in it, or a groove of another shape, the rest is told here.
        let sound: Vec<(usize, &Line, &Across)> = all.iter().filter(|i| !pieces.contains(*i)).filter_map(|i| Some((*i, line(*i)?, across(*i)?))).collect();
        let why = if all.iter().any(|i| pieces.contains(i)) {
            Err(NoThread::InPieces)
        } else if sound.len() < all.len() {
            Err(NoThread::Unlike)
        } else {
            thread(&sound)
        };
        let is = why.map(|thread| {
            out.threads.push(thread);
            out.threads.len() - 1
        });
        for (i, line, _) in &sound {
            // The others beside a short one are not like it.
            let short = is == Err(NoThread::Short) && line.turns >= 1.0;
            out.of[*i] = if short { Err(NoThread::Unlike) } else { is };
        }
    }
    out
}

/// The thread whose starts these grooves are, all that lie beside one another.
fn thread(all: &[(usize, &Line, &Across)]) -> Result<DrawnThread, NoThread> {
    let count = all.len() as f64;
    let mean = |of: &dyn Fn(&Line, &Across) -> f64| all.iter().map(|(_, line, across)| of(line, across)).sum::<f64>() / count;
    let [lead, root, crest] = [mean(&|line, _| line.lead), mean(&|_, across| across.root), mean(&|_, across| across.crest)];
    let (_, first, like) = all[0];
    // Half the thickness: crest is counted from the axis.
    if lead.abs() / count > crest {
        return Err(NoThread::Steep);
    }
    if all.iter().any(|(_, line, _)| line.turns < 1.0) {
        return Err(NoThread::Short);
    }
    let near = |a: f64, b: f64, by: f64| (a - b).abs() <= by;
    let is_like = |line: &Line, across: &Across| {
        near(across.root, like.root, ALIKE) && near(across.crest, like.crest, ALIKE)
            && (0..2).all(|k| near(across.wide[k], like.wide[k], ALIKE))
            && near(line.from, first.from, lead.abs()) && near(line.to, first.to, lead.abs())
    };
    if !all.iter().all(|(_, line, across)| is_like(line, across)) {
        return Err(NoThread::Unlike);
    }
    let from = all.iter().map(|(_, line, _)| line.from).fold(f64::INFINITY, f64::min);
    let to = all.iter().map(|(_, line, _)| line.to).fold(f64::NEG_INFINITY, f64::max);
    // How many starts each is on from the first, and how far it is off that place, along the bar.
    let apart = |line: &Line, x: f64| {
        let on = (line.angle(x) - first.angle(x)) / TAU * count;
        (on.round(), (on - on.round()) / count * lead)
    };
    let mut places: Vec<f64> = all.iter().map(|(_, line, _)| apart(line, from).0.rem_euclid(count)).collect();
    places.sort_by(f64::total_cmp);
    places.dedup();
    let is_even = |line: &Line| near(apart(line, from).1, 0.0, EVEN) && near(apart(line, to).1, 0.0, EVEN) && apart(line, from).0 == apart(line, to).0;
    if places.len() < all.len() || !all.iter().all(|(_, line, _)| is_even(line)) {
        return Err(NoThread::Uneven);
    }
    let half = (from + to) / 2.0;
    let angle = first.angle(half) + mean(&|line, _| apart(line, half).1 / lead * TAU);
    let (at, pitch) = (half - lead * angle / TAU, lead.abs() / count);
    Ok(DrawnThread {
        grooves: all.iter().map(|(i, _, _)| *i).collect(),
        lead: lead.abs(),
        starts: all.len() as u32,
        hand: if lead > 0.0 { Hand::Right } else { Hand::Left },
        at: from + (at - from).rem_euclid(pitch),
        root: 2.0 * root,
        crest: 2.0 * crest,
        wide_at_root: mean(&|_, across| across.wide[0]),
        wide_at_crest: mean(&|_, across| across.wide[1]),
        from,
        to,
    })
}

/// The groups that the given grooves make, where any two that are `tied` are in one.
fn together(mut left: Vec<usize>, tied: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    while !left.is_empty() {
        let mut all = vec![left.remove(0)];
        let mut k = 0;
        while k < all.len() {
            let (with, without) = left.into_iter().partition(|i| tied(all[k], *i));
            left = without;
            all.extend::<Vec<usize>>(with);
            k += 1;
        }
        all.sort_unstable();
        out.push(all);
    }
    out
}

/// The straight line a groove follows.
#[derive(Debug, Clone, Copy)]
struct Line {
    /// Where it is at the angle 0, at the back.
    at: f64,
    /// Along the bar for each turn from the back up to the top, under 0 for a left hand.
    lead: f64,
    /// How many turns of the middle lie on it.
    turns: f64,
    /// Where the groove's middle begins and ends along the bar.
    from: f64,
    to: f64,
}

impl Line {
    /// Through all of a middle that is within [`ON_LINE`] of a straight line over a turn of it, the
    /// turn that the most goes on straight from. None where that turn takes more than `most` along
    /// the bar.
    fn of(middle: &[[f64; 2]], most: f64) -> Option<Line> {
        let [from, to] = [middle.first()?, middle.last()?];
        let through = |a: &[f64; 2], b: &[f64; 2]| {
            let lead = (b[0] - a[0]) / (b[1] - a[1]) * TAU;
            Line { at: a[0] - lead * a[1] / TAU, lead, turns: 0.0, from: from[0], to: to[0] }.with_turns(middle)
        };
        // The pieces a middle is kept in may be short, and none of them is as straight as the whole.
        let turn = (to[1] - from[1]).abs().min(TAU);
        let lines = middle.iter().enumerate().filter_map(|(i, a)| Some(through(a, middle[i..].iter().find(|b| (b[1] - a[1]).abs() >= turn)?)));
        let line = lines.max_by(|a, b| a.turns.total_cmp(&b.turns)).filter(|line| line.lead.abs() <= most)?;
        // Least squares over all of each piece and not over its ends: a middle has few points where
        // it is straight and many where it is not.
        let on: Vec<&[[f64; 2]]> = line.on(middle).collect();
        if on.is_empty() {
            return Some(line);
        }
        let turns: f64 = on.iter().map(|w| turned(w)).sum();
        let mean = |k: usize| on.iter().map(|w| turned(w) * (w[0][k] + w[1][k]) / 2.0).sum::<f64>() / turns;
        let [x, angle] = [mean(0), mean(1)];
        let both = |k: usize| on.iter().map(|w| {
            let [[a, b], [c, d]] = [0, 1].map(|end| [w[end][k] - [x, angle][k], w[end][1] - angle]);
            turned(w) * (2.0 * a * b + 2.0 * c * d + a * d + b * c) / 6.0
        }).sum::<f64>();
        let lead = both(0) / both(1) * TAU;
        Some(Line { at: x - lead * angle / TAU, lead, ..line }.with_turns(middle))
    }

    /// The pieces of a middle that lie on it.
    fn on<'m>(&self, middle: &'m [[f64; 2]]) -> impl Iterator<Item = &'m [[f64; 2]]> {
        let Line { at, lead, .. } = *self;
        middle.windows(2).filter(move |w| w.iter().all(|p| (p[0] - at - lead * p[1] / TAU).abs() <= ON_LINE))
    }

    fn with_turns(self, middle: &[[f64; 2]]) -> Line {
        Line { turns: self.on(middle).map(turned).sum::<f64>() / TAU, ..self }
    }

    /// The same laid in the middle between the groove's flanks, half the way up them, all along. A
    /// middle strays by some hundredths of a millimetre over most of a short thread with a chamfer
    /// at each end: too much for its lead.
    fn between_the_flanks(self, own: &[&Triangle], groove: &Groove) -> Line {
        let mut line = self;
        for near in NEARS {
            let rolled = line.rolled(own);
            let Some(root) = root(&rolled) else { return self };
            // How far off its place each flank is and how far round, both from their means.
            let (mut places, mut both, mut square) = (Vec::new(), 0.0, 0.0);
            for way in [-1.0, 1.0] {
                let mut flank = flank(&rolled, way, root + groove.depth / 2.0);
                let Some(wide) = middling(flank.iter().map(|p| [p[0], p[2]])) else { return self };
                flank.retain(|p| (p[0] - wide).abs() <= near);
                let all: f64 = flank.iter().map(|p| p[2]).sum();
                let [off, angle] = [0, 1].map(|k| flank.iter().map(|p| p[k] * p[2]).sum::<f64>() / all);
                both += flank.iter().map(|p| way * (p[0] - off) * (p[1] - angle) * p[2]).sum::<f64>();
                square += flank.iter().map(|p| (p[1] - angle).powi(2) * p[2]).sum::<f64>();
                places.push([way * off, angle]);
            }
            let askew = both / square;
            let aside = places.iter().map(|[off, angle]| off - askew * angle).sum::<f64>() / 2.0;
            line = Line { at: line.at + aside, lead: line.lead + askew * TAU, ..line };
        }
        if line.lead.is_finite() && line.at.is_finite() { line.with_turns(&groove.middle) } else { self }
    }

    /// The groove's triangles, of each corner how far along the bar it is from the line, how far
    /// round the bar on along that, and how far out from the axis.
    fn rolled(&self, own: &[&Triangle]) -> Vec<[[f64; 3]; 3]> {
        // What stands square to the bar, as where the groove ends in it, is no flank, and is one with
        // the ends of the other starts.
        let upright = |t: &Triangle| t.iter().all(|p| (p[0] - t[0][0]).abs() < HAIR);
        own.iter().filter(|t| !upright(t)).map(|t| {
            let near = t[0][2].atan2(t[0][1]);
            let angles = t.map(|p| near + turned_by(p[2].atan2(p[1]) - near));
            let [x, angle] = [t.map(|p| p[0]), angles].map(|of| of.iter().sum::<f64>() / 3.0);
            // All three from the turn of the line that the triangle's middle is nearest to.
            let turns = ((x - self.at) / self.lead - angle / TAU).round();
            [0, 1, 2].map(|k| {
                let angle = angles[k] + turns * TAU;
                [t[k][0] - self.at - self.lead * angle / TAU, angle, length(t[k][1], t[k][2])]
            })
        }).collect()
    }

    fn angle(&self, x: f64) -> f64 {
        (x - self.at) / self.lead * TAU
    }

    /// Whether another groove is of the same one: it begins within a turn of where this one ends, on
    /// the same line. The one with more turns says where that is, for a piece at an end of a
    /// thread may lie askew, and is on it by its middle. Less than a turn beside a whole one has
    /// no line to hold it to.
    fn goes_on_in(&self, next: &Line, width: f64) -> bool {
        let (long, short) = if self.turns < next.turns { (next, self) } else { (self, next) };
        if long.turns >= 1.0 && short.turns < 1.0 {
            return short.is_by(long) && (0.0..SCRAP).contains(&(short.lead / long.lead));
        }
        let half = (short.from + short.to) / 2.0;
        next.from > self.to - FOLLOWS && next.from < self.to + long.lead.abs()
            && (short.turns < 1.0 || (long.lead - short.lead).abs() < SAME_LEAD * long.lead.abs())
            && (turned_by(long.angle(half) - short.angle(half)) / TAU * long.lead).abs() < width / 4.0
    }

    /// Whether it lies within a turn of another along the bar, or beside it.
    fn is_by(&self, other: &Line) -> bool {
        self.from < other.to + other.lead.abs() && self.to > other.from - other.lead.abs()
    }
}

/// A groove cut across along the bar, how far out counted from the axis.
#[derive(Debug)]
struct Across {
    root: f64,
    crest: f64,
    /// At the root and at the crest.
    wide: [f64; 2],
}

impl Across {
    /// Of the groove's triangles as [`Line::rolled`] has them, with so many turns on the line.
    fn of(rolled: &[[[f64; 3]; 3]], turns: f64, depth: f64) -> Result<Across, NoThread> {
        let root = root(rolled).ok_or(NoThread::Changes)?;
        // What is shorter than a turn is no thread, whether it changes or not.
        let long = turns >= 1.0;
        let floor = floor(rolled);
        let share = |of: &[[f64; 2]], is: &dyn Fn(f64) -> bool| of.iter().filter(|[v, _]| is(*v)).map(|[_, round]| round).sum::<f64>();
        if long && share(&floor, &|out| (out - root).abs() <= LEVEL) < share(&floor, &|_| true) / 2.0 {
            return Err(NoThread::Changes);
        }
        let mut wide = [[0.0; 3]; 2];
        for (side, way) in [-1.0, 1.0].into_iter().enumerate() {
            for (k, height) in HEIGHTS.into_iter().enumerate() {
                let flank: Vec<[f64; 2]> = flank(rolled, way, root + height * depth).iter().map(|p| [p[0], p[2]]).collect();
                wide[side][k] = middling(flank.iter().copied()).ok_or(NoThread::Changes)?;
                if long && share(&flank, &|off| off > wide[side][k] + ASIDE) > ASIDE_FOR * TAU {
                    return Err(NoThread::Changes);
                }
            }
        }
        let leans = [0, 1].map(|k| wide.map(|wide| ((wide[k + 1] - wide[k]) / ((HEIGHTS[k + 1] - HEIGHTS[k]) * depth)).atan().to_degrees()));
        let off = |[low, high]: [f64; 2]| (low - FLANKS / 2.0).abs().max((high - FLANKS / 2.0).abs()).max((low + high - FLANKS).abs());
        let worst = if off(leans[0]) > off(leans[1]) { leans[0] } else { leans[1] };
        if off(worst) > LEANS {
            return Err(NoThread::Flanks(worst));
        }
        let [low, high] = [0, 2].map(|k| wide[0][k] + wide[1][k]);
        let wide = [0.0, 1.0].map(|height| (low + (high - low) * (height - HEIGHTS[0]) / (HEIGHTS[2] - HEIGHTS[0])).max(0.0));
        Ok(Across { root, crest: root + depth, wide })
    }
}

/// How far round the bar a piece of a middle goes.
fn turned(piece: &[[f64; 2]]) -> f64 {
    (piece[1][1] - piece[0][1]).abs()
}

/// How far out the groove is on its line, and how far round that goes.
fn floor(rolled: &[[[f64; 3]; 3]]) -> Vec<[f64; 2]> {
    rolled.iter().filter_map(|t| cut(t, 0, 0.0)).map(|(p, round)| [p[2], round]).collect()
}

fn root(rolled: &[[[f64; 3]; 3]]) -> Option<f64> {
    middling(floor(rolled).into_iter())
}

/// A flank so far `out` from the axis, the one towards the far end for `way` 1: how far along the
/// bar it is from the line, where round the bar, and how far round that goes.
fn flank(rolled: &[[[f64; 3]; 3]], way: f64, out: f64) -> Vec<[f64; 3]> {
    rolled.iter().filter_map(|t| cut(t, 2, out)).map(|(p, round)| [way * p[0], p[1], round]).filter(|p| p[0] > 0.0).collect()
}

/// An angle less the whole turns nearest to it.
fn turned_by(angle: f64) -> f64 {
    angle - TAU * (angle / TAU).round()
}

/// Where a triangle crosses a value of one of its numbers: the middle of the piece in it, and how
/// far round the bar that goes.
fn cut(t: &[[f64; 3]; 3], k: usize, at: f64) -> Option<([f64; 3], f64)> {
    let mut ends = (0..3).map(|i| [t[i], t[(i + 1) % 3]]).filter(|[p, q]| (p[k] > at) != (q[k] > at)).map(|[p, q]| {
        let share = (at - p[k]) / (q[k] - p[k]);
        [0, 1, 2].map(|i| p[i] + share * (q[i] - p[i]))
    });
    let [a, b] = [ends.next()?, ends.next()?];
    Some(([0, 1, 2].map(|i| (a[i] + b[i]) / 2.0), (a[1] - b[1]).abs()))
}

/// The value that half of all the way round has less of: each with how far round it goes.
fn middling(values: impl Iterator<Item = [f64; 2]>) -> Option<f64> {
    let mut values: Vec<[f64; 2]> = values.collect();
    values.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let half = values.iter().map(|[_, round]| round).sum::<f64>() / 2.0;
    let mut sum = 0.0;
    values.iter().find(|[_, round]| { sum += round; sum >= half }).map(|[value, _]| *value)
}
