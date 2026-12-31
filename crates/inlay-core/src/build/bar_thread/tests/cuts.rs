//! The thread that the file cuts, held against the numbers of published tables: class 6g of ISO
//! 965-2 and 2A of ASME B1.1, the middle of the largest and the least at the flanks.

use super::*;

/// How far off a flank or a root may be, mm: 0.01 of the groove's width is 0.0087 out from the axis.
const TRUE: f64 = 0.0087;

/// A peg so thick and 10 mm long, free all round, its thread from end to end.
fn plain(peg: f64, change: impl FnOnce(&mut BarThread)) -> Scene {
    in_a(Far::Tailstock, peg, &[[0.0, peg / 2.0], [10.0, peg / 2.0]], thread(0.0, 10.0, change))
}

/// The thread is its numbers from end to end: its flanks and its root at every place, and its lead,
/// its hand and its width at lines all round.
fn is_true(it: Is, peg: f64, change: impl FnOnce(&mut BarThread)) -> (Built, Cut) {
    let (file, cut) = cut(&plain(peg, |task| {
        task.ridge = 0.005;
        change(task);
    }));
    let [deep, stays] = it.off(&cut, [0.0, 10.0], |_| peg / 2.0);
    assert!(deep < TRUE && stays < TRUE, "{deep} too deep, {stays} stays");
    for k in 0..8 {
        let round = f64::from(k) / 8.0;
        let grooves = it.grooves(&cut, [0.0, 10.0], round);
        assert!(grooves.len() as f64 >= 10.0 / it.pitch - 1.5, "{grooves:?}");
        for [middle, wide] in grooves {
            assert!((wide - it.pitch / 2.0).abs() < 0.01, "{wide} wide at {middle}");
            // Where the first start is on this line, and how many pitches on from it this is.
            let on = (middle - it.hand * round * it.pitch * f64::from(it.starts)) / it.pitch;
            assert!((on - on.round()).abs() * it.pitch < 0.005, "{middle} at {round}");
        }
    }
    assert_eq!(file.warnings, [""; 0]);
    (file, cut)
}

#[test]
fn m3() {
    is_true(Is { flanks: 2.6175, root: 2.329, pitch: 0.5, ..measured::M6 }, 2.97, |task| (task.diameter, task.pitch) = (3.0, 0.5));
}

#[test]
fn m6() {
    is_true(measured::M6, 5.94, |_| ());
}

#[test]
fn m10() {
    is_true(Is { flanks: 8.928, root: 8.0617, pitch: 1.5, ..measured::M6 }, 9.95, |task| (task.diameter, task.pitch) = (10.0, 1.5));
}

#[test]
fn m20_fine() {
    is_true(Is { flanks: 19.265, root: 18.688, pitch: 1.0, ..measured::M6 }, 19.93, |task| (task.diameter, task.pitch) = (20.0, 1.0));
}

/// 1/4-20 UNC: 0.2127 to 0.2164 inch at the flanks.
#[test]
fn a_quarter_inch() {
    is_true(Is { flanks: 5.4496, root: 4.717, pitch: 1.27, ..measured::M6 }, 6.3, |task| (task.diameter, task.pitch) = (6.35, 1.27));
}

/// Of the other hand the same shape is far off: that is seen.
#[test]
fn a_left_hand_goes_the_other_way() {
    let left = Is { hand: -1.0, ..measured::M6 };
    let (_, cut) = is_true(left, 5.94, |task| task.hand = Hand::Left);
    assert!(measured::M6.off(&cut, [2.0, 8.0], |_| 2.97)[0] > 0.4);
}

/// A right hand by a part's own triangles, laid out by hand here: a quarter of a turn from the
/// back to the top, and a quarter of the lead towards the far end. That is a right hand with X
/// along the bar, Y to the back and Z up.
#[test]
fn a_right_hand_goes_up_at_the_back_towards_the_far_end() {
    let (_, cut) = cut(&plain(5.94, |_| ()));
    for (x, [y, z]) in [(5.0, [1.0, 0.0]), (5.25, [0.0, 1.0]), (5.5, [-1.0, 0.0]), (5.75, [0.0, -1.0])] {
        let round = f64::atan2(z, y) / std::f64::consts::TAU;
        assert!(cut.stands(x, round, 2.97) < 2.36, "{x}");
        assert!(cut.stands(x + 0.5, round, 2.97) > 2.96, "{x}");
    }
}

/// The axis that counts the other way turns the bar the other way in the file, and the bar comes
/// out the same.
#[test]
fn the_hand_holds_on_an_axis_that_counts_the_other_way() {
    let mut scene = plain(5.94, |_| ());
    let one = file_of(&scene).unwrap();
    let sign = &mut scene.p.machine.axis.as_mut().unwrap().a_sign;
    *sign = Some(-sign.unwrap_or(1));
    let (other, cut) = cut(&scene);
    assert_ne!(one.gcode, other.gcode);
    let [deep, stays] = measured::M6.off(&cut, [0.0, 10.0], |_| 2.97);
    assert!(deep < TRUE && stays < TRUE);
}

