//! Thin WebAssembly wrapper around `inlay-core`. No logic lives here.
//!
//! Structured values cross the boundary as JSON text. The matching
//! TypeScript types are in `web/src/core/types.ts`.

mod axis;
mod bar_angles;
mod bar_thread;
mod clearances;
mod directions;
mod edge_maps;
mod faces;
mod from_angle;
mod from_the_list;
mod gate;
mod grooves;
mod held;
mod jaws;
mod nearest;
mod pages;
mod problems;
mod reach;
mod round_maps;
mod scaled;
mod seen;
mod sides;
mod thread_numbers;
mod tilt;
mod turned;
mod views;

use gate::Gate;
use problems::problems_json;

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use inlay_core::around::BarAngles;
use inlay_core::build;
use inlay_core::feeds;
use inlay_core::import::{dxf, svg};
use inlay_core::model::{Model, Triangle};
use inlay_core::project::{self, Project};
use inlay_core::tools::{self, Tool, ToolLibrary};
use wasm_bindgen::prelude::*;

fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("core values always serialize")
}

fn from_json<T: serde::de::DeserializeOwned>(text: &str, what: &str) -> Result<T, JsError> {
    serde_json::from_str(text)
        .map_err(|e| JsError::new(&format!("Internal error: bad {what} data ({e})")))
}

fn err(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Version of the core, so the UI can show that the module loaded.
#[wasm_bindgen(js_name = coreVersion)]
pub fn core_version() -> String {
    inlay_core::version().to_string()
}

/// Imports an SVG drawing. Returns `SvgImport` as JSON. `gap`: the ends of
/// open outlines are joined across gaps up to this, mm, when it is more
/// than the usual 0.01 mm.
#[wasm_bindgen(js_name = importSvg)]
pub fn import_svg(text: &str, source_name: &str, gap: Option<f64>) -> Result<String, JsError> {
    svg::import_svg_joined(text, source_name, gap.unwrap_or(0.0))
        .map(|v| to_json(&v))
        .map_err(err)
}

/// Imports a DXF drawing, text or binary, from its bytes. Returns
/// `SvgImport` as JSON. `gap` as for an SVG.
#[wasm_bindgen(js_name = importDxf)]
pub fn import_dxf(bytes: &[u8], source_name: &str, gap: Option<f64>) -> Result<String, JsError> {
    dxf::import_dxf_bytes(bytes, source_name, gap.unwrap_or(0.0))
        .map(|v| to_json(&v))
        .map_err(err)
}

/// Reads a project file of any supported version. Returns `Project` as JSON.
#[wasm_bindgen(js_name = projectFromFile)]
pub fn project_from_file(text: &str) -> Result<String, JsError> {
    project::project_from_file_json(text)
        .map(|v| to_json(&v))
        .map_err(err)
}

/// Validates a project and writes it as a project file.
#[wasm_bindgen(js_name = projectToFile)]
pub fn project_to_file(project_json: &str) -> Result<String, JsError> {
    let project: Project = from_json(project_json, "project")?;
    project.validate().map_err(err)?;
    Ok(project::project_to_file_json(&project))
}

/// A small picture of a design, for the list of projects. Takes `Design`
/// as JSON; returns `Thumbnail` as JSON, or null for a design without a size.
#[wasm_bindgen(js_name = designThumbnail)]
pub fn design_thumbnail(design_json: &str) -> Result<String, JsError> {
    let design: inlay_core::project::Design = from_json(design_json, "design")?;
    Ok(to_json(&inlay_core::thumbnail::thumbnail(&design)))
}

/// An area of the drawing as the page gives it to be offset: an outline and
/// its holes.
#[derive(Debug, serde::Deserialize)]
struct Area {
    outer: Vec<[f64; 2]>,
    #[serde(default)]
    holes: Vec<Vec<[f64; 2]>>,
}

/// Each shape offset by `delta` mm on its own, as a filled area: positive
/// outwards, negative inwards, with round corners. Takes `[{outer, holes}]`
/// as JSON; returns, for each shape in turn, the pieces it gives,
/// `[[{outer, holes}]]`: none for a shape of which nothing is left.
#[wasm_bindgen(js_name = offsetShapes)]
pub fn offset_shapes(shapes_json: &str, delta: f64) -> Result<String, JsError> {
    offset_shapes_of(shapes_json, delta).map_err(|e| JsError::new(&e))
}

fn offset_shapes_of(shapes_json: &str, delta: f64) -> Result<String, String> {
    let areas: Vec<Area> =
        serde_json::from_str(shapes_json).map_err(|e| format!("Internal error: bad shapes data ({e})"))?;
    let regions: Vec<inlay_core::geom::Region> = areas
        .into_iter()
        .map(|a| inlay_core::geom::Region::with_holes(a.outer, a.holes))
        .collect();
    let pieces: Vec<Vec<Outline>> = inlay_core::geom::offset::offset_each(&regions, delta)?
        .into_iter()
        .map(|each| {
            each.into_iter()
                .map(|region| Outline {
                    outer: region.outer,
                    holes: region.holes,
                })
                .collect()
        })
        .collect();
    Ok(to_json(&pieces))
}

/// The fingerprint of a model's file, which it is kept and named by: the
/// SHA-256 of its bytes as 64 digits of 0 to 9 and a to f.
#[wasm_bindgen(js_name = modelFingerprint)]
pub fn model_fingerprint(bytes: &[u8]) -> String {
    inlay_core::model::fingerprint(bytes)
}

/// What is to be said of how each model's part sits in the stock. Takes
/// `Project` as JSON; returns `ModelCheck[]` as JSON.
#[wasm_bindgen(js_name = modelChecks)]
pub fn model_checks(project_json: &str) -> Result<String, JsError> {
    let project: Project = from_json(project_json, "project")?;
    project.validate().map_err(err)?;
    Ok(to_json(&project.model_checks()))
}

/// Triangles as the page hands them over, nine numbers each: the x, y and z
/// of three corners. Numbers past the last whole triangle are left out.
fn triangles_of(numbers: &[f32]) -> Vec<Triangle> {
    numbers
        .chunks_exact(9)
        .map(|v| {
            let corner = |i: usize| [v[i] as f64, v[i + 1] as f64, v[i + 2] as f64];
            [corner(0), corner(3), corner(6)]
        })
        .collect()
}

/// One outline of a part seen from above, with the ways through it.
#[derive(serde::Serialize)]
struct Outline {
    outer: Vec<[f64; 2]>,
    holes: Vec<Vec<[f64; 2]>>,
}

/// The outline from above of a model as it is placed in the stock, in the
/// stock's millimetres. `triangles` are those of the model's file, nine
/// numbers each; `placed_json` is its `PlacedModel`. Returns `Outline[]` as
/// JSON: an outer ring and the ways right through it, for each piece.
#[wasm_bindgen(js_name = modelOutline)]
pub fn model_outline(triangles: &[f32], placed_json: &str) -> Result<String, JsError> {
    let placed: inlay_core::project::PlacedModel = from_json(placed_json, "model")?;
    let model = Model::new(&placed.place(&triangles_of(triangles)));
    let outlines: Vec<Outline> = model
        .outline()
        .iter()
        .map(|region| Outline {
            outer: region.outer.clone(),
            holes: region.holes.clone(),
        })
        .collect();
    Ok(to_json(&outlines))
}

/// One shape of a part as the page is told of it: a `DesignRegion` but for
/// its `id` and `layer`, which the page gives.
#[derive(Debug, serde::Serialize)]
struct FoundShape {
    outer: Vec<[f64; 2]>,
    holes: Vec<Vec<[f64; 2]>>,
    feature: inlay_core::project::Feature,
}

/// The shapes of a model's part as it is placed in the stock, largest
/// first, each with its heights above the stock's bottom and its key.
/// `triangles` are those of the model's file, or of the body placed, nine
/// numbers each; `placed_json` is its `PlacedModel`; `faces_json`, where the
/// reader gave them, the faces of the same triangles as `docs/formats.md`
/// writes them, which tell its round holes apart by how they end. Missing,
/// an empty text, `null` or `[]`: none, and the shapes are as without them.
/// Returns `FoundShape[]` as JSON.
#[wasm_bindgen(js_name = modelFeatures)]
pub fn model_features(
    triangles: &[f32],
    placed_json: &str,
    faces_json: Option<String>,
) -> Result<String, JsError> {
    model_features_of(triangles, placed_json, faces_json.as_deref().unwrap_or(""))
        .map(|(shapes, _, _)| to_json(&shapes))
        .map_err(|e| JsError::new(&e))
}

/// As [`model_features`], with what was found of the part that is no shape,
/// for its row in the page's layers: `{"shapes": FoundShape[], "notes": ["…"], "unreached":
/// mm²}`, the last how much of its faces cannot be reached from above, 0
/// without faces.
#[wasm_bindgen(js_name = modelFeaturesNoted)]
pub fn model_features_noted(
    triangles: &[f32],
    placed_json: &str,
    faces_json: Option<String>,
) -> Result<String, JsError> {
    watched(|| model_features_of(triangles, placed_json, faces_json.as_deref().unwrap_or("")))
        .map(|(shapes, notes, unreached)| {
            to_json(&serde_json::json!({ "shapes": shapes, "notes": notes, "unreached": unreached }))
        })
        .map_err(|e| JsError::new(&e))
}

/// A shape of a part as the page holds it: a region of the drawing without
/// its id and layer, or what [`model_features`] gave.
#[derive(Debug, serde::Deserialize)]
struct GivenShape {
    outer: Vec<[f64; 2]>,
    #[serde(default)]
    holes: Vec<Vec<[f64; 2]>>,
    feature: inlay_core::project::Feature,
}

impl GivenShape {
    /// The shape as the core takes it.
    fn taken(self) -> (inlay_core::geom::Region, inlay_core::project::Feature) {
        (inlay_core::geom::Region::with_holes(self.outer, self.holes), self.feature)
    }
}

/// The shapes of a part found anew, when its file changed, matched to those
/// it had: `old_json` the drawing's shapes of that part, `[{outer, holes,
/// feature}]`, `new_json` what [`model_features`] gives for the new file.
/// Returns a JSON array as long as the old one: for each, the index of the
/// new shape it is, or null.
#[wasm_bindgen(js_name = matchFeatures)]
pub fn match_features(old_json: &str, new_json: &str) -> Result<String, JsError> {
    match_features_of(old_json, new_json).map_err(|e| JsError::new(&e))
}

fn match_features_of(old_json: &str, new_json: &str) -> Result<String, String> {
    let read = |json: &str, what: &str| -> Result<Vec<GivenShape>, String> {
        serde_json::from_str(json).map_err(|e| format!("Internal error: bad {what} shapes ({e})"))
    };
    let region = |s: &GivenShape| inlay_core::geom::Region::with_holes(s.outer.clone(), s.holes.clone());
    let old: Vec<(inlay_core::geom::Region, inlay_core::project::Feature)> =
        read(old_json, "old")?.iter().map(|s| (region(s), s.feature.clone())).collect();
    let new: Vec<inlay_core::features::Found> = read(new_json, "new")?
        .iter()
        .map(|s| inlay_core::features::Found {
            region: region(s),
            feature: s.feature.clone(),
        })
        .collect();
    Ok(to_json(&inlay_core::matching::match_features(&old, &new)))
}

/// The levels a step picked on a part's outline, carried to the outline
/// found anew: `picked_json` the step's keys for the outline
/// (`fromModel.levels[id]`), `old_json` the areas the outline kept
/// (`feature.areas`), `new_json` those of the new shape it was matched to.
/// Returns the keys as a JSON array: each picked level's new key, or its
/// own where it is not found again, which the step then says is lost. See
/// `inlay_core::matching::carried_levels`.
#[wasm_bindgen(js_name = carriedLevels)]
pub fn carried_levels(picked_json: &str, old_json: &str, new_json: &str) -> Result<String, JsError> {
    carried_levels_of(picked_json, old_json, new_json).map_err(|e| JsError::new(&e))
}

fn carried_levels_of(picked_json: &str, old_json: &str, new_json: &str) -> Result<String, String> {
    use inlay_core::project::FlatArea;
    let picked: Vec<String> =
        serde_json::from_str(picked_json).map_err(|e| format!("Internal error: bad picked levels ({e})"))?;
    let read = |json: &str, what: &str| -> Result<Vec<FlatArea>, String> {
        serde_json::from_str(json).map_err(|e| format!("Internal error: bad {what} areas ({e})"))
    };
    let (old, new) = (read(old_json, "old")?, read(new_json, "new")?);
    Ok(to_json(&inlay_core::matching::carried_levels(&picked, &old, &new)))
}

/// A placed model when its file has changed: `placed_json` its
/// `PlacedModel`, `old_triangles` and `new_triangles` those of the old file
/// and the new, nine numbers each. Returns the `PlacedModel` as JSON with
/// `at` and `size` put right for the new triangles, so that what the change
/// left as it was lies where it lay; `up`, `tilt`, `turn`, `lift` and `body` as
/// they were.
#[wasm_bindgen(js_name = modelRefitted)]
pub fn model_refitted(placed_json: &str, old_triangles: &[f32], new_triangles: &[f32]) -> Result<String, JsError> {
    model_refitted_of(placed_json, old_triangles, new_triangles).map_err(|e| JsError::new(&e))
}

fn model_refitted_of(placed_json: &str, old: &[f32], new: &[f32]) -> Result<String, String> {
    let placed: inlay_core::project::PlacedModel =
        serde_json::from_str(placed_json).map_err(|e| format!("Internal error: bad model data ({e})"))?;
    placed
        .refitted(&triangles_of(old), &triangles_of(new))
        .map(|p| to_json(&p))
        .ok_or_else(|| "The STEP file has no triangles.".to_string())
}

/// [`model_features`] with its failure as text, which is tested natively:
/// the shapes, and what was found that is none. Faces that cannot be read
/// are left aside, and said to be.
fn model_features_of(
    triangles: &[f32],
    placed_json: &str,
    faces_json: &str,
) -> Result<(Vec<FoundShape>, Vec<String>, f64), String> {
    let placed: inlay_core::project::PlacedModel = serde_json::from_str(placed_json)
        .map_err(|e| format!("Internal error: bad model data ({e})"))?;
    let mut notes = Vec::new();
    let faces = match inlay_core::holes::parse_faces(faces_json) {
        Ok(faces) => faces,
        Err(e) => {
            notes.push(format!("The part's faces could not be read: {e}. Its holes are told from its triangles alone."));
            None
        }
    };
    let found = inlay_core::features::features_with(&triangles_of(triangles), faces.as_deref(), &placed)?;
    notes.extend(found.notes);
    let unreached = found.unreached;
    let shapes: Vec<FoundShape> = found
        .shapes
        .into_iter()
        .map(|found| FoundShape {
            outer: found.region.outer,
            holes: found.region.holes,
            feature: found.feature,
        })
        .collect();
    Ok((shapes, notes, unreached))
}

/// The triangles of a model as its part lies in the stock, for showing it:
/// nine numbers each, in the stock's millimetres, with z up from the
/// stock's bottom. `triangles` are those of the model's file; `placed_json`
/// is its `PlacedModel`.
#[wasm_bindgen(js_name = modelMesh)]
pub fn model_mesh(triangles: &[f32], placed_json: &str) -> Result<Vec<f32>, JsError> {
    let placed: inlay_core::project::PlacedModel = from_json(placed_json, "model")?;
    Ok(placed
        .place(&triangles_of(triangles))
        .iter()
        .flatten()
        .flatten()
        .map(|v| *v as f32)
        .collect())
}

/// The starter set: tools with their cutting rows, and the materials those
/// rows are for. Returns `ToolLibrary` as JSON.
#[wasm_bindgen(js_name = starterLibrary)]
pub fn starter_library() -> String {
    to_json(&inlay_core::starter::library())
}

/// Reads a tool-library file of any supported version. Returns
/// `ToolLibrary` as JSON.
#[wasm_bindgen(js_name = libraryFromFile)]
pub fn library_from_file(text: &str) -> Result<String, JsError> {
    tools::library_from_file_json(text)
        .map(|v| to_json(&v))
        .map_err(err)
}

/// Validates a tool library and writes it as a tool-library file.
#[wasm_bindgen(js_name = libraryToFile)]
pub fn library_to_file(library_json: &str) -> Result<String, JsError> {
    let library: ToolLibrary = from_json(library_json, "tool library")?;
    library.validate().map_err(err)?;
    Ok(tools::library_to_file_json(&library))
}

/// A tool list as a library for Makera CAM (`app` = `cam`) or Makera Studio
/// (`studio`). `now` is the time, ISO-8601 UTC, that Makera Studio's
/// settings without a time of their own are given. Returns
/// `{ bytes, warnings, tools, settings, materials }` as JSON, the bytes as a
/// list of numbers. Fails when Makera CAM could not read the result.
#[wasm_bindgen(js_name = exportMakera)]
pub fn export_makera(library_json: &str, app: &str, now: &str) -> Result<String, JsError> {
    use inlay_core::export::makera;
    let library: ToolLibrary = from_json(library_json, "tool library")?;
    library.validate().map_err(err)?;
    let (built, warnings) = if app == "cam" {
        makera::build_cam(&library).map_err(err)?
    } else {
        makera::build_studio(&library, now)
    };
    let tools: usize = built.groups.iter().map(|g| g.tools.len()).sum();
    let settings: usize = built
        .groups
        .iter()
        .flat_map(|g| &g.tools)
        .map(|t| t.settings.len())
        .sum();
    Ok(serde_json::json!({
        "bytes": makera::write(&built),
        "warnings": warnings,
        "tools": tools,
        "settings": settings,
        "materials": built.materials.len(),
    })
    .to_string())
}

/// A tool list as a Fusion 360 tool library. Returns
/// `{ library, sections: [{ name, text }], warnings, tools, presets }` as
/// JSON: one library with every tool, and the same as one per top-level group.
#[wasm_bindgen(js_name = exportFusion)]
pub fn export_fusion(library_json: &str) -> Result<String, JsError> {
    let library: ToolLibrary = from_json(library_json, "tool library")?;
    library.validate().map_err(err)?;
    let fusion = inlay_core::export::fusion::build_fusion(&library);
    let sections: Vec<serde_json::Value> = fusion
        .sections
        .iter()
        .map(|(name, text)| serde_json::json!({ "name": name, "text": text }))
        .collect();
    Ok(serde_json::json!({
        "library": fusion.library,
        "sections": sections,
        "warnings": fusion.warnings,
        "tools": fusion.tools,
        "presets": fusion.presets,
    })
    .to_string())
}

/// Holds a library that Makera CAM or Makera Studio exported against a tool
/// list. Returns the `MakeraImportPlan` as JSON: what differs, to be ticked.
#[wasm_bindgen(js_name = planMakeraImport)]
pub fn plan_makera_import(library_json: &str, data: &[u8]) -> Result<String, JsError> {
    let library: ToolLibrary = from_json(library_json, "tool library")?;
    let plan = inlay_core::import::makera::plan(&library, data).map_err(err)?;
    Ok(to_json(&plan))
}

/// The tool list with the ticked changes of a plan made to it. `selected_json`
/// is the list of the changes' ids. Returns the `ToolLibrary` as JSON.
#[wasm_bindgen(js_name = applyMakeraImport)]
pub fn apply_makera_import(
    library_json: &str,
    plan_json: &str,
    selected_json: &str,
) -> Result<String, JsError> {
    let library: ToolLibrary = from_json(library_json, "tool library")?;
    let plan: inlay_core::import::makera::Plan = from_json(plan_json, "import plan")?;
    let selected: Vec<String> = from_json(selected_json, "selected changes")?;
    let out = inlay_core::import::makera::apply_plan(&library, &plan, &selected).map_err(err)?;
    Ok(to_json(&out))
}

/// A starting point for a tool's cutting settings in a material, from the
/// feeds model. `options_json` is `FeedOptions`; returns `FeedSuggestion` as
/// JSON, whose status says whether there are values and whether to trust them.
#[wasm_bindgen(js_name = suggestFeeds)]
pub fn suggest_feeds(
    tool_json: &str,
    material: &str,
    options_json: &str,
) -> Result<String, JsError> {
    let tool: Tool = from_json(tool_json, "tool")?;
    let options: feeds::Options = from_json(options_json, "feed options")?;
    Ok(to_json(&feeds::suggest_for(&tool, material, &options)))
}

/// The feeds model's suggestion for a tool and material at each of its five
/// stops, gentlest first. `flags_json` is `{ ramping, adaptive, lubricated }`.
/// Returns `FeedSuggestion[]` as JSON.
#[wasm_bindgen(js_name = suggestStops)]
pub fn suggest_stops(tool_json: &str, material: &str, flags_json: &str) -> Result<String, JsError> {
    #[derive(serde::Deserialize)]
    struct Flags {
        ramping: bool,
        adaptive: bool,
        lubricated: bool,
        #[serde(default)]
        spindle: feeds::Spindle,
    }
    let tool: Tool = from_json(tool_json, "tool")?;
    let flags: Flags = from_json(flags_json, "feed flags")?;
    Ok(to_json(&feeds::suggest_stops(
        &tool,
        material,
        flags.ramping,
        flags.adaptive,
        flags.lubricated,
        flags.spindle,
    )))
}

/// Everything the feeds model has for one cutting row: every stop with and
/// without a ramped entry, adaptive clearing and lubrication, where to start,
/// and what the row's own numbers are checked against. `profile_json` is the
/// row's `Profile`, or `null` for a plain row; `machine_json` the `Machine`
/// whose spindle speeds the suggestions keep to. Returns `FeedEntry` as JSON.
#[wasm_bindgen(js_name = suggestEntry)]
pub fn suggest_entry(
    tool_json: &str,
    material: &str,
    profile_json: &str,
    machine_json: &str,
) -> Result<String, JsError> {
    let tool: Tool = from_json(tool_json, "tool")?;
    let machine: inlay_core::project::Machine = from_json(machine_json, "machine")?;
    let profile: Option<inlay_core::tools::Profile> = from_json(profile_json, "profile")?;
    Ok(to_json(&feeds::suggest_entry(
        &tool,
        material,
        profile.as_ref(),
        feeds::Spindle::of(&machine),
    )))
}

/// Holds a cutting row's numbers against the feeds model. `values_json` is
/// `{ rpm, feed, plunge, stepover, stepdown, adaptive }` and `machine_json`
/// the `Machine`. Returns `RowCheck` as JSON.
#[wasm_bindgen(js_name = checkRow)]
pub fn check_row(
    tool_json: &str,
    material: &str,
    values_json: &str,
    machine_json: &str,
) -> Result<String, JsError> {
    let machine: inlay_core::project::Machine = from_json(machine_json, "machine")?;
    #[derive(serde::Deserialize)]
    struct Numbers {
        rpm: u32,
        feed: f64,
        plunge: f64,
        /// mm.
        stepover: f64,
        stepdown: f64,
        /// The row is for adaptive clearing.
        adaptive: bool,
    }
    let tool: Tool = from_json(tool_json, "tool")?;
    let v: Numbers = from_json(values_json, "row values")?;
    Ok(to_json(&feeds::check_row(
        &tool,
        material,
        v.rpm,
        v.feed,
        v.plunge,
        v.stepover,
        v.stepdown,
        v.adaptive,
        feeds::Spindle::of(&machine),
    )))
}

/// What wants looking at in a tool list: failed and unconfirmed results,
/// things to check, and what is missing. Returns `Attention[]` as JSON.
#[wasm_bindgen(js_name = needsAttention)]
pub fn needs_attention(tools_json: &str) -> Result<String, JsError> {
    let list: Vec<Tool> = from_json(tools_json, "tool list")?;
    Ok(to_json(&tools::needs_attention(&list)))
}

/// The standard name to offer for a tool. `named` is the name a V-bit is read
/// by (the one it is saved under); `taken_json` every other tool's name and
/// shown name. Returns `{ name, accepted }` as JSON, or `null`.
#[wasm_bindgen(js_name = suggestName)]
pub fn suggest_name(tool_json: &str, named: &str, taken_json: &str) -> Result<String, JsError> {
    let tool: Tool = from_json(tool_json, "tool")?;
    let taken: Vec<String> = from_json(taken_json, "taken names")?;
    Ok(to_json(&inlay_core::naming::suggest(&tool, named, &taken)))
}

/// Why Makera CAM could not read a tool's shown name, or nothing when it can
/// or the tool does not go there.
#[wasm_bindgen(js_name = camNameProblem)]
pub fn cam_name_problem(tool_json: &str) -> Result<Option<String>, JsError> {
    let tool: Tool = from_json(tool_json, "tool")?;
    Ok(inlay_core::naming::cam_name_problem(&tool))
}

/// Checks one tool. Returns the problem as text, or nothing when it is valid.
#[wasm_bindgen(js_name = validateTool)]
pub fn validate_tool(tool_json: &str) -> Result<Option<String>, JsError> {
    let tool: Tool = from_json(tool_json, "tool")?;
    Ok(tool.validate().err())
}

fn tool_of(tool_json: &str) -> Result<Tool, String> {
    serde_json::from_str(tool_json).map_err(|e| format!("Internal error: bad tool data ({e})"))
}

/// The height of the ridges that passes `stepover` mm apart leave on a flat
/// floor, mm, for a ball end mill. Nothing for any other kind, for a
/// stepover below 0, and for one wider than the tool, whose passes do not
/// meet.
#[wasm_bindgen(js_name = scallopHeight)]
pub fn scallop_height(tool_json: &str, stepover: f64) -> Result<Option<f64>, JsError> {
    scallop_height_of(tool_json, stepover).map_err(|e| JsError::new(&e))
}

fn scallop_height_of(tool_json: &str, stepover: f64) -> Result<Option<f64>, String> {
    Ok(tool_of(tool_json)?.scallop_height(stepover))
}

/// The stepover, mm, whose ridges on a flat floor are `height` mm high, for
/// a ball end mill: at most the tool's diameter. Nothing for any other kind,
/// and for a height below 0.
#[wasm_bindgen(js_name = stepoverForScallop)]
pub fn stepover_for_scallop(tool_json: &str, height: f64) -> Result<Option<f64>, JsError> {
    stepover_for_scallop_of(tool_json, height).map_err(|e| JsError::new(&e))
}

fn stepover_for_scallop_of(tool_json: &str, height: f64) -> Result<Option<f64>, String> {
    Ok(tool_of(tool_json)?.stepover_for_scallop(height))
}

/// The result of building one part's file and simulating it.
#[wasm_bindgen]
pub struct PocketPreview {
    preview: Rc<build::Preview>,
    gate: Gate,
    /// Of a step shown out of the list: see [`from_the_list`].
    listed: Option<from_the_list::Listed>,
}

/// The last simulated pocket and plug, kept so that checking their fit does
/// not simulate them a second time. Keyed by the project as it is cut, what
/// its steps were last generated as left out, and the step.
struct Kept {
    key: u64,
    part: build::Part,
    preview: Rc<build::Preview>,
}

thread_local! {
    static KEPT: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
}

fn key_of(project_json: &str, step_id: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    project_json.hash(&mut hasher);
    step_id.hash(&mut hasher);
    hasher.finish()
}

/// The simulated part for exactly this project and step: the kept one, or a
/// fresh one, which is then kept. At most one of each part is kept.
fn preview_of(
    project: &Project,
    step_id: &str,
    part: build::Part,
    parts: &inlay_core::parts::Parts,
) -> Result<Rc<build::Preview>, Vec<String>> {
    // Kept by the project as it is cut: what a step was last generated as
    // changes nothing.
    let cut = Project {
        steps: project
            .steps
            .iter()
            .map(|s| project::Step {
                from_model: s.from_model.as_ref().map(|f| f.as_cut()),
                ..s.clone()
            })
            .collect(),
        ..project.clone()
    };
    // A step that is built from the placed parts is known by which of them
    // were at hand too: what was built without a part does not answer for
    // the build made once it is given.
    let at_hand = at_hand_of(project, step_id, parts);
    let key = key_of(&format!("{}{at_hand}", to_json(&cut)), step_id);
    let kept = KEPT.with(|k| {
        k.borrow()
            .iter()
            .find(|e| e.key == key && e.part == part)
            .map(|e| e.preview.clone())
    });
    if let Some(preview) = kept {
        return Ok(preview);
    }
    // The file itself is taken from the list, where it has made it, and is there for the list:
    // the list is handed this very preview, and holds no other.
    let preview = TIMELINE.with(|kept| inlay_core::timeline::own_preview(project, step_id, part, kept, parts))?;
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        k.retain(|e| e.part != part);
        k.push(Kept {
            key,
            part,
            preview: preview.clone(),
        });
    });
    Ok(preview)
}

