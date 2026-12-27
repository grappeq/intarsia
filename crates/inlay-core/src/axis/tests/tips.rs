//! Where what holds a bar ends along it, for each far end, by hand. And that
//! nothing else reads how it is held.

use std::path::{Path, PathBuf};

use super::*;
use crate::axis::tips::Stretch;
use crate::turn::Lying;

const LONG: f64 = 61.7;

/// Of a bar said to be set up on `on`, on a machine that `has` that at the far end.
fn tips(has: FarEnd, on: Option<SetUpOn>) -> Tips {
    Tips::on(&Bar { far_end: on, ..Bar::default() }, has)
}

const BEFORE: Option<Stretch> = Some(Stretch { from: f64::NEG_INFINITY, to: 0.0, jaws: JAWS });

#[test]
fn a_bar_in_two_chucks_is_free_from_the_firsts_tips_to_the_seconds() {
    let t = tips(FarEnd::Chuck, Some(SetUpOn::Chuck));
    assert_eq!((t.first(), t.far(LONG), t.far_end(), t.said_held(), t.set_up_on()), (Some(0.0), Some(LONG), FarEnd::Chuck, true, Some(SetUpOn::Chuck)));
    assert_eq!(t.in_the_jaws(LONG), [BEFORE, Some(Stretch { from: LONG, to: f64::INFINITY, jaws: SECOND_JAWS })]);
}

/// On a tailstock, free, and said to be held where the machine has nothing:
/// cutting goes to the bar's end.
#[test]
fn a_bar_in_one_chuck_is_free_to_its_end() {
    let (on_tailstock, in_chuck) = (Some(SetUpOn::Tailstock), Some(SetUpOn::Chuck));
    let ends = [
        (FarEnd::Tailstock, on_tailstock, FarEnd::Tailstock),
        (FarEnd::Tailstock, None, FarEnd::Nothing),
        (FarEnd::Chuck, None, FarEnd::Nothing),
        (FarEnd::Nothing, on_tailstock, FarEnd::Nothing),
        (FarEnd::Nothing, in_chuck, FarEnd::Nothing),
        (FarEnd::Nothing, None, FarEnd::Nothing),
    ];
    for (has, on, by) in ends {
        let t = tips(has, on);
        assert_eq!((t.first(), t.far(LONG), t.far_end(), t.said_held()), (Some(0.0), Some(LONG), by, on.is_some()), "{t:?}");
        assert_eq!(t.in_the_jaws(LONG), [BEFORE, None]);
    }
}

/// Whatever the page's width is.
#[test]
fn a_length_not_said_is_not_known() {
    let t = Tips::on(&Bar { far_end: Some(SetUpOn::Chuck), length_not_said: true, ..Bar::default() }, FarEnd::Chuck);
    assert_eq!((t.length_not_said(), t.first(), t.far(LONG), t.in_the_jaws(LONG), t.far_end()), (true, None, None, [None, None], FarEnd::Chuck));
}

/// The places of a whole project stand where the tips are, as it first lies and at
/// a slant; on the bed there are none.
#[test]
fn the_places_no_tool_goes_begin_at_the_tips() {
    assert_eq!(Tips::of(&board(Vec::new())), None);
    let mut p = sized(bar(Vec::new()));
    let long = p.design.as_ref().unwrap().placed_size().0;
    for degrees in [0.0, 37.0] {
        let turned = Lying::at(Turn::to(degrees).unwrap().on_axis().unwrap());
        let at = |p: &Project| {
            let places = Places::lying(p, turned).unwrap().unwrap();
            [Some(places.chuck.to), places.tailstock.map(|place| place.from), places.second_chuck.map(|place| place.from)]
        };
        for (has, on, want) in [
            (None, None, [Some(0.0), None, None]),
            (None, Some(SetUpOn::Tailstock), [Some(0.0), Some(long), None]),
            (Some(FarEnd::Chuck), Some(SetUpOn::Chuck), [Some(0.0), None, Some(long)]),
        ] {
            p.machine.axis.as_mut().unwrap().far_end = has;
            p.base.held.bar_mut().unwrap().far_end = on;
            assert_eq!(at(&p), want);
        }
    }
}

/// The lines of the sources under `folder` that read the bar's fields of that, but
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
            let reads = |line: &&str| ["bar.length_not_said", "bar.far_end", "held.far_end"].iter().any(|field| line.contains(field));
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
