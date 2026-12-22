//! The edges a list cut on, for what is said of a cut from one: where a view
//! at right angles took what lies past an end of a stretch of the stock
//! ([`super::stands`]), which face of the material it is of is known, and the
//! side said for it is the last side with that edge up that a step cut on.
//!
//! The step is not named. Where one edge was cut on two sides, with a face
//! cut between them, a hole of the earlier side is said to be of the later:
//! a face's cut over it counts as made before it, and its step is not told
//! that it stops short. The place is still said on the part.

use super::web::List;
use crate::turn::{Face, Lie};

/// Of each edge a step of the list cut on, the last such step, by its place
/// in the list.
pub(crate) struct EdgeCuts(Vec<(Face, usize)>);

impl EdgeCuts {
    pub(crate) fn of(list: &List) -> EdgeCuts {
        let mut last: Vec<(Face, usize)> = Vec::new();
        for (index, went) in list.steps.iter().enumerate() {
            let lie = list.lies.get(index).copied().unwrap_or(Lie::FIRST);
            if went.by_hand || went.suppressed || went.segments.is_empty() || !crate::turn::unbuilt::on_edge(lie) {
                continue;
            }
            last.retain(|(face, _)| *face != lie.up());
            last.push((lie.up(), index));
        }
        EdgeCuts(last)
    }

    /// The last step that cut with the edge `face` up.
    pub(crate) fn last(&self, face: Face) -> Option<usize> {
        self.0.iter().find(|(f, _)| *f == face).map(|(_, index)| *index)
    }

    /// The last step that cut on any edge.
    pub(crate) fn latest(&self) -> Option<usize> {
        self.0.iter().map(|(_, index)| *index).max()
    }

    /// The last step that cut on an edge, where one edge alone was cut on.
    pub(crate) fn only(&self) -> Option<usize> {
        match self.0[..] {
            [(_, index)] => Some(index),
            _ => None,
        }
    }
}
