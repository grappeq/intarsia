use super::*;
use crate::geom::boolean::union_by_twos;

/// One outline a pocket clears down to the part: its part's levels, and the
/// areas of those asked for, kept within the stock and off the other parts.
/// Or the sloped or curved faces of one part a pocket is held to: the same,
/// bounded to beside and over those faces.
pub(super) struct DownTo<'m> {
    /// The outline's id; or the faces' ids, in the step's order.
    shapes: Vec<u32>,
    /// It is held to sloped or curved faces, not cleared over its outline.
    surfaces: bool,
    levels: crate::levels::Levels<'m>,
    /// The outer edges of the outlines of the other parts.
    others: Vec<Region>,
    /// The stock's size, mm: no area goes past its edge.
    stock: (f64, f64),
    /// Of sloped or curved faces, what the areas are bounded to: the faces
    /// seen from above, grown by [`bound_past`] the widest of the step's
    /// tools. None for an outline.
    bound: Option<Vec<Region>>,
    /// The widest tool, mm: the stair is never more than a quarter of it.
    reach: f64,
    /// Of sloped or curved faces, the faces grown by the widest tool alone:
    /// drawn in by a quarter of it, where the start is held as for an
    /// outline ([`start_held`]); past that, out to the bound, it is held
    /// strictly. None for an outline.
    slack: Option<Vec<Region>>,
    /// The sloped or curved faces, each as what is left over it is
    /// measured. Empty for an outline.
    slopes: Vec<super::slopes_left::Slope>,
    /// The areas kept, by the depth's bits and how far within the bound.
    kept: HashMap<(u64, u64), Vec<Region>>,
    /// Some area asked for runs out into the waste beside the part.
    pub(super) open: bool,
}

/// How much further within its bound each level a pocket held to sloped or
/// curved faces cuts keeps than every level cut before it, mm: past the
/// bound the wood is never cut, and the tool runs along the bound's edge
/// on chords and arcs that leave the areas' rings by up to
/// [`crate::geom::offset::ARC_TOLERANCE`], one way at one level and the
/// other at the next, where the two levels' areas meet the bound in rings of
/// their own. Kept further within, a tool coming down fast onto the level
/// above never reaches wood standing at the stock's top that the level above
/// passed by a hair.
const BOUND_STAIR: f64 = 2.0 * crate::geom::offset::ARC_TOLERANCE + 0.002;

/// How far past the faces a pocket held to them may cut, mm, for the widest
/// of its tools `widest`: a quarter more than its width, and a hair. Each
/// level is drawn in from it by the stair, at most a quarter of the tool
/// ([`stair`]), so that beside a face's foot the tool still stands whole.
pub(super) fn bound_past(widest: f64) -> f64 {
    1.25 * widest + 0.05
}

/// For tests: the stair as it is, none, or never capped, to show what
/// guards what.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Stair {
    AsItIs,
    None,
}

#[cfg(test)]
thread_local! {
    pub(super) static STAIR: std::cell::Cell<Stair> = const { std::cell::Cell::new(Stair::AsItIs) };
    /// For tests: the start of a pocket held to faces tested as an
    /// outline's is, not strictly.
    pub(super) static LOOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the start of a pocket with a bound is held strictly: always,
/// but in tests that show what the stair alone does.
fn held_strictly() -> bool {
    #[cfg(test)]
    if LOOSE.with(|l| l.get()) {
        return false;
    }
    true
}

/// The stair, `steps` of it, and the most it may come to: see
/// [`BOUND_STAIR`] and [`DownTo::kept_within`].
fn stair(steps: usize, reach: f64) -> f64 {
    let most = reach / 4.0;
    #[cfg(test)]
    match STAIR.with(|s| s.get()) {
        Stair::AsItIs => {}
        Stair::None => return 0.0,
    }
    (BOUND_STAIR * steps as f64).min(most)
}

impl DownTo<'_> {
    /// The areas of the level at `depth`, each apart, kept within the stock
    /// and off the other parts' outlines as a pocket on the part's flat levels
    /// keeps them, and within the bound where there is one.
    pub(super) fn kept(&mut self, depth: f64) -> Vec<Region> {
        self.kept_within(depth, 0)
    }

    /// As [`Self::kept`], `steps` of [`BOUND_STAIR`] inside the bound where
    /// there is one. Never so far in that the widest tool could no longer
    /// stand beside a face: no more than a quarter of the reach ([`stair`]).
    fn kept_within(&mut self, depth: f64, steps: usize) -> Vec<Region> {
        let within = if self.bound.is_some() { stair(steps, self.reach) } else { 0.0 };
        if let Some(kept) = self.kept.get(&(depth.to_bits(), within.to_bits())) {
            return kept.clone();
        }
        let areas = self.levels.area(depth).to_vec();
        let regions: Vec<Region> = match &self.bound {
            None => {
                self.open |= areas.iter().any(|a| a.open);
                areas.into_iter().map(|a| a.region).collect()
            }
            Some(bound) => {
                let inside = if within > 0.0 { offset(bound, -within) } else { bound.clone() };
                let model = self.levels.model();
                let mut regions = Vec::new();
                for area in areas {
                    let within: Vec<Region> =
                        intersection(&area.region, &inside).into_iter().filter(|r| r.area() > SLIVER_AREA).collect();
                    // Open where a piece kept itself runs out into the waste,
                    // not where the level does far from the faces.
                    self.open |= area.open && within.iter().any(|piece| model.runs_off(piece));
                    regions.extend(within);
                }
                regions
            }
        };
        let off: Vec<Region> = if self.others.is_empty() {
            regions
        } else {
            regions
                .iter()
                .flat_map(|r| difference(r, &self.others))
                .filter(|r| r.area() > SLIVER_AREA)
                .collect()
        };
        let kept = within_the_stock(&off, self.stock);
        self.kept.insert((depth.to_bits(), within.to_bits()), kept.clone());
        kept
    }

    /// What it clears, as a sentence names it: "shape 13, the part's
    /// outline", "shape 21, a sloped or curved face", "shapes 21 and 22,
    /// sloped or curved faces".
    fn said(&self) -> String {
        if self.surfaces {
            surfaces_said(&self.shapes)
        } else {
            format!("shape {}, the part's outline", self.shapes[0])
        }
    }
}

