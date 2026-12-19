//! Whether the locator holes the files after a turn are measured from are
//! there to be found, read from the stock as the side the turn brings up
//! sees it.

use super::{located, said, Hole, Located};
use crate::project::Project;
use crate::sim::{HeightMap, ProblemKind, SimProblem};
use crate::turn::{side_name, stretches};

/// The least wall a locator hole needs all round, mm: less and it is cut
/// away, or too shallow to find with the probe.
pub const WALL: f64 = 2.0;

/// Material thinner than this, mm, is not there: the inside of a hole is
/// no lower than the material round it.
const SLIVER: f32 = 0.01;

/// How deep a hole stands in the material round it on `map`, the stock as
/// the side up sees it: the lowest of a ring just outside it, a cell beyond
/// its radius and a cell wide, less the highest within it, a cell inside its
/// radius. None where there is no hole: the inside is no lower than the
/// ring, or either is off the stock.
fn wall(map: &HeightMap, hole: &Hole) -> Option<f64> {
    let (r, cell) = (hole.diameter / 2.0, map.cell);
    let (mut inside, mut ring) = (f32::NEG_INFINITY, f32::INFINITY);
    let reach = r + 2.0 * cell;
    let index = |v: f64, n: usize| (v / cell).floor().clamp(0.0, n as f64) as usize;
    let (x0, x1) = (index(hole.at[0] - reach, map.nx), index(hole.at[0] + reach, map.nx - 1) + 1);
    let (y0, y1) = (index(hole.at[1] - reach, map.ny), index(hole.at[1] + reach, map.ny - 1) + 1);
    for iy in y0..y1.min(map.ny) {
        for ix in x0..x1.min(map.nx) {
            let [x, y] = map.centre(ix, iy);
            let off = (x - hole.at[0]).hypot(y - hole.at[1]);
            let z = map.z[iy * map.nx + ix];
            if off <= (r - cell).max(cell / 2.0) {
                inside = inside.max(z);
            } else if off >= r + cell && off <= reach {
                ring = ring.min(z);
            }
        }
    }
    (inside.is_finite() && ring.is_finite() && inside < ring - SLIVER).then(|| f64::from(ring - inside))
}

/// What the turn at `index` says of the locator holes the files after it
/// are measured from, from `map`, the stock as the side it brings up sees
/// it: a hole that is not there, cut blind from another side, or not cut
/// above the turn; and one with less than [`WALL`] of wall all round.
/// Nothing for a turn without such an origin, or one whose holes cannot be
/// found in the drawing, which the files after it say.
pub fn at_turn(project: &Project, index: usize, map: &HeightMap) -> Vec<SimProblem> {
    let Some(Ok(Located { hole, second })) = located(project, index) else {
        return Vec::new();
    };
    if map.nx == 0 || map.ny == 0 {
        return Vec::new();
    }
    let side = side_name(stretches(project)[index] + 1);
    let mut said_of = Vec::new();
    for (hole, label) in [(Some(hole), "The locator hole"), (second, "The second locator hole")] {
        let Some(hole) = hole else { continue };
        let message = match wall(map, &hole) {
            None => format!(
                "{label}, of shape {}, which the files after this turn are measured from, is not open on {side}, now up: it is cut blind from another side, cut away, or not cut above the turn.",
                hole.shape
            ),
            Some(wall) if wall < WALL => format!(
                "{label}, of shape {}, stands only {} mm deep in the material round it on {side}, now up, less than {} mm: it is cut away round it, or too shallow to find with the probe.",
                hole.shape,
                said((wall * 100.0).round() / 100.0),
                said(WALL)
            ),
            Some(_) => continue,
        };
        said_of.push(SimProblem::new(ProblemKind::Locator, 0, message));
    }
    said_of
}
