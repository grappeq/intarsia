//! A part checked at a slant, its map for it at hand: a block that lies tilted
//! in the bar is faced with the bar turned to bring its top up, 0.3 too deep or
//! to its depth; what is said of the slant's side, which cuts are its own, and
//! which sides are named as not checked. The bar is `slant`'s, 60.04 long,
//! 44.03 deep and 16.02 thick, or a round one.

use crate::axis::tests::no_walls::no_walls;
use super::slant::*;
use super::*;
use crate::against::Found;
use crate::axis::tests::round::{rect as corners, round_bar};
use crate::axis::tests::run::{DRAWN, WIDE};
use crate::axis::tests::slant::facing;
use crate::axis::Angle;
use crate::between::edge_maps::{give, keys, lacking, turned_map};
use crate::between::laying::Laying;
use crate::timeline::tests::maps_of;
use crate::turn::tests::{contour, pocket};
use crate::turn::{lyings, Lying};
use crate::views::tests::round::to;

/// What a list with a slant says of a part checked on all of its sides.
pub(super) const NOT_SAID: &str = "What is left between the sides, what still joins and the tabs held are not said: the list turns the bar to a slant.";

/// `part` spun by `spin` degrees about its own upright and tilted so that its
/// top is level with the bar turned to `degrees`, its middle at `middle`: along
/// the bar, and to the back and up from the axis of a bar `deep` by `thick`.
pub(super) fn tilted(part: &[Triangle], spin: f64, degrees: f64, [x, back, up]: [f64; 3], [deep, thick]: [f64; 2]) -> (Vec<Triangle>, PlacedModel) {
    let bounds = |part: &[Triangle]| {
        let of = |pick: fn(f64, f64) -> f64, from: f64| [0, 1, 2].map(|i| part.iter().flatten().map(|p| p[i]).fold(from, pick));
        (of(f64::min, f64::INFINITY), of(f64::max, f64::NEG_INFINITY))
    };
    let (low, high) = bounds(part);
    let mid = [0, 1, 2].map(|i| (low[i] + high[i]) / 2.0);
    let ((sz, cz), (sx, cx)) = (spin.to_radians().sin_cos(), (-degrees).to_radians().sin_cos());
    let turned = |p: [f64; 3]| {
        let [a, b, c] = [0, 1, 2].map(|i| p[i] - mid[i]);
        let (a, b) = (a * cz - b * sz, a * sz + b * cz);
        [a + x, b * cx - c * sx + back + deep / 2.0, b * sx + c * cx + up + thick / 2.0]
    };
    let part: Vec<Triangle> = part.iter().map(|t| t.map(turned)).collect();
    let (low, high) = bounds(&part);
    let size = [0, 1, 2].map(|i| high[i] - low[i]);
    (part, PlacedModel { lift: low[2], ..placed(1, [low[0], low[1]], size) })
}

/// `p` with one part in it, its own map alone at hand.
pub(super) fn holding(mut p: Project, part: &[Triangle], placed: &PlacedModel) -> (Project, Maps) {
    let design = p.design.as_mut().unwrap();
    design.layers = [None, Some(1)].map(|model| Layer { id: model.unwrap_or(0), name: "layer".into(), hidden: false, locked: model.is_some(), color: None, model }).into();
    design.models = vec![placed.clone()];
    p.validate().unwrap();
    let maps = maps_of(&p, &[(1, part.to_vec())]);
    (p, maps)
}

/// Where a place `back` behind and `up` above the axis is at `degrees`: across
/// from the axis and above it.
pub(super) fn seen_at(degrees: f64, [_, back, up]: [f64; 3]) -> [f64; 2] {
    let (s, c) = degrees.to_radians().sin_cos();
    [back * c - up * s, back * s + up * c]
}

/// A block tilted to an angle, in a bar, and how deep a facing there reaches
/// its top.
pub(super) struct Block {
    pub(super) degrees: f64,
    pub(super) middle: [f64; 3],
    pub(super) round: bool,
}

pub(super) const SIZE: [f64; 3] = [9.0, 7.0, 4.0];
const ACROSS: f64 = 24.13;

impl Block {
    fn section(&self) -> [f64; 2] {
        if self.round { [ACROSS; 2] } else { [DEEP, THICK] }
    }

