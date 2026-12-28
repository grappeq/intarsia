//! A bar cut through that no step meant to cut, and a neck left thinner than it was
//! asked for: asked of the stock after each step of a list laid from the axis, the
//! flats too, whatever took the material.
//!
//! - **Cut through** is a place along the bar thinner across than [`THROUGH`], with
//!   thicker places on both sides of it, that no step before had cut through. How thick
//!   it is across: [`crate::around`]'s `thin`. Where the step means it is no fault
//!   ([`Means::through`]). Past a part's free end nothing is meant: what the step turned
//!   away to the bar's end has nothing past it, and what it left there would fall.
//! - **A neck** is asked of the step that leaves it over all of it, and after every
//!   step below it, where that thinned it and cuts no neck or slot of its own.
//! - **The line** of the file that is named is the lowest of the step's cuts there.
//!   Where the run said already of a cut there that it goes to the axis, no more is said.

use std::collections::HashMap;

use super::{turning, Pass, Workpiece};
use crate::build::{Built, Means, Neck, THROUGH};
use crate::gcode::Segment;
use crate::sim::{ProblemKind, SimProblem, ToolProfile};
use crate::tools::Tool;

/// How much thinner than asked a neck may stand, mm: more than its place and the
/// numbers of the stock are rounded by. The stock itself never stands thinner than the
/// bar, however large its cells.
const ROUNDED: f64 = 0.01;

/// A neck asked for by the step of the name, None for the step that is asked.
type Asked = (Option<String>, Neck);

impl Pass<'_> {
    /// What step `index` cut through and which necks it thinned, the bar as it stood
    /// `before` it. `cuts` are its moves and their tools, `own` its own file.
    pub(super) fn cut_through(&mut self, index: usize, before: &Workpiece, cuts: (&[Segment], &HashMap<u32, Tool>), own: Option<&Built>, problems: &mut Vec<SimProblem>) {
        let mut necks: Vec<Asked> = Vec::new();
        for at in 0..index {
            let step = &self.project.steps[at];
            // Measured on the simulated stock: every neck in that is asked for.
            if step.task.cuts_while_turning() && self.in_the_stock.contains(&at) {
                let (file, _) = self.part(at, None, &[]);
                let neck = file.as_ref().as_ref().ok().and_then(|built| built.means.neck);
                necks.extend(neck.map(|neck| (Some(step.name.clone()), neck)));
            }
        }
        let nothing = Means::default();
        let means = own.map_or(&nothing, |own| &own.means);
        necks.extend(means.neck.map(|neck| (None, neck)));
        let between = crate::axis::turns_between(self.project, index);
        found([before, &self.stock], cuts, between, (means, &necks), problems);
    }
}

/// See [`Pass::cut_through`]: `necks` are those of the steps above and of this one, and
/// `between` whether it turns the bar between its cuts.
fn found([before, after]: [&Workpiece; 2], (segments, tools): (&[Segment], &HashMap<u32, Tool>), between: bool, (means, necks): (&Means, &[Asked]), problems: &mut Vec<SimProblem>) {
    let Some(swept) = turning::swept(after, segments, tools, between) else { return };
    let (cell, columns) = (after.map.cell, after.map.nx);
    let middle = |column: usize| (column as f64 + 0.5) * cell;
    let touched = swept.x0..(swept.x0 + swept.w).min(columns);
    let thin = |stock: &Workpiece, asked: &[(usize, f64)]| stock.thinner(asked).unwrap_or_else(|| vec![None; asked.len()]);
    // The lowest cut over a place, by its line.
    let lowest = |x: f64| {
        let over = segments.iter().filter(|s| !s.rapid && is_over(s, tools, x, cell));
        over.min_by(|a, b| a.from[2].min(a.to[2]).total_cmp(&b.from[2].min(b.to[2])))
    };
    let line = |x: f64| lowest(x).or(segments.first()).map_or(0, |s| s.line);
    let mut parted: Vec<[f64; 2]> = Vec::new();

    let here: Vec<(usize, f64)> = touched.clone().map(|column| (column, THROUGH)).collect();
    if thin(after, &here).iter().any(Option::is_some) {
        // How far a place goes, and what is past it, is asked of all of the bar.
        let all: Vec<(usize, f64)> = (0..columns).map(|column| (column, THROUGH)).collect();
        let is = thin(after, &all);
        let thick = |column: usize| is[column].is_none();
        let mut from = 0;
        while from < columns {
            if thick(from) {
                from += 1;
                continue;
            }
            let to = (from..columns).find(|column| thick(*column)).unwrap_or(columns);
            let run = from..to;
            from = to;
            let on_both_sides = (0..run.start).any(thick) && to < columns;
            if !on_both_sides || run.end <= touched.start || run.start >= touched.end {
                continue;
            }
            let place = [run.start as f64 * cell, run.end as f64 * cell];
            let meant = means.through.is_some_and(|[low, high]| place[0] > low - 1.5 * cell && place[1] < high + 1.5 * cell);
            if meant || thin(before, &all[run.clone()]).iter().any(Option::is_some) {
                continue;
            }
            parted.push(place);
            let x = (place[0] + place[1]) / 2.0;
            let known = |p: &SimProblem| p.kind == ProblemKind::ToAxis && segments.iter().any(|s| s.line == p.line && is_over(s, tools, x, 0.0));
            if !problems.iter().any(known) {
                problems.push(SimProblem::new(ProblemKind::ToAxis, line(x), format!("the bar is cut through {x:.1} mm from the jaws' tips, with material on both sides of it")));
            }
        }
    }

    // Where the step leaves what it means to.
    let own = |x: f64| means.through.into_iter().chain(means.neck.map(|neck| [neck.from, neck.to])).any(|[low, high]| x > low && x < high);
    for (whose, neck) in necks {
        let within = |column: &usize| {
            let x = middle(*column);
            x > neck.from && x < neck.to && (whose.is_none() || !own(x)) && !parted.iter().any(|[low, high]| x > *low && x < *high)
        };
        let over: Vec<(usize, f64)> = touched.clone().filter(within).map(|column| (column, neck.across - ROUNDED)).collect();
        let stands = thin(after, &over);
        let mut places: Vec<(usize, f64)> = over.iter().zip(&stands).filter_map(|((column, _), thick)| Some((*column, (*thick)?))).collect();
        if whose.is_some() && !places.is_empty() {
            let was = thin(before, &places.iter().map(|(column, thick)| (*column, thick + ROUNDED)).collect::<Vec<_>>());
            places = places.into_iter().zip(was).filter(|(_, was)| was.is_none()).map(|(place, _)| place).collect();
        }
        let Some((column, thick)) = places.into_iter().reduce(|least, one| if one.1 < least.1 { one } else { least }) else { continue };
        let x = middle(column);
        let of = whose.as_ref().map_or_else(String::new, |name| format!(" of \"{name}\""));
        problems.push(SimProblem::new(ProblemKind::ThinNeck, line(x), format!("the neck{of} is {thick:.2} mm thick {x:.1} mm from the jaws' tips, thinner than the {} mm asked for", (neck.across * 1000.0).round() / 1000.0)));
    }
}

/// Whether the tool of a move comes over a place along the bar, or `near` it.
fn is_over(s: &Segment, tools: &HashMap<u32, Tool>, x: f64, near: f64) -> bool {
    let radius = tools.get(&s.tool).map_or(0.0, |tool| ToolProfile::of(tool).radius) + near;
    s.from[0].min(s.to[0]) - radius <= x && s.from[0].max(s.to[0]) + radius >= x
}

#[cfg(test)]
pub(crate) mod tests;
