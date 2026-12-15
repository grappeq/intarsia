use super::*;
use crate::project::{
    BaseStock, Design, DesignRegion, OriginX, OriginY, Step, WorkOrigin, DEFAULT_TIP_CLEARANCE,
};
use crate::tools::fixtures::{end_mill, v_bit};
use crate::tools::CuttingSettings;
mod thread;
use self::thread::*;
mod origin;
use self::origin::*;
mod golden;
use self::golden::*;
mod down_to_part;
mod reach;
mod levels;
mod tied_pocket_contour;
mod tied_drill_chamfer;
mod drill;
mod contour_tabs;
mod contour;
mod inlay_vcarve;
mod inlay_flat;
mod chamfer;
mod pocket;
mod facing;
mod clearing;
mod output;
use self::clearing::*;
use self::inlay_vcarve::*;
use self::levels::*;
use self::reach::*;
use self::tied_pocket_contour::*;
use self::tied_drill_chamfer::*;
use self::drill::*;
use self::contour_tabs::*;
use self::contour::*;

/// A 60 x 40 mm page with a 30 x 20 mm rectangle and an L shape.
pub(crate) fn project() -> Project {
    Project {
        id: "p".into(),
        name: "Test board".into(),
        design: Some(Design {
            source_name: "t.svg".into(),
            width: 60.0,
            height: 40.0,
            scale: 1.0,
            mirror: false,
            layers: Vec::new(),
            models: Vec::new(),
            regions: vec![
                DesignRegion {
                    open: false,
                    id: 0,
                    color: None,
                    layer: 0,
                    outer: vec![[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]],
                    holes: vec![],
                    feature: None,
                },
                DesignRegion {
                    open: false,
                    id: 1,
                    color: None,
                    layer: 0,
                    outer: vec![
                        [40.0, 5.0],
                        [55.0, 5.0],
                        [55.0, 12.0],
                        [47.0, 12.0],
                        [47.0, 35.0],
                        [40.0, 35.0],
                    ],
                    holes: vec![],
                    feature: None,
                },
            ],
        }),
        steps: vec![Step {
            id: "j".into(),
            name: "Flat inlay 1".into(),
            material: Material::HARDWOOD,
            region_ids: vec![0, 1],
            setup: None,
            color: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task: Task::Flat {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                start_depth: 0.0,
                pocket_depth: 2.0,
                allowance: 0.1,
                tabs: false,
                clearing_tool_ids: vec!["t-endmill".into()],
                insert_thickness: 4.0,
                insert_margin: 8.0,
                insert_style: InsertStyle::Loose,
                saw_gap: 1.5,
                cut_out: false,
            },
            from_model: None,
        }],
        tools: vec![end_mill(), v_bit()],
        tool_numbers: Default::default(),
        profiles: Vec::new(),
        base: BaseStock::default(),
        machine: Machine::default(),
        setup: Setup::default(),
        ramp_angles: Default::default(),
        ramp_defaults: false,
        check: Default::default(),
    }
}

fn with_inlay(task: Task) -> Project {
    let mut p = project();
    p.steps[0].task = task;
    p
}

#[test]
fn builds_a_file_that_obeys_the_firmware_rules_and_reads_back() {
    let built = build_pocket(&project(), "j").unwrap();
    assert_eq!(built.file_name, "Test-board-01-Flat-inlay-1-pocket.cnc");
    assert!(built.gcode.starts_with("(Test board - Flat inlay 1 - pocket)\n(T1  D3.175x22 1F Downcut  D=3.175 CR=0 SD=3.175 FL=22 - flat end mill)\n(Z0 = top of the stock, X0 Y0 = left bottom corner of the stock)\nG90 G94\nG17\nG21\nM6 T1\nS12000 M3\nG54\n"));
    assert!(built.gcode.ends_with("M5\nG28\nM30\n"));
    assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
    assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
    assert!(built.stats.cutting_length > 500.0);
    assert!(built.stats.minutes > 1.0);
}

