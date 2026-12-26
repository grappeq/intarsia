use super::*;

/// Whether a pocket or a contour is built on the stock as it stands when the
/// list gets to it, though it does not clear only what is left: one tied to
/// the model with a start typed for a shape or a level it cuts, or one with
/// an end mill whose cutting edges are shorter than the deepest it cuts. It
/// hangs on every step above it; every other step is built by itself.
///
/// Not a pocket that clears down to the part, which is measured from the
/// surface, nor a contour cut with a V-bit, which is measured by its cone.
/// One down to the part that clears only what is left is built on the stock
/// for that alone.
/// A contour cut with a ball end mill is held to its flutes as one with an
/// end mill is. A thread stands on the stock, which it asks whether its
/// holes are there, unless the step says they are. Finishing to the model
/// always does: how much material earlier steps left over its path is
/// measured on it.
pub fn stands_on_the_stock(project: &Project, step: &Step) -> bool {
    let through = project.base.thickness + Setup::of(project, step).through_cut;
    let (depth, tool_ids): (f64, &[String]) = match &step.task {
        Task::Pocket { depth, clearing_tool_ids, .. } => (*depth, clearing_tool_ids),
        Task::Contour { depth, tool_id, .. } => (depth.unwrap_or(through), tool_id.as_slice()),
        // A thread looks for its holes in the stock, but where the step
        // says they are there.
        Task::Thread { holes_there, .. } => return !holes_there,
        Task::Finish(_) => return true,
        _ => return false,
    };
    let contour = matches!(step.task, Task::Contour { .. });
    let kinds: &[ToolKind] = if contour {
        &[ToolKind::FlatEnd, ToolKind::BallEnd]
    } else {
        &[ToolKind::FlatEnd]
    };
    let tools: Vec<&Tool> = tool_ids
        .iter()
        .filter_map(|id| project.tools.iter().find(|t| &t.id == id && kinds.contains(&t.kind)))
        .collect();
    let short = |tool: &Tool, depth: f64| tool.flute_length.is_some_and(|flutes| depth > flutes);
    let Some(tie) = &step.from_model else {
        return tools.iter().any(|tool| short(tool, depth));
    };
    if tie.to_model.is_some() || (contour && tools.is_empty()) {
        return false;
    }
    if step.region_ids.iter().any(|id| tie.starts.contains_key(id)) {
        return true;
    }
    let Ok(cuts) = crate::heights::shape_cuts(project, step) else {
        return false;
    };
    let level_start = |shape: u32, key: &String| tie.level_ends(shape, key).start.is_some();
    if cuts.iter().any(|cut| cut.levels.iter().any(|level| level_start(cut.shape, &level.key))) {
        return true;
    }
    // No band is worked out where none can be too deep.
    let through_cut = Setup::of(project, step).through_cut;
    let deepest = cuts
        .iter()
        .filter(|cut| cut.nothing_to_cut.is_none())
        .map(|cut| cut.depth.unwrap_or(through))
        .fold(0.0, f64::max);
    if !tools.iter().any(|tool| short(tool, deepest)) {
        return false;
    }
    let Ok((bands, _)) = tied_bands(project, step, &cuts, through_cut) else {
        return false;
    };
    // A contour's one end mill cuts every band.
    if contour {
        return tools.iter().any(|tool| bands.iter().any(|band| short(tool, band.depth)));
    }
    tools
        .iter()
        .any(|tool| deepest_of(&bands, &bands_of(&bands, tool)).is_some_and(|depth| short(tool, depth)))
}

/// How far beside a band the wood counts for how deep a bit reaches into it,
/// mm, or two cells of the stock's grid where those are wider.
pub(super) const BESIDE_A_BAND: f64 = 0.5;

/// What stands above this over a depth, mm, stands above it: less is what
/// the stock's heights are rounded by.
const REACH_SLACK: f64 = 0.001;

/// The bands of a pocket as its end mills clear them one after another, on the
/// stock as it stands before it: worked out once for all that is asked of it.
pub(super) struct Reach<'a> {
    bands: &'a [Band],
    tools: &'a [&'a Tool],
    /// The stock before the pocket, with the floors of the bands.
    standing: Standing<'a>,
    turns: Vec<Turn>,
}

/// One time an end mill clears a band: to rough it, or to finish its walls.
struct Turn {
    /// The end mill, by its place among the tools, and the band, by its own.
    at: usize,
    band: usize,
    /// What it is to clear of the band: short of the walls by what is left
    /// on them for the finishing pass, where it roughs.
    area: Vec<Region>,
    /// What it really clears of that, down to the band's floor: not the
    /// corners it does not get into.
    reached: Vec<Region>,
}

/// The stock before a step, and the floors the step itself cuts it down to one
/// after another: what stands anywhere at any time while it cuts.
struct Standing<'a> {
    stock: Tops<'a>,
    /// How deep each floor lies, mm.
    floors: Vec<f64>,
    /// The floors by their places, the deepest first.
    deepest_first: Vec<usize>,
}

/// Wood that an end mill finds somewhere, of one floor that the step itself
/// has cut it to by then: how deep the highest of it stands before the step,
/// and the floor the step cut it to, None where it has not.
struct Piece {
    stands: f64,
    own: Option<usize>,
}

