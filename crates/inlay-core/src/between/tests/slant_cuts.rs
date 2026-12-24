//! What is said of a part in a list with a slant, and of which side and step:
//! a cut made at a slant that goes into it, one from a quarter angle, where it
//! lies, and a side whose step found the material gone. The bar is `slant`'s,
//! 60.04 long, 44.03 deep and 16.02 thick, or a round one.

use crate::axis::tests::no_walls::no_walls;
use super::slant::*;
use super::*;
use crate::against::{Found, Verdict};
use crate::axis::tests::round::{rect as corners, round_bar};
use crate::axis::tests::run::{BACK, DRAWN, FRONT, UNDER, WIDE};
use crate::axis::tests::slant::facing;
use crate::project::{Feature, FeatureKind};
use crate::timeline::tests::maps_of;
use crate::turn::tests::{contour, pocket};
use crate::views::tests::round::to;

/// The bar with a block `size` large in it, its middle at `middle` of the
/// drawing and its bottom `lift` up, and the maps the list wants.
fn block_at(mut p: Project, size: [f64; 3], turn: f64, middle: [f64; 2], lift: f64) -> (Project, Maps) {
    let by = askew(size, turn, lift);
    let at = [middle[0] - by.size[0] / 2.0, middle[1] - by.size[1] / 2.0];
    let design = p.design.as_mut().unwrap();
    design.layers = [None, Some(1)].map(|model| Layer { id: model.unwrap_or(0), name: "layer".into(), hidden: false, locked: model.is_some(), color: None, model }).into();
    design.models = vec![PlacedModel { at, ..by }];
    p.validate().unwrap();
    let block = plate(size[0], size[1], size[2]);
    let mut maps = maps_of(&p, &[(1, block.clone())]);
    give_edges(&mut maps, &p, &block, &p.design.as_ref().unwrap().models[0]);
    (p, maps)
}

fn side(t: &Timeline, number: usize) -> &SideCheck {
    &t.models[0].turned.sides[number - 1]
}

fn end_cut(t: &Timeline, number: usize) -> Option<Found> {
    side(t, number).end.unwrap().cut_into
}

#[track_caller]
fn is_at(found: Option<Found>, most: f64, middle: [f64; 2]) {
    let found = found.expect("said");
    assert!((found.most - most).abs() < 1e-3, "{found:?}");
    assert!((found.at[0] - middle[0]).abs() < 0.1 && (found.at[1] - middle[1]).abs() < 0.1, "{found:?} is not at {middle:?}");
}

/// Faced 2 deep a thousandth of a degree beside 90, and pocketed 1 deep at 90
/// where nothing is left to cut: that side took nothing of the part, and is
/// checked, with what stands over the part from there. Only the slant is named
/// as not checked; with no map for the edge both are.
#[test]
fn a_side_whose_step_found_the_material_gone_is_checked() {
    let _open = no_walls();
    let size = [9.0, 12.0, 4.0];
    for deep in [2.0, 5.0] {
        for back in [false, true] {
            let mut steps = vec![to("t", 90.001), facing("f", deep), to("t90", 90.0), pocket("back", BACK, 1.0)];
            if back {
                steps.extend([to("t0", 0.0), pocket("top", WIDE, 9.0)]);
            }
            // Its back 3 mm inside the bar's, its top 6.02 under the face.
            let (p, maps) = block_at(held_free(steps), size, 0.0, [44.0, DEEP - 3.0 - size[1] / 2.0], 6.0);
            let t = went(&p, &maps);
            let turned = &t.models[0].turned;
            assert_eq!((side(&t, 3).face, side(&t, 3).not_checked), (Some(Face::Back), false), "{deep} {back}");
            assert_eq!(turned.not_checked_on, [2], "{deep} {back}");
            assert!(turned.not_said.iter().all(|line| !line.starts_with(crate::between::end::NOT_CHECKED_ON_EDGE)), "{:?}", turned.not_said);
            assert_eq!(cut_into(&t, "back"), None);
            let end = side(&t, 3).end.unwrap();
            if deep < 3.0 {
                // 1 mm stands over it from the back, and nothing is cut into it
                // there; what was cut later at 0 is said at 0.
                assert_eq!(end.cut_into, None, "{back}");
                assert!((end.left.unwrap().most - 1.0).abs() < 0.2, "{end:?}");
            } else {
                // The slant's cut 2 into it is seen from there, on no step.
                assert!((end.cut_into.unwrap().most - 2.0).abs() < 0.2, "{end:?}");
            }
            if back {
                // 9 deep is 2.98 under its top, and where the slant's cut went
                // into it all of its height is gone.
                let (found, most) = (end_cut(&t, 4).unwrap(), if deep < 3.0 { 9.0 - (THICK - 10.0) } else { size[2] });
                assert!((found.most - most).abs() < 1e-3, "{deep}: {found:?}");
            }
            let own = maps_of(&p, &[(1, plate(size[0], size[1], size[2]))]);
            let t = went(&p, &own);
            assert!(side(&t, 3).not_checked && side(&t, 3).end.is_none());
            assert_eq!(t.models[0].turned.not_checked_on, [2, 3]);
        }
    }
}

