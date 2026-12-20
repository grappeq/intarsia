//! Tabs laid by spacing after a turn stand at the places of the material
//! where the same step lays them as the material first lay: read from the
//! G-code, where the tool lifts over them, with the cut climbing as before
//! and coming in off them.

use super::builds::turnings;
use super::*;
use crate::build::{build, Built, Part};
use crate::gcode::Segment;
use crate::geom::{distance, point_segment_distance, Point};
use crate::project::{DesignRegion, Setup, Side, TabFree, TabsBy};
use crate::timeline::{timeline_with, Cache, Timeline};

/// How far apart two places of two files may be and still be one, mm: the
/// files' thousandths, and the points of arcs a turned outline is offset
/// with falling elsewhere.
const ONE_PLACE: f64 = 0.02;

/// The test board, 60 by 40 and 6 thick, with its rectangle 0, its L 1 and
/// a pentagon 2 of no symmetry above the rectangle: with `steps`.
fn plate(steps: Vec<crate::project::Step>) -> Project {
    let mut p = board(steps);
    let design = p.design.as_mut().unwrap();
    design.regions.push(DesignRegion {
        id: 2,
        outer: vec![[9.0, 30.0], [30.0, 29.5], [27.0, 37.0], [16.0, 38.0], [7.0, 35.0]],
        ..design.regions[0].clone()
    });
    p
}

/// A contour right through the stock on `regions`, on `side`, with tabs
/// laid by spacing.
fn spaced(id: &str, regions: Vec<u32>, side: Side) -> crate::project::Step {
    let mut c = contour(id, regions[0], Vec::new());
    c.region_ids = regions;
    if let Task::Contour { tabs, tabs_by, side: on, depth, .. } = &mut c.task {
        (*tabs, *tabs_by, *on, *depth) = (true, TabsBy::Spacing, side, None);
    }
    c
}

/// A stretch the tool lifts over a tab on its deepest laps, read from a
/// file's moves: the tool's centre line over it, its middle, how long it is
/// and how high the tool goes over it.
#[derive(Debug, Clone)]
pub(crate) struct Lift {
    line: Vec<Point>,
    pub(crate) middle: Point,
    pub(crate) long: f64,
    pub(crate) top: f64,
}

fn length(line: &[Point]) -> f64 {
    line.windows(2).map(|w| distance(w[0], w[1])).sum()
}

