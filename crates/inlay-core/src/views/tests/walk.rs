//! The walk of `views/walk.rs` held to what it promises: that it never says
//! less than stands, and that what it says reaches no further past it than a
//! box seen across, with none of the skins two cuts leave between them. The
//! cross-sections are drawn fine in `drawn`.

use super::*;
use crate::views::walk::rules::{Shape, ROOM};
use crate::views::walk::{underside, walk, Bar, Rectangle, Section, View, SLIVER};

pub(super) mod drawn;
mod laid;
mod opposite;

use drawn::{bar, cases, coming, cut_from, hold, pocketed, sections, seen, within, Dice, Material};

/// The view at `angle` before and after the walk.
fn walked(bar: &Bar<impl Section>, views: &[View], angle: f64) -> (View, View) {
    let before = coming(bar, views, angle);
    let mut up = before.clone();
    walk(bar, views, &mut up);
    (before, up)
}

/// The directions the sweeps read at, besides the quarter turns.
fn round() -> impl Iterator<Item = f64> {
    (0..360).step_by(7).chain([90, 180, 270]).map(f64::from)
}

/// Nothing less than stands, and enough was looked at to say so.
fn holds(bar: &Bar<Rectangle>, held: &[View], own: &[View], up: f64) {
    let (before, said) = walked(bar, held, up);
    let seen = hold(bar, own, &before, &said, 4, false);
    assert!(seen.points > 100_000, "{} points", seen.points);
    assert_eq!(seen.less, 0, "read at {up}");
    let lowered = said.map.z.iter().zip(&before.map.z).filter(|(z, was)| z < was).count();
    assert!(lowered > 50, "read at {up}: {lowered} cells lowered");
    // The check sees a view that says too little.
    let mut low = said.clone();
    low.map.z.iter_mut().for_each(|z| *z -= bar.cell as f32 / 2.0);
    assert!(hold(bar, own, &before, &low, 4, false).less > 0, "read at {up}");
}

/// Over sections drawn finer, at angles that are quarter turns and that are
/// not.
#[test]
fn the_walk_never_says_less_than_stands() {
    for (angles, up) in [(vec![0.0], 30.0), (vec![0.0, 90.0], 45.0), (vec![0.0, 270.0], 90.0), (vec![0.0, 107.0, 211.0], 322.0), (vec![0.0, 60.0, 300.0], 0.0)] {
        let (bar, views) = sections(12, &angles);
        holds(&bar, &views, &views, up);
    }
}

/// The same of a bar cut by the simulation from six directions as a list
/// would cut it, each view lowered by the ones before: against each view's
/// own cuts, nothing rounded.
#[test]
fn a_bar_cut_from_six_directions_is_never_said_less_than_stands() {
    let bar = bar([30.0, 23.3, 17.1], 0.5);
    let (held, own) = cut_from(&bar, &[0.0, 270.0, 45.0, 180.0, 90.0, 120.0]);
    for up in [30.0, 210.0, 45.0, 0.0] {
        holds(&bar, &held, &own, up);
    }
}

/// How far what is said reaches past what stands, for every case of the
/// plan's table, slab by slab: the ignored
/// `measure_how_far_a_slant_reaches_past` on fewer sections, drawn half as
/// fine. There are enough that skins come up where the walk has no rules.
#[test]
fn what_is_said_reaches_no_further_than_a_box_seen_across() {
    for (name, angles, up) in cases() {
        let (bar, views) = sections(40, &angles);
        let (before, said) = walked(&bar, &views, up);
        let held = hold(&bar, &views, &before, &said, 8, true);
        assert_eq!(held.less, 0, "{name}");
        for (which, off) in [("read", &held.read), ("own", &held.own)] {
            assert!(off.len() > 100, "{name}, {which}: {} places", off.len());
            let (nearly, all) = (within(off, 0.99), within(off, 1.0));
            assert!(nearly <= 1.4 && all <= 2.0, "{name}, {which}: 99 of 100 within {nearly:.2} cells, the furthest {all:.2}");
        }
    }
}

