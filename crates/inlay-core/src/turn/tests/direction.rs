//! A part's shapes of a direction: found on the page of the angle, keyed by
//! it, and never taken for a face's.

use super::flat::{flat_bar, flat_of, flat_part, flat_placed, ids_at, turn_to, BAR, BOX, HOLE};
use super::place::{placings, recessed};
use super::*;
use crate::axis::{Angle, BarShape, Held};
use crate::features::{features_with, Features, Found};
use crate::geom::Point;
use crate::matching::{match_features, match_levels};
use crate::project::{FeatureKind, HoleEnd, PlacedModel};
use crate::turn::direction::{features_of_direction, turned};
use crate::turn::place::triangles_turned;
use crate::turn::shapes::{face_of, features_of_face, keyed, of_face};
use crate::turn::stood::stood;

fn angle(degrees: f64) -> Angle {
    Angle::of(degrees).unwrap()
}

/// The shapes of the part with its flat at 30 degrees, in the bar, turned to
/// `degrees`.
fn seen_at(placed: &PlacedModel, degrees: f64) -> Features {
    let (part, faces) = flat_part(30.0);
    features_of_direction(&part, Some(&faces), placed, BAR, BarShape::Rectangular, angle(degrees)).unwrap()
}

fn hole(shapes: &[Found]) -> &Found {
    let holes: Vec<&Found> = shapes.iter().filter(|s| s.feature.hole.is_some()).collect();
    assert_eq!(holes.len(), 1, "{:?}", shapes.iter().map(|s| &s.feature.key).collect::<Vec<_>>());
    holes[0]
}

fn middle(ring: &[Point]) -> Point {
    let n = ring.len() as f64;
    [ring.iter().map(|p| p[0]).sum::<f64>() / n, ring.iter().map(|p| p[1]).sum::<f64>() / n]
}

fn near(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-6, "{what}: {got} against {want}");
}

/// The hole is a circle of 5 where the flat's hole lies on the page of 30°.
///
/// By hand: turned by 30 the box stands upright again, so its left, front,
/// bottom corner tells where all of it is. In the file it is at 0, 0, 0 and the
/// box round the part begins 9 below it (18 · sin 30), so in the bar it lies at
/// 20 along, 9 across and 5 + 9 = 14 up. Turned by 30, a place y across and z
/// up is at y · cos 30 - z · sin 30 across, from the bar's edge as it is seen,
/// which is 30 · sin 30 = 15 in front of the bar's own corner; and at
/// y · sin 30 + z · cos 30 up. So the corner is at 9c - 7 + 15 = 9c + 8 across
/// and 4.5 + 14c up, c = cos 30, and the hole 13 and 7 on from there, its
/// mouth 10 up, its floor 6.5 below.
#[test]
fn the_flats_hole_is_found_on_the_page_of_30_degrees() {
    let placed = flat_placed(&flat_part(30.0).0);
    let c = 0.75f64.sqrt();
    let found = seen_at(&placed, 30.0);
    let hole = hole(&found.shapes);
    let shape = hole.feature.hole.unwrap();
    near(shape.diameter, 5.0, "diameter");
    assert_eq!(shape.end, HoleEnd::Flat);
    let at = middle(&hole.region.outer);
    near(at[0], 20.0 + 13.0, "along the bar");
    near(at[1], 9.0 * c + 8.0 + 7.0, "across it");
    assert!(hole.region.outer.iter().all(|p| ((p[0] - at[0]).hypot(p[1] - at[1]) - 2.5).abs() < 1e-3));
    let flat = 4.5 + 14.0 * c + 10.0;
    near(hole.feature.top.unwrap(), flat, "the flat");
    near(hole.feature.floor, flat - 6.5, "the hole's floor");
    assert!(hole.feature.key.starts_with("a30:"), "{}", hole.feature.key);
    // The flat is the outline's level, as large as the box's top, and every key
    // says the angle, the levels' too.
    let outline = found.shapes.iter().find(|s| s.feature.kind == FeatureKind::Outline).unwrap();
    near(outline.region.area(), BOX[0] * BOX[1], "the flat's area");
    near(outline.feature.floor, 4.5 + 14.0 * c, "the box's bottom");
    let level = outline.feature.areas.iter().find(|a| (a.floor - flat).abs() < 1e-6).expect("the flat is a level");
    assert!(level.key.starts_with("a30:"), "{}", level.key);
    for key in found.shapes.iter().flat_map(|s| s.feature.areas.iter().map(|a| &a.key).chain([&s.feature.key])) {
        assert_eq!(face_of(key), SeenFrom::Angle(angle(30.0)), "{key}");
    }
    // All of it on the page: as large as the bar is seen there.
    let [long, wide, high] = Lying::at(angle(30.0)).size(BAR, BarShape::Rectangular);
    for s in &found.shapes {
        assert!(s.region.outer.iter().all(|p| p[0] > 0.0 && p[0] < long && p[1] > 0.0 && p[1] < wide) && s.feature.floor > 0.0 && flat < high);
        s.feature.validate().unwrap();
    }
    assert_eq!(found, seen_at(&placed, 30.0));
}

