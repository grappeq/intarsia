//! Triangles of turned parts, with what is cut into them, and numbers by chance
//! that are the same every time.

use std::f64::consts::TAU;

use crate::model::Triangle;

/// A ring of a part's skin: a place along the bar and the radius in each
/// direction round it.
pub type Ring = (f64, Box<dyn Fn(f64) -> f64>);

pub fn ring(x: f64, r: f64) -> Ring {
    (x, Box::new(move |_| r))
}

/// The skin over the rings, closed by the first and the last of them, which are
/// to be at 0 or are given a flat end.
pub fn skin(rings: &[Ring], round: usize) -> Vec<Triangle> {
    let at = |(x, r): &Ring, j: usize| {
        let turn = TAU * (j % round) as f64 / round as f64;
        [*x, r(turn) * turn.cos(), r(turn) * turn.sin()]
    };
    let mut out = Vec::new();
    for j in 0..round {
        for w in rings.windows(2) {
            let [a, b, c, d] = [at(&w[0], j), at(&w[1], j), at(&w[1], j + 1), at(&w[0], j + 1)];
            // The diagonals lean one way and the other.
            out.extend(if j % 2 == 0 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] });
        }
        for end in [rings.first(), rings.last()].into_iter().flatten() {
            out.push([[end.0, 0.0, 0.0], at(end, j), at(end, j + 1)]);
        }
    }
    out
}

/// A part turned to a profile of places and radii.
pub fn turned(profile: &[[f64; 2]], round: usize) -> Vec<Triangle> {
    skin(&profile.iter().map(|[x, r]| ring(*x, *r)).collect::<Vec<_>>(), round)
}

/// The triangles turned about the bar's axis by an angle that is no part of a turn.
pub fn about_the_axis(triangles: &[Triangle], degrees: f64) -> Vec<Triangle> {
    let (s, c) = degrees.to_radians().sin_cos();
    triangles.iter().map(|t| t.map(|[x, y, z]| [x, y * c - z * s, y * s + z * c])).collect()
}

/// Like the part of `tools/step-trial/make-turned-part.mjs`: collars of 6, a square
/// shoulder, a groove as wide as a mill of 3.175 and one of 2, a cone, and a
/// domed end.
pub fn test_part() -> Vec<[f64; 2]> {
    let mut profile = vec![[0.0, 6.0], [8.0, 6.0], [8.0, 4.0], [18.0, 4.0], [18.0, 6.0], [23.0, 6.0], [23.0, 4.0]];
    profile.extend([[26.175, 4.0], [26.175, 6.0], [31.0, 6.0], [31.0, 4.5], [33.0, 4.5], [33.0, 6.0], [38.0, 6.0]]);
    profile.extend([[38.0, 3.0], [48.0, 5.5], [52.5, 5.5]]);
    for i in 1..=16 {
        let turn = TAU / 4.0 * i as f64 / 16.0;
        profile.push([52.5 + 5.5 * turn.sin(), 5.5 * turn.cos()]);
    }
    profile
}

/// Numbers from 0 to 1.
pub struct Chance(pub u64);

impl Chance {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

/// An outline by chance: cylinders, slopes and shoulders.
pub fn any_profile(chance: &mut Chance) -> Vec<[f64; 2]> {
    let mut x = 0.0;
    let mut r = chance.between(0.0, 6.0);
    let mut out = vec![[x, r]];
    for _ in 0..12 {
        match (chance.next() * 3.0) as usize {
            0 => x += chance.between(0.2, 5.0),
            1 => {
                x += chance.between(0.1, 4.0);
                r = chance.between(0.0, 6.0);
            }
            _ => r = chance.between(0.0, 6.0),
        }
        out.push([x, r]);
    }
    out.push([x + 1.0, r]);
    out
}