/// Points just under the surfaces and just inside the corners two cuts leave,
/// where a wrong rounding would show first and points on a grid do not come:
/// said to stand from every side and from below.
#[test]
fn material_just_under_a_surface_is_said_to_stand() {
    let mut dice = Dice(0x5DEE_CE66_D1CE_B00C);
    for angles in [vec![0.0, 90.0], vec![0.0, 180.0, 90.0, 270.0], vec![0.0, 30.0, 210.0], vec![10.0, 107.0, 211.0, 287.0, 301.5]] {
        let bar = bar([6.0 * 0.37, 41.3 * 0.37, 33.8 * 0.37], 0.37);
        let views = pocketed(&bar, &angles, &mut dice);
        let material = Material::of(&bar, &views);
        let mut points = Vec::new();
        while points.len() < 4000 {
            let view = &views[dice.throw(0.0, views.len() as f64) as usize];
            let map = &view.map;
            let (x, j) = (dice.throw(0.0, map.nx as f64) as usize, dice.throw(0.0, map.ny as f64) as usize);
            // Near an end of the cell as often as within it.
            let end = [2.5 * SLIVER, map.cell - 2.5 * SLIVER, dice.throw(0.0, map.cell)][dice.throw(0.0, 3.0) as usize];
            let u = map.start[1] + j as f64 * map.cell + end;
            let v = f64::from(map.z[j * map.nx + x]) + bar.section.half(view.angle)[1] - 2.5 * SLIVER;
            let at = seen(-view.angle, [u, v]);
            if material.stands(at, x) {
                points.push((at, x));
            }
        }
        for up in round() {
            covers(&bar, &views, up, &points);
        }
    }
}

/// That the view read at `up`, and the underside there, leave every one of
/// `points` standing.
fn covers(bar: &Bar<impl Section>, views: &[View], up: f64, points: &[([f64; 2], usize)]) {
    let (_, said) = walked(bar, views, up);
    let mut below = coming(bar, views, (up + 180.0) % 360.0);
    let under = underside(bar, views, &mut below);
    let high = bar.section.half(up)[1];
    for &(at, x) in points {
        let [u, v] = seen(up, at);
        let j = ((u - said.map.start[1]) / said.map.cell) as usize;
        let k = j * said.map.nx + x;
        let (top, low) = (f64::from(said.map.z[k]) + high, f64::from(under[k]) + high);
        assert!(low <= v && v <= top, "read at {up}: {at:?} of slab {x} stands at {v}, said from {low} to {top}");
    }
}

const CELL: f64 = 0.5;

/// A bar 20 by 20 cells and one long, not cut.
fn small() -> Bar<Rectangle> {
    bar([CELL, 20.0 * CELL, 20.0 * CELL], CELL)
}

/// The view of `bar` from `angle` cut down to `v` above the middle over the
/// cells from `u0` to `u1`.
fn dug(bar: &Bar<impl Section>, angle: f64, [u0, u1]: [f64; 2], v: f64) -> View {
    let mut view = bar.fresh(angle);
    let high = bar.section.half(angle)[1];
    let map = &mut view.map;
    for j in 0..map.ny {
        let u = map.start[1] + (j as f64 + 0.5) * map.cell;
        if (u0..u1).contains(&u) {
            map.z[j * map.nx] = map.z[j * map.nx].min((v - high) as f32);
        }
    }
    view
}

/// That what is said of `views`, read at any angle, reaches no more than two
/// cells past what stands.
fn no_skin(bar: &Bar<Rectangle>, views: &[View]) {
    for up in round() {
        let (before, said) = walked(bar, views, up);
        let held = hold(bar, views, &before, &said, 16, true);
        assert_eq!(held.less, 0, "read at {up}");
        for off in [&held.read, &held.own] {
            assert!(within(off, 1.0) <= 2.0, "read at {up}: {:.2} cells", within(off, 1.0));
        }
    }
}

/// Cuts from 90 and 270 that meet inside a box leave nothing between them,
/// though neither takes the box; nor do they where they leave less than is
/// taken as cut through.
#[test]
fn a_skin_between_two_opposite_cuts_is_gone() {
    let bar = small();
    for apart in [0.0, 0.9e-4] {
        // The upper quarter of the bar, from the back to 0.8 past the middle
        // and from the front to the same place.
        let views = [dug(&bar, 90.0, [-5.0, -2.5], 0.8), dug(&bar, 270.0, [2.5, 5.0], -0.8 + apart)];
        let (_, said) = walked(&bar, &views, 0.0);
        assert!(said.map.z.iter().all(|&z| z == -2.5), "{:?}", said.map.z);
        let under = underside(&bar, &views, &mut bar.fresh(180.0));
        assert!(under.iter().all(|&z| z == -10.0), "{under:?}");
        no_skin(&bar, &views);
    }
}

