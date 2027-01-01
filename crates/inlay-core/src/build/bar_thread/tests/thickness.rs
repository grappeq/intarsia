//! How thick a peg is said to be: a part's places are held a hair off, and that hair is not said.
//! And what is said of a peg that is too thick by how much thinner the thread is cut.

use super::super::turning_tasks::lathe;
use super::*;

/// A peg so thick in a bar as thick.
fn on(peg: f64, change: impl FnOnce(&mut BarThread)) -> Result<Built, Vec<String>> {
    file_of(&in_a(Far::Tailstock, peg, &[[0.0, peg / 2.0], [10.0, peg / 2.0]], thread(0.0, 10.0, change)))
}

/// A part whose places are as a model file's: a little off where the bar's middle is at no round number.
#[test]
fn a_peg_as_thick_as_it_is_drawn() {
    for (peg, diameter, pitch) in [(6.0, 6.0, 1.0), (10.0, 10.0, 1.5)] {
        for thick in [peg + 4.1, peg + 7.3] {
            let of = |diameter: f64, pitch: f64| {
                let mut scene = in_a(Far::Tailstock, thick, &[[0.0, peg / 2.0], [10.0, peg / 2.0]], thread(0.0, 10.0, |task| (task.diameter, task.pitch) = (diameter, pitch)));
                scene.p.steps.insert(0, lathe("turned", |_| ()));
                scene
            };
            let scene = of(diameter, pitch);
            let said = format!("The peg is {peg} mm thick, and an M{diameter}");
            let warnings = file_of(&scene).unwrap().warnings;
            assert!(warnings.iter().any(|line| line.starts_with(&said)), "{warnings:?}");
            let facts = crate::build::facts::facts(&scene.p, "x", &turned(&[[0.0, peg / 2.0], [10.0, peg / 2.0]], 120)).unwrap();
            assert!(facts.warnings.iter().any(|line| line.starts_with(&said)), "{:?}", facts.warnings);
            // Too thick for a smaller one.
            let refused = file_of(&of(peg - 1.0, 0.5)).unwrap_err().join("\n");
            assert!(refused.starts_with(&format!("The peg is {peg} mm thick: an M")), "{refused}");
        }
    }
}

/// "Thinner by" alone is what takes the crest: it is that which is to be less. What is said of it is
/// true to a hundredth.
#[test]
fn a_peg_that_is_too_thick_for_how_thin_it_is_cut() {
    let thin = |peg: f64, thinner: f64| on(peg, |task| task.thinner = thinner);
    assert_eq!(thin(5.96, 0.5).unwrap_err(), ["The peg is 5.96 mm thick, and an M6 thread cut 0.5 mm thinner leaves no crest between two turns on it. \"Thinner by\" may be 0.17 mm at the most for this peg."]);
    assert!(thin(5.96, 0.17).is_ok() && thin(5.96, 0.18).is_err());
    // One that is too thick with nothing thinner too: the thickest as thin as it is cut.
    let why = thin(6.2, 0.5).unwrap_err();
    assert_eq!(why, ["The peg is 6.2 mm thick: an M6 thread cut 0.5 mm thinner leaves no crest between two turns from 5.64 mm on. It takes a peg of 5.63 mm at the most."]);
    assert!(thin(5.63, 0.5).is_ok() && thin(5.64, 0.5).is_err());
    // Cut a little thinner it still takes one as thick as a bought screw, and no thicker is asked for.
    assert!(thin(6.2, 0.1).unwrap_err()[0].ends_with("from 6.04 mm on. It takes a peg of 5.97 mm at the most."));
}
