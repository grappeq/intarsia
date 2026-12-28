//! What a project's file holds of picked faces, and the triangles each of them is.

use serde::{Deserialize, Serialize};

use crate::holes::{cross, norm};
use crate::model::Triangle;
use crate::toolpath::P3;

/// How far the middle of a face may be from where it was, mm, and what its area may be off:
/// so many mm² and such a share of it. More than the numbers of a file are rounded by.
const MIDDLE: f64 = 0.02;
const AREA: [f64; 2] = [0.01, 0.001];

/// How the mill goes over picked faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Moves {
    /// Along the bar, which is held still for each line.
    #[default]
    Along,
    /// Round it, the bar rocking under the mill.
    Round,
}

/// The faces a lathe profile cuts.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Faces {
    #[serde(default)]
    pub moves: Moves,
    /// None picked is kept, and refused where the step is built.
    #[serde(default)]
    pub picked: Vec<Picked>,
}

/// A picked face: a run of the triangles of the body placed, with what tells whether they are
/// still those that were picked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    /// The first of its triangles, counted from the first of the body, and how many.
    pub first: u32,
    pub count: u32,
    /// Their area, mm², and its middle in the axes of the part's file, both of the part at
    /// the size it is placed at.
    pub area: f64,
    pub middle: P3,
}

impl Faces {
    /// Its numbers alone: whether the runs are of the part is asked with the part at hand.
    pub(crate) fn validate(&self) -> Result<(), String> {
        let fine = |face: &Picked| face.area.is_finite() && face.area >= 0.0 && face.middle.iter().all(|v| v.is_finite());
        if self.picked.iter().all(fine) { Ok(()) } else { Err("a picked face's area must be 0 mm² or more, and its middle three numbers".into()) }
    }
}

impl Picked {
    /// The run's places among `part`, all the triangles of the body in the order of its file
    /// ([`crate::model::Model::as_given`]) and lying as they may; `in_the_file` puts a place
    /// of the part there in the axes of its file. None where the run is not in it, or is not
    /// of the area and in the place it was picked with: the part was read otherwise since.
    pub(crate) fn run(&self, part: &[Triangle], in_the_file: &dyn Fn(P3) -> P3) -> Option<std::ops::Range<usize>> {
        let first = self.first as usize;
        let run = first..first.checked_add(self.count as usize)?;
        let [area, x, y, z] = part.get(run.clone())?.iter().fold([0.0; 4], |sum, t| {
            let area = area(t);
            let of = |k: usize| area * (t[0][k] + t[1][k] + t[2][k]) / 3.0;
            [sum[0] + area, sum[1] + of(0), sum[2] + of(1), sum[3] + of(2)]
        });
        if !(area > 0.0 && (area - self.area).abs() <= AREA[0] + AREA[1] * area) {
            return None;
        }
        let middle = in_the_file([x, y, z].map(|v| v / area));
        let off = norm([0, 1, 2].map(|k| middle[k] - self.middle[k]));
        (off <= MIDDLE).then_some(run)
    }
}

pub(super) fn area(t: &Triangle) -> f64 {
    norm(winding(t)) / 2.0
}

/// A triangle's normal as it is wound, twice its area long.
pub(super) fn winding([a, b, c]: &Triangle) -> P3 {
    let to = |p: &P3| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    cross(to(b), to(c))
}