impl<'a> Standing<'a> {
    fn of(stock: &'a HeightMap, floors: Vec<f64>) -> Standing<'a> {
        let mut deepest_first: Vec<usize> = (0..floors.len()).collect();
        deepest_first.sort_by(|&a, &b| floors[b].total_cmp(&floors[a]));
        Standing { stock: Tops::of(stock), floors, deepest_first }
    }

    /// How deep the highest wood stands over `area`, mm below the surface,
    /// less than 0 where it stands above it: on the stock, less what the
    /// step itself has `cleared` by then, the cells of each floor. With
    /// the pieces of that wood. 0 where the area holds no cell.
    fn wood_over(&self, area: &Cells, cleared: &[Cells]) -> (f64, Vec<Piece>) {
        let mut pieces = Vec::new();
        let mut left = area.clone();
        for &floor in &self.deepest_first {
            if left.is_empty() {
                break;
            }
            if cleared[floor].is_empty() {
                continue;
            }
            let its = left.both(&cleared[floor]);
            if let Some(top) = self.stock.highest(&its) {
                pieces.push(Piece { stands: -top, own: Some(floor) });
                left = left.without(&cleared[floor]);
            }
        }
        if let Some(top) = self.stock.highest(&left) {
            pieces.push(Piece { stands: -top, own: None });
        }
        let from = pieces
            .iter()
            .map(|piece| piece.own.map_or(piece.stands, |own| piece.stands.max(self.floors[own])))
            .reduce(f64::min)
            .unwrap_or(0.0);
        ((from * 1000.0).round() / 1000.0, pieces)
    }

    /// Where in `area` the wood stands from `from`, mm below the surface, as
    /// the middle of the first such run of cells. None where all of it stands
    /// so high, or none.
    fn only_near(&self, area: &Cells, cleared: &[Cells], from: f64) -> Option<Point> {
        let map = self.stock.map;
        let (mut near, mut lower) = (None, false);
        let mut left = area.clone();
        let layers = self.deepest_first.iter().map(|&floor| Some(floor)).chain([None]);
        for layer in layers {
            let its = layer.map_or_else(|| left.clone(), |floor| left.both(&cleared[floor]));
            let floor = layer.map_or(f64::NEG_INFINITY, |floor| self.floors[floor]);
            for (iy, first, end) in its.spans() {
                let high = |ix: &usize| floor.max(-map.at(*ix, iy) as f64) <= from + REACH_SLACK;
                let run = (first..end).find(high).map(|a| (a, (a..end).take_while(high).count()));
                lower |= run.is_none_or(|(_, long)| long < end - first);
                if let (None, Some((a, long))) = (near, run) {
                    near = Some(map.centre(a + long / 2, iy));
                }
            }
            if let Some(floor) = layer {
                left = left.without(&cleared[floor]);
            }
        }
        near.filter(|_| lower)
    }

    /// What of those pieces is counted on being gone, by a bit that needs
    /// it gone down to `needed`: how deep each stands before the step, with
    /// the floor the step cut it to, where it stands lower than both that
    /// floor and the surface.
    fn taken_before<'p>(&'p self, pieces: &'p [Piece]) -> impl Iterator<Item = (f64, Option<f64>)> + 'p {
        pieces
            .iter()
            .map(|piece| (piece.stands, piece.own.map(|own| self.floors[own])))
            .filter(|(stands, own)| *stands > own.unwrap_or(0.0) + REACH_SLACK)
    }
}

/// What of `area` is cut down to the floor `own`, mm, by what `cuts` cut, and no
/// deeper, or where it is None, not at all. Each of them with its floor.
fn cleared_to<'r>(area: &[Region], own: Option<f64>, cuts: impl Iterator<Item = (f64, &'r [Region])>) -> Vec<Region> {
    let (mut its, mut deeper): (Vec<Region>, Vec<Region>) = (Vec::new(), Vec::new());
    for (floor, over) in cuts {
        match own {
            Some(own) if floor == own => its.extend(over.iter().cloned()),
            Some(own) if floor < own => {}
            _ => deeper.extend(over.iter().cloned()),
        }
    }
    let area: Vec<Region> = match own {
        None => area.to_vec(),
        Some(_) => {
            let its = union(&its);
            area.iter().flat_map(|r| intersection(r, &its)).collect()
        }
    };
    if deeper.is_empty() {
        return area;
    }
    let deeper = union(&deeper);
    let left: Vec<Region> = area.iter().flat_map(|r| difference(r, &deeper)).collect();
    open(&left, SLIVER_WIDTH / 2.0).into_iter().filter(|r| r.area() > SLIVER_AREA).collect()
}

