use crate::axis::tests::no_walls::no_walls;
use super::*;
use crate::axis::tests::run::{turned_bar, DRAWN};
use crate::axis::tests::slant::facing;
use crate::axis::{Bar, Held};
use crate::project::Step;
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline_with, Timeline};
use crate::turn::tests::pocket;
use crate::views::tests::round::to;

fn at(degrees: f64) -> Angle {
    Angle::of(degrees).unwrap()
}

fn listed(steps: Vec<Step>) -> Project {
    let mut p = turned_bar(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    p.validate().unwrap();
    p
}

fn faced() -> Project {
    listed(vec![pocket("top", DRAWN, 4.0), to("t30", 30.0), facing("f", 2.0), to("t200", 200.0)])
}

/// At the angle the bar is at, what the list's picture shows, to the bit; at
/// any other what the whole stock gives there, thinned by the same blocks.
/// From the list's cache, from none, and of the fresh stock.
#[test]
fn the_stock_is_seen_from_any_angle_at_any_point() {
    let _open = no_walls();
    let p = faced();
    let mut cache = Cache::default();
    let t: Timeline = timeline_with(&p, &mut cache, None).unwrap();
    for (point, up) in [(0, 0.0), (1, 0.0), (2, 30.0), (3, 30.0), (4, 200.0)] {
        let shot = &t.snapshots[point];
        let own = seen_at_angle(&p, point, at(up), &mut cache, &Parts::none()).unwrap();
        assert!(own.heights == shot.heights, "at {point}");
        assert_eq!((own.nx, own.ny, own.start, own.cell), (shot.nx, shot.ny, shot.start, t.cell));
        assert_eq!(own.thickness, shot.thickness);
        for other in [0.0, 30.0, 77.5, 90.0, 330.0] {
            let seen = seen_at_angle(&p, point, at(other), &mut cache, &Parts::none()).unwrap();
            let whole = match point {
                0 => Workpiece::first(&p, Grid::of(&p).unwrap(), false, 1).seen_at(at(other)).unwrap(),
                _ => stock_after(&cache, &p, point - 1).unwrap().seen_at(at(other)).unwrap(),
            };
            let stride = (seen.cell / whole.map.cell).round() as usize;
            assert_eq!((seen.nx, seen.ny, seen.start), (whole.map.nx.div_ceil(stride), whole.map.ny.div_ceil(stride), whole.map.start));
            assert_eq!((seen.thickness, seen.rotation, seen.angle), (whole.thickness, whole.lying.rotation(), at(other)));
            let least = |z: &[f32]| z.iter().copied().fold(f32::INFINITY, f32::min);
            assert_eq!(least(&seen.heights), least(&whole.map.z));
            let block = |i: usize, j: usize| {
                let cells = (j * stride..((j + 1) * stride).min(whole.map.ny)).flat_map(|y| (i * stride..((i + 1) * stride).min(whole.map.nx)).map(move |x| (x, y)));
                cells.map(|(x, y)| whole.map.at(x, y)).fold(f32::INFINITY, f32::min)
            };
            for (i, j) in [(0, 0), (seen.nx / 3, seen.ny / 2), (seen.nx - 1, seen.ny - 1)] {
                assert_eq!(seen.heights[j * seen.nx + i], block(i, j));
            }
            assert_eq!(seen_at_angle(&p, point, at(other), &mut Cache::default(), &Parts::none()).unwrap(), seen, "from no cache, at {point}");
        }
    }
    // The facing at 30 is seen from there though the bar is at 200.
    let most = |z: &[f32]| z.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let faced = seen_at_angle(&p, 4, at(30.0), &mut cache, &Parts::none()).unwrap();
    assert!((most(&faced.heights) + 2.0).abs() < 1e-3);
}

#[test]
fn a_list_of_quarter_angles_and_a_point_past_the_end_give_nothing() {
    let p = faced();
    assert!(seen_at_angle(&p, 5, at(0.0), &mut Cache::default(), &Parts::none()).is_none());
    let quarter = listed(vec![pocket("top", DRAWN, 4.0), to("t90", 90.0)]);
    assert!((0..3).all(|point| seen_at_angle(&quarter, point, at(90.0), &mut Cache::default(), &Parts::none()).is_none()));
}
