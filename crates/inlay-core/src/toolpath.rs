//! The move list: what a machine should do, independent of any controller's
//! G-code dialect. Operations produce it, a post-processor writes it out.
//!
//! Coordinates are work coordinates in mm: X/Y from the stock's
//! bottom-left corner, Z0 on the stock's top face, Z up.

use crate::geom::length;
use crate::tools::Tool;

pub type P3 = [f64; 3];

#[derive(Debug, Clone, PartialEq)]
pub enum Move {
    /// Put this tool in the spindle. The spindle is off afterwards.
    ToolChange {
        number: u32,
    },
    SpindleOn {
        rpm: u32,
    },
    SpindleOff,
    /// First move after a tool change: travel sideways at whatever height
    /// the machine left the tool at, which is high above the work.
    RapidXy {
        to: [f64; 2],
    },
    /// Straight up or down at full speed to `z`, X and Y as the machine has
    /// them: straight after a tool change, where the program does not know
    /// them. In a file on the 4th axis it is how the file itself says the
    /// height of travel before it turns the bar.
    RapidZ {
        z: f64,
    },
    /// Turn the 4th axis to `a`, the number the file says: degrees, the
    /// machine's sign in it, within one turn of 0. Nothing moves in X, Y
    /// or Z. A program that holds one is on the axis ([`Program::on_axis`]).
    Turn {
        a: f64,
    },
    /// Cut in a straight line to `to` while the 4th axis turns evenly to `a`,
    /// the number the file says, as in [`Move::Turn`] but not held within one
    /// turn of 0. X lies along the bar as in every move; Y and Z are from the
    /// axis, on which the frame of such a step has its zero. `feed` is mm/min
    /// of the middle of the tool's tip against the material
    /// ([`crate::axis::against_material`]).
    FeedTurn {
        to: P3,
        a: f64,
        feed: f64,
    },
    /// Call the 4th axis by its angle less the whole turns it has wound
    /// ([`crate::gcode::called_back`]). Nothing moves. The post says it by
    /// itself where a cut has wound the axis up.
    Unwind,
    /// Move at full speed, not cutting.
    Rapid {
        to: P3,
    },
    /// Cut in a straight line. `feed` is mm/min.
    Feed {
        to: P3,
        feed: f64,
    },
    /// Cut along a circular arc in the XY plane around `center`. Z may change
    /// linearly along the arc.
    Arc {
        to: P3,
        center: [f64; 2],
        clockwise: bool,
        feed: f64,
    },
    /// A comment on a line of its own. Nothing moves.
    Comment {
        text: String,
    },
    /// Wait where the tool stands, with the spindle running, for this many
    /// whole seconds.
    Dwell {
        seconds: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgramTool {
    /// The number the program calls the tool by (the `T` word).
    pub number: u32,
    pub tool: Tool,
}

/// Everything needed to cut one part.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Shown in the file's first comment.
    pub name: String,
    /// Where the file's Z0 and X0 Y0 are, said in a comment of the header.
    pub origin: Option<String>,
    /// After a turn of the material, the side up and how it lies, said in
    /// comments of the header after the origin. Empty before any turn.
    pub side: Vec<String>,
    pub tools: Vec<ProgramTool>,
    /// Height above the stock at which the tool may travel freely.
    pub safe_z: f64,
    pub moves: Vec<Move>,
    /// Stretches of `moves` written point by point as they are, each its first
    /// place and one past its last, in order: a path held against a part as
    /// straight moves, which arcs fitted to it or points left out of it would
    /// take into the part.
    pub as_laid: Vec<[usize; 2]>,
}

impl Program {
    /// Whether the program is for the 4th axis: it says an A. Every program
    /// on the axis that puts a tool in does, to A0 too, and none on the bed.
    /// One of a step that finds nothing to cut has no A on the axis either,
    /// and is none to run ([`crate::axis::not_to_run`]).
    pub fn on_axis(&self) -> bool {
        self.moves.iter().any(|m| matches!(m, Move::Turn { .. } | Move::FeedTurn { .. } | Move::Unwind))
    }

    pub fn tool(&self, number: u32) -> Option<&Tool> {
        self.tools
            .iter()
            .find(|t| t.number == number)
            .map(|t| &t.tool)
    }
}

/// Appends moves while remembering where the tool is, so operations do not
/// repeat positions or lose track of the current height.
#[derive(Debug)]
pub struct PathBuilder {
    moves: Vec<Move>,
    position: Option<P3>,
    /// The angle of the 4th axis, as the file says it; None until one is
    /// said since the tool was put in.
    angle: Option<f64>,
    safe_z: f64,
    clearance: f64,
    helices: Helices,
}

/// How a tool asked to go down round a helix into the areas it clears went
/// down, counted by the places where it did: see
/// [`crate::ops::clear::ClearParams::helix`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Helices {
    /// Round a helix.
    pub fitted: usize,
    /// No helix fitted, and it ramped along its path instead.
    pub ramped: usize,
    /// No helix fitted, nor a ramp, and it plunged straight down.
    pub plunged: usize,
    /// Straight down, because the ramp angle is 0 and a helix has no slope.
    pub unsloped: usize,
}

