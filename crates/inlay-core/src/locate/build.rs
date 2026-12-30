//! Locating holes built by the builders there are: the project rewritten for
//! the build, as the material lies, so that the step is a drilling on
//! circles of the holes' size where its tool is a drill as wide as them, and
//! a pocket on those circles where it is a flat end mill. Everything those
//! builders refuse or warn of stands.

use super::{centre, next_turn, said, side_origin, Locate, With, SAME};
use crate::build::{build_lying, Built, OnStock, Part};
use crate::geom::{length, Point};
use crate::parts::Parts;
use crate::project::{DesignRegion, DrillDepth, OriginZ, Project, Setup, Task};
use crate::tools::ToolKind;
use crate::turn::{as_it_lies, Axis, FileSide};

/// A drill as wide as the holes to within this, mm, drills them.
pub const DRILL_TOLERANCE: f64 = 0.01;

/// How far the straight sides of the circle a hole is cut on may lie inside
/// the circle, mm: so the hole is its diameter to within half of it each way.
const SAG: f64 = 0.002;

/// What cuts the holes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cutter {
    /// A drill as wide as them, taken straight down at each centre.
    Drill,
    /// A flat end mill narrower than them, clearing each as a pocket.
    Mill,
}

/// The step's tool as a cutter of the holes, or why it is none.
fn cutter(project: &Project, locate: &Locate) -> Result<Cutter, String> {
    let d = said(locate.diameter);
    let want = format!("a drill as wide as the holes, {d} mm, or a flat end mill narrower than them");
    let Some(id) = &locate.tool_id else {
        return Err(format!("Choose {want}."));
    };
    let Some(tool) = project.tools.iter().find(|t| &t.id == id) else {
        return Err(format!("Its tool is not in the project's tool list. Choose {want}."));
    };
    match tool.kind {
        ToolKind::Drill if (tool.diameter - locate.diameter).abs() <= DRILL_TOLERANCE => Ok(Cutter::Drill),
        ToolKind::Drill => Err(format!(
            "\"{}\" is a drill {} mm wide, and the holes are {d} mm: choose {want}.",
            tool.name,
            said(tool.diameter)
        )),
        ToolKind::FlatEnd if tool.diameter < locate.diameter => Ok(Cutter::Mill),
        ToolKind::FlatEnd => Err(format!(
            "\"{}\" is a flat end mill {} mm wide, too wide for holes of {d} mm: it would leave them uncut. Choose a flat end mill narrower than {d} mm, or a drill of {d} mm.",
            tool.name,
            said(tool.diameter)
        )),
        _ => Err(format!("\"{}\" is neither a drill nor a flat end mill: choose {want}.", tool.name)),
    }
}

/// A circle of `diameter` round `at` of the stock as the drawing `design`
/// is placed on it, as the drawing stores a shape: fine enough that its
/// straight sides lie within [`SAG`] of the circle, its corners as far
/// outside as its sides' middles are inside.
fn circle(design: &crate::project::Design, at: Point, diameter: f64) -> Vec<Point> {
    let r = diameter / 2.0;
    let sides = (std::f64::consts::PI / (1.0 - SAG / r).clamp(-1.0, 1.0).acos()).ceil().clamp(32.0, 4096.0) as usize;
    let half = std::f64::consts::PI / sides as f64;
    let corner = 2.0 * r / (1.0 + half.cos());
    // As the drawing stores it: before it is mirrored and scaled.
    let x = if design.mirror { design.width - at[0] / design.scale } else { at[0] / design.scale };
    let (y, corner) = (at[1] / design.scale, corner / design.scale);
    (0..sides)
        .map(|k| {
            let a = k as f64 / sides as f64 * std::f64::consts::TAU;
            [x + corner * a.cos(), y + corner * a.sin()]
        })
        .collect()
}

