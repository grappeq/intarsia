//! A list on the 4th axis taken through: one run that turns the stock where
//! it comes to a turn, held to the same list on the bed turned by hand, and
//! to answers worked out by hand of which way it turns.
//!
//! The bar is `turn::tests::edges`' material, 60.04 long, 44.03 deep and
//! 16.02 thick: not square in section, and no size a whole number of cells.
//! Drawn shapes are cut at 0 and 180, and with an edge up a part's shapes
//! of that edge, here the block's with outlines of their own.

use super::*;
use crate::geom::fixtures::circle;
use crate::project::DesignRegion;
use crate::timeline::tests::stock_after;
use crate::timeline::{export, file_numbers, timeline, timeline_with, Cache, Timeline};
use crate::turn::tests::edges::{ids_of, placed, with_block, SIZE};
use crate::turn::{lies, refusals, side_numbers, stretches, Axis, Face};

/// The shapes: drawn, and of the back and the front edge, each on the page
/// of its face as `turn::page` has it.
pub(crate) const DRAWN: u32 = 0;
pub(crate) const UNDER: u32 = 1;
pub(crate) const WIDE: u32 = 2;
pub(crate) const BACK: u32 = 200;
pub(crate) const FRONT: u32 = 201;

/// How high the tool travels over the axis here: 5 mm over the circle the bar
/// sweeps, half the diagonal of 44.03 by 16.02, up to the micrometre.
pub(crate) const UP: f64 = 28.427;

/// The bar on the axis with the shapes and the steps `steps`: each shape off
/// the middle of the bar both ways, none its own mirror.
pub(crate) fn turned_bar(steps: Vec<Step>) -> Project {
    let mut p = with_block(&placed(0.0), &[Face::Back, Face::Front], steps);
    let like = |face: Face| {
        let id = ids_of(&p, face)[0];
        p.design.as_ref().unwrap().regions.iter().find(|r| r.id == id).unwrap().clone()
    };
    let (back, front) = (like(Face::Back), like(Face::Front));
    let design = p.design.as_mut().unwrap();
    let drawn = design.regions[0].clone();
    design.regions = vec![
        DesignRegion { id: DRAWN, outer: vec![[8.0, 5.0], [21.0, 6.5], [24.0, 14.0], [12.0, 17.0]], ..drawn.clone() },
        DesignRegion { id: UNDER, outer: circle(43.0, 31.0, 6.0, 40), ..drawn.clone() },
        DesignRegion { id: WIDE, outer: vec![[33.0, 22.0], [55.0, 24.0], [52.0, 40.0], [36.0, 40.0]], ..drawn },
        DesignRegion { id: BACK, outer: vec![[26.0, 2.0], [39.0, 3.0], [37.0, 9.0], [27.0, 10.0]], ..back },
        DesignRegion { id: FRONT, outer: vec![[6.0, 6.5], [15.0, 5.0], [17.5, 13.0], [7.0, 12.0]], ..front },
    ];
    p.base.held = Held::Axis(Bar { in_chuck: Some(2.0), ..Bar::default() });
    let p = sized(p);
    p.validate().unwrap();
    p
}

/// The same list on the bed, each turn to an angle made by hand about X
/// from the angle before.
pub(super) fn by_hand(p: &Project) -> Project {
    let mut out = p.clone();
    out.base.held = Held::Bed;
    let mut at = 0.0;
    for step in &mut out.steps {
        if let Task::Turn(turn) = &mut step.task {
            let to = turn.on_axis().unwrap().degrees();
            *turn = Turn::by(Axis::X, (to - at).rem_euclid(360.0) as u16);
            at = to;
        }
    }
    out.validate().unwrap();
    out
}

