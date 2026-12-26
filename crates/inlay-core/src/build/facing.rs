use super::*;

/// The rectangle a facing covers: the whole stock without shapes, else the
/// rectangle around the shapes grown by the margin.
fn facing_rect(regions: &[Region], stock: (f64, f64), margin: f64) -> [f64; 4] {
    match extent(regions) {
        Some(b) => [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin],
        None => [0.0, 0.0, stock.0, stock.1],
    }
}

/// A rectangle grown by `by` on every side, or shrunk by less than 0.
fn grown(rect: [f64; 4], by: f64) -> [f64; 4] {
    [rect[0] - by, rect[1] - by, rect[2] + by, rect[3] + by]
}

/// How far past the edge of its area a facing's tool's centre goes, mm,
/// when it stops past the edge; 0 when it stops on it or inside the area,
/// and for any other step.
pub(super) fn facing_past(task: &Task) -> f64 {
    match task {
        Task::Facing {
            stop: FacingStop::Past,
            stop_past,
            ..
        } => *stop_past,
        _ => 0.0,
    }
}

/// How far beyond the rectangle around its shapes a facing reaches: its own
/// margin, or, when it takes it from the inlays, the widest plug margin of
/// the inlays its shapes belong to. 0 for any other step.
pub fn facing_margin(project: &Project, step: &Step) -> f64 {
    let Task::Facing {
        margin,
        margin_auto,
        ..
    } = &step.task
    else {
        return 0.0;
    };
    if !*margin_auto {
        return *margin;
    }
    project
        .steps
        .iter()
        .filter(|other| {
            other
                .region_ids
                .iter()
                .any(|id| step.region_ids.contains(id))
        })
        .filter_map(|other| match &other.task {
            Task::Vcarve { plug_margin, .. } => Some(*plug_margin),
            Task::Flat {
                insert_margin,
                insert_style: InsertStyle::Backer,
                ..
            } => Some(*insert_margin),
            _ => None,
        })
        .reduce(f64::max)
        .unwrap_or(*margin)
}

/// Where a facing cuts and where it starts: its rectangle on the stock, and
/// how far above the surface its first pass begins. That height is the one
/// the facing gives, or the one the list gives when it is to be taken from
/// there. `None` for any other step. The rectangle is the area, grown by how
/// far the tool's centre goes past its edge when it stops past it.
pub fn facing_start(project: &Project, step_id: &str) -> Option<([f64; 4], f64)> {
    let index = project.steps.iter().position(|j| j.id == step_id)?;
    if !matches!(project.steps[index].task, Task::Facing { .. }) {
        return None;
    }
    // After a turn, on the material as it lies, from what this side's steps did.
    let lying = crate::turn::as_it_lies(project, index);
    let cell = crate::against::Grid::of(project).map_or(0.0, |grid| grid.cell);
    let project = &*lying;
    let design = project.design.as_ref()?;
    let step = &project.steps[index];
    let Task::Facing {
        above, above_auto, tool_id, ..
    } = &step.task
    else {
        return None;
    };
    let rect = grown(
        facing_rect(
            &design.placed_regions(&step.region_ids),
            design.placed_size(),
            facing_margin(project, step),
        ),
        facing_past(&step.task),
    );
    // Beside a wall of what holds a bar the tool's edge ends short: what
    // stands there is none of what it cuts. A cell off, which the stock may
    // have half cut.
    let tool = project.tools.iter().find(|tool| Some(&tool.id) == tool_id.as_ref());
    let stretch = tool.filter(|_| step.region_ids.is_empty()).and_then(|tool| free_stretch(project, tool).ok().flatten());
    let rect = stretch.map_or(rect, |stretch| {
        let [x0, x1] = stretch.cut([rect[0], rect[2]], cell);
        [x0, rect[1], x1, rect[3]]
    });
    let above = if *above_auto {
        standing_in(project, index, rect)
    } else {
        *above
    };
    Some((rect, above))
}

