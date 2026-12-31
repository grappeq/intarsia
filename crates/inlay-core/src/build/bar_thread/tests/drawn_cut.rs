//! A thread that is drawn on the part, picked and cut as it is drawn: held against the same thread by
//! its numbers, against the part's own triangles, and however the part lies.

use super::super::turning_tasks::lathe;
use super::*;
use crate::build::grooves::listed::listed;
use crate::build::turning_tasks::OnTheAxis;
use crate::drawn_threads::tests::{End, Screw};
use crate::holes::Placing;
use crate::project::Up;
use crate::toolpath::P3;

/// How far off the round its triangles are, mm: of a fine file and of a rough one.
const FINE: f64 = 0.01;
const ROUGH: f64 = 0.05;

/// The points that pick the grooves of the one part of a scene, whose file has `part`.
pub(super) fn starts(scene: &Scene, part: &[Triangle]) -> Vec<P3> {
    listed(&scene.p, 1, part).unwrap().grooves.iter().map(|groove| groove.at).collect()
}

/// The step's thread.
pub(super) fn task(scene: &mut Scene) -> &mut BarThread {
    let of = |step: &mut Step| matches!(step.task, Task::BarThread(_));
    let at = scene.p.steps.iter_mut().position(|step| of(step)).unwrap();
    let Task::BarThread(task) = &mut scene.p.steps[at].task else { panic!() };
    task
}

/// A part with a thread drawn on it, in a bar 2 mm thicker that is turned down to it first, and the step
/// on its first groove.
pub(super) fn drawn(part: &[Triangle], far: Far, change: impl FnOnce(&mut BarThread)) -> Scene {
    let out = part.iter().flatten().map(|p| p[1].hypot(p[2])).fold(0.0, f64::max);
    let mut scene = of_the(part.to_vec(), far, 2.0 * out + 2.0, step("x", Vec::new(), Task::BarThread(BarThread { tool_id: Some("v".into()), ..BarThread::new(1) })));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let picked = starts(&scene, part)[0];
    task(&mut scene).drawn = Some(picked);
    change(task(&mut scene));
    scene
}

/// What is said of a file but for the stems beside the part, which the profile above it leaves.
pub(super) fn said(file: &Built) -> Vec<String> {
    file.warnings.iter().filter(|line| !line.starts_with("This step cuts into the stem ")).cloned().collect()
}

/// The part as it lies in the bar.
fn in_the_bar(scene: &Scene) -> Vec<Triangle> {
    OnTheAxis::about(&scene.p, &scene.parts.get(1).unwrap().as_given())
}

/// How far the step's file goes into the part.
fn into(scene: &Scene, file: &Built) -> f64 {
    goes_into(scene, file, &in_the_bar(scene))
}

/// The same thread on a peg, by its numbers.
fn by_numbers(screw: &Screw, far: Far) -> Scene {
    let (skin, pitch, long) = (screw.diameter / 2.0, screw.pitch, screw.long());
    let cone = 0.75 * pitch;
    let low = if screw.chamfer { vec![[0.0, skin - cone], [cone, skin]] } else { vec![[0.0, skin]] };
    let [end, root] = [9.0 * pitch, skin - 0.6134 * pitch];
    let (to, high) = match screw.end {
        End::Face => (long, vec![[long, skin]]),
        End::Chamfer => (long - cone, vec![[long - cone, skin], [long, skin - cone]]),
        End::Relief => (end, vec![[end, skin], [end, root - 0.1 * pitch], [long, root - 0.1 * pitch]]),
        End::Shoulder => (end, vec![[end, skin], [end, skin + 1.5 * pitch], [long, skin + 1.5 * pitch]]),
        End::Square => (end, vec![[long, skin]]),
        End::Fades => panic!("not by its numbers"),
    };
    let profile: Vec<[f64; 2]> = low.into_iter().chain(high).collect();
    let out = profile.iter().map(|p| p[1]).fold(0.0, f64::max);
    let mut scene = in_a(far, 2.0 * out + 2.0, &profile, thread(if screw.chamfer { cone } else { 0.0 }, to, |task| {
        (task.diameter, task.pitch, task.hand, task.starts, task.fit) = (screw.diameter, pitch, screw.hand, screw.starts, ThreadFit::Exact);
    }));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    scene
}