#[test]
fn a_model_placed_in_the_stock_changes_nothing_of_what_is_built() {
    // A project names its models by their fingerprints, and the core
    // never has the models themselves: what is built from the drawing
    // is built the same with a part placed, also one whose model is
    // nowhere, that does not fit the stock and lies off the board.
    let plain = build_pocket(&project(), "j").unwrap();
    let mut with_part = project();
    with_part
        .design
        .as_mut()
        .unwrap()
        .models
        .push(crate::project::PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "missing.step".into(),
            body: None,
            up: crate::project::Up::MinusZ,
            turn: 30.0,
            at: [-500.0, 900.0],
            lift: 4.0,
            size: [40.0, 20.0, 600.0],
        });
    with_part.validate().unwrap();
    assert!(!with_part.model_checks().is_empty());
    let built = build_pocket(&with_part, "j").unwrap();
    assert_eq!(built.gcode, plain.gcode);
    assert_eq!(built.file_name, plain.file_name);
}

/// The move list survives being written as G-code and read back.
#[test]
fn interpreted_file_matches_the_moves_it_was_written_from() {
    use crate::toolpath::Move;
    let built = build_pocket(&project(), "j").unwrap();
    // Moves too short to show in three decimals are not written, so the
    // count may differ; the cutting done may not.
    let mut written = 0.0;
    let mut at: Option<[f64; 3]> = None;
    for m in &built.program.moves {
        let to = match m {
            Move::Feed { to, .. } | Move::Rapid { to } => *to,
            Move::ToolChange { .. } => {
                at = None;
                continue;
            }
            _ => continue,
        };
        if let (Some(a), Move::Feed { .. }) = (at, m) {
            written += (0..3).map(|k| (to[k] - a[k]).powi(2)).sum::<f64>().sqrt();
        }
        at = Some(to);
    }
    let read = built.interpreted.cutting_length();
    assert!(written > 500.0);
    // Curves are written as arcs, a hair longer than the straight cuts they replace.
    assert!(
        (written - read).abs() < 2e-3 * written,
        "{written} mm written, {read} mm read back"
    );
    // The file ends where the moves end, and goes no deeper.
    let last = built
        .interpreted
        .segments
        .iter()
        .rfind(|s| !s.rapid)
        .unwrap();
    let end = built
        .program
        .moves
        .iter()
        .rev()
        .find_map(|m| match m {
            Move::Feed { to, .. } => Some(*to),
            _ => None,
        })
        .unwrap();
    for k in 0..3 {
        assert!((last.to[k] - end[k]).abs() <= 0.0005 + 1e-9);
    }
    let lowest = |zs: &mut dyn Iterator<Item = f64>| zs.fold(f64::INFINITY, f64::min);
    let deepest_read = lowest(&mut built.interpreted.segments.iter().map(|s| s.to[2]));
    assert!((deepest_read + 2.0).abs() < 1e-9);
}

/// The simulated pocket matches the shape the tool can reach: full depth
/// everywhere inside it, untouched everywhere outside.
#[test]
fn simulated_pocket_has_no_gouges_and_no_leftover_material() {
    let project = project();
    let preview = preview_pocket(&project, "j").unwrap();
    assert_eq!(preview.problems, []);

    // The pocket the tool is asked for: the cuttable shape plus half the
    // allowance. Nothing may be cut outside it, and all of it must be cut.
    let wanted = preview.built.pocket.clone();
    let reachable = wanted.clone();
    let map = &preview.map;
    // A cell's centre can sit up to 0.71 cells from a boundary it straddles.
    let margin = map.cell;
    let (mut inside, mut outside) = (0, 0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let p = map.centre(ix, iy);
            let z = map.at(ix, iy) as f64;
            let in_design = wanted.iter().any(|r| r.contains(p));
            let edge_distance = wanted
                .iter()
                .map(|r| r.distance_to_boundary(p))
                .fold(f64::INFINITY, f64::min);
            if !in_design && edge_distance > margin {
                assert_eq!(z, 0.0, "gouge outside the shape at {p:?}");
                outside += 1;
            }
            let reach = reachable.iter().any(|r| r.contains(p));
            let reach_edge = reachable
                .iter()
                .map(|r| r.distance_to_boundary(p))
                .fold(f64::INFINITY, f64::min);
            if reach && reach_edge > margin {
                assert!((z + 2.0).abs() < 1e-4, "material left at {p:?}: height {z}");
                inside += 1;
            }
            assert!(z >= -2.0 - 1e-4, "cut too deep at {p:?}");
        }
    }
    assert!(inside > 10_000 && outside > 10_000);
}