/// On one cache and one store of maps a list with a turn to 90 and the same
/// with one to 90.001 come to what each does on its own.
#[test]
fn the_parts_of_a_list_changed_from_90_to_a_slant_are_checked_anew() {
    let _open = no_walls();
    let list = |degrees: f64| {
        let steps = vec![pocket("top", WIDE, 4.3), to("t", degrees), facing("f", 1.0), to("t270", 270.0), pocket("front", FRONT, 3.3), to("t0", 0.0), pocket("deep", WIDE, 6.0)];
        block_at(held_free(steps), [9.0, 7.0, 9.0], 0.0, [43.0, 31.0], THICK - 13.0)
    };
    let block = plate(9.0, 7.0, 9.0);
    let mut maps = Maps::default();
    for degrees in [90.0, 90.001] {
        let p = list(degrees).0;
        let placed = &p.design.as_ref().unwrap().models[0];
        let grid = crate::between::laying::Laying::of(&p).unwrap().first();
        maps.keep(ModelMap::new(&block, placed, grid, THICK).unwrap()).unwrap();
        give_edges(&mut maps, &p, &block, placed);
    }
    // Of each its own; the list to 90 cuts on two edges, the other on one.
    assert_eq!(maps.len(), 5);
    let mut cache = Cache::default();
    for _ in 0..2 {
        for degrees in [90.0, 90.001] {
            let (p, own) = list(degrees);
            let (on_one, alone) = (timeline_with(&p, &mut cache, Some(&maps)).unwrap(), went(&p, &own));
            assert_eq!(serde_json::to_string(&on_one.models).unwrap(), serde_json::to_string(&alone.models).unwrap(), "{degrees}");
            assert!(on_one.snapshots == alone.snapshots, "{degrees}");
            for (a, b) in on_one.steps.iter().zip(&alone.steps) {
                assert_eq!((serde_json::to_string(&a.against).unwrap(), &a.warnings, &a.errors), (serde_json::to_string(&b.against).unwrap(), &b.warnings, &b.errors));
            }
            let files = |t: &Timeline| t.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect::<Vec<_>>();
            assert_eq!(files(&on_one), files(&alone));
            assert_eq!(alone.models[0].turned.between_unsaid.is_some(), degrees != 90.0);
            is_at(cut_into(&alone, "deep"), 1.7, [43.0, 31.0]);
        }
    }
}

