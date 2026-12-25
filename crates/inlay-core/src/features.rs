//! The shapes of a model's part, found from its triangles once it is placed:
//! what the app writes into the drawing for steps to cut, each with the
//! heights it lies between and a key that says which feature of the part it
//! is.
//!
//! What is found, from [`Model`] as it is:
//!
//! - **The outline**, its outer edge alone, its floor at the part's bottom,
//!   keeping the part's **areas** at its flat heights that lie within it
//!   ([`FlatArea`]): for each flat height and each area there that holds a
//!   floor at that height, everything of the part at or below the height
//!   inside the walls that rise above it, so with whatever is deeper inside
//!   it and with the ways right through it filled, islands kept as its
//!   holes, within the outline. An area with no floor at its height, the
//!   opening of a deeper pocket or of a way through, is none. The areas are
//!   no shapes of the drawing: a pocket on the outline clears them all.
//!   A way through the outline is a shape of its own: a contour of the
//!   outline that ran round each window too would cut what was not chosen,
//!   and cut it again, in air and with tabs that hold nothing, when it was.
//! - **Each way right through the part** as an area whose floor is the part's
//!   bottom. A round one says so, with its diameter.
//! - **Each round hole with a flat floor**, as an area at its floor with the
//!   hole's numbers, and each round hole ending in a point.
//! - **Each edge** with a bevel or a rounding all round, and each plain edge,
//!   sharp all round at one height, its top and its floor the height of its
//!   line ([`crate::edges`]).
//! - **Each group of sloped or curved faces** that hang together, where the
//!   part's faces are given, as a shape of kind `surface`: what of it is seen
//!   from above, its top its highest point and its floor its lowest
//!   ([`crate::edges::Surface`]). A flat cut to its floor would cut into the
//!   part: only a pocket down to the part takes one, and clears beside it
//!   and over it level by level.
//!
//! Each starts where the material above it is gone: at the floor of the smallest
//! area found at a higher height that holds it, or, where none does, at the
//! stock's surface, as the outline always does; a surface starts at its own
//! highest point. A floor that meets a fillet or a drafted wall ends at the
//! slope's foot, and the area at the next flat height above takes in the
//! slope: a pocket on the flat levels leaves the slope's material standing,
//! which is safe, but is not the model.

use crate::geom::boolean::{difference, intersection};
use crate::geom::offset::total_area;
use crate::geom::simplify::simplify;
use crate::geom::{distance, ring_area, Point, Region, Ring};
use crate::holes::{End, PartFace, Placing};
use crate::model::{self, Model, Triangle, FLOOR_AREA, LEVEL};
use crate::project::{EdgeShape, Feature, FeatureKind, FlatArea, HoleEnd, HoleShape, PlacedModel};
use crate::toolpath::P3;

/// How far a written shape's outline may lie from the one found, mm. A
/// part's shapes are sent whole with every call to the core and kept for
/// undo: a curve in thousands of points is kept in a few hundred.
pub const THIN: f64 = 0.002;

/// A way through the part is round when its outline lies within this of a
/// circle round its centre of area, mm, or within [`ROUND_PART`] of the
/// circle's radius where that is more. A circle as the reader gives it, in
/// straight pieces no more than a tenth of a radian round, lies within
/// 0.125% of its radius; a square lies 20% off, and a polygon of 22 equal
/// sides or fewer more than 1%.
pub const ROUND: f64 = 0.01;

/// See [`ROUND`].
pub const ROUND_PART: f64 = 0.01;

/// One shape of a part, as it is to be written into the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Where it lies in the stock seen from above, mm from the stock's lower
    /// left corner: its outer ring counter-clockwise, its holes clockwise,
    /// thinned by [`THIN`].
    pub region: Region,
    /// Which feature of the part it is, and the heights it lies between,
    /// mm above the stock's bottom.
    pub feature: Feature,
}

/// A shape while it is found, before it is thinned and given its key.
struct Shape {
    region: Region,
    kind: FeatureKind,
    floor: f64,
    top: Option<f64>,
    open: bool,
    hole: Option<HoleShape>,
    edge: Option<EdgeShape>,
    /// Where it lies on the part itself, which the key is taken from.
    on_the_part: Vec<Region>,
    /// Of an edge along part of a rim: the ends and the middle of its
    /// stretch, placed on its ring once that is thinned.
    stretch: Option<[Point; 3]>,
    /// Of an area at a flat height: its real floors, the part's flat faces
    /// at that height seen from above, within it (see [`crate::pieces`]).
    floors: Vec<Region>,
}

/// The shapes of a part, largest first, so that inner shapes are drawn last
/// and take the clicks. `triangles` are those of the model's file, or of
/// the body of it that is placed, in the file's own axes; `placed` says how
/// the part lies in the stock, and its id is each shape's `model`.
///
/// Fails, in words, for a placing that a project would refuse, and a part
/// that reaches higher than a shape's heights may be. A part without
/// triangles, or of triangles that are not numbers, has no shapes.
pub fn features(triangles: &[Triangle], placed: &PlacedModel) -> Result<Vec<Found>, String> {
    features_with(triangles, None, placed).map(|found| found.shapes)
}

/// A part's shapes, and what was found of it that is no shape, in words.
#[derive(Debug, Clone, PartialEq)]
pub struct Features {
    pub shapes: Vec<Found>,
    /// Holes that open downward, lie closed inside the part, are at an
    /// angle to upright or end where their bottom cannot be read; faces
    /// that do not fit the triangles. Each a sentence.
    pub notes: Vec<String>,
    /// How much of the part's faces cannot be reached from above, mm²: 0
    /// without faces.
    pub unreached: f64,
}

/// As [`features`], with the faces of the part's file where the reader gave
/// them, as `docs/formats.md` writes them, of the same triangles: its round
/// holes are then told apart by how they end (see [`crate::holes`]). A hole
/// right through and one with a flat floor give `hole` to the area that is
/// its circle, the diameter its cylinder's; one that ends in a point is a
/// shape of its own, of kind `hole`. Faces that do not fit the triangles
/// are left aside, and said to be. Without faces, what [`features`] gives.
///
/// The keys are as without faces: what faces add is written after them, so
/// that a part's shapes keep their numbers when they are written anew.
pub fn features_with(
    triangles: &[Triangle],
    faces: Option<&[PartFace]>,
    placed: &PlacedModel,
) -> Result<Features, String> {
    let Every { found, open, floors, mut notes, unreached, bottom, extent } = every_shape(triangles, faces, placed)?;
    let (kept, not_split) = kept_on_outlines(found, &open, &floors, bottom, placed, extent, true);
    if not_split > 0 {
        notes.push(crate::pieces::not_split_note(not_split));
    }
    let shapes = refused(kept, &mut notes);
    Ok(Features {
        shapes,
        notes,
        unreached,
    })
}

/// As [`features`], with no area split by height: each area the outline
/// keeps whole, as before areas were split, for tests that compare the two.
#[cfg(test)]
pub(crate) fn features_unsplit(triangles: &[Triangle], placed: &PlacedModel) -> Vec<Found> {
    let Every { found, open, floors, mut notes, bottom, extent, .. } = every_shape(triangles, None, placed).unwrap();
    refused(kept_on_outlines(found, &open, &floors, bottom, placed, extent, false).0, &mut notes)
}

/// Every shape [`features_with`] finds of a part, its areas at flat heights
/// shapes of their own as the outline keeps them: for tests of how they are
/// found.
#[cfg(test)]
pub(crate) fn every_found(
    triangles: &[Triangle],
    faces: Option<&[PartFace]>,
    placed: &PlacedModel,
) -> Vec<Found> {
    every_shape(triangles, faces, placed).unwrap().found
}

/// Every shape found of a part, its areas at flat heights among them,
/// before the outline keeps them: see [`every_shape`].
struct Every {
    found: Vec<Found>,
    /// Of each shape, whether it runs out to the part's edge.
    open: Vec<bool>,
    /// Of each shape, its real floors where it is an area at a flat height.
    floors: Vec<Vec<Region>>,
    notes: Vec<String>,
    unreached: f64,
    /// The part's bottom, mm above the stock's.
    bottom: f64,
    /// The part's own box as it stands, by which a point of it is put back in
    /// the axes of the model's file, which keys are taken in: see
    /// [`PlacedModel::unplace`].
    extent: (P3, P3),
}

