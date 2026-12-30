//! The moves of a lathe profile on picked faces that go round the bar:
//! `docs/design/picked-faces-plan.md`, step 5, "Round".
//!
//! - **A flat face is cut along the bar**, the bar still, as [`super::along`] cuts it. So is a
//!   hollow one, and what the sweeps do not come to of another curved one, as beside a wall that
//!   stands up from the bar's side: a note says so.
//! - **A curved face is swept** ([`Rocked`]): the mill stands at a place along the bar while the
//!   bar turns from one side of the faces to the other, goes a little along at the end, and the
//!   bar turns back.
//! - **The mill stands to the side the material goes to**, so that this meets its rim first: the
//!   other side on the way back.
//! - **The roughing** goes depth by depth at each place along the bar, as a line along it is cut
//!   ([`super::depths`]), its ramp laid round the bar. It is of a mill wider by what is left for
//!   the finish and is that much higher.
//! - **The finish** goes on from sweep to sweep without lifting the mill. Where more stands than
//!   the finish is to take, or more than the row's depth in a strip however narrow, or the next
//!   sweep does not begin where the last one ended, it is gone into anew, as in the roughing.
//!   Each sweep is asked of by itself: the next may be deeper, or meet what the last did not.

use super::super::super::turned_path::TurnedPath;
use super::super::super::turning_file::{Made, Turned};
use super::super::super::turning_tasks::Lathe;
use super::along::{finished, reach, Goes as What, Job, OneMill, Rows, Tally, CLOSE_ROUGH, NONE};
use super::depths::{most_over, places, Dry, Goes, Into, Line};
use super::stock::{At, Standing};
use super::taken::Pose;
use super::OnFaces;
use crate::geom::length;
use crate::lathe::faces::{flat_and_curved, height_at, Cut, Group, Place, Rocked, Rocking, Spot, Stop, Sweep, STAYS};
use crate::project::Project;

/// Of the ridge: how much a sweep may be over the part for being straight between its places,
/// as a share and mm at the most, and how much of it is kept for the rounding of its numbers,
/// mm; and the least that is left of it for what stands between two sweeps.
const CLOSE: [f64; 2] = [0.2, 0.003];
const KEPT: f64 = 0.0012;
const OF_THE_RIDGE: f64 = 0.4;
/// More than this over what the roughing is to leave, mm, is gone down through depth by depth.
const MORE: f64 = 0.12;
/// Nothing stands over a sweep where nothing does this near the mill either, mm.
const ABOUT: f64 = 0.1;
/// Two sweeps whose ends are no further apart are joined, degrees.
const NEAR: f64 = 3.0;
/// The least the bar is taken to stand from the axis for how far a ramp goes round it, mm.
const LEAST: f64 = 1.0;
/// What is said where some of a curved face is cut along the bar.
const ALONG_TOO: &str = "Where the mill does not come to all of a curved face as the bar turns, as in a hollow, it cuts along the bar.";

/// The faces of a group as the mills go over them.
struct Swept<'a> {
    flat: Group,
    curved: Vec<Curved<'a>>,
    /// The places of the flat ones that the mills so far left.
    left: Vec<Place>,
}

struct Curved<'a> {
    faces: Rocked<'a>,
    /// The same as a group, for lines along the bar.
    group: Group,
    /// The places the mills so far left higher than the ridge, for the next to cut.
    left: Vec<Spot>,
    /// Those of which they left more than may stay: what is said at the end.
    stay: Vec<Spot>,
}

