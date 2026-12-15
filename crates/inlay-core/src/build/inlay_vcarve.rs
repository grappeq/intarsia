use super::*;
use crate::ops::vcarve::{plug_relief, vcarve, vcarve_plug, VcarveParams};
pub(super) use crate::ops::vcarve::VcarveError;
pub(super) use crate::project::VcarveTuning;

/// Half angle in radians and tip flat radius in mm of a V-bit.
/// A V-carve inlay's finer points, or the usual ones for anything else.
fn vcarve_tuning(task: &Task) -> VcarveTuning {
    match task {
        Task::Vcarve { tuning, .. } => *tuning,
        _ => VcarveTuning::default(),
    }
}

/// The tools of a V-carve step, checked, and how the V-bit is to be run.
struct VcarveSetup<'a> {
    vbit: &'a Tool,
    vbit_rpm: u32,
    end_mills: Vec<(&'a Tool, CuttingSettings)>,
    params: VcarveParams,
}

/// Looks up and checks the tools of a V-carve step. `flat_depth` is how far the
/// floor is below the level where the outline is met; `ctx.depth` is how far
/// it is below the surface.
fn vcarve_setup<'a>(
    ctx: &mut Context<'a>,
    flat_depth: f64,
    end_mill_ids: &[String],
    vbit_id: Option<&str>,
) -> Option<VcarveSetup<'a>> {
    let vbit = ctx.tool(vbit_id, ToolKind::VBit, "a V-bit");
    let end_mills = ctx.end_mills(end_mill_ids);
    let (vbit, vcutting) = vbit?;
    let end_mills = end_mills?;
    if !ctx.errors.is_empty() {
        return None;
    }

    // On a flat floor only the bit's tip cuts, so passes further apart than
    // this leave ridges higher than the inlay allows whatever the tool's own
    // stepover says (tool libraries often give a share of the body diameter).
    let (half_angle, tip_radius) = vbit_shape(vbit);
    let floor_ridge = vcarve_tuning(&ctx.step.task).floor_ridge;
    let floor_stepover = 2.0 * tip_radius + 2.0 * floor_ridge * half_angle.tan();
    if vcutting.stepover > floor_stepover + 0.005 {
        ctx.notes.push(format!(
            "On the flat floor \"{}\" takes passes {} mm apart, not the {} mm of its cutting settings, to keep the ridges between them to {} mm.",
            vbit.name,
            num((floor_stepover * 100.0).round() / 100.0),
            num(vcutting.stepover),
            num(floor_ridge)
        ));
    }
    let params = VcarveParams {
        half_angle,
        tip_radius,
        depth: flat_depth,
        stepdown: vcutting.stepdown,
        stepover: vcutting.stepover.min(floor_stepover),
        feed: vcutting.feed,
        plunge: vcutting.plunge,
    };
    let reach = params.radius_at(ctx.depth);
    if reach > vbit.diameter / 2.0 + 1e-9 {
        ctx.errors.push(format!(
            "At {} mm deep \"{}\" would have to be {} mm wide, but it is {} mm. Use a wider V-bit or a shallower cut.",
            num(ctx.depth),
            vbit.name,
            num(reach * 2.0),
            num(vbit.diameter)
        ));
        return None;
    }
    Some(VcarveSetup {
        vbit,
        vbit_rpm: vcutting.rpm,
        end_mills,
        params,
    })
}

