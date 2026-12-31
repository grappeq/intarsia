//! Threads made by the plain formula of a screw, and grooves that are none, read back.

use std::f64::consts::PI;

use super::*;
use crate::grooves::grooves_of;
use crate::grooves::tests::shapes::{bar, cut as dug, from_nearest, moved, Section, Stretch, LONG, R, ROUND};

/// How a thread's far end is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// On to the face of the part.
    Face,
    /// The same, with a chamfer down to under the root, as at the low end.
    Chamfer,
    /// Into a relief groove.
    Relief,
    /// Square in the bar.
    Square,
    /// At a shoulder that stands a pitch and a half over the thread.
    Shoulder,
    /// Rising out of the bar over two turns.
    Fades,
}

/// A thread as it is drawn, on a bar 12 pitches long, from its low end on.
#[derive(Debug, Clone, Copy)]
pub struct Screw {
    pub diameter: f64,
    pub pitch: f64,
    pub starts: u32,
    pub hand: Hand,
    pub chamfer: bool,
    pub end: End,
    /// Where one of its grooves is at x = 0, in turns from the back up to the top.
    pub turned: f64,
    /// Whether its root is round, of 0.144 of the pitch, as the standard has it at the most: it
    /// meets the flanks 0.072 of the pitch over the root.
    pub round: bool,
}

impl Screw {
    /// Right-handed, with one start, a groove at the back at x = 0, and flat ends.
    pub fn of(diameter: f64, pitch: f64) -> Screw {
        Screw { diameter, pitch, starts: 1, hand: Hand::Right, chamfer: false, end: End::Face, turned: 0.0, round: false }
    }

    fn lead(&self) -> f64 {
        self.pitch * f64::from(self.starts)
    }

    fn root(&self) -> f64 {
        self.diameter - 1.2268 * self.pitch
    }

    pub fn long(&self) -> f64 {
        12.0 * self.pitch
    }

    /// Of a right-handed screw a point goes on by a lead for each turn from Y towards Z, and
    /// away from who looks at it: (lead × t, r × cos t, r × sin t), t in turns.
    fn turn(&self, x: f64) -> f64 {
        TAU * (self.turned + if self.hand == Hand::Right { x } else { -x } / self.lead())
    }

    /// Its triangles, no more than `off` from the round surface.
    pub fn part(&self, off: f64) -> Vec<Triangle> {
        let Screw { diameter, pitch, starts, chamfer, end, .. } = *self;
        let (skin, root, lead, long) = (diameter / 2.0, self.root() / 2.0, self.lead(), self.long());
        let step = 2.0 * (1.0 - off / skin).acos();
        // The corners of the section, so that the flanks end where they are drawn to.
        let [low, high] = [if self.round { pitch / 8.0 } else { pitch / 12.0 }, pitch * 7.0 / 16.0].map(|half| half / lead * TAU);
        let round: Vec<Stretch> = (0..starts).flat_map(|k| {
            let at = TAU * f64::from(k) / f64::from(starts);
            let least = |a: f64| if self.round && a == -low { 8.0 } else { 1.0 };
            [[-high, -low], [-low, low], [low, high], [high, TAU / f64::from(starts) - high]].map(|[a, b]| (at + a, at + b, ((b - a) / step).ceil().max(least(a)) as usize))
        }).collect();
        let hollow = pitch * 3f64.sqrt() / 12.0;
        let rows = |from: f64, to: f64, by: f64| (from, to, ((to - from) / (lead * step / TAU).min(by)).ceil() as usize);
        // Under the root, and with rows close together where the flanks run out in it.
        let cone = 0.75 * pitch;
        let mut along = if chamfer { vec![rows(0.0, cone, pitch / 50.0)] } else { Vec::new() };
        let from = if chamfer { cone } else { 0.0 };
        match end {
            End::Face => along.push(rows(from, long, f64::MAX)),
            End::Chamfer => along.extend([rows(from, long - cone, f64::MAX), rows(long - cone, long, pitch / 50.0)]),
            End::Relief | End::Square | End::Shoulder => along.extend([rows(from, 9.0 * pitch, f64::MAX), rows(9.0 * pitch, long, f64::MAX)]),
            End::Fades => along.extend([rows(from, 8.0 * pitch, f64::MAX), rows(8.0 * pitch, long, pitch / 50.0)]),
        }
        let land = |x: f64| {
            let falls = |far: f64| (cone - far).max(0.0);
            let low = if chamfer { falls(x) } else { 0.0 };
            let high = if end == End::Chamfer { falls(long - x) } else { 0.0 };
            if end == End::Relief && x > 9.0 * pitch { root - 0.1 * pitch } else if end == End::Shoulder && x > 9.0 * pitch { skin + 1.5 * pitch } else { skin - low.max(high) }
        };
        let rises = |x: f64| if end == End::Fades { (x / pitch - 8.0).max(0.0) * 0.35 * pitch } else { 0.0 };
        bar(&along, &round, |x| self.turn(x), |x, a| {
            let off = from_nearest(starts as usize, a).abs() * lead / TAU;
            let flat = ((off - pitch / 12.0) * 3f64.sqrt()).max(0.0);
            let up = if self.round && off < pitch / 8.0 { hollow - (hollow * hollow - off * off).sqrt() } else { flat };
            let floor = root + rises(x) + up;
            if matches!(end, End::Square | End::Shoulder) && x > 9.0 * pitch { land(x) } else { floor.min(land(x)) }
        })
    }

