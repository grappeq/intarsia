//! The project: an imported design, the inlay steps made from it, and the
//! tools those steps use. Also the project file.

use serde::{Deserialize, Serialize};

use crate::file::{self, FileError, Migration};
use crate::geom::boolean::intersection;
use crate::geom::{Point, Region, Ring};
use crate::toolpath::P3;
use std::collections::BTreeMap;

use crate::tools::{validate_tools, DEFAULT_RAMP_ANGLES, CuttingSettings, Material, Profile, StepoverUnit, Tool};

/// Current version of the project file. Raise it, and add a migration,
/// whenever an old file could no longer be read as written.
pub const PROJECT_FORMAT_VERSION: u32 = 36;
pub const PROJECT_KIND: &str = "project";

/// Migrations for project files: entry `i` upgrades version `i + 1`.
const MIGRATIONS: &[Migration] = &[
    steps_from_jobs,
    stock_material,
    open_lines,
    models,
    model_shapes,
    work_origin,
    outline_pockets,
    ramp_by_material,
    level_keys,
    facing_stop,
    placed_tabs,
    hole_tabs,
    typed_depths,
    typed_widths,
    plain_edges,
    partial_edges,
    to_model,
    typed_ends,
    threads,
    turns,
    locating_holes,
    bottom_shapes,
    quarter_turns,
    fourth_axis,
    tilted_parts,
    scaled_parts,
    chuck_jaws,
    crate::axis::measured_defaults,
    crate::finish_step::migrate,
    turning_steps,
    crate::axis::between_the_jaws,
    picked_faces,
    grooves,
    crate::build::lathe::without_neck,
    bar_thread,
];

/// Version 35 to 36. A step may cut a thread on a peg of a part while the bar turns (`task.type`
/// `bar_thread`), see [`crate::build::BarThread`]. Nothing in an older file changes, as in
/// [`grooves`].
fn bar_thread(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 36.into();
    Ok(file)
}

/// Version 33 to 34. A step may cut picked grooves of a part while the bar turns (`task.type`
/// `grooves`), see [`crate::build::Grooves`]. Nothing in an older file changes: it has no such
/// step. The version is raised so that an older app says the file is from a newer version, in
/// place of a fault in it.
fn grooves(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 34.into();
    Ok(file)
}

/// Version 32 to 33. A lathe profile may be of picked faces alone (`task.faces`), see
/// [`crate::lathe::faces::Faces`]. Nothing in an older file changes: its profiles have none,
/// and turn the part all round. The version is raised so that an older app does not leave
/// the faces out and turn the part all round.
fn picked_faces(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 33.into();
    Ok(file)
}

/// Version 30 to 31. A step may turn the bar in its cuts: a lathe profile
/// (`task.type` `lathe`) and parting off (`part_off`), see [`crate::build::Lathe`]
/// and [`crate::build::PartOff`]. Nothing in an older file changes: it has no such
/// step. The version is raised so that an older app says the file is from a newer
/// version, in place of a fault in it.
fn turning_steps(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 31.into();
    Ok(file)
}

/// Version 27 to 28. The machine may say its chucks' jaws (`axis.jaws`,
/// `jawsFrom`, `jawsTo`), and a bar which face of them holds it
/// (`base.heldOn`): see [`crate::axis`]. A file may also have `jawsChecked`
/// beside it, which is read past, whatever it holds, and not written. Nothing
/// in an older file changes: it says no jaws. The version is raised so that an
/// older app does not leave them out and take the chuck as narrower than it is.
fn chuck_jaws(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 28.into();
    Ok(file)
}

/// Version 26 to 27. A part may be of another size than in its file
/// (`scale`): see [`crate::scaled`]. Nothing in an older file changes: every
/// part of one is as its file has it. The version is raised so that an older
/// app does not leave the scale out and cut the part at the wrong size.
fn scaled_parts(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 27.into();
    Ok(file)
}

/// Version 25 to 26. A part may be tilted (`tilt`): see [`crate::tilt`].
/// Nothing in an older file changes: none of its parts is. The version is
/// raised so that an older app does not leave the tilt out and cut the part
/// as it is not.
fn tilted_parts(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 26.into();
    Ok(file)
}

/// Version 24 to 25. The stock may be a bar on the 4th axis (`base.held`,
/// `bar`, `inChuck`, `tailstock`), turned to an angle (a turn's `to`), and
/// the machine say its module's sizes (`axis`): see [`crate::axis`]. Nothing
/// in an older file changes: its stock is held on the bed. The version is
/// raised so that an older app does not take a bar on the axis for a stock
/// on the bed.
fn fourth_axis(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 25.into();
    Ok(file)
}

/// Version 23 to 24. A turn by hand may be about `z`, and by 90 or 270
/// degrees: the material stood on an edge or spun on the bed. Nothing in an
/// older file changes: it has no such turn. The version is raised so that
/// an older app says the file is from a newer version, in place of refusing
/// its turns one by one.
fn quarter_turns(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 24.into();
    Ok(file)
}

/// Version 22 to 23. A part's shape, and a level it keeps, may be one seen
/// from the face of the material first underneath, as the side after a turn
/// over sees the part: its key has `bottom:` before it, and its heights are
/// above the bottom the material lies on with that face up. Nothing in an
/// older file changes: it has no such shape. The version is raised so that
/// an older app says the file is from a newer version, in place of taking
/// such a shape for one of the face first up.
fn bottom_shapes(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 23.into();
    Ok(file)
}

/// Version 21 to 22. A step may cut locating holes (`task.type` `locate`),
/// and a turn may measure the files after it from one (`origin`). Nothing
/// in an older file changes: it has neither. The version is raised so that
/// an older app says the file is from a newer version, in place of cutting
/// the files after such a turn from the stock's corner.
fn locating_holes(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 22.into();
    Ok(file)
}

/// Version 20 to 21. The material may be turned over by hand between two
/// steps (`task.type` `turn`). Nothing in an older file changes: it has no
/// such step. The version is raised so that an older app says the file is
/// from a newer version, in place of cutting the steps after a turn as if
/// the material had not been turned.
fn turns(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 21.into();
    Ok(file)
}

/// Version 19 to 20. A step may mill a screw thread in holes already there
/// (`task.type` `thread`). Nothing in an older file changes: it has no such
/// step. The version is raised so that an older app says the file is from a
/// newer version, in place of a fault in it, as it stops on a type of step
/// it does not know.
fn threads(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 20.into();
    Ok(file)
}

/// Version 16 to 17. A part's edge may be a bevel or a rounding along part
/// of its rim only (`feature.edge.along`): a stretch of the shape's outer
/// ring, which a chamfer cuts and no further. Nothing in an older file
/// changes: every edge in it goes all the way round, as an edge without a
/// stretch does; a bevel along part of a rim was no shape before. The
/// version is raised so that an older app refuses a file whose chamfer it
/// would cut all the way round.
fn partial_edges(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 17.into();
    Ok(file)
}

/// Version 17 to 18. A pocket that takes its numbers from the part may
/// clear down to the part (`fromModel.toModel`), level by level, in place
/// of its flat levels alone. Nothing in an older file changes: every
/// pocket in it clears its flat levels, as one without `toModel` does. The
/// version is raised so that an older app refuses a file whose pocket it
/// would cut as its flat levels, with no allowance.
fn to_model(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 18.into();
    Ok(file)
}

/// Version 18 to 19. A step that takes its numbers from the part may have a
/// start typed for a shape (`fromModel.starts`), and a pocket on a part's
/// outline a start and an end typed for each level it clears
/// (`fromModel.levelCuts`). What was left above the floors, one number for
/// the whole step (`fromModel.leave`), is said by those ends from now on:
/// each shape and each level cut to a floor is given the part's end less
/// `leave`, to the thousandth of a mm, where no end was typed for it, and
/// `leave` goes; see [`crate::heights::leave_as_typed_ends`]. So the step
/// cuts as it did. `leave` stays, and is honoured as it was, in a pocket on
/// an outline that keeps areas without keys, from before version 10: their
/// ends cannot be kept by level. The version is raised so that an older app
/// refuses a file whose starts and levels it would cut as the part has
/// them.
///
/// A project that does not read is left as it is, for its reading to say
/// what is wrong with it.
fn typed_ends(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::Value;
    file["formatVersion"] = 19.into();
    let Some(project) = file.get("project") else {
        return Ok(file);
    };
    let leaves = project
        .get("steps")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|step| step["task"]["fromModel"]["leave"].as_f64().is_some_and(|leave| leave != 0.0));
    if !leaves {
        return Ok(file);
    }
    let Some(project) = Project::deserialize(project).ok().filter(|p| p.validate().is_ok()) else {
        return Ok(file);
    };
    for (index, tie) in crate::heights::leave_as_typed_ends(&project) {
        file["project"]["steps"][index]["task"]["fromModel"] = serde_json::to_value(&tie).map_err(|e| e.to_string())?;
    }
    Ok(file)
}

/// Version 9 to 10. Each area an outline keeps has a key (`key`), and a pocket
/// on an outline may clear only some of its levels (`fromModel.levels`).
/// Nothing in an older file changes: an older step clears every level, as it
/// did. Its areas are left without keys: a key is a point in the axes of the
/// model's file, which the file does not hold, as it holds neither the
/// model's triangles nor where their box lies in those axes. They are keyed
/// when the part's shapes are worked out anew. The version is raised so that
/// an older app refuses a pocket on some levels, which it would take for one
/// on all of them.
fn level_keys(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 10.into();
    Ok(file)
}

/// Version 10 to 11. A facing says where its tool stops (`stop`, `stopPast`).
/// An older file has no such field, and every facing in it stops on the
/// edge, as the field's default does: nothing changes. The version is raised
/// so that an older app refuses a facing that stops inside or past the edge,
/// which it would cut on the edge, a radius beyond the area.
fn facing_stop(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 11.into();
    Ok(file)
}

/// Version 11 to 12. A contour or a flat inlay may put tabs where they are
/// wanted on its shapes' outlines (`tabsAt`), keep stretches of them free of
/// tabs (`tabsFree`), and say which of the two it goes by (`tabsBy`). Nothing
/// in an older file changes: the version is raised so that an older app
/// refuses a file whose tabs it would put elsewhere.
fn placed_tabs(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 12.into();
    Ok(file)
}

/// Version 12 to 13. A tab put by hand, and a stretch kept free of tabs,
/// may be on one of the holes of a shape's outline (`ring`, counted from 1
/// in the order the shape keeps its holes), not only on its outer outline.
/// Nothing in an older file changes: every place in it is on the outer
/// outline, as a place without `ring` is. The version is raised so that an
/// older app refuses a file whose tabs on a hole it would put on the outer
/// outline. Its number alone is this change's: renumber it with its
/// fixtures and its test if another change takes 13 first.
fn hole_tabs(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 13.into();
    Ok(file)
}

/// Version 13 to 14. A pocket or a contour that takes its depths from the
/// part may have a depth typed for a shape (`fromModel.depths`), where the
/// shape's cut ends in place of the part's. Nothing in an older file
/// changes: every shape in it is cut to the part's depth, as a shape without
/// an entry is. The version is raised so that an older app refuses a file
/// whose shapes it would cut to the part's depth and not the one typed.
fn typed_depths(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 14.into();
    Ok(file)
}

/// Version 14 to 15. A drilling that takes its depths from the part may have
/// a depth typed for a hole (`fromModel.depths`, until now a pocket's and a
/// contour's alone), and a chamfer a width typed for an edge's bevel
/// (`fromModel.widths`). Every hole and edge of an older file is cut as the
/// part has it, as one without an entry is: depths held by a drilling, which
/// only a file edited by hand or by an agent has and which its build
/// refused, are dropped, so that it drills as the part has its holes and
/// not to them. The version is raised so that an older app refuses a file
/// whose holes and bevels it would cut as the part has them and not as
/// typed.
fn typed_widths(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::Value;
    file["formatVersion"] = 15.into();
    let steps = file.get_mut("project").and_then(|p| p.get_mut("steps")).and_then(Value::as_array_mut);
    for step in steps.into_iter().flatten() {
        let Some(task) = step.get_mut("task").and_then(Value::as_object_mut) else {
            continue;
        };
        if task.get("type").and_then(Value::as_str) != Some("drill") {
            continue;
        }
        if let Some(tied) = task.get_mut("fromModel").and_then(Value::as_object_mut) {
            tied.remove("depths");
        }
    }
    Ok(file)
}

/// Version 15 to 16. A chamfer that takes its numbers from the part may
/// hold a part's plain edge, sharp in the model (an `edge` with a `width`
/// of 0 and neither an angle nor a radius), and bevel it to the width typed
/// for it (`fromModel.widths`) or else to its own `width`. A chamfer of an
/// older file holds none, as its build refused one. A pocket or a contour
/// that takes its numbers from the part may: a file written while plain
/// edges were found and before only a chamfer took them, when a contour took
/// one. No step but a chamfer cuts a plain edge now, and its build would
/// refuse the step whole: each such step lets go of its plain edges, with
/// what it holds of them (`fromModel` depths, levels, widths and what they
/// were last generated as, tabs put on them or kept off them), so that it
/// cuts as it did before. The rest is unchanged. The version is raised so
/// that an older app refuses a file whose chamfer it would refuse for a
/// shape it does not cut.
fn plain_edges(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::Value;
    file["formatVersion"] = 16.into();
    let Some(project) = file.get_mut("project") else {
        return Ok(file);
    };
    // The plain edges of the drawing, by id: an `edge` with a width of 0,
    // and neither an angle nor a radius.
    let plain: Vec<u64> = project
        .get("design")
        .and_then(|d| d.get("regions"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|region| {
            let feature = &region["feature"];
            let edge = &feature["edge"];
            feature["kind"].as_str() == Some("edge")
                && edge.is_object()
                && edge.get("width").and_then(Value::as_f64).is_none_or(|w| w == 0.0)
                && edge.get("angle").is_none_or(Value::is_null)
                && edge.get("radius").is_none_or(Value::is_null)
        })
        .filter_map(|region| region["id"].as_u64())
        .collect();
    if plain.is_empty() {
        return Ok(file);
    }
    let is_plain = |id: &Value| id.as_u64().is_some_and(|id| plain.contains(&id));
    let key_plain = |key: &String| key.parse::<u64>().is_ok_and(|id| plain.contains(&id));
    let steps = project.get_mut("steps").and_then(Value::as_array_mut);
    for step in steps.into_iter().flatten() {
        let Some(task) = step.get("task") else {
            continue;
        };
        if task.get("type").and_then(Value::as_str) == Some("chamfer") || !task.get("fromModel").is_some_and(Value::is_object) {
            continue;
        }
        if let Some(ids) = step.get_mut("regionIds").and_then(Value::as_array_mut) {
            ids.retain(|id| !is_plain(id));
        }
        let Some(task) = step.get_mut("task").and_then(Value::as_object_mut) else {
            continue;
        };
        if let Some(tied) = task.get_mut("fromModel").and_then(Value::as_object_mut) {
            for each in ["depths", "levels", "widths", "built"] {
                if let Some(map) = tied.get_mut(each).and_then(Value::as_object_mut) {
                    map.retain(|key, _| !key_plain(key));
                }
            }
        }
        for each in ["tabsAt", "tabsFree"] {
            if let Some(places) = task.get_mut(each).and_then(Value::as_array_mut) {
                places.retain(|place| !is_plain(&place["shape"]));
            }
        }
    }
    Ok(file)
}

/// Version 8 to 9. A setup may ramp each file at the angle of the material
/// it cuts (`rampByMaterial`, on unless said otherwise), from the project's
/// `rampAngles`. An older file ramped everything at its `rampAngle`: its
/// setup, and each step's own, is given `rampByMaterial` false, so that it
/// cuts as it did. The version is raised so that an older app refuses a file
/// whose files ramp at angles it would not use.
fn ramp_by_material(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::{Map, Value};
    file["formatVersion"] = 9.into();
    let Some(project) = file.get_mut("project").and_then(Value::as_object_mut) else {
        return Err("the file has no project".into());
    };
    let off = |setup: &mut Value| {
        if let Some(setup) = setup.as_object_mut() {
            setup.insert("rampByMaterial".into(), false.into());
        }
    };
    // A file without a setup has the usual one, which now ramps by material.
    off(project
        .entry("setup")
        .or_insert_with(|| Value::Object(Map::new())));
    if let Some(steps) = project.get_mut("steps").and_then(Value::as_array_mut) {
        for step in steps {
            if let Some(setup) = step.get_mut("setup") {
                off(setup);
            }
        }
    }
    Ok(file)
}

/// Version 7 to 8. A part's areas at its flat heights are no longer shapes
/// of the drawing: its outline keeps them (`feature.areas`), within it, and
/// a pocket on the outline clears them all, with a ring of the waste round
/// the outline as wide as the step's `fromModel.margin`, which takes the
/// place of `openEdges`.
///
/// Each outline is given the part's areas at flat heights that lie within
/// it, cut to it: an open area ran into the waste. An area at a flat height
/// that is no round hole goes from the drawing, and a step tied to the model
/// that held one holds the outline it lies in in its place, once, where the
/// first stood; the step's other shapes stay, and what it was last generated
/// as is forgotten of those it no longer holds. A round hole with a flat floor
/// stays a shape of its own, for a drilling. An area that any other step
/// holds, a contour, a chamfer, a drilling or a step not tied to the model,
/// stays as well, as does every area of a part with no outline in the
/// drawing: nothing would take their place.
///
/// The margin: 0 where the step kept the tool inside the part (`"inside"`);
/// else as far as its open areas ran into the waste, or the part's did, or
/// [`FromModel::MARGIN`].
fn outline_pockets(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::{json, Value};
    file["formatVersion"] = 8.into();
    let Some(project) = file.get_mut("project").and_then(Value::as_object_mut) else {
        return Err("the file has no project".into());
    };
    let ring_of = |value: &Value| -> Option<Ring> {
        value
            .as_array()?
            .iter()
            .map(|q| Some([q.get(0)?.as_f64()?, q.get(1)?.as_f64()?]))
            .collect()
    };
    let region_of = |value: &Value| -> Option<Region> {
        let holes = match value.get("holes") {
            Some(holes) => holes.as_array()?.iter().map(ring_of).collect::<Option<Vec<Ring>>>()?,
            None => Vec::new(),
        };
        Some(Region::with_holes(ring_of(value.get("outer")?)?, holes))
    };
    let lifts: BTreeMap<u64, f64> = project
        .get("design")
        .and_then(|d| d.get("models"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| Some((m.get("id")?.as_u64()?, m.get("lift").and_then(Value::as_f64).unwrap_or(0.0))))
        .collect();
    let regions: Vec<Value> = project
        .get("design")
        .and_then(|d| d.get("regions"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let feature = |r: &Value| r.get("feature").filter(|f| f.is_object()).cloned();
    let id_of = |r: &Value| r.get("id").and_then(Value::as_u64);
    let model_of = |f: &Value| f.get("model").and_then(Value::as_u64);
    let kind_of = |f: &Value| f.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
    // The areas at flat heights, by id: those above their part's bottom.
    let flat: Vec<(u64, u64, Value, Value)> = regions
        .iter()
        .filter_map(|r| {
            let f = feature(r)?;
            let model = model_of(&f)?;
            let floor = f.get("floor")?.as_f64()?;
            let bottom = lifts.get(&model).copied().unwrap_or(0.0);
            let id = id_of(r)?;
            (kind_of(&f) == "area" && floor > bottom + crate::model::LEVEL).then(|| (id, model, f, r.clone()))
        })
        .collect();
    let outlines: Vec<(u64, u64, Region)> = regions
        .iter()
        .filter_map(|r| {
            let f = feature(r)?;
            let lost = f.get("lost").and_then(Value::as_bool).unwrap_or(false);
            (kind_of(&f) == "outline" && !lost)
                .then(|| Some((id_of(r)?, model_of(&f)?, Region::new(ring_of(r.get("outer")?)?))))
                .flatten()
        })
        .collect();
    let steps: Vec<Value> = project
        .get("steps")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let tied = |s: &Value| s.get("task").and_then(|t| t.get("fromModel")).is_some_and(Value::is_object);
    let held_by_others: Vec<u64> = steps
        .iter()
        .filter(|s| !(tied(s) && s["task"]["type"].as_str() == Some("pocket")))
        .flat_map(|s| s.get("regionIds").and_then(Value::as_array).cloned().unwrap_or_default())
        .filter_map(|id| id.as_u64())
        .collect();
    let has_outline = |model: u64| outlines.iter().any(|(_, m, _)| *m == model);
    // What goes from the drawing: an area at a flat height that is no round
    // hole, of a part with an outline, and that no other step holds.
    // A pocket tied to the model holds the outline in the place of each.
    let replaced: Vec<u64> = flat
        .iter()
        .filter(|(_, model, f, _)| f.get("hole").is_none_or(Value::is_null) && has_outline(*model))
        .map(|(id, ..)| *id)
        .collect();
    let dropped: Vec<u64> = replaced
        .iter()
        .filter(|id| !held_by_others.contains(id))
        .copied()
        .collect();
    // Each outline keeps the areas of its part within it.
    let mut kept: BTreeMap<u64, Vec<Value>> = BTreeMap::new();
    let mut lies_in: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (id, model, f, r) in &flat {
        if f.get("lost").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let Some(region) = region_of(r) else { continue };
        for (outline, _, within) in outlines.iter().filter(|(_, m, _)| m == model) {
            let pieces: Vec<Region> = intersection(&region, std::slice::from_ref(within))
                .into_iter()
                .filter(|piece| piece.area() > 1e-3)
                .collect();
            if pieces.is_empty() {
                continue;
            }
            lies_in.entry(*id).or_default().push(*outline);
            for piece in pieces {
                let mut area = json!({ "outer": piece.outer, "floor": f["floor"] });
                if !piece.holes.is_empty() {
                    area["holes"] = json!(piece.holes);
                }
                if let Some(top) = f.get("top").filter(|t| t.is_number()) {
                    area["top"] = top.clone();
                }
                if f.get("open").is_some_and(Value::is_number) {
                    area["open"] = true.into();
                }
                kept.entry(*outline).or_default().push(area);
            }
        }
    }
    // The margin an area was written to run into the waste by.
    let open_of = |id: u64| -> Option<f64> {
        flat.iter().find(|(i, ..)| *i == id).and_then(|(_, _, f, _)| f.get("open")?.as_f64())
    };
    let most = |values: &mut dyn Iterator<Item = f64>| values.fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))));
    let mut new_steps = steps.clone();
    for step in new_steps.iter_mut().filter(|s| tied(s)) {
        let ids: Vec<u64> = step
            .get("regionIds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        let tie = &step["task"]["fromModel"];
        let inside = tie.get("openEdges").and_then(Value::as_str) == Some("inside");
        // The ring the step cut: as far as its own open areas ran into the
        // waste, none where it held none.
        let margin = if inside {
            0.0
        } else {
            most(&mut ids.iter().filter_map(|id| open_of(*id)))
                .unwrap_or(0.0)
                // An area written by hand may have run further than a
                // margin may.
                .clamp(0.0, FromModel::MOST_MARGIN)
        };
        let pocket = step["task"]["type"].as_str() == Some("pocket");
        let contour = step["task"]["type"].as_str() == Some("contour");
        // A margin means something to a pocket that held a part's areas,
        // on the outline now, and to a contour on an area open to the side,
        // which stays a shape: of any other step it is left out.
        let takes_margin = (pocket && ids.iter().any(|id| flat.iter().any(|(i, ..)| i == id)))
            || (contour && ids.iter().any(|id| open_of(*id).is_some()));
        let was_built = |id: u64| -> Option<[f64; 2]> {
            let pair = tie.get("built")?.get(id.to_string())?.as_array()?;
            Some([pair.first()?.as_f64()?, pair.get(1)?.as_f64()?])
        };
        // What the areas an outline takes the place of were cut as, all
        // together: from the highest start to the deepest end.
        let mut gained: Vec<(u64, [f64; 2])> = Vec::new();
        let mut new_ids: Vec<u64> = Vec::new();
        for id in &ids {
            if pocket && replaced.contains(id) {
                // The outline it lies in, or, of a lost area that lies in
                // none any more, its part's outlines.
                let model = flat.iter().find(|(i, ..)| i == id).map(|(_, m, ..)| *m);
                let theirs: Vec<u64> = match lies_in.get(id) {
                    Some(outlines) => outlines.clone(),
                    None => outlines.iter().filter(|(_, m, _)| Some(*m) == model).map(|(o, ..)| *o).collect(),
                };
                for outline in theirs {
                    if !new_ids.contains(&outline) {
                        new_ids.push(outline);
                    }
                    if let Some([start, end]) = was_built(*id) {
                        match gained.iter_mut().find(|(o, _)| *o == outline) {
                            Some((_, was)) => *was = [was[0].min(start), was[1].max(end)],
                            None => gained.push((outline, [start, end])),
                        }
                    }
                }
            } else if !new_ids.contains(id) {
                new_ids.push(*id);
            }
        }
        step["regionIds"] = json!(new_ids);
        let tie = step["task"]["fromModel"].as_object_mut().expect("tied");
        tie.remove("openEdges");
        if takes_margin && margin != FromModel::MARGIN {
            tie.insert("margin".into(), json!(margin));
        }
        if let Some(built) = tie.get_mut("built").and_then(Value::as_object_mut) {
            built.retain(|key, _| key.parse::<u64>().map_or(true, |id| new_ids.contains(&id)));
            for (outline, was) in &gained {
                built.entry(outline.to_string()).or_insert_with(|| json!(was));
            }
            if built.is_empty() {
                tie.remove("built");
                tie.remove("builtStock");
            }
        }
    }
    if project.contains_key("steps") {
        project.insert("steps".into(), json!(new_steps));
    }
    if let Some(list) = project
        .get_mut("design")
        .and_then(|d| d.get_mut("regions"))
        .and_then(Value::as_array_mut)
    {
        list.retain(|r| id_of(r).is_none_or(|id| !dropped.contains(&id)));
        for r in list.iter_mut() {
            let Some(areas) = id_of(r).and_then(|id| kept.get(&id)) else { continue };
            if let Some(f) = r.get_mut("feature").and_then(Value::as_object_mut) {
                f.insert("areas".into(), json!(areas));
            }
        }
    }
    Ok(file)
}

/// Version 6 to 7. The stock may say where its files' work origin is
/// (`base.origin`). Nothing in an older file changes: the version is raised
/// so that an older app refuses a file whose origin may be moved, instead of
/// cutting it measured from the wrong point.
fn work_origin(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 7.into();
    Ok(file)
}

/// Version 5 to 6. A drawing may hold a model's shapes with their heights
/// (`feature`), on a layer of the part's own (`model`), and a step may take
/// its heights from the model (`fromModel`). Nothing in an older file
/// changes: the version is raised so that an older app refuses a file with
/// such a step instead of cutting the depth typed into it.
fn model_shapes(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 6.into();
    Ok(file)
}

/// Version 4 to 5. A drawing may hold 3D models placed in the stock
/// (`models`). Nothing in an older file changes: the version is raised so
/// that an older app refuses a file with a model in it instead of opening
/// it without its part.
fn models(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 5.into();
    Ok(file)
}

/// Version 3 to 4. A shape of the drawing may be an open line (`open`).
/// Nothing in an older file changes: the version is raised so that an older
/// app refuses a file with lines in it instead of closing them into areas.
fn open_lines(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 4.into();
    Ok(file)
}

/// Version 1 to 2. What the list holds was called a job and kept what it
/// does under `inlay`, from when the app made inlays only. It holds
/// operations and steps done by hand as well: the list is `steps`, and what
/// a step does is its `task`. Nothing else changes.
fn steps_from_jobs(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    let project = file
        .get_mut("project")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("the file has no project")?;
    if let Some(mut jobs) = project.remove("jobs") {
        for job in jobs.as_array_mut().ok_or("the jobs are not a list")? {
            let job = job.as_object_mut().ok_or("a job is not an object")?;
            if let Some(inlay) = job.remove("inlay") {
                job.insert("task".into(), inlay);
            }
        }
        project.insert("steps".into(), jobs);
    }
    file["formatVersion"] = 2.into();
    Ok(file)
}

/// Version 2 to 3. Every step said what it was cut in. The stock is one
/// board: what it is made of is said once, under `base`, and a step's own
/// `material` is left for the material of an inlay's plug or insert. The stock
/// takes the material of the first operation that cuts it, else of the
/// first inlay, whose pocket was cut in it.
fn stock_material(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    let project = file
        .get_mut("project")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("the file has no project")?;
    let kind = |step: &serde_json::Value| step["task"]["type"].as_str().unwrap_or("").to_string();
    let steps = project
        .get("steps")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    // A facing that starts above the surface trims a plug: it was in the plug's material.
    let cuts_stock = |step: &&serde_json::Value| match kind(step).as_str() {
        "pocket" | "contour" | "chamfer" => true,
        "facing" => {
            let task = &step["task"];
            !(task["above"].as_f64().unwrap_or(0.0) > 0.0
                || task["aboveAuto"].as_bool().unwrap_or(false))
        }
        _ => false,
    };
    let is_inlay = |step: &&serde_json::Value| matches!(kind(step).as_str(), "vcarve" | "flat");
    let material = steps
        .iter()
        .find(cuts_stock)
        .or_else(|| steps.iter().find(is_inlay))
        .and_then(|step| step.get("material").cloned());
    if let Some(material) = material {
        let base = project
            .entry("base")
            .or_insert_with(|| serde_json::json!({ "thickness": BaseStock::default().thickness }));
        if let Some(base) = base.as_object_mut() {
            base.entry("material").or_insert(material);
        }
    }
    file["formatVersion"] = 3.into();
    Ok(file)
}

fn hardwood() -> Material {
    Material::HARDWOOD
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub design: Option<Design>,
    #[serde(default)]
    pub steps: Vec<Step>,
    /// Copies of the tools the steps refer to, so the project opens correctly
    /// on a machine with a different tool list.
    #[serde(default)]
    pub tools: Vec<Tool>,
    /// The number each of the project's tools goes by in every file made
    /// from it, by the tool's id: the machine is loaded once, and each file
    /// calls for the same tool by the same number. A tool without a number
    /// is given one by the file that uses it, among those not taken here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tool_numbers: BTreeMap<String, u32>,
    /// Copies of the toolpath profiles the steps' row choices name, so the
    /// project knows what each is for wherever it is opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    /// The board the pockets are cut into.
    #[serde(default)]
    pub base: BaseStock,
    /// The machine the files are for.
    #[serde(default)]
    pub machine: Machine,
    /// Clearances and tabs for an inlay that has none of its own: one from a
    /// file written before each inlay had them.
    #[serde(default)]
    pub setup: Setup,
    /// The angle an end mill ramps down into each material at, in degrees
    /// from level, by the material's key: copies of the tool library's, for
    /// the materials the project cuts, so that it is cut the same wherever it
    /// is opened. Used where a setup ramps by material
    /// ([`Setup::ramp_by_material`]); a material without one ramps at the
    /// setup's `ramp_angle`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ramp_angles: BTreeMap<String, f64>,
    /// The project was made with the built-in ramp angles in force
    /// ([`crate::tools::DEFAULT_RAMP_ANGLES`]): the page keeps in
    /// `ramp_angles` the angle of each material it cuts, the library's own or
    /// else the built-in one. A file without it is from before them: a
    /// material the library gives no angle ramps at the setup's, as it did.
    /// The core cuts from `ramp_angles` alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ramp_defaults: bool,
    /// How the stock is checked against the project's 3D models. Left out
    /// of the file while it is as usual.
    #[serde(default, skip_serializing_if = "Check::is_usual")]
    pub check: Check,
}

/// How the stock is checked against the parts of the 3D models placed in it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Check {
    /// The smallest difference between the stock and a part that is said,
    /// mm: material left on the part, or cut into it, less than this is not.
    pub smallest: f64,
}

impl Check {
    /// The smallest difference said unless the project says otherwise, mm.
    pub const SMALLEST: f64 = 0.05;
    /// What it may be set to, mm. Not finer than a part's curved faces are
    /// read, 0.01 mm (`DEFLECTION` in the page's reader); and not so coarse
    /// that a millimetre of material left on a part goes unsaid.
    pub const SMALLEST_RANGE: [f64; 2] = [0.01, 1.0];

    fn is_usual(&self) -> bool {
        *self == Check::default()
    }

    pub fn validate(&self) -> Result<(), String> {
        let [lo, hi] = Check::SMALLEST_RANGE;
        if !(self.smallest.is_finite() && self.smallest >= lo && self.smallest <= hi) {
            return Err(format!(
                "the smallest difference the comparison with the part says must be from {lo} to {hi} mm"
            ));
        }
        Ok(())
    }
}

impl Default for Check {
    fn default() -> Self {
        Check {
            smallest: Check::SMALLEST,
        }
    }
}

/// The machine the output is for. The G-code is always written for the
/// Carvera Community Firmware; these are the limits the files are checked
/// against. Older files also say how far the tool moves in Z and how high the
/// holder stands over the bed: nothing asks either any more, and both are
/// passed over, whatever they hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Machine {
    pub name: String,
    /// Lowest spindle speed the feeds model suggests, rpm.
    pub min_rpm: u32,
    /// Top spindle speed, rpm. The feeds model runs woods and plastics at it.
    pub max_rpm: u32,
    /// Rapid speed, mm/min, used for time estimates.
    pub rapid_rate: f64,
    /// How far the tool can move in X and Y, mm.
    pub travel: [f64; 2],
    /// Number of the first tool in a file; the rest follow in the order the
    /// tools are used. On a Carvera with a tool rack, T1 to T6 are rack
    /// slots and are loaded automatically, whatever is in them.
    pub first_tool: u32,
    /// Time one tool change takes, seconds, for the time estimates. 0
    /// leaves tool changes out of them.
    #[serde(skip_serializing_if = "is_zero")]
    pub tool_change_seconds: f64,
    /// The collet and what is round it, taken as a cylinder this wide and
    /// `holder_height` tall, mm. Until the diameter is set, no stick-out is
    /// worked out from the material on the bed; on the 4th axis both have a
    /// default, and are read by [`crate::axis::collet`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holder_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holder_height: Option<f64>,
    /// The housing above the collet, as wide as this, mm. Used only with `holder_height`;
    /// without it as wide as the collet on the bed, and by its sides' defaults on the axis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spindle_diameter: Option<f64>,
    /// How far the housing reaches to the left and to the right of the tool's
    /// middle, seen from the front, mm. Read on the 4th axis alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spindle_left: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spindle_right: Option<f64>,
    /// The least of a bit that must be inside the collet, mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_grip: Option<f64>,
    /// The 4th-axis module's sizes, as far as they are typed. Read them by
    /// [`crate::axis::module_of`], which has the defaults.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis: Option<crate::axis::MachineAxis>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// The most a tool change may be said to take, seconds.
pub const MAX_TOOL_CHANGE_SECONDS: f64 = 3600.0;

impl Default for Machine {
    fn default() -> Self {
        Self {
            name: "Carvera Air".into(),
            min_rpm: 5000,
            max_rpm: 13000,
            rapid_rate: 2000.0,
            travel: [300.0, 200.0],
            first_tool: 1,
            tool_change_seconds: 0.0,
            holder_diameter: None,
            holder_height: None,
            spindle_diameter: None,
            spindle_left: None,
            spindle_right: None,
            min_grip: None,
            axis: None,
        }
    }
}

impl Machine {
    /// The most each length of the holder may be, mm: `[holderDiameter,
    /// holderHeight, spindleDiameter, minGrip]`. Far past any desktop machine;
    /// each must be more than 0.
    pub const MOST_HOLDING: [f64; 4] = [200.0, 500.0, 500.0, 100.0];

    /// Why a spindle's diameter alone is refused: without the holder's
    /// height, where the spindle begins is not known.
    pub const SPINDLE_WITHOUT_HEIGHT: &'static str =
        "the spindle's diameter needs the holder's height, which says how far above the holder's underside the spindle begins";

    /// Enough of the holder is set for a stick-out to be worked out at all on
    /// the bed: its diameter. On the 4th axis what is not typed has a default
    /// ([`crate::axis::collet`]).
    pub fn holding_known(&self) -> bool {
        self.holder_diameter.is_some()
    }

    pub fn validate(&self) -> Result<(), String> {
        let ok = |v: f64| v.is_finite() && v > 0.0;
        if self.name.trim().is_empty() {
            return Err("the machine needs a name".into());
        }
        if self.max_rpm == 0 {
            return Err("the machine's top spindle speed must be greater than 0".into());
        }
        // A lowest speed over the top speed is not refused: a file from
        // before the lowest speed was kept may have a slow top speed. The
        // feeds model holds it to the top speed.
        if self.min_rpm == 0 {
            return Err("the machine's lowest spindle speed must be greater than 0".into());
        }
        if !(self.tool_change_seconds.is_finite()
            && self.tool_change_seconds >= 0.0
            && self.tool_change_seconds <= MAX_TOOL_CHANGE_SECONDS)
        {
            return Err("the time for a tool change must be from 0 to 3600 seconds".into());
        }
        if !ok(self.rapid_rate) {
            return Err("the machine's rapid speed must be greater than 0".into());
        }
        if !ok(self.travel[0]) || !ok(self.travel[1]) {
            return Err("the machine's travel must be greater than 0".into());
        }
        if !(1..=99).contains(&self.first_tool) {
            return Err("the first tool number must be from 1 to 99".into());
        }
        let [diameter, height, spindle, grip] = Machine::MOST_HOLDING;
        let within = |v: f64, most: f64| v.is_finite() && v > 0.0 && v <= most;
        for (value, most, what) in [
            (self.holder_diameter, diameter, "the holder's diameter"),
            (self.holder_height, height, "the holder's height"),
            (self.spindle_diameter, spindle, "the spindle's diameter"),
            (self.min_grip, grip, "the least length the holder grips"),
        ] {
            if value.is_some_and(|v| !within(v, most)) {
                return Err(format!("{what} must be greater than 0 and at most {most} mm"));
            }
        }
        if self.spindle_diameter.is_some() && self.holder_height.is_none() {
            return Err(Machine::SPINDLE_WITHOUT_HEIGHT.into());
        }
        Ok(())
    }
}

/// Clearances and tabs: how the files of a project are cut, whatever the
/// inlay. Lengths in mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Setup {
    /// Height above the board at which the tool travels between cuts.
    pub safe_height: f64,
    /// Height above already-cut material at which a rapid descent stops and the
    /// plunge feed takes over.
    pub plunge_clearance: f64,
    /// How far past the bottom of its board a part is cut, so that it comes
    /// free cleanly.
    pub through_cut: f64,
    /// Width of material left in each tab.
    pub tab_width: f64,
    /// Roughly how far apart tabs are along an outline.
    pub tab_spacing: f64,
    /// Thickness of a tab. Never more than half the board.
    pub tab_thickness: f64,
    /// Board left around a plug that is cut out of it, beyond the width of
    /// the cut.
    pub cut_out_border: f64,
    /// How steeply an end mill goes down into material, in degrees from level:
    /// it descends along its path instead of plunging. 0 plunges straight.
    /// Where the setup ramps by material, that of a material without an
    /// angle of its own.
    pub ramp_angle: f64,
    /// Each file ramps at the angle of the material it cuts, from the
    /// project's `ramp_angles`, instead of at `ramp_angle` everywhere.
    pub ramp_by_material: bool,
    /// An end mill that goes down into an area it clears goes down round a
    /// helix where there is room for one, at the slope of the ramp, instead
    /// of along its path. Not written while false, so that a file without it
    /// reads as before.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub helix: bool,
    /// Material left on walls by the passes that clear or cut out, and taken off
    /// in one light pass at the end. 0 leaves none.
    pub finish_allowance: f64,
    /// Loose inserts cut out by an end mill wider than the pocket's smallest:
    /// how much further than the pocket is deep the smaller end mills cut the
    /// end that goes into it.
    pub insert_fit_extra: f64,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            safe_height: 5.0,
            plunge_clearance: 1.0,
            through_cut: 0.2,
            tab_width: 4.0,
            tab_spacing: 40.0,
            tab_thickness: 1.0,
            cut_out_border: 5.0,
            ramp_angle: 5.0,
            ramp_by_material: true,
            helix: false,
            finish_allowance: 0.1,
            insert_fit_extra: 0.5,
        }
    }
}

impl Setup {
    /// The least and the most each may be. The plunge height is also held
    /// to the travel height.
    pub const LOWEST: Setup = Setup {
        safe_height: 1.0,
        plunge_clearance: 0.1,
        through_cut: 0.0,
        tab_width: 0.5,
        tab_spacing: 5.0,
        tab_thickness: 0.1,
        cut_out_border: 0.0,
        ramp_angle: 0.0,
        ramp_by_material: false,
        helix: false,
        finish_allowance: 0.0,
        insert_fit_extra: 0.0,
    };
    pub const HIGHEST: Setup = Setup {
        safe_height: 50.0,
        plunge_clearance: 50.0,
        through_cut: 2.0,
        tab_width: 50.0,
        tab_spacing: 1000.0,
        tab_thickness: 20.0,
        cut_out_border: 100.0,
        ramp_angle: 45.0,
        ramp_by_material: true,
        helix: true,
        finish_allowance: 1.0,
        insert_fit_extra: 10.0,
    };

    /// The clearances and tabs a step's files are cut with.
    pub fn of(project: &Project, step: &Step) -> Setup {
        step.setup.unwrap_or(project.setup)
    }

    /// The angle an end mill ramps down into `material` at, in degrees from
    /// level: the project's for that material where the setup ramps by
    /// material and the project has one, else `ramp_angle`.
    pub fn ramp_angle_for(&self, project: &Project, material: &Material) -> f64 {
        if !self.ramp_by_material {
            return self.ramp_angle;
        }
        project
            .ramp_angles
            .get(material.key())
            .copied()
            .unwrap_or(self.ramp_angle)
    }

    /// Depth gained per mm of travel while an end mill ramps into
    /// `material`, or 0 when it plunges straight down.
    pub fn ramp_slope_for(&self, project: &Project, material: &Material) -> f64 {
        self.ramp_angle_for(project, material).to_radians().tan()
    }

    /// The thickness of the tabs on a board this thick.
    pub fn tab_thickness_on(&self, board: f64) -> f64 {
        (board / 2.0).min(self.tab_thickness)
    }

    pub fn validate(&self) -> Result<(), String> {
        let (low, high) = (Self::LOWEST, Self::HIGHEST);
        let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
        if !within(self.safe_height, low.safe_height, high.safe_height) {
            return Err("the travel height must be from 1 to 50 mm".into());
        }
        if !within(
            self.plunge_clearance,
            low.plunge_clearance,
            self.safe_height,
        ) {
            return Err(
                "the plunge height must be at least 0.1 mm and no more than the travel height"
                    .into(),
            );
        }
        if !within(self.through_cut, low.through_cut, high.through_cut) {
            return Err("the cut past the bottom of the stock must be from 0 to 2 mm".into());
        }
        if !within(self.tab_width, low.tab_width, high.tab_width) {
            return Err("the tab width must be from 0.5 to 50 mm".into());
        }
        if !within(self.tab_spacing, low.tab_spacing, high.tab_spacing) {
            return Err("the tab spacing must be from 5 to 1000 mm".into());
        }
        if !within(self.tab_thickness, low.tab_thickness, high.tab_thickness) {
            return Err("the tab thickness must be from 0.1 to 20 mm".into());
        }
        if !within(self.cut_out_border, low.cut_out_border, high.cut_out_border) {
            return Err("the board left around a cut-out plug must be from 0 to 100 mm".into());
        }
        if !within(self.ramp_angle, low.ramp_angle, high.ramp_angle) {
            return Err("the ramp angle must be from 0 to 45 degrees".into());
        }
        if !within(
            self.finish_allowance,
            low.finish_allowance,
            high.finish_allowance,
        ) {
            return Err("the finishing allowance must be from 0 to 1 mm".into());
        }
        if !within(
            self.insert_fit_extra,
            low.insert_fit_extra,
            high.insert_fit_extra,
        ) {
            return Err(
                "the depth an insert's fitted end is cut past the pocket's must be from 0 to 10 mm"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Where across a board its files' work origin lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginX {
    #[default]
    Left,
    Middle,
    Right,
}

/// Where up a board its files' work origin lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginY {
    #[default]
    Bottom,
    Middle,
    Top,
}

/// What a file's Z0 is: the stock's top face, or the bed under the stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginZ {
    #[default]
    Top,
    Bed,
}

/// The point every file's coordinates are measured from: one of nine points
/// of the board it is cut on, and Z0 on its top face or on the bed under it.
/// Each board takes the same point of its own: the stock, a plug blank, an
/// insert board. Lengths everywhere else in the app stay measured from the
/// board's bottom-left corner and its top face; only the file is moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WorkOrigin {
    #[serde(default, skip_serializing_if = "is_default")]
    pub x: OriginX,
    #[serde(default, skip_serializing_if = "is_default")]
    pub y: OriginY,
    #[serde(default, skip_serializing_if = "is_default")]
    pub z: OriginZ,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

impl WorkOrigin {
    /// The stock's bottom-left corner, Z0 on its top face.
    pub fn is_default(&self) -> bool {
        *self == WorkOrigin::default()
    }

    /// Where the file's zero is, in plain words, for the file's header:
    /// `Z0 = top of the stock, X0 Y0 = left bottom corner of the stock`.
    /// With `blank`, a plug's or insert's own board is meant, not the stock.
    /// Only characters a comment may hold.
    pub fn describe(&self, blank: bool) -> String {
        let what = crate::build::blank_word(blank);
        let z = match self.z {
            OriginZ::Top => format!("top of the {what}"),
            OriginZ::Bed => format!("bed under the {what}"),
        };
        let point = match (self.x, self.y) {
            (OriginX::Middle, OriginY::Middle) => format!("centre of the {what}"),
            (OriginX::Middle, y) => format!(
                "middle of the {} edge of the {what}",
                if y == OriginY::Top { "top" } else { "bottom" }
            ),
            (x, OriginY::Middle) => format!(
                "middle of the {} edge of the {what}",
                if x == OriginX::Left { "left" } else { "right" }
            ),
            (x, y) => format!(
                "{} {} corner of the {what}",
                if x == OriginX::Left { "left" } else { "right" },
                if y == OriginY::Top { "top" } else { "bottom" }
            ),
        };
        format!("Z0 = {z}, X0 Y0 = {point}")
    }

    /// Where the file's zero lies on a board `width` × `height` and
    /// `thickness` thick, in the board's own frame: X and Y from its
    /// bottom-left corner, Z from its top face. To the micrometre, as the
    /// file is written, so that a move read back from the file lands where
    /// it would have with the origin at the corner.
    pub fn offset(&self, width: f64, height: f64, thickness: f64) -> [f64; 3] {
        let micro = |v: f64| {
            let r = (v * 1000.0).round() / 1000.0;
            if r == 0.0 { 0.0 } else { r }
        };
        let x = match self.x {
            OriginX::Left => 0.0,
            OriginX::Middle => width / 2.0,
            OriginX::Right => width,
        };
        let y = match self.y {
            OriginY::Bottom => 0.0,
            OriginY::Middle => height / 2.0,
            OriginY::Top => height,
        };
        let z = match self.z {
            OriginZ::Top => 0.0,
            OriginZ::Bed => -thickness,
        };
        [micro(x), micro(y), micro(z)]
    }
}

/// The stock: the board that receives the inlays and is cut by the other
/// operations. Its outline is the design's page (after scaling). Its files'
/// work origin is the point `origin` names: the bottom-left corner with Z0
/// on its top face unless it says otherwise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseStock {
    pub thickness: f64,
    /// What the stock is made of: chooses which cutting settings of each
    /// tool are used wherever the stock is cut.
    #[serde(default = "hardwood")]
    pub material: Material,
    /// The stock's colour in the app's pictures, as `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The point every file's coordinates are measured from, on the board
    /// it is cut on. Left out of the file at the bottom-left corner with Z0
    /// on the top face.
    #[serde(default, skip_serializing_if = "WorkOrigin::is_default")]
    pub origin: WorkOrigin,
    /// How it is held: on the bed, which is left out of the file, or as a
    /// bar on the 4th axis (`held`, `bar`, `farEnd`, `heldOn`).
    #[serde(flatten)]
    pub held: crate::axis::Held,
}

impl Default for BaseStock {
    fn default() -> Self {
        Self {
            thickness: 18.0,
            material: Material::HARDWOOD,
            color: None,
            origin: WorkOrigin::default(),
            held: crate::axis::Held::Bed,
        }
    }
}

/// True for a colour written as `#rrggbb`.
fn is_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// An imported drawing, reduced to filled regions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Design {
    /// File name the design was imported from.
    pub source_name: String,
    /// Size of the drawing's page as imported, mm, before `scale`.
    pub width: f64,
    pub height: f64,
    /// Uniform scale applied to the regions when they are used.
    #[serde(default = "one")]
    pub scale: f64,
    /// Flip the whole design left to right. This corrects a drawing made
    /// mirrored; plugs are mirrored automatically and do not need this.
    #[serde(default)]
    pub mirror: bool,
    pub regions: Vec<DesignRegion>,
    /// The drawing's layers, the top one first. A drawing without any is one
    /// layer, with the id 0, and is written without them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
    /// The 3D models placed in the stock, each a part to be cut from it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<PlacedModel>,
    /// Of the project as the material lies after a turn
    /// (`turn::as_it_lies`): `mirror` was turned by the turn, not drawn so,
    /// and a part's shapes are kept mirrored already, each point where it
    /// lies, its rings in the order they are kept, so that what reads them
    /// as they are kept finds them where they lie; placing them turns their
    /// order round as it does a drawn shape's. Never in a file.
    #[serde(skip)]
    pub laid_mirror: bool,
}

/// Which side of a model is up in the stock, by the axes of its file. A
/// side alone does not say how the part then lies about the upright axis,
/// so each side has its one turn: see [`Up::stand`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Up {
    #[serde(rename = "+z")]
    PlusZ,
    #[serde(rename = "-z")]
    MinusZ,
    #[serde(rename = "+y")]
    PlusY,
    #[serde(rename = "-y")]
    MinusY,
    #[serde(rename = "+x")]
    PlusX,
    #[serde(rename = "-x")]
    MinusX,
}

impl Up {
    pub const ALL: [Up; 6] = [
        Up::PlusZ,
        Up::MinusZ,
        Up::PlusY,
        Up::MinusY,
        Up::PlusX,
        Up::MinusX,
    ];

    /// A point of the model's file as it lies once this side is up: the
    /// side named is turned to +Z, by a quarter or a half turn about the
    /// file's x axis, or for `+x` and `-x` about its y axis. A turn, never a
    /// mirror. Where the part then stands in the stock is the placing's to
    /// say: this only turns it.
    pub fn stand(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        match self {
            Up::PlusZ => [x, y, z],
            Up::MinusZ => [x, -y, -z],
            Up::PlusY => [x, -z, y],
            Up::MinusY => [x, z, -y],
            Up::PlusX => [-z, y, x],
            Up::MinusX => [z, y, -x],
        }
    }

    /// A point as it lies with this side up, put back in the axes of the
    /// model's file: [`Up::stand`] undone.
    pub fn unstand(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        match self {
            Up::PlusZ => [x, y, z],
            Up::MinusZ => [x, -y, -z],
            Up::PlusY => [x, z, -y],
            Up::MinusY => [x, -z, y],
            Up::PlusX => [z, y, -x],
            Up::MinusX => [-z, y, x],
        }
    }
}

/// A 3D model placed in the stock: a part to be cut from it.
///
/// The model itself, a STEP file, is not in the project. It is kept beside
/// the projects under its fingerprint, and put into a project file when one
/// is written to be passed on. What is here is which model it is and how
/// the part sits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedModel {
    /// Unique within the design.
    pub id: u32,
    /// The fingerprint of the model's file: see [`crate::model::fingerprint`].
    pub fingerprint: String,
    /// The name of the file it was read from.
    pub name: String,
    /// Which body of the file, counted from 0 in the file's order. Missing
    /// for all of its bodies together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<u32>,
    /// Which side of the model is up.
    pub up: Up,
    /// How far the part is turned about X and then about Y once it stands,
    /// before `turn`, degrees: of a part that has none of its sides squarely
    /// up, with `up` +z. See [`crate::tilt`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<[f64; 2]>,
    /// How many times the size in its file the part is, the same each way: 1
    /// as the file has it. What is worked out of a part is handed its
    /// triangles and faces at this size already: see [`crate::scaled`].
    #[serde(default = "one", skip_serializing_if = "crate::scaled::is_as_in_its_file")]
    pub scale: f64,
    /// How far the part is turned about the upright axis once it stands,
    /// degrees, counter-clockwise seen from above.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: f64,
    /// Where the part lies on the stock: the lower left corner of
    /// [`PlacedModel::bounds`], the box round the part's own box turned as
    /// the part is, in mm from the stock's lower left corner. It is in the
    /// stock's millimetres as they are, whatever the drawing's `scale` and
    /// `mirror`, which are of the drawing's shapes alone.
    pub at: [f64; 2],
    /// How far the part's bottom is above the stock's bottom, mm. 0 for a
    /// part that stands on it, which a cut right through the stock then
    /// frees at its true size.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lift: f64,
    /// The size of the box round the part as it stands with `up` up and
    /// tilted, before it is turned by `turn`: along x, along y and its height,
    /// mm. It follows from the model, `scale`, `body`, `up` and `tilt`, and whoever
    /// changes one of them writes it anew. It is kept so that the project says how
    /// large its part is where the model is not at hand.
    pub size: [f64; 3],
}

/// Which of the things that are said of how a part sits in the stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelCheckKind {
    /// It stands higher than the stock is thick.
    TooHigh,
    /// The box round it reaches past the stock's edge.
    PastEdge,
    /// It is lifted off the stock's bottom.
    Lifted,
}

/// What is to be said of how a part sits in the stock.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCheck {
    /// The id of the model it is about.
    pub model: u32,
    /// Which thing it says, for whoever says it in fewer words than `text`.
    pub kind: ModelCheckKind,
    /// True for what cannot be cut as it is; false for what is to be known.
    pub refused: bool,
    pub text: String,
}

impl PlacedModel {
    /// The longest a model's name may be, in characters.
    pub const MOST_NAME: usize = 255;
    /// The furthest a part may lie from the stock's corner, and the largest
    /// it may be, mm: far past any machine, and well within what the
    /// numbers hold exactly.
    pub const MOST_LENGTH: f64 = 100_000.0;
    /// The smallest a part may be along a side, mm.
    pub const LEAST_SIZE: f64 = 0.001;
    /// The most a part may be turned either way, degrees: a whole turn.
    pub const MOST_TURN: f64 = 360.0;

    /// The box round the part's own box as it lies on the stock, turned:
    /// x0, y0, x1, y1. The part is inside it, and fills it only when the
    /// part is itself a box or is not turned off the square: a disc turned
    /// by an eighth lies well within.
    pub fn bounds(&self) -> [f64; 4] {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        // The box round a rectangle turned about a corner: its sides laid
        // along each axis.
        let wide = self.size[0] * cos.abs() + self.size[1] * sin.abs();
        let deep = self.size[0] * sin.abs() + self.size[1] * cos.abs();
        [self.at[0], self.at[1], self.at[0] + wide, self.at[1] + deep]
    }

    /// The triangles of the model's file as the part lies in the stock:
    /// stood with `up` up and tilted, turned by `turn`, and moved so that the box
    /// round its own box has its lower left corner at `at` and its bottom
    /// is `lift` above z = 0, which here is the stock's bottom.
    ///
    /// The part's own box is taken from the triangles, not from `size`, so
    /// that a size gone stale does not move the part.
    pub fn place(&self, triangles: &[crate::model::Triangle]) -> Vec<crate::model::Triangle> {
        let stood = self.stood(triangles);
        let Some((low, high)) = crate::model::extent(&stood) else {
            return Vec::new();
        };
        let (sin, cos, corner) = self.turning(low, high);
        let turned = |x: f64, y: f64| [x * cos - y * sin, x * sin + y * cos];
        stood
            .iter()
            .map(|triangle| {
                triangle.map(|p| {
                    let [x, y] = turned(p[0] - low[0], p[1] - low[1]);
                    [
                        x - corner[0] + self.at[0],
                        y - corner[1] + self.at[1],
                        p[2] - low[2] + self.lift,
                    ]
                })
            })
            .collect()
    }

    /// The part placed so when its file has changed from `old` triangles
    /// to `new` ones: the file's origin kept where it lay in the stock, so
    /// that what the change left as it was lies where it lay, however the
    /// part's own box grew or shrank; `size` that of the new box. Its side
    /// up, tilt, turn, lift and body are kept: a part that grew at its bottom
    /// still stands on what it stood on. None where either has no
    /// triangles.
    ///
    /// A point `p` of the file lies at `R(stand(p) - low) - corner + at`;
    /// kept there, `at' = at + R(low' - low) + corner' - corner`.
    pub fn refitted(
        &self,
        old: &[crate::model::Triangle],
        new: &[crate::model::Triangle],
    ) -> Option<PlacedModel> {
        let ((low, high), (low2, high2)) = (self.own_box(old)?, self.own_box(new)?);
        let (sin, cos, corner) = self.turning(low, high);
        let (_, _, corner2) = self.turning(low2, high2);
        let (dx, dy) = (low2[0] - low[0], low2[1] - low[1]);
        Some(PlacedModel {
            at: [
                self.at[0] + dx * cos - dy * sin + corner2[0] - corner[0],
                self.at[1] + dx * sin + dy * cos + corner2[1] - corner[1],
            ],
            size: [high2[0] - low2[0], high2[1] - low2[1], high2[2] - low2[2]],
            ..self.clone()
        })
    }

    /// The sine and cosine of the turn, and where the lower left corner of
    /// the box round the part lies from the corner of its own box turned:
    /// what [`PlacedModel::place`] works with, for a part whose own box, as
    /// it stands, runs from `low` to `high`.
    pub(crate) fn turning(&self, low: P3, high: P3) -> (f64, f64, [f64; 2]) {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let turned = |x: f64, y: f64| [x * cos - y * sin, x * sin + y * cos];
        // Where the corners of the part's own box go when it is turned about
        // its lower left corner: the least of them is the corner of the box
        // round it, which `at` names.
        let (wide, deep) = (high[0] - low[0], high[1] - low[1]);
        let corners = [
            turned(0.0, 0.0),
            turned(wide, 0.0),
            turned(wide, deep),
            turned(0.0, deep),
        ];
        let corner = corners.iter().fold([f64::INFINITY; 2], |least, c| {
            [least[0].min(c[0]), least[1].min(c[1])]
        });
        (sin, cos, corner)
    }

    /// A point of the part as it lies in the stock, put back where it is in
    /// the axes of the model's file: [`PlacedModel::place`] undone. `own`
    /// is the part's own box as it stands ([`PlacedModel::own_box`]) of the
    /// triangles that were placed: the placing is measured from it. The box
    /// round the triangles in the file does not do for a tilted part.
    ///
    /// What is said of a part in the file's own axes is the same wherever
    /// the part is moved, however it is turned and lifted.
    pub fn unplace(&self, point: P3, own: (P3, P3)) -> P3 {
        let (low, high) = own;
        let (sin, cos, corner) = self.turning(low, high);
        let (x, y) = (
            point[0] - self.at[0] + corner[0],
            point[1] - self.at[1] + corner[1],
        );
        self.stance().unstand([
            x * cos + y * sin + low[0],
            y * cos - x * sin + low[1],
            point[2] - self.lift + low[2],
        ])
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        let fail = |what: &str| Err(format!("part \"{}\": {what}", self.name));
        if !crate::model::is_fingerprint(&self.fingerprint) {
            return fail("its fingerprint must be 64 digits of 0 to 9 and a to f");
        }
        if self.name.trim().is_empty() {
            return Err(format!("part {} has no name", self.id));
        }
        if self.name.chars().count() > Self::MOST_NAME {
            return Err(format!(
                "part {} has a name of more than {} characters",
                self.id,
                Self::MOST_NAME
            ));
        }
        let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
        if !self
            .size
            .iter()
            .all(|v| within(*v, Self::LEAST_SIZE, Self::MOST_LENGTH))
        {
            return fail("its size must be from 0.001 to 100000 mm each way");
        }
        if !self
            .at
            .iter()
            .all(|v| within(*v, -Self::MOST_LENGTH, Self::MOST_LENGTH))
        {
            return fail("its place must be within 100000 mm of the stock's corner");
        }
        if !within(self.turn, -Self::MOST_TURN, Self::MOST_TURN) {
            return fail("its turn must be from -360 to 360 degrees");
        }
        if let Some(why) = crate::tilt::refusal(self) {
            return fail(why);
        }
        if let Some(why) = crate::scaled::refusal(self.scale) {
            return fail(why);
        }
        if !within(self.lift, 0.0, Self::MOST_LENGTH) {
            return fail(
                "it cannot sit below the stock's bottom, nor be lifted more than 100000 mm",
            );
        }
        Ok(())
    }
}

/// A layer of the drawing: shapes that are named, shown, locked and coloured
/// together. An outline that lies wholly inside another is a hole in it only
/// when both are on the same layer; shapes on different layers lie on top of
/// each other whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    /// Unique within the design.
    pub id: u32,
    pub name: String,
    /// Not drawn on the screens. Its shapes are cut all the same by the
    /// steps that use them.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Its shapes are not moved, resized or deleted on the screens.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// The colour of its shapes' lines on the screens, as `#rrggbb`. Without
    /// one the screens choose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The layer of a part's shapes: the id of the [`PlacedModel`] whose
    /// shapes are on it, and nothing else is. One to a part. Missing for a
    /// layer of drawn shapes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<u32>,
}

fn one() -> f64 {
    1.0
}

/// One shape of the design, the unit the user selects: a filled area, or
/// an open line, which has no inside and is only for a contour to run along.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignRegion {
    /// Unique within the design.
    pub id: u32,
    /// Fill colour in the drawing as `#rrggbb`, when it was a plain colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The id of the layer it is on. 0 is not written.
    #[serde(default, skip_serializing_if = "is_layer_zero")]
    pub layer: u32,
    /// Outer boundary, counter-clockwise, mm, Y up, origin at the page's
    /// bottom-left corner. Of an open line, its points from one end to the
    /// other: nothing joins the last to the first.
    pub outer: Ring,
    /// Holes, clockwise. An open line has none.
    #[serde(default)]
    pub holes: Vec<Ring>,
    /// An open line and not a filled area. Not written for an area.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
    /// A shape of a model's part, written by the app from the model and
    /// never changed by hand: which feature of the part it is, and the
    /// heights it lies between. Missing for a drawn shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<Feature>,
}

fn is_layer_zero(v: &u32) -> bool {
    *v == 0
}

/// What a shape of a model's part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureKind {
    /// A flat floor seen from above, with whatever is deeper inside it.
    Area,
    /// The part's outline seen from above, with the ways right through it.
    Outline,
    /// A round hole ending in a point, which has no flat floor.
    Hole,
    /// A bevel or a rounding that goes all round a level edge, or a plain
    /// edge, sharp all round at one height.
    Edge,
    /// Sloped or curved faces of a part that hang together, where they are
    /// seen from above: its floor their lowest point, its top their highest.
    /// Only a pocket down to the part cuts one, clearing beside and over it
    /// level by level, never into the part.
    Surface,
}

/// A shape of a model's part: which feature of the part it is, and the
/// heights it lies between. Heights are mm above the stock's bottom, so
/// that a change of the stock's thickness changes none of them: a step
/// turns them into depths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feature {
    /// The id of the [`PlacedModel`] it is a feature of.
    pub model: u32,
    /// Which feature of the part it is, in the axes of the model's file, so
    /// that it is known again after the part is moved, turned or lifted, or
    /// its file is exported again.
    pub key: String,
    pub kind: FeatureKind,
    /// Where its material begins: the floor of the shape it lies in. Missing
    /// for the stock's surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<f64>,
    /// The lowest a flat-floored cut may go without cutting into the part.
    /// For a hole ending in a point, the bottom of its cylinder.
    pub floor: f64,
    /// For an area open to the side, as the app wrote areas at flat heights
    /// before version 8: how far it runs into the waste past the part, mm.
    /// Missing for an area closed all round. The app writes no such area
    /// now: the outline keeps them, in `areas`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<f64>,
    /// For a round hole: its size and how it ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole: Option<HoleShape>,
    /// For an edge: which side the material is cut away, and its bevel or
    /// rounding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<EdgeShape>,
    /// Not in the model's present file. Such a shape is cut by nothing.
    #[serde(default, skip_serializing_if = "is_false")]
    pub lost: bool,
    /// Of the outline: the part's areas at its flat heights that lie
    /// within it, what a pocket on the outline clears, each from its top to
    /// its floor. Not shapes of the drawing: no step takes one alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<FlatArea>,
}

/// One area of a part at a flat height, kept on its outline: everything of
/// the part at or below the height inside the walls that rise above it,
/// with what is deeper inside it, within the outline. What a pocket on the
/// outline clears down to `floor`, from `top`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatArea {
    /// Which level of the part it is, as a shape's key says which feature
    /// it is: in the axes of the model's file, so that a step's picked
    /// levels ([`FromModel::levels`]) are known again after the part is
    /// moved, turned or lifted and its shapes are worked out anew. No two
    /// areas of one outline have the same. Empty for an area written before
    /// version 10, which the file alone cannot key: no step picks it until
    /// the part's shapes are worked out anew.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// Outer boundary, counter-clockwise, mm, as the shapes' are.
    pub outer: Ring,
    /// Holes, clockwise: what rises above the floor inside the area.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Ring>,
    /// Where its material begins: the floor of the area it lies in. Missing for
    /// the stock's surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<f64>,
    /// Its flat floor, mm above the stock's bottom.
    pub floor: f64,
    /// It runs out to the outline, with no wall there: open to the waste.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
}

impl FlatArea {
    pub fn region(&self) -> Region {
        Region::with_holes(self.outer.clone(), self.holes.clone())
    }
}

/// A round hole of a model's part.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoleShape {
    pub diameter: f64,
    pub end: HoleEnd,
    /// Of a hole ending in a point: the angle of the point, degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    /// Of a hole ending in a point: the height of the point, mm above the
    /// stock's bottom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<f64>,
}

/// How a round hole ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoleEnd {
    /// Right through the part.
    Through,
    /// On a flat floor.
    Flat,
    /// In a point, as a drill leaves it.
    Point,
}

/// A bevel or a rounding along a level edge of a model's part, or a plain
/// edge, sharp: of width 0, with neither an angle nor a radius.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeShape {
    /// Where the material is cut away: outside the shape or inside it.
    pub side: Side,
    /// How wide the bevel or rounding is seen from above, mm; 0 for a plain
    /// edge.
    pub width: f64,
    /// A bevel's slope, degrees off upright.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    /// A rounding's radius, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    /// Of a bevel or a rounding the part has along part of its rim only:
    /// the stretch of the shape's outer ring it runs along ([`Along`]).
    /// Missing for one all the way round, and for a plain edge. Since
    /// version 17.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<Along>,
}

/// The stretch of a shape's outer ring that a bevel or a rounding runs
/// along: from the place `from` forward, in the order of the stored points,
/// to the place `to`, round past the last point when `to` is less than
/// `from`. Places as in [`TabAt`]: the whole part the edge of the ring,
/// counted from 0, the fraction how far along it. `from` is never `to`: an
/// edge all the way round has no stretch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Along {
    pub from: f64,
    pub to: f64,
}

impl Feature {
    /// The longest a feature's key may be, in characters.
    pub const MOST_KEY: usize = 255;

    /// The most areas an outline keeps.
    pub const MOST_AREAS: usize = 10_000;

    /// The most points the areas an outline keeps have together, their
    /// holes' too: what `features` writes is thinned to far fewer.
    pub const MOST_AREA_POINTS: usize = 1_000_000;

    /// Checks its numbers, and that what it says fits its kind.
    pub(crate) fn validate(&self) -> Result<(), String> {
        let most = PlacedModel::MOST_LENGTH;
        let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
        let positive = |v: f64| v.is_finite() && v > 0.0 && v <= most;
        if self.key.trim().is_empty() {
            return Err("its key is missing".into());
        }
        if self.key.chars().count() > Self::MOST_KEY {
            return Err(format!(
                "its key is longer than {} characters",
                Self::MOST_KEY
            ));
        }
        if !within(self.floor, 0.0, most) {
            return Err("its floor must be from 0 to 100000 mm above the stock's bottom".into());
        }
        if let Some(top) = self.top {
            if !within(top, 0.0, most) {
                return Err("its top must be from 0 to 100000 mm above the stock's bottom".into());
            }
            if top < self.floor {
                return Err("its top is below its floor".into());
            }
        }
        if let Some(open) = self.open {
            if self.kind != FeatureKind::Area {
                return Err("only an area is open to the side".into());
            }
            if !positive(open) {
                return Err(
                    "how far it runs into the waste must be more than 0 and at most 100000 mm"
                        .into(),
                );
            }
        }
        match (self.kind, &self.hole) {
            (FeatureKind::Hole, None) => return Err("a hole has no diameter".into()),
            (FeatureKind::Hole, Some(hole)) if hole.end != HoleEnd::Point => {
                return Err(
                    "a shape of kind hole ends in a point: a hole right through or with a flat floor is an area"
                        .into(),
                )
            }
            (FeatureKind::Area | FeatureKind::Hole, _) | (_, None) => {}
            (_, Some(_)) => return Err("only an area or a hole has a hole's numbers".into()),
        }
        if let Some(hole) = &self.hole {
            if !positive(hole.diameter) {
                return Err("a hole's diameter must be more than 0 and at most 100000 mm".into());
            }
            let pointed = hole.end == HoleEnd::Point;
            if (hole.angle.is_some() || hole.tip.is_some()) && !pointed {
                return Err("only a hole ending in a point has a point's angle and tip".into());
            }
            if hole
                .angle
                .is_some_and(|a| !(a.is_finite() && a > 0.0 && a < 180.0))
            {
                return Err("the angle of a hole's point must be between 0 and 180 degrees".into());
            }
            if let Some(tip) = hole.tip {
                if !within(tip, 0.0, self.floor) {
                    return Err(
                        "the point of a hole must be from the stock's bottom up to the hole's floor"
                            .into(),
                    );
                }
            }
        }
        if !self.areas.is_empty() && self.kind != FeatureKind::Outline {
            return Err("only the outline keeps the part's areas".into());
        }
        if self.areas.len() > Self::MOST_AREAS {
            return Err(format!("its outline keeps more than {} areas", Self::MOST_AREAS));
        }
        let points: usize = self
            .areas
            .iter()
            .map(|a| a.outer.len() + a.holes.iter().map(Vec::len).sum::<usize>())
            .sum();
        if points > Self::MOST_AREA_POINTS {
            return Err(format!("the areas its outline keeps have more than {} points", Self::MOST_AREA_POINTS));
        }
        for area in &self.areas {
            if area.key.chars().count() > Self::MOST_KEY {
                return Err(format!("an area of the outline has a key longer than {} characters", Self::MOST_KEY));
            }
            if !within(area.floor, 0.0, most) {
                return Err("an area's floor must be from 0 to 100000 mm above the stock's bottom".into());
            }
            if area.top.is_some_and(|top| !within(top, area.floor, most)) {
                return Err("an area's top must be at its floor or above, at most 100000 mm".into());
            }
            let rings = std::iter::once(&area.outer).chain(&area.holes);
            if area.outer.len() < 3
                || rings.flatten().any(|q| !(q[0].is_finite() && q[1].is_finite()))
            {
                return Err("an area of the outline has an outline of less than 3 points, or one that is not numbers".into());
            }
        }
        match (self.kind, &self.edge) {
            (FeatureKind::Edge, None) => return Err("an edge has no width".into()),
            (FeatureKind::Edge, Some(_)) | (_, None) => {}
            (_, Some(_)) => return Err("only an edge has an edge's numbers".into()),
        }
        if let Some(edge) = &self.edge {
            if edge.side == Side::On {
                return Err("an edge is cut away outside the shape or inside it".into());
            }
            // A plain edge: sharp, neither bevelled nor rounded, of no width.
            let plain = edge.width == 0.0 && edge.angle.is_none() && edge.radius.is_none();
            if !plain && !positive(edge.width) {
                return Err("an edge's width must be more than 0 and at most 100000 mm".into());
            }
            // Its top and its foot are its line's, to the thousandth a part's
            // heights are written to.
            if plain && self.top.is_none_or(|top| (top - self.floor).abs() > 1e-3) {
                return Err("a plain edge's top and floor are both the height of its line".into());
            }
            match (edge.angle, edge.radius) {
                _ if plain => {}
                (Some(angle), None) => {
                    if !(angle.is_finite() && angle > 0.0 && angle < 90.0) {
                        return Err(
                            "a bevel's angle must be between 0 and 90 degrees off upright".into(),
                        );
                    }
                }
                (None, Some(radius)) => {
                    if !positive(radius) {
                        return Err(
                            "a rounding's radius must be more than 0 and at most 100000 mm".into(),
                        );
                    }
                }
                _ => return Err(
                    "an edge is a bevel with an angle or a rounding with a radius, one of the two"
                        .into(),
                ),
            }
            if let Some(along) = edge.along {
                if plain {
                    return Err("a plain edge goes all round its ring: it has no stretch".into());
                }
                let place = |v: f64| v.is_finite() && v >= 0.0;
                if !(place(along.from) && place(along.to)) {
                    return Err("the places of an edge's stretch must be numbers, 0 or more".into());
                }
                if along.from == along.to {
                    return Err(
                        "an edge's stretch goes from one place to another: an edge all round has none"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }

    /// As [`Feature::validate`], of a shape whose outer ring is `outer`:
    /// the places of an edge's stretch lie on that ring, before its last
    /// point's edge ends.
    pub(crate) fn validate_on(&self, outer: &Ring) -> Result<(), String> {
        self.validate()?;
        if let Some(along) = self.edge.and_then(|e| e.along) {
            let n = outer.len() as f64;
            if along.from >= n || along.to >= n {
                return Err(format!(
                    "the places of an edge's stretch lie on its outline, of {} points: each must be less than {}",
                    outer.len(),
                    outer.len()
                ));
            }
        }
        Ok(())
    }
}

impl Design {
    /// Page size after scaling, mm.
    pub fn placed_size(&self) -> (f64, f64) {
        (self.width * self.scale, self.height * self.scale)
    }

    /// A point of the drawing as it sits on the stock: mirrored if
    /// asked, then scaled.
    fn placed(&self, p: &Point) -> Point {
        self.placed_of(p, false)
    }

    /// As [`Design::placed`], of a point of a part's shape where `of_part`:
    /// in the project as the material lies after a turn that mirrors the
    /// drawing ([`Design::laid_mirror`]) its points are kept laid already,
    /// and are not mirrored again.
    fn placed_of(&self, p: &Point, of_part: bool) -> Point {
        let mirror = self.mirror && !(of_part && self.laid_mirror);
        [if mirror { self.width - p[0] } else { p[0] } * self.scale, p[1] * self.scale]
    }

    /// Whether shape `id` is a part's.
    fn of_part(&self, id: u32) -> bool {
        self.regions.iter().any(|r| r.id == id && r.feature.is_some())
    }

    /// The filled regions with these ids as they sit on the stock:
    /// mirrored if asked, then scaled. Unknown ids are ignored, and so are
    /// open lines, which have no area: see `placed_lines`.
    pub fn placed_regions(&self, ids: &[u32]) -> Vec<Region> {
        self.regions
            .iter()
            .filter(|r| ids.contains(&r.id) && !r.open)
            .map(|r| {
                let part = r.feature.is_some();
                Region::with_holes(self.placed_ring(&r.outer, part), r.holes.iter().map(|h| self.placed_ring(h, part)).collect())
            })
            .collect()
    }

    /// An area a part's outline keeps, as it sits on the stock, as
    /// [`Design::placed_regions`] places a shape.
    pub fn placed_area(&self, area: &FlatArea) -> FlatArea {
        FlatArea {
            outer: self.placed_ring(&area.outer, true),
            holes: area.holes.iter().map(|h| self.placed_ring(h, true)).collect(),
            ..area.clone()
        }
    }

    fn placed_ring(&self, ring: &Ring, of_part: bool) -> Ring {
        let mut out: Ring = ring.iter().map(|p| self.placed_of(p, of_part)).collect();
        if self.mirror {
            // Mirroring flips the winding; restore it.
            out.reverse();
        }
        out
    }

    /// A ring of the filled shape `id` as it is stored, when it has it:
    /// its outer outline for `ring` 0, its hole `ring` for 1 and on, in the
    /// order the shape keeps its holes.
    fn stored_ring(&self, id: u32, ring: u32) -> Option<&Ring> {
        let region = self.regions.iter().find(|r| r.id == id && !r.open)?;
        let out = match ring {
            0 => &region.outer,
            k => region.holes.get(k as usize - 1)?,
        };
        (out.len() >= 3).then_some(out)
    }

    /// The point at the place `at` on the ring `ring` of the shape `id`
    /// ([`TabAt`]), as it sits on the stock: found on the ring as it
    /// is stored, then placed as [`Design::placed_regions`] places it.
    /// None for an open line, a shape not in the design, a hole it does
    /// not have, or a place past the ring's last edge.
    pub fn placed_point(&self, id: u32, ring: u32, at: f64) -> Option<Point> {
        let ring = self.stored_ring(id, ring)?;
        stored_point(ring, at).map(|q| self.placed_of(&q, self.of_part(id)))
    }

    /// The stretch of the ring `ring` of the shape `id` from the place
    /// `from` forward to the place `to` ([`TabFree`]), as it sits on the
    /// stock: both ends, the ring's points between, and points
    /// between those so that none are more than half a millimetre apart.
    /// The whole ring where `from` is `to`. None as for
    /// [`Design::placed_point`].
    pub fn placed_stretch(&self, id: u32, ring: u32, from: f64, to: f64) -> Option<Vec<Point>> {
        let ring = self.stored_ring(id, ring)?;
        let n = ring.len() as f64;
        stored_point(ring, from)?;
        stored_point(ring, to)?;
        let end = if to > from { to } else { to + n };
        // The places of the ends and of every point of the outline between.
        let mut places = vec![from];
        let mut k = from.floor() + 1.0;
        while k < end - 1e-12 {
            places.push(k);
            k += 1.0;
        }
        places.push(end);
        let part = self.of_part(id);
        let at = |v: f64| self.placed_of(&stored_point(ring, v.rem_euclid(n)).expect("on the outline"), part);
        let mut out = vec![at(from)];
        for w in places.windows(2) {
            let (a, b) = (at(w[0]), at(w[1]));
            let pieces = (crate::geom::distance(a, b) / 0.5).ceil().max(1.0) as usize;
            for i in 1..=pieces {
                let t = i as f64 / pieces as f64;
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        Some(out)
    }

    /// Of a part's edge along part of its rim ([`EdgeShape::along`]), shape
    /// `id`: its stretch as it sits on the stock, from one end to the other,
    /// the ring's points between, found on the ring as it is stored and then
    /// placed. None for any other shape, and for a stretch whose places are
    /// off the ring.
    pub fn placed_along(&self, id: u32) -> Option<Vec<Point>> {
        let region = self.regions.iter().find(|r| r.id == id && !r.open)?;
        let along = region.feature.as_ref()?.edge?.along?;
        let points = stretch_points(&region.outer, along.from, along.to)?;
        Some(points.iter().map(|p| self.placed_of(p, true)).collect())
    }

    /// The open lines with these ids as they sit on the stock, each
    /// from one end to the other.
    pub fn placed_lines(&self, ids: &[u32]) -> Vec<Vec<Point>> {
        self.regions
            .iter()
            .filter(|r| ids.contains(&r.id) && r.open)
            .map(|r| r.outer.iter().map(|p| self.placed(p)).collect())
            .collect()
    }
}

/// The point at the place `at` on a closed ring as it is stored: edge
/// `at.floor()`, that far along it. None past the last edge.
fn stored_point(ring: &Ring, at: f64) -> Option<Point> {
    let n = ring.len();
    if n < 2 || !(at.is_finite() && at >= 0.0 && at < n as f64) {
        return None;
    }
    let i = (at.floor() as usize).min(n - 1);
    let t = at - i as f64;
    let (a, b) = (ring[i], ring[(i + 1) % n]);
    Some([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
}

/// The stretch of a closed ring from the place `from` forward to the place
/// `to`, round past the last point where `to` is less ([`Along`]): both ends
/// and the ring's points between, none twice. None where a place is off the
/// ring, or the two are one.
pub fn stretch_points(ring: &Ring, from: f64, to: f64) -> Option<Vec<Point>> {
    let n = ring.len() as f64;
    let first = stored_point(ring, from)?;
    let last = stored_point(ring, to)?;
    if from == to {
        return None;
    }
    let end = if to > from { to } else { to + n };
    let mut out = vec![first];
    let mut k = from.floor() + 1.0;
    while k < end - 1e-12 {
        out.push(ring[(k as usize) % ring.len()]);
        k += 1.0;
    }
    if out.last().is_none_or(|p| crate::geom::distance(*p, last) > 1e-12) {
        out.push(last);
    }
    // A place on a point of the ring: that point once.
    out.dedup_by(|a, b| crate::geom::distance(*a, *b) <= 1e-12);
    (out.len() >= 2).then_some(out)
}

impl DesignRegion {
    pub fn to_region(&self) -> Region {
        Region::with_holes(self.outer.clone(), self.holes.clone())
    }
}

/// One thing to cut: an inlay (a pocket in the stock and its matching plug or
/// insert), or a plain operation on the stock.
///
/// In the file, `from_model` is written inside the `task`, as `fromModel`
/// beside the task's own numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "StepFile", into = "StepFile")]
pub struct Step {
    pub id: String,
    pub name: String,
    /// The colour of the inlay piece's material in the app's pictures, as
    /// `#rrggbb`.
    pub color: Option<String>,
    /// For an inlay: the material of its plug or insert piece, which chooses the
    /// cutting settings its board is cut with. Any other step cuts the
    /// stock, in the stock's material ([`Project::cut_material`]).
    pub material: Material,
    /// The design regions this inlay covers.
    pub region_ids: Vec<u32>,
    /// Clearances and tabs for this inlay's files. Without them the
    /// project's are used.
    pub setup: Option<Setup>,
    /// The flat end mill that cuts a plug out of its board. Without one, the
    /// largest of the inlay's end mills that reaches through the board does.
    pub cut_out_tool_id: Option<String>,
    /// By tool id: the toolpath profile whose cutting row the tool runs in
    /// this step. A tool without an entry runs its plain row. Cutting a plug
    /// out of its board is a full-width slot and always runs the plain row.
    pub row_profiles: BTreeMap<String, String>,
    /// By tool id: the numbers of the tool's cutting row that this step
    /// changes. A number without an entry is the row's own. Cutting a plug
    /// out of its board runs the plain row as it is.
    pub cut_overrides: BTreeMap<String, CutOverride>,
    /// Left out of the stock's files and of taking the stock through the
    /// list, while it keeps its place and its settings in it. An inlay's
    /// plug or inserts are not made either. See [`Project::is_suppressed`].
    pub suppressed: bool,
    pub task: Task,
    /// A pocket, contour, chamfer or drilling tied to the model: it cuts
    /// each of its shapes, a model's, from the top to the floor the model
    /// gives it, or to a depth typed for the shape ([`FromModel::depths`]),
    /// and the depths typed into its task are kept and not used. Missing
    /// for a step that cuts to its own numbers. Finishing to the model
    /// always has it ([`crate::finish_step`]).
    pub from_model: Option<FromModel>,
}

/// A step as it is written in the file.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StepFile {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default = "hardwood")]
    material: Material,
    region_ids: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    setup: Option<Setup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cut_out_tool_id: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    row_profiles: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    cut_overrides: BTreeMap<String, CutOverride>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    suppressed: bool,
    task: TaskFile,
}

/// A step's task as it is written in the file: its numbers, and beside
/// them whether it takes its heights from the model.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskFile {
    #[serde(flatten)]
    task: Task,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from_model: Option<FromModel>,
}

impl From<StepFile> for Step {
    fn from(file: StepFile) -> Self {
        Step {
            id: file.id,
            name: file.name,
            color: file.color,
            material: file.material,
            region_ids: file.region_ids,
            setup: file.setup,
            cut_out_tool_id: file.cut_out_tool_id,
            row_profiles: file.row_profiles,
            cut_overrides: file.cut_overrides,
            suppressed: file.suppressed,
            from_model: match &file.task.task {
                Task::Finish(_) => Some(crate::finish_step::Finish::tie(file.task.from_model)),
                _ => file.task.from_model,
            },
            task: file.task.task,
        }
    }
}

impl From<Step> for StepFile {
    fn from(step: Step) -> Self {
        StepFile {
            id: step.id,
            name: step.name,
            color: step.color,
            material: step.material,
            region_ids: step.region_ids,
            setup: step.setup,
            cut_out_tool_id: step.cut_out_tool_id,
            row_profiles: step.row_profiles,
            cut_overrides: step.cut_overrides,
            suppressed: step.suppressed,
            task: TaskFile {
                task: step.task,
                from_model: step.from_model,
            },
        }
    }
}

/// How a step takes its heights from the model: see [`Step::from_model`].
/// Every field has a usual value, and is left out of the file while it has
/// it, so that a step newly tied to the model is written `"fromModel": {}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FromModel {
    /// Material left above each floor, mm. A cut right through the stock goes
    /// through all the same. Until version 19, which keeps the ends typed in
    /// its place: reading an older file turns it into them. It stays, and
    /// is honoured as it was, only in a pocket on an outline that keeps areas
    /// without keys, whose ends cannot be kept by level.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub leave: f64,
    /// Of a pocket on a part's outline: how wide a ring of the waste round
    /// the outline it clears as well, mm, down to the part's lowest area
    /// open to the waste, so that the tool runs out past the part's open
    /// edges. Where only some levels are cleared ([`FromModel::levels`]),
    /// only beside those of them open to the waste, down to the lowest of
    /// them, and none where none is. 0 keeps the tool within the outline.
    /// Of a pocket on an area
    /// written open by an older app: 0 keeps the tool within the part, any
    /// other lets it run as far as the area was written.
    #[serde(default = "FromModel::default_margin", skip_serializing_if = "FromModel::is_default_margin")]
    pub margin: f64,
    /// Of a pocket on a part's outline: the levels it clears, by the
    /// outline's shape id, each the [`FlatArea::key`] of an area the outline
    /// keeps. An outline without an entry has all its levels cleared, as a
    /// pocket on it did before levels were picked. An entry without keys is
    /// none: it is dropped as the file is read, and never written. A key no
    /// area of the outline has is a level lost, as a shape is, and cuts
    /// nothing. Entries for shapes the step does not hold mean nothing.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "FromModel::levels_named"
    )]
    pub levels: BTreeMap<u32, Vec<String>>,
    /// Of a pocket on a part's outline: where a level's cut starts and ends,
    /// as typed, in place of where the part has it: by the outline's shape
    /// id, by the level's [`FlatArea::key`]. It says nothing of which levels
    /// are cleared, which `levels` does. A level's end is held to what
    /// `depths` is, and its start to what `starts` is. An entry that says
    /// neither is none: it is dropped as the file is read. Entries for
    /// shapes and levels the step does not clear mean nothing. Since version
    /// 19.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "FromModel::ends_named"
    )]
    pub level_cuts: BTreeMap<u32, BTreeMap<String, LevelEnds>>,
    /// Of a pocket, a contour or a drilling: by shape id, the start typed for
    /// the shape, mm below the stock's top, where its cut starts whatever
    /// lies above it, in place of where the part has its material begin. 0 or
    /// more, and above the stock's bottom: a build refuses it there. Not for
    /// a pocket on a part's outline, whose levels each have their own
    /// (`level_cuts`), or a chamfer. Entries for shapes the step does not
    /// hold mean nothing. Since version 19.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub starts: BTreeMap<u32, f64>,
    /// Of a pocket, a contour or a drilling: by shape id, the depth typed for
    /// the shape, mm below the stock's top, where its cut ends in place of
    /// where the part has it end: of a hole that ends in a point, where the
    /// point ends, the hole's tip, as its row says it; of any other hole,
    /// where its full width ends. Where the cut starts stays the part's, unless
    /// `starts` says otherwise, and nothing is left above a floor typed. At or past the stock's thickness
    /// the cut goes right through, to the depth typed, at most
    /// [`FromModel::MOST_PAST`] past the bottom. Not for a pocket on a part's
    /// outline, whose levels are each cleared to their own floor, or a
    /// chamfer: a build refuses it there. Entries for shapes the step does
    /// not hold mean nothing. Since version 14; a drilling's since 15.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub depths: BTreeMap<u32, f64>,
    /// Of a chamfer: by shape id, the width typed for an edge's bevel, mm
    /// seen from above, in place of the part's. Its angle and its top stay
    /// the part's: wider, it goes deeper. Not for an edge rounded, which is
    /// as wide as its bit's radius: a build refuses it there, and any for
    /// another step. Entries for shapes the step does not hold mean nothing.
    /// Since version 15.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub widths: BTreeMap<u32, f64>,
    /// What each shape was cut as when the step was last generated, by the
    /// shape's id: where its cut started and where it ended, mm below the
    /// surface, the stock's thickness for a cut right through. Entries for
    /// shapes the step no longer has are kept, and mean nothing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub built: BTreeMap<u32, [f64; 2]>,
    /// As `built`, of each level a pocket on a part's outline cleared: by the
    /// outline's shape id, by the level's key. Since version 19.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub built_levels: BTreeMap<u32, BTreeMap<String, [f64; 2]>>,
    /// How thick the stock was when `built` was last written, mm: a cut
    /// right through is kept as that thickness, which tells it from a blind
    /// cut that ended there once the stock's thickness has changed. Missing
    /// where `built` was written before it was kept, and then taken as the
    /// stock's thickness now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_stock: Option<f64>,
    /// Of a pocket on a part's outline: present, also as `{}`, where it
    /// clears down to the part, level by level, in place of its flat levels
    /// alone. `leave`, `levels`, `levelCuts`, `starts` and `depths` are kept
    /// and not used while it is there; `margin` is. Not for a contour, a chamfer or a drilling.
    /// Since version 18. Finishing to the model always has it, with none of
    /// its numbers, and uses no `margin` ([`crate::finish_step`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_model: Option<ToModel>,
}

/// Where a level's cut starts and ends, as typed, each where it is, mm below
/// the stock's top: see [`FromModel::level_cuts`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelEnds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
}

impl LevelEnds {
    /// Neither is typed.
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.depth.is_none()
    }
}

/// How a pocket clears down to the part: see [`FromModel::to_model`]. Depths
/// are mm below the stock's surface.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToModel {
    /// Material left on the part, sideways and above, mm, 0 to 10.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub allowance: f64,
    /// Where the levels begin: the material above it is taken to be gone.
    /// 0 or more.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start: f64,
    /// The greatest depth: no level lies below it, though the part does.
    /// None: as deep as the part goes. More than `start`, at most 100000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deepest: Option<f64>,
}

impl ToModel {
    /// The most material that may be left on the part, mm.
    pub const MOST_ALLOWANCE: f64 = 10.0;

    pub(crate) fn validate(&self) -> Result<(), String> {
        let most = PlacedModel::MOST_LENGTH;
        if !(self.allowance.is_finite() && (0.0..=Self::MOST_ALLOWANCE).contains(&self.allowance)) {
            return Err("the material left on the part must be from 0 to 10 mm".into());
        }
        if !(self.start.is_finite() && (0.0..=most).contains(&self.start)) {
            return Err("where clearing down to the part starts must be from 0 to 100000 mm".into());
        }
        if let Some(deepest) = self.deepest {
            if !(deepest.is_finite() && deepest > self.start && deepest <= most) {
                return Err(
                    "the deepest clearing down to the part goes must be below where it starts, at most 100000 mm"
                        .into(),
                );
            }
        }
        Ok(())
    }
}

impl FromModel {
    /// The step as it is to be cut: what it was last generated as left out,
    /// which changes nothing it cuts. What a step is kept by, wherever what
    /// is worked out of it is kept, so that a Generate that writes `built`
    /// does not make everything after it be worked out again. `to_model`
    /// changes what is cut, and is kept in it.
    pub fn as_cut(&self) -> FromModel {
        FromModel {
            built: BTreeMap::new(),
            built_levels: BTreeMap::new(),
            built_stock: None,
            ..self.clone()
        }
    }
}

impl Default for FromModel {
    fn default() -> Self {
        FromModel {
            leave: 0.0,
            margin: Self::MARGIN,
            levels: BTreeMap::new(),
            level_cuts: BTreeMap::new(),
            starts: BTreeMap::new(),
            depths: BTreeMap::new(),
            widths: BTreeMap::new(),
            built: BTreeMap::new(),
            built_levels: BTreeMap::new(),
            built_stock: None,
            to_model: None,
        }
    }
}

impl FromModel {
    /// The most material that may be left above the floors, mm.
    pub const MOST_LEAVE: f64 = 10.0;

    /// The usual margin, mm: what the app carried a part's open areas into
    /// the waste by at the least before the margin was the step's.
    pub const MARGIN: f64 = 6.0;

    /// The widest margin, mm: [`crate::model::MOST_MARGIN`].
    pub const MOST_MARGIN: f64 = crate::model::MOST_MARGIN;

    /// How far past the stock's bottom a depth typed may go, mm: as far as
    /// a cut right through may ([`Setup::HIGHEST`]).
    pub const MOST_PAST: f64 = Setup::HIGHEST.through_cut;

    /// The depth typed for shape `shape`, where one is, to the thousandth of
    /// a mm the G-code gives it: see [`FromModel::depths`]. Judged so,
    /// whether it goes through, how far past the bottom and the file agree.
    pub fn depth_of(&self, shape: u32) -> Option<f64> {
        self.depths.get(&shape).map(|&depth| Self::to_thousandths(depth))
    }

    /// The start typed for shape `shape`, where one is, to the thousandth of
    /// a mm: see [`FromModel::starts`].
    pub fn start_of(&self, shape: u32) -> Option<f64> {
        self.starts.get(&shape).map(|&start| Self::to_thousandths(start))
    }

    /// Where level `key` of the outline `shape` is typed to start and to
    /// end, each where it is, to the thousandth of a mm: see
    /// [`FromModel::level_cuts`]. Neither while the step clears down to the
    /// part ([`FromModel::to_model`]), and none for an area without a key.
    pub fn level_ends(&self, shape: u32, key: &str) -> LevelEnds {
        if self.to_model.is_some() || key.is_empty() {
            return LevelEnds::default();
        }
        let typed = self.level_cuts.get(&shape).and_then(|levels| levels.get(key)).copied().unwrap_or_default();
        LevelEnds {
            start: typed.start.map(Self::to_thousandths),
            depth: typed.depth.map(Self::to_thousandths),
        }
    }

    /// The bevel's width typed for shape `shape`, where one is, to the
    /// thousandth of a mm: see [`FromModel::widths`].
    pub fn width_of(&self, shape: u32) -> Option<f64> {
        self.widths.get(&shape).map(|&width| Self::to_thousandths(width))
    }

    /// A depth to the thousandth of a mm, as the G-code writes it; the page
    /// rounds a depth or a width typed the same way.
    pub fn to_thousandths(depth: f64) -> f64 {
        (depth * 1000.0).round() / 1000.0
    }

    /// The deepest a depth may be typed in stock `thickness` mm thick, to
    /// the thousandth: a depth typed is refused only past it.
    pub fn deepest_typed(thickness: f64) -> f64 {
        Self::to_thousandths(thickness + Self::MOST_PAST)
    }

    fn default_margin() -> f64 {
        Self::MARGIN
    }

    fn is_default_margin(margin: &f64) -> bool {
        *margin == Self::MARGIN
    }

    /// The levels as the file names them, an entry without keys left out:
    /// it would say neither that all levels are cleared nor which.
    fn levels_named<'de, D>(reader: D) -> Result<BTreeMap<u32, Vec<String>>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut levels = BTreeMap::<u32, Vec<String>>::deserialize(reader)?;
        levels.retain(|_, keys| !keys.is_empty());
        Ok(levels)
    }

    /// The levels' typed starts and ends as the file names them, the entries
    /// that say neither left out: they would say that something is typed.
    fn ends_named<'de, D>(reader: D) -> Result<BTreeMap<u32, BTreeMap<String, LevelEnds>>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut cuts = BTreeMap::<u32, BTreeMap<String, LevelEnds>>::deserialize(reader)?;
        for levels in cuts.values_mut() {
            levels.retain(|_, ends| !ends.is_empty());
        }
        cuts.retain(|_, levels| !levels.is_empty());
        Ok(cuts)
    }

    /// Holds the levels named on shape `shape` to as many as an outline may
    /// keep, each with a key that is one. `what` is what is said of them:
    /// "picked".
    fn keys_fine<'a>(shape: u32, what: &str, keys: impl ExactSizeIterator<Item = &'a String>) -> Result<(), String> {
        if keys.len() > Feature::MOST_AREAS {
            return Err(format!("more than {} levels are {what} on shape {shape}", Feature::MOST_AREAS));
        }
        let mut keys = keys;
        if keys.any(|key| key.trim().is_empty() || key.chars().count() > Feature::MOST_KEY) {
            return Err(format!(
                "a level {what} on shape {shape} has a key that is missing or longer than {} characters",
                Feature::MOST_KEY
            ));
        }
        Ok(())
    }

    /// The levels picked on the outline `shape`, or None where all of them
    /// are cleared: see [`FromModel::levels`]. None too while the step
    /// clears down to the part ([`FromModel::to_model`]), which keeps its
    /// levels and does not use them.
    pub fn levels_of(&self, shape: u32) -> Option<&[String]> {
        if self.to_model.is_some() {
            return None;
        }
        self.levels.get(&shape).map(Vec::as_slice).filter(|keys| !keys.is_empty())
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if !(self.leave.is_finite() && (0.0..=Self::MOST_LEAVE).contains(&self.leave)) {
            return Err("the material left above the floors must be from 0 to 10 mm".into());
        }
        if !(self.margin.is_finite() && (0.0..=Self::MOST_MARGIN).contains(&self.margin)) {
            return Err(format!(
                "clear round the part must be from 0 to {} mm",
                Self::MOST_MARGIN
            ));
        }
        for (shape, keys) in &self.levels {
            Self::keys_fine(*shape, "picked", keys.iter())?;
        }
        let most = PlacedModel::MOST_LENGTH;
        // Held to the stock's thickness by the build alone, so that a file
        // whose stock was made thinner since still opens.
        for (shape, depth) in &self.depths {
            if !(depth.is_finite() && *depth > 0.0 && *depth <= most) {
                return Err(format!(
                    "the depth typed for shape {shape} must be more than 0 mm, at most 100000 mm"
                ));
            }
        }
        for (shape, start) in &self.starts {
            if !(start.is_finite() && (0.0..=most).contains(start)) {
                return Err(format!("the start typed for shape {shape} must be from 0 to 100000 mm"));
            }
        }
        for (shape, levels) in &self.level_cuts {
            Self::keys_fine(*shape, "typed", levels.keys())?;
            for ends in levels.values() {
                if ends.is_empty() {
                    return Err(format!("a level typed on shape {shape} has neither a start nor a depth"));
                }
                if ends.start.is_some_and(|start| !(start.is_finite() && (0.0..=most).contains(&start))) {
                    return Err(format!("the start typed for a level of shape {shape} must be from 0 to 100000 mm"));
                }
                if ends.depth.is_some_and(|depth| !(depth.is_finite() && depth > 0.0 && depth <= most)) {
                    return Err(format!(
                        "the depth typed for a level of shape {shape} must be more than 0 mm, at most 100000 mm"
                    ));
                }
            }
        }
        for (shape, width) in &self.widths {
            if !(width.is_finite() && *width > 0.0 && *width <= most) {
                return Err(format!(
                    "the width typed for shape {shape} must be more than 0 mm, at most 100000 mm"
                ));
            }
        }
        if self.built_stock.is_some_and(|t| !(t.is_finite() && t > 0.0)) {
            return Err("the stock's thickness when last generated must be greater than 0".into());
        }
        let cut = |[start, end]: &[f64; 2]| start.is_finite() && end.is_finite() && 0.0 <= *start && start < end && *end <= most;
        for (shape, built) in &self.built {
            if !cut(built) {
                return Err(format!(
                    "what shape {shape} was cut as when last generated must start at 0 mm or deeper and end deeper than it starts, at most 100000 mm"
                ));
            }
        }
        for (shape, levels) in &self.built_levels {
            Self::keys_fine(*shape, "kept", levels.keys())?;
            if !levels.values().all(cut) {
                return Err(format!(
                    "what a level of shape {shape} was cut as when last generated must start at 0 mm or deeper and end deeper than it starts, at most 100000 mm"
                ));
            }
        }
        if let Some(to_model) = &self.to_model {
            to_model.validate()?;
        }
        Ok(())
    }
}

/// The numbers of a cutting row that one step runs a tool with in place of
/// the row's own. `None` leaves the row's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CutOverride {
    /// Spindle speed, rev/min.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<u32>,
    /// Feed rate while cutting sideways, mm/min.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<f64>,
    /// Feed rate while cutting straight down, mm/min.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plunge: Option<f64>,
    /// Sideways distance between passes, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepover: Option<f64>,
    /// Depth per pass, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepdown: Option<f64>,
}

impl CutOverride {
    pub fn is_empty(&self) -> bool {
        *self == CutOverride::default()
    }

    /// The row with this step's numbers in place of its own.
    pub fn apply(&self, row: &CuttingSettings) -> CuttingSettings {
        let mut out = row.clone();
        if let Some(rpm) = self.rpm {
            out.rpm = rpm;
        }
        if let Some(feed) = self.feed {
            out.feed = feed;
        }
        if let Some(plunge) = self.plunge {
            out.plunge = plunge;
        }
        if let Some(stepover) = self.stepover {
            out.stepover = stepover;
            out.stepover_unit = StepoverUnit::Mm;
        }
        if let Some(stepdown) = self.stepdown {
            out.stepdown = stepdown;
        }
        out
    }

    fn validate(&self) -> Result<(), String> {
        let positive = |v: Option<f64>| v.is_none_or(|v| v.is_finite() && v > 0.0);
        if self.rpm == Some(0) {
            return Err("a changed spindle speed must be greater than 0".into());
        }
        if !positive(self.feed) || !positive(self.plunge) {
            return Err("a changed feed or plunge must be greater than 0".into());
        }
        if !positive(self.stepover) || !positive(self.stepdown) {
            return Err("a changed stepover or stepdown must be greater than 0".into());
        }
        Ok(())
    }
}

impl Step {
    /// Ids of every tool this inlay refers to.
    pub fn tool_ids(&self) -> Vec<&str> {
        let mut ids = self.task.tool_ids();
        if let Some(id) = &self.cut_out_tool_id {
            if !ids.contains(&id.as_str()) {
                ids.push(id);
            }
        }
        ids
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Task {
    #[serde(rename_all = "camelCase")]
    Vcarve {
        /// How deep the plug sits in the pocket, mm.
        engagement_depth: f64,
        /// Space left under the plug for glue, mm.
        glue_gap: f64,
        /// Space between the pocket surface and the plug's backer, mm.
        saw_gap: f64,
        /// How deep the surface the pocket is cut into lies, as the floor of
        /// an earlier pocket or facing: the material above it, over the plug's
        /// blank, is gone already. 0 for the stock's surface. The plug is
        /// cut as it would be at the surface.
        #[serde(default, skip_serializing_if = "is_zero")]
        start_depth: f64,
        /// Flat end mills that clear the flat floor, in the order they are
        /// used. Each cuts only what those before it left.
        #[serde(default)]
        clearing_tool_ids: Vec<String>,
        #[serde(default)]
        vbit_tool_id: Option<String>,
        /// Width of blank left around the shapes on the plug, mm. The plug
        /// blank is the shapes' bounding box grown by this on every side.
        #[serde(default = "default_plug_margin")]
        plug_margin: f64,
        /// Thickness of the plug blank, mm.
        #[serde(default = "default_plug_thickness")]
        plug_thickness: f64,
        /// Cut the finished plug out of a larger board, as one piece.
        #[serde(default)]
        cut_out: bool,
        /// When cutting the plug out, hold it to the board with tabs.
        #[serde(default)]
        tabs: bool,
        /// Cut back the tips of the plug's narrow ridges and corner edges by
        /// the glue gap, so that they cannot hold the plug up.
        #[serde(default = "yes")]
        relief: bool,
        /// Finer points that are seldom changed.
        #[serde(flatten)]
        tuning: VcarveTuning,
    },
    #[serde(rename_all = "camelCase")]
    Flat {
        pocket_depth: f64,
        /// How deep the surface the pocket is cut into lies, as the floor of
        /// an earlier pocket or facing: the material above it, over the insert
        /// or the plug's blank, is gone already. 0 for the stock's surface.
        #[serde(default, skip_serializing_if = "is_zero")]
        start_depth: f64,
        /// Total gap between insert and pocket wall, split between the two, mm.
        allowance: f64,
        /// Hold whatever is cut out of the insert board to it with tabs.
        #[serde(default)]
        tabs: bool,
        /// How the insert is made: loose pieces, or one plug on a backer.
        #[serde(default)]
        insert_style: InsertStyle,
        /// Backer plugs: space between the stock's surface and the
        /// backer, for sawing it off, mm.
        #[serde(default = "default_saw_gap")]
        saw_gap: f64,
        /// Backer plugs: cut the finished plug out of a larger board, as one
        /// piece. Loose inserts are always cut out.
        #[serde(default)]
        cut_out: bool,
        /// Flat end mills that cut the pocket, in the order they are used.
        /// Each cuts only what those before it left. The smallest sets the
        /// corner radius, and the smallest whose cutting edges reach through
        /// the insert board cuts loose inserts out, with the smaller ones
        /// cutting the end that goes into the pocket. Files written when an
        /// inlay had one tool give it as `toolId`.
        #[serde(default, alias = "toolId", deserialize_with = "one_or_many_tool_ids")]
        clearing_tool_ids: Vec<String>,
        /// Thickness of the board the insert is cut from, mm. The insert is
        /// cut right through it.
        #[serde(default = "default_insert_thickness")]
        insert_thickness: f64,
        /// Width of board left around the shapes on the insert board, mm.
        #[serde(default = "default_plug_margin")]
        insert_margin: f64,
        /// How the tabs are set: worked out along each outline, or only
        /// where they are put by hand. Only with `tabs`.
        #[serde(default, skip_serializing_if = "TabsBy::is_spacing")]
        tabs_by: TabsBy,
        /// Tabs put where they are wanted on the shapes' outlines: the only
        /// tabs, with `tabs` and `tabs_by` hand. Kept, and not used, while
        /// they are worked out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tabs_at: Vec<TabAt>,
        /// Stretches of the shapes' outlines kept free of worked-out tabs,
        /// with `tabs` and `tabs_by` spacing. Kept, and not used, while the
        /// tabs are put by hand.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tabs_free: Vec<TabFree>,
    },
    /// A plain operation: the shapes cleared to a flat floor.
    #[serde(rename_all = "camelCase")]
    Pocket {
        depth: f64,
        /// How deep the clearing starts: the material above it, over the shapes,
        /// is gone already. 0 to start at the surface.
        #[serde(default, skip_serializing_if = "is_zero")]
        start_depth: f64,
        /// The shape of the tool's path. Rings by default.
        #[serde(default)]
        pattern: Pattern,
        /// Which way side-to-side passes run, in each shape. Along its longer
        /// side by default. Rings take no direction.
        #[serde(default, skip_serializing_if = "PassDirection::is_longer")]
        direction: PassDirection,
        /// Flat end mills, in the order they are used. Each cuts only what
        /// those before it left.
        #[serde(default)]
        clearing_tool_ids: Vec<String>,
        /// Clears only what the stock still holds over its shapes, down to
        /// its depth, when the list gets to it: where an earlier step cut
        /// down to the floor already, the tools do not go. On the page,
        /// "Only what is left". An app that does not know it clears the
        /// whole pocket, which takes the same material.
        #[serde(default, skip_serializing_if = "is_false")]
        rest: bool,
    },
    /// A plain operation: an area milled flat. Without shapes the area is
    /// the whole stock; with shapes, the rectangle around them grown by
    /// `margin`.
    #[serde(rename_all = "camelCase")]
    Facing {
        /// Material standing above the stock's surface that is milled away
        /// first, such as the backer of a glued-in plug, mm.
        #[serde(default)]
        above: f64,
        /// Take that height from the list instead: how far the plugs and
        /// inserts glued in before this facing, where it cuts, stand above
        /// the surface by their inlays' numbers. `above` is then not used.
        #[serde(default, skip_serializing_if = "is_false")]
        above_auto: bool,
        /// How far below the stock's surface the area ends up, mm. Less
        /// than 0 ends it that far above the surface, in the material that
        /// stands there, and leaves the rest of it proud.
        #[serde(default)]
        depth: f64,
        /// How deep the first pass starts, where the material above, over the
        /// area, is gone already: for a facing in the floor of another. 0
        /// starts at the surface, or above it on the material that stands there.
        /// Not with material above the surface.
        #[serde(default, skip_serializing_if = "is_zero")]
        start_depth: f64,
        /// How far beyond the rectangle around the chosen shapes the area reaches, mm.
        #[serde(default)]
        margin: f64,
        /// Take the margin from the inlays instead: the widest plug margin
        /// of the inlays the facing's shapes belong to, so that the area is
        /// their blank whatever that is changed to. `margin` is used while
        /// its shapes belong to no such inlay.
        #[serde(default, skip_serializing_if = "is_false")]
        margin_auto: bool,
        /// The shape of the tool's path. Side to side by default.
        #[serde(default = "Pattern::raster")]
        pattern: Pattern,
        /// Which way side-to-side passes run. Along the longer side by
        /// default. Rings take no direction.
        #[serde(default, skip_serializing_if = "PassDirection::is_longer")]
        direction: PassDirection,
        /// Where the tool stops at the edge of the area: inside it, its
        /// centre on the edge, or its centre past it by `stop_past`. On the
        /// edge by default, as before there was a choice.
        #[serde(default, skip_serializing_if = "FacingStop::is_edge")]
        stop: FacingStop,
        /// How far past the edge of the area the tool's centre goes, mm,
        /// when it stops past it. Not used otherwise.
        #[serde(default, skip_serializing_if = "is_zero")]
        stop_past: f64,
        #[serde(default)]
        tool_id: Option<String>,
    },
    /// A plain operation: a cut along the outlines of the shapes.
    #[serde(rename_all = "camelCase")]
    Contour {
        #[serde(default)]
        side: Side,
        /// How deep the cut goes. Without a depth it goes right through the
        /// stock.
        #[serde(default)]
        depth: Option<f64>,
        /// How deep the cut starts: the material above it, where the tool runs,
        /// is gone already, as in a pocket. 0 to start at the surface.
        #[serde(default, skip_serializing_if = "is_zero")]
        start_depth: f64,
        /// Leave tabs across the cut.
        #[serde(default)]
        tabs: bool,
        #[serde(default)]
        tool_id: Option<String>,
        /// How the tabs are set: worked out along each outline, or only
        /// where they are put by hand. Only with `tabs`.
        #[serde(default, skip_serializing_if = "TabsBy::is_spacing")]
        tabs_by: TabsBy,
        /// Tabs put where they are wanted on the shapes' outlines: the only
        /// tabs, with `tabs` and `tabs_by` hand. Kept, and not used, while
        /// they are worked out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tabs_at: Vec<TabAt>,
        /// Stretches of the shapes' outlines kept free of worked-out tabs,
        /// with `tabs` and `tabs_by` spacing. Kept, and not used, while the
        /// tabs are put by hand.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tabs_free: Vec<TabFree>,
    },
    /// A plain operation: the top edge along the outlines of the shapes is
    /// bevelled with a V-bit, or rounded over with a corner-rounding bit.
    #[serde(rename_all = "camelCase")]
    Chamfer {
        /// Where the material has been cut away: outside the shapes or inside.
        #[serde(default)]
        side: Side,
        /// Width of the bevel, seen from above, mm. A corner-rounding bit
        /// cuts its own radius, whatever this says.
        width: f64,
        /// How deep the edge lies below the surface, as on the floor of a
        /// pocket: the material above it, beside the edge, is gone already. 0
        /// for the top edge of the stock.
        #[serde(default, skip_serializing_if = "is_zero")]
        start_depth: f64,
        /// How far beyond its tip flat a V-bit's axis is kept from the edge,
        /// mm. The tip, which hardly cuts, then runs in the air beside the
        /// edge instead of rubbing along the wall under the chamfer. Not
        /// used with a corner-rounding bit.
        #[serde(
            default = "default_tip_clearance",
            skip_serializing_if = "is_default_tip_clearance"
        )]
        tip_clearance: f64,
        /// The V-bit or corner-rounding bit. Files written when a chamfer
        /// took a V-bit only give it as `vbitToolId`.
        #[serde(default, alias = "vbitToolId")]
        tool_id: Option<String>,
    },
    /// A plain operation: a hole drilled at the centre of each shape, as
    /// wide as the drill.
    #[serde(rename_all = "camelCase")]
    Drill {
        /// How deep the drill's point goes. Without a depth it goes right
        /// through the stock, far enough for the hole to be full width at
        /// the bottom.
        #[serde(default)]
        depth: Option<f64>,
        /// What `depth` is the depth of: the drill's point, or the hole at
        /// its full width, with the point going on below. Nothing to a
        /// hole right through, or to an end mill, which has no point.
        #[serde(default, skip_serializing_if = "DrillDepth::is_point")]
        depth_of: DrillDepth,
        /// How deep the holes start: the material above, over each hole, is
        /// gone already, as on the floor of a pocket. 0 to start at the
        /// surface.
        #[serde(default, skip_serializing_if = "is_zero")]
        start_depth: f64,
        /// How long the tool waits out of the hole after each lift between
        /// two pecks, whole seconds: for chips to fall off it, or for
        /// lubricant to run back in. 0 for no wait.
        #[serde(default, skip_serializing_if = "is_zero_seconds")]
        pause: u32,
        /// The drill, or a flat end mill plunged straight down for a hole
        /// with a flat floor.
        #[serde(default)]
        tool_id: Option<String>,
    },
    /// A plain operation: a screw thread milled in a hole already there at
    /// the centre of each shape, with a thread mill going round the wall one
    /// pitch to a turn (`docs/design/thread-milling-plan.md`). Lengths in mm.
    #[serde(rename_all = "camelCase")]
    Thread {
        /// The thread's outer (major) diameter, from a table or typed.
        #[serde(default = "default_thread_diameter")]
        diameter: f64,
        /// The thread's pitch.
        #[serde(default = "default_thread_pitch")]
        pitch: f64,
        /// Which way the screw turns in.
        #[serde(default)]
        hand: Hand,
        /// How deep below the start the tool's end goes. Without a depth the
        /// thread runs the whole thickness of the stock.
        #[serde(default)]
        depth: Option<f64>,
        /// How deep the holes start: the material above, over each hole, is
        /// gone already. 0 to start at the surface.
        #[serde(default)]
        start_depth: f64,
        /// How wide the hole that is there was drilled. Without one, the
        /// usual drill of the thread: its table's, or D − P for a thread
        /// typed by hand.
        #[serde(default)]
        hole: Option<f64>,
        /// The holes were made outside the app: the stock is not asked
        /// whether they are there.
        #[serde(default)]
        holes_there: bool,
        /// Passes in the radius. Without a number, the cutting row's, else 2.
        #[serde(default)]
        passes: Option<u32>,
        /// The last pass run again at the same width.
        #[serde(default = "yes")]
        spring: bool,
        /// Added to the thread's diameter, to tune the fit: the last pass
        /// goes out by half of it.
        #[serde(default)]
        looser: f64,
        /// The thread mill.
        #[serde(default)]
        tool_id: Option<String>,
    },
    /// A step done by hand, with no file: the plug or the inserts of an
    /// inlay glued into its pocket. From here on the stock has their material
    /// on it, for the steps after it in the list.
    #[serde(rename_all = "camelCase")]
    Glue {
        /// The id of the step whose plug or inserts are glued in.
        inlay_id: String,
    },
    /// A step done by hand, with no file: the backer of a glued-in plug
    /// sawn off, which leaves the plug standing a little above the stock
    /// and nothing of its blank around it.
    #[serde(rename_all = "camelCase")]
    Saw {
        /// The id of the step whose plug is sawn off.
        inlay_id: String,
        /// How far above the stock's surface the saw leaves the plug
        /// standing, mm.
        leave: f64,
    },
    /// A step done by hand, with no file: the material turned over, about X
    /// or Y. The steps after it are cut from the side then up, as the
    /// material lies ([`crate::turn`]).
    Turn(crate::turn::Turn),
    /// A plain operation: locating holes, to find the origin again after a
    /// turn, at the centre of each shape ([`crate::locate`]).
    Locate(crate::locate::Locate),
    /// A plain operation: a part's slopes and curves gone over with a ball
    /// end mill, down to the part ([`crate::finish_step`]).
    Finish(crate::finish_step::Finish),
    /// A part's outline turned with flat end mills, the bar turning as they cut.
    Lathe(crate::build::Lathe),
    /// A part cut off the bar at its low end, the bar turning as the mill cuts.
    PartOff(crate::build::PartOff),
    /// Picked grooves of a part, cut while the bar turns.
    Grooves(crate::build::Grooves),
    /// An outside thread on a peg of a part, cut while the bar turns.
    BarThread(crate::build::BarThread),
}

/// The finer points of a V-carve inlay. Each has a usual value, is left out
/// of a file while it has it, and is read as it when missing. Lengths in mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VcarveTuning {
    /// The highest ridge the V-bit may leave between passes on a flat
    /// floor. On a floor only the bit's tip cuts, so its passes are put
    /// close enough for this, whatever stepover its cutting row gives.
    #[serde(skip_serializing_if = "VcarveTuning::usual_floor_ridge")]
    pub floor_ridge: f64,
    /// How far below the finished face a relief cut stays: the face is
    /// trimmed and sanded, and must not reach the cut.
    #[serde(skip_serializing_if = "VcarveTuning::usual_relief_keep")]
    pub relief_keep: f64,
    /// How far below the stock's surface the fit check judges the
    /// finished face: about what flattening and sanding take off.
    #[serde(skip_serializing_if = "VcarveTuning::usual_trim_depth")]
    pub trim_depth: f64,
}

impl Default for VcarveTuning {
    fn default() -> Self {
        VcarveTuning {
            floor_ridge: 0.1,
            relief_keep: 0.5,
            trim_depth: 0.1,
        }
    }
}

impl VcarveTuning {
    /// The range each may take.
    pub const FLOOR_RIDGE: [f64; 2] = [0.01, 1.0];
    pub const RELIEF_KEEP: [f64; 2] = [0.0, 5.0];
    pub const TRIM_DEPTH: [f64; 2] = [0.0, 2.0];

    fn usual_floor_ridge(v: &f64) -> bool {
        *v == Self::default().floor_ridge
    }
    fn usual_relief_keep(v: &f64) -> bool {
        *v == Self::default().relief_keep
    }
    fn usual_trim_depth(v: &f64) -> bool {
        *v == Self::default().trim_depth
    }

    fn validate(&self) -> Result<(), String> {
        let within = |v: f64, [low, high]: [f64; 2]| v.is_finite() && v >= low && v <= high;
        if !within(self.floor_ridge, Self::FLOOR_RIDGE) {
            return Err("the floor's ridge height must be from 0.01 to 1 mm".into());
        }
        if !within(self.relief_keep, Self::RELIEF_KEEP) {
            return Err("the relief must stay from 0 to 5 mm below the face".into());
        }
        if !within(self.trim_depth, Self::TRIM_DEPTH) {
            return Err("the face must be judged from 0 to 2 mm below the surface".into());
        }
        Ok(())
    }
}

/// How far a chamfering V-bit's tip is kept clear of the edge unless a
/// chamfer says otherwise, mm.
pub const DEFAULT_TIP_CLEARANCE: f64 = 0.2;

/// The most a chamfering V-bit's tip may be kept clear of the edge, mm.
pub const MAX_TIP_CLEARANCE: f64 = 5.0;

fn default_tip_clearance() -> f64 {
    DEFAULT_TIP_CLEARANCE
}

fn is_default_tip_clearance(v: &f64) -> bool {
    *v == DEFAULT_TIP_CLEARANCE
}

/// A setup as the screens read it: every field, `helix` too, which a file
/// leaves out while it is false.
fn setup_for_screens(setup: Setup) -> serde_json::Value {
    let mut value = serde_json::to_value(setup).unwrap_or_default();
    value["helix"] = setup.helix.into();
    value
}

/// The defaults and limits the screens show, as JSON. The screens read them
/// from `web/src/core/core-values.json`, which a test holds to this.
pub fn values_for_screens() -> serde_json::Value {
    let tuning = VcarveTuning::default();
    serde_json::json!({
        "setup": {
            "defaults": setup_for_screens(Setup::default()),
            "lowest": setup_for_screens(Setup::LOWEST),
            "highest": setup_for_screens(Setup::HIGHEST),
        },
        "machine": {
            "defaults": Machine::default(),
            "maxToolChangeSeconds": MAX_TOOL_CHANGE_SECONDS,
            "holding": {
                "holderDiameter": { "max": Machine::MOST_HOLDING[0] },
                "holderHeight": { "max": Machine::MOST_HOLDING[1] },
                "spindleDiameter": { "max": Machine::MOST_HOLDING[2] },
                "minGrip": { "max": Machine::MOST_HOLDING[3] },
                "clearance": crate::sim::CLEARANCE,
            },
        },
        "chamfer": {
            "tipClearance": { "default": DEFAULT_TIP_CLEARANCE, "max": MAX_TIP_CLEARANCE },
        },
        "facing": {
            "stopPast": { "default": FacingStop::PAST, "max": FacingStop::MOST_PAST },
        },
        "check": {
            "smallest": { "default": Check::SMALLEST, "range": Check::SMALLEST_RANGE },
        },
        "rampAngles": {
            "defaults": DEFAULT_RAMP_ANGLES.iter().copied().collect::<BTreeMap<_, _>>(),
        },
        "fromModel": {
            "margin": { "default": FromModel::MARGIN, "max": FromModel::MOST_MARGIN },
            "depths": { "mostPast": FromModel::MOST_PAST },
            "cuts": crate::heights::cut_kinds_for_screens(),
        },
        "thread": {
            "diameter": ThreadLimits::DIAMETER,
            "pitch": ThreadLimits::PITCH,
            "passes": ThreadLimits::PASSES,
            "looser": ThreadLimits::LOOSER,
            "defaults": Task::default_thread(),
        },
        "log": {
            "minutes": { "max": crate::tools::CutResult::MOST_MINUTES },
        },
        "vcarve": {
            "floorRidge": { "default": tuning.floor_ridge, "range": VcarveTuning::FLOOR_RIDGE },
            "reliefKeep": { "default": tuning.relief_keep, "range": VcarveTuning::RELIEF_KEEP },
            "trimDepth": { "default": tuning.trim_depth, "range": VcarveTuning::TRIM_DEPTH },
        },
    })
}

/// The shape of the path a tool clears an area along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    /// Rings that follow the outline of the area, from the middle outwards.
    #[default]
    Offset,
    /// Straight passes side to side.
    Raster,
}

impl Pattern {
    fn raster() -> Self {
        Pattern::Raster
    }
}

/// Which way side-to-side passes run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassDirection {
    /// Along the longer side of the area: the fewest turns.
    #[default]
    Longer,
    /// Along X: left and right as the stock lies on the machine.
    X,
    /// Along Y: to and from the front of the machine.
    Y,
}

impl PassDirection {
    fn is_longer(&self) -> bool {
        *self == PassDirection::Longer
    }
}

/// Where a facing's tool stops at the edge of its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacingStop {
    /// The tool stays inside the area, its edge on the area's edge: nothing
    /// beyond it is cut, and its corners are left round.
    Inside,
    /// The tool's centre on the edge: the area is flat to its corners, and
    /// the tool cuts its radius beyond it.
    #[default]
    Edge,
    /// The tool's centre past the edge, by the facing's `stop_past`.
    Past,
}

impl FacingStop {
    /// The most a facing's tool may run past the edge of its area, mm.
    pub const MOST_PAST: f64 = 50.0;
    /// What a facing is given to run past the edge when it is first set to.
    pub const PAST: f64 = 1.0;

    fn is_edge(&self) -> bool {
        *self == FacingStop::Edge
    }

    /// How far beyond the edge of the area the tool's centre goes, mm: less
    /// than 0 inside it.
    pub fn centre_beyond(self, past: f64, radius: f64) -> f64 {
        match self {
            FacingStop::Inside => -radius,
            FacingStop::Edge => 0.0,
            FacingStop::Past => past,
        }
    }
}

/// Which side of the shapes' outlines a tool runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Outside the shapes: the shapes are what is kept.
    #[default]
    Outside,
    /// Inside the shapes: the shapes are what is cut away.
    Inside,
    /// With the tool's centre on the outline. Contours only.
    On,
}

/// What a drilling's depth is the depth of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrillDepth {
    /// The drill's point: the hole is full width less deep, by the length
    /// of the point. Never deeper than said.
    #[default]
    Point,
    /// The hole at its full width: the point goes deeper, by its length.
    FullWidth,
}

impl DrillDepth {
    fn is_point(&self) -> bool {
        *self == DrillDepth::Point
    }
}

/// Which way a thread's screw turns in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    /// Clockwise, as nearly every screw.
    #[default]
    Right,
    Left,
}

/// The limits of a thread step's numbers, mm.
pub struct ThreadLimits;

impl ThreadLimits {
    pub const DIAMETER: [f64; 2] = [1.0, 30.0];
    pub const PITCH: [f64; 2] = [0.2, 4.0];
    pub const PASSES: [u32; 2] = crate::threads::PASSES_RANGE;
    pub const LOOSER: [f64; 2] = [-0.2, 0.5];
}

pub(crate) fn default_thread_diameter() -> f64 {
    3.0
}

pub(crate) fn default_thread_pitch() -> f64 {
    0.5
}

/// The longest a drill may wait between two pecks, seconds.
pub const MAX_PECK_PAUSE: u32 = 30;

fn is_zero_seconds(v: &u32) -> bool {
    *v == 0
}

/// How the insert of a flat inlay is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InsertStyle {
    /// Each shape is cut right out of the insert board as a loose piece,
    /// the same way up as it goes in; or mirrored, to go in face down,
    /// where an end mill wider than the smallest has to cut it out.
    #[default]
    Loose,
    /// The shapes are left standing on a shared backer, mirrored, like a
    /// V-carve plug: glued in face down, then the backer is removed.
    Backer,
}

fn yes() -> bool {
    true
}

fn default_saw_gap() -> f64 {
    1.5
}

/// Reads a list of tool ids, or the single optional id older files have.
fn one_or_many_tool_ids<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Ids {
        Many(Vec<String>),
        One(Option<String>),
    }
    Ok(match Ids::deserialize(d)? {
        Ids::Many(ids) => ids,
        Ids::One(id) => id.into_iter().collect(),
    })
}

fn default_insert_thickness() -> f64 {
    4.0
}

fn default_plug_margin() -> f64 {
    8.0
}

fn default_plug_thickness() -> f64 {
    10.0
}

/// A tab put where it is wanted: on a ring of the shape `shape`, its outer
/// outline or one of its holes (`ring`), at `at`, a place on the ring as its
/// stored points give it. The whole part of `at` is the edge, counted from
/// 0 (edge i runs from point i to point i + 1, the last back to point 0),
/// the fraction how far along it. Moving, scaling or turning the shape
/// keeps the place on the same spot of the same edge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TabAt {
    pub shape: u32,
    /// 0, and left out of the file, for the outer outline; k for the
    /// shape's k-th hole, counted from 1 in the order the shape keeps them.
    #[serde(default, skip_serializing_if = "is_outer")]
    pub ring: u32,
    pub at: f64,
}

/// A stretch of a ring of the shape `shape` (`ring`, as in [`TabAt`]) kept
/// free of worked-out tabs: from the place `from` forward, in the order of
/// the stored points, to the place `to`, round past the last point when
/// `to` is less than `from`. `from` equal to `to` is the whole ring. Places
/// as in [`TabAt`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TabFree {
    pub shape: u32,
    #[serde(default, skip_serializing_if = "is_outer")]
    pub ring: u32,
    pub from: f64,
    pub to: f64,
}

/// Whether a place is on a shape's outer outline ([`TabAt`]).
fn is_outer(ring: &u32) -> bool {
    *ring == 0
}

/// How a contour's or a flat inlay's tabs are set, while it has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TabsBy {
    /// Worked out along each outline from the tab spacing, kept off the
    /// stretches kept free (`tabsFree`).
    #[default]
    Spacing,
    /// Only those put by hand (`tabsAt`): none worked out.
    Hand,
}

impl TabsBy {
    pub fn is_spacing(&self) -> bool {
        *self == TabsBy::Spacing
    }
}

impl Task {
    /// How the tabs of a contour or a flat inlay with tabs are set; None for
    /// any other task, and one without tabs.
    pub fn tabs_by(&self) -> Option<TabsBy> {
        match self {
            Task::Contour {
                tabs: true, tabs_by, ..
            }
            | Task::Flat {
                tabs: true, tabs_by, ..
            } => Some(*tabs_by),
            _ => None,
        }
    }

    /// What a task that leaves tabs on its shapes' outlines, and is asked
    /// to, uses of its places: a contour or a flat inlay with tabs. Put by
    /// hand, the tabs placed and no stretch kept free; worked out, the
    /// stretches kept free and no tab placed. Empty for any other.
    pub fn placed_tabs(&self) -> (&[TabAt], &[TabFree]) {
        match self {
            Task::Contour {
                tabs: true,
                tabs_by,
                tabs_at,
                tabs_free,
                ..
            }
            | Task::Flat {
                tabs: true,
                tabs_by,
                tabs_at,
                tabs_free,
                ..
            } => match tabs_by {
                TabsBy::Hand => (tabs_at, &[]),
                TabsBy::Spacing => (&[], tabs_free),
            },
            _ => (&[], &[]),
        }
    }

    pub fn default_vcarve() -> Self {
        Task::Vcarve {
            engagement_depth: 3.0,
            glue_gap: 0.3,
            saw_gap: 1.5,
            start_depth: 0.0,
            plug_margin: 8.0,
            plug_thickness: 10.0,
            cut_out: false,
            tabs: false,
            clearing_tool_ids: Vec::new(),
            vbit_tool_id: None,
            relief: true,
            tuning: VcarveTuning::default(),
        }
    }

    pub fn default_flat() -> Self {
        Task::Flat {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            pocket_depth: 3.0,
            start_depth: 0.0,
            allowance: 0.1,
            tabs: false,
            clearing_tool_ids: Vec::new(),
            insert_thickness: 4.0,
            insert_margin: 8.0,
            insert_style: InsertStyle::Loose,
            saw_gap: 1.5,
            cut_out: false,
        }
    }

    /// A thread step as a new one starts: M3 right hand, right through,
    /// the last pass twice.
    pub fn default_thread() -> Self {
        Task::Thread {
            diameter: default_thread_diameter(),
            pitch: default_thread_pitch(),
            hand: Hand::Right,
            depth: None,
            start_depth: 0.0,
            hole: None,
            holes_there: false,
            passes: None,
            spring: true,
            looser: 0.0,
            tool_id: None,
        }
    }

    /// Ids of every tool this inlay refers to.
    pub fn tool_ids(&self) -> Vec<&str> {
        match self {
            Task::Vcarve {
                clearing_tool_ids,
                vbit_tool_id,
                ..
            } => clearing_tool_ids
                .iter()
                .chain(vbit_tool_id.iter())
                .map(String::as_str)
                .collect(),
            Task::Flat {
                clearing_tool_ids, ..
            }
            | Task::Pocket {
                clearing_tool_ids, ..
            } => clearing_tool_ids.iter().map(String::as_str).collect(),
            Task::Facing { tool_id, .. }
            | Task::Contour { tool_id, .. }
            | Task::Chamfer { tool_id, .. }
            | Task::Drill { tool_id, .. }
            | Task::Thread { tool_id, .. }
            | Task::Locate(crate::locate::Locate { tool_id, .. })
            | Task::Finish(crate::finish_step::Finish { tool_id, .. }) => tool_id.iter().map(String::as_str).collect(),
            Task::Lathe(lathe) => lathe.clearing_tool_ids.iter().map(String::as_str).collect(),
            Task::PartOff(part_off) => part_off.tool_id.iter().map(String::as_str).collect(),
            Task::Grooves(grooves) => grooves.clearing_tool_ids.iter().map(String::as_str).collect(),
            Task::BarThread(thread) => thread.tool_id.iter().map(String::as_str).collect(),
            Task::Glue { .. } | Task::Saw { .. } | Task::Turn(_) => Vec::new(),
        }
    }

    /// How deep the surface an inlay's pocket is cut into lies below the
    /// stock's. 0 for any other step.
    pub fn inlay_start(&self) -> f64 {
        match self {
            Task::Vcarve { start_depth, .. } | Task::Flat { start_depth, .. } => *start_depth,
            _ => 0.0,
        }
    }

    /// True for an inlay whose second part is one plug on a backer: a
    /// V-carve inlay, or a flat one made that way.
    pub fn has_backer(&self) -> bool {
        matches!(
            self,
            Task::Vcarve { .. }
                | Task::Flat {
                    insert_style: InsertStyle::Backer,
                    ..
                }
        )
    }

    /// True for a step done by hand, which has no file and ends the one
    /// before it. Not a turn on the 4th axis, which the machine makes inside
    /// a file; whether a step cuts is [`Task::cuts`].
    pub fn is_by_hand(&self) -> bool {
        matches!(self, Task::Glue { .. } | Task::Saw { .. } | Task::Turn(_)) && !self.turns_on_axis()
    }

    /// True for an inlay, which has a second part; false for a plain
    /// operation on the stock.
    pub fn is_inlay(&self) -> bool {
        matches!(self, Task::Vcarve { .. } | Task::Flat { .. })
    }

    /// True for a step with a second file, cut on a board of its own: an
    /// inlay's plug or inserts, or the holes of pins in the board under the
    /// material. Only an inlay's is glued in.
    pub fn has_second_file(&self) -> bool {
        self.is_inlay() || matches!(self, Task::Locate(l) if l.with == crate::locate::With::Pins)
    }

    /// True for the operations that may take their heights from the model:
    /// see [`Step::from_model`].
    pub fn can_take_heights_from_the_model(&self) -> bool {
        matches!(
            self,
            Task::Pocket { .. }
                | Task::Contour { .. }
                | Task::Chamfer { .. }
                | Task::Drill { .. }
                | Task::Thread { .. }
                | Task::Finish(_)
        )
    }

    fn validate(&self) -> Result<(), String> {
        fn check(ok: bool, message: &str) -> Result<(), String> {
            if ok {
                Ok(())
            } else {
                Err(message.into())
            }
        }
        if let Task::Contour {
            tabs_at, tabs_free, ..
        }
        | Task::Flat {
            tabs_at, tabs_free, ..
        } = self
        {
            // Whether a place is on a shape of the step, and on its
            // outline, is seen when the file is made: a shape changed under
            // a place leaves it to be placed again, not a file that cannot
            // be opened.
            let place = |v: f64| v.is_finite() && v >= 0.0;
            check(
                tabs_at.iter().all(|t| place(t.at)),
                "the place of a tab must be a number, 0 or more",
            )?;
            check(
                tabs_free.iter().all(|t| place(t.from) && place(t.to)),
                "the ends of a stretch kept free of tabs must be numbers, 0 or more",
            )?;
        }
        match *self {
            // What it refers to is checked with the rest of the project; a
            // turn's and locating holes' own numbers when they are read.
            Task::Glue { .. } | Task::Turn(_) | Task::Locate(_) => Ok(()),
            Task::Finish(ref finish) => finish.validate(),
            Task::Lathe(ref lathe) => lathe.validate(),
            Task::PartOff(ref part_off) => part_off.validate(),
            Task::Grooves(ref grooves) => grooves.validate(),
            Task::BarThread(ref thread) => thread.validate(),
            Task::Saw { leave, .. } => check(
                leave.is_finite() && leave >= 0.0,
                "what the saw leaves standing must be 0 or more",
            ),
            Task::Vcarve {
                engagement_depth,
                glue_gap,
                saw_gap,
                start_depth,
                plug_margin,
                plug_thickness,
                tuning,
                ..
            } => {
                tuning.validate()?;
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth an inlay's pocket starts at must be 0 or more",
                )?;
                check(
                    plug_margin.is_finite() && plug_margin > 0.0,
                    "blank beyond the shapes must be greater than 0",
                )?;
                check(
                    plug_thickness.is_finite() && plug_thickness > 0.0,
                    "blank thickness must be greater than 0",
                )?;
                check(
                    engagement_depth.is_finite() && engagement_depth > 0.0,
                    "how far the plug goes in must be greater than 0",
                )?;
                check(
                    glue_gap.is_finite() && glue_gap >= 0.0,
                    "glue gap must be 0 or more",
                )?;
                check(
                    saw_gap.is_finite() && saw_gap > 0.0,
                    "gap for the saw must be greater than 0",
                )
            }
            Task::Flat {
                pocket_depth,
                start_depth,
                allowance,
                insert_thickness,
                insert_margin,
                saw_gap,
                ..
            } => {
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth an inlay's pocket starts at must be 0 or more",
                )?;
                check(
                    saw_gap.is_finite() && saw_gap >= 0.0,
                    "gap for the saw must be 0 or more",
                )?;
                check(
                    insert_thickness.is_finite() && insert_thickness > 0.0,
                    "insert board thickness must be greater than 0",
                )?;
                check(
                    insert_margin.is_finite() && insert_margin > 0.0,
                    "the blank or board beyond the shapes must be greater than 0",
                )?;
                check(
                    pocket_depth.is_finite() && pocket_depth > 0.0,
                    "pocket depth must be greater than 0",
                )?;
                check(
                    allowance.is_finite() && allowance >= 0.0,
                    "gap all round must be 0 or more",
                )
            }
            Task::Pocket {
                depth, start_depth, ..
            } => {
                check(
                    depth.is_finite() && depth > 0.0,
                    "depth must be greater than 0",
                )?;
                // A start at or below the floor is refused when the file is
                // made, as a contour's is.
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth a pocket starts at must be 0 or more",
                )
            }
            Task::Facing {
                above,
                above_auto,
                depth,
                start_depth,
                margin,
                stop,
                stop_past,
                ..
            } => {
                check(
                    stop != FacingStop::Past
                        || (stop_past.is_finite()
                            && stop_past > 0.0
                            && stop_past <= FacingStop::MOST_PAST),
                    "how far the tool goes past the edge must be more than 0 and at most 50 mm",
                )?;
                check(
                    stop_past.is_finite() && stop_past >= 0.0,
                    "how far the tool goes past the edge must be 0 or more",
                )?;
                check(
                    above.is_finite() && above >= 0.0,
                    "the material above the surface must be 0 or more",
                )?;
                // Starting at or below the end, or below the surface with
                // material above it, is refused when the file is made.
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth a facing starts at must be 0 or more",
                )?;
                // With the height taken from the list, where the cut may
                // end is known only when the file is made.
                check(
                    depth.is_finite() && (above_auto || depth >= -above),
                    "a facing cannot end higher than the material above the surface it starts on",
                )?;
                check(
                    margin.is_finite() && margin >= 0.0,
                    "face beyond the shapes must be 0 or more",
                )
            }
            Task::Contour {
                depth, start_depth, ..
            } => {
                check(
                    depth.is_none_or(|d| d.is_finite() && d > 0.0),
                    "depth must be greater than 0",
                )?;
                // A start at or below the end is refused when the file is
                // made, with the numbers: a project in the middle of being
                // changed passes through it, and has to be kept all the same.
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth a contour starts at must be 0 or more",
                )
            }
            Task::Chamfer {
                width,
                side,
                start_depth,
                tip_clearance,
                ..
            } => {
                check(
                    width.is_finite() && width > 0.0,
                    "bevel width must be greater than 0",
                )?;
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth a chamfer's edge lies at must be 0 or more",
                )?;
                check(
                    tip_clearance.is_finite() && (0.0..=MAX_TIP_CLEARANCE).contains(&tip_clearance),
                    "a chamfer's tip clearance must be from 0 to 5 mm",
                )?;
                check(
                    side != Side::On,
                    "a chamfer runs outside or inside the shapes",
                )
            }
            Task::Drill {
                depth,
                start_depth,
                pause,
                ..
            } => {
                check(
                    depth.is_none_or(|d| d.is_finite() && d > 0.0),
                    "depth must be greater than 0",
                )?;
                check(
                    pause <= MAX_PECK_PAUSE,
                    "a drill's wait between pecks must be 30 seconds or less",
                )?;
                // A start at or below the end is refused when the file is
                // made, as a contour's is.
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth a hole starts at must be 0 or more",
                )
            }
            Task::Thread {
                diameter,
                pitch,
                depth,
                start_depth,
                hole,
                passes,
                looser,
                ..
            } => {
                let within = |v: f64, [low, high]: [f64; 2]| v.is_finite() && v >= low && v <= high;
                check(
                    within(diameter, ThreadLimits::DIAMETER),
                    "a thread's diameter must be from 1 to 30 mm",
                )?;
                check(
                    within(pitch, ThreadLimits::PITCH) && pitch < diameter / 2.0,
                    "a thread's pitch must be from 0.2 to 4 mm, and under half its diameter",
                )?;
                check(
                    depth.is_none_or(|d| d.is_finite() && d > 0.0),
                    "a thread's length must be greater than 0",
                )?;
                check(
                    start_depth.is_finite() && start_depth >= 0.0,
                    "the depth a thread's holes start at must be 0 or more",
                )?;
                // Whether the tool goes in, and whether anything is left for
                // the thread, is said when the file is made, with the numbers.
                check(
                    hole.is_none_or(|h| h.is_finite() && h > 0.0),
                    "the width of a thread's drilled hole must be greater than 0",
                )?;
                let [fewest, most] = ThreadLimits::PASSES;
                check(
                    passes.is_none_or(|n| (fewest..=most).contains(&n)),
                    "a thread is cut in 1 to 10 passes",
                )?;
                check(
                    within(looser, ThreadLimits::LOOSER),
                    "how much looser a thread is cut must be from -0.2 to 0.5 mm",
                )
            }
        }
    }
}

/// The highest number a tool can go by in a file.
pub const MAX_TOOL_NUMBER: u32 = 999;

impl Project {
    /// The number the project has given a tool: its own, or that of the
    /// same bit carried under another id.
    pub fn tool_number(&self, tool: &Tool) -> Option<u32> {
        self.tool_numbers.get(&tool.id).copied().or_else(|| {
            self.tools
                .iter()
                .filter(|t| t.same_bit(tool))
                .find_map(|t| self.tool_numbers.get(&t.id).copied())
        })
    }

    /// True for a step that is left out of the list as it is cut: one that
    /// is suppressed, and a step done by hand for an inlay that is, since
    /// there is nothing to glue in or saw off.
    pub fn is_suppressed(&self, step: &Step) -> bool {
        step.suppressed
            || match &step.task {
                Task::Glue { inlay_id } | Task::Saw { inlay_id, .. } => self
                    .steps
                    .iter()
                    .any(|other| &other.id == inlay_id && other.suppressed),
                _ => false,
            }
    }

    /// What a step cuts, which chooses the cutting settings of its tools.
    /// The plug or insert of an inlay (`plug`) is in the inlay's own material.
    /// So is a facing that starts above the surface over an inlay's shapes:
    /// it trims the glued-in plug. Everything else is the stock.
    pub fn cut_material<'a>(&'a self, step: &'a Step, plug: bool) -> &'a Material {
        if step.task.is_inlay() {
            return if plug {
                &step.material
            } else {
                &self.base.material
            };
        }
        let trims = matches!(
            &step.task,
            Task::Facing { above, above_auto, .. } if *above_auto || *above > 0.0
        );
        if trims {
            let owner = self.steps.iter().find(|other| {
                other.task.is_inlay()
                    && other
                        .region_ids
                        .iter()
                        .any(|id| step.region_ids.contains(id))
            });
            if let Some(owner) = owner {
                return &owner.material;
            }
        }
        &self.base.material
    }

    /// Checks the project is consistent: valid numbers, unique ids, and no
    /// reference to a region that does not exist.
    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_empty() {
            return Err("the project has no id".into());
        }
        validate_tools(&self.tools)?;
        let mut numbers: Vec<u32> = self.tool_numbers.values().copied().collect();
        if numbers.iter().any(|n| !(1..=MAX_TOOL_NUMBER).contains(n)) {
            return Err(format!(
                "a tool's number must be from 1 to {MAX_TOOL_NUMBER}"
            ));
        }
        numbers.sort_unstable();
        if let Some(pair) = numbers.windows(2).find(|w| w[0] == w[1]) {
            return Err(format!("two tools share the number {}", pair[0]));
        }
        self.machine.validate()?;
        self.setup.validate()?;
        for (key, angle) in &self.ramp_angles {
            if key.trim().is_empty() {
                return Err("a ramp angle is given for a material without a key".into());
            }
            let (low, high) = (Setup::LOWEST.ramp_angle, Setup::HIGHEST.ramp_angle);
            if !(angle.is_finite() && *angle >= low && *angle <= high) {
                return Err(format!(
                    "the ramp angle of \"{key}\" must be from 0 to 45 degrees"
                ));
            }
        }
        self.check.validate()?;
        if !(self.base.thickness.is_finite() && self.base.thickness > 0.0) {
            return Err("stock thickness must be greater than 0".into());
        }
        if self.base.color.as_deref().is_some_and(|c| !is_color(c)) {
            return Err("the stock's colour must be written as #rrggbb".into());
        }

        let region_ids: Vec<u32> = self
            .design
            .iter()
            .flat_map(|d| d.regions.iter().map(|r| r.id))
            .collect();
        if let Some(design) = &self.design {
            if !(design.scale.is_finite() && design.scale > 0.0) {
                return Err("design scale must be greater than 0".into());
            }
            let positive = |v: f64| v.is_finite() && v > 0.0;
            if !positive(design.width) || !positive(design.height) {
                return Err("the stock's width and height must be greater than 0".into());
            }
            for (i, id) in region_ids.iter().enumerate() {
                if region_ids[..i].contains(id) {
                    return Err(format!("two design regions share the id {id}"));
                }
            }
            for (i, model) in design.models.iter().enumerate() {
                if design.models[..i].iter().any(|other| other.id == model.id) {
                    return Err(format!("two parts share the id {}", model.id));
                }
                model.validate()?;
            }
            for (i, layer) in design.layers.iter().enumerate() {
                if design.layers[..i].iter().any(|other| other.id == layer.id) {
                    return Err(format!("two layers share the id {}", layer.id));
                }
                if layer.name.trim().is_empty() {
                    return Err(format!("layer {} has no name", layer.id));
                }
                if layer.color.as_deref().is_some_and(|c| !is_color(c)) {
                    return Err(format!(
                        "the colour of layer \"{}\" must be written as #rrggbb",
                        layer.name
                    ));
                }
            }
            for region in &design.regions {
                // A drawing without layers is one layer, with the id 0.
                let known = if design.layers.is_empty() {
                    region.layer == 0
                } else {
                    design.layers.iter().any(|l| l.id == region.layer)
                };
                if !known {
                    return Err(format!(
                        "design region {} is on layer {}, which is not in the design",
                        region.id, region.layer
                    ));
                }
                if region.open {
                    if region.outer.len() < 2 || !region.holes.is_empty() {
                        return Err(format!(
                            "design region {} is an open line, which has 2 points or more and no holes",
                            region.id
                        ));
                    }
                } else if region.outer.len() < 3 || region.holes.iter().any(|h| h.len() < 3) {
                    return Err(format!(
                        "design region {} has a boundary with fewer than 3 points",
                        region.id
                    ));
                }
            }
            // Only what a model's shape says of itself is checked here. How it
            // stands to its part, its layer and the drawing's scale is not:
            // the page's own edits can leave those untidy, and a rule they
            // can break would make a project that can be neither opened nor
            // saved. A step that would be cut wrongly by it is refused at
            // build instead (`heights::refusals`).
            for region in &design.regions {
                if let Some(feature) = &region.feature {
                    let fail = |e: &str| Err(format!("design region {}: {e}", region.id));
                    if region.open {
                        return fail("a part's shape is an area, not an open line");
                    }
                    feature.validate_on(&region.outer).or_else(|e| fail(&e))?;
                }
            }
        }

        for (i, step) in self.steps.iter().enumerate() {
            let what = if step.task.is_inlay() {
                "inlay"
            } else if !step.task.cuts() {
                "step"
            } else {
                "operation"
            };
            let fail = |e: String| format!("{what} \"{}\": {e}", step.name);
            if step.id.is_empty() || self.steps[..i].iter().any(|other| other.id == step.id) {
                return Err(fail("its id is missing or used twice".into()));
            }
            step.task.validate().map_err(fail)?;
            if step.color.as_deref().is_some_and(|c| !is_color(c)) {
                return Err(fail("its colour must be written as #rrggbb".into()));
            }
            if let Some(setup) = &step.setup {
                setup.validate().map_err(fail)?;
            }
            for change in step.cut_overrides.values() {
                change.validate().map_err(fail)?;
            }
            if let Some(from_model) = &step.from_model {
                if !step.task.can_take_heights_from_the_model() {
                    return Err(fail(
                        "only a pocket, a contour, a chamfer, a drilling or a thread takes its depths from the part".into(),
                    ));
                }
                if from_model.to_model.is_some() && !matches!(step.task, Task::Pocket { .. } | Task::Finish(_)) {
                    return Err(fail("only a pocket clears down to the part".into()));
                }
                from_model.validate().map_err(fail)?;
            }
            if let Task::Glue { inlay_id } = &step.task {
                let glued = self.steps.iter().find(|other| &other.id == inlay_id);
                if !glued.is_some_and(|other| other.task.is_inlay()) {
                    return Err(fail(
                        "it glues in an inlay that is not in the project".into(),
                    ));
                }
            }
            if let Task::Saw { inlay_id, .. } = &step.task {
                let sawn = self.steps.iter().find(|other| &other.id == inlay_id);
                if !sawn.is_some_and(|other| other.task.has_backer()) {
                    return Err(fail(
                        "it saws the backer off an inlay that is not in the project, or has no backer".into(),
                    ));
                }
            }
            if let Some(missing) = step.region_ids.iter().find(|id| !region_ids.contains(id)) {
                return Err(fail(format!(
                    "it refers to region {missing}, which is not in the design"
                )));
            }
        }
        crate::axis::validate(self)
    }
}

impl Project {
    /// How far a part may stand past the stock before it is said: what the
    /// rounding of a file's numbers leaves. mm.
    const MODEL_SLACK: f64 = 1e-6;

    /// What is to be said of how each model's part sits in the stock: a
    /// part too thick for it cannot be cut, and one that reaches past the
    /// board or is lifted off the stock's bottom is cut otherwise than it
    /// may seem.
    pub fn model_checks(&self) -> Vec<ModelCheck> {
        let Some(design) = &self.design else {
            return Vec::new();
        };
        let (width, height) = design.placed_size();
        let mut checks = Vec::new();
        for model in &design.models {
            let mut say = |kind: ModelCheckKind, text: String| {
                checks.push(ModelCheck {
                    model: model.id,
                    kind,
                    // Only a part that does not fit cannot be cut as it is.
                    refused: kind == ModelCheckKind::TooHigh,
                    text,
                })
            };
            // A lift too small to be said is none.
            let lift = if model.lift > Self::MODEL_SLACK {
                model.lift
            } else {
                0.0
            };
            let top = lift + model.size[2];
            if top > self.base.thickness + Self::MODEL_SLACK {
                say(
                    ModelCheckKind::TooHigh,
                    format!(
                        "\"{}\" is {} mm high{} and the stock is {} mm thick: the part does not fit in the stock.",
                        model.name,
                        millimetres(model.size[2]),
                        if lift > 0.0 {
                            format!(", lifted {} mm", millimetres(lift))
                        } else {
                            String::new()
                        },
                        millimetres(self.base.thickness),
                    ),
                );
            }
            let [x0, y0, x1, y1] = model.bounds();
            let slack = Self::MODEL_SLACK;
            if x0 < -slack || y0 < -slack || x1 > width + slack || y1 > height + slack {
                say(
                    ModelCheckKind::PastEdge,
                    format!(
                        "The box round \"{}\" reaches past the edge of the stock: what of the part lies outside is not cut.",
                        model.name
                    ),
                );
            }
            if lift > 0.0 {
                say(
                    ModelCheckKind::Lifted,
                    format!(
                        "\"{}\" is lifted {} mm off the stock's bottom: a cut through the stock leaves that much under it, and its underside is not cut in this setup.",
                        model.name,
                        millimetres(lift)
                    ),
                );
            }
        }
        checks
    }
}

/// A length as it is said: to a thousandth, without zeros that say nothing.
fn millimetres(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[derive(Serialize, Deserialize)]
struct ProjectBody {
    project: Project,
}

/// Writes a project as a project file. Its tools are written as
/// [`Tool::for_sharing`] leaves them.
pub fn project_to_file_json(project: &Project) -> String {
    let mut project = project.clone();
    project.tools = project.tools.iter().map(Tool::for_sharing).collect();
    file::write(
        PROJECT_KIND,
        PROJECT_FORMAT_VERSION,
        &ProjectBody { project },
    )
}

/// Reads a project file written by this or any earlier version of the app.
pub fn project_from_file_json(text: &str) -> Result<Project, FileError> {
    let body: ProjectBody = file::read(text, PROJECT_KIND, PROJECT_FORMAT_VERSION, MIGRATIONS)?;
    body.project.validate().map_err(FileError::Invalid)?;
    Ok(body.project)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tools::fixtures::{end_mill, v_bit};

    pub(crate) fn sample() -> Project {
        Project {
            id: "p1".into(),
            name: "Coaster".into(),
            design: Some(Design {
                source_name: "coaster.svg".into(),
                width: 100.0,
                height: 100.0,
                scale: 1.0,
                mirror: false,
                layers: Vec::new(),
                models: Vec::new(),
                laid_mirror: false,
                regions: vec![
                    DesignRegion {
                        open: false,
                        id: 0,
                        color: Some("#000000".into()),
                        layer: 0,
                        outer: vec![[10.0, 10.0], [40.0, 10.0], [40.0, 40.0], [10.0, 40.0]],
                        holes: vec![vec![[20.0, 20.0], [20.0, 30.0], [30.0, 30.0], [30.0, 20.0]]],
                        feature: None,
                    },
                    DesignRegion {
                        open: false,
                        id: 1,
                        color: None,
                        layer: 0,
                        outer: vec![[60.0, 60.0], [90.0, 60.0], [75.0, 90.0]],
                        holes: vec![],
                        feature: None,
                    },
                ],
            }),
            steps: vec![
                Step {
                    id: "j1".into(),
                    name: "Walnut square".into(),
                    material: Material::HARDWOOD,
                    region_ids: vec![0],
                    color: None,
                    setup: None,
                    cut_out_tool_id: None,
                    row_profiles: Default::default(),
                    cut_overrides: Default::default(),
                    suppressed: false,
                    task: Task::Vcarve {
                        start_depth: 0.0,
                        engagement_depth: 3.0,
                        glue_gap: 0.3,
                        saw_gap: 1.5,
                        plug_margin: 8.0,
                        plug_thickness: 10.0,
                        cut_out: false,
                        tabs: false,
                        clearing_tool_ids: vec!["t-endmill".into()],
                        vbit_tool_id: Some("t-vbit".into()),
                        relief: true,
                        tuning: VcarveTuning::default(),
                    },
                    from_model: None,
                },
                Step {
                    id: "j2".into(),
                    name: "Maple triangle".into(),
                    material: Material::SOFTWOOD,
                    region_ids: vec![1],
                    color: None,
                    setup: None,
                    cut_out_tool_id: None,
                    row_profiles: Default::default(),
                    cut_overrides: Default::default(),
                    suppressed: false,
                    task: Task::Flat {
                        tabs_at: Vec::new(),
                        tabs_free: Vec::new(),
                        tabs_by: Default::default(),
                        start_depth: 0.0,
                        pocket_depth: 2.5,
                        allowance: 0.1,
                        tabs: true,
                        clearing_tool_ids: vec!["t-endmill".into()],
                        insert_thickness: 8.0,
                        insert_margin: 8.0,
                        insert_style: InsertStyle::Backer,
                        saw_gap: 1.0,
                        cut_out: true,
                    },
                    from_model: None,
                },
            ],
            tools: vec![end_mill(), v_bit()],
            tool_numbers: BTreeMap::new(),
            profiles: Vec::new(),
            base: BaseStock::default(),
            machine: Machine::default(),
            setup: Setup::default(),
            ramp_angles: Default::default(),
            ramp_defaults: false,
            check: Default::default(),
        }
    }

    #[test]
    fn project_round_trips() {
        let project = sample();
        let text = project_to_file_json(&project);
        assert_eq!(project_from_file_json(&text).unwrap(), project);
    }

    #[test]
    fn a_file_without_machine_or_setup_gets_the_defaults() {
        let text = project_to_file_json(&sample());
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let body = value["project"].as_object_mut().unwrap();
        assert!(body.remove("machine").is_some() && body.remove("setup").is_some());
        let read = project_from_file_json(&value.to_string()).unwrap();
        assert_eq!(read.machine, Machine::default());
        assert_eq!(read.setup, Setup::default());
    }

    #[test]
    fn a_machine_from_before_the_holder_reads_as_one_without_it_and_is_written_as_it_was() {
        let text = include_str!("../tests/fixtures/project-v16.json");
        let read = project_from_file_json(text).unwrap();
        assert_eq!((read.machine.holder_diameter, read.machine.holder_height), (None, None));
        assert_eq!((read.machine.spindle_diameter, read.machine.min_grip), (None, None));
        assert!(!read.machine.holding_known());
        let machine = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap()["project"]["machine"].clone();
        assert_eq!(machine(&project_to_file_json(&read)), machine(text));
    }

    #[test]
    fn the_holder_is_written_once_set_and_read_back() {
        let mut p = sample();
        p.machine.holder_diameter = Some(19.0);
        p.machine.holder_height = Some(25.0);
        p.machine.spindle_diameter = Some(52.0);
        p.machine.min_grip = Some(8.0);
        p.validate().unwrap();
        let text = project_to_file_json(&p);
        let written: serde_json::Value = serde_json::from_str(&text).unwrap();
        let m = &written["project"]["machine"];
        assert_eq!(
            [&m["holderDiameter"], &m["holderHeight"], &m["spindleDiameter"], &m["minGrip"]],
            [19.0, 25.0, 52.0, 8.0].map(serde_json::Value::from).each_ref()
        );
        assert_eq!(project_from_file_json(&text).unwrap(), p);
    }

    #[test]
    fn a_holder_not_over_0_or_past_its_most_is_refused() {
        let cases: [(fn(&mut Machine, f64), &str, f64); 4] = [
            (|m, v| m.holder_diameter = Some(v), "holder's diameter", 200.0),
            (|m, v| m.holder_height = Some(v), "holder's height", 500.0),
            (
                |m, v| {
                    m.holder_height = Some(30.0);
                    m.spindle_diameter = Some(v)
                },
                "spindle's diameter",
                500.0,
            ),
            (|m, v| m.min_grip = Some(v), "least length the holder grips", 100.0),
        ];
        for (set, what, most) in cases {
            for (v, ok) in [(0.0, false), (-1.0, false), (f64::NAN, false), (f64::INFINITY, false), (0.5, true), (most, true), (most + 0.1, false)] {
                let mut p = sample();
                set(&mut p.machine, v);
                match p.validate() {
                    Ok(()) => assert!(ok, "{what} {v} is let through"),
                    Err(e) => {
                        assert!(!ok, "{what} {v}: {e}");
                        assert!(e.contains(what) && e.contains(&format!("at most {most} mm")), "{e}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_spindle_without_the_holders_height_is_refused() {
        let mut p = sample();
        p.machine.spindle_diameter = Some(60.0);
        assert_eq!(p.validate(), Err(Machine::SPINDLE_WITHOUT_HEIGHT.to_string()));
        assert_eq!(
            Machine::SPINDLE_WITHOUT_HEIGHT,
            "the spindle's diameter needs the holder's height, which says how far above the holder's underside the spindle begins"
        );
        p.machine.holder_height = Some(30.0);
        assert_eq!(p.validate(), Ok(()));
        // The holder's height alone is no fault: no spindle is wider.
        p.machine.spindle_diameter = None;
        assert_eq!(p.validate(), Ok(()));
    }

    #[test]
    fn a_drawing_without_layers_is_written_without_them() {
        let text = project_to_file_json(&sample());
        assert!(!text.contains("layer"), "{text}");
    }

    #[test]
    fn layers_round_trip_and_are_checked() {
        let layer = |id: u32, name: &str| Layer {
            id,
            name: name.into(),
            hidden: false,
            locked: false,
            color: None,
            model: None,
        };
        let mut p = sample();
        let design = p.design.as_mut().unwrap();
        design.layers = vec![layer(1, "Leaves"), layer(0, "Outline")];
        design.layers[0].color = Some("#0f8a7a".into());
        design.layers[1].locked = true;
        design.regions[1].layer = 1;
        let text = project_to_file_json(&p);
        assert_eq!(project_from_file_json(&text).unwrap(), p);

        let mut bad = p.clone();
        bad.design.as_mut().unwrap().regions[0].layer = 7;
        assert!(bad.validate().unwrap_err().contains("layer 7"));
        let mut bad = p.clone();
        bad.design.as_mut().unwrap().layers[1].id = 1;
        assert!(bad.validate().unwrap_err().contains("share the id"));
        let mut bad = p.clone();
        bad.design.as_mut().unwrap().layers[0].name = " ".into();
        assert!(bad.validate().unwrap_err().contains("no name"));
        let mut bad = p.clone();
        bad.design.as_mut().unwrap().layers[0].color = Some("teal".into());
        assert!(bad.validate().unwrap_err().contains("#rrggbb"));
        // Without layers, every shape is on layer 0.
        let mut bad = sample();
        bad.design.as_mut().unwrap().regions[0].layer = 1;
        assert!(bad.validate().unwrap_err().contains("layer 1"));
    }

    #[test]
    fn bad_machine_or_setup_is_refused() {
        let mut p = sample();
        p.setup.plunge_clearance = 6.0;
        assert!(p.validate().unwrap_err().contains("plunge height"));
        let mut p = sample();
        p.machine.first_tool = 0;
        assert!(p.validate().unwrap_err().contains("first tool number"));
        let mut p = sample();
        p.machine.travel = [300.0, 0.0];
        assert!(p.validate().unwrap_err().contains("travel"));
    }

    #[test]
    fn an_inlay_keeps_its_own_clearances_and_cut_out_tool() {
        let mut p = sample();
        // Nothing extra is written for an inlay that has neither.
        let plain = project_to_file_json(&p);
        assert!(!plain.contains("cutOutToolId") && !plain.contains("\"setup\":null"));

        p.steps[0].setup = Some(Setup {
            safe_height: 9.0,
            ..Setup::default()
        });
        p.steps[0].cut_out_tool_id = Some("t-endmill".into());
        let read = project_from_file_json(&project_to_file_json(&p)).unwrap();
        assert_eq!(read, p);
        assert_eq!(Setup::of(&read, &read.steps[0]).safe_height, 9.0);
        assert_eq!(Setup::of(&read, &read.steps[1]), read.setup);
        // A tool named twice is listed once.
        assert_eq!(read.steps[0].tool_ids(), vec!["t-endmill", "t-vbit"]);

        p.steps[0].setup.as_mut().unwrap().plunge_clearance = 20.0;
        assert!(p.validate().unwrap_err().contains("plunge height"));
    }

    #[test]
    fn plain_operations_and_colours_round_trip() {
        let mut p = sample();
        p.base.color = Some("#d9b98a".into());
        p.steps[0].color = Some("#5b3a1e".into());
        let mut op = |id: &str, task: Task| {
            p.steps.push(Step {
                id: id.into(),
                name: id.into(),
                material: Material::HARDWOOD,
                region_ids: vec![0],
                color: None,
                setup: None,
                cut_out_tool_id: None,
                row_profiles: Default::default(),
                cut_overrides: Default::default(),
                suppressed: false,
                task,
                from_model: None,
            })
        };
        op(
            "pocket",
            Task::Pocket {
                start_depth: 0.0,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                depth: 2.0,
                clearing_tool_ids: vec!["t-endmill".into()],
                rest: false,
            },
        );
        op(
            "facing",
            Task::Facing {
                start_depth: 0.0,
                pattern: Pattern::Raster,
                direction: PassDirection::Longer,
                above: 6.0,
                above_auto: false,
                depth: 0.0,
                margin: 9.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                tool_id: Some("t-endmill".into()),
            },
        );
        op(
            "contour",
            Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side: Side::Inside,
                depth: None,
                start_depth: 0.0,
                tabs: true,
                tool_id: Some("t-endmill".into()),
            },
        );
        op(
            "chamfer",
            Task::Chamfer {
                start_depth: 0.0,
                side: Side::Outside,
                width: 1.0,
                tip_clearance: DEFAULT_TIP_CLEARANCE,
                tool_id: Some("t-vbit".into()),
            },
        );
        op(
            "drilling",
            Task::Drill {
                depth: Some(4.0),
                depth_of: DrillDepth::FullWidth,
                start_depth: 0.0,
                pause: 1,
                tool_id: Some("t-drill".into()),
            },
        );
        let text = project_to_file_json(&p);
        assert!(text.contains("\"type\": \"drill\"") || text.contains("\"type\":\"drill\""));
        assert!(text.contains("\"depthOf\": \"full_width\"") && text.contains("\"pause\": 1"));
        assert!(text.contains("\"type\": \"contour\"") || text.contains("\"type\":\"contour\""));
        let read = project_from_file_json(&text).unwrap();
        assert_eq!(read, p);
        assert_eq!(read.steps[4].tool_ids(), vec!["t-endmill"]);
        assert_eq!(read.steps[5].tool_ids(), vec!["t-vbit"]);
        assert!(!read.steps[2].task.is_inlay() && read.steps[0].task.is_inlay());

        // A facing without a pattern goes side to side, a pocket in rings, and
        // a chamfer's tool may still be called its V-bit.
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        for step in value["project"]["steps"].as_array_mut().unwrap() {
            let inlay = step["task"].as_object_mut().unwrap();
            inlay.remove("pattern");
            if inlay["type"] == "chamfer" {
                let id = inlay.remove("toolId").unwrap();
                inlay.insert("vbitToolId".into(), id);
            }
        }
        let old = project_from_file_json(&value.to_string()).unwrap();
        assert!(matches!(
            old.steps[2].task,
            Task::Pocket {
                pattern: Pattern::Offset,
                ..
            }
        ));
        assert!(matches!(
            old.steps[3].task,
            Task::Facing {
                pattern: Pattern::Raster,
                ..
            }
        ));
        assert_eq!(old.steps[5].tool_ids(), vec!["t-vbit"]);

        // A facing may end above the surface, but not above where it starts.
        let mut proud = p.clone();
        let facing = |above: f64, depth: f64| Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above,
            above_auto: false,
            depth,
            margin: 9.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: None,
        };
        proud.steps[3].task = facing(6.0, -0.2);
        assert_eq!(
            project_from_file_json(&project_to_file_json(&proud)).unwrap(),
            proud
        );
        proud.steps[3].task = facing(6.0, -6.5);
        assert!(proud.validate().unwrap_err().contains("cannot end higher"));
        proud.steps[3].task = facing(0.0, -0.1);
        assert!(proud.validate().unwrap_err().contains("cannot end higher"));

        // A chamfer has no "on the line", and a colour is #rrggbb.
        let mut bad = p.clone();
        bad.steps[5].task = Task::Chamfer {
            start_depth: 0.0,
            side: Side::On,
            width: 1.0,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: None,
        };
        assert!(bad.validate().unwrap_err().contains("outside or inside"));
        bad.steps[5].task = Task::Chamfer {
            start_depth: 0.0,
            side: Side::Outside,
            width: 1.0,
            tip_clearance: -0.1,
            tool_id: None,
        };
        assert!(bad.validate().unwrap_err().contains("tip clearance"));
        let mut bad = p.clone();
        bad.steps[0].color = Some("walnut".into());
        assert!(bad.validate().unwrap_err().contains("#rrggbb"));
    }

    #[test]
    fn a_glue_up_round_trips_and_must_name_an_inlay() {
        let mut p = sample();
        let glue = |of: &str| Step {
            id: "glue".into(),
            name: "Glue in Walnut square".into(),
            material: Material::HARDWOOD,
            region_ids: vec![],
            color: None,
            setup: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task: Task::Glue {
                inlay_id: of.into(),
            },
            from_model: None,
        };
        p.steps.insert(1, glue("j1"));
        let text = project_to_file_json(&p);
        assert!(text.contains("\"inlayId\": \"j1\""));
        let read = project_from_file_json(&text).unwrap();
        assert_eq!(read, p);
        assert!(read.steps[1].task.is_by_hand() && !read.steps[1].task.is_inlay());
        assert!(read.steps[1].tool_ids().is_empty());

        p.steps[1] = glue("gone");
        assert!(p.validate().unwrap_err().contains("not in the project"));
        // A glue-up glues in an inlay, not another glue-up.
        p.steps[1] = glue("glue");
        assert!(p.validate().unwrap_err().contains("not in the project"));

        // Sawing the backer off is a step by hand too, for an inlay that has a backer.
        let saw = |of: &str, leave: f64| Step {
            id: "saw".into(),
            task: Task::Saw {
                inlay_id: of.into(),
                leave,
            },
            ..glue("j1")
        };
        p.steps[1] = glue("j1");
        p.steps.insert(2, saw("j1", 1.5));
        let text = project_to_file_json(&p);
        assert!(text.contains("\"type\": \"saw\"") && text.contains("\"leave\": 1.5"));
        let read = project_from_file_json(&text).unwrap();
        assert_eq!(read, p);
        assert!(read.steps[2].task.is_by_hand() && read.steps[2].tool_ids().is_empty());
        p.steps[2] = saw("j1", -1.0);
        assert!(p.validate().unwrap_err().contains("0 or more"));
        // The sample's second inlay is flat with a backer; make it loose, and it has none.
        p.steps[2] = saw("j2", 1.0);
        p.validate().unwrap();
        if let Task::Flat { insert_style, .. } = &mut p.steps[3].task {
            *insert_style = InsertStyle::Loose;
        }
        assert!(p.validate().unwrap_err().contains("has no backer"));
    }

    #[test]
    fn empty_project_round_trips() {
        let project = Project {
            id: "p".into(),
            name: "New".into(),
            design: None,
            steps: vec![],
            tools: vec![],
            tool_numbers: BTreeMap::new(),
            profiles: Vec::new(),
            base: BaseStock::default(),
            machine: Machine::default(),
            setup: Setup::default(),
            ramp_angles: Default::default(),
            ramp_defaults: false,
            check: Default::default(),
        };
        assert_eq!(
            project_from_file_json(&project_to_file_json(&project)).unwrap(),
            project
        );
    }

    #[test]
    fn a_step_pointing_at_a_missing_region_is_rejected() {
        let mut project = sample();
        project.steps[0].region_ids.push(99);
        assert!(project.validate().is_err());
        assert!(matches!(
            project_from_file_json(&project_to_file_json(&project)),
            Err(FileError::Invalid(_))
        ));
    }

    #[test]
    fn negative_depths_are_rejected() {
        let mut project = sample();
        project.steps[1].task = Task::Flat {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            start_depth: 0.0,
            pocket_depth: -1.0,
            allowance: 0.1,
            tabs: false,
            clearing_tool_ids: vec![],
            insert_thickness: 4.0,
            insert_margin: 8.0,
            insert_style: InsertStyle::Loose,
            saw_gap: 1.5,
            cut_out: false,
        };
        assert!(project.validate().is_err());
    }

    #[test]
    fn inlay_lists_its_tools() {
        let project = sample();
        assert_eq!(
            project.steps[0].task.tool_ids(),
            vec!["t-endmill", "t-vbit"]
        );
        assert_eq!(project.steps[1].task.tool_ids(), vec!["t-endmill"]);
    }

    /// A project as a file from before version 9 reads: its setup, and each
    /// step's own, ramps at its own angle everywhere, as it did.
    fn before_9(mut project: Project) -> Project {
        project.setup.ramp_by_material = false;
        for setup in project.steps.iter_mut().filter_map(|s| s.setup.as_mut()) {
            setup.ramp_by_material = false;
        }
        project
    }

    /// The text of an older file whose fields all have their usual values, as
    /// this version writes it again: its version raised, and every setup in it
    /// said to ramp at its own angle.
    fn as_written_now(text: &str, version: u32) -> String {
        let text = text.replace(
            &format!("\"formatVersion\": {version}"),
            &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"),
        );
        let mut out = String::new();
        for line in text.lines() {
            out.push_str(line);
            out.push('\n');
            // The keys are written in order, and `rampAngle` is never a
            // setup's last.
            if line.trim_start().starts_with("\"rampAngle\":") {
                let indent = &line[..line.len() - line.trim_start().len()];
                out.push_str(&format!("{indent}\"rampByMaterial\": false,\n"));
            }
        }
        out
    }

    /// The text of a fixture of version 10 to 18 as this version writes it
    /// again: its version raised, and the 0.5 mm its "m-pocket" leaves above
    /// the floors said by its ends, where the outline's areas have keys to
    /// keep them by ([`sample_with_level_ends`]).
    fn keyed_as_written_now(text: &str, version: u32) -> String {
        let text = text.replace(
            &format!("\"formatVersion\": {version}"),
            &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"),
        );
        if !text.contains("\"key\": \"area@20.00,0.00,-4.00\"") {
            return text;
        }
        assert_eq!(text.matches("            \"leave\": 0.5,\n").count(), 1);
        text.replace(
            "            \"leave\": 0.5,\n",
            r#"            "levelCuts": {
              "13": {
                "area@15.00,0.00,-7.00": {
                  "depth": 14.5
                },
                "area@20.00,0.00,-4.00": {
                  "depth": 11.5
                }
              }
            },
"#,
        )
    }

    /// Files from every released format version must keep loading, and
    /// mean what they meant.
    #[test]
    fn version_1_fixture_loads() {
        let project =
            project_from_file_json(include_str!("../tests/fixtures/project-v1.json")).unwrap();
        assert_eq!(project, before_9(sample()));
    }

    /// Version 2 names the list `steps` and what a step does its `task`.
    #[test]
    fn version_2_fixture_loads_and_is_what_version_1_becomes() {
        let text = include_str!("../tests/fixtures/project-v2.json");
        assert!(text.contains("\"steps\"") && text.contains("\"task\""));
        assert!(!text.contains("\"jobs\"") && !text.contains("\"inlay\""));
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample()));
        // A version 1 file comes out the same, and is written back as version 2.
        let old =
            project_from_file_json(include_str!("../tests/fixtures/project-v1.json")).unwrap();
        assert_eq!(project_to_file_json(&old), project_to_file_json(&project));
        assert!(project_to_file_json(&old).contains(&format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}")));
    }

    /// Version 3 says what the stock is made of, once.
    #[test]
    fn version_3_fixture_loads_and_is_what_version_2_becomes() {
        let text = include_str!("../tests/fixtures/project-v3.json");
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample()));
        let old =
            project_from_file_json(include_str!("../tests/fixtures/project-v2.json")).unwrap();
        assert_eq!(project_to_file_json(&old), project_to_file_json(&project));
    }

    /// Version 4 lets a shape of the drawing be an open line. A version 3
    /// file means what it meant, and is written back as version 4.
    #[test]
    fn version_4_fixture_loads_and_is_what_version_3_becomes() {
        let text = include_str!("../tests/fixtures/project-v4.json");
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample()));
        let old =
            project_from_file_json(include_str!("../tests/fixtures/project-v3.json")).unwrap();
        assert_eq!(project_to_file_json(&old), project_to_file_json(&project));
        // No shape of an older file is a line, and an area does not say so.
        assert!(old.design.as_ref().unwrap().regions.iter().all(|r| !r.open));
        assert!(!text.contains("\"open\""));
    }

    /// Version 5 lets a drawing hold 3D models. A version 4 file means what
    /// it meant, and is written back as version 5.
    #[test]
    fn version_5_fixture_loads_and_is_what_version_4_becomes() {
        let text = include_str!("../tests/fixtures/project-v5.json");
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample()));
        let old =
            project_from_file_json(include_str!("../tests/fixtures/project-v4.json")).unwrap();
        assert_eq!(project_to_file_json(&old), project_to_file_json(&project));
        // No older file has a model, and a drawing without one does not say so.
        assert!(old.design.as_ref().unwrap().models.is_empty());
        assert!(!text.contains("\"models\""));
    }

    /// A project file written to be passed on carries its models in a
    /// section beside the project. The core takes no notice of it: the
    /// models are the page's to take out and keep.
    #[test]
    fn a_section_of_models_beside_the_project_is_left_alone() {
        let text = project_to_file_json(&sample());
        let end = text.rfind('}').unwrap();
        let with = format!(
            "{},\n  \"models\": [{{\"fingerprint\": \"aa\", \"name\": \"a.step\", \"step\": \"YWJj\"}}]\n}}\n",
            text[..end].trim_end()
        );
        assert!(serde_json::from_str::<serde_json::Value>(&with).unwrap()["models"].is_array());
        assert_eq!(project_from_file_json(&with).unwrap(), sample());
    }

    /// The sample with two models placed in it: one as a model usually
    /// stands, one with everything that can be said of a placing.
    pub(crate) fn sample_with_model() -> Project {
        let mut project = sample();
        let design = project.design.as_mut().unwrap();
        design.models.push(placed_model());
        design.models.push(PlacedModel {
            id: 2,
            name: "bracket \"B\".step".into(),
            body: Some(1),
            up: Up::PlusX,
            turn: 90.0,
            at: [50.0, 4.0],
            lift: 1.5,
            ..placed_model()
        });
        project
    }

    fn placed_model() -> PlacedModel {
        PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "bracket.step".into(),
            body: None,
            up: Up::MinusY,
            tilt: None,
            scale: 1.0,
            turn: 0.0,
            at: [5.0, 4.0],
            lift: 0.0,
            size: [40.0, 20.0, 6.0],
        }
    }

    /// A model placed in the stock is kept as it was, with what is usual
    /// left out of the file.
    #[test]
    fn a_placed_model_round_trips() {
        let mut project = sample();
        let design = project.design.as_mut().unwrap();
        design.models.push(placed_model());
        design.models.push(PlacedModel {
            id: 2,
            body: Some(1),
            up: Up::PlusX,
            turn: 90.0,
            lift: 1.5,
            ..placed_model()
        });
        project.validate().unwrap();
        let text = project_to_file_json(&project);
        assert_eq!(project_from_file_json(&text).unwrap(), project);
        assert!(text.contains("\"up\": \"-y\"") && text.contains("\"up\": \"+x\""));
        // The first model stands as a model usually does: no turn, no lift, all bodies.
        let models = &serde_json::from_str::<serde_json::Value>(&text).unwrap()["project"]
            ["design"]["models"];
        let first = models[0].as_object().unwrap();
        assert!(!first.contains_key("turn") && !first.contains_key("lift"));
        assert!(!first.contains_key("body"));
        assert_eq!(models[1]["turn"], 90.0);
        assert_eq!(models[1]["body"], 1);
    }

    #[test]
    fn a_model_that_does_not_add_up_is_refused() {
        let with = |change: &dyn Fn(&mut PlacedModel)| {
            let mut project = sample();
            let mut model = placed_model();
            change(&mut model);
            project.design.as_mut().unwrap().models.push(model);
            project.validate()
        };
        with(&|_| {}).unwrap();
        assert!(with(&|m| m.fingerprint = "abc".into())
            .unwrap_err()
            .contains("fingerprint"));
        assert!(with(&|m| m.fingerprint = "0123456789ABCDEF".repeat(4))
            .unwrap_err()
            .contains("fingerprint"));
        assert!(with(&|m| m.name = "  ".into())
            .unwrap_err()
            .contains("no name"));
        assert!(with(&|m| m.size[2] = 0.0).unwrap_err().contains("size"));
        assert!(with(&|m| m.size[0] = f64::NAN)
            .unwrap_err()
            .contains("size"));
        assert!(with(&|m| m.at[1] = f64::INFINITY)
            .unwrap_err()
            .contains("place"));
        assert!(with(&|m| m.turn = f64::NAN).unwrap_err().contains("turn"));
        assert!(with(&|m| m.lift = -0.1).unwrap_err().contains("below"));
        // Two models with one id.
        let mut project = sample();
        let models = &mut project.design.as_mut().unwrap().models;
        models.push(placed_model());
        models.push(placed_model());
        assert!(project.validate().unwrap_err().contains("share the id 1"));
        // A side that is none of the six.
        let text = project_to_file_json(&{
            let mut project = sample();
            project.design.as_mut().unwrap().models.push(placed_model());
            project
        })
        .replace("\"up\": \"-y\"", "\"up\": \"sideways\"");
        assert!(project_from_file_json(&text).is_err());
    }

    #[test]
    fn each_side_stood_up_is_turned_to_plus_z_and_nothing_is_mirrored() {
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        // Without the difference between 0 and -0, which means nothing.
        let plain = |p: [f64; 3]| p.map(|v| v + 0.0);
        let named = [
            (Up::PlusZ, [0.0, 0.0, 1.0]),
            (Up::MinusZ, [0.0, 0.0, -1.0]),
            (Up::PlusY, [0.0, 1.0, 0.0]),
            (Up::MinusY, [0.0, -1.0, 0.0]),
            (Up::PlusX, [1.0, 0.0, 0.0]),
            (Up::MinusX, [-1.0, 0.0, 0.0]),
        ];
        assert_eq!(named.map(|(up, _)| up), Up::ALL);
        for (up, side) in named {
            assert_eq!(plain(up.stand(side)), [0.0, 0.0, 1.0], "{up:?}");
            // The three axes stay square to each other and keep their hand.
            let (x, y, z) = (
                up.stand([1.0, 0.0, 0.0]),
                up.stand([0.0, 1.0, 0.0]),
                up.stand([0.0, 0.0, 1.0]),
            );
            assert_eq!(plain(cross(x, y)), plain(z), "{up:?}");
            // And a point goes where its parts go.
            let p = up.stand([2.0, 3.0, 5.0]);
            let sum = [0, 1, 2].map(|i| 2.0 * x[i] + 3.0 * y[i] + 5.0 * z[i]);
            assert_eq!(plain(p), plain(sum), "{up:?}");
        }
    }

    #[test]
    fn a_placed_model_with_numbers_that_mean_nothing_is_refused() {
        let with = |change: &dyn Fn(&mut PlacedModel)| {
            let mut project = sample();
            let mut model = placed_model();
            change(&mut model);
            project.design.as_mut().unwrap().models.push(model);
            project.validate()
        };
        // At the limits it is taken.
        with(&|m| m.turn = 360.0).unwrap();
        with(&|m| m.turn = -360.0).unwrap();
        with(&|m| m.size = [0.001, 100_000.0, 1.0]).unwrap();
        with(&|m| m.at = [-100_000.0, 100_000.0]).unwrap();
        with(&|m| m.name = "n".repeat(255)).unwrap();
        // Past them it is not.
        assert!(with(&|m| m.turn = 360.5).unwrap_err().contains("turn"));
        assert!(with(&|m| m.turn = 1e300).unwrap_err().contains("turn"));
        assert!(with(&|m| m.size[1] = 1e-300).unwrap_err().contains("size"));
        assert!(with(&|m| m.size[2] = 1e300).unwrap_err().contains("size"));
        assert!(with(&|m| m.at[0] = 1e300).unwrap_err().contains("place"));
        assert!(with(&|m| m.lift = 1e300).unwrap_err().contains("lifted"));
        assert!(with(&|m| m.name = "n".repeat(256))
            .unwrap_err()
            .contains("255 characters"));
        // A name of spaces alone, of any kind, is none.
        assert!(with(&|m| m.name = "\u{a0} \t".into())
            .unwrap_err()
            .contains("no name"));
    }

    /// A second fixture of version 5: a project with a model placed in it.
    #[test]
    fn version_5_fixture_with_a_model_loads_and_is_written_back_as_it_was() {
        let text = include_str!("../tests/fixtures/project-v5-model.json");
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample_with_model()));
        // Written back as the current version, the same but for the version
        // and the setup's ramping at its own angle.
        assert_eq!(
            project_to_file_json(&project).trim(),
            as_written_now(include_str!("../tests/fixtures/project-v8-model.json"), 8).trim()
        );
        assert!(text.contains("\"models\"") && text.contains("\"up\": \"-y\""));
        // Neither part is refused; of the second it is said that it is lifted.
        let checks = project.model_checks();
        assert!(checks.iter().all(|check| !check.refused));
        assert!(checks
            .iter()
            .any(|check| check.model == 2 && check.text.contains("lifted 1.5 mm")));
        assert!(checks.iter().all(|check| check.model != 1));
    }

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    /// A shape of a model's part, as the app writes one.
    fn model_shape(
        id: u32,
        layer: u32,
        outer: Ring,
        holes: Vec<Ring>,
        feature: Feature,
    ) -> DesignRegion {
        DesignRegion {
            open: false,
            id,
            color: None,
            layer,
            outer,
            holes,
            feature: Some(feature),
        }
    }

    fn feature(model: u32, key: &str, kind: FeatureKind, top: Option<f64>, floor: f64) -> Feature {
        Feature {
            model,
            key: key.into(),
            kind,
            top,
            floor,
            open: None,
            hole: None,
            edge: None,
            lost: false,
            areas: Vec::new(),
        }
    }

    fn layer(id: u32, name: &str, model: Option<u32>) -> Layer {
        Layer {
            id,
            name: name.into(),
            hidden: false,
            locked: model.is_some(),
            color: None,
            model,
        }
    }

    /// A step that takes its heights from the model.
    fn tied(id: &str, region_ids: Vec<u32>, task: Task, from_model: FromModel) -> Step {
        Step {
            id: id.into(),
            name: id.into(),
            material: Material::HARDWOOD,
            region_ids,
            color: None,
            setup: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task,
            from_model: Some(from_model),
        }
    }

    /// The sample with two models placed in it, the shapes of their parts
    /// written, each part's on a layer of its own, and steps that take
    /// their heights from the model: something of every kind of shape, and
    /// every field a model's shape or such a step can have, as an app
    /// before version 8 wrote them, its areas at flat heights shapes of
    /// their own: what the core still cuts, and what tests of how it cuts
    /// are written on. See [`sample_with_outline_shapes`] for what such a
    /// project becomes.
    pub(crate) fn sample_with_model_shapes() -> Project {
        use FeatureKind::{Area, Edge, Hole, Outline, Surface};
        let mut project = sample_with_model();
        let design = project.design.as_mut().unwrap();
        design.layers = vec![
            layer(0, "Drawing", None),
            layer(1, "bracket.step", Some(1)),
            layer(2, "bracket \"B\".step", Some(2)),
        ];
        let hole = |diameter: f64, end: HoleEnd| HoleShape {
            diameter,
            end,
            angle: None,
            tip: None,
        };
        let edge = |side: Side, width: f64| EdgeShape {
            side,
            width,
            angle: None,
            radius: None,
            along: None,
        };
        design.regions.extend([
            // The first part stands on the stock's bottom, 6 high in a stock
            // of 18. Its top, open all round; a pocket in it, with a hole
            // right through the pocket's floor; its outline; a drilled hole;
            // the bevel round its top; and a pocket its file no longer has.
            model_shape(
                10,
                1,
                square(-1.0, -2.0, 51.0, 30.0),
                vec![],
                Feature {
                    open: Some(6.0),
                    ..feature(1, "area@20.00,6.00,-10.00", Area, None, 6.0)
                },
            ),
            model_shape(
                11,
                1,
                square(10.0, 8.0, 20.0, 16.0),
                vec![],
                feature(1, "area@15.00,3.00,-12.00", Area, Some(6.0), 3.0),
            ),
            model_shape(
                12,
                1,
                square(14.0, 11.0, 16.0, 13.0),
                vec![],
                Feature {
                    hole: Some(hole(2.0, HoleEnd::Through)),
                    ..feature(1, "area@15.00,0.00,-12.00", Area, Some(3.0), 0.0)
                },
            ),
            model_shape(
                13,
                1,
                square(5.0, 4.0, 45.0, 24.0),
                vec![square(14.0, 11.0, 16.0, 13.0).into_iter().rev().collect()],
                feature(1, "outline@20.00,0.00,-10.00", Outline, None, 0.0),
            ),
            model_shape(
                14,
                1,
                square(34.0, 11.0, 36.0, 13.0),
                vec![],
                Feature {
                    hole: Some(HoleShape {
                        angle: Some(118.0),
                        tip: Some(1.4),
                        ..hole(2.0, HoleEnd::Point)
                    }),
                    ..feature(1, "hole@35.00,2.00,-12.00", Hole, Some(6.0), 2.0)
                },
            ),
            model_shape(
                15,
                1,
                square(5.0, 4.0, 45.0, 24.0),
                vec![],
                Feature {
                    edge: Some(EdgeShape {
                        angle: Some(45.0),
                        ..edge(Side::Outside, 1.0)
                    }),
                    ..feature(1, "edge@20.00,5.00,-10.00", Edge, Some(6.0), 5.0)
                },
            ),
            model_shape(
                16,
                1,
                square(25.0, 8.0, 40.0, 10.0),
                vec![],
                Feature {
                    lost: true,
                    ..feature(1, "area@32.50,4.00,-9.00", Area, Some(6.0), 4.0)
                },
            ),
            // The second is lifted 1.5 mm off the stock's bottom: its outline
            // does not reach it. A sloped face, and a rounded edge.
            model_shape(
                20,
                2,
                square(50.0, 4.0, 70.0, 44.0),
                vec![],
                feature(2, "outline@20.00,0.00,-10.00", Outline, None, 1.5),
            ),
            model_shape(
                21,
                2,
                square(55.0, 10.0, 65.0, 20.0),
                vec![],
                feature(2, "surface@10.00,3.00,-5.00", Surface, Some(7.5), 3.0),
            ),
            model_shape(
                22,
                2,
                square(55.0, 25.0, 65.0, 40.0),
                vec![],
                Feature {
                    edge: Some(EdgeShape {
                        radius: Some(2.0),
                        ..edge(Side::Inside, 2.0)
                    }),
                    ..feature(2, "edge@30.00,5.50,-5.00#2", Edge, Some(7.5), 5.5)
                },
            ),
        ]);
        let pocket = Task::Pocket {
            depth: 2.0,
            start_depth: 0.5,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        };
        project.steps.extend([
            // Generated once: what it cut then is what it cuts now.
            tied(
                "m-pocket",
                vec![10, 11, 12],
                pocket.clone(),
                FromModel {
                    leave: 0.5,
                    margin: 0.0,
                    built: [(10, [0.0, 11.5]), (11, [11.5, 14.5]), (12, [14.5, 18.0])].into(),
                    ..FromModel::default()
                },
            ),
            tied(
                "m-contour",
                vec![13, 20],
                Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side: Side::Outside,
                    depth: Some(3.0),
                    start_depth: 0.0,
                    tabs: true,
                    tool_id: Some("t-endmill".into()),
                },
                FromModel::default(),
            ),
            tied(
                "m-chamfer",
                vec![15],
                Task::Chamfer {
                    side: Side::Outside,
                    width: 1.0,
                    start_depth: 0.0,
                    tip_clearance: DEFAULT_TIP_CLEARANCE,
                    tool_id: Some("t-vbit".into()),
                },
                FromModel::default(),
            ),
            tied(
                "m-drill",
                vec![14],
                Task::Drill {
                    depth: None,
                    depth_of: DrillDepth::Point,
                    start_depth: 0.0,
                    pause: 0,
                    tool_id: None,
                },
                FromModel::default(),
            ),
            tied("m-lost", vec![16], pocket, FromModel::default()),
        ]);
        project
    }

    /// [`sample_with_model_shapes`] as the app writes it from version 8: the
    /// part's areas at flat heights kept by its outline, and the steps that
    /// held them on the outline. What the version 6 and 7 fixtures of it
    /// become, and the version 8 fixture.
    pub(crate) fn sample_with_outline_shapes() -> Project {
        use FeatureKind::{Area, Edge, Hole, Outline, Surface};
        let mut project = sample_with_model();
        let design = project.design.as_mut().unwrap();
        design.layers = vec![
            layer(0, "Drawing", None),
            layer(1, "bracket.step", Some(1)),
            layer(2, "bracket \"B\".step", Some(2)),
        ];
        let hole = |diameter: f64, end: HoleEnd| HoleShape {
            diameter,
            end,
            angle: None,
            tip: None,
        };
        let edge = |side: Side, width: f64| EdgeShape {
            side,
            width,
            angle: None,
            radius: None,
            along: None,
        };
        // The first part stands on the stock's bottom, 6 high in a stock of
        // 18. Its outline keeps its areas: its top, open all round, and a
        // pocket in it, as an older app's areas become them.
        let outline_13 = Region::new(square(5.0, 4.0, 45.0, 24.0));
        let kept = |region: Region, top: Option<f64>, floor: f64, open: bool| -> Vec<FlatArea> {
            intersection(&region, std::slice::from_ref(&outline_13))
                .into_iter()
                .map(|piece| FlatArea {
                    key: String::new(),
                    outer: piece.outer,
                    holes: piece.holes,
                    top,
                    floor,
                    open,
                })
                .collect()
        };
        let mut areas = kept(Region::new(square(-1.0, -2.0, 51.0, 30.0)), None, 6.0, true);
        areas.extend(kept(Region::new(square(10.0, 8.0, 20.0, 16.0)), Some(6.0), 3.0, false));
        design.regions.extend([
            // A hole right through the pocket's floor; the outline; a drilled
            // hole; the bevel round its top.
            model_shape(
                12,
                1,
                square(14.0, 11.0, 16.0, 13.0),
                vec![],
                Feature {
                    hole: Some(hole(2.0, HoleEnd::Through)),
                    ..feature(1, "area@15.00,0.00,-12.00", Area, Some(3.0), 0.0)
                },
            ),
            model_shape(
                13,
                1,
                square(5.0, 4.0, 45.0, 24.0),
                vec![square(14.0, 11.0, 16.0, 13.0).into_iter().rev().collect()],
                Feature {
                    areas,
                    ..feature(1, "outline@20.00,0.00,-10.00", Outline, None, 0.0)
                },
            ),
            model_shape(
                14,
                1,
                square(34.0, 11.0, 36.0, 13.0),
                vec![],
                Feature {
                    hole: Some(HoleShape {
                        angle: Some(118.0),
                        tip: Some(1.4),
                        ..hole(2.0, HoleEnd::Point)
                    }),
                    ..feature(1, "hole@35.00,2.00,-12.00", Hole, Some(6.0), 2.0)
                },
            ),
            model_shape(
                15,
                1,
                square(5.0, 4.0, 45.0, 24.0),
                vec![],
                Feature {
                    edge: Some(EdgeShape {
                        angle: Some(45.0),
                        ..edge(Side::Outside, 1.0)
                    }),
                    ..feature(1, "edge@20.00,5.00,-10.00", Edge, Some(6.0), 5.0)
                },
            ),
            // The second is lifted 1.5 mm off the stock's bottom: its outline
            // does not reach it. A sloped face, and a rounded edge.
            model_shape(
                20,
                2,
                square(50.0, 4.0, 70.0, 44.0),
                vec![],
                feature(2, "outline@20.00,0.00,-10.00", Outline, None, 1.5),
            ),
            model_shape(
                21,
                2,
                square(55.0, 10.0, 65.0, 20.0),
                vec![],
                feature(2, "surface@10.00,3.00,-5.00", Surface, Some(7.5), 3.0),
            ),
            model_shape(
                22,
                2,
                square(55.0, 25.0, 65.0, 40.0),
                vec![],
                Feature {
                    edge: Some(EdgeShape {
                        radius: Some(2.0),
                        ..edge(Side::Inside, 2.0)
                    }),
                    ..feature(2, "edge@30.00,5.50,-5.00#2", Edge, Some(7.5), 5.5)
                },
            ),
        ]);
        let pocket = Task::Pocket {
            depth: 2.0,
            start_depth: 0.5,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        };
        project.steps.extend([
            // Generated once: what it cut then is what it cuts now. The part
            // pocketed on its outline, kept within it, and a way through.
            tied(
                "m-pocket",
                vec![13, 12],
                pocket.clone(),
                FromModel {
                    leave: 0.5,
                    margin: 0.0,
                    built: [(12, [14.5, 18.0]), (13, [0.0, 14.5])].into(),
                    ..FromModel::default()
                },
            ),
            tied(
                "m-contour",
                vec![13, 20],
                Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side: Side::Outside,
                    depth: Some(3.0),
                    start_depth: 0.0,
                    tabs: true,
                    tool_id: Some("t-endmill".into()),
                },
                FromModel::default(),
            ),
            tied(
                "m-chamfer",
                vec![15],
                Task::Chamfer {
                    side: Side::Outside,
                    width: 1.0,
                    start_depth: 0.0,
                    tip_clearance: DEFAULT_TIP_CLEARANCE,
                    tool_id: Some("t-vbit".into()),
                },
                FromModel::default(),
            ),
            tied(
                "m-drill",
                vec![14],
                Task::Drill {
                    depth: None,
                    depth_of: DrillDepth::Point,
                    start_depth: 0.0,
                    pause: 0,
                    tool_id: None,
                },
                FromModel::default(),
            ),
            // On a closed pocket its file no longer had, as an older app
            // wrote it: on the outline, with no ring.
            tied(
                "m-lost",
                vec![13],
                pocket,
                FromModel {
                    margin: 0.0,
                    ..FromModel::default()
                },
            ),
        ]);
        project
    }

    /// [`sample_with_outline_shapes`] as the app writes it from version 10:
    /// the areas the outline keeps with their keys, and a pocket on the
    /// outline that clears the pocket's level alone. The version 10 fixture
    /// of levels.
    pub(crate) fn sample_with_levels() -> Project {
        let mut project = sample_with_outline_shapes();
        let design = project.design.as_mut().unwrap();
        let outline = design.regions.iter_mut().find(|r| r.id == 13).unwrap();
        let areas = &mut outline.feature.as_mut().unwrap().areas;
        areas[0].key = "area@20.00,0.00,-4.00".into();
        areas[1].key = "area@15.00,0.00,-7.00".into();
        let pocket = project.steps.iter().find(|s| s.id == "m-lost").unwrap().clone();
        project.steps.push(Step {
            id: "m-levels".into(),
            name: "The pocket's level".into(),
            from_model: Some(FromModel {
                levels: [(13, vec!["area@15.00,0.00,-7.00".into()])].into(),
                ..FromModel::default()
            }),
            ..pocket
        });
        project
    }

    /// [`sample_with_levels`] as the app reads and writes it from version 19:
    /// what "m-pocket" left above the floors, 0.5 mm, said by where each of
    /// the outline's levels ends. The way through in it (12) had none left,
    /// and is given no end.
    pub(crate) fn sample_with_level_ends() -> Project {
        let mut project = sample_with_levels();
        let tie = project.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap();
        tie.leave = 0.0;
        let ends = |depth: f64| LevelEnds { start: None, depth: Some(depth) };
        tie.level_cuts = [(
            13,
            [("area@20.00,0.00,-4.00".to_string(), ends(11.5)), ("area@15.00,0.00,-7.00".to_string(), ends(14.5))].into(),
        )]
        .into();
        project
    }

    /// [`sample_with_level_ends`] with everything else version 19 may type: a
    /// start for a level and for shapes of a pocket, a contour and a
    /// drilling, and what the levels were last generated as. The version 19
    /// fixture of typed ends.
    pub(crate) fn sample_with_typed_ends() -> Project {
        let mut project = sample_with_level_ends();
        let mut tie = |id: &str, set: &dyn Fn(&mut FromModel)| {
            set(project.steps.iter_mut().find(|s| s.id == id).unwrap().from_model.as_mut().unwrap());
        };
        tie("m-pocket", &|tie| {
            tie.starts = [(12, 14.0)].into();
            tie.built_levels = [(13, [("area@20.00,0.00,-4.00".to_string(), [0.0, 11.5])].into())].into();
            tie.built_stock = Some(18.0);
        });
        tie("m-levels", &|tie| {
            tie.level_cuts = [(
                13,
                [("area@15.00,0.00,-7.00".to_string(), LevelEnds { start: Some(2.0), depth: Some(14.25) })].into(),
            )]
            .into();
        });
        tie("m-contour", &|tie| tie.starts = [(20, 1.5)].into());
        tie("m-drill", &|tie| {
            tie.starts = [(14, 0.0)].into();
            tie.depths = [(14, 16.0)].into();
        });
        project
    }

    /// Version 6 lets a drawing hold a model's shapes, and a step take its
    /// heights from the model. A version 5 file means what it meant, and is
    /// written back as version 6.
    #[test]
    fn version_6_fixture_loads_and_is_what_version_5_becomes() {
        let text = include_str!("../tests/fixtures/project-v6.json");
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample()));
        let old =
            project_from_file_json(include_str!("../tests/fixtures/project-v5.json")).unwrap();
        assert_eq!(project_to_file_json(&old), project_to_file_json(&project));
        // No older file has a model's shape or a step tied to the model.
        for name in ["feature", "fromModel", "\"model\""] {
            assert!(!text.contains(name), "{name}");
        }
    }

    /// Every new field is left out at its usual value, so that a version 5
    /// project written as the current version differs only in the version
    /// it says.
    #[test]
    fn a_version_5_file_written_as_version_6_differs_only_in_its_version() {
        for v5 in [
            include_str!("../tests/fixtures/project-v5.json"),
            include_str!("../tests/fixtures/project-v5-model.json"),
        ] {
            let project = project_from_file_json(v5).unwrap();
            let written = project_to_file_json(&project);
            assert_eq!(written.trim(), as_written_now(v5, 5).trim());
        }
        // The same holds for steps, layers and shapes that use none of them.
        let mut plain = sample_with_model();
        plain.design.as_mut().unwrap().layers = vec![layer(0, "Drawing", None)];
        let text = project_to_file_json(&plain);
        for name in ["feature", "fromModel", "\"model\"", "openEdges", "leave"] {
            assert!(!text.contains(name), "{name}");
        }
    }

    /// The second fixture of version 6: a model's shapes of every kind, and
    /// steps tied to the model.
    #[test]
    fn version_6_fixture_with_model_shapes_loads_and_is_written_back_as_it_was() {
        let text = include_str!("../tests/fixtures/project-v6-model-shapes.json");
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample_with_outline_shapes()));
        // Written back as the current version, its areas kept by the outline.
        assert_eq!(
            project_to_file_json(&project).trim(),
            as_written_now(include_str!("../tests/fixtures/project-v8-model-shapes.json"), 8).trim()
        );
        // Each part's shapes on its own layer, and their heights as written.
        let design = project.design.as_ref().unwrap();
        assert_eq!(design.layers[1].model, Some(1));
        let outline = design.regions.iter().find(|r| r.id == 13).unwrap();
        let pocket = &outline.feature.as_ref().unwrap().areas[1];
        assert_eq!((pocket.top, pocket.floor), (Some(6.0), 3.0));
        // A step tied to the model keeps the depths typed into it.
        let step = &project.steps[2];
        assert!(matches!(
            step.task,
            Task::Pocket {
                depth: 2.0,
                start_depth: 0.5,
                ..
            }
        ));
        assert_eq!(step.from_model.as_ref().unwrap().margin, 0.0);
    }

    /// `fromModel` is written in the task, beside the task's own numbers,
    /// and a step tied to the model with nothing else said is `{}`.
    #[test]
    fn a_step_tied_to_the_model_says_so_in_its_task() {
        let project = sample_with_outline_shapes();
        let text = project_to_file_json(&project);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let steps = value["project"]["steps"].as_array().unwrap();
        assert!(steps.iter().all(|s| s.get("fromModel").is_none()));
        let pocket = &steps[2]["task"];
        assert_eq!(pocket["type"], "pocket");
        assert_eq!(pocket["depth"], 2.0);
        assert_eq!(
            pocket["fromModel"],
            serde_json::json!({
                "leave": 0.5,
                "margin": 0.0,
                "built": { "12": [14.5, 18.0], "13": [0.0, 14.5] }
            })
        );
        assert_eq!(steps[3]["task"]["fromModel"], serde_json::json!({}));
        // A step that is not tied says nothing of it.
        assert!(steps[0]["task"].get("fromModel").is_none());
        // Of the shapes, what is usual is left out: no top for the
        // stock's surface, and not lost.
        let outline = &value["project"]["design"]["regions"][6]["feature"];
        assert_eq!(
            *outline,
            serde_json::json!({
                "model": 2, "key": "outline@20.00,0.00,-10.00", "kind": "outline", "floor": 1.5
            })
        );
        // An outline's areas, with what is usual left out: no top for the
        // stock's surface, no holes, and closed.
        let areas = &value["project"]["design"]["regions"][3]["feature"]["areas"];
        assert_eq!(areas[0]["floor"], 6.0);
        assert_eq!(areas[0]["open"], true);
        assert!(areas[0].get("top").is_none() && areas[0].get("holes").is_none());
        assert_eq!(areas[1]["top"], 6.0);
        assert!(areas[1].get("open").is_none());
    }

    /// What a project with a model's shapes may not hold, each refused with
    /// a word on what is wrong.
    #[test]
    fn a_models_shapes_that_do_not_add_up_are_refused() {
        let with = |change: &dyn Fn(&mut Design)| {
            let mut project = sample_with_outline_shapes();
            change(project.design.as_mut().unwrap());
            project.validate()
        };
        fn shape(design: &mut Design, id: u32) -> &mut DesignRegion {
            design.regions.iter_mut().find(|r| r.id == id).unwrap()
        }
        fn of(region: &mut DesignRegion) -> &mut Feature {
            region.feature.as_mut().unwrap()
        }
        let refused = |change: &dyn Fn(&mut Design), words: &str| {
            let said = with(change).unwrap_err();
            assert!(said.contains(words), "{said} / {words}");
        };
        with(&|_| {}).unwrap();
        // Heights that are no heights.
        refused(
            &|d| of(shape(d, 14)).top = Some(1.0),
            "design region 14: its top is below its floor",
        );
        // A top at its floor, and a point at the bottom of its hole, are taken.
        with(&|d| of(shape(d, 14)).top = Some(2.0)).unwrap();
        with(&|d| of(shape(d, 14)).hole.as_mut().unwrap().tip = Some(2.0)).unwrap();
        for floor in [f64::NAN, f64::INFINITY, -0.5, 1e300] {
            refused(&|d| of(shape(d, 12)).floor = floor, "its floor must be");
        }
        for top in [f64::NAN, -1.0, 100_001.0] {
            refused(&|d| of(shape(d, 12)).top = Some(top), "its top must be");
        }
        // At the limits, it is taken.
        with(&|d| {
            of(shape(d, 12)).top = Some(100_000.0);
            of(shape(d, 12)).floor = 0.0;
        })
        .unwrap();
        // A key.
        refused(&|d| of(shape(d, 12)).key = " ".into(), "its key is missing");
        refused(
            &|d| of(shape(d, 12)).key = "k".repeat(256),
            "longer than 255",
        );
        with(&|d| of(shape(d, 12)).key = "k".repeat(255)).unwrap();
        // How far an open area runs into the waste.
        refused(
            &|d| of(shape(d, 13)).open = Some(6.0),
            "only an area is open",
        );
        for open in [0.0, -1.0, f64::NAN, 1e300] {
            refused(
                &|d| of(shape(d, 12)).open = Some(open),
                "runs into the waste",
            );
        }
        // The areas the outline keeps: the outline's alone, with heights
        // that are heights, and outlines of points.
        refused(
            &|d| of(shape(d, 12)).areas = of(shape(d, 13)).areas.clone(),
            "only the outline keeps the part's areas",
        );
        for floor in [f64::NAN, -1.0, 1e300] {
            refused(&|d| of(shape(d, 13)).areas[0].floor = floor, "an area's floor must be");
        }
        refused(&|d| of(shape(d, 13)).areas[1].top = Some(2.0), "an area's top must be");
        refused(
            &|d| of(shape(d, 13)).areas[0].outer.truncate(2),
            "less than 3 points",
        );
        refused(
            &|d| of(shape(d, 13)).areas[0].outer[0][0] = f64::NAN,
            "not numbers",
        );
        // Points past the most, a hole's counted with its area's.
        refused(
            &|d| of(shape(d, 13)).areas[0].holes = vec![vec![[6.0, 5.0]; Feature::MOST_AREA_POINTS]],
            "more than 1000000 points",
        );
        // A hole's numbers.
        refused(
            &|d| of(shape(d, 13)).hole = of(shape(d, 12)).hole,
            "only an area or a hole has a hole's numbers",
        );
        refused(&|d| of(shape(d, 14)).hole = None, "a hole has no diameter");
        refused(
            &|d| of(shape(d, 14)).hole.as_mut().unwrap().end = HoleEnd::Flat,
            "a shape of kind hole ends in a point",
        );
        for diameter in [0.0, f64::NAN, 1e300] {
            refused(
                &|d| of(shape(d, 12)).hole.as_mut().unwrap().diameter = diameter,
                "a hole's diameter",
            );
        }
        refused(
            &|d| of(shape(d, 12)).hole.as_mut().unwrap().angle = Some(118.0),
            "only a hole ending in a point has a point's angle and tip",
        );
        refused(
            &|d| of(shape(d, 12)).hole.as_mut().unwrap().tip = Some(0.0),
            "only a hole ending in a point has a point's angle and tip",
        );
        for angle in [0.0, 180.0, f64::NAN] {
            refused(
                &|d| of(shape(d, 14)).hole.as_mut().unwrap().angle = Some(angle),
                "the angle of a hole's point",
            );
        }
        for tip in [2.5, -0.1, f64::NAN] {
            refused(
                &|d| of(shape(d, 14)).hole.as_mut().unwrap().tip = Some(tip),
                "the point of a hole",
            );
        }
        // An edge's numbers.
        refused(&|d| of(shape(d, 15)).edge = None, "an edge has no width");
        refused(
            &|d| of(shape(d, 12)).edge = of(shape(d, 15)).edge,
            "only an edge has an edge's numbers",
        );
        refused(
            &|d| of(shape(d, 15)).edge.as_mut().unwrap().side = Side::On,
            "outside the shape or inside it",
        );
        for width in [0.0, f64::NAN, 1e300] {
            refused(
                &|d| of(shape(d, 15)).edge.as_mut().unwrap().width = width,
                "an edge's width",
            );
        }
        refused(
            &|d| of(shape(d, 15)).edge.as_mut().unwrap().radius = Some(1.0),
            "one of the two",
        );
        refused(
            &|d| of(shape(d, 15)).edge.as_mut().unwrap().angle = None,
            "one of the two",
        );
        for angle in [0.0, 90.0, f64::NAN] {
            refused(
                &|d| of(shape(d, 15)).edge.as_mut().unwrap().angle = Some(angle),
                "a bevel's angle must be between 0 and 90 degrees",
            );
        }
        for radius in [0.0, f64::INFINITY] {
            refused(
                &|d| of(shape(d, 22)).edge.as_mut().unwrap().radius = Some(radius),
                "a rounding's radius",
            );
        }
        // A plain edge: of width 0, with neither an angle nor a radius, its
        // top and its floor the height of its line.
        let plain = |d: &mut Design, top: Option<f64>, floor: f64| {
            let f = of(shape(d, 15));
            (f.top, f.floor) = (top, floor);
            f.edge = Some(EdgeShape { width: 0.0, angle: None, radius: None, ..f.edge.unwrap() });
        };
        with(&|d| plain(d, Some(10.0), 10.0)).unwrap();
        with(&|d| plain(d, Some(10.0), 9.9995)).unwrap();
        refused(&|d| plain(d, Some(10.0), 9.0), "a plain edge's top and floor are both the height of its line");
        refused(&|d| plain(d, None, 10.0), "a plain edge's top and floor are both the height of its line");
        refused(
            &|d| {
                plain(d, Some(10.0), 10.0);
                of(shape(d, 15)).edge.as_mut().unwrap().angle = Some(45.0);
            },
            "an edge's width",
        );
        refused(
            &|d| {
                plain(d, Some(10.0), 10.0);
                of(shape(d, 15)).edge.as_mut().unwrap().radius = Some(1.0);
            },
            "an edge's width",
        );
        // A model's shape is an area.
        refused(
            &|d| {
                let line = shape(d, 12);
                line.open = true;
                line.outer.truncate(2);
            },
            "not an open line",
        );
    }

    /// A plain edge is written and read back as it is: its width 0, no angle
    /// nor radius written, its top its floor. If this fails, a project with
    /// a part's sharp rim among its shapes can be saved and not opened.
    #[test]
    fn a_plain_edge_is_written_and_read_back() {
        let mut project = sample_with_outline_shapes();
        let f = project.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 15).unwrap().feature.as_mut().unwrap();
        (f.top, f.floor) = (Some(10.0), 10.0);
        f.edge = Some(EdgeShape { width: 0.0, angle: None, radius: None, ..f.edge.unwrap() });
        let text = project_to_file_json(&project);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let written = value["project"]["design"]["regions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == 15)
            .unwrap()["feature"]
            .clone();
        assert_eq!((written["top"].clone(), written["floor"].clone()), (serde_json::json!(10.0), serde_json::json!(10.0)));
        assert_eq!(written["edge"]["width"], 0.0);
        assert!(written["edge"].get("angle").is_none() && written["edge"].get("radius").is_none());
        assert_eq!(project_from_file_json(&text).unwrap(), project);
    }

    /// What is only untidy between a shape, its layer and its part, as the
    /// page's own edits can leave it, is read and written back as it is: a
    /// rule they could break would make a project that can be neither
    /// opened nor saved. A step it would cut wrongly is refused at build.
    #[test]
    fn a_models_shapes_untidy_with_their_part_and_layer_are_read_as_they_are() {
        fn shape(design: &mut Design, id: u32) -> &mut DesignRegion {
            design.regions.iter_mut().find(|r| r.id == id).unwrap()
        }
        let untidy: [(&str, &dyn Fn(&mut Design)); 9] = [
            // A part taken away, and its layer and shapes left behind.
            ("a part gone", &|d| d.models.retain(|m| m.id != 1)),
            ("a layer naming no part", &|d| d.layers[2].model = Some(9)),
            ("two layers for one part", &|d| {
                d.layers.push(layer(3, "again", Some(1)))
            }),
            ("a drawn shape on a part's layer", &|d| {
                shape(d, 0).layer = 1
            }),
            ("a model's shape on the drawing's layer", &|d| {
                shape(d, 12).layer = 0
            }),
            ("a model's shape on another part's layer", &|d| {
                shape(d, 12).layer = 2
            }),
            ("a shape naming no part", &|d| {
                shape(d, 12).feature.as_mut().unwrap().model = 9
            }),
            ("a scaled drawing", &|d| d.scale = 2.0),
            ("a mirrored drawing", &|d| d.mirror = true),
        ];
        for (what, change) in untidy {
            let mut project = sample_with_model_shapes();
            change(project.design.as_mut().unwrap());
            project.validate().unwrap_or_else(|e| panic!("{what}: {e}"));
            let text = project_to_file_json(&project);
            let read = project_from_file_json(&text).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(read, project, "{what}");
            assert_eq!(project_to_file_json(&read), text, "{what}");
        }
    }

    /// Only a pocket, a contour, a chamfer, a drilling or a thread takes its heights
    /// from the model, with numbers that mean something.
    #[test]
    fn how_a_step_takes_its_heights_from_the_model_is_checked() {
        let with = |at: usize, change: &dyn Fn(&mut Step)| {
            let mut project = sample_with_model_shapes();
            change(&mut project.steps[at]);
            project.validate()
        };
        let refused = |at: usize, change: &dyn Fn(&mut Step), words: &str| {
            let said = with(at, change).unwrap_err();
            assert!(said.contains(words), "{said} / {words}");
        };
        // An inlay, a facing.
        let not_these =
            "only a pocket, a contour, a chamfer, a drilling or a thread takes its depths from the part";
        refused(0, &|s| s.from_model = Some(FromModel::default()), not_these);
        refused(
            2,
            &|s| {
                s.task = Task::Facing {
                    above: 0.0,
                    above_auto: false,
                    depth: 1.0,
                    start_depth: 0.0,
                    margin: 0.0,
                    margin_auto: false,
                    stop: FacingStop::Edge,
                    stop_past: 0.0,
                    pattern: Pattern::Raster,
                    direction: PassDirection::Longer,
                    tool_id: None,
                }
            },
            not_these,
        );
        // Read from a file as well.
        let text = project_to_file_json(&sample_with_model_shapes()).replacen(
            "\"type\": \"vcarve\"",
            "\"type\": \"vcarve\", \"fromModel\": {}",
            1,
        );
        assert!(matches!(
            project_from_file_json(&text),
            Err(FileError::Invalid(said)) if said.contains(not_these)
        ));
        // What is left above the floors.
        let leave = |v: f64| move |s: &mut Step| s.from_model.as_mut().unwrap().leave = v;
        for v in [-0.1, 10.5, f64::NAN] {
            refused(
                2,
                &leave(v),
                "operation \"m-pocket\": the material left above the floors must be from 0 to 10 mm",
            );
        }
        with(2, &leave(10.0)).unwrap();
        // The margin round a part's outline.
        let margin = |v: f64| move |s: &mut Step| s.from_model.as_mut().unwrap().margin = v;
        for v in [-0.1, 1000.5, f64::NAN, f64::INFINITY] {
            refused(
                2,
                &margin(v),
                "operation \"m-pocket\": clear round the part must be from 0 to 1000 mm",
            );
        }
        with(2, &margin(0.0)).unwrap();
        with(2, &margin(1000.0)).unwrap();
        // What was cut when the step was last generated.
        let built = |v: [f64; 2]| {
            move |s: &mut Step| {
                s.from_model.as_mut().unwrap().built.insert(11, v);
            }
        };
        for v in [
            [5.0, 3.0],
            [-1.0, 2.0],
            [f64::NAN, 1.0],
            [0.0, 1e300],
            [2.0, 2.0],
        ] {
            refused(2, &built(v), "what shape 11 was cut as when last generated");
        }
        // A shape the step no longer has, or that is gone from the drawing,
        // is kept in it, and means nothing.
        let mut gone = sample_with_model_shapes();
        gone.steps[2]
            .from_model
            .as_mut()
            .unwrap()
            .built
            .insert(99, [1.0, 2.0]);
        gone.steps[2].region_ids.retain(|id| *id != 11);
        assert_eq!(
            project_from_file_json(&project_to_file_json(&gone)).unwrap(),
            gone
        );
    }

    /// The box round placed triangles, to a millionth.
    fn placed_box(model: &PlacedModel, part: &[crate::model::Triangle]) -> [f64; 6] {
        let (low, high) = crate::model::extent(&model.place(part)).unwrap();
        [low[0], low[1], low[2], high[0], high[1], high[2]].map(|v| (v * 1e6).round() / 1e6 + 0.0)
    }

    #[test]
    fn a_models_triangles_are_placed_where_the_project_says() {
        // A plate 40 by 30 by 10 with a pocket in its top.
        let part = crate::model::fixtures::plate_with_pocket();
        let model = |up: Up, turn: f64| PlacedModel {
            up,
            turn,
            size: [40.0, 30.0, 10.0],
            ..placed_model()
        };
        // As it is in the file: its corner at `at`, its bottom on the stock's.
        assert_eq!(
            placed_box(&model(Up::PlusZ, 0.0), &part),
            [5.0, 4.0, 0.0, 45.0, 34.0, 10.0]
        );
        // Turned a quarter either way, or half: the box round it still starts at `at`.
        for (turn, wide, deep) in [(90.0, 30.0, 40.0), (-90.0, 30.0, 40.0), (180.0, 40.0, 30.0)] {
            let placed = model(Up::PlusZ, turn);
            assert_eq!(
                placed_box(&placed, &part),
                [5.0, 4.0, 0.0, 5.0 + wide, 4.0 + deep, 10.0],
                "{turn}"
            );
            // For a part that is a box, that is the box the project tells of.
            let [x0, y0, x1, y1] = placed.bounds();
            assert!((x0 - 5.0).abs() + (y0 - 4.0).abs() < 1e-9);
            assert!((x1 - 5.0 - wide).abs() + (y1 - 4.0 - deep).abs() < 1e-9);
        }
        // Lifted, it is that much higher, and nowhere else.
        let lifted = PlacedModel {
            lift: 2.5,
            ..model(Up::PlusZ, 0.0)
        };
        assert_eq!(
            placed_box(&lifted, &part),
            [5.0, 4.0, 2.5, 45.0, 34.0, 12.5]
        );
        // Stood on a side: what was its depth is its height.
        assert_eq!(
            placed_box(&model(Up::PlusY, 0.0), &part),
            [5.0, 4.0, 0.0, 45.0, 14.0, 30.0]
        );
        assert_eq!(
            placed_box(&model(Up::PlusX, 0.0), &part),
            [5.0, 4.0, 0.0, 15.0, 34.0, 40.0]
        );
        // Nothing placed is nothing.
        assert!(model(Up::PlusZ, 0.0).place(&[]).is_empty());
    }

    #[test]
    fn a_part_turned_over_has_its_pocket_underneath() {
        use crate::model::Model;
        let part = crate::model::fixtures::plate_with_pocket();
        let place = |up: Up| {
            PlacedModel {
                up,
                size: [40.0, 30.0, 10.0],
                ..placed_model()
            }
            .place(&part)
        };
        // As drawn: the pocket's floor at 6 and the top at 10 are seen.
        assert_eq!(
            Model::new(&place(Up::PlusZ)).flat_heights(),
            vec![6.0, 10.0]
        );
        // Turned over, only what was its underside is seen, as a top.
        assert_eq!(Model::new(&place(Up::MinusZ)).flat_heights(), vec![10.0]);
        // And its outline is the same rectangle either way, where the project says.
        for up in [Up::PlusZ, Up::MinusZ] {
            let model = Model::new(&place(up));
            assert_eq!(model.outline().len(), 1);
            assert!((model.outline()[0].area() - 40.0 * 30.0).abs() < 1e-6);
            assert!(model.outline()[0].contains([6.0, 5.0]));
            assert!(model.outline()[0].contains([44.0, 33.0]));
            assert!(!model.outline()[0].contains([4.0, 5.0]));
        }
    }

    #[test]
    fn a_placed_point_is_put_back_where_it_is_in_the_file() {
        // Were it not, a feature's key would change when the part is moved,
        // turned, lifted or stood otherwise, and steps would lose its shape.
        let part = crate::model::fixtures::moved(
            &crate::model::fixtures::counterbore(true),
            [3.0, -7.0, 11.0],
        );
        for up in Up::ALL {
            // Each side's turn is undone by its own.
            let p = [1.5, -2.25, 7.0];
            assert_eq!(up.unstand(up.stand(p)), p, "{up:?}");
            for (turn, at, lift) in [
                (0.0, [5.0, 4.0], 0.0),
                (90.0, [0.0, 0.0], 2.5),
                (37.0, [-12.0, 100.0], 0.0),
                (-123.0, [7.5, 7.5], 99.0),
            ] {
                let placed = PlacedModel {
                    up,
                    turn,
                    at,
                    lift,
                    ..placed_model()
                };
                let laid = placed.place(&part);
                for (from, to) in part.iter().flatten().zip(laid.iter().flatten()) {
                    let back = placed.unplace(*to, placed.own_box(&part).unwrap());
                    let off = (0..3)
                        .map(|i| (back[i] - from[i]).abs())
                        .fold(0.0, f64::max);
                    assert!(off < 1e-9, "{up:?} {turn}: {from:?} came back as {back:?}");
                }
            }
        }
    }

    #[test]
    fn the_box_round_a_part_follows_its_turn() {
        let close = |a: [f64; 4], b: [f64; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        let at = |turn: f64| {
            PlacedModel {
                turn,
                ..placed_model()
            }
            .bounds()
        };
        assert!(close(at(0.0), [5.0, 4.0, 45.0, 24.0]));
        assert!(close(at(90.0), [5.0, 4.0, 25.0, 44.0]));
        assert!(close(at(180.0), [5.0, 4.0, 45.0, 24.0]));
        assert!(close(at(-90.0), [5.0, 4.0, 25.0, 44.0]));
        // Turned an eighth, a part 40 by 20 is as wide as it is deep.
        let eighth = at(45.0);
        assert!((eighth[2] - eighth[0] - (eighth[3] - eighth[1])).abs() < 1e-9);
        assert!((eighth[2] - eighth[0] - 60.0 * 0.5_f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn how_a_part_sits_in_the_stock_is_said() {
        let checks = |change: &dyn Fn(&mut Project, &mut PlacedModel)| {
            let mut project = sample();
            let mut model = placed_model();
            change(&mut project, &mut model);
            project.design.as_mut().unwrap().models.push(model);
            project.validate().unwrap();
            project.model_checks()
        };
        // As it is: 6 high in a stock of 18, well inside the board.
        assert!(checks(&|_, _| {}).is_empty());
        // As high as the stock is thick: it fits.
        assert!(checks(&|p, m| m.size[2] = p.base.thickness).is_empty());
        // Higher: refused, and said with both numbers.
        let thick = checks(&|p, m| m.size[2] = p.base.thickness + 0.5);
        assert_eq!(thick.len(), 1);
        assert!(thick[0].refused && thick[0].model == 1);
        assert_eq!(thick[0].kind, ModelCheckKind::TooHigh);
        assert!(thick[0].text.contains("18.5 mm high") && thick[0].text.contains("18 mm thick"));
        // Lifted: said, and refused only when it then stands out of the top.
        let lifted = checks(&|_, m| m.lift = 2.0);
        assert_eq!(lifted.len(), 1);
        assert!(!lifted[0].refused && lifted[0].text.contains("lifted 2 mm"));
        assert_eq!(lifted[0].kind, ModelCheckKind::Lifted);
        // A lift too small to be said is none.
        assert!(checks(&|_, m| m.lift = 1e-12).is_empty());
        let out = checks(&|_, m| m.lift = 13.0);
        assert_eq!(out.iter().filter(|c| c.refused).count(), 1);
        let kinds: Vec<ModelCheckKind> = out.iter().map(|c| c.kind).collect();
        assert_eq!(kinds, [ModelCheckKind::TooHigh, ModelCheckKind::Lifted]);
        // Only a part that does not fit is refused.
        assert!(out
            .iter()
            .all(|c| c.refused == (c.kind == ModelCheckKind::TooHigh)));
        assert!(out[0].text.contains("lifted 13 mm"));
        // Past the edge of the board, on any side, and when turned.
        let (width, height) = sample().design.unwrap().placed_size();
        for at in [
            [-0.5, 4.0],
            [5.0, -0.5],
            [width - 39.0, 4.0],
            [5.0, height - 19.0],
        ] {
            let off = checks(&|_, m| m.at = at);
            assert_eq!(off.len(), 1, "{at:?}");
            assert!(!off[0].refused && off[0].text.contains("past the edge"));
            assert_eq!(off[0].kind, ModelCheckKind::PastEdge);
        }
        assert!(checks(&|_, m| m.at = [width - 40.0, height - 20.0]).is_empty());
        // No drawing, no models, nothing to say.
        let mut bare = sample();
        bare.design = None;
        assert!(bare.model_checks().is_empty());
    }

    /// An open line is kept as one, placed as the areas are, and is no area.
    #[test]
    fn an_open_line_round_trips_and_is_placed_apart_from_the_areas() {
        let mut project = sample();
        let design = project.design.as_mut().unwrap();
        design.regions.push(DesignRegion {
            open: true,
            id: 9,
            color: None,
            layer: 0,
            outer: vec![[10.0, 5.0], [20.0, 5.0]],
            holes: vec![],
            feature: None,
        });
        assert!(project.validate().is_ok());
        let text = project_to_file_json(&project);
        assert!(text.contains("\"open\": true"));
        assert_eq!(project_from_file_json(&text).unwrap(), project);

        let design = project.design.as_mut().unwrap();
        let ids: Vec<u32> = design.regions.iter().map(|r| r.id).collect();
        assert_eq!(design.placed_regions(&ids).len(), ids.len() - 1);
        assert_eq!(design.placed_lines(&ids), [vec![[10.0, 5.0], [20.0, 5.0]]]);
        // Mirrored and scaled as the areas are, its points in the order drawn.
        design.mirror = true;
        design.scale = 2.0;
        let width = design.width;
        assert_eq!(
            design.placed_lines(&[9]),
            [vec![
                [(width - 10.0) * 2.0, 10.0],
                [(width - 20.0) * 2.0, 10.0]
            ]]
        );
        assert!(design.placed_regions(&[9]).is_empty());

        // A line has two points or more, and no holes.
        let line = project.design.as_mut().unwrap().regions.last_mut().unwrap();
        line.outer.pop();
        assert!(project.validate().unwrap_err().contains("open line"));
        let line = project.design.as_mut().unwrap().regions.last_mut().unwrap();
        line.outer = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        line.holes = vec![vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]];
        assert!(project.validate().unwrap_err().contains("open line"));
    }

    /// A version 2 file said the material on every step: the stock takes
    /// that of the first operation that cuts it, else of the first inlay.
    #[test]
    fn a_version_2_stock_takes_the_material_its_steps_were_cut_in() {
        let v2 = include_str!("../tests/fixtures/project-v2.json");
        // Two inlays, the first in hardwood and the second in softwood.
        let soft_first = v2.replacen(
            "\"material\": \"hardwood\"",
            "\"material\": \"softwood\"",
            1,
        );
        assert_ne!(soft_first, v2);
        let project = project_from_file_json(&soft_first).unwrap();
        assert_eq!(project.base.material, Material::SOFTWOOD);
        let plain = project_from_file_json(v2).unwrap();
        assert_eq!(plain.base.material, Material::HARDWOOD);
        // Each inlay keeps its own for its plug.
        assert_eq!(plain.steps[1].material, Material::SOFTWOOD);
        assert_eq!(
            plain.cut_material(&plain.steps[1], false),
            &Material::HARDWOOD
        );
        assert_eq!(
            plain.cut_material(&plain.steps[1], true),
            &Material::SOFTWOOD
        );
    }

    #[test]
    fn a_step_can_change_numbers_of_a_tools_row() {
        let mut project = sample();
        let change = CutOverride {
            feed: Some(900.0),
            stepover: Some(1.0),
            ..Default::default()
        };
        let row = end_mill().cutting[0].clone();
        let run = change.apply(&row);
        assert_eq!((run.feed, run.stepover), (900.0, 1.0));
        assert_eq!(
            (run.rpm, run.plunge, run.stepdown),
            (row.rpm, row.plunge, row.stepdown)
        );
        project.steps[1]
            .cut_overrides
            .insert("t-endmill".into(), change);
        let read = project_from_file_json(&project_to_file_json(&project)).unwrap();
        assert_eq!(read, project);
        project.steps[1]
            .cut_overrides
            .get_mut("t-endmill")
            .unwrap()
            .feed = Some(0.0);
        assert!(project.validate().unwrap_err().contains("feed"));
    }

    /// Version 7 lets the stock say where its files' work origin is. A
    /// version 6 file has it at the bottom-left corner with Z0 on the top
    /// face, as it always was, and is written back as version 7 without it,
    /// the same but for the version.
    #[test]
    fn version_7_fixture_loads_and_is_what_version_6_becomes() {
        let text = include_str!("../tests/fixtures/project-v7.json");
        let project = project_from_file_json(text).unwrap();
        assert_eq!(project, before_9(sample()));
        assert!(text.contains("\"formatVersion\": 7"));
        assert!(!text.contains("\"origin\""));
        for (v6, v7) in [
            (
                include_str!("../tests/fixtures/project-v6.json"),
                text,
            ),
            (
                include_str!("../tests/fixtures/project-v6-model.json"),
                include_str!("../tests/fixtures/project-v7-model.json"),
            ),
            (
                include_str!("../tests/fixtures/project-v6-model-shapes.json"),
                include_str!("../tests/fixtures/project-v7-model-shapes.json"),
            ),
        ] {
            let old = project_from_file_json(v6).unwrap();
            assert_eq!(old.base.origin, WorkOrigin::default());
            assert_eq!(old, project_from_file_json(v7).unwrap());
            assert_eq!(
                v6.replace("\"formatVersion\": 6", "\"formatVersion\": 7").trim(),
                v7.trim()
            );
        }
    }

    /// Version 8 keeps a part's areas at flat heights on its outline. A
    /// version 7 file without them is written back the same but for the
    /// version; the fixtures load as the samples and are written back as
    /// they were.
    #[test]
    fn version_8_fixtures_load_and_are_what_version_7_becomes() {
        for (v8, sample, v7) in [
            (
                include_str!("../tests/fixtures/project-v8.json"),
                sample(),
                Some(include_str!("../tests/fixtures/project-v7.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v8-model.json"),
                sample_with_model(),
                Some(include_str!("../tests/fixtures/project-v7-model.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v8-model-shapes.json"),
                sample_with_outline_shapes(),
                None,
            ),
        ] {
            assert!(v8.contains("\"formatVersion\": 8"));
            let project = project_from_file_json(v8).unwrap();
            assert_eq!(project, before_9(sample));
            assert_eq!(project_to_file_json(&project).trim(), as_written_now(v8, 8).trim());
            if let Some(v7) = v7 {
                assert_eq!(v7.replace("\"formatVersion\": 7", "\"formatVersion\": 8").trim(), v8.trim());
            }
        }
        // A version 7 file with a part's areas: see the next test.
        let v7 = project_from_file_json(include_str!("../tests/fixtures/project-v7-model-shapes.json")).unwrap();
        assert_eq!(v7, before_9(sample_with_outline_shapes()));
        let text = include_str!("../tests/fixtures/project-v8-model-shapes.json");
        assert!(text.contains("\"areas\"") && !text.contains("openEdges"));
    }

    /// Version 10 keys the areas an outline keeps, and lets a pocket on the
    /// outline pick its levels. A version 9 file is the same but for its
    /// version, its areas without keys and its steps on every level; the
    /// fixtures load as the samples and are written back as they were. If
    /// this fails, an old project opens otherwise, or one with levels
    /// picked loses them.
    #[test]
    fn version_10_fixtures_load_and_are_what_version_9_becomes() {
        for (v10, sample, v9) in [
            (
                include_str!("../tests/fixtures/project-v10.json"),
                sample(),
                Some(include_str!("../tests/fixtures/project-v9.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v10-model.json"),
                sample_with_model(),
                Some(include_str!("../tests/fixtures/project-v9-model.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v10-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v9-model-shapes.json")),
            ),
            (include_str!("../tests/fixtures/project-v10-levels.json"), sample_with_level_ends(), None),
        ] {
            assert!(v10.contains("\"formatVersion\": 10"));
            let project = project_from_file_json(v10).unwrap();
            assert_eq!(project, sample);
            let now = keyed_as_written_now(v10, 10);
            assert_eq!(project_to_file_json(&project).trim(), now.trim());
            if let Some(v9) = v9 {
                assert_eq!(v9.replace("\"formatVersion\": 9", "\"formatVersion\": 10").trim(), v10.trim());
                assert_eq!(project_from_file_json(v9).unwrap(), sample);
            }
        }
        // A version 9 file's areas have no key, and its steps no levels.
        let v9 = project_from_file_json(include_str!("../tests/fixtures/project-v9-model-shapes.json")).unwrap();
        let outline = v9.design.as_ref().unwrap().regions.iter().find(|r| r.id == 13).unwrap();
        assert!(outline.feature.as_ref().unwrap().areas.iter().all(|a| a.key.is_empty()));
        assert!(v9.steps.iter().filter_map(|s| s.from_model.as_ref()).all(|t| t.levels.is_empty()));
        // The levels of the version 10 fixture, as written.
        let text = include_str!("../tests/fixtures/project-v10-levels.json");
        assert!(text.contains("\"key\": \"area@15.00,0.00,-7.00\""));
        assert!(text.contains("\"levels\": {"));
    }

    /// A step's levels: an entry with no keys is none, dropped as the file
    /// is read and never written; a key that is blank or too long is
    /// refused, as an area's key that is too long is. If this fails, a step
    /// with its last level taken off clears nothing or everything by
    /// chance, or a file holds a level no area can have.
    #[test]
    fn a_steps_levels_are_read_written_and_checked() {
        use serde_json::{json, Value};
        let p = sample_with_levels();
        let text = project_to_file_json(&p);
        let mut file: Value = serde_json::from_str(&text).unwrap();
        let tie = |file: &Value| file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == "m-levels").unwrap()["task"]["fromModel"].clone();
        assert_eq!(tie(&file)["levels"], json!({ "13": ["area@15.00,0.00,-7.00"] }));
        let at = file["project"]["steps"].as_array().unwrap().iter().position(|s| s["id"] == "m-levels").unwrap();
        file["project"]["steps"][at]["task"]["fromModel"]["levels"] = json!({ "13": [], "20": ["area@x"] });
        let read = project_from_file_json(&file.to_string()).unwrap();
        let levels = &read.steps[at].from_model.as_ref().unwrap().levels;
        assert_eq!(*levels, [(20, vec!["area@x".to_string()])].into());
        assert_eq!(read.steps[at].from_model.as_ref().unwrap().levels_of(13), None);
        file["project"]["steps"][at]["task"]["fromModel"]["levels"] = json!({ "13": [] });
        let read = project_from_file_json(&file.to_string()).unwrap();
        assert!(read.steps[at].from_model.as_ref().unwrap().levels.is_empty());
        assert!(!project_to_file_json(&read).contains("\"levels\""));
        // Made by the core with no keys, it is none too.
        let mut empty = p.clone();
        empty.steps[at].from_model.as_mut().unwrap().levels = [(13, Vec::new())].into();
        assert_eq!(empty.steps[at].from_model.as_ref().unwrap().levels_of(13), None);
        // Keys blank or too long, and too many.
        for (keys, ok) in [
            (vec![" ".to_string()], false),
            (vec!["k".repeat(256)], false),
            (vec!["k".repeat(255)], true),
            (vec!["k".to_string(); Feature::MOST_AREAS + 1], false),
        ] {
            let mut q = p.clone();
            q.steps[at].from_model.as_mut().unwrap().levels = [(13, keys)].into();
            assert_eq!(q.validate().is_ok(), ok);
        }
        let mut q = p.clone();
        let outline = q.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 13).unwrap();
        outline.feature.as_mut().unwrap().areas[0].key = "k".repeat(256);
        assert!(q.validate().unwrap_err().contains("key longer than 255"));
        // The step cuts the pocket's level alone, to its floor, 3 up, in a
        // stock 18 thick: from its top, 6 up, and 0.5 higher, which
        // m-pocket leaves on the floor its top is on.
        let step = p.steps.iter().find(|s| s.id == "m-levels").unwrap();
        let cuts = crate::heights::shape_cuts(&p, step).unwrap();
        assert_eq!((cuts[0].start, cuts[0].depth), (11.5, Some(15.0)));
    }

    /// A version 7 file's areas at flat heights, as its steps held them: if
    /// this fails, an old project opens with a step that lost its shapes,
    /// cuts what it did not, or no longer opens.
    #[test]
    fn a_version_7_files_areas_are_kept_by_their_outlines_and_their_steps_pocket_the_part() {
        use serde_json::{json, Value};
        let base: Value =
            serde_json::from_str(include_str!("../tests/fixtures/project-v7-model-shapes.json")).unwrap();
        let read = |file: &Value| project_from_file_json(&file.to_string()).unwrap();
        let ids = |p: &Project| -> Vec<u32> { p.design.as_ref().unwrap().regions.iter().map(|r| r.id).collect() };
        let step = |p: &Project, id: &str| p.steps.iter().find(|s| s.id == id).unwrap().clone();

        // As the fixture has it: the flat areas 10, 11 and the lost 16 go,
        // the way through 12 stays; the outline 13 keeps 10 and 11 cut to
        // it, 10 open, 11 below 10's floor.
        let p = read(&base);
        assert_eq!(ids(&p), [0, 1, 12, 13, 14, 15, 20, 21, 22]);
        let outline = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == 13).unwrap();
        let areas = &outline.feature.as_ref().unwrap().areas;
        assert_eq!(areas.len(), 2);
        assert!((areas[0].region().area() - 40.0 * 20.0).abs() < 1e-9);
        assert_eq!((areas[0].top, areas[0].floor, areas[0].open), (None, 6.0, true));
        assert!((areas[1].region().area() - 10.0 * 8.0).abs() < 1e-9);
        assert_eq!((areas[1].top, areas[1].floor, areas[1].open), (Some(6.0), 3.0, false));
        // The other part has no areas: its outline keeps none.
        let other = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == 20).unwrap();
        assert!(other.feature.as_ref().unwrap().areas.is_empty());
        // The pocket on 10, 11 and 12, kept inside: on the outline, once,
        // where 10 stood, and the way through; margin 0; what it was last
        // generated as kept for the way, and for the outline what 10 and
        // 11 were, together.
        let pocket = step(&p, "m-pocket");
        assert_eq!(pocket.region_ids, [13, 12]);
        let tie = pocket.from_model.as_ref().unwrap();
        assert_eq!((tie.leave, tie.margin), (0.5, 0.0));
        assert_eq!(tie.built, [(12, [14.5, 18.0]), (13, [0.0, 14.5])].into());
        // The pocket on the lost 16, closed: on the outline, and with no
        // ring, as it cut none, though the part has an open area.
        let lost = step(&p, "m-lost");
        assert_eq!(lost.region_ids, [13]);
        assert_eq!(lost.from_model.as_ref().unwrap().margin, 0.0);
        // The others as they were, with no margin written.
        assert_eq!(step(&p, "m-contour").region_ids, [13, 20]);
        assert_eq!(step(&p, "m-drill").region_ids, [14]);
        let text = project_to_file_json(&p);
        let file: Value = serde_json::from_str(&text).unwrap();
        for s in file["project"]["steps"].as_array().unwrap() {
            let has = s["task"].get("fromModel").and_then(|t| t.get("margin")).is_some();
            assert_eq!(has, s["id"] == "m-pocket" || s["id"] == "m-lost", "{}", s["id"]);
        }
        // A pocket let past the open edges that held only a closed area:
        // no ring either.
        let mut closed = base.clone();
        closed["project"]["steps"][2]["regionIds"] = json!([11]);
        closed["project"]["steps"][2]["task"]["fromModel"]["openEdges"] = json!("outside");
        let p = read(&closed);
        assert_eq!(step(&p, "m-pocket").region_ids, [13]);
        assert_eq!(step(&p, "m-pocket").from_model.unwrap().margin, 0.0);
        // A contour on the open area, let past its edges: the area stays,
        // and the contour runs out as far as it was written.
        let mut open_contour = base.clone();
        open_contour["project"]["steps"][3]["regionIds"] = json!([10]);
        let p = read(&open_contour);
        assert_eq!(step(&p, "m-contour").region_ids, [10]);
        assert_eq!(step(&p, "m-contour").from_model.unwrap().margin, 6.0);
        open_contour["project"]["design"]["regions"][2]["feature"]["open"] = json!(9.0);
        assert_eq!(step(&read(&open_contour), "m-contour").from_model.unwrap().margin, 9.0);

        // An open area written 8 mm into the waste: the step's margin.
        let mut wide = base.clone();
        wide["project"]["design"]["regions"][2]["feature"]["open"] = json!(8.0);
        wide["project"]["steps"][2]["task"]["fromModel"]
            .as_object_mut()
            .unwrap()
            .remove("openEdges");
        let p = read(&wide);
        assert_eq!(step(&p, "m-pocket").from_model.unwrap().margin, 8.0);
        assert_eq!(step(&p, "m-lost").from_model.unwrap().margin, 0.0);
        // One written by hand further than a margin may run: the most a
        // margin may be, and the file opens.
        wide["project"]["design"]["regions"][2]["feature"]["open"] = json!(2000.0);
        let p = read(&wide);
        assert_eq!(step(&p, "m-pocket").from_model.unwrap().margin, FromModel::MOST_MARGIN);

        // An area a contour holds stays a shape, and the contour on it; the
        // pocket that held it too is on the outline.
        let mut contoured = base.clone();
        contoured["project"]["steps"][3]["regionIds"] = json!([11, 13]);
        let p = read(&contoured);
        assert!(ids(&p).contains(&11) && !ids(&p).contains(&10));
        assert_eq!(step(&p, "m-contour").region_ids, [11, 13]);
        assert_eq!(step(&p, "m-pocket").region_ids, [13, 12]);

        // A part without its outline keeps its areas, and its steps them.
        let mut bare = base.clone();
        let regions = bare["project"]["design"]["regions"].as_array_mut().unwrap();
        regions.retain(|r| r["id"] != json!(13));
        for s in bare["project"]["steps"].as_array_mut().unwrap() {
            let ids: Vec<Value> = s["regionIds"].as_array().unwrap().iter().filter(|id| **id != json!(13)).cloned().collect();
            s["regionIds"] = json!(ids);
        }
        let p = read(&bare);
        assert!(ids(&p).contains(&10) && ids(&p).contains(&11) && ids(&p).contains(&16));
        assert_eq!(step(&p, "m-pocket").region_ids, [10, 11, 12]);
        assert_eq!(step(&p, "m-pocket").from_model.unwrap().margin, 0.0);

        // A step not tied to the model that holds a part's areas keeps them,
        // and they stay.
        let mut untied = base.clone();
        untied["project"]["steps"][2]["task"]
            .as_object_mut()
            .unwrap()
            .remove("fromModel");
        let p = read(&untied);
        assert_eq!(step(&p, "m-pocket").region_ids, [10, 11, 12]);
        assert_eq!(ids(&p), [0, 1, 10, 11, 12, 13, 14, 15, 20, 21, 22]);
        assert_eq!(step(&p, "m-lost").region_ids, [13]);
    }

    /// A version 7 file's areas of a lifted part, of a part of two bodies,
    /// and a round hole with a flat floor: if this fails, an old project's
    /// lifted part keeps areas that are its bottom, a body's areas go to
    /// the other's outline, or a hole is no longer drilled.
    #[test]
    fn a_version_7_files_lifted_parts_bodies_and_round_holes_are_kept() {
        use serde_json::{json, Value};
        let mut file: Value =
            serde_json::from_str(include_str!("../tests/fixtures/project-v7-model-shapes.json")).unwrap();
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| json!([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
        let area = |id: u64, model: u64, outer: Value, feature: Value| {
            let mut f = json!({ "model": model, "key": format!("area@{id}"), "kind": "area" });
            f.as_object_mut().unwrap().extend(feature.as_object().unwrap().clone());
            json!({ "id": id, "layer": 1, "outer": outer, "feature": f })
        };
        let regions = file["project"]["design"]["regions"].as_array_mut().unwrap();
        // The part lifted 1.5: an area 4 above the stock's bottom, one at its
        // own bottom, and one a twentieth of a hundredth above it, as flat
        // as `features` takes a floor to be.
        regions.push(area(30, 2, square(52.0, 6.0, 60.0, 14.0), json!({ "floor": 4.0, "top": 7.5 })));
        regions.push(area(31, 2, square(62.0, 6.0, 66.0, 10.0), json!({ "floor": 1.5 + 5e-5, "top": 7.5 })));
        regions.push(area(32, 2, square(52.0, 20.0, 60.0, 30.0), json!({ "floor": 1.5 + 5e-4, "top": 7.5 })));
        // A second body of the first part, its own outline and area.
        regions.push(json!({ "id": 40, "layer": 1, "outer": square(100.0, 4.0, 120.0, 24.0),
            "feature": { "model": 1, "key": "outline@body2", "kind": "outline", "floor": 0.0 } }));
        regions.push(area(41, 1, square(104.0, 8.0, 116.0, 20.0), json!({ "floor": 4.0, "top": 6.0 })));
        // A round hole with a flat floor in the first body.
        regions.push(area(42, 1, square(30.0, 14.0, 33.0, 17.0),
            json!({ "floor": 2.0, "top": 6.0, "hole": { "diameter": 3.0, "end": "flat" } })));
        let steps = file["project"]["steps"].as_array_mut().unwrap();
        steps[2]["regionIds"] = json!([11, 41, 42]);
        steps[6]["regionIds"] = json!([30, 31, 32]);
        let p = project_from_file_json(&file.to_string()).unwrap();
        let design = p.design.as_ref().unwrap();
        let ids: Vec<u32> = design.regions.iter().map(|r| r.id).collect();
        let areas = |id: u32| -> Vec<(f64, Option<f64>)> {
            let r = design.regions.iter().find(|r| r.id == id).unwrap();
            r.feature.as_ref().unwrap().areas.iter().map(|a| (a.floor, a.top)).collect()
        };
        let step = |id: &str| p.steps.iter().find(|s| s.id == id).unwrap();
        // The lifted part: 30 and 32 are its outline's, 31, at its bottom,
        // stays a shape and in its step.
        assert!(!ids.contains(&30) && ids.contains(&31) && !ids.contains(&32), "{ids:?}");
        assert_eq!(areas(20), [(4.0, Some(7.5)), (1.5 + 5e-4, Some(7.5))]);
        assert_eq!(step("m-lost").region_ids, [20, 31]);
        // Each body's areas are its own outline's, and the pocket is on both.
        assert!(!ids.contains(&41));
        assert_eq!(areas(40), [(4.0, Some(6.0))]);
        assert!(!areas(13).contains(&(4.0, Some(6.0))));
        // The round hole stays a shape, in its step, and is among the
        // outline's areas too, for the pocket to clear to its floor.
        assert!(ids.contains(&42));
        assert_eq!(step("m-pocket").region_ids, [13, 40, 42]);
        assert!(areas(13).contains(&(2.0, Some(6.0))));
        // It reads back as it was written.
        assert_eq!(project_from_file_json(&project_to_file_json(&p)).unwrap(), p);
    }

    /// The origin is written only as far as it is moved: each key at its
    /// usual value is left out, and the whole origin when all are.
    #[test]
    fn a_work_origin_is_written_only_where_it_is_moved() {
        let mut project = sample();
        let text = project_to_file_json(&project);
        assert!(!text.contains("\"origin\""));

        project.base.origin.x = OriginX::Right;
        project.base.origin.y = OriginY::Top;
        project.base.origin.z = OriginZ::Bed;
        let text = project_to_file_json(&project);
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            file["project"]["base"]["origin"],
            serde_json::json!({ "x": "right", "y": "top", "z": "bed" })
        );
        assert_eq!(project_from_file_json(&text).unwrap(), project);

        project.base.origin = WorkOrigin {
            x: OriginX::Middle,
            ..WorkOrigin::default()
        };
        let text = project_to_file_json(&project);
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            file["project"]["base"]["origin"],
            serde_json::json!({ "x": "middle" })
        );
        assert_eq!(project_from_file_json(&text).unwrap(), project);

        // A key that is missing takes its usual value; one the app does not
        // know is refused rather than guessed at.
        let given = text.replace("\"x\": \"middle\"", "\"y\": \"middle\"");
        let read = project_from_file_json(&given).unwrap();
        assert_eq!(
            read.base.origin,
            WorkOrigin {
                y: OriginY::Middle,
                ..WorkOrigin::default()
            }
        );
        let empty = text.replace("\"x\": \"middle\"", "");
        assert_eq!(
            project_from_file_json(&empty).unwrap().base.origin,
            WorkOrigin::default()
        );
        let unknown = text.replace("\"middle\"", "\"centre\"");
        assert!(project_from_file_json(&unknown).is_err());
    }

    /// Where the file's zero lies on a board, in its own frame, to the micrometre.
    #[test]
    fn a_work_origin_lies_on_the_board_it_names() {
        let at = |x, y, z| WorkOrigin { x, y, z }.offset(200.0, 100.0, 18.0);
        assert_eq!(at(OriginX::Left, OriginY::Bottom, OriginZ::Top), [0.0, 0.0, 0.0]);
        assert_eq!(at(OriginX::Right, OriginY::Top, OriginZ::Bed), [200.0, 100.0, -18.0]);
        assert_eq!(at(OriginX::Middle, OriginY::Middle, OriginZ::Top), [100.0, 50.0, 0.0]);
        assert_eq!(at(OriginX::Left, OriginY::Top, OriginZ::Bed), [0.0, 100.0, -18.0]);
        let middle = WorkOrigin {
            x: OriginX::Middle,
            y: OriginY::Middle,
            z: OriginZ::Top,
        };
        assert_eq!(middle.offset(100.0005, 33.3334, 6.0), [50.0, 16.667, 0.0]);
    }

    /// A project whose materials ramp at angles of their own, and a step
    /// whose own setup ramps at its own angle everywhere.
    fn sample_with_ramp_angles() -> Project {
        let mut project = sample();
        project.ramp_angles = BTreeMap::from([("hardwood".into(), 7.5), ("brass".into(), 1.5)]);
        project.steps[1].setup = Some(Setup {
            ramp_angle: 3.0,
            ramp_by_material: false,
            ..Setup::default()
        });
        project
    }

    /// Version 9 lets each file ramp at the angle of the material it cuts.
    /// The fixtures load as the samples and are written back as they were; a
    /// version 8 file ramps at its own angle everywhere, as it did.
    #[test]
    fn version_9_fixtures_load_and_are_what_version_8_becomes() {
        // Written again, but for the version, as it was.
        let v9_now = |text: &str| {
            text.replace("\"formatVersion\": 9", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"))
        };
        for (v9, sample, v8) in [
            (
                include_str!("../tests/fixtures/project-v9.json"),
                sample(),
                Some(include_str!("../tests/fixtures/project-v8.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v9-model.json"),
                sample_with_model(),
                Some(include_str!("../tests/fixtures/project-v8-model.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v9-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v8-model-shapes.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v9-ramps.json"),
                sample_with_ramp_angles(),
                None,
            ),
        ] {
            assert!(v9.contains("\"formatVersion\": 9"));
            let project = project_from_file_json(v9).unwrap();
            assert_eq!(project, sample);
            assert!(project.setup.ramp_by_material);
            assert_eq!(project_to_file_json(&project).trim(), v9_now(v9).trim());
            if let Some(v8) = v8 {
                let old = project_from_file_json(v8).unwrap();
                assert!(!old.setup.ramp_by_material);
                assert_eq!(old, before_9(sample));
                // Said to ramp by material again, it is the new file.
                let mut again = old;
                again.setup.ramp_by_material = true;
                assert_eq!(project_to_file_json(&again).trim(), v9_now(v9).trim());
            }
        }
        let text = include_str!("../tests/fixtures/project-v9-ramps.json");
        assert!(text.contains("\"rampAngles\": {\n      \"brass\": 1.5,\n      \"hardwood\": 7.5\n    }"), "{text}");
        // Without angles, the file does not name them.
        assert!(!include_str!("../tests/fixtures/project-v9.json").contains("rampAngles"));
    }

    /// Version 11: a facing says where its tool stops. Its fixtures load as
    /// the samples and are written back as they were, and are what a version
    /// 10 file becomes; an older facing, which has no stop, stops on the
    /// edge. The one test of this version, with its migration and fixtures.
    #[test]
    fn version_11_fixtures_load_and_are_what_version_10_becomes() {
        for (v11, sample, v10) in [
            (
                include_str!("../tests/fixtures/project-v11.json"),
                sample(),
                include_str!("../tests/fixtures/project-v10.json"),
            ),
            (
                include_str!("../tests/fixtures/project-v11-model.json"),
                sample_with_model(),
                include_str!("../tests/fixtures/project-v10-model.json"),
            ),
            (
                include_str!("../tests/fixtures/project-v11-model-shapes.json"),
                sample_with_outline_shapes(),
                include_str!("../tests/fixtures/project-v10-model-shapes.json"),
            ),
            (
                include_str!("../tests/fixtures/project-v11-levels.json"),
                sample_with_level_ends(),
                include_str!("../tests/fixtures/project-v10-levels.json"),
            ),
        ] {
            assert!(v11.contains("\"formatVersion\": 11"));
            let project = project_from_file_json(v11).unwrap();
            assert_eq!(project, sample);
            // Written back as the current version, the same but for that.
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v11, 11).trim()
            );
            assert_eq!(project_from_file_json(v10).unwrap(), sample);
            assert_eq!(v10.replace("\"formatVersion\": 10", "\"formatVersion\": 11").trim(), v11.trim());
        }
        // An older facing opens as stopping on the edge, and is written as the current version.
        let mut file: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/project-v10.json")).unwrap();
        file["project"]["steps"][0]["task"] = serde_json::json!({
            "type": "facing", "above": 0.0, "depth": 0.5, "margin": 2.0, "pattern": "raster", "toolId": null
        });
        let read = project_from_file_json(&file.to_string()).unwrap();
        assert!(matches!(
            read.steps[0].task,
            Task::Facing { stop: FacingStop::Edge, stop_past, .. } if stop_past == 0.0
        ));
        let text = project_to_file_json(&read);
        assert!(text.contains(&format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}")) && !text.contains("\"stop"), "{text}");
    }

    /// A contour and a flat inlay with tabs put where they are wanted and
    /// stretches kept free of them.
    pub(crate) fn sample_with_placed_tabs() -> Project {
        let mut project = sample();
        if let Task::Flat {
            tabs_at, tabs_free, ..
        } = &mut project.steps[1].task
        {
            *tabs_at = vec![TabAt { shape: 1, ring: 0, at: 1.25 }];
            *tabs_free = vec![TabFree {
                shape: 1,
                ring: 0,
                from: 2.5,
                to: 0.5,
            }];
        }
        let mut contour = project.steps[1].clone();
        contour.id = "op1".into();
        contour.name = "Cut out".into();
        contour.region_ids = vec![0];
        contour.task = Task::Contour {
            side: Side::Outside,
            depth: None,
            start_depth: 0.0,
            tabs: true,
            tool_id: Some("t-endmill".into()),
            tabs_by: TabsBy::Hand,
            tabs_at: vec![TabAt { shape: 0, ring: 0, at: 0.5 }, TabAt { shape: 0, ring: 0, at: 2.0 }],
            tabs_free: vec![TabFree {
                shape: 0,
                ring: 0,
                from: 3.0,
                to: 3.0,
            }],
        };
        project.steps.push(contour);
        project
    }

    /// Version 12 lets a contour and a flat inlay put tabs where they are
    /// wanted and keep stretches free of them. The fixtures load as the
    /// samples and are written back as they were; a version 11 file is
    /// written back the same but for the version, and cuts as it did. The
    /// one test of this version, with its migration and fixtures.
    #[test]
    fn version_12_fixtures_load_and_are_what_version_11_becomes() {
        for (v12, sample, v11) in [
            (
                include_str!("../tests/fixtures/project-v12.json"),
                sample(),
                Some(include_str!("../tests/fixtures/project-v11.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v12-model.json"),
                sample_with_model(),
                Some(include_str!("../tests/fixtures/project-v11-model.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v12-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v11-model-shapes.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v12-levels.json"),
                sample_with_level_ends(),
                Some(include_str!("../tests/fixtures/project-v11-levels.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v12-tabs.json"),
                sample_with_placed_tabs(),
                None,
            ),
        ] {
            assert!(v12.contains("\"formatVersion\": 12"));
            let project = project_from_file_json(v12).unwrap();
            assert_eq!(project, sample);
            // Written back as the current version, the same but for that.
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v12, 12).trim()
            );
            if let Some(v11) = v11 {
                assert_eq!(v11.replace("\"formatVersion\": 11", "\"formatVersion\": 12").trim(), v12.trim());
                assert_eq!(project_from_file_json(v11).unwrap(), sample);
                assert!(!v12.contains("tabsAt") && !v12.contains("tabsFree") && !v12.contains("tabsBy"));
            }
        }
        let text = include_str!("../tests/fixtures/project-v12-tabs.json");
        assert!(text.contains("\"tabsAt\": [\n            {\n              \"at\": 1.25,\n              \"shape\": 1\n            }\n          ]"), "{text}");
        assert!(text.contains("\"tabsFree\": [\n            {\n              \"from\": 2.5,\n              \"shape\": 1,\n              \"to\": 0.5\n            }\n          ]"), "{text}");
    }

    /// A contour with a tab put on the hole of its shape, and a stretch of
    /// the hole kept free, beside those on the outer outline.
    pub(crate) fn sample_with_hole_tabs() -> Project {
        let mut project = sample_with_placed_tabs();
        if let Task::Contour {
            tabs_at, tabs_free, ..
        } = &mut project.steps[2].task
        {
            tabs_at.push(TabAt { shape: 0, ring: 1, at: 2.5 });
            tabs_free.push(TabFree {
                shape: 0,
                ring: 1,
                from: 0.0,
                to: 1.0,
            });
        }
        project
    }

    /// Version 13 lets a tab be put on, and a stretch kept free along, a
    /// hole of a shape (`ring`). The fixtures load as the samples and are
    /// written back as they were; a version 12 file is written back the
    /// same but for the version, and every place in it stays on the outer
    /// outline. The one test of this version, with its migration and
    /// fixtures: to renumber it, rename the fixtures and the numbers here.
    #[test]
    fn version_13_fixtures_load_and_are_what_version_12_becomes() {
        for (v13, sample, v12) in [
            (
                include_str!("../tests/fixtures/project-v13.json"),
                sample(),
                Some(include_str!("../tests/fixtures/project-v12.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v13-model.json"),
                sample_with_model(),
                Some(include_str!("../tests/fixtures/project-v12-model.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v13-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v12-model-shapes.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v13-levels.json"),
                sample_with_level_ends(),
                Some(include_str!("../tests/fixtures/project-v12-levels.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v13-tabs.json"),
                sample_with_placed_tabs(),
                Some(include_str!("../tests/fixtures/project-v12-tabs.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v13-hole-tabs.json"),
                sample_with_hole_tabs(),
                None,
            ),
        ] {
            assert!(v13.contains("\"formatVersion\": 13"));
            let project = project_from_file_json(v13).unwrap();
            assert_eq!(project, sample);
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v13, 13).trim()
            );
            if let Some(v12) = v12 {
                assert_eq!(v12.replace("\"formatVersion\": 12", "\"formatVersion\": 13").trim(), v13.trim());
                assert_eq!(project_from_file_json(v12).unwrap(), sample);
                assert!(!v13.contains("\"ring\""));
            }
        }
        // Only the places on the hole say their ring; those on the outer
        // outline are written as before.
        let text = include_str!("../tests/fixtures/project-v13-hole-tabs.json");
        assert_eq!(text.matches("\"ring\": 1").count(), 2, "{text}");
        assert!(!text.contains("\"ring\": 0"), "{text}");
        // A place read without a ring is on the outer outline.
        let read = project_from_file_json(include_str!("../tests/fixtures/project-v12-tabs.json")).unwrap();
        let (at, _) = read.steps[2].task.placed_tabs();
        assert!(at.iter().all(|t| t.ring == 0));
        // A ring must be a whole number, 0 or more.
        for bad in ["-1", "1.5", "\"1\""] {
            let text = text.replacen("\"ring\": 1", &format!("\"ring\": {bad}"), 1);
            assert!(project_from_file_json(&text).is_err(), "{bad}");
        }
    }

    /// A contour that takes its depths from the part with a depth typed for
    /// two of its shapes: the outline, which the part has right through, cut
    /// short of the bottom, and the lifted part's outline cut right through,
    /// past the bottom.
    pub(crate) fn sample_with_depths() -> Project {
        let mut project = sample_with_outline_shapes();
        let contour = project.steps.iter_mut().find(|s| s.id == "m-contour").unwrap();
        contour.from_model.as_mut().unwrap().depths = [(13, 16.5), (20, 18.5)].into();
        project
    }

    /// Version 14 lets a depth be typed for a shape of a step that takes its
    /// depths from the part (`fromModel.depths`). The fixtures load as the
    /// samples and are written back as they were; a version 13 file is
    /// written back the same but for the version, and every shape in it is
    /// cut as the part has it. The one test of this version, with its
    /// migration and fixtures: to renumber it, rename the fixtures and the
    /// numbers here.
    #[test]
    fn version_14_fixtures_load_and_are_what_version_13_becomes() {
        for (v14, sample, v13) in [
            (
                include_str!("../tests/fixtures/project-v14.json"),
                sample(),
                Some(include_str!("../tests/fixtures/project-v13.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v14-model.json"),
                sample_with_model(),
                Some(include_str!("../tests/fixtures/project-v13-model.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v14-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v13-model-shapes.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v14-levels.json"),
                sample_with_level_ends(),
                Some(include_str!("../tests/fixtures/project-v13-levels.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v14-tabs.json"),
                sample_with_placed_tabs(),
                Some(include_str!("../tests/fixtures/project-v13-tabs.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v14-hole-tabs.json"),
                sample_with_hole_tabs(),
                Some(include_str!("../tests/fixtures/project-v13-hole-tabs.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v14-depths.json"),
                sample_with_depths(),
                None,
            ),
        ] {
            assert!(v14.contains("\"formatVersion\": 14"));
            let project = project_from_file_json(v14).unwrap();
            assert_eq!(project, sample);
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v14, 14).trim()
            );
            if let Some(v13) = v13 {
                assert_eq!(v13.replace("\"formatVersion\": 13", "\"formatVersion\": 14").trim(), v14.trim());
                assert_eq!(project_from_file_json(v13).unwrap(), sample);
                assert!(!v14.contains("\"depths\""));
            }
        }
        // Only the steps with a depth typed write one, by shape id.
        let text = include_str!("../tests/fixtures/project-v14-depths.json");
        assert_eq!(text.matches("\"depths\"").count(), 1, "{text}");
        assert!(text.contains("\"depths\": {
              \"13\": 16.5,
              \"20\": 18.5
            }"), "{text}");
        // A depth must be a number above 0.
        for bad in ["0.0", "-1.0", "\"16\""] {
            let text = text.replacen("\"13\": 16.5", &format!("\"13\": {bad}"), 1);
            assert!(project_from_file_json(&text).is_err(), "{bad}");
        }
        // A file whose stock was made thinner since still opens: the build
        // says what is too deep.
        let mut thin = sample_with_depths();
        thin.base.thickness = 10.0;
        assert_eq!(project_from_file_json(&project_to_file_json(&thin)).unwrap(), thin);
    }

    /// A chamfer with a bevel's width typed for its edge, wider than the part
    /// has it, and a drilling with a depth typed for its hole.
    pub(crate) fn sample_with_widths() -> Project {
        let mut project = sample_with_outline_shapes();
        let chamfer = project.steps.iter_mut().find(|s| s.id == "m-chamfer").unwrap();
        chamfer.from_model.as_mut().unwrap().widths = [(15, 1.25)].into();
        let drill = project.steps.iter_mut().find(|s| s.id == "m-drill").unwrap();
        drill.from_model.as_mut().unwrap().depths = [(14, 16.6)].into();
        project
    }

    /// [`sample_with_widths`] as the app writes it from version 16: a plain
    /// edge of the first part (17), round the rim of the hole right through
    /// the pocket's floor, in the chamfer with the bevel round the part's
    /// top, a width typed for it. The version 16 fixture of plain edges.
    pub(crate) fn sample_with_plain_edges() -> Project {
        let mut project = sample_with_widths();
        let design = project.design.as_mut().unwrap();
        let mut rim = design.regions.iter().find(|r| r.id == 12).unwrap().clone();
        rim.id = 17;
        let feature = rim.feature.as_mut().unwrap();
        feature.key = "edge@15.00,3.00,-12.00/plain-in".into();
        feature.kind = FeatureKind::Edge;
        (feature.top, feature.floor, feature.hole) = (Some(3.0), 3.0, None);
        feature.edge = Some(EdgeShape { side: Side::Inside, width: 0.0, angle: None, radius: None, along: None });
        design.regions.push(rim);
        let chamfer = project.steps.iter_mut().find(|s| s.id == "m-chamfer").unwrap();
        chamfer.region_ids = vec![15, 17];
        chamfer.from_model.as_mut().unwrap().widths.insert(17, 0.8);
        project
    }

    /// Version 16 lets a chamfer that takes its numbers from the part hold a
    /// plain edge. The fixtures load as the samples and are written back as
    /// they were; a version 15 file is written back the same but for the
    /// version. The one test of this version, with its migration and
    /// fixtures: to renumber it, rename the fixtures and the numbers here.
    #[test]
    fn version_16_fixtures_load_and_are_what_version_15_becomes() {
        for (v16, sample, v15) in [
            (include_str!("../tests/fixtures/project-v16.json"), sample(), Some(include_str!("../tests/fixtures/project-v15.json"))),
            (include_str!("../tests/fixtures/project-v16-model.json"), sample_with_model(), Some(include_str!("../tests/fixtures/project-v15-model.json"))),
            (
                include_str!("../tests/fixtures/project-v16-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v15-model-shapes.json")),
            ),
            (include_str!("../tests/fixtures/project-v16-levels.json"), sample_with_level_ends(), Some(include_str!("../tests/fixtures/project-v15-levels.json"))),
            (include_str!("../tests/fixtures/project-v16-tabs.json"), sample_with_placed_tabs(), Some(include_str!("../tests/fixtures/project-v15-tabs.json"))),
            (
                include_str!("../tests/fixtures/project-v16-hole-tabs.json"),
                sample_with_hole_tabs(),
                Some(include_str!("../tests/fixtures/project-v15-hole-tabs.json")),
            ),
            (include_str!("../tests/fixtures/project-v16-depths.json"), sample_with_depths(), Some(include_str!("../tests/fixtures/project-v15-depths.json"))),
            (include_str!("../tests/fixtures/project-v16-widths.json"), sample_with_widths(), Some(include_str!("../tests/fixtures/project-v15-widths.json"))),
            (include_str!("../tests/fixtures/project-v16-plain-edges.json"), sample_with_plain_edges(), None),
        ] {
            assert!(v16.contains("\"formatVersion\": 16"));
            let project = project_from_file_json(v16).unwrap();
            assert_eq!(project, sample);
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v16, 16).trim()
            );
            if let Some(v15) = v15 {
                assert_eq!(v15.replace("\"formatVersion\": 15", "\"formatVersion\": 16").trim(), v16.trim());
                assert_eq!(project_from_file_json(v15).unwrap(), sample);
                assert!(!v16.contains("plain-"));
            }
        }
        // The plain edge as the file has it: no width, angle or radius of
        // its own, its top and floor one, and its width typed in the chamfer.
        let text = include_str!("../tests/fixtures/project-v16-plain-edges.json");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let rim = file["project"]["design"]["regions"].as_array().unwrap().iter().find(|r| r["id"] == 17).unwrap();
        assert_eq!(rim["feature"]["edge"], serde_json::json!({ "side": "inside", "width": 0.0 }));
        assert_eq!((rim["feature"]["top"].clone(), rim["feature"]["floor"].clone()), (serde_json::json!(3.0), serde_json::json!(3.0)));
        let chamfer = file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == "m-chamfer").unwrap();
        assert_eq!(chamfer["task"]["fromModel"]["widths"], serde_json::json!({ "15": 1.25, "17": 0.8 }));
        // And it is cut so.
        let project = project_from_file_json(text).unwrap();
        let step = project.steps.iter().find(|s| s.id == "m-chamfer").unwrap();
        let cuts = crate::heights::shape_cuts(&project, step).unwrap();
        assert_eq!((cuts[1].shape, cuts[1].width, cuts[1].width_from), (17, Some(0.8), Some(crate::heights::WidthFrom::Row)));
    }

    /// A version 15 file written while a contour took a plain edge, before
    /// only a chamfer did, opens: its contour and pocket that take their
    /// numbers from the part let go of the plain edge, with all they held of
    /// it, and cut as they did; the chamfer's plain edge and its width stay.
    #[test]
    fn a_version_15_contour_or_pocket_lets_go_of_its_plain_edges() {
        use serde_json::json;
        let text = include_str!("../tests/fixtures/project-v16-plain-edges.json").replace("\"formatVersion\": 16", "\"formatVersion\": 15");
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        for step in file["project"]["steps"].as_array_mut().unwrap() {
            match step["id"].as_str().unwrap() {
                "m-contour" => {
                    step["regionIds"] = json!([13, 17, 20]);
                    step["task"]["fromModel"] = json!({ "depths": { "17": 5.0 }, "built": { "17": [3.0, 5.0] } });
                    step["task"]["tabsAt"] = json!([{ "shape": 17, "at": 0.5 }]);
                    step["task"]["tabsFree"] = json!([{ "shape": 17, "from": 0.1, "to": 0.2 }]);
                }
                "m-pocket" => {
                    step["regionIds"] = json!([17, 13, 12]);
                    step["task"]["fromModel"]["levels"] = json!({ "17": ["level"] });
                    step["task"]["fromModel"]["widths"] = json!({ "17": 1.0 });
                    step["task"]["fromModel"]["built"]["17"] = json!([3.0, 3.0]);
                }
                _ => {}
            }
        }
        let older = serde_json::to_string_pretty(&file).unwrap();
        // Read as it was, the contour would be refused for the plain edge.
        let as_it_was: Project = serde_json::from_value(file["project"].clone()).unwrap();
        let contour = as_it_was.steps.iter().find(|s| s.id == "m-contour").unwrap();
        assert!(crate::heights::shape_cuts(&as_it_was, contour).unwrap_err().iter().any(|e| e.contains("Shape 17 is a plain edge")));

        let project = project_from_file_json(&older).unwrap();
        assert_eq!(project, sample_with_plain_edges());
        let chamfer = project.steps.iter().find(|s| s.id == "m-chamfer").unwrap();
        assert_eq!(chamfer.region_ids, vec![15, 17]);
        for id in ["m-contour", "m-pocket"] {
            crate::heights::shape_cuts(&project, project.steps.iter().find(|s| s.id == id).unwrap()).unwrap();
        }
        // A file with no plain edge is left as it was but for its version.
        let none = include_str!("../tests/fixtures/project-v15-widths.json");
        assert_eq!(
            plain_edges(serde_json::from_str(none).unwrap()).unwrap(),
            serde_json::from_str::<serde_json::Value>(&none.replace("\"formatVersion\": 15", "\"formatVersion\": 16")).unwrap()
        );
    }

    /// [`sample_with_plain_edges`] as the app writes it from version 17: a
    /// bevel of the first part along part of its outline only (18), 1.5 wide
    /// on the ring of the bevel all round (15), from the place 3 round past
    /// the last point to the place 1, in the chamfer with the others. The
    /// version 17 fixture of edges along part of a rim.
    pub(crate) fn sample_with_partial_edges() -> Project {
        let mut project = sample_with_plain_edges();
        let design = project.design.as_mut().unwrap();
        let mut part = design.regions.iter().find(|r| r.id == 15).unwrap().clone();
        part.id = 18;
        let feature = part.feature.as_mut().unwrap();
        feature.key = "edge@20.00,1.00,-10.00/w1.50".into();
        feature.floor = feature.top.unwrap() - 1.5;
        feature.edge = Some(EdgeShape {
            side: Side::Outside,
            width: 1.5,
            angle: Some(45.0),
            radius: None,
            along: Some(Along { from: 3.0, to: 1.0 }),
        });
        design.regions.push(part);
        let chamfer = project.steps.iter_mut().find(|s| s.id == "m-chamfer").unwrap();
        chamfer.region_ids = vec![15, 17, 18];
        project
    }

    /// Version 17 lets a part's edge be a bevel or a rounding along part of
    /// its rim (`feature.edge.along`). The fixtures load as the samples and
    /// are written back as they were; a version 16 file is written back the
    /// same but for the version.
    #[test]
    fn version_17_fixtures_load_and_are_what_version_16_becomes() {
        for (v17, sample, v16) in [
            (include_str!("../tests/fixtures/project-v17.json"), sample(), Some(include_str!("../tests/fixtures/project-v16.json"))),
            (include_str!("../tests/fixtures/project-v17-model.json"), sample_with_model(), Some(include_str!("../tests/fixtures/project-v16-model.json"))),
            (
                include_str!("../tests/fixtures/project-v17-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v16-model-shapes.json")),
            ),
            (include_str!("../tests/fixtures/project-v17-levels.json"), sample_with_level_ends(), Some(include_str!("../tests/fixtures/project-v16-levels.json"))),
            (include_str!("../tests/fixtures/project-v17-tabs.json"), sample_with_placed_tabs(), Some(include_str!("../tests/fixtures/project-v16-tabs.json"))),
            (
                include_str!("../tests/fixtures/project-v17-hole-tabs.json"),
                sample_with_hole_tabs(),
                Some(include_str!("../tests/fixtures/project-v16-hole-tabs.json")),
            ),
            (include_str!("../tests/fixtures/project-v17-depths.json"), sample_with_depths(), Some(include_str!("../tests/fixtures/project-v16-depths.json"))),
            (include_str!("../tests/fixtures/project-v17-widths.json"), sample_with_widths(), Some(include_str!("../tests/fixtures/project-v16-widths.json"))),
            (
                include_str!("../tests/fixtures/project-v17-plain-edges.json"),
                sample_with_plain_edges(),
                Some(include_str!("../tests/fixtures/project-v16-plain-edges.json")),
            ),
            (include_str!("../tests/fixtures/project-v17-partial-edges.json"), sample_with_partial_edges(), None),
        ] {
            assert!(v17.contains("\"formatVersion\": 17"));
            let project = project_from_file_json(v17).unwrap();
            assert_eq!(project, sample);
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v17, 17).trim()
            );
            if let Some(v16) = v16 {
                assert_eq!(v16.replace("\"formatVersion\": 16", "\"formatVersion\": 17").trim(), v17.trim());
                assert_eq!(project_from_file_json(v16).unwrap(), sample);
                assert!(!v17.contains("\"along\""));
            }
        }
        // The stretch as the file has it, and only on the edge along part of
        // its rim.
        let text = include_str!("../tests/fixtures/project-v17-partial-edges.json");
        assert_eq!(text.matches("\"along\"").count(), 1, "{text}");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let part = file["project"]["design"]["regions"].as_array().unwrap().iter().find(|r| r["id"] == 18).unwrap();
        assert_eq!(
            part["feature"]["edge"],
            serde_json::json!({ "side": "outside", "width": 1.5, "angle": 45.0, "along": { "from": 3.0, "to": 1.0 } })
        );
        // A chamfer takes it.
        let project = project_from_file_json(text).unwrap();
        let step = project.steps.iter().find(|s| s.id == "m-chamfer").unwrap();
        let cuts = crate::heights::shape_cuts(&project, step).unwrap();
        assert_eq!((cuts[2].shape, cuts[2].width), (18, Some(1.5)));
        // What a stretch may not be.
        for (bad, said) in [
            ("{ \"from\": 2.0, \"to\": 2.0 }", "an edge all round has none"),
            ("{ \"from\": -0.5, \"to\": 1.0 }", "0 or more"),
            ("{ \"from\": 3.0, \"to\": 4.0 }", "each must be less than 4"),
            ("{ \"from\": 1.0 }", "missing field"),
        ] {
            let text = text.replace("{\n                \"from\": 3.0,\n                \"to\": 1.0\n              }", bad);
            assert!(text.contains(bad), "{bad}");
            match project_from_file_json(&text) {
                Err(FileError::Invalid(e)) => assert!(e.contains(said), "{bad}: {e}"),
                Err(e) => assert!(format!("{e:?}").contains(said), "{bad}: {e:?}"),
                Ok(_) => panic!("{bad} was taken"),
            }
        }
        // Never of a plain edge.
        let mut plain = sample_with_partial_edges();
        let rim = plain.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 17).unwrap();
        rim.feature.as_mut().unwrap().edge.as_mut().unwrap().along = Some(Along { from: 0.0, to: 1.0 });
        assert!(plain.validate().unwrap_err().contains("a plain edge goes all round its ring"));
    }

    /// [`sample_with_plain_edges`] as the app writes it from version 18: a
    /// pocket on the first part's outline (13) that clears down to the
    /// part, with material left on it, a start and a greatest depth. The
    /// version 18 fixture of clearing down to the part, and what tests of
    /// such a pocket are written on.
    pub(crate) fn sample_with_to_model() -> Project {
        let mut project = sample_with_plain_edges();
        let pocket = project.steps.iter().find(|s| s.id == "m-lost").unwrap().clone();
        project.steps.push(Step {
            id: "m-to-model".into(),
            name: "Down to the part".into(),
            from_model: Some(FromModel {
                to_model: Some(ToModel { allowance: 0.3, start: 2.0, deepest: Some(12.0) }),
                ..FromModel::default()
            }),
            ..pocket
        });
        project
    }

    /// Version 18 lets a pocket on a part's outline clear down to the part
    /// (`fromModel.toModel`). The fixtures load as the samples and are
    /// written back as they were; a version 17 file, and a version 16 one
    /// where there is one, is written back the same but for the version. The
    /// one test of this version, with its migration and fixtures: to
    /// renumber it, rename the fixtures and the numbers here.
    #[test]
    fn version_18_fixtures_load_and_are_what_version_17_becomes() {
        macro_rules! fixture {
            ($v:literal, $name:literal) => {
                include_str!(concat!("../tests/fixtures/project-v", $v, $name, ".json"))
            };
        }
        macro_rules! older {
            ($name:literal) => {
                (Some(fixture!("17", $name)), Some(fixture!("16", $name)))
            };
        }
        for (v18, sample, (v17, v16)) in [
            (fixture!("18", ""), sample(), older!("")),
            (fixture!("18", "-model"), sample_with_model(), older!("-model")),
            (fixture!("18", "-model-shapes"), sample_with_outline_shapes(), older!("-model-shapes")),
            (fixture!("18", "-levels"), sample_with_level_ends(), older!("-levels")),
            (fixture!("18", "-tabs"), sample_with_placed_tabs(), older!("-tabs")),
            (fixture!("18", "-hole-tabs"), sample_with_hole_tabs(), older!("-hole-tabs")),
            (fixture!("18", "-depths"), sample_with_depths(), older!("-depths")),
            (fixture!("18", "-widths"), sample_with_widths(), older!("-widths")),
            (fixture!("18", "-plain-edges"), sample_with_plain_edges(), older!("-plain-edges")),
            (fixture!("18", "-partial-edges"), sample_with_partial_edges(), (Some(fixture!("17", "-partial-edges")), None)),
            (fixture!("18", "-to-model"), sample_with_to_model(), (None, None)),
        ] {
            assert!(v18.contains("\"formatVersion\": 18"));
            let project = project_from_file_json(v18).unwrap();
            assert_eq!(project, sample);
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v18, 18).trim()
            );
            for (older, version) in [(v17, 17), (v16, 16)] {
                let Some(older) = older else { continue };
                assert_eq!(
                    older.replace(&format!("\"formatVersion\": {version}"), "\"formatVersion\": 18").trim(),
                    v18.trim()
                );
                assert_eq!(project_from_file_json(older).unwrap(), sample);
                assert!(!v18.contains("toModel"));
            }
        }
        // The pocket as the file has it, every number written.
        let text = include_str!("../tests/fixtures/project-v18-to-model.json");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let pocket = file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == "m-to-model").unwrap();
        assert_eq!(
            pocket["task"]["fromModel"],
            serde_json::json!({ "toModel": { "allowance": 0.3, "start": 2.0, "deepest": 12.0 } })
        );
    }

    /// Version 19 lets a start be typed for a shape (`fromModel.starts`) and
    /// both ends for a level of an outline (`fromModel.levelCuts`), and says
    /// by them what was left above the floors (`fromModel.leave`). The
    /// fixtures load as the samples and are written back the same but for
    /// the version; a version 18 file becomes the same. `leave` stays where the outline's
    /// areas have no keys. The one test of this version's fixtures: to
    /// renumber it, rename the fixtures and the numbers here.
    #[test]
    fn version_19_fixtures_load_and_are_what_version_18_becomes() {
        macro_rules! both {
            ($name:literal) => {
                (
                    include_str!(concat!("../tests/fixtures/project-v19", $name, ".json")),
                    Some(include_str!(concat!("../tests/fixtures/project-v18", $name, ".json"))),
                )
            };
        }
        for ((v19, v18), sample) in [
            (both!(""), sample()),
            (both!("-model"), sample_with_model()),
            (both!("-model-shapes"), sample_with_outline_shapes()),
            (both!("-levels"), sample_with_level_ends()),
            (both!("-tabs"), sample_with_placed_tabs()),
            (both!("-hole-tabs"), sample_with_hole_tabs()),
            (both!("-depths"), sample_with_depths()),
            (both!("-widths"), sample_with_widths()),
            (both!("-plain-edges"), sample_with_plain_edges()),
            (both!("-partial-edges"), sample_with_partial_edges()),
            (both!("-to-model"), sample_with_to_model()),
            ((include_str!("../tests/fixtures/project-v19-typed-ends.json"), None), sample_with_typed_ends()),
        ] {
            assert!(v19.contains("\"formatVersion\": 19"));
            let project = project_from_file_json(v19).unwrap();
            assert_eq!(project, sample);
            // Written back the same but for the version.
            let now = v19.replace("\"formatVersion\": 19", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
            assert_eq!(project_to_file_json(&project).trim(), now.trim());
            if let Some(v18) = v18 {
                assert_eq!(project_from_file_json(v18).unwrap(), sample);
                assert_eq!(keyed_as_written_now(v18, 18).trim(), now.trim());
            }
        }
        // Kept in the pocket whose outline's areas have no keys, and nowhere
        // else.
        let leave = |text: &str| text.contains("\"leave\": 0.5");
        assert!(leave(include_str!("../tests/fixtures/project-v19-model-shapes.json")));
        assert!(leave(include_str!("../tests/fixtures/project-v18-levels.json")));
        assert!(!leave(include_str!("../tests/fixtures/project-v19-levels.json")));
        // Everything typed as the file has it.
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/project-v19-typed-ends.json")).unwrap();
        let tie = |id: &str| {
            file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["task"]["fromModel"].clone()
        };
        assert_eq!(
            tie("m-pocket"),
            serde_json::json!({
                "margin": 0.0,
                "levelCuts": { "13": { "area@20.00,0.00,-4.00": { "depth": 11.5 }, "area@15.00,0.00,-7.00": { "depth": 14.5 } } },
                "starts": { "12": 14.0 },
                "built": { "12": [14.5, 18.0], "13": [0.0, 14.5] },
                "builtLevels": { "13": { "area@20.00,0.00,-4.00": [0.0, 11.5] } },
                "builtStock": 18.0
            })
        );
        assert_eq!(
            tie("m-levels"),
            serde_json::json!({
                "levels": { "13": ["area@15.00,0.00,-7.00"] },
                "levelCuts": { "13": { "area@15.00,0.00,-7.00": { "start": 2.0, "depth": 14.25 } } }
            })
        );
        assert_eq!(tie("m-drill"), serde_json::json!({ "starts": { "14": 0.0 }, "depths": { "14": 16.0 } }));
    }

    /// The sample with a thread mill and two thread steps: one right through
    /// as a new step is, and one with every setting changed.
    pub(crate) fn sample_with_threads() -> Project {
        let mut project = sample();
        project.tools.push(Tool {
            id: "t-thread".into(),
            thread_diameter: Some(4.0),
            pitch: Some(0.7),
            flute_length: Some(12.0),
            tip_angle: Some(60.0),
            ..Tool::new("M4×0.7 Thread Mill", crate::tools::ToolKind::ThreadMill, 3.15)
        });
        let step = |id: &str, task: Task| Step {
            id: id.into(),
            name: "Threads".into(),
            material: Material::HARDWOOD,
            region_ids: vec![1],
            color: None,
            setup: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task,
            from_model: None,
        };
        let mut through = Task::default_thread();
        if let Task::Thread { tool_id, .. } = &mut through {
            *tool_id = Some("t-thread".into());
        }
        project.steps.push(step("m-thread", through));
        project.steps.push(step(
            "m-thread-blind",
            Task::Thread {
                diameter: 4.0,
                pitch: 0.7,
                hand: Hand::Left,
                depth: Some(6.0),
                start_depth: 1.5,
                hole: Some(3.4),
                holes_there: true,
                passes: Some(3),
                spring: false,
                looser: 0.05,
                tool_id: Some("t-thread".into()),
            },
        ));
        project
    }

    /// Version 20 lets a step mill a screw thread (`task.type` `thread`).
    /// The fixtures load as the samples and are written back the same but
    /// for the version; a version 19 file becomes the same but for the
    /// version. The one test of this version's fixtures: to renumber it,
    /// rename the fixtures and the numbers here.
    #[test]
    fn version_20_fixtures_load_and_are_what_version_19_becomes() {
        macro_rules! both {
            ($name:literal) => {
                (
                    include_str!(concat!("../tests/fixtures/project-v20", $name, ".json")),
                    Some(include_str!(concat!("../tests/fixtures/project-v19", $name, ".json"))),
                )
            };
        }
        for ((v20, v19), sample) in [
            (both!(""), sample()),
            (both!("-model"), sample_with_model()),
            (both!("-model-shapes"), sample_with_outline_shapes()),
            (both!("-levels"), sample_with_level_ends()),
            (both!("-tabs"), sample_with_placed_tabs()),
            (both!("-hole-tabs"), sample_with_hole_tabs()),
            (both!("-depths"), sample_with_depths()),
            (both!("-widths"), sample_with_widths()),
            (both!("-plain-edges"), sample_with_plain_edges()),
            (both!("-partial-edges"), sample_with_partial_edges()),
            (both!("-to-model"), sample_with_to_model()),
            (both!("-typed-ends"), sample_with_typed_ends()),
            ((include_str!("../tests/fixtures/project-v20-threads.json"), None), sample_with_threads()),
        ] {
            assert!(v20.contains("\"formatVersion\": 20"));
            let project = project_from_file_json(v20).unwrap();
            assert_eq!(project, sample);
            // Written back the same but for the version.
            let now = v20.replace("\"formatVersion\": 20", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
            assert_eq!(project_to_file_json(&project).trim(), now.trim());
            if let Some(v19) = v19 {
                assert_eq!(project_from_file_json(v19).unwrap(), sample);
                assert_eq!(v19.replace("\"formatVersion\": 19", "\"formatVersion\": 20").trim(), v20.trim());
                assert!(!v19.contains("\"thread\""));
            }
        }
        // Every setting of a thread as the file has it, none left out.
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/project-v20-threads.json")).unwrap();
        let task = |id: &str| {
            file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["task"].clone()
        };
        assert_eq!(
            task("m-thread"),
            serde_json::json!({
                "type": "thread",
                "diameter": 3.0,
                "pitch": 0.5,
                "hand": "right",
                "depth": null,
                "startDepth": 0.0,
                "hole": null,
                "holesThere": false,
                "passes": null,
                "spring": true,
                "looser": 0.0,
                "toolId": "t-thread"
            })
        );
        assert_eq!(
            task("m-thread-blind"),
            serde_json::json!({
                "type": "thread",
                "diameter": 4.0,
                "pitch": 0.7,
                "hand": "left",
                "depth": 6.0,
                "startDepth": 1.5,
                "hole": 3.4,
                "holesThere": true,
                "passes": 3,
                "spring": false,
                "looser": 0.05,
                "toolId": "t-thread"
            })
        );
        // Written with nothing but its type, a thread takes the defaults.
        let mut bare = file.clone();
        bare["project"]["steps"][2]["task"] = serde_json::json!({ "type": "thread", "toolId": "t-thread" });
        let read = project_from_file_json(&bare.to_string()).unwrap();
        assert_eq!(read.steps[2].task, sample_with_threads().steps[2].task);
    }

    #[test]
    fn a_thread_step_is_refused_numbers_out_of_bounds() {
        let with = |change: &dyn Fn(&mut Task)| {
            let mut task = Task::default_thread();
            change(&mut task);
            task.validate()
        };
        assert_eq!(with(&|_| {}), Ok(()));
        macro_rules! set {
            ($field:ident, $value:expr) => {
                |t: &mut Task| {
                    if let Task::Thread { $field, .. } = t {
                        *$field = $value;
                    }
                }
            };
        }
        for (change, said) in [
            (&set!(diameter, 0.9) as &dyn Fn(&mut Task), "a thread's diameter must be from 1 to 30 mm"),
            (&set!(diameter, f64::NAN), "a thread's diameter must be from 1 to 30 mm"),
            (&set!(pitch, 0.1), "a thread's pitch must be from 0.2 to 4 mm, and under half its diameter"),
            (&set!(pitch, 1.5), "a thread's pitch must be from 0.2 to 4 mm, and under half its diameter"),
            (&set!(depth, Some(0.0)), "a thread's length must be greater than 0"),
            (&set!(start_depth, -0.1), "the depth a thread's holes start at must be 0 or more"),
            (&set!(hole, Some(0.0)), "the width of a thread's drilled hole must be greater than 0"),
            (&set!(passes, Some(0)), "a thread is cut in 1 to 10 passes"),
            (&set!(passes, Some(11)), "a thread is cut in 1 to 10 passes"),
            (&set!(looser, 0.6), "how much looser a thread is cut must be from -0.2 to 0.5 mm"),
            (&set!(looser, -0.3), "how much looser a thread is cut must be from -0.2 to 0.5 mm"),
        ] {
            assert_eq!(with(change), Err(said.to_string()));
        }
        // At the limits.
        assert_eq!(with(&set!(diameter, 30.0)), Ok(()));
        assert_eq!(with(&set!(passes, Some(10))), Ok(()));
        assert_eq!(with(&set!(looser, -0.2)), Ok(()));
        // A thread may be tied to the part's holes.
        let mut project = sample_with_threads();
        project.steps[2].from_model = Some(FromModel::default());
        assert_eq!(project.validate(), Ok(()));
    }

    /// A file of version 18 whose step leaves material, and that is damaged
    /// elsewhere, is refused for what is wrong with it: if this fails, the
    /// upgrade hides the fault or stops the app.
    #[test]
    fn a_damaged_version_18_file_is_refused_for_its_own_fault() {
        let text = include_str!("../tests/fixtures/project-v18-levels.json");
        let with = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut file: serde_json::Value = serde_json::from_str(text).unwrap();
            change(&mut file);
            project_from_file_json(&file.to_string()).unwrap_err().to_string()
        };
        let said = with(&|file| file["project"]["steps"][2]["task"]["fromModel"]["leave"] = 11.0.into());
        assert!(said.contains("the material left above the floors must be from 0 to 10 mm"), "{said}");
        let said = with(&|file| file["project"]["steps"][2]["task"]["fromModel"]["levels"] = 3.into());
        assert!(said.contains("invalid type"), "{said}");
        let said = with(&|file| file["project"] = serde_json::Value::Null);
        assert!(said.starts_with("The file is damaged or incomplete"), "{said}");
    }

    /// What is typed of the levels and the starts is held to its limits as a
    /// file is read, all but the stock's thickness; an entry that says
    /// nothing is dropped; and what a step is kept by holds all of it but what
    /// it was last generated as.
    #[test]
    fn typed_starts_and_levels_are_checked_and_an_empty_one_is_dropped() {
        const KEY: &str = "area@15.00,0.00,-7.00";
        let with = |change: &dyn Fn(&mut FromModel)| {
            let mut p = sample_with_typed_ends();
            change(p.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap());
            p
        };
        let refused = |change: &dyn Fn(&mut FromModel), words: &str| {
            let said = with(change).validate().unwrap_err();
            assert!(said.contains(words), "{said}");
        };
        for bad in [-0.1, 100_000.5, f64::NAN, f64::INFINITY] {
            refused(&|tie| tie.starts = [(12, bad)].into(), "the start typed for shape 12 must be from 0 to 100000 mm");
            let start = LevelEnds { start: Some(bad), depth: None };
            refused(
                &|tie| tie.level_cuts = [(13, [(KEY.to_string(), start)].into())].into(),
                "the start typed for a level of shape 13 must be from 0 to 100000 mm",
            );
        }
        for bad in [0.0, -1.0, 100_000.5, f64::NAN] {
            let depth = LevelEnds { start: Some(0.0), depth: Some(bad) };
            refused(
                &|tie| tie.level_cuts = [(13, [(KEY.to_string(), depth)].into())].into(),
                "the depth typed for a level of shape 13 must be more than 0 mm, at most 100000 mm",
            );
        }
        let none = LevelEnds::default();
        refused(&|tie| tie.level_cuts = [(13, [(KEY.to_string(), none)].into())].into(), "has neither a start nor a depth");
        let fine = LevelEnds { start: None, depth: Some(1.0) };
        for key in ["", " ", &"k".repeat(Feature::MOST_KEY + 1)] {
            refused(&|tie| tie.level_cuts = [(13, [(key.to_string(), fine)].into())].into(), "a level typed on shape 13 has a key that is missing");
            refused(&|tie| tie.built_levels = [(13, [(key.to_string(), [0.0, 1.0])].into())].into(), "a level kept on shape 13 has a key that is missing");
        }
        for bad in [[1.0, 1.0], [-1.0, 1.0], [0.0, f64::NAN], [0.0, 100_001.0]] {
            refused(
                &|tie| tie.built_levels = [(13, [(KEY.to_string(), bad)].into())].into(),
                "what a level of shape 13 was cut as when last generated",
            );
        }
        // Past the stock, a shape the step does not hold and a level there is
        // none of: no fault of the file.
        let far = with(&|tie| {
            tie.starts = [(12, 400.0), (77, 1.0)].into();
            tie.level_cuts = [(13, [("gone".to_string(), fine)].into()), (99, [(KEY.to_string(), fine)].into())].into();
        });
        far.validate().unwrap();
        assert_eq!(project_from_file_json(&project_to_file_json(&far)).unwrap(), far);

        // `{}` says neither, and is none; an outline left with none neither.
        let tie: FromModel = serde_json::from_value(serde_json::json!({
            "levelCuts": { "13": { "a": {}, "b": { "start": 0.0 } }, "14": { "a": { "depth": null } } }
        }))
        .unwrap();
        assert_eq!(tie.level_cuts, [(13, [("b".to_string(), LevelEnds { start: Some(0.0), depth: None })].into())].into());
        assert_eq!(serde_json::to_value(&tie).unwrap(), serde_json::json!({ "levelCuts": { "13": { "b": { "start": 0.0 } } } }));

        // To the thousandth, and none of it while the pocket clears down to
        // the part.
        let mut tie = FromModel {
            starts: [(12, 1.00049)].into(),
            level_cuts: [(13, [(KEY.to_string(), LevelEnds { start: Some(2.0004), depth: Some(3.0006) })].into())].into(),
            built_levels: [(13, [(KEY.to_string(), [2.0, 3.0])].into())].into(),
            ..FromModel::default()
        };
        assert_eq!(tie.start_of(12), Some(1.0));
        assert_eq!(tie.start_of(13), None);
        assert_eq!(tie.level_ends(13, KEY), LevelEnds { start: Some(2.0), depth: Some(3.001) });
        assert!(tie.level_ends(13, "other").is_empty() && tie.level_ends(14, KEY).is_empty());
        let kept = tie.as_cut();
        assert!(kept.built_levels.is_empty());
        assert_eq!((&kept.starts, &kept.level_cuts), (&tie.starts, &tie.level_cuts));
        tie.to_model = Some(ToModel::default());
        assert!(tie.level_ends(13, KEY).is_empty());
    }

    /// `toModel` present, also as `{}`, is on; each number is left out at
    /// its usual value; and each is held to its limits as a file is read.
    #[test]
    fn clearing_down_to_the_part_is_written_and_checked() {
        use serde_json::json;
        let step = |p: &Project, id: &str| p.steps.iter().find(|s| s.id == id).unwrap().clone();
        // `{}` is on, with every number at its usual value.
        let mut plain = sample_with_to_model();
        plain.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap().from_model.as_mut().unwrap().to_model =
            Some(ToModel::default());
        let text = project_to_file_json(&plain);
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let tie = &file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == "m-to-model").unwrap()["task"]["fromModel"];
        assert_eq!(tie["toModel"], json!({}));
        let read = project_from_file_json(&text).unwrap();
        assert_eq!(step(&read, "m-to-model").from_model.unwrap().to_model, Some(ToModel::default()));
        assert_eq!(read, plain);

        // Each limit, in the project and in a file.
        let with = |to_model: ToModel| {
            let mut p = sample_with_to_model();
            p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap().from_model.as_mut().unwrap().to_model = Some(to_model);
            p
        };
        let refused = |to_model: ToModel, words: &str| {
            let p = with(to_model.clone());
            let said = p.validate().unwrap_err();
            assert!(said.contains(&format!("operation \"Down to the part\": {words}")), "{said} / {to_model:?}");
            // Not written as JSON where it is no number: NaN and infinity are
            // written as null, which no number reads as.
            let numbers = [to_model.allowance, to_model.start, to_model.deepest.unwrap_or(1.0)];
            if numbers.iter().all(|v| v.is_finite()) {
                assert!(matches!(
                    project_from_file_json(&project_to_file_json(&p)),
                    Err(FileError::Invalid(e)) if e.contains(words)
                ));
            }
        };
        let left = "the material left on the part must be from 0 to 10 mm";
        for v in [-0.1, 10.001, f64::NAN, f64::INFINITY] {
            refused(ToModel { allowance: v, ..ToModel::default() }, left);
        }
        let starts = "where clearing down to the part starts must be from 0 to 100000 mm";
        for v in [-0.1, 100000.5, f64::NAN, f64::INFINITY] {
            refused(ToModel { start: v, ..ToModel::default() }, starts);
        }
        let deepest = "the deepest clearing down to the part goes must be below where it starts, at most 100000 mm";
        for (start, v) in [(2.0, 2.0), (2.0, 1.0), (0.0, 0.0), (0.0, -1.0), (0.0, 100000.5), (0.0, f64::NAN), (0.0, f64::INFINITY)] {
            refused(ToModel { start, deepest: Some(v), ..ToModel::default() }, deepest);
        }
        for fine in [
            ToModel { allowance: 10.0, start: 0.0, deepest: None },
            ToModel { allowance: 0.0, start: 99999.0, deepest: Some(100000.0) },
            ToModel { allowance: 0.0, start: 2.0, deepest: Some(2.001) },
        ] {
            let p = with(fine);
            p.validate().unwrap();
            assert_eq!(project_from_file_json(&project_to_file_json(&p)).unwrap(), p);
        }

        // Only a pocket clears down to the part: a contour, a chamfer and a
        // drilling are refused, in a file as well.
        for id in ["m-contour", "m-chamfer", "m-drill"] {
            let mut p = sample_with_to_model();
            p.steps.iter_mut().find(|s| s.id == id).unwrap().from_model.as_mut().unwrap().to_model = Some(ToModel::default());
            let said = p.validate().unwrap_err();
            assert!(said.contains(&format!("operation \"{id}\": only a pocket clears down to the part")), "{said}");
            let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&sample_with_to_model())).unwrap();
            let s = file["project"]["steps"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == id).unwrap();
            s["task"]["fromModel"]["toModel"] = json!({ "allowance": 0.5 });
            assert!(matches!(
                project_from_file_json(&file.to_string()),
                Err(FileError::Invalid(e)) if e.contains("only a pocket clears down to the part")
            ));
        }

        // What a kept step is known by holds it: it changes what is cut.
        let tie = step(&sample_with_to_model(), "m-to-model").from_model.unwrap();
        assert_eq!(tie.as_cut().to_model, tie.to_model);
        let flat = FromModel { to_model: None, ..tie.clone() };
        assert_ne!(tie.as_cut(), flat.as_cut());
        // Its levels are kept and not used while it is there.
        let kept = FromModel { levels: [(13, vec!["area@15.00,0.00,-7.00".into()])].into(), ..tie };
        assert_eq!(kept.levels_of(13), None);
        assert_eq!(FromModel { to_model: None, ..kept }.levels_of(13).map(<[String]>::len), Some(1));
    }

    /// Version 15 lets a bevel's width be typed for an edge of a chamfer that
    /// takes its numbers from the part (`fromModel.widths`), and a depth for
    /// a hole of a drilling. The fixtures load as the samples and are
    /// written back as they were; a version 14 file is written back the same
    /// but for the version, and every bevel in it is as wide as the part has
    /// it. The one test of this version, with its migration and fixtures: to
    /// renumber it, rename the fixtures and the numbers here.
    #[test]
    fn version_15_fixtures_load_and_are_what_version_14_becomes() {
        for (v15, sample, v14) in [
            (
                include_str!("../tests/fixtures/project-v15.json"),
                sample(),
                Some(include_str!("../tests/fixtures/project-v14.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v15-model.json"),
                sample_with_model(),
                Some(include_str!("../tests/fixtures/project-v14-model.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v15-model-shapes.json"),
                sample_with_outline_shapes(),
                Some(include_str!("../tests/fixtures/project-v14-model-shapes.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v15-levels.json"),
                sample_with_level_ends(),
                Some(include_str!("../tests/fixtures/project-v14-levels.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v15-tabs.json"),
                sample_with_placed_tabs(),
                Some(include_str!("../tests/fixtures/project-v14-tabs.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v15-hole-tabs.json"),
                sample_with_hole_tabs(),
                Some(include_str!("../tests/fixtures/project-v14-hole-tabs.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v15-depths.json"),
                sample_with_depths(),
                Some(include_str!("../tests/fixtures/project-v14-depths.json")),
            ),
            (
                include_str!("../tests/fixtures/project-v15-widths.json"),
                sample_with_widths(),
                None,
            ),
        ] {
            assert!(v15.contains("\"formatVersion\": 15"));
            let project = project_from_file_json(v15).unwrap();
            assert_eq!(project, sample);
            assert_eq!(
                project_to_file_json(&project).trim(),
                keyed_as_written_now(v15, 15).trim()
            );
            if let Some(v14) = v14 {
                assert_eq!(v14.replace("\"formatVersion\": 14", "\"formatVersion\": 15").trim(), v15.trim());
                assert_eq!(project_from_file_json(v14).unwrap(), sample);
                assert!(!v15.contains("\"widths\""));
            }
        }
        // A version 14 file whose drilling holds depths, by hand or by an
        // agent, which its build refused: dropped, the holes drilled as the
        // part has them, as it would have been had the build taken it.
        let v14 = include_str!("../tests/fixtures/project-v14-drill-depths.json");
        assert!(v14.contains("\"14\": 16.6"));
        assert_eq!(project_from_file_json(v14).unwrap(), sample_with_outline_shapes());
        // Not a pocket's: its depths were taken then, and are kept.
        let pocket = include_str!("../tests/fixtures/project-v14-depths.json");
        assert_eq!(project_from_file_json(pocket).unwrap(), sample_with_depths());
        // Only the steps with a width typed write one, by shape id.
        let text = include_str!("../tests/fixtures/project-v15-widths.json");
        assert_eq!(text.matches("\"widths\"").count(), 1, "{text}");
        assert!(text.contains("\"widths\": {
              \"15\": 1.25
            }"), "{text}");
        // A width must be a number above 0.
        for bad in ["0.0", "-1.0", "\"1\""] {
            let text = text.replacen("\"15\": 1.25", &format!("\"15\": {bad}"), 1);
            assert!(project_from_file_json(&text).is_err(), "{bad}");
        }
    }

    /// The places are kept as they are given, and refused only where they
    /// are not numbers or are less than 0: a place on a shape the step no
    /// longer cuts, or past the end of its outline, is left for the build
    /// to say. If this fails, a project with a place gone stale cannot be
    /// opened, or one that is not a number is kept.
    #[test]
    fn placed_tabs_are_kept_and_only_places_that_are_no_numbers_refused() {
        let mut project = sample_with_placed_tabs();
        let text = project_to_file_json(&project);
        assert_eq!(project_from_file_json(&text).unwrap(), project);
        // On a shape not in the step, and past the end of the outline.
        if let Task::Contour { tabs_at, .. } = &mut project.steps[2].task {
            tabs_at.push(TabAt { shape: 1, ring: 0, at: 1.0 });
            tabs_at.push(TabAt { shape: 0, ring: 0, at: 40.0 });
        }
        project.validate().unwrap();
        for (bad, ok) in [(-0.5, false), (f64::NAN, false), (f64::INFINITY, false), (0.0, true)] {
            let mut p = project.clone();
            if let Task::Contour { tabs_at, .. } = &mut p.steps[2].task {
                tabs_at[0].at = bad;
            }
            assert_eq!(p.validate().is_ok(), ok, "{bad}");
            let mut p = project.clone();
            if let Task::Flat { tabs_free, .. } = &mut p.steps[1].task {
                tabs_free[0].to = bad;
            }
            assert_eq!(p.validate().is_ok(), ok, "{bad}");
        }
        let mut p = project.clone();
        if let Task::Contour { tabs_at, .. } = &mut p.steps[2].task {
            tabs_at[0].at = -1.0;
        }
        assert_eq!(
            p.validate().unwrap_err(),
            "operation \"Cut out\": the place of a tab must be a number, 0 or more"
        );
        let mut p = project.clone();
        if let Task::Flat { tabs_free, .. } = &mut p.steps[1].task {
            tabs_free[0].from = -1.0;
        }
        assert_eq!(
            p.validate().unwrap_err(),
            "inlay \"Maple triangle\": the ends of a stretch kept free of tabs must be numbers, 0 or more"
        );
        // Empty, they are not written.
        let text = project_to_file_json(&sample());
        assert!(!text.contains("tabsAt") && !text.contains("tabsFree"));
        // Placed only while the step has tabs.
        let mut off = sample_with_placed_tabs();
        assert_eq!(off.steps[2].task.placed_tabs().0.len(), 2);
        if let Task::Contour { tabs, .. } = &mut off.steps[2].task {
            *tabs = false;
        }
        assert_eq!(off.steps[2].task.placed_tabs(), (&[][..], &[][..]));
    }

    /// How the tabs are set, `tabsBy`: "spacing" when it is left out of the
    /// file, and so not written; "hand" written and read back. By hand the
    /// build uses the tabs placed and not the stretches kept free; worked
    /// out, the other way round; both lists are kept either way. If this
    /// fails, an older file's tabs are put by hand and vanish, or switching
    /// the way loses what was set.
    #[test]
    fn tabs_by_is_spacing_when_left_out_and_hand_is_kept() {
        let project = sample_with_placed_tabs();
        // The flat inlay has none: spacing.
        let text = project_to_file_json(&project);
        assert_eq!(text.matches("\"tabsBy\"").count(), 1, "{text}");
        assert!(text.contains("\"tabsBy\": \"hand\""));
        assert_eq!(project_from_file_json(&text).unwrap(), project);
        match &project.steps[1].task {
            Task::Flat { tabs_by, .. } => assert_eq!(*tabs_by, TabsBy::Spacing),
            other => panic!("{other:?}"),
        }
        assert_eq!(project.steps[1].task.tabs_by(), Some(TabsBy::Spacing));
        assert_eq!(project.steps[2].task.tabs_by(), Some(TabsBy::Hand));
        // Spacing given in so many words reads as left out, and is not written.
        let said = text.replace("\"tabsBy\": \"hand\"", "\"tabsBy\": \"spacing\"");
        let read = project_from_file_json(&said).unwrap();
        assert_eq!(read.steps[2].task.tabs_by(), Some(TabsBy::Spacing));
        assert!(!project_to_file_json(&read).contains("tabsBy"));
        // Anything else is refused.
        assert!(project_from_file_json(&text.replace("\"tabsBy\": \"hand\"", "\"tabsBy\": \"even\"")).is_err());
        // What each way uses, and keeps.
        let (at, free) = project.steps[2].task.placed_tabs();
        assert_eq!((at.len(), free.len()), (2, 0));
        let (at, free) = project.steps[1].task.placed_tabs();
        assert_eq!((at.len(), free.len()), (0, 1));
        // No tabs: no way.
        let mut off = project.clone();
        if let Task::Contour { tabs, .. } = &mut off.steps[2].task {
            *tabs = false;
        }
        assert_eq!(off.steps[2].task.tabs_by(), None);
        assert!(project_to_file_json(&off).contains("\"tabsBy\": \"hand\""));
    }

    /// A place on a shape's stored outline, as the shape sits on the board:
    /// the same edge and fraction whatever the shape's points are moved to,
    /// scaled and mirrored as the drawing is. A stretch runs from one place
    /// forward to the other, round past the last point, with no two points
    /// more than half a millimetre apart. If this fails, a tab moves off its
    /// spot when its shape is moved, or lands on the wrong side of a
    /// mirrored drawing.
    #[test]
    fn a_place_on_an_outline_is_found_on_the_board() {
        let mut design = sample().design.unwrap();
        let close = |a: Point, b: Point| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
        // The square from (10, 10) to (40, 40), its points counter-clockwise.
        assert!(close(design.placed_point(0, 0, 0.5).unwrap(), [25.0, 10.0]));
        assert!(close(design.placed_point(0, 0, 3.25).unwrap(), [10.0, 32.5]));
        assert!(close(design.placed_point(0, 0, 0.0).unwrap(), [10.0, 10.0]));
        for gone in [4.0, -0.1, f64::NAN] {
            assert_eq!(design.placed_point(0, 0, gone), None, "{gone}");
        }
        assert_eq!(design.placed_point(7, 0, 0.5), None);
        // Moved and stretched, the same spot of the same edge.
        design.regions[0].outer = vec![[20.0, 50.0], [80.0, 50.0], [80.0, 60.0], [20.0, 60.0]];
        assert!(close(design.placed_point(0, 0, 0.5).unwrap(), [50.0, 50.0]));
        design.scale = 0.5;
        assert!(close(design.placed_point(0, 0, 0.5).unwrap(), [25.0, 25.0]));
        // Mirrored: the drawing turned over left to right, then scaled.
        design.mirror = true;
        assert!(close(design.placed_point(0, 0, 0.25).unwrap(), [(100.0 - 35.0) * 0.5, 25.0]));
        // An open line has no outline.
        design.regions[1].open = true;
        assert_eq!(design.placed_point(1, 0, 0.5), None);

        let design = sample().design.unwrap();
        // From the middle of the last edge round past the first point to
        // the middle of the first: down the left edge from (10, 25) to
        // (10, 10), then along the bottom to (25, 10).
        let run = design.placed_stretch(0, 0, 3.5, 0.5).unwrap();
        assert!(close(run[0], [10.0, 25.0]) && close(*run.last().unwrap(), [25.0, 10.0]));
        assert!(run.iter().any(|q| close(*q, [10.0, 10.0])));
        assert!(run.windows(2).all(|w| crate::geom::distance(w[0], w[1]) <= 0.5 + 1e-9));
        let length: f64 = run.windows(2).map(|w| crate::geom::distance(w[0], w[1])).sum();
        assert!((length - 30.0).abs() < 1e-9, "{length}");
        // From a place to itself: the whole outline.
        let whole = design.placed_stretch(0, 0, 1.0, 1.0).unwrap();
        let length: f64 = whole.windows(2).map(|w| crate::geom::distance(w[0], w[1])).sum();
        assert!((length - 120.0).abs() < 1e-9, "{length}");
        assert!(close(whole[0], *whole.last().unwrap()));
        assert_eq!(design.placed_stretch(0, 0, 0.5, 4.5), None);
    }

    /// A place on a hole of a shape (`ring` 1 and on) is found on that
    /// hole as it is stored, mirrored and scaled as the drawing is; a hole
    /// the shape does not have, and a place past the hole's last edge, are
    /// none. If this fails, a tab put on a hole lands on the outer outline
    /// or on another hole.
    #[test]
    fn a_place_on_a_hole_is_found_on_that_hole() {
        let mut design = sample().design.unwrap();
        let close = |a: Point, b: Point| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
        // The hole runs (20, 20), (20, 30), (30, 30), (30, 20).
        assert!(close(design.placed_point(0, 1, 0.5).unwrap(), [20.0, 25.0]));
        assert!(close(design.placed_point(0, 1, 2.25).unwrap(), [30.0, 27.5]));
        assert!(close(design.placed_point(0, 0, 0.5).unwrap(), [25.0, 10.0]));
        assert_eq!(design.placed_point(0, 2, 0.5), None);
        assert_eq!(design.placed_point(0, 1, 4.0), None);
        assert_eq!(design.placed_point(1, 1, 0.5), None);
        let run = design.placed_stretch(0, 1, 0.0, 1.0).unwrap();
        assert!(close(run[0], [20.0, 20.0]) && close(*run.last().unwrap(), [20.0, 30.0]));
        assert_eq!(design.placed_stretch(0, 2, 0.0, 1.0), None);
        design.scale = 0.5;
        design.mirror = true;
        assert!(close(design.placed_point(0, 1, 0.5).unwrap(), [(100.0 - 20.0) * 0.5, 12.5]));
    }

    /// Of a version 8 file, the project's setup and every step's own are
    /// made to ramp at their own angle, a setup the file left out included;
    /// a step without one of its own keeps following the project's.
    #[test]
    fn a_version_8_file_ramps_at_its_own_angle_everywhere() {
        use serde_json::Value;
        let mut file: Value = serde_json::from_str(include_str!("../tests/fixtures/project-v8.json")).unwrap();
        file["project"]["steps"][0]["setup"] = serde_json::json!({ "rampAngle": 2.0 });
        file["project"]["steps"][1]["setup"] = Value::Null;
        let read = project_from_file_json(&file.to_string()).unwrap();
        let own = read.steps[0].setup.unwrap();
        assert_eq!((own.ramp_angle, own.ramp_by_material), (2.0, false));
        assert_eq!(read.steps[1].setup, None);
        assert!(!read.setup.ramp_by_material);

        file["project"].as_object_mut().unwrap().remove("setup");
        let read = project_from_file_json(&file.to_string()).unwrap();
        assert_eq!(read.setup, Setup { ramp_by_material: false, ..Setup::default() });

        // A version 9 file without the flag ramps by material.
        let mut file: Value = serde_json::from_str(include_str!("../tests/fixtures/project-v9.json")).unwrap();
        file["project"]["setup"].as_object_mut().unwrap().remove("rampByMaterial");
        assert!(project_from_file_json(&file.to_string()).unwrap().setup.ramp_by_material);
    }

    /// Whether the built-in ramp angles are in force is the project's own
    /// say: a file without it, such as every one from before, is not, and
    /// the flag is written only where it is.
    #[test]
    fn the_ramp_defaults_flag_is_kept_only_where_it_is_set() {
        let old = project_from_file_json(include_str!("../tests/fixtures/project-v9-ramps.json")).unwrap();
        assert!(!old.ramp_defaults);
        assert!(!project_to_file_json(&old).contains("rampDefaults"));
        let mut made = old.clone();
        made.ramp_defaults = true;
        let text = project_to_file_json(&made);
        assert!(text.contains("\"rampDefaults\": true"), "{text}");
        assert_eq!(project_from_file_json(&text).unwrap(), made);
        // The core cuts from the copies alone: the flag changes no angle.
        let setup = made.setup;
        assert_eq!(
            setup.ramp_angle_for(&made, &Material::new("titanium")),
            setup.ramp_angle_for(&old, &Material::new("titanium"))
        );
    }

    /// Each material's angle where the setup ramps by material, and the
    /// setup's own for a material without one; the setup's own everywhere
    /// where it does not.
    #[test]
    fn a_setup_ramps_at_the_angle_of_the_material_cut() {
        let project = sample_with_ramp_angles();
        let by = project.setup;
        assert!(by.ramp_by_material && by.ramp_angle == 5.0);
        assert_eq!(by.ramp_angle_for(&project, &Material::HARDWOOD), 7.5);
        assert_eq!(by.ramp_angle_for(&project, &Material::new("brass")), 1.5);
        // No angle of its own: the setup's.
        assert_eq!(by.ramp_angle_for(&project, &Material::SOFTWOOD), 5.0);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(close(by.ramp_slope_for(&project, &Material::HARDWOOD), 7.5f64.to_radians().tan()));
        // Not by material: the map is not looked at.
        let own = Setup::of(&project, &project.steps[1]);
        for material in [Material::HARDWOOD, Material::new("brass"), Material::SOFTWOOD] {
            assert_eq!(own.ramp_angle_for(&project, &material), 3.0);
        }
        let flat = Setup { ramp_angle: 0.0, ramp_by_material: false, ..by };
        assert_eq!(flat.ramp_slope_for(&project, &Material::HARDWOOD), 0.0);
    }

    #[test]
    fn a_materials_ramp_angle_out_of_range_is_refused() {
        let mut project = sample_with_ramp_angles();
        for (angle, ok) in [(0.0, true), (45.0, true), (45.01, false), (-0.5, false), (f64::NAN, false), (f64::INFINITY, false)] {
            project.ramp_angles.insert("brass".into(), angle);
            assert_eq!(project.validate().is_ok(), ok, "{angle}");
        }
        project.ramp_angles.insert("brass".into(), 50.0);
        assert_eq!(
            project.validate().unwrap_err(),
            "the ramp angle of \"brass\" must be from 0 to 45 degrees"
        );
        project.ramp_angles.clear();
        project.ramp_angles.insert(" ".into(), 2.0);
        assert!(project.validate().unwrap_err().contains("without a key"));
        // In a file, too.
        let mut bad = sample_with_ramp_angles();
        bad.ramp_angles.insert("brass".into(), 60.0);
        assert!(matches!(
            project_from_file_json(&project_to_file_json(&bad)),
            Err(FileError::Invalid(e)) if e.contains("ramp angle")
        ));
    }

    /// A file from a newer version of the app is refused, not guessed at.
    #[test]
    fn a_newer_project_file_is_refused() {
        let newer = PROJECT_FORMAT_VERSION + 1;
        let text = include_str!("../tests/fixtures/project-v9.json")
            .replace("\"formatVersion\": 9", &format!("\"formatVersion\": {newer}"));
        assert!(matches!(
            project_from_file_json(&text),
            Err(FileError::NewerVersion { found, supported })
                if found == newer && supported == PROJECT_FORMAT_VERSION
        ));
    }

    /// A file written while version 1 was still growing: a flat inlay with a
    /// single `toolId`, and none of the fields added later.
    #[test]
    fn early_version_1_fixture_loads_with_defaults() {
        let project =
            project_from_file_json(include_str!("../tests/fixtures/project-v1-early.json"))
                .unwrap();
        assert_eq!(project.name, "Coaster");
        assert_eq!(project.steps.len(), 2);
        assert_eq!(project.design.as_ref().unwrap().regions.len(), 2);
        assert_eq!(project.steps[1].task.tool_ids(), vec!["t-endmill"]);
        assert!(matches!(
            project.steps[1].task,
            Task::Flat {
                tabs: true,
                insert_style: InsertStyle::Loose,
                cut_out: false,
                ..
            }
        ));
        assert!(matches!(
            project.steps[0].task,
            Task::Vcarve {
                cut_out: false,
                tabs: false,
                ..
            }
        ));
    }

    #[test]
    fn a_flat_inlay_without_a_tool_in_an_old_file_has_an_empty_list() {
        let text = include_str!("../tests/fixtures/project-v1-early.json")
            .replace("\"toolId\": \"t-endmill\"", "\"toolId\": null");
        assert!(text.contains("\"toolId\": null"));
        let project = project_from_file_json(&text).unwrap();
        assert!(project.steps[1].task.tool_ids().is_empty());
    }

    /// A project file is passed on; prices, invoices and logs are not.
    #[test]
    fn a_project_file_leaves_out_what_belongs_to_the_owners_tool_list() {
        let mut project = sample();
        let full = crate::tools::fixtures::full_library().tools.remove(0);
        let slot = project
            .tools
            .iter_mut()
            .find(|t| t.id == "t-endmill")
            .unwrap();
        *slot = Tool {
            id: "t-endmill".into(),
            ..full
        };
        let kept = slot.clone();
        let text = project_to_file_json(&project);
        for private in [
            "example.com",
            "invoice",
            "inventory",
            "price",
            "\"log\"",
            "camFlag",
            "Snapped",
            "Spindle alarm",
        ] {
            assert!(!text.contains(private), "{private}");
        }
        let read = project_from_file_json(&text).unwrap();
        let tool = read.tools.iter().find(|t| t.id == "t-endmill").unwrap();
        assert_eq!(*tool, kept.for_sharing());
        assert_eq!(tool.cutting.len(), 2);
    }

    /// Regenerates the fixtures from the samples above. Run by hand, once per
    /// format version, never to "fix" a failing fixture test:
    /// `cargo test -p inlay-core write_fixtures -- --ignored`
    #[test]
    #[ignore]
    fn write_fixtures() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}.json"),
            project_to_file_json(&sample()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-model.json"),
            project_to_file_json(&sample_with_model()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-model-shapes.json"),
            project_to_file_json(&sample_with_outline_shapes()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-levels.json"),
            project_to_file_json(&sample_with_level_ends()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-tabs.json"),
            project_to_file_json(&sample_with_placed_tabs()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-hole-tabs.json"),
            project_to_file_json(&sample_with_hole_tabs()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-depths.json"),
            project_to_file_json(&sample_with_depths()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-widths.json"),
            project_to_file_json(&sample_with_widths()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-plain-edges.json"),
            project_to_file_json(&sample_with_plain_edges()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-partial-edges.json"),
            project_to_file_json(&sample_with_partial_edges()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-to-model.json"),
            project_to_file_json(&sample_with_to_model()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-typed-ends.json"),
            project_to_file_json(&sample_with_typed_ends()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-threads.json"),
            project_to_file_json(&sample_with_threads()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-turns.json"),
            project_to_file_json(&crate::turn::tests::file::sample_with_turns()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-locate.json"),
            project_to_file_json(&crate::locate::tests::file::sample_with_locating_holes()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-bottom-shapes.json"),
            project_to_file_json(&crate::turn::tests::version::sample_with_bottom_shapes()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-quarter-turns.json"),
            project_to_file_json(&crate::turn::tests::quarter_file::sample_with_quarter_turns()),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/project-v{PROJECT_FORMAT_VERSION}-axis.json"),
            project_to_file_json(&crate::axis::tests::file::sample_on_the_axis()),
        )
        .unwrap();
        std::fs::write(
            format!(
                "{dir}/tool-library-v{}.json",
                crate::tools::TOOL_LIBRARY_FORMAT_VERSION
            ),
            crate::tools::tools_to_file_json(&[end_mill(), v_bit()]),
        )
        .unwrap();
    }

    /// The screens' copy of the core's defaults and limits is the core's.
    /// Run with `UPDATE_CORE_VALUES=1` to write it afresh.
    #[test]
    fn the_screens_values_are_the_cores() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../web/src/core/core-values.json"
        );
        let ours = serde_json::to_string_pretty(&values_for_screens()).unwrap() + "\n";
        if std::env::var_os("UPDATE_CORE_VALUES").is_some() {
            std::fs::write(path, &ours).unwrap();
        }
        let theirs = std::fs::read_to_string(path).unwrap_or_default();
        assert_eq!(
            theirs, ours,
            "web/src/core/core-values.json is out of date: run this test with UPDATE_CORE_VALUES=1"
        );
    }

    /// The helix into pockets came without a new version: a file without it,
    /// as every older one is, reads as without the helix, and it is written
    /// only where it is asked for, so that every other file stays as it was.
    #[test]
    fn the_helix_is_written_only_where_it_is_asked_for_and_a_file_without_it_reads_without_it() {
        assert!(!Setup::default().helix && !Setup::LOWEST.helix && Setup::HIGHEST.helix);
        let mut p = sample();
        let text = project_to_file_json(&p);
        assert!(!text.contains("helix"), "{text}");
        let read = project_from_file_json(include_str!("../tests/fixtures/project-v16.json")).unwrap();
        assert!(!read.setup.helix);
        assert!(read.steps.iter().filter_map(|s| s.setup).all(|s| !s.helix));

        // Asked for on the project and on a step of its own.
        p.setup.helix = true;
        p.steps[0].setup = Some(Setup { helix: true, ..Setup::default() });
        let text = project_to_file_json(&p);
        assert_eq!(text.matches("\"helix\": true").count(), 2, "{text}");
        let read = project_from_file_json(&text).unwrap();
        assert!(read.setup.helix && read.steps[0].setup.unwrap().helix);

        // Written false by hand, it reads as left out.
        let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&sample())).unwrap();
        file["project"]["setup"]["helix"] = serde_json::Value::Bool(false);
        assert_eq!(project_from_file_json(&file.to_string()).unwrap(), sample());

        // Either way the setup is a valid one.
        for helix in [false, true] {
            assert_eq!(Setup { helix, ..Setup::default() }.validate(), Ok(()));
        }
        // The screens are told it in every one of their three setups.
        let values = values_for_screens();
        for (which, helix) in [("defaults", false), ("lowest", false), ("highest", true)] {
            assert_eq!(values["setup"][which]["helix"], serde_json::Value::Bool(helix), "{which}");
        }
    }

    #[test]
    fn a_file_without_the_smallest_difference_said_reads_as_005_and_is_written_without_it() {
        let p = sample();
        let text = project_to_file_json(&p);
        assert!(!text.contains("\"check\""), "{text}");
        let read = project_from_file_json(&text).unwrap();
        assert_eq!(read.check.smallest, 0.05);
        assert_eq!(read, p);
        // Set otherwise, it is written and read back.
        let mut finer = p.clone();
        finer.check.smallest = 0.02;
        finer.validate().unwrap();
        let text = project_to_file_json(&finer);
        let written: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(written["project"]["check"], serde_json::json!({ "smallest": 0.02 }), "{text}");
        assert_eq!(project_from_file_json(&text).unwrap(), finer);
        // A file that names the check without the number has the usual one.
        let bare = text.replace("\"smallest\": 0.02", "");
        assert_eq!(project_from_file_json(&bare).unwrap().check.smallest, 0.05);
    }

    #[test]
    fn a_smallest_difference_said_under_001_or_over_1_mm_is_refused() {
        let mut p = sample();
        for (smallest, ok) in [(0.009, false), (0.01, true), (1.0, true), (1.01, false), (f64::NAN, false), (-0.05, false)] {
            p.check.smallest = smallest;
            assert_eq!(p.validate().is_ok(), ok, "{smallest}");
        }
        p.check.smallest = 0.005;
        assert_eq!(
            p.validate().unwrap_err(),
            "the smallest difference the comparison with the part says must be from 0.01 to 1 mm"
        );
    }

    #[test]
    fn a_vcarves_finer_points_are_left_out_of_a_file_at_their_usual_values() {
        let mut p = sample();
        let text = project_to_file_json(&p);
        for name in ["floorRidge", "reliefKeep", "trimDepth", "toolChangeSeconds"] {
            assert!(!text.contains(name), "{name}");
        }
        assert_eq!(project_from_file_json(&text).unwrap(), p);
        if let Task::Vcarve { tuning, .. } = &mut p.steps[0].task {
            tuning.floor_ridge = 0.05;
            tuning.trim_depth = 0.3;
        }
        p.machine.tool_change_seconds = 45.0;
        let text = project_to_file_json(&p);
        assert!(text.contains("\"floorRidge\": 0.05") && text.contains("\"trimDepth\": 0.3"));
        assert!(!text.contains("reliefKeep") && text.contains("\"toolChangeSeconds\": 45.0"));
        assert_eq!(project_from_file_json(&text).unwrap(), p);
        if let Task::Vcarve { tuning, .. } = &mut p.steps[0].task {
            tuning.relief_keep = 9.0;
        }
        assert!(p.validate().unwrap_err().contains("relief"));
    }
}
