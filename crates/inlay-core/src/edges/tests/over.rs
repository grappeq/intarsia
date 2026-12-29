//! What stands over a triangle is found by layers of squares, and the region
//! a piece lies in by its middle: each held against the plain walk it is in
//! place of, whose answer it must give to the last bit. If one of these
//! fails, a shape of a part is found another than it was, or its top or its
//! floor is, and a pocket held to it is cut to another depth.

use super::*;
use crate::edges::over::{Over, Standing};
use crate::edges::{held_by, shares_most, Surface};
use crate::holes::Placing;

/// Numbers from 0 to 1, the same every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn from(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.roll()
    }

    /// A triangle within `size` of a place in the box `low` to `high`.
    fn triangle(&mut self, low: P3, high: P3, size: f64) -> Triangle {
        let c = [0, 1, 2].map(|a| self.from(low[a], high[a]));
        [0; 3].map(|_| c.map(|v| v + self.from(-size, size)))
    }
}

/// Those of `all` near `t`, by a walk over them all.
fn walked(all: &[Triangle], t: &Triangle) -> Vec<Standing> {
    let (low, high) = bounds_of(t);
    let mut found = Vec::new();
    for d in all {
        let (l, h) = bounds_of(d);
        let (b, top) = ([l[0], l[1], h[0], h[1]], h[2]);
        if top <= low[2] + 1e-9 || b[0] >= high[0] || b[2] <= low[0] || b[1] >= high[1] || b[3] <= low[1] {
            continue;
        }
        found.push((*d, b, top));
    }
    found
}

/// Holds the layers of `all` against the walk for each of `asked`, and the
/// numbers they keep against how many triangles there are. With how many
/// were near, of all asked.
fn as_walked(what: &str, all: &[Triangle], asked: &[Triangle]) -> usize {
    let over = Over::new(all);
    assert!(over.kept() <= 5 * all.len(), "{what}: {} numbers for {} triangles", over.kept(), all.len());
    asked
        .iter()
        .map(|t| {
            let near = over.near(t);
            assert_eq!(near, walked(all, t), "{what}: near {t:?}");
            near.len()
        })
        .sum()
}

const LOW: P3 = [-60.0, 15.0, 0.0];
const HIGH: P3 = [40.0, 75.0, 20.0];

/// Triangles to ask of: small, large, off to every side of the box and round
/// all of it.
fn asked(dice: &mut Dice) -> Vec<Triangle> {
    let mut asked: Vec<Triangle> = (0..300).map(|_| dice.triangle(LOW, HIGH, 1.0)).collect();
    asked.extend((0..60).map(|_| dice.triangle(LOW, HIGH, 30.0)));
    asked.extend((0..100).map(|_| dice.triangle([-200.0, -100.0, 0.0], [200.0, 200.0, 20.0], 20.0)));
    asked.push([[-1e4, -1e4, -1.0], [1e4, -1e4, -1.0], [0.0, 1e4, -1.0]]);
    asked
}

#[test]
fn few_or_no_triangles_are_found_as_by_a_walk() {
    let mut dice = Dice(1);
    let asked = asked(&mut dice);
    assert_eq!(as_walked("none", &[], &asked), 0);
    for n in 1..8 {
        let all: Vec<Triangle> = (0..n).map(|_| dice.triangle(LOW, HIGH, 10.0)).collect();
        assert!(as_walked("few", &all, &asked) > 0);
    }
}

#[test]
fn triangles_of_every_size_are_found_as_by_a_walk() {
    let mut dice = Dice(2);
    let asked = asked(&mut dice);
    let small: Vec<Triangle> = (0..3000).map(|_| dice.triangle(LOW, HIGH, 0.7)).collect();
    assert!(as_walked("small", &small, &asked) > 1000);
    let sizes = [0.0, 1e-4, 0.03, 0.4, 3.0, 25.0, 90.0];
    let mixed: Vec<Triangle> = (0..3000).map(|i| dice.triangle(LOW, HIGH, sizes[i % 7])).collect();
    assert!(as_walked("mixed", &mixed, &asked) > 1000);
    // All as large as the part: a few numbers each, as of small ones.
    let large: Vec<Triangle> = (0..1000).map(|_| dice.triangle(LOW, HIGH, 200.0)).collect();
    assert!(as_walked("large", &large, &asked) > 10_000);
}

