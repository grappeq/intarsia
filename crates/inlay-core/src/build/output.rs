use super::*;

/// Builds one file that runs the stock's part of several steps one after the
/// other, in the order given: an inlay's pocket, or a plain operation. A tool
/// that the next step also starts with stays in the spindle, and tools keep
/// one number each through the whole file: a bit the project carries under
/// two ids is one tool there (`Tool::same_bit`).
pub fn build_combined(project: &Project, step_ids: &[String]) -> Result<Built, Vec<String>> {
    build_combined_given(project, step_ids, &Parts::none())
}

/// As [`build_combined`], with the placed parts at hand, as [`build_given`]
/// takes them.
pub fn build_combined_given(project: &Project, step_ids: &[String], given: &Parts) -> Result<Built, Vec<String>> {
    if step_ids.is_empty() {
        return Err(vec!["Tick what the file should cut.".to_string()]);
    }
    crate::turn::one_stretch(project, step_ids)?;
    let name_of = |id: &str| {
        project
            .steps
            .iter()
            .find(|j| j.id == id)
            .map_or("?", |j| j.name.as_str())
    };

    let mut parts: Vec<(&str, Built)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for id in step_ids {
        match build_given(project, id, Part::Pocket, None, None, given) {
            Ok(built) => parts.push((name_of(id), built)),
            Err(reasons) => errors.extend(
                reasons
                    .into_iter()
                    .map(|reason| format!("{}: {reason}", name_of(id))),
            ),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let borrowed: Vec<(&str, &Built)> = parts.iter().map(|(name, b)| (*name, b)).collect();
    let ids: Vec<&str> = step_ids.iter().map(String::as_str).collect();
    let (first, what) = stock_file_label(project, &ids, true);
    let mut built = join(project, &borrowed, first, &what)?.built;

    let mut before: Vec<String> = Vec::new();
    // Material standing above the surface is only allowed for by the step that faces it off.
    for (i, id) in step_ids.iter().enumerate().skip(1) {
        if let Some((_, above)) = facing_start(project, id) {
            if above > 0.0 {
                before.push(format!(
                    "Make sure nothing stands in the way of {2} before \"{0}\", or put the facing first: it faces off {1} mm of material standing above the surface, but {2} {3} as if the surface were clear.",
                    name_of(id),
                    num(above),
                    if i == 1 { "the step" } else { "the steps" },
                    if i == 1 { "travels" } else { "travel" }
                ));
            }
        }
    }
    before.append(&mut built.before);
    built.before = crate::axis::before_run_first(before);
    Ok(built)
}

/// What the comment says that stands where a part begins in a joined file.
pub(super) fn marker_text(index: usize, name: &str) -> String {
    format!("Step {}: {name}", index + 1)
}

/// Several parts cut from the stock, joined into one file.
#[derive(Debug, Clone, PartialEq)]
pub struct Joined {
    pub built: Built,
    /// For each part, the line of the file its comment stands on: the part
    /// is every line from there to the next part's.
    pub starts: Vec<u32>,
    /// For each part, how deep the stock goes as it lies there, mm: its
    /// thickness, and how far under it a cut of that side may go.
    pub deep: Vec<f64>,
}

/// Joins the files of several parts cut from the stock into one, in the
/// order given; each comes with the name of its step. A tool that the next
/// part also starts with stays in the spindle, and tools keep one number
/// each through the whole file. The file is named by [`project_file_name`]
/// from `first`, the place in the list of the first entry it cuts, and
/// `what` it cuts: "stock", or the entries picked. Every part is cut from
/// the side of that entry.
pub fn join(
    project: &Project,
    parts: &[(&str, &Built)],
    first: usize,
    what: &str,
) -> Result<Joined, Vec<String>> {
    join_at(project, parts, &vec![first; parts.len()], first, what)
}

/// What the file that joins `parts` warns of: what is of the bar once, and what is of a
/// part with its name.
pub(crate) fn joined_warnings(project: &Project, parts: &[(&str, &Built)]) -> Vec<String> {
    let mut warnings = crate::axis::warnings_of_the_bar(project);
    let of_the_bar = warnings.clone();
    for (name, built) in parts {
        warnings.extend(built.warnings.iter().filter(|w| !of_the_bar.contains(w)).map(|w| format!("{name}: {w}")));
    }
    warnings
}

/// The places left on the parts that the file that joins `parts` says.
pub(crate) fn joined_standing(parts: &[(&str, &Built)]) -> Vec<LeftStanding> {
    parts.iter().flat_map(|(_, built)| built.left_standing.clone()).collect()
}

/// As [`join`], with the place in the list of each part's step, `places`:
/// held on the bed they stand in one stretch between two turns, on the 4th
/// axis a file holds steps of several sides. Each part is then in the frame
/// of its own side, in the file and as it is read back
/// ([`super::frames`]), and the tool goes to the highest any part travels
/// at before the bar is turned under it, by the part's own turn.
pub fn join_at(
    project: &Project,
    parts: &[(&str, &Built)],
    places: &[usize],
    first: usize,
    what: &str,
) -> Result<Joined, Vec<String>> {
    let side = if places.is_empty() { crate::turn::FileSide::of(project, first) } else { crate::turn::FileSide::of_steps(project, places) };
    let label = format!("{:02} {}", first + 1, side.label(what, true));
    project
        .design
        .as_ref()
        .ok_or_else(|| vec!["The project has no design.".to_string()])?;

    // The material as it lies where each part is cut, as the part was built
    // from it: stood on an edge as thick as it was wide or deep, spun a
    // quarter round as wide as it was deep; and where the work origin lies on
    // it.
    let lyings = crate::turn::lyings(project);
    let lying_at = |place: usize| lyings.get(place).copied().unwrap_or(crate::turn::Lying::FIRST);
    let size_at = |place: usize| lying_at(place).size_in(project);
    let axis = crate::axis::InFile::of(project).map_err(|why| vec![why])?;
    let origins: Vec<[f64; 3]> = places
        .iter()
        .map(|&place| match &axis {
            Some(axis) => axis.zero(size_at(place)),
            None => side.offset(&project.base.origin, size_at(place), false),
        })
        .collect();
    let stretches = crate::turn::stretches(project);
    let stretch_of = |k: usize| stretches.get(places[k]).copied().unwrap_or(0);
    // On the 4th axis, the height the tool is at before the bar is turned:
    // the highest of the heights its steps travel at.
    let back = axis.map(|axis| axis.back());
    let turning = axis.zip(back).map(|(axis, back)| {
        let of_steps = places.iter().filter_map(|&place| project.steps.get(place)).map(|step| axis.travel(Setup::of(project, step).safe_height));
        frames::Turning { travel: of_steps.fold(frames::highest_travel(parts, &origins), f64::max), rate: axis.turn_rate(), back }
    });

    let mut tools: Vec<ProgramTool> = Vec::new();
    let mut moves: Vec<Move> = Vec::new();
    let mut as_laid: Vec<[usize; 2]> = Vec::new();
    // The tool in the spindle and its speed, and where the tool is.
    let mut loaded: Option<(u32, u32)> = None;
    let mut at: Option<[f64; 3]> = None;
    for (index, (name, built)) in parts.iter().enumerate() {
        // On the 4th axis each part turns the bar for itself: the tool goes
        // up first, and where it stands is then said in this side's frame.
        if let Some(turning) = turning.filter(|_| index > 0) {
            at = at.map(|from| {
                let (was, now) = (origins[index - 1], origins[index]);
                let up = frames::raised(&mut moves, from, turning.travel + was[2]);
                [0, 1, 2].map(|k| up[k] - was[k] + now[k])
            });
        }
        // Says where the part begins, for whoever reads the file and for
        // finding the part's lines again.
        let mut marker = Some(Move::Comment {
            text: marker_text(index, name),
        });
        // This part's tool numbers as they are in the whole file.
        let mut numbers: HashMap<u32, u32> = HashMap::new();
        for t in &built.program.tools {
            let number = match tools.iter().find(|known| known.tool.same_bit(&t.tool)) {
                Some(known) => known.number,
                None => {
                    let number = project.machine.first_tool + tools.len() as u32;
                    tools.push(ProgramTool {
                        number,
                        tool: t.tool.clone(),
                    });
                    number
                }
            };
            numbers.insert(t.number, number);
        }

        // All of a part is written as it is, or none of it.
        let begins = moves.len();
        let part = &built.program.moves;
        let mut i = 0;
        while i < part.len() {
            match &part[i] {
                Move::ToolChange { number } => {
                    let number = numbers[number];
                    let rpm = match part.get(i + 1) {
                        Some(Move::SpindleOn { rpm }) => *rpm,
                        _ => 0,
                    };
                    match (loaded, at) {
                        (Some((have, have_rpm)), Some(from)) if have == number && rpm > 0 => {
                            // The same tool again: it stays in, still turning.
                            // The comment of a part with no moves between
                            // stays where it is.
                            if let Some(off) = moves.iter().rposition(|m| !matches!(m, Move::Comment { .. })) {
                                if matches!(moves[off], Move::SpindleOff) {
                                    moves.remove(off);
                                }
                            }
                            moves.extend(marker.take());
                            if rpm != have_rpm {
                                moves.push(Move::SpindleOn { rpm });
                            }
                            loaded = Some((number, rpm));
                            i += 2;
                            // On the 4th axis the tool is up already: the part
                            // turns the bar from there.
                            while let Some(m @ Move::Turn { .. }) = part.get(i) {
                                moves.push(m.clone());
                                i += 1;
                            }
                            // It is not parked high above the work this time: travel at
                            // the higher of the two parts' travel heights.
                            if let Some(Move::RapidXy { to }) = part.get(i) {
                                let next = match part.get(i + 1) {
                                    Some(Move::Rapid { to }) => to[2],
                                    _ => from[2],
                                };
                                let z = from[2].max(next);
                                moves.push(Move::Rapid {
                                    to: [from[0], from[1], z],
                                });
                                moves.push(Move::Rapid {
                                    to: [to[0], to[1], z],
                                });
                                at = Some([to[0], to[1], z]);
                                i += 1;
                            }
                            continue;
                        }
                        _ => {
                            moves.extend(marker.take());
                            moves.push(Move::ToolChange { number });
                            loaded = Some((number, rpm));
                            at = None;
                        }
                    }
                }
                m @ (Move::Rapid { to } | Move::Feed { to, .. } | Move::FeedTurn { to, .. } | Move::Arc { to, .. }) => {
                    at = Some(*to);
                    moves.extend(marker.take());
                    moves.push(m.clone());
                }
                m => {
                    moves.extend(marker.take());
                    moves.push(m.clone());
                }
            }
            i += 1;
        }
        // A part with no moves, as a pocket that finds nothing left to
        // clear: its comment still says where it stands.
        moves.extend(marker.take());
        if !built.program.as_laid.is_empty() {
            as_laid.push([begins, moves.len()]);
        }
    }

    // With no A the Controller would run it as a flat job.
    if axis.is_some() && !moves.iter().any(|m| matches!(m, Move::Turn { .. })) {
        return Err(vec![crate::axis::NOTHING_TO_RUN.to_string()]);
    }

    let names: Vec<&str> = parts.iter().map(|(name, _)| *name).collect();
    let mut program = Program {
        name: format!("{} - {label} - {}", project.name, names.join(", ")),
        // On the 4th axis none of the stock's origin is true.
        origin: axis.is_none().then(|| side.origin(&project.base.origin, false)),
        side: side.header(true),
        tools,
        safe_z: parts
            .iter()
            .map(|(_, b)| b.program.safe_z)
            .fold(0.0, f64::max),
        moves,
        as_laid,
    };
    project_numbers(project, &mut program);
    // The material as it lies where the first part is cut, which is not
    // `first` where that entry gave no part: the thickness the depths count
    // on, and what is said of it and of the work origin, read it.
    let [width, height, thickness] = size_at(places.first().copied().unwrap_or(first));
    let markers: Vec<String> = parts.iter().enumerate().map(|(index, (name, _))| marker_text(index, name)).collect();
    let frames = Frames::of_parts(&program.moves, &markers, &origins, turning);
    let (mut gcode, interpreted, stats) = written(&program, &project.machine, "file", &frames)?;

    // Where each part's comment came to stand.
    let mut starts: Vec<u32> = Vec::with_capacity(parts.len());
    let mut lines = gcode.lines().enumerate();
    for marker in &markers {
        let wanted = carvera::comment_line(marker);
        let line = lines
            .find(|(_, text)| *text == wanted)
            .map(|(at, _)| at as u32 + 1)
            .ok_or_else(|| {
                vec!["Internal error: a part of the joined file was not found again.".to_string()]
            })?;
        starts.push(line);
    }
    let interpreted = frames::read_by_part(&frames, &gcode, interpreted, &starts, &origins)?;
    // Each part is cut with the bar as its step has it.
    let mut on_axis: Option<crate::stick_out::OnAxis> = None;
    for ((k, &from), &place) in starts.iter().enumerate().zip(places) {
        let to = starts.get(k + 1).copied().unwrap_or(u32::MAX);
        let own = interpreted.segments.iter().filter(|s| s.line >= from && s.line < to);
        if let Some(why) = crate::axis::misturned_at(project, place, &gcode, &interpreted, own.clone()) {
            return Err(vec![why]);
        }
        if let Some(why) = crate::axis::turned_otherwise(project, place, parts[k].1, &interpreted, own) {
            return Err(vec![why]);
        }
        // Nor nearer the chuck or the tailstock, on the way from the part
        // before it too.
        if let Some(places) = crate::axis::Places::lying(project, lying_at(place)).map_err(|why| vec![why])? {
            // Its moves over the bar, to the back and out from there, too.
            let crossed = places.crossed(interpreted.crossings.iter().filter(|at| at.line >= from && at.line < to));
            let own = interpreted.segments.iter().filter(|s| s.line >= from && s.line < to).chain(&crossed);
            let too_near = places.too_near(own.clone(), &program.tools);
            if !too_near.is_empty() {
                return Err(too_near.into_iter().map(|why| format!("{}: {why}", parts[k].0)).collect());
            }
            on_axis.get_or_insert_with(|| crate::stick_out::OnAxis::of(&places)).keep_off(&places, own, &program.tools, &project.machine)?;
        }
    }
    let stick_out = crate::stick_out::before_simulated(&mut gcode, &project.machine, &program.tools, false, on_axis.as_ref())?;
    let through_of = |stretch: usize| {
        let of_side = parts.iter().enumerate().filter(|(k, _)| stretch_of(*k) == stretch);
        of_side.map(|(_, (_, b))| b.stock.through).fold(0.0, f64::max)
    };
    let deep: Vec<f64> = places.iter().enumerate().map(|(k, &place)| size_at(place)[2] + through_of(stretch_of(k))).collect();

    let mut before: Vec<String> = Vec::new();
    // Of the bar, not of a part: once for the file.
    let mut notes: Vec<String> = Vec::new();
    // Said once for the whole file, not for each of its parts.
    let once: Vec<String> = origin_before(project, thickness, false)
        .into_iter()
        .chain(origin_probe_before(project, false))
        .chain(side.before(false))
        .chain(exact_board_before(project, width, height, false).filter(|_| !side.moved(false)))
        .collect();
    let mut said: Vec<String> = Vec::new();
    for (name, built) in parts {
        // How far its bits stick out is said of the whole file, below.
        let own: Vec<&String> = built.stick_out.iter().filter_map(|s| s.said.as_ref()).collect();
        for w in built.before.iter().filter(|w| !own.contains(w)) {
            if once.contains(w) {
                if !said.contains(w) {
                    said.push(w.clone());
                }
            } else if !crate::axis::is_before_run(w) {
                // What a part on the 4th axis says before a run of its own
                // file alone is not said of this one.
                before.push(format!("{name}: {w}"));
            }
        }
        notes.extend(built.notes.iter().map(|w| format!("{name}: {w}")));
    }
    // The thickness always, with Z0 on the bed; the size where a part asked for it.
    said.sort_by_key(|w| once.iter().position(|o| o == w));
    before.extend(said);
    for item in origin_before(project, thickness, false)
        .into_iter()
        .chain(origin_probe_before(project, false))
    {
        if !before.contains(&item) {
            before.push(item);
        }
    }
    before.extend(stick_out.iter().filter_map(|s| s.said.clone()));
    let before = crate::axis::before_run_of(&gcode, before);
    let pocket: Vec<Region> = parts.iter().flat_map(|(_, b)| b.pocket.clone()).collect();
    let built = Built {
        part: Part::Pocket,
        stock: Stock {
            width,
            height,
            thickness,
            through: parts
                .iter()
                .map(|(_, b)| b.stock.through)
                .fold(0.0, f64::max),
        },
        narrow: parts.iter().flat_map(|(_, b)| b.narrow.clone()).collect(),
        cuttable: parts.iter().flat_map(|(_, b)| b.cuttable.clone()).collect(),
        flat_fit: None,
        frame: None,
        origin: None,
        piece: None,
        cut_width: None,
        shapes: extent(&pocket),
        tabs: parts.iter().flat_map(|(_, b)| b.tabs.clone()).collect(),
        file_name: project_file_name(project, first, &side.label(what, true)),
        stats,
        gcode,
        before,
        warnings: joined_warnings(project, parts),
        notes,
        program,
        interpreted,
        pocket,
        // The steps before it in the file are to have cut what one needs gone.
        gone: None,
        left_standing: joined_standing(parts),
        parted: parts.iter().flat_map(|(_, b)| b.parted.clone()).collect(),
        slowest: parts.iter().filter_map(|(_, b)| b.slowest).reduce(f64::min),
        bar_turns: parts.iter().flat_map(|(_, b)| b.bar_turns.clone()).collect(),
        means: Means::default(),
        stick_out,
        on_axis,
        left_between: parts.iter().flat_map(|(_, b)| b.left_between.clone()).collect(),
        machine: project.machine.clone(),
    };
    Ok(Joined { built, starts, deep })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub map: HeightMap,
    /// Problems found while cutting, each with its G-code line.
    pub problems: Vec<sim::SimProblem>,
    /// What is worth checking that the simulation found: the pieces the
    /// file cuts free, and of a bar those that a second chuck alone then
    /// holds. Not among the file's own warnings, which come from its shapes.
    pub checks: Vec<String>,
    pub built: Built,
}

/// Builds a step's pocket file and simulates that file on the stock.
pub fn preview_pocket(project: &Project, step_id: &str) -> Result<Preview, Vec<String>> {
    preview(project, step_id, Part::Pocket)
}

/// Builds the file for one part of a step and simulates that file on the
/// part's board.
pub fn preview(project: &Project, step_id: &str, part: Part) -> Result<Preview, Vec<String>> {
    Ok(simulated(build(project, step_id, part)?))
}

/// As [`preview`], with the height a facing that takes it from the list is
/// to start at, as [`build_with`] takes it.
pub fn preview_with(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_with(project, step_id, part, standing)?))
}

