//! The stock spun a quarter round on the bed: the stock before it with rows
//! and columns swapped, cell for cell, at sizes off whole cells as well as
//! whole ones; the views brought across by the same rule; and a list that
//! spins twice, then turns over, as the list that turns over once.

use super::*;
use crate::against::Grid;
use crate::project::Task;
use crate::sheet::Block;
use crate::turn::tests::step;
use crate::turn::Turn;

/// A spin on the bed by `angle` degrees.
fn spin(id: &str, angle: u16) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::by(Axis::Z, angle)))
}

/// The plate at `w` by `h`.
fn sized(w: f64, h: f64, steps: Vec<Step>) -> Project {
    let mut p = plate(steps);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (w, h);
    p
}

/// Off whole cells either way along each axis, and whole.
const SIZES: [(f64, f64); 3] = [(60.03, 40.02), (59.98, 39.97), (60.0, 40.0)];

/// A grid `nx` by `ny` spun by `angle` on the bed, as the material lies
/// before: of each cell of the spun grid, row by row, the cell of the grid
/// before it holds. Worked out from the turn's own words: by 90 the edge on
/// the right goes to the back, so a column of the spun grid is a row before,
/// counted from the back; by 270 to the front.
fn spun_cells(nx: usize, ny: usize, angle: u16) -> Vec<usize> {
    let mut out = Vec::with_capacity(nx * ny);
    // The spun grid is `ny` by `nx`.
    for j in 0..nx {
        for i in 0..ny {
            let (x, y) = if angle == 90 { (j, ny - 1 - i) } else { (nx - 1 - j, i) };
            out.push(y * nx + x);
        }
    }
    out
}

fn bits(z: &[f32]) -> Vec<u32> {
    z.iter().map(|v| v.to_bits()).collect()
}

/// Each lie with the face first up or underneath up, spun or not.
fn level_lies() -> Vec<Lie> {
    let mut out = Vec::new();
    for first in [Lie::FIRST, Lie::FIRST.turned(Turn::over(Axis::Y))] {
        for angle in [0, 90, 180, 270] {
            out.push(if angle == 0 { first } else { first.turned(Turn::by(Axis::Z, angle)) });
        }
    }
    out
}

/// Between any two lies with the face first up or underneath up: each cell
/// brought across is the cell holding the very cubes of the material, the
/// grid brought to is that lie's, its heights upside down where the faces
/// differ; the window of the cells read and the cells brought across agree.
#[test]
fn a_flip_between_level_lies_reads_the_very_cubes() {
    for (size, cell) in [([60.02, 40.03, 6.01], 0.05), ([10.09, 7.31, 3.33], 0.2), ([0.33, 0.47, 0.29], 0.1)] {
        let block = Block::of(size, cell);
        for from in level_lies() {
            for to in level_lies() {
                let why = format!("{size:?} {:?} to {:?}", from.rotation(), to.rotation());
                let [fx, fy] = block.lying(from).n;
                let flip = Flip::on(from, to, fx, fy);
                let (tx, ty) = flip.size();
                assert_eq!([tx, ty], block.lying(to).n, "{why}");
                assert_eq!(flip.over, from.up() != to.up(), "{why}");
                let ids: Vec<usize> = (0..fx * fy).collect();
                let brought = flip.cells(&ids);
                let window = Window { x0: fx / 4, y0: fy / 3, w: fx / 3 + 1, h: fy / 4 + 1 };
                let seen = flip.window(window);
                for j in 0..ty {
                    for i in 0..tx {
                        let (x, y) = flip.read(i, j);
                        assert_eq!(&block.cube(from, [x, y, 0])[..2], &block.cube(to, [i, j, 0])[..2], "{why}: {i} {j}");
                        assert_eq!((flip.of(i, j), brought[j * tx + i]), (y * fx + x, y * fx + x), "{why}");
                        let read_in = x >= window.x0 && x < window.x0 + window.w && y >= window.y0 && y < window.y0 + window.h;
                        let in_seen = i >= seen.x0 && i < seen.x0 + seen.w && j >= seen.y0 && j < seen.y0 + seen.h;
                        assert_eq!(read_in, in_seen, "{why}: {i} {j}");
                    }
                }
            }
        }
    }
}

