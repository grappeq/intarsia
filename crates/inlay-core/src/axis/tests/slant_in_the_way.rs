//! Another part in the way of a drilling or a pocket at a slant, one over the
//! other as the bar is seen turned there. The parts and the hand-worked places
//! are `slant_tied`'s: each a box 40 by 18 by 10 with a hole in its top, 5
//! across at 13 and 7, its floor 3.5 up. The one that is cut is the first, and
//! the other is said by where its box is from the first one's as the bar is
//! seen at the angle: along, across and up.

use super::slant_tied::{clearing, cut_at, drilling, held, hole, made, tied, with, Way, PLAIN};
use super::*;
use crate::build::{build, Part};
use crate::gcode::Segment;
use crate::project::{LevelEnds, PlacedModel, Up};
use crate::timeline::{timeline, timeline_with, Cache};
use crate::turn::hangs_out::warnings;
use crate::turn::tests::flat::{turn_to, BOX};

pub(super) const DEEP: [f64; 3] = [160.0, 80.0, 70.0];
const ACROSS: [f64; 3] = [160.0, 80.0, 80.0];

/// The first part, near the middle of the bar.
pub(super) fn first(degrees: f64) -> Way {
    Way { degrees, at: [50.0, 30.0], lift: 28.0, ..PLAIN }
}

/// Where the other is placed as the bar first lay to be `along`, `across` and
/// `up` from `way` as it is seen: turned back by the angle.
pub(super) fn from(way: Way, [along, across, up]: [f64; 3]) -> Way {
    let (s, c) = way.degrees.to_radians().sin_cos();
    Way { at: [way.at[0] + along, way.at[1] + across * c + up * s], lift: way.lift + up * c - across * s, ..way }
}

/// The first part and the other in one bar, both with their shapes there.
pub(super) fn both(way: Way, other: Way, size: [f64; 3]) -> Project {
    let mut p = held(way, size);
    let its = held(other, size).design.unwrap();
    let design = p.design.as_mut().unwrap();
    let mut layer = design.layers[1].clone();
    (layer.id, layer.model) = (2, Some(2));
    design.layers.push(layer);
    design.models.push(PlacedModel { id: 2, name: "other.step".into(), ..its.models[0].clone() });
    design.regions.extend(its.regions.into_iter().map(|mut r| {
        (r.id, r.layer) = (r.id + 100, 2);
        r.feature.as_mut().unwrap().model = 2;
        r
    }));
    // Long enough for any depth here.
    for tool in &mut p.tools {
        (tool.flute_length, tool.length) = (Some(100.0), Some(110.0));
    }
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(200.0);
    p
}

/// The other's shapes marked lost, as they are once it is moved.
fn lose(mut p: Project) -> Project {
    for r in p.design.as_mut().unwrap().regions.iter_mut().filter(|r| r.id >= 200) {
        r.feature.as_mut().unwrap().lost = true;
    }
    p
}

/// The other's shapes taken out.
pub(super) fn bare(mut p: Project) -> Project {
    p.design.as_mut().unwrap().regions.retain(|r| r.id < 200);
    p
}

/// The other part's shapes left where they were found while it is moved.
fn left_behind(mut p: Project) -> Project {
    p.design.as_mut().unwrap().models[1].at[0] += 0.1;
    p
}

/// `cut` with the bar at the angle.
pub(super) fn list(p: &Project, degrees: f64, cut: Step) -> Project {
    with(p, vec![turn_to("t", degrees), cut])
}

/// The hole of the first part drilled, and pocketed.
pub(super) fn cuts(p: &Project) -> [Step; 2] {
    let first = Project { design: p.design.clone().map(|mut d| { d.regions.retain(|r| r.id < 200); d }), ..p.clone() };
    [drilling(&first), Step { id: "drill".into(), ..tied(pocket("p", hole(&first), 1.0)) }]
}

