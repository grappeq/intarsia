//! A bar held alike at both ends is the same bar from either: a cut mirrored
//! end for end along it is refused, or built, at the second chuck as it is at
//! the first, in the same words but for whose jaws they are.

use super::no_walls::no_walls;
use super::places::{from_x, moves, pocketed, HELD, SIDES};
use super::holder::{bit, one, over_the_middle};
use super::round::round_bar;
use super::second_chuck::in_second;
use super::*;
use crate::build::{build, Part};
use crate::toolpath::{ProgramTool, P3};
use crate::tools::{Tool, ToolKind};
use crate::turn::tests::edges::SIZE;

/// As it is said of the other chuck.
fn of_the_other(why: &str) -> String {
    let first = why.replace("the second chuck", "THE FIRST");
    first.replace("the chuck", "the second chuck").replace("THE FIRST", "the chuck")
}

#[test]
fn a_pocket_mirrored_end_for_end_is_built_or_refused_alike() {
    for (degrees, region) in SIDES {
        for past in [-14.0, -3.0, 0.3, 0.8, 1.5, 1.99, 2.0, 3.0, 13.0] {
            for length in [60.0, 24.0] {
                let at = |mirrored: bool| {
                    let mut outer = over_the_middle(degrees, from_x(HELD + past));
                    if mirrored {
                        outer = outer.into_iter().rev().map(|[x, y]| [SIZE[0] - x, y]).collect();
                    }
                    let mut p = bit(pocketed(degrees, region, outer, false), length, 120.0);
                    // On a shank as wide as many a bit's, known to begin 3 up.
                    (p.tools[0].shank_diameter, p.tools[0].shoulder_length) = (4.0, Some(3.0));
                    in_second(p, HELD)
                };
                let (near, far) = (build(&at(false), "cut", Part::Pocket), build(&at(true), "cut", Part::Pocket));
                match (near, far) {
                    (Ok(near), Ok(far)) => assert_eq!(one(&near.stick_out), one(&far.stick_out), "{degrees} {past} {length}"),
                    (Err(near), Err(far)) => assert_eq!(near.iter().map(|why| of_the_other(why)).collect::<Vec<_>>(), far, "{degrees} {past} {length}"),
                    (near, far) => panic!("{degrees} {past} {length}: {:?} {:?}", near.err(), far.err()),
                }
            }
        }
    }
}

/// Numbers from 0 to 1, the same ones every time.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f64 / (1u64 << 24) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

/// Straight moves of every kind near one end and mirrored near the other, on
/// `p`'s bar as it lies: what is said of one is said of the other.
fn moves_are_said_alike(p: &Project, seed: u64) {
    let lying = *crate::turn::lyings(p).last().unwrap();
    let [long, across, high] = lying.size_in(p);
    let places = Places::lying(p, lying).unwrap().unwrap();
    let mill = Tool { shank_diameter: 6.0, shoulder_length: Some(3.0), ..Tool::new("Mill", ToolKind::FlatEnd, 2.0) };
    let tools = [
        mill.clone(),
        Tool { shoulder_length: None, flute_length: None, ..mill.clone() },
        Tool { shoulder_length: Some(20.0), neck_diameter: Some(4.0), ..mill },
        Tool { tip_angle: Some(90.0), shank_diameter: 6.0, ..Tool::new("V", ToolKind::VBit, 6.0) },
    ];
    let mut numbers = Numbers(seed);
    let mut told = std::collections::BTreeMap::new();
    for at in 0..1500 {
        let mut point = || -> P3 { [numbers.between(-12.0, 30.0), numbers.between(-4.0, across + 4.0), numbers.between(-high * 0.4, 6.0)] };
        let through = [point(), point()];
        let mirrored = through.map(|[x, y, z]| [long - x, y, z]);
        let tool = [ProgramTool { number: 1, tool: tools[at % tools.len()].clone() }];
        let said = |through: &[P3]| places.too_near(&moves(through, at % 3 == 0), &tool);
        let (near, mut far) = (said(&through), said(&mirrored));
        // The first chuck is said first, from either end.
        let mut other: Vec<String> = near.iter().map(|why| of_the_other(why)).collect();
        (other.sort(), far.sort());
        assert_eq!(other, far, "{through:?}");
        let kind = near.first().map_or("nothing", |why| {
            ["would hit", "would cut", "passes", "goes across", "The shank", "The neck", "would reach"].into_iter().find(|kind| why.contains(kind)).unwrap()
        });
        *told.entry(kind).or_insert(0) += 1;
    }
    // Neither all refused nor all let through.
    assert!(told.len() >= 4 && told.contains_key("nothing") && told.contains_key("would cut"), "{told:?}");
}

/// The bar 60 long, 10 in each chuck, both 24 across, well
/// under the bar's top: often in the way of the moves, and often not.
fn held_alike(shape: BarShape, degrees: f64) -> Project {
    let (deep, thick) = if shape == BarShape::Round { (52.0, 52.0) } else { (50.0, 41.0) };
    let mut p = round_bar(deep, vec![from_x(20.0)], vec![to("t", degrees)]);
    p.base.held = Held::Axis(Bar { shape, in_chuck: Some(10.0), ..Bar::default() });
    p.base.thickness = thick;
    p.machine.axis.as_mut().unwrap().chuck_diameter = Some(24.0);
    in_second(p, 10.0)
}

#[test]
fn moves_over_a_rectangular_bar_are_said_alike_at_both_ends() {
    let _open = no_walls();
    moves_are_said_alike(&held_alike(BarShape::Rectangular, 0.0), 1);
    moves_are_said_alike(&held_alike(BarShape::Rectangular, 270.0), 2);
}

#[test]
fn moves_over_a_round_bar_are_said_alike_at_both_ends() {
    let _open = no_walls();
    moves_are_said_alike(&held_alike(BarShape::Round, 0.0), 3);
}

#[test]
fn moves_over_a_bar_at_a_slant_are_said_alike_at_both_ends() {
    let _open = no_walls();
    for (degrees, seed) in [(30.0, 4), (112.5, 5), (337.0, 6)] {
        moves_are_said_alike(&held_alike(BarShape::Rectangular, degrees), seed);
    }
}
