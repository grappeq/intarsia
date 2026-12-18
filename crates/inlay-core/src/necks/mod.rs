//! A part's flat area split at its narrow necks, so that a wide floor and
//! each notch joined to it are levels of their own, each picked and cut on
//! its own (see [`crate::project::FlatArea`]).
//!
//! An area, cut to its outline, is cut into pieces by straight lines across
//! its mouths:
//!
//! 1. A cut goes straight across a mouth, from a corner of the wall to a
//!    corner of the same wall (the same ring), where the area narrows to
//!    under [`NECK`] of the width of the wider piece behind it. The width
//!    of a piece is the widest circle that fits in it.
//! 2. The piece split off, the narrower of the two (of two wide ones, the
//!    smaller), is at least [`DEEP`] of the mouth's width deep, measured
//!    away from the mouth, and has at least [`FLOOR_AREA`].
//! 3. Both ends of the mouth are corners: the wall turns sharply into the
//!    area there, by [`CORNER_TURN`] at the end and at the points either
//!    side of it, within [`CORNER_SPAN`] of the mouth's width, that turn
//!    into the area too. A corner rounded in a short arc of points is cut
//!    across where the mouth is narrowest: of the cuts that qualify, the
//!    shortest is made first. No corners, no cut: a tapering floor stays
//!    whole.
//! 4. A neck between two wide floors is cut at each mouth, into two floors
//!    and the neck; a neck shorter than it is wide (the distance between
//!    the middles of its two mouths under the wider mouth's width) once,
//!    across its middle, from the middle of one wall to the middle of the
//!    other.
//! 5. Stays whole: the rounded end of a slot, which has no corners; a bay
//!    whose mouth is more than half the floor's width; a shallow step in a
//!    wall; a passage between an island and a wall, whose ends are on two
//!    rings; any mouth where a deeper shape of the part lies across the cut
//!    line for more than [`CROSSES`].
//! 6. A notch narrower than any tool is still a piece.
//!
//! The pieces meet edge to edge along the cuts, which run between points
//! the area has (or, across a short neck, points on its walls), so that
//! [`rejoined`] gives the area back point for point.

use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

use crate::geom::{distance, point_segment_distance, ring_area, Point, Region};
use crate::heights::AreaCut;
use crate::model::FLOOR_AREA;
use crate::project::FlatArea;

/// A mouth is a neck where it is narrower than this share of the width of
/// the wider piece behind it, the widest circle that fits in that piece:
/// under half. A bay whose mouth is wider stays part of its floor.
pub const NECK: f64 = 0.5;

/// The piece split off at a mouth is at least this share of the mouth's
/// width deep, measured away from the mouth: half. A shallower recess is a
/// step in the wall, and stays part of its floor.
pub const DEEP: f64 = 0.5;

/// A corner of the wall turns into the area by at least this, radians:
/// 60°. A square corner turns 90°; the bend where a floor tapers, less.
pub const CORNER_TURN: f64 = std::f64::consts::FRAC_PI_3;

/// How far along the wall either side of a mouth's end a corner may turn,
/// as a share of the mouth's width: a corner rounded over up to the
/// mouth's width each way is a corner, one rounded over more a taper.
pub const CORNER_SPAN: f64 = 1.0;

/// A cut line that runs through a deeper shape of the part for more than
/// this, mm, lies across it, and is not made: more than the thinning of
/// two outlines that meet along a line leaves between them.
pub const CROSSES: f64 = 0.01;

/// What the key of a piece of a split area puts after the key the area has
/// whole: `{key}/p@{x},{y}`.
pub const PIECE: &str = "/p@";

/// A point nearer a line than this lies on it, mm.
const ON: f64 = 1e-6;

/// A turn smaller than this, radians, is a straight line's rounding.
const HAIR: f64 = 1e-7;

/// The most pieces an area is cut into: past it an area is left as more
/// pieces would be, rather than worked on without end.
const MOST_PIECES: usize = 500;

/// The most work the search of one area may take, counted as the points
/// and the pairs of corners it looks at: some tenths of a second. An area
/// that needs more, as a wall of many hundreds of teeth or two long walls
/// curved in fine steps facing each other, stays whole, as every area was
/// before areas were split: its notches are not levels of their own.
pub const MOST_WORK: u64 = 60_000_000;

/// The work the search has taken, and how much it may: counted so, not
/// timed, so that the same area is split the same on every machine.
struct Work {
    used: Cell<u64>,
    most: u64,
}

impl Work {
    fn new(most: u64) -> Work {
        Work { used: Cell::new(0), most }
    }

    /// Counts `units` more; false once the work passes the most.
    fn spend(&self, units: usize) -> bool {
        self.used.set(self.used.get().saturating_add(units as u64));
        self.used.get() <= self.most
    }
}

/// The key of the area a piece of a split area is of: what stands before
/// [`PIECE`]. None for a key of an area kept whole.
pub fn whole_of(key: &str) -> Option<&str> {
    key.find(PIECE).map(|at| &key[..at])
}

/// The pieces `area` is cut into at its necks: the largest first, then the
/// others in a stable order along the largest one's rings, each piece
/// after the one it is joined to. The area itself, as it is, where nothing
/// is cut. `deeper` are the shapes of the part deeper than the area, which
/// no cut may cross.
pub fn split_at_necks(area: &Region, deeper: &[Region]) -> Vec<Region> {
    split_within(area, deeper, MOST_WORK, None).0
}

/// Where a point lies, as the order of the pieces goes by it: the same for
/// the same point of a part however the part is placed, as the model
/// file's axes are.
pub type Rank<'a> = &'a dyn Fn(Point) -> (i64, i64);

/// [`split_at_necks`], the pieces after the largest in the order they come
/// along its rings walked from the point of each ring that `rank` puts
/// least, the holes taken by that point too: so that their order does not
/// change as the part is turned or moved. Their rings still start where
/// the area's did.
pub fn split_at_necks_ranked(area: &Region, deeper: &[Region], rank: Rank) -> Vec<Region> {
    split_within(area, deeper, MOST_WORK, Some(rank)).0
}

