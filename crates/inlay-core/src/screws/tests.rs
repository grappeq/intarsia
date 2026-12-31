//! A screw's numbers against published tables, and what is made of them.

use super::*;
use crate::project::ThreadLimits;

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn screw(diameter: f64, pitch: f64, fit: ThreadFit) -> Screw {
    Screw { thread: Thread::new(diameter, pitch), starts: 1, fit, thinner: 0.0 }
}

/// Outside the largest and the least, and the pitch diameter the same: by the formulas.
fn limits(thread: Thread) -> [f64; 4] {
    let class = Class::of(thread);
    let outside = thread.diameter - class.allowance;
    let flanks = outside - TO_PITCH_DIAMETER * thread.pitch;
    [outside, outside - class.outside, flanks, flanks - class.flanks]
}

/// How far each may be from the tables: the largest is what is warned of.
fn agree(name: &str, found: [f64; 4], published: [f64; 4], within: [f64; 4]) {
    for i in 0..4 {
        assert!(near(found[i], published[i], within[i]), "{name}, {i}: {} against {}", found[i], published[i]);
    }
}

/// ISO 965-2, class 6g, mm: outside the largest and the least, pitch diameter the same.
/// As printed by amesweb.info ("Metric external thread dimensions chart", which names the
/// class), and the same by Wikipedia ("ISO 965") for M3 to M10 and M8×1, and by Bossard
/// (F.079) and fasteners.eu for M10×1. M1.6, M2, M20 and M30 are from the first alone.
const METRIC: [(f64, f64, [f64; 4]); 13] = [
    (1.6, 0.35, [1.581, 1.496, 1.354, 1.291]),
    (2.0, 0.4, [1.981, 1.886, 1.721, 1.654]),
    (3.0, 0.5, [2.980, 2.874, 2.655, 2.580]),
    (4.0, 0.7, [3.978, 3.838, 3.523, 3.433]),
    (5.0, 0.8, [4.976, 4.826, 4.456, 4.361]),
    (6.0, 1.0, [5.974, 5.794, 5.324, 5.212]),
    (8.0, 1.25, [7.972, 7.760, 7.160, 7.042]),
    (8.0, 1.0, [7.974, 7.794, 7.324, 7.212]),
    (10.0, 1.5, [9.968, 9.732, 8.994, 8.862]),
    (10.0, 1.0, [9.974, 9.794, 9.324, 9.212]),
    (20.0, 1.0, [19.974, 19.794, 19.324, 19.206]),
    (20.0, 2.5, [19.958, 19.623, 18.334, 18.164]),
    (30.0, 3.5, [29.947, 29.522, 27.674, 27.462]),
];

/// ASME B1.1, class 2A, inches, by the diameter and the threads per inch: outside the largest
/// and the least, pitch diameter the same. As printed by eFunda ("Unified screw threads") and
/// by American Fastener ("Cap screws, class 2A"), but those from 3/8 inch on, which the
/// second alone has.
const UNIFIED: [(f64, f64, [f64; 4]); 9] = [
    (0.086, 56.0, [0.0854, 0.0813, 0.0738, 0.0717]),
    (0.112, 40.0, [0.1112, 0.1061, 0.0950, 0.0925]),
    (0.190, 32.0, [0.1891, 0.1831, 0.1688, 0.1658]),
    (0.25, 20.0, [0.2489, 0.2408, 0.2164, 0.2127]),
    (0.25, 28.0, [0.2490, 0.2425, 0.2258, 0.2225]),
    (0.375, 16.0, [0.3737, 0.3643, 0.3331, 0.3287]),
    (0.5, 13.0, [0.4985, 0.4876, 0.4485, 0.4435]),
    (0.5, 20.0, [0.4987, 0.4906, 0.4662, 0.4619]),
    (0.625, 11.0, [0.6234, 0.6113, 0.5644, 0.5589]),
];

