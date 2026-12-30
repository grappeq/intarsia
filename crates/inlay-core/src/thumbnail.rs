//! A small picture of a design, for the list of projects: the stock's
//! outline and the shapes on it as one SVG path, in a box whose longer side
//! is [`SIDE`]. Points closer than a fraction of the box are left out, so
//! that a drawing of any size gives a path of a few kilobytes at most.

use serde::Serialize;

use crate::geom::{length, Point, Ring};
use crate::project::Design;

/// The longer side of the picture's box.
pub const SIDE: f64 = 100.0;
/// At most this many points in the path: past it, more are left out.
const MOST_POINTS: usize = 1200;
/// Points nearer than this to the last one kept are left out, at first.
const FIRST_STEP: f64 = 0.5;

/// The picture: the stock is `w` by `h`, the shapes are `d`, Y down, the
/// outer rings one way round and the holes the other, so that the nonzero
/// rule fills them as the drawing is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thumbnail {
    pub w: f64,
    pub h: f64,
    pub d: String,
    /// The open lines, as a path of its own to stroke and not to fill. Not
    /// written for a drawing without any.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub l: String,
}

/// The picture of a design; none for one without a size. The shapes of
/// hidden layers are left out, as the screens leave them out.
pub fn thumbnail(design: &Design) -> Option<Thumbnail> {
    let (width, height) = design.placed_size();
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return None;
    }
    let k = SIDE / width.max(height);
    let (w, h) = (width * k, height * k);
    let hidden: Vec<u32> = design.layers.iter().filter(|l| l.hidden).map(|l| l.id).collect();
    let place = |p: &Point| -> Point {
        let x = if design.mirror { design.width - p[0] } else { p[0] };
        [x * design.scale * k, h - p[1] * design.scale * k]
    };
    // Each ring turned the way the nonzero rule needs it, whichever way it
    // came: outers one way, holes the other.
    let rings: Vec<Ring> = design
        .regions
        .iter()
        .filter(|r| !hidden.contains(&r.layer) && !r.open)
        .flat_map(|r| std::iter::once((&r.outer, false)).chain(r.holes.iter().map(|hole| (hole, true))))
        .map(|(ring, hole)| {
            let mut placed: Ring = ring.iter().map(place).collect();
            if (area(&placed) > 0.0) != hole {
                placed.reverse();
            }
            placed
        })
        .collect();
    let mut lines: Vec<Vec<Point>> = design
        .regions
        .iter()
        .filter(|r| !hidden.contains(&r.layer) && r.open)
        .map(|r| r.outer.iter().map(place).collect())
        .collect();
    // The parts of the 3D models: the box round each, as a line that
    // comes back to where it began. The model itself is not at hand here,
    // only where its part lies and how large it is; and a part's place is
    // in the stock's millimetres, whatever the drawing's scale and mirror.
    lines.extend(design.models.iter().map(|model| {
        let [x0, y0, x1, y1] = model.bounds();
        [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]]
            .iter()
            .map(|p| [p[0] * k, h - p[1] * k])
            .collect()
    }));
    let mut step = FIRST_STEP;
    loop {
        let (d, points) = path(&rings, step);
        let (l, more) = line_path(&lines, step);
        if points + more <= MOST_POINTS || step > SIDE {
            return Some(Thumbnail { w: round(w), h: round(h), d, l });
        }
        step *= 2.0;
    }
}