fn is_the_same(screw: Screw, far: Far) {
    let (drawn, typed) = (drawn(&screw.part(FINE), far, |_| ()), by_numbers(&screw, far));
    let ((file, is), (other, by)) = (cut(&drawn), cut(&typed));
    let off = is.off(&by, screw.diameter / 2.0, screw.long()).max(by.off(&is, screw.diameter / 2.0, screw.long()));
    // A shoulder lifts the V out. There the two have their places up to 0.05 mm along the bar apart, and
    // each goes as high as either side of a place asks, which is a V's slope of that. How deep a way goes
    // at the most, and with it the depths on the way down, is counted from there: what is left is the same.
    let apart = if screw.end == End::Shoulder { 0.05 * 3f64.sqrt() } else { 0.0 };
    assert!(off < 0.01 + apart, "{screw:?}: {off}");
    for i in 0..600 {
        let (x, round) = (f64::from(i) / 600.0 * screw.long(), (0.618 * f64::from(i)).fract());
        let [a, b] = [&is, &by].map(|cut| cut.stands(x, round, screw.diameter / 2.0));
        assert!((a - b).abs() < 0.01 + if x > 7.0 * screw.pitch { apart } else { 0.0 }, "{screw:?} {x} {round}: {a} {b}");
    }
    // Of the peg that it is a little too thick for a bought screw. The ends are said alike.
    let places = |file: &Built| said(file).iter().filter_map(|line| Some(line.strip_prefix("The thread is not whole from ")?.split(':').next()?.to_string())).collect::<Vec<_>>();
    assert_eq!(places(&file), places(&other));
    assert_eq!(said(&file).len() + 1, said(&other).len());
}

const M6: fn() -> Screw = || Screw::of(6.0, 1.0);

#[test]
fn from_a_free_end_to_the_other_as_by_its_numbers() {
    is_the_same(M6(), Far::Free);
}

#[test]
fn through_a_chamfer_at_each_end_as_by_its_numbers() {
    is_the_same(Screw { chamfer: true, end: End::Chamfer, ..M6() }, Far::Free);
}

#[test]
fn into_a_relief_groove_as_by_its_numbers() {
    is_the_same(Screw { chamfer: true, end: End::Relief, hand: Hand::Left, ..M6() }, Far::Tailstock);
}

#[test]
fn up_to_a_shoulder_as_by_its_numbers() {
    is_the_same(Screw { end: End::Shoulder, ..M6() }, Far::Tailstock);
}

#[test]
fn two_starts_as_by_their_numbers() {
    is_the_same(Screw { starts: 2, ..Screw::of(10.0, 1.5) }, Far::Tailstock);
}

#[test]
fn four_starts_of_a_left_hand_as_by_their_numbers() {
    is_the_same(Screw { starts: 4, hand: Hand::Left, chamfer: true, end: End::Relief, ..Screw::of(8.0, 1.0) }, Far::Tailstock);
}

/// Of rough triangles as well, the whole thread is its numbers and the part is cut into no more than
/// they lie wrong by.
fn is_whole_of_rough_triangles(screw: Screw) {
    let scene = drawn(&screw.part(ROUGH), Far::Tailstock, |_| ());
    let (file, cut) = cut(&scene);
    assert!(into(&scene, &file) < ROUGH, "{screw:?}: {}", into(&scene, &file));
    assert_eq!(said(&file), [""; 0], "{screw:?}");
    let is = Is { flanks: screw.diameter - 0.6495 * screw.pitch, root: screw.diameter - 1.2268 * screw.pitch, pitch: screw.pitch, starts: screw.starts, hand: if screw.hand == Hand::Right { 1.0 } else { -1.0 } };
    let mut most = [0.0f64; 2];
    for i in 0..400 {
        let (x, round) = (screw.pitch + 7.0 * screw.pitch * f64::from(i) / 400.0, 0.37 + 0.618 * f64::from(i));
        let (stands, wanted) = (cut.stands(x, round.rem_euclid(1.0), screw.diameter / 2.0), is.at(x, round - screw.turned).min(screw.diameter / 2.0));
        most = [most[0].max(wanted - stands), most[1].max(stands - wanted)];
    }
    assert!(most[0] < 0.03 && most[1] < 0.04, "{screw:?}: {most:?}");
}

