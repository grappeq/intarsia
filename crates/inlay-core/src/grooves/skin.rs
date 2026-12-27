//! The part's skin about the bar's axis: how far each of its triangles lies under
//! the land, and the pieces of it that lie deep enough, rolled out flat.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use crate::finish::less;
use crate::holes::{cross, dot, norm};
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::toolpath::P3;

/// How far under the land the skin counts as a hollow.
pub(super) const UNDER: f64 = 0.05;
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

pub(super) struct Skin<'a> {
    triangles: &'a [Triangle],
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
        Ok(Skin { triangles: part, joined, under: part.iter().map(|t| under_the_land(t, &outline)).collect() })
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

    /// Whether the piece is all in one plane.
    pub fn is_flat(&self, piece: &Piece) -> bool {
        let [a, b, c] = self.triangles[piece.triangles[0].0];
        let normal = cross(less(b, a), less(c, a));
        piece.triangles.iter().flat_map(|(t, _)| self.triangles[*t]).all(|p| dot(less(p, a), normal).abs() <= 0.02 * norm(normal))
    }

    /// How far under the land the piece lies at a place of the sheet.
    pub fn depth_at(&self, piece: &Piece, [x, at]: [f64; 2]) -> Option<f64> {
        piece.triangles.iter().find_map(|(t, angles)| {
            let [a, b, c] = [0, 1, 2].map(|k| [self.triangles[*t][k][0] - x, angles[k] - at]);
            let parts = [[b, c], [c, a], [a, b]].map(|[p, q]| p[0] * q[1] - p[1] * q[0]);
            let all: f64 = parts.iter().sum();
            let inside = all != 0.0 && parts.iter().all(|part| part / all >= 0.0);
            inside.then(|| (0..3).map(|k| parts[k] / all * self.under[*t].map_or(0.0, |under| under[k])).sum())
        })
    }

    /// The outer rim: the sides that only one of the piece's triangles has, each cut
    /// off at [`UNDER`], in order round it.
    fn rim(&self, triangles: &[(usize, [f64; 3])]) -> Vec<RimPoint> {
        let key = |p: Rolled| [bits(p[0]), bits(p[1])];
        let mut sides: Vec<Option<[RimPoint; 2]>> = Vec::new();
        let mut single = HashMap::new();
        for (t, angles) in triangles {
            let ring = self.cut_off(*t, angles[0]);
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

    /// The part of a triangle that lies deep enough, rolled out near an angle.
    fn cut_off(&self, t: usize, near: f64) -> Vec<RimPoint> {
        let (corners, under) = (self.triangles[t], self.under[t].unwrap_or_default());
        let roll = |p: P3| [p[0], angle(p, near), p[1].hypot(p[2])];
        let mut ring = Vec::with_capacity(4);
        for k in 0..3 {
            let (a, b) = ((corners[k], under[k]), (corners[(k + 1) % 3], under[(k + 1) % 3]));
            let open = !self.climbs(self.joined[3 * t + k]);
            if a.1 > UNDER {
                ring.push((roll(a.0), open));
            }
            if (a.1 > UNDER) != (b.1 > UNDER) {
                // From the same end in both triangles of the side.
                let (p, q) = if a.0 <= b.0 { (a, b) } else { (b, a) };
                let s = (UNDER - p.1) / (q.1 - p.1);
                let at = [0, 1, 2].map(|i| p.0[i] + s * (q.0[i] - p.0[i]));
                ring.push((roll(at), open && b.1 > UNDER));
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

fn leans_to(way: P3, out: P3) -> bool {
    dot(way, out) > LEANS * norm(way) * norm(out)
}

fn middle_of(t: &Triangle) -> P3 {
    [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0)
}

fn looks_out(t: &Triangle) -> bool {
    let [_, y, z] = middle_of(t);
    leans_to(cross(less(t[1], t[0]), less(t[2], t[0])), [0.0, y, z])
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