#[test]
fn explains_every_reason_a_step_cannot_be_built() {
    let reasons = |p: &Project| build_pocket(p, "j").unwrap_err().join(" | ");

    let p = with_inlay(Task::Flat {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        start_depth: 0.0,
        pocket_depth: 2.0,
        allowance: 0.1,
        tabs: false,
        clearing_tool_ids: vec![],
        insert_thickness: 4.0,
        insert_margin: 8.0,
        insert_style: InsertStyle::Loose,
        saw_gap: 1.5,
        cut_out: false,
    });
    assert!(reasons(&p).contains("Choose an end mill"));

    let p = with_inlay(Task::Flat {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        start_depth: 0.0,
        pocket_depth: 2.0,
        allowance: 0.1,
        tabs: false,
        clearing_tool_ids: vec!["t-vbit".into()],
        insert_thickness: 4.0,
        insert_margin: 8.0,
        insert_style: InsertStyle::Loose,
        saw_gap: 1.5,
        cut_out: false,
    });
    assert!(reasons(&p).contains("is not an end mill"));

    let p = with_inlay(Task::Flat {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        start_depth: 0.0,
        pocket_depth: 25.0,
        allowance: 0.1,
        tabs: false,
        clearing_tool_ids: vec!["t-endmill".into()],
        insert_thickness: 4.0,
        insert_margin: 8.0,
        insert_style: InsertStyle::Loose,
        saw_gap: 1.5,
        cut_out: false,
    });
    let text = reasons(&p);
    assert!(
        text.contains("only 18 mm thick") && text.contains("only 22 mm long"),
        "{text}"
    );

    let mut p = project();
    p.base.material = Material::SOFTWOOD;
    assert!(reasons(&p).contains("no cutting settings for softwood"));

    let mut p = project();
    p.tools[0].cutting[0].rpm = 15000;
    assert!(reasons(&p).contains("tops out at 13000 rpm"));

    let mut p = project();
    p.steps[0].region_ids.clear();
    assert!(reasons(&p).contains("has no shapes"));

    let mut p = project();
    p.tools[0].diameter = 30.0;
    p.tools[0].cutting[0].stepover = 10.0;
    assert!(reasons(&p).contains("too wide to fit"));

    assert!(reasons(&with_inlay(Task::default_vcarve())).contains("Choose a V-bit"));
    assert!(build_pocket(&project(), "nope").unwrap_err()[0].contains("no longer exists"));
}

#[test]
fn scale_and_mirror_are_applied_before_cutting() {
    let mut p = project();
    let design = p.design.as_mut().unwrap();
    design.scale = 2.0;
    design.mirror = true;
    p.steps[0].region_ids = vec![0];
    let built = build_pocket(&p, "j").unwrap();
    // The rectangle spans X 5..35 of a 60 mm page: mirrored 25..55, doubled 50..110.
    let xs: Vec<f64> = built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
        .map(|s| s.to[0])
        .collect();
    let (min, max) = (
        xs.iter().cloned().fold(f64::INFINITY, f64::min),
        xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    );
    // The pocket is half the 0.1 mm allowance larger all round.
    let r = 3.175 / 2.0 - 0.05;
    assert!(
        (min - (50.0 + r)).abs() < 0.01 && (max - (110.0 - r)).abs() < 0.01,
        "cut spans X {min}..{max}"
    );
}

/// 2 mm engagement plus 0.3 mm glue gap with the 60 degree bit and the
/// 3.175 mm end mill.
pub(crate) fn vcarve_project(clearing: bool) -> Project {
    let mut p = with_inlay(Task::Vcarve {
        start_depth: 0.0,
        engagement_depth: 2.0,
        glue_gap: 0.3,
        saw_gap: 1.5,
        plug_margin: 6.0,
        plug_thickness: 8.0,
        cut_out: false,
        tabs: false,
        clearing_tool_ids: if clearing {
            vec!["t-endmill".into()]
        } else {
            vec![]
        },
        vbit_tool_id: Some("t-vbit".into()),
        relief: false,
        tuning: Default::default(),
    });
    p.tools[1].cutting = vec![CuttingSettings::new(
        Material::HARDWOOD,
        12000,
        500.0,
        150.0,
        0.2,
        1.0,
    )];
    p
}

