//! What refuses picked faces does so however the mill moves: a part whose surface has gaps, and
//! a waist no mill comes into, which is said at once.

use super::lathe_roughed::{mill_of, whole};
use super::picked_faces_round::{round, scene};
use super::turning_tasks::NOTHING;
use crate::axis::BarShape;
use crate::lathe::faces::tests::shapes::{along, tapered_hexagon};

/// A triangle is missing beside a swept corner, or in the end of the part.
#[test]
fn a_part_with_gaps_is_refused_round_the_bar() {
    let why = |gone: Option<std::ops::Range<usize>>| {
        let mut part = tapered_hexagon().turned(17.3);
        gone.into_iter().for_each(|gone| drop(part.triangles.drain(gone)));
        scene(&part, &[[1, 1]], BarShape::Round, 14.0, |_| ()).why("x")
    };
    let refused = |place: &str| [format!("The surface of \"part1.step\" has gaps {place} from the part's low end: nothing would hold the mill up there. Mend the part's file, and place the part again.")];
    let whole = tapered_hexagon();
    assert_eq!(why(None), NOTHING);
    let beside = whole.faces[1][2].clone();
    assert_eq!(why(Some(beside.start..beside.start + 1)), refused("from 6 to 30 mm"));
    assert_eq!(why(Some(whole.ends[1].clone())), refused("30 mm"));
}

#[test]
fn a_waist_the_mill_does_not_fit_is_refused_round_the_bar() {
    let part = along(&[(0.0, round(5.0, 72)), (9.0, round(5.0, 72)), (9.0, round(3.0, 72)), (11.0, round(3.0, 72)), (11.0, round(5.0, 72)), (20.0, round(5.0, 72))]);
    let scene = |mills: &[&str]| {
        let mut scene = scene(&part, &[[2, 0]], BarShape::Round, 16.0, |task| task.clearing_tool_ids = mills.iter().map(|id| id.to_string()).collect());
        scene.p.tools.extend([mill_of("four", 4.0), mill_of("fits", 1.5)]);
        scene
    };
    let began = std::time::Instant::now();
    for mills in [&["four"][..], &["wide", "four"]] {
        let why = scene(mills).why("x");
        assert!(why.len() == 1 && why[0].contains(" cannot come down to all of a picked face: 2 mm of material would stay on it "), "{why:?}");
    }
    // It takes under a second: the rest is for a busy machine.
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
    // Before one that fits it finds nothing to cut.
    let file = whole(&scene(&["four", "fits"]), "x");
    assert_eq!((file.warnings, file.program.tools.len()), (Vec::new(), 1));
}
