//! The shapes of a part known again once the part is another size.
//!
//! A part scaled has the shapes it had, each larger or smaller about the point
//! that stayed where it was. So the shapes the drawing has are scaled first,
//! with their heights, their levels and the points their keys name
//! ([`carried`]), and then matched to those found of the part at its new size:
//!
//! - **by their keys**, a shape of the same sort seen from the same face,
//!   whose key says the same with every number of it within [`near`]: the
//!   hundredths a key is rounded to are scaled with it, and a curve read finer
//!   has its middle a hair off. Only where one old shape and one new are
//!   each other's one choice;
//! - **the rest as for a new file** ([`match_features`]).
//!
//! The shapes that are in the part come first, and those a step holds that the
//! part had lost already after them, by their keys alone: one that a smaller
//! size left out is found again when the part is as large as before.
//!
//! A shape not found again stays as it was scaled, so that a further scaling
//! goes on from there.

use std::collections::HashMap;

use crate::features::{hundredths, Found, THIN};
use crate::geom::boolean::difference;
use crate::geom::offset::offset;
use crate::geom::{Point, Region};
use crate::matching::{carried_level_map, match_features, match_levels, sort_of};
use crate::model::FLOOR_AREA;
use crate::pieces::whole_of;
use crate::project::{Feature, FlatArea, PlacedModel, Project};
use crate::toolpath::P3;
use crate::turn::shapes::{face_of, lie_of};
use crate::turn::{Lying, SeenFrom};

/// How a part was scaled: as it lay and as it lies, and where the point it was
/// scaled about was and is ([`super::scaled_about`]).
pub struct Scaling<'a> {
    pub before: &'a PlacedModel,
    pub after: &'a PlacedModel,
    pub from: P3,
    pub to: P3,
}

/// The shapes of a part carried to its new size.
#[derive(Debug, Clone, PartialEq)]
pub struct Carried {
    /// The old shapes scaled, in the order given.
    pub shapes: Vec<(Region, Feature)>,
    /// For each old shape, the index of the found shape it is, or none.
    pub matches: Vec<Option<usize>>,
    /// For each old shape, what the keys of its levels are now, each to every
    /// new key of its level: those of the found outline, and for a level not
    /// found again its key scaled, marked [`LOST`] where the outline itself was
    /// found, so that it is no key of a level there. Empty for any shape but an
    /// outline.
    pub levels: Vec<Vec<(String, Vec<String>)>>,
}

/// The shapes `old` of a part of `project`, scaled as `scaling` says and known
/// again among those found of it at its new size. See the module's notes.
pub fn carried(project: &Project, scaling: &Scaling, old: &[(Region, Feature)], found: &[Found]) -> Carried {
    let by = scaling.after.scale / scaling.before.scale;
    let shapes: Vec<(Region, Feature)> = old.iter().map(|(region, feature)| scaled_shape(project, scaling, by, region, feature)).collect();
    let matches = matched(&shapes, found, by);
    let levels = old
        .iter()
        .zip(&shapes)
        .zip(&matches)
        .map(|(((_, was), (_, now)), found_as)| levels_of(was, now, found_as.map(|j| &found[j].feature), by))
        .collect();
    Carried { shapes, matches, levels }
}

/// Where a shape's page has a point of the material as it first lay, X and Y
/// of the page and the height above the bottom it lies on. The face first up
/// and the one underneath are drawn in one frame, the heights of the one
/// underneath counted from the other face.
fn page(project: &Project, seen: SeenFrom, p: P3) -> P3 {
    let size = crate::views::size_of(project);
    let as_lying = |lying: Lying| match lying {
        Lying::Lie(lie) => crate::turn::place::point_as_lying(lie, size, p).unwrap_or(p),
        Lying::Slant(slant) => crate::turn::on_page(slant.rotation(), size, lying.size_in(project))(p),
    };
    match seen {
        SeenFrom::Face(crate::turn::Face::Bottom) => [p[0], p[1], size[2] - p[2]],
        SeenFrom::Face(face) => lie_of(face).map_or(p, |lie| as_lying(Lying::Lie(lie))),
        SeenFrom::Angle(angle) => as_lying(Lying::at(angle)),
    }
}

