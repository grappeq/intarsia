use super::parts::{apart, drawn_out, irregular, less, nearest, seen, size, Chance, Put};
use crate::finish::kernel::{Kernel, On, Rest, Touch, LARGER};
use crate::geom::fixtures::circle;
use crate::model::fixtures::{band, cap, inside_out, plate_with_pocket, undercut};
use crate::model::{Model, Triangle};

/// What the larger ball the kernel asks about may add on the slopes here.
const CLOSE: f64 = 1e-5;

/// Turns that are not quarter turns, and one that is none.
const PUTS: [Put; 3] = [Put(0.0, [0.0, 0.0]), Put(33.0, [7.0, -4.0]), Put(-128.0, [-20.0, 31.0])];

fn kernel(part: &[Triangle], radius: f64) -> Kernel {
    Kernel::new(part, radius).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < CLOSE, "{a} is not {b}");
}

fn rest(kernel: &Kernel, [x, y]: [f64; 2]) -> Rest {
    kernel.lowest(x, y).unwrap()
}

/// The one place it touches.
fn only(rest: &Rest) -> &Touch {
    assert_eq!(rest.touches.len(), 1, "{:?}", rest.touches);
    &rest.touches[0]
}

#[test]
fn on_a_plane_at_any_tilt_the_ball_lies_on_the_face_and_square_to_it() {
    for put in PUTS {
        for degrees in [0.0_f64, 10.0, 45.0, 72.0, 89.0] {
            let slope = degrees.to_radians();
            let part = put.part(&drawn_out(&[[-10.0, -10.0 * slope.tan()], [10.0, 10.0 * slope.tan()]], 40.0));
            for radius in [0.5, 3.0] {
                // Off the line the two triangles share.
                let rest = rest(&kernel(&part, radius), put.at(1.0, -25.0));
                let above = radius / slope.cos() - radius;
                assert!((rest.tip - slope.tan() - above).abs() < 1e-4, "{degrees}: {}", rest.tip);
                let touch = only(&rest);
                assert_eq!((touch.on, touch.triangles.as_slice()), (On::Face, &[0][..]));
                let out = Put(put.0, [0.0, 0.0]).at(-slope.sin(), 0.0);
                close(size(less(touch.toward, [out[0], out[1], slope.cos()])), 0.0);
            }
        }
    }
}

#[test]
fn on_a_level_face_the_tip_is_at_its_height_to_the_last_digits() {
    let rest = rest(&kernel(&plate_with_pocket(), 3.0), [20.0, 16.0]);
    assert!((rest.tip - 6.0).abs() < 1e-12, "{}", rest.tip);
    close(rest.touches[0].at[2], 6.0);
}

#[test]
fn over_an_edge_the_ball_lies_on_the_edge_and_names_both_faces() {
    // A roof with its ridge at 8, sloping down at 60 degrees both ways.
    let down = 60.0_f64.to_radians().tan();
    for put in PUTS {
        let part = put.part(&drawn_out(&[[-3.0, 8.0 - 3.0 * down], [0.0, 8.0], [3.0, 8.0 - 3.0 * down]], 20.0));
        let rest = rest(&kernel(&part, 2.0), put.at(0.7, 3.0));
        close(rest.tip, 8.0 + (4.0_f64 - 0.49).sqrt() - 2.0);
        let touch = only(&rest);
        assert_eq!(touch.on, On::Edge);
        assert_eq!(touch.triangles, [0, 3]);
        let at = put.at(0.0, 3.0);
        close(size(less(touch.at, [at[0], at[1], 8.0])), 0.0);
        close(touch.toward[2], (4.0_f64 - 0.49).sqrt() / 2.0);
    }
}

#[test]
fn over_a_corner_the_ball_lies_on_the_corner_and_names_all_that_meet_there() {
    // A steep point of seven sides, its corner at 9.
    let foot = circle(0.0, 0.0, 1.0, 7).into_iter().map(|p| [p[0], p[1], 2.0]).collect::<Vec<_>>();
    let point: Vec<Triangle> = (0..7).map(|i| [foot[i], foot[(i + 1) % 7], [0.0, 0.0, 9.0]]).collect();
    for put in PUTS {
        let kernel = kernel(&put.part(&point), 3.0);
        let rest = rest(&kernel, put.at(0.6, -0.8));
        close(rest.tip, 9.0 + 8.0_f64.sqrt() - 3.0);
        let touch = only(&rest);
        assert_eq!(touch.on, On::Corner);
        assert_eq!(touch.triangles, [0, 1, 2, 3, 4, 5, 6]);
        close(touch.toward[2], 8.0_f64.sqrt() / 3.0);
        // Its foot, at 1, is within 3 of here, and the point is not.
        assert!(rest_height(&kernel, put.at(3.5, 0.0)) < 5.1);
        assert_eq!(kernel.lowest(put.at(4.1, 0.0)[0], put.at(4.1, 0.0)[1]), None);
    }
}

