//! A shank or a neck wider than the cutting edges, and another part in its way
//! at a slant. The parts are `slant_in_the_way`'s: seen at the angle, the hole
//! of the one that is cut has its middle 13 along and 7 across, and the other
//! is 12 higher, 40 by 18, its near edge so far across.

use super::slant_in_the_way::{both, first, from, goes_in, known, list, not_known, refused, bare, cuts, DEEP};
use super::slant_tied::{cut_at, drilling, lowest, made, Way};
use super::*;
use crate::tools::{Tool, ToolKind};
use crate::turn::tests::flat::BOX;

/// A bit `wide` across on a shank `shank` across, that begins `up` over its tip.
fn bit(kind: ToolKind, wide: f64, shank: f64, up: Option<f64>) -> Tool {
    let tip_angle = (kind == ToolKind::Drill).then_some(118.0);
    Tool { shank_diameter: shank, flute_length: up, tip_angle, ..Tool::new("the bit", kind, wide) }
}

/// `p` with its bit 5 across made this one.
fn with_bit(mut p: Project, bit: &Tool) -> Project {
    let tool = p.tools.iter_mut().find(|t| t.id == "t-5").unwrap();
    let length = Some(110.0);
    *tool = Tool { id: tool.id.clone(), cutting: tool.cutting.clone(), length, ..bit.clone() };
    tool.cutting.iter_mut().for_each(|row| row.stepover = row.stepover.min(bit.diameter * 0.4));
    p
}

/// The first part's hole drilled with `bit`, the other so far from it.
fn drilled(degrees: f64, by: [f64; 3], bit: &Tool) -> Project {
    let way = first(degrees);
    let p = with_bit(both(way, from(way, by), DEEP), bit);
    let cut = cuts(&p)[0].clone();
    list(&p, degrees, cut)
}

/// The moves of its file with no other part in the bar.
fn moves_alone(p: &Project, degrees: f64) -> Vec<crate::gcode::Segment> {
    let mut alone = bare(p.clone());
    alone.design.as_mut().unwrap().models.truncate(1);
    cut_at(&made(&alone, "drill").gcode, degrees)
}

/// What is said where the cutting edges are clear and this of the bit is not.
fn over_the_edges(line: String, part: &str) -> String {
    line.replace("This cut", &format!("The {part} of \"the bit\"")).replace("each other", &format!("each other and of the {part}"))
}

/// The three bits it was found with: each clear of the other part by its edges
/// and in it by its shank, and built once that is clear of it.
#[test]
fn a_shank_wider_than_the_edges_does_not_go_into_another_part() {
    for (bit, near, angles) in [
        // 3 out from 7: 1.46 into it.
        (bit(ToolKind::Drill, 3.0, 6.0, Some(15.0)), 8.54, vec![30.0, 210.0, 337.5]),
        // No length known, 1.5875 out: 0.49 into it.
        (bit(ToolKind::FlatEnd, 1.0, 3.175, None), 8.1, vec![30.0, 210.0]),
        // 5 out: 2 into it.
        (bit(ToolKind::Drill, 5.0, 10.0, Some(8.0)), 10.0, vec![30.0, 120.0, 300.0]),
    ] {
        let out = 7.0 + bit.shank_diameter / 2.0;
        for degrees in angles {
            let at = |across: f64| drilled(degrees, [0.0, across, 12.0], &bit);
            let what = format!("{} at {degrees}", bit.diameter);
            let p = at(near);
            // By hand, the shank of the file there was goes into it, its edges not.
            let other = from(first(degrees), [0.0, near, 12.0]);
            let moves = moves_alone(&p, degrees);
            let up = bit.flute_length.unwrap_or(0.0);
            let shank: Vec<_> = moves.iter().cloned().map(|mut s| { (s.from[2], s.to[2]) = (s.from[2] + up, s.to[2] + up); s }).collect();
            assert!(!goes_in(&moves, bit.diameter, other, DEEP, 0.0) && goes_in(&shank, bit.shank_diameter, other, DEEP, out - near - 0.01), "{what}");

            let line = over_the_edges(known(degrees), "shank");
            assert_eq!(refused(&p), Some(vec![line.clone()]), "{what}");
            assert_eq!(refused(&at(out - 0.05)), Some(vec![line]), "{what}");
            assert_eq!(refused(&at(out + 0.03)), None, "{what}");
            assert_eq!(moves_alone(&at(out + 0.03), degrees).len(), moves.len());
            // Where the edges go into it too, that is what is said.
            assert_eq!(refused(&at(7.0 + bit.diameter / 2.0 - 0.1)), Some(vec![known(degrees)]), "{what}");
        }
    }
}

/// With no shapes of the other there its box is asked, which is larger.
#[test]
fn the_line_of_a_part_with_no_shapes_says_the_shank() {
    // At 30 the box stands out 4.33 in front of the part.
    let bit = bit(ToolKind::Drill, 3.0, 6.0, Some(15.0));
    let at = |across: f64| bare(drilled(30.0, [0.0, across + 4.33, 12.0], &bit));
    assert_eq!(refused(&at(8.6)), Some(vec![over_the_edges(not_known(30.0), "shank")]));
    assert_eq!(refused(&at(10.05)), None);
}