/// [`split_at_necks`] with `most` the work it may take, and the work it
/// took. Where it takes more, the area as it is.
fn split_within(area: &Region, deeper: &[Region], most: u64, rank: Option<Rank>) -> (Vec<Region>, u64) {
    let work = Work::new(most);
    let pieces = split_with(area, deeper, &work, rank);
    (pieces, work.used.get())
}

fn split_with(area: &Region, deeper: &[Region], work: &Work, rank: Option<Rank>) -> Vec<Region> {
    let Some(mut net) = Net::of(area) else {
        return vec![area.clone()];
    };
    let whole = Piece {
        outer: net.rings[0].clone(),
        holes: net.rings[1..].to_vec(),
    };
    let blockers: Vec<(Region, Point, Point)> = deeper
        .iter()
        .filter(|r| r.outer.len() >= 3)
        .map(|r| {
            let (low, high) = bounds(&r.outer);
            (r.clone(), low, high)
        })
        .collect();
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut pieces = Vec::new();
    if split(&net, whole, &blockers, &mut cuts, &mut pieces, work).is_err() || work.used.get() > work.most || pieces.len() < 2 {
        return vec![area.clone()];
    }
    short_necks(&mut net, &mut pieces, &mut cuts, &blockers);
    ordered(&net, &pieces, &cuts, rank)
}

/// The points of an area and its rings, each its points' ids in order with
/// the area on their left: the outer counter-clockwise, the holes
/// clockwise.
struct Net {
    points: Vec<Point>,
    rings: Vec<Vec<usize>>,
    /// How many of the points are the area's own: those after are on its
    /// walls, where a short neck is cut across its middle.
    own: usize,
    /// Of each of the area's own points, its ring and its place in it.
    place: Vec<(usize, usize)>,
    /// Of each ring, how it turns along its length.
    walks: Vec<Walk>,
}

impl Net {
    fn of(area: &Region) -> Option<Net> {
        let mut points = Vec::new();
        let mut rings = Vec::new();
        let mut place = Vec::new();
        let mut walks = Vec::new();
        for (r, ring) in area.rings().enumerate() {
            let mut ring = ring.clone();
            ring.dedup();
            while ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            if ring.len() < 3 || ring_area(&ring).abs() < FLOOR_AREA / 1000.0 {
                return None;
            }
            if (ring_area(&ring) > 0.0) != (r == 0) {
                ring.reverse();
            }
            let ids: Vec<usize> = (points.len()..points.len() + ring.len()).collect();
            place.extend((0..ring.len()).map(|k| (r, k)));
            walks.push(Walk::of(&ring));
            points.extend(ring);
            rings.push(ids);
        }
        Some(Net {
            own: points.len(),
            points,
            rings,
            place,
            walks,
        })
    }

    fn at(&self, id: usize) -> Point {
        self.points[id]
    }

    /// Whether the area's own point `id` is a corner for a mouth `width`
    /// wide: the wall turns into the area there, and by [`CORNER_TURN`]
    /// within [`CORNER_SPAN`] of the width on one side of it.
    fn corner(&self, id: usize, width: f64, work: &Work) -> bool {
        if id >= self.own {
            return false;
        }
        let (r, k) = self.place[id];
        let walk = &self.walks[r];
        walk.right[k] > HAIR && walk.turned(k, CORNER_SPAN * width, work) >= CORNER_TURN
    }

    fn region(&self, piece: &Piece) -> Region {
        let ring = |ids: &Vec<usize>| ids.iter().map(|&id| self.points[id]).collect();
        Region::with_holes(ring(&piece.outer), piece.holes.iter().map(ring).collect())
    }
}

/// How a ring turns along its length: of each point, how much it turns
/// right there, radians (less than 0 to the left), and how far along the
/// ring it lies, taken three times over so that a run may go past its
/// start.
struct Walk {
    n: usize,
    right: Vec<f64>,
    along: Vec<f64>,
}

impl Walk {
    fn of(ring: &[Point]) -> Walk {
        let n = ring.len();
        let right: Vec<f64> = (0..n)
            .map(|k| {
                let (p, c, q) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
                let (a, b) = ([c[0] - p[0], c[1] - p[1]], [q[0] - c[0], q[1] - c[1]]);
                -cross(a, b).atan2(dot(a, b))
            })
            .collect();
        let mut along = Vec::with_capacity(3 * n);
        let mut at = 0.0;
        let mut first = Vec::with_capacity(n);
        for k in 0..n {
            first.push(at);
            at += distance(ring[k], ring[(k + 1) % n]);
        }
        let length = at;
        for round in 0..3 {
            along.extend(first.iter().map(|a| a + round as f64 * length));
        }
        Walk { n, right, along }
    }

    /// How much the ring turns right at point `k` and at the points next to
    /// it on either side, within `reach` of it, that turn right too: a
    /// corner, sharp or rounded in a run of points. A point that turns left
    /// or runs straight ends the run.
    fn turned(&self, k: usize, reach: f64, work: &Work) -> f64 {
        let n = self.n;
        let at = self.along[n + k];
        let mut sum = self.right[k];
        let mut back = n + k - 1;
        while back > k && at - self.along[back] <= reach + ON && self.right[back % n] > HAIR {
            sum += self.right[back % n];
            back -= 1;
        }
        let mut on = n + k + 1;
        while on < back + n && self.along[on] - at <= reach + ON && self.right[on % n] > HAIR {
            sum += self.right[on % n];
            on += 1;
        }
        work.spend(on - back);
        sum
    }
}

/// A piece of the area as it is cut: its rings as the ids of their points,
/// the outer counter-clockwise and the holes clockwise.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    outer: Vec<usize>,
    holes: Vec<Vec<usize>>,
}

impl Piece {
    fn rings(&self) -> impl Iterator<Item = &Vec<usize>> {
        std::iter::once(&self.outer).chain(&self.holes)
    }
}

