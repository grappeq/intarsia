//! Quarter turns by hand: the 24 ways the material can lie, each reached by
//! turns, with the face up, the size as it lies, and words of its own; and
//! the turns' own words.

use super::*;

/// Every lie quarter turns about X, Y and Z reach from the first, in the
/// order they are found.
pub(crate) fn all_lies() -> Vec<Lie> {
    let mut found = vec![Lie::FIRST];
    let mut k = 0;
    while k < found.len() {
        for about in [Axis::X, Axis::Y, Axis::Z] {
            for angle in [90, 180, 270] {
                let next = found[k].turned(Turn::by(about, angle));
                if !found.contains(&next) {
                    found.push(next);
                }
            }
        }
        k += 1;
    }
    found
}

/// The direction a face looks out to, as the material first lay.
fn out_of(face: Face) -> [f64; 3] {
    match face {
        Face::Top => [0.0, 0.0, 1.0],
        Face::Bottom => [0.0, 0.0, -1.0],
        Face::Front => [0.0, -1.0, 0.0],
        Face::Right => [1.0, 0.0, 0.0],
        Face::Back => [0.0, 1.0, 0.0],
        Face::Left => [-1.0, 0.0, 0.0],
    }
}

/// A direction of the material as it first lay, as it lies now.
fn turned(lie: Lie, v: [f64; 3]) -> [f64; 3] {
    let m = lie.rotation();
    [0, 1, 2].map(|i| (0..3).map(|k| f64::from(m[i][k]) * v[k]).sum())
}

/// The 24 lies: each a rotation that keeps the axes, each reached, its face
/// up looking up and its face at the front looking to the front, its size
/// as it lies the first size with the axes taken over, and words of its own
/// for all but the first. Every place of the material lies inside the
/// material as it lies, and the box's corners come to its corners.
#[test]
fn quarter_turns_reach_twenty_four_lies_each_with_its_own_words() {
    let lies = all_lies();
    assert_eq!(lies.len(), 24);
    let mut said: Vec<String> = Vec::new();
    let mut pairs: Vec<(Face, Face)> = Vec::new();
    for lie in &lies {
        let m = lie.rotation();
        // A rotation: each row and each column one ±1, a determinant of 1.
        for i in 0..3 {
            assert_eq!((0..3).map(|k| m[i][k].unsigned_abs()).sum::<u8>(), 1, "{m:?}");
            assert_eq!((0..3).map(|k| m[k][i].unsigned_abs()).sum::<u8>(), 1, "{m:?}");
        }
        let det = |a: [[i8; 3]; 3]| -> i32 {
            let a = a.map(|r| r.map(i32::from));
            a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
        };
        assert_eq!(det(m), 1, "{m:?}");
        assert_eq!(turned(*lie, out_of(lie.up())), [0.0, 0.0, 1.0], "{m:?}");
        assert_eq!(turned(*lie, out_of(lie.front())), [0.0, -1.0, 0.0], "{m:?}");
        assert!(!pairs.contains(&(lie.up(), lie.front())), "{m:?}");
        pairs.push((lie.up(), lie.front()));
        // The size as it lies: the thickness across the face up.
        let size = lie.size(SIZE);
        let across = |face: Face| match face {
            Face::Top | Face::Bottom => SIZE[2],
            Face::Left | Face::Right => SIZE[0],
            Face::Front | Face::Back => SIZE[1],
        };
        assert_eq!(size[2], across(lie.up()), "{m:?}");
        assert_eq!(size[1], across(lie.front()), "{m:?}");
        let mut sorted = size;
        sorted.sort_by(f64::total_cmp);
        assert_eq!(sorted, [18.0, 80.0, 120.0], "{m:?}");
        // The material's corners come to the corners of the material as it
        // lies: X and Y from 0 to its width and depth, Z from 0 down to its
        // thickness below.
        for corner in 0..8 {
            let p = [
                if corner & 1 == 0 { 0.0 } else { SIZE[0] },
                if corner & 2 == 0 { 0.0 } else { SIZE[1] },
                if corner & 4 == 0 { 0.0 } else { -SIZE[2] },
            ];
            let q = lie.point(p, SIZE);
            let at_end = |v: f64, low: f64, high: f64| (v - low).abs() < 1e-9 || (v - high).abs() < 1e-9;
            assert!(at_end(q[0], 0.0, size[0]) && at_end(q[1], 0.0, size[1]) && at_end(q[2], -size[2], 0.0), "{m:?} {p:?} {q:?}");
        }
        // Its words: none for the first lie, else its own.
        match lie.words() {
            None => assert_eq!(*lie, Lie::FIRST),
            Some(words) => {
                assert!(!words.is_empty() && !words.contains("degrees"), "{words}");
                assert!(!said.contains(&words), "{words}");
                said.push(words);
            }
        }
    }
    assert_eq!(said.len(), 23);
    // Six faces up, four lies each.
    for face in [Face::Top, Face::Bottom, Face::Front, Face::Right, Face::Back, Face::Left] {
        assert_eq!(lies.iter().filter(|l| l.up() == face).count(), 4, "{face:?}");
    }
}

