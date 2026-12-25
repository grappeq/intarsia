use super::*;

/// A flat inlay follows its drawing while the area the tool leaves out and
/// adds is no more than this share of the drawing's.
const AS_DRAWN_SHARE: f64 = 0.002;

/// Overlap of a flat insert and the stock under this, mm², is the
/// rounding of curves.
const INTERFERENCE_AREA: f64 = 0.01;

/// How far beyond the edge of a plug an end mill this wide may clear when the
/// plug is cut out of a larger board. The material there is waste, and the cut
/// that frees the plug goes through it anyway.
///
/// Half the tool is always enough to take the blank's corners. More is needed
/// where the strip between the shapes and the edge is narrower than the tool:
/// then the tool hangs over the edge by what it lacks, so that it clears the
/// strip instead of leaving it to a smaller tool or the V-bit, and no sliver
/// of material is left standing along the edge.
pub(super) fn edge_overrun(diameter: f64, strip: f64) -> f64 {
    (diameter - strip + 0.25).clamp(diameter / 2.0, diameter)
}

/// The diameter of the end mill that will cut a plug out of a board
/// `thickness` thick, as [`cut_piece_out`] chooses it: the one named for it,
/// or the largest of the inlay's that is long enough. `None` when there is
/// none; `cut_piece_out` says why.
fn cut_out_diameter(ctx: &Context, thickness: f64, tool_ids: &[String]) -> Option<f64> {
    let depth = thickness + ctx.setup().through_cut;
    let end_mill = |id: &str| {
        ctx.project
            .tools
            .iter()
            .find(|t| t.id == id && t.kind == ToolKind::FlatEnd)
    };
    match ctx.step.cut_out_tool_id.as_deref() {
        Some(id) => end_mill(id).map(|t| t.diameter),
        None => tool_ids
            .iter()
            .filter_map(|id| end_mill(id))
            .filter(|t| t.flute_length.is_none_or(|flutes| flutes >= depth))
            .map(|t| t.diameter)
            .max_by(f64::total_cmp),
    }
}

/// The id of the smallest end mill among `ids`, which is the one that sets
/// the corner radius of a flat inlay's pocket. When none of
/// the ids is an end mill of the project, the first id, so that looking it
/// up says what is wrong.
fn smallest_end_mill<'a>(project: &Project, ids: &'a [String]) -> Option<&'a str> {
    ids.iter()
        .filter_map(|id| {
            project
                .tools
                .iter()
                .find(|t| &t.id == id && t.kind == ToolKind::FlatEnd)
                .map(|t| (id, t.diameter))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id.as_str())
        .or(ids.first().map(String::as_str))
}

/// The flat end mills of the project among `ids`.
fn flat_end_mills<'a>(project: &'a Project, ids: &[String]) -> Vec<&'a Tool> {
    ids.iter()
        .filter_map(|id| {
            project
                .tools
                .iter()
                .find(|t| &t.id == id && t.kind == ToolKind::FlatEnd)
        })
        .collect()
}

/// The end mill that cuts the loose inserts of a flat inlay out of a board
/// `thickness` thick: the smallest of the inlay's whose cutting edges reach
/// through it, so that a short tool does not stop a long one from doing the
/// work. A tool of unknown length is taken to reach. `None` when none does.
fn insert_cutter<'a>(
    project: &'a Project,
    step: &Step,
    ids: &[String],
    thickness: f64,
) -> Option<&'a Tool> {
    let depth = thickness + Setup::of(project, step).through_cut;
    flat_end_mills(project, ids)
        .into_iter()
        .filter(|t| t.flute_length.is_none_or(|flutes| flutes >= depth))
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
}

/// The shapes of a flat inlay as an end mill can cut them.
struct FlatShapes {
    /// The drawing with every corner the tool cannot cut rounded to its
    /// radius: inward corners for the pocket's sake, outward ones for the
    /// insert's. Both parts are cut to this, less the allowance.
    cuttable: Vec<Region>,
    /// The pocket: the cuttable shape grown by half the allowance.
    pocket: Vec<Region>,
    /// The insert: the cuttable shape shrunk by half the allowance, as the
    /// tool leaves it.
    insert: Vec<Region>,
}

fn flat_shapes(regions: &[Region], radius: f64, allowance: f64) -> FlatShapes {
    // One shape at a time: closing them together would join shapes that are
    // closer than the tool is wide, which is a matter for laying the inserts
    // out, not a reason to change the design.
    let cuttable: Vec<Region> = regions
        .iter()
        .flat_map(|r| open(&close(std::slice::from_ref(r), radius), radius))
        .collect();
    let pocket = open(&offset(&cuttable, allowance / 2.0), radius);
    // Cutting round the outside leaves inward corners rounded once more.
    let insert: Vec<Region> = offset(&cuttable, -allowance / 2.0)
        .iter()
        .flat_map(|r| close(std::slice::from_ref(r), radius))
        .collect();
    FlatShapes {
        cuttable,
        pocket,
        insert,
    }
}

