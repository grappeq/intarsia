//! A pocket down to a part that is tilted: held against the part's own
//! triangles as they are placed, not against a map of them alone.

use super::*;
use crate::project::PlacedModel;

/// The tool of the step where nothing else is said: 6 across.
const RADIUS: f64 = 3.0;
/// The narrow one, of many levels.
const NARROW: f64 = 3.175 / 2.0;

/// How far into the part a file's own rounding may bring the tool, mm: a file
/// has three places.
const DUST: f64 = 0.005;
/// How far along an arc, mm: the arc the file has in place of a ring's
/// straight pieces may lie as far off them as [`ARC_FIT_TOLERANCE`], on a
/// tilted part as on any other. And a hair.
///
/// [`ARC_FIT_TOLERANCE`]: crate::toolpath::ARC_FIT_TOLERANCE
const ALONG_ARCS: f64 = crate::toolpath::ARC_FIT_TOLERANCE + 0.001;

/// `part` turned to `angles` about the middle of where it stood, in the middle
/// of a stock 110 by 110 that is 2 thicker than the part is then high, with a
/// pocket down to it on its outline, by `tools`.
fn tilted(part: &[Triangle], angles: [f64; 3], tools: &[&str]) -> (Project, Parts) {
    let was = crate::parts::sized(part, &placing(0.0, [35.0, 35.0]));
    let about = [0, 1].map(|k| was.at[k] + was.size[k] / 2.0);
    let placed = crate::tilt::turned_about(part, &was, angles, [about[0], about[1], 0.0], true).unwrap().placed;
    assert!(placed.tilt.is_some());
    let mut p = on_a_part(Vec::new());
    p.base.thickness = placed.size[2] + 2.0;
    let found = crate::features::features(part, &placed).unwrap();
    let mut p = with_found(p, placed, &found);
    // Edges long enough for the highest of them.
    for tool in p.tools.iter_mut().filter(|t| tools.contains(&t.id.as_str())) {
        tool.flute_length = Some(60.0);
    }
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (110.0, 110.0);
    let outline = 100 + found.iter().position(|f| f.feature.kind == FeatureKind::Outline).unwrap() as u32;
    p.steps = vec![tied_pocket("p", vec![outline], tools)];
    tie_of(&mut p, "p").to_model = Some(to(0.0));
    p.validate().unwrap();
    let parts = at_hand(&p, part);
    (p, parts)
}

/// Points on the part as it is placed, no two neighbours further apart than
/// 0.7, X, Y and Z above the stock's bottom.
fn points_on(part: &[Triangle], placed: &PlacedModel) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for [a, b, c] in placed.place(part) {
        let long = [(a, b), (b, c), (c, a)].iter().map(|(p, q)| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt()).fold(0.0, f64::max);
        let n = (long / 0.7).ceil().max(1.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
                out.push([0, 1, 2].map(|k| a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k])));
            }
        }
    }
    out
}

/// Where the tool's tip is along every move of the file, no two places
/// further apart than 0.5, along an arc as along a straight one, Z above the
/// stock's bottom; and of each whether it is within an arc, not at its end.
fn tips(gcode: &str, thickness: f64) -> Vec<([f64; 3], bool)> {
    let mut at = [f64::NAN; 3];
    let mut out = Vec::new();
    for line in gcode.lines().filter(|l| ["G0 ", "G1 ", "G2 ", "G3 "].iter().any(|g| l.starts_with(g))) {
        let word = |c: char| line.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|n| n.parse::<f64>().ok()));
        let to = [word('X').unwrap_or(at[0]), word('Y').unwrap_or(at[1]), word('Z').unwrap_or(at[2])];
        let arc = line.starts_with("G2 ") || line.starts_with("G3 ");
        let along: Box<dyn Fn(f64) -> [f64; 3]>;
        let long;
        if arc {
            // About the point I, J from where it begins, from there round to
            // its end: all the way round where the two are one place.
            let centre = [at[0] + word('I').unwrap_or(0.0), at[1] + word('J').unwrap_or(0.0)];
            let from = [at[0] - centre[0], at[1] - centre[1]];
            let (r, ends) = (from[0].hypot(from[1]), (to[0] - centre[0]).hypot(to[1] - centre[1]));
            assert!(r > 0.0 && (r - ends).abs() < 0.01, "an arc of {r} that ends {ends} from its centre: {line}");
            let begin = from[1].atan2(from[0]);
            let way = if line.starts_with("G3 ") { 1.0 } else { -1.0 };
            let mut turn = (way * ((to[1] - centre[1]).atan2(to[0] - centre[0]) - begin)).rem_euclid(std::f64::consts::TAU);
            if (to[0] - at[0]).hypot(to[1] - at[1]) < 1e-9 {
                turn = std::f64::consts::TAU;
            }
            long = (r * turn).hypot(to[2] - at[2]);
            along = Box::new(move |t| {
                let (s, c) = (begin + way * turn * t).sin_cos();
                [centre[0] + r * c, centre[1] + r * s, at[2] + t * (to[2] - at[2])]
            });
        } else {
            long = (0..3).map(|k| (to[k] - at[k]).powi(2)).sum::<f64>().sqrt();
            along = Box::new(move |t| [0, 1, 2].map(|k| at[k] + t * (to[k] - at[k])));
        }
        let n = if long.is_finite() { (long / 0.5).ceil().max(1.0) as usize } else { 1 };
        for i in 1..=n {
            let p = if i == n { to } else { along(i as f64 / n as f64) };
            if p.iter().all(|v| v.is_finite()) {
                out.push(([p[0], p[1], p[2] + thickness], arc && i < n));
            }
        }
        at = to;
    }
    out
}

