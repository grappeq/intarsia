//! The stock of a list with a slant, turned as the list turns it and cut by
//! moves given to the simulation: held to a cross-section drawn fine, to
//! places worked out by hand, and to itself, turned there and back.

use std::collections::HashMap;

use super::*;
use crate::against::Window;
use crate::gcode::Segment;
use crate::sim::simulate_segments;
use crate::tools::fixtures::end_mill;
use crate::views::tests::walk::drawn::{hold, seen as turned};
use crate::views::walk::View;

/// Neither square in section nor a whole number of cells across.
const DEEP: f64 = 23.3;
const THICK: f64 = 17.1;
const CELL: f64 = 0.5;

pub(super) fn flat() -> Shape {
    Shape::Rectangular { deep: DEEP, thick: THICK }
}

pub(super) fn round_bar() -> Shape {
    Shape::Round { diameter: 21.3 }
}

pub(super) fn at(degrees: f64) -> Angle {
    Angle::of(degrees).unwrap()
}

/// A slot of the 3.175 mm bit from `a` to `b`, `u` counted from the axis, its
/// floor `deep` below the highest the bar reaches there.
#[derive(Clone, Copy)]
struct Slot {
    a: [f64; 2],
    b: [f64; 2],
    deep: f64,
}

/// A bar taken through turns and cuts, and beside it what truly is gone:
/// each direction's own cuts on a fresh bar, laid from the axis.
struct Taken {
    stock: Workpiece,
    bar: Bar<Shape>,
    size: [f64; 3],
    cuts: Vec<View>,
}

impl Taken {
    fn new(section: Shape, len: f64, parts: bool) -> Taken {
        let size = match section {
            Shape::Rectangular { deep, thick } => [len, deep, thick],
            Shape::Round { diameter } => [len, diameter, diameter],
        };
        let stock = Workpiece::first_by_angle(section, size, CELL, parts, 1);
        Taken { stock, bar: Bar { len, cell: CELL, section }, size, cuts: Vec::new() }
    }

    fn turn(&mut self, degrees: f64) {
        assert!(self.stock.turn_to(Lying::at(at(degrees)), self.size, 1).is_empty());
        assert_eq!(self.stock.lying(), Lying::at(at(degrees)));
    }

    fn up(&self) -> f64 {
        self.stock.lying().angle().unwrap().degrees()
    }

