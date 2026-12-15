use super::*;

/// An area cleared by end mills from one depth to another.
pub(super) struct Level<'r> {
    pub(super) area: &'r [Region],
    /// The part of `area` whose edges are walls; the rest is waste. See
    /// [`Context::clear_in_order`].
    pub(super) matters: Option<&'r [Region]>,
    /// What a tool in the spindle already cut of it by other means.
    pub(super) already: Vec<Region>,
    /// How deep it starts, where the material above is gone already, mm.
    pub(super) start: f64,
    /// How deep its floor is, mm.
    pub(super) depth: f64,
    /// Where the walls are to be finished, for a pocket that clears only
    /// what is left: near the material left, where this step roughs. Elsewhere an
    /// earlier step finished them. None for all of them.
    pub(super) finish_near: Option<Vec<Region>>,
}

/// The levels as the end mills clear them, with `finisher` to finish the
/// walls, `allowance` short of them.
///
/// A level that lies inside another, starting on its floor, is not roughed
/// where that one leaves material on its wall for the finisher: that material stands
/// above the level's start until the finisher, which comes after all the
/// roughing, takes it, and a tool going down into the level there would go
/// down through it. One level is cleared as it always was.
pub(super) fn clearings<'r>(levels: Vec<Level<'r>>, finisher: Option<&Tool>, allowance: f64) -> Vec<Clearing<'r>> {
    let mut levels: Vec<Clearing> = levels
        .into_iter()
        .map(|level| Clearing::of(level, finisher, allowance))
        .collect();
    for i in 1..levels.len() {
        let start = levels[i].start;
        let left: Vec<Region> = levels[..i]
            .iter()
            .filter(|round| round.depth >= start - 1e-9)
            .flat_map(|round| round.wanted.iter().flat_map(|w| difference(w, &round.area)))
            .collect();
        if left.is_empty() {
            continue;
        }
        let area = levels[i]
            .area
            .iter()
            .flat_map(|r| difference(r, &left))
            .collect();
        levels[i].area = area;
    }
    levels
}

/// A level as the end mills clear it, and what they have cleared of it.
pub(super) struct Clearing<'r> {
    /// The level's area.
    pub(super) wanted: Vec<Region>,
    /// What the end mills clear: the level's area, short of the walls by
    /// what is left for the finishing pass.
    pub(super) area: Vec<Region>,
    pub(super) matters: Option<&'r [Region]>,
    /// What of the area is no wall.
    pub(super) waste: Vec<Region>,
    /// Where the finishing tool's centre goes round the area.
    pub(super) tracks: Vec<Region>,
    /// Those of the tracks that follow a wall, whole rings.
    pub(super) walls: Vec<Region>,
    /// And stretches of them, as open lines, where only those are finished.
    pub(super) pieces: Vec<Vec<Point>>,
    pub(super) seeded: bool,
    pub(super) cleared: Vec<Region>,
    pub(super) start: f64,
    pub(super) depth: f64,
}