/// What a build of a step hangs on beyond the project's text: of each part it
/// is built from, the key it is at hand under, or that it is not at hand.
/// Empty for a step that is built from none.
fn at_hand_of(project: &Project, step_id: &str, parts: &inlay_core::parts::Parts) -> String {
    let Some(step) = project.steps.iter().find(|s| s.id == step_id) else {
        return String::new();
    };
    let models = project.design.as_ref().map_or(&[][..], |d| &d.models[..]);
    inlay_core::parts::wanted_by(project, step)
        .iter()
        .map(|id| {
            let here = parts.get(*id).is_some() && models.iter().any(|m| m.id == *id);
            let key = models.iter().find(|m| m.id == *id).map(inlay_core::parts::part_key).unwrap_or_default();
            format!("|part {id} {}", if here { key } else { "not here".into() })
        })
        .collect()
}

fn reasons(reasons: Vec<String>) -> JsError {
    JsError::new(&reasons.join("\n"))
}

#[wasm_bindgen]
impl PocketPreview {
    /// `PreviewInfo` as JSON: the G-code (as [`Gate::built`] gives it),
    /// statistics, warnings, problems (each as [`problems_json`] gives it), what the simulation found worth
    /// checking, the cell the stock was cut on, mm, and the height map's dimensions. Of a
    /// step shown out of the list, whose heights are thinned, also `fromList`, true,
    /// `start`, where the first cell begins, `[x, y]` mm, and `against`, as the list's step
    /// has it.
    #[wasm_bindgen(getter)]
    pub fn info(&self) -> String {
        let p = &self.preview;
        let problems = problems_json(&p.problems);
        let mut info = serde_json::json!({
            "built": self.gate.built(&p.built),
            "problems": problems,
            "checks": p.checks,
            "cell": p.map.cell,
            "simulatedCell": p.map.cell,
            "nx": p.map.nx,
            "ny": p.map.ny,
        });
        if let Some(listed) = &self.listed {
            listed.put_in(p.map.start, &mut info);
        }
        info.to_string()
    }

    /// Stock height per cell, row by row from Y = 0, each row from X = 0.
    #[wasm_bindgen(getter)]
    pub fn heights(&self) -> Vec<f32> {
        self.preview.map.z.clone()
    }

    /// The tool's path as read back from the G-code: nine numbers per
    /// straight piece, `x0 y0 z0 x1 y1 z1 rapid tool line` (rapid is 1 or
    /// 0, tool the tool's number, line the line of the file).
    #[wasm_bindgen(getter)]
    pub fn path(&self) -> Vec<f32> {
        path_of(&self.preview.built.interpreted.segments)
    }
}

/// To a hundredth.
fn hundredths(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// A tool path as nine numbers per straight piece.
fn path_of(segments: &[inlay_core::gcode::Segment]) -> Vec<f32> {
    let mut out = Vec::with_capacity(segments.len() * 9);
    for s in segments {
        out.extend(s.from.iter().chain(s.to.iter()).map(|v| *v as f32));
        out.push(if s.rapid { 1.0 } else { 0.0 });
        out.push(s.tool as f32);
        out.push(s.line as f32);
    }
    out
}

/// The stock taken through every inlay and operation of a project, in the
/// order of the list.
#[wasm_bindgen]
pub struct StockTimeline {
    timeline: inlay_core::timeline::Timeline,
    /// Of each step, the side it is cut from, how the material lies, and on
    /// the 4th axis its angle.
    sides: Vec<sides::SideOfStep>,
    gate: Gate,
    /// None on the bed.
    bar: Option<BarAngles>,
}

impl StockTimeline {
    /// The timeline of `project`, as it is handed to the page.
    fn of(timeline: inlay_core::timeline::Timeline, project: &Project) -> StockTimeline {
        StockTimeline { timeline, sides: sides::sides_of(project), gate: Gate::of(project), bar: BarAngles::of(project) }
    }
}

#[wasm_bindgen]
impl StockTimeline {
    /// `TimelineInfo` as JSON: the grid (its `nx`, `ny` and `thickness` the
    /// material's as it first lay: each stock has its own, as it lies, from
    /// `gridSize` and `thicknessAsItLies`), the inlays glued in, the files
    /// for the stock, and each step with its problems (each as
    /// [`problems_json`] gives it, as are a file's and a part's), errors and seat, and
    /// what the stock holds over each part checked after it and what it cut
    /// into it (`against`), and the side it is cut from (`side`, as
    /// `stepSides` gives it), with `turnsOnAxis` beside `byHand` on a turn on
    /// the 4th axis alone; the files as [`Gate::built`] gives them;
    /// the smallest difference said; and each of the drawing's models as the list leaves it (`models`).
    #[wasm_bindgen(getter)]
    pub fn info(&self) -> String {
        let t = &self.timeline;
        let files: Vec<_> = t
            .files
            .iter()
            .map(|file| {
                serde_json::json!({
                    "stepIds": file.step_ids,
                    "built": file.built.as_ref().map(|built| self.gate.built(built)),
                    "complete": file.complete,
                    "errors": file.errors,
                    "problems": problems_json(&file.problems),
                })
            })
            .collect();
        let parts: Vec<_> = t
            .parts
            .iter()
            .map(|part| {
                serde_json::json!({
                    "stepId": part.step_id,
                    "built": part.built.as_ref().map(|built| self.gate.built(built)),
                    "errors": part.errors,
                    "problems": problems_json(&part.problems),
                    "checks": part.checks,
                })
            })
            .collect();
        let steps: Vec<_> = t
            .steps
            .iter()
            .map(|step| {
                let mut went = serde_json::json!({
                    "stepId": step.step_id,
                    "byHand": step.by_hand,
                    "file": step.file,
                    "problems": problems_json(&step.problems),
                    "errors": step.errors,
                    "countsAsCut": inlay_core::build::counts_as_cut(step),
                    "warnings": step.warnings,
                    "seat": step.seat,
                    "startsAbove": step.starts_above,
                    "suppressed": step.suppressed,
                    "tied": step.tied,
                    "against": step.against,
                    "side": self.sides.iter().find(|s| s.side.step_id == step.step_id),
                    "stats": step
                        .part
                        .as_deref()
                        .and_then(|part| part.as_ref().ok())
                        .map(|built| &built.stats),
                });
                if step.turns_on_axis {
                    went["turnsOnAxis"] = true.into();
                }
                // Only for a step whose stretch was run on the stock: not one
                // done by hand, suppressed or not made.
                if let (Some(feed), Some(air)) = (step.feed_minutes, step.air_minutes) {
                    went["feedMinutes"] = serde_json::json!(hundredths(feed));
                    went["airMinutes"] = serde_json::json!(hundredths(air));
                }
                if !step.rest_without.is_empty() {
                    went["restWithout"] = serde_json::json!(step.rest_without);
                }
                if let Some(short) = &step.short_of {
                    went["shortOf"] = serde_json::json!(short);
                }
                if let Some(held) = &step.tabs_held {
                    went["tabsHeld"] = serde_json::json!(held);
                }
                went
            })
            .collect();
        serde_json::json!({
            "cell": t.cell,
            "nx": t.nx,
            "ny": t.ny,
            "simulatedCell": t.simulated_cell,
            "thickness": t.thickness,
            "glued": t.glued,
            "files": files,
            "parts": parts,
            "steps": steps,
            "smallest": t.smallest,
            "models": t.models,
            "overlaps": t.overlaps,
        })
        .to_string()
    }

    /// Stock height per cell at a point of the list: 0 for the fresh
    /// stock, `n` for the stock after step `n`.
    pub fn heights(&self, at: usize) -> Vec<f32> {
        self.timeline
            .snapshots
            .get(at)
            .map(|s| s.heights.clone())
            .unwrap_or_default()
    }

    /// Whose piece each cell is in at that point: 0 for the stock's own,
    /// else the number of a glued-in inlay, counted from 1.
    pub fn owners(&self, at: usize) -> Vec<u8> {
        self.timeline
            .snapshots
            .get(at)
            .map(|s| s.owners.clone())
            .unwrap_or_default()
    }

    /// Where a cell is in a glued-in piece at that point: the height of that
    /// piece's underside. NaN elsewhere.
    pub fn unders(&self, at: usize) -> Vec<f32> {
        self.timeline
            .snapshots
            .get(at)
            .map(|s| s.unders.clone())
            .unwrap_or_default()
    }

    /// And the surface that piece was put on. NaN elsewhere.
    pub fn floors(&self, at: usize) -> Vec<f32> {
        self.timeline
            .snapshots
            .get(at)
            .map(|s| s.floors.clone())
            .unwrap_or_default()
    }

    /// The difference from the parts checked at that point, thinned as the
    /// heights are: per cell the worst of its block, positive for material left
    /// and negative for a cut into a part, mm; NaN off the parts and where
    /// nothing is said. Empty where no part is checked.
    pub fn against(&self, at: usize) -> Vec<f32> {
        self.timeline
            .snapshots
            .get(at)
            .map(|s| s.against.clone())
            .unwrap_or_default()
    }

    /// Per cell of [`StockTimeline::against`], its bits: 1 on a part, 2 the
    /// difference on a sloped face, 4 a cut by a drawn step, 8 a cut by a
    /// step tied to the model, 16 material left between two sides, its
    /// thickness. Empty where no part is checked.
    #[wasm_bindgen(js_name = againstKinds)]
    pub fn against_kinds(&self, at: usize) -> Vec<u8> {
        self.timeline
            .snapshots
            .get(at)
            .map(|s| s.against_kinds.clone())
            .unwrap_or_default()
    }

    /// The tool path of a step: its stretch of its file, as a preview's
    /// path, with the file's lines and tool numbers. Empty for a step
    /// without a file.
    pub fn path(&self, step: usize) -> Vec<f32> {
        self.timeline
            .steps
            .get(step)
            .map(|s| path_of(&s.segments))
            .unwrap_or_default()
    }
}

thread_local! {
    static TIMELINE: RefCell<inlay_core::timeline::Cache> = RefCell::new(Default::default());
    static PROGRESS: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}

/// Sets who is told how far long work is, or with nothing, nobody. The
/// listener is called with the stage's name, how many of its parts are done
/// and how many there are (both 0 for a stage that is not counted), while a
/// call that builds a file, cuts a board, takes the stock through the list or
/// finds a part's shapes is going on. What a call gives does not depend on it.
#[wasm_bindgen(js_name = setProgress)]
pub fn set_progress(listener: Option<js_sys::Function>) {
    PROGRESS.with(|p| *p.borrow_mut() = listener);
}

/// Does `work`, telling the listener of [`set_progress`] how far it is.
fn watched<T>(work: impl FnOnce() -> T) -> T {
    let Some(listener) = PROGRESS.with(|p| p.borrow().clone()) else {
        return work();
    };
    inlay_core::progress::watch(
        move |r| {
            // A listener that fails is not the work's business.
            let _ = listener.call3(
                &JsValue::NULL,
                &JsValue::from_str(r.stage.name()),
                &JsValue::from(r.done),
                &JsValue::from(r.total),
            );
        },
        work,
    )
}

/// Takes the stock through every inlay and operation of the project.
#[wasm_bindgen(js_name = stockTimeline)]
pub fn stock_timeline(project_json: &str) -> Result<StockTimeline, JsError> {
    watched(|| stock_timeline_now(project_json))
}

fn stock_timeline_now(project_json: &str) -> Result<StockTimeline, JsError> {
    let project: Project = from_json(project_json, "project")?;
    project.validate().map_err(err)?;
    let parts = parts_for(&project);
    // What the last call came to is kept, so that only the steps from the
    // first that changed are done again.
    TIMELINE.with(|kept| {
        MODEL_MAPS.with(|maps| inlay_core::timeline::timeline_given(&project, &mut kept.borrow_mut(), Some(&maps.borrow()), &parts))
            .map(|timeline| StockTimeline::of(timeline, &project))
            .map_err(reasons)
    })
}

/// One file for the picked entries of the list, as `Built` JSON: what the
/// timeline joins from one step done by hand to the next, of these entries
/// only, as [`Gate::built`] gives it. `step_ids_json` is a JSON list of ids.
/// Fails with every reason, one per line; for a file whose text is not given
/// out, with that line alone ([`Gate::passed`]).
#[wasm_bindgen(js_name = exportSteps)]
pub fn export_steps(project_json: &str, step_ids_json: &str) -> Result<String, JsError> {
    watched(|| export_steps_now(project_json, step_ids_json).map_err(|e| JsError::new(&e)))
}

fn export_steps_now(project_json: &str, step_ids_json: &str) -> Result<String, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let step_ids: Vec<String> = serde_json::from_str(step_ids_json).map_err(|e| format!("Internal error: bad steps data ({e})"))?;
    project.validate().map_err(|e| e.to_string())?;
    let gate = Gate::of(&project);
    // The list is taken through from what is kept: for a project that has
    // just been worked out, nothing is built or cut again.
    let parts = parts_for(&project);
    let built = TIMELINE
        .with(|kept| inlay_core::timeline::export_given(&project, &step_ids, &mut kept.borrow_mut(), &parts))
        .map_err(|reasons| reasons.join("\n"))?;
    gate.passed(&built)?;
    Ok(gate.built(&built).to_string())
}

