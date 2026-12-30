//! Where a bit never cuts along a bar and where a part fits, in numbers worked out
//! by hand on the Carvera Air's own collet, 16 across and 2 kept off the jaws, and
//! held to what a step there is refused in and to the stock a real cut leaves.

use super::reach_scene::{bar_of, cut, not_said_held, step_says, Far, Lies};
use super::round::round_bar;
use super::*;
use crate::axis::clearances::DeepAlong;
use crate::axis::near_an_end::too_near_an_end;
use crate::build::{build, Part};
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline_with, Cache};
use crate::tools::{Tool, ToolKind};

const LONG: f64 = 150.0;
const FARS: [Far; 3] = [Far::Free, Far::Tailstock, Far::Chuck];

/// A round bar `long` long and 40 across on the Carvera Air's module, whose
/// housing and collet are not typed, with `outlines` contoured on their outside.
fn bar_on(far: Far, long: f64, outlines: Vec<Vec<[f64; 2]>>) -> Project {
    let contour: Task = serde_json::from_value(serde_json::json!({ "type": "contour", "side": "outside", "depth": 3.0, "toolId": "t-endmill" })).unwrap();
    let steps = if outlines.is_empty() { Vec::new() } else { vec![step("cut", vec![0], contour)] };
    let mut p = round_bar(40.0, outlines, steps);
    p.design.as_mut().unwrap().width = long;
    p.machine.axis = Some(MachineAxis { far_end: (far == Far::Chuck).then_some(FarEnd::Chuck), ..MachineAxis::default() });
    (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (None, None, None);
    p.base.held.bar_mut().unwrap().far_end = match far {
        Far::Free => None,
        Far::Tailstock => Some(SetUpOn::Tailstock),
        Far::Chuck => Some(SetUpOn::Chuck),
    };
    p.setup.finish_allowance = 0.0;
    p.tools[0] = bit(&p, 6.0);
    p.validate().unwrap();
    p
}

/// The first bit of `p` made `wide`, its shank no wider.
fn bit(p: &Project, wide: f64) -> Tool {
    Tool { diameter: wide, shank_diameter: wide, flute_length: None, length: None, ..p.tools[0].clone() }
}

fn ask(tool: Tool) -> ReachAsk {
    ReachAsk { tool, stick_out: None, angle: Angle::of(0.0).unwrap(), safe_height: None, pass: None }
}

fn of(p: &Project, tool: Tool) -> Clearances {
    clearances(p, Some(&ask(tool))).unwrap()
}

fn on(p: &Project, wide: f64) -> Clearances {
    of(p, bit(p, wide))
}

fn along(all: &[[f64; 2]]) -> Vec<Along> {
    all.iter().map(|&[from, to]| Along { from, to }).collect()
}

fn one(from: f64, to: f64) -> Option<Along> {
    Some(Along { from, to })
}

#[test]
fn between_two_chucks_each_bit_leaves_as_much_at_both_ends() {
    let p = bar_on(Far::Chuck, LONG, Vec::new());
    for (wide, never, fits) in [(6.0, 7.0, 13.0), (3.0, 8.5, 11.5)] {
        let got = on(&p, wide);
        assert_eq!((got.refused, got.length, got.far_end, got.no_part), (None, Some(LONG), FarEnd::Chuck, None));
        assert_eq!(got.never_cut, along(&[[0.0, never], [LONG - never, LONG]]), "{wide}");
        assert_eq!((got.part, got.middle), (one(fits, LONG - fits), one(10.0, 140.0)), "{wide}");
    }
    // Wider than the collet it is the bit itself that is kept off.
    let got = on(&p, 24.0);
    assert_eq!((got.never_cut, got.part, got.middle), (along(&[[0.0, 2.0], [148.0, LONG]]), one(26.0, 124.0), one(14.0, 136.0)));
}

#[test]
fn a_tailstock_is_kept_off_as_a_chuck_is_and_a_free_end_has_nothing_in_the_way() {
    let got = on(&bar_on(Far::Tailstock, LONG, Vec::new()), 6.0);
    assert_eq!((got.far_end, got.never_cut, got.part), (FarEnd::Tailstock, along(&[[0.0, 7.0], [143.0, LONG]]), one(13.0, 137.0)));
    let got = on(&bar_on(Far::Free, LONG, Vec::new()), 6.0);
    assert_eq!((got.far_end, got.never_cut, got.part, got.middle), (FarEnd::Nothing, along(&[[0.0, 7.0]]), one(13.0, LONG), one(10.0, LONG)));
}

#[test]
fn another_collet_and_another_clearance_move_all_of_them() {
    let mut p = bar_on(Far::Chuck, LONG, Vec::new());
    p.machine.holder_diameter = Some(23.0);
    let got = on(&p, 6.0);
    assert_eq!((got.never_cut, got.part, got.middle), (along(&[[0.0, 10.5], [139.5, LONG]]), one(16.5, 133.5), one(13.5, 136.5)));
    p.machine.axis.as_mut().unwrap().clearance = Some(3.5);
    let got = on(&p, 6.0);
    assert_eq!((got.never_cut, got.part), (along(&[[0.0, 12.0], [138.0, LONG]]), one(18.0, 132.0)));
    assert_eq!(clearances(&p, None).unwrap().middle, one(15.0, 135.0));
}

/// The ring that holds for every bit alone.
#[test]
fn with_no_bit_only_the_ring_of_every_bit_is_said() {
    for (far, to) in FARS.into_iter().zip([LONG, 140.0, 140.0]) {
        let got = clearances(&bar_on(far, LONG, Vec::new()), None).unwrap();
        assert_eq!((got.refused, got.middle, got.never_cut, got.part, got.no_part, got.depth), (None, one(10.0, to), Vec::new(), None, None, None));
    }
}

/// A bit that makes no such cut has its stretches never cut all the same.
#[test]
fn no_part_is_cut_round_with_a_drill() {
    let p = bar_on(Far::Chuck, LONG, Vec::new());
    for (kind, fits) in [(ToolKind::FlatEnd, true), (ToolKind::BallEnd, true), (ToolKind::VBit, true), (ToolKind::Drill, false), (ToolKind::ThreadMill, false), (ToolKind::CornerRound, false)] {
        let got = of(&p, Tool { kind, ..bit(&p, 6.0) });
        assert_eq!((got.part.is_some(), got.no_part.is_none()), (fits, fits), "{kind:?} {got:?}");
        assert_eq!(got.never_cut, along(&[[0.0, 7.0], [143.0, LONG]]), "{kind:?}");
    }
}

/// What a cut round the end of a part takes is a width of the bit beside it: the
/// check of a stretch near an end, by which a lathe profile and a parting off are
/// refused, lets it through where the part is said to fit, and refuses it 0.01
/// nearer either end that is held.
#[test]
fn a_part_at_the_ring_is_taken_and_one_nearer_is_refused() {
    for far in FARS {
        for (long, wide) in [(LONG, 6.0), (LONG, 3.175), (97.4567, 2.0), (120.03, 21.3)] {
            let p = bar_on(far, long, Vec::new());
            let tool = bit(&p, wide);
            let Along { from, to } = on(&p, wide).part.unwrap();
            let refused = |low: f64, high: f64| too_near_an_end(&p, &[&tool], [low, high], "The cut");
            let what = format!("{far:?} {long} {wide}");
            assert_eq!(refused(from - wide, to + wide), Vec::<String>::new(), "{what}");
            let near = refused(from - 0.01 - wide, to);
            assert!(near.len() == 1 && near[0].contains("too near the chuck's jaws"), "{what}: {near:?}");
            let near = refused(from, to + 0.01 + wide);
            match far {
                Far::Free => assert_eq!((near, to), (Vec::new(), (long * 1000.0).floor() / 1000.0), "{what}"),
                Far::Tailstock => assert!(near.len() == 1 && near[0].contains("too near the tailstock"), "{what}: {near:?}"),
                Far::Chuck => assert!(near.len() == 1 && near[0].contains("too near the second chuck's jaws"), "{what}: {near:?}"),
            }
        }
    }
}

/// What a contour leaves for its finishing pass is room it needs at the ends too:
/// the ring stands that much further in, where the file is made and none nearer.
#[test]
fn the_ring_leaves_room_for_the_finishing_allowance() {
    for allowance in [0.1, 0.35] {
        for far in FARS {
            let made = |from: f64, to: f64| {
                let mut p = bar_on(far, LONG, vec![part_from(from, to)]);
                p.setup.finish_allowance = allowance;
                (on(&p, 6.0).part.unwrap(), build(&p, "cut", Part::Pocket).map(|_| ()))
            };
            let (Along { from, to }, _) = made(40.0, 60.0);
            assert!((from - 13.0 - allowance).abs() < 1e-9 && (to - if far == Far::Free { LONG } else { 137.0 - allowance }).abs() < 1e-9, "{far:?} {from} {to}");
            assert_eq!(made(from, to).1, Ok(()), "{far:?} {allowance}");
            assert!(made(from - 0.01, to).1.is_err(), "{far:?} {allowance}");
            assert_eq!(made(from, to + 0.01).1.is_err(), far != Far::Free, "{far:?} {allowance}");
        }
    }
}

/// A mill that parts off in a step cuts a slot a quarter wider than itself at the
/// part's low end, held to the check that step is refused by; another bit does not.
#[test]
fn the_ring_leaves_room_for_the_slot_of_a_parting_off() {
    let mut p = bar_on(Far::Chuck, LONG, Vec::new());
    let mill = p.tools[0].clone();
    p.steps.push(step("off", Vec::new(), serde_json::from_value(serde_json::json!({ "type": "part_off", "model": 1, "toolId": mill.id })).unwrap()));
    let Along { from, to } = of(&p, mill.clone()).part.unwrap();
    assert_eq!((from, to), (14.5, 137.0));
    let refused = |low: f64| !too_near_an_end(&p, &[&mill], [low - crate::build::SLOT * 6.0, low], "The slot").is_empty();
    assert_eq!((refused(from), refused(from - 0.01)), (false, true));
    assert_eq!(of(&p, Tool { id: "other".into(), ..mill.clone() }).part, one(13.0, 137.0));
    // Of one at the far end it is there, and at the low end only where one is there too.
    let far = serde_json::json!({ "type": "part_off", "model": 1, "toolId": mill.id, "end": "far" });
    p.steps.push(step("far", Vec::new(), serde_json::from_value(far).unwrap()));
    assert_eq!(of(&p, mill.clone()).part, one(14.5, 135.5));
    p.steps.remove(p.steps.len() - 2);
    assert_eq!(of(&p, mill.clone()).part, one(13.0, 135.5));
    let refused = |high: f64| !too_near_an_end(&p, &[&mill], [high, high + crate::build::SLOT * 6.0], "The slot").is_empty();
    assert_eq!((refused(135.5), refused(135.51)), (false, true));
}

/// An outline that ends at `from` and `to` in straight ends and is no rectangle.
fn part_from(from: f64, to: f64) -> Vec<[f64; 2]> {
    vec![[from, 12.0], [to, 14.0], [to, 24.0], [from, 27.0]]
}

/// And by the file of a step that cuts round one.
#[test]
fn a_contour_round_a_part_at_the_ring_is_built_and_nearer_it_is_not() {
    for far in FARS {
        let Along { from, to } = on(&bar_on(far, LONG, Vec::new()), 6.0).part.unwrap();
        let made = |from: f64, to: f64| build(&bar_on(far, LONG, vec![part_from(from, to)]), "cut", Part::Pocket).map(|_| ());
        assert_eq!(made(from, to), Ok(()), "{far:?}");
        assert!(made(from - 0.01, to).unwrap_err()[0].contains("from the jaws' tips"), "{far:?}");
        assert_eq!(made(from, to + 0.01).is_err(), far != Far::Free, "{far:?}");
    }
}

/// The outermost cut there is, read from the stock it leaves: its edge lies where
/// what is never cut ends, and the bar beyond stands as it did.
#[test]
fn the_edge_of_the_outermost_cut_lies_where_nothing_is_cut_beyond() {
    for (far, ends) in FARS.into_iter().zip([[7.0, LONG], [7.0, 143.0], [7.0, 143.0]]) {
        for shape in [BarShape::Round, BarShape::Rectangular] {
            let got = on(&bar_on(far, LONG, Vec::new()), 6.0);
            let Along { from, to } = got.part.unwrap();
            let mut p = bar_on(far, LONG, vec![part_from(from, to)]);
            p.base.held.bar_mut().unwrap().shape = shape;
            // A turn that turns nothing, whose stock is the bar as it was.
            p.steps.insert(0, super::to("t", 0.0));
            let mut cache = Cache::default();
            let t = timeline_with(&p, &mut cache, None).unwrap();
            assert!(t.steps[1].errors.is_empty(), "{:?}", t.steps[1].errors);
            let [before, after] = [0, 1].map(|at| stock_after(&cache, &p, at).unwrap());
            let (map, cell) = (&after.map, after.map.cell);
            let mut cut = [f64::INFINITY, f64::NEG_INFINITY];
            for (iy, ix) in (0..map.ny).flat_map(|iy| (0..map.nx).map(move |ix| (iy, ix))) {
                if map.at(ix, iy) < before.map.at(ix, iy) {
                    let x = map.start[0] + ix as f64 * cell;
                    cut = [cut[0].min(x), cut[1].max(x + cell)];
                }
            }
            let what = format!("{far:?} {shape:?}: {cut:?}, a cell {cell}");
            assert!(cell < 0.5 && (cut[0] - ends[0]).abs() <= cell && (cut[1] - ends[1]).abs() <= cell, "{what}");
            let beyond = got.never_cut.iter().any(|never| never.from + cell < cut[1] && never.to - cell > cut[0]);
            assert!(!beyond, "{what}");
        }
    }
}

/// 12 mm of cutting edges in a bar 40 across, whose axis is 20 deep; and with
/// longer ones what stands over the bit bounds it, by the reach's own answer.
#[test]
fn how_deep_is_what_the_bit_cuts_everywhere_it_may_go() {
    let p = bar_on(Far::Chuck, LONG, Vec::new());
    let edges = |long: f64| Tool { flute_length: Some(long), ..bit(&p, 3.0) };
    assert_eq!(of(&p, edges(12.0)).depth, Some(Depth { cuts: 12.0, bound_by: BoundBy::CuttingLength }));
    assert_eq!(of(&p, edges(35.0)).depth, Some(Depth { cuts: 20.0, bound_by: BoundBy::Axis }));
}

/// The housing does not pass over the jaws as low as over the rest of the bar: the
/// depth is what every place takes, and a cut a little deeper is refused at one end
/// of where the bit may go, by building it.
#[test]
fn the_depth_is_the_least_the_steps_are_cut_to() {
    for (lies, degrees) in [(Lies::Flat, 0.0), (Lies::OnEdge, 90.0), (Lies::Round, 0.0)] {
        for far in FARS {
            let p = bar_of(lies, far, Some(HeldOn::Tip), 18.0);
            let asked = ReachAsk { angle: Angle::of(degrees).unwrap(), ..ask(p.tools[0].clone()) };
            let got = clearances(&p, Some(&asked)).unwrap();
            let (depth, middle) = (got.depth.unwrap(), got.middle.unwrap());
            let what = format!("{lies:?} {far:?} {got:?}");
            let least = reach(&p, &asked).unwrap().stretches.iter().filter_map(|one| one.cuts).fold(f64::INFINITY, f64::min);
            assert_eq!(depth.cuts, least, "{what}");
            let far_end = if far == Far::Free { middle.to - 5.0 } else { middle.to };
            let says = |deep: f64| [[middle.from, middle.from + 1.3], [far_end - 1.3, far_end]].map(|way| step_says(&cut(&p, lies, way, deep)));
            // Stretch by stretch: from where nothing is cut to where nothing is, with no gap,
            // and in the middle of each a cut as deep as is said is taken.
            let (first, last) = (got.depths[0].along, got.depths.last().unwrap().along);
            let held = |end: f64| got.never_cut.iter().any(|never| (never.from - end).abs() < 0.002 || (never.to - end).abs() < 0.002);
            assert!(held(first.from) && (held(last.to) || far == Far::Free && last.to == got.length.unwrap()), "{what}");
            assert!(got.depths.windows(2).all(|two| two[0].along.to == two[1].along.from && two[0].depth != two[1].depth), "{what}");
            for DeepAlong { along, depth } in got.depths.iter().filter(|one| one.along.to - one.along.from > 12.0 && one.depth.cuts > 0.1) {
                let mid = (along.from + along.to) / 2.0;
                assert_eq!(step_says(&cut(&p, lies, [mid - 0.65, mid + 0.65], depth.cuts - 0.05)), Vec::<String>::new(), "{what}");
            }
            if depth.cuts > 0.1 {
                assert_eq!(says(depth.cuts - 0.05).concat(), Vec::<String>::new(), "{what}");
                assert!(got.part.is_some(), "{what}");
            } else {
                assert!(got.part.is_none() == (depth.cuts == 0.0) && got.no_part.is_some() == (depth.cuts == 0.0), "{what}");
            }
            if depth.bound_by != BoundBy::Axis {
                assert!(!says(depth.cuts + 0.1).concat().is_empty(), "{what}");
            }
        }
    }
}

/// A bit too short for a thick bar cuts nothing of it, and no part is said to fit.
#[test]
fn a_bar_the_housing_cannot_pass_has_no_depth_and_no_part() {
    let p = bar_of(Lies::OnEdge, Far::Chuck, Some(HeldOn::Tip), 5.0);
    let asked = ReachAsk { angle: Angle::of(90.0).unwrap(), ..ask(p.tools[0].clone()) };
    let got = clearances(&p, Some(&asked)).unwrap();
    assert_eq!((got.depth.map(|depth| depth.cuts), got.part), (Some(0.0), None), "{got:?}");
    assert!(got.no_part.unwrap().ends_with("it does not reach the material everywhere along it."));
}

/// At a slant the ends are where they were, and the depth that of the side now up.
#[test]
fn turned_to_a_slant_the_ends_hold_and_the_depth_is_that_sides() {
    let p = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let at = |degrees: f64| clearances(&p, Some(&ReachAsk { angle: Angle::of(degrees).unwrap(), ..ask(p.tools[0].clone()) })).unwrap();
    let (flat, slant) = (at(0.0), at(37.0));
    assert_eq!((&flat.middle, &flat.never_cut, &flat.part), (&slant.middle, &slant.never_cut, &slant.part));
    // Half of 44.03 by 16.02 as it lies at 37, against half of the 16.02.
    let half = (44.03 * 37f64.to_radians().sin() + 16.02 * 37f64.to_radians().cos()) / 2.0;
    assert!((flat.depth.unwrap().cuts - 8.01).abs() < 1e-9, "{flat:?}");
    assert!((slant.depth.unwrap().cuts - half).abs() < 0.002, "{slant:?} {half}");
}

/// Two rings of 13 leave no part in 26 mm, and two of 10 no place for the bit in
/// less than 20: all of the bar is then never cut.
#[test]
fn a_bar_too_short_says_so() {
    let at = |far: Far, long: f64| on(&bar_on(far, long, Vec::new()), 6.0);
    assert_eq!(at(Far::Chuck, 26.02).part, one(13.0, 13.02));
    let got = at(Far::Chuck, 26.0);
    let why = |mm: f64| format!(" needs more than {mm} mm of it to cut round both ends of a part.");
    assert_eq!((got.part, got.never_cut.len()), (None, 2));
    assert!(got.no_part.clone().unwrap().ends_with(&why(26.0)), "{:?}", got.no_part);
    let got = at(Far::Tailstock, 19.99);
    assert_eq!((got.middle, got.part, got.never_cut), (None, None, along(&[[0.0, 19.99]])));
    assert!(got.no_part.unwrap().ends_with(&why(26.0)));
    // At a free end the bit goes past the bar and cuts what is past 7.
    let got = at(Far::Free, 8.0);
    assert_eq!((got.middle, got.part, got.never_cut), (None, None, along(&[[0.0, 7.0]])));
    assert!(got.no_part.unwrap().ends_with(&why(13.0)));
    assert_eq!(at(Far::Free, 5.0).never_cut, along(&[[0.0, 5.0]]));
}

/// Nothing is known of a bar that no step is cut on, whatever its page measures.
#[test]
fn a_bar_no_step_is_cut_on_has_no_stretch() {
    let p = bar_on(Far::Chuck, LONG, Vec::new());
    let mut other = p.clone();
    other.machine.axis.as_mut().unwrap().far_end = None;
    for (p, starts) in [(not_said_held(&p), "How long the bar is"), (other, "The bar was set up in a second chuck")] {
        for ask in [None, Some(ask(bit(&p, 6.0)))] {
            let got = clearances(&p, ask.as_ref()).unwrap();
            assert!(got.refused.unwrap().starts_with(starts));
            assert_eq!((got.length, got.middle, got.never_cut, got.part, got.no_part, got.depth), (None, None, Vec::new(), None, None, None));
        }
    }
    let mut bed = p.clone();
    bed.base.held = Held::Bed;
    assert_eq!(clearances(&bed, None), None);
    let mut none = p;
    none.design = None;
    assert_eq!(clearances(&none, None), None);
}
