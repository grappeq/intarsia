//! The numbers of a screw's thread, one that stands outside on a bar
//! (`docs/design/bar-thread-plan.md`): its root, its flanks, how thin a bought screw is, and
//! what the flat at a V cutter's tip leaves. The tables and the thread in a hole are
//! [`crate::threads`]'s.
//!
//! Pure numbers: nothing here knows of a step, a tool list or the stock, and nothing here
//! refuses what may not be typed. Lengths are mm. What is said to be **across** is a
//! diameter.
//!
//! With H = 0.866 × the pitch P, of the ISO profile and the unified one alike:
//!
//! - The flanks stand at 60°, and at the **pitch diameter** D − 3H/4 the groove is as wide
//!   as the thread beside it: half a pitch.
//! - The **root** is at D − 17H/12 = D − 1.2269 × P, and the groove is P / 6 wide there.
//! - A **bought screw** is thinner, by its standard's class ([`Class`]). The V goes in that
//!   much deeper, so root and flanks both stand nearer the axis by half of it, and the
//!   groove is as wide at its root as before.

use serde::{Deserialize, Serialize};

use crate::threads::{table, Standard, Thread};

#[cfg(test)]
mod tests;

const IN: f64 = 25.4;

/// The angle between the flanks, degrees.
pub const FLANKS: f64 = 60.0;
/// tan 60°: how much higher a flank stands for each mm across the groove.
pub const STEEP: f64 = 1.732_050_807_568_877_2;
/// The pitch diameter is the outside less so many pitches: 3H / 4.
const TO_PITCH_DIAMETER: f64 = 0.649_519_052_838_329;
/// The root is the outside less so many pitches: 17H / 12.
const TO_ROOT: f64 = 1.226_869_322_027_955;
/// How wide the groove is at its root, in pitches.
const ROOT_FLAT: f64 = 1.0 / 6.0;
/// How wide the flat at a V's tip may be, in pitches. One as wide stays up at D − 5H/4,
/// which is as far in as a nut reaches: with a wider one no nut goes on.
pub const WIDEST_TIP: f64 = 0.25;
/// A peg is over a screw's largest, or under its least, by more than this, mm: a table's
/// last digit in inches is 0.0025, and a peg drawn by it is neither.
const OFF: f64 = 0.003;
/// The standards' tables round the tolerance outside by up to so much of it, so that a
/// table's least may be so much under the formula's.
const ROUNDED: f64 = 0.03;

/// How a thread by its numbers fits a nut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadFit {
    /// Thinner than its numbers by the middle of the standard's class for screws.
    #[default]
    AsBought,
    /// By its numbers, with nothing off.
    Exact,
}

/// How thin a screw of a standard's class is, mm across: 6g of ISO 965-1, or 2A of ASME B1.1
/// for a unified pitch.
///
/// **By the standards' formulas**, which their tables round: the largest screw comes out
/// within 0.0015 mm of a metric table's and 0.0025 of one in inches, the tolerances up to 3%
/// off outside and 0.0045 mm at the flanks. Where a standard has no such pair of numbers, as
/// 30 mm with a pitch of 0.2, what comes out is what it would be.
///
/// Left out: ISO 965-2 lists M1 to M1.4 in class 6h, 0.018 mm thicker than 6g.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Class {
    /// The largest is under the thread's own numbers by so much, outside and at the flanks.
    allowance: f64,
    /// From the largest to the least, outside.
    outside: f64,
    /// From the largest to the least, at the pitch diameter.
    flanks: f64,
}

/// The bounds of the ranges of diameter that ISO 965-1 gives one tolerance for, as far as a
/// typed thread goes.
const RANGES: [f64; 7] = [0.99, 1.4, 2.8, 5.6, 11.2, 22.4, 45.0];

