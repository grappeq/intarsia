//! Bevels, roundings and sharp rims of a part tilted by a little: one that
//! leans is no edge, however little it leans, and is named as leaning.

use super::*;

/// A round boss of radius `r`, 10 high, its rim bevelled 45°, `w` wide.
fn boss(r: f64, w: f64) -> Made {
    let (foot, top) = (circle(0.0, 0.0, r, 96), circle(0.0, 0.0, r - w, 96));
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, 1.0]), cap(&top, 10.0));
    m.add(
        PartFace { semi_angle: Some(45f64.to_radians()), ..round(FaceKind::Cone, [0.0, 0.0, -1.0], [0.0, 0.0, 10.0], r - w) },
        band(&top, 10.0, &foot, 10.0 - w),
    );
    m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0; 3], r), band(&foot, 10.0 - w, &foot, 0.0));
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&foot, 0.0));
    m
}

/// `made` tilted by `x` and `y` degrees and turned by `turn`, at (10, 10).
fn leant(made: &Made, [x, y, turn]: [f64; 3]) -> PlacedModel {
    let (up, tilt, turn) = crate::tilt::written([x, y, turn]);
    crate::parts::sized(&made.triangles, &PlacedModel { tilt, ..placing(up, turn, [10.0, 10.0], 0.0) })
}

/// A disc 40 across and 10 high, its rim rounded to 2 on a torus.
fn rounded_disc() -> Made {
    let rings: Vec<(Vec<Point>, f64)> = (0..=6)
        .map(|s| {
            let t = f64::from(s) / 6.0 * std::f64::consts::FRAC_PI_2;
            (circle(0.0, 0.0, 18.0 + 2.0 * t.cos(), 64), 8.0 + 2.0 * t.sin())
        })
        .collect();
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, 1.0]), cap(&rings[6].0, 10.0));
    m.add(
        PartFace { minor: Some(2.0), ..round(FaceKind::Torus, [0.0, 0.0, 1.0], [0.0, 0.0, 8.0], 18.0) },
        (0..6).flat_map(|s| band(&rings[s].0, rings[s].1, &rings[s + 1].0, rings[s + 1].1)).collect(),
    );
    m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0; 3], 20.0), band(&rings[0].0, 8.0, &rings[0].0, 0.0));
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&rings[0].0, 0.0));
    m
}

/// A block `size` each way and 10 high, its top edges bevelled 1 wide.
fn small_block(size: f64) -> Made {
    let (outer, top) = (rect(0.0, 0.0, size, size), rect(1.0, 1.0, size - 1.0, size - 1.0));
    let nz = 45f64.to_radians().sin();
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, 1.0]), cap(&top, 10.0));
    m.sides(&top, 10.0, &outer, 9.0, |k| side_normal(k, nz, false));
    m.sides(&outer, 9.0, &outer, 0.0, |k| side_normal(k, 0.0, false));
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&outer, 0.0));
    m
}

/// A part of every kind of edge, with how many bevels and roundings it has.
fn every_kind() -> Vec<(&'static str, Made, usize)> {
    vec![
        ("a bevelled boss", boss(10.0, 3.0), 1),
        ("a bevelled pin", boss(1.0, 0.5), 1),
        ("a rounded disc", rounded_disc(), 1),
        ("a bevelled block", bevelled_block(1.5, 45.0), 1),
        ("a small bevelled block", small_block(6.0), 1),
        ("a pocket's bevelled mouth", pocket(true, 0.0), 1),
        ("a rounded block", rounded_block(2.0, 6), 1),
        ("a pocket's rounded mouth", pocket_with_a_rounded_mouth(2.0, 6), 1),
        ("a bevel along one side", planar(crate::model::fixtures::block_bevelled_along_one_side()), 1),
        ("bevels along part of a rim", side_bevelled(&[(5.0, 12.0), (20.0, 23.0)], 1.0), 2),
        ("a rounding along part of a rim", side_rounded(&[(8.0, 30.0)], 2.0, 6), 1),
    ]
}

/// What the notes say of leaning edges: how many faces, and by how much.
fn said_to_lean(notes: &[String]) -> Option<(usize, f64)> {
    let said: Vec<&String> = notes.iter().filter(|n| n.starts_with("Bevels or roundings that lean: ")).collect();
    assert!(said.len() < 2, "{notes:?}");
    let numbers: Vec<f64> = said.first()?.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter_map(|w| w.parse().ok()).collect();
    Some((numbers[0] as usize, numbers[1]))
}

