//! The owner's bevel underneath, cut after a turn over about X by a pocket
//! held to its slope with a 6 mm end mill at stepdowns below, at and above
//! the bevel's 1 mm: it builds at each, cuts into the part nowhere, and is
//! cut in stairs where the levels reach into it, or told of where they do
//! not.

use super::bevel_under::{across_a_bevel, bevel_face, cut_after_a_turn_with, held_to_the_face, owners_under, thick_at};
use crate::turn::Axis;

/// The owner's bevel underneath, turned over about X, at stepdowns of 0.4,
/// 1 and 2 of a 6 mm end mill: built and simulated with no problem and
/// nothing cut into the part at each (as [`cut_after_a_turn_with`] checks);
/// at 0.4 the material stands on the bevel's face, no more than a level
/// above it, and nothing is told of; at 1, one level a stair of the bevel's
/// height, nothing is told of; at 2 the step says the bevel is left uncut
/// with material 1 mm high over it and names a stepdown under 1 mm, and
/// beside the bevel's foot the tool stood whole and cut down to it. If this
/// fails, the owner's bevel is refused, gouged, or left with no word.
#[test]
fn the_owners_bevel_underneath_builds_at_every_stepdown_and_is_told_of_where_left() {
    let (drop, angle) = (1.0, 70.3);
    let wide = drop * f64::to_radians(angle).tan();
    for stepdown in [0.4, 1.0, 2.0] {
        let what = format!("at a stepdown of {stepdown}");
        let (p, t) = cut_after_a_turn_with(&owners_under(), Axis::X, "t-six", stepdown);
        let slope = p.steps[1].region_ids[0];
        // The step's own warnings, and those of its list.
        let built = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap();
        let told: Vec<&String> = built.warnings.iter().chain(&t.steps[1].warnings).filter(|w| w.contains("sloped or curved face")).collect();
        match stepdown {
            0.4 => {
                assert_eq!(told, Vec::<&String>::new(), "{what}");
                let points = across_a_bevel(10.0 + 8.0, wide, [10.0 + 20.0, 10.0 + 25.0, 10.0 + 30.0]);
                held_to_the_face(&what, &p, &t, &points, bevel_face(10.0 + 8.0, wide, 2.0, 3.0));
            }
            1.0 => assert_eq!(told, Vec::<&String>::new(), "{what}"),
            _ => {
                assert_eq!(
                    told,
                    [&format!(
                        "Shape {slope}, a sloped or curved face, is left uncut, with material 1 mm high over it: it is shallower than the stepdown of 2 mm of \"Ø6 end mill\". Set a stepdown under 1 mm, in the tool's row in the tool list, or with Edit beside the tool in this step."
                    )],
                    "{what}"
                );
                // Beyond the bevel's foot the tool stood whole and cut down to
                // the foot, 2 thick as the material lies turned over.
                let thick = thick_at(&p, &t, 10.0 + 25.0, 10.0 + 8.0 - 3.0);
                assert!((thick - 2.0).abs() < 0.03, "{what}: beside the foot the material is {thick} thick");
            }
        }
        // Over the pad's face far from the bevel, as it was.
        let thick = thick_at(&p, &t, 10.0 + 25.0, 10.0 + 25.0);
        assert!((thick - 3.0).abs() < 0.02, "{what}: over the pad's face the material is {thick} thick");
    }
}
