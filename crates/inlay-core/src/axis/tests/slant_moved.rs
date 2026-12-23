//! A part moved, turned or stood on another side, or the bar given another
//! size, after the part's shapes of a slant were found: nothing is cut at the
//! old place, and with the shapes written anew the hole is cut at the new. The
//! part, the bar and the hand-worked places are `slant_tied`'s.

use super::slant_tied::{clearing, cut_at, drilling, drills, held, hole, made, tied, with, Way, FLOOR, PLAIN, ROUND};
use super::*;
use crate::build::{build, Part};
use crate::holes::Placing;
use crate::project::{PlacedModel, Up};
use crate::turn::tests::flat::{turn_to, BAR};

/// The steps that are cut there: the hole drilled, the hole pocketed and the
/// flat cleared.
fn steps(p: &Project) -> [Step; 3] {
    [drilling(p), tied(pocket("p", hole(p), 1.0)), clearing(p)]
}

fn stale(degrees: f64) -> String {
    format!("The shapes of \"flat.step\" seen with the bar turned to {degrees}° are not where the part is now: the part or the bar has changed since. Write the part's shapes anew.")
}

fn outside(degrees: f64) -> String {
    format!("\"flat.step\" does not stand inside the bar: it has no shapes seen with the bar turned to {degrees}°. Place it inside the bar.")
}

fn part(p: &mut Project) -> &mut PlacedModel {
    &mut p.design.as_mut().unwrap().models[0]
}

/// Every step on the shapes of `p` as they were found says `why`, and gives no
/// file, once `changed`.
fn refused(p: &Project, degrees: f64, changed: &dyn Fn(&mut Project), why: &str, what: &str) {
    for cut in steps(p) {
        let id = cut.id.clone();
        let mut p = with(p, vec![turn_to("t", degrees), cut]);
        changed(&mut p);
        assert_eq!(build(&p, &id, Part::Pocket).unwrap_err(), [why], "{what} {id}");
    }
}

/// The shapes written anew: the hole is drilled where the hand has it.
fn anew(way: Way, size: [f64; 3], what: &str) {
    let mut p = held(way, size);
    let mill = p.tools.iter_mut().find(|t| t.id == "t-5").unwrap();
    (mill.flute_length, mill.length) = (Some(65.0), Some(90.0));
    let p = with(&p, vec![turn_to("t", way.degrees), drilling(&p)]);
    drills(&cut_at(&made(&p, "drill").gcode, way.degrees), way.in_the_file(FLOOR, size), what);
}

/// The placings moved from: as it is; turned by 23 in its place; at 300 on
/// another side of its file; in the round bar.
fn from() -> [(Way, [f64; 3]); 4] {
    [
        (PLAIN, BAR),
        (Way { turn: 23.0, at: [18.0, 1.0], ..PLAIN }, BAR),
        (Way { degrees: 300.0, up: Up::MinusX, at: [21.0, 10.0], ..PLAIN }, BAR),
        (Way { lift: 13.0, ..PLAIN }, ROUND),
    ]
}

/// Moved along, across and up, each alone and together, either way.
fn moved_by(by: f64) {
    for (way, size) in from() {
        let p = held(way, size);
        for sign in [1.0, -1.0] {
            for on in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, -1.0]] {
                let [x, y, z] = on.map(|v| v * sign * by);
                let what = format!("{way:?} {x} {y} {z}");
                let to = Way { at: [way.at[0] + x, way.at[1] + y], lift: way.lift + z, ..way };
                let change = |p: &mut Project| (part(p).at, part(p).lift) = (to.at, to.lift);
                refused(&p, way.degrees, &change, &stale(way.degrees), &what);
                if sign > 0.0 {
                    anew(to, size, &what);
                }
            }
        }
    }
}

#[test]
fn a_part_moved_by_a_twentieth_is_not_cut_where_it_was() {
    moved_by(0.05);
}

#[test]
fn a_part_moved_by_half_a_millimetre_is_not_cut_where_it_was() {
    moved_by(0.5);
}

#[test]
fn a_part_moved_by_1_is_not_cut_where_it_was() {
    moved_by(1.0);
}

#[test]
fn a_part_moved_by_2_is_not_cut_where_it_was() {
    moved_by(2.0);
}

#[test]
fn a_part_moved_by_4_is_not_cut_where_it_was() {
    moved_by(4.0);
}

/// The moves the hole was seen drilled through the part after, and beside its
/// place.
#[test]
fn the_moves_that_were_cut_at_the_old_place_are_refused() {
    let p = held(PLAIN, BAR);
    for (y, z) in [(3.9, 6.75), (5.0, 0.0), (-5.0, 0.0), (0.0, 7.3), (0.0, -5.0)] {
        refused(&p, 30.0, &|p| { part(p).at[1] += y; part(p).lift += z }, &stale(30.0), &format!("{y} {z}"));
    }
    let turned = held(Way { turn: 23.0, at: [18.0, 1.0], ..PLAIN }, BAR);
    for x in [-7.4, -0.05, 0.05, 7.4] {
        refused(&turned, 30.0, &|p| part(p).at[0] += x, &stale(30.0), &format!("{x}"));
    }
}

