//! An area cut along the edges of its real floors, where they are in two
//! places or more: each floor a piece, and each part of what lies between
//! them a piece too. See [`super`] for the rule.
//!
//! The area's own points stay as they are. A floor's edge that runs inside
//! the area, and not along its walls, is a cut: a line of the floor's own
//! points whose two ends are put on the area's walls, on a corner of the
//! area or on one of its edges. The pieces are the faces the area's rings
//! and those lines make, each line's points shared by the pieces either
//! side, so that [`super::rejoined`] gives the area back point for point;
//! where it would not, the area stays whole.

use std::collections::{BTreeMap, BTreeSet};

use crate::geom::boolean::intersection;
use crate::geom::offset::offset;
use crate::geom::{distance, point_segment_distance, ring_area, Point, Region};
use crate::model::FLOOR_AREA;

/// How near the area's walls a floor's outline runs along them, mm: a floor
/// edge whose ends and points between lie nearer a wall than this is that
/// wall, and the end of a cut is put on the wall from no farther. A floor
/// and its area are read from the same triangles; their outlines part where
/// thinning (`features::THIN`, 0.002 mm) and the grid of microns of the
/// merging move them, five times less than this; and this is as wide as
/// `model::EDGE`, thinner than which a wall is rounding. An area's corner
/// nearer the end of a cut than this is that end.
pub const WALL: f64 = 0.01;

/// A piece narrower than this on average, mm, twice its area over the
/// length round it, is a sliver and no piece: what the outlines of the
/// floors and of the area leave between them where they part (rounding,
/// `model::thick`, which takes off a corner's tip narrower than 0.03 mm, and
/// thinning). It goes to the piece beside it that it shares the longest edge
/// with. Twice `model::EDGE`: no narrower area is found at all.
pub const SLIVER: f64 = 0.02;

/// The most pieces an area is cut into: past it, it stays whole.
pub const MOST_PIECES: usize = 500;

/// A point nearer a line than this lies on it, mm: as [`super::rejoined`]
/// has it.
const ON: f64 = 1e-6;

/// The most rounds of joining slivers to their neighbours before the cut is
/// given up and the area kept whole.
const MOST_ROUNDS: usize = 64;

/// The pieces `area` is cut into along the edges of `floors`, its real
/// floors, in no order: none where it stays whole, as it does with fewer
/// than two floors apart. [`NotSplit`] where the floors lie apart but the
/// cut cannot be made so that the pieces tile the area point for point, or
/// would give more than [`MOST_PIECES`].
pub(super) fn cut(area: &Region, floors: &[Region]) -> Result<Option<Vec<Region>>, NotSplit> {
    let found: Vec<Region> = intersection(area, floors)
        .into_iter()
        .filter(|f| f.area() >= FLOOR_AREA && !is_sliver(f))
        .collect();
    if found.len() < 2 {
        return Ok(None);
    }
    let mut net = Net::of(area).ok_or(NotSplit)?;
    let mut lines: Vec<Line> = Vec::new();
    let mut ends: BTreeMap<(u64, u64), usize> = BTreeMap::new();
    let mut inner: BTreeMap<(u64, u64), usize> = BTreeMap::new();
    for (k, floor) in found.iter().enumerate() {
        for (r, ring) in floor.rings().enumerate() {
            for path in paths_of(&net, &wound(ring, r == 0)).ok_or(NotSplit)? {
                let ids = net.place(&path, &mut ends, &mut inner).ok_or(NotSplit)?;
                for w in ids.windows(2) {
                    if w[0] != w[1] {
                        lines.push(Line { a: w[0], b: w[1], floor: k, kept: true });
                    }
                }
            }
        }
    }
    // Two floors along one line, or a line twice: the cut is not sound.
    let mut seen: Vec<(usize, usize)> = lines.iter().map(|l| (l.a.min(l.b), l.a.max(l.b))).collect();
    seen.sort_unstable();
    if seen.windows(2).any(|w| w[0] == w[1]) {
        return Err(NotSplit);
    }
    let (halves, faces) = settled(&net, &mut lines).ok_or(NotSplit)?;
    let floors_left: BTreeSet<usize> = faces.iter().filter_map(|f| f.floor).collect();
    if floors_left.len() < 2 || faces.len() > MOST_PIECES || crossed(&net, &halves) {
        return Err(NotSplit);
    }
    let pieces: Vec<Region> = faces.iter().map(|f| f.region(&net, &halves)).collect::<Option<_>>().ok_or(NotSplit)?;
    match super::rejoined(&pieces) {
        Some(whole) if same_rings(&whole, area) => Ok(Some(pieces)),
        _ => Err(NotSplit),
    }
}