/// From the face first up, from below and from either side of it the hole is
/// none; the face first up has the shapes it had, to the bit, and those of the
/// angle 0 are the same but for their keys.
#[test]
fn the_flats_hole_is_a_hole_from_30_degrees_alone() {
    let (part, faces) = flat_part(30.0);
    let placed = flat_placed(&part);
    for degrees in [0.0, 90.0, 180.0, 210.0, 270.0, 45.0, 330.0] {
        let found = seen_at(&placed, degrees);
        assert!(!found.shapes.is_empty() && found.shapes.iter().all(|s| s.feature.hole.is_none()), "{degrees}");
    }
    let first = features_with(&part, Some(&faces), &placed).unwrap();
    assert_eq!(features_of_face(&part, Some(&faces), &placed, BAR, Face::Top).unwrap(), first);
    same_but_for_keys(&seen_at(&placed, 0.0), &first, |key| format!("a0:{key}"));
}

/// Fails where two findings differ in more than their keys, `other`'s being
/// said by `rekeyed`.
fn same_but_for_keys(found: &Features, other: &Features, rekeyed: impl Fn(&str) -> String) {
    let mut want = other.clone();
    for shape in &mut want.shapes {
        shape.feature.key = rekeyed(&shape.feature.key);
        shape.feature.areas.iter_mut().for_each(|a| a.key = rekeyed(&a.key));
    }
    assert_eq!(*found, want);
}

/// At 90 and at 270 the shapes are those of the back and of the front edge, on
/// the same page and to the bit, but for the mark of their keys; on a round bar
/// as on a rectangular one.
#[test]
fn at_a_quarter_angle_the_shapes_are_those_of_the_edges_page() {
    let (block, faces) = super::edges::block_with_faces();
    let placed = super::edges::placed(0.0);
    let round = [BAR[0], 46.0, 46.0];
    for (size, shape) in [(super::edges::SIZE, BarShape::Rectangular), (round, BarShape::Round)] {
        for (degrees, face, mark) in [(90.0, Face::Back, "back:"), (270.0, Face::Front, "front:")] {
            let edge = features_of_face(&block, Some(&faces), &placed, size, face).unwrap();
            let found = features_of_direction(&block, Some(&faces), &placed, size, shape, angle(degrees)).unwrap();
            assert!(found.shapes.len() > 1 || face == Face::Back);
            same_but_for_keys(&found, &edge, |key| format!("a{degrees}:{}", key.strip_prefix(mark).unwrap()));
        }
    }
}

/// The part turned itself, as at a slant, gives at the quarter angles what its
/// placing gives there: the same shapes at the same places and heights.
#[test]
fn a_part_turned_itself_has_at_a_quarter_angle_the_shapes_of_its_placing() {
    let (block, faces) = super::edges::block_with_faces();
    let size = super::edges::SIZE;
    for (turn, degrees) in [0.0, 90.0, 180.0].into_iter().flat_map(|t| [0.0, 90.0, 180.0, 270.0].map(|a| (t, a))) {
        let placed = super::edges::placed(turn);
        let placing = features_of_direction(&block, Some(&faces), &placed, size, BarShape::Rectangular, angle(degrees)).unwrap();
        let itself = turned(&block, Some(&faces), &placed, size, BarShape::Rectangular, angle(degrees)).unwrap();
        let said = |f: &Features| {
            let mut all: Vec<String> = f
                .shapes
                .iter()
                .map(|s| {
                    let [x, y] = middle_of_box(&s.region.outer);
                    let round = |v: f64| (v * 1e4).round() + 0.0;
                    format!("{:?} {} {} {} {:?} {} {:?}", s.feature.kind, round(x), round(y), round(s.feature.floor), s.feature.top.map(round), s.region.area().round(), s.feature.hole.map(|h| round(h.diameter)))
                })
                .collect();
            all.sort();
            all
        };
        assert_eq!(said(&itself), said(&placing), "{turn} {degrees}");
    }
}