/// 0.075 into the part, less than the two cells of 0.05 from which material
/// left is said, above the slant and below it: said on the step, on its side and at
/// the end. As much left over it is not.
#[test]
fn a_cut_into_the_part_of_less_than_two_cells_is_said_in_a_list_with_a_slant() {
    let size = [9.0, 7.0, 9.0];
    for off in [0.075, -0.075] {
        for before in [true, false] {
            let cut = pocket("top", WIDE, 4.0 + off);
            let steps = if before { vec![cut, to("t30", 30.0), to("t0", 0.0)] } else { vec![to("t30", 30.0), to("t0", 0.0), cut] };
            let (p, maps) = with_part(size, 17.0, THICK - 4.0 - size[2], steps);
            let t = went(&p, &maps);
            assert!(2.0 * t.simulated_cell > 0.075 && t.smallest < 0.075);
            let said = [cut_into(&t, "top"), t.models[0].end.cut_into, end_cut(&t, 3)];
            for said in said {
                match said {
                    Some(found) if off > 0.0 => assert!((found.most - 0.075).abs() < 1e-3 && (found.area - 63.0).abs() < 6.0, "{found:?}"),
                    None if off < 0.0 => {}
                    other => panic!("{off} {before}: {other:?}"),
                }
            }
            assert_eq!(t.models[0].end.left, None);
        }
    }
}

/// Faced 8 deep at 30 into the block's top edge at the back. Its middle depth
/// is found where the plane `y sin 30 + z cos 30 = 9.944` from the axis crosses
/// the block's back, 17.985 off the middle: 1.1 over the axis, 3.9 under the
/// block's top. At the end 0 sees it, to two cells; the pockets cut at 0 after
/// it are told of what they took alone.
#[test]
fn a_cut_at_a_slant_into_the_part_is_said_at_the_end_and_on_no_other_step() {
    let _open = no_walls();
    let steps = vec![to("t30", 30.0), facing("f", 8.0), to("t0", 0.0), pocket("over", WIDE, 2.0), pocket("beside", DRAWN, 3.0), pocket("deep", WIDE, 3.5)];
    for n in [3, 5, 6] {
        let (p, maps) = block_at(held_free(steps[..n].to_vec()), [8.0, 8.0, 7.0], 0.0, [44.0, 36.0], 6.0);
        let t = went(&p, &maps);
        let part = &t.models[0];
        for found in [part.end.cut_into, end_cut(&t, 3)] {
            let found = found.unwrap();
            assert!(found.most > 3.65 && found.most < 3.9, "{found:?}");
            assert!(found.at[1] > 39.0 && found.at[1] < 40.0, "{found:?}");
        }
        // The slant's side is named, and its step was held against nothing.
        assert_eq!((part.turned.not_checked_on.as_slice(), side(&t, 2).not_checked), (&[2][..], true));
        assert!(side(&t, 2).end.is_none() && side(&t, 2).drawn.is_none() && t.steps[1].against.is_empty());
        assert!(part.turned.not_said.contains(&"What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: side 2.".to_string()));
        assert!(t.snapshots.last().unwrap().against.iter().any(|v| *v < -3.0), "the picture shows it");
        if n < 6 {
            // Over the block and beside it, neither took anything of it.
            assert!(t.steps[2..].iter().all(|went| went.against.iter().all(|a| a.cut_into.is_none())));
            assert!(part.drawn.is_none() && side(&t, 3).drawn.is_none());
        } else {
            // 3.5 deep is 0.48 under its top.
            let worst = part.drawn.as_ref().unwrap();
            assert!(worst.step_id == "deep" && (worst.found.most - 0.48).abs() < 1e-3, "{worst:?}");
            assert_eq!(cut_into(&t, "over"), None);
        }
    }
}

