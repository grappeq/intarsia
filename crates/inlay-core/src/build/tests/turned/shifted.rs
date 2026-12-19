//! The files after a turn on a material that is not a whole number of cells
//! are those of the same list on a material of whole cells, moved by the
//! difference in size along each axis the turn reverses, line for line.
//!
//! Every side is cut on the one sheet of cells ([`crate::sheet`]): the
//! scenes draw every shape at the same place on both sizes, measured from
//! the corner the material first lay on, so after a turn that reverses an
//! axis each shape lies the difference in size `d` farther along it, and so
//! does the grid of the side up, cell for cell. The off size's grid starts
//! at `e = w - n · cell`, the whole size's at 0; its cell `i + m` lies `d`
//! past the whole size's cell `i`, where `m` is how many more cells the off
//! size has along that axis (`d = e + m · cell`). The stock after the turn is
//! then the whole size's moved by `d`, and so is every file built from it:
//! the same count of files and of lines, every coordinate moved by `d` to
//! within the thousandth the files round to, every other word the same.
//!
//! What does not move:
//!
//! - Where the last turn is measured from a locator hole (the scenes of
//!   locator holes), the work origin is that hole, which moves by `d` with
//!   the shapes: the files are the whole size's with nothing moved, but for
//!   where they say the hole lies from the stock's edges, which is `d`
//!   farther along each axis the turn reverses.
//! - The second file of an inlay, its plug, is cut on a board of its own,
//!   not on the material: it is the whole size's with nothing moved.
//!
//! One case holds less: the pocket of only what is left, turned about X then
//! about Y. The outline of what is left is traced along the cells' edges and
//! its stairs smoothed within half a cell; a stair has many corners at the
//! same distance from the line drawn through it, and which are kept is
//! decided by the last bits of their numbers, which on the off size are
//! `e + k · cell`, not `k · cell + d`. About X then about Y both axes carry
//! such bits, and here some go the other way: the pocket's lines are not the
//! same lines. What holds there: the steps before it in the file are the
//! same line for line, and every point of its moves lies within a quarter
//! of a cell ([`NEAR`]) of the whole size's moves, moved by `d`, and every
//! point of those within as much of its own (0.011 mm at most is found, on
//! cells of 0.05 mm).

use super::scenes::{scene, Scene, KINDS};
use super::{Over, Size};
use crate::build::Built;
use crate::timeline::{timeline_given, Cache, Timeline};

/// Rounding allowed on a coordinate, mm: the files write them to a
/// thousandth, and a number moved by `d` may round the other way.
const ROUNDING: f64 = 0.001 + 1e-9;

/// The words a coordinate is written with.
const COORDINATES: [char; 6] = ['X', 'Y', 'Z', 'I', 'J', 'R'];

/// How near the moves of the pocket of only what is left, turned about X
/// then about Y, lie to the whole size's, mm: a quarter of a cell of 0.05.
const NEAR: f64 = 0.0125;

/// How a case's files after the turn are held against the whole size's.
struct Held {
    /// What each coordinate along X and along Y is moved by.
    shift: [f64; 2],
    /// What numbers in the words that say where things lie may differ by:
    /// the hole's distances from the edges, where the turn is measured from
    /// a locator hole.
    said: Vec<f64>,
}

/// Whether word `a` is word `b`, or both are numbers (with what follows
/// them, such as a comma, the same) that differ by one of `by`.
fn same_word(a: &str, b: &str, by: &[f64]) -> bool {
    if a == b {
        return true;
    }
    match (number_of(a), number_of(b)) {
        (Some((u, ra)), Some((v, rb))) => ra == rb && by.iter().any(|d| (u - v - d).abs() < 0.005),
        _ => false,
    }
}

/// The number a word begins with, and what follows it.
fn number_of(w: &str) -> Option<(f64, &str)> {
    let end = w.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(w.len());
    w[..end].parse::<f64>().ok().map(|v| (v, &w[end..]))
}