/// The point `along` mm along a line.
fn along(line: &[Point], along: f64) -> Point {
    let mut left = along;
    for w in line.windows(2) {
        let d = distance(w[0], w[1]);
        if d >= left && d > 0.0 {
            let t = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        left -= d;
    }
    *line.last().unwrap()
}

fn xy(p: [f64; 3]) -> Point {
    [p[0], p[1]]
}

fn cutting(built: &Built) -> Vec<&Segment> {
    built.interpreted.segments.iter().filter(|s| !s.rapid).collect()
}

/// Every stretch the tool lifts over from its deepest: straight up from
/// there, along at one height, straight down to there again. Each lap over
/// the same tab is one.
pub(crate) fn lifts(built: &Built) -> Vec<Lift> {
    let cuts = cutting(built);
    let deepest = cuts.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    let upright = |s: &Segment| distance(xy(s.from), xy(s.to)) < 1e-9;
    let mut out: Vec<Lift> = Vec::new();
    let mut k = 0;
    while k < cuts.len() {
        let s = cuts[k];
        if !(upright(s) && (s.from[2] - deepest).abs() < 1e-6 && s.to[2] > deepest + 1e-6) {
            k += 1;
            continue;
        }
        let top = s.to[2];
        let mut line = vec![xy(s.to)];
        let mut m = k + 1;
        while m < cuts.len() && (cuts[m].from[2] - top).abs() < 1e-6 && (cuts[m].to[2] - top).abs() < 1e-6 {
            line.push(xy(cuts[m].to));
            m += 1;
        }
        let down = cuts.get(m).is_some_and(|d| upright(d) && (d.to[2] - deepest).abs() < 1e-6);
        if down && line.len() >= 2 {
            let long = length(&line);
            let middle = along(&line, long / 2.0);
            if !out.iter().any(|l| distance(l.middle, middle) < ONE_PLACE) {
                out.push(Lift { line, middle, long, top });
            }
        }
        k = m;
    }
    out
}

/// The area the deepest laps go round, with its sign: which way round they
/// run. Their moves at the deepest and over the tabs are each lap whole.
pub(crate) fn climb(built: &Built) -> f64 {
    let cuts = cutting(built);
    let deepest = cuts.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    let cross = |a: Point, b: Point| a[0] * b[1] - b[0] * a[1];
    let at_the_bottom: f64 = cuts
        .iter()
        .filter(|s| (s.from[2] - deepest).abs() < 1e-6 && (s.to[2] - deepest).abs() < 1e-6)
        .map(|s| cross(xy(s.from), xy(s.to)))
        .sum();
    let over: f64 = lifts(built).iter().flat_map(|l| l.line.windows(2).map(|w| cross(w[0], w[1])).collect::<Vec<_>>()).sum();
    (at_the_bottom + over) / 2.0
}

/// The tabs of `after` stand where those of `before` stand, each place of
/// a lift taken by `lifted` and of a tab as it sits on the stock by
/// `stock`: as many, as long, as high, none put by hand.
pub(crate) fn same_tabs(before: &Built, after: &Built, lifted: impl Fn(Point) -> Point, stock: impl Fn(Point) -> Point) -> Result<(), String> {
    let (was, now) = (lifts(before), lifts(after));
    if was.is_empty() || was.len() != now.len() {
        return Err(format!("{} tabs lifted over against {}", now.len(), was.len()));
    }
    for lift in &was {
        let q = lifted(lift.middle);
        let found = now.iter().find(|l| distance(l.middle, q) < ONE_PLACE);
        match found {
            Some(l) if (l.long - lift.long).abs() < ONE_PLACE && (l.top - lift.top).abs() < 1e-6 => {}
            Some(l) => return Err(format!("the tab at {q:?} is {} mm long at Z{} against {} at Z{}", l.long, l.top, lift.long, lift.top)),
            None => {
                let at: Vec<Point> = now.iter().map(|l| l.middle).collect();
                return Err(format!("no tab at {q:?}: {at:?}"));
            }
        }
    }
    if before.tabs.len() != after.tabs.len() || before.tabs.len() != was.len() {
        return Err(format!("{} tabs said against {}", after.tabs.len(), before.tabs.len()));
    }
    for tab in &before.tabs {
        let q = stock(tab.at);
        if !after.tabs.iter().any(|t| distance(t.at, q) < ONE_PLACE && !t.placed) {
            return Err(format!("no tab said at {q:?}"));
        }
    }
    Ok(())
}

/// Nothing is cut below the tops of the tabs within a tab, the ends where
/// the tool comes down beside it aside: the tool comes in off the tabs, and
/// each stands whole.
pub(crate) fn kept_off(built: &Built) -> Result<(), String> {
    let lifts = lifts(built);
    for s in cutting(built) {
        let n = (distance(xy(s.from), xy(s.to)) / 0.1).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let p = [s.from[0] + (s.to[0] - s.from[0]) * t, s.from[1] + (s.to[1] - s.from[1]) * t];
            let z = s.from[2] + (s.to[2] - s.from[2]) * t;
            for lift in lifts.iter().filter(|l| z < l.top - 1e-6) {
                let inside: Vec<Point> = (0..=20).map(|j| along(&lift.line, 0.05 + (lift.long - 0.1) * j as f64 / 20.0)).collect();
                let off = inside.windows(2).map(|w| point_segment_distance(p, w[0], w[1])).fold(f64::INFINITY, f64::min);
                if off < 0.01 {
                    return Err(format!("cut down to Z{z} at {p:?}, on the tab at {:?}", lift.middle));
                }
            }
        }
    }
    Ok(())
}

/// The contours tried: outside the rectangle, the L and the pentagon at
/// once; inside the L; inside the pentagon; outside the rectangle with a
/// stretch of its lower side kept free of tabs.
fn cases() -> Vec<(&'static str, crate::project::Step)> {
    let mut free = spaced("free", vec![0], Side::Outside);
    if let Task::Contour { tabs_free, .. } = &mut free.task {
        tabs_free.push(TabFree { shape: 0, ring: 0, from: 0.1, to: 0.7 });
    }
    vec![
        ("outside", spaced("outside", vec![0, 1, 2], Side::Outside)),
        ("inside the L", spaced("inside", vec![1], Side::Inside)),
        ("inside the pentagon", spaced("inside", vec![2], Side::Inside)),
        ("kept free", free),
    ]
}