/// A block off the middle of the bar every way, cut 0.3 into from underneath
/// and from the front: each said where the block lies, from underneath in the
/// drawing's frame and from the front on that edge's page, whose Y is the
/// height as the bar first lay; as the list without its slant says it.
#[test]
fn a_cut_into_a_part_off_the_middle_is_said_where_it_is_from_each_side() {
    let _open = no_walls();
    let cases = [
        // Its bottom 4 up, its middle within the round pocket and off its middle.
        (180.0, pocket("cut", UNDER, 4.3), [4.0, 3.0, 6.0], 20.0, [44.7, 29.2], 4.0, [44.7, 29.2]),
        // Its front 3 in, 8 to 11 up.
        (270.0, pocket("cut", FRONT, 3.3), [4.0, 9.0, 3.0], 0.0, [11.0, 7.5], 8.0, [11.0, 9.5]),
    ];
    for (degrees, cut, size, turn, middle, lift, place) in cases {
        let list = |slant: bool, last: bool| {
            let mut steps = vec![to("t", degrees), cut.clone()];
            if slant {
                steps.splice(0..0, [to("t30", 30.0), facing("f", 0.5)]);
            }
            if last {
                steps.extend([to("t22", if slant { 22.5 } else { 180.0 - degrees % 180.0 }), to("t0", 0.0)]);
            }
            let (p, maps) = block_at(held_free(steps), size, turn, middle, lift);
            went(&p, &maps)
        };
        for last in [false, true] {
            let (slant, quarter) = (list(true, last), list(false, last));
            for (t, on) in [(&slant, 3), (&quarter, 2)] {
                is_at(cut_into(t, "cut"), 0.3, place);
                let said = &side(t, on).drawn.as_ref().unwrap().found;
                is_at(Some(*said), 0.3, place);
                is_at(end_cut(t, on), 0.3, place);
            }
            let [a, b] = [&slant, &quarter].map(|t| cut_into(t, "cut").unwrap().area);
            assert!((a - b).abs() < 1.0, "{a} and {b}");
        }
    }
}

