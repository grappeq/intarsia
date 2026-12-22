//! What is left between the sides of a round bar, what joins and what a tab
//! holds: counted from the fresh bar, not from flat faces.

use super::*;
use crate::against::Window;
use crate::axis::tests::round::{rect, round_bar};
use crate::between::stands::Stands;
use crate::between::web::left_at;
use crate::sim::HeightMap;
use crate::timeline::tests::{maps_of, stock_after};
use crate::timeline::Workpiece;
use crate::views::size_of;
use crate::views::tests::round::{at, first, plunge, to, ACROSS};
use crate::views::tests::walk::drawn::Dice;

/// The cells of the stock with something left between two sides, and what.
fn left(stock: &Workpiece) -> Vec<(usize, f32)> {
    let stands = Stands::of(stock).unwrap();
    let t = stock.underside().unwrap().1;
    (0..stock.map.z.len()).filter_map(|c| left_at(&stands, c, t).map(|s| (c, s.thick()))).collect()
}

/// Nothing is left between the sides of a fresh bar, nor of one cut from a
/// single side, however it is turned.
#[test]
fn a_fresh_round_bar_says_nothing_left_between() {
    for across in ACROSS {
        for cut in [false, true] {
            let (mut stock, size) = first(across);
            if cut {
                plunge(&mut stock, [30.0, across * 0.6], across * 0.7, across);
            }
            for degrees in [0.0, 90.0, 180.0, 270.0, 0.0] {
                stock.turn(at(degrees), size, 1);
                assert_eq!(left(&stock), [], "{across} at {degrees}, cut: {cut}");
            }
        }
    }
}

/// A bar 20 mm across with a part in its middle, 7 to 13 across and from 20
/// along, and beside its end a pocket from 0 and one from 180, `deep` each.
fn pocketed(across: f64, deep: f64) -> (Project, Maps) {
    let r = across / 2.0;
    let mut p = round_bar(across, vec![rect([8.0, r - 3.0, 20.0, r + 3.0])], vec![pocket("a", vec![0], deep), to("t", 180.0), pocket("b", vec![0], deep)]);
    let design = p.design.as_mut().unwrap();
    design.layers = [None, Some(1)].map(|model| Layer { id: model.unwrap_or(0), name: "layer".into(), hidden: false, locked: model.is_some(), color: None, model }).into();
    design.models = vec![PlacedModel { lift: r - 4.0, ..placed(1, [20.0, r - 3.0], [20.0, 6.0, 8.0]) }];
    p.validate().unwrap();
    let maps = maps_of(&p, &[(1, plate(20.0, 6.0, 8.0))]);
    (p, maps)
}

/// Pocketed from 0 and from 180 to within 0.4 mm, the web is said, as thick
/// as it is, on the part and in the column.
#[test]
fn a_round_bar_pocketed_from_two_sides_says_the_web() {
    for across in [20.0, 20.03] {
        let (p, maps) = pocketed(across, (across - 0.4) / 2.0);
        let mut cache = Cache::default();
        let t = run_in(&p, &maps, &mut cache);
        let said = t.models[0].turned.left_between.as_ref().expect("the web is said");
        assert_eq!(said.places, 1, "{said:#?}");
        let web = &said.largest[0];
        assert!((web.thickest - 0.4).abs() < 1e-3 && web.between == [1, 2], "{web:?}");
        let stock = stock_after(&cache, &p, 2).unwrap();
        let cells = left(&stock);
        assert!(cells.iter().all(|(_, thick)| (thick - 0.4).abs() < 1e-3) && cells.len() as f64 * stock.map.cell.powi(2) > 11.5 * 5.5);
        // The first snapshot after a turn holds it too, none before.
        assert!(t.snapshots[..2].iter().all(|shot| shot.below.is_none()));
        // From one side alone nothing is.
        let (one, maps) = (Project { steps: p.steps[..2].to_vec(), ..p.clone() }, maps);
        let mut cache = Cache::default();
        let t = run_in(&one, &maps, &mut cache);
        assert_eq!(t.models[0].turned.left_between, None);
        assert_eq!(left(&stock_after(&cache, &one, 1).unwrap()), []);
    }
}

