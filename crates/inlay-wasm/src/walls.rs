//! What holds a bar on the 4th axis is a wall in the core as the page has it.
//! The core's own tests can leave the walls out; this crate builds the core
//! without them, so what is refused here is refused of the page.

use serde_json::{json, Value};

use crate::gate::scene::on_axis;
use crate::stock_timeline_now;

/// What `stockTimeline`, by which the page builds the steps, answers.
fn said(project: &Value) -> Value {
    serde_json::from_str(&stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap()
}

/// A pocket that overruns the bar's low end goes over the jaws, which are
/// low enough here for it to pass well over them. The step says the wall's
/// line, whether files are given out or not: `info` says a step's errors
/// beside the lock's line, not in its place.
#[test]
fn a_pocket_over_the_jaws_is_refused_through_the_call_the_page_makes() {
    let mut project = on_axis();
    project["steps"] = json!([project["steps"][0].clone()]);
    project["base"]["inChuck"] = json!(0.0);
    let axis = &mut project["machine"]["axis"];
    (axis["chuckDiameter"], axis["tailstockDiameter"]) = (json!(4.0), json!(4.0));
    (project["machine"]["holderDiameter"], project["machine"]["spindleDiameter"]) = (json!(3.0), json!(3.0));
    let name = project["tools"][0]["name"].as_str().unwrap().to_string();

    let clear = said(&project);
    assert_eq!(clear["steps"][0]["errors"], json!([]));
    assert_eq!(clear["files"][0]["complete"], true, "{}", clear["files"][0]);

    project["design"]["regions"][0]["outer"] = json!([[-3, 6], [36, 8], [38, 20], [-3, 24]]);
    let over = said(&project);
    let want = format!("\"{name}\" would pass over the chuck's jaws: no move goes there, at any height. Keep its middle 3.59 mm or more from the jaws' tips.");
    assert_eq!(over["steps"][0]["errors"], json!([want]));
    assert_eq!(over["files"][0]["complete"], false);
    assert!(over["files"][0]["built"].is_null(), "{}", over["files"][0]);
}
