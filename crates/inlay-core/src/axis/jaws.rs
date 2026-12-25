//! The jaws of the machine's chucks as a staircase, and how they stand on a
//! bar.
//!
//! A jaw slides in the chuck's face towards the axis and away from it. It is
//! told from its **long end**, the end that stands furthest out of the chuck's
//! face, step by step ([`JawStep`]): how wide each is along the jaw, and how
//! far out of the chuck's face it stands. It grips a bar from outside with one
//! of these ([`HeldOn`]):
//!
//! - the long end itself, the usual way in: the jaw then rises in steps from
//!   its tips, the end nearest the middle of the bar, back towards the chuck;
//! - turned end for end, one of the risers between two steps: the long end is
//!   then the furthest from the axis, and what the jaw sweeps is one circle
//!   from the tips to the chuck. The bar's end comes no further in than the
//!   step behind the riser.
//!
//! From the jaw, what grips and how far the gripped side of the bar is from
//! the axis follow the stretches the jaws sweep ([`Set`]), what a caliper
//! reads across them, and the most of the bar they let in. Both chucks are
//! taken to be the same, on the same face, and self-centring: a rectangular
//! bar is gripped by its larger side, and the other pair of jaws stands as far
//! out.
//!
//! A radius that something is kept off is to the jaw's corner, as it is
//! `thick` across; what a caliper reads is flat, without it.
//!
//! A machine that says nothing of its jaws has the Carvera Air's
//! ([`Jaws::AIR`]), and one that has none says so ([`super::SaidJaws`]).

use serde::Serialize;
use serde_json::{json, Value};

use super::refused::SAME;
use super::{module_of, MachineAxis, Module};
use crate::project::Project;
use crate::views::Shape;

/// The most steps a jaw may have, and the least.
pub const MOST_STEPS: usize = 4;
pub const LEAST_STEPS: usize = 2;

/// How far what a caliper read may be over what is worked out now and still be
/// no more than it, mm: what a caliper is out by.
pub const SAME_READING: f64 = 0.05;

/// How far what a caliper read may be under what is worked out now and still be
/// of the same face of the same jaw, mm. The grips of a jaw are hollow and a rod
/// sits into them, so that the jaws read about 2.5 under what their widths give:
/// 70.5 where 73 is worked out. Another face reads a whole step's width or two
/// off, which is far more.
pub(super) const MOST_UNDER: f64 = 4.0;

/// One step of a jaw.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct JawStep {
    /// How wide it is along the jaw, which is towards the axis as it is
    /// mounted, mm.
    pub wide: f64,
    /// How far it stands out of the chuck's face, along the bar, mm.
    pub out: f64,
}

/// A jaw. As small and as easily copied as the module's other sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jaws {
    /// From the long end; those past `count` are nought.
    steps: [JawStep; MOST_STEPS],
    count: usize,
    /// How thick it is across, mm.
    thick: f64,
}

const JAWS: &str = "the 4th axis: the chuck's jaws are \"steps\", from the long end, each \"wide\" and \"out\", and how \"thick\" a jaw is across, or \"none\"";

impl Jaws {
    /// The jaws of the Carvera Air's chuck, as measured on one machine.
    pub const AIR: Jaws = Jaws {
        steps: [JawStep { wide: 9.2, out: 13.4 }, JawStep { wide: 8.4, out: 8.5 }, JawStep { wide: 8.9, out: 3.3 }, JawStep { wide: 0.0, out: 0.0 }],
        count: 3,
        thick: 10.0,
    };

    /// Of steps from the long end. An error, in words, for what is no jaw.
    pub fn new(steps: &[JawStep], thick: f64) -> Result<Jaws, String> {
        if !(LEAST_STEPS..=MOST_STEPS).contains(&steps.len()) {
            return Err(format!("the 4th axis: a jaw has {LEAST_STEPS} to {MOST_STEPS} steps"));
        }
        let mut all = [JawStep::default(); MOST_STEPS];
        all[..steps.len()].copy_from_slice(steps);
        let jaws = Jaws { steps: all, count: steps.len(), thick };
        jaws.validate()?;
        Ok(jaws)
    }

    pub fn steps(&self) -> &[JawStep] {
        &self.steps[..self.count]
    }

    pub fn thick(&self) -> f64 {
        self.thick
    }

