//! Screw threads for thread milling: the tables, the bores worked out from
//! the ISO profile, the circle a thread mill's centre runs on, its passes in
//! the radius and their feeds (`docs/design/thread-milling-plan.md`).
//!
//! Pure numbers: nothing here knows of a step, a tool list or the stock.
//! Lengths are mm, feeds mm/min.
//!
//! The profile is the ISO one, 60°, with H = 0.866 × the pitch. Of a
//! thread only the major diameter and the pitch are kept; the rest is
//! worked out:
//!
//! - The smallest bore (the minor diameter) is D − 5H/4 = D − 1.0825 × P.
//! - The largest bore the standard allows is that plus a tolerance: for a
//!   nut of class 6H by pitch (ISO 965-1, grade 6), for a unified one of
//!   class 2B by pitch and diameter (ASME B1.1).
//! - The bottom of the groove, at the major diameter, is a flat P / 8 wide.
//!
//! A thread mill's tooth with a flat of exactly P / 8 at its point cuts the
//! groove when its point runs at D / 2. A sharper tooth makes a narrower
//! groove there, and is run further out by its reach past the root,
//! 0.866 × (P / 8 − flat). A round cutter on a small circle thins the
//! thread's flanks; that loss is taken off the circle as far as the reach
//! lets the bottom of the thread still come out full (the owner's decision
//! 6), and what is left is said.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

/// mm in an inch: the unified threads are kept in mm.
const IN: f64 = 25.4;

/// The minor diameter is the major less this many pitches: 5H / 4, with
/// H = √3 / 2 × P.
const MINOR_PITCHES: f64 = 1.082_531_754_730_548_4;

/// How far a sharper tooth reaches past the root for each mm its flat is
/// narrower than P / 8: the half-width of a 60° vee grows by tan 30° for
/// each mm out, so √3 / 2.
const REACH_PER_FLAT: f64 = 0.866_025_403_784_438_6;

/// The loss left on the flanks, along the axis, is warned of above this
/// share of the pitch.
pub const WARN_SHARE: f64 = 1.0 / 20.0;

/// The tables a thread is picked from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Standard {
    /// ISO metric coarse, M1 to M12.
    MetricCoarse,
    /// ISO metric fine, the common ones from M4×0.5 to M12×1.5.
    MetricFine,
    /// Unified coarse, #2 to 1/2 inch.
    Unc,
    /// Unified fine, #2 to 1/2 inch.
    Unf,
}

impl Standard {
    pub const ALL: [Standard; 4] = [
        Standard::MetricCoarse,
        Standard::MetricFine,
        Standard::Unc,
        Standard::Unf,
    ];
}

/// One line of a table: the name it is known by, the major diameter, the
/// pitch and the usual drill for its hole.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub name: &'static str,
    pub diameter: f64,
    pub pitch: f64,
    pub drill: f64,
}

impl Line {
    pub fn thread(&self) -> Thread {
        Thread::new(self.diameter, self.pitch)
    }
}

const fn metric(name: &'static str, diameter: f64, pitch: f64, drill: f64) -> Line {
    Line {
        name,
        diameter,
        pitch,
        drill,
    }
}

/// A unified thread from its diameter in inches, its threads per inch and
/// its drill in inches.
const fn unified(name: &'static str, diameter: f64, tpi: f64, drill: f64) -> Line {
    Line {
        name,
        diameter: diameter * IN,
        pitch: IN / tpi,
        drill: drill * IN,
    }
}

/// The numbered screws' diameters in inches: 0.060 + 0.013 × the number.
const fn number(n: f64) -> f64 {
    0.060 + 0.013 * n
}

// The usual drills are the tap drills of the common charts: for metric
// threads about D − P, for unified ones the number, letter or fraction
// drill for about 75% of the thread.
const METRIC_COARSE: [Line; 15] = [
    metric("M1×0.25", 1.0, 0.25, 0.75),
    metric("M1.2×0.25", 1.2, 0.25, 0.95),
    metric("M1.4×0.3", 1.4, 0.3, 1.1),
    metric("M1.6×0.35", 1.6, 0.35, 1.25),
    metric("M2×0.4", 2.0, 0.4, 1.6),
    metric("M2.5×0.45", 2.5, 0.45, 2.05),
    metric("M3×0.5", 3.0, 0.5, 2.5),
    metric("M3.5×0.6", 3.5, 0.6, 2.9),
    metric("M4×0.7", 4.0, 0.7, 3.3),
    metric("M5×0.8", 5.0, 0.8, 4.2),
    metric("M6×1", 6.0, 1.0, 5.0),
    metric("M7×1", 7.0, 1.0, 6.0),
    metric("M8×1.25", 8.0, 1.25, 6.8),
    metric("M10×1.5", 10.0, 1.5, 8.5),
    metric("M12×1.75", 12.0, 1.75, 10.2),
];

const METRIC_FINE: [Line; 11] = [
    metric("M4×0.5", 4.0, 0.5, 3.5),
    metric("M5×0.5", 5.0, 0.5, 4.5),
    metric("M6×0.75", 6.0, 0.75, 5.2),
    metric("M8×0.75", 8.0, 0.75, 7.2),
    metric("M8×1", 8.0, 1.0, 7.0),
    metric("M10×0.75", 10.0, 0.75, 9.2),
    metric("M10×1", 10.0, 1.0, 9.0),
    metric("M10×1.25", 10.0, 1.25, 8.8),
    metric("M12×1", 12.0, 1.0, 11.0),
    metric("M12×1.25", 12.0, 1.25, 10.8),
    metric("M12×1.5", 12.0, 1.5, 10.5),
];

