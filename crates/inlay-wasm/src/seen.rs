//! The stock seen from any face of the material at a point of the list, for
//! the page's 3D view: the views are kept in `inlay_core::views`; this only
//! hands them out with what places them on the material.

use inlay_core::turn::{Face, Lie, Rotation};
use wasm_bindgen::prelude::*;

use crate::StockTimeline;

/// What places the heights of one face's view: see [`StockTimeline::seen_from`].
struct Seen<'a> {
    face: Face,
    heights: &'a [f32],
    nx: usize,
    ny: usize,
    start: [f64; 2],
    thickness: f64,
    /// The rotation of the lie the heights are in.
    rotation: [[i8; 3]; 3],
    /// The underside as the face up sees it, not a view of its own.
    below: bool,
}

#[wasm_bindgen]
impl StockTimeline {
    /// The stock seen from `face` of the material (`top`, `bottom`,
    /// `front`, `back`, `left`, `right`, as it first lay) at a point of the
    /// list (0 the fresh stock, `n` after step `n`), as `SeenFrom` JSON:
    /// `{ face, from, nx, ny, cell, start: [x, y], thickness, rotation }`;
    /// its heights are [`StockTimeline::seen_from_heights`]. Undefined for a
    /// face no view is kept of at that point, a point the list does not have,
    /// and a face by any other name.
    ///
    /// - `nx`, `ny`: the cells along X and Y of the heights, thinned as the
    ///   heights are; `cell` their size, mm, the timeline's; `start` where
    ///   the first cell begins, mm: cell `i`, `j` has its middle at
    ///   `start + (i + 0.5, j + 0.5) · cell`.
    /// - `rotation`: of the lie the heights are in, row by row (a direction
    ///   `v` of the material as it first lay is `rotation · v` in it), X to
    ///   the right and Y to the back from the lower left corner of the
    ///   material as it lies so; `thickness` how thick it is so, mm.
    /// - `from: "above"`: the view of `face`, seen with it up. Per cell the
    ///   lowest of its block, mm: 0 on the face, `-thickness` where the
    ///   material is open. The face up at the point, and each face up
    ///   before that is neither up nor underneath now once a face at right
    ///   angles to it has been up: shown as it stood at the last turn,
    ///   lowered by what every other view had taken then; a cut since, from
    ///   the face up, is not in it.
    /// - `from: "below"`: of the face underneath, after a turn, the
    ///   underside as the face up sees it, in the lie of the face up, as
    ///   `underside` gives it: per cell the highest of its block, `-thickness`
    ///   where the face underneath is uncut.
    ///
    /// Before the first turn only the top is seen, and of a round bar on the
    /// 4th axis the bottom too, `below`; after turns over alone, the face up
    /// and the one underneath. In a list with a slant the same two at a
    /// quarter angle, and no face at a slant, where none is up: from any angle
    /// such a list is seen by `seenAtAngle`.
    #[wasm_bindgen(js_name = seenFrom)]
    pub fn seen_from(&self, at: usize, face: &str) -> Option<String> {
        let seen = self.seen(at, face)?;
        Some(
            serde_json::json!({
                "face": seen.face,
                "from": if seen.below { "below" } else { "above" },
                "nx": seen.nx,
                "ny": seen.ny,
                "cell": self.timeline.cell,
                "start": seen.start,
                "thickness": seen.thickness,
                "rotation": seen.rotation,
            })
            .to_string(),
        )
    }

    /// The heights of [`StockTimeline::seen_from`], row by row from its
    /// first cell, `nx · ny` of them. Empty where it is undefined.
    #[wasm_bindgen(js_name = seenFromHeights)]
    pub fn seen_from_heights(&self, at: usize, face: &str) -> Vec<f32> {
        self.seen(at, face).map(|seen| seen.heights.to_vec()).unwrap_or_default()
    }
}

impl StockTimeline {
    /// How the material lies at a point of the list, the face up and the
    /// rotation: as it first lay for the fresh stock, and after step `n` as
    /// that step leaves it. None for a point the list does not have, and at a
    /// slant, where no face is up.
    fn lie_at(&self, at: usize) -> Option<(Face, [[i8; 3]; 3])> {
        if at == 0 {
            return Some((Face::Top, Lie::FIRST.rotation()));
        }
        let last = self.sides.get(..at)?.last()?;
        match (last.side.face, last.side.rotation) {
            (Some(face), Rotation::Whole(rotation)) => Some((face, rotation)),
            _ => None,
        }
    }

    fn seen(&self, at: usize, face: &str) -> Option<Seen<'_>> {
        let face = crate::faces::face_named(face).ok()?;
        let shot = self.timeline.snapshots.get(at)?;
        let (up, rotation) = self.lie_at(at)?;
        let (nx, ny, start, thickness) = (shot.nx, shot.ny, shot.start, shot.thickness);
        if face == up {
            return Some(Seen { face, heights: &shot.heights, nx, ny, start, thickness, rotation, below: false });
        }
        if face == opposite(up) {
            let under = shot.underside.as_deref()?;
            return Some(Seen { face, heights: under, nx, ny, start, thickness, rotation, below: true });
        }
        let side = shot.sides.as_deref()?.iter().find(|side| side.face == face)?;
        Some(Seen {
            face,
            heights: &side.heights,
            nx: side.nx,
            ny: side.ny,
            start: side.start,
            thickness: side.thickness,
            rotation: side.lie.rotation(),
            below: false,
        })
    }
}

