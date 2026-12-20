//! A part's shapes in the project as the material lies after a turn
//! (`Design::laid_mirror`): a place on a ring, a stretch of it and a stretch
//! an edge runs along, tabs put by hand and stretches kept free of tabs,
//! each where that place of the part is in the material.
//!
//! The known answers: the part's own geometry (the plate's rim is a circle
//! 30 across about its centre, its hole 8 across), and the list with no
//! turn, the part placed so that, turned, it lies as it lies there, its
//! shapes seen from the face then up (`super::asked`). The shapes of the
//! face first up again, after two turns over, are of the first lie, as a
//! drawn shape is: their places are where the turns take the same places
//! before them.

use super::asked::{listed, outline, plain, plate, sized, upright, T};
use super::Size;
use crate::build::{build_given, Built, Part};
use crate::features::Found;
use crate::geom::{distance, Point};
use crate::project::{Along, Design, PlacedModel, Project, Side, Step, TabAt, TabFree, TabsBy, Task};
use crate::turn::place::placed_as_lying;
use crate::turn::tests::tabs::{kept_off, lifts};
use crate::turn::{Axis, Face, Lie, Turn};

/// The turns tried.
const TURNS: [&[Axis]; 3] = [&[Axis::Y], &[Axis::X], &[Axis::X, Axis::Y]];

fn lie_of(over: &[Axis]) -> Lie {
    over.iter().fold(Lie::FIRST, |lie, &about| lie.turned(Turn::over(about)))
}

/// The plate standing on the bottom, placed as [`upright`] places it.
fn seen() -> PlacedModel {
    PlacedModel { lift: 0.0, ..upright(&plate(false, 8.0).0) }
}

/// The list with no turn, the part as [`seen`], its shapes seen from the
/// face first up; and the list turned over `over`, the part placed so that,
/// turned, it lies so, its shapes seen from the face then up; each with the
/// steps `steps` makes. With the turned list's part as it first lay.
fn both(size: Size, over: &[Axis], steps: &dyn Fn(&[Found]) -> Vec<Step>) -> (Project, Project, PlacedModel) {
    let [w, h] = sized(size);
    let lie = lie_of(over);
    let part = plate(false, 8.0);
    let under = placed_as_lying(&seen(), lie, [w, h, T]).unwrap();
    let (p, _, _) = listed(size, &part, &seen(), Face::Top, &[], steps);
    let (q, _, _) = listed(size, &part, &under, lie.up(), over, steps);
    (p, q, under)
}

/// The plate's centre seen from above in the list with no turn `p`: the
/// middle of its rim, a circle of 64 points.
fn centre(p: &Project) -> Point {
    let design = p.design.as_ref().unwrap();
    let rim = design.regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.kind == crate::project::FeatureKind::Outline)).unwrap();
    let ring = &design.placed_regions(&[rim.id])[0].outer;
    let n = ring.len() as f64;
    [ring.iter().map(|q| q[0]).sum::<f64>() / n, ring.iter().map(|q| q[1]).sum::<f64>() / n]
}

/// Of a ring of `n` points, place `at` on it as a ring kept turned round
/// counts it ([`crate::turn::shapes::turned_round`]).
fn back(n: usize, at: f64) -> f64 {
    crate::turn::shapes::turned_round(n, at, at).0
}

/// How many points ring `ring` of shape `id` keeps, as [`TabAt`] counts.
fn ring_len(design: &Design, id: u32, ring: u32) -> usize {
    let r = design.regions.iter().find(|r| r.id == id).unwrap();
    if ring == 0 { r.outer.len() } else { r.holes[ring as usize - 1].len() }
}

/// The place on the outer ring of shape `id` of `design`, as [`TabAt`]
/// counts it, of the point `q` of the stock that lies on it.
fn place_of(design: &Design, id: u32, q: Point) -> f64 {
    let ring = &design.placed_regions(&[id])[0].outer;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let long = distance(a, b);
        let t = ((q[0] - a[0]) * (b[0] - a[0]) + (q[1] - a[1]) * (b[1] - a[1])) / (long * long);
        if (-1e-9..=1.0 + 1e-9).contains(&t) && crate::geom::point_segment_distance(q, a, b) < 1e-7 {
            return (i as f64 + t.clamp(0.0, 1.0)).rem_euclid(n as f64);
        }
    }
    panic!("{q:?} is on no edge of shape {id}");
}

