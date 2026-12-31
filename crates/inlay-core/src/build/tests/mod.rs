use super::*;
use crate::project::{
    BaseStock, Design, DesignRegion, OriginX, OriginY, Step, WorkOrigin, DEFAULT_TIP_CLEARANCE,
};
use crate::tools::fixtures::{end_mill, v_bit};
use crate::tools::CuttingSettings;
mod taken_at_once;
mod thread;
use self::thread::*;
mod origin;
use self::origin::*;
pub(crate) mod golden;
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
mod checked_as_if_cut;
mod pocket;
mod facing;
mod finish;
mod clearing;
mod output;
mod general;
mod pieces;
mod mouths;
pub(crate) use self::mouths::floor_then_notch;
pub(crate) use self::levels::a_level_in_an_l;
mod open_ring;
mod turned;
mod turning_tasks;
mod turned_sides;
mod turning_placed;
mod lathe;
mod lathe_at_once;
mod lathe_before_walls;
mod lathe_deep_finish;
mod lathe_far_stem;
mod lathe_finished;
mod lathe_foot_turn;
mod lathe_lowest;
mod lathe_ridges;
mod lathe_roughed;
mod loose_on_a_bar;
mod part_off;
mod part_off_cut;
mod part_off_far;
mod cut_through;
mod counts;
mod driven;
mod driven_stems;
mod driven_stems_joined;
mod faced_bar;
mod not_in_the_file;
mod parts_above;
mod picked_faces;
mod picked_faces_along;
mod picked_faces_angles;
mod picked_faces_feet;
mod picked_faces_gaps;
mod picked_faces_round;
mod picked_faces_round_angles;
mod picked_faces_round_feet;
mod picked_faces_round_refused;
mod picked_faces_round_taken;
mod picked_faces_taken;
mod not_run_by_the_list;
mod refused_by_moves;
mod firmware;
mod sheet;
mod from_version_24;
mod bar;
mod held_bars;
mod scaled_holes;
mod thread_wide_holes;
#[path = "../bar_thread/tests/mod.rs"]
mod bar_thread;
#[path = "../grooves/tests/mod.rs"]
mod grooves;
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
            laid_mirror: false,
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

/// The stepdowns no row may be cut with: 0, below 0, and no number.
const BAD_STEPDOWNS: [f64; 5] = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// What a build says of the tool `name` whose row, with the step's own
/// numbers, steps down by one of [`BAD_STEPDOWNS`].
fn stepdown_words(name: &str, stepdown: f64) -> String {
    let set = if stepdown.is_finite() {
        format!("a stepdown of {} mm", num(stepdown))
    } else {
        "a stepdown that is not a number".to_string()
    };
    format!("\"{name}\" is set to {set}. A stepdown must be greater than 0.")
}

/// `p` with every row of the tool `id` set to step down by `stepdown`.
fn with_stepdown(p: &Project, id: &str, stepdown: f64) -> Project {
    let mut p = p.clone();
    for row in &mut p.tools.iter_mut().find(|t| t.id == id).unwrap().cutting {
        row.stepdown = stepdown;
    }
    p
}

/// Builds `part` of the step `step` of `p` with the rows of the tool `id`
/// set to each of [`BAD_STEPDOWNS`] in turn, and checks that each build is
/// refused in the words for it alone.
fn refuses_bad_stepdowns(p: &Project, step: &str, part: Part, id: &str) {
    let name = p.tools.iter().find(|t| t.id == id).unwrap().name.clone();
    for stepdown in BAD_STEPDOWNS {
        let refused = build(&with_stepdown(p, id, stepdown), step, part).map(|_| ());
        assert_eq!(refused, Err(vec![stepdown_words(&name, stepdown)]), "{id} {stepdown}");
    }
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
