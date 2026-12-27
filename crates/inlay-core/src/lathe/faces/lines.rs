//! Where lines along the bar go over picked faces: at which angles of the bar, and where
//! across it.
//!
//! - **A curved face** takes them at angles so close that what stands between two of them is
//!   at most the ridge. Outside a curve the flats of two lines meet over it; in a hollow the
//!   mill's rim cuts, and leaves a step from one line to the next.
//! - **At each angle** they go over what of the face is up there, as far as the lines beside
//!   it: one line over its middle, or side by side by the stepover where it is wider than the
//!   mill reaches. Where it leans along the bar the round rim cuts, and a line reaches no
//!   further to its side than where that leaves the ridge.
//! - **Beside a wall, a boss or in a corner** those may miss some of a face that the mill does
//!   reach ([`super::reached`]): it takes lines of its own for that, and a line that then comes
//!   to none of the face is left out.
//! - **At the foot of a wall** that lines end at, between two of them, it takes short ones
//!   ([`super::foot`]).
//! - **How low a line goes is not said here**: that is [`Tip::height`]'s, along all of it.

use super::groups::Group;
use super::look::{turned_by, within_a_turn, Bend, Face, Piece};
use super::reached::{apart, places, Search, OFF, STAYS};
use super::tip::{Stand, Tip};
use super::Turned;
use crate::toolpath::P3;

/// How much less than its radius a mill's flat is taken to reach to its side, mm.
const EDGE: f64 = 0.01;
/// The least and the most the bar is turned from one line to the next, degrees.
const STEP: [f64; 2] = [0.01, 45.0];
/// The same where how a face bends is not known.
const UNKNOWN: f64 = 1.0;
/// The most lines a face is given for what its own leave.
const MENDS: usize = 400;
/// So many times in a row the mill reaches none of the places asked, and no more are asked.
const MISSED: usize = 3;
/// By how much at the least a mill is to be over a face, mm.
const OVER: f64 = 0.005;
/// Two lines nearer than this are one: degrees, and mm across.
const ONE: [f64; 2] = [1e-3, 1e-3];

/// A flat end mill and how it is to go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mill {
    pub radius: f64,
    /// The most that may stand between two lines, mm.
    pub ridge: f64,
    /// The most from one line to the next across a level face, mm.
    pub stepover: f64,
    /// Where along the bar its middle may be, by what holds the bar.
    pub along: [f64; 2],
    /// Whether it takes lines for the feet of walls too: what a roughing leaves there is the
    /// finish's to cut.
    pub feet: bool,
}

/// A line along the bar, which is held still for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// The angle of the bar, counted on from where the group begins, so that from line to line
    /// it only grows: past 360 where the group is.
    pub angle: f64,
    /// Where the mill's middle is across the bar.
    pub across: f64,
    /// From where to where what it cuts of the faces goes. The mill reaches past it by its
    /// radius where the part and what holds the bar let it.
    pub along: [f64; 2],
}

/// The lines over the faces of a `group` of `faces`, by their angle and then from the front to
/// the back.
pub fn lines(tip: &Tip, faces: &[Face], group: &Group, mill: &Mill) -> Vec<Line> {
    let search = Search { tip, radius: mill.radius, along: mill.along };
    let mut all: Vec<Line> = Vec::new();
    for member in &group.faces {
        let Some(face) = faces.get(member.face) else { continue };
        let Some(span) = face.span else { continue };
        // The face's own angles, and the group's.
        let on = member.from - span.from;
        let mut own = over(face, mill);
        mend(&search, face, &mut own);
        if mill.feet {
            super::foot::mend(&search, face, &mut own);
        }
        all.extend(own.into_iter().map(|line| Line { angle: line.angle + on, ..line }));
    }
    all.sort_by(|a, b| a.angle.total_cmp(&b.angle).then(a.across.total_cmp(&b.across)));
    let mut out: Vec<Line> = Vec::new();
    for line in all {
        let same = |one: &&mut Line| line.angle - one.angle <= ONE[0] && (line.across - one.across).abs() <= ONE[1];
        match out.iter_mut().rev().take_while(|one| line.angle - one.angle <= ONE[0]).find(same) {
            Some(one) => one.along = [one.along[0].min(line.along[0]), one.along[1].max(line.along[1])],
            None => out.push(line),
        }
    }
    out
}

