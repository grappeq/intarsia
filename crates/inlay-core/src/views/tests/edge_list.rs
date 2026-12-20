//! A list that stands the material on an edge, through the timeline: what
//! is refused and what is not said once it has been cut there, and the
//! views neither up nor underneath handed out with each stock. A step on
//! drawn shapes on an edge is refused, as an edge has no page to draw on,
//! but counts as a step on the edge: it stands in for a cut from the edge
//! here (`build::tests::turned::through_a_list` cuts one).

use super::*;
use crate::against::{Grid, Maps, ModelMap};
use crate::between::end::{NOT_CHECKED_ON_EDGE, NOT_SAID_AFTER_EDGE};
use crate::project::{Layer, PlacedModel, Task, Up};
use crate::turn::tests::step;
use crate::turn::unbuilt::{AFTER_EDGE, ON_EDGE};
use crate::timeline::timeline;
use crate::turn::Turn;

fn by(id: &str, about: Axis, angle: u16) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::by(about, angle)))
}

/// The inlay on its backer, `j`, with the steps given about it.
fn inlay(steps: Vec<Step>) -> Project {
    let mut p = crate::build::tests::backer_project();
    p.base.thickness = 6.0;
    let j = p.steps[0].clone();
    p.steps = steps.into_iter().map(|s| if s.id == "j" { j.clone() } else { s }).collect();
    p
}

fn glue() -> Step {
    step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() })
}

fn saw() -> Step {
    step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave: 0.0 })
}

/// The inlay's pocket, its glue-up and its sawing are refused with an edge
/// up, and once a step has cut the material standing on an edge, in words;
/// stood on an edge and laid down again with nothing cut there, they are
/// built.
#[test]
fn an_inlay_is_refused_on_an_edge_and_after_a_cut_there() {
    let j = || step("j", Vec::new(), Task::Turn(Turn::over(Axis::X)));
    // With an edge up.
    let p = inlay(vec![by("q", Axis::X, 90), j(), glue(), saw()]);
    for at in 1..4 {
        assert_eq!(crate::turn::unbuilt::refusal(&p, at).as_deref(), Some(ON_EDGE), "{at}");
    }
    let t = timeline(&p).unwrap();
    assert!(t.steps[0].errors.is_empty());
    assert!(t.steps[1..].iter().all(|w| w.errors == [ON_EDGE]), "{:?}", t.steps.iter().map(|w| &w.errors).collect::<Vec<_>>());
    // Laid down again after a step on the edge.
    let p = inlay(vec![by("q", Axis::Y, 270), pocket("c", 0, 1.0), by("back", Axis::Y, 90), j(), glue(), saw()]);
    assert_eq!(lies(&p)[3], Lie::FIRST);
    let t = timeline(&p).unwrap();
    for (at, went) in t.steps.iter().enumerate().skip(3) {
        assert_eq!(went.errors, [AFTER_EDGE], "{at}");
        assert_eq!(crate::turn::unbuilt::refusal(&p, at).as_deref(), Some(AFTER_EDGE), "{at}");
    }
    // A step on the edge that is suppressed cuts nothing: nothing refused.
    let mut quiet = p.clone();
    quiet.steps[1].suppressed = true;
    let t = timeline(&quiet).unwrap();
    assert!(t.steps.iter().all(|w| w.errors.is_empty()), "{:?}", t.steps.iter().map(|w| &w.errors).collect::<Vec<_>>());
    // Stood on the edge and laid down again, nothing cut there: built.
    let p = inlay(vec![by("q", Axis::X, 270), by("back", Axis::X, 90), j(), glue(), saw()]);
    let t = timeline(&p).unwrap();
    assert!(t.steps.iter().all(|w| w.errors.is_empty() && w.problems.is_empty()), "{:?}", t.steps.iter().map(|w| (&w.errors, &w.problems)).collect::<Vec<_>>());
    assert!(t.steps[3].seat.is_some());
}

