//! The material stood on an edge and laid down again, the stock cut with
//! moves of our own through the simulation: the plan's test of slice 5. Each
//! stock after a turn is held against the material worked out point by point
//! from the same cuts, each face's cut on a fresh block of its own: never
//! less material than stands, and after a turn no more than a cell more.

use std::collections::HashMap;

use super::*;
use crate::gcode::Segment;
use crate::sheet::Block;
use crate::sim::{simulate_segments, simulate_segments_held, Holder};
use crate::turn::{Axis, Turn};

/// The cubes of these tests, mm: coarse, so that the debug build is quick.
const CELL: f64 = 0.5;

/// A plate of whole cells, and one off them along every axis.
const SIZES: [[f64; 3]; 2] = [[60.0, 40.0, 12.0], [60.02, 40.03, 12.01]];

const EDGES: [Face; 4] = [Face::Front, Face::Back, Face::Left, Face::Right];

/// The end mill's radius.
const R: f64 = 3.175 / 2.0;

/// Where across a column the material is sampled, of a cell.
const SAMPLES: [f64; 3] = [1e-4, 0.5, 1.0 - 1e-4];

/// How deep the holes go into an edge.
const DEEP: f64 = 10.0;

fn tools() -> HashMap<u32, crate::tools::Tool> {
    HashMap::from([(1, crate::tools::fixtures::end_mill())])
}

fn feed(from: [f64; 3], to: [f64; 3]) -> Segment {
    Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None }
}

/// A hole plunged at `at` of the face up, `deep` into it.
fn plunge(at: [f64; 2], deep: f64) -> Vec<Segment> {
    vec![feed([at[0], at[1], 2.0], [at[0], at[1], -deep])]
}

/// A slot `deep` into the face up, from `a` to `b`.
fn slot(a: [f64; 2], b: [f64; 2], deep: f64) -> Vec<Segment> {
    vec![feed([a[0], a[1], 2.0], [a[0], a[1], -deep]), feed([a[0], a[1], -deep], [b[0], b[1], -deep]), feed([b[0], b[1], -deep], [b[0], b[1], 2.0])]
}

/// A place of the material as it first lay, in the frame of `lie`, as
/// [`Lie::point`] has it.
fn place(lie: Lie, size: [f64; 3], p: [f64; 3]) -> [f64; 3] {
    let (m, [w, h, t], s) = (lie.rotation(), size, lie.size(size));
    let c = [p[0] - w / 2.0, p[1] - h / 2.0, p[2] + t / 2.0];
    let r = |k: usize| (0..3).map(|j| f64::from(m[k][j]) * c[j]).sum::<f64>();
    [r(0) + s[0] / 2.0, r(1) + s[1] / 2.0, r(2) - s[2] / 2.0]
}

/// A place on an edge of the material as it first lay: `along` of the way
/// along it, `down` below the face first up.
fn on(face: Face, size: [f64; 3], along: f64, down: f64) -> [f64; 3] {
    let [w, h, _] = size;
    match face {
        Face::Front => [along * w, 0.0, -down],
        Face::Back => [along * w, h, -down],
        Face::Left => [0.0, along * h, -down],
        Face::Right => [w, along * h, -down],
        _ => unreachable!("an edge"),
    }
}

/// A place on an edge, in the frame of `lie`, seen from above.
fn up_there(lie: Lie, size: [f64; 3], face: Face, along: f64, down: f64) -> [f64; 2] {
    let q = place(lie, size, on(face, size, along, down));
    assert!(q[2].abs() < 1e-9, "{face:?} is up as {lie:?}");
    [q[0], q[1]]
}

/// Of a cell's middle on the face first up: how far along the edge from
/// the place `along` of the way, and how far in from the edge.
fn from_edge(face: Face, size: [f64; 3], along: f64, [x, y]: [f64; 2]) -> (f64, f64) {
    let [w, h, _] = size;
    match face {
        Face::Front => ((x - along * w).abs(), y),
        Face::Back => ((x - along * w).abs(), h - y),
        Face::Left => ((y - along * h).abs(), x),
        _ => ((y - along * h).abs(), w - x),
    }
}