/// Makes the moves of step `index` on the faces of `on`, with the `mills` of its rows.
pub(super) fn made(project: &Project, index: usize, task: &Lathe, on: &OnFaces, turned: &Turned, mills: Rows) -> Result<Made, Vec<String>> {
    let (mills, warnings, notes) = mills;
    let job = Job::of(project, index, task, on);
    let mut bar = Standing::of(project, &mills)?;
    let mut path = turned.path(f64::INFINITY)?;
    let mut tally = Tally::of(on.groups.len(), warnings, notes);
    let mut groups: Vec<Swept> = on.groups.iter().map(|group| swept(&job, group, reach(&mills, on))).collect();
    // Every line and sweep of the finish.
    let (mut cuts, mut sweeps): (Vec<Cut>, Vec<Sweep>) = (Vec::new(), Vec::new());
    let mut along_too = groups.iter().any(|group| group.flat.faces.iter().any(|member| on.faces[member.face].span.is_some_and(|span| span.turns > 0.0)));
    for (at, ((tool, row), within)) in mills.iter().zip(&on.within).enumerate() {
        let mut mill = OneMill { tool, row, number: project.machine.first_tool + tally.used.len() as u32, within: *within, started: false, gone: Vec::new() };
        let (first, last) = (at == 0, at + 1 == mills.len());
        for (k, group) in groups.iter_mut().enumerate() {
            let mut go = Go { job: &job, path: &mut path, mill: &mut mill, bar: &mut bar, tally: &mut tally, group: k, sweeps: turned.sweeps() };
            go.lines(&group.flat, What::Rough, &group.left, first);
            for curved in &group.curved {
                go.rough(curved, first);
            }
            let mut done = go.lines(&group.flat, What::Finish, &group.left, first);
            for cut in &done {
                group.left = cut.left_of(&group.left);
            }
            for curved in group.curved.iter_mut().rev() {
                let swept = go.finish(curved, first);
                let stands = |spot: &Spot, enough: f64| swept.iter().all(|sweep| sweep.leaves(spot, enough) > enough);
                // The foot of a wall is no matter of the ridge.
                let asked = |spot: &Spot| if spot.place.may < STAYS { spot.place.may } else { task.ridge };
                let still: Vec<Spot> = curved.left.iter().filter(|spot| stands(spot, asked(spot))).copied().collect();
                curved.stay.retain(|spot| stands(spot, spot.place.may));
                sweeps.extend(swept.iter().cloned());
                if !last {
                    curved.left = still;
                    continue;
                }
                // What stands higher than that is cut along the bar by the last mill: those
                // before it leave it to the next, whose sweeps may come to it.
                let lines = go.lines(&curved.group, What::Finish, &still.iter().map(|spot| spot.place).collect::<Vec<_>>(), false);
                along_too |= !lines.is_empty();
                curved.stay.retain(|spot| lines.iter().all(|cut| cut.leaves(spot.place.at) > spot.place.may));
                done.extend(lines);
            }
            cuts.extend(done);
        }
        tally.over(&mill);
    }
    if along_too {
        tally.notes.push(ALONG_TOO.to_string());
    }
    tally.notes.extend(bar.said());
    let left: Vec<Spot> = groups.iter().flat_map(|group| group.left.iter().map(|place| Spot { place: *place, angle: 0.0 }).chain(group.curved.iter().flat_map(|one| one.stay.clone()))).collect();
    let least = |spot: &Spot| cuts.iter().map(|cut| cut.leaves(spot.place.at)).chain(sweeps.iter().map(|sweep| sweep.leaves(spot, 0.0))).fold(f64::INFINITY, f64::min);
    let stays = left.iter().map(|spot| (least(spot), spot.place)).collect();
    finished(path, tally, stays, on)
}

/// A group parted into what is cut along the bar and what is swept.
fn swept<'a>(job: &Job<'a>, group: &Group, (radii, along): ([f64; 2], [f64; 2])) -> Swept<'a> {
    let on = job.on;
    let (flat, curved) = flat_and_curved(&on.faces, group);
    let of = |faces| Group { faces, ..group.clone() };
    let curved = curved.into_iter().map(|members| {
        let faces = Rocked::of(&on.tip, &on.faces, &members, Job::back(group), radii, along);
        let left = faces.spots().to_vec();
        Curved { faces, group: of(members), stay: left.clone(), left }
    });
    let curved = curved.collect();
    let left = job.over.places_of(&flat, radii, along);
    Swept { flat: of(flat), curved, left }
}