/// Sloped or curved faces of a part, `ids`, as a sentence names them: "shape
/// 21, a sloped or curved face", "shapes 21 and 22, sloped or curved faces".
fn surfaces_said(ids: &[u32]) -> String {
    let named = crate::heights::list_of_shapes(ids);
    if ids.len() == 1 {
        format!("{named}, a sloped or curved face")
    } else {
        format!("{named}, sloped or curved faces")
    }
}

/// `regions` within the stock `width` by `height`, each apart: past its edge
/// is air. What rounding leaves a hair outside is put on the edge, and what is
/// left of less than [`SLIVER_AREA`] is none.
fn within_the_stock(regions: &[Region], (width, height): (f64, f64)) -> Vec<Region> {
    let stock = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    let on_the_stock = |q: &Point| [q[0].clamp(0.0, width), q[1].clamp(0.0, height)];
    regions
        .iter()
        .flat_map(|r| intersection(r, std::slice::from_ref(&stock)))
        .map(|r| {
            Region::with_holes(
                r.outer.iter().map(on_the_stock).collect(),
                r.holes.iter().map(|h| h.iter().map(on_the_stock).collect()).collect(),
            )
        })
        .filter(|r| r.area() > SLIVER_AREA)
        .collect()
}

/// The outlines of a pocket that clears down to the part, each with its part's
/// levels, and a band for each, from where it starts to its last level over
/// the area just below the start, for what is said of it as of a band: the
/// material to be gone before it runs, the shapes outside the stock. A shape
/// with nothing to cut is left out, with a warning; the step is refused when
/// it has nothing else.
///
/// The sloped or curved faces it is held to, all of one part's together, are
/// one more such: the part's levels bounded to beside and over them, none
/// below their lowest point. Each belongs to the outline of its part it lies
/// in; where the step holds that outline too, the part is cleared whole, and
/// they add nothing.
pub(super) fn down_to_the_part_plan<'m>(
    project: &Project,
    step: &Step,
    cuts: &[crate::heights::ShapeCut],
    parts: &'m Parts,
    to_model: &crate::project::ToModel,
) -> Result<(Vec<DownTo<'m>>, Vec<Band>, Vec<String>), Vec<String>> {
    let Some(design) = &project.design else {
        return Err(vec!["Choose a part's outline to clear down to the part.".into()]);
    };
    let tie = step.from_model.clone().unwrap_or_default();
    let clearing = crate::levels::Clearing {
        thickness: project.base.thickness,
        allowance: to_model.allowance,
        start: to_model.start,
        deepest: to_model.deepest,
        margin: tie.margin,
        skin: Setup::of(project, step).tab_thickness,
    };
    let mut down = Vec::new();
    let mut bands = Vec::new();
    let mut nothing: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let feature_of = |id: u32| design.regions.iter().find(|r| r.id == id).and_then(|r| r.feature.as_ref());
    // The outlines the step holds, which clear their parts whole.
    let outlines: Vec<u32> = cuts
        .iter()
        .filter(|cut| feature_of(cut.shape).is_some_and(|f| f.kind == FeatureKind::Outline && !f.lost))
        .map(|cut| cut.shape)
        .collect();
    // The sloped or curved faces, by the part and the outline they belong
    // to, in the step's order: each group is cleared at its first face.
    let mut groups: Vec<(u32, Option<u32>, Vec<&crate::heights::ShapeCut>)> = Vec::new();
    for cut in cuts {
        let Some(feature) = feature_of(cut.shape) else { continue };
        if feature.kind != FeatureKind::Surface || feature.lost || !design.models.iter().any(|m| m.id == feature.model) {
            continue;
        }
        let owner = owning_outline(design, cut.shape, feature.model);
        match groups.iter_mut().find(|(model, of, _)| *model == feature.model && *of == owner) {
            Some((_, _, them)) => them.push(cut),
            None => groups.push((feature.model, owner, vec![cut])),
        }
    }
    for cut in cuts {
        let feature = feature_of(cut.shape).filter(|f| matches!(f.kind, FeatureKind::Outline | FeatureKind::Surface));
        let Some(feature) = feature else {
            nothing.push(format!(
                "Shape {} is neither a part's outline nor a sloped or curved face of one, so there is no part to clear down to.",
                cut.shape
            ));
            continue;
        };
        if feature.lost {
            nothing.push(format!("Shape {} is not on the part as it now is.", cut.shape));
            continue;
        }
        let Some(placed) = design.models.iter().find(|m| m.id == feature.model) else {
            nothing.push(match feature.kind {
                FeatureKind::Surface => format!("Shape {} is a sloped or curved face of a part that is no longer in the project.", cut.shape),
                _ => format!("Shape {} is the outline of a part that is no longer in the project.", cut.shape),
            });
            continue;
        };
        if feature.kind == FeatureKind::Surface {
            // Its group, at its first face; nothing where the step clears
            // the part whole.
            let Some(at) = groups.iter().position(|(_, _, them)| them[0].shape == cut.shape) else { continue };
            let (model, owner, them) = &groups[at];
            if owner.is_some_and(|o| outlines.contains(&o)) {
                continue;
            }
            let Some(part_model) = parts.of(placed) else {
                errors.push(parts.why_not(placed));
                continue;
            };
            if let Some((part, band)) =
                surfaces_down_to(project, step, design, them, *model, *owner, part_model, clearing, to_model, &mut nothing)
            {
                bands.push(band);
                down.push(part);
            }
            continue;
        }
        let Some(model) = parts.of(placed) else {
            errors.push(parts.why_not(placed));
            continue;
        };
        let mut part = DownTo {
            shapes: vec![cut.shape],
            surfaces: false,
            levels: crate::levels::Levels::new(model, clearing),
            others: other_outlines(design, cut.shape),
            stock: design.placed_size(),
            bound: None,
            reach: 0.0,
            slack: None,
            slopes: Vec::new(),
            kept: HashMap::new(),
            open: false,
        };
        // The last level is the same whatever the stepdown.
        let Some(&last) = part.levels.depths(f64::MAX).last() else {
            nothing.push(cut.nothing_to_cut.clone().unwrap_or_else(|| {
                format!(
                    "Shape {}, the part's outline, has nothing to cut down to the part below {} mm.",
                    cut.shape,
                    num(to_model.start)
                )
            }));
            continue;
        };
        let widest = part.kept(to_model.start + 1e-4);
        if widest.is_empty() {
            nothing.push(format!(
                "Of shape {}, the part's outline, nothing lies within the stock and off the other parts, so it is not cut.",
                cut.shape
            ));
            continue;
        }
        bands.push(Band {
            shapes: vec![cut.shape],
            regions: union(&widest),
            start: to_model.start,
            depth: last,
            through: false,
            side: Side::Inside,
            parts: Vec::new(),
            levels: Vec::new(),
            open: Vec::new(),
            run_out: Vec::new(),
        });
        down.push(part);
    }
    if !errors.is_empty() {
        errors.dedup();
        return Err(errors);
    }
    if down.is_empty() && !nothing.is_empty() {
        return Err(nothing);
    }
    if down.is_empty() {
        return Err(vec!["Choose a part's outline to clear down to the part.".into()]);
    }
    let warnings = nothing.into_iter().map(|why| format!("{why} It is left out.")).collect();
    Ok((down, bands, warnings))
}

