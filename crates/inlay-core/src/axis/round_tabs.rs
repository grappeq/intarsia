//! What a contour's tabs hold where the stock is a round bar.
//!
//! A tab stands at the bottom of the cut, and a cut right through goes to the
//! bottom of the square round the bar. Off the middle the bar's underside lies
//! higher than that, so a tab there stands partly or wholly in air. Where the
//! tabs stand is not changed here: what they hold is worked out from the bar's
//! shape, uncut, and said.
//!
//! **What a tab holds**: it joins what the cut parts from one side of the cut
//! to the other, so it holds no more than at its thinnest place on the way
//! across. There it is as thick as the bar is between its underside and the
//! tab's top, taken as the mean over the tab's width: by length, and of each
//! short stretch of it the thickness at the thinner end, so that it is never
//! more than the tab holds. One that the bar does not reach at some place on
//! the way across joins nothing, and holds nothing down.

use crate::geom::{length, Point};
use crate::project::Project;
use crate::sim::THROUGH;
use crate::views::Shape;

/// How far apart the places looked at across the cut are, mm.
const APART: f64 = 0.2;

/// How long the stretches along a tab are at most, mm.
const STRETCH: f64 = 0.05;

/// A tab is said to hold less than it is thick from here on, mm: thicknesses
/// are said to a tenth.
const LESS: f64 = 0.05;

/// The tabs of a step on a round bar, and what each holds.
pub(crate) struct RoundTabs {
    /// None on any other stock: nothing is looked at and nothing said.
    bar: Option<(Shape, f64)>,
    /// Of each tab what it holds, and how thick it is.
    tabs: Vec<(f64, f64)>,
}

impl RoundTabs {
    pub(crate) fn of(project: &Project) -> RoundTabs {
        let bar = Shape::of(project).and_then(|shape| match shape {
            Shape::Round { diameter } => Some((shape, diameter / 2.0)),
            Shape::Rectangular { .. } => None,
        });
        RoundTabs { bar, tabs: Vec::new() }
    }

    /// Adds the tabs of one cut: `along`, of each its points along the tool's
    /// centre line, of a tool `radius` in radius; the cut goes down to `depth`
    /// below the crown, and the tabs, `thick`, stand up to `top` below it.
    /// Gives back those that hold what they join: all of them on any other
    /// stock.
    pub(crate) fn add(&mut self, along: Vec<Vec<Point>>, radius: f64, [depth, top]: [f64; 2], thick: f64) -> Vec<Vec<Point>> {
        let Some((shape, r)) = self.bar else {
            return along;
        };
        // How thick the tab is at a place `y` across the bar.
        let there = |y: f64| {
            // The cut stops above the bar's middle: what is under it holds too.
            if depth <= r {
                return thick;
            }
            let half = shape.roof_at(y - r);
            (half.min(r - top) + half).clamp(0.0, thick)
        };
        let steps = (2.0 * radius / APART).ceil().max(1.0) as usize;
        let holds = |line: &[Point]| {
            (0..=steps)
                .map(|k| mean(&beside(line, radius * (2.0 * k as f64 / steps as f64 - 1.0)), there))
                .fold(f64::INFINITY, f64::min)
        };
        along
            .into_iter()
            .filter(|line| {
                let least = holds(line);
                self.tabs.push((least, thick));
                least > THROUGH
            })
            .collect()
    }

    /// What is said of them; None where each holds what it is thick.
    pub(crate) fn said(&self) -> Option<String> {
        let all = self.tabs.len();
        let nothing = self.tabs.iter().filter(|(holds, _)| *holds <= THROUGH).count();
        let less: Vec<f64> = self.tabs.iter().filter(|(holds, thick)| *holds > THROUGH && holds + LESS < *thick).map(|(holds, _)| *holds).collect();
        let least = || said_mm(less.iter().copied().fold(f64::INFINITY, f64::min));
        let s = |n: usize| if n == 1 { "s" } else { "" };
        Some(match (nothing, less.len()) {
            (0, 0) => return None,
            (0, _) if all == 1 => format!("The tab lies partly below the round bar and holds {} of material.", least()),
            (0, 1) => format!("1 of the {all} tabs lies partly below the round bar and holds {} of material.", least()),
            (0, some) => format!("{some} of the {all} tabs lie partly below the round bar; the thinnest holds {} of material.", least()),
            (_, _) if all == 1 => "The tab lies below the round bar and holds nothing.".to_string(),
            (none, _) if none == all => format!("All {all} tabs lie below the round bar and hold nothing."),
            (none, 0) => format!("{none} of the {all} tabs lie{0} below the round bar and hold{0} nothing.", s(none)),
            (none, _) => {
                let others = if all - none == 1 { "the other" } else { "the thinnest of the others" };
                format!("{none} of the {all} tabs lie{0} below the round bar and hold{0} nothing; {others} holds {1} of material.", s(none), least())
            }
        })
    }
}

/// A line moved `off` to its left, point by point.
fn beside(line: &[Point], off: f64) -> Vec<Point> {
    (0..line.len())
        .map(|i| {
            let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let long = length(dx, dy);
            let [x, y] = line[i];
            if long > 0.0 { [x - off * dy / long, y + off * dx / long] } else { [x, y] }
        })
        .collect()
}

/// The mean along a line of what is as thick as `there` says at each place
/// across the bar, never more than it is: each short stretch counts by its
/// length, as thick as at its thinner end. The bar only thins away from its
/// middle, so nowhere on a stretch is it thinner than at the thinner end.
pub(super) fn mean(line: &[Point], there: impl Fn(f64) -> f64) -> f64 {
    let (mut long, mut sum) = (0.0, 0.0);
    for w in line.windows(2) {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let length = length(dx, dy);
        let n = (length / STRETCH).ceil().max(1.0);
        let mut last = there(w[0][1]);
        for k in 1..=n as usize {
            let next = there(w[0][1] + dy * k as f64 / n);
            sum += length / n * last.min(next);
            last = next;
        }
        long += length;
    }
    // A line drawn together to a point, inside a corner.
    if long > 0.0 { sum / long } else { line.iter().map(|q| there(q[1])).fold(f64::INFINITY, f64::min) }
}

/// A thickness in words, never more than it is: to a tenth.
fn said_mm(v: f64) -> String {
    let tenths = (v * 10.0 + 1e-6).floor() / 10.0;
    if tenths > 0.0 { format!("{tenths} mm") } else { "less than 0.1 mm".to_string() }
}