pub(super) fn known(degrees: f64) -> String {
    format!("This cut could go into \"other.step\", which is in its way with the bar turned to {degrees}°. Move one of the parts along the bar until they are clear of each other.")
}

pub(super) fn not_known(degrees: f64) -> String {
    format!("This cut could go into \"other.step\", which may be in its way with the bar turned to {degrees}°: it has no shapes seen from there where it is now. Write its shapes for that angle, or move one of the parts along the bar until they are clear of each other.")
}

/// What the step says instead of a file, alone and in the list; None where it
/// has one, the same twice.
pub(super) fn refused(p: &Project) -> Option<Vec<String>> {
    let t = timeline(p).unwrap();
    match build(p, "drill", Part::Pocket) {
        Ok(built) => {
            assert!(t.steps[1].errors.is_empty(), "{:?}", t.steps[1].errors);
            assert_eq!(built.gcode, made(p, "drill").gcode);
            None
        }
        Err(why) => {
            assert!(t.steps[1].errors == why && t.steps[1].segments.is_empty() && t.files.iter().all(|f| f.built.is_none()));
            Some(why)
        }
    }
}

/// Whether the moves of a tool `wide` across go into the box of the part at
/// `way`, by its places in the file worked out by hand: `into` it by more than
/// so much. The box stands square to the tool at the angle its flat is brought
/// up by.
pub(super) fn goes_in(moves: &[Segment], wide: f64, way: Way, size: [f64; 3], into: f64) -> bool {
    let corners = [way.in_the_file([0.0; 3], size), way.in_the_file(BOX, size)];
    let [low, high] = [f64::min, f64::max].map(|of: fn(f64, f64) -> f64| [0, 1, 2].map(|k| of(corners[0][k], corners[1][k])));
    moves.iter().any(|s| {
        (0..=8).any(|k| {
            let p = [0, 1, 2].map(|i| s.from[i] + (s.to[i] - s.from[i]) * f64::from(k) / 8.0);
            let off = |i: usize| (low[i] - p[i]).max(p[i] - high[i]).max(0.0);
            off(0).hypot(off(1)) < wide / 2.0 - into && p[2] < high[2] - into
        })
    })
}

/// The point that was read off the code: the file of the first part's hole goes
/// right through where the other stands, from above its top to below its
/// bottom. Now there is none, whatever is known of the other.
#[test]
fn a_hole_under_another_part_is_not_cut() {
    for degrees in [30.0, 120.0, 210.0, 300.0, 337.5] {
        let way = first(degrees);
        for size in [DEEP, ACROSS] {
            let over = from(way, [0.0, 0.0, 12.0]);
            let p = both(way, over, size);
            for cut in cuts(&p) {
                // Without the other in the drawing it is the file there was.
                let mut alone = bare(p.clone());
                alone.design.as_mut().unwrap().models.truncate(1);
                let moves = cut_at(&made(&list(&alone, degrees, cut.clone()), "drill").gcode, degrees);
                assert!(goes_in(&moves, 3.0, over, size, 1.0));
                let bottom = over.in_the_file([0.0; 3], size)[2];
                assert!(moves.iter().any(|s| s.to[2] < bottom - 5.0));

                assert_eq!(refused(&list(&p, degrees, cut.clone())), Some(vec![known(degrees)]), "{degrees}");
                for p in [lose(p.clone()), bare(p.clone()), left_behind(p.clone())] {
                    assert_eq!(refused(&list(&p, degrees, cut.clone())), Some(vec![not_known(degrees)]), "{degrees}");
                }
            }
        }
    }
}

