//! The moves of a turn by hand: what the operator does, a quarter or a half
//! turn about one of the machine's axes at a time, and in the operator's
//! words.
//!
//! A turn is kept as the change of lie it comes to ([`super::Turn`]); it is
//! said and written as its fewest moves ([`fewest`]): none for no change,
//! one where one move makes it, else two. Where two ways are as short, the
//! one taken is always the same: first the face that ends up is brought up,
//! by the one tip or roll that brings it, or for the face underneath by a
//! turn over left to right (about Y); then the material is spun on the bed
//! to bring the right face to the front.
//!
//! Each move says what it brings up or to the front by the names of the
//! faces as the material first lay ([`super::Face::words`]), worked out from how it
//! lies before the move: "Tip it away: the front edge comes up." The nine:
//!
//! | Move | About | Words |
//! |---|---|---|
//! | tip away | X by 270 | the face at the front comes up |
//! | tip toward you | X by 90 | the face at the back comes up |
//! | roll left | Y by 270 | the face on the right comes up |
//! | roll right | Y by 90 | the face on the left comes up |
//! | turn over, front to back | X by 180 | the face underneath comes up |
//! | turn over, left to right | Y by 180 | the face underneath comes up |
//! | spin a quarter left | Z by 90 | the face on the left comes to the front |
//! | spin a quarter right | Z by 270 | the face on the right comes to the front |
//! | spin half round | Z by 180 | the face at the back comes to the front |

use serde::Serialize;

use super::{Axis, Lie, Lying};
use crate::axis::BarShape;

/// One move of a turn by hand: about the machine's axis `about`, as the
/// material lies when it is made, by `angle` degrees, 90, 180 or 270,
/// right-handed. As the file writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Move {
    pub about: Axis,
    pub angle: u16,
}

/// The directions of the machine: up, down, to the front, to the back, to
/// the left and to the right.
const UP: [i8; 3] = [0, 0, 1];
const DOWN: [i8; 3] = [0, 0, -1];
const FRONT: [i8; 3] = [0, -1, 0];
const BACK: [i8; 3] = [0, 1, 0];
const LEFT: [i8; 3] = [-1, 0, 0];
const RIGHT: [i8; 3] = [1, 0, 0];

impl Move {
    /// The nine moves, about X, Y and Z, each by 90, 180 and 270.
    pub const ALL: [Move; 9] = [
        Move { about: Axis::X, angle: 90 },
        Move { about: Axis::X, angle: 180 },
        Move { about: Axis::X, angle: 270 },
        Move { about: Axis::Y, angle: 90 },
        Move { about: Axis::Y, angle: 180 },
        Move { about: Axis::Y, angle: 270 },
        Move { about: Axis::Z, angle: 90 },
        Move { about: Axis::Z, angle: 180 },
        Move { about: Axis::Z, angle: 270 },
    ];

    /// The rotation the move makes, of directions in the frame of the
    /// material as it lies before it: right-handed about the machine's axis.
    /// A quarter turn's cosine and sine are whole numbers, so it is exact.
    pub(crate) fn rotation(self) -> [[i8; 3]; 3] {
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

    /// The move in the operator's words, of the material lying as `before`:
    /// what it does, and what comes up or to the front, by the names of the
    /// faces as the material first lay. "Tip it away: the front edge comes
    /// up." "Spin it a quarter left: the left edge comes to the front."
    pub fn words(self, before: Lie) -> String {
        let at = |d: [i8; 3]| before.face_at(d).words();
        match (self.about, self.angle) {
            (Axis::X, 270) => format!("Tip it away: {} comes up.", at(FRONT)),
            (Axis::X, 90) => format!("Tip it toward you: {} comes up.", at(BACK)),
            (Axis::X, _) => format!("Turn it over, front to back: {} comes up.", at(DOWN)),
            (Axis::Y, 270) => format!("Roll it left: {} comes up.", at(RIGHT)),
            (Axis::Y, 90) => format!("Roll it right: {} comes up.", at(LEFT)),
            (Axis::Y, _) => format!("Turn it over, left to right: {} comes up.", at(DOWN)),
            (Axis::Z, 90) => format!("Spin it a quarter left: {} comes to the front.", at(LEFT)),
            (Axis::Z, 270) => format!("Spin it a quarter right: {} comes to the front.", at(RIGHT)),
            (Axis::Z, _) => format!("Spin it half round: {} comes to the front.", at(BACK)),
        }
    }

    /// The move in words that name edges by where they are, as a turn of one
    /// move has always said itself: "turned over about Y", "turned a quarter
    /// about X: the edge at the back comes up".
    pub(crate) fn plain_words(self) -> &'static str {
        match (self.about, self.angle) {
            (Axis::X, 180) => "turned over about X",
            (Axis::Y, 180) => "turned over about Y",
            (Axis::X, 90) => "turned a quarter about X: the edge at the back comes up",
            (Axis::X, _) => "turned a quarter about X: the edge at the front comes up",
            (Axis::Y, 90) => "turned a quarter about Y: the edge on the left comes up",
            (Axis::Y, _) => "turned a quarter about Y: the edge on the right comes up",
            (Axis::Z, 90) => "spun a quarter on the bed: the edge on the right goes to the back",
            (Axis::Z, 180) => "spun half round on the bed: the edge on the right goes to the left",
            (Axis::Z, _) => "spun a quarter on the bed: the edge on the right goes to the front",
        }
    }
}

