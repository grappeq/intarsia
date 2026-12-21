//! The end of a list that cut on an edge (`between::end`): each edge a step
//! cut on is read as it stood when it was last up, against the part's map
//! for a lie with that edge up a step cut on, and is never silent. And the
//! picture of the stock seen from an edge, and a map for an edge on another
//! grid. The plate and the block of [`super::through_a_list`].

use super::through_a_list::{cuts, drilling, placing, plate, taken, taken_on_edges, turn, ACROSS, AT, LIFT, OFF, OVER, UP, WHOLE};
use crate::against::{Grid, Maps, ModelMap};
use crate::between::end::{NOT_CHECKED_ON_EDGE, NOT_SAID_AFTER_EDGE};
use crate::between::SideCheck;
use crate::parts::Parts;
use crate::project::{PlacedModel, Project};
use crate::timeline::{timeline_given, Timeline};
use crate::turn::tests::edges::{block, HOLE};
use crate::turn::{Axis, Face};

/// Where the material is spun on the bed with the front edge up, and where
/// nothing is cut after: spun before the drilling and back after it, then
/// laid down; or spun after the drilling, then laid down.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Spin {
    BackAfter,
    After,
}

/// The front edge up, the hole drilled `past` mm past its floor, spun as
/// `spin` says, laid down: the last stretch with the front edge up cuts
/// nothing.
fn spun(size: [f64; 3], spin: Spin, past: f64) -> (Project, PlacedModel) {
    let placed = placing(AT, LIFT);
    let mut p = plate(size, &placed, &[Face::Front], OVER, Vec::new());
    let drill = drilling(&p, Some(HOLE[3] + past));
    p.steps = match spin {
        Spin::BackAfter => vec![turn("up", Axis::X, 270), turn("spin", Axis::Z, 90), drill, turn("back", Axis::Z, 270), turn("down", Axis::X, 90)],
        Spin::After => vec![turn("up", Axis::X, 270), drill, turn("spin", Axis::Z, 90), turn("down", Axis::Y, 90)],
    };
    p.validate().unwrap();
    let lies = crate::turn::lies(&p);
    assert!(matches!(lies.last().unwrap().up(), Face::Top | Face::Bottom), "{spin:?}: laid down");
    (p, placed)
}

/// The side the end of face `face` is said on: the last of that face.
fn last_of(t: &Timeline, face: Face) -> SideCheck {
    t.models[0].turned.sides.iter().filter(|s| s.face == face).last().cloned().unwrap_or_else(|| panic!("no side of {face:?}"))
}

/// A hole drilled 0.3 too deep into the front edge, the material spun on
/// the bed with that edge up and nothing cut after it there: the end of the
/// list says the cut on the last side of the front edge, about 0.3 deep at
/// the hole on the front edge's page, read against the map of the lie the
/// drilling cut in. Drilled to its depth, the end says no cut. Without the
/// part's map for that lie, the side cut on is named as not checked. If this
/// fails, the end of the list goes silent for the front edge.
fn the_end_reads_the_lie_cut_in(size: [f64; 3], spin: Spin) {
    for past in [0.3, 0.0] {
        let why = format!("{size:?} {spin:?} {past}");
        let (p, placed) = spun(size, spin, past);
        let t = taken_on_edges(&p, &placed);
        for went in &t.steps {
            assert!(went.errors.is_empty(), "{why}: {}: {:?}", went.step_id, went.errors);
        }
        let turned = &t.models[0].turned;
        assert!(turned.not_checked_on.is_empty() && turned.sides.iter().all(|s| !s.not_checked), "{why}: {:?}", turned.not_checked_on);
        assert_eq!(turned.not_said, [NOT_SAID_AFTER_EDGE.to_string()], "{why}");
        let front = last_of(&t, Face::Front);
        let end = front.end.unwrap_or_else(|| panic!("{why}: the end says nothing of the front edge, side {}", front.side));
        let places = front.places.clone().unwrap_or_else(|| panic!("{why}: no places of the front edge"));
        let cell = Grid::of(&p).unwrap().cell;
        assert!(places.largest.iter().all(|place| place.most > cell), "{why}: {places:?}");
        if past == 0.0 {
            assert!(end.cut_into.is_none(), "{why}: {end:?}");
            continue;
        }
        let held = end.cut_into.unwrap_or_else(|| panic!("{why}: the end does not hold the cut"));
        assert!(held.most > 0.2 && held.most < 0.31, "{why}: {held:?}");
        assert!((held.at[0] - ACROSS).abs() < 1.0 && (held.at[1] - UP).abs() < 1.0, "{why}: {held:?} is not at {ACROSS}, {UP} on the front edge's page");
        // Without the part's map for the lie the drilling cut in: named.
        let (plain, _) = taken(&p, &placed, true);
        let cut_on = t.steps.iter().position(|s| s.step_id == "drill").map(|i| crate::turn::side_numbers(&p)[i]).unwrap();
        let turned = &plain.models[0].turned;
        assert_eq!(turned.not_checked_on, [cut_on], "{why}");
        assert_eq!(turned.not_said.first(), Some(&format!("{NOT_CHECKED_ON_EDGE}: side {cut_on}.")), "{why}");
    }
}

