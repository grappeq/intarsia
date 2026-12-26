//! Runs of points over the part: fine enough to follow it, then thinned,
//! rounded as the file has them, and asked of the kernel once more.

use crate::finish::surface::{Place, Surface};
use crate::geom::Point;
use crate::toolpath::P3;

/// Places closer than this along a run are not told apart, mm.
const FINEST: f64 = 1e-4;

/// The end of a run is found to within this, mm.
const END: f64 = 1e-5;

/// How often a stretch is halved to find a place on it. So far from the
/// origin that numbers cannot tell two places apart, this ends it.
pub const HALVINGS: usize = 50;

/// The surface stands upright where it rises by this over [`FINEST`], and a
/// run ends there: it does not climb a wall.
const LEAP: f64 = 0.02;

/// A run shorter than this is no pass, mm.
const SHORTEST: f64 = 0.05;

/// What a file's numbers are rounded to, mm.
const GRAIN: f64 = 0.001;

/// The most rounding moves a point in space, and a little.
pub const ROUNDED: f64 = 0.0009;

pub fn size(a: P3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub fn less(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn between(a: Point, b: Point, t: f64) -> Point {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}

/// How far a point is from a straight stretch.
pub fn off_line(p: P3, a: P3, b: P3) -> f64 {
    let (e, w) = (less(b, a), less(p, a));
    let long = e[0] * e[0] + e[1] * e[1] + e[2] * e[2];
    let t = if long > 0.0 { ((e[0] * w[0] + e[1] * w[1] + e[2] * w[2]) / long).clamp(0.0, 1.0) } else { 0.0 };
    size([w[0] - t * e[0], w[1] - t * e[1], w[2] - t * e[2]])
}

pub fn length(points: &[P3]) -> f64 {
    points.windows(2).map(|w| size(less(w[1], w[0]))).sum()
}

fn point(place: &Place) -> P3 {
    [place.at[0], place.at[1], place.z]
}

/// How far a straight stretch may lie off the true path, mm.
pub fn slack(surface: &Surface) -> f64 {
    surface.asked.tolerance - ROUNDED
}

/// The runs over a straight line seen from above, where the ball touches
/// what is to be gone over. It is looked at every `step` or closer.
pub fn runs(surface: &Surface, from: Point, to: Point, step: f64) -> Vec<Vec<P3>> {
    let count = (crate::geom::distance(from, to) / step).ceil().max(1.0) as usize;
    let mut runs: Vec<Vec<P3>> = Vec::new();
    let mut run: Vec<P3> = Vec::new();
    let mut before: Option<Place> = None;
    for i in 0..=count {
        let now = surface.look(between(from, to, i as f64 / count as f64)).filter(|p| p.counts);
        let at = between(from, to, i as f64 / count as f64);
        match (before, now) {
            (Some(a), Some(b)) => follow(surface, a, b, &mut run, &mut runs),
            (Some(a), None) => {
                let end = last_counted(surface, a, at);
                follow(surface, a, end, &mut run, &mut runs);
                runs.push(std::mem::take(&mut run));
            }
            (None, Some(b)) if i > 0 => {
                let start = last_counted(surface, b, between(from, to, (i - 1) as f64 / count as f64));
                run.push(point(&start));
                follow(surface, start, b, &mut run, &mut runs);
            }
            (None, Some(b)) => run.push(point(&b)),
            (None, None) => {}
        }
        before = now;
    }
    runs.push(run);
    runs.retain(|run| !run.is_empty());
    runs
}

/// The last place that counts on the way from one that does to one that
/// does not.
pub fn last_counted(surface: &Surface, inside: Place, outside: Point) -> Place {
    let (mut good, mut bad) = (inside, outside);
    for _ in 0..HALVINGS {
        if crate::geom::distance(good.at, bad) <= END {
            break;
        }
        let middle = between(good.at, bad, 0.5);
        match surface.look(middle).filter(|p| p.counts) {
            Some(place) => good = place,
            None => bad = middle,
        }
    }
    good
}

/// Adds the points from `a`, which the run has, to `b`. Where the surface
/// leaps or is left on the way, the run ends and another starts.
fn follow(surface: &Surface, a: Place, b: Place, run: &mut Vec<P3>, runs: &mut Vec<Vec<P3>>) {
    let long = crate::geom::distance(a.at, b.at);
    if long == 0.0 {
        return;
    }
    let way = [(b.at[0] - a.at[0]) / long, (b.at[1] - a.at[1]) / long];
    let slope = (b.z - a.z) / long;
    // A curve that turns evenly from one slope to the other lies this far
    // off the straight stretch.
    let bend = (a.slope(way) - slope).abs().max((b.slope(way) - slope).abs());
    if long * bend / 4.0 / (1.0 + slope * slope).sqrt() <= 0.55 * slack(surface) {
        run.push(point(&b));
        return;
    }
    if long <= FINEST {
        if (b.z - a.z).abs() > LEAP {
            runs.push(std::mem::take(run));
        }
        run.push(point(&b));
        return;
    }
    let middle = between(a.at, b.at, 0.5);
    match surface.look(middle).filter(|p| p.counts) {
        Some(m) => {
            follow(surface, a, m, run, runs);
            follow(surface, m, b, run, runs);
        }
        None => {
            let end = last_counted(surface, a, middle);
            follow(surface, a, end, run, runs);
            runs.push(std::mem::take(run));
            let start = last_counted(surface, b, middle);
            run.push(point(&start));
            follow(surface, start, b, run, runs);
        }
    }
}

/// The places of the points to keep so that none left out lies further than
/// `by` from the stretch that passes it.
fn thinned(points: &[P3], by: f64) -> Vec<usize> {
    let mut keep = vec![false; points.len()];
    let mut waiting = vec![(0, points.len() - 1)];
    keep[0] = true;
    keep[points.len() - 1] = true;
    while let Some((a, b)) = waiting.pop() {
        let far = (a + 1..b)
            .map(|i| (i, off_line(points[i], points[a], points[b])))
            .max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0)));
        if let Some((i, _)) = far.filter(|&(_, off)| off > by) {
            keep[i] = true;
            waiting.push((a, i));
            waiting.push((i, b));
        }
    }
    (0..points.len()).filter(|&i| keep[i]).collect()
}

