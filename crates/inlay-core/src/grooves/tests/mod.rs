pub(crate) mod shapes;

use std::f64::consts::{PI, TAU};

use super::*;
use shapes::{bar, cut, from_nearest, moved, three, Section, Stretch, LONG, R, ROUND};

/// How far the middle lies off the angle it is to have, square to the groove, in mm.
fn off_by(g: &Groove, radius: f64, angle: impl Fn(f64) -> f64) -> f64 {
    let (from, to) = (g.middle[0][0], g.middle[g.middle.len() - 1][0]);
    (0..=200).map(|i| {
        let [x, w] = at(&g.middle, f64::from(i) / 200.0);
        let slant = (angle((x + 1e-4).min(to)) - angle((x - 1e-4).max(from))) * radius / ((x + 1e-4).min(to) - (x - 1e-4).max(from));
        from_nearest(1, w - angle(x)).abs() * radius / slant.hypot(1.0)
    }).fold(0.0, f64::max)
}

fn found(part: &[Triangle]) -> Vec<Groove> {
    let found = grooves_of(part).unwrap();
    assert_eq!(found.cannot, []);
    found.grooves
}

fn one(part: &[Triangle]) -> Groove {
    let mut grooves = found(part);
    assert_eq!(grooves.len(), 1, "{grooves:?}");
    grooves.remove(0)
}

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

/// The ends of a middle along the bar.
fn ends(g: &Groove) -> [f64; 2] {
    [g.middle[0][0], g.middle[g.middle.len() - 1][0]]
}

#[test]
fn three_grooves_are_found_from_face_to_face_either_hand_and_more_than_a_turn_long() {
    for lead in [60.0, 20.0, -20.0, 7.0] {
        let grooves = found(&three(lead));
        assert_eq!(grooves.len(), 3, "lead {lead}");
        for g in &grooves {
            let start = (0..3).map(|i| f64::from(i) * TAU / 3.0).min_by(|a, b| {
                let off = |s: &f64| from_nearest(1, g.middle[0][1] - s).abs();
                off(a).total_cmp(&off(b))
            });
            let off = off_by(g, R, |x| start.unwrap() + x * TAU / lead);
            assert!(off < 0.02, "lead {lead}: off by {off}");
            assert!(near(ends(g)[0], 0.0, 1e-6) && near(ends(g)[1], 20.0, 1e-6) && g.open == [true, true], "{g:?}");
            let turned = g.middle[g.middle.len() - 1][1] - g.middle[0][1];
            assert!(near(turned, 20.0 * TAU / lead, 0.01), "lead {lead}: turned {turned}");
            assert!(near(g.length, 20.0f64.hypot(turned * (R - 0.05)), 0.002 * g.length) && near(g.depth, 0.4, 0.01), "{g:?}");
            assert!(g.is_like(&grooves[0]));
        }
        assert!(grooves[0].middle.iter().all(|[x, w]| (0..3).filter(|i| grooves[*i].holds([*x, 4.6 * w.cos(), 4.6 * w.sin()])).eq([0])));
        assert!(!grooves.iter().any(|g| g.holds([10.0, R * (PI / 3.0 + 10.0 * TAU / lead).cos(), R * (PI / 3.0 + 10.0 * TAU / lead).sin()])));
    }
}

#[test]
fn each_section_has_its_width_and_depth() {
    for (section, deep, wide) in [(Section::Ball(1.0), 0.4, 1.52), (Section::V, 0.6, 1.1), (Section::Flat(1.2), 0.6, 1.2)] {
        let half = 0.6 / R;
        let round = [(-half, half, 28), (half, PI, 150), (PI, TAU - half, 150)];
        let along = |x: f64| x * TAU / 40.0;
        let square = (1.0 + (TAU * R / 40.0).powi(2)).sqrt();
        let flat = matches!(section, Section::Flat(_));
        let (round, square) = if flat { (&round[..], 1.0) } else { (ROUND, square) };
        let g = one(&bar(LONG, round, along, |_, a| cut(section, deep, R, from_nearest(1, a) * R / square)));
        // The flat one is 1.2 wide round the bar at the land, so less so square to it and at its floor.
        let wide = if flat { wide * (R - deep) / R / (1.0 + (TAU * (R - deep) / 40.0).powi(2)).sqrt() } else { wide };
        assert!(near(g.width, wide, 0.02) && near(g.depth, deep, 0.01), "{section:?}: {} for {wide}, {}", g.width, g.depth);
        assert!(off_by(&g, R, along) < 0.02);
    }
}

