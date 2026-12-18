use super::*;
use crate::geom::fixtures::{circle, rect};

/// A floor `width` by `depth` with its lower left corner at the origin,
/// and notches in its walls: each `(from, to, deep, top)`, from x `from`
/// to `to`, `deep` into the wall, in the top wall or the bottom one.
/// Counter-clockwise.
fn notched(width: f64, depth: f64, notches: &[(f64, f64, f64, bool)]) -> Region {
    let mut ring: Vec<Point> = vec![[0.0, 0.0]];
    let mut below: Vec<_> = notches.iter().filter(|n| !n.3).collect();
    below.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &&(from, to, deep, _) in &below {
        ring.extend([[from, 0.0], [from, -deep], [to, -deep], [to, 0.0]]);
    }
    ring.extend([[width, 0.0], [width, depth]]);
    let mut above: Vec<_> = notches.iter().filter(|n| n.3).collect();
    above.sort_by(|a, b| b.0.total_cmp(&a.0));
    for &&(from, to, deep, _) in &above {
        ring.extend([[to, depth], [to, depth + deep], [from, depth + deep], [from, depth]]);
    }
    ring.push([0.0, depth]);
    Region::new(ring)
}

fn total(regions: &[Region]) -> f64 {
    regions.iter().map(Region::area).sum()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Turned by `degrees` about the origin.
fn turned(region: &Region, degrees: f64) -> Region {
    let (s, c) = degrees.to_radians().sin_cos();
    let turn = |ring: &Vec<Point>| ring.iter().map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c]).collect();
    Region::with_holes(turn(&region.outer), region.holes.iter().map(turn).collect())
}

/// The rings of a region as sets of edges, each ring from its least point,
/// the holes in order: two regions alike are the same rings.
fn edges(region: &Region) -> Vec<Vec<(u64, u64, u64, u64)>> {
    let bits = |p: Point| (p[0].to_bits(), p[1].to_bits());
    let mut out: Vec<Vec<(u64, u64, u64, u64)>> = region
        .rings()
        .map(|ring| {
            let mut ring = ring.clone();
            if ring_area(&ring) < 0.0 {
                ring.reverse();
            }
            let mut e: Vec<_> = (0..ring.len())
                .map(|k| {
                    let (a, b) = (bits(ring[k]), bits(ring[(k + 1) % ring.len()]));
                    (a.0, a.1, b.0, b.1)
                })
                .collect();
            e.sort();
            e
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_notch_is_split_off_at_its_mouth() {
    let floor = notched(60.0, 20.0, &[(10.0, 14.0, 6.0, true)]);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    assert!(close(pieces[0].area(), 1200.0), "the floor first: {}", pieces[0].area());
    assert!(close(pieces[1].area(), 24.0));
    // Cut straight across the mouth, from corner to corner.
    assert!(pieces[1].outer.contains(&[10.0, 20.0]) && pieces[1].outer.contains(&[14.0, 20.0]));
    assert!(pieces[0].outer.contains(&[10.0, 20.0]) && pieces[0].outer.contains(&[14.0, 20.0]));
    assert_eq!(pieces[0].outer.len(), 6);
    // Each ring wound as an outer ring is.
    assert!(pieces.iter().all(|p| ring_area(&p.outer) > 0.0));
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
}

#[test]
fn fourteen_notches_along_a_floor_are_fourteen_pieces_after_it() {
    let mut notches = Vec::new();
    for k in 0..7 {
        let x = 8.0 + 16.0 * k as f64;
        notches.push((x, x + 3.0, 4.0, true));
        notches.push((x + 6.0, x + 8.5, 5.0, false));
    }
    let floor = notched(120.0, 24.0, &notches);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 15);
    assert!(close(pieces[0].area(), 120.0 * 24.0));
    assert!(close(total(&pieces), floor.area()));
    // The notches in the order the floor's ring comes to them: along the
    // bottom left to right, then along the top right to left.
    let at: Vec<f64> = pieces[1..].iter().map(|p| p.outer.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min)).collect();
    let mut along: Vec<f64> = notches.iter().filter(|n| !n.3).map(|n| n.0).collect();
    along.extend(notches.iter().filter(|n| n.3).rev().map(|n| n.0));
    assert_eq!(at, along);
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
    // The same twice.
    assert_eq!(split_at_necks(&floor, &[]), pieces);
}

#[test]
fn ranked_the_pieces_come_in_the_same_order_wherever_the_rings_start() {
    // A floor with notches in both walls, and an island with a bay: its
    // rings started at each of their points, and its holes in either order.
    let island: Vec<Point> = vec![[20.0, 10.0], [20.0, 14.0], [26.0, 14.0], [26.0, 10.0]];
    let other: Vec<Point> = vec![[40.0, 8.0], [40.0, 15.0], [43.0, 15.0], [43.0, 12.0], [45.0, 12.0], [45.0, 15.0], [48.0, 15.0], [48.0, 8.0]];
    let outer = notched(60.0, 20.0, &[(10.0, 14.0, 6.0, true), (30.0, 33.0, 4.0, true), (50.0, 53.0, 3.0, false)]).outer;
    let rank = |q: Point| ((q[0] * 100.0).round() as i64, (q[1] * 100.0).round() as i64);
    let pieces_of = |region: &Region| -> Vec<Vec<(i64, i64)>> {
        let mut out: Vec<Vec<(i64, i64)>> = split_at_necks_ranked(region, &[], &rank).iter().map(|p| {
            let mut points: Vec<(i64, i64)> = p.outer.iter().map(|q| rank(*q)).collect();
            points.sort();
            points
        }).collect();
        out.iter_mut().for_each(|p| p.dedup());
        out
    };
    let square = pieces_of(&Region::with_holes(outer.clone(), vec![island.clone(), other.clone()]));
    assert_eq!(square.len(), 5, "{square:?}");
    let from = |ring: &[Point], k: usize| -> Vec<Point> { (0..ring.len()).map(|i| ring[(k + i) % ring.len()]).collect() };
    for k in 0..outer.len() {
        for j in [1, 3] {
            let holes = if k % 2 == 0 { vec![from(&island, j), from(&other, j + k)] } else { vec![from(&other, j), from(&island, k)] };
            assert_eq!(pieces_of(&Region::with_holes(from(&outer, k), holes)), square, "the outer ring from its point {k}");
        }
    }
}

#[test]
fn a_turned_notched_floor_splits_as_it_does_square() {
    let floor = turned(&notched(60.0, 20.0, &[(10.0, 14.0, 6.0, true), (40.0, 43.0, 3.0, false)]), 33.0);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 3);
    assert!((pieces[0].area() - 1200.0).abs() < 1e-6);
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
}