/// The outline of part `model` that sloped or curved face `shape` belongs
/// to: of its part's outlines in the drawing, the one that shares the most
/// of it, else the first. None where the drawing has none.
pub(super) fn owning_outline(design: &crate::project::Design, shape: u32, model: u32) -> Option<u32> {
    let face = design.placed_regions(&[shape]);
    let outlines: Vec<u32> = design
        .regions
        .iter()
        .filter(|r| r.feature.as_ref().is_some_and(|f| f.model == model && f.kind == FeatureKind::Outline && !f.lost))
        .map(|r| r.id)
        .collect();
    let shared = |id: u32| -> f64 {
        let outline = design.placed_regions(&[id]);
        face.iter().map(|f| total_area(&intersection(f, &outline))).sum()
    };
    outlines
        .iter()
        .map(|&id| (id, shared(id)))
        .filter(|(_, area)| *area > SLIVER_AREA)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
        .or_else(|| outlines.first().copied())
}

/// The outer edges of the outlines of the parts beside the one of outline
/// `owner`, or, where the drawing has none of it, beside part `model`.
pub(super) fn others_than(design: &crate::project::Design, owner: Option<u32>, model: u32) -> Vec<Region> {
    match owner {
        Some(owner) => other_outlines(design, owner),
        None => design
            .regions
            .iter()
            .filter(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Outline && !f.lost && f.model != model))
            .flat_map(|r| design.placed_regions(&[r.id]))
            .map(|r| Region::new(r.outer))
            .collect(),
    }
}

/// The sloped or curved faces `them` of part `model`, of outline `owner`,
/// that a pocket down to the part is held to, as one [`DownTo`] and its
/// band: the part's levels, none below the lowest of the faces less the
/// allowance, each bounded to the faces grown by [`bound_past`] the widest
/// of the step's end mills. A face with nothing to cut, or that lies off
/// the stock, is left out, with what is said of it in `nothing`; None where
/// none is left or nothing is to be cut of them.
#[allow(clippy::too_many_arguments)]
fn surfaces_down_to<'m>(
    project: &Project,
    step: &Step,
    design: &crate::project::Design,
    them: &[&crate::heights::ShapeCut],
    model: u32,
    owner: Option<u32>,
    part: &'m crate::model::Model,
    clearing: crate::levels::Clearing,
    to_model: &crate::project::ToModel,
    nothing: &mut Vec<String>,
) -> Option<(DownTo<'m>, Band)> {
    let stock = design.placed_size();
    let mut ids: Vec<u32> = Vec::new();
    let mut slopes = Vec::new();
    let mut lowest = f64::INFINITY;
    for cut in them {
        if let Some(why) = &cut.nothing_to_cut {
            nothing.push(why.clone());
            continue;
        }
        let placed = design.placed_regions(&[cut.shape]);
        if within_the_stock(&placed, stock).is_empty() {
            nothing.push(format!("Of {}, nothing lies within the stock, so it is not cut.", surfaces_said(&[cut.shape])));
            continue;
        }
        let Some(feature) = design.regions.iter().find(|r| r.id == cut.shape).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        lowest = lowest.min(feature.floor);
        ids.push(cut.shape);
        let thickness = project.base.thickness;
        slopes.push(super::slopes_left::Slope {
            id: cut.shape,
            region: placed,
            top: thickness - feature.top.unwrap_or(thickness),
            foot: thickness - feature.floor,
        });
    }
    if ids.is_empty() {
        return None;
    }
    // No level below the lowest of the faces, less the allowance.
    let floor = project.base.thickness - lowest - to_model.allowance;
    let deepest = Some(to_model.deepest.map_or(floor, |d| d.min(floor)));
    // The widest of the step's end mills: the faces are reached from as far
    // off as that, and a quarter more, for the stair.
    let widest = match &step.task {
        Task::Pocket { clearing_tool_ids, .. } => clearing_tool_ids
            .iter()
            .filter_map(|id| project.tools.iter().find(|t| &t.id == id))
            .map(|t| t.diameter)
            .filter(|d| d.is_finite() && *d > 0.0)
            .fold(0.0, f64::max),
        _ => 0.0,
    };
    let faces = union(&design.placed_regions(&ids));
    let bound = if widest > 0.0 { offset(&faces, bound_past(widest)) } else { faces.clone() };
    let slack = if widest > 0.0 { offset(&faces, widest) } else { faces };
    let others = others_than(design, owner, model);
    let mut down = DownTo {
        shapes: ids.clone(),
        surfaces: true,
        levels: crate::levels::Levels::new(part, crate::levels::Clearing { deepest, ..clearing }),
        others,
        stock,
        bound: Some(bound),
        reach: widest,
        slack: Some(slack),
        slopes,
        kept: HashMap::new(),
        open: false,
    };
    let Some(&last) = down.levels.depths(f64::MAX).last() else {
        let (named, has) = if ids.len() == 1 { (surfaces_said(&ids), "has") } else { (surfaces_said(&ids), "have") };
        nothing.push(format!(
            "{}, {has} nothing to cut down to the part below {} mm.",
            crate::heights::capital(&named),
            num(to_model.start)
        ));
        return None;
    };
    let widest = down.kept(to_model.start + 1e-4);
    if widest.is_empty() {
        nothing.push(format!(
            "Of {}, nothing lies within the stock and off the other parts, so it is not cut.",
            surfaces_said(&ids)
        ));
        return None;
    }
    let band = Band {
        shapes: ids,
        regions: union(&widest),
        start: to_model.start,
        depth: last,
        through: false,
        side: Side::Inside,
        parts: Vec::new(),
        levels: Vec::new(),
        open: Vec::new(),
        run_out: Vec::new(),
    };
    Some((down, band))
}