impl<'r> Clearing<'r> {
    pub(super) fn of(level: Level<'r>, finisher: Option<&Tool>, allowance: f64) -> Clearing<'r> {
        let wanted = level.area;
        let matters = level.matters;
        let waste: Vec<Region> = matters.map_or(Vec::new(), |matters| {
            wanted.iter().flat_map(|r| difference(r, matters)).collect()
        });
        let tracks = finisher.map_or(Vec::new(), |tool| offset(wanted, -tool.diameter / 2.0));
        // The tracks that follow a wall: not those that only go round the waste.
        let walls: Vec<Region> = match matters {
            Some(matters) => {
                let within = offset(matters, -WALL_INSET);
                tracks
                    .iter()
                    .flat_map(|track| track.rings())
                    .filter(|ring| {
                        ring.iter()
                            .any(|q| within.iter().any(|region| region.contains(*q)))
                    })
                    .map(|ring| Region::new(ring.clone()))
                    .collect()
            }
            None => tracks.clone(),
        };
        // Only near the material left, where that is said.
        let (walls, pieces) = match &level.finish_near {
            Some(near) => tracks_within(&walls, near),
            None => (walls, Vec::new()),
        };
        let area = match finisher {
            Some(tool) if !tracks.is_empty() => {
                let radius = tool.diameter / 2.0;
                // Everything is cleared short of the walls by the allowance.
                // Where the tool only just fits, that would leave it out
                // altogether: those parts are cleared as they are. The margin
                // keeps the corners, which the tool rounds, from counting.
                let margin = allowance / 2.0 + 0.02;
                let reached = offset(
                    &offset(wanted, -(radius + allowance)),
                    radius + allowance + margin,
                );
                let tight: Vec<Region> = wanted
                    .iter()
                    .flat_map(|r| difference(r, &reached))
                    .collect();
                let mut rough = offset(wanted, -allowance);
                rough.extend(tight);
                // No wall at the edge of the waste, so nothing to leave on it.
                rough.extend(waste.iter().cloned());
                union(&rough)
            }
            _ => wanted.to_vec(),
        };
        Clearing {
            wanted: wanted.to_vec(),
            area,
            matters,
            waste,
            tracks,
            walls,
            pieces,
            seeded: !level.already.is_empty(),
            cleared: level.already,
            start: level.start,
            depth: level.depth,
        }
    }
}

/// How far beyond the reach of the widest tool from the material left a pocket
/// that clears only what is left still finishes its walls, mm.
pub(super) const FINISH_NEAR_MARGIN: f64 = 0.5;

/// How far inside the part of an area that matters a track has to come to
/// count as following one of its walls, mm.
pub(super) const WALL_INSET: f64 = 0.05;

/// What a file says of the helix asked for where the tool did not go down
/// round one: nothing where it did everywhere, or where none was asked for.
pub fn helix_notes(h: Helices) -> Vec<String> {
    let mut notes = Vec::new();
    if h.unsloped > 0 {
        notes.push(
            "The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."
                .to_string(),
        );
    }
    let places = h.fitted + h.ramped + h.plunged;
    let missed = h.ramped + h.plunged;
    if missed > 0 {
        let lead = if places == 1 {
            "The helix did not fit where the tool goes down".to_string()
        } else if missed == places {
            format!("The helix did not fit in any of the {places} places the tool goes down")
        } else {
            format!("The helix did not fit in {missed} of {places} places the tool goes down")
        };
        let how = match (h.ramped, h.plunged) {
            (_, 0) => "it ramps along its path there".to_string(),
            (0, _) => "it plunges straight down there".to_string(),
            (ramped, plunged) => format!(
                "it ramps along its path in {ramped} of them and plunges straight down in {plunged}"
            ),
        };
        notes.push(format!("{lead}: {how}."));
    }
    notes
}

pub(super) fn clear_params(tool: &Tool, cutting: &CuttingSettings, depth: f64, ramp: f64) -> ClearParams {
    ClearParams {
        ramp,
        tool_diameter: tool.diameter,
        depth,
        start: 0.0,
        stepover: cutting.stepover,
        stepdown: cutting.stepdown,
        feed: cutting.feed,
        plunge: cutting.plunge,
        helix: false,
    }
}

/// A clearing tool that removes less than this share of the floor is hardly
/// worth its tool change when a V-bit finishes the floor anyway.
const SMALL_SHARE: f64 = 0.01;

impl<'a> Context<'a> {
    /// Looks up and checks every clearing end mill of the step, in the order
    /// given. `None` when any of them cannot be used.
    pub(super) fn end_mills(&mut self, ids: &[String]) -> Option<Vec<(&'a Tool, CuttingSettings)>> {
        let found: Vec<_> = ids
            .iter()
            .map(|id| self.tool(Some(id), ToolKind::FlatEnd, "an end mill"))
            .collect();
        found.into_iter().collect()
    }

