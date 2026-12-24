//! A part as the material lies: every point of it where the material's turn
//! takes it, and its map, made from the placing as it lies, the very map the
//! check makes by bringing the first lie's across cell by cell.

use crate::against::{Grid, ModelMap};
use crate::model::fixtures::{band, cap, cap_down, inside_out};
use crate::model::Triangle;
use crate::project::{PlacedModel, Up};
use crate::turn::place::{placed_as_lying, point_as_lying, triangles_as_lying};
use crate::turn::{Axis, Face, Lie, Turn};
use crate::views::Flip;

/// A part 10 thick that is no rectangle seen from above: a four-sided plate
/// with no two sides alike, a pocket in its top down to height 6 and a recess
/// in its underside up to height 4, each four-sided too. As a model's file
/// has it.
pub(crate) fn recessed() -> Vec<Triangle> {
    let outer = vec![[0.0, 0.0], [50.0, 0.0], [44.0, 32.0], [4.0, 38.0]];
    let pocket = vec![[8.0, 6.0], [24.0, 5.0], [22.0, 20.0], [9.0, 22.0]];
    let recess = vec![[28.0, 6.0], [44.0, 5.0], [40.0, 26.0], [29.0, 24.0]];
    let mut part = band(&outer, 10.0, &outer, 0.0);
    part.extend(band(&outer, 10.0, &pocket, 10.0));
    part.extend(inside_out(&band(&pocket, 10.0, &pocket, 6.0)));
    part.extend(cap(&pocket, 6.0));
    part.extend(inside_out(&band(&outer, 0.0, &recess, 0.0)));
    part.extend(band(&recess, 4.0, &recess, 0.0));
    part.extend(cap_down(&recess, 4.0));
    part
}

/// Two placings of [`recessed`]: as it is, turned by 23 degrees; and upside
/// down, turned by -131.5 degrees and lifted by 1.25. Each with the size it
/// has.
pub(crate) fn placings() -> Vec<PlacedModel> {
    let base = PlacedModel {
        id: 1,
        fingerprint: "1".repeat(64),
        name: "recessed".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 23.0,
        at: [7.013, 3.021],
        lift: 0.0,
        size: [0.0; 3],
    };
    let over = PlacedModel { up: Up::MinusZ, turn: -131.5, at: [5.517, 2.009], lift: 1.25, ..base.clone() };
    [base, over].iter().map(|p| crate::parts::sized(&recessed(), p)).collect()
}

/// The lies a turn over or two bring the material to, each with its name.
pub(crate) fn lies_over() -> Vec<(&'static str, Lie)> {
    let over = |axes: &[Axis]| axes.iter().fold(Lie::FIRST, |lie, &about| lie.turned(Turn::over(about)));
    vec![
        ("about X", over(&[Axis::X])),
        ("about Y", over(&[Axis::Y])),
        ("about X then Y", over(&[Axis::X, Axis::Y])),
        ("about X then X", over(&[Axis::X, Axis::X])),
        ("about Y then X then Y", over(&[Axis::Y, Axis::X, Axis::Y])),
    ]
}

/// The material, 70 by 50 by 12: a whole number of cells, or not.
const SIZES: [[f64; 3]; 2] = [[70.0, 50.0, 12.0], [70.02, 50.03, 12.0]];

/// Every point of the part placed as it lies is where the material's turn
/// takes the point as the part first lay: about X, about Y, and after two
/// or three turns. Two turns about one axis give the placing back to the
/// bit. If this fails, a step after a turn cuts the part where it is not.
#[test]
fn every_point_of_the_part_lies_where_the_turn_takes_it() {
    let part = recessed();
    for placed in placings() {
        for size in SIZES {
            let first = placed.place(&part);
            for (name, lie) in lies_over() {
                let lying = placed_as_lying(&placed, lie, size).unwrap();
                lying.validate().unwrap();
                let here = lying.place(&part);
                let turned = triangles_as_lying(&first, lie, size).unwrap();
                let far = here
                    .iter()
                    .flatten()
                    .zip(turned.iter().flatten())
                    .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max))
                    .fold(0.0, f64::max);
                assert!(far < 1e-9, "{name} {:?} {size:?}: {far}", placed.up);
                if lie == Lie::FIRST {
                    assert_eq!(lying, placed, "{name}");
                }
            }
        }
    }
}