/// A shape and what it says of itself, `by` times as large about the point the
/// part was scaled about, on the page the shape lies on.
fn scaled_shape(project: &Project, scaling: &Scaling, by: f64, region: &Region, feature: &Feature) -> (Region, Feature) {
    let seen = face_of(&feature.key);
    let (from, to) = (page(project, seen, scaling.from), page(project, seen, scaling.to));
    let point = |p: &Point| [to[0] + (p[0] - from[0]) * by, to[1] + (p[1] - from[1]) * by];
    let ring = |r: &Vec<Point>| r.iter().map(point).collect::<Vec<Point>>();
    // Never below the bottom, which no shape of the part as it lies is.
    let height = |z: f64| (to[2] + (z - from[2]) * by).max(0.0);
    let key = |key: &str| if key.is_empty() { String::new() } else { scaled_key(key, by, scaling.after) };
    let mut now = feature.clone();
    now.key = key(&feature.key);
    now.floor = height(feature.floor);
    now.top = feature.top.map(height);
    now.open = feature.open.map(|v| v * by);
    if let Some(hole) = &mut now.hole {
        hole.diameter *= by;
        hole.tip = hole.tip.map(height);
    }
    if let Some(edge) = &mut now.edge {
        edge.width *= by;
        edge.radius = edge.radius.map(|v| v * by);
    }
    now.areas = feature
        .areas
        .iter()
        .map(|area| FlatArea {
            key: key(&area.key),
            outer: ring(&area.outer),
            holes: area.holes.iter().map(ring).collect(),
            top: area.top.map(height),
            floor: height(area.floor),
            open: area.open,
        })
        .collect();
    // Small enough, two levels come to one key, by which one would be taken for the other.
    for k in 1..now.areas.len() {
        let (before, area) = now.areas.split_at_mut(k);
        let own = area[0].key.clone();
        let mut n = 1;
        while !own.is_empty() && before.iter().any(|other| other.key == area[0].key) {
            n += 1;
            area[0].key = format!("{own}#{n}");
        }
    }
    (Region::with_holes(ring(&region.outer), region.holes.iter().map(ring).collect()), now)
}

