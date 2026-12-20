//! A turn of the material, and how the material lies after turns: a turn
//! kept as an axis and an angle, a lie as the rotation of the first lie
//! that the turns so far come to.

use serde::{Deserialize, Serialize};

use crate::geom::Point;

/// The machine's axis a turn goes about: X to the right, Y to the back, Z
/// up, about which the material only spins on the bed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    Z,
}

/// A turn of the material by hand, about one of the machine's axes as the
/// material lies when it is turned, by 90, 180 or 270 degrees, right-handed:
/// about X by 90 the edge at the back comes up, about Y by 90 the edge on the
/// left, and about Z by 90 the material spins counter-clockwise seen from
/// above. Anything else is refused when it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "TurnInFile")]
pub struct Turn {
    pub about: Axis,
    pub angle: u16,
    /// Where the files of the stock after the turn, up to the next, are
    /// measured from in X and Y: the centre of a locator hole. None for the
    /// origin the stock has ([`crate::locate`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<crate::locate::TurnOrigin>,
}

/// A turn as a file or the page may give it, before what is not built is
/// refused in words.
#[derive(Deserialize)]
struct TurnInFile {
    /// The axis and the angle are kept as they are written, so that one of
    /// another kind than it should be is refused in words.
    #[serde(default)]
    about: Option<serde_json::Value>,
    #[serde(default)]
    angle: Option<serde_json::Value>,
    /// The 4th axis's form: to an angle counted from how the bar first lay.
    #[serde(default)]
    to: Option<serde_json::Value>,
    #[serde(default)]
    origin: Option<serde_json::Value>,
    /// Every other field, refused in words: a later form of the turn (more
    /// than one move in a step, say) is never read as the part of it this
    /// version knows, which would be a wrong lie.
    #[serde(flatten)]
    others: std::collections::BTreeMap<String, serde_json::Value>,
}

impl TryFrom<TurnInFile> for Turn {
    type Error = String;

    fn try_from(file: TurnInFile) -> Result<Self, String> {
        if file.to.is_some() {
            return Err("a turn of the 4th axis to an angle is not built yet: only a turn by hand, about X, Y or Z, is".into());
        }
        let about = match file.about.as_ref().map(serde_json::Value::as_str) {
            Some(Some("x")) => Axis::X,
            Some(Some("y")) => Axis::Y,
            Some(Some("z")) => Axis::Z,
            Some(Some(other)) => return Err(format!("a turn is about \"x\", \"y\" or \"z\", not \"{other}\"")),
            Some(None) => return Err("a turn is about \"x\", \"y\" or \"z\", written as text".into()),
            None => return Err("a turn says the axis it goes about: \"x\", \"y\" or \"z\"".into()),
        };
        let origin = crate::locate::TurnOrigin::read(file.origin.as_ref())?;
        let angle = match file.angle.as_ref().map(serde_json::Value::as_f64) {
            Some(Some(angle)) if angle == 90.0 => 90,
            Some(Some(angle)) if angle == 180.0 => 180,
            Some(Some(angle)) if angle == 270.0 => 270,
            Some(Some(angle)) => {
                return Err(format!(
                    "a turn by {} degrees is not built: by hand the material is turned by 90, 180 or 270 degrees",
                    said(angle)
                ))
            }
            Some(None) => return Err("a turn's angle is a number of degrees, as 90, 180 or 270, not text or anything else".into()),
            None => return Err("a turn says its angle: 90, 180 or 270 degrees".into()),
        };
        let turn = Turn { about, angle, origin };
        if turn.origin.is_some() && !turn.is_over() {
            return Err("only a turn over, about X or Y by 180 degrees, takes its origin on a locator hole".into());
        }
        // The step's kind, where it is handed on with the turn's own fields.
        let others: Vec<String> = file.others.keys().filter(|k| *k != "type").map(|k| format!("\"{k}\"")).collect();
        if !others.is_empty() {
            return Err(format!(
                "a turn has \"about\", \"angle\" and \"origin\" alone, not {}: a turn of a form this app does not know is not read",
                others.join(" or ")
            ));
        }
        Ok(turn)
    }
}