/// Turned over about Y, a place `x, y, z` of a material `w` wide and `t`
/// thick lies at `w - x, y, t - z`; about X at `x, h - y, t - z`; spun half
/// round at `w - x, h - y, z`. Stood on its back edge (about X by 90), at
/// `x, t - z, y`; spun a quarter (about Z by 90), at `h - y, x, z`: as
/// `Lie::point` has it, Z there being below the face up.
#[test]
fn a_point_lies_where_the_turn_takes_it() {
    let size = [70.0, 50.0, 12.0];
    let p = [10.0, 7.0, 3.0];
    let by = |axes: &[Axis]| axes.iter().fold(Lie::FIRST, |lie, &about| lie.turned(Turn::over(about)));
    assert_eq!(point_as_lying(by(&[Axis::Y]), size, p), Some([60.0, 7.0, 9.0]));
    assert_eq!(point_as_lying(by(&[Axis::X]), size, p), Some([10.0, 43.0, 9.0]));
    assert_eq!(point_as_lying(by(&[Axis::X, Axis::Y]), size, p), Some([60.0, 43.0, 3.0]));
    assert_eq!(point_as_lying(Lie::FIRST, size, p), Some(p));
    let quarter = Lie::FIRST.turned(Turn::by(Axis::X, 90));
    assert_eq!(point_as_lying(quarter, size, p), Some([10.0, 9.0, 7.0]));
    let spun = Lie::FIRST.turned(Turn::by(Axis::Z, 90));
    assert_eq!(point_as_lying(spun, size, p), Some([43.0, 10.0, 3.0]));
    // As `Lie::point` has every place, of every lie.
    for lie in super::quarter::all_lies() {
        let [x, y, z] = point_as_lying(lie, size, p).unwrap();
        let along = lie.size(size);
        let q = lie.point([p[0], p[1], p[2] - size[2]], size);
        assert!((x - q[0]).abs() < 1e-9 && (y - q[1]).abs() < 1e-9 && (z - along[2] - q[2]).abs() < 1e-9, "{:?}", lie.rotation());
    }
    // A part turned by 23 degrees in its place is not placed with an edge up.
    assert!(placed_as_lying(&placings()[0], quarter, size).is_none());
}

/// Turned over, the part stands on the face that was its top, lifted by
/// what was above it: a part as thick as the material stands on the bottom
/// either way, and one that stands higher than the material is thick cannot
/// be laid over.
#[test]
fn the_part_laid_over_is_lifted_by_what_was_above_it() {
    let placed = placings()[0].clone();
    let over = Lie::FIRST.turned(Turn::over(Axis::Y));
    assert_eq!(placed_as_lying(&placed, over, [70.0, 50.0, 12.0]).unwrap().lift, 2.0);
    assert_eq!(placed_as_lying(&placed, over, [70.0, 50.0, 10.0]).unwrap().lift, 0.0);
    assert!(placed_as_lying(&placed, over, [70.0, 50.0, 9.0]).is_none());
    let spun = Lie::FIRST.turned(Turn::over(Axis::X)).turned(Turn::over(Axis::Y));
    assert_eq!(placed_as_lying(&placed, spun, [70.0, 50.0, 12.0]).unwrap().lift, 0.0);
}

/// The part's map made from the placing as it lies is, cell for cell on the
/// one sheet, the map the check makes of the part as the side up sees it by
/// bringing the first lie's map across (`between`): its top, the highest and
/// lowest of nine, sloped, the ways through, the underside and the bottom,
/// about X, about Y, about X then Y and about X then X, for a part that is
/// no rectangle turned off the square, on a material of a whole number of
/// cells and on one that is not. Heights within a tenth of a micron: the
/// one is worked out in single precision from the other.
#[test]
fn the_map_of_the_part_as_it_lies_is_the_map_brought_across() {
    let part = recessed();
    for placed in placings() {
        for size in SIZES {
            let first_grid = Grid::of_stock(size[0], size[1]);
            let own = ModelMap::new(&part, &placed, first_grid, size[2]).unwrap();
            for (name, lie) in lies_over() {
                let grid = first_grid.as_lying(lie, size);
                let lying = placed_as_lying(&placed, lie, size).unwrap();
                let made = ModelMap::new(&part, &lying, grid, size[2]).unwrap();
                let flip = Flip::on(Lie::FIRST, lie, grid.nx, grid.ny);
                let brought = own.seen("brought".into(), grid, flip.window(own.window()), |i, j| flip.read(i, j), lie.up() == Face::Bottom, size[2] as f32);
                let what = format!("{name} {:?} {size:?}", placed.up);
                assert!(made.window().w > 0 && made.window().h > 0, "{what}");
                let near = |a: Option<f32>, b: Option<f32>, of: &str, ix: usize, iy: usize| match (a, b) {
                    (Some(a), Some(b)) => assert!((a - b).abs() < 1e-4, "{what}: {of} at {ix}, {iy}: {a} {b}"),
                    (None, None) => {}
                    _ => panic!("{what}: {of} at {ix}, {iy}: {a:?} {b:?}"),
                };
                let mut on = 0usize;
                for iy in 0..grid.ny {
                    for ix in 0..grid.nx {
                        let (a, b) = (made.at(ix, iy), brought.at(ix, iy));
                        near(a.top, b.top, "top", ix, iy);
                        near(a.highest, b.highest, "highest", ix, iy);
                        near(a.lowest, b.lowest, "lowest", ix, iy);
                        assert_eq!((a.sloped, a.through), (b.sloped, b.through), "{what}: at {ix}, {iy}");
                        near(made.underside(ix, iy).map(|u| u.0), brought.underside(ix, iy).map(|u| u.0), "underside", ix, iy);
                        on += usize::from(a.top.is_some());
                    }
                }
                assert!(on > 100_000, "{what}: {on}");
                assert!((made.bottom() - brought.bottom()).abs() < 1e-4, "{what}");
            }
        }
    }
}