    fn validate(&self) -> Result<(), String> {
        let most = MachineAxis::MOST_LENGTH;
        let is = |v: f64| v.is_finite() && v > 0.0 && v <= most;
        if !self.steps().iter().all(|step| is(step.wide) && is(step.out)) {
            return Err(format!("the 4th axis: how wide a jaw's step is and how far it stands out of the chuck's face must be greater than 0 and at most {most} mm"));
        }
        if !is(self.thick) {
            return Err(format!("the 4th axis: how thick a jaw is across must be greater than 0 and at most {most} mm"));
        }
        if self.steps().windows(2).any(|pair| pair[1].out >= pair[0].out) {
            return Err("the 4th axis: a jaw's steps are told from its long end, each standing less far out of the chuck's face than the one before it".into());
        }
        Ok(())
    }

    /// As a file or the page says it.
    pub(super) fn read(value: &Value) -> Result<Jaws, String> {
        let number = |of: &Value, key: &str| of.get(key).and_then(Value::as_f64).ok_or(JAWS);
        let step = |of: &Value| Ok::<_, String>(JawStep { wide: number(of, "wide")?, out: number(of, "out")? });
        let steps = value.get("steps").and_then(Value::as_array).ok_or(JAWS)?;
        Jaws::new(&steps.iter().map(step).collect::<Result<Vec<_>, _>>()?, number(value, "thick")?)
    }

    /// How far from the long end its first `steps` steps reach, mm.
    fn reach(&self, steps: usize) -> f64 {
        self.steps[..steps].iter().map(|step| step.wide).sum()
    }

    /// How many of its steps are on the long end's side of what grips; None
    /// where it has no such riser. 0 is the long end itself.
    fn before(&self, on: HeldOn) -> Option<usize> {
        let from_short = match on {
            HeldOn::Tip => return Some(0),
            HeldOn::Inner => 1,
            HeldOn::Outer => 2,
            HeldOn::Outermost => 3,
        };
        (from_short < self.count).then(|| self.count - from_short)
    }

    /// What of it can grip a bar, the usual way in first and then from the
    /// riser nearest the short end outward.
    pub fn faces(&self) -> impl Iterator<Item = HeldOn> + '_ {
        HeldOn::ALL.into_iter().filter(|on| self.before(*on).is_some())
    }

    /// How far from the axis `on` stands where the jaw's inner end comes to
    /// `inner` from it, mm: the long end is the inner end the usual way in, and
    /// reversed the short one is.
    fn grips_at(&self, on: HeldOn, inner: f64) -> Option<f64> {
        let before = self.before(on)?;
        Some(if before == 0 { inner } else { inner + self.reach(self.count) - self.reach(before) })
    }
}

impl Serialize for Jaws {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        json!({ "steps": self.steps(), "thick": self.thick }).serialize(to)
    }
}

/// Which face of a jaw grips the bar, as `base.heldOn` says it. The risers
/// are named from the short end, so that a jaw of three steps has an inner and
/// an outer one; a fourth step gives one further out, and a jaw of two steps
/// has the inner alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeldOn {
    /// The long end, the usual way in.
    #[default]
    Tip,
    /// Reversed, the riser nearest the short end.
    Inner,
    /// Reversed, the next one out.
    Outer,
    /// Reversed, the one after that.
    Outermost,
}

impl HeldOn {
    pub const ALL: [HeldOn; 4] = [HeldOn::Tip, HeldOn::Inner, HeldOn::Outer, HeldOn::Outermost];

    /// As a project's file says it.
    pub fn name(self) -> &'static str {
        match self {
            HeldOn::Tip => "tip",
            HeldOn::Inner => "inner",
            HeldOn::Outer => "outer",
            HeldOn::Outermost => "outermost",
        }
    }

    pub(super) fn read(value: &Value) -> Result<HeldOn, String> {
        let named = value.as_str().and_then(|name| HeldOn::ALL.into_iter().find(|on| on.name() == name));
        named.ok_or("what of the chuck's jaws holds the bar is \"tip\", \"inner\", \"outer\" or \"outermost\"".into())
    }
}

/// What a caliper reads across the jaws at each stretch, from their tips
/// back, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Readings {
    at: [f64; MOST_STEPS],
    count: usize,
}

impl Readings {
    pub fn new(readings: &[f64]) -> Result<Readings, String> {
        if !(1..=MOST_STEPS).contains(&readings.len()) || !readings.iter().all(|r| r.is_finite() && *r > 0.0) {
            return Err(format!("what a caliper read across the chuck's jaws is 1 to {MOST_STEPS} numbers of mm over 0, from their tips back"));
        }
        let mut at = [0.0; MOST_STEPS];
        at[..readings.len()].copy_from_slice(readings);
        Ok(Readings { at, count: readings.len() })
    }

