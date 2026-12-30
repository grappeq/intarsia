//! Which way a picked face looks, and at which angles of the bar it is up.

use std::collections::HashMap;

use super::picked::{area, winding};
use super::Turned;
use crate::geom::length;
use crate::holes::{norm, Solid};
use crate::model::Triangle;
use crate::toolpath::P3;

/// How far off a triangle's middle the solid is asked, mm, and of how many of a face's
/// largest.
const OFF: f64 = 1e-3;
const ASKED: usize = 15;
/// A triangle smaller than this is none, mm².
const NONE: f64 = 1e-12;
/// The least a normal leans out from the bar to look anywhere about it, by its share: 1° from
/// along the bar.
const LEANS: f64 = 0.0174;
/// How finely the numbers of a part are said, as a share of them, and how far off a narrow
/// triangle's normal may be by it and still count, degrees.
const SAID: f64 = 2.4e-7;
const SURE: f64 = 0.1;
/// Normals no further apart than this are one, and a face whose are within as much is flat,
/// degrees.
const ONE: f64 = 0.01;
const FLAT: f64 = 0.05;

/// From which angle, 0 up to 360, and how far on a face is up, degrees. `turns` is 0 of a flat
/// face and 360 of one all round. `from + turns` may be past 360.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub from: f64,
    pub turns: f64,
}

impl Span {
    pub fn to(self) -> f64 {
        self.from + self.turns
    }

    /// `angle` by so many whole turns that it is within the span, or as near its middle as it
    /// comes.
    pub(super) fn nearest(self, angle: f64) -> f64 {
        let middle = self.from + self.turns / 2.0;
        middle + turned_by(angle - middle)
    }
}

/// An angle by whole turns to within half a turn of 0.
pub(super) fn turned_by(degrees: f64) -> f64 {
    let turn = degrees.rem_euclid(360.0);
    if turn > 180.0 { turn - 360.0 } else { turn }
}

/// A triangle of a face.
#[derive(Debug, Clone, Copy)]
pub(super) struct Piece {
    pub(super) triangle: Triangle,
    /// Its way out of the part, 1 long.
    pub(super) out: P3,
    pub(super) area: f64,
    /// The angle it is up at, from 0 to 360. None where it looks along the bar.
    pub(super) angle: Option<f64>,
    /// Whether it is wide enough for its angle to be sure.
    sure: bool,
}

/// How a face bends about the bar over some of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Bend {
    /// Between which angles, within the face's span.
    pub(super) from: f64,
    pub(super) to: f64,
    /// Its radius there, mm, no less than it is.
    pub(super) radius: f64,
    /// Whether it is a hollow.
    pub(super) hollow: bool,
}

/// A picked face, its places counted as the module says.
#[derive(Debug, Clone)]
pub struct Face {
    pub(super) pieces: Vec<Piece>,
    pub(super) bends: Vec<Bend>,
    /// Where it is up; None of one that looks along the bar, which no mill comes down on.
    pub span: Option<Span>,
    /// From where to where along the bar it goes.
    pub along: [f64; 2],
}

impl Face {
    /// Of the `triangles` of a face of the part `whole`.
    ///
    /// **Which way is out** is asked of the solid, just off the face on both sides of it, and
    /// taken as the triangles are wound only where the solid does not say: a file may hold a
    /// face wound inside out. The triangles of one face are wound alike, so the largest of
    /// them say it for all.
    pub(crate) fn of(triangles: &[Triangle], whole: &Solid) -> Face {
        let mut pieces: Vec<Piece> = triangles.iter().filter_map(piece).collect();
        let mut largest: Vec<&Piece> = pieces.iter().collect();
        largest.sort_by(|a, b| b.area.total_cmp(&a.area));
        let inside_out: f64 = largest.iter().take(ASKED).map(|piece| {
            let [a, b, c] = piece.triangle;
            let at = |by: f64| [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0 + piece.out[k] * by);
            match (whole.holds(at(OFF)), whole.holds(at(-OFF))) {
                (true, false) => piece.area,
                (false, true) => -piece.area,
                _ => 0.0,
            }
        }).sum();
        if inside_out > 0.0 {
            for piece in &mut pieces {
                piece.out = piece.out.map(|v| -v);
                piece.angle = angle_of(piece.out);
            }
        }
        let along = triangles.iter().flatten().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], p| [low.min(p[0]), high.max(p[0])]);
        let span = span_of(&pieces);
        let bends = span.filter(|span| span.turns > 0.0).map_or_else(Vec::new, |span| bends_of(&pieces, span));
        Face { pieces, bends, span, along }
    }

    /// Its triangles, but for those of no size.
    pub fn triangles(&self) -> impl Iterator<Item = Triangle> + '_ {
        self.pieces.iter().map(|piece| piece.triangle)
    }
}

fn piece(triangle: &Triangle) -> Option<Piece> {
    let area = area(triangle);
    if area < NONE {
        return None;
    }
    let out = winding(triangle).map(|v| v / (2.0 * area));
    let long = (0..3).map(|k| norm([0, 1, 2].map(|i| triangle[(k + 1) % 3][i] - triangle[k][i]))).fold(0.0, f64::max);
    let furthest = triangle.iter().flatten().fold(1.0, |most: f64, v| most.max(v.abs()));
    // How far the corner opposite its longest edge may be off, over how far that is.
    let off = (furthest * SAID / (2.0 * area / long) / length(out[1], out[2]).max(LEANS)).to_degrees();
    Some(Piece { triangle: *triangle, out, area, angle: angle_of(out), sure: off <= SURE })
}

