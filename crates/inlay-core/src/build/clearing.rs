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
