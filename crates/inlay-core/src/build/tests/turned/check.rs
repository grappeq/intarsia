//! What the check of a list with a turn says, as the page reads it of
//! `StockTimeline.info()`: of each part, what is left between the sides
//! (`leftBetween`) and what still joins it (`stillJoined`); of each step,
//! what it stops short of (`shortOf`), the tabs held (`tabsHeld`), and its
//! errors, warnings and problems, among them what a turn says of its
//! locator holes.

use super::scenes::{scene, Scene};
use super::{case_name, every_case, pin, rounded, Over, Size};
use crate::timeline::{timeline_given, Cache};

/// The check of a case as JSON, every number to a ten-thousandth: one text,
/// named `check/<case>/json`.
pub(super) fn texts(kind: &str, size: Size, over: Over) -> Vec<(String, String)> {
    let Scene { p, parts, maps } = scene(kind, size, over);
    let t = timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"));
    let sides = crate::turn::side_numbers(&p);
    let models: Vec<serde_json::Value> = t
        .models
        .iter()
        .map(|m| {
            let json = serde_json::to_value(m).unwrap();
            serde_json::json!({
                "model": m.model,
                "unchecked": m.unchecked,
                "leftBetween": json.get("leftBetween"),
                "stillJoined": json.get("stillJoined"),
            })
        })
        .collect();
    let steps: Vec<serde_json::Value> = t
        .steps
        .iter()
        .zip(&sides)
        .map(|(went, side)| {
            serde_json::json!({
                "stepId": went.step_id,
                "side": side,
                "errors": went.errors,
                "warnings": went.warnings,
                "problems": went.problems.iter().map(|s| format!("{} {}: {}", s.kind.name(), s.line, s.message)).collect::<Vec<_>>(),
                "shortOf": went.short_of,
                "tabsHeld": went.tabs_held,
            })
        })
        .collect();
    let json = rounded(serde_json::json!({ "models": models, "steps": steps }));
    let mut text = serde_json::to_string_pretty(&json).unwrap();
    text.push('\n');
    vec![(format!("check/{}/json", case_name(kind, size, over)), text)]
}

fn pin_check(kind: &str, size: Size, over: Over) {
    pin(&format!("check/{}", case_name(kind, size, over)), texts(kind, size, over));
}

every_case!(super::pin_check: rest, stands, facing, locate, down_to_part, typed_start);
