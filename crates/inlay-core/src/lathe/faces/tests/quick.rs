//! What is asked quickly, whether a mill comes so low, against the height it comes to, which is
//! worked out whole: the two never differ.

use super::shapes::{along, hexagon, hollowed, slotted, tapered_hexagon, Part};
use crate::lathe::faces::lines::{comes_to, left_by};
use crate::lathe::faces::reached::{places, Search};
use crate::lathe::faces::{Line, Stand, Tip, Turned, STAYS};
use crate::lathe::tests::shapes::{any_profile, turned, Chance};

#[test]
fn a_height_asked_up_to_a_limit_is_the_height_or_over_the_limit() {
    let mut chance = Chance(29);
    let (mut under, mut over) = (0, 0);
    for _ in 0..12 {
        let sides = 7 + (chance.next() * 40.0) as usize;
        let tip = Tip::new(&turned(&any_profile(&mut chance), sides));
        for _ in 0..400 {
            let (angle, stand) = (chance.between(-400.0, 400.0), Stand::at(chance.between(-2.0, 25.0), chance.between(-7.0, 7.0), chance.between(0.3, 4.0)));
            let is = tip.height(angle, stand);
            for most in [is.map_or(1.0, |is| is), is.map_or(0.0, |is| is - 1e-6), chance.between(-6.0, 6.0)] {
                let quick = tip.height_up_to(angle, stand, most);
                if is.is_none_or(|is| is <= most) {
                    assert_eq!(quick, is, "up to {most} at {angle} {stand:?}");
                    under += 1;
                } else {
                    assert!(quick.unwrap() > most, "{quick:?} for {is:?} up to {most} at {angle} {stand:?}");
                    over += 1;
                }
            }
        }
    }
    assert!(under > 3000 && over > 3000, "{under} {over}");
}

/// Lines by chance over a part, held against every place of its faces.
fn whether_a_line_comes(part: &Part, seed: u64) {
    let tip = Tip::new(&part.triangles);
    let all = part.faces.iter().flatten().map(|run| part.face(run)).collect::<Vec<_>>();
    let mut chance = Chance(seed);
    let (mut come, mut not) = (0, 0);
    for face in &all {
        let places = places(face);
        for _ in 0..12 {
            let angle = face.span.unwrap().from + chance.between(-3.0, 60.0);
            let search = Search { tip: &tip, radius: chance.between(0.4, 3.5), along: [chance.between(-3.0, 4.0), chance.between(10.0, 40.0)] };
            let line = Line { angle, across: chance.between(-4.0, 4.0), along: face.along };
            for (_, p) in places.iter().step_by(3) {
                let is = comes_to(&search, &line, *p);
                assert_eq!(is, left_by(&search, &line, *p, 0.0) <= STAYS, "{line:?} {p:?}");
                let (at, middle, enough) = (Turned::to(angle).of(*p), [p[0] + chance.between(-3.0, 3.0), line.across], chance.between(0.0, 3.0));
                let (whole, quick) = (search.leaves(angle, middle, at), search.leaves_up_to(angle, middle, at, enough));
                assert!(if whole <= enough { quick == whole } else { quick > enough }, "{quick} for {whole} up to {enough}");
                if is { come += 1 } else { not += 1 }
            }
        }
    }
    assert!(come > 100 && not > 100, "{come} {not}");
}

#[test]
fn whether_a_line_comes_to_a_place_is_by_what_it_leaves_there() {
    whether_a_line_comes(&tapered_hexagon().turned(17.3), 1);
    whether_a_line_comes(&slotted().turned(-41.0), 2);
    whether_a_line_comes(&hollowed(6.0, 4.0, 7.0, 40).turned(200.0), 3);
    let (thin, thick) = (hexagon(4.0, 0.5, 4), hexagon(5.5, 0.5, 4));
    let mut boss = along(&[(0.0, thin.clone()), (12.0, thin.clone()), (12.0, thick.clone()), (18.0, thick), (18.0, thin.clone()), (28.0, thin)]);
    // Beside its wall alone, which looks along the bar and is up at no angle.
    boss.faces.truncate(1);
    whether_a_line_comes(&boss.turned(33.0), 4);
}
