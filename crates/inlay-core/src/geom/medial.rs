//! Medial axis of a region, from the Voronoi diagram of its boundary segments.
//!
//! Each medial point is the centre of a circle that touches the boundary in two
//! or more places. The circle's radius is what V-carving turns into depth.

use boostvoronoi::prelude::*;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::IntOverlayOptions;
use i_overlay::core::simplify::Simplify;
use i_overlay::i_float::int::point::IntPoint;

use super::{distance, point_segment_distance, Point, Region, UNITS_PER_MM};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MedialEdge {
    pub a: Point,
    pub b: Point,
    /// Inscribed-circle radius at `a` and `b`, in mm.
    pub ra: f64,
    pub rb: f64,
    /// True when the edge is a piece of a parabolic arc (the bisector of a
    /// boundary vertex and a boundary segment). Such arcs are split into
    /// pieces short enough to be taken as straight, with the radius linear
    /// along each.
    pub curved: bool,
}

#[derive(Debug)]
pub enum MedialError {
    /// The outline folds to nothing on the grid: the shape is narrower than
    /// a grid unit all over. Near this place, mm.
    TooSmall(Point),
    /// The outlines of the region cross near this place (mm), deeper than
    /// snapping to the grid can have made them.
    Crossing(Point),
    /// The Voronoi library's answer for the outline was wrong near this
    /// place (mm), wherever on the grid it was asked.
    Unsure(Point),
    Voronoi(String),
}

impl std::fmt::Display for MedialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MedialError::TooSmall([x, y]) => {
                write!(f, "the shape near ({x:.3}, {y:.3}) mm is narrower than the grid")
            }
            MedialError::Crossing([x, y]) => {
                write!(f, "the outlines cross near ({x:.3}, {y:.3}) mm")
            }
            MedialError::Unsure([x, y]) => {
                write!(f, "the medial axis is wrong near ({x:.3}, {y:.3}) mm")
            }
            MedialError::Voronoi(msg) => write!(f, "Voronoi diagram failed: {msg}"),
        }
    }
}

impl std::error::Error for MedialError {}

impl From<BvError> for MedialError {
    fn from(e: BvError) -> Self {
        MedialError::Voronoi(format!("{e:?}"))
    }
}

/// Computes the medial axis of `region`.
///
/// The rings must not cross themselves or each other. Where snapping them to
/// the grid makes them touch, overlap or cross, they are mended, as `mend`
/// says. Outlines that cross by more than the grid, and a shape that the
/// grid folds to nothing, are refused.
///
/// What the Voronoi library gives back is checked as well (see `attempt`):
/// an answer that claims more room than the outline leaves is not used.
pub fn medial_axis(region: &Region) -> Result<Vec<MedialEdge>, MedialError> {
    let segments = segments(region)?;
    axis_of(&segments)
}

/// The medial axis of the rings these segments make. The library's sums
/// round otherwise at other places on the grid: an answer that fails the
/// check is asked for again with the whole outline moved, by whole units so
/// that nothing of it changes, first to near the origin and then to a few
/// places off it, each tried once (see [`OFFSETS`]). The outline is refused
/// when none passes, near the last place where an answer was found wrong.
fn axis_of(segments: &[[i32; 4]]) -> Result<Vec<MedialEdge>, MedialError> {
    if segments.is_empty() {
        return Ok(Vec::new());
    }
    let rings = Bands::new(segments);
    let near = Nearest::new(segments);
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for s in segments {
        x0 = x0.min(s[0]).min(s[2]);
        y0 = y0.min(s[1]).min(s[3]);
        x1 = x1.max(s[0]).max(s[2]);
        y1 = y1.max(s[1]).max(s[3]);
    }
    // A place is tried only where every point of the outline stays a number
    // the library takes; an outline that fits nowhere else has the answer
    // from where it lies.
    let fits = |o: &[i32; 2]| -> Option<[i32; 2]> {
        let room = |v: i64| i32::try_from(v).is_ok();
        let (dx, dy) = (o[0] as i64 - x0 as i64, o[1] as i64 - y0 as i64);
        let inside = room(dx) && room(dy) && room(x1 as i64 + dx) && room(y1 as i64 + dy);
        inside.then_some([dx as i32, dy as i32])
    };
    let mut tried: Vec<[i32; 2]> = Vec::new();
    let mut located: Option<Point> = None;
    let shifts = std::iter::once([0, 0]).chain(OFFSETS.iter().filter_map(fits));
    for shift in shifts {
        if tried.contains(&shift) {
            continue;
        }
        tried.push(shift);
        match attempt(segments, shift, &rings, &near) {
            Ok(edges) => return Ok(edges),
            Err(Some(at)) => located = Some(at),
            Err(None) => {}
        }
    }
    // With nothing better, the middle of the outline's box: it names the shape.
    // When every attempt panics or fails before a point is found wrong, as in
    // a debug build where the library's own checks stop it first, this is
    // the place named, so a debug and a release build can name different ones.
    let at = located.unwrap_or([
        (x0 as f64 + x1 as f64) / 2.0,
        (y0 as f64 + y1 as f64) / 2.0,
    ]);
    Err(MedialError::Unsure([at[0] / UNITS_PER_MM, at[1] / UNITS_PER_MM]))
}

/// Where the outline's lowest corner is put for the attempts after the first,
/// grid units: the origin, then places off it that are no round numbers.
/// Each attempt is a whole run of the library, so an outline it fails on
/// everywhere costs this many runs and one more before it is refused.
const OFFSETS: [[i32; 2]; 4] = [[0, 0], [997, 991], [4099, 2053], [65_537, 32_771]];

/// How far a point of the medial axis may claim to be from the outline
/// beyond what it is, in grid units.
const ROOM_TOLERANCE: f64 = 1.0;

