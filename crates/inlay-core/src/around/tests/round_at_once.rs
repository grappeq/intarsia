//! A flat end mill's places taken at once as the bar comes round, against the same one
//! by one as it was done ([`AsItWas`]): moves by chance, also so near the axis, so short
//! and so steep that a rule of the quick way may not hold.

use super::super::round_at_once::Turning;
use super::as_it_was::{same_as, AsItWas};
use super::*;
use crate::lathe::tests::shapes::Chance;

const BARS: [Shape; 4] = [Shape::Round { diameter: 5.0 }, Shape::Round { diameter: 14.0 }, FLAT_BAR, Shape::Round { diameter: 31.0 }];

/// A move from where the last one ended.
fn next(chance: &mut Chance, at: &Stroke, r: f64, radius: f64) -> Stroke {
    let pick = |chance: &mut Chance, of: &[f64]| of[(chance.next() * of.len() as f64) as usize];
    let [x, y, z] = at.to;
    let deep = [chance.between(0.0, 1.05), chance.between(0.4, 0.9), chance.between(0.0, 0.02), 0.001 / r, 0.0, z / r, z / r, z / r + chance.between(-0.02, 0.02)];
    let any = chance.between(-r, r);
    // Rounded as a file has it: the rim is then a hair to one side of the axis.
    let rim = (radius * 1000.0).round() / 1000.0;
    let aside = pick(chance, &[0.0, rim, -rim, radius, 0.3 * radius, any]);
    let y = if chance.next() < 0.75 { y } else { aside };
    let far = [x + chance.between(-1.0, 1.0), chance.between(-1.0, 13.0), x, x, x + chance.between(-0.05, 0.05)];
    let turn = [chance.between(-900.0, 900.0), 360.0, -360.0, chance.between(-40.0, 40.0), 0.0];
    Stroke { from: at.to, to: [pick(chance, &far), y, pick(chance, &deep) * r], turned: [at.turned[1], at.turned[1] + pick(chance, &turn)] }
}

/// Moves by chance over two copies of a bar, one of them cut before, each taken in one or
/// in several parts as the run does where it asks between them.
fn agrees(shape: Shape, seed: u64) {
    let mut chance = Chance(seed);
    let r = shape.swept() / 2.0;
    let (mut at_once, mut in_all) = (0, 0);
    for list in 0..6 {
        let tool = ToolProfile::flat([1.0, 3.175, 6.0][list % 3]);
        let body = Body::whole(&tool);
        let mut own = Around::uncut(shape, 12.0, [0.1, 0.17][list % 2]);
        let mut stock = own.clone();
        stock.cutting().cut(&ToolProfile::ball(4.0), &Stroke { from: [2.0, 0.5, 0.6 * r], to: [8.0, -0.5, 0.8 * r], turned: [20.0, 170.0] });
        let differ: Vec<bool> = stock.map.z.iter().zip(&own.map.z).chain(stock.corners.iter().zip(&own.corners)).map(|(a, b)| a != b).collect();
        let mut plain = [&stock, &own].map(AsItWas::new);
        let mut cutting = Cutting::beside(&mut stock, &mut own);
        let mut stroke = Stroke { from: [5.0, 0.0, 0.8 * r], to: [5.0, 0.0, 0.8 * r], turned: [33.0; 2] };
        for k in 0..12 {
            stroke = next(&mut chance, &stroke, r, tool.radius);
            let places: Vec<(P3, f64)> = plain[0].stock.stamps(&stroke).collect();
            let (mut from, mut taken, mut was) = (0, false, false);
            while from < places.len() {
                let to = if chance.next() < 0.8 { places.len() } else { from + 1 + (chance.next() * (places.len() - from) as f64) as usize };
                let some = &places[from..to.min(places.len())];
                at_once += if Turning::of(&body, some, r).is_some() { some.len() } else { 0 };
                in_all += some.len();
                taken = cutting.take(&body, some, taken);
                let [stood, alone] = &mut plain;
                was = some.iter().fold(was, |taken, (tip, turned)| {
                    alone.stamp(&body, *tip, *turned);
                    stood.stamp(&body, *tip, *turned) | taken
                });
                let what = format!("{shape:?}, list {list}, move {k} from place {from}: {stroke:?}");
                assert_eq!(taken, was, "{what}");
                same_as(&cutting, stood, |_| true, &what);
                same_as(cutting.own().unwrap(), alone, |line| differ[line], &what);
                from = to;
            }
        }
    }
    assert!(at_once * 8 > in_all, "{at_once} of {in_all} places");
}

macro_rules! at_once {
    ($($name:ident: $bar:expr, $seed:expr;)*) => { $(#[test] fn $name() { agrees(BARS[$bar], $seed); })* };
}

at_once! {
    a_thin_bar: 0, 1;
    a_thin_bar_again: 0, 2;
    a_bar_of_14: 1, 3;
    a_bar_of_14_again: 1, 4;
    a_bar_of_14_once_more: 1, 5;
    a_flat_bar: 2, 6;
    a_flat_bar_again: 2, 7;
    a_thick_bar: 3, 8;
    a_thick_bar_again: 3, 9;
}

/// Whether a move that takes next to nothing took any is said as it was: of a hair less
/// than counts, of a hair more, and of nothing.
#[test]
fn next_to_nothing_is_told_apart_as_it_was() {
    let tool = ToolProfile::flat(6.0);
    let mut said = [0; 2];
    for off in [0.0, 3.0] {
        for by in [0.0, 1e-6, 5e-5, 9.9e-5, 1.01e-4, 2e-4, 1e-3] {
            let fresh = Around::uncut(ROUND, 12.0, 0.1);
            let mut stock = fresh.clone();
            let (mut plain, mut cutting) = (AsItWas::new(&fresh), stock.cutting());
            for (z, from) in [(7.0, 0.0), (7.0 - by, 365.3), (7.0 - 2.0 * by, 731.9)] {
                let stroke = turned([6.0, off, z], from, from + 360.0);
                let taken = cutting.cut(&tool, &stroke);
                assert_eq!(taken, plain.cut(&tool, &stroke), "{off} beside, {by} deeper");
                same_as(&cutting, &plain, |_| true, "next to nothing");
                said[usize::from(taken)] += 1;
            }
        }
    }
    assert!(said[0] > 5 && said[1] > 5);
}