    pub(super) fn read(value: &Value) -> Result<Readings, String> {
        let list = value.as_array().map(|list| list.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect::<Vec<_>>());
        Readings::new(&list.unwrap_or_default())
    }

    pub fn list(&self) -> &[f64] {
        &self.at[..self.count]
    }

    /// Whether each is no larger than that of `worked_out`, but for what a
    /// caliper's reading is out by. Jaws that read less stand nearer to the axis
    /// than they are counted, and a tool is kept off more than is there.
    pub fn no_larger_than(&self, worked_out: &Readings) -> bool {
        self.count == worked_out.count && self.list().iter().zip(worked_out.list()).all(|(read, now)| read - now <= SAME_READING + 1e-9)
    }

    /// Whether one is further under that of `worked_out` than the hollow of the
    /// grips lets it be ([`MOST_UNDER`]): the jaws are then on another face, or
    /// of other sizes, and may stand further out elsewhere than they are counted.
    pub(super) fn too_small_for(&self, worked_out: &Readings) -> bool {
        self.list().iter().zip(worked_out.list()).any(|(read, now)| now - read > MOST_UNDER + 1e-9)
    }
}

impl Serialize for Readings {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.list().serialize(to)
    }
}

/// A stretch along the bar that the jaws sweep to one circle, counted from
/// their tips back towards the chuck, mm.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct JawStretch {
    pub from: f64,
    pub to: f64,
    /// To the jaw's corner.
    pub radius: f64,
}

/// The jaws as they stand on a bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Set {
    stretches: [JawStretch; MOST_STEPS],
    count: usize,
    /// What a caliper reads across each.
    pub readings: Readings,
    /// The most of the bar they let in, from their tips, mm: reversed its end
    /// is on a step. None the usual way in, where it goes on into the chuck.
    pub most_in: Option<f64>,
}

impl Set {
    /// `jaws` on the face `on`, `gripped` from the axis. None where the jaw
    /// has no such face.
    pub fn of(jaws: &Jaws, on: HeldOn, gripped: f64) -> Option<Set> {
        let before = jaws.before(on)?;
        let long = jaws.steps[0].out;
        let mut stretches = [JawStretch::default(); MOST_STEPS];
        let mut flat = [0.0; MOST_STEPS];
        // How many of its steps stand at the end of each stretch.
        let (count, most_in) = if before == 0 {
            for k in 0..jaws.count {
                let next = jaws.steps().get(k + 1).map_or(0.0, |step| step.out);
                stretches[k] = JawStretch { from: long - jaws.steps[k].out, to: long - next, radius: 0.0 };
                flat[k] = gripped + jaws.reach(k + 1);
            }
            (jaws.count, None)
        } else {
            stretches[0] = JawStretch { from: 0.0, to: long, radius: 0.0 };
            flat[0] = gripped + jaws.reach(before);
            (1, Some(long - jaws.steps[before].out))
        };
        for (stretch, flat) in stretches.iter_mut().zip(flat).take(count) {
            stretch.radius = flat.hypot(jaws.thick / 2.0);
        }
        let readings = Readings { at: flat.map(|flat| 2.0 * flat), count };
        Some(Set { stretches, count, readings, most_in })
    }

    /// The stretches, from the tips back.
    pub fn stretches(&self) -> &[JawStretch] {
        &self.stretches[..self.count]
    }

    /// How far from the axis they reach at the furthest, mm.
    pub fn furthest(&self) -> f64 {
        self.stretches().iter().map(|stretch| stretch.radius).fold(0.0, f64::max)
    }
}

/// How wide a circle a chuck sweeps with its jaws `set` on the bar, mm: `body`,
/// what is typed of the chuck, or the jaws' furthest corner where that is more.
pub fn sweeps_with(set: Option<&Set>, body: f64) -> f64 {
    set.map_or(body, |set| body.max(2.0 * set.furthest()))
}

/// What the housing is kept above at one chuck, from the jaws' tips back: the
/// stretches of the jaws `set`, and behind them, without end, the tallest of
/// them and of the chuck's body, which reaches `body` from the axis; the last
/// of the array that counts is the `usize`th less one. With no jaws all of it
/// is as wide as what `body` says.
pub(super) fn with_the_chuck(set: Option<&Set>, body: f64) -> ([JawStretch; MOST_STEPS + 1], usize) {
    let mut all = [JawStretch::default(); MOST_STEPS + 1];
    let jaws = set.map_or(&[][..], Set::stretches);
    all[..jaws.len()].copy_from_slice(jaws);
    let behind = set.map_or(0.0, Set::furthest);
    all[jaws.len()] = JawStretch { from: jaws.last().map_or(0.0, |last| last.to), to: f64::INFINITY, radius: behind.max(body) };
    (all, jaws.len() + 1)
}