#[test]
fn one_triangle_far_larger_than_the_rest_is_found_as_by_a_walk() {
    let mut dice = Dice(3);
    let asked = asked(&mut dice);
    let mut all: Vec<Triangle> = (0..2000).map(|_| dice.triangle(LOW, HIGH, 0.5)).collect();
    all.insert(700, [[-1e5, -1e5, 19.0], [1e5, -1e5, 30.0], [0.0, 1e5, 25.0]]);
    assert!(as_walked("one far larger", &all, &asked) > 1000);
}

#[test]
fn long_thin_slanted_triangles_are_found_as_by_a_walk() {
    let mut dice = Dice(4);
    let asked = asked(&mut dice);
    for turn in [0.0f64, 3.0, 37.0, 45.0, 90.0, 131.0] {
        let (sin, cos) = turn.to_radians().sin_cos();
        let all: Vec<Triangle> = (0..1000)
            .map(|_| {
                let c = [0, 1, 2].map(|a| dice.from(LOW[a], HIGH[a]));
                let at = |along: f64, aside: f64| [c[0] + along * cos - aside * sin, c[1] + along * sin + aside * cos, c[2]];
                [at(-40.0, 0.0), at(40.0, 0.0), at(40.0, 0.01)]
            })
            .collect();
        assert!(as_walked("long and thin", &all, &asked) > 1000, "turned {turn}");
    }
}

#[test]
fn triangles_all_in_a_line_are_found_as_by_a_walk() {
    let mut dice = Dice(5);
    let asked = asked(&mut dice);
    for a in 0..2 {
        // Their box has no width along one axis.
        let all: Vec<Triangle> = (0..500)
            .map(|_| {
                let mut t = dice.triangle(LOW, HIGH, 1.0);
                t.iter_mut().for_each(|p| p[a] = 20.0);
                t
            })
            .collect();
        assert!(as_walked("in a line", &all, &asked) > 100);
    }
    let all = vec![[[1.0, 20.0, 9.0]; 3]; 50];
    assert!(as_walked("at one point", &all, &asked) > 0);
}

/// Boxes that share a side and no more are not near, and those that share a
/// hair are, though each ends and begins at the same line of the squares.
#[test]
fn triangles_side_by_side_on_the_square_are_found_as_by_a_walk() {
    let mut all = Vec::new();
    for x in 0..32 {
        for y in 0..32 {
            let (x, y) = (f64::from(x), f64::from(y));
            all.push([[x, y, 5.0], [x + 1.0, y, 5.0], [x, y + 1.0, 5.0]]);
        }
    }
    let one = |x: f64, y: f64, s: f64| [[x, y, 0.0], [x + s, y, 0.0], [x, y + s, 0.0]];
    assert_eq!(as_walked("on the square", &all, &[one(4.0, 8.0, 1.0)]), 1);
    assert_eq!(as_walked("over the lines", &all, &[one(4.0 - 1e-9, 8.0 - 1e-9, 1.0 + 2e-9)]), 9);
    assert_eq!(as_walked("beside them all", &all, &[one(32.0, 32.0, 1.0), one(-1.0, -1.0, 1.0)]), 0);
}

