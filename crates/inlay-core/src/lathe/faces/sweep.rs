//! Curved faces gone over round the bar: at one place along it after another the mill stands
//! while the bar turns over all the angles the faces are up at there, and goes across the bar
//! as it turns.
//!
//! - **The mill goes with the place that is up** ([`Rocked::across`]). A face that is not round
//!   about the bar's axis is up beside the axis, and goes on past a mill that stands still: at
//!   the sides of a corner the rim would then cut it, and leave the more the further along
//!   the bar. Going with it the flat of the mill lies on the face at every angle.
//! - **Not with its middle there**, which hardly cuts, but half its radius beside it, to the
//!   side the material goes to: what stands over the face then meets the rim first.
//! - **From sweep to sweep** along the bar it goes no further than the mill's flat still lies on
//!   the face between them. Over a face that leans along the bar the foremost of the rim cuts,
//!   and leaves a stair: there the next is so near that a step of it is within the ridge, and
//!   the mill stands over the place, for that to be where the face is up.
//! - **No sweep is under the part**, wherever the mill stands and between the places of the
//!   sweep too: [`Tip::height_turning`] is asked of every piece of it, and a piece that is
//!   further over the part than it may be is halved.
//! - **Beside a wall along the bar** the last sweep before it is found to the thousandth, and
//!   goes with the mill's middle over the place, so that it comes right up to the wall.
//! - **A hollow is not swept** ([`flat_and_curved`]): the rim alone cuts in it, on both sides at
//!   once, and lines along the bar leave less of it by far fewer moves.
//! - **What sweeps do not come to**, as beside a wall that stands up from the bar's side, is
//!   told by [`Sweep::leaves`] and left to lines along the bar.

use super::groups::{groups, Group, Member};
use super::look::{turned_by, Piece};
use super::reached::{OFF, STAYS};
use super::tip::{Stand, Tip};
use super::way::{height_at, lowest_at, places_of, up, Place, Way, HIGHER, UP};
use super::{Face, Turned};
use crate::geom::length;
use crate::model::Triangle;
use crate::toolpath::P3;

/// How much of the mill's radius it stands beside the place that is up, and how much of it is
/// kept for that place not being where it was taken to be.
const BESIDE: f64 = 0.5;
const SPARE: f64 = 0.2;
/// How far off that place it may be for going straight across, mm.
const ASIDE: f64 = 0.02;
/// The least from sweep to sweep, mm, and from place to place of one, degrees.
const LEAST: f64 = 0.005;
const FINE: f64 = 0.02;
/// The most from place to place of a sweep, degrees.
const MOST: f64 = 5.0;
/// Angles nearer than this are one, degrees.
const ONE: f64 = 0.02;
/// How many times further apart than any two flats of a curve beside one another two places may
/// be up and still be one sweep, and the same where how it bends is not known, degrees.
const APART: f64 = 1.6;
const UNKNOWN: f64 = 5.0;
/// The faces up about so many angles are kept apart from the rest.
const SECTORS: usize = 24;
/// The most sweeps looked for beside walls, and how many angles are asked for one.
const WALLS: usize = 12;
const ASKED: usize = 24;
/// How far past the places left a later mill's sweep goes at the least, degrees: they are said to
/// be up where their flat is, which its edges are not.
const PAST: f64 = 3.0;
/// How far from the angle a place is up at it is looked for under the mill, degrees.
const LOOKED: [f64; 11] = [1.0, 2.0, 4.0, 7.0, 11.0, 16.0, 22.0, 30.0, 42.0, 56.0, 75.0];
/// How much wider the mill is taken: a place across the bar between two of a sweep is said to
/// the thousandth.
const ROUNDED: f64 = 0.0006;

/// A flat end mill and how it is to go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rocking {
    pub radius: f64,
    /// The most that may stand between two sweeps, mm.
    pub ridge: f64,
    /// How far a sweep may be over the part, mm, for being straight from place to place.
    pub close: f64,
    /// The most from one sweep to the next along the bar, mm.
    pub stepover: f64,
    /// Where along the bar its middle may be.
    pub along: [f64; 2],
}

