//! The places a flat end mill is taken at while the bar turns under it, all taken from
//! the round stock at once: each line of the bar one time as it comes round, in place
//! of every line under the tool at every place.
//!
//! **It leaves what the places one after another leave** ([`Cutting::stamp`]), to the
//! bit: the numbers, the gaps, and whether any material went. No cut is reckoned with
//! that is not at one of the places. It is only found out which of them settles a line.
//!
//! **No line knows of another**, so each may be taken through all the places by itself.
//! At a place where the line leans by `t` from upright, the tool with its underside `z`
//! over the axis and `g` between the axis and its nearer side there, the line is in the
//! tool from `max(z / cos t, g / sin t)` out ([`Body::held`]).
//!
//! **That goes down to one lowest place and up again** as the bar turns past, also
//! where the tool goes along or down meanwhile, as long as that is slow
//! ([`Turning::of`], [`Turning::level`]):
//!
//! - `z / cos t` bends upwards by its logarithm where `z` changes by less than itself
//!   for each radian, so it has one lowest place. It is held to half of that.
//! - `g / sin t` falls while it is the greater of the two, where `g` changes by less than
//!   `z` a radian, held to nine tenths of that; and once it is the lesser it stays so.
//!
//! With the tip at the axis itself the first is 0 all the way, and the second goes down to
//! where the line is level: its logarithm bends upwards where `g` changes by less than
//! itself a radian, for it bends upwards alone as the tool goes along
//! ([`evenly_at_the_axis`]).
//!
//! So the lowest place is found by going down from a guess at it, and what is past a
//! place that is higher than it is higher still. Where the tool is so narrow over the
//! line that `g` changes faster, and where `g` is next to nothing, every place is asked, but
//! for sixteen at a time that a bound says find nothing ([`Turning::none_nearer`]).
//!
//! **What the lowest place settles.** Where the tool reaches past the line's end there,
//! the line ends there, and no gap is left that the places before it made. Any other
//! line is taken through the places that find it in the tool, one after another
//! ([`Turning::step`]): so is each until some material is known to be taken.

use super::body::{Beside, Ray};
use super::cutting::Gaps;
use super::furthest::{Furthest, SIDE};
use super::{out, Around, Body};
use crate::geom::length;
use crate::toolpath::P3;

/// Fewer places than this are taken one by one.
const FEW: usize = 24;
/// More than the last digits of how far out a line is come to, mm.
const DIGITS: f64 = 1e-10;
/// A side of the tool nearer to over the axis than this is asked at every place, mm.
const BESIDE: f64 = 1e-6;
/// See [`evenly_at_the_axis`]: the sine of the angle whose cosine is the golden section.
const MOST_SLOWLY: f64 = 0.786_151_377_757_423_3;

/// How the tool lies over the lines at one place along the bar, for a stretch of places.
#[derive(Clone, Copy, PartialEq)]
enum Lies {
    /// On both sides of the axis: its underside alone counts.
    Over,
    /// On one side of the axis.
    Beside,
    /// At its very edge.
    Edge,
    /// With a side of it right over the axis, or so near it that it changes fast.
    Any,
}

/// The places from one up to another, by their numbers.
#[derive(Clone, Copy)]
struct Stretch {
    from: usize,
    to: usize,
    lies: Lies,
}

/// Where a line is in the tool the furthest in, over a stretch of places.
#[derive(Clone, Copy)]
struct Lowest {
    at: usize,
    /// From where to where along it.
    lo: f64,
    hi: f64,
}

const NOWHERE: Lowest = Lowest { at: 0, lo: f64::INFINITY, hi: 0.0 };

/// Between where the tool's middle is along the bar while lines are near it, and the
/// lowest its tip is meanwhile.
struct Near {
    /// At which places they are.
    places: (usize, usize),
    along: [f64; 2],
    low: f64,
}