#[test]
fn a_bay_wider_than_half_the_floor_stays_whole() {
    // Rule 1: the floor is 20 wide, a circle 20 across fits in it.
    let wide = notched(60.0, 20.0, &[(20.0, 30.5, 8.0, true)]);
    assert_eq!(split_at_necks(&wide, &[]).len(), 1);
    let narrower = notched(60.0, 20.0, &[(20.0, 29.5, 8.0, true)]);
    assert_eq!(split_at_necks(&narrower, &[]).len(), 2);
    // Whole, it is given back as it is.
    assert_eq!(split_at_necks(&wide, &[]), vec![wide]);
}

#[test]
fn a_shallow_step_in_a_wall_stays_whole() {
    // Rule 2: the notch is at least half as deep as its mouth is wide.
    assert_eq!(split_at_necks(&notched(60.0, 20.0, &[(10.0, 14.0, 1.9, true)]), &[]).len(), 1);
    assert_eq!(split_at_necks(&notched(60.0, 20.0, &[(10.0, 14.0, 2.1, true)]), &[]).len(), 2);
    // A step along a wall has a corner at one end only.
    let stepped = Region::new(vec![[0.0, 0.0], [60.0, 0.0], [60.0, 21.0], [30.0, 21.0], [30.0, 20.0], [0.0, 20.0]]);
    assert_eq!(split_at_necks(&stepped, &[]).len(), 1);
}