#[cfg(test)]
thread_local! {
    /// What the radii of an answer are multiplied by before they are
    /// checked, for a test to make a wrong answer.
    static INFLATE: std::cell::Cell<f64> = const { std::cell::Cell::new(1.0) };
    /// The places the outline was put at for each attempt, and how many
    /// points of the answers were handed on and checked, for the tests.
    static TRIED: std::cell::RefCell<Vec<[i32; 2]>> = const { std::cell::RefCell::new(Vec::new()) };
    static POINTS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// How many segments the inside test has looked at, and how many nodes
    /// and segments the room test.
    static READ: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// The medial axis from one diagram of the segments, moved by `shift`, and
/// checked: every point of it is a number, and no point handed on claims
/// more room than the nearest segment leaves it. Otherwise the place, in
/// grid units, where the answer is wrong, when one is known. A panic in the
/// library is taken for a wrong answer.
fn attempt(
    segments: &[[i32; 4]],
    [dx, dy]: [i32; 2],
    rings: &Bands,
    near: &Nearest,
) -> Result<Vec<MedialEdge>, Option<Point>> {
    #[cfg(test)]
    TRIED.with(|t| t.borrow_mut().push([dx, dy]));
    let moved = [dx, dy] != [0, 0];
    let segments: Vec<[i32; 4]> = if moved {
        segments
            .iter()
            .map(|s| [s[0] + dx, s[1] + dy, s[2] + dx, s[3] + dy])
            .collect()
    } else {
        segments.to_vec()
    };
    let back = |p: Point| {
        if moved {
            [p[0] - dx as f64, p[1] - dy as f64]
        } else {
            p
        }
    };
    let built = std::panic::catch_unwind(|| {
        Builder::<i32>::default()
            .with_segments(segments.iter())
            .and_then(|b| b.build())
    });
    let Ok(Ok(diagram)) = built else {
        return Err(None);
    };
    let wrong = |_: BvError| None;
    #[cfg(test)]
    let inflate = INFLATE.with(|f| f.get());
    #[cfg(not(test))]
    let inflate = 1.0;

    let mut edges = Vec::new();
    for edge in diagram.edges() {
        let id = edge.id();
        let twin = diagram.edge_get_twin(id).map_err(wrong)?;
        // Every edge exists twice (once per side); keep one of each pair.
        // Secondary edges join a segment to its own endpoint and are not part
        // of the medial axis.
        if twin.usize() < id.usize() || !edge.is_primary() {
            continue;
        }
        let v1 = diagram.edge_get_vertex1(id).map_err(wrong)?;
        let (Some(v0), Some(v1)) = (edge.vertex0(), v1) else {
            continue; // infinite edge, outside the region
        };
        let cell = diagram.cell(edge.cell().map_err(wrong)?).map_err(wrong)?;
        let (source, category) = cell.source_index_2();
        let s = segments[source.usize()];
        let (s0, s1) = (back(real([s[0], s[1]])), back(real([s[2], s[3]])));
        let other = diagram
            .cell(diagram.edge_get_cell(twin).map_err(wrong)?)
            .map_err(wrong)?;
        let (other_source, other_category) = other.source_index_2();
        let o = segments[other_source.usize()];
        let (o0, o1) = (back(real([o[0], o[1]])), back(real([o[2], o[3]])));
        let (v0, v1) = (
            diagram.vertex(v0).map_err(wrong)?,
            diagram.vertex(v1).map_err(wrong)?,
        );
        let a_units = back([v0.x(), v0.y()]);
        let b_units = back([v1.x(), v1.y()]);
        if !(a_units.iter().chain(&b_units).all(|v| v.is_finite())) {
            let site = |category, p0: Point, p1: Point| match category {
                SourceCategory::Segment => (p0, p1),
                SourceCategory::SegmentStart | SourceCategory::SinglePoint => (p0, p0),
                SourceCategory::SegmentEnd => (p1, p1),
            };
            let sites = (site(category, s0, s1), site(other_category, o0, o1));
            return Err(Some(unsure_place(a_units, b_units, sites)));
        }
        // Inside the outline the library was given: the region as drawn can
        // differ from it by a hair, which may put a whole edge on the wrong
        // side. The edges kept are inside by this.
        let middle = [(a_units[0] + b_units[0]) / 2.0, (a_units[1] + b_units[1]) / 2.0];
        if !rings.contains(middle) {
            continue;
        }

        let radius = |p: Point| match category {
            SourceCategory::Segment => point_segment_distance(p, s0, s1),
            SourceCategory::SegmentStart | SourceCategory::SinglePoint => distance(p, s0),
            SourceCategory::SegmentEnd => distance(p, s1),
        };
        let (ra, rb) = (radius(a_units), radius(b_units));

        // Between two segments the radius changes evenly along the edge. With a
        // vertex on one side or both it does not, so those edges are split
        // into pieces short enough for it to be taken as even: a parabola
        // between a vertex and a segment, a straight line between two vertices.
        let mut points = vec![(a_units, ra), (b_units, rb)];
        let end = |category, p0: Point, p1: Point| match category {
            SourceCategory::Segment => None,
            SourceCategory::SegmentStart | SourceCategory::SinglePoint => Some(p0),
            SourceCategory::SegmentEnd => Some(p1),
        };
        let sites = (end(category, s0, s1), end(other_category, o0, o1));
        let split = match sites {
            (Some(focus), None) => parabola(focus, o0, o1, a_units, b_units),
            (None, Some(focus)) => parabola(focus, s0, s1, a_units, b_units),
            (Some(f0), Some(f1)) => between_points(f0, f1, a_units, b_units),
            (None, None) => Vec::new(),
        };
        points.splice(1..1, split);
        let straight = (sites == (None, None)).then(|| (middle, radius(middle)));
        if let Some(at) = wrong_point(&points, straight, near, inflate) {
            return Err(Some(at));
        }
        for pair in points.windows(2) {
            let ((p, rp), (q, rq)) = (pair[0], pair[1]);
            edges.push(MedialEdge {
                a: [p[0] / UNITS_PER_MM, p[1] / UNITS_PER_MM],
                b: [q[0] / UNITS_PER_MM, q[1] / UNITS_PER_MM],
                ra: rp / UNITS_PER_MM,
                rb: rq / UNITS_PER_MM,
                curved: edge.is_curved(),
            });
        }
    }
    Ok(edges)
}

/// Where an edge lies whose vertex `a` or `b` is not a number: at its other
/// vertex when that one is, else halfway between the nearest points of its
/// two sites, each a segment or a point given by its two ends.
fn unsure_place(a: Point, b: Point, sites: ((Point, Point), (Point, Point))) -> Point {
    let finite = |p: Point| p[0].is_finite() && p[1].is_finite();
    if finite(a) {
        return a;
    }
    if finite(b) {
        return b;
    }
    let ((s0, s1), (o0, o1)) = sites;
    // Sites do not cross, so their nearest points include an end of one.
    let on = |p: Point, l0: Point, l1: Point| {
        let (dx, dy) = (l1[0] - l0[0], l1[1] - l0[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 == 0.0 {
            0.0
        } else {
            (((p[0] - l0[0]) * dx + (p[1] - l0[1]) * dy) / len2).clamp(0.0, 1.0)
        };
        [l0[0] + t * dx, l0[1] + t * dy]
    };
    let pairs = [
        (s0, on(s0, o0, o1)),
        (s1, on(s1, o0, o1)),
        (on(o0, s0, s1), o0),
        (on(o1, s0, s1), o1),
    ];
    let (p, q) = pairs
        .into_iter()
        .min_by(|x, y| distance(x.0, x.1).total_cmp(&distance(y.0, y.1)))
        .unwrap_or((s0, o0));
    [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]
}

/// The answer for one edge checked: no point of it handed on is further from
/// the outline than the nearest segment allows. An edge between two
/// segments is straight and its room even, so its `middle` is looked at as
/// well: a site that should have cut the edge short would come nearest there.
/// The radii are multiplied by `inflate` first, which only a test sets.
fn wrong_point(
    points: &[(Point, f64)],
    middle: Option<(Point, f64)>,
    near: &Nearest,
    inflate: f64,
) -> Option<Point> {
    let checked: Vec<(Point, f64)> = points
        .iter()
        .chain(middle.as_ref())
        .map(|&(p, r)| (p, r * inflate))
        .collect();
    #[cfg(test)]
    POINTS.with(|n| n.set((n.get().0 + points.len(), n.get().1)));
    claims_too_much(&checked, near)
}

/// The first of these points of the medial axis, each with its radius, that
/// is not a number or claims more room than the nearest segment leaves it.
fn claims_too_much(points: &[(Point, f64)], near: &Nearest) -> Option<Point> {
    points
        .iter()
        .find(|&&(p, r)| {
            #[cfg(test)]
            POINTS.with(|n| n.set((n.get().0, n.get().1 + 1)));
            !(p[0].is_finite() && p[1].is_finite() && r.is_finite())
                || near.closer_than(p, r - ROOM_TOLERANCE)
        })
        .map(|&(p, _)| p)
}

/// The segments in a tree of bands across the y axis, for telling quickly
/// whether a point is inside the rings they make, by the even-odd rule
/// `Region::contains` reads a region by. The bands lie between the heights
/// of the segments' ends; each node of the tree is a run of them and holds
/// the segments that cross the whole run but not the whole of its parent's,
/// sorted by x. The segments do not cross, so across a run they all cross
/// whole they keep that order, and the ones a ray to the right meets are
/// found by halving. A segment is held by at most two nodes to a level.
struct Bands {
    segments: Vec<[f64; 4]>,
    /// The heights the bands lie between, rising.
    heights: Vec<f64>,
    /// For each node, numbered from 1 with the children of `k` at `2k` and
    /// `2k + 1`, its run of `order`.
    nodes: Vec<(u32, u32)>,
    order: Vec<u32>,
}

impl Bands {
    fn new(segments: &[[i32; 4]]) -> Bands {
        let segments: Vec<[f64; 4]> = segments
            .iter()
            .map(|s| [s[0] as f64, s[1] as f64, s[2] as f64, s[3] as f64])
            .collect();
        let mut heights: Vec<f64> = segments.iter().flat_map(|s| [s[1], s[3]]).collect();
        heights.sort_by(f64::total_cmp);
        heights.dedup();
        let count = heights.len().saturating_sub(1);
        // Each entry with its node and its x halfway up the node's run.
        let mut entries: Vec<(u32, f64, u32)> = Vec::new();
        let mut stack = Vec::new();
        for (k, s) in segments.iter().enumerate() {
            let (low, high) = (s[1].min(s[3]), s[1].max(s[3]));
            if low == high {
                continue; // a level segment is crossed by no ray
            }
            let band = |y: f64| heights.partition_point(|&h| h < y);
            let (from, to) = (band(low), band(high));
            stack.push((1usize, 0usize, count));
            while let Some((node, l, r)) = stack.pop() {
                if from <= l && r <= to {
                    let y = (heights[l] + heights[r]) / 2.0;
                    entries.push((node as u32, x_at(s, y), k as u32));
                    continue;
                }
                let middle = (l + r) / 2;
                if from < middle {
                    stack.push((2 * node, l, middle));
                }
                if to > middle {
                    stack.push((2 * node + 1, middle, r));
                }
            }
        }
        entries.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut nodes = vec![(0, 0); 4 * count.max(1)];
        let mut order = Vec::with_capacity(entries.len());
        for (i, &(node, _, k)) in entries.iter().enumerate() {
            if i == 0 || entries[i - 1].0 != node {
                nodes[node as usize].0 = i as u32;
            }
            nodes[node as usize].1 = i as u32 + 1;
            order.push(k);
        }
        Bands {
            segments,
            heights,
            nodes,
            order,
        }
    }

    /// How many entries the nodes hold in all.
    #[cfg(test)]
    fn entries(&self) -> usize {
        self.order.len()
    }

    fn contains(&self, p: Point) -> bool {
        let count = self.heights.len().saturating_sub(1);
        if count == 0 || !(p[1] >= self.heights[0] && p[1] < self.heights[count]) {
            return false;
        }
        let band = self.heights.partition_point(|&h| h <= p[1]) - 1;
        let (mut node, mut l, mut r) = (1, 0, count);
        let mut inside = false;
        loop {
            let (first, last) = self.nodes[node];
            let run = &self.order[first as usize..last as usize];
            // The segments of the run left of the point come first.
            let left = run.partition_point(|&k| {
                #[cfg(test)]
                READ.with(|n| n.set((n.get().0 + 1, n.get().1)));
                !(p[0] < x_at(&self.segments[k as usize], p[1]))
            });
            if (run.len() - left) % 2 == 1 {
                inside = !inside;
            }
            if r - l == 1 {
                return inside;
            }
            let middle = (l + r) / 2;
            if band < middle {
                (node, r) = (2 * node, middle);
            } else {
                (node, l) = (2 * node + 1, middle);
            }
        }
    }
}

/// Where segment `s` is at height `y`, which it crosses.
fn x_at(s: &[f64; 4], y: f64) -> f64 {
    let [ax, ay, bx, by] = *s;
    ax + (y - ay) / (by - ay) * (bx - ax)
}

/// The segments in a tree, for asking whether any of them comes nearer a
/// point than some distance.
struct Nearest {
    segments: Vec<[f64; 4]>,
    nodes: Vec<Node>,
    order: Vec<u32>,
}

/// A node of [`Nearest`]: the box its segments lie in, and a capsule they
/// lie in, a straight piece and how far around it; and either two children
/// or a run of `order`. The box is the closer fit round segments side by
/// side, the capsule round a curve.
#[derive(Clone, Copy)]
struct Node {
    bounds: [f64; 4],
    axis: [f64; 4],
    around: f64,
    first: usize,
    second: usize,
    leaf: bool,
}

impl Nearest {
    fn new(segments: &[[i32; 4]]) -> Nearest {
        let segments: Vec<[f64; 4]> = segments
            .iter()
            .map(|s| [s[0] as f64, s[1] as f64, s[2] as f64, s[3] as f64])
            .collect();
        let mut order: Vec<u32> = (0..segments.len() as u32).collect();
        let mut nodes = Vec::new();
        if !order.is_empty() {
            Self::split(&segments, &mut order, 0, segments.len(), &mut nodes);
        }
        Nearest {
            segments,
            nodes,
            order,
        }
    }

    /// The box round these segments, and the capsule: its axis runs between
    /// the two of their ends that lie furthest apart along the longer side of
    /// the box, and it is wide enough for every end, so for every segment.
    fn capsule(segments: &[[f64; 4]], ids: &[u32]) -> ([f64; 4], [f64; 4], f64) {
        let ends = || {
            ids.iter().flat_map(|&k| {
                let s = segments[k as usize];
                [[s[0], s[1]], [s[2], s[3]]]
            })
        };
        let b = ends().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
            [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
        });
        let i = usize::from(b[2] - b[0] < b[3] - b[1]);
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in ends() {
            if p[i] < low[i] {
                low = p;
            }
            if p[i] > high[i] {
                high = p;
            }
        }
        let around = ends()
            .map(|p| point_segment_distance(p, low, high))
            .fold(0.0, f64::max);
        (b, [low[0], low[1], high[0], high[1]], around)
    }

    /// Adds the node for `order[from..to]` and those under it; returns its index.
    fn split(
        segments: &[[f64; 4]],
        order: &mut [u32],
        from: usize,
        to: usize,
        nodes: &mut Vec<Node>,
    ) -> usize {
        let (bounds, axis, around) = Self::capsule(segments, &order[from..to]);
        let at = nodes.len();
        nodes.push(Node {
            bounds,
            axis,
            around,
            first: from,
            second: to,
            leaf: true,
        });
        if to - from > 8 {
            // Halved across the way their middles spread most: long segments
            // side by side, like the teeth of a comb, are parted side from
            // side, where their capsules would not narrow if parted along.
            let middle = |k: &u32, i: usize| {
                let s = segments[*k as usize];
                s[i] + s[i + 2]
            };
            let spread = |i: usize| {
                let (low, high) = order[from..to]
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(lo, hi), k| {
                        (lo.min(middle(k, i)), hi.max(middle(k, i)))
                    });
                high - low
            };
            let i = usize::from(spread(0) < spread(1));
            let middle = |k: &u32| middle(k, i);
            let half = (from + to) / 2;
            order[from..to]
                .select_nth_unstable_by(half - from, |a, b| middle(a).total_cmp(&middle(b)));
            let first = Self::split(segments, order, from, half, nodes);
            let second = Self::split(segments, order, half, to, nodes);
            nodes[at] = Node {
                bounds,
                axis,
                around,
                first,
                second,
                leaf: false,
            };
        }
        at
    }

    /// True when a segment comes nearer `p` than `limit`.
    fn closer_than(&self, p: Point, limit: f64) -> bool {
        if self.nodes.is_empty() || limit <= 0.0 {
            return false;
        }
        // The tree halves its segments at each level, so this is deep enough.
        let mut stack = [0usize; 128];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            #[cfg(test)]
            READ.with(|n| n.set((n.get().0, n.get().1 + 1)));
            let node = self.nodes[stack[top]];
            let b = node.bounds;
            let dx = (b[0] - p[0]).max(p[0] - b[2]).max(0.0);
            let dy = (b[1] - p[1]).max(p[1] - b[3]).max(0.0);
            if dx * dx + dy * dy >= limit * limit {
                continue;
            }
            let a = node.axis;
            if point_segment_distance(p, [a[0], a[1]], [a[2], a[3]]) - node.around >= limit {
                continue;
            }
            if node.leaf {
                for &k in &self.order[node.first..node.second] {
                    #[cfg(test)]
                    READ.with(|n| n.set((n.get().0, n.get().1 + 1)));
                    let s = self.segments[k as usize];
                    if point_segment_distance(p, [s[0], s[1]], [s[2], s[3]]) < limit {
                        return true;
                    }
                }
            } else {
                stack[top] = node.first;
                stack[top + 1] = node.second;
                top += 2;
            }
        }
        false
    }
}

/// Points strictly between `a` and `b` on the line that is equally far from
/// `f0` and `f1`, each with that distance. Everything is in grid units.
fn between_points(f0: Point, f1: Point, a: Point, b: Point) -> Vec<(Point, f64)> {
    let h = distance(f0, f1) / 2.0;
    let length = distance(a, b);
    if h < 1e-6 || length == 0.0 {
        return Vec::new();
    }
    let mid = [(f0[0] + f1[0]) / 2.0, (f0[1] + f1[1]) / 2.0];
    let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    let along = |p: Point| (p[0] - mid[0]) * u[0] + (p[1] - mid[1]) * u[1];
    let (xa, xb) = (along(a), along(b));
    // The distance sqrt(h² + x²) bends by at most 1 / h, like the parabola.
    let pieces = ((xb - xa).abs() / (8.0 * h).sqrt())
        .ceil()
        .clamp(1.0, 500.0) as usize;
    (1..pieces)
        .map(|i| {
            let t = i as f64 / pieces as f64;
            let x = xa + (xb - xa) * t;
            (
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
                (h * h + x * x).sqrt(),
            )
        })
        .collect()
}

