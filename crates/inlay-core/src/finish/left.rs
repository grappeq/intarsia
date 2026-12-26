//! What was asked for and is not gone over, and why.

use std::cell::OnceCell;

use crate::finish::kernel::Kernel;
use crate::finish::looked::{along, places};
use crate::finish::measure::Swept;
use crate::finish::surface::Surface;
use crate::finish::walls::{walls, way_out};
use crate::toolpath::P3;

/// Why a part of the surface is not gone over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// Something of the part is straight above it: an underside, or under
    /// a shelf.
    Under,
    /// The part itself holds the ball off: a corner or a groove tighter than
    /// it is, or the foot of a slope on a floor.
    Tight,
    /// The part itself holds the ball off, and one small enough for it would be
    /// over a region to keep out of.
    TightAndKeptOut,
    /// The ball would get there, or nearer than it does, but for the lowest its
    /// tip may go.
    Low,
    /// The ball would be over a region to keep out of.
    KeptOut,
    /// The ball gets there, and more than the ridge asked for is left.
    Rough,
}

/// What is left of one kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Left {
    pub why: Why,
    /// How much of the surface it is, mm², by places looked at about half a
    /// millimetre apart.
    pub area: f64,
    /// Where the most material stays.
    pub at: P3,
    /// How much stays there, mm, and the ball's diameter where it is more or
    /// no pass comes near.
    pub most: f64,
}

/// How far apart a face is looked at, mm, and in how many places at most
/// all of it together.
const EVERY: f64 = 0.5;
const PLACES: f64 = 200_000.0;

/// The ball that asks whether anything stands over a place, mm.
const THIN: f64 = 1e-3;

/// The smaller balls that are asked whether the part lets them in where it holds
/// the step's own off, as shares of its radius.
const SMALLER: [f64; 4] = [0.75, 0.5, 0.25, 0.1];

/// The balls beside the step's own that a place is asked with: one that asks
/// whether anything stands over it, and smaller ones, made once one is needed.
pub struct Others {
    thin: Kernel,
    smaller: OnceCell<Vec<(f64, Kernel)>>,
}

/// The balls beside the step's own a place of the part is asked with.
pub fn others(part: &[crate::model::Triangle]) -> Option<Others> {
    Some(Others { thin: Kernel::new(part, THIN)?, smaller: OnceCell::new() })
}

impl Others {
    /// Whether the widest of the smaller balls that the part lets in at a place `p`
    /// that faces `face` would be over what is to be kept out of. Not where it lets
    /// none of them in.
    fn kept_out(&self, surface: &Surface, p: P3, face: P3) -> bool {
        let asked = surface.asked;
        let smaller = self.smaller.get_or_init(|| {
            let of = |share: f64| share * asked.radius;
            SMALLER.iter().filter_map(|&share| Some((of(share), Kernel::new(asked.part, of(share) + asked.tolerance)?))).collect()
        });
        let fits = smaller.iter().find_map(|(radius, kernel)| {
            let wide = radius + asked.tolerance;
            let axis = [p[0] + wide * face[0], p[1] + wide * face[1]];
            let held = kernel.tip(axis[0], axis[1]).is_some_and(|tip| tip + wide > p[2] + wide * face[2] + 1e-4 / face[2]);
            (!held).then_some((*radius, axis))
        });
        // The regions are wider by the step's ball, and are to be so by this one.
        fits.is_some_and(|(radius, axis)| surface.deep_in_what_is_kept_out(axis, asked.radius - radius))
    }
}

