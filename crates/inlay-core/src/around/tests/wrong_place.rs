//! What would fail on a wrong place along the bar.

use super::*;
use crate::axis::{module_of, tests::run::turned_bar, InFile};
use crate::gcode::interpret_on_axis;

/// Which cells along the bar stand lower than they did.
fn lowered(fresh: &Around, stock: &Around) -> Vec<f64> {
    let nx = stock.map().nx;
    let lower = |i: &usize| (0..stock.map().ny).any(|row| stock.at(*i, row) < fresh.at(*i, row));
    (0..nx).filter(lower).map(|i| stock.map().centre(i, 0)[0]).collect()
}

#[test]
fn a_cut_at_thirty_lowers_the_bar_thirty_from_its_start() {
    let (fresh, stock) = cut(ROUND, 100.0, 0.1, &ToolProfile::flat(6.0), &[turned([30.0, 0.0, 4.0], 0.0, 90.0)]);
    let cells = lowered(&fresh, &stock);
    // None at the mirror place, 70, nor anywhere else.
    assert!((cells[0] - 27.05).abs() < 0.01 && (cells[cells.len() - 1] - 32.95).abs() < 0.01, "{cells:?}");
    assert_eq!(cells.len(), 60);
}

/// The same place as a file says it, its X0 by the headstock and the jaws'
/// stretch in it, read back into the frame the stock counts in.
#[test]
fn a_file_s_cut_is_taken_where_it_lies_on_the_bar() {
    let mut p = turned_bar(Vec::new());
    p.machine.axis.get_or_insert_default().jaws_face = Some(41.5);
    if let crate::axis::Held::Axis(bar) = &mut p.base.held {
        bar.in_chuck = Some(12.0);
    }
    let file = InFile::of(&p).unwrap().unwrap();
    let size = crate::views::size_of(&p);
    let (zero, travel) = (file.zero(size), file.travel(5.0));
    assert_eq!(zero[0], 12.0 - 41.5);
    let x = 30.0 - zero[0];
    let text = format!(
        "G90 G94\nG21\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T1\nS12000 M3\nG0 A0.000\nG0 X{x:.3}\nG0 Y0.000\nG0 Z{travel:.3}\n\
         G93\nG1 Z4.000 F6.000\nG1 A90.000 F1.000\nG94\nG0 Z{travel:.3}\nM5\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nG28\nM30\n"
    );
    // Y and Z from the axis, X from the bar's low end.
    let read = interpret_on_axis(&text, [zero[0], 0.0, 0.0], travel).unwrap();
    let mut stands = 0.0;
    let mut strokes = Vec::new();
    for s in read.segments.iter().filter(|s| !s.rapid) {
        strokes.push(Stroke::of(s, stands, module_of(&p).a_sign));
        stands = s.turns.map_or(stands, |[_, end]| end);
    }
    assert_eq!(strokes.len(), 2);
    let (fresh, stock) = cut(Shape::of(&p).unwrap(), size[0], 0.1, &ToolProfile::flat(6.0), &strokes);
    let cells = lowered(&fresh, &stock);
    assert!((cells[0] - 27.05).abs() < 0.01 && (cells[cells.len() - 1] - 32.95).abs() < 0.01, "{cells:?}");
    assert!((stock.distance(30.0, 45.0).unwrap() - 4.0).abs() < 2e-3);
}