/// A mill as it goes over a group.
struct Go<'a, 'b> {
    job: &'a Job<'a>,
    path: &'a mut TurnedPath,
    mill: &'a mut OneMill<'b>,
    bar: &'a mut Standing,
    tally: &'a mut Tally,
    group: usize,
    /// How far from the axis the bar reaches as it turns.
    sweeps: f64,
}

impl Go<'_, '_> {
    /// Cuts the lines along the bar over a group, and gives those of the finish.
    fn lines(&mut self, group: &Group, goes: What, left: &[Place], first: bool) -> Vec<Cut> {
        if group.faces.is_empty() {
            return Vec::new();
        }
        self.job.lines(group, goes, left, first, (&mut *self.path, &mut *self.mill, &mut *self.bar), &mut *self.tally, self.group)
    }

    fn rocking(&self, goes: What) -> Rocking {
        let (ridge, radius) = (self.job.task.ridge, self.mill.tool.diameter / 2.0);
        let of = |radius: f64, ridge: f64, close: f64| Rocking { radius, ridge, close, stepover: self.mill.row.stepover, along: self.mill.within };
        match goes {
            What::Rough => of(radius + self.job.task.allowance, ridge.max(self.job.task.allowance / 2.0), CLOSE_ROUGH),
            What::Finish => {
                let close = (ridge * CLOSE[0]).min(CLOSE[1]);
                of(radius, (ridge - close - KEPT).max(ridge * OF_THE_RIDGE), close)
            }
        }
    }

    /// Takes what stands over curved faces but for the allowance.
    fn rough(&mut self, curved: &Curved, first: bool) {
        let (more, rocking) = (self.job.task.allowance, self.rocking(What::Rough));
        let left = (!first).then_some(&curved.left[..]);
        for stop in curved.faces.stops(&rocking, left) {
            let beside = if stop.over_it() { 0.0 } else { curved.faces.beside(rocking.radius) };
            for mut sweep in curved.faces.sweeps(&rocking, stop.along, beside, left) {
                sweep.way.iter_mut().for_each(|place| place[1] += more);
                sweep.radius = self.mill.tool.diameter / 2.0;
                let (places, tops) = self.tops(&sweep);
                if most_over(&sweep.way, &places, &tops) > NONE[0] {
                    self.anew(&sweep, &places, tops, false);
                }
            }
        }
    }

    /// Sweeps curved faces, and gives the sweeps that leave them as they are to be.
    fn finish(&mut self, curved: &Curved, first: bool) -> Vec<Sweep> {
        let rocking = self.rocking(What::Finish);
        let left = (!first).then_some(&curved.left[..]);
        if curved.left.is_empty() {
            return Vec::new();
        }
        let stops = curved.faces.stops(&rocking, left);
        let mut done = Vec::new();
        // Those that go on from one another, with which stop the first is at; and of those that
        // may go on yet which they are and the stop of the last.
        let mut chains: Vec<(usize, Vec<Sweep>)> = Vec::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for (at, stop) in stops.iter().enumerate() {
            let mut now: Vec<(usize, usize)> = Vec::new();
            for sweep in self.at_a_stop(curved, &rocking, stop, at, left) {
                let [from, to] = sweep.ends();
                let on = open.iter().position(|(chain, was)| was + 1 == at && chains[*chain].1.last().is_some_and(|last| last.ends()[0] < to && last.ends()[1] > from));
                let chain = match on {
                    Some(on) => open.swap_remove(on).0,
                    None => {
                        chains.push((at, Vec::new()));
                        chains.len() - 1
                    }
                };
                chains[chain].1.push(sweep);
                now.push((chain, at));
            }
            open = now;
        }
        for (first, chain) in chains {
            self.chain(first, &chain);
            done.extend(chain);
        }
        done
    }