#[test]
fn a_tapering_floor_stays_whole_and_one_with_shoulders_is_split() {
    // Rule 3: no corners, no cut. The wall bends by 11° where it tapers.
    let tapering = Region::new(vec![
        [0.0, 0.0], [40.0, 0.0], [80.0, 8.0], [120.0, 8.0], [120.0, 12.0], [80.0, 12.0], [40.0, 20.0], [0.0, 20.0],
    ]);
    assert_eq!(split_at_necks(&tapering, &[]).len(), 1);
    let shouldered = Region::new(vec![
        [0.0, 0.0], [40.0, 0.0], [40.0, 8.0], [120.0, 8.0], [120.0, 12.0], [40.0, 12.0], [40.0, 20.0], [0.0, 20.0],
    ]);
    let pieces = split_at_necks(&shouldered, &[]);
    assert_eq!(pieces.len(), 2);
    assert!(close(pieces[0].area(), 800.0) && close(pieces[1].area(), 320.0));
}

/// A floor with a notch 6 wide and 10 deep in its top wall, whose mouth's
/// corners are rounded to a radius of 1.5 in `steps` straight pieces.
fn rounded_notch(steps: usize) -> Region {
    let arc = |centre: Point, from: f64, to: f64| -> Vec<Point> {
        (0..=steps)
            .map(|k| {
                let a = (from + (to - from) * k as f64 / steps as f64).to_radians();
                [centre[0] + 1.5 * a.cos(), centre[1] + 1.5 * a.sin()]
            })
            .collect()
    };
    let mut ring: Vec<Point> = vec![[0.0, 0.0], [60.0, 0.0], [60.0, 20.0]];
    ring.extend(arc([27.5, 21.5], -90.0, -180.0));
    ring.extend([[26.0, 30.0], [20.0, 30.0]]);
    ring.extend(arc([18.5, 21.5], 0.0, -90.0));
    ring.push([0.0, 20.0]);
    Region::new(ring)
}

#[test]
fn a_rounded_corner_is_cut_where_the_mouth_is_narrowest() {
    let floor = rounded_notch(6);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    let notch = &pieces[1];
    // Across the notch where its walls end, the roundings left with the floor.
    let lowest = notch.outer.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min);
    assert!(close(lowest, 21.5), "{notch:?}");
    assert!(close(notch.area(), 6.0 * 8.5));
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
}

/// Two floors 20 square, their middles 20 + `long` apart, joined by a neck
/// 4 wide and `long` long.
fn dumbbell(long: f64) -> Region {
    let x = 20.0 + long;
    Region::new(vec![
        [0.0, 0.0], [20.0, 0.0], [20.0, 8.0], [x, 8.0], [x, 0.0], [x + 20.0, 0.0],
        [x + 20.0, 20.0], [x, 20.0], [x, 12.0], [20.0, 12.0], [20.0, 20.0], [0.0, 20.0],
    ])
}

#[test]
fn a_neck_between_two_floors_is_cut_at_each_mouth() {
    // Rule 4: two floors and the neck.
    let floor = dumbbell(10.0);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 3, "{pieces:?}");
    let mut areas: Vec<f64> = pieces.iter().map(Region::area).collect();
    areas.sort_by(f64::total_cmp);
    assert!(close(areas[0], 40.0) && close(areas[1], 400.0) && close(areas[2], 400.0));
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
}

#[test]
fn a_neck_shorter_than_it_is_wide_is_cut_once_across_its_middle() {
    let floor = dumbbell(3.0);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    assert!(close(pieces[0].area(), 400.0 + 6.0) && close(pieces[1].area(), 400.0 + 6.0));
    // From the middle of one wall to the middle of the other.
    assert!(pieces.iter().all(|p| p.outer.contains(&[21.5, 8.0]) && p.outer.contains(&[21.5, 12.0])));
    // Joined again, the points put on the walls are gone.
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
}

#[test]
fn a_short_neck_beside_an_island_is_cut_once_and_the_island_kept() {
    // The left floor holds an island 5 by 8 that stands 3 from the neck's
    // mouth: the neck is cut once across its middle as without it, and the
    // island stays a hole of the left piece.
    let mut floor = dumbbell(3.0);
    floor.holes.push(crate::geom::fixtures::rect_cw(12.0, 6.0, 17.0, 14.0));
    for degrees in [0.0, 33.0] {
        let floor = turned(&floor, degrees);
        let pieces = split_at_necks(&floor, &[]);
        assert_eq!(pieces.len(), 2, "turned {degrees}: {pieces:?}");
        let mut areas: Vec<(f64, usize)> = pieces.iter().map(|p| (p.area(), p.holes.len())).collect();
        areas.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(close(areas[0].0, 406.0 - 40.0) && areas[0].1 == 1, "turned {degrees}: {areas:?}");
        assert!(close(areas[1].0, 406.0) && areas[1].1 == 0, "turned {degrees}: {areas:?}");
        assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
    }
}