    /// Cuts the stock on the page of the bar as it lies, as a step does, and
    /// the fresh bar of that direction from the axis.
    fn cut(&mut self, slots: &[Slot]) {
        let angle = self.up();
        let [wide, high] = self.bar.section.seen(angle);
        let moves = |shift: f64| -> Vec<Segment> {
            let of = |s: &Slot| {
                let p = |[x, u]: [f64; 2], z: f64| [x, u + shift, z];
                let feed = |from, to| Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None };
                [feed(p(s.a, 2.0), p(s.a, -s.deep)), feed(p(s.a, -s.deep), p(s.b, -s.deep)), feed(p(s.b, -s.deep), p(s.b, 2.0))]
            };
            slots.iter().flat_map(of).collect()
        };
        let tools = HashMap::from([(1, end_mill())]);
        simulate_segments(&mut self.stock.map, &moves(wide / 2.0), &tools, high + 5.0);
        let whole = Window { x0: 0, y0: 0, w: self.stock.map.nx, h: self.stock.map.ny };
        self.stock.after_cut(Some(whole));
        if self.cuts.iter().all(|view| view.angle != angle) {
            self.cuts.push(self.bar.fresh(angle));
        }
        let view = self.cuts.iter_mut().find(|view| view.angle == angle).unwrap();
        simulate_segments(&mut view.map, &moves(0.0), &tools, high + 5.0);
    }

    /// `map`, on the page at `degrees`, from the axis.
    fn from_the_axis(&self, degrees: f64, map: &HeightMap) -> View {
        let mut view = self.bar.fresh(degrees);
        assert_eq!((view.map.nx, view.map.ny), (map.nx, map.ny));
        let shift = map.start[1] - view.map.start[1];
        assert!((shift - self.bar.section.seen(degrees)[0] / 2.0).abs() < 1e-9, "{shift}");
        view.map.z.clone_from(&map.z);
        view
    }

    /// Nothing less than stands is said by the stock as it lies, from above
    /// and from below, nor seen from any other angle asked.
    fn holds(&self) {
        let up = self.up();
        let less = |said: &View| {
            let held = hold(&self.bar, &self.cuts, &self.bar.fresh(said.angle), said, 4, false);
            assert!(held.points > 20_000, "{}", held.points);
            held.less
        };
        let top = self.from_the_axis(up, &self.stock.map);
        assert_eq!(less(&top), 0, "at {up}");
        // The check sees a stock said too low.
        let mut low = top.clone();
        low.map.z.iter_mut().for_each(|z| *z -= CELL as f32 / 2.0);
        assert!(less(&low) > 0);
        // The underside, as the direction half a turn round sees it: an open
        // cell has nothing standing over it either way.
        let (under, t) = self.stock.underside().unwrap();
        let mut below = self.bar.fresh((up + 180.0) % 360.0);
        let rows = under.chunks(self.stock.map.nx).rev().flatten();
        below.map.z = rows.map(|u| if *u == 0.0 { -t } else { -t - u }).collect();
        assert_eq!(less(&below), 0, "from below, at {up}");
        for angle in [0.0, 30.0, 90.0, 137.0, 180.0, 210.0, 270.0] {
            let said = self.stock.seen_at(at(angle)).unwrap();
            assert_eq!(less(&self.from_the_axis(angle, &said.map)), 0, "at {up}, seen from {angle}");
        }
    }
}

/// Slots of a direction, off the middle both ways: a blind one and one that
/// goes right through the bar.
fn slots(k: usize) -> [Slot; 2] {
    let u = [2.3, -3.4, 4.1, -1.7][k % 4];
    [Slot { a: [2.0 + k as f64, u - 20.0], b: [2.0 + k as f64, u], deep: 7.3 }, Slot { a: [9.2, -u], b: [10.6, -u], deep: 40.0 }]
}

/// Cut at 0, 90 and 30, each right through too, and turned on: at every turn
/// at least what the cross-section drawn fine holds.
fn never_less(section: Shape) {
    let mut taken = Taken::new(section, 14.0, false);
    taken.cut(&slots(0));
    taken.holds();
    for (k, degrees) in [90.0, 30.0, 0.0, 210.0, 30.0, 270.0].into_iter().enumerate() {
        taken.turn(degrees);
        taken.holds();
        if k < 2 || degrees == 210.0 {
            taken.cut(&slots(k + 1));
            taken.holds();
        }
    }
    assert!(taken.stock.map.z.iter().any(|z| *z == -taken.stock.underside().unwrap().1), "some cell is open");
}

#[test]
fn a_flat_bar_turned_through_a_list_is_never_said_less_than_stands() {
    never_less(flat());
}

#[test]
fn a_round_bar_turned_through_a_list_is_never_said_less_than_stands() {
    never_less(round_bar());
}

/// Two maps' heights the same, to the bit; where the first differs, if not.
pub(super) fn bit_for_bit(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len());
    let differ = a.iter().zip(b).position(|(a, b)| a.to_bits() != b.to_bits());
    assert!(differ.is_none(), "at {differ:?}: {:?} and {:?}", a[differ.unwrap()], b[differ.unwrap()]);
}

pub(super) fn same(a: &Workpiece, b: &Workpiece) {
    assert_eq!((a.map.nx, a.map.ny, a.map.start), (b.map.nx, b.map.ny, b.map.start));
    bit_for_bit(&a.map.z, &b.map.z);
    bit_for_bit(a.underside().unwrap().0, b.underside().unwrap().0);
    assert!(a.owner == b.owner && a.underside().unwrap().1 == b.underside().unwrap().1);
}

