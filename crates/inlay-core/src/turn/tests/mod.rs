//! The turn and how the material lies: the frame, the project as it lies,
//! what is refused after a turn.

use super::*;
use crate::geom::ring_area;
use crate::project::{FromModel, PassDirection, Pattern, Side, TabAt, Task};

pub(crate) mod file;
mod across;
mod builds;
mod hangs_out;
mod in_the_way;
mod kept_place;
mod list;
pub(crate) mod place;
mod places;
mod reach;
mod room;
mod shapes;
mod sides;
pub(crate) mod tabs;
mod unreached;
mod wholly_out;
pub(crate) mod version;
pub(crate) mod quarter;
mod quarter_built;
pub(crate) mod quarter_file;
pub(crate) mod spun;
pub(crate) mod edges;
mod moves;
mod moves_file;
mod nearest;
mod askew;
mod tilted;
mod unlaid_words;
pub(crate) mod bored;
mod brought_up;
pub(crate) mod direction;
pub(crate) mod flat;
pub(crate) mod turned;

/// A file of side 1 in a list with a turn, as the same file is in the list
/// without the turn: its one header line that says the side taken out, and
/// the side taken out of the name in its first line, where a file joined
/// from steps has it. Fails where the header does not say side 1.
pub(crate) fn without_side_one(gcode: &str) -> String {
    let mut lines: Vec<&str> = gcode.split_inclusive('\n').collect();
    let header = lines.iter().take_while(|l| l.starts_with('(')).count();
    let said: Vec<usize> = (1..header).filter(|&k| lines[k].contains("Side") || lines[k].contains("as it lies")).collect();
    assert!(said.len() == 1 && lines[said[0]].trim_end() == "(Side 1 up)", "{:?}", &lines[..header]);
    lines.remove(said[0]);
    let first = lines[0].replacen(" side 1 ", " ", 1);
    lines[0] = &first;
    lines.concat()
}

/// A stock 120 wide, 80 deep and 18 thick: not square.
const SIZE: [f64; 3] = [120.0, 80.0, 18.0];

fn over(about: Axis) -> Lie {
    Lie::FIRST.turned(Turn::over(about))
}

#[test]
fn turned_over_about_y_a_place_lies_at_w_minus_x_and_under_the_other_face() {
    let lie = over(Axis::Y);
    assert_eq!(lie.point([10.0, 20.0, -3.0], SIZE), [110.0, 20.0, -15.0]);
    assert_eq!(lie.up(), Face::Bottom);
    assert_eq!(lie.words().unwrap(), "turned over about Y: the left edge is now on the right");
    assert!(lie.mirrors_plan());
    assert_eq!(lie.plan_flips(), Some((true, false)));
    assert_eq!(lie.size(SIZE), SIZE);
    assert_eq!(lie.plan_point([10.0, 20.0], 120.0, 80.0), [110.0, 20.0]);
}

#[test]
fn turned_over_about_x_a_place_lies_at_h_minus_y() {
    let lie = over(Axis::X);
    assert_eq!(lie.point([10.0, 20.0, -3.0], SIZE), [10.0, 60.0, -15.0]);
    assert_eq!(lie.up(), Face::Bottom);
    assert_eq!(lie.words().unwrap(), "turned over about X: the front edge is now at the back");
    assert!(lie.mirrors_plan());
    assert_eq!(lie.plan_flips(), Some((false, true)));
}

/// About X then about Y the face first up is up again, spun half round.
#[test]
fn turned_about_x_then_y_is_the_first_face_spun_half_round() {
    let lie = over(Axis::X).turned(Turn::over(Axis::Y));
    assert_eq!(lie, over(Axis::Y).turned(Turn::over(Axis::X)));
    assert_eq!(lie.point([10.0, 20.0, -3.0], SIZE), [110.0, 60.0, -3.0]);
    assert_eq!(lie.up(), Face::Top);
    assert!(!lie.mirrors_plan());
    assert_eq!(lie.plan_flips(), Some((true, true)));
    assert_eq!(
        lie.words().unwrap(),
        "spun half round: the left edge is now on the right, the front edge at the back"
    );
    // Twice about the same axis is as it first lay.
    assert_eq!(over(Axis::Y).turned(Turn::over(Axis::Y)), Lie::FIRST);
    assert_eq!(Lie::FIRST.words(), None);
    assert_eq!(Lie::FIRST.up(), Face::Top);
}