/// The lines over a face by how it bends and how wide it is.
fn over(face: &Face, mill: &Mill) -> Vec<Line> {
    let angles = angles(face, mill);
    let all_round = face.span.is_some_and(|span| span.turns >= 360.0);
    let mut out = Vec::new();
    for (i, &angle) in angles.iter().enumerate() {
        // As far as the lines beside it, all of a flat face.
        let before = if i > 0 { angle - angles[i - 1] } else if all_round { angle + 360.0 - angles[angles.len() - 1] } else { 0.0 };
        let after = if i + 1 < angles.len() { angles[i + 1] - angle } else if all_round { angles[0] + 360.0 - angle } else { 0.0 };
        let off = |piece: &Piece| piece.angle.map(|up| turned_by(up - angle));
        let nearest = face.pieces.iter().filter_map(off).map(f64::abs).fold(f64::INFINITY, f64::min) + 1e-3;
        let up = |piece: &&Piece| angles.len() == 1 || off(piece).is_some_and(|off| off.abs() <= nearest || (-before..=after).contains(&off));
        let turned = Turned::to(angle);
        let (mut along, mut across, mut leans) = ([f64::INFINITY, f64::NEG_INFINITY], [f64::INFINITY, f64::NEG_INFINITY], 0.0f64);
        for piece in face.pieces.iter().filter(up) {
            leans = leans.max(piece.out[0].abs());
            for p in piece.triangle.map(|p| turned.of(p)) {
                along = [along[0].min(p[0]), along[1].max(p[0])];
                across = [across[0].min(p[1]), across[1].max(p[1])];
            }
        }
        let wide = across[1] - across[0];
        let half = reaches(mill, leans);
        if wide <= 2.0 * half {
            // Of narrow flats the mill covers all wherever over them it is: there it follows
            // the curve they stand for, and does not go from the middle of one to the next.
            let smooth = if angles.len() > 1 && wide <= half { on_the_curve(face, angle) } else { None };
            let middle = smooth.map_or((across[0] + across[1]) / 2.0, |at| at.clamp(across[0], across[1]));
            out.push(Line { angle, across: middle, along });
            continue;
        }
        let between = wide - 2.0 * half;
        let count = (between / mill.stepover.min(2.0 * half)).ceil().clamp(1.0, 1e5) as usize;
        out.extend((0..=count).map(|k| Line { angle, across: across[0] + half + between * k as f64 / count as f64, along }));
    }
    out
}

/// Where across the bar, turned to `angle`, the curve is up that the flats of a face stand for:
/// between the middles of those up just before and just after, by how near each is. None where
/// it has none on one side.
fn on_the_curve(face: &Face, angle: f64) -> Option<f64> {
    let turned = Turned::to(angle);
    let off = |piece: &Piece| piece.angle.map(|up| turned_by(up - angle));
    let beside = |way: f64| {
        let far = face.pieces.iter().filter_map(off).map(|off| off * way).filter(|off| *off >= 0.0).fold(f64::INFINITY, f64::min);
        let there = face.pieces.iter().filter(|piece| off(piece).is_some_and(|off| (off * way - far).abs() <= 1e-3));
        let [low, high] = there.flat_map(|piece| piece.triangle.map(|p| turned.of(p)[1])).fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], y| [low.min(y), high.max(y)]);
        (low <= high).then_some(((low + high) / 2.0, far))
    };
    let ((before, back), (after, on)) = (beside(-1.0)?, beside(1.0)?);
    Some(if back + on > 0.0 { (before * on + after * back) / (back + on) } else { before })
}

/// How far to its side a line cuts a face to within the ridge, that leans along the bar by an
/// angle of this sine: its rim there is the further behind the more it is to the side.
fn reaches(mill: &Mill, leans: f64) -> f64 {
    let most = (mill.radius - EDGE).max(mill.radius / 2.0);
    let behind = mill.ridge / leans.max(1e-9);
    if behind >= mill.radius { most } else { (behind * (2.0 * mill.radius - behind)).sqrt().min(most) }
}