/// One face's cuts on a fresh block of its own, in the lie they were made in.
struct Shadow {
    face: Face,
    lie: Lie,
    map: HeightMap,
}

/// The stock taken through turns and cuts, beside the material the cuts
/// leave worked out point by point.
struct Case {
    size: [f64; 3],
    stock: Workpiece,
    shadows: Vec<Shadow>,
    why: String,
}

impl Case {
    fn new(size: [f64; 3], why: String) -> Case {
        let block = Block::of(size, CELL);
        let map = HeightMap::on(CELL, block.n[0], block.n[1]);
        let stock = Workpiece { owner: vec![0; map.z.len()], map: map.clone(), cut_by: Vec::new(), bodies: Vec::new(), aside: None };
        Case { size, stock, shadows: vec![Shadow { face: Face::Top, lie: Lie::FIRST, map }], why }
    }

    fn block(&self) -> Block {
        Block::of(self.size, CELL)
    }

    fn turn(&mut self, lie: Lie) -> Vec<SimProblem> {
        self.stock.turn(lie, self.size, 1)
    }

    /// Cuts the face up with `segments`, and its shadow.
    fn cut(&mut self, segments: &[Segment]) {
        let lie = self.stock.lie();
        let t = lie.size(self.size)[2];
        simulate_segments(&mut self.stock.map, segments, &tools(), t);
        let whole = Window { x0: 0, y0: 0, w: self.stock.map.nx, h: self.stock.map.ny };
        self.stock.after_cut(Some(whole));
        let face = lie.up();
        if !self.shadows.iter().any(|s| s.face == face) {
            let lying = self.block().lying(lie);
            self.shadows.push(Shadow { face, lie, map: HeightMap { start: lying.start, ..HeightMap::on(CELL, lying.n[0], lying.n[1]) } });
        }
        let shadow = self.shadows.iter_mut().find(|s| s.face == face).unwrap();
        assert_eq!(shadow.lie, lie, "{}: each face is cut in one lie here", self.why);
        simulate_segments(&mut shadow.map, segments, &tools(), t);
    }

    /// Whether a place of the material as it first lay holds material by
    /// the cuts: it lies under every face's surface, each face's cells
    /// reaching to the material's end.
    fn material(&self, p: [f64; 3]) -> bool {
        self.shadows.iter().all(|s| {
            let (q, m) = (place(s.lie, self.size, p), &s.map);
            let i = (((q[0] - m.start[0]) / CELL).floor().max(0.0) as usize).min(m.nx - 1);
            let j = (((q[1] - m.start[1]) / CELL).floor().max(0.0) as usize).min(m.ny - 1);
            q[2] <= f64::from(m.z[j * m.nx + i]) + 1e-9
        })
    }

    /// Holds the heights `z` of the view of the face up as `lie`, on its
    /// grid, and `under`, against the material the cuts leave, sampled in
    /// each column at its middle and a hair in from its sides, where what a
    /// cut from a face at right angles leaves of a cube lies (at a size off
    /// whole cells, a sliver of a cube's width): never less material than
    /// that; `tight`, no more than a cell more.
    fn holds(&self, lie: Lie, z: &[f32], under: Option<&[f32]>, tight: bool) {
        let lying = self.block().lying(lie);
        let s = lie.size(self.size);
        let t = s[2];
        let back = lie.inverse();
        let step = CELL / 4.0;
        let layers = (t / step).ceil() as usize;
        let [nx, ny] = lying.n;
        assert_eq!(z.len(), nx * ny, "{}", self.why);
        for j in 0..ny {
            for i in 0..nx {
                let at = j * nx + i;
                let (mut top, mut bottom) = (f64::NEG_INFINITY, f64::INFINITY);
                for (fx, fy) in SAMPLES.iter().flat_map(|&fx| SAMPLES.map(|fy| (fx, fy))) {
                    let x = (lying.start[0] + (i as f64 + fx) * CELL).clamp(1e-6, s[0] - 1e-6);
                    let y = (lying.start[1] + (j as f64 + fy) * CELL).clamp(1e-6, s[1] - 1e-6);
                    for k in 0..layers {
                        let h = (-(k as f64 + 0.5) * step).max(-t + 1e-6);
                        if self.material(place(back, s, [x, y, h])) {
                            (top, bottom) = (top.max(h), bottom.min(h));
                        }
                    }
                }
                let got = f64::from(z[at]);
                let open = got <= -t + THROUGH;
                let low = under.map_or(-t, |u| f64::from(u[at]));
                let why = format!("{}: {:?} up, cell {i} {j}: top {got}, underside {low}, material from {top} to {bottom}", self.why, lie.up());
                if top.is_finite() {
                    assert!(!open && got >= top - 1e-4, "{why}: less material than stands");
                    assert!(low <= bottom + 1e-4, "{why}: the underside above material");
                    if tight {
                        assert!(got <= top + CELL + step + 1e-4, "{why}: more than a cell more");
                        assert!(under.is_none() || low >= bottom - CELL - step - 1e-4, "{why}: the underside more than a cell low");
                    }
                } else if tight {
                    assert!(open || got - low <= CELL + step + 1e-4, "{why}: material where none stands");
                }
            }
        }
    }

