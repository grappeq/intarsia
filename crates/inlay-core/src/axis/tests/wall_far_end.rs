//! The wall at the bar's far end: a second chuck's from its jaws' tips, a
//! tailstock's from the bar's end, and none where it is free; and a bar said
//! to be only what is between the jaws, whose two ends are the walls. On
//! `run`'s bar, as in `wall`.

use super::no_walls::no_walls;
use super::places::{from_x, is_built, moves, pocketed, pocketed_from_the_tips, up_to_x, SIDES};
use super::round::round_bar;
use super::run::{all_round, turned_bar, DRAWN};
use super::second_chuck::{between_the_jaws, in_second};
use super::wall::{bound, cuts, given_still, holding, line, low_ends, lying_at, near, reaches, refused_now, up, CHUCK};
use super::words::whole;
use super::*;
use crate::build::{build, join_at, Part};
use crate::timeline::{export, timeline, Cache};
use crate::turn::tests::edges::SIZE;

const SECOND: &str = "the second chuck's jaws";
const TAILSTOCK: &str = "the tailstock";

/// Past the far end, high over what is there, as in `wall` over the chuck.
#[test]
fn a_pocket_past_the_bars_far_end_is_refused_where_it_is_held() {
    for (degrees, region) in SIDES {
        let free = |x: f64| low_ends(pocketed(degrees, region, up_to_x(x), false));
        let on_tailstock = |x: f64| low_ends(pocketed(degrees, region, up_to_x(x), true));
        let in_chuck = |x: f64| in_second(free(x), 0.0);
        let name = &free(50.0).tools[0].name;
        for (over, said) in [(3.0, line as fn(&str, &str, &str, &str) -> String), (-0.5, near), (-1.99, near)] {
            refused_now(&on_tailstock(SIZE[0] + over), &[said("", name, TAILSTOCK, "3.59")]);
            refused_now(&in_chuck(SIZE[0] + over), &[said("", name, SECOND, "3.59")]);
            // Free, there is nothing there.
            given_still(&free(SIZE[0] + over));
        }
        for p in [on_tailstock(SIZE[0] - 2.0), in_chuck(SIZE[0] - 2.0), free(SIZE[0] + 3.0)] {
            given_still(&p);
            is_built(&p);
        }
    }
}

/// As at the near end, whatever the cut and the angle: the second chuck's
/// jaws may come as near the most X of its file as the bound, and no nearer.
#[test]
fn every_cut_is_given_at_the_bound_of_the_second_chuck_and_refused_inside_it() {
    for (what, p) in cuts() {
        let (name, off) = bound(&p);
        let [_, most] = reaches(&p);
        let long = p.design.as_ref().unwrap().width;
        let holds = |mm: f64| in_second(p.clone(), mm);
        given_still(&holds(long - most - off));
        let inside = holds(long - most - off + 0.01);
        assert_eq!(build(&inside, &inside.steps[1].id, Part::Pocket).unwrap_err(), [near("", &name, SECOND, &up(off))], "{what}");
    }
}

/// End for end alike: moves over a bar held as much at either end, and the
/// same moves the other way round along it, at quarters and slants.
#[test]
fn the_walls_at_both_ends_are_alike() {
    let bars = [turned_bar(Vec::new()), round_bar(60.0, Vec::new(), Vec::new())].map(|p| in_second(holding(p, 11.0), 11.0));
    let swapped = |line: String| if line.contains(SECOND) { line.replace(SECOND, CHUCK) } else { line.replace(CHUCK, SECOND) };
    let mut said = [0; 2];
    for p in bars {
        for degrees in [0.0, 90.0, 180.0, 270.0, 41.0] {
            let (places, tools, [long, wide, _]) = lying_at(&p, degrees);
            for from in [-20.0, -3.0, 3.5775, 3.5875, 19.0] {
                for to in [9.0, 20.0, long - 3.5875, long - 3.5775, long + 51.0] {
                    let [a, b] = [from, to].map(|x| [x, wide / 2.0, 70.0]);
                    let over = |a: [f64; 3], b: [f64; 3]| places.too_near(&moves(&[a, b], true), &tools);
                    let mirrored = |[x, y, z]: [f64; 3]| [long - x, y, z];
                    let mut other: Vec<String> = over(mirrored(a), mirrored(b)).into_iter().map(swapped).collect();
                    other.reverse();
                    let one = over(a, b);
                    assert_eq!(one, other, "{degrees} {from} {to}");
                    let want = usize::from(from < 3.58) + usize::from(to > long - 3.58);
                    assert_eq!(one.len(), want, "{degrees} {from} {to}: {one:?}");
                    said[usize::from(want > 0)] += 1;
                }
            }
        }
    }
    assert!(said[0] > 0 && said[1] > 0);
}

