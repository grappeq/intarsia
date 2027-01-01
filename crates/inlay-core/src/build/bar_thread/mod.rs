//! A step that cuts an outside thread on a part, while the bar turns ([`BarThread`]): by its numbers on
//! a round peg, or as it is drawn on the part. What refuses it, and its file. "The cut" of
//! `docs/design/bar-thread-plan.md`.
//!
//! - **The numbers** ([`numbers`]) are [`crate::screws`]', or read from the picked thread ([`drawn`]):
//!   from there on both are one. Where the V's passes lie across the groove for them is
//!   [`across`]'s, and from where to where along the bar they go [`along`]'s.
//! - **What of the V does not cut** may go into nothing that stands of the bar beside the thread
//!   ([`bare`]).
//! - **Each pass** goes along one groove after the other, depth by depth from what stands of the
//!   bar, as the grooves of a part are cut ([`super::grooves::passes`], [`super::grooves::bar`]).
//! - **What is refused and said** in words is mostly [`said`]'s.
//! - **What it asks to be cut and leaves of the bar**, for the check of the cut bar against the part
//!   and for how far the bar sticks out, is [`stands`]'.
//! - **For the page** are the pegs of a part ([`pegs`]), the threads drawn on it ([`listed`]) and what
//!   a step comes to before it is built ([`facts`]).

mod across;
mod along;
mod bare;
mod drawn;
pub mod facts;
pub mod listed;
mod numbers;
pub mod pegs;
mod said;
mod stands;
mod task;

pub(super) use stands::above;
pub(crate) use stands::{groove_asked, GrooveAsked};
pub use task::BarThread;

use super::grooves::bar::Bar;
use super::grooves::passes::{self, within_a_turn, Into, Place};
use super::counts::Counted;
use super::lathe::{bends, gaps_said, hundredth, others_within, out_of_the_bar, slowest_said, stretch_of, told_apart, within, AtHand};
use super::turning_file::{Made, Turned};
use super::turning_tasks::{up, OnTheAxis, SAME_PLACE};
use super::{num, Built, Means, Setup};
use crate::lathe::faces::{Cutter, Tip};
use crate::lathe::{beside_the_axis, least_round};
use crate::parts::Parts;
use crate::project::{PlacedModel, Project};
use crate::sim::ToolProfile;
use crate::surface::gaps;
use crate::toolpath::ProgramTool;
use crate::tools::{CuttingSettings, Tool, ToolKind};
use across::{Across, Pass};
use along::{Along, Turns, DOWN, OVER};
use numbers::Numbers;
use said::{thickness, thickness_down, WHAT};

/// A peg is of one thickness where that differs by no more, mm across.
const ONE_THICKNESS: f64 = 0.02;
/// How much of the turn a peg is round for at the least.
const ROUND: f64 = 0.5;
/// How far a bar may stand over the peg, mm across.
const THICKER: f64 = 0.05;
/// How far apart the places are at which the bar is asked how thick it stands, mm.
const APART: f64 = 0.1;
/// Less of a thread than this that is not whole is not said, mm.
const SHORT: f64 = 0.05;
/// A cut that goes at less than this share of its feed is said, for the axis turns no faster.
const SLOW: f64 = 0.99;

/// What refuses the step that can be said without the part's triangles: `ends` where along the bar
/// the part begins and ends, where that is known.
pub(super) fn refusals(project: &Project, task: &BarThread, ends: Option<[f64; 2]>) -> Vec<String> {
    let mut errors = said::checked(project, task).err().unwrap_or_default();
    if let (Some(ends), Some(_), Some(_), None) = (ends, task.from, task.to, task.drawn) {
        errors.extend(stretch_of(task.from, task.to, ends).err());
    }
    errors
}

/// How thick the peg is from one place along the bar to another, across, or why it is none.
fn peg(placed: &PlacedModel, part: &OnTheAxis, [from, to]: [f64; 2]) -> Result<f64, Vec<String>> {
    // A shoulder at an end of the stretch is not of it.
    let [a, b] = [from + SAME_PLACE, to - SAME_PLACE];
    let most = part.outline.furthest(a, b);
    let least = part.outline.points().iter().filter(|p| (a..=b).contains(&p[0])).map(|p| p[1]).fold(part.outline.at(a).min(part.outline.at(b)), f64::min);
    let round = least_round(&part.triangles, &part.outline, a, b).unwrap_or(0.0);
    if b > a && 2.0 * (most - least) <= ONE_THICKNESS + 1e-6 && round >= ROUND {
        return Ok(2.0 * most);
    }
    let [low, high] = [from, to].map(|x| hundredth(x - part.ends[0]));
    let mut errors = vec![format!("\"{}\" is not round and of one thickness from {low} to {high} mm: a thread by its numbers goes on such a peg alone. Where the part has a thread drawn there, draw the peg plain.", placed.name)];
    let off = beside_the_axis(&part.triangles, from, to).filter(|off| *off > SAME_PLACE);
    errors.extend(off.map(|off| format!("The middle of \"{}\" lies {} mm off the bar's axis there.", placed.name, hundredth(off))));
    Err(errors)
}

