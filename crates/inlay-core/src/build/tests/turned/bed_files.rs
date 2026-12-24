//! The files of whole projects on the bed, held as they were before the core
//! knew of the 4th axis: the hashes were taken from its commit `572d173`, the
//! last on main before slice 6 of `docs/design/setups-plan.md` touched the
//! build, by this same test. What is made for the axis changes none of them.
//!
//! `golden` pins steps one by one and files of several on one side, the tests
//! of `files` lists turned over, `from_version_24` an inlay's list with a
//! glue-up. Here is every kind of step on drawn shapes in one list turned over
//! by hand, with tabs and changes of tool, and a part's shapes cut with the
//! material on its edges, which none of them holds.

use super::scenes::circle;
use super::sha256_hex;
use crate::project::{FromModel, Project, Step, Task};
use crate::timeline::timeline;
use crate::tools::{CuttingSettings, Material, Tool};
use crate::turn::tests::edges::{ids_of, placed, with_block};
use crate::turn::tests::{board, pocket, step};
use crate::turn::{Axis, Face, Turn};

fn by(id: &str, about: Axis, angle: u16) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::by(about, angle)))
}

fn of(id: &str, shapes: Vec<u32>, task: serde_json::Value) -> Step {
    step(id, shapes, serde_json::from_value(task).unwrap())
}

/// `p` with a small end mill, a drill, a thread mill, and rows for each.
fn tooled(mut p: Project) -> Project {
    let row = |feed: f64, plunge: f64, stepover: f64, stepdown: f64| vec![CuttingSettings::new(Material::HARDWOOD, 12000, feed, plunge, stepover, stepdown)];
    p.tools.iter_mut().find(|t| t.id == "t-vbit").unwrap().cutting = row(600.0, 90.0, 0.3, 1.5);
    let small = Tool { id: "t-small".into(), name: "2 mm end mill".into(), diameter: 2.0, ..p.tools[0].clone() };
    let drill = crate::build::tests::drill_project(None, 0.0).tools.pop().unwrap();
    let mut mill = crate::build::tests::thread_project(None, Default::default()).tools.pop().unwrap();
    mill.cutting = row(96.0, 96.0, 0.315, 0.7);
    p.tools.extend([small, drill, mill]);
    p
}

/// Every kind of step on drawn shapes, on both faces.
fn drawn(over: Axis) -> Project {
    let mut p = tooled(board(Vec::new()));
    p.base.thickness = 9.0;
    let regions = &mut p.design.as_mut().unwrap().regions;
    let area = crate::project::DesignRegion { id: 0, outer: vec![[8.0, 6.0], [27.0, 8.5], [24.0, 21.0], [9.0, 17.0]], ..regions[0].clone() };
    *regions = vec![area, circle(1, [36.0, 12.0], 3.3), circle(2, [45.5, 27.0], 3.3)];
    let kinds = |side: &str, deep: f64| {
        let named = |id: &str| format!("{id}{side}");
        let mut two = pocket(&named("pocket"), 0, deep);
        let Task::Pocket { clearing_tool_ids, .. } = &mut two.task else { panic!() };
        clearing_tool_ids.push("t-small".into());
        vec![
            of(&named("facing"), vec![0], serde_json::json!({ "type": "facing", "depth": 0.5, "toolId": "t-endmill" })),
            two,
            of(&named("engraving"), vec![0], serde_json::json!({ "type": "contour", "side": "on", "depth": 0.8, "toolId": "t-vbit" })),
            of(&named("chamfer"), vec![0], serde_json::json!({ "type": "chamfer", "side": "outside", "width": 0.8, "toolId": "t-vbit" })),
            of(&named("drill"), vec![1, 2], serde_json::json!({ "type": "drill", "depth": deep + 1.0, "pause": 1, "toolId": "t-drill" })),
            of(&named("thread"), vec![1, 2], serde_json::json!({ "type": "thread", "diameter": 4.0, "pitch": 0.7, "hand": "left", "depth": deep, "passes": 2, "holesThere": true, "toolId": "t-m4" })),
        ]
    };
    p.steps = kinds("", 2.5);
    p.steps.push(by("over", over, 180));
    p.steps.extend(kinds(" under", 2.0));
    p.steps.push(of("out", vec![0], serde_json::json!({ "type": "contour", "side": "outside", "tabs": true, "toolId": "t-endmill" })));
    p.validate().unwrap();
    p
}