/// Builds the G-code for one part of a step ("pocket" or "plug") and
/// simulates it. Fails with every reason, one per line.
#[wasm_bindgen(js_name = previewPart)]
pub fn preview_part(
    project_json: &str,
    step_id: &str,
    part: &str,
) -> Result<PocketPreview, JsError> {
    watched(|| preview_part_now(project_json, step_id, part))
}

fn preview_part_now(
    project_json: &str,
    step_id: &str,
    part: &str,
) -> Result<PocketPreview, JsError> {
    let project: Project = from_json(project_json, "project")?;
    project.validate().map_err(err)?;
    let part = match part {
        "pocket" => build::Part::Pocket,
        "plug" => build::Part::Plug,
        other => return Err(JsError::new(&format!("Unknown part \"{other}\"."))),
    };
    // In a list that turns the bar in its cuts every step is shown on the stock as the
    // list has it: a flat board of its own cannot hold what such a cut takes off.
    if part == build::Part::Pocket {
        if let Some(listed) = from_the_list::preview(&project, step_id) {
            return listed.map_err(reasons);
        }
    }
    let parts = parts_for(&project);
    let gate = Gate::of(&project);
    // A pocket that clears only what is left, or a pocket or a contour that
    // stands on the stock by a start typed or a short bit, is the file the list made for it, on the
    // stock as it stands at its place: the stock is taken through
    // the list for it, from what is kept. By itself it is simulated on a
    // fresh board with what the steps before cut to its floor taken out.
    if part == build::Part::Pocket {
        let listed = TIMELINE.with(|kept| inlay_core::timeline::listed_part_given(&project, step_id, &mut kept.borrow_mut(), &parts));
        if let Some(built) = listed {
            return built
                .map(|built| PocketPreview {
                    preview: Rc::new(build::preview_built(built)),
                    gate,
                    listed: None,
                })
                .map_err(reasons);
        }
    }
    // A facing that takes the material above the surface from the list starts
    // where that material stands on the stock, as its part of the stock's file
    // does: the stock is taken through the list for it, from what is kept.
    let standing = (part == build::Part::Pocket)
        .then(|| {
            TIMELINE.with(|kept| {
                inlay_core::timeline::starts_above_given(&project, step_id, &mut kept.borrow_mut(), &parts)
            })
        })
        .flatten();
    if standing.is_some() {
        return build::preview_standing(&project, step_id, part, standing, &parts)
            .map(|preview| PocketPreview {
                preview: Rc::new(preview),
                gate,
                listed: None,
            })
            .map_err(reasons);
    }
    preview_of(&project, step_id, part, &parts)
        .map(|preview| PocketPreview { preview, gate, listed: None })
        .map_err(reasons)
}

/// For a facing: how far above the surface its first pass begins, as given
/// or as the list gives it. `None` for any other step.
#[wasm_bindgen(js_name = facingStart)]
pub fn facing_start(project_json: &str, step_id: &str) -> Result<Option<f64>, JsError> {
    let project: Project = from_json(project_json, "project")?;
    Ok(build::facing_start(&project, step_id).map(|(_, above)| above))
}

/// For a chamfer: how its edge would be cut, pass by pass, as JSON:
/// `{"plan": …}` or `{"problem": "…"}`. `None` for any other step.
#[wasm_bindgen(js_name = chamferPlan)]
pub fn chamfer_plan(project_json: &str, step_id: &str) -> Result<Option<String>, JsError> {
    let project: Project = from_json(project_json, "project")?;
    Ok(
        build::chamfer_plan(&project, step_id).map(|planned| match planned {
            Ok(plan) => to_json(&serde_json::json!({ "plan": plan })),
            Err(problem) => to_json(&serde_json::json!({ "problem": problem })),
        }),
    )
}

/// How wide a bevel each tool of `tools_json` cuts from one track, its tip
/// `tip_clearance` clear of the edge, mm, as a chamfer judges it: a JSON
/// array, in the tools' order, of a width or null for a tool that is no
/// V-bit.
#[wasm_bindgen(js_name = oneTrackWidths)]
pub fn one_track_widths(tools_json: &str, tip_clearance: f64) -> Result<String, JsError> {
    let tools: Vec<Tool> = from_json(tools_json, "tools")?;
    Ok(to_json(&build::one_track_widths(&tools, tip_clearance)))
}

/// The wood as it stands before a pocket, a contour or a drilling tied to the
/// model, all depths mm below the stock's surface, as JSON:
/// `{"shapes": {"7": {"over", "reachFrom"}}, "levels": {"0": {"area@…": …}},
/// "line": {"length", "wood": […]}, "after": ["Facing 1"]}`. `line_json` is
/// a line across the stock, `[[x, y], [x, y]]`, or `null`: without one there
/// is no `line`. `None` for any other step, and where the stock cannot be
/// worked out. The list is gone on with from what is kept, which stays as
/// it is.
#[wasm_bindgen(js_name = stepWood)]
pub fn step_wood(project_json: &str, step_id: &str, line_json: Option<String>) -> Result<Option<String>, JsError> {
    watched(|| step_wood_of(project_json, step_id, line_json.as_deref()).map_err(|e| JsError::new(&e)))
}

/// [`step_wood`] with its failure as text, which is tested natively.
fn step_wood_of(project_json: &str, step_id: &str, line_json: Option<&str>) -> Result<Option<String>, String> {
    let bad = |e: serde_json::Error| format!("Internal error: bad project data ({e})");
    let project: Project = serde_json::from_str(project_json).map_err(bad)?;
    project.validate()?;
    let line: Option<[[f64; 2]; 2]> =
        serde_json::from_str(line_json.unwrap_or("null")).map_err(|e| format!("Internal error: bad line data ({e})"))?;
    if line.iter().flatten().flatten().any(|v| !v.is_finite()) {
        return Err("Internal error: bad line data (a place that is no number)".into());
    }
    let parts = parts_for(&project);
    let wood = TIMELINE
        .with(|kept| inlay_core::timeline::wood_before(&project, step_id, line, &mut kept.borrow_mut(), &parts));
    Ok(wood.map(|wood| to_json(&wood)))
}

/// From where to where a step cuts each of its shapes, as JSON:
/// `{"cuts": ShapeCut[]}`, or `{"refused": ["…"]}` with everything that keeps
/// it from being cut as it is. `None` for a step not in the project.
#[wasm_bindgen(js_name = stepCuts)]
pub fn step_cuts(project_json: &str, step_id: &str) -> Result<Option<String>, JsError> {
    step_cuts_of(project_json, step_id).map_err(|e| JsError::new(&e))
}

/// [`step_cuts`] with its failure as text, which is tested natively.
fn step_cuts_of(project_json: &str, step_id: &str) -> Result<Option<String>, String> {
    let project: Project = serde_json::from_str(project_json)
        .map_err(|e| format!("Internal error: bad project data ({e})"))?;
    project.validate()?;
    let Some(index) = project.steps.iter().position(|s| s.id == step_id) else {
        return Ok(None);
    };
    // As the material lies at the step: the part's shapes of the face up,
    // and nothing of a face not up.
    let refused = inlay_core::turn::refusals(&project, index);
    if !refused.is_empty() {
        return Ok(Some(to_json(&serde_json::json!({ "refused": refused }))));
    }
    let lying = inlay_core::turn::as_it_lies(&project, index);
    let project: &Project = &lying;
    let step = &project.steps[index];
    let thickness = project.base.thickness;
    let built = step.from_model.as_ref().map(|f| f.built.clone()).unwrap_or_default();
    let built_levels = step.from_model.as_ref().map(|f| f.built_levels.clone()).unwrap_or_default();
    let then = step
        .from_model
        .as_ref()
        .map_or(thickness, |f| inlay_core::heights::built_in(f, thickness));
    // Where a cut ends, mm below the surface: right through as the part has
    // it, the step's through cut past the bottom.
    let through_cut = project::Setup::of(project, step).through_cut;
    let end = |depth: Option<f64>, through: bool| depth.or(through.then_some(thickness + through_cut));
    Ok(Some(
        match inlay_core::heights::shape_cuts(project, step) {
            Ok(cuts) => {
                let cuts: Vec<CutSince> = cuts
                    .into_iter()
                    .map(|mut cut| {
                        let was = inlay_core::heights::was(&cut, &built, thickness, then);
                        // Each level with what is said of it, in place of
                        // the levels alone.
                        let its = built_levels.get(&cut.shape);
                        let levels = std::mem::take(&mut cut.levels)
                            .into_iter()
                            .map(|level| {
                                let was = its.and_then(|its| inlay_core::heights::level_was(&level, its, thickness, then));
                                LevelSince {
                                    recorded: level.recorded(),
                                    was_through: was.is_some_and(|w| inlay_core::heights::went_through(w, then)),
                                    was,
                                    level,
                                }
                            })
                            .collect();
                        CutSince {
                            levels,
                            recorded: cut.recorded(thickness),
                            was_through: was.is_some_and(|w| inlay_core::heights::went_through(w, then)),
                            // Past the bottom then: to a depth typed.
                            was_past: was
                                .map(|w| w[1] - then)
                                .filter(|past| *past > inlay_core::heights::SAME_CUT),
                            was,
                            end: end(cut.depth, cut.through),
                            part_end: cut.part.as_ref().and_then(|part| end(part.depth, part.through)),
                            widest: inlay_core::heights::widest_typed(project, step, &cut),
                            cut,
                        }
                    })
                    .collect();
                to_json(&serde_json::json!({ "cuts": cuts }))
            }
            Err(refused) => to_json(&serde_json::json!({ "refused": refused })),
        },
    ))
}

/// A cut as [`step_cuts`] gives it: with what the page writes into
/// `fromModel.built` at a Generate, null for a cut with nothing to cut, and
/// what `built` held of it where that differs, with whether that went
/// right through the stock it was taken in, and how far past its bottom, to
/// a depth typed; where it ends, mm below the
/// surface, a cut right through as the part has it the step's through cut
/// past the bottom, and of one with a depth typed, where the part alone
/// ends it; and of a chamfer's edge that takes a width, bevelled or plain,
/// the most its width may be typed (`heights::widest_typed`). Of a pocket on
/// a part's outline, `levels`, each level it clears that has a key, with as
/// much said of it ([`LevelSince`]).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CutSince {
    #[serde(flatten)]
    cut: inlay_core::heights::ShapeCut,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    levels: Vec<LevelSince>,
    recorded: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    was: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    was_through: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    was_past: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part_end: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    widest: Option<f64>,
}

/// A level of a part's outline as [`step_cuts`] gives it: with what the page
/// writes into `fromModel.builtLevels` at a Generate, null for one with
/// nothing to cut, and what `builtLevels` held of it where that differs, with
/// whether that went right through the stock it was taken in. Its `depth` is
/// where it ends, right through or not.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LevelSince {
    #[serde(flatten)]
    level: inlay_core::heights::LevelCut,
    recorded: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    was: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    was_through: bool,
}

/// Both parts of a V-carve inlay simulated and fitted together.
#[wasm_bindgen]
pub struct FitCheck {
    fit: inlay_core::analysis::Fit,
    pocket: Rc<build::Preview>,
    plug: Rc<build::Preview>,
}

#[wasm_bindgen]
impl FitCheck {
    /// The fit report and the grid's dimensions, as JSON.
    #[wasm_bindgen(getter)]
    pub fn info(&self) -> String {
        let fit = &self.fit;
        serde_json::json!({
            "report": fit.report,
            "verdict": fit.verdict,
            "cell": fit.cell,
            "nx": fit.nx,
            "ny": fit.ny,
            "problems": self.pocket.problems.len() + self.plug.problems.len(),
        })
        .to_string()
    }

    /// Space between pocket and plug per cell, mm; NaN where no plug lies
    /// over the stock. Row by row from Y = 0.
    #[wasm_bindgen(getter)]
    pub fn gap(&self) -> Vec<f32> {
        self.fit.gap.clone()
    }

    /// Underside of the resting plug per cell, in the stock's Z; NaN
    /// where there is no plug.
    #[wasm_bindgen(getter, js_name = plugUnder)]
    pub fn plug_under(&self) -> Vec<f32> {
        self.fit.plug_under.clone()
    }

    /// The finished face per cell: 0 stock, 1 plug, 2 gap.
    #[wasm_bindgen(getter)]
    pub fn face(&self) -> Vec<u8> {
        self.fit.face.clone()
    }

    /// The simulated stock per cell.
    #[wasm_bindgen(getter)]
    pub fn base(&self) -> Vec<f32> {
        self.pocket.map.z.clone()
    }
}

/// Builds and simulates both parts of a V-carve inlay and measures how the
/// plug fits the pocket. Fails with every reason, one per line.
#[wasm_bindgen(js_name = checkFit)]
pub fn check_fit(project_json: &str, step_id: &str) -> Result<FitCheck, JsError> {
    watched(|| check_fit_now(project_json, step_id))
}

