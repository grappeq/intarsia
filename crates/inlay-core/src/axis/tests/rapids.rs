//! No rapid of a file on the axis takes the tool, or what stands over it, into or near
//! the chuck, the tailstock or the stretch of the bar in the jaws: the rule
//! every such file keeps, read from its text and held against the places as
//! they are worked out here by hand.
//!
//! The rule is of how a file is made ([`crate::toolpath::PathBuilder`],
//! `build/output.rs`, [`InFile::turned`]):
//!
//! - A rapid that goes across at all goes no lower than the step's height of
//!   travel, all of the way.
//! - One below that height goes straight up or straight down, and its low end
//!   is an end of a cut of the same step and tool. So whatever it reaches
//!   into, that cut reaches into too, and gives no file.
//! - At a change of tool, a turn and the file's end the tool is up, and at the
//!   first and the last of these at the back ([`super::back_first`]).
//!
//! [`keeps`] asks all three of a file, and beside them, with no regard to
//! them, what the tool, its collet and the housing meet on every rapid. The kinds of step
//! are in `rapids_drawn` and `rapids_tied`, joined files in `rapids_joined`,
//! and what a file is refused for that breaks the rule in `rapids_said`.

use std::collections::HashSet;

use super::*;
use crate::build::Built;
use crate::gcode::{interpret_on_axis, Segment};
use crate::project::Setup;
use crate::toolpath::P3;
use crate::tools::Tool;

/// Where the jaws' face stands in a file, an X of it.
const JAWS: f64 = 44.0;

/// What a number read from a file may be off, mm.
const OFF: f64 = 0.002;

/// The bar in the numbers of a file: X from X0, Y and Z from the axis.
struct There {
    held: f64,
    long: f64,
    deep: f64,
    thick: f64,
    round: bool,
    chuck: f64,
    tailstock: Option<f64>,
    keep: f64,
    /// The collet and the housing: the radius of each, and how far over the
    /// collet's bottom it begins.
    over: [(f64, f64); 2],
}

impl There {
    fn of(p: &Project) -> There {
        let bar = p.base.held.bar().unwrap();
        let axis = p.machine.axis.unwrap();
        let (long, deep) = p.design.as_ref().unwrap().placed_size();
        There {
            held: bar.in_chuck.unwrap(),
            long,
            deep,
            thick: p.base.thickness,
            round: bar.shape == BarShape::Round,
            chuck: axis.chuck_diameter.unwrap_or(50.0) / 2.0,
            tailstock: bar.tailstock.then(|| axis.tailstock_diameter.unwrap_or(70.0) / 2.0),
            keep: axis.clearance.unwrap_or(2.0),
            over: [(p.machine.holder_diameter.unwrap() / 2.0, 0.0), (p.machine.spindle_diameter.unwrap() / 2.0, p.machine.holder_height.unwrap())],
        }
    }

    /// The furthest the bar reaches from the axis as it turns.
    fn sweeps(&self) -> f64 {
        if self.round { self.thick / 2.0 } else { self.deep.hypot(self.thick) / 2.0 }
    }

    /// The highest the bar is `y` across, turned to `degrees`; None beside it.
    fn top(&self, degrees: f64, y: f64) -> Option<f64> {
        if self.round {
            let r = self.thick / 2.0;
            return (y.abs() < r).then(|| (r * r - y * y).sqrt());
        }
        let (s, c) = degrees.to_radians().sin_cos();
        // Between its four sides: the side first at the back looks to c, s
        // and the one first up to -s, c.
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        for (ny, nz, h) in [(c, s, self.deep / 2.0), (-s, c, self.thick / 2.0)] {
            for (ny, nz) in [(ny, nz), (-ny, -nz)] {
                if nz.abs() < 1e-9 {
                    if ny * y >= h {
                        return None;
                    }
                } else if nz > 0.0 {
                    high = high.min((h - ny * y) / nz);
                } else {
                    low = low.max((h - ny * y) / nz);
                }
            }
        }
        (low < high).then_some(high)
    }

    /// How near what stands over `[x, y]` from `z` up is to the chuck and the
    /// tailstock.
    fn near(&self, [x, y, z]: P3) -> f64 {
        let to = |past: f64, radius: f64| past.max(0.0).hypot((y.hypot(z.max(0.0)) - radius).max(0.0));
        let chuck = to(x - JAWS, self.chuck);
        self.tailstock.map_or(chuck, |radius| chuck.min(to(JAWS - self.held + self.long - x, radius)))
    }

