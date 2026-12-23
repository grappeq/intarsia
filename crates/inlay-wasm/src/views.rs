//! The stock seen from both sides after a turn, for the page's 3D view and
//! for what is left between the sides: worked out in `inlay_core::views`;
//! this only hands it out.

use wasm_bindgen::prelude::*;

use crate::StockTimeline;

#[wasm_bindgen]
impl StockTimeline {
    /// The underside as the side up sees it at a point of the list (0 the
    /// fresh stock, `n` after step `n`), thinned as the heights are: per cell
    /// the highest of its block, mm, `-thickness` where the face underneath
    /// is uncut. Where a cell's height is at or below it, the cell is open.
    /// Empty before the first turn, and in a list with none; a round bar on
    /// the 4th axis has one from the fresh stock on, its underside being no
    /// flat face.
    pub fn underside(&self, at: usize) -> Vec<f32> {
        self.timeline
            .snapshots
            .get(at)
            .and_then(|shot| shot.underside.as_deref().cloned())
            .unwrap_or_default()
    }

    /// After a turn, the difference from the parts of the face underneath,
    /// in the frame of the side up and thinned as [`StockTimeline::underside`]
    /// is, as [`StockTimeline::against`] is of the face up: positive for
    /// material left on the part's underside or between the sides, negative
    /// for a cut into it, mm; NaN where nothing is said. Empty before the
    /// first turn, in a list with none, or where no part is checked.
    #[wasm_bindgen(js_name = againstBelow)]
    pub fn against_below(&self, at: usize) -> Vec<f32> {
        self.below(at).map(|below| below.against.clone()).unwrap_or_default()
    }

    /// Per cell of [`StockTimeline::against_below`], its bits, as those of
    /// `againstKinds`: 16 for material left between the sides.
    #[wasm_bindgen(js_name = againstBelowKinds)]
    pub fn against_below_kinds(&self, at: usize) -> Vec<u8> {
        self.below(at).map(|below| below.kinds.clone()).unwrap_or_default()
    }

    /// Where the first cell of the heights at a point of the list begins,
    /// `[x, y]` mm, as the material lies: cell `i`, `j` has its middle at
    /// `x + (i + 0.5) · cell`, `y + (j + 0.5) · cell`. `[0, 0]` before the
    /// first turn and wherever the material's size is a whole number of the
    /// simulated cells; after a turn that reverses an axis of a material
    /// that is not, under half a simulated cell either way, so that every
    /// side's cells are the same cells of the material. Empty for a point
    /// the list does not have.
    #[wasm_bindgen(js_name = gridStart)]
    pub fn grid_start(&self, at: usize) -> Vec<f64> {
        self.timeline.snapshots.get(at).map(|shot| shot.start.to_vec()).unwrap_or_default()
    }

    /// The cells along X and Y of the heights at a point of the list, as the
    /// material lies there, `[nx, ny]`: the timeline's `nx` and `ny`, which
    /// are the first lie's, with the face first up or underneath up and not
    /// spun a quarter; spun a quarter round on the bed `[ny, nx]`; with an
    /// edge up the cells of the edge's page. Empty for a point the list does
    /// not have.
    #[wasm_bindgen(js_name = gridSize)]
    pub fn grid_size(&self, at: usize) -> Vec<u32> {
        self.timeline.snapshots.get(at).map(|shot| vec![shot.nx as u32, shot.ny as u32]).unwrap_or_default()
    }

    /// How thick the material is as it lies at a point of the list, mm: the
    /// project's thickness with the face first up or underneath up. NaN for
    /// a point the list does not have.
    #[wasm_bindgen(js_name = thicknessAsItLies)]
    pub fn thickness_as_it_lies(&self, at: usize) -> f64 {
        self.timeline.snapshots.get(at).map_or(f64::NAN, |shot| shot.thickness)
    }

    /// What is left between the sides over the rectangle from `x0`, `y0` to
    /// `x1`, `y1` mm of the stock as it lies at a point of the list, as
    /// `Left` JSON: `{ thinnest, at, cells, open }`, the thinnest material
    /// left over the cells that hold any (null where every one is open) and
    /// the middle of its cell, how many cells the rectangle reaches and how
    /// many of them are open. On the grid handed out, so the least it can
    /// be. `null` for a point the list does not have.
    pub fn left(&self, at: usize, x0: f64, y0: f64, x1: f64, y1: f64) -> String {
        serde_json::to_string(&self.timeline.left(at, [x0, y0, x1, y1])).expect("what is left always serializes")
    }

    /// How thick the material is at a place of the stock as it lies at a
    /// point of the list, mm: 0 where it is open, NaN off the stock or for a
    /// point the list does not have.
    #[wasm_bindgen(js_name = thicknessAt)]
    pub fn thickness_at(&self, at: usize, x: f64, y: f64) -> f64 {
        self.timeline.thickness_at(at, x, y).unwrap_or(f64::NAN)
    }
}

