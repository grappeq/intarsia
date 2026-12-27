//! The grooves of a part on the 4th axis (`docs/design/grooves-plan.md`): the bar's
//! skin is rolled out flat, X and the angle round the bar, and a groove is a pocket in
//! that sheet. Nothing is asked of its lead or its hand.
//!
//! X counts along the bar, Y and Z from its axis, all in millimetres.

mod middle;
mod skin;

#[cfg(test)]
mod tests;

use std::f64::consts::TAU;

use crate::geom::{distance, point_segment_distance, Point};
use crate::holes::{cross, dot};
use crate::model::Triangle;
use crate::toolpath::P3;
use middle::{middle, Middle, Shape};
pub use skin::gaps;
use skin::{Piece, Skin, UNDER};

/// A part whose middle lies further than this off the axis is not on it, mm.
const OFF_AXIS: f64 = 0.1;
/// Grooves whose widths and depths differ by no more than this are alike, mm.
const ALIKE: f64 = 0.05;

#[derive(Debug, Clone, PartialEq)]
pub struct Groove {
    /// X and the angle round the bar from Y towards Z, in radians and going on past a
    /// whole turn. X rises.
    pub middle: Vec<[f64; 2]>,
    /// From end to end along it, mm.
    pub length: f64,
    /// Square to it, 0.05 mm under the land; of one with upright walls its floor's.
    pub width: f64,
    /// Under the land, where most of the middle lies.
    pub depth: f64,
    /// Whether a mill can run out past its low end and its high end.
    pub open: [bool; 2],
}

/// A long hollow that is no groove, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct CannotCut {
    pub from: f64,
    pub to: f64,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    pub grooves: Vec<Groove>,
    /// Of each triangle of the part, its groove counted from 1, or 0 for none.
    pub of: Vec<u16>,
    pub cannot: Vec<CannotCut>,
}

/// The grooves of a part, from all of its triangles, wound all to look out of it or all
/// into it. Refused for a part that is not on the axis and for a surface with gaps.
pub fn grooves_of(part: &[Triangle]) -> Result<Found, String> {
    let off = off_axis(part);
    if off > OFF_AXIS {
        return Err(format!("Place the part on the axis: how far it reaches all round is not the same to both sides, and its middle lies {off:.1} mm off."));
    }
    let mut part = part.to_vec();
    if part.iter().map(|[a, b, c]| dot(*a, cross(*b, *c))).sum::<f64>() < 0.0 {
        part.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let skin = Skin::of(&part)?;
    let mut found = Found { of: vec![0; part.len()], ..Found::default() };
    // What is not bent inwards is a flat.
    for piece in skin.pieces().into_iter().filter(|piece| skin.is_bent_in(piece)) {
        match groove(&skin, &piece) {
            Hollow::Groove(groove) => {
                found.grooves.push(groove);
                let floor = piece.triangles.iter().map(|(t, _)| *t);
                floor.chain(skin.walls(&piece)).for_each(|t| found.of[t] = found.grooves.len() as u16);
            }
            Hollow::Tangled => {
                let (from, to) = skin.along(&piece);
                let why = format!("The hollow from {from:.1} to {to:.1} mm is not cut: it is not one groove along the bar, but crosses another, turns back or goes round.");
                found.cannot.push(CannotCut { from, to, why });
            }
            Hollow::Other => {}
        }
    }
    Ok(found)
}

enum Hollow {
    Groove(Groove),
    Tangled,
    Other,
}

fn groove(skin: &Skin, piece: &Piece) -> Hollow {
    let Some(rim) = &piece.rim else { return Hollow::Tangled };
    // Rolled out as far from the axis as most of its rim lies: its width is true there.
    let Some(radius) = halfway(rim.iter().map(|(p, _)| p[2])) else { return Hollow::Other };
    let Middle { mut line, width, full, mut open } = match middle(rim, radius) {
        Shape::Strip(middle) => middle,
        Shape::Short => return Hollow::Other,
        Shape::Tangled => return Hollow::Tangled,
    };
    for (end, open) in full.into_iter().zip(&mut open).filter(|(_, open)| !**open) {
        let Some(rim) = falls_away(skin, piece, end, radius) else { continue };
        // The middle of a slanted groove turns aside where the land narrows it.
        let [back, full] = end;
        line.retain(|p| (p[0] - full[0]) * (back[0] - full[0]) > 0.0);
        line.extend([full, rim]);
        line.sort_by(|p, q| p[0].total_cmp(&q[0]));
        *open = true;
    }
    let middle: Vec<[f64; 2]> = line.iter().map(|[x, y]| [*x, y / radius]).collect();
    let depths = (0..=32).filter_map(|i| Some(skin.floor_at(piece, at(&middle, f64::from(i) / 32.0))?.1));
    let Some(depth) = halfway(depths) else { return Hollow::Other };
    let ends = open.iter().filter(|open| !**open).count() as f64 * width / 2.0;
    let length = line.windows(2).map(|w| distance(w[0], w[1])).sum::<f64>() + ends;
    Hollow::Groove(Groove { middle, length, width, depth, open })
}

/// Where a groove, straight on from its last full width, comes up to the land because
/// the land falls to its floor, as at a chamfer: a mill runs out there. None where a
/// wall stands, or where it is more the floor that climbs.
fn falls_away(skin: &Skin, piece: &Piece, [back, full]: [Point; 2], radius: f64) -> Option<Point> {
    const STEP: f64 = 0.01;
    let far = distance(back, full);
    let floor = |step: u32| {
        let at = [0, 1].map(|k| full[k] + (full[k] - back[k]) / far * STEP * f64::from(step));
        skin.floor_at(piece, [at[0], at[1] / radius]).map(|(high, depth)| (at, high, depth))
    };
    let (_, low, depth) = floor(0)?;
    let (rim, high, _) = (1..).map(floor).find(|floor| floor.is_none_or(|(_, _, depth)| depth <= UNDER))??;
    (high - low < (depth - UNDER) / 2.0).then_some(rim)
}

/// The value that half of them are less than.
fn halfway(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied()
}

/// The point of a middle at a share of its way along the bar.
fn at(middle: &[[f64; 2]], share: f64) -> [f64; 2] {
    let x = middle[0][0] + share * (middle[middle.len() - 1][0] - middle[0][0]);
    let i = middle.partition_point(|p| p[0] < x).clamp(1, middle.len() - 1);
    let [a, b] = [middle[i - 1], middle[i]];
    [x, a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])]
}