#[test]
fn a_slot_and_its_rounded_end_stay_whole() {
    // Rule 5: a slot's rounded end has no corners.
    let mut slot: Vec<Point> = vec![[0.0, 0.0], [40.0, 0.0]];
    slot.extend((1..16).map(|k| {
        let a = (-90.0 + 180.0 * k as f64 / 16.0f64).to_radians();
        [40.0 + 3.0 * a.cos(), 3.0 + 3.0 * a.sin()]
    }));
    slot.extend([[40.0, 6.0], [0.0, 6.0]]);
    assert_eq!(split_at_necks(&Region::new(slot), &[]).len(), 1);
}

#[test]
fn a_passage_between_an_island_and_a_wall_stays_whole() {
    // Rule 5: a cut has both its ends on one ring. The island leaves a
    // passage 3 wide along the bottom wall and 20 elsewhere.
    let floor = Region::with_holes(rect(0.0, 0.0, 60.0, 50.0), vec![crate::geom::fixtures::rect_cw(20.0, 3.0, 40.0, 30.0)]);
    assert_eq!(split_at_necks(&floor, &[]).len(), 1);
}

#[test]
fn a_bay_in_an_island_is_split_off_across_its_mouth() {
    // The island 20 by 20 has a bay 4 wide and 8 deep cut in from its top.
    let island: Vec<Point> = vec![[20.0, 10.0], [20.0, 30.0], [28.0, 30.0], [28.0, 22.0], [32.0, 22.0], [32.0, 30.0], [40.0, 30.0], [40.0, 10.0]];
    assert!(ring_area(&island) < 0.0);
    let floor = Region::with_holes(rect(0.0, 0.0, 60.0, 40.0), vec![island]);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    assert!(close(pieces[1].area(), 32.0) && pieces[1].holes.is_empty());
    assert_eq!(pieces[0].holes.len(), 1);
    assert!(close(pieces[0].area(), floor.area() - 32.0));
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
}

#[test]
fn a_mouth_with_a_deeper_shape_across_it_stays_whole() {
    let floor = notched(60.0, 20.0, &[(10.0, 14.0, 6.0, true)]);
    // A hole across the mouth's line.
    let across = Region::new(circle(12.0, 20.0, 1.0, 32));
    assert_eq!(split_at_necks(&floor, &[across]).len(), 1);
    // One wholly in the notch, or in the floor, changes nothing.
    let within = Region::new(circle(12.0, 23.0, 1.0, 32));
    let elsewhere = Region::new(circle(40.0, 10.0, 3.0, 32));
    assert_eq!(split_at_necks(&floor, &[within, elsewhere]).len(), 2);
    // A deeper notch just as wide lies along the line, not across it.
    let deeper = Region::new(rect(10.0, 20.0, 14.0, 26.0));
    assert_eq!(split_at_necks(&floor, &[deeper]).len(), 2);
}

#[test]
fn a_notch_narrower_than_any_tool_is_still_a_piece() {
    // Rule 6.
    let floor = notched(60.0, 20.0, &[(10.0, 10.4, 0.6, true)]);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 2);
    assert!(close(pieces[1].area(), 0.24));
}

#[test]
fn the_length_of_a_line_inside_a_region() {
    let square = Region::with_holes(rect(0.0, 0.0, 10.0, 10.0), vec![crate::geom::fixtures::rect_cw(4.0, 4.0, 6.0, 6.0)]);
    assert!(close(length_inside([-5.0, 5.0], [15.0, 5.0], &square), 8.0));
    assert!(close(length_inside([-5.0, 20.0], [15.0, 20.0], &square), 0.0));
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
    let floor = notched(60.0, 20.0, &[(10.0, 14.0, 6.0, true), (40.0, 43.0, 3.0, false)]);
    let pieces = split_at_necks(&floor, &[]);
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
    assert_eq!(edges(&joined[1].0.region), edges(&floor));
    // One cut deeper: none joined.
    let apart = joined_alike(cuts([4.0, 5.0, 4.0]), &kept);
    assert_eq!(apart.len(), 4);
    assert!(apart.iter().all(|(cut, keys)| keys == &vec![cut.key.clone()]));
    // One not cleared: none joined.
    let mut some = cuts([4.0, 4.0, 4.0]);
    some.pop();
    assert_eq!(joined_alike(some, &kept).len(), 3);
}