const UNC: [Line; 13] = [
    unified("#2-56", number(2.0), 56.0, 0.0700),   // #50
    unified("#3-48", number(3.0), 48.0, 0.0785),   // #47
    unified("#4-40", number(4.0), 40.0, 0.0890),   // #43
    unified("#5-40", number(5.0), 40.0, 0.1015),   // #38
    unified("#6-32", number(6.0), 32.0, 0.1065),   // #36
    unified("#8-32", number(8.0), 32.0, 0.1360),   // #29
    unified("#10-24", number(10.0), 24.0, 0.1495), // #25
    unified("#12-24", number(12.0), 24.0, 0.1770), // #16
    unified("1/4-20", 0.25, 20.0, 0.2010),         // #7
    unified("5/16-18", 0.3125, 18.0, 0.2570),      // F
    unified("3/8-16", 0.375, 16.0, 0.3125),        // 5/16
    unified("7/16-14", 0.4375, 14.0, 0.3680),      // U
    unified("1/2-13", 0.5, 13.0, 27.0 / 64.0),     // 27/64
];

const UNF: [Line; 13] = [
    unified("#2-64", number(2.0), 64.0, 0.0700),   // #50
    unified("#3-56", number(3.0), 56.0, 0.0820),   // #45
    unified("#4-48", number(4.0), 48.0, 0.0935),   // #42
    unified("#5-44", number(5.0), 44.0, 0.1040),   // #37
    unified("#6-40", number(6.0), 40.0, 0.1130),   // #33
    unified("#8-36", number(8.0), 36.0, 0.1360),   // #29
    unified("#10-32", number(10.0), 32.0, 0.1590), // #21
    unified("#12-28", number(12.0), 28.0, 0.1820), // #14
    unified("1/4-28", 0.25, 28.0, 0.2130),         // #3
    unified("5/16-24", 0.3125, 24.0, 0.2720),      // I
    unified("3/8-24", 0.375, 24.0, 0.3320),        // Q
    unified("7/16-20", 0.4375, 20.0, 25.0 / 64.0), // 25/64
    unified("1/2-20", 0.5, 20.0, 29.0 / 64.0),     // 29/64
];

/// The lines of one table, smallest first.
pub fn table(standard: Standard) -> &'static [Line] {
    match standard {
        Standard::MetricCoarse => &METRIC_COARSE,
        Standard::MetricFine => &METRIC_FINE,
        Standard::Unc => &UNC,
        Standard::Unf => &UNF,
    }
}

/// A line of a table by its name. An `x` is read as `×` and spaces are
/// ignored, and a coarse metric thread is found by its diameter alone too
/// ("M4" for "M4×0.7").
pub fn find(standard: Standard, name: &str) -> Option<&'static Line> {
    let wanted: String = name
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == 'x' || c == 'X' { '×' } else { c })
        .collect();
    let lines = table(standard);
    lines.iter().find(|l| l.name == wanted).or_else(|| {
        if standard != Standard::MetricCoarse {
            return None;
        }
        lines
            .iter()
            .find(|l| l.name.split('×').next() == Some(wanted.as_str()))
    })
}

/// A thread by its major diameter and pitch: a table's, or one typed with
/// no line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thread {
    pub diameter: f64,
    pub pitch: f64,
}

/// ISO 965-1's tolerance of the minor diameter of a nut, grade 6, by
/// pitch: (pitch, tolerance). Grade 6 has none under a pitch of 0.3.
const TD1_GRADE_6: [(f64, f64); 18] = [
    (0.3, 0.085),
    (0.35, 0.100),
    (0.4, 0.112),
    (0.45, 0.125),
    (0.5, 0.140),
    (0.6, 0.160),
    (0.7, 0.180),
    (0.75, 0.190),
    (0.8, 0.200),
    (1.0, 0.236),
    (1.25, 0.265),
    (1.5, 0.300),
    (1.75, 0.335),
    (2.0, 0.375),
    (2.5, 0.450),
    (3.0, 0.500),
    (3.5, 0.560),
    (4.0, 0.600),
];

/// The same tolerance for the pitches under 0.3, where the standard has no
/// grade 6 and the smallest nuts are of class 5H: grade 5. For 0.25 it is the
/// table's; for 0.2, which has none in the table, it is the standard's formula,
/// 0.8 × (0.433 × P − 0.190 × P^1.22).
const TD1_GRADE_5: [(f64, f64); 2] = [(0.2, 0.048), (0.25, 0.056)];

/// The threads per inch of the unified series (ASME B1.1: coarse, fine, extra
/// fine and the constant pitches), as far as a thread's pitch goes here.
const UNIFIED_TPI: [f64; 23] = [
    80.0, 72.0, 64.0, 56.0, 48.0, 44.0, 40.0, 36.0, 32.0, 28.0, 24.0, 20.0, 18.0, 16.0, 14.0, 13.0, 12.0,
    11.0, 10.0, 9.0, 8.0, 7.0, 6.0,
];

/// How far a pitch may be from a unified one and still be it, mm: typed to the
/// thousandth, as 0.794 for 32 threads per inch.
const TYPED_PITCH: f64 = 0.0005 + 1e-9;

/// The tolerance of a nut's minor diameter for a metric pitch, mm: the
/// table's, and between two of its pitches on the line from one to the other.
fn metric_tolerance(pitch: f64) -> f64 {
    if let Some((_, t)) = TD1_GRADE_6.iter().find(|(p, _)| (p - pitch).abs() < 1e-6) {
        return *t;
    }
    let mut below = (0.0, 0.0);
    for &(p, t) in TD1_GRADE_5.iter().chain(&TD1_GRADE_6) {
        if pitch <= p {
            return below.1 + (t - below.1) * (pitch - below.0) / (p - below.0);
        }
        below = (p, t);
    }
    // Coarser than the table goes, which no step's thread is.
    below.1
}

