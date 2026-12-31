//! The threads drawn on a placed part, as the page lists them beside its grooves and has them picked
//! ([`of_the_list`]). They are read from the grooves that the list has found, so that the two are
//! numbered alike.

use serde::Serialize;

use super::super::grooves::listed::ListedGroove;
use super::drawn::crests;
use crate::drawn_threads::threads_of;
use crate::grooves::Found;
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::project::Hand;
use crate::screws::{Screw, ThreadFit};
use crate::threads::{table, Line, Standard};
use crate::toolpath::P3;

/// A thread has the pitch of a table's within this share of it: M5×0.8 and #10-32 are 0.8 % apart, and a
/// lead is read true within 0.11 %.
const PITCH: f64 = 0.005;
/// And its crest is no thicker than its name says, and no thinner than the thinnest bought screw of it,
/// by more than this, mm.
const CREST: f64 = 0.05;

/// A thread drawn on a part. Lengths are mm; `from` and `to` count along the bar from the part's low
/// end, and go as far as its crests stand out in full, as the step's own do.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedThread {
    /// What [`super::BarThread::drawn`] holds of it: the point of the first of its grooves. That of any
    /// other of them picks it as well.
    pub at: P3,
    /// Its grooves in the list, counted from 0: one for each start.
    pub grooves: Vec<usize>,
    pub from: f64,
    pub to: f64,
    pub lead: f64,
    pub pitch: f64,
    pub starts: u32,
    pub hand: Hand,
    /// How thick it is at the root and at the crest.
    pub root: f64,
    pub crest: f64,
    /// The table's thread that it is. None where it is none of a table's.
    pub name: Option<&'static str>,
}

/// The threads among the grooves `found` in all of a part, `whole` about the axis, whose outline is
/// `outline` and whose low end is at `low`. `number` has for each of the found, from the second place on,
/// its place in the list `grooves` counted from 1, or 0 where it is not in it.
pub(in super::super) fn of_the_list(whole: &[Triangle], outline: &Outline, low: f64, found: &Found, number: &[u16], grooves: &[ListedGroove]) -> Vec<ListedThread> {
    let threads = threads_of(whole, found).threads.into_iter().filter_map(|thread| {
        let own: Vec<usize> = thread.grooves.iter().filter_map(|i| usize::from(number[i + 1]).checked_sub(1)).collect();
        let ([from, to], _) = crests(outline, &thread);
        let pitch = thread.pitch();
        Some(ListedThread {
            at: grooves[*own.first()?].at,
            grooves: own,
            from: from - low,
            to: to - low,
            lead: thread.lead,
            pitch,
            starts: thread.starts,
            hand: thread.hand,
            root: thread.root,
            crest: thread.crest,
            name: named(thread.crest, pitch),
        })
    });
    threads.collect()
}

/// The table's thread with such a crest and pitch, the nearest in both.
fn named(crest: f64, pitch: f64) -> Option<&'static str> {
    let off = |line: &Line| (line.pitch - pitch).abs() / line.pitch;
    let least = |line: &Line| Screw { thread: line.thread(), starts: 1, fit: ThreadFit::AsBought, thinner: 0.0 }.least();
    let all = Standard::ALL.iter().flat_map(|standard| table(*standard));
    let of_it = all.filter(|line| off(line) <= PITCH && crest <= line.diameter + CREST && crest >= least(line) - CREST);
    of_it.min_by(|a, b| off(a).total_cmp(&off(b))).map(|line| line.name)
}
