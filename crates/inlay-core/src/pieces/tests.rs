use super::floors::same_rings;
use super::*;
use crate::geom::boolean::{difference, intersection, union};
use crate::geom::fixtures::{circle, rect};

fn total(regions: &[Region]) -> f64 {
    regions.iter().map(Region::area).sum()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn turn(p: Point, degrees: f64) -> Point {
    let (s, c) = degrees.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

/// Turned by `degrees` about the origin.
fn turned(region: &Region, degrees: f64) -> Region {
    let ring = |ring: &Vec<Point>| ring.iter().map(|p| turn(*p, degrees)).collect();
    Region::with_holes(ring(&region.outer), region.holes.iter().map(ring).collect())
}

/// A slot from (10, 15) to (50, 25) right through a plate, and notches 4
/// wide and 4 deep along its two long sides, their floors part-way down:
/// the area at the notches' height, the slot and the notches, its points
/// counter-clockwise from (10, 15); and the notches, its only floors.
fn slot_and_notches(xs: &[f64]) -> (Region, Vec<Region>) {
    let mut ring: Vec<Point> = vec![[10.0, 15.0]];
    for &x in xs {
        ring.extend([[x, 15.0], [x, 11.0], [x + 4.0, 11.0], [x + 4.0, 15.0]]);
    }
    ring.extend([[50.0, 15.0], [50.0, 25.0]]);
    for &x in xs.iter().rev() {
        ring.extend([[x + 4.0, 25.0], [x + 4.0, 29.0], [x, 29.0], [x, 25.0]]);
    }
    ring.push([10.0, 25.0]);
    let floors = xs
        .iter()
        .flat_map(|&x| [Region::new(rect(x, 11.0, x + 4.0, 15.0)), Region::new(rect(x, 25.0, x + 4.0, 29.0))])
        .collect();
    (Region::new(ring), floors)
}

/// Each piece in turn as it is cut and the area: tiling it, and given back
/// point for point.
fn tiles(area: &Region, pieces: &[Region]) {
    assert!(close(total(pieces), area.area()), "{} against {}", total(pieces), area.area());
    let joined = rejoined(pieces).expect("the pieces join into one area");
    assert!(same_rings(&joined, area), "joined: {joined:?}");
    for (k, a) in pieces.iter().enumerate() {
        for b in &pieces[k + 1..] {
            assert!(total(&intersection(a, std::slice::from_ref(b))) < 1e-6, "two pieces overlap");
        }
    }
}

/// The notches along a slot right through, the only floors of their
/// height, are each a piece, and so is the slot: the largest first, the
/// notches by where they lie, each the notch's own floor. Joined again, the
/// area as it was, point for point.
#[test]
fn notches_open_to_a_slot_through_are_each_a_piece_and_the_slot_one() {
    let xs = [14.0, 22.0, 30.0, 38.0];
    let (area, floors) = slot_and_notches(&xs);
    let pieces = by_height(&area, &floors, None);
    assert_eq!(pieces.len(), 9);
    tiles(&area, &pieces);
    assert!(close(pieces[0].area(), 400.0), "the slot first");
    for (k, piece) in pieces[1..].iter().enumerate() {
        assert!(close(piece.area(), 16.0), "{k}: {}", piece.area());
        // Every point of a notch is the area's own.
        assert!(piece.outer.iter().all(|p| area.outer.contains(p)), "{piece:?}");
    }
    // By their centres: x, then y.
    let centres: Vec<Point> = pieces[1..].iter().map(centre).collect();
    let want: Vec<Point> = xs.iter().flat_map(|&x| [[x + 2.0, 13.0], [x + 2.0, 27.0]]).collect();
    for (c, w) in centres.iter().zip(&want) {
        assert!(close(c[0], w[0]) && close(c[1], w[1]), "{centres:?}");
    }
}

/// Turned by an odd angle, the floors read off the turned part: the same
/// pieces, in the same order where the rank is taken in the part's own
/// axes, and given back point for point.
#[test]
fn a_turned_slot_with_notches_is_cut_as_it_is_square() {
    let (area, floors) = slot_and_notches(&[14.0, 30.0]);
    let square = by_height(&area, &floors, None);
    for degrees in [33.0, 217.0] {
        let area = turned(&area, degrees);
        let floors: Vec<Region> = floors.iter().map(|f| turned(f, degrees)).collect();
        let back = |p: Point| {
            let q = turn(p, -degrees);
            ((q[0] * 100.0).round() as i64, (q[1] * 100.0).round() as i64)
        };
        let pieces = by_height(&area, &floors, Some(&back));
        assert_eq!(pieces.len(), square.len(), "turned {degrees}");
        tiles(&area, &pieces);
        for (a, b) in pieces.iter().zip(&square) {
            assert!((a.area() - b.area()).abs() < 1e-6, "turned {degrees}");
            let (ca, cb) = (turn(centre(a), -degrees), centre(b));
            assert!(distance(ca, cb) < 1e-6, "turned {degrees}: {ca:?} against {cb:?}");
        }
    }
}

fn distance(a: Point, b: Point) -> f64 {
    crate::geom::distance(a, b)
}

/// Floors as the part's faces give them: their walls a hair inside the
/// area's, as thinning and the grid of microns leave them, and a corner's
/// tip taken off. The same pieces, no sliver among them, and the area given
/// back point for point. If this fails, the rounding of two outlines makes a
/// level of its own.
#[test]
fn floors_a_hair_off_the_walls_leave_no_slivers() {
    let xs = [14.0, 30.0];
    let (area, _) = slot_and_notches(&xs);
    let floors: Vec<Region> = xs
        .iter()
        .flat_map(|&x| {
            [
                Region::new(vec![[x + 0.003, 11.002], [x + 3.997, 11.002], [x + 3.998, 15.0], [x + 0.03, 15.0], [x + 0.002, 14.97]]),
                // Its left wall bowed 0.015 off the area's in its middle: a
                // sliver between the two, which goes to the notch.
                Region::new(vec![[x + 0.001, 25.0], [x + 3.999, 25.0], [x + 3.996, 28.998], [x + 0.004, 28.997], [x + 0.015, 27.0]]),
            ]
        })
        .collect();
    let pieces = by_height(&area, &floors, None);
    assert_eq!(pieces.len(), 5, "{:?}", pieces.iter().map(Region::area).collect::<Vec<_>>());
    tiles(&area, &pieces);
    // The tip taken off a notch's corner, 0.03 mm each way, goes with the
    // slot: no piece of its own, and less than a thousandth of a mm².
    let near = |a: f64, b: f64| (a - b).abs() < 1e-3;
    assert!(near(pieces[0].area(), 400.0), "{}", pieces[0].area());
    assert!(pieces[1..].iter().all(|p| near(p.area(), 16.0)));
    assert!(pieces.iter().all(|p| p.area() > 1.0));
}

/// One floor, whatever lies in it: holes drilled in it, a deeper pocket in
/// it, a ring round a hole right through. The area stays whole, as it is.
#[test]
fn one_floor_with_holes_or_a_deeper_pocket_in_it_stays_whole() {
    let area = Region::new(rect(0.0, 0.0, 40.0, 30.0));
    let drilled = difference(&area, &[Region::new(circle(10.0, 10.0, 2.0, 32)), Region::new(circle(30.0, 20.0, 3.0, 32))]);
    let pocketed = difference(&area, &[Region::new(rect(15.0, 10.0, 25.0, 20.0))]);
    for floors in [drilled, pocketed, vec![area.clone()], Vec::new()] {
        let pieces = by_height(&area, &floors, None);
        assert_eq!(pieces, vec![area.clone()]);
    }
    // A counterbore's floor, a ring round a hole right through.
    let bore = Region::new(circle(0.0, 0.0, 10.0, 64));
    let ring = difference(&bore, &[Region::new(circle(0.0, 0.0, 4.0, 64))]);
    assert_eq!(by_height(&bore, &ring, None), vec![bore.clone()]);
}

/// Two floors of one height apart, joined only over a deeper pocket: each
/// floor a piece, and the pocket's a piece between them.
#[test]
fn two_floors_joined_only_over_a_deeper_pocket_are_cut_in_three() {
    let area = union(&[Region::new(rect(0.0, 0.0, 20.0, 20.0)), Region::new(rect(20.0, 5.0, 30.0, 15.0)), Region::new(rect(30.0, 0.0, 50.0, 20.0))]).remove(0);
    let floors = [Region::new(rect(0.0, 0.0, 20.0, 20.0)), Region::new(rect(30.0, 0.0, 50.0, 20.0))];
    let pieces = by_height(&area, &floors, None);
    assert_eq!(pieces.len(), 3);
    tiles(&area, &pieces);
    let areas: Vec<f64> = pieces.iter().map(Region::area).collect();
    assert!(close(areas[0], 400.0) && close(areas[1], 100.0) && close(areas[2], 400.0), "{areas:?}");
    // Of the two floors as large, the one with the least point first.
    assert!(pieces[0].outer.iter().any(|p| close(p[0], 0.0)));
}

/// Of two floors apart, a hole drilled in one and a pocket inside the other
/// are each that floor's: the pieces are the two floors and what joins
/// them, and the hole and the pocket are no pieces of their own.
#[test]
fn what_one_floor_holds_all_round_is_that_floors() {
    let area = union(&[Region::new(rect(0.0, 0.0, 20.0, 20.0)), Region::new(rect(20.0, 5.0, 30.0, 15.0)), Region::new(rect(30.0, 0.0, 50.0, 20.0))]).remove(0);
    let floors = [
        difference(&Region::new(rect(0.0, 0.0, 20.0, 20.0)), &[Region::new(circle(10.0, 10.0, 3.0, 32))]).remove(0),
        difference(&Region::new(rect(30.0, 0.0, 50.0, 20.0)), &[Region::new(rect(36.0, 6.0, 44.0, 14.0))]).remove(0),
    ];
    let pieces = by_height(&area, &floors, None);
    assert_eq!(pieces.len(), 3, "{:?}", pieces.iter().map(Region::area).collect::<Vec<_>>());
    tiles(&area, &pieces);
    assert!(pieces.iter().all(|p| p.holes.is_empty()));
    let areas: Vec<f64> = pieces.iter().map(Region::area).collect();
    assert!(close(areas[0], 400.0) && close(areas[1], 100.0) && close(areas[2], 400.0), "{areas:?}");
}

/// An island that rises above the area, inside what joins two floors: a
/// hole of the piece it lies in.
#[test]
fn an_island_stays_a_hole_of_the_piece_it_lies_in() {
    let outer = union(&[Region::new(rect(0.0, 0.0, 20.0, 20.0)), Region::new(rect(20.0, 2.0, 40.0, 18.0)), Region::new(rect(40.0, 0.0, 60.0, 20.0))]).remove(0);
    let area = Region::with_holes(outer.outer.clone(), vec![crate::geom::fixtures::rect_cw(26.0, 6.0, 34.0, 14.0)]);
    let floors = [Region::new(rect(0.0, 0.0, 20.0, 20.0)), Region::new(rect(40.0, 0.0, 60.0, 20.0))];
    let pieces = by_height(&area, &floors, None);
    assert_eq!(pieces.len(), 3);
    tiles(&area, &pieces);
    assert_eq!(pieces.iter().map(|p| p.holes.len()).sum::<usize>(), 1);
    assert!(close(pieces[2].area(), 320.0 - 64.0) || close(pieces[1].area(), 320.0 - 64.0));
}

/// A floor that runs right round a hole of the area meets no wall but the
/// hole: still a piece, and the area given back.
#[test]
fn a_floor_round_the_areas_hole_is_a_piece() {
    // The area: a square with a pillar in it; floors: a ring round the
    // pillar, and a strip along the left wall; between them, deeper.
    let area = Region::with_holes(rect(0.0, 0.0, 40.0, 40.0), vec![crate::geom::fixtures::rect_cw(18.0, 18.0, 22.0, 22.0)]);
    let ring = Region::with_holes(rect(14.0, 14.0, 26.0, 26.0), vec![crate::geom::fixtures::rect_cw(18.0, 18.0, 22.0, 22.0)]);
    let strip = Region::new(rect(0.0, 0.0, 6.0, 40.0));
    let pieces = by_height(&area, &[ring, strip], None);
    assert_eq!(pieces.len(), 3);
    tiles(&area, &pieces);
}

/// The pieces come in the same order wherever each ring of the area and of
/// the floors starts.
#[test]
fn the_order_is_the_same_wherever_the_rings_start() {
    let (area, floors) = slot_and_notches(&[14.0, 22.0, 30.0]);
    let first = by_height(&area, &floors, None);
    for shift in [3, 7, 11] {
        let mut ring = area.outer.clone();
        ring.rotate_left(shift);
        let floors: Vec<Region> = floors
            .iter()
            .map(|f| {
                let mut r = f.outer.clone();
                r.rotate_left(shift % 4);
                Region::new(r)
            })
            .collect();
        let pieces = by_height(&Region::new(ring), &floors, None);
        let areas = |p: &[Region]| p.iter().map(|r| (r.area() * 1e6).round() as i64).collect::<Vec<_>>();
        let centres = |p: &[Region]| p.iter().map(|r| { let c = centre(r); ((c[0] * 1e6).round() as i64, (c[1] * 1e6).round() as i64) }).collect::<Vec<_>>();
        assert_eq!(areas(&pieces), areas(&first), "shifted {shift}");
        assert_eq!(centres(&pieces), centres(&first), "shifted {shift}");
    }
}

/// A floor that only touches what lies over the slot at a point, and floors
/// narrower than a sliver, make no piece.
#[test]
fn floors_too_thin_to_be_floors_make_no_piece() {
    let (area, _) = slot_and_notches(&[14.0, 30.0]);
    // Two strips 0.01 wide along the slot's walls.
    let thin = [Region::new(rect(20.0, 15.0, 28.0, 15.01)), Region::new(rect(20.0, 24.99, 28.0, 25.0))];
    assert_eq!(by_height(&area, &thin, None), vec![area.clone()]);
}

#[test]
fn pieces_that_do_not_make_one_area_are_not_joined() {
    let apart = [Region::new(rect(0.0, 0.0, 1.0, 1.0)), Region::new(rect(5.0, 0.0, 6.0, 1.0))];
    assert!(rejoined(&apart).is_none());
    // Two that share an edge are one.
    let beside = [Region::new(rect(0.0, 0.0, 1.0, 1.0)), Region::new(rect(1.0, 0.0, 2.0, 1.0))];
    let one = rejoined(&beside).unwrap();
    assert!(close(one.area(), 2.0));
}

fn area(key: &str, floor: f64) -> FlatArea {
    FlatArea {
        key: key.into(),
        outer: rect(0.0, 0.0, 1.0, 1.0),
        holes: Vec::new(),
        top: None,
        floor,
        open: false,
    }
}

fn letter(at: usize) -> String {
    ((b'A' + at as u8) as char).to_string()
}

#[test]
fn the_pieces_of_an_area_share_its_letter() {
    let areas = [
        area("t", 10.0),
        area("t2/p@1.00,2.00", 10.0),
        area("t2/p@3.00,2.00", 10.0),
        area("a", 8.0),
        area("b/p@1.00,1.00", 6.0),
        area("b/p@2.00,1.00", 6.0),
        area("b/p@3.00,1.00#2", 6.0),
        area("c", 4.0),
    ];
    let refs: Vec<&FlatArea> = areas.iter().collect();
    let letters = lettered(&refs, &|a| a.floor >= 10.0, letter);
    let called: Vec<&str> = letters.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(called, ["Top", "Top 2", "Top 2-1", "A", "B", "B1", "B2", "C"]);
    // As they would be with the area whole.
    let whole = [area("t", 10.0), area("t2", 10.0), area("a", 8.0), area("b", 6.0), area("c", 4.0)];
    let refs: Vec<&FlatArea> = whole.iter().collect();
    let called: Vec<String> = lettered(&refs, &|a| a.floor >= 10.0, letter).into_iter().map(|(_, l)| l).collect();
    assert_eq!(called, ["Top", "Top 2", "A", "B", "C"]);
    let pieces = [area("t/p@1.00,1.00", 10.0), area("t/p@2.00,1.00", 10.0), area("a", 8.0)];
    let refs: Vec<&FlatArea> = pieces.iter().collect();
    let called: Vec<String> = lettered(&refs, &|a| a.floor >= 10.0, letter).into_iter().map(|(_, l)| l).collect();
    assert_eq!(called, ["Top", "Top-1", "A"]);
}

#[test]
fn a_piece_knows_the_area_it_is_of() {
    assert_eq!(whole_of("area@1.00,2.00,3.00/p@4.00,5.00"), Some("area@1.00,2.00,3.00"));
    assert_eq!(whole_of("area@1.00,2.00,3.00#2/p@4.00,5.00#3"), Some("area@1.00,2.00,3.00#2"));
    assert_eq!(whole_of("area@1.00,2.00,3.00"), None);
}

fn cut_of(key: &str, region: Region, start: f64, depth: f64) -> AreaCut {
    AreaCut { key: key.into(), region, start, depth, open: false }
}

#[test]
fn pieces_cleared_alike_are_joined_and_others_are_not() {
    let (slot, floors) = slot_and_notches(&[22.0]);
    let pieces = by_height(&slot, &floors, None);
    assert_eq!(pieces.len(), 3);
    let keys = ["k/p@1.00,1.00", "k/p@2.00,2.00", "k/p@3.00,3.00"];
    let kept: Vec<FlatArea> = keys.iter().map(|k| area(k, 6.0)).chain([area("other", 3.0)]).collect();
    let cuts = |depths: [f64; 3]| -> Vec<AreaCut> {
        let mut out = vec![cut_of("other", Region::new(rect(0.0, 0.0, 1.0, 1.0)), 0.0, 7.0)];
        out.extend(keys.iter().zip(&pieces).zip(depths).map(|((k, p), d)| cut_of(k, p.clone(), 0.0, d)));
        out
    };
    let joined = joined_alike(cuts([4.0, 4.0, 4.0]), &kept);
    assert_eq!(joined.len(), 2);
    assert_eq!(joined[1].1, keys.to_vec());
    assert_eq!(joined[1].0.key, keys[0]);
    assert!(same_rings(&joined[1].0.region, &slot));
    // One cut deeper: none joined.
    let apart = joined_alike(cuts([4.0, 5.0, 4.0]), &kept);
    assert_eq!(apart.len(), 4);
    assert!(apart.iter().all(|(cut, keys)| keys == &vec![cut.key.clone()]));
    // One not cleared: none joined.
    let mut some = cuts([4.0, 4.0, 4.0]);
    some.pop();
    assert_eq!(joined_alike(some, &kept).len(), 3);
}

/// A part of many notches: a slot 400 long with 100 notches a side is cut
/// in well under a second. If this fails, bringing a part can hang the
/// page.
#[test]
fn many_notches_are_cut_quickly() {
    let xs: Vec<f64> = (0..100).map(|k| 12.0 + 4.0 * k as f64).collect();
    let mut ring: Vec<Point> = vec![[10.0, 15.0]];
    for &x in &xs {
        ring.extend([[x, 15.0], [x, 11.0], [x + 2.0, 11.0], [x + 2.0, 15.0]]);
    }
    ring.extend([[420.0, 15.0], [420.0, 25.0]]);
    for &x in xs.iter().rev() {
        ring.extend([[x + 2.0, 25.0], [x + 2.0, 29.0], [x, 29.0], [x, 25.0]]);
    }
    ring.push([10.0, 25.0]);
    let area = Region::new(ring);
    let floors: Vec<Region> = xs.iter().flat_map(|&x| [Region::new(rect(x, 11.0, x + 2.0, 15.0)), Region::new(rect(x, 25.0, x + 2.0, 29.0))]).collect();
    let started = std::time::Instant::now();
    let pieces = by_height(&area, &floors, None);
    let took = started.elapsed();
    assert_eq!(pieces.len(), 201);
    tiles_quickly(&area, &pieces);
    assert!(took.as_secs_f64() < if cfg!(debug_assertions) { 5.0 } else { 0.5 }, "{took:?}");
}

/// [`tiles`] without the overlap of every two pieces, for many.
fn tiles_quickly(area: &Region, pieces: &[Region]) {
    assert!(close(total(pieces), area.area()));
    assert!(same_rings(&rejoined(pieces).unwrap(), area));
}

/// An area whose floors lie apart but that cannot be cut into them is
/// told apart from one whose floors lie in one place: more pieces than
/// MOST_PIECES, and a hole of no area among its rings, give NotSplit, and
/// by_height keeps the area whole. If this fails, a level stays one though
/// its floors lie apart, and nobody is told.
#[test]
fn an_area_that_cannot_be_cut_into_its_floors_is_told_apart() {
    // A strip with islands at its height, as many as MOST_PIECES: with what
    // lies round them, a piece more.
    let count = MOST_PIECES;
    let area = Region::new(rect(0.0, 0.0, 3.0 * count as f64 + 3.0, 6.0));
    let islands: Vec<Region> = (0..count).map(|k| Region::new(rect(3.0 * k as f64 + 2.0, 2.0, 3.0 * k as f64 + 4.0, 4.0))).collect();
    assert_eq!(split(&area, &islands, None), Err(NotSplit));
    assert_eq!(by_height(&area, &islands, None), vec![area.clone()]);
    // One fewer: cut.
    let fewer = split(&area, &islands[1..], None).unwrap();
    assert_eq!(fewer.len(), count);
    // A hole ring of no area.
    let (slot, floors) = slot_and_notches(&[14.0, 30.0]);
    let flat = Region::with_holes(slot.outer.clone(), vec![vec![[20.0, 20.0], [22.0, 20.0], [21.0, 20.0]]]);
    assert_eq!(split(&flat, &floors, None), Err(NotSplit));
    // Floors in one place, or none: whole, and no fault.
    assert_eq!(split(&slot, &floors[..1], None), Ok(vec![slot.clone()]));
    assert_eq!(split(&slot, &[], None), Ok(vec![slot.clone()]));
    assert_eq!(not_split_note(1), "A level of the part could not be split into its separate floors: it is one level.");
    assert_eq!(not_split_note(3), "3 levels of the part could not be split into their separate floors: each is one level.");
}

/// Two floors that touch at one corner alone, in what lies over something
/// deeper: they are two floors, each a piece, and what lies round them a
/// piece, the area given back point for point; or the area stays whole, if
/// the cut cannot be made. Never pieces that do not tile it. If this fails,
/// floors meeting at a point make pieces that overlap or leave a gap.
#[test]
fn floors_that_touch_at_a_point_are_two_pieces_or_the_area_stays_whole() {
    for degrees in [0.0, 33.0] {
        let area = turned(&Region::new(rect(0.0, 0.0, 30.0, 20.0)), degrees);
        let floors = [turned(&Region::new(rect(5.0, 5.0, 15.0, 10.0)), degrees), turned(&Region::new(rect(15.0, 10.0, 25.0, 15.0)), degrees)];
        let pieces = split(&area, &floors, None).expect("whole, and not said to be apart");
        if pieces.len() == 1 {
            assert_eq!(pieces, vec![area.clone()], "turned {degrees}");
        } else {
            assert_eq!(pieces.len(), 3, "turned {degrees}");
            tiles(&area, &pieces);
        }
    }
}

/// Floors parted by a slit a micron wide, as the union of a face's
/// triangles leaves where the part is turned, are one floor and not apart;
/// so are two that share an edge, and one floor alone; floors parted by a
/// tenth of a mm are apart. If this fails, a
/// part turned is told that a level of it could not be split when its
/// floor is one.
#[test]
fn floors_parted_by_a_slit_are_not_apart() {
    for degrees in [0.0, 30.0] {
        let area = turned(&Region::new(rect(0.0, 0.0, 30.0, 20.0)), degrees);
        let two = |gap: f64| [turned(&Region::new(rect(5.0, 5.0, 15.0, 15.0)), degrees), turned(&Region::new(rect(15.0 + gap, 5.0, 25.0, 15.0)), degrees)];
        assert!(!super::floors::apart(&area, &two(0.000_001)), "turned {degrees}");
        assert!(!super::floors::apart(&area, &two(0.0)), "turned {degrees}");
        assert!(super::floors::apart(&area, &two(0.1)), "turned {degrees}");
        assert!(!super::floors::apart(&area, &two(0.0)[..1]), "turned {degrees}");
    }
}

/// An area whose ring has some thousands of points, as a round slot read
/// from a part does, with a dozen notches round it, the only floors of its
/// height: cut into them, each notch a piece and the slot one, the area
/// given back point for point, and quickly. The notches' inner edges are
/// the slot's own points, as a floor and its area read from the same
/// triangles have them. If this fails, a round part with notches hangs the
/// page or keeps its level whole.
#[test]
fn a_ring_of_thousands_of_points_with_a_dozen_floors_is_cut_quickly() {
    let sides = 10_000;
    let round = circle(0.0, 0.0, 50.0, sides);
    let out = |q: Point| [q[0] * 1.12, q[1] * 1.12];
    // Each notch spans 80 of the round's points, one every 30 degrees.
    let spans: Vec<(usize, usize)> = (0..12).map(|k| (k * sides / 12 + 100, k * sides / 12 + 180)).collect();
    let mut ring: Vec<Point> = Vec::new();
    let mut at = 0;
    while at < sides {
        match spans.iter().find(|(a, _)| *a == at) {
            Some(&(a, b)) => {
                ring.extend([round[a], out(round[a]), out(round[b])]);
                at = b;
            }
            None => {
                ring.push(round[at]);
                at += 1;
            }
        }
    }
    let area = Region::new(ring);
    let notches: Vec<Region> = spans
        .iter()
        .map(|&(a, b)| {
            let mut notch: Vec<Point> = round[a..=b].to_vec();
            notch.extend([out(round[b]), out(round[a])]);
            Region::new(notch)
        })
        .collect();
    let points: usize = area.rings().map(Vec::len).sum();
    assert!(points > 9000, "{points}");
    let started = std::time::Instant::now();
    let pieces = split(&area, &notches, None).expect("cut into its floors");
    let took = started.elapsed();
    eprintln!("{points} points, 12 floors: {took:?}");
    assert_eq!(pieces.len(), 13);
    tiles_quickly(&area, &pieces);
    assert!(took.as_secs_f64() < if cfg!(debug_assertions) { 10.0 } else { 1.0 }, "{took:?}");
}
