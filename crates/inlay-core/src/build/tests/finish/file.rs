//! The file of a step that finishes to the model, read back and held against
//! the part: what is written, not what was laid.

use super::*;
use crate::finish::kernel::Kernel;
use crate::finish_step::Along;
use crate::geom::fixtures::{circle, rect};
use crate::model::fixtures::{band, cap, inside_out, slot_under_a_shelf};
use crate::toolpath::P3;

/// A hill on a square of 24 mm with its sides and its bottom.
pub(super) fn hill_block() -> Vec<Triangle> {
    let mut solid = hill(24.0, 12);
    solid.extend(cap_down(&rect(0.0, 0.0, 24.0, 24.0), 0.0));
    solid
}

/// A round boss, coned from 60 degrees at its foot to a rounded shoulder and a
/// flat top, on a round plate: gentle, steep and curved, in facets.
pub(super) fn boss() -> Vec<Triangle> {
    let n = 60;
    let ring = |r: f64| circle(20.0, 20.0, r, n);
    // Radius and height, from the plate's rim in.
    let side = [[18.0, 0.0], [18.0, 3.0], [11.0, 3.0], [8.5, 7.33], [7.9, 8.2], [7.0, 8.9], [5.5, 9.4], [4.0, 9.6], [2.5, 9.6]];
    let mut part = cap_down(&ring(side[0][0]), 0.0);
    for w in side.windows(2) {
        part.extend(band(&ring(w[1][0]), w[1][1], &ring(w[0][0]), w[0][1]));
    }
    part.extend(cap(&ring(2.5), 9.6));
    part
}

/// The most any cutting move of the file goes into the part, as the file says
/// it, and that no arc is among them.
pub(super) fn most_into(built: &Built, part: &[Triangle], radius: f64) -> f64 {
    assert!(!built.gcode.lines().any(|line| line.starts_with("G2 ") || line.starts_with("G3 ")), "an arc is written");
    let kernel = Kernel::new(part, radius).unwrap();
    let up = |p: P3| [p[0], p[1], p[2] + built.stock.thickness];
    let cutting = built.interpreted.segments.iter().filter(|s| !s.rapid);
    let into = cutting.filter_map(|s| kernel.deepest(up(s.from), up(s.to))).map(|deepest| deepest.into);
    into.fold(f64::NEG_INFINITY, f64::max)
}

/// The part as `p` places it, all its triangles.
pub(super) fn lying(p: &Project, parts: &Parts) -> Vec<Triangle> {
    let model = parts.get(p.design.as_ref().unwrap().models[0].id).unwrap();
    [model.triangles(), model.standing()].concat()
}

/// What holds of every file: nothing goes into the part, below the tab's
/// thickness or down faster than the plunge feed, a rapid only goes up, over
/// or down to 1 mm above the stock's surface, and it is the same built twice.
fn holds(what: &str, p: &Project, parts: &Parts) -> Built {
    let built = build_given(p, "f", Part::Pocket, None, None, parts).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    let into = most_into(&built, &lying(p, parts), 1.5);
    assert!((-0.01..=1e-6).contains(&into), "{what}: into the part by {into}");
    let (feed, plunge, lowest) = (600.0, 150.0, 1.0 - p.base.thickness);
    let mut cutting = 0.0;
    for s in built.interpreted.segments.iter() {
        assert!(s.to[2] >= lowest - 1e-6, "{what}: {s:?}");
        if s.rapid {
            let down = s.to[2] < s.from[2];
            assert!(!down || (s.from[0] == s.to[0] && s.from[1] == s.to[1] && s.to[2] >= 1.0 - 1e-6), "{what}: {s:?}");
            continue;
        }
        cutting += s.length();
        assert!(s.feed <= feed + 1e-9, "{what}: {s:?}");
        let down = (s.from[2] - s.to[2]) / s.length();
        assert!(down * s.feed <= plunge * (1.0 + 1e-6), "{what}: down at {} mm/min in {s:?}", down * s.feed);
    }
    assert!(cutting > 20.0, "{what}");
    assert!((built.stats.cutting_length - cutting).abs() < 1e-6 * cutting && built.stats.minutes > cutting / feed);
    assert!(built.warnings.iter().any(|w| w == STOCK_NOT_KNOWN), "{what}: {:?}", built.warnings);
    let again = build_given(p, "f", Part::Pocket, None, None, parts).unwrap();
    assert!(built == again, "{what}: not the same twice");
    built
}

fn on(part: &[Triangle], turn: f64, thickness: f64, how: Finish) -> (Project, Parts) {
    let (p, parts) = down_placed(part, placing(turn, [21.37, 17.803]), thickness, &["t-endmill"], to(0.0));
    let mut p = finished(&p, true);
    of(&mut p).task = Task::Finish(Finish { tool_id: Some("t-ball".into()), ..how });
    // Longer edges than any of the parts is deep.
    p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().flute_length = Some(20.0);
    (p, parts)
}

