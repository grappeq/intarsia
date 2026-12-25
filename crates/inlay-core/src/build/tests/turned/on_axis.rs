//! What is said of where a list was cut, with the bar turned on the 4th axis
//! inside one file: the sides cut, the cuts from an edge, the tabs held,
//! what is left between and what still joins. A turn on the axis is counted
//! as a cut by none of it: each list says what the same list says with every
//! turn made by hand.

use super::edge_web::{board, milled, pentagon, pocket, run, stops, FRONT, TO_PLATE};
use super::through_a_list::{turn, WHOLE};
use crate::axis::{Bar, Held};
use crate::between::edge_maps::edge_lies;
use crate::geom::fixtures::rect;
use crate::project::{Project, Setup, Side, Step, TabAt, TabsBy, Task};
use crate::timeline::Timeline;
use crate::turn::unbuilt::edge_cut;
use crate::turn::{lies, side_numbers, Axis, Turn};

/// A contour round `shape`, tabs at the middle of three of its sides.
fn around(id: &str, shape: u32, depth: Option<f64>) -> Step {
    let mut step = pocket(id, 1.0);
    step.region_ids = vec![shape];
    step.task = Task::Contour {
        tabs: true,
        tabs_by: TabsBy::Hand,
        tabs_at: [0.5, 1.5, 2.5].map(|at| TabAt { shape, ring: 0, at }).to_vec(),
        tabs_free: Vec::new(),
        side: Side::Outside,
        depth,
        start_depth: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    step.setup = Some(Setup { tab_width: 3.0, tab_thickness: 4.0, ..Setup::default() });
    step
}

/// A step of a list, or the angle the bar is turned to.
enum Entry {
    To(u16),
    Step(Step),
}
use Entry::{Step as Cut, To};

/// The list with its turns on the axis, and with each made by hand about X.
/// The hole into the front edge lies between 2 and 6 above the face first
/// underneath; the shape 0 is the plate's outline.
fn both(entries: Vec<Entry>) -> (Project, Project) {
    let bed = board(WHOLE, rect(10.0, 6.0, 50.0, 36.0), &[rect(20.0, 2.0, 40.0, 6.0)], &[]);
    both_of(bed, entries)
}

/// The same of a board of its own, on the bed with no step yet.
fn both_of(mut bed: Project, entries: Vec<Entry>) -> (Project, Project) {
    let mut axis = bed.clone();
    axis.base.held = Held::Axis(Bar { in_chuck: Some(1.0), ..Bar::default() });
    axis.machine.axis = Some(crate::axis::tests::typed(120.0));
    (axis.machine.holder_diameter, axis.machine.holder_height, axis.machine.spindle_diameter) = (Some(3.0), Some(20.0), Some(3.0));
    let mut at = 0;
    for (k, entry) in entries.into_iter().enumerate() {
        let id = format!("turn {k}");
        match entry {
            To(to) => {
                let hand = turn(&id, Axis::X, (to + 360 - at) % 360);
                axis.steps.push(Step { task: Task::Turn(Turn::to(f64::from(to)).unwrap()), ..hand.clone() });
                bed.steps.push(hand);
                at = to;
            }
            Cut(step) => {
                axis.steps.push(step.clone());
                bed.steps.push(step);
            }
        }
    }
    (axis, bed)
}

/// Each list taken through, checked against the plate, says the same.
fn says_the_same(entries: Vec<Entry>) -> (Project, Timeline) {
    the_same(both(entries))
}

fn the_same((axis, bed): (Project, Project)) -> (Project, Timeline) {
    assert_eq!((lies(&axis), side_numbers(&axis)), (lies(&bed), side_numbers(&bed)));
    assert_eq!(edge_lies(&axis), edge_lies(&bed));
    assert!((0..=axis.steps.len()).all(|at| edge_cut(&axis, at) == edge_cut(&bed, at)));
    let (a, b) = (run(&axis), run(&bed));
    assert_eq!(a.files.len(), 1);
    assert_eq!(a.models, b.models);
    for (a, b) in a.steps.iter().zip(&b.steps) {
        let id = &a.step_id;
        assert_eq!((&a.against, &a.cut_loose, &a.short_of, &a.tabs_held), (&b.against, &b.cut_loose, &b.short_of, &b.tabs_held), "{id}");
        // On the axis the side is a face, where by hand it is an edge.
        let warnings: Vec<String> = b.warnings.iter().map(|w| w.replace("back edge as it stands", "back face as it stands").replace("front edge as it stands", "front face as it stands")).collect();
        assert_eq!((&a.warnings, a.feed_minutes, a.air_minutes), (&warnings, b.feed_minutes, b.air_minutes), "{id}");
    }
    assert_eq!(a.snapshots, b.snapshots);
    (axis, a)
}

fn mill() -> Entry {
    Cut(milled("mill", FRONT, 9.0))
}

/// Contoured from above with tabs, a hole milled through one from the front
/// edge, and a pocket over it: the tab cut into, and what still joins.
#[test]
fn tabs_and_what_still_joins_are_said_as_by_hand() {
    let (_, t) = says_the_same(vec![Cut(around("around", 0, None)), To(270), mill(), To(0), Cut(pocket("above", 9.6))]);
    let plate = &t.models.iter().find(|m| m.model == 2).unwrap().turned;
    assert_eq!(plate.sides.len(), 3);
    assert_eq!(plate.still_joined.as_ref().unwrap().tabs, 3);
    assert_eq!(t.steps[0].tabs_held.as_ref().unwrap().cut_into[0].side, Some(2));
}

/// A pocket 5 deep over a hole from the front edge whose roof lies 5.4 down
/// stops 0.4 short of it: left between sides 2 and 3, and the step told.
#[test]
fn what_is_left_between_is_said_as_by_hand() {
    let bed = board(WHOLE, pentagon(), &[rect(17.0, 6.0, 30.0, 10.6)], &[]);
    let (_, t) = the_same(both_of(bed, vec![To(270), Cut(milled("mill", FRONT, TO_PLATE)), To(0), Cut(pocket("above", 5.0))]));
    let plate = &t.models.iter().find(|m| m.model == 2).unwrap().turned;
    assert_eq!(plate.left_between.as_ref().unwrap().between, [2, 3]);
    assert_eq!(stops(&t, "above").len(), 1);
}

/// Ending with an edge up, and past an edge where nothing is cut.
#[test]
fn an_edge_the_bar_ends_on_or_passes_is_said_as_by_hand() {
    let (_, t) = says_the_same(vec![Cut(pocket("above", 5.0)), To(270), mill()]);
    let plate = &t.models.iter().find(|m| m.model == 2).unwrap().turned;
    assert!(plate.between_unsaid.is_some());
    says_the_same(vec![To(270), mill(), To(90), To(180), Cut(pocket("under", 8.0))]);
}

/// Tabs cut with an edge up are not held, and their step says so.
#[test]
fn tabs_cut_from_an_edge_are_said_as_by_hand() {
    let (_, t) = says_the_same(vec![To(270), Cut(around("round the hole", FRONT, Some(4.0))), To(0), Cut(pocket("above", 5.0))]);
    assert!(t.steps[1].warnings.iter().any(|w| w == crate::between::end::OWN_TABS_ON_EDGE), "{:?}", t.steps[1].warnings);
}

/// A list that turns the bar round and cuts from the face first up alone was
/// cut on no edge: no map is asked for one, and no side is named as not
/// checked.
#[test]
fn turns_alone_cut_nothing() {
    let (p, t) = says_the_same(vec![Cut(pocket("above", 5.0)), To(90), To(270), To(0)]);
    assert!(edge_lies(&p).is_empty() && !edge_cut(&p, p.steps.len()));
    let plate = &t.models.iter().find(|m| m.model == 2).unwrap().turned;
    assert!(plate.not_checked_on.is_empty() && plate.not_said.is_empty(), "{plate:?}");
    assert!(plate.sides[1..].iter().all(|side| side.tied.is_none() && side.drawn.is_none()), "{plate:?}");
}
