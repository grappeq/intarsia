//! The stem that a lathe profile leaves at a held far end of its part: as thick as the one at
//! the low end, held against that one in the stock as it is cut; a cut into it; and the part
//! once both its ends are parted off. On a bar 14 across.

use super::driven::{covers, cuts, drawn, facing, hole_of, holed_at, of, of_necks, two};
use super::driven_stems::{into, into_far, stems, THICK};
use super::lathe_finished::{OVER, UNDER};
use super::lathe_roughed::{cut, cut_as_built, furthest_under, mill_of, moves_of, outline, reads_back, round_bar, scene_of, stands, whole, BAR, CELL, LOW, R};
use super::part_off_far::far_off;
use super::parts_above::with_askew;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::around::{cut_into, lines_of, Around};
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{about_the_axis, turned};
use crate::model::Triangle;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};
use crate::turn::tests::{contour, pocket};

const LONG: f64 = 20.0;
const HIGH: f64 = LOW + LONG;

/// A part that is the same from both its ends, `half` being the first half of it.
fn both_ways(half: &[[f64; 2]]) -> Vec<[f64; 2]> {
    half.iter().copied().chain(half.iter().rev().map(|[x, r]| [LONG - x, *r])).collect()
}

/// Half a ball of 5 at both ends.
fn domed() -> Vec<[f64; 2]> {
    both_ways(&(0..=24).map(|i| std::f64::consts::FRAC_PI_2 * f64::from(i) / 24.0).map(|t| [5.0 - 5.0 * t.cos(), 5.0 * t.sin()]).collect::<Vec<_>>())
}

/// A blunt point of 0.3 at both.
fn coned() -> Vec<[f64; 2]> {
    both_ways(&[[0.0, 0.3], [4.7, 5.0]])
}

/// What was cut into the part at the most.
fn cut_of(part: &[Triangle], stock: &Around) -> Option<f64> {
    let bar = round_bar(CELL);
    let part: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect();
    cut_into(&lines_of(&part, &bar), &bar.map().z, stock, 0.01).map(|cut| cut.most)
}

/// At both ends the bar stands half as thick as the part within the mill's width of its end,
/// and 2 mm at the least; the ends are finished down to it and nothing of the part is cut.
#[test]
fn the_stem_is_as_thick_at_both_ends() {
    // Square at its ends, which the mill does not come over: the bar stands up to as thick there.
    let thin = both_ways(&[[0.0, 1.2], [6.0, 1.2], [6.0, 5.0]]);
    for (profile, tool, square) in [(domed(), "t-endmill", 0.0), (domed(), "wide", 0.0), (coned(), "t-endmill", 0.0), (thin, "t-endmill", 0.2)] {
        let part = about_the_axis(&turned(&profile, 90), 7.0);
        let is = outline(&part);
        for far in [Far::Tailstock, Far::Chuck(3.0)] {
            let mut scene = scene_of(&part, far, lathe("x", |task| task.clearing_tool_ids = vec![tool.into()]));
            scene.p.tools.push(mill_of("wide", 6.0));
            let file = whole(&scene, "x");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, []);
            assert_eq!(cut_of(&part, &stock), None);
            assert!(furthest_under(&stock, &is).0 < 0.003, "{:?}", furthest_under(&stock, &is));
            let width = file.program.tools[0].tool.diameter;
            let stem = f64::max(2.0, is.furthest(HIGH - width, HIGH)) / 2.0;
            // At the end's own tip, or beside it.
            for [from, to] in [[LOW - 0.6 * width, LOW], [HIGH, HIGH + 0.6 * width]] {
                let [most, least] = stands(&stock, from, to);
                assert!(least >= stem - UNDER && most <= stem + OVER + 0.05 + square, "{tool} {from}: {most} {least} {stem}");
            }
            assert!(stands(&stock, 0.0, BAR[0] - 3.0)[1] >= f64::min(stem, 1.0) - UNDER);
            // No further past the part than the mill is wide, at either.
            assert_eq!(stands(&stock, HIGH + width + CELL, 80.0), [7.0; 2]);
            assert_eq!(stands(&stock, 5.0, LOW - width - CELL), [7.0; 2]);
            assert!(file.parted.is_empty() && file.means.neck.is_none());
            assert!(!file.warnings.iter().any(|line| line.contains("far end")), "{:?}", file.warnings);
        }
    }
}