    /// How far along the bar a thread as read is off this one, at a place.
    fn off(&self, read: &DrawnThread, x: f64) -> f64 {
        let hand = if read.hand == Hand::Right { 1.0 } else { -1.0 };
        let angle = hand * (x - read.at) / read.lead * TAU;
        from_nearest(self.starts as usize, angle - self.turn(x)).abs() / TAU * self.lead()
    }
}

fn read(part: &[Triangle]) -> DrawnThreads {
    let read = threads_of(part, &grooves_of(part).unwrap());
    // Every groove has its answer, and each thread's grooves are the ones that say so.
    for (i, of) in read.of.iter().enumerate() {
        let of = of.as_ref().ok();
        assert!(read.threads.iter().enumerate().all(|(k, thread)| thread.grooves.contains(&i) == (of == Some(&k))));
    }
    read
}

/// The one thread of a part, all of whose grooves are of it.
fn one(part: &[Triangle], what: &str) -> DrawnThread {
    let mut read = read(part);
    assert!(read.threads.len() == 1 && read.of.iter().all(|of| of.is_ok()), "{what}: {read:?}");
    read.threads.remove(0)
}

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

fn is_as_drawn(screw: &Screw, off: f64, what: &str) {
    let part = screw.part(off);
    let read = one(&part, what);
    assert_eq!((read.starts, read.hand, read.grooves.len()), (screw.starts, screw.hand, screw.starts as usize), "{what}");
    assert!(near(read.lead, screw.lead(), if off < 0.02 { 0.0002 } else { 0.0012 } * screw.lead()), "{what}: a lead of {}", read.lead);
    assert!(near(read.root, screw.root(), 0.02) && near(read.crest, screw.diameter, 0.02), "{what}: {} and {}", read.root, read.crest);
    assert!(near(read.wide_at_root, screw.pitch / 6.0, 0.02) && near(read.wide_at_crest, screw.pitch * 0.875, 0.02), "{what}: {} and {}", read.wide_at_root, read.wide_at_crest);
    // On past both ends of what is drawn, too.
    let most = (0..=50).map(|i| screw.off(&read, screw.long() * f64::from(i) / 50.0)).fold(0.0, f64::max);
    assert!(most < 0.02, "{what}: {most} mm off");
    assert!(read.at >= read.from && read.at < read.from + read.pitch(), "{what}: {read:?}");
    let to = match screw.end {
        End::Face => [12.0, 12.0],
        End::Chamfer => [11.6, 12.0],
        End::Relief | End::Shoulder => [9.0, 9.0],
        End::Square => [8.9, 9.05],
        End::Fades => [9.0, 9.8],
    };
    let from = if screw.chamfer { 0.4 } else { 0.0 };
    assert!(read.from > -0.01 && read.from < from * screw.pitch + 0.01, "{what}: from {}", read.from);
    assert!(read.to > to[0] * screw.pitch - 0.01 && read.to < to[1] * screw.pitch + 0.01, "{what}: to {}", read.to);
}

