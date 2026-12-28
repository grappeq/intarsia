//! The foot of a wall beside a picked face, where a round mill leaves tips between two lines:
//! lines `d` apart leave `r - sqrt(r² - d²/4)` of it, all but nothing of a narrow stepover and
//! the whole radius at one as wide as the mill.
//!
//! - **Asked for** along the rim of the face ([`feet`]), so closely that no tip between two
//!   places is higher than counts as reached, where something stands beside the rim no further
//!   off than a mill goes: elsewhere a line goes on past the rim, and leaves nothing there.
//! - **Cut by lines of their own** ([`mend`]), each as far on from the last as it still leaves no
//!   more than counts as reached, and no longer than the foot it is for asks.

use super::lines::{alone, is_over};
use super::look::{Face, Piece, Span};
use super::reached::{Search, OFF, STAYS};
use super::tip::{Stand, Tip};
use super::{Line, Turned};
use crate::surface::rim;
use crate::toolpath::P3;

/// How much more than at a place of a rim may stay between it and the next, and how much more a
/// file leaves by what its numbers are rounded by, mm; and so the most a line may leave at one.
const BETWEEN: f64 = 0.007;
const ROUNDED: f64 = 0.005;
const LEFT: f64 = STAYS - BETWEEN - ROUNDED;
/// The most a file may leave at a place of a rim, so that there is no more than counts as
/// reached beside it either, mm: a little under that, for what is said is over it by as much.
pub(super) const MAY_STAY: f64 = LEFT + 0.003;
/// The least from one place to the next, mm.
const APART: f64 = 0.01;
/// How far off a place a mill is stood, as shares of [`LEFT`]: off a wall that a line comes to
/// beside the place it has to be a little.
const SHARES: [f64; 5] = [0.2, 0.4, 0.6, 0.8, 0.999];
/// The most lines a face is given for its feet.
const MENDS: usize = 400;

/// The mills a rim is asked for: the narrowest radius, by which the places are apart, the widest,
/// and where along the bar their middles may be.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mills {
    pub(super) narrowest: f64,
    pub(super) widest: f64,
    pub(super) along: [f64; 2],
}

/// Places along the rim of a face at the foot of what stands beside it, or past where the mill's
/// middle may be, each with the triangle it is on.
pub(super) fn feet<'a>(tip: &Tip, face: &'a Face, mills: Mills) -> Vec<(&'a Piece, P3)> {
    let triangles: Vec<_> = face.triangles().collect();
    let apart = apart(mills.narrowest);
    let mut out = Vec::new();
    for side in rim(&triangles) {
        let piece = &face.pieces[side / 3];
        let Some(angle) = piece.angle else { continue };
        let turned = Turned::to(angle);
        let [a, b] = [side % 3, (side + 1) % 3].map(|k| piece.triangle[k]);
        // Whether anything stands beside a stretch of it, or it is past where the mill goes.
        let asked = |a: P3, b: P3| {
            let (p, q) = (turned.of(a), turned.of(b));
            let (across, wide) = ((p[1] + q[1]) / 2.0, (p[1] - q[1]).abs() / 2.0);
            let top = p[2].min(q[2]) + STAYS;
            let past = p[0].min(q[0]) < mills.along[0] || p[0].max(q[0]) > mills.along[1];
            past || tip.height_up_to(angle, Stand::over([p[0], q[0]], across, 2.0 * mills.widest + OFF + wide), top).is_some_and(|height| height > top)
        };
        if !asked(a, b) {
            continue;
        }
        let long = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
        let count = (long / apart).ceil().max(1.0) as usize;
        let at = |i: usize| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / count as f64);
        out.extend((0..=count).map(at).filter(|p| asked(*p, *p)).map(|p| (piece, p)));
    }
    out
}

/// How far apart places on a rim are, so that a mill of `radius` that leaves [`LEFT`] at one
/// leaves no more than [`BETWEEN`] over that on the way to the next.
fn apart(radius: f64) -> f64 {
    let beside = |left: f64| (left * (2.0 * radius + left)).sqrt();
    (2.0 * (beside(LEFT + BETWEEN) - beside(LEFT))).max(APART)
}