    /// Holds the stock as it lies against the material.
    fn holds_stock(&self, tight: bool) {
        let under = self.stock.underside().map(|(u, _)| u);
        self.holds(self.stock.lie(), &self.stock.map.z, under, tight);
    }
}

/// A slot `DEEP` into the edge `face` across its thickness, wider than the
/// plate is thick, a third of the way along: laid down again, the cells over
/// it are open, those clear of it as they were; and every stock is the
/// material the cuts leave, to within a cell.
fn slot_case(size: [f64; 3], face: Face, lie: Lie) {
    let why = format!("{size:?} {face:?} {:?}", lie.rotation());
    let mut case = Case::new(size, why.clone());
    assert!(case.turn(lie).is_empty(), "{why}");
    case.holds_stock(true);
    let t = size[2];
    let (a, b) = (up_there(lie, size, face, 1.0 / 3.0, -2.5), up_there(lie, size, face, 1.0 / 3.0, t + 2.5));
    case.cut(&slot(a, b, DEEP));
    case.holds_stock(false);
    assert!(case.turn(Lie::FIRST).is_empty(), "{why}");
    case.holds_stock(true);
    let map = &case.stock.map;
    let (mut open, mut kept) = (0, 0);
    for j in 0..map.ny {
        for i in 0..map.nx {
            let (along, inward) = from_edge(face, size, 1.0 / 3.0, map.centre(i, j));
            let z = map.z[j * map.nx + i];
            if along < R - CELL && inward < DEEP - CELL {
                assert!(z <= -t as f32, "{why}: cell {i} {j} at {along} {inward} is {z}, not open");
                open += 1;
            } else if along > R + CELL || inward > DEEP + CELL {
                assert_eq!(z, 0.0, "{why}: cell {i} {j} at {along} {inward}");
                kept += 1;
            }
        }
    }
    assert!(open >= 70 && kept > 9000, "{why}: {open} open, {kept} kept");
}

#[test]
fn a_slot_into_an_edge_wider_than_the_plate_is_thick_opens_the_cells_above_it() {
    for size in SIZES {
        for face in EDGES {
            slot_case(size, face, super::super::cubes::page_lie(face));
        }
    }
}

/// Stood on an edge by way of a spin a quarter round: the same.
#[test]
fn an_edge_stood_on_by_way_of_a_spin_is_cut_as_any() {
    for size in SIZES {
        for (spin, about) in [(90, Axis::X), (270, Axis::Y)] {
            let lie = Lie::FIRST.turned(Turn::by(Axis::Z, spin)).turned(Turn::by(about, 90));
            let face = lie.up();
            assert!(EDGES.contains(&face) && lie != super::super::cubes::page_lie(face), "{lie:?}");
            slot_case(size, face, lie);
        }
    }
}

