//! Another part beside the one that is cut at a slant: the ring of waste round
//! a part is cleared only where every other part's outline of that angle says
//! where it is now. The part and the hand-worked places are `slant_tied`'s; the
//! bar is 70 deep and 45 thick, so that two parts lie across it.

use super::slant_tied::{clearing, cut_at, drilling, drills, held, hole, made, tied, with, Way, FLOOR, PLAIN, ROUND};
use super::*;
use crate::build::{build, Part};
use crate::geom::Region;
use crate::project::{FeatureKind, PlacedModel, Up};
use crate::timeline::timeline;
use crate::turn::direction::features_of_direction;
use crate::turn::tests::flat::turn_to;

const WIDE: [f64; 3] = [120.0, 70.0, 45.0];

/// Where the other part is found, 30 behind the first, and where it is moved
/// to, 22 behind.
///
/// By hand, at 30 with c = cos 30: a part d behind another is d c behind it as
/// it is seen, and d / 2 higher. The flat is 18 wide, so that the gap between
/// the two is 30 c - 18 = 7.98 and then 22 c - 18 = 1.05. The other's bottom is
/// then 22 / 2 - 10 = 1 over the first one's flat, and all of it stands over
/// how deep a ring round the first goes.
const FIRST: Way = Way { lift: 24.0, ..PLAIN };
const FOUND: Way = Way { at: [20.0, 39.0], ..FIRST };
const MOVED: Way = Way { at: [20.0, 31.0], ..FIRST };

/// The first part with another placed as `way` says, its shapes with it.
fn beside(way: Way) -> Project {
    let mut p = held(FIRST, WIDE);
    let its = held(way, WIDE).design.unwrap();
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
    p
}

/// The other part's shapes marked lost, as the page marks them once it is
/// moved across the bar.
fn lose(p: &mut Project) {
    for r in p.design.as_mut().unwrap().regions.iter_mut().filter(|r| r.id >= 200) {
        r.feature.as_mut().unwrap().lost = true;
    }
}

/// The other part with no shapes at all.
fn bare(p: &mut Project) {
    p.design.as_mut().unwrap().regions.retain(|r| r.id < 200);
}

fn other(p: &mut Project) -> &mut PlacedModel {
    &mut p.design.as_mut().unwrap().models[1]
}

/// The first part's flat cleared, `margin` round it.
fn ringed(p: &Project, margin: f64) -> Project {
    let mut clear = clearing(&held(FIRST, WIDE));
    clear.from_model.as_mut().unwrap().margin = margin;
    with(p, vec![turn_to("t", 30.0), clear])
}

/// How far back the tool's side comes in the file `p` gives, and where the
/// front of a part placed as `way` says is, by hand.
fn back_of(p: &Project) -> f64 {
    let cuts = cut_at(&made(p, "clear").gcode, 30.0);
    cuts.iter().map(|s| s.to[1]).fold(f64::NEG_INFINITY, f64::max) + 3.175 / 2.0
}

fn front_of(way: Way) -> f64 {
    way.in_the_file([0.0; 3], WIDE)[1]
}

/// What the clearing says instead of a file, alone and in the list.
fn refused(p: &Project) -> Vec<String> {
    let why = build(p, "clear", Part::Pocket).unwrap_err();
    let t = timeline(p).unwrap();
    assert!(t.steps[1].errors == why && t.steps[1].segments.is_empty() && t.files[0].built.is_none());
    why
}

/// What is said where the other part stands inside the bar by its box, and
/// what where that does not tell, of one turned in its place.
const NOT_KNOWN: &str = "\"other.step\" has no shapes seen with the bar turned to 30° where it is now, and Clear round the part could cut into it. Write its shapes for that angle, or set Clear round the part to 0.";

const NOT_KNOWN_TURNED: &str = "\"other.step\" has no shapes seen with the bar turned to 30° where it is now, and Clear round the part could cut into it. Set Clear round the part to 0, or, if it stands inside the bar, write its shapes for that angle.";

/// By hand: a ring of 6 round the first part comes 6 - 1.05 = 4.95 into where
/// the other is moved to, right through it, as it was cut with its shapes lost.
#[test]
fn a_ring_is_not_cut_where_another_part_was_moved_to() {
    let gap = 22.0 * 0.75f64.sqrt() - 18.0;
    let ring = FIRST.in_the_file([0.0, 18.0, 0.0], WIDE)[1] + 6.0;
    let into = ring - front_of(MOVED);
    assert!((into - (6.0 - gap)).abs() < 1e-9 && (into - 4.95).abs() < 0.01, "{into}");
    let alone = back_of(&ringed(&held(FIRST, WIDE), 6.0));
    assert!((alone - ring).abs() < 0.01, "{alone} {ring}");

    let mut p = ringed(&beside(FOUND), 6.0);
    assert!((back_of(&p) - ring).abs() < 0.01);
    other(&mut p).at = MOVED.at;
    lose(&mut p);
    assert_eq!(refused(&p), [NOT_KNOWN]);
}