impl<'a> Reach<'a> {
    pub(super) fn of(stock: &'a HeightMap, bands: &'a [Band], tools: &'a [&'a Tool], allowance: f64) -> Reach<'a> {
        let standing = Standing::of(stock, bands.iter().map(|band| band.depth).collect());
        Reach { bands, tools, standing, turns: turns_of(bands, tools, allowance) }
    }

    /// Tells `look` of every turn in its order, with the cells of each band
    /// that the turns before it have cleared.
    fn walk(&self, mut look: impl FnMut(usize, &Turn, &[Cells])) {
        let map = self.standing.stock.map;
        let mut cleared = vec![Cells::none(map); self.bands.len()];
        for (k, turn) in self.turns.iter().enumerate() {
            look(k, turn, &cleared);
            // Hairlines between two outlines that run along each other are
            // no wood left standing.
            let wide = offset(&turn.reached, SLIVER_WIDTH / 2.0);
            cleared[turn.band] = cleared[turn.band].either(&Cells::of(map, &wide));
        }
    }

    /// Whether end mill `at`, whose cutting edges may be shorter than a band is
    /// deep, reaches the floor of each of the bands at `its`: the wood over the
    /// band and beside it stands no higher above its floor than the edges are
    /// long, and where its shank is wider than it cuts, none within the shank's
    /// reach higher than the shank begins. The wood as it stands each time the
    /// bit gets to the band ([`turns_of`]).
    ///
    /// Returns what of that the steps above took away, where it would not reach
    /// without; or why it does not reach, of the band it lacks the most for. Of
    /// a pocket that clears only what is left, `rest`, they took what of its own
    /// bands it finds cut down to the floor.
    pub(super) fn reaches(&self, its: &[usize], at: usize, rest: bool) -> Result<Vec<Counted>, String> {
        let (tool, stock) = (self.tools[at], self.standing.stock.map);
        let Some(flutes) = tool.flute_length else {
            return Ok(Vec::new());
        };
        // How long the bit is there, and how far beside a band it counts.
        let mut lengths = vec![(flutes, BESIDE_A_BAND.max(2.0 * stock.cell))];
        if let Some(shank) = sim::Shank::of(tool) {
            lengths.push((shank.from, (shank.diameter - tool.diameter) / 2.0));
        }
        // Each look, by its band, its turn and its length: how deep the wood
        // stands there, and what is counted on being gone.
        let mut looks: Vec<(usize, f64, f64, Vec<Counted>)> = Vec::new();
        // What is gone already of the bands before one, of a pocket that
        // clears only what is left.
        let mut gone: Vec<Option<Vec<Region>>> = vec![None; self.bands.len()];
        self.walk(|k, turn, cleared| {
            let (i, depth) = (turn.band, self.bands[turn.band].depth);
            if turn.at != at || !its.contains(&i) {
                return;
            }
            for &(length, beside) in lengths.iter().filter(|(length, _)| depth > *length) {
                let round = offset(&turn.area, beside);
                let (from, pieces) = self.standing.wood_over(&Cells::of(stock, &round), cleared);
                let from = from.max(0.0);
                let mut counted = Vec::new();
                if !lacks(depth - from - length, from) {
                    for (stands, own) in self.standing.taken_before(&pieces) {
                        let before = self.turns[..k].iter().map(|t| (self.bands[t.band].depth, &t.reached[..]));
                        let over = cleared_to(&round, own, before);
                        if !over.is_empty() {
                            counted.push(Counted { over, gone: stands, needed: depth - length });
                        }
                    }
                    if rest {
                        for (band, gone) in self.bands[..i].iter().zip(&mut gone) {
                            let gone = gone.get_or_insert_with(|| {
                                crate::ops::rest::left_over(stock, &band.regions, band.depth).gone
                            });
                            let over: Vec<Region> = round.iter().flat_map(|r| intersection(r, gone)).collect();
                            if !over.is_empty() {
                                counted.push(Counted { over, gone: band.depth, needed: depth - length });
                            }
                        }
                    }
                }
                looks.push((i, length, from, counted));
            }
        });
        // Band by band, as they are said.
        looks.sort_by_key(|look| look.0);
        let mut worst: Option<(f64, f64, f64, f64)> = None;
        let mut all = Vec::new();
        for (i, length, from, counted) in looks {
            let depth = self.bands[i].depth;
            let short = depth - from - length;
            if lacks(short, from) && worst.is_none_or(|w| short > w.0) {
                worst = Some((short, depth, from + length, from));
            }
            all.extend(counted);
        }
        match worst {
            None => Ok(all),
            Some((_, depth, reach, from)) => Err(reaches_only(tool, depth, reach, from)),
        }
    }
}

/// Why `tool` is too short for a cut `depth` mm deep: the wood beside it stands
/// from `from`, so that it reaches only to `reach`.
pub(super) fn reaches_only(tool: &Tool, depth: f64, reach: f64, from: f64) -> String {
    format!(
        "The cut goes {} mm deep, but \"{}\" reaches only {} mm there: the material beside it stands from {} mm.",
        num(depth),
        tool.name,
        num(reach),
        num(from)
    )
}

/// A contour's end mill as it goes along its ways lap by lap, on the stock as
/// it stands before the step: what stands beside it and ahead of it on each lap.
///
/// Made of what the path really does ([`Laps`]): the laps down short of the
/// wall, the pass that takes what was left on it, down its whole height at
/// once where that is light, the laps below the tabs' tops between the tabs, and the
/// laps along open lines.
pub(super) struct Along<'a> {
    bands: &'a [Band],
    /// The stock before the contour, with every depth its laps end at.
    standing: Standing<'a>,
    /// Half as wide as the end mill cuts, mm.
    radius: f64,
    /// The ways the tool's centre takes, as open lines.
    ways: Vec<Vec<Vec<Point>>>,
    laps: Vec<Lap>,
}

