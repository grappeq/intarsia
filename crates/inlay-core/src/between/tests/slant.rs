//! A part checked in a list with a turn to a slant, from which on the stock
//! is not built yet.

use super::*;
use crate::axis::tests::run::{turned_bar, UNDER, WIDE};
use crate::axis::tests::slant::facing;
use crate::timeline::tests::maps_of;
use crate::turn::tests::pocket;
use crate::views::tests::round::to;

/// What is said of the part at the end of the list.
fn ends(t: &Timeline) -> String {
    serde_json::to_string(&t.models).unwrap()
}

/// With the part checked, from a cache too: what a list with a slant says of
/// it is what the list up to the slant says.
#[test]
fn the_check_goes_no_further_than_the_first_slant() {
    let mut p = turned_bar(vec![pocket("top", WIDE, 4.0), to("t180", 180.0), pocket("under", UNDER, 6.0), to("t30", 30.0), facing("f", 1.0), to("t0", 0.0), pocket("deep", WIDE, 9.0)]);
    p.design.as_mut().unwrap().models = vec![placed(1, [38.0, 25.0], [12.0, 9.0, 16.02])];
    let mut cache = Cache::default();
    let taken = |n: usize, cache: &mut Cache| {
        let part = Project { steps: p.steps[..n].to_vec(), ..p.clone() };
        let maps = maps_of(&part, &[(1, plate(12.0, 9.0, 16.02))]);
        timeline_with(&part, cache, Some(&maps)).unwrap()
    };
    // The grid of a list with the slant and of one without is the same.
    assert_eq!(crate::against::Grid::of(&p).unwrap().cell, crate::against::Grid::of(&Project { steps: p.steps[..3].to_vec(), ..p.clone() }).unwrap().cell);
    let before = taken(3, &mut cache);
    assert!(!before.steps[2].against.is_empty());
    for n in 4..=p.steps.len() {
        let (kept, fresh) = (taken(n, &mut cache), taken(n, &mut Cache::default()));
        for t in [&kept, &fresh] {
            for (a, b) in t.steps.iter().zip(&before.steps) {
                assert_eq!((&a.against, &a.warnings), (&b.against, &b.warnings), "{n} {}", a.step_id);
            }
            assert_eq!(t.snapshots[n].heights, before.snapshots[3].heights, "{n}");
            assert_eq!(ends(t), ends(&before), "{n}");
        }
        assert_eq!(kept.snapshots, fresh.snapshots, "{n}");
    }
}