#[test]
fn the_machine_and_the_setup_shape_the_files() {
    let mut p = project();
    if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
        *tabs = true;
    }
    p.machine.first_tool = 7;
    p.setup = Setup {
        safe_height: 8.0,
        plunge_clearance: 2.0,
        through_cut: 0.5,
        tab_width: 6.0,
        tab_spacing: 20.0,
        tab_thickness: 1.5,
        cut_out_border: 5.0,
        ..Setup::default()
    };
    let insert = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(insert.problems, vec![]);
    let built = &insert.built;
    assert!(built.gcode.contains("M6 T7") && !built.gcode.contains("M6 T1"));
    assert_eq!(built.stats.per_tool[0].number, 7);
    // Travel at 8 mm, never at the usual 5.
    assert!(built.gcode.contains("Z8.000") && !built.gcode.contains("Z5.000"));
    // A 4 mm board cut 0.5 mm past its bottom, with tabs 1.5 mm thick.
    assert_eq!(built.stock.through, 0.5);
    assert!(built.gcode.contains("Z-4.500") && built.gcode.contains("Z-2.500"));
    assert!(
        built
            .notes
            .iter()
            .any(|w| w.contains("tabs 6 mm wide and 1.5 mm thick")),
        "{:?}",
        built.notes
    );
    let usual = {
        let mut q = p.clone();
        q.setup.tab_spacing = 40.0;
        build(&q, "j", Part::Plug).unwrap()
    };
    let tabs = |b: &Built| b.gcode.matches("Z-2.500").count();
    assert!(tabs(built) > tabs(&usual), "closer tabs, more of them");

    // The pocket: rapid descents stop 2 mm above the material.
    let pocket = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(pocket.problems, vec![]);
    assert!(
        pocket.built.gcode.contains("G0 Z2.000"),
        "{}",
        pocket.built.gcode
    );

    // The machine's limits and name are the project's.
    p.machine.name = "Small mill".into();
    p.machine.travel = [20.0, 200.0];
    let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
    assert!(
        reasons.contains("The pocket spans")
            && reasons.contains("more than the Small mill can travel (20 mm)"),
        "{reasons}"
    );
    p.machine.travel = [300.0, 200.0];
    p.machine.max_rpm = 8000;
    let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
    assert!(
        reasons.contains("Small mill spindle tops out at 8000 rpm"),
        "{reasons}"
    );
}

/// The 3.175 mm end mill's 6 mm big brother.
pub(crate) fn big_end_mill() -> Tool {
    let mut big = end_mill();
    big.id = "t-big".into();
    big.name = "Big 6 mm".into();
    big.diameter = 6.0;
    big.shank_diameter = 6.0;
    big.cutting[0].stepover = 2.4;
    big
}

/// The fixture with a 4.5 mm end mill before its own, whose 3 mm of
/// cutting edge do for the 2 mm pocket and not for the 4 mm insert board,
/// which is cut 4.2 mm deep. The shapes are 5 mm apart.
pub(crate) fn short_and_long() -> Project {
    let mut p = project();
    let mut big = big_end_mill();
    big.diameter = 4.5;
    p.tools.push(big);
    set_clearing(&mut p, &["t-big", "t-endmill"]);
    p.tools[0].flute_length = Some(3.0);
    p
}

/// A version 8 project ramps at its setup's angle everywhere, as it did,
/// whatever angles its materials are given; said to ramp by material, it
/// takes them.
#[test]
fn a_version_8_project_builds_as_it_did() {
    let mut old = crate::project::project_from_file_json(include_str!("../../../tests/fixtures/project-v8.json")).unwrap();
    assert!(!old.setup.ramp_by_material);
    // Rows for every material each tool cuts, so that every file is made.
    for tool in &mut old.tools {
        for material in [Material::HARDWOOD, Material::SOFTWOOD] {
            if tool.cutting_for(&material).is_none() {
                tool.cutting.push(CuttingSettings::new(material, 12000, 600.0, 90.0, 1.27, 0.62));
            }
        }
    }
    let all = |p: &Project| -> Vec<Option<String>> {
        p.steps
            .iter()
            .flat_map(|s| [Part::Pocket, Part::Plug].map(|part| build(p, &s.id, part).ok().map(|b| b.gcode)))
            .collect()
    };
    let before = all(&old);
    assert_eq!(before.iter().filter(|g| g.is_some()).count(), 4);
    old.ramp_angles = [("hardwood".to_string(), 20.0), ("softwood".to_string(), 1.0)].into();
    assert_eq!(all(&old), before);
    // With the usual setup the angles are taken; without them, the file is
    // the same as before.
    old.setup.ramp_by_material = true;
    assert_ne!(all(&old), before);
    old.ramp_angles.clear();
    assert_eq!(all(&old), before);
}

