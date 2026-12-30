use super::*;

// The files of drawn shapes, held as they are.
//
// Stage 3 of the 3D plan rewrites how a step is turned into toolpaths, so
// that each shape can have a start and a depth of its own. A step on drawn
// shapes is to come out of that as it did before, byte for byte. The
// builds of `golden_builds` take the paths the rewrite goes through, and
// the hash of everything each of them gives is kept in
// `tests/fixtures/gcode-hashes.json`. Nothing built carries a date, a
// version or a random id, and nothing is taken from a hash map in its
// order. Lengths beside the G-code are hashed to a ten-thousandth, and the
// circles drawn here are worked out without sines and cosines, so that
// the hashes hang as little as can be on a machine's maths library; the
// round holes of the fixtures of tied steps and of threads are drawn
// again so. What still works with them is the code's own: a thread's
// helix, a drill's point, a part turned off the square.
//
// The builds hold as well the steps tied to the model, the pockets down
// to the part, threads, a moved work origin and the steps the list makes
// on the stock as it stands, so that the split of this file into smaller
// ones is seen to change no file.

/// What a build of `golden_builds` makes.
enum Golden {
    /// One file of one step, as `build_with` makes it: the step, its
    /// part, and the height a facing that takes it from the list is to
    /// start at.
    File(&'static str, Part, Option<f64>),
    /// One file of several steps, as `build_combined` makes it.
    Joined(&'static [&'static str]),
    /// The stock's file of one step with the part of the project's
    /// first model at hand, as `build_given` makes it: the step, and the
    /// part's triangles as its file has them.
    Given(&'static str, Vec<crate::model::Triangle>),
    /// The file of a step that the list makes on the stock as it stands
    /// when it gets there, as `listed_part_given` makes it: a pocket
    /// that clears only what is left, or a pocket or a contour that
    /// stands on the stock; with the part of the project's first model
    /// at hand where its triangles are given.
    Listed(&'static str, Option<Vec<crate::model::Triangle>>),
}

/// The part `part` at hand, as the project's first model places it.
fn golden_at_hand(project: &Project, part: &[crate::model::Triangle]) -> Parts {
    let placed = &project.design.as_ref().unwrap().models[0];
    Parts::none().with(placed.id, std::rc::Rc::new(crate::parts::placed(part, placed)))
}

/// Draws each of the shapes `circles` of `p`, a circle a fixture of the
/// tests drew with sines and cosines, again round the same centre and
/// as wide with `round_shape`.
fn golden_round(p: &mut Project, circles: &[(u32, [f64; 2], f64)]) {
    for &(id, at, diameter) in circles {
        region_mut(p, id).outer = round_shape(id, at, diameter).outer;
    }
}

/// The round holes of `with_holes_and_edges`.
const HOLES_AND_EDGES: &[(u32, [f64; 2], f64)] = &[(12, [15.0, 12.0], 3.0), (14, [35.0, 12.0], 3.0), (30, [25.0, 18.0], 3.175)];

/// The stock's file of a step.
fn stock_file(step: &'static str) -> Golden {
    Golden::File(step, Part::Pocket, None)
}

/// The second file of an inlay: its plug or its inserts.
fn second_file(step: &'static str) -> Golden {
    Golden::File(step, Part::Plug, None)
}

/// A circle of 64 straight pieces round `at`. Its points are worked out
/// without sines and cosines, whose last bits may differ from one
/// machine's library to another's.
fn round_shape(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
    let r = diameter / 2.0;
    let quarter: Vec<[f64; 2]> = (0..16)
        .map(|k| {
            let t = k as f64 / 16.0;
            let d = 1.0 + t * t;
            [(1.0 - t * t) / d, 2.0 * t / d]
        })
        .collect();
    let mut outer = Vec::new();
    for turn in 0..4 {
        for &[c, s] in &quarter {
            let [x, y] = match turn {
                0 => [c, s],
                1 => [-s, c],
                2 => [-c, -s],
                _ => [s, -c],
            };
            outer.push([at[0] + r * x, at[1] + r * y]);
        }
    }
    shape(id, outer)
}

/// A shape of the drawing, without holes.
fn shape(id: u32, outer: Vec<[f64; 2]>) -> DesignRegion {
    DesignRegion {
        open: false,
        id,
        color: None,
        layer: 0,
        outer,
        holes: vec![],
        feature: None,
    }
}

/// The drawing of `p` with `shapes` added, and its step set to `ids`.
fn with_shapes(mut p: Project, shapes: Vec<DesignRegion>, ids: &[u32]) -> Project {
    p.design.as_mut().unwrap().regions.extend(shapes);
    p.steps[0].region_ids = ids.to_vec();
    p
}

/// A copy of the first step of `p`, as another step.
fn another_step(p: &Project, id: &str, name: &str, task: Task) -> Step {
    let mut step = p.steps[0].clone();
    step.id = id.into();
    step.name = name.into();
    step.task = task;
    step
}

pub(super) fn pocket_task(
    depth: f64,
    start_depth: f64,
    pattern: Pattern,
    direction: PassDirection,
    tools: &[&str],
) -> Task {
    Task::Pocket {
        depth,
        start_depth,
        pattern,
        direction,
        clearing_tool_ids: tools.iter().map(|t| t.to_string()).collect(),
        rest: false,
    }
}

pub(super) fn contour_task(
    side: Side,
    depth: Option<f64>,
    start_depth: f64,
    tabs: bool,
    tool: &str,
) -> Task {
    Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side,
        depth,
        start_depth,
        tabs,
        tool_id: Some(tool.into()),
    }
}

fn chamfer_task(side: Side, width: f64, start_depth: f64, tool: &str) -> Task {
    Task::Chamfer {
        side,
        width,
        start_depth,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: Some(tool.into()),
    }
}

fn facing_task(
    above: f64,
    depth: f64,
    start_depth: f64,
    margin: f64,
    pattern: Pattern,
    direction: PassDirection,
) -> Task {
    Task::Facing {
        above,
        above_auto: false,
        depth,
        start_depth,
        margin,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        pattern,
        direction,
        tool_id: Some("t-endmill".into()),
    }
}

/// The test board, 8 mm thick, with a drilling of three Ø3 mm circles.
fn golden_drilling(
    depth: Option<f64>,
    depth_of: DrillDepth,
    start_depth: f64,
    pause: u32,
    tool: &str,
) -> Project {
    let mut p = op_project(Task::Drill {
        depth,
        depth_of,
        start_depth,
        pause,
        tool_id: Some(tool.into()),
    });
    p.base.thickness = 8.0;
    p.tools.push(twist_drill());
    with_shapes(
        p,
        vec![
            round_shape(10, [50.0, 30.0], 3.0),
            round_shape(11, [10.0, 10.0], 3.0),
            round_shape(12, [30.0, 10.0], 3.0),
        ],
        &[10, 11, 12],
    )
}

/// A V-bit of the same angle as the test one, wide and long enough to
/// bevel a wide edge from one track.
fn wide_v_bit() -> Tool {
    let mut wide = v_bit();
    wide.id = "t-vbit-wide".into();
    wide.name = "60° V-groove Ø25".into();
    wide.diameter = 25.0;
    wide.flute_length = Some(20.0);
    wide.cutting = vec![CuttingSettings::new(
        Material::HARDWOOD,
        12000,
        500.0,
        150.0,
        0.2,
        1.0,
    )];
    wide
}

/// A V-carve inlay on the test board with a glue-up after it and a
/// facing of what stands above the surface, from the list, over the
/// plug's blank.
fn faced_after_glue() -> Project {
    let mut p = vcarve_project(true);
    let glue = another_step(
        &p,
        "glue",
        "Glue-up",
        Task::Glue {
            inlay_id: "j".into(),
        },
    );
    let trim = another_step(
        &p,
        "trim",
        "Trim",
        Task::Facing {
            above: 0.0,
            above_auto: true,
            depth: 0.0,
            start_depth: 0.0,
            margin: 2.0,
            margin_auto: true,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            tool_id: Some("t-endmill".into()),
        },
    );
    p.steps.push(glue);
    p.steps.push(trim);
    p
}

/// The projects of `golden_builds`, each with its name, and with the parts at hand where the
/// build has them.
pub(crate) fn golden_projects() -> Vec<(&'static str, Project, Parts)> {
    let with_parts = |(name, project, golden): (&'static str, Project, Golden)| {
        let parts = match &golden {
            Golden::Given(_, part) | Golden::Listed(_, Some(part)) => golden_at_hand(&project, part),
            _ => Parts::none(),
        };
        (name, project, parts)
    };
    golden_builds().into_iter().map(with_parts).collect()
}

/// Projects of drawn shapes that together take every path through the
/// making of a file that stage 3 rewrites (a pocket's clearing with one
/// end mill and with several, a contour, a chamfer and a drilling, each
/// from the surface and from a start depth, as deep as the stock or
/// not, and every inlay, which clears as a pocket does), and what is
/// built of each. A build that is refused is in the list too: what it
/// says is behaviour as well.
fn golden_builds() -> Vec<(&'static str, Project, Golden)> {
    let mut all: Vec<(&'static str, Project, Golden)> = Vec::new();
    let one = ["t-endmill"];
    let two = ["t-big", "t-endmill"];
    let pocket = |task: Task, ids: &[u32]| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p
    };
    let with_big = |mut p: Project| {
        p.tools.push(big_end_mill());
        p
    };
    let strip = || shape(2, crate::geom::fixtures::rect(10.0, 30.0, 40.0, 32.0));
    // Two squares joined by a neck 2 mm wide, narrower than the end mill.
    let neck = || {
        shape(
            2,
            vec![
                [10.0, 10.0],
                [20.0, 10.0],
                [20.0, 14.0],
                [30.0, 14.0],
                [30.0, 10.0],
                [40.0, 10.0],
                [40.0, 20.0],
                [30.0, 20.0],
                [30.0, 16.0],
                [20.0, 16.0],
                [20.0, 20.0],
                [10.0, 20.0],
            ],
        )
    };
    // A shape 1 mm from the rectangle and from the L, closer than any tool is wide.
    let squeezed = || shape(2, crate::geom::fixtures::rect(36.0, 5.0, 39.0, 25.0));

    // Pockets: rings and side to side, one end mill and a smaller one
    // after a larger, from the surface and from a start depth, as deep
    // as the stock and deeper.
    let (offset, raster) = (Pattern::Offset, Pattern::Raster);
    let longer = PassDirection::Longer;
    all.push((
        "pocket-offset-one-tool-two-shapes",
        pocket(pocket_task(2.5, 0.0, offset, longer, &one), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-one-tool-two-shapes",
        pocket(pocket_task(2.5, 0.0, raster, longer, &one), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-along-y",
        pocket(pocket_task(2.0, 0.0, raster, PassDirection::Y, &one), &[0]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-along-x",
        pocket(pocket_task(2.0, 0.0, raster, PassDirection::X, &one), &[1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-offset-rest-tool",
        with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0, 1])),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-rest-tool",
        with_big(pocket(pocket_task(3.0, 0.0, raster, longer, &two), &[0, 1])),
        stock_file("j"),
    ));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0, 1]));
    // The end mill without a number of its own takes the lowest free.
    p.tool_numbers = [("t-big".to_string(), 1)].into();
    all.push(("pocket-rest-tool-numbered", p, stock_file("j")));
    all.push((
        "pocket-offset-start-depth",
        pocket(pocket_task(3.0, 1.2, offset, longer, &one), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "pocket-raster-start-depth-rest-tool",
        with_big(pocket(pocket_task(3.5, 1.0, raster, longer, &two), &[0, 1])),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(6.0, 0.0, offset, longer, &one), &[0]);
    p.base.thickness = 6.0;
    p.design.as_mut().unwrap().regions[0].holes =
        vec![crate::geom::fixtures::rect_cw(15.0, 10.0, 25.0, 20.0)];
    all.push(("pocket-as-deep-as-stock-island", p, stock_file("j")));
    let mut p = pocket(pocket_task(6.5, 0.0, offset, longer, &one), &[0, 1]);
    p.base.thickness = 6.0;
    all.push(("pocket-past-stock", p, stock_file("j")));
    let mut p = with_big(pocket(pocket_task(6.5, 2.0, raster, longer, &two), &[0, 1]));
    p.base.thickness = 6.0;
    all.push((
        "pocket-past-stock-start-depth-rest-tool",
        p,
        stock_file("j"),
    ));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0]));
    square_hole(&mut p, 8.0);
    all.push(("pocket-island-rest-tool", p, stock_file("j")));
    all.push((
        "pocket-neck-narrower-than-tool",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![neck()],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-too-narrow-for-tool",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![strip()],
            &[2],
        ),
        stock_file("j"),
    ));
    let mut p = pocket(
        pocket_task(2.0, 0.0, offset, longer, &["t-huge", "t-endmill"]),
        &[0, 1],
    );
    let mut huge = big_end_mill();
    huge.id = "t-huge".into();
    huge.name = "Huge 25 mm".into();
    huge.diameter = 25.0;
    p.tools.push(huge);
    all.push(("pocket-tool-too-wide-left-out", p, stock_file("j")));
    all.push((
        "pocket-larger-tool-finds-nothing",
        with_big(pocket(
            pocket_task(2.0, 0.0, offset, longer, &["t-endmill", "t-big"]),
            &[0, 1],
        )),
        stock_file("j"),
    ));
    all.push((
        "pocket-circle-rest-tool",
        with_shapes(
            with_big(pocket(pocket_task(2.5, 0.0, offset, longer, &two), &[])),
            vec![round_shape(2, [30.0, 20.0], 30.0)],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-overlapping-shapes",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![shape(
                2,
                crate::geom::fixtures::rect(30.0, 20.0, 50.0, 32.0),
            )],
            &[0, 1, 2],
        ),
        stock_file("j"),
    ));
    // A strip 3.3 mm wide: the end mill fits in it, and not with the
    // finishing allowance left on both walls, so it is cleared as it is.
    all.push((
        "pocket-strip-the-finisher-only-just-fits",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![shape(2, crate::geom::fixtures::rect(8.0, 30.0, 36.0, 33.3))],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, raster, longer, &two), &[0, 1]));
    p.steps[0].setup = Some(Setup {
        finish_allowance: 0.0,
        ramp_angle: 0.0,
        safe_height: 8.0,
        plunge_clearance: 2.0,
        ..Setup::default()
    });
    all.push(("pocket-step-setup-no-finish-no-ramp", p, stock_file("j")));
    let mut p = pocket_on_profile("face_finish", None);
    p.steps[0].cut_overrides.insert(
        "t-endmill".into(),
        crate::project::CutOverride {
            stepdown: Some(0.8),
            stepover: Some(1.0),
            ..Default::default()
        },
    );
    all.push(("pocket-row-of-a-profile-with-overrides", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
    let acrylic = Material::new("acrylic");
    let mut row = p.tools[0].cutting[0].clone();
    row.material = acrylic.clone();
    row.feed = 300.0;
    p.tools[0].cutting.push(row);
    p.tools[0].flute_length = None;
    p.base.material = acrylic;
    all.push(("pocket-other-material-flutes-unknown", p, stock_file("j")));
    all.push((
        "pocket-shape-outside-stock",
        with_shapes(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![shape(
                2,
                crate::geom::fixtures::rect(-5.0, 28.0, 20.0, 36.0),
            )],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
    let design = p.design.as_mut().unwrap();
    (design.scale, design.mirror) = (1.5, true);
    all.push(("pocket-scaled-and-mirrored", p, stock_file("j")));
    all.push((
        "pocket-open-line-left-out",
        with_line(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![[8.0, 32.0], [50.0, 32.0]],
            &[0, 5],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-only-an-open-line",
        with_line(
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            vec![[8.0, 32.0], [50.0, 32.0]],
            &[5],
        ),
        stock_file("j"),
    ));
    all.push((
        "pocket-no-tool",
        pocket(pocket_task(2.0, 0.0, offset, longer, &[]), &[0]),
        stock_file("j"),
    ));
    all.push((
        "pocket-no-shapes",
        pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
        stock_file("j"),
    ));
    all.push((
        "pocket-starts-below-its-floor",
        pocket(pocket_task(2.0, 3.0, offset, longer, &one), &[0]),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(1.0, 0.9, offset, longer, &one), &[0]);
    p.base.thickness = 0.8;
    all.push(("pocket-starts-below-the-stock", p, stock_file("j")));
    all.push((
        "pocket-has-no-second-part",
        pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]),
        second_file("j"),
    ));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
    p.machine.travel = [40.0, 300.0];
    all.push(("pocket-wider-than-the-machine-travels", p, stock_file("j")));
    // The holder: how far the bit sticks out, said; a bit too short for
    // the holder, found by the simulation.
    let held = |mut p: Project| {
        p.machine.holder_diameter = Some(20.0);
        p.machine.min_grip = Some(8.0);
        p
    };
    let p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]));
    all.push(("pocket-holder-set", p, stock_file("j")));
    let mut p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]));
    (p.tools[0].length, p.tools[0].flute_length) = (Some(10.5), Some(2.5));
    all.push(("pocket-bit-too-short-for-the-holder", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
    p.design = None;
    all.push(("pocket-without-a-drawing", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.5, 0.0, offset, longer, &one), &[0]);
    p.tools[0].flute_length = Some(2.0);
    all.push(("pocket-deeper-than-the-flutes", p, stock_file("j")));
    all.push((
        "pocket-row-for-adaptive-clearing",
        pocket_on_profile("adaptive", Some(true)),
        stock_file("j"),
    ));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
    p.steps[0].cut_overrides.insert(
        "t-endmill".into(),
        crate::project::CutOverride {
            stepover: Some(5.0),
            ..Default::default()
        },
    );
    all.push(("pocket-stepover-wider-than-the-tool", p, stock_file("j")));
    let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
    p.tools[0].cutting[0].rpm = 30000;
    all.push(("pocket-faster-than-the-spindle", p, stock_file("j")));

    // Contours: outside, inside and on the outline, with and without
    // tabs, through the stock or to a depth, from the surface or from a
    // start depth, with an end mill or a V-bit, round shapes and along
    // open lines.
    let (outside, inside, on) = (Side::Outside, Side::Inside, Side::On);
    let contour = |task: Task, ids: &[u32], thickness: f64| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p.base.thickness = thickness;
        p
    };
    all.push((
        "contour-outside-through-tabs",
        tabbed_through(outside),
        stock_file("j"),
    ));
    let mut p = tabbed_through(outside);
    square_hole(&mut p, 10.0);
    p.steps[0].region_ids = vec![0, 1];
    all.push((
        "contour-outside-through-tabs-hole-two-shapes",
        p,
        stock_file("j"),
    ));
    let mut p = tabbed_through(inside);
    square_hole(&mut p, 10.0);
    all.push(("contour-inside-through-tabs-island", p, stock_file("j")));
    all.push((
        "contour-outside-through-no-tabs",
        contour(
            contour_task(outside, None, 0.0, false, "t-endmill"),
            &[0, 1],
            6.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-outside-through-start-depth-tabs",
        contour(
            contour_task(outside, None, 2.0, true, "t-endmill"),
            &[0, 1],
            6.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-inside-depth-start-depth",
        contour(
            contour_task(inside, Some(4.0), 1.5, false, "t-endmill"),
            &[0, 1],
            10.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-inside-depth-start-depth-tabs",
        contour(
            contour_task(inside, Some(4.0), 1.5, true, "t-endmill"),
            &[0],
            10.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-outside-depth-tabs",
        contour(
            contour_task(outside, Some(3.0), 0.0, true, "t-endmill"),
            &[0, 1],
            10.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-outside-circle-start-depth",
        with_shapes(
            contour(
                contour_task(outside, Some(3.0), 1.0, false, "t-endmill"),
                &[],
                10.0,
            ),
            vec![round_shape(2, [30.0, 20.0], 20.0)],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-on-the-outlines",
        contour(
            contour_task(on, Some(2.0), 0.0, false, "t-endmill"),
            &[0, 1],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-on-the-outlines-through-tabs",
        contour(contour_task(on, None, 0.0, true, "t-endmill"), &[0], 6.0),
        stock_file("j"),
    ));
    all.push((
        "contour-open-line",
        line_contour(Some(2.0), 0.0, false, "t-endmill"),
        stock_file("j"),
    ));
    let mut p = line_contour(Some(3.0), 1.0, false, "t-endmill");
    p.base.thickness = 10.0;
    all.push(("contour-open-line-start-depth", p, stock_file("j")));
    let mut p = line_contour(None, 0.0, false, "t-endmill");
    p.base.thickness = 6.0;
    all.push(("contour-open-line-through", p, stock_file("j")));
    all.push((
        "contour-open-line-through-closing-round",
        with_line(
            contour(
                contour_task(outside, None, 0.0, false, "t-endmill"),
                &[],
                6.0,
            ),
            vec![
                [10.0, 10.0],
                [30.0, 10.0],
                [30.0, 30.0],
                [20.0, 30.0],
                [20.0, 5.0],
            ],
            &[5],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-shapes-and-open-line-through-tabs",
        with_line(
            tabbed_through(outside),
            vec![[8.0, 32.0], [50.0, 32.0]],
            &[0, 5],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-on-the-outline",
        engraving(on, Some(2.0), 0.0, false),
        stock_file("j"),
    ));
    let mut p = engraving(outside, Some(3.0), 1.0, false);
    p.base.thickness = 8.0;
    all.push(("contour-v-bit-outside-start-depth", p, stock_file("j")));
    let mut p = engraving(inside, Some(1.5), 0.0, false);
    p.steps[0].region_ids = vec![0, 1];
    all.push(("contour-v-bit-inside-two-shapes", p, stock_file("j")));
    all.push((
        "contour-v-bit-open-line",
        line_contour(Some(1.5), 0.0, false, "t-vbit"),
        stock_file("j"),
    ));
    let mut p = line_contour(Some(2.5), 1.0, false, "t-vbit");
    p.base.thickness = 8.0;
    all.push(("contour-v-bit-open-line-start-depth", p, stock_file("j")));
    all.push((
        "contour-through-tabs-and-a-part-too-small-for-them",
        with_shapes(
            tabbed_through(outside),
            vec![shape(
                2,
                crate::geom::fixtures::rect(51.0, 25.0, 55.0, 29.0),
            )],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    let mut p = contour(
        contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
        &[0],
        18.0,
    );
    square_hole(&mut p, 2.0);
    all.push((
        "contour-outside-hole-too-small-to-enter",
        p,
        stock_file("j"),
    ));
    all.push((
        "contour-inside-neck-too-narrow-to-enter",
        with_shapes(
            contour(
                contour_task(inside, Some(3.0), 0.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![neck()],
            &[2],
        ),
        stock_file("j"),
    ));
    let mut p = contour(
        contour_task(outside, Some(3.0), 0.0, true, "t-endmill"),
        &[0, 1],
        18.0,
    );
    p.setup.finish_allowance = 0.0;
    all.push(("contour-outside-no-finish", p, stock_file("j")));
    // 5 mm wide: room for the end mill, and none for it a finishing
    // allowance further in.
    let mut p = with_shapes(
        contour(
            contour_task(inside, Some(3.0), 1.0, false, "t-endmill"),
            &[],
            18.0,
        ),
        vec![shape(
            2,
            crate::geom::fixtures::rect(10.0, 30.0, 40.0, 35.0),
        )],
        &[2],
    );
    p.setup.finish_allowance = 1.0;
    all.push((
        "contour-inside-no-room-for-the-finishing-pass",
        p,
        stock_file("j"),
    ));
    // 3.5 mm from the rectangle: room for the end mill to pass, and none
    // for it a finishing allowance further out.
    let mut p = with_shapes(
        contour(
            contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
            &[],
            18.0,
        ),
        vec![shape(2, crate::geom::fixtures::rect(38.5, 5.0, 50.0, 25.0))],
        &[0, 2],
    );
    p.setup.finish_allowance = 1.0;
    all.push((
        "contour-outside-finishing-pass-would-close-the-way",
        p,
        stock_file("j"),
    ));
    let mut p = contour(
        contour_task(outside, Some(6.0), 0.0, false, "t-endmill"),
        &[0],
        18.0,
    );
    p.tools[0].flute_length = Some(5.0);
    all.push(("contour-deeper-than-the-flutes", p, stock_file("j")));
    all.push((
        "contour-tool-missing",
        contour(
            contour_task(outside, Some(2.0), 0.0, false, "t-gone"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    let mut p = engraving(on, Some(3.0), 0.0, false);
    p.tools[1].diameter = 3.0;
    all.push(("contour-v-bit-deeper-than-its-cone", p, stock_file("j")));
    all.push((
        "contour-shapes-too-close",
        with_shapes(
            contour(
                contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![squeezed()],
            &[0, 2],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-too-wide-to-run-inside",
        with_shapes(
            contour(
                contour_task(inside, Some(1.0), 0.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![strip()],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-starts-below-its-depth",
        contour(
            contour_task(outside, Some(2.0), 3.0, false, "t-endmill"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-deeper-than-the-stock",
        contour(
            contour_task(outside, Some(20.0), 0.0, false, "t-endmill"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-through-with-tabs",
        engraving(on, None, 0.0, true),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-deeper-than-the-stock",
        engraving(on, Some(20.0), 0.0, false),
        stock_file("j"),
    ));
    all.push((
        "contour-v-bit-to-a-depth-with-tabs",
        engraving(on, Some(2.0), 0.0, true),
        stock_file("j"),
    ));
    // Through with tabs, on one part too small for any.
    all.push((
        "contour-through-tabs-on-a-part-too-small-for-them",
        with_shapes(
            tabbed_through(outside),
            vec![shape(
                2,
                crate::geom::fixtures::rect(51.0, 25.0, 55.0, 29.0),
            )],
            &[2],
        ),
        stock_file("j"),
    ));
    // Tabs no thicker than half of what is cut: 1.5 mm deep, and 1 mm
    // left to cut through below a start 5 mm down.
    all.push((
        "contour-shallow-cut-with-thinner-tabs",
        contour(
            contour_task(outside, Some(1.5), 0.0, true, "t-endmill"),
            &[0],
            18.0,
        ),
        stock_file("j"),
    ));
    all.push((
        "contour-through-from-a-deep-start-with-thinner-tabs",
        contour(
            contour_task(outside, None, 5.0, true, "t-endmill"),
            &[0],
            6.0,
        ),
        stock_file("j"),
    ));

    // Chamfers: a V-bit and a corner-rounding bit, outside and inside,
    // from the surface and from a start depth, in one layer and in
    // several.
    let chamfer = |task: Task, ids: &[u32]| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p
    };
    let with_fillet = |mut p: Project| {
        p.tools.push(crate::tools::fixtures::fillet_bit());
        p
    };
    all.push((
        "chamfer-v-bit-outside-two-shapes",
        chamfer(chamfer_task(outside, 1.5, 0.0, "t-vbit"), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "chamfer-v-bit-outside-start-depth-two-shapes",
        chamfer(chamfer_task(outside, 1.0, 2.0, "t-vbit"), &[0, 1]),
        stock_file("j"),
    ));
    let mut p = chamfer(chamfer_task(inside, 4.0, 0.0, "t-vbit"), &[0]);
    p.tools[1].flute_length = Some(5.0);
    p.tools.push(wide_v_bit());
    all.push(("chamfer-v-bit-inside-in-layers", p, stock_file("j")));
    let mut p = chamfer(chamfer_task(outside, 2.0, 1.0, "t-vbit"), &[0]);
    p.tools[1].diameter = 3.175;
    p.tools[1].tip_angle = Some(90.0);
    p.tools[1].flute_length = Some(1.54);
    // Necked to 4 mm: its 6 mm shank from where the flutes end, 1.54 mm
    // above a tip 3.2 mm deep, would truly meet the material beside the
    // bevel, as the simulation says. The shoulder is in no file's text.
    p.tools[1].shoulder_length = Some(4.0);
    all.push((
        "chamfer-small-v-bit-in-layers-start-depth",
        p,
        stock_file("j"),
    ));
    let mut p = chamfer(chamfer_task(outside, 1.5, 0.0, "t-vbit"), &[0]);
    if let Task::Chamfer { tip_clearance, .. } = &mut p.steps[0].task {
        *tip_clearance = 0.5;
    }
    all.push(("chamfer-v-bit-tip-clearance", p, stock_file("j")));
    all.push((
        "chamfer-rounding-inside-start-depth",
        with_fillet(chamfer(chamfer_task(inside, 0.5, 2.0, "t-fillet"), &[0])),
        stock_file("j"),
    ));
    all.push((
        "chamfer-rounding-outside-circle",
        with_shapes(
            with_fillet(chamfer(chamfer_task(outside, 0.5, 0.0, "t-fillet"), &[])),
            vec![round_shape(2, [30.0, 20.0], 20.0)],
            &[2],
        ),
        stock_file("j"),
    ));
    let mut p = chamfer(chamfer_task(outside, 3.0, 0.0, "t-vbit"), &[0]);
    p.base.thickness = 2.0;
    all.push(("chamfer-deeper-than-the-stock", p, stock_file("j")));
    all.push((
        "chamfer-v-bit-inside-a-narrow-shape-in-layers",
        chamfer(chamfer_task(inside, 6.0, 0.0, "t-vbit"), &[1]),
        stock_file("j"),
    ));
    let mut p = with_shapes(
        chamfer(chamfer_task(outside, 6.0, 0.0, "t-vbit"), &[]),
        vec![strip()],
        &[2],
    );
    p.tools[1].flute_length = Some(5.0);
    all.push(("chamfer-bevel-wider-than-the-shape", p, stock_file("j")));
    all.push((
        "chamfer-rounding-inside-a-shape-too-small",
        with_shapes(
            with_fillet(chamfer(chamfer_task(inside, 0.5, 0.0, "t-fillet"), &[])),
            vec![strip()],
            &[2],
        ),
        stock_file("j"),
    ));
    all.push((
        "chamfer-with-an-end-mill",
        chamfer(chamfer_task(outside, 1.0, 0.0, "t-endmill"), &[0]),
        stock_file("j"),
    ));
    let mut p = with_fillet(chamfer(chamfer_task(outside, 0.5, 0.0, "t-fillet"), &[0]));
    p.tools[2].corner_radius = None;
    all.push((
        "chamfer-rounding-bit-without-a-corner-radius",
        p,
        stock_file("j"),
    ));

    // Drillings: a drill and an end mill, through the stock and to a
    // depth, from the surface and from a start depth, with and without
    // a wait between pecks.
    let (point_depth, full_width) = (DrillDepth::Point, DrillDepth::FullWidth);
    all.push((
        "drill-through",
        golden_drilling(None, point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-depth-of-the-point",
        golden_drilling(Some(5.0), point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-depth-of-the-full-width-wait",
        golden_drilling(Some(5.0), full_width, 0.0, 1, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-start-depth-wait",
        golden_drilling(Some(6.0), point_depth, 2.0, 2, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-through-start-depth",
        golden_drilling(None, point_depth, 3.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-end-mill-start-depth-wait",
        golden_drilling(Some(5.0), point_depth, 1.5, 2, "t-endmill"),
        stock_file("j"),
    ));
    all.push((
        "drill-end-mill-through",
        golden_drilling(None, full_width, 0.0, 0, "t-endmill"),
        stock_file("j"),
    ));
    all.push((
        "drill-shallower-than-the-point",
        golden_drilling(Some(0.5), point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-shapes-not-drawn-as-drilled",
        with_shapes(
            golden_drilling(Some(4.0), point_depth, 0.0, 0, "t-drill"),
            vec![
                round_shape(13, [20.0, 32.0], 5.0),
                shape(
                    15,
                    vec![
                        [10.0, 10.0],
                        [30.0, 10.0],
                        [30.0, 14.0],
                        [14.0, 14.0],
                        [14.0, 26.0],
                        [30.0, 26.0],
                        [30.0, 30.0],
                        [10.0, 30.0],
                    ],
                ),
                DesignRegion {
                    holes: vec![crate::geom::fixtures::rect_cw(20.0, 15.0, 30.0, 25.0)],
                    ..shape(16, crate::geom::fixtures::rect(10.0, 10.0, 40.0, 30.0))
                },
                round_shape(17, [50.0, 30.0], 6.0),
                round_shape(18, [52.0, 20.0], 6.0),
                round_shape(19, [55.0, 20.0], 6.0),
            ],
            &[0, 10, 11, 12, 13, 15, 16, 17, 18, 19],
        ),
        stock_file("j"),
    ));
    let mut p = golden_drilling(Some(9.0), point_depth, 6.0, 0, "t-drill");
    p.base.thickness = 12.0;
    p.tools[2].flute_length = Some(5.0);
    p.tools[2].shank_diameter = 3.175;
    all.push(("drill-shank-below-the-surface", p, stock_file("j")));
    let mut p = golden_drilling(Some(9.0), point_depth, 0.0, 0, "t-drill");
    p.base.thickness = 12.0;
    p.tools[2].flute_length = Some(5.0);
    all.push(("drill-cutting-edges-too-short", p, stock_file("j")));
    let mut p = golden_drilling(Some(9.0), point_depth, 0.0, 0, "t-drill");
    p.base.thickness = 12.0;
    p.tools[2].flute_length = None;
    p.tools[2].shoulder_length = Some(6.0);
    p.tools[2].shank_diameter = 3.175;
    all.push(("drill-shank-into-the-hole", p, stock_file("j")));
    all.push((
        "drill-point-out-of-the-stock",
        golden_drilling(Some(7.5), full_width, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-starts-below-its-point",
        golden_drilling(Some(3.0), point_depth, 3.5, 0, "t-drill"),
        stock_file("j"),
    ));
    all.push((
        "drill-as-deep-as-the-stock",
        golden_drilling(Some(8.0), point_depth, 0.0, 0, "t-drill"),
        stock_file("j"),
    ));

    // Facings: the whole stock and the rectangle round shapes, from
    // above the surface and from a start depth, and from the list.
    let facing = |task: Task, ids: &[u32]| {
        let mut p = op_project(task);
        p.steps[0].region_ids = ids.to_vec();
        p
    };
    all.push((
        "facing-whole-stock-from-above",
        facing(facing_task(1.0, 0.5, 0.0, 0.0, raster, longer), &[]),
        stock_file("j"),
    ));
    all.push((
        "facing-shapes-in-rings-with-a-margin",
        facing(facing_task(0.0, 1.0, 0.0, 3.0, offset, longer), &[0, 1]),
        stock_file("j"),
    ));
    all.push((
        "facing-start-depth-along-x",
        facing(
            facing_task(0.0, 2.0, 1.0, 2.0, raster, PassDirection::X),
            &[0],
        ),
        stock_file("j"),
    ));
    all.push((
        "facing-ends-above-the-surface",
        facing(
            facing_task(3.0, -1.0, 0.0, 1.0, raster, PassDirection::Y),
            &[0, 1],
        ),
        stock_file("j"),
    ));
    all.push((
        "facing-from-the-list-after-a-glue-up",
        faced_after_glue(),
        stock_file("trim"),
    ));
    all.push((
        "facing-from-the-list-as-measured",
        faced_after_glue(),
        Golden::File("trim", Part::Pocket, Some(2.5)),
    ));
    all.push((
        "facing-from-a-start-depth-and-above",
        facing(facing_task(1.0, 2.0, 1.0, 0.0, raster, longer), &[0]),
        stock_file("j"),
    ));
    all.push((
        "facing-nothing-to-face",
        facing(facing_task(0.0, 0.0, 0.0, 0.0, raster, longer), &[0]),
        stock_file("j"),
    ));
    all.push((
        "facing-as-deep-as-the-stock",
        facing(facing_task(0.0, 18.0, 0.0, 0.0, raster, longer), &[0]),
        stock_file("j"),
    ));
    let mut p = facing(facing_task(0.0, 0.0, 0.0, 0.0, raster, longer), &[0]);
    if let Task::Facing { above_auto, .. } = &mut p.steps[0].task {
        *above_auto = true;
    }
    all.push((
        "facing-from-the-list-with-nothing-glued",
        p,
        stock_file("j"),
    ));

    // V-carve inlays, both files: with an end mill, two or none, with
    // relief, cut out of a larger board, into a lower surface.
    all.push(("vcarve-pocket", vcarve_project(true), stock_file("j")));
    all.push(("vcarve-plug", vcarve_project(true), second_file("j")));
    all.push(("vcarve-plug-holder-set", held(vcarve_project(true)), second_file("j")));
    all.push((
        "vcarve-v-bit-alone-pocket",
        vcarve_project(false),
        stock_file("j"),
    ));
    all.push((
        "vcarve-v-bit-alone-plug",
        vcarve_project(false),
        second_file("j"),
    ));
    let mut p = with_big(vcarve_project(true));
    set_clearing(&mut p, &two);
    all.push(("vcarve-two-end-mills-pocket", p.clone(), stock_file("j")));
    all.push(("vcarve-two-end-mills-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { relief, tuning, .. } = &mut p.steps[0].task {
        *relief = true;
        tuning.floor_ridge = 0.05;
        tuning.relief_keep = 0.3;
    }
    all.push((
        "vcarve-fine-floor-relief-pocket",
        p.clone(),
        stock_file("j"),
    ));
    all.push(("vcarve-fine-floor-relief-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    set_cut_out(&mut p, true, true);
    all.push(("vcarve-cut-out-tabs-plug", p, second_file("j")));
    let mut p = with_big(vcarve_project(true));
    set_cut_out(&mut p, true, false);
    p.steps[0].cut_out_tool_id = Some("t-big".into());
    all.push(("vcarve-cut-out-by-a-chosen-tool-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    p.base.thickness = 12.0;
    set_inlay_start(&mut p, 3.0);
    all.push(("vcarve-start-depth-pocket", p.clone(), stock_file("j")));
    all.push(("vcarve-start-depth-plug", p, second_file("j")));
    let p = with_shapes(
        vcarve_project(true),
        vec![
            shape(2, crate::geom::fixtures::rect(8.0, 30.0, 32.0, 32.0)),
            round_shape(3, [53.0, 30.0], 8.0),
        ],
        &[0, 1, 2, 3],
    );
    all.push(("vcarve-narrow-and-round-pocket", p.clone(), stock_file("j")));
    all.push(("vcarve-narrow-and-round-plug", p, second_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { vbit_tool_id, .. } = &mut p.steps[0].task {
        *vbit_tool_id = None;
    }
    all.push(("vcarve-no-v-bit", p, stock_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { plug_margin, .. } = &mut p.steps[0].task {
        *plug_margin = 0.5;
    }
    all.push(("vcarve-plug-margin-too-small", p, second_file("j")));
    // The large end mill clears a round floor all but whole.
    let mut p = with_shapes(
        with_big(vcarve_project(true)),
        vec![round_shape(2, [30.0, 20.0], 24.0)],
        &[2],
    );
    set_clearing(&mut p, &two);
    all.push((
        "vcarve-round-two-end-mills-pocket",
        p.clone(),
        stock_file("j"),
    ));
    all.push(("vcarve-round-two-end-mills-plug", p, second_file("j")));
    let mut p = vcarve_project(false);
    set_cut_out(&mut p, true, false);
    all.push(("vcarve-cut-out-without-an-end-mill", p, second_file("j")));
    let mut p = vcarve_project(true);
    p.tools[0].flute_length = Some(1.0);
    all.push(("vcarve-deeper-than-the-flutes", p, stock_file("j")));
    let mut p = vcarve_project(true);
    if let Task::Vcarve { plug_thickness, .. } = &mut p.steps[0].task {
        *plug_thickness = 3.0;
    }
    all.push(("vcarve-plug-board-too-thin", p, second_file("j")));
    // The small end mill takes only the corners of a large floor.
    let mut p = with_shapes(
        with_big(vcarve_project(true)),
        vec![shape(2, crate::geom::fixtures::rect(5.0, 5.0, 55.0, 35.0))],
        &[2],
    );
    set_clearing(&mut p, &two);
    all.push((
        "vcarve-large-floor-two-end-mills-pocket",
        p,
        stock_file("j"),
    ));
    let mut p = with_big(vcarve_project(true));
    set_cut_out(&mut p, true, false);
    p.steps[0].cut_out_tool_id = Some("t-big".into());
    p.tools[2].flute_length = Some(3.0);
    all.push(("vcarve-cut-out-tool-too-short", p, second_file("j")));
    let mut p = vcarve_project(true);
    p.tools[1].diameter = 2.0;
    all.push(("vcarve-v-bit-too-narrow-for-the-depth", p, stock_file("j")));

    // Flat inlays, both files: loose inserts cut by one end mill or
    // mirrored after a longer one, with and without tabs; one plug on a
    // backer, cut out of a larger board or not; into a lower surface.
    let set_tabs = |p: &mut Project, on: bool| {
        if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
            *tabs = on;
        }
    };
    let backer = || {
        let mut p = project();
        if let Task::Flat { insert_style, .. } = &mut p.steps[0].task {
            *insert_style = InsertStyle::Backer;
        }
        p
    };
    all.push(("flat-loose-pocket", project(), stock_file("j")));
    all.push(("flat-loose-insert", project(), second_file("j")));
    let mut p = project();
    set_tabs(&mut p, true);
    square_hole(&mut p, 10.0);
    all.push(("flat-loose-tabs-hole-pocket", p.clone(), stock_file("j")));
    all.push(("flat-loose-tabs-hole-insert", p, second_file("j")));
    all.push((
        "flat-loose-mirrored-pocket",
        short_and_long(),
        stock_file("j"),
    ));
    all.push((
        "flat-loose-mirrored-insert",
        short_and_long(),
        second_file("j"),
    ));
    let mut p = short_and_long();
    set_tabs(&mut p, true);
    all.push(("flat-loose-mirrored-tabs-insert", p, second_file("j")));
    let mut p = project();
    p.base.thickness = 12.0;
    set_inlay_start(&mut p, 2.5);
    all.push(("flat-loose-start-depth-pocket", p, stock_file("j")));
    all.push(("flat-backer-pocket", backer(), stock_file("j")));
    all.push(("flat-backer-plug", backer(), second_file("j")));
    let mut p = backer();
    set_cut_out(&mut p, true, true);
    all.push(("flat-backer-cut-out-tabs-plug", p, second_file("j")));
    let mut p = with_big(backer());
    set_clearing(&mut p, &two);
    set_cut_out(&mut p, true, false);
    all.push((
        "flat-backer-two-end-mills-pocket",
        p.clone(),
        stock_file("j"),
    ));
    all.push((
        "flat-backer-two-end-mills-cut-out-plug",
        p,
        second_file("j"),
    ));
    let mut p = backer();
    p.base.thickness = 12.0;
    set_inlay_start(&mut p, 2.0);
    all.push(("flat-backer-start-depth-pocket", p.clone(), stock_file("j")));
    all.push(("flat-backer-start-depth-plug", p, second_file("j")));
    let mut p = project();
    if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
        *insert_margin = 2.0;
    }
    all.push(("flat-insert-margin-too-small", p, second_file("j")));
    all.push((
        "flat-backer-shape-narrower-than-the-tool-plug",
        with_shapes(backer(), vec![squeezed()], &[0, 1, 2]),
        second_file("j"),
    ));
    all.push((
        "flat-backer-shapes-too-close",
        with_shapes(
            backer(),
            vec![shape(2, crate::geom::fixtures::rect(36.0, 5.0, 46.0, 25.0))],
            &[0, 2],
        ),
        second_file("j"),
    ));
    let mut p = with_big(backer());
    set_cut_out(&mut p, true, true);
    p.steps[0].cut_out_tool_id = Some("t-big".into());
    all.push((
        "flat-backer-cut-out-by-a-wider-tool-plug",
        p,
        second_file("j"),
    ));
    let mut p = project();
    if let Task::Flat {
        insert_thickness, ..
    } = &mut p.steps[0].task
    {
        *insert_thickness = 1.5;
    }
    all.push(("flat-insert-thinner-than-the-pocket", p, second_file("j")));
    let mut p = project();
    p.tools[0].flute_length = Some(3.0);
    all.push((
        "flat-loose-end-mill-too-short-for-the-inserts",
        p,
        second_file("j"),
    ));
    let mut p = project();
    p.base.thickness = 4.0;
    set_inlay_start(&mut p, 2.5);
    all.push(("flat-start-depth-through-the-board", p, stock_file("j")));
    let apart = || shape(2, crate::geom::fixtures::rect(36.0, 5.0, 46.0, 25.0));
    all.push((
        "flat-loose-inserts-too-close",
        with_shapes(project(), vec![apart()], &[0, 2]),
        second_file("j"),
    ));
    all.push((
        "flat-loose-mirrored-inserts-too-close",
        with_shapes(short_and_long(), vec![apart()], &[0, 2]),
        second_file("j"),
    ));
    let mut p = project();
    if let Task::Flat { pocket_depth, .. } = &mut p.steps[0].task {
        *pocket_depth = 18.0;
    }
    all.push(("flat-pocket-as-deep-as-the-stock", p, stock_file("j")));

    // Files of several steps.
    all.push((
        "joined-pocket-contour-chamfer",
        three_ops(),
        Golden::Joined(&["j", "c", "v"]),
    ));
    all.push((
        "joined-pocket-contour-chamfer-holder-set",
        held(three_ops()),
        Golden::Joined(&["j", "c", "v"]),
    ));
    all.push((
        "joined-chamfer-then-pocket",
        three_ops(),
        Golden::Joined(&["v", "j"]),
    ));
    let mut p = three_ops();
    p.tool_numbers = [("t-vbit".to_string(), 4), ("t-endmill".to_string(), 2)].into();
    all.push(("joined-numbered-tools", p, Golden::Joined(&["j", "c", "v"])));
    let mut p = three_ops();
    p.steps[2].task = facing_task(4.0, 0.0, 0.0, 3.0, raster, longer);
    all.push((
        "joined-facing-above-after-a-pocket",
        p,
        Golden::Joined(&["j", "v"]),
    ));
    let mut p = golden_drilling(Some(3.0), point_depth, 0.0, 1, "t-endmill");
    let drilled = golden_drilling(Some(5.0), point_depth, 0.0, 2, "t-drill")
        .steps
        .remove(0);
    p.steps.push(Step {
        id: "k".into(),
        ..drilled
    });
    all.push(("joined-two-drillings", p, Golden::Joined(&["j", "k"])));
    let mut p = vcarve_project(true);
    let recess = another_step(
        &p,
        "k",
        "Recess",
        pocket_task(1.5, 0.0, offset, longer, &one),
    );
    p.steps.push(Step {
        region_ids: vec![1],
        ..recess
    });
    all.push((
        "joined-pocket-and-v-carve-pocket",
        p,
        Golden::Joined(&["k", "j"]),
    ));
    let mut p = three_ops();
    p.steps[2].task = chamfer_task(inside, 1.0, 0.0, "t-endmill");
    all.push(("joined-with-a-step-refused", p, Golden::Joined(&["j", "v"])));
    all.push(("joined-of-nothing", three_ops(), Golden::Joined(&[])));
    let mut p = three_ops();
    p.steps[1].cut_overrides.insert(
        "t-endmill".into(),
        crate::project::CutOverride {
            rpm: Some(10000),
            ..Default::default()
        },
    );
    all.push((
        "joined-one-tool-at-another-speed",
        p,
        Golden::Joined(&["j", "c"]),
    ));
    let mut p = three_ops();
    p.steps[2].task = facing_task(4.0, 0.0, 0.0, 3.0, raster, longer);
    all.push((
        "joined-facing-above-after-two-steps",
        p,
        Golden::Joined(&["j", "c", "v"]),
    ));

    // A project as the app writes it, every file of it.
    let fixture = crate::project::project_from_file_json(include_str!(
        "../../../tests/fixtures/project-v4.json"
    ))
    .unwrap();
    all.push((
        "fixture-v4-vcarve-pocket",
        fixture.clone(),
        stock_file("j1"),
    ));
    all.push(("fixture-v4-vcarve-plug", fixture.clone(), second_file("j1")));
    all.push((
        "fixture-v4-flat-backer-pocket",
        fixture.clone(),
        stock_file("j2"),
    ));
    all.push((
        "fixture-v4-flat-backer-plug",
        fixture.clone(),
        second_file("j2"),
    ));
    // With the rows its tools lack for its stock and its plug's material.
    let mut fixture = fixture;
    for tool in &mut fixture.tools {
        let mut row = CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0);
        if tool.kind == ToolKind::FlatEnd {
            row = tool.cutting[0].clone();
            row.material = Material::SOFTWOOD;
        }
        tool.cutting.push(row);
    }
    all.push((
        "fixture-v4-with-rows-vcarve-pocket",
        fixture.clone(),
        stock_file("j1"),
    ));
    all.push((
        "fixture-v4-with-rows-vcarve-plug",
        fixture.clone(),
        second_file("j1"),
    ));
    all.push((
        "fixture-v4-with-rows-flat-backer-plug",
        fixture,
        second_file("j2"),
    ));

    // Steps that have no file.
    all.push(("glue-up-by-hand", faced_after_glue(), stock_file("glue")));
    all.push(("no-such-step", project(), stock_file("gone")));

    // Pockets tied to the model: a counterbore and the hole through its
    // floor, three heights with two end mills, an open area run to the
    // stock's edge, material left above the floors; a part's outline
    // with a ring round it, with one level picked, with a level typed
    // deeper than the part has it; and a shape the part has lost.
    all.push((
        "tied-pocket-counterbore-and-the-hole-through-it",
        on_a_part(vec![tied_pocket("p", vec![12, 11], &["t-endmill"])]),
        stock_file("p"),
    ));
    let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
    tie_of(&mut p, "p").margin = 0.0;
    all.push(("tied-pocket-two-end-mills-three-heights", p, stock_file("p")));
    all.push((
        "tied-pocket-open-area-to-the-stocks-edge",
        on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]),
        stock_file("p"),
    ));
    let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
    tie_of(&mut p, "p").leave = 0.5;
    all.push(("tied-pocket-left-above-the-floors", p, stock_file("p")));
    let (mut p, outline, rebate, _, _) = rebated_pocketed();
    tie_of(&mut p, "p").margin = 6.0;
    p.validate().unwrap();
    all.push(("tied-pocket-outline-with-a-ring-round-it", p.clone(), stock_file("p")));
    tie_of(&mut p, "p").levels = [(outline, vec![rebate])].into();
    p.validate().unwrap();
    all.push(("tied-pocket-outline-one-level-picked", p, stock_file("p")));
    let (mut nested, _) = three_deep();
    let typed = nested.pocket("p", &[], &[(9.0, None, Some(4.0))]);
    nested.p.steps = vec![typed];
    nested.p.validate().unwrap();
    all.push(("tied-pocket-outline-level-typed-deeper", nested.p, stock_file("p")));
    all.push((
        "tied-pocket-shape-lost",
        crate::project::tests::sample_with_model_shapes(),
        stock_file("m-lost"),
    ));

    // Contours tied to the model: the part's outline through with tabs
    // and an area inside it to its floor, an area alone, the outline to a
    // depth typed; and drawn and tied shapes in one.
    all.push((
        "tied-contour-outline-through-tabs-and-an-area",
        on_a_part(vec![tied_contour("c", vec![13, 11], true)]),
        stock_file("c"),
    ));
    all.push((
        "tied-contour-area-to-its-floor",
        on_a_part(vec![tied_contour("c", vec![11], false)]),
        stock_file("c"),
    ));
    let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
    tie_of(&mut p, "c").depths = [(13, 6.0)].into();
    all.push(("tied-contour-outline-to-a-depth-typed", p, stock_file("c")));
    let mut p = crate::project::tests::sample_with_model_shapes();
    p.steps.iter_mut().find(|s| s.id == "m-contour").unwrap().region_ids.push(0);
    all.push(("tied-contour-drawn-and-tied-shapes", p, stock_file("m-contour")));

    // Chamfers, drillings and a thread tied to the model, their round
    // holes drawn again by `round_shape`.
    let holes_and_edges = |steps: Vec<Step>| {
        let mut p = with_holes_and_edges(steps);
        golden_round(&mut p, HOLES_AND_EDGES);
        p
    };
    all.push((
        "tied-chamfer-modelled-bevels",
        holes_and_edges(vec![tied_chamfer("c", vec![31, 33], "t-v90")]),
        stock_file("c"),
    ));
    let mut p = with_plain_edges(vec![tied_chamfer("c", vec![42], "t-v90")]);
    golden_round(&mut p, HOLES_AND_EDGES);
    golden_round(&mut p, &[(40, [25.0, 18.0], 3.175), (41, [25.0, 18.0], 3.175), (46, [15.0, 12.0], 3.0)]);
    tie_of(&mut p, "c").widths = [(42, 1.2)].into();
    all.push(("tied-chamfer-plain-edge-width-typed", p, stock_file("c")));
    all.push((
        "tied-drill-through-a-counterbores-floor",
        holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]),
        stock_file("d"),
    ));
    let mut p = holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
    tie_of(&mut p, "d").leave = 0.3;
    all.push(("tied-drill-blind-to-its-point", p, stock_file("d")));
    all.push((
        "tied-drill-flat-floor-end-mill",
        holes_and_edges(vec![tied_drilling("d", vec![30], "t-endmill")]),
        stock_file("d"),
    ));
    let mut p = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], false)]);
    golden_round(&mut p, HOLES_AND_EDGES);
    golden_round(&mut p, &[(40, [25.0, 10.0], 3.3), (41, [35.0, 18.0], 3.3), (42, [40.0, 10.0], 3.3)]);
    all.push(("tied-thread-flat-through-and-pointed-holes", p, stock_file("t")));

    // Pockets down to the part, with the part at hand: one end mill
    // over two hollows, two with an allowance, from a start below the
    // surface, held to a sloped face, raster, a part turned off the
    // square; only what is left after a wider step, in the list and by
    // itself; and refused without its part and with a bit too short.
    use down_to_part::down_to_the_part::{down, down_placed, on_faces, then_narrow, to, two_hollows};
    use crate::model::fixtures::{counterbore, drafted_pocket, plate_with_pocket, pocket_with_fillet};
    let given = |made: (Project, Parts), part: Vec<crate::model::Triangle>, step: &'static str| {
        (made.0, Golden::Given(step, part))
    };
    let (p, golden) = given(down(&two_hollows(), 10.0, &["t-endmill"], to(0.0)), two_hollows(), "p");
    all.push(("down-to-the-part-one-tool-two-hollows", p, golden));
    let (p, golden) = given(
        down(&plate_with_pocket(), 12.0, &["t-six", "t-endmill"], to(0.4)),
        plate_with_pocket(),
        "p",
    );
    all.push(("down-to-the-part-two-tools-an-allowance", p, golden));
    let start = crate::project::ToModel { start: 3.0, ..to(0.0) };
    let (p, golden) = given(down(&drafted_pocket(), 12.0, &["t-six", "t-endmill"], start), drafted_pocket(), "p");
    all.push(("down-to-the-part-from-below-the-surface", p, golden));
    let (p, _, _, _) = on_faces(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
    all.push(("down-to-the-part-held-to-a-face", p, Golden::Given("p", pocket_with_fillet())));
    let (mut p, _) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
    if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
        *pattern = raster;
    }
    all.push(("down-to-the-part-raster", p, Golden::Given("p", plate_with_pocket())));
    let (mut p, _) = down_placed(&counterbore(false), placing(30.0, [28.0, 24.0]), 12.0, &["t-six"], to(0.0));
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (110.0, 110.0);
    all.push(("down-to-the-part-turned-off-the-square", p, Golden::Given("p", counterbore(false))));
    let (p, _) = down(&drafted_pocket(), 12.0, &["t-six"], to(0.0));
    let rest = then_narrow(&p, true, offset);
    all.push((
        "down-to-the-part-only-what-is-left-in-the-list",
        rest.clone(),
        Golden::Listed("q", Some(drafted_pocket())),
    ));
    all.push((
        "down-to-the-part-only-what-is-left-by-itself",
        rest,
        Golden::Given("q", drafted_pocket()),
    ));
    let p = crate::project::tests::sample_with_to_model();
    p.validate().unwrap();
    all.push(("down-to-the-part-without-its-part", p, stock_file("m-to-model")));
    let (mut p, _) = down(&two_hollows(), 10.0, &["t-endmill"], to(0.0));
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(3.0);
    all.push(("down-to-the-part-bit-too-short", p, Golden::Given("p", two_hollows())));

    // Drawn threads, their hole drawn by `round_shape`: right hand
    // blind in one pass, right through, left hand from below the
    // surface in passes and the last again, a small mill in many
    // passes, and one whose first pass would cut too deep.
    let round_hole = |mut p: Project| {
        golden_round(&mut p, &[(10, HOLE, 3.3)]);
        p
    };
    all.push((
        "thread-right-hand-blind-one-pass",
        round_hole(thread_project(Some(5.0), Hand::Right)),
        stock_file("j"),
    ));
    all.push((
        "thread-right-hand-right-through",
        round_hole(thread_project(None, Hand::Right)),
        stock_file("j"),
    ));
    let p = with_thread(tick(thread_project(Some(3.0), Hand::Left)), |t| {
        if let Task::Thread { start_depth, passes, spring, .. } = t {
            (*start_depth, *passes, *spring) = (2.0, Some(2), true);
        }
    });
    all.push(("thread-left-hand-below-the-surface-in-passes", round_hole(p), stock_file("j")));
    all.push((
        "thread-small-mill-in-eight-passes",
        round_hole(m8_with_a_small_mill(3.0, 8)),
        stock_file("j"),
    ));
    all.push((
        "thread-first-pass-too-deep-in-the-wall",
        round_hole(m8_with_a_small_mill(3.0, 2)),
        stock_file("j"),
    ));

    // A work origin moved: the stock's file and an insert board's with
    // Z0 on the bed, a plug's from its board's middle, a backer plug cut
    // out of a larger board, a file of several steps and a step tied to
    // the model.
    let [on_the_bed, middle, left_on_the_bed] = moved_origins();
    let from = |mut p: Project, origin: WorkOrigin| {
        p.base.origin = origin;
        p
    };
    all.push(("origin-flat-pocket-top-right-on-the-bed", from(project(), on_the_bed), stock_file("j")));
    all.push(("origin-flat-inserts-top-right-on-the-bed", from(project(), on_the_bed), second_file("j")));
    all.push(("origin-vcarve-plug-from-the-middle", from(vcarve_project(true), middle), second_file("j")));
    let mut p = backer();
    set_cut_out(&mut p, true, true);
    all.push(("origin-backer-plug-cut-out-top-right-on-the-bed", from(p, on_the_bed), second_file("j")));
    all.push((
        "origin-joined-left-middle-on-the-bed",
        from(three_ops(), left_on_the_bed),
        Golden::Joined(&["j", "c", "v"]),
    ));
    all.push((
        "origin-tied-pocket-top-right-on-the-bed",
        from(on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]), on_the_bed),
        stock_file("p"),
    ));

    // Short bits, made as the list gets to them on the stock: a pocket
    // with one after the outer pocket round it and alone; a contour
    // after a pocket all round it and beside material left on one side;
    // and a pocket on drawn shapes set to only what is left after a
    // wider one.
    let (mut nested, _) = Nested::with_short_mills();
    let outer = nested.pocket("outer", &[9.0], &[]);
    let inner = with_tools(nested.pocket("inner", &[6.0], &[]), &["t-short"]);
    nested.p.steps = vec![outer, inner.clone()];
    nested.p.validate().unwrap();
    all.push(("short-bit-pocket-after-the-outer", nested.p.clone(), Golden::Listed("inner", None)));
    nested.p.steps = vec![inner];
    nested.p.validate().unwrap();
    all.push(("short-bit-pocket-alone", nested.p, Golden::Listed("inner", None)));
    let mut p = drawn_board(&square_and_its_sides(outside));
    let cut = drawn_contour(&p, &[0], outside, Some(12.0), false);
    p.steps = vec![drawn_pocket(&p, "pocket", &[1], 8.0), cut.clone()];
    p.validate().unwrap();
    all.push(("short-bit-contour-after-a-pocket-all-round", p.clone(), Golden::Listed("c", None)));
    p.steps[0] = drawn_pocket(&p, "pocket", &[2], 8.0);
    p.validate().unwrap();
    all.push(("short-bit-contour-beside-material-left", p, Golden::Listed("c", None)));
    let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &["t-big"]), &[0, 1]));
    let mut rest = another_step(&p, "k", "Rest", pocket_task(3.0, 0.0, offset, longer, &one));
    if let Task::Pocket { rest, .. } = &mut rest.task {
        *rest = true;
    }
    p.steps.push(rest);
    all.push(("rest-pocket-on-drawn-shapes-after-a-wider-one", p, Golden::Listed("k", None)));

    // Files of several steps that hold steps tied to the model.
    let mut p = holes_and_edges(vec![
        tied_pocket("top", vec![10], &["t-six"]),
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_chamfer("c", vec![31], "t-v90"),
    ]);
    tie_of(&mut p, "top").margin = 0.0;
    all.push(("joined-tied-pockets-and-a-tied-chamfer", p, Golden::Joined(&["top", "bore", "c"])));
    all.push((
        "joined-tied-pocket-and-tied-contour",
        on_a_part(vec![
            tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"]),
            tied_contour("c", vec![13, 11], true),
        ]),
        Golden::Joined(&["p", "c"]),
    ));
    all
}

/// The builds of `golden_builds` that are meant to be refused. Every
/// other one is meant to be built: one refused by a slip in its project,
/// a wrong id or a missing tool, would have its refusal hashed and guard
/// nothing.
const GOLDEN_REFUSALS: &[&str] = &[
    "pocket-too-narrow-for-tool",
    "pocket-only-an-open-line",
    "pocket-no-tool",
    "pocket-no-shapes",
    "pocket-starts-below-its-floor",
    "pocket-starts-below-the-stock",
    "pocket-has-no-second-part",
    "pocket-wider-than-the-machine-travels",
    "pocket-without-a-drawing",
    "pocket-deeper-than-the-flutes",
    "pocket-row-for-adaptive-clearing",
    "pocket-stepover-wider-than-the-tool",
    "pocket-faster-than-the-spindle",
    "contour-deeper-than-the-flutes",
    "contour-tool-missing",
    "contour-v-bit-deeper-than-its-cone",
    "contour-shapes-too-close",
    "contour-too-wide-to-run-inside",
    "contour-starts-below-its-depth",
    "contour-deeper-than-the-stock",
    "contour-v-bit-through-with-tabs",
    "contour-v-bit-deeper-than-the-stock",
    "contour-v-bit-to-a-depth-with-tabs",
    "chamfer-deeper-than-the-stock",
    "chamfer-bevel-wider-than-the-shape",
    "chamfer-rounding-inside-a-shape-too-small",
    "chamfer-with-an-end-mill",
    "chamfer-rounding-bit-without-a-corner-radius",
    "drill-cutting-edges-too-short",
    "drill-shank-into-the-hole",
    "drill-point-out-of-the-stock",
    "drill-starts-below-its-point",
    "drill-as-deep-as-the-stock",
    "facing-from-a-start-depth-and-above",
    "facing-nothing-to-face",
    "facing-as-deep-as-the-stock",
    "facing-from-the-list-with-nothing-glued",
    "vcarve-no-v-bit",
    "vcarve-plug-margin-too-small",
    "vcarve-cut-out-without-an-end-mill",
    "vcarve-deeper-than-the-flutes",
    "vcarve-plug-board-too-thin",
    "vcarve-cut-out-tool-too-short",
    "vcarve-v-bit-too-narrow-for-the-depth",
    "flat-insert-margin-too-small",
    "flat-backer-shapes-too-close",
    "flat-insert-thinner-than-the-pocket",
    "flat-loose-end-mill-too-short-for-the-inserts",
    "flat-start-depth-through-the-board",
    "flat-loose-inserts-too-close",
    "flat-loose-mirrored-inserts-too-close",
    "flat-pocket-as-deep-as-the-stock",
    "joined-with-a-step-refused",
    "joined-of-nothing",
    // The fixture as the app wrote it lacks rows for its V-bit and for
    // its plug's material; it is built with them below as well.
    "fixture-v4-vcarve-pocket",
    "fixture-v4-vcarve-plug",
    "fixture-v4-flat-backer-plug",
    "glue-up-by-hand",
    "no-such-step",
    "tied-pocket-shape-lost",
    "tied-contour-drawn-and-tied-shapes",
    "down-to-the-part-without-its-part",
    "down-to-the-part-bit-too-short",
    "thread-first-pass-too-deep-in-the-wall",
    "short-bit-pocket-alone",
    "short-bit-contour-beside-material-left",
];

/// Builds and simulates what a build of `golden_builds` asks for.
fn golden_made(project: &Project, golden: &Golden) -> Result<Preview, Vec<String>> {
    match golden {
        Golden::File(step, part, standing) => preview_with(project, step, *part, *standing),
        Golden::Joined(steps) => preview_combined(
            project,
            &steps.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        ),
        Golden::Given(step, part) => {
            preview_given(project, step, Part::Pocket, &golden_at_hand(project, part))
        }
        Golden::Listed(step, part) => {
            let parts = part.as_ref().map_or_else(Parts::none, |part| golden_at_hand(project, part));
            let cache = &mut crate::timeline::Cache::default();
            crate::timeline::listed_part_given(project, step, cache, &parts)
                .unwrap_or_else(|| panic!("{step} is not made by the list on the stock"))
                .map(preview_built)
        }
    }
}

/// A length or a depth, mm, to a ten-thousandth: what is drawn and
/// simulated does not hang on a number's last bits, which a machine's
/// library may make otherwise.
fn golden_mm(v: f64) -> String {
    let v = (v * 1e4).round() / 1e4;
    format!("{:.4}", if v == 0.0 { 0.0 } else { v })
}

fn golden_points(ring: &[Point]) -> String {
    ring.iter()
        .map(|q| format!("{},{}", golden_mm(q[0]), golden_mm(q[1])))
        .collect::<Vec<_>>()
        .join(" ")
}

fn golden_regions(regions: &[Region]) -> Vec<String> {
    regions
        .iter()
        .flat_map(|r| {
            std::iter::once(format!("outer {}", golden_points(&r.outer)))
                .chain(r.holes.iter().map(|h| format!("hole {}", golden_points(h))))
        })
        .collect()
}

/// Puts a part of a build's text: its heading after a group separator,
/// and each of its items ended by a record separator. No file, message
/// or number holds either character.
fn golden_put(out: &mut String, heading: &str, items: impl IntoIterator<Item = String>) {
    out.push('\u{1d}');
    out.push_str(heading);
    out.push('\n');
    for item in items {
        out.push_str(&item);
        out.push_str("\u{1e}\n");
    }
}

/// Everything a build gives, as text: the file's G-code as written, what
/// it says before cutting, its warnings and notes, the problems its
/// simulation finds, and the rest of what is built of it (its board, its
/// shapes as cut, the material it expects gone), in that order; or the
/// reasons it is refused. Its stats are left out, being worked out from
/// the G-code.
pub(super) fn golden_text(made: &Result<Preview, Vec<String>>) -> String {
    let mut out = String::new();
    let (built, problems) = match made {
        Err(reasons) => {
            golden_put(&mut out, "refused", reasons.iter().cloned());
            return out;
        }
        Ok(preview) => (&preview.built, &preview.problems),
    };
    let mm = golden_mm;
    golden_put(
        &mut out,
        "file",
        [format!("{:?}", built.part), built.file_name.clone()],
    );
    golden_put(&mut out, "gcode", [built.gcode.clone()]);
    golden_put(&mut out, "before", built.before.iter().cloned());
    golden_put(&mut out, "warnings", built.warnings.iter().cloned());
    golden_put(&mut out, "notes", built.notes.iter().cloned());
    golden_put(
        &mut out,
        "problems",
        problems
            .iter()
            .map(|p| format!("{}: {}", p.line, p.message)),
    );
    let Stock {
        width,
        height,
        thickness,
        through,
    } = built.stock;
    golden_put(
        &mut out,
        "stock",
        [width, height, thickness, through].map(mm),
    );
    let corners = |b: [f64; 4]| b.map(mm).join(" ");
    golden_put(
        &mut out,
        "board",
        [
            format!("piece {}", built.piece.map_or("-".into(), corners)),
            format!("cut width {}", built.cut_width.map_or("-".into(), mm)),
            format!("shapes {}", built.shapes.map_or("-".into(), corners)),
            format!(
                "frame {}",
                built.frame.map_or("-".into(), |f| format!(
                    "{} {}",
                    mm(f.mirror_x),
                    mm(f.offset_y)
                ))
            ),
            format!(
                "origin {}",
                built.origin.map_or("-".into(), |o| golden_points(&[o]))
            ),
        ],
    );
    golden_put(
        &mut out,
        "flat fit",
        built.flat_fit.map(|f| {
            format!(
                "gap {} to {}, interference {}, proud {}, removed {}, added {}, as drawn {}, interferes {}",
                mm(f.gap_min),
                mm(f.gap_max),
                mm(f.interference_area),
                mm(f.proud),
                mm(f.removed_area),
                mm(f.added_area),
                f.as_drawn,
                f.interferes
            )
        }),
    );
    golden_put(
        &mut out,
        "cuttable",
        built.cuttable.iter().map(|r| golden_points(r)),
    );
    golden_put(
        &mut out,
        "narrow",
        built.narrow.iter().map(|s| golden_points(s)),
    );
    golden_put(&mut out, "pocket", golden_regions(&built.pocket));
    let mut gone = Vec::new();
    if let Some(g) = &built.gone {
        for (regions, width, depth) in &g.strips {
            gone.push(format!("strip {} wide, {} deep", mm(*width), mm(*depth)));
            gone.extend(golden_regions(regions));
        }
        for (regions, depth) in &g.areas {
            gone.push(format!("area {} deep", mm(*depth)));
            gone.extend(golden_regions(regions));
        }
        for (lines, width, depth) in &g.lines {
            gone.push(format!("lines {} wide, {} deep", mm(*width), mm(*depth)));
            gone.extend(lines.iter().map(|l| golden_points(l)));
        }
    }
    golden_put(&mut out, "gone", gone);
    out
}

/// SHA-256 of `data`, in hex. The crate has no hash of its own that
/// would do, and takes on no dependency for a test.
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut k] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = k
                .wrapping_add(s1)
                .wrapping_add(choice)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            k = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (sum, v) in h.iter_mut().zip([a, b, c, d, e, f, g, k]) {
            *sum = sum.wrapping_add(v);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

#[test]
fn the_hash_the_files_are_held_by_is_sha_256() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    // 56 bytes: the length no longer fits in the block, and takes another.
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert_eq!(
        sha256_hex(&[b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

/// Where the hashes of the golden builds are kept.
fn gcode_hashes_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gcode-hashes.json")
}

/// The name of every build of `golden_builds` with its text, in the
/// order of the list. Built on several threads at once, each build being
/// a thing of its own. A build that panics has that for its text.
fn golden_texts() -> Vec<(&'static str, String)> {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    let builds = golden_builds();
    let next = AtomicUsize::new(0);
    let texts: Mutex<Vec<String>> = Mutex::new(vec![String::new(); builds.len()]);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            std::thread::Builder::new()
                .stack_size(32 << 20)
                .spawn_scoped(scope, || loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((_, project, golden)) = builds.get(i) else {
                        break;
                    };
                    let text = catch_unwind(AssertUnwindSafe(|| {
                        golden_text(&golden_made(project, golden))
                    }))
                    .unwrap_or_else(|_| "\u{1d}panicked\n".into());
                    texts.lock().unwrap()[i] = text;
                })
                .unwrap();
        }
    });
    let texts = texts.into_inner().unwrap();
    builds.iter().map(|(name, ..)| *name).zip(texts).collect()
}

/// With `GCODE_HASH_TEXTS` set to a name, writes the text of each build,
/// the one that is hashed, to a file of its own in
/// `target/gcode-hash-texts/<name>/`, emptied first so that no text of a
/// build that is gone is left there; set to 1, in `latest/`.
fn write_golden_texts(texts: &[(&str, String)]) {
    let Ok(asked) = std::env::var("GCODE_HASH_TEXTS") else {
        return;
    };
    let name = if asked.is_empty() || asked == "1" {
        "latest"
    } else {
        asked.as_str()
    };
    assert!(
        name.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        "GCODE_HASH_TEXTS names a folder under target/gcode-hash-texts/: letters, digits, - and _ only"
    );
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/gcode-hash-texts")
        .join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    for (name, text) in texts {
        std::fs::write(folder.join(format!("{name}.txt")), text).unwrap();
    }
}

/// The files of every kind of step on drawn shapes, and every file of
/// every inlay, are as they were: their G-code, what they say and the
/// rest of what is built, as `golden_text` gives it, by the hashes kept
/// in `tests/fixtures/gcode-hashes.json`.
#[test]
fn the_files_of_drawn_shapes_are_as_they_were() {
    let kept: std::collections::BTreeMap<String, String> = serde_json::from_str(
        &std::fs::read_to_string(gcode_hashes_file())
            .expect("tests/fixtures/gcode-hashes.json is there"),
    )
    .expect("tests/fixtures/gcode-hashes.json is a map of names to hashes");
    let texts = golden_texts();
    write_golden_texts(&texts);
    let mut names: Vec<&str> = texts.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), texts.len(), "two golden builds have one name");

    let mut wrong: Vec<String> = Vec::new();
    for refused in GOLDEN_REFUSALS {
        if !names.contains(refused) {
            wrong.push(format!("{refused}: said to be refused, but no such build"));
        }
    }
    for (name, text) in &texts {
        if text.starts_with("\u{1d}panicked") {
            wrong.push(format!("{name}: the build panicked"));
            continue;
        }
        // A build refused by a slip in its project would hold nothing.
        let refused = text.starts_with("\u{1d}refused\n");
        if refused != GOLDEN_REFUSALS.contains(name) {
            wrong.push(format!(
                "{name}: {}",
                if refused {
                    "refused, but meant to be built"
                } else {
                    "built, but meant to be refused"
                }
            ));
            continue;
        }
        match kept.get(*name) {
            None => wrong.push(format!("{name}: no hash is kept for it")),
            Some(hash) if *hash != sha256_hex(text.as_bytes()) => {
                wrong.push(format!("{name}: what it gives has changed"))
            }
            Some(_) => {}
        }
    }
    for name in kept.keys() {
        if !names.contains(&name.as_str()) {
            wrong.push(format!(
                "{name}: a hash is kept for it, but it is no longer built"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "The files of drawn shapes are not as they were:\n  {}\n\n\
         To see what changed, run `GCODE_HASH_TEXTS=after cargo test -p inlay-core \
         the_files_of_drawn_shapes`: it writes the text that is hashed, a file to a build, \
         into target/gcode-hash-texts/after/. Write the texts as they were the same way, \
         with `GCODE_HASH_TEXTS=before`, in a checkout of the last commit the test passed \
         on (`git worktree add ../before <commit>`; its texts land in its own target/), or \
         in this one before making the change; then compare the two folders. Only when the \
         change is meant, write the hashes anew with `cargo test -p inlay-core \
         write_gcode_hashes -- --ignored`, and say so in the commit.",
        wrong.join("\n  ")
    );
}

/// Writes `tests/fixtures/gcode-hashes.json` from the code as it is.
/// Run it only when a change to the files of drawn shapes is meant, and
/// then say so in the commit, with what changed and why:
/// `cargo test -p inlay-core write_gcode_hashes -- --ignored`.
#[test]
#[ignore]
fn write_gcode_hashes() {
    let texts = golden_texts();
    write_golden_texts(&texts);
    let mut json = String::from("{\n");
    for (i, (name, text)) in texts.iter().enumerate() {
        assert!(
            !text.starts_with("\u{1d}panicked"),
            "{name}: the build panicked"
        );
        assert_eq!(
            text.starts_with("\u{1d}refused\n"),
            GOLDEN_REFUSALS.contains(name),
            "{name}: refused where it is meant to be built, or the other way round"
        );
        json.push_str(&format!(
            "  {}: \"{}\"{}\n",
            serde_json::to_string(name).unwrap(),
            sha256_hex(text.as_bytes()),
            if i + 1 < texts.len() { "," } else { "" }
        ));
    }
    json.push_str("}\n");
    std::fs::write(gcode_hashes_file(), json).unwrap();
}