/// How near the other may stand over the hole, by hand. The hole is from 4.5 to
/// 9.5 across and 10.5 to 15.5 along, and the tool as wide. With its shapes the
/// other is known to a hundredth, 18 across and 40 along. With none its box is
/// asked, 20.59 by 17.66 as the bar first lay: seen at 30 it stands out in front
/// of the part by 17.66 · sin 30 cos 30 less what the part leans, 4.33.
#[test]
fn a_part_that_stands_clear_of_the_hole_is_not_in_the_way() {
    let way = first(30.0);
    for (from_it, clear, by_box) in [
        ([0.0, 9.5, 12.0], [0.0, 1.0], 4.33),
        ([0.0, 4.5 - 18.0, 12.0], [0.0, -1.0], 4.33),
        ([15.5, 0.0, 12.0], [1.0, 0.0], 0.0),
        ([10.5 - 40.0, 0.0, 12.0], [-1.0, 0.0], 0.0),
    ] {
        let at = |by: f64| both(way, from(way, [from_it[0] + clear[0] * by, from_it[1] + clear[1] * by, from_it[2]]), DEEP);
        for cut in cuts(&at(0.0)) {
            let list = |p: Project| list(&p, 30.0, cut.clone());
            let what = format!("{from_it:?} {:?}", cut.task);
            assert_eq!(refused(&list(at(-0.1))), Some(vec![known(30.0)]), "{what}");
            assert_eq!(refused(&list(at(0.02))), None, "{what}");
            assert_eq!(refused(&list(bare(at(by_box - 0.1)))), Some(vec![not_known(30.0)]), "{what}");
            assert_eq!(refused(&list(bare(at(by_box + 0.05)))), None, "{what}");
        }
    }
}

/// Under where the hole ends it is not in the way: the file is the one there is
/// without it. By its box alone it is so once that is under it.
#[test]
fn a_part_under_the_hole_is_not_in_the_way() {
    for degrees in [30.0, 210.0] {
        let way = first(degrees);
        let p = both(way, from(way, [0.0, 0.0, -10.5]), DEEP);
        let far = bare(both(way, from(way, [0.0, 0.0, -17.0]), DEEP));
        let mut alone = bare(p.clone());
        alone.design.as_mut().unwrap().models.truncate(1);
        for cut in cuts(&p) {
            let moves = |p: &Project| cut_at(&made(&list(p, degrees, cut.clone()), "drill").gcode, degrees).iter().map(|s| (s.from, s.to)).collect::<Vec<_>>();
            assert_eq!(refused(&list(&p, degrees, cut.clone())), None);
            assert!(moves(&p) == moves(&alone) && moves(&far) == moves(&alone));
        }
    }
}

/// The other put all round the hole, turned in its place and on another side of
/// its file: refused where the file goes into its box, worked out by hand, and
/// nowhere else.
fn all_round(degrees: f64, size: [f64; 3]) {
    let way = first(degrees);
    let mut alone = bare(both(way, way, size));
    alone.design.as_mut().unwrap().models.truncate(1);
    let cut = cuts(&alone)[0].clone();
    let moves = cut_at(&made(&list(&alone, degrees, cut.clone()), "drill").gcode, degrees);
    let (mut into, mut clear) = (0, 0);
    for along in [-32.0, -20.0, 0.0, 11.0, 17.0] {
        for across in [-15.0, -9.0, 0.0, 8.0, 11.0] {
            for up in [-10.2, 12.0] {
                for (turn, side) in [(23.0, Up::PlusZ), (-109.0, Up::PlusY)] {
                    let near = from(way, [along, across, up]);
                    // Turned in its place its box is another, so that it is
                    // moved back to where it was meant.
                    let mut other = Way { turn, up: side, ..near };
                    let (is, want) = (other.in_the_file([0.0; 3], size), near.in_the_file([0.0; 3], size));
                    other = from(other, [0, 1, 2].map(|k| want[k] - is[k]));
                    let what = format!("{along} {across} {up} {turn}");
                    let why = refused(&list(&both(way, other, size), degrees, cut.clone()));
                    if goes_in(&moves, 5.0, other, size, 0.05) {
                        assert_eq!(why, Some(vec![known(degrees)]), "{what}");
                        into += 1;
                    } else if !goes_in(&moves, 5.0, other, size, -0.05) {
                        assert_eq!(why, None, "{what}");
                        clear += 1;
                    }
                }
            }
        }
    }
    assert!(into > 10 && clear > 40, "{into} {clear}");
}