/// How many points the outer ring of shape `id` of `p` keeps.
fn points(p: &Project, id: u32) -> usize {
    p.design.as_ref().unwrap().regions.iter().find(|r| r.id == id).unwrap().outer.len()
}

/// Two lines are one, point for point, read either way.
fn one_line(a: &[Point], b: &[Point]) -> bool {
    let along = |b: &mut dyn Iterator<Item = &Point>| a.len() == b.size_hint().0 && a.iter().zip(b).all(|(x, y)| distance(*x, *y) < 1e-9);
    along(&mut b.iter()) || along(&mut b.iter().rev())
}

/// A place on a ring of a part's shape, a stretch of it, in the project as
/// it lies after a turn, is where that place of the part lies in the
/// material: on the rim, 15 from the plate's centre as it lies, or on the
/// hole, 4 from it; the place the shape keeps, as the material first lay,
/// where the turns take it; and seen from the face first underneath, the
/// place the list with no turn gives on the part as that side sees it,
/// counted the other way round the ring, as a ring kept turned round is
/// (about Y, as the shapes of that face are found).
/// If this fails, a tab
/// put by hand, a stretch kept free of tabs or a bevel along part of a rim
/// after a turn is cut elsewhere on the part, or off it.
#[test]
fn places_on_a_parts_rings_lie_where_the_part_does() {
    let none = |_: &[Found]| Vec::new();
    for size in [Size::Whole, Size::Off] {
        let [w, h] = sized(size);
        for over in TURNS {
            let lie = lie_of(over);
            let (p, q, _) = both(size, over, &none);
            let lying = crate::turn::as_it_lies(&q, q.steps.len() - 1);
            let (here, known): (&Design, &Design) = (lying.design.as_ref().unwrap(), p.design.as_ref().unwrap());
            let first = q.design.as_ref().unwrap();
            assert_eq!(here.laid_mirror, lie.mirrors_plan(), "{over:?}");
            let middle = centre(&p);
            let ids: Vec<u32> = here.regions.iter().map(|r| r.id).collect();
            for &id in &ids {
                let rings = here.regions.iter().find(|r| r.id == id).unwrap().holes.len() as u32 + 1;
                for ring in 0..rings {
                    for at in [0.0, 0.25, 7.5, 40.3] {
                        let Some(got) = here.placed_point(id, ring, at) else { continue };
                        let case = format!("{size:?} {over:?} shape {id} ring {ring} at {at}");
                        // On the part as it lies: a circle of 15, or of 4.
                        let r = distance(got, middle);
                        assert!((r - 15.0).abs() < 0.03 || (r - 4.0).abs() < 0.03, "{case}: {got:?} is {r} from the centre");
                        let want = lie.plan_point(first.placed_point(id, ring, at).unwrap(), w, h);
                        assert!(distance(got, want) < 1e-9, "{case}: {got:?} against {want:?}");
                        // Found as one turn over about Y lays the material.
                        if over == [Axis::Y] {
                            let n = ring_len(here, id, ring);
                            let seen = known.placed_point(id, ring, back(n, at)).unwrap();
                            assert!(distance(got, seen) < 1e-9, "{case}: {got:?} against {seen:?}");
                        }
                    }
                    let got = here.placed_stretch(id, ring, 3.5, 20.25).unwrap();
                    let want: Vec<Point> = first.placed_stretch(id, ring, 3.5, 20.25).unwrap().iter().map(|&q| lie.plan_point(q, w, h)).collect();
                    assert!(one_line(&got, &want), "{size:?} {over:?} {id}");
                    if over == [Axis::Y] {
                        let n = ring_len(here, id, ring);
                        let (from, to) = crate::turn::shapes::turned_round(n, 3.5, 20.25);
                        assert!(one_line(&got, &known.placed_stretch(id, ring, from, to).unwrap()), "{size:?} {over:?} {id}");
                    }
                }
            }
        }
    }
}