    /// The sweeps of the finish at a stop, the `at`th: there with the bar turning on and back
    /// with it turning back.
    fn at_a_stop(&self, curved: &Curved, rocking: &Rocking, stop: &Stop, at: usize, left: Option<&[Spot]>) -> Vec<Sweep> {
        // Turned on, what is up goes to the front.
        let beside = curved.faces.beside(rocking.radius) * if stop.over_it() { 0.0 } else if at % 2 == 0 { -1.0 } else { 1.0 };
        curved.faces.sweeps(rocking, stop.along, beside, left)
    }

    /// Cuts sweeps one after another, each from the end the one before it came to: the `first` of
    /// them by the number of its stop.
    fn chain(&mut self, first: usize, chain: &[Sweep]) {
        // Where the mill is down at the end of the sweep before: that sweep, and which end.
        let mut before: Option<(&Sweep, usize)> = None;
        // Where the bar was last cut with one.
        let mut taken = f64::NEG_INFINITY;
        for (k, sweep) in chain.iter().enumerate() {
            let (places, tops) = self.tops(sweep);
            let most = most_over(&sweep.way, &places, &tops);
            // Left out only where nothing stands about it either: the lines of the bar may be
            // further apart than two sweeps.
            if most <= NONE[1] {
                let at: Vec<Pose> = places.iter().map(|angle| [sweep.along, sweep.across(*angle), 0.0, *angle]).collect();
                if most_over(&sweep.way, &places, &self.bar.highest(sweep.radius, ABOUT, &at)) <= NONE[1] {
                    before = None;
                    continue;
                }
            }
            let shallow = most <= self.job.task.allowance + MORE;
            let joined = before.filter(|_| shallow).and_then(|(last, end)| self.join(last, sweep, end));
            let to = match before.filter(|_| joined.is_some()) {
                Some((_, end)) => {
                    self.follow(sweep, 1 - end, joined.unwrap_or(0.0));
                    1 - end
                }
                None => {
                    self.anew(sweep, &places, tops, true);
                    taken = sweep.along;
                    // Over what is cut to the end it goes to by the side the mill stands on.
                    let end = usize::from((first + k).is_multiple_of(2));
                    self.follow(sweep, end, 0.0);
                    end
                }
            };
            if joined.is_some() && (!(sweep.along - taken < self.bar.cell() / 2.0) || k + 1 == chain.len()) {
                let pieces: Vec<[[f64; 2]; 2]> = sweep.way.windows(2).map(|two| [two[0], two[1]]).collect();
                self.bar.sweep(self.mill.tool, sweep, &pieces);
                taken = sweep.along;
            }
            before = Some((sweep, to));
        }
    }

    /// How high material stands at places of a sweep, but for what the bar's cells do not tell.
    fn tops(&self, sweep: &Sweep) -> (Vec<f64>, Vec<f64>) {
        let places = places(&sweep.way, (self.bar.cell() / self.sweeps).to_degrees());
        let top = |angle: &f64| self.bar.tops(At { angle: *angle, across: sweep.across(*angle), radius: sweep.radius }, &[sweep.along], false)[0];
        let tops = places.iter().map(top).collect();
        (places, tops)
    }