/// A turn of the bar under a mill that stands at one place along it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sweep {
    pub along: f64,
    pub radius: f64,
    /// Places of it, each an angle of the bar and how high the tip is there, as a [`Way`] is
    /// along the bar: straight between them, by the angle.
    pub way: Way,
    /// Where across the bar the mill's middle is at angles, the first and the last of `way` among
    /// them or further out.
    pub track: Way,
}

/// A place along the bar for a sweep.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    pub along: f64,
    /// Whether it is the last before a wall.
    pub wall: bool,
    /// Whether the foremost of the rim cuts there, a face that leans along the bar.
    pub leans: bool,
}

impl Stop {
    /// Whether the mill stands over the place that is up, and not beside it.
    pub fn over_it(&self) -> bool {
        self.wall || self.leans
    }
}

/// A place of a face, with the angle it is up at, counted as the sweeps are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub place: Place,
    pub angle: f64,
}

/// A flat of a curved face.
struct Facet {
    triangle: Triangle,
    angle: f64,
    /// From which angle to which its face is up.
    span: [f64; 2],
    /// How it leans along the bar: the share of its way out that goes there.
    leans: f64,
}

/// Curved faces that are gone over in one go.
pub struct Rocked<'a> {
    tip: &'a Tip,
    facets: Vec<Facet>,
    /// What of the faces is up about each of so many angles.
    up: Vec<Tip>,
    /// Half the widest flat across the bar, mm.
    half: f64,
    /// How far apart two places are up at the most that are one sweep.
    apart: f64,
    spots: Vec<Spot>,
}

/// What of a sweep's faces is up at an angle: its middle, across and up, with the bar there.
#[derive(Debug, Clone, Copy)]
struct Node {
    angle: f64,
    across: f64,
    height: f64,
    /// Half of how wide it is.
    half: f64,
}

