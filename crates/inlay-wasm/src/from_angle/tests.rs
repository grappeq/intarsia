//! The stock from an angle as the page is given it, and what a list with a
//! slant says of a part, in the timeline's JSON.

use serde_json::{json, Value};

use super::*;
use crate::gate::scene::on_axis;
use crate::{model_map_of, model_maps_lacking_of, stock_timeline_now, StockTimeline};

fn turn(id: &str, to: f64) -> Value {
    json!({"id": id, "name": id, "material": "hardwood", "regionIds": [], "task": {"type": "turn", "to": to}})
}

fn facing(id: &str, depth: f64) -> Value {
    json!({"id": id, "name": id, "material": "hardwood", "regionIds": [],
        "task": {"type": "facing", "depth": depth, "toolId": "t-endmill"}})
}

/// The bar of the gate's scene, 80 by 40 by 20 with a block in it, on a chuck
/// that holds none of it, with the steps `steps`.
fn bar(steps: Value) -> Value {
    let mut project = on_axis();
    project["base"]["inChuck"] = json!(0.0);
    project["machine"]["axis"] = json!({ "axisBelowTop": 60.0, "chuckDiameter": 4.0, "clearance": 0.5 });
    project["steps"] = steps;
    project
}

fn taken_through(project: &Value) -> StockTimeline {
    stock_timeline_now(&project.to_string()).ok().unwrap()
}

fn seen(project: &Value, at: usize, angle: f64) -> Option<(Value, Vec<f32>)> {
    let seen = from_angle_of(&project.to_string(), at, angle).unwrap()?;
    Some((serde_json::from_str(&seen.info()).unwrap(), seen.heights()))
}

/// At the angle up, the stock's own heights, placed as `seenFrom` places
/// them; at another what the core gives there; nine numbers of a rotation.
#[test]
fn the_stock_seen_from_an_angle_reaches_the_page() {
    let project = bar(json!([turn("t30", 30.0), facing("f", 2.0), turn("t180", 180.0)]));
    let t = taken_through(&project);
    let parsed: inlay_core::project::Project = serde_json::from_value(project.clone()).unwrap();
    for (at, up) in [(0, 0.0), (1, 30.0), (2, 30.0), (3, 180.0)] {
        let (info, heights) = seen(&project, at, up).unwrap();
        assert_eq!(heights, t.heights(at), "at {at}");
        assert_eq!((info["angle"].as_f64(), &info["from"]), (Some(up), &json!("above")));
        assert_eq!(info["cell"].as_f64().unwrap(), t.timeline.cell);
        assert_eq!(json!([info["nx"], info["ny"]]), json!(t.grid_size(at)));
        assert_eq!(info["start"], json!(t.grid_start(at)));
        assert_eq!(info["thickness"].as_f64().unwrap(), t.thickness_as_it_lies(at));
        for angle in [30.0, 77.25, 270.0] {
            let (info, heights) = seen(&project, at, angle).unwrap();
            let core = seen_at_angle(&parsed, at, Angle::of(angle).unwrap(), &mut Default::default(), &inlay_core::parts::Parts::none()).unwrap();
            assert_eq!(heights, core.heights);
            assert_eq!(heights.len() as u64, info["nx"].as_u64().unwrap() * info["ny"].as_u64().unwrap());
            let (sin, cos) = angle.to_radians().sin_cos();
            let turned = [[1.0, 0.0, 0.0], [0.0, cos, -sin], [0.0, sin, cos]];
            for (row, want) in turned.iter().enumerate() {
                for (column, want) in want.iter().enumerate() {
                    assert!((info["rotation"][row][column].as_f64().unwrap() - want).abs() < 1e-12, "{info}");
                }
            }
        }
    }
    // The lie at an angle is the one the step's side says.
    let sides: Value = serde_json::from_str(&crate::sides::sides(&project.to_string()).unwrap()).unwrap();
    for (at, side) in sides.as_array().unwrap().iter().enumerate() {
        let info = seen(&project, at + 1, side["angle"].as_f64().unwrap()).unwrap().0;
        assert_eq!((&info["rotation"], &info["thickness"]), (&side["rotation"], &side["size"][2]));
        let wide = side["size"][1].as_f64().unwrap();
        let (start, cell) = (info["start"][1].as_f64().unwrap(), t.timeline.cell);
        // From the lower corner of the rectangle the bar is seen as, all of it.
        assert!(start.abs() <= cell && start + info["ny"].as_f64().unwrap() * cell >= wide - 1e-6, "{info}");
    }
}