#[test]
fn the_end_reads_the_lie_cut_in_spun_back_whole_cells() {
    the_end_reads_the_lie_cut_in(WHOLE, Spin::BackAfter);
}

#[test]
fn the_end_reads_the_lie_cut_in_spun_back_off_whole_cells() {
    the_end_reads_the_lie_cut_in(OFF, Spin::BackAfter);
}

#[test]
fn the_end_reads_the_lie_cut_in_spun_after_whole_cells() {
    the_end_reads_the_lie_cut_in(WHOLE, Spin::After);
}

#[test]
fn the_end_reads_the_lie_cut_in_spun_after_off_whole_cells() {
    the_end_reads_the_lie_cut_in(OFF, Spin::After);
}

/// The front edge up and the hole drilled to its depth, laid down, turned
/// over, and a drawn pocket from underneath `depth` deep over the hole's
/// run, open at the front edge, into the block lifted 1.5 where deeper than
/// that. The pocket's own step and the end of its side say what it took of
/// the part; the front edge's end says nothing cut: it is read as it stood
/// when it was last up. If this fails, a cut from underneath is said as a
/// cut 12 mm into the part on the front edge, its depth counted along the
/// edge's direction.
fn a_cut_from_underneath_is_not_the_edges(size: [f64; 3]) {
    for depth in [2.0, 3.0, 1.5] {
        let why = format!("{size:?} {depth}");
        let placed = placing(AT, LIFT);
        let mut p = plate(size, &placed, &[Face::Front], OVER, Vec::new());
        p.steps = vec![
            turn("up", Axis::X, 270),
            drilling(&p, None),
            turn("down", Axis::X, 90),
            turn("over", Axis::Y, 180),
            crate::turn::tests::pocket("under", 0, depth),
        ];
        let t = taken_on_edges(&p, &placed);
        for went in &t.steps {
            assert!(went.errors.is_empty(), "{why}: {}: {:?}", went.step_id, went.errors);
        }
        let into = depth - LIFT;
        let under = t.steps.iter().find(|s| s.step_id == "under").unwrap();
        let said = under.against.first().and_then(|a| a.cut_into);
        let bottom = last_of(&t, Face::Bottom).end.expect("the end of the face underneath");
        if into > 0.05 {
            let cut = said.unwrap_or_else(|| panic!("{why}: the pocket's cut into the part is not said"));
            assert!((cut.most - into).abs() < 0.06, "{why}: {cut:?}");
            let held = bottom.cut_into.unwrap_or_else(|| panic!("{why}: the end of the face underneath holds no cut"));
            assert!((held.most - into).abs() < 0.06, "{why}: {held:?}");
        } else {
            assert!(said.is_none() && bottom.cut_into.is_none(), "{why}: {said:?} {bottom:?}");
        }
        let front = last_of(&t, Face::Front);
        let end = front.end.unwrap_or_else(|| panic!("{why}: no end of the front edge"));
        assert!(end.cut_into.is_none(), "{why}: the front edge says {:?}", end.cut_into);
        assert!(front.tied.is_none() && front.drawn.is_none(), "{why}: {front:?}");
    }
}

#[test]
fn a_cut_from_underneath_is_not_the_edges_whole_cells() {
    a_cut_from_underneath_is_not_the_edges(WHOLE);
}

#[test]
fn a_cut_from_underneath_is_not_the_edges_off_whole_cells() {
    a_cut_from_underneath_is_not_the_edges(OFF);
}