/// A wall left between the same cuts, however thin, stands over its cell and
/// no other.
#[test]
fn a_thin_wall_between_two_opposite_cuts_stands() {
    let bar = small();
    for apart in [5e-4, 0.05] {
        let views = [dug(&bar, 90.0, [-5.0, -2.5], 0.8), dug(&bar, 270.0, [2.5, 5.0], -0.8 + apart)];
        let (_, said) = walked(&bar, &views, 0.0);
        for (j, &z) in said.map.z.iter().enumerate() {
            assert_eq!(z, if j == 11 { 0.0 } else { -2.5 }, "column {j}");
        }
        for up in round() {
            covers(&bar, &views, up, &[([0.8 - apart / 2.0, 3.7], 0), ([0.8 - apart / 2.0, 4.99], 0)]);
        }
    }
}

/// A ledge from above, down to 0.1 over the middle, and a slot from the back
/// under it, up to 0.5: they overlap by less than a box is wide at a slant.
#[test]
fn a_skin_between_cuts_at_right_angles_is_gone() {
    let bar = small();
    let views = [dug(&bar, 0.0, [0.0, 5.0], 0.1), dug(&bar, 90.0, [-0.5, 0.5], 0.0)];
    // Turned up by 30, 45 and 60, a column through both sees down past where
    // they overlap, to the floor of the slot.
    for (up, at) in [(30.0, [1.5, 0.3]), (45.0, [1.5, 0.3]), (60.0, [2.5, 0.3])] {
        let (_, said) = walked(&bar, &views, up);
        let [u, v] = seen(up, at);
        let j = ((u - said.map.start[1]) / CELL) as usize;
        let top = f64::from(said.map.z[j]) + bar.section.half(up)[1];
        assert!(top < v - 0.5 * CELL, "read at {up}: said {top}, the skin at {v}");
    }
    no_skin(&bar, &views);
}

/// The same two pockets short of one another leave a web between them, which
/// stands however thin it is; and so does what three cuts leave of a box in a
/// corner none of them reaches.
#[test]
fn what_cuts_at_a_slant_leave_of_a_box_stands() {
    let bar = small();
    for thick in [6e-4, 0.03] {
        let views = [dug(&bar, 0.0, [0.0, 3.0], 0.5 + thick), dug(&bar, 90.0, [-0.5, 2.0], 0.0)];
        let web = 0.5 + thick / 2.0;
        for up in round() {
            covers(&bar, &views, up, &[([0.3, web], 0), ([1.5, web], 0), ([2.9, web], 0)]);
        }
    }
    // From 0, 120 and 240 to the same small way past the middle, over all of
    // the bar: a triangle about the middle is left, less than a box large.
    for left in [4e-4, 0.05] {
        let views = [0.0, 120.0, 240.0].map(|angle| dug(&bar, angle, [-9.0, 9.0], left));
        for up in round() {
            covers(&bar, &views, up, &[([0.0, 0.0], 0)]);
        }
        no_skin(&bar, &views[..2]);
    }
    // To short of the middle, nothing is.
    let views = [0.0, 120.0, 240.0].map(|angle| dug(&bar, angle, [-9.0, 9.0], -0.05));
    for up in round() {
        let (_, said) = walked(&bar, &views, up);
        let through = (-2.0 * bar.section.half(up)[1]) as f32;
        assert!(said.map.z.iter().all(|&z| z == through), "read at {up}: {:?}", said.map.z);
    }
}

/// A box a view takes whole is passed without the others, and the view's own
/// height is kept where it lies within the box that stands.
#[test]
fn an_uncut_bar_and_a_views_own_heights_are_kept() {
    let bar = small();
    for up in round() {
        let (before, said) = walked(&bar, &[], up);
        assert_eq!(before.map, said.map, "read at {up}");
        let (before, said) = walked(&bar, &[bar.fresh(0.0), bar.fresh(40.0)], up);
        assert_eq!(before.map, said.map, "read at {up}");
    }
    let views = [dug(&bar, 40.0, [-3.0, 3.0], 1.234)];
    let (before, said) = walked(&bar, &views, 40.0);
    assert_eq!(before.map, said.map);
}

