//! A shank wider than the edges is held off the stretch in the chuck's jaws
//! as the edges are, from the height it begins at. The rectangular bar here is
//! 80 long and 60 deep with 10 mm in the jaws, cut with a bit 1 across on a
//! shank 6 across: with the edges at 10 the shank reaches back to 7.5.

use super::no_walls::no_walls;
use super::places::{from_x, is_built as is_filed, moves, name, pocketed, refused, HELD};
use super::run::{BACK, FRONT};
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;
use crate::toolpath::ProgramTool;

/// A pocket `depth` deep that begins at `x`, in a bar `thick` thick. On the
/// thin one the chuck is 4 across, so that it lies clear below the bit.
fn cut(thick: f64, on_axis: bool, x: f64, depth: f64, shoulder: Option<f64>) -> Project {
    let mut p = sized(bar(vec![pocket("cut", 0, depth)]));
    p.base.held = if on_axis { Held::Axis(Bar { in_chuck: Some(10.0), ..Bar::default() }) } else { Held::default() };
    p.base.thickness = thick;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (80.0, 60.0);
    design.regions.truncate(1);
    design.regions[0].outer = from_x(x).into_iter().map(|[x, y]| [x, y + 22.0]).collect();
    if thick < 50.0 {
        p.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    }
    let tool = &mut p.tools[0];
    (tool.diameter, tool.shank_diameter) = (1.0, 6.0);
    (tool.flute_length, tool.shoulder_length) = (None, shoulder);
    tool.cutting.iter_mut().for_each(|row| row.stepover = 0.4);
    p.validate().unwrap();
    p
}

/// The step's errors, its file, and what the simulation says of it.
fn said_of(p: &Project) -> (Vec<String>, Option<String>, Vec<String>) {
    let t = timeline(p).unwrap();
    let file = &t.files[0];
    let gcode = file.built.as_ref().map(|built| built.gcode.clone());
    (t.steps[0].errors.clone(), gcode, file.problems.iter().map(|p| p.message.clone()).collect())
}

/// What is said of a shank that begins where the tool says.
pub(super) fn would_reach(p: &Project, held: f64) -> String {
    format!("The shank of {} would reach into the {held} mm of the bar that the chuck's jaws hold.", name(p))
}

/// And of one of a tool that names neither length.
pub(super) fn may_reach(p: &Project, held: f64) -> String {
    format!("The shank of {} may reach into the {held} mm of the bar that the chuck's jaws hold: where it begins is not known. Give its flute length or shoulder length in the tool list.", name(p))
}

fn is_refused(p: &Project) {
    let tool = &p.tools[0];
    let known = tool.flute_length.or(tool.shoulder_length).is_some();
    let want = if known { would_reach(p, 10.0) } else { may_reach(p, 10.0) };
    assert_eq!(said_of(p), (vec![want], None, Vec::new()));
}

/// A file, the same one twice. Returns what the simulation says of it.
fn is_built(p: &Project) -> Vec<String> {
    let (errors, gcode, problems) = said_of(p);
    assert_eq!(errors, Vec::<String>::new());
    assert!(gcode.is_some());
    assert_eq!(said_of(p).1, gcode);
    problems
}

/// What the simulation says of a shank in the material, anywhere on the bar.
fn meets_material(problems: &[String]) {
    assert!(matches!(problems, [why] if why.contains("the shank, 6 mm wide from 2 mm above the tip, meets material")), "{problems:?}");
}

#[test]
fn a_shank_that_reaches_back_into_the_jaws_stretch_of_a_rectangular_bar_is_refused() {
    let _open = no_walls();
    for thick in [60.0, 20.0] {
        is_refused(&cut(thick, true, 10.0, 2.9, Some(2.0)));
    }
}

/// Where the shank begins is not known: as low as the tip.
#[test]
fn a_shank_of_no_known_height_is_refused_over_the_jaws_stretch() {
    let _open = no_walls();
    for thick in [60.0, 20.0] {
        is_refused(&cut(thick, true, 10.0, 2.9, None));
        is_refused(&cut(thick, true, 10.0, 0.5, None));
    }
}

/// The bit's middle comes to 0.5 from the pocket's end, its radius, and the
/// shank 3 back from there: a pocket that begins at 12.5 has it at 10, where
/// the jaws' stretch ends.
#[test]
fn a_shank_clear_of_the_jaws_stretch_is_said_as_it_was() {
    let _open = no_walls();
    for thick in [60.0, 20.0] {
        meets_material(&is_built(&cut(thick, true, 12.51, 2.9, Some(2.0))));
        assert_eq!(is_built(&cut(thick, true, 12.51, 2.9, None)), Vec::<String>::new());
        is_refused(&cut(thick, true, 12.4, 2.9, Some(2.0)));
    }
}

#[test]
fn on_the_bed_a_wide_shank_is_said_as_it_was() {
    for thick in [60.0, 20.0] {
        meets_material(&is_built(&cut(thick, false, 10.0, 2.9, Some(2.0))));
        assert_eq!(is_built(&cut(thick, false, 10.0, 2.9, None)), Vec::<String>::new());
    }
}

#[test]
fn a_shank_that_stays_over_the_bar_may_pass_over_the_jaws_stretch() {
    let _open = no_walls();
    for thick in [60.0, 20.0] {
        assert_eq!(is_built(&cut(thick, true, 10.0, 1.5, Some(2.0))), Vec::<String>::new());
    }
}