/// A cut line weighed in a piece: how long, on which ring of it, between
/// which places of that ring.
#[derive(Debug, Clone, Copy)]
struct Line {
    width: f64,
    ring: usize,
    from: usize,
    to: usize,
}

/// The work passed the most: the search stops, and the area stays whole.
struct Spent;

/// Cuts `piece` at its narrowest mouth that the rule allows, and each of
/// the two pieces so made in turn, into `out`; the cut lines made, by the
/// ids of their ends, into `cuts`. Fails where the work passes the most.
fn split(net: &Net, piece: Piece, blockers: &[(Region, Point, Point)], cuts: &mut Vec<(usize, usize)>, out: &mut Vec<Piece>, work: &Work) -> Result<(), Spent> {
    if out.len() + 1 >= MOST_PIECES {
        out.push(piece);
        return Ok(());
    }
    let region = net.region(&piece);
    let size: usize = piece.rings().map(Vec::len).sum();
    for line in lines_in(net, &piece, &region, work)? {
        // Whole inside the piece, and across no deeper shape: weighed in
        // turn, the shortest first, as each costs the length of the rings.
        let ring = piece.rings().nth(line.ring).expect("the line's ring");
        let (u, v) = (ring[line.from], ring[line.to]);
        if !work.spend(size) {
            return Err(Spent);
        }
        if !inside(net, &piece, &region, u, v) || crosses(net.at(u), net.at(v), blockers) {
            continue;
        }
        let Some((a, b)) = cut(net, &piece, line) else {
            continue;
        };
        if splits_off(&a, &b, line.width, work)? {
            cuts.push((u, v));
            split(net, a.piece, blockers, cuts, out, work)?;
            split(net, b.piece, blockers, cuts, out, work)?;
            return Ok(());
        }
    }
    out.push(piece);
    Ok(())
}

/// Every line that may cut `piece`, whose rings are `region`, across a
/// mouth, the shortest first: from a corner of a ring to a corner of the
/// same ring, leaving each end into the piece. Whether it lies wholly
/// inside the piece, and across no deeper shape, is for [`split`] to weigh.
fn lines_in(net: &Net, piece: &Piece, region: &Region, work: &Work) -> Result<Vec<Line>, Spent> {
    // No piece of it is wider than it: a line too wide for a circle that
    // fits in it to be twice as wide cuts nothing off.
    let most = widest(region, work);
    let mut lines = Vec::new();
    for (r, ring) in piece.rings().enumerate() {
        // The area's own points where the wall turns into the area, in the
        // area as in this piece: an end of a line cut before turns no more.
        let n = ring.len();
        let mut corners: Vec<usize> = (0..n)
            .filter(|&k| {
                let (p, c, q) = (net.at(ring[(k + n - 1) % n]), net.at(ring[k]), net.at(ring[(k + 1) % n]));
                let here = -cross([c[0] - p[0], c[1] - p[1]], [q[0] - c[0], q[1] - c[1]]);
                ring[k] < net.own && here > 0.0 && net.walks[net.place[ring[k]].0].right[net.place[ring[k]].1] > HAIR
            })
            .collect();
        // Along x, so that only the pairs nearer than the widest line are
        // looked at.
        corners.sort_by(|a, b| net.at(ring[*a])[0].total_cmp(&net.at(ring[*b])[0]).then(a.cmp(b)));
        let reach = most * 2.0 * NECK;
        for (i, &one) in corners.iter().enumerate() {
            let x = net.at(ring[one])[0];
            for &other in &corners[i + 1..] {
                if net.at(ring[other])[0] - x >= reach {
                    break;
                }
                if !work.spend(1) {
                    return Err(Spent);
                }
                let (from, to) = (one.min(other), one.max(other));
                let (u, v) = (ring[from], ring[to]);
                let width = distance(net.at(u), net.at(v));
                if width < ON || width / (2.0 * NECK) >= most {
                    continue;
                }
                if !into(net, ring, from, net.at(v)) || !into(net, ring, to, net.at(u)) {
                    continue;
                }
                if !net.corner(u, width, work) || !net.corner(v, width, work) {
                    continue;
                }
                lines.push(Line { width, ring: r, from, to });
            }
        }
        if !work.spend(0) {
            return Err(Spent);
        }
    }
    lines.sort_by(|a, b| a.width.total_cmp(&b.width).then(a.ring.cmp(&b.ring)).then(a.from.cmp(&b.from)).then(a.to.cmp(&b.to)));
    Ok(lines)
}

/// Whether a line from point `k` of `ring` toward `to` leaves it into the
/// area, between the two edges that meet there, and along neither.
fn into(net: &Net, ring: &[usize], k: usize, to: Point) -> bool {
    let n = ring.len();
    let (p, c, q) = (net.at(ring[(k + n - 1) % n]), net.at(ring[k]), net.at(ring[(k + 1) % n]));
    let out = [q[0] - c[0], q[1] - c[1]];
    let back = [p[0] - c[0], p[1] - c[1]];
    let toward = [to[0] - c[0], to[1] - c[1]];
    let sweep = |a: Point, b: Point| {
        let angle = cross(a, b).atan2(dot(a, b));
        if angle < 0.0 { angle + std::f64::consts::TAU } else { angle }
    };
    let wedge = sweep(out, back);
    let at = sweep(out, toward);
    at > HAIR && at < wedge - HAIR
}

/// Whether the line between points `u` and `v` of `piece` lies inside it,
/// touching its rings nowhere but at its ends.
fn inside(net: &Net, piece: &Piece, region: &Region, u: usize, v: usize) -> bool {
    let (a, b) = (net.at(u), net.at(v));
    for ring in piece.rings() {
        let n = ring.len();
        for k in 0..n {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            if p == u || p == v || q == u || q == v {
                continue;
            }
            if touch(a, b, net.at(p), net.at(q)) {
                return false;
            }
        }
    }
    let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    region.contains(middle) && region.distance_to_boundary(middle) > ON
}