/// Pocketed at 0, 90, 180 and 270, each to a depth of its own.
pub(super) fn all_round() -> Vec<Step> {
    vec![
        pocket("top", DRAWN, 4.0),
        to("t90", 90.0),
        pocket("back", BACK, 9.0),
        to("t180", 180.0),
        pocket("under", UNDER, 6.0),
        to("t270", 270.0),
        pocket("front", FRONT, 13.0),
    ]
}

fn went_well(t: &Timeline) {
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    for file in &t.files {
        assert!(file.complete && file.errors.is_empty() && file.problems.is_empty(), "{:?} {:?}", file.errors, file.problems);
    }
}

/// The moves of a step that cut, to the bit.
pub(super) fn cuts(segments: &[crate::gcode::Segment]) -> Vec<[u64; 6]> {
    let bits = |s: &crate::gcode::Segment| [s.from[0], s.from[1], s.from[2], s.to[0], s.to[1], s.to[2]].map(|v| (v + 0.0).to_bits());
    segments.iter().filter(|s| !s.rapid).map(bits).collect()
}

/// The list on the axis leaves, after every step, the stock the list by
/// hand leaves: every cell of the view up at the size it is simulated at,
/// and every picture of it. Taken through a step longer each time with one
/// cache, and whole with none.
fn as_by_hand(steps: Vec<Step>) -> (Project, Timeline) {
    held_to_hand(turned_bar(steps))
}

/// As [`as_by_hand`], of a list made up already.
pub(super) fn held_to_hand(axis: Project) -> (Project, Timeline) {
    let hand = by_hand(&axis);
    assert_eq!(lies(&axis), lies(&hand));
    let (mut on_axis, mut on_bed) = (Cache::default(), Cache::default());
    let part_of = |p: &Project, n: usize| Project { steps: p.steps[..n].to_vec(), ..p.clone() };
    let mut cut = 0;
    for n in 1..=axis.steps.len() {
        let (a, h) = (part_of(&axis, n), part_of(&hand, n));
        let (ta, th) = (timeline_with(&a, &mut on_axis, None).unwrap(), timeline_with(&h, &mut on_bed, None).unwrap());
        went_well(&ta);
        went_well(&th);
        let (sa, sh) = (stock_after(&on_axis, &a, n - 1).unwrap(), stock_after(&on_bed, &h, n - 1).unwrap());
        let what = &axis.steps[n - 1].id;
        assert_eq!((sa.map.nx, sa.map.ny, sa.map.cell, sa.map.start), (sh.map.nx, sh.map.ny, sh.map.cell, sh.map.start), "{what}");
        let off = sa.map.z.iter().zip(&sh.map.z).filter(|(a, b)| a.to_bits() != b.to_bits()).count();
        assert_eq!(off, 0, "{what}: cells that differ");
        assert_eq!(sa.underside().map(|(u, t)| (u.to_vec(), t)), sh.underside().map(|(u, t)| (u.to_vec(), t)), "{what}");
        assert_eq!(ta.snapshots, th.snapshots, "{what}");
        cut += usize::from(sa.map.z.iter().any(|z| *z < -1.0));
    }
    assert!(cut > 0);
    let whole = timeline(&axis).unwrap();
    went_well(&whole);
    let hand = timeline(&hand).unwrap();
    assert_eq!(whole.snapshots, hand.snapshots);
    // Each step cuts the moves it cuts by hand, in the frame it lies in.
    for (a, h) in whole.steps.iter().zip(&hand.steps) {
        assert_eq!(cuts(&a.segments), cuts(&h.segments), "{}", a.step_id);
        assert_eq!((&a.warnings, a.feed_minutes), (&h.warnings, h.feed_minutes), "{}", a.step_id);
    }
    (axis, whole)
}