#[test]
fn ramps_are_straight_cuts_or_arcs_and_not_runs_of_short_ones() {
    // Cuts that go down while they travel, by their length in the plane.
    let ramps = |gcode: &str| -> (usize, usize) {
        let (mut at, mut all, mut short) = ([0.0_f64; 2], 0, 0);
        for line in gcode.lines() {
            let word = |c: char| {
                line.split(' ')
                    .find_map(|w| w.strip_prefix(c))
                    .and_then(|v| v.parse::<f64>().ok())
            };
            let to = [word('X').unwrap_or(at[0]), word('Y').unwrap_or(at[1])];
            let moved = distance(at, to);
            if line.starts_with("G1 ") && word('Z').is_some() && moved > 0.0 {
                all += 1;
                if moved < 0.5 {
                    short += 1;
                }
            }
            if line.starts_with('G') {
                at = to;
            }
        }
        (all, short)
    };
    // One tool round a rectangle and an L, seven passes each, with a
    // pass along the walls: every way down is on a straight side.
    let insert = build(&project(), "j", Part::Plug).unwrap();
    let (all, short) = ramps(&insert.gcode);
    assert!(short == 0 && all > 10 && all < 80, "{all} ramps, {short} short");
    assert!(insert.stats.lines < 400, "{} lines", insert.stats.lines);
    // The three stages of a mirrored insert, tabs and all.
    let mut p = short_and_long();
    if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
        *tabs = true;
    }
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);
    // The long tool's two stages: the short one, between them, clears
    // slivers in the corners, on paths no longer than they are.
    let stages: Vec<&str> = cut.built.gcode.split("M6 T").collect();
    assert_eq!(stages.len(), 4);
    for stage in [stages[1], stages[3]] {
        let (all, short) = ramps(stage);
        assert!(all > 5 && short <= 1, "{all} ramps, {short} short");
    }

    // A disc has no straight side: its ramps go down round it as arcs.
    let mut p = project();
    let design = p.design.as_mut().unwrap();
    design.regions[0].outer = (0..120)
        .map(|i| {
            let a = (i as f64 * 3.0).to_radians();
            [20.0 + 12.0 * a.cos(), 17.0 + 12.0 * a.sin()]
        })
        .collect();
    p.steps[0].region_ids = vec![0];
    let cut = preview(&p, "j", Part::Plug).unwrap();
    assert_eq!(cut.problems, []);
    let (_, short) = ramps(&cut.built.gcode);
    assert_eq!(short, 0);
    let helical = cut
        .built
        .gcode
        .lines()
        .filter(|l| (l.starts_with("G2 ") || l.starts_with("G3 ")) && l.contains(" Z"))
        .count();
    assert!(helical >= 7, "{helical} helical arcs");
}

pub(crate) fn backer_project() -> Project {
    let mut p = project();
    if let Task::Flat { insert_style, .. } = &mut p.steps[0].task {
        *insert_style = InsertStyle::Backer;
    }
    p
}

// Plain operations on the stock.

/// The test board with one plain operation on the rectangle, and the
/// V-bit given cutting settings.
fn op_project(task: Task) -> Project {
    let mut p = with_inlay(task);
    p.steps[0].name = "Op".into();
    p.steps[0].region_ids = vec![0];
    p.tools[1].cutting = vec![CuttingSettings::new(
        Material::HARDWOOD,
        12000,
        500.0,
        150.0,
        0.2,
        1.0,
    )];
    p
}

fn cuts(built: &Built) -> Vec<[f64; 3]> {
    built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
        .flat_map(|s| [s.from, s.to])
        .collect()
}

/// The rectangle of the test board.
fn rectangle() -> Region {
    Region::new(vec![[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]])
}