/// An area whose floors lie apart, which could not be cut into them: it
/// stays one level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotSplit;

/// Whether the floors of `area` lie in two places or more once what parts
/// them by no more than [`SLIVER`] is closed: a face read from many
/// triangles, whose union leaves a slit between them where the part is
/// turned, is one floor and not two apart.
pub(super) fn apart(area: &Region, floors: &[Region]) -> bool {
    let found: Vec<Region> = intersection(area, floors).into_iter().filter(|f| f.area() >= FLOOR_AREA).collect();
    let closed = offset(&offset(&found, SLIVER / 2.0), -SLIVER / 2.0);
    closed.iter().filter(|f| f.area() >= FLOOR_AREA).count() >= 2
}

/// Whether `region` is a sliver: narrower than [`SLIVER`] on average.
fn is_sliver(region: &Region) -> bool {
    let round: f64 = region.rings().map(|r| length_round(r)).sum();
    round > 0.0 && 2.0 * region.area() / round < SLIVER
}

fn length_round(ring: &[Point]) -> f64 {
    (0..ring.len()).map(|k| distance(ring[k], ring[(k + 1) % ring.len()])).sum()
}

/// `ring` wound counter-clockwise for an outer ring, clockwise for a hole:
/// the region on its left.
fn wound(ring: &[Point], outer: bool) -> Vec<Point> {
    let mut ring = ring.to_vec();
    if (ring_area(&ring) > 0.0) != outer {
        ring.reverse();
    }
    ring
}

/// The area's points and rings, and the points the cuts add.
struct Net {
    points: Vec<Point>,
    /// How many of the points are the area's own.
    own: usize,
    /// The area's rings as the ids of their points, the area on their left.
    rings: Vec<Vec<usize>>,
    /// The area's edges, and of each its ring and its place in it.
    segments: Vec<(Point, Point)>,
    places: Vec<(usize, usize)>,
    walls: Grid,
    /// Of each of the area's own points, whether its walls turn there: a
    /// point on the straight line of its two neighbours is no corner, and
    /// the end of a cut is not put on it, for joined again it would be
    /// taken out as the ends of cuts on a wall's straight line are.
    corner: Vec<bool>,
    /// The points put on the area's edges: of each edge by its ring and its
    /// place in it, the points on it and how far along it, 0 to 1.
    on_edge: BTreeMap<(usize, usize), Vec<(f64, usize)>>,
}

impl Net {
    fn of(area: &Region) -> Option<Net> {
        let mut points = Vec::new();
        let mut rings = Vec::new();
        for (r, ring) in area.rings().enumerate() {
            let mut ring = ring.clone();
            ring.dedup();
            while ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            if ring.len() < 3 || ring_area(&ring) == 0.0 {
                return None;
            }
            let ring = wound(&ring, r == 0);
            rings.push((points.len()..points.len() + ring.len()).collect::<Vec<usize>>());
            points.extend(ring);
        }
        let mut corner = vec![true; points.len()];
        let mut segments = Vec::new();
        let mut places = Vec::new();
        for (r, ring) in rings.iter().enumerate() {
            let n = ring.len();
            for k in 0..n {
                let (p, c, q) = (points[ring[(k + n - 1) % n]], points[ring[k]], points[ring[(k + 1) % n]]);
                let ahead = (c[0] - p[0]) * (q[0] - c[0]) + (c[1] - p[1]) * (q[1] - c[1]) > 0.0;
                corner[ring[k]] = !(point_segment_distance(c, p, q) <= ON && ahead);
                segments.push((c, q));
                places.push((r, k));
            }
        }
        let walls = Grid::of(&segments, 2.0 * WALL);
        Some(Net {
            own: points.len(),
            points,
            rings,
            segments,
            places,
            walls,
            corner,
            on_edge: BTreeMap::new(),
        })
    }

