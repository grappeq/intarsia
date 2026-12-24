//! A test whose subject no file reaches now that what holds a bar is a wall
//! ([`crate::axis::wall`]) asks for the walls to be left out while it runs:
//!
//! - what is said of a chuck as wide and as high as it is, of the bar in its
//!   jaws, and of a collet over it. These checks stand behind
//!   the wall as they were, and are held here to what they said before it.
//!
//! Only a test can: outside of them the walls always stand, which
//! [`the_switch_is_in_no_build_but_the_tests_own`] reads out of the sources.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use super::{JAWS, SECOND_JAWS};
use crate::build::{build, Part};
use crate::project::Project;

thread_local!(static LEFT_OUT: Cell<bool> = const { Cell::new(false) });

/// As it was before, once it is let go of.
pub(crate) struct Before(bool);

impl Drop for Before {
    fn drop(&mut self) {
        LEFT_OUT.set(self.0);
    }
}

/// Leaves the walls out on this thread for as long as what it gives is held.
#[must_use]
pub(crate) fn no_walls() -> Before {
    Before(LEFT_OUT.replace(true))
}

/// What `made` gives with the walls standing, among what leaves them out.
pub(crate) fn with_walls<T>(made: impl FnOnce() -> T) -> T {
    let _before = Before(LEFT_OUT.replace(false));
    made()
}

pub(crate) fn left_out() -> bool {
    LEFT_OUT.get()
}

/// Which of what holds a bar a line names, whichever check says it.
fn named(line: &str) -> &'static str {
    let all = [JAWS, SECOND_JAWS, "the tailstock"];
    let [one] = all.into_iter().filter(|what| line.contains(what)).collect::<Vec<_>>()[..] else { panic!("names not one of them: {line}") };
    one
}

/// Step `id` of `p`, refused in the lines `behind` with the walls left out, is
/// refused with them standing too: in a line of the wall of each place those
/// name, in the same order, and in nothing else.
pub(crate) fn walls_refuse(p: &Project, id: &str, behind: &[String]) {
    let walls = with_walls(|| build(p, id, Part::Pocket).unwrap_err());
    for line in &walls {
        let (what, from) = (named(line), if named(line) == "the tailstock" { "the bar's end" } else { "the jaws' tips" });
        let over = line.contains(&format!("\" would pass over {what}: no move goes "));
        let beside = line.contains("\" would come within ") && line.contains(&format!(" mm of {what}: no move goes that near, at any height. "));
        assert!((over || beside) && line.ends_with(&format!(" mm or more from {from}.")), "not of the wall: {line}");
    }
    let places = |lines: &[String]| lines.iter().map(|line| named(line)).collect::<Vec<_>>();
    assert_eq!(places(&walls), places(behind), "{walls:?} {behind:?}");
}

/// The lines of the core's sources outside `axis/tests/` that name the switch,
/// each with the line above it.
fn that_name_the_switch(folder: &Path, tests: &Path, found: &mut Vec<(PathBuf, String, String)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path != tests {
                that_name_the_switch(&path, tests, found);
            }
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<&str> = text.lines().map(str::trim).collect();
            for (k, line) in lines.iter().enumerate() {
                if line.contains("no_walls") && !line.starts_with("//") {
                    found.push((path.clone(), line.to_string(), lines[k.saturating_sub(1)].to_string()));
                }
            }
        }
    }
}

/// The switch stands in `axis::tests`, which is declared under `cfg(test)`,
/// and what reads it outside of there is under a `cfg(test)` of its own. Were
/// either taken away the crate's tests would still build, and only this fails.
#[test]
fn the_switch_is_in_no_build_but_the_tests_own() {
    let axis = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("axis");
    let text = std::fs::read_to_string(axis.join("mod.rs")).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let declared: Vec<usize> = (0..lines.len()).filter(|k| !lines[*k].starts_with("//") && lines[*k].ends_with("mod tests;")).collect();
    assert_eq!(declared.len(), 1);
    assert_eq!(lines[declared[0] - 1], "#[cfg(test)]", "`mod tests` of axis/mod.rs is built outside of the tests");

    let mut found = Vec::new();
    that_name_the_switch(axis.parent().unwrap(), &axis.join("tests"), &mut found);
    for (path, line, above) in &found {
        assert_eq!(above, "#[cfg(test)]", "built outside of the tests, in {}: {line}", path.display());
    }
    // The one reader, so that the search is known to find it.
    let [(path, line, _)] = &found[..] else { panic!("{found:?}") };
    assert!(*path == axis.join("places.rs") && line.starts_with("walls: if super::tests::no_walls::left_out() "), "{path:?} {line}");
}

/// It is of the thread and of the time it is held, and no longer.
#[test]
fn the_walls_stand_again_after_a_test_that_leaves_them_out() {
    assert!(!left_out());
    {
        let _open = no_walls();
        assert!(left_out() && !with_walls(left_out) && left_out());
        assert!(!std::thread::spawn(left_out).join().unwrap());
    }
    assert!(!left_out());
}
