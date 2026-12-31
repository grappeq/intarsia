//! What the project file holds of a thread on the bar ([`BarThread`]).

use serde::{Deserialize, Serialize};

use crate::project::{default_thread_diameter, default_thread_pitch, Hand, PlacedModel, ThreadLimits};
use crate::screws::{Screw, ThreadFit};
use crate::threads::Thread;
use crate::toolpath::P3;

/// An outside thread cut while the bar turns: by its numbers on a round peg of a part, or as it is
/// drawn on the part where one is picked ([`BarThread::drawn`]).
///
/// Its size is said as that of the thread in a hole ([`crate::project::Task::Thread`]): the
/// diameter and the pitch, from a table or typed, a line of a table known by the two.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarThread {
    /// The placed part's id among the drawing's models.
    pub model: u32,
    /// The thread drawn on the part that is cut, by a point of the middle of any one of its
    /// grooves, as [`crate::build::Grooves::picked`] holds one: in the axes of the model's file, the
    /// part at the size it is placed at. Then the numbers are the drawing's, and `from`, `to`, the
    /// size, `hand`, `starts` and `fit` are kept and not used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<P3>,
    /// Where the thread begins and ends, mm from the part's low end, the one towards the
    /// chuck. None until a peg is picked or the two are typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// The thread's outer diameter by its name, mm.
    #[serde(default = "default_thread_diameter")]
    pub diameter: f64,
    #[serde(default = "default_thread_pitch")]
    pub pitch: f64,
    #[serde(default)]
    pub hand: Hand,
    /// How many grooves run side by side.
    #[serde(default = "one")]
    pub starts: u32,
    #[serde(default)]
    pub fit: ThreadFit,
    /// How much thinner it is cut besides, mm across.
    #[serde(default)]
    pub thinner: f64,
    /// A V cutter.
    #[serde(default)]
    pub tool_id: Option<String>,
    /// The most that may stand between passes side by side, mm.
    #[serde(default = "default_ridge")]
    pub ridge: f64,
    /// Whether the last pass of each way is run twice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub twice: bool,
}

fn one() -> u32 {
    1
}

fn default_ridge() -> f64 {
    0.02
}

impl BarThread {
    /// The most grooves side by side.
    pub const STARTS: u32 = 8;

    /// Of the part `model`, with no peg picked and no cutter chosen.
    pub fn new(model: u32) -> BarThread {
        BarThread {
            model,
            drawn: None,
            from: None,
            to: None,
            diameter: default_thread_diameter(),
            pitch: default_thread_pitch(),
            hand: Hand::Right,
            starts: 1,
            fit: ThreadFit::AsBought,
            thinner: 0.0,
            tool_id: None,
            ridge: default_ridge(),
            twice: false,
        }
    }

    /// Its numbers alone, as [`crate::build::Lathe`]'s are.
    pub(crate) fn validate(&self) -> Result<(), String> {
        let within = |v: f64, [low, high]: [f64; 2]| v.is_finite() && (low..=high).contains(&v);
        let check = |ok: bool, why: &str| if ok { Ok(()) } else { Err(why.to_string()) };
        check(self.drawn.iter().flatten().all(|v| v.is_finite()), "the place of a picked thread must be three numbers")?;
        let places = [self.from, self.to].into_iter().flatten();
        check(places.into_iter().all(|at| within(at, [0.0, PlacedModel::MOST_LENGTH])), "where a thread on the bar begins and ends must be from 0 to 100000 mm from the part's low end")?;
        check(within(self.diameter, ThreadLimits::DIAMETER), "a thread's diameter must be from 1 to 30 mm")?;
        check(within(self.pitch, ThreadLimits::PITCH) && self.pitch < self.diameter / 2.0, "a thread's pitch must be from 0.2 to 4 mm, and under half its diameter")?;
        check((1..=BarThread::STARTS).contains(&self.starts), "a thread on the bar has 1 to 8 starts")?;
        check(within(self.thinner, ThreadLimits::LOOSER), "how much thinner a thread is cut must be from -0.2 to 0.5 mm")?;
        check(within(self.ridge, [0.005, 0.5]), "the ridge left between passes along a thread must be from 0.005 to 0.5 mm")
    }

    /// The numbers it is cut by where no drawn thread is picked.
    pub(super) fn screw(&self) -> Screw {
        Screw { thread: Thread::new(self.diameter, self.pitch), starts: self.starts, fit: self.fit, thinner: self.thinner }
    }
}
