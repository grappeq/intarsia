//! What a tick is for: the very jaw, face and bar it was given on, also where a
//! caliper across the jaws reads the same of others. The bar here is round or
//! rectangular, the jaw made up; what a caliper reads is `jaws_tick`'s.

use serde_json::{json, Value};

use super::jaws_scene::{jaw, steps, ticked, THICK};
use super::run::{all_round, turned_bar};
use super::slant::facing;
use super::*;
use crate::build::{build, Part};
use crate::project::{project_from_file_json, project_to_file_json};
use crate::turn::refusals;
use crate::turn::tests::edges::SIZE;

const WAS: [[f64; 2]; 3] = [[6.0, 20.0], [7.0, 12.0], [9.0, 5.0]];

/// `run`'s bar, turned to quarters and a slant, with the jaw `list` and `thick`
/// on the face `on`, and ticked.
fn held(list: &[[f64; 2]], thick: f64, on: HeldOn) -> Project {
    let mut list_of_steps = all_round();
    list_of_steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let mut p = turned_bar(list_of_steps);
    set_jaw(&mut p, list, thick);
    p.base.held.bar_mut().unwrap().held_on = on;
    ticked(p)
}

fn set_jaw(p: &mut Project, list: &[[f64; 2]], thick: f64) {
    p.machine.axis.as_mut().unwrap().jaws = Some(Jaws::new(&steps(list), thick).unwrap().into());
}

/// A round bar as thick as `run`'s is deep.
fn round_bar(on: HeldOn) -> Project {
    let mut p = held(&WAS, THICK, on);
    p.base.thickness = SIZE[1];
    p.base.held.bar_mut().unwrap().shape = BarShape::Round;
    ticked(p)
}

/// What the tick refuses each step that cuts for, whichever way the bar lies:
/// one line, or none.
fn line(p: &Project) -> Option<String> {
    let cut = (0..p.steps.len()).filter(|at| p.steps[*at].task.cuts());
    let mut lines: Vec<Option<String>> = cut
        .map(|at| refusals(p, at).into_iter().find(|why| why.starts_with("The chuck's jaws were checked") || why.starts_with("The chuck's jaws are not checked")))
        .collect();
    assert_eq!(lines.len(), 5);
    lines.dedup();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].is_none(), is_ticked(p));
    lines.remove(0)
}

/// `p` is ticked, is not after `change`, and is once ticked again. The line it
/// is refused with is given back.
fn taken_back(p: &Project, change: impl Fn(&mut Project)) -> String {
    assert_eq!(line(p), None);
    let mut p = p.clone();
    change(&mut p);
    let why = line(&p).expect("still ticked");
    // Through a file as well.
    assert_eq!(line(&project_from_file_json(&project_to_file_json(&p)).unwrap()).as_ref(), Some(&why));
    assert_eq!(line(&ticked(p)), None);
    why
}

fn checked(how: &str, now: &str) -> String {
    format!("The chuck's jaws were checked {how}: check them again. By the machine's settings a caliper reads no more than {now} mm across them on this bar, from their tips back, and not more than 4 mm under that. It does not show how far a step stands out or how thick a jaw is: measure those with care. No step is cut on the axis until it is ticked again.")
}

const SIZES: &str = "for other sizes of a jaw than the machine's settings have";

/// The caliper reads the same before and after: the housing would come down on
/// a step that stands further out, or a corner that reaches further.
#[test]
fn a_jaw_that_reads_the_same_across_and_is_another_is_asked_again() {
    let first = [[5.0, 18.0], [8.0, 11.0], [6.0, 4.0]];
    let p = held(&first, 9.0, HeldOn::Tip);
    let built = |p: &Project| build(p, "top", Part::Pocket).map(|_| ());
    assert_eq!(built(&p), Ok(()));
    let now = "54.03, 70.03 and 82.03";
    for (list, thick) in [([[5.0, 18.0], [8.0, 17.0], [6.0, 4.0]], 9.0), (first, 30.0), ([[5.0, 40.0], [8.0, 11.0], [6.0, 4.0]], 9.0)] {
        assert_eq!(taken_back(&p, |p| set_jaw(p, &list, thick)), checked(SIZES, now));
        let mut other = p.clone();
        set_jaw(&mut other, &list, thick);
        assert_eq!(built(&other), Err(vec![checked(SIZES, now)]));
        assert_eq!(built(&ticked(other)), Ok(()));
    }
}