/// The places along a file's arcs, either way round, down a helix and all the
/// way round. If this fails, a cut into the part along an arc is not seen.
#[test]
fn the_places_along_an_arc_are_on_it() {
    let on = |gcode: &str| tips(&format!("G0 X10 Y0 Z0\n{gcode}"), 5.0)[1..].iter().map(|t| t.0).collect::<Vec<_>>();
    for (gcode, low, turn) in [
        ("G3 X0 Y10 I-10 J0 F100", 5.0, 0.25),
        ("G2 X0 Y10 I-10 J0 F100", 5.0, 0.75),
        ("G2 X10 Y0 Z-2 I-10 J0 F100", 3.0, 1.0),
    ] {
        let places = on(gcode);
        let long = 10.0 * std::f64::consts::TAU * turn;
        assert!(places.len() as f64 >= long / 0.5 && places.len() as f64 <= long / 0.5 + 5.0, "{gcode}: {}", places.len());
        assert!(places.iter().all(|p| (p[0].hypot(p[1]) - 10.0).abs() < 1e-9 && p[2] <= 5.0 && p[2] >= low), "{gcode}: {places:?}");
        assert!(places.windows(2).all(|w| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]) < 0.51), "{gcode}");
        assert_eq!(places.last().unwrap()[2], low);
        // The short way round never comes below the middle; the long way does.
        assert_eq!(places.iter().any(|p| p[1] < -9.9), turn > 0.5, "{gcode}");
    }
}

/// Built twice the same, with no problem of the simulation, nothing cut into
/// the part by its map, and the flat end of the tool never below a point of the
/// part under it: a block with a pocket, a hill, a round part with a hole and a
/// wedge-sided one, tilted about one axis and about both.
fn cut_safely(name: &str, part: &[Triangle], angles: [f64; 3]) {
    cut_safely_by(name, part, angles, &["t-six"], RADIUS);
}