    /// How far `p` lies from the area's walls, where that is less than
    /// twice [`WALL`]; farther, more than that.
    fn off(&self, p: Point) -> f64 {
        self.walls
            .near(p, 2.0 * WALL)
            .iter()
            .map(|&s| point_segment_distance(p, self.segments[s].0, self.segments[s].1))
            .fold(f64::INFINITY, f64::min)
    }

    /// A floor's ring with a point put on each of its edges where one of the
    /// area's points lies within [`WALL`] of it, between its ends: where the
    /// edge may leave a wall that runs along it, as a floor's edge whose
    /// one end runs along a wall and whose other crosses the mouth of what
    /// lies deeper does.
    fn split_at_corners(&self, ring: &[Point]) -> Vec<Point> {
        let n = ring.len();
        let mut out = Vec::with_capacity(n);
        for k in 0..n {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            out.push(a);
            let length = distance(a, b);
            if length <= 2.0 * ON {
                continue;
            }
            let low = [a[0].min(b[0]), a[1].min(b[1])];
            let high = [a[0].max(b[0]), a[1].max(b[1])];
            let mut on: Vec<f64> = self
                .walls
                .within(low, high, WALL)
                .into_iter()
                .map(|s| self.segments[s].0)
                .filter(|&v| point_segment_distance(v, a, b) <= WALL)
                .map(|v| ((v[0] - a[0]) * (b[0] - a[0]) + (v[1] - a[1]) * (b[1] - a[1])) / (length * length))
                .filter(|&t| t * length > ON && (1.0 - t) * length > ON)
                .collect();
            on.sort_by(f64::total_cmp);
            on.dedup_by(|x, y| (*x - *y) * length <= ON);
            out.extend(on.into_iter().map(|t| [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]));
        }
        out
    }

    /// The ids of the points of a cut: its ends put on the walls, where it
    /// has ends, and its points between as they are, a point met before the
    /// same id. None where an end lies off the walls.
    fn place(&mut self, path: &Path, ends: &mut BTreeMap<(u64, u64), usize>, inner: &mut BTreeMap<(u64, u64), usize>) -> Option<Vec<usize>> {
        let mut inner_id = |net: &mut Net, p: Point| {
            *inner.entry((p[0].to_bits(), p[1].to_bits())).or_insert_with(|| {
                net.points.push(p);
                net.points.len() - 1
            })
        };
        match path {
            Path::Loop(ring) => {
                let mut ids: Vec<usize> = ring.iter().map(|p| inner_id(self, *p)).collect();
                ids.push(ids[0]);
                Some(ids)
            }
            Path::Open(points) => {
                let n = points.len();
                let mut ids = vec![self.end(points[0], ends)?];
                for p in &points[1..n - 1] {
                    ids.push(inner_id(self, *p));
                }
                ids.push(self.end(points[n - 1], ends)?);
                Some(ids)
            }
        }
    }