/// The one that guards a wrong cut.
#[test]
fn a_bar_pocketed_all_round_is_the_stock_turned_by_hand_cell_for_cell() {
    let (axis, t) = as_by_hand(all_round());
    // One run, one file; the turns are none of its steps.
    assert_eq!(t.files.len(), 1);
    assert_eq!(t.files[0].step_ids, ["top", "back", "under", "front"]);
    assert_eq!(file_numbers(&axis), vec![Some(1), None, Some(1), None, Some(1), None, Some(1)]);
    // The plan's direction: at 90 the face first at the back is up, at 180
    // the one first underneath, at 270 the one first at the front.
    let up: Vec<Face> = lies(&axis).iter().map(|lie| lie.up()).collect();
    assert_eq!(up, [Face::Top, Face::Back, Face::Back, Face::Bottom, Face::Bottom, Face::Front, Face::Front]);
    // Each step was cut at the thickness it has there.
    for (at, thick) in [(1, SIZE[2]), (3, SIZE[1]), (5, SIZE[2]), (7, SIZE[1])] {
        assert_eq!(t.snapshots[at].thickness, thick);
    }
    // Made twice, the same file.
    let text = |t: &Timeline| t.files[0].built.as_ref().unwrap().gcode.clone();
    assert_eq!(text(&t), text(&timeline(&axis).unwrap()));
}

/// The other way round and back over a side cut before, with a turn first.
#[test]
fn turned_in_another_order_and_back_it_is_the_stock_turned_by_hand() {
    as_by_hand(vec![
        to("t270", 270.0),
        pocket("front", FRONT, 13.0),
        to("t90", 90.0),
        pocket("back", BACK, 9.0),
        to("t0", 0.0),
        pocket("top", DRAWN, 4.0),
        to("again", 270.0),
        pocket("deeper", FRONT, 15.0),
    ]);
}

/// With the work origin at the middle and the back, and Z0 at the bottom,
/// where every side has another zero.
#[test]
fn with_the_origin_elsewhere_it_is_the_stock_turned_by_hand() {
    use crate::project::{OriginX, OriginY, OriginZ, WorkOrigin};
    for origin in [
        WorkOrigin { x: OriginX::Middle, y: OriginY::Middle, z: OriginZ::Top },
        WorkOrigin { x: OriginX::Right, y: OriginY::Top, z: OriginZ::Bed },
    ] {
        let mut axis = turned_bar(all_round());
        axis.base.origin = origin;
        let (a, h) = (timeline(&axis).unwrap(), timeline(&by_hand(&axis)).unwrap());
        went_well(&a);
        went_well(&h);
        assert_eq!(a.snapshots, h.snapshots);
        for (a, h) in a.steps.iter().zip(&h.steps) {
            assert_eq!(cuts(&a.segments), cuts(&h.segments), "{}", a.step_id);
        }
    }
}

/// A pocket that clears only what is left hangs on the stock as the steps
/// before it in the file leave it: turned inside the run, it is the pocket
/// cut by hand. And from a list gone on from the cache, the same.
#[test]
fn a_step_that_hangs_on_the_stock_after_a_turn_in_the_run_finds_it_turned() {
    let rest = |id: &str, region: u32, depth: f64| {
        let mut step = pocket(id, region, depth);
        let Task::Pocket { rest, .. } = &mut step.task else { panic!() };
        *rest = true;
        step
    };
    let steps = vec![pocket("top", DRAWN, 4.0), to("t180", 180.0), pocket("under", UNDER, 6.0), rest("left", WIDE, 6.0), to("t90", 90.0), pocket("back", BACK, 5.0), rest("deeper", BACK, 9.0)];
    let (axis, t) = as_by_hand(steps);
    // It left out what was cleared: less than the whole.
    let whole = crate::build::build(&axis, "left", crate::build::Part::Pocket).unwrap();
    let left = t.steps[3].part.as_ref().unwrap().as_ref().as_ref().unwrap();
    assert!(left.stats.cutting_length < whole.stats.cutting_length, "{} {}", left.stats.cutting_length, whole.stats.cutting_length);
}

