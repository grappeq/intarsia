//! The files of a bar held in every way there is, held as they are: a pocket, a
//! facing of all of it, a lathe profile and a parting off, in two chucks, on a
//! tailstock and with its far end free. How much each chuck holds is not the
//! same, so that one taken for the other moves a cut. Each is a project as version
//! 31 of its file held it, read as it is now: the bar's length was all of it, and
//! what lies on it was counted from its end in the chuck.
//!
//! Of each file two hashes are kept in `tests/fixtures/held-bar-hashes.json`: of
//! all it says, with what is warned of and what is to be done before a run, and
//! of its lines that are no comment alone. A change to what a header says of the
//! bar changes the first; the second is where the machine goes.
//!
//! **A turned file hangs on the last digit of where its part lies.** Which corners the
//! finish of a slope has, and whether a micrometre goes up or down, are settled by it:
//! the core that wrote the hashes gives other files for the same part put 0.00000000000004
//! mm further along. Read as it is now the part lies at 16.6 and not at 30, so those files
//! are not as they were ([`TURNED_FROM_THE_TIPS`]): measured along their paths, curves
//! and rapids counted, by 0.001 mm at the most. The bar's angle where it spins under the
//! cut differs too, by up to 0.3 degrees, and is set to 0 after it.
//!
//! The part's corners are to a ten-thousandth, so that no hash hangs on the last
//! digit of a machine's sines.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::golden::sha256_hex;
use super::turning_tasks::{lathe, part_off, to, Far, Scene, LOW};
use super::*;
use crate::axis::tests::slant::facing;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{test_part, turned};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::{timeline_given, Cache};
use crate::turn::tests::pocket;

/// What the chuck holds of the bar, and a second one.
const HELD: [f64; 2] = [13.4, 4.9];

const ENDS: [(&str, Far); 3] = [("two-chucks", Far::Chuck(HELD[1])), ("tailstock", Far::Tailstock), ("free", Far::Free)];

/// A bar 100 long and 30 thick, drawn from its end in the chuck, in the jaws the
/// machine has by default, a slanting shape drawn on it from 19 to 28 along.
fn held(shape: BarShape, far: Far) -> Scene {
    // The machine of `far`, and none of the bar taken off for it.
    let mut scene = Scene::bar(shape, if let Far::Chuck(_) = far { Far::Chuck(0.0) } else { far });
    scene.p.machine.axis.as_mut().unwrap().jaws = None;
    let drawn = &mut scene.p.design.as_mut().unwrap().regions;
    drawn.truncate(1);
    (drawn[0].id, drawn[0].outer) = (0, vec![[19.0, 10.5], [26.5, 9.0], [28.0, 18.0], [20.5, 20.0]]);
    scene
}

/// `scene` saved as version 31 held it, `HELD` of the bar in the chucks its far end
/// says, and read as it is now, its part laid where the file has it.
fn saved_and_read(scene: Scene, far: Far, part: &[Triangle]) -> Scene {
    let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&scene.p)).unwrap();
    file["formatVersion"] = 31.into();
    crate::axis::tests::was::as_older_files_say_it(&mut file, HELD[0], if let Far::Chuck(holds) = far { holds } else { 0.0 });
    let p = project_from_file_json(&file.to_string()).unwrap();
    let mut parts = Parts::none();
    for model in &p.design.as_ref().unwrap().models {
        parts.insert(model.id, Rc::new(crate::parts::placed(part, model)));
    }
    Scene { p, parts }
}

/// Pocketed, and faced from end to end as it lies, at a slant and on a quarter turn.
fn faced(far: Far) -> Scene {
    let scene = held(BarShape::Rectangular, far).steps(vec![facing("face", 0.7), pocket("pocket", 0, 2.3), to("slant", 37.0), facing("aslant", 1.1), to("quarter", 270.0), facing("aside", 0.9)]);
    saved_and_read(scene, far, &[])
}

/// Pocketed, a part turned out of it, and parted off.
fn parted(far: Far) -> Scene {
    let part: Vec<_> = turned(&test_part(), 36).iter().map(|t| t.map(|p| p.map(|v| (v * 1e4).round() / 1e4))).collect();
    let scene = held(BarShape::Round, far).with(&part, LOW, [0.0; 2]).steps(vec![pocket("pocket", 0, 2.3), lathe("turn", |_| ()), part_off("off", |_| ())]);
    saved_and_read(scene, far, &part)
}

/// The two texts of a file: all it says, and its lines that are no comment.
fn texts(built: &Built) -> [String; 2] {
    let moves = built.gcode.lines().filter(|line| !line.starts_with('(') && !line.is_empty());
    let whole = [built.gcode.clone(), built.warnings.join("\n"), built.before.join("\n")].join("\n\u{1d}\n");
    [whole, moves.map(|line| format!("{line}\n")).collect()]
}

/// Every file of a scene, each step's own and those the list gives, by names that
/// begin with `name`: the two hashes of each.
fn hashes(name: &str, scene: &Scene) -> BTreeMap<String, [String; 2]> {
    let mut all = BTreeMap::new();
    let mut put = |id: &str, built: &Built| all.insert(format!("{name}-{id}"), texts(built).map(|text| sha256_hex(text.as_bytes())));
    let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
    for (step, went) in scene.p.steps.iter().zip(&t.steps) {
        assert_eq!(went.errors, [""; 0], "{name} {}", step.id);
        if step.task.cuts() {
            put(&step.id, went.part.as_deref().unwrap().as_ref().unwrap());
        }
    }
    for (k, file) in t.files.iter().enumerate() {
        put(&format!("file-{}", k + 1), file.built.as_ref().unwrap());
    }
    all
}

