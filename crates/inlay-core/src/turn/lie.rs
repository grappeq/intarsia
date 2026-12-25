//! A turn of the material, and how the material lies after turns: a turn
//! kept as the change of lie it comes to, written as its fewest moves
//! ([`super::moves`]), a lie as the rotation of the first lie that the turns
//! so far come to.

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use super::moves::Move;
use crate::axis::Angle;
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

/// A turn of the material, by hand or on the 4th axis.
///
/// On the axis ([`Turn::to`]) it says the angle the bar is turned to,
/// counted from how it first lay, whatever the turns above it: in the file
/// `{ "to": 90 }`. [`Turn::on_axis`] tells it from a turn by hand.
///
/// By hand it is the change of lie it comes to, one of the
/// 24, made by moves about the machine's axes, each as the material lies
/// when that move is made, by 90, 180 or 270 degrees, right-handed: about X
/// by 90 the edge at the back comes up, about Y by 90 the edge on the left,
/// and about Z by 90 the material spins counter-clockwise seen from above.
///
/// In the file a turn of one move is `{ "about": "y", "angle": 180 }`, as
/// every turn written before was; one of more is `{ "moves": [{ "about":
/// "x", "angle": 270 }, { "about": "z", "angle": 90 }] }`, the moves done in
/// order. The core keeps only the change they come to, and writes it as its
/// fewest moves ([`Turn::moves`]): one move in the first form, two in the
/// second. Anything else is refused when it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "TurnInFile")]
pub struct Turn {
    pub(crate) way: Way,
    /// Where the files of the stock after the turn, up to the next, are
    /// measured from in X and Y: the centre of a locator hole. None for the
    /// origin the stock has ([`crate::locate`]).
    pub origin: Option<crate::locate::TurnOrigin>,
}

/// How a turn turns the material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Way {
    /// By hand, by a change of lie: the rotation, in the machine's axes, of
    /// the material as it lies before the turn into how it lies after it.
    ByHand(Lie),
    /// On the 4th axis, to any angle: one of the 24 lies, or a slant
    /// ([`super::Lying::at`]).
    To(Angle),
}

/// How a turn of no change is written, since a turn has one move or more:
/// spun a quarter left and a quarter right again.
const NO_CHANGE: [Move; 2] = [Move { about: Axis::Z, angle: 90 }, Move { about: Axis::Z, angle: 270 }];

impl Serialize for Turn {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Some(to) = self.on_axis() {
            let mut out = serializer.serialize_struct("Turn", 1)?;
            out.serialize_field("to", &to)?;
            return out.end();
        }
        let fewest = self.moves();
        let moves: &[Move] = if fewest.is_empty() { &NO_CHANGE } else { &fewest };
        let mut out = serializer.serialize_struct("Turn", 3)?;
        match moves {
            [one] => {
                out.serialize_field("about", &one.about)?;
                out.serialize_field("angle", &one.angle)?;
            }
            _ => out.serialize_field("moves", moves)?,
        }
        match &self.origin {
            Some(origin) => out.serialize_field("origin", origin)?,
            None => out.skip_field("origin")?,
        }
        out.end()
    }
}

/// A turn as a file or the page may give it, before what is not built is
/// refused in words.
#[derive(Deserialize)]
struct TurnInFile {
    /// The axis and the angle are kept as they are written, so that one of
    /// another kind than it should be is refused in words: one written as
    /// `null` is there, as `null`, and is refused beside `moves` as any.
    #[serde(default, deserialize_with = "written")]
    about: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "written")]
    angle: Option<serde_json::Value>,
    /// The moves of a turn of more than one, in order, each `about` and
    /// `angle` alone.
    #[serde(default)]
    moves: Option<serde_json::Value>,
    /// The 4th axis's form: to an angle counted from how the bar first lay.
    #[serde(default, deserialize_with = "written")]
    to: Option<serde_json::Value>,
    #[serde(default)]
    origin: Option<serde_json::Value>,
    /// Every other field, refused in words: a later form of the turn is
    /// never read as the part of it this version knows, which would be a
    /// wrong lie.
    #[serde(flatten)]
    others: std::collections::BTreeMap<String, serde_json::Value>,
}

/// A field as it is written, `null` among the values: a field left out is
/// None by `default`, one written is Some, `null` too.
fn written<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(from).map(Some)
}