/// After a turn about Y, about X, and about X then Y, each tab stands at
/// the material's place of the tab before the turn, as long and as thick,
/// as many: outside and inside contours, on several shapes, with a stretch
/// kept free. The cut climbs as before and comes in off the tabs; built
/// twice, the file is the same; before a turn, the file is the one without
/// it.
#[test]
fn tabs_by_spacing_after_a_turn_stand_where_they_stood_as_the_material_first_lay() {
    for (name, cut) in cases() {
        let id = cut.id.clone();
        let before = build(&plate(vec![cut.clone()]), &id, Part::Pocket).unwrap();
        assert!(lifts(&before).len() >= 2, "{name}: {:?}", lifts(&before));
        let ahead = build(&plate(vec![cut.clone(), turn("later", Axis::Y)]), &id, Part::Pocket).unwrap();
        assert_eq!(without_side_one(&ahead.gcode), before.gcode, "{name}");
        assert_eq!(ahead.file_name, before.file_name.replace("-01-", "-01-side-1-"), "{name}");
        for (turns, flips) in turnings() {
            let mut steps = turns.clone();
            steps.push(cut.clone());
            let p = plate(steps);
            let after = build(&p, &id, Part::Pocket).unwrap();
            let lie = lies(&p)[p.steps.len() - 1];
            let to = |q: Point| lie.plan_point(q, 60.0, 40.0);
            if let Err(why) = same_tabs(&before, &after, to, to) {
                panic!("{name} {flips:?}: {why}");
            }
            if let Err(why) = kept_off(&after) {
                panic!("{name} {flips:?}: {why}");
            }
            let (was, now) = (climb(&before), climb(&after));
            assert!(was.abs() > 1.0 && was.signum() == now.signum(), "{name} {flips:?}: {was} {now}");
            assert_eq!(build(&p, &id, Part::Pocket).unwrap().gcode, after.gcode, "{name} {flips:?}");
            assert_eq!(after.warnings, before.warnings, "{name} {flips:?}");
            assert_eq!(after.notes, before.notes, "{name} {flips:?}");
        }
    }
}

/// The tabs that hold a flat inlay's inserts on their board, laid by
/// spacing, stand after a turn where they stand on the inserts as the
/// material first lay: the board as a whole turned as the material is, its
/// inserts cut the way up they were or mirrored to go in face down.
#[test]
fn tabs_by_spacing_on_inserts_after_a_turn_stand_where_they_stood() {
    for (name, mut p) in [("loose", crate::build::tests::project()), ("face down", crate::build::tests::short_and_long())] {
        if let Task::Flat { tabs, tabs_by, .. } = &mut p.steps[0].task {
            (*tabs, *tabs_by) = (true, TabsBy::Spacing);
        }
        let before = build(&p, "j", Part::Plug).unwrap();
        for (turns, flips) in turnings() {
            let mut q = p.clone();
            q.steps.splice(0..0, turns);
            let after = build(&q, "j", Part::Plug).unwrap();
            let lie = lies(&q)[q.steps.len() - 1];
            let (bw, bh) = (before.stock.width, before.stock.height);
            assert_eq!((after.stock.width, after.stock.height), (bw, bh), "{name} {flips:?}");
            let on_board = |at: Point| lie.plan_point(at, bw, bh);
            let on_stock = |at: Point| lie.plan_point(at, 60.0, 40.0);
            if let Err(why) = same_tabs(&before, &after, on_board, on_stock) {
                panic!("{name} {flips:?}: {why}");
            }
            if let Err(why) = kept_off(&after) {
                panic!("{name} {flips:?}: {why}");
            }
            assert!(!after.warnings.iter().any(|w| w.contains("spaced anew")), "{name} {flips:?}: {:?}", after.warnings);
        }
    }
}