/// A lie is a rotation composed from an axis and an angle, so that a quarter
/// turn is one more of them: stood on its back edge, the material is as deep
/// as it was thick.
#[test]
fn a_quarter_turn_composes_as_a_rotation() {
    let stood = Lie::FIRST.turned(Turn::by(Axis::X, 90));
    assert_eq!(stood.up(), Face::Back);
    // Its words name the face up, not a side, which the list numbers.
    assert_eq!(stood.words().unwrap(), "stood on an edge: the back edge up, the face first up now at the front");
    assert_eq!(stood.size(SIZE), [120.0, 18.0, 80.0]);
    // 20 from the front is 60 under the back edge, now up; 3 under the top
    // face is 3 from the front, which the top now faces.
    assert_eq!(stood.point([10.0, 20.0, -3.0], SIZE), [10.0, 3.0, -60.0]);
    assert_eq!(stood.plan_flips(), None);
    let back = stood.turned(Turn::by(Axis::X, 270));
    assert_eq!(back, Lie::FIRST);
}

/// The test board, 60 by 40, 6 thick, with steps.
pub(crate) fn board(steps: Vec<crate::project::Step>) -> Project {
    let mut p = crate::build::tests::project();
    p.base.thickness = 6.0;
    p.steps = steps;
    p
}

pub(crate) fn step(id: &str, regions: Vec<u32>, task: Task) -> crate::project::Step {
    crate::project::Step {
        id: id.into(),
        name: id.into(),
        region_ids: regions,
        task,
        ..crate::build::tests::project().steps[0].clone()
    }
}

pub(crate) fn turn(id: &str, about: Axis) -> crate::project::Step {
    step(id, Vec::new(), Task::Turn(Turn::over(about)))
}

pub(crate) fn pocket(id: &str, region: u32, depth: f64) -> crate::project::Step {
    step(
        id,
        vec![region],
        Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        },
    )
}

pub(crate) fn contour(id: &str, region: u32, tabs_at: Vec<TabAt>) -> crate::project::Step {
    step(
        id,
        vec![region],
        Task::Contour {
            tabs: !tabs_at.is_empty(),
            tabs_by: if tabs_at.is_empty() { Default::default() } else { crate::project::TabsBy::Hand },
            tabs_at,
            tabs_free: Vec::new(),
            side: Side::Outside,
            depth: Some(3.0),
            start_depth: 0.0,
            tool_id: Some("t-endmill".into()),
        },
    )
}

#[test]
fn the_lie_of_each_step_takes_the_turns_above_it_in_order() {
    let mut p = board(vec![
        pocket("a", 0, 1.0),
        turn("t1", Axis::Y),
        pocket("b", 0, 1.0),
        turn("t2", Axis::X),
        pocket("c", 0, 1.0),
    ]);
    let y = over(Axis::Y);
    let xy = y.turned(Turn::over(Axis::X));
    assert_eq!(lies(&p), vec![Lie::FIRST, y, y, xy, xy]);
    assert_eq!(stretches(&p), vec![0, 1, 1, 2, 2]);
    assert_eq!(side_numbers(&p), vec![1, 2, 2, 3, 3]);
    assert_eq!(first_turn(&p), Some(1));
    assert_eq!(stretch_start(&p, 0), 0);
    assert_eq!(stretch_start(&p, 2), 1);
    assert_eq!(stretch_start(&p, 4), 3);
    // A suppressed turn does nothing.
    p.steps[1].suppressed = true;
    let x = over(Axis::X);
    assert_eq!(lies(&p), vec![Lie::FIRST, Lie::FIRST, Lie::FIRST, x, x]);
    assert_eq!(stretches(&p), vec![0, 0, 0, 1, 1]);
    assert_eq!(side_numbers(&p), vec![1, 1, 1, 2, 2]);
    assert_eq!(first_turn(&p), Some(3));
    assert_eq!(key(&p, 2), "");
    assert_ne!(key(&p, 4), "");
    // The file before the first turn says its side, and is kept by it.
    assert_eq!(part_key(&p, 2), "part|side 1");
    assert_eq!(part_key(&p, 4), "part");
    p.steps[3].suppressed = true;
    assert_eq!(part_key(&p, 2), "part");
}