fn check_fit_now(project_json: &str, step_id: &str) -> Result<FitCheck, JsError> {
    let project: Project = from_json(project_json, "project")?;
    project.validate().map_err(err)?;
    let parts = parts_for(&project);
    let pocket = preview_of(&project, step_id, build::Part::Pocket, &parts).map_err(reasons)?;
    let plug = preview_of(&project, step_id, build::Part::Plug, &parts).map_err(reasons)?;
    let fit = build::fit_of(&project, step_id, &pocket, &plug).map_err(reasons)?;
    Ok(FitCheck { fit, pocket, plug })
}

/// A 3D model's triangles kept in the core, and what they leave at a height:
/// `inlay_core::model::Model` as the page reaches it. It is here for the
/// trial of the 3D plan, to see the core's areas worked out in a browser;
/// the plan's stage 3 gives it its lasting form.
#[wasm_bindgen]
pub struct ModelAreas {
    model: Model,
}

/// One area as the page is told of it.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AreaSummary {
    /// mm².
    area: f64,
    open: bool,
    /// How many islands stand in it.
    islands: usize,
    /// How many points its outlines have.
    points: usize,
}

#[wasm_bindgen]
impl ModelAreas {
    /// From triangles as nine numbers each: the x, y and z of three corners,
    /// mm, with up as +Z. Numbers past the last whole triangle are left out.
    #[wasm_bindgen(constructor)]
    pub fn new(triangles: &[f32]) -> ModelAreas {
        ModelAreas {
            model: Model::new(&triangles_of(triangles)),
        }
    }

    /// The heights at which the model has a floor, lowest first.
    #[wasm_bindgen(js_name = flatHeights)]
    pub fn flat_heights(&self) -> Vec<f64> {
        self.model.flat_heights()
    }

    /// The areas of the model at `height`, each carried `margin` mm into
    /// the waste where it is open. Returns `AreaSummary[]` as JSON.
    #[wasm_bindgen(js_name = areasAt)]
    pub fn areas_at(&self, height: f64, margin: f64) -> String {
        let areas: Vec<AreaSummary> = self
            .model
            .areas_at(height, margin)
            .iter()
            .map(|area| AreaSummary {
                area: area.region.area(),
                open: area.open,
                islands: area.region.holes.len(),
                points: area.region.rings().map(Vec::len).sum(),
            })
            .collect();
        to_json(&areas)
    }
}

#[cfg(test)]
mod made_once;
#[cfg(test)]
mod walls;

#[cfg(test)]
mod tests {
    use super::*;

    /// A square plate 10 by 10 with its top at 4, and a square floor 4 by 4
    /// at 2 in the middle of it, as nine numbers a triangle.
    fn plate() -> Vec<f32> {
        let quad = |x0: f32, y0: f32, x1: f32, y1: f32, z: f32| {
            vec![
                x0, y0, z, x1, y0, z, x1, y1, z, //
                x0, y0, z, x1, y1, z, x0, y1, z,
            ]
        };
        [
            quad(0.0, 0.0, 10.0, 3.0, 4.0),
            quad(0.0, 7.0, 10.0, 10.0, 4.0),
            quad(0.0, 3.0, 3.0, 7.0, 4.0),
            quad(7.0, 3.0, 10.0, 7.0, 4.0),
            quad(3.0, 3.0, 7.0, 7.0, 2.0),
        ]
        .concat()
    }

