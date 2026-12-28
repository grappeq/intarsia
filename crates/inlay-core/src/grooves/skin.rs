//! The part's skin about the bar's axis: how far each of its triangles lies under
//! the land, and the pieces of it that lie deep enough, rolled out flat.

use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};

use crate::finish::less;
use crate::holes::{cross, dot, norm};
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::toolpath::P3;

/// How far under the land the skin counts as a hollow.
pub(super) const UNDER: f64 = 0.05;
/// How far a groove dips at least under a straight line from land to land, mm.
const DIPS: f64 = 0.01;
/// A face looks out, or climbs, when it does so by more than this (the sine): walls
/// that stand upright come out of a file leaning a little.
const LEANS: f64 = 0.01;
/// Where the land goes up or down by [`UNDER`] or more within a hair to either side is
/// a shoulder, and a corner there lies under the land of its triangle's own side. A
/// file has the corners of one shoulder up to 0.0002 mm apart along the bar.
const HAIR: f64 = 0.001;

/// A point of the skin rolled out: X, the angle round the bar, going on past a whole
/// turn, and the distance from the axis. Two of one point on the part are the same to
/// the bit.
pub(super) type Rolled = [f64; 3];

/// A point of a piece's rim, and whether the hollow is open past the side that leaves
/// it: the part goes on level there, or falls away, and nothing stops a mill.
pub(super) type RimPoint = (Rolled, bool);

/// A point of the part, and how far under the land it lies.
type Deep = [f64; 4];

pub(super) struct Skin<'a> {
    triangles: &'a [Triangle],
    outline: Outline,
    /// From [`joined`].
    joined: Vec<usize>,
    /// How far each corner lies under the land. None for a triangle that does not look
    /// out from the axis, or lies nowhere deeper than [`UNDER`].
    under: Vec<Option<[f64; 3]>>,
}

/// One connected piece of the skin deeper than [`UNDER`].
pub(super) struct Piece {
    /// Its triangles, with the angles of their corners rolled out.
    pub triangles: Vec<(usize, [f64; 3])>,
    /// Its outer rim. None when it closes on itself round the bar.
    pub rim: Option<Vec<RimPoint>>,
}

/// Where a part's surface has gaps, from and to along the bar: sides that one triangle
/// only has. None for a surface that is closed.
pub fn gaps(part: &[Triangle]) -> Option<(f64, f64)> {
    joined(part).err()
}

/// Of each side of each triangle, the side of another that it is joined to; or where
/// the gaps are. Side `k` of triangle `t` is `3 * t + k`, from its corner `k` to the
/// next. A triangle without area is passed over.
fn joined(part: &[Triangle]) -> Result<Vec<usize>, (f64, f64)> {
    let mut joined = vec![usize::MAX; part.len() * 3];
    let mut single = HashMap::new();
    for (t, corners) in part.iter().enumerate() {
        let sides = [0, 1, 2].map(|k| in_order(corners[k], corners[(k + 1) % 3]).map(|p| p.map(bits)));
        if sides.iter().any(|[p, q]| p == q) {
            continue;
        }
        for (k, side) in sides.into_iter().enumerate() {
            if let Some(other) = single.remove(&side) {
                joined[3 * t + k] = other;
                joined[other] = 3 * t + k;
            } else {
                single.insert(side, 3 * t + k);
            }
        }
    }
    let places = single.values().flat_map(|side| [side % 3, (side + 1) % 3].map(|k| part[side / 3][k][0]));
    let (from, to) = places.fold((f64::MAX, f64::MIN), |(low, high), x| (low.min(x), high.max(x)));
    if single.is_empty() { Ok(joined) } else { Err((from, to)) }
}

