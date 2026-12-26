//! What the check of a written file on the 4th axis holds of its way to the
//! back and out from it: that the tool crosses over the bar at one height
//! alone, the same all through the file, and is lifted only behind the module;
//! that the two moves in the machine's coordinates come right before each
//! change of tool and right before the one `G28`, and none anywhere else; and
//! that after a change the file goes along the back in X alone, to that height
//! in Z alone, and only then straight out in Y alone.
//!
//! Which height that is no text says. The reader is told it, and holds the
//! file to it ([`crate::gcode::interpret_on_axis`]).

use crate::gcode::{machine_line, MachineLine};

/// Whether a line holds the word that asks for the machine's coordinates.
pub(super) fn is_machine(line: &str) -> bool {
    line.split(' ').any(|word| word.starts_with("G53"))
}

/// Whether a line changes the tool or ends the file.
fn leaves(line: &str) -> bool {
    !line.starts_with('(') && (line.starts_with("M6 ") || line.split(' ').any(|word| word == "G28"))
}

/// The number of a line that is `G0` and `letter` alone, as it is written.
fn alone(line: Option<&&str>, letter: char) -> Option<String> {
    line?.strip_prefix("G0 ")?.strip_prefix(letter).filter(|number| !number.contains(' ')).map(str::to_string)
}

/// What is wrong with the order of a file's lines, with their numbers.
pub(super) fn problems(gcode: &str) -> Vec<String> {
    let lines: Vec<&str> = gcode.lines().collect();
    let mut found = Vec::new();
    let mut fail = |at: usize, what: &str| found.push(format!("line {}: {what}", at + 1));
    // The height the bar is crossed at, as the first change of tool says it.
    let mut travel: Option<String> = None;
    // Whether the tool in has been moved, and the Z last said with it.
    let mut moved = false;
    let mut said: Option<String> = None;
    for (at, line) in lines.iter().enumerate() {
        if machine_line(line).is_some() && !(1..=2).any(|on| lines.get(at + on).is_some_and(|line| leaves(line))) {
            fail(at, "the tool is lifted or taken to the back for no change of tool and no end");
        }
        if !leaves(line) {
            if line.starts_with('G') && !is_machine(line) {
                moved |= line.split(' ').any(|word| word.starts_with(['X', 'Y', 'Z']));
                said = line.split(' ').find_map(|word| word.strip_prefix('Z')).map(str::to_string).or(said);
            }
            continue;
        }
        let before = [2, 1].map(|by| at.checked_sub(by).and_then(|at| machine_line(lines[at])));
        match before {
            [Some(MachineLine::Back(_)), Some(MachineLine::Up)] if moved => {
                if said.is_none() || said != travel {
                    fail(at - 2, "the tool goes to the back over the bar at another height than it came out at");
                }
            }
            [Some(MachineLine::Up), Some(MachineLine::Back(_))] if !moved => {}
            _ if moved => fail(at, "a change of tool and G28 come right after the tool is taken straight back and lifted there"),
            _ => fail(at, "with no tool moved yet, a change of tool and G28 come right after the tool is lifted and taken straight back"),
        }
        (moved, said) = (false, None);
        if !line.starts_with("M6 ") {
            if *line != "G28" || lines.get(at + 1) != Some(&"M30") {
                fail(at, "G28 stands alone and only before the end");
            }
            continue;
        }
        // The first moves after a change, the turns of A left out.
        let moves = lines[at + 1..].iter().filter(|line| line.starts_with('G') && !line.starts_with("G0 A") && !line.starts_with("G4 "));
        let first: Vec<&str> = moves.take(3).copied().collect();
        // A tool that is put in and moves nowhere goes straight to the next lift.
        if first.first().is_some_and(|line| is_machine(line)) {
            continue;
        }
        let height = alone(first.get(1), 'Z');
        if alone(first.first(), 'X').is_none() || height.is_none() || alone(first.get(2), 'Y').is_none() {
            fail(at, "after a change of tool the file goes along the back in X alone, then to the height of travel in Z alone, then out in Y alone");
        } else if travel.is_some() && travel != height {
            fail(at, "after this change of tool the bar is crossed at another height than before");
        }
        travel = travel.or(height);
    }
    found
}