/// The angle a normal is up at; None where it looks along the bar.
fn angle_of(out: P3) -> Option<f64> {
    (length(out[1], out[2]) >= LEANS).then(|| within_a_turn(out[1].atan2(out[2]).to_degrees()))
}

/// An angle from 0 up to 360.
pub(super) fn within_a_turn(degrees: f64) -> f64 {
    let turn = degrees.rem_euclid(360.0);
    // A hair under 0 comes to 360 itself.
    if turn >= 360.0 { 0.0 } else { turn }
}

/// Where a face of these pieces is up.
///
/// A curved face is flat triangles, each up at the middle of what of the curve it stands for:
/// so the face goes on past the first and the last by half of the step to the next.
fn span_of(pieces: &[Piece]) -> Option<Span> {
    let sure = pieces.iter().any(|piece| piece.sure && piece.angle.is_some());
    let mut up: Vec<(f64, f64)> = pieces.iter().filter(|piece| piece.sure || !sure).filter_map(|piece| Some((piece.angle?, piece.area))).collect();
    up.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    // Those of one direction, first and last, across 0 too.
    let mut steps: Vec<[f64; 2]> = Vec::new();
    for (angle, _) in &up {
        match steps.last_mut() {
            Some(step) if angle - step[1] <= ONE => step[1] = *angle,
            _ => steps.push([*angle; 2]),
        }
    }
    if steps.len() > 1 && steps[0][0] + 360.0 - steps[steps.len() - 1][1] <= ONE {
        let [from, _] = steps.pop()?;
        steps[0][0] = from - 360.0;
    }
    let count = steps.len();
    if count == 0 {
        return None;
    }
    let gap = |i: usize| if i + 1 < count { steps[i + 1][0] - steps[i][1] } else { steps[0][0] + 360.0 - steps[i][1] };
    // The face is up over all but the widest gap, the first of them where several are as wide.
    let last = (1..count).fold(0, |widest, i| if gap(i) > gap(widest) + 1e-6 { i } else { widest });
    let first = (last + 1) % count;
    let from = steps[first][0];
    let bare = if count == 1 { steps[0][1] - from } else { 360.0 - gap(last) };
    if bare <= FLAT {
        // The middle of them, each by its area.
        let whole: f64 = up.iter().map(|(_, area)| area).sum();
        let off: f64 = up.iter().map(|(angle, area)| turned_by(angle - from) * area).sum::<f64>() / whole;
        return Some(Span { from: within_a_turn(from + off), turns: 0.0 });
    }
    let ends = if count == 1 { [0.0; 2] } else { [gap(first) / 2.0, gap((last + count - 1) % count) / 2.0] };
    // All round where the two ends come as good as together.
    if count > 2 && gap(last) <= 1.5 * (ends[0] + ends[1]) {
        return Some(Span { from: within_a_turn(from - ends[0]), turns: 360.0 });
    }
    Some(Span { from: within_a_turn(from - ends[0]), turns: (bare + ends[0] + ends[1]).min(360.0) })
}

/// How a face bends, from each of its triangles to those beside it: of a triangle the most
/// bent way counts, for along the bar a face may run straight.
fn bends_of(pieces: &[Piece], span: Span) -> Vec<Bend> {
    let key = |p: P3| p.map(|v| (v + 0.0).to_bits());
    let mut edges: HashMap<[[u64; 3]; 2], usize> = HashMap::new();
    let mut most: Vec<Option<Bend>> = vec![None; pieces.len()];
    for (i, piece) in pieces.iter().enumerate() {
        for k in 0..3 {
            let mut edge = [key(piece.triangle[k]), key(piece.triangle[(k + 1) % 3])];
            edge.sort_unstable();
            let Some(j) = edges.insert(edge, i) else { continue };
            let other = &pieces[j];
            let (Some(a), Some(b)) = (piece.angle, other.angle) else { continue };
            let step = turned_by(b - a).abs();
            if step <= ONE || !(piece.sure && other.sure) {
                continue;
            }
            let wide = (across(piece, a) + across(other, b)) / 2.0;
            let middle = |piece: &Piece| [0, 1, 2].map(|k| (piece.triangle[0][k] + piece.triangle[1][k] + piece.triangle[2][k]) / 3.0);
            let (here, there) = (middle(piece), middle(other));
            let over: f64 = (0..3).map(|k| (there[k] - here[k]) * piece.out[k]).sum();
            let a = span.nearest(a);
            let b = a + turned_by(b - a);
            let bend = Bend { from: a.min(b), to: a.max(b), radius: wide / step.to_radians(), hollow: over > 0.0 };
            for of in [i, j] {
                if most[of].is_none_or(|was| bend.radius < was.radius) {
                    most[of] = Some(bend);
                }
            }
        }
    }
    let mut bends: Vec<Bend> = most.into_iter().flatten().collect();
    bends.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.to.total_cmp(&b.to)).then(a.radius.total_cmp(&b.radius)).then(a.hollow.cmp(&b.hollow)));
    bends.dedup();
    bends
}

/// How wide a triangle is across the bar as it is up.
fn across(piece: &Piece, angle: f64) -> f64 {
    let turned = Turned::to(angle);
    let [low, high] = piece.triangle.iter().map(|p| turned.of(*p)[1]).fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], y| [low.min(y), high.max(y)]);
    high - low
}