/// The angle of a sweep's place, where the middle is across the bar, and how low the tip may
/// be there.
#[derive(Debug, Clone, Copy)]
struct Knot {
    angle: f64,
    across: f64,
    low: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Meets {
    Faces,
    Higher,
    None,
}

fn thousandth(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0 + 0.0
}

/// The faces of a group that are cut along the bar however the mill moves, flat ones and those
/// with a hollow, and its other curved ones: those that touch one another together, by the
/// first angle they are up at.
pub fn flat_and_curved(faces: &[Face], group: &Group) -> (Vec<Member>, Vec<Vec<Member>>) {
    let turns = |member: &&Member| {
        let face = &faces[member.face];
        face.span.is_some_and(|span| span.turns > 0.0) && !face.bends.iter().any(|bend| bend.hollow)
    };
    let (curved, flat): (Vec<Member>, Vec<Member>) = group.faces.iter().partition(|member| turns(member));
    let alone: Vec<Face> = curved.iter().map(|member| faces[member.face].clone()).collect();
    let mut apart: Vec<Vec<Member>> = groups(&alone).iter().map(|group| group.faces.iter().map(|one| curved[one.face]).collect()).collect();
    let first = |of: &[Member]| of.iter().map(|one| one.from).fold(f64::INFINITY, f64::min);
    apart.sort_by(|a, b| first(a).total_cmp(&first(b)));
    (flat, apart)
}

impl<'a> Rocked<'a> {
    /// Of the `members` of a group of `faces`, all their angles counted `back` by so much. Of
    /// mills with `radii` from the narrowest to the widest, whose middles may be anywhere in
    /// `along` the bar: for its places, as [`super::Over::places`] has them.
    pub fn of(tip: &'a Tip, faces: &[Face], members: &[Member], back: f64, radii: [f64; 2], along: [f64; 2]) -> Rocked<'a> {
        let (mut facets, mut all) = (Vec::new(), Vec::new());
        let (mut half, mut widest): (f64, f64) = (0.0, 0.0);
        for member in members {
            let face = &faces[member.face];
            let Some(span) = face.span else { continue };
            let on = member.from - span.from - back;
            let counted = |angle: Option<f64>| angle.map_or(span.from + span.turns / 2.0, |angle| span.nearest(angle)) + on;
            for piece in &face.pieces {
                let Some(up) = piece.angle else { continue };
                facets.push(Facet { triangle: piece.triangle, angle: counted(Some(up)), span: [span.from + on, span.to() + on], leans: piece.out[0] });
                let y = piece.triangle.map(|p| Turned::to(up).of(p)[1]);
                half = half.max((y[0].max(y[1]).max(y[2]) - y[0].min(y[1]).min(y[2])) / 2.0);
            }
            widest = face.bends.iter().map(|bend| bend.to - bend.from).fold(widest, f64::max);
            all.extend(places_of(tip, face, radii, along).into_iter().map(|(piece, place)| Spot { place, angle: counted(piece.angle) }));
        }
        facets.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        let about = |k: usize| {
            let middle = 360.0 * k as f64 / SECTORS as f64;
            let near = |piece: &&Piece| piece.angle.is_some_and(|up| turned_by(up - middle).abs() < UP + 180.0 / SECTORS as f64);
            let triangles: Vec<Triangle> = members.iter().flat_map(|member| &faces[member.face].pieces).filter(near).map(|piece| piece.triangle).collect();
            Tip::new(&triangles)
        };
        let apart = if widest > 0.0 { widest * APART } else { UNKNOWN };
        Rocked { tip, facets, up: (0..SECTORS).map(about).collect(), half, apart, spots: all }
    }

    /// Places all over the faces.
    pub fn spots(&self) -> &[Spot] {
        &self.spots
    }

    /// How far beside the place that is up the middle of the mill stands.
    pub fn beside(&self, radius: f64) -> f64 {
        (radius * BESIDE).min(radius * (1.0 - SPARE) - self.half).max(0.0)
    }

    /// How far from sweep to sweep the mill may go over a face that is level along the bar, and
    /// how far along the bar from its middle it cuts one through.
    fn level(&self, mill: &Rocking) -> [f64; 2] {
        let r = mill.radius;
        let aside = (self.beside(r) + self.half).min(r * 0.95);
        let half = (r * r - aside * aside).sqrt() * 0.98;
        [mill.stepover.min(2.0 * half).max(LEAST), half]
    }

    /// Where along the bar the sweeps of a mill go, in order. Of the places `left` by the mills
    /// before it those it comes to; all of the faces with None.
    pub fn stops(&self, mill: &Rocking, left: Option<&[Spot]>) -> Vec<Stop> {
        let [step, half] = self.level(mill);
        // From where to where sweeps are asked for, and how far apart at the most.
        let mut asked: Vec<([f64; 2], f64)> = Vec::new();
        let mut even: Vec<[f64; 2]> = Vec::new();
        for facet in &self.facets {
            let x = facet.triangle.map(|p| p[0]);
            let [low, high] = [x[0].min(x[1]).min(x[2]), x[0].max(x[1]).max(x[2])];
            let near = mill.ridge / facet.leans.abs().max(1e-9);
            if near >= step {
                even.push([low, high]);
            } else {
                // Its way out leans back from where it rises to.
                let along = if facet.leans < 0.0 { [low - mill.radius, high - half] } else { [low + half, high + mill.radius] };
                asked.push(([along[0], along[1].max(along[0])], near.max(LEAST)));
            }
        }
        let leaning = asked.len();
        for [low, high] in joined(even) {
            let middle = (low + high) / 2.0;
            asked.push(([(low + half).min(middle), (high - half).max(middle)], step));
        }
        let mut out: Vec<f64> = Vec::new();
        let mut at = asked.iter().map(|(along, _)| along[0]).fold(f64::INFINITY, f64::min);
        while at.is_finite() {
            out.push(at);
            // On to where the next has to be, or to where the asking goes on after a gap.
            let ends = asked.iter().filter(|(along, _)| along[0] <= at + 1e-6).map(|(along, _)| along[1]).fold(at, f64::max);
            let mut to = if ends > at + 1e-6 { ends } else { f64::INFINITY };
            for ([begins, end], near) in &asked {
                if *end > at + 1e-6 {
                    to = to.min((at + near).max(*begins));
                }
            }
            at = to;
        }
        let [low, high] = mill.along;
        let mut out: Vec<Stop> = out.iter().map(|x| thousandth(x.clamp(low, high))).map(|along| Stop { along, wall: false, leans: false }).collect();
        for stop in &mut out {
            // Not past what holds the bar by a rounding.
            stop.along = stop.along.max((low * 1000.0).ceil() / 1000.0).min((high * 1000.0).floor() / 1000.0);
        }
        out.dedup_by(|a, b| a.along == b.along);
        for stop in &mut out {
            stop.wall = stop.along - low < 1e-3 || high - stop.along < 1e-3;
            stop.leans = asked[..leaning].iter().any(|([from, to], _)| (from - 1e-3..=to + 1e-3).contains(&stop.along));
        }
        let walls = self.before_walls(mill, &out);
        out.extend(walls);
        out.sort_by(|a, b| a.along.total_cmp(&b.along).then(b.wall.cmp(&a.wall)));
        out.dedup_by(|a, b| a.along == b.along);
        if let Some(left) = left {
            out.retain(|stop| left.iter().any(|spot| (spot.place.at[0] - stop.along).abs() <= mill.radius + OFF));
        }
        out
    }

    /// The last places before walls between stops: where the mill comes down to the faces at one
    /// of two beside one another and not at the other.
    fn before_walls(&self, mill: &Rocking, stops: &[Stop]) -> Vec<Stop> {
        let mut angles: Vec<f64> = self.facets.iter().map(|facet| thousandth(facet.angle)).collect();
        angles.dedup_by(|a, b| *a - *b <= ONE);
        let count = angles.len().min(ASKED);
        let angles: Vec<f64> = (0..count).map(|i| angles[i * angles.len() / count]).collect();
        let higher = |x: f64, nodes: &[Node], angle: f64| (!nodes.is_empty()).then(|| self.meets(angle, x, across(nodes, angle), mill.radius + ROUNDED).0 == Meets::Higher);
        let mut found: Vec<f64> = Vec::new();
        let mut before: Option<(f64, Vec<Option<bool>>)> = None;
        for stop in stops {
            let nodes = self.nodes(stop.along, mill.radius);
            let now: Vec<Option<bool>> = angles.iter().map(|angle| higher(stop.along, &nodes, *angle)).collect();
            if let Some((was, then)) = &before {
                for ((angle, a), b) in angles.iter().zip(then).zip(&now) {
                    let (Some(a), Some(b)) = (a, b) else { continue };
                    let [mut low, mut high] = [*was, stop.along].map(|x| (x * 1000.0).round() as i64);
                    if a == b || found.len() >= WALLS || found.iter().any(|x| (x - *was) * (x - stop.along) <= 0.0) {
                        continue;
                    }
                    while high - low > 1 {
                        let middle = (low + high) / 2;
                        let x = middle as f64 / 1000.0;
                        if higher(x, &self.nodes(x, mill.radius), *angle) == Some(*a) { low = middle } else { high = middle }
                    }
                    found.push((if *a { high } else { low }) as f64 / 1000.0);
                }
            }
            before = Some((stop.along, now));
        }
        found.into_iter().map(|along| Stop { along, wall: true, leans: false }).collect()
    }

    /// The sweeps at a place along the bar: one for each stretch of angles in which the faces are
    /// up under the mill and it comes down to them, with its middle `beside` the place that is
    /// up, plus to the back. Of places `left` by the mills before, only about those.
    pub fn sweeps(&self, mill: &Rocking, along: f64, beside: f64, left: Option<&[Spot]>) -> Vec<Sweep> {
        let nodes = self.nodes(along, mill.radius);
        let mut out = Vec::new();
        for (nodes, [from, to]) in self.parted(nodes) {
            let within = match left {
                None => [from, to],
                Some(left) => {
                    let near = left.iter().filter(|spot| (spot.place.at[0] - along).abs() <= mill.radius + OFF && (from..=to).contains(&spot.angle)).map(|spot| spot.angle);
                    let [low, high] = near.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], angle| [low.min(angle), high.max(angle)]);
                    if low > high {
                        continue;
                    }
                    {
                        let past = self.apart.max(PAST);
                        [from.max(low - past), to.min(high + past)]
                    }
                }
            };
            out.extend(self.over(mill, along, beside, &nodes, within.map(thousandth)));
        }
        out
    }

