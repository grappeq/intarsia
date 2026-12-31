//! What parting off leaves, held against the part: its file as it reads back, cut
//! from the round stock, on a bar 14 across. The stock's errors are those of
//! `lathe_finished`.

use super::lathe_finished::{OVER, UNDER};
use super::lathe_roughed::{cut, cut_as_built, furthest_under, mill_of, moves_of, outline, reads_back, round_bar, scene_of, stands, whole, BAR, CELL, LOW, R};
use super::turning_tasks::{lathe, part_off, to, Far, Scene, NOTHING};
use super::*;
use crate::around::{cut_into, lines_of, Around, RoundMove, Stroke};
use crate::axis::BarShape;
use crate::lathe::Outline;
use crate::lathe::tests::shapes::{about_the_axis, skin, test_part, turned, Ring};
use crate::model::Triangle;
use crate::sim::ProblemKind;
use crate::timeline::{timeline_given, Cache};
use crate::views::Shape;

/// How wide the slot is, and how far from the part its two places are apart.
const WIDE: f64 = 1.25 * 2.0 * R;

/// A part whose low end is a half ball of 5, with a point at the axis.
fn domed() -> Vec<[f64; 2]> {
    let mut dome: Vec<[f64; 2]> = (0..=24).map(|i| std::f64::consts::FRAC_PI_2 * f64::from(i) / 24.0).map(|t| [5.0 - 5.0 * t.cos(), 5.0 * t.sin()]).collect();
    dome.push([20.0, 5.0]);
    dome
}

/// One that comes to a blunt point: a cone at 45 degrees from a radius of 0.3.
fn pointed() -> Vec<[f64; 2]> {
    vec![[0.0, 0.3], [4.7, 5.0], [16.0, 5.0]]
}

fn off(neck: f64) -> Step {
    part_off("x", |task| task.neck = neck)
}

fn far_of(neck: f64) -> Far {
    if neck == 0.0 { Far::Tailstock } else { Far::Free }
}

/// Where along the bar the part comes to a radius of `across` over two.
fn comes_to(part: &Outline, across: f64) -> f64 {
    (0..).map(|i| LOW + f64::from(i) * 0.001).find(|x| part.at(*x) >= across / 2.0).unwrap()
}

/// What the step cut into the part at the most.
fn into(triangles: &[Triangle], stock: &Around) -> Option<f64> {
    let bar = round_bar(CELL);
    let part: Vec<Triangle> = triangles.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect();
    cut_into(&lines_of(&part, &bar), &bar.map().z, stock, 0.01).map(|cut| cut.most)
}

/// The neck stands as thick as asked over the slot, the end face at its place
/// and square, and nothing of the part is cut. The bar is as it was on both sides.
#[test]
fn a_neck_stands_at_the_square_end_face() {
    let part = turned(&test_part(), 90);
    for (neck, tool) in [(2.0, "t-endmill"), (5.3, "t-endmill"), (2.0, "narrow")] {
        let scene = scene_of(&part, Far::Free, part_off("x", |task| (task.neck, task.tool_id) = (neck, Some(tool.into()))));
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        let width = file.program.tools[0].tool.diameter;
        let [most, least] = stands(&stock, LOW - 0.7 * width, LOW);
        assert!(least >= neck / 2.0 - UNDER && most <= neck / 2.0 + OVER, "{neck} {tool}: {most} {least}");
        assert_eq!(stands(&stock, LOW, BAR[0]), [7.0; 2]);
        assert_eq!(stands(&stock, 0.0, LOW - 1.25 * width - CELL), [7.0; 2]);
        assert!(stands(&stock, LOW - 1.25 * width, LOW)[0] < neck / 2.0 + 0.6);
        assert_eq!(into(&part, &stock), None);
        assert_eq!(file.parted, [Parted { model: 1, neck, at: LOW, end: End::Chuck }]);
        // The bar past the part stands: how far it sticks out is said, and nothing else.
        assert!(file.warnings.iter().all(|line| line.starts_with("The bar sticks out ")) && file.left_standing.is_empty(), "{:?}", file.warnings);
        assert!(file.before.contains(&format!("The part hangs on a neck of {} mm. Stop the spindle, then saw it.", num(neck))), "{:?}", file.before);
        assert_eq!(serde_json::to_value(&file).unwrap()["parted"], serde_json::json!([{ "model": 1, "neck": neck, "at": 16.0 }]));
    }
}

