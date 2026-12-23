//! How far the bits of a file of several sides must stick out of the holder:
//! each step reckoned on the bar as thick as it lies there. Held to the same
//! list on the bed turned by hand, whose files are of one side each.

use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN};
use super::*;
use crate::stick_out::StickOut;
use crate::timeline::{export, timeline, Cache, StockFile};

/// The bar, 44.03 deep and 16.02 thick, on a machine whose holder is known:
/// 20 mm across, and `above` mm over the bed with Z fully up, which goes
/// down by `travel`. Of the bit only its length is known, if any.
fn held_so(steps: Vec<Step>, above: f64, travel: f64, length: Option<f64>) -> Project {
    let mut p = turned_bar(steps);
    p.machine.holder_diameter = Some(20.0);
    p.machine.holder_above_bed = Some(above);
    p.machine.travel_z = travel;
    p.machine.min_grip = Some(10.0);
    (p.tools[0].flute_length, p.tools[0].length) = (None, length);
    p
}

fn range(file: &StockFile) -> (Option<f64>, Option<f64>, bool) {
    assert_eq!((file.errors.as_slice(), file.problems.as_slice()), (&[][..], &[][..]));
    let [StickOut { least, most, fits, .. }] = file.built.as_ref().unwrap().stick_out.as_slice() else { panic!() };
    (*least, *most, *fits)
}

/// The list turned by hand, its tool travelling where the one on the axis
/// does: 30 mm over the axis, 5 over the chuck, which over the face that is
/// up is that less half of how thick the bar lies.
fn as_high_by_hand(p: &Project) -> Project {
    let mut hand = by_hand(p);
    for (step, lie) in hand.steps.iter_mut().zip(crate::turn::lies(p)) {
        let safe_height = 30.0 - lie.size(crate::turn::tests::edges::SIZE)[2] / 2.0;
        step.setup = Some(crate::project::Setup { safe_height, ..Default::default() });
    }
    hand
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
    for (above, travel, length) in [(190.0, 130.0, None), (90.0, 80.0, None), (190.0, 130.0, Some(60.0))] {
        for z in [OriginZ::Top, OriginZ::Bed] {
            for turned_first in [false, true] {
                let mut steps = all_round();
                if turned_first {
                    // The side at 90 first, and the first one last.
                    let first = steps.remove(0);
                    steps.extend([to("t0", 0.0), first]);
                }
                let mut p = held_so(steps, above, travel, length);
                p.base.origin.z = z;
                let (axis, hand) = (timeline(&p).unwrap(), timeline(&as_high_by_hand(&p)).unwrap());
                assert_eq!((axis.files.len(), hand.files.len()), (1, 4));
                let asked = range(&axis.files[0]);
                assert_eq!(asked, of_all(&hand.files), "{above} {z:?} {turned_first}");
                let built = axis.files[0].built.as_ref().unwrap();
                let said = built.stick_out[0].said.as_ref().unwrap();
                assert_eq!(built.before.iter().filter(|line| line.contains("stick out")).collect::<Vec<_>>(), [said]);
                let header = said.split("must stick out ").nth(1).unwrap().trim_end_matches('.');
                assert!(built.gcode.contains(&format!("\n(T1 stick out {header})\n")), "{said}");
                // Of some of the steps, the same as of those by hand.
                let ids = ["back".to_string(), "under".to_string()];
                let some = export(&p, &ids, &mut Cache::default()).unwrap();
                let theirs: Vec<StockFile> = hand.files.iter().filter(|f| ids.contains(&f.step_ids[0])).cloned().collect();
                let [one] = some.stick_out.as_slice() else { panic!() };
                assert_eq!((one.least, one.most, one.fits), of_all(&theirs));
            }
        }
    }
}

/// A pocket 9 deep at 90 is 35.03 mm over the bed, not 7.02: worked out by
/// hand, the bit must stick out 47.98 mm for the pocket at 0, 4 deep, with
/// the holder 60 mm over the bed at its lowest, and has 50 to give. Reckoned
/// 16.02 thick the pocket at 90 would ask 52.98 and the file be refused.
#[test]
fn a_deep_pocket_on_the_deep_side_raises_no_false_fault() {
    let steps = || vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)];
    let p = held_so(steps(), 190.0, 130.0, Some(60.0));
    assert_eq!(range(&timeline(&p).unwrap().files[0]), (Some(47.98), Some(50.0), true));
}

/// The other way, a bit that fits each side and not both: the pocket at 0
/// asks 51.98 mm of it, and at 90, 7.985 mm over 44.03 of material, the
/// holder 100 over the bed gives 47.98. By hand each file has a seating; the
/// one file has none, and says so.
#[test]
fn a_bit_that_no_one_seating_takes_round_the_bar_is_refused() {
    let p = held_so(vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)], 100.0, 36.0, None);
    let hand = timeline(&as_high_by_hand(&p)).unwrap();
    let each: Vec<_> = hand.files.iter().map(range).collect();
    assert_eq!(each, [(Some(51.98), Some(61.99), true), (Some(28.97), Some(47.98), true)]);
    let file = &timeline(&p).unwrap().files[0];
    assert!(!file.complete && file.built.is_none());
    let [why] = file.errors.as_slice() else { panic!("{:?}", file.errors) };
    assert!(why.contains("must stick out at least 52 mm for its tip to reach 4 mm below the top of the stock"), "{why}");
    assert!(why.contains("at most 47.9 mm for the Carvera Air to lift it 7.9"), "{why}");
}