/// As [`preview`], with the placed parts at hand, as [`build_given`] takes
/// them.
pub fn preview_given(project: &Project, step_id: &str, part: Part, parts: &Parts) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_given(project, step_id, part, None, None, parts)?))
}

/// [`preview_with`] and [`preview_given`] at once: with the height the list gives a
/// facing, and the placed parts at hand.
pub fn preview_standing(project: &Project, step_id: &str, part: Part, standing: Option<f64>, parts: &Parts) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_given(project, step_id, part, standing, None, parts)?))
}

/// Builds one file that runs several steps on the stock, and simulates it.
pub fn preview_combined(project: &Project, step_ids: &[String]) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_combined(project, step_ids)?))
}

/// As [`preview_combined`], with the placed parts at hand, as
/// [`build_given`] takes them.
pub fn preview_combined_given(project: &Project, step_ids: &[String], parts: &Parts) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_combined_given(project, step_ids, parts)?))
}

/// Simulates a built file on its board.
/// A file already built, simulated by itself on a fresh board with what it
/// expects to be gone taken out, as [`preview`] simulates the files it
/// builds: for a file the list of steps built, such as that of a pocket that
/// clears only what is left.
pub fn preview_built(built: Built) -> Preview {
    simulated(built)
}

pub(super) fn simulated(built: Built) -> Preview {
    let Stock {
        width,
        height,
        thickness,
        through,
    } = built.stock;
    let tools: HashMap<u32, Tool> = built
        .program
        .tools
        .iter()
        .map(|t| (t.number, t.tool.clone()))
        .collect();
    let mut map = crate::against::Grid::of_stock(width, height).block();
    if let Some(gone) = &built.gone {
        gone.clear(&mut map);
    }
    // The material before the file runs, where it goes down to the board's
    // bottom: what it cuts free is looked for only then. A bar is held at its ends, and
    // not by the most of its edge, and one left thin there counts as cut through.
    let segments = &built.interpreted.segments;
    let on_axis = built.on_axis.is_some();
    let far = built.on_axis.as_ref().map(|on_axis| on_axis.far);
    let standing = |map: &HeightMap| if on_axis { sim::on_a_bar::standing_as_it_lies(map, None, thickness) } else { map.material(thickness) };
    let before = (on_axis || sim::reaches_bottom(segments, thickness)).then(|| standing(&map));
    // Simulate what the file says, read back from its text.
    let holder = if on_axis { Some(crate::stick_out::round_on_axis(&built.machine)) } else { crate::stick_out::holder_of(&built.machine) };
    let (mut problems, _, leasts) =
        sim::simulate_segments_held(&mut map, segments, &tools, thickness + through, holder);
    let mut built = built;
    problems.extend(crate::stick_out::settle(&mut built, &crate::stick_out::held(&leasts, &tools)));
    let (freed, not_driven) = match (before, far) {
        (Some(before), Some(far)) => {
            let came = sim::on_a_bar::freed_of_bar(|| before, &standing(&map), map.nx, map.cell, map.start, sim::on_a_bar::Holds::by(far));
            (came.freed, came.not_driven)
        }
        (Some(before), None) => (sim::cut_free(&before, &standing(&map), map.nx, map.cell), Vec::new()),
        (None, _) => (Vec::new(), Vec::new()),
    };
    let alone = not_driven.iter().map(|piece| sim::on_a_bar::not_driven(piece, &sim::OfParts::default()));
    let checks = sim::cut_free_check(&freed, built.part == Part::Plug).into_iter().chain(alone).collect();
    Preview {
        map,
        problems,
        checks,
        built,
    }
}

