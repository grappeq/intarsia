//! A part that the cuts made standing on an edge leave joined nowhere.
//!
//! The simulation finds what a step cuts free where its moves reach the
//! underside of the material as it lies ([`crate::sim::cut_free_found`]). A
//! hole from an edge that takes the floor holding a part reaches none, and is
//! not seen by it. So at the end of the list the pieces of the material are
//! found twice: as it stands, and with what the cuts from an edge alone
//! opened standing. What was of the board by the second and is not by the
//! first is a piece those cuts freed, by the rule the simulation finds one by:
//! a part that fills the material, one that was loose before and one whose
//! margin alone was milled off are none.

use super::stands::Stands;
use super::web::{self, List};
use crate::against::ModelMap;
use crate::axis::FarEnd;
use crate::sim::on_a_bar::{freed_of_bar, Holds};
use crate::sim::{cut_free_found, Pieces, THROUGH};
use crate::turn::Lie;
use crate::views::opposite;

/// What the cuts from an edge freed, as the side up at the end sees it: of
/// each cell, the piece it is in, and the pieces freed.
pub(super) struct Freed {
    found: Option<Pieces>,
    labels: Vec<u32>,
}

impl Freed {
    /// Of the stock at the end, the material lying as `end`. What the faces
    /// cut is read from the steps' own moves: a turn lowers a face's view by
    /// what an edge's cut took, and the view no longer tells the two apart.
    /// `far`: of a bar on the 4th axis, what holds its far end. That is held at its ends
    /// ([`crate::sim::on_a_bar`]), and no parting off cut one read here: this is of lists laid
    /// on the one sheet.
    pub(super) fn of(list: &List, stands: &Stands, end: Lie, far: Option<FarEnd>) -> Freed {
        let (nx, ny, cell) = (stands.nx, stands.ny, stands.cell);
        let after: Vec<bool> = (0..nx * ny).map(|c| stands.stands(c)).collect();
        let open: Vec<usize> = (0..nx * ny).filter(|&c| !after[c] && stands.taken(c)).collect();
        if open.is_empty() {
            return Freed { found: None, labels: Vec::new() };
        }
        let thick = end.size(list.size)[2];
        let low = [end.up(), opposite(end.up())].map(|face| web::lowest(list, &open, end, face, (cell, nx, ny)));
        let mut before = after.clone();
        for (k, &c) in open.iter().enumerate() {
            let (above, beneath) = (f64::from(low[0][k]), f64::from(low[1][k]));
            before[c] = above + beneath + thick > THROUGH;
            if stands.round() {
                // A round bar reaches less far than the faces a cut is counted from.
                let (top, under) = stands.fresh(c, thick as f32);
                before[c] = above.min(f64::from(top)) - (-thick - beneath).max(f64::from(under)) > THROUGH;
            }
        }
        let (freed, found) = match far {
            Some(far) => {
                let of_bar = freed_of_bar(|| before, &after, nx, cell, [0.0; 2], Holds::by(far));
                (of_bar.freed, of_bar.found)
            }
            None => cut_free_found(&before, &after, nx, cell, [0.0; 2]),
        };
        let labels = found.as_ref().map_or_else(Vec::new, |found| freed.iter().map(|piece| found.of[piece.first]).collect());
        Freed { found, labels }
    }

    /// Whether `part` is freed: most of what stands of it is in pieces that
    /// are.
    pub(super) fn holds(&self, part: &ModelMap, nx: usize) -> bool {
        let Some(found) = &self.found else {
            return false;
        };
        let (mut stands, mut free) = (0usize, 0usize);
        for (i, j, held) in part.cells() {
            let label = found.of[j * nx + i];
            if held.top.is_some() && label != 0 {
                stands += 1;
                free += usize::from(self.labels.contains(&label));
            }
        }
        2 * free > stands
    }
}
