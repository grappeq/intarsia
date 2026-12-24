//! How much material is said to stand over a part that is cut exactly to its
//! surface, where the walk brings what one direction cut into the view of
//! another: beside steep walls, on floors, and over sharp edges. It is what
//! `edge_maps::CELLS_LEFT_WITH_A_SLANT` is set from, and the tests here fail
//! where the walk comes to say more than that number covers.
//!
//! "Cut exactly" is each cell of the view cut from brought down to the part
//! over the cell's middle, and right through beside the part: what a tool
//! leaves of itself is not in it. The material left is read raw, from a
//! thousandth of a mm. The table in `docs/design/setups-plan.md` ("Measured")
//! is what this prints, in some 20 minutes on 24 threads:
//!
//! `cargo test -p inlay-core --lib -- --ignored --nocapture --test-threads=1 slant_steep`

use crate::axis::tests::no_walls::no_walls;
use super::slant::*;
use super::slant_checked::*;
use super::*;
use crate::against::check_part;
use crate::axis::tests::round::{rect as corners, round_bar};
use crate::axis::tests::slant::facing;
use crate::between::edge_maps::{give, least_said_with_a_slant, turned_map};
use crate::between::laying::Laying;
use crate::between::slant_maps::slant_map;
use crate::timeline::tests::stock_after;
use crate::turn::{lyings, Lying};
use crate::views::tests::round::to;
use crate::views::tests::walk::drawn::Dice;

/// A block, or a boss on a plate, `w` by `d` at its foot and `h` high, its
/// walls `slope` degrees steep as it stands.
fn walled([w, d, h]: [f64; 3], slope: f64, boss: bool) -> Vec<Triangle> {
    let (from, aside) = if boss { (h / 2.0, [2.0, 1.5]) } else { (0.0, [0.0; 2]) };
    let into = if slope == 90.0 { 0.0 } else { (h - from) / slope.to_radians().tan() };
    let ring = |[x, y]: [f64; 2]| rect(x, y, w - x, d - y);
    let (foot, low, top) = (ring([0.0; 2]), ring(aside), ring(aside.map(|v| v + into)));
    let mut part = band(&low, from, &top, h);
    if boss {
        part.extend(band(&foot, 0.0, &foot, from));
        part.extend(band(&foot, from, &low, from));
    }
    part.extend(cap(&top, h));
    part.extend(cap_down(&foot, 0.0));
    part
}

/// A ridge along the bar, 8 long and 5 high, its two faces meeting at
/// `between` degrees.
fn ridge(between: f64) -> Vec<Triangle> {
    let half = 5.0 * (between / 2.0).to_radians().tan();
    let (foot, top) = (rect(0.0, 0.0, 8.0, 2.0 * half), rect(0.0, half, 8.0, half));
    let mut part = band(&foot, 0.0, &top, 5.0);
    part.extend(cap_down(&foot, 0.0));
    part
}

/// A bar `long` mm, which sets the cell; 30.03 by 26.02 or 32.13 round.
#[derive(Clone, Copy)]
struct Of {
    long: f64,
    round: bool,
}

const FLAT: Of = Of { long: 20.0, round: false };
const ROUND: Of = Of { long: 20.0, round: true };

impl Of {
    fn size(self) -> [f64; 3] {
        if self.round { [self.long, 32.13, 32.13] } else { [self.long, 30.03, 26.02] }
    }
}

type Placed = (Vec<Triangle>, PlacedModel);

/// `part` level with the bar at `level`, its middle at `middle`.
fn lying(of: Of, part: &[Triangle], spin: f64, level: f64, middle: [f64; 3]) -> Placed {
    let [_, deep, thick] = of.size();
    tilted(part, spin, level, middle, [deep, thick])
}

