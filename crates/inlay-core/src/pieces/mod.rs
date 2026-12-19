//! A part's flat area cut into pieces by height, so that floors of one
//! height that are apart are levels of their own, each picked and cut on its
//! own (see [`crate::project::FlatArea`]).
//!
//! A level's area is everything of the part at or below its height inside
//! the walls round it: notches open to a hole right through are one area
//! with the hole, though the notches are the only floors at that height.
//!
//! 1. The real floors of an area are the part's flat faces at its height
//!    that can be seen from above ([`crate::model::Model::floors_at`]),
//!    within the area.
//! 2. Where they lie in two places or more apart, the area is cut: each
//!    floor is a piece, and each part of what is left, which lies over
//!    something deeper (a hole right through, a deeper pocket), is a piece
//!    too. A part of what is left that one floor holds all round, as a hole
//!    drilled in it or a deeper pocket inside it, is that floor's.
//! 3. Where the floors lie in one place, or there are none, the area stays
//!    whole, key and all: a floor with holes drilled in it or a deeper
//!    pocket in it is one level.
//! 4. The pieces tile the area: they meet edge to edge along the floors'
//!    outlines, with nothing lost and nothing twice. Slivers that the
//!    outlines of the floors and of the area leave between them are no
//!    pieces: each goes to its neighbour ([`floors::WALL`],
//!    [`floors::SLIVER`]). Where the pieces would not give the area back
//!    point for point ([`rejoined`]), it stays whole.
//!
//! Each piece's key is the area's whole key followed by [`PIECE`] and its
//! centre of area in the model file's axes (`features::piece_key`). The
//! pieces stand together, the largest first, the others in the order of
//! their centres in the model file's axes, and share the area's letter
//! ([`lettered`]).

mod floors;

use crate::geom::{point_segment_distance, ring_area, Point, Region};
use crate::heights::AreaCut;
use crate::project::FlatArea;
use std::collections::BTreeMap;

pub use floors::{NotSplit, MOST_PIECES, SLIVER, WALL};

/// What the key of a piece of a split area puts after the key the area has
/// whole: `{key}/p@{x},{y}`.
pub const PIECE: &str = "/p@";

/// A point nearer a line than this lies on it, mm.
const ON: f64 = 1e-6;

/// How near in size two pieces are to be as large as one another, as a
/// share of the larger: far more than turning a part changes, far less than
/// any floor.
const SAME_SIZE: f64 = 1e-6;

/// The key of the area a piece of a split area is of: what stands before
/// [`PIECE`]. None for a key of an area kept whole.
pub fn whole_of(key: &str) -> Option<&str> {
    key.find(PIECE).map(|at| &key[..at])
}

/// Where a point lies, as the order of the pieces goes by it: the same for
/// the same point of a part however the part is placed, as the model file's
/// axes are.
pub type Rank<'a> = &'a dyn Fn(Point) -> (i64, i64);

/// The pieces `area` is cut into by height, `floors` its real floors (see
/// the module): the largest first, then the others by where their centres
/// of area lie, as `rank` puts them, or as they lie without it. The area
/// itself, as it is, where it stays whole, also where it could not be cut
/// ([`split`] tells the two apart).
pub fn by_height(area: &Region, floors: &[Region], rank: Option<Rank>) -> Vec<Region> {
    split(area, floors, rank).unwrap_or_else(|NotSplit| vec![area.clone()])
}

/// As [`by_height`], but [`NotSplit`] where the area's floors lie apart and
/// it could not be cut into them: a line of a floor's outline met twice, an
/// end of a cut off the walls, cuts that cross, pieces that do not give the
/// area back point for point, or more than [`MOST_PIECES`] of them. Floors
/// parted by no more than a slit the union of a face's triangles leaves are
/// not apart: where they could not be cut, the area is whole, and no more.
pub fn split(area: &Region, floors: &[Region], rank: Option<Rank>) -> Result<Vec<Region>, NotSplit> {
    match floors::cut(area, floors) {
        Ok(Some(pieces)) => Ok(ordered(pieces, rank)),
        Ok(None) => Ok(vec![area.clone()]),
        Err(NotSplit) if !floors::apart(area, floors) => Ok(vec![area.clone()]),
        Err(NotSplit) => Err(NotSplit),
    }
}

/// What a part's notes say where `count` of its levels whose floors lie
/// apart could not be split into them, or were kept whole for the most
/// pieces, areas, points or key length the project's file takes.
pub fn not_split_note(count: usize) -> String {
    match count {
        1 => "A level of the part could not be split into its separate floors: it is one level.".into(),
        n => format!("{n} levels of the part could not be split into their separate floors: each is one level."),
    }
}

