//! No kind of cut on drawn shapes reaches past the tips of what holds the bar: read
//! from the file itself, its cuts and its rapids, at whatever height. The collet, what
//! is kept off the jaws and the bits' shanks are as small as they go, so that it is
//! the cutter that is stopped. Where a shape stands is said from the tips, inward along
//! the bar: how far the tool goes past it is measured in the clear, and the step is
//! refused just where that would take the tool over the tips.

use super::jaws_scene::jaw;
use super::rapids_drawn::{of_kind, with_a_row_for_the_v_bit};
use super::round::round_bar;
use super::*;
use crate::build::{build, Built, Part};
use crate::geom::fixtures::circle;
use crate::project::DesignRegion;
use crate::tools::{CuttingSettings, Material, Tool};

const LONG: f64 = 120.0;

/// X of a file at the first jaws' tips, by hand: how far their face is typed to stand
/// from its X 0.
pub(super) const TIPS: f64 = 44.0;

/// The least this may be typed, or less than any would: more than 0.
const HARDLY: f64 = 1e-6;

/// How far a curve may leave the chords it is asked by, and what a file rounds to.
const OFF: f64 = crate::gcode::ARC_TOLERANCE + 0.001;

#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    First,
    Second,
    Tailstock,
}

impl End {
    fn what(self) -> &'static str {
        match self {
            End::First => "the chuck's jaws",
            End::Second => "the second chuck's jaws",
            End::Tailstock => "the tailstock",
        }
    }
}

/// The jaws typed, the machine's by default, and said to be none.
fn jaws() -> [Option<SaidJaws>; 3] {
    [Some(SaidJaws::Steps(jaw())), None, Some(SaidJaws::None)]
}

/// The least and the most X of `gcode`, from the tips, that the middle of the tool
/// goes to, curves by the circle they are written as. What goes to the machine's own
/// places (G53, G28) goes along the bar nowhere.
pub(super) fn goes(gcode: &str) -> [f64; 2] {
    let (mut at, mut g, mut ends) = ([f64::NAN; 2], 0, [f64::INFINITY, f64::NEG_INFINITY]);
    let mut to_x = |x: f64| ends = [ends[0].min(x - TIPS), ends[1].max(x - TIPS)];
    for line in gcode.lines().filter(|line| !line.starts_with('(') && !line.starts_with("G53") && !line.starts_with("G28")) {
        let words: Vec<(char, f64)> = line.split_whitespace().filter_map(|word| Some((word.chars().next()?, word[1..].parse().ok()?))).collect();
        let word = |letter: char| words.iter().find(|(of, _)| *of == letter).map(|(_, value)| *value);
        g = word('G').filter(|g| (0.0..=3.0).contains(g)).map_or(g, |g| g as u8);
        if word('X').is_none() && word('Y').is_none() && word('I').is_none() && word('J').is_none() {
            continue;
        }
        let from = at;
        at = [word('X').unwrap_or(from[0]), word('Y').unwrap_or(from[1])];
        if at[0].is_nan() {
            continue;
        }
        to_x(at[0]);
        if g >= 2 {
            let middle = [from[0] + word('I').unwrap_or(0.0), from[1] + word('J').unwrap_or(0.0)];
            let round = (from[0] - middle[0]).hypot(from[1] - middle[1]);
            let turned = |p: [f64; 2]| (p[1] - middle[1]).atan2(p[0] - middle[0]);
            let full = std::f64::consts::TAU;
            // Counter-clockwise from the one end to the other, G2 the other way.
            let [begins, ends] = if g == 3 { [turned(from), turned(at)] } else { [turned(at), turned(from)] };
            let sweep = if from == at { full } else { (ends - begins).rem_euclid(full) };
            for (side, x) in [(0.0, middle[0] + round), (std::f64::consts::PI, middle[0] - round)] {
                if (side - begins).rem_euclid(full) <= sweep {
                    to_x(x);
                }
            }
        }
    }
    assert!(ends[0] <= ends[1], "no move along the bar");
    ends
}

#[test]
fn the_reader_of_these_tests_takes_a_curve_by_its_furthest() {
    assert_eq!(goes("(X1)\nG53 G0 X0\nG0 X60 Y0\nG3 X60 Y10 I0 J5\n"), [16.0, 21.0]);
    assert_eq!(goes("G0 X60 Y0\nG2 X60 Y10 I0 J5\nG1 Z-1\n"), [11.0, 16.0]);
    assert_eq!(goes("G1 X60 Y0\nG2 X60 Y0 I5 J0\n"), [16.0, 26.0]);
    assert_eq!(goes("G1 X60 Y0\nY7\nX50.5\n"), [6.5, 16.0]);
}