/// A number as it is said: to a thousandth, without zeros that say nothing.
fn said(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Turn {
    /// A turn over about `about`, by 180 degrees.
    pub fn over(about: Axis) -> Turn {
        Turn { about, angle: 180, origin: None }
    }

    /// A turn by hand about `about` by `angle` degrees, 90, 180 or 270.
    pub fn by(about: Axis, angle: u16) -> Turn {
        Turn { about, angle, origin: None }
    }

    /// Whether it turns the material over: about X or Y by 180 degrees, so
    /// that the face underneath comes up with the edges where they lay or
    /// end for end.
    pub fn is_over(self) -> bool {
        self.angle == 180 && self.about != Axis::Z
    }

    /// The rotation the turn makes, of directions in the frame of the
    /// material as it lies before it: right-handed about the machine's axis.
    /// A quarter turn's cosine and sine are whole numbers, so it is exact.
    fn rotation(self) -> [[i8; 3]; 3] {
        let (c, s) = match (self.angle / 90) % 4 {
            0 => (1, 0),
            1 => (0, 1),
            2 => (-1, 0),
            _ => (0, -1),
        };
        match self.about {
            Axis::X => [[1, 0, 0], [0, c, -s], [0, s, c]],
            Axis::Y => [[c, 0, s], [0, 1, 0], [-s, 0, c]],
            Axis::Z => [[c, -s, 0], [s, c, 0], [0, 0, 1]],
        }
    }

    /// The turn in words, as its step says it, of the material as it lies
    /// before the turn: "turned over about Y", "turned a quarter about X: the
    /// edge at the back comes up", "spun a quarter on the bed: the edge on the
    /// right goes to the back". Never the angle alone.
    pub fn words(self) -> String {
        match (self.about, self.angle) {
            (Axis::X, 180) => "turned over about X".to_string(),
            (Axis::Y, 180) => "turned over about Y".to_string(),
            (Axis::X, 90) => "turned a quarter about X: the edge at the back comes up".to_string(),
            (Axis::X, _) => "turned a quarter about X: the edge at the front comes up".to_string(),
            (Axis::Y, 90) => "turned a quarter about Y: the edge on the left comes up".to_string(),
            (Axis::Y, _) => "turned a quarter about Y: the edge on the right comes up".to_string(),
            (Axis::Z, 90) => "spun a quarter on the bed: the edge on the right goes to the back".to_string(),
            (Axis::Z, 180) => "spun half round on the bed: the edge on the right goes to the left".to_string(),
            (Axis::Z, _) => "spun a quarter on the bed: the edge on the right goes to the front".to_string(),
        }
    }
}

/// A face of the material as it first lay: the one up then, the one under
/// it, and the four edges, by where they faced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Face {
    Top,
    Bottom,
    Front,
    Right,
    Back,
    Left,
}

impl Face {
    /// The face in words. Not a side: a side is numbered by the turns
    /// before it ([`super::side_numbers`]), whichever face is up.
    pub fn words(self) -> &'static str {
        match self {
            Face::Top => "the face first up",
            Face::Bottom => "the face first underneath",
            Face::Front => "the front edge",
            Face::Right => "the right edge",
            Face::Back => "the back edge",
            Face::Left => "the left edge",
        }
    }

    /// The face whose outward direction, as the material first lay, is
    /// `d`: one of the six directions along an axis.
    fn facing(d: [i8; 3]) -> Face {
        match d {
            [0, 0, 1] => Face::Top,
            [0, 0, -1] => Face::Bottom,
            [0, -1, 0] => Face::Front,
            [1, 0, 0] => Face::Right,
            [0, 1, 0] => Face::Back,
            _ => Face::Left,
        }
    }
}

/// How the material lies: the rotation that takes a direction of the
/// material as it first lay to the same direction of it as it lies now, in
/// the machine's axes. The first lie is no rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Lie {
    /// Row by row: the rotation of a direction is `m · v`.
    m: [[i8; 3]; 3],
}

impl Default for Lie {
    fn default() -> Self {
        Lie::FIRST
    }
}