/// One piece of a key, from one `/` or `#` to the next.
enum Said<'a> {
    /// Words before `@` and the numbers after it, a point's.
    Point(&'a str, Vec<f64>),
    /// A letter and a length: a hole's width, a bevel's, a rounding's radius.
    Length(&'a str, f64),
    /// How the part stood, of a shape of a slant ([`crate::turn::stands_scaled`]).
    Stands(&'a str),
    /// The number that tells two of one key apart, or any other word.
    Word(&'a str),
}

/// A key taken apart: what stands before the `:`, with it, and the pieces with
/// what parts each from the one before.
fn taken(key: &str) -> (&str, Vec<(&str, Said<'_>)>) {
    let (mark, own) = key.split_at(key.find(':').map_or(0, |at| at + 1));
    let mut pieces = Vec::new();
    let mut from = 0;
    while from < own.len() || pieces.is_empty() {
        let parted = usize::from(from > 0 || own.starts_with(['/', '#']));
        let end = own[from + parted..].find(['/', '#']).map_or(own.len(), |at| from + parted + at);
        let (sign, piece) = own[from..end].split_at(parted);
        let numbers = |text: &str| text.split(',').map(|n| n.parse::<f64>().ok().filter(|v| v.is_finite())).collect::<Option<Vec<f64>>>();
        let said = match piece.split_once('@') {
            _ if sign == "#" => Said::Word(piece),
            Some((word, at)) => numbers(at).map_or(Said::Word(piece), |at| Said::Point(word, at)),
            None if piece.starts_with("up") => Said::Stands(piece),
            None if piece.starts_with(['d', 'w', 'r']) => piece[1..].parse().map_or(Said::Word(piece), |v| Said::Length(&piece[..1], v)),
            None => Said::Word(piece),
        };
        pieces.push((sign, said));
        if end == own.len() {
            break;
        }
        from = end;
    }
    (mark, pieces)
}

/// The key a shape's is once its part is `by` times as large, and placed as
/// `after`: each length and each point it names scaled, written as a key has
/// them.
fn scaled_key(key: &str, by: f64, after: &PlacedModel) -> String {
    let (mark, pieces) = taken(key);
    let mut out = mark.to_string();
    for (sign, piece) in pieces {
        out.push_str(sign);
        match piece {
            Said::Point(word, at) => {
                let at: Vec<String> = at.iter().map(|v| hundredths(v * by)).collect();
                out.push_str(&format!("{word}@{}", at.join(",")));
            }
            Said::Length(letter, v) => out.push_str(&format!("{letter}{}", hundredths(v * by))),
            Said::Stands(piece) => out.push_str(&crate::turn::stands_scaled(piece, by, after)),
            Said::Word(word) => out.push_str(word),
        }
    }
    out
}

/// What of a key is held against another: its words, and its numbers in order.
/// Not the number that tells two of one key apart, nor how the part stood,
/// which is the same of all.
fn compared(key: &str) -> (String, Vec<f64>) {
    let (mark, pieces) = taken(key);
    let (mut words, mut numbers) = (mark.to_string(), Vec::new());
    for (sign, piece) in pieces {
        match piece {
            Said::Point(word, at) => {
                words.push_str(&format!("{sign}{word}@{}", at.len()));
                numbers.extend(at);
            }
            Said::Length(letter, v) => {
                words.push_str(&format!("{sign}{letter}"));
                numbers.push(v);
            }
            Said::Word(word) if sign != "#" => words.push_str(&format!("{sign}{word}")),
            Said::Stands(_) | Said::Word(_) => {}
        }
    }
    (words, numbers)
}

/// How far a number of a key scaled may be from that of the shape found, mm:
/// both were rounded to a hundredth, the old one before it was scaled, and the
/// middle of a curve's area follows how finely the curve was read.
fn near(by: f64) -> f64 {
    0.005 * (by + 1.0) + 0.01 * by.max(1.0)
}

/// For each of `old`, the index of the one of `new` whose key is near its own,
/// where the two are each other's one choice; `may` says of a pair, by index,
/// whether it may be one at all.
fn by_keys(old: &[&str], new: &[&str], by: f64, may: impl Fn(usize, usize) -> bool) -> Vec<Option<usize>> {
    let within = near(by);
    let mut worded: HashMap<String, Vec<(usize, Vec<f64>)>> = HashMap::new();
    for (j, key) in new.iter().enumerate().filter(|(_, key)| !key.is_empty()) {
        let (words, numbers) = compared(key);
        worded.entry(words).or_default().push((j, numbers));
    }
    let mut choice: Vec<Option<usize>> = vec![None; old.len()];
    let mut chosen = vec![0usize; new.len()];
    for (i, key) in old.iter().enumerate().filter(|(_, key)| !key.is_empty()) {
        let (words, numbers) = compared(key);
        let mut fits = Vec::new();
        for (j, other) in worded.get(&words).into_iter().flatten() {
            if numbers.iter().zip(other).all(|(a, b)| (a - b).abs() <= within) && may(i, *j) {
                fits.push(*j);
            }
        }
        for &j in &fits {
            chosen[j] += 1;
        }
        if let [one] = fits[..] {
            choice[i] = Some(one);
        }
    }
    choice.into_iter().map(|j| j.filter(|&j| chosen[j] == 1)).collect()
}

/// For each old shape, scaled, the found shape it is.
fn matched(old: &[(Region, Feature)], found: &[Found], by: f64) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; old.len()];
    let mut taken = vec![false; found.len()];
    let take = |out: &mut [Option<usize>], taken: &mut [bool], pairs: Vec<(usize, usize)>| {
        for (i, j) in pairs {
            if out[i].is_none() && !taken[j] {
                (out[i], taken[j]) = (Some(j), true);
            }
        }
    };
    let keyed = |of: &[usize], left: &[usize]| -> Vec<(usize, usize)> {
        let olds: Vec<&str> = of.iter().map(|&i| old[i].1.key.as_str()).collect();
        let news: Vec<&str> = left.iter().map(|&j| found[j].feature.key.as_str()).collect();
        let same = |i: usize, j: usize| sort_of(&old[of[i]].1) == sort_of(&found[left[j]].feature);
        by_keys(&olds, &news, by, same).into_iter().enumerate().filter_map(|(i, j)| Some((of[i], left[j?]))).collect()
    };
    let left = |taken: &[bool]| (0..found.len()).filter(|&j| !taken[j]).collect::<Vec<_>>();
    let (lost, there): (Vec<usize>, Vec<usize>) = (0..old.len()).partition(|&i| old[i].1.lost);
    let pairs = keyed(&there, &left(&taken));
    take(&mut out, &mut taken, pairs);
    // What the keys did not tell apart, as of a new file.
    let of: Vec<usize> = there.into_iter().filter(|&i| out[i].is_none()).collect();
    if !of.is_empty() {
        let among = left(&taken);
        let olds: Vec<(Region, Feature)> = of.iter().map(|&i| old[i].clone()).collect();
        let news: Vec<Found> = among.iter().map(|&j| found[j].clone()).collect();
        let pairs = match_features(&olds, &news).into_iter().enumerate().filter_map(|(i, j)| Some((of[i], among[j?]))).collect();
        take(&mut out, &mut taken, pairs);
    }
    let pairs = keyed(&lost, &left(&taken));
    take(&mut out, &mut taken, pairs);
    out
}

/// What a key of a level not found again ends in: no key of the core does, which
/// numbers from 2, so that a step that picked the level says it lacks it, at this
/// size and at every other, and never cuts one that comes to the same key.
pub const LOST: &str = "#0";

/// How far the outline of a level read may lie from the part's own, mm, at any
/// size: the reader's triangles (`DEFLECTION` in `web/src/model/reader.ts`), the
/// thinning, and the grid of microns of the merging.
const READ: f64 = 0.01 + THIN + 0.001;

/// Whether the new area `now` reaches nowhere past the old one, `scaled` to its
/// size, by more than reading the two may put between them: the old one's error
/// was made `by` times as large with it. Not by how much larger it is, as for a
/// new file: a round notch grown to ten times is read so much finer that it is
/// the larger by more than a small notch beside a large floor.
fn within_its_own(now: &FlatArea, scaled: &FlatArea, by: f64) -> bool {
    let past = difference(&now.region(), &offset(&[scaled.region()], READ * (1.0 + by)));
    past.iter().map(Region::area).sum::<f64>() <= FLOOR_AREA
}

/// What the keys of an outline's levels are now: `was` the outline as it was,
/// `scaled` it scaled, `found` as the part at its new size has it, if it has.
///
/// A level is known by its key where that tells it, and otherwise only by its
/// height and place: a key that two may be, or that none is near to, is not
/// trusted because it happens to be written the same. A piece of an area split by
/// height is only ever a new area that lies [`within_its_own`].
fn levels_of(was: &Feature, scaled: &Feature, found: Option<&Feature>, by: f64) -> Vec<(String, Vec<String>)> {
    let keyed = was.areas.iter().zip(&scaled.areas).filter(|(was, _)| !was.key.is_empty());
    let Some(found) = found else {
        return keyed.map(|(was, scaled)| (was.key.clone(), vec![scaled.key.clone()])).collect();
    };
    let new = &found.areas;
    let olds: Vec<&str> = scaled.areas.iter().map(|a| a.key.as_str()).collect();
    let news: Vec<&str> = new.iter().map(|a| a.key.as_str()).collect();
    let at = by_keys(&olds, &news, by, |_, _| true);
    // The areas now split, by the keys they would have whole.
    let mut split: Vec<&str> = news.iter().filter_map(|key| whole_of(key)).filter(|whole| !news.contains(whole)).collect();
    split.sort_unstable();
    split.dedup();
    let halved = by_keys(&olds, &split, by, |_, _| true);
    // Under the key the level has now, where its own tells it; the rest under one that is none.
    let renamed: Vec<FlatArea> = scaled
        .areas
        .iter()
        .enumerate()
        .map(|(i, area)| {
            let key = match (at[i], halved[i]) {
                _ if area.key.is_empty() => String::new(),
                (Some(j), _) => news[j].to_string(),
                (None, Some(j)) => split[j].to_string(),
                (None, None) => format!("{}?{i}", taken(&area.key).0),
            };
            FlatArea { key, ..area.clone() }
        })
        .collect();
    let map: HashMap<String, Vec<String>> = carried_level_map(&renamed, new).into_iter().collect();
    let one = match_levels(&renamed, new);
    scaled
        .areas
        .iter()
        .enumerate()
        .filter(|(i, _)| !was.areas[*i].key.is_empty())
        .map(|(i, area)| {
            let keys = if whole_of(&area.key).is_some() {
                one[i].filter(|&j| within_its_own(&new[j], area, by)).map(|j| vec![news[j].to_string()])
            } else {
                map.get(&renamed[i].key).cloned()
            };
            let lost = || vec![format!("{}{LOST}", area.key.trim_end_matches(LOST))];
            (was.areas[i].key.clone(), keys.filter(|keys| !keys.is_empty()).unwrap_or_else(lost))
        })
        .collect()
}