    /// The page tells which face of a part the pointer is on by the
    /// triangle it hits in the mesh: the mesh has to keep the file's
    /// triangles in their order, each one the file's triangle placed, however
    /// the part is stood, turned, moved and lifted.
    #[test]
    fn a_parts_mesh_keeps_its_triangles_in_the_files_order() {
        let triangles = plate();
        for placed in [
            r#"{"id":1,"fingerprint":"f","name":"p","up":"+z","at":[0,0],"size":[10,10,2]}"#,
            r#"{"id":1,"fingerprint":"f","name":"p","up":"+y","turn":90,"at":[30,40],"lift":2,"size":[10,2,10]}"#,
            r#"{"id":1,"fingerprint":"f","name":"p","up":"-x","turn":33,"at":[5,5],"size":[2,10,10]}"#,
        ] {
            let mesh = model_mesh(&triangles, placed).unwrap();
            assert_eq!(mesh.len(), triangles.len());
            // Each triangle is the file's triangle of its place moved as a whole: its sides as long. The plate's triangles are of
            // three sizes, in an order that a mesh in another order would not keep.
            let sides = |t: &[f32]| {
                let d = |a: usize, b: usize| ((t[a] - t[b]).powi(2) + (t[a + 1] - t[b + 1]).powi(2) + (t[a + 2] - t[b + 2]).powi(2)).sqrt();
                [d(0, 3), d(3, 6), d(6, 0)]
            };
            for (placed_one, file_one) in mesh.chunks(9).zip(triangles.chunks(9)) {
                let (a, b) = (sides(placed_one), sides(file_one));
                assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4), "{placed}");
            }
        }
    }

    /// A ball's scallop and the stepover for one reach the
    /// page as the core has them, from a tool as the page sends it.
    #[test]
    fn a_balls_scallop_reaches_the_page_as_the_core_has_it() {
        use inlay_core::tools::{Tool, ToolKind};
        let ball = to_json(&Tool::new("Ø3 Ball", ToolKind::BallEnd, 3.0));
        let flat = to_json(&Tool::new("Ø3", ToolKind::FlatEnd, 3.0));

        let s = stepover_for_scallop_of(&ball, 0.01).unwrap().unwrap();
        assert!((s - 2.0 * (0.01f64 * 2.99).sqrt()).abs() < 1e-12);
        assert!((scallop_height_of(&ball, s).unwrap().unwrap() - 0.01).abs() < 1e-12);
        // Nothing where there is no ridge to speak of.
        assert_eq!(scallop_height_of(&flat, 1.0), Ok(None));
        assert_eq!(stepover_for_scallop_of(&flat, 0.01), Ok(None));
        assert_eq!(scallop_height_of(&ball, 3.5), Ok(None));
        assert_eq!(stepover_for_scallop_of(&ball, -1.0), Ok(None));
        assert!(scallop_height_of("nope", 1.0).unwrap_err().contains("bad tool data"));
    }

    #[test]
    fn shapes_offset_reach_the_page_one_list_of_pieces_each() {
        let square = |x: f64| format!("{{\"outer\":[[{x},0],[{},0],[{},10],[{x},10]]}}", x + 10.0, x + 10.0);
        let json = format!("[{},{}]", square(0.0), square(10.0));
        let grown: serde_json::Value = serde_json::from_str(&offset_shapes_of(&json, 1.0).unwrap()).unwrap();
        // Two squares side by side grow each by itself.
        assert_eq!(grown.as_array().unwrap().len(), 2);
        assert_eq!(grown[0].as_array().unwrap().len(), 1);
        assert_eq!(grown[1].as_array().unwrap().len(), 1);
        assert!(grown[0][0]["holes"].as_array().unwrap().is_empty());
        let shrunk: serde_json::Value = serde_json::from_str(&offset_shapes_of(&json, -6.0).unwrap()).unwrap();
        assert!(shrunk[0].as_array().unwrap().is_empty());
        assert!(offset_shapes_of("nope", 1.0).unwrap_err().contains("bad shapes data"));
        // A distance past what the offset holds is an error, not a trap.
        assert!(offset_shapes_of(&json, 1e200).unwrap_err().contains("past the most there is"));
    }

    #[test]
    fn a_models_areas_reach_the_page_as_the_core_has_them() {
        let model = ModelAreas::new(&plate());
        assert_eq!(model.flat_heights(), vec![2.0, 4.0]);
        let floor: serde_json::Value = serde_json::from_str(&model.areas_at(2.0, 1.0)).unwrap();
        assert_eq!(floor.as_array().unwrap().len(), 1);
        assert_eq!(floor[0]["open"], false);
        assert_eq!(floor[0]["islands"], 0);
        assert_eq!(floor[0]["points"], 4);
        assert!((floor[0]["area"].as_f64().unwrap() - 16.0).abs() < 1e-9);
        let top: serde_json::Value = serde_json::from_str(&model.areas_at(4.0, 1.0)).unwrap();
        assert_eq!(top[0]["open"], true);
        assert!(top[0]["area"].as_f64().unwrap() > 100.0);
    }

    #[test]
    fn what_the_simulation_finds_cut_free_reaches_the_page_beside_its_problems() {
        use inlay_core::tools::{CuttingSettings, Material, Tool, ToolKind};
        let tool = Tool {
            id: "t".into(),
            flute_length: Some(22.0),
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 600.0, 90.0, 1.27, 0.62)],
            ..Tool::new("Ø3.175", ToolKind::FlatEnd, 3.175)
        };
        // A flat inlay of one rectangle, its inserts cut loose of their board.
        let project = serde_json::json!({
            "id": "p", "name": "n",
            "design": {"sourceName": "", "width": 60, "height": 40,
                "regions": [{"id": 0, "outer": [[5, 5], [35, 5], [35, 25], [5, 25]], "holes": []}]},
            "tools": [tool],
            "steps": [{"id": "j", "name": "Inlay", "material": "hardwood", "regionIds": [0],
                "task": {"type": "flat", "pocketDepth": 2, "allowance": 0.1, "clearingToolIds": ["t"]}}],
        })
        .to_string();
        let info = |preview: PocketPreview| -> serde_json::Value {
            serde_json::from_str(&preview.info()).unwrap()
        };
        let pocket = info(preview_part_now(&project, "j", "pocket").ok().unwrap());
        assert_eq!(pocket["checks"], serde_json::json!([]));
        let inserts = info(preview_part_now(&project, "j", "plug").ok().unwrap());
        let said = inserts["checks"][0].as_str().unwrap();
        assert!(said.starts_with("One piece is cut free, about "), "{said}");
        let timeline: serde_json::Value =
            serde_json::from_str(&stock_timeline_now(&project).ok().unwrap().info()).unwrap();
        assert_eq!(timeline["parts"][0]["checks"][0].as_str(), Some(said));
        assert_eq!(timeline["steps"][0]["warnings"], serde_json::json!([]));
    }

    #[test]
    fn how_long_a_step_cut_in_the_air_and_what_a_rest_pocket_was_without_reach_the_page() {
        use inlay_core::tools::{CuttingSettings, Material, Tool, ToolKind};
        let tool = |id: &str, diameter: f64, stepover: f64| Tool {
            id: id.into(),
            flute_length: Some(22.0),
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 600.0, 90.0, 0.5, stepover)],
            ..Tool::new(id, ToolKind::FlatEnd, diameter)
        };
        let pocket = |id: &str, tools: &[&str], rest: bool| {
            serde_json::json!({"id": id, "name": id, "material": "hardwood", "regionIds": [0],
                "task": {"type": "pocket", "depth": 2, "clearingToolIds": tools, "rest": rest}})
        };
        // A step that cannot be made, a wide pocket, a suppressed one, and a
        // fine one that clears only what is left.
        let mut hidden = pocket("hidden", &["wide"], false);
        hidden["suppressed"] = serde_json::json!(true);
        let project = serde_json::json!({
            "id": "p", "name": "n",
            "design": {"sourceName": "", "width": 60, "height": 40,
                "regions": [{"id": 0, "outer": [[5, 5], [35, 5], [35, 25], [5, 25]], "holes": []}]},
            "tools": [tool("wide", 6.0, 2.4), tool("fine", 1.0, 0.4)],
            "steps": [pocket("bad", &["none"], false), pocket("wide", &["wide"], false), hidden, pocket("fine", &["fine"], true)],
        })
        .to_string();
        let info: serde_json::Value = serde_json::from_str(&stock_timeline_now(&project).ok().unwrap().info()).unwrap();
        let steps = &info["steps"];
        // Not made, and suppressed: neither is there.
        for k in [0, 2] {
            assert!(steps[k].get("feedMinutes").is_none() && steps[k].get("airMinutes").is_none(), "{}", steps[k]);
        }
        for k in [1, 3] {
            let (feed, air) = (steps[k]["feedMinutes"].as_f64().unwrap(), steps[k]["airMinutes"].as_f64().unwrap());
            assert!(feed > 0.0 && air < feed, "{}", steps[k]);
            // To a hundredth.
            assert_eq!((feed * 100.0).round() / 100.0, feed);
            assert_eq!((air * 100.0).round() / 100.0, air);
        }
        assert_eq!(steps[3]["restWithout"], serde_json::json!(["bad"]));
        assert!(steps[1].get("restWithout").is_none());
        // Its own preview is the file the list made, on the stock as the
        // wide pocket left it: the stock at its place is known.
        let preview: serde_json::Value = serde_json::from_str(&preview_part_now(&project, "fine", "pocket").ok().unwrap().info()).unwrap();
        let said = preview["built"]["warnings"].as_array().unwrap();
        assert!(!said.iter().any(|w| w.as_str().unwrap().contains("not known here")), "{said:?}");
        assert!(preview["built"]["stats"]["minutes"].as_f64().unwrap() < 2.0, "{}", preview["built"]["stats"]);
    }

    #[test]
    fn how_far_a_bit_sticks_out_reaches_the_page_with_its_step_its_file_and_an_export() {
        use inlay_core::tools::{CuttingSettings, Material, Tool, ToolKind};
        let tool = Tool {
            id: "t".into(),
            length: Some(13.0),
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 600.0, 90.0, 1.27, 0.62)],
            ..Tool::new("Ø3.175", ToolKind::FlatEnd, 3.175)
        };
        let project = |grip: f64| {
            serde_json::json!({
                "id": "p", "name": "n",
                "design": {"sourceName": "", "width": 60, "height": 40,
                    "regions": [{"id": 0, "outer": [[5, 5], [35, 5], [35, 25], [5, 25]], "holes": []}]},
                "tools": [tool],
                "machine": {"holderDiameter": 20, "minGrip": grip},
                "steps": [{"id": "j", "name": "Pocket", "material": "hardwood", "regionIds": [0],
                    "task": {"type": "pocket", "depth": 2.5, "clearingToolIds": ["t"]}}],
            })
            .to_string()
        };
        // The holder needs 3.5 mm; the bit gives 13 less 5.
        let fits = project(5.0);
        let preview: serde_json::Value = serde_json::from_str(&preview_part_now(&fits, "j", "pocket").ok().unwrap().info()).unwrap();
        let said = "\"Ø3.175\" must stick out 4 to 8 mm.";
        assert_eq!(
            preview["built"]["stickOut"],
            serde_json::json!([{"number": 1, "toolId": "t", "name": "Ø3.175", "least": 3.5, "most": 8.0, "said": said, "fits": true}])
        );
        assert_eq!(preview["built"]["before"].as_array().unwrap().last().unwrap(), said);
        assert_eq!(preview["problems"], serde_json::json!([]));
        let timeline: serde_json::Value = serde_json::from_str(&stock_timeline_now(&fits).ok().unwrap().info()).unwrap();
        assert_eq!(timeline["files"][0]["built"]["stickOut"], preview["built"]["stickOut"]);
        let exported: serde_json::Value = serde_json::from_str(&export_steps_now(&fits, "[\"j\"]").ok().unwrap()).unwrap();
        assert_eq!(exported["stickOut"], preview["built"]["stickOut"]);
        assert!(exported["gcode"].as_str().unwrap().contains("
(T1 stick out 4 to 8 mm)
"));
        // Gripped 10 mm, it is 0.5 short: a problem of the step and of its file.
        let short = project(10.0);
        let preview: serde_json::Value = serde_json::from_str(&preview_part_now(&short, "j", "pocket").ok().unwrap().info()).unwrap();
        let message = preview["problems"][0]["message"].as_str().unwrap();
        assert!(message.starts_with("\"Ø3.175\" must stick out 3.5 mm"), "{message}");
        // No seating: the numbers cross, nothing is said, and it does not fit.
        let s = &preview["built"]["stickOut"][0];
        assert_eq!((&s["least"], &s["most"], &s["said"], &s["fits"]), (&serde_json::json!(3.5), &serde_json::json!(3.0), &serde_json::Value::Null, &serde_json::json!(false)));
        let timeline: serde_json::Value = serde_json::from_str(&stock_timeline_now(&short).ok().unwrap().info()).unwrap();
        assert_eq!(timeline["files"][0]["problems"][0]["message"].as_str(), Some(message));
        assert_eq!(timeline["steps"][0]["problems"][0]["message"].as_str(), Some(message));
    }

    #[test]
    fn a_models_fingerprint_reaches_the_page_as_the_core_has_it() {
        assert_eq!(
            model_fingerprint(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn how_a_part_sits_reaches_the_page_as_the_core_says_it() {
        // A stock 18 thick, and a part 20 high placed in it.
        let project = r#"{"id": "p", "name": "n", "design": {"sourceName": "", "width": 100, "height": 80,
            "regions": [], "models": [{"id": 1, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "name": "block.step", "up": "+z", "at": [5, 5], "size": [40, 20, 20]}]}}"#;
        let checks: serde_json::Value =
            serde_json::from_str(&model_checks(project).ok().unwrap()).unwrap();
        assert_eq!(checks.as_array().unwrap().len(), 1);
        assert_eq!(checks[0]["model"], 1);
        assert_eq!(checks[0]["refused"], true);
        assert_eq!(checks[0]["kind"], "tooHigh");
        assert!(checks[0]["text"].as_str().unwrap().contains("18 mm thick"));
    }

    #[test]
    fn a_placed_models_triangles_reach_the_page_where_the_part_lies() {
        // The plate turned over and lifted: its recess, which was 2 below
        // its top, is now 2 above its bottom, and its bottom 1.5 above the
        // stock's.
        let placed = r#"{"id": 1, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "name": "plate.step", "up": "-z", "at": [20, 30], "lift": 1.5, "size": [10, 10, 2]}"#;
        let mesh = model_mesh(&plate(), placed).ok().unwrap();
        assert_eq!(mesh.len(), plate().len());
        let along = |axis: usize| -> (f32, f32) {
            mesh.iter()
                .skip(axis)
                .step_by(3)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), v| {
                    (low.min(*v), high.max(*v))
                })
        };
        assert_eq!(along(0), (20.0, 30.0));
        assert_eq!(along(1), (30.0, 40.0));
        assert_eq!(along(2), (1.5, 3.5));
        // The recess, the fifth of the plate's quads, is the highest of it now.
        assert!(mesh[4 * 18..].iter().skip(2).step_by(3).all(|z| *z == 3.5));
        assert!(model_mesh(&[], placed).ok().unwrap().is_empty());
    }

    #[test]
    fn a_placed_models_outline_reaches_the_page_in_the_stocks_millimetres() {
        let placed = r#"{"id": 1, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "name": "plate.step", "up": "+z", "at": [20, 30], "size": [10, 10, 2]}"#;
        let outlines: serde_json::Value =
            serde_json::from_str(&model_outline(&plate(), placed).ok().unwrap()).unwrap();
        assert_eq!(outlines.as_array().unwrap().len(), 1);
        let outer = outlines[0]["outer"].as_array().unwrap();
        let xs: Vec<f64> = outer.iter().map(|p| p[0].as_f64().unwrap()).collect();
        let ys: Vec<f64> = outer.iter().map(|p| p[1].as_f64().unwrap()).collect();
        let (low, high) = (f64::min, f64::max);
        assert_eq!(xs.iter().copied().fold(f64::INFINITY, low), 20.0);
        assert_eq!(xs.iter().copied().fold(f64::NEG_INFINITY, high), 30.0);
        assert_eq!(ys.iter().copied().fold(f64::INFINITY, low), 30.0);
        assert_eq!(ys.iter().copied().fold(f64::NEG_INFINITY, high), 40.0);
        assert!(outlines[0]["holes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_parts_shapes_reach_the_page_as_the_core_finds_them() {
        // Were they not as the core has them, the page would write shapes
        // into the drawing that the file refuses, or cut at wrong heights.
        // The plate with its underside at 0, lifted 1.
        let mut part = plate();
        part.extend([
            0.0, 0.0, 0.0, 10.0, 10.0, 0.0, 10.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 10.0, 10.0, 0.0,
        ]);
        let placed = r#"{"id": 3, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "name": "plate.step", "up": "+z", "at": [20, 30], "lift": 1, "size": [10, 10, 4]}"#;
        let shapes: serde_json::Value =
            serde_json::from_str(&model_features(&part, placed, None).ok().unwrap()).unwrap();
        let shapes = shapes.as_array().unwrap();
        // The outline alone: no area at a flat height is a shape of its
        // own, the outline keeps them.
        assert_eq!(shapes.len(), 1, "{shapes:#?}");
        let outline = &shapes[0]["feature"];
        assert_eq!((outline["kind"].as_str(), outline["floor"].as_f64()), (Some("outline"), Some(1.0)));
        // The top, open to the side, and the recess, as the file has them,
        // each with its key in the axes of the part's file.
        assert_eq!(
            outline["areas"],
            serde_json::json!([
                { "key": "area@5.00,5.00,4.00", "outer": [[20.0, 40.0], [20.0, 30.0], [30.0, 30.0], [30.0, 40.0]], "floor": 5.0, "open": true },
                { "key": "area@5.00,5.00,2.00", "outer": [[23.0, 37.0], [23.0, 33.0], [27.0, 33.0], [27.0, 37.0]], "top": 5.0, "floor": 3.0 },
            ])
        );
        // What the core refuses, in words, and what is no model.
        let wild = placed.replace(r#""at": [20, 30]"#, r#""at": [20, 30], "turn": 400"#);
        let said = model_features_of(&part, &wild, "").unwrap_err();
        assert!(said.contains("turn"), "{said}");
        let said = model_features_of(&part, "{}", "").unwrap_err();
        assert!(said.starts_with("Internal error: bad model data"), "{said}");
        assert!(model_features_of(&[], placed, "").unwrap().0.is_empty());
        // Faces of none, null or an empty list, as the page sends for a
        // part read from a mesh, are none, and nothing is said; faces that
        // cannot be read are left aside and said to be, with the same shapes.
        for none in ["", "null", " null ", "[]"] {
            let (with, notes, _) = model_features_of(&part, placed, none).unwrap();
            assert_eq!(to_json(&with), to_json(&model_features_of(&part, placed, "").unwrap().0));
            assert!(notes.is_empty());
        }
        let (with, notes, _) = model_features_of(&part, placed, "[{\"kind\": 3}]").unwrap();
        assert_eq!(with.len(), 1);
        assert!(notes[0].starts_with("The part's faces could not be read"), "{notes:?}");
        // Faces of other triangles are left aside, in words.
        let faces = r#"[{"kind": "plane", "first": 0, "count": 99, "normal": [0, 0, 1]}]"#;
        let (with, notes, _) = model_features_of(&part, placed, faces).unwrap();
        assert_eq!(with.len(), 1);
        assert_eq!(notes, ["The part's faces do not fit its triangles, so its holes are told from its triangles alone."]);
        // With notes, for the part's row in the page's layers.
        let noted: serde_json::Value =
            serde_json::from_str(&model_features_noted(&part, placed, Some(faces.into())).ok().unwrap()).unwrap();
        assert_eq!(noted["shapes"].as_array().unwrap().len(), 1);
        assert_eq!(noted["notes"][0], notes[0]);
    }

    /// A part's shapes matched across a new file as the page hands them
    /// over, and its place refitted for the new file's box. If this fails,
    /// the page keeps a step's shape that is gone, loses one that is there,
    /// or moves a part whose file grew.
    #[test]
    fn a_new_files_shapes_are_matched_and_its_part_kept_where_it_lay() {
        let old = r#"[
            {"outer": [[0, 0], [90, 0], [90, 20], [0, 20]], "holes": [], "feature": {"model": 1, "key": "area@45.00,10.00,6.00", "kind": "area", "top": 10, "floor": 6}},
            {"outer": [[100, 0], [110, 0], [110, 10], [100, 10]], "feature": {"model": 1, "key": "area@105.00,5.00,6.00", "kind": "area", "top": 10, "floor": 6}}
        ]"#;
        let new = r#"[
            {"outer": [[100, 0], [110, 0], [110, 10], [100, 10]], "holes": [], "feature": {"model": 1, "key": "area@105.00,5.00,6.00", "kind": "area", "top": 10, "floor": 6}},
            {"outer": [[5, 0], [95, 0], [95, 20], [5, 20]], "holes": [], "feature": {"model": 1, "key": "area@50.00,10.00,4.00", "kind": "area", "top": 10, "floor": 4}}
        ]"#;
        assert_eq!(match_features_of(old, new).unwrap(), "[1,0]");
        assert_eq!(match_features_of(old, "[]").unwrap(), "[null,null]");
        assert!(match_features_of("{", new).unwrap_err().starts_with("Internal error: bad old shapes"));
        // The levels a step picked, carried by key and by floor and overlap;
        // one not found again kept as it was, lost.
        let was = r#"[
            {"key": "area@1.00,1.00,6.00", "outer": [[0, 0], [20, 0], [20, 10], [0, 10]], "floor": 6, "top": 10},
            {"key": "area@9.00,9.00,4.00", "outer": [[30, 0], [50, 0], [50, 10], [30, 10]], "floor": 4, "top": 10, "open": true},
            {"key": "area@5.00,5.00,2.00", "outer": [[60, 0], [70, 0], [70, 10], [60, 10]], "floor": 2, "top": 10}
        ]"#;
        let now = r#"[
            {"key": "area@9.10,9.00,4.00", "outer": [[31, 0], [51, 0], [51, 10], [31, 10]], "floor": 4, "top": 10, "open": true},
            {"key": "area@1.00,1.00,6.00", "outer": [[0, 0], [20, 0], [20, 10], [0, 10]], "floor": 6, "top": 10}
        ]"#;
        let picked = r#"["area@1.00,1.00,6.00", "area@9.00,9.00,4.00", "area@5.00,5.00,2.00"]"#;
        assert_eq!(
            carried_levels_of(picked, was, now).unwrap(),
            r#"["area@1.00,1.00,6.00","area@9.10,9.00,4.00","area@5.00,5.00,2.00"]"#
        );
        assert!(carried_levels_of("{", was, now).unwrap_err().starts_with("Internal error: bad picked levels"));
        // A box 40 by 30 by 10 grown by 10 on its low side in x.
        let a_box = |x0: f32| -> Vec<f32> {
            let corners = [[x0, 0.0, 0.0], [40.0, 30.0, 10.0]];
            corners.iter().flat_map(|c| [c[0], c[1], c[2], c[0], c[1], c[2], c[0], c[1], c[2]]).collect()
        };
        let placed = r#"{"id": 1, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "name": "box.step", "up": "+z", "at": [5, 5], "lift": 1.5, "size": [40, 30, 10]}"#;
        let refitted: serde_json::Value = serde_json::from_str(&model_refitted_of(placed, &a_box(0.0), &a_box(-10.0)).unwrap()).unwrap();
        assert_eq!(
            refitted,
            serde_json::json!({"id": 1, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "name": "box.step", "up": "+z", "at": [-5.0, 5.0], "lift": 1.5, "size": [50.0, 30.0, 10.0]})
        );
        assert!(model_refitted_of(placed, &a_box(0.0), &[]).is_err());
        assert!(model_refitted_of("{}", &a_box(0.0), &a_box(0.0)).unwrap_err().starts_with("Internal error"));
    }

    /// A real part with a drilled hole, its triangles and faces as the
    /// reader hands them to the page and the page on to here: the pointed
    /// hole reaches the page as a shape of kind `hole` with its angle and
    /// its tip. If this fails, the page is told of a drilled hole other
    /// than the core finds it, and drills it flat.
    #[test]
    fn a_parts_holes_reach_the_page_by_how_they_end() {
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../../inlay-core/tests/fixtures/faces/point-118.json")).unwrap();
        let triangles: Vec<f32> = file["triangles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let placed = r#"{"id": 2, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "name": "point.step", "up": "+z", "at": [0, 0], "size": [60, 40, 10]}"#;
        let faces = file["faces"].to_string();
        let noted: serde_json::Value = serde_json::from_str(
            &model_features_noted(&triangles, placed, Some(faces.clone())).ok().unwrap(),
        )
        .unwrap();
        assert_eq!(noted["notes"], serde_json::json!([]));
        let holes: Vec<&serde_json::Value> = noted["shapes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["feature"]["kind"] == "hole")
            .collect();
        assert_eq!(holes.len(), 1);
        let hole = &holes[0]["feature"]["hole"];
        assert_eq!(hole["end"], "point");
        assert!((hole["diameter"].as_f64().unwrap() - 4.0).abs() < 1e-9);
        assert!((hole["angle"].as_f64().unwrap() - 118.0).abs() < 0.01);
        assert!((hole["tip"].as_f64().unwrap() - 3.798).abs() < 0.01);
        // The array alone, as before, holds the same shapes.
        let shapes: serde_json::Value =
            serde_json::from_str(&model_features(&triangles, placed, Some(faces)).ok().unwrap()).unwrap();
        assert_eq!(shapes, noted["shapes"]);
        // Without faces, no pointed hole: the triangles alone do not tell it.
        let shapes: serde_json::Value =
            serde_json::from_str(&model_features(&triangles, placed, None).ok().unwrap()).unwrap();
        assert!(shapes.as_array().unwrap().iter().all(|s| s["feature"]["kind"] != "hole"));
    }

    /// The wood before a tied step reaches the page as the plan has it, with
    /// and without a line, for the step that stands where the list has it.
    #[test]
    fn the_wood_before_a_step_reaches_the_page() {
        const TOP: &str = "area@20.00,0.00,-4.00";
        const POCKET: &str = "area@15.00,0.00,-7.00";
        let text = include_str!("../../inlay-core/tests/fixtures/project-v19-typed-ends.json");
        let project = project::project_from_file_json(text).unwrap();
        let json = serde_json::to_string(&project).unwrap();
        let wood = |line: Option<&str>| -> serde_json::Value {
            serde_json::from_str(&step_wood_of(&json, "m-pocket", line).unwrap().unwrap()).unwrap()
        };
        let got = wood(Some("[[0, 5], [30, 5]]"));
        let number = |v: &serde_json::Value| v.as_f64().unwrap_or_else(|| panic!("{got}"));
        for key in [TOP, POCKET] {
            let level = &got["levels"]["13"][key];
            assert!(number(&level["over"]) >= number(&level["reachFrom"]), "{got}");
        }
        assert!(number(&got["shapes"]["13"]["over"]) >= 0.0);
        assert_eq!(got["line"]["length"], 30.0);
        assert!(got["line"]["wood"].as_array().unwrap().len() > 100);
        assert!(got["after"].is_array());
        // Without one, and with the null a page may give for it.
        assert_eq!(wood(None), wood(Some("null")));
        assert!(wood(None).get("line").is_none());
        // No step, and no line.
        assert_eq!(step_wood_of(&json, "nothing", None), Ok(None));
        assert!(step_wood_of(&json, "m-pocket", Some("[[0, 5]]")).unwrap_err().contains("bad line data"));
        assert!(step_wood(&json, "m-pocket", Some("[[0, 5], [30, 5]]".into())).ok().unwrap().is_some());
    }

    /// A pocket with a bit too short for it from the surface is shown as the
    /// list makes it, after the pocket round it, and refused without that one.
    #[test]
    fn a_pocket_a_short_bit_clears_after_another_is_shown_as_the_list_makes_it() {
        use inlay_core::tools::{CuttingSettings, Material, Tool, ToolKind};
        let tool = |id: &str, flutes: f64| Tool {
            id: id.into(),
            flute_length: Some(flutes),
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 600.0, 90.0, 1.0, 1.0)],
            ..Tool::new(id, ToolKind::FlatEnd, 3.0)
        };
        let pocket = |id: &str, shape: u32, depth: f64, start: f64, tool: &str| {
            serde_json::json!({"id": id, "name": id, "regionIds": [shape], "task": {"type": "pocket", "depth": depth,
                "startDepth": start, "clearingToolIds": [tool]}})
        };
        let project = |first: serde_json::Value| {
            serde_json::json!({
                "id": "p", "name": "n",
                "design": {"sourceName": "", "width": 60, "height": 40, "regions": [
                    {"id": 0, "outer": [[5, 5], [35, 5], [35, 25], [5, 25]], "holes": []},
                    {"id": 1, "outer": [[10, 10], [30, 10], [30, 20], [10, 20]], "holes": []}]},
                "tools": [tool("long", 20.0), tool("short", 5.0)],
                "steps": [first, pocket("in", 1, 8.0, 4.0, "short")],
            })
            .to_string()
        };
        let listed = |json: &str| {
            let project: Project = serde_json::from_str(json).unwrap();
            TIMELINE.with(|kept| inlay_core::timeline::listed_part(&project, "in", &mut kept.borrow_mut()).unwrap())
        };
        let after = project(pocket("out", 0, 4.0, 0.0, "long"));
        assert_eq!(listed(&after).err(), None);
        let shown = preview_part_now(&after, "in", "pocket").ok().unwrap();
        let info: serde_json::Value = serde_json::from_str(&shown.info()).unwrap();
        assert_eq!(info["problems"], serde_json::json!([]));
        let before = info["built"]["before"].to_string();
        assert!(before.contains("Run this after \\\"out\\\" is done"), "{before}");
        // With a shallower one above it, not.
        let errors = listed(&project(pocket("out", 0, 2.0, 0.0, "long"))).unwrap_err();
        assert_eq!(
            errors,
            ["The cut goes 8 mm deep, but \"short\" reaches only 7 mm there: the material beside it stands from 2 mm."]
        );
    }

    /// Each level of a part's outline reaches the page with its key, from
    /// where to where it is cut, the part's own beside it where one is typed,
    /// what a Generate records of it and what it was then. If this fails, a
    /// level's row has no numbers, or the page cannot say what it was.
    #[test]
    fn the_levels_a_pocket_clears_reach_the_page_one_by_one() {
        const TOP: &str = "area@20.00,0.00,-4.00";
        const POCKET: &str = "area@15.00,0.00,-7.00";
        let text = include_str!("../../inlay-core/tests/fixtures/project-v19-typed-ends.json");
        let mut project = project::project_from_file_json(text).unwrap();
        let tie = project.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap();
        tie.built_levels.insert(13, [(TOP.to_string(), [0.0, 12.0]), (POCKET.to_string(), [11.5, 14.5])].into());
        let levels = |project: &Project| -> serde_json::Value {
            let json = serde_json::to_string(project).unwrap();
            let answer: serde_json::Value = serde_json::from_str(&step_cuts_of(&json, "m-pocket").unwrap().unwrap()).unwrap();
            let cuts = answer["cuts"].as_array().unwrap();
            assert!(cuts.iter().filter(|c| c["shape"] != 13).all(|c| c.get("levels").is_none()));
            cuts.iter().find(|c| c["shape"] == 13).unwrap()["levels"].clone()
        };
        assert_eq!(
            levels(&project),
            // Without an end of its own the pocket's level would start on what
            // the top's leaves, so that is its start beside it.
            serde_json::json!([
                { "key": TOP, "letter": "Top", "start": 0.0, "depth": 11.5, "through": false,
                  "part": { "start": 0.0, "depth": 12.0, "through": false }, "recorded": [0.0, 11.5], "was": [0.0, 12.0] },
                { "key": POCKET, "letter": "A", "start": 11.5, "depth": 14.5, "through": false,
                  "part": { "start": 11.5, "depth": 15.0, "through": false }, "recorded": [11.5, 14.5] },
            ])
        );
        // One the level round it takes away: why, and nothing to record. The
        // other right through, as typed.
        let tie = project.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap();
        let ends = project::LevelEnds { start: Some(1.0), depth: Some(18.5) };
        tie.level_cuts = [(13, [(TOP.to_string(), ends)].into())].into();
        tie.built_levels = [(13, [(TOP.to_string(), [0.0, 18.0])].into())].into();
        let got = levels(&project);
        assert_eq!(
            got[0],
            serde_json::json!({ "key": TOP, "letter": "Top", "start": 1.0, "depth": 18.5, "through": true,
                "part": { "start": 0.0, "depth": 12.0, "through": false }, "recorded": [1.0, 18.5], "was": [0.0, 18.0], "wasThrough": true })
        );
        assert_eq!(got[1]["recorded"], serde_json::Value::Null);
        assert_eq!(got[1]["nothingToCut"], "Level A (15 mm deep) has nothing left to cut: Top round it is cleared to 18.5 mm.");
    }

    #[test]
    fn a_steps_cuts_reach_the_page_as_the_core_has_them() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v6-model-shapes.json");
        let project = project::project_from_file_json(text).unwrap();
        let json = serde_json::to_string(&project).unwrap();
        let answer = |step: &str| -> serde_json::Value {
            serde_json::from_str(&step_cuts(&json, step).ok().unwrap().unwrap()).unwrap()
        };
        // Tied to the model: each shape from its top to its floor, mm below
        // the surface of a stock 18 thick, 0.5 left above each floor and so
        // each inner shape begun that much higher; with what a Generate
        // records of it, which is what it recorded last: nothing was.
        assert_eq!(
            answer("m-pocket")["cuts"],
            serde_json::json!([
                { "shape": 13, "start": 0.0, "depth": 14.5, "through": false, "side": "inside", "recorded": [0.0, 14.5], "end": 14.5 },
                { "shape": 12, "start": 14.5, "depth": null, "through": true, "side": "inside", "recorded": [14.5, 18.0], "end": 18.2 },
            ])
        );
        // A depth typed: the cut ends there, and the part's own end is
        // beside it. The way through typed short is not through; typed past
        // the bottom it is, to the depth typed. Either is not what was
        // generated, right through as the part has it.
        let typed = |depth: f64| -> serde_json::Value {
            let mut typed = project.clone();
            typed.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap().depths =
                [(12, depth)].into();
            let json = serde_json::to_string(&typed).unwrap();
            serde_json::from_str::<serde_json::Value>(&step_cuts_of(&json, "m-pocket").unwrap().unwrap()).unwrap()["cuts"][1].clone()
        };
        assert_eq!(
            typed(16.0),
            serde_json::json!({ "shape": 12, "start": 14.5, "depth": 16.0, "through": false, "side": "inside", "recorded": [14.5, 16.0],
                  "end": 16.0, "part": { "start": 14.5, "depth": null, "through": true }, "partEnd": 18.2,
                  "was": [14.5, 18.0], "wasThrough": true })
        );
        // Generated so, and typed deeper since: it went right through, 0.5
        // past the bottom.
        let mut since = project.clone();
        let tie = since.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap();
        tie.depths = [(12, 19.0)].into();
        tie.built.insert(12, [14.5, 18.5]);
        let json = serde_json::to_string(&since).unwrap();
        let cut: serde_json::Value = serde_json::from_str(&step_cuts_of(&json, "m-pocket").unwrap().unwrap()).unwrap();
        assert_eq!(cut["cuts"][1]["was"], serde_json::json!([14.5, 18.5]));
        assert_eq!(cut["cuts"][1]["wasThrough"], true);
        assert_eq!(cut["cuts"][1]["wasPast"], 0.5);
        assert_eq!(
            typed(18.5),
            serde_json::json!({ "shape": 12, "start": 14.5, "depth": 18.5, "through": true, "side": "inside", "recorded": [14.5, 18.5],
                  "end": 18.5, "part": { "start": 14.5, "depth": null, "through": true }, "partEnd": 18.2,
                  "was": [14.5, 18.0], "wasThrough": true })
        );

        // What it cut when last generated, where that is otherwise now: in
        // a stock 6 thick, the outline less deep, the way through from
        // higher up, as it went right through the stock it was made in.
        let thin = |thickness: f64| {
            let mut thin = project.clone();
            thin.base.thickness = thickness;
            thin.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap().built_stock = Some(18.0);
            let thin = serde_json::to_string(&thin).unwrap();
            serde_json::from_str::<serde_json::Value>(&step_cuts(&thin, "m-pocket").ok().unwrap().unwrap()).unwrap()
        };
        let cuts = thin(6.0);
        assert!(cuts["cuts"][0].get("nothingToCut").is_none());
        assert_eq!(cuts["cuts"][0]["recorded"], serde_json::json!([0.0, 2.5]));
        assert_eq!(cuts["cuts"][0]["was"], serde_json::json!([0.0, 14.5]));
        assert!(cuts["cuts"][0].get("wasThrough").is_none());
        assert_eq!(cuts["cuts"][1]["recorded"], serde_json::json!([2.5, 6.0]));
        assert_eq!(cuts["cuts"][1]["was"], serde_json::json!([14.5, 18.0]));
        assert_eq!(cuts["cuts"][1]["wasThrough"], true);
        // A shape with nothing to cut is kept, with why.
        let mut high = project.clone();
        high.base.thickness = 6.0;
        high.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap().leave = 4.0;
        let cuts: serde_json::Value =
            serde_json::from_str(&step_cuts_of(&serde_json::to_string(&high).unwrap(), "m-pocket").unwrap().unwrap()).unwrap();
        assert_eq!(
            cuts["cuts"][0]["nothingToCut"],
            "Leaving 4 mm above the floors leaves nothing of shape 13, the part's outline, to cut."
        );
        assert_eq!(cuts["cuts"][0]["recorded"], serde_json::Value::Null);
        // What keeps a step from being cut, in words: the part's outline
        // not in its new file.
        let mut lost = project.clone();
        let design = lost.design.as_mut().unwrap();
        design.regions.iter_mut().find(|r| r.id == 13).unwrap().feature.as_mut().unwrap().lost = true;
        let lost: serde_json::Value =
            serde_json::from_str(&step_cuts_of(&serde_json::to_string(&lost).unwrap(), "m-lost").unwrap().unwrap()).unwrap();
        assert!(lost.get("cuts").is_none());
        assert!(lost["refused"][0]
            .as_str()
            .unwrap()
            .contains("not on the part as it now is (shape 13)"), "{lost}");
        // A step that is not there.
        assert!(step_cuts(&json, "none").ok().unwrap().is_none());
        // A project that does not hold together, and text that is no project.
        let mut bad = project.clone();
        bad.steps[2].region_ids.push(99);
        let said = step_cuts_of(&serde_json::to_string(&bad).unwrap(), "m-pocket").unwrap_err();
        assert!(
            said.contains("region 99, which is not in the design"),
            "{said}"
        );
        let said = step_cuts_of("not json", "m-pocket").unwrap_err();
        assert!(
            said.starts_with("Internal error: bad project data"),
            "{said}"
        );
    }

    /// A chamfer's plain edge reaches the page with its width, whose it is,
    /// and the most it may be typed; its bevelled edge with the most, and no
    /// word of whose. If this fails, the page cannot say a plain edge's
    /// width is the step's, or lets a width be typed the build refuses.
    #[test]
    fn a_plain_edges_width_reaches_the_page_with_whose_it_is() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v16-plain-edges.json");
        let mut project = project::project_from_file_json(text).unwrap();
        let answer = |project: &Project| -> serde_json::Value {
            let json = serde_json::to_string(project).unwrap();
            serde_json::from_str::<serde_json::Value>(&step_cuts_of(&json, "m-chamfer").unwrap().unwrap()).unwrap()["cuts"].clone()
        };
        // The V-bit of 60 degrees: the plain rim 15 mm down in a stock 18
        // thick, its bevel's foot no lower than the bottom.
        let tan30 = 30f64.to_radians().tan();
        let most = ((3.0 * tan30) * 1000.0f64).floor() / 1000.0;
        let cuts = answer(&project);
        let rim = &cuts[1];
        assert_eq!((rim["shape"].clone(), rim["width"].clone(), rim["widthFrom"].clone()), (17.into(), 0.8.into(), "row".into()));
        assert_eq!((rim["start"].clone(), rim["widest"].clone()), (15.0.into(), most.into()));
        let foot = 15.0 + 0.8 / tan30;
        assert_eq!(rim["recorded"], serde_json::json!([15.0, foot]));
        assert!(cuts[0].get("widthFrom").is_none(), "{}", cuts[0]);
        assert!(cuts[0]["widest"].as_f64().is_some(), "{}", cuts[0]);
        // No width typed for it: the step's own.
        let chamfer = project.steps.iter_mut().find(|s| s.id == "m-chamfer").unwrap();
        chamfer.from_model.as_mut().unwrap().widths.remove(&17);
        let rim = answer(&project)[1].clone();
        assert_eq!((rim["width"].clone(), rim["widthFrom"].clone()), (1.0.into(), "step".into()));
    }

    #[test]
    fn numbers_past_the_last_whole_triangle_are_left_out() {
        let mut numbers = plate();
        numbers.extend([1.0, 2.0, 3.0, 4.0]);
        assert_eq!(ModelAreas::new(&numbers).flat_heights(), vec![2.0, 4.0]);
        assert!(ModelAreas::new(&[]).flat_heights().is_empty());
    }
}