/// The lines at one place along the bar.
struct Column {
    i: usize,
    /// Where the lines' middle is, mm along the bar.
    middle: f64,
    /// Which of the stretches, in order.
    stretches: std::ops::Range<usize>,
    /// Nothing nearer to the axis than this is cut here.
    reach: f64,
}

/// The lines of one row at the places asked so far.
struct Rays {
    of: [f64; 2],
    all: Vec<Option<Ray>>,
    known: Vec<usize>,
}

impl Rays {
    fn turn_to(&mut self, direction: [f64; 2]) {
        self.of = direction;
        for k in self.known.drain(..) {
            self.all[k] = None;
        }
    }
}

/// The places of a move, or of a part of one, over a bar that turns.
pub(super) struct Turning<'a> {
    body: &'a Body,
    places: &'a [(P3, f64)],
    /// The sine and cosine of the bar's angle at each.
    angles: Vec<[f64; 2]>,
    sweeps: f64,
    /// How far across the tool's middle is, the same at each.
    y: f64,
    /// From one place to the next: degrees the bar turns, radians a line leans further
    /// to the back, and how far the tool goes up and along, mm.
    turns: f64,
    leans: f64,
    climbs: f64,
    /// The lowest the tip is.
    lowest: f64,
    /// Further from upright than this no line is in the tool, degrees.
    widest: f64,
    /// From how far to how far along from the tool's middle its side changes slowly
    /// enough. Nowhere where the first is past the second.
    evenly: [f64; 2],
    /// Nearer to the axis than this no line is cut past there.
    edge: f64,
}

