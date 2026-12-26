//! The files of a bar held in every way there is, held as they are: a pocket, a
//! facing of all of it, a lathe profile and a parting off, in two chucks, on a
//! tailstock and with its far end free. How much each chuck holds is not the
//! same, so that one taken for the other moves a cut.
//!
//! Of each file two hashes are kept in `tests/fixtures/held-bar-hashes.json`: of
//! all it says, with what is warned of and what is to be done before a run, and
//! of its lines that are no comment alone. A change to what a header says of the
//! bar changes the first; the second is where the machine goes.
//!
//! The part's corners are to a ten-thousandth, so that no hash hangs on the last
//! digit of a machine's sines.

use std::collections::BTreeMap;

use super::golden::sha256_hex;
use super::turning_tasks::{lathe, part_off, to, Far, Scene, LOW};
use super::*;
use crate::axis::tests::slant::facing;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{test_part, turned};
use crate::timeline::{timeline_given, Cache};
use crate::turn::tests::pocket;

/// What the chuck holds of the bar, and a second one.
const HELD: [f64; 2] = [13.4, 4.9];

const ENDS: [(&str, Far); 3] = [("two-chucks", Far::Chuck(HELD[1])), ("tailstock", Far::Tailstock), ("free", Far::Free)];

/// A bar 100 long and 30 thick, `HELD` as its far end says, in the jaws the machine
/// has by default, a slanting shape drawn on it from 19 to 28 along.
fn held(shape: BarShape, far: Far) -> Scene {
    let mut scene = Scene::bar(shape, far);
    scene.p.base.held.bar_mut().unwrap().in_chuck = Some(HELD[0]);
    scene.p.machine.axis.as_mut().unwrap().jaws = None;
    let drawn = &mut scene.p.design.as_mut().unwrap().regions;
    drawn.truncate(1);
    (drawn[0].id, drawn[0].outer) = (0, vec![[19.0, 10.5], [26.5, 9.0], [28.0, 18.0], [20.5, 20.0]]);
    scene
}

/// Pocketed, and faced from end to end as it lies, at a slant and on a quarter turn.
fn faced(far: Far) -> Scene {
    held(BarShape::Rectangular, far).steps(vec![facing("face", 0.7), pocket("pocket", 0, 2.3), to("slant", 37.0), facing("aslant", 1.1), to("quarter", 270.0), facing("aside", 0.9)])
}

/// Pocketed, a part turned out of it, and parted off.
fn parted(far: Far) -> Scene {
    let part: Vec<_> = turned(&test_part(), 36).iter().map(|t| t.map(|p| p.map(|v| (v * 1e4).round() / 1e4))).collect();
    held(BarShape::Round, far).with(&part, LOW, [0.0; 2]).steps(vec![pocket("pocket", 0, 2.3), lathe("turn", |_| ()), part_off("off", |_| ())])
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

fn kept_in() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/held-bar-hashes.json")
}

fn kept() -> BTreeMap<String, [String; 2]> {
    serde_json::from_str(&std::fs::read_to_string(kept_in()).unwrap()).unwrap()
}

/// The files of `scene`, named `name`, are as they were.
fn as_they_were(name: &str, scene: &Scene) {
    let now = hashes(name, scene);
    let kept: BTreeMap<_, _> = kept().into_iter().filter(|(one, _)| one.starts_with(&format!("{name}-"))).collect();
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

/// Writes the hashes from the code as it is. Run it only when a change to these
/// files is meant, and say so in the commit.
#[test]
#[ignore]
fn write_held_bar_hashes() {
    let all: BTreeMap<_, _> = ENDS.iter().flat_map(|(end, far)| [hashes(&format!("{end}-faced"), &faced(*far)), hashes(&format!("{end}-parted"), &parted(*far))]).flatten().collect();
    std::fs::write(kept_in(), serde_json::to_string_pretty(&all).unwrap() + "\n").unwrap();
}
