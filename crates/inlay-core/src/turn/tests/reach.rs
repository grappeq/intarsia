//! What of a part no side reaches, counted by the area not seen, not by
//! whole triangles: parts whose faces are a few large triangles, a face
//! partly in the part's shadow, held against areas worked out by hand.
//!
//! Each part is a prism or a box, its faces as a reader gives them: a face a
//! side of the prism (two triangles from end to end), and a face each end.

use super::{board, pocket, turn};
use crate::geom::fixtures::rect;
use crate::geom::Point;
use crate::holes::PartFace;
use crate::model::fixtures::{band, cap, cap_down, inside_out};
use crate::model::Triangle;
use crate::project::{PlacedModel, Project, Up};
use crate::turn::unreached::{hidden_from, unreached, Unreached, PIECE};
use crate::turn::{Axis, Face};

/// A prism `long` along `along` (0 for X, 1 for Y) whose cross-section is
/// `profile` (across, up), its ends tiled by the rectangles `tiles` (from
/// across, from up, to across, to up): each side of the prism a face, then
/// each end.
fn prism(profile: &[Point], tiles: &[[f64; 4]], long: f64, along: usize) -> (Vec<Triangle>, Vec<PartFace>) {
    // Built with the profile in X and Y and the length along Z, then laid.
    let lay = |t: Triangle| t.map(|[a, u, l]| if along == 0 { [l, a, u] } else { [a, l, u] });
    let mut runs: Vec<Vec<Triangle>> = band(profile, long, profile, 0.0).chunks(2).map(|q| q.to_vec()).collect();
    let ends = |z: f64, down: bool| tiles.iter().flat_map(|&[x0, y0, x1, y1]| if down { cap_down(&rect(x0, y0, x1, y1), z) } else { cap(&rect(x0, y0, x1, y1), z) }).collect::<Vec<_>>();
    runs.push(ends(long, false));
    runs.push(ends(0.0, true));
    with_faces(runs.into_iter().map(|run| run.into_iter().map(lay).collect()).collect())
}

/// The triangles of `runs` one after another, a face a run.
fn with_faces(runs: Vec<Vec<Triangle>>) -> (Vec<Triangle>, Vec<PartFace>) {
    let mut part = Vec::new();
    let mut faces = Vec::new();
    for run in runs {
        faces.push(serde_json::json!({ "kind": "plane", "first": part.len(), "count": run.len() }));
        part.extend(run);
    }
    let faces = crate::holes::parse_faces(&serde_json::Value::from(faces).to_string()).unwrap().unwrap();
    (part, faces)
}

/// The board 60 by 40 and 12 thick with `part` placed at 10, 10, lifted by
/// `lift`, the list turned over about Y.
fn turned(part: &[Triangle], lift: f64) -> Project {
    let mut p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y)]);
    p.base.thickness = 12.0;
    let placing = PlacedModel { id: 1, fingerprint: "5".repeat(64), name: "part".into(), body: None, up: Up::PlusZ, tilt: None, scale: 1.0, turn: 0.0, at: [10.0, 10.0], lift: 0.0, size: [1.0; 3] };
    let mut placed = crate::parts::sized(part, &placing);
    placed.lift = lift;
    p.design.as_mut().unwrap().models = vec![placed];
    p
}

/// What no side reaches of the part, with its faces and without.
fn said(part: &(Vec<Triangle>, Vec<PartFace>), lift: f64) -> (Unreached, Unreached) {
    let p = turned(&part.0, lift);
    (unreached(&p, 1, &part.0, Some(&part.1)).unwrap(), unreached(&p, 1, &part.0, None).unwrap())
}

/// The area not seen from the faces `from` up, of the part as it lies on
/// the board of [`turned`] with no lift.
fn hidden(part: &[Triangle], from: &[Face]) -> f64 {
    let p = turned(part, 0.0);
    let placed = p.design.as_ref().unwrap().models[0].place(part);
    hidden_from(&placed, from, crate::views::size_of(&p)).unwrap().iter().map(|h| h.area).sum()
}

/// Near `want`: the area not seen is right to within a strip as wide as a
/// piece along each line where a shadow crosses a face, `edges` mm long
/// in all.
fn near(got: f64, want: f64, edges: f64, case: &str) {
    assert!((got - want).abs() <= PIECE * edges + 0.02, "{case}: {got} against {want}");
}

