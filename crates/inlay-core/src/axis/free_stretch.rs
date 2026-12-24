//! The free stretch of a bar on the 4th axis: what of it a facing of all of
//! the bar is laid over, so that none of its moves goes within a wall of what
//! holds the bar ([`super::wall`]).
//!
//! Along the bar the tool's middle ends as far off each wall that stands as
//! the check of a file's moves asks at the least ([`Reach::least`], the one
//! place that answers it), or where the facing itself stops, whichever comes
//! first. Beside a wall the bar is left as it was, as far as the tool's edge
//! does not reach: [`FreeStretch::said`] says how much.

use super::said;
use super::wall::{Reach, Wall};
use crate::geom::boolean::intersection;
use crate::geom::Region;
use crate::tools::Tool;

/// The least room along the bar the tool's middle is given, mm: with less
/// there is no pass to lay.
const ROOM: f64 = 0.01;

/// The upright rectangle round `area`: its low corner and its high one.
fn extent(area: &[Region]) -> Option<[f64; 4]> {
    area.iter().flat_map(|region| &region.outer).fold(None, |all: Option<[f64; 4]>, &[x, y]| {
        let [x0, y0, x1, y1] = all.unwrap_or([x, y, x, y]);
        Some([x0.min(x), y0.min(y), x1.max(x), y1.max(y)])
    })
}

/// See the module.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FreeStretch {
    /// The chuck's, and that of what holds the far end.
    walls: [Option<Wall>; 2],
    reach: Reach,
    /// The tool's name and the radius of its edges, mm.
    tool: String,
    radius: f64,
    /// How long the bar is, mm.
    long: f64,
}

impl FreeStretch {
    /// Of a bar `long` long between `walls`, the chuck's first and one at the
    /// far end at most, for `tool`, whose `reach` is kept off them. None where
    /// no wall stands.
    pub(super) fn between(walls: [Option<Wall>; 3], reach: Reach, tool: &Tool, long: f64) -> Option<FreeStretch> {
        let [chuck, tailstock, second_chuck] = walls;
        let walls = [chuck, tailstock.or(second_chuck)];
        walls.iter().any(Option::is_some).then(|| FreeStretch { walls, reach, tool: tool.name.clone(), radius: tool.diameter / 2.0, long })
    }

    /// `span` along the bar less what is within `off` of a wall.
    fn off_the_walls(&self, span: [f64; 2], off: f64) -> [f64; 2] {
        self.walls.iter().flatten().fold(span, |span, wall| wall.off_from(span, off))
    }

    /// How much of the bar beside a wall the tool's edge does not reach, mm.
    fn left(&self) -> f64 {
        self.reach.least() - self.radius
    }

    /// Whether nothing holds the bar's far end.
    pub(crate) fn far_end_free(&self) -> bool {
        self.walls[1].is_none()
    }

    /// `span` along the bar less what the tool's edge does not reach beside a
    /// wall, and `less` more.
    pub(crate) fn cut(&self, span: [f64; 2], less: f64) -> [f64; 2] {
        self.off_the_walls(span, self.left() + less)
    }

    /// `area` less what the tool's edge does not reach beside a wall, but for
    /// `over` of that.
    pub(crate) fn of_cut(&self, area: &[Region], over: f64) -> Vec<Region> {
        self.within(area, self.left() - over)
    }

    /// Where the tool's middle may go of `centres`, where the facing would
    /// take it: an error in words where that is nothing.
    pub(crate) fn room(&self, centres: &[Region]) -> Result<Vec<Region>, String> {
        let Some([x0, _, x1, _]) = extent(centres) else { return Ok(Vec::new()) };
        let [from, to] = self.off_the_walls([x0, x1], self.reach.least());
        if to - from >= ROOM - 1e-6 {
            return Ok(self.within(centres, self.reach.least()));
        }
        let [low, high] = self.off_the_walls([0.0, self.long], 0.0);
        let needs = high - low - (to - from) + ROOM;
        let what: Vec<&str> = self.walls.iter().flatten().map(Wall::what).collect();
        let whose = if self.reach.of.is_empty() { String::new() } else { self.reach.of.replacen('T', "t", 1) };
        Err(format!(
            "The free stretch of the bar is {} mm long, too short to face: {whose}\"{}\" needs {} mm or more to keep off {}.",
            said(high - low),
            self.tool,
            said((needs * 100.0 - 1e-3).ceil() / 100.0),
            what.join(" and ")
        ))
    }

    /// `area` less what of it is within `off` of a wall.
    fn within(&self, area: &[Region], off: f64) -> Vec<Region> {
        let Some([x0, y0, x1, y1]) = extent(area) else { return Vec::new() };
        let [from, to] = self.off_the_walls([x0 - 1.0, x1 + 1.0], off);
        if to <= from {
            return Vec::new();
        }
        let band = [Region::new(vec![[from, y0 - 1.0], [to, y0 - 1.0], [to, y1 + 1.0], [from, y1 + 1.0]])];
        area.iter().flat_map(|region| intersection(region, &band)).collect()
    }

    /// What is said of the bar left as it was beside each wall.
    pub(crate) fn said(&self) -> String {
        let left = said((self.left() * 100.0).round() / 100.0);
        let short: Vec<String> = self.walls.iter().flatten().map(|wall| format!("{left} mm short of {}", wall.what())).collect();
        // Of two chucks the second time the jaws go without saying.
        let short = short.join(" and ").replace("the second chuck's jaws", "the second chuck's");
        format!("The facing stops {short}: no move goes over them.")
    }
}