/// Every published screw, mm.
fn published() -> impl Iterator<Item = (f64, f64, [f64; 4])> {
    METRIC.into_iter().chain(UNIFIED.map(|(d, tpi, limits)| (d * IN, IN / tpi, limits.map(|v| v * IN))))
}

#[test]
fn metric_screws_agree_with_the_published_tables() {
    for (d, p, published) in METRIC {
        // The least outside is a tolerance that the table rounds to its own steps.
        let least = if d > 10.0 { 0.0125 } else { 0.0065 };
        agree(&format!("M{d}×{p}"), limits(Thread::new(d, p)), published, [0.0015, least, 0.0015, 0.0045]);
    }
}

#[test]
fn unified_screws_agree_with_the_published_tables() {
    for (d, tpi, published) in UNIFIED {
        let thread = Thread::new(d * IN, IN / tpi);
        assert!(thread.is_unified());
        agree(&format!("{d}-{tpi}"), limits(thread).map(|mm| mm / IN), published, [0.0001; 4]);
        // Typed to the thousandth of a mm it is next to the same.
        let mm = |v: f64| (v * 1000.0).round() / 1000.0;
        let typed = limits(Thread::new(mm(d * IN), mm(IN / tpi)));
        agree("typed", typed, limits(thread), [0.001, 0.001, 0.0015, 0.0015]);
    }
}

/// A bought screw's flanks are at the middle of the published limits, and its root as much
/// deeper. M6 × 1 is 0.08 mm thinner.
#[test]
fn a_bought_screw_is_the_middle_of_its_class() {
    for (d, p, [_, _, most, least]) in published() {
        let (bought, exact) = (screw(d, p, ThreadFit::AsBought), screw(d, p, ThreadFit::Exact));
        assert!(near(bought.pitch_diameter(), (most + least) / 2.0, 0.003), "{d}×{p}: {}", bought.pitch_diameter());
        assert_eq!(exact.taken_off(), 0.0);
        assert!(near(exact.root() - bought.root(), bought.taken_off(), 1e-12));
    }
    assert!(near(screw(6.0, 1.0, ThreadFit::AsBought).taken_off(), 0.08, 0.002));
}

/// By hand from the profile, for M6 × 1.
#[test]
fn the_shape_of_a_thread() {
    let exact = screw(6.0, 1.0, ThreadFit::Exact);
    // ISO 68-1 and the tables of thread depths: 5.350 at the flanks, 4.773 at the root.
    assert!(near(exact.pitch_diameter(), 5.350, 0.0006) && near(exact.root(), 4.773, 0.0006));
    assert!(near(exact.wide_at_root(), 1.0 / 6.0, 1e-12));
    // The sharp V's height is 0.866, and an eighth of it is off the crest: 7/8 of a pitch there.
    assert!(near(exact.wide_at(6.0), 0.875, 1e-9));
    for (fit, thinner) in [(ThreadFit::AsBought, 0.0), (ThreadFit::AsBought, 0.1), (ThreadFit::Exact, 0.1), (ThreadFit::Exact, -0.2)] {
        let it = Screw { thinner, ..screw(6.0, 1.0, fit) };
        let off = screw(6.0, 1.0, fit).taken_off() + thinner;
        assert!(near(it.taken_off(), off, 1e-12));
        assert!(near(exact.root() - it.root(), off, 1e-12) && near(exact.pitch_diameter() - it.pitch_diameter(), off, 1e-12));
        assert_eq!(it.wide_at_root(), exact.wide_at_root());
        assert!(near(it.across_where(it.wide_at(5.5)), 5.5, 1e-12));
        assert!(near(it.wide_at(it.root()), it.wide_at_root(), 1e-12) && near(it.wide_at(it.pitch_diameter()), 0.5, 1e-9));
        // Of the bought screw's limits neither the fit nor "Thinner by" says anything.
        assert_eq!((it.largest(), it.least()), (exact.largest(), exact.least()));
    }
    assert!(near(Screw { starts: 3, ..exact }.lead(), 3.0, 1e-12) && exact.lead() == 1.0);
}