    /// The id of the end of a cut at `p`, put on the walls: the area's
    /// nearest corner within [`WALL`], or else the nearest point of its
    /// edges, kept half [`WALL`] off a point that is no corner.
    fn end(&mut self, p: Point, ends: &mut BTreeMap<(u64, u64), usize>) -> Option<usize> {
        let near = self.walls.near(p, 2.0 * WALL);
        let corner = near
            .iter()
            .flat_map(|&s| {
                let (r, k) = self.places[s];
                let ring = &self.rings[r];
                [ring[k], ring[(k + 1) % ring.len()]]
            })
            .filter(|&id| self.corner[id] && distance(self.points[id], p) <= WALL)
            .min_by(|&a, &b| distance(self.points[a], p).total_cmp(&distance(self.points[b], p)).then(a.cmp(&b)));
        if let Some(id) = corner {
            return Some(id);
        }
        let (s, d) = near
            .iter()
            .map(|&s| (s, point_segment_distance(p, self.segments[s].0, self.segments[s].1)))
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))?;
        let (a, b) = self.segments[s];
        let length = distance(a, b);
        if d > WALL || length <= ON {
            return None;
        }
        let along = ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / (length * length);
        // Off the edge's ends, neither of which is a corner within reach:
        // by half the wall's width, or at the middle of a shorter edge.
        let keep = if length > WALL { WALL / 2.0 / length } else { 0.5 };
        let t = along.clamp(keep, 1.0 - keep);
        let at = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
        let place = self.places[s];
        if let Some(&id) = ends.get(&(at[0].to_bits(), at[1].to_bits())) {
            return Some(id);
        }
        self.points.push(at);
        let id = self.points.len() - 1;
        ends.insert((at[0].to_bits(), at[1].to_bits()), id);
        self.on_edge.entry(place).or_default().push((t, id));
        Some(id)
    }
}

/// A cut along a floor's outline, as the floor's points have it: a line
/// from wall to wall, its two ends still to be put on the walls, or a ring
/// that touches no wall.
enum Path {
    Open(Vec<Point>),
    Loop(Vec<Point>),
}

/// The cuts along one ring of a floor, wound with the floor on its left:
/// each run of its edges that leaves the walls, from a point on the walls
/// to the next. None where the ring is too short to be one.
fn paths_of(net: &Net, ring: &[Point]) -> Option<Vec<Path>> {
    if ring.len() < 3 {
        return None;
    }
    let ring = &net.split_at_corners(ring);
    let n = ring.len();
    let on: Vec<bool> = ring.iter().map(|p| net.off(*p) <= WALL).collect();
    let along_wall = |k: usize| {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        on[k] && on[(k + 1) % n] && [0.25, 0.5, 0.75].iter().all(|t| net.off([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]) <= WALL)
    };
    let cut: Vec<bool> = (0..n).map(|k| !along_wall(k)).collect();
    if !cut.iter().any(|c| *c) {
        return Some(Vec::new());
    }
    let Some(start) = (0..n).find(|&k| on[k]) else {
        return Some(vec![Path::Loop(ring.to_vec())]);
    };
    let mut paths = Vec::new();
    let mut run: Vec<Point> = vec![ring[start]];
    for step in 0..n {
        let k = (start + step) % n;
        let next = (k + 1) % n;
        if cut[k] {
            run.push(ring[next]);
            if on[next] {
                paths.push(Path::Open(std::mem::replace(&mut run, vec![ring[next]])));
            }
        } else {
            run = vec![ring[next]];
        }
    }
    Some(paths)
}

/// One edge of a cut, from point `a` to `b`, the floor `floor` on its left;
/// `kept` till a sliver beside it is joined across it.
#[derive(Debug, Clone, Copy)]
struct Line {
    a: usize,
    b: usize,
    floor: usize,
    kept: bool,
}

/// A half of an edge of the faces: from a point to a point, the face on its
/// left. A cut's edge has two, one each way; an edge of the area's rings
/// one, the way the ring runs.
#[derive(Debug, Clone, Copy)]
struct Half {
    from: usize,
    to: usize,
    /// The floor on its left, of a cut's edge run the way the floor's
    /// outline runs.
    floor: Option<usize>,
    /// The other half of a cut's edge.
    twin: Option<usize>,
}

/// A face of the area's rings and the cuts kept: its rings as halves, the
/// first the outer one, how large it is and how long round, and the floor
/// it is, if it is one.
struct Face {
    rings: Vec<Vec<usize>>,
    area: f64,
    round: f64,
    floor: Option<usize>,
}

impl Face {
    /// Its rings as points. None where a ring passes a point twice.
    fn region(&self, net: &Net, halves: &[Half]) -> Option<Region> {
        let mut rings = Vec::new();
        for ring in &self.rings {
            let ids: Vec<usize> = ring.iter().map(|&h| halves[h].from).collect();
            let mut sorted = ids.clone();
            sorted.sort_unstable();
            if sorted.windows(2).any(|w| w[0] == w[1]) {
                return None;
            }
            rings.push(ids.iter().map(|&id| net.points[id]).collect::<Vec<Point>>());
        }
        let outer = rings.remove(0);
        Some(Region::with_holes(outer, rings))
    }
}