/// The stretch of the bar of `project`, as it lies, that `tool` may cut from
/// beside the walls of what holds it; None on the bed.
fn free_stretch(project: &Project, tool: &Tool) -> Result<Option<crate::axis::FreeStretch>, String> {
    let size = crate::views::size_of(project);
    let places = crate::axis::Places::of(project, size)?;
    Ok(places.and_then(|places| places.free_stretch(tool, size[0])))
}

/// How far glued-in material stands above the surface within `rect` when the
/// list has got to entry `index`, by the inlays' own numbers: the highest of
/// the plugs and inserts glued in before it whose blanks reach into the
/// rectangle, each as an earlier facing over it has left it.
fn standing_in(project: &Project, index: usize, rect: [f64; 4]) -> f64 {
    let Some(design) = &project.design else {
        return 0.0;
    };
    let overlap =
        |a: &[f64; 4], b: &[f64; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let mut standing: Vec<(&str, [f64; 4], f64)> = Vec::new();
    for step in &project.steps[..index] {
        match &step.task {
            Task::Glue { inlay_id } => {
                let Some(inlay) = project.steps.iter().find(|j| &j.id == inlay_id) else {
                    continue;
                };
                let (height, margin) = match &inlay.task {
                    Task::Vcarve {
                        plug_thickness,
                        engagement_depth,
                        plug_margin,
                        ..
                    } => (plug_thickness - engagement_depth, *plug_margin),
                    Task::Flat {
                        insert_thickness,
                        pocket_depth,
                        insert_margin,
                        insert_style,
                        ..
                    } => (
                        insert_thickness - pocket_depth,
                        // Loose inserts have no blank around them.
                        if *insert_style == InsertStyle::Backer {
                            *insert_margin
                        } else {
                            0.0
                        },
                    ),
                    _ => continue,
                };
                // Its pocket may be cut into a surface below the stock's.
                let height = height - inlay.task.inlay_start();
                if let Some(b) = extent(&design.placed_regions(&inlay.region_ids)) {
                    if height > 0.0 {
                        standing.push((
                            inlay_id.as_str(),
                            [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin],
                            height,
                        ));
                    }
                }
            }
            // One whose tool stays inside its area leaves material in its corners
            // and beyond it: reasoned about without the stock, it is taken to
            // lower nothing, so that a later cut starts in the air, not in
            // what it left.
            Task::Facing {
                stop: FacingStop::Inside,
                ..
            } => {}
            Task::Facing {
                depth, start_depth, ..
            } => {
                let faced = grown(
                    facing_rect(
                        &design.placed_regions(&step.region_ids),
                        design.placed_size(),
                        facing_margin(project, step),
                    ),
                    facing_past(&step.task),
                );
                for (_, blank, height) in &mut standing {
                    // One that starts below the surface takes off nothing
                    // that stands above it: it expects that material gone.
                    if overlap(blank, &faced) && *start_depth <= 0.0 {
                        *height = height.min((-depth).max(0.0));
                    }
                }
            }
            // Sawn off: what the saw left is what stands.
            Task::Saw { inlay_id, leave } => {
                for (id, _, height) in &mut standing {
                    if *id == inlay_id.as_str() {
                        *height = height.min(*leave);
                    }
                }
            }
            _ => {}
        }
    }
    standing
        .iter()
        .filter(|(_, blank, _)| overlap(blank, &rect))
        .map(|(_, _, height)| *height)
        .fold(0.0, f64::max)
}

/// Facing: an area milled flat with an end mill, from `above` the stock's
/// surface down to the step's depth below it. Without shapes the area is the
/// whole stock; with shapes, the rectangle around them grown by `margin`.
/// Where the tool stops is `stop`, with how far past the edge it goes: on the
/// edge, its centre goes right to the edge of the area, so no wall is left
/// around it above the surface; inside, its edge does, and its corners are
/// left round; past it, its centre goes that far beyond.
///
/// On the 4th axis a facing of the whole stock is laid over the free stretch
/// of the bar alone ([`crate::axis::FreeStretch`]), with a pass round its
/// edge, which leaves what stands beside a chuck a straight side.
pub(super) fn facing(
    ctx: &mut Context,
    regions: &[Region],
    stock: (f64, f64),
    above: f64,
    margin: f64,
    (stop, past): (FacingStop, f64),
    tool_id: Option<&str>,
) -> Option<Cut> {
    let depth = ctx.depth;
    let start = ctx.start;
    if start > 0.0 && start >= depth {
        ctx.errors.push(format!(
            "The facing starts {} mm deep, but it ends only {} mm deep. Start it higher.",
            num(start),
            num(depth)
        ));
        return None;
    }
    let total = above + depth;
    if total <= 0.0 {
        ctx.errors.push(
            "There is nothing to face: give the material above the surface, a depth below it, or both."
                .into(),
        );
        return None;
    }
    let (tool, cutting) = ctx.tool(tool_id, ToolKind::FlatEnd, "an end mill")?;
    if !ctx.errors.is_empty() {
        return None;
    }
    let radius = tool.diameter / 2.0;
    // With shapes, the rectangle around them: a plug's blank is one, whatever
    // the shapes on it.
    let whole = regions.is_empty();
    let stretch = if whole {
        match free_stretch(ctx.project, tool) {
            Ok(stretch) => stretch,
            Err(why) => {
                ctx.errors.push(why);
                return None;
            }
        }
    } else {
        None
    };
    let rect = facing_rect(regions, stock, margin);
    let [x0, y0, x1, y1] = rect;
    let wanted = vec![Region::new(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]])];
    // How far beyond the area the tool's centre goes, and its edge.
    let centre_beyond = stop.centre_beyond(past, radius);
    let reach = centre_beyond + radius;
    let where_to = match stop {
        // The tool's edge stays in the area.
        FacingStop::Inside => {
            let inside = centres(&wanted, &[], tool.diameter);
            // An area as wide as the tool, give or take a thousandth, leaves
            // its centre no room but a line: it is given that thousandth, for
            // one pass down the middle.
            const EXACT: f64 = 0.001;
            if inside.is_empty() && (x1 - x0).min(y1 - y0) >= tool.diameter - EXACT {
                centres(&offset(&wanted, EXACT), &[], tool.diameter)
            } else {
                inside
            }
        }
        // Cleared as an area one radius larger, the tool's centre covers
        // `wanted`, or the rectangle that far past it.
        FacingStop::Edge => centres(&offset(&wanted, radius), &[], tool.diameter),
        FacingStop::Past => {
            let [a, b, c, d] = grown(rect, past);
            let beyond = vec![Region::new(vec![[a, b], [c, b], [c, d], [a, d]])];
            centres(&offset(&beyond, radius), &[], tool.diameter)
        }
    };
    if where_to.is_empty() {
        if stop == FacingStop::Inside {
            ctx.errors.push(format!(
                "\"{}\" ({} mm) is too wide to stay inside the area, {} by {} mm. Let the tool stop on the edge, or choose a smaller end mill.",
                tool.name,
                num(tool.diameter),
                num(x1 - x0),
                num(y1 - y0)
            ));
        }
        return None;
    }
    let where_to = match &stretch {
        Some(stretch) => match stretch.room(&where_to) {
            Ok(room) => room,
            Err(why) => {
                ctx.errors.push(why);
                return None;
            }
        },
        None => where_to,
    };

    let safe = ctx.setup().safe_height;
    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    // The area has no walls: straight passes need no pass round its edge, but
    // beside what is left standing of a bar.
    // Below the surface the passes start at `start`; above it, at the
    // surface, and are lifted below.
    let params = ClearParams {
        start,
        helix: ctx.setup().helix,
        ..clear_params(tool, &cutting, total, ctx.ramp_slope())
    };
    match ctx.pattern {
        Pattern::Offset => clear_centres(&mut path, &where_to, &params),
        Pattern::Raster => raster_centres(&mut path, &where_to, &params, stretch.is_some(), ctx.direction),
    };
    ctx.helices.add(path.helices());
    let mut moves = path.finish();
    // Worked out as if the top of the standing material were the surface: lift it there.
    if above > 0.0 {
        for m in &mut moves {
            match m {
                Move::Rapid { to } | Move::Feed { to, .. } | Move::FeedTurn { to, .. } | Move::Arc { to, .. } => to[2] += above,
                Move::RapidZ { z } => *z += above,
                Move::RapidXy { .. }
                | Move::Turn { .. }
                | Move::Unwind
                | Move::ToolChange { .. }
                | Move::SpindleOn { .. }
                | Move::SpindleOff
                | Move::Dwell { .. }
                | Move::Comment { .. } => {}
            }
        }
        ctx.notes.push(if depth < 0.0 {
            format!(
                "All {} mm are cut above the stock's surface, and the cut ends {} mm above it. The tool travels {} mm above the surface.",
                num(total),
                num(-depth),
                num(safe + above)
            )
        } else {
            format!(
                "The first {} mm are cut above the stock's surface. The tool travels {} mm above the surface.",
                num(above),
                num(safe + above)
            )
        });
    }
    ctx.notes.extend(crate::axis::crown_said(ctx.project, ctx.step));
    ctx.warnings.extend(stretch.as_ref().map(|stretch| stretch.said()));
    match (stop, whole) {
        (FacingStop::Inside, true) => ctx.notes.push(format!(
            "The tool stays on the stock: it leaves the stock's corners uncut, round to {} mm.",
            num(radius)
        )),
        (FacingStop::Inside, false) => ctx.notes.push(format!(
            "The tool stays inside the area: nothing beyond it is cut, and its corners are left round to {} mm.",
            num(radius)
        )),
        (_, true) if stretch.is_some() => ctx.notes.push(format!(
            "The tool runs {} mm out over the bar's sides{}.",
            num(reach),
            if stretch.as_ref().is_some_and(|stretch| stretch.far_end_free()) { " and its free end" } else { "" }
        )),
        (_, true) => ctx.before.push(format!(
            "Keep clamps below the surface or out of the way: the tool runs {} mm out over every edge of the stock.",
            num(reach)
        )),
        (FacingStop::Edge, false) => ctx.notes.push(format!(
            "The tool's centre goes to the edge of the area, so it cuts up to {} mm beyond it.",
            num(radius)
        )),
        (FacingStop::Past, false) => ctx.notes.push(format!(
            "The tool's centre goes {} mm past the edge of the area, so it cuts up to {} mm beyond it.",
            num(past),
            num(reach)
        )),
    }
    if stop == FacingStop::Inside && above > 0.0 {
        ctx.notes.push(
            "The material standing above the surface is left in the corners of the area, and wherever it reaches beyond the area."
                .into(),
        );
    }
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves,
        // Over the area and as far as the tool reaches beyond it, and a
        // little over for the grid the simulation runs on.
        gone: (start > 0.0).then(|| {
            let reached = if stop == FacingStop::Edge {
                offset(&wanted, radius + 0.2)
            } else {
                // Round the rectangle the tool's centre covers.
                let [a, b, c, d] = grown(rect, centre_beyond);
                offset(
                    &[Region::new(vec![[a, b], [c, b], [c, d], [a, d]])],
                    radius + 0.2,
                )
            };
            Gone::over(&stretch.as_ref().map_or(reached.clone(), |stretch| stretch.of_cut(&reached, 0.2)), start)
        }),
        // What of the area is cut: all of it on the edge and past it, and
        // inside it, all but its corners, left round to the tool's radius.
        pocket: if stop == FacingStop::Inside {
            offset(&where_to, radius)
        } else {
            stretch.as_ref().map_or(wanted.clone(), |stretch| stretch.of_cut(&wanted, 0.0))
        },
        ..Cut::default()
    })
}
