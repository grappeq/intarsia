//! Each stock of a bar cut both ways, held against the slow reckoning: never
//! less than stands, and no more than the rounding above it.

use super::*;

const CELL: f64 = 0.4;
/// Slabs of the bar in the turned cuts and the slots, and beside them.
const SLABS: [f64; 3] = [4.2, 6.2, 9.4];
/// By how much a tool larger than it was holds all it held on its way, and one
/// smaller nothing that the stamps leave (`around::tests::slow`).
const ALL: f64 = 0.011;
const SURE: f64 = -CELL / 4.0 - 1e-3;

/// What stands of a slab of the bar, by a tool `wider` than it was.
struct Slab<'a> {
    bar: &'a Bar,
    slow: Vec<Slow<'a>>,
    x: f64,
    wider: f64,
    /// Whether a point stands with any the turned cuts left further out on its
    /// line from the axis, which is all a round stock can say.
    lines: bool,
}

impl Slab<'_> {
    /// Whether the cuts that turned took the point of the bar as it first lay.
    fn taken(&self, [y, z]: [f64; 2]) -> bool {
        let held = |by: f64| self.slow.iter().any(|slow| slow.held(self.x, y * by, z * by, self.wider));
        let out = y.hypot(z);
        let roof = self.bar.section.roof_over(y.atan2(z).to_degrees(), 0.0, 0.0);
        let further = if self.lines { ((roof - out) / 0.1).max(0.0) as usize } else { 0 };
        (0..=further).all(|k| held((out + 0.1 * k as f64) / out))
    }

    /// Whether the point `[u, v]` stands, as seen at `degrees` from the axis.
    fn stands(&self, degrees: f64, at: [f64; 2]) -> bool {
        // What is within a hair of a surface is not said to stand.
        const HAIR: f64 = 1e-3;
        let [y, z] = seen(-degrees, at);
        y.hypot(z) + HAIR < self.bar.section.roof_over(y.atan2(z).to_degrees(), 0.0, 0.0)
            && self.bar.cuts.iter().all(|view| {
                let [u, v] = seen(view.angle, [y, z]);
                let high = self.bar.section.seen(view.angle)[1] / 2.0;
                [u - HAIR, u + HAIR].into_iter().all(|u| view.map.sample(self.x, u).is_none_or(|z| v + HAIR < f64::from(z) + high))
            })
            && !self.taken([y, z])
    }
}

impl Bar {
    fn slab(&self, x: f64, wider: f64, lines: bool) -> Slab<'_> {
        Slab { lines, bar: self, slow: self.turned.iter().map(|(tool, strokes)| Slow::of(self.section, tool, strokes)).collect(), x, wider }
    }

    /// Holds the view at `degrees`: no point stands above what it says, and
    /// where it is lower than the bar uncut one stands within two cells of it.
    fn holds_flat(&self, degrees: f64) {
        const FINE: i32 = 3;
        let (said, fresh) = (self.seen(degrees), self.fresh(degrees));
        let (map, high) = (&said.map, self.section.seen(degrees)[1] / 2.0);
        let step = CELL / f64::from(FINE);
        let reach = -2 * FINE..=2 * FINE;
        let mut round: Vec<[f64; 2]> = reach.clone().flat_map(|a| reach.clone().map(move |b| [a, b].map(|n| f64::from(n) * step))).collect();
        round.retain(|[a, b]| a.hypot(*b) <= 2.0 * CELL + 1e-9);
        round.sort_by(|[a, b], [c, d]| a.hypot(*b).total_cmp(&c.hypot(*d)));
        let mut lower = 0;
        for x in SLABS {
            let i = map.column_of(x) as usize;
            let x = map.centre(i, 0)[0];
            let (all, sure) = (self.slab(x, ALL, false), self.slab(x, SURE, true));
            for j in 0..map.ny {
                let top = f64::from(map.at(i, j)) + high;
                for k in 0..FINE {
                    let u = map.start[1] + j as f64 * CELL + (f64::from(k) + 0.5) * step;
                    let mut v = top + 2e-3;
                    while v < high {
                        assert!(!all.stands(degrees, [u, v]), "seen at {degrees}, {x} along: {top} said at {u}, and {v} stands");
                        v += step / 2.0;
                    }
                }
                if map.at(i, j) < fresh.map.at(i, j) - 0.05 && top > -high + 0.05 {
                    lower += 1;
                    let u = map.centre(i, j)[1];
                    assert!(round.iter().any(|[a, b]| sure.stands(degrees, [u + a, top + b])), "seen at {degrees}, {x} along: {top} said at {u}, and nothing stands by it");
                }
            }
        }
        assert!(lower > 5, "seen at {degrees}: {lower} cells lower");
    }

    /// Holds the round stock, line by line: no point of a line stands further
    /// out than it says, and one does within half a cell under that.
    fn holds_round(&self) {
        let said = self.around();
        let fresh = Around::uncut(self.section, self.size[0], CELL);
        let mut lower = 0;
        for x in SLABS {
            let i = said.map().column_of(x) as usize;
            let x = said.map().centre(i, 0)[0];
            let (all, sure) = (self.slab(x, ALL, false), self.slab(x, SURE, false));
            for row in 0..said.map().ny {
                let (is, degrees) = (said.at(i, row), said.direction(row));
                let mut out = is + 2e-3;
                while out < said.sweeps() {
                    assert!(!all.stands(degrees, [0.0, out]), "{x} along at {degrees}: {is} said, and {out} stands");
                    out += 0.05;
                }
                if is < fresh.at(i, row) - 0.05 && is > 0.0 {
                    lower += 1;
                    let near = (0..=40).any(|k| sure.stands(degrees, [0.0, is - f64::from(k) * CELL / 80.0]));
                    assert!(near, "{x} along at {degrees}: {is} said, and nothing stands close under it");
                }
            }
        }
        assert!(lower > 20, "{lower} lines lower");
    }

    /// Both, from quarter angles and slants. Not from 30, where the last slot
    /// is cut: a view shows what the others took under its own cut only once
    /// something was cut from elsewhere since.
    fn holds(&self) {
        self.holds_round();
        for degrees in [0.0, 30.5, 90.0, 137.0, 270.0] {
            self.holds_flat(degrees);
        }
    }
}

