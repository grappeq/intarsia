//! A part's shapes found anew, when its file changes, matched to the shapes
//! it had (decision 5 of `docs/design/3d-plan.md`): a STEP file exported
//! again numbers its faces anew, so a shape is known again by where it is
//! and what it is.
//!
//! In this order, one to one, each new shape given to one old shape at most,
//! and only ever to one seen from the same face of the material, as its key
//! says ([`crate::turn::shapes::face_of`]), and a level to one of the same
//! face:
//!
//! - **By its key**: the same kind at the same place of the file, of the
//!   same width, where one old shape has the key and one new one. Keys are
//!   a first guess: a file may hold two shapes of one key, which are told
//!   apart as the others are.
//! - **A hole** (a shape with a hole's numbers): by its centre, within half
//!   a millimetre or half its radius, whichever is more, and its radius
//!   within a tenth; the nearest first.
//! - **Any other shape**: of the same kind, an edge of the same side and the
//!   same bevel, rounding or plain, by how much the outlines overlap, the
//!   area they share over the area they cover between them at least
//!   [`SAME_OUTLINE`]; the most first, the nearest floor breaking a tie. A
//!   plain edge is a line at a height: one at the same height first; one at
//!   another only where no new plain edge of its side lies at its height
//!   over where it lay. So a part made thicker on top finds its rims again
//!   higher, and a hole's top rim, the hole counterbored, does not follow the
//!   hole down to the counterbore's floor.
//! - **An edge along part of its rim** only ever an edge along part of its
//!   rim, of the same side and bevel or rounding, whose outline overlaps as
//!   any other's does, and whose band, beside its stretch, shares some of
//!   the old one's: the most shared first. So two bevels on one rim, of one
//!   outline, keep each to its own stretch.
//! - **A plain edge and a bevel or a rounding on the same rim**: an edge
//!   the new file bevels or rounds where it was sharp, or leaves sharp where
//!   it was bevelled or rounded, is the same edge. Of the same side, the
//!   plain edge's top within the bevel's or rounding's height of its top,
//!   and their rings within its width of each other, every corner of each
//!   no farther than that from the other: where the corner was before it
//!   was shaped is where the sharp corner is. After the shapes of one sort,
//!   so that an edge still sharp is its sharp self first.
//!
//! What this lets through, and what it does not:
//!
//! - A pocket `L` long moved along its length by `s` overlaps by
//!   `(L - s) / (L + s)`: it is the same pocket for `s` up to `L / 9`, so
//!   10 mm for one 90 mm long, 2.2 mm for one 20 mm long. A square moved
//!   corner-wise, by `s` along each side, is the same for `s` up to about a
//!   seventeenth of its side. A step then cuts it where it lies now.
//! - A pocket made wider by a tenth of its width is the same, and one made
//!   deeper is the same, cut deeper, which a step says when it is generated
//!   (slice 3.8).
//! - A pocket split in two is neither half: each overlaps by a half at
//!   most. Two pockets of one outline that change places are matched by
//!   place, each step cutting where it cut, to the depth found there now.
//! - A hole 6 mm wide made 7 mm wide is another hole: the step lacks it,
//!   and says so. One 20 mm wide made 21 mm wide is the same hole, and the
//!   drilling says the drill no longer fits when it is built.
//! - Holes of a grid moved by one pitch: each is the hole found where it
//!   lay, by its key; the first is lost and the last is new.
//!
//! The levels an outline keeps, which a step may pick, are matched to the
//! new outline's by [`match_levels`], and a step's picked keys carried to
//! the new ones by [`carried_levels`].

use crate::features::Found;
use crate::geom::boolean::intersection;
use crate::geom::{distance, ring_area, Point, Region};
use crate::project::{Feature, FeatureKind, FlatArea};
use crate::turn::shapes::face_of;

/// The least share of the area two outlines cover between them that they
/// must share to be one shape's.
pub const SAME_OUTLINE: f64 = 0.8;

/// A hole is the same where its radius is within this share of the old.
pub const SAME_RADIUS: f64 = 0.1;

/// A hole is the same where its centre is within this, mm, or half its
/// radius where that is more.
pub const NEAR_CENTRE: f64 = 0.5;

/// What every comparison of the matching gives on the generous side: a
/// thousandth, of a millimetre, of a share, so that a shape at a limit is
/// the same however the part is turned, the last bit of a number aside.
pub const SLACK: f64 = 0.001;

/// A key without the number `features_with` gives a key found twice, which
/// follows the order of the shapes and is no part of what a shape is; of a
/// piece of an area split by height, without the number of the area's
/// key and without its own.
fn bare(key: &str) -> std::borrow::Cow<'_, str> {
    let plain = |key: &str| key.split('#').next().unwrap_or(key).to_string();
    match key.find(crate::pieces::PIECE) {
        Some(at) => std::borrow::Cow::Owned(format!("{}{}", plain(&key[..at]), plain(&key[at..]))),
        None => std::borrow::Cow::Borrowed(key.split('#').next().unwrap_or(key)),
    }
}

/// What a shape is, for matching: shapes of different sorts never match,
/// but a plain edge and a shaped one on the same rim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Sort {
    Hole,
    Area,
    Outline,
    Surface,
    /// Of a side, how it is shaped, and whether along part of its rim
    /// only.
    Edge(crate::project::Side, Profile, bool),
}

/// How an edge is shaped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Profile {
    Bevel,
    Rounding,
    Plain,
}

pub(crate) fn sort_of(feature: &Feature) -> Sort {
    if feature.hole.is_some() {
        return Sort::Hole;
    }
    match feature.kind {
        FeatureKind::Area | FeatureKind::Hole => Sort::Area,
        FeatureKind::Outline => Sort::Outline,
        FeatureKind::Surface => Sort::Surface,
        FeatureKind::Edge => Sort::Edge(
            feature.edge.map_or(crate::project::Side::Outside, |e| e.side),
            match feature.edge {
                Some(e) if e.radius.is_some() => Profile::Rounding,
                Some(e) if crate::edges::is_plain(&e) => Profile::Plain,
                _ => Profile::Bevel,
            },
            feature.edge.is_some_and(|e| e.along.is_some()),
        ),
    }
}

/// Whether two sorts are a plain edge and a bevel or rounding of one side.
fn plain_and_shaped(a: Sort, b: Sort) -> bool {
    match (a, b) {
        (Sort::Edge(s, p, a), Sort::Edge(t, q, b)) => {
            s == t && p != q && (p == Profile::Plain || q == Profile::Plain) && !a && !b
        }
        _ => false,
    }
}