/// What a step asks for on its part, for the moves and for what is asked of them alike.
struct Asked {
    numbers: Numbers,
    /// From where to where along the bar the peg goes, or the crests of a drawn thread.
    stretch: [f64; 2],
    /// How far out that reaches from the axis.
    skin: f64,
}

impl Asked {
    fn of(project: &Project, task: &BarThread, placed: &PlacedModel, part: &OnTheAxis, parts: &Parts) -> Result<Asked, Vec<String>> {
        let Some(point) = task.drawn else {
            let stretch = stretch_of(task.from, task.to, part.ends).map_err(|why| vec![why])?;
            return Ok(Asked { numbers: Numbers::typed(task, part.ends[0]), stretch, skin: peg(placed, part, stretch)? / 2.0 });
        };
        let model = parts.of(placed).ok_or_else(|| vec![parts.why_not(placed)])?;
        let thread = drawn::picked(project, placed, model, &OnTheAxis::about(project, &model.as_given()), point)?;
        let (stretch, skin) = drawn::crests(&part.outline, &thread);
        Ok(Asked { numbers: Numbers::drawn(&thread, task.thinner), stretch, skin })
    }
}

/// Builds the step of the part `placed`, at hand as `part`, or every reason it is not cut. `parts`
/// holds those of the steps above it, and `not_run` which of them the list found not to count as cut.
pub(super) fn built(project: &Project, index: usize, task: &BarThread, placed: &PlacedModel, part: &OnTheAxis, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    let errors = refusals(project, task, Some(part.ends));
    if !errors.is_empty() {
        return Err(errors);
    }
    let tool = said::checked(project, task)?;
    // All of the part: what is at hand of it for the outline leaves out the faces that stand upright.
    let whole = parts.of(placed).map(|model| OnTheAxis::about(project, &model.as_given())).ok_or_else(|| vec![parts.why_not(placed)])?;
    if let Some((from, to)) = gaps(&whole) {
        return Err(vec![gaps_said(&placed.name, part.ends[0], [from, to])]);
    }
    let turned = Turned::of(project, index)?;
    let asked = Asked::of(project, task, placed, part, parts)?;
    if let Some(out) = out_of_the_bar(project, placed, &part.triangles, asked.stretch) {
        return Err(vec![out]);
    }
    let bar = Bar::before(project, index, placed.id, part, parts, true).ok_or_else(|| vec![super::NEEDS_THE_AXIS.to_string()])?;
    let mut made = Job { project, index, task, placed, part, tool, cutter: &bare::cutter_of(tool), tip: task.drawn.map(|_| Tip::new(&whole)).as_ref(), asked: &asked }.made(&turned, bar)?;
    let others = AtHand::above(project, index, parts, Some(placed.id));
    let at_hand = |id: u32| if id == placed.id { Some(part) } else { others.get(id) };
    let left = GrooveAsked::of(project, task, part, parts).map(|groove| groove.leaves());
    made.warnings.extend(bends(&Counted { project, parts, not_cut: not_run }, index, &at_hand, None, None, left.into_iter().collect(), turned.sweeps()));
    turned.built(made)
}

/// A cutter with its row, and what is said of them.
type Rows<'a> = (Vec<(&'a Tool, CuttingSettings)>, Vec<String>, Vec<String>);

struct Job<'a> {
    project: &'a Project,
    index: usize,
    task: &'a BarThread,
    placed: &'a PlacedModel,
    part: &'a OnTheAxis,
    tool: &'a Tool,
    cutter: &'a Cutter,
    /// All of the part, where the thread is drawn on it.
    tip: Option<&'a Tip>,
    asked: &'a Asked,
}

/// How the V is to go by a thread's numbers and what stands beside it, whatever stands of the bar.
struct Laid<'a> {
    across: Across<'a>,
    /// How low its tip goes.
    low: f64,
    along: Along<'a>,
    /// Its way on the middle of each groove.
    middles: Vec<Vec<Place>>,
}