/// Points strictly between `a` and `b` on the parabola that is equally far
/// from `focus` and from the line through `l0` and `l1`, each with that
/// distance, close enough together that straight pieces stay within a grid
/// unit of the curve. Everything is in grid units.
fn parabola(focus: Point, l0: Point, l1: Point, a: Point, b: Point) -> Vec<(Point, f64)> {
    let length = distance(l0, l1);
    if length == 0.0 {
        return Vec::new();
    }
    let u = [(l1[0] - l0[0]) / length, (l1[1] - l0[1]) / length];
    let along = |p: Point| (p[0] - l0[0]) * u[0] + (p[1] - l0[1]) * u[1];
    let foot_at = along(focus);
    let foot = [l0[0] + u[0] * foot_at, l0[1] + u[1] * foot_at];
    let h = distance(focus, foot);
    if h < 1e-6 {
        return Vec::new();
    }
    let n = [(focus[0] - foot[0]) / h, (focus[1] - foot[1]) / h];
    let (xa, xb) = (along(a) - foot_at, along(b) - foot_at);
    // A chord of a parabola with curvature 1 / h strays dx² / (8 h) from it.
    let pieces = ((xb - xa).abs() / (8.0 * h).sqrt())
        .ceil()
        .clamp(1.0, 500.0) as usize;
    (1..pieces)
        .map(|i| {
            let x = xa + (xb - xa) * i as f64 / pieces as f64;
            let y = (x * x + h * h) / (2.0 * h);
            (
                [foot[0] + u[0] * x + n[0] * y, foot[1] + u[1] * x + n[1] * y],
                y,
            )
        })
        .collect()
}

fn snap(mm: f64) -> i32 {
    (mm * UNITS_PER_MM).round() as i32
}

/// A point of the grid, in grid units.
type Unit = [i32; 2];

/// True when the grid folds `region` to nothing all over: no part of it is a
/// grid unit across, so it has no middle line and nothing in it to carve.
pub fn folds_to_nothing(region: &Region) -> bool {
    matches!(segments(region), Err(MedialError::TooSmall(_)))
}

/// The grid's own reach, in grid units: snapping moves a point by up to 0.71
/// units, so two edges that were apart can come up to 1.42 units closer.
/// Two crossing segments are taken for the grid's doing when an end of one
/// lies within this of the other, or a corner at one of their ends is no
/// thicker (see `shallow`).
const MEND_LIMIT: f64 = 2.0;

/// The segments of `region`'s rings on the grid, ring after ring, as the
/// Voronoi library takes them. An outline that snapping leaves within the
/// library's rules is passed on exactly as snapped; one it broke is mended.
fn segments(region: &Region) -> Result<Vec<[i32; 4]>, MedialError> {
    let rings = snapped(region)?;
    let found = defects(&rings);
    if found.is_empty() {
        return Ok(segments_of(&rings));
    }
    Ok(segments_of(&mend(&rings, &found)?))
}

/// The rings of `region` on the grid, without repeated points. A hole that
/// folds to fewer than three points is narrower than the grid, and goes; an
/// outline that does is refused.
fn snapped(region: &Region) -> Result<Vec<Vec<Unit>>, MedialError> {
    let mut rings: Vec<Vec<Unit>> = Vec::new();
    for (k, ring) in region.rings().enumerate() {
        let mut pts: Vec<Unit> = Vec::with_capacity(ring.len());
        for p in ring {
            let q = [snap(p[0]), snap(p[1])];
            if pts.last() != Some(&q) {
                pts.push(q);
            }
        }
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        if pts.len() < 3 {
            if k == 0 {
                let at = ring.first().copied().unwrap_or([0.0, 0.0]);
                return Err(MedialError::TooSmall(at));
            }
            continue;
        }
        rings.push(pts);
    }
    Ok(rings)
}

fn segments_of(rings: &[Vec<Unit>]) -> Vec<[i32; 4]> {
    let mut segments: Vec<[i32; 4]> = Vec::new();
    for pts in rings {
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            segments.push([a[0], a[1], b[0], b[1]]);
        }
    }
    segments
}

/// A segment of the rings: its ring, and the point of the ring it starts
/// from. The same pair names that point.
type Seg = (usize, usize);

/// What the Voronoi library does not allow: segments may meet only at their
/// end points. Two rings may share a point, and so may two stretches of one
/// ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Defect {
    /// A segment of no length.
    Empty(Seg),
    /// Two segments along one line that overlap: a spike folded flat, or two
    /// stretches of outline lying on each other.
    Overlap(Seg, Seg),
    /// An end of the second segment lies inside the first.
    Inside(Seg, Seg),
    /// Two segments crossing.
    Crossing(Seg, Seg),
}

impl Defect {
    fn segments(self) -> (Seg, Seg) {
        match self {
            Defect::Empty(s) => (s, s),
            Defect::Overlap(s, t) | Defect::Inside(s, t) | Defect::Crossing(s, t) => (s, t),
        }
    }
}

fn real(p: Unit) -> Point {
    [p[0] as f64, p[1] as f64]
}

fn ends(rings: &[Vec<Unit>], (r, k): Seg) -> (Unit, Unit) {
    let ring = &rings[r];
    (ring[k], ring[(k + 1) % ring.len()])
}

/// Twice the signed area of the triangle `a`, `b`, `c`, positive when it
/// turns left. Exact for any grid points.
fn orient(a: Unit, b: Unit, c: Unit) -> i128 {
    let d = |p: Unit, q: Unit| (q[0] as i128 - p[0] as i128, q[1] as i128 - p[1] as i128);
    let ((x1, y1), (x2, y2)) = (d(a, b), d(a, c));
    x1 * y2 - y1 * x2
}

/// True when `p`, on the line through `a` and `b`, lies strictly between them.
fn strictly_inside(a: Unit, b: Unit, p: Unit) -> bool {
    p != a
        && p != b
        && (a[0].min(b[0])..=a[0].max(b[0])).contains(&p[0])
        && (a[1].min(b[1])..=a[1].max(b[1])).contains(&p[1])
}

/// Along the line through `a` and `b`, which axis it runs more along.
fn axis(a: Unit, b: Unit) -> usize {
    let span = |i: usize| (b[i] as i64 - a[i] as i64).abs();
    usize::from(span(0) < span(1))
}

/// How far a segment runs along whichever axis it runs more, units.
fn extent(a: Unit, b: Unit) -> f64 {
    let span = |i: usize| (b[i] as f64 - a[i] as f64).abs();
    span(0).max(span(1))
}

/// The defect between two segments of the rings, if any.
fn defect_between(rings: &[Vec<Unit>], s: Seg, t: Seg) -> Option<Defect> {
    let ((a, b), (c, d)) = (ends(rings, s), ends(rings, t));
    let (o1, o2) = (orient(a, b, c), orient(a, b, d));
    let (o3, o4) = (orient(c, d, a), orient(c, d, b));
    if o1 == 0 && o2 == 0 {
        let i = axis(a, b);
        let span = |p: Unit, q: Unit| (p[i].min(q[i]), p[i].max(q[i]));
        let ((lo1, hi1), (lo2, hi2)) = (span(a, b), span(c, d));
        return (hi1.min(hi2) > lo1.max(lo2)).then_some(Defect::Overlap(s, t));
    }
    if (o1 == 0 && strictly_inside(a, b, c)) || (o2 == 0 && strictly_inside(a, b, d)) {
        return Some(Defect::Inside(s, t));
    }
    if (o3 == 0 && strictly_inside(c, d, a)) || (o4 == 0 && strictly_inside(c, d, b)) {
        return Some(Defect::Inside(t, s));
    }
    let crossing = o1.signum() * o2.signum() < 0 && o3.signum() * o4.signum() < 0;
    crossing.then_some(Defect::Crossing(s, t))
}

#[cfg(test)]
thread_local! {
    /// How many times rings were checked on this thread, and how many pairs
    /// of segments were tested, for the tests to count.
    static CHECKED: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// Every defect of the rings, in a fixed order. Only segments that may meet
/// are tested against each other, so the work grows with the number of
/// segments and not with its square.
fn defects(rings: &[Vec<Unit>]) -> Vec<Defect> {
    let segs: Vec<Seg> = rings
        .iter()
        .enumerate()
        .flat_map(|(r, ring)| (0..ring.len()).map(move |k| (r, k)))
        .collect();
    let mut found: Vec<Defect> = Vec::new();
    let mut bounds = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for &s in &segs {
        let (a, b) = ends(rings, s);
        if a == b {
            found.push(Defect::Empty(s));
        }
        for p in [a, b] {
            bounds[0] = bounds[0].min(p[0] as i64);
            bounds[1] = bounds[1].min(p[1] as i64);
            bounds[2] = bounds[2].max(p[0] as i64);
            bounds[3] = bounds[3].max(p[1] as i64);
        }
    }
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    if !segs.is_empty() {
        let ids: Vec<u32> = (0..segs.len() as u32).collect();
        near_pairs(rings, &segs, &ids, bounds, 0, &mut pairs);
    }
    pairs.sort_unstable();
    pairs.dedup();
    #[cfg(test)]
    CHECKED.with(|checked| {
        let (times, tested) = checked.get();
        checked.set((times + 1, tested + pairs.len()));
    });
    for (s, t) in pairs {
        if let Some(defect) = defect_between(rings, segs[s as usize], segs[t as usize]) {
            found.push(defect);
        }
    }
    found.sort();
    found
}

/// Up to this many segments, all pairs of them are tested.
const FEW: usize = 32;

/// Adds to `out` every pair of the segments `ids` that may meet within
/// `bounds` (x0, y0, x1, y1, grid units, the cells of the last units
/// included). The bounds are cut into cells about as long as a segment and no
/// more than four to a segment, and a cell that many segments pass through is
/// cut again: a dense detail in a large drawing costs about what it would
/// alone.
fn near_pairs(
    rings: &[Vec<Unit>],
    segs: &[Seg],
    ids: &[u32],
    bounds: [i64; 4],
    depth: u32,
    out: &mut Vec<(u32, u32)>,
) {
    let [x0, y0, x1, y1] = bounds;
    let (w, h) = ((x1 - x0 + 1) as f64, (y1 - y0 + 1) as f64);
    let n = ids.len() as f64;
    let lengths: f64 = ids
        .iter()
        .map(|&id| {
            let (a, b) = ends(rings, segs[id as usize]);
            extent(a, b).min(w.max(h))
        })
        .sum();
    let cell = (lengths / n).max((w * h / (4.0 * n)).sqrt()).max(1.0).ceil();
    if ids.len() <= FEW || depth == 8 || cell >= w.max(h) {
        for (i, &s) in ids.iter().enumerate() {
            for &t in &ids[i + 1..] {
                out.push((s.min(t), s.max(t)));
            }
        }
        return;
    }
    let (nx, ny) = ((w / cell).ceil() as usize, (h / cell).ceil() as usize);
    let index = |v: f64, from: i64, count: usize| {
        (((v - from as f64) / cell).floor().max(0.0) as usize).min(count - 1)
    };
    // A little beyond the bounds, for the rounding of the steps below.
    let margin = [
        x0 as f64 - 2.0,
        y0 as f64 - 2.0,
        x1 as f64 + 3.0,
        y1 as f64 + 3.0,
    ];
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); nx * ny];
    for &id in ids {
        let (a, b) = ends(rings, segs[id as usize]);
        let Some((p, q)) = clip(real(a), real(b), margin) else {
            continue;
        };
        // In pieces no longer than half a cell each way: every cell a piece
        // passes through meets its box, made a unit wider for the rounding.
        let steps = ((q[0] - p[0]).abs().max((q[1] - p[1]).abs()) * 2.0 / cell)
            .ceil()
            .max(1.0) as usize;
        let at = |k: usize| {
            let t = k as f64 / steps as f64;
            [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
        };
        for j in 0..steps {
            let (u, v) = (at(j), at(j + 1));
            let (cx0, cx1) = (
                index(u[0].min(v[0]) - 1.0, x0, nx),
                index(u[0].max(v[0]) + 1.0, x0, nx),
            );
            let (cy0, cy1) = (
                index(u[1].min(v[1]) - 1.0, y0, ny),
                index(u[1].max(v[1]) + 1.0, y0, ny),
            );
            for cy in cy0..=cy1 {
                for cx in cx0..=cx1 {
                    let here = &mut cells[cy * nx + cx];
                    if here.last() != Some(&id) {
                        here.push(id);
                    }
                }
            }
        }
    }
    let size = cell as i64;
    for (c, here) in cells.iter().enumerate() {
        if here.len() < 2 {
            continue;
        }
        let (cx, cy) = ((c % nx) as i64, (c / nx) as i64);
        let inner = [
            x0 + cx * size,
            y0 + cy * size,
            (x0 + (cx + 1) * size - 1).min(x1),
            (y0 + (cy + 1) * size - 1).min(y1),
        ];
        near_pairs(rings, segs, here, inner, depth + 1, out);
    }
}