/// The open lines as one path, thinned as the rings are, each from its
/// first point to its last: neither end is left out, and nothing closes it.
fn line_path(lines: &[Vec<Point>], step: f64) -> (String, usize) {
    let mut d = String::new();
    let mut count = 0;
    for line in lines {
        let mut kept: Vec<Point> = Vec::new();
        for p in line.iter().filter(|p| p[0].is_finite() && p[1].is_finite()) {
            match kept.last() {
                Some(last) if length(p[0] - last[0], p[1] - last[1]) < step => {}
                _ => kept.push(*p),
            }
        }
        // The line ends where it ends: its last point stands in for one
        // kept just short of it.
        if let Some(end) = line.iter().rev().find(|p| p[0].is_finite() && p[1].is_finite()) {
            if kept.len() > 1 && kept[kept.len() - 1] != *end {
                let last = kept.len() - 1;
                kept[last] = *end;
            }
        }
        // A line shorter than a step each way is too small to see.
        if kept.len() < 2 {
            continue;
        }
        for (i, p) in kept.iter().enumerate() {
            d.push(if i == 0 { 'M' } else { 'L' });
            d.push_str(&number(p[0]));
            d.push(' ');
            d.push_str(&number(p[1]));
        }
        count += kept.len();
    }
    (d, count)
}

/// The rings as one path, each point nearer than `step` to the last one
/// kept left out, and a ring that comes to less than three points or fits
/// in a `step` left out whole. Gives the path and how many points it has.
fn path(rings: &[Ring], step: f64) -> (String, usize) {
    let mut d = String::new();
    let mut count = 0;
    for ring in rings {
        let kept = thin(ring, step);
        if kept.len() < 3 {
            continue;
        }
        for (i, p) in kept.iter().enumerate() {
            d.push(if i == 0 { 'M' } else { 'L' });
            d.push_str(&number(p[0]));
            d.push(' ');
            d.push_str(&number(p[1]));
        }
        d.push('Z');
        count += kept.len();
    }
    (d, count)
}

fn thin(ring: &[Point], step: f64) -> Vec<Point> {
    let (lo, hi) = ring.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| {
        ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
    });
    if ring.is_empty() || (hi[0] - lo[0]).max(hi[1] - lo[1]) < step {
        return Vec::new();
    }
    let mut kept: Vec<Point> = Vec::new();
    for p in ring {
        if !p[0].is_finite() || !p[1].is_finite() {
            continue;
        }
        match kept.last() {
            Some(last) if length(p[0] - last[0], p[1] - last[1]) < step => {}
            _ => kept.push(*p),
        }
    }
    // The ring closes on its first point: a last one on top of it adds nothing.
    while kept.len() > 1 {
        let (first, last) = (kept[0], kept[kept.len() - 1]);
        if length(first[0] - last[0], first[1] - last[1]) < step {
            kept.pop();
        } else {
            break;
        }
    }
    kept
}