/// Beside a square end, which the mill does not come over, the bar stands thicker: as thick at
/// the one as at the other, for a part with a groove and set straight by a turn that is no quarter.
#[test]
fn beside_square_ends_it_is_as_thick_at_both() {
    let grooved = about_the_axis(&turned(&both_ways(&[[0.0, 5.0], [6.0, 5.0], [6.0, 3.5]]), 90), 17.0);
    for (part, turn) in [(turned(&[[0.0, 5.0], [LONG, 5.0]], 90), 0.0), (grooved, -30.0)] {
        let scene = with_askew(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR), &part, turn, LOW).steps(vec![to("t", 37.3), lathe("x", |_| ())]);
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        let [low, high] = [[LOW - 1.2 * R, LOW - CELL], [HIGH + CELL, HIGH + 1.2 * R]].map(|[from, to]| stands(&stock, from, to));
        assert!((low[1] - high[1]).abs() < 0.02 && (low[0] - high[0]).abs() < 0.05, "{turn}: {low:?} {high:?}");
        assert!(high[1] >= 2.5 - UNDER && high[0] < 5.1, "{turn}: {high:?}");
        // What is said of it is what stands there.
        if turn == 0.0 {
            assert!((2.0 * high[1] - THICK.parse::<f64>().unwrap()).abs() < 0.05, "{high:?}");
        }
    }
}

/// With less room than the slot of a parting off asks for, the profile is cut, and its mills
/// stay off what holds the bar.
#[test]
fn it_needs_no_room_for_a_slot() {
    let part = turned(&domed(), 90);
    for far in [Far::Tailstock, Far::Chuck(8.0)] {
        let end = if let Far::Chuck(holds) = far { BAR[0] - holds } else { BAR[0] };
        // From the part's end to what holds the bar.
        for room in [2.5, 3.5] {
            let low = end - LONG - room;
            let scene = |step: Step| Scene::bar_of(BarShape::Round, far, BAR).with(&part, low, [0.0; 2]).steps(vec![step]);
            assert!(scene(far_off("x", 1, 2.0)).why("x")[0].contains("too near"));
            let scene = scene(lathe("x", |_| ()));
            let file = whole(&scene, "x");
            assert!(!file.warnings.iter().any(|line| line.contains("far end")), "{:?}", file.warnings);
            let edge = moves_of(&scene.p, &file, 1).iter().map(|m| m.stroke.from[0].max(m.stroke.to[0]) + R).fold(0.0, f64::max);
            assert!(edge > low + LONG && edge <= f64::min(end, low + LONG + 2.0 * R), "{edge} {end}");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, []);
            assert!(stands(&stock, low + LONG, end)[1] >= 1.0 - UNDER);
        }
    }
}

