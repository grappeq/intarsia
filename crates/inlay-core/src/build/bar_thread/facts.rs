//! What the page draws and says of a thread's step as it stands, before anything of it is built
//! ([`facts`]): its numbers, where the V's tip comes to lie and from where to where the thread is whole,
//! and how many passes it takes. All of it from what lays the cut ([`super::Job::laid`]), so that the
//! page shows what the file does. A step that is not whole yet gives as much as it has.

use std::rc::Rc;

use serde::Serialize;

use super::super::grooves::bar::Bar;
use super::super::grooves::passes;
use super::super::turning_file::Turned;
use super::super::turning_tasks::{part_of, OnTheAxis, NEEDS_THE_AXIS, NO_PART};
use super::along::Turns;
use super::numbers::Numbers;
use super::{bare, said, Asked, BarThread, Job, Laid};
use crate::lathe::faces::Tip;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{Hand, Project, Task};

/// Lengths are mm, and places along the bar count from the part's low end.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    /// Of a drawn thread only once that is found.
    pub numbers: Option<Said>,
    /// The peg the thread goes on, or from where to where the crests of a drawn one go.
    pub peg: Option<Stretch>,
    /// Where the cutter goes. None without a cutter that may cut the thread.
    pub v: Option<V>,
    /// How many passes there are for each groove, the last one run twice counted once.
    pub passes: Option<usize>,
    /// In how many depths the first of them goes down along most of the thread. By a shoulder there may be
    /// more. None too where the bar still stands thicker than the peg.
    pub depths: Option<usize>,
    /// Why what is none above is none, in the step's words. What else refuses the step is said once it
    /// is built.
    pub why: Vec<String>,
    /// What the file will warn of the peg and of the root, in its words: these alone are known before it
    /// is built.
    pub warnings: Vec<String>,
}

/// A thread's numbers as it is to be cut, with its fit and what it is cut thinner in them.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub pitch: f64,
    pub starts: u32,
    pub lead: f64,
    pub hand: Hand,
    /// How thick it is at the root, and where groove and thread are as wide as one another.
    pub root: f64,
    pub pitch_diameter: f64,
    /// How wide its groove is along the bar at the root, and at the peg's skin.
    pub wide_at_root: f64,
    pub wide_at_skin: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Stretch {
    pub from: f64,
    pub to: f64,
    /// How thick it is.
    pub across: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct V {
    /// How thick the bar is left under its tip: the root, or more under a tip too wide for that.
    pub root: f64,
    /// The first place along the bar and the last at which it is down there on the groove's middle, of
    /// all starts. It may be past the peg's ends. None where it is nowhere.
    pub down: Option<[f64; 2]>,
    /// From where to where the thread is whole.
    pub whole: Option<[f64; 2]>,
}

impl Said {
    fn of(numbers: &Numbers, across: Option<f64>) -> Said {
        Said {
            pitch: numbers.pitch,
            starts: numbers.starts,
            lead: numbers.lead(),
            hand: if numbers.hand > 0.0 { Hand::Right } else { Hand::Left },
            root: numbers.root,
            pitch_diameter: numbers.across_where(numbers.pitch / 2.0),
            wide_at_root: numbers.wide_at_root,
            wide_at_skin: across.map(|across| numbers.wide_at(across)),
        }
    }
}

/// Of the project's step `id`, whose part's file has `triangles`. Refused only for one that is no thread
/// on the bar or holds what no file may.
pub fn facts(project: &Project, id: &str, triangles: &[Triangle]) -> Result<Facts, String> {
    let index = project.steps.iter().position(|step| step.id == id).ok_or("Internal error: there is no such step.")?;
    let Task::BarThread(task) = &project.steps[index].task else { return Err("Internal error: the step is no thread on the bar.".to_string()) };
    task.validate()?;
    let mut out = Facts::default();
    if task.drawn.is_none() {
        out.numbers = Some(Said::of(&Numbers::typed(task, 0.0), None));
    }
    out.why = found(project, index, task, triangles, &mut out).err().unwrap_or_default();
    Ok(out)
}

/// Puts in `out` one after the other what there is, or says why there is no more.
fn found(project: &Project, index: usize, task: &BarThread, triangles: &[Triangle], out: &mut Facts) -> Result<(), Vec<String>> {
    if !project.base.held.on_axis() {
        return Err(vec![NEEDS_THE_AXIS.to_string()]);
    }
    let placed = part_of(project, task.model).ok_or_else(|| vec![NO_PART.to_string()])?;
    let parts = Parts::none().with(task.model, Rc::new(crate::parts::placed(triangles, placed)));
    let not_there = || vec![parts.why_not(placed)];
    let model = parts.of(placed).ok_or_else(not_there)?;
    let part = OnTheAxis::of(project, model.triangles()).ok_or_else(not_there)?;
    if task.drawn.is_none() && (task.from.is_none() || task.to.is_none()) {
        return Err(vec![said::NO_PEG.to_string()]);
    }
    let asked = Asked::of(project, task, placed, &part, &parts)?;
    let (low_end, thick) = (part.ends[0], 2.0 * asked.skin);
    let from_low = |[a, b]: [f64; 2]| [a - low_end, b - low_end];
    let [from, to] = from_low(asked.stretch);
    out.numbers = Some(Said::of(&asked.numbers, Some(thick)));
    out.peg = Some(Stretch { from, to, across: thick });
    out.warnings.extend(asked.numbers.screw.as_ref().and_then(|screw| said::of_the_peg(screw, thick)));

    let tool = said::checked(project, task)?;
    let tip = task.drawn.map(|_| Tip::new(&OnTheAxis::about(project, &model.as_given())));
    let job = Job { project, index, task, placed, part: &part, tool, cutter: &bare::cutter_of(tool), tip: tip.as_ref(), asked: &asked };
    let laid = job.laid()?;
    let Laid { low, along, middles, .. } = &laid;
    out.warnings.extend(said::of_the_root(&asked.numbers, tool, *low));
    let whole = laid.whole();
    out.v = Some(V { root: 2.0 * low, down: laid.down().map(from_low), whole: whole.map(from_low) });
    let whole = whole.ok_or_else(|| vec![job.whole_nowhere(&laid)])?;
    let passes = laid.passes(task.ridge);
    out.passes = Some(passes.len());

    let bar = Bar::before(project, index, placed.id, &part, &parts, true).ok_or_else(|| vec![NEEDS_THE_AXIS.to_string()])?;
    job.turned_down(&bar, along)?;
    let (_, into) = job.goes_in(&Turned::of(project, index)?)?;
    // Of a drawn thread a way is what takes the time: that on the middle is laid already.
    let first = if passes[0].aside == 0.0 { middles[0].clone() } else { along.way(passes[0], &Turns::of(&asked.numbers, 0)) };
    let tops: Vec<[f64; 2]> = first.iter().map(|place| bar.under(&job.cutter.profile, place)).collect();
    // Not the most: within the V's radius of a shoulder the file takes the bar for as thick as that, and goes
    // over more depths there.
    let depths = passes::depths(&into, &first, &tops, f64::NEG_INFINITY);
    let mut within: Vec<usize> = first.iter().zip(depths).filter(|(place, _)| (whole[0]..=whole[1]).contains(&place.x)).map(|(_, count)| count).collect();
    within.sort_unstable();
    out.depths = within.get(within.len() / 2).copied();
    Ok(())
}
