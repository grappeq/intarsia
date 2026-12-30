//! The middle of a hollow in the sheet: the longest way through its medial axis.
//!
//! The axis of a narrow strip runs along its middle, and at each end goes on into the
//! corners, or to the tip of a rounded end. The way is ended where the widest round
//! tool that fits stands. At an open end the strip is first drawn on past it, so that
//! the way comes straight up to it, and the way is then cut off there.

use std::collections::HashMap;

use super::{skin::RimPoint, No};
use crate::geom::boolean::union;
use crate::geom::medial::medial_axis;
use crate::geom::simplify::simplify_ring;
use crate::geom::{distance, length, ring_area, Point, Region, Ring};
use crate::import::join::thin;

/// How far the points left out of the rim, and of the middle, may lie off it.
const OFF: f64 = 0.001;
/// The way goes on towards an end while the room beside it shrinks by less than this
/// for each mm: into a run-out, and not into the corner of a flat end.
const SHRINKS: f64 = 0.25;
/// Towards an end a hollow narrows where it has less than this of the room it has a
/// quarter of its width before.
const FULL: f64 = 0.995;

pub(super) struct Middle {
    /// In the sheet, both in mm, X rising.
    pub line: Vec<Point>,
    pub width: f64,
    pub open: [bool; 2],
}

/// The middle of the hollow with this rim, the angles of it times `radius`.
pub(super) fn middle(rim: &[RimPoint], radius: f64) -> Result<Middle, No> {
    let mut rim: Vec<(Point, bool)> = rim.iter().map(|([x, angle, _], open)| ([*x, angle * radius], *open)).collect();
    let ends = [run_on(&mut rim, 1.0), run_on(&mut rim, -1.0)];
    let ring: Ring = rim.iter().map(|(p, _)| *p).collect();
    if !ring.iter().flatten().all(|v| v.is_finite()) {
        return Err(No::Tangled);
    }
    // At an upright wall the rim may cross itself by a hair: what it goes round there is left out.
    let whole = union(&[Region::new(simplify_ring(&ring, OFF))]).into_iter().map(|region| region.outer).max_by(|a, b| ring_area(a).abs().total_cmp(&ring_area(b).abs()));
    let Ok(edges) = medial_axis(&Region::new(whole.unwrap_or_default())) else { return Err(No::Tangled) };

    let mut nodes: Vec<(Point, f64)> = Vec::new();
    let mut known = HashMap::new();
    let mut node = |p: Point, room: f64| {
        *known.entry(p.map(f64::to_bits)).or_insert_with(|| {
            nodes.push((p, room));
            nodes.len() - 1
        })
    };
    let pairs: Vec<[usize; 2]> = edges.iter().map(|e| [node(e.a, e.ra), node(e.b, e.rb)]).collect();
    let mut next = vec![Vec::new(); nodes.len()];
    for [a, b] in pairs {
        next[a].push(b);
        next[b].push(a);
    }
    let Some(widest) = (0..nodes.len()).max_by(|a, b| nodes[*a].1.total_cmp(&nodes[*b].1)) else { return Err(No::Groove) };
    let from = furthest(&nodes, &next, &[widest]).0;
    let (_, _, way) = furthest(&nodes, &next, &[from]);
    let (_, beside, _) = furthest(&nodes, &next, &way);

    let mut way: Vec<(Point, f64)> = way.into_iter().map(|i| nodes[i]).collect();
    if way[0].0[0] > way[way.len() - 1].0[0] {
        way.reverse();
    }
    let room = middling(&way);
    for _ in 0..2 {
        end_well(&mut way, room);
        way.reverse();
    }
    let width = 2.0 * middling(&way);
    for end in &ends {
        match end {
            Some([a, b]) => cut_at(&mut way, *a, *b),
            None => straighten(&mut way, width),
        }
        way.reverse();
    }
    let long = walk(&way)[way.len() - 1];
    // With half a width past each closed end of it.
    if long + ends.iter().filter(|end| end.is_none()).count() as f64 * width / 2.0 <= 2.0 * width {
        return Err(No::Groove);
    }
    let mut line: Vec<Point> = Vec::new();
    for p in thin(&way.iter().map(|(p, _)| *p).collect::<Vec<_>>(), OFF) {
        match line.last() {
            Some(last) if p[0] < last[0] - 0.01 => return Err(No::Tangled),
            Some(last) if p[0] <= last[0] => {}
            _ => line.push(p),
        }
    }
    // An arm off to the side that is longer than the hollow is wide belongs to another.
    if beside > 1.5 * width {
        return Err(No::Tangled);
    }
    // Straight round the bar, as a short flat lies.
    if way[way.len() - 1].0[0] - way[0].0[0] < 0.01 * long {
        return Err(No::Groove);
    }
    Ok(Middle { line, width, open: ends.map(|end| end.is_some()) })
}