/// A contour round the outline, tied to the part, with tabs put by hand
/// at two places of its rim, or laid by spacing with a stretch of the rim
/// kept free.
fn contours(found: &[Found]) -> Vec<Step> {
    let id = outline(found);
    let ring = |name: &str, by: TabsBy| {
        let mut c = super::super::tied_pocket_contour::tied_contour(name, vec![id], true);
        if let Task::Contour { tabs_by, tabs_at, tabs_free, .. } = &mut c.task {
            *tabs_by = by;
            match by {
                TabsBy::Hand => *tabs_at = vec![TabAt { shape: id, ring: 0, at: 5.5 }, TabAt { shape: id, ring: 0, at: 40.25 }],
                TabsBy::Spacing => *tabs_free = vec![TabFree { shape: id, ring: 0, from: 10.0, to: 30.0 }],
            }
        }
        c
    };
    vec![ring("by-hand", TabsBy::Hand), ring("kept-free", TabsBy::Spacing)]
}

/// The tabs of `after` stand where those of `known` stand, each place taken
/// by `to`: where the tool lifts over them, as long and as high, and the
/// tabs the file says, put by hand or not as they were.
fn same_places(known: &Built, after: &Built, to: &dyn Fn(Point) -> Point) -> Result<(), String> {
    let (was, now) = (lifts(known), lifts(after));
    if was.len() != now.len() {
        return Err(format!("{} tabs lifted over against {}", now.len(), was.len()));
    }
    for lift in &was {
        let q = to(lift.middle);
        if !now.iter().any(|l| distance(l.middle, q) < 0.02 && (l.long - lift.long).abs() < 0.02 && (l.top - lift.top).abs() < 1e-6) {
            return Err(format!("no tab lifted over at {q:?}: {:?}", now.iter().map(|l| l.middle).collect::<Vec<_>>()));
        }
    }
    if known.tabs.len() != after.tabs.len() {
        return Err(format!("{} tabs said against {}", after.tabs.len(), known.tabs.len()));
    }
    for tab in &known.tabs {
        let q = to(tab.at);
        if !after.tabs.iter().any(|t| distance(t.at, q) < 0.02 && t.placed == tab.placed) {
            return Err(format!("no tab said at {q:?}"));
        }
    }
    Ok(())
}

fn built(p: &Project, id: &str) -> Built {
    build_given(p, id, Part::Pocket, None, None, &crate::parts::Parts::none()).unwrap_or_else(|e| panic!("{id}: {e:?}"))
}

/// Tabs put by hand on a contour of a part's outline after a turn stand at
/// the places of the part they were put at: seen from the face first
/// underneath, where the list with no turn puts them at those places of the
/// part as that side sees it; after two turns over, where the turns take
/// them from before the turns. So do tabs laid by
/// spacing with a stretch kept free: none in that stretch. If this fails, a
/// tab put on the part is cut away after a turn, or one stands where the
/// user kept the rim free.
#[test]
fn tabs_put_on_a_parts_rim_after_a_turn_stand_where_they_were_put() {
    for size in [Size::Whole, Size::Off] {
        let [w, h] = sized(size);
        for over in TURNS {
            let lie = lie_of(over);
            let (mut p, q, _) = both(size, over, &contours);
            // Seen from the face first underneath, the same places of the
            // part as the list with no turn counts them on its ring.
            if lie.up() == Face::Bottom {
                let lying = crate::turn::as_it_lies(&q, q.steps.len() - 1);
                let here = lying.design.as_ref().unwrap();
                let seen = p.design.clone().unwrap();
                let place = |id: u32, at: f64| place_of(&seen, id, here.placed_point(id, 0, at).unwrap());
                for step in &mut p.steps {
                    let id = step.region_ids[0];
                    if let Task::Contour { tabs_at, tabs_free, .. } = &mut step.task {
                        tabs_at.iter_mut().for_each(|t| t.at = place(id, t.at));
                        for free in tabs_free.iter_mut() {
                            let (from, to) = (place(id, free.from), place(id, free.to));
                            let n = points(&q, id) as f64;
                            // Counted the same way round, or the other.
                            let ahead = (place(id, free.from + 1.0) - from).rem_euclid(n) < n / 2.0;
                            (free.from, free.to) = if ahead { (from, to) } else { (to, from) };
                        }
                    }
                }
            }
            for id in ["by-hand", "kept-free"] {
                let case = format!("{size:?} {over:?} {id}");
                let after = built(&q, id);
                assert!(lifts(&after).len() >= 2, "{case}: {} tabs", lifts(&after).len());
                if let Err(why) = kept_off(&after) {
                    panic!("{case}: {why}");
                }
                let same = |x: Point| x;
                let moved = |x: Point| lie.plan_point(x, w, h);
                let (known, to): (Built, &dyn Fn(Point) -> Point) = if lie.up() == Face::Bottom {
                    (built(&p, id), &same)
                } else {
                    let mut before = q.clone();
                    before.steps.retain(|s| !matches!(s.task, Task::Turn(_)));
                    (built(&before, id), &moved)
                };
                if let Err(why) = same_places(&known, &after, to) {
                    panic!("{case}: {why}");
                }
                assert_eq!(after.warnings, known.warnings, "{case}");
            }
        }
    }
}

