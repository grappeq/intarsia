//! The moves of parting off ([`PartOff`]): the slot at one of a part's ends, what it
//! finishes of the part there, and the neck or the cut right through.
//!
//! - **At the far end** all is the same with the slot past the part, but for the way the mill
//!   goes: along the bar towards the chuck on every pass, as in every step that turns the bar.
//!   So it climbs there too. Nothing is mirrored: each place is told from the end it is at.
//! - **The slot** goes down at two places in turn, depth by depth by the row, with
//!   the mill's rim over the axis: the place further from the part first, then the
//!   one beside it, [`KEPT`] off its end face. Where the profile left a stem over a
//!   rounded or a sloping end, the second goes along over that as well at each depth.
//!   So the neck is not thin before the last of them.
//! - **It counts from the bar's circle**: whether a profile above it gave a file is
//!   not known, and material taken for gone would be plunged into.
//! - **The finish** is that of a profile ([`Finish`]) over as much of the part, with
//!   the turn onto the axis that makes the end face square.
//! - **The neck** is the lowest the mill goes. It meets the part at the end face, or
//!   where a rounded end comes to the neck's radius: the part is cut nowhere, and
//!   the point of a dome stays inside the neck.
//! - **Right through** all this is done with a neck of 1 mm across. The last depth
//!   goes to the axis with the mill's middle over it, along the point of a rounded end
//!   where there is one, and ends beside the end face: the part comes free with
//!   nothing left to cut. At the far end it begins there and goes on over the point: the
//!   part stays on the chuck, and what comes loose lies behind the mill.
//! - **Past the axis**, at the far end where it is asked, that last plunge beside the end face
//!   goes on down, and comes up to the axis before the way over the point ([`Along::past`]): along
//!   that the part itself is under the mill. It is one plunge: what it cuts loose is not gone
//!   down beside again.
//! - **Beside the end face** the mill stands a thousandth further off where its edge touches a
//!   blunt point ([`Parting::beside`]), in the finish and in the last depth alike.

use super::super::part_off::SLOT;
use super::super::turned_path::{thousandth_up, TurnedPath};
use super::super::turning_tasks::{End, OnTheAxis, PartOff, SAME_PLACE};
use super::super::{num, Means, Neck};
use super::above::Profile;
use super::along::Along;
use super::at_once::Bar;
use super::finish::Finish;
use super::limits::{comes_to, stem, Limits, FAR, STEM};
use super::rough::{joined, Rough, BEFORE, SKIN};
use super::standing::{covered, left_standing, LeftStanding};
use crate::lathe::{FlatMill, Heights, Outline};
use crate::tools::{CuttingSettings, Tool};

/// Left on the part for its finish as the slot goes down, mm, and no more of the
/// mill's width than this: the slot is only a quarter wider than the mill.
const KEPT: f64 = 0.2;
const OF_THE_MILL: f64 = 0.1;
/// The most the finish leaves standing on a slope, mm: a profile's own default.
const RIDGE: f64 = 0.02;
/// How far round the axis the bar is left for the last depth of a cut right through,
/// mm: as little as still turns the part, as the mill's middle cuts there.
pub(in super::super) const LAST: f64 = 0.5;
/// Thinner across than this the bar is cut through, mm.
pub(crate) const THROUGH: f64 = 0.1;

/// The slot at an `end` of a part that reaches from `low` to `high`: where the mill's middle
/// stands at its two places, the further one first. No edge is past the slot or in the part by
/// what a file rounds a place to.
fn places([low, high]: [f64; 2], end: End, diameter: f64) -> [f64; 2] {
    let radius = diameter / 2.0;
    match end {
        End::Chuck => [thousandth_up(low - SLOT * diameter + radius), -thousandth_up(radius - low)],
        End::Far => [-thousandth_up(radius - high - SLOT * diameter), thousandth_up(high + radius)],
    }
}

/// From where to where along the bar the slot at an `end` of a part goes.
pub(in super::super) fn slot([low, high]: [f64; 2], end: End, mill: &Tool) -> [f64; 2] {
    match end {
        End::Chuck => [low - SLOT * mill.diameter, low],
        End::Far => [high, high + SLOT * mill.diameter],
    }
}

/// Where the part ends that is parted off at its `end`.
pub(in super::super) fn face([low, high]: [f64; 2], end: End) -> f64 {
    match end {
        End::Chuck => low,
        End::Far => high,
    }
}

/// Two places along the bar in order, the one further into the part than the other.
fn in_order(end: End, outer: f64, inner: f64) -> [f64; 2] {
    match end {
        End::Chuck => [outer, inner],
        End::Far => [inner, outer],
    }
}

