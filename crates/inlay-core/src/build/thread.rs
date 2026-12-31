use crate::geom::length;
use super::*;

/// How a thread step's holes are threaded, beside its tool.
#[derive(Debug, Clone, Copy)]
pub(super) struct Threading {
    pub(super) thread: crate::threads::Thread,
    pub(super) hand: Hand,
    /// How deep the holes start, where the material above is gone already.
    pub(super) start: f64,
    /// How far below the start the tool's end goes; `None` right through.
    pub(super) length: Option<f64>,
    /// The drilled hole's width; `None` for the thread's usual drill.
    pub(super) hole: Option<f64>,
    /// Passes in the radius; `None` for the row's, else 2.
    pub(super) passes: Option<u32>,
    /// The last pass run twice.
    pub(super) spring: bool,
    /// Added to the thread's diameter.
    pub(super) looser: f64,
    /// The holes were made outside the app: the stock is not asked for them.
    pub(super) holes_there: bool,
}

/// How much deeper than the tool's end a blind hole is to be drilled, mm, so
/// that the tool stops short of its floor.
const SHORT_OF_THE_FLOOR: f64 = 0.2;

/// What the stock as it stands holds at one hole of a thread step, over a
/// disc as wide as its cutter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum HoleInStock {
    /// Deep enough over the whole disc.
    Ready,
    /// Nothing taken at the hole's centre below where the holes start: how
    /// deep the highest of the stock over the disc stands, mm below the
    /// surface.
    Missing { top: f64 },
    /// Cut at the centre, but the stock stands at the start within the
    /// disc: about how wide the hole is, mm.
    Narrow { width: f64 },
    /// As wide as the cutter, not as deep as needed: the shallowest over the
    /// disc, mm below the surface.
    Shallow { depth: f64 },
}

/// What `map` holds at `at`, over a disc of `radius`, for a hole that starts
/// `start` mm below the surface and is to go `needed` mm below it: taken
/// over the cells whose middles lie in the disc, or the one the centre lies
/// in where none does. A cell cut to within [`crate::ops::rest::ON_THE_FLOOR`]
/// of a depth counts as cut to it.
pub(super) fn hole_in_stock(map: &HeightMap, at: Point, radius: f64, start: f64, needed: f64) -> HoleInStock {
    let tolerance = crate::ops::rest::ON_THE_FLOOR;
    let cell = map.cell;
    let range = |c: f64, s: f64, n: usize| {
        let low = ((c - radius - s) / cell - 0.5).ceil().max(0.0) as usize;
        let high = (((c + radius - s) / cell - 0.5).floor().max(-1.0) + 1.0) as usize;
        low..high.min(n)
    };
    // Each cell's depth below the surface, and how far its middle is from
    // the centre.
    let mut cells: Vec<(f64, f64)> = Vec::new();
    for iy in range(at[1], map.start[1], map.ny) {
        for ix in range(at[0], map.start[0], map.nx) {
            let [x, y] = map.centre(ix, iy);
            let off = length(x - at[0], y - at[1]);
            if off <= radius {
                cells.push((-(map.at(ix, iy) as f64), off));
            }
        }
    }
    let centre = map.sample(at[0], at[1]).map(|z| -(z as f64));
    if cells.is_empty() {
        cells.extend(centre.map(|depth| (depth, 0.0)));
    }
    let Some(centre) = centre.or_else(|| cells.first().map(|c| c.0)) else {
        // Outside the stock: nothing there to cut.
        return HoleInStock::Ready;
    };
    let shallowest = cells.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
    if shallowest >= needed - tolerance {
        return HoleInStock::Ready;
    }
    if centre <= start + tolerance {
        return HoleInStock::Missing { top: shallowest };
    }
    let wall = cells
        .iter()
        .filter(|(depth, _)| *depth <= start + tolerance)
        .map(|c| c.1)
        .fold(f64::INFINITY, f64::min);
    if wall.is_finite() {
        return HoleInStock::Narrow {
            width: 2.0 * (wall - cell / 2.0).max(0.0),
        };
    }
    HoleInStock::Shallow { depth: shallowest }
}

/// A thread too fine for wood, below this pitch, is warned of, mm.
const FINE_IN_WOOD: f64 = 1.5;

/// A thread longer than this many times its diameter is warned of.
const LONG_THREAD: f64 = 3.0;

/// The words for a share of the depth a thread should have: "half" near a
/// half, else a percentage to 5.
fn share_of(share: f64) -> String {
    if (0.45..=0.55).contains(&share) {
        "half".into()
    } else {
        format!("{}%", ((share * 20.0).round() * 5.0) as i64)
    }
}