/// A plate checked against a part 30 by 20, 6 thick, set in the 60 by 40
/// board at 20, 10; and the maps of the part.
fn checked() -> (Project, Maps) {
    let mut p = crate::turn::tests::board(Vec::new());
    p.machine.travel = [p.machine.travel[0].max(70.0), p.machine.travel[1].max(50.0)];
    let placed = PlacedModel {
        id: 1,
        fingerprint: format!("{:064x}", 1),
        name: "part 1".into(),
        body: None,
        up: Up::PlusZ,
        turn: 0.0,
        at: [20.0, 10.0],
        lift: 0.0,
        size: [30.0, 20.0, 6.0],
    };
    let design = p.design.as_mut().unwrap();
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "part 1".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placed.clone()];
    p.validate().unwrap();
    let ring = crate::geom::fixtures::rect(0.0, 0.0, 30.0, 20.0);
    let mut plate = crate::model::fixtures::band(&ring, 6.0, &ring, 0.0);
    plate.extend(crate::model::fixtures::cap(&ring, 6.0));
    plate.extend(crate::model::fixtures::cap_down(&ring, 0.0));
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&plate, &placed, Grid::of(&p).unwrap(), 6.0).unwrap()).unwrap();
    (p, maps)
}

/// Laid down again after a step on an edge, the part is checked from each
/// face as before, but what is left between the sides and what still joins
/// it are not said, in a line; on the side on the edge it is not checked,
/// in a line. Without the step on the edge both are said.
#[test]
fn after_a_cut_on_an_edge_what_is_left_between_is_not_said() {
    let (p, maps) = checked();
    let run = |steps: Vec<Step>| timeline_with(&Project { steps, ..p.clone() }, &mut Cache::default(), Some(&maps)).unwrap();
    let head = vec![pocket("a", 1, 4.0), turn("t", Axis::Y), pocket("b", 1, 4.0)];
    let mut steps = head.clone();
    steps.extend([by("q", Axis::X, 90), pocket("c", 0, 1.0), by("back", Axis::X, 270), pocket("d", 0, 1.0)]);
    let t = run(steps.clone());
    let part = &t.models[0].turned;
    assert_eq!(part.not_said, [format!("{NOT_CHECKED_ON_EDGE}: side 3."), NOT_SAID_AFTER_EDGE.to_string()]);
    assert!(part.left_between.is_none() && part.still_joined.is_none());
    assert_eq!(part.sides.len(), 4);
    assert_eq!(part.sides[3].face, Face::Bottom);
    assert!(part.sides[2].tied.is_none() && part.sides[2].drawn.is_none() && part.sides[2].end.is_none());
    // The side after the edge is checked as any.
    assert!(!t.steps[6].against.is_empty());
    // The same list with the step on the edge suppressed: said, as without
    // the turns; the side on the edge took nothing, and is not named.
    steps[4].suppressed = true;
    let quiet = run(steps);
    let part = &quiet.models[0].turned;
    assert!(part.not_said.is_empty() && part.not_checked_on.is_empty(), "{:?}", part.not_said);
    assert!(part.still_joined.is_some());
    let mut plain = head.clone();
    plain.push(pocket("d", 0, 1.0));
    let plain = run(plain);
    assert_eq!(part.left_between, plain.models[0].turned.left_between);
    assert_eq!(part.sides[0].end, plain.models[0].turned.sides[0].end);
}

/// The views neither up nor underneath are handed out with each stock,
/// thinned: stood on the front edge, the face first up; laid down again,
/// the front edge. Before any turn, none.
#[test]
fn each_stock_hands_out_the_views_neither_up_nor_underneath() {
    let p = plate(vec![pocket("one", 0, 2.0), by("q", Axis::X, 270), by("back", Axis::X, 90), turn("t", Axis::Y)]);
    let (t, _) = through(&p);
    clean(&t);
    assert!(t.snapshots[0].sides.is_none() && t.snapshots[1].sides.is_none());
    let on_edge = t.snapshots[2].sides.as_ref().unwrap();
    assert_eq!(on_edge.iter().map(|s| (s.face, s.lie)).collect::<Vec<_>>(), [(Face::Top, Lie::FIRST)]);
    let top = &on_edge[0];
    assert_eq!((top.nx, top.ny, top.thickness), (t.nx, t.ny, 6.0));
    // Thinned as the heights are, the pocket shows in it.
    assert_eq!(top.heights, t.snapshots[1].heights);
    let laid = t.snapshots[3].sides.as_ref().unwrap();
    assert_eq!(laid.iter().map(|s| s.face).collect::<Vec<_>>(), [Face::Front]);
    assert!(laid[0].heights.iter().all(|&z| z == 0.0));
    // Turned over, the face first up is underneath, the front edge still beside.
    let over = t.snapshots[4].sides.as_ref().unwrap();
    assert_eq!(over.iter().map(|s| s.face).collect::<Vec<_>>(), [Face::Front]);
}