#[test]
fn a_part_anywhere_round_the_hole_at_30() {
    all_round(30.0, DEEP);
}

#[test]
fn a_part_anywhere_round_the_hole_at_120_in_a_round_bar() {
    all_round(120.0, ACROSS);
}

#[test]
fn a_part_anywhere_round_the_hole_at_300() {
    all_round(300.0, DEEP);
}

/// The other's flat looks another way, so that nothing but its outline and its
/// box say how high it is: never built where the tool goes into it, by points
/// all through its box.
#[test]
fn a_part_that_leans_over_the_hole_is_never_cut() {
    let way = first(30.0);
    let p = both(way, way, DEEP);
    let cut = cuts(&p)[0].clone();
    let moves = cut_at(&made(&list(&{ let mut p = bare(p); p.design.as_mut().unwrap().models.truncate(1); p }, 30.0, cut.clone()), "drill").gcode, 30.0);
    let [x, y, bottom] = moves.iter().map(|s| s.to).min_by(|a, b| a[2].total_cmp(&b[2])).unwrap();
    let (mut into, mut built) = (0, 0);
    for leans in [75.0, 10.0, 300.0] {
        for (across, up) in [(-22.0, 6.0), (-12.0, 14.0), (0.0, 16.0), (6.0, 14.0), (14.0, 6.0), (0.0, -22.0), (24.0, 0.0)] {
            let other = Way { degrees: leans, turn: 23.0, ..from(way, [0.0, across, up]) };
            // Its places in a file at 30: by hand as at its own angle, turned on.
            let turned = f64::to_radians(30.0 - leans);
            let (s, c) = turned.sin_cos();
            let hits = (0..=20).any(|i| (0..=18).any(|j| (0..=10).any(|k| {
                let q = other.in_the_file([f64::from(i) * 2.0, f64::from(j), f64::from(k)], DEEP);
                let q = [q[0], q[1] * c - q[2] * s, q[1] * s + q[2] * c];
                (q[0] - x).hypot(q[1] - y) < 2.45 && q[2] > bottom + 0.05
            })));
            let mut there = other;
            there.degrees = leans;
            // Its shapes seen at 30, by the part itself.
            let ((part, faces), placed) = there.part();
            let found = crate::turn::direction::features_of_direction(&part, Some(&faces), &placed, DEEP, BarShape::Rectangular, Angle::of(30.0).unwrap());
            // Not in the bar.
            let Ok(found) = found else { continue };
            let mut p = both(way, way, DEEP);
            let design = p.design.as_mut().unwrap();
            let like = design.regions.iter().find(|r| r.id >= 200).unwrap().clone();
            design.regions.retain(|r| r.id < 200);
            design.models[1] = PlacedModel { id: 2, name: "other.step".into(), ..placed };
            design.regions.extend(found.shapes.into_iter().zip(200..).map(|(s, id)| {
                let mut feature = s.feature;
                feature.model = 2;
                crate::project::DesignRegion { id, outer: s.region.outer, holes: s.region.holes, feature: Some(feature), ..like.clone() }
            }));
            for p in [p.clone(), bare(p)] {
                let why = refused(&list(&p, 30.0, cut.clone()));
                assert!(!hits || why.as_ref().is_some_and(|why| why.len() == 1 && why[0].starts_with("This cut could go into \"other.step\"")), "{leans} {across} {up}: {why:?}");
                built += usize::from(why.is_none());
            }
            into += usize::from(hits);
        }
    }
    assert!(into >= 5 && built >= 5, "{into} {built}");
}