/// Tabs of a contour right through a round bar, two over its middle and two
/// off it: as cut they are as much thinner as the bar is off the middle, and
/// none is said cut into by a turn; one a later pocket from 180 thins is.
#[test]
fn no_tab_of_a_round_bar_is_thinned_by_its_roundness() {
    let r: f64 = 10.0;
    let tabs = |at: &[f64]| at.iter().map(|&at| crate::project::TabAt { shape: 0, ring: 0, at }).collect::<Vec<_>>();
    // The outline's short sides cross the middle; its long ones lie 3 off it.
    let outlines = vec![rect([15.0, r - 3.0, 45.0, r + 3.0]), rect([8.0, r - 2.5, 14.9, r + 2.5])];
    let mut cut = super::joins::contour("round", vec![0], tabs(&[0.5, 1.5, 2.5, 3.5]));
    cut.setup.as_mut().unwrap().tab_thickness = 3.0;
    for thinned in [None, Some(1.0)] {
        let mut steps = vec![cut.clone(), to("t", 180.0)];
        steps.extend(thinned.map(|deep| pocket("under", vec![1], deep)));
        let p = round_bar(2.0 * r, outlines.clone(), steps);
        let t = timeline_with(&p, &mut Cache::default(), None).unwrap();
        assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps[0].errors);
        let held = t.steps[0].tabs_held.as_ref().expect("its tabs");
        assert_eq!((held.tabs, held.gone), (4, 0), "{held:#?}");
        match thinned {
            None => assert_eq!((held.whole, held.cut_into.len()), (4, 0), "{held:#?}"),
            Some(deep) => {
                assert_eq!(held.whole, 3, "{held:#?}");
                let tab = &held.cut_into[0];
                assert!((tab.as_cut - tab.left.unwrap() - deep).abs() < 0.35 && tab.step_id.as_deref() == Some("under"), "{tab:?}");
            }
        }
    }
}

/// A hole drilled across the bar by a step at 0, and one at 90 by moves given
/// to the simulation: open where they cross, each seen from the other's side,
/// and what is over and under the crossing hole stands.
#[test]
fn a_hole_at_0_and_one_at_90_meet_in_a_round_bar() {
    for across in [40.0, 40.03] {
        let r = across / 2.0;
        let mut drill = pocket("a", vec![0], 1.0);
        drill.task = serde_json::from_value(serde_json::json!({"type": "drill", "toolId": "t-endmill"})).unwrap();
        let mut p: Project = round_bar(across, vec![crate::geom::fixtures::circle(30.0, r, 1.5875, 64)], vec![drill, to("t", 90.0)]);
        // A bit long enough to go through.
        for tool in &mut p.tools {
            (tool.flute_length, tool.length) = (Some(60.0), Some(90.0));
        }
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, None).unwrap();
        assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps[0].errors);
        let mut stock = (*stock_after(&cache, &p, 1).unwrap()).clone();
        let size = size_of(&p);
        // At 90 the hole made at 0 lies level through the bar's middle: seen
        // in its runs, not from above.
        assert!(stock.thickness_at(across, 30.0, r).unwrap() > 39.0);
        plunge(&mut stock, [30.0, r], across + 0.5, across);
        assert_eq!(stock.thickness_at(across, 30.0, r), Some(0.0));
        stock.turn(at(0.0), size, 1);
        assert_eq!(stock.thickness_at(across, 30.0, r), Some(0.0), "open where they cross");
        assert_eq!(stock.thickness_at(across, 30.0, r - 1.5), Some(0.0));
        let stands = Stands::of(&stock).unwrap();
        let map = &stock.map;
        for off in [-19.0, -12.0, -3.0, 4.0, 15.0] {
            let c = map.row_of(r + off) as usize * map.nx + map.column_of(30.0) as usize;
            let half = (r * r - off * off).sqrt();
            let there: Vec<(f32, f32)> = stands.stretches(c).map(|s| (s.top, s.bottom)).collect();
            assert_eq!(there.len(), 2, "{off}: {there:?}");
            // The bar's roof is steep far off the middle, and a cell has its highest.
            let near = |got: f32, want: f64| (f64::from(got) - (want - r)).abs() < 0.12 + map.cell * f64::abs(off) / half;
            assert!(near(there[0].0, half) && near(there[0].1, 1.5875) && near(there[1].0, -1.5875) && near(there[1].1, -half), "{off}: {there:?}");
        }
        // Where the bar is thinner than the hole is wide it is open.
        assert_eq!(stock.thickness_at(across, 30.0, 0.02), Some(0.0));
    }
}

