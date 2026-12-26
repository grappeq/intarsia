//! How far the bits of a file of several sides must stick out of the holder:
//! held to the same list on the bed turned by hand, whose files are of one
//! side each. How far the machine's Z goes is asked on the bed alone.

use super::run::{all_round, by_hand, turned_bar};
use super::*;
use crate::build::{build, Part};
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

/// How high the holder stands over the bed with Z fully up, and how far Z goes,
/// bound a bit on the bed: the least for its lowest Z and the most for its
/// highest. On the axis neither is asked, however little Z goes, alone and in
/// the list, and the file is the one made with neither typed.
///
/// By hand the pocket 4 deep in the 16.02 of the bar is 12.02 over the bed, and
/// the tool goes 5 over it: 90 - 60 - 12.02 is 17.98, and 90 - 21.02 is 68.98.
#[test]
fn the_machines_travel_bounds_a_bit_on_the_bed_alone() {
    let bare = held_so(all_round(), None);
    let lifts = |above: f64, travel: f64| {
        let mut p = bare.clone();
        (p.machine.holder_above_bed, p.machine.travel_z) = (Some(above), travel);
        p
    };
    let alone = |p: &Project, id: &str| build(p, id, Part::Pocket).unwrap();
    let whole = |p: &Project| timeline(p).unwrap().files.remove(0);
    for p in [lifts(90.0, 60.0), lifts(900.0, 130.0), lifts(20.0, 1.0)] {
        for id in ["top", "back", "under", "front"] {
            let built = alone(&p, id);
            assert_eq!(of_one(&built.stick_out), (None, None, true), "{id}");
            assert_eq!(built.gcode, alone(&bare, id).gcode);
        }
        let file = whole(&p);
        assert_eq!(range(&file), (Some(14.0), None, true));
        assert_eq!(file.built.unwrap().gcode, whole(&bare).built.unwrap().gcode);
    }
    let hand = by_hand(&lifts(90.0, 60.0));
    assert_eq!(of_one(&alone(&hand, "top").stick_out), (Some(17.98), Some(68.98), true));
    let why = build(&by_hand(&lifts(20.0, 60.0)), "top", Part::Pocket).unwrap_err();
    assert!(why[0].starts_with("With Z fully up the collet is 3.98 mm above the stock, too low for the Carvera Air to lift "), "{why:?}");
    let why = build(&by_hand(&lifts(90.0, 1.0)), "top", Part::Pocket).unwrap_err();
    assert!(why[0].ends_with("the file spans more height than the Carvera Air's Z travel (1 mm)."), "{why:?}");
}