/// The faces of the area's rings and the cuts in `lines`, once each sliver
/// is joined to its neighbour and each part of what lies between the floors
/// that one floor holds all round is joined to it: the lines between them
/// are no longer kept. None where the faces cannot be told.
fn settled(net: &Net, lines: &mut [Line]) -> Option<(Vec<Half>, Vec<Face>)> {
    for _ in 0..MOST_ROUNDS {
        drop_loose(net, lines);
        let (halves, faces) = traced(net, lines)?;
        let joins = joins_of(net, &halves, &faces);
        if joins.is_empty() {
            return Some((halves, faces));
        }
        // Every line between two faces that are now one goes.
        let mut group: Vec<usize> = (0..faces.len()).collect();
        fn root(group: &mut [usize], mut k: usize) -> usize {
            while group[k] != k {
                group[k] = group[group[k]];
                k = group[k];
            }
            k
        }
        for (a, b) in joins {
            let (ra, rb) = (root(&mut group, a), root(&mut group, b));
            group[ra.max(rb)] = ra.min(rb);
        }
        let face_of = face_of_halves(&halves, &faces);
        let mut gone: Vec<(usize, usize)> = Vec::new();
        for (h, half) in halves.iter().enumerate() {
            if let Some(t) = half.twin {
                if root(&mut group, face_of[h]) == root(&mut group, face_of[t]) {
                    gone.push((half.from.min(half.to), half.from.max(half.to)));
                }
            }
        }
        gone.sort_unstable();
        for line in lines.iter_mut().filter(|l| l.kept) {
            if gone.binary_search(&(line.a.min(line.b), line.a.max(line.b))).is_ok() {
                line.kept = false;
            }
        }
    }
    None
}

/// Takes out the kept lines that end at a point no other line or ring
/// meets, till none is left so: what joining a sliver leaves of a cut.
fn drop_loose(net: &Net, lines: &mut [Line]) {
    let on_ring: BTreeSet<usize> = net.on_edge.values().flatten().map(|(_, id)| *id).collect();
    loop {
        let mut degree: BTreeMap<usize, usize> = BTreeMap::new();
        for line in lines.iter().filter(|l| l.kept) {
            *degree.entry(line.a).or_default() += 1;
            *degree.entry(line.b).or_default() += 1;
        }
        let loose = |id: usize| id >= net.own && !on_ring.contains(&id) && degree.get(&id).copied().unwrap_or(0) < 2;
        let mut dropped = false;
        for line in lines.iter_mut().filter(|l| l.kept) {
            if loose(line.a) || loose(line.b) {
                line.kept = false;
                dropped = true;
            }
        }
        if !dropped {
            return;
        }
    }
}