impl<'a> Turning<'a> {
    /// None where they are to be taken one by one: few of them, any but a flat end mill,
    /// a bar that stands or hardly turns, a tool that goes across, one past the axis or
    /// next to it, one at the axis that is neither over it nor beside it, or one that
    /// goes up or down by more than half its height over the axis for each radian.
    pub(super) fn of(body: &'a Body, places: &'a [(P3, f64)], sweeps: f64) -> Option<Turning<'a>> {
        let ((first, turned), (last, ends)) = (*places.first()?, *places.last()?);
        let ways = (places.len() - 1) as f64;
        if places.len() < FEW || !body.is_flat() || first[1] != last[1] {
            return None;
        }
        let turns = (ends - turned) / ways;
        let leans = -turns.to_radians();
        let [goes, climbs] = [0, 2].map(|k| (last[k] - first[k]) / ways);
        let lowest = first[2].min(last[2]);
        let slow = leans.abs() * lowest;
        let radius = body.radius();
        let aside = first[1].abs();
        let at_the_axis = lowest == 0.0 && climbs == 0.0 && (aside == 0.0 || aside >= 0.9 * radius);
        if leans.abs() < 1e-5 || leans.abs() > 0.2 || lowest <= 1e-5 * sweeps && !at_the_axis || lowest >= sweeps || climbs.abs() > 0.5 * slow {
            return None;
        }
        // The side changes by off / half of what the tool goes along.
        let evenly = if at_the_axis {
            evenly_at_the_axis(radius, aside, goes.abs() / (0.85 * leans.abs()))
        } else {
            [0.0, if goes == 0.0 { radius } else { radius / (1.0 + (goes / (0.9 * slow)).powi(2)).sqrt() }]
        };
        let angles = places.iter().map(|(_, turned)| turned.rem_euclid(360.0).to_radians().sin_cos().into()).collect();
        let widest = (lowest / sweeps).acos().to_degrees() + 1e-4;
        let begins = evenly[1];
        let edge = length(lowest, (aside - (radius * radius - begins * begins).max(0.0).sqrt()).max(0.0)) - DIGITS;
        Some(Turning { body, places, angles, sweeps, y: first[1], turns, leans, climbs, lowest, widest, evenly, edge })
    }

    /// Takes them all from the stock. Says whether any material went, as `taken` says
    /// of what was taken before.
    pub(super) fn take(&self, stock: &mut Around, gaps: &mut Gaps, furthest: &mut Furthest, mut taken: bool) -> bool {
        let (columns, stretches) = self.columns(stock);
        if columns.is_empty() {
            return taken;
        }
        let nx = stock.map.nx;
        let mut rays = Rays { of: [0.0; 2], all: (0..self.places.len()).map(|_| None).collect(), known: Vec::new() };
        let (mut found, mut spans) = (Vec::<(Stretch, Lowest)>::new(), Vec::new());
        for row in 0..stock.rows() {
            let direction = stock.direction(row);
            for upright in self.uprights(direction) {
                let within = self.leaning(upright, -self.widest, self.widest);
                if within.0 >= within.1 {
                    continue;
                }
                rays.turn_to(stock.directions[row]);
                let floor = self.under_the_tip(&mut rays, upright, within);
                // Those it comes over meanwhile.
                let [a, b] = [within.0, within.1 - 1].map(|k| self.places[k].0[0]);
                let first = columns.partition_point(|column| column.middle <= a.min(b) - self.body.radius() - DIGITS);
                let past = columns.partition_point(|column| column.middle < a.max(b) + self.body.radius() + DIGITS);
                for some in columns[first..past].chunk_by(|a, b| a.i / SIDE == b.i / SIDE) {
                    let block = some[0].i / SIDE;
                    let reach = some.iter().map(|column| column.reach).fold(f64::INFINITY, f64::min);
                    let most = out(self.sweeps, furthest.of_block(row, block));
                    if most <= floor.lo.max(reach) {
                        continue;
                    }
                    let while_near = self.while_near(upright, within, most);
                    // Of a line in the middle of what of the block is nearest to the tool.
                    let nearest = ((while_near.along[0] + while_near.along[1]) / 2.0).clamp(some[0].middle, some[some.len() - 1].middle);
                    if self.far_beside(nearest, &while_near, most) {
                        continue;
                    }
                    let mut drawn_in = false;
                    for column in some {
                        let line = row * nx + column.i;
                        let z = &mut stock.numbers_mut(row)[column.i];
                        let stood = out(self.sweeps, *z);
                        if stood <= floor.lo.max(column.reach) || !furthest.counts(line) || self.far_beside(column.middle, &while_near, stood) {
                            continue;
                        }
                        found.clear();
                        for stretch in &stretches[column.stretches.clone()] {
                            let (stretch, lowest) = self.lowest_of(&mut rays, column, *stretch, upright, while_near.places, floor);
                            if lowest.lo < stood {
                                found.push((stretch, lowest));
                            }
                        }
                        if found.is_empty() {
                            continue;
                        }
                        let before = *z;
                        if !(taken && self.settles(&mut rays, column, &found, stood, z, gaps, line)) {
                            for of in &found {
                                taken |= self.step(&mut rays, &mut spans, column, of, z, gaps, line);
                            }
                        }
                        drawn_in |= *z != before;
                    }
                    if drawn_in {
                        furthest.count(row, block, stock.numbers(row));
                    }
                }
            }
        }
        taken
    }

    /// The places along the bar the tool comes over, each with the stretches it lies
    /// over them in one way.
    fn columns(&self, stock: &Around) -> (Vec<Column>, Vec<Stretch>) {
        let map = &stock.map;
        let radius = self.body.radius();
        let along = [0, self.places.len() - 1].map(|k| self.places[k].0[0]);
        let first = ((along[0].min(along[1]) - radius - map.start[0]) / map.cell).floor().max(0.0) as usize;
        let last = ((along[0].max(along[1]) + radius - map.start[0]) / map.cell).ceil().clamp(0.0, map.nx as f64) as usize;
        let (mut columns, mut stretches) = (Vec::new(), Vec::<Stretch>::new());
        for i in first..last {
            let middle = crate::sheet::middle(map.start[0], map.cell, i);
            let begins = stretches.len();
            // Towards the tool's middle, and away from it.
            let past = |k: usize| self.places[k].0[0] - middle;
            let nearest = self.first_not(0, self.places.len(), |k| if along[1] >= along[0] { past(k) < 0.0 } else { past(k) > 0.0 });
            let mut from = 0;
            while from < self.places.len() {
                let level = self.level(middle, from);
                let end = if from < nearest { nearest } else { self.places.len() };
                let to = self.first_not(from + 1, end, |k| if from < nearest { self.level(middle, k) >= level } else { self.level(middle, k) <= level });
                let lies = [Some(Lies::Over), Some(Lies::Any), Some(Lies::Beside), Some(Lies::Edge), None][level];
                if let Some(lies) = lies {
                    // Where the places are gone through the two ways stay apart, for
                    // `wide_enough` and `none_nearer`.
                    let joins = !matches!(lies, Lies::Edge | Lies::Any) || from != nearest;
                    match stretches[begins..].last_mut() {
                        Some(last) if joins && last.lies == lies && last.to == from => last.to = to,
                        _ => stretches.push(Stretch { from, to, lies }),
                    }
                }
                from = to;
            }
            if stretches.len() > begins {
                // The nearest the tool's middle comes to it.
                let off = (middle - middle.clamp(along[0].min(along[1]), along[0].max(along[1]))).abs();
                let side = (self.y.abs() - (radius * radius - off * off).max(0.0).sqrt()).max(0.0);
                columns.push(Column { i, middle, stretches: begins..stretches.len(), reach: length(self.lowest, side) - DIGITS });
            }
        }
        (columns, stretches)
    }

    /// The first place from `from` up to `to` that is not as `is` says, which all before
    /// it are and none after it.
    fn first_not(&self, from: usize, to: usize, is: impl Fn(usize) -> bool) -> usize {
        let (mut from, mut to) = (from, to.max(from));
        while from < to {
            let half = (from + to) / 2;
            if is(half) { from = half + 1 } else { to = half }
        }
        from
    }

    /// How the tool lies over the lines whose middle is at `middle` along the bar: 0 over
    /// the axis, 1 with a side of it right there or so near that it changes fast, 2 beside
    /// it, 3 at its edge, where its side changes fast too, 4 not at all.
    ///
    /// It never goes down as the tool goes away, whatever the numbers are: `off` only
    /// grows then and `half` only shrinks, so each question here is answered one way up to
    /// some place and the other way from there on. How far the side changes slowly is no
    /// question of this place, but two numbers known before ([`Turning::evenly`]).
    fn level(&self, middle: f64, k: usize) -> usize {
        let off = middle - self.places[k].0[0];
        let Some(beside) = Beside::of(self.body.radius(), off) else { return 4 };
        let over = beside.half - self.y.abs();
        let [from, to] = self.evenly;
        if over >= BESIDE {
            0
        } else if off.abs() > to {
            3
        } else if off.abs() < from || over > -BESIDE {
            1
        } else {
            2
        }
    }

    /// How the tool lies over those lines at each place, one after another.
    #[cfg(test)]
    pub(super) fn levels(&self, middle: f64) -> Vec<usize> {
        (0..self.places.len()).map(|k| self.level(middle, k)).collect()
    }

    /// The places, as they would count on past the first and the last, at which a line in
    /// `direction` stands upright, in order.
    fn uprights(&self, direction: f64) -> impl Iterator<Item = f64> {
        let (first, last) = (self.places[0].1, self.places[self.places.len() - 1].1);
        let from = ((first.min(last) - self.widest - direction) / 360.0).ceil() as i64;
        let to = ((first.max(last) + self.widest - direction) / 360.0).floor() as i64;
        let (turns, count) = (self.turns, to - from + 1);
        (0..count).map(move |k| {
            let round = if turns > 0.0 { from + k } else { to - k };
            (direction + 360.0 * round as f64 - first) / turns
        })
    }

    /// The places from one up to another at which a line that is upright at `upright`
    /// leans to the back by `from` to `to` degrees.
    fn leaning(&self, upright: f64, from: f64, to: f64) -> (usize, usize) {
        let (a, b) = (upright - from / self.turns, upright - to / self.turns);
        let count = self.places.len() as f64;
        (a.min(b).ceil().clamp(0.0, count) as usize, (a.max(b).floor() + 1.0).clamp(0.0, count) as usize)
    }

    fn ray<'r>(&self, rays: &'r mut Rays, k: usize) -> &'r Ray {
        if rays.all[k].is_none() {
            let ([rs, rc], [s, c]) = (rays.of, self.angles[k]);
            rays.all[k] = Some(self.body.ray(rs * c - rc * s, rc * c + rs * s, self.places[k].0));
            rays.known.push(k);
        }
        rays.all[k].as_ref().expect("just laid")
    }

    /// Half as wide as the tool is over a column at a place it is under it, as
    /// [`Beside::of`] says it.
    #[inline]
    fn half(&self, column: &Column, k: usize) -> f64 {
        let (radius, off) = (self.body.radius(), column.middle - self.places[k].0[0]);
        (radius * radius - off * off).sqrt()
    }

    /// Between how far out a line is in the tool, not looking to where it ends.
    fn span(&self, rays: &mut Rays, column: &Column, k: usize) -> [f64; 2] {
        let half = self.half(column, k);
        let ray = self.ray(rays, k);
        let [near, far] = ray.across(self.y, half);
        [ray.lo.max(near), ray.hi.min(far)]
    }

    /// The lowest of `lo` over the places from `from` up to `to`, going down from a
    /// guess: it has one lowest place, and nothing past a higher one is lower.
    fn down_from(&self, guess: f64, (from, to): (usize, usize), mut span: impl FnMut(usize) -> [f64; 2]) -> Lowest {
        let start = guess.round().clamp(from as f64, (to - 1) as f64) as usize;
        let [lo, hi] = span(start);
        let mut lowest = Lowest { at: start, lo, hi };
        let mut better = |k: usize| {
            let [lo, hi] = span(k);
            let past = lo > lowest.lo + DIGITS;
            if lo < lowest.lo {
                lowest = Lowest { at: k, lo, hi };
            }
            // Nothing is lower than the axis.
            !past && lowest.lo > 0.0
        };
        let _ = (start + 1..to).take_while(|k| better(*k)).count();
        let _ = (from..start).rev().take_while(|k| better(*k)).count();
        lowest
    }

    /// How high the tip is at a place, about.
    fn height(&self, k: f64) -> f64 {
        self.places[0].0[2] + self.climbs * k.clamp(0.0, (self.places.len() - 1) as f64)
    }

    /// Where the tool is, and how low, while lines that stand no further than `most` can
    /// be over the tip: of the places `within`.
    fn while_near(&self, upright: f64, within: (usize, usize), most: f64) -> Near {
        let leans = (self.lowest / most).min(1.0).acos().to_degrees() + 1e-4;
        let (from, to) = self.leaning(upright, -leans, leans);
        let (from, to) = (from.max(within.0), to.min(within.1));
        if from >= to {
            // None of them can be.
            return Near { places: (0, 0), along: [0.0; 2], low: f64::INFINITY };
        }
        let [a, b] = [from, to - 1].map(|k| self.places[k].0);
        Near { places: (from, to), along: [a[0].min(b[0]), a[0].max(b[0])], low: a[2].min(b[2]) }
    }

    /// Whether a line at `middle` along the bar that ends at `stood` is out of the tool at
    /// all those places: then so is one that ends nearer in, or further along. The
    /// tool is in it no nearer to the axis than its lower corner is on the line's side,
    /// `low` up and as far beside as the tool's side comes over the line meanwhile.
    fn far_beside(&self, middle: f64, near: &Near, stood: f64) -> bool {
        // How far beside that corner is to be to be as far out.
        let aside = (stood * stood - near.low * near.low).max(0.0).sqrt() + DIGITS;
        let half = self.y.abs() - aside;
        let off = middle - middle.clamp(near.along[0], near.along[1]);
        let radius = self.body.radius();
        half > 0.0 && radius * radius - off * off < half * half
    }

    /// Between how far out a line is over the tip, not looking to the tool's sides.
    fn under(&self, rays: &mut Rays, k: usize) -> [f64; 2] {
        let ray = self.ray(rays, k);
        [ray.lo, ray.hi]
    }

    /// Where a line is under the tip the nearest to the axis.
    fn under_the_tip(&self, rays: &mut Rays, upright: f64, within: (usize, usize)) -> Lowest {
        // Where the logarithm of z / cos t is level.
        let leans = if self.climbs == 0.0 { 0.0 } else { -self.climbs / self.leans / self.height(upright) };
        self.down_from(upright + leans / self.leans, within, |k| self.under(rays, k))
    }

    /// How near to the axis a line is in the tool in a stretch, and where, of the places
    /// `within` which it can be, and which of the stretch those are. `floor` is where it
    /// is under the tip.
    fn lowest_of(&self, rays: &mut Rays, column: &Column, stretch: Stretch, upright: f64, within: (usize, usize), floor: Lowest) -> (Stretch, Lowest) {
        let of = |(from, to): (usize, usize)| Stretch { from: stretch.from.max(from), to: stretch.to.min(to), ..stretch };
        let of_all = of(within);
        if of_all.from >= of_all.to {
            return (of_all, NOWHERE);
        }
        match stretch.lies {
            Lies::Over if (of_all.from..of_all.to).contains(&floor.at) => (of_all, floor),
            Lies::Over => (of_all, self.down_from(floor.at as f64, (of_all.from, of_all.to), |k| self.under(rays, k))),
            // No more than a bound: where that settles anything the places are gone through.
            Lies::Edge => (of_all, Lowest { at: of_all.from, lo: self.edge, hi: 0.0 }),
            Lies::Any => {
                // Where the line leans to the tool's side by a right angle, or the nearest to
                // it: the lowest of all is no higher.
                let guess = upright + self.y.signum() * std::f64::consts::FRAC_PI_2 / self.leans;
                let guess = guess.round().clamp(of_all.from as f64, (of_all.to - 1) as f64) as usize;
                let limit = self.span(rays, column, guess)[0] + DIGITS;
                let mut lowest = NOWHERE;
                for some in some_of(of_all.from, of_all.to) {
                    if self.none_nearer(rays, column, some, limit) {
                        continue;
                    }
                    for at in some.0..some.1 {
                        let [lo, hi] = self.span(rays, column, at);
                        if lo < lowest.lo {
                            lowest = Lowest { at, lo, hi };
                        }
                    }
                }
                (of_all, lowest)
            }
            Lies::Beside => {
                // Only a line that leans to the tool's side is in it. One nearer to
                // upright than this is in it past the bar, if at all.
                let (hair, side) = ((BESIDE / 2.0 / self.sweeps).to_degrees(), self.y.signum());
                let leaning = if side > 0.0 { self.leaning(upright, hair, self.widest) } else { self.leaning(upright, -self.widest, -hair) };
                let half = of(leaning);
                if half.from >= half.to {
                    return (half, NOWHERE);
                }
                let near = upright.round().clamp(half.from as f64, (half.to - 1) as f64);
                let aside = (self.y.abs() - self.half(column, near as usize)).max(BESIDE);
                let leans = side * about_atan(aside / self.height(near));
                (half, self.down_from(upright + leans / self.leans, (half.from, half.to), |k| self.span(rays, column, k)))
            }
        }
    }

    /// Ends a line at the lowest place of all in `found`, where that is all that the
    /// places come to together. Says whether it is; nothing is done where it is not.
    ///
    /// The tool reaches past the line's end there, so the line ends there, whatever was
    /// taken of it before. Each gap it had or got is further out than that and goes with
    /// its end. A gap is kept to four bytes, and one from a place where the line was as
    /// deep in the tool may be told a last digit nearer: so no such place before the
    /// lowest may have made one. A place after it is no nearer to the axis, and finds
    /// nothing.
    #[allow(clippy::too_many_arguments)]
    fn settles(&self, rays: &mut Rays, column: &Column, found: &[(Stretch, Lowest)], stood: f64, z: &mut f32, gaps: &mut Gaps, line: usize) -> bool {
        let settling = (0..found.len()).reduce(|a, b| if found[b].1.lo < found[a].1.lo { b } else { a });
        let Some((stretch, lowest)) = settling.map(|k| found[k]) else { return false };
        // More than twice what four bytes round by.
        let as_deep = lowest.lo * (1.0 + 2.5e-7);
        // Of the underside alone the sides are not in it yet.
        let far = if stretch.lies == Lies::Over { self.span(rays, column, lowest.at)[1] } else { lowest.hi };
        if stretch.lies == Lies::Edge || far < stood || !gaps.all_past(line, lowest.lo) {
            return false;
        }
        if found.iter().filter(|(_, other)| other.lo < as_deep).count() > 1 {
            return false;
        }
        if stretch.lies == Lies::Any {
            for some in some_of(stretch.from, lowest.at) {
                if !self.none_nearer(rays, column, some, as_deep) && (some.0..some.1).any(|k| matches!(self.span(rays, column, k), [near, far] if near < as_deep && far < stood)) {
                    return false;
                }
            }
        } else {
            for k in (stretch.from..lowest.at).rev() {
                let [near, far] = self.span(rays, column, k);
                if near < as_deep && far < stood {
                    return false;
                }
                // Past a higher one the rest are higher, as they have one lowest place.
                if near >= as_deep {
                    break;
                }
            }
        }
        *z = z.min((lowest.lo - self.sweeps) as f32);
        gaps.let_go(line);
        true
    }

    /// Whether at none of the places from one up to another, few of them and all of one
    /// stretch, a line is in the tool nearer to the axis than `at`. It is in it no nearer
    /// than where it comes over the tip, nor than where it comes past the tool's side:
    /// both are asked of the least it leans, and of the widest the tool is over the
    /// column, at the first of the places or at the last.
    fn none_nearer(&self, rays: &mut Rays, column: &Column, (from, to): (usize, usize), at: f64) -> bool {
        let k = (from + to) / 2;
        let ([rs, rc], [s, c]) = (rays.of, self.angles[k]);
        // How much further its sine and cosine may be than in the middle.
        let further = self.leans.abs() * (to - from) as f64 / 2.0 + 1e-9;
        // Whether `is` over a sine or cosine that is no more than `most` is no less than `at`.
        let past = |is: f64, most: f64| is > 0.0 && (most <= 0.0 || is >= (at + DIGITS) * most);
        let aside = self.y.abs() - self.half(column, from).max(self.half(column, to - 1)) - DIGITS;
        past(self.lowest - DIGITS, rc * c + rs * s + further) || past(aside, self.y.signum() * (rs * c - rc * s) + further)
    }

    /// Of a stretch at the tool's edge the places at which it is wide enough to come to a
    /// line that ends at `stood`: it is in it no nearer to the axis than its lower corner.
    /// The tool comes nearer all through such a stretch, or goes away all through it, as
    /// [`Turning::columns`] keeps the two apart. Of any other all.
    fn wide_enough(&self, column: &Column, stretch: &Stretch, stood: f64) -> (usize, usize) {
        let (from, to) = (stretch.from, stretch.to);
        let least = self.y.abs() - (stood * stood - self.lowest * self.lowest).max(0.0).sqrt() - DIGITS;
        let wide = |k: usize| self.half(column, k) >= least;
        if stretch.lies != Lies::Edge {
            return (from, to);
        }
        if wide(from) { (from, self.first_not(from, to, wide)) } else { (self.first_not(from, to, |k| !wide(k)), to) }
    }

    /// Takes a line through the places of a stretch at which it is in the tool nearer to
    /// the axis than it ends, one after another, as [`super::Cutting`] takes each.
    #[allow(clippy::too_many_arguments)]
    fn step(&self, rays: &mut Rays, spans: &mut Vec<[f64; 2]>, column: &Column, (stretch, lowest): &(Stretch, Lowest), z: &mut f32, gaps: &mut Gaps, line: usize) -> bool {
        spans.clear();
        let mut stood = out(self.sweeps, *z);
        if matches!(stretch.lies, Lies::Over | Lies::Beside) {
            // Out from the lowest to where the line is no longer in the tool.
            let nearer = |span: &[f64; 2]| span[0] < stood + DIGITS;
            spans.extend((stretch.from..lowest.at).rev().map(|k| self.span(rays, column, k)).take_while(nearer));
            spans.reverse();
            spans.extend((lowest.at..stretch.to).map(|k| self.span(rays, column, k)).take_while(nearer));
        } else {
            let (from, to) = self.wide_enough(column, stretch, stood);
            for some in some_of(from, to) {
                if !self.none_nearer(rays, column, some, stood) {
                    spans.extend((some.0..some.1).map(|k| self.span(rays, column, k)));
                }
            }
        }
        let mut taken = false;
        for [lo, hi] in spans {
            // As `Body::held` says it of a flat end mill.
            let hi = hi.min(stood);
            if *lo >= hi {
                continue;
            }
            let mut stands = stood;
            taken |= gaps.take(line, &mut stands, *lo, hi);
            if stands < stood {
                *z = z.min((stands - self.sweeps) as f32);
                stood = out(self.sweeps, *z);
            }
        }
        taken
    }
}