/// The angles at which a face takes lines, from the first it is up at to the last.
fn angles(face: &Face, mill: &Mill) -> Vec<f64> {
    let Some(span) = face.span else { return Vec::new() };
    let mut out = vec![span.from];
    if span.turns == 0.0 {
        return out;
    }
    let steps: Vec<(&Bend, f64)> = face.bends.iter().map(|bend| (bend, step(bend, mill))).collect();
    let mut at = span.from;
    while at < span.to() - 1e-6 {
        let mut by = if steps.is_empty() { UNKNOWN } else { STEP[1] };
        for (bend, most) in &steps {
            // Where it is, and all round by a whole turn on and back too.
            for on in if span.turns >= 360.0 { [0.0, 360.0, -360.0] } else { [0.0; 3] } {
                let begins = bend.from + on - at;
                if begins < by && bend.to + on > at {
                    by = by.min(most.max(begins));
                }
            }
        }
        at = (at + by.max(STEP[0])).min(span.to());
        out.push(at);
    }
    if span.turns >= 360.0 {
        // The last is the first again.
        out.pop();
    }
    out
}

/// How far the bar may turn from one line to the next where a face bends so, degrees.
fn step(bend: &Bend, mill: &Mill) -> f64 {
    let (r, ridge) = (bend.radius, mill.ridge);
    // The flats of two lines meet so much over the curve between them.
    let outside = 2.0 * (r / (r + ridge)).acos();
    let by = if !bend.hollow {
        outside
    } else if mill.radius >= r {
        // It does not fit.
        ridge / mill.radius
    } else {
        // How deep the hollow is under the mill's middle with its rim on both sides of it, and
        // how steep it is where the rim is.
        let steep = (mill.radius / r).asin();
        if r * (1.0 - steep.cos()) <= ridge { steep.min(outside) } else { ridge / (r * steep.tan()) }
    };
    by.to_degrees().clamp(STEP[0], STEP[1])
}

/// Gives a face lines for what its own leave of it and the mill does reach, and leaves out
/// those of its own that then come to none of it. Of the lines that come to some of what is
/// left the one that comes to the most of it is taken, then the next: one beside a wall comes
/// to all of a face, where one that just meets a corner from off its end does not.
fn mend(search: &Search, face: &Face, lines: &mut Vec<Line>) {
    let Some(span) = face.span else { return };
    let places = places(face);
    let own = lines.len();
    let alone = alone(face);
    // The line that came to a place comes to the next as a rule, which is beside it.
    let mut last: Option<Line> = None;
    let mut left: Vec<&(&Piece, P3)> = places.iter().filter(|(piece, p)| {
        if last.is_some_and(|line| comes_to(search, &line, *p)) {
            return false;
        }
        let up = |line: &Line| piece.angle.map_or(0.0, |up| turned_by(line.angle - up).abs());
        let mut nearest: Vec<&Line> = lines.iter().collect();
        nearest.sort_by(|a, b| up(a).total_cmp(&up(b)));
        last = nearest.into_iter().find(|line| comes_to(search, line, *p)).copied();
        last.is_none()
    }).collect();
    let mut missed = 0;
    while !left.is_empty() && lines.len() < own + MENDS {
        let asked: Vec<&(&Piece, P3)> = some_of(&left, 8);
        let mut may: Vec<Line> = Vec::new();
        for (piece, p) in &asked {
            for found in search.ways_to(face, piece, *p, 24).into_iter().filter(|found| is_over(&alone, found.angle, found.middle, search.radius)) {
                // All round the way found may be a whole turn off.
                let angle = if span.turns >= 360.0 { span.from + within_a_turn(found.angle - span.from) } else { found.angle };
                let line = Line { angle, across: found.middle[1], along: face.along };
                if !may.iter().any(|one| (one.angle - angle).abs() <= ONE[0] && (one.across - line.across).abs() <= ONE[1]) {
                    may.push(line);
                }
            }
        }
        let judged = some_of(&left, 60);
        let mut best: Option<(usize, Line)> = None;
        for line in may {
            let count = judged.iter().chain(&asked).filter(|(_, p)| comes_to(search, &line, *p)).count();
            if count > best.map_or(0, |(most, _)| most) {
                best = Some((count, line));
            }
        }
        match best {
            Some((_, mut line)) => {
                missed = 0;
                let mut along = [f64::INFINITY, f64::NEG_INFINITY];
                left.retain(|(_, p)| {
                    let come = comes_to(search, &line, *p);
                    if come {
                        along = [along[0].min(p[0]), along[1].max(p[0])];
                    }
                    !come
                });
                // No further than it is wanted: past the last place by as far as the next was,
                // and by so much that the mill has room to go in.
                let past = search.radius + apart(face);
                line.along = [(along[0] - past).max(face.along[0]), (along[1] + past).min(face.along[1])];
                lines.push(line);
            }
            // The mill does not reach these. Nor the others, where that is so time after time of
            // places all over what is left: what stays is said, or is for the next mill.
            None => {
                missed += 1;
                if missed == MISSED {
                    break;
                }
                left.retain(|one| !asked.iter().any(|asked| std::ptr::eq(*one, *asked)));
            }
        }
    }
    if lines.len() > own {
        // With its middle over the face: past its end the mill comes to the face's edge beside
        // a wall as well, and to no more of it.
        let within = [search.along[0].max(face.along[0]), search.along[1].min(face.along[1])];
        let over = Search { along: if within[0] <= within[1] { within } else { search.along }, ..*search };
        let mut at = 0;
        lines.retain(|line| {
            at += 1;
            at > own || places.iter().any(|(_, p)| comes_to(&over, line, *p))
        });
    }
}

