//! A file on the axis that goes further from its zero than the machine
//! travels, and one that cuts nothing.

use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN};
use super::words::whole;
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;

/// X0 is a place on the machine: a cut further from it than the machine
/// travels is refused, though the file spans no more than it did. On the bed
/// the same moves pass, wherever the board lies.
#[test]
fn a_cut_further_from_the_axis_s_zero_than_the_machine_travels_is_refused() {
    let steps = vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 9.0)];
    let mut p = turned_bar(steps);
    let at = |p: &mut Project, jaws: f64| p.machine.axis.as_mut().unwrap().jaws_face = Some(jaws);
    let refused = |p: &Project| {
        let t = timeline(p).unwrap();
        assert!(t.files[0].built.is_none() || !t.files[0].complete);
        build(p, "back", Part::Pocket).unwrap_err()
    };
    p.machine.travel = [300.0, 200.0];
    whole(&p);
    // The back's pocket ends at 39 along the bar, less the tool's radius.
    let end = 39.0 - 2.0 - p.tools[0].diameter / 2.0;
    at(&mut p, 299.0 - end);
    build(&p, "back", Part::Pocket).unwrap();
    at(&mut p, 302.0 - end);
    let said = refused(&p);
    assert!(said.len() == 1 && said[0].contains("mm in X from the Controller's point by the headstock, further than") && said[0].contains("(300 mm)"), "{said:?}");
    build(&by_hand(&p), "back", Part::Pocket).unwrap();
    // And across, from the axis: a shape 14 to 20 mm off it, spanning 6.
    at(&mut p, 44.0);
    p.design.as_mut().unwrap().regions[0].outer = vec![[8.0, 2.0], [21.0, 2.5], [24.0, 7.0], [12.0, 8.0]];
    p.machine.travel = [300.0, 15.0];
    let said = build(&p, "top", Part::Pocket).unwrap_err();
    assert!(said.len() == 1 && said[0].contains("mm in Y from the 4th axis, further than"), "{said:?}");
    build(&by_hand(&p), "top", Part::Pocket).unwrap();
}

/// A file that puts a tool in and cuts nothing is one the Controller sends no
/// Z probe for.
#[test]
fn a_file_that_cuts_nothing_is_past_the_machine() {
    let p = turned_bar(all_round());
    let built = build(&p, "top", Part::Pocket).unwrap();
    let mut read = built.interpreted.clone();
    let zero = InFile::of(&p).unwrap().unwrap().zero([60.04, 44.03, 16.02]);
    assert_eq!(past_the_machine(&read, zero, &p.machine, "pocket"), None);
    read.segments = read.segments.iter().filter(|s| s.rapid).cloned().collect();
    assert!(past_the_machine(&read, zero, &p.machine, "pocket").unwrap().contains("cuts nothing"));
}
