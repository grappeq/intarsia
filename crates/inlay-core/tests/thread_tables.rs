// The tables of threads the page picks from are the core's: `web/src/core/thread-tables.json`
// is held to `threads::table`. Run with `UPDATE_THREAD_TABLES=1` to write it afresh.
use inlay_core::threads::{table, Standard};

#[test]
fn the_pages_tables_are_the_cores() {
    let tables: Vec<serde_json::Value> = Standard::ALL
        .iter()
        .map(|standard| serde_json::json!({ "standard": standard, "lines": table(*standard) }))
        .collect();
    let mut text = serde_json::to_string_pretty(&tables).unwrap();
    text.push('\n');
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/core/thread-tables.json");
    if std::env::var_os("UPDATE_THREAD_TABLES").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
    assert_eq!(
        kept, text,
        "web/src/core/thread-tables.json is out of date: run this test with UPDATE_THREAD_TABLES=1"
    );
}