    /// Whether what stands over `[x, y]` from `z` up is in the bar where the
    /// jaws hold it.
    fn in_the_held(&self, degrees: f64, [x, y, z]: P3) -> bool {
        x > JAWS - self.held + OFF && x < JAWS - OFF && self.top(degrees, y).is_some_and(|top| z < top - OFF)
    }
}

/// Points under a round `r` wide that stands at `[x, y]`, how far from its
/// middle each is.
fn under(r: f64, [x, y, _]: P3) -> impl Iterator<Item = (f64, [f64; 2])> {
    [0.0, 0.5, 1.0].into_iter().flat_map(move |part| {
        (0..24).map(move |k| {
            let (s, c) = (f64::from(k) * 15.0).to_radians().sin_cos();
            (r * part, [x + r * part * c, y + r * part * s])
        })
    })
}

/// What a tool that stands with its tip at `at`, sticking out `out` of its
/// collet, meets there, the housing over it too.
fn meets(there: &There, degrees: f64, tool: &Tool, out: f64, at: P3) -> Option<&'static str> {
    let z = at[2];
    let widest = tool.diameter.max(tool.shank_diameter) / 2.0;
    if under(widest, at).any(|(_, [x, y])| there.near([x, y, z]) < there.keep - OFF) {
        return Some("the tool near a place");
    }
    if there.over.iter().any(|(r, up)| under(*r, at).any(|(_, [x, y])| there.near([x, y, z + out + up]) < there.keep - OFF)) {
        return Some("the holder near a place");
    }
    let up = |r: f64| tool.underside_height(r).unwrap_or(0.0);
    if under(tool.diameter / 2.0, at).any(|(r, [x, y])| there.in_the_held(degrees, [x, y, z + up(r)])) {
        return Some("the edges in the held bar");
    }
    let begins = tool.shoulder_length.or(tool.flute_length).unwrap_or(up(tool.diameter / 2.0));
    if under(tool.shank_diameter / 2.0, at).any(|(_, [x, y])| there.in_the_held(degrees, [x, y, z + begins])) {
        return Some("the shank in the held bar");
    }
    let in_the_held = |(r, up): &(f64, f64)| under(*r, at).any(|(_, [x, y])| there.in_the_held(degrees, [x, y, z + out + up]));
    there.over.iter().any(in_the_held).then_some("the holder in the held bar")
}

/// How many rapids of a file go across, and how many end below the height of
/// travel.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct Rapids {
    pub across: usize,
    pub low: usize,
}