impl Helices {
    /// Every place counted.
    pub fn places(&self) -> usize {
        self.fitted + self.ramped + self.plunged + self.unsloped
    }

    /// What is counted in these and not in `before`, counted earlier on the same path.
    pub fn since(self, before: Helices) -> Helices {
        Helices {
            fitted: self.fitted - before.fitted,
            ramped: self.ramped - before.ramped,
            plunged: self.plunged - before.plunged,
            unsloped: self.unsloped - before.unsloped,
        }
    }

    /// Adds `more` to these.
    pub fn add(&mut self, more: Helices) {
        self.fitted += more.fitted;
        self.ramped += more.ramped;
        self.plunged += more.plunged;
        self.unsloped += more.unsloped;
    }
}

/// The usual height above already-cut material at which a rapid descent
/// stops and the plunge feed takes over, mm.
pub const PLUNGE_CLEARANCE: f64 = 1.0;

impl PathBuilder {
    pub fn new(safe_z: f64) -> Self {
        Self {
            moves: Vec::new(),
            position: None,
            angle: None,
            safe_z,
            clearance: PLUNGE_CLEARANCE.min(safe_z),
            helices: Helices::default(),
        }
    }

    /// Sets the height above already-cut material at which rapid descents stop.
    pub fn with_clearance(mut self, clearance: f64) -> Self {
        self.clearance = clearance;
        self
    }

    /// Height above already-cut material at which a rapid descent stops and
    /// the plunge feed takes over.
    pub fn clearance(&self) -> f64 {
        self.clearance
    }

    pub fn position(&self) -> Option<P3> {
        self.position
    }

    /// The angle the 4th axis stands at, as the file says it, where one was
    /// said since the tool was put in.
    pub fn angle(&self) -> Option<f64> {
        self.angle
    }

    /// How the tool went down where a helix was asked for, so far.
    pub fn helices(&self) -> Helices {
        self.helices
    }

    pub(crate) fn helices_mut(&mut self) -> &mut Helices {
        &mut self.helices
    }

    /// Changes tool and starts the spindle. The tool position is unknown afterwards.
    pub fn start_tool(&mut self, number: u32, rpm: u32) {
        if !self.moves.is_empty() {
            self.retract();
            self.moves.push(Move::SpindleOff);
        }
        self.moves.push(Move::ToolChange { number });
        self.moves.push(Move::SpindleOn { rpm });
        self.position = None;
        self.angle = None;
    }

    /// Lifts to the safe height (if not there), travels above `xy`, then comes
    /// down at full speed to `z`.
    pub fn rapid_to(&mut self, xy: [f64; 2], z: f64) {
        match self.position {
            Some(p) => {
                let travel_z = p[2].max(self.safe_z);
                self.push_rapid([p[0], p[1], travel_z]);
                self.push_rapid([xy[0], xy[1], travel_z]);
            }
            None => {
                self.moves.push(Move::RapidXy { to: xy });
                let above = [xy[0], xy[1], self.safe_z];
                self.moves.push(Move::Rapid { to: above });
                self.position = Some(above);
            }
        }
        if z < self.safe_z {
            self.push_rapid([xy[0], xy[1], z]);
        }
    }

    pub fn feed_to(&mut self, to: P3, feed: f64) {
        if self.position != Some(to) {
            self.moves.push(Move::Feed { to, feed });
            self.position = Some(to);
        }
    }

    /// Turns the 4th axis to `a`, the number the file says, with the tool at
    /// the safe height: lifted there first, or not yet come down since it was
    /// put in.
    pub fn turn_to(&mut self, a: f64) {
        self.retract();
        self.moves.push(Move::Turn { a });
        self.angle = Some(a);
    }

    /// Cuts in a straight line to `to` while the 4th axis turns to `a`, at
    /// `feed` against the material: [`Move::FeedTurn`]. An `a` the axis is at
    /// already is a plain cut.
    ///
    /// The angle is to have been said since the tool was put in, by
    /// [`PathBuilder::turn_to`], and the tool to have been taken to where the
    /// cut starts. Built with checks on it panics otherwise; without them the
    /// move is passed on, and the file's own checks refuse it.
    pub fn feed_turn_to(&mut self, to: P3, a: f64, feed: f64) {
        debug_assert!(self.angle.is_some(), "a cut that turns the 4th axis before any angle was said");
        debug_assert!(self.position.is_some(), "a cut that turns the 4th axis from where the tool is not known");
        if self.angle == Some(a) {
            return self.feed_to(to, feed);
        }
        self.moves.push(Move::FeedTurn { to, a, feed });
        self.position = Some(to);
        self.angle = Some(a);
    }