/// The chamfer of the plain rim, 1 wide, as a bevel along a stretch of it
/// only, from place `from` to place `to` of the rim as the list with no
/// turn keeps it.
fn along_the_rim(from: f64, to: f64) -> impl Fn(&[Found]) -> Vec<Step> {
    let _ = (from, to);
    move |found: &[Found]| vec![super::asked::chamfered("along", plain(found, Side::Outside), 1.0)]
}

/// The places the cutting moves of a file reach, seen from above, at their
/// deepest.
fn deepest(built: &Built) -> Vec<Point> {
    let cuts: Vec<_> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
    let low = cuts.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    cuts.iter().filter(|s| (s.to[2] - low).abs() < 1e-6).map(|s| [s.to[0], s.to[1]]).collect()
}

/// A bevel along part of a part's rim after a turn about Y, about X, and
/// about X then Y, is cut along that stretch of the part where it lies:
/// every deepest move of the chamfer within the bevel's reach of the rim's
/// stretch as the part lies, the stretch from where the list with no turn
/// has it; and as long as there. If this fails, a bevel along part of a rim
/// after a turn is cut on the other side of the part.
#[test]
fn a_bevel_along_part_of_a_rim_after_a_turn_is_cut_along_that_stretch() {
    let (from, to) = (4.0, 20.0);
    for over in TURNS {
        let size = Size::Off;
        let [w, h] = sized(size);
        let lie = lie_of(over);
        let steps = along_the_rim(from, to);
        let (mut p, mut q, _) = both(size, over, &steps);
        let rim = |p: &Project| p.steps.iter().find(|s| s.id == "along").unwrap().region_ids[0];
        let (a, b) = (rim(&p), rim(&q));
        // The stretch on the rim as each list keeps it: a ring kept turned
        // round counts its places the other way.
        let kept = if lie.up() == Face::Bottom { crate::turn::shapes::turned_round(points(&q, b), from, to) } else { (from, to) };
        let set = |p: &mut Project, id: u32, (from, to): (f64, f64)| {
            let edge = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap().feature.as_mut().unwrap().edge.as_mut().unwrap();
            edge.along = Some(Along { from, to });
        };
        set(&mut p, a, (from, to));
        set(&mut q, b, kept);
        let lying = crate::turn::as_it_lies(&q, q.steps.len() - 1);
        let stretch = lying.design.as_ref().unwrap().placed_along(b).unwrap();
        let want: Vec<Point> = if lie.up() == Face::Bottom {
            p.design.as_ref().unwrap().placed_along(a).unwrap()
        } else {
            q.design.as_ref().unwrap().placed_along(b).unwrap().iter().map(|&x| lie.plan_point(x, w, h)).collect()
        };
        assert!(one_line(&stretch, &want), "{over:?}: {stretch:?} against {want:?}");
        let middle = centre(&p);
        assert!(stretch.iter().all(|x| (distance(*x, middle) - 15.0).abs() < 0.03), "{over:?}: off the rim");
        let after = built(&q, "along");
        let reach = |x: Point| stretch.windows(2).map(|s| crate::geom::point_segment_distance(x, s[0], s[1])).fold(f64::INFINITY, f64::min);
        let far = deepest(&after).into_iter().map(reach).fold(0.0, f64::max);
        assert!(far < 3.5, "{over:?}: a deepest move {far} from the stretch");
        let length = |b: &Built| b.stats.cutting_length;
        let known = if lie.up() == Face::Bottom { built(&p, "along") } else {
            let mut before = q.clone();
            before.steps.retain(|s| !matches!(s.task, Task::Turn(_)));
            built(&before, "along")
        };
        assert!((length(&after) - length(&known)).abs() < 0.05, "{over:?}: {} against {}", length(&after), length(&known));
    }
}
