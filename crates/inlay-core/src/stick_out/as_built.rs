//! A file as it was built, had again from the one that was simulated: what the simulation
//! finds of the holder is put into the file ([`super::settle`]), and a file the list joins
//! with others is to be as it was before that.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use super::StickOut;
use crate::build::Built;

/// What [`super::settle`] changes of a file, as it was, but for the G-code: of that only its
/// first lines, those of the header, and a number for the whole, as a large file's is tens of
/// megabytes.
#[derive(Debug, Clone)]
pub(crate) struct AsBuilt {
    head: String,
    whole: u64,
    before: Vec<String>,
    stick_out: Vec<StickOut>,
}

/// How long the header is that `gcode` begins with, the lines [`super::settle`] looks through.
fn head(gcode: &str) -> usize {
    gcode.split_inclusive('\n').take_while(|line| line.starts_with('(')).map(str::len).sum()
}

fn number(gcode: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    gcode.hash(&mut hasher);
    hasher.finish()
}

impl AsBuilt {
    /// Of a file that is not simulated yet.
    pub(crate) fn of(built: &Built) -> AsBuilt {
        let head = built.gcode[..head(&built.gcode)].to_string();
        AsBuilt { head, whole: number(&built.gcode), before: built.before.clone(), stick_out: built.stick_out.clone() }
    }

    /// The file as it was, from `simulated`, what became of it. None where that is not had
    /// again to the letter.
    pub(crate) fn again(&self, simulated: &Built) -> Option<Built> {
        let gcode = self.head.clone() + &simulated.gcode[head(&simulated.gcode)..];
        (number(&gcode) == self.whole).then(|| Built { gcode, before: self.before.clone(), stick_out: self.stick_out.clone(), ..simulated.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::pocket;
    use super::*;
    use crate::build::{build, preview_built, Part};

    #[test]
    fn a_file_is_had_again_as_it_was_from_the_one_simulated() {
        let mut changed = 0;
        // Too deep for how the bit can sit in the collet, and shallow.
        for (depth, holder) in [(3.0, Some(20.0)), (14.0, Some(20.0)), (14.0, None)] {
            let mut p = pocket(depth);
            p.machine.holder_diameter = holder;
            let built = build(&p, &p.steps[0].id, Part::Pocket).unwrap();
            let as_built = AsBuilt::of(&built);
            let simulated = preview_built(built.clone()).built;
            changed += usize::from(simulated != built);
            assert!(as_built.again(&simulated).as_ref() == Some(&built), "{depth} {holder:?}");
            // Of another file it is not.
            let mut other = simulated;
            other.gcode.push_str("G0 X0\n");
            assert!(as_built.again(&other).is_none());
        }
        assert!(changed > 0);
    }
}
