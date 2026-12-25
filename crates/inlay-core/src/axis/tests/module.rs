//! The machine's 4th-axis module: its sizes and their defaults.

use serde_json::json;

use super::*;
use crate::project::{project_from_file_json, project_to_file_json};

#[test]
fn a_machine_with_no_axis_written_has_the_airs_module_and_no_height_of_the_axis() {
    let p = bar(Vec::new());
    assert_eq!(p.machine.axis, None);
    assert_eq!(
        module_of(&p),
        Module {
            jaws_face: 39.4,
            chuck_diameter: 50.0,
            tailstock_diameter: 47.0,
            far_end: FarEnd::Tailstock,
            far_chuck_diameter: 50.0,
            jaws: Some(Jaws::AIR),
            jaws_from: None,
            jaws_to: None,
            longest_bar: 200.0,
            widest_bar: 92.0,
            clearance: 2.0,
            a_sign: 1,
            turn_rate: 1800.0,
            axis_below_top: None,
            back_y: -21.0,
        }
    );
    assert!(!project_to_file_json(&p).contains("\"axis\": {"));
}

/// Each size typed is kept and answered; each left out stays left out in
/// the file, so that a default is told from a size that was measured, one
/// typed as the default too.
#[test]
fn the_modules_sizes_are_kept_as_they_are_typed() {
    let every = json!({
        "jawsFace": 43.0, "chuckDiameter": 61.0, "tailstockDiameter": 72.0, "farEnd": "chuck", "farChuckDiameter": 59.5,
        "jaws": { "steps": [{ "wide": 6.0, "out": 20.0 }, { "wide": 7.0, "out": 12.0 }, { "wide": 9.0, "out": 5.0 }], "thick": 10.0 }, "jawsFrom": 0.0, "jawsTo": 31.5, "longestBar": 240.0, "widestBar": 90.0,
        "clearance": 3.0, "aSign": -1, "turnRate": 900.0, "axisBelowTop": 81.5, "backY": -20.5
    });
    for axis in [every.clone(), json!({ "jawsFace": 39.4 }), json!({ "aSign": -1 }), json!({ "backY": -21.0 }), json!({})] {
        let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&bar(Vec::new()))).unwrap();
        file["project"]["machine"]["axis"] = axis.clone();
        let read = project_from_file_json(&file.to_string()).unwrap();
        let written: serde_json::Value = serde_json::from_str(&project_to_file_json(&read)).unwrap();
        assert_eq!(written["project"]["machine"]["axis"], axis);
        let module = module_of(&read);
        if axis == every {
            let all = Module {
                jaws_face: 43.0,
                chuck_diameter: 61.0,
                tailstock_diameter: 72.0,
                far_end: FarEnd::Chuck,
                far_chuck_diameter: 59.5,
                jaws: Some(super::jaws_scene::jaw()),
                jaws_from: Some(0.0),
                jaws_to: Some(31.5),
                longest_bar: 240.0,
                widest_bar: 90.0,
                clearance: 3.0,
                a_sign: -1,
                turn_rate: 900.0,
                axis_below_top: Some(81.5),
                back_y: -20.5,
            };
            assert_eq!(module, all);
        } else {
            assert_eq!(module, Module { a_sign: module.a_sign, ..Module::AIR });
        }
    }
}

/// What is no number for a size, no sign for the sign and no fields for the
/// module is refused in the module's own words, not the reader's.
#[test]
fn a_size_of_the_module_of_another_kind_is_refused_in_words() {
    let read = |axis: serde_json::Value| {
        let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&bar(Vec::new()))).unwrap();
        file["project"]["machine"]["axis"] = axis;
        project_from_file_json(&file.to_string())
    };
    let sign = "the 4th axis: the sign of the A that brings the back face up is 1 or -1";
    let mut cases = vec![(json!("module"), "the 4th axis: the sizes of its module are fields by their names, as \"jawsFace\", not one value".to_string())];
    for wrong in [json!("1"), json!("minus"), json!(0.5), json!(-1.5), json!(0), json!(300), json!(true), json!([1])] {
        cases.push((json!({ "aSign": wrong }), sign.to_string()));
    }
    for (key, words) in [
        ("jawsFace", "how far the jaws' face stands from X0 must be a number of mm"),
        ("chuckDiameter", "how wide the chuck sweeps as it turns, with its jaws set on the bar, must be a number of mm"),
        ("farChuckDiameter", "how wide the second chuck sweeps as it turns, with its jaws set on the bar, must be a number of mm"),
        ("tailstockDiameter", "how wide the tailstock is must be a number of mm"),
        ("longestBar", "the longest bar must be a number of mm"),
        ("widestBar", "the largest bar across must be a number of mm"),
        ("clearance", "how much is kept off the chuck and the tailstock must be a number of mm"),
        ("turnRate", "how fast A turns must be a number of degrees a minute"),
        ("axisBelowTop", "how far the axis lies below the flat bottom of the collet, where the tool comes out, with Z fully up, must be a number of mm"),
    ] {
        for wrong in [json!("44"), json!(false), json!([44])] {
            let mut axis = json!({});
            axis[key] = wrong;
            cases.push((axis, format!("the 4th axis: {words}")));
        }
    }
    for (axis, words) in cases {
        let said = read(axis.clone()).unwrap_err().to_string();
        assert!(said.contains(&words), "{axis}: {said}");
        assert!(!said.contains("invalid type") && !said.contains("expected"), "{axis}: {said}");
    }
    // Left out as `null`, and a sign written with a point.
    assert_eq!(read(json!({ "jawsFace": null, "aSign": null })).unwrap().machine.axis, Some(MachineAxis::default()));
    assert_eq!(read(json!({ "aSign": -1.0 })).unwrap().machine.axis.unwrap().a_sign, Some(-1));
}

#[test]
fn a_size_of_the_module_out_of_range_is_refused_in_words() {
    let sizes: [(fn(&mut MachineAxis, f64), &str); 9] = [
        (|a, v| a.jaws_face = Some(v), "how far the jaws' face stands from X0"),
        (|a, v| a.chuck_diameter = Some(v), "how wide the chuck sweeps as it turns, with its jaws set on the bar,"),
        (|a, v| a.far_chuck_diameter = Some(v), "how wide the second chuck sweeps as it turns, with its jaws set on the bar,"),
        (|a, v| a.tailstock_diameter = Some(v), "how wide the tailstock is"),
        (|a, v| a.longest_bar = Some(v), "the longest bar"),
        (|a, v| a.widest_bar = Some(v), "the largest bar across"),
        (|a, v| a.clearance = Some(v), "how much is kept off the chuck and the tailstock"),
        (|a, v| a.turn_rate = Some(v), "how fast A turns"),
        (|a, v| a.axis_below_top = Some(v), "how far the axis lies below the flat bottom of the collet, where the tool comes out, with Z fully up,"),
    ];
    let mut p = bar(Vec::new());
    for (set, words) in sizes {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e6] {
            let mut axis = MachineAxis::default();
            set(&mut axis, bad);
            p.machine.axis = Some(axis);
            let said = p.validate().unwrap_err();
            assert!(said.starts_with("the 4th axis: ") && said.contains(words), "{bad}: {said}");
        }
    }
    for (sign, ok) in [(1, true), (-1, true), (0, false), (2, false)] {
        p.machine.axis = Some(MachineAxis { a_sign: Some(sign), ..MachineAxis::default() });
        assert_eq!(p.validate().is_ok(), ok, "{sign}");
    }
}
