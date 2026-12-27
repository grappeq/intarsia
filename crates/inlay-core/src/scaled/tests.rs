//! A part of another size than in its file: what its placing says, that no
//! key is that of another size, that scaling one keeps the point it is scaled
//! about, and that its shapes are known again. What a drilling and a thread
//! say then of a hole they do not fit:
//! `build/tests/scaled_holes.rs`.

use super::carried::{carried, Carried, Scaling};
use super::*;
use crate::axis::{Angle, BarShape};
use crate::features::{features_with, Found};
use crate::geom::Region;
use crate::holes::PartFace;
use crate::model::fixtures::{inside_out, moved};
use crate::parts::{part_key, sized, Parts};
use crate::project::tests::sample_with_model;
use crate::project::{project_from_file_json, project_to_file_json, Feature, FeatureKind, Project, Up, PROJECT_FORMAT_VERSION};
use crate::turn::direction::features_of_direction;
use crate::turn::shapes::features_of_face;
use crate::turn::tests::flat::{bar_with, flat_part};
use crate::turn::tests::place::recessed;
use crate::turn::Face;

mod levels;

/// The triangles of a part `by` times as large, as the page makes them.
pub(super) fn larger(part: &[Triangle], by: f64) -> Vec<Triangle> {
    part.iter().map(|t| t.map(|p| p.map(|v| v * by))).collect()
}

/// Its faces.
fn larger_faces(faces: &[PartFace], by: f64) -> Vec<PartFace> {
    let of = |v: Option<f64>| v.map(|v| v * by);
    faces
        .iter()
        .map(|f| PartFace { at: f.at.map(|p| p.map(|v| v * by)), radius: of(f.radius), minor: of(f.minor), area: f.area.map(|a| a * by * by), ..f.clone() })
        .collect()
}

fn placed(part: &[Triangle], up: Up, tilt: Option<[f64; 2]>, turn: f64, lift: f64) -> PlacedModel {
    let placed = PlacedModel { id: 1, fingerprint: "7".repeat(64), name: "bracket".into(), body: None, up, tilt, scale: 1.0, turn, at: [32.5, 29.25], lift, size: [1.0; 3] };
    sized(part, &placed)
}

/// A part with no two sides alike, away from its file's origin.
fn part() -> Vec<Triangle> {
    moved(&recessed(), [3.0, -7.0, 11.0])
}

fn sample_with_scale() -> Project {
    let mut p = sample_with_model();
    let models = &mut p.design.as_mut().unwrap().models;
    (models[0].scale, models[1].scale) = (1.2, 0.5);
    p
}