/// The tool's centre taken once along a way: one lap, or the last of several
/// on which nothing else stands.
struct Lap {
    /// The band it is of, and its way, by their places.
    band: usize,
    way: usize,
    /// The floor it cuts down to, by its place.
    floor: usize,
    /// What stands beside it is looked at. Of the laps between the first along a
    /// way and the last, nothing stands more above the tip than on those.
    looked: bool,
}

impl<'a> Along<'a> {
    pub(super) fn of(stock: &'a HeightMap, bands: &'a [Band], taken: &[(usize, Laps)], radius: f64) -> Along<'a> {
        let (mut floors, mut ways, mut laps): (Vec<f64>, Vec<Vec<Vec<Point>>>, Vec<Lap>) = Default::default();
        for (band, its) in taken {
            let z = |lap: usize| its.from + (its.to - its.from) * lap as f64 / its.laps as f64;
            let between = |first: usize, last: usize| {
                let mut some = Vec::new();
                if first <= last {
                    some.push((z(first), true));
                }
                if first + 1 < last {
                    some.push((z(last - 1), false));
                }
                if first < last {
                    some.push((z(last), true));
                }
                some
            };
            // The laps that go all the way round, over the tabs' tops.
            let round = if its.over.is_empty() {
                its.laps
            } else {
                (1..=its.laps).take_while(|&lap| z(lap) <= its.tab_top + 1e-9).count()
            };
            let mut go = |way: &Vec<Vec<Point>>, to: Vec<(f64, bool)>| {
                ways.push(way.clone());
                for (to, looked) in to {
                    let known = floors.iter().position(|floor| (floor - to).abs() < 1e-6);
                    let floor = known.unwrap_or_else(|| {
                        floors.push(to);
                        floors.len() - 1
                    });
                    laps.push(Lap { band: *band, way: ways.len() - 1, floor, looked });
                }
            };
            if round > 0 {
                go(&its.along.iter().chain(&its.over).cloned().collect(), between(1, round));
            }
            if round < its.laps {
                // The first below the tabs' tops meets the tabs as high as
                // the lap before left them, and takes them down to their tops.
                go(&its.along, between(round + 1, round + 1));
                if its.tab_top > its.from.max(z(round)) + 1e-9 {
                    go(&its.over, vec![(its.tab_top, true)]);
                }
                go(&its.along, between(round + 2, its.laps));
            }
        }
        Along { bands, standing: Standing::of(stock, floors), radius, ways, laps }
    }

    /// Tells `look` of every lap that is looked at, in their order, with its
    /// place among them all and the cells of each floor that the laps before it
    /// have cleared.
    fn walk(&self, mut look: impl FnMut(usize, &Lap, &[Cells])) {
        let map = self.standing.stock.map;
        let mut cleared = vec![Cells::none(map); self.standing.floors.len()];
        let mut under: Option<(usize, Cells)> = None;
        for (k, lap) in self.laps.iter().enumerate() {
            if lap.looked {
                look(k, lap, &cleared);
            }
            let its = match under.take() {
                Some((way, its)) if way == lap.way => its,
                _ => Cells::along(map, &self.ways[lap.way], self.radius),
            };
            cleared[lap.floor] = cleared[lap.floor].either(&its);
            under = Some((lap.way, its));
        }
    }

    /// What the laps before lap `k` cut, each with its floor, where that is
    /// `from` or deeper. What is cut deeper than `from` a hair narrower than
    /// it is made, and what is cut down to it a hair wider, as far as the
    /// file's path may lie off the way it was made from: what is counted
    /// beside it leaves out no cell between the two. Only what comes within
    /// `reach` of `lines`.
    fn cut_before(&self, k: usize, from: f64, lines: &[Vec<Point>], reach: f64) -> Vec<(f64, Vec<Region>)> {
        let box_of = |lines: &[Vec<Point>]| {
            lines.iter().flatten().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| {
                [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
            })
        };
        let (near, apart) = (box_of(lines), reach + self.radius + 1.0);
        let comes_near = |way: usize| {
            let b = box_of(&self.ways[way]);
            b[0] <= near[2] + apart && b[2] >= near[0] - apart && b[1] <= near[3] + apart && b[3] >= near[1] - apart
        };
        let mut cuts: Vec<(f64, usize)> =
            self.laps[..k].iter().map(|lap| (self.standing.floors[lap.floor], lap.way)).collect();
        // Of a way gone along again and again, the last.
        cuts.reverse();
        let mut seen = Vec::new();
        cuts.retain(|(floor, way)| {
            let first = !seen.contains(way);
            seen.push(*way);
            first && *floor > from - REACH_SLACK && comes_near(*way)
        });
        let wide = |floor: f64| self.radius + if floor > from + REACH_SLACK { -ROUNDING_ROOM } else { ROUNDING_ROOM };
        cuts.into_iter().map(|(floor, way)| (floor, stroke(&self.ways[way], false, wide(floor)))).collect()
    }

    /// How far beside what the end mill cuts the wood counts, mm, for how
    /// deep it reaches.
    fn beside(&self) -> f64 {
        BESIDE_A_BAND.max(2.0 * self.standing.stock.map.cell)
    }

    /// Whether `tool`, the contour's end mill, whose cutting edges may be shorter
    /// than a band is deep, reaches down to where each lap ends: the wood
    /// under it and beside it, on both sides, stands no higher above its tip
    /// than the edges are long, and where its shank is wider than it cuts,
    /// none within the shank's reach higher than the shank begins.
    ///
    /// Returns what of that the steps above took away, where it would not
    /// reach without; or why it does not reach, of the lap it lacks the most
    /// on, and where, if the wood does not stand so high all along.
    pub(super) fn reaches(&self, tool: &Tool) -> Result<Vec<Counted>, String> {
        let Some(flutes) = tool.flute_length else {
            return Ok(Vec::new());
        };
        let map = self.standing.stock.map;
        let mut lengths = vec![(flutes, self.radius + self.beside())];
        if let Some(shank) = sim::Shank::of(tool) {
            // As far as the file's path may lie off the way it was made from.
            lengths.push((shank.from, (shank.diameter + ROUNDING_ROOM) / 2.0));
        }
        let mut worst: Option<(f64, String)> = None;
        let mut all: Vec<Counted> = Vec::new();
        self.walk(|k, lap, cleared| {
            let to = self.standing.floors[lap.floor];
            for &(length, aside) in lengths.iter().filter(|(length, _)| to > *length) {
                let round = Cells::along(map, &self.ways[lap.way], aside);
                // Past the stock's edge nothing stands.
                if round.is_empty() {
                    continue;
                }
                let (from, pieces) = self.standing.wood_over(&round, cleared);
                let from = from.max(0.0);
                let short = to - from - length;
                if lacks(short, from) {
                    if worst.as_ref().is_none_or(|w| short > w.0) {
                        let mut why = reaches_only(tool, self.bands[lap.band].depth, from + length, from);
                        // Of the walls the band's own laps leave standing.
                        let mut walls = round.clone();
                        let its = self.laps.iter().take(k + 1).filter(|its| its.band == lap.band);
                        let mut ways: Vec<usize> = its.map(|its| its.way).collect();
                        ways.dedup();
                        for way in ways {
                            walls = walls.without(&Cells::along(map, &self.ways[way], self.radius));
                        }
                        if let Some([x, y]) = self.standing.only_near(&walls, cleared, from) {
                            let tenth = |v: f64| num((v * 10.0).round() / 10.0);
                            why += &format!(" It stands so high near X {} Y {} mm, and lower elsewhere.", tenth(x), tenth(y));
                        }
                        worst = Some((short, why));
                    }
                    continue;
                }
                if worst.is_some() {
                    continue;
                }
                for (stands, own) in self.standing.taken_before(&pieces) {
                    let before = self.cut_before(k, own.unwrap_or(0.0), &self.ways[lap.way], aside);
                    // A hair wider: the round of it is made of straight
                    // pieces, which leave out cells right at its edge.
                    let over = cleared_to(
                        &stroke(&self.ways[lap.way], false, aside + ROUNDING_ROOM),
                        own,
                        before.iter().map(|(floor, over)| (*floor, &over[..])),
                    );
                    if over.is_empty() {
                        continue;
                    }
                    // Those of the same wood in one.
                    let needed = to - length;
                    match all.iter_mut().find(|c| (c.gone, c.needed) == (stands, needed)) {
                        Some(same) => same.over.extend(over),
                        None => all.push(Counted { over, gone: stands, needed }),
                    }
                }
            }
        });
        match worst {
            None => Ok(all),
            Some((_, why)) => Err(why),
        }
    }

    /// Of each band, how deep the wood under and beside the end mill may be
    /// taken to stand from, mm, for how far it must reach down to the band's
    /// floor: where it really stands, beside the laps that end there, and beside
    /// one that ends above the floor, as that of the wall down to the tabs' tops
    /// does, as much deeper. None of a band nothing stands beside. The wood in
    /// the way of the shank of `tool`, where that is wider than it cuts, counts
    /// as [`shank_aside`] has it.
    fn reach_from(&self, tool: &Tool) -> Vec<Option<f64>> {
        let map = self.standing.stock.map;
        let mut rounds = vec![(self.radius + self.beside(), 0.0)];
        rounds.extend(shank_aside(tool).map(|(aside, deeper)| (self.radius + aside + ROUNDING_ROOM / 2.0, deeper)));
        let mut round: Vec<Option<f64>> = vec![None; self.bands.len()];
        self.walk(|_, lap, cleared| {
            let above = self.bands[lap.band].depth - self.standing.floors[lap.floor];
            for &(aside, deeper) in &rounds {
                let beside = Cells::along(map, &self.ways[lap.way], aside);
                if beside.is_empty() {
                    continue;
                }
                let from = self.standing.wood_over(&beside, cleared).0.max(0.0) + above + deeper;
                let known = &mut round[lap.band];
                *known = Some(known.map_or(from, |known| known.min(from)));
            }
        });
        round
    }

    /// Where the laps of each band that starts below the surface run, with
    /// where it starts: what it counts on being gone above. Not where the laps
    /// of the bands before it cut down to there themselves.
    pub(super) fn above_the_starts(&self) -> Vec<(Vec<Region>, f64)> {
        let starts = self.bands.iter().enumerate().filter(|(_, band)| band.start > 0.0);
        starts
            .filter_map(|(i, band)| {
                let first = self.laps.iter().position(|lap| lap.band == i)?;
                let its = self.laps[first..].iter().take_while(|lap| lap.band == i);
                let mut ways: Vec<usize> = its.map(|lap| lap.way).collect();
                ways.dedup();
                let lines: Vec<Vec<Point>> = ways.iter().flat_map(|&way| self.ways[way].iter().cloned()).collect();
                let before = self.cut_before(first, band.start, &lines, self.radius);
                let cuts = before.iter().map(|(floor, over)| (*floor, &over[..]));
                let over = cleared_to(&stroke(&lines, false, self.radius), None, cuts);
                (!over.is_empty()).then_some((over, band.start))
            })
            .collect()
    }
}