#[test]
fn a_shallow_groove_is_found_however_steeply_it_goes_round() {
    for (ball, deep) in [(0.5, 0.4), (1.0, 0.4), (1.0, 0.2), (1.5, 0.1)] {
        for lead in [6.0, 10.5, -13.5, 20.0, 31.0, 40.0] {
            let along = |x: f64| x * TAU / lead;
            let square = (1.0 + (TAU * R / lead).powi(2)).sqrt();
            let g = one(&bar(LONG, ROUND, along, |_, a| cut(Section::Ball(ball), deep, R, from_nearest(1, a) * R / square)));
            assert!(near(g.depth, deep, 0.01) && off_by(&g, R, along) < 0.02, "{ball} {deep} a turn in {lead}: {}", g.depth);
        }
    }
}

#[test]
fn a_groove_that_bends_near_its_end_or_follows_the_end_is_found_from_the_very_end() {
    let bends = |x: f64| if x < 2.0 { x * TAU / 30.0 } else { 2.0 * TAU / 30.0 + (x - 2.0) * TAU / 60.0 };
    let steady = |x: f64| x * TAU / 25.0;
    let level = |_: f64| R;
    let chamfer = |x: f64| R - (1.0 - x / 1.5).max(0.0);
    let tip = |x: f64| R - 2.0 + (4.0 - (2.0 - x.min(2.0)).powi(2)).sqrt();
    // The way of the groove's middle in the sheet, on past both of the bar's ends.
    let off = |turn: &dyn Fn(f64) -> f64, x: f64, a: f64| {
        let way = [-9.0, 2.0, 29.0].map(|x| [x, turn(x) * R]);
        way.windows(2).map(|w| point_segment_distance([x, (a + turn(x)) * R], w[0], w[1])).fold(f64::MAX, f64::min)
    };
    let turns: [(&str, &dyn Fn(f64) -> f64, &dyn Fn(f64) -> f64); 3] = [("bends", &bends, &level), ("chamfer", &steady, &chamfer), ("tip", &steady, &tip)];
    for (name, turn, land) in turns {
        let along = [(0.0, 0.2, 20), (0.2, 2.0, 36), (2.0, 20.0, 90)];
        let g = one(&bar(&along, ROUND, turn, |x, a| cut(Section::Ball(1.0), 0.4, land(x), off(turn, x, a))));
        let off = off_by(&g, R, turn);
        assert!(off < 0.02 && near(ends(&g)[0], 0.0, 0.011) && g.open == [true, true], "{name}: off by {off}, {:?}, {:?}", ends(&g), g.open);
    }
}

#[test]
fn a_middle_ends_where_the_widest_round_tool_stands_in_a_closed_end() {
    // Ends round square to the groove, one in a slanted groove, one along the bar.
    for lead in [25.0, f64::INFINITY] {
        let slope = TAU * R / lead;
        let square = slope.hypot(1.0);
        let turn = |x: f64| x * TAU / lead;
        let g = one(&bar(&[(0.0, 20.0, 400)], ROUND, |_| 0.0, |x, a| {
            // How far along the groove from its middle place, and beside it.
            let (dx, dy) = (x - 10.0, from_nearest(1, a - turn(x)) * R + (x - 10.0) * slope);
            let (along, off) = ((dx + dy * slope) / square, (dy - dx * slope) / square);
            cut(Section::Ball(1.0), 0.4, R, off.hypot((along.abs() - 5.0).max(0.0)))
        }));
        let [from, to] = ends(&g);
        assert!(near(from, 10.0 - 5.0 / square, 0.03) && near(to, 10.0 + 5.0 / square, 0.03) && g.open == [false, false], "{from} {to} {:?}", g.open);
        let off = off_by(&g, R, turn);
        assert!(off < 0.02 && near(g.length, 10.0 + g.width, 0.1), "lead {lead}: off by {off}, {} long, {} wide", g.length, g.width);
    }
}

