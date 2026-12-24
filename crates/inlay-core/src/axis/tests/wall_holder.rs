//! The holder and the spindle are kept off a wall as wide as they are, at any
//! height: a cut whose bit is clear of the jaws is refused where its holder
//! would stand over their tips, however far the bit sticks out. On `run`'s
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

/// `p` cut in a holder `holder` across, 20 high, under a spindle `spindle`
/// across.
fn under(mut p: Project, holder: f64, spindle: Option<f64>) -> Project {
    (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (Some(holder), Some(20.0), spindle);
    p.validate().unwrap();
    p
}

const HOLDER_OF: &str = "The holder of ";
const SPINDLE_OVER: &str = "The spindle over ";

/// The holder 20 across: 10 and the 2 mm. The spindle 40 across: 22.
#[test]
fn what_stands_over_the_bit_is_kept_off_the_first_chucks_wall() {
    for (degrees, region) in SIDES {
        for (holder, spindle, over, off, words) in [
            (20.0, None, HOLDER_OF, 12.0, "12"),
            (20.0, Some(40.0), SPINDLE_OVER, 22.0, "22"),
            (31.25, Some(32.5), SPINDLE_OVER, 18.25, "18.25"),
            // A spindle no wider than the holder is not said apart.
            (20.0, Some(20.0), HOLDER_OF, 12.0, "12"),
            (20.0, Some(8.0), HOLDER_OF, 12.0, "12"),
        ] {
            // Where the shape begins, for the bit's middle to be `off` off.
            let at = |inside: f64| under(pocketed(degrees, region, from_x(HELD + off - 1.5875 - inside), false), holder, spindle);
                        given_still(&at(0.0));
            let p = at(0.01);
            assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near(over, &p.tools[0].name, CHUCK, words)], "{degrees} {over}");
            // The bit alone is well clear of the jaws, and was given.
            let p = at(off - 1.5875 - 3.0);
            refused_now(&p, &[line(over, &p.tools[0].name, CHUCK, words)]);
        }
    }
}

#[test]
fn what_stands_over_the_bit_is_kept_off_the_wall_at_the_far_end() {
    for (degrees, region) in SIDES {
        for (holder, spindle, over, off, words) in [(20.0, None, HOLDER_OF, 12.0, "12"), (20.0, Some(28.0), SPINDLE_OVER, 16.0, "16")] {
            for (end, what) in [(TIPS, "the second chuck's jaws"), (SIZE[0], "the tailstock")] {
                let at = |inside: f64| {
                    let p = holding_little(pocketed(degrees, region, up_to_x(end - off + 1.5875 + inside), true));
                    under(if end == TIPS { in_second(p, SIZE[0] - TIPS) } else { p }, holder, spindle)
                };
                given_still(&at(0.0));
                let p = at(0.01);
                assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near(over, &p.tools[0].name, what, words)], "{degrees} {over} {what}");
            }
        }
    }
}

/// None of the bar in the first chuck, for room between the two.
fn holding_little(p: Project) -> Project {
    super::wall::holding(p, 0.0)
}

/// A holder no wider than the shank it grips is as wide as that, and then it
/// is the tool that is said.
#[test]
fn a_holder_is_no_narrower_than_the_shank() {
    let at = |x: f64, shank: f64| {
        let mut p = pocketed(90.0, super::run::BACK, from_x(x), false);
        p.tools[0].shank_diameter = shank;
        under(p, 5.0, None)
    };
    let p = at(HELD + 3.0, 9.0);
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near("", &p.tools[0].name, CHUCK, "6.5")]);
    // 6.5 less the 1.5875 of the edges.
    is_built(&at(HELD + 4.9125, 9.0));
    let p = at(HELD + 2.5, 3.175);
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [near(HOLDER_OF, &p.tools[0].name, CHUCK, "4.5")]);
}

/// However high the move is, and at a slant: how high the holder stands is
/// not asked. One line of what reaches the furthest in, of the bit whose it
/// is.
#[test]
fn the_furthest_in_of_two_bits_is_said_at_any_height() {
    let mut p = under(super::wall::holding(turned_bar(Vec::new()), HELD), 20.0, None);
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
        assert_eq!(said(HELD + 11.99, HELD + 14.5), [near(HOLDER_OF, name, CHUCK, "12")]);
        assert_eq!(said(HELD + 12.0, HELD + 14.49), [near("", "Wide", CHUCK, "14.5")]);
        assert_eq!(said(HELD + 8.0, HELD + 14.0), [line(HOLDER_OF, name, CHUCK, "12")]);
        assert_eq!(said(HELD + 11.0, HELD + 8.0), [line("", "Wide", CHUCK, "14.5")]);
    }
    let _open = no_walls();
    assert!(lying_at(&p, 0.0).0.too_near(&moves(&[[0.0, 0.0, 400.0], [9.0, 0.0, 400.0]], true), &lying_at(&p, 0.0).1).is_empty());
}