/// A rounded and a sloping end are finished down to where they come to the neck's
/// radius, or to the last depth's where the part is cut free.
#[test]
fn a_rounded_low_end_is_finished_down_to_the_neck() {
    for profile in [domed(), pointed()] {
        let part = about_the_axis(&turned(&profile, 90), 7.0);
        let is = outline(&part);
        for neck in [2.0, 0.0] {
            let scene = scene_of(&part, far_of(neck), off(neck));
            let file = whole(&scene, "x");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, []);
            assert_eq!(into(&part, &stock), None);
            assert!(furthest_under(&stock, &is).0 < 0.003, "{:?}", furthest_under(&stock, &is));
            let map = stock.map();
            // Up to half as far out as the part beside its end.
            let (from, to) = ((LOW / CELL) as usize, map.nx);
            let mut asked = 0;
            for column in from..to {
                let x = (column as f64 + 0.5) * map.cell;
                let fine = is.at(x);
                if fine > 2.3 {
                    break;
                }
                let most = (0..map.ny).map(|row| stock.at(column, row)).fold(0.0, f64::max);
                let square = ((is.at(x + 0.02) - is.at(x - 0.02)) / 0.04).atan().cos();
                // Beside the neck, or the core that is cut last, the slope has a foot.
                let foot = comes_to(&is, if neck > 0.0 { neck } else { 1.0 });
                let ridge = if x < foot && neck > 0.0 { 0.0 } else { 0.03 };
                let fine = if x < foot { fine.max(neck / 2.0) } else { fine };
                assert!((most - fine) * square < ridge + 0.011, "{neck} at {}: {most} on {fine}", x - LOW);
                asked += 1;
            }
            assert!(asked > 3);
            let [most, least] = stands(&stock, LOW - 0.7 * 2.0 * R, LOW);
            assert!(least >= neck / 2.0 - UNDER && most <= neck / 2.0 + OVER, "{most} {least}");
            // Where the outline comes to a radius of 1.
            let at = if neck == 0.0 { LOW } else if profile.len() > 3 { LOW + 5.0 - 24f64.sqrt() } else { LOW + 0.7 };
            assert!((file.parted[0].at - at).abs() < 0.01, "{:?} {at}", file.parted);
            assert!(file.left_standing.is_empty(), "{:?}", file.left_standing);
        }
    }
}

/// Right through the bar is cut from side to side, the far end holding it: beside
/// the end face, which is square, and by the very last of the cuts.
#[test]
fn right_through_the_bar_is_through() {
    for (part, far) in [(turned(&test_part(), 90), Far::Tailstock), (turned(&pointed(), 90), Far::Chuck(3.0))] {
        let scene = scene_of(&part, far, off(0.0));
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        assert!(stands(&stock, LOW - 2.0 * R + CELL, LOW)[0] < 0.0011);
        assert_eq!(into(&part, &stock), None);
        // All but the last pass leaves a core of half a millimetre round the axis.
        let moves = moves_of(&scene.p, &file, 1);
        let last = moves.iter().rposition(|m| m.rapid && m.stroke.to[2] < m.stroke.from[2]).unwrap();
        let held = cut(&scene.p, &file, &moves[..last], round_bar(CELL)).0;
        assert!(stands(&held, 0.0, BAR[0])[1] >= 0.5 - UNDER, "{:?}", stands(&held, 0.0, BAR[0]));
        assert!(moves[last..].iter().any(|m| !m.rapid));
        assert_eq!(file.parted[0], Parted { model: 1, neck: 0.0, at: LOW, end: End::Chuck });
        assert!(file.before.iter().any(|line| line == "\"part1.step\" is cut free, 16 mm from the jaws' tips: only the bar's far end holds it then."), "{:?}", file.before);
    }
    assert_eq!(scene_of(&turned(&test_part(), 36), Far::Free, off(0.0)).why("x"), [NOTHING_HOLDS]);
}