/// What stands over `part` seen from `view`, mm, and the cell: the bar cut
/// exactly to the surface of `cut_to` from each of `cuts`.
fn stands_over(of: Of, cut_to: &Placed, part: &Placed, cuts: &[f64], view: f64) -> (f64, f64) {
    // The last turn, to no quarter angle, has the list laid from the axis.
    let mut steps: Vec<Step> = cuts.iter().chain([&view]).enumerate().map(|(k, a)| to(&format!("t{k}"), *a)).collect();
    steps.push(to("slant", 33.0));
    let mut p = if of.round { round_bar(32.13, vec![corners([4.0, 4.0, 12.0, 9.0])], steps) } else { held_free(steps) };
    let size = of.size();
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (size[0], size[1]);
    design.regions.truncate(1);
    p.base.thickness = size[2];
    let (laying, turned) = (Laying::of(&p).unwrap(), lyings(&p));
    let seen = |(part, placed): &Placed, lying: Lying| match lying {
        Lying::Slant(slant) => slant_map(part, placed, &laying, slant, "map".into()).unwrap(),
        Lying::Lie(_) => turned_map(&placed.place(part), lying.numbers(), size, laying.at(lying), laying.size_at(lying)[2], "map".into()),
    };
    let mut cache = Cache::default();
    timeline_with(&p, &mut cache, None).unwrap();
    let mut stock = (*stock_after(&cache, &p, 0).unwrap()).clone();
    for (k, &lying) in turned[..cuts.len()].iter().enumerate() {
        if k > 0 {
            stock.turn_to(lying, size, 1);
        }
        let mut to = vec![-laying.size_at(lying)[2] as f32; stock.map.z.len()];
        for (ix, iy, cell) in seen(cut_to, lying).cells() {
            to[iy * stock.map.nx + ix] = cell.top.unwrap_or(to[iy * stock.map.nx + ix]);
        }
        stock.map.z.iter_mut().zip(to).for_each(|(z, to)| *z = z.min(to));
    }
    stock.turn_to(turned[cuts.len()], size, 1);
    let held = check_part(&stock.map, &seen(part, turned[cuts.len()]), 1e-3, &[], None, None, |_, _, _| {}).0;
    let most = [held.left, held.left_sloped].into_iter().flatten().map(|found| found.most).fold(0.0, f64::max);
    (most, stock.map.cell)
}

/// Which direction is cut from and which is seen from.
#[derive(Clone, Copy, Debug)]
enum Way {
    QuarterToSlant,
    SlantToQuarter,
    SlantToSlant,
}

const WAYS: [Way; 3] = [Way::QuarterToSlant, Way::SlantToQuarter, Way::SlantToSlant];