/// A piece glued in, brought across a spin: its window holds the very cells
/// it held, each with its own underside and floor.
#[test]
fn a_piece_glued_in_is_brought_across_a_spin_cell_for_cell() {
    let (nx, ny) = (7, 5);
    let body = Body { x0: 1, y0: 2, w: 4, h: 2, under: (0..8).map(|k| k as f32).collect(), floor: (0..8).map(|k| -(k as f32)).collect(), face: crate::turn::Face::Top };
    for angle in [90, 270] {
        let to = Lie::FIRST.turned(Turn::by(Axis::Z, angle));
        let flip = Flip::on(Lie::FIRST, to, nx, ny);
        let mut moved = body.clone();
        flip.body(&mut moved);
        assert_eq!((moved.w, moved.h), (2, 4), "{angle}");
        for j in 0..moved.h {
            for i in 0..moved.w {
                let (x, y) = flip.read(moved.x0 + i, moved.y0 + j);
                let k = (y - body.y0) * body.w + x - body.x0;
                assert_eq!((moved.under[j * moved.w + i], moved.floor[j * moved.w + i]), (body.under[k], body.floor[k]), "{angle}");
            }
        }
        // And back: the piece as it was.
        let mut back = moved.clone();
        Flip::on(to, Lie::FIRST, ny, nx).body(&mut back);
        assert_eq!(back, body, "{angle}");
    }
}

/// Pocketed on the face first up, then spun a quarter round either way: the
/// stock is the stock before with rows and columns swapped, cell for cell,
/// whose material each cell is in too; its grid `ny` by `nx`, starting where
/// the one sheet puts it, and the snapshot says so. Spun back, it is the
/// stock before to the bit. The timeline's own grid stays that of the first
/// lie, and the thickness as it lies is the project's.
#[test]
fn a_spun_stock_is_the_stock_before_with_rows_and_columns_swapped() {
    for (w, h) in SIZES {
        for angle in [90, 270] {
            let why = format!("{w} by {h}, spun {angle}");
            let p = sized(w, h, vec![pocket("one", 0, 2.0), pocket("two", 1, 1.0), spin("s", angle), spin("back", 360 - angle)]);
            let (t, cache) = through(&p);
            clean(&t);
            let (before, spun, back) = (after(&cache, &p, 1), after(&cache, &p, 2), after(&cache, &p, 3));
            let (nx, ny) = (before.map.nx, before.map.ny);
            assert_eq!((spun.map.nx, spun.map.ny), (ny, nx), "{why}");
            let cells = spun_cells(nx, ny, angle);
            assert_eq!(bits(&spun.map.z), cells.iter().map(|&c| before.map.z[c].to_bits()).collect::<Vec<_>>(), "{why}");
            assert_eq!(spun.owner, cells.iter().map(|&c| before.owner[c]).collect::<Vec<_>>(), "{why}");
            let lie = lies(&p)[2];
            let block = Block::of(size_of(&p), before.map.cell);
            assert_eq!(spun.map.start, block.lying(lie).start, "{why}");
            assert!(w == 60.0 || spun.map.start != [0.0, 0.0], "{why}: {:?}", spun.map.start);
            // Nothing underneath: the face first underneath was never cut.
            let (under, thick) = spun.underside().unwrap();
            assert!(under.iter().all(|&u| u == -thick) && thick == 6.0, "{why}");
            // Spun back: the stock before, to the bit.
            assert_eq!((back.map.nx, back.map.start.map(f64::to_bits)), (nx, [0.0f64.to_bits(); 2]), "{why}");
            assert_eq!(bits(&back.map.z), bits(&before.map.z), "{why}");
            // The snapshots handed out.
            let shot = |at: usize| &t.snapshots[at + 1];
            assert_eq!((shot(1).nx, shot(1).ny), (t.nx, t.ny), "{why}");
            assert_eq!((shot(2).nx, shot(2).ny, shot(2).heights.len()), (t.ny, t.nx, t.nx * t.ny), "{why}");
            assert_eq!(shot(3).nx, t.nx, "{why}");
            assert!((0..4).all(|at| shot(at).thickness == 6.0), "{why}");
            assert_eq!((t.grid.nx, t.grid.ny, t.thickness), (nx, ny, 6.0), "{why}");
        }
    }
}