fn middle_of_box(ring: &[Point]) -> Point {
    [0, 1].map(|k| {
        let of = ring.iter().map(|p| p[k]);
        (of.clone().fold(f64::INFINITY, f64::min) + of.fold(f64::NEG_INFINITY, f64::max)) / 2.0
    })
}

/// A part that is no rectangle, turned by 23 degrees in its place, and one
/// upside down, turned by -131.5 and lifted: stood at any angle, every point
/// lies where the bar's turn about its middle takes it, on the page as large as
/// the bar is seen; on a rectangular bar where `triangles_turned` has it. Its
/// outline there is as wide as the points, its floor the lowest of them.
#[test]
fn a_part_stands_where_the_bars_turn_takes_it() {
    let part = recessed();
    for own in placings() {
        for (size, shape, up) in [([90.0, 70.0, 12.0], BarShape::Rectangular, 0.0), ([90.0, 90.0, 90.0], BarShape::Round, 38.0)] {
            // In the round bar about its middle.
            let placed = PlacedModel { at: [own.at[0], own.at[1] + up / 2.0], lift: own.lift + up, ..own.clone() };
            let first = placed.place(&part);
            for degrees in [0.0, 22.5, 30.0, 90.0, 141.237, 200.0, 270.0, 359.999] {
                let at = angle(degrees);
                let what = format!("{:?} {shape:?} {degrees}", placed.up);
                let stood = stood(&part, None, &placed, size, shape, at).expect(&what);
                stood.placed.validate().unwrap();
                let here = stood.placed.place(&stood.triangles);
                let seen = Lying::at(at).size(size, shape);
                let (s, c) = degrees.to_radians().sin_cos();
                for (p, q) in first.iter().flatten().zip(here.iter().flatten()) {
                    let (y, z) = (p[1] - size[1] / 2.0, p[2] - size[2] / 2.0);
                    let want = [p[0], c * y - s * z + seen[1] / 2.0, s * y + c * z + seen[2] / 2.0];
                    assert!((0..3).all(|k| (want[k] - q[k]).abs() < 1e-9), "{what}: {want:?} {q:?}");
                }
                if shape == BarShape::Rectangular {
                    let turned = triangles_turned(&first, Lying::at(at).numbers(), size);
                    assert!(turned.iter().flatten().zip(here.iter().flatten()).all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)), "{what}");
                }
                // Itself, as a slant has it: turned so in its place the part has
                // no shapes at 90 and 270.
                let found = turned(&part, None, &placed, size, shape, at).unwrap();
                let outline = found.shapes.iter().find(|s| s.feature.kind == FeatureKind::Outline).expect(&what);
                let lowest = here.iter().flatten().map(|p| p[2]).fold(f64::INFINITY, f64::min);
                near(outline.feature.floor, lowest, &what);
                let points: Vec<Point> = here.iter().flatten().map(|p| [p[0], p[1]]).collect();
                let (a, b) = (middle_of_box(&outline.region.outer), middle_of_box(&points));
                assert!((a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01, "{what}: {a:?} {b:?}");
            }
        }
    }
}

