//! The levels a pocket clears a part to, and what each level clears.
//!
//! "Down to the part" clears in levels from the top down. A level is a
//! depth the tool's floor goes to, and its area is where the tool may go
//! there: everything of the part below that floor, inside what rises above
//! it, and carried into the waste where the part is open to the side. Each
//! tool has levels of its own, as its stepdown asks, and all of them have
//! one at every flat height of the part, so that no floor keeps a stepdown
//! of material.
//!
//! An allowance leaves material on the part, as much above it as beside
//! it: a level's area is the area at its floor less the allowance, kept
//! that far from what rises above it.
//!
//! Depths are mm below the stock's top, heights mm above its bottom, and
//! the part is placed in the stock: the [`Model`] is made from its placed
//! triangles. What lies off the stock and what another part stands on are
//! not looked at here.

use std::collections::HashMap;

use crate::geom::boolean::difference;
use crate::geom::offset::{offset, total_area};
use crate::geom::{Point, Region};
use crate::model::{extent, Area, Model, Triangle, FLOOR_AREA, LEVEL};

/// Flat heights closer together than this are one level, mm, and so are
/// the last flat level and the bottom of the cut. Of two, the shallower is
/// kept: what is left on the deeper floor is less than this.
pub const SAME: f64 = 0.01;

/// How much a gap may be longer than a whole number of stepdowns and still
/// take that many, mm: 3 mm at 1 mm a pass is 3 passes, whatever the
/// rounding of the numbers.
const SLACK: f64 = 1e-6;

/// How closely the bottom of the cut is worked out where it lies on no
/// corner of the part, mm. It is found on the shallow side, so the cut ends
/// that much above the surface at most.
const BOTTOM_STEP: f64 = 1e-3;

/// Depths closer than one over this are the same depth where an area is
/// kept, per mm. Finer than [`LEVEL`], so that a floor's level kept a
/// little deeper than asked still has the floor in its area.
const KEPT_PER_MM: f64 = 1e5;

/// The greatest allowance, mm: the project file's own limit.
pub const MOST_ALLOWANCE: f64 = 10.0;

/// The least stepdown, mm: a smaller one is taken as this.
pub const LEAST_STEPDOWN: f64 = 0.01;

/// The least that is left above the stock's bottom where no skin is asked
/// for, mm: two hundredths, so that nothing within a hundredth of the
/// bottom is cut.
const LEAST_LEFT: f64 = 2.0 * SAME;

/// How a pocket clears a part, as far as its levels and their areas go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clearing {
    /// The stock's thickness, mm: the part's heights are measured from the
    /// stock's bottom, the levels' depths from its top.
    pub thickness: f64,
    /// Material left on the part, above it and beside it, mm. Less than 0,
    /// or no number, is 0; more than [`MOST_ALLOWANCE`] is that.
    pub allowance: f64,
    /// Where the levels begin, mm below the stock's top: the material above
    /// is taken to be gone. No level lies at it or above it.
    pub start: f64,
    /// The greatest depth, mm below the stock's top: no level lies below
    /// it, and it is itself the last level where the part goes deeper.
    /// `None` for as deep as the part goes.
    pub deepest: Option<f64>,
    /// How far an area is carried into the waste beside the part where the
    /// part is open to the side at its level, mm: more than the tool's
    /// radius, as for [`Model::areas_at`].
    pub margin: f64,
    /// How much of the part is left above its own bottom where its surface
    /// runs down to it, mm: the step's tab thickness. See [`bottom`].
    pub skin: f64,
}

impl Clearing {
    /// The allowance as it is used: 0 for less, or for no number, and no
    /// more than [`MOST_ALLOWANCE`].
    pub fn allowance(&self) -> f64 {
        if self.allowance.is_finite() {
            self.allowance.clamp(0.0, MOST_ALLOWANCE)
        } else {
            0.0
        }
    }

    /// The skin as it is used: 0 for less, or for no number.
    fn skin(&self) -> f64 {
        if self.skin.is_finite() {
            self.skin.max(0.0)
        } else {
            0.0
        }
    }
}

/// The depths of one tool's levels, shallowest first, mm below the stock's
/// top.
///
/// `flat` are the heights of the part's flat faces, [`Model::flat_heights`]
/// of the placed part, its top among them; `bottom` is the bottom of the
/// cut, as [`bottom`] gives it. There is a level:
///
/// - at every flat height, the allowance above it, that lies more than
///   [`SAME`] below the start and above the last level. Heights closer
///   together than that are one, at the shallower;
/// - last, the allowance above the bottom of the cut, or at the greatest
///   depth where that is shallower;
/// - between two of those, and between the start and the first, as many
///   more as `stepdown` asks, evenly spaced. A stepdown under
///   [`LEAST_STEPDOWN`] is taken as that.
///
/// Never through the stock, whatever the part, the greatest depth or the
/// allowance say: no level lies deeper than the stock's thickness less the
/// skin, nor, with no skin, within two hundredths of a mm of its bottom.
///
/// None when the start is at or below the last level, when a number is
/// none, and for a stepdown that is not a number above 0: such a tool is
/// for the caller to refuse.
pub fn depths(flat: &[f64], bottom: f64, clearing: &Clearing, stepdown: f64) -> Vec<f64> {
    if !(stepdown.is_finite() && stepdown > 0.0) {
        return Vec::new();
    }
    let stepdown = stepdown.max(LEAST_STEPDOWN);
    let allowance = clearing.allowance();
    let start = clearing.start;
    let last = last_level(clearing, bottom);
    if !(start.is_finite() && last.is_finite() && last > start) {
        return Vec::new();
    }
    let mut floors: Vec<f64> = flat
        .iter()
        .map(|height| clearing.thickness - height - allowance)
        .filter(|depth| depth.is_finite() && *depth >= start + SAME && *depth < last)
        .collect();
    floors.sort_by(f64::total_cmp);
    // The start, the flat levels a hair apart taken as one at the shallower,
    // and the last level unless a flat one is a hair above it.
    let mut bounds = vec![start];
    for depth in floors.into_iter().chain(std::iter::once(last)) {
        let previous = bounds[bounds.len() - 1];
        if bounds.len() == 1 || depth - previous >= SAME {
            bounds.push(depth);
        }
    }
    let mut out = Vec::new();
    for pair in bounds.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let gap = to - from;
        let passes = ((gap - SLACK) / stepdown).ceil().max(1.0) as usize;
        out.extend((1..passes).map(|i| from + gap * i as f64 / passes as f64));
        out.push(to);
    }
    out
}