/// A kind of cut here: `of_kind`'s, or one of these tests.
fn cut(kind: &str) -> Step {
    let task = |task: serde_json::Value| -> Task { serde_json::from_value(task).unwrap() };
    let contour = |side: &str| task(serde_json::json!({ "type": "contour", "side": side, "depth": 3.0, "toolId": "t-endmill" }));
    match kind {
        "outside" | "inside" | "on" => step(kind, vec![0], contour(kind)),
        "open line" => step(kind, vec![2], contour("on")),
        "wide drill" => step(kind, vec![1], task(serde_json::json!({ "type": "drill", "depth": 4.0, "toolId": "t-wide" }))),
        "drill" => Step { region_ids: vec![1], ..of_kind(kind) },
        "thread right" => Step { region_ids: vec![1], ..of_kind(kind) },
        _ => of_kind(kind),
    }
}

/// The bar with the shape of `kind` at `at` from the tips of `end`: its nearest point,
/// or of a hole its middle. Rectangular or round.
fn scene(kind: &str, end: End, jaws: Option<SaidJaws>, shape: BarShape, at: f64) -> Project {
    let deep = 44.0;
    let area = vec![[at, 15.0], [at + 16.0, 16.5], [at + 13.0, 26.0], [at + 0.5, 23.0]];
    let line = vec![[at + 14.0, 14.0], [at, 20.0], [at + 9.0, 28.0]];
    let mirrored = |outer: Vec<[f64; 2]>| match end {
        End::First => outer,
        _ => outer.into_iter().rev().map(|[x, y]| [LONG - x, y]).collect(),
    };
    let mut p = round_bar(deep, [area, circle(at, 19.0, 1.65, 48), line].map(mirrored).to_vec(), vec![cut(kind)]);
    let design = p.design.as_mut().unwrap();
    design.width = LONG;
    let line: &mut DesignRegion = &mut design.regions[2];
    line.open = true;
    p.base.thickness = if shape == BarShape::Round { deep } else { 16.0 };
    let far_end = match end {
        End::First => None,
        End::Second => Some(SetUpOn::Chuck),
        End::Tailstock => Some(SetUpOn::Tailstock),
    };
    p.base.held = Held::Axis(Bar { shape, far_end, ..Bar::default() });
    over_the_bit(&mut p, HARDLY, 20.0, HARDLY);
    let axis = p.machine.axis.as_mut().unwrap();
    axis.far_end = (end == End::Second).then_some(FarEnd::Chuck);
    (axis.jaws, axis.clearance, axis.far_chuck_diameter) = (jaws, Some(HARDLY), Some(50.0));

    with_a_row_for_the_v_bit(&mut p);
    let mut mill = crate::build::tests::thread_project(None, Default::default()).tools.pop().unwrap();
    mill.cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 96.0, 96.0, 0.315, 0.7)];
    let drill = crate::build::tests::drill_project(None, 0.0).tools.pop().unwrap();
    let wide = Tool { id: "t-wide".into(), name: "Ø10 Drill".into(), diameter: 10.0, ..drill.clone() };
    p.tools.extend([mill, drill, wide]);
    p.tools.iter_mut().for_each(|tool| tool.shank_diameter = tool.shank_diameter.min(tool.diameter));
    p.validate().unwrap();
    p
}

/// How far past the tips of `end` the cutter goes in `built`, on any move: less than 0
/// where it stays off them.
fn past(built: &Built, end: End) -> f64 {
    let widest = built.program.tools.iter().map(|t| t.tool.diameter).fold(0.0, f64::max);
    let [least, most] = goes(&built.gcode);
    widest / 2.0 + if end == End::First { -least } else { most - LONG }
}