#[test]
fn a_groove_on_a_cone_is_one_and_one_across_a_step_two() {
    let turn = |x: f64| x * TAU / 50.0;
    let cone = one(&bar(LONG, ROUND, turn, |x, a| cut(Section::Ball(1.0), 0.4, 5.0 - x / 10.0, a * 4.0)));
    assert!(off_by(&cone, 4.0, turn) < 0.02 && cone.open == [true, true]);

    // As deep under each land, and with a floor that goes level over the step.
    let step = |x: f64| if x < 9.0 { 5.0 } else { 4.0 };
    let deep: [(&dyn Fn(f64) -> f64, [f64; 2], bool); 2] = [(&|_| 0.4, [0.4, 0.4], false), (&|x| step(x) - 3.4, [1.6, 0.6], true)];
    for (deep, depths, open) in deep {
        let mut two = found(&bar(&[(0.0, 9.0, 45), (9.0, 20.0, 55)], ROUND, turn, |x, a| cut(Section::V, deep(x), step(x), a * 4.0)));
        two.sort_by(|a, b| ends(a)[0].total_cmp(&ends(b)[0]));
        assert_eq!(two.iter().map(|g| (g.open, ends(g)[0].round(), ends(g)[1].round())).collect::<Vec<_>>(), [([true, true], 0.0, 9.0), ([open, true], 9.0, 20.0)]);
        assert!(two.iter().zip(depths).all(|(g, depth)| near(g.depth, depth, 0.02) && off_by(g, step(ends(g)[0]), turn) < 0.02), "{two:?}");
    }
}

#[test]
fn a_hole_is_no_groove_and_one_through_a_groove_leaves_it_whole() {
    let turn = |x: f64| x * TAU / 40.0;
    let along = [(0.0, 8.0, 40), (8.0, 8.6, 6), (8.6, 12.0, 17), (12.0, 13.5, 8), (13.5, 20.0, 33)];
    let round = [(-0.06, 0.06, 8), (0.06, 1.8, 100), (1.8, 2.2, 20), (2.2, TAU - 0.06, 240)];
    let part = bar(&along, &round, turn, |x, a| {
        // One through the groove, and one beside the step at 12 mm.
        let through = (8.0..8.6).contains(&x) && a.abs() < 0.06;
        let beside = (12.0..13.5).contains(&x) && (1.8..2.2).contains(&a);
        if through || beside { 4.0 } else { cut(Section::Ball(1.0), 0.4, if x < 12.0 { R } else { 6.0 }, from_nearest(1, a) * R) }
    });
    let mut grooves = found(&part);
    grooves.sort_by(|a, b| ends(a)[0].total_cmp(&ends(b)[0]));
    assert_eq!(grooves.iter().map(|g| [ends(g)[0].round(), ends(g)[1].round()]).collect::<Vec<_>>(), [[0.0, 11.0], [12.0, 20.0]], "{grooves:?}");
    assert!(grooves.iter().all(|g| off_by(g, R, turn) < 0.02));
}

#[test]
fn a_plain_bar_a_ring_and_a_flat_have_no_groove() {
    let plain = bar(LONG, ROUND, |_| 0.0, |_, _| R);
    let ring = bar(&[(0.0, 9.0, 9), (9.0, 11.0, 4), (11.0, 20.0, 9)], ROUND, |_| 0.0, |x, _| if (9.0..11.0).contains(&x) { 4.0 } else { R });
    // Along all of the bar, up to 0.4 of its radius deep, and a short one.
    let flat = |far: f64| bar(LONG, ROUND, |_| 0.0, move |_, a| R.min(far / a.cos().max(0.1)));
    // Hexagons with a round collar, the corners sharp and 1 mm round.
    let hexagon = |x: f64, a: f64, round: f64| {
        let (a, far) = (from_nearest(6, a), R * (PI / 6.0).cos());
        let (off, middle) = (PI / 6.0 - a.abs(), (far - round) / (PI / 6.0).cos());
        let corner = middle * off.cos() + (round * round - (middle * off.sin()).powi(2)).max(0.0).sqrt();
        let on_corner = corner * a.abs().sin() > middle * 0.5;
        if (8.0..12.0).contains(&x) { 5.5 } else if on_corner { corner } else { far / a.cos() }
    };
    let collar = [(0.0, 8.0, 8), (8.0, 12.0, 4), (12.0, 20.0, 8)];
    let [sharp, round] = [0.0, 1.0].map(|round| bar(&collar, ROUND, |_| 0.0, |x, a| hexagon(x, a, round)));
    let side = 0.8f64.acos();
    let short = bar(&[(0.0, 9.0, 9), (9.0, 11.0, 4), (11.0, 20.0, 9)], &[(-side, side, 40), (side, TAU - side, 200)], |_| 0.0, |x, a| if (9.0..11.0).contains(&x) { R.min(4.0 / a.cos().max(0.1)) } else { R });
    for (name, part) in [("plain", plain), ("ring", ring), ("flat", flat(4.7)), ("half flat", flat(3.0)), ("short", short), ("hexagon", sharp), ("round hexagon", round)] {
        assert_eq!(found(&part), [], "{name}");
    }
}