fn rest_height(kernel: &Kernel, at: [f64; 2]) -> f64 {
    kernel.tip(at[0], at[1]).unwrap()
}

/// A round groove along y of `radius` with its middle at height 10, between
/// two level faces at 10, in facets of a degree.
fn groove(radius: f64) -> Vec<Triangle> {
    let mut side = vec![[-20.0, 10.0]];
    side.extend((0..=180).map(|i| {
        let (sin, cos) = f64::from(i).to_radians().sin_cos();
        [-radius * cos, 10.0 - radius * sin]
    }));
    side.push([20.0, 10.0]);
    drawn_out(&side, 30.0)
}

#[test]
fn a_groove_wider_than_the_ball_is_followed_and_a_narrower_one_bridged() {
    for put in PUTS {
        let wide = kernel(&put.part(&groove(5.0)), 3.0);
        for off in [0.0_f64, 0.5, 1.3, 1.9] {
            // The ball's middle runs on a circle of 2 round the groove's.
            let tip = 10.0 - (4.0 - off * off).sqrt() - 3.0;
            let got = rest_height(&wide, put.at(off, 1.0));
            // A facet of a degree stands inside its arc by 0.0002 mm.
            assert!(got > tip - CLOSE && got < tip + 0.003, "{off}: {got}, not {tip}");
        }
        let rest = rest(&kernel(&put.part(&groove(2.0)), 3.0), put.at(0.0, 1.0));
        close(rest.tip, 10.0 + 5.0_f64.sqrt() - 3.0);
        assert_eq!(rest.touches.len(), 2, "{:?}", rest.touches);
        for touch in &rest.touches {
            assert_eq!(touch.on, On::Edge);
            close(touch.at[2], 10.0);
            assert_eq!(touch.triangles.len(), 2);
        }
    }
}

#[test]
fn over_a_ball_the_two_radii_add_up() {
    // Slices of a ball of 10 with its middle at (0, 0, 4).
    let slices = 300;
    let ring = |i: usize| {
        let (sin, cos) = (std::f64::consts::PI * i as f64 / slices as f64).sin_cos();
        (circle(0.0, 0.0, 10.0 * sin.max(1e-9), slices), 4.0 + 10.0 * cos)
    };
    let part: Vec<Triangle> = (0..slices)
        .flat_map(|i| {
            let ((a, za), (b, zb)) = (ring(i), ring(i + 1));
            band(&a, za, &b, zb)
        })
        .collect();
    for radius in [1.0, 6.0] {
        let kernel = kernel(&part, radius);
        for off in [0.0_f64, 2.0, 7.7, 10.4] {
            let tip = 4.0 + ((10.0 + radius) * (10.0 + radius) - off * off).sqrt() - radius;
            let at = Put(41.0, [0.0, 0.0]).at(off, 0.0);
            let got = rest_height(&kernel, at);
            // Slices of 0.1 mm lie inside the ball by up to 0.0006 mm, which
            // counts for more where it is steep.
            assert!(got < tip + CLOSE && got > tip - 0.004, "{off}: {got}, not {tip}");
            let rest = rest(&kernel, at);
            assert!((rest.touches[0].toward[2] - (tip + radius - 4.0) / (10.0 + radius)).abs() < 0.006);
        }
    }
}

/// A floor at 2 up to x = 0 and a level top at 9 from there on.
fn wall() -> Vec<Triangle> {
    drawn_out(&[[-20.0, 2.0], [0.0, 2.0], [0.0, 9.0], [20.0, 9.0]], 20.0)
}