/// With its shapes found anew where it is, turned in its place or not, the ring
/// is cut up to the other part and nowhere into it: over all the bit's width no
/// cut is within what is seen of that part, by its outline carried by hand from
/// the page into the file, 34 along and from the middle of what is seen.
#[test]
fn a_ring_beside_a_part_with_its_shapes_there_ends_at_it() {
    for way in [MOVED, Way { turn: 23.0, at: [18.0, 22.0], ..FIRST }] {
        let p = ringed(&beside(way), 6.0);
        let built = made(&p, "clear");
        assert_eq!(built.gcode, made(&p, "clear").gcode);
        let outlines: Vec<_> = p.design.as_ref().unwrap().regions.iter().filter(|r| r.id >= 200 && r.feature.as_ref().unwrap().kind == FeatureKind::Outline).collect();
        let [outline] = outlines.as_slice() else { panic!("{way:?}") };
        let seen = WIDE[1] * 0.75f64.sqrt() + WIDE[2] / 2.0;
        let there = Region::new(outline.outer.iter().map(|p| [p[0] + 34.0, p[1] - seen / 2.0]).collect());
        let front = there.outer.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        assert!(way.turn != 0.0 || (front - front_of(way)).abs() < 0.01, "{front}");
        let (mut into, mut at_it) = (false, false);
        for s in &cut_at(&built.gcode, 30.0) {
            for k in 0..=20 {
                let t = f64::from(k) / 20.0;
                let [x, y] = [0, 1].map(|i| s.from[i] + t * (s.to[i] - s.from[i]));
                let reaches = |by: f64| (0..32).map(|way| (f64::from(way) * std::f64::consts::TAU / 32.0).sin_cos()).any(|(sin, cos)| there.contains([x + by * cos, y + by * sin]));
                into |= reaches(3.175 / 2.0 - 0.01);
                at_it |= reaches(3.175 / 2.0 + 0.05);
            }
        }
        assert!(!into && at_it, "{way:?} {into} {at_it}");
    }
}

/// A part added later, or never seen from there, however it stands and
/// however far off: none of it is known at that angle.
#[test]
fn a_ring_is_not_cut_beside_a_part_with_no_shapes_there() {
    for way in [FOUND, MOVED, Way { turn: 23.0, at: [18.0, 26.0], ..FIRST }, Way { up: Up::MinusX, ..MOVED }] {
        let mut p = beside(way);
        bare(&mut p);
        assert_eq!(refused(&ringed(&p, 6.0)), [if way.turn == 0.0 { NOT_KNOWN } else { NOT_KNOWN_TURNED }], "{way:?}");
    }
    // With its shapes of another angle, and of the face first up, alone.
    let mut p = beside(MOVED);
    let regions = &mut p.design.as_mut().unwrap().regions;
    for r in regions.iter_mut().filter(|r| r.id >= 200) {
        let feature = r.feature.as_mut().unwrap();
        feature.key = feature.key.replacen("a30:", if r.id % 2 == 0 { "a45:" } else { "" }, 1);
        for area in &mut feature.areas {
            area.key = area.key.replacen("a30:", "a45:", 1);
        }
    }
    assert_eq!(refused(&ringed(&p, 6.0)), [NOT_KNOWN]);
}

/// What is said once the file of a step that stays inside its part is made, of
/// another whose box alone is known: `slant_in_the_way` has when.
const IN_THE_WAY: &str = "This cut could go into \"other.step\", which may be in its way with the bar turned to 30°: it has no shapes seen from there where it is now. ";