/// Which way the bar turns, by answers worked out by hand. A pocket at 90,
/// open to the edge of its page at the front, is a notch 9 deep into the
/// back face, 5 down from the face first up; at 270, open to the edge of
/// its page at the back, a notch 13 deep into the front face, 4 down.
#[test]
fn the_back_is_up_at_90_and_the_front_at_270() {
    let mut p = turned_bar(vec![to("t90", 90.0), pocket("back", BACK, 9.0), to("t270", 270.0), pocket("front", FRONT, 13.0), to("t0", 0.0)]);
    let design = p.design.as_mut().unwrap();
    for region in &mut design.regions {
        let ring = |x0: f64, y0: f64, x1: f64, y1: f64| vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        match region.id {
            BACK => region.outer = ring(26.0, 0.0, 38.0, 5.0),
            FRONT => region.outer = ring(6.0, SIZE[2] - 4.0, 18.0, SIZE[2]),
            _ => {}
        }
    }
    let t = timeline(&p).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
    }
    let shot = t.snapshots.last().unwrap();
    assert_eq!((shot.thickness, shot.start), (SIZE[2], [0.0; 2]));
    let height = |x: f64, y: f64| shot.heights[(y / t.cell) as usize * shot.nx + (x / t.cell) as usize];
    let near = |got: f32, want: f64| assert!((f64::from(got) - want).abs() <= 2.0 * t.simulated_cell, "{got} against {want}");
    // The notch in the back, and the material in front of it and beside it.
    near(height(32.0, SIZE[1] - 4.0), -5.0);
    near(height(32.0, SIZE[1] - 8.0), -5.0);
    near(height(32.0, SIZE[1] - 10.0), 0.0);
    near(height(12.0, SIZE[1] - 4.0), 0.0);
    // The notch in the front.
    near(height(12.0, 4.0), -4.0);
    near(height(12.0, 12.0), -4.0);
    near(height(12.0, 14.0), 0.0);
    near(height(32.0, 4.0), 0.0);
}

/// A turn to 90 with the bar at 90 turns nothing and begins no side: the
/// steps after it are on the side of those before it, and the list comes to
/// what it comes to without it. A turn by hand of no change still begins one.
#[test]
fn a_turn_to_the_angle_the_bar_is_at_begins_no_side() {
    let steps = |again: bool| {
        let mut steps = vec![to("t0", 0.0), pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 5.0)];
        if again {
            steps.push(to("again", 90.0));
        }
        steps.push(pocket("deeper", BACK, 9.0));
        steps
    };
    let p = turned_bar(steps(true));
    assert_eq!(side_numbers(&p), [1, 1, 2, 2, 2, 2]);
    assert_eq!(stretches(&p), [0, 0, 1, 1, 1, 1]);
    let said = crate::turn::step_sides(&p);
    assert_eq!((said[4].side, said[5].side, said[5].side_name.as_str()), (2, 2, "side 2"));
    assert_eq!(said[4].moves, Some(Vec::new()));
    assert!(said[4].ends.as_ref().unwrap().starts_with("The material lies as it lay."), "{:?}", said[4].ends);
    assert!(refusals(&p, 4).is_empty());
    let (with, without) = (timeline(&p).unwrap(), timeline(&turned_bar(steps(false))).unwrap());
    went_well(&with);
    // It changes nothing: neither the stock nor what is said of it.
    assert_eq!(with.snapshots[5], with.snapshots[4]);
    let mut left = with.snapshots.clone();
    left.remove(5);
    assert_eq!(left, without.snapshots);
    assert_eq!(cuts(&with.steps[5].segments), cuts(&without.steps[4].segments));
    let body = |t: &Timeline| t.files[0].built.as_ref().unwrap().gcode.clone();
    assert_eq!(body(&with).replace("- 02 stock -", "- stock -"), body(&without).replace("- 02 stock -", "- stock -"));
    // By hand, a turn of no change begins a side, as it did.
    let hand = by_hand_with_no_change();
    assert_eq!(side_numbers(&hand), [1, 2, 2]);
}