/// For each old shape, in the order given, the index of the new shape it
/// is, or none. See the module's words for how.
pub fn match_features(old: &[(Region, Feature)], new: &[Found]) -> Vec<Option<usize>> {
    let mut found: Vec<Option<usize>> = vec![None; old.len()];
    let mut taken = vec![false; new.len()];
    // By key without its number, where one old shape and one new carry it,
    // and of one sort: a key with siblings on either side, or of two sorts,
    // is left to the outlines to tell apart.
    let once = |key: &str| {
        old.iter().filter(|(_, f)| bare(&f.key) == key).count() == 1
            && new.iter().filter(|n| bare(&n.feature.key) == key).count() == 1
    };
    for (i, (_, feature)) in old.iter().enumerate() {
        let key = bare(&feature.key);
        if !once(&key) {
            continue;
        }
        if let Some(j) = (0..new.len()).find(|&j| {
            !taken[j] && bare(&new[j].feature.key) == key && sort_of(&new[j].feature) == sort_of(feature)
        }) {
            found[i] = Some(j);
            taken[j] = true;
        }
    }
    // The rest, each pair that may be one with how near it is, the best
    // first: a hole by its distance, any other shape by its overlap.
    let olds: Vec<Measured> = old.iter().map(|(r, f)| Measured::of(r, f)).collect();
    let news: Vec<Measured> = new.iter().map(|n| Measured::of(&n.region, &n.feature)).collect();
    // A plain edge is a line at a height: one of the same height first,
    // and one of another only where nothing plain of its side is left at
    // its own height over where it lay.
    let at_its_height = |o: &Measured| {
        news.iter().any(|n| n.sort == o.sort && n.face == o.face && (n.top - o.top).abs() <= SLACK && shared(o, n) > 0.0)
    };
    let mut pairs: Vec<(bool, f64, f64, usize, usize)> = Vec::new();
    for (i, o) in olds.iter().enumerate() {
        if found[i].is_some() {
            continue;
        }
        let plain = matches!(o.sort, Sort::Edge(_, Profile::Plain, _));
        let held = plain && at_its_height(o);
        for (j, n) in news.iter().enumerate() {
            if taken[j] || o.sort != n.sort || o.face != n.face {
                continue;
            }
            let level = !plain || (o.top - n.top).abs() <= SLACK;
            if !level && held {
                continue;
            }
            let floors = (o.floor - n.floor).abs();
            if o.sort == Sort::Hole {
                let (Some(r), Some(rn)) = (o.radius, n.radius) else {
                    continue;
                };
                let apart = distance(o.centre, n.centre);
                if apart <= NEAR_CENTRE.max(r / 2.0) + SLACK && (rn - r).abs() <= SAME_RADIUS * r + SLACK {
                    // Nearer is better: as a score, less is more.
                    pairs.push((level, -apart, -floors, i, j));
                }
            } else if let Some(overlap) = overlap(o, n) {
                // Along part of a rim, by the band of its stretch as well.
                match (&o.band, &n.band) {
                    (Some(a), Some(b)) => {
                        let shared: f64 = intersection(a, std::slice::from_ref(b)).iter().map(Region::area).sum();
                        let share = shared / (a.area() + b.area() - shared);
                        if share > SLACK {
                            pairs.push((level, share, -floors, i, j));
                        }
                    }
                    _ => pairs.push((level, overlap, -floors, i, j)),
                }
            }
        }
    }
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(b.2.total_cmp(&a.2)).then(a.3.cmp(&b.3)).then(a.4.cmp(&b.4)));
    for (_, _, _, i, j) in pairs {
        if found[i].is_none() && !taken[j] {
            found[i] = Some(j);
            taken[j] = true;
        }
    }
    // Then a plain edge and a bevel or rounding on the same rim, the nearest
    // first.
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (i, o) in olds.iter().enumerate() {
        if found[i].is_some() {
            continue;
        }
        for (j, n) in news.iter().enumerate() {
            if !taken[j] && o.face == n.face && plain_and_shaped(o.sort, n.sort) {
                if let Some(apart) = same_rim(o, n) {
                    pairs.push((apart, i, j));
                }
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    for (_, i, j) in pairs {
        if found[i].is_none() && !taken[j] {
            found[i] = Some(j);
            taken[j] = true;
        }
    }
    found
}

/// Of a plain edge and a bevel or rounding of one side, how far apart their
/// rings are, where they are on the same rim: the plain edge's top within
/// the other's height of its top, and every corner of each ring within the
/// other's width of the other ring. None where they are not.
fn same_rim(a: &Measured, b: &Measured) -> Option<f64> {
    let (plain, shaped) = if matches!(a.sort, Sort::Edge(_, Profile::Plain, _)) { (a, b) } else { (b, a) };
    let height = (shaped.top - shaped.floor).max(0.0);
    let width = shaped.width?;
    if !(width.is_finite() && (plain.top - shaped.top).abs() <= height + SLACK) {
        return None;
    }
    let reach = width + SLACK;
    if a.high[0] + reach < b.low[0] || b.high[0] + reach < a.low[0] || a.high[1] + reach < b.low[1] || b.high[1] + reach < a.low[1] {
        return None;
    }
    let mut apart = 0.0f64;
    for (from, to) in [(a, b), (b, a)] {
        for p in &from.region.outer {
            apart = apart.max(to.region.distance_to_boundary(*p));
            if apart > reach {
                return None;
            }
        }
    }
    Some(apart)
}

/// For each of an outline's old areas, in the order given, the index of the
/// new area it is, or none, one to one: the levels a step picked on the
/// outline are those of its new areas, when the part's shapes are worked
/// out anew or its file is replaced and the outline is found again.
///
/// - **By its key**, where one old area and one new have it. A key without
///   its number (`#2`) is not trusted alone, as [`match_features`] does not
///   trust a shape's.
/// - **The rest by their floor and how much they overlap**: of the same
///   floor, within [`SLACK`], and sharing at least [`SAME_OUTLINE`] of the
///   area they cover between them, the most first. A level made deeper is
///   another level: a step that picked it lacks it, and says so, where a
///   shape made deeper is the same shape cut deeper. A step that picked one
///   level of a few did not pick what it was cut to.
///
/// Areas written before version 9 have no key, and are matched by the
/// rest alone.
pub fn match_levels(old: &[FlatArea], new: &[FlatArea]) -> Vec<Option<usize>> {
    let mut found: Vec<Option<usize>> = vec![None; old.len()];
    let mut taken = vec![false; new.len()];
    let once = |key: &str| {
        !key.is_empty()
            && old.iter().filter(|a| bare(&a.key) == key).count() == 1
            && new.iter().filter(|a| bare(&a.key) == key).count() == 1
    };
    for (i, area) in old.iter().enumerate() {
        let key = bare(&area.key);
        if !once(&key) {
            continue;
        }
        if let Some(j) = (0..new.len()).find(|&j| !taken[j] && bare(&new[j].key) == key) {
            found[i] = Some(j);
            taken[j] = true;
        }
    }
    let regions = |areas: &[FlatArea]| -> Vec<Region> { areas.iter().map(FlatArea::region).collect() };
    let (was, now) = (regions(old), regions(new));
    let olds: Vec<Measured> = was.iter().zip(old).map(|(r, a)| Measured::of(r, &level(a.floor))).collect();
    let news: Vec<Measured> = now.iter().zip(new).map(|(r, a)| Measured::of(r, &level(a.floor))).collect();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (i, o) in olds.iter().enumerate() {
        if found[i].is_some() {
            continue;
        }
        for (j, n) in news.iter().enumerate() {
            if taken[j] || (o.floor - n.floor).abs() > SLACK || face_of(&old[i].key) != face_of(&new[j].key) {
                continue;
            }
            if let Some(share) = overlap(o, n) {
                pairs.push((share, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    for (_, i, j) in pairs {
        if found[i].is_none() && !taken[j] {
            found[i] = Some(j);
            taken[j] = true;
        }
    }
    found
}

/// The levels a step picked on an outline, `picked`, as keys of the
/// outline's new areas: each picked key of an old area that
/// [`match_levels`] finds again is the key of the new area it is. A key
/// that no old area has, or of an old area not found again, stays as it
/// is, lost, so that the step says it lacks it. Each once, in the order
/// picked.
///
/// A level whose area is now split by height is every piece of it
/// ([`carried_level_map`]).
pub fn carried_levels(picked: &[String], old: &[FlatArea], new: &[FlatArea]) -> Vec<String> {
    let map = carried_level_map(old, new);
    let mut out: Vec<String> = Vec::new();
    for key in picked {
        let now: Vec<String> = match map.iter().find(|(was, _)| was == key) {
            Some((_, now)) if !now.is_empty() => now.clone(),
            _ => vec![key.clone()],
        };
        for now in now {
            if !now.is_empty() && !out.contains(&now) {
                out.push(now);
            }
        }
    }
    out
}

/// Of each of an outline's old areas with a key, in the order given, the
/// keys of the new areas its level is, as [`match_levels`] finds them; none
/// for one not found again. One to many where the new area is split by
/// height ([`crate::pieces`]):
///
/// - an old area kept whole whose key no new area has, where new pieces of
///   that key are (`{key}/p@...`), is every one of them;
/// - an old area kept whole that is matched to a piece of a new area split
///   is every piece of that area.
///
/// A step that picked the level holds them all, and what was typed or kept
/// for it goes on each ([`carried_tie`]). The other way, never: an old piece
/// is only ever a new area no larger than it was ([`PIECE_GROWTH`]), so that
/// a step that cut one notch does not come to clear its whole floor. Matched
/// to one larger, as its floor whole again, it is found again as none, and
/// the step says it lacks it.
pub fn carried_level_map(old: &[FlatArea], new: &[FlatArea]) -> Vec<(String, Vec<String>)> {
    use crate::pieces::whole_of;
    let found = match_levels(old, new);
    let pieces_of = |whole: &str| -> Vec<String> { new.iter().filter(|a| whole_of(&a.key) == Some(whole)).map(|a| a.key.clone()).collect() };
    old.iter()
        .zip(&found)
        .filter(|(area, _)| !area.key.is_empty())
        .map(|(area, found)| {
            let split = whole_of(&area.key).is_none() && !new.iter().any(|a| a.key == area.key);
            let now = match (found.map(|j| &new[j]), split) {
                (_, true) if !pieces_of(&area.key).is_empty() => pieces_of(&area.key),
                (Some(now), _) if whole_of(&area.key).is_some() => {
                    if no_larger(now, area) { vec![now.key.clone()] } else { Vec::new() }
                }
                (Some(now), _) => match whole_of(&now.key) {
                    Some(whole) => pieces_of(whole),
                    None => vec![now.key.clone()],
                },
                (None, _) => Vec::new(),
            };
            (area.key.clone(), now)
        })
        .collect()
}

/// How much larger than an old piece of a split area the new area it is
/// found again as may be, as a share of the old piece's area: what writing
/// the same outline anew may change of it, and far less than any notch.
pub const PIECE_GROWTH: f64 = 1e-3;

/// Whether the new area `now` is no larger than the old `was`, to
/// [`PIECE_GROWTH`].
fn no_larger(now: &FlatArea, was: &FlatArea) -> bool {
    let (now, was) = (now.region().area(), was.region().area());
    now <= was * (1.0 + PIECE_GROWTH) + crate::model::FLOOR_AREA
}

/// A step's tie carried to an outline's new levels, `map` as
/// [`carried_level_map`] gives it, of the outline shape `shape`: each key
/// it picked, typed ends for and kept as built goes on under every key its
/// level is now, so that a level now split is picked whole and typed alike
/// on each piece. Where two old keys come to one new key with different
/// ends or built heights, that key keeps none of them. A key the map does
/// not carry stays as it is.
pub fn carried_tie(tie: &crate::project::FromModel, shape: u32, map: &[(String, Vec<String>)]) -> crate::project::FromModel {
    use std::collections::BTreeMap;
    let now_of = |key: &String| -> Vec<String> {
        match map.iter().find(|(was, _)| was == key) {
            Some((_, now)) if !now.is_empty() => now.clone(),
            _ => vec![key.clone()],
        }
    };
    fn carried<T: Clone + PartialEq>(typed: &BTreeMap<String, T>, now_of: &dyn Fn(&String) -> Vec<String>) -> BTreeMap<String, T> {
        let mut out: BTreeMap<String, T> = BTreeMap::new();
        let mut clash: Vec<String> = Vec::new();
        for (key, value) in typed {
            for now in now_of(key) {
                match out.get(&now) {
                    Some(was) if was != value => clash.push(now),
                    Some(_) => {}
                    None => {
                        out.insert(now, value.clone());
                    }
                }
            }
        }
        for key in clash {
            out.remove(&key);
        }
        out
    }
    let mut out = tie.clone();
    if let Some(picked) = tie.levels.get(&shape) {
        let mut keys: Vec<String> = Vec::new();
        for key in picked {
            for now in now_of(key) {
                if !keys.contains(&now) {
                    keys.push(now);
                }
            }
        }
        out.levels.insert(shape, keys);
    }
    if let Some(typed) = tie.level_cuts.get(&shape) {
        out.level_cuts.insert(shape, carried(typed, &now_of));
        out.level_cuts.retain(|_, typed| !typed.is_empty());
    }
    if let Some(built) = tie.built_levels.get(&shape) {
        out.built_levels.insert(shape, carried(built, &now_of));
        out.built_levels.retain(|_, built| !built.is_empty());
    }
    out
}

/// What matching asks of a level, as a shape: an area at its floor.
fn level(floor: f64) -> Feature {
    Feature {
        model: 0,
        key: String::new(),
        kind: FeatureKind::Area,
        top: None,
        floor,
        open: None,
        hole: None,
        edge: None,
        lost: false,
        areas: Vec::new(),
    }
}

/// What matching asks of a shape, worked out once.
struct Measured<'a> {
    region: &'a Region,
    sort: Sort,
    /// The face of the material it is seen from, or the direction, by its key:
    /// shapes of two are never one.
    face: crate::turn::SeenFrom,
    floor: f64,
    /// Where its material begins: its top, or its floor where it has none.
    top: f64,
    /// Of an edge, its width.
    width: Option<f64>,
    area: f64,
    low: Point,
    high: Point,
    centre: Point,
    radius: Option<f64>,
    /// Of an edge along part of its rim, its band beside its stretch.
    band: Option<Region>,
}

impl<'a> Measured<'a> {
    fn of(region: &'a Region, feature: &Feature) -> Measured<'a> {
        let (low, high) = region.outer.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(l, h), p| {
            ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])
        });
        Measured {
            region,
            sort: sort_of(feature),
            face: face_of(&feature.key),
            floor: feature.floor,
            top: feature.top.unwrap_or(feature.floor),
            width: feature.edge.map(|e| e.width),
            area: region.area(),
            low,
            high,
            centre: centre_of(&region.outer).unwrap_or([(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]),
            radius: feature.hole.map(|h| h.diameter / 2.0),
            band: feature.edge.and_then(|edge| {
                let stretch = crate::edges::Stretch::of(region, &edge)?;
                stretch
                    .band(region, edge.side, edge.width)
                    .into_iter()
                    .max_by(|a, b| a.area().total_cmp(&b.area()))
            }),
        }
    }
}

/// How much two outlines overlap, the area they share over the area they
/// cover between them, where it is at least [`SAME_OUTLINE`].
fn overlap(a: &Measured, b: &Measured) -> Option<f64> {
    // Asked first what is quick: two outlines of which the smaller is less
    // than so much of the larger, or whose boxes do not meet, cannot.
    let (small, large) = (a.area.min(b.area), a.area.max(b.area));
    if small.is_nan() || small <= 0.0 || small < (SAME_OUTLINE - SLACK) * large {
        return None;
    }
    if a.high[0] < b.low[0] || b.high[0] < a.low[0] || a.high[1] < b.low[1] || b.high[1] < a.low[1] {
        return None;
    }
    let shared = shared(a, b);
    let share = shared / (a.area + b.area - shared);
    (share >= SAME_OUTLINE - SLACK).then_some(share)
}

/// The area two outlines share: none where their boxes do not meet.
fn shared(a: &Measured, b: &Measured) -> f64 {
    if a.high[0] < b.low[0] || b.high[0] < a.low[0] || a.high[1] < b.low[1] || b.high[1] < a.low[1] {
        return 0.0;
    }
    intersection(a.region, std::slice::from_ref(b.region)).iter().map(Region::area).sum()
}

/// The centre of area of a ring. None for a ring of no area.
fn centre_of(ring: &[Point]) -> Option<Point> {
    let a = ring_area(ring);
    if a.abs() < 1e-12 {
        return None;
    }
    let (mut x, mut y) = (0.0, 0.0);
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        let cross = p[0] * q[1] - q[0] * p[1];
        x += (p[0] + q[0]) * cross;
        y += (p[1] + q[1]) * cross;
    }
    Some([x / (6.0 * a), y / (6.0 * a)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::features;
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{band, cap, cap_down};
    use crate::model::Triangle;
    use crate::project::{HoleEnd, HoleShape, PlacedModel, Up};

    fn feature(key: &str, kind: FeatureKind, floor: f64) -> Feature {
        Feature {
            model: 1,
            key: key.into(),
            kind,
            top: Some(10.0),
            floor,
            open: None,
            hole: None,
            edge: None,
            lost: false,
            areas: Vec::new(),
        }
    }

    fn area(key: &str, [x0, y0, x1, y1]: [f64; 4], floor: f64) -> Found {
        Found {
            region: Region::new(rect(x0, y0, x1, y1)),
            feature: feature(key, FeatureKind::Area, floor),
        }
    }

    fn hole(key: &str, at: Point, diameter: f64) -> Found {
        Found {
            region: Region::new(crate::geom::fixtures::circle(at[0], at[1], diameter / 2.0, 64)),
            feature: Feature {
                hole: Some(HoleShape {
                    diameter,
                    end: HoleEnd::Through,
                    angle: None,
                    tip: None,
                }),
                ..feature(key, FeatureKind::Area, 0.0)
            },
        }
    }

    fn old(shapes: &[Found]) -> Vec<(Region, Feature)> {
        shapes.iter().map(|f| (f.region.clone(), f.feature.clone())).collect()
    }

    /// A plate 10 thick, its outline `outer`, with a pocket in its top
    /// down to a floor, or none.
    fn plate(outer: [f64; 4], pocket: Option<([f64; 4], f64)>) -> Vec<Triangle> {
        let [x0, y0, x1, y1] = outer;
        let outer = rect(x0, y0, x1, y1);
        let mut part = band(&outer, 10.0, &outer, 0.0);
        part.extend(cap_down(&outer, 0.0));
        match pocket {
            Some(([a, b, c, d], floor)) => {
                let pocket = rect(a, b, c, d);
                part.extend(band(&outer, 10.0, &pocket, 10.0));
                part.extend(band(&pocket, 10.0, &pocket, floor));
                part.extend(cap(&pocket, floor));
            }
            None => part.extend(cap(&outer, 10.0)),
        }
        part
    }

    const PLATE: [f64; 4] = [0.0, 0.0, 40.0, 30.0];
    const POCKET: [f64; 4] = [10.0, 8.0, 30.0, 22.0];

    fn placed() -> PlacedModel {
        PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up: Up::PlusZ,
            tilt: None,
            scale: 1.0,
            turn: 0.0,
            at: [5.0, 5.0],
            lift: 0.0,
            size: [40.0, 30.0, 10.0],
        }
    }

    /// The old shapes of a part, the new, and what each old one is.
    /// Every shape found, the areas at flat heights the outline keeps among
    /// them, as an older app wrote them, which are matched as any area.
    fn matched(before: &[Triangle], after: &[Triangle]) -> (Vec<Found>, Vec<Found>, Vec<Option<usize>>) {
        let was = crate::features::every_found(before, None, &placed());
        let now = crate::features::every_found(after, None, &placed());
        let found = match_features(&old(&was), &now);
        (was, now, found)
    }

    fn pocket_of(shapes: &[Found]) -> usize {
        shapes
            .iter()
            .position(|f| f.feature.kind == FeatureKind::Area && f.feature.floor < 9.0)
            .unwrap()
    }

    /// A pocket made deeper is the same pocket, now deeper, and one made
    /// wider by a tenth too; one taken out is lost. If this fails, a step
    /// loses its pocket when the model's file is exported again with it
    /// deeper, or keeps cutting a pocket the model no longer has.
    #[test]
    fn a_pocket_deepened_or_widened_is_matched_and_one_removed_is_lost() {
        let before = plate(PLATE, Some((POCKET, 6.0)));
        let (was, now, found) = matched(&before, &plate(PLATE, Some((POCKET, 4.0))));
        let (i, j) = (pocket_of(&was), pocket_of(&now));
        assert_eq!(found[i], Some(j));
        assert_eq!(now[j].feature.floor, 4.0);
        let (was, now, found) = matched(&before, &plate(PLATE, Some(([10.0, 8.0, 32.0, 22.0], 6.0))));
        assert_eq!(found[pocket_of(&was)], Some(pocket_of(&now)));
        let (was, _, found) = matched(&before, &plate(PLATE, None));
        assert_eq!(found[pocket_of(&was)], None);
        // What did not change is the same.
        let outline = was.iter().position(|f| f.feature.kind == FeatureKind::Outline).unwrap();
        assert!(found[outline].is_some());
    }

    /// A part whose file grew on one side keeps, refitted, what did not
    /// change where it lay, for every side up and turned by 37°: the same
    /// keys, the same outlines. If this fails, a part brought anew moves in
    /// the stock, and every step on it cuts beside the part.
    #[test]
    fn a_part_grown_on_one_side_keeps_its_shapes_where_they_lay() {
        let before = plate(PLATE, Some((POCKET, 6.0)));
        let after = plate([-10.0, 0.0, 40.0, 30.0], Some((POCKET, 6.0)));
        for up in [Up::PlusZ, Up::MinusZ, Up::PlusY, Up::MinusY, Up::PlusX, Up::MinusX] {
            for turn in [0.0, 37.0] {
                let was = PlacedModel {
                    up,
                    turn,
                    lift: 1.0,
                    ..placed()
                };
                let now = was.refitted(&before, &after).unwrap();
                assert_eq!((now.up, now.turn, now.lift, now.body), (up, turn, 1.0, None));
                let a = crate::features::every_found(&before, None, &was);
                let b = crate::features::every_found(&after, None, &now);
                let mut kept = 0;
                for f in &a {
                    if let Some(g) = b.iter().find(|g| g.feature.key == f.feature.key) {
                        kept += 1;
                        let (p, q) = (&f.region.outer, &g.region.outer);
                        assert_eq!(p.len(), q.len(), "{up:?} {turn} {}", f.feature.key);
                        assert!(
                            p.iter().zip(q).all(|(p, q)| distance(*p, *q) < 1e-6),
                            "{up:?} {turn} {}",
                            f.feature.key
                        );
                    }
                }
                // Its pocket, on its top; on another side up, what is found
                // is of the part's sides and the box round them, which grew.
                assert!(kept >= 1 || up != Up::PlusZ, "{up:?} {turn} {kept}");
                // The pocket's walls and floor, the same triangles in both
                // files, lie where they lay; in height too, but where the
                // part grew under them.
                let pocket = 4 * 2 + 2 + 4 * 2;
                let (p, q) = (was.place(&before), now.place(&after));
                let grew_under = (0..3).any(|k| (up.stand([1.0, 0.0, 0.0])[k] - [0.0, 0.0, -1.0][k]).abs() < 1e-9);
                for (t, u) in p[pocket..].iter().zip(&q[pocket..]) {
                    for (a, b) in t.iter().zip(u) {
                        assert!(distance([a[0], a[1]], [b[0], b[1]]) < 1e-9, "{up:?} {turn}");
                        assert!((a[2] - b[2]).abs() < 1e-9 || grew_under, "{up:?} {turn}");
                    }
                }
                // Its size the new box's, as it stands.
                let stood: Vec<Triangle> = after.iter().map(|t| t.map(|p| up.stand(p))).collect();
                let (low, high) = crate::model::extent(&stood).unwrap();
                assert!((0..3).all(|k| (now.size[k] - (high[k] - low[k])).abs() < 1e-9));
            }
        }
        // Not grown, nothing moves.
        let same = placed().refitted(&before, &before).unwrap();
        assert_eq!(same, placed());
        assert_eq!(placed().refitted(&before, &[]), None);
    }

    /// A pocket 90 long moved along its length is the same pocket up to a
    /// ninth of its length, and another past it: the edge of "enough". If
    /// this fails, a step follows a pocket that moved further than a ninth
    /// of its length, or loses one that moved less.
    #[test]
    fn a_moved_pocket_is_the_same_up_to_a_ninth_of_its_length() {
        let was = [area("area@a", [0.0, 0.0, 90.0, 20.0], 6.0)];
        for (moved, same) in [(0.0, true), (9.9, true), (10.1, false), (30.0, false)] {
            let now = [area("area@b", [moved, 0.0, 90.0 + moved, 20.0], 6.0)];
            assert_eq!(match_features(&old(&was), &now)[0].is_some(), same, "{moved}");
        }
        // Across its width, 20: up to a ninth of that.
        for (moved, same) in [(2.2, true), (2.3, false)] {
            let now = [area("area@b", [0.0, moved, 90.0, 20.0 + moved], 6.0)];
            assert_eq!(match_features(&old(&was), &now)[0].is_some(), same, "{moved}");
        }
    }

    /// Two pockets of one outline that change places are matched by place,
    /// each to the depth found there now; of two new ones of one outline,
    /// the nearest floor; two of other outlines that change places are both
    /// lost; a pocket split in two is neither half. If this fails, a step
    /// cuts a pocket at another's place, or half a pocket as a whole one.
    #[test]
    fn swapped_and_split_pockets() {
        let was = [area("area@a", [0.0, 0.0, 20.0, 10.0], 6.0), area("area@b", [40.0, 0.0, 60.0, 10.0], 4.0)];
        let now = [area("area@c", [40.0, 0.0, 60.0, 10.0], 6.0), area("area@d", [0.0, 0.0, 20.0, 10.0], 4.0)];
        assert_eq!(match_features(&old(&was), &now), [Some(1), Some(0)]);
        let one = [area("area@a", [0.0, 0.0, 20.0, 10.0], 6.0)];
        let two = [area("area@c", [0.0, 0.0, 20.0, 10.0], 4.0), area("area@d", [0.0, 0.0, 20.0, 10.0], 5.9)];
        assert_eq!(match_features(&old(&one), &two), [Some(1)]);
        let was = [area("area@a", [0.0, 0.0, 20.0, 10.0], 6.0), area("area@b", [40.0, 0.0, 50.0, 10.0], 4.0)];
        let now = [area("area@c", [40.0, 0.0, 60.0, 10.0], 6.0), area("area@d", [0.0, 0.0, 10.0, 10.0], 4.0)];
        assert_eq!(match_features(&old(&was), &now), [None, None]);
        let was = [area("area@a", [0.0, 0.0, 40.0, 20.0], 6.0)];
        let now = [area("area@c", [0.0, 0.0, 19.5, 20.0], 6.0), area("area@d", [20.5, 0.0, 40.0, 20.0], 6.0)];
        assert_eq!(match_features(&old(&was), &now), [None]);
    }

    /// A hole is the same within half a millimetre or half its radius of
    /// where it was and a tenth of its radius: 6 mm made 7 mm is another,
    /// 20 mm made 21 mm the same. If this fails, a drilling drills a hole
    /// of another size without a word, or loses one that barely moved.
    #[test]
    fn a_hole_is_the_same_by_its_centre_and_radius() {
        let was = |d: f64| [hole("hole@a", [10.0, 10.0], d)];
        let now = |at: f64, d: f64| [hole("hole@b", [10.0 + at, 10.0], d)];
        assert_eq!(match_features(&old(&was(6.0)), &now(0.0, 7.0)), [None]);
        assert_eq!(match_features(&old(&was(20.0)), &now(0.0, 21.0)), [Some(0)]);
        assert_eq!(match_features(&old(&was(6.0)), &now(1.4, 6.0)), [Some(0)]);
        assert_eq!(match_features(&old(&was(6.0)), &now(1.6, 6.0)), [None]);
        assert_eq!(match_features(&old(&was(0.8)), &now(0.45, 0.8)), [Some(0)]);
        assert_eq!(match_features(&old(&was(0.8)), &now(0.55, 0.8)), [None]);
        // Never a hole for an area of its outline.
        let area_of = [Found {
            feature: feature("area@b", FeatureKind::Area, 0.0),
            ..hole("x", [10.0, 10.0], 6.0)
        }];
        assert_eq!(match_features(&old(&was(6.0)), &area_of), [None]);
    }

    /// A grid of 20 equal holes, and of 20 equal pockets, moved by one
    /// pitch: each is what is found where it lay; the first is lost. If this
    /// fails, every hole of a grid is taken for its neighbour, and the
    /// steps cut one pitch off.
    #[test]
    fn a_grid_moved_by_one_pitch_is_matched_by_place() {
        let key = |x: f64| format!("hole@{x:.2},10.00,0.00/d6.00");
        let was: Vec<Found> = (0..20).map(|k| hole(&key(10.0 * k as f64), [10.0 * k as f64, 10.0], 6.0)).collect();
        let now: Vec<Found> = (1..21).map(|k| hole(&key(10.0 * k as f64), [10.0 * k as f64, 10.0], 6.0)).collect();
        let found = match_features(&old(&was), &now);
        assert_eq!(found[0], None);
        assert!((1..20).all(|k| found[k] == Some(k - 1)), "{found:?}");
        // The same without keys that say so: by centre, the nearest.
        let bare: Vec<Found> = now
            .iter()
            .enumerate()
            .map(|(k, f)| Found {
                feature: Feature {
                    key: format!("new{k}"),
                    ..f.feature.clone()
                },
                ..f.clone()
            })
            .collect();
        let found = match_features(&old(&was), &bare);
        assert_eq!(found[0], None);
        assert!((1..20).all(|k| found[k] == Some(k - 1)), "{found:?}");
        let pockets = |from: usize| -> Vec<Found> {
            (from..from + 20)
                .map(|k| area(&format!("area@{k}"), [12.0 * k as f64, 0.0, 12.0 * k as f64 + 10.0, 10.0], 6.0))
                .collect()
        };
        let found = match_features(&old(&pockets(0)), &pockets(1));
        assert_eq!(found[0], None);
        assert!((1..20).all(|k| found[k] == Some(k - 1)), "{found:?}");
    }

    /// Two shapes of one key, in the old file and the new, in another order:
    /// told apart by their outlines, not by the order of their keys. If this
    /// fails, two shapes of a part trade places in the steps.
    #[test]
    fn a_key_found_twice_is_not_trusted() {
        let was = [area("area@k", [0.0, 0.0, 10.0, 10.0], 6.0), area("area@k", [20.0, 0.0, 30.0, 10.0], 6.0)];
        let now = [area("area@k", [20.0, 0.0, 30.0, 10.0], 6.0), area("area@k", [0.0, 0.0, 10.0, 10.0], 6.0)];
        assert_eq!(match_features(&old(&was), &now), [Some(1), Some(0)]);
    }

    /// Edges by their side and what they are, and by overlap: an outside
    /// bevel is never an inside one, nor a rounding. If this fails, a
    /// chamfer step takes another edge for its own.
    #[test]
    fn an_edge_is_matched_to_an_edge_of_its_side_and_sort() {
        use crate::project::{EdgeShape, Side};
        let edge = |key: &str, side: Side, rounding: bool| Found {
            region: Region::new(rect(0.0, 0.0, 40.0, 30.0)),
            feature: Feature {
                edge: Some(EdgeShape {
                    side,
                    width: 1.5,
                    angle: (!rounding).then_some(45.0),
                    radius: rounding.then_some(1.5),
                    along: None,
                }),
                ..feature(key, FeatureKind::Edge, 8.5)
            },
        };
        let was = [edge("edge@a", Side::Outside, false)];
        assert_eq!(match_features(&old(&was), &[edge("edge@b", Side::Outside, false)]), [Some(0)]);
        assert_eq!(match_features(&old(&was), &[edge("edge@b", Side::Inside, false)]), [None]);
        assert_eq!(match_features(&old(&was), &[edge("edge@b", Side::Outside, true)]), [None]);
    }

    /// Two bevels along one side of a block's rim, each along its own
    /// stretch, of one outline: matched each to its own, when their keys say
    /// nothing, the block found again a little moved, and either alone; never
    /// to the bevel all round, nor it to them. If this fails, two chamfers
    /// of one rim swap their stretches, or one takes both.
    #[test]
    fn two_bevels_along_one_rim_keep_each_to_its_stretch() {
        use crate::project::{Along, EdgeShape, Side};
        let edge = |key: &str, dx: f64, along: Option<(f64, f64)>| Found {
            region: Region::new(rect(dx, 0.0, 40.0 + dx, 30.0)),
            feature: Feature {
                edge: Some(EdgeShape {
                    side: Side::Outside,
                    width: 1.5,
                    angle: Some(45.0),
                    radius: None,
                    along: along.map(|(from, to)| Along { from, to }),
                }),
                ..feature(key, FeatureKind::Edge, 8.5)
            },
        };
        // From 0 to 15 and from 25 to 40 along the lower side.
        let was = [edge("edge@a#1", 0.0, Some((0.0, 0.375))), edge("edge@a#2", 0.0, Some((0.625, 1.0)))];
        let now = [edge("edge@b#1", 0.3, Some((0.625, 1.0))), edge("edge@b#2", 0.3, Some((0.0, 0.375)))];
        assert_eq!(match_features(&old(&was), &now), [Some(1), Some(0)]);
        assert_eq!(match_features(&old(&was), &now[..1]), [None, Some(0)]);
        // Not the bevel all round, either way.
        let round = [edge("edge@c", 0.0, None)];
        assert_eq!(match_features(&old(&was), &round), [None, None]);
        assert_eq!(match_features(&old(&round), &was), [None]);
        // Nor a plain edge on its rim.
        let plain = Found {
            feature: Feature {
                top: Some(10.0),
                edge: Some(EdgeShape { side: Side::Outside, width: 0.0, angle: None, radius: None, along: None }),
                ..feature("edge@d/plain-out", FeatureKind::Edge, 10.0)
            },
            ..edge("edge@d", 0.0, None)
        };
        assert_eq!(match_features(&old(&was), std::slice::from_ref(&plain)), [None, None]);
    }

    /// An edge of a side on the ring `[x0, y0, x1, y1]`, from `top` down to
    /// `floor`: plain where `shape` is none, else a bevel or a rounding of
    /// that width.
    fn rim(key: &str, side: crate::project::Side, ring: [f64; 4], top: f64, shape: Option<(f64, bool)>) -> Found {
        use crate::project::EdgeShape;
        let edge = match shape {
            None => EdgeShape { side, width: 0.0, angle: None, radius: None, along: None },
            Some((width, rounding)) => EdgeShape {
                side,
                width,
                angle: (!rounding).then_some(45.0),
                radius: rounding.then_some(width),
                along: None,
            },
        };
        let floor = top - shape.map_or(0.0, |(w, _)| w);
        Found {
            region: Region::new(rect(ring[0], ring[1], ring[2], ring[3])),
            feature: Feature {
                top: Some(top),
                edge: Some(edge),
                ..feature(key, FeatureKind::Edge, floor)
            },
        }
    }

    /// A plain edge found again a little moved is the same plain edge; a
    /// plain edge whose rim the new file bevels or rounds is that bevel or
    /// rounding, and back; but not one of the other side, at another
    /// height, or on a rim farther off than the bevel is wide; and an edge
    /// still sharp is its sharp self before a bevel on its rim. If this
    /// fails, a chamfer tied to a sharp rim is lost when the owner bevels it
    /// in the model, or follows the wrong edge.
    #[test]
    fn a_plain_edge_is_matched_again_and_to_a_bevel_or_rounding_on_its_rim() {
        use crate::project::Side;
        let block = [0.0, 0.0, 40.0, 30.0];
        let plain = |key: &str, ring: [f64; 4]| rim(key, Side::Outside, ring, 10.0, None);
        let was = [plain("edge@a/plain-out", block)];
        assert_eq!(match_features(&old(&was), &[plain("edge@b/plain-out", [0.5, 0.0, 40.5, 30.0])]), [Some(0)]);
        for rounding in [false, true] {
            let shaped = rim("edge@b/w1.50", Side::Outside, block, 10.0, Some((1.5, rounding)));
            assert_eq!(match_features(&old(&was), std::slice::from_ref(&shaped)), [Some(0)], "{rounding}");
            assert_eq!(match_features(&old(&[shaped]), &was), [Some(0)], "{rounding}");
        }
        let bevel = |side: Side, ring: [f64; 4], top: f64| rim("edge@b/w1.50", side, ring, top, Some((1.5, false)));
        // Of the other side, 2 higher than the bevel is high, or a rim 2
        // off where the bevel is 1.5 wide: not the same rim.
        assert_eq!(match_features(&old(&was), &[bevel(Side::Inside, block, 10.0)]), [None]);
        assert_eq!(match_features(&old(&was), &[bevel(Side::Outside, block, 13.5)]), [None]);
        assert_eq!(match_features(&old(&was), &[bevel(Side::Outside, [2.0, 0.0, 42.0, 30.0], 10.0)]), [None]);
        // Within its height and its width: the same.
        assert_eq!(match_features(&old(&was), &[bevel(Side::Outside, [1.4, 0.0, 41.4, 30.0], 11.4)]), [Some(0)]);
        // Sharp still, beside a bevel on the same rim: its sharp self.
        let now = [bevel(Side::Outside, block, 10.0), plain("edge@c/plain-out", [0.2, 0.0, 40.2, 30.0])];
        assert_eq!(match_features(&old(&was), &now), [Some(1)]);
        // A bevel and a rounding are still never one.
        let rounded = rim("edge@c/r1.50", Side::Outside, block, 10.0, Some((1.5, true)));
        assert_eq!(match_features(&old(&[bevel(Side::Outside, block, 10.0)]), &[rounded]), [None]);
    }

    /// A plate 40 by 40 by 10 with a round hole right through its middle.
    fn plate_with_hole(diameter: f64) -> Vec<Triangle> {
        let outer = crate::geom::fixtures::circle(0.0, 0.0, 20.0, 64);
        let hole = crate::geom::fixtures::circle(0.0, 0.0, diameter / 2.0, 64);
        let mut part = band(&outer, 10.0, &outer, 0.0);
        part.extend(band(&outer, 10.0, &hole, 10.0));
        part.extend(band(&hole, 10.0, &hole, 0.0));
        part.extend(crate::model::fixtures::inside_out(&band(&outer, 0.0, &hole, 0.0)));
        part
    }

    /// A hole 20 mm wide made 21 mm wide is the same hole, and a drilling
    /// on it with its 20 mm drill says, when built, that the hole comes out
    /// narrower than the model has it; made 19 mm wide, that the drill would
    /// cut into the part. If this fails, a drilling drills a hole of another
    /// size than the model's without a word.
    #[test]
    fn a_hole_made_wider_is_matched_and_the_drilling_says_its_drill_does_not_fit() {
        use crate::build::{build, Part};
        let drilled = |before: f64, after: f64| -> Result<crate::build::Built, Vec<String>> {
            let placed = PlacedModel { at: [10.0, 10.0], ..placed() };
            let was = features(&plate_with_hole(before), &placed).unwrap();
            let now = features(&plate_with_hole(after), &placed).unwrap();
            let found = match_features(&old(&was), &now);
            let i = was.iter().position(|f| f.feature.hole.is_some()).unwrap();
            let j = found[i].expect("the same hole");
            let mut project = crate::project::tests::sample_with_model_shapes();
            project.base.thickness = 10.0;
            let design = project.design.as_mut().unwrap();
            design.models = vec![placed];
            design.regions.retain(|r| r.feature.is_none());
            // The page writes the new shape at the old one's id.
            design.regions.push(crate::project::DesignRegion {
                id: 100,
                color: None,
                layer: 1,
                outer: now[j].region.outer.clone(),
                holes: now[j].region.holes.clone(),
                open: false,
                feature: Some(now[j].feature.clone()),
            });
            let mut step = project.steps.iter().find(|s| s.id == "m-drill").unwrap().clone();
            step.region_ids = vec![100];
            let mut drill = crate::tools::fixtures::end_mill();
            drill.id = "t-drill20".into();
            drill.kind = crate::tools::ToolKind::Drill;
            drill.diameter = before;
            drill.tip_angle = Some(118.0);
            drill.shank_diameter = before;
            project.tools.push(drill);
            if let crate::project::Task::Drill { tool_id, .. } = &mut step.task {
                *tool_id = Some("t-drill20".into());
            }
            project.steps = vec![step];
            build(&project, "m-drill", Part::Pocket)
        };
        let wider = drilled(20.0, 21.0).unwrap();
        assert!(wider.warnings.iter().any(|w| w.contains("is a hole wider than") && w.contains("it comes out 20 mm wide")), "{:?}", wider.warnings);
        let narrower = drilled(20.0, 19.0).unwrap_err();
        assert!(narrower.iter().any(|e| e.contains("it would cut into the part round it")), "{narrower:?}");
    }

    /// A pocket and a groove round it at one floor, keyed alike as
    /// `features_with` keys them, `#2` on the smaller; the groove taken off
    /// in the file, the pocket now carries the bare key: the pocket is the
    /// pocket, and the groove is lost. If this fails, the step that cut the
    /// groove cuts the pocket.
    #[test]
    fn a_key_is_exact_without_its_number_and_only_alone() {
        let ring = |outer: [f64; 4], inner: [f64; 4]| Region {
            outer: rect(outer[0], outer[1], outer[2], outer[3]),
            holes: vec![rect(inner[0], inner[1], inner[2], inner[3]).into_iter().rev().collect()],
        };
        let groove = Found {
            region: ring([0.0, 0.0, 40.0, 40.0], [2.0, 2.0, 38.0, 38.0]),
            feature: feature("area@20.00,20.00,6.00", FeatureKind::Area, 6.0),
        };
        let pocket = area("area@20.00,20.00,6.00#2", [10.0, 10.0, 30.0, 30.0], 6.0);
        let was = [groove, pocket.clone()];
        let now = [Found {
            feature: feature("area@20.00,20.00,6.00", FeatureKind::Area, 6.0),
            ..pocket
        }];
        assert_eq!(match_features(&old(&was), &now), [None, Some(0)]);
        // One key alone on both sides, but of another sort: not by its key.
        let hole_now = [hole("area@20.00,20.00,6.00", [20.0, 20.0], 6.0)];
        assert_eq!(match_features(&old(&was[1..]), &hole_now), [None]);
    }

    fn level(key: &str, [x0, y0, x1, y1]: [f64; 4], floor: f64, open: bool) -> FlatArea {
        FlatArea {
            key: key.into(),
            outer: rect(x0, y0, x1, y1),
            holes: Vec::new(),
            top: Some(10.0),
            floor,
            open,
        }
    }

    /// An outline's levels: by key; the rest by floor and overlap, so that
    /// a level a little moved is the same and one made deeper is not; and
    /// one taken away is lost. If this fails, a step that picked a level
    /// cuts another, or a level made deeper without a word.
    #[test]
    fn levels_are_matched_by_key_then_by_floor_and_overlap() {
        let was = [
            level("area@a", [0.0, 0.0, 20.0, 10.0], 6.0, false),
            level("area@b", [30.0, 0.0, 50.0, 10.0], 4.0, true),
            level("area@c", [60.0, 0.0, 70.0, 10.0], 2.0, false),
            level("area@d", [80.0, 0.0, 90.0, 10.0], 2.0, false),
        ];
        let now = [
            // b moved a millimetre: another key, the same floor.
            level("area@b2", [31.0, 0.0, 51.0, 10.0], 4.0, true),
            // a where it was.
            level("area@a", [0.0, 0.0, 20.0, 10.0], 6.0, false),
            // c made deeper: not c.
            level("area@c2", [60.0, 0.0, 70.0, 10.0], 1.0, false),
        ];
        assert_eq!(match_levels(&was, &now), [Some(1), Some(0), None, None]);
        // Carried: a and b by their new keys, c and d kept, lost; a key no
        // old level had kept too; each once.
        let picked: Vec<String> = ["area@b", "area@a", "area@c", "area@x", "area@a"].map(String::from).into();
        assert_eq!(carried_levels(&picked, &was, &now), ["area@b2", "area@a", "area@c", "area@x"]);
        // Levels written before version 10, with no keys, by floor and
        // overlap alone.
        let bare: Vec<FlatArea> = was.iter().map(|a| FlatArea { key: String::new(), ..a.clone() }).collect();
        assert_eq!(match_levels(&bare, &now), [Some(1), Some(0), None, None]);
        // A key twice on one side is not trusted: by place.
        let twice = [level("area@k", [0.0, 0.0, 10.0, 10.0], 6.0, false), level("area@k#2", [20.0, 0.0, 30.0, 10.0], 6.0, false)];
        let swapped = [level("area@k", [20.0, 0.0, 30.0, 10.0], 6.0, false), level("area@k#2", [0.0, 0.0, 10.0, 10.0], 6.0, false)];
        assert_eq!(match_levels(&twice, &swapped), [Some(1), Some(0)]);
    }

    /// A part's file exported again with its pocket widened and a pocket
    /// added: the levels picked are carried to the new outline's, through
    /// the shapes `features` writes. If this fails, a step loses its levels
    /// each time the part's file is replaced.
    #[test]
    fn the_levels_of_a_part_found_anew_are_carried() {
        let outline_of = |part: &[Triangle]| {
            features(part, &placed())
                .unwrap()
                .into_iter()
                .find(|f| f.feature.kind == FeatureKind::Outline)
                .unwrap()
                .feature
        };
        let before = outline_of(&plate(PLATE, Some((POCKET, 6.0))));
        let after = outline_of(&plate(PLATE, Some(([10.0, 8.0, 31.0, 22.0], 6.0))));
        let key = |f: &Feature, floor: f64| f.areas.iter().find(|a| (a.floor - floor).abs() < 1e-6).unwrap().key.clone();
        assert_ne!(key(&before, 6.0), key(&after, 6.0));
        let picked = vec![key(&before, 6.0)];
        assert_eq!(carried_levels(&picked, &before.areas, &after.areas), [key(&after, 6.0)]);
        // The same file: the same keys.
        assert_eq!(carried_levels(&picked, &before.areas, &before.areas), picked);
        // Made deeper: lost, and kept as it was for the step to say so.
        let deeper = outline_of(&plate(PLATE, Some((POCKET, 5.0))));
        assert_eq!(carried_levels(&picked, &before.areas, &deeper.areas), picked);
        assert!(!deeper.areas.iter().any(|a| a.key == picked[0]));
    }

    /// A hole 4 mm wide moved by exactly half its radius is the same, with
    /// the part turned or not; a hole made a tenth wider too; and a pocket
    /// moved by exactly a ninth of its length. If this fails, a shape at a
    /// limit is the same or not by the last bit of a number, and a turned
    /// part loses what a square one keeps.
    #[test]
    fn a_shape_at_a_limit_is_the_same_however_the_part_is_turned() {
        for turn in [0.0f64, 37.0, 90.0, 123.0] {
            let (s, c) = turn.to_radians().sin_cos();
            let turned = |p: Point| [p[0] * c - p[1] * s, p[0] * s + p[1] * c];
            let was = [hole("hole@a", turned([10.0, 10.0]), 4.0)];
            let moved = [hole("hole@b", turned([11.0, 10.0]), 4.0)];
            assert_eq!(match_features(&old(&was), &moved), [Some(0)], "{turn}");
            let wider = [hole("hole@b", turned([10.0, 10.0]), 4.4)];
            assert_eq!(match_features(&old(&was), &wider), [Some(0)], "{turn}");
            let turned_rect = |r: [f64; 4]| Region::new(rect(r[0], r[1], r[2], r[3]).into_iter().map(turned).collect());
            let pocket = Found {
                region: turned_rect([0.0, 0.0, 90.0, 20.0]),
                feature: feature("area@a", FeatureKind::Area, 6.0),
            };
            let along = Found {
                region: turned_rect([10.0, 0.0, 100.0, 20.0]),
                feature: feature("area@b", FeatureKind::Area, 6.0),
            };
            assert_eq!(match_features(&old(&[pocket]), &[along]), [Some(0)], "{turn}");
        }
    }

    /// An area 60 by 20 at height 6 with a notch in its top wall and one in
    /// its bottom wall, whole under `key`, and split by height into pieces
    /// keyed after it: the notches are its floors, and what lies between them
    /// is a piece too.
    fn notched_floor(key: &str) -> (FlatArea, Vec<FlatArea>) {
        let ring = vec![
            [0.0, 0.0], [40.0, 0.0], [40.0, -3.0], [43.0, -3.0], [43.0, 0.0], [60.0, 0.0],
            [60.0, 20.0], [14.0, 20.0], [14.0, 26.0], [10.0, 26.0], [10.0, 20.0], [0.0, 20.0],
        ];
        let whole = FlatArea { key: key.into(), outer: ring.clone(), holes: Vec::new(), top: Some(10.0), floor: 6.0, open: false };
        let floors = [Region::new(vec![[40.0, -3.0], [43.0, -3.0], [43.0, 0.0], [40.0, 0.0]]), Region::new(vec![[10.0, 20.0], [14.0, 20.0], [14.0, 26.0], [10.0, 26.0]])];
        let pieces = crate::pieces::by_height(&Region::new(ring), &floors, None);
        assert_eq!(pieces.len(), 3);
        let pieces = pieces
            .into_iter()
            .enumerate()
            .map(|(k, p)| FlatArea { key: format!("{key}/p@{k}.00,0.00"), outer: p.outer, holes: p.holes, ..whole.clone() })
            .collect();
        (whole, pieces)
    }

    #[test]
    fn a_level_now_split_by_height_is_carried_to_every_piece() {
        let (whole, pieces) = notched_floor("area@1.00,2.00,3.00");
        let keys: Vec<String> = pieces.iter().map(|p| p.key.clone()).collect();
        let other = level("area@9.00,9.00,9.00", [70.0, 0.0, 80.0, 10.0], 8.0, false);
        let old = vec![other.clone(), whole.clone()];
        let new: Vec<FlatArea> = std::iter::once(other.clone()).chain(pieces.iter().cloned()).collect();
        assert_eq!(
            carried_level_map(&old, &new),
            [(other.key.clone(), vec![other.key.clone()]), (whole.key.clone(), keys.clone())]
        );
        assert_eq!(carried_levels(&[whole.key.clone()], &old, &new), keys);
        assert_eq!(carried_levels(&[other.key.clone(), whole.key.clone()], &old, &new).len(), 4);
        // Under another key, found again by where it is: still every piece.
        let moved = FlatArea { key: "area@1.00,2.50,3.00".into(), ..whole.clone() };
        assert_eq!(carried_level_map(std::slice::from_ref(&moved), &new), [(moved.key.clone(), keys.clone())]);
        // Pieces found again are each their own.
        let again = carried_level_map(&pieces, &pieces);
        assert!(again.iter().all(|(was, now)| now == &vec![was.clone()]));
        // A level not found again carries to none, and stays lost.
        let gone = level("area@5.00,5.00,5.00", [200.0, 0.0, 210.0, 10.0], 2.0, false);
        assert_eq!(carried_level_map(std::slice::from_ref(&gone), &new), [(gone.key.clone(), Vec::new())]);
        assert_eq!(carried_levels(&[gone.key.clone()], std::slice::from_ref(&gone), &new), [gone.key.clone()]);
    }

    /// A pick of a piece is never carried to an area larger than the piece
    /// was: of a floor whole again, the floor's piece, which overlaps it
    /// nearly all, and each notch are found again as none, and the step
    /// says it lacks them. The other way, a level whole to every piece,
    /// stays. If this fails, a step that cut one notch, or the floor
    /// without its notches, comes to clear the floor with its notches.
    #[test]
    fn a_piece_is_never_carried_to_an_area_larger_than_it_was() {
        let (whole, pieces) = notched_floor("area@1.00,2.00,3.00");
        let map = carried_level_map(&pieces, std::slice::from_ref(&whole));
        assert_eq!(map.len(), 3);
        assert!(map.iter().all(|(_, now)| now.is_empty()), "{map:?}");
        // The floor's piece would be matched to the floor whole by where it is.
        assert_eq!(match_levels(&pieces[..1], std::slice::from_ref(&whole)), [Some(0)]);
        for piece in &pieces {
            assert_eq!(carried_levels(std::slice::from_ref(&piece.key), &pieces, std::slice::from_ref(&whole)), [piece.key.clone()]);
        }
        let mut tie = crate::project::FromModel::default();
        tie.levels.insert(13, vec![pieces[1].key.clone()]);
        assert_eq!(carried_tie(&tie, 13, &map).levels[&13], [pieces[1].key.clone()]);
        // Whole to every piece still.
        let keys: Vec<String> = pieces.iter().map(|p| p.key.clone()).collect();
        assert_eq!(carried_levels(std::slice::from_ref(&whole.key), std::slice::from_ref(&whole), &pieces), keys);
    }

    /// A piece found again under another key is that key where it is no
    /// larger, and none where it grew: a notch made wider in the new file
    /// is not the notch picked.
    #[test]
    fn a_piece_found_again_is_carried_only_where_it_did_not_grow() {
        let ring = |to: f64| {
            vec![
                [0.0, 0.0], [40.0, 0.0], [40.0, -3.0], [43.0, -3.0], [43.0, 0.0], [60.0, 0.0],
                [60.0, 20.0], [to, 20.0], [to, 26.0], [10.0, 26.0], [10.0, 20.0], [0.0, 20.0],
            ]
        };
        let keyed = |ring: Vec<Point>, at: &str| -> Vec<FlatArea> {
            let floors = [Region::new(vec![[40.0, -3.0], [43.0, -3.0], [43.0, 0.0], [40.0, 0.0]]), Region::new(vec![[10.0, 20.0], [ring[7][0], 20.0], [ring[7][0], 26.0], [10.0, 26.0]])];
            crate::pieces::by_height(&Region::new(ring), &floors, None)
                .into_iter()
                .enumerate()
                .map(|(k, p)| FlatArea { key: format!("k/p@{k}.{at},0.00"), outer: p.outer, holes: p.holes, top: Some(10.0), floor: 6.0, open: false })
                .collect()
        };
        let (old, new) = (keyed(ring(14.0), "00"), keyed(ring(14.4), "50"));
        assert_eq!((old.len(), new.len()), (3, 3));
        let now = |key: &str| carried_level_map(&old, &new).into_iter().find(|(was, _)| was == key).unwrap().1;
        let notch = |areas: &[FlatArea]| areas.iter().find(|a| a.outer.iter().any(|q| q[1] > 25.0)).unwrap().key.clone();
        let floor = |areas: &[FlatArea]| areas.iter().max_by(|a, b| a.region().area().total_cmp(&b.region().area())).unwrap().key.clone();
        assert_eq!(now(&floor(&old)), [floor(&new)]);
        assert!(now(&notch(&old)).is_empty(), "the notch grew from 24 to 26.4 mm²");
        // Shrunk, it is the piece.
        let back = carried_level_map(&new, &old);
        assert_eq!(back.into_iter().find(|(was, _)| *was == notch(&new)).unwrap().1, [notch(&old)]);
    }

    #[test]
    fn a_piece_is_known_by_its_key_without_the_numbers() {
        let (_, pieces) = notched_floor("area@1.00,2.00,3.00");
        let numbered: Vec<FlatArea> = pieces
            .iter()
            .map(|p| FlatArea { key: p.key.replace("/p@", "#2/p@"), ..p.clone() })
            .collect();
        assert_eq!(match_levels(&numbered, &pieces), [Some(0), Some(1), Some(2)]);
        assert_eq!(bare("area@1.00#2/p@3.00,4.00#3"), "area@1.00/p@3.00,4.00");
        assert_eq!(bare("area@1.00#2"), "area@1.00");
    }

    #[test]
    fn what_was_typed_for_a_level_now_split_goes_on_each_piece() {
        use crate::project::{FromModel, LevelEnds};
        let (whole, pieces) = notched_floor("k");
        let keys: Vec<String> = pieces.iter().map(|p| p.key.clone()).collect();
        let ends = LevelEnds { start: Some(1.0), depth: Some(5.0) };
        let mut tie = FromModel::default();
        tie.levels.insert(13, vec!["k".into(), "x".into()]);
        tie.levels.insert(14, vec!["k".into()]);
        tie.level_cuts.insert(13, [("k".to_string(), ends), ("x".to_string(), ends)].into());
        tie.built_levels.insert(13, [("k".to_string(), [1.0, 5.0])].into());
        let map = carried_level_map(std::slice::from_ref(&whole), &pieces);
        let carried = carried_tie(&tie, 13, &map);
        let mut picked = keys.clone();
        picked.push("x".into());
        assert_eq!(carried.levels[&13], picked);
        assert_eq!(carried.levels[&14], ["k"], "another outline's keys are its own");
        for key in &keys {
            assert_eq!(carried.level_cuts[&13][key], ends);
            assert_eq!(carried.built_levels[&13][key], [1.0, 5.0]);
        }
        assert_eq!(carried.level_cuts[&13]["x"], ends);
        assert!(!carried.level_cuts[&13].contains_key("k"));
        // Two levels come to one with different ends: it keeps neither.
        let two = vec![("a".to_string(), vec!["n".to_string()]), ("b".to_string(), vec!["n".to_string()])];
        let mut tie = FromModel::default();
        tie.level_cuts.insert(13, [("a".to_string(), ends), ("b".to_string(), LevelEnds { start: None, depth: Some(2.0) })].into());
        assert!(carried_tie(&tie, 13, &two).level_cuts.is_empty());
    }
}