/// A slot at 0 and one at 90 alone, a stretch that turns after them, and a
/// slot at 30 after that.
fn both_ways(section: Shape, tool: &ToolProfile, strokes: &[Stroke]) {
    let mut bar = Bar::new(section, 12.0, CELL);
    bar.slot([5.0, -20.0], [5.0, -2.3], 3.7);
    bar.turn(90.0);
    bar.slot([3.0, 2.6], [7.0, 2.6], 4.4);
    bar.holds_round();
    bar.round(tool, strokes);
    bar.holds();
    bar.turn(30.0);
    bar.slot([6.0, -3.1], [20.0, -3.1], 2.9);
    bar.holds();
}

macro_rules! cases {
    ($($name:ident: $section:expr, $tool:expr, $strokes:expr;)*) => {
        $(#[test]
        fn $name() {
            both_ways($section, &$tool, &$strokes);
        })*
    };
}

/// Along the bar and round it together.
fn helix() -> Stroke {
    Stroke { from: [2.0, 0.0, 5.0], to: [8.0, 0.0, 5.0], turned: [0.0, 500.0] }
}

/// Right across the bar, standing at an angle.
fn across(z: f64, angle: f64) -> Stroke {
    Stroke { from: [5.5, -18.0, z], to: [5.5, 18.0, z], turned: [angle; 2] }
}

cases! {
    a_flat_bar_turned_on_the_axis: flat(), ToolProfile::flat(6.0), [turn_under([5.5, 0.0, 5.3], 20.0, 250.0)];
    a_round_bar_turned_on_the_axis: round_bar(), ToolProfile::flat(6.0), [turn_under([5.5, 0.0, 5.3], 20.0, 250.0)];
    a_flat_bar_turned_beside_the_axis: flat(), ToolProfile::flat(6.0), [turn_under([5.5, 4.0, 3.0], 200.0, 20.0)];
    a_round_bar_turned_beside_the_axis: round_bar(), ToolProfile::ball(6.0), [turn_under([5.5, 4.0, 3.0], 200.0, 20.0)];
    a_flat_bar_along_a_helix: flat(), ToolProfile::ball(6.0), [helix()];
    a_round_bar_along_a_helix: round_bar(), ToolProfile::v_bit(8.0, 0.0, 60.0), [helix()];
    // Two flats, the bar standing for each: they meet in an edge, which lies
    // between two lines of the round stock.
    a_flat_bar_with_an_edge_between_two_flats: flat(), ToolProfile::flat(6.0), [across(6.1, 41.3), across(5.7, 131.3)];
    a_round_bar_with_an_edge_between_two_flats: round_bar(), ToolProfile::flat(6.0), [across(6.1, 221.0), across(5.7, 305.0)];
}