/// `made` as a file has it in which it leans, so that the part stands upright
/// once it is tilted by `x` and `y`; its numbers of single precision.
fn leaning_in_its_file(made: &Made, [x, y]: [f64; 2]) -> Made {
    let stance = PlacedModel { tilt: Some([x, y]), ..placing(Up::PlusZ, 0.0, [0.0; 2], 0.0) }.stance();
    let single = |p: P3| stance.unstand(p).map(|v| f64::from(v as f32));
    Made {
        triangles: made.triangles.iter().map(|t| t.map(single)).collect(),
        faces: made
            .faces
            .iter()
            .map(|f| PartFace {
                normal: f.normal.map(|v| stance.unstand(v)),
                axis: f.axis.map(|v| stance.unstand(v)),
                at: f.at.map(|v| stance.unstand(v)),
                ..f.clone()
            })
            .collect(),
    }
}

/// A boss 20 wide with a bevel 3 wide, tilted by a little: whatever chamfer
/// is offered for it cuts no more than a hundredth past the model. Before
/// this was held to, one that leant by 0.4° was offered as a bevel 3.12 wide
/// from its highest point, and the V-bit cut 0.14 past the model there, with
/// nothing said. If this fails, it does again.
#[test]
fn a_chamfer_on_a_part_tilted_by_little_cuts_no_deeper_than_the_model() {
    let made = boss(10.0, 3.0);
    let mut cut = 0;
    for lean in [0.002, 0.004, 0.01, 0.05, 0.2, 0.4, 0.49] {
        let placed = leant(&made, [lean, 0.0, 23.0]);
        assert!(placed.tilt.is_some());
        let found = made.found(&placed);
        if edges_of(&found.shapes).is_empty() {
            assert!(lean > 0.005, "{lean}: {:?}", found.notes);
            continue;
        }
        let bit = vee(90.0, 10.0);
        let (_, shapes, built) = chamfered_placed(&made, placed.size[2], bit.clone(), placed.clone());
        let built = built.unwrap_or_else(|e| panic!("{lean}: {e:?}"));
        let held: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
        let (gouge, off) = carved_placed(&made, &built, &bit, placed.size[2], &held, &placed);
        assert!(gouge < 0.01 && off < 0.01, "{lean}: {gouge} past the model, {off} off it");
        cut += 1;
    }
    assert_eq!(cut, 2, "the two that lean by less than the limit are cut");
}

/// No bevel nor rounding of any kind of a part tilted by more than the
/// limit is an edge, whichever way it is tilted, and it is said by how much
/// they lean. One tilted by less has all that it has square. If this fails, a
/// chamfer runs level along what is not.
#[test]
fn what_leans_is_no_bevel_nor_rounding_and_is_named() {
    for (name, made, count) in every_kind() {
        let square = made.found(&leant(&made, [0.0, 0.0, 23.0]));
        assert_eq!((edges_of(&square.shapes).len(), said_to_lean(&square.notes)), (count, None), "{name}: {:?}", square.notes);
        for lean in [0.01, 0.05, 0.1, 0.4, 0.49] {
            for (x, y) in [(lean, 0.0), (0.0, lean), (-lean, 0.0), (0.0, -lean), (lean * 0.8, lean * 0.6)] {
                let what = format!("{name} at {x}, {y}");
                let found = made.found(&leant(&made, [x, y, 23.0]));
                assert!(edges_of(&found.shapes).is_empty(), "{what}: {:?}", edges_of(&found.shapes));
                let Some((faces, by)) = said_to_lean(&found.notes) else {
                    // The triangles of the tops of these share no side with
                    // the edge's, which a reader's do: they are not named.
                    assert!(name.contains("along part of a rim"), "{what}: {:?}", found.notes);
                    continue;
                };
                assert!(faces > 0 && by <= lean + 0.006 && by >= 0.5 * lean - 0.006, "{what}: {faces} by {by}");
            }
        }
        let found = made.found(&leant(&made, [0.003, -0.003, 23.0]));
        assert_eq!((edges_of(&found.shapes).len(), said_to_lean(&found.notes)), (count, None), "{name}, by less: {:?}", found.notes);
    }
}