/// Whether two segments meet, or come within [`ON`] of each other.
fn touch(a: Point, b: Point, p: Point, q: Point) -> bool {
    if a[0].min(b[0]) > p[0].max(q[0]) + ON
        || p[0].min(q[0]) > a[0].max(b[0]) + ON
        || a[1].min(b[1]) > p[1].max(q[1]) + ON
        || p[1].min(q[1]) > a[1].max(b[1]) + ON
    {
        return false;
    }
    let near = point_segment_distance(p, a, b)
        .min(point_segment_distance(q, a, b))
        .min(point_segment_distance(a, p, q))
        .min(point_segment_distance(b, p, q));
    if near <= ON {
        return true;
    }
    let side = |o: Point, d: Point, x: Point| cross([d[0] - o[0], d[1] - o[1]], [x[0] - o[0], x[1] - o[1]]);
    side(a, b, p).signum() * side(a, b, q).signum() < 0.0 && side(p, q, a).signum() * side(p, q, b).signum() < 0.0
}

/// Whether the line from `a` to `b` runs through one of the deeper shapes
/// for more than [`CROSSES`].
fn crosses(a: Point, b: Point, blockers: &[(Region, Point, Point)]) -> bool {
    let (low, high) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
    blockers
        .iter()
        .filter(|(_, l, h)| l[0] <= high[0] && l[1] <= high[1] && h[0] >= low[0] && h[1] >= low[1])
        .any(|(region, _, _)| length_inside(a, b, region) > CROSSES)
}

/// How much of the segment from `a` to `b` lies inside `region`, mm.
pub(crate) fn length_inside(a: Point, b: Point, region: &Region) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let mut at: Vec<f64> = vec![0.0, 1.0];
    for ring in region.rings() {
        let n = ring.len();
        for k in 0..n {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            let e = [q[0] - p[0], q[1] - p[1]];
            let across = cross(d, e);
            if across.abs() < 1e-15 {
                continue;
            }
            let w = [p[0] - a[0], p[1] - a[1]];
            let t = cross(w, e) / across;
            let s = cross(w, d) / across;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s) {
                at.push(t);
            }
        }
    }
    at.sort_by(f64::total_cmp);
    let length = distance(a, b);
    at.windows(2)
        .filter(|w| w[1] > w[0])
        .filter(|w| {
            // Along the region's ring is not inside it.
            let t = (w[0] + w[1]) / 2.0;
            let p = [a[0] + t * d[0], a[1] + t * d[1]];
            region.contains(p) && region.distance_to_boundary(p) > ON
        })
        .map(|w| (w[1] - w[0]) * length)
        .sum()
}

/// One of the two pieces a line cuts: the piece, and the line as it runs
/// with the piece on its left.
struct Side {
    piece: Piece,
    region: Region,
    from: Point,
    to: Point,
}

impl Side {
    fn of(net: &Net, piece: Piece, from: usize, to: usize) -> Side {
        Side {
            region: net.region(&piece),
            piece,
            from: net.at(from),
            to: net.at(to),
        }
    }

    /// How far it reaches from the line, square to it.
    fn depth(&self) -> f64 {
        let d = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let length = distance(self.from, self.to);
        self.region
            .rings()
            .flatten()
            .map(|p| cross(d, [p[0] - self.from[0], p[1] - self.from[1]]) / length)
            .fold(0.0, f64::max)
    }
}

/// The two pieces `line` cuts `piece` into: of a line on the outer ring,
/// the one along the ring from its start to its end and the other, each
/// with the holes that lie in it; of a line on a hole, the bay it closes
/// off and the rest, whose hole takes the line in place of the bay.
fn cut(net: &Net, piece: &Piece, line: Line) -> Option<(Side, Side)> {
    let ring = piece.rings().nth(line.ring)?;
    let (i, j) = (line.from, line.to);
    let (u, v) = (ring[i], ring[j]);
    let first: Vec<usize> = ring[i..=j].to_vec();
    let second: Vec<usize> = ring[j..].iter().chain(&ring[..=i]).copied().collect();
    let area = |ids: &[usize]| ring_area(&ids.iter().map(|&id| net.at(id)).collect::<Vec<_>>());
    let lies_in = |hole: &[usize], outer: &[usize]| {
        let outer = Region::new(outer.iter().map(|&id| net.at(id)).collect());
        hole.iter().map(|&id| net.at(id)).find(|p| outer.distance_to_boundary(*p) > ON).is_some_and(|p| outer.contains(p))
    };
    let others: Vec<&Vec<usize>> = piece.holes.iter().enumerate().filter(|(h, _)| *h + 1 != line.ring).map(|(_, h)| h).collect();
    if line.ring == 0 {
        if area(&first) <= 0.0 || area(&second) <= 0.0 {
            return None;
        }
        let holes_of = |outer: &[usize]| others.iter().filter(|h| lies_in(h, outer)).map(|h| (*h).clone()).collect::<Vec<_>>();
        let a = Piece { holes: holes_of(&first), outer: first };
        let b = Piece { holes: holes_of(&second), outer: second };
        if a.holes.len() + b.holes.len() != others.len() {
            return None;
        }
        // The first lies left of the line from its end back to its start.
        return Some((Side::of(net, a, v, u), Side::of(net, b, u, v)));
    }
    // The bay is wound as an outer ring is; the rest of the hole as a hole.
    let (bay, hole, bay_from, bay_to) = if area(&first) > 0.0 {
        (first, second, v, u)
    } else {
        (second, first, u, v)
    };
    if area(&bay) <= 0.0 || area(&hole) >= 0.0 {
        return None;
    }
    let (inner, outer): (Vec<&Vec<usize>>, Vec<&Vec<usize>>) = others.into_iter().partition(|h| lies_in(h, &bay));
    let a = Piece {
        outer: bay,
        holes: inner.into_iter().cloned().collect(),
    };
    let b = Piece {
        outer: piece.outer.clone(),
        holes: outer.into_iter().cloned().chain(std::iter::once(hole)).collect(),
    };
    Some((Side::of(net, a, bay_from, bay_to), Side::of(net, b, bay_to, bay_from)))
}