/// What each chuck of the machine sweeps with its jaws on the bar of
/// `project`, from the jaws' tips back, the chuck's body last and without end:
/// the first chuck's, and a second one's where the bar is held in one. Empty on
/// the bed, and where the chucks have jaws and how they stand is not known.
pub fn swept_by_chucks(project: &Project) -> Vec<Vec<JawStretch>> {
    let (module, set) = (module_of(project), set_on(project));
    if !project.base.held.on_axis() || (module.jaws.is_some() && set.is_none()) {
        return Vec::new();
    }
    let far = super::far_end::in_two_chucks(project).then_some(module.far_chuck_diameter);
    let of = |wide: f64| {
        let (all, count) = with_the_chuck(set.as_ref(), wide / 2.0);
        all[..count].to_vec()
    };
    [Some(module.chuck_diameter), far].into_iter().flatten().map(of).collect()
}

/// What a face of the machine's jaws can hold, as far from the axis as it
/// stands, mm: from `machine.axis.jawsFrom` and `jawsTo`, None where one is not
/// typed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Range {
    pub(super) from: Option<f64>,
    pub(super) to: Option<f64>,
}

impl Range {
    pub(super) fn of(module: &Module, jaws: &Jaws, on: HeldOn) -> Range {
        let at = |inner: Option<f64>| inner.and_then(|inner| jaws.grips_at(on, inner));
        Range { from: at(module.jaws_from), to: at(module.jaws_to) }
    }

    /// Whether the jaws come no nearer the axis than past `gripped`.
    pub(super) fn too_thin(&self, gripped: f64) -> bool {
        self.from.is_some_and(|from| gripped < from - SAME)
    }

    pub(super) fn too_wide(&self, gripped: f64) -> bool {
        self.to.is_some_and(|to| gripped > to + SAME)
    }

    /// Whether both ends of it are known and hold `gripped` between them.
    fn holds(&self, gripped: f64) -> bool {
        self.from.is_some() && self.to.is_some() && !self.too_thin(gripped) && !self.too_wide(gripped)
    }
}

/// The bar's own section, also of a project as its bar lies at a slant. None on
/// the bed, and with no drawing.
pub(super) fn section(project: &Project) -> Option<Shape> {
    let bar = project.base.held.bar()?;
    bar.slanted.map_or_else(|| Shape::of(project), |bar| Some(bar.section()))
}

/// How far from the axis the side of the bar of `project` is that the jaws
/// grip, mm: half its diameter, or half the larger side of a rectangular one,
/// however it is turned. None on the bed, and with no drawing.
pub(super) fn gripped(project: &Project) -> Option<f64> {
    Some(match section(project)? {
        Shape::Rectangular { deep, thick } => deep.max(thick) / 2.0,
        Shape::Round { diameter } => diameter / 2.0,
    })
}

/// The machine's jaws, the face of them that is said to hold the bar of
/// `project`, and how far from the axis it stands, mm. Of a bar thinner than its
/// face can close to they stand as near as they come, and never nearer; of one
/// wider than it can open to they are taken as on the bar. None with no jaw, on the bed and with no drawing.
pub(super) fn stands(project: &Project) -> Option<(Jaws, HeldOn, f64)> {
    let module = module_of(project);
    let (jaws, on) = (module.jaws?, project.base.held.bar()?.held_on);
    let gripped = gripped(project)?;
    let from = Range::of(&module, &jaws, on).from.unwrap_or(gripped);
    Some((jaws, on, gripped.max(from)))
}

/// The machine's jaws as they stand on the bar of `project` ([`stands`]), at
/// both chucks alike. None too where the jaw has no such face.
pub fn set_on(project: &Project) -> Option<Set> {
    let (jaws, on, at) = stands(project)?;
    Set::of(&jaws, on, at)
}

/// The face a bar newly put on the axis starts on: the only one that can hold
/// the bar of `project`, and the usual way in where that is not known or more
/// than one can.
pub fn starts_on(project: &Project) -> HeldOn {
    let module = module_of(project);
    let only = module.jaws.zip(gripped(project)).and_then(|(jaws, gripped)| {
        let mut hold = jaws.faces().filter(|on| Range::of(&module, &jaws, *on).holds(gripped));
        hold.next().filter(|_| hold.next().is_none())
    });
    only.unwrap_or_default()
}