/// Cut from every direction and turned about, the stock is never said less
/// than stands, column by column and stretch by stretch; and where a column
/// holds nothing by a clear cell it is open.
#[test]
fn a_round_bar_cut_from_every_side_is_never_said_less_than_stands() {
    let cell = 0.5;
    let (mut looked, mut nothing, mut open, mut lowered) = (0usize, 0usize, 0usize, 0usize);
    for (seed, across) in ACROSS.into_iter().take(3).enumerate() {
        for order in [[0.0, 90.0, 180.0, 270.0, 0.0], [90.0, 0.0, 270.0, 0.0, 90.0], [180.0, 0.0, 180.0, 90.0, 180.0]] {
            let mut dice = Dice(0x9e37_79b9_7f4a_7c15 ^ (seed as u64 + 1) << (order[0] as u64 / 45));
            let (mut stock, size) = first(across);
            // What each direction's cuts alone leave of the square round the bar.
            let mut cuts: Vec<(Lie, HeightMap)> = Vec::new();
            for degrees in order {
                let lie = at(degrees);
                if stock.lie() != lie {
                    stock.turn(lie, size, 1);
                }
                let k = cuts.iter().position(|(l, _)| *l == lie).unwrap_or_else(|| {
                    cuts.push((lie, HeightMap { start: stock.map.start, ..HeightMap::on(cell, stock.map.nx, stock.map.ny) }));
                    cuts.len() - 1
                });
                let (nx, ny) = (stock.map.nx, stock.map.ny);
                for i in 0..nx {
                    let (wide, deep) = (dice.throw(2.0, 14.0), dice.throw(0.5, across * 0.75));
                    let from = dice.throw(-wide / 2.0, ny as f64 - wide / 2.0);
                    for j in (0..ny).filter(|&j| (0.0..wide).contains(&(j as f64 + 0.5 - from))) {
                        for z in [&mut stock.map.z[j * nx + i], &mut cuts[k].1.z[j * nx + i]] {
                            *z = z.min(-deep as f32);
                        }
                    }
                }
                stock.after_cut(Some(Window { x0: 0, y0: 0, w: nx, h: ny }));
                let stands = Stands::of(&stock).unwrap();
                let fresh = stock.fresh().unwrap();
                let (r, back) = (across / 2.0, lie.inverse());
                let material = |p: [f64; 3]| {
                    let first = back.point(p, lie.size(size));
                    (first[1] - r).hypot(first[2] + r) < r - 1e-3
                        && cuts.iter().all(|(l, map)| {
                            let q = l.point(first, size);
                            let i = (map.column_of(q[0]).floor().max(0.0) as usize).min(map.nx - 1);
                            let j = (map.row_of(q[1]).floor().max(0.0) as usize).min(map.ny - 1);
                            q[2] <= f64::from(map.at(i, j)) - 2e-4
                        })
                };
                for i in (0..nx).step_by(17) {
                    for j in 0..ny {
                        let c = j * nx + i;
                        let there: Vec<_> = stands.stretches(c).collect();
                        let mut any = false;
                        for m in 0..(across / 0.25) as usize {
                            let h = -(m as f64 + 0.5) * 0.25;
                            for f in [0.02, 0.5, 0.98] {
                                let p = [(i as f64 + 0.5) * cell, (stock.map.start[1] + (j as f64 + f) * cell).clamp(1e-4, across - 1e-4), h];
                                if material(p) {
                                    looked += 1;
                                    any = true;
                                    assert!(h <= f64::from(stock.map.z[c]) + 1e-4, "{across} {order:?} at {degrees}: {p:?} over {}", stock.map.z[c]);
                                    assert!(there.iter().any(|s| h <= f64::from(s.top) + 1e-4 && h >= f64::from(s.bottom) - 1e-4), "{across} {order:?} at {degrees}: {p:?} in {there:?}");
                                }
                            }
                        }
                        nothing += usize::from(!any);
                        open += usize::from(!any && there.is_empty());
                        lowered += usize::from(any && there[0].top < fresh.top[j]);
                    }
                }
            }
        }
    }
    // A column with nothing left is open, but for one with less than a cube left.
    assert!(looked > 100_000 && lowered > 1_000 && nothing > 100 && 10 * open > 9 * nothing, "{looked} {nothing} {open} {lowered}");
}

/// A contour right through, near the bar's edge: its tabs stand at the bottom
/// of the square round the bar, where off the middle there is no bar. One
/// that stands wholly beside the bar holds nothing and is not counted.
#[test]
fn a_tab_wholly_beside_a_round_bar_is_not_counted_as_held() {
    for (y, holding) in [(2.0, 2), (6.0, 3), (17.0, 1)] {
        let mut cut = super::joins::contour("round", vec![0], Vec::new());
        cut.setup.as_mut().unwrap().tab_thickness = 3.0;
        let p = round_bar(20.0, vec![rect([15.0, y, 45.0, y + 3.0])], vec![cut, to("t", 180.0)]);
        let t = timeline_with(&p, &mut Cache::default(), None).unwrap();
        assert!(t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
        let held = t.steps[0].tabs_held.as_ref().unwrap();
        assert_eq!((held.tabs, held.whole, held.gone), (holding, holding, 0), "{y}: {held:?}");
    }
}
