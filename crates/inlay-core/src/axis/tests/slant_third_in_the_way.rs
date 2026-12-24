//! A step on the shapes of two parts at a slant, and a third part in its way.
//! The parts are `slant_in_the_way`'s, the third one like them.

use super::slant_in_the_way::{both, cuts, first, from, known, list, not_known, refused, DEEP};
use super::slant_tied::made;
use super::*;
use crate::build::Built;
use crate::project::PlacedModel;
use crate::turn::in_the_way::refusals;

/// Three parts in one bar, the second and the third so far from the first, and
/// the holes of the first two cut: drilled (0) or pocketed (1).
fn of_three(degrees: f64, second: [f64; 3], third: [f64; 3], k: usize) -> Project {
    let way = first(degrees);
    let mut p = both(way, from(way, second), DEEP);
    let mut cut = cuts(&p)[k].clone();
    cut.region_ids.push(cut.region_ids[0] + 100);
    let its = both(way, from(way, third), DEEP).design.unwrap();
    let design = p.design.as_mut().unwrap();
    let mut layer = design.layers[2].clone();
    (layer.id, layer.model) = (3, Some(3));
    design.layers.push(layer);
    design.models.push(PlacedModel { id: 3, name: "third.step".into(), ..its.models[1].clone() });
    design.regions.extend(its.regions.into_iter().filter(|r| r.id >= 200).map(|mut r| {
        (r.id, r.layer) = (r.id + 100, 3);
        r.feature.as_mut().unwrap().model = 3;
        r
    }));
    list(&p, degrees, cut)
}

/// The third's shapes taken out.
fn third_bare(mut p: Project) -> Project {
    p.design.as_mut().unwrap().regions.retain(|r| r.id < 300);
    p
}

/// Beside the first along the bar, and the third over the one or the other.
const BESIDE: [f64; 3] = [41.0, 3.0, 2.0];

#[test]
fn a_third_part_in_the_way_of_a_step_on_two_is_named() {
    for degrees in [30.0, 300.0] {
        for k in 0..2 {
            for third in [[0.0, 0.0, 12.0], [41.0, 3.0, 14.0]] {
                let p = of_three(degrees, BESIDE, third, k);
                assert_eq!(refused(&p), Some(vec![known(degrees).replace("other.step", "third.step")]), "{degrees} {k} {third:?}");
                assert_eq!(refused(&third_bare(p)), Some(vec![not_known(degrees).replace("other.step", "third.step")]));
            }
            assert_eq!(refused(&of_three(degrees, BESIDE, [0.0, 0.0, -10.5], k)), None, "{degrees} {k}");
        }
    }
}

/// The file that is given out is asked itself, not only those of each part
/// alone. No step is known that comes to a move only the file of both has, for
/// between shapes it goes at the height of travel, so that one is put in its
/// place: of the same step, its second
/// part 10.5 lower, where in this list the third stands. It is not asked
/// against the two the step is on, though it goes through the second.
#[test]
fn the_file_given_out_is_held_against_a_third_part() {
    let below = [BESIDE[0], BESIDE[1], BESIDE[2] - 10.5];
    let p = of_three(30.0, BESIDE, below, 0);
    let mut lower = third_bare(of_three(30.0, below, below, 0));
    lower.design.as_mut().unwrap().models.truncate(2);
    let into_the_third = made(&lower, "drill");
    let alone = |shapes: &[u32]| -> Option<Built> {
        let mut own = p.clone();
        own.steps[1].region_ids.retain(|id| shapes.contains(id));
        Some(made(&own, "drill"))
    };
    assert_eq!(refusals(&p, 1, &made(&p, "drill"), &alone), Vec::<String>::new());
    let line = known(30.0).replace("other.step", "third.step");
    assert_eq!(refusals(&p, 1, &into_the_third, &alone), vec![line]);
}