    /// Cuts a sweep by itself, down to it depth by depth.
    fn anew(&mut self, sweep: &Sweep, places: &[f64], tops: Vec<f64>, whole: bool) {
        if !self.mill.started {
            self.path.start_at(self.mill.number, self.mill.tool, self.mill.row, sweep.ends()[0]);
            self.mill.started = true;
        }
        let low = sweep.way.iter().map(|place| place[1]).fold(f64::INFINITY, f64::min).max(LEAST);
        let mm = (1.0 / low).to_degrees();
        let into = Into { stepdown: self.mill.row.stepdown, slope: self.job.slope / mm, mm };
        // As a line along the bar: by what stands under all of the mill where that is more than
        // the bar's cells say.
        let clear = self.bar.clear();
        let dry = |tops: Vec<f64>, strips: bool| {
            let mut dry = Dry { clear, at: [sweep.ends()[0], clear] };
            let line = Line::new(&mut dry, into, &sweep.way, places, tops.clone());
            let went = if strips { line.of_strips() } else { line }.cut(whole);
            ((tops, strips), went.pieces.iter().flat_map(|[from, to]| poses(sweep, *from, *to)).collect())
        };
        let known = tops.clone();
        let (tops, strips) = self.bar.least_at_once(sweep.radius, into.stepdown, &mut [
            &mut |_| dry(known.clone(), false),
            &mut |stands| dry(places.iter().map(|angle| stands.highest(sweep.radius, [sweep.along, sweep.across(*angle), 0.0, *angle])).collect(), true),
        ]).unwrap_or((tops, false));
        let mut on = OnSweep { path: &mut *self.path, sweep, sweeps: self.sweeps, stands: f64::INFINITY, angle: sweep.ends()[0] };
        let line = Line::new(&mut on, into, &sweep.way, places, tops);
        let went = if strips { line.of_strips() } else { line }.cut(whole);
        self.bar.sweep(self.mill.tool, sweep, &went.pieces);
        self.tally.plunged += went.plunged;
        let [from, to] = sweep.ends();
        self.tally.turned(self.group, from, to);
    }

    /// From where the mill is on a sweep along it to its first end or its last, where so much
    /// stands over that.
    fn follow(&mut self, sweep: &Sweep, end: usize, stands: f64) {
        let from = self.path.turned();
        let mut on = OnSweep { path: &mut *self.path, sweep, sweeps: self.sweeps, stands: stands.max(self.job.task.allowance + MORE), angle: from };
        ahead(sweep, from, end).iter().for_each(|place| on.cut(place[0], place[1]));
        let [from, to] = sweep.ends();
        self.tally.turned(self.group, from, to);
    }

    /// From an `end` of a sweep over to the same end of the next, up as far as the part asks for
    /// on the way, and down to it. None, and nothing cut, where the two are not beside one
    /// another, or it would go down into material that is more than the finish is to take, or
    /// there or on along the next more would be cut at once than the row's depth. Else the most that is.
    fn join(&mut self, last: &Sweep, next: &Sweep, end: usize) -> Option<f64> {
        let of = |sweep: &Sweep| {
            let place = sweep.way[if end == 0 { 0 } else { sweep.way.len() - 1 }];
            (place[0], sweep.across(place[0]), place[1])
        };
        let ((from, was, here), (to, across, there)) = (of(last), of(next));
        if (from - to).abs() > NEAR || (next.along - last.along) > self.mill.row.stepover + 1e-3 {
            return None;
        }
        let along = [last.along, next.along];
        let tip = &self.job.on.tip;
        let clear = if from == to {
            tip.height_over(from, along, [was.min(across), was.max(across)], next.radius)
        } else {
            let turning = if from < to { tip.height_turning([from, to], [was, across], along, next.radius) } else { tip.height_turning([to, from], [across, was], along, next.radius) };
            turning.map(|ends| ends[0].max(ends[1]))
        };
        let over = clear.unwrap_or(f64::NEG_INFINITY).max(here).max(there);
        // What stands where it goes.
        let stands = |angle: f64, across: f64| self.bar.tops(At { angle, across, radius: next.radius }, &along, false).into_iter().fold(f64::NEG_INFINITY, f64::max);
        if stands(from, was).max(stands(to, across)) > there + self.job.task.allowance + MORE {
            return None;
        }
        // Up, along the bar and across it, and down. Where the bar turns too that is after the way
        // along it, each at its own feed: at once the rim would go at that of both.
        let mut way = vec![[last.along, was, here, from], [last.along, was, over, from]];
        if from != to {
            way.push([next.along, was, over, from]);
        }
        way.extend([[next.along, across, over, to], [next.along, across, there, to]]);
        let mut moves: Vec<[Pose; 2]> = way.windows(2).map(|two| [two[0], two[1]]).collect();
        let mut at = [to, there];
        for place in ahead(next, to, 1 - end) {
            moves.extend(poses(next, at, place));
            at = place;
        }
        let takes = self.bar.holds(next.radius, self.mill.row.stepdown, &moves)?;
        // As fast as what is furthest out under the mill may go.
        let stands = takes.max(self.job.task.allowance + MORE);
        let furthest = length(was.abs().max(across.abs()) + next.radius, over + stands).min(self.sweeps);
        let round = (from - to).abs().to_radians() * furthest > (across - was).abs();
        for two in way.windows(2) {
            let [[.., before], [along, across, height, angle]] = [two[0], two[1]];
            self.path.sweep(along, height, across, angle, furthest, angle != before && round);
        }
        Some(takes)
    }
}

