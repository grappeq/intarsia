use super::*;

/// What a file's tabs do, one way for one tab and another for more: what
/// they do, and what is done with them after.
pub(super) type TabsSaying = ([&'static str; 2], &'static str);
pub(super) const CONTOUR_TABS: TabsSaying = (["is left across the cut", "are left across the cut"], "trim the edge afterwards");

/// The note of a file's tabs: how many, how wide and how thick.
pub(super) fn tabs_note(count: usize, width: &str, thick: &str, (does, then): TabsSaying) -> String {
    if count == 1 {
        format!("1 tab {width} mm wide and {thick} mm thick {}. Cut it and {then}.", does[0])
    } else {
        format!("{count} tabs {width} mm wide and {thick} mm thick {}. Cut them and {then}.", does[1])
    }
}

/// How many pieces a cut right through a `width` × `height` board frees
/// from the rest. The tool's centre runs round `rings` and along `lines`,
/// taking out `radius` on either side, but for the tabs, each given as
/// points along the track it leaves standing: a tab holds together what
/// runs beside it on either side.
pub(super) fn freed(
    (width, height): (f64, f64),
    rings: &[Vec<Point>],
    lines: &[Vec<Point>],
    radius: f64,
    tabs: &[Vec<Point>],
) -> usize {
    let board = Region::new(vec![
        [0.0, 0.0],
        [width, 0.0],
        [width, height],
        [0.0, height],
    ]);
    let mut cut = stroke(rings, true, radius);
    cut.extend(stroke(lines, false, radius));
    // Slivers thinner than the simulation sees are not pieces.
    let pieces: Vec<Region> = difference(&board, &cut)
        .into_iter()
        .filter(|r| r.area() > 0.01)
        .collect();
    let mut held: Vec<usize> = (0..pieces.len()).collect();
    fn root(held: &mut [usize], mut i: usize) -> usize {
        while held[i] != i {
            held[i] = held[held[i]];
            i = held[i];
        }
        i
    }
    // Each ring of each piece with the box round it: only those near a tab
    // are measured, though the stock round the parts has a ring for each.
    let reach = radius + 0.05;
    let rings_of: Vec<Vec<(&Vec<Point>, [f64; 4])>> = pieces
        .iter()
        .map(|piece| {
            piece
                .rings()
                .map(|ring| {
                    (
                        ring,
                        extent(&[Region::new(ring.clone())]).unwrap_or_default(),
                    )
                })
                .collect()
        })
        .collect();
    let near = |i: usize, q: Point| {
        rings_of[i].iter().any(|(ring, b)| {
            q[0] > b[0] - reach
                && q[0] < b[2] + reach
                && q[1] > b[1] - reach
                && q[1] < b[3] + reach
                && (0..ring.len())
                    .any(|k| point_segment_distance(q, ring[k], ring[(k + 1) % ring.len()]) < reach)
        })
    };
    for tab in tabs {
        // The pieces whose edge runs beside the tab, along half of it at
        // least: a corner that touches it by a hair is not held.
        let mut beside = (0..pieces.len()).filter(|&i| {
            let along = tab.iter().filter(|q| near(i, **q)).count();
            2 * along >= tab.len().max(1)
        });
        if let Some(first) = beside.next() {
            for other in beside {
                let (a, b) = (root(&mut held, first), root(&mut held, other));
                held[a] = b;
            }
        }
    }
    let apart = (0..pieces.len())
        .filter(|&i| root(&mut held, i) == i)
        .count();
    apart.saturating_sub(1)
}

/// The tabs a step puts where they are wanted, by hand, or the stretches it
/// keeps free of those worked out, as they sit on the stock, each with
/// the shape it is on and whether it is on one of the shape's holes.
#[derive(Debug, Default)]
pub(super) struct Places {
    /// The tabs are put by hand: `at` are all of them. Else `free`.
    by_hand: bool,
    pub(super) at: Vec<(u32, Point, bool)>,
    free: Vec<(u32, Vec<Point>, bool)>,
    /// How many are on no shape the step cuts, or past the end of the
    /// shape's outline, or on a hole it does not have: placed tabs, and
    /// stretches kept free.
    gone_at: usize,
    gone_free: usize,
}

impl Places {
    /// Of a contour or a flat inlay with tabs, cutting the shapes `cut`.
    pub(super) fn of(project: &Project, step: &Step, cut: &[u32]) -> Places {
        let mut out = Places {
            by_hand: step.task.tabs_by() == Some(TabsBy::Hand),
            ..Places::default()
        };
        let (at, free) = step.task.placed_tabs();
        let design = project.design.as_ref();
        for t in at {
            match design
                .filter(|_| cut.contains(&t.shape))
                .and_then(|d| d.placed_point(t.shape, t.ring, t.at))
            {
                Some(q) => out.at.push((t.shape, q, t.ring > 0)),
                None => out.gone_at += 1,
            }
        }
        for t in free {
            match design
                .filter(|_| cut.contains(&t.shape))
                .and_then(|d| d.placed_stretch(t.shape, t.ring, t.from, t.to))
            {
                Some(run) => out.free.push((t.shape, run, t.ring > 0)),
                None => out.gone_free += 1,
            }
        }
        out
    }

    /// Those on the shapes `ids`, in the coordinates `to` takes a point of
    /// the stock to.
    pub(super) fn on(&self, ids: &[u32], to: impl Fn(Point) -> Point) -> Placed {
        let mut out = Placed {
            by_hand: self.by_hand,
            ..Placed::default()
        };
        for (id, q, hole) in &self.at {
            if ids.contains(id) {
                if *hole { &mut out.hole_at } else { &mut out.at }.push(to(*q));
            }
        }
        for (id, run, hole) in &self.free {
            if ids.contains(id) {
                let run = run.iter().map(|q| to(*q)).collect();
                if *hole { &mut out.hole_free } else { &mut out.free }.push(run);
            }
        }
        out
    }
}

/// What is to be said of tabs put where they are wanted, and of the parts
/// they hold, counted over a file's cuts.
#[derive(Debug, Default)]
pub(super) struct TabsSaid {
    /// Placed tabs, and stretches kept free, on no shape the step cuts or
    /// past the end of the shape's outline.
    pub(super) gone_at: usize,
    pub(super) gone_free: usize,
    /// Those found on their shapes, but too far from every outline of the
    /// cut to stand on one.
    pub(super) far_at: usize,
    pub(super) far_free: usize,
    /// Those on a hole the cut does not have, as one another of the step's
    /// shapes covers.
    pub(super) uncut_at: usize,
    pub(super) uncut_free: usize,
    /// Outlines left without tabs for want of room between them.
    pub(super) crowded: usize,
    /// Parts held by one tab.
    pub(super) single: usize,
    /// Tabs of which less than half is left by the cut beside them.
    pub(super) cut_into: usize,
    /// Placed tabs on a cut that leaves no tabs.
    pub(super) idle: usize,
    /// Outlines cut right through with tabs put by hand, and none put on
    /// them.
    pub(super) unplaced: usize,
    /// The tabs are put by hand, and none is.
    pub(super) none_placed: bool,
}

impl TabsSaid {
    pub(super) fn of(places: &Places) -> TabsSaid {
        TabsSaid {
            gone_at: places.gone_at,
            gone_free: places.gone_free,
            none_placed: places.by_hand && places.at.is_empty() && places.gone_at == 0,
            ..TabsSaid::default()
        }
    }

    /// What a report says, of a cut right through or not: only through
    /// one does an outline with no tab put on it come loose.
    pub(super) fn add(&mut self, report: &ProfileReport, through: bool) {
        self.far_at += report.placed_lost;
        self.far_free += report.free_lost;
        self.uncut_at += report.uncut_at;
        self.uncut_free += report.uncut_free;
        self.crowded += report.crowded;
        self.single += report.tabs.iter().filter(|n| **n == 1).count();
        self.cut_into += report.cut_into;
        if through {
            self.unplaced += report.unplaced;
        }
    }

    /// One short line for each.
    pub(super) fn say(&self, warnings: &mut Vec<String>) {
        let line = |n: usize, one: &str, many: String| -> Option<String> {
            match n {
                0 => None,
                1 => Some(one.to_string()),
                _ => Some(many),
            }
        };
        let gone_at = self.gone_at;
        let gone_free = self.gone_free;
        let far_at = self.far_at;
        let far_free = self.far_free;
        let uncut_at = self.uncut_at;
        let uncut_free = self.uncut_free;
        let crowded = self.crowded;
        let single = self.single;
        let cut_into = self.cut_into;
        let idle = self.idle;
        // By hand with none put at all, said once for the whole cut.
        let unplaced = if self.none_placed { 0 } else { self.unplaced };
        warnings.extend(
            [
                (self.none_placed && self.unplaced > 0)
                    .then(|| "No tabs are placed: nothing holds what the cut frees.".to_string()),
                line(
                    unplaced,
                    "An outline has no tab placed on it: nothing holds what it frees.",
                    format!("{unplaced} outlines have no tab placed on them: nothing holds what they free."),
                ),
                line(
                    gone_at,
                    "A placed tab is on a shape this step no longer cuts, or past the end of its outline: place it again.",
                    format!("{gone_at} placed tabs are on shapes this step no longer cuts, or past the ends of their outlines: place them again."),
                ),
                line(
                    far_at,
                    "A placed tab is too far from the cut to be left: place it again.",
                    format!("{far_at} placed tabs are too far from the cut to be left: place them again."),
                ),
                line(
                    uncut_at,
                    "A placed tab is on a hole this step does not cut, as another of its shapes covers it: place it again.",
                    format!("{uncut_at} placed tabs are on holes this step does not cut, as other shapes of it cover them: place them again."),
                ),
                line(
                    gone_free,
                    "A stretch kept free of tabs is on a shape this step no longer cuts, or past the end of its outline: set it again.",
                    format!("{gone_free} stretches kept free of tabs are on shapes this step no longer cuts, or past the ends of their outlines: set them again."),
                ),
                line(
                    far_free,
                    "A stretch kept free of tabs is too far from the cut: set it again.",
                    format!("{far_free} stretches kept free of tabs are too far from the cut: set them again."),
                ),
                line(
                    uncut_free,
                    "A stretch kept free of tabs is on a hole this step does not cut, as another of its shapes covers it.",
                    format!("{uncut_free} stretches kept free of tabs are on holes this step does not cut, as other shapes of it cover them."),
                ),
                line(
                    crowded,
                    "An outline has no room for the tool between its tabs, so none are left on it.",
                    format!("{crowded} outlines have no room for the tool between their tabs, so none are left on them."),
                ),
                line(
                    idle,
                    "A placed tab is on a cut that leaves no tabs.",
                    format!("{idle} placed tabs are on cuts that leave no tabs."),
                ),
                line(
                    single,
                    "A part is held by one tab only.",
                    format!("{single} parts are held by one tab only."),
                ),
                line(
                    cut_into,
                    "A tab is cut into by the cut beside it.",
                    format!("{cut_into} tabs are cut into by the cut beside them."),
                ),
            ]
            .into_iter()
            .flatten(),
        );
    }
}

/// The tabs of a report, as [`TabLeft`]s, each point taken by `back` to the
/// stock.
pub(super) fn tabs_left(report: &ProfileReport, back: impl Fn(Point) -> Point) -> Vec<TabLeft> {
    report
        .tabs_lifted
        .iter()
        .zip(&report.tabs_placed)
        .zip(&report.tabs_outline)
        .filter(|((line, _), _)| line.len() >= 2)
        .map(|((line, &placed), outline)| {
            let line: Vec<Point> = line.iter().map(|q| back(*q)).collect();
            TabLeft {
                outline: outline.iter().map(|q| back(*q)).collect(),
                at: halfway(&line),
                placed,
            }
        })
        .collect()
}

/// The point halfway along a line.
fn halfway(line: &[Point]) -> Point {
    let total: f64 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
    let mut left = total / 2.0;
    for w in line.windows(2) {
        let d = distance(w[0], w[1]);
        if d >= left && d > 0.0 {
            let t = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        left -= d;
    }
    line.last().copied().unwrap_or([0.0, 0.0])
}


/// A contour: an end mill, a ball end mill or a V-bit taken along the outlines of the shapes, outside
/// them, inside them or on them, down to the step's depth or right through
/// the stock. Band by band, each from its start, where the material above is
/// gone already, to its depth, on its side: the shallowest first, those
/// right through the stock last, with one tool. The open lines go with the
/// last band, which is the only one of a step on drawn shapes.
pub(super) fn contour(
    ctx: &mut Context,
    bands: &[Band],
    lines: &[Vec<Point>],
    tabs: bool,
    tool_id: Option<&str>,
) -> Option<Cut> {
    let regions: Vec<Region> = bands.iter().flat_map(|b| b.regions.iter().cloned()).collect();
    let tied = ctx.step.from_model.is_some();
    // An open line has no inside and no outside. With one among the shapes
    // the whole contour runs on the line: one step cuts one way.
    if let Some(band) = bands.iter().find(|b| b.side != Side::On) {
        if !lines.is_empty() && !regions.is_empty() {
            // Said, since the shapes come out a tool's radius off from what
            // the step's own side would give.
            ctx.warnings.push(format!(
                "The shapes are cut on their outlines, not {} them: an open line is among them, and one contour cuts one way. Put them in a contour of their own to cut {} them.",
                if band.side == Side::Inside { "inside" } else { "outside" },
                if band.side == Side::Inside { "inside" } else { "outside" }
            ));
        }
    }
    let bands: Vec<Band> = bands
        .iter()
        .map(|b| Band {
            side: if lines.is_empty() { b.side } else { Side::On },
            ..b.clone()
        })
        .collect();
    let through = bands.iter().any(|b| b.through);
    // How far past the stock's bottom a band right through goes: the step's
    // through cut, or of a shape of the part, to the depth typed for it.
    // A depth typed a hair short of the bottom still counts as through: it
    // goes no distance past it.
    let (thickness, through_cut) = (ctx.project.base.thickness, ctx.setup().through_cut);
    let typed_of = move |band: &Band| tied && (band.depth - (thickness + through_cut)).abs() > 1e-9;
    let past_of = move |band: &Band| {
        if typed_of(band) {
            (band.depth - thickness).max(0.0)
        } else {
            through_cut
        }
    };
    let past = bands
        .iter()
        .filter(|b| b.through)
        .map(past_of)
        .fold(0.0, f64::max);
    let typed_through = bands.iter().any(|b| b.through && typed_of(b));
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    // A V-bit and a ball end mill cut a groove along the way, as wide as
    // its depth makes it, to a depth and without tabs.
    let grooving = chosen.and_then(|t| groove_kind(t.kind));
    let engraving = grooving.is_some();
    let vbit = chosen.is_some_and(|t| t.kind == ToolKind::VBit);
    let depth = ctx.depth;
    // An end mill whose cutting edges are shorter than the cut is deep is held to
    // the wood that really stands beside it, where the stock is known and
    // every step above could be made: below, once its path is known. A ball
    // end mill is held to its flutes as an end mill is.
    let flutes = chosen.filter(|_| !vbit).and_then(|tool| tool.flute_length);
    let on_the_stock = ctx.stock.filter(|stock| stock.whole && flutes.is_some_and(|flutes| depth > flutes));
    if vbit || (engraving && through) || on_the_stock.is_some() {
        // A cone is not held to its flute length as a cylinder is: how deep
        // it may go is checked below, against the height of its cone. A
        // ball sent through the stock is refused that, below.
        ctx.depth = 0.0;
    }
    let found = ctx.tool(
        tool_id,
        match grooving {
            Some((kind, _)) => kind,
            None => ToolKind::FlatEnd,
        },
        "an end mill, a ball end mill or a V-bit",
    );
    ctx.depth = depth;
    let (tool, cutting) = found?;
    if !ctx.errors.is_empty() || (regions.is_empty() && lines.is_empty()) {
        return None;
    }
    if let Some((_, kind)) = grooving.filter(|_| through || tabs) {
        if through {
            ctx.errors.push(format!(
                "\"{}\" is {kind}, which does not cut through the stock. Give the cut a depth.",
                tool.name
            ));
        }
        if tabs {
            ctx.errors.push(format!(
                "\"{}\" is {kind}, which leaves no tabs. Turn the tabs off.",
                tool.name
            ));
        }
        return None;
    }
    // Half the width of what the tool cuts at the level each band's cut
    // starts from: an end mill's own, a V-bit's or a ball's as wide as its
    // depth makes it.
    let mut radii: Vec<f64> = Vec::new();
    for band in &bands {
        let (depth, start) = (band.depth, band.start);
        radii.push(if engraving && !vbit {
            // A ball end mill deeper than its ball cuts with its straight
            // flutes, as wide as it is, and is held to them as an end mill is.
            tool.cutting_width_at((depth - start).max(0.0)) / 2.0
        } else if engraving {
            let (half, tip) = vbit_shape(tool);
            let reach = edge_bit(tool).map_or(f64::INFINITY, |b| b.cut_height());
            if depth - start > reach + 1e-9 {
                ctx.errors.push(format!(
                    "The cut goes {} mm deep, but the cutting edges of \"{}\" only reach {} mm up from its tip.",
                    num(depth - start),
                    tool.name,
                    num((reach * 100.0).floor() / 100.0)
                ));
                return None;
            }
            tip + (depth - start).max(0.0) * half.tan()
        } else {
            tool.diameter / 2.0
        });
    }
    let wide = if engraving {
        format!("the line \"{}\" cuts is wide", tool.name)
    } else {
        format!("\"{}\" is wide", tool.name)
    };
    // Shapes cut round outside, at whatever depth, are to leave the tool a
    // way between them.
    let (outside, radius): (Vec<Region>, f64) = bands.iter().zip(&radii).fold(
        (Vec::new(), 0.0),
        |(mut regions, most), (band, radius)| {
            if band.side != Side::Outside {
                return (regions, most);
            }
            regions.extend(band.regions.iter().cloned());
            (regions, f64::max(most, *radius))
        },
    );
    if !outside.is_empty() && offset(&outside, radius).len() < outside.len() {
        ctx.errors.push(format!(
            "Two of the shapes are closer together than {wide} ({} mm), so it cannot pass between them. Move them apart, use a smaller tool, or cut them in separate operations.",
            num(2.0 * radius)
        ));
        return None;
    }
    // Where the tool's centre runs: of each band, round each of its areas.
    let mut tracks: Vec<Vec<Vec<Region>>> = Vec::new();
    for (band, &radius) in bands.iter().zip(&radii) {
        let delta = match band.side {
            Side::Outside => radius,
            Side::Inside => -radius,
            Side::On => 0.0,
        };
        let its: Vec<Vec<Region>> = band
            .regions
            .iter()
            .map(|r| offset(std::slice::from_ref(r), delta))
            .collect();
        if its.iter().any(Vec::is_empty) {
            ctx.errors.push(format!(
                "{} ({} mm) is too wide to run inside {}.",
                if engraving {
                    format!("The line \"{}\" cuts", tool.name)
                } else {
                    format!("\"{}\"", tool.name)
                },
                num(2.0 * radius),
                match (tied, band.shapes.as_slice()) {
                    (true, [one]) => format!("shape {one}"),
                    (true, many) => format!("one of {}", crate::heights::list_of_shapes(many)),
                    (false, _) if regions.len() == 1 => "the shape".into(),
                    (false, _) => "one of the shapes".into(),
                }
            ));
            return None;
        }
        tracks.push(its);
    }
    // What the tool cannot reach of the outlines: a hole or a gap narrower
    // than it, cut outside, a neck or a corner, cut inside. Corners rounded
    // to its radius go without saying; what lies further from where it runs
    // is said, as a pocket says what it cannot cut. Shape by shape: what
    // the tool leaves of each, and how much that differs from it. Of the
    // shapes cut outside, and of those cut inside, each said once.
    let mut reached: Vec<Region> = Vec::new();
    let (mut missed, mut beyond, mut widest) = ([0.0; 2], [0.0; 2], [0.0_f64; 2]);
    for ((band, its), &radius) in bands.iter().zip(&tracks).zip(&radii) {
        for (region, track) in band.regions.iter().zip(its) {
            match band.side {
                Side::Outside => {
                    let kept = offset(track, -radius);
                    missed[0] += total_area(&kept) - region.area();
                    beyond[0] += offset(&kept, -radius)
                        .iter()
                        .map(|deep| total_area(&difference(deep, std::slice::from_ref(region))))
                        .sum::<f64>();
                    widest[0] = widest[0].max(radius);
                    reached.extend(kept);
                }
                Side::Inside => {
                    let opened = offset(track, radius);
                    missed[1] += region.area() - total_area(&opened);
                    beyond[1] += total_area(&difference(region, &offset(&opened, radius)));
                    widest[1] = widest[1].max(radius);
                    reached.extend(opened);
                }
                Side::On => {}
            }
        }
    }
    let short = beyond.map(|b| b > 0.01);
    for (k, side) in [Side::Outside, Side::Inside].into_iter().enumerate() {
        if !short[k] {
            continue;
        }
        let radius = widest[k];
        let who = if engraving {
            format!("\"{}\" at this depth", tool.name)
        } else {
            format!("\"{}\"", tool.name)
        };
        // A V-bit's width at a depth is any number: to a hundredth.
        let round = |v: f64| {
            if engraving {
                num((v * 100.0).round() / 100.0)
            } else {
                num(v)
            }
        };
        let area = num((missed[k].max(0.0) * 10.0).round() / 10.0);
        ctx.warnings.push(if side == Side::Outside {
            format!(
                "{area} mm² is left on the shapes: {who} rounds their inside corners to a {} mm radius and cannot enter a hole or a gap narrower than {} mm. What is cut is dashed on the drawing.",
                round(radius),
                round(2.0 * radius)
            )
        } else {
            format!(
                "{area} mm² of the shapes is not cut: {who} rounds inside corners to a {} mm radius and cannot enter anything narrower than {} mm. What is cut is dashed on the drawing.",
                round(radius),
                round(2.0 * radius)
            )
        });
    }
    let cuttable = if short.contains(&true) {
        outlines(&reached)
    } else {
        Vec::new()
    };

    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    for band in &bands {
        let (depth, start) = (band.depth, band.start);
        if start >= depth.min(thickness) {
            ctx.errors.push(format!(
                "The cut starts {} mm deep, but {}. Start it higher.",
                num(start),
                if band.through {
                    format!("the stock is only {} mm thick", num(thickness))
                } else {
                    format!("it goes only {} mm deep", num(depth))
                }
            ));
            return None;
        }
    }
    // The open lines go with the last band.
    let last = bands.len().saturating_sub(1);
    let lines_of = |i: usize| if i == last { lines } else { &[][..] };
    open_edges_warning(ctx, &bands, tool, &radii);
    if engraving {
        // A V-bit goes straight down and round at each depth in turn: it
        // never ramps, and its line has no wall to finish. A ball's groove
        // is cut as a V-bit's line is.
        let number = ctx.project.machine.first_tool;
        let mut path = ctx.path();
        path.start_tool(number, cutting.rpm);
        let mut gone: Option<Gone> = None;
        for (i, (band, its)) in bands.iter().zip(&tracks).enumerate() {
            let (depth, start) = (band.depth, band.start);
            let span = depth - start;
            let passes = pass_count(span, cutting.stepdown);
            let depths: Vec<f64> = (1..=passes)
                .map(|k| span * k as f64 / passes as f64)
                .collect();
            for track in its {
                follow_depths(&mut path, track, &depths, start, cutting.feed, cutting.plunge);
                // A ball is held to its flutes as an end mill is, lap by
                // lap: round each ring, all the way, at each depth in turn.
                if !vbit {
                    let laps = track.iter().flat_map(|t| t.rings()).filter(|ring| ring.len() >= 2).map(|ring| Laps {
                        along: vec![ring.iter().chain(ring.first()).copied().collect()],
                        over: Vec::new(),
                        tab_top: depth,
                        from: start,
                        to: depth,
                        laps: passes,
                    });
                    ctx.laps.extend(laps.map(|laps| (i, laps)).collect::<Vec<_>>());
                }
            }
            let along = follow_line(
                &mut path,
                lines_of(i),
                &ProfileParams {
                    tool_diameter: 0.0,
                    depth,
                    start,
                    stepdown: cutting.stepdown,
                    feed: cutting.feed,
                    plunge: cutting.plunge,
                    tabs: None,
                    ramp: 0.0,
                    finish: 0.0,
                },
            );
            if !vbit {
                ctx.laps.extend(along.into_iter().map(|laps| (i, laps)));
            }
            // Above a start depth the whole cone has to pass: as wide as it is
            // at the surface, and a little over for the grid of the simulation.
            // A ball's, as wide as it cuts with its tip so deep.
            let body = if vbit {
                let (half, tip) = vbit_shape(tool);
                2.0 * (tip + depth * half.tan()).min(tool.diameter / 2.0)
            } else {
                tool.cutting_width_at(depth)
            };
            let above = body + 0.2;
            if start > 0.0 {
                // The file alone is simulated with that much gone: said, since
                // a pocket narrower than the cone would be cut into by it.
                let said = format!(
                    "Make sure the material above the start is gone at least {} mm wide along the line: \"{}\" is that wide at the surface.",
                    num((body * 100.0).ceil() / 100.0),
                    tool.name
                );
                if !ctx.before.contains(&said) {
                    ctx.before.push(said);
                }
                let strips = Gone {
                    strips: its.iter().map(|t| (t.clone(), above, start)).collect(),
                    areas: Vec::new(),
                    lines: vec![(lines_of(i).to_vec(), above, start)],
                    heights: Vec::new(),
                };
                gone = Some(match gone {
                    Some(gone) => gone.and(strips),
                    None => strips,
                });
            }
        }
        // A ball's flutes, as an end mill's, against the wood that really
        // stands beside its groove, as wide as the ball is.
        if let Some(stock) = ctx.stock.filter(|_| !vbit && stands_on_the_stock(ctx.project, ctx.step)) {
            let along = Along::of(stock.map, &bands, &ctx.laps, tool.diameter / 2.0);
            if on_the_stock.is_some() {
                match along.reaches(tool) {
                    Ok(counted) => ctx.counted.extend(counted),
                    Err(why) => ctx.errors.push(why),
                }
            }
            run_after(ctx, || along.above_the_starts());
            for counted in &ctx.counted {
                let more = Gone::over(&counted.over, counted.gone);
                gone = Some(match gone {
                    Some(gone) => gone.and(more),
                    None => more,
                });
            }
        }
        return Some(Cut {
            tools: vec![ProgramTool {
                number,
                tool: tool.clone(),
            }],
            moves: path.finish(),
            pocket: regions,
            gone,
            lines: lines.to_vec(),
            cuttable,
            ..Cut::default()
        });
    }
    let allowance = setup.finish_allowance;
    let radius = tool.diameter / 2.0;
    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    // Tabs hold what a cut frees. On a part, only what is cut right
    // through is freed: nothing is left standing in a groove round an area.
    let tabbed = |band: &Band| tabs && (!tied || band.through);
    // Tabs put where they are wanted, on the shapes the bands cut.
    let cut_ids: Vec<u32> = bands.iter().flat_map(|b| b.shapes.iter().copied()).collect();
    let places = Places::of(ctx.project, ctx.step, &cut_ids);
    let mut said = TabsSaid::of(&places);
    // Those on shapes of a cut that leaves no tabs do nothing.
    said.idle = places
        .at
        .iter()
        .filter(|(id, _, _)| !bands.iter().any(|b| tabbed(b) && b.shapes.contains(id)))
        .count();
    let (mut short, mut kept_free, mut unplaced) = (false, 0, 0);
    let mut left_tabs: Vec<TabLeft> = Vec::new();
    let mut left = 0;
    let mut tabs_at: Vec<Vec<Point>> = Vec::new();
    let mut thick: Vec<f64> = Vec::new();
    let mut on_round = crate::axis::RoundTabs::of(ctx.project);
    let mut gone: Option<Gone> = None;
    for (i, (band, its)) in bands.iter().zip(&tracks).enumerate() {
        let (depth, start, regions) = (band.depth, band.start, &band.regions);
        // No thicker than half of what is cut, also in what a through cut has
        // left to cut below a deep start.
        let tab_thickness = if band.through {
            setup
                .tab_thickness_on(thickness)
                .min((thickness - start) / 2.0)
        } else {
            setup.tab_thickness.min((depth - start) / 2.0)
        };
        // Cutting down a little further from the material that stays leaves its edge
        // for one clean pass. Not where that would close the way between two
        // shapes, or leave the tool no room inside one.
        let further: Option<Vec<Vec<Region>>> = match band.side {
            _ if allowance <= 0.0 => None,
            Side::On => None,
            Side::Outside => (offset(regions, radius + allowance).len() >= regions.len()).then(|| {
                regions
                    .iter()
                    .map(|r| offset(std::slice::from_ref(r), radius + allowance))
                    .collect()
            }),
            Side::Inside => {
                let inner: Vec<Vec<Region>> = regions
                    .iter()
                    .map(|r| offset(std::slice::from_ref(r), -(radius + allowance)))
                    .collect();
                inner.iter().all(|t| !t.is_empty()).then_some(inner)
            }
        };
        let params = ProfileParams {
                tool_diameter: tool.diameter,
                depth,
                start,
                stepdown: cutting.stepdown,
                feed: cutting.feed,
                plunge: cutting.plunge,
                tabs: tabbed(band).then_some(Tabs {
                    height: tab_thickness + if band.through { past_of(band) } else { 0.0 },
                    width: setup.tab_width,
                    spacing: setup.tab_spacing,
                }),
                ramp: ctx.ramp_slope(),
                finish: allowance,
        };
        let placed = if tabbed(band) {
            let given = ctx.tabs_given.map(<[LaidRing]>::to_vec);
            places.on(&band.shapes, |q| q).cut_by(regions).with_given(given)
        } else {
            Placed::default()
        };
        let report = follow_with(&mut path, its, further.as_deref(), &params, &placed);
        ctx.tabs_laid.extend(report.laid.iter().cloned());
        said.add(&report, band.through);
        short |= report.short.contains(&true);
        kept_free += report.kept_free;
        unplaced += report.unplaced;
        left_tabs.extend(tabs_left(&report, |q| q));
        if let Some(step) = report.held {
            let note = held_finish(tool, allowance, step);
            if !ctx.notes.contains(&note) {
                ctx.notes.push(note);
            }
        }
        ctx.laps.extend(report.laps.into_iter().map(|laps| (i, laps)));
        // The lines after the outlines: a slot as wide as the tool, without tabs.
        let along = follow_line(&mut path, lines_of(i), &params);
        ctx.laps.extend(along.into_iter().map(|laps| (i, laps)));
        // Those on holes too, which hold what is in them.
        let these: usize = report.tabs.iter().sum::<usize>() + report.hole_tabs;
        if these > 0 && !thick.contains(&tab_thickness) {
            thick.push(tab_thickness);
        }
        left += these;
        let top = depth - params.tabs.as_ref().map_or(0.0, |t| t.height);
        // One that holds nothing keeps no piece from coming loose.
        tabs_at.extend(on_round.add(report.tabs_at, radius, [depth, top], tab_thickness));
        // Where the tool runs, down to where it starts. A hair wider than
        // the tool: the file's places are rounded to a thousandth, and a
        // cell on the very edge would else be material under a rapid move.
        if start > 0.0 {
            let strips = Gone {
                strips: its
                    .iter()
                    .chain(further.iter().flatten())
                    .map(|t| (t.clone(), tool.diameter + ROUNDING_ROOM, start))
                    .collect(),
                areas: Vec::new(),
                lines: vec![(lines_of(i).to_vec(), tool.diameter + ROUNDING_ROOM, start)],
                heights: Vec::new(),
            };
            gone = Some(match gone {
                Some(gone) => gone.and(strips),
                None => strips,
            });
        }
    }
    if let Some(stock) = ctx.stock.filter(|_| stands_on_the_stock(ctx.project, ctx.step)) {
        let along = Along::of(stock.map, &bands, &ctx.laps, radius);
        if on_the_stock.is_some() {
            match along.reaches(tool) {
                Ok(counted) => ctx.counted.extend(counted),
                Err(why) => ctx.errors.push(why),
            }
        }
        run_after(ctx, || along.above_the_starts());
        // Its file run by itself shows what it counts on gone.
        for counted in &ctx.counted {
            let more = Gone::over(&counted.over, counted.gone);
            gone = Some(match gone {
                Some(gone) => gone.and(more),
                None => more,
            });
        }
    }
    let held = bands.iter().any(|b| tabbed(b) && !b.regions.is_empty());
    said.say(&mut ctx.warnings);
    ctx.warnings.extend(on_round.said());
    ctx.notes.extend(crate::axis::crown_said(ctx.project, ctx.step));
    if tabs && left > 0 {
        thick.sort_by(f64::total_cmp);
        let (width, thick) = (
            num(setup.tab_width),
            thick.iter().map(|t| num(*t)).collect::<Vec<_>>().join(" to "),
        );
        ctx.notes.push(tabs_note(left, &width, &thick, CONTOUR_TABS));
    } else if held && unplaced > 0 {
        // Put by hand, and none put where it is cut through: said with the
        // warnings; none put on a groove needs no word.
    } else if held && (short || kept_free == 0 && said.crowded == 0 && said.cut_into == 0) {
        ctx.warnings
            .push("The outlines are too short for tabs, so none are left.".into());
    } else if held && kept_free > 0 {
        ctx.warnings
            .push("No tabs are left: the outlines are kept free of them.".into());
    } else if held {
        // The warnings said why: no room between them, or cut into.
    } else if tabs && tied {
        ctx.notes
            .push("No tabs are left: they hold what is cut right through, and nothing is.".into());
    }
    if through {
        // What is cut right through, and round what.
        let freeing: Vec<&Band> = bands.iter().filter(|b| b.through).collect();
        if freeing.iter().any(|b| !b.regions.is_empty()) && (!tabs || left == 0) {
            ctx.before.push("Hold what the cut frees down with tape: without tabs it comes loose on the last pass and can be thrown by the tool.".into());
        } else {
            // With tabs, what is cut round without one all the same: the
            // waste in a hole, an island, a part too small for tabs. A line
            // frees nothing by itself, but one that crosses itself, another
            // line or an outline closes round material.
            let rings: Vec<Vec<Point>> = bands
                .iter()
                .zip(&tracks)
                .filter(|(band, _)| band.through)
                .flat_map(|(_, its)| its.iter().flatten())
                .flat_map(|t| t.rings().cloned())
                .collect();
            let stock = ctx
                .project
                .design
                .as_ref()
                .map_or((0.0, 0.0), |d| d.placed_size());
            let loose = freed(stock, &rings, lines, radius, &tabs_at);
            if loose > 0 {
                ctx.before.push(format!(
                    "Hold what the cut frees down with tape: {} cut round without a tab and will come loose on the last pass.",
                    if loose == 1 {
                        "one piece is".to_string()
                    } else {
                        format!("{loose} pieces are")
                    }
                ));
            }
        }
        // A depth typed at the stock's thickness goes down to its bottom;
        // the step's own through cut of 0 is said as it always was.
        ctx.before.push(if past > 0.0 || !typed_through {
            format!(
                "Put a spoilboard under the stock: the cut goes {} mm past its bottom.",
                num(past)
            )
        } else {
            "Put a spoilboard under the stock: the cut goes down to its bottom.".into()
        });
    }
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves: path.finish(),
        pocket: regions,
        through: if through { past } else { 0.0 },
        gone,
        lines: lines.to_vec(),
        cuttable,
        tabs: left_tabs,
        ..Cut::default()
    })
}

/// Of a kind of tool that a contour runs as a groove along its way, to a
/// depth and as wide as that depth makes it, the kind and what such a tool
/// is called: a V-bit or a ball end mill. `None` for any other kind.
pub(super) fn groove_kind(kind: ToolKind) -> Option<(ToolKind, &'static str)> {
    match kind {
        ToolKind::VBit => Some((kind, "a V-bit")),
        ToolKind::BallEnd => Some((kind, "a ball end mill")),
        _ => None,
    }
}