/// The most that stands falsely over `n` parts with walls `steep` degrees as
/// they are seen, and the cell: blocks and bosses by turns, upright as they
/// are cut or not, askew in the bar or not, each at another place. At 90 the
/// walls are upright to the view, and lean as they are cut.
fn most_beside(of: Of, way: Way, steep: f64, n: u64) -> (f64, f64) {
    let one = |k: u64| {
        let mut dice = Dice((k + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let slope = if k % 2 == 0 || steep < 60.0 || steep == 90.0 { 90.0 } else { dice.throw(50.0, steep - 2.0) };
        // The block level as it is cut, or at 90 as it is seen.
        let off = if steep == 90.0 { dice.throw(10.0, 60.0) } else { (slope - steep).abs() };
        let thousandth = |v: f64| (v * 1000.0).round() / 1000.0;
        let (cut, view) = match way {
            Way::QuarterToSlant => (if k % 3 == 0 { 90.0 } else { 0.0 }, off),
            Way::SlantToQuarter => (360.0 - off, off),
            Way::SlantToSlant => (dice.throw(5.0, 80.0), off),
        };
        let (cut, view) = (thousandth(cut), thousandth(cut + view));
        let level = if steep == 90.0 { view } else { cut };
        let high = dice.throw(2.0, 7.0);
        let high = if slope == 90.0 { high } else { high.min(3.0 * slope.to_radians().tan()) };
        let part = walled([10.0, 8.0, high], slope, steep < 90.0 && k % 4 > 1);
        let spin = if k % 5 == 0 { 0.0 } else { dice.throw(0.0, 90.0) };
        let middle = [of.long / 2.0 + dice.throw(0.0, 0.3), dice.throw(-1.0, 1.0), dice.throw(-1.0, 1.0)];
        let part = lying(of, &part, spin, level, middle);
        stands_over(of, &part, &part, &[cut], view)
    };
    side_by_side(n, one).into_iter().fold((0.0, 0.0), |(most, _), (one, cell)| (f64::max(most, one), cell))
}

/// The same over ridges whose faces meet at `between` degrees, seen from
/// above: each face cut with the bar turned to bring it up, or both from one
/// side of the ridge.
fn most_over_a_ridge(of: Of, between: f64, n: u64) -> (f64, f64) {
    let one = |k: u64| {
        let mut dice = Dice((k + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let level = if k % 3 == 0 { 0.0 } else { (dice.throw(100.0, 170.0) * 1000.0).round() / 1000.0 };
        let middle = [of.long / 2.0 + dice.throw(0.0, 0.3), dice.throw(-1.0, 1.0), dice.throw(-1.0, 1.0)];
        let part = lying(of, &ridge(between), 0.0, level, middle);
        let cuts = if k % 2 == 0 { vec![level + 90.0 - between / 2.0, level - 90.0 + between / 2.0] } else { vec![level + between / 3.0] };
        stands_over(of, &part, &part, &cuts, level)
    };
    side_by_side(n, one).into_iter().fold((0.0, 0.0), |(most, _), (one, cell)| (f64::max(most, one), cell))
}

fn side_by_side<T: Send>(n: u64, one: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let (next, all) = (std::sync::atomic::AtomicU64::new(0), std::sync::Mutex::new(Vec::new()));
    std::thread::scope(|threads| {
        for _ in 0..n.min(12) {
            threads.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= n {
                    break;
                }
                let found = one(k);
                all.lock().unwrap().push(found);
            });
        }
    });
    all.into_inner().unwrap()
}

/// What is said of material truly left on a block seen at 30 from the
/// direction it was cut in: `over` its top, or a skin `beside` its walls,
/// upright as they were cut and 60, 75 or 85 steep as they are seen.
fn truly_left(of: Of, steep: f64, over: f64, beside: f64) -> (f64, f64) {
    let (cut, view, high) = (20.0, 110.0 - steep, 5.0);
    let (s, c) = f64::to_radians(cut).sin_cos();
    let middle = [of.long / 2.0 + 0.013, 0.027, 0.041];
    let part = lying(of, &walled([10.0, 8.0, high], 90.0, false), 0.0, cut, middle);
    let raised = [middle[0], middle[1] + s * over / 2.0, middle[2] + c * over / 2.0];
    let left = lying(of, &walled([10.0 + 2.0 * beside, 8.0 + 2.0 * beside, high + over], 90.0, false), 0.0, cut, raised);
    stands_over(of, &left, &part, &[cut], view)
}

#[test]
#[ignore = "a measurement, printed"]
fn slant_steep_measured() {
    let bars = [("flat", 20.0, 60), ("round", 20.0, 60), ("flat", 476.0, 12), ("round", 440.0, 12), ("flat", 680.0, 12), ("flat", 1890.0, 12)];
    let bars = bars.map(|(name, long, n)| (name, Of { long, round: name == "round" }, n));
    for (name, of, n) in bars {
        for way in WAYS {
            for steep in [30.0, 45.0, 60.0, 75.0, 85.0, 90.0] {
                let (most, cell) = most_beside(of, way, steep, n);
                println!("{name:5} cell {cell} {way:?} walls {steep}: {most:.3} mm, {:.2} cells", most / cell);
            }
        }
        for between in [90.0, 75.0, 60.0, 45.0, 30.0] {
            let (most, cell) = most_over_a_ridge(of, between, n);
            println!("{name:5} cell {cell} ridge of {between}: {most:.3} mm, {:.2} cells", most / cell);
        }
        if name == "flat" {
            for steep in [60.0, 75.0, 85.0] {
                for (over, beside) in [(0.1, 0.0), (0.3, 0.0), (0.5, 0.0), (0.0, 0.1), (0.0, 0.2), (0.0, 0.3), (0.0, 0.5)] {
                    let (most, cell) = truly_left(of, steep, over, beside);
                    let said = most >= least_said_with_a_slant(0.05, cell);
                    println!("{name:5} cell {cell} walls {steep}, truly left {over} over, {beside} beside: {most:.3} mm, {:.2} cells, said {said}", most / cell);
                }
            }
        }
    }
}

/// That what stands falsely beside walls of each steepness is no more than
/// what is said in a list with a slant covers, and is truly something: the
/// views are read through the walk.
#[track_caller]
fn is_covered(of: Of, way: Way, n: u64) {
    for steep in [30.0, 45.0, 60.0, 75.0, 85.0, 90.0] {
        let (most, cell) = most_beside(of, way, steep, n);
        assert!(most > 0.5 * cell, "{way:?}, {steep}: {most}");
        assert!(most < least_said_with_a_slant(0.0, cell), "{way:?}, walls {steep} steep: {most} mm falsely left, {:.2} cells", most / cell);
    }
}

#[test]
fn a_part_cut_at_a_quarter_angle_is_not_said_to_hold_material_seen_at_a_slant() {
    is_covered(FLAT, Way::QuarterToSlant, 10);
    is_covered(ROUND, Way::QuarterToSlant, 6);
}

#[test]
fn a_part_cut_at_a_slant_is_not_said_to_hold_material_seen_at_a_quarter_angle() {
    is_covered(FLAT, Way::SlantToQuarter, 10);
    is_covered(ROUND, Way::SlantToQuarter, 6);
}

#[test]
fn a_part_cut_at_one_slant_is_not_said_to_hold_material_seen_at_another() {
    is_covered(FLAT, Way::SlantToSlant, 10);
    is_covered(ROUND, Way::SlantToSlant, 6);
}

/// On cells more than twice as wide the same number of them covers it.
#[test]
fn on_wider_cells_the_same_number_of_them_covers_what_stands_falsely() {
    let wide = Of { long: 680.0, round: false };
    for (way, steep) in [(Way::QuarterToSlant, 45.0), (Way::SlantToSlant, 75.0)] {
        let (most, cell) = most_beside(wide, way, steep, 3);
        assert_eq!(cell, 0.12);
        assert!(most > 0.5 * cell && most < least_said_with_a_slant(0.0, cell), "{way:?}, {steep}: {most}");
    }
}

/// A block standing askew in the bar with room all round it, cut by steps at 0:
/// `short` of its top, and round its walls to them. Then, turned to `degrees`,
/// the bar faced, and turned back.
fn cut_by_steps(short: f64, degrees: f64) -> Timeline {
    let (size, spin, up) = ([10.0, 8.0, 6.0], 20.0, 0.5);
    let (sin, cos) = f64::to_radians(spin).sin_cos();
    let middle = [30.0, DEEP / 2.0];
    let outline = [[-5.0, -4.0], [5.0, -4.0], [5.0, 4.0], [-5.0, 4.0]].map(|[x, y]: [f64; 2]| [middle[0] + x * cos - y * sin, middle[1] + x * sin + y * cos]);
    let over = THICK / 2.0 - up - size[2] / 2.0;
    let steps = vec![
        crate::turn::tests::pocket("round", 20, THICK - 1.0),
        crate::turn::tests::pocket("over", 21, over - short),
        to("t", degrees),
        facing("f", 1.0),
        to("t0", 0.0),
    ];
    let mut p = held_free(Vec::new());
    p.steps = steps;
    p.design.as_mut().unwrap().regions.extend([DesignRegion { holes: vec![outline.to_vec()], ..shape(20, [11.0, 4.0, 49.0, 40.0]) }, shape(21, [22.0, 14.0, 38.0, 30.0])]);
    let block = plate(size[0], size[1], size[2]);
    let (part, placed) = tilted(&block, spin, 0.0, [middle[0], 0.0, up], [DEEP, THICK]);
    let (p, mut maps) = holding(p, &part, &placed);
    give(&mut maps, &p, &part, &placed);
    went(&p, &maps)
}

/// The most said to be left of the block, on its flat faces and its sloped
/// ones: at the end of a side, by number.
fn left_at_end(t: &Timeline, side: usize) -> Option<f64> {
    let end = t.models[0].turned.sides[side - 1].end.unwrap();
    [end.left, end.left_sloped].into_iter().flatten().map(|found| found.most).reduce(f64::max)
}

/// Cut by the moves of steps to its surface, its walls leaning by
/// `degrees` as the slant sees them: nothing is said left, by the step at the slant, at the
/// end, among the places or in a picture. Left 0.02 more than the number over
/// its top it is said, at the slant and at the end; left less, it is not.
fn beside_its_walls_nothing_is_left_and_what_is_left_is_said(degrees: f64) {
    let t = cut_by_steps(0.0, degrees);
    let least = least_said_with_a_slant(t.smallest, t.simulated_cell);
    let slant = &t.models[0].turned.sides[1];
    assert!(!slant.not_checked, "{degrees}");
    assert_eq!((left_at_end(&t, 2), left_at_end(&t, 3)), (None, None), "{degrees}");
    assert_eq!((slant.places.as_ref().unwrap().count, t.models[0].places.count), (0, 0), "{degrees}");
    let held = t.steps[3].against[0].held;
    assert_eq!((held.left, held.left_sloped, held.cut_into), (None, None, None), "{degrees}");
    assert!(t.snapshots[4..].iter().all(|shot| shot.against.iter().all(|v| v.is_nan() || *v == 0.0)), "{degrees}");
    assert!(t.models[0].turned.not_checked_on.is_empty());

    let t = cut_by_steps(least + 0.02, degrees);
    let at_0 = left_at_end(&t, 3).expect("said at 0");
    assert!((at_0 - least - 0.02).abs() < 2e-3, "{degrees}: {at_0}");
    let at_slant = left_at_end(&t, 2).expect("said at the slant");
    assert!(at_slant > least && at_slant < 2.0 * least + 0.03, "{degrees}: {at_slant}");
    assert!(t.steps[3].against[0].held.left_sloped.is_some(), "{degrees}");
    assert!(t.snapshots[4].against.iter().any(|v| *v > 0.0), "{degrees}");

    let t = cut_by_steps(least - 0.02, degrees);
    assert_eq!(left_at_end(&t, 3), None, "{degrees}");
}

#[test]
fn a_block_cut_by_steps_seen_with_walls_60_steep_says_what_is_left_and_nothing_beside_them() {
    let _open = no_walls();
    beside_its_walls_nothing_is_left_and_what_is_left_is_said(30.0);
}

#[test]
fn a_block_cut_by_steps_seen_with_walls_75_steep_says_what_is_left_and_nothing_beside_them() {
    let _open = no_walls();
    beside_its_walls_nothing_is_left_and_what_is_left_is_said(15.0);
}

#[test]
fn a_block_cut_by_steps_seen_with_walls_85_steep_says_what_is_left_and_nothing_beside_them() {
    let _open = no_walls();
    beside_its_walls_nothing_is_left_and_what_is_left_is_said(5.0);
}

/// The same block in a list of quarter angles alone: what is left over it is
/// said from the smallest difference, as it was, and beside its walls nothing.
#[test]
fn at_quarter_angles_alone_the_same_block_says_what_is_left_from_the_smallest_difference() {
    let _open = no_walls();
    let t = cut_by_steps(0.0, 180.0);
    // From below, 1 faced off what was under it.
    assert!((left_at_end(&t, 2).unwrap() - (THICK / 2.0 + 0.5 - 3.0 - 1.0)).abs() < 1e-3);
    assert_eq!((left_at_end(&t, 3), t.models[0].places.count), (None, 0));
    let t = cut_by_steps(0.06, 180.0);
    assert!(t.smallest < 0.06 && 0.06 < least_said_with_a_slant(t.smallest, t.simulated_cell));
    assert!((left_at_end(&t, 3).unwrap() - 0.06).abs() < 1e-3);
    assert!((t.steps[1].against[0].held.left.unwrap().most - 0.06).abs() < 1e-3);
}

/// Over an edge as well, down to one whose faces meet at 45 degrees. A
/// sharper one is a limit: its very edge falls between two cells of the
/// part's map, and the stock is said to stand more than the number over it.
#[test]
fn over_a_sharp_edge_the_number_covers_down_to_45_degrees_a_limit() {
    for of in [FLAT, ROUND] {
        for (between, covered) in [(90.0, true), (60.0, true), (45.0, true), (20.0, false)] {
            let (most, cell) = most_over_a_ridge(of, between, 12);
            assert_eq!(most < least_said_with_a_slant(0.0, cell), covered, "{between}: {:.2} cells", most / cell);
        }
    }
}