/// The underside is the view from below in the cells of the one up.
#[test]
fn the_underside_is_read_from_below() {
    let bar = bar([4.0 * 0.37, 41.3 * 0.37, 33.8 * 0.37], 0.37);
    let views = pocketed(&bar, &[0.0, 75.0, 200.0], &mut Dice(77));
    for up in [20.0, 33.0, 90.0, 255.0] {
        let (_, top) = walked(&bar, &views, up);
        let (_, below) = walked(&bar, &views, (up + 180.0) % 360.0);
        let under = underside(&bar, &views, &mut coming(&bar, &views, (up + 180.0) % 360.0));
        let (nx, ny) = (top.map.nx, top.map.ny);
        let t = 2.0 * bar.section.half(up)[1];
        for j in 0..ny {
            for i in 0..nx {
                let (z, low) = (f64::from(top.map.z[j * nx + i]), f64::from(under[j * nx + i]));
                close(low, -t - f64::from(below.map.z[(ny - 1 - j) * nx + i]), "the underside");
                // Open from above and from below in the same cells.
                assert_eq!(z <= -t + 1e-3, low >= -1e-3, "read at {up}, cell {i}, {j}: {z} over {low}");
                assert!(low <= z || low >= -1e-3, "read at {up}, cell {i}, {j}: {z} over {low}");
            }
        }
    }
}

/// A cell open through is told by its underside at 0, to the bit, and no other
/// cell has that; one cut on past the bottom too.
#[test]
fn an_open_cell_has_its_underside_at_nothing_exactly() {
    let bar = bar([4.0 * 0.37, 41.3 * 0.37, 33.8 * 0.37], 0.37);
    let views = pocketed(&bar, &[0.0, 75.0, 180.0, 200.0, 255.0], &mut Dice(77));
    for up in round() {
        let mut below = coming(&bar, &views, (up + 180.0) % 360.0);
        let half = below.map.ny / 2 * below.map.nx;
        below.map.z[half] = -40.0;
        let under = underside(&bar, &views, &mut below);
        let through = (-2.0 * bar.section.half(up)[1]) as f32;
        let (nx, ny) = (below.map.nx, below.map.ny);
        let mut open = 0;
        for (k, &low) in under.iter().enumerate() {
            let z = below.map.z[(ny - 1 - k / nx) * nx + k % nx];
            assert_eq!(z <= through, low == 0.0, "read at {up}, cell {k}: {low} where the view from below has {z}");
            assert!(low <= 0.0, "read at {up}, cell {k}: {low}");
            open += usize::from(low == 0.0);
        }
        assert!(open > 0 && open < under.len(), "read at {up}: {open} open");
    }
}

/// Two columns that differ only in a row the box lies less than a sliver over
/// have each the answer it has alone, whichever is asked first.
#[test]
fn a_column_is_not_answered_by_one_that_differs_in_a_sliver() {
    // Boxes hang from the top of the bar and the rows of 90 and 270 are laid
    // from its middle, half of 1e-4 apart.
    let of = |n: usize| bar([n as f64 * CELL, 20.0 * CELL, 20.0 * CELL - 1e-4], CELL);
    let one = of(1);
    // The upper quarter from both sides, meeting at 0.8; from the back one row
    // further down in the first than in the second.
    let cut = |down: f64| [dug(&one, 90.0, [-5.0, down], 0.8), dug(&one, 270.0, [2.0, 5.0], -0.8)];
    let columns = [cut(-2.0), cut(-2.5)];
    let alone = columns.each_ref().map(|views| walked(&one, views, 0.0).1.map.z);
    assert_eq!([alone[0][11], alone[1][11]], [-2.5, -2.0]);
    for order in [[0, 1], [1, 0]] {
        let two = of(2);
        let views = [0, 1].map(|k| {
            let mut view = two.fresh(columns[0][k].angle);
            for (at, z) in view.map.z.iter_mut().enumerate() {
                *z = columns[order[at % 2]][k].map.z[at / 2];
            }
            view
        });
        let (_, said) = walked(&two, &views, 0.0);
        for (at, &z) in said.map.z.iter().enumerate() {
            assert_eq!(z, alone[order[at % 2]][at / 2], "columns {order:?}, row {}, the one at {}", at / 2, at % 2);
        }
    }
}

