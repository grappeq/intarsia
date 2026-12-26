//! A curve along the bar that is only known by a number it does not pass over a
//! stretch, made into a chain that is never under it.
//!
//! The stretch is halved until the number is within [`STEP`] of the curve at both
//! its ends and in its middle. Each point of the chain then takes the higher number of the two
//! stretches beside it, so the straight piece over a stretch has both ends at that
//! stretch's number or over it, and cannot come under the curve. The curve's
//! upright steps are given beforehand, and stay upright.

use super::chain::{along, At};

/// How far the number may lie over the curve at the ends and in the middle of a
/// stretch.
const STEP: f64 = 0.001;
/// How much more the chain may stand over the curve so as to have fewer points.
const FEWER: f64 = 0.001;
/// Shorter than this a stretch is not halved: the curve is steep there.
const SHORTEST: f64 = 4e-6;

/// Two chains are kept apart where the curve is nowhere between them.
///
/// `places` are the stretch's ends and where the curve steps, in order. `over` is
/// a number the curve does not pass between two places, or at one; None where it
/// is nowhere, or not known for so long a stretch. No stretch is longer than
/// `longest`: between two places asked the curve may dip and not be seen to, and
/// the chain then stands higher than it need.
pub(super) fn never_under(places: &[f64], longest: f64, over: impl Fn(f64, f64) -> Option<f64>) -> Vec<Vec<At>> {
    let mut runs: Vec<Vec<At>> = Vec::new();
    // The number of the stretch just before, and whether a point there is shared.
    let mut before: Option<f64> = None;
    for w in places.windows(2) {
        let mut open = vec![(w[0], w[1])];
        while let Some((a, b)) = open.pop() {
            let number = over(a, b);
            let long = b - a;
            let middle = (a + b) / 2.0;
            let known = {
                let in_by = (long / 4.0).min(3e-6);
                [a + in_by, middle, b - in_by].map(|x| over(x, x))
            };
            let done = long <= SHORTEST
                || match (number, known) {
                    (Some(n), [Some(p), Some(m), Some(q)]) => long <= longest && n - p.min(m).min(q) <= STEP,
                    (None, [None, None, None]) => true,
                    _ => false,
                };
            if !done {
                open.extend([(middle, b), (a, middle)]);
                continue;
            }
            match (number, before) {
                (Some(n), None) => runs.push(vec![[a, n], [b, n]]),
                (Some(n), Some(_)) => {
                    let run = runs.last_mut().expect("a stretch lies before this one");
                    let last = run.last_mut().expect("a run has points");
                    if a == w[0] {
                        if last[1] != n {
                            run.push([a, n]);
                        }
                    } else {
                        last[1] = last[1].max(n);
                    }
                    run.push([b, n]);
                }
                (None, _) => {}
            }
            before = number;
        }
    }
    runs.iter().map(|run| fewer(run)).collect()
}

/// The chain with fewer points, nowhere under the first and [`FEWER`] over it at
/// most. Its ends, its upright steps and its level pieces stay as they are, so
/// that a cylinder keeps its radius.
fn fewer(points: &[At]) -> Vec<At> {
    let n = points.len();
    let level = |i: usize| (points[i][1] - points[i + 1][1]).abs() < 1e-12 || points[i][0] == points[i + 1][0];
    let held = |i: usize| i == 0 || i == n - 1 || level(i - 1) || level(i);
    // The rest are lifted by half, and may be missed by half either way.
    let lifted: Vec<At> = (0..n).map(|i| if held(i) { points[i] } else { [points[i][0], points[i][1] + FEWER / 2.0] }).collect();
    let mut out = vec![lifted[0]];
    let mut a = 0;
    for b in (1..n).filter(|b| held(*b)) {
        let mut open = vec![(a, b)];
        while let Some((i, j)) = open.pop() {
            let line = [lifted[i], lifted[j]];
            let miss = |k: usize| (along(&line, lifted[k][0]) - lifted[k][1]).abs();
            let worst = (i + 1..j).map(|k| (k, miss(k))).fold((i, FEWER / 2.0), |w, k| if k.1 > w.1 { k } else { w });
            if worst.0 == i {
                // A level run of many points becomes one piece.
                let flat = |p: &At| (p[1] - lifted[j][1]).abs() < 1e-12;
                if let [.., p, q] = out[..] {
                    if flat(&p) && flat(&q) && p[0] < q[0] {
                        out.pop();
                    }
                }
                out.push(lifted[j]);
            } else {
                open.extend([(worst.0, j), (i, worst.0)]);
            }
        }
        a = b;
    }
    out
}
