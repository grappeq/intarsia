//! Whether the locator holes the files after a turn are measured from are
//! there to be found, read from the stock as the side the turn brings up
//! sees it, with what the other side has cut beneath.

use super::{located, said, Hole, Located};
use crate::geom::length;
use crate::project::Project;
use crate::sim::{ProblemKind, SimProblem};
use crate::timeline::Workpiece;
use crate::turn::{lies, side_name, stretches};

/// The least wall a locator hole needs all round, mm: this much material
/// out from its edge, standing this high above its floor (or as high as
/// the stock is thick, where it is thinner). Less and it is cut away, or
/// too shallow to find with the probe.
pub const WALL: f64 = 2.0;

/// Material thinner than this, mm, is not there: the inside of a hole is
/// no lower than the material round it.
const SLIVER: f32 = 0.01;

/// What stands round a hole.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Wall {
    /// No hole is open on the side up: the inside is no lower than the
    /// material just outside it, or either is off the stock.
    NotOpen,
    /// Its edge comes this near the edge of the stock as it lies, mm,
    /// nearer than [`WALL`]: past the edge no wall stands. Below 0 it runs
    /// off the stock.
    Edge(f64),
    /// The least material standing round it within [`WALL`] of its edge,
    /// mm: at each place the lesser of how high the top stands above the
    /// hole's floor and how thick the material is there, under every view.
    Stands(f64),
}

/// What stands round `hole` on `stock`, the material as the side up sees
/// it, `size` large as it lies (width, depth, thickness).
fn wall(stock: &Workpiece, size: [f64; 3], hole: &Hole) -> Wall {
    let map = &stock.map;
    let (r, cell) = (hole.diameter / 2.0, map.cell);
    let [w, h, thickness] = size;
    let [x, y] = hole.at;
    // Inside: the highest a cell inside its radius. Just outside: the
    // lowest of a ring a cell beyond its radius and a cell wide. Round it:
    // every cell from there out to WALL beyond its edge.
    let reach = r + WALL.max(2.0 * cell);
    let (mut inside, mut just_outside) = (f32::NEG_INFINITY, f32::INFINITY);
    let mut round: Vec<(usize, usize)> = Vec::new();
    let index = |v: f64, n: usize| (v.floor().max(0.0) as usize).min(n);
    let (x0, x1) = (index(map.column_of(x - reach), map.nx), index(map.column_of(x + reach), map.nx - 1) + 1);
    let (y0, y1) = (index(map.row_of(y - reach), map.ny), index(map.row_of(y + reach), map.ny - 1) + 1);
    for iy in y0..y1.min(map.ny) {
        for ix in x0..x1.min(map.nx) {
            let [cx, cy] = map.centre(ix, iy);
            let off = length(cx - x, cy - y);
            let z = map.at(ix, iy);
            if off <= (r - cell).max(cell / 2.0) {
                inside = inside.max(z);
            } else if off >= r + cell && off <= reach {
                if off <= r + 2.0 * cell {
                    just_outside = just_outside.min(z);
                }
                round.push((ix, iy));
            }
        }
    }
    if !(inside.is_finite() && just_outside.is_finite() && inside < just_outside - SLIVER) {
        return Wall::NotOpen;
    }
    let edge = (x - r).min(w - x - r).min(y - r).min(h - y - r);
    if edge < WALL {
        return Wall::Edge(edge);
    }
    let floor = f64::from(inside);
    let stands = round
        .iter()
        .map(|&(ix, iy)| {
            let [cx, cy] = map.centre(ix, iy);
            let above = f64::from(map.at(ix, iy)) - floor;
            let left = stock.thickness_at(thickness, cx, cy).unwrap_or(0.0);
            above.min(left)
        })
        .fold(f64::INFINITY, f64::min);
    Wall::Stands(stands.max(0.0))
}

/// What the turn at `index` says of the locator holes the files after it
/// are measured from, from `stock`, the material as the side it brings up
/// sees it: a hole that is not there, cut blind from another side, or not
/// cut above the turn; one whose edge comes nearer the stock's edge than
/// [`WALL`]; and one round which, within [`WALL`] of its edge, less stands
/// than [`WALL`], or than the stock is thick where that is less. Nothing
/// for a turn without such an origin, or one whose holes cannot be found
/// in the drawing, which the files after it say.
pub fn at_turn(project: &Project, index: usize, stock: &Workpiece) -> Vec<SimProblem> {
    let Some(Ok(Located { hole, second })) = located(project, index) else {
        return Vec::new();
    };
    if stock.map.nx == 0 || stock.map.ny == 0 {
        return Vec::new();
    }
    let size = lies(project)[index].size(crate::views::size_of(project));
    let need = WALL.min(size[2]);
    let side = side_name(stretches(project)[index] + 1);
    let mut said_of = Vec::new();
    for (hole, label) in [(Some(hole), "The locator hole"), (second, "The second locator hole")] {
        let Some(hole) = hole else { continue };
        let shape = hole.shape;
        let message = match wall(stock, size, &hole) {
            Wall::NotOpen => format!(
                "{label}, of shape {shape}, which the files after this turn are measured from, is not open on {side}, now up: it is cut blind from another side, cut away, or not cut above the turn."
            ),
            Wall::Edge(edge) => {
                let near = if edge <= 0.0 {
                    "runs off the edge of the stock".to_string()
                } else {
                    format!("comes within {} mm of the edge of the stock", said((edge * 100.0).round() / 100.0))
                };
                format!(
                    "{label}, of shape {shape}, {near} on {side}, now up: it needs {} mm of material all round it, and past the edge there is none.",
                    said(WALL)
                )
            }
            Wall::Stands(stands) if stands < need - 0.005 => format!(
                "{label}, of shape {shape}, has only {} mm of material standing round it on {side}, now up, within {} mm of its edge, less than the {} mm it needs: it is cut away round it, from this side or the other, or too shallow to find with the probe.",
                said((stands * 100.0).round() / 100.0),
                said(WALL),
                said(need)
            ),
            Wall::Stands(_) => continue,
        };
        said_of.push(SimProblem::new(ProblemKind::Locator, 0, message));
    }
    said_of
}