/// The part of the segment from `a` to `b` within the box (x0, y0, x1, y1).
fn clip(a: Point, b: Point, [x0, y0, x1, y1]: [f64; 4]) -> Option<(Point, Point)> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a[0] - x0),
        (dx, x1 - a[0]),
        (-dy, a[1] - y0),
        (dy, y1 - a[1]),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    let at = |t: f64| [a[0] + dx * t, a[1] + dy * t];
    (t0 <= t1).then(|| (at(t0), at(t1)))
}

/// Mends what snapping did to the rings. Every crossing must be shallow
/// enough for the grid to have made it. The rings are then drawn anew around
/// the area they enclose, read by the even-odd rule as the region is. That
/// keeps all of the area that has some width and drops what has none: a
/// spike folded flat, edges lying on each other, a wall or a gap that closed
/// up. So two holes whose wall closed become one, and a hole that came onto
/// the outline becomes a notch in it.
fn mend(rings: &[Vec<Unit>], found: &[Defect]) -> Result<Vec<Vec<Unit>>, MedialError> {
    for &defect in found {
        if matches!(defect, Defect::Crossing(..)) && !shallow(rings, defect) {
            return Err(MedialError::Crossing(place(rings, defect)));
        }
    }
    let remade = remade(rings);
    // Checked before any of it goes to the library. Taking whole rings out
    // below cannot make a defect: it leaves fewer segments, as they were.
    if let Some(&defect) = defects(&remade).first() {
        return Err(MedialError::Crossing(place(&remade, defect)));
    }
    let mended: Vec<Vec<Unit>> = remade.into_iter().filter(|r| !thin(r)).collect();
    if mended.is_empty() {
        return Err(MedialError::TooSmall(place(rings, found[0])));
    }
    Ok(mended)
}

/// True when a crossing looks like the grid's doing: an end of one of the
/// two segments lies within [`MEND_LIMIT`] of the other, or one of their
/// ends is a corner no thicker than that. The test is local: a shape drawn
/// crossing itself by far, where one end of the crossing segments happens to
/// lie that near, is mended as the even-odd rule reads it, not refused. That
/// is enough here, since in a build every outline comes out of a union or a
/// difference, which do not cross: only rounding makes them cross, and then
/// by no more than this.
fn shallow(rings: &[Vec<Unit>], defect: Defect) -> bool {
    let (s, t) = defect.segments();
    let ((a, b), (c, d)) = (ends(rings, s), ends(rings, t));
    let near = |p: Unit, (q, r): (Unit, Unit)| {
        point_segment_distance(real(p), real(q), real(r)) <= MEND_LIMIT
    };
    let thin = |(r, k): Seg| {
        let ring = &rings[r];
        let n = ring.len();
        thickness(ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]) <= MEND_LIMIT
    };
    let next = |(r, k): Seg| (r, (k + 1) % rings[r].len());
    near(c, (a, b))
        || near(d, (a, b))
        || near(a, (c, d))
        || near(b, (c, d))
        || [s, next(s), t, next(t)].into_iter().any(thin)
}

/// Across this, in grid units, a ring has no width on the grid.
const HAIR: f64 = 1.0;

/// True when no disc wider than [`HAIR`] fits in `ring`: a hair, or a crumb,
/// that the overlay makes of a spike folded over itself or a loop that
/// crossed itself. There is nothing in it to carve.
fn thin(ring: &[Unit]) -> bool {
    let n = ring.len();
    let twice_area = (0..n)
        .map(|i| orient([0, 0], ring[i], ring[(i + 1) % n]))
        .sum::<i128>()
        .unsigned_abs() as f64;
    let perimeter: f64 = (0..n)
        .map(|i| distance(real(ring[i]), real(ring[(i + 1) % n])))
        .sum();
    // Every point of a ring lies within its widest disc's radius of the
    // outline, so its area is at most that radius times its length round.
    if twice_area / 2.0 > HAIR / 2.0 * perimeter {
        return false;
    }
    // Its own medial axis, checked as any is: when that cannot be had, the
    // ring is kept.
    match axis_of(&segments_of(&[ring.to_vec()])) {
        Ok(edges) => edges
            .iter()
            .all(|e| e.ra.max(e.rb) * UNITS_PER_MM <= HAIR / 2.0),
        Err(_) => false,
    }
}

/// How far the triangle `u`, `v`, `w` reaches from its sides at `v`, at most:
/// twice its area over its longest side.
fn thickness(u: Unit, v: Unit, w: Unit) -> f64 {
    let (u, v, w, twice) = (real(u), real(v), real(w), orient(u, v, w));
    let longest = distance(u, v).max(distance(v, w)).max(distance(u, w));
    if longest == 0.0 {
        0.0
    } else {
        twice.unsigned_abs() as f64 / longest
    }
}

/// The rings drawn anew around the area they enclose by the even-odd rule.
/// Every point kept is one of theirs, but where two edges cross, which is
/// rounded to the grid.
fn remade(rings: &[Vec<Unit>]) -> Vec<Vec<Unit>> {
    let contours: Vec<Vec<IntPoint<i64>>> = rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|p| IntPoint::new(p[0] as i64, p[1] as i64))
                .collect()
        })
        .collect();
    let keep = IntOverlayOptions {
        preserve_input_collinear: true,
        preserve_output_collinear: true,
        ..Default::default()
    };
    contours
        .simplify(FillRule::EvenOdd, keep)
        .into_iter()
        .flatten()
        .map(|contour| {
            contour
                .iter()
                .map(|p| [p.x as i32, p.y as i32])
                .collect::<Vec<Unit>>()
        })
        .filter(|ring| ring.len() >= 3)
        .collect()
}

