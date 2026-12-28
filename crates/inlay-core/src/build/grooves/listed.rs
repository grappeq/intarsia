//! The grooves of a placed part as the page lists them and has them picked ([`listed`]). Read-only:
//! what a step cuts of them is worked out anew from the points it holds.

use std::rc::Rc;

use serde::Serialize;

use super::super::turning_tasks::{part_of, NEEDS_THE_AXIS, NO_PART};
use super::*;
use crate::lathe::Outline;

/// The grooves of a part.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listed {
    pub grooves: Vec<ListedGroove>,
    /// Of each triangle handed in, its groove counted from 1, or 0 for none.
    pub of: Vec<u16>,
    pub cannot: Vec<Cannot>,
}

/// A groove. Lengths are mm; `from` and `to` count along the bar from the part's low end, as the
/// step's warnings do, and go from wall to wall where its ends are closed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedGroove {
    /// What [`Grooves::picked`] holds of it: a point of its middle, halfway along it.
    pub at: P3,
    pub from: f64,
    pub to: f64,
    pub length: f64,
    pub width: f64,
    pub depth: f64,
    /// The number of its kind, from 0. Any grooves of one number are cut in one step.
    pub alike: usize,
}

/// A hollow that is not cut, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cannot {
    pub from: f64,
    pub to: f64,
    pub why: String,
}

/// The grooves of the part `id`, whose file has `triangles`, or why a step would not have the part.
pub fn listed(project: &Project, id: u32, triangles: &[Triangle]) -> Result<Listed, String> {
    if !project.base.held.on_axis() {
        return Err(NEEDS_THE_AXIS.to_string());
    }
    let placed = part_of(project, id).ok_or(NO_PART)?;
    let parts = Parts::none().with(id, Rc::new(crate::parts::placed(triangles, placed)));
    let model = parts.of(placed).ok_or_else(|| parts.why_not(placed))?;
    let whole = OnTheAxis::about(project, &model.as_given());
    let (found, [low, _]) = found_in(placed, &whole).map_err(|why| why.join(" "))?;
    let (tip, outline) = (Tip::new(&whole), Outline::of(&whole));
    let mut kinds: Vec<Vec<&Groove>> = Vec::new();
    let (mut grooves, mut unheld) = (Vec::new(), Vec::new());
    // The number each groove that is found has in the list.
    let mut number = vec![0];
    for (i, groove) in found.grooves.iter().enumerate() {
        let of_it = whole.iter().zip(&found.of).filter(|(_, of)| usize::from(**of) == i + 1).flat_map(|(t, _)| t);
        let [from, to] = of_it.fold([f64::INFINITY, f64::NEG_INFINITY], |[from, to], p| [from.min(p[0] - low), to.max(p[0] - low)]);
        let course = Course::of(groove, &tip, &outline);
        let [x, angle] = course.middle[course.middle.len() / 2];
        // On the floor; or further out, up to the land, where deep grooves come so close that
        // another holds that too.
        let mut places = (0..=4).map(|k| (course.floor(x) + groove.depth * f64::from(k) / 4.0).max(0.0)).filter_map(|out| to_the_file(project, placed, model, [x, out * angle.cos(), out * angle.sin()]));
        let Some(at) = places.find(|at| held_by(project, placed, model, &found, *at) == Some(i)) else {
            // A step would take the other for it.
            unheld.push(Cannot { from, to, why: format!("The groove from {from:.1} to {to:.1} mm is not cut: it lies within another.") });
            number.push(0);
            continue;
        };
        // Like all of its kind, not the first alone: two that are like a third may not be alike.
        let alike = kinds.iter().position(|kind| kind.iter().all(|other| groove.is_like(other))).unwrap_or(kinds.len());
        kinds.resize(kinds.len().max(alike + 1), Vec::new());
        kinds[alike].push(groove);
        grooves.push(ListedGroove { at, from, to, length: groove.length, width: groove.width, depth: groove.depth, alike });
        number.push(grooves.len() as u16);
    }
    let cannot = found.cannot.iter().map(|CannotCut { from, to, why }| {
        // Its words count from the bar's low end.
        let said = |low: f64| format!("from {:.1} to {:.1} mm", from - low, to - low);
        Cannot { from: from - low, to: to - low, why: why.replace(&said(0.0), &said(low)) }
    });
    Ok(Listed { grooves, of: found.of.iter().map(|of| number[usize::from(*of)]).collect(), cannot: cannot.chain(unheld).collect() })
}
