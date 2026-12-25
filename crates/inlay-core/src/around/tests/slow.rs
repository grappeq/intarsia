//! A second, slow reckoning of a cut, written apart from the first: the bar
//! as fine points, each asked at fine moments whether the tool held it.

use super::*;

/// The way between two moments, and between two points of a line, mm.
const MOMENT: f64 = 0.02;
pub(super) const POINT: f64 = 0.01;

/// The tool at one moment, and the bar's angle.
struct Moment {
    tip: P3,
    sin: f64,
    cos: f64,
}

pub(crate) struct Slow<'a> {
    shape: Shape,
    tool: &'a ToolProfile,
    moments: Vec<Moment>,
    /// The moment that held the last point asked by [`Slow::held`].
    last: std::cell::Cell<usize>,
}

impl Slow<'_> {
    pub(crate) fn of<'a>(shape: Shape, tool: &'a ToolProfile, strokes: &[Stroke]) -> Slow<'a> {
        let mut moments = Vec::new();
        for Stroke { from, to, turned } in strokes {
            let way: f64 = (0..3).map(|k| (to[k] - from[k]).abs()).sum::<f64>() + (turned[1] - turned[0]).abs() * std::f64::consts::PI / 180.0 * shape.swept() / 2.0;
            let count = (way / MOMENT).ceil().max(1.0) as usize;
            for k in 0..=count {
                let t = k as f64 / count as f64;
                let mix = |a: f64, b: f64| a * (1.0 - t) + b * t;
                let angle = mix(turned[0], turned[1]) * std::f64::consts::PI / 180.0;
                moments.push(Moment { tip: [0, 1, 2].map(|i| mix(from[i], to[i])), sin: angle.sin(), cos: angle.cos() });
            }
        }
        Slow { shape, tool, moments, last: Default::default() }
    }

    /// Whether the bar as it first lay has the point `y` to the back and `z`
    /// up from the axis.
    fn in_bar(&self, y: f64, z: f64) -> bool {
        match self.shape {
            Shape::Rectangular { deep, thick } => 2.0 * y.abs() <= deep + 1e-9 && 2.0 * z.abs() <= thick + 1e-9,
            Shape::Round { diameter } => 2.0 * y.hypot(z) <= diameter + 1e-9,
        }
    }

    /// Whether the tool, `wider` mm larger all over, holds the point then.
    /// The bar turns so that what was at the back comes up.
    fn holds(&self, m: &Moment, x: f64, y: f64, z: f64, wider: f64) -> bool {
        let (back, up) = (y * m.cos - z * m.sin, y * m.sin + z * m.cos);
        let from_middle = ((x - m.tip[0]).powi(2) + (back - m.tip[1]).powi(2)).sqrt() - wider;
        let over_tip = up - m.tip[2] + wider;
        from_middle <= self.tool.radius && over_tip >= 0.0 && self.tool.height(from_middle.max(0.0)).is_some_and(|under| over_tip >= under)
    }

    /// Whether the tool, `wider` mm larger all over, ever held the point.
    pub(crate) fn held(&self, x: f64, y: f64, z: f64, wider: f64) -> bool {
        // What held the point before most likely holds this one.
        let (last, count) = (self.last.get(), self.moments.len());
        let mut near = (0..count).map(|k| (last + k + count - count.min(32)) % count);
        let found = near.find(|i| self.holds(&self.moments[*i], x, y, z, wider));
        found.inspect(|i| self.last.set(*i)).is_some()
    }

    /// How far out the furthest point is that stands on the line in the
    /// direction `degrees` at `x` along the bar, by a tool `wider`.
    pub(super) fn distance(&self, x: f64, degrees: f64, wider: f64) -> f64 {
        let angle = degrees * std::f64::consts::PI / 180.0;
        let mut last = 0;
        for k in (0..=(self.shape.swept() / 2.0 / POINT) as usize).rev() {
            let r = k as f64 * POINT;
            let (y, z) = (r * angle.sin(), r * angle.cos());
            if !self.in_bar(y, z) {
                continue;
            }
            // What held the point before most likely holds this one.
            let count = self.moments.len();
            let near = (0..64).flat_map(|d| [last + d, (last + count - d) % count]).map(|i| i % count);
            match near.chain(0..count).find(|i| self.holds(&self.moments[*i], x, y, z, wider)) {
                Some(at) => last = at,
                None => return r,
            }
        }
        0.0
    }
}

/// Holds the round stock of `strokes` against the slow reckoning, on lines
/// all over it: a case to a test.
///
/// Every moment of the move is within half of [`MOMENT`] of one asked, so a
/// tool larger by that holds all the tool ever held: the stock never stands
/// nearer in than that leaves. Every moment is within a quarter of a cell of
/// one of the stamps, so what a tool smaller by that holds a stamp holds: the
/// stock stands no further out than that leaves.
pub(super) fn agrees(shape: Shape, tool: &ToolProfile, strokes: &[Stroke]) {
    const CELL: f64 = 0.2;
    let (fresh, stock) = cut(shape, 24.0, CELL, tool, strokes);
    let slow = Slow::of(shape, tool, strokes);
    let (mut lines, mut near) = (0, 0);
    for row in (0..stock.map().ny).step_by(3) {
        for column in (0..stock.map().nx).step_by(2) {
            let (x, degrees) = (stock.map().centre(column, 0)[0], stock.direction(row));
            let is = stock.at(column, row);
            let least = slow.distance(x, degrees, MOMENT / 2.0 + 1e-3);
            assert!(is > least - 1e-4, "at {x:.2}, {degrees:.2}: {is}, and no less than {least} stands");
            let most = slow.distance(x, degrees, -CELL / 4.0 - 1e-3);
            assert!(is < most + POINT + 1e-3, "at {x:.2}, {degrees:.2}: {is}, and {most} at most stands");
            if is < fresh.at(column, row) - 0.1 {
                lines += 1;
                near += usize::from((is - slow.distance(x, degrees, 0.0)).abs() < CELL / 2.0);
            }
        }
    }
    println!("{lines} lines cut, {near} of them within half a cell");
    assert!(lines > 100, "{lines} lines cut");
    assert!(near * 100 >= lines * 97, "{near} of {lines} within half a cell");
}

/// The slow reckoning itself, where the answer is known.
#[test]
fn the_slow_reckoning_says_what_is_known() {
    let tool = ToolProfile::flat(6.0);
    let slow = Slow::of(ROUND, &tool, &[turned([12.0, 0.0, 4.0], 0.0, 90.0)]);
    assert!((slow.distance(12.0, 45.0, 0.0) - 4.0).abs() < 2.0 * POINT);
    assert_eq!(slow.distance(12.0, 225.0, 0.0), 10.0);
    assert_eq!(slow.distance(15.1, 45.0, 0.0), 10.0);
    // At the end of the turn a line 30 past it is gone from 4.62 to 6 alone.
    assert_eq!(slow.distance(12.0, 120.0, 0.0), 10.0);
}