/// The face opposite another.
fn opposite(face: Face) -> Face {
    match face {
        Face::Top => Face::Bottom,
        Face::Bottom => Face::Top,
        Face::Front => Face::Back,
        Face::Back => Face::Front,
        Face::Left => Face::Right,
        Face::Right => Face::Left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture's material, its square pocketed 1 deep from the top, then
    /// stood on its front edge (about X by 270) and laid down again (about
    /// X by 90).
    fn stood_and_laid() -> (inlay_core::project::Project, StockTimeline) {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
        let pocket = serde_json::json!({"id": "a", "name": "a", "material": "hardwood", "regionIds": [0],
            "task": {"type": "pocket", "depth": 1.0, "startDepth": 0.0, "pattern": "offset", "clearingToolIds": ["t-endmill"]}});
        let turn = |id: &str, angle: u16| serde_json::json!({"id": id, "name": id, "material": "hardwood", "regionIds": [], "task": {"type": "turn", "about": "x", "angle": angle}});
        project["steps"] = serde_json::json!([pocket, turn("up", 270), turn("down", 90)]);
        let project: inlay_core::project::Project = serde_json::from_value(project).unwrap();
        let timeline = StockTimeline::of(inlay_core::timeline::timeline(&project).unwrap(), &project);
        (project, timeline)
    }

    fn said(t: &StockTimeline, at: usize, face: &str) -> Option<serde_json::Value> {
        t.seen_from(at, face).map(|json| serde_json::from_str(&json).unwrap())
    }

    /// Before the first turn only the top is seen, as the heights are. Stood
    /// on the front edge, the edge is seen as the stock up is, its thickness
    /// the material's depth; the top as it stood at the turn, with its
    /// pocket, in the first lie; the back from below. Laid down again, the
    /// front edge's view is kept, in its own lie.
    #[test]
    fn the_stock_is_seen_from_each_face_a_view_is_kept_of() {
        let (project, t) = stood_and_laid();
        let [w, h, thick] = inlay_core::views::size_of(&project);
        let top = said(&t, 0, "top").unwrap();
        assert_eq!(top["from"], "above");
        assert_eq!((top["nx"].as_u64().unwrap() as u32, top["ny"].as_u64().unwrap() as u32), (t.grid_size(0)[0], t.grid_size(0)[1]));
        assert_eq!(top["cell"].as_f64().unwrap(), t.timeline.cell);
        assert_eq!(top["rotation"], serde_json::json!([[1, 0, 0], [0, 1, 0], [0, 0, 1]]));
        assert_eq!(t.seen_from_heights(0, "top"), t.heights(0));
        for face in ["bottom", "front", "back", "left", "right"] {
            assert!(said(&t, 0, face).is_none() && t.seen_from_heights(0, face).is_empty(), "{face}");
            assert!(said(&t, 1, face).is_none(), "{face}");
        }
        // Stood on the front edge.
        let front = said(&t, 2, "front").unwrap();
        assert_eq!(front["from"], "above");
        assert_eq!(front["rotation"], serde_json::json!([[1, 0, 0], [0, 0, 1], [0, -1, 0]]));
        assert_eq!(front["thickness"].as_f64().unwrap(), h);
        assert_eq!(front["thickness"].as_f64().unwrap(), t.thickness_as_it_lies(2));
        let (nx, ny) = (front["nx"].as_u64().unwrap() as usize, front["ny"].as_u64().unwrap() as usize);
        assert_eq!(vec![nx as u32, ny as u32], t.grid_size(2));
        assert_eq!(t.seen_from_heights(2, "front"), t.heights(2));
        let start = front["start"].as_array().unwrap();
        assert_eq!(start.iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>(), t.grid_start(2));
        let up = said(&t, 2, "top").unwrap();
        assert_eq!(up["from"], "above");
        assert_eq!(up["rotation"], serde_json::json!([[1, 0, 0], [0, 1, 0], [0, 0, 1]]));
        assert_eq!(up["thickness"].as_f64().unwrap(), thick);
        let heights = t.seen_from_heights(2, "top");
        assert_eq!(heights.len(), (up["nx"].as_u64().unwrap() * up["ny"].as_u64().unwrap()) as usize);
        assert!(heights.iter().any(|&z| (z + 1.0).abs() < 1e-3) && heights.iter().any(|&z| z == 0.0), "the pocket and the face");
        let back = said(&t, 2, "back").unwrap();
        assert_eq!(back["from"], "below");
        assert_eq!(back["rotation"], front["rotation"]);
        assert_eq!(t.seen_from_heights(2, "back"), t.underside(2));
        assert!(said(&t, 2, "left").is_none() && said(&t, 2, "right").is_none());
        // Laid down again: the top up, the front edge's view in its own lie.
        assert_eq!(said(&t, 3, "top").unwrap()["rotation"], serde_json::json!([[1, 0, 0], [0, 1, 0], [0, 0, 1]]));
        let kept = said(&t, 3, "front").unwrap();
        assert_eq!(kept["rotation"], front["rotation"]);
        assert_eq!(kept["thickness"].as_f64().unwrap(), h);
        assert!((w - kept["nx"].as_f64().unwrap() * t.timeline.cell).abs() <= t.timeline.cell, "{kept}");
        assert_eq!(said(&t, 3, "bottom").unwrap()["from"], "below");
        // No such point, no such face.
        assert!(said(&t, 9, "top").is_none() && t.seen_from_heights(9, "top").is_empty());
        assert!(said(&t, 2, "side").is_none());
    }
}
