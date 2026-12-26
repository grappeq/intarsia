//! A panel whose slopes run out to its edge, with no flat floor below its top, in
//! stock just as thick as it is.

use super::checked::{says, step, List, INTO, LEAVES};
use super::file::most_into;
use super::*;
use crate::finish::tests::parts::Put;
use crate::geom::fixtures::circle;
use crate::model::fixtures::{band, cap};

/// A panel 8 mm high in the middle, where it is flat, and near 5 at its edge: domed
/// round that, on seven sides, so that no edge of it lies along another.
fn panel() -> Vec<Triangle> {
    let ring = |part: f64| -> Vec<[f64; 2]> { circle(0.0, 0.0, 14.0 * part, 7).into_iter().map(|[x, y]| Put(0.0, [15.0, 15.0]).at(x, y)).collect() };
    let high = |part: f64| 5.0 + 3.0 * (1.0 - part * part);
    let mut part = cap_down(&ring(1.0), 0.0);
    part.extend(band(&ring(1.0), 5.0, &ring(1.0), 0.0));
    for i in 4..12 {
        let (a, b) = (f64::from(i) / 12.0, f64::from(i + 1) / 12.0);
        part.extend(band(&ring(a), high(a), &ring(b), high(b)));
    }
    part.extend(cap(&ring(4.0 / 12.0), high(4.0 / 12.0)));
    // Its top is just as high as its stock is thick.
    let top = high(4.0 / 12.0);
    part.iter_mut().flatten().for_each(|p| p[2] = if p[2] == top { 8.0 } else { p[2] * 8.0 / top });
    part
}

fn in_stock(thickness: f64, turn: f64) -> (Project, Parts) {
    let (p, parts) = down_placed(&panel(), placing(turn, [21.37, 17.803]), thickness, &["t-endmill"], to(0.0));
    (finished(&p, true), parts)
}

/// It is finished as in thicker stock: the same faces, the same length of path,
/// and never into the part. The row of a pocket down to the part still says there
/// that it has nothing to cut, though its file clears round the part.
#[test]
fn a_domed_panel_in_stock_of_its_own_thickness_is_finished() {
    for turn in [0.0, 17.3] {
        let build = |thickness: f64| {
            let (p, parts) = in_stock(thickness, turn);
            let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
            assert!(cuts.iter().all(|cut| cut.nothing_to_cut.is_none() && cut.depth.is_some_and(|d| d > 0.0)), "{cuts:?}");
            let built = build_given(&p, "f", Part::Pocket, None, None, &parts).unwrap_or_else(|e| panic!("{thickness}: {e:?}"));
            let into = most_into(&built, &super::file::lying(&p, &parts), 1.5);
            assert!((-0.01..=1e-6).contains(&into), "{thickness}: {into}");
            assert!(built == build_given(&p, "f", Part::Pocket, None, None, &parts).unwrap());
            built.stats.cutting_length
        };
        // In thicker stock the ball comes down 2 mm further, slowly, to each run.
        let (own, thicker) = (build(8.0), build(10.0));
        assert!(own > 100.0 && own <= thicker && thicker - own < 0.05 * thicker, "{own} {thicker}");
    }
    let (p, parts) = down_placed(&panel(), placing(17.3, [21.37, 17.803]), 8.0, &["t-endmill"], to(0.0));
    let row = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap().remove(0).nothing_to_cut.unwrap();
    assert!(row.ends_with("has nothing to cut down to the part: it starts at 0 mm, and the part is cleared to 0 mm at the deepest."), "{row}");
    assert!(build_given(&p, "p", Part::Pocket, None, None, &parts).is_ok());
}

/// Its faces alone, and a part thinner than the tabs lifted to the stock's top,
/// where a pocket would clear nothing: the ball is far over the stock's bottom.
#[test]
fn faces_alone_and_a_thin_part_lifted_are_finished() {
    let (p, parts, faces, _) = on_faces(&panel(), 8.0, &["t-endmill"], to(0.0));
    assert!(!faces.is_empty());
    assert!(build_given(&finished(&p, true), "f", Part::Pocket, None, None, &parts).is_ok());
    let thin: Vec<Triangle> = panel().iter().map(|t| t.map(|[x, y, z]| [x, y, 0.1 * z])).collect();
    let placed = crate::project::PlacedModel { lift: 7.2, ..placing(17.3, [21.37, 17.803]) };
    let (p, parts) = down_placed(&thin, placed, 8.0, &["t-endmill"], to(0.0));
    let built = build_given(&finished(&p, true), "f", Part::Pocket, None, None, &parts).unwrap();
    assert!(built.interpreted.segments.iter().filter(|s| !s.rapid).all(|s| s.to[2] > -1.0));
}

/// In a list, checked against the part: right, it is blamed for nothing.
#[test]
fn a_panel_in_a_list_is_blamed_for_nothing() {
    let (p, parts) = in_stock(8.0, 17.3);
    let t = List::with(p, parts, &panel()).run();
    let f = step(&t, "f");
    assert_eq!((says(f, INTO), says(f, LEAVES)), (vec![], vec![]));
    assert_eq!((&t.models[0].tied, t.models[0].end.left_sloped), (&None, None));
}