/// Four quarter turns about one axis come back to the first lie; two make a
/// half turn, and a half turn about X or Y is the turn over; three are the
/// quarter the other way.
#[test]
fn four_quarter_turns_about_one_axis_come_back() {
    for lie in all_lies() {
        for about in [Axis::X, Axis::Y, Axis::Z] {
            let quarter = Turn::by(about, 90);
            let twice = lie.turned(quarter).turned(quarter);
            assert_eq!(twice, lie.turned(Turn::by(about, 180)), "{about:?}");
            assert_eq!(twice.turned(quarter).turned(quarter), lie, "{about:?}");
            assert_eq!(twice.turned(quarter), lie.turned(Turn::by(about, 270)), "{about:?}");
            assert_eq!(lie.turned(Turn::by(about, 270)).turned(quarter), lie, "{about:?}");
        }
    }
    for about in [Axis::X, Axis::Y] {
        assert_eq!(Lie::FIRST.turned(Turn::by(about, 90)).turned(Turn::by(about, 90)), over(about));
    }
}

/// The turns go the way the plan says, right-handed about the machine's
/// axis as the material lies when it is turned: about X by 90 the edge at
/// the back comes up, by 270 the one at the front; about Y by 90 the edge
/// on the left, by 270 the one on the right; about Z by 90 the material
/// spins counter-clockwise seen from above, the edge on the right going to
/// the back. A spin half round is the turn over about X and then about Y.
#[test]
fn each_quarter_turn_brings_up_the_edge_the_plan_says() {
    let first = |about: Axis, angle: u16| Lie::FIRST.turned(Turn::by(about, angle));
    assert_eq!(first(Axis::X, 90).up(), Face::Back);
    assert_eq!(first(Axis::X, 270).up(), Face::Front);
    assert_eq!(first(Axis::Y, 90).up(), Face::Left);
    assert_eq!(first(Axis::Y, 270).up(), Face::Right);
    for angle in [90, 180, 270] {
        assert_eq!(first(Axis::Z, angle).up(), Face::Top);
    }
    // About Z by 90: the right edge to the back, the front edge to the
    // right, the left edge to the front.
    let spun = first(Axis::Z, 90);
    assert_eq!(turned(spun, out_of(Face::Right)), [0.0, 1.0, 0.0]);
    assert_eq!(turned(spun, out_of(Face::Front)), [1.0, 0.0, 0.0]);
    assert_eq!(spun.front(), Face::Left);
    assert_eq!(first(Axis::Z, 270).front(), Face::Right);
    // A place of a material 120 wide and 80 deep spun a quarter: 10 from the
    // left and 20 from the front comes 20 from the right... of a material
    // now 80 wide and 120 deep: at 60, 10.
    assert_eq!(spun.size(SIZE), [80.0, 120.0, 18.0]);
    assert_eq!(spun.point([10.0, 20.0, -3.0], SIZE), [60.0, 10.0, -3.0]);
    // Stood on its left edge: 18 wide, 80 deep, 120 thick; the top faces
    // the right now, the left edge is up.
    let stood = first(Axis::Y, 90);
    assert_eq!(stood.size(SIZE), [18.0, 80.0, 120.0]);
    assert_eq!(turned(stood, out_of(Face::Top)), [1.0, 0.0, 0.0]);
    assert_eq!(stood.point([10.0, 20.0, -3.0], SIZE), [15.0, 20.0, -10.0]);
    // A spin half round is the two turns over.
    let half = first(Axis::Z, 180);
    assert_eq!(half, over(Axis::X).turned(Turn::over(Axis::Y)));
    assert_eq!(half.plan_flips(), Some((true, true)));
    assert_eq!(half.words().unwrap(), "spun half round: the left edge is now on the right, the front edge at the back");
    // The quarter turns and spins keep no edge along X and Y.
    for (about, angle) in [(Axis::X, 90), (Axis::X, 270), (Axis::Y, 90), (Axis::Y, 270), (Axis::Z, 90), (Axis::Z, 270)] {
        assert_eq!(first(about, angle).plan_flips(), None, "{about:?} {angle}");
    }
}

