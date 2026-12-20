use super::*;

/// The outer edges of the outlines of the parts in the drawing, of the part
/// `model` or of every other part: a part's outline is its outer edge alone,
/// whatever ways through it there are.
pub(super) fn outlines_of(design: &crate::project::Design, model: u32, same: bool) -> Vec<Region> {
    design
        .regions
        .iter()
        .filter(|r| {
            r.feature.as_ref().is_some_and(|f| {
                (f.model == model) == same && f.kind == FeatureKind::Outline && !f.lost
            })
        })
        .map(|r| Region::new(r.outer.clone()))
        .collect()
}

/// The bands of a pocket or a contour tied to the model, from where to where
/// it cuts each of its shapes, and what is to be said of them: the shapes
/// cut alike gathered in one band, the bands the shallowest first, then by
/// depth, those right through the stock last, and of those the ones cut
/// inside their shapes before the ones cut outside, so that a window is cut
/// out before the part round it is cut free. Fails with what cannot be cut
/// as the step asks.
///
/// A part's outline is cut round its outer edge alone: a way through it is a
/// shape of its own, cut when it is chosen.
///
/// The waste an open area runs into is taken as far as the stock's edge
/// only, past which is air, and is kept off every other part. Where the
/// step keeps the tool inside the part, an open area is cut off at the
/// part's outline as well, a shape of the same part in the drawing.
///
/// A shape with nothing to cut is left out, with a warning; the step is
/// refused when it has nothing else.
pub(super) fn tied_bands(
    project: &Project,
    step: &Step,
    cuts: &[crate::heights::ShapeCut],
    through_cut: f64,
) -> Result<(Vec<Band>, Vec<String>), Vec<String>> {
    let Some(design) = &project.design else {
        return Ok((Vec::new(), Vec::new()));
    };
    let thickness = project.base.thickness;
    let tie = step.from_model.clone().unwrap_or_default();
    let (width, height) = design.placed_size();
    let stock = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    let on_the_stock = |q: &Point| [q[0].clamp(0.0, width), q[1].clamp(0.0, height)];
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    // Each shape left out, and why: it has nothing to cut, or nothing of it
    // is left once it is kept where the tool may go.
    let mut nothing: Vec<String> = Vec::new();
    // The shapes of the part that reach past the stock's edge.
    let mut past_the_edge: Vec<Named> = Vec::new();
    let names = LevelNames::of(project, step);
    let within_the_stock = |regions: &[Region]| -> Vec<Region> {
        regions
            .iter()
            .flat_map(|r| intersection(r, std::slice::from_ref(&stock)))
            .map(|r| {
                Region::with_holes(
                    r.outer.iter().map(on_the_stock).collect(),
                    r.holes
                        .iter()
                        .map(|h| h.iter().map(on_the_stock).collect())
                        .collect(),
                )
            })
            .filter(|r| r.area() > SLIVER_AREA)
            .collect()
    };
    // Each band, with its shapes' areas as yet apart.
    let mut bands: Vec<Band> = Vec::new();
    for cut in cuts {
        let Some(feature) = design
            .regions
            .iter()
            .find(|r| r.id == cut.shape)
            .and_then(|r| r.feature.as_ref())
        else {
            continue;
        };
        if let Some(why) = &cut.nothing_to_cut {
            nothing.push(format!("{why} It is left out."));
            continue;
        }
        // A pocket on the part's outline: each area it keeps, a band of its
        // own heights, the open ones run into the ring of waste round it.
        if feature.kind == FeatureKind::Outline && matches!(step.task, Task::Pocket { .. }) {
            let areas = match crate::heights::outline_areas(project, step, cut.shape, feature, tie.leave) {
                Ok(areas) => areas,
                Err(e) => {
                    errors.push(e);
                    continue;
                }
            };
            // The pieces of an area split by height, all cleared alike,
            // cut as the area whole: as it was cut before it was split.
            // A piece cut alone runs out through its mouths into the pieces
            // beyond them cleared as deep (mouths.rs).
            let joined = crate::pieces::joined_alike(areas.clone(), &feature.areas);
            let asked: Vec<Region> = joined.iter().map(|(area, _)| area.region.clone()).collect();
            let (areas, also): (Vec<crate::heights::AreaCut>, Vec<Vec<String>>) =
                super::mouths::through_mouths(project, step, cut.shape, feature, &areas, joined).into_iter().unzip();
            // What each piece took in past its mouths, only to run out into.
            let run_out: Vec<Vec<Region>> = areas.iter().zip(&asked).map(|(area, asked)| difference(&area.region, std::slice::from_ref(asked))).collect();
            let own: Vec<Region> = design
                .placed_regions(&[cut.shape])
                .into_iter()
                .map(|r| Region::new(r.outer))
                .collect();
            let margin = tie.margin;
            // The other parts stand where they stand: neither the areas nor
            // the ring go into them.
            let others = other_outlines(design, cut.shape);
            let mut ring: Vec<Region> = if margin > 0.0 && areas.iter().any(|a| a.open) {
                offset(&own, margin)
                    .iter()
                    .flat_map(|r| difference(r, &own))
                    .flat_map(|r| difference(&r, &others))
                    .collect()
            } else {
                Vec::new()
            };
            // Of some levels picked, the ring beside those open alone; the
            // levels not picked are left as they stand, and the material round
            // them with them.
            if tie.levels_of(cut.shape).is_some() && !ring.is_empty() {
                ring = beside_open_edges(&ring, &own, &areas, margin);
            }
            let lost = crate::heights::lost_levels(step, cut.shape, feature);
            if !lost.is_empty() {
                warnings.push(crate::heights::lost_levels_said(cut.shape, lost.len()));
            }
            // A level of which what is typed leaves nothing. One the part
            // has nothing of is left out without a word, as ever.
            for level in cut.levels.iter().filter(|level| level.by_typing) {
                nothing.extend(level.nothing_to_cut.iter().map(|why| format!("{why} It is left out.")));
            }
            for ((area, also), run_out) in areas.into_iter().zip(also).zip(run_out) {
                let key = Some(area.key.clone()).filter(|key| !key.is_empty());
                let floor = feature.areas.iter().find(|a| a.key == area.key).map_or(thickness, |a| a.floor);
                // Of a level that nothing is left of, as it lies.
                let mut left_out = |wholly: &str| {
                    let said = match &key {
                        Some(key) => format!(
                            "{} lies wholly {wholly}, so it is not cut.",
                            crate::heights::capital(&names.with_its_depth(cut.shape, key, thickness - floor))
                        ),
                        None => format!("Of shape {}, the part's outline, an area lies wholly {wholly}, so it is not cut.", cut.shape),
                    };
                    if !nothing.contains(&said) {
                        nothing.push(said);
                    }
                };
                let open = area.open && !ring.is_empty();
                let mut written = if others.is_empty() {
                    vec![area.region]
                } else {
                    difference(&area.region, &others)
                        .into_iter()
                        .filter(|r| r.area() > SLIVER_AREA)
                        .collect()
                };
                if written.is_empty() {
                    left_out("under another part");
                    continue;
                }
                if open {
                    written.extend(ring.iter().cloned());
                    written = union(&written);
                }
                let whole = total_area(&written);
                let regions = within_the_stock(&written);
                if regions.is_empty() {
                    left_out("outside the stock");
                    continue;
                }
                let past = (cut.shape, key.clone());
                if !open && whole - total_area(&regions) > SLIVER_AREA && !past_the_edge.contains(&past) {
                    past_the_edge.push(past);
                }
                let open_run = open.then(|| OpenRun {
                    shape: (cut.shape, Some(area.key.clone()).filter(|key| !key.is_empty())),
                    margin: true,
                    open: margin,
                    written,
                    outline: own.clone(),
                    cut: regions.clone(),
                });
                // Not as one right through, also where it is typed so: those
                // go last, and it is to be cut before the levels in it that
                // start lower down.
                let (shape, depth) = (cut.shape, area.depth);
                let at = add_to_bands(&mut bands, shape, regions, area.start, depth, false, Side::Inside, open_run, Some((depth, area.key)));
                // The other levels of an area joined again are cut in its band too.
                bands[at].levels.extend(also.iter().skip(1).map(|key| (shape, key.clone())));
                bands[at].run_out.extend(run_out);
                // The ring of waste is cleared, not asked: what the tool
                // leaves of it is not the part's, and not said to be left.
                if open {
                    bands[at].run_out.extend(ring.iter().cloned());
                }
            }
            continue;
        }
        let mut regions = design.placed_regions(&[cut.shape]);
        if feature.kind == FeatureKind::Outline {
            regions = regions.into_iter().map(|r| Region::new(r.outer)).collect();
        }
        let mut open_run = None;
        if let Some(margin) = feature.open {
            let written = regions.clone();
            let outline = outlines_of(design, feature.model, true);
            let inside = tie.margin == 0.0;
            if inside {
                if outline.is_empty() {
                    errors.push(format!(
                        "Shape {} runs past the part's open edges, and the step keeps the tool inside the part, but the part's outline is not in the drawing to keep it to: write the part's shapes anew (in Edit, with the part selected: Its file, Write the shapes anew), or set Clear round the part to more than 0.",
                        cut.shape
                    ));
                    continue;
                }
                regions = regions
                    .iter()
                    .flat_map(|r| intersection(r, &outline))
                    .collect();
            }
            let others = outlines_of(design, feature.model, false);
            if !others.is_empty() {
                regions = regions
                    .iter()
                    .flat_map(|r| difference(r, &others))
                    .collect();
            }
            regions = within_the_stock(&regions);
            if regions.is_empty() {
                nothing.push(format!(
                    "Nothing is left of shape {} once it is kept within the stock{} and off the other parts, so it is not cut.",
                    cut.shape,
                    if inside { " and the part's outline" } else { "" }
                ));
                continue;
            }
            if !inside {
                open_run = Some(OpenRun {
                    shape: (cut.shape, None),
                    margin: false,
                    open: margin,
                    written,
                    outline,
                    cut: regions.clone(),
                });
            }
        }
        // Every shape but the outline is cut within the stock alone, past
        // which is air: so the bands of one step all end at its edge alike,
        // and none goes past it where one round it was kept from cutting.
        // The outline is cut round outside, wherever it runs.
        if feature.open.is_none() && feature.kind != FeatureKind::Outline {
            let whole = total_area(&regions);
            regions = within_the_stock(&regions);
            if regions.is_empty() {
                nothing.push(format!(
                    "Nothing of shape {} lies within the stock, so it is not cut.",
                    cut.shape
                ));
                continue;
            }
            if whole - total_area(&regions) > SLIVER_AREA {
                past_the_edge.push((cut.shape, None));
            }
        }
        if regions.is_empty() {
            continue;
        }
        let start = cut.start;
        // Right through as the part has it, the step's through cut past the
        // bottom; or to a depth typed for the shape, through or not.
        let depth = cut.depth.unwrap_or(thickness + through_cut);
        let side = cut.side.unwrap_or(Side::Inside);
        add_to_bands(&mut bands, cut.shape, regions, start, depth, cut.through, side, open_run, None);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // With nothing else to cut, what was left out is why nothing is.
    if bands.is_empty() && !nothing.is_empty() {
        return Err(nothing
            .into_iter()
            .map(|why| why.trim_end_matches(" It is left out.").to_string())
            .collect());
    }
    if !past_the_edge.is_empty() {
        warnings.push(format!(
            "{} past the edge of the stock: what of {} lies outside it is not cut.",
            crate::heights::capital(&names.named(&past_the_edge, "reaches", "reach")),
            if names.count(&past_the_edge) == 1 { "it" } else { "them" }
        ));
    }
    warnings.extend(nothing);
    for band in &mut bands {
        band.regions = union(&band.regions);
    }
    let outside = |b: &Band| b.through && b.side != Side::Inside;
    bands.sort_by(|a, b| {
        a.through
            .cmp(&b.through)
            .then(outside(a).cmp(&outside(b)))
            .then(a.start.total_cmp(&b.start))
            .then(a.depth.total_cmp(&b.depth))
    });
    if matches!(step.task, Task::Pocket { .. }) {
        through_before_what_lies_in_it(&mut bands);
    }
    Ok((bands, warnings))
}

/// Puts each band of a pocket that goes right through before the first band
/// that lies in it, starts below where it does, and that no band before it
/// clears down to there: a wide hole typed right through, with a narrower one
/// in its floor. Last, as a band right through goes otherwise, it would
/// leave its own material standing where the other's tool comes fast down.
fn through_before_what_lies_in_it(bands: &mut Vec<Band>) {
    for at in 0..bands.len() {
        if !bands[at].through {
            continue;
        }
        let first = (0..at).find(|&i| {
            bands[i].start > bands[at].start + 1e-9
                && uncovered(bands, i, true)
                    .iter()
                    .flat_map(|r| intersection(r, &bands[at].regions))
                    .map(|r| r.area())
                    .sum::<f64>()
                    > SLIVER_AREA
        });
        if let Some(first) = first {
            let band = bands.remove(at);
            bands.insert(first, band);
        }
    }
}

/// Adds a shape's areas, cut from `start` to `depth`, to the band of those
/// heights and side, or to a new one. `within`: of an area a pocket on the
/// part's outline clears, how deep it ends, and which level it is. Gives
/// the place of the band they went into.
#[allow(clippy::too_many_arguments)]
fn add_to_bands(
    bands: &mut Vec<Band>,
    shape: u32,
    regions: Vec<Region>,
    start: f64,
    depth: f64,
    through: bool,
    side: Side,
    open_run: Option<OpenRun>,
    within: Option<(f64, String)>,
) -> usize {
    let level = within.as_ref().map(|(_, key)| (shape, key.clone()));
    let alike = |b: &Band| {
        b.through == through
            && (b.start - start).abs() < 1e-9
            && (b.depth - depth).abs() < 1e-9
            && b.side == side
    };
    match bands.iter().position(alike) {
        Some(at) => {
            let band = &mut bands[at];
            if !band.shapes.contains(&shape) {
                band.shapes.push(shape);
            }
            band.regions.extend(regions.iter().cloned());
            band.parts.push((shape, regions, within));
            band.levels.extend(level);
            band.open.extend(open_run);
            at
        }
        None => {
            bands.push(Band {
                shapes: vec![shape],
                regions: regions.clone(),
                start,
                depth,
                through,
                side,
                parts: vec![(shape, regions, within)],
                levels: level.into_iter().collect(),
                open: open_run.into_iter().collect(),
                run_out: Vec::new(),
            });
            bands.len() - 1
        }
    }
}

/// How far past the outline an open area's edge is looked for, mm: more than
/// the thinning of the area and of the outline, each written apart, leaves
/// between them, and less than any wall the tool is to keep off.
const OPEN_EDGE: f64 = 0.02;

/// Of the ring of waste round a part's outline `own`, what lies beside the
/// edges of the open `areas`, where they run out to the outline: within
/// `margin` of where each crosses it. The ring beside a wall stays, as the
/// material above a level not cleared does.
fn beside_open_edges(ring: &[Region], own: &[Region], areas: &[crate::heights::AreaCut], margin: f64) -> Vec<Region> {
    let open: Vec<Region> = areas.iter().filter(|a| a.open).map(|a| a.region.clone()).collect();
    let edges: Vec<Region> = offset(&open, OPEN_EDGE)
        .iter()
        .flat_map(|r| difference(r, own))
        .collect();
    if edges.is_empty() {
        return Vec::new();
    }
    let near = offset(&edges, margin);
    ring.iter()
        .flat_map(|r| intersection(r, &near))
        .filter(|r| r.area() > SLIVER_AREA)
        .collect()
}

/// The outer edges of the outlines of every part in the drawing but the
/// outline `shape`: of the other parts, and of the other bodies of its own.
pub(super) fn other_outlines(design: &crate::project::Design, shape: u32) -> Vec<Region> {
    design
        .regions
        .iter()
        .filter(|r| {
            r.id != shape
                && r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Outline && !f.lost)
        })
        .flat_map(|r| design.placed_regions(&[r.id]))
        .map(|r| Region::new(r.outer))
        .collect()
}