/// The pieces, the largest first, of two as large as one another the one
/// with the least point; then the others by their centres of area, the
/// larger first where two have one centre.
fn ordered(mut pieces: Vec<Region>, rank: Option<Rank>) -> Vec<Region> {
    let place = |p: Point| -> (i64, i64) {
        match rank {
            Some(rank) => rank(p),
            None => ((p[0] * 100.0).round() as i64, (p[1] * 100.0).round() as i64),
        }
    };
    let least = |r: &Region| r.rings().flatten().map(|p| place(*p)).min();
    let most = pieces.iter().map(Region::area).fold(0.0, f64::max);
    let largest = (0..pieces.len())
        .filter(|&k| pieces[k].area() >= most * (1.0 - SAME_SIZE))
        .min_by_key(|&k| (least(&pieces[k]), k))
        .unwrap_or(0);
    let first = pieces.remove(largest);
    let mut keyed: Vec<((i64, i64), f64, Option<(i64, i64)>, Region)> =
        pieces.into_iter().map(|r| (place(centre(&r)), r.area(), least(&r), r)).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    std::iter::once(first).chain(keyed.into_iter().map(|(_, _, _, r)| r)).collect()
}

/// The centre of area of a region's outer ring, or its first point where it
/// has none.
fn centre(region: &Region) -> Point {
    let ring = &region.outer;
    let (mut twice, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let cross = a[0] * b[1] - b[0] * a[1];
        twice += cross;
        cx += (a[0] + b[0]) * cross;
        cy += (a[1] + b[1]) * cross;
    }
    if twice.abs() > 1e-12 {
        [cx / (3.0 * twice), cy / (3.0 * twice)]
    } else {
        ring.first().copied().unwrap_or([0.0, 0.0])
    }
}

/// The area `pieces` were cut from, joined again along the lines between
/// them: each line that two of them have, the one way along and the other,
/// taken out, and of each of its ends that lies on the straight line of its
/// two neighbours then, one that a cut put on a wall, taken out too. The
/// points as the pieces have them, so the area's own, its rings wound as
/// outer and hole rings are; which point each ring starts at and the order
/// of the holes may differ. None where the pieces do not join into one area
/// whole.
pub fn rejoined(pieces: &[Region]) -> Option<Region> {
    let key = |p: Point| (p[0].to_bits(), p[1].to_bits());
    let mut ids: BTreeMap<(u64, u64), usize> = BTreeMap::new();
    let mut points: Vec<Point> = Vec::new();
    let mut id_of = |p: Point| {
        *ids.entry(key(p)).or_insert_with(|| {
            points.push(p);
            points.len() - 1
        })
    };
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for piece in pieces {
        for (r, ring) in piece.rings().enumerate() {
            let mut ring = ring.clone();
            if (ring_area(&ring) > 0.0) != (r == 0) {
                ring.reverse();
            }
            let n = ring.len();
            for k in 0..n {
                let (a, b) = (id_of(ring[k]), id_of(ring[(k + 1) % n]));
                if a != b {
                    edges.push((a, b));
                }
            }
        }
    }
    let mut kept = vec![true; edges.len()];
    let mut ends: Vec<usize> = Vec::new();
    let mut by_edge: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (k, e) in edges.iter().enumerate() {
        by_edge.entry(*e).or_default().push(k);
    }
    for k in 0..edges.len() {
        if !kept[k] {
            continue;
        }
        let (a, b) = edges[k];
        if let Some(back) = by_edge.get(&(b, a)).and_then(|ks| ks.iter().copied().find(|&j| kept[j])) {
            kept[k] = false;
            kept[back] = false;
            ends.extend([a, b]);
        }
    }
    let mut next: BTreeMap<usize, usize> = BTreeMap::new();
    for (k, &(a, b)) in edges.iter().enumerate() {
        if kept[k] && next.insert(a, b).is_some() {
            return None;
        }
    }
    let mut rings: Vec<Vec<Point>> = Vec::new();
    let mut done: Vec<bool> = vec![false; points.len()];
    for &start in next.keys() {
        if done[start] {
            continue;
        }
        let mut ring: Vec<usize> = Vec::new();
        let mut at = start;
        loop {
            if done[at] {
                return None;
            }
            done[at] = true;
            ring.push(at);
            at = *next.get(&at)?;
            if at == start {
                break;
            }
        }
        // The ends of lines that lie on a wall's straight line: put there.
        loop {
            let n = ring.len();
            let flat = (0..n).find(|&k| {
                let (p, c, q) = (points[ring[(k + n - 1) % n]], points[ring[k]], points[ring[(k + 1) % n]]);
                n > 3 && ends.contains(&ring[k]) && point_segment_distance(c, p, q) <= ON && (c[0] - p[0]) * (q[0] - c[0]) + (c[1] - p[1]) * (q[1] - c[1]) > 0.0
            });
            match flat {
                Some(k) => {
                    ring.remove(k);
                }
                None => break,
            }
        }
        rings.push(ring.into_iter().map(|id| points[id]).collect());
    }
    let (outers, holes): (Vec<Vec<Point>>, Vec<Vec<Point>>) = rings.into_iter().partition(|r| ring_area(r) > 0.0);
    match <[Vec<Point>; 1]>::try_from(outers) {
        Ok([outer]) => Some(Region::with_holes(outer, holes)),
        Err(_) => None,
    }
}