impl StockTimeline {
    fn below(&self, at: usize) -> Option<&inlay_core::between::Below> {
        self.timeline.snapshots.get(at).and_then(|shot| shot.below.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The square of the fixture pocketed 2 deep from side 1 and 1.64 from
    /// side 2 of a stock 4 thick: a web of 0.36 under both, and nothing of
    /// an underside before the turn.
    #[test]
    fn the_underside_and_what_is_left_reach_the_page() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
        let pocket = |id: &str, depth: f64| {
            serde_json::json!({"id": id, "name": id, "material": "hardwood", "regionIds": [0],
                "task": {"type": "pocket", "depth": depth, "startDepth": 0.0, "pattern": "offset", "clearingToolIds": ["t-endmill"]}})
        };
        let turn = serde_json::json!({"id": "t", "name": "t", "material": "hardwood", "regionIds": [], "task": {"type": "turn", "about": "y", "angle": 180}});
        project["steps"] = serde_json::json!([pocket("a", 2.0), turn, pocket("b", 1.64)]);
        project["base"]["thickness"] = serde_json::json!(4.0);
        let project: inlay_core::project::Project = serde_json::from_value(project).unwrap();
        let timeline = StockTimeline::of(inlay_core::timeline::timeline(&project).unwrap(), &project);
        assert!(timeline.underside(0).is_empty() && timeline.underside(1).is_empty());
        let underside = timeline.underside(3);
        assert_eq!(underside.len(), timeline.heights(3).len());
        assert!(underside.iter().any(|&u| (u + 2.0).abs() < 1e-3) && underside.iter().any(|&u| u == -4.0));
        // The square, 10 to 40 as drawn with a hole 20 to 30, lies 60 to 90
        // turned over about Y, the hole 70 to 80.
        let left: serde_json::Value = serde_json::from_str(&timeline.left(3, 62.0, 12.0, 68.0, 38.0)).unwrap();
        assert!((left["thinnest"].as_f64().unwrap() - 0.36).abs() < 1e-3, "{left}");
        assert_eq!(left["open"], 0);
        assert!((timeline.thickness_at(3, 64.0, 14.0) - 0.36).abs() < 1e-3);
        assert!((timeline.thickness_at(3, 75.0, 25.0) - 4.0).abs() < 1e-3, "the hole, uncut");
        assert!((timeline.thickness_at(3, 25.0, 25.0) - 4.0).abs() < 1e-3);
        assert!(timeline.thickness_at(3, -1.0, 25.0).is_nan());
        assert_eq!(timeline.left(9, 0.0, 0.0, 1.0, 1.0), "null");
        // No part checked: nothing of the face underneath's difference.
        assert!(timeline.against_below(3).is_empty() && timeline.against_below_kinds(3).is_empty());
        // The fixture's width is a whole number of cells: every grid starts at the corner.
        assert!((0..4).all(|at| timeline.grid_start(at) == vec![0.0, 0.0]));
        assert!(timeline.grid_start(9).is_empty());
    }

    /// On a material 0.02 wider than a whole number of cells, the grid of
    /// the side after a turn about Y starts 0.02 in along X, and before the
    /// turn at the corner.
    #[test]
    fn where_the_grid_starts_reaches_the_page() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
        let turn = serde_json::json!({"id": "t", "name": "t", "material": "hardwood", "regionIds": [], "task": {"type": "turn", "about": "y", "angle": 180}});
        project["steps"] = serde_json::json!([turn]);
        let width = project["design"]["width"].as_f64().unwrap();
        project["design"]["width"] = serde_json::json!(width + 0.02);
        let project: inlay_core::project::Project = serde_json::from_value(project).unwrap();
        let timeline = StockTimeline::of(inlay_core::timeline::timeline(&project).unwrap(), &project);
        let cell = timeline.timeline.cell;
        assert!(cell >= 0.05, "{cell}");
        assert_eq!(timeline.grid_start(0), vec![0.0, 0.0]);
        let start = timeline.grid_start(1);
        assert!((start[0] - 0.02).abs() < 1e-9 && start[1] == 0.0, "{start:?}");
    }

    /// Spun a quarter round on the bed, the heights handed out are `ny` by
    /// `nx` of the first lie, and say so; the thickness as it lies is the
    /// project's. What is left and how thick it is are read on that grid:
    /// the hole, drawn 20 to 30 across and up, lies 20 to 30 up and, of a
    /// material `h` deep, `h - 30` to `h - 20` across.
    #[test]
    fn the_grid_of_a_spun_stock_reaches_the_page() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
        let spin = serde_json::json!({"id": "s", "name": "s", "material": "hardwood", "regionIds": [], "task": {"type": "turn", "about": "z", "angle": 90}});
        let pocket = serde_json::json!({"id": "a", "name": "a", "material": "hardwood", "regionIds": [0],
            "task": {"type": "pocket", "depth": 1.0, "startDepth": 0.0, "pattern": "offset", "clearingToolIds": ["t-endmill"]}});
        project["steps"] = serde_json::json!([pocket, spin]);
        // Not square, nor a whole number of cells across.
        project["design"]["width"] = serde_json::json!(80.03);
        let h = project["design"]["height"].as_f64().unwrap();
        let project: inlay_core::project::Project = serde_json::from_value(project).unwrap();
        let timeline = StockTimeline::of(inlay_core::timeline::timeline(&project).unwrap(), &project);
        let (nx, ny) = (timeline.timeline.nx as u32, timeline.timeline.ny as u32);
        assert_ne!(nx, ny);
        assert_eq!((timeline.grid_size(0), timeline.grid_size(1)), (vec![nx, ny], vec![nx, ny]));
        assert_eq!(timeline.grid_size(2), vec![ny, nx]);
        assert_eq!(timeline.heights(2).len(), (nx * ny) as usize);
        assert!(timeline.grid_size(3).is_empty() && timeline.thickness_as_it_lies(3).is_nan());
        assert!((0..3).all(|at| timeline.thickness_as_it_lies(at) == project.base.thickness));
        // Pocketed 1 deep, the square round the hole; the hole uncut.
        let t = project.base.thickness;
        assert!((timeline.thickness_at(2, h - 15.0, 15.0) - (t - 1.0)).abs() < 1e-3);
        assert!((timeline.thickness_at(2, h - 25.0, 25.0) - t).abs() < 1e-3);
        assert!(timeline.thickness_at(2, h + 1.0, 15.0).is_nan());
    }
}