thread_local! {
    /// The maps of the parts the page has given, by their keys, beside what
    /// [`TIMELINE`] keeps: at most `Maps::MOST` of them, 8, and no more than
    /// `Maps::MOST_BYTES`, 128 MB, together, the oldest let go first. A map
    /// of a part over a whole board of 2 million cells takes about 25 MB.
    static MODEL_MAPS: RefCell<inlay_core::against::Maps> = RefCell::new(Default::default());
}

/// The grid and the thickness of a project's stock, as its list of steps is
/// simulated: what a part's map is made on.
fn stock_of(project_json: &str) -> Result<(inlay_core::against::Grid, f64), String> {
    project_and_stock(project_json).map(|(_, grid, thickness)| (grid, thickness))
}

/// The project of `project_json`, and its stock's grid and thickness as
/// [`stock_of`] gives them.
fn project_and_stock(project_json: &str) -> Result<(Project, inlay_core::against::Grid, f64), String> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let laying = inlay_core::between::laying::Laying::of(&project).ok_or_else(|| "The project has no design.".to_string())?;
    let grid = laying.first();
    let thickness = project.base.thickness;
    Ok((project, grid, thickness))
}

fn placed_of(placed_json: &str) -> Result<inlay_core::project::PlacedModel, String> {
    serde_json::from_str(placed_json).map_err(|e| format!("Internal error: bad model data ({e})"))
}

/// The key a part's map is kept by, for a part placed as `placed_json`, its
/// `PlacedModel`, in the stock of `project_json`, its `Project`: so that the
/// page can ask [`model_map_kept`] before it sends the part's triangles.
/// Fails for a part that is not a valid one.
#[wasm_bindgen(js_name = modelMapKey)]
pub fn model_map_key(placed_json: &str, project_json: &str) -> Result<String, JsError> {
    model_map_key_of(placed_json, project_json).map_err(|e| JsError::new(&e))
}

fn model_map_key_of(placed_json: &str, project_json: &str) -> Result<String, String> {
    let placed = placed_of(placed_json)?;
    let (grid, thickness) = stock_of(project_json)?;
    inlay_core::against::valid_key(&placed, grid, thickness)
}

/// Whether a part's map is kept here for `key`, as [`model_map_key`] and
/// [`model_map`] give it.
#[wasm_bindgen(js_name = modelMapKept)]
pub fn model_map_kept(key: &str) -> bool {
    MODEL_MAPS.with(|maps| maps.borrow().get(key).is_some())
}

/// Makes and keeps the map of a part on the grid of its stock, for the check
/// against the model: `triangles` are those of the model's file, or of the
/// body placed, nine numbers each; `placed_json` is its `PlacedModel`;
/// `project_json` is the `Project`, whose drawing and thickness give the
/// stock. Returns the key it is kept by. Fails, and keeps nothing, for
/// numbers that are not nine to a triangle, a part that is not a valid one,
/// and a part with a corner that is not a number, which has no map. Its
/// maps for the edges the list cuts on are made and kept beside it
/// ([`edge_maps`]).
#[wasm_bindgen(js_name = modelMap)]
pub fn model_map(triangles: &[f32], placed_json: &str, project_json: &str) -> Result<String, JsError> {
    model_map_of(triangles, placed_json, project_json).map_err(|e| JsError::new(&e))
}

fn model_map_of(triangles: &[f32], placed_json: &str, project_json: &str) -> Result<String, String> {
    if triangles.len() % 9 != 0 {
        return Err(format!(
            "Internal error: a part's triangles are nine numbers each, and {} numbers are not",
            triangles.len()
        ));
    }
    let placed = placed_of(placed_json)?;
    let (project, grid, thickness) = project_and_stock(project_json)?;
    let triangles = triangles_of(triangles);
    let map = match inlay_core::against::ModelMap::new(&triangles, &placed, grid, thickness) {
        Ok(map) => map,
        Err(why) => {
            // Remembered by its key, so that the timeline says why and the
            // page does not give it again.
            if let Ok(key) = inlay_core::against::valid_key(&placed, grid, thickness) {
                MODEL_MAPS.with(|maps| maps.borrow_mut().refuse(key, why.clone()));
            }
            return Err(why);
        }
    };
    let key = map.key().to_string();
    MODEL_MAPS.with(|maps| maps.borrow_mut().keep(map))?;
    MODEL_MAPS.with(|maps| edge_maps::give(&mut maps.borrow_mut(), &project, &triangles, &placed));
    Ok(key)
}

/// The ids of a project's models whose maps the core lacks and can still be
/// given, as a JSON list: neither kept nor known to be impossible to have.
/// The maps of all the project's parts are held from now on, as the ones in
/// hand: see `Maps::want`. `project_json` is the `Project`.
#[wasm_bindgen(js_name = modelMapsLacking)]
pub fn model_maps_lacking(project_json: &str) -> Result<String, JsError> {
    model_maps_lacking_of(project_json).map_err(|e| JsError::new(&e))
}

fn model_maps_lacking_of(project_json: &str) -> Result<String, String> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let Some(grid) = inlay_core::between::laying::Laying::of(&project).map(|laying| laying.first()) else {
        return Ok("[]".into());
    };
    let thickness = project.base.thickness;
    let models = project.design.as_ref().map_or(&[][..], |d| &d.models[..]);
    let keys: Vec<(u32, String)> = models
        .iter()
        .filter_map(|placed| Some((placed.id, inlay_core::against::valid_key(placed, grid, thickness).ok()?)))
        .collect();
    // Their maps for the edges the list cuts on, wanted with them; none in a
    // list that never cuts on an edge.
    let edges = edge_maps::keys(&project);
    let lacking: Vec<u32> = MODEL_MAPS.with(|maps| {
        let mut maps = maps.borrow_mut();
        // After the parts' own maps, which never give way to them.
        maps.want_beside(keys.iter().map(|(_, key)| key.clone()), edges.iter().flat_map(|(_, keys)| keys.iter().cloned()));
        let all: Vec<String> = keys.iter().map(|(_, key)| key.clone()).collect();
        let lacking = maps.lacking(&all);
        keys.iter()
            .filter(|(id, key)| lacking.contains(&key) || edge_maps::lacking(&maps, &edges, *id, key))
            .map(|(id, _)| *id)
            .collect()
    });
    Ok(to_json(&lacking))
}

/// The placed parts a build of a project works from, kept for building.
///
/// Each is a `Model` made by `parts::placed`, kept by `parts::part_key`. At
/// most [`BuildParts::MOST`] parts, 4, and [`BuildParts::MOST_TRIANGLES`]
/// triangles, a million, together: at about 150 bytes a triangle, some 150 MB.
/// The one used longest ago goes first, those the project in hand wants last.
/// A part that finds no room beside the parts wanted with it is refused, and
/// not asked for again until the project wants other parts.
#[derive(Default)]
struct BuildParts {
    held: Vec<(String, Rc<Model>, u64)>,
    wanted: Vec<String>,
    refused: Vec<(String, String)>,
    tick: u64,
    most: Option<(usize, usize)>,
}

impl BuildParts {
    const MOST: usize = 4;
    const MOST_TRIANGLES: usize = 1_000_000;

    fn limits(&self) -> (usize, usize) {
        self.most.unwrap_or((Self::MOST, Self::MOST_TRIANGLES))
    }

    /// The keys of the parts the project in hand wants.
    fn want(&mut self, keys: Vec<String>) {
        // Another set of parts wanted may leave room for one refused.
        if keys != self.wanted {
            self.refused.clear();
        }
        self.wanted = keys;
    }

    fn is_wanted(&self, key: &str) -> bool {
        self.wanted.iter().any(|w| w == key)
    }

    fn has(&self, key: &str) -> bool {
        self.held.iter().any(|(k, _, _)| k == key)
    }

    /// The part under `key`, which is then the one used last.
    fn get(&mut self, key: &str) -> Option<Rc<Model>> {
        self.tick += 1;
        let tick = self.tick;
        let held = self.held.iter_mut().find(|(k, _, _)| k == key)?;
        held.2 = tick;
        Some(held.1.clone())
    }

    /// Of `keys`, those neither kept nor refused.
    fn lacking(&self, keys: &[String]) -> Vec<String> {
        keys.iter().filter(|k| !self.has(k) && self.why(k).is_none()).cloned().collect()
    }

    /// Why the part under `key` was refused, in words, where it was.
    fn why(&self, key: &str) -> Option<&str> {
        self.refused.iter().find(|(k, _)| k == key).map(|(_, why)| why.as_str())
    }

    fn triangles(&self) -> usize {
        self.held.iter().map(|(_, m, _)| m.triangles().len()).sum()
    }

    /// Keeps a part as the one used last, in place of one under its key, and
    /// lets go of others while there are too many or too many triangles.
    fn keep(&mut self, key: String, name: &str, model: Rc<Model>) -> Result<(), String> {
        let (most, most_triangles) = self.limits();
        self.held.retain(|(k, _, _)| *k != key);
        self.refused.retain(|(k, _)| *k != key);
        if model.triangles().len() > most_triangles {
            let why = format!(
                "\"{name}\" has too many triangles to clear down to: {}, and at most {} are kept for it.",
                thousands(model.triangles().len()),
                thousands(most_triangles)
            );
            self.refused.push((key, why.clone()));
            return Err(why);
        }
        self.tick += 1;
        self.held.push((key.clone(), model, self.tick));
        while self.held.len() > most || self.triangles() > most_triangles {
            let too_many_parts = self.held.len() > most;
            // Not the one just kept; those not wanted before those wanted.
            let goes = self
                .held
                .iter()
                .enumerate()
                .filter(|(_, (k, _, _))| *k != key)
                .min_by_key(|(_, (k, _, used))| (self.is_wanted(k), *used))
                .map(|(i, (k, _, _))| (i, self.is_wanted(k)));
            match goes {
                Some((i, false)) => {
                    self.held.remove(i);
                }
                // Only wanted ones are left to let go: this one is not kept.
                _ => {
                    self.held.retain(|(k, _, _)| *k != key);
                    let why = if too_many_parts {
                        format!("Too many parts are cleared down to at once: at most {most}.")
                    } else {
                        format!(
                            "The parts cleared down to at once have too many triangles together: at most {} are kept.",
                            thousands(most_triangles)
                        )
                    };
                    self.refused.push((key, why.clone()));
                    return Err(why);
                }
            }
        }
        Ok(())
    }
}

