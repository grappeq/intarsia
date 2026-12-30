//! What stands on a part as the round stock sees it, once a list has turned the bar.
//!
//! A line is held against the most that the part reaches along it and its eight
//! neighbours, as the flat check holds a cell ([`crate::against::difference`]): so a
//! shoulder that falls between two lines leaves nothing.
//!
//! **It is of the part's own length alone.** Where the part is not on a line and all
//! its neighbours nothing is said: the rest of the bar, a neck and a stem past the
//! part's ends are no material left on it. What a neck or a stem covers of the part is.
//!
//! **In two.** What stands further out than the part reaches anywhere round it, at that
//! place along the bar, is what turning leaves: more to turn, a corner no mill
//! reaches, a neck. What stands under that is what no turning can take, on a flat, in a
//! hole or a slot: it is for other steps, and no fault of the ones that turn.

use serde::Serialize;

use super::part::{middle_of, rounded, AS_DEEP};
use super::Around;
use crate::against::HAIR;

/// What stands on a part, seen round.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundLeft {
    /// Further out than the part reaches anywhere round it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over_outline: Option<LeftRound>,
    /// Under that, where the part is not round: for other steps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub for_other_steps: Option<LeftRound>,
}

/// Material left on a part, found on the round stock.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftRound {
    /// How thick at most, mm along a line from the axis, to a ten-thousandth.
    pub most: f64,
    /// Where that is: mm along the bar from its low end, to a hundredth, and
    /// degrees round it as [`crate::axis::Angle`] counts, to a tenth.
    pub along: f64,
    pub round: f64,
    /// Over how much of the part's surface, mm², and how much there is of it, mm³, to a
    /// hundredth, where it comes to the smallest difference said.
    pub area: f64,
    pub volume: f64,
}

/// One of the two as it is gathered line by line.
#[derive(Default)]
struct Gather {
    most: f64,
    at: Vec<usize>,
    area: f64,
    volume: f64,
}

impl Gather {
    /// Adds a line where material stands from `under` to `over`, mm from the axis.
    fn add(&mut self, index: usize, [under, over]: [f64; 2], wedge: f64) {
        let left = over - under;
        self.area += under * wedge;
        self.volume += (over * over - under * under) / 2.0 * wedge;
        if left > self.most + AS_DEEP {
            (self.most, self.at) = (left, vec![index]);
        } else if left >= self.most - AS_DEEP {
            self.most = self.most.max(left);
            self.at.push(index);
        }
    }

    fn found(self, now: &Around) -> Option<LeftRound> {
        let nx = now.map().nx;
        let index = middle_of(now, self.at)?;
        Some(LeftRound {
            most: rounded(self.most, 1e4),
            along: rounded(now.map().centre(index % nx, 0)[0], 100.0),
            round: rounded(now.direction(index / nx), 10.0) % 360.0,
            area: rounded(self.area, 100.0),
            volume: rounded(self.volume, 100.0),
        })
    }
}

/// How far out a part whose lines reach to `most` does at each of the `nx` places along
/// the bar, all round it.
pub(super) fn outline_of(most: &[f32], nx: usize) -> Vec<f32> {
    let mut outline = vec![f32::NAN; nx];
    for row in most.chunks(nx) {
        for (reach, z) in outline.iter_mut().zip(row) {
            *reach = reach.max(*z);
        }
    }
    outline
}

/// Whether what stands on a line comes to `smallest` over the part's outline there, and
/// whether it does under that: how far the part reaches along the line, its outline and
/// where the stock stands, mm from the axis.
pub(super) fn says_left([part, outline, stands]: [f64; 3], smallest: f64) -> [bool; 2] {
    let said = f64::from(smallest as f32 - HAIR);
    [stands - outline >= said, stands.min(outline) - part >= said]
}

/// What the bar `now` holds on a part whose lines are `least` and `most`
/// ([`super::both_lines_of`]), of either kind where it comes to `smallest` or more.
/// None where neither does.
pub fn left_on([least, most]: [&[f32]; 2], now: &Around, smallest: f64) -> Option<RoundLeft> {
    let map = now.map();
    let nx = map.nx;
    if least.len() != map.z.len() || most.len() != map.z.len() {
        return None;
    }
    let outline = outline_of(most, nx);
    let wedge = std::f64::consts::TAU / map.ny as f64 * map.cell;
    let from_the_axis = |z: f32| (now.sweeps() + f64::from(z)).max(0.0);
    let (mut over, mut under) = (Gather::default(), Gather::default());
    for (index, ((least, most), z)) in least.iter().zip(most).zip(&map.z).enumerate() {
        if least.is_nan() {
            continue;
        }
        let [part, outline, stands] = [*most, outline[index % nx], *z].map(from_the_axis);
        let [is_over, is_under] = says_left([part, outline, stands], smallest);
        if is_over {
            over.add(index, [outline, stands], wedge);
        }
        if is_under {
            under.add(index, [part, stands.min(outline)], wedge);
        }
    }
    let both = RoundLeft { over_outline: over.found(now), for_other_steps: under.found(now) };
    (both.over_outline.is_some() || both.for_other_steps.is_some()).then_some(both)
}
