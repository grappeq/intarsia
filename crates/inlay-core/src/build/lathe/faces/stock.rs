//! What stands of the bar while a step on picked faces is planned: the bar as it was put in,
//! cut with every line as it is laid. It says where the mill meets material and how high, for
//! how a line is entered and how deep its passes go. That the part is not cut is no matter of
//! it: the ways themselves keep off that.

use super::round::turning;
use super::taken::{Pose, Stands};
use super::super::super::num;
use crate::around::{Around, Stroke};
use crate::geom::length;
use crate::lathe::faces::Sweep;
use crate::project::Project;
use crate::sim::ToolProfile;
use crate::toolpath::P3;
use crate::tools::Tool;
use crate::views::Shape;

/// The cells of the bar, mm: a share of the radius of the narrowest mill, and between these.
const OF_THE_RADIUS: f64 = 0.15;
const CELLS: [f64; 2] = [0.1, 0.3];

pub(super) struct Standing {
    shape: Shape,
    bar: Around,
    /// Each line out from the axis: its row and direction.
    rows: Vec<(usize, f64)>,
    /// The same bar as closely as what a cut takes at once is to be known.
    stands: Stands,
    /// How often a cut took more than its row's depth all the same, and the most over it and what
    /// the row says there, mm.
    over: (usize, [f64; 2]),
}

/// Over a row's depth by no more than this a cut takes no more than that, mm.
const NO_MORE: f64 = 0.05;

/// Where a mill stands: the bar's angle, across it, and its radius.
#[derive(Debug, Clone, Copy)]
pub(super) struct At {
    pub(super) angle: f64,
    pub(super) across: f64,
    pub(super) radius: f64,
}

impl Standing {
    pub(super) fn uncut(shape: Shape, long: f64, narrowest: f64) -> Standing {
        let bar = Around::uncut(shape, long, (narrowest * OF_THE_RADIUS).clamp(CELLS[0], CELLS[1]));
        let rows = (0..bar.map().ny + shape.corners().len()).map(|row| (row, bar.direction(row))).collect();
        Standing { shape, bar, rows, stands: Stands::uncut(shape, long), over: (0, [0.0; 2]) }
    }

    /// The bar of a project as it is put in, for the `mills` of a step.
    pub(super) fn of<T>(project: &Project, mills: &[(&Tool, T)]) -> Result<Standing, Vec<String>> {
        let shape = Shape::of(project).ok_or_else(|| vec!["Internal error: the shape of the bar is not known.".to_string()])?;
        let [long, ..] = crate::views::size_of(project);
        let narrowest = mills.iter().map(|(tool, _)| tool.diameter / 2.0).fold(f64::INFINITY, f64::min);
        Ok(Standing::uncut(shape, long, narrowest))
    }

    pub(super) fn cell(&self) -> f64 {
        self.bar.map().cell
    }

    /// How a line is cut that `goes` in one of a few ways: the first in which no cut takes more at
    /// once than `stepdown`, and else the one that takes the least over it. Each is given by the
    /// straight moves it comes to, and is handed what stands under the mill for the next.
    pub(super) fn least_at_once<T>(&mut self, radius: f64, stepdown: f64, ways: &mut [&mut dyn FnMut(&mut Stands) -> (T, Vec<[Pose; 2]>)]) -> Option<T> {
        let mut least: Option<(f64, T, Vec<[Pose; 2]>)> = None;
        for way in ways {
            let (went, moves) = way(&mut self.stands);
            let takes = self.stands.tried(radius, &moves, stepdown + NO_MORE);
            if takes == 0.0 {
                self.stands.keep();
                return Some(went);
            }
            self.stands.back();
            if least.as_ref().is_none_or(|(least, ..)| takes < *least) {
                least = Some((takes, went, moves));
            }
        }
        let (takes, went, moves) = least?;
        self.stands.tried(radius, &moves, stepdown + NO_MORE);
        self.stands.keep();
        self.over.0 += 1;
        if takes - stepdown > self.over.1[0] - self.over.1[1] {
            self.over.1 = [takes, stepdown];
        }
        Some(went)
    }

    /// Cuts the bar with straight moves where none takes more at once than `stepdown`: the most
    /// one takes, or None and the bar as it was. For [`Standing::least_at_once`] alone: the
    /// coarser bar is not cut.
    pub(super) fn holds(&mut self, radius: f64, stepdown: f64, moves: &[[Pose; 2]]) -> Option<f64> {
        if self.stands.tried(radius, moves, stepdown + NO_MORE) > 0.0 {
            self.stands.back();
            return None;
        }
        self.stands.keep();
        Some(self.stands.met)
    }

