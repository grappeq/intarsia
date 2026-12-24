//! How far the bits of a file of several sides must stick out of the holder:
//! each step reckoned from the axis, on the bar as thick as it lies there.
//! Held to the same list on the bed turned by hand, whose files are of one
//! side each, with the holder as high over the bed as it is over the axis and
//! the half of the bar under that.

use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN, UP};
use super::*;
use crate::build::{build, Part};
use crate::project::Setup;
use crate::stick_out::StickOut;
use crate::timeline::{export, timeline, Cache, StockFile};
use crate::turn::tests::edges::SIZE;

/// The bar, 44.03 deep and 16.02 thick, on a machine whose holder is known:
/// 10 mm across, and `top` mm over the axis with Z fully up, which goes down
/// by `travel`. None of the bar is in the chuck and the holder is narrow
/// enough to pass beside it, so that it asks nothing. How high the holder is
/// over the bed is typed too, too high for any of it: no stick-out is to be
/// reckoned from it.
/// Of the bit only its length is known, if any.
fn held_so(steps: Vec<Step>, top: f64, travel: f64, length: Option<f64>) -> Project {
    let mut p = turned_bar(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    p.machine.holder_diameter = Some(10.0);
    p.machine.holder_above_bed = Some(900.0);
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(top);
    p.machine.travel_z = travel;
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

/// The files of the list turned by hand, in its order, each with the holder
/// where the axis has it: `top` over the middle of the bar as it lies for
/// the file, which is half of how thick it lies over the bed. The tool
/// travels where the one on the axis does: 28.427 over the axis, 5 over the
/// circle the bar sweeps, which over the face that is up is that less the same
/// half.
fn by_hand_as_high(p: &Project) -> Vec<StockFile> {
    let top = p.machine.axis.unwrap().axis_below_top.unwrap();
    let mut hand = by_hand(p);
    let halves: Vec<f64> = crate::turn::lies(p).iter().map(|lie| lie.size(SIZE)[2] / 2.0).collect();
    for (step, half) in hand.steps.iter_mut().zip(&halves) {
        step.setup = Some(Setup { safe_height: UP - half, ..Default::default() });
    }
    let mut files: Vec<StockFile> = Vec::new();
    let cuts: Vec<usize> = (0..p.steps.len()).filter(|&at| p.steps[at].task.cuts()).collect();
    for half in [SIZE[2] / 2.0, SIZE[1] / 2.0] {
        hand.machine.holder_above_bed = Some(top + half);
        let of_this: Vec<StockFile> = timeline(&hand).unwrap().files;
        assert_eq!(of_this.len(), cuts.len());
        files.extend(of_this.into_iter().zip(&cuts).filter(|(_, &at)| halves[at] == half).map(|(file, _)| file));
    }
    assert_eq!(files.len(), cuts.len());
    files
}

/// The most of the leasts and the least of the mosts of the files by hand:
/// what one seating of the bit has to keep through all of them.
fn of_all(files: &[StockFile]) -> (Option<f64>, Option<f64>, bool) {
    let each: Vec<_> = files.iter().map(range).collect();
    let least = each.iter().filter_map(|r| r.0).fold(f64::NEG_INFINITY, f64::max);
    let most = each.iter().filter_map(|r| r.1).fold(f64::INFINITY, f64::min);
    (Some(least), Some(most), each.iter().all(|r| r.2))
}

/// All round the bar, wherever the work origin is: the one file asks of its
/// bit what the four by hand ask together, and says it in its header.
#[test]
fn a_file_of_several_sides_asks_what_the_files_by_hand_ask_together() {
    use crate::project::OriginZ;
    // The pocket at 180 is cut 8.01 - 6 = 2.01 over the axis, the lowest of
    // the four. With the holder 190 - 130 = 60 over it at its lowest that asks
    // 57.99, and 180 - 130 = 50 asks 47.99; 90 - 80 = 10 asks 7.99, and the pocket 13 deep asks 14 to
    // keep the holder off the bar. Lifted 28.427 over the axis there is
    // 190 or 90 less that to give, or the 60 of the bit less the 10 gripped.
    for (top, travel, length, asked) in [
        (190.0, 130.0, None, (57.99, 161.57)),
        (90.0, 80.0, None, (14.0, 61.57)),
        (180.0, 130.0, Some(60.0), (47.99, 50.0)),
    ] {
        for z in [OriginZ::Top, OriginZ::Bed] {
            for turned_first in [false, true] {
                let mut steps = all_round();
                if turned_first {
                    // The side at 90 first, and the first one last.
                    let first = steps.remove(0);
                    steps.extend([to("t0", 0.0), first]);
                }
                let mut p = held_so(steps, top, travel, length);
                p.base.origin.z = z;
                let (axis, hand) = (timeline(&p).unwrap(), by_hand_as_high(&p));
                assert_eq!((axis.files.len(), hand.len()), (1, 4));
                let file = range(&axis.files[0]);
                assert_eq!(file, of_all(&hand), "{top} {z:?} {turned_first}");
                assert_eq!(file, (Some(asked.0), Some(asked.1), true));
                let built = axis.files[0].built.as_ref().unwrap();
                let said = built.stick_out[0].said.as_ref().unwrap();
                assert_eq!(built.before.iter().filter(|line| line.contains("stick out")).collect::<Vec<_>>(), [said]);
                let header = said.split("must stick out ").nth(1).unwrap().trim_end_matches('.');
                assert!(built.gcode.contains(&format!("\n(T1 stick out {header})\n")), "{said}");
                // Of some of the steps, the same as of those by hand.
                let ids = ["back".to_string(), "under".to_string()];
                let some = export(&p, &ids, &mut Cache::default()).unwrap();
                let theirs: Vec<StockFile> = hand.iter().filter(|f| ids.contains(&f.step_ids[0])).cloned().collect();
                assert_eq!(of_one(&some.stick_out), of_all(&theirs));
            }
        }
    }
}

/// A pocket 9 deep at 90 is 22.015 - 9 = 13.015 over the axis, not 8.01 - 9 =
/// -0.99. With the holder 180 - 130 = 50 over the axis at its lowest the
/// pocket at 0, 4 deep, asks 50 - 4.01 = 45.99, and the bit has 60 - 10 = 50
/// to give. Reckoned 16.02 thick the pocket at 90 would ask 50.99 and the
/// file be refused.
#[test]
fn a_deep_pocket_on_the_deep_side_raises_no_false_fault() {
    let steps = vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)];
    let p = held_so(steps, 180.0, 130.0, Some(60.0));
    assert_eq!(range(&timeline(&p).unwrap().files[0]), (Some(45.99), Some(50.0), true));
}