    /// What of the faces is up under a mill that stands `along` the bar.
    fn nodes(&self, along: f64, radius: f64) -> Vec<Node> {
        let mut out: Vec<(Node, [f64; 2], usize)> = Vec::new();
        for facet in &self.facets {
            // Of one that leans, on the side it rises to: that is where it is cut.
            let level = facet.leans.abs() < 1e-3;
            let window = [if level || facet.leans > 0.0 { along - radius } else { along }, if level || facet.leans < 0.0 { along + radius } else { along }];
            let turned = Turned::to(facet.angle);
            let (mut wide, mut height, mut count) = ([f64::INFINITY, f64::NEG_INFINITY], 0.0, 0.0);
            for p in within(&facet.triangle, window) {
                let p = turned.of(p);
                wide = [wide[0].min(p[1]), wide[1].max(p[1])];
                (height, count) = (height + p[2], count + 1.0);
            }
            if count == 0.0 {
                continue;
            }
            match out.last_mut() {
                Some((node, all, of)) if facet.angle - node.angle <= ONE => {
                    *all = [all[0].min(wide[0]), all[1].max(wide[1])];
                    node.height += (height / count - node.height) / (*of as f64 + 1.0);
                    *of += 1;
                }
                _ => out.push((Node { angle: facet.angle, across: 0.0, height: height / count, half: 0.0 }, wide, 1)),
            }
        }
        out.into_iter().map(|(node, wide, _)| Node { across: (wide[0] + wide[1]) / 2.0, half: (wide[1] - wide[0]) / 2.0, ..node }).collect()
    }