/// What the step means to do to the bar: a cut right through goes to the axis with the
/// mill's middle in the slot, and cuts the bar in two there and over what of the part's
/// own point is as thin as nothing; every other leaves the neck.
pub(in super::super) fn means(task: &PartOff, part: &OnTheAxis, mill: &Tool) -> Means {
    let end = task.end;
    let [far, near] = places(part.ends, end, mill.diameter);
    let [from, to] = slot(part.ends, end, mill);
    let past = if end == End::Chuck { from } else { to };
    if !task.goes_through() {
        let [from, to] = in_order(end, past, meets(part, end, task.neck));
        return Means { neck: Some(Neck { from, to, across: task.neck }), ..Means::default() };
    }
    let [from, to] = in_order(end, far, near);
    Means { to_the_axis: Some([from - SAME_PLACE, to + SAME_PLACE]), through: Some(in_order(end, past, meets(part, end, THROUGH))), neck: None }
}

/// What holds `part` at the end that the step parts it off at, as the `profiles` above the
/// step leave it, each by the name of its step: how far into the part its [`stem`] goes, and
/// how thick that is across.
fn stems<'a>(profiles: &[&Profile<'a>], task: &PartOff, part: &OnTheAxis) -> Vec<(&'a str, [f64; 2])> {
    let own = profiles.iter().filter(|above| above.task.model == task.model && above.goes_to_the(task.end));
    own.map(|above| {
        let [to, radius] = stem(part, task.end, STEM, above.widest());
        (above.name, [to, 2.0 * radius])
    }).collect()
}

/// Why the neck cannot be as thick as asked: a lathe profile above leaves the bar
/// thinner there. How thick that is, mm across, and in words.
pub(in super::super) fn thinner_already(profiles: &[&Profile], task: &PartOff, part: &OnTheAxis) -> Option<(f64, String)> {
    let (name, [_, thick]) = stems(profiles, task, part).into_iter().reduce(|least, one| if one.1[1] < least.1[1] { one } else { least })?;
    (task.neck > thick + SAME_PLACE).then(|| {
        // To a hundredth, down: as thick can be left.
        let most = num((thick * 100.0 + 1e-6).floor() / 100.0);
        (thick, format!("A neck of {} mm cannot be left: \"{name}\" above turns the bar down to {most} mm beside the part's {} end. Leave a neck of {most} mm or less.", num(task.neck), task.end.said()))
    })
}

/// How far along the bar the step finishes its end of `part` with `mill`: as far as
/// the stem reaches that one of the `profiles` above it left there, or one with this mill
/// would. The part's end itself where no stem reaches over it. All the profiles count that are
/// not refused before their moves: it is of this step's own moves, and further is no fault.
pub(in super::super) fn finishes_to(profiles: &[Profile], task: &PartOff, part: &OnTheAxis, mill: &Tool) -> f64 {
    let own = stem(part, task.end, task.thick(), mill.diameter)[0];
    let all: Vec<&Profile> = profiles.iter().collect();
    let further = if task.end == End::Chuck { f64::max } else { f64::min };
    stems(&all, task, part).into_iter().map(|(_, [to, _])| to).chain([own]).fold(face(part.ends, task.end), further)
}

/// Where along the bar a neck `across` wide meets the part at its `end`.
pub(in super::super) fn meets(part: &OnTheAxis, end: End, across: f64) -> f64 {
    comes_to(&part.outline, across / 2.0, end == End::Far).unwrap_or(face(part.ends, end))
}

/// A parting off, ready to be cut.
pub(in super::super) struct Parting<'a> {
    pub(in super::super) part: &'a OnTheAxis,
    pub(in super::super) mill: &'a Tool,
    pub(in super::super) cutting: &'a CuttingSettings,
    /// The end of the part it is parted off at.
    pub(in super::super) end: End,
    /// How thick the neck is to be, 0 for right through.
    pub(in super::super) neck: f64,
    /// How far past the axis the tip goes in the last plunge: [`PartOff::past_the_axis`].
    pub(in super::super) past: f64,
    /// How far along the part its end is finished: [`finishes_to`].
    pub(in super::super) to: f64,
    /// How long the bar is, and how far from the axis it reaches as it turns.
    pub(in super::super) long: f64,
    pub(in super::super) sweeps: f64,
}

