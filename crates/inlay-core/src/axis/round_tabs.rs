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
//! tab's top, taken as the mean over the tab's width. One that the bar does
//! not reach at some place on the way across joins nothing.

use crate::geom::Point;
use crate::project::Project;
use crate::sim::THROUGH;
use crate::views::Shape;

/// How far apart the places looked at across the cut are, mm.
const APART: f64 = 0.2;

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
    pub(crate) fn add(&mut self, along: &[Vec<Point>], radius: f64, [depth, top]: [f64; 2], thick: f64) {
        let Some((shape, r)) = self.bar else {
            return;
        };
        // How thick the tab is at a place `y` across the bar.
        let there = |y: f64| {
            let half = shape.roof_at(y - r);
            // The cut stops short of the underside: what is under it holds too.
            if r + half >= depth {
                return thick;
            }
            (half.min(r - top) + half).clamp(0.0, thick)
        };
        for line in along.iter().filter(|line| line.len() >= 2) {
            let steps = (2.0 * radius / APART).ceil().max(1.0) as usize;
            let least = (0..=steps)
                .map(|k| {
                    let off = radius * (2.0 * k as f64 / steps as f64 - 1.0);
                    (0..line.len()).map(|i| there(line[i][1] + off * across(line, i))).sum::<f64>() / line.len() as f64
                })
                .fold(f64::INFINITY, f64::min);
            self.tabs.push((least, thick));
        }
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

/// How far up the page a step of 1 mm straight across a line goes, at its
/// point `i`.
fn across(line: &[Point], i: usize) -> f64 {
    let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx.hypot(dy);
    if long > 0.0 { dx / long } else { 0.0 }
}

/// A thickness in words, never more than it is: to a tenth.
fn said_mm(v: f64) -> String {
    let tenths = (v * 10.0 + 1e-6).floor() / 10.0;
    if tenths > 0.0 { format!("{tenths} mm") } else { "less than 0.1 mm".to_string() }
}
