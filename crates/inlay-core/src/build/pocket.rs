use super::*;

/// What a pocket that clears only what is left says when the stock at its
/// place in the list is not given to the build.
pub const REST_NOT_KNOWN: &str =
    "The stock as it stands at this step's place in the list is not known here, so the whole of its shapes is cleared.";

/// What it says of the material it does not see, where an earlier step cut: what
/// is thinner than two cells of the stock's grid of `cell` mm.
pub fn rest_thin(cell: f64) -> String {
    format!(
        "Material thinner than {} mm along a wall an earlier step cut is not seen, and is left.",
        num(2.0 * cell)
    )
}

/// What it says when an earlier step took everything already, on a grid of
/// `cell` mm.
pub fn rest_nothing_left(cell: f64) -> String {
    format!(
        "Nothing of its shapes is left to clear when the list gets here, so it cuts nothing. {}",
        rest_thin(cell)
    )
}

/// A plain pocket: the shapes cleared to a flat floor with one end mill, or
/// with several in order. Inside corners are left rounded to the smallest.
/// Band by band, each from its start to its depth: the shallowest first,
/// those right through the stock last.
///
/// One that clears only what is left, given the stock as it stands at its
/// place in the list, sends the tools only where material stands above each
/// band's floor (see [`crate::ops::rest`]), as a smaller tool goes only where
/// a larger one of the same pocket did not, and starts each band no higher
/// than the highest material over it. Where an earlier step cut some of it to
/// the floor, the walls are not finished: that step finished its own, and
/// what is left is cleared to the walls.
pub(super) fn plain_pocket(ctx: &mut Context, bands: &[Band], tool_ids: &[String]) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors
            .push("Choose an end mill for this pocket.".into());
        return None;
    }
    let tied = ctx.step.from_model.is_some();
    let end_mills = if tied || ctx.stock.is_some() {
        held_to_their_levels(ctx, bands, tool_ids)?
    } else {
        ctx.end_mills(tool_ids)?
    };
    let regions: Vec<Region> = bands.iter().flat_map(|b| b.regions.iter().cloned()).collect();
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let thickness = ctx.project.base.thickness;
    for band in bands {
        let start = band.start;
        if start >= band.depth {
            ctx.errors.push(format!(
                "The pocket starts {} mm deep, but its floor is only {} mm deep. Start it higher.",
                num(start),
                num(band.depth)
            ));
            return None;
        }
        if start >= thickness {
            ctx.errors.push(format!(
                "The pocket starts {} mm deep, but the stock is only {} mm thick. Start it higher.",
                num(start),
                num(thickness)
            ));
            return None;
        }
    }
    let deepest = bands
        .iter()
        .map(|b| b.depth)
        .fold(f64::NEG_INFINITY, f64::max);
    ctx.notes.extend(crate::axis::crown_said(ctx.project, ctx.step));
    // As deep as the stock or deeper, the pocket's shapes come out as holes.
    let past = (deepest - thickness).max(0.0);
    if deepest >= thickness {
        ctx.notes.push(if tied {
            let names = LevelNames::of(ctx.project, ctx.step);
            let through: Vec<Named> = bands.iter().filter(|b| b.depth >= thickness).flat_map(Band::named).collect();
            // Those with a depth typed are cut through as typed, whatever
            // the part has: so is a part's outline, by its levels alone.
            let tie = ctx.step.from_model.as_ref();
            let (typed, own): (Vec<Named>, Vec<Named>) =
                through.into_iter().partition(|(id, _)| tie.is_some_and(|tie| tie.depths.contains_key(id) || tie.level_cuts.contains_key(id)));
            let said = |its: &[Named], why: &str| {
                format!(
                    "{} cut right through the stock, {why}.",
                    crate::heights::capital(&names.named(its, "is", "are")),
                )
            };
            match (own.is_empty(), typed.is_empty()) {
                (_, true) => said(
                    &own,
                    if own.len() == 1 { "as it goes through the part" } else { "as they go through the part" },
                ),
                (true, false) => said(&typed, "to the depth typed"),
                (false, false) => format!(
                    "{} {}",
                    said(&own, if own.len() == 1 { "as it goes through the part" } else { "as they go through the part" }),
                    said(&typed, "to the depth typed")
                ),
            }
        } else {
            format!(
                "The pocket is {} mm deep and the stock {} mm thick, so its shapes are cut right through as holes.",
                num(deepest),
                num(thickness)
            )
        });
        ctx.before.push(if past > 0.0 {
            format!(
                "Put a spoilboard under the stock: the pocket goes {} mm past its bottom.",
                num(past)
            )
        } else {
            "Put a spoilboard under the stock: the pocket goes down to its bottom.".into()
        });
    }
    let smallest = end_mills
        .iter()
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
    if offset(&regions, -smallest.diameter / 2.0).is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }
    // Of a model's shapes, each that no tool of the step fits in.
    let names = LevelNames::of(ctx.project, ctx.step);
    for (shape, part, within) in bands.iter().flat_map(|b| &b.parts) {
        if offset(part, -smallest.diameter / 2.0).is_empty() {
            let warning = match within {
                Some((_, key)) if names.called(*shape, key).is_some() => format!(
                    "No end mill of the step fits in {}, so it is not cut: the smallest, \"{}\", is {} mm wide.",
                    names.with_its_depth(*shape, key, 0.0),
                    smallest.name,
                    num(smallest.diameter)
                ),
                Some((depth, _)) => format!(
                    "No end mill of the step fits in an area of shape {shape}, the part's outline, {} mm deep, so it is not cut: the smallest, \"{}\", is {} mm wide.",
                    num(*depth),
                    smallest.name,
                    num(smallest.diameter)
                ),
                None => format!(
                    "No end mill of the step fits in shape {shape}, so it is not cut: the smallest, \"{}\", is {} mm wide.",
                    smallest.name,
                    num(smallest.diameter)
                ),
            };
            if !ctx.warnings.contains(&warning) {
                ctx.warnings.push(warning);
            }
        }
    }
    // The smallest goes last into the corners.
    open_edges_warning(ctx, bands, smallest, &vec![smallest.diameter / 2.0; bands.len()]);

    // Only what is left: of each band, what an earlier step cut down to its
    // floor already, and from how deep material stands.
    let rest = matches!(ctx.step.task, Task::Pocket { rest: true, .. });
    let mut owned: Vec<Band> = bands.to_vec();
    let mut already: Vec<Vec<Region>> = vec![Vec::new(); bands.len()];
    let mut finish_near: Vec<Option<Vec<Region>>> = vec![None; bands.len()];
    // Of each band started lower down, where its tools go and how deep.
    let mut raised: Vec<(Vec<Region>, f64)> = Vec::new();
    if rest {
        match ctx.stock {
            None => ctx.warnings.push(REST_NOT_KNOWN.into()),
            Some(OnStock { map: stock, .. }) => {
                let mut nothing_left = true;
                // Where a tool of it roughs, it leaves the allowance on the
                // walls, which the finishing pass then takes: within the
                // widest tool's width of the material left. Elsewhere an earlier
                // step cut the walls, and they are not gone over again.
                let widest = end_mills.iter().map(|(t, _)| t.diameter).fold(0.0, f64::max);
                for ((band, already), near) in owned.iter_mut().zip(&mut already).zip(&mut finish_near) {
                    let found = crate::ops::rest::left_over(stock, &band.regions, band.depth);
                    if found.left.is_empty() {
                        *already = band.regions.clone();
                        *near = Some(Vec::new());
                        continue;
                    }
                    nothing_left = false;
                    // The passes above the highest material left would go
                    // through air: it starts on that material. Of the material any
                    // tool of it can reach: the smallest reaches wherever
                    // the others do, and what stands in corners no tool
                    // reaches is never cut.
                    let reach = open(&band.regions, smallest.diameter / 2.0);
                    if !found.gone.is_empty() {
                        // Of the material left, what a tool of it reaches by more
                        // than the grid's rounding: not what stands in
                        // corners no tool of it gets into.
                        let reached: Vec<Region> = offset(&reach, -2.0 * stock.cell)
                            .iter()
                            .flat_map(|r| intersection(r, &found.left))
                            .collect();
                        *near = Some(offset(&reached, widest + FINISH_NEAR_MARGIN));
                    }
                    if let Some(top) = crate::ops::rest::highest(stock, &reach) {
                        // Never on the floor itself: what is left there
                        // stands where no tool reaches.
                        let below = ((-top * 100.0).floor() / 100.0).min(band.depth - 0.05);
                        if below > band.start {
                            band.start = below;
                            raised.push((reach.clone(), below));
                        }
                    }
                    *already = found.gone;
                }
                if nothing_left {
                    ctx.warnings.push(rest_nothing_left(stock.cell));
                } else if already.iter().any(|a| !a.is_empty()) {
                    ctx.notes.push(rest_thin(stock.cell));
                }
            }
        }
    }
    let given = bands;
    let bands: &[Band] = &owned;

    let mut number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    let levels = bands
        .iter()
        .zip(&already)
        .zip(finish_near)
        .map(|((band, already), finish_near)| Level {
            area: &band.regions,
            matters: None,
            already: already.clone(),
            start: band.start,
            depth: band.depth,
            finish_near,
        })
        .collect();
    let (cleared, tools) = ctx.clear_levels(
        &mut path,
        levels,
        &end_mills,
        &mut number,
        "the pocket",
        false,
    );
    // What a piece takes in past its mouths only to run out into, and the
    // ring of waste round a part's open levels, are not asked: what the tool
    // leaves of them is not said to be left. Joined first, as the ring of
    // each open area of a band is the same ring.
    let run_out: Vec<(f64, f64)> = bands
        .iter()
        .zip(&cleared)
        .map(|(b, c)| {
            if b.run_out.is_empty() {
                return (0.0, 0.0);
            }
            let within: Vec<Region> = union(&b.run_out).iter().flat_map(|r| intersection(r, &b.regions)).collect();
            let missed: Vec<Region> = within.iter().flat_map(|r| difference(r, c)).collect();
            (total_area(&within), total_area(&missed))
        })
        .collect();
    let wanted: f64 = bands.iter().map(|b| total_area(&b.regions)).sum::<f64>() - run_out.iter().map(|r| r.0).sum::<f64>();
    let left = wanted - cleared.iter().map(|c| total_area(c)).sum::<f64>() + run_out.iter().map(|r| r.0 - r.1).sum::<f64>();
    let through: Vec<Region> = bands
        .iter()
        .zip(&cleared)
        .filter(|(band, _)| band.depth >= thickness)
        .flat_map(|(_, cleared)| cleared.iter().cloned())
        .collect();
    let cleared: Vec<Region> = cleared.concat();
    if left > 0.002 * wanted && left > 0.05 {
        ctx.warnings.push(format!(
            "{} mm² of the shapes is not cut: \"{}\" rounds inside corners to its {} mm radius and cannot enter anything narrower than {} mm. What is cut is dashed on the drawing.",
            num((left * 10.0).round() / 10.0),
            smallest.name,
            num(smallest.diameter / 2.0),
            num(smallest.diameter)
        ));
    }
    if deepest >= thickness && cuts_loose(ctx.project, &through) {
        ctx.before.push("Hold what the pocket cuts loose down with tape: cut right through all round, it comes free of the stock and can be thrown by the tool.".into());
    }
    // Over the shapes of each band, down to where it starts, and a little
    // over for the grid the simulation runs on: not where a band before in
    // the step clears it down to there itself.
    let gone = (0..given.len())
        .filter(|&i| given[i].start > 0.0)
        .map(|i| (uncovered(given, i, true), given[i].start))
        .filter(|(over, _)| !over.is_empty())
        .map(|(over, start)| Gone::over(&offset(&over, 0.2), start))
        // For a pocket that clears only what is left, started on the highest
        // material left: down to there where its tools go, and no further, so
        // that what stands in corners they do not reach stands in its file
        // run by itself.
        .chain(raised.iter().map(|(reach, start)| Gone::over(reach, *start)))
        // And what an earlier step cut to the floor: its file run by itself
        // shows that cut too.
        .chain(
            bands
                .iter()
                .zip(&already)
                .filter(|(_, already)| !already.is_empty())
                .map(|(band, already)| Gone::over(already, band.depth)),
        )
        // And what a bit deeper than its edges are long counts on.
        .chain(ctx.counted.iter().map(|counted| Gone::over(&counted.over, counted.gone)))
        .reduce(Gone::and);
    run_after(ctx, || {
        let below = (0..given.len()).filter(|&i| given[i].start > 0.0);
        below.map(|i| (uncovered(given, i, true), given[i].start)).collect()
    });
    // Nothing it can reach is left: no tool is loaded, and the file has no
    // moves.
    let moves = if rest && tools.is_empty() {
        Vec::new()
    } else {
        path.finish()
    };
    Some(Cut {
        tools,
        moves,
        cuttable: outlines(&cleared),
        pocket: cleared,
        through: past,
        gone,
        ..Cut::default()
    })
}

