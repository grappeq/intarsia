//! What is built from the stock as it stands after a turn, held as it is.
//!
//! Every side is cut on the one sheet of cells ([`crate::sheet`]): where the
//! material's size is not a whole number of cells, a later side's grid
//! starts `e = w - nx * cell` in along each axis its lie reverses, so that its
//! cells are side 1's. A change to where a later side's grid lies may move a
//! cut built from the stock after a turn by up to a cell. These tests pin,
//! for every kind of step that reads the stock after a turn, each
//! turned about X and about Y on a material of a whole number of cells and on
//! one that is not (and about X then Y on that one):
//!
//! - the files of the list, each by itself, side 1's apart ([`files`]);
//! - what the stock shows where cuts from both sides meet ([`meet`]);
//! - what the check says of what is left between the sides, what joins a
//!   part, what a later step stops short of and the tabs held ([`check`]).
//!
//! Each case is a test of its own, named by its kind, its size and its turns.
//! What is hashed is kept in `tests/fixtures/turned-hashes.json`, by a name a
//! text. With `INTARSIA_GOLDEN_DUMP` set to a folder, every test writes each
//! text it hashes there, a file to a name, so that two runs, before and after
//! a change, can be compared file by file.

use std::collections::BTreeMap;

use crate::turn::Axis;

mod asked;
mod asked_on_edge;
mod bed_files;
mod bevel_under;
mod bevel_under_left;
pub(super) mod both_faces;
mod check;
mod cut_into;
mod edge_break;
mod edge_check;
mod edge_end;
mod edge_free;
mod edge_kinds;
mod edge_lists;
mod edge_round;
mod edge_tabs;
mod edge_twice;
mod edge_warning;
mod edge_web;
mod files;
mod edges;
mod kinds;
mod laid;
mod meet;
mod on_axis;
mod run_out;
mod scenes;
mod setups;
mod shifted;
mod spaced;
mod through_a_list;
mod unlaid;
mod wood;

pub(super) use super::golden::sha256_hex;

/// The material's size: a whole number of cells along both axes, or not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Size {
    Whole,
    Off,
}

impl Size {
    fn name(self) -> &'static str {
        match self {
            Size::Whole => "whole",
            Size::Off => "off",
        }
    }
}

/// How the material is turned over: about X, about Y, or about X then Y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Over {
    X,
    Y,
    XThenY,
}

impl Over {
    fn name(self) -> &'static str {
        match self {
            Over::X => "about-x",
            Over::Y => "about-y",
            Over::XThenY => "about-x-then-y",
        }
    }

    /// The axes of its turns, in order.
    pub(super) fn axes(self) -> &'static [Axis] {
        match self {
            Over::X => &[Axis::X],
            Over::Y => &[Axis::Y],
            Over::XThenY => &[Axis::X, Axis::Y],
        }
    }
}

/// The name of a case: its kind, its size and its turns.
pub(super) fn case_name(kind: &str, size: Size, over: Over) -> String {
    format!("{kind}/{}/{}", size.name(), over.name())
}

/// The size and the turns of every case, in the order the tests have them.
pub(super) const EVERY: [(Size, Over); 5] =
    [(Size::Whole, Over::X), (Size::Whole, Over::Y), (Size::Off, Over::X), (Size::Off, Over::Y), (Size::Off, Over::XThenY)];

/// Where the hashes are kept.
fn hashes_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/turned-hashes.json")
}

fn kept() -> BTreeMap<String, String> {
    serde_json::from_str(&std::fs::read_to_string(hashes_file()).expect("tests/fixtures/turned-hashes.json is there"))
        .expect("tests/fixtures/turned-hashes.json is a map of names to hashes")
}

/// The file a text of `name` is written to in the dump folder.
fn dump_name(name: &str) -> String {
    format!("{}.txt", name.replace('/', "__"))
}

/// With `INTARSIA_GOLDEN_DUMP` set to a folder, writes each text there.
fn dump(texts: &[(String, String)]) {
    let Some(folder) = std::env::var_os("INTARSIA_GOLDEN_DUMP").filter(|f| !f.is_empty()) else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();
    for (name, text) in texts {
        std::fs::write(folder.join(dump_name(name)), text).unwrap();
    }
}

/// Holds the texts of one case, named under `case`, against the hashes
/// kept: each text the same as its hash, and no hash kept under the case
/// that is no longer made. Fails naming every text that moved.
pub(super) fn pin(case: &str, texts: Vec<(String, String)>) {
    dump(&texts);
    let kept = kept();
    let mut wrong = Vec::new();
    for (name, text) in &texts {
        assert!(name.starts_with(&format!("{case}/")), "{name} is not of {case}");
        match kept.get(name) {
            None => wrong.push(format!("{name}: no hash is kept for it")),
            Some(hash) if *hash != sha256_hex(text.as_bytes()) => wrong.push(format!("{name}: it has moved")),
            Some(_) => {}
        }
    }
    for name in kept.keys().filter(|k| k.starts_with(&format!("{case}/"))) {
        if !texts.iter().any(|(n, _)| n == name) {
            wrong.push(format!("{name}: a hash is kept for it, but it is no longer made"));
        }
    }
    assert!(
        wrong.is_empty(),
        "What is built from the stock after a turn is not as it was:\n  {}\n\n\
         To see how far it moved, run the tests with INTARSIA_GOLDEN_DUMP set to a folder \
         outside the tree, at the commit they passed on and after the change, and compare \
         the two folders: each text is a file of its own. Only when the change is meant, \
         write the hashes anew with `cargo test -p inlay-core write_turned_hashes -- --ignored`, \
         and say so in the commit.",
        wrong.join("\n  ")
    );
}