    /// How high material stands at the most about the mill at each of `at`, with all that is
    /// within `about` of it.
    pub(super) fn highest(&mut self, radius: f64, about: f64, at: &[Pose]) -> Vec<f64> {
        at.iter().map(|pose| self.stands.highest(radius + about, *pose)).collect()
    }

    /// What is said of cuts that took more at once than their row's depth.
    pub(super) fn said(&self) -> Option<String> {
        let (count, [takes, stepdown]) = self.over;
        let times = if count == 1 { "Once".to_string() } else { format!("{count} times") };
        (count > 0).then(|| format!("{times} a cut takes more material at once than its row's {} mm: up to {} mm.", num(stepdown), num((takes * 10.0).ceil() / 10.0)))
    }

    /// How much stood over a place of the part on the way out from the axis before any cut, less
    /// than nothing where the bar did not go so far out.
    pub(super) fn was_over(&self, [_, y, z]: P3) -> f64 {
        self.shape.roof_over(y.atan2(z).to_degrees(), 0.0, 0.0) - length(y, z)
    }

    /// A height clear of all of it.
    pub(super) fn clear(&self) -> f64 {
        self.bar.sweeps() + 1.0
    }

    /// Cuts it with straight pieces from each place to the next, all at one line.
    pub(super) fn cut(&mut self, tool: &Tool, at: At, pieces: &[[[f64; 2]; 2]]) {
        let profile = ToolProfile::of(tool);
        let mut cutting = self.bar.cutting();
        for [from, to] in pieces {
            let [from, to] = [from, to].map(|p| [p[0], at.across, p[1]]);
            cutting.cut(&profile, &Stroke { from, to, turned: [at.angle; 2] });
        }
    }

    /// Cuts it with straight pieces of a sweep, each from an angle and a height to the next.
    pub(super) fn sweep(&mut self, tool: &Tool, sweep: &Sweep, pieces: &[[[f64; 2]; 2]]) {
        let profile = ToolProfile::of(tool);
        let mut cutting = self.bar.cutting();
        for [from, to] in pieces {
            for [a, b] in turning(sweep, *from, *to) {
                let at = |p: [f64; 3]| [sweep.along, p[1], p[2]];
                cutting.cut(&profile, &Stroke { from: at(a), to: at(b), turned: [a[0], b[0]] });
            }
        }
    }

    /// How high material stands at the most under the mill with its middle at each of `places`
    /// along the bar, from the axis: far under it where nothing does. With `edge` every cell
    /// counts that any of the mill is over, and else what is under its rim by less than half a
    /// cell does not: a cell stands there whose middle no mill came to, after a line that
    /// hardly differs too.
    pub(super) fn tops(&self, at: At, places: &[f64], edge: bool) -> Vec<f64> {
        let map = self.bar.map();
        let (radius, wider) = if edge { (at.radius, map.cell / 2.0) } else { (at.radius - map.cell / 2.0, 0.0) };
        // Those nearest to straight up first: none after them reaches higher than the circle
        // swept does there.
        let mut rays: Vec<(usize, f64, f64)> = self.rows.iter().map(|(row, direction)| {
            let (sin, cos) = (direction - at.angle).to_radians().sin_cos();
            (*row, sin, cos)
        }).collect();
        rays.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        places.iter().map(|x| {
            let column = |x: f64| map.column_of(x).floor().clamp(0.0, map.nx as f64) as usize;
            let columns: Vec<(usize, f64)> = (column(x - radius)..(column(x + radius) + 1).min(map.nx)).filter_map(|i| {
                let off = ((map.centre(i, 0)[0] - x).abs() - wider).max(0.0);
                (off < radius).then(|| (i, (radius * radius - off * off).sqrt()))
            }).collect();
            let mut top = f64::NEG_INFINITY;
            for (row, sin, cos) in &rays {
                if (self.bar.sweeps() * cos).max(0.0) <= top {
                    break;
                }
                for (i, half) in &columns {
                    // From where to where along the ray it is under the mill.
                    let long = self.bar.at(*i, *row);
                    let [low, high] = [at.across - half, at.across + half];
                    let [from, to] = if sin.abs() < 1e-9 {
                        if low > 0.0 || high < 0.0 { continue }
                        [0.0, long]
                    } else {
                        let ends = [low / sin, high / sin];
                        [ends[0].min(ends[1]).max(0.0), ends[0].max(ends[1]).min(long)]
                    };
                    if from <= to {
                        top = top.max(if *cos > 0.0 { to * cos } else { from * cos });
                    }
                }
            }
            top
        }).collect()
    }
}

#[cfg(test)]
mod tests;