/// Of a list of quarter angles alone, one on the bed, and a point past the
/// end there is none, and an angle that is no number is an error.
#[test]
fn a_list_of_quarter_angles_is_seen_from_no_angle() {
    let quarter = bar(json!([turn("t90", 90.0)]));
    assert!(seen(&quarter, 0, 0.0).is_none() && seen(&quarter, 1, 30.0).is_none());
    assert!(seen(&crate::gate::scene::on_bed(), 1, 0.0).is_none());
    let slant = bar(json!([turn("t30", 30.0)]));
    assert!(seen(&slant, 1, -60.0).is_some() && seen(&slant, 2, 30.0).is_none());
    let refused = |json: &str, angle: f64| from_angle_of(json, 0, angle).err().unwrap();
    assert!(refused(&slant.to_string(), f64::NAN).contains("bad angle"));
    assert!(refused("not json", 0.0).contains("bad project data"));
}

/// The maps the page gives of a part in a list with a slant, in its one call,
/// are the ones the check looks for; and what the list does not say is in its
/// JSON: the fact, the sides, the lines. The part given before a step cut at
/// the slant is named again as lacking, and until it is given its side is named
/// as not checked. A facing at a slant is of all of the bar, which goes over
/// the jaws and gives no file: its side stays named, and what the map says is
/// read at its step. A side nothing is to be cut from is not named.
#[test]
fn what_a_list_with_a_slant_does_not_say_reaches_the_page() {
    // 80 by 40 by 20, the block 60 by 24 through it; faced round a shape at 0.
    let mut g = facing("g", 0.5);
    g["regionIds"] = json!([1]);
    let project = bar(json!([turn("t30", 30.0), facing("f", 2.0), turn("t0", 0.0), g.clone()]));
    let placed = project["design"]["models"][0].to_string();
    let block: Vec<f32> = crate::held::plate(60.0, 24.0, 20.0);
    let uncut = bar(json!([turn("t30", 30.0), turn("t0", 0.0), g.clone()])).to_string();
    assert_eq!(model_maps_lacking_of(&uncut).unwrap(), "[1]");
    model_map_of(&block, &placed, &uncut).unwrap();
    assert_eq!(model_maps_lacking_of(&uncut).unwrap(), "[]");
    assert_eq!(model_maps_lacking_of(&project.to_string()).unwrap(), "[1]");
    let given_out = |project: &Value| -> Value { serde_json::from_str(&taken_through(project).info()).unwrap() };
    let info = given_out(&project);
    let part = &info["models"][0];
    assert!(part["unchecked"].is_null(), "{part}");
    assert_eq!(part["betweenUnsaid"], "hasSlant", "{part}");
    assert_eq!(part["notCheckedOn"], json!([2]));
    assert_eq!(
        part["notSaid"],
        json!([
            "What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: side 2.",
            "What is left between the sides, what still joins and the tabs held are not said: the list turns the bar to a slant."
        ])
    );
    let sides = part["sides"].as_array().unwrap();
    let said: Vec<_> = sides.iter().map(|side| (side["face"].as_str(), side["angle"].as_f64().unwrap())).collect();
    assert_eq!(said, [(Some("top"), 0.0), (None, 30.0), (Some("top"), 0.0)]);
    // The facing at 0 goes half a millimetre into the block's top.
    assert_eq!(info["steps"][3]["against"][0]["cutInto"]["most"], 0.5);
    assert!(info["steps"][1]["against"].as_array().is_none_or(|said| said.is_empty()));
    let why = info["steps"][1]["errors"][0].as_str().unwrap();
    assert!(why.contains("would pass over the chuck's jaws: no move goes there, at any height."), "{why}");

    model_map_of(&block, &placed, &project.to_string()).unwrap();
    assert_eq!(model_maps_lacking_of(&project.to_string()).unwrap(), "[]");
    // The block's highest is 14.66 over the axis. Beside its long side the bar
    // goes on for 8 mm, which seen at 30 stand 8 / sin 30 = 16 high over that
    // side.
    let against = &given_out(&project)["steps"][1]["against"][0];
    assert_eq!(against["model"], 1);
    let held = &against["held"];
    assert!((held["leftSloped"]["most"].as_f64().unwrap() - 16.0).abs() < 0.1 && held["cutInto"].is_null(), "{held}");

    let uncut_there = bar(json!([g, turn("t30", 30.0)]));
    model_map_of(&block, &placed, &uncut_there.to_string()).unwrap();
    let info = given_out(&uncut_there);
    let part = &info["models"][0];
    assert!(part["notCheckedOn"].is_null(), "{part}");
    assert_eq!(part["notSaid"].as_array().unwrap().len(), 1, "{part}");
    assert!(part["sides"][1]["notChecked"].is_null(), "{part}");
    assert_eq!(part["sides"][0]["end"]["cutInto"]["most"], 0.5, "{part}");
}