/// Every name and text of every case, made on several threads.
fn every_text() -> Vec<(String, String)> {
    let mut jobs: Vec<Box<dyn Fn() -> Vec<(String, String)> + Send + Sync>> = Vec::new();
    for kind in scenes::KINDS {
        for (size, over) in EVERY {
            jobs.push(Box::new(move || files::texts(kind, size, over)));
            jobs.push(Box::new(move || check::texts(kind, size, over)));
        }
    }
    for (size, over) in EVERY {
        jobs.push(Box::new(move || meet::texts(size, over)));
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            std::thread::Builder::new()
                .stack_size(32 << 20)
                .spawn_scoped(scope, || loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(job) = jobs.get(i) else { break };
                    let texts = job();
                    out.lock().unwrap().extend(texts);
                })
                .unwrap();
        }
    });
    out.into_inner().unwrap()
}

/// Every hash kept is of a case that is made: one whose name is no longer
/// a case would hold nothing.
#[test]
fn every_hash_kept_is_of_a_case_that_is_made() {
    let mut cases: Vec<String> = Vec::new();
    for kind in scenes::KINDS {
        for (size, over) in EVERY {
            cases.push(format!("files/{}", case_name(kind, size, over)));
            cases.push(format!("check/{}", case_name(kind, size, over)));
        }
    }
    for (size, over) in EVERY {
        cases.push(format!("meet/{}/{}", size.name(), over.name()));
    }
    let kept = kept();
    let stray: Vec<&String> = kept.keys().filter(|k| !cases.iter().any(|c| k.starts_with(&format!("{c}/")))).collect();
    assert!(stray.is_empty(), "hashes kept of no case: {stray:?}");
    let missing: Vec<&String> = cases.iter().filter(|c| !kept.keys().any(|k| k.starts_with(&format!("{c}/")))).collect();
    assert!(missing.is_empty(), "cases with no hash kept: {missing:?}");
}

/// Writes `tests/fixtures/turned-hashes.json` from the code as it is. Run
/// it only when a change to what is built after a turn is meant, and say so
/// in the commit: `cargo test -p inlay-core write_turned_hashes -- --ignored`.
#[test]
#[ignore]
fn write_turned_hashes() {
    let texts = every_text();
    dump(&texts);
    let hashes: BTreeMap<String, String> = texts.iter().map(|(name, text)| (name.clone(), sha256_hex(text.as_bytes()))).collect();
    assert_eq!(hashes.len(), texts.len(), "two texts have one name");
    let mut json = serde_json::to_string_pretty(&hashes).unwrap();
    json.push('\n');
    std::fs::write(hashes_file(), json).unwrap();
}

/// Writes a case's tests: one a size and turns, each calling `$pin` with
/// the case's kind, size and turns.
macro_rules! every_case {
    ($pin:path: $($kind:ident),* $(,)?) => {$(
        mod $kind {
            use super::super::{Over, Size};

            fn kind() -> &'static str {
                stringify!($kind)
            }

            #[test]
            fn whole_about_x() {
                $pin(kind(), Size::Whole, Over::X);
            }

            #[test]
            fn whole_about_y() {
                $pin(kind(), Size::Whole, Over::Y);
            }

            #[test]
            fn off_about_x() {
                $pin(kind(), Size::Off, Over::X);
            }

            #[test]
            fn off_about_y() {
                $pin(kind(), Size::Off, Over::Y);
            }

            #[test]
            fn off_about_x_then_y() {
                $pin(kind(), Size::Off, Over::XThenY);
            }
        }
    )*};
}
pub(super) use every_case;

/// A number to a ten-thousandth, as text: what is simulated does not hang
/// on a number's last bits.
pub(super) fn mm(v: f64) -> String {
    let v = (v * 1e4).round() / 1e4;
    format!("{:.4}", if v == 0.0 { 0.0 } else { v })
}

/// A JSON value with every number in it to a ten-thousandth.
pub(super) fn rounded(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Number(n) if !(n.is_i64() || n.is_u64()) => {
            let v = (n.as_f64().unwrap() * 1e4).round() / 1e4;
            serde_json::Number::from_f64(if v == 0.0 { 0.0 } else { v }).map_or(Value::Null, Value::Number)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(rounded).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, rounded(v))).collect()),
        other => other,
    }
}