/// A point as the file has it.
fn rounded(surface: &Surface, p: P3) -> P3 {
    let zero = surface.asked.zero;
    let mut p = [0, 1, 2].map(|i| zero[i] + ((p[i] - zero[i]) / GRAIN).round() * GRAIN);
    if p[2] < surface.asked.lowest {
        p[2] = zero[2] + ((surface.asked.lowest - zero[2]) / GRAIN).ceil() * GRAIN;
    }
    p
}

/// The points of a run as they are to be written, every stretch between them
/// asked of the kernel. A stretch that goes in is given back the points that
/// were thinned out of it, and where that does not help the run is broken:
/// nothing that goes into the part is handed on.
pub fn written(surface: &Surface, run: &[P3]) -> Vec<Vec<P3>> {
    let mut out: Vec<Vec<P3>> = Vec::new();
    if run.is_empty() {
        return out;
    }
    let kept = thinned(run, 0.45 * slack(surface));
    let mut now = vec![rounded(surface, run[0])];
    for pair in kept.windows(2) {
        let mut waiting = vec![(pair[0], pair[1])];
        while let Some((a, b)) = waiting.pop() {
            let (from, to) = (rounded(surface, run[a]), rounded(surface, run[b]));
            if from == to {
                continue;
            }
            if surface.clear(from, to) {
                now.push(to);
            } else if b > a + 1 {
                let middle = usize::midpoint(a, b);
                waiting.push((middle, b));
                waiting.push((a, middle));
            } else {
                out.push(std::mem::replace(&mut now, vec![to]));
            }
        }
    }
    out.push(now);
    out
}

/// The passes of a run: what is long enough to be one.
pub fn passes(surface: &Surface, run: &[P3]) -> Vec<Vec<P3>> {
    let mut passes = written(surface, run);
    passes.retain(|points| length(points) >= SHORTEST);
    passes
}