/// What of the rule the file `built` of `p` breaks. `simulated`: how far its
/// bits stick out has been worked out over the material too.
pub(super) fn broken(p: &Project, built: &Built, simulated: bool) -> Result<Rapids, String> {
    let there = There::of(p);
    super::back_first::goes_back(p, built)?;
    // Each part of a joined file from its comment on; any other is one step's.
    let mut parts: Vec<(u32, f64)> = Vec::new();
    for (line, text) in (1u32..).zip(built.gcode.lines()) {
        if let Some((_, name)) = text.strip_prefix("(Step ").and_then(|text| text.strip_suffix(')')).and_then(|text| text.split_once(": ")) {
            let step = p.steps.iter().find(|step| step.name == name).ok_or(format!("no step {name}"))?;
            parts.push((line, there.sweeps() + Setup::of(p, step).safe_height));
        }
    }
    if parts.is_empty() {
        let name = built.program.name.rsplit(" - ").next().unwrap();
        let step = p.steps.iter().find(|step| step.name == name).ok_or(format!("no step {name}"))?;
        parts.push((0, there.sweeps() + Setup::of(p, step).safe_height));
    }
    let highest = parts.iter().map(|part| part.1).fold(f64::NEG_INFINITY, f64::max);
    let high = super::back_first::height_of(&built.gcode);
    if high < highest - OFF {
        return Err(format!("the bar is crossed at {high}, below {highest}"));
    }
    // No turn is below it but those made at the back.
    let read = interpret_on_axis(&built.gcode, [0.0; 3], high).map_err(|why| why.to_string())?;
    let part_of = |line: u32| parts.iter().rposition(|part| part.0 <= line).unwrap();
    let travel = |s: &Segment| parts[part_of(s.line)].1 - OFF;
    let point = |p: P3| p.map(|v| (v * 1000.0).round() as i64);
    let mut cut_to = HashSet::new();
    for s in read.segments.iter().filter(|s| !s.rapid) {
        cut_to.extend([s.from, s.to].map(|p| (part_of(s.line), s.tool, point(p))));
    }
    let changes: Vec<u32> = (1u32..).zip(built.gcode.lines()).filter(|(_, text)| text.starts_with("M6 ") || *text == "G28").map(|(line, _)| line).collect();
    if changes.len() < 2 {
        return Err("no tool, or no end".into());
    }
    for change in changes {
        if let Some(last) = read.segments.iter().rfind(|s| s.line < change).filter(|s| s.to[2] < travel(s)) {
            return Err(format!("the tool is down at line {change}: {last:?}"));
        }
    }
    let mut seen = Rapids::default();
    for s in read.segments.iter().filter(|s| s.rapid) {
        let tool = &built.program.tools.iter().find(|t| t.number == s.tool).unwrap().tool;
        let low = if s.from[2] < s.to[2] { s.from } else { s.to };
        let across = (s.from[0] - s.to[0]).hypot(s.from[1] - s.to[1]);
        if across > 0.0 {
            seen.across += 1;
            if low[2] < travel(s) {
                return Err(format!("across below {}: {s:?}", travel(s)));
            }
        } else if low[2] < travel(s) {
            seen.low += 1;
            if !cut_to.contains(&(part_of(s.line), s.tool, point(low))) {
                return Err(format!("down to where nothing is cut: {s:?}"));
            }
        }
        let degrees = read.turns.iter().rfind(|t| t.line < s.line).unwrap().a;
        let said = built.stick_out.iter().find(|out| out.number == s.tool).unwrap();
        let out = if simulated { said.least.unwrap_or(0.0) } else { said.least.unwrap_or(200.0) };
        // Without the simulation what is said of the holder is of the places.
        let what = |at: P3| meets(&there, degrees, tool, out, at).filter(|what| simulated || *what != "the holder in the held bar");
        let parts = across.ceil().max(1.0) as usize;
        for k in 0..=parts {
            let t = k as f64 / parts as f64;
            if let Some(what) = what([0, 1, 2].map(|i| s.from[i] + t * (s.to[i] - s.from[i]))) {
                return Err(format!("{what}: {s:?}"));
            }
        }
    }
    Ok(seen)
}

/// The file keeps the rule, and has both kinds of rapid to keep it with.
pub(super) fn keeps(p: &Project, built: &Built, simulated: bool, what: &str) -> Rapids {
    let seen = broken(p, built, simulated).unwrap_or_else(|why| panic!("{what}: {why}"));
    assert!(seen.low > 0, "{what}: {seen:?}");
    seen
}

/// Whether `why` is what a step says of the places, and nothing else.
pub(super) fn of_a_place(why: &[String]) -> bool {
    !why.is_empty() && why.iter().all(|line| ["the chuck's jaws", "the tailstock"].iter().any(|place| line.contains(place)) && !line.contains("Internal"))
}

/// The bar turned by hand: 44 by 30 at 30 degrees is highest at its back
/// corner, 22 sin 30 + 15 cos 30 = 23.990 over the axis at 22 cos 30 - 15 sin
/// 30 = 11.553 across.
#[test]
fn the_bar_as_it_is_worked_out_here() {
    let there = |round| There { held: 10.0, long: 120.0, deep: 44.0, thick: 30.0, round, chuck: 25.0, tailstock: Some(35.0), keep: 2.0, over: [(1.5, 0.0), (10.0, 2.0)] };
    let bar = there(false);
    let near = |got: Option<f64>, want: f64| assert!((got.unwrap() - want).abs() < 1e-3, "{got:?} {want}");
    near(bar.top(0.0, 21.9), 15.0);
    near(bar.top(90.0, 14.9), 22.0);
    near(bar.top(180.0, -21.9), 15.0);
    near(bar.top(30.0, 11.553), 23.99);
    near(bar.top(30.0, 0.0), 15.0 / 0.75f64.sqrt());
    near(there(true).top(30.0, 9.0), 12.0);
    assert!(bar.top(90.0, 15.1).is_none() && bar.top(0.0, -22.1).is_none());
    assert!((bar.near([47.0, 0.0, 29.0]) - 5.0).abs() < 1e-9 && (bar.near([160.0, 0.0, 38.0]) - 3.0).abs() < 1e-9);
}