/// Without a ring nothing is cut past the part: a hole drilled or pocketed, and
/// of a ring asked for where no level cleared is open to the waste. Each is the
/// file it is with no other part in the bar. So is the flat cleared alone with
/// the other 30 behind. At 22 the box round the other, which is all that is
/// known of it, stands 4.33 in front of it, 3.28 over the flat's back edge: that
/// is refused.
#[test]
fn what_stays_inside_the_part_is_cut_beside_another() {
    let alone = held(FIRST, WIDE);
    let outline = alone.design.as_ref().unwrap().regions.iter().find(|r| r.feature.as_ref().unwrap().kind == FeatureKind::Outline).unwrap();
    let floors: Vec<String> = outline.feature.as_ref().unwrap().areas.iter().filter(|a| !a.open).map(|a| a.key.clone()).collect();
    let mut inside = clearing(&alone);
    inside.from_model.as_mut().unwrap().margin = 0.0;
    // The hole's floor, the one level with walls all round.
    assert_eq!(floors.len(), 1, "{:?}", outline.feature);
    let mut picked = clearing(&alone);
    let tie = picked.from_model.as_mut().unwrap();
    tie.levels.insert(outline.id, floors);
    assert!(tie.margin > 0.0);
    let steps = [drilling(&alone), tied(pocket("p", hole(&alone), 1.0)), picked];
    let moves = |p: &Project, id: &str| cut_at(&made(p, id).gcode, 30.0).iter().map(|s| (s.from, s.to)).collect::<Vec<_>>();
    for change in [lose as fn(&mut Project), bare] {
        let mut p = beside(FOUND);
        other(&mut p).at = MOVED.at;
        change(&mut p);
        for cut in &steps {
            let list = |p: &Project| with(p, vec![turn_to("t", 30.0), cut.clone()]);
            assert_eq!(moves(&list(&p), &cut.id), moves(&list(&alone), &cut.id), "{}", cut.id);
        }
        let mut flat = with(&p, vec![turn_to("t", 30.0), inside.clone()]);
        let why = refused(&flat);
        assert!(why.len() == 1 && why[0].starts_with(IN_THE_WAY), "{why:?}");
        other(&mut flat).at = FOUND.at;
        assert_eq!(moves(&flat, "clear"), moves(&with(&alone, vec![turn_to("t", 30.0), inside.clone()]), "clear"));
        drills(&cut_at(&made(&with(&p, vec![turn_to("t", 30.0), drilling(&alone)]), "drill").gcode, 30.0), FIRST.in_the_file(FLOOR, WIDE), "beside");
    }
}

/// Of levels picked, the ring is cut where one of them is open to the waste:
/// the flat alone, and the flat with the hole's floor.
#[test]
fn a_ring_of_picked_levels_is_not_cut_where_one_of_them_is_open() {
    let mut p = beside(MOVED);
    lose(&mut p);
    let clear = clearing(&held(FIRST, WIDE));
    let outline = clear.region_ids[0];
    let areas = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas.clone();
    let keys = |open: &dyn Fn(bool) -> bool| areas.iter().filter(|a| open(a.open)).map(|a| a.key.clone()).collect::<Vec<_>>();
    let (closed, open, both) = (keys(&|open| !open), keys(&|open| open), keys(&|_| true));
    assert_eq!([closed.len(), open.len(), both.len()], [1, 1, 2]);
    let of = |levels: Vec<String>| {
        let mut cut = clear.clone();
        cut.from_model.as_mut().unwrap().levels.insert(outline, levels);
        with(&p, vec![turn_to("t", 30.0), cut])
    };
    assert_eq!(refused(&of(open)), [NOT_KNOWN]);
    assert_eq!(refused(&of(both)), [NOT_KNOWN]);
    made(&of(closed), "clear");
}

/// What is said to do is what mends it. No ring round the part always does
/// away with this refusal;
/// the other part's shapes written for the angle do where it stands inside the
/// bar, and there are none to write where it stands out of it: over the face
/// first up, or past the back by its box, turned by quarter turns. Of one
/// turned by 23 its box, 49.36 deep, is past the back of a part that is not.
#[test]
fn what_is_said_of_a_part_beside_a_ring_can_be_done() {
    let start = "\"other.step\" has no shapes seen with the bar turned to 30° where it is now, and Clear round the part could cut into it. ";
    let none = "Set Clear round the part to 0.";
    let turned = Way { turn: 23.0, at: [18.0, 22.0], ..FIRST };
    assert!(turned.part().1.bounds()[3] > WIDE[1] && MOVED.part().1.bounds()[3] < WIDE[1]);
    for (way, lift, back, mend, has_shapes) in [
        (MOVED, 0.0, 0.0, "Write its shapes for that angle, or set Clear round the part to 0.", true),
        (MOVED, 10.0, 0.0, none, false),
        (MOVED, 0.0, 30.0, none, false),
        (turned, 0.0, 0.0, "Set Clear round the part to 0, or, if it stands inside the bar, write its shapes for that angle.", true),
        (turned, 0.0, 30.0, "Set Clear round the part to 0, or, if it stands inside the bar, write its shapes for that angle.", false),
        (turned, 10.0, 0.0, none, false),
    ] {
        let mut p = beside(way);
        bare(&mut p);
        other(&mut p).lift += lift;
        other(&mut p).at[1] += back;
        assert_eq!(refused(&ringed(&p, 6.0)), [format!("{start}{mend}")], "{way:?} {lift} {back}");
        let ((part, faces), _) = way.part();
        let found = features_of_direction(&part, Some(&faces), other(&mut p), WIDE, BarShape::Rectangular, Angle::of(30.0).unwrap());
        assert_eq!(found.is_ok(), has_shapes, "{way:?} {lift} {back}");
        // With no ring it is cut where the other's box is surely clear of the
        // flat, as 52 behind; 22 behind the box, not the part, stands over the
        // flat's back edge, and once it is moved along the bar it is clear.
        let mut p = ringed(&p, 0.0);
        if back == 0.0 {
            let why = refused(&p);
            assert!(why.len() == 1 && why[0].starts_with(IN_THE_WAY), "{why:?}");
            other(&mut p).at[0] += 45.0;
        }
        made(&p, "clear");
        if lift == 0.0 && back == 0.0 {
            made(&ringed(&beside(way), 6.0), "clear");
        }
    }
}

