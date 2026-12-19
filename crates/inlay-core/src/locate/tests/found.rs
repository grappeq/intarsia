//! How each side's origin is found again, and what an error in the stock's
//! size does to it.

use super::*;
use crate::project::{OriginX, OriginY};

fn of(p: &Project, id: &str) -> FoundAgain {
    found_again(p).into_iter().find(|f| f.step_id == id).unwrap()
}

fn shares(f: &FoundAgain) -> (Share, Share) {
    let error = f.size_error.unwrap_or_else(|| panic!("{f:?}"));
    (error.x, error.y)
}

#[test]
fn side_1_is_as_the_material_first_lay() {
    let p = plate(vec![pocket("a", 0, 1.0)]);
    let f = of(&p, "a");
    assert_eq!((f.by, shares(&f)), (FoundBy::Corner, (Share::None, Share::None)));
    assert_eq!(f.words, "As the material first lay: nothing to find again");
    assert_eq!(found_again(&p).len(), 1);
}

#[test]
fn on_the_corner_an_error_in_the_size_moves_the_axis_turned_end_for_end() {
    let list = |about| plate(vec![pocket("a", 0, 1.0), turn("t", about), pocket("b", 0, 1.0)]);
    // Origin at the left front corner: about Y, X turned end for end.
    let f = of(&list(Axis::Y), "b");
    assert_eq!((f.by, shares(&f)), (FoundBy::Corner, (Share::All, Share::None)));
    assert_eq!(f.words, "Found on the stock's corner: an error in its width moves this side by all of it, one in its depth by none of it");
    let f = of(&list(Axis::X), "b");
    assert_eq!(shares(&f), (Share::None, Share::All));
    // The turn's own is the side it begins.
    assert_eq!(shares(&of(&list(Axis::X), "t")), (Share::None, Share::All));
    // Origin in the middle of an axis: half.
    let mut middle = list(Axis::Y);
    middle.base.origin.x = OriginX::Middle;
    assert_eq!(shares(&of(&middle, "b")), (Share::Half, Share::None));
    let mut middle = list(Axis::X);
    middle.base.origin.y = OriginY::Middle;
    assert_eq!(shares(&of(&middle, "b")), (Share::None, Share::Half));
    // Turned about both, both axes.
    let mut both = list(Axis::Y);
    both.steps.push(turn("u", Axis::X));
    both.steps.push(pocket("c", 0, 1.0));
    assert_eq!(shares(&of(&both, "c")), (Share::All, Share::All));
    // Twice about Y, the face first up is up again as it lay.
    let mut twice = list(Axis::Y);
    twice.steps.push(turn("u", Axis::Y));
    twice.steps.push(pocket("c", 0, 1.0));
    let f = of(&twice, "c");
    assert_eq!(shares(&f), (Share::None, Share::None));
    assert_eq!(f.words, "Found on the stock's corner: an error in its size does not move this side");
}

#[test]
fn on_a_locator_hole_the_size_does_not_matter_and_the_hole_is_given() {
    let p = plate(vec![
        locate("l", vec![2, 3], With::Probe, "t-d6"),
        turned("t", Axis::Y, 2, Some(3)),
        pocket("b", 0, 1.0),
    ]);
    let f = of(&p, "b");
    assert_eq!((f.by, shares(&f)), (FoundBy::Locator, (Share::None, Share::None)));
    assert_eq!(f.words, "Found on the locator hole, 6 mm wide: an error in the stock's size does not move this side");
    let place = f.locator.unwrap();
    assert_eq!((place.hole, place.diameter, place.second), (2, 6.0, Some(3)));
    assert!((place.at[0] - 50.0).abs() < 1e-9 && (place.at[1] - 32.0).abs() < 1e-9, "{place:?}");
    let off = place.second_at.unwrap();
    assert!((off[0] + 18.0).abs() < 1e-9 && (off[1] - 1.0).abs() < 1e-9, "{off:?}");
    // Written for the page, its names as the page reads them.
    let json = serde_json::to_value(&f).unwrap();
    assert_eq!(json["by"], "locator");
    assert_eq!(json["sizeError"]["x"], "none");
    assert_eq!(json["locator"]["secondAt"][0], -18.0);
    // Found where it is found: nothing is refused, and none is written.
    assert!(f.refused.is_empty() && json.get("refused").is_none(), "{json}");
}

#[test]
fn where_the_locator_hole_is_refused_the_origin_is_found_by_nothing_and_why_is_given() {
    let p = plate(vec![
        locate("l", vec![2, 3], With::Probe, "t-d6"),
        turned("t", Axis::Y, 2, Some(3)),
        pocket("b", 0, 1.0),
    ]);
    // Not cut: the files after the turn are refused, and so not said to be
    // found on the corner, nor on the hole.
    let mut not_cut = p.clone();
    not_cut.steps[0].suppressed = true;
    let words = "The origin cannot be found: the locator hole it is measured from is refused";
    for id in ["t", "b"] {
        let f = of(&not_cut, id);
        assert_eq!((f.by, f.size_error, f.locator, f.words.as_str()), (FoundBy::Nothing, None, None, words), "{id}");
        assert_eq!(f.refused, origin_refusals(&not_cut, 2), "{id}");
        assert!(f.refused[0].starts_with("No locating holes for the probe above the turn are cut for shape 2"), "{f:?}");
    }
    // Before the turn, as the material first lay.
    assert_eq!(of(&not_cut, "l").by, FoundBy::Corner);
    // Each refusal is given: here the hole gone and the second the first.
    let mut both = p.clone();
    both.design.as_mut().unwrap().regions.retain(|r| r.id != 2);
    let Task::Turn(turn) = &mut both.steps[1].task else { panic!() };
    turn.origin = Some(TurnOrigin { hole: 2, second: Some(2) });
    let f = of(&both, "b");
    assert_eq!(f.by, FoundBy::Nothing);
    assert_eq!(
        f.refused,
        vec![
            "The locator hole the files after the turn are measured from, shape 2, is no longer in the drawing.".to_string(),
            "The second locator hole is the shape of the first: choose another shape, or none.".to_string(),
        ]
    );
    // Written for the page: no error in the size is said, and why is.
    let json = serde_json::to_value(&f).unwrap();
    assert_eq!(json["by"], "nothing");
    assert!(json.get("sizeError").is_none() && json.get("locator").is_none(), "{json}");
    assert_eq!(json["refused"][0], f.refused[0].as_str());
}

#[test]
fn on_pins_the_size_does_not_matter_and_the_locator_comes_first() {
    let pins = plate(vec![locate("p", vec![4], With::Pins, "t-d41"), turn("t", Axis::Y), pocket("b", 0, 1.0)]);
    let f = of(&pins, "b");
    assert_eq!((f.by, shares(&f), f.locator), (FoundBy::Pins, (Share::None, Share::None), None));
    assert_eq!(f.words, "Found on the pins: an error in the stock's size does not move this side");
    let both = plate(vec![
        locate("p", vec![4], With::Pins, "t-d41"),
        locate("l", vec![2], With::Probe, "t-d6"),
        turned("t", Axis::Y, 2, None),
        pocket("b", 0, 1.0),
    ]);
    assert_eq!(of(&both, "b").by, FoundBy::Locator);
    // Suppressed pins hold nothing.
    let mut off = pins.clone();
    off.steps[0].suppressed = true;
    assert_eq!(of(&off, "b").by, FoundBy::Corner);
}
