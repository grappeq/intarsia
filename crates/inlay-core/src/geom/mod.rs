//! 2D geometry: regions, offsets and the medial axis.
//!
//! Public coordinates are millimetres as `f64`. Algorithms that need exact
//! arithmetic snap to an integer grid of [`UNITS_PER_MM`] units per millimetre.

pub mod boolean;
#[cfg(test)]
mod many_sides;
pub mod medial;
pub mod offset;
pub mod row;
pub mod simplify;

/// Integer grid resolution: 1 unit = 1 micrometre.
pub const UNITS_PER_MM: f64 = 1000.0;

pub type Point = [f64; 2];

/// A closed ring of points. The closing segment from last to first is implied.
pub type Ring = Vec<Point>;

/// A filled region: one outer boundary and any number of holes.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub outer: Ring,
    pub holes: Vec<Ring>,
}

impl Region {
    pub fn new(outer: Ring) -> Self {
        Self {
            outer,
            holes: Vec::new(),
        }
    }

    pub fn with_holes(outer: Ring, holes: Vec<Ring>) -> Self {
        Self { outer, holes }
    }

    pub fn rings(&self) -> impl Iterator<Item = &Ring> {
        std::iter::once(&self.outer).chain(self.holes.iter())
    }

    /// Area in mm², holes subtracted. Independent of ring orientation.
    pub fn area(&self) -> f64 {
        ring_area(&self.outer).abs() - self.holes.iter().map(|h| ring_area(h).abs()).sum::<f64>()
    }

    /// True when `p` is strictly inside the region (even-odd rule over all rings).
    pub fn contains(&self, p: Point) -> bool {
        let mut inside = false;
        for ring in self.rings() {
            let n = ring.len();
            for i in 0..n {
                let a = ring[i];
                let b = ring[(i + 1) % n];
                if (a[1] > p[1]) != (b[1] > p[1]) {
                    let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                    if p[0] < x {
                        inside = !inside;
                    }
                }
            }
        }
        inside
    }

    /// Distance from `p` to the nearest point of any boundary ring.
    pub fn distance_to_boundary(&self, p: Point) -> f64 {
        let mut best = f64::INFINITY;
        for ring in self.rings() {
            let n = ring.len();
            for i in 0..n {
                best = best.min(point_segment_distance(p, ring[i], ring[(i + 1) % n]));
            }
        }
        best
    }
}

/// Signed area of a ring: positive when counter-clockwise.
pub fn ring_area(ring: &[Point]) -> f64 {
    let n = ring.len();
    let mut twice = 0.0;
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        twice += a[0] * b[1] - b[0] * a[1];
    }
    twice / 2.0
}

/// The length of the vector `x`, `y`: `sqrt(x² + y²)`. In place of
/// `f64::hypot`, which a page runs in software, with a fused multiply-add
/// that WebAssembly has no instruction for, and so many times slower. The two
/// differ by the last digits a `f64` holds at most; along an axis they are
/// the same, and 0 for no length. What `hypot` is careful of beside that,
/// lengths past 1e150 or under 1e-150, no drawing holds.
#[inline]
pub fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

pub fn distance(a: Point, b: Point) -> f64 {
    length(a[0] - b[0], a[1] - b[1])
}