/// [`super::super::surfaces_of`] as it was before either: every triangle that
/// looks up held against all that look down, and every piece against every
/// region near it, whole.
fn as_it_was(reading: &Reading, sloped: &[usize], up: &[Vec<Triangle>], over: &[Triangle]) -> (Vec<Surface>, bool) {
    let mut seen = false;
    let mut out = Vec::new();
    for members in hanging_together(reading, sloped) {
        let mut pieces: Vec<(Region, usize, f64, f64)> = Vec::new();
        for &k in &members {
            for t in &up[sloped[k]] {
                let n = winding(t);
                let (lowest, highest) = bounds_of(t);
                for piece in seen_of(t, &walked(over, t)) {
                    let z = |q: &Point| (t[0][2] - (n[0] * (q[0] - t[0][0]) + n[1] * (q[1] - t[0][1])) / n[2]).clamp(lowest[2], highest[2]);
                    let corners = piece.outer.iter().chain(piece.holes.iter().flatten());
                    let (low, high) = corners.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), q| (l.min(z(q)), h.max(z(q))));
                    pieces.push((piece, k, low, high));
                }
            }
        }
        if pieces.is_empty() {
            continue;
        }
        seen = true;
        let regions = joined(&pieces.iter().map(|p| p.0.clone()).collect::<Vec<_>>());
        let mut found: Vec<(f64, f64, Vec<usize>)> = vec![(f64::NEG_INFINITY, f64::INFINITY, Vec::new()); regions.len()];
        for (piece, k, low, high) in &pieces {
            let near = near_to(piece, &regions);
            let at = match near.as_slice() {
                [] => continue,
                [one] => *one,
                many => picked_whole(piece, many, &regions),
            };
            let f = &mut found[at];
            f.0 = f.0.max(*high);
            f.1 = f.1.min(*low);
            if !f.2.contains(k) {
                f.2.push(*k);
            }
        }
        for (region, (top, floor, of)) in regions.into_iter().zip(found) {
            if top.is_finite() && floor.is_finite() {
                out.push(Surface { region, top, floor, faces: of.len() });
            }
        }
    }
    (out, seen)
}

fn joined(pieces: &[Region]) -> Vec<Region> {
    union(pieces).into_iter().filter(|r| r.area() >= crate::model::FLOOR_AREA).collect()
}

fn near_to(piece: &Region, regions: &[Region]) -> Vec<usize> {
    let b = box_of(piece);
    (0..regions.len())
        .filter(|&r| {
            let a = box_of(&regions[r]);
            a[0] <= b[2] + 1e-6 && a[2] >= b[0] - 1e-6 && a[1] <= b[3] + 1e-6 && a[3] >= b[1] - 1e-6
        })
        .collect()
}

/// The region of `near` a piece shares the most with, each asked whole.
fn picked_whole(piece: &Region, near: &[usize], regions: &[Region]) -> usize {
    *near
        .iter()
        .max_by(|&&a, &&c| {
            let shared = |r: usize| total_area(&intersection(piece, std::slice::from_ref(&regions[r])));
            shared(a).total_cmp(&shared(c))
        })
        .unwrap()
}

/// Holds what `made` is seen as against what it was, its faces all sloped,
/// `up` what of each looks up. With the shapes seen.
fn seen_as_it_was(what: &str, made: &Made, up: &[Vec<Triangle>], over: &[Triangle]) -> Vec<Surface> {
    let placing = Placing::of(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0), &made.triangles).unwrap();
    let reading = Reading::new(&made.triangles, &made.faces, &placing, 0.0);
    let sloped: Vec<usize> = (0..made.faces.len()).collect();
    let now = crate::edges::surfaces_of(&reading, &sloped, up, over);
    let was = as_it_was(&reading, &sloped, up, over);
    let written = |(surfaces, seen): &(Vec<Surface>, bool)| {
        let each: Vec<_> = surfaces.iter().map(|s| (s.region.clone(), s.top, s.floor, s.faces)).collect();
        format!("{each:?} {seen}")
    };
    assert_eq!(written(&now), written(&was), "{what}");
    now.0
}

/// `p` turned about the upright through (20, 20) by `turn` degrees.
fn turned(p: Point, turn: f64) -> Point {
    let (sin, cos) = turn.to_radians().sin_cos();
    let (x, y) = (p[0] - 20.0, p[1] - 20.0);
    [20.0 + x * cos - y * sin, 20.0 + x * sin + y * cos]
}

/// A wavy sheet 40 square of `n` by `n` squares, one face, its corners off
/// the square by up to `off` of a square.
fn sheet(n: usize, off: f64, turn: f64) -> Made {
    let mut dice = Dice(6);
    let step = 40.0 / n as f64;
    let corners: Vec<Vec<P3>> = (0..=n)
        .map(|j| {
            (0..=n)
                .map(|i| {
                    let mut at = |k: usize| k as f64 * step + if k == 0 || k == n { 0.0 } else { dice.from(-off, off) * step };
                    let p = turned([at(i), at(j)], turn);
                    [p[0], p[1], 5.0 + (p[0] / 3.0).sin() + (p[1] / 4.0).cos()]
                })
                .collect()
        })
        .collect();
    let mut ts = Vec::new();
    for j in 0..n {
        for i in 0..n {
            ts.extend(quad(corners[j][i], corners[j][i + 1], corners[j + 1][i + 1], corners[j + 1][i]));
        }
    }
    let mut m = Made::default();
    m.add(face(FaceKind::Other), ts);
    m
}