/// The places of a sweep from an angle on to its first end or its last, in the order they are come to.
fn ahead(sweep: &Sweep, from: f64, end: usize) -> Vec<[f64; 2]> {
    let past = |place: &&[f64; 2]| if end == 0 { place[0] <= from } else { place[0] >= from };
    let mut out: Vec<[f64; 2]> = sweep.way.iter().filter(past).copied().collect();
    if end == 0 {
        out.reverse();
    }
    out
}

/// A straight way of a sweep, as [`turning`] parts it, by where the mill is.
fn poses(sweep: &Sweep, from: [f64; 2], to: [f64; 2]) -> Vec<[Pose; 2]> {
    turning(sweep, from, to).into_iter().map(|ends| ends.map(|[angle, across, height]| [sweep.along, across, height, angle])).collect()
}

/// A sweep as a line is cut along it: a place of it is an angle of the bar.
struct OnSweep<'a> {
    path: &'a mut TurnedPath,
    sweep: &'a Sweep,
    /// How far from the axis the bar reaches, and how much stands over the sweep at the most.
    sweeps: f64,
    stands: f64,
    /// Where the bar is turned to.
    angle: f64,
}

impl Goes for OnSweep<'_> {
    fn along(&self) -> f64 {
        self.angle
    }

    fn height(&self) -> f64 {
        self.path.height()
    }

    fn over(&mut self, angle: f64) {
        self.path.face(angle);
        self.path.across(self.sweep.across(angle));
        self.path.over(self.sweep.along);
        self.angle = angle;
    }

    fn cut(&mut self, angle: f64, z: f64) {
        for [[was, beside, _], [angle, across, height]] in turning(self.sweep, [self.angle, self.path.height()], [angle, z]) {
            // No material under the mill is further out than under its rim, as high as it stands,
            // nor than the bar.
            let furthest = length(across.abs().max(beside.abs()) + self.sweep.radius, height.max(self.path.height()) + self.stands).min(self.sweeps);
            self.path.sweep(self.sweep.along, height, across, angle, furthest, angle != was);
        }
        self.angle = angle;
    }
}

/// A straight way from one angle and height of a sweep to another, in pieces between the places
/// where the mill changes how it goes across the bar: each from an angle, a place across and a
/// height to the next.
pub(super) fn turning(sweep: &Sweep, from: [f64; 2], to: [f64; 2]) -> Vec<[[f64; 3]; 2]> {
    let [low, high] = [from[0].min(to[0]), from[0].max(to[0])];
    let mut angles: Vec<f64> = sweep.track.iter().map(|place| place[0]).filter(|angle| *angle > low && *angle < high).collect();
    if to[0] < from[0] {
        angles.reverse();
    }
    angles.push(to[0]);
    let height = |angle: f64| if angle == to[0] { to[1] } else { height_at(&[[low, if low == from[0] { from[1] } else { to[1] }], [high, if low == from[0] { to[1] } else { from[1] }]], angle).unwrap_or(from[1].max(to[1])) };
    let mut before = [from[0], sweep.across(from[0]), from[1]];
    angles.into_iter().map(|angle| {
        let next = [angle, sweep.across(angle), height(angle)];
        [std::mem::replace(&mut before, next), next]
    }).collect()
}