/// A pocket whose end mill also has a row for the profile `key`, with a
/// feed of 250, and is set to run it.
fn pocket_on_profile(key: &str, adaptive: Option<bool>) -> Project {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    let mut row = p.tools[0].cutting[0].clone();
    row.profile = Some(key.into());
    row.feed = 250.0;
    p.tools[0].cutting.push(row);
    p.profiles = vec![Profile {
        key: key.into(),
        label: "Face finish".into(),
        note: None,
        level: None,
        ramping: false,
        adaptive,
        lubricated: false,
        slot: false,
    }];
    p.steps[0]
        .row_profiles
        .insert("t-endmill".into(), key.into());
    p
}

#[test]
fn a_tool_runs_the_row_of_the_profile_chosen_for_it() {
    let chosen = pocket_on_profile("face_finish", None);
    let built = build(&chosen, "j", Part::Pocket).unwrap();
    assert!(built.gcode.contains("F250") && !built.gcode.contains("F600"));
    assert!(built
        .notes
        .iter()
        .any(|w| w.contains("runs its Face finish row") && w.contains("feed 250")));

    // Without a choice it runs the plain row, as before.
    let mut plain = chosen.clone();
    plain.steps[0].row_profiles.clear();
    let built = build(&plain, "j", Part::Pocket).unwrap();
    assert!(built.gcode.contains("F600") && !built.gcode.contains("F250"));
    assert!(!built.warnings.iter().any(|w| w.contains("runs its")));

    // A choice for a tool the step does not use changes nothing.
    let key = "t-endmill".to_string();
    let choice = plain.steps[0].row_profiles.insert("t-other".into(), key);
    assert_eq!(choice, None);
    assert!(build(&plain, "j", Part::Pocket)
        .unwrap()
        .gcode
        .contains("F600"));

    // The file keeps the choice and the profile it names.
    let read =
        crate::project::project_from_file_json(&crate::project::project_to_file_json(&chosen))
            .unwrap();
    assert_eq!(read.steps[0].row_profiles, chosen.steps[0].row_profiles);
    assert_eq!(read.profiles, chosen.profiles);
}

#[test]
fn a_row_for_adaptive_clearing_is_refused() {
    // Told by the profile, or by its key when the project has no copy.
    let by_flag = pocket_on_profile("fast", Some(true));
    let mut by_key = pocket_on_profile("adaptive", None);
    by_key.profiles.clear();
    for p in [by_flag, by_key] {
        let errors = build(&p, "j", Part::Pocket).unwrap_err();
        assert!(errors[0].contains("adaptive clearing"), "{errors:?}");
    }
    // A profile called adaptive that says it is not one may be used.
    let allowed = pocket_on_profile("adaptive", Some(false));
    assert!(build(&allowed, "j", Part::Pocket).is_ok());
}

#[test]
fn a_chosen_row_the_tool_lacks_is_an_error_that_names_it() {
    let mut p = pocket_on_profile("face_finish", None);
    p.tools[0].cutting.pop();
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(
        errors[0].contains("has no Face finish row for hardwood"),
        "{errors:?}"
    );
}

#[test]
fn a_step_in_another_material_uses_its_rows_and_builds_without_a_warning_of_it_being_unproven() {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    let aluminum = Material::new("aluminum");
    p.base.material = aluminum.clone();
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(errors[0].contains("no cutting settings for aluminum"));

    let mut row = p.tools[0].cutting[0].clone();
    row.material = aluminum;
    row.feed = 180.0;
    p.tools[0].cutting.push(row);
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert!(built.gcode.contains("F180") && !built.gcode.contains("F600"));
    // Cut in a material other than the woods, it carries no warning that
    // the toolpaths are unproven there.
    assert!(!built.before.iter().chain(&built.warnings).any(|w| w.contains("proven") || w.contains("test piece")), "{:?} {:?}", built.before, built.warnings);
}