    /// Calls the 4th axis by its angle less the whole turns it has wound
    /// ([`Move::Unwind`]), with the tool lifted to the safe height first. Nothing
    /// before any angle was said.
    pub fn unwind(&mut self) {
        self.retract();
        if let Some(a) = self.angle {
            self.moves.push(Move::Unwind);
            self.angle = Some(crate::gcode::called_back(a));
        }
    }

    /// Cuts along an arc round `center` to `to`, the height changing evenly
    /// along it: an arc known exactly, said as it is, which [`fit_arcs`]
    /// and [`thin`] pass through untouched. Nothing is said from where the
    /// tool is not known, nor for an arc that ends where it starts, which
    /// the file's reader would take for a whole circle.
    pub fn arc_to(&mut self, to: P3, center: [f64; 2], clockwise: bool, feed: f64) {
        let Some(from) = self.position else {
            return;
        };
        if length(from[0] - to[0], from[1] - to[1]) < 1e-9 {
            return;
        }
        self.moves.push(Move::Arc {
            to,
            center,
            clockwise,
            feed,
        });
        self.position = Some(to);
    }

    /// Moves straight up or down at full speed to `z`, where the tool
    /// stands: out of a hole it has drilled, or back down into it.
    pub fn rapid_z(&mut self, z: f64) {
        if let Some(p) = self.position {
            self.push_rapid([p[0], p[1], z]);
        }
    }

    /// Waits where the tool stands for `seconds`.
    pub fn dwell(&mut self, seconds: u32) {
        if seconds > 0 {
            self.moves.push(Move::Dwell { seconds });
        }
    }

    /// Lifts straight up to the safe height.
    pub fn retract(&mut self) {
        if let Some(p) = self.position {
            if p[2] < self.safe_z {
                self.push_rapid([p[0], p[1], self.safe_z]);
            }
        }
    }

    pub fn finish(mut self) -> Vec<Move> {
        self.retract();
        self.moves.push(Move::SpindleOff);
        self.moves
    }

    fn push_rapid(&mut self, to: P3) {
        if self.position != Some(to) {
            self.moves.push(Move::Rapid { to });
            self.position = Some(to);
        }
    }
}

/// How far the straight pieces of a path may lie from the arc that replaces
/// them, mm. Round offsets are made of pieces up to 0.005 mm off their arc.
pub const ARC_FIT_TOLERANCE: f64 = 0.008;

/// The largest sweep of one fitted arc, radians. Longer curves become
/// several arcs, so that none comes near a full circle.
const MAX_SWEEP: f64 = 4.0;

/// The moves measured from `origin` instead of the board's bottom-left
/// corner and top face: every point less `origin`, arc centres too.
/// `origin` is to the micrometre, and each point is taken to the micrometre
/// first, as the file is written: so the file is rounded where it would be
/// with the origin at the corner, and every number of it is that one's less
/// `origin`.
pub fn measured_from(moves: &[Move], origin: P3) -> Vec<Move> {
    let mut moves = moves.to_vec();
    measure_from(&mut moves, origin);
    moves
}

/// As [`measured_from`], of the moves where they are.
pub(crate) fn measure_from(moves: &mut [Move], origin: P3) {
    let at = |q: &mut [f64]| {
        for (v, by) in q.iter_mut().zip(origin) {
            *v = (*v * 1000.0).round() / 1000.0 - by;
        }
    };
    if origin == [0.0; 3] {
        return;
    }
    for m in moves {
        match m {
            Move::RapidXy { to } => at(to),
            Move::Rapid { to } | Move::Feed { to, .. } | Move::FeedTurn { to, .. } => at(to),
            Move::Arc { to, center, .. } => {
                at(to);
                at(center);
            }
            Move::RapidZ { z } => *z = (*z * 1000.0).round() / 1000.0 - origin[2],
            Move::ToolChange { .. }
            | Move::SpindleOn { .. }
            | Move::SpindleOff
            | Move::Dwell { .. }
            | Move::Turn { .. }
            | Move::Unwind
            | Move::Comment { .. } => {}
        }
    }
}

/// Replaces runs of short straight cuts that lie on a circle by arcs, at one
/// feed and either level or going down or up evenly along the curve, which
/// makes a helical arc: a ramp round a corner. Everything else is passed
/// through. A curve then takes a line or two of G-code instead of dozens, and
/// the machine runs it at an even speed.
pub fn fit_arcs(moves: &[Move], tolerance: f64) -> Vec<Move> {
    fit_arcs_but(moves, tolerance, &[])
}

