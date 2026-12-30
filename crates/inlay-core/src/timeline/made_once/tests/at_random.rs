//! The golden lists of more than one step, edited at random, one edit after another through one
//! cache: after each, the list and the previews are as from nothing. What a step's file hangs
//! on is not said here: whatever reads another step and is not in what the file is kept by
//! shows itself as a file from before an edit.
//!
//! The edits are the same in every run. A fault names the project and the edits up to it.

use super::*;
use crate::project::LevelEnds;

/// Numbers one after another from a seed.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32
    }

    fn below(&mut self, most: usize) -> usize {
        (self.next() % most.max(1) as u64) as usize
    }

    fn one<T: Clone>(&mut self, of: &[T]) -> Option<T> {
        (!of.is_empty()).then(|| of[self.below(of.len())].clone())
    }
}

/// `value` of the task changed where it has it, by what stands in the file.
fn typed(task: &mut Task, name: &str, change: impl FnOnce(&mut serde_json::Value)) {
    let mut said = serde_json::to_value(&*task).unwrap();
    if let Some(value) = said.get_mut(name) {
        change(value);
        if let Ok(then) = serde_json::from_value(said) {
            *task = then;
        }
    }
}

/// One edit of a step of `p` taken at random, and what it is; None where it does nothing.
/// `gone` holds the steps that were deleted.
fn edited(p: &Project, gone: &mut Vec<Step>, dice: &mut Dice) -> Option<(String, Project)> {
    let mut then = p.clone();
    let at = dice.below(p.steps.len());
    let regions = &p.design.as_ref()?.regions;
    let tools: Vec<String> = p.tools.iter().map(|tool| tool.id.clone()).collect();
    let step = &mut then.steps[at];
    let named = step.id.clone();
    let what = match dice.below(13) {
        0 if p.steps.len() > 1 => {
            gone.push(then.steps.remove(at));
            "deleted".to_string()
        }
        1 | 2 if !gone.is_empty() => {
            let back = gone.remove(dice.below(gone.len()));
            let said = format!("deleted before and {} put back at", back.id);
            then.steps.insert(dice.below(p.steps.len() + 1), back);
            said
        }
        3 => {
            step.suppressed = !step.suppressed;
            "suppressed or not".to_string()
        }
        4 | 5 => {
            let step = then.steps.remove(at);
            then.steps.insert(dice.below(p.steps.len()), step);
            "moved".to_string()
        }
        6 => {
            let by = [0.6, 0.8, 1.2][dice.below(3)];
            for name in ["depth", "pocketDepth", "engagementDepth", "above"] {
                typed(&mut step.task, name, |value| {
                    if let Some(depth) = value.as_f64() {
                        *value = serde_json::json!(depth * by);
                    }
                });
            }
            format!("{by} as deep")
        }
        7 | 8 => {
            let leave = [0.0, 0.3, 0.5][dice.below(3)];
            step.from_model.as_mut()?.leave = leave;
            format!("leaving {leave}")
        }
        9 => {
            let tool = dice.one(&tools)?;
            typed(&mut step.task, "toolId", |value| *value = serde_json::json!(tool));
            typed(&mut step.task, "clearingToolIds", |value| *value = serde_json::json!([tool]));
            format!("with {tool}")
        }
        10 | 11 => {
            let shape = dice.one(&step.region_ids)?;
            let feature = regions.iter().find(|r| r.id == shape)?.feature.as_ref()?;
            let part = p.base.thickness - feature.floor;
            let depth = part * [0.5, 0.75, 0.9][dice.below(3)];
            let tie = step.from_model.as_mut()?;
            match dice.one(&feature.areas).filter(|area| !area.key.is_empty()) {
                Some(area) => {
                    let depth = (p.base.thickness - area.floor) * [0.5, 0.75, 0.9][dice.below(3)];
                    tie.level_cuts.entry(shape).or_default().insert(area.key, LevelEnds { start: None, depth: Some(depth) });
                }
                None => {
                    tie.depths.insert(shape, depth);
                }
            }
            format!("shape {shape} typed to end short")
        }
        _ => {
            let turns: Vec<usize> = (0..p.steps.len()).filter(|&at| matches!(p.steps[at].task, Task::Turn(_))).collect();
            if let Some(turn) = dice.one(&turns) {
                then.steps.remove(turn);
                "beside a turn taken out".to_string()
            } else {
                let turn = [Turn::by(Axis::X, 180), Turn::by(Axis::Y, 180), Turn::by(Axis::Z, 90)][dice.below(3)];
                then.steps.insert(at, step_of(turn));
                "after a turn put in".to_string()
            }
        }
    };
    // What the page would not let through is no edit.
    (then != *p && !then.steps.is_empty() && then.validate().is_ok()).then(|| (format!("{named} {what}"), then))
}

fn step_of(turn: Turn) -> Step {
    step("turned", Vec::new(), Task::Turn(turn))
}

/// How many edits each list is taken through.
const EDITS: usize = 8;

/// A share of the golden lists of more than one step, each through its edits.
fn edits(share: usize, of: usize) {
    let several = golden_projects().into_iter().filter(|(_, p, _)| p.steps.iter().filter(|s| s.task.cuts()).count() > 1);
    let mut tried = 0;
    for (k, (name, p, parts)) in several.enumerate().skip(share).step_by(of) {
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15 ^ (k as u64 + 1).wrapping_mul(0xD134_2543_DE82_EF95));
        let cache = RefCell::default();
        let (mut now, mut gone, mut told) = (p, Vec::new(), vec![name.to_string()]);
        list(&now, &cache, &parts).ok();
        for _ in 0..EDITS {
            let Some((what, then)) = (0..20).find_map(|_| edited(&now, &mut gone, &mut dice)) else { break };
            now = then;
            told.push(what);
            let said = told.join(", ");
            // Two of the previews, before the list is taken through and after.
            let all = asked(&now);
            let some: Vec<(&str, Part)> = (0..2).filter_map(|_| dice.one(&all)).collect();
            let hold = |when: &str| {
                for &(id, part) in &some {
                    let kept = own(&now, id, part, &cache, &parts);
                    assert!(kept == build::preview_given(&now, id, part, &parts), "{said}: {id} {part:?} {when} the list");
                }
            };
            hold("before");
            let cold = list(&now, &RefCell::default(), &parts);
            assert_eq!(unlike(&list(&now, &cache, &parts), &cold), None, "{said}");
            hold("after");
            tried += 1;
        }
    }
    assert!(tried >= EDITS, "{tried}");
}

#[test]
fn golden_lists_edited_at_random_1() {
    edits(0, 12);
}

#[test]
fn golden_lists_edited_at_random_2() {
    edits(1, 12);
}

#[test]
fn golden_lists_edited_at_random_3() {
    edits(2, 12);
}

#[test]
fn golden_lists_edited_at_random_4() {
    edits(3, 12);
}

#[test]
fn golden_lists_edited_at_random_5() {
    edits(4, 12);
}

#[test]
fn golden_lists_edited_at_random_6() {
    edits(5, 12);
}

#[test]
fn golden_lists_edited_at_random_7() {
    edits(6, 12);
}

#[test]
fn golden_lists_edited_at_random_8() {
    edits(7, 12);
}

#[test]
fn golden_lists_edited_at_random_9() {
    edits(8, 12);
}

#[test]
fn golden_lists_edited_at_random_10() {
    edits(9, 12);
}

#[test]
fn golden_lists_edited_at_random_11() {
    edits(10, 12);
}

#[test]
fn golden_lists_edited_at_random_12() {
    edits(11, 12);
}