/// The fewest moves that make the change of lie `change` (the rotation of
/// the material as it lies before into how it lies after, in the machine's
/// axes), in order: none for no change, one where one move makes it, else
/// two: the move about X or Y that brings up the face that ends up, or for
/// the face underneath the turn over about Y, then a spin about Z.
pub fn fewest(change: Lie) -> Vec<Move> {
    if change == Lie::FIRST {
        return Vec::new();
    }
    if let Some(one) = Move::ALL.into_iter().find(|m| Lie::FIRST.moved(*m) == change) {
        return vec![one];
    }
    let first = bringing_up(change.face_at(UP).out()).expect("a change no spin makes brings another face up");
    let spin = Lie::FIRST.moved(first).change_to(change);
    let then = Move::ALL
        .into_iter()
        .find(|m| m.about == Axis::Z && Lie::FIRST.moved(*m) == spin)
        .expect("once the face that ends up is up, a spin on the bed makes the rest");
    vec![first, then]
}

/// The one move that brings up the face of the material that faces `d` now,
/// a direction along the machine's axes: tipped or rolled up, or for the
/// face underneath turned over left to right (about Y). None for the face
/// up already.
pub fn bringing_up(d: [i8; 3]) -> Option<Move> {
    let by = |about: Axis, angle: u16| Some(Move { about, angle });
    match d {
        FRONT => by(Axis::X, 270),
        BACK => by(Axis::X, 90),
        RIGHT => by(Axis::Y, 270),
        LEFT => by(Axis::Y, 90),
        DOWN => by(Axis::Y, 180),
        _ => None,
    }
}

/// Where the material ends up, lying as `lie`, by the names of its faces as
/// it first lay: "Up: the front edge. At the front: the face first
/// underneath."
pub fn ends(lie: Lie) -> String {
    format!("Up: {}. At the front: {}.", lie.up().words(), lie.front().words())
}

/// A move as the page and an agent read it: as the file writes it, and in
/// words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MoveSaid {
    pub about: Axis,
    pub angle: u16,
    pub words: String,
}

/// The moves `moves`, made in order from the material lying as `before`,
/// each with its words.
pub fn said(before: Lie, moves: &[Move]) -> Vec<MoveSaid> {
    let mut lie = before;
    moves
        .iter()
        .map(|m| {
            let words = m.words(lie);
            lie = lie.moved(*m);
            MoveSaid { about: m.about, angle: m.angle, words }
        })
        .collect()
}

/// A turn as the page and an agent read it: its fewest moves in order, as
/// the file writes them and in words, and where the material ends up. With
/// no move, `ends` says that the material lies as it lay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TurnSaid {
    pub moves: Vec<MoveSaid>,
    pub ends: String,
}

impl TurnSaid {
    /// The turn `turn`, made from the material lying as `before`.
    pub fn of(before: Lie, turn: super::Turn) -> TurnSaid {
        let moves = said(before, &turn.moves_from(before));
        let after = before.turned(turn);
        let ends = if moves.is_empty() { format!("The material lies as it lay. {}", ends(after)) } else { ends(after) };
        TurnSaid { moves, ends }
    }

    /// As [`TurnSaid::of`], of a bar whose section is `shape`, from a lie or
    /// a slant to either. To a slant and from one no move by hand turns it.
    pub fn from_lying(before: Lying, turn: super::Turn, shape: BarShape) -> TurnSaid {
        let after = before.turned(turn);
        if let (Lying::Lie(before), Lying::Lie(_)) = (before, after) {
            return TurnSaid::of(before, turn);
        }
        let ends = after.ends(shape);
        TurnSaid { moves: Vec::new(), ends: if after == before { format!("The material lies as it lay. {ends}") } else { ends } }
    }
}

/// The lines of a file's header that say how the material lies on side
/// `side` (its name, as "side 3") where the lie is not one the turns over
/// and the half spin reach: the side, where the material ends up, and the
/// moves of the turn that began the side, from `from` (the side before, as
/// "side 2") lying as `before`, numbered in order. Short, for a controller
/// to show.
pub(crate) fn header(side: &str, from: &str, before: Lie, turn: super::Turn) -> Vec<String> {
    let said = TurnSaid::of(before, turn);
    let mut lines = vec![format!("{} up", crate::heights::capital(side)), ends(before.turned(turn))];
    if said.moves.is_empty() {
        lines.push(format!("Not turned from {from}: it lies as it lay"));
    } else {
        lines.push(format!("From {from}, turn it by hand:"));
        lines.extend(said.moves.iter().enumerate().map(|(k, m)| format!("{}. {}", k + 1, m.words)));
    }
    lines
}
