//! A cut that would leave a bar on the 4th axis through its underside, the
//! bar turned to a slant.
//!
//! At a slant the project's thickness is that of the box round the bar, and
//! the bar's own underside is above it but at one corner: a depth the builders
//! take for one inside the material may go right through the bar. The file's
//! own moves are asked, once they are made, against the bar's section.
//!
//! A drilling is asked over all of its width. A pocket is asked where its part
//! is, seen from above: past the part it may run out over the bar's edge,
//! where nothing but waste is taken.

use super::Built;
use crate::geom::{Point, Region};
use crate::project::{FeatureKind, Project, Task};

/// Material thinner than this left under a cut is none, mm.
const NONE_LEFT: f64 = 0.01;

/// How far apart a move is asked, mm.
const APART: f64 = 0.5;

/// Why the file `built` of step `index` of `project`, the project as the bar
/// lies there, is not given: it cuts right through the bar. None at a quarter
/// angle and on the bed, for a step not tied to a part, and for a file that
/// stays inside the bar.
pub(super) fn refusal(project: &Project, index: usize, built: &Built) -> Option<String> {
    let bar = project.base.held.bar()?.slanted?;
    let design = project.design.as_ref()?;
    let step = project.steps.get(index).filter(|step| step.from_model.is_some())?;
    let (across, high) = (design.height / 2.0, project.base.thickness / 2.0);
    // Where a cut counts: everywhere, or where the part is.
    let within: Option<Vec<Region>> = (!matches!(step.task, Task::Drill { .. })).then(|| {
        let held: Vec<_> = design.regions.iter().filter(|r| step.region_ids.contains(&r.id)).collect();
        let models: Vec<u32> = held.iter().filter_map(|r| r.feature.as_ref()).map(|f| f.model).collect();
        let outlines = design
            .regions
            .iter()
            .filter(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Outline && models.contains(&f.model)))
            .chain(held.iter().copied());
        outlines.map(|r| Region::new(r.outer.clone())).collect()
    });
    let counts = |p: Point| within.as_ref().is_none_or(|within| within.iter().any(|region| region.contains(p)));
    let through = built.interpreted.segments.iter().filter(|s| !s.rapid).any(|s| {
        let Some(tool) = built.program.tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else {
            return true;
        };
        // The underside bows down between its edges, so that the lowest a
        // tool leaves over it is at one of these radii.
        let (profile, radius) = (tool.profile(), tool.diameter / 2.0);
        let radii = [0.0, profile.tip_radius.min(radius), radius / 2.0, radius];
        let rises = radii.map(|r| (r, tool.underside_height(r).unwrap_or(0.0)));
        let parts = (s.length() / APART).ceil().max(1.0) as usize;
        (0..=parts).any(|k| {
            let t = k as f64 / parts as f64;
            let [x, y, z] = [0, 1, 2].map(|i| s.from[i] + t * (s.to[i] - s.from[i]));
            rises.iter().any(|&(r, rise)| {
                (0..8).map(|way| (f64::from(way) * std::f64::consts::FRAC_PI_4).sin_cos()).any(|(sin, cos)| {
                    let p = [x + r * cos, y + r * sin];
                    z + rise + high < bar.underside(p[1] - across) + NONE_LEFT && counts(p)
                })
            })
        })
    });
    through.then(|| {
        format!(
            "This cut would go right through the bar. That is not built yet with the bar turned to {}: type a depth that ends inside the bar, or cut it with the bar at 0°, 90°, 180° or 270°.",
            bar.angle()
        )
    })
}