/// What is said to do is what mends it: the other's shapes written where they
/// show it to be clear, and either part moved along the bar.
#[test]
fn what_is_said_of_a_part_in_the_way_can_be_done() {
    let way = first(30.0);
    let near = from(way, [0.0, 11.0, 12.0]);
    let p = both(way, near, DEEP);
    let cut = cuts(&p)[0].clone();
    assert_eq!(refused(&list(&bare(p.clone()), 30.0, cut.clone())), Some(vec![not_known(30.0)]));
    assert_eq!(refused(&list(&p, 30.0, cut.clone())), None);
    // Kept by the same cache, the other moved and nothing else changed.
    let over = from(way, [0.0, 0.0, 12.0]);
    let mut cache = Cache::default();
    let mut said = |p: &Project| timeline_with(&list(p, 30.0, cut.clone()), &mut cache, None).unwrap().steps[1].errors.clone();
    let mut away = bare(both(way, over, DEEP));
    assert_eq!(said(&away).len(), 1);
    away.design.as_mut().unwrap().models[1].at[0] += 41.0;
    assert_eq!(said(&away), Vec::<String>::new());
    away.design.as_mut().unwrap().models[1].at[0] -= 41.0;
    assert_eq!(said(&away).len(), 1);
    // The first part moved, its shapes along with it.
    let there = Way { at: [way.at[0] + 41.0, way.at[1]], ..way };
    assert_eq!(refused(&list(&bare(both(there, over, DEEP)), 30.0, cut.clone())), None);
}

/// Of a part turned in its place the box does not tell whether it has shapes to
/// write, and one over the face first up has none.
#[test]
fn what_is_said_to_do_hangs_on_where_the_other_stands() {
    let way = first(30.0);
    let start = "This cut could go into \"other.step\", which may be in its way with the bar turned to 30°: it has no shapes seen from there where it is now. Move one of the parts along the bar until they are clear of each other";
    let p = bare(both(way, from(way, [0.0, 0.0, 12.0]), DEEP));
    let cut = cuts(&p)[0].clone();
    // In a bar 60 deep, which at 30 leaves the page where it is.
    let with = |change: &dyn Fn(&mut PlacedModel)| {
        let mut p = p.clone();
        let design = p.design.as_mut().unwrap();
        design.height = 60.0;
        change(&mut design.models[1]);
        refused(&list(&p, 30.0, cut.clone()))
    };
    assert_eq!(with(&|m| (m.turn, m.at) = (23.0, [40.0, 30.0])), Some(vec![format!("{start}, or, if it stands inside the bar, write its shapes for that angle.")]));
    assert_eq!(with(&|m| m.lift = 60.0), Some(vec![format!("{start}.")]));
}

/// The flat cleared with no ring: beside a part whose outline is there it is
/// kept off it, and under one with none it is not cut.
#[test]
fn a_flat_cleared_alone_does_not_go_into_another_part() {
    let way = first(30.0);
    let other = from(way, [0.0, 12.0, 12.0]);
    let p = both(way, other, DEEP);
    let mut clear = clearing(&held(way, DEEP));
    clear.id = "drill".into();
    clear.from_model.as_mut().unwrap().margin = 0.0;
    let list = |p: &Project| list(p, 30.0, clear.clone());
    assert_eq!(refused(&list(&p)), None);
    assert!(!goes_in(&cut_at(&made(&list(&p), "drill").gcode, 30.0), 3.175, other, DEEP, 0.02));
    assert_eq!(refused(&list(&bare(p.clone()))), Some(vec![not_known(30.0)]));
    assert_eq!(refused(&list(&lose(p))), Some(vec![not_known(30.0)]));
}

