//! What a thread step says of a hole too wide for its thread, whatever the
//! thread's standard and pitch, and that it says nothing of the drill the app
//! offers for it.

use super::*;
use crate::threads::{table, Standard, Thread};

/// The sample's thread step made `diameter` × `pitch`, in a hole `hole` wide,
/// the usual drill's where that is `None`, with a mill 4/5 as wide as the
/// usual drill.
fn threaded(diameter: f64, pitch: f64, hole: Option<f64>) -> Result<Built, Vec<String>> {
    let mut p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { diameter: d, pitch: p, hole: h, .. } = t {
            (*d, *p, *h) = (diameter, pitch, hole);
        }
    });
    let mill = p.tools.iter_mut().find(|t| t.id == "t-m4").unwrap();
    mill.diameter = Thread::new(diameter, pitch).usual_drill() * 0.8;
    mill.thread_diameter = None;
    build(&p, "j", Part::Pocket)
}

/// The warnings of the hole's width against the thread's bores.
fn too_wide(built: &Built) -> Vec<&str> {
    built.warnings.iter().map(String::as_str).filter(|w| w.contains(" wants ")).collect()
}

#[test]
fn an_inch_thread_typed_in_mm_says_its_hole_is_too_wide() {
    for right in [3.31, 3.45, 3.5] {
        let built = threaded(4.166, 0.794, Some(right)).unwrap();
        assert_eq!(too_wide(&built), Vec::<&str>::new(), "{right}");
    }
    let narrow = threaded(4.166, 0.794, Some(3.3)).unwrap();
    assert_eq!(
        too_wide(&narrow),
        ["The hole is 3.3 mm wide, under the 3.31 mm M4.166×0.794 wants at the least: the first pass cuts 0.43 mm into the wall."]
    );
    for (hole, share) in [(3.6, "65%"), (3.9, "30%")] {
        let built = threaded(4.166, 0.794, Some(hole)).unwrap();
        assert_eq!(
            too_wide(&built),
            [format!("The hole is {hole} mm wide, and M4.166×0.794 wants 3.31 to 3.53 mm: the thread comes out about {share} as deep as it should.")]
        );
    }
    for hole in [4.166, 4.2] {
        let why = threaded(4.166, 0.794, Some(hole)).unwrap_err();
        assert_eq!(why, [format!("The hole is {hole} mm wide: nothing is left for an M4.166×0.794 thread.")]);
    }
}

/// Every thread the app offers: nothing said in the hole it offers, a warning
/// in one half way from there to the thread's width, and no file in one as
/// wide as the thread.
#[test]
fn every_thread_offered_is_judged_by_its_hole() {
    for line in Standard::ALL.iter().flat_map(|s| table(*s)) {
        let (d, p) = (line.diameter, line.pitch);
        for hole in [None, Some(line.drill)] {
            let built = threaded(d, p, hole).unwrap_or_else(|e| panic!("{}: {e:?}", line.name));
            assert_eq!(too_wide(&built), Vec::<&str>::new(), "{}", line.name);
        }
        let built = threaded(d, p, Some((line.drill + d) / 2.0)).unwrap_or_else(|e| panic!("{}: {e:?}", line.name));
        let said = too_wide(&built);
        assert!(said.len() == 1 && said[0].contains(&format!("and {} wants ", line.name)) && said[0].ends_with("as deep as it should."), "{said:?}");
        for hole in [d, d + 0.1] {
            let why = threaded(d, p, Some(hole)).unwrap_err();
            assert!(why.len() == 1 && why[0].contains("nothing is left for"), "{}: {why:?}", line.name);
        }
    }
}

/// Pitches of no table, and one finer than the standard's grade 6 goes.
#[test]
fn a_pitch_of_no_standard_is_judged_too() {
    for (d, p) in [(5.0, 0.65), (6.3, 0.9), (3.0, 0.22), (9.0, 1.33)] {
        assert_eq!(too_wide(&threaded(d, p, None).unwrap()), Vec::<&str>::new(), "{d}×{p}");
        let built = threaded(d, p, Some(d - 0.5 * p)).unwrap();
        assert!(too_wide(&built).iter().any(|w| w.ends_with("about half as deep as it should.")), "{d}×{p}: {:?}", built.warnings);
    }
}
