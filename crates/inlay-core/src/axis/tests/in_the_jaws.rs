//! The stretch of the bar in the chuck's jaws is not cut, and only what
//! reaches below the bar's own surface there is said to cut it: on a round
//! bar that falls away from the crown. The bars are wider than the chuck, 50
//! across, and are cut over it, so that the chuck itself is not in the way.

use super::places::{from_x, name, up_to_x};
use super::round::round_bar;
use super::*;
use crate::build::{build, Part};

/// A round bar `across` wide, `held` of it in the jaws, `outer` pocketed
/// `depth` deep below its crown.
fn round(across: f64, held: f64, depth: f64, outer: Vec<[f64; 2]>) -> Project {
    let mut p = round_bar(across, vec![outer], vec![pocket("cut", 0, depth)]);
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(held), tailstock: false });
    p.validate().unwrap();
    p
}

/// The same of a rectangular bar 80 deep and 60 thick.
fn flat(held: f64, depth: f64, outer: Vec<[f64; 2]>) -> Project {
    let mut p = round(80.0, held, depth, outer);
    p.base.held = Held::Axis(Bar { in_chuck: Some(held), ..Bar::default() });
    p.base.thickness = 60.0;
    p.validate().unwrap();
    p
}

fn across_the_page(outer: Vec<[f64; 2]>, by: f64) -> Vec<[f64; 2]> {
    outer.into_iter().map(|[x, y]| [x, y + by]).collect()
}

fn is_built(p: &Project) {
    let text = || build(p, "cut", Part::Pocket).unwrap().gcode;
    assert_eq!(text(), text());
}

fn is_refused(p: &Project, held: u32) {
    let want = format!("{} would cut the {held} mm of the bar that the chuck's jaws hold, and no step may cut there.", name(p));
    assert_eq!(build(p, "cut", Part::Pocket).unwrap_err(), [want]);
}

/// A bar 92 across, its crown 46 over the axis. The tool reaches as far as 9
/// up the page, 37 off the middle, where the bar is sqrt(46^2 - 37^2) =
/// 27.33 over the axis, 18.67 below the crown: at 18.6 it passes over it, at
/// 18.8 it cuts it, 27.2 over the axis and still 2.2 over the jaws.
#[test]
fn a_cut_in_the_air_beside_a_round_bar_is_not_a_cut_in_the_jaws() {
    let low = vec![[2.0, 1.0], [16.0, 2.5], [14.0, 9.0], [3.0, 9.0]];
    let high = low.iter().map(|[x, y]| [*x, 92.0 - y]).collect::<Vec<_>>();
    is_built(&round(92.0, 10.0, 2.0, vec![[2.0, 1.0], [16.0, 1.0], [16.0, 9.0], [2.0, 9.0]]));
    for outer in [low, high] {
        for (depth, cuts) in [(2.0, false), (18.6, false), (18.8, true)] {
            let p = round(92.0, 10.0, depth, outer.clone());
            if cuts { is_refused(&p, 10) } else { is_built(&p) }
        }
    }
}

/// Over the crown any depth is a cut, in the jaws and not past them.
#[test]
fn a_cut_at_the_crown_in_the_jaws_is_refused() {
    let at = |x: f64| round(92.0, 10.0, 0.5, across_the_page(from_x(x), 38.0));
    is_refused(&at(9.0), 10);
    is_built(&at(10.0));
}

/// Off the end of the bar, over the chuck, there is none of the bar.
#[test]
fn a_cut_past_the_bars_low_end_is_not_a_cut_in_the_jaws() {
    for (end, cuts) in [(-2.0, false), (1.0, true)] {
        for p in [flat(10.0, 2.0, across_the_page(up_to_x(end), 32.0)), round(80.0, 10.0, 2.0, across_the_page(up_to_x(end), 32.0))] {
            if cuts { is_refused(&p, 10) } else { is_built(&p) }
        }
    }
}

/// With nothing in the jaws they hold none of the bar. The chuck is still in
/// the way of what comes down to it: 2 deep is 28 over the axis on the bar 60
/// thick, 3 over the chuck, and 6 deep is 24.
#[test]
fn with_nothing_in_the_jaws_only_the_chuck_is_kept_off() {
    let outer = |by: f64| across_the_page(from_x(-3.0), by);
    for at in [|p: f64, o| flat(0.0, p, o), |p: f64, o| round(60.0, 0.0, p, o)] {
        is_built(&at(2.0, outer(22.0)));
        let p = at(6.0, outer(22.0));
        assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), [format!("{} would hit the chuck's jaws: 2 mm are kept off them.", name(&p))]);
    }
}