/// What [`features_with`] finds, every area at a flat height a shape of
/// its own as the outline is to keep it.
fn every_shape(
    triangles: &[Triangle],
    faces: Option<&[PartFace]>,
    placed: &PlacedModel,
) -> Result<Every, String> {
    let given = triangles.len();
    placed.validate()?;
    let triangles: Vec<Triangle> = triangles
        .iter()
        .filter(|t| t.iter().flatten().all(|v| v.is_finite()))
        .copied()
        .collect();
    let none = || Every {
        found: Vec::new(),
        open: Vec::new(),
        floors: Vec::new(),
        notes: Vec::new(),
        unreached: 0.0,
        bottom: 0.0,
        extent: ([0.0; 3], [0.0; 3]),
    };
    let Some(extent) = placed.own_box(&triangles) else {
        return Ok(none());
    };
    let part = placed.place(&triangles);
    let Some((low, high)) = model::extent(&part) else {
        return Ok(none());
    };
    if high[2] > PlacedModel::MOST_LENGTH {
        return Err(format!(
            "\"{}\" reaches more than {} mm above the stock's bottom.",
            placed.name,
            PlacedModel::MOST_LENGTH
        ));
    }
    let bottom = low[2];
    let model = Model::new(&part);
    let ground = model.footprint();

    // From the top down, so that the areas round each are found before it.
    // Each within the part: the waste beside it is the step's to take.
    let mut shapes: Vec<Shape> = Vec::new();
    for (height, floors) in model.flat_floors().into_iter().rev() {
        // A floor at the part's bottom is a part of no thickness there: a
        // cut to it would go right through the part.
        if height <= bottom + LEVEL {
            continue;
        }
        let mut here = Vec::new();
        for area in model.areas_at(height, 0.0) {
            let floor = intersection(&area.region, &floors);
            if total_area(&floor) < FLOOR_AREA {
                continue;
            }
            let on_the_part = vec![area.region.clone()];
            here.push(Shape {
                top: lying_in(&shapes, &floor),
                region: area.region,
                kind: FeatureKind::Area,
                floor: height,
                open: area.open,
                hole: None,
                edge: None,
                on_the_part,
                stretch: None,
                floors: floor,
            });
        }
        shapes.extend(here);
    }

    let ways: Vec<Region> = ground
        .iter()
        .flat_map(|region| difference(region, model.outline()))
        .collect();
    // A round way through a tilted part whose wall leans is no hole: drilled
    // upright, it would leave the hole's axis.
    let mut leaning: Vec<String> = Vec::new();
    let mut round_way = |way: &Region| -> Option<f64> {
        let diameter = round(way)?;
        if placed.tilt.is_some() {
            let lean = lean_of_wall(&part, way);
            if lean > crate::holes::upright_within(placed) {
                leaning.push(crate::holes::leaning(diameter / 2.0, lean, centre_or_middle(way)));
                return None;
            }
        }
        Some(diameter)
    };
    let ways: Vec<Shape> = model::thick(&ways)
        .into_iter()
        .filter(|way| way.area() >= FLOOR_AREA)
        .map(|way| Shape {
            top: lying_in(&shapes, std::slice::from_ref(&way)),
            kind: FeatureKind::Area,
            floor: bottom,
            open: false,
            hole: round_way(&way).map(|diameter| HoleShape {
                diameter,
                end: HoleEnd::Through,
                angle: None,
                tip: None,
            }),
            edge: None,
            on_the_part: vec![way.clone()],
            stretch: None,
            floors: Vec::new(),
            region: way,
        })
        .collect();
    shapes.extend(ways);

    // The holes the faces tell apart. Faces that do not fit the triangles,
    // as those of another reading of the file or damaged, are left aside.
    // No faces at all, as of a part read from a mesh, are none.
    let mut notes: Vec<String> = Vec::new();
    let faces = faces.filter(|faces| !faces.is_empty()).filter(|faces| {
        let fits = triangles.len() == given && crate::holes::fit(faces, given);
        if !fits {
            notes.push(
                "The part's faces do not fit its triangles, so its holes are told from its triangles alone."
                    .into(),
            );
        }
        fits
    });
    let (holes, seen) = match (faces, Placing::of(placed, &triangles)) {
        (Some(faces), Some(placing)) => {
            let reading = crate::holes::Reading::new(&part, faces, &placing, bottom);
            let (holes, said) = crate::holes::holes_in(&reading);
            notes.extend(said);
            let seen = crate::edges::edges_in(&reading);
            notes.extend(seen.notes.iter().cloned());
            (holes, seen)
        }
        // With faces, a hole that leans is named by its cylinder.
        _ => {
            notes.append(&mut leaning);
            (Vec::new(), crate::edges::Seen::default())
        }
    };
    // Each level edge with a bevel or a rounding all round: a shape of its
    // own, from the height of the top it is shaped from to its foot. The
    // plain edges come after the holes, below.
    // One along part of a rim is keyed by its band, so that two on one rim
    // have keys of their own.
    for edge in &seen.edges {
        shapes.push(Shape {
            region: edge.region.clone(),
            kind: FeatureKind::Edge,
            floor: edge.floor,
            top: Some(edge.top),
            open: false,
            hole: None,
            edge: Some(edge.edge),
            on_the_part: vec![edge.stretch.as_ref().map_or(&edge.region, |s| &s.band).clone()],
            stretch: edge.stretch.as_ref().map(|s| s.ends),
            floors: Vec::new(),
        });
    }
    // A hole ending in a point: a shape of its own, the circle measured on
    // its wall's triangles, from the floor of the area it lies in.
    for hole in &holes {
        let End::Point { tip, angle } = &hole.end else {
            continue;
        };
        let circle = Region::new(
            (0..64)
                .map(|k| {
                    let a = k as f64 / 64.0 * std::f64::consts::TAU;
                    [
                        hole.centre[0] + hole.radius * a.cos(),
                        hole.centre[1] + hole.radius * a.sin(),
                    ]
                })
                .collect(),
        );
        shapes.push(Shape {
            top: lying_in(&shapes, std::slice::from_ref(&circle)),
            kind: FeatureKind::Hole,
            floor: hole.floor,
            open: false,
            hole: Some(HoleShape {
                diameter: hole.diameter,
                end: HoleEnd::Point,
                angle: Some(*angle),
                tip: Some(*tip),
            }),
            edge: None,
            on_the_part: vec![circle.clone()],
            stretch: None,
            floors: Vec::new(),
            region: circle,
        });
    }
    // Each plain edge, sharp all round: a shape of its own, of no width, at
    // the height of its line. After the holes ending in a point, which begin
    // at the floor of the smallest shape found before them that holds them:
    // a plain edge is not one they begin at.
    for edge in &seen.plain {
        shapes.push(Shape {
            region: edge.region.clone(),
            kind: FeatureKind::Edge,
            floor: edge.floor,
            top: Some(edge.top),
            open: false,
            hole: None,
            edge: Some(edge.edge),
            on_the_part: vec![edge.region.clone()],
            stretch: None,
            floors: Vec::new(),
        });
    }
    // Each group of sloped or curved faces that hang together: a shape of its
    // own, seen from above, from its highest point to its lowest. After the
    // holes, which begin at the floor of the smallest shape found before them
    // that holds them: a surface is not one they begin at.
    for surface in &seen.surfaces {
        shapes.push(Shape {
            region: surface.region.clone(),
            kind: FeatureKind::Surface,
            floor: surface.floor,
            top: Some(surface.top),
            open: false,
            hole: None,
            edge: None,
            on_the_part: vec![surface.region.clone()],
            stretch: None,
            floors: Vec::new(),
        });
    }

    // The outer edge alone: the ways through are shapes of their own.
    shapes.extend(model.outline().iter().map(|region| Shape {
        region: Region::new(region.outer.clone()),
        kind: FeatureKind::Outline,
        floor: bottom,
        top: None,
        open: false,
        hole: None,
        edge: None,
        on_the_part: vec![Region::new(region.outer.clone())],
        stretch: None,
        floors: Vec::new(),
    }));

    // Largest first. A key found twice is told apart by the order. A plain
    // edge comes after the shape of its own ring, as the outline or a hole,
    // whose area the outline's union, on a grid of microns, may leave a
    // hair short of the ring's: after any shape up to a hundredth smaller
    // than it. The other shapes keep their order among themselves.
    let size = |s: &Shape| {
        let plain = s.edge.as_ref().is_some_and(crate::edges::is_plain);
        s.region.area() * if plain { 0.99 } else { 1.0 }
    };
    shapes.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let mut keys: Vec<String> = Vec::with_capacity(shapes.len());
    // An edge along part of a rim whose stretch cannot be placed on its ring
    // thinned is no shape: cut all round, it would bevel what the part has
    // sharp.
    let mut unplaced = 0usize;
    let shapes: Vec<(Shape, Region, Option<EdgeShape>)> = shapes
        .into_iter()
        .filter_map(|shape| {
            let region = thinned(&shape.region);
            let edge = match (shape.edge, shape.stretch) {
                (Some(edge), Some(ends)) => match along_on(&region.outer, ends) {
                    Some(along) => Some(EdgeShape { along: Some(along), ..edge }),
                    None => {
                        unplaced += 1;
                        return None;
                    }
                },
                (edge, _) => edge,
            };
            Some((shape, region, edge))
        })
        .collect();
    if unplaced > 0 {
        let said = crate::edges::edge_in_part(seen.in_part);
        notes.retain(|n| *n != said);
        notes.push(crate::edges::edge_in_part(seen.in_part + unplaced));
    }
    let found = shapes
        .into_iter()
        .map(|(shape, region, edge)| {
            let key = key_of(&shape, placed, extent);
            let taken = keys.iter().filter(|k| **k == key).count();
            keys.push(key.clone());
            let key = if taken == 0 {
                key
            } else {
                format!("{key}#{}", taken + 1)
            };
            let found = Found {
                region,
                feature: Feature {
                    model: placed.id,
                    key,
                    kind: shape.kind,
                    top: shape.top,
                    floor: shape.floor,
                    open: None,
                    hole: shape.hole,
                    edge,
                    lost: false,
                    areas: Vec::new(),
                },
            };
            (found, (shape.open, shape.floors))
        })
        .collect::<Vec<(Found, (bool, Vec<Region>))>>();
    // A hole right through, or with a flat floor, on the area that is its
    // circle at its floor, with the diameter of its cylinder, which is exact
    // where the triangles' is not. Not on another: a counterbore's disc
    // takes its own hole, and the hole below it its own. One that opens at
    // its bottom is through where the triangles' way through the part is
    // its circle: a hole with a chamfered or rounded exit, into a recess
    // open underneath, through a plate on feet; its bottom is not given
    // where it is not.
    let (mut found, opens): (Vec<Found>, Vec<(bool, Vec<Region>)>) = found.into_iter().unzip();
    let (opens, floors): (Vec<bool>, Vec<Vec<Region>>) = opens.into_iter().unzip();
    let mut open: Vec<(crate::geom::Point, &str)> = Vec::new();
    for hole in &holes {
        let (end, floor) = match &hole.end {
            End::Through | End::Open(_) => (HoleEnd::Through, bottom),
            End::Flat => (HoleEnd::Flat, hole.floor),
            End::Point { .. } => continue,
        };
        let circle = std::f64::consts::PI * hole.radius * hole.radius;
        let matches = |f: &Found| {
            f.feature.kind == FeatureKind::Area
                && (f.feature.floor - floor).abs() <= 1e-3
                && f.region.holes.is_empty()
                && (f.region.area() - circle).abs() <= 0.02 * circle
                && centre_of(&f.region.outer)
                    .is_some_and(|(at, _)| distance(at, hole.centre) <= 0.05)
        };
        match found.iter_mut().find(|f| matches(f)) {
            Some(area) => {
                area.feature.hole = Some(HoleShape {
                    diameter: hole.diameter,
                    end,
                    angle: None,
                    tip: None,
                })
            }
            None => {
                if let End::Open(said) = &hole.end {
                    if !open.iter().any(|(at, _)| distance(*at, hole.centre) <= 0.01) {
                        open.push((hole.centre, said));
                    }
                }
            }
        }
    }
    notes.extend(open.into_iter().map(|(_, said)| said.to_string()));
    Ok(Every {
        found,
        open: opens,
        floors,
        notes,
        unreached: seen.unreached,
        bottom,
        extent,
    })
}

/// The shapes as they are written: each area at a flat height kept by the
/// outline it lies in, cut to it, and no shape of its own; a round hole with
/// a flat floor both. `open` says of each shape whether it runs out to the
/// part's edge, `floors` of an area its real floors. Keys are given before,
/// so that a shape's key is the same whether the areas are shapes or not.
///
/// Each area the outline keeps has the key of the area it is, where that
/// lies in the outline in one piece, as it does but where two bodies meet.
/// Where it is cut in several, each piece has the key of an area found at
/// its own centre of area. A key that another area of the outline has
/// already is told apart by a number, as [`every_shape`] tells keys apart.
///
/// An area whose real floors lie apart is kept as pieces, cut by height
/// ([`crate::pieces`]). An outline whose areas, so split, would be more
/// than the project's file takes ([`Feature::MOST_AREAS`],
/// [`Feature::MOST_AREA_POINTS`]) keeps them each whole: its floors apart
/// are not levels of their own, and the outline is not refused for them.
///
/// Beside the shapes, how many areas whose floors lie apart are kept whole
/// all the same: those that could not be cut into their floors, and those
/// of an outline kept whole for the file's caps or for the length of a key.
fn kept_on_outlines(
    found: Vec<Found>,
    open: &[bool],
    floors: &[Vec<Region>],
    bottom: f64,
    placed: &PlacedModel,
    extent: (P3, P3),
    split: bool,
) -> (Vec<Found>, usize) {
    kept_within(found, open, floors, bottom, placed, extent, split, (Feature::MOST_AREAS, Feature::MOST_AREA_POINTS))
}

/// [`kept_on_outlines`], with `most` the most areas an outline keeps and
/// the most points they have together, past which its areas are kept whole.
#[allow(clippy::too_many_arguments)]
fn kept_within(
    found: Vec<Found>,
    open: &[bool],
    floors: &[Vec<Region>],
    bottom: f64,
    placed: &PlacedModel,
    extent: (P3, P3),
    split: bool,
    most: (usize, usize),
) -> (Vec<Found>, usize) {
    let flat = |f: &Found| f.feature.kind == FeatureKind::Area && f.feature.floor > bottom + LEVEL;
    let no_floors = Vec::new();
    let areas: Vec<(&Found, bool, &Vec<Region>)> = found
        .iter()
        .zip(open)
        .enumerate()
        .filter(|(_, (f, _))| flat(f))
        .map(|(k, (f, open))| (f, *open, floors.get(k).unwrap_or(&no_floors)))
        .collect();
    // The areas an outline keeps, split by height or not; how many of them
    // were split, and how many whose floors lie apart could not be.
    let kept_by = |outline: &Found, split: bool| -> (Vec<FlatArea>, usize, usize) {
        let within = std::slice::from_ref(&outline.region);
        let mut keys: Vec<String> = Vec::new();
        let mut kept = Vec::new();
        let (mut cut, mut not_cut) = (0, 0);
        let untaken = |key: &str, keys: &[String]| {
            (1..)
                .map(|n| if n == 1 { key.to_string() } else { format!("{key}#{n}") })
                .find(|k| !keys.contains(k))
                .expect("a key not taken")
        };
        for (area, open, floors) in &areas {
            let pieces: Vec<Region> = intersection(&area.region, within)
                .into_iter()
                .filter(|piece| piece.area() >= FLOOR_AREA)
                .collect();
            let whole = pieces.len() == 1;
            for piece in pieces {
                let key = if whole {
                    area.feature.key.clone()
                } else {
                    let at = centre_or_middle(&piece);
                    key_at(FeatureKind::Area, at, area.feature.floor, None, None, placed, extent)
                };
                let key = untaken(&key, &keys);
                keys.push(key.clone());
                // The pieces in an order taken in the file's axes, so that
                // their letters do not change as the part is turned.
                let rank = |at: Point| file_rank(at, area.feature.floor, placed, extent);
                let by_height = if split {
                    crate::pieces::split(&piece, floors, Some(&rank)).unwrap_or_else(|_| {
                        not_cut += 1;
                        Vec::new()
                    })
                } else {
                    Vec::new()
                };
                let named: Vec<String> = by_height
                    .iter()
                    .map(|p| piece_key(&key, centre_or_middle(p), area.feature.floor, placed, extent))
                    .collect();
                let too_long = named.iter().any(|k| k.chars().count() + 4 > Feature::MOST_KEY);
                if by_height.len() >= 2 && too_long {
                    not_cut += 1;
                }
                if by_height.len() < 2 || too_long {
                    kept.push(FlatArea {
                        key,
                        outer: piece.outer,
                        holes: piece.holes,
                        top: area.feature.top,
                        floor: area.feature.floor,
                        open: *open,
                    });
                    continue;
                }
                // Split by height: each piece keyed after the area whole,
                // whose key stays taken, open where it runs out to the
                // outline itself.
                cut += 1;
                for (part, named) in by_height.into_iter().zip(named) {
                    let named = untaken(&named, &keys);
                    keys.push(named.clone());
                    let open = *open && reaches(&part, &outline.region);
                    kept.push(FlatArea {
                        key: named,
                        outer: part.outer,
                        holes: part.holes,
                        top: area.feature.top,
                        floor: area.feature.floor,
                        open,
                    });
                }
            }
        }
        (kept, cut, not_cut)
    };
    let points = |kept: &[FlatArea]| -> usize { kept.iter().map(|a| a.outer.len() + a.holes.iter().map(Vec::len).sum::<usize>()).sum() };
    let mut not_split = 0;
    let kept: Vec<Vec<FlatArea>> = found
        .iter()
        .map(|outline| {
            if outline.feature.kind != FeatureKind::Outline {
                return Vec::new();
            }
            let (kept, cut, not_cut) = kept_by(outline, split);
            // Past the file's caps, every area whose floors lie apart is
            // kept whole.
            if split && (kept.len() > most.0 || points(&kept) > most.1) {
                not_split += cut + not_cut;
                return kept_by(outline, false).0;
            }
            not_split += not_cut;
            kept
        })
        .collect();
    let found = found
        .into_iter()
        .zip(kept)
        .filter(|(f, _)| !flat(f) || f.feature.hole.is_some())
        .map(|(mut f, areas)| {
            f.feature.areas = areas;
            f
        })
        .collect();
    (found, not_split)
}