/// A shank that begins higher than the other's top, at its lowest, is over it;
/// it begins at the shoulder where that is known.
#[test]
fn a_part_lower_than_where_the_shank_begins_is_not_in_its_way() {
    for degrees in [30.0, 120.0] {
        let of = |flutes: f64, shoulder: Option<f64>| {
            let bit = Tool { shoulder_length: shoulder, ..bit(ToolKind::Drill, 3.0, 6.0, Some(flutes)) };
            drilled(degrees, [0.0, 9.0, 12.0], &bit)
        };
        let top = from(first(degrees), [0.0, 9.0, 12.0]).in_the_file(BOX, DEEP)[2];
        // The other's top is 22 over the part's bottom, the hole's floor 3.5.
        let need = top - lowest(&moves_alone(&of(15.0, None), degrees));
        assert!(need > 18.4 && need < 20.0, "{need}");
        let line = Some(vec![over_the_edges(known(degrees), "shank")]);
        assert_eq!(refused(&of(need - 0.1, None)), line);
        assert_eq!(refused(&of(need + 0.05, None)), None);
        assert_eq!(refused(&of(8.0, Some(need + 0.05))), None);
        assert_eq!(refused(&of(8.0, Some(need - 0.1))), line);
    }
}

/// A neck wider than the edges is taken from the tip.
#[test]
fn a_neck_wider_than_the_edges_does_not_go_into_another_part() {
    let bit = Tool { neck_diameter: Some(6.0), ..bit(ToolKind::Drill, 3.0, 3.0, Some(60.0)) };
    let at = |across: f64| drilled(30.0, [0.0, across, 12.0], &bit);
    assert_eq!(refused(&at(8.54)), Some(vec![over_the_edges(known(30.0), "neck")]));
    assert_eq!(refused(&at(10.03)), None);
}

/// A pocket's end mill goes to the wall of the hole, 9.5 across, and its shank
/// so much further than its edges. It cuts from the bar's surface, 50 deep, so
/// that no shorter edges are built, and with none known the shank is taken from
/// the tip.
#[test]
fn a_pockets_shank_does_not_go_into_another_part() {
    let way = first(30.0);
    let at = |across: f64| {
        let mut p = both(way, from(way, [0.0, across, 12.0]), DEEP);
        let mill = p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap();
        (mill.name, mill.shank_diameter, mill.flute_length) = ("the bit".into(), 6.0, None);
        let cut = cuts(&p)[1].clone();
        list(&p, 30.0, cut)
    };
    let out = 9.5 + (6.0 - 3.175) / 2.0;
    assert_eq!(refused(&at(9.6)), Some(vec![over_the_edges(known(30.0), "shank")]));
    assert_eq!(refused(&at(out - 0.1)), Some(vec![over_the_edges(known(30.0), "shank")]));
    assert_eq!(refused(&at(out + 0.03)), None);
}

/// What is said to do is what mends it. A shank 14 out from a hole 13 from its
/// part's end goes past that end by 1, into a part that is clear of its own:
/// moved clear of the shank too, it is built.
#[test]
fn clear_of_each_other_is_not_yet_clear_of_the_shank() {
    let bit = bit(ToolKind::Drill, 5.0, 28.0, Some(8.0));
    let at = |gap: f64| drilled(30.0, [-40.0 - gap, 0.0, 12.0], &bit);
    assert_eq!(refused(&at(0.5)), Some(vec![over_the_edges(known(30.0), "shank")]));
    assert_eq!(refused(&at(1.03)), None);
}

/// The other turned in its place and on another side of its file.
#[test]
fn a_part_turned_in_its_place_is_in_the_shanks_way() {
    let bit = bit(ToolKind::Drill, 3.0, 6.0, Some(15.0));
    let way = first(30.0);
    for (turn, up) in [(23.0, crate::project::Up::PlusZ), (-109.0, crate::project::Up::PlusY)] {
        for (across, is_clear) in [(8.54, false), (9.9, false), (10.05, true)] {
            let near = from(way, [0.0, across, 12.0]);
            let other = Way { turn, up, ..near };
            let (is, want) = (other.in_the_file([0.0; 3], DEEP), near.in_the_file([0.0; 3], DEEP));
            let other = from(other, [0, 1, 2].map(|k| want[k] - is[k]));
            let p = with_bit(both(way, other, DEEP), &bit);
            let cut = drilling(&{ let mut p = bare(p.clone()); p.design.as_mut().unwrap().models.truncate(1); p });
            let want = (!is_clear).then(|| vec![over_the_edges(known(30.0), "shank")]);
            assert_eq!(refused(&list(&p, 30.0, cut)), want, "{turn} {across}");
        }
    }
}