/// [`fit_arcs`] of the moves of a file, in which the cuts of a stretch that
/// turns the 4th axis stay straight: `G93` times them, and it times no arc.
pub fn fit_arcs_in_a_file(moves: &[Move], tolerance: f64) -> Vec<Move> {
    fit_arcs_but(moves, tolerance, &crate::post::turning::stretches(moves))
}

/// [`fit_arcs`], the moves from the first place of each of `straight` to its
/// last passed through.
fn fit_arcs_but(moves: &[Move], tolerance: f64, straight: &[[usize; 2]]) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut at: Option<P3> = None;
    let mut i = 0;
    let kept = |i: usize| straight.iter().any(|[first, last]| (*first..=*last).contains(&i));
    while i < moves.len() {
        let (Some(from), Move::Feed { to, feed }) = (at.filter(|_| !kept(i)), &moves[i]) else {
            match &moves[i] {
                Move::Rapid { to } | Move::Feed { to, .. } | Move::FeedTurn { to, .. } | Move::Arc { to, .. } => at = Some(*to),
                Move::ToolChange { .. } | Move::RapidXy { .. } => at = None,
                Move::RapidZ { z } => at = at.map(|[x, y, _]| [x, y, *z]),
                Move::SpindleOn { .. }
                | Move::SpindleOff
                | Move::Comment { .. }
                | Move::Turn { .. }
                | Move::Unwind
                | Move::Dwell { .. } => {}
            }
            out.push(moves[i].clone());
            i += 1;
            continue;
        };
        // The run of cuts at this feed that starts here.
        let mut points: Vec<P3> = vec![from];
        let mut j = i;
        while let Some(Move::Feed { to: next, feed: f }) = moves.get(j) {
            if f != feed {
                break;
            }
            points.push(*next);
            j += 1;
        }
        if j == i {
            // A feed that equals nothing, itself included: as it is.
            at = Some(*to);
            out.push(moves[i].clone());
            i += 1;
            continue;
        }
        let flat: Vec<[f64; 2]> = points.iter().map(|q| [q[0], q[1]]).collect();
        let mut s = 0;
        while s + 1 < points.len() {
            // The longest stretch from here that is one arc, of three pieces or more.
            let mut best: Option<(usize, [f64; 2], bool)> = None;
            let mut e = s + 3;
            while e < points.len() {
                match arc_through(&flat[s..=e], tolerance)
                    .filter(|_| even_slope(&points[s..=e], SLOPE_TOLERANCE))
                {
                    Some((center, clockwise)) => best = Some((e, center, clockwise)),
                    None => break,
                }
                e += 1;
            }
            match best {
                Some((e, center, clockwise)) => {
                    out.push(Move::Arc {
                        to: points[e],
                        center,
                        clockwise,
                        feed: *feed,
                    });
                    s = e;
                }
                None => {
                    out.push(Move::Feed {
                        to: points[s + 1],
                        feed: *feed,
                    });
                    s += 1;
                }
            }
        }
        at = points.last().copied();
        i = j;
    }
    out
}

/// How far the height of a point may be from an even slope for the cuts
/// through it to be one helical arc, mm. Ramps are worked out exactly even,
/// so this only has to be more than the rounding of numbers: a level cut
/// next to a ramp is never drawn into it.
const SLOPE_TOLERANCE: f64 = 1e-6;

/// Whether the height along `points` changes evenly with the distance gone
/// in the plane, to within `tolerance`: level, or one slope from end to end.
fn even_slope(points: &[P3], tolerance: f64) -> bool {
    let (first, last) = (points[0], points[points.len() - 1]);
    let rise = last[2] - first[2];
    if rise.abs() < 1e-9 {
        return points.iter().all(|q| (q[2] - first[2]).abs() < 1e-9);
    }
    let total: f64 = points
        .windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
        .sum();
    if total < 1e-9 {
        return false;
    }
    let mut gone = 0.0;
    points.windows(2).all(|w| {
        gone += ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
        (w[1][2] - (first[2] + rise * gone / total)).abs() <= tolerance
    })
}

/// How far a cut may be moved sideways by leaving out points along it, mm.
/// Outlines come with clusters of points a few thousandths apart, which the
/// machine cannot run at the feed asked for.
pub const THIN_TOLERANCE: f64 = 0.002;

/// The most pieces looked at for joining into one, to bound the work.
const THIN_STRETCH: usize = 400;

