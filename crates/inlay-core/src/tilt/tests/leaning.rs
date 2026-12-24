//! Holes of a part tilted by a little: one that leans is no hole, drilled
//! upright or cut as one, however little it leans.

use super::*;
use crate::geom::fixtures::circle;
use crate::holes::PartFace;
use crate::model::fixtures::{band, cap, cap_down, inside_out};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Through,
    Flat,
    Point,
}

/// How deep the hole's wall goes in a part `high`, but one right through.
const DEEP: f64 = 0.6;

/// A round part 30 wide and `high`, off its file's origin, with a hole 6 wide
/// along its axis ending so, which leans by `degrees` about X as the file has
/// it; and its faces.
fn drilled(high: f64, end: End, degrees: f64) -> (Vec<Triangle>, Vec<PartFace>) {
    let (rim, hole) = (circle(0.0, 0.0, 15.0, 64), circle(0.0, 0.0, 3.0, 64));
    let floor = if end == End::Through { 0.0 } else { high * (1.0 - DEEP) };
    let tip = floor - 3.0 / 59f64.to_radians().tan();
    let mut runs: Vec<(Vec<Triangle>, Value)> = vec![
        (band(&rim, high, &rim, 0.0), json!({ "kind": "cylinder", "radius": 15.0 })),
        (band(&rim, high, &hole, high), json!({ "kind": "plane" })),
        (band(&hole, high, &hole, floor), json!({ "kind": "cylinder", "radius": 3.0, "reversed": true })),
    ];
    match end {
        End::Through => runs.push((inside_out(&band(&rim, 0.0, &hole, 0.0)), json!({ "kind": "plane" }))),
        End::Flat => {
            runs.push((cap(&hole, floor), json!({ "kind": "plane" })));
            runs.push((cap_down(&rim, 0.0), json!({ "kind": "plane" })));
        }
        End::Point => {
            let cone = (0..64).map(|i| {
                let (a, b) = (hole[i], hole[(i + 1) % 64]);
                [[a[0], a[1], floor], [b[0], b[1], floor], [0.0, 0.0, tip]]
            });
            runs.push((cone.collect(), json!({ "kind": "cone", "radius": 3.0, "reversed": true, "semiAngle": 59f64.to_radians(), "at": floor })));
            runs.push((cap_down(&rim, 0.0), json!({ "kind": "plane" })));
        }
    }
    let laid = |p: P3| turned_by([degrees, 0.0, 0.0], p);
    let place = |p: P3| {
        let p = laid(p);
        [p[0] + 40.0, p[1] - 25.0, p[2] + 7.0]
    };
    let (mut part, mut faces) = (Vec::new(), Vec::new());
    for (triangles, mut face) in runs {
        face["first"] = json!(part.len());
        face["count"] = json!(triangles.len());
        face["at"] = json!(place([0.0, 0.0, face["at"].as_f64().unwrap_or(0.0)]));
        let along = if face["kind"] == "plane" { "normal" } else { "axis" };
        face[along] = json!(laid([0.0, 0.0, 1.0]));
        faces.push(serde_json::from_value(face).unwrap());
        part.extend(triangles.iter().map(|t| t.map(place)));
    }
    (part, faces)
}

fn is_hole(f: &Found) -> bool {
    f.feature.hole.is_some() || f.feature.kind == FeatureKind::Hole
}

/// The smallest tilt the tester tried gives a hole 40 deep an axis 0.03 off
/// upright at its end, the largest 0.4. If this fails, a drill goes down
/// upright where the hole leans, into its wall.
#[test]
fn a_hole_leaning_by_little_is_named_and_no_hole() {
    for end in [End::Through, End::Flat, End::Point] {
        for high in [10.0, 40.0] {
            let (part, faces) = drilled(high, end, 0.0);
            // Not tilted, however it is turned, it is a hole as ever.
            let square = features_with(&part, Some(&faces), &part_of(&part, Up::PlusZ, None, 23.0)).unwrap();
            assert_eq!(square.shapes.iter().filter(|f| is_hole(f)).count(), 1, "{end:?} {high}: {square:?}");
            assert_eq!(square.notes, Vec::<String>::new(), "{end:?} {high}");
            for lean in [0.01, 0.05, 0.3, 0.49, 0.6] {
                for (tilt, said) in [([lean, 0.0], lean), ([0.0, -lean], lean), ([180.0 - lean, 0.0], lean), ([lean, lean], lean * 2f64.sqrt())] {
                    let what = format!("{end:?} {high} high at {tilt:?}");
                    // A blind hole of a part turned over is under it.
                    if tilt[0] > 90.0 && end != End::Through {
                        continue;
                    }
                    let found = features_with(&part, Some(&faces), &tilted(&part, tilt[0], tilt[1], 23.0)).unwrap();
                    assert!(!found.shapes.iter().any(is_hole), "{what}: {:?}", found.shapes);
                    let said = format!("A hole 6 mm wide at {}° to upright", crate::holes::millimetres(said));
                    let holes: Vec<&String> = found.notes.iter().filter(|n| n.contains("hole")).collect();
                    assert!(holes.len() == 1 && holes[0].starts_with(&said), "{what}: {:?}", found.notes);
                    // Of a mesh, with no faces to tell the axis from, the
                    // wall of a way through does.
                    let bare = features_with(&part, None, &tilted(&part, tilt[0], tilt[1], 23.0)).unwrap();
                    assert!(!bare.shapes.iter().any(is_hole), "{what}, of a mesh: {:?}", bare.shapes);
                }
            }
        }
    }
}

/// A hole that leans in the file is a hole once the part is tilted by as
/// much back, the angle typed to a hundredth of a degree or the file's
/// numbers of single precision.
#[test]
fn a_leaning_hole_brought_upright_is_a_hole() {
    for end in [End::Through, End::Flat, End::Point] {
        for lean in [0.3, 26.565, 7.3049] {
            let (part, faces) = drilled(40.0, end, lean);
            let part: Vec<Triangle> = part.iter().map(|t| t.map(|p| p.map(|v| f64::from(v as f32)))).collect();
            let typed = (lean * 100.0f64).round() / 100.0;
            // A floor is level only where the angle is exact.
            let back = if end == End::Flat { lean } else { typed };
            let placed = tilted(&part, -back, 0.0, 23.0);
            let found = features_with(&part, Some(&faces), &placed).unwrap();
            assert_eq!(found.shapes.iter().filter(|f| is_hole(f)).count(), 1, "{end:?} {lean}: {found:?}");
            if end == End::Through {
                let bare = features_with(&part, None, &placed).unwrap();
                assert_eq!(bare.shapes.iter().filter(|f| is_hole(f)).count(), 1, "{lean}, of a mesh: {bare:?}");
            }
        }
    }
}