/// The stretch along the bar in which the mill may go to the axis: in the slot of a
/// cut right through alone. The file's own moves are in it, and lowered by the
/// thousandth they stay off the axis they are no fault there and one elsewhere.
#[test]
fn the_axis_is_reached_in_the_slot_alone() {
    let part = turned(&test_part(), 36);
    let scene = scene_of(&part, Far::Tailstock, off(0.0));
    let file = whole(&scene, "x");
    let meant = file.means.to_the_axis.unwrap();
    assert!((meant[0] - (LOW - WIDE + R)).abs() < 0.012 && (meant[1] - (LOW - R)).abs() < 0.012, "{meant:?}");
    let mut moves = moves_of(&scene.p, &file, 1);
    for m in &mut moves {
        for z in [&mut m.stroke.from[2], &mut m.stroke.to[2]] {
            *z = if *z < 0.0011 { 0.0 } else { *z };
        }
    }
    let faults = |by: f64| {
        let mut moves = moves.clone();
        moves.iter_mut().for_each(|m| (m.stroke.from[0], m.stroke.to[0]) = (m.stroke.from[0] + by, m.stroke.to[0] + by));
        cut(&scene.p, &file, &moves, round_bar(0.2)).1.iter().filter(|p| p.kind == ProblemKind::ToAxis).count()
    };
    assert_eq!((faults(-0.9), faults(0.0), faults(0.05)), (1, 0, 1));
    assert_eq!(whole(&scene_of(&part, Far::Tailstock, off(2.0)), "x").means, Means { neck: Some(Neck { from: LOW - WIDE, to: LOW, across: 2.0 }), ..Means::default() });
}

/// The measures the tests above stand on find each of these: the slot half a mill
/// too near the part, a neck too thin, and the part moved without the slot.
#[test]
fn a_planted_wrong_cut_is_found() {
    let part = turned(&test_part(), 90);
    let scene = scene_of(&part, Far::Free, off(2.0));
    let file = whole(&scene, "x");
    let changed = |change: &dyn Fn(&mut Stroke)| {
        let mut moves = moves_of(&scene.p, &file, 1);
        moves.iter_mut().for_each(|m| change(&mut m.stroke));
        cut(&scene.p, &file, &moves, round_bar(CELL)).0
    };
    let along = |by: f64| move |s: &mut Stroke| (s.from[0], s.to[0]) = (s.from[0] + by, s.to[0] + by);
    assert_eq!(into(&part, &changed(&|_| ())), None);
    assert!(into(&part, &changed(&along(R))).unwrap() > 4.9);
    // A hair too near it stands in the first of the part's cells.
    assert!(stands(&changed(&along(0.15)), LOW, LOW + CELL)[1] < 1.1);
    let thin = changed(&|s| (s.from[2], s.to[2]) = (s.from[2] - 0.05, s.to[2] - 0.05));
    assert!(stands(&thin, LOW - 2.0, LOW)[1] < 1.0 - 10.0 * UNDER);
    // Without the turn onto the axis the face is not square.
    let round = changed(&|s| for y in [&mut s.from[1], &mut s.to[1]] { *y = y.max(1.588) });
    assert!(stands(&round, LOW - CELL, LOW)[0] > 1.2);
}

/// The part 3 mm further along, turned about the axis: the slot goes with it.
#[test]
fn the_slot_goes_with_the_part() {
    let part = about_the_axis(&turned(&test_part(), 90), 11.0);
    let of = |low: f64| {
        let scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, low, [0.0; 2]).steps(vec![to("t", 37.3), off(2.0)]);
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!((problems, file.parted[0].at), (vec![], low));
        stock
    };
    let [here, there] = [LOW, LOW + 3.0].map(of);
    for (stock, low) in [(&here, LOW), (&there, LOW + 3.0)] {
        assert_eq!(stands(stock, low, BAR[0]), [7.0; 2]);
        let [most, least] = stands(stock, low - 2.0, low);
        assert!(least >= 1.0 - UNDER && most <= 1.0 + OVER, "{most} {least}");
    }
    // Left where it was, the part would be cut into.
    assert!(into(&part, &there).unwrap() > 4.0);
}