/// "a" or "an" before a thread's name, as it is said.
pub(super) fn article(name: &str) -> &'static str {
    if name.starts_with('M') {
        "an"
    } else {
        "a"
    }
}

/// One hole of a thread step, as it is threaded.
#[derive(Debug, Clone)]
struct ThreadHole {
    /// The shapes of a part it is threaded for: two with one centre are
    /// one hole. Empty for a drawn step's.
    shapes: Vec<u32>,
    at: Point,
    /// How wide it is drilled.
    hole: f64,
    /// How deep it starts, where the material above is gone already.
    start: f64,
    /// How deep the tool's end goes.
    bottom: f64,
    /// Right through the stock.
    through: bool,
    /// How deep below the surface the hole is to go for it.
    needed: f64,
}

/// What a thread step on drawn shapes gives [`thread_cut`] beside its
/// holes, which are all alike: checked even where there are none.
struct DrawnThread {
    /// How wide the holes are drilled.
    hole: f64,
    /// How deep the thread goes from where the holes start, mm.
    long: f64,
    /// The refusal of where the holes start, said after the tool's.
    too_low: Option<String>,
    /// What is to be said of the shapes, once the step can be made.
    said: Vec<String>,
}

/// The holes of `holes` by the widths they are drilled, in the order first
/// met: each width with the shapes of its holes.
fn by_width(holes: &[ThreadHole]) -> Vec<(f64, Vec<u32>)> {
    let mut out: Vec<(f64, Vec<u32>)> = Vec::new();
    for h in holes {
        match out.iter_mut().find(|(w, _)| (w - h.hole).abs() < 1e-6) {
            Some((_, shapes)) => shapes.extend(&h.shapes),
            None => out.push((h.hole, h.shapes.clone())),
        }
    }
    out
}

/// A thread step on drawn shapes: a thread milled in the hole at the centre
/// of each shape, all of one width, start and length (see [`thread_cut`]).
pub(super) fn thread(ctx: &mut Context, regions: &[Region], how: Threading, tool_id: Option<&str>) -> Option<Cut> {
    let Threading {
        thread, start, length, hole, ..
    } = how;
    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    let pitch = thread.pitch;
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    let hole = hole.unwrap_or(thread.usual_drill());
    // How deep the tool's end goes. A thread right through goes past the
    // stock's bottom by its pitch, so that its last turn is whole.
    let through = length.is_none();
    let bottom = match length {
        // To a thousandth, upwards, as the file is written.
        None => ((thickness + setup.through_cut + pitch) * 1000.0 - 1e-6).ceil() / 1000.0,
        Some(length) => start + length,
    };
    let too_low = (start >= bottom.min(thickness)).then(|| {
        format!(
            "The holes start {} mm deep, but {}. Start them higher.",
            num(start),
            if through {
                format!("the stock is only {} mm thick", num(thickness))
            } else {
                format!("the thread ends {} mm deep", cents(bottom))
            }
        )
    });
    // How deep below the surface each hole is to go: right through, or
    // short of the tool's end by a little, which is right through where
    // that is past the stock's bottom.
    let needed = if through { thickness } else { (bottom + SHORT_OF_THE_FLOOR).min(thickness) };
    let holes = holes_in_order(regions);
    // Of the drawn shapes, as a drilling says them.
    let mut said: Vec<String> = Vec::new();
    let odd = holes.iter().filter(|h| !h.is_round()).count();
    if odd > 0 {
        said.push(format!(
            "{} not {}: {} threaded at its centre of area.",
            some_of(odd, holes.len(), "shape", "shapes"),
            if odd == 1 { "a circle" } else { "circles" },
            if odd == 1 { "it is" } else { "each is" },
        ));
    }
    let astray = holes.iter().filter(|h| !h.inside).count();
    if astray > 0 {
        said.push(format!(
            "{} bent round {} centre of area, so {} outside {}. Draw a circle where the hole is to be.",
            some_of(astray, holes.len(), "shape", "shapes"),
            if astray == 1 { "its" } else { "their" },
            if astray == 1 { "its thread lands" } else { "their threads land" },
            if astray == 1 { "it" } else { "them" }
        ));
    }
    let hollow = holes.iter().filter(|h| h.hollow).count();
    if hollow > 0 {
        said.push(format!(
            "{} hollow at {} centre of area, so {} in the hollow, outside {}. Draw a circle where the hole is to be.",
            some_of(hollow, holes.len(), "shape", "shapes"),
            if hollow == 1 { "its" } else { "their" },
            if hollow == 1 { "its thread lands" } else { "their threads land" },
            if hollow == 1 { "it" } else { "them" }
        ));
    }
    // A circle drawn as wide as the hole, or as the thread, is as meant.
    let drawn: Vec<f64> = holes
        .iter()
        .filter(|h| h.is_round())
        .map(Hole::drawn)
        .filter(|w| (w - hole).abs() > HOLE_SIZE_TOLERANCE && (w - thread.diameter).abs() > HOLE_SIZE_TOLERANCE)
        .collect();
    if !drawn.is_empty() {
        let tenths = |v: f64| num((v * 10.0).round() / 10.0);
        let low = tenths(drawn.iter().copied().fold(f64::INFINITY, f64::min));
        let high = tenths(drawn.iter().copied().fold(0.0, f64::max));
        said.push(format!(
            "{} {} drawn {} mm wide, and {} is drilled {} mm: the thread is cut at {} centre.",
            drawn.len(),
            if drawn.len() == 1 { "shape is" } else { "shapes are" },
            if low == high {
                low
            } else {
                format!("{low} to {high}")
            },
            thread.name(),
            num(hole),
            if drawn.len() == 1 { "its" } else { "each one's" }
        ));
    }
    let holes: Vec<ThreadHole> = holes
        .iter()
        .map(|h| ThreadHole {
            shapes: Vec::new(),
            at: h.at,
            hole,
            start,
            bottom,
            through,
            needed,
        })
        .collect();
    let drawn = DrawnThread {
        hole,
        long: bottom - start,
        too_low,
        said,
    };
    ctx.notes.extend(crate::axis::crown_said(ctx.project, ctx.step));
    thread_cut(ctx, &holes, regions, how, Some(drawn), tool_id)
}

