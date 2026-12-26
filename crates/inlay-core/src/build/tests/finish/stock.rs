//! What a step that finishes to the model makes of the stock it finds: the
//! part roughed level by level and then finished, simulated and checked against
//! the part, and what is said of material that still stands.

use super::file::{boss, hill_block, lying, most_into};
use super::*;
use crate::against::{Grid, Maps, ModelMap};
use crate::finish::kernel::{Kernel, On};
use crate::finish_step::Along;
use crate::model::fixtures::slot_under_a_shelf;

pub(super) const RADIUS: f64 = 1.5;

/// The list taken through `p` with its first part, `part`, checked.
fn taken_through(p: &Project, part: &[Triangle], parts: &Parts) -> Timeline {
    let mut maps = Maps::default();
    let placed = &p.design.as_ref().unwrap().models[0];
    maps.keep(ModelMap::new(part, placed, Grid::of(p).unwrap(), p.base.thickness).unwrap()).unwrap();
    timeline_given(p, &mut Cache::default(), Some(&maps), parts).unwrap()
}

pub(super) fn file_of(t: &Timeline, id: &str) -> Built {
    let went = t.steps.iter().find(|s| s.step_id == id).unwrap();
    went.part.as_ref().unwrap().as_ref().clone().unwrap_or_else(|e| panic!("{e:?}"))
}

/// The most that is left over the slopes of a part, more than the ball could
/// leave at best, by how far off the slope it is: where the ball touches them,
/// and in corners too tight for it; and the most that is cut away under them. Every few cells are looked at, and the best the ball
/// can do is searched for by brute force.
pub(super) fn over_the_slopes(map: &HeightMap, part: &[Triangle], thickness: f64, lowest: f64) -> (f64, f64, f64, usize) {
    let (thin, ball) = (Kernel::new(part, 1e-3).unwrap(), Kernel::new(part, RADIUS).unwrap());
    let (mut left, mut tight, mut cut, mut seen) = (0.0f64, 0.0f64, 0.0f64, 0);
    for iy in (0..map.ny).step_by(9) {
        for ix in (0..map.nx).step_by(7) {
            let [x, y] = map.centre(ix, iy);
            let Some(rest) = thin.lowest(x, y) else { continue };
            let up = rest.touches.iter().map(|t| t.toward[2]).fold(1.0, f64::min);
            // Over an edge the place may be off the part by a hair.
            let on_a_face = rest.touches.iter().all(|t| t.on == On::Face);
            if !on_a_face || !(0.17..0.9995).contains(&up) {
                continue;
            }
            let stands = map.at(ix, iy) as f64 + thickness;
            // A ball that thin lies a little over a slope.
            cut = cut.max((rest.tip + 1e-3 - 1e-3 / up - stands) * up);
            let mut best = f64::INFINITY;
            let step = RADIUS / 15.0;
            for i in -15..=15 {
                for j in -15..=15 {
                    let (dx, dy) = (i as f64 * step, j as f64 * step);
                    let room = RADIUS * RADIUS - dx * dx - dy * dy;
                    if room >= 0.0 {
                        let tip = ball.tip(x + dx, y + dy).unwrap_or(f64::NEG_INFINITY).max(lowest);
                        best = best.min(tip + RADIUS - room.sqrt());
                    }
                }
            }
            seen += 1;
            // Where the ball touches the slope, and in a corner too tight for it.
            let over = (stands - best) * up;
            if best - rest.tip < 0.01 {
                left = left.max(over);
            } else {
                tight = tight.max(over);
            }
        }
    }
    (left, tight, cut, seen)
}