/// The halves of the edges of the area's rings, cut at the ends of the kept
/// lines put on them, and of the kept lines; and the faces they bound, each
/// hole ring given to the face round it. None where they do not make faces.
fn traced(net: &Net, lines: &[Line]) -> Option<(Vec<Half>, Vec<Face>)> {
    let used: BTreeSet<usize> = lines.iter().filter(|l| l.kept).flat_map(|l| [l.a, l.b]).collect();
    let mut halves: Vec<Half> = Vec::new();
    for (r, ring) in net.rings.iter().enumerate() {
        let n = ring.len();
        for k in 0..n {
            let mut from = ring[k];
            if let Some(on) = net.on_edge.get(&(r, k)) {
                let mut on: Vec<(f64, usize)> = on.iter().copied().filter(|(_, id)| used.contains(id)).collect();
                on.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, id) in on {
                    halves.push(Half { from, to: id, floor: None, twin: None });
                    from = id;
                }
            }
            halves.push(Half { from, to: ring[(k + 1) % n], floor: None, twin: None });
        }
    }
    for line in lines.iter().filter(|l| l.kept) {
        let h = halves.len();
        halves.push(Half { from: line.a, to: line.b, floor: Some(line.floor), twin: Some(h + 1) });
        halves.push(Half { from: line.b, to: line.a, floor: None, twin: Some(h) });
    }
    let angle = |from: usize, to: usize| {
        let (p, q) = (net.points[from], net.points[to]);
        (q[1] - p[1]).atan2(q[0] - p[0])
    };
    // Of each point, the halves that leave it, by their angle.
    let mut leaving: BTreeMap<usize, Vec<(f64, usize)>> = BTreeMap::new();
    for (h, half) in halves.iter().enumerate() {
        if half.from == half.to {
            return None;
        }
        leaving.entry(half.from).or_default().push((angle(half.from, half.to), h));
    }
    for out in leaving.values_mut() {
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        if out.windows(2).any(|w| w[0].0 == w[1].0) {
            return None;
        }
    }
    // After a half from u to v, the half that leaves v next clockwise from
    // the way back to u: the face stays on the left.
    let next = |h: usize| -> Option<usize> {
        let half = halves[h];
        let out = leaving.get(&half.to)?;
        let back = angle(half.to, half.from);
        out.iter().rev().find(|(a, _)| *a < back).or_else(|| out.last()).map(|(_, h)| *h)
    };
    let mut seen = vec![false; halves.len()];
    let mut cycles: Vec<Vec<usize>> = Vec::new();
    for start in 0..halves.len() {
        if seen[start] {
            continue;
        }
        let mut cycle = Vec::new();
        let mut h = start;
        loop {
            if seen[h] {
                return None;
            }
            seen[h] = true;
            cycle.push(h);
            h = next(h)?;
            if h == start {
                break;
            }
        }
        cycles.push(cycle);
    }
    let ring_of = |cycle: &[usize]| -> Vec<Point> { cycle.iter().map(|&h| net.points[halves[h].from]).collect() };
    let (outers, holes): (Vec<Vec<usize>>, Vec<Vec<usize>>) = cycles.into_iter().partition(|c| ring_area(&ring_of(c)) > 0.0);
    let mut faces: Vec<Face> = outers
        .into_iter()
        .map(|c| {
            let ring = ring_of(&c);
            Face { area: ring_area(&ring), round: length_round(&ring), rings: vec![c], floor: None }
        })
        .collect();
    let outer_area: Vec<f64> = faces.iter().map(|f| f.area).collect();
    let outer_ring: Vec<Region> = faces.iter().map(|f| Region::new(ring_of(&f.rings[0]))).collect();
    for hole in holes {
        let ring = ring_of(&hole);
        if ring_area(&ring) == 0.0 {
            return None;
        }
        // A point a hair to the left of its first edge: in the face it is a
        // hole of, which lies on its left, and off every ring.
        let (a, b) = (ring[0], ring[1 % ring.len()]);
        let length = distance(a, b);
        let off = (length / 4.0).min(ON / 2.0) / length;
        let at = [(a[0] + b[0]) / 2.0 - (b[1] - a[1]) * off, (a[1] + b[1]) / 2.0 + (b[0] - a[0]) * off];
        let round = (0..faces.len())
            .filter(|&k| outer_ring[k].contains(at))
            .min_by(|&a, &b| outer_area[a].total_cmp(&outer_area[b]))?;
        faces[round].area += ring_area(&ring);
        faces[round].round += length_round(&ring);
        faces[round].rings.push(hole);
    }
    for face in &mut faces {
        face.floor = face.rings.iter().flatten().filter_map(|&h| halves[h].floor).min();
    }
    Some((halves, faces))
}

/// Of each half, the face it bounds.
fn face_of_halves(halves: &[Half], faces: &[Face]) -> Vec<usize> {
    let mut face_of = vec![usize::MAX; halves.len()];
    for (f, face) in faces.iter().enumerate() {
        for &h in face.rings.iter().flatten() {
            face_of[h] = f;
        }
    }
    face_of
}