/// Clears `floor` with the end mills that are chosen, in order, then loads
/// the V-bit. Returns the floor the end mills cut and the tools used so far;
/// the V-bit is the last of them.
fn clear_floor_then_load_vbit(
    ctx: &mut Context,
    setup: &VcarveSetup,
    path: &mut PathBuilder,
    floor: &[Region],
    matters: Option<&[Region]>,
    whose: &str,
) -> (Vec<Region>, Vec<ProgramTool>) {
    let mut number = ctx.project.machine.first_tool;
    let (cleared, mut tools) = ctx.clear_in_order(
        path,
        floor,
        matters,
        &setup.end_mills,
        &mut number,
        &format!("the {whose} flat floor"),
        true,
    );
    if !floor.is_empty() && tools.is_empty() {
        ctx.notes.push(if setup.end_mills.is_empty() {
            format!("No end mill is chosen, so the V-bit clears the {whose} flat floor on its own, which takes much longer.")
        } else {
            format!("The V-bit clears the {whose} flat floor on its own, which takes much longer.")
        });
    }
    path.start_tool(number, setup.vbit_rpm);
    tools.push(ProgramTool {
        number,
        tool: setup.vbit.clone(),
    });
    (cleared, tools)
}

/// Tells why a shape could not be carved. `to_drawing` takes a place in the
/// part's own board to the drawing.
fn carving_failed(ctx: &mut Context, e: VcarveError, to_drawing: impl Fn(Point) -> Point) {
    ctx.errors.push(carving_error(&e, to_drawing));
}

pub(super) fn carving_error(e: &VcarveError, to_drawing: impl Fn(Point) -> Point) -> String {
    // To the hundredth, and never "-0".
    let place = |v: f64| num((v * 100.0).round() / 100.0 + 0.0);
    match e {
        VcarveError::Crossing(at) => {
            let [x, y] = to_drawing(*at);
            format!(
                "A shape's outlines cross near X {} Y {} mm, by more than rounding to a thousandth of a millimetre can account for, so that it cannot be carved. Redraw it there so that they do not.",
                place(x),
                place(y)
            )
        }
        VcarveError::Unsure(at) => {
            let [x, y] = to_drawing(*at);
            format!(
                "The middle line of a shape near X {} Y {} mm could not be worked out reliably, so it is not carved: its outline has very fine detail close together there. Simplify the outline there.",
                place(x),
                place(y)
            )
        }
        VcarveError::Geometry(_) => {
            "A shape could not be carved: its outline may cross itself or be too small to work out."
                .to_string()
        }
    }
}

/// A V-carved pocket: an end mill (when one is chosen and fits) clears the
/// flat floor, then the V-bit cuts the sloped walls, the corners and whatever
/// floor is left.
pub(super) fn vcarve_pocket(
    ctx: &mut Context,
    regions: &[Region],
    end_mill_ids: &[String],
    vbit_id: Option<&str>,
) -> Option<Cut> {
    let setup = vcarve_setup(ctx, ctx.depth, end_mill_ids, vbit_id)?;
    let floor = setup.params.floor(regions);
    let mut path = ctx.path();
    let (cleared, tools) =
        clear_floor_then_load_vbit(ctx, &setup, &mut path, &floor, None, "pocket's");
    if let Err(e) = vcarve(&mut path, regions, &cleared, &setup.params) {
        carving_failed(ctx, e, |q| q);
        return None;
    }
    Some(Cut {
        tools,
        moves: path.finish(),
        pocket: regions.to_vec(),
        board: None,
        ..Cut::default()
    })
}

pub(super) struct PlugShape {
    pub(super) engagement: f64,
    /// Space the pocket leaves under the plug.
    pub(super) glue_gap: f64,
    /// Cut the tips of narrow ridges back by the glue gap.
    pub(super) relief: bool,
    /// How far below the finished face a relief cut stays.
    pub(super) relief_keep: f64,
    pub(super) saw_gap: f64,
    pub(super) margin: f64,
    /// The plug will be cut out of a larger board afterwards.
    pub(super) cut_out: bool,
}

