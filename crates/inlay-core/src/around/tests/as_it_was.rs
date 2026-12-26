//! A cut taken as it was before any line was passed by: at each place of a move
//! every line under the tool looked at, in both copies of the bar. The cut as it is
//! taken now leaves the same numbers and the same gaps, to the bit.

use super::super::cutting::Gaps;
use super::*;
use crate::views::walk::{Bar, View};

const THIN: Shape = Shape::Round { diameter: 5.0 };
const THICK: Shape = Shape::Round { diameter: 23.0 };

/// One copy of the bar and the gaps in its lines.
pub(in crate::around) struct AsItWas {
    pub(in crate::around) stock: Around,
    pub(in crate::around) gaps: Gaps,
}

impl AsItWas {
    pub(in crate::around) fn new(stock: &Around) -> AsItWas {
        AsItWas { stock: stock.clone(), gaps: Gaps::none(stock.map.z.len() + stock.corners.len()) }
    }

    /// Takes what the body holds at one place.
    pub(in crate::around) fn stamp(&mut self, body: &Body, tip: P3, turned: f64) -> bool {
        let Around { map, sweeps, directions, corners, .. } = &mut self.stock;
        let (sweeps, z, gaps, of_map) = (*sweeps, &mut map.z, &mut self.gaps, map.nx * map.ny);
        let lines = Lines { nx: map.nx, rows: map.ny, cell: map.cell, start: map.start[0], sweeps, directions };
        let mut taken = false;
        lines.under(body, tip, turned, |index, ray, beside| {
            let z = if index < of_map { &mut z[index] } else { &mut corners[index - of_map] };
            let stood = out(sweeps, *z);
            let mut stands = stood;
            body.held(ray, beside, tip, stood, |lo, hi| taken |= gaps.take(index, &mut stands, lo, hi));
            if stands < stood {
                *z = z.min((stands - sweeps) as f32);
            }
        });
        taken
    }

    pub(in crate::around) fn held(&self, body: &Body, tip: P3, turned: f64) -> Option<Held> {
        self.stock.most_held(Some(&self.gaps), body, tip, turned, |_, _| true)
    }

    pub(in crate::around) fn held_along(&self, body: &Body, stroke: &Stroke) -> Option<Held> {
        most(self.stock.stamps(stroke).filter_map(|(tip, turned)| self.held(body, tip, turned)))
    }

    pub(in crate::around) fn untouched_along(&self, body: &Body, stroke: &Stroke) -> Option<Held> {
        let counts = |index: usize, end: bool| end && self.stock.untouched(&self.gaps, index);
        most(self.stock.stamps(stroke).filter_map(|(tip, turned)| self.stock.most_held(Some(&self.gaps), body, tip, turned, counts)))
    }

    pub(in crate::around) fn cut(&mut self, tool: &ToolProfile, stroke: &Stroke) -> bool {
        let places: Vec<(P3, f64)> = self.stock.stamps(stroke).collect();
        places.into_iter().fold(false, |taken, (tip, turned)| self.stamp(&Body::whole(tool), tip, turned) | taken)
    }
}

pub(in crate::around) fn bits(stock: &Around) -> Vec<u32> {
    stock.map.z.iter().chain(&stock.corners).map(|z| z.to_bits()).collect()
}

/// Whether a stretch being cut holds the bar as the plain one does, line by line: how
/// far out each stands, and what is gone further in. Of the lines `counts` says.
pub(in crate::around) fn same_as(cutting: &Cutting, plain: &AsItWas, counts: impl Fn(usize) -> bool, what: &str) {
    let (now, was) = (bits(cutting.stock()), bits(&plain.stock));
    for line in (0..now.len()).filter(|line| counts(*line)) {
        assert_eq!(now[line], was[line], "{what}: line {line}");
        let gaps = [cutting.gaps(), &plain.gaps].map(|gaps| gaps.of(line).collect::<Vec<_>>());
        assert_eq!(gaps[0], gaps[1], "{what}: the gaps of line {line}");
    }
    cutting.furthest_is_right();
}

pub(in crate::around) fn tools() -> [ToolProfile; 5] {
    [ToolProfile::flat(3.175), ToolProfile::ball(3.0), ToolProfile::v_bit(4.0, 0.3, 60.0), ToolProfile::v_bit(6.0, 0.0, 130.0), ToolProfile::corner_round(5.0, 1.5, 1.5)]
}