/// Twice the signed area of a ring: below zero for an outer ring of the
/// picture, above for a hole, with Y down.
fn area(ring: &[Point]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// A number with one decimal at most, as short as it goes: "12", "3.5", "-0.2".
fn number(v: f64) -> String {
    let r = round(v);
    let r = if r == 0.0 { 0.0 } else { r };
    if r.fract() == 0.0 {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{DesignRegion, Layer};

    fn square(id: u32, x: f64, y: f64, side: f64) -> DesignRegion {
        DesignRegion {
            open: false,
            id,
            color: None,
            layer: 0,
            outer: vec![[x, y], [x + side, y], [x + side, y + side], [x, y + side]],
            holes: vec![],
            feature: None,
        }
    }

    fn design(regions: Vec<DesignRegion>) -> Design {
        Design { source_name: "t.svg".into(), width: 200.0, height: 100.0, scale: 1.0, mirror: false, regions, layers: vec![], models: vec![], laid_mirror: false }
    }

    #[test]
    fn fits_the_longer_side_and_turns_y_down() {
        let t = thumbnail(&design(vec![square(1, 0.0, 0.0, 20.0)])).unwrap();
        assert_eq!((t.w, t.h), (100.0, 50.0));
        // Y up at the bottom left becomes Y down: the square sits at the foot of the box.
        assert_eq!(t.d, "M0 50L10 50L10 40L0 40Z");
    }

    #[test]
    fn the_parts_of_models_are_the_boxes_round_them_drawn_as_lines() {
        use crate::project::{PlacedModel, Up};
        let part = |id: u32, at: [f64; 2], turn: f64| PlacedModel {
            id,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "bracket.step".into(),
            body: None,
            up: Up::PlusZ,
            tilt: None,
            scale: 1.0,
            turn,
            at,
            lift: 0.0,
            size: [40.0, 20.0, 6.0],
        };
        let mut d = design(vec![square(1, 0.0, 0.0, 20.0)]);
        d.models = vec![part(1, [100.0, 40.0], 0.0)];
        let t = thumbnail(&d).unwrap();
        // The shape is as without the part.
        assert_eq!(t.d, "M0 50L10 50L10 40L0 40Z");
        // The stock is 200 by 100 and the picture 100 by 50: a part 40 by 20
        // at (100, 40) is a box 20 by 10 at (50, 20) from the bottom, drawn
        // round to where it began.
        assert_eq!(t.l, "M50 30L70 30L70 20L50 20L50 30");

        // Turned a quarter its box is 20 by 40, and a drawing's scale and
        // mirror do not move it: its place is in the stock's millimetres.
        let mut turned = design(vec![]);
        turned.width = 100.0;
        turned.height = 50.0;
        turned.scale = 2.0;
        turned.mirror = true;
        turned.models = vec![part(1, [100.0, 40.0], 90.0)];
        assert_eq!(thumbnail(&turned).unwrap().l, "M50 30L60 30L60 10L50 10L50 30");

        // Two parts are two boxes, and a design with parts alone has a picture.
        let mut two = design(vec![]);
        two.models = vec![part(1, [0.0, 0.0], 0.0), part(2, [100.0, 40.0], 0.0)];
        let t = thumbnail(&two).unwrap();
        assert_eq!(t.d, "");
        assert_eq!(t.l.matches('M').count(), 2);
    }

    #[test]
    fn open_lines_are_a_path_of_their_own_that_nothing_closes() {
        let line = |id: u32, layer: u32, outer: Vec<Point>| DesignRegion { open: true, id, color: None, layer, outer, holes: vec![], feature: None };
        let mut d = design(vec![
            square(1, 0.0, 0.0, 20.0),
            line(2, 0, vec![[40.0, 0.0], [40.0, 20.0], [60.0, 20.0]]),
            line(3, 7, vec![[100.0, 0.0], [120.0, 0.0]]),
            line(4, 0, vec![[80.0, 0.0], [80.05, 0.0]]),
        ]);
        d.layers = vec![Layer { id: 7, name: "Hidden".into(), hidden: true, locked: false, color: None, model: None }];
        let t = thumbnail(&d).unwrap();
        // The shapes are as without the lines; the lines stand beside them, the hidden and the tiny one left out.
        assert_eq!(t.d, "M0 50L10 50L10 40L0 40Z");
        assert_eq!(t.l, "M20 50L20 40L30 40");
        let json = serde_json::to_string(&t).unwrap();
        assert!(json.contains("\"l\":\"M20 50L20 40L30 40\""), "{json}");
        // A drawing without lines says nothing of them.
        let plain = serde_json::to_string(&thumbnail(&design(vec![square(1, 0.0, 0.0, 20.0)])).unwrap()).unwrap();
        assert!(!plain.contains("\"l\""), "{plain}");
        // A line ends at its last point, also where that lies within a step of the one before.
        let ends = thumbnail(&design(vec![line(2, 0, vec![[0.0, 0.0], [100.0, 0.0], [100.6, 0.0]])])).unwrap();
        assert_eq!(ends.l, "M0 50L50.3 50");
        // A drawing of lines only still has its picture.
        let only = thumbnail(&design(vec![line(2, 0, vec![[0.0, 0.0], [200.0, 100.0]])])).unwrap();
        assert_eq!((only.d.as_str(), only.l.as_str()), ("", "M0 50L100 0"));
    }

    #[test]
    fn scales_and_mirrors_as_the_stock_does() {
        let mut d = design(vec![square(1, 0.0, 0.0, 20.0)]);
        d.scale = 2.0;
        d.mirror = true;
        let t = thumbnail(&d).unwrap();
        assert_eq!((t.w, t.h), (100.0, 50.0));
        // Mirrored, the square is at the right end of the stock, and turned as one that is not.
        assert_eq!(t.d, "M100 40L90 40L90 50L100 50Z");
    }

    #[test]
    fn keeps_holes_and_leaves_out_hidden_layers_and_specks() {
        let mut framed = square(1, 0.0, 0.0, 100.0);
        framed.holes = vec![vec![[25.0, 25.0], [25.0, 75.0], [75.0, 75.0], [75.0, 25.0]]];
        let mut hidden = square(2, 150.0, 0.0, 20.0);
        hidden.layer = 7;
        let speck = square(3, 120.0, 0.0, 0.1);
        let mut d = design(vec![framed, hidden, speck]);
        d.layers = vec![Layer { id: 7, name: "Hidden".into(), hidden: true, locked: false, color: None, model: None }];
        let t = thumbnail(&d).unwrap();
        assert_eq!(t.d.matches('M').count(), 2, "{}", t.d);
        assert!(t.d.contains("M12.5 37.5L12.5 12.5L37.5 12.5L37.5 37.5Z"), "{}", t.d);
    }

    #[test]
    fn turns_rings_the_way_the_fill_needs_whichever_way_they_came() {
        // A hole wound as its outer ring is, and an outer ring wound as a hole.
        let mut framed = square(1, 0.0, 0.0, 100.0);
        framed.holes = vec![vec![[25.0, 25.0], [75.0, 25.0], [75.0, 75.0], [25.0, 75.0]]];
        let mut backwards = square(2, 150.0, 0.0, 20.0);
        backwards.outer.reverse();
        let t = thumbnail(&design(vec![framed, backwards])).unwrap();
        let rings: Vec<Vec<Point>> = t
            .d
            .split('Z')
            .filter(|ring| !ring.is_empty())
            .map(|ring| {
                ring.split(['M', 'L'])
                    .filter(|p| !p.is_empty())
                    .map(|p| {
                        let v: Vec<f64> = p.split(' ').map(|n| n.parse().unwrap()).collect();
                        [v[0], v[1]]
                    })
                    .collect()
            })
            .collect();
        let signs: Vec<bool> = rings.iter().map(|ring| area(ring) > 0.0).collect();
        // The outer rings one way, the hole the other.
        assert_eq!(signs, vec![false, true, false], "{}", t.d);
    }

    #[test]
    fn a_dense_outline_stays_small() {
        let circle: Ring = (0..20_000)
            .map(|i| {
                let a = i as f64 / 20_000.0 * std::f64::consts::TAU;
                [100.0 + 50.0 * a.cos(), 50.0 + 50.0 * a.sin()]
            })
            .collect();
        let region = DesignRegion { open: false, id: 1, color: None, layer: 0, outer: circle, holes: vec![], feature: None };
        let t = thumbnail(&design(vec![region])).unwrap();
        let points = t.d.matches(['M', 'L']).count();
        assert!(points > 50 && points <= MOST_POINTS, "{points}");
        assert!(t.d.len() < 16_000);
    }

    #[test]
    fn many_shapes_are_thinned_until_they_fit_and_the_smallest_go() {
        let regions: Vec<DesignRegion> = (0..3000).map(|i| square(i, (i % 60) as f64 * 3.0, (i / 60) as f64 * 2.0, 1.5)).collect();
        let t = thumbnail(&design(regions)).unwrap();
        assert!(t.d.matches(['M', 'L']).count() <= MOST_POINTS);
    }

    #[test]
    fn none_without_a_size() {
        let mut d = design(vec![]);
        d.width = 0.0;
        assert_eq!(thumbnail(&d), None);
        assert_eq!(thumbnail(&design(vec![])).map(|t| t.d), Some(String::new()));
    }
}