#[test]
fn of_rough_triangles_it_is_whole() {
    is_whole_of_rough_triangles(Screw { chamfer: true, end: End::Chamfer, turned: 0.31, ..M6() });
}

#[test]
fn of_rough_triangles_two_starts_are_whole() {
    is_whole_of_rough_triangles(Screw { starts: 2, hand: Hand::Left, end: End::Relief, ..Screw::of(10.0, 1.5) });
}

/// Where the drawing is shallower than its root the thread stays so, and by how much is said.
fn fades_as_it_is_drawn(screw: Screw, off: f64) {
    let scene = drawn(&screw.part(off), Far::Tailstock, |_| ());
    let (file, cut) = cut(&scene);
    assert!(into(&scene, &file) < 0.05, "{screw:?}: {}", into(&scene, &file));
    let [line] = &said(&file)[..] else { panic!("{:?}", file.warnings) };
    let words: Vec<f64> = line.split(' ').filter_map(|word| word.parse().ok()).collect();
    let [from, to, by] = words[..] else { panic!("{line}") };
    assert!(line.starts_with("The thread is not whole from ") && line.contains(" mm: the part keeps \"v\" up there, by up to "), "{line}");
    let pitch = screw.pitch;
    assert!((7.0..8.3).contains(&(from / pitch)) && (9.0..9.9).contains(&(to / pitch)) && (0.4..0.67).contains(&(by / pitch)), "{line}");
    // It is cut as far as it is drawn all the same: a pitch on in the fade the root is 0.35 of a pitch higher.
    let root = (screw.diameter - 1.2268 * pitch) / 2.0;
    let hand = if screw.hand == Hand::Right { 1.0 } else { -1.0 };
    let x = 8.6 * pitch;
    let stands = cut.stands(x, (screw.turned + hand * x / pitch / f64::from(screw.starts)).rem_euclid(1.0), screw.diameter / 2.0);
    assert!((root + 0.14 * pitch..root + 0.3 * pitch).contains(&stands), "{stands} over {root}");
}

#[test]
fn a_thread_that_fades_out_is_no_deeper_than_it_is_drawn() {
    fades_as_it_is_drawn(Screw { end: End::Fades, ..M6() }, FINE);
}

#[test]
fn two_starts_that_fade_out() {
    fades_as_it_is_drawn(Screw { end: End::Fades, starts: 2, hand: Hand::Left, turned: 0.7, ..M6() }, FINE);
}

#[test]
fn a_thread_of_rough_triangles_that_fades_out() {
    fades_as_it_is_drawn(Screw { end: End::Fades, ..Screw::of(10.0, 1.5) }, ROUGH);
}

fn leaves_what_is_past_it(hand: Hand, starts: u32) {
    let screw = Screw { end: End::Square, chamfer: true, hand, starts, turned: 0.2, ..M6() };
    let scene = drawn(&screw.part(FINE), Far::Tailstock, |_| ());
    let (file, cut) = cut(&scene);
    assert!(into(&scene, &file) < 0.05, "{}", into(&scene, &file));
    let past = (0..36).map(|k| cut.stands(9.06, f64::from(k) / 36.0, 3.0)).fold(f64::INFINITY, f64::min);
    assert!(past > 2.95, "{past}");
    assert!(said(&file).len() == 1 && file.warnings[0].starts_with("The thread is not whole from 8."), "{:?}", file.warnings);
}

#[test]
fn a_thread_that_ends_in_the_bar_leaves_what_is_past_it() {
    leaves_what_is_past_it(Hand::Right, 1);
}

#[test]
fn two_starts_that_end_in_the_bar_leave_what_is_past_them() {
    leaves_what_is_past_it(Hand::Left, 2);
}

