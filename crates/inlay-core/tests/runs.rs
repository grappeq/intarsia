// A run's names, however awkward, go through the tool library file as they are.
use inlay_core::tools::{library_from_file_json, library_to_file_json};

#[test]
fn awkward_names_of_a_run_go_through_the_file() {
    let text = include_str!("fixtures/tool-library-v3-full.json");
    let mut lib = library_from_file_json(text).unwrap();
    let names = [
        "a, b [c].nc",
        "yes",
        "true",
        "1e3",
        "- x",
        "k: v",
        "#hash",
        "Ünï ☃ \"q\" \\ x",
        " lead",
        "null",
        "~",
        "0x10",
        "{a}",
        "a\tb",
        "2026-01-01",
    ];
    let mut runs = 0;
    for row in lib.tools.iter_mut().flat_map(|t| t.cutting.iter_mut()) {
        for entry in row.log.iter_mut() {
            if let Some(run) = entry.run.as_mut() {
                run.project = names.join("|").replace('\t', " ");
                run.step = "yes".into();
                run.files = names.iter().map(|s| s.to_string()).collect();
                entry.minutes = Some(0.1);
                runs += 1;
            }
        }
    }
    assert!(runs > 0);
    let json = library_to_file_json(&lib);
    assert_eq!(library_from_file_json(&json).unwrap(), lib);
}