/// A hole into the edge 1 mm below the face first up breaks out of it:
/// laid down again, the cells over it are lowered, not open, those clear of
/// it as they were. One near the face underneath raises the underside, and
/// a hole from above down to it opens the cell, short of the bottom.
#[test]
fn a_hole_into_an_edge_near_a_face_shows_from_above() {
    for size in SIZES {
        let t = size[2];
        for face in EDGES {
            let lie = super::super::cubes::page_lie(face);
            let why = format!("{size:?} {face:?}");
            let mut case = Case::new(size, why.clone());
            case.turn(lie);
            case.cut(&plunge(up_there(lie, size, face, 0.25, 1.0), DEEP));
            case.cut(&plunge(up_there(lie, size, face, 0.75, t - 1.0), DEEP));
            case.turn(Lie::FIRST);
            case.holds_stock(true);
            let (under, _) = case.stock.underside().unwrap();
            let map = case.stock.map.clone();
            let (mut lowered, mut raised) = (0, 0);
            for j in 0..map.ny {
                for i in 0..map.nx {
                    let at = j * map.nx + i;
                    let centre = map.centre(i, j);
                    let (near, inward) = from_edge(face, size, 0.25, centre);
                    let (far, _) = from_edge(face, size, 0.75, centre);
                    let z = map.z[at];
                    if near < 0.5 && inward < DEEP - CELL {
                        assert!(z <= -1.5 && z > -t as f32 + 1.0, "{why}: cell {i} {j} is {z}");
                        lowered += 1;
                    } else if near > R + CELL && far > R + CELL || inward > DEEP + CELL {
                        assert_eq!((z, under[at]), (0.0, -t as f32), "{why}: cell {i} {j}");
                    }
                    if far < 0.5 && inward < DEEP - CELL {
                        assert!(under[at] >= -t as f32 + 1.5 && z == 0.0, "{why}: cell {i} {j} underside {}", under[at]);
                        raised += 1;
                    }
                }
            }
            assert!(lowered >= 30 && raised >= 30, "{why}: {lowered} lowered, {raised} raised");
            // From above, 3 mm in from the edge over the hole near the face
            // underneath, down to the underside found there: open.
            let at = place(Lie::FIRST, size, on(face, size, 0.75, 0.0));
            let inward = match face {
                Face::Front => [0.0, 3.0],
                Face::Back => [0.0, -3.0],
                Face::Left => [3.0, 0.0],
                _ => [-3.0, 0.0],
            };
            let here = [at[0] + inward[0], at[1] + inward[1]];
            let (i, j) = (map.column_of(here[0]).floor() as usize, map.row_of(here[1]).floor() as usize);
            let reach = -f64::from(under[j * map.nx + i]);
            assert!(reach < t - 1.0, "{why}: {reach}");
            case.cut(&plunge(here, reach + 0.01));
            case.holds_stock(false);
            assert_eq!(case.stock.map.z[j * map.nx + i], -t as f32, "{why}: the cell over the opened underside");
            case.turn(lie);
            case.holds_stock(true);
        }
    }
}