/// The most levels one tool goes down in to clear down to one part: 50 mm
/// of stock at a stepdown of 0.1 mm. More is a stepdown mistyped, and would
/// take minutes to work out before a line of the file is written.
pub(super) const MOST_LEVELS: usize = 500;

/// How far inside what is cleared the tool may stand and still count as
/// over it, mm: what drawing round arcs leaves between two outlines of
/// one place. The simulation lets the bit's side off as much on a rapid move
/// (`RAPID_SLACK` in `sim/mod.rs`), and must not let it off less: a tool
/// started so far past what is cleared would be told of.
pub(super) const STANDS_WITHIN: f64 = 0.02;
const _: () = assert!(sim::RAPID_SLACK >= STANDS_WITHIN);

/// The depth a tool of `radius` starts at, mm below the stock's top, to clear
/// the places `to` of its centre at its next level below `above`, its levels
/// above it: the deepest of those levels at which all it stands over is known
/// to be cleared, or `first`, the start of the pocket, where none is. What is
/// cleared at a depth is what the tool swept already at its levels at or
/// below it, `own`, and what the tools before it swept there, `earlier`, each
/// at its depth: so it never feeds through standing material from the level
/// it starts at down. Where it stands over what it swept at the level just
/// above, it starts there. The build asks [`start_on`], which this is
/// without the stock.
#[cfg(test)]
pub(super) fn start_over(
    to: &[Region],
    radius: f64,
    above: &[f64],
    own: &[(f64, &[Region])],
    earlier: &[(f64, &[Region])],
    first: f64,
) -> f64 {
    start_on(to, radius, above, own, earlier, first, None).0
}

/// As [`start_over`], for a pocket that clears only what is left, with the
/// stock as the steps before left it and the depth of the level, `stock`:
/// at a level above, the stock may hold no material above it where the
/// tool's own sweeps and those of the tools before it have not cleared; and
/// the tool starts lower still, on the highest material over all it stands
/// over, where that is below the level so found, or below `first` where none
/// is, but never on the level itself. The stock's heights are asked, not
/// what is traced of them, which takes material thinner than two cells for
/// gone; where no cell's middle lies in more than a sliver of what is asked
/// of, nothing is known of it, and it is not counted as clear. With the
/// depth, the area over
/// which the stock was counted on where it was: the file is right only once
/// the steps that took that wood are done. With no stock, as
/// [`start_over`].
pub(super) fn start_on(
    to: &[Region],
    radius: f64,
    above: &[f64],
    own: &[(f64, &[Region])],
    earlier: &[(f64, &[Region])],
    first: f64,
    stock: Option<(&HeightMap, f64)>,
) -> (f64, Option<Vec<Region>>) {
    start_held(to, radius, above, own, earlier, first, stock, None)
}

/// How far what a tool sweeps may fall short of the rings it is sent round,
/// mm: the chords and arcs of the file leave them by up to
/// [`crate::geom::offset::ARC_TOLERANCE`], one way, and the rings of the
/// level it starts on may have been left the other way; and a hair.
const SWEPT_SHORT: f64 = 2.0 * crate::geom::offset::ARC_TOLERANCE + 0.001;

/// More points than this in what lies under one another at the levels are too
/// many to make one shape of at once: see [`union_by_twos`].
pub(super) const MANY_POINTS: usize = 2000;

/// What is left of `region` once each of `clips` is taken off it, one after
/// another.
fn less_each(region: &Region, clips: &[Region]) -> Vec<Region> {
    let mut left = vec![region.clone()];
    for clip in clips {
        if left.is_empty() {
            break;
        }
        left = left.iter().flat_map(|r| difference(r, std::slice::from_ref(clip))).collect();
    }
    left
}