fn all_ends(diameter: f64, pitch: f64, off: f64) {
    for (hand, starts, turned) in [(Hand::Right, 1, 0.0), (Hand::Left, 1, 0.31), (Hand::Right, 2, 0.77), (Hand::Left, 4, 0.13)] {
        for (chamfer, end) in [(false, End::Face), (true, End::Chamfer), (true, End::Relief), (true, End::Square), (false, End::Fades)] {
            // Four starts of M3 rise by more than half its thickness for each turn, but not for each groove.
            let screw = Screw { starts, hand, chamfer, end, turned, ..Screw::of(diameter, pitch) };
            is_as_drawn(&screw, off, &format!("{screw:?}, {off}"));
        }
    }
}

#[test]
fn an_m3_is_read_as_drawn_of_fine_triangles() {
    all_ends(3.0, 0.5, 0.01);
}

#[test]
fn an_m3_is_read_as_drawn_of_rough_triangles() {
    all_ends(3.0, 0.5, 0.05);
}

#[test]
fn an_m6_is_read_as_drawn_of_fine_triangles() {
    all_ends(6.0, 1.0, 0.01);
}

#[test]
fn an_m6_is_read_as_drawn_of_rough_triangles() {
    all_ends(6.0, 1.0, 0.05);
}

#[test]
fn an_m10_is_read_as_drawn_of_rough_triangles() {
    all_ends(10.0, 1.5, 0.05);
}

#[test]
fn an_m20_is_read_as_drawn_of_rough_triangles() {
    all_ends(20.0, 1.0, 0.05);
}

/// However it lies round the bar, and far along it.
#[test]
fn a_turned_part_has_the_same_thread_turned() {
    let screw = Screw { starts: 2, chamfer: true, end: End::Square, ..Screw::of(6.0, 1.0) };
    let part = screw.part(0.03);
    let first = one(&part, "as drawn");
    for turned in [0.3, 1.0, 2.2, 3.7, 5.1] {
        let far: Vec<Triangle> = moved(&part, turned, 0.0).into_iter().map(|t| t.map(|[x, y, z]| [x + 200.0, y, z])).collect();
        let read = one(&far, "turned");
        let numbers = |t: &DrawnThread, by: f64| [t.lead, t.root, t.crest, t.wide_at_root, t.wide_at_crest, t.from - by, t.to - by];
        assert!(numbers(&read, 200.0).iter().zip(numbers(&first, 0.0)).all(|(a, b)| near(*a, b, 0.001)), "{turned}: {read:?}");
        let back = DrawnThread { at: read.at - 200.0 + turned / TAU * read.lead, ..read };
        assert!((0..=12).all(|x| screw.off(&back, f64::from(x)) < 0.005), "{turned}: {back:?}");
    }
}

/// The triangles laid along the bar, with no corner where a flank ends.
#[test]
fn triangles_that_do_not_follow_the_thread_read_the_same() {
    let screw = Screw::of(6.0, 1.0);
    let part = bar(&[(0.0, 8.0, 400)], &[(-PI, PI, 240)], |_| 0.0, |x, a| {
        let off = from_nearest(1, a - screw.turn(x)).abs() / TAU;
        (screw.root() / 2.0 + ((off - 1.0 / 12.0) * 3f64.sqrt()).max(0.0)).min(3.0)
    });
    let read = one(&part, "along the bar");
    assert!(near(read.lead, 1.0, 0.0002) && near(read.root, screw.root(), 0.02) && near(read.crest, 6.0, 0.02), "{read:?}");
    assert!(near(read.wide_at_root, 1.0 / 6.0, 0.02) && near(read.wide_at_crest, 0.875, 0.02), "{read:?}");
    assert!((0..=8).all(|x| screw.off(&read, f64::from(x)) < 0.02), "{read:?}");
}

/// A bar of 10 with `n` grooves that go on by `lead` for each turn, `radius(x, off)` out from the
/// axis so far along the bar from the nearest groove's middle.
fn wound(long: f64, n: usize, lead: f64, turn: &dyn Fn(f64) -> f64, radius: &dyn Fn(f64, f64) -> f64) -> Vec<Triangle> {
    bar(&[(0.0, long, (long * 15.0) as usize)], &[(-PI, PI, 480)], turn, |x, a| radius(x, -from_nearest(n, a) * lead / TAU))
}

/// A V with flanks that lean so many degrees, 0.2 wide at its root, `deep` under 5 mm.
fn v([low, high]: [f64; 2], deep: f64, off: f64) -> f64 {
    let lean = if off < 0.0 { low } else { high };
    (R - deep + ((off.abs() - 0.1) / lean.to_radians().tan()).max(0.0)).min(R)
}

