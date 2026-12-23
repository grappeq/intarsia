//! On a rectangular bar a shank wider than the edges is held off the stretch
//! in the chuck's jaws as the edges are, from the height it begins at. The bar
//! is 80 long and 60 deep with 10 mm in the jaws, cut with a bit 1 across on a
//! shank 6 across: with the edges at 10 the shank reaches back to 7.5.

use super::places::{from_x, moves, name};
use super::*;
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

fn is_refused(p: &Project) {
    let want = format!("The shank of {} would reach into the 10 mm of the bar that the chuck's jaws hold.", name(p));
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
    for thick in [60.0, 20.0] {
        is_refused(&cut(thick, true, 10.0, 2.9, Some(2.0)));
    }
}

/// Where the shank begins is not known: as low as the tip.
#[test]
fn a_shank_of_no_known_height_is_refused_over_the_jaws_stretch() {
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
    for thick in [60.0, 20.0] {
        assert_eq!(is_built(&cut(thick, true, 10.0, 1.5, Some(2.0))), Vec::<String>::new());
    }
}

/// Where the edges cut there too it is they that are said, also where the
/// shank comes there on a move before.
#[test]
fn edges_that_cut_in_the_jaws_stretch_are_said_before_the_shank() {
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
    let mut p = cut(60.0, true, 10.0, 2.9, Some(20.0));
    p.tools[0].neck_diameter = Some(4.0);
    let places = Places::of(&p, [80.0, 60.0, 60.0]).unwrap().unwrap();
    let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
    let to = |x: f64| places.too_near(&moves(&[[20.0, 30.0, -2.9], [x, 31.0, -2.9]], false), &tools);
    assert_eq!(to(11.9), [format!("The neck of {} would reach into the 10 mm of the bar that the chuck's jaws hold.", name(&p))]);
    assert_eq!(to(12.0), Vec::<String>::new());
}