/// Of `tool`, where its shank is wider than it cuts: how much wider on each
/// side, mm, and how much further up the shank begins than the cutting edges
/// end. Wood that far beside the tool is in the way of a cut as deep as wood
/// beside its edges that stands so much deeper would be.
fn shank_aside(tool: &Tool) -> Option<(f64, f64)> {
    let shank = sim::Shank::of(tool)?;
    Some(((shank.diameter - tool.diameter) / 2.0, shank.from - tool.flute_length?))
}

/// Whether a bit that is `short` by so much, mm, of wood that stands from
/// `from`, is too short: from the surface, to the hair, as where the stock is
/// not known.
pub(super) fn lacks(short: f64, from: f64) -> bool {
    short > if from > 0.0 { REACH_SLACK } else { 0.0 }
}

/// Each time one of `tools`, the step's end mills in their order, gets to a
/// band, in the order [`Context::clear_levels`] sends them there: each in its
/// turn roughs every band, and when all of them have, the smallest finishes
/// the walls of every band.
fn turns_of(bands: &[Band], tools: &[&Tool], allowance: f64) -> Vec<Turn> {
    let levels = bands
        .iter()
        .map(|band| Level {
            area: &band.regions,
            matters: None,
            already: Vec::new(),
            start: band.start,
            depth: band.depth,
            finish_near: None,
        })
        .collect();
    let smallest = (0..tools.len())
        .min_by(|&a, &b| tools[a].diameter.total_cmp(&tools[b].diameter))
        .filter(|_| allowance > 0.0);
    let roughed: Vec<Vec<Region>> =
        clearings(levels, smallest.map(|k| tools[k]), allowance).into_iter().map(|l| l.area).collect();
    let turn = |at: usize, band: usize, area: &Vec<Region>| Turn {
        at,
        band,
        area: area.clone(),
        reached: open(area, tools[at].diameter / 2.0),
    };
    let roughing = (0..tools.len()).flat_map(|at| roughed.iter().enumerate().map(move |(band, area)| (at, band, area)));
    let finishing = smallest.into_iter().flat_map(|at| bands.iter().enumerate().map(move |(band, b)| (at, band, &b.regions)));
    roughing
        .chain(finishing)
        .filter(|(_, _, area)| !area.is_empty())
        .map(|(at, band, area)| turn(at, band, area))
        .collect()
}

