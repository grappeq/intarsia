//! A step after a spin by a quarter on the bed, with the face first up or
//! the one underneath up: drawn shapes cut at their place in the material,
//! as the same step on the drawing turned by hand is, and tabs laid by
//! spacing where the step lays them as the material first lay.
//!
//! These build a step as the list does, the stock aside ([`built`]).

use super::builds::{moves, way_round};
use super::tabs::lifts;
use super::*;
use crate::build::{build, build_lying, Built, Part};
use crate::geom::{distance, Point};
use crate::gcode::Segment;
use crate::parts::Parts;

/// Step `id` of `p` built as the list builds it, the stock aside: refused
/// for what the lie it stands on refuses ([`step_refusals`]), and built from
/// the project as the material lies there, its file saying the side, with
/// the parts `parts` as the material lies.
pub(crate) fn built(p: &Project, id: &str, part: Part, parts: &Parts) -> Result<Built, Vec<String>> {
    let index = p.steps.iter().position(|s| s.id == id).expect("the step");
    let refused = step_refusals(p, index);
    if !refused.is_empty() {
        return Err(refused);
    }
    let side = FileSide::of(p, index);
    let given = crate::turn::tabs::as_first_laid(p, index, part);
    let lying = as_it_lies(p, index);
    let parts = crate::turn::place::parts_at(p, index, parts);
    build_lying(&lying, id, part, None, None, &parts, &side, given.tabs()).map(|(b, laid)| given.said(b, &laid))
}

fn by(id: &str, about: Axis, angle: u16) -> crate::project::Step {
    step(id, Vec::new(), Task::Turn(Turn::by(about, angle)))
}

/// The board's drawing turned by hand: each point as placed taken by `to`
/// onto a page `w2` wide and `h2` deep, neither scaled nor mirrored, each
/// outline's points in their order, turned round where `to` mirrors.
fn turned_by_hand(p: &Project, to: &dyn Fn(Point) -> Point, (w2, h2): (f64, f64), mirrors: bool) -> Project {
    let mut q = p.clone();
    let design = q.design.as_mut().unwrap();
    let (w, mirror) = (design.width, design.mirror);
    for region in &mut design.regions {
        for ring in std::iter::once(&mut region.outer).chain(region.holes.iter_mut()) {
            for point in ring.iter_mut() {
                *point = to(if mirror { [w - point[0], point[1]] } else { *point });
            }
            if mirrors != mirror {
                ring.reverse();
            }
        }
    }
    (design.width, design.height, design.mirror) = (w2, h2, false);
    q
}

/// Two files' moves, one for one, within a hair: a drawing mirrored as it
/// is placed and again as it lies comes back within a few of the last
/// places of its numbers.
fn same_moves(a: &[Segment], b: &[Segment], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}");
    for (k, (s, t)) in a.iter().zip(b).enumerate() {
        let far = (0..3).map(|i| (s.from[i] - t.from[i]).abs().max((s.to[i] - t.to[i]).abs())).fold(0.0, f64::max);
        assert!(far < 1e-9 && s.rapid == t.rapid, "{what}: move {k}: {s:?} against {t:?}");
    }
}