/// The stock's material is for what is cut in the stock; an inlay's own
/// is for its plug, which is cut from another board.
#[test]
fn a_pocket_is_cut_in_the_stocks_material_and_a_plug_in_the_inlays() {
    let mut p = project();
    p.steps[0].material = Material::SOFTWOOD;
    assert!(build(&p, "j", Part::Pocket).is_ok());
    let errors = build(&p, "j", Part::Plug).unwrap_err();
    assert!(
        errors[0].contains("no cutting settings for softwood"),
        "{errors:?}"
    );
    // An operation has no material of its own.
    let mut op = op_project(Task::Pocket {
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.5,
        start_depth: 0.0,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    op.steps[0].material = Material::SOFTWOOD;
    assert!(build(&op, "j", Part::Pocket).is_ok());
}

#[test]
fn a_step_runs_a_tool_at_the_numbers_it_changes() {
    use crate::project::CutOverride;
    let mut p = pocket_on_profile("face_finish", None);
    let on_row = build(&p, "j", Part::Pocket).unwrap();
    assert!(on_row.gcode.contains("F250") && on_row.gcode.contains("S12000"));
    p.steps[0].cut_overrides.insert(
        "t-endmill".into(),
        CutOverride {
            rpm: Some(9000),
            feed: Some(333.0),
            ..Default::default()
        },
    );
    let changed = build(&p, "j", Part::Pocket).unwrap();
    assert!(changed.gcode.contains("F333") && !changed.gcode.contains("F250"));
    assert!(changed.gcode.contains("S9000") && !changed.gcode.contains("S12000"));
    // A change for a tool the step does not use does nothing.
    let other = p.steps[0].cut_overrides.remove("t-endmill").unwrap();
    p.steps[0].cut_overrides.insert("t-other".into(), other);
    assert_eq!(build(&p, "j", Part::Pocket).unwrap().gcode, on_row.gcode);
    // The numbers are checked as a row's are.
    let wide = CutOverride {
        stepover: Some(50.0),
        ..Default::default()
    };
    p.steps[0].cut_overrides.insert("t-endmill".into(), wide);
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(errors[0].contains("stepover of 50 mm"), "{errors:?}");
    let fast = CutOverride {
        rpm: Some(90000),
        ..Default::default()
    };
    p.steps[0].cut_overrides.insert("t-endmill".into(), fast);
    let errors = build(&p, "j", Part::Pocket).unwrap_err();
    assert!(errors[0].contains("tops out"), "{errors:?}");
}

pub(crate) fn three_ops() -> Project {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        depth: 2.0,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    p.base.thickness = 6.0;
    p.steps[0].name = "Recess".into();
    let mut outline = p.steps[0].clone();
    outline.id = "c".into();
    outline.name = "Outline".into();
    outline.region_ids = vec![0, 1];
    outline.task = Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side: Side::Outside,
        depth: None,
        start_depth: 0.0,
        tabs: true,
        tool_id: Some("t-endmill".into()),
    };
    let mut bevel = p.steps[0].clone();
    bevel.id = "v".into();
    bevel.name = "Bevel".into();
    bevel.task = Task::Chamfer {
        start_depth: 0.0,
        side: Side::Inside,
        width: 1.0,
        tip_clearance: DEFAULT_TIP_CLEARANCE,
        tool_id: Some("t-vbit".into()),
    };
    p.steps.push(outline);
    p.steps.push(bevel);
    p
}

#[test]
fn curves_are_written_as_arcs() {
    // A disc of 30 mm in the middle of the board, as a flat pocket.
    let mut p = project();
    let circle: Vec<[f64; 2]> = (0..240)
        .map(|i| {
            let a = (i as f64 * 1.5).to_radians();
            [30.0 + 15.0 * a.cos(), 20.0 + 15.0 * a.sin()]
        })
        .collect();
    p.design.as_mut().unwrap().regions[0].outer = circle;
    p.steps[0].region_ids = vec![0];
    let preview = preview(&p, "j", Part::Pocket).unwrap();
    assert_eq!(preview.problems, []);
    let built = &preview.built;
    let arcs = built
        .gcode
        .lines()
        .filter(|l| l.starts_with("G2 ") || l.starts_with("G3 "))
        .count();
    assert!(arcs > 20, "{arcs} arcs");
    // Far fewer lines than the same moves written straight.
    let straight = carvera::write(&built.program).lines().count();
    assert!(
        (built.stats.lines as usize) < straight / 3,
        "{} lines against {straight}",
        built.stats.lines
    );
    // The same cutting, and the same pocket: round, 2 mm deep.
    let written: f64 = gcode::interpret(&carvera::write(&built.program))
        .unwrap()
        .cutting_length();
    assert!((built.stats.cutting_length - written).abs() < 2e-3 * written);
    let map = &preview.map;
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let q = map.centre(ix, iy);
            let d = ((q[0] - 30.0).powi(2) + (q[1] - 20.0).powi(2)).sqrt();
            let z = map.at(ix, iy) as f64;
            if d < 15.0 - 2.0 * map.cell {
                assert!((z + 2.0).abs() < 1e-4, "{z} at {d} mm from the middle");
            } else if d > 15.05 + 2.0 * map.cell {
                assert_eq!(z, 0.0, "cut {d} mm from the middle");
            }
        }
    }
}