/// The centre of area of a region's outer ring, or the middle of the box
/// round it where it has none.
fn centre_or_middle(region: &Region) -> Point {
    centre_of(&region.outer).map_or_else(
        || {
            let (low, high) = bounds(std::slice::from_ref(region));
            [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
        },
        |(at, _)| at,
    )
}

/// The key of a piece of an area split by height
/// ([`crate::pieces::by_height`]): `{key}/p@{x},{y}`, `key` that of the
/// area whole and `x,y` where the piece's centre of area `at` is in the
/// axes of the model's file, to a hundredth of a millimetre, as [`key_at`]
/// gives them: of the two of the file's axes that lie flat once the part
/// stands, x and y where z is up. Of a tilted part none of them does, and it
/// is where the centre is along X and Y once the part stands, from the file's
/// origin: two pieces of one area, which lie at one height, never have one.
fn piece_key(key: &str, at: Point, floor: f64, placed: &PlacedModel, extent: (P3, P3)) -> String {
    let (a, b) = across(placed.unplace([at[0], at[1], floor], extent), placed);
    format!("{key}{}{},{}", crate::pieces::PIECE, hundredths(a), hundredths(b))
}

/// Where a point of an area at `floor` lies in the axes of the model's file
/// that lie across the side stood up, as [`piece_key`] names it, in
/// hundredths of a millimetre.
fn file_rank(at: Point, floor: f64, placed: &PlacedModel, extent: (P3, P3)) -> (i64, i64) {
    let (a, b) = across(placed.unplace([at[0], at[1], floor], extent), placed);
    ((a * 100.0).round() as i64, (b * 100.0).round() as i64)
}

/// Of a point in the model file's axes, the two that lie across the side
/// stood up: x and y where z is up. Of a tilted part, x and y of the point as
/// the part stands: no two points at one height have the same.
fn across([x, y, z]: P3, placed: &PlacedModel) -> (f64, f64) {
    if placed.tilt.is_some() {
        let [x, y, _] = placed.stance().stand([x, y, z]);
        return (x, y);
    }
    match placed.up {
        crate::project::Up::PlusZ | crate::project::Up::MinusZ => (x, y),
        crate::project::Up::PlusY | crate::project::Up::MinusY => (x, z),
        crate::project::Up::PlusX | crate::project::Up::MinusX => (y, z),
    }
}

/// Whether a piece of an open area runs out to the outline itself: an edge
/// of it lies along the outline's ring, within [`REACHES`].
fn reaches(piece: &Region, outline: &Region) -> bool {
    let ring = &piece.outer;
    (0..ring.len()).any(|k| {
        let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
        outline.distance_to_boundary([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]) <= REACHES
    })
}

/// How near the outline's ring an edge of a piece of an open area lies
/// where it runs along it, mm: more than the thinning of the area and of
/// the outline leave between them, less than any wall.
const REACHES: f64 = 0.01;

/// The shapes the project's file takes, the others left out, each in words:
/// a last guard, so that what is found never makes a project that can be
/// neither kept nor opened.
pub(crate) fn refused(found: Vec<Found>, notes: &mut Vec<String>) -> Vec<Found> {
    found
        .into_iter()
        .filter(|f| match f.feature.validate_on(&f.region.outer) {
            Ok(()) => true,
            Err(e) => {
                let at = centre_of(&f.region.outer).map_or([0.0, 0.0], |(at, _)| at);
                notes.push(format!(
                    "A shape of the part, {}, at ({}, {}), was left out, as the project's file would refuse it: {e}.",
                    f.feature.key,
                    hundredths_said(at[0]),
                    hundredths_said(at[1])
                ));
                false
            }
        })
        .collect()
}

/// A length as a sentence says it: to a hundredth, without zeros that say
/// nothing.
fn hundredths_said(value: f64) -> String {
    let text = format!("{:.2}", (value * 100.0).round() / 100.0 + 0.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Where the material over `what` begins: the floor of the smallest of `shapes`
/// that holds most of it. None, the stock's surface, where none does.
///
/// An area lies whole within one area of any height above it, so the one
/// that holds most of it holds all of it.
fn lying_in(shapes: &[Shape], what: &[Region]) -> Option<f64> {
    let whole = total_area(what);
    let (low, high) = bounds(what);
    shapes
        .iter()
        .filter(|shape| {
            let (l, h) = bounds(std::slice::from_ref(&shape.region));
            l[0] <= high[0] && l[1] <= high[1] && h[0] >= low[0] && h[1] >= low[1]
        })
        .filter(|shape| {
            let held: f64 = what
                .iter()
                .map(|piece| total_area(&intersection(piece, std::slice::from_ref(&shape.region))))
                .sum();
            held > whole / 2.0
        })
        .min_by(|a, b| a.region.area().total_cmp(&b.region.area()))
        .map(|shape| shape.floor)
}

/// The lowest and the highest corner of the outer rings of `regions`.
fn bounds(regions: &[Region]) -> (Point, Point) {
    regions.iter().flat_map(|r| &r.outer).fold(
        ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
        |(low, high), p| {
            (
                [low[0].min(p[0]), low[1].min(p[1])],
                [high[0].max(p[0]), high[1].max(p[1])],
            )
        },
    )
}

/// The centre of area of a ring, and its area, or None for a ring of none.
fn centre_of(ring: &[Point]) -> Option<(Point, f64)> {
    let (mut twice, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let cross = a[0] * b[1] - b[0] * a[1];
        twice += cross;
        cx += (a[0] + b[0]) * cross;
        cy += (a[1] + b[1]) * cross;
    }
    (twice.abs() > 1e-12).then(|| ([cx / (3.0 * twice), cy / (3.0 * twice)], twice.abs() / 2.0))
}

/// The diameter of a way through the part that is round, as its drilling
/// finds its centre: at its outline's centre of area. None for one that is
/// not round, or has an island in it.
fn round(region: &Region) -> Option<f64> {
    if !region.holes.is_empty() {
        return None;
    }
    let (centre, _) = centre_of(&region.outer)?;
    if !region.contains(centre) {
        return None;
    }
    let near = region.distance_to_boundary(centre);
    let reach: Vec<f64> = region.outer.iter().map(|p| distance(centre, *p)).collect();
    let far = reach.iter().copied().fold(0.0, f64::max);
    // The reader's corners lie on the circle, and its pieces cut inside it.
    let radius = reach.iter().sum::<f64>() / reach.len() as f64;
    (far - near <= ROUND.max(ROUND_PART * far)).then_some(2.0 * radius)
}

/// How far the wall of a round way through a part leans from upright, radians,
/// as the triangles beside its rim say: those near upright with a corner on
/// the rim. Round it, a wall that leans by a small angle faces up on one side
/// and down on the other, by a sine that runs from none to the angle's. 0 for
/// no such wall.
fn lean_of_wall(part: &[Triangle], way: &Region) -> f64 {
    /// A way that leans by more is no longer round to a hundredth, however thin the plate.
    const MOST: f64 = 15.0;
    let steep = MOST.to_radians().sin();
    let (mut sum, mut area) = (0.0, 0.0);
    let (low, high) = bounds(std::slice::from_ref(way));
    let near = |p: &P3| {
        (0..2).all(|k| p[k] >= low[k] - ROUND && p[k] <= high[k] + ROUND) && way.distance_to_boundary([p[0], p[1]]) <= ROUND
    };
    for t in part {
        let side = |k: usize| [0, 1, 2].map(|i| t[k][i] - t[0][i]);
        let n = crate::holes::cross(side(1), side(2));
        let l = crate::holes::norm(n);
        if l > 1e-12 && n[2].abs() <= steep * l && t.iter().any(near) {
            sum += n[2] * n[2] / l;
            area += l;
        }
    }
    if area > 0.0 { (2.0 * sum / area).sqrt().min(1.0).asin() } else { 0.0 }
}

/// Which feature of the part a shape is: `{kind}@{x},{y},{z}`, the point
/// in the axes of the model's file, to a hundredth of a millimetre, at
/// which the centre of area of where the shape lies on the part stands at
/// its floor; a round hole adds `/d` and its diameter, a bevel `/w` and its
/// width, a rounding `/r` and its radius, and a plain edge `/plain-in` or
/// `/plain-out`, by its side. A move, a turn or a lift of the part changes
/// none of it, nor does the margin.
fn key_of(shape: &Shape, placed: &PlacedModel, extent: (P3, P3)) -> String {
    let (mut sum, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for piece in &shape.on_the_part {
        if let Some((at, area)) = centre_of(&piece.outer) {
            sum += area;
            cx += at[0] * area;
            cy += at[1] * area;
        }
    }
    let at = if sum > 0.0 {
        [cx / sum, cy / sum]
    } else {
        let (low, high) = bounds(std::slice::from_ref(&shape.region));
        [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
    };
    key_at(shape.kind, at, shape.floor, shape.hole.as_ref(), shape.edge.as_ref(), placed, extent)
}

/// The key of a shape of this kind whose centre of area, as it lies in the
/// stock, is `at`, at height `floor`: see [`key_of`].
fn key_at(
    kind: FeatureKind,
    at: Point,
    floor: f64,
    hole: Option<&HoleShape>,
    edge: Option<&EdgeShape>,
    placed: &PlacedModel,
    extent: (P3, P3),
) -> String {
    let [x, y, z] = placed.unplace([at[0], at[1], floor], extent);
    let kind = match kind {
        FeatureKind::Area => "area",
        FeatureKind::Outline => "outline",
        FeatureKind::Hole => "hole",
        FeatureKind::Edge => "edge",
        FeatureKind::Surface => "surface",
    };
    let mut key = format!(
        "{kind}@{},{},{}",
        hundredths(x),
        hundredths(y),
        hundredths(z)
    );
    if let Some(hole) = hole {
        key.push_str(&format!("/d{}", hundredths(hole.diameter)));
    }
    if let Some(edge) = edge {
        match edge.radius {
            Some(radius) => key.push_str(&format!("/r{}", hundredths(radius))),
            // Of a side: a ring groove's outer rim and its core's top are
            // at one height round one centre.
            None if crate::edges::is_plain(edge) => key.push_str(match edge.side {
                crate::project::Side::Inside => "/plain-in",
                _ => "/plain-out",
            }),
            None => key.push_str(&format!("/w{}", hundredths(edge.width))),
        }
    }
    key
}

/// A length to a hundredth of a millimetre, never "-0.00".
///
/// It is first taken to the nearest micron, and a half hundredth goes up:
/// a length that lies on a half hundredth, as 3.175 mm, an eighth of an
/// inch, does, comes out of a move or a turn a hair either side of it, and
/// rounded straight away would be keyed now one way and now the other. A
/// length a hair from a half micron can still be, which a part's numbers,
/// read in single precision, come near only by chance.
pub(crate) fn hundredths(value: f64) -> String {
    let microns = (value * 1e6).round() as i64;
    let hundredths = (microns + 5_000).div_euclid(10_000);
    let sign = if hundredths < 0 { "-" } else { "" };
    let whole = hundredths.unsigned_abs();
    format!("{sign}{}.{:02}", whole / 100, whole % 100)
}

/// The stretch of a ring an edge along part of a rim runs along, from its
/// ends and its middle as found ([`crate::edges::Stretched::ends`]): the
/// places of its ends on the ring, from the one the way through the middle
/// to the other. None where an end or the middle is off the ring, or the
/// ends are one place.
fn along_on(ring: &Ring, ends: [Point; 3]) -> Option<crate::project::Along> {
    const ON: f64 = 0.01;
    let n = ring.len() as f64;
    let near = |p: Point| {
        (0..ring.len())
            .map(|k| crate::geom::point_segment_distance(p, ring[k], ring[(k + 1) % ring.len()]))
            .fold(f64::INFINITY, f64::min)
    };
    if ends.iter().any(|p| near(*p) > ON) {
        return None;
    }
    // An end a hair from a corner of the ring is at the corner: a place a
    // hair past it would end the stretch in a sliver.
    let cornered = |p: Point| ring.iter().copied().find(|q| crate::geom::distance(p, *q) <= ON / 2.0).unwrap_or(p);
    let [a, m, b] = [cornered(ends[0]), ends[1], cornered(ends[2])].map(|p| crate::edges::place_on(ring, p));
    if a == b {
        return None;
    }
    let forward = |x: f64, y: f64| (y - x).rem_euclid(n);
    let (from, to) = if forward(a, m) <= forward(a, b) { (a, b) } else { (b, a) };
    Some(crate::project::Along { from, to })
}

/// A region thinned by [`THIN`], its outer ring counter-clockwise and its
/// holes clockwise, as the drawing has them.
fn thinned(region: &Region) -> Region {
    let thin = simplify(region, THIN);
    let wound = |ring: &Ring, counter_clockwise: bool| -> Ring {
        let mut ring = ring.clone();
        if (ring_area(&ring) > 0.0) != counter_clockwise {
            ring.reverse();
        }
        ring
    };
    Region::with_holes(
        wound(&thin.outer, true),
        thin.holes.iter().map(|hole| wound(hole, false)).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An end of a stretch found a hair past a corner of its ring is placed
    /// at the corner. If this fails, the stretch ends in a sliver round the
    /// corner, and its end is read the wrong way.
    #[test]
    fn an_end_a_hair_from_a_corner_is_at_the_corner() {
        let ring: Ring = vec![[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]];
        let along = along_on(&ring, [[10.0, 0.0], [25.0, 0.0], [40.0, 0.003]]).unwrap();
        assert!((along.from - 0.25).abs() < 1e-12 && (along.to - 1.0).abs() < 1e-12, "{along:?}");
        // Farther from it, where it is.
        let along = along_on(&ring, [[10.0, 0.0], [25.0, 0.0], [40.0, 0.3]]).unwrap();
        assert!((along.to - 1.01).abs() < 1e-12, "{along:?}");
    }
    use crate::geom::fixtures::{circle, rect};
    use crate::model::fixtures::*;
    use crate::project::Up;


    /// A placing of a part at `at`, turned and lifted, with `up` up.
    fn placing(up: Up, turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        PlacedModel {
            id: 7,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up,
            tilt: None,
            scale: 1.0,
            turn,
            at,
            lift,
            size: [40.0, 40.0, 10.0],
        }
    }

    /// As the part's file has it: up is up, and it lies where it is.
    fn as_it_is() -> PlacedModel {
        placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0)
    }

    /// Every shape of a part, its areas at flat heights shapes of their own
    /// as the outline keeps them, each open one said to be, run into the
    /// waste by nothing.
    fn found(part: &[Triangle], placed: &PlacedModel) -> Vec<Found> {
        let every = every_shape(part, None, placed).unwrap();
        every
            .found
            .into_iter()
            .zip(every.open)
            .map(|(mut f, open)| {
                if f.feature.kind == FeatureKind::Area && open {
                    f.feature.open = Some(0.0);
                }
                f
            })
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-4
    }

    /// The area of a circle of `n` straight sides.
    fn sided(radius: f64, n: usize) -> f64 {
        n as f64 / 2.0 * radius * radius * (std::f64::consts::TAU / n as f64).sin()
    }

    /// The one shape of this kind with its floor at `floor`.
    fn at(shapes: &[Found], kind: FeatureKind, floor: f64) -> &Found {
        let mut it = shapes
            .iter()
            .filter(|s| s.feature.kind == kind && close(s.feature.floor, floor));
        let one = it
            .next()
            .unwrap_or_else(|| panic!("no {kind:?} at {floor}"));
        assert!(it.next().is_none(), "two {kind:?} at {floor}");
        one
    }

    /// A shape's key, kind, floor, top, whether it is open and its hole's
    /// diameter.
    type Said = (String, FeatureKind, f64, Option<f64>, bool, Option<f64>);

    /// What the shapes say of themselves, without where they lie.
    fn said(shapes: &[Found]) -> Vec<Said> {
        let mut out: Vec<_> = shapes
            .iter()
            .map(|s| {
                let f = &s.feature;
                let near = |v: f64| (v * 1e4).round() / 1e4;
                (
                    f.key.clone(),
                    f.kind,
                    near(f.floor),
                    f.top.map(near),
                    f.open.is_some(),
                    f.hole.map(|h| near(h.diameter)),
                )
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn areas(shapes: &[Found]) -> Vec<f64> {
        let mut out: Vec<f64> = shapes.iter().map(|s| s.region.area()).collect();
        out.sort_by(f64::total_cmp);
        out
    }

    #[test]
    fn a_counterbore_with_a_hole_through_is_a_disc_the_hole_and_the_outline() {
        // Were the disc a ring, a pocket on it alone would leave a core
        // standing in the counterbore; were the hole's floor not the part's
        // bottom, a drilling would stop in the part, and were its top not
        // the disc's floor, it would be drilled from the surface again.
        let shapes = found(&counterbore(true), &as_it_is());
        assert_eq!(shapes.len(), 4, "{shapes:#?}");
        // The part's top, open all round, from the stock's surface.
        let top = at(&shapes, FeatureKind::Area, 10.0);
        assert_eq!(top.feature.top, None);
        assert!(top.feature.open.is_some());
        assert!(top.region.contains([0.5, 20.0]));
        assert!(!top.region.contains([-0.1, 20.0]));
        // The counterbore: a whole disc, from the part's top.
        let disc = at(&shapes, FeatureKind::Area, 7.0);
        assert_eq!(disc.feature.top, Some(10.0));
        assert_eq!(disc.feature.open, None);
        assert!(disc.region.holes.is_empty());
        assert!(close(disc.region.area(), sided(6.0, 64)));
        assert_eq!(disc.feature.hole, None);
        // The hole: right through, from the counterbore's floor, round.
        let hole = at(&shapes, FeatureKind::Area, 0.0);
        assert_eq!(hole.feature.top, Some(7.0));
        assert!(close(hole.region.area(), sided(3.0, 64)));
        let shape = hole.feature.hole.unwrap();
        assert_eq!(shape.end, HoleEnd::Through);
        assert!(close(shape.diameter, 6.0), "{}", shape.diameter);
        assert_eq!(hole.feature.key, "area@0.00,0.00,0.00/d6.00");
        // The outline, its outer edge alone, from the stock's surface: the
        // hole is a shape of its own, cut when it is chosen. Were it a hole
        // of the outline, a contour of the outline would cut it unasked.
        let outline = at(&shapes, FeatureKind::Outline, 0.0);
        assert_eq!(outline.feature.top, None);
        assert!(outline.region.holes.is_empty());
        assert!(close(outline.region.area(), sided(20.0, 64)));
        assert_eq!(outline.feature.key, "outline@0.00,0.00,0.00");
        // Largest first.
        let order: Vec<f64> = shapes.iter().map(|s| s.region.area()).collect();
        assert!(order.windows(2).all(|w| w[0] >= w[1]), "{order:?}");
        assert!(shapes.iter().all(|s| s.feature.model == 7));
    }

    #[test]
    fn a_counterbore_with_a_blind_hole_has_the_hole_as_an_area_at_its_floor() {
        // Were the hole taken for one right through, it would be cut
        // through the part's bottom.
        let shapes = found(&counterbore(false), &as_it_is());
        assert_eq!(shapes.len(), 4, "{shapes:#?}");
        assert_eq!(at(&shapes, FeatureKind::Area, 10.0).feature.top, None);
        let disc = at(&shapes, FeatureKind::Area, 7.0);
        assert_eq!(disc.feature.top, Some(10.0));
        assert!(close(disc.region.area(), sided(6.0, 64)));
        let hole = at(&shapes, FeatureKind::Area, 2.0);
        assert_eq!(hole.feature.top, Some(7.0));
        assert!(close(hole.region.area(), sided(3.0, 64)));
        // Its end is for the faces to tell, later: it is said of no blind hole now.
        assert_eq!(hole.feature.hole, None);
        let outline = at(&shapes, FeatureKind::Outline, 0.0);
        assert!(outline.region.holes.is_empty());
        assert!(shapes.iter().all(|s| s.feature.hole.is_none()));
    }

    #[test]
    fn an_island_is_a_hole_of_the_area_round_it() {
        // Were the island not a hole of the floor's area, a pocket would cut
        // it down to the floor.
        let shapes = found(&pocket_with_island(10.0), &as_it_is());
        let floor = at(&shapes, FeatureKind::Area, 6.0);
        assert_eq!(floor.region.holes.len(), 1);
        assert!(!floor.region.contains([20.0, 15.0]));
        assert!(close(floor.region.area(), 20.0 * 14.0 - 36.0));
        assert_eq!(floor.feature.top, Some(10.0));
        // An island lower than the part's top: the pocket down to it whole,
        // then the floor round it from there.
        let shapes = found(&pocket_with_island(9.0), &as_it_is());
        let over = at(&shapes, FeatureKind::Area, 9.0);
        assert!(over.region.holes.is_empty());
        assert!(close(over.region.area(), 20.0 * 14.0));
        assert_eq!(over.feature.top, Some(10.0));
        let floor = at(&shapes, FeatureKind::Area, 6.0);
        assert_eq!(floor.region.holes.len(), 1);
        assert_eq!(floor.feature.top, Some(9.0));
    }

    #[test]
    fn a_rebate_open_to_the_side_is_open_and_ends_at_the_part() {
        // Were it not open, the step's margin would not run past it, and a
        // round tool would leave material in its corners at the part's edge;
        // were it carried past the part, the cut would run into whatever
        // lies beside the part, whatever the step's margin.
        let shapes = found(&rebate(), &as_it_is());
        let step = at(&shapes, FeatureKind::Area, 6.0);
        assert!(step.feature.open.is_some());
        assert_eq!(step.feature.top, Some(10.0));
        assert!(step.region.contains([40.0 - 0.1, 15.0]));
        assert!(!step.region.contains([40.0 + 0.1, 15.0]));
        assert!(!step.region.contains([29.0, 15.0]));
        assert_eq!(step.feature.key, "area@35.00,15.00,6.00");
        // As written, the outline keeps it, open.
        let written = features(&rebate(), &as_it_is()).unwrap();
        assert_eq!(written.len(), 1, "{written:#?}");
        let areas = &written[0].feature.areas;
        let kept = areas.iter().find(|a| close(a.floor, 6.0)).unwrap();
        assert!(kept.open && kept.top == Some(10.0));
        assert!(close(kept.region().area(), step.region.area()));
    }

    #[test]
    fn the_floor_under_an_undercut_is_no_area() {
        // A cut to the floor under the shelf would go through the shelf.
        let shapes = found(&undercut(), &as_it_is());
        let floor = at(&shapes, FeatureKind::Area, 3.0);
        assert!(floor.region.contains([35.0, 15.0]));
        assert!(!floor.region.contains([25.0, 15.0]), "under the shelf");
        assert_eq!(floor.feature.top, Some(10.0));
        assert!(shapes.iter().all(|s| !close(s.feature.floor, 6.0)));
    }

    #[test]
    fn a_floor_with_a_fillet_ends_at_its_foot_and_starts_at_the_top() {
        // Were the floor's area wider than its flat face, a flat cut to it
        // would cut into the fillet.
        let shapes = found(&pocket_with_fillet(), &as_it_is());
        let floor = at(&shapes, FeatureKind::Area, 6.0);
        assert_eq!(floor.feature.top, Some(10.0));
        assert!(close(
            floor.region.area(),
            (16.0 + 2.0 * LEVEL) * (10.0 + 2.0 * LEVEL)
        ));
        // The slope itself is no shape.
        assert_eq!(shapes.len(), 3, "{shapes:#?}");
    }

    #[test]
    fn two_bodies_have_shapes_of_their_own() {
        // Were they taken as one, a key would stand for two features.
        let mut part = plate_with_pocket();
        part.extend(moved(&plate_with_pocket(), [50.0, 0.0, 0.0]));
        // 10 apart.
        let shapes = found(&part, &as_it_is());
        let count = |kind: FeatureKind, floor: f64| {
            shapes
                .iter()
                .filter(|s| s.feature.kind == kind && close(s.feature.floor, floor))
                .count()
        };
        assert_eq!(count(FeatureKind::Area, 10.0), 2);
        assert_eq!(count(FeatureKind::Area, 6.0), 2);
        assert_eq!(count(FeatureKind::Outline, 0.0), 2);
        let mut keys: Vec<&str> = shapes.iter().map(|s| s.feature.key.as_str()).collect();
        keys.sort();
        assert!(keys.contains(&"area@20.00,15.00,6.00"));
        assert!(keys.contains(&"area@70.00,15.00,6.00"));
        keys.dedup();
        assert_eq!(keys.len(), 6);
        // As written, each outline keeps its own body's areas alone.
        let written = features(&part, &as_it_is()).unwrap();
        assert_eq!(written.len(), 2, "{written:#?}");
        for outline in &written {
            assert_eq!(outline.feature.kind, FeatureKind::Outline);
            assert_eq!(outline.feature.areas.len(), 2);
            let within = std::slice::from_ref(&outline.region);
            for area in &outline.feature.areas {
                let inside = total_area(&intersection(&area.region(), within));
                assert!(close(inside, area.region().area()));
            }
        }
    }

    #[test]
    fn keys_do_not_change_with_a_move_a_turn_or_a_lift_and_do_with_the_side_up() {
        // Were a key to change with a move, the steps would lose their
        // shapes each time the part is dragged.
        for part in [counterbore(true), pocket_with_island(9.0), rebate()] {
            let here = found(&part, &as_it_is());
            for placed in [
                placing(Up::PlusZ, 0.0, [12.5, 30.0], 0.0),
                placing(Up::PlusZ, 90.0, [5.0, 5.0], 0.0),
                placing(Up::PlusZ, 37.0, [100.0, 20.0], 0.0),
                placing(Up::PlusZ, -123.0, [3.0, 4.0], 2.5),
            ] {
                let there = found(&part, &placed);
                let keys = |shapes: &[Found]| -> Vec<String> {
                    said(shapes).into_iter().map(|s| s.0).collect()
                };
                assert_eq!(keys(&there), keys(&here), "{placed:?}");
                // The same shapes, as large, at heights the lift raises.
                let raised: Vec<_> = said(&here)
                    .into_iter()
                    .map(|(k, kind, floor, top, open, d)| {
                        (
                            k,
                            kind,
                            floor + placed.lift,
                            top.map(|t| t + placed.lift),
                            open,
                            d,
                        )
                    })
                    .collect();
                assert_eq!(said(&there), raised, "{placed:?}");
                for (a, b) in areas(&here).iter().zip(areas(&there)) {
                    assert!((a - b).abs() < 1e-3 * a.max(1.0), "{a} {b} {placed:?}");
                }
            }
            // Another side up is other features.
            let over = found(&part, &placing(Up::MinusZ, 0.0, [0.0, 0.0], 0.0));
            let keys_over: Vec<String> = said(&over).into_iter().map(|s| s.0).collect();
            let keys_here: Vec<String> = said(&here).into_iter().map(|s| s.0).collect();
            assert_ne!(keys_over, keys_here);
        }
    }

    /// Of each outline, by its key, the keys of the levels it keeps, with
    /// their floors to a thousandth, sorted.
    fn level_keys(shapes: &[Found]) -> Vec<(String, Vec<(String, i64)>)> {
        let mut out: Vec<(String, Vec<(String, i64)>)> = shapes
            .iter()
            .filter(|s| s.feature.kind == FeatureKind::Outline)
            .map(|s| {
                let lift = s.feature.floor;
                let mut keys: Vec<(String, i64)> = s
                    .feature
                    .areas
                    .iter()
                    .map(|a| (a.key.clone(), ((a.floor - lift) * 1e3).round() as i64))
                    .collect();
                keys.sort();
                (s.feature.key.clone(), keys)
            })
            .collect();
        out.sort();
        out
    }

    /// The parts with levels, for the tests of their keys.
    fn parts_with_levels() -> Vec<Vec<Triangle>> {
        vec![
            counterbore(true),
            counterbore(false),
            pocket_with_island(9.0),
            pocket_with_island(10.0),
            rebate(),
            undercut(),
            plate_with_pocket(),
        ]
    }

    #[test]
    fn the_levels_an_outline_keeps_are_keyed_alike_however_the_part_is_moved_turned_or_lifted() {
        // Were a level's key to change with a move, a turn about Z, or the
        // quarter turns that bring a side up again, a step would lose the
        // levels picked on it each time the part is placed anew.
        for part in parts_with_levels() {
            for up in Up::ALL {
                let here = level_keys(&features(&part, &placing(up, 0.0, [0.0, 0.0], 0.0)).unwrap());
                if up == Up::PlusZ {
                    assert!(here.iter().any(|(_, keys)| !keys.is_empty()), "{up:?}: no levels");
                }
                for (turn, at, lift) in [
                    (90.0, [5.0, 5.0], 0.0),
                    (180.0, [12.5, 30.0], 0.0),
                    (-90.0, [3.0, 40.0], 2.5),
                    (270.0, [0.0, 0.0], 0.0),
                    (37.0, [100.0, 20.0], 1.0),
                    (-123.0, [3.0, 4.0], 0.0),
                ] {
                    let there = level_keys(&features(&part, &placing(up, turn, at, lift)).unwrap());
                    assert_eq!(there, here, "{up:?} {turn} {at:?} {lift}");
                }
            }
        }
    }

    #[test]
    fn the_levels_of_an_outline_have_keys_of_their_own() {
        // Were two levels of one outline keyed alike, picking the one would
        // pick the other with it.
        for part in parts_with_levels().into_iter().chain([hill(30.0, 12)]) {
            for placed in [as_it_is(), placing(Up::MinusY, 37.0, [10.0, 20.0], 1.5)] {
                for outline in features(&part, &placed).unwrap() {
                    let mut keys: Vec<&str> = outline.feature.areas.iter().map(|a| a.key.as_str()).collect();
                    assert!(keys.iter().all(|k| k.starts_with("area@")), "{keys:?}");
                    keys.sort();
                    let all = keys.len();
                    keys.dedup();
                    assert_eq!(keys.len(), all, "{keys:?}");
                }
            }
        }
        // A level found in one piece has the key of the area it is.
        let every = found(&pocket_with_island(9.0), &as_it_is());
        let written = features(&pocket_with_island(9.0), &as_it_is()).unwrap();
        let outline = written.iter().find(|s| s.feature.kind == FeatureKind::Outline).unwrap();
        for area in &outline.feature.areas {
            let it = at(&every, FeatureKind::Area, area.floor);
            assert_eq!(area.key, it.feature.key);
        }
    }

    #[test]
    fn an_area_the_outline_cuts_in_two_is_two_levels_each_keyed_at_its_own_middle() {
        // A level the outline keeps in two pieces: were they keyed alike,
        // a step could not pick the one without the other.
        let placed = as_it_is();
        let extent = ([0.0, 0.0, 0.0], [40.0, 30.0, 10.0]);
        let feature = |key: &str, kind: FeatureKind, floor: f64, top: Option<f64>| Feature {
            model: 7,
            key: key.into(),
            kind,
            top,
            floor,
            open: None,
            hole: None,
            edge: None,
            lost: false,
            areas: Vec::new(),
        };
        // An outline like a U, and an area across both its arms.
        let u = Region::new(vec![
            [0.0, 0.0],
            [40.0, 0.0],
            [40.0, 30.0],
            [30.0, 30.0],
            [30.0, 10.0],
            [10.0, 10.0],
            [10.0, 30.0],
            [0.0, 30.0],
        ]);
        let shapes = vec![
            Found {
                region: u,
                feature: feature("outline@20.00,15.00,0.00", FeatureKind::Outline, 0.0, None),
            },
            Found {
                region: Region::new(rect(0.0, 20.0, 40.0, 30.0)),
                feature: feature("area@20.00,25.00,6.00", FeatureKind::Area, 6.0, Some(10.0)),
            },
        ];
        let kept = kept_on_outlines(shapes, &[false, true], &[], 0.0, &placed, extent, true).0;
        assert_eq!(kept.len(), 1, "{kept:#?}");
        let keys: Vec<&str> = kept[0].feature.areas.iter().map(|a| a.key.as_str()).collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(sorted, ["area@35.00,25.00,6.00", "area@5.00,25.00,6.00"]);
        assert!(kept[0].feature.areas.iter().all(|a| a.open && a.top == Some(10.0)));
    }

    /// A piece's key names its centre in the axes of the model's file that
    /// lie across the side stood up: x and y for a part stood on z, x and z
    /// on y, y and z on x, either way up, however the part is turned, moved
    /// and lifted. If this fails, a piece's key changes as its part is moved,
    /// and what was typed for it is lost.
    #[test]
    fn a_piece_is_keyed_in_the_files_axes_across_the_side_stood_up() {
        let (low, high) = ([-5.0, 2.0, 1.0], [35.0, 22.0, 13.0]);
        let point = [10.0, 7.0, 9.0];
        for (up, want) in [
            (Up::PlusZ, "k/p@10.00,7.00"),
            (Up::MinusZ, "k/p@10.00,7.00"),
            (Up::PlusY, "k/p@10.00,9.00"),
            (Up::MinusY, "k/p@10.00,9.00"),
            (Up::PlusX, "k/p@7.00,9.00"),
            (Up::MinusX, "k/p@7.00,9.00"),
        ] {
            for (turn, at, lift) in [(0.0, [0.0, 0.0], 0.0), (37.0, [12.0, 30.0], 2.0), (270.0, [5.0, 1.0], 0.5)] {
                let placed = placing(up, turn, at, lift);
                let [x, y, z] = placed.place(&[[low, high, point]])[0][2];
                let own = placed.own_box(&[[low, high, point]]).unwrap();
                assert_eq!(piece_key("k", [x, y], z, &placed, own), want, "{up:?} turned {turn}");
            }
        }
    }

    /// An outline whose areas split by height would be more, or have more
    /// points, than the project's file takes keeps them whole, as they were
    /// before areas were split, and is not refused. If this fails, a part
    /// with a great many notches loses its outline, or cannot be kept.
    #[test]
    fn an_outline_whose_split_would_pass_a_cap_keeps_its_areas_whole() {
        let placed = as_it_is();
        let extent = ([0.0, 0.0, 0.0], [60.0, 40.0, 10.0]);
        let feature = |key: &str, kind: FeatureKind, floor: f64, top: Option<f64>| Feature {
            model: 7,
            key: key.into(),
            kind,
            top,
            floor,
            open: None,
            hole: None,
            edge: None,
            lost: false,
            areas: Vec::new(),
        };
        // An area 40 by 20 with a notch 4 wide and 6 deep in its top wall
        // and one 3 wide and 3 deep in its bottom wall, the notches its
        // floors.
        let floor = Region::new(vec![
            [10.0, 10.0], [30.0, 10.0], [30.0, 7.0], [33.0, 7.0], [33.0, 10.0], [50.0, 10.0],
            [50.0, 30.0], [24.0, 30.0], [24.0, 36.0], [20.0, 36.0], [20.0, 30.0], [10.0, 30.0],
        ]);
        let shapes = || {
            vec![
                Found { region: Region::new(rect(0.0, 0.0, 60.0, 40.0)), feature: feature("outline@30.00,20.00,0.00", FeatureKind::Outline, 0.0, None) },
                Found { region: floor.clone(), feature: feature("area@30.00,20.00,6.00", FeatureKind::Area, 6.0, Some(10.0)) },
            ]
        };
        let floors = [Vec::new(), vec![Region::new(rect(20.0, 30.0, 24.0, 36.0)), Region::new(rect(30.0, 7.0, 33.0, 10.0))]];
        let keys = |kept: &[Found]| -> Vec<String> { kept[0].feature.areas.iter().map(|a| a.key.clone()).collect() };
        let (split, not_split) = kept_on_outlines(shapes(), &[false, false], &floors, 0.0, &placed, extent, true);
        assert_eq!(keys(&split).len(), 3, "what lies between and the two notches");
        assert_eq!(not_split, 0);
        let points: usize = split[0].feature.areas.iter().map(|a| a.outer.len()).sum();
        // Past the most areas, or the most points: whole.
        for most in [(2, usize::MAX), (usize::MAX, points - 1)] {
            let (kept, not_split) = kept_within(shapes(), &[false, false], &floors, 0.0, &placed, extent, true, most);
            assert_eq!(keys(&kept), ["area@30.00,20.00,6.00"], "{most:?}");
            assert_eq!(not_split, 1, "{most:?}: the level kept whole is told");
            assert!((kept[0].feature.areas[0].region().area() - floor.area()).abs() < 1e-6);
            let mut notes = Vec::new();
            assert_eq!(refused(kept, &mut notes).len(), 1);
            assert!(notes.is_empty(), "{notes:?}");
        }
        // At the caps, split.
        assert_eq!(keys(&kept_within(shapes(), &[false, false], &floors, 0.0, &placed, extent, true, (3, points)).0), keys(&split));
        // A key whose pieces' keys would be longer than the file takes: whole, and told.
        let long = format!("area@{}", "9".repeat(Feature::MOST_KEY - 12));
        let mut shapes = shapes();
        shapes[1].feature.key = long.clone();
        let (kept, not_split) = kept_on_outlines(shapes, &[false, false], &floors, 0.0, &placed, extent, true);
        assert_eq!(keys(&kept), [long]);
        assert_eq!(not_split, 1);
    }

    /// A part of flat steps: over each box `[x0, y0, x1, y1]` of `boxes` its
    /// height is the last one given for it, the first box its whole.
    fn of_steps(boxes: &[([f64; 4], f64)]) -> Vec<Triangle> {
        let cuts = |axis: usize| {
            let mut at: Vec<f64> = boxes.iter().flat_map(|(b, _)| [b[axis], b[axis + 2]]).collect();
            at.sort_by(f64::total_cmp);
            at.dedup();
            at
        };
        let (xs, ys) = (cuts(0), cuts(1));
        let b = boxes[0].0;
        let mut part = cap_down(&rect(b[0], b[1], b[2], b[3]), 0.0);
        for x in xs.windows(2) {
            for y in ys.windows(2) {
                let (mx, my) = ((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0);
                let over = |b: &[f64; 4]| b[0] < mx && mx < b[2] && b[1] < my && my < b[3];
                if let Some((_, z)) = boxes.iter().rev().find(|(b, _)| over(b)) {
                    part.extend(cap(&rect(x[0], y[0], x[1], y[1]), *z));
                }
            }
        }
        part
    }

    /// A pocket with islands whose tops are its level's only floors: with
    /// as many islands as an area is cut into pieces at most, the level is
    /// kept whole, and the part's notes say so once; with three, it is
    /// split, and they say nothing of it. If this fails, a level that could
    /// not be split into its floors stays one without a word.
    #[test]
    fn a_level_that_could_not_be_split_is_said_once_among_the_parts_notes() {
        let part = |islands: usize| {
            let long = 3.0 * islands as f64;
            let mut boxes = vec![([0.0, 0.0, long + 6.0, 10.0], 10.0), ([2.0, 2.0, long + 4.0, 8.0], 3.0)];
            boxes.extend((0..islands).map(|k| ([3.0 * k as f64 + 3.5, 4.0, 3.0 * k as f64 + 5.0, 6.0], 6.0)));
            of_steps(&boxes)
        };
        let said = |found: &Features| -> Vec<String> { found.notes.iter().filter(|n| n.contains("separate floors")).cloned().collect() };
        let at_six = |found: &Features| -> Vec<String> {
            let outline = found.shapes.iter().find(|f| f.feature.kind == FeatureKind::Outline).unwrap();
            outline.feature.areas.iter().filter(|a| (a.floor - 6.0).abs() < 1e-6).map(|a| a.key.clone()).collect()
        };
        let many = features_with(&part(crate::pieces::MOST_PIECES), None, &as_it_is()).unwrap();
        assert_eq!(said(&many), [crate::pieces::not_split_note(1)]);
        let level = at_six(&many);
        assert_eq!(level.len(), 1);
        assert!(crate::pieces::whole_of(&level[0]).is_none(), "{level:?}");
        let few = features_with(&part(3), None, &as_it_is()).unwrap();
        assert_eq!(said(&few), Vec::<String>::new());
        assert_eq!(at_six(&few).len(), 4);
    }

    /// An outline 60 by `high` and one area at floor 6 in it, open or not,
    /// with these floors: what [`kept_on_outlines`] keeps of it, split.
    fn split_in_outline(high: f64, area: Region, floors: Vec<Region>, open: bool) -> Vec<FlatArea> {
        let feature = |key: &str, kind: FeatureKind, floor: f64, top: Option<f64>| Feature {
            model: 7,
            key: key.into(),
            kind,
            top,
            floor,
            open: None,
            hole: None,
            edge: None,
            lost: false,
            areas: Vec::new(),
        };
        let shapes = vec![
            Found { region: Region::new(rect(0.0, 0.0, 60.0, high)), feature: feature("outline", FeatureKind::Outline, 0.0, None) },
            Found { region: area, feature: feature("area", FeatureKind::Area, 6.0, Some(10.0)) },
        ];
        let kept = kept_on_outlines(shapes, &[false, open], &[Vec::new(), floors], 0.0, &as_it_is(), ([0.0, 0.0, 0.0], [60.0, high, 10.0]), true).0;
        kept[0].feature.areas.clone()
    }

    /// The pieces of an open area are open where they run out to the
    /// outline itself, and not where they stop short of it; none of an area
    /// that is not open is. If this fails, a notch closed on three sides is
    /// cut as if its tool could run out past the part there.
    #[test]
    fn a_piece_of_an_open_area_is_open_only_where_it_reaches_the_outline() {
        // An area 50 by 20 run out to the outline's left side, with a notch
        // 4 wide in its top wall that stops 4 short of the outline and one 3
        // wide in its bottom wall that runs out to it, the notches its
        // floors.
        let floor = Region::new(vec![
            [0.0, 10.0], [30.0, 10.0], [30.0, 0.0], [33.0, 0.0], [33.0, 10.0], [50.0, 10.0],
            [50.0, 30.0], [24.0, 30.0], [24.0, 36.0], [20.0, 36.0], [20.0, 30.0], [0.0, 30.0],
        ]);
        let open_of = |areas: &[FlatArea]| -> Vec<(String, bool)> { areas.iter().map(|a| (a.key.clone(), a.open)).collect() };
        let notches = || vec![Region::new(rect(20.0, 30.0, 24.0, 36.0)), Region::new(rect(30.0, 0.0, 33.0, 10.0))];
        let open = split_in_outline(40.0, floor.clone(), notches(), true);
        assert_eq!(open.len(), 3, "{:?}", open_of(&open));
        let at = |areas: &[FlatArea], x: f64, y: f64| areas.iter().find(|a| a.region().contains([x, y])).unwrap().open;
        assert!(at(&open, 10.0, 20.0), "what lies between runs out at the left");
        assert!(!at(&open, 22.0, 34.0), "the top notch stops short");
        assert!(at(&open, 31.5, 4.0), "the bottom notch runs out");
        let closed = split_in_outline(40.0, floor, notches(), false);
        assert_eq!(closed.len(), 3);
        assert!(closed.iter().all(|a| !a.open), "{:?}", open_of(&closed));
    }

    /// Pieces of one area whose centres fall on the same hundredth are told
    /// apart, the second keyed with `#2`, the third `#3`: a floor in a ring
    /// round the area's edge, one in its middle and the deeper ring between
    /// them, all centred on (30, 30). If this fails, two levels share a key,
    /// and what is typed for one goes to both.
    #[test]
    fn pieces_with_one_centre_are_keyed_apart() {
        let edge = Region::with_holes(rect(0.0, 0.0, 60.0, 60.0), vec![crate::geom::fixtures::rect_cw(10.0, 10.0, 50.0, 50.0)]);
        let middle = Region::new(rect(20.0, 20.0, 40.0, 40.0));
        let areas = split_in_outline(60.0, Region::new(rect(0.0, 0.0, 60.0, 60.0)), vec![edge, middle], false);
        let keys: Vec<&str> = areas.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(keys, ["area/p@30.00,30.00", "area/p@30.00,30.00#2", "area/p@30.00,30.00#3"]);
        assert!(areas[1].region().contains([30.0, 15.0]), "the deeper ring is the second");
        assert!(areas[2].region().contains([30.0, 30.0]), "the middle is the third");
    }

    #[test]
    fn a_part_turned_a_quarter_or_37_degrees_lies_turned_with_its_shapes() {
        // Were the shapes not turned with the part, they would be cut
        // beside it.
        for turn in [90.0, 37.0] {
            let placed = placing(Up::PlusZ, turn, [10.0, 10.0], 0.0);
            let shapes = found(&counterbore(true), &placed);
            let mesh = placed.place(&counterbore(true));
            let (low, high) = model::extent(&mesh).unwrap();
            let centre = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
            let hole = at(&shapes, FeatureKind::Area, 0.0);
            assert!(hole.region.contains(centre), "{turn}");
            assert!(close(hole.feature.hole.unwrap().diameter, 6.0));
            let disc = at(&shapes, FeatureKind::Area, 7.0);
            assert!(close(disc.region.area(), sided(6.0, 64)), "{turn}");
            assert!(disc.region.contains([centre[0] + 5.5, centre[1]]));
            assert!(!disc.region.contains([centre[0] + 6.5, centre[1]]));
            // A rectangle turned by 37 degrees still has its pocket inside it.
            let shapes = found(&plate_with_pocket(), &placed);
            let mesh = placed.place(&plate_with_pocket());
            let floor = at(&shapes, FeatureKind::Area, 6.0);
            assert!(close(floor.region.area(), 20.0 * 14.0), "{turn}");
            safe(&mesh, &shapes);
        }
    }

    /// What would be unsafe at the machine, for every shape of a part: a
    /// top below its floor or above the part, a floor below the part's
    /// bottom, an area over which the part rises above its floor (a cut to
    /// the floor would cut into the part, as one would through a wall or a
    /// floor said to be lower than it is), an area with no floor at its
    /// height, and a way through whose floor is not the part's bottom.
    fn safe(mesh: &[Triangle], shapes: &[Found]) {
        let model = Model::new(mesh);
        let (low, high) = model::extent(mesh).unwrap();
        for shape in shapes {
            let f = &shape.feature;
            let what = format!("{} at {}", f.key, f.floor);
            assert!(f.floor >= low[2] - 1e-9, "{what}: below the part");
            if let Some(top) = f.top {
                assert!(top > f.floor, "{what}: its top {top} is not above it");
                assert!(
                    top <= high[2] + 1e-9,
                    "{what}: its top {top} is above the part"
                );
            }
            if f.kind == FeatureKind::Area {
                let rises = model.shadow(f.floor);
                let over = total_area(&intersection(&shape.region, &rises));
                assert!(over < 1e-3, "{what}: the part rises over {over} mm² of it");
                if f.floor > low[2] + LEVEL {
                    let floor = total_area(&intersection(&shape.region, &model.floors_at(f.floor)));
                    assert!(floor >= FLOOR_AREA, "{what}: no floor at its height");
                }
            }
            if f.hole.is_some_and(|h| h.end == HoleEnd::Through) {
                assert_eq!(f.floor, low[2], "{what}: through, and not at the bottom");
            }
            assert!(shape.region.outer.len() >= 3);
            assert!(
                ring_area(&shape.region.outer) > 0.0,
                "{what}: wound the wrong way"
            );
            assert!(shape.region.holes.iter().all(|h| ring_area(h) < 0.0));
        }
    }

    /// Every fixture of a part, with what makes it hard.
    fn parts() -> Vec<Vec<Triangle>> {
        vec![
            plate_with_pocket(),
            pocket_with_island(9.0),
            pocket_with_island(10.0),
            pocket_with_fillet(),
            counterbore(false),
            counterbore(true),
            rebate(),
            undercut(),
            hill(30.0, 12),
        ]
    }

    #[test]
    fn no_shape_of_any_part_cuts_into_it_however_it_is_placed() {
        for part in parts() {
            for placed in [
                as_it_is(),
                placing(Up::PlusZ, 37.0, [10.0, 20.0], 1.5),
                placing(Up::MinusY, 90.0, [0.0, 0.0], 0.0),
                placing(Up::MinusZ, 0.0, [5.0, 5.0], 0.0),
            ] {
                let shapes = found(&part, &placed);
                safe(&placed.place(&part), &shapes);
            }
        }
    }

    #[test]
    fn a_project_holding_the_shapes_is_one_the_file_takes() {
        // Were a shape refused by the file's checks, the project it is
        // written into could be neither saved nor opened.
        let mut project = crate::project::tests::sample_with_outline_shapes();
        let design = project.design.as_mut().unwrap();
        let placed = PlacedModel {
            id: 1,
            ..placing(Up::PlusZ, 37.0, [10.0, 10.0], 1.5)
        };
        design.models = vec![placed.clone()];
        design.regions.retain(|r| r.feature.is_none());
        project.steps.retain(|s| s.from_model.is_none());
        let mut id = 100;
        for part in parts() {
            for shape in features(&part, &placed).unwrap() {
                id += 1;
                design.regions.push(crate::project::DesignRegion {
                    id,
                    color: None,
                    layer: 1,
                    outer: shape.region.outer,
                    holes: shape.region.holes,
                    open: false,
                    feature: Some(shape.feature),
                });
            }
        }
        project.validate().unwrap();
    }

    #[test]
    fn a_way_through_a_lifted_part_ends_at_its_bottom_and_not_the_stocks() {
        // Were its floor the stock's bottom, a drilling would be told to go
        // through 3 mm of material that the part does not have, under it.
        let placed = placing(Up::PlusZ, 0.0, [25.0, 25.0], 3.0);
        let shapes = found(&counterbore(true), &placed);
        let hole = at(&shapes, FeatureKind::Area, 3.0);
        assert_eq!(hole.feature.hole.unwrap().end, HoleEnd::Through);
        assert_eq!(hole.feature.top, Some(10.0));
        assert_eq!(at(&shapes, FeatureKind::Outline, 3.0).feature.top, None);
        assert_eq!(at(&shapes, FeatureKind::Area, 13.0).feature.top, None);
    }

    /// A plate 40 by 30 by 10 with a way through it along `ring`.
    fn plate_with_way(ring: &[Point]) -> Vec<Triangle> {
        // The plate's outline has a corner 30 out from (20, 15) behind each
        // of the way's, so that its top and its bottom are bands from the
        // one to the other.
        let plate: Vec<Point> = ring
            .iter()
            .map(|p| {
                let (dx, dy) = (p[0] - 20.0, p[1] - 15.0);
                let out = 30.0 / dx.hypot(dy);
                [20.0 + dx * out, 15.0 + dy * out]
            })
            .collect();
        let mut part = band(&plate, 10.0, ring, 10.0);
        part.extend(band(ring, 10.0, ring, 0.0));
        part.extend(inside_out(&band(&plate, 0.0, ring, 0.0)));
        part.extend(band(&plate, 10.0, &plate, 0.0));
        part
    }

    #[test]
    fn a_round_way_through_is_told_from_a_square_or_a_hexagonal_one() {
        // A way marked round is drilled with a drill of its diameter: a
        // square one so marked would be drilled and left with its corners,
        // and a round one not so marked would not be drilled at all.
        let round_of = |ring: Ring| {
            let shapes = found(&plate_with_way(&ring), &as_it_is());
            at(&shapes, FeatureKind::Area, 0.0).feature.hole
        };
        let six = round_of(circle(20.0, 15.0, 3.0, 64)).unwrap();
        assert!(close(six.diameter, 6.0) && six.end == HoleEnd::Through);
        // A circle as finely as the reader makes one of a large hole.
        let wide = round_of(circle(20.0, 15.0, 12.0, 400)).unwrap();
        assert!(close(wide.diameter, 24.0));
        // A small one in coarse pieces still is.
        assert!(round_of(circle(20.0, 15.0, 0.5, 63)).is_some());
        // A square, a hexagon and a polygon of 16 sides are not.
        let square = vec![[17.0, 12.0], [23.0, 12.0], [23.0, 18.0], [17.0, 18.0]];
        assert_eq!(round_of(square), None);
        assert_eq!(round_of(circle(20.0, 15.0, 3.0, 6)), None);
        assert_eq!(round_of(circle(20.0, 15.0, 3.0, 16)), None);
        // Nor is a slot with round ends.
        let mut slot: Ring = (0..=32)
            .map(|i| {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / 32.0;
                [24.0 + 3.0 * a.cos(), 15.0 + 3.0 * a.sin()]
            })
            .collect();
        slot.extend(slot.clone().iter().map(|p| [40.0 - p[0], 30.0 - p[1]]));
        assert_eq!(round_of(slot), None);
    }

    #[test]
    fn a_way_through_with_a_body_standing_in_it_leaves_the_body_out() {
        // Were the window's whole opening a way through, a cut through it
        // would cut the block standing in it.
        let mut part = stepped(
            &[
                [0.0, 0.0, 40.0, 5.0],
                [0.0, 25.0, 40.0, 30.0],
                [0.0, 5.0, 5.0, 25.0],
                [35.0, 5.0, 40.0, 25.0],
            ],
            &[],
        );
        part.extend(cap(&rect(15.0, 10.0, 25.0, 20.0), 6.0));
        for [x0, y0, x1, y1] in [
            [0.0, 0.0, 40.0, 5.0],
            [0.0, 25.0, 40.0, 30.0],
            [0.0, 5.0, 5.0, 25.0],
            [35.0, 5.0, 40.0, 25.0],
        ] {
            part.extend(cap_down(&rect(x0, y0, x1, y1), 0.0));
        }
        let shapes = found(&part, &as_it_is());
        let way = at(&shapes, FeatureKind::Area, 0.0);
        assert!(!way.region.contains([20.0, 15.0]), "the block");
        assert!(way.region.contains([10.0, 15.0]));
        assert_eq!(way.feature.hole, None);
        assert_eq!(way.feature.top, Some(6.0));
        safe(&as_it_is().place(&part), &shapes);
    }

    #[test]
    fn an_area_too_narrow_for_any_tool_is_written_all_the_same() {
        // A slot 0.1 wide at 6: no tool fits, and the build says what it
        // cannot reach. Left out, the step would say nothing of it.
        let mut part = stepped(
            &[
                [0.0, 0.0, 40.0, 8.0],
                [0.0, 8.1, 40.0, 30.0],
                [0.0, 8.0, 10.0, 8.1],
                [30.0, 8.0, 40.0, 8.1],
            ],
            &[[10.0, 8.0, 30.0, 8.1]],
        );
        part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        let shapes = found(&part, &as_it_is());
        let slot = at(&shapes, FeatureKind::Area, 6.0);
        assert!((slot.region.area() - 20.0 * 0.1).abs() < 1e-6);
        assert_eq!(slot.feature.top, Some(10.0));
        safe(&as_it_is().place(&part), &shapes);
    }

    #[test]
    fn two_areas_found_at_one_point_are_told_apart() {
        // A trench round a boss and a pocket in the boss, both at 6 and
        // both centred: one key would make one of them stand for the other.
        let mut part = stepped(
            &[
                [0.0, 0.0, 40.0, 5.0],
                [0.0, 25.0, 40.0, 30.0],
                [0.0, 5.0, 5.0, 25.0],
                [35.0, 5.0, 40.0, 25.0],
                [12.0, 8.0, 28.0, 12.0],
                [12.0, 18.0, 28.0, 22.0],
                [12.0, 12.0, 16.0, 18.0],
                [24.0, 12.0, 28.0, 18.0],
            ],
            &[
                [5.0, 5.0, 35.0, 8.0],
                [5.0, 22.0, 35.0, 25.0],
                [5.0, 8.0, 12.0, 22.0],
                [28.0, 8.0, 35.0, 22.0],
                [16.0, 12.0, 24.0, 18.0],
            ],
        );
        part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        let shapes = found(&part, &as_it_is());
        let mut keys: Vec<&str> = shapes
            .iter()
            .filter(|s| close(s.feature.floor, 6.0))
            .map(|s| s.feature.key.as_str())
            .collect();
        keys.sort();
        assert_eq!(keys, ["area@20.00,15.00,6.00", "area@20.00,15.00,6.00#2"]);
        // The larger, the trench, has the key itself.
        let trench = shapes
            .iter()
            .find(|s| s.feature.key == "area@20.00,15.00,6.00")
            .unwrap();
        assert!(trench.region.holes.len() == 1);
        safe(&as_it_is().place(&part), &shapes);
    }

    #[test]
    fn a_pocket_tied_to_the_model_cuts_the_counterbore_as_decision_8_says() {
        // The stock is 12 thick, the part 10 high on its bottom. Were the
        // heights wrong, the cuts would start in material or go into the part.
        use crate::heights::{shape_cuts, ShapeCut};
        use crate::project::{FromModel, Side};
        let mut project = crate::project::tests::sample_with_model_shapes();
        project.base.thickness = 12.0;
        let mut step = project
            .steps
            .iter()
            .find(|s| s.id == "m-pocket")
            .unwrap()
            .clone();
        let design = project.design.as_mut().unwrap();
        let placed = PlacedModel {
            id: 1,
            ..placing(Up::PlusZ, 0.0, [30.0, 30.0], 0.0)
        };
        design.models = vec![placed.clone()];
        design.regions.retain(|r| r.feature.is_none());
        project.steps.retain(|s| s.from_model.is_none());
        let shapes = features(&counterbore(true), &placed).unwrap();
        for (i, shape) in shapes.iter().enumerate() {
            design.regions.push(crate::project::DesignRegion {
                id: 100 + i as u32,
                color: None,
                layer: 1,
                outer: shape.region.outer.clone(),
                holes: shape.region.holes.clone(),
                open: false,
                feature: Some(shape.feature.clone()),
            });
        }
        let id_of = |kind: FeatureKind, floor: f64| {
            100 + shapes
                .iter()
                .position(|s| s.feature.kind == kind && close(s.feature.floor, floor))
                .unwrap() as u32
        };
        let (outline, hole) = (id_of(FeatureKind::Outline, 0.0), id_of(FeatureKind::Area, 0.0));
        assert_eq!(shapes.len(), 2, "{shapes:#?}");
        step.region_ids = vec![outline, hole];
        step.from_model = Some(FromModel::default());
        project.steps.push(step.clone());
        project.validate().unwrap();
        let cut = |shape: u32, start: f64, depth: Option<f64>| ShapeCut {
            shape,
            start,
            through: depth.is_none(),
            depth,
            side: Some(Side::Inside),
            width: None,
            nothing_to_cut: None,
            part: None,
            width_from: None,
            levels: Vec::new(),
        };
        // On the outline, the material above the part's top from the surface
        // and the counterbore from the part's top as a whole disc; the hole
        // from the counterbore's floor right through.
        let mut cuts = shape_cuts(&project, &step).unwrap();
        let levels = std::mem::take(&mut cuts[0].levels);
        assert_eq!(cuts, [cut(outline, 0.0, Some(5.0)), cut(hole, 5.0, None)]);
        let levels: Vec<(f64, f64)> = levels.iter().map(|level| (level.start, level.depth)).collect();
        assert_eq!(levels, [(0.0, 2.0), (2.0, 5.0)]);
        let feature = project.design.as_ref().unwrap().regions[2].feature.clone().unwrap();
        let areas = crate::heights::outline_areas(&project, &step, outline, &feature, 0.0).unwrap();
        let heights: Vec<(f64, f64, bool)> = areas.iter().map(|a| (a.start, a.depth, a.open)).collect();
        assert_eq!(heights, [(0.0, 2.0, true), (2.0, 5.0, false)]);
        assert!(areas[1].region.holes.is_empty());
        assert!(close(areas[1].region.area(), sided(6.0, 64)));
    }

    #[test]
    fn a_part_of_one_triangle_or_none_has_what_it_has() {
        // Were a part with no thickness given a top area, a pocket on it
        // would go through the part.
        let flat = [[[0.0, 0.0, 2.0], [10.0, 0.0, 2.0], [0.0, 10.0, 2.0]]];
        let shapes = found(&flat, &as_it_is());
        assert_eq!(shapes.len(), 1, "{shapes:#?}");
        assert_eq!(shapes[0].feature.kind, FeatureKind::Outline);
        assert_eq!(shapes[0].feature.floor, 0.0);
        let sloped = [[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 5.0]]];
        let shapes = found(&sloped, &as_it_is());
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].feature.kind, FeatureKind::Outline);
        assert!(found(&[], &as_it_is()).is_empty());
        // Triangles that are not numbers are left out, and move nothing.
        let mut part = counterbore(true);
        let clean = found(&part, &as_it_is());
        part.push([[f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 50.0]]);
        part.push([[0.0, 0.0, f64::INFINITY]; 3]);
        assert_eq!(found(&part, &as_it_is()), clean);
        assert!(found(&[[[f64::NAN; 3]; 3]], &as_it_is()).is_empty());
    }

    #[test]
    fn a_placing_the_file_would_refuse_is_refused() {
        // Were they written, the project would be one the file refuses.
        let part = plate_with_pocket();
        assert!(features(&part, &as_it_is()).is_ok());
        let wild = placing(Up::PlusZ, 400.0, [0.0, 0.0], 0.0);
        assert!(features(&part, &wild).unwrap_err().contains("turn"));
        let high = placing(Up::PlusZ, 0.0, [0.0, 0.0], 99_995.0);
        assert!(features(&part, &high)
            .unwrap_err()
            .contains("more than 100000 mm above"));
    }

    #[test]
    fn rings_are_thinned_and_wound_as_the_drawing_has_them() {
        // A shape in thousands of points is sent with every call to the
        // core and kept fifty times for undo.
        let part = plate_with_way(&circle(20.0, 15.0, 5.0, 4000));
        let shapes = found(&part, &as_it_is());
        let way = at(&shapes, FeatureKind::Area, 0.0);
        assert!(way.region.outer.len() < 400, "{}", way.region.outer.len());
        // Thinned by no more than THIN all round.
        let lost = sided(5.0, 4000) - way.region.area();
        assert!(
            (0.0..=THIN * 10.0 * std::f64::consts::PI).contains(&lost),
            "{lost}"
        );
        assert!(close(way.feature.hole.unwrap().diameter, 10.0));
        safe(&as_it_is().place(&part), &shapes);
    }

    #[test]
    fn a_hundredth_is_never_minus_nothing() {
        assert_eq!(hundredths(-1e-9), "0.00");
        assert_eq!(hundredths(-0.0), "0.00");
        assert_eq!(hundredths(-0.006), "-0.01");
        assert_eq!(hundredths(12.344), "12.34");
    }

    /// How long a part's shapes take. Not run with the rest:
    /// `cargo test -p inlay-core --release --lib features::tests::timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing() {
        let placed = placing(Up::PlusZ, 37.0, [10.0, 10.0], 0.0);
        for cells in [100, 250, 500] {
            let part = hill(150.0, cells);
            let start = std::time::Instant::now();
            let shapes = found(&part, &placed);
            println!(
                "hill of {} triangles: {:?} ({} shapes: {:?})",
                part.len(),
                start.elapsed(),
                shapes.len(),
                shapes
                    .iter()
                    .map(|s| (&s.feature.key, s.region.area()))
                    .collect::<Vec<_>>()
            );
        }
        // A board of 100 pockets at ten depths, each with a round hole
        // through its floor in 64 pieces.
        let mut part = Vec::new();
        for i in 0..10 {
            for j in 0..10 {
                let (x, y) = (i as f64 * 20.0, j as f64 * 20.0);
                let depth = 2.0 + 0.5 * ((i + j) % 10) as f64;
                let outer = rect(x, y, x + 20.0, y + 20.0);
                let pocket = rect(x + 4.0, y + 4.0, x + 16.0, y + 16.0);
                let hole = circle(x + 10.0, y + 10.0, 2.0, 64);
                part.extend(band(&outer, 10.0, &pocket, 10.0));
                part.extend(band(&pocket, 10.0, &pocket, 10.0 - depth));
                // The pocket's floor and the cell's bottom as bands from a
                // square, in as many points as the hole, to the hole.
                let square = |half: f64| -> Ring {
                    (0..64)
                        .map(|k| {
                            let (dy, dx) = (std::f64::consts::TAU * k as f64 / 64.0).sin_cos();
                            let out = half / dx.abs().max(dy.abs());
                            [x + 10.0 + dx * out, y + 10.0 + dy * out]
                        })
                        .collect()
                };
                part.extend(band(&square(6.0), 10.0 - depth, &hole, 10.0 - depth));
                part.extend(inside_out(&band(&square(10.0), 0.0, &hole, 0.0)));
                part.extend(band(&hole, 10.0 - depth, &hole, 0.0));
            }
        }
        let start = std::time::Instant::now();
        let shapes = found(&part, &placed);
        println!(
            "100 pockets of {} triangles: {:?} ({} shapes)",
            part.len(),
            start.elapsed(),
            shapes.len()
        );
    }
}

/// Parts made by chance and placed every way, and the cases that testing
/// found: what holds for every part, not only for the fixtures.
#[cfg(test)]
mod tried {
    use super::*;
    use crate::geom::fixtures::{circle, rect};
    use crate::model::fixtures::*;
    use crate::project::Up;

    fn placing(up: Up, turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up,
            tilt: None,
            scale: 1.0,
            turn,
            at,
            lift,
            size: [40.0, 40.0, 10.0],
        }
    }

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) % n
        }
    }

    /// A part made of columns on a grid; 0 is no column.
    #[allow(clippy::needless_range_loop)]
    fn grid(h: &[Vec<f64>], cell: f64) -> Vec<Triangle> {
        let rows = h.len();
        let cols = h[0].len();
        let at = |i: i64, j: i64| -> f64 {
            if i < 0 || j < 0 || i >= cols as i64 || j >= rows as i64 {
                0.0
            } else {
                h[j as usize][i as usize]
            }
        };
        let mut part = Vec::new();
        for j in 0..rows {
            for i in 0..cols {
                let z = h[j][i];
                if z == 0.0 {
                    continue;
                }
                let (x0, y0) = (i as f64 * cell, j as f64 * cell);
                let (x1, y1) = (x0 + cell, y0 + cell);
                let r = rect(x0, y0, x1, y1);
                part.extend(cap(&r, z));
                part.extend(cap_down(&r, 0.0));
                let sides = [
                    ([x0, y0], [x1, y0], at(i as i64, j as i64 - 1)),
                    ([x1, y0], [x1, y1], at(i as i64 + 1, j as i64)),
                    ([x1, y1], [x0, y1], at(i as i64, j as i64 + 1)),
                    ([x0, y1], [x0, y0], at(i as i64 - 1, j as i64)),
                ];
                for (a, b, n) in sides {
                    if n < z {
                        part.extend(band(&[a, b], z, &[a, b], n).into_iter().take(2));
                    }
                }
            }
        }
        part
    }

    /// Everything the machine cannot take, as strings.
    fn problems(mesh: &[Triangle], shapes: &[Found]) -> Vec<String> {
        let model = Model::new(mesh);
        let (low, high) = model::extent(mesh).unwrap();
        let mut out = Vec::new();
        let mut keys = std::collections::HashSet::new();
        for s in shapes {
            let f = &s.feature;
            let what = format!(
                "{} floor {} top {:?} open {:?}",
                f.key, f.floor, f.top, f.open
            );
            if !keys.insert(f.key.clone()) {
                out.push(format!("{what}: key twice"));
            }
            if f.floor < low[2] - 1e-9 {
                out.push(format!("{what}: floor below part"));
            }
            if let Some(t) = f.top {
                if t <= f.floor {
                    out.push(format!("{what}: top <= floor"));
                }
                let rises = model.shadow(t);
                let over = total_area(&intersection(&s.region, &rises));
                if over > 1e-3 {
                    out.push(format!("{what}: part rises above top over {over}"));
                }
            }
            if f.kind == FeatureKind::Area {
                let rises = model.shadow(f.floor);
                let over = total_area(&intersection(&s.region, &rises));
                if over > 1e-3 {
                    out.push(format!("{what}: part rises above floor over {over}"));
                }
            }
            if f.hole.is_some() && (f.floor - low[2]).abs() > 1e-9 {
                out.push(format!("{what}: through hole not at bottom"));
            }
            if f.kind == FeatureKind::Outline && f.top.is_some() {
                out.push(format!("{what}: outline with top"));
            }
            if f.kind == FeatureKind::Outline && (f.floor - low[2]).abs() > 1e-9 {
                out.push(format!("{what}: outline floor"));
            }
            if f.floor > high[2] + 1e-9 {
                out.push(format!("{what}: floor above part"));
            }
        }
        out
    }

    fn validates(shapes: &[Found], placed: &PlacedModel) -> Result<(), String> {
        let mut project = crate::project::tests::sample_with_model_shapes();
        let design = project.design.as_mut().unwrap();
        let placed = PlacedModel {
            id: 1,
            ..placed.clone()
        };
        design.models = vec![placed];
        design.regions.retain(|r| r.feature.is_none());
        project.steps.retain(|s| s.from_model.is_none());
        for (i, shape) in shapes.iter().enumerate() {
            design.regions.push(crate::project::DesignRegion {
                id: 100 + i as u32,
                color: None,
                layer: 1,
                outer: shape.region.outer.clone(),
                holes: shape.region.holes.clone(),
                open: false,
                feature: Some(shape.feature.clone()),
            });
        }
        project.validate().map_err(|e| format!("{e:?}"))
    }

    fn keys(shapes: &[Found]) -> Vec<String> {
        let mut k: Vec<String> = shapes.iter().map(|s| s.feature.key.clone()).collect();
        k.sort();
        k
    }

    fn random_grid(rng: &mut Lcg, extra: u64) -> Vec<Vec<f64>> {
        let (rows, cols) = (3 + rng.next(extra) as usize, 3 + rng.next(extra) as usize);
        let levels = [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 10.0, 6.0];
        (0..rows)
            .map(|_| (0..cols).map(|_| levels[rng.next(8) as usize]).collect())
            .collect()
    }

    /// Were a shape of any of them to cut into its part, start below material
    /// that is there, or be refused by the file, it would fail.
    #[test]
    fn fuzz_grids_are_safe() {
        let mut rng = Lcg(12345);
        let mut bad = Vec::new();
        for case in 0..60 {
            let h = random_grid(&mut rng, 4);
            let part = grid(&h, 5.0);
            if part.is_empty() {
                continue;
            }
            for placed in [
                placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0),
                placing(Up::PlusZ, 37.0, [13.0, 7.0], 2.5),
                placing(Up::MinusZ, 90.0, [3.0, 3.0], 0.0),
                placing(Up::PlusX, 0.0, [0.0, 0.0], 0.0),
                placing(Up::MinusY, -123.0, [1.0, 1.0], 1.0),
            ] {
                let shapes = match features(&part, &placed) {
                    Ok(s) => s,
                    Err(e) => {
                        bad.push(format!("case {case} {:?}: error {e}", placed.up));
                        continue;
                    }
                };
                let mesh = placed.place(&part);
                for p in problems(&mesh, &shapes) {
                    bad.push(format!(
                        "case {case} {:?} turn {}: {p}\n{h:?}",
                        placed.up, placed.turn
                    ));
                }
                if let Err(e) = validates(&shapes, &placed) {
                    bad.push(format!("case {case} {:?}: file refuses: {e}", placed.up));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{} problems:\n{}",
            bad.len(),
            bad[..bad.len().min(12)].join("\n")
        );
    }

    /// Were a key to change with a move, a turn or a lift, a step would
    /// lose its shapes when the part is dragged.
    #[test]
    fn fuzz_grid_keys_do_not_change_with_at_turn_lift() {
        let mut rng = Lcg(777);
        let mut bad = Vec::new();
        let mut tried = 0;
        for case in 0..400 {
            let h = random_grid(&mut rng, 3);
            let part = grid(&h, 5.0);
            if part.is_empty() {
                continue;
            }
            // Cells that meet in a corner only are a pinch: which side of it
            // a turn's noise falls on is no business of a key.
            let pinch = (0..h.len() - 1).any(|j| {
                (0..h[0].len() - 1).any(|i| {
                    let (a, b, c, d) = (h[j][i], h[j][i + 1], h[j + 1][i], h[j + 1][i + 1]);
                    a.max(d) < b.min(c) || b.max(c) < a.min(d)
                })
            });
            if pinch {
                continue;
            }
            tried += 1;
            // Stood on a side, these parts are seen from above by walls that
            // meet only where a corner of one lies on the edge of the next,
            // which a reader's faces, sharing the points of their edges,
            // never do: the merging may then join them or not.
            for up in [Up::PlusZ, Up::MinusZ] {
                let base = features(&part, &placing(up, 0.0, [0.0, 0.0], 0.0)).unwrap();
                for (turn, at, lift) in [
                    (0.0, [17.3, 9.1], 0.0),
                    (37.0, [3.0, 3.0], 2.0),
                    (-91.5, [50.0, 1.0], 7.25),
                ] {
                    let there = features(&part, &placing(up, turn, at, lift)).unwrap();
                    let coarse = |s: &[Found]| -> Vec<String> {
                        let mut v: Vec<String> = keys(s)
                            .iter()
                            .map(|k| {
                                let (kind, rest) = k.split_once('@').unwrap();
                                let z = rest.splitn(3, ',').nth(2).unwrap();
                                format!("{kind}@{z}")
                            })
                            .collect();
                        v.sort();
                        v
                    };
                    if coarse(&there) != coarse(&base) {
                        bad.push(format!(
                            "case {case} {up:?} turn {turn}: {:?} vs {:?}\n{h:?}",
                            keys(&base),
                            keys(&there)
                        ));
                    }
                }
            }
        }
        println!("tried {tried} grids");
        assert!(
            bad.is_empty(),
            "{} problems:\n{}",
            bad.len(),
            bad[..bad.len().min(4)].join("\n")
        );
    }

    /// Dimensions in inches: a centre at 3.175 mm is a hundredth's half.
    /// Rounded as it came out of the turn, it was keyed 3.18 turned by 37
    /// degrees and 3.17 as it was, and a step would lose the shape.
    #[test]
    fn a_key_at_a_hundredths_half_survives_a_move() {
        let plate = rect(0.0, 0.0, 25.4, 25.4);
        let pocket = rect(1.5875, 8.0, 4.7625, 17.0);
        let mut part = plate_below(&plate);
        part.extend(band(&plate, 10.0, &pocket, 10.0));
        part.extend(band(&pocket, 10.0, &pocket, 6.0));
        part.extend(cap(&pocket, 6.0));
        let mut seen = std::collections::BTreeSet::new();
        let mut all = Vec::new();
        for (turn, at, lift) in [
            (0.0, [0.0, 0.0], 0.0),
            (0.0, [0.3, 0.1], 0.0),
            (0.0, [10.7, 3.9], 0.0),
            (0.0, [100.1, 33.3], 0.0),
            (37.0, [0.0, 0.0], 0.0),
            (90.0, [5.0, 5.0], 0.0),
            (0.0, [0.0, 0.0], 0.1),
            (0.0, [0.0, 0.0], 3.3),
        ] {
            let shapes = features(&part, &placing(Up::PlusZ, turn, at, lift)).unwrap();
            let k = keys(&shapes);
            all.push(format!("{turn} {at:?} {lift}: {k:?}"));
            seen.insert(k);
        }
        assert_eq!(seen.len(), 1, "keys changed:\n{}", all.join("\n"));
    }

    /// An open area is carried into the waste at any turn, as at none.
    /// Turned by 43 degrees, the rebate's step stopped at the part's edge,
    /// still said to be open: the waste beside it, a hair away, was a piece
    /// of its own with no floor, and a round tool would have left material in
    /// the corners at the edge.
    #[test]
    fn a_rebate_is_carried_into_the_waste_at_every_turn() {
        let mut bad = Vec::new();
        for part_name in ["rebate", "undercut"] {
            let part = if part_name == "rebate" {
                rebate()
            } else {
                undercut()
            };
            let base = features(&part, &placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0)).unwrap();
            let base_areas: Vec<f64> = {
                let mut a: Vec<f64> = base.iter().map(|s| s.region.area()).collect();
                a.sort_by(f64::total_cmp);
                a
            };
            for turn in (1..360).step_by(7) {
                for at in [[0.0, 0.0], [13.37, 4.2]] {
                    let placed = placing(Up::PlusZ, turn as f64, at, 0.0);
                    let shapes = features(&part, &placed).unwrap();
                    let mut a: Vec<f64> = shapes.iter().map(|s| s.region.area()).collect();
                    a.sort_by(f64::total_cmp);
                    let same = a.len() == base_areas.len()
                        && a.iter()
                            .zip(&base_areas)
                            .all(|(x, y)| (x - y).abs() < 0.05 * y.max(1.0));
                    if !same {
                        bad.push(format!(
                            "{part_name} turn {turn} at {at:?}: {a:?} vs {base_areas:?}"
                        ));
                    }
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{} turns differ:\n{}",
            bad.len(),
            bad[..bad.len().min(8)].join("\n")
        );
    }

    /// A part drawn in the file with any side up is found as the same part:
    /// were it not, standing it on a side would cut it otherwise.
    #[test]
    fn every_side_up_finds_the_same_shapes() {
        for part in [
            counterbore(true),
            pocket_with_island(9.0),
            rebate(),
            undercut(),
        ] {
            let base = features(&part, &placing(Up::PlusZ, 0.0, [5.0, 5.0], 1.0)).unwrap();
            let sig = |s: &[Found]| {
                let mut v: Vec<_> = s
                    .iter()
                    .map(|f| {
                        (
                            (f.region.area() * 100.0).round() as i64,
                            (f.feature.floor * 1e3).round() as i64,
                            f.feature.top.map(|t| (t * 1e3).round() as i64),
                            f.feature.open.is_some(),
                            f.feature.hole.map(|h| (h.diameter * 1e3).round() as i64),
                        )
                    })
                    .collect();
                v.sort();
                v
            };
            for up in Up::ALL {
                let file: Vec<Triangle> = part.iter().map(|t| t.map(|p| up.unstand(p))).collect();
                let shapes = features(&file, &placing(up, 0.0, [5.0, 5.0], 1.0)).unwrap();
                assert_eq!(sig(&shapes), sig(&base), "{up:?}");
            }
        }
    }

    /// Walls alone have nothing to be seen from above, however the part is
    /// stood: a shape of them would be cut where there is nothing.
    #[test]
    fn upright_only_parts_have_nothing_and_do_not_panic() {
        let wall = |y: f64| {
            let r = [[0.0, y], [20.0, y]];
            band(&r, 10.0, &r, 0.0)
        };
        let mut part = wall(0.0);
        part.extend(wall(1.0));
        for up in Up::ALL {
            let placed = placing(up, 13.0, [1.0, 2.0], 1.0);
            let shapes = features(&part, &placed).unwrap();
            let mesh = placed.place(&part);
            assert!(problems(&mesh, &shapes).is_empty(), "{up:?}");
        }
    }

    /// Triangles of no size, in a line, or twice over, as a reader may give
    /// them, neither stop the page nor change what is cut.
    #[test]
    fn degenerate_triangles_do_not_panic() {
        let mut part = counterbore(true);
        part.push([[1.0, 1.0, 5.0]; 3]);
        part.push([[1.0, 1.0, 5.0], [2.0, 2.0, 5.0], [3.0, 3.0, 5.0]]);
        part.push([[0.0, 0.0, 10.0], [1e-9, 0.0, 10.0], [0.0, 1e-9, 10.0]]);
        part.extend(part.clone());
        let placed = placing(Up::PlusZ, 17.0, [0.0, 0.0], 0.0);
        let shapes = features(&part, &placed).unwrap();
        let mesh = placed.place(&part);
        assert_eq!(problems(&mesh, &shapes), Vec::<String>::new());
    }

    /// A slot open to the side is waste beside the part, no way through it:
    /// marked a hole, a drilling would take it.
    #[test]
    fn a_slot_open_to_the_side_is_no_hole() {
        let mut part = Vec::new();
        for r in [
            rect(0.0, 0.0, 40.0, 12.0),
            rect(0.0, 18.0, 40.0, 30.0),
            rect(0.0, 12.0, 20.0, 18.0),
        ] {
            part.extend(cap(&r, 10.0));
            part.extend(cap_down(&r, 0.0));
        }
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let shapes = features(&part, &placed).unwrap();
        let mesh = placed.place(&part);
        assert_eq!(problems(&mesh, &shapes), Vec::<String>::new());
        assert!(
            shapes.iter().all(|s| s.feature.hole.is_none()),
            "{:#?}",
            shapes
                .iter()
                .map(|s| (&s.feature.key, s.feature.floor, s.feature.open))
                .collect::<Vec<_>>()
        );
    }

    /// A pin standing in a hole through the part: were the hole's whole
    /// circle a way through, or round, a cut or a drill through it would
    /// take the pin.
    #[test]
    fn a_pin_standing_in_a_hole_is_not_cut_and_not_round() {
        let n = 64;
        let (hole, pin) = (circle(20.0, 20.0, 6.0, n), circle(20.0, 20.0, 2.0, n));
        let sq: Vec<Point> = (0..n)
            .map(|k| {
                let (dy, dx) = (std::f64::consts::TAU * k as f64 / n as f64).sin_cos();
                let out = 20.0 / dx.abs().max(dy.abs());
                [20.0 + dx * out, 20.0 + dy * out]
            })
            .collect();
        let mut part = band(&sq, 10.0, &hole, 10.0);
        part.extend(band(&hole, 10.0, &hole, 0.0));
        part.extend(inside_out(&band(&sq, 0.0, &hole, 0.0)));
        part.extend(band(&sq, 10.0, &sq, 0.0));
        part.extend(cap(&pin, 6.0));
        part.extend(band(&pin, 6.0, &pin, 0.0));
        part.extend(cap_down(&pin, 0.0));
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let shapes = features(&part, &placed).unwrap();
        let mesh = placed.place(&part);
        assert_eq!(problems(&mesh, &shapes), Vec::<String>::new());
        for s in &shapes {
            if s.feature.hole.is_some() {
                assert!(
                    !s.region.contains([20.0, 20.0]),
                    "round hole marked over the pin"
                );
            }
        }
        assert!(validates(&shapes, &placed).is_ok());
    }
}