/// Draws the hollow on past its lowest end (`way` 1) or its highest (-1) where that is
/// open, the way its two walls come up to it and as far as the opening is long. Gives
/// the opening's two ends.
fn run_on(rim: &mut Vec<(Point, bool)>, way: f64) -> Option<[Point; 2]> {
    let n = rim.len();
    let tip = (0..n).min_by(|a, b| (way * rim[*a].0[0]).total_cmp(&(way * rim[*b].0[0])))?;
    let past = (0..n).find(|i| !rim[(tip + i) % n].1)?;
    let before = (0..n).find(|i| !rim[(tip + n - 1 - i) % n].1)?;
    if past + before == 0 {
        return None;
    }
    // From the far end of the opening, along the walls and back to its near end.
    rim.rotate_left((tip + past) % n);
    rim.truncate(n + 1 - past - before);
    let (a, b) = (rim[0].0, rim[rim.len() - 1].0);
    let long = distance(a, b);
    let back = [walked(rim.iter().map(|p| p.0), long / 4.0), walked(rim.iter().rev().map(|p| p.0), long / 4.0)];
    let on = [0, 1].map(|i| a[i] + b[i] - back[0][i] - back[1][i]);
    let by = long / length(on[0], on[1]);
    rim[0].1 = false;
    rim.extend([b, a].map(|p| ([p[0] + on[0] * by, p[1] + on[1] * by], false)));
    Some([a, b])
}

/// The point `far` along a line of points.
fn walked(points: impl Iterator<Item = Point>, far: f64) -> Point {
    let (mut last, mut left) = (None, far);
    for p in points {
        if let Some(from) = last {
            let step = distance(from, p);
            if step >= left {
                return [0, 1].map(|i| from[i] + (p[i] - from[i]) * (left / step));
            }
            left -= step;
        }
        last = Some(p);
    }
    last.unwrap_or_default()
}

/// The node furthest from the given ones along the axis, how far that is, and the way
/// to it.
fn furthest(nodes: &[(Point, f64)], next: &[Vec<usize>], from: &[usize]) -> (usize, f64, Vec<usize>) {
    let mut reached: Vec<Option<(f64, usize)>> = vec![None; nodes.len()];
    let mut open: Vec<(usize, f64)> = from.iter().map(|i| (*i, 0.0)).collect();
    from.iter().for_each(|i| reached[*i] = Some((0.0, *i)));
    let mut most = (from[0], 0.0);
    while let Some((at, far)) = open.pop() {
        if far > most.1 {
            most = (at, far);
        }
        for to in &next[at] {
            if reached[*to].is_none() {
                let far = far + distance(nodes[at].0, nodes[*to].0);
                reached[*to] = Some((far, at));
                open.push((*to, far));
            }
        }
    }
    let mut way = vec![most.0];
    while let Some((_, before)) = reached[way[way.len() - 1]].filter(|(far, _)| *far > 0.0) {
        way.push(before);
    }
    (most.0, most.1, way)
}

/// How far along the way each of its points is.
fn walk(way: &[(Point, f64)]) -> Vec<f64> {
    let mut far = 0.0;
    let on = way.windows(2).map(|w| { far += distance(w[0].0, w[1].0); far });
    [0.0].into_iter().chain(on).collect()
}

/// The room beside the way that half of its length has less of.
fn middling(way: &[(Point, f64)]) -> f64 {
    let mut pieces: Vec<(f64, f64)> = way.windows(2).map(|w| ((w[0].1 + w[1].1) / 2.0, distance(w[0].0, w[1].0))).collect();
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = pieces.iter().map(|(_, long)| long).sum::<f64>() / 2.0;
    let mut sum = 0.0;
    pieces.iter().find(|(_, long)| { sum += long; sum >= half }).map_or(0.0, |(room, _)| *room)
}

/// Takes off the first of the way, where it only goes on into a corner or a tip.
/// What comes after a stretch as long as `room` with nothing better is not its end.
fn end_well(way: &mut Vec<(Point, f64)>, room: f64) {
    let far = walk(way);
    let mut best = (f64::MIN, 0);
    for i in 0..way.len() {
        let worth = way[i].1 - SHRINKS * far[i];
        if worth > best.0 {
            best = (worth, i);
        } else if far[i] - far[best.1] > room {
            break;
        }
    }
    way.drain(..best.1);
}

/// Has the first of the way, where the hollow narrows, go straight on from before that,
/// but from no more than two widths back. A slanted groove narrows at a chamfer to one
/// side first, and turns the way aside.
fn straighten(way: &mut Vec<(Point, f64)>, width: f64) {
    let far = walk(way);
    let before = |i: usize| (i..far.len()).find(|j| far[*j] > far[i] + width / 4.0);
    let narrows = |i: usize| before(i).is_some_and(|before| way[i].1 < FULL * way[before].1);
    let full = (0..way.len()).find(|i| !narrows(*i)).map_or(0.0, |i| far[i]).min(2.0 * width);
    if full > 0.0 {
        let [from, back] = [full, full + width].map(|far| walked(way.iter().map(|p| p.0), far));
        let end = [0, 1].map(|k| from[k] + (from[k] - back[k]) * full / distance(from, back));
        way.splice(..far.partition_point(|far| *far < full), [end, from].map(|p| (p, width / 2.0)));
    }
}

/// Cuts off the first of the way, up to where it crosses the line through `a` and `b`.
fn cut_at(way: &mut Vec<(Point, f64)>, a: Point, b: Point) {
    let off = |p: Point| (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0]);
    let Some(i) = way.windows(2).position(|w| off(w[0].0) * off(w[1].0) <= 0.0) else { return };
    let ((p, room), (q, _)) = (way[i], way[i + 1]);
    let s = off(p) / (off(p) - off(q));
    way[i] = ([0, 1].map(|k| p[k] + s * (q[k] - p[k])), room);
    way.drain(..i);
}