/// Why the grooves of a part are no threads, each reason once.
fn why(part: &[Triangle], grooves: usize) -> Vec<NoThread> {
    let read = read(part);
    assert!(read.threads.is_empty() && read.of.len() == grooves, "{read:?}");
    let mut out: Vec<NoThread> = Vec::new();
    for why in read.of.into_iter().filter_map(Result::err) {
        if !out.contains(&why) {
            out.push(why);
        }
    }
    out
}

#[test]
fn a_helix_that_is_slow_or_straight_is_too_steep_for_a_thread() {
    let straight = bar(LONG, ROUND, |_| 0.0, |_, a| v([30.0; 2], 0.8, from_nearest(3, a) * R));
    assert_eq!(why(&straight, 3), [NoThread::Steep]);
    let slow = |n: usize, lead: f64| wound(24.0, n, lead, &|x| x * TAU / lead, &|_, off| v([30.0; 2], 0.8, off));
    assert_eq!(why(&slow(1, 12.0), 1), [NoThread::Steep]);
    // By how far it is from one groove to the next: half the thickness is 5 mm.
    assert_eq!(why(&slow(2, 12.0), 2), [NoThread::Steep]);
    assert_eq!(one(&slow(3, 12.0), "three starts").starts, 3);
    assert_eq!(one(&slow(1, 4.9), "one start").starts, 1);
}

#[test]
fn flanks_at_another_angle_are_said() {
    let with = |section: &dyn Fn(f64) -> f64| {
        let found = why(&wound(15.0, 1, 3.0, &|x| x * TAU / 3.0, &|_, off| section(off)), 1);
        let [NoThread::Flanks(leans)] = found[..] else { panic!("{found:?}") };
        leans
    };
    for leans in [[45.0, 45.0], [14.5, 14.5], [27.5, 27.5], [15.0, 45.0], [32.5, 27.5]] {
        let said = with(&|off| v(leans, 0.6, off));
        assert!((0..2).all(|k| near(said[k], leans[k], 0.6)), "{said:?} of {leans:?}");
    }
    // The flanks of a ball's groove lean ever more towards its bottom.
    let said = with(&|off| dug(Section::Ball(0.7), 0.6, R, off));
    assert!(said.iter().all(|lean| near(*lean, 43.3, 0.6)), "{said:?}");
}

#[test]
fn flanks_within_a_degree_are_a_threads() {
    let read = one(&wound(15.0, 1, 3.0, &|x| x * TAU / 3.0, &|_, off| v([30.4, 30.4], 0.8, off)), "60.8 degrees");
    assert!(near(read.wide_at_root, 0.2, 0.02), "{read:?}");
}

#[test]
fn a_ring_and_a_plain_bar_have_no_thread() {
    let ring = bar(&[(0.0, 20.0, 400)], ROUND, |_| 0.0, |x, _| v([30.0; 2], 0.8, x - 10.0));
    let plain = bar(LONG, ROUND, |_| 0.0, |_, _| R);
    assert!([ring, plain].iter().all(|part| read(part) == DrawnThreads::default()));
}

#[test]
fn less_than_a_turn_is_too_short() {
    let short = |long: f64| wound(long, 1, 4.0, &|x| x * TAU / 4.0, &|_, off| v([30.0; 2], 0.8, off));
    assert_eq!(why(&short(3.6), 1), [NoThread::Short]);
    assert_eq!(one(&short(6.0), "a turn and a half").starts, 1);
}

/// Dams across the groove, a little of a turn wide, and what is left on both sides of one is a
/// turn long or longer.
fn is_none_in_pieces(dams: &[f64]) {
    let part = bar(&[(0.0, 14.0, 560)], &[(-PI, PI, 480)], |x| x * TAU / 2.0, |x, a| {
        if dams.iter().any(|dam| (x - dam).abs() < 0.08) { R } else { v([30.0; 2], 0.8, from_nearest(1, a) * 2.0 / TAU) }
    });
    assert_eq!(why(&part, dams.len() + 1), [NoThread::InPieces], "{dams:?}");
}

#[test]
fn a_thread_in_two_pieces_is_none() {
    is_none_in_pieces(&[8.0]);
}