/// Whether a line `width` wide cuts a piece off at a mouth: rules 1 and 2.
fn splits_off(a: &Side, b: &Side, width: f64, work: &Work) -> Result<bool, Spent> {
    let deep_enough = |s: &Side| s.region.area() >= FLOOR_AREA && s.depth() >= DEEP * width;
    if !deep_enough(a) && !deep_enough(b) {
        return Ok(false);
    }
    let behind = width / (2.0 * NECK);
    let fit = (fits(&a.region, behind, work), fits(&b.region, behind, work));
    if !work.spend(0) {
        return Err(Spent);
    }
    let off = match fit {
        (false, false) => return Ok(false),
        (true, false) => b,
        (false, true) => a,
        (true, true) => {
            if a.region.area() <= b.region.area() { a } else { b }
        }
    };
    Ok(deep_enough(off))
}

/// Whether a circle of radius more than `radius` fits in `region`, to a
/// thousandth of it: the widest is found as a pole of inaccessibility is,
/// by squares halved where one may hold a point farther from the rings.
fn fits(region: &Region, radius: f64, work: &Work) -> bool {
    let tolerance = (radius * 1e-3).max(1e-6);
    let size_of: usize = region.rings().map(Vec::len).sum();
    let need = radius + tolerance;
    let (low, high) = bounds(&region.outer);
    let size = (high[0] - low[0]).min(high[1] - low[1]);
    if !(size > 2.0 * need) {
        return false;
    }
    let reach = |p: Point| {
        work.spend(size_of);
        let d = region.distance_to_boundary(p);
        if region.contains(p) { d } else { -d }
    };
    let square = |x: f64, y: f64, half: f64| {
        let d = reach([x, y]);
        Square { x, y, half, d, most: d + half * std::f64::consts::SQRT_2 }
    };
    let mut heap = BinaryHeap::new();
    let mut x = low[0];
    while x < high[0] {
        let mut y = low[1];
        while y < high[1] {
            let s = square(x + size / 2.0, y + size / 2.0, size / 2.0);
            if s.d > need {
                return true;
            }
            heap.push(s);
            y += size;
        }
        x += size;
    }
    while let Some(s) = heap.pop() {
        if s.most <= need || work.used.get() > work.most {
            return false;
        }
        let half = s.half / 2.0;
        if half < tolerance / 4.0 {
            continue;
        }
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = square(s.x + dx * half, s.y + dy * half, half);
            if c.d > need {
                return true;
            }
            heap.push(c);
        }
    }
    false
}

/// The radius of the widest circle that fits in `region`, or a hair more,
/// up to a hundredth of its box's narrower side: found as [`fits`] finds
/// one, to the end.
fn widest(region: &Region, work: &Work) -> f64 {
    let size_of: usize = region.rings().map(Vec::len).sum();
    let (low, high) = bounds(&region.outer);
    let size = (high[0] - low[0]).min(high[1] - low[1]);
    if !(size > 0.0) {
        return 0.0;
    }
    let tolerance = (size * 1e-2).max(1e-6);
    let reach = |p: Point| {
        work.spend(size_of);
        let d = region.distance_to_boundary(p);
        if region.contains(p) { d } else { -d }
    };
    let square = |x: f64, y: f64, half: f64| {
        let d = reach([x, y]);
        Square { x, y, half, d, most: d + half * std::f64::consts::SQRT_2 }
    };
    let mut heap = BinaryHeap::new();
    let mut best = 0.0f64;
    let mut x = low[0];
    while x < high[0] {
        let mut y = low[1];
        while y < high[1] {
            let s = square(x + size / 2.0, y + size / 2.0, size / 2.0);
            best = best.max(s.d);
            heap.push(s);
            y += size;
        }
        x += size;
    }
    while let Some(s) = heap.pop() {
        if s.most <= best + tolerance || work.used.get() > work.most {
            break;
        }
        let half = s.half / 2.0;
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = square(s.x + dx * half, s.y + dy * half, half);
            best = best.max(c.d);
            if c.most > best + tolerance {
                heap.push(c);
            }
        }
    }
    best + tolerance
}

/// A square weighed by [`fits`]: its middle, half its side, how far its
/// middle is inside the region, and the most any point of it can be.
struct Square {
    x: f64,
    y: f64,
    half: f64,
    d: f64,
    most: f64,
}