/// A count with a comma between thousands: 1,340,000.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

thread_local! {
    /// The parts a build works from: see [`BuildParts`].
    static BUILD_PARTS: RefCell<BuildParts> = RefCell::new(BuildParts::default());
}

/// The parts of `project` that a build of it works from and that are kept
/// here, by the placed model's id. None, and nothing touched, for a project
/// with no pocket down to the part.
fn parts_for(project: &Project) -> inlay_core::parts::Parts {
    let mut parts = inlay_core::parts::Parts::none();
    let wanted = inlay_core::parts::wanted(project);
    if wanted.is_empty() {
        return parts;
    }
    let models = project.design.as_ref().map_or(&[][..], |d| &d.models[..]);
    BUILD_PARTS.with(|store| {
        let mut store = store.borrow_mut();
        for id in wanted {
            let Some(placed) = models.iter().find(|m| m.id == id) else { continue };
            let key = inlay_core::parts::part_key(placed);
            if let Some(model) = store.get(&key) {
                parts.insert(id, model);
            } else if let Some(why) = store.why(&key) {
                // Its file is fine: the build says what is true of it.
                parts.refuse(id, why.to_string());
            }
        }
    });
    parts
}

/// The ids of the project's models whose triangles a build of it needs and
/// the core lacks, as a JSON list: none for a project with no pocket down to
/// the part, and none for a part kept, or refused for want of room. The
/// parts of the project are held from now on, the others first to go.
#[wasm_bindgen(js_name = buildPartsLacking)]
pub fn build_parts_lacking(project_json: &str, step_id: Option<String>) -> Result<String, JsError> {
    build_parts_lacking_of(project_json, step_id.as_deref()).map_err(|e| JsError::new(&e))
}

/// The ids of the parts `step_id`'s own build needs, or those of every step
/// where it is not given, where it is not a step of the project, or where it
/// is built through the list: a pocket of what is left, and a step that
/// stands on the stock (a thread that looks for its holes there, a pocket or
/// a contour with a start typed or a short bit, and one that finishes to the
/// model, always), whose file is made on the
/// stock as the steps before it leave it, each of them built for that. So is
/// a facing that takes the material above the surface from the list: where
/// it starts is read off that stock, and a step before it left unbuilt for
/// want of its part would leave the stock other than it will be. And so is every
/// step of a list that turns the bar in its cuts.
fn wanted_for(project: &Project, step_id: Option<&str>) -> Vec<u32> {
    let step = step_id
        .and_then(|id| project.steps.iter().find(|s| s.id == id))
        .filter(|s| !matches!(s.task, project::Task::Pocket { rest: true, .. }))
        .filter(|s| !matches!(s.task, project::Task::Facing { above_auto: true, .. }))
        .filter(|s| !build::stands_on_the_stock(project, s))
        .filter(|s| inlay_core::timeline::by_the_list(project, &s.id).is_none());
    match step {
        Some(step) => inlay_core::parts::wanted_by(project, step),
        None => inlay_core::parts::wanted(project),
    }
}

fn build_parts_lacking_of(project_json: &str, step_id: Option<&str>) -> Result<String, String> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    // Of one step's build, its own parts are those held first: the others
    // are let go of before them.
    let wanted = wanted_for(&project, step_id);
    let models = project.design.as_ref().map_or(&[][..], |d| &d.models[..]);
    let keys: Vec<(u32, String)> = wanted
        .iter()
        .filter_map(|id| models.iter().find(|m| m.id == *id).map(|m| (*id, inlay_core::parts::part_key(m))))
        .collect();
    let lacking = BUILD_PARTS.with(|store| {
        let mut store = store.borrow_mut();
        store.want(keys.iter().map(|(_, k)| k.clone()).collect());
        let all: Vec<String> = keys.iter().map(|(_, k)| k.clone()).collect();
        let lacking = store.lacking(&all);
        keys.iter().filter(|(_, k)| lacking.contains(k)).map(|(id, _)| *id).collect::<Vec<u32>>()
    });
    Ok(to_json(&lacking))
}

/// Keeps a part for building: `triangles` are those of the model's file, or
/// of the body placed, nine numbers each, and `placed_json` its
/// `PlacedModel`. Returns the key it is kept by. Fails, and keeps nothing,
/// for numbers that are not nine to a triangle, and for a part that finds no
/// room.
#[wasm_bindgen(js_name = buildPartKeep)]
pub fn build_part_keep(triangles: &[f32], placed_json: &str) -> Result<String, JsError> {
    build_part_keep_of(triangles, placed_json).map_err(|e| JsError::new(&e))
}

fn build_part_keep_of(triangles: &[f32], placed_json: &str) -> Result<String, String> {
    if triangles.len() % 9 != 0 {
        return Err(format!(
            "Internal error: a part's triangles are nine numbers each, and {} numbers are not",
            triangles.len()
        ));
    }
    let placed = placed_of(placed_json)?;
    let key = inlay_core::parts::part_key(&placed);
    let model = Rc::new(inlay_core::parts::placed(&triangles_of(triangles), &placed));
    BUILD_PARTS.with(|store| store.borrow_mut().keep(key.clone(), &placed.name, model))?;
    Ok(key)
}

/// Whether the part placed as `placed_json` is kept for building.
#[wasm_bindgen(js_name = buildPartKept)]
pub fn build_part_kept(placed_json: &str) -> Result<bool, JsError> {
    let placed = placed_of(placed_json).map_err(|e| JsError::new(&e))?;
    let key = inlay_core::parts::part_key(&placed);
    Ok(BUILD_PARTS.with(|store| store.borrow().has(&key)))
}

#[cfg(test)]
mod model_map_tests {
    use super::*;

    /// A block 10 by 10 by 4 with a recess 4 by 4 and 2 deep in its top,
    /// as nine numbers to a triangle: its top, the recess's floor, and its
    /// underside.
    fn block() -> Vec<f32> {
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [a, b, c, a, c, d];
        let mut corners: Vec<[f32; 3]> = Vec::new();
        for (x0, y0, x1, y1) in [(0.0, 0.0, 10.0, 3.0), (0.0, 7.0, 10.0, 10.0), (0.0, 3.0, 3.0, 7.0), (7.0, 3.0, 10.0, 7.0)] {
            corners.extend(quad([x0, y0, 4.0], [x1, y0, 4.0], [x1, y1, 4.0], [x0, y1, 4.0]));
        }
        corners.extend(quad([3.0, 3.0, 2.0], [7.0, 3.0, 2.0], [7.0, 7.0, 2.0], [3.0, 7.0, 2.0]));
        corners.extend(quad([0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [10.0, 10.0, 0.0], [10.0, 0.0, 0.0]));
        corners.into_iter().flatten().collect()
    }

    const PLACED: &str = r#"{"id": 1, "fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "name": "block.step", "up": "+z", "at": [20, 30], "size": [10, 10, 4]}"#;

    fn project(thickness: f64) -> String {
        format!(
            r#"{{"id": "p", "name": "p", "base": {{"thickness": {thickness}}},
                "design": {{"sourceName": "d.svg", "width": 100, "height": 80, "regions": []}}}}"#
        )
    }

    /// A part's map as the page asks for it: made once, kept by its key,
    /// and found again by the key the page can work out without the
    /// triangles. If this fails, the check is made on another grid than the
    /// stock's, or the page sends a part's triangles every time.
    #[test]
    fn a_parts_map_is_kept_by_the_key_the_page_can_ask_for() {
        let project = project(12.0);
        let key = model_map_key_of(PLACED, &project).unwrap();
        assert!(!model_map_kept(&key));
        assert_eq!(model_map_of(&block(), PLACED, &project).unwrap(), key);
        assert!(model_map_kept(&key));
        // Kept on the stock's own grid, with its heights in the stock's Z.
        MODEL_MAPS.with(|maps| {
            let maps = maps.borrow();
            let map = maps.get(&key).unwrap();
            let parsed: Project = serde_json::from_str(&project).unwrap();
            let grid = inlay_core::against::Grid::of(&parsed).unwrap();
            assert_eq!(map.grid(), grid);
            let cell = |x: f64, y: f64| map.at((x / grid.cell) as usize, (y / grid.cell) as usize);
            assert_eq!(cell(21.0, 31.0).top, Some(-8.0));
            assert_eq!(cell(25.0, 35.0).top, Some(-10.0));
            // The one map the timeline would be handed for the part.
            let placed: inlay_core::project::PlacedModel = serde_json::from_str(PLACED).unwrap();
            assert!(maps.find(&placed, grid, 12.0).is_some());
        });
        // Another thickness is another map.
        let other = model_map_key_of(PLACED, &self::project(18.0)).unwrap();
        assert_ne!(other, key);
        assert!(!model_map_kept(&other));
        // What is not a part, a project or a drawing, in words.
        assert!(model_map_key_of("{}", &project).unwrap_err().starts_with("Internal error: bad model data"));
        assert!(model_map_of(&block(), PLACED, "not json").unwrap_err().starts_with("Internal error: bad project data"));
        assert_eq!(
            model_map_of(&block(), PLACED, r#"{"id": "p", "name": "p"}"#).unwrap_err(),
            "The project has no design."
        );
    }

    /// The stock checked against a part whose map the page gave, and one
    /// without: the numbers reach the page in the timeline's JSON and its
    /// snapshots. If this fails, the card and the picture have nothing to
    /// show, or a part without a map is taken for one with nothing wrong.
    #[test]
    fn the_stock_checked_against_a_part_reaches_the_page_and_a_part_without_a_map_is_unchecked() {
        let with_part = |thickness: f64| -> String {
            let mut project: serde_json::Value = serde_json::from_str(&project(thickness)).unwrap();
            project["design"]["models"] = serde_json::json!([serde_json::from_str::<serde_json::Value>(PLACED).unwrap()]);
            project.to_string()
        };
        let project = with_part(12.0);
        let info = |project: &str| -> (serde_json::Value, StockTimeline) {
            let timeline = stock_timeline_now(project).ok().unwrap();
            (serde_json::from_str(&timeline.info()).unwrap(), timeline)
        };
        let (unchecked, timeline) = info(&project);
        assert_eq!(
            unchecked["models"][0]["unchecked"],
            "\"block.step\" is not checked against: its STEP file is not here."
        );
        assert_eq!(unchecked["smallest"], 0.05);
        assert!(timeline.against(0).is_empty() && timeline.against_kinds(0).is_empty());

        model_map_of(&block(), PLACED, &project).unwrap();
        let (checked, timeline) = info(&project);
        let block = &checked["models"][0];
        assert_eq!(block["unchecked"], serde_json::Value::Null);
        assert_eq!(block["model"], 1);
        assert!(block["cells"].as_u64().unwrap() > 0);
        // The block's top 8 below the surface, its recess 10: the stock stands over both.
        assert_eq!(block["end"]["left"]["most"], 10.0);
        assert_eq!(block["end"]["leftSloped"], serde_json::Value::Null);
        assert_eq!(block["end"]["cutInto"], serde_json::Value::Null);
        assert_eq!(block["tied"], serde_json::Value::Null);
        assert_eq!(block["drawn"], serde_json::Value::Null);
        let against = timeline.against(0);
        assert_eq!(against.len(), timeline.heights(0).len());
        assert!(against.iter().any(|d| *d == 10.0));
        assert!(timeline.against_kinds(0).contains(&1));
        assert!(checked["steps"].as_array().unwrap().is_empty());
    }

    /// A box `w` by `h` and 10 high, from its corner, nine numbers a triangle.
    fn a_box(w: f32, h: f32) -> Vec<f32> {
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [a, b, c, a, c, d];
        let mut corners: Vec<[f32; 3]> = Vec::new();
        corners.extend(quad([0.0, 0.0, 10.0], [w, 0.0, 10.0], [w, h, 10.0], [0.0, h, 10.0]));
        corners.extend(quad([0.0, 0.0, 0.0], [0.0, h, 0.0], [w, h, 0.0], [w, 0.0, 0.0]));
        corners.into_iter().flatten().collect()
    }

    /// The tester's case: ten parts in one stock, each map given once. If
    /// this fails, the store lets go of maps the project needs, and parts
    /// are unchecked or their maps are made again on every working out.
    #[test]
    fn ten_parts_are_all_checked_and_none_of_their_maps_is_made_again() {
        let models: Vec<serde_json::Value> = (0..10)
            .map(|k| {
                serde_json::json!({"id": k + 1, "fingerprint": format!("{:064x}", k + 1), "name": format!("box{k}.step"),
                    "up": "+z", "at": [5.0 + 9.0 * k as f64, 5.0], "size": [5, 5, 10]})
            })
            .collect();
        let project = serde_json::json!({"id": "p", "name": "p", "base": {"thickness": 10},
            "design": {"sourceName": "d.svg", "width": 100, "height": 100, "regions": [], "models": models}})
        .to_string();
        let lacking: Vec<u32> = serde_json::from_str(&model_maps_lacking_of(&project).unwrap()).unwrap();
        assert_eq!(lacking, (1..=10).collect::<Vec<u32>>());
        for placed in &models {
            model_map_of(&a_box(5.0, 5.0), &placed.to_string(), &project).unwrap();
        }
        assert_eq!(model_maps_lacking_of(&project).unwrap(), "[]");
        let info: serde_json::Value = serde_json::from_str(&stock_timeline_now(&project).ok().unwrap().info()).unwrap();
        let unchecked: Vec<&serde_json::Value> = info["models"].as_array().unwrap().iter().map(|m| &m["unchecked"]).collect();
        assert!(unchecked.iter().all(|u| u.is_null()), "{unchecked:?}");
        assert_eq!(model_maps_lacking_of(&project).unwrap(), "[]", "none is made again");
        // A part whose map cannot be made is not asked for again, and says why.
        let mut bad = a_box(5.0, 5.0);
        bad[0] = f32::NAN;
        let mut more: serde_json::Value = serde_json::from_str(&project).unwrap();
        let extra = serde_json::json!({"id": 11, "fingerprint": format!("{:064x}", 11), "name": "bad.step",
            "up": "+z", "at": [5.0, 50.0], "size": [5, 5, 10]});
        more["design"]["models"].as_array_mut().unwrap().push(extra.clone());
        let more = more.to_string();
        assert_eq!(model_maps_lacking_of(&more).unwrap(), "[11]");
        assert!(model_map_of(&bad, &extra.to_string(), &more).is_err());
        assert_eq!(model_maps_lacking_of(&more).unwrap(), "[]");
        let info: serde_json::Value = serde_json::from_str(&stock_timeline_now(&more).ok().unwrap().info()).unwrap();
        assert_eq!(
            info["models"][10]["unchecked"],
            "\"bad.step\" is not checked against: its map could not be made (part \"bad.step\": a corner of its triangles is not a number, so it has no map)."
        );
        assert_eq!(info["models"][10]["why"]["noMap"], "part \"bad.step\": a corner of its triangles is not a number, so it has no map");
    }

    /// A part cut round right through without tabs reaches the page as cut
    /// loose, by the step, with where and how large.
    #[test]
    fn a_part_cut_loose_reaches_the_page() {
        let placed = serde_json::json!({"id": 1, "fingerprint": format!("{:064x}", 1), "name": "box.step", "up": "+z", "at": [5, 5], "size": [40, 30, 10]});
        let project = |tabs: bool| {
            serde_json::json!({
                "id": "p", "name": "p", "base": {"thickness": 10},
                "design": {"sourceName": "d.svg", "width": 60, "height": 40,
                    "models": [placed.clone()],
                    "regions": [{"id": 0, "outer": [[5, 5], [45, 5], [45, 35], [5, 35]], "holes": []}]},
                "tools": [{"id": "t", "name": "E", "kind": "flat_end", "diameter": 3.175, "fluteLength": 22, "shankDiameter": 3.175,
                    "cutting": [{"material": "hardwood", "rpm": 12000, "feed": 600, "plunge": 90, "stepover": 0.62, "stepdown": 1.27}]}],
                "steps": [{"id": "round", "name": "round", "material": "hardwood", "regionIds": [0],
                    "task": {"type": "contour", "side": "outside", "depth": null, "tabs": tabs, "toolId": "t"}}]
            })
            .to_string()
        };
        let free = project(false);
        model_map_of(&a_box(40.0, 30.0), &placed.to_string(), &free).unwrap();
        let info: serde_json::Value = serde_json::from_str(&stock_timeline_now(&free).ok().unwrap().info()).unwrap();
        assert_eq!(info["steps"][0]["errors"], serde_json::json!([]), "{info}");
        let loose = &info["models"][0]["cutLoose"];
        assert_eq!(loose["stepId"], "round", "{info}");
        assert!((loose["area"].as_f64().unwrap() - 1200.0).abs() < 5.0 && loose["at"].is_array(), "{loose}");
        let held = project(true);
        model_map_of(&a_box(40.0, 30.0), &placed.to_string(), &held).unwrap();
        let info: serde_json::Value = serde_json::from_str(&stock_timeline_now(&held).ok().unwrap().info()).unwrap();
        assert_eq!(info["models"][0]["cutLoose"], serde_json::Value::Null);
    }

    /// Two parts laid over one another reach the page with where they do.
    #[test]
    fn parts_that_overlap_reach_the_page() {
        let model = |id: u32, at: [f64; 2]| {
            serde_json::json!({"id": id, "fingerprint": format!("{:064x}", id), "name": format!("box{id}.step"),
                "up": "+z", "at": at, "size": [10, 10, 10]})
        };
        let models = [model(1, [10.0, 10.0]), model(2, [15.0, 15.0]), model(3, [60.0, 10.0])];
        let project = serde_json::json!({"id": "p", "name": "p", "base": {"thickness": 10},
            "design": {"sourceName": "d.svg", "width": 100, "height": 50, "regions": [], "models": models}})
        .to_string();
        for placed in &models {
            model_map_of(&a_box(10.0, 10.0), &placed.to_string(), &project).unwrap();
        }
        let info: serde_json::Value = serde_json::from_str(&stock_timeline_now(&project).ok().unwrap().info()).unwrap();
        let overlaps = info["overlaps"].as_array().unwrap();
        assert_eq!(overlaps.len(), 1, "{overlaps:?}");
        assert_eq!(overlaps[0]["models"], serde_json::json!([1, 2]));
        assert!((overlaps[0]["area"].as_f64().unwrap() - 25.0).abs() < 1.0, "{overlaps:?}");
        assert!(overlaps[0]["at"].is_array() && overlaps[0]["cells"].is_number());
    }

    /// The check of real steps, a tied one and a drawn one, as the page
    /// reads it. If this fails, the card and the picture lack what the steps
    /// cut into the part, or who cut it.
    #[test]
    fn what_tied_and_drawn_steps_cut_into_a_part_reaches_the_page() {
        // A box 40 by 30 and 10 high in a stock 10 thick, its top the stock's:
        // a drawn pocket 1 deep over its top, and a pocket tied to it whose
        // shape's floor is 0.5 below the box's top.
        let project = serde_json::json!({
            "id": "p", "name": "p", "base": {"thickness": 10},
            "design": {"sourceName": "d.svg", "width": 60, "height": 40,
                "layers": [{"id": 0, "name": "Drawing"}, {"id": 1, "name": "box.step", "locked": true, "model": 1}],
                "models": [{"id": 1, "fingerprint": format!("{:064x}", 1), "name": "box.step", "up": "+z", "at": [5, 5], "size": [40, 30, 10]}],
                "regions": [
                    {"id": 0, "outer": [[8, 8], [16, 8], [16, 16], [8, 16]], "holes": []},
                    {"id": 1, "layer": 1, "outer": [[25, 10], [35, 10], [35, 20], [25, 20]], "holes": [],
                        "feature": {"model": 1, "key": "area@a", "kind": "area", "floor": 9.5}}
                ]},
            "tools": [{"id": "t", "name": "E", "kind": "flat_end", "diameter": 3.175, "fluteLength": 22, "shankDiameter": 3.175,
                "cutting": [{"material": "hardwood", "rpm": 12000, "feed": 600, "plunge": 90, "stepover": 0.62, "stepdown": 1.27}]}],
            "steps": [
                {"id": "drawn", "name": "drawn", "material": "hardwood", "regionIds": [0],
                    "task": {"type": "pocket", "depth": 1, "clearingToolIds": ["t"]}},
                {"id": "tied", "name": "tied", "material": "hardwood", "regionIds": [1],
                    "task": {"type": "pocket", "depth": 1, "clearingToolIds": ["t"], "fromModel": {}}}
            ]
        })
        .to_string();
        let placed = serde_json::json!({"id": 1, "fingerprint": format!("{:064x}", 1), "name": "box.step", "up": "+z", "at": [5, 5], "size": [40, 30, 10]});
        model_map_of(&a_box(40.0, 30.0), &placed.to_string(), &project).unwrap();
        let timeline = stock_timeline_now(&project).ok().unwrap();
        let info: serde_json::Value = serde_json::from_str(&timeline.info()).unwrap();
        let steps = &info["steps"];
        assert_eq!(steps[0]["errors"], serde_json::json!([]), "{info}");
        assert_eq!(steps[1]["errors"], serde_json::json!([]), "{info}");
        assert_eq!((&steps[0]["tied"], &steps[1]["tied"]), (&serde_json::json!(false), &serde_json::json!(true)));
        assert_eq!(steps[0]["against"][0]["model"], 1);
        assert_eq!(steps[0]["against"][0]["cutInto"]["most"], 1.0);
        assert_eq!(steps[1]["against"][0]["cutInto"]["most"], 0.5);
        assert_eq!(steps[1]["against"][0]["held"]["cutInto"]["most"], 1.0);
        assert!(steps[1]["warnings"][0].as_str().unwrap().starts_with("Cuts into the part \"box.step\": up to 0.5 mm deep"));
        let model = &info["models"][0];
        assert_eq!((&model["drawn"]["most"], &model["drawn"]["stepId"]), (&serde_json::json!(1.0), &serde_json::json!("drawn")));
        assert_eq!((&model["tied"]["most"], &model["tied"]["stepId"]), (&serde_json::json!(0.5), &serde_json::json!("tied")));
        // The picture after the tied step: a cut into the part by it, and by the drawn one.
        let kinds = timeline.against_kinds(2);
        assert!(kinds.contains(&(1 | 8)) && kinds.contains(&(1 | 4)));
        // What is named at the end: the tied shape cut in part (its floor
        // went 0.5 too deep, nothing is left on it), the places of material
        // left, and no parts that overlap.
        let shape = &model["shapes"][0];
        assert_eq!((&shape["shape"], &shape["kind"]), (&serde_json::json!(1), &serde_json::json!("area")));
        assert!(shape["verdict"].is_string() && shape["share"].is_number(), "{shape}");
        assert!(shape.get("shareWhole").is_some() && shape.get("mostInside").is_some(), "{shape}");
        assert!(model["places"]["largest"].as_array().unwrap().iter().all(|p| p.get("shape").is_some()), "{model}");
        assert!(model["places"]["count"].is_number() && model["places"]["largest"].is_array() && model["places"]["area"].is_number());
        assert_eq!(info["overlaps"], serde_json::json!([]));
    }

    /// What has no map is refused in words and nothing is kept for it. If
    /// this fails, the page is told a part is kept that the check would
    /// find empty, and the part goes unchecked without a word.
    #[test]
    fn a_part_that_has_no_map_is_refused_and_nothing_is_kept() {
        let project = project(14.0);
        let key = model_map_key_of(PLACED, &project).unwrap();
        // Numbers that are not nine to a triangle.
        let mut cut = block();
        cut.pop();
        assert_eq!(
            model_map_of(&cut, PLACED, &project).unwrap_err(),
            "Internal error: a part's triangles are nine numbers each, and 107 numbers are not"
        );
        // A corner that is not a number.
        let mut bad = block();
        bad[4] = f32::NAN;
        assert_eq!(
            model_map_of(&bad, PLACED, &project).unwrap_err(),
            "part \"block.step\": a corner of its triangles is not a number, so it has no map"
        );
        assert!(!model_map_kept(&key));
        // A part placed as the project would refuse: no key and no map.
        for (field, value) in [("turn", "400"), ("lift", "-1"), ("at", "[1e9, 0]")] {
            let mut placed: serde_json::Value = serde_json::from_str(PLACED).unwrap();
            placed[field] = serde_json::from_str(value).unwrap();
            let placed = placed.to_string();
            let said = model_map_key_of(&placed, &project).unwrap_err();
            assert!(said.starts_with("part \"block.step\": it"), "{field}: {said}");
            assert_eq!(model_map_of(&block(), &placed, &project).unwrap_err(), said);
        }
        MODEL_MAPS.with(|maps| assert!(maps.borrow().is_empty()));
        // The block itself has a map.
        assert_eq!(model_map_of(&block(), PLACED, &project).unwrap(), key);
    }
}