/// Where `a`, a line of the off size's file, differs from `b`, the whole
/// size's, held as `held` has it: None where it does not. Each word of a
/// move is a letter and a number; its coordinates may differ by
/// [`ROUNDING`], every other word is the same text. A comment says the same
/// words, the numbers of where things lie as `held.said` allows.
fn differs(a: &str, b: &str, held: &Held) -> Option<String> {
    let (wa, wb): (Vec<&str>, Vec<&str>) = (a.split_whitespace().collect(), b.split_whitespace().collect());
    let wrong = || Some(format!("{a:?} against {b:?} moved by {:?}", held.shift));
    if wa.len() != wb.len() {
        return wrong();
    }
    if a.starts_with('(') || a.starts_with(';') {
        return (!wa.iter().zip(&wb).all(|(x, y)| same_word(x, y, &held.said))).then(wrong).flatten();
    }
    for (x, y) in wa.iter().zip(&wb) {
        let letter = x.chars().next().unwrap_or(' ');
        let numbers = (x[letter.len_utf8()..].parse::<f64>(), y.get(letter.len_utf8()..).map(str::parse::<f64>));
        match numbers {
            (Ok(u), Some(Ok(v))) if COORDINATES.contains(&letter) && y.starts_with(letter) => {
                let moved = match letter {
                    'X' => v + held.shift[0],
                    'Y' => v + held.shift[1],
                    _ => v,
                };
                if (u - moved).abs() > ROUNDING {
                    return wrong();
                }
            }
            _ if x != y => return wrong(),
            _ => {}
        }
    }
    None
}

/// Where the off size's file differs from the whole size's held as `held`
/// has it: what it says before cutting, its warnings and its notes the same
/// words, and its G-code, up to line `upto`, line for line as [`differs`]
/// has it.
fn file_differs(name: &str, off: &Built, whole: &Built, held: &Held, upto: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (what, a, b) in [("before", &off.before, &whole.before), ("warnings", &off.warnings, &whole.warnings), ("notes", &off.notes, &whole.notes)] {
        let same = a.len() == b.len() && a.iter().zip(b).all(|(x, y)| differs(&format!("({x})"), &format!("({y})"), held).is_none());
        if !same {
            out.push(format!("{name}: its {what} differ: {a:?} against {b:?}"));
        }
    }
    let (la, lb): (Vec<&str>, Vec<&str>) = (off.gcode.lines().collect(), whole.gcode.lines().collect());
    if upto == usize::MAX && la.len() != lb.len() {
        out.push(format!("{name}: {} lines against {}", la.len(), lb.len()));
    }
    let lines = la.iter().zip(&lb).take(upto).enumerate();
    out.extend(lines.filter_map(|(k, (a, b))| differs(a, b, held).map(|d| format!("{name} line {}: {d}", k + 1))));
    out
}

/// How far point `p` lies from the piece from `a` to `b`.
fn off_the_piece(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let t = if l == 0.0 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / l).clamp(0.0, 1.0) };
    let q = [a[0] + t * d[0] - p[0], a[1] + t * d[1] - p[1], a[2] + t * d[2] - p[2]];
    (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt()
}

/// The farthest any end of a move of `a` from line `from` on lies from the
/// moves of `b` from line `b_from` on, moved by `shift`, mm: arcs as the
/// file is read back, in short straight pieces.
fn farthest(a: &Built, from: usize, b: &Built, b_from: usize, shift: [f64; 2]) -> f64 {
    let moved = |p: [f64; 3]| [p[0] + shift[0], p[1] + shift[1], p[2]];
    let pieces: Vec<([f64; 3], [f64; 3])> =
        b.interpreted.segments.iter().filter(|s| s.line as usize >= b_from).map(|s| (moved(s.from), moved(s.to))).collect();
    let ends = a.interpreted.segments.iter().filter(|s| s.line as usize >= from).flat_map(|s| [s.from, s.to]);
    ends.map(|p| pieces.iter().map(|&(x, y)| off_the_piece(p, x, y)).fold(f64::INFINITY, f64::min)).fold(0.0, f64::max)
}

/// The line a step's moves begin at, counted from 1: its comment's.
fn line_of_step(built: &Built, step: &str) -> usize {
    let at = built.gcode.lines().position(|l| l.starts_with("(Step ") && l.ends_with(&format!(": {step})")));
    at.unwrap_or_else(|| panic!("no step {step} in {}", built.file_name)) + 1
}

/// The list of a case taken through, with no check.
fn taken(kind: &str, size: Size, over: Over) -> (crate::project::Project, Timeline) {
    let Scene { p, parts, .. } = scene(kind, size, over);
    let t = timeline_given(&p, &mut Cache::default(), None, &parts).unwrap_or_else(|e| panic!("{e:?}"));
    (p, t)
}