fn both_ways(what: &str, part: &[Triangle], turns: &[f64]) {
    turns.iter().enumerate().for_each(|(i, &turn)| both_ways_at(what, part, i, turn));
}

/// Along X over the slopes and along Y over everything, at the `i`th turn.
fn both_ways_at(what: &str, part: &[Triangle], i: usize, turn: f64) {
    for (along, everything) in [(Along::X, false), (Along::Y, true)] {
        let how = Finish { along, everything, ridge: 0.02, ..Finish::default() };
        let (mut p, parts) = on(part, turn, 12.0, how);
        // Counted from other corners of the stock and from the bed.
        if i % 2 == 1 {
            p.base.origin = WorkOrigin { x: OriginX::Middle, y: OriginY::Top, z: crate::project::OriginZ::Bed };
        }
        holds(&format!("{what} at {turn}, along {along:?}, everything {everything}"), &p, &parts);
    }
}

#[test]
fn a_drafted_pocket_is_never_cut_into() {
    both_ways("drafted pocket", &drafted_pocket(), &[0.0, 30.0, 47.3]);
}

#[test]
fn a_fillet_round_a_floor_is_never_cut_into() {
    both_ways("fillet", &pocket_with_fillet(), &[0.0, 17.3]);
}

#[test]
fn a_hill_is_never_cut_into() {
    both_ways("hill", &hill_block(), &[0.0, 21.0]);
}

#[test]
fn a_boss_with_a_rounded_shoulder_is_never_cut_into() {
    both_ways_at("boss", &boss(), 0, 0.0);
}

#[test]
fn a_boss_with_a_rounded_shoulder_is_never_cut_into_when_turned() {
    both_ways_at("boss", &boss(), 1, 33.0);
}

#[test]
fn a_slope_out_from_under_a_shelf_is_never_cut_into() {
    both_ways("shelf", &slot_under_a_shelf(false), &[0.0, 68.0]);
    both_ways("shelf, wound inside out", &inside_out(&slot_under_a_shelf(true)), &[12.0]);
}

/// The points of the passes are written as they were laid. Were arcs fitted to
/// them and points thinned out, as in every other file, the ball would go into
/// the part: that is what [`Program::as_laid`] is for.
#[test]
fn fitted_and_thinned_as_other_files_it_would_cut_into_the_part() {
    let (p, parts) = on(&boss(), 33.0, 12.0, Finish::default());
    let built = build_given(&p, "f", Part::Pocket, None, None, &parts).unwrap();
    let moves = built.program.moves.len();
    assert_eq!(built.program.as_laid, [[0, moves]]);
    let kernel = Kernel::new(&lying(&p, &parts), 1.5).unwrap();
    let up = |p: P3| [p[0], p[1], p[2] + 12.0];
    let thinned = thin(&built.program.moves, THIN_TOLERANCE);
    assert!(thinned.len() < moves);
    let mut at: Option<P3> = None;
    let mut into = f64::NEG_INFINITY;
    for m in &thinned {
        if let (Move::Feed { to, .. }, Some(from)) = (m, at) {
            into = into.max(kernel.deepest(up(from), up(*to)).map_or(f64::NEG_INFINITY, |d| d.into));
        }
        if let Move::Feed { to, .. } | Move::Rapid { to } = m {
            at = Some(*to);
        }
    }
    assert!(into > 1e-4, "{into}");
}

/// In one file with other steps, its part of it is written as in its own, and
/// theirs as in theirs, arcs and all, whichever comes first.
#[test]
fn joined_with_other_steps_it_is_written_as_it_was_laid() {
    let (p, parts) = on(&boss(), 33.0, 12.0, Finish::default());
    let own = build_given(&p, "f", Part::Pocket, None, None, &parts).unwrap();
    let cuts = |built: &Built| -> Vec<P3> { built.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to).collect() };
    let drawn = p.design.as_ref().unwrap().regions.iter().find(|r| r.feature.is_none()).unwrap().id;
    let groove = |id: &str| {
        let mut step = drawn_contour(&p, &[drawn], Side::On, Some(1.0), false);
        (step.id, step.from_model) = (id.into(), None);
        if let Task::Contour { tool_id, .. } = &mut step.task {
            *tool_id = Some("t-ball".into());
        }
        step
    };
    let mut both = p.clone();
    both.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == drawn).unwrap().outer = circle(10.0, 10.0, 6.0, 80);
    both.steps.insert(0, groove("a"));
    both.steps.push(groove("b"));
    both.validate().unwrap();
    let ids: Vec<String> = ["a", "f", "b"].map(String::from).to_vec();
    let joined = build_combined_given(&both, &ids, &parts).unwrap();
    let first = build_given(&both, "a", Part::Pocket, None, None, &parts).unwrap();
    assert!(first.gcode.lines().any(|l| l.starts_with("G2 ") || l.starts_with("G3 ")));
    let expected: Vec<P3> = [cuts(&first), cuts(&own), cuts(&first)].concat();
    let found = cuts(&joined);
    assert_eq!(found.len(), expected.len());
    for (a, b) in found.iter().zip(&expected) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-6), "{a:?} {b:?}");
    }
}

