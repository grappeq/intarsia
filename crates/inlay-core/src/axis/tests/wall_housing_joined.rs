//! The housing kept off what holds the bar in a file of several sides: one
//! bit is seated once for all of them, by the side that asks the most. On
//! `run`'s bar pocketed all round, the housing 64 across and 2 over the
//! bottom of a collet no wider than the bit.

use super::holder::one;
use super::places::name;
use super::run::{all_round, turned_bar};
use super::second_chuck::in_second;
use super::*;
use crate::build::{build, join_at, Part};
use crate::timeline::{export, timeline, Cache};

const IDS: [&str; 4] = ["top", "back", "under", "front"];

/// 3 of the bar in the chuck, and 5 in a second one where `second`.
fn all(long: f64, second: bool) -> Project {
    let mut p = turned_bar(all_round());
    p.base.held.bar_mut().unwrap().in_chuck = Some(3.0);
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(long));
    over_the_bit(&mut p, 3.0, 2.0, 64.0);
    p.machine.min_grip = Some(10.0);
    if second { in_second(p, 5.0) } else { p }
}

/// The tips are 4.01, 13.015, 2.01 and 9.015 over the axis. Over the first
/// chuck, 25 from it, the housing asks 25 less that; the pocket cut from under
/// is out of its reach there, and by the second chuck asks 22.99, the most.
#[test]
fn a_joined_file_asks_what_the_side_asks_that_has_the_housing_lowest() {
    for (second, alone, most) in [(false, [20.99, 11.99, 0.0, 15.99], 20.99), (true, [20.99, 11.99, 22.99, 15.99], 22.99)] {
        let p = all(60.0, second);
        let own = IDS.map(|id| one(&build(&p, id, Part::Pocket).unwrap().stick_out).0.unwrap_or(0.0));
        assert_eq!(own, alone, "{second}");
        let t = timeline(&p).unwrap();
        assert!(t.files.len() == 1 && t.files[0].complete && t.files[0].errors.is_empty() && t.files[0].problems.is_empty(), "{:?}", t.files[0].errors);
        let file = t.files[0].built.as_ref().unwrap();
        assert_eq!(one(&file.stick_out), (Some(most), Some(50.0), true));
        assert_eq!(file.gcode, timeline(&p).unwrap().files[0].built.as_ref().unwrap().gcode);
    }
}

/// A bit too short for the one side: that step is refused in the housing's
/// line, there is no file of the list, and one of the other steps is given.
/// Files already made with a longer bit are not joined for the short one.
#[test]
fn a_joined_file_is_refused_for_the_side_whose_housing_is_too_low() {
    for (second, step, what, long, least) in [(false, "top", "the chuck's jaws", 30.0, "21"), (true, "under", "the second chuck's jaws", 32.0, "23")] {
        let p = all(long, second);
        let want = format!("The housing over {} would pass nearer than the 2 mm kept off {what}: the bit must stick out at least {least} mm, but it is {long} mm long and the collet grips at least 10 mm.", name(&p));
        let t = timeline(&p).unwrap();
        for went in &t.steps {
            let said = if went.step_id == step { vec![want.clone()] } else { Vec::new() };
            assert_eq!(went.errors, said, "{}", went.step_id);
        }
        assert!(!t.files[0].complete);
        assert!(export(&p, &IDS.map(String::from), &mut Cache::default()).is_err());
        let others: Vec<String> = IDS.iter().filter(|id| **id != step).map(|id| id.to_string()).collect();
        export(&p, &others, &mut Cache::default()).unwrap();

        let longer = all(60.0, second);
        let mut built = IDS.map(|id| build(&longer, id, Part::Pocket).unwrap());
        let join = |p: &Project, built: &[crate::build::Built]| {
            let parts: Vec<_> = IDS.into_iter().zip(built).collect();
            join_at(p, &parts, &[0, 2, 4, 6], 0, "stock").map(|joined| joined.built.gcode)
        };
        assert_eq!(join(&longer, &built).unwrap(), join(&longer, &built).unwrap());
        built.iter_mut().for_each(|built| built.program.tools[0].tool.length = Some(long));
        assert_eq!(join(&p, &built).unwrap_err(), [want]);
    }
}