/// Strips that stand over the sheet at 20, each a rectangle seen from above,
/// turned with it, and how many shapes of the sheet each roof leaves: one in
/// another's hole, in another's arms, and beside one another. The strips lie
/// on the lines of a sheet of 40 squares.
const ROOFS: [(&str, &[[f64; 4]], usize); 4] = [
    // A square ring, with a square ring in its hole.
    ("rings", &[[5.0, 5.0, 35.0, 7.0], [5.0, 33.0, 35.0, 35.0], [5.0, 7.0, 7.0, 33.0], [33.0, 7.0, 35.0, 33.0],
        [13.0, 13.0, 27.0, 14.0], [13.0, 26.0, 27.0, 27.0], [13.0, 14.0, 14.0, 26.0], [26.0, 14.0, 27.0, 26.0]], 3),
    // Two walls that leave a C round a square, open to the sheet's side.
    ("c", &[[10.0, 10.0, 40.0, 12.0], [10.0, 28.0, 40.0, 30.0], [10.0, 12.0, 12.0, 28.0]], 2),
    // An L of a wall across the corner: a square in the arms of an L.
    ("l", &[[0.0, 21.0, 22.0, 22.0], [21.0, 0.0, 22.0, 21.0]], 2),
    // A hair's gap in the ring, through which its hole hangs with the rest.
    ("gap", &[[10.0, 10.0, 30.0, 12.0], [10.0, 28.0, 30.0, 30.0], [10.0, 12.0, 12.0, 28.0], [28.0, 12.0, 30.0, 19.999], [28.0, 20.0, 30.0, 28.0]], 1),
];

fn roof(strips: &[[f64; 4]], turn: f64) -> Vec<Triangle> {
    let of = |s: &[f64; 4]| cap_down(&rect(s[0], s[1], s[2], s[3]).iter().map(|p| turned(*p, turn)).collect::<Vec<_>>(), 20.0);
    strips.iter().flat_map(of).collect()
}

/// The sheet's triangles wholly under a roof or wholly beside it, and then
/// cut by its edges anyhow.
#[test]
fn a_sheet_under_roofs_of_every_form_is_seen_as_it_was() {
    for turn in [0.0, 17.0, 45.0, 101.3] {
        let (even, uneven) = (sheet(40, 0.0, turn), sheet(24, 0.3, turn));
        for (what, strips, shapes) in ROOFS {
            let (what, roof) = (format!("{what} turned {turn}"), roof(strips, turn));
            let found = seen_as_it_was(&what, &even, &[even.triangles.clone()], &roof);
            // Turned, a cut may leave a hair of a triangle along the roof's
            // edge that joins two of them, as it did.
            assert!(if turn == 0.0 { found.len() == shapes } else { shapes == 1 || found.len() > 1 }, "{what}: {}", found.len());
            seen_as_it_was(&what, &uneven, &[uneven.triangles.clone()], &roof);
        }
    }
}

/// Every piece is put in the region it was, whichever regions are asked, and
/// most by their middles alone.
#[test]
fn a_piece_is_put_in_the_region_it_was() {
    for (turn, n, off, most) in [(0.0, 40, 0.0, 0.95), (17.0, 40, 0.0, 0.95), (17.0, 24, 0.3, 0.5), (45.0, 24, 0.3, 0.5)] {
        let m = sheet(n, off, turn);
        for (what, strips, _) in ROOFS {
            let roof = roof(strips, turn);
            let pieces: Vec<Region> = m.triangles.iter().flat_map(|t| seen_of(t, &walked(&roof, t))).collect();
            let regions = joined(&pieces);
            let all: Vec<usize> = (0..regions.len()).collect();
            let mut by_middle = 0;
            for piece in &pieces {
                let was = picked_whole(piece, &all, &regions);
                assert_eq!(shares_most(piece, &all, &regions), was, "{what} turned {turn}: {piece:?}");
                if let Some(held) = held_by(piece, &all, &regions) {
                    assert_eq!(held, was, "{what} turned {turn}: {piece:?}");
                    by_middle += 1;
                }
            }
            assert!(f64::from(by_middle) > pieces.len() as f64 * most, "{what} turned {turn}: {by_middle} of {}", pieces.len());
        }
    }
}