/// On its side of the axis for both signs of A, down at two places by turns with the
/// further one first, and never faster than the axis and the row.
#[test]
fn it_goes_down_at_two_places_in_turn_on_the_side_the_top_moves_to() {
    let part = turned(&test_part(), 36);
    let mut files = Vec::new();
    for a_sign in [1, -1] {
        let mut scene = scene_of(&part, Far::Free, off(2.0));
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let file = whole(&scene, "x");
        let moves = moves_of(&scene.p, &file, a_sign);
        let mut slides = 0;
        for m in moves.iter().filter(|m| !m.rapid) {
            let Stroke { from, to, turned } = m.stroke;
            assert!(turned[1] <= turned[0] && to[0] <= from[0], "{m:?}");
            assert!([from[1], to[1]].iter().all(|y| (0.0..R + 0.0011).contains(y)), "{m:?}");
            assert!(m.asks() <= 1800.0);
            slides += usize::from(to[1] < from[1]);
            let (down, turns) = (from[2] - to[2], (turned[1] - turned[0]).abs() / 360.0);
            assert!(turns == 0.0 || down <= 0.62 * turns * 1.01 + 0.002, "{m:?}");
        }
        assert_eq!(slides, 1, "{:?}", moves.iter().filter(|m| m.stroke.to[1] < m.stroke.from[1]).collect::<Vec<_>>());
        // The lowest of each going down, and where: the last is the finish.
        let passes: Vec<[f64; 2]> = moves.chunk_by(|a, b| a.rapid == b.rapid).filter(|pass| !pass[0].rapid).map(|pass| {
            let low = pass.iter().map(|m| m.stroke.to[2]).fold(f64::INFINITY, f64::min);
            [pass[0].stroke.to[0], low]
        }).collect();
        let (slot, finish) = passes.split_at(passes.len() - 1);
        assert_eq!(finish[0], [14.412, 1.0]);
        assert_eq!(slot.len(), 2 * 10);
        for pair in slot.chunks(2) {
            assert!((pair[0][0] - (LOW - WIDE + R)).abs() < 0.001 && (pair[1][0] - (LOW - R - 0.2)).abs() < 0.001 && pair[0][1] == pair[1][1], "{pair:?}");
        }
        assert!(slot.windows(3).step_by(2).all(|w| w[0][1] - w[2][1] <= 0.6201 && w[2][1] < w[0][1]));
        files.push(file);
    }
    let mirrored = |file: &Built| file.gcode.lines().filter(|line| !line.starts_with('(')).map(|line| line.replace(" A-", " A")).collect::<Vec<_>>();
    assert_eq!(mirrored(&files[0]), mirrored(&files[1]));
}

/// The posted file read back goes where the moves go. Built twice it is the same,
/// and it cuts while the bar turns.
#[test]
fn a_file_is_the_same_twice_and_reads_back() {
    for neck in [2.0, 0.0] {
        let scene = scene_of(&turned(&domed(), 60), far_of(neck), off(neck));
        let [first, second] = [0, 1].map(|_| whole(&scene, "x"));
        reads_back(&first);
        assert_eq!(first, second);
        assert!(first.interpreted.segments.iter().any(|s| !s.rapid && s.turns.is_some()));
    }
}

/// Edges shorter than the slot is deep are said by the run, and as long are not.
#[test]
fn edges_shorter_than_the_slot_is_deep_are_said() {
    for (long, said) in [(5.0, true), (6.5, false)] {
        let mut scene = scene_of(&turned(&test_part(), 36), Far::Free, off(2.0));
        scene.p.tools[0].flute_length = Some(long);
        let file = whole(&scene, "x");
        let kinds: Vec<ProblemKind> = cut_as_built(&scene, &file, CELL).1.iter().map(|p| p.kind).collect();
        assert_eq!(kinds.contains(&ProblemKind::Flutes), said, "{long}: {kinds:?}");
    }
}