/// Both parts of a V-carve inlay, simulated, and how they fit together.
#[derive(Debug, Clone, PartialEq)]
pub struct FitCheck {
    pub fit: Fit,
    pub pocket: Preview,
    pub plug: Preview,
}

/// Builds and simulates the pocket and the plug of a V-carve inlay, then
/// lowers the plug into the pocket and measures the fit.
pub fn check_fit(project: &Project, step_id: &str) -> Result<FitCheck, Vec<String>> {
    // Fail early for a flat inlay, before anything is simulated.
    fit_settings(project, step_id)?;
    let pocket = preview(project, step_id, Part::Pocket)?;
    let plug = preview(project, step_id, Part::Plug)?;
    let fit = fit_of(project, step_id, &pocket, &plug)?;
    Ok(FitCheck { fit, pocket, plug })
}

/// What a V-carve inlay's fit is measured against: all of
/// [`analysis::FitSettings`] but the problems of its two files.
fn fit_settings(project: &Project, step_id: &str) -> Result<analysis::FitSettings, Vec<String>> {
    let step = project
        .steps
        .iter()
        .find(|j| j.id == step_id)
        .ok_or_else(|| vec!["This inlay no longer exists.".to_string()])?;
    let Task::Vcarve {
        engagement_depth,
        glue_gap,
        vbit_tool_id,
        tuning,
        ..
    } = &step.task
    else {
        return Err(vec![
            "A flat inlay's fit is worked out from its outlines when a part is generated.".into(),
        ]);
    };
    // How high a V-bit's tip flat can hold a plug off at a sharp corner: the
    // pocket's corner is rounded to the flat's radius while the plug's stays
    // sharp, and the plug has to rise by that radius over the wall's slope
    // to clear it. 0 for a pointed bit.
    let tip_rise = vbit_tool_id
        .as_deref()
        .and_then(|id| project.tools.iter().find(|t| t.id == id))
        .map_or(0.0, |bit| {
            let (half_angle, tip_radius) = vbit_shape(bit);
            tip_radius / half_angle.tan()
        });
    Ok(analysis::FitSettings {
        engagement: *engagement_depth,
        pocket_depth: engagement_depth + glue_gap,
        trim_depth: tuning.trim_depth,
        tip_rise,
        problems: 0,
    })
}