/// Looks up and checks every clearing end mill of a pocket tied to the model,
/// or made on the stock as it stands, as [`Context::end_mills`] does, each
/// held to the deepest band it fits in, which is the deepest it cuts: a short
/// tool that clears only the shallow bands is not refused for a deep hole it
/// does not fit in. One that fits in none is held to the shallowest, and is
/// left out with a warning.
///
/// One whose cutting edges are shorter than that is held to the wood round
/// each band, where the stock is known and every step above could be made
/// ([`Reach::reaches`]); elsewhere to the stock's surface.
fn held_to_their_levels<'a>(
    ctx: &mut Context<'a>,
    bands: &[Band],
    ids: &[String],
) -> Option<Vec<(&'a Tool, CuttingSettings)>> {
    let deepest = ctx.depth;
    let project = ctx.project;
    let known = |id: &String| project.tools.iter().find(|t| &t.id == id && t.kind == ToolKind::FlatEnd);
    let tools: Vec<&Tool> = ids.iter().filter_map(known).collect();
    let mut found = Vec::new();
    // The stock and the times the end mills get to the bands, for all of the
    // tools that are too short.
    let mut reach: Option<Reach> = None;
    for (at, id) in ids.iter().enumerate() {
        let tool = known(id);
        let its = tool.map_or(Vec::new(), |tool| bands_of(bands, tool));
        ctx.depth = if tool.is_some() { deepest_of(bands, &its) } else { None }.unwrap_or(deepest);
        let mut refused = None;
        if let (Some(stock), Some(tool)) = (ctx.stock.filter(|stock| stock.whole), tool) {
            // All of them known: with one that is not, nothing is cut.
            if tool.flute_length.is_some_and(|flutes| ctx.depth > flutes) && tools.len() == ids.len() {
                let allowance = ctx.setup().finish_allowance;
                let rest = matches!(ctx.step.task, Task::Pocket { rest: true, .. });
                let reach = reach.get_or_insert_with(|| Reach::of(stock.map, bands, &tools, allowance));
                match reach.reaches(&its, at, rest) {
                    Ok(counted) => ctx.counted.extend(counted),
                    Err(why) => refused = Some(why),
                }
                // Looked at here, and not from the surface.
                ctx.depth = 0.0;
            }
        }
        found.push(ctx.tool(Some(id), ToolKind::FlatEnd, "an end mill"));
        ctx.errors.extend(refused);
    }
    ctx.depth = deepest;
    found.into_iter().collect()
}