#[test]
fn the_flats_of_a_hexagon_a_d_and_a_taper_are_no_grooves() {
    const HEXAGON: &[Stretch] = &[(0.0, TAU, 360)];
    let hexagon = |a: f64| R * (PI / 6.0).cos() / from_nearest(6, a).cos();
    let flat = |a: f64, far: f64| if a.cos() > 0.0 { R.min(far / a.cos()) } else { R };
    // Cones that take the corners off both ends, and that go from the flats up to a round land.
    for lean in [45.0f64, 30.0, 17.0] {
        let fall = |far: f64| R - far.max(0.0) * lean.to_radians().tan();
        let long: &[Stretch] = &[(0.0, 30.0, 300)];
        assert_eq!(found(&bar(long, HEXAGON, |_| 0.0, |x, a| hexagon(a).min(fall(3.0 - x)).min(fall(x - 27.0)))), [], "{lean} at the ends");
        assert_eq!(found(&bar(long, HEXAGON, |_| 0.0, |x, a| hexagon(a).max(fall(x - 4.0)).max(fall(26.0 - x)).min(R))), [], "{lean} up to the land");
    }
    for lead in [32.0, -60.0, 400.0] {
        assert_eq!(found(&bar(&[(0.0, 30.0, 300)], HEXAGON, |x| x * TAU / lead, |_, a| hexagon(a))), [], "a turn in {lead}");
    }
    for far in [4.5, 3.0, 2.0] {
        assert_eq!(found(&bar(LONG, &[(0.0, TAU, 720)], |_| 0.0, |_, a| flat(a, far))), [], "a flat {far} from the axis");
    }
    assert_eq!(found(&bar(LONG, &[(0.0, TAU, 720)], |_| 0.0, |x, a| flat(a, 3.5 + x * 0.05))), [], "tapered");
}

#[test]
fn grooves_that_cross_are_said() {
    let w = |a: f64, x: f64| from_nearest(1, a - x * TAU / 60.0) * R;
    let part = bar(LONG, ROUND, |_| 0.0, |x, a| cut(Section::V, 0.4, R, w(a, x - 10.0).abs().min(w(a, 10.0 - x).abs())));
    let found = grooves_of(&part).unwrap();
    assert!(found.grooves.is_empty() && found.of.iter().all(|of| *of == 0));
    assert_eq!(found.cannot.len(), 1);
    assert_eq!(found.cannot[0].why, "The hollow from 0.0 to 20.0 mm is not cut: it is not one groove along the bar, but crosses another, turns back or goes round.");
}

#[test]
fn a_part_off_the_axis_is_refused_and_one_groove_does_not_make_it_so() {
    let single = bar(LONG, ROUND, |x| x * TAU / 200.0, |_, a| cut(Section::Ball(1.0), 0.9, R, a * R));
    assert_eq!(found(&single).len(), 1);
    let flat = bar(LONG, ROUND, |_| 0.0, |_, a| R.min(3.0 / a.cos().max(0.1)));
    for (part, by) in [(&single, 0.2), (&single, 1.0), (&flat, 0.2)] {
        let said = grooves_of(&moved(part, 0.4, by)).unwrap_err();
        assert!(said.starts_with("Place the part on the axis") && said.contains(&format!("{by:.1} mm")), "{said}");
    }
}

#[test]
fn a_surface_with_a_gap_is_refused_with_where_it_is() {
    let mut part = three(20.0);
    part.retain(|t| !(t.iter().all(|p| p[0] > 6.9 && p[0] < 8.1) && t[0][2] > 0.0));
    let said = grooves_of(&part).unwrap_err();
    assert!(said.starts_with("The surface has gaps from 7.0 to 8.0 mm"), "{said}");
}