fn side_two(t: &Timeline) -> &Built {
    t.files.iter().filter_map(|f| f.built.as_ref()).find(|b| b.file_name.contains("side-2")).unwrap()
}

fn files_of(t: &Timeline) -> Vec<Option<(String, String)>> {
    t.files.iter().map(|f| f.built.as_ref().map(|b| (b.file_name.clone(), b.gcode.clone()))).collect()
}

/// The spacing of a contour's tabs changed, with the cache warm from the
/// list as it was: the file after the turn has the tabs where the step lays
/// them as the material first lay with the spacing as it is now, as the
/// list gives it taken through anew; and so back again.
#[test]
fn tabs_by_spacing_moved_as_the_material_first_lay_move_after_the_turn_with_a_warm_cache() {
    let cut = spaced("c", vec![0, 1, 2], Side::Outside);
    let base = plate(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), cut.clone()]);
    let mut moved = base.clone();
    moved.steps[2].setup = Some(Setup { tab_spacing: 20.0, ..base.setup.clone() });
    let mut cache = Cache::default();
    let was = timeline_with(&base, &mut cache, None).unwrap();
    let warm = timeline_with(&moved, &mut cache, None).unwrap();
    let anew = timeline_with(&moved, &mut Cache::default(), None).unwrap();
    assert_eq!(files_of(&warm), files_of(&anew));
    assert_eq!(warm.steps, anew.steps);
    assert_ne!(side_two(&warm).gcode, side_two(&was).gcode);
    let lie = lies(&moved)[2];
    let to = |q: Point| lie.plan_point(q, 60.0, 40.0);
    let first = |p: &Project| build(&plate(vec![p.steps[2].clone()]), "c", Part::Pocket).unwrap();
    let (first_was, first_now) = (first(&base), first(&moved));
    assert!(lifts(&first_now).len() > lifts(&first_was).len());
    for (t, first) in [(&was, &first_was), (&warm, &first_now)] {
        let lifted = lifts(side_two(t));
        assert_eq!(lifted.len(), lifts(first).len());
        for lift in lifts(first) {
            let q = to(lift.middle);
            assert!(lifted.iter().any(|l| distance(l.middle, q) < ONE_PLACE), "no tab at {q:?}");
        }
    }
    let back = timeline_with(&base, &mut cache, None).unwrap();
    assert_eq!(files_of(&back), files_of(&was));
}

/// The tabs as the material first lay are worked out from the step alone:
/// where its tool's cutting edges are shorter than the cut, which the stock
/// as it stands after the turn may allow, they are the same. Before a turn,
/// with tabs put by hand, for a part that has none and with no tabs, none
/// are worked out, and nothing is built a second time.
#[test]
fn tabs_as_the_material_first_lay_are_worked_out_only_after_a_turn_with_tabs_by_spacing() {
    use crate::turn::tabs::{as_first_laid, FirstLaid};
    let cut = spaced("c", vec![0, 1, 2], Side::Outside);
    let p = plate(vec![turn("t", Axis::X), cut.clone()]);
    let FirstLaid::Laid(laid) = as_first_laid(&p, 1, Part::Pocket) else {
        panic!("laid as the material first lay");
    };
    assert_eq!(laid.len(), 3);
    let mut short = p.clone();
    short.tools[0].flute_length = Some(2.0);
    assert!(build(&short, "c", Part::Pocket).is_err(), "too short to build on its own");
    assert_eq!(as_first_laid(&short, 1, Part::Pocket), FirstLaid::Laid(laid));
    assert_eq!(as_first_laid(&plate(vec![cut.clone(), turn("t", Axis::X)]), 0, Part::Pocket), FirstLaid::Not);
    assert_eq!(as_first_laid(&p, 1, Part::Plug), FirstLaid::Not);
    let mut by_hand = p.clone();
    if let Task::Contour { tabs_by, .. } = &mut by_hand.steps[1].task {
        *tabs_by = TabsBy::Hand;
    }
    assert_eq!(as_first_laid(&by_hand, 1, Part::Pocket), FirstLaid::Not);
    let mut none = p.clone();
    if let Task::Contour { tabs, .. } = &mut none.steps[1].task {
        *tabs = false;
    }
    assert_eq!(as_first_laid(&none, 1, Part::Pocket), FirstLaid::Not);
}

