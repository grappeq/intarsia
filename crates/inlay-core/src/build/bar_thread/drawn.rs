//! A thread drawn on the part that is picked for the step: found again by the point the step
//! holds ([`picked`]), and why it is not cut as it is drawn. What it is made of is read by
//! [`crate::drawn_threads`], and it is picked as a groove is ([`super::super::grooves::ToPick`]).

use super::super::grooves::ToPick;
use super::super::lathe::hundredth;
use crate::drawn_threads::{threads_of, DrawnThread, NoThread};
use crate::lathe::Outline;
use crate::model::{Model, Triangle};
use crate::project::{PlacedModel, Project};
use crate::toolpath::P3;

/// A crest stands as far out as it is drawn within this, mm: how rough a file is.
const CREST: f64 = 0.03;
const PLAIN: &str = "Draw the peg plain there and cut the thread by its numbers.";

/// The thread that a point of the part's file picks, by any of its grooves: `whole` is all of the
/// part, about the axis. Or why it is not cut.
pub(super) fn picked(project: &Project, placed: &PlacedModel, model: &Model, whole: &[Triangle], point: P3) -> Result<DrawnThread, Vec<String>> {
    let all = ToPick::of(project, placed, model, whole)?;
    let Some(at) = all.by(point) else {
        let along = all.along(point).unwrap_or(f64::NAN);
        // One that is no groove any more, for all that it is there.
        let tangled = all.found.cannot.iter().any(|cannot| (cannot.from..=cannot.to).contains(&along));
        return Err(vec![if tangled {
            format!("The picked thread of \"{}\" is not cut as it is drawn: its groove crosses another, turns back or goes round. {PLAIN}", placed.name)
        } else {
            format!("The picked thread of \"{}\" is not where it was when it was picked: pick it again.", placed.name)
        }]);
    };
    let read = threads_of(whole, &all.found);
    read.of[at].map(|thread| read.threads[thread].clone()).map_err(|why| vec![refused(&placed.name, why)])
}

/// Why a picked groove is not cut as a thread, and what to do.
fn refused(name: &str, why: NoThread) -> String {
    let grooves = |is: &str| format!("The picked groove of \"{name}\" is no thread: {is}. Cut it with Grooves.");
    match why {
        NoThread::Steep => grooves("it goes along the bar by more than half the thickness from each groove to the next"),
        NoThread::Flanks([low, high]) => grooves(&format!("its flanks lean {}° and {}° from square to the bar, and those of a thread 30° each", tenth(low), tenth(high))),
        NoThread::Short => grooves("it goes straight on for less than a whole turn"),
        NoThread::Changes => grooves("its lead or its root is not the same all along"),
        NoThread::Unlike => grooves("another groove that is not like it lies beside it"),
        NoThread::Uneven => grooves("the grooves beside one another are not evenly apart"),
        NoThread::InPieces => format!("The picked thread of \"{name}\" is not cut as it is drawn: its groove is in pieces that do not run into one another. {PLAIN}"),
    }
}

fn tenth(degrees: f64) -> String {
    hundredth((degrees * 10.0).round() / 10.0)
}

/// From where to where along the bar the crests of a thread stand as far out as they are drawn, as
/// a peg that is typed goes from its one end to its other, and how far out that is. By a chamfer the
/// groove itself begins further out in it.
pub(super) fn crests(outline: &Outline, thread: &DrawnThread) -> ([f64; 2], f64) {
    let (middle, half) = ((thread.from + thread.to) / 2.0, thread.pitch() / 2.0);
    let skin = outline.furthest(middle - half, middle + half);
    let under = skin - CREST;
    // The first place on from `end` towards the middle that is so far out.
    let first = |points: &mut dyn Iterator<Item = [f64; 2]>, end: f64| {
        let way = (middle - end).signum();
        let mut last: Option<[f64; 2]> = None;
        for p in points {
            let from = last.replace(p).unwrap_or(p);
            if (p[0] - end) * way < 0.0 || p[1] < under {
                continue;
            }
            let on = if from[1] < under { from[0] + (p[0] - from[0]) * (under - from[1]) / (p[1] - from[1]) } else { from[0] };
            return if (on - end) * way > 0.0 { on } else { end };
        }
        end
    };
    let points = outline.points();
    ([first(&mut points.iter().copied(), thread.from), first(&mut points.iter().rev().copied(), thread.to)], skin)
}
