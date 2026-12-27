//! How much of a bar the jaws take in, where it counts and where it does not; and how
//! near the jaws at either end a tool's middle comes, whatever holds the bar.

use super::collet::at;
use super::reach_scene::{bar_of, cut, free, step_says, Far, Lies};
use super::*;
use crate::axis::{JawStep, Jaws, JawsGrip};
use crate::timeline::timeline;

/// How long the bar of [`long`] is between what holds it.
fn long(mm: f64, on: HeldOn, far: Option<(SetUpOn, FarEnd)>) -> Project {
    let mut p = bar(vec![pocket("cut", 0, 1.0)]);
    p.design.as_mut().unwrap().width = mm;
    let held = p.base.held.bar_mut().unwrap();
    (held.held_on, held.far_end) = (on, far.map(|(on, _)| on));
    p.machine.axis = Some(MachineAxis { far_end: far.map(|(_, has)| has), ..MachineAxis::default() });
    p
}

const TAILSTOCK: Option<(SetUpOn, FarEnd)> = Some((SetUpOn::Tailstock, FarEnd::Tailstock));
const CHUCK: Option<(SetUpOn, FarEnd)> = Some((SetUpOn::Chuck, FarEnd::Chuck));

#[test]
fn the_default_jaws_take_in_what_each_way_of_holding_lets_in() {
    for (on, mm) in [(HeldOn::Tip, Some(13.4)), (HeldOn::Inner, Some(10.1)), (HeldOn::Outer, Some(4.9)), (HeldOn::Outermost, None)] {
        assert_eq!(JawsGrip::of(&long(100.0, on, None)), JawsGrip { chuck: mm, second_chuck: None });
        assert_eq!(JawsGrip::of(&long(100.0, on, TAILSTOCK)), JawsGrip { chuck: mm, second_chuck: None });
        assert_eq!(JawsGrip::of(&long(100.0, on, CHUCK)), JawsGrip { chuck: mm, second_chuck: mm });
    }
    // Set up in a second chuck the machine does not have it is in none.
    assert_eq!(JawsGrip::of(&long(100.0, HeldOn::Tip, Some((SetUpOn::Chuck, FarEnd::Tailstock)))).second_chuck, None);
    // Jaws typed, none, and a board.
    let mut p = long(100.0, HeldOn::Inner, CHUCK);
    let steps = [(6.0, 21.25), (7.0, 12.05), (9.0, 5.0)].map(|(wide, out)| JawStep { wide, out });
    p.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::Steps(Jaws::new(&steps, 10.0).unwrap()));
    assert_eq!(JawsGrip::of(&p), JawsGrip { chuck: Some(16.25), second_chuck: Some(16.25) });
    p.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::None);
    assert_eq!(JawsGrip::of(&p), JawsGrip::default());
    p.base.held = Held::Bed;
    assert_eq!(JawsGrip::of(&p), JawsGrip::default());
}

/// The machine takes a bar of 200: what is in the jaws counts too, where it is known.
#[test]
fn a_bar_is_too_long_with_what_the_jaws_take_in() {
    for (on, mm) in [(HeldOn::Tip, 13.4), (HeldOn::Inner, 10.1), (HeldOn::Outer, 4.9)] {
        for (far, chucks, free) in [(None, 1.0, "out of the jaws"), (TAILSTOCK, 1.0, "from the jaws to the tailstock"), (CHUCK, 2.0, "between the jaws")] {
            let most = 200.0 - chucks * mm;
            long(most, on, far).validate().unwrap();
            for over in [most + 0.1, 200.0] {
                let why = long(over, on, far).validate().unwrap_err();
                let whole = over + chucks * mm;
                assert_eq!(why, format!("the bar is {} mm {free} and {} mm with what the jaws take in, and the 4th axis takes one of 200 mm at most", said(over), said(whole)));
            }
            let mut none = long(200.0, on, far);
            none.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::None);
            none.validate().unwrap();
            none.design.as_mut().unwrap().width = 200.1;
            assert_eq!(none.validate().unwrap_err(), format!("the bar is 200.1 mm {free}, and the 4th axis takes one of 200 mm at most"));
        }
    }
}

/// While the length is not said nothing is cut, and it is the one thing asked for.
#[test]
fn with_the_length_not_said_no_step_is_cut() {
    for far in [None, TAILSTOCK, CHUCK, Some((SetUpOn::Tailstock, FarEnd::Chuck))] {
        let mut p = long(100.0, HeldOn::Tip, far);
        p.base.held.bar_mut().unwrap().length_not_said = true;
        // The page may still be as long as the whole bar was.
        p.design.as_mut().unwrap().width = 200.0;
        p.validate().unwrap();
        let t = timeline(&p).unwrap();
        assert_eq!(t.steps[0].errors, [LENGTH_NOT_SAID], "{far:?}");
        assert!(t.files.iter().all(|file| file.built.is_none()));
    }
    assert!(LENGTH_NOT_SAID.contains("between the jaws"));
}

/// 8 of the collet and the 2 kept off: at 10 from the tips, and at 9.9 not, by the
/// chuck and by a second one, on every way the bar lies and every way it is held.
#[test]
fn a_tools_middle_comes_to_ten_from_either_chucks_tips() {
    let by_the_second = |lies: Lies, on: HeldOn, from: f64| {
        let mut p = bar_of(lies, Far::Chuck, Some(on), 60.0);
        let machine = &mut p.machine;
        (machine.holder_diameter, machine.holder_height, machine.spindle_diameter, machine.spindle_left, machine.spindle_right) = (None, None, None, None, None);
        let end = free(&p) - from;
        cut(&p, lies, [end - 20.0, end], 2.0)
    };
    for lies in [Lies::Flat, Lies::OnEdge, Lies::Round] {
        assert_eq!(step_says(&at(lies, 10.01, 2.0, 60.0)), [""; 0], "{lies:?}");
        let why = step_says(&at(lies, 9.9, 2.0, 60.0));
        assert!(why.len() == 1 && why[0].contains("within 2 mm of the chuck's jaws: no move goes"), "{lies:?} {why:?}");
        for on in [HeldOn::Tip, HeldOn::Inner, HeldOn::Outer] {
            assert_eq!(step_says(&by_the_second(lies, on, 10.01)), [""; 0], "{lies:?} {on:?}");
            let why = step_says(&by_the_second(lies, on, 9.9));
            assert!(why.len() == 1 && why[0].contains("within 2 mm of the second chuck's jaws: no move goes"), "{lies:?} {on:?} {why:?}");
        }
    }
}