/// The bands an end mill is held to, by their places: those it fits in, or
/// where it fits in none, the shallowest.
pub(super) fn bands_of(bands: &[Band], tool: &Tool) -> Vec<usize> {
    let fits: Vec<usize> = (0..bands.len())
        .filter(|&i| !offset(&bands[i].regions, -tool.diameter / 2.0).is_empty())
        .collect();
    if !fits.is_empty() {
        return fits;
    }
    (0..bands.len())
        .min_by(|&a, &b| bands[a].depth.total_cmp(&bands[b].depth))
        .into_iter()
        .collect()
}

/// How deep the deepest of the bands at `its` ends.
pub(super) fn deepest_of(bands: &[Band], its: &[usize]) -> Option<f64> {
    its.iter().map(|&i| bands[i].depth).reduce(f64::max)
}

/// Warns of each of the model's areas that runs past the part's open edges
/// less far than `tool` reaches round its centre in that area's band, by
/// `radii`, one to a band: what the tool leaves where such an edge meets a
/// wall then stands on the part, and not in the waste. As the area was
/// written, or as the stock's edge or another part cut it short.
pub(super) fn open_edges_warning(ctx: &mut Context, bands: &[Band], tool: &Tool, radii: &[f64]) {
    let names = LevelNames::of(ctx.project, ctx.step);
    let mut said: Vec<String> = Vec::new();
    // The levels of outlines of which the same is to be said, in one.
    let mut alike: Vec<(Short, f64, f64, Vec<Named>)> = Vec::new();
    for (band, &radius) in bands.iter().zip(radii) {
        for run in &band.open {
            let warning = match run.short_of(radius) {
                None => continue,
                Some(short) if run.shape.1.is_some() => {
                    match alike.iter_mut().find(|(s, r, open, _)| (*s, *r, *open) == (short, radius, run.open)) {
                        Some((.., its)) => its.push(run.shape.clone()),
                        None => alike.push((short, radius, run.open, vec![run.shape.clone()])),
                    }
                    continue;
                }
                Some(Short::Written) if run.margin => {
                    too_wide_for_the_margin(tool, radius, run.open, &format!("shape {}, the part's outline", run.shape.0))
                }
                Some(Short::Written) => format!(
                    "The radius of \"{}\" is {} mm, and shape {} runs only {} mm past the part's open edges: the tool leaves material on the part where those edges meet its walls. Write the part's shapes anew for the tool (in Edit, with the part selected: Its file, Write the shapes anew), or choose a smaller one.",
                    tool.name,
                    num(radius),
                    run.shape.0,
                    num(run.open)
                ),
                Some(Short::CutShort) => cut_short_of_the_radius(tool, radius, &format!("shape {}", run.shape.0)),
            };
            said.push(warning);
        }
    }
    for (short, radius, open, its) in alike {
        said.push(match short {
            Short::Written => too_wide_for_the_margin(tool, radius, open, &names.list(&its)),
            Short::CutShort => cut_short_of_the_radius(tool, radius, &names.list(&its)),
        });
    }
    for warning in said {
        if !ctx.warnings.contains(&warning) {
            ctx.warnings.push(warning);
        }
    }
}