/// Lowers an already simulated plug into an already simulated pocket of the
/// same V-carve inlay and measures the fit.
pub fn fit_of(
    project: &Project,
    step_id: &str,
    pocket: &Preview,
    plug: &Preview,
) -> Result<Fit, Vec<String>> {
    progress::report(Stage::Fit, 0, 0);
    let settings = analysis::FitSettings {
        problems: pocket.problems.len() + plug.problems.len(),
        ..fit_settings(project, step_id)?
    };
    let frame = plug.built.frame.ok_or_else(|| {
        vec!["Internal error: the plug has no position on the stock.".to_string()]
    })?;
    // A plug cut out of a larger board is only what lies inside the cut: the
    // rest of that board is not there when the plug goes in.
    // A pocket cut into a surface below the stock's is measured from that
    // surface, as one at the stock's surface is.
    let start = project
        .steps
        .iter()
        .find(|j| j.id == step_id)
        .map_or(0.0, |j| j.task.inlay_start());
    let raised;
    let pocket_map = if start > 0.0 {
        let mut map = pocket.map.clone();
        for z in &mut map.z {
            *z += start as f32;
        }
        raised = map;
        &raised
    } else {
        &pocket.map
    };
    let masked;
    let plug_map = match plug.built.piece {
        Some([x0, y0, x1, y1]) => {
            let mut map = plug.map.clone();
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if x < x0 || x > x1 || y < y0 || y > y1 {
                        map.z[iy * map.nx + ix] = f32::NAN;
                    }
                }
            }
            masked = map;
            &masked
        }
        None => &plug.map,
    };
    analysis::fit(pocket_map, plug_map, frame, &settings)
        .ok_or_else(|| vec!["The plug does not lie over the stock at all.".to_string()])
}