/// How far off the axis a part lies: the middle of the smallest circle round all of it,
/// seen along the axis. A flat or a groove leaves that where it is. The middle is come
/// to in steps towards the furthest point, each shorter than the last.
fn off_axis(part: &[Triangle]) -> f64 {
    const DIRECTIONS: u32 = 72;
    let furthest = (0..DIRECTIONS).filter_map(|i| {
        let (sin, cos) = (f64::from(i) * TAU / f64::from(DIRECTIONS)).sin_cos();
        let reach = |p: &P3| p[1] * cos + p[2] * sin;
        part.iter().flatten().max_by(|p, q| reach(p).total_cmp(&reach(q))).map(|p| [p[1], p[2]])
    });
    let furthest: Vec<Point> = furthest.collect();
    let middle = (2..5000).fold([0.0; 2], |middle: Point, step| {
        let far = furthest.iter().max_by(|p, q| distance(**p, middle).total_cmp(&distance(**q, middle)));
        far.map_or(middle, |far| [0, 1].map(|k| middle[k] + (far[k] - middle[k]) / f64::from(step)))
    });
    middle[0].hypot(middle[1])
}

impl Groove {
    /// Whether a point of the part, at whatever depth, lies in the groove.
    pub fn holds(&self, point: P3) -> bool {
        let radius = point[1].hypot(point[2]);
        let angle = point[2].atan2(point[1]);
        self.middle.windows(2).any(|w| {
            let near = at(w, ((point[0] - w[0][0]) / (w[1][0] - w[0][0])).clamp(0.0, 1.0))[1];
            let turned = angle + TAU * ((near - angle) / TAU).round();
            let [a, b] = [w[0], w[1]].map(|[x, angle]| [x, angle * radius]);
            point_segment_distance([point[0], turned * radius], a, b) <= self.width / 2.0
        })
    }

    /// Whether one mill cuts both the same way. Where a run-out ends is less sure than
    /// how wide the groove is, so the lengths may differ by half a width.
    pub fn is_like(&self, other: &Groove) -> bool {
        let near = |a: f64, b: f64, by: f64| (a - b).abs() <= by;
        near(self.width, other.width, ALIKE) && near(self.depth, other.depth, ALIKE) && near(self.length, other.length, self.width.min(other.width) / 2.0)
    }
}
