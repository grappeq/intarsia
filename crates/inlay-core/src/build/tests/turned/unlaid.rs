//! A part that cannot be laid on its other face: a step on its shapes after
//! a turn is refused in words that say why, never built from the part as
//! the material first lay among shapes that lie turned.
//!
//! The plate of [`super::asked`], 10 thick, its shapes seen from the face
//! first underneath found where it stands lifted 1.5 in material 12 thick;
//! then the part lifted again, as a user moves it, and a contour round its
//! outline after a turn over about Y.

use super::asked::{listed, outline, plate, sized, upright, T};
use super::Size;
use crate::build::{build_given, Part};
use crate::features::Found;
use crate::project::{Project, Step};
use crate::turn::place::placed_as_lying;
use crate::turn::{Axis, Face, Lie, Turn};

/// The list turned over about Y with a contour round the outline seen from
/// the face first underneath, the part placed so that, turned, it lies as
/// [`upright`] places it; then lifted to `lift`.
fn lifted(lift: f64) -> Project {
    let part = plate(false, 8.0);
    let [w, h] = sized(Size::Whole);
    let lie = Lie::FIRST.turned(Turn::over(Axis::Y));
    let under = placed_as_lying(&upright(&part.0), lie, [w, h, T]).unwrap();
    let steps = |found: &[Found]| -> Vec<Step> { vec![super::super::tied_pocket_contour::tied_contour("ring", vec![outline(found)], false)] };
    let (mut p, _, _) = listed(Size::Whole, &part, &under, Face::Bottom, &[Axis::Y], &steps);
    p.design.as_mut().unwrap().models[0].lift = lift;
    p
}

/// What building the contour says.
fn built(p: &Project) -> Result<crate::build::Built, Vec<String>> {
    build_given(p, "ring", Part::Pocket, None, None, &crate::parts::Parts::none())
}

const TOO_HIGH: &str = "\"plate.step\" stands higher than the material is thick, so it cannot be laid on its other face: a step on its shapes is not cut after the turn. Lower the part into the material, or move the step above the turn.";

/// A part whose top stands within a millionth of a millimetre over the
/// material, as the project lets it, is laid over and cut; one clearly over
/// is refused with the reason, as is one standing just past that slack.
/// So is one whose lift is too small to be said, which the project takes as
/// none: it stands on the bottom, and fits. If this fails, a step after the
/// turn is built from a part that stands as the material first lay, at
/// another place of the material, or a part that fits is refused.
#[test]
fn a_part_too_high_to_lay_over_refuses_its_steps_in_words() {
    // The plate is 10 thick in material 12: lifted 2, its top is the
    // material's; a hair more is within the slack.
    for lift in [2.0, 2.0 + 5e-7] {
        let p = lifted(lift);
        assert!(p.model_checks().iter().all(|c| !c.refused), "{lift}");
        let said = crate::turn::refusals(&p, 1);
        assert!(said.is_empty(), "{lift}: {said:?}");
        built(&p).unwrap_or_else(|e| panic!("{lift}: {e:?}"));
    }
    for lift in [2.0 + 2e-6, 2.5] {
        let p = lifted(lift);
        let said = crate::turn::refusals(&p, 1);
        assert!(said.iter().any(|s| s == TOO_HIGH), "{lift}: {said:?}");
        let refused = built(&p).expect_err("refused");
        assert!(refused.iter().any(|s| s == TOO_HIGH), "{lift}: {refused:?}");
        // The project says it does not fit, as it always has.
        assert!(p.model_checks().iter().any(|c| c.refused), "{lift}");
    }
    // A lift of a millionth, too small to be said, with the part as thick
    // as the material and a little more, within the slack: it fits, and is
    // laid over onto the bottom.
    let mut p = lifted(1e-6);
    p.base.thickness = 10.0 - 4e-7;
    let placed = &p.design.as_ref().unwrap().models[0];
    assert!((placed.size[2] - 10.0).abs() < 1e-9, "{:?}", placed.size);
    assert!(p.model_checks().iter().all(|c| !c.refused));
    let laid = placed_as_lying(placed, Lie::FIRST.turned(Turn::over(Axis::Y)), crate::views::size_of(&p)).expect("laid over");
    assert_eq!(laid.lift, 0.0);
    assert!(!crate::turn::refusals(&p, 1).iter().any(|s| s == TOO_HIGH));
}
