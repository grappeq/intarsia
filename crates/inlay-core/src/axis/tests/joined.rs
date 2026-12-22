//! The steps of several sides joined into one file: each part's moves in
//! the frame of its own side, in the text of the file and as it is read
//! back, and the tool up before the bar is turned.

use super::run::{all_round, cuts, turned_bar};
use super::*;
use crate::build::{build, join, join_at, Built, Joined, Part};
use crate::gcode::{interpret, Segment};
use crate::project::{OriginX, OriginY, OriginZ, WorkOrigin};
use crate::turn::lies;
use crate::turn::tests::edges::SIZE;

const ORIGINS: [WorkOrigin; 3] = [
    WorkOrigin { x: OriginX::Left, y: OriginY::Bottom, z: OriginZ::Top },
    WorkOrigin { x: OriginX::Middle, y: OriginY::Middle, z: OriginZ::Top },
    WorkOrigin { x: OriginX::Right, y: OriginY::Top, z: OriginZ::Bed },
];

/// The steps that cut, joined, with each step's own build and its place.
fn joined(p: &Project) -> (Joined, Vec<(usize, Built)>) {
    let own: Vec<(usize, Built)> =
        p.steps.iter().enumerate().filter(|(_, s)| s.task.cuts()).map(|(at, s)| (at, build(p, &s.id, Part::Pocket).unwrap())).collect();
    let parts: Vec<(&str, &Built)> = own.iter().map(|(at, b)| (p.steps[*at].name.as_str(), b)).collect();
    let places: Vec<usize> = own.iter().map(|(at, _)| *at).collect();
    let joined = join_at(p, &parts, &places, places[0], "stock").unwrap();
    (joined, own)
}

/// The segments of part `k`, of those read from the file.
fn part<'a>(joined: &Joined, segments: &'a [Segment], k: usize) -> Vec<&'a Segment> {
    let to = joined.starts.get(k + 1).copied().unwrap_or(u32::MAX);
    segments.iter().filter(|s| s.line >= joined.starts[k] && s.line < to).collect()
}

/// Read back, each part cuts the very moves its own file cuts, in the frame
/// of its side; in the text they are those moves less where the work origin
/// lies on the material as it lies there, worked out by hand from its size.
#[test]
fn each_part_is_in_the_frame_of_its_own_side() {
    for origin in ORIGINS {
        let mut p = turned_bar(all_round());
        p.base.origin = origin;
        let (joined, own) = joined(&p);
        let raw = interpret(&joined.built.gcode).unwrap();
        let [w, d, t] = SIZE;
        for (k, (at, built)) in own.iter().enumerate() {
            let (deep, thick) = if k % 2 == 0 { (d, t) } else { (t, d) };
            assert_eq!(lies(&p)[*at].size(SIZE), [w, deep, thick]);
            assert_eq!((built.stock.height, built.stock.thickness), (deep, thick));
            assert!((joined.deep[k] - thick - built.stock.through).abs() < 1e-9, "{k}");
            let read: Vec<Segment> = part(&joined, &joined.built.interpreted.segments, k).into_iter().cloned().collect();
            assert!(cuts(&read).len() > 10);
            assert_eq!(cuts(&read), cuts(&built.interpreted.segments), "{origin:?} {k}");
            let zero = [
                match origin.x { OriginX::Left => 0.0, OriginX::Middle => w / 2.0, OriginX::Right => w },
                match origin.y { OriginY::Bottom => 0.0, OriginY::Middle => deep / 2.0, OriginY::Top => deep },
                if origin.z == OriginZ::Bed { -thick } else { 0.0 },
            ];
            for (text, own) in part(&joined, &raw.segments, k).iter().filter(|s| !s.rapid).zip(built.interpreted.segments.iter().filter(|s| !s.rapid)) {
                for i in 0..3 {
                    assert!((text.to[i] + zero[i] - own.to[i]).abs() < 6e-4, "{origin:?} {k}: {text:?} {own:?} {zero:?}");
                }
            }
        }
    }
}

/// Between two sides the tool stays in and turning, goes up to the highest
/// any part travels at in the frame of the side it leaves, and comes to the
/// next side at that height: at no rapid across is it lower.
#[test]
fn the_tool_is_up_before_the_bar_is_turned() {
    for origin in ORIGINS {
        let mut p = turned_bar(all_round());
        p.base.origin = origin;
        let (joined, own) = joined(&p);
        assert_eq!(joined.built.interpreted.tool_changes.len(), 1);
        assert_eq!(joined.built.gcode.matches("M5").count(), 1);
        let raw = interpret(&joined.built.gcode).unwrap();
        let high = own.iter().map(|(_, b)| {
            let zero = if origin.z == OriginZ::Bed { b.stock.thickness } else { 0.0 };
            b.program.safe_z + zero
        }).fold(0.0, f64::max);
        for k in 1..own.len() {
            let (left, come) = (part(&joined, &raw.segments, k - 1), part(&joined, &raw.segments, k));
            let (last, first) = (left.last().unwrap(), come[0]);
            assert!(last.rapid && first.rapid);
            assert!(last.to[2] >= high - 1e-6, "{origin:?} {k}: {last:?} {high}");
            assert_eq!((first.from, first.from[2], first.to[2]), (last.to, last.to[2], last.to[2]), "{origin:?} {k}");
        }
    }
}

/// Of steps cut from one side it is the file it always was.
#[test]
fn of_one_side_it_is_the_file_joined_as_before() {
    let p = board(vec![pocket("a", 0, 1.0), pocket("b", 1, 2.0)]);
    let own = ["a", "b"].map(|id| build(&p, id, Part::Pocket).unwrap());
    let parts = [("a", &own[0]), ("b", &own[1])];
    let (one, at) = (join(&p, &parts, 0, "stock").unwrap(), join_at(&p, &parts, &[0, 1], 0, "stock").unwrap());
    assert_eq!(one, at);
    let deep = at.built.stock.thickness + at.built.stock.through;
    assert_eq!(at.deep, [deep, deep]);
}
