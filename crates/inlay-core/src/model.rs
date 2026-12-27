//! A 3D model as the operations see it: triangles, and what they leave at a
//! height when looked at from above.
//!
//! A machine that cuts from above reaches only what can be seen from there.
//! A pocket keeps the tool's edge inside its shape and takes the material above
//! its start as gone, so the shape for a height is not a face of the model:
//! it is everything of the model at or below that height, inside what rises
//! above it, and carried into the waste where nothing closes it. A
//! counterbore's outer floor is then a disc and not a ring, and a pocket open
//! to the side runs out past the edge.
//!
//! Coordinates are mm, Z up. The triangles need not make a closed solid, and
//! nothing here depends on which way round they are wound: what faces up is
//! told by what can be seen from above.

use crate::geom::boolean::{difference, intersection, union};
use crate::geom::offset::{offset, open, total_area};
use crate::geom::{ring_area, Point, Region, Ring};
use crate::toolpath::P3;

pub type Triangle = [P3; 3];

/// The fingerprint of a model's file: the SHA-256 of its bytes as 64 digits
/// of 0 to 9 and a to f. A model is kept and named by it, so that the same
/// file is the same model wherever it is met, and a file that has changed
/// is another.
pub fn fingerprint(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The lowest and the highest corner of the box round triangles, or `None`
/// for none, or for some with a corner that is not a number.
pub fn extent(triangles: &[Triangle]) -> Option<(P3, P3)> {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for point in triangles.iter().flatten() {
        for axis in 0..3 {
            if !point[axis].is_finite() {
                return None;
            }
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    (!triangles.is_empty()).then_some((low, high))
}

/// True for text that a fingerprint can be: 64 digits of 0 to 9 and a to f.
pub fn is_fingerprint(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// Heights closer together than this are one height, mm. It is how far a
/// flat face's corners may lie off its plane, how far apart two faces of one
/// floor may be, and how far above a height the model must rise to count as
/// above it. A model kept in single precision is off by a third of this at
/// most on a part half a metre across, and no cut in material is as fine.
pub const LEVEL: f64 = 1e-4;

/// A triangle stands upright when what it covers from above is less than
/// this part of its own size: it leans by less than a tenth of a millimetre
/// to the metre. A wall's triangles come out of a file leaning that little,
/// and seen from above they are slivers a wall long and a micron wide. A
/// hundred of those lying across one another, as the faces of a part stood
/// on its edge do, take the merging of shapes minutes.
const UPRIGHT: f64 = 1e-4;

/// A piece that covers less than this from above is nothing. mm².
const NOTHING: f64 = 1e-12;

/// The flat faces of a height that cover less than this together are not a
/// floor. mm². It keeps out the odd facet of a curved face that lies level,
/// and no more: the flat end of a finely made dome is larger than a small
/// floor, and only the kind of a face, which triangles do not carry, tells
/// the two apart.
pub(crate) const FLOOR_AREA: f64 = 1e-3;

/// How far past its own edge an area is looked at for a wall, mm. A wall
/// thinner than this is rounding and closes nothing.
const EDGE: f64 = 0.01;

/// An area is open where this much of its edge or more has no wall, mm.
/// Less is a touch: the corner of a pocket that just reaches the model's
/// edge lets no tool out.
const OPENING: f64 = 0.1;

/// The widest margin an area is carried into the waste by, mm: wider than
/// any machine this app writes for.
pub const MOST_MARGIN: f64 = 1000.0;

/// Where the edge `a`-`b` passes through `height`, seen from above. Worked
/// out from the lower end whichever way the edge is run, so that the two
/// triangles that share an edge get the same point to the last bit.
fn crossing(a: P3, b: P3, height: f64) -> Point {
    let (low, high) = if a[2] < b[2] { (a, b) } else { (b, a) };
    let s = (height - low[2]) / (high[2] - low[2]);
    [
        low[0] + s * (high[0] - low[0]),
        low[1] + s * (high[1] - low[1]),
    ]
}

/// True for a triangle that stands upright, or has no size at all.
pub(crate) fn upright(triangle: &Triangle) -> bool {
    let [a, b, c] = triangle;
    let (u, v) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let size = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    normal[2].abs() <= UPRIGHT * size
}

/// The part of a triangle higher than `height`, seen from above, or `None`
/// when none of it is.
fn above(triangle: &Triangle, height: f64) -> Option<Ring> {
    let mut ring: Ring = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
        if a[2] > height {
            ring.push([a[0], a[1]]);
        }
        if (a[2] > height) != (b[2] > height) {
            ring.push(crossing(a, b, height));
        }
    }
    (ring.len() >= 3 && ring_area(&ring).abs() > NOTHING).then_some(ring)
}

/// The lowest and the highest corner of a triangle.
fn span(triangle: &Triangle) -> (f64, f64) {
    triangle
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| {
            (low.min(p[2]), high.max(p[2]))
        })
}

/// A triangle seen from above.
fn seen(triangle: &Triangle) -> Ring {
    triangle.iter().map(|p| [p[0], p[1]]).collect()
}

/// What of `regions` is wider than twice [`EDGE`], with its outline as it
/// was. Narrower is a sliver and no area: the foot of a slope that starts at
/// the height, which is as wide as the slope takes to rise by [`LEVEL`], or
/// what the rounding of a model's numbers leaves between two faces. A model
/// read from a file is full of them wherever a slope meets a floor.
///
/// Opening alone would do it, and round every corner of every area by
/// `EDGE`. So what the opening keeps of an area is grown again by three
/// times `EDGE`, which is more than a square corner loses, and the area is
/// cut to that. What follows from it:
///
/// - A sliver that hangs on an area keeps a stub 0.03 mm long, and a neck
///   that thin and shorter than 0.06 mm still joins what it joins.
/// - A corner sharper than about 30 degrees loses its tip where the tip is
///   narrower than 0.03 mm: 0.02 mm of it at 20 degrees, 0.08 mm at 10. No
///   tool reaches in there.
///
/// Each area is looked at by itself, so that a sliver is not kept for lying
/// beside a wide one.
pub(crate) fn thick(regions: &[Region]) -> Vec<Region> {
    regions
        .iter()
        .flat_map(|region| {
            let kept = offset(&open(std::slice::from_ref(region), EDGE), 3.0 * EDGE);
            intersection(region, &kept)
        })
        .collect()
}

/// One area of a model at a height.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    /// Where a tool's edge may go at the height: the model at or below it,
    /// with what rises above it inside as holes, and the waste it is
    /// carried into.
    pub region: Region,
    /// True when no wall closes the area all round: where it is open it
    /// runs out into the waste beside the model.
    pub open: bool,
}

/// A model, with what does not change from height to height worked out once.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    triangles: Vec<Triangle>,
    /// Those that stand upright, set aside: a part stood on an edge of the
    /// material lies them flat ([`Model::standing`]).
    standing: Vec<Triangle>,
    /// Which of the triangles given stand upright: with it they are had in the order
    /// they came in ([`Model::as_given`]).
    aside: Vec<usize>,
    /// Of a part of a file set in the stock ([`Model::of_a_part`]), its own box.
    own_box: Option<(P3, P3)>,
    outline: Vec<Region>,
    ground: Vec<Region>,
}

impl Model {
    /// Triangles with a corner that is not a number are left out, and so
    /// are those that stand upright: seen from above they are nothing. These
    /// are kept aside ([`Model::standing`]).
    pub fn new(triangles: &[Triangle]) -> Self {
        let finite = || triangles.iter().filter(|t| t.iter().flatten().all(|v| v.is_finite()));
        let aside = finite().enumerate().filter(|(_, t)| upright(t)).map(|(i, _)| i).collect();
        let (standing, triangles): (Vec<Triangle>, Vec<Triangle>) = finite().copied().partition(upright);
        let outline = shadow(&triangles, f64::NEG_INFINITY);
        let filled: Vec<Region> = outline
            .iter()
            .map(|region| Region::new(region.outer.clone()))
            .collect();
        Self {
            triangles,
            standing,
            aside,
            own_box: None,
            outline,
            ground: union(&filled),
        }
    }

    /// A part of a file, its `triangles` set in the stock, whose own box as it stands is
    /// `own_box` ([`crate::project::PlacedModel::own_box`]): what a place in the axes of
    /// its file is found by.
    pub(crate) fn of_a_part(triangles: &[Triangle], own_box: Option<(P3, P3)>) -> Self {
        Self { own_box, ..Self::new(triangles) }
    }

    /// See [`Model::of_a_part`]. None of a model that was not made so.
    pub(crate) fn own_box(&self) -> Option<(P3, P3)> {
        self.own_box
    }

    /// All of the triangles in the order they were given, those that stand upright in
    /// their places: a face of the part's file is a run of these, and of nothing else that
    /// a model keeps. Any with a corner that is not a number is left out, and shifts those
    /// after it: [`crate::project::PlacedModel::place`] gives none of a part with such a one.
    pub(crate) fn as_given(&self) -> Vec<Triangle> {
        let mut standing = self.aside.iter().copied().zip(&self.standing).peekable();
        let mut others = self.triangles.iter();
        let all = 0..self.triangles.len() + self.standing.len();
        all.filter_map(|i| standing.next_if(|(at, _)| *at == i).map(|(_, t)| t).or_else(|| others.next())).copied().collect()
    }

    /// The model's outline from above, with the ways right through it as
    /// holes: what a contour runs along.
    pub fn outline(&self) -> &[Region] {
        &self.outline
    }