impl Laid<'_> {
    /// The stretch that is of all grooves' `one`.
    fn of_all(&self, one: impl Fn(&[Place]) -> Option<[f64; 2]>) -> Option<[f64; 2]> {
        self.middles.iter().map(|way| one(way)).reduce(|all, one| all.zip(one).map(|([a, b], [c, d])| [a.max(c), b.min(d)])).flatten().filter(|[a, b]| b > a)
    }

    /// From where to where along the bar the thread is whole.
    fn whole(&self) -> Option<[f64; 2]> {
        self.of_all(|way| self.along.whole(way, self.low))
    }

    /// The first place and the last at which the V is down on the middle.
    fn down(&self) -> Option<[f64; 2]> {
        self.of_all(|way| self.along.down(way, self.low))
    }

    /// The passes of each groove.
    fn passes(&self, ridge: f64) -> Vec<Pass> {
        self.across.passes(ridge).into_iter().map(|pass| self.along.out_of_the_corner(pass, &self.across, &Turns::of(self.across.numbers, 0))).collect()
    }
}

impl<'a> Job<'a> {
    /// Refused for what of the cutter and the numbers does not go together, and of the peg.
    fn laid(&self) -> Result<Laid<'a>, Vec<String>> {
        let Job { part, tool, cutter, .. } = *self;
        let Asked { numbers, stretch, skin } = self.asked;
        let (stretch, skin, thick) = (*stretch, *skin, 2.0 * skin);
        if let Some(why) = said::tip_too_wide(tool, numbers.pitch).or_else(|| said::peg_refused(numbers, thick)) {
            return Err(vec![why]);
        }
        let across = Across { numbers, skin, mill: &cutter.profile };
        let low = across.lowest();
        if thick <= 2.0 * low {
            return Err(vec![said::tip_refused(numbers, tool, thick)]);
        }
        self.fits(&across, low)?;
        let along = Along::of(&part.outline, cutter, stretch, [low, skin], numbers.pitch, across.half(skin));
        let along = if let Some(tip) = self.tip { along.drawn_on(tip, numbers.nearer) } else { along };
        let middles = (0..numbers.starts).map(|start| along.way(Pass { aside: 0.0, low }, &Turns::of(numbers, start))).collect();
        Ok(Laid { across, low, along, middles })
    }

    /// Where the V's shank is taken to begin, if the thread would go further with none: it is not known then
    /// whether that holds the V up.
    fn held_by_a_taken_shank(&self, laid: &Laid) -> Option<String> {
        let taken = bare::shank_taken(self.tool, self.cutter)?;
        let without = Cutter { shank: None, ..self.cutter.clone() };
        let free = Job { cutter: &without, ..*self }.laid().ok()?;
        let deep = |laid: &Laid| laid.middles.iter().flatten().map(|place| (self.asked.skin + OVER - place.low).max(0.0)).sum::<f64>();
        (deep(&free) > deep(laid) + DOWN).then(|| format!("{taken}."))
    }

    /// What refuses a thread that is whole nowhere, as it is laid.
    fn whole_nowhere(&self, laid: &Laid) -> String {
        let [from, to] = self.asked.stretch.map(|x| hundredth(x - self.part.ends[0]));
        let (keeps, mend) = if self.task.drawn.is_some() { ("the part", "Draw it longer") } else { ("what stands beside it", "Take a longer stretch") };
        let why = format!("The thread would be whole nowhere from {from} to {to} mm: {keeps} keeps \"{}\" up. {mend}, or draw a groove beside it.", self.tool.name);
        std::iter::once(why).chain(self.held_by_a_taken_shank(laid)).collect::<Vec<_>>().join(" ")
    }

    /// How the cutter goes into the bar by its row, with that and what is said of it.
    fn goes_in(&self, turned: &Turned<'a>) -> Result<(Rows<'a>, Into), Vec<String>> {
        let Job { project, index, task, tool, .. } = *self;
        let step = &project.steps[index];
        let slope = Setup::of(project, step).ramp_slope_for(project, project.cut_material(step, false));
        let ids: Vec<String> = task.tool_id.iter().cloned().collect();
        let rows = turned.mills_of(&ids, |_| (ToolKind::VBit, WHAT))?;
        let Some((_, row)) = rows.0.first() else { return Err(vec![format!("Choose {WHAT}.")]) };
        let into = Into { stepdown: row.stepdown, slope, width: tool.diameter, twice: task.twice };
        Ok((rows, into))
    }

    fn made(&self, turned: &Turned, mut bar: Bar) -> Result<Made, Vec<String>> {
        let Job { project, task, part, tool, cutter, .. } = *self;
        let Asked { numbers, stretch, skin } = self.asked;
        let (stretch, thick) = (*stretch, 2.0 * skin);
        let laid = self.laid()?;
        let Laid { low, along, middles, .. } = &laid;
        let low = *low;
        self.turned_down(&bar, along)?;

        let low_end = part.ends[0];
        let whole = laid.whole().ok_or_else(|| vec![self.whole_nowhere(&laid)])?;
        let passes = laid.passes(task.ridge);
        let ways: Vec<Vec<Place>> = (0..numbers.starts).flat_map(|start| passes.iter().map(move |pass| (start, *pass))).map(|(start, pass)| along.way(pass, &Turns::of(numbers, start))).filter(|way| way.len() > 1).collect();
        self.room(&ways)?;
        if let Some(why) = bare::refused(tool, cutter, &bar, &ways, stretch, part.ends) {
            return Err(vec![why]);
        }

        let ((rows, mut warnings, mut notes), into) = self.goes_in(turned)?;
        let Some((_, row)) = rows.first() else { return Err(vec![format!("Choose {WHAT}.")]) };
        let number = project.machine.first_tool;
        let mut path = turned.path(f64::INFINITY)?;
        let mut started = false;
        for way in &ways {
            let tops: Vec<[f64; 2]> = way.iter().map(|place| bar.under(&cutter.profile, place)).collect();
            if !started && way.iter().zip(&tops).any(|(place, [_, most])| *most > place.low) {
                path.start_at(number, tool, row, within_a_turn(way[way.len() - 1].angle));
                started = true;
            }
            // However little a pass beside the first may take, it is never left out: a flank would
            // stay thick by it.
            if started && passes::cut(&mut path, &into, way, &tops, f64::NEG_INFINITY) {
                bar.cut(&cutter.profile, way);
            }
        }
        if !started {
            return Err(vec!["There is nothing to cut: the bar is no thicker than the thread's root.".to_string()]);
        }

        warnings.extend(numbers.screw.as_ref().and_then(|screw| said::of_the_peg(screw, thick)));
        warnings.extend(said::of_the_root(numbers, tool, low));
        let ends = [[stretch[0], whole[0]], [whole[1], stretch[1]]];
        let said = warnings.len();
        if task.drawn.is_some() {
            for ([from, to], by) in shallower(middles, ends, low, [numbers.lead(), along.half]) {
                warnings.push(format!("The thread is not whole from {} to {} mm: the part keeps \"{}\" up there, by up to {} mm.", hundredth(from - low_end), hundredth(to - low_end), tool.name, hundredth(by)));
            }
        }
        for [from, to] in ends.into_iter().filter(|[from, to]| task.drawn.is_none() && to - from > SHORT) {
            warnings.push(format!("The thread is not whole from {} to {} mm: what stands beside it keeps \"{}\" up there.", hundredth(from - low_end), hundredth(to - low_end), tool.name));
        }
        if warnings.len() > said {
            warnings.extend(self.held_by_a_taken_shank(&laid));
        }
        let (moves, slowest) = path.finish();
        notes.extend(slowest.as_ref().filter(|slowest| slowest.share < SLOW).map(slowest_said));
        let tools = vec![ProgramTool { number, tool: tool.clone() }];
        Ok(Made { tools, moves, slowest, before: Vec::new(), warnings, notes, left_standing: Vec::new(), parted: None, means: Means::default(), as_laid: true, bar_turns: Vec::new() })
    }

    /// Whether the V is as wide as the groove at the peg's skin, and its shank and what of its side does not
    /// cut stay over the peg.
    fn fits(&self, across: &Across, low: f64) -> Result<(), Vec<String>> {
        let (tool, wide) = (self.tool, 2.0 * across.half(across.skin));
        let mut errors = Vec::new();
        if tool.diameter < wide {
            let at = if self.tip.is_some() { "its crest" } else { "the peg's skin" };
            errors.push(format!("\"{}\" is {} mm wide, and the thread's groove is {} at {at}: take a V as wide as that or wider.", tool.name, num(tool.diameter), up(wide)));
        }
        if let Some(shank) = self.cutter.shank.filter(|shank| shank.from < across.skin - low) {
            let (deep, into) = (up(across.skin - low), if self.tip.is_some() { "part" } else { "peg" });
            errors.push(match bare::shank_taken(tool, self.cutter) {
                Some(taken) => format!("The thread is {deep} mm deep, and the shank of \"{}\" may run into the {into}. {taken}.", tool.name),
                None => format!("The shank of \"{}\" is {} mm wide from {} mm over its tip on, and the thread is {deep} mm deep: it would run into the {into}.", tool.name, num(shank.diameter), num(shank.from)),
            });
        }
        let edges = bare::edges_of(tool, self.cutter);
        if errors.is_empty() && edges < across.skin - low {
            let (deep, into) = (up(across.skin - low), if self.tip.is_some() { "part" } else { "peg" });
            errors.push(match bare::edges_taken(tool, self.cutter) {
                Some(taken) => format!("The thread is {deep} mm deep, and the side of \"{}\" may run into the {into}. {taken}.", tool.name),
                None => format!("\"{}\" cuts no higher than {} mm over its tip, and the thread is {deep} mm deep: its side would run into the {into}.", tool.name, num(edges)),
            });
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// Whether the bar stands no thicker than the peg where the thread is to be, and where it goes
    /// on past an end of the part.
    fn turned_down(&self, bar: &Bar, along: &Along) -> Result<(), Vec<String>> {
        let part = self.part;
        let ([from, to], thick) = (self.asked.stretch, 2.0 * self.asked.skin);
        let free = |k: usize| along.on[k].filter(|x| (x - part.ends[k]).abs() < SAME_PLACE);
        let [a, b] = [free(0).map_or(from + 2.0 * SAME_PLACE, |x| x - OVER), free(1).map_or(to - 2.0 * SAME_PLACE, |x| x + OVER)];
        let hair = ToolProfile::flat(0.01);
        let count = ((b - a) / APART).ceil().max(1.0) as usize;
        // All round, for a square bar stands thicker at its corners.
        let stands = (0..=count).flat_map(|i| (0..8).map(move |k| Place { x: a + (b - a) * i as f64 / count as f64, angle: 45.0 * f64::from(k), low: 0.0 }));
        let stands = stands.map(|place| 2.0 * bar.under(&hair, &place)[0]).fold(0.0, f64::max);
        if stands <= thick + THICKER {
            return Ok(());
        }
        let (is, to) = if self.tip.is_some() { ("the drawn thread", "that") } else { ("the peg", "the peg") };
        Err(vec![format!("The bar still stands {} mm thick where the thread is to be, and {is} is {}: turn it down to {to} by a lathe profile above this step.", thickness(stands), thickness_down(thick))])
    }

    /// Whether the cutter may go everywhere it is to: a thread cut short is no thread.
    fn room(&self, ways: &[Vec<Place>]) -> Result<(), Vec<String>> {
        let Job { project, placed, tool, .. } = *self;
        let [low, high] = ways.iter().flatten().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], place| [low.min(place.x), high.max(place.x)]);
        let reach = self.cutter.shank.map_or(tool.diameter, |shank| shank.diameter.max(tool.diameter)) / 2.0;
        let mut errors: Vec<String> = others_within(project, placed, [low - reach, high + reach]).into_iter().map(|other| {
            let [other, own] = told_apart(other, placed);
            format!("{other} is in the way: this step would cut it as it goes along the thread of {own}. Move one of them along the bar.")
        }).collect();
        if errors.is_empty() {
            let [from, to] = within(project, placed, [low, high], tool)?;
            for (short, end) in [(from - low, "low"), (high - to, "far")].into_iter().filter(|(short, _)| *short > 1e-9) {
                errors.push(format!("What holds the bar or another part is in the way at the thread's {end} end: \"{}\" would have to go {} mm further. Move the part along the bar.", tool.name, up(short)));
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}

/// From where to where along the bar a drawn thread stays higher than `low`, and by how much at the
/// most: at its `ends`, as far as those are not whole, and wherever between them the V is held up on the
/// middle of a groove. Places nearer to one another than a `lead` are one. Where the V is down all
/// through one, it is held up `half` the groove's width past it, and that counts.
fn shallower(middles: &[Vec<Place>], ends: [[f64; 2]; 2], low: f64, [lead, half]: [f64; 2]) -> Vec<([f64; 2], f64)> {
    let up = |[from, to]: [f64; 2]| middles.iter().flatten().filter(move |place| place.low > low + DOWN && (from..=to).contains(&place.x));
    let whole = [ends[0][1], ends[1][0]];
    let mut all: Vec<[f64; 2]> = ends.into_iter().filter(|[from, to]| to - from > SHORT).chain(up(whole).map(|place| [place.x; 2])).collect();
    all.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for [from, to] in all {
        match out.last_mut() {
            Some(last) if from - last[1] < lead => last[1] = last[1].max(to),
            _ => out.push([from, to]),
        }
    }
    let most = |span: [f64; 2]| up(span).map(|place| place.low - low).fold(0.0, f64::max);
    let held = |[from, to]: [f64; 2]| if most([from, to]) > 0.0 { most([from, to]) } else { most([from - half, to + half]) };
    out.into_iter().filter(|[from, to]| to - from > SHORT).map(|span| (span, held(span))).collect()
}