fn by_hand_with_no_change() -> Project {
    board(vec![pocket("a", 0, 1.0), step("t", Vec::new(), Task::Turn(Turn::of_moves(&[]))), pocket("b", 0, 1.0)])
}

/// A turn suppressed turns nothing, begins no side and has no file, as one
/// by hand does; the steps under it are on the side above it.
#[test]
fn a_suppressed_turn_turns_nothing() {
    let mut p = turned_bar(vec![pocket("top", DRAWN, 4.0), to("t180", 180.0), pocket("under", UNDER, 6.0)]);
    p.steps[1].suppressed = true;
    let without = turned_bar(vec![pocket("top", DRAWN, 4.0), pocket("under", UNDER, 6.0)]);
    assert_eq!((side_numbers(&p), file_numbers(&p)), (vec![1, 1, 1], vec![Some(1), None, Some(1)]));
    let (t, plain) = (timeline(&p).unwrap(), timeline(&without).unwrap());
    went_well(&t);
    assert!(t.steps[1].suppressed && t.steps[1].file.is_none());
    assert_eq!((&t.snapshots[1], &t.snapshots[2], &t.snapshots[3]), (&plain.snapshots[1], &plain.snapshots[1], &plain.snapshots[2]));
    let mut hand = by_hand(&turned_bar(vec![pocket("top", DRAWN, 4.0), to("t180", 180.0), pocket("under", UNDER, 6.0)]));
    hand.steps[1].suppressed = true;
    assert_eq!(timeline(&hand).unwrap().snapshots, t.snapshots);
}

/// One cache through a turn suppressed, brought back, turned otherwise and
/// taken out gives what none gives: the stock and the file.
#[test]
fn no_old_answer_is_given_when_a_turn_in_the_run_changes() {
    let whole = turned_bar(all_round());
    let mut lists = vec![whole.clone()];
    let mut change = |to: &dyn Fn(&mut Project)| {
        let mut p = whole.clone();
        to(&mut p);
        lists.push(p);
    };
    change(&|p| p.steps[3].suppressed = true);
    change(&|_| {});
    change(&|p| p.steps[3].task = Task::Turn(Turn::to(0.0).unwrap()));
    change(&|p| {
        p.steps.remove(5);
    });
    change(&|p| p.steps[6].suppressed = true);
    change(&|p| p.steps[6] = pocket("front", FRONT, 10.0));
    let mut cache = Cache::default();
    for (k, p) in lists.iter().enumerate() {
        let (kept, fresh) = (timeline_with(p, &mut cache, None).unwrap(), timeline(p).unwrap());
        assert_eq!(kept.snapshots, fresh.snapshots, "{k}");
        assert_eq!(kept.steps, fresh.steps, "{k}");
        assert_eq!(kept.files, fresh.files, "{k}");
    }
}

/// A turn as a step of the list: not done by hand, with no file, no tool,
/// no part and no error of its own, and nothing cut.
#[test]
fn a_turn_on_the_axis_is_neither_done_by_hand_nor_a_cut() {
    let p = turned_bar(all_round());
    let turn = &p.steps[1].task;
    assert!(turn.turns_on_axis() && !turn.is_by_hand() && !turn.cuts() && turn.tool_ids().is_empty());
    let hand = Task::Turn(Turn::by(Axis::X, 90));
    assert!(hand.is_by_hand() && !hand.cuts() && !hand.turns_on_axis());
    assert!(p.steps[0].task.cuts() && !p.steps[0].task.is_by_hand());
    let went = &timeline(&p).unwrap().steps[1];
    assert!(went.turns_on_axis && !went.by_hand && !went.cuts());
    assert!(went.file.is_none() && went.part.is_none() && went.segments.is_empty() && went.feed_minutes.is_none());
    let why = crate::build::build(&p, "t90", crate::build::Part::Pocket).unwrap_err();
    assert_eq!(why, ["\"t90\" turns the bar on the 4th axis: it has no file of its own."]);
}