/// The profile, the far end parted off and then the chuck's: each on what the one before left.
/// All of the part stands in its shape but for the necks, its rounded ends finished to them by
/// a mill that is not the profile's.
#[test]
fn parted_off_at_both_ends_the_part_has_its_shape() {
    for (profile, far_neck, near_neck) in [(domed(), 2.0, 2.0), (domed(), -0.3, 2.0), (coned(), 2.0, 0.0)] {
        let part = about_the_axis(&turned(&profile, 90), 7.0);
        let is = outline(&part);
        let narrow = |mut step: Step| {
            let Task::PartOff(task) = &mut step.task else { unreachable!() };
            task.tool_id = Some("narrow".into());
            step
        };
        let near = part_off("near", |task| task.neck = near_neck);
        let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, LOW, [0.0; 2]).steps(vec![lathe("turned", |_| ()), narrow(far_off("far", 1, far_neck)), narrow(near)]);
        scene.p.tools.push(mill_of("narrow", 2.0));
        let mut stock = round_bar(CELL);
        for id in ["turned", "far", "near"] {
            let file = whole(&scene, id);
            let (left, problems) = cut(&scene.p, &file, &moves_of(&scene.p, &file, 1), stock);
            assert_eq!(problems, [], "{id}");
            assert_eq!(covers(&file.warnings), [""; 0], "{id}");
            stock = left;
        }
        assert_eq!(cut_of(&part, &stock), None);
        assert!(furthest_under(&stock, &is).0 < 0.003, "{:?}", furthest_under(&stock, &is));
        let map = stock.map();
        let mut asked = 0;
        for column in (LOW / CELL) as usize + 1..(HIGH / CELL) as usize {
            let x = (column as f64 + 0.5) * map.cell;
            let neck = if x < LOW + LONG / 2.0 { near_neck } else { far_neck };
            let fine = is.at(x);
            // The foot of what stands in the middle.
            if fine < f64::max(neck / 2.0, 0.5) + 0.05 {
                continue;
            }
            let most = (0..map.ny).map(|row| stock.at(column, row)).fold(0.0, f64::max);
            let square = ((is.at(x + 0.02) - is.at(x - 0.02)) / 0.04).atan().cos();
            assert!((most - fine) * square < 0.041, "{far_neck} {near_neck} at {}: {most} on {fine}", x - LOW);
            asked += 1;
        }
        assert!(asked as f64 * CELL > LONG - 2.0);
        for ([from, to], neck) in [([LOW - 1.2, LOW], near_neck), ([HIGH, HIGH + 1.2], far_neck)] {
            let [most, least] = stands(&stock, from, to);
            let neck = neck.max(0.0) / 2.0;
            assert!(least >= neck - UNDER && least <= neck + OVER && (neck == 0.0 || most <= neck + OVER), "{neck}: {most} {least}");
        }
    }
}

/// Of a flat past the part's far end, up to 35, as of one past its low end.
#[test]
fn a_cut_into_the_far_stem_is_warned_of_as_into_the_low_one() {
    let first = || lathe("turned", |_| ());
    let far = || [into_far("turned", THICK)];
    let on = |scene: Scene, from: f64, to: f64| stems(&drawn(scene, from, to));
    let deep = |mut step: Step| {
        match &mut step.task {
            Task::Contour { depth, .. } => *depth = Some(6.5),
            Task::Facing { depth, .. } => *depth = 6.5,
            _ => {}
        }
        step
    };
    for step in [pocket("x", 0, 6.5), pocket("x", 0, 3.5), deep(contour("x", 0, vec![])), deep(facing())] {
        for degrees in [0.0, 180.0] {
            assert_eq!(on(two(Far::Tailstock, vec![first(), to("t", degrees), step.clone()]), 35.2, 39.0), far(), "{degrees}");
        }
        // On the part itself, and above the profile.
        assert_eq!(on(two(Far::Tailstock, vec![first(), step.clone()]), 24.0, 31.0), [""; 0]);
        assert_eq!(on(two(Far::Tailstock, vec![step, first()]), 35.2, 39.0), [""; 0]);
    }
    // A flat of the part that runs out past its end takes no more of the stem than of the
    // part, up to half as far from the axis as that reaches.
    let flat = |depth: f64, to: f64| on(two(Far::Tailstock, vec![first(), pocket("x", 0, depth)]), 24.0, to);
    for to in [36.0, 38.0, 42.0] {
        assert_eq!((flat(3.5, to), flat(4.4, to)), (vec![], vec![]));
        assert_eq!((flat(4.6, to), flat(6.5, to)), (far().to_vec(), far().to_vec()));
    }
    // One that only touches the part is none of it.
    assert_eq!(on(two(Far::Tailstock, vec![first(), pocket("x", 0, 3.5)]), 34.5, 42.0), far());
    // All of the bar faced at a slant: into both.
    let mut all = Step { region_ids: Vec::new(), ..facing() };
    let Task::Facing { depth, .. } = &mut all.task else { unreachable!() };
    *depth = 5.5;
    assert_eq!(stems(&two(Far::Tailstock, vec![first(), to("t", 28.6), all])), [into("turned", THICK), into_far("turned", THICK)]);
}

