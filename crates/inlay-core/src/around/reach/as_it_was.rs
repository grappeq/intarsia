//! What the holder asks as it was, every line under the holder and the spindle gone
//! through, against what it asks as it is: the same to the bit.

use super::*;
use crate::around::tests::as_it_was::tools;
use crate::around::Stroke;
use crate::lathe::tests::shapes::Chance;
use crate::views::Shape;

/// [`Reach::least`] before any line under the spindle alone was passed by.
pub(in crate::around) fn least_as_it_was(reach: &mut Reach, stock: &Around, over: &Over, tip: P3, turned: f64, least: f64) -> f64 {
    let columns = reach.columns(stock, tip[0], tip[0], over.radius());
    if columns.is_empty() {
        return least;
    }
    let (nx, rows, sweeps) = (stock.map.nx, stock.map.ny, stock.sweeps);
    let furthest = reach.along[columns.clone()].iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if out(sweeps, furthest) - tip[2] + CLEARANCE <= least + HAIR {
        return least;
    }
    reach.since += 1;
    if reach.since >= RECOUNT {
        reach.since = 0;
        reach.count_columns(stock, columns.clone());
    }
    let turned = turned.rem_euclid(360.0);
    let (ts, tc) = turned.to_radians().sin_cos();
    let half_block = (BLOCK as f64 / 2.0) * 360.0 / rows as f64;
    let mut most = least;
    for by in 0..reach.tops.len() / reach.blocks_x {
        let rows = reach.rows(stock, by);
        // The nearest to straight up any row of the block is.
        let half_block = if by < reach.round { half_block } else { 0.0 };
        let middle = stock.direction(rows.start) + half_block - turned;
        let off = ((middle + 180.0).rem_euclid(360.0) - 180.0).abs();
        let steep = (off - half_block).max(0.0).to_radians().cos().max(0.0);
        for bx in columns.clone() {
            let top = out(sweeps, reach.tops[by * reach.blocks_x + bx]);
            if top * steep - tip[2] + CLEARANCE <= most + HAIR {
                continue;
            }
            for row in rows.clone() {
                let [rs, rc] = stock.directions[row];
                let (s, c) = (rs * tc - rc * ts, rc * tc + rs * ts);
                for i in bx * BLOCK..((bx + 1) * BLOCK).min(nx) {
                    let stands = stock.at(i, row);
                    if stands * c.max(0.0) - tip[2] + CLEARANCE <= most {
                        continue;
                    }
                    let beside = stock.map.centre(i, 0)[0] - tip[0];
                    // The highest of the line within `radius` of the tool.
                    let under = |radius: f64| {
                        let half = radius * radius - beside * beside;
                        if half < 0.0 {
                            return None;
                        }
                        let half = half.sqrt();
                        let [near, far] = if s.abs() < 1e-9 {
                            if tip[1].abs() > half {
                                return None;
                            }
                            [0.0, stands]
                        } else {
                            let (a, b) = ((tip[1] - half) / s, (tip[1] + half) / s);
                            [a.min(b).max(0.0), a.max(b).min(stands)]
                        };
                        (near <= far && stands > 0.0).then_some(if c > 0.0 { far * c } else { near * c })
                    };
                    if let Some(height) = under(over.holder) {
                        most = most.max(height - tip[2] + CLEARANCE);
                    }
                    if let Some((tall, radius)) = over.spindle {
                        if let Some(height) = under(radius) {
                            most = most.max(height - tip[2] + CLEARANCE - tall);
                        }
                    }
                }
            }
        }
    }
    most
}

/// A bar with its last cut not taken yet, and with it.
struct Late<'a> {
    before: &'a Around,
    after: &'a Around,
}

impl Bar for Late<'_> {
    fn laid(&self) -> &Around {
        self.before
    }

    fn stands(&mut self) -> &Around {
        self.after
    }
}

const LEN: f64 = 24.0;

/// A cut by chance, which leaves some of the bar.
fn stroke(chance: &mut Chance, r: f64) -> Stroke {
    let mut at = || [chance.between(-2.0, LEN + 2.0), [0.0, chance.between(-r, r)][usize::from(chance.next() < 0.3)], chance.between(0.2, 1.0) * r];
    let (from, to) = (at(), at());
    let turned = chance.between(0.0, 360.0);
    Stroke { from, to, turned: [turned, turned + chance.between(-500.0, 500.0)] }
}