/// A thread step tied to the model: a thread in each round hole of a part
/// it holds, as wide as the part has the hole, from where its material
/// begins. A hole right through the stock is threaded right through, past
/// the stock's bottom by the pitch. One through a part lifted off the
/// stock's bottom, one with a flat floor, and one ending in a point, whose
/// floor is where its full width ends, is threaded to 0.2 mm short of the
/// part's bottom or that floor, and needed down to it; one whose floor is
/// the stock's bottom is needed only as deep as the tool goes. A depth typed for a hole is where
/// its full width ends in place of the part's; typed at or past the stock's
/// thickness the hole is right through. What is left above the floors
/// (`leave`) is not taken: the hole is the part's.
pub(super) fn thread_tied(ctx: &mut Context, shapes: &[TiedShape], how: Threading, tool_id: Option<&str>) -> Option<Cut> {
    use crate::project::HoleEnd;
    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    let pitch = how.thread.pitch;
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    let upwards = |v: f64| (v * 1000.0 - 1e-6).ceil() / 1000.0;
    let mut holes: Vec<ThreadHole> = Vec::new();
    for s in shapes {
        let n = s.shape;
        let Some(hole) = s.feature.hole else {
            ctx.errors.push(format!(
                "Shape {n} is a hole whose width the part does not give, so it is not threaded."
            ));
            continue;
        };
        let start = s.cut.start;
        let full = s.cut.depth.unwrap_or(thickness);
        let (bottom, through, needed) = match hole.end {
            // Right through the stock, as the part has it or as typed: past
            // its bottom by the pitch, so that the last turn is whole.
            _ if s.cut.through && (hole.end == HoleEnd::Through || s.cut.depth.is_some()) => {
                (upwards(thickness + setup.through_cut + pitch), true, thickness)
            }
            // A floor on the stock's bottom: no drilling makes that hole,
            // so it is needed as deep as the tool goes, short of the floor.
            HoleEnd::Flat | HoleEnd::Point if full >= thickness - 1e-6 => {
                (full - SHORT_OF_THE_FLOOR, false, full - SHORT_OF_THE_FLOOR)
            }
            // Short of the floor, as in any blind hole; through a part
            // lifted off the stock's bottom, short of the part's bottom, on
            // which a drilling's point may leave less than the full width.
            HoleEnd::Through | HoleEnd::Flat | HoleEnd::Point => (full - SHORT_OF_THE_FLOOR, false, full),
        };
        if bottom <= start + 1e-9 {
            ctx.errors.push(format!(
                "Shape {n} is too shallow to thread: it starts {} mm deep, and the thread would end {} mm deep.",
                cents(start),
                cents(bottom)
            ));
            continue;
        }
        let at = Hole::of(&s.region).at;
        let alike = |h: &&mut ThreadHole| distance(h.at, at) <= 0.01 && (h.hole - hole.diameter).abs() <= HOLE_SIZE_TOLERANCE;
        match holes.iter_mut().find(alike) {
            // Two shapes of one width on one centre are one hole, the deeper,
            // threaded from where the higher starts.
            Some(other) => {
                other.shapes.push(n);
                other.start = other.start.min(start);
                if bottom > other.bottom {
                    (other.bottom, other.through, other.needed) = (bottom, through, needed);
                }
            }
            None => holes.push(ThreadHole {
                shapes: vec![n],
                at,
                hole: hole.diameter,
                start,
                bottom,
                through,
                needed,
            }),
        }
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // Every shape left out: what was said of them is why.
    if holes.is_empty() {
        let why = std::mem::take(&mut ctx.warnings);
        ctx.errors.push("No hole is left to thread.".to_string());
        ctx.errors.extend(why);
        return None;
    }
    // Nearest first, from the origin.
    let mut ordered: Vec<ThreadHole> = Vec::with_capacity(holes.len());
    let mut from = [0.0, 0.0];
    while !holes.is_empty() {
        let next = (0..holes.len())
            .min_by(|a, b| distance(from, holes[*a].at).total_cmp(&distance(from, holes[*b].at)))
            .unwrap_or(0);
        let hole = holes.remove(next);
        from = hole.at;
        ordered.push(hole);
    }
    let regions: Vec<Region> = shapes.iter().map(|s| s.region.clone()).collect();
    let cut = thread_cut(ctx, &ordered, &regions, how, None, tool_id);
    if cut.is_some() {
        ctx.notes.extend(crate::asked::ring_said(ctx.project, ctx.step));
    }
    cut
}

/// The thread of a step, in `holes`, as the thread milling plan's path says
/// (see [`crate::ops::thread`]): down the middle of each hole, round its
/// wall one pitch to a turn, in passes of equal area in the radius out to the
/// circle [`crate::threads::circle`] gives, with the last run again when
/// asked. The feed at the teeth is the row's in every pass, so that a pass on
/// a smaller circle is written slower. `drawn` is what a step on drawn
/// shapes says of them.
///
/// Unless the step says the holes are there, each is looked for in the stock
/// as the steps before leave it, where that is known.
fn thread_cut(
    ctx: &mut Context,
    holes: &[ThreadHole],
    regions: &[Region],
    how: Threading,
    drawn: Option<DrawnThread>,
    tool_id: Option<&str>,
) -> Option<Cut> {
    use crate::heights::{capital, shapes_named};
    use crate::ops::thread::{half_turns, Helix};
    use crate::threads::{self, CircleError, Cutter};
    let Threading {
        thread,
        hand,
        passes,
        spring,
        looser,
        holes_there,
        ..
    } = how;
    let thickness = ctx.project.base.thickness;
    let name = thread.name();
    // As in "an M4 thread".
    let short = thread.short_name();
    let pitch = thread.pitch;
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    // Checked below, against the tool's reach.
    ctx.depth = 0.0;
    let (tool, cutting) = ctx.tool(tool_id, ToolKind::ThreadMill, "a thread mill")?;
    let d = tool.diameter;

    if let Some(rows) = tool.teeth_rows.filter(|rows| *rows > 1) {
        ctx.errors.push(format!(
            "\"{}\" has {rows} rows of teeth: a thread mill with more than one is not cut with yet. Choose one with a single row.",
            tool.name
        ));
    }
    // An angle not given, or given as 0, is taken as the profile's.
    if let Some(angle) = tool.tip_angle.filter(|a| *a > 0.0 && (a - 60.0).abs() > 0.5) {
        ctx.errors.push(format!(
            "The teeth of \"{}\" are {}°, and a thread here has a 60° profile.",
            tool.name,
            num(angle)
        ));
    }
    let cutter = Cutter {
        diameter: d,
        tip_flat: tool.tip_flat,
    };
    // Whether the circle is there with the fit as the thread has it: where
    // it is and "Looser by" takes it away, that is what is said.
    let fits_as_drawn = threads::circle(thread, 0.0, cutter).is_ok_and(|c| c.radius >= threads::SMALLEST_CIRCLE);
    let circle = match threads::circle(thread, looser, cutter) {
        Ok(circle) if circle.radius >= threads::SMALLEST_CIRCLE => Some(circle),
        Err(CircleError::ToothTooFlat { tip_flat, finest, .. }) => {
            ctx.errors.push(format!(
                "The flat on the teeth of \"{}\" is {} mm, too wide for a pitch of {} mm: the finest it cuts is {} mm.",
                tool.name,
                num(tip_flat),
                num(pitch),
                num(finest)
            ));
            None
        }
        Ok(_) | Err(CircleError::CutterTooWide { .. }) if fits_as_drawn && looser < 0.0 => {
            ctx.errors.push(format!(
                "Looser by {} mm leaves \"{}\" no room to go round inside {} {short} thread: make the fit less tight.",
                num(looser),
                tool.name,
                article(&short)
            ));
            None
        }
        Ok(_) | Err(CircleError::CutterTooWide { .. }) => {
            ctx.errors.push(format!(
                "\"{}\" is {} mm across its teeth, too wide to go round inside {} {short} thread.",
                tool.name,
                num(d),
                article(&short)
            ));
            None
        }
    };
    let usual = thread.usual_drill();
    let widths = match &drawn {
        Some(drawn) => vec![(drawn.hole, Vec::new())],
        None => by_width(holes),
    };
    for (hole, shapes) in &widths {
        let hole = *hole;
        let fit = circle.map_or(
            if hole <= d + 1e-9 { threads::HoleFit::TooNarrow } else { threads::HoleFit::Fits },
            |c| threads::hole_fit(thread, hole, d, c.radius),
        );
        if fit == threads::HoleFit::TooNarrow {
            ctx.errors.push(if shapes.is_empty() {
                format!(
                    "\"{}\" is {} mm across its teeth, and the hole is {} mm: it does not go in.{}",
                    tool.name,
                    num(d),
                    num(hole),
                    if usual > d + 1e-9 {
                        format!(" Drill the hole {} mm.", num(usual))
                    } else {
                        String::new()
                    }
                )
            } else {
                format!(
                    "{} a hole {} mm wide, and \"{}\" is {} mm across its teeth: it does not go in.",
                    capital(&shapes_named(shapes, "is", "are")),
                    cents(hole),
                    tool.name,
                    num(d)
                )
            });
        } else if fit == threads::HoleFit::NothingLeft {
            ctx.errors.push(if shapes.is_empty() {
                format!("The hole is {} mm wide: nothing is left for {} {short} thread.", num(hole), article(&short))
            } else {
                format!(
                    "{} a hole {} mm wide: nothing is left for {} {short} thread.",
                    capital(&shapes_named(shapes, "is", "are")),
                    cents(hole),
                    article(&short)
                )
            });
        }
    }
    let (said, deepest) = match drawn {
        Some(drawn) => {
            ctx.errors.extend(drawn.too_low);
            (drawn.said, Some((drawn.long, Vec::new())))
        }
        None => (
            Vec::new(),
            holes
                .iter()
                .max_by(|a, b| (a.bottom - a.start).total_cmp(&(b.bottom - b.start)))
                .map(|h| (h.bottom - h.start, h.shapes.clone())),
        ),
    };
    // How far the tool reaches: to its shoulder, where the tool gives one,
    // else as long as its cutting edges.
    let reach = tool.shoulder_length.or(tool.flute_length);
    if let (Some(reach), Some((long, shapes))) = (reach, deepest) {
        if long > reach + 1e-9 {
            ctx.errors.push(if shapes.is_empty() {
                format!("The thread goes {} mm deep, but \"{}\" reaches only {} mm.", cents(long), tool.name, num(reach))
            } else {
                format!(
                    "The thread in {} goes {} mm deep, but \"{}\" reaches only {} mm.",
                    crate::heights::list_of_shapes(&shapes),
                    cents(long),
                    tool.name,
                    num(reach)
                )
            });
        }
    }
    let Some(circle) = circle else {
        return None;
    };
    // The row's feed is the centre's for the thread the tool is sold for;
    // its teeth are kept at what that means in every pass.
    let teeth = threads::teeth_feed(cutting.feed, threads::sold_for(tool.thread_diameter, d, thread), d);
    let count = threads::pass_count(passes.or(cutting.passes));
    let passes_of = |hole: f64| threads::passes(hole, d, circle.radius, Some(count), spring, teeth);
    // Of each width of hole that takes the tool: no pass cuts more than
    // half the tool's width into the wall, and none is fed slower than a
    // feed to cut with.
    let ordinal = |i: usize| match i {
        0 => "first".to_string(),
        1 => "second".to_string(),
        2 => "third".to_string(),
        i => format!("{}th", i + 1),
    };
    if ctx.errors.is_empty() {
        for (hole, shapes) in &widths {
            let all = passes_of(*hole);
            let whose = if shapes.is_empty() {
                String::new()
            } else {
                format!(" in {}", crate::heights::list_of_shapes(shapes))
            };
            let deepest = all
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.cut.total_cmp(&b.1.cut))
                .filter(|(_, p)| p.cut > d / 2.0 + 1e-9);
            if let Some((i, deepest)) = deepest {
                ctx.errors.push(format!(
                    "The {} pass{whose} would cut {} mm into the wall of the hole, more than half the width of \"{}\", {} mm. Drill the hole wider or take more passes.",
                    ordinal(i),
                    cents(deepest.cut),
                    tool.name,
                    num(d / 2.0)
                ));
            }
            if let Some(slowest) = all.iter().find(|p| p.feed < threads::LEAST_FEED) {
                ctx.errors.push(format!(
                    "On its circle of {} mm{whose}, \"{}\" would be fed only {} mm/min at its centre to keep its teeth at {} mm/min: choose a narrower thread mill, or give its row a faster feed.",
                    num(slowest.radius),
                    tool.name,
                    num(slowest.feed),
                    num(teeth.round())
                ));
            }
        }
        // Above its teeth a thread mill is as wide as its neck: where the
        // thread is longer than the teeth are tall, the neck goes down the
        // threaded hole, and on the last pass it may reach its crests.
        let teeth_tall = tool.teeth_rows.unwrap_or(1) as f64 * pitch;
        if let Some(neck) = tool.neck_diameter {
            let rubbed = holes
                .iter()
                .filter(|h| h.bottom - h.start > teeth_tall + 1e-9 && circle.radius + neck / 2.0 > h.hole / 2.0 + 1e-9)
                .min_by(|a, b| a.hole.total_cmp(&b.hole));
            if let Some(h) = rubbed {
                ctx.errors.push(format!(
                    "The neck of \"{}\" is {} mm wide: on the last pass it would rub the wall of the {} mm hole above its teeth{}. Choose a thread mill with a slimmer neck.",
                    tool.name,
                    num(neck),
                    cents(h.hole),
                    if h.shapes.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", crate::heights::list_of_shapes(&h.shapes))
                    }
                ));
            }
        }
    }
    if !ctx.errors.is_empty() || holes.is_empty() {
        return None;
    }
    ctx.warnings.extend(said);
    // A hole narrower than the thread's smallest bore: the first pass takes
    // the more.
    for (hole, shapes) in &widths {
        if *hole >= thread.minor() - 1e-9 {
            continue;
        }
        let first = passes_of(*hole).first().map_or(0.0, |p| p.cut);
        ctx.warnings.push(format!(
            "{}, under the {} mm {} wants at the least: the first pass cuts {} mm into the wall.",
            if shapes.is_empty() {
                format!("The hole is {} mm wide", num(*hole))
            } else {
                format!("{} a hole {} mm wide", capital(&shapes_named(shapes, "is", "are")), cents(*hole))
            },
            cents(thread.minor()),
            name,
            cents(first)
        ));
    }
    for (hole, shapes) in &widths {
        let largest = thread.largest_bore();
        if *hole <= largest + 1e-9 {
            continue;
        }
        let share = ((thread.diameter - hole) / 2.0 / thread.depth()).max(0.0);
        ctx.warnings.push(format!(
            "{}, and {name} wants {} to {} mm: the thread comes out about {} as deep as it should.",
            if shapes.is_empty() {
                format!("The hole is {} mm wide", num(*hole))
            } else {
                format!("{} a hole {} mm wide", capital(&shapes_named(shapes, "is", "are")), cents(*hole))
            },
            cents(thread.minor()),
            cents(largest),
            share_of(share)
        ));
    }
    if circle.warns {
        ctx.warnings.push(format!(
            "\"{}\" is {}% of the thread's width: the flanks come out {} mm thin. A looser fit, not a fault.",
            tool.name,
            (d / thread.diameter * 100.0).round() as i64,
            num(circle.left_across)
        ));
    }
    // Whether each hole is there, as wide as the cutter and as deep as the
    // thread needs, in the stock as the steps before leave it; or, where
    // the step says the holes are there, what it counts on.
    if holes_there {
        let first = &holes[0];
        let alike = holes
            .iter()
            .all(|h| (h.hole - first.hole).abs() < 1e-6 && (h.needed - first.needed).abs() < 1e-6);
        ctx.notes.push(if alike {
            format!(
                "Make sure each hole is there, {} mm wide and {}: the app did not check.",
                num(first.hole),
                if first.needed >= thickness {
                    "right through".to_string()
                } else {
                    format!("at least {} mm deep", num(first.needed))
                }
            )
        } else {
            "Make sure each hole is there, as wide and as deep as the part has it: the app did not check.".to_string()
        });
        ctx.notes.push(
            "The holes are taken as there, as the step says: the simulation shows the tool going down where the stock has none."
                .to_string(),
        );
    } else if let Some(stock) = ctx.stock {
        let tenths = |v: f64| num((v * 10.0).round() / 10.0);
        let mut faults: Vec<String> = Vec::new();
        for h in holes {
            let place = format!("X {}, Y {}", tenths(h.at[0]), tenths(h.at[1]));
            let through = h.needed >= thickness;
            faults.push(match hole_in_stock(stock.map, h.at, d / 2.0, h.start, h.needed) {
                HoleInStock::Ready => continue,
                HoleInStock::Missing { top } => format!(
                    "There is no hole at {place}: the stock stands {} mm high where the tool goes down. Drill it first, {} mm wide{}.",
                    tenths((h.bottom.min(h.needed) - top).max(0.1)),
                    num(h.hole),
                    if through {
                        ", right through".to_string()
                    } else {
                        format!(" and {} mm deep", num(h.needed))
                    }
                ),
                HoleInStock::Narrow { width } => format!(
                    "The hole at {place} is about {} mm wide in the stock, and the tool is {} mm.",
                    tenths(width),
                    num(d)
                ),
                HoleInStock::Shallow { depth } => format!(
                    "The hole at {place} is {} mm deep, and the thread needs {}.",
                    tenths(depth),
                    if through {
                        "it right through".to_string()
                    } else {
                        format!("{} mm", num(h.needed))
                    }
                ),
            });
        }
        // The first few, and how many more.
        const SAID: usize = 3;
        if faults.len() > SAID {
            let more = faults.len() - SAID;
            faults.truncate(SAID);
            faults.push(format!(
                "{more} more {} not ready for the thread either.",
                if more == 1 { "hole is" } else { "holes are" }
            ));
        }
        // A step above that could not be made may be what made a hole.
        if !faults.is_empty() && !stock.not_made.is_empty() {
            let names: Vec<String> = stock
                .not_made
                .iter()
                .filter_map(|&i| ctx.project.steps.get(i))
                .map(|step| format!("\"{}\"", step.name))
                .collect();
            let (list, them) = match names.as_slice() {
                [one] => (one.clone(), "it"),
                [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "them"),
                [] => (String::new(), "them"),
            };
            faults.push(format!(
                "{list} further up the list could not be made, so the holes are looked for without {them}."
            ));
        }
        ctx.errors.extend(faults);
        // The steps that made the holes, and that took the material above
        // where they start.
        let over: Vec<(Vec<Region>, f64)> = holes
            .iter()
            .map(|h| (vec![disc(h.at, d / 2.0)], h.needed))
            .chain(
                holes
                    .iter()
                    .filter(|h| h.start > 0.0)
                    .map(|h| (vec![disc(h.at, circle.radius + d / 2.0)], h.start)),
            )
            .collect();
        run_after_over(ctx, &over);
    } else {
        ctx.warnings.push(
            "Whether the holes are there could not be checked: the steps before this one are not built.".to_string(),
        );
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    let material = ctx.material.key();
    if material.contains("wood") && pitch < FINE_IN_WOOD {
        ctx.warnings.push(format!(
            "A thread this fine in {material} is weak across the grain. Makera gives no feed for it."
        ));
    }
    // The thread itself, without the pitch a thread right through goes on.
    let long = holes
        .iter()
        .map(|h| if h.through { thickness - h.start } else { h.bottom - h.start })
        .fold(0.0, f64::max);
    if long > LONG_THREAD * thread.diameter + 1e-9 {
        ctx.warnings.push(format!(
            "The thread is {} mm long, more than 3 times its width: the far end adds little and the tool bends.",
            cents(long)
        ));
    }


    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let back_off = PECK_BACK_OFF.min(path.clearance());
    for h in holes {
        let at = h.at;
        let above = -h.start + path.clearance();
        let turns = half_turns(-h.bottom, -h.start, pitch);
        for (pass, one) in passes_of(h.hole).iter().enumerate() {
            let helix = Helix {
                at,
                radius: one.radius,
                pitch,
                bottom: -h.bottom,
                half_turns: turns,
                hand,
            };
            let begin = helix.start();
            match hand {
                // Down the middle of the hole to the bottom: fed the first
                // time, and after that fast to just above the bottom, where
                // chips may lie, and fed the rest.
                Hand::Right => {
                    if pass == 0 {
                        path.rapid_to(at, above);
                    } else {
                        let here = path.position().map_or(above, |p| p[2]);
                        path.rapid_z((begin[2] + back_off).min(here));
                    }
                    path.feed_to(begin, cutting.plunge);
                }
                // To the top of the helix, above where the holes start.
                Hand::Left => {
                    let over = above.max(begin[2]);
                    if pass == 0 {
                        path.rapid_to(at, over);
                    } else {
                        path.rapid_z(over);
                    }
                    path.feed_to(begin, cutting.plunge);
                }
            }
            helix.cut(&mut path, one.feed);
            // Up the middle after a left-hand pass, which ends at the bottom.
            if hand == Hand::Left {
                path.rapid_z(above);
            }
        }
        path.retract();
    }

    // What was done of the cutter's size, as the step's facts say it.
    let mm = |v: f64| format!("{:.3}", v.max(0.0));
    ctx.notes.push(match tool.tip_flat {
        Some(_) => format!("Taken back for the cutter's size: {} mm.", mm(circle.taken_back)),
        None => format!(
            "Taken back for the cutter's size: nothing, as \"{}\" gives no flat on its teeth.",
            tool.name
        ),
    });
    ctx.notes.push(format!("Flanks still thinned by: {} mm.", mm(circle.left_across)));
    ctx.notes.push(format!(
        "{name} {}, in {} {} round each hole{}, the feed at the teeth {} mm/min.",
        match hand {
            Hand::Right => "right hand, climbing from the bottom",
            Hand::Left => "left hand, going down from the top",
        },
        count,
        if count == 1 { "pass" } else { "passes" },
        if spring { " and the last once more" } else { "" },
        num(teeth.round())
    ));
    let outer = circle.radius + d / 2.0;
    ctx.notes.push(format!(
        "The simulation shows the hole at the thread's outer width, {} mm. The thread itself is not drawn.",
        cents(2.0 * outer)
    ));
    // Above its reach a thread mill is as wide as its shank: in a hole that
    // starts below the surface that part may come below the surface too.
    let lowest = holes.iter().map(|h| h.bottom).fold(0.0, f64::max);
    let narrowest = holes.iter().map(|h| h.hole).fold(f64::INFINITY, f64::min);
    if let Some(reach) = reach.filter(|reach| lowest > *reach && tool.shank_diameter > narrowest) {
        ctx.before.push(format!(
            "Make sure the material above the start is gone at least {} mm wide over each hole: the shank of \"{}\", that wide, comes {} mm below the surface.",
            num(tool.shank_diameter),
            tool.name,
            cents(lowest - reach)
        ));
    }
    let past = holes
        .iter()
        .filter(|h| h.through)
        .map(|h| h.bottom - thickness)
        .fold(0.0, f64::max);
    if holes.iter().any(|h| h.through) {
        ctx.before.push(format!(
            "Put a spoilboard under the stock: the thread mill goes {} mm past its bottom.",
            cents(past)
        ));
    }
    // Over each hole, a little wider than the thread for the grid the
    // simulation runs on, down to where it starts: the teeth come out of the
    // top of each hole there.
    let gone = holes
        .iter()
        .filter(|h| h.start > 0.0)
        .map(|h| Gone::over(&[disc(h.at, outer + 0.2)], h.start))
        .reduce(Gone::and);
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves: path.finish(),
        pocket: regions.to_vec(),
        // The threads at their outer width, for the drawing.
        cuttable: outlines(&holes.iter().map(|h| disc(h.at, outer)).collect::<Vec<_>>()),
        through: past,
        gone,
        ..Cut::default()
    })
}

/// The circle a thread step's tool bores each hole out to, its radius, mm:
/// the thread's outer width as the simulation shows it. None where the step
/// is no thread, or its tool is not chosen or cannot cut it.
pub(crate) fn thread_outer_radius(project: &Project, step: &Step) -> Option<f64> {
    let Task::Thread {
        diameter,
        pitch,
        looser,
        tool_id,
        ..
    } = &step.task
    else {
        return None;
    };
    let tool = project.tools.iter().find(|t| Some(&t.id) == tool_id.as_ref())?;
    let circle = crate::threads::circle(
        crate::threads::Thread::new(*diameter, *pitch),
        *looser,
        crate::threads::Cutter {
            diameter: tool.diameter,
            tip_flat: tool.tip_flat,
        },
    )
    .ok()?;
    Some(circle.radius + tool.diameter / 2.0)
}

/// The centre of area of a shape's outline, where a hole of it is drilled
/// or threaded.
pub(crate) fn hole_centre(region: &Region) -> Point {
    Hole::of(region).at
}