/// The other way, a bit that fits each side and not both. The holder goes
/// from 100 over the axis down to 100 - 36 = 64. The pocket at 0 asks 64 -
/// 4.01 = 59.99, and lifted to 28.427 has 71.57. The one at 90 asks 64 - 13.015 =
/// 50.985, and lifted to 43.427, 20 over the bar, has 56.57. Alone each has a
/// seating; the one file has none, and says so.
#[test]
fn a_bit_that_no_one_seating_takes_round_the_bar_is_refused() {
    let mut p = held_so(vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)], 100.0, 36.0, None);
    p.steps[2].setup = Some(Setup { safe_height: 20.0, ..Setup::default() });
    let each = ["top", "back"].map(|id| of_one(&build(&p, id, Part::Pocket).unwrap().stick_out));
    assert_eq!(each, [(Some(59.99), Some(71.57), true), (Some(50.99), Some(56.57), true)]);
    let file = &timeline(&p).unwrap().files[0];
    assert!(!file.complete && file.built.is_none());
    assert_eq!(
        file.errors,
        [format!(
            "\"{}\" must stick out at least 60 mm for its tip to reach 4 mm below the top of the bar with Z fully down, and at most 56.5 mm for the Carvera Air to lift it 43.43 mm over the 4th axis, clear of the bar as it turns, with Z fully up: the file spans more height than the Carvera Air's Z travel (36 mm).",
            p.tools[0].name
        )]
    );
}