#[test]
fn a_corner_is_not_undone_by_the_next_corner_round() {
    // The notch is as deep as it is wide, and as far from the floor's own
    // corner: the corners at its far end and at the floor's end turn the
    // other way, and are no part of the corners at its mouth.
    let floor = Region::new(vec![
        [28.0, 5.0], [40.0, 5.0], [40.0, 1.0], [44.0, 1.0], [44.0, 5.0], [48.0, 5.0], [48.0, 25.0], [28.0, 25.0],
    ]);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 2);
    assert!(close(pieces[1].area(), 16.0));
}

/// A floor 200 by 30 with seven notches 5 wide in each of its long walls,
/// 6 deep, each corner of each mouth rounded to a radius of 1 in 8 straight
/// pieces: many corners, of many points.
fn rounded_comb() -> Region {
    let arc = |centre: Point, from: f64, to: f64| -> Vec<Point> {
        (0..=8)
            .map(|k| {
                let a = (from + (to - from) * k as f64 / 8.0).to_radians();
                [centre[0] + a.cos(), centre[1] + a.sin()]
            })
            .collect()
    };
    let mut ring: Vec<Point> = vec![[0.0, 0.0]];
    for k in 0..7 {
        let x = 10.0 + 27.0 * k as f64;
        ring.extend(arc([x - 1.0, -1.0], 90.0, 0.0));
        ring.extend([[x, -6.0], [x + 5.0, -6.0]]);
        ring.extend(arc([x + 6.0, -1.0], 180.0, 90.0));
    }
    ring.extend([[200.0, 0.0], [200.0, 30.0]]);
    for k in (0..7).rev() {
        let x = 20.0 + 27.0 * k as f64;
        ring.extend(arc([x + 6.0, 31.0], -90.0, -180.0));
        ring.extend([[x + 5.0, 36.0], [x, 36.0]]);
        ring.extend(arc([x - 1.0, 31.0], 0.0, -90.0));
    }
    ring.push([0.0, 30.0]);
    Region::new(ring)
}

#[test]
fn fourteen_notches_with_rounded_mouths_are_each_split_off() {
    let floor = rounded_comb();
    assert!(ring_area(&floor.outer) > 0.0);
    let pieces = split_at_necks(&floor, &[]);
    assert_eq!(pieces.len(), 15);
    // Each notch cut across where its walls end, 5 by 5.
    for notch in &pieces[1..] {
        assert!((notch.area() - 25.0).abs() < 1e-6, "{}", notch.area());
    }
    assert_eq!(edges(&rejoined(&pieces).unwrap()), edges(&floor));
}

/// A floor 200 by 40 whose long walls are cut into `teeth` notches each,
/// side by side, each half as wide as its pitch and as deep as wide.
fn toothed(teeth: usize) -> Region {
    let pitch = 200.0 / (teeth as f64 + 1.0);
    let (w, deep) = (pitch / 2.0, pitch / 2.0);
    let notches: Vec<(f64, f64, f64, bool)> = (0..teeth)
        .flat_map(|k| {
            let x = pitch * (k as f64 + 0.75);
            [(x, x + w, deep, true), (x, x + w, deep, false)]
        })
        .collect();
    notched(200.0, 40.0, &notches)
}

/// A floor 200 by 120 with a bite of `points` points out of its top wall,
/// a half circle 40 across, and an island of `points` points, a circle 30
/// across: walls curved in fine steps.
fn curved(points: usize) -> Region {
    let mut ring: Vec<Point> = vec![[0.0, 0.0], [200.0, 0.0], [200.0, 120.0], [120.0, 120.0]];
    ring.extend((1..points).map(|k| {
        let a = std::f64::consts::PI * k as f64 / points as f64;
        [100.0 + 20.0 * a.cos(), 120.0 - 20.0 * a.sin()]
    }));
    ring.extend([[80.0, 120.0], [0.0, 120.0]]);
    let mut island = circle(60.0, 50.0, 15.0, points);
    if ring_area(&island) > 0.0 {
        island.reverse();
    }
    Region::with_holes(ring, vec![island])
}