/// `part` roughed with the narrow end mill down to the part and finished as
/// `how` says, at `turn`: no step has an error or a problem, nothing is cut into
/// the part by the simulation, the end check or the file, and the ridge is held
/// where the ball reaches. The finishing run by itself finds the stock the
/// roughing left. That such a list comes to the same twice is held where its
/// file is checked ([`super::checked`]).
fn roughed_then_finished(what: &str, part: &[Triangle], turn: f64, how: Finish) {
    let (p, parts) = down_placed(part, placing(turn, [21.37, 17.803]), 12.0, &["t-endmill"], to(0.0));
    let mut p = finished(&p, false);
    p.steps[0].name = "Rough".into();
    let ridge = how.ridge;
    of(&mut p).task = Task::Finish(Finish { tool_id: Some("t-ball".into()), ..how });
    let t = taken_through(&p, part, &parts);
    for step in &t.steps {
        assert_eq!(step.errors, Vec::<String>::new(), "{what}: {}", step.step_id);
        assert_eq!(step.problems, [], "{what}: {}", step.step_id);
    }
    assert_eq!(t.models[0].tied, None, "{what}: cut into the part");
    let built = file_of(&t, "f");
    assert!(built.warnings.iter().all(|w| !w.contains("stands over") && w != STOCK_NOT_KNOWN), "{what}: {:?}", built.warnings);
    assert_eq!(built.before, ["Run this after \"Rough\" is done: it takes away material this file counts on being gone."], "{what}");
    let its = lying(&p, &parts);
    let into = most_into(&built, &its, RADIUS);
    assert!(into <= 1e-6, "{what}: {into}");
    // A rapid down ends at least 1 mm over the part, and most end below the
    // stock's surface, where the material is gone.
    let downs: Vec<_> = built.interpreted.segments.iter().filter(|s| s.rapid && s.to[2] < s.from[2]).collect();
    assert!(downs.iter().any(|s| s.to[2] < 0.5), "{what}");
    let alone = preview_built(built.clone());
    assert_eq!(alone.problems, [], "{what}: by itself");
    let (left, tight, cut, seen) = over_the_slopes(&alone.map, &its, 12.0, 1.0);
    assert!(seen > 30, "{what}: {seen}");
    // The cells are 0.05 mm and wider, and a height is that of a cell's middle.
    assert!(left < ridge + 0.004, "{what}: {left} left");
    // At the foot of a wall that the passes run up to at a slant, more stays
    // between their ends than between the passes.
    assert!(tight < 5.0 * ridge, "{what}: {tight} left in a corner");
    assert!(cut < 0.002, "{what}: {cut} cut away");
}

#[test]
fn a_boss_is_roughed_and_finished() {
    roughed_then_finished("boss", &boss(), 33.0, Finish { ridge: 0.02, ..Finish::default() });
}

#[test]
fn a_drafted_pocket_is_roughed_and_finished_along_y() {
    roughed_then_finished("drafted pocket", &drafted_pocket(), 47.3, Finish { along: Along::Y, ridge: 0.02, ..Finish::default() });
}

#[test]
fn a_fillet_is_roughed_and_all_of_the_part_finished() {
    roughed_then_finished("fillet", &pocket_with_fillet(), 17.3, Finish { everything: true, ridge: 0.02, ..Finish::default() });
}

#[test]
fn a_hill_is_roughed_and_finished() {
    roughed_then_finished("hill", &hill_block(), 0.0, Finish { ridge: 0.02, ..Finish::default() });
}

#[test]
fn a_slope_out_from_under_a_shelf_is_roughed_and_finished() {
    roughed_then_finished("shelf", &slot_under_a_shelf(false), 68.0, Finish { ridge: 0.02, ..Finish::default() });
}

fn with_ball(p: &Project, change: impl Fn(&mut Tool)) -> Project {
    let mut p = p.clone();
    change(p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap());
    p
}

/// The roughing takes 0.62 mm in a level. A ball that takes less in one pass is
/// told to be too light for its stairs, and the file is made; one that takes
/// as much is not.
#[test]
fn stairs_higher_than_a_pass_are_warned_of() {
    let part = boss();
    let (p, parts) = down_placed(&part, placing(33.0, [21.37, 17.803]), 12.0, &["t-endmill"], to(0.0));
    let p = finished(&p, false);
    let said = |stepdown: f64| {
        let p = with_ball(&p, |t| t.cutting[0].stepdown = stepdown);
        let built = file_of(&taken_through(&p, &part, &parts), "f");
        assert!(most_into(&built, &lying(&p, &parts), RADIUS) <= 1e-6);
        built.warnings
    };
    assert_eq!(said(0.7), Vec::<String>::new());
    let light = said(0.3);
    assert_eq!(light, ["Up to 0.6 mm of material stands over the slope, and \"Ø3 Ball\" takes 0.3 mm in one pass. Clear it first in thinner levels."]);
}

/// With nothing cleared, all that stands over the slope is warned of, the file
/// is made and every rapid stays over the stock; with edges shorter than that
/// it is refused.
#[test]
fn a_part_not_roughed_is_warned_of_and_past_the_edges_refused() {
    let part = drafted_pocket();
    let (p, parts) = down_placed(&part, placing(30.0, [21.37, 17.803]), 12.0, &["t-endmill"], to(0.0));
    let p = finished(&p, true);
    let t = taken_through(&p, &part, &parts);
    let built = file_of(&t, "f");
    // The slopes end 8 mm down.
    assert_eq!(built.warnings, ["Up to 8 mm of material stands over the slope, and \"Ø3 Ball\" takes 1 mm in one pass. Clear it first in thinner levels."]);
    assert_eq!(built.before, Vec::<String>::new());
    assert_eq!(t.steps[0].problems, []);
    assert!(built.interpreted.segments.iter().filter(|s| s.rapid).all(|s| s.to[2] >= 1.0 - 1e-6));
    let short = with_ball(&p, |t| t.flute_length = Some(5.0));
    let t = taken_through(&short, &part, &parts);
    let errors = &t.steps[0].errors;
    assert!(errors.len() == 1 && errors[0].starts_with("The cut goes ") && errors[0].contains("\"Ø3 Ball\" reaches only 5 mm there"), "{errors:?}");
    // A thick shank as low is as much in the way.
    let thick = with_ball(&p, |t| (t.shoulder_length, t.shank_diameter) = (Some(5.0), 6.0));
    let errors = taken_through(&thick, &part, &parts).steps[0].errors.clone();
    assert!(errors.len() == 1 && errors[0].contains("reaches only 5 mm there"), "{errors:?}");
}