/// The plate pocketed through the corner rectangle from the face first up
/// and back up to meet it from underneath, so that it opens; the L pocketed
/// underneath too: then spun. The view up, its owners, the underside and
/// the cells open are those before with rows and columns swapped; the view
/// of the face first up, aside, is as it was; how thick the material is at
/// each place, and what is left over the whole stock, are as before at the
/// same place of the material.
#[test]
fn a_spin_after_a_turn_over_keeps_every_view() {
    for (w, h) in SIZES {
        for angle in [90, 270] {
            let why = format!("{w} by {h}, spun {angle}");
            let p = sized(w, h, vec![pocket("one", 0, 4.0), turn("t", Axis::Y), pocket("two", 0, 3.0), pocket("three", 1, 1.0), spin("s", angle)]);
            let (t, cache) = through(&p);
            clean(&t);
            let (before, spun) = (after(&cache, &p, 3), after(&cache, &p, 4));
            let (nx, ny) = (before.map.nx, before.map.ny);
            let cells = spun_cells(nx, ny, angle);
            let open = |s: &Workpiece| s.map.z.iter().filter(|&&z| z <= -6.0).count();
            assert!(open(&before) > 1000, "{why}: {}", open(&before));
            assert_eq!(bits(&spun.map.z), cells.iter().map(|&c| before.map.z[c].to_bits()).collect::<Vec<_>>(), "{why}");
            let ((under, thick), (was, was_thick)) = (spun.underside().unwrap(), before.underside().unwrap());
            assert_eq!((bits(under), thick), (cells.iter().map(|&c| was[c].to_bits()).collect::<Vec<_>>(), was_thick), "{why}");
            assert_eq!(spun.owner, cells.iter().map(|&c| before.owner[c]).collect::<Vec<_>>(), "{why}");
            // The face first up, aside: as it was, in the frame it was cut in.
            assert_eq!(spun.seen_from(crate::turn::Face::Top), before.seen_from(crate::turn::Face::Top), "{why}");
            let (lie, seen, _) = spun.seen_from(crate::turn::Face::Bottom).unwrap();
            assert_eq!((lie, bits(&seen.z)), (lies(&p)[4], bits(&spun.map.z)), "{why}");
            // How thick it is at each place of the material, and what is left.
            let mut thin = 0;
            for c in (0..cells.len()).step_by(97) {
                let [x, y] = spun.map.centre(c % ny, c / ny);
                let [u, v] = before.map.centre(cells[c] % nx, cells[c] / nx);
                let here = spun.thickness_at(6.0, x, y);
                assert_eq!(here, before.thickness_at(6.0, u, v), "{why}: {x} {y}");
                thin += usize::from(here.is_some_and(|d| d < 5.5));
            }
            assert!(thin > 10, "{why}: {thin}");
            let (all, was_all) = (spun.left(6.0, [-1.0, -1.0, 100.0, 100.0]), before.left(6.0, [-1.0, -1.0, 100.0, 100.0]));
            assert_eq!((all.thinnest, all.cells, all.open), (was_all.thinnest, was_all.cells, was_all.open), "{why}");
            assert!(all.open > 1000, "{why}");
        }
    }
}

/// The inlay on its backer, glued in and sawn off flush, then spun twice a
/// quarter round and turned over about X, and pocketed from underneath into
/// the piece: as the list that turns over about Y once, the same lie. The
/// stock after it is the same, cell for cell, whose material each cell is
/// in too, and the cut says it reaches the piece glued in in the same words.
#[test]
fn two_quarter_spins_and_a_turn_over_are_a_turn_over() {
    let glued_in = |more: Vec<Step>| {
        let mut p = crate::build::tests::backer_project();
        p.base.thickness = 6.0;
        p.steps.push(step("glue", Vec::new(), Task::Glue { inlay_id: "j".into() }));
        p.steps.push(step("saw", Vec::new(), Task::Saw { inlay_id: "j".into(), leave: 0.0 }));
        p.steps.extend(more);
        p
    };
    for angle in [90, 270] {
        let spun = glued_in(vec![spin("s1", angle), spin("s2", angle), turn("t", Axis::X), pocket("under", 0, 4.2)]);
        let over = glued_in(vec![turn("t", Axis::Y), pocket("under", 0, 4.2)]);
        let at = spun.steps.len() - 1;
        assert_eq!(lies(&spun)[at], lies(&over)[over.steps.len() - 1]);
        let ((s, s_cache), (o, o_cache)) = (through(&spun), through(&over));
        for t in [&s, &o] {
            assert!(t.steps.iter().all(|w| w.errors.is_empty()), "{:?}", t.steps.iter().map(|w| &w.errors).collect::<Vec<_>>());
        }
        let (a, b) = (after(&s_cache, &spun, at), after(&o_cache, &over, over.steps.len() - 1));
        assert_eq!((a.map.nx, a.map.ny, a.map.start), (b.map.nx, b.map.ny, b.map.start), "{angle}");
        assert_eq!(bits(&a.map.z), bits(&b.map.z), "{angle}");
        assert_eq!(a.owner, b.owner, "{angle}");
        assert_eq!(bits(a.underside().unwrap().0), bits(b.underside().unwrap().0), "{angle}");
        let said = |t: &crate::timeline::Timeline| t.steps.last().unwrap().problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>();
        assert_eq!(said(&s), said(&o), "{angle}");
        assert!(said(&s).iter().any(|m| m.starts_with("reaches a piece glued in from side 1, ")), "{:?}", said(&s));
        assert_eq!(s.snapshots.last().unwrap().heights, o.snapshots.last().unwrap().heights, "{angle}");
    }
}

