//! Scenes of these tests that are told as a bar was before version 32 of the
//! project file: all of it drawn from its end inside the chuck, with how much of
//! it each chuck holds. Made here into the bar as it is now, whose X 0 is the
//! jaws' tips, so that the numbers of a scene are the ones it always had, and
//! what is found along the bar is less by what the first chuck held.

use crate::axis::{Bar, BarShape, Held, SetUpOn};
use crate::project::Project;
use crate::toolpath::P3;

/// What held the bar's far end, a second chuck with so much of it in its jaws, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Far {
    Free,
    Tailstock,
    Chuck(f64),
}

impl Far {
    pub(crate) fn set_up_on(self) -> Option<SetUpOn> {
        match self {
            Far::Free => None,
            Far::Tailstock => Some(SetUpOn::Tailstock),
            Far::Chuck(_) => Some(SetUpOn::Chuck),
        }
    }

    /// How much of the bar it held, mm.
    pub(crate) fn holds(self) -> f64 {
        if let Far::Chuck(holds) = self { holds } else { 0.0 }
    }
}

/// `p`, drawn from the jaws' tips, as a bar with `near` of it in the
/// chuck and its far end held so.
pub(crate) fn was_held(p: &mut Project, shape: BarShape, near: f64, far: Far) {
    p.base.held = Held::Axis(Bar { shape, far_end: far.set_up_on(), ..Bar::default() });
    shorten(p, near, far.holds());
}

/// `p` with `mm` more of it in the first chuck than it had, and as much less free.
pub(crate) fn holding(mut p: Project, mm: f64) -> Project {
    shorten(&mut p, mm, 0.0);
    p.validate().unwrap();
    p
}

/// `through`, told from the end of a bar with `mm` of it in the chuck, from the jaws' tips.
pub(crate) fn from_the_tips(through: &[P3], mm: f64) -> Vec<P3> {
    through.iter().map(|[x, y, z]| [x - mm, *y, *z]).collect()
}

/// The project file `file`, of now, with its bar said as files before version 32 did:
/// `near` mm of it in the chuck and `far` in a second one its far end is set up in,
/// the drawing as it is. A stock on the bed is left as it is.
pub(crate) fn as_older_files_say_it(file: &mut serde_json::Value, near: f64, far: f64) {
    let base = file["project"]["base"].as_object_mut().unwrap();
    if base.get("held") != Some(&"axis".into()) {
        return;
    }
    base.insert("inChuck".into(), near.into());
    if let Some(on) = base.remove("farEnd") {
        base.insert("tailstock".into(), true.into());
        if on == "chuck" {
            base.insert("inFarChuck".into(), far.into());
        }
    }
}

/// The text of an older project file, its version aside, with its bar said as files
/// say it now. Of the fixtures with a bar, whose drawing has no hole and whose far
/// end is on a tailstock; any other is left as it is.
pub(crate) fn said_from_the_tips(file: &str) -> String {
    let mut all: serde_json::Value = serde_json::from_str(file).unwrap();
    let base = all["project"]["base"].as_object_mut().unwrap();
    let Some(near) = base.remove("inChuck") else { return file.to_string() };
    assert_eq!(base.remove("tailstock"), Some(true.into()));
    base.insert("farEnd".into(), "tailstock".into());
    let near = near.as_f64().unwrap();
    let less = |x: &mut serde_json::Value| *x = (x.as_f64().unwrap() - near).into();
    let design = &mut all["project"]["design"];
    less(&mut design["width"]);
    for region in design["regions"].as_array_mut().unwrap() {
        assert!(region["holes"] == serde_json::json!([]) && region.get("feature").is_none());
        region["outer"].as_array_mut().unwrap().iter_mut().for_each(|at| less(&mut at[0]));
    }
    for model in design.get_mut("models").and_then(|models| models.as_array_mut()).into_iter().flatten() {
        less(&mut model["at"][0]);
    }
    serde_json::to_string_pretty(&all).unwrap()
}

/// Takes `near` mm off the bar's low end and `far` off its other, all that is drawn
/// on it and every part staying where it is on the bar. Less than nothing gives
/// back as much. The drawing is as it is laid: neither scaled nor mirrored.
pub(crate) fn shorten(p: &mut Project, near: f64, far: f64) {
    // Without the last digits a subtraction leaves, as the migration takes it.
    let clean = |mm: f64| (mm * 1e12).round() / 1e12;
    let design = p.design.as_mut().unwrap();
    assert!(design.scale == 1.0 && !design.mirror);
    design.width = clean(design.width - near - far);
    let along = |ring: &mut Vec<[f64; 2]>| ring.iter_mut().for_each(|at| at[0] = clean(at[0] - near));
    for region in &mut design.regions {
        along(&mut region.outer);
        region.holes.iter_mut().for_each(along);
        for area in region.feature.iter_mut().flat_map(|feature| &mut feature.areas) {
            along(&mut area.outer);
            area.holes.iter_mut().for_each(along);
        }
    }
    design.models.iter_mut().for_each(|model| model.at[0] = clean(model.at[0] - near));
}