/// A list of turns alone turns the bar and has no file.
#[test]
fn a_list_of_turns_alone_has_no_file() {
    let p = turned_bar(vec![to("t90", 90.0), to("t180", 180.0)]);
    let t = timeline(&p).unwrap();
    assert!(t.files.is_empty());
    assert_eq!(file_numbers(&p), [None, None]);
    assert_eq!(t.snapshots, timeline(&by_hand(&p)).unwrap().snapshots);
}

/// Exported, the picked steps are one file across the turns, the turns
/// picked or not; a turn alone has none. A file says a side in its name only
/// where all its steps are cut from one.
#[test]
fn a_file_of_several_sides_says_none_in_its_name() {
    let p = turned_bar(all_round());
    let name = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        export(&p, &ids, &mut Cache::default()).map(|b| b.file_name)
    };
    let t = timeline(&p).unwrap();
    let all = t.files[0].built.as_ref().unwrap();
    assert_eq!(all.file_name, "Test-board-01-stock.cnc");
    let title = all.gcode.lines().next().unwrap();
    assert!(!title.to_lowercase().contains("side") && !all.gcode.contains("by hand"), "{}", all.gcode);
    assert_eq!(name(&["top", "back", "under", "front"]).unwrap(), all.file_name);
    assert_eq!(name(&["top", "t90", "back", "t180", "under", "t270", "front"]).unwrap(), all.file_name);
    assert_eq!(name(&["back", "front"]).unwrap(), "Test-board-03-back-and-1-more.cnc");
    assert_eq!(name(&["t90", "back"]).unwrap(), "Test-board-03-side-2-back.cnc");
    assert_eq!(name(&["top"]).unwrap(), "Test-board-01-side-1-top.cnc");
    assert_eq!(name(&["t90"]).unwrap_err(), ["\"t90\" turns the bar on the 4th axis: it has no file of its own."]);
    let alone = crate::build::build(&p, "back", crate::build::Part::Pocket).unwrap();
    assert_eq!(alone.file_name, "Test-board-03-side-2-back.cnc");
    assert!(!alone.gcode.contains("by hand"), "{}", alone.gcode);
}

/// How far the axis lies below the nut that grips the tool has no default: without it every
/// step that cuts is refused in a line that names it, and a turn is not.
#[test]
fn a_step_on_the_axis_is_refused_while_the_axis_s_depth_is_not_typed() {
    let mut p = turned_bar(all_round());
    for axis in [None, Some(MachineAxis { jaws_face: Some(40.0), ..MachineAxis::default() })] {
        p.machine.axis = axis;
        for (at, step) in p.steps.iter().enumerate() {
            let want: Vec<String> = if step.task.cuts() { vec![AXIS_BELOW_TOP.to_string()] } else { Vec::new() };
            assert_eq!(refusals(&p, at), want, "{}", step.id);
        }
        assert!(AXIS_BELOW_TOP.contains("How far the 4th axis lies below the flat bottom of the nut that grips the tool, where the tool comes out, with Z fully up,"));
        let t = timeline(&p).unwrap();
        assert!(t.steps.iter().all(|went| went.errors.is_empty() != p.steps.iter().any(|s| s.id == went.step_id && s.task.cuts())));
        assert_eq!(t.steps[0].errors, [AXIS_BELOW_TOP]);
        assert!(t.files[0].built.is_none());
        assert!(t.snapshots.iter().all(|shot| shot.heights.iter().all(|z| *z == 0.0)));
        assert_eq!(crate::build::build(&p, "back", crate::build::Part::Pocket).unwrap_err(), [AXIS_BELOW_TOP]);
        // On the bed nothing of it is asked.
        assert!((0..p.steps.len()).all(|at| refusal(&by_hand(&p), at).is_none()));
    }
}