/// A free end has no wall however far a move goes, and a tailstock's begins at
/// the bar's end with none of it said to be held.
#[test]
fn a_free_end_has_no_wall_and_a_tailstocks_stands_at_the_bars_end() {
    for degrees in [0.0, 90.0, 30.0] {
        let mut p = turned_bar(Vec::new());
        let over = |p: &Project, x: f64| {
            let (places, tools, [_, wide, _]) = lying_at(p, degrees);
            places.too_near(&moves(&[[30.0, wide / 2.0, 80.0], [x, wide / 2.0, 80.0]], true), &tools)
        };
        assert!(over(&p, 900.0).is_empty());
        p.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Tailstock);
        assert!(over(&p, SIZE[0] - 3.5875).is_empty());
        assert_eq!(over(&p, SIZE[0] - 3.5775), [near("", &p.tools[0].name, TAILSTOCK, "3.59")], "{degrees}");
    }
}

/// The bar said to be only what is between the jaws, 0 of it in either: a cut
/// past either end was given wherever it passed high enough over them, though
/// real material is held there, and is refused at both. What stays between
/// them is given, as near either as is kept.
#[test]
fn of_a_bar_said_to_be_what_is_between_the_jaws_a_cut_past_either_end_is_refused() {
    for (degrees, region) in SIDES {
        let at = |from: f64, to: f64| {
            let outer = vec![[from, 3.0], [to, 3.0], [to, 12.0], [from + 1.0, 13.0], [from, 11.0]];
            between_the_jaws(low_ends(pocketed_from_the_tips(degrees, region, outer, false)))
        };
        let long = SIZE[0];
        let p = at(2.0, long - 2.0);
        given_still(&p);
        let [low, high] = [CHUCK, SECOND].map(|what| line("", &p.tools[0].name, what, "3.59"));
        let [by_low, by_high] = [CHUCK, SECOND].map(|what| near("", &p.tools[0].name, what, "3.59"));
        refused_now(&at(-3.0, 40.0), std::slice::from_ref(&low));
        refused_now(&at(1.99, 40.0), &[by_low]);
        refused_now(&at(20.0, long + 3.0), std::slice::from_ref(&high));
        refused_now(&at(20.0, long - 1.99), &[by_high]);
        refused_now(&at(-3.0, long + 3.0), &[low, high]);
    }
}

/// The list of every side joined, one of whose parts is over a wall: refused
/// by the name of its step, at either end, and so is what is exported of it.
/// The same parts are joined with no walls.
#[test]
fn a_joined_file_with_a_part_over_a_wall_is_refused_by_the_step() {
    let p = between_the_jaws(low_ends(turned_bar(all_round())));
    assert_eq!(whole(&p).gcode, whole(&p).gcode);
    let ids = ["top", "back", "under", "front"];
    let join = |p: &Project| {
        let built = {
            let _open = no_walls();
            ids.map(|id| build(p, id, Part::Pocket).unwrap())
        };
        let parts: Vec<_> = ids.into_iter().zip(&built).collect();
        join_at(p, &parts, &[0, 2, 4, 6], 0, "stock").map(|joined| joined.built.gcode)
    };
    let name = &p.tools[0].name;
    // The front's shape begins at 6 along the bar, the next nearest at 8; the
    // round one cut from under ends at 49, and the next at 39.
    let by_chuck = holding(p.clone(), 5.0);
    let by_second = in_second(p.clone(), 10.0);
    for (p, step, what) in [(&by_chuck, "front", CHUCK), (&by_second, "under", SECOND)] {
        let said = near("", name, what, "3.59");
        assert_eq!(join(p).unwrap_err(), [format!("{step}: {said}")]);
        let t = timeline(p).unwrap();
        assert!(!t.files[0].complete);
        assert!(t.steps.iter().all(|went| went.errors == if went.step_id == step { vec![said.clone()] } else { Vec::new() }));
        assert!(export(p, &ids.map(String::from), &mut Cache::default()).is_err());
        let others: Vec<String> = ids.iter().filter(|id| **id != step).map(|id| id.to_string()).collect();
        export(p, &others, &mut Cache::default()).unwrap();
        let _open = no_walls();
        assert_eq!(join(p).unwrap(), join(p).unwrap());
    }
    assert_eq!(join(&p).unwrap(), join(&p).unwrap());
}

/// A cut from one end to the other over a tailstock says each once, the
/// chuck's first.
#[test]
fn a_cut_over_both_walls_says_each_once() {
    let across = vec![[1.0, 3.0], [SIZE[0], 4.5], [SIZE[0], 12.0], [1.0, 13.0]];
    let p = low_ends(pocketed_from_the_tips(0.0, DRAWN, across, true));
    refused_now(&p, &[CHUCK, TAILSTOCK].map(|what| near("", &p.tools[0].name, what, "3.59")));
    // Where it begins beside the one alone, that one is said.
    let p = low_ends(pocketed_from_the_tips(0.0, DRAWN, from_x(1.0), true));
    refused_now(&p, &[near("", &p.tools[0].name, CHUCK, "3.59")]);
}