    /// The same in stretches of angles, each with where it begins and ends: a face of flats
    /// goes on past the first and the last by half of the step to the next, to where the edge of
    /// that flat is up, which is a node of its own.
    fn parted(&self, nodes: Vec<Node>) -> Vec<(Vec<Node>, [f64; 2])> {
        let mut out: Vec<Vec<Node>> = Vec::new();
        for node in nodes {
            match out.last_mut() {
                Some(last) if node.angle - last[last.len() - 1].angle <= self.apart => last.push(node),
                _ => out.push(vec![node]),
            }
        }
        let [low, high] = self.facets.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], facet| [low.min(facet.span[0]), high.max(facet.span[1])]);
        let half = self.apart / APART / 2.0;
        out.into_iter().map(|nodes| {
            let last = nodes.len() - 1;
            let by = if last == 0 { [half; 2] } else { [(nodes[1].angle - nodes[0].angle) / 2.0, (nodes[last].angle - nodes[last - 1].angle) / 2.0] };
            let ends = [(nodes[0].angle - by[0]).max(low), (nodes[last].angle + by[1]).min(high)];
            let edge = |node: &Node, on: f64, by: f64| {
                // The less of the way to the edge the less far it goes on.
                let (sin, cos) = on.to_radians().sin_cos();
                let across = node.across + node.half * (on / by).clamp(-1.0, 1.0);
                Node { angle: node.angle + on, across: across * cos - node.height * sin, height: across * sin + node.height * cos, half: 0.0 }
            };
            let [first, after] = [edge(&nodes[0], ends[0] - nodes[0].angle, by[0]), edge(&nodes[last], ends[1] - nodes[last].angle, by[1])];
            let mut all = nodes;
            if first.angle < all[0].angle - ONE {
                all.insert(0, first);
            }
            if after.angle > all[all.len() - 1].angle + ONE {
                all.push(after);
            }
            (all, ends)
        }).collect()
    }

    /// What the mill meets where it stands, and how low it may come.
    fn meets(&self, angle: f64, along: f64, across: f64, radius: f64) -> (Meets, Option<f64>) {
        let stand = Stand::at(along, across, radius);
        let sector = (angle.rem_euclid(360.0) / 360.0 * SECTORS as f64).round() as usize % SECTORS;
        let (low, under) = (self.tip.height(angle, stand), self.up[sector].height(angle, stand));
        let (Some(high), Some(under)) = (low, under) else { return (Meets::None, low) };
        let beside = || self.up[sector].height(angle, Stand { radius: radius + HIGHER, ..stand }).is_some_and(|beside| high <= beside + HIGHER);
        (if high <= under + HIGHER || beside() { Meets::Faces } else { Meets::Higher }, low)
    }

    /// The sweeps over one stretch of angles.
    fn over(&self, mill: &Rocking, along: f64, beside: f64, nodes: &[Node], [from, to]: [f64; 2]) -> Vec<Sweep> {
        let radius = mill.radius + ROUNDED;
        let track = self.track(nodes, beside, [from, to]);
        let at = |angle: f64| {
            let across = height_at(&track, angle).unwrap_or(0.0);
            let (meets, low) = self.meets(angle, along, across, radius);
            (Knot { angle, across, low }, meets)
        };
        // Where a flat of the faces is up, and between so near that a wave stands little over
        // the straight.
        let high = nodes.iter().map(|node| node.height).fold(1.0, f64::max);
        let most = (5.6 * mill.close / high).sqrt().to_degrees().clamp(FINE, MOST);
        let mut angles = vec![from];
        for next in nodes.iter().map(|node| thousandth(node.angle)).filter(|angle| *angle > from + ONE && *angle < to - ONE).chain([to]) {
            let last = angles[angles.len() - 1];
            let count = ((next - last) / most).ceil().max(1.0);
            angles.extend((1..=count as usize).map(|i| thousandth(last + (next - last) * i as f64 / count)));
        }
        angles.dedup();
        let mut stretches: Vec<Vec<(Knot, bool)>> = vec![Vec::new()];
        let mut take = |knot: Knot, meets: Meets| {
            let Some(last) = stretches.last_mut() else { return };
            match meets {
                Meets::Higher if last.is_empty() => {}
                Meets::Higher => stretches.push(Vec::new()),
                Meets::None if last.is_empty() => {}
                _ => last.push((knot, meets == Meets::Faces)),
            }
        };
        let mut before: Option<(Knot, Meets)> = None;
        for angle in angles {
            let (knot, meets) = at(angle);
            if let Some((was, met)) = before.filter(|(_, met)| *met != meets) {
                let (mut low, mut high) = ((was, met), (knot, meets));
                while high.0.angle - low.0.angle > FINE {
                    let middle = at(thousandth((low.0.angle + high.0.angle) / 2.0));
                    if middle.1 == met { low = middle } else { high = middle }
                }
                [low, high].into_iter().filter(|(one, _)| one.angle > was.angle && one.angle < knot.angle).for_each(|(one, met)| take(one, met));
            }
            take(knot, meets);
            before = Some((knot, meets));
        }
        let swept = |mut stretch: Vec<(Knot, bool)>| {
            // Not on past the faces.
            while stretch.last().is_some_and(|(_, met)| !met) {
                stretch.pop();
            }
            (stretch.len() > 1).then(|| self.swept(mill, along, &stretch, &track))
        };
        stretches.into_iter().filter_map(swept).collect()
    }

    /// Where the mill goes across the bar, straight from place to place and no further than [`ASIDE`]
    /// from where it is to go.
    fn track(&self, nodes: &[Node], beside: f64, [from, to]: [f64; 2]) -> Way {
        let is = |angle: f64| [angle, across(nodes, angle) + beside];
        let count = ((to - from) / 0.5).ceil().max(1.0);
        let mut all: Way = (0..=count as usize).map(|i| is(thousandth(from + (to - from) * i as f64 / count))).chain(nodes.iter().map(|node| thousandth(node.angle)).filter(|angle| *angle > from && *angle < to).map(is)).collect();
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        all.dedup_by(|a, b| a[0] == b[0]);
        straightened(&all, [-ASIDE, ASIDE]).into_iter().map(|[angle, across]| [angle, thousandth(across)]).collect()
    }

    fn swept(&self, mill: &Rocking, along: f64, stretch: &[(Knot, bool)], track: &Way) -> Sweep {
        // Half of how far it may be over the part is kept for making it straighter.
        let close = mill.close / 2.0;
        let at = |angle: f64| {
            let across = height_at(track, angle).unwrap_or(0.0);
            Knot { angle, across, low: self.tip.height(angle, Stand::at(along, across, mill.radius + ROUNDED)) }
        };
        let mut way: Way = Vec::new();
        let mut from = 0;
        while from + 1 < stretch.len() {
            // On to the next place that meets the faces: over a hole straight from edge to edge,
            // and not into it.
            let next = (from + 1..stretch.len()).find(|&k| stretch[k].1).unwrap_or(stretch.len() - 1);
            let (a, b) = (stretch[from].0, stretch[next].0);
            let edges = [a.low, b.low].map(|low| low.unwrap_or(f64::NEG_INFINITY));
            let over = |angle: f64| if next > from + 1 { edges[0] + (edges[1] - edges[0]) * ((angle - a.angle) / (b.angle - a.angle)) } else { f64::NEG_INFINITY };
            for k in from..next {
                // Straight across from place to place of the track.
                let ends = [stretch[k].0, stretch[k + 1].0];
                let mut knots = vec![ends[0]];
                knots.extend(track.iter().map(|place| place[0]).filter(|angle| *angle > ends[0].angle && *angle < ends[1].angle).map(at));
                knots.push(ends[1]);
                let mut open: Vec<[Knot; 2]> = knots.windows(2).rev().map(|two| [two[0], two[1]]).collect();
                while let Some([a, b]) = open.pop() {
                    let turning = self.tip.height_turning([a.angle, b.angle], [a.across, b.across], [along; 2], mill.radius + ROUNDED);
                    let is = [0, 1].map(|k| turning.map_or(f64::NEG_INFINITY, |ends| ends[k]).max(over([a, b][k].angle)));
                    let asked = [a, b].map(|knot| knot.low.unwrap_or(f64::NEG_INFINITY).max(over(knot.angle)));
                    let near = (0..2).all(|k| is[k] - asked[k] <= close);
                    if near || b.angle - a.angle <= FINE {
                        for (knot, height) in [a, b].into_iter().zip(is) {
                            match way.last_mut() {
                                Some(last) if last[0] == knot.angle && (last[1] - height).abs() <= close => last[1] = last[1].max(height),
                                _ => way.push([knot.angle, height]),
                            }
                        }
                    } else {
                        let middle = at(thousandth((a.angle + b.angle) / 2.0));
                        open.extend([[middle, b], [a, middle]]);
                    }
                }
            }
            from = next;
        }
        // Nowhere lower than it was, and as little higher.
        let mut way = straightened(&way, [-1e-9, close]);
        for place in &mut way {
            place[1] = up(place[1]);
        }
        Sweep { along, radius: mill.radius, way, track: track.clone() }
    }
}