/// Measures how the insert sits in the pocket and how far both are from the
/// drawing, and warns about what the user should know.
fn flat_fit(
    ctx: &mut Context,
    regions: &[Region],
    shapes: &FlatShapes,
    tool: &Tool,
    proud: f64,
) -> FlatFit {
    let area_outside = |of: &[Region], clip: &[Region]| -> f64 {
        of.iter()
            .flat_map(|r| difference(r, clip))
            .map(|r| r.area())
            .sum()
    };
    let removed_area = area_outside(regions, &shapes.cuttable);
    let added_area = area_outside(&shapes.cuttable, regions);
    // Overlap thinner than a hundredth is the rounding of curves, not material.
    let interference_area = area_outside(&offset(&shapes.insert, -0.01), &shapes.pocket);

    // Walk the insert's edge and measure to the pocket's wall.
    let boxes: Vec<[f64; 4]> = shapes
        .pocket
        .iter()
        .map(|r| {
            r.outer.iter().fold(
                [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ],
                |b, q| {
                    [
                        b[0].min(q[0]),
                        b[1].min(q[1]),
                        b[2].max(q[0]),
                        b[3].max(q[1]),
                    ]
                },
            )
        })
        .collect();
    let (mut gap_min, mut gap_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for ring in shapes.insert.iter().flat_map(|r| r.rings()) {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let steps = (distance(a, b) / 0.5).ceil().max(1.0) as usize;
            for k in 0..steps {
                let t = k as f64 / steps as f64;
                let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                // Only pockets the point is in or right beside can matter.
                let near = || {
                    shapes
                        .pocket
                        .iter()
                        .zip(&boxes)
                        .filter(|(_, b)| {
                            q[0] > b[0] - 2.0
                                && q[1] > b[1] - 2.0
                                && q[0] < b[2] + 2.0
                                && q[1] < b[3] + 2.0
                        })
                        .map(|(r, _)| r)
                };
                if near().next().is_none() {
                    continue;
                }
                let to_wall = near()
                    .map(|r| r.distance_to_boundary(q))
                    .fold(f64::INFINITY, f64::min);
                let gap = if near().any(|r| r.contains(q)) {
                    to_wall
                } else {
                    -to_wall
                };
                gap_min = gap_min.min(gap);
                gap_max = gap_max.max(gap);
            }
        }
    }
    if !gap_min.is_finite() {
        (gap_min, gap_max) = (0.0, 0.0);
    }

    let wanted = total_area(regions);
    let as_drawn = removed_area + added_area <= AS_DRAWN_SHARE * wanted;
    let interferes = interference_area > INTERFERENCE_AREA;
    if !as_drawn {
        ctx.warnings.push(format!(
            "The parts cannot follow the drawing exactly: \"{}\" rounds every corner to its {} mm radius and cannot enter anything narrower than {} mm, which leaves out {} mm² and adds {} mm². What is cut is dashed on the drawing.",
            tool.name,
            num(tool.diameter / 2.0),
            num(tool.diameter),
            num((removed_area * 10.0).round() / 10.0),
            num((added_area * 10.0).round() / 10.0)
        ));
    }
    if interferes {
        ctx.warnings.push(format!(
            "The insert overlaps the stock by {} mm²: it will not go in without trimming.",
            num((interference_area * 100.0).round() / 100.0)
        ));
    }
    FlatFit {
        gap_min,
        gap_max,
        interference_area,
        proud,
        removed_area,
        added_area,
        as_drawn,
        interferes,
    }
}

/// A flat-floored pocket with upright walls, cut with one end mill or with
/// several in order, each clearing what those before it left. The smallest
/// decides how sharp the corners can be.
pub(super) fn flat_pocket(
    ctx: &mut Context,
    regions: &[Region],
    tool_ids: &[String],
    allowance: f64,
    proud: f64,
) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors.push("Choose an end mill for this inlay.".into());
        return None;
    }
    let end_mills = ctx.end_mills(tool_ids)?;
    if !ctx.errors.is_empty() {
        return None;
    }
    let smallest = end_mills
        .iter()
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
    let shapes = flat_shapes(regions, smallest.diameter / 2.0, allowance);
    if shapes.pocket.is_empty() || shapes.insert.is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    let mut number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    let (_, tools) = ctx.clear_in_order(
        &mut path,
        &shapes.pocket,
        None,
        &end_mills,
        &mut number,
        "the pocket",
        false,
    );
    let fit = flat_fit(ctx, regions, &shapes, smallest, proud);
    Some(Cut {
        tools,
        moves: path.finish(),
        pocket: shapes.pocket,
        flat_fit: Some(fit),
        cuttable: outlines(&shapes.cuttable),
        ..Cut::default()
    })
}