/// A hole into an edge that stays inside the thickness is not seen from
/// above: laid down again the view from above is as it was, to the bit; the
/// edge's view keeps it, and brought up once more, in its lie or spun, it
/// is there cell for cell. A hole from above down into it is cut as if
/// through material, more than there is; laid on the edge again, the stock
/// holds both to within a cell.
#[test]
fn a_hole_inside_the_thickness_is_kept_by_the_edge() {
    for size in SIZES {
        let t = size[2];
        for face in EDGES {
            let lie = super::super::cubes::page_lie(face);
            let why = format!("{size:?} {face:?}");
            let mut case = Case::new(size, why.clone());
            case.cut(&plunge([size[0] - 8.0, size[1] - 8.0], 2.0));
            let before = case.stock.map.clone();
            case.turn(lie);
            case.cut(&plunge(up_there(lie, size, face, 0.5, t / 2.0), DEEP));
            let edge = case.stock.map.clone();
            assert!(edge.z.iter().filter(|&&z| z < -1.0).count() > 20, "{why}");
            case.turn(Lie::FIRST);
            assert_eq!(case.stock.map, before, "{why}: the view from above");
            assert!(case.stock.underside().unwrap().0.iter().all(|&u| u == -t as f32), "{why}");
            case.holds_stock(true);
            // Seen from the edge, as it was cut.
            let (seen_lie, seen, _) = case.stock.seen_from(face).unwrap();
            assert_eq!((seen_lie, &seen), (lie, &edge), "{why}");
            // Brought up once more, and spun a quarter round on the bed.
            let mut again = Case { size, stock: case.stock.clone(), shadows: Vec::new(), why: why.clone() };
            again.turn(lie);
            assert_eq!(again.stock.map, edge, "{why}: the edge again");
            let spun = lie.turned(Turn::by(Axis::Z, 90));
            again.turn(spun);
            let flip = Flip::on(lie, spun, edge.nx, edge.ny);
            assert_eq!(again.stock.map.z, flip.cells(&edge.z), "{why}: the edge again, spun");
            // From above down into the hole, as if through material.
            let middle = place(Lie::FIRST, size, on(face, size, 0.5, 0.0));
            let inward = match face {
                Face::Front => [0.0, 4.0],
                Face::Back => [0.0, -4.0],
                Face::Left => [4.0, 0.0],
                _ => [-4.0, 0.0],
            };
            let here = [middle[0] + inward[0], middle[1] + inward[1]];
            case.cut(&plunge(here, t / 2.0));
            let map = &case.stock.map;
            let (i, j) = (map.column_of(here[0]).floor() as usize, map.row_of(here[1]).floor() as usize);
            assert_eq!(map.z[j * map.nx + i], -(t / 2.0) as f32, "{why}: cut as if through material");
            case.holds_stock(false);
            case.turn(lie);
            case.holds_stock(true);
        }
    }
}

/// Every face seen from: the face up its own map; each face cut before its
/// map lowered by the others, in the lie it was cut in; each never cut, the
/// top of the material from there, in its page's lie: each the material to
/// within a cell. The edge's view, thinned for drawing, is the edge seen as
/// it stood at the turn.
#[test]
fn the_stock_is_seen_from_every_face() {
    for size in SIZES {
        let face = Face::Front;
        let lie = super::super::cubes::page_lie(face);
        let mut case = Case::new(size, format!("{size:?}"));
        case.cut(&slot([10.0, size[1] - 1.0], [50.0, size[1] - 1.0], 3.0));
        case.turn(lie);
        let t = size[2];
        let (a, b) = (up_there(lie, size, face, 1.0 / 3.0, -2.5), up_there(lie, size, face, 1.0 / 3.0, t + 2.5));
        case.cut(&slot(a, b, DEEP));
        case.cut(&plunge(up_there(lie, size, face, 0.75, 1.0), DEEP));
        case.turn(Lie::FIRST);
        for seen in [Face::Top, Face::Bottom, Face::Front, Face::Back, Face::Left, Face::Right] {
            let (got, map, cut_by) = case.stock.seen_from(seen).unwrap();
            assert_eq!(got.up(), seen, "{size:?} {seen:?}");
            let want = match seen {
                Face::Top => Lie::FIRST,
                Face::Front => lie,
                _ => super::super::cubes::page_lie(seen),
            };
            assert_eq!(got, want, "{size:?} {seen:?}");
            let lying = case.block().lying(got);
            assert_eq!(([map.nx, map.ny], map.start), (lying.n, lying.start), "{size:?} {seen:?}");
            assert!(cut_by.is_empty(), "{size:?} {seen:?}");
            case.holds(got, &map.z, None, true);
        }
        // The back edge, never cut, seen through the slot from above: open there.
        let (_, back, _) = case.stock.seen_from(Face::Back).unwrap();
        assert!(back.z.iter().any(|&z| z < -1.0), "{size:?}");
        // The edge's view thinned for drawing, kept on the stock.
        let sides = case.stock.aside.as_ref().unwrap().sides().unwrap();
        assert_eq!(sides.len(), 1, "{size:?}");
        let (_, front, _) = case.stock.seen_from(Face::Front).unwrap();
        let side = &sides[0];
        assert_eq!((side.face, side.lie, side.nx, side.ny, side.start), (Face::Front, lie, front.nx, front.ny, front.start), "{size:?}");
        assert_eq!((&side.heights, side.thickness), (&front.z, lie.size(size)[2]), "{size:?}");
    }
}