/// The part's outline contoured, with tabs, and its flat areas pocketed: with
/// the back edge up, with the front edge up, with the right one, and turned
/// back over.
fn on_edges() -> Project {
    let mut p = tooled(with_block(&placed(0.0), &[Face::Back, Face::Front, Face::Right, Face::Bottom], Vec::new()));
    let outline = |face: Face| {
        let regions = &p.design.as_ref().unwrap().regions;
        let is = |id: &u32| regions.iter().any(|r| r.id == *id && r.feature.as_ref().unwrap().kind == crate::project::FeatureKind::Outline);
        ids_of(&p, face).into_iter().find(is).unwrap()
    };
    let tied = |mut step: Step| {
        step.from_model = Some(FromModel { margin: 3.0, ..FromModel::default() });
        step
    };
    let clear = |id: &str, face: Face| tied(pocket(id, outline(face), 1.0));
    let around = |id: &str, face: Face, deep: f64| {
        let mut step = tied(of(id, vec![outline(face)], serde_json::json!({ "type": "contour", "side": "outside", "tabs": true, "depth": 1.0, "toolId": "t-small" })));
        step.from_model.as_mut().unwrap().depths = [(outline(face), deep)].into();
        step
    };
    p.steps = vec![
        by("back up", Axis::X, 90),
        clear("back", Face::Back),
        by("front up", Axis::X, 180),
        clear("front", Face::Front),
        around("round the front", Face::Front, 12.0),
        by("level", Axis::X, 90),
        by("right up", Axis::Y, 270),
        clear("right", Face::Right),
        by("flat", Axis::Y, 90),
        by("over", Axis::X, 180),
        clear("under", Face::Bottom),
    ];
    p.validate().unwrap();
    p
}

/// Every file of the list, by its name. Each step is built.
fn texts(p: &Project) -> Vec<(String, String)> {
    let list = timeline(p).unwrap();
    for went in &list.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
    }
    list.files.iter().map(|f| f.built.as_ref().unwrap()).map(|built| (built.file_name.clone(), built.gcode.clone())).collect()
}

#[test]
fn the_files_of_projects_on_the_bed_are_byte_for_byte_what_they_were() {
    let mut wrong = Vec::new();
    for (name, p, count, hash) in [
        ("drawn, over about X", drawn(Axis::X), 2, "c97bbe2411220b24c6e4878157f81b9ee9738d480a4a019ca05a8f06f30aeaab"),
        ("drawn, over about Y", drawn(Axis::Y), 2, "3aea1c1090b7aac28dced487b407c47da3a6e3de9bc267f8575097f39d040945"),
        ("on its edges", on_edges(), 4, "8eee59455afb878159491de1a82825356a36ff958bfb1bd83f93130a15612c75"),
    ] {
        let files = texts(&p);
        let whole: String = files.iter().map(|(name, text)| format!("== {name}\n{text}")).collect();
        if let Some(folder) = std::env::var_os("INTARSIA_GOLDEN_DUMP").filter(|f| !f.is_empty()) {
            std::fs::write(std::path::Path::new(&folder).join(format!("{name}.txt")), &whole).unwrap();
        }
        let again: String = texts(&p).iter().map(|(name, text)| format!("== {name}\n{text}")).collect();
        assert_eq!(whole, again, "{name}");
        assert!(files.iter().all(|(_, text)| text.contains("\nG54\n") && text.contains("G1 ")), "{name}");
        let now = sha256_hex(whole.as_bytes());
        if (files.len(), now.as_str()) != (count, hash) {
            wrong.push(format!("{name}: {} files, {now}", files.len()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