pub fn point_segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return distance(p, a);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0);
    distance(p, [a[0] + t * dx, a[1] + t * dy])
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    /// Clockwise rectangle, for use as a hole.
    pub fn rect_cw(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring {
        vec![[x0, y0], [x0, y1], [x1, y1], [x1, y0]]
    }

    pub fn l_shape() -> Ring {
        vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 8.0],
            [8.0, 8.0],
            [8.0, 20.0],
            [0.0, 20.0],
        ]
    }

    pub fn circle(cx: f64, cy: f64, r: f64, n: usize) -> Ring {
        (0..n)
            .map(|i| {
                let a = i as f64 / n as f64 * std::f64::consts::TAU;
                [cx + r * a.cos(), cy + r * a.sin()]
            })
            .collect()
    }

    /// A five-pointed star: sharp convex tips and reflex inner corners.
    pub fn star(cx: f64, cy: f64, r_out: f64, r_in: f64) -> Ring {
        (0..10)
            .map(|i| {
                let a = i as f64 / 10.0 * std::f64::consts::TAU + std::f64::consts::FRAC_PI_2;
                let r = if i % 2 == 0 { r_out } else { r_in };
                [cx + r * a.cos(), cy + r * a.sin()]
            })
            .collect()
    }

    /// An L-shaped outline, with a sliver as thin as 2 µm down its right side,
    /// whose inner corner has a spike 5 µm long that rises 0.1 µm on its way
    /// back. On the micrometre grid the spike lies flat on the edge it left:
    /// two segments overlap, which the Voronoi library does not allow.
    pub fn rounded_spike() -> Region {
        let outer = vec![
            [79.610622171, 61.309385334],
            [79.610622171, 31.309385334],
            [86.553187254, 31.299385344],
            [109.610622171, 31.309385334],
            [109.620622161, 36.518964325],
            [109.612622145, 35.368463789],
            [109.610622171, 32.042428766],
            [109.610622171, 39.309385334],
            [87.610622171, 39.309385334],
            [87.615622166, 39.309485351],
            [87.610622171, 61.309385334],
            [84.392636064, 61.309385334],
            [82.947536710, 61.307385360],
            [80.053735498, 61.311385308],
        ];
        Region::new(outer)
    }

    /// A disc with a hole whose outline touches itself at one point and
    /// runs within a micrometre of itself beside it: on the grid it crosses
    /// itself twice there.
    pub fn rounded_crossing() -> Region {
        let outer = vec![
            [31.765613834, 44.918295970],
            [31.662952105, 43.351981750],
            [31.765613834, 41.785667410],
            [32.071842234, 40.246153107],
            [32.576397697, 38.759780517],
            [33.270647327, 37.351981750],
            [34.142712037, 36.046844593],
            [35.177670757, 34.866700283],
            [36.357814948, 33.831741562],
            [37.662952105, 32.959676853],
            [39.070750992, 32.265427342],
            [40.557123582, 31.760871759],
            [42.096637885, 31.454643360],
            [43.662952105, 31.351981750],
            [45.229266445, 31.454643360],
            [46.768780629, 31.760871759],
            [48.255153338, 32.265427342],
            [49.662952105, 32.959676853],
            [50.968089263, 33.831741562],
            [52.148233573, 34.866700283],
            [53.183192174, 36.046844593],
            [54.055257003, 37.351981750],
            [54.749506514, 38.759780517],
            [55.254062097, 40.246153107],
            [55.560290496, 41.785667410],
            [55.662952105, 43.351981750],
            [55.560290496, 44.918295970],
            [55.254062097, 46.457810274],
            [54.749506514, 47.944182864],
            [54.055257003, 49.351981750],
            [53.183192174, 50.657118907],
            [52.148233573, 51.837263098],
            [50.968089263, 52.872221818],
            [49.662952105, 53.744286528],
            [48.255153338, 54.438536039],
            [46.768780629, 54.943091622],
            [45.229266445, 55.249320021],
            [43.662952105, 55.351981750],
            [42.096637885, 55.249320021],
            [40.557123582, 54.943091622],
            [39.070750992, 54.438536039],
            [37.662952105, 53.744286528],
            [36.357814948, 52.872221818],
            [35.177670757, 51.837263098],
            [34.142712037, 50.657118907],
            [33.270647327, 49.351981750],
            [32.576397697, 47.944182864],
            [32.071842234, 46.457810274],
        ];
        let hole = vec![
            [38.662952105, 43.351981750],
            [38.767102639, 44.143083325],
            [38.767104189, 44.143094650],
            [38.833323042, 44.646076909],
            [39.038564245, 45.137901178],
            [38.913990061, 44.835598102],
            [39.125462453, 45.346137515],
            [39.038564245, 45.137901178],
            [39.332825105, 45.851981750],
            [40.127418200, 46.887515655],
            [41.162952105, 47.682108751],
            [42.368856947, 48.181610814],
            [43.662952105, 48.351981750],
            [44.850571911, 48.193611374],
            [44.957047383, 48.181610814],
            [46.162952105, 47.682108751],
            [47.198486010, 46.887515655],
            [47.361899893, 46.674566975],
            [47.347467462, 46.693359247],
            [47.617305915, 46.325272193],
            [47.993079106, 45.851981750],
            [48.492581288, 44.646076909],
            [48.497972648, 44.528512588],
            [48.626296441, 43.630409828],
            [48.662952105, 43.351981750],
            [48.635846655, 43.069481960],
            [48.492581288, 42.057886472],
            [48.050377767, 40.987699738],
            [47.993079106, 40.851981750],
            [47.198486010, 39.816447845],
            [46.162952105, 39.021854630],
            [46.167952101, 39.021854630],
            [44.957047383, 38.522352567],
            [44.962047378, 38.522452584],
            [43.662952105, 38.351981750],
            [42.368856947, 38.522352567],
            [41.162952105, 39.021854630],
            [41.163952152, 39.021954647],
            [40.127418200, 39.816447845],
            [39.332825105, 40.851981750],
            [38.833323042, 42.057886472],
            [38.718828122, 42.942884078],
            [38.783945362, 42.432946911],
        ];
        Region::with_holes(outer, vec![hole])
    }

    /// A star with a spike 3 mm long and less than a micrometre wide that
    /// crosses itself: on the grid the overlay leaves the spike as a ring
    /// of its own, one unit wide, beside the outline.
    pub fn spike_hair() -> Region {
        let outer = vec![
            [76.383188483, 136.586599742],
            [71.830048797, 135.446657930],
            [80.337655244, 129.813979690],
            [79.635836688, 119.634889279],
            [87.621827004, 125.985510503],
            [97.085843411, 122.172529464],
            [93.513850418, 131.730107461],
            [100.064752814, 139.552646016],
            [89.871149418, 139.108932828],
            [84.455813316, 147.756508564],
            [81.727812943, 137.924700742],
            [79.253496227, 137.305221175],
            [78.907687453, 138.686034028],
            [79.253302214, 137.305172597],
            [76.383382497, 136.586648290],
            [74.787154553, 142.961867873],
            [75.875603614, 138.614119057],
            [72.742507157, 137.829291557],
            [75.875822184, 138.613245998],
        ];
        Region::new(outer)
    }

    /// A star with three spikes less than a micrometre wide that fold back
    /// over themselves on the grid.
    pub fn folded_spikes() -> Region {
        let outer = vec![
            [119.115811588, 105.485969339],
            [106.666639985, 99.999975000],
            [115.332825185, 96.181034718],
            [114.218570949, 93.652133082],
            [112.384413184, 94.460131918],
            [114.218463422, 93.651889060],
            [112.803618909, 90.440770422],
            [115.333435239, 96.180765901],
            [119.115811588, 94.513980661],
            [120.171002270, 84.092747484],
            [123.084741117, 84.386836861],
            [120.171190323, 84.090890322],
            [120.486296655, 80.978849445],
            [129.550792874, 91.123449717],
            [142.846970857, 88.244272922],
            [135.999966027, 99.999975000],
            [142.846970857, 111.755677078],
            [129.550792874, 108.876500283],
            [120.486296655, 119.021100555],
        ];
        Region::new(outer)
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn area_subtracts_holes() {
        let region = Region::with_holes(
            rect(0.0, 0.0, 10.0, 10.0),
            vec![rect_cw(4.0, 4.0, 6.0, 6.0)],
        );
        assert!((region.area() - 96.0).abs() < 1e-9);
    }

    /// If this fails, a page and the core's own tests work out other lengths.
    #[test]
    fn a_length_is_what_hypot_gives_to_the_last_digits() {
        // Each figure from a thousandth of a micrometre to a kilometre, in
        // every direction, with ones and tenths that no binary number holds.
        let sizes: Vec<f64> = (-6..=6).flat_map(|n| [1.0, 0.3, 0.7123].map(|m| m * 10f64.powi(n))).collect();
        for &size in &sizes {
            for k in 0..720 {
                let (y, x) = (k as f64 / 720.0 * std::f64::consts::TAU).sin_cos();
                for (x, y) in [(size * x, size * y), (size * x, y), (x, size * y)] {
                    let (ours, theirs) = (length(x, y), x.hypot(y));
                    // Two roundings of ours and one of theirs, half a digit
                    // each, and as much again for a hypot that is not exact.
                    assert!((ours - theirs).abs() <= 2.0 * f64::EPSILON * theirs, "{x}, {y}: {ours} and {theirs}");
                    assert_eq!(ours, length(-y, x), "{x}, {y}");
                }
            }
        }
    }

    #[test]
    fn a_length_along_an_axis_is_exact_and_none_is_0() {
        assert_eq!(length(0.0, 0.0), 0.0);
        assert_eq!(length(-0.0, 0.0), 0.0);
        assert_eq!(distance([12.3, 4.56], [12.3, 4.56]), 0.0);
        for n in -9..=9 {
            for v in [1.0, 0.1, 0.3, 3.175].map(|m| m * 10f64.powi(n)) {
                assert_eq!([length(v, 0.0), length(-v, 0.0), length(0.0, v), length(0.0, -v)], [v; 4]);
            }
        }
        for k in [1.0, 0.5, 0.125, 7.0, 1000.0] {
            assert_eq!(length(3.0 * k, 4.0 * k), 5.0 * k);
            assert_eq!(length(-20.0 * k, 21.0 * k), 29.0 * k);
        }
        assert_eq!(length(f64::INFINITY, 1.0), f64::INFINITY);
    }

    #[test]
    fn contains_respects_holes() {
        let region = Region::with_holes(
            rect(0.0, 0.0, 10.0, 10.0),
            vec![rect_cw(4.0, 4.0, 6.0, 6.0)],
        );
        assert!(region.contains([1.0, 1.0]));
        assert!(!region.contains([5.0, 5.0]));
        assert!(!region.contains([11.0, 5.0]));
    }
}