/// The box round a file's cutting moves at their deepest: [x0, y0, x1, y1].
fn deepest_box(built: &Built) -> [f64; 4] {
    let cuts: Vec<&Segment> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
    let deepest = cuts.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for s in cuts.iter().filter(|s| (s.from[2] - deepest).abs() < 1e-6 && (s.to[2] - deepest).abs() < 1e-6) {
        for p in [s.from, s.to] {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
    }
    b
}

/// The spins: the turns before the step, how a point of the 60 by 40
/// drawing comes to lie, seen from above, and whether that mirrors it.
fn spins() -> Vec<(&'static str, Vec<crate::project::Step>, fn(Point) -> Point, bool)> {
    vec![
        ("a quarter", vec![by("t", Axis::Z, 90)], |[x, y]| [40.0 - y, x], false),
        ("three quarters", vec![by("t", Axis::Z, 270)], |[x, y]| [y, 60.0 - x], false),
        ("over and a quarter", vec![turn("t", Axis::Y), by("s", Axis::Z, 90)], |[x, y]| [40.0 - y, 60.0 - x], true),
        ("a quarter and over about X", vec![by("t", Axis::Z, 90), turn("s", Axis::X)], |[x, y]| [40.0 - y, 60.0 - x], true),
    ]
}

/// Spun a quarter or three, with the face first up or the one underneath
/// up, the pocket of the L and the contour of the rectangle are the same
/// step on the drawing turned by hand, cut where the material's place says
/// (`Lie::point`), the contour the same way round as before a turn; the
/// file says how the material lies; built twice, the same file.
#[test]
fn after_a_spin_a_drawn_shape_is_cut_at_its_place_in_the_material() {
    for (name, turns, to, mirrors) in spins() {
        for (id, cut) in [("pocket", pocket("pocket", 1, 2.0)), ("contour", contour("contour", 0, Vec::new()))] {
            let before = board(vec![cut.clone()]);
            let mut steps = turns.clone();
            steps.push(cut.clone());
            let after = board(steps);
            let lie = lies(&after)[after.steps.len() - 1];
            assert!(lie.plan_flips().is_none() && lie.mirrors_plan() == mirrors, "{name}");
            let a = build(&before, id, Part::Pocket).unwrap();
            let b = built(&after, id, Part::Pocket, &Parts::none()).unwrap_or_else(|e| panic!("{name} {id}: {e:?}"));
            let by_hand = build(&turned_by_hand(&before, &to, (40.0, 60.0), mirrors), id, Part::Pocket).unwrap();
            same_moves(&moves(&b), &moves(&by_hand), &format!("{name} {id}"));
            // At the place the lie gives: the corners of the box as drawn,
            // where the material's turn takes them.
            let [x0, y0, x1, y1] = deepest_box(&a);
            let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|c| lie.plan_point(c, 60.0, 40.0));
            let want = corners.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, c| {
                [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[0]), b[3].max(c[1])]
            });
            let got = deepest_box(&b);
            for (g, w) in got.iter().zip(want) {
                assert!((g - w).abs() < 2e-3, "{name} {id}: {got:?} against {want:?}");
            }
            if id == "contour" {
                let (was, now) = (way_round(&a), way_round(&b));
                assert!(was.abs() > 100.0 && was.signum() == now.signum(), "{name}: {was} {now}");
            }
            let words = crate::turn::moves::ends(lie);
            assert!(b.gcode.contains(&format!("({words})")), "{name}: {}", b.gcode.lines().take(12).collect::<Vec<_>>().join("\n"));
            assert_eq!(built(&after, id, Part::Pocket, &Parts::none()).unwrap().gcode, b.gcode, "{name} {id}");
        }
    }
}