#[test]
fn a_sliver_missing_from_a_groove_changes_nothing() {
    // One corner of a floor's triangle a hair off what the others have for it, and a sliver there.
    let mut part = three(20.0);
    let whole = grooves_of(&part).unwrap();
    let t = whole.of.iter().position(|groove| *groove == 1).unwrap();
    let [a, b, c] = part[t];
    let beside = [a[0] + 0.0005, a[1], a[2]];
    part[t] = [beside, b, c];
    part.push([a, b, beside]);
    let grooves = grooves_of(&part).unwrap().grooves;
    assert_eq!(grooves.len(), 3);
    assert!(grooves.iter().zip(&whole.grooves).all(|(a, b)| a.is_like(b)));
}

#[test]
fn a_turned_part_has_the_same_grooves_turned_and_each_triangle_its_groove() {
    let part = three(20.0);
    let (as_it_was, turned) = (grooves_of(&part).unwrap(), grooves_of(&moved(&part, 2.3, 0.0)).unwrap());
    assert_eq!(as_it_was, grooves_of(&part).unwrap());
    assert_eq!(as_it_was.of, turned.of);
    for (a, b) in as_it_was.grooves.iter().zip(&turned.grooves) {
        assert!(a.is_like(b));
        for i in 0..=20 {
            let [p, q] = [a, b].map(|g| at(&g.middle, f64::from(i) / 20.0));
            assert!(from_nearest(1, q[1] - p[1] - 2.3).abs() * R < 0.005);
        }
    }
    for (t, of) in part.iter().zip(&as_it_was.of).filter(|(t, _)| t.iter().any(|p| p[1].hypot(p[2]) > 1.0)) {
        let deepest = t.iter().min_by(|p, q| p[1].hypot(p[2]).total_cmp(&q[1].hypot(q[2]))).unwrap();
        let deep = R - deepest[1].hypot(deepest[2]);
        if deep > 0.1 && (2.0..18.0).contains(&t[0][0]) {
            assert!(*of > 0 && as_it_was.grooves[usize::from(*of) - 1].holds(*deepest));
        } else if deep < 0.05 {
            assert_eq!(*of, 0);
        }
    }
}

/// A groove with upright walls along a bar, `wide` round it at the floor.
fn slot(radius: f64, wide: f64, deep: f64, long: Stretch) -> Vec<Triangle> {
    let half = wide / 2.0 / (radius - deep);
    bar(&[long], &[(-half, half, 60), (half, TAU - half, 200)], |x| x * TAU / 200.0, |_, a| if a.abs() < half { radius - deep } else { radius })
}

#[test]
fn a_wide_groove_is_found_however_shallow() {
    let slots = [(R, 2.0, 0.4), (R, 3.5, 0.4), (R, 5.0, 0.4), (2.0, 2.0, 0.25), (3.0, 3.0, 0.3), (R, TAU, 2.0)];
    for (radius, wide, deep) in slots {
        let g = one(&slot(radius, wide, deep, (0.0, 20.0, 40)));
        assert!(near(g.width, wide, 0.03 * wide) && near(g.depth, deep, 0.01) && g.open == [true, true], "{wide} wide, {deep} deep: {g:?}");
    }
    for round in [360, 1440, 4000] {
        for (ball, deep) in [(3.0, 0.08), (5.0, 0.4)] {
            let g = one(&bar(&[(0.0, 20.0, 20)], &[(-PI, PI, round)], |x| x * TAU / 200.0, |_, a| cut(Section::Ball(ball), deep, R, a * R)));
            assert!(near(g.depth, deep, 0.005), "{round} round: {g:?}");
        }
    }
}

#[test]
fn a_hollow_less_than_twice_as_long_as_wide_is_no_groove_open_or_not() {
    assert_eq!(found(&slot(R, 3.0, 0.5, (0.0, 5.5, 11))), []);
    assert_eq!(found(&slot(R, 3.0, 0.5, (0.0, 6.5, 13))).len(), 1);
}

#[test]
fn a_groove_that_widens_is_kept_from_its_narrow_end() {
    let along = [(0.0, 1.0, 4), (1.0, 5.0, 16), (5.0, 14.0, 36), (14.0, 20.0, 12)];
    let part = bar(&along, &[(-0.4, -0.1, 30), (-0.1, 0.1, 20), (0.1, 0.4, 30), (0.4, TAU - 0.4, 200)], |_| 0.0, |x, a| {
        let half = if x < 5.0 { 0.1 } else { 0.4 };
        if (1.0..14.0).contains(&x) && a.abs() < half { R - 1.5 } else { R }
    });
    let g = one(&part);
    assert!(near(ends(&g)[0], 1.35, 0.1) && near(ends(&g)[1], 12.6, 0.1) && g.open == [false, false], "{g:?}");
}