/// The hashes of the moves of the turned files. Up to 2026-12-28 they were those the core of
/// version 31 made of the same bar said from the jaws' tips: nothing of it in the chuck, 86.6
/// long, its part and its shape 13.4 nearer its end. They were written again when the finish
/// began to go down by its row's depth and the bar to turn once where a way bends upwards:
/// every cut of before is still made, with a few turns more.
/// Those of the bar held at its far end were written once more on 2026-12-31: a profile leaves a
/// stem there and no neck, so its mills go less far past the part and less deep beside it. The
/// free bar's and every parting off are as they were.
const TURNED_FROM_THE_TIPS: [(&str, &str); 6] = [
    ("two-chucks-parted-turn", "dc92a54ff85031b9122550236555fea242bfb362ec33a1ba464d6af03e313826"),
    ("two-chucks-parted-file-1", "77a09798747f3f50177213e7d1b1f4ecae55facd7465959b223a11b751922add"),
    ("tailstock-parted-turn", "dc92a54ff85031b9122550236555fea242bfb362ec33a1ba464d6af03e313826"),
    ("tailstock-parted-file-1", "77a09798747f3f50177213e7d1b1f4ecae55facd7465959b223a11b751922add"),
    ("free-parted-turn", "cba8e082958ecc4a3269801c846a93a1593fc037657fb00bbd694db046eec1c8"),
    ("free-parted-file-1", "8c940c14d485a9f419e2f8ae3dabbd1026d1194845b5f60f1f9036fecae5efbc"),
];

fn kept_in() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/held-bar-hashes.json")
}

fn kept() -> BTreeMap<String, [String; 2]> {
    serde_json::from_str(&std::fs::read_to_string(kept_in()).unwrap()).unwrap()
}

/// The files of `scene`, named `name`, are as they were.
fn as_they_were(name: &str, scene: &Scene) {
    let now = hashes(name, scene);
    let mut kept: BTreeMap<_, _> = kept().into_iter().filter(|(one, _)| one.starts_with(&format!("{name}-"))).collect();
    for (turned, moves) in TURNED_FROM_THE_TIPS {
        if let Some(of) = kept.get_mut(turned) {
            of[1] = moves.to_string();
        }
    }
    assert_eq!(now.keys().collect::<Vec<_>>(), kept.keys().collect::<Vec<_>>());
    let changed = |k: usize| now.iter().filter(|(name, hash)| hash[k] != kept[*name][k]).map(|(name, _)| name.as_str()).collect::<Vec<_>>();
    assert_eq!(changed(1), [""; 0], "where the machine goes has changed");
    assert_eq!(changed(0), [""; 0], "what these files say has changed, and not where the machine goes");
}

#[test]
fn a_bar_faced_and_pocketed_in_two_chucks_gives_the_files_it_did() {
    as_they_were("two-chucks-faced", &faced(ENDS[0].1));
}

#[test]
fn a_bar_faced_and_pocketed_on_a_tailstock_gives_the_files_it_did() {
    as_they_were("tailstock-faced", &faced(ENDS[1].1));
}

#[test]
fn a_bar_faced_and_pocketed_with_its_far_end_free_gives_the_files_it_did() {
    as_they_were("free-faced", &faced(ENDS[2].1));
}

#[test]
fn a_part_turned_and_parted_off_in_two_chucks_gives_the_files_it_did() {
    as_they_were("two-chucks-parted", &parted(ENDS[0].1));
}

#[test]
fn a_part_turned_and_parted_off_on_a_tailstock_gives_the_files_it_did() {
    as_they_were("tailstock-parted", &parted(ENDS[1].1));
}

#[test]
fn a_part_turned_and_parted_off_with_the_far_end_free_gives_the_files_it_did() {
    as_they_were("free-parted", &parted(ENDS[2].1));
}

/// So that the hashes hold where a facing ends: each far end gives it another.
/// And every one kept is of a scene here.
#[test]
fn each_far_end_has_a_facing_of_its_own() {
    let kept = kept();
    let faces: std::collections::BTreeSet<&str> = ENDS.iter().map(|(end, _)| kept[&format!("{end}-faced-face")][1].as_str()).collect();
    assert_eq!(faces.len(), 3);
    assert!(kept.keys().all(|name| ENDS.iter().any(|(end, _)| ["faced", "parted"].iter().any(|what| name.starts_with(&format!("{end}-{what}-"))))));
}

/// Writes what the files say from the code as it is, and leaves where the machine goes
/// as it was kept. Run it only when a change to the words is meant, and say so in the
/// commit.
#[test]
#[ignore]
fn write_held_bar_hashes() {
    let all: BTreeMap<_, _> = ENDS.iter().flat_map(|(end, far)| [hashes(&format!("{end}-faced"), &faced(*far)), hashes(&format!("{end}-parted"), &parted(*far))]).flatten().map(|(name, [whole, _])| {
        let moves = kept()[&name][1].clone();
        (name, [whole, moves])
    }).collect();
    std::fs::write(kept_in(), serde_json::to_string_pretty(&all).unwrap() + "\n").unwrap();
}