/// Joins straight cuts at one feed that lie on one line, to within
/// `tolerance`, into single cuts: a ramp along a curve keeps its shape and
/// its slope, but not the points that add nothing to either. A cut that
/// turns back on itself keeps its turning point.
pub fn thin(moves: &[Move], tolerance: f64) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut at: Option<P3> = None;
    let mut i = 0;
    while i < moves.len() {
        let (Some(from), Move::Feed { feed, .. }) = (at, &moves[i]) else {
            match &moves[i] {
                Move::Rapid { to } | Move::Feed { to, .. } | Move::FeedTurn { to, .. } | Move::Arc { to, .. } => at = Some(*to),
                Move::ToolChange { .. } | Move::RapidXy { .. } => at = None,
                Move::RapidZ { z } => at = at.map(|[x, y, _]| [x, y, *z]),
                Move::SpindleOn { .. }
                | Move::SpindleOff
                | Move::Comment { .. }
                | Move::Turn { .. }
                | Move::Unwind
                | Move::Dwell { .. } => {}
            }
            out.push(moves[i].clone());
            i += 1;
            continue;
        };
        let mut points: Vec<P3> = vec![from];
        let mut j = i;
        while let Some(Move::Feed { to, feed: f }) = moves.get(j) {
            if f != feed {
                break;
            }
            points.push(*to);
            j += 1;
        }
        let mut s = 0;
        while s + 1 < points.len() {
            let mut e = s + 1;
            while e + 1 < points.len()
                && e - s < THIN_STRETCH
                && points[s + 1..=e]
                    .iter()
                    .all(|q| point_segment_distance3(*q, points[s], points[e + 1]) <= tolerance)
            {
                e += 1;
            }
            out.push(Move::Feed {
                to: points[e],
                feed: *feed,
            });
            s = e;
        }
        at = points.last().copied();
        i = j;
    }
    out
}