/// As [`cut_safely`], by `tools`, the narrowest of them of `radius`.
fn cut_safely_by(name: &str, part: &[Triangle], angles: [f64; 3], tools: &[&str], radius: f64) {
    let what = format!("{name} at {angles:?} by {tools:?}");
    let (p, at) = tilted(part, angles, tools);
    let built = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(built.problems, [], "{what}");
    let found = held(&built.map, &map_of(&p, part), radius, 0.0);
    assert!(found.cells > 500 && found.cut < 0.05, "{what}: cut {} into the part", found.cut);
    assert!(found.most < 2.0 + 0.15, "{what}: {} left above what the tool reaches", found.most);
    let again = preview_given(&p, "p", Part::Pocket, &at).unwrap();
    assert_eq!(built.built.gcode, again.built.gcode, "{what}: not the same file twice");
    let placed = &p.design.as_ref().unwrap().models[0];
    let points = points_on(part, placed);
    let tips = tips(&built.built.gcode, p.base.thickness);
    let (deepest, cuts) = tips.iter().fold((f64::INFINITY, 0), |(low, n), (t, _)| (low.min(t[2]), n + usize::from(t[2] < p.base.thickness)));
    assert!(cuts > 200 && deepest < p.base.thickness / 2.0, "{what}: {cuts} places, down to {deepest}");
    // The points by squares of a tool's radius, so that each tip asks only
    // those near it.
    let square = |v: f64| (v / radius).floor() as i64;
    let mut near: std::collections::HashMap<(i64, i64), Vec<[f64; 3]>> = std::collections::HashMap::new();
    for q in points {
        near.entry((square(q[0]), square(q[1]))).or_default().push(q);
    }
    // At the ends of the moves and along straight ones, and along arcs.
    let mut worst = [(0.0, [0.0; 3], [0.0; 3]); 2];
    for (t, within_an_arc) in &tips {
        let worst = &mut worst[usize::from(*within_an_arc)];
        for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (square(t[0]) + i, square(t[1]) + j))) {
            for q in near.get(&(i, j)).into_iter().flatten() {
                let inside = (radius - (q[0] - t[0]).hypot(q[1] - t[1])).min(q[2] - t[2]);
                if inside > worst.0 {
                    *worst = (inside, *t, *q);
                }
            }
        }
    }
    for (worst, most) in worst.into_iter().zip([DUST, ALONG_ARCS]) {
        assert!(worst.0 < most, "{what}: {} into the part, the tool at {:?} and the part at {:?}", worst.0, worst.1, worst.2);
    }
    // Of the part not at hand, or at hand at another tilt, there is no file.
    assert!(preview_given(&p, "p", Part::Pocket, &Parts::none()).is_err());
    let mut other = p.clone();
    let its = &mut other.design.as_mut().unwrap().models[0];
    *its = crate::tilt::turned_about(part, its, [angles[0] + 5.0, angles[1], angles[2]], [55.0, 55.0, 0.0], true).unwrap().placed;
    assert!(preview_given(&other, "p", Part::Pocket, &at).is_err(), "{what}: cut by the part at another tilt");
}

/// Levels of a narrow tool down the walls of a part square nowhere, more than
/// a hundred, each lying nearly on the next: cut as safely, by it alone and
/// after a wider one. Made one shape of all at once they took minutes and over
/// a gigabyte: if this is that slow again, a pocket on a tilted part never
/// comes to an end on the page.
#[test]
fn a_pocket_of_many_levels_on_a_tilted_block_is_made() {
    cut_safely_by("a block with a pocket", &crate::model::fixtures::plate_with_pocket(), [45.0, 45.0, 45.0], &["t-endmill"], NARROW);
}

#[test]
fn a_pocket_of_many_levels_by_two_tools_on_a_tilted_block_is_made() {
    cut_safely_by("a block with a pocket", &crate::model::fixtures::plate_with_pocket(), [25.23, -78.92, 109.83], &["t-six", "t-endmill"], NARROW);
}

/// A box turned by a third of a radian, its sides in `n` pieces each.
fn boxed(low: f64, high: f64, n: usize) -> Vec<Region> {
    let (s, c) = (1.0f64 / 3.0).sin_cos();
    let corners = [[low, 5.0], [high, 5.0], [high, 25.0], [low, 25.0]];
    let ring = (0..4 * n).map(|i| {
        let (a, b, t) = (corners[i / n], corners[(i / n + 1) % 4], (i % n) as f64 / n as f64);
        let (x, y) = (a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]));
        [40.0 + x * c - y * s, x * s + y * c]
    });
    vec![Region::new(ring.collect())]
}

/// Where what was swept is of very many points it is taken off one level after
/// another, not as one shape: the tool starts at the same levels. If this
/// fails, a tool comes down fast into material that still stands.
#[test]
fn a_tool_starts_at_the_same_level_however_many_points_were_swept() {
    let above = [1.0, 2.0, 3.0];
    for n in [1, 10, 700] {
        // Its centre over 9 to 21 one way and 9 to 21 the other, 3 round it.
        let to = offset(&boxed(5.0, 25.0, 1), -4.0);
        let (wide, left, right, short) = (boxed(5.0, 25.0, n), boxed(5.0, 15.0, n), boxed(15.0, 25.0, n), boxed(8.0, 25.0, n));
        let start = |own: [&[Region]; 3], earlier: &[(f64, &[Region])]| {
            let own: Vec<(f64, &[Region])> = above.into_iter().zip(own).collect();
            start_over(&to, 3.0, &above, &own, earlier, 0.5)
        };
        assert_eq!(start([&wide, &wide, &wide], &[]), 3.0, "{n}");
        assert_eq!(start([&wide, &wide, &short], &[]), 2.0, "{n}");
        assert_eq!(start([&short, &short, &short], &[]), 0.5, "{n}");
        assert_eq!(start([&[], &[], &left], &[(3.0, &right)]), 3.0, "{n}: by two together");
        assert_eq!(start([&[], &left, &[]], &[(2.4, &right)]), 2.0, "{n}: by two at two depths");
        assert_eq!(start([&left, &left, &left], &[]), 0.5, "{n}");
    }
}