/// A move's axis as the file writes it, refused in words where it is not
/// `x`, `y` or `z`.
fn read_about(about: Option<&serde_json::Value>) -> Result<Axis, String> {
    match about.map(serde_json::Value::as_str) {
        Some(Some("x")) => Ok(Axis::X),
        Some(Some("y")) => Ok(Axis::Y),
        Some(Some("z")) => Ok(Axis::Z),
        Some(Some(other)) => Err(format!("a turn is about \"x\", \"y\" or \"z\", not \"{other}\"")),
        Some(None) => Err("a turn is about \"x\", \"y\" or \"z\", written as text".into()),
        None => Err("a turn says the axis it goes about: \"x\", \"y\" or \"z\"".into()),
    }
}

/// A move's angle as the file writes it, refused in words where it is not
/// 90, 180 or 270 degrees.
fn read_angle(angle: Option<&serde_json::Value>) -> Result<u16, String> {
    match angle.map(serde_json::Value::as_f64) {
        Some(Some(angle)) if angle == 90.0 => Ok(90),
        Some(Some(angle)) if angle == 180.0 => Ok(180),
        Some(Some(angle)) if angle == 270.0 => Ok(270),
        Some(Some(angle)) => Err(format!(
            "a turn by {} degrees is not built: by hand the material is turned by 90, 180 or 270 degrees",
            said(angle)
        )),
        Some(None) => Err("a turn's angle is a number of degrees, as 90, 180 or 270, not text or anything else".into()),
        None => Err("a turn says its angle: 90, 180 or 270 degrees".into()),
    }
}

/// The moves of a turn of more than one as the file writes them, refused in
/// words where they are not a list of one move or more, each `about` and
/// `angle` alone.
fn read_moves(moves: &serde_json::Value) -> Result<Vec<Move>, String> {
    let Some(list) = moves.as_array() else {
        return Err("a turn's \"moves\" is a list of moves, each { \"about\": \"x\", \"y\" or \"z\", \"angle\": 90, 180 or 270 }".into());
    };
    if list.is_empty() {
        return Err("a turn's \"moves\" holds one move or more: a turn with no move is not read".into());
    }
    list.iter()
        .enumerate()
        .map(|(k, one)| {
            let Some(fields) = one.as_object() else {
                return Err(format!("move {} of a turn is {{ \"about\": \"x\", \"y\" or \"z\", \"angle\": 90, 180 or 270 }}", k + 1));
            };
            let others: Vec<String> = fields.keys().filter(|f| !matches!(f.as_str(), "about" | "angle")).map(|f| format!("\"{f}\"")).collect();
            if !others.is_empty() {
                return Err(format!(
                    "move {} of a turn has \"about\" and \"angle\" alone, not {}: a move of a form this app does not know is not read",
                    k + 1,
                    others.join(" or ")
                ));
            }
            Ok(Move { about: read_about(fields.get("about"))?, angle: read_angle(fields.get("angle"))? })
        })
        .collect()
}

/// A turn on the 4th axis as the file writes it, refused in words where
/// anything stands beside its angle, or the angle is no number.
fn read_to(to: &serde_json::Value, file: &TurnInFile) -> Result<Turn, String> {
    if file.about.is_some() || file.angle.is_some() || file.moves.is_some() {
        return Err("a turn has \"to\", an angle on the 4th axis, or \"about\" and \"angle\" or \"moves\", by hand, not both".into());
    }
    let Some(degrees) = to.as_f64() else {
        return Err("a turn's \"to\" is a number of degrees, as 90, not text or anything else".into());
    };
    if file.origin.as_ref().is_some_and(|origin| !origin.is_null()) {
        return Err("a turn on the 4th axis takes no origin on a locator hole: files there are measured from the axis".into());
    }
    let others: Vec<String> = file.others.keys().filter(|k| *k != "type").map(|k| format!("\"{k}\"")).collect();
    if !others.is_empty() {
        return Err(format!(
            "a turn on the 4th axis has \"to\" alone, not {}: a turn of a form this app does not know is not read",
            others.join(" or ")
        ));
    }
    Turn::to(degrees)
}

impl TryFrom<TurnInFile> for Turn {
    type Error = String;

