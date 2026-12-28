//! Parts along the bar by their sections, with the run of triangles each face is.

use std::ops::Range;

use crate::holes::Solid;
use crate::lathe::faces::Face;
use crate::model::Triangle;

/// A part and its faces: `faces[band][side]` from one section to the next, then its two ends.
pub(crate) struct Part {
    pub(crate) triangles: Vec<Triangle>,
    pub(crate) faces: Vec<Vec<Range<usize>>>,
    pub(crate) ends: [Range<usize>; 2],
}

/// A section: its corners in order, in the way the angles of the bar grow, and how many
/// stretches of it each face is.
pub(crate) type Section = (Vec<[f64; 2]>, Vec<usize>);

/// The way that is up at an angle of the bar.
pub(crate) fn way(degrees: f64) -> [f64; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [sin, cos]
}

/// A hexagon whose flats, up at 0, 60 and so on, are `flat` from the axis, its corners rounded
/// by `round`, each in so many stretches. The faces are flat, corner, flat, corner and so on:
/// flat 0 is up at 0 and corner 1 from 0 to 60.
pub(crate) fn hexagon(flat: f64, round: f64, stretches: usize) -> Section {
    let far = (flat - round) / 30f64.to_radians().cos();
    let mut corners = Vec::new();
    for k in 0..6 {
        let [y, z] = way(60.0 * f64::from(k) - 30.0).map(|v| v * far);
        for i in 0..=stretches {
            let [oy, oz] = way(60.0 * f64::from(k) - 60.0 + 60.0 * i as f64 / stretches as f64);
            corners.push([y + oy * round, z + oz * round]);
        }
    }
    // From the last corner of the rounding before flat 0 on.
    corners.rotate_left(stretches);
    (corners, [1, stretches].repeat(6))
}

/// A part through `sections`, each at a place along the bar, all with as many corners.
pub(crate) fn along(sections: &[(f64, Section)]) -> Part {
    let mut out = Part { triangles: Vec::new(), faces: Vec::new(), ends: [0..0, 0..0] };
    let count = sections[0].1 .0.len();
    let at = |(x, (corners, _)): &(f64, Section), i: usize| {
        let [y, z] = corners[i % count];
        [*x, y, z]
    };
    for two in sections.windows(2) {
        let mut band = Vec::new();
        let mut i = 0;
        for stretches in &two[0].1 .1 {
            let first = out.triangles.len();
            for _ in 0..*stretches {
                let [a, b, c, d] = [at(&two[0], i), at(&two[1], i), at(&two[1], i + 1), at(&two[0], i + 1)];
                out.triangles.extend([[a, c, b], [a, d, c]]);
                i += 1;
            }
            band.push(first..out.triangles.len());
        }
        out.faces.push(band);
    }
    for (end, section) in [&sections[0], &sections[sections.len() - 1]].into_iter().enumerate() {
        let first = out.triangles.len();
        for corners in clipped(&section.1 .0) {
            let [a, b, c] = corners.map(|i| at(section, i));
            out.triangles.push(if end == 0 { [a, c, b] } else { [a, b, c] });
        }
        out.ends[end] = first..out.triangles.len();
    }
    out
}

/// The triangles of a section that may have dents, by its corners: ear after ear cut off, each
/// with no other corner in it. A fan from one corner would lie over a dent.
fn clipped(corners: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let side = |a: usize, b: usize, p: usize| {
        let ([ay, az], [by, bz], [py, pz]) = (corners[a], corners[b], corners[p]);
        (by - ay) * (pz - az) - (bz - az) * (py - ay)
    };
    let mut left: Vec<usize> = (0..corners.len()).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&i| {
            let [a, b, c] = [left[(i + count - 1) % count], left[i], left[(i + 1) % count]];
            // The angles grow from Z to Y: a corner that is no dent turns to the right.
            side(a, b, c) < -1e-9 && !left.iter().any(|&p| ![a, b, c].contains(&p) && side(a, b, p) <= 0.0 && side(b, c, p) <= 0.0 && side(c, a, p) <= 0.0)
        }).expect("a section with no ear");
        out.push([left[(ear + count - 1) % count], left[ear], left[(ear + 1) % count]]);
        left.remove(ear);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

/// A bar of 10 by 8, 20 long, with a slot along its top, 4 wide and 3 deep. Face 2 is its floor.
pub(crate) fn slotted() -> Part {
    let corners = vec![[-5.0, 4.0], [-2.0, 4.0], [-2.0, 1.0], [2.0, 1.0], [2.0, 4.0], [5.0, 4.0], [5.0, -4.0], [-5.0, -4.0]];
    let section = (corners, vec![1; 8]);
    along(&[(0.0, section.clone()), (20.0, section)])
}

/// A bar 8 wide whose top is `first` over the axis for 10 mm and `last` for 10 more. Its tops
/// are faces 0 of bands 0 and 2.
pub(crate) fn stair(first: f64, last: f64) -> Part {
    let section = |top: f64| (vec![[-4.0, top], [4.0, top], [4.0, -4.0], [-4.0, -4.0]], vec![1; 4]);
    along(&[(0.0, section(first)), (10.0, section(first)), (10.0, section(last)), (20.0, section(last))])
}

/// A hexagonal bar of 5 mm to its corners before they are rounded by 0.5, 30 long, that
/// tapers over its first 6 mm: band 0 the taper, band 1 the rest.
pub(crate) fn tapered_hexagon() -> Part {
    let flat = 5.0 * 30f64.to_radians().cos();
    along(&[(0.0, hexagon(flat - 1.0, 0.5, 6)), (6.0, hexagon(flat, 0.5, 6)), (30.0, hexagon(flat, 0.5, 6))])
}

/// A round bar of `radius` in `sides` stretches with a hollow along its top: an arc of `hollow`
/// about a place `deep` over the axis, from side to side of the bar. Face 0 is the hollow, face
/// 1 the rest.
pub(crate) fn hollowed(radius: f64, hollow: f64, deep: f64, sides: usize) -> Part {
    // Where the two circles meet, as an angle of each.
    let up = (radius * radius - hollow * hollow + deep * deep) / (2.0 * deep);
    let half = (up / radius).acos().to_degrees();
    let own = ((deep - up) / hollow).acos().to_degrees();
    let arc = 24;
    let mut corners: Vec<[f64; 2]> = (0..arc).map(|i| {
        let [y, z] = way(-own + 2.0 * own * f64::from(i) / f64::from(arc)).map(|v| v * hollow);
        [y, deep - z]
    }).collect();
    corners.extend((0..sides).map(|i| way(half + (360.0 - 2.0 * half) * i as f64 / sides as f64).map(|v| v * radius)));
    let section = (corners, vec![arc as usize, sides]);
    along(&[(0.0, section.clone()), (12.0, section)])
}

impl Part {
    /// Turned about the axis by so much more.
    pub(crate) fn turned(mut self, degrees: f64) -> Part {
        self.triangles = crate::lathe::tests::shapes::about_the_axis(&self.triangles, degrees);
        self
    }

    pub(crate) fn face(&self, run: &Range<usize>) -> Face {
        Face::of(&self.triangles[run.clone()], &Solid::new(&self.triangles))
    }

    pub(crate) fn of(&self, picked: &[[usize; 2]]) -> Vec<Face> {
        picked.iter().map(|[band, side]| self.face(&self.faces[*band][*side])).collect()
    }
}