/// A list with no turn that counts is built from the project itself.
#[test]
fn without_a_turn_the_project_is_as_it_is() {
    let mut p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 1, 1.0)]);
    assert!(matches!(as_it_lies(&p, 2), Cow::Owned(_)));
    p.steps[1].suppressed = true;
    for at in 0..3 {
        assert!(matches!(as_it_lies(&p, at), Cow::Borrowed(_)));
    }
    p.steps.remove(1);
    assert!(matches!(as_it_lies(&p, 1), Cow::Borrowed(_)));
}

/// The drawing turned into the frame as it lies: every point where the
/// lie puts it, every outline wound as before.
#[test]
fn a_drawn_shape_keeps_its_place_in_the_material() {
    for (about, flips) in [(Some(Axis::Y), (true, false)), (Some(Axis::X), (false, true)), (None, (true, true))] {
        let turns: Vec<crate::project::Step> = match about {
            Some(about) => vec![turn("t", about)],
            None => vec![turn("t", Axis::X), turn("u", Axis::Y)],
        };
        let mut steps = vec![pocket("a", 0, 1.0)];
        steps.extend(turns);
        steps.push(pocket("b", 1, 1.0));
        let p = board(steps);
        let at = p.steps.len() - 1;
        let lie = lies(&p)[at];
        assert_eq!(lie.plan_flips(), Some(flips));
        let lying = as_it_lies(&p, at);
        let (before, after) = (p.design.as_ref().unwrap(), lying.design.as_ref().unwrap());
        for id in [0, 1] {
            let was = &before.placed_regions(&[id])[0];
            let now = &after.placed_regions(&[id])[0];
            assert_eq!(now.outer.len(), was.outer.len());
            for q in &now.outer {
                let back = lie.plan_point(*q, 60.0, 40.0);
                // A half turn undoes itself.
                assert!(was.outer.iter().any(|p| (p[0] - back[0]).abs() < 1e-9 && (p[1] - back[1]).abs() < 1e-9), "{q:?}");
            }
            assert!(ring_area(&now.outer) > 0.0 && ring_area(&was.outer) > 0.0, "wound as before");
        }
        // The other stretch's steps are left out, and the turns taken as done.
        assert!(lying.steps[0].suppressed && lying.steps[0].region_ids.is_empty());
        assert!(lying.steps[1..at].iter().all(|s| s.suppressed && matches!(s.task, Task::Turn(_))));
        assert!(!lying.steps[at].suppressed && lying.steps[at].region_ids == vec![1]);
        // Built from it again, it is as it is.
        assert!(matches!(as_it_lies(&lying, at), Cow::Borrowed(_)));
        // A step before the turn sees the drawing as drawn, without the later steps.
        let first = as_it_lies(&p, 0);
        assert_eq!(first.design, p.design);
        assert!(first.steps[at].suppressed && first.steps[at].region_ids.is_empty());
    }
}

/// A tab put on an outline by hand stays where it was put in the material.
#[test]
fn a_tab_stays_where_it_was_put() {
    let tab = TabAt { shape: 1, ring: 0, at: 0.25 };
    for about in [Axis::X, Axis::Y] {
        let p = board(vec![turn("t", about), contour("c", 1, vec![tab])]);
        let lie = lies(&p)[1];
        let was = p.design.as_ref().unwrap().placed_point(1, 0, 0.25).unwrap();
        let now = as_it_lies(&p, 1).design.as_ref().unwrap().placed_point(1, 0, 0.25).unwrap();
        let there = lie.plan_point(was, 60.0, 40.0);
        assert!((now[0] - there[0]).abs() < 1e-9 && (now[1] - there[1]).abs() < 1e-9, "{now:?} {there:?}");
    }
}

/// A drawing mirrored by its own setting, or scaled onto the stock, is
/// turned as it is placed: about the stock as big as it is, 120 by 80 for
/// the board's page of 60 by 40 at twice its size.
#[test]
fn a_mirrored_or_scaled_drawing_is_turned_as_it_is_placed() {
    for (mirror, scale) in [(true, 1.0), (false, 2.0), (true, 2.0)] {
        for about in [Axis::X, Axis::Y] {
            let mut p = board(vec![turn("t", about), pocket("b", 1, 1.0)]);
            p.design.as_mut().unwrap().mirror = mirror;
            p.design.as_mut().unwrap().scale = scale;
            let lie = lies(&p)[1];
            let was = &p.design.as_ref().unwrap().placed_regions(&[1])[0];
            let now = &as_it_lies(&p, 1).design.as_ref().unwrap().placed_regions(&[1])[0];
            for q in &now.outer {
                let back = lie.plan_point(*q, 60.0 * scale, 40.0 * scale);
                assert!(was.outer.iter().any(|p| (p[0] - back[0]).abs() < 1e-9 && (p[1] - back[1]).abs() < 1e-9), "{mirror} {scale}");
            }
            assert!(ring_area(&now.outer) > 0.0);
        }
    }
}