/// Where across the bar the faces are up at an angle: at one of a flat its middle, and between
/// two from the one to the other as each goes round with the bar.
fn across(nodes: &[Node], angle: f64) -> f64 {
    let of = |node: &Node| {
        let (sin, cos) = (angle - node.angle).to_radians().sin_cos();
        node.across * cos - node.height * sin
    };
    let after = nodes.partition_point(|node| node.angle <= angle);
    match (after.checked_sub(1).map(|before| &nodes[before]), nodes.get(after)) {
        (Some(a), Some(b)) => {
            let share = (angle - a.angle) / (b.angle - a.angle);
            of(a) * (1.0 - share) + of(b) * share
        }
        (Some(one), None) | (None, Some(one)) => of(one),
        (None, None) => 0.0,
    }
}

/// The same places but for those that the straight way past them goes by no lower than the first
/// of `by` and no higher than the second. Two places at one angle both stay.
fn straightened(all: &[[f64; 2]], by: [f64; 2]) -> Way {
    let straight = |i: usize, k: usize| {
        let ([x0, z0], [x1, z1]) = (all[i], all[k]);
        all[i + 1..k].iter().all(|[x, z]| (by[0]..=by[1]).contains(&(z0 + (z1 - z0) * ((x - x0) / (x1 - x0)) - z)))
    };
    let mut out: Way = Vec::new();
    let mut i = 0;
    while i < all.len() {
        out.push(all[i]);
        let mut next = i + 1;
        while next + 1 < all.len() && all[next][0] > all[i][0] && all[next + 1][0] > all[next][0] && straight(i, next + 1) {
            next += 1;
        }
        i = next;
    }
    out
}