/// Turned to 30 and back with nothing cut there, fresh, after cuts at 0, and
/// with cuts from other directions too.
#[test]
fn a_bar_turned_to_a_slant_and_back_is_the_bar_it_was() {
    for section in [flat(), round_bar()] {
        let mut taken = Taken::new(section, 14.0, false);
        let there_and_back = |taken: &mut Taken| {
            let (was, up) = (taken.stock.clone(), taken.up());
            for passed in [30.0, 211.5] {
                taken.turn(passed);
            }
            taken.turn(up);
            same(&taken.stock, &was);
        };
        there_and_back(&mut taken);
        taken.cut(&slots(0));
        there_and_back(&mut taken);
        for (k, degrees) in [90.0, 45.0, 0.0].into_iter().enumerate() {
            taken.turn(degrees);
            taken.cut(&slots(k + 1));
            there_and_back(&mut taken);
        }
    }
}

/// A view for each direction cut, once, by the thousandth of a degree; none
/// for one passed with no cut, a quarter angle or a slant.
#[test]
fn a_view_is_kept_for_each_direction_cut_and_for_no_other() {
    let mut taken = Taken::new(flat(), 14.0, false);
    let kept = |taken: &Taken| taken.stock.by_angle().unwrap().1.kept.iter().map(|view| view.angle.degrees()).collect::<Vec<_>>();
    for passed in [30.0, 90.0, 30.001] {
        taken.turn(passed);
    }
    assert!(kept(&taken).is_empty());
    taken.turn(30.0);
    taken.cut(&slots(1));
    let cut = taken.stock.clone();
    taken.turn(0.0);
    assert_eq!(kept(&taken), [30.0]);
    taken.cut(&slots(3));
    taken.turn(30.001);
    assert_eq!(kept(&taken), [0.0, 30.0]);
    taken.turn(30.0);
    assert_eq!(kept(&taken), [0.0]);
    // What was cut at 30 is there, to the bit, or the cuts at 0 went deeper.
    assert!(taken.stock.map.z.iter().zip(&cut.map.z).all(|(now, then)| now <= then));
    let lowest = |stock: &Workpiece, y: f64| stock.map.sample(3.0, y).unwrap();
    let u = taken.bar.section.seen(30.0)[0] / 2.0 + slots(1)[0].b[1];
    assert_eq!(lowest(&taken.stock, u), lowest(&cut, u));
    assert_eq!(lowest(&cut, u), -7.3);
    // Its own cuts alone go aside: what lowered it at 30 is the others'.
    taken.turn(180.0);
    let own = &taken.stock.by_angle().unwrap().1.kept[1].own.map;
    bit_for_bit(&own.z, &cut.map.z);
}

/// Where a hole of the bit, cut right through at `there` a distance `u` off
/// the axis, shows at `here` on the face the bar first had up: the rows, from
/// the axis, over the slab through its middle.
fn shows(there: f64, u: f64, here: f64) {
    let mut taken = Taken::new(flat(), 14.0, false);
    if there != 0.0 {
        taken.turn(there);
    }
    let hole = Slot { a: [7.1, u], b: [7.1, u], deep: 40.0 };
    taken.cut(&[hole]);
    taken.turn(here);
    let (b, r) = (THICK / 2.0, end_mill().diameter / 2.0);
    // The side of the hole through `u` where it meets the face, seen there.
    let mouth = |u: f64| {
        let (s, c) = there.to_radians().sin_cos();
        turned(here, [(u + b * s) / c, b])[0]
    };
    let said = taken.from_the_axis(here, &taken.stock.map).map;
    let fresh = taken.bar.fresh(here).map;
    let column = (7.1 / CELL) as usize;
    // Rows over that face alone, whose far edge is seen at `edge`.
    let ends = [-DEEP / 2.0, DEEP / 2.0].map(|y| turned(here, [y, b])[0]);
    let lowered: Vec<f64> = (0..said.ny)
        .map(|j| (j, said.start[1] + (j as f64 + 0.5) * CELL))
        .filter(|(j, v)| *v > ends[0] && *v < ends[1] && said.at(column, *j) < fresh.at(column, *j) - 0.3)
        .map(|(_, v)| v)
        .collect();
    let (from, to) = (lowered[0], lowered[lowered.len() - 1]);
    let near = 2.0 * CELL;
    assert!((from - mouth(u - r)).abs() < near && (to - mouth(u + r)).abs() < near, "cut at {there}, seen at {here}: {from} to {to}, not {} to {}", mouth(u - r), mouth(u + r));
    assert_eq!(lowered.len(), ((to - from) / CELL).round() as usize + 1, "one hole");
}