/// As [`start_on`], and held strictly near the edge of a bound, outside
/// `inner`: there the tool starts on a level above only where all it stands
/// over, to its full radius, lies inside what was swept there drawn in by
/// [`SWEPT_SHORT`], with nothing given as slack. Past the bound of a pocket
/// held to faces the wood is never cut, and the levels' rings by it are not
/// the same rings: a level's plunge may stand a hair past what the level
/// above truly swept, beside wood as high as the stock's top. Inside
/// `inner`, the tool stands beside the part's walls, other parts and the
/// stock's edge, where every level's areas meet in the same rings, as for an
/// outline: there the slack holds, as it does for every outline.
#[allow(clippy::too_many_arguments)]
pub(super) fn start_held(
    to: &[Region],
    radius: f64,
    above: &[f64],
    own: &[(f64, &[Region])],
    earlier: &[(f64, &[Region])],
    first: f64,
    stock: Option<(&HeightMap, f64)>,
    inner: Option<&[Region]>,
) -> (f64, Option<Vec<Region>>) {
    let over = offset(to, radius - STANDS_WITHIN);
    if over.is_empty() {
        return (first, None);
    }
    // All the tool stands over near the bound's edge, to its full radius.
    let near: Vec<Region> = match inner {
        Some(inner) => offset(to, radius).iter().flat_map(|r| difference(r, inner)).collect(),
        None => Vec::new(),
    };
    // All of it: what the stock is asked about.
    let both: Vec<Region> = if near.is_empty() { Vec::new() } else { [over.as_slice(), &near].concat() };
    let stood: &[Region] = if near.is_empty() { &over } else { &both };
    let Some(within) = extent(stood) else {
        return (first, None);
    };
    let near_by = |r: &&Region| {
        extent(std::slice::from_ref(*r)).is_some_and(|b| b[0] <= within[2] && b[2] >= within[0] && b[1] <= within[3] && b[3] >= within[1])
    };
    // Over all the tool stands over, how high the stock stands, and how much
    // that is: asked once, whatever the level.
    let whole = stock.map(|(map, _)| (crate::ops::rest::highest(map, stood), total_area(stood)));
    // No material of the stock stands above the level at `depth`, where it
    // stands `top` high over so much: where no cell's middle lies in what is
    // more than a sliver, it is not known, and not clear.
    let clear = |top: Option<f64>, area: f64, depth: f64| match top {
        Some(top) => top <= -depth + crate::ops::rest::ON_THE_FLOOR,
        None => area < SLIVER_AREA,
    };
    // The deepest level above that holds, by the sweeps or by the stock.
    let mut found: (f64, Option<Vec<Region>>) = (first, None);
    for &depth in above.iter().rev() {
        let cleared: Vec<Region> = own
            .iter()
            .chain(earlier)
            .filter(|(at, _)| *at >= depth - 1e-6)
            .flat_map(|(_, swept)| swept.iter().filter(near_by).cloned())
            .collect();
        if cleared.is_empty() {
            if whole.is_some_and(|(top, area)| clear(top, area, depth)) && near.is_empty() {
                found = (depth, Some(over.clone()));
                break;
            }
            continue;
        }
        // A few are made one shape. Many, a level's under another's down the
        // walls of the part, take minutes to: they are taken off what the
        // tool stands over one after another, the widest first, until
        // nothing of it is left.
        let many = cleared.iter().flat_map(Region::rings).map(Vec::len).sum::<usize>() > MANY_POINTS;
        let cleared = match (many, near.is_empty()) {
            (false, _) => union(&cleared),
            (true, true) => cleared,
            (true, false) => union_by_twos(cleared.into_iter().map(|r| vec![r]).collect()),
        };
        let by_piece: Vec<Vec<Region>> =
            over.iter().map(|r| if many { less_each(r, &cleared) } else { difference(r, &cleared) }).collect();
        let mut left: f64 = by_piece.iter().map(|piece| total_area(piece)).sum();
        let mut pieces: Vec<Region> = by_piece.concat();
        // Near the bound's edge, nothing may be left at all.
        let mut short = 0.0;
        if !near.is_empty() {
            let truly = offset(&cleared, -SWEPT_SHORT);
            let out: Vec<Region> = near.iter().flat_map(|r| difference(r, &truly)).collect();
            short = total_area(&out);
            left += short;
            pieces.extend(out);
        }
        if left - short < SLIVER_AREA && short < 1e-6 {
            found = (depth, None);
            break;
        }
        if let Some((map, _)) = stock {
            if clear(crate::ops::rest::highest(map, &pieces), left, depth) {
                found = (depth, Some(pieces));
                break;
            }
        }
    }
    // On the highest material over all of it, where that is deeper still;
    // where no cell's middle lies in it, that is not known.
    if let (Some((_, level)), Some((Some(top), _))) = (stock, whole) {
        let below = ((-top * 100.0).floor() / 100.0).min(level - 0.05);
        if below > found.0 {
            return (below, Some(if near.is_empty() { over } else { both }));
        }
    }
    found
}

/// Where a tool goes at one area of one of its levels: the area, and the
/// places of its centre there, none where nothing it can reach is left.
type Goes = (Region, Vec<Region>);

/// For each area of each level but the first, which area of the level above
/// it lies in: the one it shares the most with. None where it shares less
/// than [`SLIVER_AREA`] with any, which rounding may make.
fn above_of(levels: &[Vec<Goes>]) -> Vec<Vec<Option<usize>>> {
    let mut out: Vec<Vec<Option<usize>>> = vec![vec![None; levels.first().map_or(0, Vec::len)]];
    for k in 1..levels.len() {
        let boxes: Vec<Option<[f64; 4]>> =
            levels[k - 1].iter().map(|(r, _)| extent(std::slice::from_ref(r))).collect();
        out.push(
            levels[k]
                .iter()
                .map(|(area, _)| {
                    let own = extent(std::slice::from_ref(area))?;
                    let mut best: Option<(usize, f64)> = None;
                    for (j, (above, _)) in levels[k - 1].iter().enumerate() {
                        let Some(b) = boxes[j] else { continue };
                        if b[0] > own[2] || own[0] > b[2] || b[1] > own[3] || own[1] > b[3] {
                            continue;
                        }
                        let shared = total_area(&intersection(area, std::slice::from_ref(above)));
                        if shared > SLIVER_AREA && best.is_none_or(|(_, most)| shared > most) {
                            best = Some((j, shared));
                        }
                    }
                    best.map(|(j, _)| j)
                })
                .collect(),
        );
    }
    out
}