/// In a round bar the box round a part along it tells where its corners are
/// inside the circle: 20.59 by 17.66 in one 44 across, in its middle and lifted
/// by 12 from there.
#[test]
fn what_is_said_of_a_part_beside_a_ring_in_a_round_bar_can_be_done() {
    let base = held(Way { lift: 13.0, ..PLAIN }, ROUND);
    let mut clear = clearing(&base);
    clear.from_model.as_mut().unwrap().margin = 6.0;
    for (lift, mend) in [
        (13.0, "Write its shapes for that angle, or set Clear round the part to 0."),
        (25.0, "Set Clear round the part to 0, or, if it stands inside the bar, write its shapes for that angle."),
        (27.0, "Set Clear round the part to 0."),
    ] {
        let mut p = base.clone();
        let design = p.design.as_mut().unwrap();
        design.models.push(PlacedModel { id: 2, name: "other.step".into(), at: [70.0, 11.7], lift, ..design.models[0].clone() });
        let why = refused(&with(&p, vec![turn_to("t", 30.0), clear.clone()]));
        assert!(why.len() == 1 && why[0].ends_with(&format!("could cut into it. {mend}")), "{lift}: {why:?}");
    }
}

/// An area an older app wrote open runs into the waste as a ring does.
#[test]
fn an_open_area_is_not_cut_beside_a_part_with_no_shapes_there() {
    let mut p = beside(MOVED);
    bare(&mut p);
    let id = hole(&p);
    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap();
    region.feature.as_mut().unwrap().open = Some(6.0);
    let p = with(&p, vec![turn_to("t", 30.0), Step { id: "clear".into(), ..tied(pocket("p", id, 1.0)) }]);
    assert_eq!(refused(&p), [NOT_KNOWN]);
}

/// A shape marked lost, by a move of its part as the page marks it or by a new
/// file without it: words that are true of both, in the build and in the list.
#[test]
fn a_shape_marked_lost_says_what_may_have_come_of_it() {
    let p = held(FIRST, WIDE);
    let (hole, clear) = (hole(&p), clearing(&p).region_ids[0]);
    let mut p = with(&p, vec![turn_to("t", 30.0), Step { id: "clear".into(), ..drilling(&p) }]);
    let lost = |p: &mut Project, ids: &[u32]| {
        for r in p.design.as_mut().unwrap().regions.iter_mut().filter(|r| ids.contains(&r.id)) {
            r.feature.as_mut().unwrap().lost = true;
        }
    };
    lost(&mut p, &[hole]);
    let one = format!("Shape {hole} was found before the bar was changed, the part moved or turned, or its file replaced. Write the part's shapes anew, or take it out of the step.");
    assert_eq!(refused(&p), [one.clone()]);
    p.design.as_mut().unwrap().models[0].at[1] += 3.0;
    assert_eq!(refused(&p), [one]);
    // Two of them.
    let mut p = held(FIRST, WIDE);
    let mut cut = clearing(&p);
    cut.region_ids.push(hole);
    lost(&mut p, &[hole, clear]);
    let (a, b) = (hole.min(clear), hole.max(clear));
    assert_eq!(
        refused(&with(&p, vec![turn_to("t", 30.0), cut])),
        [format!("Shapes {a} and {b} were found before the bar was changed, the part moved or turned, or its file replaced. Write the part's shapes anew, or take them out of the step.")]
    );
    // Of a part that is gone there is nothing to write anew.
    let mut p = with(&p, vec![turn_to("t", 30.0), clearing(&p)]);
    p.design.as_mut().unwrap().models.clear();
    assert_eq!(refused(&p), [format!("The part of shape {clear} is no longer in the drawing, so where the shape is to be cut is not known. Choose shapes of a part that is there.")]);
}
