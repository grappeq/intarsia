//! The order passes are cut in, and the way from each to the next.

use crate::finish::passes::{Along, Kind, Pass, Way};
use crate::finish::path::{less, runs, size, written};
use crate::finish::surface::Surface;
use crate::toolpath::P3;

/// The passes of one region by their places across it: a pass between two
/// others has its own.
pub struct Group {
    pub kind: Kind,
    pub ranks: Vec<Vec<Vec<P3>>>,
}

/// How many of the passes nearest by are asked whether the way there stays
/// on the surface.
const ASKED: usize = 3;

/// How many places on from a pass one is that lies beside it, with those put
/// in between counted.
const BESIDE: usize = 4;

pub struct Links<'a> {
    pub surface: &'a Surface<'a>,
    /// How far apart passes lie along the surface.
    pub apart: f64,
    pub step: f64,
}

struct Waiting {
    kind: Kind,
    /// Those not cut yet in each rank, none empty to begin with.
    ranks: Vec<Vec<Vec<P3>>>,
    first: usize,
}

/// Puts the passes in order: a region at a time, from one pass to one beside
/// it while the way there can stay on the surface, and else on from the
/// region's first pass left.
pub fn ordered(links: &Links, groups: Vec<Group>) -> Vec<Pass> {
    let mut waiting: Vec<Waiting> =
        groups.into_iter().map(|g| Waiting { kind: g.kind, ranks: g.ranks, first: 0 }).collect();
    let mut out: Vec<Pass> = Vec::new();
    loop {
        for group in &mut waiting {
            while group.ranks.get(group.first).is_some_and(Vec::is_empty) {
                group.first += 1;
            }
        }
        waiting.retain(|group| group.first < group.ranks.len());
        let at = out.last().map(|pass| *pass.points.last().unwrap_or(&[0.0; 3]));
        // The region whose first pass is nearest.
        let nearest = (0..waiting.len()).min_by(|&a, &b| {
            let far = |g: usize| at.map_or(0.0, |at| nearest_of(&waiting[g].ranks[waiting[g].first], at, waiting[g].kind).0);
            far(a).total_cmp(&far(b)).then(a.cmp(&b))
        });
        let Some(group) = nearest else { return out };
        links.cut(waiting.swap_remove(group), &mut out);
    }
}

/// How far the nearest start among passes is, its pass and its point there.
fn nearest_of(passes: &[Vec<P3>], at: P3, kind: Kind) -> (f64, usize, usize) {
    let mut best = (f64::INFINITY, 0, 0);
    for (i, pass) in passes.iter().enumerate() {
        for start in starts(pass, kind) {
            let far = size(less(pass[start], at));
            if far < best.0 {
                best = (far, i, start);
            }
        }
    }
    best
}

fn closed(pass: &[P3]) -> bool {
    pass.len() > 3 && pass[0] == pass[pass.len() - 1]
}

/// The points a pass may be started from: either end, or any of a closed one.
fn starts(pass: &[P3], kind: Kind) -> Vec<usize> {
    if kind == Kind::Level && closed(pass) {
        (0..pass.len() - 1).collect()
    } else {
        vec![0, pass.len() - 1]
    }
}

/// A pass from one of its starts on.
fn started(mut pass: Vec<P3>, start: usize, kind: Kind) -> Vec<P3> {
    if kind == Kind::Level && closed(&pass) {
        pass.pop();
        pass.rotate_left(start);
        pass.push(pass[0]);
    } else if start > 0 {
        pass.reverse();
    }
    pass
}

impl Links<'_> {
    fn cut(&self, mut group: Waiting, out: &mut Vec<Pass>) {
        let mut rank: Option<usize> = None;
        loop {
            while group.ranks.get(group.first).is_some_and(Vec::is_empty) {
                group.first += 1;
            }
            if group.first == group.ranks.len() {
                return;
            }
            let at = out.last().and_then(|pass| pass.points.last().copied());
            let here = rank.unwrap_or(group.first);
            let ahead = (1..=BESIDE).map(|by| Some(here + by));
            let mut beside = ahead.chain([Some(here)]).chain((1..=BESIDE).map(|by| here.checked_sub(by)));
            let found = at.and_then(|at| {
                beside.by_ref().flatten().filter(|&r| r < group.ranks.len()).find_map(|r| {
                    let mut near: Vec<(f64, usize, usize)> = (0..group.ranks[r].len())
                        .map(|i| {
                            let (far, _, start) = nearest_of(&group.ranks[r][i..=i], at, group.kind);
                            (far, i, start)
                        })
                        .collect();
                    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                    near.into_iter().take(ASKED).find_map(|(_, i, start)| {
                        self.link(at, group.ranks[r][i][start]).map(|way| (r, i, start, way))
                    })
                })
            });
            let (r, i, start, way) = match found {
                Some((r, i, start, link)) => (r, i, start, Way::On(link)),
                None => {
                    let (_, i, start) = nearest_of(&group.ranks[group.first], at.unwrap_or([0.0; 3]), group.kind);
                    (group.first, i, start, Way::Over)
                }
            };
            let points = started(group.ranks[r].remove(i), start, group.kind);
            out.push(Pass { kind: group.kind, way, points });
            rank = Some(r);
        }
    }

    /// The points between two passes where the way stays on the surface.
    fn link(&self, from: P3, to: P3) -> Option<Vec<P3>> {
        let far = size(less(to, from));
        // From one pass to the one beside it, straight: it is lower than
        // neither, and asked whether anything stands between.
        if far <= 2.0 * self.apart && self.surface.clear(from, to) {
            return Some(Vec::new());
        }
        if far > (4.0 * self.apart).max(2.0 * self.surface.asked.radius) {
            return None;
        }
        let (a, b) = ([from[0], from[1]], [to[0], to[1]]);
        let mut corners = [[b[0], a[1]], [a[0], b[1]]];
        if self.surface.asked.along == Along::Y {
            corners.reverse();
        }
        let ways = [vec![a, b], vec![a, corners[0], b], vec![a, corners[1], b]];
        ways.into_iter().find_map(|way| {
            let mut points = vec![from];
            for leg in way.windows(2).filter(|leg| leg[0] != leg[1]) {
                let mut found = runs(self.surface, leg[0], leg[1], self.step);
                let run = found.pop().filter(|_| found.is_empty())?;
                let ends = [run[0], run[run.len() - 1]].map(|p| [p[0], p[1]]);
                if ends != [leg[0], leg[1]] {
                    return None;
                }
                points.extend(run);
            }
            // The passes' own ends are theirs. Where the surface is not there,
            // they are beside a wall.
            let last = points.len() - 1;
            let near = self.apart / 4.0;
            if (points[last][2] - to[2]).abs() > near || (points.get(1)?[2] - from[2]).abs() > near {
                return None;
            }
            points[last] = to;
            points.remove(1);
            let mut found = written(self.surface, &points);
            let link = found.pop().filter(|_| found.is_empty())?;
            (link[0] == from && link[link.len() - 1] == to).then(|| link[1..link.len().max(2) - 1].to_vec())
        })
    }
}