/// The UNC and UNF threads up to 30 mm that the tables to pick from leave out: the diameter
/// in inches, and the threads per inch.
const MORE_UNIFIED: [(f64, f64); 15] = [
    (0.060, 80.0), (0.073, 64.0), (0.073, 72.0), (0.5625, 12.0), (0.5625, 18.0), (0.625, 11.0), (0.625, 18.0), (0.75, 10.0),
    (0.75, 16.0), (0.875, 9.0), (0.875, 14.0), (1.0, 8.0), (1.0, 12.0), (1.125, 7.0), (1.125, 12.0),
];

/// Whether it is a UNC or UNF thread, as typed to the thousandth of a mm too.
fn coarse_or_fine(thread: Thread) -> bool {
    let is = |diameter: f64, pitch: f64| (diameter - thread.diameter).abs() < 0.001 && (pitch - thread.pitch).abs() < 0.001;
    let lines = [Standard::Unc, Standard::Unf].into_iter().flat_map(table);
    lines.map(|line| (line.diameter, line.pitch)).chain(MORE_UNIFIED.map(|(d, tpi)| (d * IN, IN / tpi))).any(|(d, p)| is(d, p))
}

impl Class {
    fn of(thread: Thread) -> Class {
        if thread.is_unified() { Class::two_a(thread) } else { Class::six_g(thread) }
    }

    /// ISO 965-1, in µm there: es = 15 + 11 P, Td = 180 P^(2/3) − 3.15 / √P and
    /// Td2 = 90 P^0.4 d^0.1, d the geometric mean of the diameter's range.
    fn six_g(Thread { diameter, pitch }: Thread) -> Class {
        let above = RANGES.iter().position(|bound| diameter <= *bound + 1e-9).unwrap_or(RANGES.len() - 1).max(1);
        let mean = (RANGES[above - 1] * RANGES[above]).sqrt();
        Class {
            allowance: (15.0 + 11.0 * pitch) / 1000.0,
            outside: (180.0 * pitch.powf(2.0 / 3.0) - 3.15 / pitch.sqrt()) / 1000.0,
            flanks: 90.0 * pitch.powf(0.4) * mean.powf(0.1) / 1000.0,
        }
    }

    /// ASME B1.1, in inches there: Td2 = 0.0015 D^(1/3) + 0.0015 √LE + 0.015 P^(2/3), 0.3 of
    /// it for the allowance, and Td = 0.06 P^(2/3). LE, how long the screw is held, is the
    /// diameter for UNC and UNF and nine pitches for the rest.
    fn two_a(thread: Thread) -> Class {
        let (d, p) = (thread.diameter / IN, thread.pitch / IN);
        let held = if coarse_or_fine(thread) { d } else { 9.0 * p };
        let flanks = 0.0015 * d.cbrt() + 0.0015 * held.sqrt() + 0.015 * p.powf(2.0 / 3.0);
        Class { allowance: 0.3 * flanks * IN, outside: 0.06 * p.powf(2.0 / 3.0) * IN, flanks: flanks * IN }
    }
}

/// A screw's thread as it is to be cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screw {
    /// By its standard's numbers, with nothing off.
    pub thread: Thread,
    /// How many grooves run side by side.
    pub starts: u32,
    pub fit: ThreadFit,
    /// How much thinner it is cut besides, across the flanks' diameter.
    pub thinner: f64,
}

/// What the flat at a V's tip makes of the root.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tip {
    /// Wider than a quarter of the pitch: no nut goes on. The finest pitch it cuts.
    TooWide { finest: f64 },
    /// Wider than the root: it rests on both flanks before it is down.
    High {
        /// The root it leaves, across.
        root: f64,
        /// How much higher that stands than the thread's own, out from the axis.
        by: f64,
    },
    /// As wide as the root or narrower: it reaches the root.
    Full {
        /// How far along the bar the V's middle goes to each side of the groove's middle, to
        /// lie against that flank at the root. 0 for a tip as wide as the root.
        aside: f64,
    },
}