/// The faces to be joined, two by two: each part of what lies between the
/// floors that one floor holds all round, as a hole drilled in it or a
/// deeper pocket, with that floor; each sliver with the face beside it it
/// shares the longest edge with, never so that two floors become one.
fn joins_of(net: &Net, halves: &[Half], faces: &[Face]) -> Vec<(usize, usize)> {
    let face_of = face_of_halves(halves, faces);
    let length = |h: usize| distance(net.points[halves[h].from], net.points[halves[h].to]);
    let mut joins = Vec::new();
    // Of each face, the floor it is or is joined to.
    let mut floor_of: Vec<Option<usize>> = faces.iter().map(|f| f.floor).collect();
    let mut taken = vec![false; faces.len()];
    for (f, face) in faces.iter().enumerate() {
        if face.floor.is_some() {
            continue;
        }
        // Its outer ring all along cuts of one floor, and its holes along
        // that floor or the area's own rings: an island in a pocket.
        let beyond: Vec<Option<usize>> = face.rings[0].iter().map(|&h| halves[h].twin.map(|t| face_of[t])).collect();
        let inside: Vec<usize> = face.rings[1..].iter().flatten().filter_map(|&h| halves[h].twin.map(|t| face_of[t])).collect();
        if let Some(Some(g)) = beyond.first().copied() {
            if faces[g].floor.is_some() && beyond.iter().all(|b| *b == Some(g)) && inside.iter().all(|b| *b == g) {
                joins.push((f, g));
                taken[f] = true;
                floor_of[f] = faces[g].floor;
            }
        }
    }
    let mut slivers: Vec<usize> = (0..faces.len())
        .filter(|&f| !taken[f] && faces[f].round > 0.0 && 2.0 * faces[f].area / faces[f].round < SLIVER)
        .collect();
    slivers.sort_by(|a, b| faces[*a].area.total_cmp(&faces[*b].area).then(a.cmp(b)));
    for f in slivers {
        let mut shared: BTreeMap<usize, f64> = BTreeMap::new();
        for &h in faces[f].rings.iter().flatten() {
            if let Some(t) = halves[h].twin {
                *shared.entry(face_of[t]).or_default() += length(h);
            }
        }
        let best = shared
            .into_iter()
            .filter(|&(g, _)| g != f && !matches!((floor_of[f], floor_of[g]), (Some(a), Some(b)) if a != b))
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        if let Some((g, _)) = best {
            joins.push((f, g));
            let floor = floor_of[f].or(floor_of[g]);
            floor_of[f] = floor;
            floor_of[g] = floor;
        }
    }
    joins
}

/// Whether a kept cut crosses or touches another cut or an edge of the
/// area's rings anywhere but at the points they share.
fn crossed(net: &Net, halves: &[Half]) -> bool {
    // The rings' edges, cut where cuts end, and each cut's edge once.
    let edges: Vec<(usize, usize, bool)> = halves
        .iter()
        .enumerate()
        .filter(|(h, half)| half.twin.is_none_or(|t| t > *h))
        .map(|(_, half)| (half.from, half.to, half.twin.is_some()))
        .collect();
    let at: Vec<(Point, Point)> = edges.iter().map(|&(a, b, _)| (net.points[a], net.points[b])).collect();
    let grid = Grid::of(&at, ON);
    for (s, &(a, b, is_cut)) in edges.iter().enumerate() {
        if !is_cut {
            continue;
        }
        let (p, q) = at[s];
        let low = [p[0].min(q[0]), p[1].min(q[1])];
        let high = [p[0].max(q[0]), p[1].max(q[1])];
        for o in grid.within(low, high, ON) {
            if o == s {
                continue;
            }
            let (c, d, _) = edges[o];
            let (u, v) = at[o];
            let meets = match [a, b].iter().filter(|id| **id == c || **id == d).count() {
                0 => touch(p, q, u, v),
                1 => {
                    // Meeting at one end: neither runs along the other.
                    let mine = if a == c || a == d { q } else { p };
                    let theirs = if c == a || c == b { v } else { u };
                    point_segment_distance(mine, u, v) <= ON || point_segment_distance(theirs, p, q) <= ON
                }
                _ => true,
            };
            if meets {
                return true;
            }
        }
    }
    false
}