    fn try_from(file: TurnInFile) -> Result<Self, String> {
        // Written as null beside a turn by hand it says nothing, as it
        // always did.
        let by_hand = file.about.is_some() || file.angle.is_some() || file.moves.is_some();
        if let Some(to) = file.to.as_ref().filter(|to| !(by_hand && to.is_null())) {
            return read_to(to, &file);
        }
        let turn = match &file.moves {
            Some(moves) => {
                if file.about.is_some() || file.angle.is_some() {
                    return Err("a turn has \"moves\", or \"about\" and \"angle\" for one move, not both".into());
                }
                let moves = read_moves(moves)?;
                let origin = crate::locate::TurnOrigin::read(file.origin.as_ref())?;
                Turn { origin, ..Turn::of_moves(&moves) }
            }
            None => {
                // Alone, a null axis or angle is none said.
                let given = |v: &Option<serde_json::Value>| v.as_ref().filter(|v| !v.is_null()).cloned();
                let about = read_about(given(&file.about).as_ref())?;
                let origin = crate::locate::TurnOrigin::read(file.origin.as_ref())?;
                let angle = read_angle(given(&file.angle).as_ref())?;
                Turn { origin, ..Turn::by(about, angle) }
            }
        };
        if turn.origin.is_some() && !turn.is_over() {
            return Err("only a turn over, about X or Y by 180 degrees, takes its origin on a locator hole".into());
        }
        // The step's kind, where it is handed on with the turn's own fields.
        let others: Vec<String> = file.others.keys().filter(|k| *k != "type").map(|k| format!("\"{k}\"")).collect();
        if !others.is_empty() {
            return Err(format!(
                "a turn has \"about\" and \"angle\", or \"moves\", and \"origin\" alone, not {}: a turn of a form this app does not know is not read",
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
        Turn::by(about, 180)
    }

    /// A turn by hand of one move, about `about` by `angle` degrees, 90, 180
    /// or 270.
    pub fn by(about: Axis, angle: u16) -> Turn {
        Turn::of_moves(&[Move { about, angle }])
    }

    /// The turn that `moves` make, done in order, each about the machine's
    /// axis as the material lies when that move is made.
    pub fn of_moves(moves: &[Move]) -> Turn {
        Turn { way: Way::ByHand(moves.iter().fold(Lie::FIRST, |lie, m| lie.moved(*m))), origin: None }
    }

    /// The turn that takes the material from lying as `from` to lying as
    /// `to`.
    pub fn between(from: Lie, to: Lie) -> Turn {
        Turn { way: Way::ByHand(from.change_to(to)), origin: None }
    }

    /// The turn on the 4th axis to `degrees`, counted from how the bar first
    /// lay, right-handed about X. Refused in words where it is no number.
    pub fn to(degrees: f64) -> Result<Turn, String> {
        let angle = Angle::of(degrees).ok_or("a turn's \"to\" is a number of degrees")?;
        Ok(Turn { way: Way::To(angle), origin: None })
    }

    /// The angle a turn on the 4th axis goes to; None for a turn by hand.
    pub fn on_axis(self) -> Option<Angle> {
        match self.way {
            Way::ByHand(_) => None,
            Way::To(angle) => Some(angle),
        }
    }

    /// The change of lie the turn comes to: the material as it lies before
    /// it turned into how it lies after, as a lie of the first. A turn on
    /// the axis comes to another from each lie ([`Turn::moves_from`]): its
    /// change here is from how the bar first lay. One to a slant comes to
    /// none of the 24 and makes no change here: how the bar then lies is
    /// [`super::Lying::turned`].
    pub fn change(self) -> Lie {
        match self.way {
            Way::ByHand(change) => change,
            Way::To(angle) => angle.lie().unwrap_or(Lie::FIRST),
        }
    }

    /// The fewest moves that make the turn, in order ([`super::moves::fewest`]):
    /// none for a turn of no change, never more than two. Of a turn on the
    /// axis, from how the bar first lay.
    pub fn moves(self) -> Vec<Move> {
        super::moves::fewest(self.change())
    }

    /// The fewest moves that make the turn from the material lying as
    /// `before`.
    pub fn moves_from(self, before: Lie) -> Vec<Move> {
        super::moves::fewest(before.change_to(before.turned(self)))
    }

    /// For one turn over, about X or Y by 180 degrees, the axis it goes
    /// about; None for every other turn. Pin holes are mirrored about its
    /// line, and only it takes its origin on a locator hole. None for a turn
    /// on the 4th axis.
    pub fn over_about(self) -> Option<Axis> {
        if self.on_axis().is_some() {
            return None;
        }
        match self.moves().as_slice() {
            [Move { about: about @ (Axis::X | Axis::Y), angle: 180 }] => Some(*about),
            _ => None,
        }
    }

    /// Whether it turns the material over: one turn about X or Y by 180
    /// degrees, so that the face underneath comes up with the edges where
    /// they lay or end for end.
    pub fn is_over(self) -> bool {
        self.over_about().is_some()
    }

    /// Whether it keeps every edge along X and Y where it lay or turns it
    /// end for end: a turn over, a spin half round, or no change. Not a
    /// quarter turn, onto an edge or spun a quarter on the bed. Never said of
    /// a turn on the 4th axis, which hangs on how the bar lay before.
    pub fn keeps_the_axes(self) -> bool {
        self.on_axis().is_none() && self.change().plan_flips().is_some()
    }

    /// The turn in words, as its step says it, of the material as it lies
    /// before the turn: "turned over about Y", "turned a quarter about X: the
    /// edge at the back comes up", "spun a quarter on the bed: the edge on the
    /// right goes to the back"; of two moves, each, the second after "then".
    /// Never the angle alone. Of a turn of no change, that the material lies
    /// as it lay. Of a turn on the 4th axis, the angle: "turned to 90°".
    pub fn words(self) -> String {
        if let Some(to) = self.on_axis() {
            return format!("turned to {to}");
        }
        let moves = self.moves();
        if moves.is_empty() {
            return "turned by hand and back: the material lies as it lay".to_string();
        }
        moves.iter().map(|m| m.plain_words()).collect::<Vec<_>>().join(", then ")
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

    /// [`Face::words`], and `on_axis` of the side of a bar: none of its four
    /// is an edge.
    pub(crate) fn words_held(self, on_axis: bool) -> &'static str {
        match self {
            Face::Back if on_axis => "the back face",
            Face::Front if on_axis => "the front face",
            face => face.words(),
        }
    }

    /// The six, in the order a tie between them is settled by
    /// ([`super::nearest`]).
    pub const ALL: [Face; 6] = [Face::Top, Face::Bottom, Face::Front, Face::Right, Face::Back, Face::Left];

    /// The direction the face looks out to, as the material first lay.
    pub fn out(self) -> [i8; 3] {
        match self {
            Face::Top => [0, 0, 1],
            Face::Bottom => [0, 0, -1],
            Face::Front => [0, -1, 0],
            Face::Right => [1, 0, 0],
            Face::Back => [0, 1, 0],
            Face::Left => [-1, 0, 0],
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
    /// None of the 24 is a slant: a turn to one leaves it as it is here, and
    /// where a list may hold one [`super::Lying::turned`] is asked.
    pub fn turned(self, turn: Turn) -> Lie {
        match turn.way {
            Way::ByHand(change) => self.then(change),
            // To an angle, however it lay: a bar on the axis is turned about
            // X alone, from how it first lay.
            Way::To(angle) => angle.lie().unwrap_or(self),
        }
    }

    /// The material as it lies once the move `m` is made as it lies now.
    pub fn moved(self, m: Move) -> Lie {
        self.then(Lie { m: m.rotation() })
    }

    /// The lie `change`, a rotation in the machine's axes, done after this
    /// one.
    fn then(self, change: Lie) -> Lie {
        let r = change.m;
        let mut m = [[0i8; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| r[i][k] * self.m[k][j]).sum();
            }
        }
        Lie { m }
    }

    /// The change that takes the material from lying as this to lying as
    /// `to`: `self.then(change) == to`.
    pub fn change_to(self, to: Lie) -> Lie {
        self.inverse().then(to)
    }

    /// The lie whose rotation is `m`, row by row, where `m` is one of the 24:
    /// each row and each column one ±1, turning without mirroring. None for
    /// any other.
    pub fn of_rotation(m: [[i8; 3]; 3]) -> Option<Lie> {
        let ones = |v: [i8; 3]| v.iter().all(|x| (-1..=1).contains(x)) && v.iter().map(|x| x.unsigned_abs()).sum::<u8>() == 1;
        let columns = [0, 1, 2].map(|j| [m[0][j], m[1][j], m[2][j]]);
        if !m.iter().all(|row| ones(*row)) || !columns.iter().all(|c| ones(*c)) {
            return None;
        }
        let a = m.map(|r| r.map(i32::from));
        let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
        (det == 1).then_some(Lie { m })
    }

    /// The rotation, row by row.
    pub fn rotation(self) -> [[i8; 3]; 3] {
        self.m
    }

    /// The face of the material as it first lay that faces `d` now, one of
    /// the six directions along the machine's axes.
    pub fn face_at(self, d: [i8; 3]) -> Face {
        // The inverse of a rotation is its transpose.
        let m = self.m;
        Face::facing([0, 1, 2].map(|j| (0..3).map(|i| m[i][j] * d[i]).sum()))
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
