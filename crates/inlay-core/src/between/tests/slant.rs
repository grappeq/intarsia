//! A part that is to be checked in a list with a turn to a slant: nothing is
//! said of it there ([`crate::between::says`]).

use super::*;
use crate::axis::tests::run::{turned_bar, UNDER, WIDE};
use crate::axis::tests::slant::facing;
use crate::timeline::tests::maps_of;
use crate::turn::tests::pocket;
use crate::views::tests::round::to;

/// With the part to be checked, from a cache too: from the slant on nothing is
/// said of it at any step, those above the slant among them, and all of it
/// again in the list without the slant.
#[test]
fn a_list_with_a_slant_says_nothing_of_the_part() {
    let mut p = turned_bar(vec![pocket("top", WIDE, 4.0), to("t180", 180.0), pocket("under", UNDER, 6.0), to("t30", 30.0), facing("f", 1.0), to("t0", 0.0), pocket("deep", WIDE, 9.0)]);
    p.design.as_mut().unwrap().models = vec![placed(1, [38.0, 25.0], [12.0, 9.0, 16.02])];
    let mut cache = Cache::default();
    let taken = |n: usize, cache: &mut Cache| {
        let part = Project { steps: p.steps[..n].to_vec(), ..p.clone() };
        let maps = maps_of(&part, &[(1, plate(12.0, 9.0, 16.02))]);
        timeline_with(&part, cache, Some(&maps)).unwrap()
    };
    let before = taken(3, &mut cache);
    assert!(!before.steps[0].against.is_empty() && !before.models.is_empty());
    for n in 4..=p.steps.len() {
        let (kept, fresh) = (taken(n, &mut cache), taken(n, &mut Cache::default()));
        for t in [&kept, &fresh] {
            assert!(t.models.is_empty() && t.steps.iter().all(|went| went.against.is_empty() && went.warnings.is_empty()), "{n}");
        }
        assert_eq!(kept.snapshots, fresh.snapshots, "{n}");
        let again = taken(3, &mut cache);
        assert_eq!(serde_json::to_string(&again.models).unwrap(), serde_json::to_string(&before.models).unwrap(), "{n}");
        assert_eq!(again.snapshots, before.snapshots, "{n}");
    }
}