impl Skin<'_> {
    /// Refused where the surface has gaps.
    pub fn of(part: &[Triangle]) -> Result<Skin<'_>, String> {
        let joined = joined(part).map_err(|(from, to)| format!("The surface has gaps from {from:.1} to {to:.1} mm: nothing would hold the mill up there. Mend the part's file."))?;
        let outline = Outline::of(part);
        let under = part.iter().map(|t| under_the_land(t, &outline)).collect();
        Ok(Skin { triangles: part, outline, joined, under })
    }

    /// The pieces, in the order of their first triangles.
    pub fn pieces(&self) -> Vec<Piece> {
        let mut rolled = vec![None; self.triangles.len()];
        (0..self.triangles.len()).filter_map(|t| (self.under[t].is_some() && rolled[t].is_none()).then(|| self.piece(t, &mut rolled))).collect()
    }

    fn piece(&self, first: usize, rolled: &mut [Option<[f64; 3]>]) -> Piece {
        let mut triangles = Vec::new();
        let mut closes = false;
        let mut open = vec![(first, angle(self.triangles[first][0], 0.0))];
        while let Some((t, near)) = open.pop() {
            if let Some(angles) = rolled[t] {
                closes |= (angles[0] - near).abs() > PI;
                continue;
            }
            let angles = self.triangles[t].map(|p| angle(p, near));
            rolled[t] = Some(angles);
            triangles.push((t, angles));
            for k in 0..3 {
                if self.goes_on(3 * t + k) {
                    open.push((self.joined[3 * t + k] / 3, angles[k]));
                }
            }
        }
        let rim = (!closes).then(|| self.rim(&triangles));
        Piece { triangles, rim }
    }

    /// Whether the hollow goes on past a side: some of the side lies deep enough, and
    /// the land is as high past it. So a groove across a shoulder is two, each with
    /// its own width, depth and middle.
    fn goes_on(&self, side: usize) -> bool {
        let ends = |side: usize| self.under[side / 3].map(|under| [under[side % 3], under[(side + 1) % 3]]);
        let (Some([a, b]), Some([d, c])) = (ends(side), ends(self.joined[side])) else { return false };
        a.max(b) > UNDER && (a - c).abs() < UNDER && (b - d).abs() < UNDER
    }

    /// From and to where along the bar the piece lies.
    pub fn along(&self, piece: &Piece) -> (f64, f64) {
        let places = piece.triangles.iter().flat_map(|(t, _)| self.triangles[*t]).map(|p| p[0]);
        places.fold((f64::MAX, f64::MIN), |(low, high), x| (low.min(x), high.max(x)))
    }

    /// Whether the skin dips under a straight line from land to land, across the piece at
    /// a place of the sheet: a groove does, a flat does not. Across is round the bar, all
    /// at one X, or along it, all at one angle. The line begins where the skin comes up to
    /// [`UNDER`], or on top of the upright wall that stands there.
    pub fn dips(&self, piece: &Piece, [x, turned]: [f64; 2], round: bool) -> bool {
        let (sin, cos) = turned.sin_cos();
        // Off the plane across, beside the place in it, and out from the axis: the point, and
        // the land over it.
        let seen = |([px, y, z, under], _): (Deep, bool)| {
            let (beside, out) = (z * cos - y * sin, y * cos + z * sin);
            let land = out * (1.0 + under / y.hypot(z));
            if round { [px - x, beside, out, land] } else { [beside, px, out, land] }
        };
        let mut across: Vec<[f64; 4]> = Vec::new();
        for (t, _) in piece.triangles.iter().filter(|(_, angles)| (angles[0] - turned).abs() < PI / 2.0) {
            let ring: Vec<[f64; 4]> = self.cut_off(*t).into_iter().map(seen).collect();
            let sides = ring.iter().zip(ring.iter().cycle().skip(1));
            across.extend(sides.filter(|(p, q)| (p[0] > 0.0) != (q[0] > 0.0)).map(|(p, q)| between(*p, *q, p[0] / (p[0] - q[0]))));
        }
        across.sort_by(|p, q| p[1].total_cmp(&q[1]));
        let [Some(a), Some(b)] = [across.first(), across.last()] else { return false };
        let [from, to] = [a, b].map(|p| if p[3] - p[2] > UNDER + HAIR { p[3] } else { p[2] });
        across.iter().any(|p| from + (to - from) * (p[1] - a[1]) / (b[1] - a[1]) - p[2] > DIPS)
    }

    /// The walls that climb from the piece to the land, with all that is joined to them
    /// and looks no more out than they do. A face or a shoulder is none of them, nor is
    /// what goes on along the bar past the piece, or deeper than it, as a hole does.
    pub fn walls(&self, piece: &Piece) -> Vec<usize> {
        let (from, to) = self.along(piece);
        let floor = piece.triangles.iter().flat_map(|(t, _)| self.triangles[*t]).map(|p| p[1].hypot(p[2])).fold(f64::MAX, f64::min);
        let is_wall = |t: usize| {
            let corners = &self.triangles[t];
            let across = corners.iter().all(|p| (p[0] - corners[0][0]).abs() < HAIR);
            let [before, after] = [-HAIR, HAIR].map(|by| self.outline.at(corners[0][0] + by));
            !looks_out(corners) && !(across && (after - before).abs() >= UNDER)
                && corners.iter().all(|p| p[0] > from - HAIR && p[0] < to + HAIR && p[1].hypot(p[2]) > floor - HAIR)
        };
        let past = |t: usize| [0, 1, 2].map(|k| self.joined[3 * t + k]);
        let mut open: Vec<usize> = piece.triangles.iter().flat_map(|(t, _)| past(*t)).filter(|side| self.climbs(*side)).map(|side| side / 3).collect();
        let mut walls = HashSet::new();
        while let Some(t) = open.pop() {
            if is_wall(t) && walls.insert(t) {
                open.extend(past(t).map(|side| side / 3));
            }
        }
        walls.into_iter().collect()
    }

    /// How far under the land the piece lies at a place of the sheet.
    pub fn depth_at(&self, piece: &Piece, [x, at]: [f64; 2]) -> Option<f64> {
        piece.triangles.iter().find_map(|(t, angles)| {
            let [a, b, c] = [0, 1, 2].map(|k| [self.triangles[*t][k][0] - x, angles[k] - at]);
            let parts = [[b, c], [c, a], [a, b]].map(|[p, q]| p[0] * q[1] - p[1] * q[0]);
            let all: f64 = parts.iter().sum();
            let inside = all != 0.0 && parts.iter().all(|part| part / all >= 0.0);
            let under = self.under[*t].filter(|_| inside)?;
            Some((0..3).map(|k| parts[k] / all * under[k]).sum())
        })
    }

    /// The outer rim: the sides that only one of the piece's triangles has, each cut
    /// off at [`UNDER`], in order round it.
    fn rim(&self, triangles: &[(usize, [f64; 3])]) -> Vec<RimPoint> {
        let key = |p: Rolled| [bits(p[0]), bits(p[1])];
        let mut sides: Vec<Option<[RimPoint; 2]>> = Vec::new();
        let mut single = HashMap::new();
        for (t, angles) in triangles {
            let ring: Vec<RimPoint> = self.cut_off(*t).into_iter().map(|([x, y, z, _], open)| ([x, angle([x, y, z], angles[0]), y.hypot(z)], open)).collect();
            for (i, from) in ring.iter().enumerate() {
                let to = ring[(i + 1) % ring.len()];
                if let Some(other) = single.remove(&[key(to.0), key(from.0)]) {
                    sides[other] = None;
                } else if key(from.0) != key(to.0) {
                    single.insert([key(from.0), key(to.0)], sides.len());
                    sides.push(Some([*from, to]));
                }
            }
        }
        let mut leaving: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, side) in sides.iter().enumerate() {
            if let Some([from, _]) = side {
                leaving.entry(key(from.0)).or_default().push(i);
            }
        }
        let mut widest = (0.0, Vec::new());
        for i in 0..sides.len() {
            let mut ring = Vec::new();
            let mut next = Some(i);
            while let Some([from, to]) = next.and_then(|i| sides[i].take()) {
                ring.push(from);
                next = leaving.get_mut(&key(to.0)).and_then(|all| {
                    all.retain(|i| sides[*i].is_some());
                    all.pop()
                });
            }
            let area = crate::geom::ring_area(&ring.iter().map(|(p, _)| [p[0], p[1]]).collect::<Vec<_>>()).abs();
            if area > widest.0 {
                widest = (area, ring);
            }
        }
        widest.1
    }

    /// The part of a triangle that lies deep enough, and past which of its sides it is open.
    fn cut_off(&self, t: usize) -> Vec<(Deep, bool)> {
        let under = self.under[t].unwrap_or_default();
        let corners = [0, 1, 2].map(|k| (self.triangles[t][k], under[k])).map(|([x, y, z], under)| [x, y, z, under]);
        let mut ring = Vec::with_capacity(4);
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            let open = !self.climbs(self.joined[3 * t + k]);
            if a[3] > UNDER {
                ring.push((a, open));
            }
            if (a[3] > UNDER) != (b[3] > UNDER) {
                // From the same end in both triangles of the side.
                let (p, q) = if a <= b { (a, b) } else { (b, a) };
                ring.push((between(p, q, (UNDER - p[3]) / (q[3] - p[3])), open && b[3] > UNDER));
            }
        }
        ring
    }

    /// Whether a wall stands past a side, going out from the axis as it leaves the side.
    fn climbs(&self, side: usize) -> bool {
        let t = &self.triangles[side / 3];
        let [a, b, c] = [0, 1, 2].map(|k| t[(side + k) % 3]);
        let (along, off) = (less(b, a), less(c, a));
        let s = dot(off, along) / dot(along, along);
        let away = [0, 1, 2].map(|i| off[i] - s * along[i]);
        !looks_out(t) && leans_to(away, [0.0, a[1] + b[1], a[2] + b[2]])
    }
}