/// Says which steps above a pocket or a contour must have been run before its
/// file: those that took the wood a bit deeper than its edges are long counts
/// on being gone, and where the step [`stands_on_the_stock`], the wood above
/// where its bands start, `above`: over what, and down to how deep. Nothing
/// where the steps are not known.
pub(super) fn run_after(ctx: &mut Context, above: impl FnOnce() -> Vec<(Vec<Region>, f64)>) {
    let known = ctx.stock.and_then(|stock| stock.taken_by).is_some();
    let over = if known && stands_on_the_stock(ctx.project, ctx.step) { above() } else { Vec::new() };
    run_after_over(ctx, &over);
}

/// As [`run_after`], with the wood the file counts on gone given as it is,
/// whatever the step: over what, and down to how deep.
pub(super) fn run_after_over(ctx: &mut Context, over: &[(Vec<Region>, f64)]) {
    let Some(taken_by) = ctx.stock.and_then(|stock| stock.taken_by) else {
        return;
    };
    let mut steps: Vec<usize> = Vec::new();
    for counted in &ctx.counted {
        steps.extend(taken_by(&counted.over, counted.needed));
    }
    for (over, start) in over.iter().filter(|(over, _)| !over.is_empty()) {
        steps.extend(taken_by(over, *start));
    }
    steps.sort_unstable();
    steps.dedup();
    let names: Vec<String> = steps
        .iter()
        .filter_map(|&i| ctx.project.steps.get(i))
        .map(|step| format!("\"{}\"", step.name))
        .collect();
    ctx.before.extend(match names.as_slice() {
        [] => None,
        [one] => Some(format!("Run this after {one} is done: it takes away material this file counts on being gone.")),
        [rest @ .., last] => Some(format!(
            "Run this after {} and {last} are done: they take away material this file counts on being gone.",
            rest.join(", ")
        )),
    });
}

