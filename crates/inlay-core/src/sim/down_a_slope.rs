//! What stands beside a tool on a long move down a slope.

use super::HeightMap;
use crate::toolpath::P3;

impl HeightMap {
    /// As [`beside_the_flutes`](Self::beside_the_flutes), with the tip as low
    /// as it gets while the tool is beside each cell, not as low as the whole
    /// move gets: a pass over a slope in one long move is lowest far from what
    /// it starts beside. Never less than what stands above the edges anywhere
    /// on the move, and never more than that says.
    pub fn beside_on_the_way(&self, radius: f64, from: P3, to: P3, flutes: f64) -> f64 {
        let reach = radius + self.cell;
        let Some(cells) = self.under(from, to, reach) else {
            return 0.0;
        };
        let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
        let long = dx * dx + dy * dy;
        let ends = from[2].min(to[2]) + flutes;
        let mut most: f64 = 0.0;
        for iy in cells.rows.clone() {
            for ix in cells.columns(iy) {
                let stands = self.z[iy * self.nx + ix] as f64;
                // No more than this, wherever the tool is.
                if stands - ends <= most {
                    continue;
                }
                let [cx, cy] = self.centre(ix, iy);
                let (ex, ey) = (from[0] - cx, from[1] - cy);
                // Of the way, the stretch within reach of the cell; all of it
                // on a move straight down.
                let (first, last) = if long > 1e-12 {
                    let middle = -(ex * dx + ey * dy) / long;
                    let half = middle * middle - (ex * ex + ey * ey - reach * reach) / long;
                    if half < 0.0 {
                        continue;
                    }
                    (middle - half.sqrt(), middle + half.sqrt())
                } else if ex * ex + ey * ey <= reach * reach {
                    (0.0, 1.0)
                } else {
                    continue;
                };
                if last < 0.0 || first > 1.0 {
                    continue;
                }
                let lowest = from[2] + dz * if dz < 0.0 { last.min(1.0) } else { first.max(0.0) };
                most = most.max(stands - lowest - flutes);
            }
        }
        most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two terraces, 2 mm down to X7 and 6 mm from there on, with a post as
    /// high as the upper one where `post` says.
    fn terraces(post: Option<[f64; 2]>) -> HeightMap {
        let mut map = HeightMap::new(40.0, 20.0, 0.1);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                let on = post.is_some_and(|at| (x - at[0]).hypot(y - at[1]) < 0.2);
                map.z[iy * map.nx + ix] = if x < 7.0 || on { -2.0 } else { -6.0 };
            }
        }
        map
    }

    /// A long move down is held to how low the ball is beside what stands
    /// there, whichever way it goes and at whatever angle, and what stands at
    /// its low end is found.
    #[test]
    fn a_long_move_down_is_held_to_how_low_it_is_beside_what_stands_there() {
        for y in [10.0, 13.7] {
            let (high, low) = ([5.5, 10.0, -2.0], [30.0, y, -7.0]);
            for (from, to) in [(high, low), (low, high)] {
                assert!(terraces(None).beside_the_flutes(1.0, from, to, 2.5) > 2.0);
                assert_eq!(terraces(None).beside_on_the_way(1.0, from, to, 2.5), 0.0, "{from:?}");
                let found = terraces(Some([30.5, y])).beside_on_the_way(1.0, from, to, 2.5);
                assert!((found - 2.5).abs() < 0.01, "{found}");
            }
        }
        // Straight down beside the upper terrace.
        assert!((terraces(None).beside_on_the_way(1.0, [7.8, 10.0, 0.0], [7.8, 10.0, -6.0], 2.5) - 1.5).abs() < 1e-6);
        assert_eq!(terraces(None).beside_on_the_way(1.0, [8.5, 10.0, 0.0], [8.5, 10.0, -6.0], 2.5), 0.0);
    }

    /// Held against the tool put at many places of the move, and against what
    /// is said of the whole move.
    #[test]
    fn it_lies_between_what_places_on_the_way_show_and_what_the_whole_move_does() {
        let map = terraces(Some([20.0, 11.0]));
        let mut found = 0;
        for k in 0..60 {
            let turned = |i: f64, by: f64| (k as f64 * i).sin() * by;
            let from = [12.0 + turned(1.3, 9.0), 10.0 + turned(2.1, 6.0), -4.0 + turned(0.7, 3.0)];
            let to = [15.0 + turned(3.7, 12.0), 10.0 + turned(4.9, 6.0), -5.0 + turned(5.3, 3.0)];
            let (radius, flutes) = (1.5, 2.0);
            let said = map.beside_on_the_way(radius, from, to, flutes);
            assert!(said <= map.beside_the_flutes(radius, from, to, flutes) + 1e-9, "{k}");
            let mut shown = 0.0f64;
            for i in 0..=200 {
                let at = [0, 1, 2].map(|j| from[j] + (to[j] - from[j]) * i as f64 / 200.0);
                shown = shown.max(map.beside_on_the_way(radius, at, at, flutes));
            }
            assert!(said >= shown - 1e-9 && said <= shown + 0.2, "{k}: {said}, not {shown}");
            found += usize::from(shown > 0.0);
        }
        assert!(found > 15, "{found}");
    }
}