/// A hole cut at 30 shows at 0, and one cut at 0 at 30, where it is.
#[test]
fn a_hole_cut_at_one_angle_shows_at_another_where_it_is() {
    for u in [-3.7, 0.0, 2.6] {
        shows(30.0, u, 0.0);
        shows(0.0, u, 30.0);
        shows(330.0, -u, 0.0);
        shows(0.0, u, 330.0);
    }
}

/// A slot from 30 and one from 210 over the same cells: where the two floors
/// come together the cells are open, right through.
#[test]
fn a_cut_at_a_slant_that_meets_the_far_sides_opens_the_cells() {
    for section in [flat(), round_bar()] {
        let mut taken = Taken::new(section, 14.0, false);
        let [_, high] = section.seen(30.0);
        let slot = |u: f64, deep: f64| Slot { a: [4.0, u], b: [10.0, u], deep };
        taken.turn(30.0);
        taken.cut(&[slot(1.9, high * 0.6)]);
        taken.turn(210.0);
        let place = |taken: &Taken| [7.0, taken.bar.section.seen(210.0)[0] / 2.0 - 1.9];
        let thick = |taken: &Taken| {
            let [x, y] = place(taken);
            taken.stock.thickness_at(high, x, y).unwrap()
        };
        // The bar's own surface from 210 lies below its highest there.
        let row = (place(&taken)[1] - taken.stock.map.start[1]) / CELL;
        let own = f64::from(taken.bar.fresh(210.0).map.at(0, row as usize));
        assert!(own < -0.01 && (thick(&taken) - high * 0.4 - own).abs() < 0.01, "{}", thick(&taken));
        taken.cut(&[slot(-1.9, high * 0.4 - 0.2)]);
        assert!((thick(&taken) - 0.2).abs() < 0.01, "{}", thick(&taken));
        taken.cut(&[slot(-1.9, high * 0.4)]);
        let [x, y] = place(&taken);
        assert_eq!((thick(&taken), taken.stock.map.sample(x, y)), (0.0, Some(-high as f32)));
        let left = taken.stock.left(high, [6.0, y - 1.0, 8.0, y + 1.0]);
        assert_eq!((left.open, left.thinnest), (left.cells, None));
        // Turned on, and back to 30, it is open still.
        taken.turn(30.0);
        assert_eq!(taken.stock.map.sample(x, taken.bar.section.seen(30.0)[0] / 2.0 + 1.9), Some(-high as f32));
        taken.holds();
    }
}

