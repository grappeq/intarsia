//! The simulation's problems in JSON, as `web/src/core/types.ts` has them.

use inlay_core::sim::SimProblem;
use serde_json::{json, Value};

/// To the micrometre, as the files are written.
fn thousandths(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

/// Each problem as `{ line, message, kind }`, and for a rapid move through
/// material `at` beside them: `{ from: [x, y, z], to: [x, y, z], tool, x, y,
/// stood, bit }`. `kind` is one of `rapid`, `bottom`, `flutes`, `shank`,
/// `no-tool`, `stick-out`, `not-flat`, `glued-in`, `locator`, `turning` and
/// `to-axis`. In `at`, mm to the micrometre, in the frame of
/// the board the file is cut on: x and y from its lower-left corner, z from
/// its uncut top face (negative below it), whatever the file's work origin.
/// `from` and `to` are the move's ends, `tool` the file's T number, `x` and
/// `y` the cell where the bit went deepest into material, `stood` how high
/// the material stood there before the move, and `bit` how low the bit came
/// there. See `inlay_core::sim::RapidAt`.
pub(crate) fn problems_json(problems: &[SimProblem]) -> Vec<Value> {
    problems
        .iter()
        .map(|problem| {
            let mut said = json!({ "line": problem.line, "message": problem.message, "kind": problem.kind.name() });
            if let Some(at) = &problem.at {
                let point = |p: [f64; 3]| p.map(thousandths);
                let deepest = &at.deepest;
                said["at"] = json!({
                    "from": point(at.from),
                    "to": point(at.to),
                    "tool": at.tool,
                    "x": thousandths(deepest.x),
                    "y": thousandths(deepest.y),
                    "stood": thousandths(deepest.stood),
                    "bit": thousandths(deepest.bit),
                });
            }
            said
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use inlay_core::sim::{Deepest, ProblemKind, RapidAt};

    #[test]
    fn a_rapid_gives_its_kind_and_place_and_every_other_problem_its_kind_alone() {
        let at = RapidAt {
            from: [20.0, 10.0, 5.0],
            to: [20.0, 10.0, -1.0000001],
            tool: 3,
            deepest: Deepest { x: 20.05, y: 9.95, stood: -0.000_000_2, bit: -1.0 },
        };
        let said = problems_json(&[
            SimProblem::rapid(12, at),
            SimProblem::new(ProblemKind::Shank, 8, "the shank meets material"),
            SimProblem::new(ProblemKind::NoTool, 3, "tool T9 is used but not defined"),
        ]);
        assert_eq!(
            Value::Array(said),
            json!([
                {
                    "line": 12,
                    "message": "a rapid move goes through the stock",
                    "kind": "rapid",
                    "at": { "from": [20.0, 10.0, 5.0], "to": [20.0, 10.0, -1.0], "tool": 3, "x": 20.05, "y": 9.95, "stood": 0.0, "bit": -1.0 },
                },
                { "line": 8, "message": "the shank meets material", "kind": "shank" },
                { "line": 3, "message": "tool T9 is used but not defined", "kind": "no-tool" },
            ])
        );
    }

    #[test]
    fn every_kind_has_its_own_name() {
        let kinds = [
            ProblemKind::Rapid,
            ProblemKind::Bottom,
            ProblemKind::Flutes,
            ProblemKind::Shank,
            ProblemKind::NoTool,
            ProblemKind::StickOut,
            ProblemKind::NotFlat,
            ProblemKind::GluedIn,
            ProblemKind::Locator,
        ];
        let names: Vec<_> = kinds.iter().map(|k| k.name()).collect();
        assert_eq!(names, ["rapid", "bottom", "flutes", "shank", "no-tool", "stick-out", "not-flat", "glued-in", "locator"]);
    }
}