/// A slab 40 long (along X) and 2 thick, 20 wide, with a post at its end
/// up to 8 and a shelf from the post's top over the slab to 12: the slab's
/// top is one face of two triangles from the post to the far end, a tenth
/// of it in the shelf's shadow, 10 by 20. Neither triangle's centre is in
/// the shadow, so a count by whole triangles says nothing of it.
fn shelf() -> (Vec<Triangle>, Vec<PartFace>) {
    let profile = [[0.0, 0.0], [40.0, 0.0], [40.0, 2.0], [2.0, 2.0], [2.0, 6.0], [12.0, 6.0], [12.0, 8.0], [0.0, 8.0]];
    prism(&profile, &[[0.0, 0.0, 40.0, 2.0], [0.0, 2.0, 2.0, 6.0], [0.0, 6.0, 12.0, 8.0]], 20.0, 1)
}

/// A flat face half under an overhang: of the slab's top, what lies under
/// the shelf, 10 by 20, is reached by no side; so are the shelf's
/// underside, 200, and the post's wall between, 4 by 20: 480 in one patch,
/// its centre that of the three, at 6.17 along and 10 across from the
/// part's corner, from 2 to 6 high. By faces, each where it is.
#[test]
fn a_flat_face_half_under_an_overhang_counts_by_its_area_not_seen() {
    let (faces, patches) = said(&shelf(), 0.0);
    // The faces: the profile's edges in order, then the ends.
    let by = |face: usize| faces.faces.iter().find(|f| f.face == Some(face)).unwrap_or_else(|| panic!("no face {face}: {:?}", faces.faces));
    near(by(2).area, 200.0, 20.0, "the slab's top");
    assert!((by(2).at[0] - 17.0).abs() < 0.1 && (by(2).at[1] - 20.0).abs() < 0.1, "{:?}", by(2));
    assert_eq!((by(2).low, by(2).high), (2.0, 2.0));
    near(by(4).area, 200.0, 0.0, "the shelf's underside");
    near(by(3).area, 80.0, 0.0, "the post's wall");
    assert_eq!((by(3).low, by(3).high), (2.0, 6.0));
    assert_eq!(faces.faces.len(), 3, "{:?}", faces.faces);
    near(faces.area, 480.0, 20.0, "by faces");
    assert_eq!(patches.faces.len(), 1, "{:?}", patches.faces);
    let patch = &patches.faces[0];
    near(patch.area, 480.0, 20.0, "the patch");
    assert!((patch.at[0] - 16.17).abs() < 0.1 && (patch.at[1] - 20.0).abs() < 0.1, "{patch:?}");
    assert_eq!((patch.low, patch.high), (2.0, 6.0));
}

/// A tower 4 by 20, 16 high, and a bar floating above it from 18 to 20, 8
/// long from over the tower's top out past its wall, 6 wide from the
/// tower's front: from the face first up, the tower's wall under the bar,
/// 6 by 16, is not seen, and its top under the bar, 2 by 6; nor are what
/// faces down, the tower's bottom, 80, and the bar's underside, 48: 236.
/// The wall is one face of two triangles 20 long, neither centre under the
/// bar.
#[test]
fn a_tall_wall_under_a_high_overhang_counts_by_its_area_not_seen() {
    let [walls, top, bottom] = [band(&rect(0.0, 0.0, 4.0, 20.0), 16.0, &rect(0.0, 0.0, 4.0, 20.0), 0.0), cap(&rect(0.0, 0.0, 4.0, 20.0), 16.0), cap_down(&rect(0.0, 0.0, 4.0, 20.0), 0.0)];
    let bar = rect(2.0, 0.0, 10.0, 6.0);
    let mut part = [walls, top, bottom].concat();
    part.extend([band(&bar, 20.0, &bar, 18.0), cap(&bar, 20.0), cap_down(&bar, 18.0)].concat());
    // The shadow's edges: across the wall, 16, and across the top, 2 and 6.
    near(hidden(&part, &[Face::Top]), 236.0, 16.0 + 8.0, "from the face first up");
}

/// A block whose walls lean outward by 1 in 10, past the upright slack:
/// from the face first up its walls face down and are not seen, nor its
/// bottom, 40 by 20; from the face underneath as well, all of it is.
#[test]
fn a_wall_leaning_outward_is_not_seen_from_above() {
    let (low, high) = (rect(0.0, 0.0, 40.0, 20.0), rect(-1.0, -1.0, 41.0, 21.0));
    let part = [band(&high, 10.0, &low, 0.0), cap(&high, 10.0), cap_down(&low, 0.0)].concat();
    let walls = 2.0 * (41.0 + 21.0) * 101f64.sqrt();
    near(hidden(&part, &[Face::Top]), 800.0 + walls, 0.0, "from the face first up");
    near(hidden(&part, &[Face::Top, Face::Bottom]), 0.0, 0.0, "from both");
}