/// On every face, though reversed the caliper reads across the long steps
/// alone; by a hundredth, which is less than a reading may be out by.
#[test]
fn any_size_of_the_jaw_takes_it_back() {
    for on in [HeldOn::Tip, HeldOn::Inner, HeldOn::Outer] {
        let p = held(&WAS, THICK, on);
        for step in 0..3 {
            for size in 0..2 {
                for by in [0.01, -0.01, 1.0] {
                    let mut list = WAS;
                    list[step][size] += by;
                    let why = taken_back(&p, |p| set_jaw(p, &list, THICK));
                    assert!(by == 1.0 || why.contains(SIZES), "{why}");
                }
            }
        }
        for thick in [THICK - 0.01, THICK + 0.01] {
            assert!(taken_back(&p, |p| set_jaw(p, &WAS, thick)).contains(SIZES));
        }
        taken_back(&p, |p| set_jaw(p, &[[6.0, 20.0], [7.0, 12.0], [9.0, 5.0], [1.0, 2.0]], THICK));
    }
}

/// The face, also where two of them read the same across: of a bar thinner than
/// the jaws come near, both risers stand with the jaw as far in as it goes.
#[test]
fn another_face_takes_it_back() {
    let p = held(&WAS, THICK, HeldOn::Tip);
    for on in [HeldOn::Inner, HeldOn::Outer] {
        assert!(taken_back(&p, |p| p.base.held.bar_mut().unwrap().held_on = on).contains("were checked at"));
    }
    let mut thin = held(&WAS, THICK, HeldOn::Inner);
    thin.machine.axis.as_mut().unwrap().jaws_from = Some(25.0);
    let why = taken_back(&ticked(thin), |p| p.base.held.bar_mut().unwrap().held_on = HeldOn::Outer);
    assert_eq!(why, checked("on another face of them", "94"));
    // Written by hand as of another face, the readings right.
    let mut file: Value = serde_json::from_str(&project_to_file_json(&p)).unwrap();
    file["project"]["base"]["jawsChecked"]["of"]["heldOn"] = json!("outer");
    let p = project_from_file_json(&file.to_string()).unwrap();
    assert_eq!(line(&p), Some(checked("on another face of them", "56.03, 70.03 and 88.03")));
}

#[test]
fn another_size_or_shape_of_the_bar_takes_it_back() {
    const BAR: &str = "on a bar of another size";
    let p = held(&WAS, THICK, HeldOn::Inner);
    let deeper = |by: f64| move |p: &mut Project| p.design.as_mut().unwrap().height += by;
    let thicker = |by: f64| move |p: &mut Project| p.base.thickness += by;
    // `run`'s bar is deeper than it is thick: the jaws grip its depth.
    for by in [0.02, -0.02] {
        assert!(taken_back(&p, deeper(by)).contains(BAR));
        assert!(taken_back(&p, thicker(by)).contains(BAR));
    }
    taken_back(&p, deeper(2.0));
    // As far across where it is gripped, of another shape.
    let into_round = |p: &mut Project| {
        p.base.thickness = SIZE[1];
        p.base.held.bar_mut().unwrap().shape = BarShape::Round;
    };
    assert!(taken_back(&p, into_round).contains(BAR));
    let round = round_bar(HeldOn::Tip);
    assert!(taken_back(&round, |p| p.base.held.bar_mut().unwrap().shape = BarShape::Rectangular).contains(BAR));
    let wider = |by: f64| {
        move |p: &mut Project| {
            p.base.thickness += by;
            p.design.as_mut().unwrap().height += by;
        }
    };
    assert!(taken_back(&round, wider(0.02)).contains(BAR));
    taken_back(&round, wider(-3.0));
}

/// Where the jaws come no nearer than past the bar they are counted there: the
/// bar's size takes the tick back though nothing moves, and so does how near
/// they come, by less than a caliper shows too. Nothing of how they travel does
/// on a bar they reach.
#[test]
fn how_near_the_jaws_come_takes_it_back_where_it_bears() {
    let mut p = held(&WAS, THICK, HeldOn::Tip);
    let from = |from: f64| move |p: &mut Project| p.machine.axis.as_mut().unwrap().jaws_from = Some(from);
    for (near, far) in [(Some(1.0), None), (Some(22.0), Some(30.0)), (None, Some(5.0))] {
        let axis = p.machine.axis.as_mut().unwrap();
        (axis.jaws_from, axis.jaws_to) = (near, far);
        assert_eq!(line(&p), None);
    }
    p.machine.axis.as_mut().unwrap().jaws_to = None;
    from(25.0)(&mut p);
    let p = ticked(p);
    assert!(taken_back(&p, from(25.01)).contains("with another nearest place to the axis than is typed"));
    assert!(taken_back(&p, |p| p.design.as_mut().unwrap().height -= 1.0).contains("on a bar of another size"));
    taken_back(&p, from(26.0));
}