/// The corners of what of a triangle is in a stretch along the bar.
fn within(t: &Triangle, [low, high]: [f64; 2]) -> Vec<P3> {
    let mut out: Vec<P3> = t.iter().filter(|p| (low..=high).contains(&p[0])).copied().collect();
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        for x in [low, high] {
            if (a[0] < x) != (b[0] < x) {
                let share = (x - a[0]) / (b[0] - a[0]);
                out.push([x, a[1] + (b[1] - a[1]) * share, a[2] + (b[2] - a[2]) * share]);
            }
        }
    }
    out
}

/// Stretches in order, those that meet as one.
fn joined(mut stretches: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    stretches.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for [from, to] in stretches {
        match out.last_mut() {
            Some(last) if from <= last[1] + 1e-3 => last[1] = last[1].max(to),
            _ => out.push([from, to]),
        }
    }
    out
}

impl Sweep {
    /// From which angle to which it goes.
    pub fn ends(&self) -> [f64; 2] {
        [self.way[0][0], self.way[self.way.len() - 1][0]]
    }

    /// Where across the bar the mill's middle is at an angle.
    pub fn across(&self, angle: f64) -> f64 {
        let [from, to] = self.ends();
        height_at(&self.track, angle.clamp(from, to)).unwrap_or(0.0)
    }