/// On a round bar 44 across the hole lies about the bar's middle: the part's
/// corner is at 9 - 22 = -13 across and 12 + 9 - 22 = -1 up from the axis.
/// Turned by 30, at -13c + 0.5 and -6.5 - c, and from the edge and the lowest
/// of the bar as it is seen 22 more.
#[test]
fn on_a_round_bar_the_page_is_as_wide_as_the_bar() {
    let (part, faces) = flat_part(30.0);
    let placed = PlacedModel { lift: 12.0, ..flat_placed(&part) };
    let found = features_of_direction(&part, Some(&faces), &placed, [120.0, 44.0, 44.0], BarShape::Round, angle(30.0)).unwrap();
    let hole = hole(&found.shapes);
    let c = 0.75f64.sqrt();
    let at = middle(&hole.region.outer);
    near(at[0], 33.0, "along the bar");
    near(at[1], -13.0 * c + 0.5 + 22.0 + 7.0, "across it");
    near(hole.feature.top.unwrap(), -6.5 - c + 22.0 + 10.0, "the flat");
    near(hole.feature.floor, -6.5 - c + 22.0 + 3.5, "the floor");
}

/// Moved along the bar, across it and up, a part's shapes move with it and keep
/// their keys, as a face's do.
#[test]
fn a_part_moved_in_the_bar_keeps_the_keys_of_its_shapes() {
    let placed = flat_placed(&flat_part(30.0).0);
    let was = seen_at(&placed, 30.0);
    let (s, c) = 30f64.to_radians().sin_cos();
    for ([x, y], up) in [([17.3, 0.0], 0.0), ([-3.337, 2.21], 1.713)] {
        let moved = PlacedModel { at: [placed.at[0] + x, placed.at[1] + y], lift: placed.lift + up, ..placed.clone() };
        let now = seen_at(&moved, 30.0);
        assert_eq!(was.shapes.len(), now.shapes.len());
        for (a, b) in was.shapes.iter().zip(&now.shapes) {
            assert_eq!(a.feature.key, b.feature.key);
            assert_eq!(a.feature.areas.iter().map(|a| &a.key).collect::<Vec<_>>(), b.feature.areas.iter().map(|a| &a.key).collect::<Vec<_>>());
            let (p, q) = (middle_of_box(&a.region.outer), middle_of_box(&b.region.outer));
            near(q[0] - p[0], x, "along");
            near(q[1] - p[1], c * y - s * up, "across");
            near(b.feature.floor - a.feature.floor, s * y + c * up, "up");
        }
    }
}

/// A part's numbers as a reader keeps them, in single precision, give the same
/// shapes under the same keys. A flat whose own angle has more places than a
/// turn is kept to is still a floor from the angle that brings it up, though
/// across the flat it is off level by more than one height is told from
/// another. If this fails, a face is brought up and has no shapes there.
#[test]
fn a_flat_is_level_at_the_angle_that_brings_it_up() {
    let single = |(part, faces): (Vec<crate::model::Triangle>, Vec<crate::holes::PartFace>)| {
        let part = part.iter().map(|t| t.map(|p| p.map(|v| f64::from(v as f32)))).collect::<Vec<_>>();
        let placed = flat_placed(&part);
        (part, faces, placed)
    };
    let (part, faces, placed) = single(flat_part(30.0));
    let found = features_of_direction(&part, Some(&faces), &placed, BAR, BarShape::Rectangular, angle(30.0)).unwrap();
    let exact = seen_at(&flat_placed(&flat_part(30.0).0), 30.0);
    assert_eq!(hole(&found.shapes).feature.key, hole(&exact.shapes).feature.key);
    let wide = [40.0, 24.0, 8.0];
    for own in [30.0004, 29.9996, 26.565051, 212.34549] {
        let kept = angle(own);
        assert!(own == 26.565051 || 24.0 * (own - kept.degrees()).to_radians().abs() > crate::model::LEVEL, "{own}");
        let (part, faces, placed) = single(flat_of(wide, HOLE, own));
        let BroughtUpAt(up) = BroughtUpAt::of(faces[0].normal.unwrap());
        assert_eq!(up, kept);
        let found = features_of_direction(&part, Some(&faces), &placed, BAR, BarShape::Rectangular, up).unwrap();
        let hole = hole(&found.shapes);
        assert!((hole.feature.top.unwrap() - hole.feature.floor - 6.5).abs() < 1e-4, "{own}");
        // Where it lies is where the bar at the angle kept has it, within a
        // micron.
        let first = placed.place(&part);
        let turned = triangles_turned(&first, Lying::at(up).numbers(), BAR);
        let flat = turned[..faces[0].count].iter().flatten().map(|p| p[2]);
        assert!(flat.into_iter().all(|z| (z - hole.feature.top.unwrap()).abs() < 1e-3), "{own}");
    }
}

