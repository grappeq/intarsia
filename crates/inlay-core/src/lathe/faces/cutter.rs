//! How low a flat, a ball or a V mill may come over a part with its middle over the bar's
//! axis, its shank with it.
//!
//! A mill is in the part where a place of a triangle is over its underside. So its tip is at
//! least as high as the most, over all places of the triangle under it, of the place's height
//! less the underside's there. A triangle is even and an underside nowhere hollow, so that is
//! a hill with one top: where the underside lies on the triangle's plane, or else on one of its
//! edges. It is worked out outright, and as for the flat mill, all that touches the rim counts.

use super::tip::{Stand, Tip, Within, TOUCH};
use super::Turned;
use crate::geom::length;
use crate::holes::{cross, norm};
use crate::model::Triangle;
use crate::sim::{Shank, ToolProfile};
use crate::tools::Tool;
use crate::toolpath::P3;

/// An edge no longer than this seen from above, mm, stands upright.
const UPRIGHT: f64 = 1e-9;

/// A mill: what cuts, and its shank where that is wider.
#[derive(Debug, Clone, PartialEq)]
pub struct Cutter {
    /// One hollow underneath, a corner rounding bit, is taken as flat: never too low.
    pub profile: ToolProfile,
    pub shank: Option<Shank>,
}

impl Cutter {
    pub fn of(tool: &Tool) -> Cutter {
        Cutter { profile: ToolProfile::of(tool), shank: Shank::of(tool) }
    }
}

impl Tip {
    /// The least height over the axis the mill's tip may have with its middle over the axis at
    /// `along`, the bar turned to `angle`. None where nothing of the part is under the mill or
    /// its shank.
    pub fn height_of(&self, cutter: &Cutter, along: f64, angle: f64) -> Option<f64> {
        let Cutter { profile, shank } = cutter;
        let flat = |radius: f64| self.height(angle, Stand::at(along, 0.0, radius));
        let edges = if profile.ball > 0.0 || profile.slope > 0.0 { self.highest_touch(profile, along, Turned::to(angle)) } else { flat(profile.radius) };
        let shank = shank.and_then(|shank| Some(flat(shank.diameter / 2.0)? - shank.from));
        edges.into_iter().chain(shank).reduce(f64::max)
    }

    /// The height of a ball or a V.
    fn highest_touch(&self, profile: &ToolProfile, along: f64, turned: Turned) -> Option<f64> {
        let ball = if profile.ball > 0.0 { profile.ball + TOUCH } else { 0.0 };
        let mill = ToolProfile { radius: profile.radius + TOUCH, ball, ..profile.clone() };
        // No less than a box can ask for, where it is under the mill.
        let reaches = |at: usize| {
            let Within { low, high, .. } = self.boxes.get(at)?;
            let middle = turned.of([0, 1, 2].map(|k| (low[k] + high[k]) / 2.0));
            let half = [0, 1, 2].map(|k| (high[k] - low[k]) / 2.0);
            let wide = half[1] * turned.cos.abs() + half[2] * turned.sin.abs() + TOUCH;
            let up = half[1] * turned.sin.abs() + half[2] * turned.cos.abs() + TOUCH;
            let off = length(((middle[0] - along).abs() - half[0]).max(0.0), (middle[1].abs() - wide).max(0.0));
            Some((at, middle[2] + up - mill.height(off)?))
        };
        let mut best: Option<f64> = None;
        let mut open: Vec<(usize, f64)> = reaches(0).into_iter().collect();
        while let Some((at, most)) = open.pop() {
            if best.is_some_and(|best| most <= best) {
                continue;
            }
            let Within { first, count, .. } = self.boxes[at];
            if count == 0 {
                let mut two = [reaches(at + 1), reaches(first)];
                // The one that may ask for more is opened first.
                two.sort_by(|a, b| a.map_or(f64::NEG_INFINITY, |a| a.1).total_cmp(&b.map_or(f64::NEG_INFINITY, |b| b.1)));
                open.extend(two.into_iter().flatten());
                continue;
            }
            for t in &self.triangles[first..first + count] {
                let t = t.map(|[x, y, z]| turned.of([x - along, y, z]));
                best = best.into_iter().chain(touch(&mill, &t)).reduce(f64::max);
            }
        }
        best
    }
}

/// How high a triangle holds the tip of a ball or a V whose middle is at 0.
fn touch(mill: &ToolProfile, t: &Triangle) -> Option<f64> {
    on_the_plane(mill, t).or_else(|| (0..3).filter_map(|k| on_the_edge(mill, t[k], t[(k + 1) % 3])).reduce(f64::max))
}

/// Where the mill rests on the triangle's plane, if that is on the triangle.
fn on_the_plane(mill: &ToolProfile, t: &Triangle) -> Option<f64> {
    let to = |p: P3| [0, 1, 2].map(|k| p[k] - t[0][k]);
    let n = cross(to(t[1]), to(t[2]));
    if n[2].abs() <= UPRIGHT * norm(n) {
        return None;
    }
    let slope = [-n[0] / n[2], -n[1] / n[2]];
    let steep = length(slope[0], slope[1]);
    let r = if mill.ball > 0.0 {
        (mill.ball * steep / length(steep, 1.0)).min(mill.radius)
    } else if steep < mill.slope {
        mill.tip_radius
    } else {
        mill.radius
    };
    let at = if steep > 0.0 { slope.map(|s| s / steep * r) } else { [0.0; 2] };
    let side = |a: P3, b: P3| ((b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])) * n[2].signum();
    if (0..3).any(|k| side(t[k], t[(k + 1) % 3]) < 0.0) {
        return None;
    }
    let z = t[0][2] + slope[0] * (at[0] - t[0][0]) + slope[1] * (at[1] - t[0][1]);
    Some(z.min(t[0][2].max(t[1][2]).max(t[2][2])) - mill.height(length(at[0], at[1]))?)
}

/// Where it rests on an edge, or on one end of it.
fn on_the_edge(mill: &ToolProfile, a: P3, b: P3) -> Option<f64> {
    let (low, high) = if a[2] <= b[2] { (a, b) } else { (b, a) };
    let long = length(high[0] - low[0], high[1] - low[1]);
    if long <= UPRIGHT {
        return Some(high[2] - mill.height(length(high[0], high[1]))?);
    }
    let way = [(high[0] - low[0]) / long, (high[1] - low[1]) / long];
    let steep = (high[2] - low[2]) / long;
    // Along the edge from where it is nearest to the middle, and how near that is.
    let first = low[0] * way[0] + low[1] * way[1];
    let beside = low[0] * way[1] - low[1] * way[0];
    let left = |radius: f64| (radius * radius - beside * beside).max(0.0).sqrt();
    let rim = left(mill.radius);
    let (from, to) = (first.max(-rim), (first + long).min(rim));
    if beside.abs() > mill.radius || from > to {
        return None;
    }
    let top = if mill.ball > 0.0 {
        left(mill.ball) * steep / length(steep, 1.0)
    } else if steep == 0.0 {
        0.0
    } else if steep < mill.slope {
        // On the cone, or at the rim of the flat of its tip.
        (beside.abs() * steep / (mill.slope * mill.slope - steep * steep).sqrt()).max(left(mill.tip_radius))
    } else {
        rim
    };
    let at = top.clamp(from, to);
    Some((low[2] + steep * (at - first)).min(high[2]) - mill.height(length(at, beside))?)
}