/// Asked from the angle up the stock's own map is given; from another what a
/// turn there brings up; and as it was last up, nothing cut since is in it.
#[test]
fn the_stock_is_seen_from_any_angle() {
    let mut taken = Taken::new(flat(), 14.0, true);
    taken.cut(&slots(0));
    taken.turn(30.0);
    let at_30 = taken.stock.clone();
    taken.cut(&slots(2));
    let cut = taken.stock.clone();
    taken.turn(90.0);
    taken.cut(&slots(1));
    let last = taken.stock.as_last_up_at(at(30.0)).unwrap();
    bit_for_bit(&last.map.z, &cut.map.z);
    assert!(last.map.z != at_30.map.z);
    let own = taken.stock.seen_at(at(90.0)).unwrap();
    assert_eq!((own.lying, &own.map, own.thickness), (Lying::at(at(90.0)), &taken.stock.map, DEEP));
    for angle in [0.0, 30.0, 77.7, 180.0, 210.0, 270.0] {
        let seen = taken.stock.seen_at(at(angle)).unwrap();
        let mut there = Taken { stock: taken.stock.clone(), cuts: Vec::new(), ..taken };
        there.turn(angle);
        let t = -there.stock.underside().unwrap().1;
        assert_eq!((seen.map.start, seen.map.ny), (there.stock.map.start, there.stock.map.ny));
        assert!((seen.thickness - f64::from(-t)).abs() < 1e-5);
        // But for a cell a turn opens where less than a sliver is left.
        assert!(seen.map.z.iter().zip(&there.stock.map.z).all(|(a, b)| a == b || *b == t && *a >= *b), "{angle}");
        let differ = seen.map.z.iter().zip(&there.stock.map.z).filter(|(a, b)| a != b).count();
        assert!(differ < 20, "{angle}: {differ}");
        taken.stock = {
            there.turn(90.0);
            same(&there.stock, &taken.stock);
            there.stock
        };
    }
    assert!(taken.stock.as_last_up_at(at(31.0)).is_none());
    // Passed again with nothing cut there, it is as it stood that time.
    let last = taken.stock.as_last_up_at(at(30.0)).unwrap();
    assert!(last.map.z != cut.map.z && last.map == taken.stock.seen_at(at(30.0)).unwrap().map);
    // By the face: the four about X, and not the ends.
    let (lie, map, by) = taken.stock.seen_from(Face::Top).unwrap();
    assert_eq!((lie, map), (Lie::FIRST, taken.stock.seen_at(at(0.0)).unwrap().map));
    assert_eq!(by.len(), taken.stock.seen_at(at(0.0)).unwrap().map.z.len());
    assert_eq!(taken.stock.seen_from(Face::Back).unwrap().1, taken.stock.map);
    for end in [Face::Left, Face::Right] {
        assert!(taken.stock.seen_from(end).is_none() && taken.stock.as_last_up(end).is_none());
    }
    assert!(taken.stock.as_last_up(Face::Top).is_some() && taken.stock.as_last_up(Face::Front).is_none());
}

/// Who cut into a part goes aside with its view and comes back with it; a
/// cell cut through from the direction opposite has that one's mark, in the
/// very cell, and one another direction opened keeps its own.
#[test]
fn who_cut_into_a_part_is_brought_across_between_opposite_directions_alone() {
    let mut taken = Taken::new(flat(), 14.0, true);
    taken.turn(30.0);
    let through = Slot { a: [4.0, 3.0], b: [4.0, 3.0], deep: 40.0 };
    taken.cut(&[through, Slot { a: [10.0, -2.0], b: [10.0, -2.0], deep: 5.0 }]);
    let depth = taken.stock.map.z.clone();
    for (mark, z) in taken.stock.cut_by.iter_mut().zip(&depth) {
        *mark = if *z < -4.9 { 2 } else { 0 };
    }
    let marks = taken.stock.cut_by.clone();
    let nx = taken.stock.map.nx;
    taken.turn(210.0);
    let t = -taken.stock.underside().unwrap().1;
    let mirrored: Vec<u8> = marks.chunks(nx).rev().flatten().copied().collect();
    assert_eq!(taken.stock.cut_by_underneath(), mirrored);
    let open = depth.chunks(nx).rev().flatten().map(|z| *z <= t);
    for (at, (open, mark)) in open.zip(&taken.stock.cut_by).enumerate() {
        assert_eq!(*mark, if open { mirrored[at] } else { 0 }, "{at}");
    }
    assert!(taken.stock.cut_by.contains(&2));
    // From an angle that is not opposite nothing is brought across.
    taken.turn(100.0);
    assert!(taken.stock.cut_by.iter().all(|mark| *mark == 0));
    taken.turn(30.0);
    assert_eq!(taken.stock.cut_by, marks);
}