/// The wood over a shape or a level before a step and what a bit's reach is
/// measured from there, mm below the stock's surface: larger is deeper.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wood {
    /// How deep the highest wood over it stands, and nothing beside it, as
    /// the step gets to it: before the step, less what a pocket's own bands
    /// before it have really cleared by then. Over what the pocket's end mills
    /// reach of it: what stands in a corner they do not get into is never in
    /// their way. Less than 0 where something glued in stands above the
    /// surface.
    pub over: f64,
    /// How deep the highest wood over and beside it stands then: what a
    /// bit's reach is measured from, as a pocket's build measures it
    /// ([`Reach::reaches`]). Of a contour, the wood on both sides of the strip
    /// its end mill runs in, as it stands on each lap ([`Along::reach_from`]).
    /// 0, the surface, for a contour cut with a V-bit, a drilling and a
    /// pocket down to the part, and where a glue-up above could not be done.
    pub reach_from: f64,
}

/// The wood over each shape a tied step holds, and each level of the parts'
/// outlines a pocket holds, with the regions it was looked for over.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WoodOver {
    pub shapes: std::collections::BTreeMap<u32, Wood>,
    pub levels: std::collections::BTreeMap<u32, std::collections::BTreeMap<String, Wood>>,
    pub regions: Vec<Region>,
}

/// Of each shape that a contour tied to the model cuts, how deep its end mill's
/// reach is measured from on `stock`, as its build measures it, as
/// [`Along::reach_from`] has it. None of a shape it does not cut, and nothing
/// where it cannot be built.
fn contour_reach(project: &Project, step: &Step, cuts: &[crate::heights::ShapeCut], stock: &HeightMap) -> HashMap<u32, f64> {
    let Task::Contour { tabs, tool_id, .. } = &step.task else {
        return HashMap::new();
    };
    let through_cut = Setup::of(project, step).through_cut;
    let (Some(design), Ok((bands, _))) = (&project.design, tied_bands(project, step, cuts, through_cut)) else {
        return HashMap::new();
    };
    let Some(tool) = tool_id.as_ref().and_then(|id| project.tools.iter().find(|t| &t.id == id)) else {
        return HashMap::new();
    };
    // Built as the list builds it, for the way its end mill goes: however
    // short that is.
    let mut ctx = Context {
        project,
        step,
        material: project.cut_material(step, false),
        machine: &project.machine,
        travel: None,
        depth: 0.0,
        start: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        errors: Vec::new(),
        before: Vec::new(),
        warnings: Vec::new(),
        notes: Vec::new(),
        helices: Helices::default(),
        stock: None,
        counted: Vec::new(),
        laps: Vec::new(),
        tabs_given: None,
        tabs_laid: Vec::new(),
    };
    contour(&mut ctx, &bands, &open_lines(design, &step.region_ids), *tabs, Some(&tool.id));
    let round = Along::of(stock, &bands, &ctx.laps, tool.diameter / 2.0).reach_from(tool);
    let its = bands.iter().zip(round).filter_map(|(band, from)| Some((band, from?)));
    its.flat_map(|(band, from)| band.shapes.iter().map(move |&shape| (shape, from))).collect()
}