/// Where the step cannot be built as the material first lay, it lays its
/// tabs by spacing anew as the material lies, at other places of the
/// material, and its file says so among its warnings; where it can, or has
/// nothing to lay as the material first lay, nothing is said.
#[test]
fn tabs_that_cannot_be_laid_as_the_material_first_lay_are_said_to_be_spaced_anew() {
    use crate::turn::tabs::{as_first_laid, FirstLaid, SPACED_ANEW};
    let cut = spaced("c", vec![0, 1, 2], Side::Outside);
    let p = plate(vec![turn("t", Axis::Y), cut.clone()]);
    let built = build(&p, "c", Part::Pocket).unwrap();
    assert!(!built.warnings.iter().any(|w| w == SPACED_ANEW), "{:?}", built.warnings);
    // A step whose build as the material first lay fails: its tool is not
    // in the list, so the step's own build fails too, and the warning is
    // seen on another file.
    let mut lost = p.clone();
    if let Task::Contour { tool_id, .. } = &mut lost.steps[1].task {
        *tool_id = Some("t-gone".into());
    }
    let failed = as_first_laid(&lost, 1, Part::Pocket);
    assert_eq!(failed, FirstLaid::Failed);
    assert_eq!(failed.tabs(), None);
    let said = failed.said(built.clone(), &[]);
    assert_eq!(said.warnings.last().map(String::as_str), Some(SPACED_ANEW));
    assert_eq!(said.warnings.len(), built.warnings.len() + 1);
    assert!(SPACED_ANEW.contains("material") && !SPACED_ANEW.contains("wood"));
    assert_eq!(FirstLaid::Not.said(built.clone(), &[]).warnings, built.warnings);
}

/// After a turn, a ring of the step as the material lies that was laid
/// from none of the rings as it first lay has its tabs spaced anew, and the
/// file says some of them are; so it does where a ring as it first lay
/// with tabs was laid on no ring, and where none was laid as it first lay
/// but tabs are laid now. Where every ring was found, nothing is said: the
/// step built after the turn about Y, X and both says neither warning.
#[test]
fn tabs_of_rings_not_found_as_the_material_first_lay_are_said_to_be_spaced_anew() {
    use crate::build::laid_tabs;
    use crate::turn::tabs::{as_first_laid, FirstLaid, SPACED_ANEW, SPACED_SOME};
    let cut = spaced("c", vec![0, 1, 2], Side::Outside);
    for (turns, flips) in turnings() {
        let mut steps = turns.clone();
        steps.push(cut.clone());
        let p = plate(steps);
        let at = p.steps.len() - 1;
        let built = build(&p, "c", Part::Pocket).unwrap();
        let spoken = |b: &Built| b.warnings.iter().filter(|w| *w == SPACED_ANEW || *w == SPACED_SOME).count();
        assert_eq!(spoken(&built), 0, "{flips:?}: {:?}", built.warnings);
        let FirstLaid::Laid(given) = as_first_laid(&p, at, Part::Pocket) else {
            panic!("{flips:?}: laid as the material first lay");
        };
        assert_eq!(given.len(), 3, "{flips:?}");
        // The step as it lies, built with nothing given: its rings are laid
        // from none.
        let anew = laid_tabs(&as_it_lies(&p, at), "c", Part::Pocket).unwrap();
        assert!(anew.iter().all(|ring| ring.has_tabs() && ring.laid_from().is_none()), "{flips:?}");
        for (first, now) in [(given.clone(), anew.clone()), (Vec::new(), anew.clone()), (given.clone(), Vec::new())] {
            let said = FirstLaid::Laid(first).said(built.clone(), &now);
            assert_eq!(said.warnings.last().map(String::as_str), Some(SPACED_SOME), "{flips:?}");
            assert_eq!(said.warnings.len(), built.warnings.len() + 1, "{flips:?}");
        }
        // Nothing laid either way says nothing.
        assert_eq!(FirstLaid::Laid(Vec::new()).said(built.clone(), &[]).warnings, built.warnings);
    }
    assert!(SPACED_SOME.contains("material") && !SPACED_SOME.contains("wood"));
    assert!(SPACED_SOME.starts_with("Some of its tabs are spaced anew"));
}