/// Where the groove is a pitch wide: a quarter of H over the thread's own diameter, 0.2165
/// pitches, less what is off.
#[test]
fn a_peg_too_thick_for_a_crest() {
    // The first hundredth of a mm that is refused, as the plan has it for M6.
    let first = |it: Screw| (it.no_crest_from() * 100.0).ceil() / 100.0;
    assert_eq!(first(screw(6.0, 1.0, ThreadFit::Exact)), 6.22);
    assert_eq!(first(screw(6.0, 1.0, ThreadFit::AsBought)), 6.14);
    for (d, p, [largest, _, most, least]) in published() {
        let exact = screw(d, p, ThreadFit::Exact);
        assert!(near(exact.no_crest_from(), d + 0.216_506 * p, 1e-5), "{d}×{p}");
        let bought = screw(d, p, ThreadFit::AsBought);
        // By the table's own flanks: half a pitch more of the groove's width is 0.866 pitches across.
        assert!(near(bought.no_crest_from(), (most + least) / 2.0 + 0.866_025 * p, 0.003), "{d}×{p}");
        for it in [exact, bought, Screw { thinner: 0.03, ..bought }, Screw { thinner: -0.2, ..exact }] {
            assert!(near(it.wide_at(it.no_crest_from()), p, 1e-9));
        }
        // Every bought screw keeps a crest.
        assert!(bought.no_crest_from() > largest, "{d}×{p}");
    }
}

#[test]
fn a_peg_over_the_largest_screw() {
    for fit in [ThreadFit::AsBought, ThreadFit::Exact] {
        let m6 = Screw { thinner: 0.2, ..screw(6.0, 1.0, fit) };
        assert!(near(m6.over(6.0).unwrap(), 0.026, 1e-9));
        assert!(m6.over(5.978).is_some());
        assert_eq!((m6.over(5.976), m6.over(5.9)), (None, None));
    }
    // A peg drawn by the published largest is not over, and one by the thread's name is.
    for (d, p, [largest, ..]) in published() {
        let it = screw(d, p, ThreadFit::AsBought);
        assert_eq!(it.over(largest), None, "{d}×{p}");
        assert!(it.over(d).is_some());
    }
}

/// The widest hole of a nut, by the diameter and the pitch: 6H of ISO 965-2 as printed by
/// amesweb.info ("Metric internal thread dimensions chart"), 2B of ASME B1.1 as in the tests of
/// [`crate::threads`].
const HOLES: [(f64, f64, f64); 7] = [
    (3.0, 0.5, 2.599), (6.0, 1.0, 5.153), (8.0, 1.25, 6.912), (10.0, 1.5, 8.676), (20.0, 2.5, 17.744),
    (0.25 * IN, IN / 20.0, 0.207 * IN), (0.375 * IN, IN / 16.0, 0.321 * IN),
];

#[test]
fn a_peg_under_the_least_screw() {
    for (d, p, [largest, least, ..]) in published() {
        for fit in [ThreadFit::AsBought, ThreadFit::Exact] {
            let it = Screw { thinner: 0.1, ..screw(d, p, fit) };
            // One drawn by the published least is not under it, and one a little thinner is.
            assert_eq!((it.under(least), it.under(largest), it.under(d)), (None, None, None), "{d}×{p}");
            assert!(it.under(least - 0.03).is_some(), "{d}×{p}");
        }
    }
    for (d, p, hole) in HOLES {
        let least = published().find(|(a, b, _)| (*a, *b) == (d, p)).unwrap().2[1];
        let it = screw(d, p, ThreadFit::AsBought);
        let thin = it.under(least - 0.03).unwrap();
        assert!(near(thin.held, (least - 0.03 - hole) / (d - hole), 0.02), "{d}×{p}: {thin:?}");
        assert!(near(thin.least_held, (least - hole) / (d - hole), 0.02) && thin.held < thin.least_held, "{d}×{p}: {thin:?}");
        // No thicker than the nut's hole, nothing holds, and never less than nothing.
        assert_eq!((it.under(hole - 0.02).unwrap().held, it.under(hole - 0.5).unwrap().held), (0.0, 0.0));
        assert!(it.under(hole + 0.03).unwrap().held > 0.0);
    }
}

