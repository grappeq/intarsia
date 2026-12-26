//! The search as it was before any piece of the outline was passed by, against the
//! search as it is: the same answer from the same place, to the bit.

use super::super::tests::shapes::{any_profile, test_part, Chance};
use super::*;

/// Every piece gone into.
fn as_it_was(search: &Search) -> Option<Found> {
    let mut best = (f64::NEG_INFINITY, 0.0);
    let mut open: Vec<Part> = Vec::new();
    if search.want == Want::Radius {
        let first = search.chain.partition_point(|p| p[0] < search.from);
        for p in search.chain[first..].iter().take_while(|p| p[0] <= search.to) {
            search.better(&mut best, &search.end(p[0], p[1]));
        }
    }
    let first = search.chain.partition_point(|p| p[0] <= search.from).saturating_sub(1);
    let past = search.chain.partition_point(|p| p[0] < search.to);
    for piece in pieces(&search.chain[first..(past + 1).min(search.chain.len()).max(first)]) {
        let (from, to) = (piece[0][0].max(search.from), piece[1][0].min(search.to));
        if to <= from {
            continue;
        }
        let mut last = search.end(from, along(&piece, from));
        search.better(&mut best, &last);
        for x in search.breaks().into_iter().filter(|x| *x > from && *x < to).chain([to]) {
            let next = search.end(x, along(&piece, x));
            search.better(&mut best, &next);
            open.push(search.part(last, next));
            last = next;
        }
    }
    if best.0 == f64::NEG_INFINITY {
        return None;
    }
    let mut bound = best.0;
    while let Some(part) = open.pop() {
        if part.bound <= best.0 || search.apart(part.bound, best.0) <= search.within || (part.b.turn - part.a.turn).abs() < 1e-9 {
            bound = bound.max(part.bound);
            continue;
        }
        let middle = search.halfway(&part);
        search.better(&mut best, &middle);
        open.push(search.part(part.a, middle));
        open.push(search.part(middle, part.b));
    }
    let value = if search.want == Want::Height { bound.max(best.0).max(0.0).sqrt() } else { (-best.0).max(0.0).sqrt() };
    Some(Found { value, at: best.1 })
}

/// The test part's outline, outlines by chance, and one of as many short pieces as a
/// curve has.
fn chains(chance: &mut Chance) -> Vec<Vec<At>> {
    let curve = (0..=900).map(|k| f64::from(k) * 0.04).map(|x| [x, 4.0 + (x * 0.9).sin() + 0.4 * (x * 5.1).cos()]);
    let mut all = vec![test_part(), curve.collect(), vec![[0.0, 3.0], [30.0, 3.0]]];
    all.extend((0..12).map(|_| any_profile(chance)));
    all
}

#[test]
fn a_piece_passed_by_changes_nothing() {
    let mut chance = Chance(5);
    let mut found = 0;
    for chain in chains(&mut chance) {
        let long = chain[chain.len() - 1][0];
        for _ in 0..1500 {
            let radius = [1.0, 1.5875, 3.0][(chance.next() * 3.0) as usize];
            let off = [0.0, radius, chance.between(0.0, radius)][(chance.next() * 3.0) as usize];
            let middle = chance.between(-2.0, long + 2.0);
            let half = if chance.next() < 0.3 { 0.0 } else { chance.between(0.0, radius) };
            let reach = chance.between(0.0, radius + half);
            for want in [Want::Height, Want::Radius] {
                let within = if chance.next() < 0.5 { 1e-4 } else { 1e-7 };
                let search = Search { mill: FlatMill { radius, off }, chain: &chain, want, middle, half, from: middle - reach, to: middle + reach, within };
                let [now, was] = [search.run(), as_it_was(&search)].map(|found| found.map(|found| [found.value, found.at].map(f64::to_bits)));
                assert_eq!(now, was, "a mill of {radius} {off} beside, {middle} and {half}, {reach} of it");
                found += usize::from(now.is_some());
            }
        }
    }
    assert!(found > 30_000);
}