    /// Clears `area` to the step's depth with the end mills in the order
    /// given: each cuts only what those before it left. A tool that fits
    /// nowhere, or finds nothing left, is not loaded at all, with a warning.
    /// Tools are numbered from `number` on, which is advanced. Returns the
    /// area cut and the tools used.
    ///
    /// `matters` is the part of `area` whose edges are walls. The rest is
    /// waste the tools run out over, as round a plug's blank: its edge is not
    /// followed for its own sake, neither by a smaller tool after the material a
    /// larger one left in its corners nor by the pass that finishes the walls.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn clear_in_order(
        &mut self,
        path: &mut PathBuilder,
        area: &[Region],
        matters: Option<&[Region]>,
        end_mills: &[(&Tool, CuttingSettings)],
        number: &mut u32,
        what: &str,
        vbit_follows: bool,
    ) -> (Vec<Region>, Vec<ProgramTool>) {
        self.clear_after(
            path,
            area,
            matters,
            end_mills,
            number,
            what,
            vbit_follows,
            Vec::new(),
        )
    }

    /// As [`Self::clear_in_order`], after a tool that is in the spindle
    /// already has cut `already` of the area by other means.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn clear_after(
        &mut self,
        path: &mut PathBuilder,
        area: &[Region],
        matters: Option<&[Region]>,
        end_mills: &[(&Tool, CuttingSettings)],
        number: &mut u32,
        what: &str,
        vbit_follows: bool,
        already: Vec<Region>,
    ) -> (Vec<Region>, Vec<ProgramTool>) {
        // One level, from the step's start to its depth.
        let level = Level {
            area,
            matters,
            already,
            start: self.start,
            depth: self.depth,
            finish_near: None,
        };
        let (mut cleared, tools) =
            self.clear_levels(path, vec![level], end_mills, number, what, vbit_follows);
        (cleared.pop().unwrap_or_default(), tools)
    }

    /// Clears each of `levels` from its start to its depth with the end
    /// mills in the order given: each tool is loaded once and clears every
    /// level in turn, the levels in the order given, and cuts only what the
    /// tools before it left of each. The smallest then finishes the walls,
    /// level by level. A tool that fits nowhere, or finds nothing left, in
    /// any level is not loaded at all, with a warning. Tools are numbered from
    /// `number` on, which is advanced. Returns the area cut of each level,
    /// in their order, and the tools used.
    ///
    /// A level that lies inside another starts on that one's floor: it is to
    /// come after it, so that every tool finds the material above it gone where
    /// it goes down, as far as that tool or one before it reached in the
    /// level round it.
    pub(super) fn clear_levels(
        &mut self,
        path: &mut PathBuilder,
        levels: Vec<Level>,
        end_mills: &[(&Tool, CuttingSettings)],
        number: &mut u32,
        what: &str,
        vbit_follows: bool,
    ) -> (Vec<Vec<Region>>, Vec<ProgramTool>) {
        let setup = self.setup();
        let ramp = self.ramp_slope();
        let counted = path.helices();
        // The smallest end mill reaches every wall the others do, so it is
        // the one that finishes them. A V-bit that follows cuts the walls itself.
        let finisher = end_mills
            .iter()
            .min_by(|a, b| a.0.diameter.total_cmp(&b.0.diameter))
            .filter(|_| !vbit_follows && setup.finish_allowance > 0.0);
        let mut levels = clearings(levels, finisher.map(|f| f.0), setup.finish_allowance);
        let whole: f64 = levels.iter().map(|l| total_area(&l.area)).sum();
        // After a tool that cut by other means, one that finds nothing left
        // is no mistake in the order of the list.
        let seeded = levels.iter().any(|l| l.seeded);
        let mut tools: Vec<ProgramTool> = Vec::new();
        // The id of the tool in the spindle.
        let mut loaded: Option<&str> = None;
        for (tool, cutting) in end_mills {
            let fits = levels
                .iter()
                .any(|l| !offset(&l.area, -tool.diameter / 2.0).is_empty());
            // Where it goes in each level.
            let where_to: Vec<Vec<Region>> = levels
                .iter()
                .map(|l| {
                    // What a tool before left in the waste is not gone back for.
                    if l.cleared.is_empty() || l.waste.is_empty() {
                        centres(&l.area, &l.cleared, tool.diameter)
                    } else {
                        let mut gone = l.cleared.clone();
                        gone.extend(l.waste.iter().cloned());
                        centres(&l.area, &union(&gone), tool.diameter)
                    }
                })
                .collect();
            if where_to.iter().all(Vec::is_empty) {
                if levels.iter().all(|l| l.area.is_empty()) || (seeded && fits) {
                    continue;
                }
                self.warnings.push(if !fits {
                    format!(
                        "\"{}\" ({} mm) is too wide to fit anywhere in {what}, so it is not used.",
                        tool.name,
                        num(tool.diameter)
                    )
                } else {
                    format!(
                        "\"{}\" finds nothing left to cut in {what} after the tools before it, so it is not used. Put larger tools first.",
                        tool.name
                    )
                });
                continue;
            }
            path.start_tool(*number, cutting.rpm);
            loaded = Some(&tool.id);
            let after = levels.iter().any(|l| !l.cleared.is_empty());
            let mut fresh: Vec<f64> = Vec::new();
            for (level, where_to) in levels.iter_mut().zip(&where_to) {
                if where_to.is_empty() {
                    continue;
                }
                let params = ClearParams {
                    start: level.start,
                    helix: setup.helix,
                    ..clear_params(tool, cutting, level.depth, ramp)
                };
                let swept = match self.pattern {
                    Pattern::Offset => clear_centres(path, where_to, &params),
                    Pattern::Raster => raster_centres(path, where_to, &params, true, self.direction),
                };
                fresh.push(
                    swept
                        .iter()
                        .flat_map(|r| difference(r, &level.cleared))
                        .map(|r| r.area())
                        .sum(),
                );
                level.cleared.extend(swept);
                level.cleared = union(&level.cleared);
            }
            let fresh: f64 = fresh.iter().sum();
            if vbit_follows && after && fresh < SMALL_SHARE * whole {
                self.notes.push(format!(
                    "\"{}\" removes only {} mm² of {what}. The V-bit could do that without the extra tool change.",
                    tool.name,
                    num((fresh * 10.0).round() / 10.0)
                ));
            }
            tools.push(ProgramTool {
                number: *number,
                tool: (*tool).clone(),
            });
            *number += 1;
        }
        if let Some((tool, cutting)) = finisher {
            for level in levels.iter_mut().filter(|l| !l.walls.is_empty() || !l.pieces.is_empty()) {
                // It keeps its number if it has been in the spindle before.
                if loaded != Some(tool.id.as_str()) {
                    let known = tools
                        .iter()
                        .find(|t| t.tool.same_bit(tool))
                        .map(|t| t.number);
                    let its = known.unwrap_or(*number);
                    if known.is_none() {
                        tools.push(ProgramTool {
                            number: its,
                            tool: (*tool).clone(),
                        });
                        *number += 1;
                    }
                    path.start_tool(its, cutting.rpm);
                    loaded = Some(&tool.id);
                }
                let params = ClearParams {
                    start: level.start,
                    ..clear_params(tool, cutting, level.depth, ramp)
                };
                let whole = (!level.walls.is_empty())
                    .then(|| finish_walls(path, &level.walls, &level.wanted, &params, setup.finish_allowance))
                    .flatten();
                let pieces = finish_wall_pieces(path, &level.pieces, &params, setup.finish_allowance);
                if let Some(step) = whole.or(pieces) {
                    let note = held_finish(tool, setup.finish_allowance, step);
                    if !self.notes.contains(&note) {
                        self.notes.push(note);
                    }
                }
                // What it went over, which in the waste it did not.
                let swept = offset(&level.tracks, tool.diameter / 2.0);
                match level.matters {
                    Some(matters) => level
                        .cleared
                        .extend(swept.iter().flat_map(|r| intersection(r, matters))),
                    None => level.cleared.extend(swept),
                }
                level.cleared = union(&level.cleared);
            }
        }
        self.helices.add(path.helices().since(counted));
        (levels.into_iter().map(|l| l.cleared).collect(), tools)
    }
}