/// The cell is that of the largest face a lie of the list brings up. Spun or
/// turned over, the face up is the face first up or underneath, and the cell
/// is the one of the stock's face to the bit. An edge of a thick block is a
/// larger face than its top only when the block is thicker than it is
/// deep: then the cell is that edge's, for a list that stands the material
/// on it.
#[test]
fn the_cell_is_that_of_the_largest_face_a_lie_brings_up() {
    let over = Lie::FIRST.turned(Turn::over(Axis::Y));
    let level: Vec<Lie> = [Lie::FIRST, over].into_iter().flat_map(|l| [0, 90, 180, 270].map(|a| if a == 0 { l } else { l.turned(Turn::by(Axis::Z, a)) })).collect();
    for size in [[60.02, 40.03, 6.01], [300.0, 200.0, 18.0], [0.5, 900.0, 3.0]] {
        let face = Grid::of_stock(size[0], size[1]);
        assert_eq!(Grid::of_lies(size, level.clone()), face, "{size:?}");
        assert_eq!(Grid::of_lies(size, []), face, "{size:?}");
    }
    // A block 600 by 400, 800 thick: its edge 600 by 800 is the largest face.
    let size = [600.0, 400.0, 800.0];
    let stood = Lie::FIRST.turned(Turn::by(Axis::X, 90));
    assert_eq!(stood.size(size), [600.0, 800.0, 400.0]);
    let grid = Grid::of_lies(size, [Lie::FIRST, stood]);
    assert_eq!(grid.cell, Grid::of_stock(600.0, 800.0).cell);
    assert!(grid.cell > Grid::of_stock(600.0, 400.0).cell, "{grid:?}");
    assert_eq!((grid.nx, grid.ny), (crate::sim::cells_along(600.0, grid.cell), crate::sim::cells_along(400.0, grid.cell)));
    // Of a project: a turn onto that edge gives the edge's cell, one that
    // counts not, nor a spin and a turn over, the face's.
    let mut p = sized(600.0, 400.0, vec![step("q", Vec::new(), Task::Turn(Turn::by(Axis::X, 90)))]);
    p.base.thickness = 800.0;
    assert_eq!(Grid::of(&p), Some(grid));
    p.steps[0].suppressed = true;
    assert_eq!(Grid::of(&p), Some(Grid::of_stock(600.0, 400.0)));
    p.steps = vec![spin("s", 90), turn("t", Axis::X)];
    assert_eq!(Grid::of(&p), Some(Grid::of_stock(600.0, 400.0)));
    // A plate thinner than it is wide and deep keeps its face's cell, stood on any edge.
    let mut p = sized(300.0, 200.0, NOT_BUILT.iter().map(|&(about, angle)| step("q", Vec::new(), Task::Turn(Turn::by(about, angle)))).collect());
    p.base.thickness = 20.0;
    assert_eq!(Grid::of(&p), Some(Grid::of_stock(300.0, 200.0)));
}

/// The quarter turns that stand the material on an edge.
const NOT_BUILT: [(Axis, u16); 4] = [(Axis::X, 90), (Axis::X, 270), (Axis::Y, 90), (Axis::Y, 270)];

/// Spun a quarter round, the turn is done and says nothing; a step on the
/// material as it lies then is refused in words and leaves the stock as the
/// spin left it.
#[test]
fn a_step_on_the_spun_material_is_refused_and_the_stock_stays() {
    let p = sized(60.03, 40.02, vec![pocket("one", 0, 2.0), spin("s", 90), pocket("two", 1, 1.0)]);
    let (t, _) = through(&p);
    assert!(t.steps[1].errors.is_empty() && t.steps[1].problems.is_empty(), "{:?}", t.steps[1]);
    assert_eq!(t.steps[2].errors, ["The material lies spun a quarter round here: a step on it is not built yet."]);
    assert_eq!(t.snapshots[3], t.snapshots[2]);
    assert_eq!((t.snapshots[2].nx, t.snapshots[2].ny), (t.ny, t.nx));
}