/// None where the stretch ends in the part or the far end is free, nor of a profile that is
/// suppressed; none once that end is parted off, by its own step alone; and none past the stem.
#[test]
fn nothing_is_said_of_a_far_stem_that_is_not_there() {
    let hole = |far: Far, steps: Vec<Step>, x: f64| stems(&holed_at(two(far, steps.into_iter().chain([hole_of(13.0)]).collect()), [x, 7.0]));
    let first = || lathe("turned", |_| ());
    let far = || [into_far("turned", THICK)];
    assert_eq!(hole(Far::Tailstock, vec![first()], 37.0), far());
    assert_eq!(hole(Far::Chuck(6.0), vec![first()], 37.0), far());
    assert_eq!(hole(Far::Tailstock, vec![first()], 40.0), [""; 0]);
    assert_eq!(hole(Far::Tailstock, vec![lathe("turned", |task| task.to = Some(12.0))], 37.0), [""; 0]);
    assert_eq!(hole(Far::Tailstock, vec![Step { suppressed: true, ..first() }], 37.0), [""; 0]);
    assert_eq!(stems(&holed_at(two(Far::Free, vec![lathe("turned", |task| task.model = 2), hole_of(13.0)]), [62.0, 7.0])), [""; 0]);
    // Parted off there the neck is what is cut into. The other end and the other part are not it.
    assert_eq!(hole(Far::Tailstock, vec![first(), far_off("off", 1, 2.0)], 37.0), [""; 0]);
    let neck = holed_at(two(Far::Tailstock, vec![first(), far_off("off", 1, 2.0), hole_of(13.0)]), [37.0, 7.0]);
    assert_eq!(of_necks(&neck), [cuts("into", "off", "2")]);
    assert_eq!(hole(Far::Tailstock, vec![first(), far_off("off", 2, 2.0)], 37.0), far());
    // The step that parts it off, and a second profile of the part.
    for step in [far_off("x", 1, 2.0), far_off("x", 1, -0.3), lathe("x", |_| ())] {
        assert_eq!(stems(&two(Far::Tailstock, vec![first(), step])), [""; 0]);
    }
}

/// Part 1 from 20 to 35, by `profile`, and a cylinder of 10 across from 45 to 60.
fn beside_a_cylinder(profile: &[[f64; 2]], far: Far, turn: f64, steps: Vec<Step>) -> Scene {
    let bar = with_askew(Scene::bar_of(BarShape::Round, far, BAR), &about_the_axis(&turned(profile, 48), 11.0), turn, 20.0);
    let mut scene = bar.with(&turned(&[[0.0, 5.0], [15.0, 5.0]], 48), 45.0, [0.0; 2]).steps(steps);
    scene.p.tools.extend([twist_drill(), mill_of("wide", 6.0), mill_of("narrow", 2.0)]);
    scene
}

/// Its far end a radius of `radius` for the last 5 mm, and then a point.
fn thin_end(radius: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 5.0], [8.0, 5.0], [10.0, radius], [15.0 - radius / 2.0, radius], [15.0, 0.0]]
}

fn past(name: &str, thick: &str) -> String {
    format!("This step cuts past the stem that \"{name}\" above leaves, {thick} mm thick at 35 mm from the jaws' tips: only that stem drives the bar there. Move this step above it.")
}