/// An I-beam 40 long, its flanges 15 wide and 3 thick, its web 2 thick and
/// 4 high, lifted 1: on each side of the web its wall, 4 by 40, and the
/// flanges' faces either side of it, 6.5 by 40 each, are reached by no
/// side: 680 each side, 1,360 in all, from 4 to 8 high. By faces, the four
/// flange faces 260 each and the web's walls 160.
#[test]
fn an_i_beam_is_reached_on_neither_side_of_its_web() {
    let profile = [[0.0, 0.0], [15.0, 0.0], [15.0, 3.0], [8.5, 3.0], [8.5, 7.0], [15.0, 7.0], [15.0, 10.0], [0.0, 10.0], [0.0, 7.0], [6.5, 7.0], [6.5, 3.0], [0.0, 3.0]];
    let beam = prism(&profile, &[[0.0, 0.0, 15.0, 3.0], [6.5, 3.0, 8.5, 7.0], [0.0, 7.0, 15.0, 10.0]], 40.0, 0);
    let (faces, patches) = said(&beam, 1.0);
    let mut areas: Vec<(Option<usize>, f64)> = faces.faces.iter().map(|f| (f.face, f.area)).collect();
    areas.sort_by_key(|a| a.0);
    assert_eq!(areas, [(Some(2), 260.0), (Some(3), 160.0), (Some(4), 260.0), (Some(8), 260.0), (Some(9), 160.0), (Some(10), 260.0)], "{:?}", faces.faces);
    assert!(faces.faces.iter().all(|f| (f.low, f.high) == (4.0, 4.0) || (f.low, f.high) == (8.0, 8.0) || (f.low, f.high) == (4.0, 8.0)), "{:?}", faces.faces);
    assert_eq!(faces.area, 1360.0);
    assert_eq!(patches.faces.len(), 2, "{:?}", patches.faces);
    for f in &patches.faces {
        assert_eq!((f.area, f.low, f.high), (680.0, 4.0, 8.0), "{f:?}");
        assert!((f.at[0] - 30.0).abs() < 0.01, "{f:?}");
    }
    // The centre of each side: its flange faces about their middles, its
    // wall at the web.
    let side = (2.0 * 260.0 * 3.25 + 160.0 * 6.5) / 680.0;
    let mut across: Vec<f64> = patches.faces.iter().map(|f| f.at[1]).collect();
    across.sort_by(f64::total_cmp);
    assert!((across[0] - (10.0 + side)).abs() < 0.01 && (across[1] - (25.0 - side)).abs() < 0.01, "{across:?}");
    assert_eq!(patches.area, 1360.0);
}

/// A block 40 by 20, 12 high, with a closed hollow cube inside it, 10 on a
/// side from 1 to 11 high: its six faces, 600, are reached by no side. By
/// faces, its walls 400, its ceiling and its floor 100 each; as one patch
/// without; its centre the cube's.
#[test]
fn a_hollow_cube_inside_is_reached_by_no_side() {
    let outer = rect(0.0, 0.0, 40.0, 20.0);
    let inner = rect(15.0, 5.0, 25.0, 15.0);
    // As a reader gives a hollow: its faces wound inward.
    let hollow = [band(&inner, 11.0, &inner, 1.0), cap(&inner, 11.0), cap_down(&inner, 1.0)].map(|run| inside_out(&run));
    let mut runs = vec![band(&outer, 12.0, &outer, 0.0), cap(&outer, 12.0), cap_down(&outer, 0.0)];
    runs.extend(hollow);
    let cube = with_faces(runs);
    let (faces, patches) = said(&cube, 0.0);
    let areas: Vec<(Option<usize>, f64)> = faces.faces.iter().map(|f| (f.face, f.area)).collect();
    assert_eq!(areas, [(Some(3), 400.0), (Some(4), 100.0), (Some(5), 100.0)], "{:?}", faces.faces);
    assert_eq!(faces.area, 600.0);
    assert_eq!(patches.faces.len(), 1, "{:?}", patches.faces);
    let patch = &patches.faces[0];
    assert_eq!((patch.area, patch.at, patch.low, patch.high), (600.0, [30.0, 20.0], 1.0, 11.0));
}