impl Lie {
    /// The material as it first lies, as the drawing is drawn on it.
    pub const FIRST: Lie = Lie { m: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] };

    /// The material as it lies once `turn` is done to it as it lies now.
    pub fn turned(self, turn: Turn) -> Lie {
        let r = turn.rotation();
        let mut m = [[0i8; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| r[i][k] * self.m[k][j]).sum();
            }
        }
        Lie { m }
    }

    /// The rotation, row by row.
    pub fn rotation(self) -> [[i8; 3]; 3] {
        self.m
    }

    /// The lie that undoes this one: the turn back to the first lie, as a
    /// lie of the material as it lies now. Its own, for a lie that turns
    /// each axis end for end or keeps it, as a turn over does.
    pub fn inverse(self) -> Lie {
        let m = self.m;
        Lie { m: [0, 1, 2].map(|i| [m[0][i], m[1][i], m[2][i]]) }
    }

    /// The face of the material as it first lay that is up now.
    pub fn up(self) -> Face {
        // The direction that is turned to +Z is the third row of the
        // rotation, as its inverse is its transpose.
        Face::facing(self.m[2])
    }

    /// The face of the material as it first lay that is at the front now:
    /// the one that faces -Y.
    pub fn front(self) -> Face {
        let [x, y, z] = self.m[1];
        Face::facing([-x, -y, -z])
    }

    /// How large the material is as it lies, from its size as it first lay:
    /// width (X), depth (Y) and thickness (Z).
    pub fn size(self, [w, h, t]: [f64; 3]) -> [f64; 3] {
        let along = |row: [i8; 3]| row[0].unsigned_abs() as f64 * w + row[1].unsigned_abs() as f64 * h + row[2].unsigned_abs() as f64 * t;
        [along(self.m[0]), along(self.m[1]), along(self.m[2])]
    }

    /// Where a place of the material lies now: `p` is in the frame of the
    /// first lie, X and Y from the material's lower left corner and Z down
    /// from its top face, of a material `size` large as it first lay. The
    /// answer is in the frame as it lies now: X to the right and Y to the
    /// back from its lower left corner, Z0 on the face now up. Turned over
    /// about Y, `x, y, z` of a material `w` wide and `t` thick lies at
    /// `w - x, y, -t - z`.
    pub fn point(self, p: [f64; 3], size: [f64; 3]) -> [f64; 3] {
        let [w, h, t] = size;
        let from_middle = [p[0] - w / 2.0, p[1] - h / 2.0, p[2] + t / 2.0];
        let turned: Vec<f64> = self
            .m
            .iter()
            .map(|row| (0..3).map(|k| f64::from(row[k]) * from_middle[k]).sum())
            .collect();
        let [w2, h2, t2] = self.size(size);
        [turned[0] + w2 / 2.0, turned[1] + h2 / 2.0, turned[2] - t2 / 2.0]
    }

    /// Where a point of the drawing, on the face first up of a material `w`
    /// wide and `h` deep, lies now seen from above.
    pub fn plan_point(self, p: Point, w: f64, h: f64) -> Point {
        let [x, y, _] = self.point([p[0], p[1], 0.0], [w, h, 0.0]);
        [x, y]
    }

    /// For a lie that keeps the edges along X and Y where they were or turns
    /// them end for end, as any turn over does: whether X and whether Y are
    /// turned end for end, seen from above. None for any other lie.
    pub fn plan_flips(self) -> Option<(bool, bool)> {
        let m = self.m;
        let plain = m[0][1] == 0 && m[0][2] == 0 && m[1][0] == 0 && m[1][2] == 0;
        plain.then_some((m[0][0] < 0, m[1][1] < 0))
    }

    /// Whether the drawing, seen from above as the material lies, is a mirror
    /// of itself as drawn: true with the face first up underneath.
    pub fn mirrors_plan(self) -> bool {
        let m = self.m;
        i32::from(m[0][0]) * i32::from(m[1][1]) - i32::from(m[0][1]) * i32::from(m[1][0]) < 0
    }

    /// How the material lies, in words, against how it first lay: "turned
    /// over about Y: the left edge is now on the right". None for the first
    /// lie. The lies a turn over brings, one after another, say how the edges
    /// lie; every other says the face up and the face at the front:
    /// "spun on the bed: the face first up still up, the left edge now at the
    /// front", "turned over and spun: the face first underneath up, ...",
    /// "stood on an edge: the back edge up, the face first up now at the
    /// front".
    pub fn words(self) -> Option<String> {
        if self == Lie::FIRST {
            return None;
        }
        let diagonal = |x: i8, y: i8, z: i8| self.m == [[x, 0, 0], [0, y, 0], [0, 0, z]];
        let front = self.front().words();
        Some(if diagonal(-1, 1, -1) {
            "turned over about Y: the left edge is now on the right".to_string()
        } else if diagonal(1, -1, -1) {
            "turned over about X: the front edge is now at the back".to_string()
        } else if diagonal(-1, -1, 1) {
            "spun half round: the left edge is now on the right, the front edge at the back".to_string()
        } else {
            match self.up() {
                Face::Top => format!("spun on the bed: the face first up still up, {front} now at the front"),
                Face::Bottom => format!("turned over and spun: the face first underneath up, {front} now at the front"),
                edge => format!("stood on an edge: {} up, {front} now at the front", edge.words()),
            }
        })
    }
}
