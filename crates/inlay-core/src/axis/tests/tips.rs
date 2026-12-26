//! Where what holds a bar ends along it, for each far end, by hand: 13.4 mm of
//! the bar in the chuck and 4.9 in a second one, so that neither can be taken for
//! the other. And that nothing else reads how it is held.

use std::path::{Path, PathBuf};

use super::*;
use crate::axis::tips::Stretch;
use crate::turn::Lying;

const NEAR: f64 = 13.4;
const FAR: f64 = 4.9;
const LONG: f64 = 80.0;

fn close(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-9)
}

/// Of a bar said to be held so, on a machine that `has` that at the far end.
fn tips(has: FarEnd, held: bool, near: Option<f64>, far: Option<f64>) -> Tips {
    Tips::on(&Bar { in_chuck: near, tailstock: held, in_far_chuck: far, ..Bar::default() }, has)
}

fn is_stretch(stretch: Option<Stretch>, [from, to, long]: [f64; 3], jaws: &str) {
    let one = stretch.unwrap();
    assert!((one.from - from).abs() < 1e-9 && (one.to - to).abs() < 1e-9 && (one.long - long).abs() < 1e-9, "{one:?}");
    assert_eq!(one.jaws, jaws);
}

#[test]
fn a_bar_in_two_chucks_is_free_from_the_firsts_tips_to_the_seconds() {
    let t = tips(FarEnd::Chuck, true, Some(NEAR), Some(FAR));
    assert_eq!((t.first(), t.free_from(), t.far_end(), t.said_held()), (Some(NEAR), NEAR, FarEnd::Chuck, true));
    assert!(close(t.far(LONG), 75.1) && close(t.out(LONG), 61.7) && close(t.sticks_out(LONG), 66.6), "{t:?}");
    assert_eq!((t.in_first(), t.in_second(), t.said_in_second()), (Some(NEAR), Some(FAR), Some(FAR)));
    let [first, second] = t.in_the_jaws(LONG);
    is_stretch(first, [0.0, 13.4, 13.4], JAWS);
    is_stretch(second, [75.1, 80.0, 4.9], SECOND_JAWS);
}

/// On a tailstock, free, and said to be held where the machine has nothing:
/// cutting goes to the bar's end, whatever is said of a second chuck.
#[test]
fn a_bar_in_one_chuck_is_free_to_its_end() {
    let ends = [(FarEnd::Tailstock, true, FarEnd::Tailstock), (FarEnd::Tailstock, false, FarEnd::Nothing), (FarEnd::Chuck, false, FarEnd::Nothing), (FarEnd::Nothing, true, FarEnd::Nothing), (FarEnd::Nothing, false, FarEnd::Nothing)];
    for (has, held, by) in ends {
        for said in [None, Some(FAR)] {
            let t = tips(has, held, Some(NEAR), said);
            assert_eq!((t.first(), t.far(LONG), t.far_end(), t.said_held()), (Some(NEAR), Some(LONG), by, held), "{t:?}");
            assert!(close(t.out(LONG), 66.6) && close(t.sticks_out(LONG), 66.6), "{t:?}");
            assert_eq!((t.in_second(), t.said_in_second()), (None, said));
            let [first, second] = t.in_the_jaws(LONG);
            is_stretch(first, [0.0, 13.4, 13.4], JAWS);
            assert_eq!(second, None);
        }
    }
}

/// What is not said is not 0, but for where the bar is drawn from.
#[test]
fn what_is_not_said_is_not_known() {
    let t = tips(FarEnd::Chuck, true, None, None);
    assert_eq!((t.first(), t.far(LONG), t.out(LONG), t.sticks_out(LONG)), (None, None, None, None));
    assert_eq!((t.in_the_jaws(LONG), t.free_from(), t.far_end()), ([None, None], 0.0, FarEnd::Chuck));
    let far = tips(FarEnd::Chuck, true, None, Some(FAR));
    assert!(far.first().is_none() && close(far.far(LONG), 75.1) && far.out(LONG).is_none());
    is_stretch(far.in_the_jaws(LONG)[1], [75.1, 80.0, 4.9], SECOND_JAWS);
    let near = tips(FarEnd::Chuck, true, Some(NEAR), None);
    assert!(near.far(LONG).is_none() && near.out(LONG).is_none() && close(near.sticks_out(LONG), 66.6));
}

/// The places of a whole project stand where the tips are, as it first lies and at
/// a slant; on the bed there are none.
#[test]
fn the_places_no_tool_goes_begin_at_the_tips() {
    assert_eq!(Tips::of(&board(Vec::new())), None);
    let mut p = sized(bar(Vec::new()));
    let long = p.design.as_ref().unwrap().placed_size().0;
    let holds = |p: &mut Project, held: bool, far: Option<f64>| {
        let bar = p.base.held.bar_mut().unwrap();
        (bar.in_chuck, bar.tailstock, bar.in_far_chuck) = (Some(NEAR), held, far);
    };
    for degrees in [0.0, 37.0] {
        let turned = Lying::at(Turn::to(degrees).unwrap().on_axis().unwrap());
        let at = |p: &Project| {
            let places = Places::lying(p, turned).unwrap().unwrap();
            [Some(places.chuck.to), places.tailstock.map(|place| place.from), places.second_chuck.map(|place| place.from)]
        };
        p.machine.axis.as_mut().unwrap().far_end = None;
        holds(&mut p, false, None);
        assert_eq!(at(&p), [Some(NEAR), None, None]);
        holds(&mut p, true, None);
        assert_eq!(at(&p), [Some(NEAR), Some(long), None]);
        p.machine.axis.as_mut().unwrap().far_end = Some(FarEnd::Chuck);
        holds(&mut p, true, Some(FAR));
        assert_eq!(at(&p), [Some(NEAR), None, Some(long - FAR)]);
    }
}

/// The lines of the sources under `folder` that read the bar's three fields, but
/// for those of tests.
fn that_read_them(folder: &Path, found: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                that_read_them(&path, found);
            }
        } else if path.extension().is_some_and(|kind| kind == "rs") && path.file_name().is_some_and(|name| name != "tests.rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.lines().map(str::trim).take_while(|line| *line != "mod tests {").filter(|line| !line.starts_with("//"));
            let reads = |line: &&str| [".in_chuck", ".in_far_chuck", "bar.tailstock", "held.tailstock"].iter().any(|field| line.contains(field));
            found.extend(code.filter(reads).map(|line| (path.clone(), line.to_string())));
        }
    }
}

/// Where X 0 lies on the bar is known in one file: a reader beside it would go
/// wrong unseen once that moves.
#[test]
fn nothing_else_reads_how_the_bar_is_held() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    that_read_them(&core, &mut found);
    that_read_them(&core.join("../../inlay-wasm/src"), &mut found);
    let allowed = |path: &Path| ["tips.rs", "held.rs"].iter().any(|name| path == core.join("axis").join(name));
    // The fields' own file and the one reader, so that the search is known to find them.
    assert!(["tips.rs", "held.rs"].iter().all(|name| found.iter().any(|(path, _)| *path == core.join("axis").join(name))));
    let others: Vec<_> = found.iter().filter(|(path, _)| !allowed(path)).collect();
    assert!(others.is_empty(), "ask `axis::Tips` in its place: {others:?}");
}