/// The angle a direction square to the bar is brought up by.
struct BroughtUpAt(Angle);

impl BroughtUpAt {
    fn of(d: [f64; 3]) -> BroughtUpAt {
        match crate::turn::brought_up::brought_up(angle(0.0), d).unwrap() {
            crate::turn::brought_up::BroughtUp::Up { angle, .. } => BroughtUpAt(angle),
            leans => panic!("{leans:?}"),
        }
    }
}

/// A part that reaches out of the bar, across it, has no shapes of a direction,
/// in words: past the front of a rectangular bar, above it, and out of a round
/// one at a corner inside the box round it. A part turned in its place whose
/// box reaches out and which does not is inside. Nothing panics on a part with
/// no triangles.
#[test]
fn a_part_outside_the_bar_has_no_shapes_of_a_direction() {
    let (part, faces) = flat_part(30.0);
    let placed = flat_placed(&part);
    let of = |placed: &PlacedModel, size: [f64; 3], shape: BarShape, degrees: f64| features_of_direction(&part, Some(&faces), placed, size, shape, angle(degrees));
    let said = |degrees: &str| format!("\"flat.step\" does not stand inside the bar: it has no shapes seen with the bar turned to {degrees}°. Place it inside the bar.");
    let front = PlacedModel { at: [20.0, -0.5], ..placed.clone() };
    let above = PlacedModel { lift: 12.6, ..placed.clone() };
    for out in [&front, &above] {
        assert_eq!(of(out, BAR, BarShape::Rectangular, 22.5).unwrap_err(), said("22.5"));
        assert_eq!(of(out, BAR, BarShape::Rectangular, 90.0).unwrap_err(), said("90"));
    }
    // Its corner in front is 0.2 behind the box's front and 3 below the middle.
    let corner = PlacedModel { at: [20.0, 0.2], ..placed.clone() };
    assert_eq!(of(&corner, [120.0, 34.0, 34.0], BarShape::Round, 30.0).unwrap_err(), said("30"));
    assert!(of(&corner, [120.0, 34.0, 34.0], BarShape::Rectangular, 30.0).is_ok());
    // Turned by 45 degrees in its place, the four-sided part reaches 76 · sin 45
    // = 53.7 across from its corner, and the box round its box 62.2.
    let askew = PlacedModel { turn: 45.0, at: [7.0, 0.5], ..placings()[0].clone() };
    assert!(askew.bounds()[3] > 62.0);
    assert!(features_of_direction(&recessed(), None, &askew, [90.0, 55.0, 12.0], BarShape::Rectangular, angle(30.0)).is_ok());
    assert!(features_of_direction(&recessed(), None, &askew, [90.0, 54.0, 12.0], BarShape::Rectangular, angle(30.0)).is_err());
    // Past the end of the bar is not asked, as it is not from an edge.
    assert!(of(&PlacedModel { at: [100.0, 9.0], ..placed.clone() }, BAR, BarShape::Rectangular, 30.0).is_ok());
    assert!(features_of_direction(&[], None, &placed, BAR, BarShape::Rectangular, angle(30.0)).unwrap().shapes.is_empty());
    let mut broken = part.clone();
    broken[3][1][2] = f64::NAN;
    let left = features_of_direction(&broken, Some(&faces), &placed, BAR, BarShape::Rectangular, angle(30.0)).unwrap();
    assert!(left.notes.iter().any(|n| n.contains("faces do not fit")), "{:?}", left.notes);
    // A placing no project takes is refused as `features` refuses it.
    let unnamed = PlacedModel { name: " ".into(), ..placed.clone() };
    assert_eq!(of(&unnamed, BAR, BarShape::Rectangular, 30.0).unwrap_err(), features_with(&part, None, &unnamed).unwrap_err());
}