/// Where no view at right angles to the face coming up has cut, no cell
/// changes: stood on each edge uncut and laid down again, turned over, the
/// stock is what it was to the bit, underside and all.
#[test]
fn an_edge_that_cut_nothing_changes_no_cell() {
    for size in SIZES {
        for face in EDGES {
            let lie = super::super::cubes::page_lie(face);
            let over = Lie::FIRST.turned(Turn::over(Axis::Y));
            let run = |stand: bool| {
                let mut case = Case::new(size, format!("{size:?} {face:?}"));
                case.cut(&plunge([20.0, 20.0], 4.0));
                case.turn(over);
                let under = place(over, size, [20.0, 20.0, 0.0]);
                case.cut(&plunge([under[0], under[1]], 9.0));
                if stand {
                    case.turn(lie);
                }
                case.turn(Lie::FIRST);
                case.stock
            };
            let (stood, not) = (run(true), run(false));
            assert_eq!(stood.map, not.map, "{size:?} {face:?}");
            assert_eq!(stood.underside().unwrap().0, not.underside().unwrap().0, "{size:?} {face:?}");
            assert!(stood.map.z.iter().any(|&z| z <= -(size[2] as f32)), "{size:?} {face:?}: open where the two meet");
        }
    }
}

/// The last cube along an axis reaches to the material's end: a pocket from
/// above right down to the face underneath, short of `-t` by less than a
/// cell, opens the column seen from an edge; one that stops a cell short of
/// it does not. At a size off whole cells either way.
#[test]
fn the_last_cube_reaches_to_the_material_end() {
    for size in [[60.0, 40.0, 12.2], [60.0, 40.0, 11.8], [60.0, 40.0, 12.0]] {
        let t = size[2];
        let lie = super::super::cubes::page_lie(Face::Front);
        let mut case = Case::new(size, format!("{size:?}"));
        case.cut(&slot([10.0, 1.0], [20.0, 1.0], t));
        case.cut(&slot([40.0, 1.0], [50.0, 1.0], t - CELL - 0.05));
        case.turn(lie);
        case.holds_stock(true);
        let map = &case.stock.map;
        let column = |x: f64| (0..map.ny).map(|j| map.z[j * map.nx + map.column_of(x).floor() as usize]).collect::<Vec<f32>>();
        // Right through: nothing left in the column from the face first up to the one underneath, 2 mm in.
        assert!(column(15.0).iter().all(|&z| z < -2.0), "{size:?}: {:?}", column(15.0));
        // A cell short: the last row of cubes, at the face underneath, stands;
        // those at the face first up are gone.
        let short = column(45.0);
        assert!(short[0] == 0.0 && short[short.len() - 1] < -2.0, "{size:?}: {short:?}");
    }
}

/// A turn onto an edge with a piece glued in before says so: from the edge
/// the piece is the stock's own material.
#[test]
fn a_turn_onto_an_edge_with_a_piece_glued_in_says_so() {
    let mut case = Case::new(SIZES[1], "glued".into());
    case.stock.bodies.push(crate::timeline::Body { x0: 2, y0: 2, w: 1, h: 1, under: vec![-1.0], floor: vec![0.0], face: Face::Top });
    let said = case.turn(super::super::cubes::page_lie(Face::Left));
    assert_eq!(said.len(), 1);
    assert_eq!((said[0].kind, said[0].message.as_str()), (ProblemKind::GluedIn, GLUED_ON_EDGE));
    // Turned over, as before: nothing said of it.
    let mut case = Case::new(SIZES[1], "glued".into());
    case.stock.bodies.push(crate::timeline::Body { x0: 2, y0: 2, w: 1, h: 1, under: vec![-1.0], floor: vec![0.0], face: Face::Top });
    assert!(case.turn(Lie::FIRST.turned(Turn::over(Axis::X))).is_empty());
}