#[cfg(test)]
mod build_parts_tests {
    use super::*;

    const WITH_TO_MODEL: &str = include_str!("../../inlay-core/tests/fixtures/project-v19-to-model.json");
    const WITHOUT: &str = include_str!("../../inlay-core/tests/fixtures/project-v19.json");

    fn project_text(file: &str) -> String {
        project_from_file(file).unwrap_or_else(|_| panic!("the fixture is a project file"))
    }

    fn placed_text(project_json: &str, id: u32) -> String {
        let project: Project = serde_json::from_str(project_json).unwrap();
        let placed = project.design.unwrap().models.into_iter().find(|m| m.id == id).unwrap();
        serde_json::to_string(&placed).unwrap()
    }

    /// `n` flat triangles, nine numbers each.
    fn triangles(n: usize) -> Vec<f32> {
        (0..n).flat_map(|i| [0.0, 0.0, 1.0, 1.0 + i as f32, 0.0, 1.0, 0.0, 1.0, 1.0]).collect()
    }

    fn model(n: usize) -> Rc<Model> {
        Rc::new(Model::new(&triangles_of(&triangles(n))))
    }

    fn lacking(project_json: &str) -> Vec<u32> {
        serde_json::from_str(&build_parts_lacking_of(project_json, None).unwrap()).unwrap()
    }

    fn forget() {
        BUILD_PARTS.with(|s| *s.borrow_mut() = BuildParts::default());
    }

    #[test]
    fn a_part_a_pocket_down_to_the_part_wants_is_lacking_until_it_is_given_and_then_kept() {
        forget();
        let project = project_text(WITH_TO_MODEL);
        let placed = placed_text(&project, 1);
        assert_eq!(lacking(&project), vec![1]);
        assert!(!build_part_kept(&placed).map_err(|_| ()).unwrap());
        let key = build_part_keep_of(&triangles(3), &placed).unwrap();
        assert!(key.starts_with("0123456789abcdef"));
        assert!(build_part_kept(&placed).map_err(|_| ()).unwrap());
        assert!(lacking(&project).is_empty());
        // The core has it at hand for a build of the project, and only that part.
        let parts = parts_for(&serde_json::from_str(&project).unwrap());
        assert!(parts.get(1).is_some());
        assert!(parts.get(2).is_none());
    }

    #[test]
    fn a_project_with_no_such_pocket_wants_nothing_and_touches_nothing() {
        forget();
        let project = project_text(WITHOUT);
        assert!(lacking(&project).is_empty());
        assert!(parts_for(&serde_json::from_str(&project).unwrap()).is_empty());
        assert!(BUILD_PARTS.with(|s| s.borrow().held.is_empty()));
    }

    #[test]
    fn numbers_that_are_not_whole_triangles_are_not_kept() {
        forget();
        let project = project_text(WITH_TO_MODEL);
        let placed = placed_text(&project, 1);
        assert!(build_part_keep_of(&[1.0; 10], &placed).is_err());
        assert_eq!(lacking(&project), vec![1]);
    }

    #[test]
    fn a_kept_preview_does_not_answer_for_a_build_made_without_the_part() {
        forget();
        let project: Project = serde_json::from_str(&project_text(WITH_TO_MODEL)).unwrap();
        let without = at_hand_of(&project, "m-to-model", &parts_for(&project));
        assert!(without.contains("not here"));
        build_part_keep_of(&triangles(3), &placed_text(&to_json(&project), 1)).unwrap();
        let with = at_hand_of(&project, "m-to-model", &parts_for(&project));
        assert_ne!(with, without);
        assert!(!with.contains("not here"));
        // And a step that is built from no part is known by the text alone.
        assert_eq!(at_hand_of(&project, "m-pocket", &parts_for(&project)), "");
    }

    #[test]
    fn the_least_recently_used_part_goes_first_when_there_are_too_many() {
        let mut store = BuildParts { most: Some((2, 100)), ..Default::default() };
        store.keep("a".into(), "a.step", model(1)).unwrap();
        store.keep("b".into(), "b.step", model(1)).unwrap();
        // Used, so that "b" is the one used longest ago.
        assert!(store.get("a").is_some());
        store.keep("c".into(), "c.step", model(1)).unwrap();
        assert!(store.has("a") && store.has("c") && !store.has("b"));
        assert_eq!(store.lacking(&["a".into(), "b".into()]), vec!["b".to_string()]);
    }

    #[test]
    fn the_parts_are_held_to_a_number_of_triangles_together() {
        let mut store = BuildParts { most: Some((4, 5)), ..Default::default() };
        store.keep("a".into(), "a.step", model(3)).unwrap();
        store.keep("b".into(), "b.step", model(3)).unwrap();
        assert!(!store.has("a") && store.has("b"));
        // One past the limit by itself is not kept, and not asked for again.
        assert!(store.keep("big".into(), "big.step", model(6)).is_err());
        assert!(!store.has("big"));
        assert!(store.lacking(&["big".into()]).is_empty());
        // Wanting other parts lets it be asked for again.
        store.want(vec!["other".into()]);
        assert_eq!(store.lacking(&["big".into()]), vec!["big".to_string()]);
    }

    #[test]
    fn parts_the_project_wants_are_kept_before_others_and_one_that_finds_no_room_is_refused() {
        let mut store = BuildParts { most: Some((2, 100)), ..Default::default() };
        store.want(vec!["a".into(), "b".into(), "c".into()]);
        store.keep("a".into(), "a.step", model(1)).unwrap();
        store.keep("b".into(), "b.step", model(1)).unwrap();
        assert!(store.keep("c".into(), "c.step", model(1)).is_err());
        assert!(store.has("a") && store.has("b") && !store.has("c"));
        assert!(store.lacking(&["c".into()]).is_empty());
        // An unwanted part makes room for a wanted one.
        let mut store = BuildParts { most: Some((2, 100)), ..Default::default() };
        store.keep("x".into(), "x.step", model(1)).unwrap();
        store.keep("a".into(), "a.step", model(1)).unwrap();
        store.want(vec!["a".into(), "b".into()]);
        store.keep("b".into(), "b.step", model(1)).unwrap();
        assert!(!store.has("x") && store.has("a") && store.has("b"));
    }

    #[test]
    fn a_part_given_again_replaces_the_one_under_its_key() {
        let mut store = BuildParts::default();
        store.keep("a".into(), "a.step", model(1)).unwrap();
        store.keep("a".into(), "a.step", model(2)).unwrap();
        assert_eq!(store.held.len(), 1);
        assert_eq!(store.triangles(), 2);
    }

    #[test]
    fn a_part_over_the_limit_is_said_so_in_the_sentence_of_the_step_that_needs_it() {
        forget();
        BUILD_PARTS.with(|s| s.borrow_mut().most = Some((4, 2)));
        let mut project: Project = serde_json::from_str(&project_text(WITH_TO_MODEL)).unwrap();
        // Lying flat, so that every triangle stays a face of the part.
        project.design.as_mut().unwrap().models[0].up = project::Up::PlusZ;
        let placed = placed_text(&to_json(&project), 1);
        // As the page does: asked what is lacking, then given it.
        assert_eq!(lacking(&to_json(&project)), vec![1]);
        let why = build_part_keep_of(&triangles(3), &placed).unwrap_err();
        assert_eq!(why, "\"bracket.step\" has too many triangles to clear down to: 3, and at most 2 are kept for it.");
        // Not asked for again while nothing changed, so not handed again on every call.
        assert!(lacking(&to_json(&project)).is_empty());
        assert!(lacking(&to_json(&project)).is_empty());
        // The build says that, and not that the file is not read.
        let parts = parts_for(&project);
        let errors = build::preview_given(&project, "m-to-model", build::Part::Pocket, &parts).err().unwrap();
        assert!(errors.iter().any(|e| e.contains("has too many triangles to clear down to")), "{errors:?}");
        assert!(!errors.iter().any(|e| e.contains("is not read here")), "{errors:?}");
        forget();
    }

    #[test]
    fn the_sentence_of_a_big_count_has_commas_between_its_thousands() {
        assert_eq!(thousands(1_340_000), "1,340,000");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
    }

    #[test]
    fn with_five_parts_wanted_four_are_kept_and_the_fifth_says_why_and_is_not_asked_for_again() {
        let mut store = BuildParts::default();
        let keys: Vec<String> = (1..=5).map(|i| format!("p{i}")).collect();
        store.want(keys.clone());
        for (i, key) in keys.iter().enumerate() {
            let kept = store.keep(key.clone(), &format!("p{}.step", i + 1), model(1));
            assert_eq!(kept.is_err(), i == 4);
        }
        assert_eq!(store.why("p5"), Some("Too many parts are cleared down to at once: at most 4."));
        assert!(store.lacking(&keys).is_empty());
        // The same set wanted again changes nothing; another set lets it be tried.
        store.want(keys.clone());
        assert!(store.lacking(&keys).is_empty());
        store.want(vec!["p5".into()]);
        assert_eq!(store.lacking(&keys), vec!["p5".to_string()]);
    }

    #[test]
    fn the_parts_of_the_step_being_built_are_wanted_alone_and_those_of_a_list_all() {
        let project: Project = serde_json::from_str(&project_text(WITH_TO_MODEL)).unwrap();
        assert_eq!(wanted_for(&project, Some("m-to-model")), vec![1]);
        assert!(wanted_for(&project, Some("m-pocket")).is_empty());
        assert_eq!(wanted_for(&project, None), vec![1]);
        assert_eq!(wanted_for(&project, Some("no-such-step")), vec![1]);
        // A thread looks for its holes in the stock the steps before it leave: the pocket down to the
        // part is built for it, and its part is wanted. One whose holes are said to be there is built alone.
        let mut threaded = project.clone();
        let mut thread = threaded.steps.iter().find(|s| s.id == "m-pocket").unwrap().clone();
        thread.id = "m-thread".into();
        thread.task = project::Task::default_thread();
        threaded.steps.push(thread.clone());
        assert_eq!(wanted_for(&threaded, Some("m-thread")), vec![1]);
        if let project::Task::Thread { holes_there, .. } = &mut threaded.steps.last_mut().unwrap().task {
            *holes_there = true;
        }
        assert!(wanted_for(&threaded, Some("m-thread")).is_empty());
        // Finishing to the model is built on the stock too: also one that holds no shape yet wants the
        // parts of the steps before it.
        let mut finished = project.clone();
        let mut finish = thread.clone();
        (finish.id, finish.region_ids) = ("m-finish".into(), Vec::new());
        finish.task = project::Task::Finish(Default::default());
        finished.steps.push(finish);
        assert_eq!(wanted_for(&finished, Some("m-finish")), vec![1]);
        // A facing is built alone, but one that takes the material above the surface from the list:
        // its start is read off the stock the steps before it leave, the pocket down to the part among them.
        let facing = |above_auto: bool| {
            let mut faced = project.clone();
            let mut step = thread.clone();
            step.id = "m-facing".into();
            step.task = serde_json::from_value(serde_json::json!({
                "type": "facing", "above": 0.0, "aboveAuto": above_auto, "depth": 0.5, "margin": 2.0, "pattern": "raster", "toolId": null
            }))
            .unwrap();
            assert!(matches!(step.task, project::Task::Facing { above_auto: auto, .. } if auto == above_auto));
            faced.steps.push(step);
            wanted_for(&faced, Some("m-facing"))
        };
        assert!(facing(false).is_empty());
        assert_eq!(facing(true), vec![1]);
        // Wanted alone, a step's part is kept in place of one of another step.
        let mut store = BuildParts { most: Some((1, 100)), ..Default::default() };
        store.keep("other".into(), "other.step", model(1)).unwrap();
        store.want(vec!["mine".into()]);
        store.keep("mine".into(), "mine.step", model(1)).unwrap();
        assert!(store.has("mine") && !store.has("other"));
    }
}