/// The design's named limit, pinned: a cut from underneath 0.5 into the
/// part made before the front edge comes up is taken into the front edge's
/// view at the turn, and so is said from the front edge too, at the end of
/// its side, its depth counted along the edge's direction, from the front
/// face to where the pocket ends, 12 in: not 0.5. The drilling there, to its
/// depth, is told nothing of it, since it took nothing of the part. The
/// pocket's own step says 0.5.
#[test]
fn a_cut_from_underneath_before_the_edge_is_said_from_the_edge_too_the_named_limit() {
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    p.steps = vec![
        turn("over", Axis::Y, 180),
        crate::turn::tests::pocket("under", 0, 2.0),
        turn("back", Axis::Y, 180),
        turn("up", Axis::X, 270),
        drilling(&p, None),
        turn("down", Axis::X, 90),
    ];
    let t = taken_on_edges(&p, &placed);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
    }
    let under = t.steps.iter().find(|s| s.step_id == "under").unwrap();
    let cut = under.against[0].cut_into.expect("the pocket's cut into the part");
    assert!((cut.most - 0.5).abs() < 0.06, "{cut:?}");
    let drilled = t.steps.iter().find(|s| s.step_id == "drill").unwrap();
    assert!(drilled.against[0].cut_into.is_none(), "{:?}", drilled.against[0]);
    let front = last_of(&t, Face::Front);
    assert!(front.tied.is_none(), "{front:?}");
    let held = front.end.and_then(|end| end.cut_into).expect("the limit: said from the front edge too");
    assert!((held.most - 12.0).abs() < 0.1, "{held:?}");
    assert!((held.at[0] - ACROSS).abs() < 6.5 && held.at[1] > LIFT - 0.1 && held.at[1] < 2.0 + 0.1, "{held:?}");
}

/// The front edge up, the hole drilled with an end mill as wide as it,
/// stopped 0.03 above its floor, the smallest difference said 0.01: the
/// floor left, less than a cell, is neither said nor shown seen from the
/// edge, in any picture of the stock with the edge up, while a cut is still
/// shown. If this fails, the picture shows material along the walls that
/// the words do not say.
#[test]
fn the_picture_from_an_edge_shows_no_material_the_words_do_not_say() {
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    p.check.smallest = 0.01;
    let mill = p.tools.iter().find(|t| t.id == "t-endmill").unwrap().clone();
    p.tools.push(crate::tools::Tool { id: "t-mill5".into(), diameter: 5.0, name: "Ø5 End mill".into(), ..mill });
    let mut drill = drilling(&p, Some(HOLE[3] - 0.03));
    if let crate::project::Task::Drill { tool_id, .. } = &mut drill.task {
        *tool_id = Some("t-mill5".into());
    }
    p.steps = vec![turn("up", Axis::X, 270), drill];
    let t = taken_on_edges(&p, &placed);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
    }
    let deepest = cuts(&t, "drill").iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
    assert!((deepest + HOLE[3] - 0.03).abs() < 1e-3, "{deepest}");
    let cell = Grid::of(&p).unwrap().cell as f32;
    let least = crate::between::edge_maps::least_said_on_edge(p.check.smallest, f64::from(cell)) as f32;
    for at in [1, 2] {
        let shot = &t.snapshots[at];
        let shown: Vec<f32> = shot.against.iter().copied().filter(|v| *v > 0.0).collect();
        assert!(shown.iter().all(|&v| v >= least - 1e-6), "at {at}: material shown of {:?}", shown.iter().copied().filter(|&v| v < least).fold(f32::NAN, f32::min));
    }
    let end = last_of(&t, Face::Front).end.expect("the end of the front edge");
    for left in [end.left, end.left_sloped].into_iter().flatten() {
        assert!(left.most > f64::from(cell), "{left:?}");
    }
}

/// The part's map for the front edge up given on another grid than the
/// material's as it lies: the part is named as not checked on side 2, in
/// words, and nothing is read cell for cell against it. If this fails, the
/// check reads a map against a stock it does not fit, or goes silent.
#[test]
fn a_map_for_an_edge_on_another_grid_names_the_side_as_not_checked() {
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    p.steps = vec![turn("up", Axis::X, 270), drilling(&p, Some(HOLE[3] + 0.3)), turn("down", Axis::X, 90)];
    let grid = Grid::of(&p).unwrap();
    let size = crate::views::size_of(&p);
    let front = crate::between::edge_maps::edge_lies(&p)[0];
    let lying = grid.as_lying(front, size);
    let wrong = Grid { nx: lying.nx + 1, ..lying };
    let rotation = front.rotation().map(|row| row.map(f64::from));
    let key = crate::between::edge_maps::edge_key(&placed, grid, size, front);
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&block(), &placed, grid, p.base.thickness).unwrap()).unwrap();
    maps.keep(crate::between::edge_maps::turned_map(&placed.place(&block()), rotation, size, wrong, front.size(size)[2], key)).unwrap();
    let parts = Parts::none().with(1, std::rc::Rc::new(crate::parts::placed(&block(), &placed)));
    let t = timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &parts).unwrap();
    let turned = &t.models[0].turned;
    assert_eq!(turned.not_checked_on, [2]);
    assert_eq!(turned.not_said.first(), Some(&format!("{NOT_CHECKED_ON_EDGE}: side 2.")));
    assert!(t.steps[1].against.is_empty(), "{:?}", t.steps[1].against);
}