/// Every file of side 2 and after of the off size's list, against the
/// whole size's held as the module says. Says each thing that differs.
fn after_the_turn(kind: &str, over: Over) -> Vec<String> {
    let ((off_p, off), (whole_p, whole)) = (taken(kind, Size::Off, over), taken(kind, Size::Whole, over));
    let ([wo, ho, _], [ww, hw, _]) = (crate::views::size_of(&off_p), crate::views::size_of(&whole_p));
    let (lies, sides) = (crate::turn::lies(&off_p), crate::turn::side_numbers(&off_p));
    let from_a_hole = kind == "locate";
    let held_of = |step_id: &str| {
        let at = off_p.steps.iter().position(|s| s.id == step_id).unwrap();
        let (x, y) = lies[at].plan_flips().unwrap();
        let moved = [if x { wo - ww } else { 0.0 }, if y { ho - hw } else { 0.0 }];
        let held = match from_a_hole {
            true => Held { shift: [0.0; 2], said: moved.into_iter().filter(|d| *d != 0.0).collect() },
            false => Held { shift: moved, said: Vec::new() },
        };
        (sides[at], held)
    };
    let mut out = Vec::new();
    if off.files.len() != whole.files.len() || off.parts.len() != whole.parts.len() {
        out.push(format!("{} files and {} parts against {} and {}", off.files.len(), off.parts.len(), whole.files.len(), whole.parts.len()));
    }
    let mut compared = 0;
    for (n, (a, b)) in off.files.iter().zip(&whole.files).enumerate() {
        let (side, held) = held_of(&a.step_ids[0]);
        if side == 1 {
            continue;
        }
        let name = format!("file {} of side {side}", n + 1);
        if a.step_ids != b.step_ids || a.errors != b.errors || a.complete != b.complete {
            out.push(format!("{name}: its steps, errors or whether it is complete differ"));
        }
        match (&a.built, &b.built) {
            (Some(x), Some(y)) if kind == "rest" && over == Over::XThenY => {
                let (from, b_from) = (line_of_step(x, "rest"), line_of_step(y, "rest"));
                out.extend(file_differs(&name, x, y, &held, from - 1));
                if from != b_from {
                    out.push(format!("{name}: the pocket of what is left begins at line {from} against {b_from}"));
                }
                let back = [-held.shift[0], -held.shift[1]];
                let (there, back) = (farthest(x, from, y, b_from, held.shift), farthest(y, b_from, x, from, back));
                if there > NEAR || back > NEAR {
                    out.push(format!("{name}: the pocket of what is left lies {there} and {back} mm off the whole size's"));
                }
                compared += 1;
            }
            (Some(x), Some(y)) => {
                out.extend(file_differs(&name, x, y, &held, usize::MAX));
                compared += 1;
            }
            (None, None) => {}
            _ => out.push(format!("{name}: made on one size only")),
        }
    }
    let unmoved = Held { shift: [0.0; 2], said: Vec::new() };
    for (a, b) in off.parts.iter().zip(&whole.parts) {
        if let (Some(x), Some(y)) = (&a.built, &b.built) {
            if held_of(&a.step_id).0 > 1 {
                out.extend(file_differs(&format!("the part of {}", a.step_id), x, y, &unmoved, usize::MAX));
            }
        }
    }
    assert!(compared > 0, "{kind} {over:?}: no file after the turn");
    out
}

fn holds(kind: &str, over: Over) {
    let wrong = after_the_turn(kind, over);
    let some: Vec<&str> = wrong.iter().take(20).map(String::as_str).collect();
    assert!(wrong.is_empty(), "{kind} {over:?}: {} differences:\n  {}", wrong.len(), some.join("\n  "));
}

macro_rules! each_kind {
    ($($kind:ident),* $(,)?) => {$(
        mod $kind {
            use super::super::Over;

            #[test]
            fn about_x() {
                super::holds(stringify!($kind), Over::X);
            }

            #[test]
            fn about_y() {
                super::holds(stringify!($kind), Over::Y);
            }

            #[test]
            fn about_x_then_y() {
                super::holds(stringify!($kind), Over::XThenY);
            }
        }
    )*};
}

each_kind!(rest, stands, facing, locate, down_to_part, typed_start);

/// Every kind of scene is held here: a kind added to the scenes is added
/// above as well.
#[test]
fn every_kind_of_scene_is_held() {
    assert_eq!(KINDS, ["rest", "stands", "facing", "locate", "down_to_part", "typed_start"]);
}

/// The test sees a file that is not moved by the difference in size: the
/// whole size's file against itself, held as moved, differs.
#[test]
fn a_file_not_moved_is_seen() {
    let (_, t) = taken("rest", Size::Whole, Over::X);
    let built = t.files.last().and_then(|f| f.built.as_ref()).unwrap();
    let held = Held { shift: [0.0, 0.03], said: Vec::new() };
    assert!(!file_differs("it", built, built, &held, usize::MAX).is_empty());
    assert!(file_differs("it", built, built, &Held { shift: [0.0; 2], said: Vec::new() }, usize::MAX).is_empty());
    assert!(farthest(built, 0, built, 0, [0.0, 0.03]) > 0.029);
}
