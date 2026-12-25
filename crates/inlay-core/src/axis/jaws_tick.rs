//! The caliper's tick on a bar (`base.jawsChecked`): what was read across the
//! chucks' jaws, and what it was read of.
//!
//! What a caliper reads says how far across the jaws stand, and nothing of how
//! far each step stands out of the chuck or how thick a jaw is, though the
//! housing is kept above both. So the readings alone would go on counting after
//! those were changed. With them stands the jaw, the face and the bar they were
//! read on ([`TickedFor`]), and the tick counts for these alone.

use serde::Serialize;
use serde_json::{json, Value};

use super::jaws::{section, stands};
use super::{set_on, HeldOn, Jaws, Readings};
use crate::project::Project;
use crate::views::Shape;

/// How far a size may be from what was ticked and be the same, mm: what
/// writing a number to a file and laying a bar on its side may change of it.
const SAME_SIZE: f64 = 1e-6;

/// What a caliper read of the jaws on a bar, and of what.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Ticked {
    pub readings: Readings,
    pub of: TickedFor,
}

/// The jaw, the face and the bar a caliper's readings were ticked for: all that
/// where the jaws stand, and how far out, is worked out from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickedFor {
    jaws: Jaws,
    on: HeldOn,
    bar: Shape,
    /// How far from the axis the face was counted, mm: the bar's gripped side,
    /// or as near as the jaws come where that is nearer.
    at: f64,
}

const TICKED: &str = "what is ticked of the chuck's jaws is \"readings\", what a caliper read across them, and \"of\", the \"jaws\", \"heldOn\", \"bar\" and \"at\" it was read on";

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_SIZE
}

impl TickedFor {
    /// Of the jaws as they stand on the bar of `project` now; None where they
    /// do not ([`set_on`]).
    pub fn now(project: &Project) -> Option<TickedFor> {
        let (jaws, on, at) = stands(project)?;
        set_on(project)?;
        Some(TickedFor { jaws, on, bar: section(project)?, at })
    }

    /// What of `now` is not what this was ticked for, in words; None where all
    /// of it is.
    fn another(&self, now: &TickedFor) -> Option<&'static str> {
        if !self.same_jaws(&now.jaws) {
            Some("for other sizes of a jaw than the machine's settings have")
        } else if self.on != now.on {
            Some("on another face of them")
        } else if !self.same_bar(now.bar) {
            Some("on a bar of another size")
        } else {
            (!same(self.at, now.at)).then_some("with another nearest place to the axis than is typed")
        }
    }

    fn same_jaws(&self, jaws: &Jaws) -> bool {
        let (was, now) = (self.jaws.steps(), jaws.steps());
        was.len() == now.len() && was.iter().zip(now).all(|(a, b)| same(a.wide, b.wide) && same(a.out, b.out)) && same(self.jaws.thick(), jaws.thick())
    }

    /// Whichever of its sides is up: the jaws grip a bar the same however it
    /// lies.
    fn same_bar(&self, bar: Shape) -> bool {
        match (self.bar, bar) {
            (Shape::Round { diameter: a }, Shape::Round { diameter: b }) => same(a, b),
            (Shape::Rectangular { deep: a, thick: b }, Shape::Rectangular { deep: c, thick: d }) => same(a.max(b), c.max(d)) && same(a.min(b), c.min(d)),
            _ => false,
        }
    }

    fn read(value: &Value) -> Result<TickedFor, String> {
        let number = |value: Option<&Value>| value.and_then(Value::as_f64).ok_or(TICKED);
        let bar = value.get("bar").ok_or(TICKED)?;
        let bar = match (bar.get("diameter"), bar.get("sides").and_then(Value::as_array).map(Vec::as_slice)) {
            (diameter @ Some(_), None) => Shape::Round { diameter: number(diameter)? },
            (None, Some([a, b])) => Shape::Rectangular { deep: number(Some(a))?, thick: number(Some(b))? },
            _ => return Err(TICKED.into()),
        };
        Ok(TickedFor {
            jaws: Jaws::read(value.get("jaws").ok_or(TICKED)?)?,
            on: HeldOn::read(value.get("heldOn").ok_or(TICKED)?)?,
            bar,
            at: number(value.get("at"))?,
        })
    }
}

impl Serialize for TickedFor {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let bar = match self.bar {
            Shape::Round { diameter } => json!({ "diameter": diameter }),
            Shape::Rectangular { deep, thick } => json!({ "sides": [deep, thick] }),
        };
        json!({ "jaws": self.jaws, "heldOn": self.on.name(), "bar": bar, "at": self.at }).serialize(to)
    }
}

/// Why what is ticked on a bar does not count.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Stale {
    /// It was read as this, which is more than it is worked out as, or of
    /// another number of stretches.
    Reads(Readings),
    /// It was read of something else, in words.
    Another(&'static str),
    /// It was read as this of the very jaw, face and bar, and that is too small
    /// for them ([`Readings::too_small_for`]).
    TooSmall(Readings),
}

impl Ticked {
    pub(super) fn read(value: &Value) -> Result<Ticked, String> {
        let part = |key: &str| value.get(key).ok_or(TICKED);
        Ok(Ticked { readings: Readings::read(part("readings")?)?, of: TickedFor::read(part("of")?)? })
    }

    /// Why it does not count for the jaws that read `readings` and stand as
    /// `now`; None where it does.
    pub(super) fn stale(&self, readings: &Readings, now: &TickedFor) -> Option<Stale> {
        if !self.readings.no_larger_than(readings) {
            return Some(Stale::Reads(self.readings));
        }
        self.of.another(now).map(Stale::Another).or_else(|| self.readings.too_small_for(readings).then_some(Stale::TooSmall(self.readings)))
    }
}

/// Whether the jaws on the bar of `project` are ticked as they stand now.
pub fn is_ticked(project: &Project) -> bool {
    let ticked = project.base.held.bar().and_then(|bar| bar.jaws_checked);
    ticked.zip(set_on(project)).zip(TickedFor::now(project)).is_some_and(|((ticked, set), now)| ticked.stale(&set.readings, &now).is_none())
}