/// Why the ball does not touch a place `p` of a triangle that faces `face`,
/// where no pass comes near it. [`Why::Rough`] where it could. `others` is
/// [`others`]'s, of the part.
pub fn why(surface: &Surface, others: &Others, p: P3, face: P3) -> Why {
    let asked = surface.asked;
    let radius = asked.radius + asked.tolerance;
    let axis = [p[0] + radius * face[0], p[1] + radius * face[1]];
    let z = p[2] + radius * face[2] - asked.radius;
    let over = others.thin.tip(p[0], p[1]).is_some_and(|tip| tip > p[2] + 0.01 + 2.0 * THIN / face[2]);
    // What holds the ball first is the reason: the part, where it does so no
    // lower than the tip may go. A thinner tab or parts further apart would
    // not let it in there.
    let held = surface.height(axis);
    let tight = held > z + 1e-4 / face[2];
    if over {
        Why::Under
    } else if tight && held >= asked.lowest {
        if surface.kept_out(axis) && others.kept_out(surface, p, face) { Why::TightAndKeptOut } else { Why::Tight }
    } else if surface.kept_out(axis) {
        Why::KeptOut
    } else if z < asked.lowest {
        Why::Low
    } else {
        Why::Rough
    }
}

pub fn left(surface: &Surface, swept: &Swept, allowed: f64) -> Vec<Left> {
    let asked = surface.asked;
    let Some(others) = others(asked.part) else { return Vec::new() };
    let wanted = || asked.part.iter().zip(&surface.faces).filter_map(|(t, face)| Some((t, (*face)?)));
    let area = |t: &[P3; 3]| {
        let (u, v) = (crate::finish::path::less(t[1], t[0]), crate::finish::path::less(t[2], t[0]));
        crate::finish::path::size([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]) / 2.0
    };
    let whole: f64 = wanted().map(|(t, _)| area(t)).sum();
    let every = EVERY.max((whole / PLACES).sqrt());
    let mut found: Vec<Left> = Vec::new();
    let radius = asked.radius + asked.tolerance;
    for (t, face) in wanted() {
        let long = (0..3).map(|i| crate::finish::path::size(crate::finish::path::less(t[(i + 1) % 3], t[i]))).fold(0.0, f64::max);
        // A long sliver is looked at along its length, and not for ever.
        let parts = (long / every).ceil().clamp(1.0, 400.0) as usize;
        let each = area(t) / (parts * parts) as f64;
        for a in 0..parts {
            for k in 0..2 * (parts - a) - 1 {
                // The middle of each of the smaller triangles in a row.
                let (b, turned) = (k / 2, k % 2 == 1);
                let third = if turned { 2.0 / 3.0 } else { 1.0 / 3.0 };
                let (s, w) = ((a as f64 + third) / parts as f64, (b as f64 + third) / parts as f64);
                let p = [0, 1, 2].map(|i| t[0][i] + s * (t[1][i] - t[0][i]) + w * (t[2][i] - t[0][i]));
                let axis = [p[0] + radius * face[0], p[1] + radius * face[1]];
                if !surface.in_bound([p[0], p[1]]) {
                    continue;
                }
                let most = swept.left(p, axis);
                if most <= allowed {
                    continue;
                }
                let why = why(surface, &others, p, face);
                // Where the ball does not come, no pass need be near where it
                // would touch the place, and one beside it may still take most.
                let most = if matches!(why, Why::Tight | Why::TightAndKeptOut | Why::Low) { most.min(swept.left_round(p)) } else { most };
                match found.iter_mut().find(|l| l.why == why) {
                    Some(l) => {
                        l.area += each;
                        if most > l.most {
                            (l.most, l.at) = (most, p);
                        }
                    }
                    None => found.push(Left { why, area: each, at: p, most }),
                }
            }
        }
    }
    // The walls, where everything is gone over: what the tool comes to beside
    // them is for the passes to take.
    for (t, n) in walls(surface) {
        places(t, n, along(n), every, |p| {
            let most = way_out(surface, p, n).map_or(0.0, |_| swept.left_beside(p));
            if most <= allowed {
                return;
            }
            let each = every * every;
            match found.iter_mut().find(|l| l.why == Why::Rough) {
                Some(l) => *l = Left { area: l.area + each, at: if most > l.most { p } else { l.at }, most: most.max(l.most), ..*l },
                None => found.push(Left { why: Why::Rough, area: each, at: p, most }),
            }
        });
    }
    found.sort_by_key(|l| l.why);
    found
}
