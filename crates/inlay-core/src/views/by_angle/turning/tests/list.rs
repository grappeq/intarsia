//! The round stock as a kept view of a list: when it is made, what is kept of
//! it, and what comes up after it.

use super::*;

const CELL: f64 = 0.5;

fn cutter() -> ToolProfile {
    ToolProfile::flat(6.0)
}

/// Two slots at two angles, with 30 up.
fn slotted(section: Shape) -> Bar {
    let mut bar = Bar::new(section, 20.0, CELL);
    bar.slot([4.0, -20.0], [4.0, -2.0], 4.0);
    bar.turn(30.0);
    bar.slot([12.0, 3.0], [15.0, 3.0], 3.0);
    bar
}

/// Nothing is kept of a round stock that was asked for and not cut, or cut
/// in the air over the bar, and the list goes on as if it had not been.
#[test]
fn a_list_with_no_turning_cut_holds_no_round_stock() {
    for section in [flat(), round_bar()] {
        let mut bar = slotted(section);
        let was = bar.stock.clone();
        let round = bar.stock.round_stock().unwrap();
        assert!(bar.stock == was && was.by_angle().unwrap().1.round.is_none());
        bar.stock.put_round_aside(round, 1);
        bar.round(&cutter(), &[turn_under([10.0, 0.0, 40.0], 0.0, 360.0)]);
        assert!(bar.stock == was);
    }
    // The one sheet of a list of quarter angles has none to give.
    let map = HeightMap::new(20.0, 20.0, CELL);
    let sheet = Workpiece { owner: vec![0; map.z.len()], map, cut_by: Vec::new(), bodies: Vec::new(), aside: None };
    assert!(sheet.round_stock().is_none());
}

/// An uncut line says nothing: beyond a turned cut every view is the one it
/// would be without it, to the bit.
#[test]
fn a_view_is_as_it_was_beside_a_turned_cut() {
    for section in [flat(), round_bar()] {
        let plain = slotted(section);
        let mut bar = plain.clone();
        bar.round(&cutter(), &[turn_under([4.0, 0.0, 3.0], 0.0, 360.0)]);
        // The cutter ends at 7.
        let past = |map: &HeightMap| -> Vec<f32> { map.z.chunks(map.nx).flat_map(|row| row[14..].to_vec()).collect() };
        for degrees in [0.0, 30.0, 45.0, 90.0, 210.0] {
            let (a, b) = (bar.seen(degrees).map, plain.seen(degrees).map);
            bit_for_bit(&past(&a), &past(&b));
            assert!(a.z != b.z, "{degrees}");
        }
    }
}

/// What the flat views took is not kept in the round stock, nor what it took
/// in theirs.
#[test]
fn each_is_kept_by_its_own_cuts_alone() {
    for section in [flat(), round_bar()] {
        let mut bar = slotted(section);
        let mut plain = bar.clone();
        let stroke = turn_under([12.0, 0.0, 5.0], 100.0, 200.0);
        bar.round(&cutter(), &[stroke]);
        let mut alone = Around::uncut(section, 20.0, CELL);
        alone.cutting().cut(&cutter(), &stroke);
        let own = &bar.stock.by_angle().unwrap().1.round.as_ref().unwrap().own;
        assert!(**own == alone);
        assert!(bar.around().map().z.iter().zip(&own.map().z).any(|(a, b)| a < b), "the slots are in it as it comes up");
        bar.turn(0.0);
        plain.turn(0.0);
        let kept = |bar: &Bar| bar.stock.by_angle().unwrap().1.kept.iter().map(|view| view.own.clone()).collect::<Vec<_>>();
        assert_eq!(kept(&bar).len(), 1);
        assert!(kept(&bar) == kept(&plain));
    }
}

/// The view up after a stretch is the one a turn brings up; turned there and
/// back it is the bar it was; and the whole list twice is the same twice.
#[test]
fn a_view_after_a_turned_stretch_is_the_one_a_turn_brings_up() {
    for section in [flat(), round_bar()] {
        let list = || {
            let mut bar = slotted(section);
            bar.round(&cutter(), &[turn_under([12.0, 1.0, 5.0], 100.0, 340.0)]);
            let was = bar.stock.clone();
            for degrees in [90.0, 211.5, 30.0] {
                bar.turn(degrees);
            }
            same(&bar.stock, &was);
            bar.turn(77.0);
            bar.slot([11.0, 0.0], [13.0, 0.0], 2.0);
            bar.round(&cutter(), &[Stroke { from: [5.0, 0.0, 6.0], to: [9.0, 0.0, 6.0], turned: [0.0, 720.0] }]);
            bar.turn(0.0);
            bar
        };
        let (a, b) = (list(), list());
        assert!(a.stock == b.stock);
        assert!(a.around() == b.around());
    }
}

/// A direction last up before a stretch is given as it stood then, and seen
/// now with the stretch in it.
#[test]
fn a_direction_as_it_was_last_up_has_no_later_turned_cut_in_it() {
    let mut bar = slotted(flat());
    let at_30 = bar.stock.map.clone();
    bar.turn(90.0);
    bar.round(&cutter(), &[turn_under([12.0, 0.0, 5.0], 0.0, 360.0)]);
    bit_for_bit(&bar.stock.as_last_up_at(at(30.0)).unwrap().map.z, &at_30.z);
    assert!(bar.seen(30.0).map.z.iter().zip(&at_30.z).any(|(now, then)| now < then));
}

/// A line whose end a view took, and whose middle a bit beside the axis: gone
/// down to where the bit was, though neither cut alone says so.
#[test]
fn a_line_cut_in_its_middle_after_its_end_is_gone_is_kept_so() {
    let mut bar = Bar::new(round_bar(), 14.0, 0.2);
    bar.turn(60.0);
    bar.slot([7.0, 0.0], [7.0, 0.0], 7.0);
    // Across from 1 to 7, and up from 1: the line at 60 is in it from 2 to 8.1.
    let beside = Stroke { from: [7.0, 4.0, 1.0], to: [7.0, 4.0, 1.0], turned: [0.0; 2] };
    bar.round(&cutter(), &[beside]);
    assert!((bar.around().distance(7.0, 60.0).unwrap() - 2.0).abs() < 1e-3);
    for up in [60.0, 0.0] {
        bar.turn(up);
        let top = bar.top(60.0, 7.0, 0.05);
        assert!(top > 1.9 && top < 2.3, "with {up} up: {top}");
    }
}