/// The areas a pocket on an outline clears, `areas`, with the pieces of
/// each area the outline keeps split, `kept`, joined again into the area
/// they were cut from where every piece of it is cleared, and all from the
/// same start to the same depth: so a pocket that clears a whole area cuts
/// it as it did before it was split. The joined area stands where its first
/// piece stood, with that piece's key; beside each, the keys of the levels
/// it is. Pieces that do not join stay as they are.
pub fn joined_alike(areas: Vec<AreaCut>, kept: &[FlatArea]) -> Vec<(AreaCut, Vec<String>)> {
    let alike = |a: &AreaCut, b: &AreaCut| (a.start - b.start).abs() < 1e-9 && (a.depth - b.depth).abs() < 1e-9;
    let mut out: Vec<(AreaCut, Vec<String>)> = Vec::new();
    let mut taken = vec![false; areas.len()];
    for k in 0..areas.len() {
        if taken[k] {
            continue;
        }
        let area = &areas[k];
        let whole = whole_of(&area.key);
        let group: Vec<usize> = match whole {
            Some(whole) => (k..areas.len()).filter(|&j| !taken[j] && whole_of(&areas[j].key) == Some(whole)).collect(),
            None => vec![k],
        };
        let all = whole.is_some_and(|whole| {
            let of_it = kept.iter().filter(|a| whole_of(&a.key) == Some(whole)).count();
            of_it == group.len() && group.iter().all(|&j| alike(&areas[j], area))
        });
        let joined = if all && group.len() > 1 {
            rejoined(&group.iter().map(|&j| areas[j].region.clone()).collect::<Vec<_>>())
        } else {
            None
        };
        match joined {
            Some(region) => {
                for &j in &group {
                    taken[j] = true;
                }
                let keys = group.iter().map(|&j| areas[j].key.clone()).collect();
                out.push((
                    AreaCut {
                        key: area.key.clone(),
                        region,
                        start: area.start,
                        depth: area.depth,
                        open: group.iter().any(|&j| areas[j].open),
                    },
                    keys,
                ));
            }
            None => {
                taken[k] = true;
                out.push((area.clone(), vec![area.key.clone()]));
            }
        }
    }
    out
}

/// The letters of the levels of an outline, `areas` in the order they are
/// lettered: the highest floor first, `top` saying which are the part's own
/// top. The pieces of one split area are one level as far as the letters
/// go: they share the letter the area takes, so that no other level's
/// letter moves, the first of them, its largest, has it bare ("C"), the
/// others numbered after it ("C1", "C2"). Of a top, the pieces are "Top",
/// "Top-1", "Top-2", and of a second top "Top 2", "Top 2-1": "Top 2" is a
/// second top's already. `letters` gives the `at`th letter, from 0.
pub fn lettered(areas: &[&FlatArea], top: &dyn Fn(&FlatArea) -> bool, letters: fn(usize) -> String) -> Vec<(String, String)> {
    let mut groups: Vec<(Option<&str>, Vec<&FlatArea>)> = Vec::new();
    for area in areas {
        let whole = whole_of(&area.key);
        match groups.iter_mut().find(|(w, _)| whole.is_some() && *w == whole) {
            Some((_, its)) => its.push(area),
            None => groups.push((whole, vec![area])),
        }
    }
    let tops = groups.iter().filter(|(_, its)| top(its[0])).count();
    let mut out = Vec::new();
    for (at, (_, its)) in groups.iter().enumerate() {
        let letter = match at {
            0 if tops > 0 => "Top".to_string(),
            at if at < tops => format!("Top {}", at + 1),
            at => letters(at - tops),
        };
        for (k, area) in its.iter().enumerate() {
            let called = match k {
                0 => letter.clone(),
                k if letter.starts_with("Top") => format!("{letter}-{k}"),
                k => format!("{letter}{k}"),
            };
            out.push((area.key.clone(), called));
        }
    }
    out
}

#[cfg(test)]
mod tests;