/// The plug of a V-carve task: the shapes mirrored, left standing in a blank
/// that is otherwise cut down to a flat floor. Turned over, the shapes go
/// `engagement` deep into the pocket and the floor ends up `saw_gap` above
/// the stock.
pub(super) fn vcarve_plug_cut(
    ctx: &mut Context,
    regions: &[Region],
    plug: PlugShape,
    end_mill_ids: &[String],
    vbit_id: Option<&str>,
) -> Option<Cut> {
    let setup = vcarve_setup(ctx, plug.saw_gap, end_mill_ids, vbit_id)?;
    let p = &setup.params;
    if regions.is_empty() {
        return None;
    }

    // The bit runs this far outside the shapes at floor depth.
    let needed = p.radius_at(plug.saw_gap) + 0.5;
    if plug.margin < needed {
        ctx.errors.push(format!(
            "The blank beyond the shapes, {} mm, is too small: the V-bit needs {} mm around the shapes.",
            num(plug.margin),
            num((needed * 10.0).ceil() / 10.0)
        ));
        return None;
    }

    // The blank is the shapes' bounding box plus the margin. Mirrored left to
    // right, because the plug goes in face down.
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for q in regions.iter().flat_map(|r| r.outer.iter()) {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    let (width, height) = (x1 - x0 + 2.0 * plug.margin, y1 - y0 + 2.0 * plug.margin);
    let place = |ring: &Vec<Point>| -> Vec<Point> {
        ring.iter()
            .map(|q| [x1 + plug.margin - q[0], q[1] - (y0 - plug.margin)])
            .collect()
    };
    // The union also puts the rings the right way round again.
    let shapes = union(
        &regions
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
    let frame = PlugFrame {
        mirror_x: x1 + plug.margin,
        offset_y: y0 - plug.margin,
    };
    // A place in the blank, told on the drawing.
    let to_drawing = |q: Point| frame.to_base(q);

    // On a plug cut out of a larger board, the end mills clear out over its
    // edge: see `edge_overrun`.
    let largest = setup
        .end_mills
        .iter()
        .map(|(tool, _)| tool.diameter)
        .fold(0.0, f64::max);
    let overrun = if plug.cut_out && largest > 0.0 {
        edge_overrun(largest, plug.margin - plug.saw_gap * p.tan())
    } else {
        0.0
    };
    let ground = if overrun > 0.0 {
        offset(std::slice::from_ref(&blank), overrun)
    } else {
        vec![blank.clone()]
    };
    let standing = offset(&shapes, plug.saw_gap * p.tan());
    let floor: Vec<Region> = ground
        .iter()
        .flat_map(|r| difference(r, &standing))
        .collect();
    let mut path = ctx.path();
    let (cleared, tools) = clear_floor_then_load_vbit(
        ctx,
        &setup,
        &mut path,
        &floor,
        (overrun > 0.0).then_some(std::slice::from_ref(&blank)),
        "plug's",
    );
    if let Err(e) = vcarve_plug(&mut path, &shapes, &blank, &cleared, plug.engagement, p) {
        carving_failed(ctx, e, to_drawing);
        return None;
    }
    if plug.relief {
        match plug_relief(
            &mut path,
            &shapes,
            plug.engagement,
            plug.glue_gap,
            plug.relief_keep,
            p,
        ) {
            Ok(length) if length >= 0.5 => ctx.notes.push(format!(
                "The plug's narrow ridges and corner edges are cut back along {} mm, by up to {} mm, to leave room for glue.",
                num(length.round()),
                num(((plug.glue_gap + p.tip_radius / p.tan()) * 100.0).round() / 100.0)
            )),
            Ok(_) => {}
            Err(e) => {
                carving_failed(ctx, e, to_drawing);
                return None;
            }
        }
    }
    if !plug.cut_out {
        ctx.before.push(format!(
            "Keep clamps and stops {} mm clear of the plug blank's edges, and use a blank of {} × {} mm or trim it to that afterwards.",
            num((p.radius_at(ctx.depth) * 10.0).ceil() / 10.0),
            num((width * 100.0).round() / 100.0),
            num((height * 100.0).round() / 100.0)
        ));
    }
    Some(Cut {
        size_given: !plug.cut_out,
        tools,
        moves: path.finish(),
        pocket: shapes,
        board: Some((width, height)),
        frame: Some(frame),
        overrun,
        ..Cut::default()
    })
}