/// A square bar is cut down all the way round, from the circle its corners sweep.
#[test]
fn a_square_bar_is_parted_off() {
    let part = turned(&[[0.0, 5.5], [18.0, 5.5]], 90);
    for degrees in [0.0, 28.6] {
        let scene = Scene::bar_of(BarShape::Rectangular, Far::Free, [38.0, 12.0]).with(&part, LOW, [0.0; 2]).steps(vec![to("t", degrees), off(2.0)]);
        let file = whole(&scene, "x");
        let bar = Around::uncut(Shape::Rectangular { deep: 12.0, thick: 12.0 }, 38.0, CELL);
        let (stock, problems) = cut(&scene.p, &file, &moves_of(&scene.p, &file, 1), bar);
        assert_eq!(problems, []);
        let [most, least] = stands(&stock, LOW - 2.0, LOW);
        assert!(least >= 1.0 - UNDER && most <= 1.0 + OVER, "{most} {least}");
        assert!(stands(&stock, LOW, 38.0)[1] > 5.99);
    }
}

/// With a bore as wide as the neck it says that the neck holds only a bar not bored yet, and is
/// cut all the same; with a smaller one it says how little joins. A bore is nothing to a cut
/// right through.
#[test]
fn a_neck_at_a_bore_is_cut_and_said() {
    let bored = |radius: f64| {
        // Closed at its floor, 8 along, and open at the low end.
        let mut part = turned(&[[0.0, 6.0], [20.0, 6.0]], 48);
        part.retain(|t| t.iter().any(|p| p[0] > 0.0));
        let at = |x: f64, r: f64, j: usize| {
            let turn = std::f64::consts::TAU * (j % 48) as f64 / 48.0;
            [x, r * turn.cos(), r * turn.sin()]
        };
        for j in 0..48 {
            let [a, b, c, d] = [at(0.0, 6.0, j), at(0.0, 6.0, j + 1), at(0.0, radius, j + 1), at(0.0, radius, j)];
            let [e, f] = [at(8.0, radius, j), at(8.0, radius, j + 1)];
            part.extend([[a, b, c], [a, c, d], [d, c, f], [d, f, e], [e, f, [8.0, 0.0, 0.0]]]);
        }
        about_the_axis(&part, 13.0)
    };
    let why = |radius: f64, neck: f64| scene_of(&bored(radius), far_of(neck), off(neck)).why("x");
    let holed = ["\"part1.step\" has no material within 2 mm across at its low end: the neck holds the part only while the bar is solid there."];
    assert_eq!(why(1.5, 2.0), holed);
    let scene = scene_of(&bored(1.5), Far::Tailstock, off(2.0));
    let file = whole(&scene, "x");
    assert_eq!(file.warnings, holed);
    assert_eq!(file.parted.iter().map(|parted| (parted.neck, parted.at)).collect::<Vec<_>>(), [(2.0, LOW)]);
    let (stock, problems) = cut_as_built(&scene, &file, CELL);
    assert_eq!(problems, []);
    let [most, least] = stands(&stock, LOW - 0.7 * 2.0 * R, LOW);
    assert!(least >= 1.0 - UNDER && most <= 1.0 + OVER, "{most} {least}");
    assert_eq!(stands(&stock, LOW, BAR[0]), [7.0; 2]);
    // A solid part beside the axis: no hole, and the neck meets none of it.
    let rod = turned(&[[0.0, 2.0], [20.0, 2.0]], 36);
    let beside = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&rod, LOW, [4.0, 0.0]).steps(vec![off(2.0)]);
    assert_eq!(beside.why("x"), holed);
    assert_eq!(why(1.5, 0.0), NOTHING);
    assert_eq!(why(0.2, 2.0), NOTHING);
    let said = why(0.8, 2.0);
    let over: f64 = said[0].strip_prefix("The neck joins \"part1.step\" over ").unwrap().strip_suffix(" of its 3.14 mm² only.").unwrap().parse().unwrap();
    assert!((over - std::f64::consts::PI * 0.36).abs() < 0.05, "{said:?}");
    // A part thinner at its end than the neck.
    let thin = scene_of(&turned(&[[0.0, 2.0], [6.0, 2.0], [6.0, 5.0], [16.0, 5.0]], 60), Far::Free, off(6.0)).why("x");
    assert!(thin.len() == 1 && thin[0].starts_with("The neck joins \"part1.step\" over 12.") && thin[0].ends_with(" of its 28.27 mm² only."), "{thin:?}");
    // One as thick as the bar.
    assert_eq!(scene_of(&turned(&[[0.0, 6.0], [16.0, 6.0]], 36), Far::Free, off(14.0)).why("x"), ["There is nothing to cut: the bar is no thicker than the neck."]);
}