/// Whatever cuts past a far stem thinner than 4 mm is told so, for a part set straight by any
/// turn; past a thicker one, and past the low one, nothing is said.
#[test]
fn a_cut_past_a_thin_far_stem_is_warned_of() {
    let first = || lathe("turned", |_| ());
    let second = || lathe("x", |task| task.model = 2);
    let of_end = |profile: &[[f64; 2]], far: Far, turn: f64, step: Step| stems(&beside_a_cylinder(profile, far, turn, vec![first(), step]));
    for (far, turn) in [(Far::Tailstock, 0.0), (Far::Chuck(6.0), -30.0), (Far::Tailstock, 17.0)] {
        // At a point 2 mm at the least; beside a thicker end half of it.
        for (radius, thick) in [(1.0, "2"), (1.8, "2"), (3.0, "3"), (3.9, "3.9")] {
            assert_eq!(of_end(&thin_end(radius), far, turn, second()), [past("turned", thick)], "{radius}");
        }
        for radius in [4.0, 4.3, 5.0] {
            assert_eq!(of_end(&thin_end(radius), far, turn, second()), [""; 0], "{radius}");
        }
    }
    let thin = thin_end(1.0);
    // Every kind of step, on the other part or on the bar.
    for step in [part_off("x", |task| task.model = 2), far_off("x", 2, 2.0), far_off("x", 2, -0.3)] {
        assert_eq!(of_end(&thin, Far::Tailstock, 0.0, step), [past("turned", "2")]);
    }
    for step in [pocket("x", 0, 2.0), contour("x", 0, vec![]), facing()] {
        let flat = |from: f64, to: f64| stems(&drawn(beside_a_cylinder(&thin, Far::Tailstock, 0.0, vec![first(), step.clone()]), from, to));
        assert_eq!(flat(46.0, 53.0), [past("turned", "2")]);
        assert_eq!(flat(66.0, 72.0), [past("turned", "2")]);
        assert_eq!(flat(24.0, 31.0), [""; 0]);
    }
    let hole = |steps: Vec<Step>, x: f64| stems(&holed_at(beside_a_cylinder(&thin, Far::Tailstock, 0.0, steps.into_iter().chain([hole_of(3.0)]).collect()), [x, 7.0]));
    assert_eq!(hole(vec![first()], 50.0), [past("turned", "2")]);
    // The bar by the chuck, and the part.
    assert_eq!((hole(vec![first()], 10.0), hole(vec![first()], 25.0)), (vec![], vec![]));
    // Into the stem and past it in one step: of the end one line.
    let both = Step { region_ids: Vec::new(), ..facing() };
    let mut all = beside_a_cylinder(&thin, Far::Tailstock, 0.0, vec![first(), both]);
    let Task::Facing { depth, .. } = &mut all.p.steps[1].task else { unreachable!() };
    *depth = 6.5;
    assert_eq!(stems(&all).iter().filter(|line| line.contains("35 mm from")).collect::<Vec<_>>(), [&into_far("turned", "2")]);
    // In the right order, and blunt parts as ever.
    assert_eq!(stems(&beside_a_cylinder(&thin, Far::Tailstock, 0.0, vec![lathe("other", |task| task.model = 2), lathe("x", |_| ())])), [""; 0]);
    assert_eq!(stems(&two(Far::Tailstock, vec![first(), second()])), [""; 0]);
    // A thin low end, with the part itself past it.
    let low: Vec<[f64; 2]> = thin.iter().rev().map(|[x, r]| [15.0 - x, *r]).collect();
    assert_eq!(of_end(&low, Far::Tailstock, 0.0, pocket("x", 0, 1.0)), [""; 0]);
    assert_eq!(of_end(&low, Far::Tailstock, 0.0, second()), [""; 0]);
}