impl PartialEq for Square {
    fn eq(&self, other: &Self) -> bool {
        self.most.total_cmp(&other.most) == Ordering::Equal
    }
}
impl Eq for Square {}
impl PartialOrd for Square {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Square {
    fn cmp(&self, other: &Self) -> Ordering {
        self.most.total_cmp(&other.most)
    }
}

/// Rule 4: each neck shorter than it is wide, a piece between two cut
/// lines on its outer ring, joined again to the pieces either side of it
/// and cut once, across its middle, where that line may be made.
fn short_necks(net: &mut Net, pieces: &mut Vec<Piece>, cuts: &mut Vec<(usize, usize)>, blockers: &[(Region, Point, Point)]) {
    let mut passed: Vec<Piece> = Vec::new();
    loop {
        let is_cut = |a: usize, b: usize, cuts: &[(usize, usize)]| cuts.iter().any(|&(x, y)| (x, y) == (a, b) || (x, y) == (b, a));
        let found = pieces.iter().position(|p| {
            if !p.holes.is_empty() || passed.contains(p) {
                return false;
            }
            let n = p.outer.len();
            let lines: Vec<usize> = (0..n).filter(|&k| is_cut(p.outer[k], p.outer[(k + 1) % n], cuts)).collect();
            if lines.len() != 2 {
                return false;
            }
            let ends = |k: usize| (net.at(p.outer[k]), net.at(p.outer[(k + 1) % n]));
            let ((a, b), (c, d)) = (ends(lines[0]), ends(lines[1]));
            let ids = [p.outer[lines[0]], p.outer[(lines[0] + 1) % n], p.outer[lines[1]], p.outer[(lines[1] + 1) % n]];
            let distinct = (0..4).all(|i| (i + 1..4).all(|j| ids[i] != ids[j]));
            let middle = |p: Point, q: Point| [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            let long = distance(middle(a, b), middle(c, d));
            distinct && long < distance(a, b).max(distance(c, d))
        });
        let Some(at) = found else {
            return;
        };
        let neck = pieces[at].clone();
        match across_the_middle(net, pieces, cuts, at, blockers) {
            Some(()) => {}
            None => passed.push(neck),
        }
    }
}

/// Joins the neck `pieces[at]` to the pieces across its two cut lines and
/// cuts the whole once, from the middle of one of the neck's walls to the
/// middle of the other. None, with nothing changed, where that line may not
/// be made or the pieces do not join so.
fn across_the_middle(net: &mut Net, pieces: &mut Vec<Piece>, cuts: &mut Vec<(usize, usize)>, at: usize, blockers: &[(Region, Point, Point)]) -> Option<()> {
    let neck = pieces[at].clone();
    let n = neck.outer.len();
    let is_cut = |a: usize, b: usize| cuts.iter().any(|&(x, y)| (x, y) == (a, b) || (x, y) == (b, a));
    let lines: Vec<usize> = (0..n).filter(|&k| is_cut(neck.outer[k], neck.outer[(k + 1) % n])).collect();
    let edge = |k: usize| (neck.outer[k], neck.outer[(k + 1) % n]);
    let ((x1, y1), (x2, y2)) = (edge(lines[0]), edge(lines[1]));
    // The pieces across, each with the line the other way along its outer ring.
    let across = |a: usize, b: usize| {
        pieces.iter().position(|p| {
            let m = p.outer.len();
            (0..m).any(|k| p.outer[k] == b && p.outer[(k + 1) % m] == a)
        })
    };
    let (one, two) = (across(x1, y1)?, across(x2, y2)?);
    if one == two || one == at || two == at {
        return None;
    }
    // The walls of the neck: from the end of one line to the start of the other.
    let wall = |from: usize, to: usize| -> Vec<usize> {
        let start = neck.outer.iter().position(|&id| id == from).expect("on the neck");
        let mut out = vec![from];
        let mut k = start;
        while neck.outer[k] != to {
            k = (k + 1) % n;
            out.push(neck.outer[k]);
        }
        out
    };
    let (left, right) = (wall(y1, x2), wall(y2, x1));
    let mut joined = join(&join(&pieces[one], &neck, y1, x1)?, &pieces[two], x2, y2)?;
    let middle_of = |net: &mut Net, joined: &mut Piece, wall: &[usize]| -> Option<usize> {
        let length: f64 = wall.windows(2).map(|w| distance(net.at(w[0]), net.at(w[1]))).sum();
        let mut left = length / 2.0;
        for w in wall.windows(2) {
            let (p, q) = (net.at(w[0]), net.at(w[1]));
            let step = distance(p, q);
            if left <= step {
                if left <= ON {
                    return Some(w[0]);
                }
                if step - left <= ON {
                    return Some(w[1]);
                }
                let t = left / step;
                let id = net.points.len();
                net.points.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
                let k = joined.outer.iter().position(|&x| x == w[0])?;
                if joined.outer[(k + 1) % joined.outer.len()] != w[1] {
                    return None;
                }
                joined.outer.insert(k + 1, id);
                return Some(id);
            }
            left -= step;
        }
        None
    };
    let points_before = net.points.len();
    let (Some(a), Some(b)) = (middle_of(net, &mut joined, &left), middle_of(net, &mut joined, &right)) else {
        net.points.truncate(points_before);
        return None;
    };
    let (from, to) = {
        let fa = joined.outer.iter().position(|&id| id == a)?;
        let fb = joined.outer.iter().position(|&id| id == b)?;
        (fa.min(fb), fa.max(fb))
    };
    let region = net.region(&joined);
    let fine = from != to
        && into(net, &joined.outer, from, net.at(joined.outer[to]))
        && into(net, &joined.outer, to, net.at(joined.outer[from]))
        && inside(net, &joined, &region, a, b)
        && !crosses(net.at(a), net.at(b), blockers);
    let halves = if fine {
        cut(net, &joined, Line { width: distance(net.at(a), net.at(b)), ring: 0, from, to })
    } else {
        None
    };
    let Some((first, second)) = halves else {
        net.points.truncate(points_before);
        return None;
    };
    let mut gone = [at, one, two];
    gone.sort_unstable();
    for k in gone.iter().rev() {
        pieces.remove(*k);
    }
    pieces.push(first.piece);
    pieces.push(second.piece);
    cuts.retain(|&(x, y)| ![(x1, y1), (y1, x1), (x2, y2), (y2, x2)].contains(&(x, y)));
    cuts.push((a, b));
    Some(())
}

/// Two pieces joined along a cut line: `a` with the line from `from` to
/// `to` on its outer ring, `b` with it the other way on its own. None where
/// they do not have it so.
fn join(a: &Piece, b: &Piece, from: usize, to: usize) -> Option<Piece> {
    let (n, m) = (a.outer.len(), b.outer.len());
    let ka = (0..n).find(|&k| a.outer[k] == from && a.outer[(k + 1) % n] == to)?;
    let kb = (0..m).find(|&k| b.outer[k] == to && b.outer[(k + 1) % m] == from)?;
    // `a` from `to` round to `from`, then `b` from after `from` round to before `to`.
    let mut outer: Vec<usize> = (0..n).map(|i| a.outer[(ka + 1 + i) % n]).collect();
    outer.extend((1..m - 1).map(|i| b.outer[(kb + 1 + i) % m]));
    Some(Piece {
        outer,
        holes: a.holes.iter().chain(&b.holes).cloned().collect(),
    })
}

/// How near in size two pieces are to be as large as one another, as a
/// share of the larger: far more than turning a part changes, far less than
/// any notch.
const SAME_SIZE: f64 = 1e-6;

/// The pieces as regions, the largest first, then each after the piece it
/// is joined to, in the order its cut line comes along that piece's rings,
/// each walked from its point `rank` puts least, else the area had first;
/// each ring from its point the area had first.
fn ordered(net: &Net, pieces: &[Piece], cuts: &[(usize, usize)], rank: Option<Rank>) -> Vec<Region> {
    let regions: Vec<Region> = pieces.iter().map(|p| net.region(p)).collect();
    let mut largest = (0..pieces.len()).fold(0, |best, k| if regions[k].area() > regions[best].area() { k } else { best });
    // Of pieces as large as one another, as two floors either side of a
    // short neck, the one `rank` puts its least point first.
    if let Some(rank) = rank {
        let most = regions[largest].area();
        let least = |k: usize| pieces[k].rings().flatten().map(|&id| rank(net.at(id))).min();
        largest = (0..pieces.len()).filter(|&k| regions[k].area() >= most * (1.0 - SAME_SIZE)).min_by_key(|&k| (least(k), k)).unwrap_or(largest);
    }
    let started = |ids: &Vec<usize>| -> Vec<usize> {
        let k = (0..ids.len()).min_by_key(|&k| ids[k]).unwrap_or(0);
        (0..ids.len()).map(|i| ids[(k + i) % ids.len()]).collect()
    };
    let rings_of = |p: &Piece| -> Vec<Vec<usize>> {
        let mut holes: Vec<Vec<usize>> = p.holes.iter().map(started).collect();
        holes.sort_by_key(|h| h[0]);
        std::iter::once(started(&p.outer)).chain(holes).collect()
    };
    // The rings as walked: from the point `rank` puts least, the holes by it.
    let walked = |p: &Piece| -> Vec<Vec<usize>> {
        let Some(rank) = rank else {
            return rings_of(p);
        };
        let from = |ids: &Vec<usize>| -> Vec<usize> {
            let k = (0..ids.len()).min_by_key(|&k| (rank(net.at(ids[k])), ids[k])).unwrap_or(0);
            (0..ids.len()).map(|i| ids[(k + i) % ids.len()]).collect()
        };
        let mut holes: Vec<Vec<usize>> = p.holes.iter().map(from).collect();
        holes.sort_by_key(|h| (rank(net.at(h[0])), h[0]));
        std::iter::once(from(&p.outer)).chain(holes).collect()
    };
    let mut by_edge: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (k, p) in pieces.iter().enumerate() {
        for ring in p.rings() {
            for i in 0..ring.len() {
                by_edge.insert((ring[i], ring[(i + 1) % ring.len()]), k);
            }
        }
    }
    let is_cut = |a: usize, b: usize| cuts.iter().any(|&(x, y)| (x, y) == (a, b) || (x, y) == (b, a));
    let mut order = vec![largest];
    let mut seen = vec![false; pieces.len()];
    seen[largest] = true;
    // Each piece visited, then the ones across its cut lines, depth first.
    fn visit(
        k: usize,
        pieces: &[Piece],
        rings_of: &dyn Fn(&Piece) -> Vec<Vec<usize>>,
        is_cut: &dyn Fn(usize, usize) -> bool,
        by_edge: &BTreeMap<(usize, usize), usize>,
        seen: &mut Vec<bool>,
        order: &mut Vec<usize>,
    ) {
        for ring in rings_of(&pieces[k]) {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                if !is_cut(a, b) {
                    continue;
                }
                if let Some(&q) = by_edge.get(&(b, a)) {
                    if !seen[q] {
                        seen[q] = true;
                        order.push(q);
                        visit(q, pieces, rings_of, is_cut, by_edge, seen, order);
                    }
                }
            }
        }
    }
    visit(largest, pieces, &walked, &is_cut, &by_edge, &mut seen, &mut order);
    order.extend((0..pieces.len()).filter(|&k| !seen[k]));
    order
        .into_iter()
        .map(|k| {
            let rings = rings_of(&pieces[k]);
            let ring = |ids: &Vec<usize>| ids.iter().map(|&id| net.at(id)).collect();
            Region::with_holes(ring(&rings[0]), rings[1..].iter().map(ring).collect())
        })
        .collect()
}

/// The area `pieces` were cut from, joined again along the lines between
/// them: each line that two of them have, the one way along and the other,
/// taken out, and of each of its ends that lies on the straight line of its
/// two neighbours then, one that a short neck's cut put on a wall, taken
/// out too. The points as the pieces have them, so the area's own, its
/// rings wound as outer and hole rings are; which point each ring starts at
/// and the order of the holes may differ. None where the pieces do not join
/// into one area whole.
pub fn rejoined(pieces: &[Region]) -> Option<Region> {
    let key = |p: Point| (p[0].to_bits(), p[1].to_bits());
    let mut ids: BTreeMap<(u64, u64), usize> = BTreeMap::new();
    let mut points: Vec<Point> = Vec::new();
    let mut id_of = |p: Point| {
        *ids.entry(key(p)).or_insert_with(|| {
            points.push(p);
            points.len() - 1
        })
    };
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for piece in pieces {
        for (r, ring) in piece.rings().enumerate() {
            let mut ring = ring.clone();
            if (ring_area(&ring) > 0.0) != (r == 0) {
                ring.reverse();
            }
            let n = ring.len();
            for k in 0..n {
                let (a, b) = (id_of(ring[k]), id_of(ring[(k + 1) % n]));
                if a != b {
                    edges.push((a, b));
                }
            }
        }
    }
    let mut kept = vec![true; edges.len()];
    let mut ends: Vec<usize> = Vec::new();
    let mut by_edge: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (k, e) in edges.iter().enumerate() {
        by_edge.entry(*e).or_default().push(k);
    }
    for k in 0..edges.len() {
        if !kept[k] {
            continue;
        }
        let (a, b) = edges[k];
        if let Some(back) = by_edge.get(&(b, a)).and_then(|ks| ks.iter().copied().find(|&j| kept[j])) {
            kept[k] = false;
            kept[back] = false;
            ends.extend([a, b]);
        }
    }
    let mut next: BTreeMap<usize, usize> = BTreeMap::new();
    for (k, &(a, b)) in edges.iter().enumerate() {
        if kept[k] && next.insert(a, b).is_some() {
            return None;
        }
    }
    let mut rings: Vec<Vec<Point>> = Vec::new();
    let mut done: Vec<bool> = vec![false; points.len()];
    for &start in next.keys() {
        if done[start] {
            continue;
        }
        let mut ring: Vec<usize> = Vec::new();
        let mut at = start;
        loop {
            if done[at] {
                return None;
            }
            done[at] = true;
            ring.push(at);
            at = *next.get(&at)?;
            if at == start {
                break;
            }
        }
        // The ends of lines that lie on a wall's straight line: put there.
        loop {
            let n = ring.len();
            let flat = (0..n).find(|&k| {
                let (p, c, q) = (points[ring[(k + n - 1) % n]], points[ring[k]], points[ring[(k + 1) % n]]);
                n > 3 && ends.contains(&ring[k]) && point_segment_distance(c, p, q) <= ON && dot([c[0] - p[0], c[1] - p[1]], [q[0] - c[0], q[1] - c[1]]) > 0.0
            });
            match flat {
                Some(k) => {
                    ring.remove(k);
                }
                None => break,
            }
        }
        rings.push(ring.into_iter().map(|id| points[id]).collect());
    }
    let (outers, holes): (Vec<Vec<Point>>, Vec<Vec<Point>>) = rings.into_iter().partition(|r| ring_area(r) > 0.0);
    match <[Vec<Point>; 1]>::try_from(outers) {
        Ok([outer]) => Some(Region::with_holes(outer, holes)),
        Err(_) => None,
    }
}

/// The areas a pocket on an outline clears, `areas`, with the pieces of
/// each area the outline keeps split, `kept`, joined again into the area
/// they were cut from where every piece of it is cleared, and all from the
/// same start to the same depth: so a pocket that clears a whole floor
/// cuts it as it did before it was split. The joined area stands where its
/// first piece stood, with that piece's key; beside each, the keys of the
/// levels it is. Pieces that do not join stay as they are.
pub fn joined_alike(areas: Vec<AreaCut>, kept: &[FlatArea]) -> Vec<(AreaCut, Vec<String>)> {
    let alike = |a: &AreaCut, b: &AreaCut| (a.start - b.start).abs() < 1e-9 && (a.depth - b.depth).abs() < 1e-9;
    let mut out: Vec<(AreaCut, Vec<String>)> = Vec::new();
    let mut taken = vec![false; areas.len()];
    for k in 0..areas.len() {
        if taken[k] {
            continue;
        }
        let area = &areas[k];
        let whole = whole_of(&area.key);
        let group: Vec<usize> = match whole {
            Some(whole) => (k..areas.len()).filter(|&j| !taken[j] && whole_of(&areas[j].key) == Some(whole)).collect(),
            None => vec![k],
        };
        let all = whole.is_some_and(|whole| {
            let of_it = kept.iter().filter(|a| whole_of(&a.key) == Some(whole)).count();
            of_it == group.len() && group.iter().all(|&j| alike(&areas[j], area))
        });
        let joined = if all && group.len() > 1 {
            rejoined(&group.iter().map(|&j| areas[j].region.clone()).collect::<Vec<_>>())
        } else {
            None
        };
        match joined {
            Some(region) => {
                for &j in &group {
                    taken[j] = true;
                }
                let keys = group.iter().map(|&j| areas[j].key.clone()).collect();
                out.push((
                    AreaCut {
                        key: area.key.clone(),
                        region,
                        start: area.start,
                        depth: area.depth,
                        open: group.iter().any(|&j| areas[j].open),
                    },
                    keys,
                ));
            }
            None => {
                taken[k] = true;
                out.push((area.clone(), vec![area.key.clone()]));
            }
        }
    }
    out
}

/// The letters of the levels of an outline, `areas` in the order they are
/// lettered: the highest floor first, `top` saying which are the part's own
/// top. The pieces of one split area are one level as far as the letters
/// go: they share the letter the area takes, so that no other level's
/// letter moves, the first of them, its largest, has it bare ("C"), the
/// others numbered after it ("C1", "C2"). Of a top, the pieces are "Top",
/// "Top-1", "Top-2", and of a second top "Top 2", "Top 2-1": "Top 2" is a
/// second top's already. `letters` gives the `at`th letter, from 0.
pub fn lettered(areas: &[&FlatArea], top: &dyn Fn(&FlatArea) -> bool, letters: fn(usize) -> String) -> Vec<(String, String)> {
    let mut groups: Vec<(Option<&str>, Vec<&FlatArea>)> = Vec::new();
    for area in areas {
        let whole = whole_of(&area.key);
        match groups.iter_mut().find(|(w, _)| whole.is_some() && *w == whole) {
            Some((_, its)) => its.push(area),
            None => groups.push((whole, vec![area])),
        }
    }
    let tops = groups.iter().filter(|(_, its)| top(its[0])).count();
    let mut out = Vec::new();
    for (at, (_, its)) in groups.iter().enumerate() {
        let letter = match at {
            0 if tops > 0 => "Top".to_string(),
            at if at < tops => format!("Top {}", at + 1),
            at => letters(at - tops),
        };
        for (k, area) in its.iter().enumerate() {
            let called = match k {
                0 => letter.clone(),
                k if letter.starts_with("Top") => format!("{letter}-{k}"),
                k => format!("{letter}{k}"),
            };
            out.push((area.key.clone(), called));
        }
    }
    out
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn bounds(ring: &[Point]) -> (Point, Point) {
    ring.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(l, h), p| {
        ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])
    })
}

#[cfg(test)]
mod tests;