/// M6 × 1: its root is 0.1667 wide.
#[test]
fn a_tip_against_the_pitch() {
    let m6 = screw(6.0, 1.0, ThreadFit::Exact);
    assert_eq!(m6.tip(0.3), Tip::TooWide { finest: 1.2 });
    assert!(matches!(m6.tip(0.2501), Tip::TooWide { .. }));
    // As wide as may be: up at the smallest bore of a nut, 4.917, and no higher.
    let Tip::High { root, by } = m6.tip(0.25) else { panic!() };
    assert!(near(root, m6.thread.minor(), 1e-9) && near(root, 4.917, 0.0006) && near(by, 0.0722, 0.0001));
    // It rests where the groove is as wide as it is, of a bought screw too.
    for it in [m6, screw(10.0, 1.5, ThreadFit::AsBought), Screw { thinner: 0.1, ..screw(3.0, 0.5, ThreadFit::AsBought) }] {
        let flat = 0.2 * it.thread.pitch;
        let Tip::High { root, by } = it.tip(flat) else { panic!() };
        assert!(near(it.wide_at(root), flat, 1e-12) && near(root, it.root() + 2.0 * by, 1e-12));
    }
    // As wide as the root, and narrower: its edge lies on the root's.
    assert_eq!(m6.tip(1.0 / 6.0), Tip::Full { aside: 0.0 });
    for flat in [0.0, 0.1] {
        let Tip::Full { aside } = m6.tip(flat) else { panic!() };
        assert!(near(aside + flat / 2.0, m6.wide_at_root() / 2.0, 1e-12));
    }
}

/// Of every thread that may be typed, and every line of the tables, the numbers stand in their order.
#[test]
fn whatever_is_typed_the_numbers_are_in_order() {
    let ([thin, thick], [fine, coarse]) = (ThreadLimits::DIAMETER, ThreadLimits::PITCH);
    let mut threads: Vec<Thread> = Standard::ALL.into_iter().flat_map(table).map(|line| line.thread()).collect();
    for i in 0..=100 {
        let pitch = fine + (coarse - fine) * f64::from(i) / 100.0;
        threads.extend((0..=100).map(|i| Thread::new(thin + (thick - thin) * f64::from(i) / 100.0, pitch)));
    }
    for thread in threads.into_iter().filter(|t| t.pitch < t.diameter / 2.0) {
        let class = Class::of(thread);
        assert!(class.allowance > 0.01 && class.allowance < 0.07 && class.flanks > 0.03 && class.flanks < 0.25 && class.outside > 0.03 && class.outside < 0.5, "{thread:?} {class:?}");
        let it = screw(thread.diameter, thread.pitch, ThreadFit::AsBought);
        assert!(0.0 < it.root() && it.root() < it.pitch_diameter() && it.pitch_diameter() < it.least() && it.least() < it.largest(), "{thread:?}");
        assert!(thread.largest_bore() < it.least(), "{thread:?}");
    }
    // So coarse and so much thinner that no root stays, which the step is to refuse.
    assert!(Screw { thinner: ThreadLimits::LOOSER[1], ..screw(1.0, 0.49, ThreadFit::AsBought) }.root() < 0.0);
}

#[test]
fn the_fit_in_a_file() {
    assert_eq!(ThreadFit::default(), ThreadFit::AsBought);
    for (fit, word) in [(ThreadFit::AsBought, "\"as_bought\""), (ThreadFit::Exact, "\"exact\"")] {
        assert_eq!(serde_json::to_string(&fit).unwrap(), word);
        assert_eq!(serde_json::from_str::<ThreadFit>(word).unwrap(), fit);
    }
    assert!(serde_json::from_str::<ThreadFit>("\"loose\"").is_err());
}