/// The land of a bar whose low end has a chamfer of 45 degrees: 0.05 mm over a floor
/// 0.4 deep at 1.15 mm.
fn chamfer(x: f64) -> f64 {
    R - (1.5 - x).max(0.0)
}

#[test]
fn a_middle_is_right_up_to_an_end_where_the_land_falls_to_the_floor() {
    let cone = |x: f64| R - (1.5 - x / 4.0).max(0.0);
    let tip = |x: f64| R - 2.0 + (4.0 - (2.0 - x.min(2.0)).powi(2)).sqrt();
    // With where the land is down to 0.05 mm over the floor.
    let lands: [(&str, &dyn Fn(f64) -> f64, f64); 3] = [("chamfer", &chamfer, 1.15), ("cone", &cone, 4.6), ("tip", &tip, 2.0 - (4.0f64 - 1.65 * 1.65).sqrt())];
    for (name, land, from) in lands {
        for (section, lead) in [(Section::Ball(1.0), 25.0), (Section::Ball(1.0), f64::INFINITY), (Section::Flat(1.2), 60.0)] {
            let turn = |x: f64| x * TAU / lead;
            // The flat one has its walls on the lines of the grid.
            let square = if matches!(section, Section::Flat(_)) { 1.0 } else { (TAU * R / lead).hypot(1.0) };
            let half = 0.6 / R;
            let g = one(&bar(&[(0.0, 6.0, 120), (6.0, 20.0, 70)], &[(-half, half, 40), (half, TAU - half, 300)], turn, |x, a| cut(section, 0.4, R, from_nearest(1, a) * R / square).min(land(x))));
            let (off, past) = (off_by(&g, R, turn), ends(&g)[0] - from);
            assert!(off < 0.02 && past > 0.0 && past < g.width && g.open == [false, true] && near(g.depth, 0.4, 0.01), "{name}, {section:?}: off by {off}, {:?} for {from}, {:?}", ends(&g), g.open);
        }
    }
}

#[test]
fn a_groove_that_bends_before_a_chamfer_keeps_its_bend() {
    let turn = |x: f64| if x < 3.0 { x * TAU / 60.0 } else { 3.0 * TAU / 60.0 + (x - 3.0) * TAU / 25.0 };
    let way = [-9.0, 3.0, 29.0].map(|x| [x, turn(x) * R]);
    let g = one(&bar(&[(0.0, 6.0, 120), (6.0, 20.0, 70)], ROUND, turn, |x, a| {
        let off = way.windows(2).map(|w| point_segment_distance([x, (a + turn(x)) * R], w[0], w[1])).fold(f64::MAX, f64::min);
        cut(Section::Ball(1.0), 0.4, R, off).min(chamfer(x))
    }));
    let off = off_by(&g, R, turn);
    assert!(off < 0.02 && ends(&g)[0] < 2.2, "off by {off}, {:?}", ends(&g));
}

#[test]
fn a_groove_is_closed_at_a_dam_and_where_it_is_narrow_before_a_chamfer() {
    let ball = |a: f64| cut(Section::Ball(1.0), 0.4, R, from_nearest(1, a) * R);
    let dam = |x: f64| (2.0..2.6).contains(&x) || x > 18.0;
    let g = one(&bar(&[(0.0, 2.0, 40), (2.0, 2.6, 6), (2.6, 18.0, 77), (18.0, 20.0, 4)], ROUND, |_| 0.0, |x, a| if dam(x) { chamfer(x) } else { ball(a).min(chamfer(x)) }));
    assert!(g.open == [false, false] && near(ends(&g)[0], 2.6 + g.width / 2.0, 0.03), "{g:?}");

    // 0.8 wide up to 5 mm, then 3.2.
    let half = |x: f64| if x < 5.0 { 0.08 } else { 0.32 };
    let round = [(-0.32, -0.08, 24), (-0.08, 0.08, 16), (0.08, 0.32, 24), (0.32, TAU - 0.32, 300)];
    for lead in [60.0, f64::INFINITY] {
        let along = [(0.0, 5.0, 100), (5.0, 18.0, 65), (18.0, 20.0, 4)];
        let g = one(&bar(&along, &round, |x| x * TAU / lead, |x, a| if a.abs() < half(x) && x < 18.0 { chamfer(x).min(R - 0.4) } else { chamfer(x) }));
        assert!(g.open == [false, false] && ends(&g)[0] > 1.15 && ends(&g)[0] < 1.6, "lead {lead}: {g:?}");
    }
}