/// One slope alone, of the four a part has in two hollows: nothing is cut but
/// over it and its hollow's others, which hang together with it.
#[test]
fn a_single_face_is_gone_over_alone() {
    let (q, parts, faces, _) = on_faces(&two_hollows(), 12.0, &["t-endmill"], to(0.0));
    assert_eq!(faces.len(), 2);
    let mut p = finished(&q, true);
    let mut length = 0.0;
    for &face in &faces {
        of(&mut p).region_ids = vec![face];
        let built = holds("one hollow", &p, &parts);
        let around = offset(&p.design.as_ref().unwrap().placed_regions(&[face]), 1.6);
        for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
            assert!(around.iter().any(|r| Region::new(r.outer.clone()).contains([s.to[0], s.to[1]])), "{s:?}");
        }
        length += built.stats.cutting_length;
    }
    of(&mut p).region_ids = faces;
    let both = holds("both hollows", &p, &parts);
    assert!((both.stats.cutting_length - length).abs() < 0.05 * length, "{} {length}", both.stats.cutting_length);
}

/// Everything inside the shapes takes the floors too, and slopes alone do not.
#[test]
fn everything_takes_the_floors_too() {
    let floor_cut = |everything: bool| {
        let (p, parts) = on(&drafted_pocket(), 30.0, 12.0, Finish { everything, ..Finish::default() });
        let built = holds("everything", &p, &parts);
        // The pocket's floor lies 4 mm above the bottom of 12.
        built.interpreted.segments.iter().filter(|s| !s.rapid && s.from[2] < -7.99 && s.to[2] < -7.99).map(|s| s.length()).sum::<f64>()
    };
    let (all, slopes) = (floor_cut(true), floor_cut(false));
    assert!(all > 200.0 && slopes < all / 4.0, "{all} {slopes}");
}

/// A part of floors and walls alone has nothing for the ball, and says what
/// to choose; so does a ridge too fine for the part.
#[test]
fn nothing_to_go_over_and_too_much_are_refused_in_words() {
    let (p, parts) = on(&plate_with_pocket(), 30.0, 12.0, Finish::default());
    let said = refused(&p, &parts);
    assert!(said.len() == 1 && said[0].contains("the part's outline, has no slope or curve to go over"), "{said:?}");
    let (p, parts) = on(&boss(), 0.0, 12.0, Finish { ridge: 1e-7, ..Finish::default() });
    let said = refused(&p, &parts);
    assert!(said.len() == 1 && said[0].ends_with("Set a higher ridge, take a larger ball, or finish fewer faces in one step."), "{said:?}");
}

/// What stays is told where the owner can do something about it, and not at
/// the foot of every wall and in every corner; how it was gone over is a note.
#[test]
fn what_the_ball_does_not_reach_is_said_in_words() {
    let of_it = |part: &[Triangle], wide: f64| {
        let (mut p, parts) = on(part, 30.0, 12.0, Finish::default());
        p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().diameter = wide;
        build_given(&p, "f", Part::Pocket, None, None, &parts).unwrap()
    };
    let fits = of_it(&drafted_pocket(), 3.0);
    assert_eq!(fits.warnings, [STOCK_NOT_KNOWN]);
    assert!(fits.notes.iter().any(|n| n.starts_with("Gone over in ") && n.ends_with(" for a ridge of 0.01 mm.")), "{:?}", fits.notes);
    let (mut p, parts) = on(&drafted_pocket(), 30.0, 12.0, Finish::default());
    p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().diameter = 16.0;
    assert!(refused(&p, &parts)[0].ends_with(" has slopes only where \"Ø3 Ball\" (16 mm) does not get in. Choose a smaller ball."));
    // A groove that comes to a point: between its sides the ball stops 1.24
    // times its radius over the point.
    let groove = crate::finish::tests::parts::drawn_out(&[[0.0, 0.0], [40.0, 0.0], [40.0, 10.0], [24.0, 10.0], [20.0, 2.0], [16.0, 10.0], [0.0, 10.0], [0.0, 0.0]], 12.0);
    let pointed = of_it(&groove, 3.0);
    let tight = |w: &String| w.starts_with("Up to 1.") && w.ends_with(" mm of material stays where \"Ø3 Ball\" (3 mm) does not get in. A smaller ball gets further.");
    assert!(pointed.warnings.iter().any(tight), "{:?}", pointed.warnings);
    // A wedge comes down to the stock's bottom, and the tool does not.
    let wedge = crate::finish::tests::parts::drawn_out(&[[0.0, 0.0], [30.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]], 12.0);
    let low = of_it(&wedge, 3.0);
    assert_eq!(low.warnings, [STOCK_NOT_KNOWN]);
    assert!(low.notes.iter().any(|n| n.ends_with(" at the foot of the slopes: the tool stays 1 mm above the stock's bottom, the step's tab thickness.")), "{:?}", low.notes);
}