/// The order the areas of a tool's levels are cut in, as (level, area): an
/// area, then every area of the next level that lies in it, each with all
/// that lies in it in turn, before the next area of the same level; so a
/// separate hollow is taken to its bottom before the next is begun. An area
/// that lies in none above is cut, with what lies in it, after the rest, in
/// the order of the levels.
fn tree_order(levels: &[Vec<Goes>]) -> Vec<(usize, usize)> {
    let above = above_of(levels);
    let mut below: Vec<Vec<Vec<usize>>> = levels.iter().map(|l| vec![Vec::new(); l.len()]).collect();
    let mut roots: Vec<(usize, usize)> = (0..levels.first().map_or(0, Vec::len)).map(|i| (0, i)).collect();
    let mut lost: Vec<(usize, usize)> = Vec::new();
    for k in 1..levels.len() {
        for (i, parent) in above[k].iter().enumerate() {
            match parent {
                Some(j) => below[k - 1][*j].push(i),
                None => lost.push((k, i)),
            }
        }
    }
    roots.extend(lost);
    let mut order = Vec::new();
    for root in roots {
        let mut stack = vec![root];
        while let Some((k, i)) = stack.pop() {
            order.push((k, i));
            if k + 1 < levels.len() {
                // The first of them on top, to be cut next.
                stack.extend(below[k][i].iter().rev().map(|&c| (k + 1, c)));
            }
        }
    }
    order
}