/// By its own numbers and 0.1 thinner: 5.350 and 4.773 less 0.1.
#[test]
fn exact_and_thinner() {
    is_true(Is { flanks: 5.250, root: 4.673, ..measured::M6 }, 5.94, |task| (task.fit, task.thinner) = (ThreadFit::Exact, 0.1));
}

#[test]
fn two_starts_are_half_a_turn_apart() {
    let it = Is { starts: 2, ..measured::M6 };
    let (_, cut) = is_true(it, 5.94, |task| task.starts = 2);
    // On one line the grooves are a pitch apart, and on the line across from it halfway between
    // those of one start alone.
    let of = |round: f64| it.grooves(&cut, [2.0, 8.0], round).iter().map(|one| one[0].rem_euclid(2.0)).collect::<Vec<_>>();
    assert!(of(0.0).iter().any(|x| (x - 1.0).abs() < 0.01) && of(0.5).iter().any(|x| (x - 1.0).abs() < 0.01));
}

/// Steep: the V cuts wider than itself. It takes no more than the thread's own from its flanks, and
/// leaves a little at them.
#[test]
fn eight_starts_of_a_left_hand() {
    let it = Is { flanks: 2.6175, root: 2.329, pitch: 0.5, starts: 8, hand: -1.0 };
    let (_, cut) = cut(&plain(2.97, |task| (task.diameter, task.pitch, task.starts, task.hand) = (3.0, 0.5, 8, Hand::Left)));
    let [deep, stays] = it.off(&cut, [0.0, 10.0], |_| 1.485);
    assert!(deep < 0.003 && stays < 0.03, "{deep} too deep, {stays} stays");
}

/// A point alone against either flank would leave 0.14 mm at the root.
#[test]
fn a_point_leaves_no_more_at_the_root_than_the_ridge() {
    for (ridge, most) in [(0.02, 0.02), (0.005, 0.005), (0.5, 0.07)] {
        let (_, cut) = cut(&plain(5.94, |task| (task.tool_id, task.ridge) = (Some("point".into()), ridge)));
        let [deep, stays] = measured::M6.off(&cut, [0.0, 10.0], |_| 2.97);
        assert!(deep < TRUE && stays < most + 0.004, "{ridge}: {deep} too deep, {stays} stays");
    }
}

/// Square to a flank half of what stands out from the axis.
#[test]
fn a_sharper_v_leaves_no_more_up_the_flanks_than_the_ridge() {
    for (ridge, tool) in [(0.02, "sharp"), (0.05, "sharp"), (0.01, "sharp point")] {
        let mut scene = plain(5.94, |task| (task.tool_id, task.ridge) = (Some(tool.into()), ridge));
        scene.p.tools.push(v("sharp point", 6.0, 0.0, 40.0));
        let (file, cut) = cut(&scene);
        let [deep, stays] = measured::M6.off(&cut, [0.0, 10.0], |_| 2.97);
        assert!(deep < 0.003 && stays < 2.0 * ridge + 0.004 && stays > ridge, "{ridge}: {deep} too deep, {stays} stays");
        assert_eq!(file.warnings, [""; 0]);
    }
}

/// 0.2 wide, and the root is 0.1667: it stands on both flanks 0.029 over the root.
#[test]
fn a_tip_wider_than_the_root_stays_up() {
    let (file, cut) = cut(&plain(5.94, |task| task.tool_id = Some("blunt".into())));
    let [deep, stays] = measured::M6.off(&cut, [0.0, 10.0], |_| 2.97);
    assert!(deep < 0.003 && (0.027..0.033).contains(&stays), "{deep} too deep, {stays} stays");
    assert_eq!(file.warnings, ["The root stays 0.03 mm high: the tip of \"blunt\" is 0.2 mm wide, and the root of an M6 thread is 0.16."]);
}

/// No deeper at once than the row says, whatever the pass and wherever it goes in, and the same file
/// each time.
fn goes_no_deeper_at_once(tool: &str, starts: u32) {
    // In the middle of a peg it goes in where nothing is cut.
    let part = turned(&[[0.0, 2.97], [6.0, 2.97]], 120);
    let scene = of_the(part.clone(), Far::Tailstock, 5.94, thread(1.0, 5.0, |task| (task.tool_id, task.starts) = (Some(tool.into()), starts)));
    let file = file_of(&scene).unwrap();
    let takes = judged(&scene, &file, &part, None).takes;
    assert!(takes < 0.35 && takes > 0.2, "{tool}: {takes}");
    assert_eq!(file.gcode, file_of(&scene).unwrap().gcode);
}

#[test]
fn no_deeper_at_once_than_the_row_says() {
    goes_no_deeper_at_once("v", 1);
}

#[test]
fn two_starts_of_a_sharp_v_no_deeper_at_once_than_the_row_says() {
    goes_no_deeper_at_once("sharp", 2);
}

/// The last pass of each way once more, and the thread no other.
#[test]
fn the_last_pass_twice() {
    let once = file_of(&plain(5.94, |_| ())).unwrap();
    let (twice, cut) = cut(&plain(5.94, |task| task.twice = true));
    assert!(twice.stats.cutting_length > once.stats.cutting_length * 1.1);
    assert!(measured::M6.off(&cut, [0.0, 10.0], |_| 2.97)[0] < TRUE);
}