#[test]
fn at_the_foot_of_an_upright_wall_the_ball_is_on_the_floor_or_on_the_walls_top() {
    for put in PUTS {
        let kernel = kernel(&put.part(&wall()), 3.0);
        let beside = rest(&kernel, put.at(-3.001, 1.0));
        close(beside.tip, 2.0);
        assert_eq!(only(&beside).on, On::Face);
        let under = rest(&kernel, put.at(-2.99, 1.0));
        // So near its side the larger ball asked about counts for more.
        assert!((under.tip - 9.0 - (9.0_f64 - 2.99 * 2.99).sqrt() + 3.0).abs() < 1e-4, "{}", under.tip);
        assert_eq!(only(&under).on, On::Edge);
        assert!((only(&under).toward[2] - (9.0_f64 - 2.99 * 2.99).sqrt() / 3.0).abs() < 1e-4);
    }
}

#[test]
fn a_ball_that_touches_a_wall_with_its_side_is_held_by_its_top() {
    let kernel = kernel(&wall(), 3.0);
    let rest = rest(&kernel, [-3.0, 1.0]);
    // By the ball a millionth larger, whose side is 0.0024 mm up there.
    assert!(rest.tip > 5.9 && rest.tip < 6.01, "{}", rest.tip);
    // The move along the wall says the same: the two never disagree.
    let into = kernel.deepest([-3.0, -5.0, 2.0], [-3.0, 5.0, 2.0]).unwrap().into;
    assert!((into - (rest.tip - 2.0)).abs() < 1e-6);
    assert!(kernel.deepest([-3.0, -5.0, rest.tip], [-3.0, 5.0, rest.tip]).unwrap().into < 1e-6);
}

#[test]
fn at_the_foot_of_a_slope_the_ball_touches_the_slope_and_the_floor() {
    // A floor at 2 that rises at 40 degrees from x = 0 on.
    let slope = 40.0_f64.to_radians();
    let part = drawn_out(&[[-20.0, 2.0], [0.0, 2.0], [10.0, 2.0 + 10.0 * slope.tan()]], 20.0);
    let radius = 3.0;
    let kernel = kernel(&part, radius);
    let rest = rest(&kernel, [-(radius + LARGER) * (slope / 2.0).tan(), 1.0]);
    close(rest.tip, 2.0);
    let faces: Vec<_> = rest.touches.iter().map(|t| (t.on, t.toward[2])).collect();
    assert_eq!(faces.len(), 2, "{faces:?}");
    assert!(faces.iter().all(|f| f.0 == On::Face));
    close(faces[0].1, 1.0);
    close(faces[1].1, slope.cos());
}

#[test]
fn a_hole_right_through_lets_a_narrower_ball_past_and_holds_a_wider_one() {
    let (disc, hole) = (circle(0.0, 0.0, 20.0, 36), circle(0.0, 0.0, 4.0, 36));
    let mut part = band(&disc, 10.0, &hole, 10.0);
    part.extend(band(&hole, 10.0, &hole, 0.0));
    part.extend(band(&hole, 0.0, &disc, 0.0));
    part.extend(band(&disc, 10.0, &disc, 0.0));
    assert_eq!(kernel(&part, 3.0).lowest(0.5, -0.3), None);
    assert_eq!(kernel(&part, 3.0).deepest([-0.4, 0.0, -50.0], [0.4, 0.3, -50.0]), None);
    let held = rest(&kernel(&part, 5.0), [0.0, 0.0]);
    let side = 4.0 * 5.0_f64.to_radians().cos();
    close(held.tip, 10.0 + (25.0 - side * side).sqrt() - 5.0);
    // All round the hole at once, on the middle of each of its sides.
    assert_eq!(held.touches.len(), 36);
    assert!(held.touches.iter().all(|t| t.on == On::Edge && t.triangles.len() == 2));
}

#[test]
fn under_an_overhang_only_what_is_highest_counts() {
    // A floor at 3 from x = 20 on, under a shelf from 6 to 10 up to x = 30.
    for part in [undercut(), inside_out(&undercut())] {
        let kernel = kernel(&part, 2.0);
        close(rest_height(&kernel, [25.0, 15.0]), 10.0);
        close(rest_height(&kernel, [31.0, 15.0]), 10.0 + 3.0_f64.sqrt() - 2.0);
        close(rest_height(&kernel, [33.0, 15.0]), 3.0);
        // In under the shelf from the side: no height below its top is off it.
        close(kernel.deepest([33.0, 15.0, 3.5], [25.0, 15.0, 3.5]).unwrap().into, 6.5);
    }
}