    /// The ground the model stands on: its outline from above with the ways
    /// right through it filled.
    ///
    /// A hole through the part is material until it is cut, and lies below any
    /// height. So it belongs to every area round it: a counterbore over a
    /// hole right through is a whole disc, and the cut that makes the hole
    /// may start from the counterbore's floor. Over a wide window that
    /// clears more than is needed. A slot open to the side is not filled:
    /// it is waste like the material beside the model, which an area is carried
    /// into by its margin and no further.
    pub fn footprint(&self) -> &[Region] {
        &self.ground
    }

    /// What rises above `height`, seen from above: the outline of all of
    /// the model that is higher by more than [`LEVEL`]. To leave an
    /// allowance at the walls of an area, take this, grown by the
    /// allowance, away from it.
    pub fn shadow(&self, height: f64) -> Vec<Region> {
        shadow(&self.triangles, height)
    }

    /// What of `regions` lies off the model's ground.
    fn leaving(&self, regions: &[Region]) -> Vec<Region> {
        regions
            .iter()
            .flat_map(|region| difference(region, &self.ground))
            .collect()
    }

    /// The areas of the model at `height`: all of it that lies at or below
    /// the height, each piece inside the walls that rise above it. A pocket
    /// deeper than the height is among them, as wide as it is there.
    ///
    /// Where an area's edge is the model's own, no wall closes it, and it
    /// is carried `margin` mm from that edge into the waste, so that a round
    /// tool kept inside it leaves no material in the corners at the open edge;
    /// `margin` is to be more than the tool's radius. It is not carried
    /// over a wall, nor past one thicker than [`EDGE`], which thinner is
    /// rounding. Areas that meet in the waste are one.
    ///
    /// From the model's top up this is its whole footprint grown by the
    /// margin: what a facing clears. Below its lowest floor only the ways
    /// right through it are left.
    pub fn areas_at(&self, height: f64, margin: f64) -> Vec<Area> {
        self.areas_and_rising(height, margin).0
    }

    /// The areas of [`Model::areas_at`], with what rises above the height
    /// beside them, [`Model::shadow`], which finding the areas works out
    /// anyway. Nothing of either for a height that is not a number.
    pub fn areas_and_rising(&self, height: f64, margin: f64) -> (Vec<Area>, Vec<Region>) {
        if height.is_nan() {
            return (Vec::new(), Vec::new());
        }
        let rising = self.shadow(height);
        let areas = self.areas_beside(&rising, margin);
        (areas, rising)
    }

    /// True when `region` runs out past the model's ground by more than a
    /// touch, as an open area does: [`Area::open`] for a region that is
    /// not one of [`Model::areas_at`] as it came.
    pub fn runs_off(&self, region: &Region) -> bool {
        let past = self.leaving(&offset(std::slice::from_ref(region), EDGE));
        total_area(&past) > EDGE * OPENING
    }

    /// The triangles the model keeps: those given, less any with a corner
    /// that is not a number and those that stand upright.
    pub fn triangles(&self) -> &[Triangle] {
        &self.triangles
    }

    /// The triangles that stand upright, set aside by [`Model::new`]: none
    /// is seen from above, but stood on an edge of the material they lie.
    pub fn standing(&self) -> &[Triangle] {
        &self.standing
    }

    /// The areas of [`Model::areas_at`] at the height `rising` was taken at.
    fn areas_beside(&self, rising: &[Region], margin: f64) -> Vec<Area> {
        let margin = if margin.is_finite() {
            margin.clamp(0.0, MOST_MARGIN)
        } else {
            0.0
        };
        let inside: Vec<Region> = self
            .ground
            .iter()
            .flat_map(|region| difference(region, rising))
            .collect();
        let inside = thick(&inside);
        if inside.is_empty() {
            return Vec::new();
        }
        // Growing the areas a hair shows where they are open: there the
        // growth leaves the ground. The waste is then grown from those
        // strips alone. Grown from the whole area, it would come out past a
        // wall thinner than the margin and run along its far side.
        let openings: Vec<Region> = self
            .leaving(&offset(&inside, EDGE))
            .into_iter()
            .filter(|strip| strip.area() > EDGE * OPENING)
            .collect();
        // Cut to the ground's edge, the waste meets the areas edge to edge,
        // and once the model is turned the rounding of the merging can leave
        // a hair between the two that keeps the waste a piece of its own. So
        // it is grown back over the edge by EDGE, which no hair is as wide
        // as, but neither further out nor over what rises above the height:
        // it overlaps the areas it meets, and a wall thinner than EDGE, which
        // is rounding and closes nothing.
        let waste = if margin > EDGE {
            let grown = offset(&openings, margin - EDGE);
            offset(&self.leaving(&grown), EDGE)
                .iter()
                .flat_map(|piece| intersection(piece, &grown))
                .flat_map(|piece| difference(&piece, rising))
                .collect()
        } else {
            Vec::new()
        };
        let mut pieces = inside;
        pieces.extend(waste);
        union(&pieces)
            .into_iter()
            .map(|region| Area {
                open: self.runs_off(&region),
                region,
            })
            .collect()
    }

    /// The flat faces of the model at `height` that can be seen from above:
    /// its floors there. An underside has the model above it and a floor
    /// under a shelf has the shelf, so neither is among them. Nor is what
    /// is too narrow to be an area.
    pub fn floors_at(&self, height: f64) -> Vec<Region> {
        let level: Vec<Region> = self
            .triangles
            .iter()
            .filter(|triangle| {
                let (low, high) = span(triangle);
                high - low <= LEVEL && (high - height).abs() <= LEVEL
            })
            .map(|triangle| Region::new(seen(triangle)))
            .collect();
        let rising = self.shadow(height);
        let floors: Vec<Region> = union(&level)
            .iter()
            .flat_map(|region| difference(region, &rising))
            .collect();
        thick(&floors)
    }

    /// The heights at which the model has a floor: a flat face that can be
    /// seen from above. Lowest first. Each is the height of the floor's
    /// highest corner, so that all of the floor counts as at it.
    pub fn flat_heights(&self) -> Vec<f64> {
        self.flat_floors()
            .into_iter()
            .map(|(height, _)| height)
            .collect()
    }

    /// The heights of [`Model::flat_heights`], each with its floors as
    /// [`Model::floors_at`] gives them, which finding the heights works out
    /// anyway.
    pub fn flat_floors(&self) -> Vec<(f64, Vec<Region>)> {
        let mut level: Vec<(f64, f64)> = self
            .triangles
            .iter()
            .filter_map(|triangle| {
                let (low, high) = span(triangle);
                let covers = ring_area(&seen(triangle)).abs();
                (high - low <= LEVEL).then_some((high, covers))
            })
            .collect();
        // From the top down, so that a floor's height is its highest corner.
        level.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut heights: Vec<(f64, f64)> = Vec::new();
        for (high, covers) in level {
            match heights.last_mut() {
                Some((top, total)) if *top - high <= LEVEL => *total += covers,
                _ => heights.push((high, covers)),
            }
        }
        heights
            .into_iter()
            .rev()
            .filter(|&(_, covers)| covers >= FLOOR_AREA)
            .map(|(height, _)| (height, self.floors_at(height)))
            .filter(|(_, floors)| total_area(floors) >= FLOOR_AREA)
            .collect()
    }
}