/// A key of a direction says its angle to a thousandth and is read back as it,
/// however the number is written; it is a shape of no face, nor of another
/// angle. A word that begins as one and is no number is no direction.
#[test]
fn a_key_of_a_direction_is_of_no_face() {
    let key = "area@1.00,2.00,3.00/d6.00#2";
    for (degrees, mark) in [(30.0, "a30:"), (22.5, "a22.5:"), (0.0, "a0:"), (90.0, "a90:"), (359.999, "a359.999:"), (-90.0, "a270:"), (100.0, "a100:")] {
        let said = keyed_at(angle(degrees), key);
        assert_eq!(said, format!("{mark}{key}"));
        assert_eq!(face_of(&said), SeenFrom::Angle(angle(degrees)));
        assert!(Face::ALL.iter().all(|face| face_of(&said) != *face), "{said}");
        assert_ne!(face_of(&said), SeenFrom::Angle(angle(degrees + 0.001)));
    }
    for written in ["a030:", "a30.000:", "a390:", "a-330:"] {
        assert_eq!(face_of(&format!("{written}{key}")), SeenFrom::Angle(angle(30.0)), "{written}");
    }
    for word in ["a:", "aside:", "anan:", "ainf:", "a1e3:", "area@1.00,2.00:"] {
        assert_eq!(face_of(&format!("{word}{key}")), SeenFrom::Face(Face::Top), "{word}");
    }
    assert_eq!(face_of(&keyed(Face::Back, key)), SeenFrom::Face(Face::Back));
}

/// A shape of 30 degrees is in no project of a face, in no project as the bar
/// lies at a quarter angle, and is refused on a step at each of them, at 0
/// before any turn and after one, and at another slant, in words that name both
/// angles. A step on a face's shapes there is what it was.
#[test]
fn a_shape_of_30_degrees_is_refused_wherever_the_bar_is_not_there() {
    let part = flat_part(30.0);
    let mut p = flat_bar(&part, &[Face::Top, Face::Back], &[30.0, 90.0], Vec::new());
    let ids = ids_at(&p, 30.0);
    let kept = |p: &Project| p.design.as_ref().unwrap().regions.iter().filter(|r| ids.contains(&r.id)).count();
    assert!(kept(&p) > 1);
    for face in Face::ALL {
        assert_eq!(kept(&of_face(&p, face)), 0, "{face:?}");
    }
    let said = |at: &str, instead: &str| format!("Its shapes are the part's seen with the bar turned to 30°, and here the bar is turned to {at}: choose the part's shapes seen {instead}, or move the step.");
    let on = |p: &mut Project, steps: Vec<crate::project::Step>| {
        p.steps = steps;
        let at = p.steps.len() - 1;
        assert!(crate::axis::refusal(p, at).is_none());
        if lyings(p)[at].lie().is_some() {
            assert_eq!(kept(&as_it_lies(p, at)), 0);
        }
        refusals(p, at)
    };
    let mut tied = pocket("tied", ids[0], 1.0);
    tied.from_model = Some(Default::default());
    for cut in [pocket("on", ids[0], 1.0), tied] {
        assert_eq!(on(&mut p, vec![cut.clone()]), [said("0°", "from the face first up")]);
        for (degrees, at, instead) in [
            (0.0, "0°", "from the face first up"),
            (90.0, "90°", "from the back face"),
            (180.0, "180°", "from the face first underneath"),
            (270.0, "270°", "from the front face"),
            (45.0, "45°", "with the bar turned to 45°"),
        ] {
            assert_eq!(on(&mut p, vec![turn_to("t", degrees), cut.clone()]), [said(at, instead)], "{degrees}");
        }
        // Where the bar is at the angle it is cut, to the part's depths alone.
        let own = cut.from_model.is_some();
        let refused = on(&mut p, vec![turn_to("t", 30.0), cut]);
        assert_eq!(refused.is_empty(), own, "{refused:?}");
        assert!(own || refused == ["With the bar turned to 30° a step on a part's shapes is cut only to the part's own depths. Take its depths from the part."]);
    }
    let quarter = ids_at(&p, 90.0)[0];
    assert_eq!(
        on(&mut p, vec![turn_to("t", 90.0), pocket("on", quarter, 1.0)]),
        ["Its shapes are the part's seen with the bar turned to 90°: no step cuts such shapes yet. Choose the part's shapes seen from the back face."]
    );
    // One of 30 and one of 90 with the bar at 30: the other is named.
    let mut both = pocket("both", ids[0], 1.0);
    both.region_ids.push(quarter);
    assert!(on(&mut p, vec![turn_to("t", 30.0), both])[0].starts_with("Its shapes are the part's seen with the bar turned to 90°, and here the bar is turned to 30°"));
    // A face's shapes are refused and taken as they were.
    let of = |p: &Project, face: Face| p.design.as_ref().unwrap().regions.iter().find(|r| face_of(&r.feature.as_ref().unwrap().key) == face).unwrap().id;
    let (top, back) = (of(&p, Face::Top), of(&p, Face::Back));
    assert!(on(&mut p, vec![pocket("top", top, 1.0)]).is_empty());
    assert!(on(&mut p, vec![turn_to("t", 90.0), pocket("back", back, 1.0)]).is_empty());
    assert_eq!(
        on(&mut p, vec![pocket("back", back, 1.0)]),
        ["Its shapes are the part's seen from the back face, which is not up on this side: choose the part's shapes seen from the face first up, or move the step."]
    );
    // A turn that holds one turns the bar all the same: it is not refused for
    // the direction.
    let mut turning = turn_to("t", 90.0);
    turning.region_ids = vec![ids[0]];
    p.steps = vec![turning];
    assert!(crate::turn::direction::refusal(&p, 0).is_none() && unbuilt::by_hand(&p, 0).is_none());
    // On the bed, once the material is held there.
    p.base.held = Held::Bed;
    p.steps = vec![pocket("on", ids[0], 1.0)];
    assert_eq!(
        refusals(&p, 0),
        ["Its shapes are the part's seen with a bar turned to 30° on the 4th axis, and the material is held on the bed: choose the part's shapes seen from the face first up."]
    );
}