/// The project as the material lies at step `index`, the step's holes as
/// circles of their own and the step a drilling or a pocket on them: with
/// `board`, the board under the material that thick, its Z0 on its top,
/// the holes `board_depth` deep in it. With what is said of the holes'
/// mirror, for pin holes.
fn rewritten(
    project: &Project,
    index: usize,
    locate: &Locate,
    cutter: Cutter,
    mirror: Option<Axis>,
    board: Option<f64>,
) -> (Project, Option<String>) {
    let mut out = as_it_lies(project, index).into_owned();
    let Some(design) = out.design.as_mut() else {
        return (out, None);
    };
    let step = &out.steps[index];
    let mut centres: Vec<Point> = design.placed_regions(&step.region_ids).iter().map(centre).collect();
    let (w, h) = design.placed_size();
    let mut said_of = None;
    // Never about Z: refused in `build`.
    if let Some(about) = mirror.filter(|about| *about != Axis::Z) {
        let mirrored: Vec<Point> = centres
            .iter()
            .map(|c| match about {
                Axis::Y => [w - c[0], c[1]],
                _ => [c[0], h - c[1]],
            })
            .collect();
        centres.extend(mirrored);
        said_of = Some(match about {
            Axis::Y => format!(
                "Beside each hole its mirror about the line of the turn over about Y is cut: X {} mm, the middle of the stock as it lies. A hole on that line is cut once.",
                said(w / 2.0)
            ),
            _ => format!(
                "Beside each hole its mirror about the line of the turn over about X is cut: Y {} mm, the middle of the stock as it lies. A hole on that line is cut once.",
                said(h / 2.0)
            ),
        });
    }
    let mut holes: Vec<Point> = Vec::new();
    for c in centres {
        if holes.iter().all(|o| length(o[0] - c[0], o[1] - c[1]) > 2.0 * SAME) {
            holes.push(c);
        }
    }
    let first = design.regions.iter().map(|r| r.id + 1).max().unwrap_or(0);
    let layer = design.layers.first().map_or(0, |l| l.id);
    let lines: Vec<u32> = design.regions.iter().filter(|r| r.open && step.region_ids.contains(&r.id)).map(|r| r.id).collect();
    let circles: Vec<DesignRegion> = holes
        .iter()
        .enumerate()
        .map(|(k, at)| DesignRegion {
            id: first + k as u32,
            color: None,
            layer,
            outer: circle(design, *at, locate.diameter),
            holes: Vec::new(),
            open: false,
            feature: None,
        })
        .collect();
    let mut ids: Vec<u32> = circles.iter().map(|c| c.id).collect();
    ids.extend(lines);
    design.regions.extend(circles);
    if let Some(thickness) = board {
        out.base.thickness = thickness;
        out.base.origin.z = OriginZ::Top;
    }
    let depth = board.map(|_| locate.board_depth).or(locate.depth);
    let through_cut = Setup::of(&out, &out.steps[index]).through_cut;
    let thickness = out.base.thickness;
    let step = &mut out.steps[index];
    if board.is_some() {
        step.name = format!("{} board", step.name);
    }
    step.region_ids = ids;
    step.task = match cutter {
        Cutter::Drill => Task::Drill {
            depth,
            depth_of: if depth.is_some() { DrillDepth::FullWidth } else { DrillDepth::Point },
            start_depth: 0.0,
            pause: 0,
            tool_id: locate.tool_id.clone(),
        },
        Cutter::Mill => Task::Pocket {
            depth: depth.unwrap_or(thickness + through_cut),
            start_depth: 0.0,
            pattern: Default::default(),
            direction: Default::default(),
            clearing_tool_ids: locate.tool_id.iter().cloned().collect(),
            rest: false,
        },
    };
    (out, said_of)
}

/// Builds the file of one part of the locating holes at `index`: the holes
/// in the stock, or of pin holes (`Part::Plug`) the same holes in the board
/// under the material.
pub(crate) fn build(
    project: &Project,
    index: usize,
    locate: &Locate,
    part: Part,
    stock: Option<OnStock>,
    parts: &Parts,
) -> Result<Built, Vec<String>> {
    let step = &project.steps[index];
    let pins = locate.with == With::Pins;
    if part == Part::Plug && !pins {
        return Err(vec![
            "Only an inlay, and pin holes in the board under the stock, have a second file. These holes have one file.".into(),
        ]);
    }
    // Before a turn that is not a turn over, pin holes are refused before
    // they come here ([`crate::turn::unbuilt::pins`]), in the same words,
    // which are given here too: never a refusal with no words.
    let mirror = match (pins, next_turn(project, index)) {
        (false, _) => None,
        (true, Some((_, None))) => return Err(vec![crate::turn::unbuilt::PINS_BEFORE_NOT_OVER.to_string()]),
        (true, Some((_, Some(about)))) => Some(about),
        (true, None) => {
            return Err(vec![
                "Pin holes are cut beside their mirror about the line of the turn over that follows them, and no turn follows this step. Put a turn over below it, or cut locator holes for the probe.".into(),
            ])
        }
    };
    let cutter = cutter(project, locate).map_err(|e| vec![e])?;
    if part == Part::Pocket {
        let side = FileSide::of(project, index);
        let (lying, mirrored) = rewritten(project, index, locate, cutter, mirror, None);
        let (mut built, _) = build_lying(&lying, &step.id, Part::Pocket, None, stock, parts, &side, None)?;
        built.notes.extend(mirrored);
        return Ok(built);
    }
    // The board: as thick as the stock, or the holes' depth and their
    // width more where that is thicker, which no number of the file hangs
    // on with Z0 on its top.
    let thickness = project.base.thickness.max(locate.board_depth + locate.diameter + 1.0);
    let (lying, _) = rewritten(project, index, locate, cutter, mirror, Some(thickness));
    let moved = side_origin(project, index).and_then(|origin| origin.at);
    let point = match moved {
        Some(_) => "centre of the locator hole of the stock".to_string(),
        None => {
            let words = project.base.origin.describe(false);
            words.split("X0 Y0 = ").nth(1).unwrap_or("left bottom corner of the stock").to_string()
        }
    };
    let origin = super::SideOrigin {
        at: moved,
        line: format!("Z0 = top of the board, X0 Y0 = where the {point} will lie"),
        lines: Vec::new(),
        before: vec![
            format!("Cut this file into the board the stock is to lie on, before the stock is laid on: set X0 Y0 where the files of the stock have it, where the {point} will lie."),
            match project.base.origin.z {
                OriginZ::Top => "Set Z0 on the top of the board.".to_string(),
                OriginZ::Bed => "Set Z0 on the top of the board, not on the bed: its holes are measured from there.".to_string(),
            },
            "Leave the board where it is until the stock's last side is cut: its pins hold each side where the one before lay.".to_string(),
        ],
    };
    let side = FileSide::of_board(
        vec![
            "Holes for the pins, in the board the stock lies on".to_string(),
            "Cut before the stock is laid on, with X0 Y0 where the files of the stock have it".to_string(),
        ],
        origin,
    );
    let (mut built, _) = build_lying(&lying, &step.id, Part::Pocket, None, None, parts, &side, None)?;
    built.part = Part::Plug;
    // It is cut as the stock is: no setting says what the board is.
    built.notes.push(format!(
        "The board is cut with the tools' rows for the stock's material, {}, whatever it is made of.",
        project.base.material.key()
    ));
    Ok(built)
}
