//! A cut that would leave a bar on the 4th axis through its underside, the
//! bar turned to a slant.
//!
//! At a slant the project's thickness is that of the box round the bar, and
//! the bar's own underside is above it but at one corner: a depth the builders
//! take for one inside the material may go right through the bar. The file's
//! own moves are asked, once they are made, against the bar's section.
//!
//! A drilling is asked over all of its width, and a pocket over all it cuts:
//! where its part is, and in the ring of waste round the part, up to the bar's
//! edge as it is seen, past which is air. Towards that edge the bar is thin at
//! a slant, so that a ring down to a floor well inside the bar may cut the
//! edge off: the words then name what is typed for the ring.

use super::Built;
use crate::axis::Slanted;
use crate::gcode::Segment;
use crate::geom::{Point, Region};
use crate::project::{FeatureKind, Project, Task};
use crate::toolpath::ProgramTool;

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
    // Where the part is, of a pocket.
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
    let on_the_part = |p: Point| within.as_ref().is_none_or(|within| within.iter().any(|region| region.contains(p)));
    // Past the part, where there is a bar: beside it and past its ends is air.
    let in_the_waste = |p: Point| p[0] > 0.0 && p[0] < design.width && bar.thick_at(p[1] - across) > NONE_LEFT;
    // Whether a cut goes through the bar at a place that `counts`.
    let through = |counts: &dyn Fn(Point) -> bool| goes_through(&bar, [across, high], &built.interpreted.segments, &built.program.tools, counts);
    if through(&on_the_part) {
        return Some(right_through(&bar));
    }
    (within.is_some() && through(&in_the_waste)).then(|| {
        format!(
            "Round the part this cut would go right through the bar, which is thin towards its edge with the bar turned to {}. That is not built yet: type less for Clear round the part, or move the part further from the bar's edge.",
            bar.angle()
        )
    })
}

/// Whether a cut among `segments`, made by `tools`, goes through the bar as it
/// lies at a slant at a place that `counts`. Half of how wide it is seen and of
/// how high it lies are `across` and `high`, mm.
pub(crate) fn goes_through(bar: &Slanted, [across, high]: [f64; 2], segments: &[Segment], tools: &[ProgramTool], counts: &dyn Fn(Point) -> bool) -> bool {
    segments.iter().filter(|s| !s.rapid).any(|s| {
        let Some(tool) = tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else {
            return true;
        };
        // The underside bows down between its edges, so that the lowest a
        // flat end or a point leaves over it is at one end of its slope; a
        // rounded one is asked on the way as well.
        let (profile, radius) = (tool.profile(), tool.diameter / 2.0);
        let tip = profile.tip_radius.min(radius);
        let radii = std::iter::once(0.0).chain((0..=8).map(|k| tip + (radius - tip) * f64::from(k) / 8.0));
        let mut rises: Vec<(f64, f64)> = radii.map(|r| (r, tool.underside_height(r).unwrap_or(0.0))).collect();
        rises.dedup();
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
    })
}

/// What is said of a cut that does.
pub(crate) fn right_through(bar: &Slanted) -> String {
    format!(
        "This cut would go right through the bar. That is not built yet with the bar turned to {}: type a depth that ends inside the bar, or cut it with the bar at 0°, 90°, 180° or 270°.",
        bar.angle()
    )
}