#[test]
fn the_walls_of_a_groove_are_its_own_and_a_face_a_shoulder_and_a_hole_are_not() {
    const HALF: f64 = 0.2;
    // A step at 14 mm, a square end at 18, and a hole through one wall.
    let along = [(0.0, 8.0, 16), (8.0, 8.6, 4), (8.6, 14.0, 10), (14.0, 18.0, 8), (18.0, 20.0, 4)];
    let round = [(-HALF, 0.1, 6), (0.1, HALF, 2), (HALF, 0.3, 2), (0.3, TAU - HALF, 100)];
    let hole = |x: f64, a: f64| (8.0..8.6).contains(&x) && (0.1..0.3).contains(&a);
    let part = bar(&along, &round, |_| 0.0, |x, a| if hole(x, a) { 2.0 } else if x < 18.0 && a.abs() < HALF { 4.0 } else if x < 14.0 { R } else { 6.0 });
    let found = grooves_of(&part).unwrap();
    assert_eq!(found.grooves.len(), 2);
    let mut counted = [0; 3];
    for (t, of) in part.iter().zip(&found.of) {
        let all = |is: &dyn Fn(&P3) -> bool| t.iter().all(is);
        let (r, a) = (|p: &P3| p[1].hypot(p[2]), |p: &P3| p[2].atan2(p[1]));
        let at_x = |x: f64| all(&|p| (p[0] - x).abs() < 1e-5);
        let is_line = crate::holes::norm(cross(crate::finish::less(t[1], t[0]), crate::finish::less(t[2], t[0]))) < 1e-4;
        let (kind, is) = if is_line || t.iter().any(|p| r(p) < 1.0) && !at_x(0.0) {
            continue;
        } else if at_x(0.0) || at_x(14.0) && t.iter().any(|p| a(p).abs() > HALF + 1e-5) {
            (0, 0)
        } else if t.iter().any(|p| r(p) < 3.0) {
            (1, 0)
        } else if at_x(18.0) || all(&|p| (a(p).abs() - HALF).abs() < 1e-5 && p[0] <= 18.0 + 1e-5) {
            (2, if t[0][0].max(t[1][0]).max(t[2][0]) < 14.0 + 1e-5 { 1 } else { 2 })
        } else {
            continue;
        };
        counted[kind] += 1;
        assert_eq!(*of, is, "{t:?}");
    }
    assert!(counted.iter().all(|n| *n > 10), "{counted:?}");
}

#[test]
fn a_part_wound_to_look_in_has_the_same_grooves() {
    let part = three(20.0);
    let inside_out: Vec<Triangle> = part.iter().map(|[a, b, c]| [*a, *c, *b]).collect();
    assert_eq!(grooves_of(&inside_out).unwrap(), grooves_of(&part).unwrap());
}

/// A groove from a CAD program that ends at an upright wall: by that wall its rim goes back over
/// itself for a third of a millimetre, a hair to the side.
#[test]
fn a_rim_that_goes_back_over_itself_at_an_upright_wall_has_its_middle() {
    let one_way = [[8.8, 6.6], [8.3, 7.1], [7.858, 7.6], [8.078, 7.366], [7.1, 8.2], [28.4, 29.5]];
    let back = [[30.1, 27.9]];
    for fold in [true, false] {
        let rim: Vec<skin::RimPoint> = one_way.iter().chain(&back).filter(|p| fold || !(7.5..8.2).contains(&p[0])).map(|[x, y]| ([*x, y / R, R], false)).collect();
        let Ok(middle) = middle(&rim, R) else { panic!("fold {fold}") };
        assert!(near(middle.width, 2.3, 0.1), "fold {fold}: {}", middle.width);
        assert!(middle.line[0][0] < 10.0 && middle.line[middle.line.len() - 1][0] > 27.0, "fold {fold}: {:?}", middle.line);
    }
}