/// What of `triangles` rises above `height` by more than [`LEVEL`], seen
/// from above.
///
/// Every triangle counts whichever way it faces. The highest point of a
/// solid over any spot is on its surface, so the surface's shadow is the
/// solid's; and an underside's triangles, which run the other way round seen
/// from above, must not be taken to cancel the top's.
fn shadow(triangles: &[Triangle], height: f64) -> Vec<Region> {
    let pieces: Vec<Region> = triangles
        .iter()
        .filter_map(|triangle| above(triangle, height + LEVEL))
        .map(Region::new)
        .collect();
    union(&pieces)
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! Parts made of triangles by hand, as a reader of a CAD file would give
    //! them: the faces of a solid, wound to face outwards.

    use super::Triangle;
    use crate::geom::fixtures::{circle, rect};
    use crate::geom::Point;

    /// The strip between two rings of as many points, `a` at height `za`
    /// and `b` at `zb`: a flat frame between an outer ring and an inner one,
    /// a wall between a ring and itself lower down, or a slope.
    pub fn band(a: &[Point], za: f64, b: &[Point], zb: f64) -> Vec<Triangle> {
        assert_eq!(a.len(), b.len());
        let n = a.len();
        let at = |p: Point, z: f64| [p[0], p[1], z];
        (0..n)
            .flat_map(|i| {
                let j = (i + 1) % n;
                [
                    [at(a[i], za), at(a[j], za), at(b[j], zb)],
                    [at(a[i], za), at(b[j], zb), at(b[i], zb)],
                ]
            })
            .collect()
    }

    /// A convex ring filled at height `z`, facing up.
    pub fn cap(ring: &[Point], z: f64) -> Vec<Triangle> {
        (1..ring.len() - 1)
            .map(|i| {
                [
                    [ring[0][0], ring[0][1], z],
                    [ring[i][0], ring[i][1], z],
                    [ring[i + 1][0], ring[i + 1][1], z],
                ]
            })
            .collect()
    }

    /// A convex ring filled at height `z`, facing down.
    pub fn cap_down(ring: &[Point], z: f64) -> Vec<Triangle> {
        cap(ring, z)
            .into_iter()
            .map(|[a, b, c]| [a, c, b])
            .collect()
    }

    /// A part with every triangle wound the other way round: inside out.
    pub fn inside_out(part: &[Triangle]) -> Vec<Triangle> {
        part.iter().map(|&[a, b, c]| [a, c, b]).collect()
    }

    /// A part moved by `by`.
    pub fn moved(part: &[Triangle], by: [f64; 3]) -> Vec<Triangle> {
        part.iter()
            .map(|t| t.map(|p| [p[0] + by[0], p[1] + by[1], p[2] + by[2]]))
            .collect()
    }

    pub const PLATE: [f64; 4] = [0.0, 0.0, 40.0, 30.0];
    pub const POCKET: [f64; 4] = [10.0, 8.0, 30.0, 22.0];

    fn ring([x0, y0, x1, y1]: [f64; 4]) -> Vec<Point> {
        rect(x0, y0, x1, y1)
    }

    /// The sides and the underside of a plate 10 thick.
    pub fn plate_below(plate: &[Point]) -> Vec<Triangle> {
        let mut part = band(plate, 10.0, plate, 0.0);
        part.extend(cap_down(plate, 0.0));
        part
    }

    /// A plate 40 by 30 by 10 with a pocket in its top, its floor at
    /// height 6.
    pub fn plate_with(pocket: [f64; 4]) -> Vec<Triangle> {
        let (plate, pocket) = (ring(PLATE), ring(pocket));
        let mut part = plate_below(&plate);
        part.extend(band(&plate, 10.0, &pocket, 10.0));
        part.extend(band(&pocket, 10.0, &pocket, 6.0));
        part.extend(cap(&pocket, 6.0));
        part
    }

    /// A plate 40 by 30 by 10 with a pocket 20 by 14 in the middle of its
    /// top, its floor at height 6.
    pub fn plate_with_pocket() -> Vec<Triangle> {
        plate_with(POCKET)
    }

    /// A block 40 by 30 by 10, sharp but for its top edge along y = 0,
    /// bevelled 1.5 wide at 45° from end to end: a bevel along part of its
    /// rim.
    pub fn block_bevelled_along_one_side() -> Vec<Triangle> {
        let q = |x: f64, y: f64, z: f64| [x, y, z];
        let quad = |a, b, c, d| vec![[a, b, c], [a, c, d]];
        let mut t: Vec<Triangle> = Vec::new();
        t.extend(cap(&[[0.0, 1.5], [40.0, 1.5], [40.0, 30.0], [0.0, 30.0]], 10.0));
        t.extend(quad(q(0.0, 0.0, 8.5), q(40.0, 0.0, 8.5), q(40.0, 1.5, 10.0), q(0.0, 1.5, 10.0)));
        t.extend(quad(q(0.0, 0.0, 0.0), q(40.0, 0.0, 0.0), q(40.0, 0.0, 8.5), q(0.0, 0.0, 8.5)));
        t.extend(quad(q(40.0, 30.0, 0.0), q(0.0, 30.0, 0.0), q(0.0, 30.0, 10.0), q(40.0, 30.0, 10.0)));
        for (x, flip) in [(0.0, true), (40.0, false)] {
            let mut ring = vec![q(x, 0.0, 0.0), q(x, 30.0, 0.0), q(x, 30.0, 10.0), q(x, 1.5, 10.0), q(x, 0.0, 8.5)];
            if flip {
                ring[1..].reverse();
            }
            t.extend((1..ring.len() - 1).map(|i| [ring[0], ring[i], ring[i + 1]]));
        }
        t.extend(cap_down(&[[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]], 0.0));
        t
    }

    /// A block 40 by 30 by 10, sharp but for its top edge along y = 0 from
    /// x = `x0` to `x1`, bevelled `drop` down at `angle` degrees off upright,
    /// as wide as they give. Its triangles a face after another, each face's
    /// in one plane, as [`crate::edges::plane_faces`] reads them.
    pub fn block_bevelled_along(x0: f64, x1: f64, drop: f64, angle: f64) -> Vec<Triangle> {
        let w = drop * angle.to_radians().tan();
        let (z, low) = (10.0, 10.0 - drop);
        let q = |x: f64, y: f64, z: f64| [x, y, z];
        let quad = |a, b, c, d| vec![[a, b, c], [a, c, d]];
        let mut t: Vec<Triangle> = cap(&[[0.0, w], [40.0, w], [40.0, 30.0], [0.0, 30.0]], z);
        for (a, b) in [(0.0, x0), (x1, 40.0)].into_iter().filter(|(a, b)| b > a) {
            t.extend(cap(&[[a, 0.0], [b, 0.0], [b, w], [a, w]], z));
        }
        t.extend(quad(q(x0, 0.0, low), q(x1, 0.0, low), q(x1, w, z), q(x0, w, z)));
        if x0 > 0.0 {
            t.push([q(x0, 0.0, low), q(x0, w, z), q(x0, 0.0, z)]);
        }
        if x1 < 40.0 {
            t.push([q(x1, 0.0, low), q(x1, 0.0, z), q(x1, w, z)]);
        }
        t.extend(quad(q(0.0, 0.0, 0.0), q(40.0, 0.0, 0.0), q(40.0, 0.0, low), q(0.0, 0.0, low)));
        for (a, b) in [(0.0, x0), (x1, 40.0)].into_iter().filter(|(a, b)| b > a) {
            t.extend(quad(q(a, 0.0, low), q(b, 0.0, low), q(b, 0.0, z), q(a, 0.0, z)));
        }
        for (x, flip) in [(0.0, true), (40.0, false)] {
            let cut = x0 <= x && x <= x1;
            let mut pts = vec![q(x, 0.0, 0.0), q(x, 30.0, 0.0), q(x, 30.0, z)];
            if cut {
                pts.extend([q(x, w, z), q(x, 0.0, low)]);
            } else {
                pts.push(q(x, 0.0, z));
            }
            if flip {
                pts[1..].reverse();
            }
            t.extend((1..pts.len() - 1).map(|i| [pts[0], pts[i], pts[i + 1]]));
        }
        t.extend(quad(q(0.0, 30.0, 0.0), q(0.0, 30.0, z), q(40.0, 30.0, z), q(40.0, 30.0, 0.0)));
        t.extend(cap_down(&[[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]], 0.0));
        t
    }

    /// A plate 50 by 46, `low` thick, with a pad 40 by 30 standing on it at
    /// 5, 8 up to height 3, the pad's edge along y = 8 bevelled `drop` down
    /// at `angle` degrees off upright from x = 15 to 35: a bevel along part
    /// of the rim of a pad, outside, with the plate lower beyond its foot.
    /// The pad is [`block_bevelled_along`] squashed to its height, so its
    /// faces are flat each as that one's are.
    pub fn pad_bevelled_along(low: f64, drop: f64, angle: f64) -> Vec<Triangle> {
        assert!(low + drop < 3.0);
        // Squashed by `k`, a bevel `drop / k` down at the angle whose
        // tangent is `w * k` is `drop` down and `w` wide.
        let k = (3.0 - low) / 10.0;
        let w = drop * angle.to_radians().tan();
        let mut pad = block_bevelled_along(10.0, 30.0, drop / k, (w * k).atan().to_degrees());
        // Its underside, the last two triangles, sits on the plate.
        pad.truncate(pad.len() - 2);
        let mut part: Vec<Triangle> = pad.iter().map(|t| t.map(|p| [p[0] + 5.0, p[1] + 8.0, low + p[2] * k])).collect();
        let plate = rect(0.0, 0.0, 50.0, 46.0);
        part.extend(band(&plate, low, &rect(5.0, 8.0, 45.0, 38.0), low));
        part.extend(band(&plate, low, &plate, 0.0));
        part.extend(cap_down(&plate, 0.0));
        part
    }

    /// A part turned upside down within its own height `thick`: what was at
    /// height z is at `thick - z`, its triangles wound to face out still.
    pub fn upside_down(part: &[Triangle], thick: f64) -> Vec<Triangle> {
        part.iter().map(|t| [t[0], t[2], t[1]].map(|p| [p[0], p[1], thick - p[2]])).collect()
    }

    /// As [`plate_with_pocket`], with a boss 6 by 6 standing on the
    /// pocket's floor up to height `top`.
    pub fn pocket_with_island(top: f64) -> Vec<Triangle> {
        let (plate, pocket) = (ring(PLATE), ring(POCKET));
        let island = rect(17.0, 12.0, 23.0, 18.0);
        let mut part = plate_below(&plate);
        part.extend(band(&plate, 10.0, &pocket, 10.0));
        part.extend(band(&pocket, 10.0, &pocket, 6.0));
        part.extend(band(&pocket, 6.0, &island, 6.0));
        part.extend(band(&island, top, &island, 6.0));
        part.extend(cap(&island, top));
        part
    }

    /// As [`plate_with_pocket`], with the floor's edge broken: the walls
    /// end at height 8, and a slope 2 wide runs from there down to the
    /// floor, as the one facet of a fillet of radius 2 would.
    pub fn pocket_with_fillet() -> Vec<Triangle> {
        let (plate, pocket) = (ring(PLATE), ring(POCKET));
        let floor = rect(12.0, 10.0, 28.0, 20.0);
        let mut part = plate_below(&plate);
        part.extend(band(&plate, 10.0, &pocket, 10.0));
        part.extend(band(&pocket, 10.0, &pocket, 8.0));
        part.extend(band(&pocket, 8.0, &floor, 6.0));
        part.extend(cap(&floor, 6.0));
        part
    }

    /// As [`plate_with_pocket`], with the pocket's walls drafted: from its
    /// rim, 20 by 14 at height 10, they lean in by 2 all round down to a
    /// floor 16 by 10 at height 4, a third of a millimetre for every
    /// millimetre down.
    pub fn drafted_pocket() -> Vec<Triangle> {
        let (plate, pocket) = (ring(PLATE), ring(POCKET));
        let floor = rect(12.0, 10.0, 28.0, 20.0);
        let mut part = plate_below(&plate);
        part.extend(band(&plate, 10.0, &pocket, 10.0));
        part.extend(band(&pocket, 10.0, &floor, 4.0));
        part.extend(cap(&floor, 4.0));
        part
    }

    /// A round plate of radius 20, 10 thick, with a counterbore of radius 6
    /// down to height 7 and a hole of radius 3 in its middle: down to
    /// height 2, or right through.
    pub fn counterbore(through: bool) -> Vec<Triangle> {
        let n = 64;
        let (plate, wide, narrow) = (
            circle(0.0, 0.0, 20.0, n),
            circle(0.0, 0.0, 6.0, n),
            circle(0.0, 0.0, 3.0, n),
        );
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &wide, 10.0));
        part.extend(band(&wide, 10.0, &wide, 7.0));
        part.extend(band(&wide, 7.0, &narrow, 7.0));
        if through {
            part.extend(band(&narrow, 7.0, &narrow, 0.0));
            part.extend(inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        } else {
            part.extend(band(&narrow, 7.0, &narrow, 2.0));
            part.extend(cap(&narrow, 2.0));
            part.extend(cap_down(&plate, 0.0));
        }
        part
    }

    /// A plate 40 by 30 by 10 with a step along one side: from x = 30 on
    /// its top is at height 6, open to three sides.
    pub fn rebate() -> Vec<Triangle> {
        let (high, low) = (rect(0.0, 0.0, 30.0, 30.0), rect(30.0, 0.0, 40.0, 30.0));
        let riser = [[30.0, 0.0], [30.0, 30.0]];
        let mut part = plate_below(&ring(PLATE));
        part.extend(cap(&high, 10.0));
        part.extend(cap(&low, 6.0));
        part.extend(band(&riser, 10.0, &riser, 6.0));
        part
    }

    /// A block 40 by 30 by 10 with a slot cut in from one side under its
    /// top: a floor at height 3 from x = 20 on, of which the stretch up to
    /// x = 30 lies under a shelf whose underside is at height 6.
    pub fn undercut() -> Vec<Triangle> {
        let mut part = band(&ring(PLATE), 3.0, &ring(PLATE), 0.0);
        part.extend(cap_down(&ring(PLATE), 0.0));
        part.extend(cap(&rect(0.0, 0.0, 30.0, 30.0), 10.0));
        part.extend(cap(&rect(20.0, 0.0, 40.0, 30.0), 3.0));
        part.extend(cap_down(&rect(20.0, 0.0, 30.0, 30.0), 6.0));
        part
    }

    /// A block 40 by 30, 10 high up to x = 30, with a slot cut in under
    /// a shelf from x = 20 to 30 between heights 4 and 6, whose floor
    /// slopes from 4 at x = 20 down to 2 at x = 40: seen from above only
    /// past the shelf, from x = 30. Its side seen along y, (x, z): made
    /// by extruding it over y from 0 to 30. `split` puts a corner in the
    /// sloped floor at the shelf's edge, x = 30; without, the floor's
    /// two triangles each run under the shelf and out past it.
    pub fn slot_under_a_shelf(split: bool) -> Vec<Triangle> {
        let side: Vec<[f64; 2]> = if split {
            vec![[0.0, 0.0], [40.0, 0.0], [40.0, 2.0], [30.0, 3.0], [20.0, 4.0], [20.0, 6.0], [30.0, 6.0], [30.0, 10.0], [0.0, 10.0]]
        } else {
            vec![[0.0, 0.0], [40.0, 0.0], [40.0, 2.0], [20.0, 4.0], [20.0, 6.0], [30.0, 6.0], [30.0, 10.0], [0.0, 10.0]]
        };
        let caps: Vec<[usize; 3]> = if split {
            vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5], [0, 5, 8], [5, 6, 7], [5, 7, 8]]
        } else {
            vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 7], [4, 5, 6], [4, 6, 7]]
        };
        // A triangle turned to face `out`.
        let facing = |t: Triangle, out: [f64; 3]| -> Triangle {
            let (a, b) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
            let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            if n[0] * out[0] + n[1] * out[1] + n[2] * out[2] >= 0.0 { t } else { [t[0], t[2], t[1]] }
        };
        let at = |q: [f64; 2], y: f64| [q[0], y, q[1]];
        let mut part = Vec::new();
        for [i, j, k] in caps {
            for (y, out) in [(0.0, [0.0, -1.0, 0.0]), (30.0, [0.0, 1.0, 0.0])] {
                part.push(facing([at(side[i], y), at(side[j], y), at(side[k], y)], out));
            }
        }
        // The side is wound anticlockwise in (x, z): out is to the right
        // of each edge.
        for i in 0..side.len() {
            let (p, q) = (side[i], side[(i + 1) % side.len()]);
            let out = [q[1] - p[1], 0.0, -(q[0] - p[0])];
            part.push(facing([at(p, 0.0), at(q, 0.0), at(q, 30.0)], out));
            part.push(facing([at(p, 0.0), at(q, 30.0), at(p, 30.0)], out));
        }
        part
    }

    /// The top of a plate 40 by 30 at height 10 and a floor at height 6,
    /// from rectangles: all that the areas of a part with upright walls
    /// need. `top` are the pieces of the top, `floor` those of the floor.
    pub fn stepped(top: &[[f64; 4]], floor: &[[f64; 4]]) -> Vec<Triangle> {
        let mut part = Vec::new();
        for &piece in top {
            part.extend(cap(&ring(piece), 10.0));
        }
        for &piece in floor {
            part.extend(cap(&ring(piece), 6.0));
        }
        part
    }

    /// A hill on a square of `side` mm, of `cells` squares along each edge:
    /// twice as many triangles as squares, none of them level.
    pub fn hill(side: f64, cells: usize) -> Vec<Triangle> {
        let step = side / cells as f64;
        let at = |i: usize, j: usize| {
            let (x, y) = (i as f64 * step, j as f64 * step);
            let (dx, dy) = (x - side / 2.0, y - side / 2.0);
            let z = 5.0
                + 5.0 * (-(dx * dx + dy * dy) / (side * side / 12.0)).exp()
                + 0.2 * (x * 0.9).sin() * (y * 0.7).cos();
            [x, y, z]
        };
        (0..cells)
            .flat_map(|j| (0..cells).map(move |i| (i, j)))
            .flat_map(|(i, j)| {
                [
                    [at(i, j), at(i + 1, j), at(i + 1, j + 1)],
                    [at(i, j), at(i + 1, j + 1), at(i, j + 1)],
                ]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::geom::fixtures::rect;

    const MARGIN: f64 = 3.0;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-4
    }

    /// The area of a circle of `n` straight sides.
    fn sided(radius: f64, n: usize) -> f64 {
        n as f64 / 2.0 * radius * radius * (std::f64::consts::TAU / n as f64).sin()
    }

    fn areas(part: &[Triangle], height: f64, margin: f64) -> Vec<Area> {
        Model::new(part).areas_at(height, margin)
    }

    fn sum(areas: &[Area]) -> f64 {
        areas.iter().map(|area| area.region.area()).sum()
    }

    #[test]
    fn a_fingerprint_is_the_sha_256_of_the_bytes() {
        // The standard's own examples.
        assert_eq!(
            fingerprint(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            fingerprint(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // One byte's difference is another model.
        assert_ne!(
            fingerprint(b"ISO-10303-21;"),
            fingerprint(b"ISO-10303-21; ")
        );
        assert!(is_fingerprint(&fingerprint(b"anything")));
    }

    #[test]
    fn the_box_round_triangles_is_told_and_none_for_none() {
        let part = plate_with_pocket();
        assert_eq!(extent(&part), Some(([0.0; 3], [40.0, 30.0, 10.0])));
        assert_eq!(extent(&[]), None);
        assert_eq!(extent(&[[[0.0, f64::NAN, 0.0]; 3]]), None);
    }

    #[test]
    fn what_is_no_fingerprint_is_told() {
        let good = "0123456789abcdef".repeat(4);
        assert!(is_fingerprint(&good));
        assert!(!is_fingerprint(&good[1..]));
        assert!(!is_fingerprint(&format!("{good}0")));
        assert!(!is_fingerprint(&good.to_uppercase()));
        assert!(!is_fingerprint(&good.replace('0', "g")));
        assert!(!is_fingerprint(""));
    }

    #[test]
    fn a_triangle_is_cut_at_a_height_whatever_lies_above_at_and_below_it() {
        let covers = |z: [f64; 3], height: f64| {
            let triangle = [[0.0, 0.0, z[0]], [4.0, 0.0, z[1]], [0.0, 4.0, z[2]]];
            above(&triangle, height).map_or(0.0, |ring| ring_area(&ring).abs())
        };
        // All above, all below, and all at the height, which is not above it.
        assert!(close(covers([2.0, 2.0, 2.0], 1.0), 8.0));
        assert_eq!(covers([0.0, 0.5, 0.9], 1.0), 0.0);
        assert_eq!(covers([1.0, 1.0, 1.0], 1.0), 0.0);
        // One corner above: the tip, a quarter of the triangle halfway up.
        assert!(close(covers([0.0, 0.0, 2.0], 1.0), 2.0));
        // Two above: all but the tip below.
        assert!(close(covers([2.0, 2.0, 0.0], 1.0), 6.0));
        // A corner at the height counts as not above: with the other two
        // above it is the whole triangle, with one above and one below a part.
        assert!(close(covers([1.0, 2.0, 2.0], 1.0), 8.0));
        assert!(close(covers([1.0, 2.0, 0.0], 1.0), 4.0));
        // Two at the height and one below: nothing.
        assert_eq!(covers([1.0, 1.0, 0.0], 1.0), 0.0);
        // Upright: nothing to see from above.
        let wall = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 5.0]];
        assert!(above(&wall, 1.0).is_none());
    }

    #[test]
    fn two_triangles_get_the_same_point_where_their_shared_edge_is_cut() {
        let (a, b) = ([0.3, 0.7, 0.1], [4.1, 2.9, 3.3]);
        assert_eq!(crossing(a, b, 1.7), crossing(b, a, 1.7));
    }

    #[test]
    fn a_pocket_is_one_closed_area_at_its_floor_and_at_any_height_up_to_its_rim() {
        let part = plate_with_pocket();
        for height in [6.0, 6.5, 8.0, 9.999] {
            let areas = areas(&part, height, MARGIN);
            assert_eq!(areas.len(), 1, "at {height}");
            assert!(!areas[0].open);
            assert!(areas[0].region.holes.is_empty());
            assert!(close(areas[0].region.area(), 20.0 * 14.0), "at {height}");
        }
    }

    #[test]
    fn below_a_floor_there_is_no_area() {
        let part = plate_with_pocket();
        assert!(areas(&part, 5.9, MARGIN).is_empty());
        assert!(areas(&part, -1.0, MARGIN).is_empty());
        assert!(areas(&part, f64::NEG_INFINITY, MARGIN).is_empty());
    }

    #[test]
    fn from_the_top_up_the_area_is_the_whole_footprint_grown_into_the_waste() {
        let part = plate_with_pocket();
        for height in [10.0, 12.0, f64::INFINITY] {
            let areas = areas(&part, height, MARGIN);
            assert_eq!(areas.len(), 1);
            assert!(areas[0].open);
            assert!(areas[0].region.holes.is_empty());
            // A rectangle grown with round corners, the rounds in straight pieces.
            let grown = 40.0 * 30.0 + 2.0 * (40.0 + 30.0) * MARGIN;
            let corners = std::f64::consts::PI * MARGIN * MARGIN;
            let area = areas[0].region.area();
            assert!(
                area > grown + corners * 0.99 && area <= grown + corners + 1e-6,
                "{area}"
            );
            assert!(areas[0].region.contains([-MARGIN + 0.05, 15.0]));
            assert!(!areas[0].region.contains([-MARGIN - 0.05, 15.0]));
        }
    }

    #[test]
    fn a_floor_whose_corners_are_a_little_off_its_height_is_all_at_it() {
        // The floor's corners as a model in single precision gives them
        // after it was turned: each a little off, none the same.
        let (plate, pocket) = (rect(0.0, 0.0, 40.0, 30.0), rect(10.0, 8.0, 30.0, 22.0));
        let mut part = plate_below(&plate);
        part.extend(band(&plate, 10.0, &pocket, 10.0));
        part.extend(band(&pocket, 10.0, &pocket, 6.0));
        let off = [0.0, 2.2e-5, -1.5e-5, 3.0e-5, -3.0e-5];
        let corner = |i: usize| {
            let p = [pocket[0], pocket[1], pocket[2], pocket[3], [20.0, 15.0]][i];
            [p[0], p[1], 6.0 + off[i]]
        };
        for i in 0..4 {
            part.push([corner(i), corner((i + 1) % 4), corner(4)]);
        }
        let model = Model::new(&part);
        let heights = model.flat_heights();
        assert_eq!(heights.len(), 2, "{heights:?}");
        assert!((heights[0] - 6.0).abs() <= LEVEL && heights[1] == 10.0);
        // At the height it gives, and at the height the drawing says.
        for height in [heights[0], 6.0] {
            let areas = model.areas_at(height, MARGIN);
            assert_eq!(areas.len(), 1);
            assert!(close(areas[0].region.area(), 20.0 * 14.0), "at {height}");
            assert!(close(total_area(&model.floors_at(height)), 20.0 * 14.0));
        }
    }

    #[test]
    fn the_underside_of_a_solid_does_not_cancel_its_top() {
        let model = Model::new(&plate_with_pocket());
        assert_eq!(model.outline().len(), 1);
        assert!(close(model.outline()[0].area(), 40.0 * 30.0));
        // Above the pocket's floor all but the pocket rises.
        assert!(close(
            total_area(&model.shadow(6.0)),
            40.0 * 30.0 - 20.0 * 14.0
        ));
    }

    #[test]
    fn a_model_wound_inside_out_or_mixed_gives_the_same() {
        for part in [plate_with_pocket(), pocket_with_island(9.0), undercut()] {
            let right = Model::new(&part);
            let mut mixed = part.clone();
            for triangle in mixed.iter_mut().step_by(2) {
                triangle.swap(1, 2);
            }
            for other in [inside_out(&part), mixed] {
                let other = Model::new(&other);
                assert_eq!(other.flat_heights(), right.flat_heights());
                for height in right.flat_heights() {
                    let (a, b) = (
                        right.areas_at(height, MARGIN),
                        other.areas_at(height, MARGIN),
                    );
                    assert_eq!(a.len(), b.len());
                    assert!(close(sum(&a), sum(&b)), "at {height}");
                    assert!(close(
                        total_area(&right.floors_at(height)),
                        total_area(&other.floors_at(height))
                    ));
                }
            }
        }
    }

    #[test]
    fn a_counterbores_outer_floor_is_a_disc_not_a_ring() {
        for through in [false, true] {
            let outer = areas(&counterbore(through), 7.0, MARGIN);
            assert_eq!(outer.len(), 1, "through: {through}");
            assert!(!outer[0].open);
            assert!(outer[0].region.holes.is_empty(), "the middle is part of it");
            assert!(
                close(outer[0].region.area(), sided(6.0, 64)),
                "through: {through}"
            );
        }
        // The floor itself is the ring.
        let floor = Model::new(&counterbore(false)).floors_at(7.0);
        assert!(close(total_area(&floor), sided(6.0, 64) - sided(3.0, 64)));
    }

    #[test]
    fn a_blind_hole_in_a_counterbore_is_an_area_of_its_own_at_its_floor() {
        let inner = areas(&counterbore(false), 2.0, MARGIN);
        assert_eq!(inner.len(), 1);
        assert!(close(inner[0].region.area(), sided(3.0, 64)));
        assert!(!inner[0].open);
    }

    #[test]
    fn a_hole_right_through_is_in_the_outline_and_not_in_the_footprint() {
        let model = Model::new(&counterbore(true));
        assert_eq!(model.outline().len(), 1);
        assert_eq!(model.outline()[0].holes.len(), 1);
        assert!(close(
            model.outline()[0].area(),
            sided(20.0, 64) - sided(3.0, 64)
        ));
        assert!(model.footprint()[0].holes.is_empty());
        assert!(close(model.footprint()[0].area(), sided(20.0, 64)));
        // Low down, and below the part, the way through is all that is left.
        for height in [1.0, -5.0] {
            let low = model.areas_at(height, MARGIN);
            assert_eq!(low.len(), 1);
            assert!(close(low[0].region.area(), sided(3.0, 64)));
            assert!(!low[0].open);
        }
    }

    #[test]
    fn a_slot_through_the_part_is_floor_when_closed_and_waste_when_open_to_the_side() {
        // A slot 6 wide through the plate, closed at x = 38 or open at x = 40.
        let around = [
            [0.0, 0.0, 30.0, 30.0],
            [30.0, 0.0, 40.0, 12.0],
            [30.0, 18.0, 40.0, 30.0],
        ];
        let open = Model::new(&stepped(&around, &[]));
        let mut closed = around.to_vec();
        closed.push([38.0, 12.0, 40.0, 18.0]);
        let closed = Model::new(&stepped(&closed, &[]));
        let middle = [34.0, 15.0];
        // Closed, it lies below any height: it is in the top's area whatever
        // the margin.
        assert!(closed.areas_at(10.0, 0.0)[0].region.contains(middle));
        // Open, it is waste: the top's area runs into it by the margin from
        // either side, and no further.
        assert!(!open.areas_at(10.0, 0.0)[0].region.contains(middle));
        assert!(!open.areas_at(10.0, 2.0)[0].region.contains(middle));
        assert!(open.areas_at(10.0, 2.0)[0].region.contains([34.0, 13.0]));
        assert!(open.areas_at(10.0, 3.1)[0].region.contains(middle));
    }

    #[test]
    fn an_island_is_a_hole_in_the_area_until_the_height_reaches_its_top() {
        let part = pocket_with_island(9.0);
        let floor = areas(&part, 6.0, MARGIN);
        assert_eq!(floor.len(), 1);
        assert_eq!(floor[0].region.holes.len(), 1);
        assert!(close(floor[0].region.area(), 20.0 * 14.0 - 6.0 * 6.0));
        assert!(!floor[0].region.contains([20.0, 15.0]));
        let over = areas(&part, 9.0, MARGIN);
        assert_eq!(over.len(), 1);
        assert!(over[0].region.holes.is_empty());
        assert!(close(over[0].region.area(), 20.0 * 14.0));
    }

    #[test]
    fn a_floors_fillet_is_not_in_the_floors_area_but_in_the_one_at_its_top() {
        let part = pocket_with_fillet();
        // A slope is cut where it has risen by LEVEL, which on this one is
        // as far out again: the area is that much wider all round.
        let wider = |width: f64, height: f64| (width + 2.0 * LEVEL) * (height + 2.0 * LEVEL);
        let floor = areas(&part, 6.0, MARGIN);
        assert_eq!(floor.len(), 1);
        assert!(close(floor[0].region.area(), wider(16.0, 10.0)));
        let top = areas(&part, 8.0, MARGIN);
        assert!(close(top[0].region.area(), 20.0 * 14.0));
        // Halfway up the slope, halfway out.
        let half = areas(&part, 7.0, MARGIN);
        assert!(close(half[0].region.area(), wider(18.0, 12.0)));
        // The floor itself is the flat face and no more.
        assert!(close(
            total_area(&Model::new(&part).floors_at(6.0)),
            16.0 * 10.0
        ));
    }

    #[test]
    fn a_wall_a_hair_off_upright_is_still_a_wall() {
        let (plate, pocket) = (rect(0.0, 0.0, 40.0, 30.0), rect(10.0, 8.0, 30.0, 22.0));
        let foot = rect(10.0 + 1e-7, 8.0 - 1e-7, 30.0 + 1e-7, 22.0 + 1e-7);
        let mut part = plate_below(&plate);
        part.extend(band(&plate, 10.0, &pocket, 10.0));
        part.extend(band(&pocket, 10.0, &foot, 6.0));
        part.extend(cap(&foot, 6.0));
        let areas = areas(&part, 6.0, MARGIN);
        assert_eq!(areas.len(), 1);
        assert!(!areas[0].open);
        assert!((areas[0].region.area() - 20.0 * 14.0).abs() < 1e-4);
    }

    #[test]
    fn a_step_open_to_the_side_runs_out_into_the_waste_beside_it_only() {
        let areas = areas(&rebate(), 6.0, MARGIN);
        assert_eq!(areas.len(), 1);
        let area = &areas[0];
        assert!(area.open);
        // The step, and the waste past its three open edges.
        assert!(area.region.contains([35.0, 15.0]));
        assert!(area.region.contains([40.0 + MARGIN - 0.1, 15.0]));
        assert!(area.region.contains([35.0, -MARGIN + 0.1]));
        assert!(area.region.contains([35.0, 30.0 + MARGIN - 0.1]));
        assert!(!area.region.contains([40.0 + MARGIN + 0.1, 15.0]));
        // Not the high part, and not the waste round the rest of the plate.
        assert!(!area.region.contains([29.0, 15.0]));
        assert!(!area.region.contains([-1.0, 15.0]));
        assert!(!area.region.contains([10.0, -1.0]));
        // Beside the riser the waste is taken as far back as the margin.
        assert!(area.region.contains([30.0 - MARGIN + 0.1, -0.5]));
        assert!(!area.region.contains([30.0 - MARGIN - 0.5, -0.5]));
        // The step, a strip past each open edge, and a quarter round at
        // each of the four ends.
        let most = 10.0 * 30.0 + (10.0 + 30.0 + 10.0) * MARGIN + std::f64::consts::PI * 9.0;
        let got = area.region.area();
        assert!(got > most * 0.995 && got <= most + 1e-6, "{got} of {most}");
    }

    #[test]
    fn a_step_open_to_the_side_runs_into_the_waste_however_the_part_is_turned() {
        // Turned, the waste beside the step and the step itself came out of
        // the merging a hair apart: the waste was a piece of its own, and the
        // step stopped at the part's edge, where a round tool leaves material in
        // the corners.
        let straight = sum(&areas(&rebate(), 6.0, MARGIN));
        for degrees in [43.0_f64, 57.0, 141.0, 330.0, 1.0] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let turned: Vec<Triangle> = rebate()
                .iter()
                .map(|t| {
                    t.map(|p| {
                        [
                            p[0] * cos - p[1] * sin + 13.37,
                            p[0] * sin + p[1] * cos + 4.2,
                            p[2],
                        ]
                    })
                })
                .collect();
            let areas = areas(&turned, 6.0, MARGIN);
            assert_eq!(areas.len(), 1, "{degrees}: {areas:?}");
            assert!(areas[0].open);
            assert!(
                (areas[0].region.area() - straight).abs() < 0.01 * straight,
                "{degrees}"
            );
        }
    }

    #[test]
    fn an_open_area_is_open_whatever_the_margin_and_ends_at_the_edge_without_one() {
        for margin in [0.0, -2.0, f64::NAN, f64::NEG_INFINITY] {
            let areas = areas(&rebate(), 6.0, margin);
            assert_eq!(areas.len(), 1);
            assert!(close(areas[0].region.area(), 10.0 * 30.0), "{margin}");
            assert!(areas[0].open, "{margin}");
        }
    }

    #[test]
    fn a_margin_beyond_any_machine_is_held_to_the_widest_there_is() {
        for margin in [f64::INFINITY, 1e12] {
            let wide = if margin.is_finite() { margin } else { 0.0 };
            let areas = areas(&rebate(), 6.0, margin);
            assert_eq!(areas.len(), 1);
            assert!(areas[0].open);
            if wide > 0.0 {
                assert!(areas[0].region.contains([40.0 + MOST_MARGIN - 1.0, 15.0]));
                assert!(!areas[0].region.contains([40.0 + MOST_MARGIN + 1.0, 15.0]));
            }
        }
    }

    #[test]
    fn a_floor_under_an_overhang_is_not_in_the_area_and_is_no_floor() {
        let model = Model::new(&undercut());
        let areas = model.areas_at(3.0, 0.0);
        assert_eq!(areas.len(), 1);
        assert!(close(areas[0].region.area(), 10.0 * 30.0));
        assert!(areas[0].region.contains([35.0, 15.0]));
        assert!(!areas[0].region.contains([25.0, 15.0]), "under the shelf");
        // Of the floor only what can be seen; the shelf's underside not at all.
        assert!(close(total_area(&model.floors_at(3.0)), 10.0 * 30.0));
        assert!(model.floors_at(6.0).is_empty());
        assert_eq!(model.flat_heights(), vec![3.0, 10.0]);
    }

    #[test]
    fn a_floor_wholly_under_a_shelf_is_not_among_the_flat_heights() {
        // A plate with a slab over all of it: the plate's top cannot be seen.
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        let mut part = plate_below(&plate);
        part.extend(cap(&plate, 10.0));
        part.extend(cap_down(&plate, 14.0));
        part.extend(cap(&plate, 16.0));
        assert_eq!(Model::new(&part).flat_heights(), vec![16.0]);
    }

    #[test]
    fn a_wall_thinner_than_the_margin_does_not_let_a_closed_pocket_out() {
        // A pocket 1 mm from the plate's edge, and a margin of 3.
        let areas = areas(&plate_with([34.0, 8.0, 39.0, 22.0]), 6.0, MARGIN);
        assert_eq!(areas.len(), 1, "{areas:?}");
        assert!(!areas[0].open);
        assert!(close(areas[0].region.area(), 5.0 * 14.0));
    }

    #[test]
    fn the_foot_of_a_bevel_is_no_area_and_opens_nothing() {
        // A plate with a bevel 2 wide along its edge at y = 0, from height 8
        // up to the top at 10, and a pocket at height 8 beside it.
        let (edge, foot) = ([[0.0, 2.0], [40.0, 2.0]], [[0.0, 0.0], [40.0, 0.0]]);
        let mut part = stepped(
            &[
                [0.0, 2.0, 40.0, 8.0],
                [0.0, 22.0, 40.0, 30.0],
                [0.0, 8.0, 10.0, 22.0],
                [30.0, 8.0, 40.0, 22.0],
            ],
            &[],
        );
        part.extend(cap(&rect(10.0, 8.0, 30.0, 22.0), 8.0));
        part.extend(band(&edge, 10.0, &foot, 8.0));
        let model = Model::new(&part);
        // At the bevel's foot the bevel is a hair wide, as far as it takes
        // to rise by LEVEL. That is not an area, and the pocket stays closed
        // and alone.
        let at_foot = model.areas_at(8.0, MARGIN);
        assert_eq!(at_foot.len(), 1, "{at_foot:?}");
        assert!(!at_foot[0].open);
        assert!(close(at_foot[0].region.area(), 20.0 * 14.0));
        // Halfway up it is a strip 1 wide along the edge, open to the waste.
        let halfway = model.areas_at(9.0, MARGIN);
        assert_eq!(halfway.len(), 2);
        let strip = halfway.iter().find(|area| area.open).expect("the strip");
        assert!(strip.region.contains([20.0, 0.5]));
        assert!(strip.region.contains([20.0, -MARGIN + 0.1]));
        assert!(!strip.region.contains([20.0, 1.5]));
    }

    #[test]
    fn an_areas_corners_are_as_sharp_as_the_models() {
        // Dropping slivers must not round what is left.
        let areas = areas(&plate_with_pocket(), 6.0, MARGIN);
        assert_eq!(areas[0].region.outer.len(), 4);
        assert!((areas[0].region.area() - 20.0 * 14.0).abs() < 1e-9);
    }

    #[test]
    fn an_open_pocket_is_not_carried_round_the_far_side_of_a_thin_wall() {
        // A pocket open at x = 40, with a wall 1 mm thick between it and
        // the plate's edge at y = 30.
        let part = stepped(
            &[
                [0.0, 0.0, 10.0, 30.0],
                [10.0, 0.0, 40.0, 8.0],
                [10.0, 29.0, 40.0, 30.0],
            ],
            &[[10.0, 8.0, 40.0, 29.0]],
        );
        let areas = areas(&part, 6.0, MARGIN);
        assert_eq!(areas.len(), 1);
        let area = &areas[0];
        assert!(area.open);
        assert!(area.region.contains([41.0, 15.0]), "past the open end");
        // Outside the thin wall, away from its end: not the pocket's.
        assert!(!area.region.contains([35.0, 30.5]));
        assert!(!area.region.contains([20.0, 31.0]));
        // Nor past the thick wall on the other side.
        assert!(!area.region.contains([35.0, -1.0]));
        // The pocket, a strip past its open end, and no more than a round
        // at each end of that.
        let pocket = 30.0 * 21.0;
        let strip = 21.0 * MARGIN;
        let got = area.region.area();
        assert!(
            got > pocket + strip && got < pocket + strip + std::f64::consts::PI * 9.0,
            "{got}"
        );
    }

    #[test]
    fn a_pocket_whose_corner_just_reaches_the_edge_is_closed() {
        // A pocket turned 45 degrees, one corner on the plate's edge.
        let diamond = vec![[40.0, 15.0], [33.0, 22.0], [26.0, 15.0], [33.0, 8.0]];
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        let mut part = plate_below(&plate);
        // The top round the diamond, in four pieces that meet at its corners.
        let corners = [[40.0, 30.0], [0.0, 30.0], [0.0, 0.0], [40.0, 0.0]];
        for i in 0..4 {
            let (a, b) = (diamond[i], diamond[(i + 1) % 4]);
            part.extend(cap(&[a, corners[i], b], 10.0));
            part.extend(cap(&[b, corners[i], corners[(i + 1) % 4]], 10.0));
        }
        part.extend(cap(&diamond, 6.0));
        let areas = areas(&part, 6.0, MARGIN);
        assert_eq!(areas.len(), 1, "{areas:?}");
        assert!(!areas[0].open);
        assert!(close(areas[0].region.area(), 98.0));
    }

    #[test]
    fn two_pockets_at_one_height_are_two_areas() {
        let part = stepped(
            &[
                [0.0, 0.0, 4.0, 30.0],
                [14.0, 0.0, 24.0, 30.0],
                [36.0, 0.0, 40.0, 30.0],
                [4.0, 0.0, 14.0, 8.0],
                [4.0, 22.0, 14.0, 30.0],
                [24.0, 0.0, 36.0, 8.0],
                [24.0, 22.0, 36.0, 30.0],
            ],
            &[[4.0, 8.0, 14.0, 22.0], [24.0, 8.0, 36.0, 22.0]],
        );
        let mut areas = areas(&part, 6.0, MARGIN);
        areas.sort_by(|a, b| a.region.area().total_cmp(&b.region.area()));
        assert_eq!(areas.len(), 2);
        assert!(close(areas[0].region.area(), 10.0 * 14.0));
        assert!(close(areas[1].region.area(), 12.0 * 14.0));
        assert!(areas.iter().all(|area| !area.open));
    }

    #[test]
    fn two_steps_on_one_edge_meet_in_the_waste_when_the_rib_between_is_narrow() {
        // Two steps open at x = 40 with a rib between them, 4 or 12 wide.
        let with_rib = |from: f64, to: f64| {
            stepped(
                &[[0.0, 0.0, 30.0, 30.0], [30.0, from, 40.0, to]],
                &[[30.0, 0.0, 40.0, from], [30.0, to, 40.0, 30.0]],
            )
        };
        let narrow = areas(&with_rib(13.0, 17.0), 6.0, MARGIN);
        assert_eq!(narrow.len(), 1, "joined past the rib's end");
        assert!(narrow[0].open);
        assert!(
            !narrow[0].region.contains([35.0, 15.0]),
            "the rib is not in it"
        );
        let wide = areas(&with_rib(9.0, 21.0), 6.0, MARGIN);
        assert_eq!(wide.len(), 2);
        assert!(wide.iter().all(|area| area.open));
    }

    #[test]
    fn two_bodies_are_two_areas_until_their_margins_meet() {
        let mut part = plate_with_pocket();
        part.extend(moved(&plate_with_pocket(), [50.0, 0.0, 0.0]));
        let model = Model::new(&part);
        assert_eq!(model.footprint().len(), 2);
        assert_eq!(model.flat_heights(), vec![6.0, 10.0]);
        assert_eq!(model.areas_at(6.0, MARGIN).len(), 2);
        assert_eq!(model.areas_at(10.0, MARGIN).len(), 2);
        // 10 apart: margins of 5 and more meet.
        assert_eq!(model.areas_at(10.0, 5.5).len(), 1);
    }

    #[test]
    fn a_body_standing_in_a_window_is_part_of_one_ground() {
        // A frame with a window through it, and a block standing in the window.
        let mut part = stepped(
            &[
                [0.0, 0.0, 40.0, 5.0],
                [0.0, 25.0, 40.0, 30.0],
                [0.0, 5.0, 5.0, 25.0],
                [35.0, 5.0, 40.0, 25.0],
            ],
            &[],
        );
        part.extend(cap(&rect(15.0, 10.0, 25.0, 20.0), 6.0));
        let model = Model::new(&part);
        assert_eq!(model.outline().len(), 2);
        assert_eq!(model.footprint().len(), 1);
        assert!(close(model.footprint()[0].area(), 40.0 * 30.0));
        // At the block's top: the window, with the block in it and not the frame.
        let areas = model.areas_at(6.0, MARGIN);
        assert_eq!(areas.len(), 1);
        assert!(!areas[0].open);
        assert!(close(areas[0].region.area(), 30.0 * 20.0));
    }

    #[test]
    fn flat_heights_are_those_of_the_floors_that_can_be_seen() {
        let heights = |part: &[Triangle]| Model::new(part).flat_heights();
        assert_eq!(heights(&plate_with_pocket()), vec![6.0, 10.0]);
        assert_eq!(heights(&pocket_with_island(9.0)), vec![6.0, 9.0, 10.0]);
        assert_eq!(heights(&counterbore(false)), vec![2.0, 7.0, 10.0]);
        assert_eq!(heights(&counterbore(true)), vec![7.0, 10.0]);
        assert_eq!(heights(&rebate()), vec![6.0, 10.0]);
        // The slope of the fillet is no floor.
        assert_eq!(heights(&pocket_with_fillet()), vec![6.0, 10.0]);
        assert!(heights(&hill(20.0, 10)).is_empty());
    }

    #[test]
    fn every_flat_height_of_a_part_has_its_floor_in_an_area() {
        for part in [
            plate_with_pocket(),
            pocket_with_island(9.0),
            pocket_with_fillet(),
            counterbore(false),
            counterbore(true),
            rebate(),
            undercut(),
        ] {
            let model = Model::new(&part);
            for height in model.flat_heights() {
                let floors = model.floors_at(height);
                let areas: Vec<Region> = model
                    .areas_at(height, MARGIN)
                    .into_iter()
                    .map(|area| area.region)
                    .collect();
                assert!(total_area(&floors) > 1.0, "at {height}");
                // Nothing of a floor lies outside the areas at its height.
                let outside: f64 = floors
                    .iter()
                    .map(|floor| total_area(&difference(floor, &areas)))
                    .sum();
                assert!(outside < 1e-6, "at {height}: {outside}");
            }
        }
    }

    #[test]
    fn areas_lie_inside_those_of_any_height_above() {
        for (part, margin) in [
            (hill(40.0, 40), 0.0),
            (hill(40.0, 40), 2.0),
            (pocket_with_fillet(), MARGIN),
            (counterbore(true), MARGIN),
            (rebate(), MARGIN),
        ] {
            let model = Model::new(&part);
            let mut above: Option<Vec<Region>> = None;
            let mut last = f64::INFINITY;
            for height in [11.0, 10.0, 9.0, 8.0, 7.5, 7.0, 6.0, 5.5, 3.0] {
                let here: Vec<Region> = model
                    .areas_at(height, margin)
                    .into_iter()
                    .map(|area| area.region)
                    .collect();
                if let Some(above) = &above {
                    let outside: f64 = here
                        .iter()
                        .map(|region| total_area(&difference(region, above)))
                        .sum();
                    assert!(outside < 1e-3, "at {height}, margin {margin}: {outside}");
                }
                let area = total_area(&here);
                assert!(area <= last + 1e-6);
                last = area;
                above = Some(here);
            }
        }
    }

    #[test]
    fn a_hill_with_a_margin_is_open_all_round_at_its_foot() {
        let model = Model::new(&hill(40.0, 40));
        let areas = model.areas_at(6.0, 2.0);
        assert!(!areas.is_empty());
        assert!(areas.iter().all(|area| area.open));
        let total: f64 = sum(&areas);
        assert!(total > 0.0 && total < 44.0 * 44.0);
    }

    #[test]
    fn nothing_and_what_is_not_a_number_give_nothing() {
        let empty = Model::new(&[]);
        assert!(empty.outline().is_empty() && empty.footprint().is_empty());
        assert!(empty.areas_at(1.0, MARGIN).is_empty());
        assert!(empty.flat_heights().is_empty());
        // A triangle with a corner that is no number is left out.
        let mut part = plate_with_pocket();
        part.push([[f64::NAN; 3]; 3]);
        part.push([
            [0.0, 0.0, f64::INFINITY],
            [1.0, 0.0, 20.0],
            [0.0, 1.0, 20.0],
        ]);
        let model = Model::new(&part);
        assert_eq!(model.flat_heights(), vec![6.0, 10.0]);
        assert!(close(model.footprint()[0].area(), 40.0 * 30.0));
        assert!(model.areas_at(f64::NAN, MARGIN).is_empty());
    }

    /// A plate 40 by 30 with its top at 10, and floors at 6 where `floors`
    /// say; `walls` are the pieces of the top that stand between them.
    fn plate_with_floors(floors: &[[f64; 4]], walls: &[[f64; 4]]) -> Vec<Triangle> {
        // The top round the box the floors and walls lie in: 10, 8 to 30, 22.
        let mut top = vec![
            [0.0, 0.0, 40.0, 8.0],
            [0.0, 22.0, 40.0, 30.0],
            [0.0, 8.0, 10.0, 22.0],
            [30.0, 8.0, 40.0, 22.0],
        ];
        top.extend_from_slice(walls);
        stepped(&top, floors)
    }

    #[test]
    fn a_slot_narrower_than_a_sliver_is_no_area_and_one_a_little_wider_is() {
        for (width, kept) in [
            (0.005, false),
            (0.015, false),
            (0.03, true),
            (0.05, true),
            (0.1, true),
        ] {
            let part = plate_with_floors(
                &[[10.0, 8.0, 30.0, 8.0 + width]],
                &[[10.0, 8.0 + width, 30.0, 22.0]],
            );
            let model = Model::new(&part);
            let areas = model.areas_at(6.0, MARGIN);
            if kept {
                assert_eq!(areas.len(), 1, "{width}");
                assert_eq!(areas[0].region.outer.len(), 4, "{width}");
                assert!((areas[0].region.area() - 20.0 * width).abs() < 1e-5);
                assert_eq!(model.flat_heights(), vec![6.0, 10.0], "{width}");
            } else {
                assert!(areas.is_empty(), "{width}: {areas:?}");
                // A floor too narrow to be an area is no floor either.
                assert_eq!(model.flat_heights(), vec![10.0], "{width}");
                assert!(model.floors_at(6.0).is_empty());
            }
        }
    }

    #[test]
    fn a_sliver_hanging_on_an_area_is_cut_back_to_a_stub() {
        // A pocket 12 by 14 with a whisker 0.01 wide and 6 long on its side.
        let part = plate_with_floors(
            &[[10.0, 8.0, 22.0, 22.0], [22.0, 15.0, 28.0, 15.01]],
            &[
                [22.0, 8.0, 30.0, 15.0],
                [22.0, 15.01, 30.0, 22.0],
                [28.0, 15.0, 30.0, 15.01],
            ],
        );
        let areas = areas(&part, 6.0, MARGIN);
        assert_eq!(areas.len(), 1);
        let region = &areas[0].region;
        assert!(!region.contains([25.0, 15.005]), "the whisker is gone");
        assert!(!region.contains([22.05, 15.005]), "but for a stub");
        let stub = region.area() - 12.0 * 14.0;
        assert!((0.0..=0.035 * 0.01).contains(&stub), "{stub}");
    }

    #[test]
    fn a_neck_narrower_than_a_sliver_does_not_join_two_areas() {
        // Two pockets 8 wide with a neck 0.015 wide and 4 long between them.
        let part = plate_with_floors(
            &[
                [10.0, 8.0, 18.0, 22.0],
                [22.0, 8.0, 30.0, 22.0],
                [18.0, 15.0, 22.0, 15.015],
            ],
            &[[18.0, 8.0, 22.0, 15.0], [18.0, 15.015, 22.0, 22.0]],
        );
        let areas = areas(&part, 6.0, MARGIN);
        assert_eq!(areas.len(), 2, "{areas:?}");
        assert!(areas
            .iter()
            .all(|area| (area.region.area() - 8.0 * 14.0).abs() < 1e-3));
    }

    #[test]
    fn a_sliver_lying_beside_an_area_is_not_kept_for_it() {
        // A pocket, and beside it, past a wall 0.02 thick, a floor 0.01 wide.
        let part = stepped(
            &[
                [0.0, 0.0, 40.0, 8.0],
                [0.0, 22.03, 40.0, 30.0],
                [0.0, 8.0, 10.0, 22.03],
                [30.0, 8.0, 40.0, 22.03],
                [10.0, 22.0, 30.0, 22.02],
            ],
            &[[10.0, 8.0, 30.0, 22.0], [10.0, 22.02, 30.0, 22.03]],
        );
        let areas = areas(&part, 6.0, MARGIN);
        assert_eq!(areas.len(), 1, "{areas:?}");
        assert!(!areas[0].open);
        assert!((areas[0].region.area() - 20.0 * 14.0).abs() < 1e-9);
    }

    #[test]
    fn an_area_with_an_island_keeps_it_when_slivers_are_dropped() {
        let part = pocket_with_island(9.0);
        let floor = areas(&part, 6.0, MARGIN);
        assert_eq!(floor[0].region.outer.len(), 4);
        assert_eq!(floor[0].region.holes.len(), 1);
        assert_eq!(floor[0].region.holes[0].len(), 4);
        assert!((floor[0].region.area() - (20.0 * 14.0 - 36.0)).abs() < 1e-9);
    }

    #[test]
    fn a_sharp_corner_loses_no_more_than_its_tip() {
        // A plate in the shape of a spike 20 long: its top is its area.
        for (degrees, most_lost) in [
            (90.0_f64, 0.0),
            (45.0, 0.0),
            (30.0, 0.0),
            (20.0, 0.03),
            (10.0, 0.1),
        ] {
            let half = (degrees / 2.0).to_radians();
            let spike = vec![
                [0.0, 0.0],
                [20.0 * half.cos(), -20.0 * half.sin()],
                [20.0 * half.cos(), 20.0 * half.sin()],
            ];
            let areas = areas(&cap(&spike, 5.0), 5.0, 0.0);
            assert_eq!(areas.len(), 1, "{degrees}");
            let region = &areas[0].region;
            // How far the nearest point of the area lies from the true tip.
            let lost = region
                .outer
                .iter()
                .map(|p| p[0].hypot(p[1]))
                .fold(f64::INFINITY, f64::min);
            assert!(lost <= most_lost + 1e-6, "{degrees} degrees: {lost}");
            let whole = 200.0 * degrees.to_radians().sin();
            assert!(whole - region.area() < 1e-3, "{degrees} degrees");
        }
    }

    #[test]
    fn a_wall_that_leans_by_the_rounding_of_its_numbers_is_left_out() {
        // 50 high, and off upright by a thousandth of a millimetre.
        let wall = [[0.0, 0.0, 0.0], [40.0, 1e-3, 0.0], [20.0, 5e-4, 50.0]];
        assert!(upright(&wall));
        assert!(Model::new(&[wall]).outline().is_empty());
        // A wall drafted by a degree is a slope, and is seen.
        let drafted = [[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [20.0, 0.9, 50.0]];
        assert!(!upright(&drafted));
        assert_eq!(Model::new(&[drafted]).outline().len(), 1);
        // No size at all: nothing.
        assert!(upright(&[[1.0, 2.0, 3.0]; 3]));
    }

    #[test]
    fn the_faces_of_a_part_stood_on_its_edge_are_left_out_though_their_numbers_lean() {
        // A plate 80 by 3 by 50 stood on its long edge. Its two great faces
        // stand upright, in triangles whose corners are off by a micron
        // either way, as single precision leaves them.
        let lean = |i: usize| ((i * 7919) % 13) as f64 * 1.6e-7 - 1e-6;
        let mut part = cap(&rect(0.0, 0.0, 80.0, 3.0), 50.0);
        part.extend(cap_down(&rect(0.0, 0.0, 80.0, 3.0), 0.0));
        let mut walls = 0;
        for side in [0.0, 3.0] {
            for i in 0..40 {
                for j in 0..25 {
                    let (x, z) = (i as f64 * 2.0, j as f64 * 2.0);
                    let at = |dx: f64, dz: f64, k: usize| {
                        [x + dx, side + lean(i * 31 + j * 17 + k), z + dz]
                    };
                    part.push([at(0.0, 0.0, 0), at(2.0, 0.0, 1), at(2.0, 2.0, 2)]);
                    part.push([at(0.0, 0.0, 0), at(2.0, 2.0, 2), at(0.0, 2.0, 3)]);
                    walls += 2;
                }
            }
        }
        assert!(part[4..].iter().all(upright));
        let model = Model::new(&part);
        assert_eq!(model.triangles.len(), part.len() - walls);
        assert!(close(total_area(model.outline()), 80.0 * 3.0));
        assert_eq!(model.flat_heights(), vec![50.0]);
    }

    /// How long the areas of a fine model take. Not run with the rest:
    /// `cargo test -p inlay-core --release --lib model::tests::timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing() {
        for cells in [100, 250, 500] {
            let part = hill(150.0, cells);
            let start = std::time::Instant::now();
            let model = Model::new(&part);
            let made = start.elapsed();
            let start = std::time::Instant::now();
            let areas = model.areas_at(7.0, 3.0);
            let one = start.elapsed();
            let start = std::time::Instant::now();
            let levels = (0..20)
                .map(|i| model.areas_at(10.0 - 0.25 * i as f64, 3.0).len())
                .sum::<usize>();
            let twenty = start.elapsed();
            println!(
                "{} triangles: model {made:?}, areas at one height {one:?} ({} areas), at twenty heights {twenty:?} ({levels} areas)",
                part.len(),
                areas.len(),
            );
        }
    }
}