/// What is said of a tool whose radius is more than the `margin` cleared
/// round a part, at `place`: a level open to the side, or the outline.
fn too_wide_for_the_margin(tool: &Tool, radius: f64, margin: f64, place: &str) -> String {
    format!(
        "The radius of \"{}\" is {} mm, and Clear round the part is only {} mm at {place}: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool.",
        tool.name,
        num(radius),
        num(margin)
    )
}

/// What is said of a tool whose radius is more than what the stock's edge or
/// another part leaves `place` past the part's open edges.
fn cut_short_of_the_radius(tool: &Tool, radius: f64, place: &str) -> String {
    format!(
        "The radius of \"{}\" is {} mm, and the stock's edge or another part leaves {place} less than that past the part's open edges: the tool leaves material on the part where those edges meet its walls. Move the part further from them, or choose a smaller tool.",
        tool.name,
        num(radius)
    )
}

/// Whether cutting `through` right through the stock leaves it in more than
/// one piece: an island inside a shape, or a strip across the stock.
fn cuts_loose(project: &Project, through: &[Region]) -> bool {
    let Some(design) = project.design.as_ref() else {
        return false;
    };
    let (width, height) = design.placed_size();
    let stock = Region::new(vec![
        [0.0, 0.0],
        [width, 0.0],
        [width, height],
        [0.0, height],
    ]);
    // Slivers thinner than the simulation sees are not pieces.
    let pieces = difference(&stock, through);
    pieces
        .iter()
        .filter(|r| total_area(std::slice::from_ref(r)) > 0.01)
        .count()
        > 1
}