/// The last level of a cut whose bottom is `bottom`, mm below the stock's
/// top, as [`depths`] has it: the allowance above the bottom, never through
/// the stock (no deeper than its thickness less the skin, nor, with no skin,
/// within [`LEAST_LEFT`] of its bottom), and no deeper than the greatest
/// depth.
pub fn last_level(clearing: &Clearing, bottom: f64) -> f64 {
    let mut last = (bottom - clearing.allowance()).min(clearing.thickness - clearing.skin().max(LEAST_LEFT));
    if let Some(deepest) = clearing.deepest {
        last = last.min(deepest);
    }
    last
}

/// The deepest the last level can lie over a part whose own bottom is
/// `part_bottom` mm above the stock's bottom, whatever its surface: the
/// bottom of the cut is never nearer the part's bottom than the skin
/// ([`bottom`]), and then as [`last_level`]. What needs no triangles, as a
/// step's row, goes by this.
pub fn deepest_over(clearing: &Clearing, part_bottom: f64) -> f64 {
    last_level(clearing, clearing.thickness - part_bottom - clearing.skin())
}

/// The bottom of the cut, mm below the stock's top: as deep as the part
/// goes, and never through it. `None` for a part with nothing to see from
/// above.
///
/// It is the lowest height at which the part, seen from above, has surface
/// that is not a way right through it: the floor of a pocket, the foot of a
/// slope. A way through is filled at every level, as [`Model::areas_at`]
/// has it, and is no surface. Where that lowest surface comes within
/// `skin` of the part's own bottom, as a dome's or a bevelled edge's does,
/// the bottom is `skin` above the part's bottom instead: the tool stops
/// there, and the part stays held by what is left until a contour with
/// tabs frees it.
///
/// It is looked for from the lowest corner of the triangles that can be
/// seen from above. Where the area there is wide enough to count, that is
/// the bottom; where it is not, as at the lowest point of a slope, the
/// bottom is found higher up, to within a thousandth of a mm and on the
/// shallow side. What covers less than a floor would, or is narrower than
/// an area can be, does not count: the very tip of a hollow that ends in a
/// point is left. Where the lowest of what can be seen is on no corner, as
/// on a sloping floor that runs in under an overhang, the bottom is the
/// corner above it: never deeper than the part.
pub fn bottom(model: &Model, thickness: f64, skin: f64) -> Option<f64> {
    let triangles = model.triangles();
    let (low, high) = extent(triangles)?;
    let skin = Clearing { skin, ..NONE }.skin();
    let through: Vec<Region> = model
        .footprint()
        .iter()
        .flat_map(|region| difference(region, model.outline()))
        .collect();
    // The area at a height grows with it, so the lowest at which it is
    // more than the ways through can be searched for.
    let seen = |height: f64| -> bool {
        let left: f64 = model
            .areas_at(height, 0.0)
            .iter()
            .map(|area| total_area(&difference(&area.region, &through)))
            .sum();
        left >= FLOOR_AREA
    };
    let top = high[2];
    let corner = lowest_seen_corner(triangles).unwrap_or(top);
    let lowest = if seen(corner) {
        corner
    } else if !seen(top) {
        return None;
    } else {
        // Up from the corner by steps that grow fourfold, to one that
        // shows surface, and then halved between it and the one below.
        let (mut under, mut over) = (corner, corner);
        let mut step = 10.0 * BOTTOM_STEP;
        loop {
            over = (over + step).min(top);
            if over >= top || seen(over) {
                break;
            }
            under = over;
            step *= 4.0;
        }
        while over - under > BOTTOM_STEP {
            let middle = (under + over) / 2.0;
            if seen(middle) {
                over = middle;
            } else {
                under = middle;
            }
        }
        over
    };
    Some(thickness - lowest.max(low[2] + skin))
}

/// The height of a triangle over `p`, seen from above, or `None` where it
/// is not over it.
fn height_over(triangle: &Triangle, p: Point) -> Option<f64> {
    let [a, b, c] = triangle;
    let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if d.abs() < 1e-18 {
        return None;
    }
    let u = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / d;
    let v = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / d;
    let w = 1.0 - u - v;
    (u >= -1e-9 && v >= -1e-9 && w >= -1e-9).then(|| u * a[2] + v * b[2] + w * c[2])
}

/// Triangles sorted into squares from above, so that what lies over a
/// point is looked for among those near it. A triangle is in the squares it
/// covers, row by row, and not in all those of the box round it: a long
/// thin one lying across a part is in a strip of squares.
struct Squares {
    low: [f64; 2],
    size: f64,
    across: usize,
    along: usize,
    held: Vec<Vec<u32>>,
}

impl Squares {
    fn new(triangles: &[Triangle]) -> Option<Self> {
        let (low, high) = extent(triangles)?;
        let side = ((triangles.len() as f64).sqrt().ceil() as usize).clamp(1, 2048);
        let size = ((high[0] - low[0]).max(high[1] - low[1]) / side as f64).max(1e-9);
        let across = ((high[0] - low[0]) / size) as usize + 1;
        let along = ((high[1] - low[1]) / size) as usize + 1;
        let mut squares = Self {
            low: [low[0], low[1]],
            size,
            across,
            along,
            held: vec![Vec::new(); across * along],
        };
        // A hair more than each row, so that a point on the line between
        // two rows finds what touches it from either.
        let hair = size * 1e-6;
        for (i, t) in triangles.iter().enumerate() {
            let (y0, y1) = t
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            for r in squares.row(y0 - hair)..=squares.row(y1 + hair) {
                let from = squares.low[1] + r as f64 * size - hair;
                let Some((x0, x1)) = across_band(t, from, from + size + 2.0 * hair) else {
                    continue;
                };
                for c in squares.column(x0 - hair)..=squares.column(x1 + hair) {
                    squares.held[r * across + c].push(i as u32);
                }
            }
        }
        Some(squares)
    }

    fn column(&self, x: f64) -> usize {
        (((x - self.low[0]) / self.size).max(0.0) as usize).min(self.across - 1)
    }

    fn row(&self, y: f64) -> usize {
        (((y - self.low[1]) / self.size).max(0.0) as usize).min(self.along - 1)
    }

    /// The triangles that may lie over `p`.
    fn near(&self, p: Point) -> &[u32] {
        &self.held[self.row(p[1]) * self.across + self.column(p[0])]
    }
}