impl Parting<'_> {
    /// How low the mill goes with its rim over the axis: the neck's radius, or that
    /// of what is left for the last depth.
    fn floor(&self) -> f64 {
        if self.neck > 0.0 { self.neck / 2.0 } else { LAST }
    }

    /// Whether the bar is thicker than the neck.
    pub(in super::super) fn finds_any(&self) -> bool {
        self.sweeps > self.floor() + SKIN
    }

    /// Cuts it, the mill already in and beside the axis. What then is left on the
    /// part that the mill does not reach.
    pub(in super::super) fn cut(&self, out: &mut TurnedPath) -> Vec<LeftStanding> {
        let radius = self.mill.diameter / 2.0;
        let mill = FlatMill { radius, off: thousandth_up(radius) };
        let (end, face) = (self.end, face(self.part.ends, self.end));
        let [far, _] = places(self.part.ends, end, self.mill.diameter);
        let kept = KEPT.min(OF_THE_MILL * self.mill.diameter);
        let floor = self.floor();

        let [from, to] = in_order(end, if end == End::Chuck { -FAR } else { self.long + FAR }, meets(self.part, end, 2.0 * floor));
        let neck = Outline::bar(from, to, floor);
        let fine = self.part.outline.with(&neck);
        // Right through, the point is cut to the axis with no neck round it.
        let near = self.beside(if self.neck > 0.0 { &fine } else { &self.part.outline });
        // No middle further into the part than beside the face where that alone is cut.
        let top = if (self.to - face).abs() > SAME_PLACE { self.to } else { near };

        let limits = Limits {
            skin: self.part.outline.grown(kept).with(&neck),
            fine,
            finished: in_order(end, near, self.to),
            bar: Outline::bar(0.0, self.long, self.sweeps),
            long: self.long,
            middles: vec![in_order(end, near, top)],
            free: None,
        };
        let ridge = RIDGE.max(kept / 2.0);
        let beside = if end == End::Chuck { near - kept } else { near + kept };
        let rough = Rough { mill, cutting: self.cutting, limits: &limits, middles: in_order(end, beside, if top == near { beside } else { top }), ridge };
        let mut bar = self.slot(out, &rough, far, floor);

        let finish = Finish { mill, cutting: self.cutting, limits: &limits, middles: limits.middles[0], ridge: RIDGE, rough: ridge, first: true, advances: Default::default() };
        if let Some(planned) = finish.planned(&bar.left) {
            bar = finish.cut(out, &planned, bar);
        }
        if self.neck == 0.0 {
            self.through(out, &finish, &bar, [near, top], floor);
        }
        // A core left for the last depth covers nothing: it is cut.
        let inside = (self.neck > 0.0).then(|| covered(&self.part.outline, &bar.left, in_order(end, face, meets(self.part, end, self.neck)), self.part.ends[0])).flatten();
        inside.into_iter().chain(left_standing(&limits, &bar.left, in_order(end, face, self.to), self.part.ends)).collect()
    }

    /// Where the mill's middle stands beside the end face, to cut down to `over`. Where its edge
    /// touches a blunt point, that holds it up from the first of its way over the part, and the
    /// bar would stay as thick as the point beside it: a thousandth off it, it does not.
    fn beside(&self, over: &Outline) -> f64 {
        let [_, near] = places(self.part.ends, self.end, self.mill.diameter);
        if (self.to - face(self.part.ends, self.end)).abs() <= SAME_PLACE {
            return near;
        }
        let mill = FlatMill { radius: self.mill.diameter / 2.0, off: 0.0 };
        let [low, high] = in_order(self.end, near, self.to);
        let held_up = mill.lowest_along(over, low, high).at(near).is_some_and(|height| height > mill.lowest_at(over, near) + SKIN);
        match self.end {
            _ if !held_up => near,
            End::Chuck => near - 0.001,
            End::Far => near + 0.001,
        }
    }

    /// The slot down to `floor`, with the bar as it was before any step. Gives
    /// what then is of it.
    fn slot(&self, out: &mut TurnedPath, rough: &Rough, far: f64, floor: f64) -> Bar {
        let stepdown = self.cutting.stepdown;
        let mut bar = Bar::of(rough.limits.bar.clone());
        let lowest = rough.lowest();
        let mut stands = rough.stands(&bar.left);
        let mut above = self.sweeps;
        for depth in 1.. {
            let mut height = thousandth_up(self.sweeps - f64::from(depth) * stepdown);
            if height <= floor + SKIN {
                height = thousandth_up(floor);
            }
            let way = Heights::level(far, far, height);
            rough.pass(out, &way, &Heights::level(far, far, above), &bar.left.clone(), stepdown / 4.0, &mut bar);
            // How low it may go beside the part is worked out to a thousandth over it.
            let there = height.max(lowest.lowest());
            let passes = rough.at_a_depth(&lowest, &stands, there);
            let before = bar.left.clone();
            for &[from, to] in passes.iter().rev() {
                let way = Heights::level(from, to, there);
                rough.pass(out, &way, &stands, &before, stepdown / 4.0, &mut bar);
            }
            stands = stands.lowered(&passes, there);
            above = height;
            if height <= floor + SKIN {
                break;
            }
        }
        // Along the rounding or the slope of the end, for its finish.
        let before = bar.left.clone();
        for [from, to] in joined(stands.over(&lowest, SKIN), rough.middles).into_iter().rev() {
            let way = lowest.between(from, to);
            rough.pass(out, &way, &stands, &before, rough.ridge, &mut bar);
        }
        bar
    }

    /// The last depth of a cut right through, from what stands `floor` round the
    /// axis: to the axis with the mill's middle over it, ending beside the end face, or
    /// beginning there at the far end, and past the axis there where that is asked.
    fn through(&self, out: &mut TurnedPath, finish: &Finish, bar: &Bar, [near, top]: [f64; 2], floor: f64) {
        let mill = FlatMill { off: 0.0, ..finish.mill };
        let [low, high] = in_order(self.end, near, top);
        let lowest = mill.lowest_along(&self.part.outline, low, high);
        // As far along the point of the part as it is thinner than what still holds it.
        let thin = lowest.low(floor);
        let from = match self.end {
            End::Chuck => thin.first().map_or(near, |point| point[1]),
            End::Far => thin.last().map_or(near, |point| point[0]),
        };
        let [low, high] = in_order(self.end, near, from);
        let way = lowest.between(low, high);
        let rests = mill.lowest_at(&bar.left, high) + finish.rough.max(self.cutting.stepdown / 4.0) + BEFORE;
        let along = Along { mill, cutting: self.cutting, long: self.long, past: 0.0 };
        out.onto_the_axis(true);
        // Along a thin pin of the part's depth by depth, none of it down to the axis: the part is
        // not free yet.
        if finish.takes_too_much(&along, &way, bar) {
            finish.at_each_depth(out, &along, &way, &mut bar.clone());
        }
        // It begins beside the end face at the far end, where alone it may go past the axis.
        let last = Along { past: self.past, ..along };
        last.pass(out, &way, rests, &bar.left, &[], &|from, to| finish.turns(mill, from, to));
        out.onto_the_axis(false);
    }
}

