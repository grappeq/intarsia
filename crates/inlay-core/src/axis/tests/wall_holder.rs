//! The collet, which is the machine's holder, is kept off a wall as wide as it
//! is, at any height: a cut whose bit is clear of the jaws is refused where its
//! collet would stand over their tips, however far the bit sticks out. The
//! housing over it moves no bound of the wall. On `run`'s
//! bar, as in `wall`; the bit is 3.175 across and its middle 1.5875 inside
//! the end of a shape.

use super::no_walls::no_walls;
use super::places::{from_x, is_built, moves, pocketed, up_to_x, HELD, SIDES};
use super::run::turned_bar;
use super::second_chuck::{in_second, TIPS};
use super::wall::{given_still, line, lying_at, near, refused_now, CHUCK};
use super::*;
use crate::build::{build, Part};
use crate::turn::tests::edges::SIZE;

/// `p` cut in a collet `collet` across, its bottom 40 under a housing `housing`
/// across: well over what stands at the bar's ends.
fn under(mut p: Project, collet: f64, housing: f64) -> Project {
    over_the_bit(&mut p, collet, 40.0, housing);
    p.validate().unwrap();
    p
}

const COLLET_OF: &str = "The collet of ";

/// The collet 20 across: 10 and the 2 mm, whatever the housing is.
#[test]
fn the_collet_and_not_the_housing_is_kept_off_the_first_chucks_wall() {
    for (degrees, region) in SIDES {
        for (collet, housing, off, words) in [(20.0, 20.0, 12.0, "12"), (20.0, 40.0, 12.0, "12"), (20.0, 130.0, 12.0, "12"), (31.25, 32.5, 17.625, "17.63"), (20.0, 8.0, 12.0, "12")] {
            // Where the shape begins, for the bit's middle to be `off` off.
            let at = |inside: f64| under(pocketed(degrees, region, from_x(HELD + off - 1.5875 - inside), false), collet, housing);
            given_still(&at(0.0));
            let p = at(0.01);
            assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near(COLLET_OF, &p.tools[0].name, CHUCK, words)], "{degrees} {collet} {housing}");
            // The bit alone is well clear of the jaws, and was given.
            let p = at(off - 1.5875 - 3.0);
            refused_now(&p, &[line(COLLET_OF, &p.tools[0].name, CHUCK, words)]);
        }
    }
}

#[test]
fn the_collet_and_not_the_housing_is_kept_off_the_wall_at_the_far_end() {
    for (degrees, region) in SIDES {
        for (collet, housing, off, words) in [(20.0, 20.0, 12.0, "12"), (20.0, 90.0, 12.0, "12"), (28.0, 60.0, 16.0, "16")] {
            for (end, what) in [(TIPS, "the second chuck's jaws"), (SIZE[0], "the tailstock")] {
                let at = |inside: f64| {
                    let p = holding_little(pocketed(degrees, region, up_to_x(end - off + 1.5875 + inside), true));
                    under(if end == TIPS { in_second(p, SIZE[0] - TIPS) } else { p }, collet, housing)
                };
                given_still(&at(0.0));
                let p = at(0.01);
                assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near(COLLET_OF, &p.tools[0].name, what, words)], "{degrees} {collet} {housing} {what}");
            }
        }
    }
}

/// None of the bar in the first chuck, for room between the two.
fn holding_little(p: Project) -> Project {
    super::wall::holding(p, 0.0)
}

/// A collet no wider than the shank it grips is as wide as that, and then it
/// is the tool that is said.
#[test]
fn a_collet_is_no_narrower_than_the_shank() {
    let at = |x: f64, shank: f64| {
        let mut p = pocketed(90.0, super::run::BACK, from_x(x), false);
        p.tools[0].shank_diameter = shank;
        under(p, 5.0, 60.0)
    };
    let p = at(HELD + 3.0, 9.0);
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near("", &p.tools[0].name, CHUCK, "6.5")]);
    // 6.5 less the 1.5875 of the edges.
    is_built(&at(HELD + 4.9125, 9.0));
    let p = at(HELD + 2.5, 3.175);
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near(COLLET_OF, &p.tools[0].name, CHUCK, "4.5")]);
}

/// However high the move is, and at a slant: how high the collet stands is
/// not asked. One line of what reaches the furthest in, of the bit whose it
/// is.
#[test]
fn the_furthest_in_of_two_bits_is_said_at_any_height() {
    let mut p = under(super::wall::holding(turned_bar(Vec::new()), HELD), 20.0, 90.0);
    let mut wide = p.tools[0].clone();
    (wide.id, wide.name, wide.shank_diameter) = ("wide".into(), "Wide".into(), 25.0);
    p.tools.push(wide);
    for degrees in [0.0, 90.0, 30.0, 247.5] {
        let (places, mut tools, [_, wide, _]) = lying_at(&p, degrees);
        tools.push(crate::toolpath::ProgramTool { number: 2, tool: p.tools.last().unwrap().clone() });
        let said = |first: f64, second: f64| {
            let mut all = moves(&[[first, wide / 2.0, 400.0], [45.0, wide / 2.0, 400.0]], true);
            all.extend(moves(&[[second, 0.0, 400.0], [45.0, 0.0, 400.0]], true).into_iter().map(|s| crate::gcode::Segment { tool: 2, ..s }));
            places.too_near(&all, &tools)
        };
        let name = &tools[0].tool.name;
        assert!(said(HELD + 12.0, HELD + 14.5).is_empty());
        assert_eq!(said(HELD + 11.99, HELD + 14.5), [near(COLLET_OF, name, CHUCK, "12")]);
        assert_eq!(said(HELD + 12.0, HELD + 14.49), [near("", "Wide", CHUCK, "14.5")]);
        assert_eq!(said(HELD + 8.0, HELD + 14.0), [line(COLLET_OF, name, CHUCK, "12")]);
        assert_eq!(said(HELD + 11.0, HELD + 8.0), [line("", "Wide", CHUCK, "14.5")]);
    }
    let _open = no_walls();
    assert!(lying_at(&p, 0.0).0.too_near(&moves(&[[0.0, 0.0, 400.0], [9.0, 0.0, 400.0]], true), &lying_at(&p, 0.0).1).is_empty());
}