/// The kind `kind` at `end`, from wholly in what holds the bar to clear of it. The
/// cutter goes `reach` further than the shape does, where that is known by hand.
fn stopped_at_the_tips(kind: &str, end: End, reach: Option<f64>) {
    for shape in [BarShape::Rectangular, BarShape::Round] {
        for jaws in jaws() {
            let p = |at: f64| scene(kind, end, jaws, shape, at);
            let made = |at: f64| build(&p(at), kind, Part::Pocket);
            let what = format!("{kind} {end:?} {shape:?} {jaws:?}");
            let clear = past(&made(40.0).unwrap_or_else(|why| panic!("{what}: {why:?}")), end) + 40.0;
            assert!(reach.is_none_or(|reach| (clear - reach).abs() < OFF), "{what}: {clear}");
            for at in [-30.0, -9.0, -1.5, -0.4, 0.3, 1.0, 2.5, clear - 0.02, clear + 0.02, clear + 3.0] {
                match made(at) {
                    Ok(built) => {
                        let past = past(&built, end);
                        assert!(past <= OFF && at > clear, "{what} at {at}: {past} past the tips, {:?}", built.warnings);
                    }
                    Err(why) => {
                        let [why] = &why[..] else { panic!("{what} at {at}: {why:?}") };
                        let named = why.contains(&format!(" would pass over {}: no move goes ", end.what())) || why.contains(&format!(" of {}: no move goes that near", end.what()));
                        assert!(named && !why.contains("collet") && at < clear, "{what} at {at}: {why}");
                    }
                }
            }
        }
    }
}

/// A test an end for each kind: they run side by side.
macro_rules! stopped {
    ($($name:ident: $kind:literal, $reach:expr;)*) => {
        $(mod $name {
            use super::*;

            #[test]
            fn at_the_chuck() {
                stopped_at_the_tips($kind, End::First, $reach);
            }

            #[test]
            fn at_the_second_chuck() {
                stopped_at_the_tips($kind, End::Second, $reach);
            }

            #[test]
            fn at_the_tailstock() {
                stopped_at_the_tips($kind, End::Tailstock, $reach);
            }
        })*
    };
}

stopped! {
    // 1 mm from the tips, and with its middle in the jaws, among the places.
    a_wide_drill: "wide drill", Some(5.0);
    // Round, it ends this far short of the point of the shape.
    a_pocket: "pocket", Some(-0.1127);
    // Its width, and what its first passes leave on the shape for the last.
    a_contour_outside: "outside", Some(3.175 + 0.1);
    a_contour_inside: "inside", Some(-0.1127);
    a_contour_on_the_line: "on", Some(3.175 / 2.0);
    an_open_line: "open line", Some(3.175 / 2.0);
    a_chamfer: "chamfer", None;
    // To the thread's own 2 mm round the hole's middle, an M4.
    a_thread: "thread right", Some(2.0);
}

/// A shape that reaches into the jaws, drilled at its middle by a drill that stays
/// out of them: nothing is cut past the tips, so nothing is said of it. Past a free end
/// the same shape is still said to lie outside the stock.
#[test]
fn a_drilling_whose_shape_alone_reaches_into_the_jaws_cuts_free_material_only() {
    const OUTSIDE: &str = "Some of the shapes lie outside the stock";
    for shape in [BarShape::Rectangular, BarShape::Round] {
        for jaws in jaws() {
            for (end, at) in [(End::First, 1.52), (End::First, 3.7), (End::Second, 1.52), (End::Second, 3.7)] {
                let mut p = scene("drill", end, jaws, shape, at);
                let x = if end == End::First { at } else { LONG - at };
                p.design.as_mut().unwrap().regions[1].outer = circle(x, 19.0, 4.0, 48);
                let built = build(&p, "drill", Part::Pocket).unwrap();
                let [least, most] = goes(&built.gcode);
                assert!((least - x).abs() < OFF && (most - x).abs() < OFF, "{least} {most}");
                assert!(built.program.tools.iter().all(|t| t.tool.diameter == 3.0) && past(&built, end) < 0.0, "{end:?} {at}");
                assert!(!built.warnings.iter().any(|line| line.contains(OUTSIDE)), "{:?}", built.warnings);
                assert_eq!(built.gcode, build(&p, "drill", Part::Pocket).unwrap().gcode);
                if end == End::Second {
                    p.base.held.bar_mut().unwrap().far_end = None;
                    p.machine.axis.as_mut().unwrap().far_end = None;
                    let free = build(&p, "drill", Part::Pocket).unwrap();
                    assert!(free.warnings.iter().any(|line| line.contains(OUTSIDE)), "{:?}", free.warnings);
                }
            }
        }
    }
}