/// Whether two segments meet, or come within [`ON`] of each other.
fn touch(a: Point, b: Point, p: Point, q: Point) -> bool {
    let near = point_segment_distance(p, a, b)
        .min(point_segment_distance(q, a, b))
        .min(point_segment_distance(a, p, q))
        .min(point_segment_distance(b, p, q));
    if near <= ON {
        return true;
    }
    let side = |o: Point, d: Point, x: Point| (d[0] - o[0]) * (x[1] - o[1]) - (d[1] - o[1]) * (x[0] - o[0]);
    side(a, b, p).signum() * side(a, b, q).signum() < 0.0 && side(p, q, a).signum() * side(p, q, b).signum() < 0.0
}

/// Whether two regions have the same rings, point for point, whichever
/// point each ring starts at and in whatever order the holes come.
pub(super) fn same_rings(a: &Region, b: &Region) -> bool {
    edges_of(a) == edges_of(b)
}

fn edges_of(region: &Region) -> Vec<(u64, u64, u64, u64)> {
    let bits = |p: Point| (p[0].to_bits(), p[1].to_bits());
    let mut out: Vec<(u64, u64, u64, u64)> = Vec::new();
    for (r, ring) in region.rings().enumerate() {
        let ring = wound(ring, r == 0);
        for k in 0..ring.len() {
            let (p, q) = (bits(ring[k]), bits(ring[(k + 1) % ring.len()]));
            if p != q {
                out.push((p.0, p.1, q.0, q.1));
            }
        }
    }
    out.sort_unstable();
    out
}

/// Segments in squares, so that those near a point or a box are found
/// without looking at all of them.
struct Grid {
    low: Point,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<usize>>,
}

impl Grid {
    /// The segments, each in every square its box grown by `pad` reaches.
    fn of(segments: &[(Point, Point)], pad: f64) -> Grid {
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for (p, q) in segments {
            for r in [p, q] {
                low = [low[0].min(r[0]), low[1].min(r[1])];
                high = [high[0].max(r[0]), high[1].max(r[1])];
            }
        }
        if !(low[0] <= high[0] && low[1] <= high[1]) {
            return Grid { low: [0.0, 0.0], cell: 1.0, nx: 1, ny: 1, cells: vec![Vec::new()] };
        }
        low = [low[0] - pad, low[1] - pad];
        high = [high[0] + pad, high[1] + pad];
        let (w, h) = (high[0] - low[0], high[1] - low[1]);
        let n = segments.len().max(1) as f64;
        let cell = (w * h / n).sqrt().max(w.max(h) / 256.0).max(1e-9);
        let nx = ((w / cell).ceil() as usize).clamp(1, 256);
        let ny = ((h / cell).ceil() as usize).clamp(1, 256);
        let mut grid = Grid { low, cell, nx, ny, cells: vec![Vec::new(); nx * ny] };
        for (s, (p, q)) in segments.iter().enumerate() {
            let (x0, y0) = grid.square([p[0].min(q[0]) - pad, p[1].min(q[1]) - pad]);
            let (x1, y1) = grid.square([p[0].max(q[0]) + pad, p[1].max(q[1]) + pad]);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    grid.cells[y * nx + x].push(s);
                }
            }
        }
        grid
    }

    fn square(&self, p: Point) -> (usize, usize) {
        let place = |v: f64, n: usize| if v.is_nan() || v < 0.0 { 0 } else { (v as usize).min(n - 1) };
        (place(((p[0] - self.low[0]) / self.cell).floor(), self.nx), place(((p[1] - self.low[1]) / self.cell).floor(), self.ny))
    }

    /// The segments that may come within `reach` of `p`, each once.
    fn near(&self, p: Point, reach: f64) -> Vec<usize> {
        self.within(p, p, reach)
    }

    /// The segments that may come within `reach` of the box from `low` to
    /// `high`, each once.
    fn within(&self, low: Point, high: Point, reach: f64) -> Vec<usize> {
        let (x0, y0) = self.square([low[0] - reach, low[1] - reach]);
        let (x1, y1) = self.square([high[0] + reach, high[1] + reach]);
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                out.extend_from_slice(&self.cells[y * self.nx + x]);
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}