/// Where a defect is, mm.
fn place(rings: &[Vec<Unit>], defect: Defect) -> Point {
    let (s, t) = defect.segments();
    let ((a, b), (c, d)) = (ends(rings, s), ends(rings, t));
    let at = match defect {
        Defect::Empty(_) => real(a),
        Defect::Inside(..) => {
            let first = orient(a, b, c) == 0 && strictly_inside(a, b, c);
            real(if first { c } else { d })
        }
        Defect::Overlap(..) => {
            // The middle of the stretch they share.
            let i = axis(a, b);
            let mut ps = [a, b, c, d];
            ps.sort_by_key(|p| p[i]);
            let (p, q) = (real(ps[1]), real(ps[2]));
            [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]
        }
        Defect::Crossing(..) => {
            let (oa, ob) = (orient(c, d, a) as f64, orient(c, d, b) as f64);
            let f = oa / (oa - ob);
            let (a, b) = (real(a), real(b));
            [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
        }
    };
    [at[0] / UNITS_PER_MM, at[1] / UNITS_PER_MM]
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::*;

    /// Grid snapping moves points by up to half a unit, so radii agree with the
    /// unsnapped region only to about a micrometre.
    const TOL: f64 = 2.0 / UNITS_PER_MM;

    fn max_radius(edges: &[MedialEdge]) -> f64 {
        edges.iter().flat_map(|e| [e.ra, e.rb]).fold(0.0, f64::max)
    }

    fn straight_length(edges: &[MedialEdge]) -> f64 {
        edges.iter().map(|e| distance(e.a, e.b)).sum()
    }

    /// The defining property: every medial vertex is exactly as far from the
    /// boundary as its reported radius, and lies inside the region.
    fn assert_inscribed(region: &Region, edges: &[MedialEdge]) {
        assert!(!edges.is_empty());
        for e in edges {
            for (p, r) in [(e.a, e.ra), (e.b, e.rb)] {
                let d = region.distance_to_boundary(p);
                assert!(
                    (d - r).abs() < TOL,
                    "radius {r} at {p:?} but boundary is {d} away"
                );
            }
        }
    }

    #[test]
    fn square_has_four_diagonals_meeting_at_centre() {
        let region = Region::new(rect(0.0, 0.0, 10.0, 10.0));
        let edges = medial_axis(&region).unwrap();
        assert_inscribed(&region, &edges);
        assert!((max_radius(&edges) - 5.0).abs() < TOL);
        let diagonals = 4.0 * 5.0 * std::f64::consts::SQRT_2;
        assert!((straight_length(&edges) - diagonals).abs() < 1e-3);
        assert!(edges.iter().all(|e| !e.curved));
    }

    #[test]
    fn rectangle_has_a_spine_of_constant_radius() {
        let region = Region::new(rect(0.0, 0.0, 20.0, 10.0));
        let edges = medial_axis(&region).unwrap();
        assert_inscribed(&region, &edges);
        let spine: f64 = edges
            .iter()
            .filter(|e| (e.ra - 5.0).abs() < TOL && (e.rb - 5.0).abs() < TOL)
            .map(|e| distance(e.a, e.b))
            .sum();
        assert!((spine - 10.0).abs() < 1e-3, "spine length {spine}");
    }

    #[test]
    fn l_shape_has_a_curved_edge_at_the_reflex_corner() {
        let region = Region::new(l_shape());
        let edges = medial_axis(&region).unwrap();
        assert_inscribed(&region, &edges);
        assert!(edges.iter().any(|e| e.curved));
        // Arms are 8 mm wide, so their spines have radius 4. The largest
        // circle sits in the elbow, touching both outer walls and the reflex
        // corner at (8, 8): r = 8 * (2 - sqrt(2)).
        let elbow = 8.0 * (2.0 - std::f64::consts::SQRT_2);
        assert!(
            (max_radius(&edges) - elbow).abs() < TOL,
            "max radius {}",
            max_radius(&edges)
        );
    }

    #[test]
    fn frame_with_hole_stays_between_the_walls() {
        let region = Region::with_holes(
            rect(0.0, 0.0, 30.0, 30.0),
            vec![rect_cw(10.0, 10.0, 20.0, 20.0)],
        );
        let edges = medial_axis(&region).unwrap();
        assert_inscribed(&region, &edges);
        // The frame is 10 mm wide all round, plus slightly more in the corners.
        assert!(max_radius(&edges) < 5.0 * std::f64::consts::SQRT_2);
        for e in &edges {
            assert!(region.contains([(e.a[0] + e.b[0]) / 2.0, (e.a[1] + e.b[1]) / 2.0]));
        }
    }

    #[test]
    fn star_tips_ramp_up_to_zero_radius() {
        let region = Region::new(star(0.0, 0.0, 20.0, 8.0));
        let edges = medial_axis(&region).unwrap();
        assert_inscribed(&region, &edges);
        let tips = edges
            .iter()
            .flat_map(|e| [e.ra, e.rb])
            .filter(|r| *r < TOL)
            .count();
        assert!(
            tips >= 5,
            "expected an edge reaching each of the 5 tips, got {tips}"
        );
    }

    #[test]
    fn flattened_circle_peaks_at_its_centre() {
        let region = Region::new(circle(50.0, 50.0, 25.0, 180));
        let edges = medial_axis(&region).unwrap();
        assert_inscribed(&region, &edges);
        // Inscribed radius of a regular 180-gon with circumradius 25.
        let apothem = 25.0 * (std::f64::consts::PI / 180.0).cos();
        assert!((max_radius(&edges) - apothem).abs() < TOL);
    }

    proptest::proptest! {
        /// Random spiky shapes with a hole: any radii at evenly spaced angles
        /// give a simple polygon, with a mix of sharp and reflex corners.
        #[test]
        fn random_radial_shapes_satisfy_the_inscribed_property(
            radii in proptest::collection::vec(5.0f64..30.0, 5..80),
            with_hole in proptest::bool::ANY,
        ) {
            let n = radii.len();
            let outer: Vec<Point> = radii
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let a = i as f64 / n as f64 * std::f64::consts::TAU;
                    [r * a.cos(), r * a.sin()]
                })
                .collect();
            let holes = if with_hole { vec![circle(0.0, 0.0, 2.0, 24)] } else { vec![] };
            let region = Region::with_holes(outer, holes);
            let edges = medial_axis(&region).unwrap();
            assert_inscribed(&region, &edges);
        }
    }

    #[test]
    fn a_shape_the_grid_folds_to_nothing_is_refused_with_the_place() {
        let line = Region::new(vec![[3.0, 4.0], [4.0, 4.0]]);
        assert!(matches!(medial_axis(&line), Err(MedialError::TooSmall([3.0, 4.0]))));
        // Three points 0.3 µm apart: one point on the grid.
        let speck = Region::new(vec![[5.0, 5.0], [5.0003, 5.0], [5.0, 5.0003]]);
        assert!(matches!(medial_axis(&speck), Err(MedialError::TooSmall([5.0, 5.0]))));
        // Three points on the grid, along one line: no area at all.
        let flat = Region::new(vec![[5.0, 5.0], [5.001, 5.0003], [5.002, 5.0]]);
        match medial_axis(&flat) {
            Err(MedialError::TooSmall(at)) => assert!(distance(at, [5.0, 5.0]) < 0.01, "{at:?}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_hole_the_grid_folds_to_nothing_goes() {
        let speck = vec![[5.0, 5.0], [5.0, 5.0003], [5.0003, 5.0]];
        let square = Region::with_holes(rect(0.0, 0.0, 10.0, 10.0), vec![speck]);
        let plain = Region::new(rect(0.0, 0.0, 10.0, 10.0));
        assert_eq!(segments(&square).unwrap(), segments(&plain).unwrap());
        // As does one that keeps three points along a line: it has no area.
        let flat = vec![[5.0, 5.0], [5.002, 5.0], [5.001, 5.0003]];
        let square = Region::with_holes(rect(0.0, 0.0, 10.0, 10.0), vec![flat]);
        let mended = segments(&square).unwrap();
        let rings = snapped(&plain).unwrap();
        let mut corners: Vec<[i32; 2]> = mended.iter().map(|s| [s[0], s[1]]).collect();
        corners.sort();
        let mut expected = rings[0].clone();
        expected.sort();
        assert_eq!(corners, expected);
    }

    /// Everything the library gives for a diagram, in its own order.
    fn diagram_of(segments: &[[i32; 4]]) -> Vec<(u64, u64, u64, u64, usize, usize)> {
        let diagram = Builder::<i32>::default()
            .with_segments(segments.iter())
            .unwrap()
            .build()
            .unwrap();
        let mut out = Vec::new();
        for edge in diagram.edges() {
            let id = edge.id();
            let bits = |v: Option<VertexIndex>| {
                v.map_or((u64::MAX, u64::MAX), |v| {
                    let v = diagram.vertex(v).unwrap();
                    (v.x().to_bits(), v.y().to_bits())
                })
            };
            let (a, b) = (bits(edge.vertex0()), bits(diagram.edge_get_vertex1(id).unwrap()));
            let cell = diagram.cell(edge.cell().unwrap()).unwrap();
            out.push((a.0, a.1, b.0, b.1, cell.source_index_2().0.usize(), id.usize()));
        }
        out
    }

    fn ring(points: &[[i32; 2]]) -> Vec<Unit> {
        points.to_vec()
    }

    /// Rings of grid points back in mm, holes and all, for the tests that
    /// compare with them.
    fn region_of(rings: &[Vec<Unit>]) -> Region {
        let mm = |ring: &Vec<Unit>| -> Vec<Point> {
            ring.iter()
                .map(|p| [p[0] as f64 / UNITS_PER_MM, p[1] as f64 / UNITS_PER_MM])
                .collect()
        };
        Region::with_holes(mm(&rings[0]), rings[1..].iter().map(mm).collect())
    }

    /// Twice the area the rings enclose by the even-odd rule, as long as
    /// they do not cross: the outline's less its holes'.
    fn twice_area(rings: &[Vec<Unit>]) -> i128 {
        let twice = |ring: &Vec<Unit>| -> i128 {
            (0..ring.len())
                .map(|i| orient([0, 0], ring[i], ring[(i + 1) % ring.len()]))
                .sum::<i128>()
                .abs()
        };
        twice(&rings[0]) - rings[1..].iter().map(twice).sum::<i128>()
    }

    fn checked() -> (usize, usize) {
        CHECKED.with(|checked| checked.get())
    }

    #[test]
    fn an_outline_the_grid_leaves_whole_reaches_the_library_as_snapped() {
        for region in [
            Region::new(rect(0.0, 0.0, 10.0, 10.0)),
            Region::new(l_shape()),
            Region::new(star(0.0, 0.0, 20.0, 8.0)),
            Region::new(circle(50.0, 50.0, 25.0, 180)),
            Region::with_holes(
                rect(0.0, 0.0, 30.0, 30.0),
                vec![rect_cw(10.0, 10.0, 20.0, 20.0)],
            ),
        ] {
            let rings = snapped(&region).unwrap();
            assert_eq!(defects(&rings), []);
            // The same segments in the same order: nothing is mended.
            assert_eq!(segments(&region).unwrap(), segments_of(&rings));
        }
    }

    #[test]
    fn rings_may_share_a_point() {
        // A hole touching the outline at its corner, and a ring passing
        // twice through one of its points: both allowed by the library, and
        // its diagram of them is the same every time.
        let touching = [
            ring(&[[0, 0], [100, 0], [100, 100], [0, 100]]),
            ring(&[[0, 0], [30, 50], [50, 30]]),
        ];
        let pinched = [ring(&[[0, 0], [40, 0], [20, 20], [40, 40], [0, 40], [20, 20]])];
        for rings in [&touching[..], &pinched[..]] {
            assert_eq!(defects(rings), []);
            let first = diagram_of(&segments_of(rings));
            for _ in 0..20 {
                assert_eq!(diagram_of(&segments_of(rings)), first);
            }
        }
    }

    #[test]
    fn every_kind_of_defect_is_found() {
        let square = ring(&[[0, 0], [100, 0], [100, 100], [0, 100]]);
        let found = |rings: &[Vec<Unit>]| defects(rings);

        let repeated = [ring(&[[0, 0], [100, 0], [100, 0], [0, 100]])];
        assert_eq!(found(&repeated), [Defect::Empty((0, 1))]);

        // Along the top, back 5 units, then on: the 5 units lie twice.
        let folded = [ring(&[[0, 0], [100, 0], [100, 100], [40, 100], [45, 100], [0, 100]])];
        assert!(found(&folded).contains(&Defect::Overlap((0, 2), (0, 3))));

        // A hole with a corner on the outline's bottom edge.
        let t = [square.clone(), ring(&[[50, 0], [40, 20], [60, 20]])];
        assert!(found(&t).contains(&Defect::Inside((0, 0), (1, 0))), "{:?}", found(&t));

        let bow_tie = [ring(&[[0, 0], [10, 10], [10, 0], [0, 10]])];
        assert_eq!(found(&bow_tie), [Defect::Crossing((0, 0), (0, 2))]);

        // A hole reaching out through the outline.
        let out = [square, ring(&[[90, 40], [90, 60], [110, 60], [110, 40]])];
        let crossings = found(&out)
            .iter()
            .filter(|d| matches!(d, Defect::Crossing(..)))
            .count();
        assert_eq!(crossings, 2, "{:?}", found(&out));
    }

    /// Every pair tested, one against another.
    fn defects_of_every_pair(rings: &[Vec<Unit>]) -> Vec<Defect> {
        let segs: Vec<Seg> = rings
            .iter()
            .enumerate()
            .flat_map(|(r, ring)| (0..ring.len()).map(move |k| (r, k)))
            .collect();
        let mut found: Vec<Defect> = Vec::new();
        for (i, &s) in segs.iter().enumerate() {
            let (a, b) = ends(rings, s);
            if a == b {
                found.push(Defect::Empty(s));
            }
            for &t in &segs[i + 1..] {
                found.extend(defect_between(rings, s, t));
            }
        }
        found.sort();
        found
    }

    #[test]
    fn the_check_finds_what_testing_every_pair_finds() {
        // Random rings on small grids, where points fall on each other and
        // on edges often; some with long edges among many short ones, some
        // with enough segments for the cells to be cut again.
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = |below: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % below
        };
        let mut found_some = 0;
        for case in 0..600 {
            let span = [8, 40, 400, 100_000][case % 4];
            let count = 1 + next(3) as usize;
            let mut rings = Vec::new();
            for _ in 0..count {
                let n = 3 + next(if case % 5 == 0 { 300 } else { 30 }) as usize;
                let mut pts: Vec<Unit> = Vec::new();
                for _ in 0..n {
                    let p = if next(10) == 0 {
                        [next(span * 50) as i32 - 25 * span as i32, next(span) as i32]
                    } else {
                        [next(span) as i32, next(span) as i32]
                    };
                    pts.push(p);
                }
                rings.push(pts);
            }
            let expected = defects_of_every_pair(&rings);
            found_some += usize::from(!expected.is_empty());
            assert_eq!(defects(&rings), expected, "case {case}");
        }
        assert!(found_some > 300);
    }

    #[test]
    fn a_dense_detail_in_a_large_drawing_is_checked_in_proportion() {
        // A 300 mm square with a hole 10 mm across of 5 000 points.
        let hole = circle(150.0, 150.0, 5.0, 5000).into_iter().rev().collect();
        let region = Region::with_holes(rect(0.0, 0.0, 300.0, 300.0), vec![hole]);
        let rings = snapped(&region).unwrap();
        let n: usize = rings.iter().map(Vec::len).sum();
        let before = checked();
        assert_eq!(defects(&rings), []);
        let tested = checked().1 - before.1;
        assert!(tested < 20 * n, "{tested} pairs tested for {n} segments");
    }

    #[test]
    fn thousands_of_spikes_are_mended_at_once() {
        // Along the bottom of a square, 3 000 spikes 4 units long that lie
        // flat on the edge: each one goes out and back the same way.
        let mut outline: Vec<Unit> = vec![[0, 0]];
        for i in 0..3000 {
            let x = 10 + 10 * i;
            outline.extend([[x, 0], [x + 4, 0], [x + 2, 0]]);
        }
        outline.extend([[30_020, 0], [30_020, 30_000], [0, 30_000]]);
        let rings = vec![outline];
        let found = defects(&rings);
        assert!(found.len() >= 3000);
        let before = checked();
        let mended = mend(&rings, &found).unwrap();
        // One check of what came out, and no more.
        assert_eq!(checked().0 - before.0, 1);
        assert_eq!(defects(&mended), []);
        let square = ring(&[[0, 0], [30_020, 0], [30_020, 30_000], [0, 30_000]]);
        assert_eq!(twice_area(&mended), twice_area(&[square]));
    }

    #[test]
    fn a_spike_the_grid_folds_flat_is_taken_out() {
        let region = rounded_spike();
        let rings = snapped(&region).unwrap();
        // The spike back from (87611, 39309) to (87616, 39309) lies on the
        // edge it came along.
        let found = defects(&rings);
        assert!(found.contains(&Defect::Overlap((0, 7), (0, 8))));
        let tip = [[109611, 39309], [87611, 39309], [87616, 39309]];
        assert_eq!(rings[0][7..10], tip[..]);
        let mended = mend(&rings, &found).unwrap();
        assert_eq!(defects(&mended), []);
        // The same points but the tip, and the same area.
        assert_eq!(mended.len(), 1);
        let mut kept = mended[0].clone();
        kept.sort();
        let mut expected = rings[0].clone();
        expected.remove(8);
        expected.sort();
        assert_eq!(kept, expected);
        assert_eq!(twice_area(&mended), twice_area(&rings));
    }

    #[test]
    fn a_spike_at_the_start_of_a_ring_is_taken_out() {
        // The same spike, its tip the ring's first point: its segments are
        // the ring's last and first.
        let mut rings = snapped(&rounded_spike()).unwrap();
        rings[0].rotate_left(8);
        assert_eq!(rings[0][0], [87611, 39309]);
        let found = defects(&rings);
        let last = rings[0].len() - 1;
        assert!(found.contains(&Defect::Overlap((0, 0), (0, last))), "{found:?}");
        let mended = mend(&rings, &found).unwrap();
        assert_eq!(defects(&mended), []);
        assert!(!mended[0].contains(&[87611, 39309]));
    }

    #[test]
    fn a_crossing_the_grid_makes_is_mended() {
        let rings = snapped(&rounded_crossing()).unwrap();
        let found = defects(&rings);
        assert!(found
            .iter()
            .any(|d| matches!(d, Defect::Crossing((1, _), (1, _)))));
        let mended = mend(&rings, &found).unwrap();
        assert_eq!(defects(&mended), []);
        // The outer ring is as it was. Every point of the mended rings lies
        // on the snapped ones, but where two edges crossed, within a unit.
        assert!(rings[0].iter().all(|p| mended.iter().flatten().any(|q| q == p)));
        let old = region_of(&rings);
        for p in mended.iter().flatten() {
            let mm = [p[0] as f64 / UNITS_PER_MM, p[1] as f64 / UNITS_PER_MM];
            let off = old.distance_to_boundary(mm);
            assert!(off <= 1.0 / UNITS_PER_MM, "{p:?} is {off} mm off");
        }
    }

    #[test]
    fn edges_the_grid_lays_on_each_other_are_joined() {
        let square = rect(0.0, 0.0, 10.0, 10.0);
        // Two holes with a wall 0.3 µm thick between them: one hole.
        let walled = Region::with_holes(
            square.clone(),
            vec![rect_cw(2.0, 2.0, 5.0, 5.0), rect_cw(5.0003, 2.0, 8.0, 5.0)],
        );
        // A hole 0.3 µm from the outline's bottom edge: a notch.
        let notched = Region::with_holes(square.clone(), vec![rect_cw(2.0, 0.0003, 5.0, 5.0)]);
        // Two shapes 0.1 µm apart, holes in the waste around them: one hole.
        let pair = Region::with_holes(
            square,
            vec![rect_cw(2.0, 2.0, 5.0, 5.0), rect_cw(5.0001, 3.0, 8.0, 6.0)],
        );
        for (region, rings_left) in [(walled, 2), (notched, 1), (pair, 2)] {
            let rings = snapped(&region).unwrap();
            let found = defects(&rings);
            assert!(found.iter().any(|d| matches!(d, Defect::Overlap(..))), "{found:?}");
            let mended = mend(&rings, &found).unwrap();
            assert_eq!(defects(&mended), []);
            assert_eq!(mended.len(), rings_left, "{mended:?}");
            // Only what had no width is gone.
            assert_eq!(twice_area(&mended), twice_area(&rings));
            let first = medial_axis(&region).unwrap();
            for _ in 0..10 {
                assert_eq!(medial_axis(&region).unwrap(), first);
            }
        }
    }

    #[test]
    fn a_crossing_deeper_than_the_grid_can_make_is_refused() {
        // A hole's corner 2 units through the outline's bottom edge is taken
        // for the grid's doing; 3 units is not.
        let square = || ring(&[[0, 0], [1000, 0], [1000, 1000], [0, 1000]]);
        for (depth, mended) in [(2, true), (3, false)] {
            let rings = vec![square(), ring(&[[500, -depth], [400, 200], [600, 200]])];
            let found = defects(&rings);
            assert!(matches!(found[0], Defect::Crossing(..)));
            match mend(&rings, &found) {
                Ok(rings) => {
                    assert!(mended, "{depth} units");
                    assert_eq!(defects(&rings), []);
                }
                Err(MedialError::Crossing(at)) => {
                    assert!(!mended, "{depth} units");
                    assert!(distance(at, [0.5, 0.0]) < 0.01, "{at:?}");
                }
                Err(e) => panic!("{e:?}"),
            }
        }
        // The same at a ring's last segment, which ends at its first point.
        let bow_tie = vec![ring(&[[10, 10], [10, 0], [0, 10], [0, 0]])];
        let found = defects(&bow_tie);
        assert!(found.contains(&Defect::Crossing((0, 1), (0, 3))), "{found:?}");
        assert!(matches!(mend(&bow_tie, &found), Err(MedialError::Crossing(_))));
    }

    #[test]
    fn outlines_the_grid_breaks_give_the_same_axis_every_time() {
        for region in [rounded_spike(), rounded_crossing()] {
            let first = medial_axis(&region).unwrap();
            // Taking out a spike's tip takes away the end of a line of no
            // width, which may lie further than the grid from what is left:
            // the radii are those of the outline as mended.
            let rings = snapped(&region).unwrap();
            let mended = mend(&rings, &defects(&rings)).unwrap();
            assert_inscribed(&region_of(&mended), &first);
            for _ in 0..50 {
                assert_eq!(medial_axis(&region).unwrap(), first);
            }
        }
    }

    #[test]
    fn an_outline_that_crosses_itself_is_refused_with_the_place() {
        let bow_tie = Region::new(vec![[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]]);
        match medial_axis(&bow_tie) {
            Err(MedialError::Crossing(at)) => {
                assert!(distance(at, [5.0, 5.0]) < 1e-9, "{at:?}");
            }
            other => panic!("{other:?}"),
        }
        // A hole through the outline, by far more than the grid.
        let through = Region::with_holes(
            rect(0.0, 0.0, 10.0, 10.0),
            vec![rect_cw(9.0, 4.0, 11.0, 6.0)],
        );
        assert!(matches!(medial_axis(&through), Err(MedialError::Crossing(_))));
    }

    /// The rule the carving rests on: no point of the middle line claims
    /// more room than the shape as drawn leaves it. Where one claims more,
    /// what of its disc lies outside the drawn shape, further than a hair
    /// from its outline, must be under 0.003 mm²: the bit may cross a crack
    /// or a fin the grid closed, and no more.
    fn assert_room_as_drawn(region: &Region, edges: &[MedialEdge]) {
        let hair = 2.0 / UNITS_PER_MM;
        for e in edges {
            let middle = [(e.a[0] + e.b[0]) / 2.0, (e.a[1] + e.b[1]) / 2.0];
            for (p, r) in [(e.a, e.ra), (e.b, e.rb), (middle, (e.ra + e.rb) / 2.0)] {
                let near = region.distance_to_boundary(p);
                let room = if region.contains(p) { near } else { -near };
                if r <= room + hair {
                    continue;
                }
                let (n, step) = (24i64, r / 24.0);
                let mut off = 0.0;
                for a in -n..=n {
                    for b in -n..=n {
                        let q = [p[0] + a as f64 * step, p[1] + b as f64 * step];
                        if distance(q, p) <= r - hair
                            && !region.contains(q)
                            && region.distance_to_boundary(q) > hair
                        {
                            off += step * step;
                        }
                    }
                }
                assert!(off < 0.003, "a middle line {r} mm wide at {p:?} has {off} mm² outside");
            }
        }
    }

    #[test]
    fn a_hair_the_mend_leaves_has_no_middle_line_beside_it() {
        // The spike's ring the overlay leaves a unit wide beside the outline
        // goes, and nothing between it and the outline is kept.
        let region = spike_hair();
        let rings = snapped(&region).unwrap();
        let mended = mend(&rings, &defects(&rings)).unwrap();
        assert_eq!(mended.len(), 1, "{mended:?}");
        for region in [spike_hair(), folded_spikes()] {
            assert_room_as_drawn(&region, &medial_axis(&region).unwrap());
        }
    }

    #[test]
    fn a_spike_folded_flat_goes_and_one_a_unit_wide_stays() {
        // A square with a spike folded flat out of its bottom, which calls
        // for the mend, and a spike 3 mm long and a unit wide at its base out
        // of its top. The first has no width and goes; the second is kept as
        // drawn, a wall the bit stays clear of.
        let square = ring(&[
            [0, 0],
            [500, 0],
            [500, -3000],
            [500, 0],
            [10_000, 0],
            [10_000, 10_000],
            [5001, 10_000],
            [5000, 13_000],
            [5000, 10_000],
            [0, 10_000],
        ]);
        let rings = vec![square];
        let found = defects(&rings);
        assert!(!found.is_empty());
        let mended = mend(&rings, &found).unwrap();
        assert_eq!(mended.len(), 1);
        assert!(mended[0].iter().all(|p| p[1] >= 0), "{mended:?}");
        assert!(mended[0].contains(&[5000, 13_000]), "{mended:?}");
    }

    #[test]
    fn a_ring_no_wider_than_the_grid_is_thin() {
        // 3 mm long and one unit wide at the base, as the overlay leaves a
        // spike that crossed itself: thin. Two units wide all along: not.
        assert!(thin(&ring(&[[75876, 138614], [72743, 137829], [75876, 138613]])));
        assert!(thin(&ring(&[[0, 0], [3000, 0], [3000, 1], [0, 1]])));
        assert!(!thin(&ring(&[[0, 0], [3000, 0], [3000, 2], [0, 2]])));
        // Thin along most of it, but with room for a wide disc at one end.
        assert!(!thin(&ring(&[[0, 0], [3000, 0], [3000, 1], [10, 1], [10, 50], [0, 50]])));
    }

    #[test]
    fn the_mend_drops_a_hair_ring_and_keeps_what_a_clean_outline_keeps() {
        // A square with a spike folded flat, which calls for the mend, and
        // beside it a ring the overlay passes on as it is: a hair, a unit
        // wide, goes; a strip 2 units wide stays, as it would without the
        // spike.
        let square = ring(&[
            [0, 0],
            [500, 0],
            [500, -3000],
            [500, 0],
            [10_000, 0],
            [10_000, 10_000],
            [0, 10_000],
        ]);
        let hair = ring(&[[12_000, 0], [15_000, 0], [15_000, 1], [12_000, 1]]);
        let strip = ring(&[[12_000, 100], [15_000, 100], [15_000, 102], [12_000, 102]]);
        let rings = vec![square, hair.clone(), strip.clone()];
        let mended = mend(&rings, &defects(&rings)).unwrap();
        assert_eq!(mended.len(), 2, "{mended:?}");
        assert!(mended.iter().all(|r| !r.contains(&[15_000, 1])));
        assert!(mended.iter().any(|r| r.contains(&[15_000, 102])));
        // Alone and clean, the strip reaches the library as it is.
        assert_eq!(defects(&[strip.clone()]), []);
        assert!(axis_of(&segments_of(&[strip])).is_ok());
    }

    #[test]
    fn outlines_with_hairs_slits_and_folded_spikes_keep_their_middle_lines_inside() {
        // Shapes as the union of a drawing hands them over, with spikes in
        // and out less than 1.5 µm wide that may cross themselves, slots with
        // gaps under a few µm, and corners brought to within a hair of an
        // edge, for fixed seeds.
        let mut seed: u64 = 0x5DEE_CE66_D1CE_4E5B;
        let mut f = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let widths = [0.0, 0.0002, 0.0005, 0.0009, 0.001, 0.0014];
        for case in 0..240 {
            let (x, y) = (f() * 50.0, f() * 50.0);
            let mut outer: Vec<Point> = match case % 3 {
                0 => rect(x, y, x + 15.0 + 25.0 * f(), y + 10.0 + 20.0 * f()),
                1 => star(x + 15.0, y + 15.0, 15.0, 7.0),
                _ => vec![
                    [x + 5.0, y],
                    [x + 30.0, y + 3.0],
                    [x + 35.0, y + 20.0],
                    [x + 18.0, y + 32.0],
                    [x, y + 18.0],
                ],
            };
            match case % 4 {
                0 | 1 => {
                    // Spikes out or in: up an edge and back a hair along.
                    for _ in 0..1 + (f() * 3.0) as usize {
                        let n = outer.len();
                        let i = (f() * n as f64) as usize % n;
                        let (a, b) = (outer[i], outer[(i + 1) % n]);
                        let len = distance(a, b);
                        let (ux, uy) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
                        let w = widths[(f() * 6.0) as usize % 6];
                        let t = 0.2 + 0.6 * f();
                        let side = if case % 4 == 0 { 1.0 } else { -1.0 };
                        let long = 0.5 + 9.5 * f();
                        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                        let q = [p[0] + ux * w, p[1] + uy * w];
                        // Its tip a little to one side, so that it may cross
                        // itself.
                        let skew = (f() - 0.5) * 0.0008;
                        let tip = [
                            p[0] + ux * (w / 2.0 + skew) - uy * side * long,
                            p[1] + uy * (w / 2.0 + skew) + ux * side * long,
                        ];
                        outer.splice(i + 1..i + 1, [p, tip, q]);
                    }
                }
                2 => {
                    // A slot down from the top whose sides stand a hair apart.
                    let gaps = [0.0, 0.0001, 0.0003, 0.0005, 0.0009, 0.001, 0.0012, 0.002];
                    let g = gaps[(f() * 8.0) as usize % 8];
                    let (w, d) = (6.0 + 8.0 * f(), 5.0 + 10.0 * f());
                    outer = vec![
                        [x, y],
                        [x + 2.0 * w + g, y],
                        [x + 2.0 * w + g, y + 20.0],
                        [x + w + g, y + 20.0],
                        [x + w + g, y + 20.0 - d],
                        [x + w, y + 20.0 - d],
                        [x + w, y + 20.0],
                        [x, y + 20.0],
                    ];
                }
                _ => {
                    // A corner brought down to a hair from the bottom edge.
                    let heights = [0.0, 0.0002, 0.0006, 0.001, 0.0015, -0.0005, -0.001];
                    let d = heights[(f() * 7.0) as usize % 7];
                    let px = x + 5.0 + 20.0 * f();
                    outer = vec![
                        [x, y],
                        [x + 30.0, y],
                        [x + 30.0, y + 20.0],
                        [px + 2.0, y + 20.0],
                        [px, y + d],
                        [px - 2.0, y + 20.0],
                        [x, y + 20.0],
                    ];
                }
            }
            for region in crate::geom::boolean::union(&[Region::new(outer)]) {
                match medial_axis(&region) {
                    Ok(edges) => {
                        assert_room_as_drawn(&region, &edges);
                    }
                    Err(MedialError::TooSmall(_)) => {}
                    Err(e) => panic!("case {case}: {e:?}"),
                }
            }
        }
    }

    #[test]
    fn a_crossing_is_taken_for_the_grids_by_what_is_near_it() {
        // A triangle poking 3 mm out through a square's bottom edge. With a
        // corner 1 µm inside the edge, an end of a crossing segment lies
        // within the grid's reach of the other, and the rings are mended as
        // the even-odd rule reads them. With the corner 3 µm inside, none
        // does, and the outline is refused.
        let square = || ring(&[[0, 0], [10_000, 0], [10_000, 10_000], [0, 10_000]]);
        for (inside, mended) in [(1, true), (3, false)] {
            let hole = ring(&[[4000, -3000], [6000, -3000], [5000, inside]]);
            let rings = vec![square(), hole];
            let found = defects(&rings);
            assert!(found.iter().any(|d| matches!(d, Defect::Crossing(..))));
            assert_eq!(mend(&rings, &found).is_ok(), mended, "{inside} units inside");
        }
    }

    /// Six rings that pass every check, out of a drawing with 1 500 hairs:
    /// small triangles and slivers a few units apart. Where they lie on the
    /// grid the library's sums round badly: in a debug build it stops on a
    /// number that is not one, and in a release build it gives a middle line
    /// that claims more room than there is. Moved near the origin it is right.
    fn rounded_badly() -> Vec<Vec<Unit>> {
        vec![
            ring(&[
                [76167, 32524],
                [76167, 32531],
                [76170, 32539],
                [76182, 32547],
                [76225, 32563],
                [76234, 32549],
                [76168, 32507],
            ]),
            ring(&[
                [76167, 35153],
                [76203, 35088],
                [76231, 35015],
                [76220, 35040],
                [76216, 35034],
                [76215, 35036],
                [76218, 35041],
            ]),
            ring(&[[76194, 32035], [76248, 32088], [76245, 31978]]),
            ring(&[[76223, 31281], [76455, 31699], [76385, 31279]]),
            ring(&[[76239, 32580], [76240, 32573], [76225, 32568]]),
            ring(&[[76228, 32564], [76260, 32571], [76232, 32557]]),
        ]
    }

    /// In a debug build the library stops on the bad number before it
    /// answers; in a release build it answers, and the answer fails the check
    /// of its room.
    #[test]
    fn a_wrong_answer_from_the_library_is_not_used() {
        let rings = rounded_badly();
        assert_eq!(defects(&rings), []);
        let segments = segments_of(&rings);
        let (bands, near) = (Bands::new(&segments), Nearest::new(&segments));
        assert!(attempt(&segments, [0, 0], &bands, &near).is_err());
        // Asked again near the origin, the answer holds, and every point of
        // it is as far from the nearest segment as it says, to the unit.
        let edges = axis_of(&segments).unwrap();
        assert!(!edges.is_empty());
        for e in &edges {
            for (p, r) in [(e.a, e.ra), (e.b, e.rb)] {
                let p = [p[0] * UNITS_PER_MM, p[1] * UNITS_PER_MM];
                let room = segments
                    .iter()
                    .map(|s| point_segment_distance(p, real([s[0], s[1]]), real([s[2], s[3]])))
                    .fold(f64::INFINITY, f64::min);
                let off = (r * UNITS_PER_MM - room).abs();
                assert!(off <= ROOM_TOLERANCE, "{r} at {p:?}, room {room}");
            }
        }
    }

    #[test]
    fn a_point_that_claims_more_room_than_there_is_is_found() {
        // A square 1000 units across: its middle has 500 units of room.
        let segments = segments_of(&[ring(&[[0, 0], [1000, 0], [1000, 1000], [0, 1000]])]);
        let near = Nearest::new(&segments);
        let middle = [500.0, 500.0];
        assert_eq!(claims_too_much(&[(middle, 500.0), ([100.0, 500.0], 100.0)], &near), None);
        assert_eq!(claims_too_much(&[(middle, 500.0 + ROOM_TOLERANCE + 0.1)], &near), Some(middle));
        assert_eq!(claims_too_much(&[(middle, f64::NAN)], &near), Some(middle));
        let nowhere = [f64::INFINITY, 0.0];
        assert_eq!(claims_too_much(&[(nowhere, 1.0)], &near), Some(nowhere));
    }

    #[test]
    fn the_check_of_the_answer_finds_nothing_on_ordinary_shapes() {
        for region in [
            Region::new(rect(0.0, 0.0, 10.0, 10.0)),
            Region::new(l_shape()),
            Region::new(star(0.0, 0.0, 20.0, 8.0)),
            Region::new(circle(50.0, 50.0, 25.0, 720)),
            Region::with_holes(
                rect(0.0, 0.0, 30.0, 30.0),
                vec![rect_cw(10.0, 10.0, 20.0, 20.0)],
            ),
        ] {
            let segments = segments(&region).unwrap();
            let (bands, near) = (Bands::new(&segments), Nearest::new(&segments));
            assert!(attempt(&segments, [0, 0], &bands, &near).is_ok());
        }
    }

    #[test]
    fn the_inside_of_the_rings_is_read_by_bands_as_by_every_segment() {
        let rings = vec![
            ring(&[[0, 0], [1000, 0], [1000, 1000], [0, 1000]]),
            ring(&[[200, 200], [200, 800], [800, 800], [800, 200]]),
            ring(&[[1200, 0], [5000, 400], [1200, 900]]),
        ];
        let segments = segments_of(&rings);
        let bands = Bands::new(&segments);
        let every = |p: Point| {
            let mut inside = false;
            for s in &segments {
                let (a, b) = (real([s[0], s[1]]), real([s[2], s[3]]));
                let crosses = (a[1] > p[1]) != (b[1] > p[1]);
                if crosses && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                    inside = !inside;
                }
            }
            inside
        };
        for x in (-100..5200).step_by(37) {
            for y in (-100..1100).step_by(13) {
                let p = [x as f64 + 0.5, y as f64];
                assert_eq!(bands.contains(p), every(p), "{p:?}");
            }
        }
    }


    #[test]
    fn a_spike_crossing_itself_leaves_no_middle_line_outside() {
        // A star with a spike 1 µm wide and 4 mm long whose tip is set to one
        // side: it crosses itself, and the union leaves its hair outside.
        // Read by the drawn region, a middle line between the hair and the
        // star is kept, a millimetre wide, outside the star.
        let outer = vec![
            [24.954960192, 60.518602811],
            [14.803609217, 59.490738772],
            [22.412061358, 52.692364894],
            [20.252678180, 42.720228933],
            [29.069456959, 47.855483853],
            [35.368423725, 44.186706327],
            [31.137575949, 36.922423803],
            [35.369201446, 44.186253332],
            [37.886235738, 42.720228933],
            [35.726852561, 52.692364894],
            [43.335304702, 59.490738772],
            [42.308428610, 59.594714009],
            [43.085416818, 67.268511556],
            [42.307931150, 59.594764374],
            [41.114919627, 59.715561472],
            [42.027930225, 68.733833693],
            [41.113924707, 59.715662204],
            [33.183953727, 60.518602811],
            [29.069456959, 69.855483853],
        ];
        let region = Region::new(outer);
        assert_room_as_drawn(&region, &medial_axis(&region).unwrap());
    }

    #[test]
    fn a_cluster_in_a_frame_from_the_origin_is_carved() {
        // The six rings inside a frame drawn from the stock's corner: moving
        // the outline's corner to the origin moves nothing, and the places
        // tried after it differ, so one of them gives a right answer.
        let mut rings = vec![ring(&[[0, 0], [150_000, 0], [150_000, 80_000], [0, 80_000]])];
        rings.extend(rounded_badly());
        assert_eq!(defects(&rings), []);
        let segments = segments_of(&rings);
        let (bands, near) = (Bands::new(&segments), Nearest::new(&segments));
        assert!(attempt(&segments, [0, 0], &bands, &near).is_err());
        TRIED.with(|t| t.borrow_mut().clear());
        assert!(axis_of(&segments).is_ok());
        // No place was tried twice.
        let tried = TRIED.with(|t| t.borrow().clone());
        assert!(tried.len() >= 2, "{tried:?}");
        for (i, shift) in tried.iter().enumerate() {
            assert!(!tried[..i].contains(shift), "{tried:?}");
        }
    }

    /// Runs `work` with every radius of an answer taken for this much more
    /// than it is when it is checked.
    fn inflated<T>(by: f64, work: impl FnOnce() -> T) -> T {
        INFLATE.with(|f| f.set(by));
        let out = work();
        INFLATE.with(|f| f.set(1.0));
        out
    }

    #[test]
    fn the_room_of_every_answer_is_checked() {
        // An L 20 mm across, its answer made a hundredth too wide: each
        // attempt finds it wrong, at a point of its middle line, and the
        // outline is refused there, not at its first corner nor at the middle
        // of its box, which lies outside it.
        let region = Region::new(l_shape());
        let segments = segments(&region).unwrap();
        let (bands, near) = (Bands::new(&segments), Nearest::new(&segments));
        assert!(attempt(&segments, [0, 0], &bands, &near).is_ok());
        assert!(inflated(1.01, || attempt(&segments, [0, 0], &bands, &near)).is_err());
        match inflated(1.01, || axis_of(&segments)) {
            Err(MedialError::Unsure(at)) => assert!(region.contains(at), "{at:?}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_middle_of_every_straight_edge_is_checked_too() {
        // A rectangle's spine runs between its two long sides: a straight
        // edge of two points, whose middle is checked besides its ends.
        let region = Region::new(rect(0.0, 0.0, 30.0, 10.0));
        POINTS.with(|n| n.set((0, 0)));
        medial_axis(&region).unwrap();
        let (handed, looked) = POINTS.with(|n| n.get());
        assert!(looked > handed, "{looked} checked of {handed}");
    }

    #[test]
    fn a_straight_edge_over_an_intruding_point_is_found() {
        // Between the two long walls of a strip 2 mm wide runs a straight
        // edge of 1 mm room. A tooth comes up from the bottom wall to 0.2 mm
        // under the edge's middle: the ends have their room, the middle has
        // not.
        let segments = segments_of(&[ring(&[
            [0, 0],
            [4950, 0],
            [5000, 1800],
            [5050, 0],
            [10_000, 0],
            [10_000, 2000],
            [0, 2000],
        ])]);
        let near = Nearest::new(&segments);
        let ends = [([1000.0, 1000.0], 1000.0), ([9000.0, 1000.0], 1000.0)];
        let middle = ([5000.0, 1000.0], 1000.0);
        assert_eq!(wrong_point(&ends, None, &near, 1.0), None);
        assert_eq!(wrong_point(&ends, Some(middle), &near, 1.0), Some(middle.0));
    }

    #[test]
    fn a_curved_edge_over_an_intruding_point_is_found_between_its_ends() {
        // A notch comes down from the top to a corner 4 mm over the floor,
        // and the edge between that corner and the floor is a parabola. A
        // thin tooth comes up from the floor to 0.3 mm, under the parabola's
        // lowest point: the points over it claim too much room, its ends do
        // not.
        let segments = segments_of(&[ring(&[
            [-10_000, 0],
            [-50, 0],
            [0, 300],
            [50, 0],
            [10_000, 0],
            [10_000, 8000],
            [1000, 8000],
            [0, 4000],
            [-1000, 8000],
            [-10_000, 8000],
        ])]);
        let near = Nearest::new(&segments);
        let (focus, a, b) = ([0.0, 4000.0], [-2000.0, 2500.0], [2000.0, 2500.0]);
        let mut points = vec![(a, 2500.0), (b, 2500.0)];
        points.splice(1..1, parabola(focus, [-10_000.0, 0.0], [10_000.0, 0.0], a, b));
        assert!(points.len() > 3);
        assert_eq!(wrong_point(&[points[0], points[points.len() - 1]], None, &near, 1.0), None);
        POINTS.with(|n| n.set((0, 0)));
        let at = wrong_point(&points, None, &near, 1.0).expect("found");
        assert!(at != a && at != b && (at[0].abs() < 1500.0), "{at:?}");
        // Every point up to the wrong one was looked at.
        let (handed, looked) = POINTS.with(|n| n.get());
        let index = points.iter().position(|&(p, _)| p == at).unwrap();
        assert_eq!((handed, looked), (points.len(), index + 1));
    }

    #[test]
    fn an_outline_at_the_end_of_the_grid_is_not_moved_past_it() {
        // A square whose corner lies at the lowest number of the grid: every
        // place it could be moved to would take it past the other end, so it
        // is tried where it lies, once.
        let low = i32::MIN;
        let square = |x: i32, y: i32| {
            let (u, v) = (x + 10_000, y + 10_000);
            segments_of(&[ring(&[[x, y], [u, y], [u, v], [x, v]])])
        };
        let segments = square(low, 0);
        TRIED.with(|t| t.borrow_mut().clear());
        let refused = inflated(1.01, || axis_of(&segments));
        assert!(matches!(refused, Err(MedialError::Unsure(_))), "{refused:?}");
        assert_eq!(TRIED.with(|t| t.borrow().clone()), [[0, 0]]);
        // A strip as long as the grid from just left of the origin: moved to
        // the origin it fits, moved further right its far end would not.
        let (x0, x1) = (-10, i32::MAX - 10);
        let strip = segments_of(&[ring(&[[x0, 0], [x1, 0], [x1, 10_000], [x0, 10_000]])]);
        TRIED.with(|t| t.borrow_mut().clear());
        let refused = inflated(1.01, || axis_of(&strip));
        assert!(matches!(refused, Err(MedialError::Unsure(_))), "{refused:?}");
        assert_eq!(TRIED.with(|t| t.borrow().clone()), [[0, 0], [10, 0]]);
        // At the top end the places fit, and the square has the middle line
        // it has at the origin, moved.
        let high = i32::MAX - 10_000;
        let far = axis_of(&square(high, high)).unwrap();
        let home = axis_of(&square(0, 0)).unwrap();
        assert_eq!(far.len(), home.len());
        let shift = high as f64 / UNITS_PER_MM;
        let key = |e: &MedialEdge, by: f64| {
            let mut ends = [
                [e.a[0] - by, e.a[1] - by, e.ra],
                [e.b[0] - by, e.b[1] - by, e.rb],
            ];
            ends.sort_by(|p, q| p.partial_cmp(q).unwrap());
            ends
        };
        let mut far: Vec<_> = far.iter().map(|e| key(e, shift)).collect();
        let mut home: Vec<_> = home.iter().map(|e| key(e, 0.0)).collect();
        far.sort_by(|p, q| p.partial_cmp(q).unwrap());
        home.sort_by(|p, q| p.partial_cmp(q).unwrap());
        for (f, h) in far.iter().zip(&home) {
            for (u, v) in f.iter().flatten().zip(h.iter().flatten()) {
                assert!((u - v).abs() < 1e-6, "{f:?} {h:?}");
            }
        }
    }

    #[test]
    fn an_edge_that_is_not_a_number_is_placed_by_what_is() {
        // The library's vertices cannot be made to be no number by a test,
        // so the place is asked for directly.
        let nan = [f64::NAN, f64::NAN];
        let long = ([0.0, 0.0], [100_000.0, 0.0]);
        let point = ([60_000.0, 40.0], [60_000.0, 40.0]);
        assert_eq!(unsure_place(nan, [5.0, 6.0], (long, point)), [5.0, 6.0]);
        assert_eq!(unsure_place([7.0, 8.0], nan, (long, point)), [7.0, 8.0]);
        // Neither vertex: between the point and the foot of it on the long
        // segment, not near the segment's start.
        assert_eq!(unsure_place(nan, nan, (long, point)), [60_000.0, 20.0]);
        let other = ([50_000.0, 10.0], [50_000.0, 90.0]);
        assert_eq!(unsure_place(nan, nan, (other, long)), [50_000.0, 5.0]);
    }

    #[test]
    fn the_inside_bands_hold_a_few_entries_to_a_segment_however_tall() {
        // A zigzag of 2 000 teeth that each span the whole height.
        let mut points: Vec<Unit> = vec![[0, 0]];
        for i in 0..2000 {
            points.push([20 * i + 10, 100_000]);
            points.push([20 * i + 20, 0]);
        }
        points.push([40_010, -10]);
        points.push([0, -10]);
        let teeth = segments_of(&[points]);
        let bands = Bands::new(&teeth);
        assert!(bands.entries() <= 4 * teeth.len(), "{}", bands.entries());
        // And it still reads the inside as every segment does.
        for x in (5..40_000).step_by(997) {
            for y in (-5..100_000).step_by(9973) {
                let p = [x as f64 + 0.5, y as f64 + 0.5];
                let mut inside = false;
                for s in &teeth {
                    let (a, b) = (real([s[0], s[1]]), real([s[2], s[3]]));
                    let crosses = (a[1] > p[1]) != (b[1] > p[1]);
                    if crosses && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                        inside = !inside;
                    }
                }
                assert_eq!(bands.contains(p), inside, "{p:?}");
            }
        }
        // So does an ordinary outline.
        let round = segments(&Region::new(circle(0.0, 0.0, 50.0, 5000))).unwrap();
        assert!(Bands::new(&round).entries() <= 4 * round.len());
    }

    /// A comb of `count` teeth 5 µm wide with gaps 5 µm wide, 30 mm tall.
    fn comb(count: i32) -> Vec<[i32; 4]> {
        let mut points: Vec<Unit> = vec![[0, -1000]];
        for i in 0..count {
            points.push([10 * i, 30_000]);
            points.push([10 * i + 5, 30_000]);
            points.push([10 * i + 5, 0]);
            points.push([10 * i + 10, 0]);
        }
        points.push([10 * count, -1000]);
        segments_of(&[points])
    }

    #[test]
    fn the_inside_test_reads_a_few_segments_of_a_tall_comb() {
        // Every tooth crosses every height of the comb, and a point among
        // them is told inside or out by halving, not by every tooth.
        let teeth = comb(5000);
        let bands = Bands::new(&teeth);
        let bound = |n: usize| {
            let depth = (n as f64).log2().ceil() as usize + 1;
            depth * depth
        };
        READ.with(|n| n.set((0, 0)));
        let mut asked = 0;
        for x in (1..50_000).step_by(97) {
            for y in (-900..30_000).step_by(3001) {
                let p = [x as f64 + 0.5, y as f64 + 0.5];
                let inside = y < 0 || x % 10 < 5;
                assert_eq!(bands.contains(p), inside, "{p:?}");
                asked += 1;
            }
        }
        let (read, _) = READ.with(|n| n.get());
        assert!(read <= asked * bound(teeth.len()), "{read} for {asked}");
        assert!(read <= asked * 40, "{read} for {asked}");
    }

    #[test]
    fn the_room_test_reads_a_few_segments_of_a_tall_comb() {
        // Points up the middle of each gap, with all the room the gap has:
        // none claims too much, and each is answered from the teeth beside it.
        let teeth = comb(5000);
        let near = Nearest::new(&teeth);
        READ.with(|n| n.set((0, 0)));
        let mut asked = 0;
        for i in (0..5000).step_by(7) {
            for y in (1000..29_000).step_by(997) {
                let p = [10.0 * i as f64 + 7.5, y as f64];
                assert!(!near.closer_than(p, 2.5 - ROOM_TOLERANCE));
                assert!(near.closer_than(p, 2.5 + ROOM_TOLERANCE));
                asked += 2;
            }
        }
        let (_, read) = READ.with(|n| n.get());
        assert!(read <= asked * 150, "{read} for {asked}");
        // And points in the comb's back under the middle of each tooth, as
        // far from the two corners beside it as from nothing else: the floors
        // of the gaps are about as far, and they are passed over by their
        // boxes. The ends of the comb are further off than the deepest point.
        READ.with(|n| n.set((0, 0)));
        let mut asked = 0;
        for i in (50..4950).step_by(7) {
            for depth in [20.0, 150.0, 450.0] {
                let p = [10.0 * i as f64 + 2.5, -depth];
                let room = (2.5f64 * 2.5 + depth * depth).sqrt();
                assert!(!near.closer_than(p, room - ROOM_TOLERANCE));
                assert!(near.closer_than(p, room + ROOM_TOLERANCE));
                asked += 2;
            }
        }
        let (_, read) = READ.with(|n| n.get());
        assert!(read <= asked * 75, "{read} for {asked} in the back");
    }

    #[test]
    fn the_room_test_reads_a_few_segments_of_a_round_outline() {
        // Points between the middle of a circle and its edge, with all the
        // room they have: the boxes of the arcs reach in towards them, their
        // capsules do not.
        let round = segments(&Region::new(circle(0.0, 0.0, 50.0, 5000))).unwrap();
        let near = Nearest::new(&round);
        let inner = round
            .iter()
            .map(|s| point_segment_distance([0.0, 0.0], real([s[0], s[1]]), real([s[2], s[3]])))
            .fold(f64::MAX, f64::min);
        READ.with(|n| n.set((0, 0)));
        let mut asked = 0;
        for k in 0..100 {
            let a = k as f64 * 0.0628;
            for out in [0.0, 1000.0, 20_000.0, 45_000.0] {
                let p = [out * a.cos(), out * a.sin()];
                let room = inner - out - 2.0 * ROOM_TOLERANCE;
                assert!(!near.closer_than(p, room));
                asked += 1;
            }
        }
        // Hundreds of segments are about as far from the middle as its room:
        // each is passed over with a few of its neighbours, not one by one.
        let (_, read) = READ.with(|n| n.get());
        assert!(read <= asked * 1000, "{read} for {asked}");
    }

    #[test]
    fn an_outline_of_no_segments_has_no_middle_line() {
        assert_eq!(axis_of(&[]).unwrap(), []);
    }

    /// The skip list in the library takes its levels from a fixed seed. On
    /// an outline the library does not allow, its result follows those
    /// levels, so a random generator would show here as a changing diagram.
    #[test]
    fn the_library_gives_the_same_diagram_every_time() {
        let unmended = segments_of(&snapped(&rounded_crossing()).unwrap());
        let first = diagram_of(&unmended);
        for _ in 0..100 {
            assert_eq!(diagram_of(&unmended), first);
        }
    }
}