/// A shape with as many corners as there is room for is left as it was by a
/// line that would give it one more, and still cut by one that does not.
#[test]
fn a_shape_with_no_room_for_a_corner_is_left_as_it_was() {
    // Lines about a circle 0.3 round, each cutting one corner into two.
    let line = |k: usize| {
        let (s, c) = (k as f64 * 137.508).to_radians().sin_cos();
        [s, c]
    };
    let mut shape = Shape::square([0.0, 0.0], 1.0);
    let mut left = 0;
    for k in 0..200 {
        let next = shape.within(line(k), 0.3).unwrap();
        assert!(next.corners().len() <= ROOM);
        let past = |s: &Shape| s.corners().iter().any(|[u, v]| u * line(k)[0] + v * line(k)[1] > 0.3 + 1e-6);
        if past(&next) {
            assert_eq!(shape.corners().len(), ROOM, "line {k}");
            assert_eq!(next.corners(), shape.corners(), "line {k}");
            left += 1;
        }
        shape = next;
    }
    assert!(left > 0, "every line had room");
    let half = shape.within([1.0, 0.0], 0.0).unwrap();
    assert!(half.corners().len() < ROOM && half.corners().iter().all(|[u, _]| *u <= 1e-9));
    assert!(shape.within([1.0, 0.0], -0.5).is_none());
}

/// What forty cuts at forty slants leave within one box is a shape of forty
/// corners, more than there is room for: it stands.
#[test]
fn a_box_with_more_corners_than_there_is_room_for_stands() {
    // An odd number of rows, so that one row of every view, and one box, lie
    // about the axis with the whole shape in them.
    let bar = Bar { len: CELL, cell: CELL, section: Round(10.5 * CELL) };
    // About a point none of the points asked first is near.
    let [y, z] = [0.2 * CELL, 0.2 * CELL];
    let views: Vec<View> = (0..40)
        .map(|k| {
            let angle = f64::from(k) * 9.0;
            dug(&bar, angle, [-6.0, 6.0], seen(angle, [y, z])[1] + 0.15 * CELL)
        })
        .collect();
    let (_, said) = walked(&bar, &views, 0.0);
    for (j, &top) in said.map.z.iter().enumerate() {
        // The view's own height over the shape, and nothing beside it.
        close(f64::from(top), if j == 10 { (0.35 - 10.5) * CELL } else { -21.0 * CELL }, &format!("column {j}"));
    }
    for up in round() {
        covers(&bar, &views, up, &[([y, z], 0)]);
    }
}

/// A round section, as a later slice brings one: the walk asks no more of a
/// bar's shape than its trait gives.
#[derive(Clone, Copy)]
struct Round(f64);

impl Section for Round {
    fn half(&self, _: f64) -> [f64; 2] {
        [self.0; 2]
    }

    fn roof(&self, _: f64, u0: f64, u1: f64) -> f64 {
        let u = 0f64.clamp(u0.min(self.0), u1.max(-self.0)).clamp(-self.0, self.0);
        (self.0 * self.0 - u * u).sqrt()
    }
}

#[test]
fn a_round_bar_is_read_by_the_same_walk() {
    let bar = Bar { len: 4.0 * 0.37, cell: 0.37, section: Round(7.7) };
    let mut dice = Dice(4711);
    let views = pocketed(&bar, &[0.0, 140.0, 251.0], &mut dice);
    let material = Material::of(&bar, &views);
    let mut points = Vec::new();
    for _ in 0..20_000 {
        let (at, x) = ([dice.throw(-7.7, 7.7), dice.throw(-7.7, 7.7)], dice.throw(0.0, 4.0) as usize);
        if material.stands(at, x) {
            points.push((at, x));
        }
    }
    assert!(points.len() > 5000, "{}", points.len());
    for up in round() {
        covers(&bar, &views, up, &points);
    }
    // Uncut, its boxes at the rim keep the height of the rim.
    let (before, said) = walked(&bar, &[bar.fresh(0.0)], 31.0);
    assert_eq!(before.map, said.map);
}