#[test]
fn walls_are_left_for_one_pass_at_the_end_and_come_out_the_same() {
    let finished = preview(&project(), "j", Part::Pocket).unwrap();
    let mut plain = project();
    plain.setup.finish_allowance = 0.0;
    let unfinished = preview(&plain, "j", Part::Pocket).unwrap();
    assert_eq!(finished.problems, []);
    // The same pocket either way.
    let (worst, share) = compare(&finished.map, &unfinished.map, 0.05);
    assert!(
        share < 0.002,
        "{share} of the cells differ, by up to {worst} mm"
    );
    assert_eq!(finished.built.cuttable, unfinished.built.cuttable);
    // With the allowance, clearing keeps 0.1 mm from the walls until the
    // floor is reached; only the pass at full depth touches them.
    let wanted = &finished.built.pocket;
    let reach = |q: [f64; 3]| {
        wanted
            .iter()
            .map(|r| r.distance_to_boundary([q[0], q[1]]))
            .fold(f64::INFINITY, f64::min)
    };
    let radius = 3.175 / 2.0;
    let (mut at_wall, mut short) = (0, 0);
    for s in finished
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| !s.rapid)
    {
        let d = reach(s.to);
        if d < radius + 0.05 {
            at_wall += 1;
            // The way down to the floor is a ramp along the wall: its
            // steps are not level cuts, though the shortest round to one height.
            if s.to[2] > -2.0 + 1e-6 && s.from[2] == s.to[2] && s.length() > 0.05 {
                short += 1;
            }
        }
    }
    assert!(at_wall > 20);
    assert_eq!(short, 0, "level cuts along the wall above the floor");
    // Without it, every depth pass runs along the walls.
    let passes_at_wall = unfinished
        .built
        .interpreted
        .segments
        .iter()
        .filter(|s| {
            !s.rapid
                && s.from[2] == s.to[2]
                && s.to[2] > -2.0 + 1e-6
                && reach(s.to) < radius + 0.05
        })
        .count();
    assert!(passes_at_wall > 20);
}

/// The test board, 8 mm thick, with a drilling of three Ø3 mm circles.
pub(crate) fn drill_project(depth: Option<f64>, start_depth: f64) -> Project {
    let mut p = op_project(Task::Drill {
        depth,
        depth_of: DrillDepth::Point,
        start_depth,
        pause: 0,
        tool_id: Some("t-drill".into()),
    });
    p.base.thickness = 8.0;
    p.tools.push(twist_drill());
    let design = p.design.as_mut().unwrap();
    design.regions.push(drawn_circle(10, [50.0, 30.0], 3.0));
    design.regions.push(drawn_circle(11, [10.0, 10.0], 3.0));
    design.regions.push(drawn_circle(12, [30.0, 10.0], 3.0));
    p.steps[0].region_ids = vec![10, 11, 12];
    p
}



/// The test board, 8 mm thick and in brass, with an M4×0.7 thread
/// `depth` deep in one hole drawn 3.3 mm wide at X20 Y15, in one pass
/// and not run twice: the plan's sample.
pub(crate) fn thread_project(depth: Option<f64>, hand: Hand) -> Project {
    let mut p = op_project(Task::Thread {
        diameter: 4.0,
        pitch: 0.7,
        hand,
        depth,
        start_depth: 0.0,
        hole: None,
        holes_there: false,
        passes: Some(1),
        spring: false,
        looser: 0.0,
        tool_id: Some("t-m4".into()),
    });
    p.base.thickness = 8.0;
    p.base.material = Material::new("brass");
    p.tools.push(m4_thread_mill());
    let design = p.design.as_mut().unwrap();
    design.regions.push(drawn_circle(10, [20.0, 15.0], 3.3));
    p.steps[0].region_ids = vec![10];
    p
}