/// The point at a share of the way from one to another.
fn between(p: Deep, q: Deep, share: f64) -> Deep {
    [0, 1, 2, 3].map(|i| p[i] + share * (q[i] - p[i]))
}

fn leans_to(way: P3, out: P3) -> bool {
    dot(way, out) > LEANS * norm(way) * norm(out)
}

fn middle_of(t: &Triangle) -> P3 {
    [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0)
}

fn normal(t: &Triangle) -> P3 {
    cross(less(t[1], t[0]), less(t[2], t[0]))
}

fn looks_out(t: &Triangle) -> bool {
    let [_, y, z] = middle_of(t);
    leans_to(normal(t), [0.0, y, z])
}

fn under_the_land(t: &Triangle, outline: &Outline) -> Option<[f64; 3]> {
    if !looks_out(t) {
        return None;
    }
    let under = t.map(|p| {
        let [before, after] = [-HAIR, HAIR].map(|by| outline.at(p[0] + by));
        let land = if (after - before).abs() < UNDER {
            outline.at(p[0])
        } else if middle_of(t)[0] > p[0] {
            after
        } else {
            before
        };
        land - p[1].hypot(p[2])
    });
    under.iter().any(|depth| *depth > UNDER).then_some(under)
}

/// The angle of a point round the bar, by whole turns the nearest to `near`.
fn angle(p: P3, near: f64) -> f64 {
    let angle = (p[2] + 0.0).atan2(p[1] + 0.0);
    angle + TAU * ((near - angle) / TAU).round()
}

/// A number to the bit, 0 and -0 as one.
fn bits(v: f64) -> u64 {
    (v + 0.0).to_bits()
}

fn in_order(p: P3, q: P3) -> [P3; 2] {
    if p <= q { [p, q] } else { [q, p] }
}