/// A face without the rest of its part.
pub(super) fn alone(face: &Face) -> Tip {
    Tip::new(&face.triangles().collect::<Vec<_>>())
}

/// Whether a mill with its middle there is over a face that is `alone`, and not just beside it:
/// a line that is over none of a face is not cut, though its mill would come near enough to
/// the face's edge.
pub(super) fn is_over(alone: &Tip, angle: f64, middle: [f64; 2], radius: f64) -> bool {
    alone.height(angle, Stand::at(middle[0], middle[1], radius - OVER)).is_some()
}

/// So many of `all`, evenly spread, the first of them always.
fn some_of<T: Copy>(all: &[T], most: usize) -> Vec<T> {
    let count = all.len().min(most);
    (0..count).map(|i| all[i * all.len() / count]).collect()
}

/// Whether a line leaves no more of a place than counts as reached.
pub(super) fn comes_to(search: &Search, line: &Line, p: P3) -> bool {
    let at = Turned::to(line.angle).of(p);
    stands(search, line, at).into_iter().flatten().any(|middle| search.leaves_up_to(line.angle, middle, at, STAYS) <= STAYS)
}

/// What a line leaves at a place, the least of a few places of the mill along it; no longer
/// asked once it is `enough`. For the tests, which are after how much.
#[cfg(test)]
pub(super) fn left_by(search: &Search, line: &Line, p: P3, enough: f64) -> f64 {
    let at = Turned::to(line.angle).of(p);
    let mut least = f64::INFINITY;
    for middle in stands(search, line, at).into_iter().flatten() {
        least = least.min(search.leaves(line.angle, middle, at));
        if least <= enough {
            break;
        }
    }
    least
}

/// The few places of the mill's middle along a line at which it is asked what it leaves of a
/// place `at` it. None where the line goes by too far beside it.
fn stands(search: &Search, line: &Line, at: P3) -> Option<[[f64; 2]; 7]> {
    let aside = (at[1] - line.across).abs();
    if aside > search.radius + STAYS {
        return None;
    }
    let half = (search.radius * search.radius - aside * aside).max(0.0).sqrt();
    Some([0.0, half, -half, half + OFF, -half - OFF, half / 2.0, -half / 2.0].map(|by| [at[0] + by, line.across]))
}
