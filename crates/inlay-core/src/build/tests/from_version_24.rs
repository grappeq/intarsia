//! The files of projects written at version 24, held as they were: reading
//! one at the version now changes nothing of what is cut from it. The
//! hashes were taken with the code as it was at version 24.

use super::golden::sha256_hex;
use crate::project::project_from_file_json;
use crate::timeline::timeline;

/// Every file the list of a project file gives, by its name: each of the
/// stock, then each second file, in the order of the list.
fn texts(file: &str) -> (usize, String) {
    let project = project_from_file_json(file).unwrap();
    let list = timeline(&project).unwrap();
    let mut out = String::new();
    let mut files = 0;
    let built = list.files.iter().map(|f| &f.built).chain(list.parts.iter().map(|f| &f.built));
    for built in built.flatten() {
        files += 1;
        out += &format!("== {}\n{}", built.file_name, built.gcode);
    }
    (files, out)
}

#[test]
fn the_files_of_a_version_24_project_are_byte_for_byte_what_they_were() {
    let mut wrong = Vec::new();
    for (name, file, count, hash) in [
        ("plain", include_str!("../../../tests/fixtures/project-v24.json"), 1, "c776f426578ed0005a3004631a3add88723ded5aec6625aa68c2fe982748c2c4"),
        ("turns", include_str!("../../../tests/fixtures/project-v24-turns.json"), 1, "c6bb3948bc2d95328396941699b368ff98627ee7fc9a8ae7f5f30d7364998973"),
        ("quarter-turns", include_str!("../../../tests/fixtures/project-v24-quarter-turns.json"), 1, "6771287a69821c7c336542160599f4888bae5cc798ce32611a542b203496f7df"),
        ("locate", include_str!("../../../tests/fixtures/project-v24-locate.json"), 4, "c1f1e5aad17ce8c1880d10a4a1bcc9420b41087ba30c4da00b91e96b64aa0e28"),
        ("bottom-shapes", include_str!("../../../tests/fixtures/project-v24-bottom-shapes.json"), 2, "0824e16e060e68eb483ec6ffa6c98408d555f74e3dcf06d1bfe64282428295d7"),
    ] {
        assert!(file.contains("\"formatVersion\": 24"));
        let (files, text) = texts(file);
        // The same file twice.
        assert_eq!(texts(file).1, text, "{name}");
        let now = sha256_hex(text.as_bytes());
        if (files, now.as_str()) != (count, hash) {
            wrong.push(format!("{name}: {files} files, {now}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