/// The tick for another jaw, put in the file by hand with this one's readings.
#[test]
fn a_tick_for_another_jaw_written_by_hand_is_refused() {
    let p = held(&WAS, THICK, HeldOn::Tip);
    let was: Value = serde_json::from_str(&project_to_file_json(&p)).unwrap();
    let changes: [(&str, Value, &str); 5] = [
        ("/jaws/thick", json!(12.0), SIZES),
        ("/jaws/steps/1/out", json!(11.0), SIZES),
        ("/jaws/steps/2/wide", json!(9.5), SIZES),
        ("/bar", json!({ "diameter": SIZE[1] }), "on a bar of another size"),
        ("/at", json!(21.0), "with another nearest place to the axis than is typed"),
    ];
    for (at, value, how) in changes {
        let mut file = was.clone();
        *file["project"]["base"]["jawsChecked"]["of"].pointer_mut(at).unwrap() = value;
        let read = project_from_file_json(&file.to_string()).unwrap();
        assert_eq!(line(&read), Some(checked(how, "56.03, 70.03 and 88.03")), "{at}");
    }
}

#[test]
fn what_bears_on_no_jaw_leaves_it_ticked() {
    let p = held(&WAS, THICK, HeldOn::Tip);
    let kept = |change: &dyn Fn(&mut Project)| {
        let mut p = p.clone();
        change(&mut p);
        assert_eq!(line(&p), None);
        assert_eq!(line(&project_from_file_json(&project_to_file_json(&p)).unwrap()), None);
    };
    kept(&|p| p.machine.holder_height = Some(33.0));
    kept(&|p| p.machine.rapid_rate += 100.0);
    kept(&|p| p.machine.axis.as_mut().unwrap().chuck_diameter = Some(70.0));
    kept(&|p| p.machine.axis.as_mut().unwrap().clearance = Some(3.0));
    kept(&|p| p.base.held.bar_mut().unwrap().in_chuck = Some(1.0));
    kept(&|p| p.design.as_mut().unwrap().width += 5.0);
    kept(&|p| p.steps[0] = pocket("top", 0, 1.0));
    kept(&|p| p.steps.swap(0, 2));
    // A drawing at another scale, whose page is as deep but for the last digit.
    kept(&|p| {
        let design = p.design.as_mut().unwrap();
        (design.height, design.scale) = (design.height / 1.1, 1.1);
    });
    // A bar given with its other side up is the same bar in the same jaws.
    kept(&|p| {
        let deep = p.design.as_ref().unwrap().height;
        (p.design.as_mut().unwrap().height, p.base.thickness) = (p.base.thickness, deep);
    });
}

#[test]
fn it_is_written_with_what_it_is_for() {
    let base = |p: &Project| serde_json::from_str::<Value>(&project_to_file_json(p)).unwrap()["project"]["base"].clone();
    let got = base(&held(&WAS, THICK, HeldOn::Inner))["jawsChecked"].clone();
    let jaws = json!({ "steps": [{ "wide": 6.0, "out": 20.0 }, { "wide": 7.0, "out": 12.0 }, { "wide": 9.0, "out": 5.0 }], "thick": 10.0 });
    assert_eq!(got["of"], json!({ "jaws": jaws, "heldOn": "inner", "bar": { "sides": [SIZE[1], SIZE[2]] }, "at": SIZE[1] / 2.0 }));
    assert_eq!(got["readings"].as_array().unwrap().len(), 1);
    assert_eq!(base(&round_bar(HeldOn::Tip))["jawsChecked"]["of"]["bar"], json!({ "diameter": SIZE[1] }));
    // With no such face there is nothing to tick.
    let mut p = held(&WAS, THICK, HeldOn::Tip);
    p.base.held.bar_mut().unwrap().held_on = HeldOn::Outermost;
    assert!(TickedFor::now(&p).is_none() && !is_ticked(&p));
    p.machine.axis.as_mut().unwrap().jaws = Some(jaw().into());
    p.base.held = Held::Bed;
    assert!(TickedFor::now(&p).is_none() && !is_ticked(&p));
}