#[test]
fn another_part_in_the_slot_refuses_the_step() {
    let part = turned(&[[0.0, 6.0], [20.0, 6.0]], 36);
    let ring = turned(&[[0.0, 5.0], [6.0, 5.0]], 36);
    for (at, refused) in [(30.0 - WIDE - 6.0 - 0.02, false), (30.0 - WIDE - 6.0 + 0.05, true), (23.9, true), (50.5, false)] {
        let scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, 30.0, [0.0; 2]).with(&ring, at, [0.0; 2]).steps(vec![off(2.0)]);
        let says = "\"part2.step\" is in the way: the slot at the low end of \"part1.step\" would cut it. Move one of them along the bar.";
        assert_eq!(scene.why("x"), if refused { vec![says.to_string()] } else { Vec::new() }, "{at}");
    }
}

const FLAT: f64 = 3.5;
const DEGREES: f64 = 28.6;

/// A part 24 long in a bar of 48, with a flat at a slant, and its list: the profile
/// "turned", the flat and the parting off "x". With the radius of its cylinders.
pub(super) fn list(far: Far, neck: f64) -> (Scene, Vec<Triangle>, fn(f64) -> f64) {
    let radius: fn(f64) -> f64 = |x| if x < 6.0 { 5.0 } else if x < 20.0 { 5.5 } else { 4.0 };
    // The side that is up at an angle has its back up at 90.
    let up = (90.0 - DEGREES).to_radians();
    let within = move |x: f64, turn: f64, flat: bool| {
        let r = radius(x);
        let away = (turn - up).cos();
        if flat && away > 0.0 { f64::min(r, FLAT / away) } else { r }
    };
    let mut rings: Vec<Ring> = Vec::new();
    for (x, inside) in [(0.0, 0.0), (6.0, 5.9), (6.0, 6.0), (9.0, 6.5), (9.0, 10.0), (17.0, 10.0), (17.0, 18.0), (20.0, 19.0), (20.0, 21.0), (24.0, 21.0)] {
        let flat = inside == 10.0;
        rings.push((x, Box::new(move |turn| within(inside, turn, flat))));
    }
    let part = skin(&rings, 360);
    let off = part_off("x", |task| task.neck = neck);
    let size = [48.0, BAR[1], BAR[1]];
    let mut scene = Scene::bar_of(BarShape::Round, far, [size[0], size[1]]).with(&part, LOW, [0.0; 2]);
    // The part's shapes seen from the angle: its outline holds the flat.
    let design = scene.p.design.as_mut().unwrap();
    let seen = crate::turn::direction::features_of_direction(&part, None, &design.models[0], size, BarShape::Round, crate::axis::Angle::of(DEGREES).unwrap()).unwrap();
    let outline = seen.shapes.into_iter().find(|shape| shape.feature.kind == crate::project::FeatureKind::Outline).unwrap();
    design.regions.push(DesignRegion { id: 100, color: None, layer: 11, outer: outline.region.outer, holes: outline.region.holes, open: false, feature: Some(outline.feature) });
    let flat = Step { from_model: Some(crate::project::FromModel { margin: 0.0, ..Default::default() }), ..crate::turn::tests::pocket("flat", 100, 1.0) };
    let scene = scene.steps(vec![lathe("turned", |_| ()), to("t", DEGREES), flat, off]);
    (scene, part, radius)
}