    /// How wide and how high the bar is seen at the block's angle.
    pub(super) fn bar(&self) -> [f64; 2] {
        if self.round {
            return [ACROSS; 2];
        }
        let (s, c) = self.degrees.to_radians().sin_cos();
        [DEEP * c.abs() + THICK * s.abs(), DEEP * s.abs() + THICK * c.abs()]
    }

    pub(super) fn depth(&self) -> f64 {
        self.bar()[1] / 2.0 - seen_at(self.degrees, self.middle)[1] - SIZE[2] / 2.0
    }

    /// The middle of its top on the page of the bar at its angle.
    pub(super) fn place(&self) -> [f64; 2] {
        [self.middle[0], seen_at(self.degrees, self.middle)[0] + self.bar()[0] / 2.0]
    }

    pub(super) fn part(&self) -> (Vec<Triangle>, PlacedModel) {
        tilted(&plate(SIZE[0], SIZE[1], SIZE[2]), 17.0, self.degrees, self.middle, self.section())
    }

    /// The bar with the block and the steps, its own map alone at hand.
    pub(super) fn own(&self, steps: Vec<Step>) -> (Project, Maps) {
        let p = if self.round {
            let r = ACROSS / 2.0;
            let mut p = round_bar(ACROSS, vec![corners([4.0, r - 4.0, 12.0, r + 5.0])], steps);
            p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
            let axis = p.machine.axis.as_mut().unwrap();
            (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
            p
        } else {
            held_free(steps)
        };
        let (part, placed) = self.part();
        holding(p, &part, &placed)
    }

    /// And every map the list wants.
    pub(super) fn all(&self, steps: Vec<Step>) -> (Project, Maps) {
        let (p, mut maps) = self.own(steps);
        let (part, placed) = self.part();
        give(&mut maps, &p, &part, &placed);
        assert!(!lacking(&maps, &p, &placed));
        (p, maps)
    }

    pub(super) fn faced(&self, past: f64) -> Vec<Step> {
        vec![to("t", self.degrees), facing("f", self.depth() + past)]
    }
}

pub(super) const AT_30: Block = Block { degrees: 30.0, middle: [43.0, 15.0, 0.0], round: false };

const BLOCKS: [Block; 5] = [
    AT_30,
    Block { degrees: 210.0, middle: [43.0, -15.0, 0.0], round: false },
    Block { degrees: 337.5, middle: [40.0, -12.0, 1.0], round: false },
    Block { degrees: 101.25, middle: [21.0, 11.0, -1.0], round: false },
    Block { degrees: 30.0, middle: [30.0, 2.5, 2.0], round: true },
];

pub(super) fn side(t: &Timeline, number: usize) -> &SideCheck {
    &t.models[0].turned.sides[number - 1]
}

pub(super) fn end_cut(t: &Timeline, number: usize) -> Option<Found> {
    side(t, number).end.unwrap().cut_into
}

/// The one of the slice: faced 0.3 too deep into a part's face that stands
/// tilted, with the bar turned to bring it up, the cut is said on the step, on
/// its side and at the end, where it is; to its depth nothing is. At the end on
/// the slant and with the bar turned back.
fn a_face_cut_too_deep_is_said_and_one_cut_to_its_depth_is_not(block: &Block) {
    for (past, back) in [(0.3, false), (0.0, false), (0.3, true), (0.0, true)] {
        let why = format!("{} {past} {back}, round: {}", block.degrees, block.round);
        let mut steps = block.faced(past);
        steps.extend(back.then(|| to("t180", 180.0)));
        let (p, maps) = block.all(steps);
        let t = went(&p, &maps);
        let turned = &t.models[0].turned;
        let on = side(&t, 2);
        assert_eq!((on.face, on.angle, on.not_checked), (None, Angle::of(block.degrees), false), "{why}");
        assert!(turned.not_checked_on.is_empty(), "{why}");
        assert_eq!((turned.not_said.as_slice(), turned.between_unsaid), (&[NOT_SAID.to_string()][..], Some(Unsaid::HasSlant)), "{why}");
        let found = [cut_into(&t, "f"), on.drawn.as_ref().map(|worst| worst.found), t.models[0].drawn.as_ref().map(|worst| worst.found), end_cut(&t, 2)];
        // In the pictures: of the step, seen from the slant.
        let least = t.snapshots[2].against.iter().copied().filter(|v| !v.is_nan()).fold(0.0, f32::min);
        assert!((f64::from(least) + past).abs() < 2e-3, "{why}: {least}");
        assert!(t.snapshots[2].below.is_none(), "{why}");
        if past == 0.0 {
            assert_eq!(found, [None; 4], "{why}");
            assert_eq!((on.end.unwrap().left, on.places.as_ref().unwrap().count), (None, 0), "{why}");
            continue;
        }
        for found in found {
            let found = found.unwrap_or_else(|| panic!("{why}: not said"));
            assert!((found.most - past).abs() < 2e-3 && (found.area - SIZE[0] * SIZE[1]).abs() < 4.0, "{why}: {found:?}");
            let [x, y] = block.place();
            assert!((found.at[0] - x).abs() < 0.2 && (found.at[1] - y).abs() < 0.2, "{why}: {found:?} is not at {x}, {y}");
        }
    }
}

#[test]
fn a_face_at_30_cut_too_deep_is_said_on_the_step_and_at_the_end() {
    let _open = no_walls();
    a_face_cut_too_deep_is_said_and_one_cut_to_its_depth_is_not(&BLOCKS[0]);
}

#[test]
fn a_face_on_the_far_side_cut_too_deep_is_said_on_the_step_and_at_the_end() {
    let _open = no_walls();
    a_face_cut_too_deep_is_said_and_one_cut_to_its_depth_is_not(&BLOCKS[1]);
}

#[test]
fn a_face_at_337_5_cut_too_deep_is_said_on_the_step_and_at_the_end() {
    let _open = no_walls();
    a_face_cut_too_deep_is_said_and_one_cut_to_its_depth_is_not(&BLOCKS[2]);
}

#[test]
fn a_face_at_101_25_cut_too_deep_is_said_on_the_step_and_at_the_end() {
    let _open = no_walls();
    a_face_cut_too_deep_is_said_and_one_cut_to_its_depth_is_not(&BLOCKS[3]);
}

#[test]
fn a_face_in_a_round_bar_cut_too_deep_is_said_on_the_step_and_at_the_end() {
    let _open = no_walls();
    a_face_cut_too_deep_is_said_and_one_cut_to_its_depth_is_not(&BLOCKS[4]);
}

/// The page a place of a slant is on is the one the stock is given on from
/// that angle: where the check says the cut, the stock stands 0.3 under the
/// block's top.
#[test]
fn a_place_of_a_slant_is_on_the_page_the_stock_is_seen_on() {
    let _open = no_walls();
    for block in &BLOCKS {
        let (p, maps) = block.all([block.faced(0.3), vec![to("t0", 0.0)]].concat());
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        let at = end_cut(&t, 2).unwrap().at;
        let angle = Angle::of(block.degrees).unwrap();
        let seen = crate::timeline::tests::stock_after(&cache, &p, 2).unwrap().seen_at(angle).unwrap();
        assert!((f64::from(seen.map.sample(at[0], at[1]).unwrap()) + block.depth() + 0.3).abs() < 2e-3, "{}", block.degrees);
    }
}

/// Of a step tied to a part, which none at a slant is yet, the words after the
/// place say the angle.
#[test]
fn the_words_after_a_place_of_a_slant_say_the_angle() {
    let steps = vec![to("t", 22.5), facing("f", 0.5), to("t90", 90.0), to("t0", 0.0)];
    let (p, maps) = AT_30.all(steps);
    let checked = [(1, "part", maps.find(&p.design.as_ref().unwrap().models[0], Laying::of(&p).unwrap().first(), THICK).unwrap())];
    let edges = crate::between::edge_maps::EdgeMaps::given(&p, Some(&maps), &checked);
    let mut cache = Seen::default();
    let kept = crate::between::seen(&mut cache, &p, &checked, &edges);
    let sides = kept.sides(&checked);
    assert_eq!([0, 1, 2, 3].map(|now| sides.page_said(now)), ["", " with the bar turned to 22.5°", " on the back edge as it stands", ""]);
    assert_eq!(sides.point(1, [3.254, 7.5]), [3.25, 7.5]);
    assert!(sides.checks(1) && !sides.missing(1, 0));
}

/// Cut into from 0 before the slant and after it, the block faced to its depth
/// at the slant between: what was cut after the bar left the slant is said at 0
/// alone, what was cut before shows from the slant too, and the facing is told
/// of neither.
#[test]
fn a_cut_from_another_direction_after_the_slant_is_not_said_as_the_slants() {
    let _open = no_walls();
    let deep = |id: &str| pocket(id, WIDE, 6.0);
    // Its highest edge 3.5 over the axis: 6 deep is 1.5 into it.
    let into = 3.5 * 0.5 + 2.0 * 30f64.to_radians().cos() - (THICK / 2.0 - 6.0);
    for before in [false, true] {
        let steps = if before {
            [vec![deep("p")], AT_30.faced(0.0), vec![to("t0", 0.0)]].concat()
        } else {
            [AT_30.faced(0.0), vec![to("t0", 0.0), deep("p")]].concat()
        };
        let (p, maps) = AT_30.all(steps);
        let t = went(&p, &maps);
        let at_0 = end_cut(&t, 3).unwrap();
        assert!(at_0.most > into - 0.3 && at_0.most < into + 0.7, "{at_0:?}, not {into}");
        assert!(cut_into(&t, "p").is_some() && cut_into(&t, "f").is_none(), "{before}");
        assert_eq!(side(&t, 2).drawn, None);
        assert_eq!(end_cut(&t, 2).is_some(), before);
        assert!(t.models[0].turned.not_checked_on.is_empty());
    }
}

/// Faced at 30 to the block and turned there again: 0.3 deeper then, the cut
/// is the second side's, and the end is said on the last side at the slant
/// alone.
#[test]
fn a_slant_turned_to_twice_is_read_at_its_last_side() {
    let _open = no_walls();
    let again = |past: f64| {
        let steps = [AT_30.faced(0.0), vec![to("t0", 0.0), to("again", 30.0), facing("g", AT_30.depth() + past)]].concat();
        let (p, maps) = AT_30.all(steps);
        assert_eq!(maps.len(), 2);
        went(&p, &maps)
    };
    let t = again(0.3);
    assert!(side(&t, 2).end.is_none() && side(&t, 2).drawn.is_none() && !side(&t, 2).not_checked);
    assert!((end_cut(&t, 4).unwrap().most - 0.3).abs() < 2e-3 && cut_into(&t, "f").is_none());
    assert!((cut_into(&t, "g").unwrap().most - 0.3).abs() < 2e-3);
    let t = again(0.0);
    assert_eq!((end_cut(&t, 4), cut_into(&t, "g"), t.models[0].turned.not_checked_on.as_slice()), (None, None, &[][..]));
}

/// A block lying askew, cut round from 0 to its very walls: from no slant is
/// that a cut into it, though its upright walls lean there. 0.3 inside them it
/// is one, from the slant too.
#[test]
fn a_part_cut_round_to_its_walls_is_not_cut_into_as_a_slant_sees_it() {
    let _open = no_walls();
    let (size, turn) = ([20.0, 17.0, 9.0], 20.0);
    for (inside, degrees) in [(0.0, 30.0), (0.0, 157.5), (0.0, 292.5), (0.3, 30.0)] {
        let (sin, cos) = f64::to_radians(turn).sin_cos();
        let [w, h] = [size[0] / 2.0 - inside, size[1] / 2.0 - inside];
        let outer = [[-w, -h], [w, -h], [w, h], [-w, h]].map(|[x, y]| [43.0 + x * cos - y * sin, 31.0 + x * sin + y * cos]);
        let mut round = contour("round", 9, Vec::new());
        if let Task::Contour { depth, .. } = &mut round.task {
            *depth = Some(THICK - 1.0);
        }
        let mut p = held_free(vec![to("t", degrees), facing("f", 1.0)]);
        p.steps.insert(0, round);
        p.design.as_mut().unwrap().regions.push(DesignRegion { outer: outer.to_vec(), ..shape(9, [0.0, 0.0, 1.0, 1.0]) });
        let block = plate(size[0], size[1], size[2]);
        let (p, mut maps) = holding(p, &block, &askew(size, turn, 3.0));
        give(&mut maps, &p, &block, &p.design.as_ref().unwrap().models[0]);
        let t = went(&p, &maps);
        assert!(!side(&t, 2).not_checked);
        assert_eq!(cut_into(&t, "f"), None, "{inside} {degrees}");
        assert_eq!(end_cut(&t, 2).is_some(), inside > 0.0, "{inside} {degrees}: {:?}", end_cut(&t, 2));
    }
}

/// The map of a slant not given, refused, with no room, or kept on another grid than the
/// bar's there: the side is named, in its fact and in the line, and nothing is
/// said as found on it; the other slant, its map at hand, is not named.
#[test]
fn a_slant_whose_map_is_not_at_hand_is_named_and_no_other() {
    let _open = no_walls();
    let steps = || [AT_30.faced(0.3), vec![to("other", 337.5), facing("g", 0.5), to("t0", 0.0)]].concat();
    let (p, own) = AT_30.own(steps());
    let (part, placed) = AT_30.part();
    let wanted = keys(&p, &placed);
    assert_eq!(wanted.len(), 2);
    let laying = Laying::of(&p).unwrap();
    let named = |maps: &Maps, sides: &[usize], line: &str, why: &str| {
        let t = went(&p, maps);
        let turned = &t.models[0].turned;
        assert_eq!(turned.not_checked_on, sides, "{why}");
        assert_eq!(turned.not_said, [line.to_string(), NOT_SAID.to_string()], "{why}");
        for &number in sides {
            let on = side(&t, number);
            assert!(on.not_checked && on.end.is_none() && on.places.is_none() && on.drawn.is_none(), "{why}: {on:?}");
        }
        assert_eq!(cut_into_of(&t, "f"), None, "{why}");
        assert!(t.snapshots[2].against.is_empty(), "{why}");
        assert_eq!(side(&t, 3).not_checked, sides.contains(&3), "{why}");
        assert_eq!(side(&t, 3).end.is_some(), !sides.contains(&3), "{why}");
    };
    const LINE: &str = "What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand";
    assert!(lacking(&own, &p, &placed));
    named(&own, &[2, 3], &format!("{LINE}: side 2, side 3."), "not given");
    let mut refused = own.clone();
    refused.refuse(wanted[0].clone(), "no".into());
    assert!(lacking(&refused, &p, &placed));
    give(&mut refused, &p, &part, &placed);
    assert!(!lacking(&refused, &p, &placed));
    named(&refused, &[2], &format!("{LINE}: side 2."), "refused");
    // With room for the part's own map alone.
    let its_own = own.find(&placed, laying.first(), THICK).unwrap();
    let mut full = Maps::bounded(its_own.bytes());
    full.want_beside([its_own.key().to_string()], wanted.clone());
    full.keep(its_own.clone()).unwrap();
    give(&mut full, &p, &part, &placed);
    assert!(wanted.iter().all(|key| matches!(full.why_none(key), Some(crate::against::Unchecked::NoRoom))));
    named(&full, &[2, 3], &format!("{LINE}: side 2, side 3."), "no room");
    // On the grid of the bar at 0, and begun half a cell aside.
    let there = laying.at(lyings(&p)[0]);
    for grid in [laying.first(), Grid { start: [there.start[0], there.start[1] + there.cell / 2.0], ..there }] {
        let mut other = own.clone();
        let turned = turned_map(&placed.place(&part), lyings(&p)[0].numbers(), [60.04, DEEP, THICK], grid, 20.0, wanted[0].clone());
        other.keep(turned).unwrap();
        give(&mut other, &p, &part, &placed);
        named(&other, &[2], &format!("{LINE}: side 2."), "on another grid");
    }
}

fn cut_into_of(t: &Timeline, id: &str) -> Option<Found> {
    t.steps.iter().find(|went| went.step_id == id).unwrap().against.first().and_then(|a| a.cut_into)
}

/// Faced 6 deep at 30, and then 2 deep a thousandth of a degree beside it,
/// where nothing is left to cut: how the bar stood there is not kept, so that
/// side is named, and the other is not.
#[test]
fn a_slant_nothing_was_cut_from_is_named() {
    let _open = no_walls();
    let steps = vec![to("t", 30.0), facing("f", 6.0), to("beside", 30.001), facing("g", 2.0), to("t0", 0.0)];
    let (p, maps) = AT_30.all(steps);
    assert_eq!(maps.len(), 3);
    let t = went(&p, &maps);
    assert_eq!(t.models[0].turned.not_checked_on, [3]);
    assert!(side(&t, 3).not_checked && side(&t, 3).end.is_none());
    assert!(!side(&t, 2).not_checked && side(&t, 2).end.is_some());
    // Suppressed, its step wants no map and its side is not named.
    let (mut p, _) = AT_30.own(p.steps.clone());
    p.steps[3].suppressed = true;
    let (part, placed) = AT_30.part();
    assert_eq!(keys(&p, &placed).len(), 1);
    let mut maps = maps_of(&p, &[(1, part.clone())]);
    give(&mut maps, &p, &part, &placed);
    assert!(went(&p, &maps).models[0].turned.not_checked_on.is_empty());
}

/// What is said at the quarter angles of a list with a slant is the same with
/// the maps for its slants and without them: the sides, the steps, the end, and
/// the pictures.
#[test]
fn the_quarter_angles_say_the_same_with_the_maps_for_the_slants() {
    let _open = no_walls();
    let steps = [vec![pocket("a", DRAWN, 3.0)], AT_30.faced(0.3), vec![to("t0", 0.0), pocket("b", WIDE, 7.0), to("t90", 90.0), facing("c", 4.0), to("t180", 180.0), facing("d", 1.0)]].concat();
    let (p, all) = AT_30.all(steps);
    let (part, placed) = AT_30.part();
    let mut edges = maps_of(&p, &[(1, part.clone())]);
    give_edges(&mut edges, &p, &part, &placed);
    let (with, without) = (went(&p, &all), went(&p, &edges));
    let quarters = |t: &Timeline| t.models[0].turned.sides.iter().filter(|side| side.face.is_some()).cloned().collect::<Vec<_>>();
    assert_eq!(quarters(&with), quarters(&without));
    assert_eq!(quarters(&with).len(), 4);
    assert!(quarters(&with).iter().skip(1).all(|side| side.end.unwrap().cut_into.is_some()), "{:?}", quarters(&with));
    assert_eq!((&with.models[0].end, &with.models[0].places), (&without.models[0].end, &without.models[0].places));
    assert_eq!((side(&with, 2).not_checked, side(&without, 2).not_checked), (false, true));
    for (at, lying) in lyings(&p).into_iter().enumerate().filter(|(_, lying)| lying.lie().is_some()) {
        assert_eq!((&with.steps[at].against, &with.steps[at].warnings), (&without.steps[at].against, &without.steps[at].warnings), "{at}: {lying:?}");
        assert!(with.snapshots[at + 1] == without.snapshots[at + 1], "{at}: {lying:?}");
    }
}

/// On one cache and one store of maps, a list to 30, to 30.001, to 90 and to
/// 90.001 comes to what each does on its own, twice, and gives the same files.
#[test]
fn lists_to_angles_a_thousandth_apart_serve_each_other_nothing() {
    let _open = no_walls();
    let list = |degrees: f64| AT_30.all(vec![to("t", degrees), facing("f", 8.7), to("t0", 0.0), pocket("p", WIDE, 6.0)]);
    let (part, placed) = AT_30.part();
    let mut maps = Maps::default();
    let angles = [30.0, 30.001, 90.0, 90.001];
    for degrees in angles {
        let p = list(degrees).0;
        let own = maps_of(&p, &[(1, part.clone())]);
        maps.keep(own.find(&placed, Laying::of(&p).unwrap().first(), THICK).unwrap().clone()).unwrap();
        give(&mut maps, &p, &part, &placed);
    }
    let mut cache = Cache::default();
    let each = angles.map(|degrees| {
        let (p, own) = list(degrees);
        let alone = went(&p, &own);
        (degrees, p, alone)
    });
    for _ in 0..2 {
        for (degrees, p, alone) in &each {
            let on_one = timeline_with(p, &mut cache, Some(&maps)).unwrap();
            assert_eq!(serde_json::to_string(&on_one.models).unwrap(), serde_json::to_string(&alone.models).unwrap(), "{degrees}");
            assert!(on_one.snapshots == alone.snapshots, "{degrees}");
            assert!(alone.models[0].turned.not_checked_on.is_empty(), "{degrees}");
            assert_eq!(on_one.steps.iter().map(|went| &went.against).collect::<Vec<_>>(), alone.steps.iter().map(|went| &went.against).collect::<Vec<_>>());
            let files = |t: &Timeline| t.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect::<Vec<_>>();
            assert_eq!(files(&on_one), files(&alone));
        }
    }
    assert_eq!(lyings(&list(90.001).0)[0], Lying::at(Angle::of(90.001).unwrap()));
}
