//! The part's map made from its triangles turned (`between::edge_maps`), at
//! an angle that is no quarter turn, and the keys and the giving of a part's
//! maps for an edge.

use crate::against::{check_part, Grid, Maps};
use crate::between::edge_maps::{edge_key, give, keys, lacking, page_point, turned_map};
use crate::sim::{HeightMap, ToolProfile};
use crate::turn::shapes::lie_of;
use crate::turn::{Axis, Face, Lie, Turn};

/// The block: 20 along X, 10 along Y, 4 thick, as a model's file has it.
const BLOCK: [f64; 3] = [20.0, 10.0, 4.0];

/// The rotation by `degrees` about X.
fn about_x(degrees: f64) -> [[f64; 3]; 3] {
    let (s, c) = degrees.to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// What this test holds, and no more: a part's map made from its triangles
/// turned by 30 degrees about X, and that map compared with a stock at that
/// angle. Not the grid of a view at a slant, not the thickness of the
/// material as it would lie, not a list at 30 degrees: no list turns the
/// material by other than quarter turns.
///
/// The block turned 30 degrees about X: its top a face sloped at 30 degrees,
/// rising along Y, 10 cos 30 = 8.66 long across Y; its box 20 by 10 cos 30 +
/// 4 sin 30 = 10.66, 10 sin 30 + 4 cos 30 = 8.46 high, set on 0 and held in a
/// stock as thick. A ball of 3 plunged on that face: in one place 0.3 below
/// where it touches the face, in another to where it touches it. The check
/// says a cut into the part of about 0.3 at the one, counted straight down,
/// and nothing cut into it at the other.
#[test]
fn a_part_turned_by_30_degrees_is_cut_into_in_one_place_and_not_the_other() {
    let part = super::plate(BLOCK[0], BLOCK[1], BLOCK[2]);
    let rotation = about_x(30.0);
    let (s, c) = 30f64.to_radians().sin_cos();
    let (wide, high) = (BLOCK[1] * c + BLOCK[2] * s, BLOCK[1] * s + BLOCK[2] * c);
    let cell = 0.05;
    let grid = Grid { cell, nx: (BLOCK[0] / cell).round() as usize, ny: (wide / cell).ceil() as usize, start: [0.0; 2] };
    let map = turned_map(&part, rotation, BLOCK, grid, high, "at 30".into());
    // The sloped top: at y across the stock, 4 cos 30 + y tan 30 above the
    // stock's bottom, 0 at its top.
    let face = |y: f64| BLOCK[2] * c + y * (30f64.to_radians().tan()) - high;
    let ball = ToolProfile::ball(3.0);
    // A ball touches a face sloped at 30 degrees with its tip r / cos 30 - r
    // above the face under its middle.
    let touching = 1.5 / c - 1.5;
    let (into, onto) = ([6.0, 4.0], [14.0, 4.0]);
    let mut stock = HeightMap::on(cell, grid.nx, grid.ny);
    for ([x, y], below) in [(into, 0.3), (onto, 0.0)] {
        let tip = face(y) + touching - below;
        assert!(stock.cut(&ball, [x, y, 1.0], [x, y, tip]));
    }
    let mut cut_cells = Vec::new();
    let (held, _) = check_part(&stock, &map, 0.05, &[], None, None, |at, cut, _| {
        if cut {
            cut_cells.push([(at % grid.nx) as f64 * cell + cell / 2.0, (at / grid.nx) as f64 * cell + cell / 2.0]);
        }
    });
    let cut = held.cut_into.expect("the ball 0.3 below the face cuts into the part");
    assert!((cut.most - 0.3).abs() < 0.03, "{cut:?}");
    let near = |at: [f64; 2], to: [f64; 2]| (at[0] - to[0]).hypot(at[1] - to[1]) < 1.6;
    assert!(near(cut.at, into), "{cut:?}");
    assert!(!cut_cells.is_empty() && cut_cells.iter().all(|&at| near(at, into)), "cut where the ball only touched: {:?}", cut_cells.iter().find(|&&at| !near(at, into)));
}

/// The map made at an angle stands where the turned block does: on the
/// sloped top, as high as the face, a hair of a cell's slope aside; off it,
/// nothing.
#[test]
fn the_map_at_30_degrees_follows_the_sloped_top() {
    let part = super::plate(BLOCK[0], BLOCK[1], BLOCK[2]);
    let (s, c) = 30f64.to_radians().sin_cos();
    let (wide, high) = (BLOCK[1] * c + BLOCK[2] * s, BLOCK[1] * s + BLOCK[2] * c);
    let cell = 0.05;
    let grid = Grid { cell, nx: (BLOCK[0] / cell).round() as usize, ny: (wide / cell).ceil() as usize + 20, start: [0.0; 2] };
    let map = turned_map(&part, about_x(30.0), BLOCK, grid, high, "at 30".into());
    let tan = 30f64.to_radians().tan();
    let mut seen = 0;
    for (ix, iy, at) in map.cells() {
        let (x, y) = ((ix as f64 + 0.5) * cell, (iy as f64 + 0.5) * cell);
        if x < 0.5 || x > BLOCK[0] - 0.5 {
            continue;
        }
        if y < BLOCK[1] * c - 0.1 && y > 0.1 {
            let top = at.top.unwrap_or_else(|| panic!("no top at {x}, {y}"));
            assert!((top as f64 - (BLOCK[2] * c + y * tan - high)).abs() < 1e-3, "{x}, {y}: {top}");
            assert!(at.sloped, "{x}, {y}");
            seen += 1;
        }
        if y > wide + 0.1 {
            assert!(at.top.is_none(), "{x}, {y}: {:?}", at.top);
        }
    }
    assert!(seen > 1000, "{seen}");
}

/// A part turned in its place by 23 degrees, which no quarter turn brings
/// square, still has its map for the front edge: made from its triangles as
/// placed, nothing more. Its highest top seen from the front edge is as far
/// below that edge as the part's nearest corner stands back from it.
#[test]
fn a_part_turned_in_its_place_by_23_degrees_has_its_map_for_an_edge() {
    let part = super::plate(100.0, 40.0, super::T);
    let mut placed = super::placed(1, [10.0, 10.0], [100.0, 40.0, super::T]);
    placed.turn = 23.0;
    placed.size = [1.0; 3];
    let placed = crate::parts::sized(&part, &placed);
    let p = super::material(&[(placed.clone(), part.clone())], Vec::new(), Vec::new()).0;
    let grid = Grid::of(&p).unwrap();
    let size = [super::W, super::H, super::T];
    let front = lie_of(Face::Front).unwrap();
    let map = crate::between::edge_maps::edge_map(&part, &placed, grid, size, front).unwrap();
    let nearest = placed.place(&part).iter().flatten().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let highest = map.cells().filter_map(|(_, _, at)| at.top).fold(f32::NEG_INFINITY, f32::max);
    assert!(nearest > 0.5, "{nearest}");
    assert!((highest as f64 + nearest).abs() < 0.05, "highest {highest}, nearest {nearest}");
    assert_eq!(map.grid(), grid.as_lying(front, size));
}

/// A place on the front edge's page is where it lies with the material so
/// stood; with the material spun a quarter round after, it is brought back
/// to that page: the spun material's corner at its lower left is the page's
/// at its lower right.
#[test]
fn a_place_is_said_on_the_page_of_the_edge_also_spun() {
    let size = [70.0, 12.0, 50.0];
    let page = lie_of(Face::Front).unwrap();
    assert_eq!(page_point(page, size, [3.25, 7.5]), [3.25, 7.5]);
    let spun = page.turned(Turn::by(Axis::Z, 90));
    assert_eq!(spun.up(), Face::Front);
    let [w, h, _] = page.size(size);
    let [sw, sh, _] = spun.size(size);
    assert_eq!([sw, sh], [h, w]);
    // Spun a quarter round on the bed, each place comes back to the page:
    // the four corners to four corners, the middle to the middle.
    let corners: Vec<[f64; 2]> = [[0.0, 0.0], [sw, 0.0], [0.0, sh], [sw, sh]].iter().map(|&p| page_point(spun, size, p)).collect();
    for p in &corners {
        assert!([0.0, w].iter().any(|&x| (p[0] - x).abs() < 1e-9) && [0.0, h].iter().any(|&y| (p[1] - y).abs() < 1e-9), "{corners:?}");
    }
    let middle = page_point(spun, size, [sw / 2.0, sh / 2.0]);
    assert!((middle[0] - w / 2.0).abs() < 1e-9 && (middle[1] - h / 2.0).abs() < 1e-9, "{middle:?}");
    // And the face first up gives places as they are.
    assert_eq!(page_point(Lie::FIRST, size, [3.25, 7.5]), [3.25, 7.5]);
}

/// A list with no edge wants no map for an edge, and lacks none. Stood on an
/// edge, it wants one, lacks it until given, and keys it apart from the
/// part's own and from another edge's.
#[test]
fn a_part_lacks_its_map_for_an_edge_until_given() {
    use crate::project::Task;
    let part = super::plate(100.0, 40.0, super::T);
    let placed = super::placed(1, [10.0, 10.0], [100.0, 40.0, super::T]);
    let (mut p, mut maps) = super::material(&[(placed.clone(), part.clone())], vec![super::shape(10, super::LEFT)], vec![super::pocket("one", vec![10], 1.0)]);
    assert!(keys(&p, &placed).is_empty());
    assert!(!lacking(&maps, &p, &placed));
    let mut up = crate::turn::tests::turn("up", Axis::X);
    up.task = Task::Turn(Turn::by(Axis::X, 270));
    let mut cut = super::pocket("two", vec![10], 1.0);
    cut.region_ids = Vec::new();
    p.steps.extend([up, cut]);
    let wanted = keys(&p, &placed);
    assert_eq!(wanted.len(), 1);
    assert!(lacking(&maps, &p, &placed));
    give(&mut maps, &p, &part, &placed);
    assert!(!lacking(&maps, &p, &placed));
    assert!(maps.get(&wanted[0]).is_some());
    let grid = Grid::of(&p).unwrap();
    let size = [super::W, super::H, super::T];
    let front = lie_of(Face::Front).unwrap();
    assert_eq!(wanted[0], edge_key(&placed, grid, size, front));
    assert_ne!(wanted[0], edge_key(&placed, grid, size, lie_of(Face::Back).unwrap()));
    assert_ne!(wanted[0], crate::against::map_key(&placed, grid, super::T));
    // A part whose map cannot be made is refused, with why, and lacks
    // nothing more.
    let broken = vec![[[f64::NAN; 3]; 3]];
    let mut none = Maps::default();
    assert!(lacking(&none, &p, &placed));
    give(&mut none, &p, &broken, &placed);
    assert!(!lacking(&none, &p, &placed));
    assert!(none.get(&wanted[0]).is_none());
    assert!(none.why_none(&wanted[0]).is_some_and(|why| matches!(why, crate::against::Unchecked::NoMap(why) if why.contains("not a number"))), "{:?}", none.why_none(&wanted[0]));
}