/// How far a triangle reaches from left to right between the heights `y0`
/// and `y1` from above, or `None` where it does not reach between them.
fn across_band(triangle: &Triangle, y0: f64, y1: f64) -> Option<(f64, f64)> {
    let mut reach: Option<(f64, f64)> = None;
    let mut take = |x: f64| {
        reach = Some(reach.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
    };
    for i in 0..3 {
        let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
        if (y0..=y1).contains(&a[1]) {
            take(a[0]);
        }
        for y in [y0, y1] {
            if (a[1] < y) != (b[1] < y) {
                take(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
    }
    reach
}

/// The height of the lowest corner of `triangles` that can be seen from
/// above, or `None` for no triangles.
///
/// A corner is seen when no triangle lies higher over a point of its own
/// triangle just beside it, a hundredth of the way in: the corner of a
/// pocket's floor lies under the edge of the top, and the point beside it
/// does not.
fn lowest_seen_corner(triangles: &[Triangle]) -> Option<f64> {
    let squares = Squares::new(triangles)?;
    let mut corners: Vec<(f64, u32, u8)> = triangles
        .iter()
        .enumerate()
        .flat_map(|(i, t)| (0..3u8).map(move |k| (t[k as usize][2], i as u32, k)))
        .collect();
    corners.sort_by(|a, b| a.0.total_cmp(&b.0));
    corners.into_iter().find_map(|(z, i, k)| {
        let t = &triangles[i as usize];
        let corner = t[k as usize];
        let middle = [
            (t[0][0] + t[1][0] + t[2][0]) / 3.0,
            (t[0][1] + t[1][1] + t[2][1]) / 3.0,
        ];
        let beside = [
            corner[0] + 0.01 * (middle[0] - corner[0]),
            corner[1] + 0.01 * (middle[1] - corner[1]),
        ];
        let own = height_over(t, beside).unwrap_or(z);
        let covered = squares
            .near(beside)
            .iter()
            .filter(|&&j| j != i)
            .any(|&j| height_over(&triangles[j as usize], beside).is_some_and(|h| h > own + LEVEL));
        (!covered).then_some(z)
    })
}

/// A clearing with every number 0, to fill the rest of one from.
const NONE: Clearing = Clearing {
    thickness: 0.0,
    allowance: 0.0,
    start: 0.0,
    deepest: None,
    margin: 0.0,
    skin: 0.0,
};

/// The area of a level whose floor is `depth` mm below the stock's top.
///
/// It is [`Model::areas_at`] the height of the floor less the allowance,
/// with the margin into the waste beside what is open to the side there,
/// kept the allowance away from all of the part that rises above that
/// height. So the part's surface is the allowance or more below the floor
/// everywhere in it, and the allowance or more away from it sideways. The
/// waste is drawn in from the part and not from its own edge: it reaches
/// the margin from the part, less nothing. Ways right through the part are
/// in it at every level.
///
/// An area cut in two by the allowance is two areas, each open when it
/// runs out into the waste. The areas lie inside those of any shallower
/// level, to within the rounding of the offsets.
pub fn area_at(model: &Model, clearing: &Clearing, depth: f64) -> Vec<Area> {
    let allowance = clearing.allowance();
    let height = clearing.thickness - depth - allowance;
    let (areas, rising) = model.areas_and_rising(height, clearing.margin);
    if allowance == 0.0 || areas.is_empty() || rising.is_empty() {
        return areas;
    }
    let kept_off = offset(&rising, allowance);
    areas
        .iter()
        .flat_map(|area| difference(&area.region, &kept_off))
        .map(|region| Area {
            open: model.runs_off(&region),
            region,
        })
        .collect()
}

/// The key a depth's area is kept under: the depth in hundred-thousandths
/// of a mm, rounded deeper, past what the rounding of the numbers puts a
/// hair above a whole one. `None` for a depth that is no number or past
/// any stock.
fn kept_at(depth: f64) -> Option<i64> {
    let key = (depth * KEPT_PER_MM - 1e-4).ceil();
    (key.abs() < 1e15).then_some(key as i64)
}

/// A part's levels while a step is built: its flat heights and the bottom
/// of the cut worked out once, and the area of every depth asked for kept,
/// since the tools of a step share the flat levels.
pub struct Levels<'m> {
    model: &'m Model,
    clearing: Clearing,
    flat: Vec<f64>,
    bottom: Option<f64>,
    kept: HashMap<i64, Vec<Area>>,
}

impl<'m> Levels<'m> {
    /// The part the levels are of.
    pub fn model(&self) -> &'m Model {
        self.model
    }

    /// Works out the part's flat heights and the bottom of the cut, which
    /// on a fine part takes a while.
    pub fn new(model: &'m Model, clearing: Clearing) -> Self {
        Self {
            model,
            clearing,
            flat: model.flat_heights(),
            bottom: bottom(model, clearing.thickness, clearing.skin),
            kept: HashMap::new(),
        }
    }

    /// How the part is cleared.
    pub fn clearing(&self) -> &Clearing {
        &self.clearing
    }

    /// The bottom of the cut, as [`bottom`] gives it.
    pub fn bottom(&self) -> Option<f64> {
        self.bottom
    }

    /// The depths of the levels of a tool of `stepdown`, as [`depths`]
    /// gives them. None for a part with nothing to see from above.
    pub fn depths(&self, stepdown: f64) -> Vec<f64> {
        match self.bottom {
            Some(bottom) => depths(&self.flat, bottom, &self.clearing, stepdown),
            None => Vec::new(),
        }
    }

    /// The area of the level at `depth`, as [`area_at`] gives it for the
    /// depth rounded deeper to a hundred-thousandth of a mm, and kept
    /// for every depth that rounds to it. Rounded deeper, it is never wider
    /// than the area of any depth that shares it, whoever asks first; and a
    /// floor's level, rounded by less than [`LEVEL`], still has the floor
    /// in it. Nothing for a depth that is no number.
    pub fn area(&mut self, depth: f64) -> &[Area] {
        let Some(key) = kept_at(depth) else {
            return &[];
        };
        let (model, clearing) = (self.model, &self.clearing);
        self.kept
            .entry(key)
            .or_insert_with(|| area_at(model, clearing, key as f64 / KEPT_PER_MM))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::fixtures::rect;
    use crate::geom::{point_segment_distance, Ring};
    use crate::model::fixtures::*;

    const MARGIN: f64 = 3.0;

    fn clearing(thickness: f64, allowance: f64) -> Clearing {
        Clearing {
            thickness,
            allowance,
            margin: MARGIN,
            ..NONE
        }
    }

    fn near(got: &[f64], want: &[f64]) -> bool {
        got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    fn regions(areas: &[Area]) -> Vec<Region> {
        areas.iter().map(|area| area.region.clone()).collect()
    }

    /// How much of `here` lies outside `above`, mm².
    fn outside(here: &[Area], above: &[Area]) -> f64 {
        let above = regions(above);
        here.iter()
            .map(|area| total_area(&difference(&area.region, &above)))
            .sum()
    }

    fn sum(areas: &[Area]) -> f64 {
        areas.iter().map(|area| area.region.area()).sum()
    }

    fn holds(areas: &[Area], p: Point) -> bool {
        areas.iter().any(|area| area.region.contains(p))
    }

    /// The highest point of the part's triangles over `p`, or `None` where
    /// none is.
    fn top_at(part: &[Triangle], p: Point) -> Option<f64> {
        part.iter()
            .filter_map(|[a, b, c]| {
                let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
                if d.abs() < 1e-12 {
                    return None;
                }
                let u = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / d;
                let v = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / d;
                let w = 1.0 - u - v;
                (u >= -1e-9 && v >= -1e-9 && w >= -1e-9).then(|| u * a[2] + v * b[2] + w * c[2])
            })
            .reduce(f64::max)
    }

    /// What of a triangle is higher than `height`, seen from above, worked
    /// out here apart from the model's own.
    fn higher(triangle: &Triangle, height: f64) -> Option<Ring> {
        let mut ring = Vec::new();
        for i in 0..3 {
            let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
            if a[2] > height {
                ring.push([a[0], a[1]]);
            }
            if (a[2] > height) != (b[2] > height) {
                let s = (height - a[2]) / (b[2] - a[2]);
                ring.push([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])]);
            }
        }
        (ring.len() >= 2).then_some(ring)
    }

    /// How far `p` lies from a ring seen from above, 0 inside it.
    fn distance_to(ring: &Ring, p: Point) -> f64 {
        if ring.len() >= 3 && Region::new(ring.clone()).contains(p) {
            return 0.0;
        }
        (0..ring.len())
            .map(|i| point_segment_distance(p, ring[i], ring[(i + 1) % ring.len()]))
            .fold(f64::INFINITY, f64::min)
    }

    /// Points on a grid `step` apart inside the areas, a little off their
    /// edges.
    fn samples(areas: &[Area], step: f64) -> Vec<Point> {
        let mut out = Vec::new();
        for area in areas {
            let ring = &area.region.outer;
            let low = ring.iter().fold([f64::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
            let high = ring
                .iter()
                .fold([f64::NEG_INFINITY; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
            let mut y = low[1] + step / 2.0;
            while y < high[1] {
                let mut x = low[0] + step / 2.0;
                while x < high[0] {
                    let p = [x, y];
                    if area.region.contains(p) && area.region.distance_to_boundary(p) > 1e-3 {
                        out.push(p);
                    }
                    x += step;
                }
                y += step;
            }
        }
        out
    }

    /// Checks every level of `part` for a tool of `stepdown`: each area
    /// lies inside the one above, the part's surface is the allowance or
    /// more below its floor everywhere in it, and the allowance or more
    /// away sideways from all that rises above the floor less the
    /// allowance. Gives how many points were looked at.
    fn check_levels(part: &[Triangle], clearing: Clearing, stepdown: f64) -> usize {
        let model = Model::new(part);
        let mut levels = Levels::new(&model, clearing);
        let depths = levels.depths(stepdown);
        assert!(!depths.is_empty());
        let allowance = clearing.allowance();
        let mut above: Option<Vec<Area>> = None;
        let mut looked = 0;
        for depth in depths {
            let here = levels.area(depth).to_vec();
            if let Some(above) = &above {
                let out = outside(&here, above);
                assert!(out < 1e-3, "at {depth}: {out} mm² outside the level above");
            }
            let top = clearing.thickness - depth - allowance;
            // What rises above the floor less the allowance, each piece
            // with the box round it. An upright triangle's top edge is
            // another's in a solid; in the parts made here some stand
            // higher than any face beside them.
            let rising: Vec<(Ring, [f64; 4])> = if allowance > 0.0 {
                part.iter()
                    .filter(|t| !crate::model::upright(t))
                    .filter_map(|t| higher(t, top + 2.0 * LEVEL))
                    .map(|ring| {
                        let mut bounds = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
                        for p in &ring {
                            bounds = [bounds[0].min(p[0]), bounds[1].min(p[1]), bounds[2].max(p[0]), bounds[3].max(p[1])];
                        }
                        (ring, bounds)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            for p in samples(&here, 0.6) {
                looked += 1;
                if let Some(z) = top_at(part, p) {
                    assert!(z <= top + 2.0 * LEVEL, "at {depth}, {p:?}: the part at {z} over {top}");
                }
                for (ring, [x0, y0, x1, y1]) in &rising {
                    let far = p[0] < x0 - allowance
                        || p[0] > x1 + allowance
                        || p[1] < y0 - allowance
                        || p[1] > y1 + allowance;
                    if far {
                        continue;
                    }
                    let d = distance_to(ring, p);
                    assert!(
                        d >= allowance - 0.006,
                        "at {depth}, {p:?}: {d} from the part above {top}"
                    );
                }
            }
            above = Some(here);
        }
        looked
    }

    #[test]
    fn a_plate_with_a_pocket_has_a_level_at_its_floor_and_the_stepdowns_above_it() {
        let model = Model::new(&plate_with_pocket());
        let levels = Levels::new(&model, clearing(10.0, 0.0));
        assert_eq!(levels.bottom(), Some(4.0));
        // 4 mm at 1.5 a pass: three passes, evenly spaced.
        assert!(near(&levels.depths(1.5), &[4.0 / 3.0, 8.0 / 3.0, 4.0]));
        assert!(near(&levels.depths(1.0), &[1.0, 2.0, 3.0, 4.0]));
        assert!(near(&levels.depths(2.0), &[2.0, 4.0]));
        assert!(near(&levels.depths(10.0), &[4.0]));
        // In stock 12 thick the part's top is a level too, and the gaps on
        // either side of it are each spaced evenly.
        let thicker = Levels::new(&model, clearing(12.0, 0.0));
        assert_eq!(thicker.bottom(), Some(6.0));
        assert!(near(&thicker.depths(1.5), &[1.0, 2.0, 2.0 + 4.0 / 3.0, 2.0 + 8.0 / 3.0, 6.0]));
    }

    #[test]
    fn a_stepdown_that_is_no_number_above_0_gives_no_levels_and_a_tiny_one_a_hundredth() {
        let model = Model::new(&plate_with_pocket());
        let levels = Levels::new(&model, clearing(12.0, 0.0));
        for stepdown in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(levels.depths(stepdown).is_empty(), "{stepdown}");
        }
        // 2 mm and 4 mm at a hundredth a pass, however small it was asked.
        for stepdown in [1e-300, 1e-9, 0.005, 0.01] {
            let got = levels.depths(stepdown);
            assert_eq!(got.len(), 600, "{stepdown}");
            assert!((got[199] - 2.0).abs() < 1e-9 && (got[599] - 6.0).abs() < 1e-9);
        }
    }

    #[test]
    fn no_level_goes_through_the_stock_whatever_the_part_the_greatest_depth_or_the_allowance_say() {
        let c = |skin: f64, deepest: Option<f64>, allowance: f64| Clearing {
            skin,
            deepest,
            ..clearing(10.0, allowance)
        };
        let last = |bottom: f64, clearing: Clearing| *depths(&[], bottom, &clearing, 1.0).last().unwrap();
        // A bottom past the stock's, a greatest depth past it, and an
        // allowance that does not lift the last level clear of it.
        assert!((last(12.0, c(0.0, None, 0.0)) - 9.98).abs() < 1e-9);
        assert!((last(12.0, c(0.0, Some(20.0), 0.0)) - 9.98).abs() < 1e-9);
        assert!((last(10.3, c(0.0, None, 0.1)) - 9.98).abs() < 1e-9);
        assert!((last(10.0, c(0.0, None, 0.0)) - 9.98).abs() < 1e-9);
        // With a skin, the skin is left whatever the rest say.
        assert!((last(12.0, c(1.5, Some(20.0), 0.0)) - 8.5).abs() < 1e-9);
        assert!((last(8.0, c(1.5, None, 0.0)) - 8.0).abs() < 1e-9);
        // A hill sunk through the stock's bottom, with no skin and with one.
        let sunk = moved(&hill(40.0, 24), [0.0, 0.0, -6.0]);
        let model = Model::new(&sunk);
        for (skin, deepest) in [(0.0, 9.98 - 5.0), (1.0, 4.0)] {
            let levels = Levels::new(&model, Clearing { skin, ..clearing(5.0, 0.0) });
            let got = levels.depths(1.0);
            assert!((got[got.len() - 1] - deepest).abs() < 1e-9, "skin {skin}: {got:?}");
        }
    }

    #[test]
    fn a_gap_of_a_whole_number_of_stepdowns_takes_that_many_whatever_the_rounding() {
        // From 0.1 down to 0.4 is a hair more than 3 tenths in floating
        // point.
        assert!((0.4_f64 - 0.1) / 0.1 > 3.0);
        let from = Clearing {
            start: 0.1,
            ..clearing(10.0, 0.0)
        };
        let got = depths(&[], 0.4, &from, 0.1);
        assert_eq!(got.len(), 3, "{got:?}");
        assert!((got[2] - 0.4).abs() < 1e-12);
        assert!(near(&depths(&[7.0], 7.0, &clearing(10.0, 0.0), 1.0), &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]));
    }

    #[test]
    fn an_allowance_lifts_every_flat_level_and_the_last_by_it() {
        let model = Model::new(&plate_with_pocket());
        let levels = Levels::new(&model, clearing(10.0, 0.5));
        assert_eq!(levels.bottom(), Some(4.0));
        assert!(near(&levels.depths(1.0), &[0.875, 1.75, 2.625, 3.5]));
        let thicker = Levels::new(&model, clearing(12.0, 0.5));
        assert!(near(&thicker.depths(2.0), &[1.5, 3.5, 5.5]));
    }

    #[test]
    fn levels_begin_below_the_start_and_end_at_the_greatest_depth() {
        let model = Model::new(&plate_with_pocket());
        let with = |start: f64, deepest: Option<f64>, thickness: f64| {
            Levels::new(
                &model,
                Clearing {
                    start,
                    deepest,
                    ..clearing(thickness, 0.0)
                },
            )
            .depths(1.0)
        };
        assert!(near(&with(1.0, Some(3.0), 10.0), &[2.0, 3.0]));
        // The greatest depth is a level of its own, with the gap above it
        // spaced evenly.
        assert!(near(&with(1.0, Some(3.5), 10.0), &[1.0 + 2.5 / 3.0, 1.0 + 5.0 / 3.0, 3.5]));
        // Deeper than the part goes: the part's bottom is the last.
        assert!(near(&with(0.0, Some(6.0), 10.0), &[1.0, 2.0, 3.0, 4.0]));
        // The flat level of the top lies between the start and the floor.
        assert!(near(&with(1.0, None, 12.0), &[2.0, 3.0, 4.0, 5.0, 6.0]));
        // The top at the start is no level.
        assert!(near(&with(2.0, None, 12.0), &[3.0, 4.0, 5.0, 6.0]));
        // A start at or below the bottom, or a greatest depth at or above
        // the start: nothing.
        assert!(with(4.0, None, 10.0).is_empty());
        assert!(with(5.0, None, 10.0).is_empty());
        assert!(with(2.0, Some(2.0), 10.0).is_empty());
        assert!(with(2.0, Some(1.0), 10.0).is_empty());
        assert!(with(f64::NAN, None, 10.0).is_empty());
    }

    #[test]
    fn a_flat_level_a_hair_below_the_start_is_none() {
        let from = |start: f64| Clearing {
            start,
            ..clearing(10.0, 0.0)
        };
        assert!(near(&depths(&[8.0], 5.0, &from(1.995), 10.0), &[5.0]));
        assert!(near(&depths(&[8.0], 5.0, &from(1.98), 10.0), &[2.0, 5.0]));
    }

    #[test]
    fn flat_heights_a_hair_apart_are_one_level_at_the_shallower() {
        let c = clearing(10.0, 0.0);
        // Floors at 6 and 6.004 and the bottom at 6: one level, 3.996 deep.
        assert!(near(&depths(&[6.0, 6.004, 8.0, f64::NAN], 4.0, &c, 10.0), &[2.0, 3.996]));
        // Two hundredths apart they are two.
        assert!(near(&depths(&[6.0, 6.02, 8.0], 4.0, &c, 10.0), &[2.0, 3.98, 4.0]));
        // A flat level a hair above the greatest depth stands for it.
        let held = Clearing {
            deepest: Some(2.005),
            ..c
        };
        assert!(near(&depths(&[8.0], 4.0, &held, 10.0), &[2.0]));
    }

    #[test]
    fn the_bottom_of_the_cut_is_the_lowest_surface_seen_from_above() {
        let at = |part: Vec<Triangle>, thickness: f64, skin: f64| bottom(&Model::new(&part), thickness, skin);
        assert_eq!(at(plate_with_pocket(), 10.0, 0.0), Some(4.0));
        assert_eq!(at(plate_with_pocket(), 12.0, 0.0), Some(6.0));
        assert_eq!(at(pocket_with_fillet(), 10.0, 0.0), Some(4.0));
        assert_eq!(at(drafted_pocket(), 10.0, 0.0), Some(6.0));
        assert_eq!(at(rebate(), 10.0, 0.0), Some(4.0));
        assert_eq!(at(pocket_with_island(9.0), 10.0, 0.0), Some(4.0));
        // A blind hole is surface at its floor, a hole right through is
        // none: the counterbore's floor is the lowest.
        assert_eq!(at(counterbore(false), 10.0, 0.0), Some(8.0));
        assert_eq!(at(counterbore(true), 10.0, 0.0), Some(3.0));
        // Under an overhang is not seen: the slot's floor at 3 is.
        assert_eq!(at(undercut(), 10.0, 0.0), Some(7.0));
        // A plain plate's lowest surface is its top.
        let square = rect(0.0, 0.0, 9.0, 9.0);
        let mut plain = plate_below(&square);
        plain.extend(cap(&square, 10.0));
        assert_eq!(at(plain, 10.0, 0.0), Some(0.0));
        assert_eq!(at(Vec::new(), 10.0, 0.0), None);
    }

    #[test]
    fn the_lowest_corner_seen_from_above_is_not_under_anything() {
        let corner = |part: Vec<Triangle>| lowest_seen_corner(Model::new(&part).triangles());
        // The underside's corners lie under the top; the floor's under the
        // edge of the top, and are seen.
        assert_eq!(corner(plate_with_pocket()), Some(6.0));
        assert_eq!(corner(drafted_pocket()), Some(4.0));
        assert_eq!(corner(counterbore(true)), Some(7.0));
        // The slot's floor runs in under the shelf, and its far end is seen.
        assert_eq!(corner(undercut()), Some(3.0));
        // Mirrored and wound inside out, the same.
        let flipped: Vec<Triangle> = inside_out(&plate_with_pocket())
            .iter()
            .map(|t| t.map(|p| [p[0], 30.0 - p[1], p[2]]))
            .collect();
        assert_eq!(corner(flipped), Some(6.0));
        let hill = hill(40.0, 24);
        assert_eq!(corner(hill.clone()), Some(extent(&hill).unwrap().0[2]));
        assert_eq!(lowest_seen_corner(&[]), None);
    }

    #[test]
    fn where_the_surface_runs_down_to_the_parts_bottom_the_cut_stops_a_skin_above_it() {
        // The pocket's floor at 6 lies more than a skin of 2 above the
        // bottom, and less than one of 7.
        let model = Model::new(&plate_with_pocket());
        assert_eq!(bottom(&model, 10.0, 2.0), Some(4.0));
        assert_eq!(bottom(&model, 10.0, 7.0), Some(3.0));
        for skin in [-1.0, f64::NAN] {
            assert_eq!(bottom(&model, 10.0, skin), Some(4.0));
        }
        // A hill has no underside: its foot is its lowest surface and its
        // bottom both.
        let hill = hill(40.0, 24);
        let foot = extent(&hill).unwrap().0[2];
        let model = Model::new(&hill);
        let bare = 11.0 - bottom(&model, 11.0, 0.0).unwrap();
        assert!(bare >= foot && bare < foot + 0.3, "{bare} over a foot at {foot}");
        let held = bottom(&model, 11.0, 1.0).unwrap();
        assert!((held - (11.0 - foot - 1.0)).abs() < 1e-9);
        // A block bevelled all round down to its bottom: the bevel runs
        // down to it, and the cut stops the skin above.
        let (top, foot) = (rect(4.0, 4.0, 36.0, 26.0), rect(0.0, 0.0, 40.0, 30.0));
        let mut block = cap(&top, 10.0);
        block.extend(band(&top, 10.0, &foot, 0.0));
        block.extend(cap_down(&foot, 0.0));
        let model = Model::new(&block);
        assert_eq!(bottom(&model, 10.0, 1.5), Some(8.5));
        let bare = bottom(&model, 10.0, 0.0).unwrap();
        assert!(bare <= 10.0 && bare > 9.9, "{bare}");
    }

    #[test]
    fn a_closed_pocket_is_cleared_within_its_walls_and_the_allowance_kept_off_them() {
        let model = Model::new(&plate_with_pocket());
        let at = |allowance: f64, depth: f64| area_at(&model, &clearing(10.0, allowance), depth);
        for depth in [1.0, 2.5, 4.0] {
            let areas = at(0.0, depth);
            assert_eq!(areas.len(), 1);
            assert!(!areas[0].open, "no ring round upright walls");
            assert!((areas[0].region.area() - 20.0 * 14.0).abs() < 1e-6);
        }
        // Drawn in by the allowance all round, the corners left square.
        let areas = at(0.5, 3.5);
        assert_eq!(areas.len(), 1);
        assert!((areas[0].region.area() - 19.0 * 13.0).abs() < 1e-6);
        // Below the floor less the allowance there is nothing.
        assert!(at(0.5, 3.6).is_empty());
        assert!(at(0.0, 4.1).is_empty());
    }

    #[test]
    fn areas_shrink_down_a_drafted_wall_and_a_fillet_each_inside_the_one_above() {
        let model = Model::new(&drafted_pocket());
        let mut levels = Levels::new(&model, clearing(10.0, 0.0));
        let depths = levels.depths(1.0);
        assert!(near(&depths, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]));
        let mut above: Option<Vec<Area>> = None;
        for &depth in &depths {
            let here = levels.area(depth).to_vec();
            assert_eq!(here.len(), 1);
            assert!(!here[0].open);
            // The wall comes in by a third of the depth, less what it takes
            // to rise by LEVEL.
            let inset = (depth - LEVEL) / 3.0;
            let want = (20.0 - 2.0 * inset) * (14.0 - 2.0 * inset);
            assert!((sum(&here) - want).abs() < 1e-5, "at {depth}: {} of {want}", sum(&here));
            if let Some(above) = &above {
                assert!(outside(&here, above) < 1e-6);
                assert!(sum(&here) < sum(above));
            }
            above = Some(here);
        }
        let model = Model::new(&pocket_with_fillet());
        let mut levels = Levels::new(&model, clearing(10.0, 0.0));
        assert!(near(&levels.depths(1.0), &[1.0, 2.0, 3.0, 4.0]));
        let wider = |w: f64, h: f64| (w + 2.0 * LEVEL) * (h + 2.0 * LEVEL);
        for (depth, want) in [
            (1.0, 20.0 * 14.0),
            (2.0, 20.0 * 14.0),
            (3.0, wider(18.0, 12.0)),
            (4.0, wider(16.0, 10.0)),
        ] {
            assert!((sum(levels.area(depth)) - want).abs() < 1e-4, "at {depth}");
        }
    }

    #[test]
    fn a_hill_is_cleared_in_even_levels_down_to_a_skin_above_its_foot() {
        let part = hill(40.0, 24);
        let foot = extent(&part).unwrap().0[2];
        let model = Model::new(&part);
        let mut levels = Levels::new(
            &model,
            Clearing {
                skin: 1.0,
                ..clearing(11.0, 0.0)
            },
        );
        assert!(model.flat_heights().is_empty());
        let depths = levels.depths(1.0);
        let last = 11.0 - foot - 1.0;
        assert!((depths[depths.len() - 1] - last).abs() < 1e-9);
        assert_eq!(depths.len(), (last - 1e-6).ceil() as usize);
        let step = last / depths.len() as f64;
        for (i, depth) in depths.iter().enumerate() {
            assert!((depth - step * (i + 1) as f64).abs() < 1e-9);
        }
        // Going down, less and less, and open to the waste round the foot.
        let mut last_area = f64::INFINITY;
        for &depth in &depths {
            let areas = levels.area(depth);
            assert!(areas.iter().any(|area| area.open), "at {depth}");
            let area = sum(areas);
            assert!(area < last_area, "at {depth}");
            last_area = area;
        }
    }

    #[test]
    fn no_area_has_the_part_above_its_floor() {
        for (part, thickness) in [
            (drafted_pocket(), 10.0),
            (pocket_with_fillet(), 10.0),
            (pocket_with_island(9.0), 10.0),
            (counterbore(true), 10.0),
            (rebate(), 11.0),
            (undercut(), 10.0),
            (hill(40.0, 24), 11.0),
        ] {
            let looked = check_levels(&part, clearing(thickness, 0.0), 0.75);
            assert!(looked > 100, "{looked}");
        }
    }

    #[test]
    fn an_allowance_is_left_above_and_beside_every_area() {
        for (part, thickness) in [
            (drafted_pocket(), 10.0),
            (pocket_with_fillet(), 10.0),
            (pocket_with_island(9.0), 10.0),
            (counterbore(true), 10.0),
            (rebate(), 11.0),
            (undercut(), 10.0),
            (hill(40.0, 24), 11.0),
        ] {
            let looked = check_levels(&part, clearing(thickness, 0.4), 0.75);
            assert!(looked > 100, "{looked}");
        }
    }

    #[test]
    fn a_hole_right_through_is_area_at_every_level_and_the_cut_does_not_go_through() {
        let model = Model::new(&counterbore(true));
        for allowance in [0.0, 0.3] {
            let mut levels = Levels::new(&model, clearing(10.0, allowance));
            let depths = levels.depths(1.0);
            assert!((depths[depths.len() - 1] - (3.0 - allowance)).abs() < 1e-9);
            for depth in depths {
                let areas = levels.area(depth);
                assert_eq!(areas.len(), 1);
                assert!(areas[0].region.contains([0.0, 0.0]), "at {depth}");
                assert!(areas[0].region.holes.is_empty());
                assert!(!areas[0].open);
            }
        }
        // Low down only the way through is left, drawn in from its walls.
        let low = area_at(&model, &clearing(10.0, 0.3), 8.0);
        assert_eq!(low.len(), 1);
        assert!(low[0].region.contains([2.6, 0.0]));
        assert!(!low[0].region.contains([2.8, 0.0]));
    }

    #[test]
    fn a_step_open_to_the_side_runs_into_the_ring_there_and_not_beside_upright_walls() {
        let model = Model::new(&rebate());
        let areas = area_at(&model, &clearing(10.0, 0.0), 4.0);
        assert_eq!(areas.len(), 1);
        assert!(areas[0].open);
        for p in [[35.0, 15.0], [42.9, 15.0], [35.0, -2.9], [35.0, 32.9]] {
            assert!(holds(&areas, p), "{p:?}");
        }
        // Not round the high part, whose outer walls stand upright.
        for p in [[29.0, 15.0], [-1.0, 15.0], [10.0, -1.0], [10.0, 31.0], [43.1, 15.0]] {
            assert!(!holds(&areas, p), "{p:?}");
        }
        // The allowance is kept off the riser and off the high part's
        // corner, and the ring still reaches the margin from the part.
        let kept = area_at(&model, &clearing(10.0, 0.5), 3.5);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].open);
        for p in [[30.6, 15.0], [42.9, 15.0], [35.0, -2.9], [30.6, -1.0]] {
            assert!(holds(&kept, p), "{p:?}");
        }
        for p in [[30.4, 15.0], [29.0, -0.3], [-1.0, 15.0]] {
            assert!(!holds(&kept, p), "{p:?}");
        }
        // Above the part's top the ring goes all round it.
        let over = area_at(&model, &clearing(12.0, 0.0), 1.0);
        assert!(holds(&over, [-1.0, 15.0]) && holds(&over, [20.0, 15.0]));
    }

    #[test]
    fn an_area_asked_again_is_kept_and_is_the_same_whoever_asks_first() {
        let model = Model::new(&drafted_pocket());
        let c = clearing(10.0, 0.2);
        let mut levels = Levels::new(&model, c);
        let first = levels.area(3.0).to_vec();
        assert_eq!(first, area_at(&model, &c, 3.0));
        assert_eq!(levels.area(3.0), &first[..]);
        assert_eq!(levels.kept.len(), 1);
        levels.area(2.5);
        assert_eq!(levels.kept.len(), 2);
        assert!(levels.area(f64::NAN).is_empty());
        assert!(levels.area(f64::INFINITY).is_empty());
        assert_eq!(levels.kept.len(), 2);
        // Two depths a hair apart share what is kept, worked out for the
        // deeper end of the two: the same in either order, and no wider
        // than the area of either.
        let (a, b) = (2.000001, 2.000004);
        let mut one = Levels::new(&model, c);
        let mut other = Levels::new(&model, c);
        let kept = one.area(a).to_vec();
        one.area(b);
        other.area(b);
        assert_eq!(other.area(a), &kept[..]);
        assert_eq!(one.kept.len(), 1);
        assert_eq!(kept, area_at(&model, &c, 2.00001));
        for depth in [a, b, 4.0 / 3.0] {
            let kept = one.area(depth).to_vec();
            assert!(outside(&kept, &area_at(&model, &c, depth)) < 1e-6, "{depth}");
        }
    }

    #[test]
    fn a_floor_at_no_whole_thousandth_keeps_its_area() {
        // The pocket's floor at 6.12345, its level at 4.07655; the top's
        // at 0.07655.
        let part = moved(&plate_with_pocket(), [0.0, 0.0, 0.12345]);
        let model = Model::new(&part);
        let mut levels = Levels::new(&model, clearing(10.2, 0.0));
        let depths = levels.depths(5.0);
        assert!(near(&depths, &[10.2 - 10.12345, 10.2 - 6.12345]), "{depths:?}");
        let floor = levels.area(depths[1]);
        assert_eq!(floor.len(), 1);
        assert!((sum(floor) - 20.0 * 14.0).abs() < 1e-6);
    }

    #[test]
    fn an_allowance_is_held_to_ten_and_one_wider_than_a_feature_leaves_nothing_there() {
        for (allowance, used) in [(1e6, 10.0), (f64::INFINITY, 0.0), (f64::NAN, 0.0), (-1.0, 0.0), (3.0, 3.0)] {
            assert_eq!(clearing(10.0, allowance).allowance(), used, "{allowance}");
        }
        let model = Model::new(&plate_with_pocket());
        // Its pocket at 8 is 10 under a floor at 18, and narrower than 20.
        assert!(area_at(&model, &clearing(20.0, 1e6), 2.0).is_empty());
        // A pocket 5 wide, and an allowance of 3 on either side of it.
        let model = Model::new(&plate_with([34.0, 8.0, 39.0, 22.0]));
        let mut levels = Levels::new(&model, clearing(10.0, 3.0));
        let depths = levels.depths(0.5);
        assert!(!depths.is_empty());
        for depth in depths {
            assert!(levels.area(depth).is_empty(), "at {depth}");
        }
    }

    #[test]
    fn a_part_lifted_off_the_stocks_bottom_is_cleared_to_its_own_floor_and_its_hole_kept() {
        // The counterbore 3 above the stock's bottom, in stock 13 thick.
        let model = Model::new(&moved(&counterbore(true), [0.0, 0.0, 3.0]));
        let mut levels = Levels::new(&model, clearing(13.0, 0.0));
        assert_eq!(levels.bottom(), Some(3.0));
        let depths = levels.depths(1.0);
        assert!(near(&depths, &[1.0, 2.0, 3.0]));
        for depth in depths {
            assert!(holds(levels.area(depth), [0.0, 0.0]), "at {depth}");
        }
        // A skin is measured from the part's bottom, not the stock's.
        assert_eq!(bottom(&model, 13.0, 4.0), Some(3.0));
        assert_eq!(bottom(&model, 13.0, 8.0), Some(2.0));
    }

    #[test]
    fn a_part_whose_top_is_below_the_stocks_is_faced_all_round_above_it() {
        let model = Model::new(&plate_with_pocket());
        let mut levels = Levels::new(&model, clearing(12.0, 0.0));
        let over = levels.area(1.0).to_vec();
        assert!(holds(&over, [-1.0, 15.0]) && holds(&over, [20.0, 15.0]));
        let within = levels.area(3.0);
        assert_eq!(within.len(), 1);
        assert!(!within[0].open && !holds(within, [-1.0, 15.0]));
    }

    #[test]
    fn under_an_overhang_nothing_is_cleared() {
        let model = Model::new(&undercut());
        let mut levels = Levels::new(&model, clearing(10.0, 0.0));
        assert!(near(&levels.depths(2.0), &[1.75, 3.5, 5.25, 7.0]));
        let floor = levels.area(7.0);
        assert!(holds(floor, [35.0, 15.0]));
        assert!(!holds(floor, [25.0, 15.0]), "under the shelf");
    }

    /// A rectangle 300 by 200 fanned from its corner at the origin into
    /// `n` triangles at height `z`, each long and thin.
    fn fan(n: usize, z: f64) -> Vec<Triangle> {
        let edge: Vec<[f64; 2]> = (0..=n / 2)
            .map(|i| [300.0, 200.0 * i as f64 / (n / 2) as f64])
            .chain((1..=n / 2).map(|i| [300.0 - 300.0 * i as f64 / (n / 2) as f64, 200.0]))
            .collect();
        edge.windows(2)
            .map(|pair| [[0.0, 0.0, z], [pair[0][0], pair[0][1], z], [pair[1][0], pair[1][1], z]])
            .collect()
    }

    #[test]
    fn long_thin_triangles_across_a_large_part_are_sorted_into_few_squares() {
        let mut part = fan(3000, 10.0);
        part.extend(inside_out(&fan(3000, 0.0)));
        let started = std::time::Instant::now();
        let squares = Squares::new(&part).unwrap();
        let held: usize = squares.held.iter().map(Vec::len).sum();
        let corner = lowest_seen_corner(&part);
        let took = started.elapsed();
        println!("{} triangles: {held} places in {} squares, {took:?}", part.len(), squares.held.len());
        assert_eq!(corner, Some(10.0));
        // In the squares of the box round each, it would be over two
        // thousand places a triangle.
        assert!(held < 200 * part.len(), "{held}");
        assert!(took.as_secs_f64() < 2.0, "{took:?}");
    }

    /// How long the levels of a fine part take. Not run with the rest:
    /// `cargo test -p inlay-core --release --lib levels::tests::timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing() {
        let part = hill(150.0, 500);
        let start = std::time::Instant::now();
        let model = Model::new(&part);
        let made = start.elapsed();
        let start = std::time::Instant::now();
        let mut levels = Levels::new(
            &model,
            Clearing {
                skin: 1.0,
                ..clearing(11.0, 0.3)
            },
        );
        let set_up = start.elapsed();
        let depths = levels.depths(0.5);
        let start = std::time::Instant::now();
        let mut slowest = std::time::Duration::ZERO;
        for &depth in &depths {
            let one = std::time::Instant::now();
            levels.area(depth);
            slowest = slowest.max(one.elapsed());
        }
        let all = start.elapsed();
        println!(
            "{} triangles: model {made:?}, flat heights and bottom {set_up:?} (bottom at {:?}), {} levels {all:?}, the slowest {slowest:?}",
            part.len(),
            levels.bottom(),
            depths.len(),
        );
    }
}