/// The tolerance of a class 2B nut's minor diameter, mm, by ASME B1.1,
/// 5.8.2(c), in inches there, P the pitch and D the major diameter:
///
/// - Under 1/4 inch: 0.05 × P^(2/3) + 0.03 × P / D − 0.002, but at least
///   0.25 × P − 0.4 × P² and at most 0.394 × P.
/// - From 1/4 inch: 0.25 × P − 0.4 × P².
///
/// The standard then rounds its limits, to 0.001 inch from #6 up; this does
/// not, and is within 0.0006 inch of them.
fn unified_tolerance(diameter: f64, pitch: f64) -> f64 {
    let (d, p) = (diameter / IN, pitch / IN);
    let least = 0.25 * p - 0.4 * p * p;
    let inches = if d >= 0.25 - 1e-9 {
        least
    } else {
        (0.05 * p.powf(2.0 / 3.0) + 0.03 * p / d - 0.002).max(least).min(0.394 * p)
    };
    inches * IN
}

impl Thread {
    pub fn new(diameter: f64, pitch: f64) -> Thread {
        Thread { diameter, pitch }
    }

    /// The smallest bore: the minor diameter, D − 1.0825 × P.
    pub fn minor(&self) -> f64 {
        self.diameter - MINOR_PITCHES * self.pitch
    }

    /// Whether its pitch is one of the unified series, as typed to the
    /// thousandth of a mm, and none of ISO 965-1's.
    pub(crate) fn is_unified(&self) -> bool {
        TD1_GRADE_6.iter().all(|(p, _)| (p - self.pitch).abs() >= 1e-6)
            && UNIFIED_TPI.iter().any(|tpi| (IN / tpi - self.pitch).abs() <= TYPED_PITCH)
    }

    /// The largest bore its standard allows a nut: the minor diameter plus the
    /// tolerance of class 2B for a unified pitch, else of class 6H.
    fn standards_largest(&self) -> f64 {
        self.minor()
            + if self.is_unified() {
                unified_tolerance(self.diameter, self.pitch)
            } else {
                metric_tolerance(self.pitch)
            }
    }

    /// The largest bore a nut may have, over which its thread comes out
    /// shallower than it should: its standard's, class 6H of ISO 965-1 or, for
    /// a unified pitch, class 2B of ASME B1.1. A metric pitch the standard does
    /// not have is judged as those next to it are. Never under the drill
    /// offered for it, which D − P to 0.1 mm can be by up to 0.02 mm for a
    /// typed pitch under 0.3 mm.
    pub fn largest_bore(&self) -> f64 {
        self.standards_largest().max(self.usual_drill())
    }

    /// How deep the thread is in the radius: from the smallest bore to the
    /// major diameter, 5H / 8.
    pub fn depth(&self) -> f64 {
        (self.diameter - self.minor()) / 2.0
    }

    /// The flat at the bottom of the groove, P / 8: the widest flat a
    /// tooth's point may have.
    pub fn root_flat(&self) -> f64 {
        self.pitch / 8.0
    }

    /// The drill offered for a thread typed with no line: D − P, to 0.1 mm.
    pub fn typed_drill(&self) -> f64 {
        ((self.diameter - self.pitch) * 10.0).round() / 10.0
    }

    /// The line of a table that is this thread, the tables taken in the
    /// order of [`Standard::ALL`]. `None` for a thread typed by hand.
    pub fn line(&self) -> Option<&'static Line> {
        Standard::ALL.iter().find_map(|standard| {
            table(*standard).iter().find(|l| {
                (l.diameter - self.diameter).abs() < 1e-6 && (l.pitch - self.pitch).abs() < 1e-6
            })
        })
    }

    /// The usual drill for its hole: its line's, else D − P to 0.1 mm.
    pub fn usual_drill(&self) -> f64 {
        self.line().map_or_else(|| self.typed_drill(), |l| l.drill)
    }

    /// What it is called for short, as in "an M4 thread": an ISO metric
    /// coarse thread by its diameter alone, "M4", which says its pitch;
    /// any other as [`Thread::name`] has it.
    pub fn short_name(&self) -> String {
        match self.line() {
            Some(line) if METRIC_COARSE.iter().any(|l| std::ptr::eq(l, line)) => {
                line.name.split('×').next().unwrap_or(line.name).to_string()
            }
            _ => self.name(),
        }
    }

    /// What it is called: its line's name, else `M` with its diameter and
    /// pitch, as "M4.2×0.6".
    pub fn name(&self) -> String {
        let short = |v: f64| format!("{}", (v * 1000.0).round() / 1000.0);
        self.line().map_or_else(
            || format!("M{}×{}", short(self.diameter), short(self.pitch)),
            |l| l.name.to_string(),
        )
    }
}

/// What the circle needs of a thread mill: its width across the teeth and,
/// where it is known, the flat on a tooth's point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutter {
    pub diameter: f64,
    pub tip_flat: Option<f64>,
}

/// Why no circle can be run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CircleError {
    /// The flat on the tooth's point is wider than the bottom of the
    /// groove, P / 8: the finest pitch it cuts is 8 × the flat.
    ToothTooFlat {
        tip_flat: f64,
        pitch: f64,
        finest: f64,
    },
    /// The cutter leaves its centre no circle to run on: it is as wide as
    /// the thread, or wider.
    CutterTooWide { cutter: f64, thread: f64 },
}

/// The circle the tool's centre runs on for the last pass, and what was
/// done about the flanks a round cutter thins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    /// The radius the tool's centre runs on, "Looser by" included.
    pub radius: f64,
    /// The radius before anything was taken back for the cutter's size
    /// (and before "Looser by"): the tooth's point at D / 2 plus its reach.
    pub before: f64,
    /// How far the tooth reaches past the thread's root:
    /// 0.866 × (P / 8 − flat); 0 with no flat given.
    pub reach: f64,
    /// The loss on the flanks across the hole, from the circle before.
    pub loss: f64,
    /// Taken off the circle for it: the loss, or the reach where that is
    /// the smaller.
    pub taken_back: f64,
    /// The loss still left across the hole.
    pub left_across: f64,
    /// The loss still left on each flank along the axis: across / √3.
    pub left_along: f64,
    /// Whether what is left along the axis is more than a twentieth of the
    /// pitch, and is warned of.
    pub warns: bool,
}