/// Which steps are told nothing of a thin far stem: those the part's own parting off at that end
/// answers for, and those below a profile that is not there. Of two profiles of a part, and of
/// one of them that goes past the other's stem.
#[test]
fn a_thin_far_stem_that_does_not_drive_the_bar_is_not_said() {
    let thin = thin_end(1.0);
    let first = || lathe("turned", |_| ());
    let second = || lathe("x", |task| task.model = 2);
    let scene = |steps: Vec<Step>| beside_a_cylinder(&thin, Far::Tailstock, 0.0, steps);
    let by = |id: &str, tool: &str| lathe(id, |task| task.clearing_tool_ids = vec![tool.into()]);
    // The parting off of that end, whatever its mill, and one by the chuck.
    for (neck, tool) in [(1.0, "t-endmill"), (0.0, "wide"), (-0.3, "wide")] {
        let off = part_off("x", |task| (task.neck, task.end, task.tool_id) = (neck, End::Far, Some(tool.into())));
        assert_eq!(stems(&scene(vec![first(), off])), [""; 0]);
    }
    assert_eq!(stems(&scene(vec![first(), part_off("x", |_| ())])), [""; 0]);
    // Parted off there the neck is said, or the step refused; at the far end of the other part not.
    let parted = scene(vec![first(), far_off("off", 1, 1.0), second()]);
    assert_eq!((stems(&parted), of_necks(&parted)), (vec![], vec![cuts("past", "off", "1").replace("at 35", "at 34.75")]));
    assert!(of(&scene(vec![first(), far_off("off", 1, 0.0), second()]), "x").unwrap_err()[0].contains("that piece is loose"));
    assert_eq!(stems(&scene(vec![first(), far_off("off", 2, 2.0), lathe("x", |task| (task.model, task.to) = (2, Some(9.0)))])), [past("turned", "2")]);
    // A parting off or a profile that is suppressed is not there, and a stretch that ends in the part leaves no stem.
    assert_eq!(stems(&scene(vec![first(), Step { suppressed: true, ..far_off("off", 1, 1.0) }, second()])), [past("turned", "2")]);
    assert_eq!(stems(&scene(vec![Step { suppressed: true, ..first() }, second()])), [""; 0]);
    assert_eq!(stems(&scene(vec![lathe("turned", |task| task.to = Some(7.0)), second()])), [""; 0]);
    // A second profile of the part: no further with the same mill, past it with a wider one.
    assert_eq!(stems(&scene(vec![first(), lathe("x", |_| ())])), [""; 0]);
    assert_eq!(stems(&scene(vec![first(), by("x", "wide")])), [past("turned", "2")]);
    // Over the longer stem of another profile there is no material any more.
    let over = |steps: Vec<Step>| stems(&holed_at(scene(steps.into_iter().chain([hole_of(2.0)]).collect()), [39.3, 7.0]));
    assert_eq!(over(vec![by("short", "narrow")]), [past("short", "2")]);
    assert_eq!(over(vec![by("short", "narrow"), by("long", "wide")]), [""; 0]);
    // One whose file is not to be run is not named.
    let list = scene(vec![first(), second()]);
    let file = whole(&list, "x");
    let told = crate::build::below_not_run(&list.p, 1, &file, &list.parts, &[0]).unwrap();
    assert!(!told.warnings.iter().any(|line| line.contains("the stem")), "{:?}", told.warnings);
    assert_eq!(file, whole(&list, "x"));
}

/// A profile of the part before one that is cut through at its far end, and of the part itself
/// with the slot's mill, cut nothing past that slot; of the part after it they do, and so does
/// the part's own with a wider mill.
#[test]
fn below_a_far_end_cut_through_a_profile_is_refused_where_it_cuts_past_the_slot() {
    let below = |off: u32, model: u32, tool: &str| {
        let mut scene = two(Far::Tailstock, vec![far_off("far", off, -0.3), lathe("x", |task| (task.model, task.clearing_tool_ids) = (model, vec![tool.into()]))]);
        scene.p.tools.push(mill_of("wide", 6.0));
        of(&scene, "x").map(|_| ())
    };
    let loose = || Err(vec!["\"far\" above cuts the bar through, and this step cuts past its slot: that piece is loose. Move this step above it.".to_string()]);
    assert_eq!(below(2, 1, "t-endmill"), Ok(()));
    assert_eq!(below(2, 1, "wide"), Ok(()));
    assert_eq!(below(1, 1, "t-endmill"), Ok(()));
    assert_eq!(below(1, 1, "wide"), loose());
    assert_eq!(below(1, 2, "t-endmill"), loose());
}