/// How much of the thread's height a nut with the widest hole its standard allows (6H of ISO
/// 965-1, 2B of ASME B1.1) holds on, of all there is on a peg as thick as the thread's name
/// says: 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thin {
    /// On the peg. 0 where it is no thicker than that nut's hole.
    pub held: f64,
    /// On the thinnest bought screw.
    pub least_held: f64,
}

impl Screw {
    /// From one turn of a groove to its next.
    pub fn lead(&self) -> f64 {
        self.thread.pitch * f64::from(self.starts.max(1))
    }

    /// How much thinner than its own numbers it is cut, across the flanks' diameter: to the
    /// middle of its class or not, and `thinner` on top.
    pub fn taken_off(&self) -> f64 {
        let class = Class::of(self.thread);
        self.thinner + if self.fit == ThreadFit::AsBought { class.allowance + class.flanks / 2.0 } else { 0.0 }
    }

    /// Where the groove is half a pitch wide, across.
    pub fn pitch_diameter(&self) -> f64 {
        self.thread.diameter - TO_PITCH_DIAMETER * self.thread.pitch - self.taken_off()
    }

    /// Across. Not above 0 for the coarsest pitch on the thinnest bar cut much thinner:
    /// there is no such thread.
    pub fn root(&self) -> f64 {
        self.thread.diameter - TO_ROOT * self.thread.pitch - self.taken_off()
    }

    /// How wide the groove is along the bar at its root.
    pub fn wide_at_root(&self) -> f64 {
        ROOT_FLAT * self.thread.pitch
    }

    /// How wide the groove is along the bar where the thread is so thick `across`, at the
    /// root or over it.
    pub fn wide_at(&self, across: f64) -> f64 {
        self.wide_at_root() + (across - self.root()) / STEEP
    }

    /// Where the groove is so wide along the bar, across: [`Screw::wide_at`] the other way round.
    pub fn across_where(&self, wide: f64) -> f64 {
        self.root() + (wide - self.wide_at_root()) * STEEP
    }

    /// How thick a peg is, across, that leaves no crest between two turns: the groove is a
    /// pitch wide at its skin. A peg as thick or thicker is not to be cut.
    pub fn no_crest_from(&self) -> f64 {
        self.root() + (self.thread.pitch - self.wide_at_root()) * STEEP
    }

    /// The largest a bought screw of its size is outside, whatever the fit.
    pub fn largest(&self) -> f64 {
        self.thread.diameter - Class::of(self.thread).allowance
    }

    /// The least a bought screw of its size is outside, whatever the fit.
    pub fn least(&self) -> f64 {
        self.largest() - Class::of(self.thread).outside
    }

    /// By how much a peg so thick across is over the largest. None where it is not, by more
    /// than 0.003 mm.
    pub fn over(&self, peg: f64) -> Option<f64> {
        Some(peg - self.largest()).filter(|over| *over > OFF)
    }

    /// What a peg so thick across, thinner than the least, leaves a nut to hold on. None
    /// where it is as thick as a bought screw may be, by the formula or by a table.
    pub fn under(&self, peg: f64) -> Option<Thin> {
        let slack = OFF + ROUNDED * Class::of(self.thread).outside;
        let bore = self.thread.largest_bore();
        let held = |across: f64| ((across - bore) / (self.thread.diameter - bore)).max(0.0);
        (peg < self.least() - slack).then(|| Thin { held: held(peg), least_held: held(self.least()) })
    }

    /// What a V of [`FLANKS`] degrees or sharper, whose tip is `flat` wide, makes of the root.
    pub fn tip(&self, flat: f64) -> Tip {
        let root = self.wide_at_root();
        if flat > WIDEST_TIP * self.thread.pitch + 1e-9 {
            return Tip::TooWide { finest: flat / WIDEST_TIP };
        }
        if flat > root + 1e-9 {
            let by = (flat - root) / 2.0 * STEEP;
            return Tip::High { root: self.root() + 2.0 * by, by };
        }
        Tip::Full { aside: ((root - flat) / 2.0).max(0.0) }
    }
}
