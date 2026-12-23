//! A part as a bar turned to a slant sees it: the map made for each slant a
//! list cuts on, on the grid of the stock as it lies there, and the key it is
//! kept by.
//!
//! It is made as the map for an edge is ([`super::edge_maps`]): from the part's
//! triangles set in the stock as it is placed and turned with it
//! ([`triangles_turned`]), in the page's one call, wanted after the parts' own
//! maps, and found by its key. What the check says from it is what it says from
//! an edge, and its limits are the edge's, kept as the design names them:
//!
//! - **The step named may be the wrong one.** What another direction cut shows
//!   in the view of a slant up to a cell and a half fuller than it is, so a
//!   step that passes over it is told it took of the part what the other took.
//!   The cut is true, and said from the direction it was made from too.
//! - **How deep** is counted down from the part's top as it is seen at the
//!   slant: where the part is hollow under that top, the depth counts the
//!   hollow. At the edge of the part as it is seen, a cut from another
//!   direction can leave the columns empty: the depth said there is all the
//!   height of the part from its top there down to its lowest point, not how
//!   far a cutter went too deep. The cut is true, and its own side says how
//!   deep it went. An edge says it so as well.
//! - **How little** is the project's smallest difference, whatever the slant
//!   and the cell, of a face that lies level there: 0.05 mm by default, a cell
//!   at the finest. What counts is what the file cuts, its heights written to a
//!   thousandth: at a slant the depth of a face is no round number, so a cut
//!   asked 0.05 too deep can be 0.0495 and is then not said. From 0.0005 over
//!   the smallest difference it always is.
//! - **A cut sideways into an upright wall** of the part, upright as the bar
//!   lies at the slant, is not said.
//! - **Material left** is said only where more than
//!   [`super::edge_maps::least_said_with_a_slant`] of it stands, as at the
//!   quarter angles of such a list.
//!
//! **Where a place is said**: on the page of the bar as it lies at the slant,
//! as the stock is given from an angle (`crate::timeline::seen_at_angle`): X
//! along the bar from its left end, Y to the back from the front of the bar as
//! it is seen there, mm. The heights of a map are below the highest the uncut
//! bar reaches there.
//!
//! Where a map is not at hand (not given, refused, no room, on another grid),
//! or no step cut anything from the slant and the bar has left it, so that how
//! it stood there is not kept, the part is named as not checked on that side ([`super::slant`]).

use super::laying::Laying;
use crate::against::{map_key, ModelMap};
use crate::model::Triangle;
use crate::project::{PlacedModel, Project};
use crate::turn::place::triangles_turned;
use crate::turn::unbuilt::on_edge;
use crate::turn::{Lying, Slant};

/// How the material lies where the list of `project` needs a map of a part made
/// for it: with an edge up or at a slant, and a step cuts there (not done by
/// hand, no turn on the 4th axis, not suppressed). Each once, in the order of
/// the list. A stretch where no step cuts took nothing of the part and wants no
/// map.
pub fn lyings_cut_on(project: &Project) -> Vec<Lying> {
    let mut out: Vec<Lying> = Vec::new();
    for (step, lying) in project.steps.iter().zip(crate::turn::lyings(project)) {
        let own = lying.lie().is_none_or(on_edge);
        if own && step.task.cuts() && !project.is_suppressed(step) && !out.contains(&lying) {
            out.push(lying);
        }
    }
    out
}

/// The key the map of a part placed as `placed` is kept by, as the bar laid as
/// `laying` sees it turned to `slant`: the key of its own map there, with the
/// angle to the thousandth of a degree and the bar's shape and size to the bit,
/// which the turned frame hangs on.
pub(super) fn slant_key(laying: &Laying, placed: &PlacedModel, slant: Slant) -> String {
    let size = laying.size();
    let key = map_key(placed, laying.first(), size[2]);
    format!("{key}|to {:?}|size {:?}|{:?}|laid from the axis", slant.angle().degrees(), size.map(f64::to_bits), laying.shape())
}

/// The map of a part as the bar laid as `laying` sees it turned to `slant`,
/// kept by `key`: `triangles` are those of the model's file, or of the body
/// placed. On the stock's grid there. Fails as [`ModelMap::new`] does.
pub(super) fn slant_map(triangles: &[Triangle], placed: &PlacedModel, laying: &Laying, slant: Slant, key: String) -> Result<ModelMap, String> {
    let part = super::edge_maps::set_in_the_stock(triangles, placed)?;
    let lying = Lying::Slant(slant);
    let (rotation, size, seen) = (lying.numbers(), laying.size(), laying.size_at(lying));
    // Turned, the part is counted from the corner of the box round the turned
    // stock, and the stock from the bar as it is seen: of a round bar, whose
    // box is wider than the bar, the two are not one, and their middle is.
    let boxed = rotation.map(|row| (0..3).map(|j| (row[j] * size[j]).abs()).sum::<f64>());
    let off = [0, 1, 2].map(|i| (seen[i] - boxed[i]) / 2.0);
    let turned: Vec<Triangle> = triangles_turned(&part, rotation, size).iter().map(|t| t.map(|p| [p[0] + off[0], p[1] + off[1], p[2] + off[2]])).collect();
    Ok(ModelMap::of_placed(&turned, laying.at(lying), seen[2], key))
}