/// A step after a turn over that holds the part's shapes seen from the face
/// first up, tied to the part or not, is refused in words, before anything
/// else is said: that face is underneath. The same step before the turn is
/// not.
#[test]
fn a_step_after_a_turn_on_the_first_face_shapes_is_refused_in_words() {
    let mut tied = pocket("tied", 0, 1.0);
    tied.from_model = Some(FromModel::default());
    let mut later = tied.clone();
    later.id = "later".into();
    let mut p = board(vec![tied.clone(), turn("t", Axis::Y), later]);
    let feature = crate::project::tests::sample_with_model_shapes().design.unwrap().regions.into_iter().find_map(|r| r.feature).unwrap();
    p.design.as_mut().unwrap().regions[0].feature = Some(feature.clone());
    let words = "Its shapes are the part's seen from the face first up, which is not up on this side: choose the part's shapes seen from the face first underneath, or move the step.";
    assert!(refusals(&p, 0).is_empty());
    assert_eq!(refusals(&p, 2), [words]);
    // A part's shape in a step that is not tied, too.
    let mut q = board(vec![turn("t", Axis::X), pocket("b", 0, 1.0)]);
    q.design.as_mut().unwrap().regions[0].feature = Some(feature);
    assert_eq!(refusals(&q, 1), [words]);
    // Through a build, before anything else is said.
    let built = crate::build::build(&p, "later", crate::build::Part::Pocket);
    assert!(matches!(&built, Err(e) if e[0] == words), "{built:?}");
}

#[test]
fn an_inlay_over_a_turn_is_said_on_its_glue_up() {
    let mut p = crate::build::tests::vcarve_project(true);
    p.steps.push(turn("t", Axis::Y));
    p.steps.push(step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() }));
    p.steps.push(step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave: 0.5 }));
    assert_eq!(over_a_turn(&p, 0), None);
    for at in [2, 3] {
        let said = over_a_turn(&p, at).unwrap();
        assert!(said.starts_with("A turn stands between the pocket of \"Flat inlay 1\""), "{said}");
    }
    // On one side, nothing is said.
    p.steps.swap(1, 2);
    assert_eq!(over_a_turn(&p, 1), None);
}

#[test]
fn steps_a_turn_stands_between_are_not_one_file() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 1, 1.0), pocket("c", 0, 1.0)]);
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(one_stretch(&p, &ids(&["b", "c"])).is_ok());
    let refused = crate::build::build_combined(&p, &ids(&["a", "b"])).unwrap_err();
    assert_eq!(refused, vec!["A turn stands between these: they cannot be one file.".to_string()]);
}

/// What the page and agents read of each step's side.
#[test]
fn each_step_says_its_side() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 1, 1.0)]);
    let sides = step_sides(&p);
    let said: Vec<(usize, &str, Option<Face>, usize)> = sides.iter().map(|s| (s.side, s.side_name.as_str(), s.face, s.stretch)).collect();
    assert_eq!(said, vec![(1, "side 1", Some(Face::Top), 0), (2, "side 2", Some(Face::Bottom), 1), (2, "side 2", Some(Face::Bottom), 1)]);
    assert_eq!(sides[0].lie, None);
    assert_eq!(sides[1].turn.as_deref(), Some("turned over about Y"));
    assert_eq!(sides[2].lie.as_deref(), Some("turned over about Y: the left edge is now on the right"));
    let json = serde_json::to_value(&sides[2]).unwrap();
    assert_eq!(json["sideName"], "side 2");
    assert_eq!(json["side"], 2);
    assert_eq!(json["face"], "bottom");
    assert_eq!(json["rotation"], serde_json::json!([[-1, 0, 0], [0, 1, 0], [0, 0, -1]]));
    assert!(json.get("turn").is_none());
}
