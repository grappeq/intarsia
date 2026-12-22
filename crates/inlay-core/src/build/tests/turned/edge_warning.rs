//! What a step's own warning says of where it cuts into a part: with an
//! edge up, the place and the edge whose page it is on; with the face first
//! up or the one underneath up, the place alone, in the drawing's frame.
//! The block of [`super::through_a_list`], its hole drilled 0.3 mm past its
//! floor, a test a side.

use super::super::tied_drill_chamfer::tied_drilling;
use super::edge_lists::{hole_of, standing, turned_block};
use super::through_a_list::{placing, plate, taken_on_edges, turn, AT, LIFT, OVER, WHOLE};
use crate::project::{PlacedModel, Step, Up};
use crate::turn::tests::edges::{block, HOLE};
use crate::turn::{Axis, Face};

/// The hole drilled 0.3 past its floor from `face`, brought up by `turns`,
/// in material `size` large: the drilling's one warning of it is the whole
/// sentence, `page` after its place, and the place is at the hole as that
/// face's shapes have it.
fn says(size: [f64; 3], placed: &PlacedModel, face: Face, turns: Vec<Step>, page: &str) {
    let mut p = plate(size, placed, &[face], OVER, Vec::new());
    let (hole, middle) = hole_of(&p, face);
    let mut drill = tied_drilling("drill", vec![hole], "t-drill5");
    drill.from_model.as_mut().unwrap().depths.insert(hole, HOLE[3] + 0.3);
    p.steps = turns;
    p.steps.push(drill);
    p.validate().unwrap();
    assert_eq!(crate::turn::lies(&p).last().unwrap().up(), face);
    let t = taken_on_edges(&p, placed);
    let went = t.steps.last().unwrap();
    assert!(went.errors.is_empty(), "{:?}", went.errors);
    let cut = went.against[0].cut_into.expect("the cut into the part");
    assert!((cut.at[0] - middle[0]).abs() < HOLE[2] && (cut.at[1] - middle[1]).abs() < HOLE[2], "{cut:?} against the hole at {middle:?}");
    let said: Vec<&String> = went.warnings.iter().filter(|w| w.starts_with("Cuts into the part")).collect();
    assert_eq!(said.len(), 1, "{:?}", went.warnings);
    // As the numbers are said: no zeros at the end.
    let short = |v: f64, n: i32| ((v * 10f64.powi(n)).round() / 10f64.powi(n)).to_string();
    let want = format!(
        "Cuts into the part \"block.step\": up to {} mm deep, the deepest at X {} Y {} mm{page}, over about {} mm².",
        short(cut.most, 2),
        short(cut.at[0], 1),
        short(cut.at[1], 1),
        short(cut.area, if cut.area >= 10.0 { 0 } else { 1 }),
    );
    // What is typed past the part's own depth is said after it.
    assert!(said[0] == &want || said[0].starts_with(&format!("{want} ")), "{} is not {want}", said[0]);
    assert_eq!(said[0].matches("as it stands").count(), usize::from(!page.is_empty()), "{}", said[0]);
}

#[test]
fn from_the_front_edge() {
    says(WHOLE, &placing(AT, LIFT), Face::Front, vec![turn("up", Axis::X, 270)], " on the front edge as it stands");
}

/// Spun on the bed with the edge up: the place stays on the edge's page.
#[test]
fn from_the_front_edge_spun() {
    says(WHOLE, &placing(AT, LIFT), Face::Front, vec![turn("up", Axis::X, 270), turn("spin", Axis::Z, 90)], " on the front edge as it stands");
}

fn from_edge(face: Face, page: &str) {
    let (turned, at, up, _) = standing(face);
    says(WHOLE, &turned_block(turned, at), face, vec![turn("up", up.0, up.1)], page);
}

#[test]
fn from_the_right_edge() {
    from_edge(Face::Right, " on the right edge as it stands");
}

#[test]
fn from_the_back_edge() {
    from_edge(Face::Back, " on the back edge as it stands");
}

#[test]
fn from_the_left_edge() {
    from_edge(Face::Left, " on the left edge as it stands");
}

/// Material thick enough for the block on its end, its hole in a face.
const THICK: [f64; 3] = [60.0, 44.0, 22.0];

/// The block on its end with `up` up, lifted `lift`.
fn on_end(up: Up, lift: f64) -> PlacedModel {
    crate::parts::sized(&block(), &PlacedModel { up, ..placing([12.3, 9.0], lift) })
}

#[test]
fn from_the_face_first_up_the_place_alone() {
    says(THICK, &on_end(Up::MinusY, THICK[2] - 20.25), Face::Top, Vec::new(), "");
}

#[test]
fn from_the_face_underneath_the_place_alone() {
    says(THICK, &on_end(Up::PlusY, 0.0), Face::Bottom, vec![turn("over", Axis::Y, 180)], "");
}