/// The pocket of an inlay worked out at the surface, lowered by `start` into
/// a surface below it: every move but those at the travel height, which
/// stays where it is. Its file alone is simulated with the material above that
/// surface gone over `blank`. A rapid comes down into it only where all the
/// tool that is below the stock's surface is over `cleared`, where that material
/// is surely gone, give or take how far the path may lie off its track;
/// elsewhere it stops at the plunge height above the surface, and the
/// plunge feed that follows takes the tool on down.
pub(super) fn lower_pocket(
    mut cut: Cut,
    start: f64,
    setup: Setup,
    blank: Vec<Region>,
    cleared: &[Region],
) -> Cut {
    let safe = setup.safe_height;
    let above = setup.plunge_clearance.min(safe);
    let profiles: HashMap<u32, ToolProfile> = cut
        .tools
        .iter()
        .map(|t| (t.number, ToolProfile::of(&t.tool)))
        .collect();
    let mut tool: Option<&ToolProfile> = None;
    for m in &mut cut.moves {
        match m {
            Move::ToolChange { number } => tool = profiles.get(number),
            Move::Rapid { to } if to[2] < safe - 1e-9 => {
                to[2] -= start;
                let reach = tool.map_or(f64::INFINITY, |t| reach_at(t, -to[2]));
                let at = [to[0], to[1]];
                let over = cleared
                    .iter()
                    .any(|r| r.contains(at) && r.distance_to_boundary(at) >= reach - ROUNDING_ROOM);
                if to[2] < above && !over {
                    to[2] = above;
                }
            }
            Move::Feed { to, .. } | Move::Arc { to, .. } if to[2] < safe - 1e-9 => to[2] -= start,
            _ => {}
        }
    }
    cut.gone = Some(Gone::over(&blank, start));
    cut
}

/// How far from its axis a tool reaches at `height` above its tip, mm.
fn reach_at(tool: &ToolProfile, height: f64) -> f64 {
    if tool.slope > 0.0 && tool.round == 0.0 {
        (tool.tip_radius + height.max(0.0) / tool.slope).min(tool.radius)
    } else {
        tool.radius
    }
}