/// With the tip at the axis and the tool's middle `aside` of it: from how far to how far
/// along from its middle `g` changes by less than itself a radian, where the tool goes
/// `goes` along for each. Nowhere is said with the first past the second.
///
/// For a tool with its rim over the axis that is where `cos a * tan(a / 2)` is more than
/// `goes` over its radius, `a` being how far round the tool the place is. That grows up to
/// [`MOST_SLOWLY`] of the radius and falls from there on, so where it is enough is one
/// stretch with that place in it, or nowhere. Of a rim a hair past the axis `g` is still
/// nearly as much, from where it is far more than that hair: also from some place on. A rim
/// so far past the axis that this place is after [`MOST_SLOWLY`] is taken as having no such
/// stretch, and its places are gone through.
///
/// Both ends are places at which it was found to be so.
fn evenly_at_the_axis(radius: f64, aside: f64, goes: f64) -> [f64; 2] {
    let slowly = |off: f64| {
        let half = (radius * radius - off * off).max(0.0).sqrt();
        let gap = radius - half;
        gap > 0.0 && gap >= 20.0 * (radius - aside) && half * gap > goes * off
    };
    let most = MOST_SLOWLY * radius;
    if !slowly(most) {
        return [f64::INFINITY, most];
    }
    // Between a place where it is so and one where it is not.
    let end = |mut so: f64, mut not: f64| {
        for _ in 0..40 {
            let middle = (so + not) / 2.0;
            *(if slowly(middle) { &mut so } else { &mut not }) = middle;
        }
        so
    };
    [end(most, 0.0), end(most, radius)]
}

/// The places from one up to another, sixteen at a time.
fn some_of(from: usize, to: usize) -> impl Iterator<Item = (usize, usize)> {
    (from..to).step_by(16).map(move |k| (k, (k + 16).min(to)))
}

/// The angle whose tangent is `t`, 0 or more, to half a hundredth of a radian: a guess.
fn about_atan(t: f64) -> f64 {
    let small = |t: f64| t / (1.0 + 0.28 * t * t);
    if t <= 1.0 { small(t) } else { std::f64::consts::FRAC_PI_2 - small(1.0 / t) }
}