/// A piece whose middle says nothing sure of where the most of it is, is
/// asked whole: one with a neck a union may part, one so small or so thin
/// that it shares nothing with any region, which goes to the last of them as
/// it did, one with a hole, and one in none of the regions.
#[test]
fn a_piece_its_middle_does_not_settle_is_asked_whole() {
    let regions = [Region::new(rect(0.0, 0.0, 10.0, 10.0)), Region::new(rect(10.5, 0.0, 30.0, 10.0)), Region::new(rect(40.0, 0.0, 50.0, 10.0))];
    let all = [0, 1, 2];
    // Most of its corners on the left, most of its area on the right.
    let neck = Region::new(vec![
        [8.0, 4.0], [8.5, 3.0], [9.0, 2.6], [9.5, 3.0], [9.9, 4.999_999], [11.0, 4.999_999], [11.0, 0.0], [16.0, 0.0],
        [16.0, 10.0], [11.0, 10.0], [11.0, 5.0], [9.9, 5.0], [9.5, 7.0], [9.0, 7.4], [8.5, 7.0], [8.0, 6.0], [7.9, 5.5], [7.9, 4.5],
    ]);
    let small = Region::new(vec![[5.0, 5.0], [5.0005, 5.0], [5.0, 5.0005]]);
    let thin = Region::new(vec![[1.0, 5.0], [9.0, 5.0], [9.0, 5.000_005]]);
    let holed = Region::with_holes(rect(1.0, 1.0, 9.0, 9.0), vec![rect(4.0, 4.0, 6.0, 6.0)]);
    let beside = Region::new(rect(32.0, 1.0, 38.0, 9.0));
    for (what, piece, at) in [("neck", &neck, 1), ("small", &small, 2), ("thin", &thin, 2), ("holed", &holed, 0), ("beside", &beside, 2)] {
        assert_eq!(held_by(piece, &all, &regions), None, "{what}");
        assert_eq!(picked_whole(piece, &all, &regions), at, "{what}");
        assert_eq!(shares_most(piece, &all, &regions), at, "{what}");
    }
    // Wound either way, one the middle does settle.
    let mut square = rect(2.0, 2.0, 4.0, 4.0);
    assert_eq!(held_by(&Region::new(square.clone()), &all, &regions), Some(0));
    square.reverse();
    assert_eq!(held_by(&Region::new(square), &all, &regions), Some(0));
}

/// `bars` bars side by side, each 100 long, of three lobes and twisted once
/// round along its length, turned by `turn` seen from above so that the
/// boxes round them overlap. Each of `along` by `round` squares, the sides
/// of them all one face, and each of their ends one.
fn twisted_bars(bars: usize, along: usize, round: usize, turn: f64) -> Made {
    let ring = |bar: usize, i: usize| -> Vec<P3> {
        let part = i as f64 / along as f64;
        (0..round)
            .map(|k| {
                let a = k as f64 / round as f64 * std::f64::consts::TAU;
                let r = 6.0 * (1.0 + 0.3 * (3.0 * a).cos());
                let (sin, cos) = (a + part * std::f64::consts::TAU).sin_cos();
                let p = turned([part * 100.0, 20.0 * bar as f64 + r * cos], turn);
                [p[0], p[1], 10.0 + r * sin]
            })
            .collect()
    };
    let rings: Vec<Vec<Vec<P3>>> = (0..bars).map(|bar| (0..=along).map(|i| ring(bar, i)).collect()).collect();
    let mut sides = Vec::new();
    for w in rings.iter().flat_map(|bar| bar.windows(2)) {
        for k in 0..round {
            let l = (k + 1) % round;
            sides.extend(quad(w[0][k], w[0][l], w[1][l], w[1][k]));
        }
    }
    let mut m = Made::default();
    m.add(face(FaceKind::Other), sides);
    for (bar, rings) in rings.iter().enumerate() {
        for (ring, x, far) in [(&rings[0], 0.0, false), (&rings[along], 100.0, true)] {
            let c = turned([x, 20.0 * bar as f64], turn);
            let c = [c[0], c[1], 10.0];
            let fan = (0..round).map(|k| (ring[k], ring[(k + 1) % round]));
            m.add(face(FaceKind::Other), fan.map(|(a, b)| if far { [c, a, b] } else { [c, b, a] }).collect());
        }
    }
    m
}