/// Moves of every kind over a bar that reaches `r`: down and round both ways, beside
/// the axis and over it, along with it turning and with it standing at a slant, down
/// a slope, and at the last right through.
fn strokes(r: f64) -> Vec<Stroke> {
    let mut at = ([5.03, 0.0, r + 1.0], 17.3);
    let mut all = Vec::new();
    let mut to = |tip: P3, by: f64| {
        let next = (tip, at.1 + by);
        all.push(Stroke { from: at.0, to: next.0, turned: [at.1, next.1] });
        at = next;
    };
    let z = 0.7 * r;
    to([5.03, 0.0, z], 0.0);
    to([5.03, 0.0, z], 372.0);
    to([8.4, 0.0, z - 0.1 * r], -521.0);
    to([8.4, 1.5875, z - 0.1 * r], 214.0);
    to([4.2, 1.5875, z - 0.2 * r], 733.0);
    to([4.2, -1.1, z - 0.2 * r], -95.0);
    to([4.2, -1.1, z - 0.3 * r], 402.0);
    to([12.9, 0.4, z - 0.3 * r], 0.0);
    to([12.9, 0.4, r + 1.0], 41.0);
    to([12.9, 0.4, 0.45 * r], 0.0);
    to([3.3, -0.9 * r, 0.6 * r], 0.0);
    to([10.1, 0.0, 0.3 * r], 11.0);
    to([10.1, 0.0, 0.001], 1003.0);
    to([10.6, 0.0, 0.0], 380.0);
    to([10.6, 0.0, -0.2], 90.0);
    all
}

/// Two copies, the first of them lowered by flats cut at fixed angles.
fn two(shape: Shape, cell: f64) -> [Around; 2] {
    let own = Around::uncut(shape, 16.0, cell);
    let flat = |angle: f64, from: f64, to: f64, down: f64| -> View {
        let mut view = Bar { len: 16.0, cell, section: shape }.fresh(angle);
        view.map.cut(&ToolProfile::flat(3.0), [from, 0.6, -down], [to, -0.4, -down]);
        view
    };
    let views = [flat(0.0, 2.0, 7.0, 0.9), flat(77.0, 6.0, 11.0, 1.3)];
    let mut stock = own.clone();
    stock.lower_by(shape, &views.iter().collect::<Vec<_>>());
    [stock, own]
}

fn is_as_it_was(shape: Shape, tool: usize) {
    let tool = &tools()[tool];
    let [mut stock, mut own] = two(shape, 0.2);
    let differ: Vec<bool> = bits(&stock).iter().zip(bits(&own)).map(|(a, b)| *a != b).collect();
    assert!(differ.contains(&true) && differ.contains(&false));
    let (before, whole) = (stock.clone(), own.clone());
    let mut plain = [&stock, &own].map(AsItWas::new);
    let strokes = strokes(shape.swept() / 2.0);
    let mut kept = None;
    let mut cutting = Cutting::beside(&mut stock, &mut own);
    for (k, stroke) in strokes.iter().enumerate() {
        let [stood, alone] = &mut plain;
        assert_eq!(cutting.cut(tool, stroke), stood.cut(tool, stroke), "{tool:?}: whether move {k} took any");
        alone.cut(tool, stroke);
        same_as(&cutting, stood, |_| true, &format!("{tool:?}, move {k}"));
        same_as(cutting.own().unwrap(), alone, |line| differ[line], &format!("{tool:?}, move {k}, by itself"));
        // On every other line the second copy is what the first one is.
        let (first, second) = (bits(cutting.stock()), bits(&alone.stock));
        assert!((0..first.len()).all(|line| differ[line] || first[line] == second[line]), "{tool:?}, move {k}");
        if k == 6 {
            kept = Some(cutting.stock().clone());
        }
    }
    assert!(bits(&own).iter().zip(bits(&whole)).zip(&differ).all(|((now, was), differ)| *differ || *now == was));
    assert_ne!(stock, before);

    // From a point that was kept the rest is cut as it was: gaps are let go there.
    let mut again = kept.unwrap();
    let mut plain = AsItWas::new(&again);
    let mut cutting = again.cutting();
    for stroke in &strokes[7..] {
        assert_eq!(cutting.cut(tool, stroke), plain.cut(tool, stroke));
        same_as(&cutting, &plain, |_| true, &format!("{tool:?}, from a kept point"));
    }
}

macro_rules! as_it_was {
    ($($name:ident: $shape:expr, $tool:expr;)*) => { $(#[test] fn $name() { is_as_it_was($shape, $tool); })* };
}

as_it_was! {
    a_flat_mill_on_a_thin_bar: THIN, 0;
    a_flat_mill_on_a_thick_bar: THICK, 0;
    a_flat_mill_on_a_flat_bar: FLAT_BAR, 0;
    a_ball_on_a_thin_bar: THIN, 1;
    a_ball_on_a_thick_bar: THICK, 1;
    a_ball_on_a_flat_bar: FLAT_BAR, 1;
    a_v_bit_on_a_thin_bar: THIN, 2;
    a_v_bit_on_a_thick_bar: THICK, 2;
    a_wide_v_bit_on_a_flat_bar: FLAT_BAR, 3;
    a_rounding_bit_on_a_thin_bar: THIN, 4;
    a_rounding_bit_on_a_flat_bar: FLAT_BAR, 4;
}

/// Where the two copies are the same none is cut a second time.
#[test]
fn two_copies_that_are_the_same_are_cut_once() {
    let [mut stock, mut own] = [(); 2].map(|_| Around::uncut(ROUND, 12.0, 0.2));
    assert!(Cutting::beside(&mut stock, &mut own).own().is_none());
}