/// Near the edge of a bound, where the start is held strictly, what was swept
/// of very many points is made one shape by twos: the tool starts at the same
/// levels as where it is of few. What lies in two sweeps side by side is
/// swept, with no seam between them; what the tool stands over by a hundredth
/// past what was swept is not, though away from the bound it is let. If this
/// fails, a tool comes down fast beside a pocket's bound into material as high
/// as the stock.
#[test]
fn a_tool_by_a_bound_starts_at_the_same_level_however_many_points_were_swept() {
    let above = [1.0, 2.0, 3.0];
    // The tool's centre over 9 to 21, 3 round it: it stands over 6 to 24.
    let to = offset(&boxed(5.0, 25.0, 1), -4.0);
    for n in [1, 10, 700] {
        let (wide, left, right) = (boxed(5.0, 25.0, n), boxed(5.0, 18.0, n), boxed(18.0, 25.0, n));
        let (tight, enough) = (boxed(5.0, 23.99, n), boxed(5.0, 24.03, n));
        let points = |swept: &[Region]| swept.iter().flat_map(Region::rings).map(Vec::len).sum::<usize>();
        assert_eq!(points(&wide) > MANY_POINTS, n == 700, "{n}");
        // Past 12 it is by the bound.
        let inner = boxed(0.0, 12.0, 1);
        let start = |own: [&[Region]; 3], inner: Option<&[Region]>| {
            let own: Vec<(f64, &[Region])> = above.into_iter().zip(own).collect();
            let (start, counted) = start_held(&to, 3.0, &above, &own, &[], 0.5, None, inner);
            assert_eq!(counted, None);
            start
        };
        for inner in [None, Some(&inner[..])] {
            let what = format!("{n}, by a bound: {}", inner.is_some());
            assert_eq!(start([&wide, &wide, &wide], inner), 3.0, "{what}");
            assert_eq!(start([&wide, &wide, &left], inner), 2.0, "{what}");
            assert_eq!(start([&[], &[], &[left.clone(), right.clone()].concat()], inner), 3.0, "{what}: two side by side");
            assert_eq!(start([&left, &left, &left], inner), 0.5, "{what}");
            assert_eq!(start([&enough, &enough, &enough], inner), 3.0, "{what}");
            let held = if inner.is_some() { 0.5 } else { 3.0 };
            assert_eq!(start([&tight, &tight, &tight], inner), held, "{what}: a hundredth short");
        }
    }
}

macro_rules! tilts {
    ($($case:ident: $name:literal, $part:expr, $angles:expr;)*) => {$(
        #[test]
        fn $case() {
            use crate::model::fixtures::*;
            cut_safely($name, &$part, $angles);
        }
    )*};
}

tilts! {
    a_pocket_down_to_a_block_tilted_about_x_keeps_off_it: "a block with a pocket", plate_with_pocket(), [20.0, 0.0, 0.0];
    a_pocket_down_to_a_block_tilted_about_both_keeps_off_it: "a block with a pocket", plate_with_pocket(), [-17.3, 24.0, 37.0];
    a_pocket_down_to_a_drafted_block_tilted_keeps_off_it: "a drafted pocket", drafted_pocket(), [8.0, -11.0, 200.0];
    a_pocket_down_to_a_hill_tilted_keeps_off_it: "a hill", hill(30.0, 24), [15.0, 12.0, -50.0];
    a_pocket_down_to_a_round_part_tilted_keeps_off_it: "a round part", counterbore(true), [0.0, 25.0, 12.5];
    a_pocket_down_to_a_block_tilted_past_its_side_keeps_off_it: "a block with a pocket", plate_with_pocket(), [160.0, 10.0, 71.0];
}