    /// How much it leaves of a place, by how far that then is from the mill: of a few angles of
    /// the bar the best, and no longer looked for once it is `enough`.
    pub fn leaves(&self, spot: &Spot, enough: f64) -> f64 {
        let at = spot.place.at;
        let beside = at[0] - self.along;
        if beside.abs() > self.radius + STAYS {
            return f64::INFINITY;
        }
        let half = (self.radius * self.radius - beside * beside).max(0.0).sqrt();
        let [from, to] = self.ends();
        // How far across from the mill's middle it is, and how much is left of it.
        let off = |angle: f64| Turned::to(angle).of(at)[1] - self.across(angle);
        let left = |angle: f64| {
            let aside = (length(beside, off(angle)) - self.radius).max(0.0);
            lowest_at(&self.way, angle).map_or(f64::INFINITY, |height| length(aside, (height - Turned::to(angle).of(at)[2]).max(0.0)))
        };
        let own = spot.angle.clamp(from, to);
        let mut least = left(own);
        if least <= enough {
            return least;
        }
        let mut angles: Vec<f64> = LOOKED.iter().flat_map(|by| [own - by, own + by]).filter(|angle| (from..=to).contains(angle)).chain([own, from, to]).collect();
        // The mill stood lower at an upright step than just to one side of it.
        angles.extend(self.way.windows(2).filter(|two| two[0][0] == two[1][0]).map(|two| two[0][0]));
        angles.sort_by(f64::total_cmp);
        for two in angles.windows(2) {
            // Where it comes under the middle of the mill, and where under its rim.
            for by in [0.0, half, -half] {
                let [mut a, mut b] = [two[0], two[1]];
                let under = off(a) < by;
                if under != (off(b) < by) {
                    while b - a > 1e-3 {
                        let middle = (a + b) / 2.0;
                        if (off(middle) < by) == under { a = middle } else { b = middle }
                    }
                    least = least.min(left(a)).min(left(b));
                }
            }
            least = least.min(left(two[0]));
            if least <= enough {
                break;
            }
        }
        least
    }
}