/// The loss on the thread's flanks across the hole, from a round cutter
/// whose centre runs on a circle of `circle` radius in a thread of `radius`
/// (half its major diameter): 3 × P² × (r − R) / (8π² × r × R). The plan's
/// own working, for a small angle; against Fromentin and Poulachon's table
/// it is a little high.
pub fn flank_loss(radius: f64, circle: f64, pitch: f64) -> f64 {
    3.0 * pitch * pitch * (radius - circle) / (8.0 * PI * PI * radius * circle)
}

/// The circle of the last pass for `thread`, made `looser` wider across,
/// with `cutter` (the owner's decision 6):
///
/// - The tooth's point runs at D / 2, and a sharper tooth further out by
///   its reach, 0.866 × (P / 8 − flat). No flat given is taken as P / 8.
/// - The circle is that less half the cutter.
/// - The loss on the flanks, worked out on that circle, is taken off it as
///   far as the reach goes, so that the bottom of the thread still comes
///   out full: never more than the reach.
/// - "Looser by" then moves the circle out by half of itself.
pub fn circle(thread: Thread, looser: f64, cutter: Cutter) -> Result<Circle, CircleError> {
    let root = thread.root_flat();
    let flat = cutter.tip_flat.unwrap_or(root);
    if flat > root + 1e-9 {
        return Err(CircleError::ToothTooFlat {
            tip_flat: flat,
            pitch: thread.pitch,
            finest: 8.0 * flat,
        });
    }
    let reach = (REACH_PER_FLAT * (root - flat)).max(0.0);
    let r = thread.diameter / 2.0;
    let before = r + reach - cutter.diameter / 2.0;
    let too_wide = CircleError::CutterTooWide {
        cutter: cutter.diameter,
        thread: thread.diameter,
    };
    if before <= 0.0 {
        return Err(too_wide);
    }
    let loss = flank_loss(r, before, thread.pitch).max(0.0);
    let taken_back = loss.min(reach);
    let left_across = loss - taken_back;
    let left_along = left_across / 3f64.sqrt();
    let radius = before - taken_back + looser / 2.0;
    if radius <= 0.0 {
        return Err(too_wide);
    }
    Ok(Circle {
        radius,
        before,
        reach,
        loss,
        taken_back,
        left_across,
        left_along,
        warns: left_along > WARN_SHARE * thread.pitch,
    })
}

/// The radii the tool's centre runs on, pass by pass, from a hole drilled
/// `hole` wide to the last pass's circle `last`, for a cutter `cutter` wide
/// across its teeth. The passes take equal areas of the groove: the tooth's
/// point reaches the share √(i / n) of the depth from the hole's wall in
/// pass i of n, so the first is the deepest and the last the lightest.
/// "Last pass twice" is the caller's: the last radius is given once. At
/// least one pass.
pub fn pass_radii(hole: f64, cutter: f64, last: f64, passes: u32) -> Vec<f64> {
    let n = passes.max(1);
    // Where the tooth's point would touch the hole's wall.
    let start = hole / 2.0 - cutter / 2.0;
    (1..=n)
        .map(|i| {
            if i == n {
                last
            } else {
                start + (last - start) * (i as f64 / n as f64).sqrt()
            }
        })
        .collect()
}

/// The smallest circle a thread mill's centre is run on, mm: an arc of a
/// lead in, half as wide, still reads back from a file written to the
/// thousandth of a mm.
pub const SMALLEST_CIRCLE: f64 = 0.02;

/// Passes in the radius where neither the step nor the tool's row gives a
/// number.
pub const PASSES: u32 = 2;

/// The fewest and the most passes in the radius.
pub const PASSES_RANGE: [u32; 2] = [1, 10];

/// The slowest a pass's centre is fed, mm/min: a file is written to the
/// thousandth, and a feed slower than this is no feed to cut with.
pub const LEAST_FEED: f64 = 1.0;

/// How many passes in the radius `count` asks for: the step's or the row's,
/// else [`PASSES`], held within [`PASSES_RANGE`].
pub fn pass_count(count: Option<u32>) -> u32 {
    count.unwrap_or(PASSES).clamp(PASSES_RANGE[0], PASSES_RANGE[1])
}

/// The major diameter a thread mill's row feed is for: the thread the tool
/// was sold for, `sold`, where that is wider than the tool is across its
/// teeth (`cutter`), else the thread being cut.
pub fn sold_for(sold: Option<f64>, cutter: f64, thread: Thread) -> f64 {
    sold.filter(|sold| *sold > cutter + 1e-9).unwrap_or(thread.diameter)
}

/// Whether a hole drilled `hole` wide takes a thread mill `cutter` wide
/// across its teeth whose last pass runs on a circle of `circle` radius.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoleFit {
    Fits,
    /// The hole is no wider than the cutter: it does not go in.
    TooNarrow,
    /// The hole is as wide as the thread, or as the cutter reaches on the
    /// last pass: nothing is left to cut.
    NothingLeft,
}

/// See [`HoleFit`].
pub fn hole_fit(thread: Thread, hole: f64, cutter: f64, circle: f64) -> HoleFit {
    if hole <= cutter + 1e-9 {
        HoleFit::TooNarrow
    } else if hole >= thread.diameter || hole / 2.0 >= circle + cutter / 2.0 - 1e-9 {
        HoleFit::NothingLeft
    } else {
        HoleFit::Fits
    }
}

/// One pass round a hole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pass {
    /// The radius the tool's centre runs on.
    pub radius: f64,
    /// The feed at the tool's centre that keeps the teeth at their feed.
    pub feed: f64,
    /// The last pass run again.
    pub again: bool,
    /// How far into the wall it cuts, in the radius: from where the pass
    /// before left the wall, or the drilled hole's wall for the first.
    pub cut: f64,
}

