//! A round bar with a cut at 90: where a cut from the face up breaks into it,
//! and what the cut at 90 frees. Off the middle the bar begins below its
//! crown, and there neither is said for want of material that never was.

use super::*;
use crate::axis::tests::round::{rect, round_bar};
use crate::between::broken;
use crate::between::freed::Freed;
use crate::between::stands::Stands;
use crate::between::web::{left_at, List};
use crate::timeline::tests::stock_after;
use crate::timeline::Workpiece;
use crate::turn::lies;
use crate::views::size_of;
use crate::views::tests::round::{at, first, plunge, to, ACROSS};

/// What the cut made at 90 took of the column of cell `c` from the face up:
/// how deep below the crown its first gap begins.
fn taken_from(stands: &Stands, c: usize) -> Option<f32> {
    stands.gaps(c).find(|(from, _, _)| from.is_finite()).map(|(from, ..)| -from)
}

fn cut_to(stock: &mut Workpiece, c: usize, z: f32) {
    stock.map.z[c] = z;
    let whole = crate::against::Window { x0: 0, y0: 0, w: stock.map.nx, h: stock.map.ny };
    stock.after_cut(Some(whole));
}

/// A hole right through at 90, high in the bar, and from 0 a shallow cut over
/// it at the last row where the bar reaches above the hole. In the row beside
/// it the arch lies below the hole's top, uncut: no break. A cut down into
/// the hole beside it is one. The same with 180 up, of the cut from 0
/// underneath.
#[test]
fn the_arch_beside_a_web_is_no_break_into_a_hole_at_90() {
    let mut looked = 0;
    for across in ACROSS {
        let r = across / 2.0;
        for high in [r * 0.35, r * 0.5, -r * 0.4] {
            let (mut stock, size) = first(across);
            stock.turn(at(90.0), size, 1);
            plunge(&mut stock, [30.0, r + high], across + 0.5, across);
            stock.turn(at(0.0), size, 1);
            let (nx, ny) = (stock.map.nx, stock.map.ny);
            let i = stock.map.column_of(30.0) as usize;
            let t = across as f32;
            let fresh = stock.fresh().unwrap();
            // The outermost row, on either side, with material over the hole.
            let rows: Vec<(usize, f32)> = {
                let stands = Stands::of(&stock).unwrap();
                let over = |j: usize| taken_from(&stands, j * nx + i).filter(|deep| fresh.top[j] - 0.05 > -deep);
                let some: Vec<usize> = (0..ny).filter(|&j| over(j).is_some()).collect();
                some.first().into_iter().chain(some.last()).filter(|&&j| j > 1 && j + 2 < ny).map(|&j| (j, over(j).unwrap())).collect()
            };
            for (j, deep) in rows {
                let (out, inward) = if (j as f64) < ny as f64 / 2.0 { (j - 1, j + 1) } else { (j + 1, j - 1) };
                let c = j * nx + i;
                let mut cut = stock.clone();
                cut_to(&mut cut, c, (fresh.top[j] - deep) / 2.0);
                let broken = |stock: &Workpiece, lie: Lie| {
                    let mut stock = stock.clone();
                    if stock.lie() != lie {
                        stock.turn(lie, size, 1);
                    }
                    let stands = Stands::of(&stock).unwrap();
                    // About X, a row is as far from the other end.
                    let c = if lie == at(0.0) { c } else { (ny - 1 - j) * nx + i };
                    let left = left_at(&stands, c, t).expect("a web over the hole");
                    assert!(left.to_cell(), "{left:?}");
                    broken::beside(&stands, c, &left, t)
                };
                // The bar beside it lies below the hole's top, or a sliver over it.
                assert!(fresh.top[out] <= 0.05 - deep, "{across} {high}: {} against {deep}", fresh.top[out]);
                assert!(!broken(&cut, at(0.0)) && !broken(&cut, at(180.0)), "{across} {high} {j}: the arch is no cut");
                cut_to(&mut cut, inward * nx + i, -deep - 0.3);
                assert!(broken(&cut, at(0.0)) && broken(&cut, at(180.0)), "{across} {high} {j}: broken into");
                looked += 1;
            }
        }
    }
    assert!(looked >= 8, "{looked}");
}

/// A bar 20 across with a trench `deep` round a block near its side, and the
/// bar then cut right through at 90 over the trench and the block, along
/// `along` and from `low` to `high` above the axis. Whether the cut at 90 is
/// said to have freed the block.
fn freed(deep: f64, along: [f64; 2], [low, high]: [f64; 2]) -> bool {
    let across = 20.0;
    let mut p = round_bar(across, vec![rect([20.0, 12.0, 40.0, 20.0])], vec![pocket("trench", vec![0], deep), to("a", 90.0), to("b", 0.0)]);
    p.design.as_mut().unwrap().regions[0].holes = vec![rect([25.5, 15.5, 34.5, 17.5])];
    for tool in &mut p.tools {
        (tool.flute_length, tool.length) = (Some(60.0), Some(90.0));
    }
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps[0].errors);
    let mut stock = (*stock_after(&cache, &p, 0).unwrap()).clone();
    let size = size_of(&p);
    let side = at(90.0);
    stock.turn(side, size, 1);
    for c in 0..stock.map.z.len() {
        let [x, y] = stock.map.centre(c % stock.map.nx, c / stock.map.nx);
        let height = side.inverse().point([x, y, 0.0], side.size(size))[2] + across / 2.0;
        if (along[0]..along[1]).contains(&x) && (low..high).contains(&height) {
            stock.map.z[c] = -across as f32;
        }
    }
    let whole = crate::against::Window { x0: 0, y0: 0, w: stock.map.nx, h: stock.map.ny };
    stock.after_cut(Some(whole));
    stock.turn(at(0.0), size, 1);
    let map = &stock.map;
    let grid = Grid { cell: map.cell, nx: map.nx, ny: map.ny, start: map.start };
    let part = ModelMap::new(&plate(9.0, 2.0, 3.0), &PlacedModel { lift: 9.0, ..placed(1, [25.5, 15.5], [9.0, 2.0, 3.0]) }, grid, across).unwrap();
    let list = List { lies: &lies(&p), steps: &t.steps, files: &t.files, size };
    Freed::of(&list, &Stands::of(&stock).unwrap(), at(0.0), Some(crate::axis::FarEnd::Nothing)).holds(&part, map.nx)
}

/// The floor of a trench goes by a cut at 90: that frees the block. A trench
/// that went through the bar's own underside, a tenth above the bottom of the
/// square round it, freed it before: the cut at 90 did not.
#[test]
fn a_cut_at_90_frees_a_block_of_a_round_bar_only_where_the_bar_still_held_it() {
    assert!(freed(15.0, [19.0, 41.0], [-10.5, -5.0]), "its floor taken at 90");
    assert!(!freed(15.0, [19.0, 24.0], [-10.5, -5.0]), "still held at its far end");
    assert!(!freed(19.9, [19.0, 41.0], [-9.0, -5.0]), "free before");
}

/// Cut right through at 90 near the chuck, the long piece past the cut is freed, a block in it
/// with it, and not the short one in the chuck.
#[test]
fn a_cut_at_90_frees_what_the_chuck_does_not_hold() {
    assert!(freed(1.0, [12.0, 16.0], [-11.0, 11.0]), "past the cut");
    assert!(!freed(1.0, [44.0, 48.0], [-11.0, 11.0]), "in the chuck");
}