/// The lies a turn over brings, one after another, keep their words to the
/// letter: files' headers hold them. Every other lie says the face up and
/// the face at the front.
#[test]
fn a_lie_says_the_face_up_and_the_face_at_the_front() {
    assert_eq!(over(Axis::Y).words().unwrap(), "turned over about Y: the left edge is now on the right");
    assert_eq!(over(Axis::X).words().unwrap(), "turned over about X: the front edge is now at the back");
    assert_eq!(
        over(Axis::X).turned(Turn::over(Axis::Y)).words().unwrap(),
        "spun half round: the left edge is now on the right, the front edge at the back"
    );
    let first = |about: Axis, angle: u16| Lie::FIRST.turned(Turn::by(about, angle));
    assert_eq!(first(Axis::Z, 90).words().unwrap(), "spun on the bed: the face first up still up, the left edge now at the front");
    assert_eq!(first(Axis::Z, 270).words().unwrap(), "spun on the bed: the face first up still up, the right edge now at the front");
    assert_eq!(
        over(Axis::Y).turned(Turn::by(Axis::Z, 90)).words().unwrap(),
        "turned over and spun: the face first underneath up, the right edge now at the front"
    );
    assert_eq!(first(Axis::X, 90).words().unwrap(), "stood on an edge: the back edge up, the face first up now at the front");
    assert_eq!(first(Axis::X, 270).words().unwrap(), "stood on an edge: the front edge up, the face first underneath now at the front");
    assert_eq!(first(Axis::Y, 90).words().unwrap(), "stood on an edge: the left edge up, the front edge now at the front");
    assert_eq!(first(Axis::Y, 270).words().unwrap(), "stood on an edge: the right edge up, the front edge now at the front");
}

/// A turn's words say which edge comes up, of the material as it lies
/// before the turn, or where an edge goes on the bed; never the angle
/// alone. The turns over keep theirs to the letter.
#[test]
fn a_turn_says_which_edge_comes_up_or_where_one_goes() {
    let words = |about: Axis, angle: u16| Turn::by(about, angle).words();
    assert_eq!(words(Axis::X, 180), "turned over about X");
    assert_eq!(words(Axis::Y, 180), "turned over about Y");
    assert_eq!(Turn::over(Axis::Y).words(), "turned over about Y");
    assert_eq!(words(Axis::X, 90), "turned a quarter about X: the edge at the back comes up");
    assert_eq!(words(Axis::X, 270), "turned a quarter about X: the edge at the front comes up");
    assert_eq!(words(Axis::Y, 90), "turned a quarter about Y: the edge on the left comes up");
    assert_eq!(words(Axis::Y, 270), "turned a quarter about Y: the edge on the right comes up");
    assert_eq!(words(Axis::Z, 90), "spun a quarter on the bed: the edge on the right goes to the back");
    assert_eq!(words(Axis::Z, 180), "spun half round on the bed: the edge on the right goes to the left");
    assert_eq!(words(Axis::Z, 270), "spun a quarter on the bed: the edge on the right goes to the front");
    let mut all: Vec<String> = Vec::new();
    for about in [Axis::X, Axis::Y, Axis::Z] {
        for angle in [90, 180, 270] {
            let said = words(about, angle);
            assert!(!said.contains("degrees") && !all.contains(&said), "{said}");
            all.push(said);
        }
    }
    // Only the turns about X and Y by 180 are turns over.
    for about in [Axis::X, Axis::Y, Axis::Z] {
        for angle in [90, 180, 270] {
            assert_eq!(Turn::by(about, angle).is_over(), angle == 180 && about != Axis::Z, "{about:?} {angle}");
        }
    }
}
