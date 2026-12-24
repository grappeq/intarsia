//! A bar that sweeps more than the 4th axis is said to take: read, built and
//! warned of, and still refused where the machine has no room for it.

use super::no_walls::no_walls;
use super::round::round_bar;
use super::slant::facing;
use super::*;
use crate::build::{build, build_combined, Part};
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::{export, timeline, Cache};

/// Off the middle of a bar `across` deep, no rectangle.
fn outline(across: f64) -> Vec<[f64; 2]> {
    let y = across / 2.0;
    vec![[26.0, y - 7.0], [43.0, y - 5.0], [45.0, y + 6.0], [30.0, y + 8.0]]
}

/// A bar `deep` by `thick` with a pocket at 0, another at 180 and a facing
/// at `slant`, on a small chuck that is out of its way.
fn wide(shape: BarShape, deep: f64, thick: f64, slant: f64) -> Project {
    let steps = vec![pocket("top", 0, 4.0), to("t180", 180.0), pocket("under", 0, 5.0), to("t", slant), facing("face", 0.5)];
    let mut p = round_bar(deep, vec![outline(deep)], steps);
    p.base.thickness = thick;
    p.base.held = Held::Axis(Bar { shape, in_chuck: Some(0.0), ..Bar::default() });
    p.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    // Wide enough for a facing across the whole of a turned bar.
    p.machine.travel = [400.0, 400.0];
    project_from_file_json(&project_to_file_json(&p)).unwrap()
}

const UNPUBLISHED: &str = "what that bounds is not published. Go on at your own measure.";

/// The limit is held against the circle swept, not against a side.
#[test]
fn the_limit_is_held_against_the_circle_the_bar_sweeps() {
    let said = |shape, deep: f64, thick: f64, widest: Option<f64>| {
        let mut p = wide(shape, deep, thick, 30.0);
        p.machine.axis.as_mut().unwrap().widest_bar = widest;
        swing_warning(&p)
    };
    let (flat, round) = (BarShape::Rectangular, BarShape::Round);
    let of = |sweeps: &str| Some(format!("The bar sweeps {sweeps} mm across as it turns, and the 4th axis is said to take 92 mm: {UNPUBLISHED}"));
    let typed = |sweeps: &str, widest: &str| Some(format!("The bar sweeps {sweeps} mm across as it turns, and the machine's settings give the 4th axis {widest} mm. Go on at your own measure."));
    assert_eq!(said(flat, 92.0, 92.0, None), of("130.1"));
    // Each side is under the limit, and the diagonal is not.
    assert_eq!(said(flat, 80.0, 60.0, None), of("100"));
    assert_eq!(said(flat, 65.0, 65.0, None), None);
    assert_eq!(said(round, 92.0, 92.0, None), None);
    assert_eq!(said(round, 93.0, 93.0, None), of("93"));
    // Never said to sweep no more than the limit.
    assert_eq!(said(round, 92.02, 92.02, None), of("92.02"));
    assert_eq!(said(round, 93.0, 93.0, Some(93.0)), None);
    assert_eq!(said(flat, 92.0, 92.0, Some(131.0)), None);
    assert_eq!(said(flat, 92.0, 92.0, Some(120.0)), typed("130.1", "120"));
    assert_eq!(said(round, 40.0, 40.0, Some(39.0)), typed("40", "39"));
    // The page as it is scaled, and nothing on the bed or with no drawing.
    let mut p = wide(flat, 40.0, 6.0, 30.0);
    p.design.as_mut().unwrap().scale = 2.5;
    assert_eq!(swing_warning(&p), of("100.2"));
    let mut bed = p.clone();
    bed.base.held = Held::Bed;
    assert_eq!(swing_warning(&bed), None);
    p.design = None;
    assert_eq!(swing_warning(&p), None);
}

/// Every step that cuts warns, at a slant as at a quarter angle, and a file
/// of several says it once. The file is the one it would be with the limit
/// out of the way, and the same twice.
#[test]
fn a_bar_over_the_limit_is_built_and_warned_of() {
    let _open = no_walls();
    for (shape, slant) in [(BarShape::Rectangular, 30.0), (BarShape::Round, 77.5)] {
        let p = wide(shape, 93.0, 93.0, slant);
        let line = swing_warning(&p).unwrap();
        let times = |warnings: &[String]| warnings.iter().filter(|w| w.contains("sweeps")).cloned().collect::<Vec<_>>();
        let t = timeline(&p).unwrap();
        for went in &t.steps {
            assert_eq!(went.errors, Vec::<String>::new(), "{}", went.step_id);
            let Some(part) = went.part.as_deref() else { continue };
            assert_eq!(times(&part.as_ref().unwrap().warnings), [line.clone()], "{}", went.step_id);
        }
        let ids = ["top", "under", "face"].map(String::from);
        for id in &ids {
            assert_eq!(times(&build(&p, id, Part::Pocket).unwrap().warnings), [line.clone()]);
        }
        let file = t.files[0].built.as_ref().unwrap();
        let picked = export(&p, &ids[..2], &mut Cache::default()).unwrap();
        for built in [file, &picked, &build_combined(&p, &ids[..1]).unwrap()] {
            assert_eq!(times(&built.warnings), [line.clone()], "{shape:?}");
        }
        let mut free = p.clone();
        free.machine.axis.as_mut().unwrap().widest_bar = Some(500.0);
        let unsaid = timeline(&free).unwrap();
        let unsaid = unsaid.files[0].built.as_ref().unwrap();
        assert_eq!(times(&unsaid.warnings), Vec::<String>::new());
        assert_eq!((&unsaid.gcode, &unsaid.before), (&file.gcode, &file.before));
        assert_eq!(timeline(&p).unwrap().files[0].built.as_ref().unwrap().gcode, file.gcode);
    }
}

/// The limit moved in a list kept from the last time says it anew.
#[test]
fn no_old_word_of_the_swing_is_kept() {
    let on = wide(BarShape::Round, 93.0, 93.0, 30.0);
    let mut off = on.clone();
    off.machine.axis.as_mut().unwrap().widest_bar = Some(100.0);
    let mut cache = Cache::default();
    for p in [&on, &off, &on] {
        let kept = crate::timeline::timeline_with(p, &mut cache, None).unwrap();
        assert_eq!(kept.steps, timeline(p).unwrap().steps);
    }
}

/// What keeps the holder over the bar as it turns holds as it did: a bar over
/// the limit whose circle is past how far the holder goes up over the axis,
/// less what is kept off, gives no file, of any step.
#[test]
fn a_bar_too_tall_for_the_machine_is_still_refused() {
    let _open = no_walls();
    // The bar's corner is 65.76 or its crown 60 over the axis.
    for (shape, across, reaches) in [(BarShape::Rectangular, 93.0, 93.0 / 2f64.sqrt()), (BarShape::Round, 120.0, 60.0)] {
        let p = wide(shape, across, across, 30.0);
        assert!(swing_warning(&p).is_some());
        for under in [-20.0, 0.0, 1.9] {
            let mut low = p.clone();
            low.machine.axis.as_mut().unwrap().axis_below_top = Some(reaches + under);
            for id in ["top", "under", "face"] {
                let why = build(&low, id, Part::Pocket).unwrap_err();
                assert!(why.len() == 1 && why[0].starts_with("The bar is too tall for the Carvera Air: as it turns it reaches "), "{id} {under}: {why:?}");
            }
            assert!(timeline(&low).unwrap().files.iter().all(|file| file.built.is_none()));
        }
    }
}