/// Roughed first, short edges that the roughed stock leaves free do: the
/// slopes of a boss go 9 mm down, and nothing stands beside them there.
#[test]
fn short_edges_do_where_the_roughing_cleared() {
    let part = boss();
    let (p, parts) = down_placed(&part, placing(33.0, [21.37, 17.803]), 12.0, &["t-endmill"], to(0.0));
    let p = with_ball(&finished(&p, false), |t| t.flute_length = Some(8.0));
    let t = taken_through(&p, &part, &parts);
    assert_eq!(t.steps[1].errors, Vec::<String>::new());
    assert_eq!(t.steps[1].problems, []);
    let mut alone = p.clone();
    alone.steps.remove(0);
    assert_eq!(taken_through(&alone, &part, &parts).steps[0].errors.len(), 1);
}

/// Two hills side by side, `gap` mm apart, both roughed in one step and finished
/// in one.
pub(super) fn beside(gap: f64) -> (Project, Parts) {
    two_of(&hill_block(), gap)
}

/// The same of a part 24 mm along the board.
pub(super) fn two_of(part: &[Triangle], gap: f64) -> (Project, Parts) {
    let (mut p, parts) = down_placed(part, placing(0.0, [6.0, 17.803]), 12.0, &["t-endmill"], to(0.0));
    // Of the outline only, as every other shape is an area of it.
    let design = p.design.as_mut().unwrap();
    let first = design.models[0].clone();
    let second = crate::project::PlacedModel { id: 2, at: [first.at[0] + 24.0 + gap, first.at[1]], ..first };
    let outline = design.regions.iter().find(|r| r.id == p.steps[0].region_ids[0]).unwrap().clone();
    let mut other = outline.clone();
    other.id = 900;
    other.outer.iter_mut().for_each(|q| q[0] += 24.0 + gap);
    let feature = other.feature.as_mut().unwrap();
    feature.model = 2;
    design.regions.push(other);
    let parts = parts.with(2, std::rc::Rc::new(crate::parts::placed(part, &second)));
    design.models.push(second);
    p.steps[0].region_ids.push(900);
    (finished(&p, false), parts)
}

/// Two parts side by side, both in one step: the ball goes over neither from
/// the other's, cuts into neither, and says what it leaves where they stand too
/// near each other for it.
#[test]
fn two_parts_side_by_side_are_both_finished() {
    let part = hill_block();
    for (gap, near) in [(8.0, false), (1.0, true)] {
        let (p, parts) = beside(gap);
        let mut maps = Maps::default();
        for placed in &p.design.as_ref().unwrap().models {
            maps.keep(ModelMap::new(&part, placed, Grid::of(&p).unwrap(), 12.0).unwrap()).unwrap();
        }
        let t = timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap();
        assert_eq!(t.steps[1].errors, Vec::<String>::new(), "{gap}");
        assert_eq!(t.steps[1].problems, [], "{gap}");
        assert!(t.models.iter().all(|m| m.tied.is_none()), "{gap}");
        let built = file_of(&t, "f");
        for id in [1, 2] {
            let model = parts.get(id).unwrap();
            let its = [model.triangles(), model.standing()].concat();
            assert!(most_into(&built, &its, RADIUS) <= 1e-6, "{gap}: part {id}");
        }
        let said = built.warnings.iter().any(|w| w.contains("where another part is nearer than \"Ø3 Ball\" is wide. Move the parts apart to finish it."));
        assert_eq!(said, near, "{gap}: {:?}", built.warnings);
    }
}

/// A pocket of what is left after a finishing finds the stock as the finishing
/// left it: it goes over less than after the roughing alone.
#[test]
fn a_step_after_it_finds_its_cut_gone() {
    use super::super::down_to_part::down_to_the_part::then_narrow;
    let part = boss();
    let (p, parts) = down(&part, 12.0, &["t-six"], to(0.0));
    let without = then_narrow(&p, true, Pattern::Offset);
    let mut with = without.clone();
    with.tools.push(ball_end());
    with.steps.insert(1, finishing("f", without.steps[0].region_ids.clone()));
    let length = |p: &Project| {
        let t = taken_through(p, &part, &parts);
        assert!(t.steps.iter().all(|s| s.errors.is_empty() && s.problems.is_empty()));
        file_of(&t, "q").stats.cutting_length
    };
    let (before, after) = (length(&without), length(&with));
    assert!(after < 0.8 * before, "{after} {before}");
}