pub(super) fn num(v: f64) -> String {
    let s = format!("{:.3}", (v * 1000.0).round() / 1000.0);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The name of every file the project makes, wherever it is made (an
/// operation's own file, the Files tab, an agent's export): the project's
/// name, the place in the list of the first entry the file cuts, from 1, so
/// that the machine's file list shows the files in the order they are cut,
/// and `what` the file cuts, in words.
pub(crate) fn project_file_name(project: &Project, first: usize, what: &str) -> String {
    let called = format!("{} {:02} {what}", project.name, first + 1);
    format!("{}.{}", file_stem(&called), carvera::FILE_EXTENSION)
}

/// What one entry's file cuts, in words, for [`project_file_name`]: an
/// operation by its name; an inlay's file also says which part it is, and
/// so does the second file of any other step.
pub(crate) fn cut_label(step: &Step, part: Part) -> String {
    if step.task.is_inlay() || part == Part::Plug {
        format!("{} {}", step.name, part_name(part, &step.task))
    } else {
        step.name.clone()
    }
}

/// Where a file cut from the stock begins in the list and what it cuts, for
/// [`project_file_name`], from the ids of the entries it cuts in their order:
/// one entry is named after itself, so its file has the name it has in its
/// own panel; a whole stretch between two steps done by hand is "stock"; a
/// few of a stretch are named after the first of them.
pub(crate) fn stock_file_label(
    project: &Project,
    step_ids: &[&str],
    whole: bool,
) -> (usize, String) {
    let first = step_ids.first().map_or(0, |id| place_of(project, id));
    let one = || {
        project
            .steps
            .get(first)
            .map_or_else(|| "stock".to_string(), |step| cut_label(step, Part::Pocket))
    };
    let what = match step_ids.len() {
        0 | 1 => one(),
        _ if whole => "stock".to_string(),
        n => format!("{} and {} more", one(), n - 1),
    };
    (first, what)
}

/// The place of an entry in the project's list, from 0.
pub(crate) fn place_of(project: &Project, step_id: &str) -> usize {
    project
        .steps
        .iter()
        .position(|step| step.id == step_id)
        .unwrap_or(0)
}

/// Letters, digits, dashes and underscores only, so the name is safe on the
/// machine's SD card and in its file list.
pub(super) fn file_stem(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "inlay".into()
    } else {
        out
    }
}