/// With an edge up, a cut right through reads a cell open where the view up
/// comes down to what is found underneath: here the face underneath, the
/// back edge, never cut, but the material behind the hole taken from above.
/// So the pieces cut free and a cut through read what stands.
#[test]
fn a_cut_through_with_an_edge_up_reads_the_underside_found() {
    for size in [[60.0, 20.0, 12.0], [60.02, 20.03, 12.01]] {
        let mut case = Case::new(size, format!("{size:?}"));
        // From above, right through, along the back edge: 4 mm of it gone.
        for y in [size[1] - 4.0 + R, size[1] + 0.5] {
            case.cut(&slot([-3.0, y], [63.0, y], size[2] + 0.5));
        }
        let lie = super::super::cubes::page_lie(Face::Front);
        case.turn(lie);
        case.holds_stock(true);
        let (under, t) = case.stock.underside().unwrap();
        let t = f64::from(t);
        let here = up_there(lie, size, Face::Front, 0.5, size[2] / 2.0);
        let map = &case.stock.map;
        let at = (map.row_of(here[1]).floor() as usize) * map.nx + map.column_of(here[0]).floor() as usize;
        let reach = -f64::from(under[at]);
        assert!(reach < t - 3.0 && reach > t - 4.0 - CELL, "{size:?}: {reach} of {t}");
        let window = Window { x0: 0, y0: 0, w: map.nx, h: map.ny };
        assert!(case.stock.opens_below(t, Some(window)) <= reach + 1e-6, "{size:?}");
        case.cut(&plunge(here, reach + 0.01));
        assert!(!case.stock.map.material(t)[at], "{size:?}: open through to the underside found");
        case.holds_stock(false);
    }
}

/// From the front edge 25 in and from the back edge far enough to meet it,
/// a slot across the whole thickness a third of the way along, and a hole in
/// the middle of the thickness two thirds along: the two views of opposite
/// edges meet through the plate. Every stock is the material the cuts leave,
/// to within a cell; laid down, every cell over the slot is open from the
/// front edge to the back, and over the holes, inside the thickness, none
/// changes; stood on the front edge again, the column through the holes is
/// open right through, as the two views together have it.
#[test]
fn the_front_and_back_views_meeting_through_the_plate_open_the_cubes_between() {
    for size in SIZES {
        let [w, h, t] = size;
        let why = format!("{size:?}");
        let (front, back) = (super::super::cubes::page_lie(Face::Front), super::super::cubes::page_lie(Face::Back));
        let (into_front, into_back) = (25.0, h - 25.0 + 2.0);
        let mut case = Case::new(size, why.clone());
        case.turn(front);
        case.cut(&slot(up_there(front, size, Face::Front, 1.0 / 3.0, -2.5), up_there(front, size, Face::Front, 1.0 / 3.0, t + 2.5), into_front));
        case.cut(&plunge(up_there(front, size, Face::Front, 2.0 / 3.0, t / 2.0), into_front));
        case.turn(Lie::FIRST);
        case.holds_stock(true);
        case.turn(back);
        case.holds_stock(true);
        case.cut(&slot(up_there(back, size, Face::Back, 1.0 / 3.0, -2.5), up_there(back, size, Face::Back, 1.0 / 3.0, t + 2.5), into_back));
        case.cut(&plunge(up_there(back, size, Face::Back, 2.0 / 3.0, t / 2.0), into_back));
        case.holds_stock(false);
        case.turn(Lie::FIRST);
        case.holds_stock(true);
        let map = &case.stock.map;
        let (mut open, mut kept) = (0, 0);
        for j in 0..map.ny {
            for i in 0..map.nx {
                let [x, _] = map.centre(i, j);
                let z = map.z[j * map.nx + i];
                if (x - w / 3.0).abs() < R - CELL {
                    assert!(z <= -t as f32, "{why}: cell {i} {j} over the slot is {z}, not open");
                    open += 1;
                } else if (x - w / 3.0).abs() > R + CELL {
                    assert_eq!(z, 0.0, "{why}: cell {i} {j}");
                    kept += 1;
                }
            }
        }
        assert!(open >= 2 * map.ny && kept > 8500, "{why}: {open} open, {kept} kept");
        case.turn(front);
        case.holds_stock(true);
        let map = &case.stock.map;
        let here = up_there(front, size, Face::Front, 2.0 / 3.0, t / 2.0);
        let at = (map.row_of(here[1]).floor() as usize) * map.nx + map.column_of(here[0]).floor() as usize;
        assert!(f64::from(map.z[at]) <= -h + THROUGH, "{why}: the column through the holes is {}", map.z[at]);
    }
}