#[test]
fn past_the_part_there_is_nothing_and_a_part_of_nothing_has_nothing() {
    let kernel = kernel(&plate_with_pocket(), 3.0);
    assert_eq!(kernel.lowest(-3.1, 10.0), None);
    assert_eq!(kernel.tip(-2.2, -2.2), None);
    assert!(kernel.tip(-2.0, -2.0).is_some());
    let nothing = Kernel::new(&[], 3.0).unwrap();
    assert_eq!(nothing.lowest(0.0, 0.0), None);
    assert_eq!(nothing.deepest([0.0; 3], [5.0; 3]), None);
}

#[test]
fn a_part_or_a_ball_that_is_not_a_number_is_refused() {
    let mut part = plate_with_pocket();
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(Kernel::new(&part, radius).is_none());
    }
    part[5][1][2] = f64::NAN;
    assert!(Kernel::new(&part, 3.0).is_none());
}

#[test]
#[should_panic(expected = "a ball at no place")]
fn a_place_that_is_not_a_number_is_never_said_to_be_free() {
    kernel(&plate_with_pocket(), 3.0).tip(f64::NAN, 1.0);
}

/// A fin of two faces that lean by a hair: a model sets both aside as
/// upright, and its crest is on nothing else.
#[test]
fn the_crest_of_a_fin_a_model_calls_upright_still_holds_the_ball() {
    let mut part = cap(&[[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0]], 1.0);
    part.extend(drawn_out(&[[-2e-4, 1.0], [0.0, 9.0], [2e-4, 1.0]], 10.0));
    let part = Put(27.0, [0.0, 0.0]).part(&part);
    let model = Model::new(&part);
    assert_eq!((model.triangles().len(), model.standing().len()), (2, 4));
    let rest = rest(&Kernel::of_model(&model, 2.0).unwrap(), [0.0, 0.0]);
    close(rest.tip, 9.0);
    // The model's own first, then those set aside.
    assert!(only(&rest).triangles.iter().all(|&i| i >= 2));
}

/// Holds the answer against distances in space, which share nothing with how
/// it was worked out: at the tip told the ball touches the nearest of the
/// part and is in nothing, and higher up it is in nothing either.
fn holds(name: &str, part: &[Triangle], kernel: &Kernel, radius: f64, x: f64, y: f64) {
    let ball = radius + LARGER;
    let (low, high) = crate::model::extent(part).unwrap();
    let from = match kernel.lowest(x, y) {
        Some(rest) => {
            assert_eq!(Some(rest.tip), kernel.tip(x, y));
            let middle = [x, y, rest.tip + ball];
            let near = nearest(middle, part);
            assert!((near - ball).abs() < 1e-8, "{name} at {x}, {y}: {near} away at {}", rest.tip);
            assert!(!rest.touches.is_empty());
            for touch in &rest.touches {
                let away = less(middle, touch.at);
                assert!((size(away) - ball).abs() < 1e-8, "{name}: {touch:?}");
                assert!(size(less(away, touch.toward.map(|v| v * ball))) < 1e-8, "{name}: {touch:?}");
                assert!(touch.toward[2] >= 0.0 && !touch.triangles.is_empty());
                for &i in &touch.triangles {
                    assert!(apart(touch.at, &part[i]) < 3e-4 && apart(middle, &part[i]) < ball + 1e-8, "{name}: {touch:?}");
                }
            }
            rest.tip
        }
        None => low[2] - 2.0 * ball,
    };
    for i in 1..=25 {
        let tip = from + (high[2] - from + 0.1) * f64::from(i * i) / 625.0;
        let near = nearest([x, y, tip + ball], part);
        assert!(near > radius, "{name} at {x}, {y}: in the part at {tip}, above {from}");
    }
}