/// The wood over the shapes of a pocket, a contour or a drilling tied to the
/// model, on `stock`, the stock as it stands before the step; `whole` as
/// [`OnStock::whole`]. Of a contour, over the strip its tool runs in. None
/// for any other step.
pub fn wood_over(project: &Project, step: &Step, stock: &HeightMap, whole: bool) -> Option<WoodOver> {
    let tie = step.from_model.as_ref()?;
    let tool_ids: Vec<&String> = match &step.task {
        Task::Pocket { clearing_tool_ids, .. } => clearing_tool_ids.iter().collect(),
        Task::Contour { tool_id, .. } => tool_id.iter().collect(),
        Task::Drill { .. } => Vec::new(),
        _ => return None,
    };
    let tools: Vec<&Tool> =
        tool_ids.iter().filter_map(|id| project.tools.iter().find(|t| &&t.id == id)).collect();
    let design = project.design.as_ref()?;
    let pocket = matches!(step.task, Task::Pocket { .. }) && tie.to_model.is_none();
    let setup = Setup::of(project, step);
    let cuts = crate::heights::shape_cuts(project, step).unwrap_or_default();
    let (bands, mills) = if pocket {
        let bands = tied_bands(project, step, &cuts, setup.through_cut).map(|(bands, _)| bands).unwrap_or_default();
        let mills: Vec<&Tool> = tools.iter().copied().filter(|t| t.kind == ToolKind::FlatEnd).collect();
        (bands, mills)
    } else {
        (Vec::new(), Vec::new())
    };
    let beside = BESIDE_A_BAND.max(2.0 * stock.cell);
    let thickness = project.base.thickness;
    let reach = Reach::of(stock, &bands, &mills, setup.finish_allowance);
    // Each shape, and each level of an outline by its key, with its area and
    // the bands that are its own.
    let mut areas: Vec<(u32, Option<String>, Vec<Region>, Vec<usize>)> = Vec::new();
    let of_bands = |its: &dyn Fn(&Band) -> bool| -> Vec<usize> { (0..bands.len()).filter(|&i| its(&bands[i])).collect() };
    for &id in &step.region_ids {
        let Some(feature) = design.regions.iter().find(|r| r.id == id).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        let mut area = design.placed_regions(&[id]);
        if feature.kind == FeatureKind::Outline {
            area = area.into_iter().map(|r| Region::new(r.outer)).collect();
        }
        if matches!(step.task, Task::Contour { .. }) {
            let wide = tools.first().map_or(0.0, |tool| tool.diameter).max(2.0 * stock.cell);
            let side = cuts.iter().find(|cut| cut.shape == id).and_then(|cut| cut.side).unwrap_or(Side::Outside);
            let (out, inside) = match side {
                Side::Inside => (0.0, wide),
                Side::Outside => (wide, 0.0),
                Side::On => (wide / 2.0, wide / 2.0),
            };
            let within = offset(&area, -inside);
            area = offset(&area, out).iter().flat_map(|r| difference(r, &within)).collect();
        }
        areas.push((id, None, area, of_bands(&|band| band.shapes.contains(&id))));
        if !pocket || feature.kind != FeatureKind::Outline {
            continue;
        }
        for level in feature.areas.iter().filter(|level| !level.key.is_empty()) {
            let area = vec![design.placed_area(level).region()];
            let its = of_bands(&|band| band.levels.iter().any(|(shape, key)| *shape == id && *key == level.key));
            areas.push((id, Some(level.key.clone()), area, its));
        }
    }
    // Not the cells along its edge, which the rounding of a wall it shares
    // with a pocket cut before leaves standing.
    let within: Vec<Vec<Region>> = areas
        .iter()
        .map(|(_, _, area, _)| {
            let inset = offset(area, -WALL_INSET);
            if inset.is_empty() { area.clone() } else { inset }
        })
        .collect();
    let cells: Vec<Cells> = within.iter().map(|area| Cells::of(stock, area)).collect();
    // As each end mill gets to a band it fits in: of the band, the highest
    // beside it, and of each shape and level, the highest over what is
    // reached of it then. Of any of those times, the highest.
    let fits: Vec<Vec<usize>> = mills.iter().map(|tool| bands_of(&bands, tool)).collect();
    let mut round: Vec<Option<f64>> = vec![None; bands.len()];
    let mut over: Vec<Option<f64>> = vec![None; areas.len()];
    let higher = |known: &mut Option<f64>, from: f64| *known = Some(known.map_or(from, |known| known.min(from)));
    reach.walk(|_, turn, cleared| {
        if !fits[turn.at].contains(&turn.band) {
            return;
        }
        if whole {
            for (aside, deeper) in std::iter::once((beside, 0.0)).chain(shank_aside(mills[turn.at])) {
                let beside = Cells::of(stock, &offset(&turn.area, aside));
                higher(&mut round[turn.band], reach.standing.wood_over(&beside, cleared).0 + deeper);
            }
        }
        let reached = Cells::of(stock, &turn.reached);
        for (k, _) in areas.iter().enumerate().filter(|(_, (_, _, _, its))| its.contains(&turn.band)) {
            let its = cells[k].both(&reached);
            if !its.is_empty() {
                higher(&mut over[k], reach.standing.wood_over(&its, cleared).0);
            }
        }
    });
    let rounded = |v: f64| (v.min(thickness) * 1000.0).round() / 1000.0 + 0.0;
    // Of a shape the step does not cut, what its smallest end mill would reach.
    let smallest = mills.iter().map(|tool| tool.diameter).reduce(f64::min).unwrap_or(0.0);
    let highest = |area: &[Region]| reach.standing.stock.highest(&Cells::of(stock, area)).map(|top| -top);
    // A contour with a V-bit is measured by its cone; one with a ball end
    // mill by its flutes, as one with an end mill.
    let milled = matches!(step.task, Task::Contour { .. })
        && tools.iter().all(|tool| matches!(tool.kind, ToolKind::FlatEnd | ToolKind::BallEnd));
    let along = if milled && whole { contour_reach(project, step, &cuts, stock) } else { HashMap::new() };
    let mut out = WoodOver::default();
    for (k, (id, level, area, its)) in areas.into_iter().enumerate() {
        let over = over[k]
            .or_else(|| highest(&open(&within[k], smallest / 2.0)))
            .or_else(|| highest(&within[k]))
            .unwrap_or(0.0);
        let reach_from = if !(pocket || milled) || !whole {
            0.0
        } else {
            let of_its = its.iter().filter_map(|&i| round[i]).reduce(f64::min).or_else(|| along.get(&id).copied());
            of_its.or_else(|| highest(&offset(&within[k], beside))).unwrap_or(0.0).max(0.0)
        };
        let wood = Wood { over: rounded(over), reach_from: rounded(reach_from) };
        match level {
            None => {
                out.shapes.insert(id, wood);
            }
            Some(key) => {
                out.levels.entry(id).or_default().insert(key, wood);
            }
        }
        out.regions.extend(area);
    }
    Some(out)
}
