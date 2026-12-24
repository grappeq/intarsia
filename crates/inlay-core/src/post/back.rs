//! What the check of a written file on the 4th axis holds of its moves in the
//! machine's coordinates: that there are the two there are to be, the tool up
//! and then Y alone to the back, right before each change of tool and right
//! before the one `G28`, and none anywhere else; and that after a change the
//! file goes along the back in X alone, straight out in Y alone, and only
//! then down.

use crate::gcode::{machine_line, MachineLine};

/// Whether a line holds the word that asks for the machine's coordinates.
pub(super) fn is_machine(line: &str) -> bool {
    line.split(' ').any(|word| word.starts_with("G53"))
}

/// What is wrong with the order of a file's lines, with their numbers.
pub(super) fn problems(gcode: &str) -> Vec<String> {
    let lines: Vec<&str> = gcode.lines().collect();
    let kind = |at: Option<usize>| at.and_then(|at| lines.get(at)).and_then(|line| machine_line(line));
    let leaves = |at: usize| lines.get(at).is_some_and(|line| line.starts_with("M6 ") || line.split(' ').any(|word| word == "G28"));
    let mut found = Vec::new();
    let mut fail = |at: usize, what: &str| found.push(format!("line {}: {what}", at + 1));
    for (at, line) in lines.iter().enumerate() {
        match machine_line(line) {
            Some(MachineLine::Up) if !matches!(kind(Some(at + 1)), Some(MachineLine::Back(_))) => {
                fail(at, "the tool is lifted in the machine's coordinates and not taken straight back after");
            }
            Some(MachineLine::Back(_)) if !leaves(at + 1) => fail(at, "the tool is taken to the back for no change of tool and no end"),
            _ => {}
        }
        if !leaves(at) || line.starts_with('(') {
            continue;
        }
        let before = [at.checked_sub(2), at.checked_sub(1)].map(kind);
        if !matches!(before, [Some(MachineLine::Up), Some(MachineLine::Back(_))]) {
            fail(at, "a change of tool and G28 come right after the tool is lifted and taken straight back");
        }
        if !line.starts_with("M6 ") {
            if *line != "G28" || lines.get(at + 1) != Some(&"M30") {
                fail(at, "G28 stands alone and only before the end");
            }
            continue;
        }
        // The first moves after a change, the turns of A left out.
        let moves = lines[at + 1..].iter().filter(|line| line.starts_with('G') && !line.starts_with("G0 A") && !line.starts_with("G4 "));
        let words: Vec<Vec<&str>> = moves.take(3).map(|line| line.split(' ').collect()).collect();
        let alone = |k: usize, letter: char| matches!(words.get(k).map(Vec::as_slice), Some(["G0", word]) if word.starts_with(letter));
        // A tool that is put in and moves nowhere goes straight to the next lift.
        let nowhere = words.first().is_some_and(|words| words[0] == "G53");
        if !nowhere && !(alone(0, 'X') && alone(1, 'Y') && alone(2, 'Z')) {
            fail(at, "after a change of tool the file goes along the back in X alone, then in Y alone, then down");
        }
    }
    found
}