/// Where the edges cut there too it is they that are said, also where the
/// shank comes there on a move before.
#[test]
fn edges_that_cut_in_the_jaws_stretch_are_said_before_the_shank() {
    let _open = no_walls();
    let p = cut(60.0, true, 9.0, 2.9, Some(2.0));
    let want = format!("{} would cut the 10 mm of the bar that the chuck's jaws hold, and no step may cut there.", name(&p));
    assert_eq!(said_of(&p), (vec![want.clone()], None, Vec::new()));
    let places = Places::of(&p, [80.0, 60.0, 60.0]).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let back = moves(&[[20.0, 30.0, -2.9], [11.0, 30.0, -2.9], [10.0, 31.0, -2.9]], false);
    assert_eq!(places.too_near(&back, &tools), [want]);
    let shank = places.too_near(&back[..1], &tools);
    assert!(matches!(&shank[..], [why] if why.starts_with("The shank of ")), "{shank:?}");
}

/// A neck is said by its name where the shank is too high to reach. How high
/// it begins is not known: as low as the tip.
#[test]
fn a_neck_that_reaches_into_the_jaws_stretch_is_said_as_the_neck() {
    let _open = no_walls();
    let mut p = cut(60.0, true, 10.0, 2.9, Some(20.0));
    p.tools[0].neck_diameter = Some(4.0);
    let places = Places::of(&p, [80.0, 60.0, 60.0]).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let to = |x: f64| places.too_near(&moves(&[[20.0, 30.0, -2.9], [x, 31.0, -2.9]], false), &tools);
    assert_eq!(to(11.9), [format!("The neck of {} would reach into the 10 mm of the bar that the chuck's jaws hold.", name(&p))]);
    assert_eq!(to(12.0), Vec::<String>::new());
}

/// With the edges' length said and no shoulder, the shank begins where the
/// edges end, and that is known.
#[test]
fn a_shank_that_begins_where_the_edges_end_would_reach() {
    let _open = no_walls();
    let mut p = cut(60.0, true, 10.0, 2.9, None);
    p.tools[0].flute_length = Some(3.0);
    p.validate().unwrap();
    let places = Places::of(&p, [80.0, 60.0, 60.0]).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let along = moves(&[[20.0, 30.0, -3.1], [10.6, 31.0, -3.1]], false);
    assert_eq!(places.too_near(&along, &tools), [would_reach(&p, 10.0)]);
}

/// Edges 3 long and a shoulder 4 up: the shank begins at the shoulder, 4 over
/// the tip, and not where the edges end. The edges keep past the jaws.
#[test]
fn a_shank_begins_at_the_shoulder_where_both_lengths_are_said() {
    let _open = no_walls();
    let mut p = cut(60.0, true, 10.0, 2.9, Some(4.0));
    p.tools[0].flute_length = Some(3.0);
    p.validate().unwrap();
    // The chuck lies clear below moves as deep as these.
    p.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    let places = Places::of(&p, [80.0, 60.0, 60.0]).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let deep = |z: f64| places.too_near(&moves(&[[20.0, 30.0, z], [10.6, 31.0, z]], false), &tools);
    assert_eq!(deep(-3.5), Vec::<String>::new());
    assert_eq!(deep(-3.99), Vec::<String>::new());
    assert_eq!(deep(-4.01), [would_reach(&p, 10.0)]);
}

/// With an edge of the bar up, at 90 and 270, as with a side up: the shank
/// reaches 2.5 back from the edges. The bar lies 44.03 high there, its top
/// over a chuck 50 across, so the chuck is 4 across here.
#[test]
fn a_shank_is_held_off_the_jaws_stretch_with_an_edge_of_the_bar_up() {
    let _open = no_walls();
    for (degrees, region) in [(90.0, BACK), (270.0, FRONT)] {
        let at = |x: f64, shoulder: Option<f64>| {
            let mut p = pocketed(degrees, region, from_x(x), false);
            p.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
            let tool = &mut p.tools[0];
            (tool.diameter, tool.shank_diameter) = (1.0, 6.0);
            (tool.flute_length, tool.shoulder_length) = (None, shoulder);
            tool.cutting.iter_mut().for_each(|row| row.stepover = 0.4);
            p.validate().unwrap();
            p
        };
        let p = at(HELD, Some(2.0));
        assert_eq!(refused(&p), [would_reach(&p, HELD)], "{degrees}");
        let p = at(HELD, None);
        assert_eq!(refused(&p), [may_reach(&p, HELD)], "{degrees}");
        // The edges alone are clear of the jaws there.
        let mut p = at(HELD, Some(2.0));
        p.tools[0].shank_diameter = 1.0;
        is_filed(&p);
        // The shank 2.5 further along is clear too.
        assert!(build(&at(HELD + 2.6, Some(2.0)), "cut", Part::Pocket).is_ok(), "{degrees}");
    }
}

/// With nothing in the jaws there is no stretch to reach into: a pocket from
/// the bar's end, the shank out past it over the chuck, gives a file, and only
/// what the simulation says of the material is said.
#[test]
fn with_nothing_in_the_jaws_nothing_is_said_of_a_shank() {
    let _open = no_walls();
    for thick in [60.0, 20.0] {
        let at = |shoulder: Option<f64>| {
            let mut p = cut(thick, true, 0.0, 2.9, shoulder);
            p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
            p.validate().unwrap();
            p
        };
        meets_material(&is_built(&at(Some(2.0))));
        assert_eq!(is_built(&at(None)), Vec::<String>::new());
    }
}
