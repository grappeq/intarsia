//! What a part comes to at the end of the list, seen from a slant: the bar as
//! it stood when it was last turned there (`Workpiece::as_last_up_at`), held
//! against the part's map for that slant ([`super::slant_maps`]). So what is
//! cut from another direction after the bar has left the slant is said on that
//! direction's side, never as the slant's.

use super::end::{EdgeRead, End};
use super::Sides;
use crate::against::{self, Place};
use crate::sim::HeightMap;
use crate::timeline::Workpiece;
use crate::turn::Slant;

/// A slant a step of the list cuts on.
pub(super) struct AtASlant {
    slant: Slant,
    /// The last stretch the bar lies so in, by its index: the side its end is
    /// said on.
    last: usize,
    /// How the bar stood there when it was last up, as it stands now where the
    /// list ends there: None where no step cut anything from it and the bar has
    /// left it, which keeps no view of it.
    stood: Option<HeightMap>,
}

impl AtASlant {
    /// Whether the bar lies at this slant in stretch `now`.
    pub(super) fn is_at(&self, sides: &Sides, now: usize) -> bool {
        sides.slant(now) == Some(self.slant)
    }

    /// What the bar as it stood holds over part `k`, of id `model`, with its
    /// places on the page of the bar at the slant, and the stretch it is said
    /// on. None where the part's map for the slant is not at hand, which names
    /// each of its sides already. Err where the bar cannot be read there: no
    /// view of it, or one on another grid; its sides are to be named so too.
    pub(super) fn read(&self, sides: &Sides, at: &End, k: usize, model: u32) -> Option<(usize, EdgeRead)> {
        if sides.missing(self.last, k) {
            return None;
        }
        let map = sides.lists[self.last][k].2;
        let Some(from) = self.stood.as_ref().filter(|stood| map.grid().fits(stood)) else {
            return Some((self.last, Err(())));
        };
        let floors = sides.asked(self.last, at.asked, model);
        let held = against::check_part(from, map, at.smallest, &floors, None, None, |_, _, _| {}).0;
        let held = sides.held(self.last, from, map, at.smallest, &floors, held);
        let mut places = against::places(from, map, sides.least(self.last, at.smallest, from.cell));
        places.largest = places.largest.iter().map(|p| Place { at: sides.point(self.last, p.at), ..*p }).collect();
        Some((self.last, Ok((sides.drawn(self.last, held, None).0, places))))
    }
}

/// The slants among the sides `cut_on`, by number, up to stretch `now`, each
/// once, with how `stock` stood there.
pub(super) fn slants(sides: &Sides, cut_on: &[usize], now: usize, stock: &Workpiece) -> Vec<AtASlant> {
    let mut out: Vec<AtASlant> = Vec::new();
    for slant in cut_on.iter().filter_map(|&side| sides.slant(side - 1)) {
        if out.iter().any(|one| one.slant == slant) {
            continue;
        }
        let Some(last) = (0..=now).rev().find(|&s| sides.slant(s) == Some(slant)) else { continue };
        out.push(AtASlant { slant, last, stood: stock.as_last_up_at(slant.angle()).map(|seen| seen.map) });
    }
    out
}