/// A step that cuts the holes of both: each goes into its own part, and is held
/// against the other alone.
#[test]
fn a_step_on_two_parts_is_held_against_each() {
    let way = first(30.0);
    let of_both = |p: &Project, k: usize| {
        let mut cut = cuts(p)[k].clone();
        cut.region_ids.push(cut.region_ids[0] + 100);
        cut
    };
    for k in 0..2 {
        // Side by side along the bar, and the one lower than the other.
        let p = both(way, from(way, [41.0, 3.0, 2.0]), DEEP);
        let cut = of_both(&p, k);
        let p = list(&p, 30.0, cut);
        assert_eq!(refused(&p), None);
        let xs: Vec<f64> = cut_at(&made(&p, "drill").gcode, 30.0).iter().map(|s| s.to[0]).collect();
        assert!(xs.iter().any(|x| *x < 100.0) && xs.iter().any(|x| *x > 130.0));
        // One over the other, and the other way about: named is the upper one.
        for (up, name) in [(12.0, "other.step"), (-12.0, "flat.step")] {
            let p = both(way, from(way, [0.0, 0.0, up]), DEEP);
            let cut = of_both(&p, k);
            assert_eq!(refused(&list(&p, 30.0, cut)), Some(vec![known(30.0).replace("other.step", name)]), "{up}");
        }
    }
}

/// Of such a step whose one shape is typed to cut nothing, the rest is held
/// against that part all the same, and what is cut in its own shape is not.
#[test]
fn a_step_on_two_parts_that_cuts_nothing_of_one_is_held_against_it() {
    let way = first(30.0);
    let nothing_of = |p: &Project, shape: u32| {
        let mut cut = cuts(p)[1].clone();
        cut.region_ids.push(cut.region_ids[0] + 100);
        let floor = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == shape).unwrap().feature.as_ref().unwrap().floor;
        let high = crate::turn::Lying::at(Angle::of(30.0).unwrap()).size_in(p)[2];
        cut.from_model.as_mut().unwrap().starts.insert(shape, crate::project::FromModel::to_thousandths(high - floor + 1.0));
        list(p, 30.0, cut)
    };
    let own = |p: &Project| cuts(p)[1].region_ids[0];
    let apart = both(way, from(way, [41.0, 0.0, 0.0]), DEEP);
    let one = nothing_of(&apart, own(&apart));
    assert_eq!(refused(&one), None);
    assert!(made(&one, "drill").warnings.iter().any(|w| w.contains("left out")), "{:?}", made(&one, "drill").warnings);
    let over = both(way, from(way, [0.0, 0.0, 12.0]), DEEP);
    assert_eq!(refused(&nothing_of(&over, own(&over) + 100)), Some(vec![known(30.0)]));
}

/// At 0, 90, 180 and 270 and on the bed nothing is asked of it.
#[test]
fn nothing_is_asked_at_a_quarter_angle() {
    let way = Way { degrees: 90.0, ..first(90.0) };
    for degrees in [0.0, 90.0, 180.0, 270.0] {
        let way = Way { degrees, ..way };
        let up = match degrees { 0.0 => crate::turn::Face::Top, 90.0 => crate::turn::Face::Back, 180.0 => crate::turn::Face::Bottom, _ => crate::turn::Face::Front };
        let mut p = super::slant_tied::held_from(way, DEEP, &[up], &[]);
        for tool in &mut p.tools {
            (tool.flute_length, tool.length) = (Some(100.0), Some(110.0));
        }
        p.machine.axis.as_mut().unwrap().axis_below_top = Some(200.0);
        let cut = drilling(&p);
        let alone = made(&list(&p, degrees, cut.clone()), "drill");
        let (_, placed) = from(way, [0.0, 0.0, 12.0]).part();
        p.design.as_mut().unwrap().models.push(PlacedModel { id: 2, name: "other.step".into(), ..placed });
        let p = list(&p, degrees, cut);
        assert_eq!(made(&p, "drill").gcode, alone.gcode, "{degrees}");
        assert!(crate::turn::in_the_way::refusals(&p, 1, &alone, &|_| None).is_empty() && warnings(&p, 1).is_empty());
    }
}