/// The profile, a flat with the bar locked at a slant and the parting off in one
/// list: each on what the one before left, with nothing wrong. The joined file, read
/// back and cut from a fresh bar, leaves the part all round, the flat too.
fn one_list(far: Far, neck: f64) {
    let (scene, part, radius) = list(far, neck);
    let p = &scene.p;
    let placed = p.design.as_ref().unwrap().models[0].clone();
    let own: Vec<Triangle> = scene.parts.of(&placed).unwrap().triangles().to_vec();
    let mut maps = crate::timeline::tests::maps_of(p, &[(1, own.clone())]);
    crate::between::edge_maps::give(&mut maps, p, &own, &placed);
    crate::between::round_maps::give_round(&mut maps, p, &own, &placed);
    let t = timeline_given(p, &mut Cache::default(), Some(&maps), &scene.parts).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
        assert!(went.against.iter().all(|against| against.round.cut_round.is_none()), "{}: {:?}", went.step_id, went.against);
    }
    assert!(t.files.len() == 1 && t.files[0].complete && t.files[0].errors.is_empty(), "{:?}", t.files.iter().map(|f| &f.errors).collect::<Vec<_>>());
    let file = t.files[0].built.as_ref().unwrap();
    assert_eq!(file.parted, [Parted { model: 1, neck, at: LOW, end: End::Chuck }]);
    assert!(file.before.iter().any(|line| line.starts_with(if neck > 0.0 { "x: The part hangs on a neck of " } else { "x: \"part1.step\" is cut free" })), "{:?}", file.before);

    let bar = Around::uncut(Shape::Round { diameter: BAR[1] }, 48.0, CELL);
    let moves: Vec<RoundMove> = moves_of(p, file, 1);
    let (stock, problems) = cut(p, file, &moves, bar.clone());
    assert_eq!(problems, []);
    let lines = lines_of(&part.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect::<Vec<_>>(), &bar);
    assert_eq!(cut_into(&lines, &bar.map().z, &stock, 0.02), None);
    for [from, to] in [[0.0, 6.0], [6.0, 9.0], [17.0, 20.0], [20.0, 24.0]] {
        let is = radius((from + to) / 2.0);
        let [most, least] = stands(&stock, LOW + from + 0.1, LOW + to - 0.1);
        assert!(least >= is - UNDER && most <= is + OVER, "{from} to {to}: {most} {least}");
    }
    // The flat is as far from the axis as it was drawn, and as wide.
    let map = stock.map();
    let column = ((LOW + 13.0) / map.cell) as usize;
    let least = (0..map.ny).map(|row| stock.at(column, row)).fold(f64::INFINITY, f64::min);
    assert!((least - FLAT).abs() < 0.01, "{least}");
    let under = (0..map.ny).filter(|row| stock.at(column, *row) < 5.49).count() as f64 / map.ny as f64;
    assert!((under - 2.0 * (FLAT / 5.5).acos() / std::f64::consts::TAU).abs() < 0.02, "{under}");
    // The end face, square: the neck beside it or nothing.
    let [most, least] = stands(&stock, LOW - 2.0, LOW);
    assert!(least >= neck / 2.0 - UNDER && most <= neck / 2.0 + OVER, "{most} {least}");
}

#[test]
fn a_profile_a_flat_and_a_parting_off_in_one_list() {
    one_list(Far::Free, 2.0);
}

#[test]
fn a_profile_a_flat_and_a_cut_right_through_in_one_list() {
    one_list(Far::Tailstock, 0.0);
}

/// Another mill than the profile's: the rounding is
/// finished as far as that stem reached.
#[test]
fn it_finishes_as_far_as_the_stem_of_the_profile_reached() {
    let part = turned(&domed(), 60);
    let steps = |tool: &str| vec![lathe("p", |task| task.clearing_tool_ids = vec![tool.into()]), part_off("x", |task| task.tool_id = Some("narrow".into()))];
    let furthest = |tool: &str| {
        let mut scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, LOW, [0.0; 2]).steps(steps(tool));
        scene.p.tools.extend([mill_of("narrow", 2.0), mill_of("wide", 6.0)]);
        whole(&scene, "x").interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to[0]).fold(0.0, f64::max) - LOW
    };
    // A stem of 5 / 2 or of 4.655 / 2 meets a ball of 5 so far along it.
    let meets = |r: f64| 5.0 - (25.0 - r * r).sqrt();
    assert!((furthest("wide") - meets(2.5)).abs() < 0.02, "{}", furthest("wide"));
    assert!((furthest("t-endmill") - meets(4.655 / 2.0)).abs() < 0.02, "{}", furthest("t-endmill"));
}