/// The passes round a hole drilled `hole` wide, of a thread mill `cutter`
/// wide across its teeth whose last pass runs on a circle of `circle`
/// radius: [`pass_count`] of `count` passes of equal area
/// ([`pass_radii`]), none on a circle smaller than [`SMALLEST_CIRCLE`] or
/// larger than the last, the last run again where `spring` says so, each
/// fed to keep the teeth at `teeth` ([`centre_feed`]). What the step's
/// builder writes and the step's panel shows.
pub fn passes(hole: f64, cutter: f64, circle: f64, count: Option<u32>, spring: bool, teeth: f64) -> Vec<Pass> {
    let mut radii: Vec<f64> = pass_radii(hole, cutter, circle, pass_count(count))
        .into_iter()
        .map(|r| r.max(SMALLEST_CIRCLE).min(circle))
        .collect();
    let first_again = radii.len();
    if spring {
        radii.push(circle);
    }
    let mut wall = hole / 2.0 - cutter / 2.0;
    radii
        .iter()
        .enumerate()
        .map(|(i, &radius)| {
            let cut = (radius - wall).max(0.0);
            wall = wall.max(radius);
            Pass {
                radius,
                feed: centre_feed(teeth, radius, cutter),
                again: i >= first_again,
                cut,
            }
        })
        .collect()
}

/// The feed at the teeth that a thread mill's cutting row means. Its feed
/// is the feed at the tool's centre for the thread it is sold for, of
/// `sold` major diameter, with the tooth's point at that radius
/// (`feeds.rs`, `thread_mill`): the teeth go round `sold / (sold − d)`
/// times as fast.
pub fn teeth_feed(row_feed: f64, sold: f64, cutter: f64) -> f64 {
    row_feed * sold / (sold - cutter)
}