#[test]
fn on_turned_and_irregular_parts_the_ball_touches_and_is_in_nothing_there_or_above() {
    let mut chance = Chance(1);
    for (name, part) in irregular() {
        let [x0, y0, x1, y1] = seen(&part, 2.0);
        for radius in [0.4, 1.5, 6.0] {
            let kernel = kernel(&part, radius);
            for _ in 0..150 {
                holds(name, &part, &kernel, radius, chance.between(x0, x1), chance.between(y0, y1));
            }
            // Right over corners and edges, where answers change over.
            for [a, b, _] in part.iter().step_by(1 + part.len() / 40) {
                holds(name, &part, &kernel, radius, a[0], a[1]);
                holds(name, &part, &kernel, radius, (a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
            }
        }
    }
}

/// Points strewn over a part never ask for more than the kernel says, and
/// the best of them for hardly less.
#[test]
fn points_strewn_over_a_part_say_the_same() {
    let mut chance = Chance(9);
    let fine = 60;
    for (name, part) in irregular() {
        let points: Vec<[f64; 3]> = part
            .iter()
            .flat_map(|&[a, b, c]| {
                (0..=fine).flat_map(move |i| {
                    (0..=fine - i).map(move |j| {
                        let (s, t) = (f64::from(i) / f64::from(fine), f64::from(j) / f64::from(fine));
                        [0, 1, 2].map(|k| a[k] + s * (b[k] - a[k]) + t * (c[k] - a[k]))
                    })
                })
            })
            .collect();
        let [x0, y0, x1, y1] = seen(&part, -1.0);
        let radius = 3.0;
        let kernel = kernel(&part, radius);
        let mut short: Vec<f64> = Vec::new();
        for _ in 0..60 {
            let (x, y) = (chance.between(x0, x1), chance.between(y0, y1));
            let strewn = points
                .iter()
                .filter_map(|p| {
                    let room = radius * radius - (p[0] - x).powi(2) - (p[1] - y).powi(2);
                    (room >= 0.0).then(|| p[2] + room.sqrt() - radius)
                })
                .fold(f64::NEG_INFINITY, f64::max);
            let tip = kernel.tip(x, y).unwrap_or(f64::NEG_INFINITY);
            assert!(strewn <= tip + 1e-12, "{name} at {x}, {y}: {strewn} above {tip}");
            if tip.is_finite() {
                short.push(tip - strewn);
            }
        }
        // Points half a millimetre apart miss the crests a little, and more
        // only where the ball's very side meets something.
        short.sort_by(f64::total_cmp);
        assert!(short[short.len() * 3 / 4] < 0.1, "{name}: {short:?}");
    }
}

#[test]
fn the_same_part_gives_the_same_answers_twice_and_whichever_way_it_is_wound() {
    for (name, part) in irregular() {
        let (one, two, over) = (kernel(&part, 2.0), kernel(&part, 2.0), kernel(&inside_out(&part), 2.0));
        let [x0, y0, x1, y1] = seen(&part, 1.0);
        let mut chance = Chance(3);
        for _ in 0..300 {
            let (x, y) = (chance.between(x0, x1), chance.between(y0, y1));
            assert_eq!(one.lowest(x, y), two.lowest(x, y), "{name}");
            let (a, b) = (one.tip(x, y), over.tip(x, y));
            assert_eq!(a.is_some(), b.is_some(), "{name}");
            assert!(a.zip(b).is_none_or(|(a, b)| (a - b).abs() < 1e-9), "{name}: {a:?}, {b:?}");
            let to = [chance.between(x0, x1), chance.between(y0, y1), 4.0];
            assert_eq!(one.deepest([x, y, 3.0], to), two.deepest([x, y, 3.0], to), "{name}");
        }
    }
}

#[test]
fn a_ball_beside_a_wall_is_said_to_touch_it_and_not_one_over_or_under_it() {
    // An upright wall from height 2 to 6 along y, seen from its side.
    for put in PUTS {
        let kernel = kernel(&put.part(&drawn_out(&[[0.0, 2.0], [0.0, 6.0]], 20.0)), 1.5);
        let beside = |x: f64, tip: f64| kernel.beside([put.at(x, 3.0)[0], put.at(x, 3.0)[1], tip], 0.01);
        for tip in [0.5, 3.0, 4.5] {
            assert!(beside(1.505, tip) && beside(-1.505, tip) && beside(0.0, tip));
            assert!(!beside(1.52, tip) && !beside(-9.0, tip));
        }
        // Its middle over the top, or under the foot, by some.
        assert!(!beside(1.505, 5.5) && !beside(1.505, -0.5));
        assert!(!beside(0.0, 6.02) && !beside(0.0, -1.02));
    }
    // The distances are those that share nothing with the kernel.
    let mut chance = Chance(17);
    for (name, part) in irregular() {
        let [x0, y0, x1, y1] = seen(&part, 2.0);
        let kernel = kernel(&part, 2.0);
        for _ in 0..200 {
            let middle = [chance.between(x0, x1), chance.between(y0, y1), chance.between(-6.0, 16.0)];
            let off = nearest(middle, &part);
            if (off - 2.1).abs() > 1e-5 {
                assert_eq!(kernel.beside([middle[0], middle[1], middle[2] - 2.0], 0.1), off < 2.1, "{name}: {middle:?}");
            }
        }
    }
}