/// The fresh bar: a roof on a slant with a corner for its ridge, an arch of a
/// round one, no cell of it open, on a page as wide as it is seen.
#[test]
fn a_fresh_bar_has_no_open_cell_at_any_angle() {
    for section in [flat(), round_bar()] {
        let mut taken = Taken::new(section, 3.0, false);
        for degrees in (1..360).step_by(7).map(f64::from).chain([0.001, 89.999, 90.0, 180.0, 270.0]) {
            taken.turn(degrees);
            let [wide, high] = section.seen(degrees);
            let (under, t) = taken.stock.underside().unwrap();
            let map = &taken.stock.map;
            assert!((f64::from(t) - high).abs() < 1e-5 && map.z.iter().zip(under).all(|(z, u)| *z <= 0.0 && z - u > 0.001), "{degrees}");
            assert!((map.start[1] + map.start[1] + map.ny as f64 * CELL - wide).abs() < 1e-9);
            assert!(map.z.iter().all(|z| *z <= 0.0) && map.z.iter().any(|z| *z > -CELL as f32));
            let fresh = taken.stock.fresh().unwrap();
            assert!(map.z.chunks(map.nx).zip(&fresh.top).all(|(row, top)| row[0] == *top));
            assert!(under.chunks(map.nx).zip(&fresh.under).all(|(row, low)| row[0] == *low));
        }
    }
}

/// An edge that was up and not cut is no view, and is given as it stood when
/// it was last up, what was cut before in it and nothing cut since, until a
/// step cuts there; a slant that was passed is not.
#[test]
fn an_edge_passed_with_no_cut_is_given_as_it_stood() {
    for section in [flat(), round_bar()] {
        let mut taken = Taken::new(section, 14.0, false);
        taken.cut(&slots(0));
        taken.turn(30.0);
        taken.cut(&slots(1));
        taken.turn(270.0);
        let stood = taken.stock.map.clone();
        assert!(stood.z != taken.bar.fresh(270.0).map.z, "the slots show there");
        taken.turn(77.0);
        taken.turn(0.0);
        taken.cut(&slots(2));
        assert_eq!(taken.stock.as_passed(Face::Front), Some((at(270.0).lie().unwrap(), stood.clone())));
        assert!([Face::Top, Face::Back, Face::Bottom, Face::Left].iter().all(|face| taken.stock.as_passed(*face).is_none()));
        assert!(taken.stock.as_last_up(Face::Front).is_none());
        let kept = |taken: &Taken| {
            let by = taken.stock.by_angle().unwrap().1;
            (by.kept.iter().map(|view| view.angle.degrees()).collect::<Vec<_>>(), by.passed.len())
        };
        assert_eq!(kept(&taken), (vec![30.0], 1));
        // Up again it stands lower by what was cut at 0, and once cut is a view.
        taken.turn(270.0);
        let again = taken.stock.map.clone();
        assert!(again.z != stood.z && taken.stock.as_passed(Face::Front).is_none());
        taken.turn(0.0);
        assert_eq!((taken.stock.as_passed(Face::Front).unwrap().1, kept(&taken).1), (again, 1));
        taken.turn(270.0);
        taken.cut(&slots(3));
        let cut = taken.stock.map.clone();
        taken.turn(0.0);
        assert_eq!((taken.stock.as_last_up(Face::Front).unwrap().1, kept(&taken)), (cut, (vec![30.0, 270.0], 0)));
        assert!(taken.stock.as_passed(Face::Front).is_none());
        taken.holds();
    }
}