/// Turned in its place, about its box's middle, its corner or the hole's own
/// floor, which then stays where it was with the hole leaning another way; and
/// stood on another side.
#[test]
fn a_part_turned_or_stood_otherwise_is_not_cut_where_it_was() {
    let (file, placed) = PLAIN.part();
    let sized = |to: PlacedModel| crate::parts::sized(&file.0, &to);
    // The hole's floor in the part's file: turned back by hand, at its centre.
    let floor = {
        let (s, c) = 30f64.to_radians().sin_cos();
        let [x, y, z] = FLOOR;
        [x, c * y + s * z, c * z - s * y]
    };
    let at = |placed: &PlacedModel| Placing::of(placed, &file.0).unwrap().point(floor);
    // The bar as thick and as deep as leaves the part in it.
    let wide = [120.0, 80.0, 45.0];
    let way = Way { at: [30.0, 28.0], lift: 2.0, ..PLAIN };
    let p = held(way, wide);
    let was = PlacedModel { at: way.at, lift: way.lift, ..placed };
    for turn in [0.01, 1.0, -1.0, 5.0, 90.0, 180.0] {
        let turned = sized(PlacedModel { turn, ..was.clone() });
        refused(&p, 30.0, &|p| *part(p) = turned.clone(), &stale(30.0), &format!("turned by {turn}"));
        let (a, b) = (at(&was), at(&turned));
        let about = PlacedModel { at: [turned.at[0] + a[0] - b[0], turned.at[1] + a[1] - b[1]], ..turned };
        assert!((0..3).all(|k| (at(&about)[k] - a[k]).abs() < 1e-9));
        refused(&p, 30.0, &|p| *part(p) = about.clone(), &stale(30.0), &format!("turned by {turn} about the hole"));
    }
    for up in Up::ALL.into_iter().filter(|up| *up != Up::PlusZ) {
        let stood = sized(PlacedModel { up, ..was.clone() });
        refused(&p, 30.0, &|p| *part(p) = stood.clone(), &stale(30.0), &format!("{up:?}"));
        let (a, b) = (at(&was), at(&stood));
        let about = PlacedModel { at: [stood.at[0] + a[0] - b[0], stood.at[1] + a[1] - b[1]], lift: stood.lift + a[2] - b[2], ..stood };
        let out = about.lift + about.size[2] > 45.0;
        refused(&p, 30.0, &|p| *part(p) = about.clone(), &if out { outside(30.0) } else { stale(30.0) }, &format!("{up:?} about the hole"));
    }
    // Turned, and written anew: a hole of its own file seen from there.
    anew(Way { turn: 1.0, ..way }, wide, "turned by 1");
    anew(Way { turn: 180.0, ..way }, wide, "turned by 180");
    anew(Way { up: Up::MinusZ, ..way }, wide, "upside down");
}

/// The bar made thicker or thinner, deeper or narrower, the part placed as it
/// was.
///
/// By hand: a point y across and z up of a bar h deep and t thick lies, turned
/// by a, at y cos a - z sin a across and y sin a + z cos a up from the corner
/// of the bar that is nearest the page's own edge, on each. Which corner that
/// is hangs on the quarter. From 0 to 90 it is the bar's front top corner
/// across, t sin a behind, and its front bottom one up: a thicker bar moves the
/// page and a deeper one does not. From 270 to 360 it is the other way about,
/// and between 90 and 270 both do. Where the page does not move, every shape
/// is where the part has it still: the file is the one the shapes written anew
/// give, at the place the hand has, and nothing is refused.
fn bar_changed(degrees: f64, thick_moves: bool, deep_moves: bool) {
    let way = Way { degrees, ..PLAIN };
    let p = held(way, BAR);
    for by in [0.1, -0.1, 1.0, -1.0, 4.0, -4.0] {
        for (deep, thick, moves) in [(0.0, by, thick_moves), (by, 0.0, deep_moves), (by, by, true)] {
            let what = format!("{degrees}: {deep} deeper, {thick} thicker");
            let size = [BAR[0], BAR[1] + deep, BAR[2] + thick];
            let change = |p: &mut Project| {
                p.design.as_mut().unwrap().height = size[1];
                p.base.thickness = size[2];
            };
            if moves {
                refused(&p, degrees, &change, &stale(degrees), &what);
            } else {
                let mut p = with(&p, vec![turn_to("t", degrees), drilling(&p)]);
                change(&mut p);
                drills(&cut_at(&made(&p, "drill").gcode, degrees), way.in_the_file(FLOOR, size), &what);
            }
            anew(way, size, &what);
        }
    }
}

#[test]
fn a_bar_of_another_size_at_30_is_not_cut_at_the_old_place() {
    bar_changed(30.0, true, false);
}

#[test]
fn a_bar_of_another_size_at_120_is_not_cut_at_the_old_place() {
    bar_changed(120.0, true, true);
}

#[test]
fn a_bar_of_another_size_at_210_is_not_cut_at_the_old_place() {
    bar_changed(210.0, true, true);
}