/// No file is built of a step on a shape of 30 degrees with the bar at another
/// angle: the refusal is the build's own.
#[test]
fn no_file_is_built_of_a_shape_of_another_direction() {
    let mut p = flat_bar(&flat_part(30.0), &[], &[30.0], Vec::new());
    let ids = ids_at(&p, 30.0);
    for degrees in [0.0, 90.0, 180.0, 270.0, 45.0] {
        p.steps = vec![turn_to("t", degrees), pocket("on", ids[0], 1.0)];
        let errors = crate::build::build(&p, "on", crate::build::Part::Pocket).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("seen with the bar turned to 30°")), "{degrees}: {errors:?}");
    }
}

/// A shape of a direction is matched to the same shape of that direction and to
/// none of a face nor of another direction, though it be the same shape at the
/// same place; nor is a level.
#[test]
fn a_shape_of_a_direction_is_matched_to_none_of_a_face() {
    let part = flat_part(0.0);
    let found = |mark: &dyn Fn(&str) -> String| -> Vec<Found> {
        let mut found = features_with(&part.0, Some(&part.1), &flat_placed(&part.0)).unwrap().shapes;
        for s in &mut found {
            s.feature.key = mark(&s.feature.key);
            s.feature.areas.iter_mut().for_each(|a| a.key = mark(&a.key));
        }
        found
    };
    let at = |degrees: f64| found(&move |key: &str| keyed_at(angle(degrees), key));
    let old: Vec<_> = at(90.0).into_iter().map(|f| (f.region, f.feature)).collect();
    let every: Vec<Option<usize>> = (0..old.len()).map(Some).collect();
    assert_eq!(match_features(&old, &at(90.0)), every);
    let areas = |shapes: &[Found]| shapes.iter().find(|s| !s.feature.areas.is_empty()).unwrap().feature.areas.clone();
    let mine = areas(&at(90.0));
    assert!(match_levels(&mine, &areas(&at(90.0))).iter().all(Option::is_some));
    for other in Face::ALL.map(|face| found(&move |key: &str| keyed(face, key))).into_iter().chain([at(30.0), at(90.001)]) {
        assert!(match_features(&old, &other).iter().all(Option::is_none), "{}", other[0].feature.key);
        let olds: Vec<_> = other.iter().map(|f| (f.region.clone(), f.feature.clone())).collect();
        assert!(match_features(&olds, &at(90.0)).iter().all(Option::is_none), "{}", other[0].feature.key);
        assert!(match_levels(&mine, &areas(&other)).iter().all(Option::is_none), "{}", other[0].feature.key);
    }
}