/// A round bar with a slant in its list, a block off its middle: 0.3 into it
/// from 0, from 180 and from 90, and to its faces.
#[test]
fn a_part_in_a_round_bar_is_checked_at_the_quarter_angles_of_a_list_with_a_slant() {
    let _open = no_walls();
    let across = 24.13;
    let r = across / 2.0;
    let size = [12.0, 6.0, 6.0];
    // The block's middle 2 behind the axis and 1 over it.
    let (middle, lift) = ([30.0, r + 2.0], r - 2.0);
    for past in [0.3, 0.0] {
        for (degrees, cut, on) in [
            (0.0, pocket("cut", 0, r - 4.0 + past), middle),
            (180.0, pocket("cut", 0, r - 2.0 + past), middle),
            // On the back's page Y runs down from the crown first up.
            (90.0, facing("cut", r - 5.0 + past), [30.0, r - 1.0]),
        ] {
            let mut p = round_bar(across, vec![corners([22.0, r - 3.0, 38.0, r + 7.0])], vec![to("t30", 30.0), facing("f", 1.0), to("t", degrees), cut]);
            p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
            let axis = p.machine.axis.as_mut().unwrap();
            (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
            let (p, maps) = block_at(p, size, 0.0, middle, lift);
            let t = went(&p, &maps);
            assert_eq!(t.models[0].turned.not_checked_on, [2], "{degrees}");
            let found = [cut_into(&t, "cut"), end_cut(&t, 3)];
            if past > 0.0 {
                found.into_iter().for_each(|found| is_at(found, past, on));
            } else {
                assert_eq!(found, [None; 2], "{degrees}");
                assert_eq!(side(&t, 3).end.unwrap().left, None, "{degrees}");
            }
        }
    }
}

/// The outline of a block, or a window through it, cut to `skin` above the
/// bar's bottom at 0, in a list that turns to `slant` and back: as it is judged.
/// The block stands askew on the bar's bottom.
fn wall_judged(kind: FeatureKind, skin: f64, slant: f64) -> crate::against::Judged {
    let (size, window, turn) = ([20.0, 17.0, 9.0], [9.0, 8.0], 20.0);
    let [w, h] = if kind == FeatureKind::Outline { [size[0], size[1]] } else { window };
    // Turned about the block's middle.
    let (sin, cos) = f64::to_radians(turn).sin_cos();
    let outer = [[-w, -h], [w, -h], [w, h], [-w, h]].map(|[x, y]| [43.0 + (x * cos - y * sin) / 2.0, 31.0 + (x * sin + y * cos) / 2.0]);
    let mut cut = if kind == FeatureKind::Outline { contour("cut", 9, Vec::new()) } else { pocket("cut", 9, THICK - skin) };
    if let Task::Contour { depth, .. } = &mut cut.task {
        *depth = (skin > 0.0).then_some(THICK - skin);
    }
    let mut p = held_free(vec![to("t", slant), to("t0", 0.0)]);
    p.steps.insert(0, cut);
    let design = p.design.as_mut().unwrap();
    design.models = vec![askew(size, turn, 0.0)];
    let feature = Feature { model: 1, key: "wall".into(), kind, top: None, floor: 0.0, open: None, hole: None, edge: None, lost: false, areas: Vec::new() };
    design.regions.push(DesignRegion { feature: Some(feature), outer: outer.to_vec(), ..shape(9, [0.0, 0.0, 1.0, 1.0]) });
    p.validate().unwrap();
    let [x, y] = [(size[0] - window[0]) / 2.0, (size[1] - window[1]) / 2.0];
    let maps = maps_of(&p, &[(1, plate_with_window(size[0], size[1], size[2], [x, y, x + window[0], y + window[1]]))]);
    let t = went(&p, &maps);
    if skin > 0.0 {
        assert!(skin < 2.0 * t.simulated_cell + 1e-4 && skin > t.smallest, "{} {}", t.simulated_cell, t.smallest);
    }
    let [one] = t.models[0].shapes.as_slice() else { panic!("{:?}", t.models[0].shapes) };
    one.clone()
}

/// A skin of no more than the two cells material left is said from holds the
/// part all round, and nothing else says so in a list with a slant.
#[test]
fn an_outline_left_with_a_skin_is_not_judged_cut_in_a_list_with_a_slant() {
    for slant in [30.0, 180.0] {
        assert_eq!(wall_judged(FeatureKind::Outline, 0.0, slant).verdict, Verdict::Cut, "{slant}");
        for skin in [0.075, 0.1] {
            let held = wall_judged(FeatureKind::Outline, skin, slant);
            assert_eq!(held.verdict, Verdict::NotCut, "{slant} {skin}: {held:?}");
            assert!(!held.wall.unwrap().at.is_empty(), "{slant} {skin}");
        }
    }
}

#[test]
fn a_way_through_left_with_a_skin_is_not_judged_open_in_a_list_with_a_slant() {
    for slant in [30.0, 180.0] {
        assert_eq!(wall_judged(FeatureKind::Area, 0.0, slant).verdict, Verdict::Cut, "{slant}");
        for skin in [0.075, 0.1] {
            let held = wall_judged(FeatureKind::Area, skin, slant);
            assert_eq!(held.verdict, Verdict::NotCut, "{slant} {skin}: {held:?}");
        }
    }
}

/// An area's floor is judged from the smallest difference, as in a list of
/// quarter angles alone. Up to two cells over it the end says nothing left,
/// where the shape is not judged cut: that is known, and the safe side.
#[test]
fn a_floor_left_a_cell_high_is_judged_as_in_a_list_of_quarter_angles() {
    let size = [9.0, 7.0, 9.0];
    let judged = |short: f64, slant: f64| {
        let steps = vec![pocket("top", WIDE, 4.0 - short), to("t", slant), to("t0", 0.0)];
        let (mut p, maps) = with_part(size, 0.0, THICK - 4.0 - size[2], steps);
        let design = p.design.as_mut().unwrap();
        let feature = Feature { model: 1, key: "top".into(), kind: FeatureKind::Area, top: None, floor: THICK - 4.0, open: None, hole: None, edge: None, lost: false, areas: Vec::new() };
        design.regions.push(DesignRegion { feature: Some(feature), ..shape(9, [38.5, 27.5, 47.5, 34.5]) });
        p.validate().unwrap();
        let t = went(&p, &maps);
        let [one] = t.models[0].shapes.as_slice() else { panic!("{:?}", t.models[0].shapes) };
        (one.verdict, t.models[0].end.left.is_some())
    };
    for (short, verdict, left, left_at_quarters) in [
        (0.0, Verdict::Cut, false, false),
        (0.05, Verdict::InPart, false, true),
        (0.075, Verdict::InPart, false, true),
        (0.125, Verdict::InPart, true, true),
    ] {
        assert_eq!(judged(short, 30.0), (verdict, left), "{short}");
        assert_eq!(judged(short, 180.0), (verdict, left_at_quarters), "{short}");
    }
}