/// How far a drawn round root is cut into. The V is flat at its tip, and by the numbers alone its
/// corner would go 0.0265 of the pitch into the round, 0.05 mm from a pitch of 1.9 on: there it goes
/// up the flank until less is left of that.
fn a_round_root_is_kept(diameter: f64, pitch: f64, at: [f64; 2]) {
    let screw = Screw { round: true, ..Screw::of(diameter, pitch) };
    let scene = drawn(&screw.part(FINE), Far::Tailstock, |_| ());
    let (file, cut) = cut(&scene);
    let root = (diameter - 1.2268 * pitch) / 2.0;
    // By the round itself, and the flank on from where that ends.
    let mut most = [0.0f64; 3];
    for i in 0..600 {
        let round = 0.618 * f64::from(i);
        let off = pitch * (f64::from(i) / 300.0 - 1.0) * 7.0 / 16.0;
        let x = pitch * (f64::from(i % 8) + 2.0 + round.rem_euclid(1.0)) + off;
        let hollow = pitch * 3f64.sqrt() / 12.0;
        let is = root + if off.abs() < pitch / 8.0 { hollow - (hollow * hollow - off * off).sqrt() } else { (off.abs() - pitch / 12.0) * 3f64.sqrt() };
        let stands = cut.stands(x, round.rem_euclid(1.0), diameter / 2.0);
        most[0] = most[0].max(is - stands);
        most[if off.abs() < pitch / 8.0 { 1 } else { 2 }] = most[if off.abs() < pitch / 8.0 { 1 } else { 2 }].max(stands - is);
    }
    assert!((at[0]..at[1]).contains(&most[0]) && most[1] < 0.035 && most[2] < 0.02, "M{diameter}x{pitch}: {most:?}");
    assert!(into(&scene, &file) < 0.045);
    assert_eq!(said(&file), [""; 0]);
}

#[test]
fn a_round_root_of_a_pitch_of_1() {
    a_round_root_is_kept(6.0, 1.0, [0.02, 0.031]);
}

#[test]
fn a_round_root_of_a_pitch_of_1_5() {
    a_round_root_is_kept(10.0, 1.5, [0.02, 0.04]);
}

/// By the numbers alone the corner would go 0.066 mm into this one.
#[test]
fn a_round_root_of_a_pitch_of_2_5() {
    a_round_root_is_kept(10.0, 2.5, [0.02, 0.045]);
}

/// Of either start the file is the same, and the same twice.
#[test]
fn picked_by_any_of_its_starts() {
    let part = Screw { starts: 2, chamfer: true, turned: 0.4, ..M6() }.part(FINE);
    let mut scene = drawn(&part, Far::Tailstock, |_| ());
    let picked = starts(&scene, &part);
    let files: Vec<String> = picked.iter().chain(&picked).map(|at| {
        task(&mut scene).drawn = Some(*at);
        file_of(&scene).unwrap().gcode
    }).collect();
    assert!(files.len() == 4 && files.iter().all(|file| *file == files[0]));
    // What is typed besides is kept and not used.
    (task(&mut scene).from, task(&mut scene).to, task(&mut scene).starts) = (Some(3.0), Some(1.0), 5);
    (task(&mut scene).hand, task(&mut scene).fit, task(&mut scene).diameter, task(&mut scene).pitch) = (Hand::Left, ThreadFit::Exact, 20.0, 3.0);
    assert_eq!(file_of(&scene).unwrap().gcode, files[0]);
}

/// A part that lies otherwise in the bar: another side up, tilted round the bar, and turned end for end.
fn is_cut_as_it_lies(up: Up, tilt: Option<[f64; 2]>, turn: f64) {
    let screw = Screw { chamfer: true, end: End::Shoulder, turned: 0.2, ..M6() };
    let part = screw.part(FINE);
    let first = drawn(&part, Far::Free, |_| ());
    let point = starts(&first, &part)[0];
    let mut scene = drawn(&part, Far::Free, |_| ());
    let half = scene.p.base.thickness / 2.0;
    let model = scene.p.design.as_mut().unwrap().models.last_mut().unwrap();
    (model.up, model.tilt, model.turn) = (up, tilt, turn);
    *model = crate::parts::sized(&part, model);
    // The part's own axis is put on the bar's, whichever end is the low one.
    let ends = [0.0, screw.long()].map(|x| Placing::of(model, &part).unwrap().point([x, 0.0, 0.0]));
    assert!((ends[0][1] - ends[1][1]).abs() < 1e-6 && (ends[0][2] - ends[1][2]).abs() < 1e-6, "{ends:?}");
    let low = if ends[0][0] < ends[1][0] { ends[0] } else { ends[1] };
    (model.at, model.lift) = ([model.at[0] + 17.3 - low[0], model.at[1] + half - low[1]], model.lift + half - low[2]);
    let own = std::rc::Rc::new(crate::parts::placed(&part, model));
    scene.parts.insert(1, own);
    scene.p.validate().unwrap();
    // The point is of the file, and picks the thread wherever the part goes.
    task(&mut scene).drawn = Some(point);
    let file = file_of(&scene).unwrap();
    assert!(into(&scene, &file) < 0.03, "{up:?} {tilt:?} {turn}: {}", into(&scene, &file));
    // By the shoulder alone it is not whole, at whichever end of the part that is now.
    let is = if turn == 180.0 { "The thread is not whole from 3 to 4.7" } else { "The thread is not whole from 7.2" };
    assert!(said(&file).len() == 1 && said(&file)[0].starts_with(is), "{:?}", file.warnings);
}