/// The feed at the tool's centre on a circle of `circle` radius that keeps
/// the teeth at `teeth`: centre = teeth × R / (R + d / 2). An early pass,
/// on a smaller circle, is fed slower.
pub fn centre_feed(teeth: f64, circle: f64, cutter: f64) -> f64 {
    teeth * circle / (circle + cutter / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    fn m(name: &str) -> Thread {
        find(Standard::MetricCoarse, name).unwrap().thread()
    }

    fn no_flat(d: f64) -> Cutter {
        Cutter {
            diameter: d,
            tip_flat: None,
        }
    }

    #[test]
    fn bores_agree_with_the_published_tables() {
        // ISO 965-1, class 6H: (thread, smallest bore, largest bore).
        let published = [
            ("M1.4", 1.075, 1.160),
            ("M1.6", 1.221, 1.321),
            ("M2", 1.567, 1.679),
            ("M2.5", 2.013, 2.138),
            ("M3", 2.459, 2.599),
            ("M4", 3.242, 3.422),
            ("M5", 4.134, 4.334),
            ("M6", 4.917, 5.153),
            ("M7", 5.917, 6.153),
            ("M8", 6.647, 6.912),
            ("M10", 8.376, 8.676),
            ("M12", 10.106, 10.441),
        ];
        for (name, small, large) in published {
            let t = m(name);
            assert!(near(t.minor(), small, 0.0006), "{name}: {}", t.minor());
            let largest = t.largest_bore();
            assert!(near(largest, large, 0.0006), "{name}: {largest}");
        }
        let fine = find(Standard::MetricFine, "M8x1").unwrap().thread();
        assert!(near(fine.minor(), 6.917, 0.0006));
        assert!(near(fine.largest_bore(), 7.153, 0.0006));
        // 1/4-20 UNC: basic minor diameter 0.1959 inch.
        let quarter = find(Standard::Unc, "1/4-20").unwrap().thread();
        assert!(near(quarter.minor() / IN, 0.1959, 0.00005));
    }

    #[test]
    fn the_plans_table_of_numbers() {
        let m3 = m("M3");
        assert!(near(m3.root_flat(), 0.0625, 1e-12));
        assert!(near(m("M4").root_flat(), 0.0875, 1e-12));
        // 5H / 8 = 0.5413 × P.
        assert!(near(m3.depth(), 0.2706, 0.0001));
        assert_eq!(find(Standard::MetricCoarse, "M3").unwrap().drill, 2.5);
        assert_eq!(find(Standard::MetricCoarse, "M4").unwrap().drill, 3.3);
    }

    #[test]
    fn unified_bores_agree_with_the_published_tables() {
        // ASME B1.1-2008, class 2B, inches: (diameter, threads per inch,
        // largest minor diameter), as a maker of nuts prints it.
        let published = [
            (0.060, 80.0, 0.0514),
            (0.073, 64.0, 0.0623),
            (0.073, 72.0, 0.0635),
            (0.086, 56.0, 0.0737),
            (0.086, 64.0, 0.0752),
            (0.099, 48.0, 0.0845),
            (0.099, 56.0, 0.0865),
            (0.112, 40.0, 0.0939),
            (0.112, 48.0, 0.0968),
            (0.125, 40.0, 0.1062),
            (0.138, 32.0, 0.114),
            (0.138, 40.0, 0.119),
            (0.164, 32.0, 0.139),
            (0.164, 36.0, 0.142),
            (0.190, 24.0, 0.156),
            (0.190, 32.0, 0.164),
            (0.216, 24.0, 0.181),
            (0.250, 20.0, 0.207),
            (0.250, 28.0, 0.220),
            (0.3125, 18.0, 0.265),
            (0.3125, 24.0, 0.277),
            (0.375, 16.0, 0.321),
            (0.375, 24.0, 0.340),
            (0.4375, 14.0, 0.376),
            (0.4375, 20.0, 0.395),
            (0.5, 13.0, 0.434),
            (0.5, 20.0, 0.457),
            (0.625, 11.0, 0.546),
            (0.75, 10.0, 0.663),
            (1.0, 8.0, 0.890),
        ];
        for (d, tpi, largest) in published {
            let t = Thread::new(d * IN, IN / tpi);
            // Four places under #6, three from there up, where both the
            // smallest bore and the tolerance were rounded.
            let tol = if d < 0.138 { 0.0001 } else { 0.0006 };
            assert!(near(t.largest_bore() / IN, largest, tol), "{d}-{tpi}: {}", t.largest_bore() / IN);
            // The same typed in mm to the thousandth.
            let mm = |v: f64| (v * 1000.0).round() / 1000.0;
            let typed = Thread::new(mm(d * IN), mm(IN / tpi));
            assert!(near(typed.largest_bore(), t.largest_bore(), 0.002), "{d}-{tpi}: {}", typed.largest_bore());
        }
    }

    #[test]
    fn a_pitch_of_no_table_is_judged_as_those_next_to_it() {
        // M1 is a 5H nut in ISO 965: 0.729 to 0.785.
        assert!(near(m("M1").largest_bore(), 0.785, 0.0006));
        // The standard's formula for grade 6, which its table rounds: P to 0.8,
        // and from 1.
        let formula = |p: f64| if p <= 0.8 { 0.433 * p - 0.190 * p.powf(1.22) } else { 0.230 * p.powf(0.7) };
        for p in [0.32, 0.55, 0.65, 0.78, 1.1, 1.35, 1.6, 2.2, 2.8, 3.7] {
            let t = metric_tolerance(p);
            assert!((t / formula(p) - 1.0).abs() < 0.03, "{p}: {t}");
        }
        for (p, t) in TD1_GRADE_6 {
            assert_eq!(metric_tolerance(p), t);
            assert!(!Thread::new(20.0, p).is_unified(), "{p}");
        }
        // Coarser is never tighter.
        let all: Vec<f64> = (200..=4000).map(|i| metric_tolerance(i as f64 / 1000.0)).collect();
        assert!(all.windows(2).all(|w| w[0] <= w[1] + 1e-12));
    }

    /// Whatever is typed, to the hundredth of a mm, the drill offered for it is
    /// within the limit, the limit is under the thread's width, and beyond a
    /// pitch of 0.3 mm that is so by the standard alone.
    #[test]
    fn the_drill_offered_is_never_too_wide() {
        for standard in Standard::ALL {
            for l in table(standard) {
                assert!(l.drill <= l.thread().standards_largest(), "{}", l.name);
            }
        }
        for pitch in (200..=4000).step_by(7).chain([300, 500, 700, 794, 1000]).map(|p| p as f64 / 1000.0) {
            for d in (0..60).map(|i| pitch * 2.0 + 0.61 + i as f64 * 0.37) {
                let t = Thread::new(d, pitch);
                let largest = t.largest_bore();
                assert!(t.usual_drill() <= largest && largest < d, "{d}×{pitch}: {largest}");
                assert!(largest <= t.standards_largest() + 0.02, "{d}×{pitch}: {largest}");
                if pitch >= 0.3 {
                    assert_eq!(largest, t.standards_largest(), "{d}×{pitch}");
                }
            }
        }
    }

    #[test]
    fn the_owners_bits_and_the_small_sizes_are_in_the_tables() {
        for name in [
            "M1.4×0.3",
            "M1.6×0.35",
            "M2×0.4",
            "M2.5×0.45",
            "M3",
            "M4",
            "M5",
            "M6",
            "M7",
        ] {
            assert!(find(Standard::MetricCoarse, name).is_some(), "{name}");
        }
        assert_eq!(find(Standard::MetricCoarse, "M1.4").unwrap().pitch, 0.3);
        let m7 = find(Standard::MetricCoarse, "M7").unwrap();
        assert_eq!((m7.name, m7.diameter, m7.pitch, m7.drill), ("M7×1", 7.0, 1.0, 6.0));
        for typed in ["M7x1", "M7×1", "M7 x 1"] {
            assert_eq!(find(Standard::MetricCoarse, typed).unwrap().name, "M7×1", "{typed}");
        }
        // M7 has no fine pitch in the table.
        assert!(find(Standard::MetricFine, "M7×0.75").is_none());
        assert_eq!(
            find(Standard::MetricCoarse, "M4 x 0.7").unwrap().name,
            "M4×0.7"
        );
        assert_eq!(find(Standard::MetricFine, "M4×0.5").unwrap().drill, 3.5);
        // A bare diameter finds only a coarse thread.
        assert!(find(Standard::MetricFine, "M8").is_none());
        assert!(find(Standard::MetricCoarse, "M4×0.5").is_none());
        let unf = find(Standard::Unf, "#10-32").unwrap();
        assert!(near(unf.diameter, 4.826, 1e-9));
        assert!(near(unf.pitch, 0.79375, 1e-9));
        assert!(find(Standard::Unc, "1/2-13").is_some());
        assert!(find(Standard::Unc, "nothing").is_none());
    }

    #[test]
    fn every_line_is_sound() {
        for standard in Standard::ALL {
            let lines = table(standard);
            assert!(!lines.is_empty());
            for l in lines {
                let t = l.thread();
                assert!(l.pitch > 0.0 && l.pitch < l.diameter / 2.0, "{}", l.name);
                // The drill is over the smallest bore and under the
                // largest.
                assert!(l.drill > t.minor() && l.drill < l.diameter, "{}", l.name);
                assert!(l.drill <= t.largest_bore(), "{}", l.name);
            }
            for pair in lines.windows(2) {
                assert!(pair[0].diameter <= pair[1].diameter);
            }
        }
    }

    #[test]
    fn a_typed_thread_is_offered_its_drill() {
        assert_eq!(Thread::new(4.0, 0.7).typed_drill(), 3.3);
        assert_eq!(Thread::new(7.0, 1.0).typed_drill(), 6.0);
        assert!(near(Thread::new(1.4, 0.3).typed_drill(), 1.1, 1e-12));
    }

    #[test]
    fn the_circle_for_each_of_the_owners_bits() {
        // Decision 10: (thread, cutter, radius with no flat given).
        let bits = [
            ("M1.4", 1.05, 0.175),
            ("M1.6", 1.2, 0.2),
            ("M2", 1.5, 0.25),
            ("M2.5", 1.95, 0.275),
            ("M3", 2.42, 0.29),
            ("M4", 3.15, 0.425),
            ("M5", 4.0, 0.5),
            ("M6", 4.8, 0.6),
        ];
        for (name, d, radius) in bits {
            let t = m(name);
            let c = circle(t, 0.0, no_flat(d)).unwrap();
            assert!(near(c.radius, radius, 1e-9), "{name}: {}", c.radius);
            assert_eq!(c.before, c.radius);
            assert_eq!(c.reach, 0.0);
            assert_eq!(c.taken_back, 0.0);
            assert_eq!(c.left_across, c.loss);
            // None of the owner's bits thins the flanks enough to warn.
            assert!(!c.warns, "{name}: {}", c.left_along);
            assert!(c.left_along < t.pitch / 20.0);
        }
    }

    #[test]
    fn the_plans_flank_figures_for_makeras_bits() {
        let m3 = circle(m("M3"), 0.0, no_flat(2.42)).unwrap();
        assert!(near(m3.left_along, 0.015, 0.0005), "{}", m3.left_along);
        assert!(near(m3.left_across, 0.026, 0.0005), "{}", m3.left_across);
        // The plan's table gives M4 0.019 and 0.033; its own formula gives
        // 0.0199 and 0.0345 on R = 0.425 (0.033 is the loss on R = 0.440,
        // the circle of a tooth with a flat of 0.07).
        let m4 = circle(m("M4"), 0.0, no_flat(3.15)).unwrap();
        assert!(near(m4.left_along, 0.0199, 0.0001), "{}", m4.left_along);
        assert!(near(m4.left_across, 0.0345, 0.0001), "{}", m4.left_across);
        assert!(near(m4.left_across / m4.left_along, 3f64.sqrt(), 1e-12));
    }

    #[test]
    fn the_loss_against_sandviks_figures() {
        // M30×3: a 21.7 mm cutter about 0.07, an 11.7 mm one about 0.01.
        // Sandvik gives one figure; the plan's table gives 0.060 and 0.015.
        let big = flank_loss(15.0, 15.0 - 21.7 / 2.0, 3.0);
        let small = flank_loss(15.0, 15.0 - 11.7 / 2.0, 3.0);
        assert!(near(big, 0.060, 0.0005), "{big}");
        assert!(near(small, 0.015, 0.0005), "{small}");
        assert!(near(big, 0.07, 0.011));
        assert!(near(small, 0.01, 0.005));
        assert!(big > 3.0 * small);
    }

    #[test]
    fn the_loss_against_the_papers_table() {
        // Fromentin and Poulachon (2010): (major, pitch, cutter, loss across).
        let paper = [
            (8.0, 1.0, 6.0, 0.026),
            (16.0, 1.0, 6.0, 0.0028),
            (16.0, 1.0, 12.0, 0.013),
            (16.0, 2.0, 12.0, 0.055),
            (16.0, 4.0, 12.0, 0.204),
            (32.0, 1.0, 6.0, 0.0005),
            (32.0, 2.0, 12.0, 0.0056),
            (32.0, 4.0, 12.0, 0.022),
            (32.0, 2.0, 24.0, 0.027),
            (32.0, 4.0, 24.0, 0.107),
        ];
        for (major, pitch, d, given) in paper {
            let r = major / 2.0;
            let loss = flank_loss(r, r - d / 2.0, pitch);
            let off = (loss - given) / given;
            assert!(
                off.abs() <= 0.15,
                "{major}×{pitch}, {d} mm: {loss} against {given}"
            );
        }
    }

    #[test]
    fn the_plans_m4_examples_of_the_correction() {
        let m4 = m("M4");
        let with = |flat: Option<f64>| {
            circle(
                m4,
                0.0,
                Cutter {
                    diameter: 3.15,
                    tip_flat: flat,
                },
            )
            .unwrap()
        };
        // 0.05: run out by its reach, the whole loss taken back. The plan's
        // 0.427 is 0.458 − 0.031 in rounded figures; worked through it is
        // 0.4261.
        let sharp = with(Some(0.05));
        assert!(near(sharp.before, 0.458, 0.0006), "{}", sharp.before);
        assert!(near(sharp.radius, 0.427, 0.001), "{}", sharp.radius);
        assert_eq!(sharp.taken_back, sharp.loss);
        assert_eq!(sharp.left_across, 0.0);
        // 0.07: only the reach, 0.015, taken back, and 0.018 left.
        let blunter = with(Some(0.07));
        assert!(near(blunter.before, 0.440, 0.0006), "{}", blunter.before);
        assert!(near(blunter.radius, 0.425, 0.0006), "{}", blunter.radius);
        assert!(near(blunter.taken_back, 0.015, 0.0006));
        assert!(near(blunter.left_across, 0.018, 0.0006));
        assert_eq!(blunter.taken_back, blunter.reach);
        // None given: P / 8, nothing taken back.
        let none = with(None);
        assert!(near(none.before, 0.425, 1e-9));
        assert!(near(none.radius, 0.425, 1e-9));
        assert_eq!(none.taken_back, 0.0);
        // A flat of exactly P / 8 is the same as none.
        let exact = with(Some(0.0875));
        assert!(near(exact.radius, none.radius, 1e-12));
        assert!(near(exact.taken_back, 0.0, 1e-12));
        // The tooth's point is never run inside the thread's own radius.
        for c in [sharp, blunter, none] {
            assert!(c.radius + 3.15 / 2.0 >= 2.0 - 1e-12);
        }
    }

    #[test]
    fn looser_by_moves_the_circle_out_by_half_of_itself() {
        let tight = circle(m("M4"), 0.0, no_flat(3.15)).unwrap();
        let loose = circle(m("M4"), 0.1, no_flat(3.15)).unwrap();
        assert!(near(loose.radius - tight.radius, 0.05, 1e-12));
        assert_eq!(loose.loss, tight.loss);
        assert_eq!(loose.before, tight.before);
        let tighter = circle(m("M4"), -0.2, no_flat(3.15)).unwrap();
        assert!(near(tight.radius - tighter.radius, 0.1, 1e-12));
    }

    #[test]
    fn a_tooth_too_flat_for_the_pitch_is_refused() {
        let flat = Cutter {
            diameter: 2.42,
            tip_flat: Some(0.1),
        };
        assert_eq!(
            circle(m("M3"), 0.0, flat),
            Err(CircleError::ToothTooFlat {
                tip_flat: 0.1,
                pitch: 0.5,
                finest: 0.8
            })
        );
        // The same tooth cuts M6's pitch of 1.
        assert!(circle(m("M6"), 0.0, flat).is_ok());
    }

    #[test]
    fn a_cutter_as_wide_as_the_thread_is_refused() {
        assert!(matches!(
            circle(m("M3"), 0.0, no_flat(3.0)),
            Err(CircleError::CutterTooWide { .. })
        ));
        assert!(matches!(
            circle(m("M3"), 0.0, no_flat(3.2)),
            Err(CircleError::CutterTooWide { .. })
        ));
        // A looser so negative that nothing is left of the circle.
        assert!(matches!(
            circle(m("M3"), -0.6, no_flat(2.42)),
            Err(CircleError::CutterTooWide { .. })
        ));
    }

    #[test]
    fn a_large_cutter_warns() {
        // M30×3 with the 21.7 mm cutter and no flat: 0.034 along the axis,
        // under 3 / 20; a 25 mm one leaves more than a twentieth.
        let t = Thread::new(30.0, 3.0);
        let c = circle(t, 0.0, no_flat(21.7)).unwrap();
        assert!(near(c.left_along, 0.034, 0.0006));
        assert!(!c.warns);
        let wide = circle(Thread::new(4.0, 0.7), 0.0, no_flat(3.9)).unwrap();
        assert!(wide.left_along > 0.7 / 20.0 && wide.warns);
    }

    #[test]
    fn passes_take_equal_areas() {
        // M4, a 3.3 mm hole, the 3.15 mm bit, three passes.
        let d = 3.15;
        let radii = pass_radii(3.3, d, 0.425, 3);
        assert_eq!(radii.len(), 3);
        assert_eq!(*radii.last().unwrap(), 0.425);
        let start = 3.3 / 2.0 - d / 2.0;
        // The groove cut by a vee to a depth x is as x², so equal areas are
        // equal steps of the depth squared.
        let mut before = 0.0;
        let mut areas = Vec::new();
        for r in &radii {
            let x = (r - start) / (0.425 - start);
            areas.push(x * x - before);
            before = x * x;
        }
        for a in &areas {
            assert!(near(*a, 1.0 / 3.0, 1e-12), "{areas:?}");
        }
        // The first is the deepest in the radius, the last the lightest.
        let steps = [radii[0] - start, radii[1] - radii[0], radii[2] - radii[1]];
        assert!(steps[0] > steps[1] && steps[1] > steps[2]);
    }

    #[test]
    fn passes_of_the_m1_4_bits_logged_run() {
        // A 1.15 mm hole, the 1.05 mm bit, 3 passes to 0.175: the log's
        // first pass was at 0.122.
        let radii = pass_radii(1.15, 1.05, 0.175, 3);
        assert!(near(radii[0], 0.122, 0.0006), "{radii:?}");
        assert_eq!(radii[2], 0.175);
        // No passes asked is one.
        assert_eq!(pass_radii(1.15, 1.05, 0.175, 0), vec![0.175]);
        assert_eq!(pass_radii(1.15, 1.05, 0.175, 1), vec![0.175]);
    }

    #[test]
    fn the_feed_at_the_teeth_and_at_the_centre() {
        // The starter M4 bit's brass row: 96 mm/min at the centre is 452 at
        // the teeth.
        let teeth = teeth_feed(96.0, 4.0, 3.15);
        assert!(near(teeth, 451.8, 0.1), "{teeth}");
        // The thread it is sold for, on its own circle, gets the row's feed
        // back.
        assert!(near(centre_feed(teeth, 0.425, 3.15), 96.0, 1e-9));
        // An earlier pass on a smaller circle is fed slower.
        assert!(centre_feed(teeth, 0.3, 3.15) < 96.0);
        // The same bit in a wider thread keeps its teeth at the row's feed:
        // the centre goes faster, as the circle is larger.
        let m5 = circle(m("M5"), 0.0, no_flat(3.15)).unwrap();
        let wider = centre_feed(teeth, m5.radius, 3.15);
        assert!(wider > 96.0);
        assert!(near(
            wider * (m5.radius + 3.15 / 2.0) / m5.radius,
            teeth,
            1e-9
        ));
    }

    #[test]
    fn a_thread_is_named_and_drilled_as_its_line() {
        let m4 = Thread::new(4.0, 0.7);
        assert_eq!(m4.name(), "M4×0.7");
        assert_eq!(m4.usual_drill(), 3.3);
        let quarter = find(Standard::Unc, "1/4-20").unwrap();
        assert_eq!(quarter.thread().name(), "1/4-20");
        assert_eq!(quarter.thread().usual_drill(), quarter.drill);
        // Fine is found as fine.
        assert_eq!(Thread::new(8.0, 1.0).name(), "M8×1");
        // Typed by hand: M and its numbers, drilled D − P.
        let odd = Thread::new(4.2, 0.65);
        assert!(odd.line().is_none());
        assert_eq!(odd.name(), "M4.2×0.65");
        assert_eq!(odd.usual_drill(), 3.6);
    }
}