/// A part that leans in its file and is tilted back upright has every edge
/// the same part square has, of the same size, plain ones too, though its
/// numbers are of single precision. If this fails, tilting a part upright
/// loses its bevels.
#[test]
fn edges_brought_upright_by_the_tilt_are_edges() {
    let mut parts = every_kind();
    parts.push(("a plate with a hole", round_plate_with_hole(3.0), 0));
    parts.push(("a pocket with an island", pocket_with_an_island(), 0));
    for (name, made, count) in parts {
        let square = made.found(&leant(&made, [0.0, 0.0, 23.0]));
        for tilt in [[0.3, 0.0], [26.565, 0.0], [-17.3, 24.0], [112.0, -61.7]] {
            let what = format!("{name} at {tilt:?}");
            let file = leaning_in_its_file(&made, tilt);
            let found = file.found(&leant(&file, [tilt[0], tilt[1], 23.0]));
            assert_eq!((edges_of(&found.shapes).len(), said_to_lean(&found.notes)), (count, None), "{what}: {:?}", found.notes);
            assert_eq!(plain_of(&found.shapes).len(), plain_of(&square.shapes).len(), "{what}");
            for (was, now) in edges_of(&square.shapes).iter().zip(edges_of(&found.shapes)) {
                let (a, b) = (was.feature.edge.unwrap(), now.feature.edge.unwrap());
                assert_eq!(a.side, b.side, "{what}");
                assert!((a.width - b.width).abs() < 1e-3 && (was.feature.floor - now.feature.floor).abs() < 1e-3, "{what}: {a:?} {b:?}");
            }
        }
    }
}

/// The rim of a small hole and of the pin it is in, whose walls lean by
/// more than the limit, are no plain edges, though their lines are level to a
/// hundredth: 1.2 wide, the rim of a hole at 0.3° falls by 0.006. If this
/// fails, a sharp rim is bevelled where its hole is no hole.
#[test]
fn the_rim_of_a_wall_that_leans_is_no_plain_edge() {
    let (outer, hole) = (circle(0.0, 0.0, 0.9, 48), circle(0.0, 0.0, 0.6, 48));
    let mut m = Made::default();
    m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0; 3], 0.9), band(&outer, 5.0, &outer, 0.0));
    m.add(plane([0.0, 0.0, 1.0]), band(&outer, 5.0, &hole, 5.0));
    m.add(PartFace { reversed: true, ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0; 3], 0.6) }, band(&hole, 5.0, &hole, 0.0));
    m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&outer, 0.0, &hole, 0.0)));
    for (tilt, rims) in [([0.0, 0.0], 2), ([0.004, 0.0], 2), ([0.02, 0.0], 0), ([0.0, 0.1], 0), ([0.2, -0.2], 0)] {
        let found = m.found(&leant(&m, [tilt[0], tilt[1], 23.0]));
        assert_eq!(plain_of(&found.shapes).len(), rims, "{tilt:?}");
    }
}

/// The walls of a block tilted by 0.3° count as what they are, as they do at
/// 1°, where two of its bevels are named as uneven and not as leaning: two of them look down and are not reached from above, and its top is a
/// slope that a pocket may be held to, no flat. If this fails, a wall that is
/// undercut is not said to be.
#[test]
fn walls_and_flats_that_lean_are_sloped_or_not_reached() {
    let block = bevelled_block(1.5, 45.0);
    for lean in [0.3, 1.0] {
        let found = block.found(&leant(&block, [lean, 0.0, 0.0]));
        // The underside, and the wall 40 long and 8.5 high that leans out.
        assert!((found.unreached - (1200.0 + 340.0)).abs() < 0.01, "{lean}: {}", found.unreached);
        assert_eq!(surfaces_of(&found.shapes).len(), 1, "{lean}");
        // Its top, its bevels and the wall that leans in.
        let banded = usize::from(lean > 0.5) * 2;
        assert!(found.notes.contains(&sloped_note(6, banded, 1, true)), "{lean}: {:?}", found.notes);
    }
}

/// What is said of leaning edges, in short: it is of none of the kinds the
/// page has a mark for (`web/src/model/notes.ts`), which would call them holes
/// or uneven bevels.
#[test]
fn a_leaning_edge_is_said_in_few_words() {
    assert_eq!(leaning_note(1, 0.4f64.to_radians()), "Bevels or roundings that lean: 1 face, by up to 0.4°. A chamfer runs level, so they are no edges.");
    let note = leaning_note(3, 0.05f64.to_radians());
    assert!(note.contains("3 faces, by up to 0.05°"), "{note}");
    for other in ["not reached", "not cut from above", "part of an edge", "not cut by a chamfer", "loped or curved"] {
        assert!(!note.contains(other), "{note}");
    }
}