#[test]
fn with_another_side_up() {
    is_cut_as_it_lies(Up::PlusY, None, 0.0);
}

#[test]
fn tilted_round_the_bar() {
    is_cut_as_it_lies(Up::PlusZ, Some([23.7, 0.0]), 0.0);
}

#[test]
fn turned_end_for_end() {
    is_cut_as_it_lies(Up::PlusZ, None, 180.0);
}

#[test]
fn turned_end_for_end_and_tilted() {
    is_cut_as_it_lies(Up::PlusZ, Some([-61.3, 0.0]), 180.0);
}

/// Root and flanks both nearer the axis by half of it, or further out.
fn moves_root_and_flanks_alike(thinner: f64, screw: Screw) {
    let scene = drawn(&screw.part(FINE), Far::Tailstock, |task| (task.thinner, task.ridge) = (thinner, 0.005));
    let (file, cut) = cut(&scene);
    let is = Is { flanks: 5.3505 - thinner, root: 4.7732 - thinner, pitch: 1.0, starts: 1, hand: 1.0 };
    let [deep, stays] = is.off(&cut, [1.0, 8.9], |_| 3.0);
    assert!(deep < 0.02 && stays < 0.02, "{thinner}: {deep} too deep, {stays} stays");
    assert_eq!(said(&file), [""; 0]);
}

#[test]
fn thinner_moves_root_and_flanks_alike() {
    moves_root_and_flanks_alike(0.1, M6());
}

#[test]
fn thinner_into_a_relief_groove_moves_root_and_flanks_alike() {
    moves_root_and_flanks_alike(0.2, Screw { chamfer: true, end: End::Relief, ..M6() });
}

#[test]
fn thicker_moves_root_and_flanks_alike() {
    moves_root_and_flanks_alike(-0.2, M6());
}

/// What stands beside the thread is not cut however much thinner it is: a shoulder, and what the
/// groove ends in. Nor by the shank.
fn takes_nothing_beside_the_thread(end: End, tool: &str) {
    let screw = Screw { end, ..M6() };
    let mut scene = drawn(&screw.part(FINE), Far::Tailstock, |task| (task.thinner, task.tool_id) = (0.2, Some(tool.into())));
    if tool != "v" {
        turned_wider(&mut scene);
    }
    let (_, cut) = cut(&scene);
    let out = if end == End::Shoulder { 4.5 } else { 3.0 };
    for x in [9.01, 9.05, 9.2, 9.7] {
        let least = (0..72).map(|k| cut.stands(x, f64::from(k) / 72.0, out)).fold(f64::INFINITY, f64::min);
        assert!(least > out - 0.01, "{end:?} {tool}: {least} at {x}");
    }
}

#[test]
fn thinner_takes_nothing_of_a_shoulder() {
    takes_nothing_beside_the_thread(End::Shoulder, "v");
}

#[test]
fn thinner_takes_nothing_of_what_it_ends_in() {
    takes_nothing_beside_the_thread(End::Square, "v");
}

#[test]
fn thinner_takes_nothing_of_a_shoulder_by_its_shank() {
    takes_nothing_beside_the_thread(End::Shoulder, "on a shank");
}
