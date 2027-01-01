//! What of a mill does not cut, depth after depth: against the land beside a groove, on which a lathe profile
//! leaves its ridges, against what of the groove is ahead of the mill, and whether to turn the bar down to the
//! part is said to help only where it does.

use super::past_the_end::{as_put_in, cut_soundly, of, turned_with, why};
use super::*;
use ToolKind::{BallEnd, FlatEnd};

/// The mill, so deep a pass.
fn down(stepdown: f64, mut tool: Tool) -> Tool {
    tool.cutting[0].stepdown = stepdown;
    tool
}

/// A wide groove 0.4 deep, whose land beside a narrow mill is 4.975 from the axis and 0.375 over its tip.
fn beside_the_land(diameter: f64, edges: f64, shank: f64, lead: f64, thick: f64, twice: bool) -> Scene {
    let part = on(|_| R, SHORT, 1, Section::Flat(2.5), 0.4, lead);
    let mut scene = turned_with(6.0, &part, thick, &[down(0.1, of("m", FlatEnd, diameter, edges, shank))]);
    for step in &mut scene.p.steps {
        if let Task::Grooves(task) = &mut step.task {
            task.twice = twice;
        }
    }
    scene
}

/// The land stands a few thousandths higher than the part's outline says, and the list finds it at the side.
#[test]
fn what_a_profile_leaves_on_the_land_counts() {
    for scene in [beside_the_land(1.0, 0.36, 1.0, 90.0, 10.3, false), beside_the_land(1.0, 0.36, 6.0, 90.0, 10.3, true), beside_the_land(2.0, 0.34, 2.0, 40.0, 14.0, false)] {
        let said = why(&scene);
        assert!(said.contains(", and the side of \"m\", which cuts no higher than 0.3") && said.ends_with(" is not enough there: take a mill with longer cutting edges."), "{said}");
    }
    assert!(cut_soundly(&beside_the_land(1.0, 0.38, 1.0, 90.0, 10.3, false)));
    assert!(cut_soundly(&beside_the_land(2.0, 0.37, 2.0, 40.0, 14.0, false)));
}

/// On a slope its ridges are as high as its row says.
#[test]
fn a_profile_that_leaves_high_ridges_on_a_cone() {
    let part = on(|x| R - x / 20.0, SHORT, 1, Section::Flat(2.5), 0.4, 40.0);
    let with = |ridge: f64| {
        let mut scene = turned_with(6.0, &part, 14.0, &[down(0.2, of("m", FlatEnd, 2.0, 0.5, 2.0))]);
        for step in &mut scene.p.steps {
            if let Task::Lathe(task) = &mut step.task {
                task.ridge = ridge;
            }
        }
        scene
    };
    assert_eq!([0.02, 0.3].map(|ridge| cut_soundly(&with(ridge))), [true, false]);
    // One that is suppressed leaves none.
    let mut beside = with(0.02);
    let mut rough = with(0.3).p.steps[0].clone();
    rough.id = "rough".into();
    beside.p.steps.insert(0, rough);
    assert!(!cut_soundly(&beside));
    beside.p.steps[0].suppressed = true;
    assert!(cut_soundly(&beside));
}

/// Edges as long as the groove is deep are enough in a bar that is turned to size, in one pass and in more.
fn edges_are_enough(kind: ToolKind, section: Section) {
    for lead in [14.0, f64::INFINITY] {
        let part = on(|_| R, SHORT, 1, section, 0.4, lead);
        for stepdown in [0.1, 0.4] {
            assert!(cut_soundly(&turned_with(6.0, &part, 14.0, &[down(stepdown, of("m", kind, 2.0, 0.4, 2.0))])), "{lead} {stepdown}");
        }
    }
}

#[test]
fn edges_of_a_flat_mill_as_long_as_the_groove_is_deep() {
    edges_are_enough(FlatEnd, Section::Flat(2.5));
}

#[test]
fn edges_of_a_ball_as_long_as_the_groove_is_deep() {
    edges_are_enough(BallEnd, Section::Ball(1.0));
}

/// From a bar that is not turned: where to turn it down is said to help it does, and where it is said not to be
/// enough it is not.
#[test]
fn turning_the_bar_helps_where_it_is_said_to() {
    let part = walled(3.0, 1.0, f64::INFINITY);
    for (edges, shoulder, what, helps) in [(0.85, 3.5, "side", true), (3.5, 0.8, "shank", true), (0.7, 3.5, "side", false)] {
        let tool = [down(0.25, Tool { shoulder_length: Some(shoulder), ..of("m", FlatEnd, 3.0, edges, 6.0) })];
        let said = why(&as_put_in(BarShape::Round, &part, 14.0, &tool));
        assert!(said.starts_with("The bar still stands 14 mm thick ") && said.contains(&format!(", and the {what} of \"m\", ")), "{said}");
        assert_eq!([said.contains(" would run into it. Turn the bar down further there by a lathe profile "), said.contains(" is not enough there: ")], [helps, !helps], "{said}");
        assert_eq!(cut_soundly(&turned_with(6.0, &part, 14.0, &tool)), helps, "{edges} {shoulder}");
    }
}

/// On a cone the groove ahead of the mill stands higher than the land beside that holds the shank up, and the
/// first depth goes under it: the lower where that is all of the groove at once.
fn ahead_on_a_cone(thick_end: f64) {
    let part = on(|x| 6.0 - 0.15 * (x - thick_end).abs(), LONG, 1, Section::Flat(2.3), 0.4, f64::INFINITY);
    let with = |over: f64, stepdown: f64| turned_with(6.0, &part, 14.0, &[down(stepdown, Tool { shoulder_length: Some(over), ..of("m", FlatEnd, 2.0, 6.0, 6.0) })]);
    assert_eq!([(0.6, 0.42), (0.7, 0.42), (0.6, 0.25)].map(|(over, stepdown)| cut_soundly(&with(over, stepdown))), [false, true, true]);
}

#[test]
fn what_of_a_cone_is_ahead_of_the_mill() {
    ahead_on_a_cone(0.0);
}

#[test]
fn what_of_a_cone_is_ahead_of_the_mill_with_its_thick_end_far() {
    ahead_on_a_cone(20.0);
}

/// Also near where the edges are just long enough.
#[test]
fn turning_the_bar_helps_where_it_is_said_to_by_a_hair() {
    let part = on(|_| R, SHORT, 1, Section::Flat(2.5), 0.4, 90.0);
    for edges in [0.35, 0.36, 0.37, 0.38] {
        let tool = [down(0.1, of("m", FlatEnd, 1.0, edges, 1.0))];
        let helps = !why(&as_put_in(BarShape::Round, &part, 14.0, &tool)).contains(" is not enough there: ");
        assert_eq!(cut_soundly(&turned_with(6.0, &part, 14.0, &tool)), helps, "{edges}");
        assert_eq!(helps, edges > 0.365, "{edges}");
    }
}