/// For a step tied to the model, what is to be gone before it runs: the
/// material above its shapes that start below the surface and that no band
/// before them in the step clears. None when there is none.
pub(super) fn material_above(project: &Project, step: &Step, bands: &[Band]) -> Option<String> {
    let clears_areas = matches!(step.task, Task::Pocket { .. });
    let below: Vec<(f64, Vec<Named>)> = bands
        .iter()
        .enumerate()
        .filter(|(i, band)| band.start > 0.0 && !uncovered(bands, *i, clears_areas).is_empty())
        .map(|(_, band)| (band.start, band.named()))
        .collect();
    let all = bands.iter().map(|b| b.named().len()).sum();
    material_above_shapes(project, step, &below, all)
}

/// What is to be gone before a step tied to the model runs: the material above
/// `below`, each shape, or level of a part's outline, that starts below the
/// surface with how deep, of `all` those the step cuts. None when there are
/// none.
pub(super) fn material_above_shapes(project: &Project, step: &Step, below: &[(f64, Vec<Named>)], all: usize) -> Option<String> {
    let names = LevelNames::of(project, step);
    // Each depth, with the shapes that start there.
    let mut starts: Vec<(f64, Vec<Named>)> = Vec::new();
    for (start, its) in below {
        match starts.iter_mut().find(|(s, _)| (s - start).abs() < 1e-9) {
            Some((_, shapes)) => shapes.extend(its.iter().cloned()),
            None => starts.push((*start, its.clone())),
        }
    }
    let design = project.design.as_ref()?;
    // Whether a shape begins at the top of its part.
    let at_the_top = |(id, level): &Named| {
        let feature = design
            .regions
            .iter()
            .find(|r| r.id == *id)
            .and_then(|r| r.feature.as_ref());
        feature.is_some_and(|f| {
            let part = design.models.iter().find(|m| m.id == f.model);
            let top = match level {
                Some(key) => f.areas.iter().find(|a| a.key == *key).and_then(|a| a.top),
                None => f.top,
            };
            match (top, part) {
                (Some(top), Some(part)) => (top - (part.lift + part.size[2])).abs() < 1e-6,
                _ => false,
            }
        })
    };
    match starts.as_slice() {
        [] => None,
        [(start, shapes)] if shapes.iter().all(at_the_top) => {
            let all = all == shapes.len();
            Some(format!(
                "Run this after the material above {} mm is gone: {} at the part's top.",
                num(*start),
                if all {
                    "its shapes start".to_string()
                } else {
                    names.named(shapes, "starts", "start")
                }
            ))
        }
        [(start, shapes)] => Some(format!(
            "Run this after the material above {} mm is gone over {}, where {}.",
            num(*start),
            names.list(shapes),
            if names.count(shapes) == 1 { "it starts" } else { "they start" }
        )),
        several => Some(format!(
            "Run this after the material above its shapes is gone: {}.",
            several
                .iter()
                .map(|(start, shapes)| format!("{} mm over {}", num(*start), names.list(shapes)))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// A shape of a drilling or a chamfer tied to the model: where it lies,
/// what the model says of it, and from where to where the step cuts it.
#[derive(Debug, Clone)]
pub(super) struct TiedShape {
    pub(super) shape: u32,
    /// Where it lies on the stock.
    pub(super) region: Region,
    pub(super) feature: crate::project::Feature,
    pub(super) cut: crate::heights::ShapeCut,
    /// Of an edge along part of its rim: the stretch of its outline it runs
    /// along, as it lies on the stock.
    pub(super) stretch: Option<crate::edges::Stretch>,
}

/// The shapes of a drilling or a chamfer tied to the model, one by one, and
/// what is to be said of them. A shape with nothing to cut, and one that
/// lies outside the stock (a hole whose centre does, an edge wholly), is
/// left out with a word; the step is refused when nothing else is left.
pub(super) fn tied_shapes(
    project: &Project,
    step: &Step,
    cuts: &[crate::heights::ShapeCut],
) -> Result<(Vec<TiedShape>, Vec<String>), Vec<String>> {
    let Some(design) = &project.design else {
        return Ok((Vec::new(), Vec::new()));
    };
    let (width, height) = design.placed_size();
    let stock = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    // A thread's hole is taken as a drilling's.
    let drilling = matches!(step.task, Task::Drill { .. } | Task::Thread { .. });
    let threading = matches!(step.task, Task::Thread { .. });
    let mut shapes: Vec<TiedShape> = Vec::new();
    let mut nothing: Vec<String> = Vec::new();
    let mut past_the_edge: Vec<u32> = Vec::new();
    for cut in cuts {
        let Some(feature) = design
            .regions
            .iter()
            .find(|r| r.id == cut.shape)
            .and_then(|r| r.feature.clone())
        else {
            continue;
        };
        if let Some(why) = &cut.nothing_to_cut {
            nothing.push(format!("{why} It is left out."));
            continue;
        }
        let Some(region) = design.placed_regions(&[cut.shape]).into_iter().next() else {
            continue;
        };
        // An edge along part of its rim lies where its band does. One whose
        // stretch is not on its outline is refused: cut all round, it would
        // cut the rim the part has sharp.
        let partial = feature.edge.is_some_and(|e| e.along.is_some());
        let stretch = partial
            .then(|| design.placed_along(cut.shape))
            .flatten()
            .map(|points| crate::edges::Stretch { points });
        if partial && stretch.is_none() {
            return Err(vec![format!(
                "The stretch of shape {} does not lie on its outline, so it cannot be cut along it.",
                cut.shape
            )]);
        }
        let lies: Vec<Region> = match (&stretch, feature.edge) {
            (Some(stretch), Some(edge)) => {
                let band: Vec<Region> = union(&stretch.band(&region, edge.side, cut.width.unwrap_or(edge.width).max(edge.width)))
                    .into_iter()
                    .filter(|r| r.area() > SLIVER_AREA)
                    .collect();
                if band.is_empty() {
                    return Err(vec![format!(
                        "Shape {} has no band beside its stretch to cut, so it cannot be cut along it.",
                        cut.shape
                    )]);
                }
                band
            }
            _ => vec![region.clone()],
        };
        let within: Vec<Region> = lies
            .iter()
            .flat_map(|lies| intersection(lies, std::slice::from_ref(&stock)))
            .filter(|r| r.area() > SLIVER_AREA)
            .collect();
        // A hole is drilled at its centre; an edge is shaped wherever it
        // runs, past the edge of the stock in air.
        let lies_in = if drilling {
            stock.contains(Hole::of(&region).at)
        } else {
            !within.is_empty()
        };
        if !lies_in {
            nothing.push(if drilling {
                format!(
                    "The centre of shape {} lies outside the stock, so it is not {}. It is left out.",
                    cut.shape,
                    if threading { "threaded" } else { "drilled" }
                )
            } else {
                format!(
                    "Nothing of shape {} lies within the stock, so it is not cut. It is left out.",
                    cut.shape
                )
            });
            continue;
        }
        if total_area(&lies) - total_area(&within) > SLIVER_AREA {
            past_the_edge.push(cut.shape);
        }
        shapes.push(TiedShape {
            shape: cut.shape,
            region,
            feature,
            cut: cut.clone(),
            stretch,
        });
    }
    if shapes.is_empty() && !nothing.is_empty() {
        return Err(nothing
            .into_iter()
            .map(|why| why.trim_end_matches(" It is left out.").to_string())
            .collect());
    }
    let mut warnings = Vec::new();
    if !past_the_edge.is_empty() {
        warnings.push(format!(
            "{} past the edge of the stock: what of {} lies outside it is not cut.",
            crate::heights::capital(&crate::heights::shapes_named(&past_the_edge, "reaches", "reach")),
            if past_the_edge.len() == 1 { "it" } else { "them" }
        ));
    }
    warnings.extend(nothing);
    Ok((shapes, warnings))
}