/// A stretch that ends inside the part, a free far end: no mill comes past the part's end, or
/// all past it is turned away.
#[test]
fn a_stretch_inside_the_part_and_a_free_end_leave_no_far_stem() {
    let part = turned(&domed(), 90);
    let cut_by = |far: Far, to: Option<f64>| {
        let scene = scene_of(&part, far, lathe("x", |task| task.to = to));
        cut_as_built(&scene, &whole(&scene, "x"), CELL).0
    };
    let inside = cut_by(Far::Tailstock, Some(12.0));
    assert_eq!(stands(&inside, LOW + 12.0 + 2.0 * R + CELL, 80.0), [7.0; 2]);
    let free = cut_by(Far::Free, None);
    assert!(stands(&free, HIGH + CELL, BAR[0])[0] < 0.6, "{:?}", stands(&free, HIGH + CELL, BAR[0]));
}

#[test]
fn a_profile_to_a_held_far_end_is_the_same_file_twice() {
    for part in [turned(&domed(), 60), about_the_axis(&turned(&coned(), 7), 11.0)] {
        for far in [Far::Tailstock, Far::Chuck(3.0)] {
            let scene = scene_of(&part, far, lathe("x", |_| ()));
            let [first, second] = [0, 1].map(|_| whole(&scene, "x"));
            reads_back(&first);
            assert_eq!(first, second);
        }
    }
    let scene = drawn(two(Far::Tailstock, vec![lathe("turned", |_| ()), pocket("x", 0, 6.5)]), 35.2, 39.0);
    assert_eq!(whole(&scene, "x"), whole(&scene, "x"));
}

/// A file of version 34 of a bar with two parts, held at both ends: profiles with a neck of the
/// default and of other sizes, one of them suppressed and one on picked faces, and partings off
/// at both ends. Of the profiles the necks go, and nothing else changes.
#[test]
fn a_file_of_version_34_loses_the_necks_of_its_profiles_alone() {
    let v34 = include_str!("../../../tests/fixtures/project-v34-turning.json");
    let project = project_from_file_json(v34).unwrap();
    let mut file: serde_json::Value = serde_json::from_str(v34).unwrap();
    let now: serde_json::Value = serde_json::from_str(&project_to_file_json(&project)).unwrap();
    assert_eq!((file["formatVersion"].clone(), now["formatVersion"].clone()), (34.into(), PROJECT_FORMAT_VERSION.into()));
    let mut necks = Vec::new();
    for step in file["project"]["steps"].as_array_mut().unwrap() {
        let task = step["task"].as_object_mut().unwrap();
        if task["type"] == "lathe" {
            necks.push(task.remove("neck").unwrap().as_f64().unwrap());
        }
    }
    assert_eq!(necks, [2.0, 6.4, 0.5, 3.0]);
    assert_eq!(now["project"], file["project"]);
    let parted: Vec<_> = project.steps.iter().filter_map(|step| if let Task::PartOff(off) = &step.task { Some((off.model, off.neck, off.end)) } else { None }).collect();
    assert_eq!(parted, [(2, -0.3, End::Far), (1, 3.0, End::Far), (1, 2.0, End::Chuck)]);
    file["formatVersion"] = PROJECT_FORMAT_VERSION.into();
    assert_eq!(now, file);
    assert_eq!(project_from_file_json(&project_to_file_json(&project)).unwrap(), project);
}