pub(super) struct FlatInsert {
    pub(super) allowance: f64,
    pub(super) tabs: bool,
    pub(super) pocket_depth: f64,
    pub(super) thickness: f64,
    pub(super) margin: f64,
    pub(super) saw_gap: f64,
}

/// The insert of a flat task: the shapes, less the allowance, cut right out
/// of their own board by the smallest end mill that reaches through it.
///
/// Where that is the smallest of all, one tool does it and the inserts go
/// into the pocket the way up they were cut. Where the smaller ones are too
/// short, the inserts are cut mirrored, to go in face down, in three stages:
/// the tool that reaches cuts round them as deep as the end that goes into
/// the pocket, the smaller ones cut what it left in the corners there, as
/// they do in the pocket, and it then goes on through the board.
pub(super) fn flat_insert<'a>(
    ctx: &mut Context<'a>,
    regions: &[Region],
    insert: FlatInsert,
    tool_ids: &[String],
) -> Option<Cut> {
    let project = ctx.project;
    let known = flat_end_mills(project, tool_ids);
    let cutter = insert_cutter(project, ctx.step, tool_ids, insert.thickness);
    let smallest = known
        .iter()
        .copied()
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter));
    if let (Some(smallest), None) = (smallest, cutter) {
        ctx.errors.push(if known.len() == 1 {
            format!(
                "The cutting edges of \"{}\" are {} mm long, too short to cut the inserts out of a {} mm board: {} mm are needed. Add a longer end mill to the inlay.",
                smallest.name,
                smallest.flute_length.map_or_else(String::new, num),
                num(insert.thickness),
                num(ctx.depth)
            )
        } else {
            format!(
                "None of the inlay's end mills has cutting edges long enough to cut the inserts out of a {} mm board: {} mm are needed. Add a longer one to the inlay.",
                num(insert.thickness),
                num(ctx.depth)
            )
        });
        return None;
    }
    let tool_id = cutter
        .map(|t| t.id.as_str())
        .or_else(|| smallest_end_mill(project, tool_ids));
    let (tool, cutting) = ctx.tool(tool_id, ToolKind::FlatEnd, "an end mill")?;
    // The smaller end mills, in the order they are listed: they have only
    // the pocket's depth to reach.
    let mut smaller: Vec<&str> = Vec::new();
    for t in &known {
        if t.diameter < tool.diameter - 1e-9 && !smaller.contains(&t.id.as_str()) {
            smaller.push(&t.id);
        }
    }
    let through = ctx.depth;
    ctx.depth = insert.pocket_depth;
    let fitters: Option<Vec<(&Tool, CuttingSettings)>> = smaller
        .iter()
        .map(|id| ctx.tool(Some(id), ToolKind::FlatEnd, "an end mill"))
        .collect();
    ctx.depth = through;
    let fitters = fitters?;
    let staged = !fitters.is_empty();
    let smallest = fitters
        .iter()
        .map(|(t, _)| *t)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
        .unwrap_or(tool);

    if insert.thickness < insert.pocket_depth {
        ctx.errors.push(format!(
            "The insert board is {} mm thick but the pocket is {} mm deep, so the insert would sit below the surface.",
            num(insert.thickness),
            num(insert.pocket_depth)
        ));
    }
    let needed = tool.diameter + 1.0;
    if insert.margin < needed {
        ctx.errors.push(format!(
            "The board beyond the shapes, {} mm, is too small: \"{}\" needs {} mm around the shapes to cut them out.",
            num(insert.margin),
            tool.name,
            num((needed * 10.0).ceil() / 10.0)
        ));
    }
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let shapes = flat_shapes(regions, smallest.diameter / 2.0, insert.allowance);
    if shapes.insert.is_empty() || shapes.pocket.is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    // The board is the inserts' bounding box plus the margin, with its
    // bottom-left corner at the work origin.
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for q in shapes.insert.iter().flat_map(|r| r.outer.iter()) {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    let (width, height) = (x1 - x0 + 2.0 * insert.margin, y1 - y0 + 2.0 * insert.margin);
    // Mirrored left to right where the inserts go in face down.
    let place_point = |q: Point| -> Point {
        let x = if staged {
            x1 + insert.margin - q[0]
        } else {
            q[0] - (x0 - insert.margin)
        };
        [x, q[1] - (y0 - insert.margin)]
    };
    // And back to the stock.
    let unplace_point = |q: Point| -> Point {
        let x = if staged {
            x1 + insert.margin - q[0]
        } else {
            q[0] + (x0 - insert.margin)
        };
        [x, q[1] + (y0 - insert.margin)]
    };
    let place = |ring: &Vec<Point>| -> Vec<Point> { ring.iter().map(|q| place_point(*q)).collect() };
    let placed =
        |r: &Region| Region::with_holes(place(&r.outer), r.holes.iter().map(place).collect());
    let parts: Vec<Region> = if staged {
        // One at a time, so that each stays a part of its own: the union
        // puts its rings the right way round again.
        shapes
            .insert
            .iter()
            .flat_map(|r| union(&[placed(r)]))
            .collect()
    } else {
        shapes.insert.iter().map(placed).collect()
    };

    let setup = ctx.setup();
    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let mut tools = vec![ProgramTool {
        number,
        tool: tool.clone(),
    }];
    let tab_thickness = setup.tab_thickness_on(insert.thickness);
    let mut params = ProfileParams {
        tool_diameter: tool.diameter,
        depth: ctx.depth,
        start: 0.0,
        stepdown: cutting.stepdown,
        feed: cutting.feed,
        plunge: cutting.plunge,
        tabs: insert.tabs.then_some(Tabs {
            // The thickness asked for, or half the board if that is less.
            height: setup.through_cut + tab_thickness,
            width: setup.tab_width,
            spacing: setup.tab_spacing,
        }),
        ramp: ctx.ramp_slope(),
        finish: setup.finish_allowance,
    };
    let too_close = |ctx: &mut Context| {
        ctx.errors.push(format!(
            "Some of the shapes are closer together than \"{}\" is wide ({} mm), so their inserts cannot be cut apart where they are drawn. Put them in separate inlays.",
            tool.name,
            num(tool.diameter)
        ));
    };
    // How deep the end that goes into the pocket is cut, and how thick that
    // leaves the tabs.
    let mut fitted = 0.0;
    let mut tabs_are = tab_thickness;
    if staged {
        // A little past the pocket's depth, so that what the wide tool leaves
        // in the corners further down stays clear of the surface. No deeper
        // than the smaller tools cut, and not into the tabs if that can be
        // helped; never less than the pocket's depth.
        let reach = fitters
            .iter()
            .filter_map(|(t, _)| t.flute_length)
            .fold(insert.thickness, f64::min);
        let room = if insert.tabs {
            insert.thickness - tab_thickness
        } else {
            insert.thickness
        };
        fitted = (insert.pocket_depth + setup.insert_fit_extra)
            .min(reach)
            .min(room)
            .max(insert.pocket_depth);
        tabs_are = tab_thickness.min(insert.thickness - fitted);

        // The wide tool first, short of the walls by the finishing
        // allowance: the smallest takes that off in its pass along them. On
        // the very track it comes back to when it goes through the board,
        // worked out as `profile` works it out, so that it comes down into
        // its own trench: where the allowance would close the way between
        // two inserts, there is none.
        let radius = tool.diameter / 2.0;
        if offset(&parts, radius).len() < parts.len() {
            too_close(ctx);
            return None;
        }
        let further = radius + setup.finish_allowance;
        let allowance = if setup.finish_allowance > 0.0
            && offset(&parts, further).len() >= parts.len()
        {
            setup.finish_allowance
        } else {
            0.0
        };
        let tracks: Vec<Vec<Region>> = parts
            .iter()
            .map(|part| offset(std::slice::from_ref(part), radius + allowance))
            .collect();
        let round = ProfileParams {
            depth: fitted,
            tabs: None,
            finish: 0.0,
            ..params.clone()
        };
        follow(&mut path, &tracks, None, &round);
        // The trench it cut, and what it could not reach of it.
        let trench = offset(&parts, allowance + tool.diameter);
        let kept = offset(
            &offset(&parts, allowance + tool.diameter / 2.0),
            -tool.diameter / 2.0,
        );
        let area: Vec<Region> = trench.iter().flat_map(|r| difference(r, &parts)).collect();
        let cut: Vec<Region> = trench.iter().flat_map(|r| difference(r, &kept)).collect();
        // The trench's outer edge is not a wall: nothing is followed there.
        let matters = offset(
            &parts,
            allowance + tool.diameter - smallest.diameter / 2.0 - 2.0 * WALL_INSET,
        );
        let mut next = number + 1;
        ctx.depth = fitted;
        let (_, more) = ctx.clear_after(
            &mut path,
            &area,
            Some(&matters),
            &fitters,
            &mut next,
            "the end of the inserts that goes into the pocket",
            false,
            cut,
        );
        ctx.depth = through;
        if !more.is_empty() {
            tools.extend(more);
            path.start_tool(number, cutting.rpm);
        }
        params.start = fitted;
    }
    // No board left under that end for tabs: the inserts come loose.
    let tabbed = insert.tabs && tabs_are > 1e-6;
    if !tabbed {
        params.tabs = None;
    }
    // Tabs put where they are wanted, on the inserts' own board.
    let places = Places::of(ctx.project, ctx.step, &ctx.step.region_ids);
    let placed = if tabbed {
        // Against the shapes as drawn, on this board: the inserts' rings lie
        // off them by the allowance.
        let drawn: Vec<Region> = regions.iter().map(placed).collect();
        let given = ctx
            .tabs_given
            .map(|given| given.iter().map(|ring| ring.mapped(place_point)).collect());
        places.on(&ctx.step.region_ids, place_point).cut_by(&drawn).with_given(given)
    } else {
        Placed::default()
    };
    let report = match profile_with(&mut path, &parts, &params, &placed) {
        Ok(report) => report,
        Err(ProfileError::PartsTooClose) => {
            too_close(ctx);
            return None;
        }
    };
    ctx.tabs_laid.extend(report.laid.iter().map(|ring| ring.mapped(unplace_point)));
    if tabbed {
        let mut said = TabsSaid::of(&places);
        said.add(&report, true);
        said.say(&mut ctx.warnings);
    } else if insert.tabs {
        // No board is left under the tabs: those put by hand do nothing.
        TabsSaid {
            idle: places.at.len(),
            ..TabsSaid::default()
        }
        .say(&mut ctx.warnings);
    }
    let left_tabs = tabs_left(&report, unplace_point);
    if let Some(step) = report.held {
        let note = held_finish(tool, setup.finish_allowance, step);
        if !ctx.notes.contains(&note) {
            ctx.notes.push(note);
        }
    }

    let fit = flat_fit(
        ctx,
        regions,
        &shapes,
        smallest,
        insert.thickness - insert.pocket_depth,
    );
    if staged {
        ctx.notes
            .push("The inserts are mirrored: glue them in face down.".into());
        ctx.notes.push(format!(
            "\"{}\" cuts the inserts out. Below the first {} mm it leaves inward corners rounded to {} mm.",
            tool.name,
            num(fitted),
            num(tool.diameter / 2.0)
        ));
    }
    let without = report.tabs.iter().filter(|n| **n == 0).count();
    if tabbed {
        // Those too small for tabs, and those left without them otherwise:
        // kept free of them, or with no room between them.
        let small = report.short.iter().filter(|s| **s).count();
        for (count, why) in [(small, "too small for tabs"), (without - small, "left without tabs")] {
            if count > 0 {
                ctx.before.push(format!(
                    "Hold {} down with tape: {} {why} and will come loose on the last pass.",
                    if count == 1 { "it" } else { "them" },
                    if parts.len() == 1 {
                        "the insert is".to_string()
                    } else {
                        format!("{count} of the {} inserts are", parts.len())
                    }
                ));
            }
        }
        if without < parts.len() || report.hole_tabs > 0 {
            let (count, width, thick) = (
                report.tabs.iter().sum::<usize>() + report.hole_tabs,
                num(setup.tab_width),
                num(tabs_are),
            );
            ctx.notes.push(tabs_note(count, &width, &thick, INSERT_TABS));
        }
    } else {
        ctx.before.push(
            "Hold the inserts down with tape: without tabs they come loose on the last pass and can be thrown by the tool.".into(),
        );
    }
    // What comes loose besides the inserts without tabs: the waste in
    // their holes.
    let rings: Vec<Vec<Point>> = parts
        .iter()
        .flat_map(|part| offset(std::slice::from_ref(part), params.tool_diameter / 2.0))
        .flat_map(|track| track.rings().cloned().collect::<Vec<_>>())
        .collect();
    let slugs = freed(
        (width, height),
        &rings,
        &[],
        params.tool_diameter / 2.0,
        &report.tabs_at,
    )
    .saturating_sub(without);
    if slugs > 0 {
        ctx.before.push(format!(
            "Hold the waste in the inserts' holes down with tape: {} cut round without a tab and will come loose on the last pass.",
            if slugs == 1 {
                "one piece is".to_string()
            } else {
                format!("{slugs} pieces are")
            }
        ));
    }
    ctx.before.push(format!(
        "Put a spoilboard under the insert board: the cut goes {} mm past its bottom.",
        num(setup.through_cut)
    ));
    Some(Cut {
        tools,
        moves: path.finish(),
        pocket: parts,
        board: Some((width, height)),
        // Worked out from the shapes and the margin: a board the user cuts
        // may well be larger.
        size_given: true,
        frame: staged.then_some(PlugFrame {
            mirror_x: x1 + insert.margin,
            offset_y: y0 - insert.margin,
        }),
        origin: (!staged).then_some([x0 - insert.margin, y0 - insert.margin]),
        flat_fit: Some(fit),
        cuttable: outlines(&shapes.cuttable),
        through: setup.through_cut,
        tabs: left_tabs,
        ..Cut::default()
    })
}