#[test]
fn a_bar_of_another_size_at_300_is_not_cut_at_the_old_place() {
    bar_changed(300.0, false, true);
}

/// A rectangular bar made round, and a round one of another size or made
/// rectangular; a bar made narrower than the part or thinner than it.
#[test]
fn a_bar_of_another_shape_is_not_cut_at_the_old_place() {
    let round = |shape: BarShape, across: f64| {
        move |p: &mut Project| {
            p.base.held.bar_mut().unwrap().shape = shape;
            p.design.as_mut().unwrap().height = across;
            p.base.thickness = across;
        }
    };
    let p = held(PLAIN, BAR);
    for across in [30.0, 44.0] {
        refused(&p, 30.0, &round(BarShape::Round, across), &stale(30.0), "made round");
    }
    let square = held(Way { lift: 13.0, ..PLAIN }, [120.0, 44.0, 44.0 + 1e-9]);
    refused(&square, 30.0, &round(BarShape::Round, 44.0), &stale(30.0), "a square one made round");
    let p = held(Way { lift: 13.0, ..PLAIN }, ROUND);
    for across in [43.9, 44.1, 46.0] {
        refused(&p, 30.0, &round(BarShape::Round, across), &stale(30.0), "another round one");
    }
    refused(&p, 30.0, &round(BarShape::Rectangular, 44.0), &stale(30.0), "made rectangular");
    // The part reaches from 9 to 29.6 across and from 5 to 22.7 up.
    let p = held(PLAIN, BAR);
    refused(&p, 30.0, &|p| p.design.as_mut().unwrap().height = 29.0, &outside(30.0), "narrower than the part");
    refused(&p, 30.0, &|p| p.base.thickness = 22.0, &outside(30.0), "thinner than the part");
}

/// A longer bar moves nothing across it, and a name no part: the file is what
/// it was.
#[test]
fn what_moves_no_shape_is_built() {
    let p = held(PLAIN, BAR);
    let was = with(&p, vec![turn_to("t", 30.0), drilling(&p)]);
    let mut p = was.clone();
    p.design.as_mut().unwrap().width += 30.0;
    part(&mut p).name = "another.step".into();
    let cuts = |p: &Project| cut_at(&made(p, "drill").gcode, 30.0).iter().map(|s| (s.from, s.to)).collect::<Vec<_>>();
    assert_eq!(cuts(&p), cuts(&was));
}

/// A second part beside the first: a pocket on the outline is kept off it by
/// its outline, so that it is not built where that part has moved since, nor
/// where its shapes are lost and nothing says where it is (`slant_beside`). A
/// drilling and a pocket of the hole, which are not, are built.
#[test]
fn a_pocket_is_not_built_beside_a_part_that_has_moved() {
    let one = held(PLAIN, BAR);
    let mut p = one.clone();
    let design = p.design.as_mut().unwrap();
    let other = PlacedModel { id: 2, name: "other.step".into(), at: [65.0, 9.0], ..design.models[0].clone() };
    design.models.push(other);
    let mut layer = design.layers[1].clone();
    (layer.id, layer.model) = (2, Some(2));
    design.layers.push(layer);
    let its: Vec<_> = held(Way { at: [65.0, 9.0], ..PLAIN }, BAR).design.unwrap().regions;
    design.regions.extend(its.into_iter().map(|mut r| {
        (r.id, r.layer) = (r.id + 100, 2);
        r.feature.as_mut().unwrap().model = 2;
        r
    }));
    let why = "The shapes of \"other.step\" seen with the bar turned to 30° are not where the part is now: the part or the bar has changed since. Write the part's shapes anew.";
    for cut in steps(&one) {
        let id = cut.id.clone();
        let mut p = with(&p, vec![turn_to("t", 30.0), cut]);
        made(&p, &id);
        p.design.as_mut().unwrap().models[1].at[0] -= 3.0;
        match build(&p, &id, Part::Pocket) {
            Ok(_) => assert_ne!(id, "clear"),
            Err(said) => assert!(id == "clear" && said == [why], "{id}: {said:?}"),
        }
        for r in p.design.as_mut().unwrap().regions.iter_mut().filter(|r| r.id >= 200) {
            r.feature.as_mut().unwrap().lost = true;
        }
        match build(&p, &id, Part::Pocket) {
            Ok(_) => assert_ne!(id, "clear"),
            Err(said) => assert!(id == "clear" && said[0].starts_with("\"other.step\" has no shapes seen with the bar turned to 30°"), "{id}: {said:?}"),
        }
    }
}

/// A shape whose part is no longer in the drawing is cut nowhere.
#[test]
fn a_shape_of_no_part_is_not_cut() {
    let p = held(PLAIN, BAR);
    let mut p = with(&p, vec![turn_to("t", 30.0), drilling(&p)]);
    p.design.as_mut().unwrap().models.clear();
    let why = build(&p, "drill", Part::Pocket).unwrap_err();
    assert_eq!(why, [format!("The part of shape {} is no longer in the drawing, so where the shape is to be cut is not known. Choose shapes of a part that is there.", p.steps[1].region_ids[0])]);
}