/// A holder thinner than the mill's shank or up to as wide as the bar is long, with no
/// spindle, one so low that it settles what is asked, one far over the bar and one that is
/// narrower than the holder.
fn over(chance: &mut Chance, cell: f64, r: f64) -> Over {
    let spindle = (chance.next() < 0.8).then(|| ([chance.between(0.0, 0.5 * r), chance.between(4.0, 40.0)][usize::from(chance.next() < 0.3)], chance.between(1.0, 30.0)));
    let widest = [3.0, 13.0][usize::from(chance.next() < 0.5)];
    let holder = Holder { radius: chance.between(0.3, widest), spindle };
    Over::of(holder, [3.175, chance.between(0.5, 20.0)][usize::from(chance.next() < 0.5)], cell)
}

fn is_as_it_was(shape: Shape, seed: u64) {
    let mut chance = Chance(seed);
    let r = shape.swept() / 2.0;
    // Asks that ask more, those the spindle settles, and those that leave out lines under
    // the spindle alone.
    let (mut more, mut by_spindle, mut narrowed) = (0, 0, 0);
    for bar in 0..4 {
        let cell = [0.1, 0.17, 0.25, 0.4][bar];
        let mut after = Around::uncut(shape, LEN, cell);
        let mut reaches = [Reach::of(&after), Reach::of(&after)];
        for cut in 0..8 {
            let before = after.clone();
            let tool = &tools()[cut % 3];
            let cuts = stroke(&mut chance, r);
            after.cutting().cut(tool, &cuts);
            for _ in 0..6 {
                let over = over(&mut chance, cell, r);
                let alone = Over { spindle: None, ..over };
                let mut running = 0.0;
                for _ in 0..70 {
                    let tip = [chance.between(-4.0, LEN + 4.0), [0.0, r, chance.between(-r, r)][(chance.next() * 3.0) as usize], chance.between(-0.05, 1.3) * r];
                    // On a row's own direction too, where a line stands upright.
                    let turned = [chance.between(-400.0, 800.0), after.direction((chance.next() * after.rows() as f64) as usize)][usize::from(chance.next() < 0.4)];
                    // From nothing, or from what was asked before as a run does.
                    let least = [0.0, running, running * chance.between(0.0, 1.0)][(chance.next() * 3.0) as usize];
                    let [now, was] = &mut reaches;
                    let mut late = Late { before: &before, after: &after };
                    let asks = now.least(&mut late, &over, tip, turned, least);
                    let asked = least_as_it_was(was, &after, &over, tip, turned, least);
                    assert_eq!(asks.to_bits(), asked.to_bits(), "{shape:?}, cells of {cell}, {} and {:?} over {tip:?} at {turned}, from {least}: {asks} and {asked}", over.holder, over.spindle);
                    running = asks.max(running);
                    more += usize::from(asks > least);
                    by_spindle += usize::from(asks > least_as_it_was(&mut Reach::of(&after), &after, &alone, tip, turned, least));
                    let all = 0..after.map.nx;
                    narrowed += usize::from(asks > least && over.columns(&after, tip[0], all.clone(), r - tip[2] + CLEARANCE, least) != all);
                }
            }
            for reach in &mut reaches {
                reach.cut(&after, [cuts.from[0], cuts.to[0]], tool.radius);
            }
        }
    }
    assert!(more > 1000 && by_spindle > 200 && narrowed > 300, "{more} asked more, {by_spindle} of the spindle, {narrowed} with less looked at");
}

macro_rules! asks_as_it_was {
    ($($name:ident: $shape:expr, $seed:expr;)*) => { $(#[test] fn $name() { is_as_it_was($shape, $seed); })* };
}

asks_as_it_was! {
    over_a_thin_bar: Shape::Round { diameter: 5.0 }, 1;
    over_a_bar_of_14: Shape::Round { diameter: 14.0 }, 2;
    over_a_thick_bar: Shape::Round { diameter: 31.0 }, 3;
    over_a_flat_bar: Shape::Rectangular { deep: 20.0, thick: 9.0 }, 4;
    over_a_square_bar: Shape::Rectangular { deep: 12.0, thick: 12.0 }, 5;
}
