//! How high the holder stands over the bed with Z fully up and how far Z goes,
//! which older files and machines hold as `holderAboveBed` and `travelZ`:
//! nothing asks either. A file that has them is read as if it had not, and what
//! was refused for them is given out.

use serde_json::{json, Value};

use super::tests::pocket;
use crate::build::{build, preview, Part};
use crate::project::{project_from_file_json, project_to_file_json, Machine, Project, PROJECT_FORMAT_VERSION};
use crate::timeline::timeline;

/// The two keys, as a machine of an older file has them.
const KEYS: [&str; 2] = ["holderAboveBed", "travelZ"];

/// A pocket on the bed: with no holder typed, with one, and with a grip that
/// leaves the bit 35 mm.
fn pockets() -> [Project; 3] {
    let bare = pocket(2.5);
    let mut held = bare.clone();
    held.machine.holder_diameter = Some(20.0);
    let mut gripped = held.clone();
    gripped.machine.min_grip = Some(10.0);
    [bare, held, gripped]
}

/// The file of `p`, of the version `version`, with `typed` among what its
/// machine holds.
fn old(p: &Project, version: u32, typed: &[(&str, Value)]) -> String {
    let mut file: Value = serde_json::from_str(&project_to_file_json(p)).unwrap();
    file["formatVersion"] = json!(version);
    for (key, value) in typed {
        file["project"]["machine"][*key] = value.clone();
    }
    file.to_string()
}

/// Whatever is there: what was typed, what was refused then, and no number at
/// all. No file is refused for it, and it is not written back.
#[test]
fn a_file_with_the_heights_is_read_as_one_without() {
    let values = [json!(160.0), json!(0), json!(-1), json!(5000), json!(1e300), json!("160"), json!([1]), json!({}), json!(true), Value::Null];
    for p in pockets() {
        let never = project_from_file_json(&project_to_file_json(&p)).unwrap();
        for value in &values {
            for typed in [vec![(KEYS[0], value.clone())], vec![(KEYS[1], value.clone())], KEYS.map(|key| (key, value.clone())).to_vec()] {
                for version in [PROJECT_FORMAT_VERSION, 28, 25] {
                    let read = project_from_file_json(&old(&p, version, &typed)).unwrap();
                    assert_eq!(read, never, "{version} {typed:?}");
                    let written = project_to_file_json(&read);
                    assert_eq!(written, project_to_file_json(&never));
                    assert!(KEYS.iter().all(|key| !written.contains(key)), "{written}");
                }
            }
        }
    }
}

/// A machine by itself, as the page keeps it.
#[test]
fn a_machine_with_the_heights_is_read_as_one_without() {
    for value in [json!(160.0), json!(0), json!("160"), Value::Null] {
        let read: Machine = serde_json::from_value(json!({ "holderAboveBed": value, "travelZ": value, "holderDiameter": 19.0 })).unwrap();
        assert_eq!(read, Machine { holder_diameter: Some(19.0), ..Machine::default() });
        read.validate().unwrap();
        let written = serde_json::to_string(&read).unwrap();
        assert!(KEYS.iter().all(|key| !written.contains(key)), "{written}");
    }
}

/// Files that were refused: Z fully up the collet was 3 mm over the stock and
/// the tool goes 5 over it; Z fully down it was 70 over the bed, too high for
/// the bit to reach the floor; and the file spans 7.5 mm, more than Z went.
/// Each is given out now, as the file without the two is, built, simulated and
/// in the list, and the same twice.
#[test]
fn what_was_refused_for_the_heights_is_given_out_as_the_file_without_them() {
    for p in pockets() {
        let plain = preview(&p, "j", Part::Pocket).unwrap();
        for (above, travel) in [(21.0, 130.0), (200.0, 130.0), (150.0, 5.0)] {
            let read = project_from_file_json(&old(&p, PROJECT_FORMAT_VERSION, &[(KEYS[0], json!(above)), (KEYS[1], json!(travel))])).unwrap();
            assert_eq!(build(&read, "j", Part::Pocket).unwrap().gcode, build(&p, "j", Part::Pocket).unwrap().gcode);
            for _ in 0..2 {
                let now = preview(&read, "j", Part::Pocket).unwrap();
                assert_eq!(now.problems, [], "{above} {travel}");
                assert_eq!(now.built.gcode, plain.built.gcode, "{above} {travel}");
                assert_eq!((&now.built.stick_out, &now.built.before), (&plain.built.stick_out, &plain.built.before));
                let list = timeline(&read).unwrap();
                assert_eq!((list.files[0].errors.as_slice(), list.files[0].problems.as_slice()), (&[][..], &[][..]));
                assert_eq!(list.files[0].built.as_ref().unwrap().gcode, timeline(&p).unwrap().files[0].built.as_ref().unwrap().gcode);
            }
        }
    }
}