/// The bar as a `slot` leaves it with a neck `across` wide, for how far it sticks out past it.
pub(in super::super) fn necked([from, to]: [f64; 2], across: f64) -> Outline {
    Outline::bar(from, to, across / 2.0)
}

/// What of the round neck `across` wide joins the part where it meets it, as a
/// share of the neck's own section: 0 where the part has a bore there as wide.
pub(in super::super) fn joined_share(part: &OnTheAxis, end: End, across: f64) -> f64 {
    /// Just inside the part, mm.
    const INSIDE: f64 = 0.02;
    const ASKED: u32 = 600;
    let inside = if end == End::Chuck { INSIDE } else { -INSIDE };
    let (x, radius) = (meets(part, end, across) + inside, across / 2.0);
    // Those that a line through one of the places up from the bar's axis may meet. A
    // part as it is kept holds none that stands upright, such as its end faces.
    let there: Vec<_> = part.triangles.iter().filter(|t| {
        let beside = |k: usize, low: f64, high: f64| t.iter().all(|p| p[k] > high) || t.iter().all(|p| p[k] < low);
        !beside(0, x, x) && !beside(1, -radius, radius) && t.iter().any(|p| p[2] > -radius)
    }).collect();
    // Places spread evenly over the circle.
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let at = |i: u32| {
        let (out, turn) = (radius * ((f64::from(i) + 0.5) / f64::from(ASKED)).sqrt(), golden * f64::from(i) + 0.1234);
        [out * turn.cos(), out * turn.sin()]
    };
    // Inside the part where the line comes out of it once more than it goes in.
    let inside = |[y, z]: [f64; 2]| {
        let over = |t: &&&crate::model::Triangle| {
            let side = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let [a, b, c] = ***t;
            let of = [side(b, c), side(c, a), side(a, b)];
            let whole: f64 = of.iter().sum();
            let within = of.iter().all(|s| *s >= 0.0) || of.iter().all(|s| *s <= 0.0);
            within && whole != 0.0 && (of[0] * a[2] + of[1] * b[2] + of[2] * c[2]) / whole > z
        };
        there.iter().filter(over).count() % 2 == 1
    };
    f64::from((0..ASKED).filter(|i| inside(at(*i))).count() as u32) / f64::from(ASKED)
}

/// From where to where along the bar an edge of `mill` comes, in the slot at an `end` of a
/// part and as it finishes that end up to `to`.
pub(in super::super) fn reaches(ends: [f64; 2], end: End, mill: &Tool, to: f64) -> [f64; 2] {
    let ([from, past], radius) = (slot(ends, end, mill), mill.diameter / 2.0);
    match end {
        _ if (to - face(ends, end)).abs() <= SAME_PLACE => [from, past],
        End::Chuck => [from, to + radius],
        End::Far => [to - radius, past],
    }
}