#[test]
fn a_thread_in_four_pieces_is_none() {
    is_none_in_pieces(&[3.1, 6.7, 9.0]);
}

#[test]
fn a_thread_in_pieces_close_together_is_none() {
    is_none_in_pieces(&[4.0, 4.9, 5.8]);
}

/// One of two starts, and the other whole.
#[test]
fn a_thread_with_one_start_in_pieces_is_none() {
    let part = bar(&[(0.0, 14.0, 560)], &[(-PI, PI, 480)], |x| x * TAU / 4.0, |x, a| {
        if a.abs() < PI / 2.0 && (x - 6.0).abs() < 0.08 { R } else { v([30.0; 2], 0.8, from_nearest(2, a) * 4.0 / TAU) }
    });
    assert_eq!(why(&part, 3), [NoThread::InPieces]);
}

/// Each by its own line, though both are of one lead.
#[test]
fn two_threads_with_a_plain_stretch_between_are_two() {
    let part = bar(&[(0.0, 8.0, 160), (8.0, 14.0, 20), (14.0, 22.0, 160)], &[(-PI, PI, 480)], |x| x * TAU / 1.5, |x, a| {
        if (8.0..14.0).contains(&x) { R } else { v([30.0; 2], 0.6, from_nearest(1, if x < 8.0 { a } else { a - 1.0 }) * 1.5 / TAU) }
    });
    let read = read(&part);
    assert!(read.threads.len() == 2 && read.of.iter().all(|of| of.is_ok()), "{read:?}");
}

#[test]
fn starts_that_differ_or_are_not_evenly_apart_are_no_thread() {
    let two = |apart: f64, deep: f64| bar(&[(0.0, 15.0, 225)], &[(-PI, PI, 480)], |x| x * TAU / 4.0, |_, a| {
        let [first, second] = [a, a - apart].map(|a| from_nearest(1, a) * 4.0 / TAU);
        v([30.0; 2], 0.8, first).min(v([30.0; 2], deep, second))
    });
    assert_eq!(why(&two(PI, 0.7), 2), [NoThread::Unlike]);
    // 0.05 mm along the bar off its place.
    assert_eq!(why(&two(PI + 0.05 * TAU / 4.0, 0.8), 2), [NoThread::Uneven]);
    assert_eq!(one(&two(PI, 0.8), "two starts").starts, 2);
    // One beside a groove of another shape.
    let beside = bar(&[(0.0, 15.0, 225)], &[(-PI, PI, 480)], |x| x * TAU / 4.0, |_, a| {
        v([30.0; 2], 0.8, a * 4.0 / TAU).min(v([45.0; 2], 0.8, from_nearest(1, a - PI) * 4.0 / TAU))
    });
    let found = why(&beside, 2);
    assert!(found.contains(&NoThread::Unlike) && found.iter().any(|why| matches!(why, NoThread::Flanks(_))), "{found:?}");
}

/// Read as one straight line, the rest of either would be a cut beside the drawing.
#[test]
fn a_thread_on_a_cone_and_one_whose_lead_changes_are_none() {
    let cone = |taper: f64| wound(15.0, 1, 2.0, &|x| x * TAU / 2.0, &|x, off| v([30.0; 2], 0.8, off) - x * taper);
    // A pipe thread's, 1 in 16 across.
    assert_eq!(why(&cone(1.0 / 32.0), 1), [NoThread::Changes]);
    assert_eq!(why(&cone(-1.0 / 200.0), 1), [NoThread::Changes]);
    let bends = |x: f64| if x < 9.0 { x * TAU / 2.0 } else { 4.5 * TAU + (x - 9.0) * TAU / 2.2 };
    assert_eq!(why(&wound(15.0, 1, 2.0, &bends, &|_, off| v([30.0; 2], 0.8, off)), 1), [NoThread::Changes]);
}

/// A hole across through the groove leaves the thread as it is, and is not its root.
#[test]
fn a_hole_across_is_not_the_root() {
    let part = wound(15.0, 1, 2.0, &|x| x * TAU / 2.0, &|x, off| if (x - 7.0).abs() < 0.3 && off.abs() < 0.12 { 2.0 } else { v([30.0; 2], 0.8, off) });
    let read = one(&part, "a hole");
    assert!(near(read.root, 8.4, 0.02) && near(read.wide_at_root, 0.2, 0.02), "{read:?}");
}