/// A cut that ends exactly on a face of the cubes, a whole number of cells
/// deep: from above 3 deep along the front edge, then stood on it; from the
/// front edge 10 deep, 1 below the face first up so that it breaks out of
/// it, then laid down. Never less material than stands, nor more than a
/// cell more, at a size of whole cells and at one off them.
#[test]
fn a_cut_ending_on_a_face_of_the_cubes_leaves_no_less_than_stands() {
    assert!((3.0 / CELL).fract() == 0.0 && (DEEP / CELL).fract() == 0.0);
    for size in SIZES {
        let front = super::super::cubes::page_lie(Face::Front);
        let mut case = Case::new(size, format!("{size:?}"));
        case.cut(&slot([10.0, 1.0], [20.0, 1.0], 3.0));
        case.turn(front);
        case.holds_stock(true);
        case.cut(&plunge(up_there(front, size, Face::Front, 0.6, 1.0), DEEP));
        case.holds_stock(false);
        case.turn(Lie::FIRST);
        case.holds_stock(true);
        case.turn(front);
        case.holds_stock(true);
    }
}

/// Stood on the front edge, a channel 10 wide cut right across the
/// thickness, 10 into the edge, from x 20 to 30; laid down again. A rapid
/// move down into the channel, or along it, is not said; one from the
/// channel across into what stands past its end or beside it is, as the
/// views hold material there. The holder over the middle of the channel
/// comes over nothing; beside its side, over what stands, it needs as much
/// stick-out as stands above the tip.
#[test]
fn rapids_and_the_holder_after_an_edge_read_the_material_the_views_hold() {
    let holder = Holder { radius: 2.0, spindle: None };
    for size in SIZES {
        let t = size[2];
        let why = format!("{size:?}");
        let front = super::super::cubes::page_lie(Face::Front);
        let mut case = Case::new(size, why.clone());
        case.turn(front);
        for k in 0..5 {
            let along = (20.0 + R + k as f64 * (10.0 - 2.0 * R) / 4.0) / size[0];
            case.cut(&slot(up_there(front, size, Face::Front, along, -2.5), up_there(front, size, Face::Front, along, t + 2.5), DEEP));
        }
        case.turn(Lie::FIRST);
        case.holds_stock(true);
        let map = &case.stock.map;
        let rapid = |from: [f64; 3], to: [f64; 3]| {
            crate::sim::with_no_rapid_slack(|| {
                let mut copy = map.clone();
                let moved = Segment { rapid: true, feed: 0.0, ..feed(from, to) };
                let (problems, _, _) = simulate_segments_held(&mut copy, &[moved], &tools(), t, None);
                problems.iter().any(|p| p.kind == ProblemKind::Rapid)
            })
        };
        assert!(!rapid([25.0, 4.0, 2.0], [25.0, 4.0, -1.0]), "{why}: down into the channel");
        assert!(!rapid([25.0, 3.0, -1.0], [25.0, 7.0, -1.0]), "{why}: along the channel");
        assert!(rapid([25.0, 5.0, -1.0], [25.0, 15.0, -1.0]), "{why}: past the channel's end");
        assert!(rapid([25.0, 5.0, -1.0], [35.0, 5.0, -1.0]), "{why}: beside the channel");
        let least = |at: [f64; 2], to: f64| {
            let mut copy = map.clone();
            let (_, _, leasts) = simulate_segments_held(&mut copy, &[feed([at[0], at[1], 2.0], [at[0], at[1], to])], &tools(), t, Some(holder));
            leasts.first().map_or(0.0, |l| l.least)
        };
        let (middle, side) = (least([25.0, 5.0], -8.0), least([20.0 + R, 5.0], -8.0));
        assert!(middle < 1e-9 && side > 7.9, "{why}: {middle} in the middle, {side} beside its side");
    }
}