/// What of each face of a part wound outward looks up, and all that looks
/// down.
fn ways(m: &Made) -> (Vec<Vec<Triangle>>, Vec<Triangle>) {
    let looking = |f: &PartFace, way: f64| -> Vec<Triangle> {
        m.triangles[f.first..f.first + f.count].iter().filter(|t| unit(cross_of(t))[2] * way > UPRIGHT.sin()).copied().collect()
    };
    (m.faces.iter().map(|f| looking(f, 1.0)).collect(), m.faces.iter().flat_map(|f| looking(f, -1.0)).collect())
}

fn cross_of(t: &Triangle) -> P3 {
    let from = |k: usize| [t[k][0] - t[0][0], t[k][1] - t[0][1], t[k][2] - t[0][2]];
    cross(from(1), from(2))
}

#[test]
fn twisted_bars_are_seen_as_they_were() {
    for (bars, turn) in [(1, 0.0), (1, 23.0), (4, 40.0), (4, 108.0)] {
        let m = twisted_bars(bars, 60, 20, turn);
        let (up, over) = ways(&m);
        let found = seen_as_it_was(&format!("{bars} turned {turn}"), &m, &up, &over);
        assert!(found.len() >= bars, "{bars} turned {turn}: {}", found.len());
    }
}

/// Curved bars of 200,000 triangles are read in a few seconds: each held
/// against all, as it was, they took over a minute. If this fails, a part
/// of curved faces cannot be opened: the page waits half an hour for its
/// shapes.
#[test]
fn dense_twisted_bars_are_read_in_a_moment() {
    let m = twisted_bars(10, 1000, 10, 40.0);
    assert!(m.triangles.len() >= 200_000);
    let clock = std::time::Instant::now();
    let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
    let took = clock.elapsed();
    assert!(surfaces_of(&found.shapes).len() >= 10, "{:?}", found.notes);
    assert!(took.as_secs_f64() < 10.0, "took {took:.1?}");
}

/// What is said of how far the finding of shapes is never goes back nor past
/// its end, over parts of one group of faces and of several, and changes
/// nothing of what is found.
#[test]
fn the_finding_of_shapes_says_how_far_it_is() {
    use crate::progress::{watch, Report, Stage, MOST_REPORTS};
    for bars in [1, 3] {
        let bar = twisted_bars(bars, 60, 24, 17.0);
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let alone = bar.found(&placed);
        let said = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Report>::new()));
        let into = said.clone();
        let watched = watch(move |r| into.borrow_mut().push(r), || bar.found(&placed));
        assert_eq!(watched, alone);
        let said = said.borrow();
        assert!(said.iter().all(|r| r.stage == Stage::Shapes && r.total == said[0].total && r.total > 0));
        assert_eq!(said[0].done, 0);
        assert!(said.windows(2).all(|w| w[0].done <= w[1].done), "{bars} bars: goes back");
        assert!(said.last().unwrap().done as f64 > 0.9 * said[0].total as f64, "{bars} bars: stops short");
        assert!(said.len() <= (bars + 1) * (MOST_REPORTS + 2), "{bars} bars: {} words", said.len());
    }
}

/// A part with nothing sloped has nothing to count, and says nothing.
#[test]
fn a_part_with_no_sloped_face_says_nothing_of_its_shapes() {
    let said = std::rc::Rc::new(std::cell::RefCell::new(0));
    let into = said.clone();
    let plate = crate::model::fixtures::plate_with_pocket();
    let faces = plane_faces(&plate);
    let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
    crate::progress::watch(move |_| *into.borrow_mut() += 1, || features_with(&plate, Some(&faces), &placed).unwrap());
    assert_eq!(*said.borrow(), 0);
}