/// A pentagon with a triangle cut out of it, neither a rectangle nor turned
/// square to the drawing, pocketed 2 deep after a spin a quarter round with
/// the face first underneath up, a lie that mirrors the drawing: its file is
/// the same step's on the drawing turned and mirrored by hand, move for
/// move; and every cut, taken back through the lie to its place in the
/// material as it first lay (`Lie::point`), lies inside the pentagon and
/// outside the triangle by the tool's radius, 2 deep from the face first
/// underneath. Built twice, the same file.
#[test]
fn a_shape_with_a_hole_spun_with_the_face_underneath_up_is_cut_at_its_place() {
    let outer = vec![[8.0, 27.0], [30.0, 28.0], [33.0, 36.0], [20.0, 39.0], [9.0, 35.0]];
    let hole = vec![[16.0, 31.0], [20.0, 35.0], [24.0, 31.0]];
    let shape = crate::project::DesignRegion { id: 2, color: None, layer: 0, outer: outer.clone(), holes: vec![hole.clone()], open: false, feature: None };
    let region = crate::geom::Region::with_holes(outer, vec![hole]);
    let cut = pocket("pocket", 2, 2.0);
    for (name, turns, to, mirrors) in spins().into_iter().filter(|(_, _, _, mirrors)| *mirrors) {
        let mut before = board(vec![cut.clone()]);
        before.design.as_mut().unwrap().regions.push(shape.clone());
        let mut after = before.clone();
        after.steps = turns.clone();
        after.steps.push(cut.clone());
        let lie = lies(&after)[after.steps.len() - 1];
        assert!(lie.mirrors_plan() && lie.up() == Face::Bottom && lie.plan_flips().is_none(), "{name}");
        let b = built(&after, "pocket", Part::Pocket, &Parts::none()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let by_hand = build(&turned_by_hand(&before, &to, (40.0, 60.0), mirrors), "pocket", Part::Pocket).unwrap();
        same_moves(&moves(&b), &moves(&by_hand), name);
        assert_eq!(built(&after, "pocket", Part::Pocket, &Parts::none()).unwrap().gcode, b.gcode, "{name}");
        // Each cut at its place in the material as it first lay.
        let radius = before.tools.iter().find(|t| t.id == "t-endmill").unwrap().diameter / 2.0;
        let size = lie.size([60.0, 40.0, 6.0]);
        let back = lie.inverse();
        let points = |built: &Built| -> Vec<[f64; 3]> {
            let cutting = built.interpreted.segments.iter().filter(|s| !s.rapid && s.from[2] < -1e-6 && s.to[2] < -1e-6);
            cutting.flat_map(|s| [s.from, [0, 1, 2].map(|k| (s.from[k] + s.to[k]) / 2.0), s.to]).collect()
        };
        let (mut floor, mut nearest) = (f64::NEG_INFINITY, f64::INFINITY);
        let turned = points(&b);
        for &q in &turned {
            let [x, y, z] = back.point(q, size);
            let off = region.distance_to_boundary([x, y]);
            // The pocket's own path keeps the radius to a hundredth.
            assert!(region.contains([x, y]) && off > radius - 1e-2, "{name}: a cut at {q:?} lies at {x}, {y} in the material, {off} from the shape");
            // Under the face first up by 6 less 2 at the least.
            assert!(z <= -4.0 + 1e-6 && z >= -6.0, "{name}: {q:?} at {z}");
            (floor, nearest) = (floor.max(z), nearest.min(off));
        }
        assert!(turned.len() > 30 && (floor + 4.0).abs() < 1e-6, "{name}: {} {floor}", turned.len());
        // As near the shape's edges as the same step comes with no turn, to
        // the thousandth the files are written to: the offsets of a mirrored
        // outline round apart by less.
        let unturned = build(&before, "pocket", Part::Pocket).unwrap();
        let own = points(&unturned).iter().map(|q| region.distance_to_boundary([q[0], q[1]])).fold(f64::INFINITY, f64::min);
        assert!((nearest - own).abs() < 1e-3, "{name}: {nearest} against {own} with no turn");
    }
}

/// A drawing mirrored by its own setting, or scaled onto the stock, spun a
/// quarter: the drawing as it is placed, turned. Its tabs put by hand stay
/// where they were put in the material.
#[test]
fn a_mirrored_or_scaled_drawing_spun_is_turned_as_it_is_placed() {
    let tab = TabAt { shape: 1, ring: 0, at: 0.25 };
    for (mirror, scale) in [(true, 1.0), (false, 2.0), (true, 2.0)] {
        for turns in [vec![by("t", Axis::Z, 90)], vec![turn("t", Axis::Y), by("s", Axis::Z, 270)]] {
            let mut steps = turns.clone();
            steps.push(contour("c", 1, vec![tab]));
            let mut p = board(steps);
            p.design.as_mut().unwrap().mirror = mirror;
            p.design.as_mut().unwrap().scale = scale;
            let at = p.steps.len() - 1;
            let lie = lies(&p)[at];
            let lying = as_it_lies(&p, at);
            let (was, now) = (p.design.as_ref().unwrap(), lying.design.as_ref().unwrap());
            assert_eq!(now.placed_size(), (40.0 * scale, 60.0 * scale), "{mirror} {scale}");
            let (w, h) = (60.0 * scale, 40.0 * scale);
            let before = &was.placed_regions(&[1])[0];
            let after = &now.placed_regions(&[1])[0];
            assert_eq!(before.outer.len(), after.outer.len());
            for a in &before.outer {
                let there = lie.plan_point(*a, w, h);
                assert!(after.outer.iter().any(|q| distance(*q, there) < 1e-9), "{mirror} {scale}: {there:?}");
            }
            // The outline kept in the order its points had, as a turn keeps it.
            let kept = |d: &crate::project::Design| d.regions.iter().find(|r| r.id == 1).unwrap().outer.len();
            assert_eq!(kept(now), kept(was));
            assert!(ring_area(&after.outer) > 0.0, "{mirror} {scale}");
            let point = |d: &crate::project::Design| d.placed_point(1, 0, 0.25).unwrap();
            assert!(distance(point(now), lie.plan_point(point(was), w, h)) < 1e-9, "{mirror} {scale}");
            assert_eq!(lying.base.thickness, p.base.thickness);
        }
    }
}

/// Tabs laid by spacing on a drawn outline, spun a quarter: at the places of
/// the material where the same step lays them as the material first lay,
/// none spaced anew.
#[test]
fn tabs_by_spacing_follow_the_spin() {
    let spaced = |id: &str| {
        let mut c = contour(id, 0, Vec::new());
        if let Task::Contour { tabs, tabs_by, depth, .. } = &mut c.task {
            (*tabs, *tabs_by, *depth) = (true, crate::project::TabsBy::Spacing, None);
        }
        c
    };
    let first = build(&board(vec![spaced("c")]), "c", Part::Pocket).unwrap();
    let was = lifts(&first);
    assert!(was.len() >= 2, "{was:?}");
    for turns in [vec![by("t", Axis::Z, 90)], vec![by("t", Axis::Z, 270)], vec![turn("t", Axis::X), by("s", Axis::Z, 90)]] {
        let mut steps = turns.clone();
        steps.push(spaced("c"));
        let p = board(steps);
        let lie = lies(&p)[p.steps.len() - 1];
        let b = built(&p, "c", Part::Pocket, &Parts::none()).unwrap();
        assert!(b.warnings.iter().all(|w| !w.contains("spaced anew")), "{:?}", b.warnings);
        let now = lifts(&b);
        assert_eq!(now.len(), was.len(), "{:?}", lie.rotation());
        for lift in &was {
            let there = lie.plan_point(lift.middle, 60.0, 40.0);
            assert!(now.iter().any(|l| distance(l.middle, there) < 0.02), "{:?}: {there:?} not among {:?}", lie.rotation(), now.iter().map(|l| l.middle).collect::<Vec<_>>());
        }
    }
}

/// Spun a quarter, the material is as thick as it was, and its page is as
/// deep as it was wide: what every builder reads of its size.
#[test]
fn spun_a_quarter_the_page_is_turned_and_as_thick() {
    let p = board(vec![pocket("a", 0, 1.0), by("t", Axis::Z, 90), pocket("b", 1, 1.0)]);
    let lying = as_it_lies(&p, 2);
    assert_eq!(lying.design.as_ref().unwrap().placed_size(), (40.0, 60.0));
    assert_eq!(lying.base.thickness, 6.0);
    assert_eq!(crate::views::size_of(&lying), lies(&p)[2].size(crate::views::size_of(&p)));
    // The step before the turn sees the drawing as drawn.
    assert_eq!(as_it_lies(&p, 0).design, p.design);
    // Refused neither for the step nor through the list.
    assert!(step_refusals(&p, 2).is_empty());
    assert!(refusals(&p, 2).is_empty());
}