/// Distance from `p` to the stretch from `a` to `b`, in space.
fn point_segment_distance3(p: P3, a: P3, b: P3) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let t = if len2 > 0.0 {
        ((v[0] * d[0] + v[1] * d[1] + v[2] * d[2]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((v[0] - d[0] * t).powi(2) + (v[1] - d[1] * t).powi(2) + (v[2] - d[2] * t).powi(2)).sqrt()
}

/// The circle through the first, middle and last of `points`, when every
/// point and the middle of every piece lies within `tolerance` of it and the
/// points go round it one way. Returns its centre and whether they go
/// clockwise.
fn arc_through(points: &[[f64; 2]], tolerance: f64) -> Option<([f64; 2], bool)> {
    let (a, b, c) = (
        points[0],
        points[points.len() / 2],
        points[points.len() - 1],
    );
    // Circumcentre of the three.
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    let chord = ((c[0] - a[0]).powi(2) + (c[1] - a[1]).powi(2)).sqrt();
    if d.abs() < 1e-9 * (1.0 + chord * chord) {
        return None;
    }
    let sq = |p: [f64; 2]| p[0] * p[0] + p[1] * p[1];
    let center = [
        (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d,
        (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d,
    ];
    let from_center =
        |p: [f64; 2]| ((p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2)).sqrt();
    let radius = from_center(a);
    if !(0.05..=2000.0).contains(&radius) {
        return None;
    }
    let mut sweep = 0.0;
    let mut clockwise: Option<bool> = None;
    for w in points.windows(2) {
        let (p, q) = (w[0], w[1]);
        let middle = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        if (from_center(q) - radius).abs() > tolerance
            || (from_center(middle) - radius).abs() > tolerance
        {
            return None;
        }
        // The angle this piece turns through, seen from the centre.
        let cross =
            (p[0] - center[0]) * (q[1] - center[1]) - (p[1] - center[1]) * (q[0] - center[0]);
        let dot = (p[0] - center[0]) * (q[0] - center[0]) + (p[1] - center[1]) * (q[1] - center[1]);
        let turn = cross.atan2(dot);
        if turn.abs() < 1e-9 || clockwise.is_some_and(|cw| cw != (turn < 0.0)) {
            return None;
        }
        clockwise = Some(turn < 0.0);
        sweep += turn.abs();
    }
    (sweep <= MAX_SWEEP).then_some((center, clockwise?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feeds(points: &[[f64; 3]]) -> Vec<Move> {
        let mut moves = vec![Move::Rapid { to: points[0] }];
        moves.extend(points[1..].iter().map(|to| Move::Feed {
            to: *to,
            feed: 600.0,
        }));
        moves
    }

    /// Points on a circle of radius 10 about (5, 5), from angle `a0` to `a1` in degrees.
    fn on_circle(a0: f64, a1: f64, pieces: usize, z: f64) -> Vec<[f64; 3]> {
        (0..=pieces)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f64 / pieces as f64).to_radians();
                [5.0 + 10.0 * a.cos(), 5.0 + 10.0 * a.sin(), z]
            })
            .collect()
    }

    #[test]
    fn straight_pieces_on_a_circle_become_an_arc() {
        for (a0, a1, clockwise) in [(10.0, 100.0, false), (100.0, 10.0, true)] {
            let points = on_circle(a0, a1, 40, -2.0);
            let fitted = fit_arcs(&feeds(&points), ARC_FIT_TOLERANCE);
            assert_eq!(fitted.len(), 2, "{fitted:?}");
            let Move::Arc {
                to,
                center,
                clockwise: cw,
                feed,
            } = &fitted[1]
            else {
                panic!("not an arc: {:?}", fitted[1]);
            };
            assert_eq!(*to, points[40]);
            assert!((center[0] - 5.0).abs() < 1e-6 && (center[1] - 5.0).abs() < 1e-6);
            assert_eq!((*cw, *feed), (clockwise, 600.0));
        }
    }

    #[test]
    fn a_whole_circle_becomes_a_few_arcs_and_corners_stay_corners() {
        let points = on_circle(0.0, 360.0, 180, -1.0);
        let fitted = fit_arcs(&feeds(&points), ARC_FIT_TOLERANCE);
        let arcs = fitted
            .iter()
            .filter(|m| matches!(m, Move::Arc { .. }))
            .count();
        assert_eq!(fitted.len(), 1 + arcs);
        assert!((2..=3).contains(&arcs), "{arcs} arcs");

        // A rounded rectangle: four sides, four quarter circles.
        let mut outline: Vec<[f64; 3]> = Vec::new();
        for (cx, cy, a0) in [
            (20.0, 10.0, -90.0),
            (20.0, 20.0, 0.0),
            (0.0, 20.0, 90.0),
            (0.0, 10.0, 180.0),
        ] {
            outline.extend((0..=12).map(|i| {
                let a = (a0 + 90.0 * i as f64 / 12.0_f64).to_radians();
                [cx + 3.0 * a.cos(), cy + 3.0 * a.sin(), -1.0]
            }));
        }
        outline.push(outline[0]);
        let fitted = fit_arcs(&feeds(&outline), ARC_FIT_TOLERANCE);
        let arcs = fitted
            .iter()
            .filter(|m| matches!(m, Move::Arc { .. }))
            .count();
        let lines = fitted
            .iter()
            .filter(|m| matches!(m, Move::Feed { .. }))
            .count();
        assert_eq!((arcs, lines), (4, 4), "{fitted:?}");
    }

    #[test]
    fn straight_runs_uneven_ramps_and_other_moves_pass_through() {
        // A zigzag, a cut that goes down a curve faster and faster, and a tool change in between.
        let mut moves = feeds(&[
            [0.0, 0.0, -1.0],
            [10.0, 0.0, -1.0],
            [10.0, 1.0, -1.0],
            [0.0, 1.0, -1.0],
            [0.0, 2.0, -1.0],
        ]);
        moves.push(Move::ToolChange { number: 2 });
        moves.push(Move::SpindleOn { rpm: 9000 });
        let spiral: Vec<[f64; 3]> = on_circle(0.0, 90.0, 30, 0.0)
            .iter()
            .enumerate()
            .map(|(i, q)| [q[0], q[1], -(i as f64).powi(2) * 0.01])
            .collect();
        moves.push(Move::RapidXy { to: [15.0, 5.0] });
        moves.extend(feeds(&spiral));
        assert_eq!(fit_arcs(&moves, ARC_FIT_TOLERANCE), moves);
    }

    #[test]
    fn a_ramp_round_a_curve_becomes_a_helical_arc() {
        // A quarter circle going down evenly, then on level, then a plunge.
        let mut points: Vec<[f64; 3]> = on_circle(0.0, 90.0, 30, 0.0)
            .iter()
            .enumerate()
            .map(|(i, q)| [q[0], q[1], -1.0 - (i as f64) * 0.01])
            .collect();
        let foot = points[30];
        points.extend(on_circle(90.0, 180.0, 30, foot[2]).into_iter().skip(1));
        let end = points[60];
        points.push([end[0], end[1], end[2] - 0.5]);
        let fitted = fit_arcs(&feeds(&points), ARC_FIT_TOLERANCE);
        // The rapid, the ramp, the level quarter and the plunge.
        assert_eq!(fitted.len(), 4, "{fitted:?}");
        let Move::Arc { to, center, clockwise, .. } = &fitted[1] else {
            panic!("not an arc: {:?}", fitted[1]);
        };
        assert_eq!(*to, foot);
        assert!((center[0] - 5.0).abs() < 1e-6 && (center[1] - 5.0).abs() < 1e-6 && !clockwise);
        assert!(matches!(&fitted[2], Move::Arc { to, .. } if *to == end));
        assert!(matches!(&fitted[3], Move::Feed { to, .. } if to[2] == end[2] - 0.5));

        // A ramp so gentle that it is within a hair of level still ends where
        // the level cut begins: the level arc is as it would be alone.
        let mut gentle: Vec<[f64; 3]> = on_circle(0.0, 20.0, 10, 0.0)
            .iter()
            .enumerate()
            .map(|(i, q)| [q[0], q[1], -1.0 - (i as f64) * 0.0002])
            .collect();
        let knee = gentle[10];
        gentle.extend(on_circle(20.0, 90.0, 30, knee[2]).into_iter().skip(1));
        let fitted = fit_arcs(&feeds(&gentle), ARC_FIT_TOLERANCE);
        assert_eq!(fitted.len(), 3, "{fitted:?}");
        assert!(matches!(&fitted[1], Move::Arc { to, .. } if *to == knee));
        let alone = fit_arcs(&feeds(&gentle[10..]), ARC_FIT_TOLERANCE);
        assert_eq!(fitted[2], alone[1]);

        // Back and forth along the same curve, as a ramp too short for its
        // drop goes: an arc each way, turning where the cut did.
        let there: Vec<[f64; 3]> = on_circle(0.0, 40.0, 20, 0.0)
            .iter()
            .enumerate()
            .map(|(i, q)| [q[0], q[1], -(i as f64) * 0.01])
            .collect();
        let mut zigzag = there.clone();
        zigzag.extend(
            there
                .iter()
                .rev()
                .skip(1)
                .enumerate()
                .map(|(i, q)| [q[0], q[1], -0.2 - (i as f64 + 1.0) * 0.01]),
        );
        let fitted = fit_arcs(&feeds(&zigzag), ARC_FIT_TOLERANCE);
        assert_eq!(fitted.len(), 3, "{fitted:?}");
        assert!(matches!(&fitted[1], Move::Arc { to, clockwise: false, .. } if *to == there[20]));
        assert!(matches!(&fitted[2], Move::Arc { to, clockwise: true, .. } if (to[2] + 0.4).abs() < 1e-9));
    }

    #[test]
    fn a_path_knows_the_angle_it_stands_at() {
        let mut path = PathBuilder::new(30.0);
        path.start_tool(1, 9000);
        assert_eq!(path.angle(), None);
        path.turn_to(90.0);
        path.rapid_to([5.0, 0.0], 8.0);
        path.feed_turn_to([5.0, 0.0, 8.0], 500.0, 200.0);
        assert_eq!((path.angle(), path.position()), (Some(500.0), Some([5.0, 0.0, 8.0])));
        // The angle it is at already: a plain cut, and none where nothing moves.
        path.feed_turn_to([9.0, 0.0, 8.0], 500.0, 200.0);
        path.feed_turn_to([9.0, 0.0, 8.0], 500.0, 200.0);
        // A turn alone is made with the tool up.
        path.turn_to(0.0);
        let turned = [
            Move::FeedTurn { to: [5.0, 0.0, 8.0], a: 500.0, feed: 200.0 },
            Move::Feed { to: [9.0, 0.0, 8.0], feed: 200.0 },
            Move::Rapid { to: [9.0, 0.0, 30.0] },
            Move::Turn { a: 0.0 },
        ];
        path.start_tool(2, 9000);
        assert_eq!(path.angle(), None);
        let moves = path.finish();
        let at = moves.iter().position(|m| matches!(m, Move::FeedTurn { .. })).unwrap();
        assert_eq!(moves[at..at + 4], turned);
    }

    #[test]
    fn a_path_called_back_stands_within_one_turn() {
        let mut path = PathBuilder::new(20.0);
        path.start_tool(1, 12000);
        path.unwind();
        path.turn_to(30.0);
        path.rapid_to([5.0, 0.0], 8.0);
        path.feed_turn_to([5.0, 0.0, 8.0], -1000.5, 200.0);
        path.unwind();
        assert_eq!((path.angle(), path.position()), (Some(-280.5), Some([5.0, 0.0, 20.0])));
        let ends = path.finish();
        assert_eq!(ends[ends.len() - 3..], [Move::Rapid { to: [5.0, 0.0, 20.0] }, Move::Unwind, Move::SpindleOff]);
        assert_eq!(ends.iter().filter(|m| matches!(m, Move::Unwind)).count(), 1);
    }

    #[test]
    #[should_panic(expected = "before any angle was said")]
    fn a_cut_that_turns_before_any_angle_is_said_panics() {
        let mut path = PathBuilder::new(30.0);
        path.start_tool(1, 9000);
        path.rapid_to([5.0, 0.0], 8.0);
        path.feed_turn_to([5.0, 0.0, 8.0], 90.0, 200.0);
    }

    /// Straight cuts on a line and on a circle, each broken by a cut that
    /// turns: it stays as it is, and nothing is joined across it.
    #[test]
    fn nothing_is_joined_across_a_cut_that_turns_nor_across_an_unwinding() {
        for (points, middle) in [(on_circle(0.0, 90.0, 40, -1.0), 20), ((0..=40).map(|i| [f64::from(i), 0.5 * f64::from(i), -1.0]).collect(), 20)] {
            let mut moves = feeds(&points);
            moves[middle] = Move::FeedTurn { to: points[middle], a: 30.0, feed: 600.0 };
            let made = thin(&fit_arcs(&moves, ARC_FIT_TOLERANCE), THIN_TOLERANCE);
            assert_eq!(made.len(), 4, "{made:?}");
            assert_eq!(made[2], moves[middle]);
            assert!(matches!(made[1], Move::Arc { to, .. } | Move::Feed { to, .. } if to == points[middle - 1]));
            let moved = measured_from(&made, [3.0, 0.0, 0.0]);
            assert!(matches!(moved[2], Move::FeedTurn { to, a: 30.0, feed: 600.0 } if (to[0] - points[middle][0] + 3.0).abs() < 6e-4));

            moves.insert(middle, Move::Unwind);
            let made = thin(&fit_arcs(&moves, ARC_FIT_TOLERANCE), THIN_TOLERANCE);
            assert_eq!((made.len(), &made[2]), (5, &Move::Unwind));
        }
    }

    #[test]
    fn points_that_add_nothing_to_a_cut_are_left_out() {
        // A ramp along a line in pieces of a few thousandths, with a corner
        // at its end and a wobble of a thousandth on the way.
        let mut points: Vec<[f64; 3]> = (0..=1000)
            .map(|i| {
                let s = i as f64 * 0.005;
                let wobble = if i % 2 == 1 { 0.001 } else { 0.0 };
                [s, wobble, -s * 0.1]
            })
            .collect();
        points.push([5.0, 3.0, -0.5]);
        let moves = feeds(&points);
        let thinned = thin(&moves, THIN_TOLERANCE);
        assert!(thinned.len() <= 6, "{} moves", thinned.len());
        assert_eq!(thinned.last(), moves.last());
        // Every point left out is where the tool still goes, to the tolerance.
        let kept: Vec<[f64; 3]> = thinned
            .iter()
            .map(|m| match m {
                Move::Rapid { to } | Move::Feed { to, .. } => *to,
                other => panic!("{other:?}"),
            })
            .collect();
        for q in &points {
            let off = kept
                .windows(2)
                .map(|w| point_segment_distance3(*q, w[0], w[1]))
                .fold(f64::INFINITY, f64::min);
            assert!(off <= THIN_TOLERANCE + 1e-12, "{q:?} is {off} off");
        }
    }

    #[test]
    fn turning_points_feeds_and_curves_are_kept() {
        // Back and forth along one line, going down: every turn stays.
        let zigzag = feeds(&[
            [0.0, 0.0, 0.0],
            [3.0, 0.0, -0.1],
            [6.0, 0.0, -0.2],
            [3.0, 0.0, -0.3],
            [0.0, 0.0, -0.4],
            [6.0, 0.0, -0.4],
            [0.0, 0.0, -0.4],
        ]);
        let thinned = thin(&zigzag, THIN_TOLERANCE);
        let ends: Vec<[f64; 3]> = thinned
            .iter()
            .skip(1)
            .map(|m| match m {
                Move::Feed { to, .. } => *to,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            ends,
            [
                [6.0, 0.0, -0.2],
                [0.0, 0.0, -0.4],
                [6.0, 0.0, -0.4],
                [0.0, 0.0, -0.4]
            ]
        );

        // A change of feed on one line is not joined across.
        let moves = vec![
            Move::Rapid {
                to: [0.0, 0.0, 1.0],
            },
            Move::Feed {
                to: [0.0, 0.0, 0.0],
                feed: 100.0,
            },
            Move::Feed {
                to: [0.0, 0.0, -1.0],
                feed: 100.0,
            },
            Move::Feed {
                to: [0.0, 0.0, -2.0],
                feed: 50.0,
            },
        ];
        assert_eq!(thin(&moves, THIN_TOLERANCE).len(), 3);

        // A curve whose pieces are further from their chords than the
        // tolerance keeps them, and arcs and other moves pass through.
        let mut curve = feeds(&on_circle(0.0, 90.0, 30, -1.0));
        curve.push(Move::Arc {
            to: [5.0, 25.0, -1.0],
            center: [5.0, 20.0],
            clockwise: false,
            feed: 600.0,
        });
        curve.push(Move::ToolChange { number: 2 });
        assert_eq!(thin(&curve, THIN_TOLERANCE), curve);
    }
}
