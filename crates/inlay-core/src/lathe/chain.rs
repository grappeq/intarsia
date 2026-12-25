//! Chains of straight pieces over the length of a bar, and the highest or the
//! lowest of many lines at each place.
//!
//! A chain is its points, the places never counting back. Points at one place are
//! an upright step.

/// A place along the bar, and a radius or a height there.
pub(super) type At = [f64; 2];

/// Lines nearer to one another than this count as one, so that the last digit of
/// a number does not cut a level stretch into pieces.
const EVEN: f64 = 1e-9;
/// A point this near the line between its neighbours is left out.
const STRAIGHT: f64 = 1e-10;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Which {
    Highest,
    Lowest,
}

/// A stretch over which one of the lines is the one asked for.
#[derive(Clone, Copy)]
struct Span {
    from: f64,
    to: f64,
    line: usize,
}

/// The height of a line at `x`. Its ends are given to the bit.
pub(super) fn along(line: &[At; 2], x: f64) -> f64 {
    let [[x0, v0], [x1, v1]] = *line;
    if x <= x0 {
        v0
    } else if x >= x1 {
        v1
    } else {
        v0 + (v1 - v0) * ((x - x0) / (x1 - x0))
    }
}

/// The highest or the lowest of `lines` wherever there is one, as pieces in
/// order along the bar. Each line goes up in X; one that does not is left out.
pub(super) fn envelope(lines: &[[At; 2]], which: Which) -> Vec<[At; 2]> {
    let mut lists: Vec<Vec<Span>> = (lines.iter().enumerate())
        .filter(|(_, [a, b])| b[0] > a[0])
        .map(|(line, [a, b])| vec![Span { from: a[0], to: b[0], line }])
        .collect();
    while lists.len() > 1 {
        lists = lists.chunks(2).map(|two| if let [a, b] = two { merged(a, b, lines, which) } else { two[0].clone() }).collect();
    }
    let spans = lists.pop().unwrap_or_default();
    spans.iter().map(|s| [s.from, s.to].map(|x| [x, along(&lines[s.line], x)])).collect()
}

fn merged(a: &[Span], b: &[Span], lines: &[[At; 2]], which: Which) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(a.len() + b.len());
    let mut push = |from: f64, to: f64, line: usize| {
        if to <= from {
            return;
        }
        match out.last_mut() {
            Some(last) if last.line == line && last.to == from => last.to = to,
            _ => out.push(Span { from, to, line }),
        }
    };
    let (mut i, mut j, mut x) = (0, 0, f64::NEG_INFINITY);
    loop {
        while a.get(i).is_some_and(|s| s.to <= x) {
            i += 1;
        }
        while b.get(j).is_some_and(|s| s.to <= x) {
            j += 1;
        }
        let starts = [a.get(i), b.get(j)].map(|s| s.map_or(f64::INFINITY, |s| s.from.max(x)));
        let from = starts[0].min(starts[1]);
        if from == f64::INFINITY {
            break;
        }
        let here = [(a.get(i), starts[0]), (b.get(j), starts[1])];
        let to = (here.iter()).filter_map(|(s, start)| s.map(|s| if *start <= from { s.to } else { *start })).fold(f64::INFINITY, f64::min);
        match here.map(|(s, start)| s.filter(|_| start <= from)) {
            [Some(p), Some(q)] => {
                let over = |x: f64| {
                    let by = along(&lines[p.line], x) - along(&lines[q.line], x);
                    if which == Which::Highest { by } else { -by }
                };
                let (d0, d1) = (over(from), over(to));
                if d0 >= -EVEN && d1 >= -EVEN {
                    push(from, to, p.line);
                } else if d0 <= EVEN && d1 <= EVEN {
                    push(from, to, q.line);
                } else {
                    let cross = (from + (to - from) * (d0 / (d0 - d1))).clamp(from, to);
                    let (first, second) = if d0 > 0.0 { (p.line, q.line) } else { (q.line, p.line) };
                    push(from, cross, first);
                    push(cross, to, second);
                }
            }
            [Some(s), None] | [None, Some(s)] => push(from, to, s.line),
            [None, None] => {}
        }
        x = to;
    }
    out
}

/// The pieces as one chain that begins and ends at 0 and lies at 0 where there
/// is none.
pub(super) fn joined(pieces: &[[At; 2]]) -> Vec<At> {
    let mut out: Vec<At> = Vec::new();
    let mut add = |p: At| {
        if let [.., a, b] = out[..] {
            let between = a[0] < b[0] && b[0] < p[0];
            if between && (along(&[a, p], b[0]) - b[1]).abs() <= STRAIGHT {
                out.pop();
            }
        }
        if !out.last().is_some_and(|b| b[0] == p[0] && (b[1] - p[1]).abs() <= EVEN) {
            out.push(p);
        }
    };
    let mut end = None;
    for [p, q] in pieces {
        if end != Some(p[0]) {
            if let Some(end) = end {
                add([end, 0.0]);
            }
            add([p[0], 0.0]);
        }
        add(*p);
        add(*q);
        end = Some(q[0]);
    }
    if let Some(end) = end {
        add([end, 0.0]);
    }
    out
}

/// The pieces of a chain that go along the bar, its upright steps left out.
pub(super) fn pieces(points: &[At]) -> impl Iterator<Item = [At; 2]> + '_ {
    points.windows(2).filter(|w| w[1][0] > w[0][0]).map(|w| [w[0], w[1]])
}

/// The upright steps of a chain: the place, the value just before it and the one
/// just after.
pub(super) fn steps(points: &[At]) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
    points.chunk_by(|a, b| a[0] == b[0]).filter(|c| c.len() > 1).map(|c| (c[0][0], c[0][1], c[c.len() - 1][1]))
}

/// The values just before and just after `x`; None outside the chain.
pub(super) fn beside(points: &[At], x: f64) -> Option<(f64, f64)> {
    let first = points.partition_point(|p| p[0] < x);
    let past = points.partition_point(|p| p[0] <= x);
    if first < past {
        return Some((points[first][1], points[past - 1][1]));
    }
    if first == 0 || first == points.len() {
        return None;
    }
    let value = along(&[points[first - 1], points[first]], x);
    Some((value, value))
}

/// The points of a chain at `x`, or the one between its neighbours there.
/// Nothing outside it.
pub(super) fn values(points: &[At], x: f64) -> impl Iterator<Item = f64> + '_ {
    let first = points.partition_point(|p| p[0] < x);
    let past = points.partition_point(|p| p[0] <= x);
    let between = if first == past { beside(points, x).map(|v| v.0) } else { None };
    points[first..past].iter().map(|p| p[1]).chain(between)
}