/// Gives a face lines for the feet beside it that its others leave too much of.
pub(super) fn mend(search: &Search, face: &Face, lines: &mut Vec<Line>) {
    let Some(span) = face.span else { return };
    let feet = feet(search.tip, face, Mills { narrowest: search.radius, widest: search.radius, along: search.along });
    let alone = alone(face);
    let mut last: Option<Line> = None;
    let mut left: Vec<(&Piece, P3)> = feet.into_iter().filter(|(piece, p)| {
        if last.is_some_and(|line| comes_to(search, &line, *p)) {
            return false;
        }
        let up = |line: &Line| piece.angle.map_or(0.0, |up| super::look::turned_by(line.angle - up).abs());
        let mut nearest: Vec<&Line> = lines.iter().collect();
        nearest.sort_by(|a, b| up(a).total_cmp(&up(b)));
        last = nearest.into_iter().find(|line| comes_to(search, line, *p)).copied();
        last.is_none()
    }).collect();
    // How far to its side a line still comes to a foot.
    let reach = (LEFT * (2.0 * search.radius + LEFT)).sqrt();
    let mut more = 0;
    while let Some(first) = left.first().copied().filter(|_| more < MENDS) {
        let Some(own) = through(search, &alone, span, first) else {
            // The mill does not come to it.
            left.remove(0);
            continue;
        };
        let off = |p: P3| (0..3).map(|k| (p[k] - first.1[k]).powi(2)).sum::<f64>().sqrt();
        let mut on: Vec<(f64, (&Piece, P3))> = left.iter().map(|foot| (off(foot.1), *foot)).filter(|(off, _)| *off <= 1.05 * reach).collect();
        on.sort_by(|a, b| b.0.total_cmp(&a.0));
        let furthest = on.into_iter().find_map(|(_, foot)| through(search, &alone, span, foot).filter(|line| comes_to(search, line, first.1)));
        let mut line = furthest.unwrap_or(own);
        let mut along = [first.1[0]; 2];
        left.retain(|(_, p)| {
            let come = *p == first.1 || comes_to(search, &line, *p);
            if come {
                along = [along[0].min(p[0]), along[1].max(p[0])];
            }
            !come
        });
        // So long that the mill has room to go in.
        line.along = [(along[0] - search.radius).max(face.along[0]), (along[1] + search.radius).min(face.along[1])];
        lines.push(line);
        more += 1;
    }
}

/// A line that goes by a foot with the mill just off what stands beside it, and over the face,
/// which is `alone`.
fn through(search: &Search, alone: &Tip, span: Span, (piece, p): (&Piece, P3)) -> Option<Line> {
    let angle = span.nearest(piece.angle?).clamp(span.from, span.to());
    let turned = Turned::to(angle);
    let at = turned.of(p);
    let beside = search.tip.near(p, search.radius + OFF);
    let over = [at[0].clamp(search.along[0], search.along[1]), at[1]];
    let mut middles = search.off_the_walls(&beside, turned, at);
    middles.push(over);
    let middle = middles.into_iter().find(|middle| search.leaves_up_to(angle, *middle, at, LEFT) <= LEFT && is_over(alone, angle, *middle, search.radius))?;
    Some(Line { angle, across: middle[1], along: [p[0]; 2] })
}

/// Whether a line leaves no more than [`LEFT`] of a foot.
fn comes_to(search: &Search, line: &Line, p: P3) -> bool {
    let at = Turned::to(line.angle).of(p);
    let aside = (at[1] - line.across).abs();
    let off = |by: f64| ((search.radius + by).powi(2) - aside * aside).max(0.0).sqrt();
    if aside > search.radius + LEFT {
        return false;
    }
    let shares = SHARES.map(|share| off(share * LEFT));
    [0.0, off(0.0), off(OFF), off(0.0) + OFF].into_iter().chain(shares).flat_map(|by| [by, -by]).any(|by| {
        let middle = (at[0] + by).clamp(search.along[0], search.along[1]);
        search.leaves_up_to(line.angle, [middle, line.across], at, LEFT) <= LEFT
    })
}