/// A pocket that clears down to the part: everything above the part inside
/// its outline and the ring round it, level by level, with the end mills in
/// the order given, each loaded once.
///
/// Each tool has its own levels, as its stepdown asks ([`crate::levels`]),
/// and cuts them from the top down, each from the floor of the level above
/// it to its own. What is left for it at a level is the level's area less
/// what each tool before it swept at its own shallowest level at or below
/// this one: that tool took everything above its floor there. So wherever a
/// tool comes down into a level, it or a tool before it has cleared the
/// material above the level above, and starting there holds. The areas are
/// taken as they lie in one another, a hollow to its bottom before the next.
///
/// Each level is cleared to its edge: there is no pass along the walls, and
/// the step's finishing allowance is not used. Each tool is held to its own
/// deepest level where it cuts, not to the pocket's depth.
///
/// One that clears only what is left, given the stock as the steps before it
/// left it, takes at each level also what the stock shows cut down to it
/// already as gone ([`crate::ops::rest::left_over`]): a tool goes only where
/// material is left for it after those steps and the tools before it. Each
/// area starts where no material of the stock stands above it over all the
/// tool stands over ([`start_on`]), and the file names the steps that took
/// the wood it counts on gone there. Its file run by itself starts from the
/// stock as it found it over the first level's area. Not given the stock, it
/// clears all of its levels, and says the stock is not known.
pub(super) fn down_to_the_part(
    ctx: &mut Context,
    down: &mut [DownTo],
    tool_ids: &[String],
    to_model: &crate::project::ToModel,
) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors.push("Choose an end mill for this pocket.".into());
        return None;
    }
    let rest = matches!(ctx.step.task, Task::Pocket { rest: true, .. });
    // Each tool with its row; its flutes are held to its own levels below.
    let deepest = ctx.depth;
    ctx.depth = 0.0;
    let found: Vec<_> = tool_ids
        .iter()
        .map(|id| ctx.tool(Some(id), ToolKind::FlatEnd, "an end mill"))
        .collect();
    ctx.depth = deepest;
    let end_mills: Vec<(&Tool, CuttingSettings)> = found.into_iter().collect::<Option<_>>()?;
    if down.is_empty() {
        ctx.errors.push("Choose a part's outline to clear down to the part.".into());
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // Each tool's levels, of each outline.
    let depths: Vec<Vec<Vec<f64>>> = end_mills
        .iter()
        .map(|(_, cutting)| down.iter().map(|part| part.levels.depths(cutting.stepdown)).collect())
        .collect();
    for ((tool, cutting), its) in end_mills.iter().zip(&depths) {
        let most = its.iter().map(Vec::len).max().unwrap_or(0);
        if its.iter().all(Vec::is_empty) {
            ctx.errors.push(format!(
                "\"{}\" is set to a stepdown of {} mm, which gives no levels to clear down to the part.",
                tool.name,
                num(cutting.stepdown)
            ));
        } else if most > MOST_LEVELS {
            ctx.errors.push(format!(
                "\"{}\" would go down in {most} levels at a stepdown of {} mm: at most {MOST_LEVELS} are made. Give it a larger stepdown.",
                tool.name,
                num(cutting.stepdown)
            ));
        }
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // The stock as the steps before left it, for one that clears only what
    // is left.
    let stock: Option<&HeightMap> = match (rest, ctx.stock) {
        (true, Some(OnStock { map, .. })) => Some(map),
        (true, None) => {
            ctx.warnings.push(REST_NOT_KNOWN.into());
            None
        }
        (false, _) => None,
    };
    // What the stock shows cut down to each level already, of each outline,
    // by the depth's bits: the tools share the flat levels.
    let mut cut_already: HashMap<(usize, u64), Vec<Region>> = HashMap::new();
    // The stock showed something cut down to a level somewhere.
    let mut seen_gone = false;
    // Where a tool starts on what the stock shows gone, deeper than its own
    // sweeps and those of the tools before it would let it: over what, and
    // how deep.
    let mut counted_on: Vec<(Vec<Region>, f64)> = Vec::new();
    // Some tool fits somewhere in the pocket.
    let mut any_fits = false;
    // What is said of each tool that is not used.
    let mut unused: Vec<String> = Vec::new();
    let total: usize = depths.iter().flatten().map(Vec::len).sum();
    let mut done = 0;
    progress::report(Stage::Paths, done, total);

    let ramp = ctx.ramp_slope();
    let setup = ctx.setup();
    let mut path = ctx.path();
    let counted = path.helices();
    let mut number = ctx.project.machine.first_tool;
    let mut tools: Vec<ProgramTool> = Vec::new();
    // What each tool swept at each of its levels, of each outline.
    let mut swept: Vec<Vec<Vec<Vec<Region>>>> = Vec::new();
    // The levels each tool cut, by its name.
    let mut cut_by: Vec<(&str, usize)> = Vec::new();
    // Held to faces, what guards a tool coming down fast onto a level above
    // from the wood past the bound, which is never cut: the stair keeps each
    // level within its bound further than every level cut before it
    // ([`BOUND_STAIR`]), and the start is held strictly ([`start_held`]).
    // While the stair holds, the strict start finds the levels above clear
    // as the usual one would; past its cap, where the levels share one
    // bound, the strict start alone does, and the tool starts higher. Beside
    // the part's walls, other parts and the stock's edge, every level's
    // areas meet in the same rings, as for an outline.
    // Where the strict start holds: outside what lies further within the
    // faces grown by the widest tool than the stair ever draws a level in,
    // and the swept short. Out to the bound past that, a quarter of the
    // tool wider, the levels' rings beside the part and its waste are not
    // all the same rings either, and it is held strictly there too.
    let inner: Vec<Option<Vec<Region>>> = down
        .iter()
        .map(|part| match &part.slack {
            Some(slack) if held_strictly() => Some(offset(slack, -(part.reach / 4.0 + SWEPT_SHORT + 0.01))),
            _ => None,
        })
        .collect();
    for (t, (tool, cutting)) in end_mills.iter().enumerate() {
        // Where it goes, worked out before it cuts: it hangs only on the
        // tools before it, and on the steps before where it clears only
        // what is left.
        let mut goes: Vec<Vec<Vec<Goes>>> = Vec::with_capacity(down.len());
        for (s, part) in down.iter_mut().enumerate() {
            let mut levels: Vec<Vec<Goes>> = Vec::with_capacity(depths[t][s].len());
            // Held to faces, each level of each tool within the bound by a
            // stair more than every one cut before it.
            let most = depths.iter().map(|its| its[s].len()).max().unwrap_or(0);
            for (k, &depth) in depths[t][s].iter().enumerate() {
                let mut before: Vec<Region> = (0..t)
                    .filter_map(|u| {
                        let j = depths[u][s].iter().position(|&e| e >= depth - 1e-6)?;
                        Some(swept[u][s][j].clone())
                    })
                    .flatten()
                    .collect();
                let kept = part.kept_within(depth, t * most + k + 1);
                if let Some(map) = stock {
                    let already = cut_already
                        .entry((s, depth.to_bits()))
                        .or_insert_with(|| crate::ops::rest::left_over(map, &kept, depth).gone);
                    if !already.is_empty() {
                        seen_gone = true;
                        before.extend(already.iter().cloned());
                    }
                }
                let gone = if before.is_empty() { before } else { union(&before) };
                levels.push(
                    kept.into_iter()
                        .map(|area| {
                            let to = centres(std::slice::from_ref(&area), &gone, tool.diameter);
                            (area, to)
                        })
                        .collect(),
                );
            }
            goes.push(levels);
        }
        let mut deepest_cut: Option<f64> = None;
        for (s, levels) in goes.iter().enumerate() {
            for (k, level) in levels.iter().enumerate() {
                if level.iter().any(|(_, to)| !to.is_empty()) {
                    deepest_cut = Some(deepest_cut.map_or(depths[t][s][k], |m: f64| m.max(depths[t][s][k])));
                }
            }
        }
        // Each level is said done once its last area is cut: cutting is
        // the slow part, not working out where.
        let mut left_at: Vec<Vec<usize>> = goes
            .iter()
            .map(|levels| levels.iter().map(|level| level.iter().filter(|(_, to)| !to.is_empty()).count()).collect())
            .collect();
        let empty = left_at.iter().flatten().filter(|&&n| n == 0).count();
        if empty > 0 {
            done += empty;
            progress::report(Stage::Paths, done, total);
        }
        let Some(deepest_cut) = deepest_cut else {
            let fits = goes
                .iter()
                .flatten()
                .flatten()
                .any(|(area, _)| !offset(std::slice::from_ref(area), -tool.diameter / 2.0).is_empty());
            any_fits |= fits;
            unused.push(if fits && stock.is_some() {
                format!(
                    "\"{}\" finds nothing left to cut in the pocket after the steps before and the tools before it, so it is not used.",
                    tool.name
                )
            } else if fits {
                format!(
                    "\"{}\" finds nothing left to cut in the pocket after the tools before it, so it is not used. Put larger tools first.",
                    tool.name
                )
            } else {
                format!(
                    "\"{}\" ({} mm) is too wide to fit anywhere in the pocket, so it is not used.",
                    tool.name,
                    num(tool.diameter)
                )
            });
            swept.push(depths[t].iter().map(|its| vec![Vec::new(); its.len()]).collect());
            continue;
        };
        if let Some(flutes) = tool.flute_length.filter(|&flutes| deepest_cut > flutes) {
            ctx.errors.push(format!(
                "The cut goes {} mm deep, but the cutting edges of \"{}\" are only {} mm long.",
                num(deepest_cut),
                tool.name,
                num(flutes)
            ));
        }
        path.start_tool(number, cutting.rpm);
        let mut its: Vec<Vec<Vec<Region>>> = Vec::new();
        let mut levels_cut: Vec<f64> = Vec::new();
        for (s, levels) in goes.iter().enumerate() {
            let at = &depths[t][s];
            let mut by_level: Vec<Vec<Region>> = vec![Vec::new(); at.len()];
            // What the tools before it swept, each at its depth.
            let earlier: Vec<(f64, &[Region])> = (0..t)
                .flat_map(|u| depths[u][s].iter().zip(&swept[u][s]).map(|(&d, r)| (d, &r[..])))
                .collect();
            for (k, i) in tree_order(levels) {
                let to = &levels[k][i].1;
                if to.is_empty() {
                    continue;
                }
                let own: Vec<(f64, &[Region])> = at.iter().zip(&by_level).map(|(&d, r)| (d, &r[..])).collect();
                let on_stock = stock.map(|map| (map, at[k]));
                let (start, counted) =
                    start_held(to, tool.diameter / 2.0, &at[..k], &own, &earlier, to_model.start, on_stock, inner[s].as_deref());
                counted_on.extend(counted.map(|over| (over, start)));
                let params = ClearParams {
                    start,
                    helix: setup.helix,
                    ..clear_params(tool, cutting, at[k], ramp)
                };
                let reached = match ctx.pattern {
                    Pattern::Offset => clear_centres(&mut path, to, &params),
                    Pattern::Raster => raster_centres(&mut path, to, &params, true, ctx.direction),
                };
                by_level[k].extend(reached);
                left_at[s][k] -= 1;
                if left_at[s][k] == 0 {
                    done += 1;
                    progress::report(Stage::Paths, done, total);
                }
                if !levels_cut.iter().any(|d| (d - at[k]).abs() < 1e-6) {
                    levels_cut.push(at[k]);
                }
            }
            its.push(by_level.into_iter().map(|r| if r.is_empty() { r } else { union(&r) }).collect());
        }
        swept.push(its);
        cut_by.push((tool.name.as_str(), levels_cut.len()));
        tools.push(ProgramTool {
            number,
            tool: (*tool).clone(),
        });
        number += 1;
    }
    // Where it clears only what is left and the stock is known, nothing it
    // can reach is left: no tool is loaded, and the file has no moves.
    let nothing_left = tools.is_empty() && any_fits;
    let (nothing_left, cell) = match stock {
        Some(map) if nothing_left => (true, map.cell),
        Some(map) => (false, map.cell),
        None => (false, 0.0),
    };
    if nothing_left {
        let said = "finds nothing left to cut";
        unused.retain(|w| !w.contains(said));
    }
    ctx.warnings.extend(unused);
    if !ctx.errors.is_empty() {
        return None;
    }
    // Its file run by itself starts from the stock as the steps before left
    // it, over the first level's area and a little over for the grid; and
    // with the material above the start gone over that area, and no wider:
    // beside it the part may stand above the start.
    // Only where it is wanted: a step that does neither is made as it was.
    let first: Vec<Region> = if to_model.start > 0.0 || stock.is_some() {
        down.iter_mut().flat_map(|part| part.kept(to_model.start + 1e-4)).collect()
    } else {
        Vec::new()
    };
    let first = if first.is_empty() { first } else { union(&first) };
    let gone = (to_model.start > 0.0 && !first.is_empty()).then(|| Gone::over(&first, to_model.start));
    let found = stock
        .filter(|_| !first.is_empty())
        .and_then(|map| Heights::of(map, &union(&offset(&first, 2.0 * map.cell))))
        .map(Gone::as_left);
    let gone = match (gone, found) {
        (Some(gone), Some(found)) => Some(gone.and(found)),
        (gone, found) => gone.or(found),
    };
    if nothing_left {
        ctx.warnings.push(rest_nothing_left(cell));
        return Some(Cut {
            tools,
            moves: Vec::new(),
            through: 0.0,
            gone,
            ..Cut::default()
        });
    }
    if seen_gone {
        ctx.notes.push(rest_thin(cell));
    }
    // The steps that took the wood it starts on, once for each depth.
    let mut by_depth: Vec<(f64, Vec<Region>)> = Vec::new();
    for (over, start) in counted_on {
        match by_depth.iter_mut().find(|(at, _)| at.to_bits() == start.to_bits()) {
            Some((_, all)) => all.extend(over),
            None => by_depth.push((start, over)),
        }
    }
    let counted_on: Vec<(Vec<Region>, f64)> = by_depth.into_iter().map(|(start, over)| (union(&over), start)).collect();
    run_after_over(ctx, &counted_on);
    let Some(smallest) = end_mills
        .iter()
        .filter(|(tool, _)| tools.iter().any(|t| t.tool.id == tool.id))
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
    else {
        let smallest = end_mills.iter().map(|(t, _)| *t).min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    };
    // Where the part is open to the side, the smallest goes last into where
    // its open edges meet its walls, and leaves material on it there with a
    // ring narrower than its radius.
    let margin = ctx.step.from_model.as_ref().map_or(0.0, |tie| tie.margin);
    let radius = smallest.diameter / 2.0;
    for part in down.iter().filter(|part| part.open) {
        if margin > 0.0 && radius > margin + 1e-9 {
            let warning = format!(
                "The radius of \"{}\" is {} mm, and Clear round the part is only {} mm at {}: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool.",
                smallest.name,
                num(radius),
                num(margin),
                part.said()
            );
            if !ctx.warnings.contains(&warning) {
                ctx.warnings.push(warning);
            }
        }
    }
    // Held to faces, what is left over a face past the stairs of the levels.
    for (s, part) in down.iter_mut().enumerate().filter(|(_, part)| !part.slopes.is_empty()) {
        let went: Vec<super::slopes_left::Went> = end_mills
            .iter()
            .enumerate()
            .map(|(t, (tool, cutting))| super::slopes_left::Went {
                tool,
                stepdown: cutting.stepdown,
                own: ctx.step.cut_overrides.get(&tool.id).is_some_and(|c| c.stepdown.is_some()),
                depths: &depths[t][s],
                swept: &swept[t][s],
            })
            .collect();
        let mut already: Vec<(f64, &[Region])> = cut_already
            .iter()
            .filter(|((of, _), _)| *of == s)
            .map(|((_, bits), gone)| (f64::from_bits(*bits), &gone[..]))
            .collect();
        already.sort_by(|a, b| a.0.total_cmp(&b.0));
        for warning in super::slopes_left::left_over(&part.slopes, &mut part.levels, &went, &already, stock) {
            if !ctx.warnings.contains(&warning) {
                ctx.warnings.push(warning);
            }
        }
    }
    ctx.notes.push(match cut_by.as_slice() {
        [(_, levels)] => format!(
            "Cleared down to the part in {levels} levels, each to its edge: there is no finishing pass along the walls."
        ),
        several => format!(
            "Cleared down to the part in {}, each to its edge: there is no finishing pass along the walls.",
            several
                .iter()
                .enumerate()
                .map(|(i, (name, levels))| if i == 0 {
                    format!("{levels} levels of \"{name}\"")
                } else {
                    format!("{levels} of \"{name}\"")
                })
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    });
    ctx.helices.add(path.helices().since(counted));
    // Level by level, not all at once: see there.
    let cleared = union_by_twos(swept.into_iter().flatten().flatten().collect());
    Some(Cut {
        tools,
        moves: path.finish(),
        cuttable: outlines(&cleared),
        pocket: cleared,
        through: 0.0,
        gone,
        ..Cut::default()
    })
}