/// Version 27 holds a part of another size than in its file. A version 26 file
/// becomes the same but for the version, and says nothing of a scale. It is
/// written back as it was but for the version of now.
#[test]
fn version_27_fixtures_load_and_are_what_version_26_becomes() {
    macro_rules! both {
        ($($name:literal)*) => {
            [$((
                include_str!(concat!("../../tests/fixtures/project-v27", $name, ".json")),
                include_str!(concat!("../../tests/fixtures/project-v26", $name, ".json")),
            )),*]
        };
    }
    let now = |v27: &str| crate::axis::tests::without_the_height(&crate::axis::tests::was::said_from_the_tips(v27).replace("\"formatVersion\": 27", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}")));
    for (v27, v26) in both!("" "-axis" "-bottom-shapes" "-depths" "-hole-tabs" "-levels" "-locate" "-model" "-model-shapes" "-partial-edges" "-plain-edges" "-quarter-turns" "-tabs" "-threads" "-tilt" "-to-model" "-turns" "-typed-ends" "-widths") {
        assert_eq!(v26.replace("\"formatVersion\": 26", "\"formatVersion\": 27"), v27);
        let project = project_from_file_json(v27).unwrap();
        assert_eq!(project_from_file_json(v26).unwrap(), project);
        assert_eq!(project_to_file_json(&project).trim(), now(v27).trim());
        for model in project.design.iter().flat_map(|d| &d.models) {
            assert_eq!(model.scale, 1.0);
        }
    }
    let v27 = include_str!("../../tests/fixtures/project-v27-scale.json");
    let project = project_from_file_json(v27).unwrap();
    assert_eq!(project, sample_with_scale());
    assert_eq!(project_to_file_json(&project).trim(), now(v27).trim());
}

/// A scale no part may have is refused on reading, in words, and one that is
/// no number is not read.
#[test]
fn a_scale_no_part_may_have_is_refused_in_words() {
    let v27 = include_str!("../../tests/fixtures/project-v27-scale.json");
    let with = |scale: &str| project_from_file_json(&v27.replace("\"scale\": 1.2", &format!("\"scale\": {scale}")));
    for scale in ["0.1", "10", "1", "0.3333333333333333"] {
        assert!(with(scale).is_ok(), "{scale}");
    }
    for scale in ["0", "-1", "0.0999", "10.001", "1e300"] {
        let said = with(scale).unwrap_err().to_string();
        assert!(said.contains("part \"bracket.step\": its scale must be a number from 0.1 to 10"), "{said}");
    }
    for scale in ["\"big\"", "null", "[1, 2, 1]"] {
        assert!(with(scale).is_err(), "{scale}");
    }
    for scale in [f64::NAN, f64::INFINITY] {
        assert!(PlacedModel { scale, ..placed(&part(), Up::PlusZ, None, 0.0, 0.0) }.validate().is_err());
    }
}

/// The keys of a part of its file's size are the ones they were, to the byte,
/// and no two sizes share one. If this fails, a part is cut or checked by what
/// was kept of it at another size.
#[test]
fn keys_are_as_they_were_and_tell_every_two_sizes_apart() {
    use crate::against::{map_key, Grid};
    use crate::turn::{Axis, Lie, Turn};
    let grid = Grid { start: [0.0; 2], cell: 0.05, nx: 100, ny: 80 };
    let part = part();
    let print = "7".repeat(64);
    let plain = placed(&part, Up::MinusY, None, 37.5, 3.0);
    assert_eq!(part_key(&plain), format!("{print}|all|-y|37.5|32.5|29.25|3.0"));
    for of in [plain, placed(&part, Up::PlusZ, Some([30.0, 20.0]), 10.0, 3.0)] {
        let sizes: Vec<PlacedModel> = [1.0, 1.2, 1.2000000000000002, 0.5, 2.0, 3.0].map(|scale| PlacedModel { scale, ..of.clone() }).to_vec();
        let lie = Lie::FIRST.turned(Turn::by(Axis::X, 90));
        let keys: [&dyn Fn(&PlacedModel) -> String; 3] = [&part_key, &|p| map_key(p, grid, 18.0), &|p| crate::between::edge_maps::edge_key(p, grid, [100.0, 80.0, 18.0], lie)];
        for key in keys {
            let mut said: Vec<String> = sizes.iter().map(key).collect();
            said.sort();
            said.dedup();
            assert_eq!(said.len(), sizes.len(), "{said:?}");
        }
        for (i, a) in sizes.iter().enumerate() {
            for (j, b) in sizes.iter().enumerate() {
                assert_eq!(crate::tilt::stands_as(a, &crate::tilt::said(b), 1e-6), i == j);
            }
        }
    }
}

/// A map kept of a part is not given for the part at another size.
#[test]
fn a_map_of_another_size_is_not_taken() {
    let part = part();
    let grid = crate::against::Grid { start: [0.0; 2], cell: 0.5, nx: 240, ny: 200 };
    let mut maps = crate::against::Maps::default();
    let here = placed(&part, Up::PlusZ, None, 10.0, 0.0);
    let there = sized(&larger(&part, 1.2), &PlacedModel { scale: 1.2, ..here.clone() });
    maps.keep(crate::against::ModelMap::new(&part, &here, grid, 60.0).unwrap()).unwrap();
    assert!(maps.find(&here, grid, 60.0).is_some() && maps.find(&there, grid, 60.0).is_none());
}

/// A part handed over as its file has it, where the project has it scaled, is
/// refused and not cut, and the scaled one is taken; with a side up, tilted,
/// at 101 % too.
#[test]
fn an_unscaled_part_handed_over_for_a_scaled_one_is_refused() {
    let part = part();
    for (up, tilt) in [(Up::PlusZ, None), (Up::MinusX, None), (Up::PlusZ, Some([30.0, -12.5]))] {
        for scale in [0.5, 1.01, 1.2, 3.0] {
            let large = larger(&part, scale);
            let model = sized(&large, &PlacedModel { scale, ..placed(&part, up, tilt, 23.0, 0.0) });
            let given = |of: &[Triangle]| {
                let set = std::rc::Rc::new(crate::parts::placed(of, &model));
                Parts::none().with(1, set)
            };
            let (right, wrong) = (given(&large), given(&part));
            assert!(right.of(&model).is_some(), "{scale}");
            assert!(wrong.of(&model).is_none(), "{scale}");
            let said = wrong.why_not(&model);
            assert!(said.contains("does not match its place in the project"), "{said}");
        }
    }
}

/// Where a point of a part placed so lies.
fn lies(triangles: &[Triangle], placed: &PlacedModel, p: P3) -> P3 {
    Placing::of(placed, triangles).unwrap().point(p)
}

/// Every point of the part goes from the point it is scaled about by as much
/// as the part grew, which itself stays; the side up, the tilt and the turn
/// stay, and so does the bottom of a part that stands on the stock's.
#[test]
fn a_part_is_scaled_about_a_point_that_stays() {
    let part = part();
    for (up, tilt, turn) in [(Up::PlusZ, None, 0.0), (Up::MinusZ, None, 33.0), (Up::PlusX, None, -90.0), (Up::PlusZ, Some([30.0, -12.5]), 71.0)] {
        for (lift, stands) in [(0.0, true), (400.0, false)] {
            for scale in [0.5, 1.01, 1.2, 3.0] {
                let was = placed(&part, up, tilt, turn, lift);
                let about = [40.0, 35.0, lift + 2.0];
                let large = larger(&part, scale);
                let got = scaled_about(&part, &large, &was, scale, about, stands).unwrap();
                let now = &got.placed;
                assert_eq!((now.scale, now.up, now.tilt, now.turn, now.body), (scale, up, tilt, turn, None));
                assert_eq!([got.about[0], got.about[1]], [about[0], about[1]]);
                if stands {
                    assert_eq!(now.lift, 0.0);
                } else {
                    assert!((got.about[2] - about[2]).abs() < 1e-9);
                }
                for p in part.iter().flatten() {
                    let (a, b) = (lies(&part, &was, *p), lies(&large, now, p.map(|v| v * scale)));
                    for k in 0..3 {
                        assert!((got.about[k] + (a[k] - about[k]) * scale - b[k]).abs() < 1e-9, "{a:?} {b:?}");
                    }
                    assert!(b[2] > -1e-9);
                }
                // The size is what the project's check of a part measures.
                assert!((0..3).all(|k| (now.size[k] - sized(&large, now).size[k]).abs() < 1e-9));
                // There and back it is the part it was.
                let back = scaled_about(&large, &part, now, 1.0, got.about, stands).unwrap();
                assert!((0..3).all(|k| (back.placed.size[k] - was.size[k]).abs() < 1e-9));
                assert_eq!((PlacedModel { size: was.size, ..back.placed }, back.about), (was, about));
            }
        }
    }
}

/// A part lifted off the bottom and grown about a point high in it would reach
/// below the bottom: it is put down on it.
#[test]
fn a_part_scaled_never_goes_below_the_bottom() {
    let part = part();
    let was = placed(&part, Up::PlusZ, None, 23.0, 2.0);
    let got = scaled_about(&part, &larger(&part, 3.0), &was, 3.0, [40.0, 35.0, 12.0], false).unwrap();
    assert_eq!(got.placed.lift, 0.0);
    let lowest = got.placed.place(&larger(&part, 3.0)).iter().flatten().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    assert!(lowest.abs() < 1e-9);
}

#[test]
fn what_cannot_be_scaled_is_said() {
    let part = part();
    let was = placed(&part, Up::PlusZ, None, 0.0, 0.0);
    let said = |scale: f64, about: P3, of: &[Triangle]| scaled_about(of, of, &was, scale, about, true).unwrap_err();
    assert_eq!(said(11.0, [0.0; 3], &part), "part \"bracket\": its scale must be a number from 0.1 to 10, 1 being the size in its file");
    assert!(said(f64::NAN, [0.0; 3], &part).contains("its scale must be a number"));
    assert!(said(2.0, [f64::NAN, 0.0, 0.0], &part).contains("the point it is scaled about"));
    assert!(said(2.0, [0.0, 2e5, 0.0], &part).contains("the point it is scaled about"));
    assert_eq!(said(2.0, [0.0; 3], &[]), "part \"bracket\" has no triangles");
}

type Shapes = Vec<(Region, Feature)>;

fn as_old(found: &[Found]) -> Shapes {
    found.iter().map(|f| (f.region.clone(), f.feature.clone())).collect()
}

/// Every old shape is found again, the found one lying where the old one is
/// scaled, and every key of a level goes on to levels the outline now has.
fn all_found(old: &Shapes, new: &[Found], got: &Carried) {
    for (i, (shape, found)) in got.shapes.iter().zip(&got.matches).enumerate() {
        let j = found.unwrap_or_else(|| panic!("{} is lost", old[i].1.key));
        let (a, b) = ((&shape.0, &shape.1), (&new[j].region, &new[j].feature));
        assert_eq!((a.1.kind, a.1.top.is_some(), a.1.areas.len()), (b.1.kind, b.1.top.is_some(), b.1.areas.len()), "{}", b.1.key);
        assert!((a.1.floor - b.1.floor).abs() < 1e-3 && (a.1.top.unwrap_or(0.0) - b.1.top.unwrap_or(0.0)).abs() < 1e-3, "{:?} {:?}", a.1, b.1);
        assert!((a.0.area() / b.0.area() - 1.0).abs() < 1e-2, "{}", b.1.key);
        for p in &a.0.outer {
            assert!(b.0.distance_to_boundary(*p) < 0.02, "{} {}", b.1.key, b.0.distance_to_boundary(*p));
        }
        assert_eq!(got.levels[i].len(), old[i].1.areas.iter().filter(|a| !a.key.is_empty()).count());
        for ((was, now), (area, scaled)) in got.levels[i].iter().zip(old[i].1.areas.iter().zip(&a.1.areas)) {
            assert_eq!(was, &area.key);
            // Each level goes on to the one that lies where it is scaled, and to no other.
            for level in b.1.areas.iter().filter(|a| now.contains(&a.key)) {
                assert!((level.floor - scaled.floor).abs() < 1e-3, "{was} {now:?}");
                let there = Region::with_holes(level.outer.clone(), Vec::new());
                assert!(scaled.outer.iter().all(|p| there.distance_to_boundary(*p) < 0.02), "{was} {now:?}");
            }
            assert!(!now.is_empty() && now.iter().all(|key| b.1.areas.iter().any(|a| &a.key == key)), "{was} {now:?}");
        }
    }
    let mut taken: Vec<usize> = got.matches.iter().flatten().copied().collect();
    taken.sort();
    taken.dedup();
    assert_eq!(taken.len(), old.len());
}

const SCALES: [f64; 5] = [0.5, 1.01, 1.2, 2.7, 3.0];

/// The shapes of the part as each face of the material sees it are known again
/// at another size, and of the part tilted and turned in its place those of
/// the two flat faces; there and back they have the keys they had.
#[test]
fn a_scaled_parts_shapes_are_known_again_from_every_face() {
    let part = part();
    let mut project = sample_with_model();
    let design = project.design.as_mut().unwrap();
    (design.width, design.height, project.base.thickness) = (300.0, 280.0, 180.0);
    let size = crate::views::size_of(&project);
    let edges = [Face::Top, Face::Bottom, Face::Front, Face::Back, Face::Left, Face::Right];
    let mut seen = 0;
    for (up, tilt, turn, faces) in [
        (Up::PlusZ, None, 0.0, &edges[..]),
        (Up::MinusZ, None, 90.0, &edges[..]),
        (Up::MinusZ, None, 23.0, &edges[..2]),
        (Up::PlusY, None, 180.0, &edges[..]),
        (Up::PlusZ, Some([30.0, -12.5]), 71.0, &edges[..2]),
    ] {
        for scale in SCALES {
            let was = placed(&part, up, tilt, turn, 0.0);
            let large = larger(&part, scale);
            let about = [40.0, 35.0, 0.0];
            let got = scaled_about(&part, &large, &was, scale, about, true).unwrap();
            for face in faces {
                let of = |triangles: &[Triangle], placed: &PlacedModel| features_of_face(triangles, None, placed, size, *face).unwrap().shapes;
                let (Ok(_), true) = (features_of_face(&large, None, &got.placed, size, *face), got.placed.size[2] <= size[2]) else {
                    panic!("{up:?} {scale} {face:?} does not lie in the material");
                };
                let (old, new) = (as_old(&of(&part, &was)), of(&large, &got.placed));
                let scaling = Scaling { before: &was, after: &got.placed, from: about, to: got.about };
                let there = carried(&project, &scaling, &old, &new);
                all_found(&old, &new, &there);
                seen += old.len();
                // Back again from what was found.
                let again = Scaling { before: &got.placed, after: &was, from: got.about, to: about };
                let back = carried(&project, &again, &as_old(&new), &of(&part, &was));
                all_found(&as_old(&new), &of(&part, &was), &back);
            }
        }
    }
    assert!(seen > 100, "{seen}");
}

/// A part's shapes of a slant and of the quarters of a bar on the 4th axis,
/// with the faces its reader gives: known again too, their keys saying the
/// size they are of, so that a shape of another size is not where its part is.
#[test]
fn a_scaled_parts_shapes_of_a_direction_are_known_again() {
    let (part, faces) = flat_part(30.0);
    let size = [200.0, 90.0, 64.0];
    let was = sized(&part, &PlacedModel { at: [70.0, 35.0], lift: 8.0, ..placed(&part, Up::PlusZ, None, 0.0, 0.0) });
    let project = bar_with(&(part.clone(), faces.clone()), was.clone(), size, BarShape::Rectangular, &[], &[30.0], vec![]);
    for scale in SCALES {
        let (large, large_faces) = (larger(&part, scale), larger_faces(&faces, scale));
        let about = [80.0, 40.0, 10.0];
        let got = scaled_about(&part, &large, &was, scale, about, false).unwrap();
        for degrees in [0.0, 30.0, 75.0, 90.0, 210.0] {
            let angle = Angle::of(degrees).unwrap();
            let of = |t: &[Triangle], f: &[PartFace], p: &PlacedModel| features_of_direction(t, Some(f), p, size, BarShape::Rectangular, angle).unwrap().shapes;
            let (mut old, new) = (as_old(&of(&part, &faces, &was)), of(&large, &large_faces, &got.placed));
            // The slivers of a slanted hole's wall and bottom that are seen past its rim, 1 mm wide and none to cut, come
            // out in other pieces at another size, as of a new file.
            old.retain(|(region, feature)| feature.kind != FeatureKind::Surface || region.area() > 5.0);
            assert!(!old.is_empty());
            let scaling = Scaling { before: &was, after: &got.placed, from: about, to: got.about };
            let there = carried(&project, &scaling, &old, &new);
            all_found(&old, &new, &there);
            if degrees == 30.0 {
                let hole = there.matches.iter().map(|j| &new[j.unwrap()]).find(|f| f.feature.hole.is_some()).unwrap();
                assert!((hole.feature.hole.unwrap().diameter - 5.0 * scale).abs() < 1e-6);
                assert!(hole.feature.key.contains(&format!("/up+z*{scale},")), "{}", hole.feature.key);
                // The old key scaled says how the part stands as the found one does.
                let i = there.matches.iter().position(|j| std::ptr::eq(&new[j.unwrap()], hole)).unwrap();
                let stands = |key: &str| key[key.find("/up").unwrap()..].split(',').next().unwrap().to_string();
                assert_eq!(stands(&there.shapes[i].1.key), stands(&hole.feature.key));
            }
        }
    }
}

/// A plate of many holes alike, close together: each level goes on to its own,
/// however small or large the plate becomes.
#[test]
fn shapes_alike_are_not_taken_for_one_another() {
    use crate::geom::fixtures::circle;
    use crate::model::fixtures::{band, cap, cap_down};
    // A plate of nine blind holes 0.3 mm apart, of four depths, each in a tile of its own.
    let mut part = Vec::new();
    for k in 0..9 {
        let (x, y) = (3.3 * (k % 3) as f64, 3.3 * (k / 3) as f64);
        let hole = circle(x + 1.65, y + 1.65, 1.5, 48);
        // The tile's rim, a point of it out from each of the hole's.
        let tile: Vec<[f64; 2]> = hole
            .iter()
            .map(|p| {
                let (dx, dy) = (p[0] - x - 1.65, p[1] - y - 1.65);
                let out = 1.65 / dx.abs().max(dy.abs());
                // To a millionth, so that two tiles have the very same points where they meet.
                [x + 1.65 + dx * out, y + 1.65 + dy * out].map(|v| (v * 1e6).round() / 1e6)
            })
            .collect();
        let floor = 1.0 + (k % 4) as f64;
        part.extend(band(&tile, 5.0, &hole, 5.0));
        part.extend(inside_out(&band(&hole, 5.0, &hole, floor)));
        part.extend(cap(&hole, floor));
    }
    let outer = crate::geom::fixtures::rect(0.0, 0.0, 9.9, 9.9);
    part.extend(band(&outer, 5.0, &outer, 0.0));
    part.extend(cap_down(&outer, 0.0));
    let project = sample_with_model();
    let was = placed(&part, Up::PlusZ, None, 23.0, 0.0);
    let old = as_old(&features_with(&part, None, &was).unwrap().shapes);
    // Its outline, with the nine floors and the top.
    assert_eq!((old.len(), old[0].1.areas.len()), (1, 10));
    // At a tenth the webs between the holes are 0.03 mm, and the top comes out in pieces: of a part drawn so too.
    for scale in [0.5, 1.01, 3.0, 10.0] {
        let large = larger(&part, scale);
        let got = scaled_about(&part, &large, &was, scale, [40.0, 40.0, 0.0], true).unwrap();
        let new = features_with(&large, None, &got.placed).unwrap().shapes;
        let scaling = Scaling { before: &was, after: &got.placed, from: [40.0, 40.0, 0.0], to: got.about };
        all_found(&old, &new, &carried(&project, &scaling, &old, &new));
    }
}

/// A shape the part has no more at a size is scaled with it, and found again
/// when the part is as large as it was; its levels too. One the part lost
/// before never takes the place of one it has.
#[test]
fn a_shape_not_found_again_is_found_when_the_part_is_as_it_was() {
    let part = part();
    let project = sample_with_model();
    let was = placed(&part, Up::PlusZ, None, 23.0, 0.0);
    let old = as_old(&features_with(&part, None, &was).unwrap().shapes);
    let large = larger(&part, 1.2);
    let got = scaled_about(&part, &large, &was, 1.2, [40.0, 35.0, 0.0], true).unwrap();
    let scaling = Scaling { before: &was, after: &got.placed, from: [40.0, 35.0, 0.0], to: got.about };
    // As if nothing of it were left at the new size.
    let none = carried(&project, &scaling, &old, &[]);
    assert!(none.matches.iter().all(Option::is_none));
    let mut kept = none.shapes;
    for (_, feature) in &mut kept {
        feature.lost = true;
        feature.validate().unwrap();
    }
    for ((_, levels), (_, feature)) in none.levels.iter().flatten().zip(kept.iter().flat_map(|(_, f)| f.areas.iter().map(move |a| (a, f)))) {
        assert_eq!(levels.len(), 1, "{feature:?}");
    }
    let again = Scaling { before: &got.placed, after: &was, from: got.about, to: [40.0, 35.0, 0.0] };
    let there = features_with(&part, None, &was).unwrap().shapes;
    all_found(&kept, &there, &carried(&project, &again, &kept, &there));
    // Beside the same shapes in place, listed after the lost.
    let new = features_with(&large, None, &got.placed).unwrap().shapes;
    let mut both = kept.clone();
    both.extend(as_old(&new));
    let last = carried(&project, &again, &both, &there);
    assert!(last.matches[..kept.len()].iter().all(Option::is_none) && last.matches[kept.len()..].iter().all(Option::is_some), "{:?}", last.matches);
    let outline = old.iter().position(|(_, f)| f.kind == FeatureKind::Outline).unwrap();
    assert!(!old[outline].1.areas.is_empty());
}