/// The insert of a flat inlay as one plug: the shapes, less the allowance,
/// left standing on a shared backer in a blank that is otherwise cut down to
/// a flat floor. Mirrored, because it is glued in face down; the backer then
/// ends up `saw_gap` above the stock and is sawn or planed off.
pub(super) fn flat_backer(
    ctx: &mut Context,
    regions: &[Region],
    insert: FlatInsert,
    tool_ids: &[String],
    cut_out: bool,
) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors.push("Choose an end mill for this inlay.".into());
        return None;
    }
    let end_mills = ctx.end_mills(tool_ids)?;
    let smallest = end_mills
        .iter()
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
    let largest = end_mills
        .iter()
        .map(|(tool, _)| tool.diameter)
        .fold(0.0, f64::max);
    let needed = largest + 1.0;
    if insert.margin < needed {
        ctx.errors.push(format!(
            "The blank beyond the shapes, {} mm, is too small: the tools need {} mm around the shapes.",
            num(insert.margin),
            num((needed * 10.0).ceil() / 10.0)
        ));
    }
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let shapes = flat_shapes(regions, smallest.diameter / 2.0, insert.allowance);
    if shapes.insert.is_empty() || shapes.pocket.is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    // The blank is the inserts' bounding box plus the margin, mirrored left
    // to right because the plug goes in face down.
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for q in shapes.insert.iter().flat_map(|r| r.outer.iter()) {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    let (width, height) = (x1 - x0 + 2.0 * insert.margin, y1 - y0 + 2.0 * insert.margin);
    let place = |ring: &Vec<Point>| -> Vec<Point> {
        ring.iter()
            .map(|q| [x1 + insert.margin - q[0], q[1] - (y0 - insert.margin)])
            .collect()
    };
    // The union also puts the rings the right way round again.
    let standing = union(
        &shapes
            .insert
            .iter()
            .map(|r| Region::with_holes(place(&r.outer), r.holes.iter().map(place).collect()))
            .collect::<Vec<_>>(),
    );
    let blank = Region::new(vec![
        [0.0, 0.0],
        [width, 0.0],
        [width, height],
        [0.0, height],
    ]);
    // The blank's edge is not a wall: the tools run over it, so that no
    // corner of the blank is left standing as high as the inserts. Further
    // still on a plug that is cut out of a larger board, where needed.
    let overrun = if cut_out {
        let overrun = edge_overrun(largest, insert.margin);
        // As far as the cut that frees the plug is wide, where that is no
        // more than a tool's width: the floor then takes in the whole of that
        // cut, which has only the backer left to go through.
        match cut_out_diameter(ctx, insert.thickness, tool_ids) {
            Some(width) if width > overrun && width <= largest => width,
            _ => overrun,
        }
    } else {
        largest / 2.0
    };
    let reach = offset(std::slice::from_ref(&blank), overrun);
    let floor: Vec<Region> = reach
        .iter()
        .flat_map(|r| difference(r, &standing))
        .collect();

    let mut number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    let (cleared, tools) = ctx.clear_in_order(
        &mut path,
        &floor,
        Some(std::slice::from_ref(&blank)),
        &end_mills,
        &mut number,
        "the plug's floor",
        false,
    );
    // Material left standing between two inserts would keep the plug out.
    let left: f64 = open(
        &difference(&blank, &standing)
            .iter()
            .flat_map(|r| difference(r, &cleared))
            .collect::<Vec<_>>(),
        0.05,
    )
    .iter()
    .map(|r| r.area())
    .sum();
    if left > 0.5 {
        ctx.errors.push(format!(
            "Some of the shapes are closer together than \"{}\" is wide ({} mm), so the material between their inserts cannot be removed. Put them in separate inlays or use a smaller end mill.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    let fit = flat_fit(ctx, regions, &shapes, smallest, insert.saw_gap);
    ctx.notes.push(format!(
        "The plug is mirrored: glue it in face down, then saw or plane off the backer, {} mm above the surface.",
        num(insert.saw_gap)
    ));
    if !cut_out {
        ctx.before.push(format!(
            "Keep clamps and stops {} mm clear of the plug blank's edges, and use a blank of {} × {} mm or trim it to that afterwards.",
            num((largest / 2.0 * 10.0).ceil() / 10.0),
            num((width * 100.0).round() / 100.0),
            num((height * 100.0).round() / 100.0)
        ));
    }
    Some(Cut {
        size_given: !cut_out,
        tools,
        moves: path.finish(),
        pocket: standing,
        board: Some((width, height)),
        frame: Some(PlugFrame {
            mirror_x: x1 + insert.margin,
            offset_y: y0 - insert.margin,
        }),
        flat_fit: Some(fit),
        cuttable: outlines(&shapes.cuttable),
        overrun: if cut_out { overrun } else { 0.0 },
        floor: Some((cleared, ctx.depth)),
        ..Cut::default()
    })
}

/// Material thinner than twice this in the way of the cut that frees a plug is
/// the rounding of curves, not material, mm.
const CUT_OUT_SLIVER: f64 = 0.02;

pub(super) const INSERT_TABS: TabsSaying = (
    ["holds the insert to its board", "hold the inserts to their board"],
    "sand the edge flush before fitting",
);
pub(super) const PLUG_TABS: TabsSaying = (["holds the plug to its board", "hold the plug to its board"], "trim the edge before use");

/// Takes a finished plug, whose blank so far was the whole board, and cuts it
/// out of a larger board as one piece: the board grows by a border all round,
/// everything moves over by that border, and the largest end mill that is
/// long enough goes round the blank's edge until it is through.
pub(super) fn cut_piece_out(
    ctx: &mut Context,
    mut cut: Cut,
    thickness: f64,
    tabs: bool,
    tool_ids: &[String],
) -> Option<Cut> {
    let (width, height) = cut.board?;
    let setup = ctx.setup();
    let depth = thickness + setup.through_cut;
    let tool: &Tool = if let Some(id) = ctx.step.cut_out_tool_id.as_deref() {
        // The tool chosen for the cut-out, whatever else it does.
        let tool = checked_tool(
            ctx.project,
            &ctx.step.task,
            Some(id),
            ToolKind::FlatEnd,
            "an end mill to cut the plug out",
            &mut ctx.errors,
        )?;
        if let Some(flutes) = tool.flute_length.filter(|flutes| *flutes < depth) {
            ctx.errors.push(format!(
                "The cutting edges of \"{}\" are {} mm long, too short to cut the plug out of a {} mm board: {} mm are needed.",
                tool.name,
                num(flutes),
                num(thickness),
                num(depth)
            ));
            return None;
        }
        tool
    } else {
        // The largest of the inlay's end mills that reaches through the board.
        let mut candidates: Vec<&Tool> = tool_ids
            .iter()
            .filter_map(|id| {
                ctx.project
                    .tools
                    .iter()
                    .find(|t| &t.id == id && t.kind == ToolKind::FlatEnd)
            })
            .collect();
        candidates.sort_by(|a, b| b.diameter.total_cmp(&a.diameter));
        if candidates.is_empty() {
            ctx.errors.push(
                "Cutting the plug out of its board needs an end mill. Choose one for the cut-out."
                    .into(),
            );
            return None;
        }
        let Some(tool) = candidates
            .iter()
            .find(|t| t.flute_length.is_none_or(|flutes| flutes >= depth))
        else {
            ctx.errors.push(format!(
                "None of the chosen end mills has cutting edges long enough to cut the plug out of a {} mm board: {} mm are needed. Choose a longer one for the cut-out.",
                num(thickness),
                num(depth)
            ));
            return None;
        };
        tool
    };
    let Some(cutting) = tool.cutting_for(ctx.material) else {
        ctx.errors.push(format!(
            "\"{}\" has no cutting settings for {}. Add them in the tool list.",
            tool.name,
            material_name(ctx.material)
        ));
        return None;
    };
    if let Some(why) = stepdown_refused(tool, cutting) {
        ctx.errors.push(why);
        return None;
    }
    if cutting.rpm > ctx.machine.max_rpm {
        ctx.errors.push(format!(
            "\"{}\" is set to {} rpm, but the {} spindle tops out at {} rpm.",
            tool.name, cutting.rpm, ctx.machine.name, ctx.machine.max_rpm
        ));
        return None;
    }
    if tool.flute_length.is_none() {
        let note = format!(
            "The flute length of \"{}\" is unknown, so the depth could not be checked against it.",
            tool.name
        );
        if !ctx.warnings.contains(&note) {
            ctx.warnings.push(note);
        }
    }

    // A whole number of millimetres, so the plug keeps its place on the
    // simulation's grid and its fit reads the same cut out or not.
    // The border starts beyond the widest thing cut outside the plug.
    let border = (tool.diameter.max(cut.overrun) + setup.cut_out_border).ceil();
    let shift = |q: &mut [f64]| {
        q[0] += border;
        q[1] += border;
    };
    for m in &mut cut.moves {
        match m {
            Move::RapidXy { to } => shift(to),
            Move::Rapid { to } | Move::Feed { to, .. } | Move::FeedTurn { to, .. } => shift(to),
            Move::Arc { to, center, .. } => {
                shift(to);
                shift(center);
            }
            Move::ToolChange { .. }
            | Move::SpindleOn { .. }
            | Move::SpindleOff
            | Move::RapidZ { .. }
            | Move::Turn { .. }
            | Move::Unwind
            | Move::Dwell { .. }
            | Move::Comment { .. } => {}
        }
    }
    for region in &mut cut.pocket {
        for q in region
            .outer
            .iter_mut()
            .chain(region.holes.iter_mut().flatten())
        {
            shift(q);
        }
    }
    if let Some(frame) = &mut cut.frame {
        frame.mirror_x += border;
        frame.offset_y -= border;
    }

    // The same tool keeps its number if it was used before.
    let number = match cut.tools.iter().find(|t| t.tool.same_bit(tool)) {
        Some(used) => used.number,
        None => {
            let number = cut
                .tools
                .iter()
                .map(|t| t.number)
                .max()
                .map_or(ctx.project.machine.first_tool, |n| n + 1);
            cut.tools.push(ProgramTool {
                number,
                tool: (*tool).clone(),
            });
            number
        }
    };
    let piece = Region::new(vec![
        [border, border],
        [border + width, border],
        [border + width, border + height],
        [border, border + height],
    ]);
    // Where the end mills cut a floor round the plug that takes in the whole
    // width of this cut, it starts on that floor: the material above is gone.
    let start = cut
        .floor
        .as_ref()
        .filter(|(_, floor)| *floor < depth - 1e-9)
        .and_then(|(cleared, floor)| {
            let blank = Region::new(vec![
                [0.0, 0.0],
                [width, 0.0],
                [width, height],
                [0.0, height],
            ]);
            let standing: Vec<Region> = offset(std::slice::from_ref(&blank), tool.diameter)
                .iter()
                .flat_map(|r| difference(r, std::slice::from_ref(&blank)))
                .flat_map(|r| difference(&r, cleared))
                .collect();
            open(&standing, CUT_OUT_SLIVER).is_empty().then_some(*floor)
        })
        .unwrap_or(0.0);
    // A tab is no thicker than the material the floor left under it.
    let tab_height = setup
        .tab_thickness_on(thickness)
        .min((thickness - start).max(0.0));
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let report = profile(
        &mut path,
        std::slice::from_ref(&piece),
        &ProfileParams {
            tool_diameter: tool.diameter,
            depth,
            start,
            stepdown: cutting.stepdown,
            feed: cutting.feed,
            plunge: cutting.plunge,
            tabs: tabs.then_some(Tabs {
                height: setup.through_cut + tab_height,
                width: setup.tab_width,
                spacing: setup.tab_spacing,
            }),
            ramp: ctx.ramp_slope(),
            finish: 0.0,
        },
    )
    .ok()?;
    cut.moves.extend(path.finish());

    let (board_width, board_height) = (width + 2.0 * border, height + 2.0 * border);
    let round = |v: f64| num((v * 100.0).round() / 100.0);
    ctx.before.push(format!(
        "Use a board of at least {} × {} mm, {} mm more than the plug on every side: the plug is cut out of it last, with \"{}\".",
        round(board_width),
        round(board_height),
        round(border),
        tool.name
    ));
    if tabs {
        let (count, width, thick) = (
            report.tabs.iter().sum::<usize>(),
            num(setup.tab_width),
            num((tab_height * 100.0).round() / 100.0),
        );
        ctx.notes.push(tabs_note(count, &width, &thick, PLUG_TABS));
        let asked = setup.tab_thickness_on(thickness);
        if tab_height < asked - 1e-9 {
            ctx.before.push(format!(
                "Hold the plug down with tape as well: its tabs are {} mm thick, not {} mm, because the floor round the plug is cut {} mm into a {} mm board. A thicker board gives thicker tabs.",
                num((tab_height * 100.0).round() / 100.0),
                num(asked),
                num(start),
                num(thickness)
            ));
        }
    } else {
        ctx.before.push("Hold the plug down with tape: without tabs it comes loose on the last pass and can be thrown by the tool.".into());
    }
    ctx.before.push(format!(
        "Put a spoilboard under the board: the cut goes {} mm past its bottom.",
        num(setup.through_cut)
    ));
    cut.board = Some((board_width, board_height));
    cut.size_given = true;
    cut.through = setup.through_cut;
    cut.piece = Some([border, border, border + width, border + height]);
    cut.cut_width = Some(tool.diameter);
    Some(cut)
}

/// What of an inlay rests on the surface its pocket is cut into: the plug's
/// blank, the rectangle around the shapes grown by its margin, or loose
/// inserts, inside their pockets. The material above must be gone over it.
///
/// Gives where the file alone is simulated with that material gone, a little
/// over for the grid the simulation runs on: the blank, or the pockets the
/// tools cut, `pocket`, rounded inside corners and all. And where it is
/// surely gone, for the tools to come down fast into: the blank, or the
/// drawing grown by half the allowance, as an earlier pocket with sharp
/// inside corners may have left it.
pub(super) fn inlay_blank(regions: &[Region], pocket: &[Region], task: &Task) -> (Vec<Region>, Vec<Region>) {
    let margin = match task {
        Task::Vcarve { plug_margin, .. } => *plug_margin,
        Task::Flat {
            insert_style: InsertStyle::Backer,
            insert_margin,
            ..
        } => *insert_margin,
        Task::Flat { allowance, .. } => {
            return (offset(pocket, 0.2), offset(regions, allowance / 2.0))
        }
        _ => 0.0,
    };
    let blank = match extent(regions) {
        Some([x0, y0, x1, y1]) => {
            let m = margin + 0.2;
            vec![Region::new(vec![
                [x0 - m, y0 - m],
                [x1 + m, y0 - m],
                [x1 + m, y1 + m],
                [x0 - m, y1 + m],
            ])]
        }
        None => Vec::new(),
    };
    (blank.clone(), blank)
}
