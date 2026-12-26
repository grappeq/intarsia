//! How far the bits of a file of several sides must stick out of the holder:
//! held to the same list on the bed turned by hand, whose files are of one
//! side each. No height bounds a bit on either.

use super::run::{all_round, by_hand, turned_bar};
use super::*;
use crate::build::{build, preview, Part};
use crate::stick_out::StickOut;
use crate::timeline::{export, timeline, Cache, StockFile};

/// The bar, 44.03 deep and 16.02 thick, on a machine whose holder is known:
/// 10 mm across. None of the bar is in the chuck and the holder is narrow
/// enough to pass beside it, so that it asks nothing.
/// Of the bit only its length is known, if any.
fn held_so(steps: Vec<Step>, length: Option<f64>) -> Project {
    let mut p = turned_bar(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    p.machine.holder_diameter = Some(10.0);
    p.machine.min_grip = Some(10.0);
    (p.tools[0].flute_length, p.tools[0].length) = (None, length);
    p
}

fn range(file: &StockFile) -> (Option<f64>, Option<f64>, bool) {
    assert_eq!((file.errors.as_slice(), file.problems.as_slice()), (&[][..], &[][..]));
    of_one(&file.built.as_ref().unwrap().stick_out)
}

fn of_one(list: &[StickOut]) -> (Option<f64>, Option<f64>, bool) {
    let [StickOut { least, most, fits, .. }] = list else { panic!() };
    (*least, *most, *fits)
}

/// The most of the leasts and the least of the mosts of the files by hand:
/// what one seating of the bit has to keep through all of them.
fn of_all(files: &[StockFile]) -> (Option<f64>, Option<f64>, bool) {
    let each: Vec<_> = files.iter().map(range).collect();
    let least = each.iter().filter_map(|r| r.0).reduce(f64::max);
    let most = each.iter().filter_map(|r| r.1).reduce(f64::min);
    (least, most, each.iter().all(|r| r.2))
}

/// All round the bar, wherever the work origin is: the one file asks of its
/// bit what the four by hand ask together, and says it in its header. The
/// deepest pocket, 13, asks 14 to keep the holder off the bar, and the bit has
/// its length less the 10 gripped to give, or nothing is said of the most.
#[test]
fn a_file_of_several_sides_asks_what_the_files_by_hand_ask_together() {
    use crate::project::OriginZ;
    for (length, most, words) in [(None, None, "at least 14"), (Some(60.0), Some(50.0), "14 to 50")] {
        for z in [OriginZ::Top, OriginZ::Bed] {
            for turned_first in [false, true] {
                let mut steps = all_round();
                if turned_first {
                    // The side at 90 first, and the first one last.
                    let first = steps.remove(0);
                    steps.extend([to("t0", 0.0), first]);
                }
                let mut p = held_so(steps, length);
                p.base.origin.z = z;
                let (axis, hand) = (timeline(&p).unwrap(), timeline(&by_hand(&p)).unwrap().files);
                assert_eq!((axis.files.len(), hand.len()), (1, 4));
                let file = range(&axis.files[0]);
                assert_eq!(file, of_all(&hand), "{length:?} {z:?} {turned_first}");
                assert_eq!(file, (Some(14.0), most, true));
                let built = axis.files[0].built.as_ref().unwrap();
                let said = built.stick_out[0].said.as_ref().unwrap();
                assert_eq!(built.before.iter().filter(|line| line.contains("stick out")).collect::<Vec<_>>(), [said]);
                assert!(built.gcode.contains(&format!("\n(T1 stick out {words} mm)\n")), "{said}");
                // Of some of the steps, the same as of those by hand.
                let ids = ["back".to_string(), "under".to_string()];
                let some = export(&p, &ids, &mut Cache::default()).unwrap();
                let theirs: Vec<StockFile> = hand.iter().filter(|f| ids.contains(&f.step_ids[0])).cloned().collect();
                assert_eq!(of_one(&some.stick_out), of_all(&theirs));
            }
        }
    }
}

/// No height of a file bounds a bit, on the axis or on the bed: a tip that
/// travels ever higher over the bar asks the same of it, alone and in the list.
#[test]
fn no_height_bounds_a_bit_on_the_bed_or_on_the_axis() {
    let bare = held_so(all_round(), None);
    for safe in [5.0, 25.0, 50.0] {
        let mut p = bare.clone();
        p.setup.safe_height = safe;
        for (p, whole) in [(p.clone(), true), (by_hand(&p), false)] {
            for id in ["top", "back", "under", "front"] {
                if whole || id == "top" {
                    assert_eq!(of_one(&build(&p, id, Part::Pocket).unwrap().stick_out), (None, None, true), "{id} {safe}");
                }
            }
            // Simulated, the pocket 4 deep asks what the holder does alone.
            let simulated = preview(&p, "top", Part::Pocket).unwrap();
            assert_eq!((of_one(&simulated.built.stick_out), simulated.problems), ((Some(5.0), None, true), vec![]), "{safe}");
        }
        assert_eq!(range(&timeline(&p).unwrap().files[0]), (Some(14.0), None, true));
    }
}