/// A floor 300 by 300 with `holes` islands of 64 points in rows, and a
/// notch in each wall.
fn with_holes(holes: usize) -> Region {
    let side = (holes as f64).sqrt().ceil() as usize;
    let pitch = 280.0 / side as f64;
    let islands: Vec<Vec<Point>> = (0..holes)
        .map(|k| {
            let (i, j) = (k % side, k / side);
            let mut c = circle(10.0 + pitch * (i as f64 + 0.5), 10.0 + pitch * (j as f64 + 0.5), pitch / 4.0, 64);
            if ring_area(&c) > 0.0 {
                c.reverse();
            }
            c
        })
        .collect();
    let outer = notched(300.0, 300.0, &[(100.0, 104.0, 6.0, true), (200.0, 203.0, 5.0, false)]).outer;
    Region::with_holes(outer, islands)
}

/// An area whose search would take more than [`MOST_WORK`] stays whole, in
/// well under a second where it took tens of seconds before (400 teeth a
/// side, 43 s): many small teeth, long walls curved in fine steps, a great
/// many islands. The comb of 14 rounded notches is split within a tenth of
/// the most. If this fails, bringing a part can hang the page.
#[test]
fn the_search_of_an_area_is_bounded() {
    for (name, region) in [("400 teeth a side", toothed(400)), ("1500 teeth a side", toothed(1500)), ("curved walls of 4000 points", curved(4000)), ("400 holes", with_holes(400))] {
        let at = std::time::Instant::now();
        let (pieces, work) = split_within(&region, &[], MOST_WORK, None);
        let took = at.elapsed();
        assert!(took.as_secs_f64() < 10.0, "{name}: {took:?}");
        assert!(work <= MOST_WORK + MOST_WORK / 10, "{name}: work {work}");
        if work > MOST_WORK {
            assert_eq!(pieces, vec![region.clone()], "{name}: whole past the most");
        }
    }
    let (pieces, work) = split_within(&rounded_comb(), &[], MOST_WORK, None);
    assert_eq!(pieces.len(), 15);
    assert!(work < MOST_WORK / 10, "work {work}");
    // With less to spend than it takes, whole; the same area the same.
    assert_eq!(split_within(&rounded_comb(), &[], work / 2, None).0, vec![rounded_comb()]);
    assert_eq!(split_within(&rounded_comb(), &[], MOST_WORK, None), (pieces, work));
}

#[test]
#[ignore = "a measure, run by hand in release"]
fn speed_of_the_search_measured() {
    for (name, region) in [
        ("comb of 14 rounded notches", rounded_comb()),
        ("100 teeth a side", toothed(100)),
        ("400 teeth a side", toothed(400)),
        ("1500 teeth a side", toothed(1500)),
        ("curved walls of 1000 points", curved(1000)),
        ("curved walls of 4000 points", curved(4000)),
        ("100 holes", with_holes(100)),
        ("400 holes", with_holes(400)),
    ] {
        let points: usize = region.rings().map(Vec::len).sum();
        let at = std::time::Instant::now();
        let (pieces, work) = split_within(&region, &[], MOST_WORK, None);
        eprintln!("{name}: {points} points, {} pieces, work {work}, {:?}", pieces.len(), at.elapsed());
    }
}

#[test]
fn a_point_on_a_cut_line_lies_in_one_piece() {
    // What finds the piece a point lies in finds one, as it found the area.
    let floor = turned(&notched(60.0, 20.0, &[(10.0, 14.0, 6.0, true)]), 21.0);
    let pieces = split_at_necks(&floor, &[]);
    let (s, c) = 21f64.to_radians().sin_cos();
    for k in 1..40 {
        let x = 10.0 + 4.0 * k as f64 / 40.0;
        let at = [x * c - 20.0 * s, x * s + 20.0 * c];
        assert_eq!(pieces.iter().filter(|p| p.contains(at)).count(), 1, "{at:?}");
    }
}
