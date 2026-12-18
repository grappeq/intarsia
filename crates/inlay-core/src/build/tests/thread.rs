use super::*;

// Thread milling.

/// The M4×0.7 thread mill of the starter set, with its row for brass:
/// 96 mm/min at its centre on the thread it is sold for.
pub(super) fn m4_thread_mill() -> Tool {
    Tool {
        id: "t-m4".into(),
        thread_diameter: Some(4.0),
        pitch: Some(0.7),
        drill_diameter: Some(3.3),
        flute_length: Some(12.0),
        shank_diameter: 3.175,
        tip_angle: Some(60.0),
        flutes: Some(3),
        cutting: vec![CuttingSettings::new(Material::new("brass"), 12000, 96.0, 96.0, 0.315, 0.7)],
        ..Tool::new("M4×0.7 Thread Mill 12 reach", ToolKind::ThreadMill, 3.15)
    }
}


/// Changes the thread step of `p`.
pub(super) fn with_thread(mut p: Project, change: impl FnOnce(&mut Task)) -> Project {
    change(&mut p.steps[0].task);
    p
}

/// The hole's centre in the thread tests.
pub(super) const HOLE: [f64; 2] = [20.0, 15.0];

fn thread_built(p: &Project) -> Built {
    build(p, "j", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"))
}

fn thread_refused(p: &Project) -> String {
    build(p, "j", Part::Pocket).unwrap_err().join(" | ")
}

/// The passes of a thread file round the hole, as its moves have them:
/// the radius of each helix and its feed, in order.
fn helices(built: &Built) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut in_helix = false;
    for m in &built.program.moves {
        match m {
            Move::Arc { to, center, feed, .. } if distance(*center, HOLE) < 1e-6 => {
                if !in_helix {
                    out.push((distance(*center, [to[0], to[1]]), *feed));
                }
                in_helix = true;
            }
            _ => in_helix = false,
        }
    }
    out
}

/// The plan's sample: M4×0.7, right hand, 5 mm deep, the hole at X20
/// Y15, its last pass on R = 0.425, line by line. Two things differ from
/// the plan's lines, and neither is a fault of either: the file comes
/// down to the travel height above the hole before "Plunge from", as
/// every file does after a tool change, which the plan leaves out; and
/// the centre of each lead, 20.2125, is written 20.212 (the number a hair
/// under it as the machine holds it), so the lead in says I0.212 and the
/// lead out I-0.213 where the plan, rounding the half up, says I0.213 and
/// I-0.212. Either reads back within a thousandth of the circle.
#[test]
fn the_plans_m4_thread_is_written_as_the_plan_has_it() {
    let built = thread_built(&thread_project(Some(5.0), Hand::Right));
    let lines: Vec<&str> = built.gcode.lines().collect();
    let from = lines.iter().position(|l| *l == "G0 X20.000 Y15.000").unwrap();
    let mut want: Vec<String> = [
        "G0 X20.000 Y15.000",
        "G0 Z5.000",
        "G0 Z1.000",
        "G1 Z-5.000 F96",
        "G3 X20.425 Y15.000 Z-4.825 I0.212 J0.000",
    ]
    .iter()
    .map(|l| l.to_string())
    .collect();
    for k in 1..=14 {
        let z = -4.825 + 0.35 * k as f64;
        want.push(if k % 2 == 1 {
            format!("G3 X19.575 Y15.000 Z{z:.3} I-0.425 J0.000")
        } else {
            format!("G3 X20.425 Y15.000 Z{z:.3} I0.425 J0.000")
        });
    }
    want.push("G3 X20.000 Y15.000 Z0.250 I-0.213 J0.000".into());
    want.push("G0 Z5.000".into());
    want.push("M5".into());
    assert_eq!(lines[from..from + want.len()], want.iter().map(String::as_str).collect::<Vec<_>>()[..]);
    // The plan's own lines, where it gives them.
    for line in [
        "G3 X19.575 Y15.000 Z-4.475 I-0.425 J0.000",
        "G3 X20.425 Y15.000 Z-4.125 I0.425 J0.000",
        "G3 X20.425 Y15.000 Z0.075 I0.425 J0.000",
    ] {
        assert!(lines.contains(&line), "{line}");
    }
    assert!(!built.gcode.contains("G2 "));
    // Built by itself, on a stock not known.
    assert_eq!(built.warnings, ["Whether the holes are there could not be checked: the steps before this one are not built."]);
    assert_eq!(built.before, Vec::<String>::new());
    let notes = built.notes.join(" | ");
    assert!(notes.contains("gives no flat on its teeth"), "{notes}");
    assert!(notes.contains("Flanks still thinned by: 0.034 mm."), "{notes}");
    assert!(notes.contains("the feed at the teeth 452 mm/min"), "{notes}");
    assert!(notes.contains("the hole at the thread's outer width, 4 mm"), "{notes}");
    assert_eq!(built.stock.through, 0.0);
}

/// Every point the file's reader makes of a helix lies on the thread's
/// own helix: at the pass's radius, and as high as its angle says, one
/// pitch to a turn, whatever the pass. Up for a right hand from a
/// quarter pitch above the bottom; down for a left from the top.
#[test]
fn every_point_of_a_thread_lies_on_its_helix() {
    use std::f64::consts::TAU;
    for hand in [Hand::Right, Hand::Left] {
        let p = with_thread(thread_project(Some(5.0), hand), |t| {
            if let Task::Thread { passes, spring, .. } = t {
                *passes = Some(3);
                *spring = true;
            }
        });
        let built = thread_built(&p);
        let radii: Vec<f64> = helices(&built).iter().map(|h| h.0).collect();
        assert_eq!(radii.len(), 4);
        let pitch = 0.7;
        let turns = crate::ops::thread::half_turns(-5.0, 0.0, pitch);
        let top = -5.0 + pitch / 2.0 + turns as f64 * pitch / 2.0;
        let mut points = 0;
        for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
            for q in [s.from, s.to] {
                let off = distance(HOLE, [q[0], q[1]]);
                // On a helix: at a pass's radius, and inside the hole's
                // length, not on a lead.
                let Some(r) = radii.iter().find(|r| (off - **r).abs() < 0.002) else {
                    continue;
                };
                let a = (q[1] - HOLE[1]).atan2(q[0] - HOLE[0]).rem_euclid(TAU);
                let along = pitch * a / TAU;
                let z0 = match hand {
                    Hand::Right => -5.0 + pitch / 4.0 + along,
                    Hand::Left => top - pitch / 4.0 - along,
                };
                let off_helix = (q[2] - z0).rem_euclid(pitch);
                let off_helix = off_helix.min(pitch - off_helix);
                // A lead's end on the wall is on the helix too; its other
                // points are nearer the centre than any pass.
                assert!(off_helix < 0.003, "{hand:?}: {q:?} is {off_helix} off the helix of radius {r}");
                points += 1;
            }
        }
        assert!(points > 4 * 14 * 10, "{points} points");
    }
}

/// The file is written within what the writer and the reader take: no
/// arc anywhere near a whole circle, every arc's ends on its circle, and
/// what is read back ends each arc where the moves do.
#[test]
fn a_thread_file_reads_back_as_its_moves() {
    for hand in [Hand::Right, Hand::Left] {
        for spring in [false, true] {
            let p = with_thread(thread_project(None, hand), |t| {
                if let Task::Thread {
                    passes, spring: s, ..
                } = t
                {
                    *passes = Some(3);
                    *s = spring;
                }
            });
            let built = thread_built(&p);
            let arcs: Vec<([f64; 3], [f64; 2])> = built
                .program
                .moves
                .iter()
                .filter_map(|m| match m {
                    Move::Arc { to, center, clockwise, .. } => {
                        assert!(!clockwise);
                        Some((*to, *center))
                    }
                    _ => None,
                })
                .collect();
            // The arcs of the file, by its lines.
            let mut by_line: Vec<Vec<&gcode::Segment>> = Vec::new();
            let text: Vec<&str> = built.gcode.lines().collect();
            for s in &built.interpreted.segments {
                if !text[s.line as usize - 1].starts_with("G3") {
                    continue;
                }
                match by_line.last_mut() {
                    Some(run) if run[0].line == s.line => run.push(s),
                    _ => by_line.push(vec![s]),
                }
            }
            assert_eq!(by_line.len(), arcs.len());
            for (run, (to, center)) in by_line.iter().zip(&arcs) {
                let end = run.last().unwrap().to;
                for k in 0..3 {
                    assert!((end[k] - to[k]).abs() < 0.0006, "{end:?} for {to:?}");
                }
                let r = distance(*center, [to[0], to[1]]);
                assert!(r >= 0.01, "an arc of radius {r}");
                let swept: f64 = run.iter().map(|s| distance([s.from[0], s.from[1]], [s.to[0], s.to[1]])).sum();
                // Half a circle at most, never a whole one.
                assert!(swept <= std::f64::consts::PI * r + 0.003, "{swept} round a radius of {r}");
                for s in run.iter() {
                    let off = distance(*center, [s.to[0], s.to[1]]);
                    assert!((off - r).abs() < 0.0025, "{off} for {r}");
                }
            }
            assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        }
    }
}

/// The teeth never go past the thread's outer width, and the tool goes
/// down into the hole only at its centre, where it clears the wall: fed
/// or fast, it never moves down off the middle but round the wall as it
/// cuts the thread.
#[test]
fn the_tool_never_goes_past_the_thread_nor_into_the_wall_on_its_way() {
    for hand in [Hand::Right, Hand::Left] {
        for passes in [1, 2, 3] {
            let p = with_thread(thread_project(Some(5.0), hand), |t| {
                if let Task::Thread { passes: n, .. } = t {
                    *n = Some(passes);
                }
            });
            let built = thread_built(&p);
            let last = 0.425;
            for s in &built.interpreted.segments {
                for q in [s.from, s.to] {
                    if q[2] < 1.0 {
                        assert!(distance(HOLE, [q[0], q[1]]) <= last + 0.001, "{q:?}");
                    }
                }
                let at_centre = |q: [f64; 3]| distance(HOLE, [q[0], q[1]]) < 1e-3;
                // Fast below the surface only up or down the middle.
                if s.rapid && s.from[2].min(s.to[2]) < 0.0 {
                    assert!(at_centre(s.from) && at_centre(s.to), "{hand:?}: rapid {s:?}");
                }
                // A right-hand thread goes down only at the centre.
                if hand == Hand::Right && s.to[2] < s.from[2] - 1e-9 {
                    assert!(at_centre(s.from) && at_centre(s.to), "down off the centre: {s:?}");
                }
            }
            // Every way down into the hole is at the centre, where the
            // tool, 3.15 mm wide, clears the hole drilled 3.3 mm.
            let first_down = built
                .interpreted
                .segments
                .iter()
                .find(|s| !s.rapid && s.to[2] < s.from[2])
                .unwrap();
            assert!(at(first_down.to, HOLE));
        }
    }
    fn at(q: [f64; 3], c: [f64; 2]) -> bool {
        distance(c, [q[0], q[1]]) < 1e-3
    }
}

#[test]
fn both_hands_climb_counter_clockwise_over_the_same_length() {
    let right = thread_built(&thread_project(Some(5.0), Hand::Right));
    let left = thread_built(&thread_project(Some(5.0), Hand::Left));
    for built in [&right, &left] {
        assert!(!built.gcode.contains("G2 "));
    }
    let span = |built: &Built| {
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && distance(HOLE, [s.to[0], s.to[1]]) > 0.4)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s.to[2]), hi.max(s.to[2])))
    };
    let (a, b) = (span(&right), span(&left));
    assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9, "{a:?} {b:?}");
    // The right hand's arcs go up, the left's down; the left ends at the
    // bottom and goes up the middle.
    let heights = |built: &Built| -> Vec<f64> {
        built
            .program
            .moves
            .iter()
            .filter_map(|m| match m {
                Move::Arc { to, .. } => Some(to[2]),
                _ => None,
            })
            .collect()
    };
    assert!(heights(&right).windows(2).all(|w| w[1] > w[0]));
    assert!(heights(&left).windows(2).all(|w| w[1] < w[0]));
    assert!((heights(&left).last().unwrap() + 5.0).abs() < 1e-9);
    assert!(left.gcode.contains("G3 X20.425 Y15.000 Z0.075 I0.212 J0.000"), "{}", left.gcode);
    let notes = left.notes.join(" | ");
    assert!(notes.contains("left hand, going down from the top"), "{notes}");
}

#[test]
fn a_thread_goes_right_through_or_stops_where_it_is_told() {
    // Right through: past the bottom by the pitch and the setup's 0.2 mm.
    let through = thread_built(&thread_project(None, Hand::Right));
    let lowest = |built: &Built| {
        built.interpreted.segments.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min)
    };
    assert!((lowest(&through) + 8.9).abs() < 1e-9, "{}", lowest(&through));
    assert!((through.stock.through - 0.9).abs() < 1e-9);
    assert!(through.before.iter().any(|b| b.contains("spoilboard") && b.contains("0.9 mm past")), "{:?}", through.before);
    // Blind, from where the holes start: 3 mm below a start 2 mm deep.
    let blind = thread_built(&with_thread(thread_project(Some(3.0), Hand::Right), |t| {
        if let Task::Thread { start_depth, .. } = t {
            *start_depth = 2.0;
        }
    }));
    assert!((lowest(&blind) + 5.0).abs() < 1e-9);
    assert_eq!(blind.stock.through, 0.0);
    assert!(!blind.before.iter().any(|b| b.contains("spoilboard")));
    // The helix runs out of the top of the hole, 2 mm deep, by less than
    // half a pitch, and comes down fast to the plunge height above it.
    let top = blind
        .program
        .moves
        .iter()
        .filter_map(|m| match m {
            Move::Arc { to, center, .. } if distance(*center, HOLE) < 1e-6 => Some(to[2]),
            _ => None,
        })
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(top >= -2.0 - 1e-9 && top < -2.0 + 0.35, "{top}");
    assert!(blind.gcode.contains("G0 Z-1.000\nG1 Z-5.000"), "{}", blind.gcode);
    // As deep as the stock: refused, with the way to go through.
    let refused = thread_refused(&with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { start_depth, .. } = t {
            *start_depth = 3.0;
        }
    }));
    assert!(refused.contains("The cut is 8 mm deep but the stock is only 8 mm thick. To cut right through"), "{refused}");

}

#[test]
fn passes_are_of_equal_area_and_the_last_runs_twice_when_asked() {
    for passes in [1, 2, 3] {
        for spring in [false, true] {
            let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
                if let Task::Thread { passes: n, spring: s, .. } = t {
                    *n = Some(passes);
                    *s = spring;
                }
            });
            let built = thread_built(&p);
            let found = helices(&built);
            let mut want = crate::threads::pass_radii(3.3, 3.15, 0.425, passes);
            if spring {
                want.push(0.425);
            }
            assert_eq!(found.len(), want.len(), "{passes} {spring}");
            for ((r, feed), w) in found.iter().zip(&want) {
                assert!((r - w).abs() < 1e-9, "{found:?} for {want:?}");
                // The teeth at 452 mm/min whatever the circle.
                let teeth = feed * (r + 3.15 / 2.0) / r;
                assert!((teeth - 96.0 * 4.0 / 0.85).abs() < 1e-6, "{teeth}");
            }
            // An earlier pass, on a smaller circle, is fed slower.
            assert!(found.windows(2).all(|w| w[0].1 <= w[1].1 + 1e-12));
            assert!((found.last().unwrap().1 - 96.0).abs() < 1e-9);
            // Down the middle once fed, and after that fast to 0.5 mm
            // above the bottom.
            let downs = built.gcode.matches("G1 Z-5.000").count();
            assert_eq!(downs, want.len());
            assert_eq!(built.gcode.matches("G0 Z-4.500").count(), want.len() - 1);
        }
    }
    // None given on the step: the row's, else 2.
    let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { passes, .. } = t {
            *passes = None;
        }
    });
    assert_eq!(helices(&thread_built(&p)).len(), 2);
    let mut row = p.clone();
    row.tools[2].cutting[0].passes = Some(4);
    assert_eq!(helices(&thread_built(&row)).len(), 4);
}

/// The owner's M1.4×0.3 bit, 1.05 mm across, in a 1.15 mm hole in three
/// passes. His log ran 0.122, 0.149 and 0.175: the first and the last are
/// the passes of equal area; the second of equal area is 0.152, 0.003
/// out from his, which split the rest of the depth in two.
#[test]
fn the_owners_m1_4_bit_runs_his_first_and_last_radius() {
    let mut p = with_thread(thread_project(Some(3.0), Hand::Right), |t| {
        if let Task::Thread {
            diameter,
            pitch,
            hole,
            passes,
            ..
        } = t
        {
            *diameter = 1.4;
            *pitch = 0.3;
            *hole = Some(1.15);
            *passes = Some(3);
        }
    });
    let bit = &mut p.tools[2];
    bit.name = "M1.4×0.3 Thread Mill".into();
    bit.diameter = 1.05;
    bit.thread_diameter = Some(1.4);
    bit.pitch = Some(0.3);
    bit.drill_diameter = Some(1.1);
    bit.flute_length = Some(4.4);
    bit.shank_diameter = 4.0;
    bit.cutting[0].feed = 20.0;
    bit.cutting[0].plunge = 20.0;
    let built = thread_built(&p);
    let radii: Vec<f64> = helices(&built).iter().map(|h| h.0).collect();
    assert_eq!(radii.len(), 3);
    assert!((radii[0] - 0.122).abs() < 0.0006, "{radii:?}");
    assert!((radii[1] - 0.152).abs() < 0.0006, "{radii:?}");
    assert!((radii[2] - 0.175).abs() < 1e-9, "{radii:?}");
    assert!(built.gcode.contains("I0.175 J0.000") || built.gcode.contains("I-0.175 J0.000"));
}

#[test]
fn a_thread_files_time_is_its_length_over_its_feeds() {
    let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { passes, spring, .. } = t {
            *passes = Some(2);
            *spring = true;
        }
    });
    let built = thread_built(&p);
    // Worked out from the moves: arcs as helices, at their feeds; the
    // reader's are chords of them, a little shorter.
    let rapid = p.machine.rapid_rate;
    let mut at: Option<[f64; 3]> = None;
    let mut minutes = 0.0;
    for m in &built.program.moves {
        match m {
            Move::Rapid { to } => {
                if let Some(from) = at {
                    minutes += (0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f64>().sqrt() / rapid;
                }
                at = Some(*to);
            }
            Move::Feed { to, feed } => {
                let from = at.unwrap();
                minutes += (0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f64>().sqrt() / feed;
                at = Some(*to);
            }
            Move::Arc { to, center, feed, .. } => {
                let from = at.unwrap();
                let r = distance(*center, [to[0], to[1]]);
                let around = std::f64::consts::PI * r;
                minutes += around.hypot(to[2] - from[2]) / feed;
                at = Some(*to);
            }
            // From where the reader takes a tool change to leave it.
            Move::RapidXy { to } => at = Some([to[0], to[1], gcode::TOOL_CHANGE_Z]),
            _ => {}
        }
    }
    let off = (built.stats.minutes - minutes).abs() / minutes;
    assert!(off < 0.01, "{} against {minutes}", built.stats.minutes);
    // Two passes and one more of an M4 5 mm deep: under a minute.
    assert!(built.stats.minutes < 1.0, "{}", built.stats.minutes);
}

#[test]
fn a_thread_is_refused_what_it_cannot_cut() {
    let p = || thread_project(Some(5.0), Hand::Right);
    let change_tool = |change: &dyn Fn(&mut Tool)| {
        let mut p = p();
        change(&mut p.tools[2]);
        thread_refused(&p)
    };
    let change_task = |change: &dyn Fn(&mut Task)| thread_refused(&with_thread(p(), |t| change(t)));
    // A tool of another kind.
    let said = change_task(&|t| {
        if let Task::Thread { tool_id, .. } = t {
            *tool_id = Some("t-endmill".into());
        }
    });
    assert!(said.contains("is not a thread mill"), "{said}");
    // A tool wider than the hole.
    let said = change_task(&|t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.0);
        }
    });
    assert_eq!(
        said,
        "\"M4×0.7 Thread Mill 12 reach\" is 3.15 mm across its teeth, and the hole is 3 mm: it does not go in. Drill the hole 3.3 mm."
    );
    // A hole as wide as the thread.
    let said = change_task(&|t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(4.1);
        }
    });
    assert_eq!(said, "The hole is 4.1 mm wide: nothing is left for an M4 thread.");
    // Deeper than the tool reaches, its shoulder first.
    let mut deep = p();
    deep.base.thickness = 20.0;
    let deep = with_thread(deep, |t| {
        if let Task::Thread { depth, .. } = t {
            *depth = Some(12.5);
        }
    });
    let said = thread_refused(&deep);
    assert!(said.contains("The thread goes 12.5 mm deep, but \"M4×0.7 Thread Mill 12 reach\" reaches only 12 mm."), "{said}");
    let mut shoulder = deep.clone();
    shoulder.tools[2].shoulder_length = Some(14.0);
    shoulder.tools[2].flute_length = Some(1.0);
    assert!(build(&shoulder, "j", Part::Pocket).is_ok());
    // A tooth too flat for the pitch.
    let said = change_tool(&|tool| tool.tip_flat = Some(0.1));
    assert_eq!(
        said,
        "The flat on the teeth of \"M4×0.7 Thread Mill 12 reach\" is 0.1 mm, too wide for a pitch of 0.7 mm: the finest it cuts is 0.8 mm."
    );
    // More than one row of teeth.
    let said = change_tool(&|tool| tool.teeth_rows = Some(3));
    assert!(said.contains("has 3 rows of teeth: a thread mill with more than one is not cut with yet."), "{said}");
    // Teeth of another profile.
    let said = change_tool(&|tool| tool.tip_angle = Some(55.0));
    assert!(said.contains("are 55°, and a thread here has a 60° profile"), "{said}");
    // A cutter as wide as the thread.
    let said = change_tool(&|tool| tool.diameter = 4.0);
    assert!(said.contains("too wide to go round inside an M4 thread"), "{said}");
    // No tool, and no row for the material.
    let said = change_task(&|t| {
        if let Task::Thread { tool_id, .. } = t {
            *tool_id = None;
        }
    });
    assert_eq!(said, "Choose a thread mill.");
    let said = change_tool(&|tool| tool.cutting[0].material = Material::HARDWOOD);
    assert!(said.contains("has no cutting settings for brass"), "{said}");
    // A start below the end.
    let said = change_task(&|t| {
        if let Task::Thread { depth, start_depth, .. } = t {
            *depth = None;
            *start_depth = 8.0;
        }
    });
    assert!(said.contains("The holes start 8 mm deep, but the stock is only 8 mm thick."), "{said}");
}

#[test]
fn a_thread_warns_of_what_comes_out_otherwise_than_meant() {
    let p = || thread_project(Some(5.0), Hand::Right);
    // A sharper tooth takes the loss back, as far as it reaches: the
    // plan's M4 with a flat of 0.07 mm.
    let mut sharp = p();
    sharp.tools[2].tip_flat = Some(0.07);
    let built = thread_built(&sharp);
    let notes = built.notes.join(" | ");
    assert!(notes.contains("Taken back for the cutter's size: 0.015 mm."), "{notes}");
    assert!(notes.contains("Flanks still thinned by: 0.018 mm."), "{notes}");
    assert!((helices(&built)[0].0 - 0.425).abs() < 0.0006);
    // A large cutter leaves more than a twentieth of the pitch.
    let mut large = p();
    large.tools[2].diameter = 3.6;
    large.tools[2].thread_diameter = None;
    let built = thread_built(&with_thread(large, |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.62);
        }
    }));
    let warnings = built.warnings.join(" | ");
    assert!(
        warnings.contains("\"M4×0.7 Thread Mill 12 reach\" is 90% of the thread's width: the flanks come out 0.084 mm thin. A looser fit, not a fault."),
        "{warnings}"
    );
    // A hole wider than the standard allows.
    let built = thread_built(&with_thread(p(), |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.6);
        }
    }));
    assert!(
        built.warnings.contains(&"The hole is 3.6 mm wide, and M4×0.7 wants 3.24 to 3.42 mm: the thread comes out about half as deep as it should.".to_string()),
        "{:?}",
        built.warnings
    );
    // In wood.
    let mut wood = p();
    wood.base.material = Material::HARDWOOD;
    wood.tools[2].cutting[0].material = Material::HARDWOOD;
    let built = thread_built(&wood);
    assert!(built.warnings.contains(&"A thread this fine in hardwood is weak across the grain. Makera gives no feed for it.".to_string()), "{:?}", built.warnings);
    // Longer than is of use.
    let mut long = p();
    long.base.thickness = 20.0;
    long.tools[2].flute_length = Some(20.0);
    let built = thread_built(&with_thread(long, |t| {
        if let Task::Thread { depth, .. } = t {
            *depth = Some(14.0);
        }
    }));
    assert!(built.warnings.contains(&"The thread is 14 mm long, more than 3 times its width: the far end adds little and the tool bends.".to_string()), "{:?}", built.warnings);
    // A circle drawn another width than the hole and the thread.
    let mut wide = p();
    wide.design.as_mut().unwrap().regions.push(drawn_circle(11, [40.0, 15.0], 5.0));
    wide.steps[0].region_ids = vec![10, 11];
    let built = thread_built(&wide);
    assert!(built.warnings.contains(&"1 shape is drawn 5 mm wide, and M4×0.7 is drilled 3.3 mm: the thread is cut at its centre.".to_string()), "{:?}", built.warnings);
    // One drawn as wide as the thread is as meant.
    let mut outer = p();
    outer.design.as_mut().unwrap().regions.push(drawn_circle(11, [40.0, 15.0], 4.0));
    outer.steps[0].region_ids = vec![10, 11];
    assert_eq!(thread_built(&outer).warnings, ["Whether the holes are there could not be checked: the steps before this one are not built."]);
    // "Looser by" moves the last pass out by half of itself.
    let loose = thread_built(&with_thread(p(), |t| {
        if let Task::Thread { looser, .. } = t {
            *looser = 0.1;
        }
    }));
    assert!((helices(&loose)[0].0 - 0.475).abs() < 1e-9, "{:?}", helices(&loose));
}

// The holes of a thread, from the stock.

/// The stock of the test board, 60 by 40 mm on cells of 0.1 mm, with a
/// hole `width` wide and `depth` deep at each of `at`: 8 mm or more is
/// right through.
fn stock_with_holes(at: &[[f64; 2]], width: f64, depth: f64) -> HeightMap {
    let mut map = HeightMap::new(60.0, 40.0, 0.1);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            if at.iter().any(|c| (x - c[0]).hypot(y - c[1]) <= width / 2.0) {
                map.z[iy * map.nx + ix] = -depth as f32;
            }
        }
    }
    map
}

fn on_stock(p: &Project, map: &HeightMap) -> Result<Built, Vec<String>> {
    build_given(p, "j", Part::Pocket, None, Some(map), &Parts::none())
}

pub(super) fn tick(p: Project) -> Project {
    with_thread(p, |t| {
        if let Task::Thread { holes_there, .. } = t {
            *holes_there = true;
        }
    })
}

const NOT_CHECKED: &str = "Whether the holes are there could not be checked: the steps before this one are not built.";
const MAKE_SURE: &str = "Make sure each hole is there, 3.3 mm wide and at least 5.2 mm deep: the app did not check.";

/// A hole that is there, as wide as the cutter and 0.2 mm deeper than
/// the tool's end, is threaded; one missing, too narrow or too shallow
/// is refused, saying where it is and what to drill. With the tick "The
/// holes are already there" the stock is not asked, and the file says
/// what it counts on.
#[test]
fn a_thread_finds_its_hole_in_the_stock_or_says_what_is_wrong() {
    let p = thread_project(Some(5.0), Hand::Right);
    let at = [HOLE];
    // There, as deep as needed.
    let built = on_stock(&p, &stock_with_holes(&at, 3.3, 5.2)).unwrap();
    assert_eq!(built.warnings, Vec::<String>::new());
    assert!(!built.notes.iter().any(|n| n.starts_with("Make sure")));
    // The 0.2 mm short of the floor is asked for.
    let said = on_stock(&p, &stock_with_holes(&at, 3.3, 5.1)).unwrap_err();
    assert_eq!(said, ["The hole at X 20, Y 15 is 5.1 mm deep, and the thread needs 5.2 mm."]);
    let cases = [
        (
            stock_with_holes(&[], 3.3, 5.2),
            "There is no hole at X 20, Y 15: the stock stands 5 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5.2 mm deep.",
        ),
        (stock_with_holes(&at, 3.3, 4.1), "The hole at X 20, Y 15 is 4.1 mm deep, and the thread needs 5.2 mm."),
        (
            stock_with_holes(&at, 2.9, 6.0),
            "The hole at X 20, Y 15 is about 2.8 mm wide in the stock, and the tool is 3.15 mm.",
        ),
    ];
    for (map, sentence) in &cases {
        assert_eq!(on_stock(&p, map).unwrap_err(), [sentence.to_string()]);
        // With the tick on, a file, and the note.
        let built = on_stock(&tick(p.clone()), map).unwrap();
        assert!(built.notes.contains(&MAKE_SURE.to_string()), "{:?}", built.notes);
        assert!(built.notes.iter().any(|n| n.starts_with("The holes are taken as there")));
        assert_eq!(built.warnings, Vec::<String>::new());
        assert!(!built.before.iter().any(|b| b.starts_with("Run this after")));
    }
    // Not known: a warning and a file; with the tick, the note and no
    // warning.
    let alone = thread_built(&p);
    assert_eq!(alone.warnings, [NOT_CHECKED]);
    let ticked = thread_built(&tick(p.clone()));
    assert_eq!(ticked.warnings, Vec::<String>::new());
    assert!(ticked.notes.contains(&MAKE_SURE.to_string()));
    // What is typed is still checked with the tick on.
    let narrow = tick(with_thread(p.clone(), |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(3.0);
        }
    }));
    assert!(thread_refused(&narrow).contains("it does not go in"));
    // A hole that starts lower is asked from there: the material above it
    // gone over a wider disc counts as no hole above the start.
    let started = with_thread(p.clone(), |t| {
        if let Task::Thread { start_depth, depth, .. } = t {
            *start_depth = 2.0;
            *depth = Some(3.0);
        }
    });
    let mut map = stock_with_holes(&at, 6.0, 2.0);
    assert_eq!(
        on_stock(&started, &map).unwrap_err(),
        ["There is no hole at X 20, Y 15: the stock stands 3 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5.2 mm deep."]
    );
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            if (x - HOLE[0]).hypot(y - HOLE[1]) <= 1.65 {
                map.z[iy * map.nx + ix] = -5.2;
            }
        }
    }
    assert!(on_stock(&started, &map).is_ok());
}

#[test]
fn a_thread_right_through_needs_its_holes_right_through() {
    let p = thread_project(None, Hand::Left);
    let at = [HOLE];
    assert!(on_stock(&p, &stock_with_holes(&at, 3.3, 8.0)).is_ok());
    assert_eq!(
        on_stock(&p, &stock_with_holes(&at, 3.3, 7.5)).unwrap_err(),
        ["The hole at X 20, Y 15 is 7.5 mm deep, and the thread needs it right through."]
    );
    assert_eq!(
        on_stock(&p, &stock_with_holes(&[], 3.3, 8.0)).unwrap_err(),
        ["There is no hole at X 20, Y 15: the stock stands 8 mm high where the tool goes down. Drill it first, 3.3 mm wide, right through."]
    );
    let built = on_stock(&tick(p), &stock_with_holes(&[], 3.3, 8.0)).unwrap();
    assert!(built
        .notes
        .contains(&"Make sure each hole is there, 3.3 mm wide and right through: the app did not check.".to_string()));
    // A blind thread whose hole would end past the bottom wants it
    // right through.
    let deep = with_thread(thread_project(Some(7.9), Hand::Right), |_| {});
    assert_eq!(
        on_stock(&deep, &stock_with_holes(&[HOLE], 3.3, 7.9)).unwrap_err(),
        ["The hole at X 20, Y 15 is 7.9 mm deep, and the thread needs it right through."]
    );
}

#[test]
fn a_thread_says_the_first_three_holes_that_are_not_ready_and_how_many_more() {
    let mut p = thread_project(Some(5.0), Hand::Right);
    let design = p.design.as_mut().unwrap();
    for k in 0..4 {
        design.regions.push(drawn_circle(20 + k, [8.0 + 8.0 * k as f64, 30.0], 3.3));
    }
    p.steps[0].region_ids = vec![10, 20, 21, 22, 23];
    // The hole at X 20 Y 15 is there; the others are not.
    let said = on_stock(&p, &stock_with_holes(&[HOLE], 3.3, 5.2)).unwrap_err();
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(said[..3].iter().all(|s| s.starts_with("There is no hole at X ")), "{said:?}");
    assert_eq!(said[3], "1 more hole is not ready for the thread either.");
    assert!(!said.iter().any(|s| s.contains("X 20, Y 15")));
}

/// A drill as wide as the M4 thread's hole, with a row for hardwood.
fn m4_drill() -> Tool {
    Tool {
        diameter: 3.3,
        name: "Ø3.3 Drill".into(),
        ..twist_drill()
    }
}

/// The thread project in hardwood, with `before` above the thread step
/// and the tools they take, and the thread mill given a row for
/// hardwood.
fn listed_thread(before: Vec<(Step, Option<Tool>)>, holes_there: bool) -> Project {
    let mut p = thread_project(Some(5.0), Hand::Right);
    p.base.material = Material::HARDWOOD;
    let m4 = p.tools.iter_mut().find(|t| t.id == "t-m4").unwrap();
    m4.cutting[0].material = Material::HARDWOOD;
    p.steps[0].name = "Thread".into();
    if let Task::Thread { holes_there: there, .. } = &mut p.steps[0].task {
        *there = holes_there;
    }
    let thread = p.steps.remove(0);
    for (step, tool) in before {
        p.tools.extend(tool);
        p.steps.push(step);
    }
    p.steps.push(thread);
    p
}

fn step_of(id: &str, name: &str, regions: Vec<u32>, task: Task) -> Step {
    let mut step = op_project(task).steps.remove(0);
    step.id = id.into();
    step.name = name.into();
    step.region_ids = regions;
    step
}

fn drilling_at_the_hole() -> Step {
    step_of(
        "d",
        "Drill",
        vec![10],
        Task::Drill {
            depth: Some(5.2),
            depth_of: DrillDepth::FullWidth,
            start_depth: 0.0,
            pause: 0,
            tool_id: Some("t-drill".into()),
        },
    )
}

/// A pocket over a circle drawn `width` wide at the hole, `depth` deep,
/// with a 1 mm end mill.
fn pocket_at_the_hole(id: &str, name: &str, region: u32, depth: f64) -> Step {
    step_of(
        id,
        name,
        vec![region],
        Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth,
            clearing_tool_ids: vec!["t-small".into()],
            rest: false,
        },
    )
}

fn small_end_mill() -> Tool {
    Tool {
        id: "t-small".into(),
        flute_length: Some(8.0),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 300.0, 60.0, 0.4, 0.3)],
        ..Tool::new("Ø1 End mill", ToolKind::FlatEnd, 1.0)
    }
}

fn went<'a>(timeline: &'a crate::timeline::Timeline, id: &str) -> &'a crate::timeline::StepRun {
    timeline.steps.iter().find(|s| s.step_id == id).unwrap()
}

fn part_of<'a>(run: &'a crate::timeline::StepRun) -> &'a Result<Built, Vec<String>> {
    run.part.as_deref().unwrap()
}

/// A drilling then a thread: the list builds clean, the thread's file
/// names the drilling in "Run this after", and the stock after it is
/// bored to the thread's outer width over its length.
#[test]
fn a_thread_after_a_drilling_in_the_list_finds_its_hole() {
    let p = listed_thread(vec![(drilling_at_the_hole(), Some(m4_drill()))], false);
    assert!(stands_on_the_stock(&p, &p.steps[1]));
    let timeline = crate::timeline::timeline(&p).unwrap();
    let thread = went(&timeline, "j");
    let built = part_of(thread).as_ref().unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(thread.errors, Vec::<String>::new());
    assert_eq!(thread.problems, Vec::<crate::sim::SimProblem>::new());
    assert!(
        built.before.contains(&"Run this after \"Drill\" is done: it takes away material this file counts on being gone.".to_string()),
        "{:?}",
        built.before
    );
    assert!(!built.warnings.iter().any(|w| w == NOT_CHECKED));
    // As the page asks for the step's own file.
    let mut cache = crate::timeline::Cache::default();
    let listed = crate::timeline::listed_part(&p, "j", &mut cache).unwrap().unwrap();
    assert_eq!(listed.gcode, built.gcode);
    // Without the drilling: no hole, refused in the list.
    let alone = listed_thread(vec![], false);
    let timeline = crate::timeline::timeline(&alone).unwrap();
    assert_eq!(
        went(&timeline, "j").errors,
        ["There is no hole at X 20, Y 15: the stock stands 5 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5.2 mm deep."]
    );
    // The drilling suppressed is no hole either.
    let mut off = p.clone();
    off.steps[0].suppressed = true;
    let timeline = crate::timeline::timeline(&off).unwrap();
    assert!(went(&timeline, "j").errors[0].starts_with("There is no hole at X 20, Y 15"));
}

/// With the tick on and no hole in the stock, the list still builds: the
/// thread is a file with the note, and the stock after it is bored out
/// as though the hole had been there.
#[test]
fn a_thread_ticked_as_there_builds_in_the_list_without_a_hole() {
    let p = listed_thread(vec![], true);
    assert!(!stands_on_the_stock(&p, &p.steps[0]));
    let timeline = crate::timeline::timeline(&p).unwrap();
    let thread = went(&timeline, "j");
    let built = part_of(thread).as_ref().unwrap();
    assert_eq!(thread.errors, Vec::<String>::new());
    assert!(built.notes.contains(&MAKE_SURE.to_string()));
    assert!(!built.before.iter().any(|b| b.starts_with("Run this after")));
    // The tool is shown going down where there is no hole.
    assert!(!thread.segments.is_empty());
    assert_eq!(thread.problems, Vec::<crate::sim::SimProblem>::new());
    assert_eq!(thread.warnings, Vec::<String>::new());
}

/// The stock after a thread is bored to its outer width: a later pocket
/// as wide inside it finds nothing there to cut, where after the
/// drilling alone it cuts the ring between the drill and the thread.
#[test]
fn a_later_pocket_counts_the_threads_ring_as_gone() {
    let list = |thread_on: bool| {
        let mut p = listed_thread(vec![(drilling_at_the_hole(), Some(m4_drill()))], false);
        p.tools.push(small_end_mill());
        p.design.as_mut().unwrap().regions.push(drawn_circle(30, HOLE, 3.9));
        p.steps.push(pocket_at_the_hole("q", "Pocket", 30, 4.5));
        p.steps[1].suppressed = !thread_on;
        let timeline = crate::timeline::timeline(&p).unwrap();
        let pocket = went(&timeline, "q");
        assert_eq!(pocket.errors, Vec::<String>::new());
        (pocket.feed_minutes.unwrap(), pocket.air_minutes.unwrap())
    };
    let (feed, air) = list(true);
    assert!(air > 0.97 * feed, "{air} of {feed}");
    let (feed, air) = list(false);
    assert!(air < 0.9 * feed, "{air} of {feed}");
}

/// A hole made by a pocket, or bored round a helix by one, is found as
/// a drilled one is, and the pocket named.
#[test]
fn a_thread_finds_a_hole_a_pocket_made() {
    for helix in [false, true] {
        let mut p = listed_thread(vec![(pocket_at_the_hole("q", "Bore", 31, 5.2), Some(small_end_mill()))], false);
        p.design.as_mut().unwrap().regions.push(drawn_circle(31, HOLE, 3.4));
        p.setup.helix = helix;
        let timeline = crate::timeline::timeline(&p).unwrap();
        let thread = went(&timeline, "j");
        assert_eq!(thread.errors, Vec::<String>::new(), "helix {helix}");
        let built = part_of(thread).as_ref().unwrap();
        assert!(
            built.before.contains(&"Run this after \"Bore\" is done: it takes away material this file counts on being gone.".to_string()),
            "{:?}",
            built.before
        );
        if helix {
            let bore = part_of(went(&timeline, "q")).as_ref().unwrap();
            assert!(bore.gcode.contains("G2 ") || bore.gcode.contains("G3 "), "no helix in the bore");
        }
    }
}

// A thread tied to a part's holes.

/// The thread mill for M4×0.7 with a row for hardwood.
fn m4_in_hardwood() -> Tool {
    let mut tool = m4_thread_mill();
    tool.cutting[0].material = Material::HARDWOOD;
    tool
}

/// A thread step for M4×0.7 tied to the model, of these shapes: its own
/// numbers, which it does not use, would thread 1 mm from the surface in
/// a hole 9 mm wide.
pub(super) fn tied_thread(id: &str, shapes: Vec<u32>, holes_there: bool) -> Step {
    tied_step(
        id,
        shapes,
        Task::Thread {
            diameter: 4.0,
            pitch: 0.7,
            hand: Hand::Right,
            depth: Some(1.0),
            start_depth: 0.0,
            hole: Some(9.0),
            holes_there,
            passes: Some(1),
            spring: false,
            looser: 0.0,
            tool_id: Some("t-m4".into()),
        },
    )
}

/// `with_holes_and_edges`, with three holes 3.3 mm wide from the first
/// part's top, 2 mm below the surface: one with a flat floor 1 mm above
/// the stock's bottom (40, at 25, 10), one right through (41, at 35,
/// 18), and one ending in a point of 118 degrees, its full width down to
/// 3 mm above the bottom (42, at 40, 10); and the M4 thread mill and the
/// 3.3 mm drill.
pub(super) fn with_thread_holes(steps: Vec<Step>) -> Project {
    let mut p = with_holes_and_edges(vec![]);
    flat_hole(&mut p, 40, [25.0, 10.0], 3.3, 6.0, 1.0);
    through_hole(&mut p, 41, [35.0, 18.0], 3.3, 6.0);
    another_shape(&mut p, 11, 42, circle_ring([40.0, 10.0], 3.3), |f| {
        f.top = Some(6.0);
        f.floor = 3.0;
        f.hole = Some(crate::project::HoleShape {
            diameter: 3.3,
            end: crate::project::HoleEnd::Point,
            angle: Some(118.0),
            tip: Some(3.0 - 1.65 / 59f64.to_radians().tan()),
        });
    });
    p.tools.push(m4_in_hardwood());
    p.tools.push(Tool { id: "t-drill33".into(), ..m4_drill() });
    p.steps = steps;
    p.validate().unwrap();
    p
}

/// How deep the thread mill goes in the hole at `at`, and how high it
/// comes there while it cuts, mm below the surface.
fn thread_span(built: &Built, at: [f64; 2]) -> (f64, f64) {
    let (mut low, mut high) = (f64::MIN, f64::MAX);
    for m in &built.program.moves {
        if let Move::Arc { to, center, .. } = m {
            if distance(*center, at) < 1e-6 {
                low = low.max(-to[2]);
                high = high.min(-to[2]);
            }
        }
    }
    (low, high)
}

/// A thread tied to the part takes each hole's place, length and width
/// from the part: a flat-bottomed hole threaded to 0.2 mm short of its
/// floor, one right through past the stock's bottom by the pitch, one
/// ending in a point to 0.2 mm short of where its full width ends, each
/// from where its material begins. The numbers typed into the task are
/// not used. If this fails, a thread tied to the part goes to the
/// typed depth, into a hole's point, or short of a hole right through.
#[test]
fn a_thread_tied_to_the_part_takes_its_lengths_from_each_hole() {
    let p = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], false)]);
    let built = build(&p, "t", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
    let through = p.steps[0].setup.as_ref().unwrap_or(&p.setup).through_cut;
    // The tool's end goes down the middle to the bottom; the helix comes
    // up to the start, 2 mm below the surface, or above by less than a
    // pitch.
    let lowest = |at: [f64; 2]| -cut_over(&built, at, 0.01).0;
    assert!((lowest([25.0, 10.0]) - 6.8).abs() < 1e-6, "{}", lowest([25.0, 10.0]));
    assert!((lowest([35.0, 18.0]) - (8.0 + through + 0.7)).abs() < 1e-3, "{}", lowest([35.0, 18.0]));
    assert!((lowest([40.0, 10.0]) - 4.8).abs() < 1e-6, "{}", lowest([40.0, 10.0]));
    for at in [[25.0, 10.0], [35.0, 18.0], [40.0, 10.0]] {
        let (low, high) = thread_span(&built, at);
        assert!(high <= 2.0 + 1e-6 && high > 2.0 - 0.7, "{at:?}: {high}");
        assert!(low <= lowest(at) + 1e-6, "{at:?}: {low}");
    }
    // Not known, the holes are not checked, and the spoilboard is for
    // the hole right through.
    assert!(built.warnings.contains(&NOT_CHECKED.to_string()), "{:?}", built.warnings);
    assert!(built.before.iter().any(|b| b.starts_with("Put a spoilboard under the stock")), "{:?}", built.before);
    assert!(built.before.iter().any(|b| b.contains("2 mm")), "the material above the holes: {:?}", built.before);
    // A depth typed for a hole is where its full width ends: right
    // through when typed past the stock.
    let mut typed = p.clone();
    let tie = typed.steps[0].from_model.as_mut().unwrap();
    tie.depths.insert(40, 5.0);
    tie.depths.insert(42, 9.0);
    let built = build(&typed, "t", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
    let lowest = |at: [f64; 2]| -cut_over(&built, at, 0.01).0;
    assert!((lowest([25.0, 10.0]) - 4.8).abs() < 1e-6, "{}", lowest([25.0, 10.0]));
    assert!((lowest([40.0, 10.0]) - (8.0 + through + 0.7)).abs() < 1e-3, "{}", lowest([40.0, 10.0]));
}

/// Each hole is looked for in the stock as wide and as deep as the part
/// has it; with the tick on, the note says what is counted on. A hole
/// the part has too narrow for the thread mill is refused, naming it.
/// If this fails, a tied thread asks the stock for the typed hole, or
/// threads a hole its tool does not go into.
#[test]
fn a_thread_tied_to_the_part_asks_the_stock_for_the_parts_holes() {
    let p = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], false)]);
    let (width, height) = p.design.as_ref().unwrap().placed_size();
    let map = HeightMap::new(width, height, 0.1);
    assert_eq!(
        build_given(&p, "t", Part::Pocket, None, Some(&map), &Parts::none()).unwrap_err(),
        [
            "There is no hole at X 25, Y 10: the stock stands 6.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 7 mm deep.",
            "There is no hole at X 35, Y 18: the stock stands 8 mm high where the tool goes down. Drill it first, 3.3 mm wide, right through.",
            "There is no hole at X 40, Y 10: the stock stands 4.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5 mm deep.",
        ]
    );
    let ticked = with_thread_holes(vec![tied_thread("t", vec![40, 41, 42], true)]);
    let built = build_given(&ticked, "t", Part::Pocket, None, Some(&map), &Parts::none()).unwrap();
    assert!(
        built
            .notes
            .contains(&"Make sure each hole is there, as wide and as deep as the part has it: the app did not check.".to_string()),
        "{:?}",
        built.notes
    );
    // One hole alone: its own numbers.
    let one = with_thread_holes(vec![tied_thread("t", vec![40], true)]);
    let built = build(&one, "t", Part::Pocket).unwrap();
    assert!(
        built.notes.contains(&"Make sure each hole is there, 3.3 mm wide and at least 7 mm deep: the app did not check.".to_string()),
        "{:?}",
        built.notes
    );
    // A hole of the part 3 mm wide: the 3.15 mm thread mill does not go
    // in, and the shape is named.
    let mut narrow = with_thread_holes(vec![]);
    flat_hole(&mut narrow, 43, [30.0, 20.0], 3.0, 6.0, 2.0);
    narrow.steps = vec![tied_thread("t", vec![40, 43], true)];
    assert_eq!(
        build(&narrow, "t", Part::Pocket).unwrap_err(),
        ["Shape 43 is a hole 3 mm wide, and \"M4×0.7 Thread Mill 12 reach\" is 3.15 mm across its teeth: it does not go in."]
    );
    // A hole 0.1 mm deep has no room for a thread 0.2 mm short of its
    // floor.
    let mut shallow = with_thread_holes(vec![]);
    flat_hole(&mut shallow, 44, [30.0, 20.0], 3.3, 6.0, 5.9);
    shallow.steps = vec![tied_thread("t", vec![44], true)];
    assert_eq!(
        build(&shallow, "t", Part::Pocket).unwrap_err(),
        ["Shape 44 is too shallow to thread: it starts 2 mm deep, and the thread would end 1.9 mm deep."]
    );
    // A shape that is no round hole is not threaded.
    let area = with_thread_holes(vec![tied_thread("t", vec![11], true)]);
    assert_eq!(
        build(&area, "t", Part::Pocket).unwrap_err(),
        ["Shape 11 is an area with no round hole, which a thread with depths from the part does not cut."]
    );
}

/// A tied drilling then a tied thread of the same holes: the list builds
/// clean, the thread naming the drilling in "Run this after". Where the
/// drilling could not be made, the thread says so beside "no hole", as
/// a pocket that clears only what is left says what it was worked out
/// without. If this fails, the owner is told only that there is no hole
/// when the drilling above is what failed.
#[test]
fn a_tied_thread_after_a_tied_drilling_in_the_list_and_without_it() {
    let drilling = |tool: &str| Step {
        name: "Drill".into(),
        ..tied_drilling("d", vec![41, 42], tool)
    };
    let p = with_thread_holes(vec![drilling("t-drill33"), tied_thread("t", vec![41, 42], false)]);
    assert!(stands_on_the_stock(&p, &p.steps[1]));
    let timeline = crate::timeline::timeline(&p).unwrap();
    assert_eq!(went(&timeline, "d").errors, Vec::<String>::new());
    let thread = went(&timeline, "t");
    assert_eq!(thread.errors, Vec::<String>::new());
    let built = part_of(thread).as_ref().unwrap();
    assert!(
        built.before.contains(&"Run this after \"Drill\" is done: it takes away material this file counts on being gone.".to_string()),
        "{:?}",
        built.before
    );
    assert!(!built.warnings.iter().any(|w| w == NOT_CHECKED));
    assert_eq!(thread.problems, Vec::<crate::sim::SimProblem>::new());
    // The drilling with no such tool: it fails, and the thread says so.
    let failed = with_thread_holes(vec![drilling("t-none"), tied_thread("t", vec![41, 42], false)]);
    let timeline = crate::timeline::timeline(&failed).unwrap();
    assert!(!went(&timeline, "d").errors.is_empty());
    assert_eq!(
        went(&timeline, "t").errors,
        [
            "There is no hole at X 35, Y 18: the stock stands 8 mm high where the tool goes down. Drill it first, 3.3 mm wide, right through.",
            "There is no hole at X 40, Y 10: the stock stands 4.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5 mm deep.",
            "\"Drill\" further up the list could not be made, so the holes are looked for without it.",
        ]
    );
    // Suppressed, it is no failure: "no hole" alone.
    let mut off = p.clone();
    off.steps[0].suppressed = true;
    let timeline = crate::timeline::timeline(&off).unwrap();
    let errors = &went(&timeline, "t").errors;
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors.iter().all(|e| e.starts_with("There is no hole")), "{errors:?}");
}

// Mends after the review of the thread's core half.

/// The thread project with its thread mill changed.
fn with_mill(p: Project, change: impl FnOnce(&mut Tool)) -> Project {
    let mut p = p;
    change(p.tools.iter_mut().find(|t| t.id == "t-m4").unwrap());
    p
}

/// The thread project as an M8×1.25 thread in a hole `hole` wide, with
/// a thread mill 2 mm across its teeth, in `passes` passes.
pub(super) fn m8_with_a_small_mill(hole: f64, passes: u32) -> Project {
    let p = with_thread(thread_project(Some(5.0), Hand::Right), |t| {
        if let Task::Thread { diameter, pitch, hole: h, passes: n, .. } = t {
            (*diameter, *pitch, *h, *n) = (8.0, 1.25, Some(hole), Some(passes));
        }
    });
    with_mill(p, |m| {
        m.diameter = 2.0;
        m.thread_diameter = None;
        m.shank_diameter = 3.175;
    })
}

/// A hole much narrower than the thread's bore: a pass that would cut
/// more than half the tool's width into the wall is refused, saying to
/// drill wider or take more passes; one narrower than the smallest bore
/// whose passes the tool can take is warned of, with what the first
/// pass cuts. If this fails, a 2 mm cutter is sent 1.8 mm into the wall
/// of a 3 mm hole for an M8 thread with nothing said.
#[test]
fn a_hole_much_narrower_than_the_threads_bore_is_refused_or_warned_of() {
    assert_eq!(
        thread_refused(&m8_with_a_small_mill(3.0, 2)),
        "The first pass would cut 1.77 mm into the wall of the hole, more than half the width of \"M4×0.7 Thread Mill 12 reach\", 1 mm. Drill the hole wider or take more passes."
    );
    // In enough passes it is cut, and the narrow hole is said.
    let built = thread_built(&m8_with_a_small_mill(3.0, 8));
    assert!(
        built.warnings.contains(&"The hole is 3 mm wide, under the 6.65 mm M8×1.25 wants at the least: the first pass cuts 0.88 mm into the wall.".to_string()),
        "{:?}",
        built.warnings
    );
    // The usual drill: nothing said of it.
    let built = thread_built(&m8_with_a_small_mill(6.8, 2));
    assert!(!built.warnings.iter().any(|w| w.contains("wants at the least")), "{:?}", built.warnings);
}

/// A tip angle given as 0 is none given: the tool is taken as of the
/// profile's 60. Any other angle is refused. A flat of 0 on the teeth
/// is a sharp tooth, run out by its whole reach.
#[test]
fn a_tip_angle_of_0_is_none_and_a_tip_flat_of_0_is_a_sharp_tooth() {
    let p = tick(thread_project(Some(5.0), Hand::Right));
    thread_built(&with_mill(p.clone(), |m| m.tip_angle = Some(0.0)));
    thread_built(&with_mill(p.clone(), |m| m.tip_angle = None));
    assert_eq!(
        thread_refused(&with_mill(p.clone(), |m| m.tip_angle = Some(55.0))),
        "The teeth of \"M4×0.7 Thread Mill 12 reach\" are 55°, and a thread here has a 60° profile."
    );
    let sharp = thread_built(&with_mill(p.clone(), |m| m.tip_flat = Some(0.0)));
    let blunt = thread_built(&p);
    let last = |b: &Built| helices(b).last().unwrap().0;
    // Out by 0.866 × P / 8 less what was taken back for the size.
    assert!(last(&sharp) > last(&blunt) + 0.01, "{} {}", last(&sharp), last(&blunt));
    assert!(sharp.notes.iter().any(|n| n.starts_with("Taken back for the cutter's size: 0.")), "{:?}", sharp.notes);
}

/// "an M4 thread", as the plan says it; and where "Looser by" is what
/// leaves the tool no circle, that is what is said.
#[test]
fn a_thread_is_said_as_the_plan_says_it_and_a_fit_too_tight_is_said_so() {
    let p = with_thread(tick(thread_project(Some(5.0), Hand::Right)), |t| {
        if let Task::Thread { hole, .. } = t {
            *hole = Some(4.0);
        }
    });
    assert_eq!(thread_refused(&p), "The hole is 4 mm wide: nothing is left for an M4 thread.");
    // A tool of 3.9 mm runs on a circle of 0.05 mm, and 0.2 tighter on
    // none.
    let tight = with_mill(
        with_thread(tick(thread_project(Some(5.0), Hand::Right)), |t| {
            if let Task::Thread { hole, looser, .. } = t {
                (*hole, *looser) = (Some(3.95), -0.2);
            }
        }),
        |m| m.diameter = 3.9,
    );
    assert_eq!(
        thread_refused(&tight),
        "Looser by -0.2 mm leaves \"M4×0.7 Thread Mill 12 reach\" no room to go round inside an M4 thread: make the fit less tight."
    );
    let as_drawn = with_thread(tight, |t| {
        if let Task::Thread { looser, .. } = t {
            *looser = 0.0;
        }
    });
    assert!(build(&as_drawn, "j", Part::Pocket).is_ok());
    // A fine thread keeps its pitch in its name.
    let fine = with_mill(
        with_thread(tick(thread_project(Some(5.0), Hand::Right)), |t| {
            if let Task::Thread { diameter, pitch, hole, .. } = t {
                (*diameter, *pitch, *hole) = (8.0, 1.0, Some(8.0));
            }
        }),
        |m| m.diameter = 6.0,
    );
    assert_eq!(thread_refused(&fine), "The hole is 8 mm wide: nothing is left for an M8×1 thread.");
}

/// A neck given that would rub the threaded wall on the last pass is
/// refused; one that clears it, and none given, are not.
#[test]
fn a_neck_that_would_rub_the_wall_is_refused() {
    let p = tick(thread_project(Some(5.0), Hand::Right));
    thread_built(&with_mill(p.clone(), |m| m.neck_diameter = Some(2.4)));
    thread_built(&with_mill(p.clone(), |m| m.neck_diameter = None));
    assert_eq!(
        thread_refused(&with_mill(p.clone(), |m| m.neck_diameter = Some(2.6))),
        "The neck of \"M4×0.7 Thread Mill 12 reach\" is 2.6 mm wide: on the last pass it would rub the wall of the 3.3 mm hole above its teeth. Choose a thread mill with a slimmer neck."
    );
    // A thread no longer than the teeth are tall keeps the neck out.
    let short = with_thread(p, |t| {
        if let Task::Thread { depth, .. } = t {
            *depth = Some(0.6);
        }
    });
    thread_built(&with_mill(short, |m| m.neck_diameter = Some(2.6)));
}

/// A pass whose centre would be fed under 1 mm/min is refused, never
/// written as F0.
#[test]
fn a_feed_too_slow_to_write_is_refused() {
    let p = with_mill(tick(thread_project(Some(5.0), Hand::Right)), |m| m.cutting[0].feed = 0.5);
    assert_eq!(
        thread_refused(&p),
        "On its circle of 0.425 mm, \"M4×0.7 Thread Mill 12 reach\" would be fed only 0.5 mm/min at its centre to keep its teeth at 2 mm/min: choose a narrower thread mill, or give its row a faster feed."
    );
}

/// A left-hand thread starting below the surface, in two passes and the
/// last again: each pass goes down from the top of its helix to the
/// bottom, out of the hole up the middle after it, and the passes widen.
#[test]
fn a_left_hand_thread_from_below_the_surface_in_passes() {
    let p = with_thread(tick(thread_project(Some(3.0), Hand::Left)), |t| {
        if let Task::Thread { start_depth, passes, spring, .. } = t {
            (*start_depth, *passes, *spring) = (2.0, Some(2), true);
        }
    });
    let built = thread_built(&p);
    let radii: Vec<f64> = helices(&built).iter().map(|h| h.0).collect();
    assert_eq!(radii.len(), 3, "{radii:?}");
    assert!(radii[0] < radii[1] && (radii[1] - radii[2]).abs() < 1e-9, "{radii:?}");
    let clearance = p.steps[0].setup.as_ref().unwrap_or(&p.setup).plunge_clearance;
    let mut arcs_since = 0;
    let mut lowest = f64::MAX;
    let mut highest = f64::MIN;
    for m in &built.program.moves {
        match m {
            Move::Arc { to, .. } => {
                arcs_since += 1;
                lowest = lowest.min(to[2]);
                highest = highest.max(to[2]);
            }
            Move::Rapid { to } if arcs_since > 0 => {
                // Up the middle, to above where the holes start.
                assert!((to[2] - (-2.0 + clearance)).abs() < 1e-6 || to[2] >= -2.0 + clearance, "{to:?}");
                arcs_since = 0;
            }
            _ => {}
        }
    }
    assert!((lowest + 5.0).abs() < 1e-6, "{lowest}");
    assert!(highest <= -2.0 + 0.7 && highest >= -2.0 - 1e-6, "{highest}");
}

/// Two drawn holes: the nearer to the origin first, the tool out of the
/// first before it goes to the second, and never sideways at full speed
/// below the surface.
#[test]
fn two_drawn_holes_are_threaded_one_after_the_other_out_of_the_material() {
    let mut p = tick(thread_project(Some(5.0), Hand::Right));
    p.design.as_mut().unwrap().regions.push(drawn_circle(11, [8.0, 6.0], 3.3));
    p.steps[0].region_ids = vec![10, 11];
    let built = thread_built(&p);
    let mut at = [0.0, 0.0, crate::gcode::TOOL_CHANGE_Z];
    let mut order: Vec<[f64; 2]> = Vec::new();
    for m in &built.program.moves {
        match m {
            Move::RapidXy { to } => at = [to[0], to[1], at[2]],
            Move::Rapid { to } => {
                let sideways = (to[0] - at[0]).hypot(to[1] - at[1]) > 1e-9;
                assert!(!sideways || (at[2] > 0.0 && to[2] > 0.0), "a rapid sideways in the material, {at:?} to {to:?}");
                at = *to;
            }
            Move::Feed { to, .. } => at = *to,
            Move::Arc { to, center, .. } => {
                if order.last().is_none_or(|c| distance(*c, *center) > 1.0) {
                    order.push(*center);
                }
                at = *to;
            }
            _ => {}
        }
    }
    // Each centre a lead in's half circle away from the hole's: the
    // nearer hole's arcs first.
    assert!(distance(order[0], [8.0, 6.0]) < 1.0, "{order:?}");
    assert!(distance(*order.last().unwrap(), HOLE) < 1.0, "{order:?}");
    assert!(order.iter().all(|c| distance(*c, [8.0, 6.0]) < 1.0 || distance(*c, HOLE) < 1.0));
    let switches = order.windows(2).filter(|w| distance(w[0], w[1]) > 5.0).count();
    assert_eq!(switches, 1, "{order:?}");
}

/// A hole at an odd place, a fine pitch and the work origin in the
/// stock's middle: the file passes the firmware's rules and reads back
/// with the thread round the hole where it was drawn.
#[test]
fn an_odd_hole_with_a_fine_pitch_reads_back_from_another_origin() {
    let at = [12.3457, 7.8913];
    let mut p = tick(with_thread(thread_project(Some(4.0), Hand::Right), |t| {
        if let Task::Thread { diameter, pitch, .. } = t {
            (*diameter, *pitch) = (2.5, 0.45);
        }
    }));
    p.design.as_mut().unwrap().regions.retain(|r| r.id != 10);
    p.design.as_mut().unwrap().regions.push(drawn_circle(10, at, 2.05));
    p.base.origin = crate::project::WorkOrigin {
        x: crate::project::OriginX::Middle,
        y: crate::project::OriginY::Middle,
        ..Default::default()
    };
    let p = with_mill(p, |m| {
        m.diameter = 1.6;
        m.thread_diameter = Some(2.5);
        m.shank_diameter = 3.175;
    });
    let built = thread_built(&p);
    assert_eq!(crate::post::carvera::lint(&built.gcode), Vec::<String>::new());
    let (w, h) = p.design.as_ref().unwrap().placed_size();
    let read = crate::gcode::interpret_at(&built.gcode, [w / 2.0, h / 2.0, 0.0]).unwrap();
    let cut: Vec<&crate::gcode::Segment> = read.segments.iter().filter(|s| !s.rapid && s.to[2] < 0.0).collect();
    assert!(!cut.is_empty());
    let far = cut.iter().map(|s| distance([s.to[0], s.to[1]], at)).fold(0.0, f64::max);
    let last = helices_round(&built, at).last().unwrap().0;
    assert!((far - last).abs() < 2e-3, "{far} {last}");
    let lowest = cut.iter().map(|s| s.to[2]).fold(f64::MAX, f64::min);
    assert!((lowest + 4.0).abs() < 1e-3, "{lowest}");
}

/// The passes round a hole at `at`, as [`helices`] gives them round the
/// usual one.
fn helices_round(built: &Built, at: [f64; 2]) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut in_helix = false;
    for m in &built.program.moves {
        match m {
            Move::Arc { to, center, feed, .. } if distance(*center, at) < 1e-6 => {
                if !in_helix {
                    out.push((distance(*center, [to[0], to[1]]), *feed));
                }
                in_helix = true;
            }
            _ => in_helix = false,
        }
    }
    out
}

/// A hole at the stock's edge is judged over the cells of the disc that
/// are in the stock; one off the stock altogether has nothing to cut.
#[test]
fn a_hole_at_the_stocks_edge_or_off_it_is_judged_on_the_stock_there() {
    let edge = [0.5, 15.0];
    assert_eq!(hole_in_stock(&stock_with_holes(&[edge], 3.3, 5.2), edge, 1.575, 0.0, 5.2), HoleInStock::Ready);
    assert_eq!(
        hole_in_stock(&stock_with_holes(&[], 3.3, 5.2), edge, 1.575, 0.0, 5.2),
        HoleInStock::Missing { top: 0.0 }
    );
    assert_eq!(
        hole_in_stock(&stock_with_holes(&[edge], 3.3, 4.0), edge, 1.575, 0.0, 5.2),
        HoleInStock::Shallow { depth: 4.0 }
    );
    // At the far corner, half off both ways.
    let corner = [59.9, 39.9];
    assert_eq!(hole_in_stock(&stock_with_holes(&[corner], 3.3, 5.2), corner, 1.575, 0.0, 5.2), HoleInStock::Ready);
    assert_eq!(hole_in_stock(&stock_with_holes(&[], 3.3, 5.2), [-10.0, -10.0], 1.575, 0.0, 5.2), HoleInStock::Ready);
    assert_eq!(hole_in_stock(&stock_with_holes(&[], 3.3, 5.2), [80.0, 15.0], 1.575, 0.0, 5.2), HoleInStock::Ready);
}

/// The list taken through again and again on one cache: an earlier
/// drilling made shallower makes the thread's refusal come, made deep
/// enough again takes it away, and the tick "The holes are already
/// there" does as well. If this fails, a thread keeps a refusal, or a
/// file, from a list that has changed since.
#[test]
fn a_thread_hears_of_an_earlier_drilling_changed_on_a_kept_cache() {
    let mut p = listed_thread(vec![(drilling_at_the_hole(), Some(m4_drill()))], false);
    let mut cache = crate::timeline::Cache::default();
    let errors = |p: &Project, cache: &mut crate::timeline::Cache| {
        let t = crate::timeline::timeline_with(p, cache, None).unwrap();
        went(&t, "j").errors.clone()
    };
    assert_eq!(errors(&p, &mut cache), Vec::<String>::new());
    let depth = |p: &mut Project, d: f64| {
        if let Task::Drill { depth, .. } = &mut p.steps[0].task {
            *depth = Some(d);
        }
    };
    depth(&mut p, 3.0);
    assert_eq!(errors(&p, &mut cache), ["The hole at X 20, Y 15 is 3 mm deep, and the thread needs 5.2 mm."]);
    if let Task::Thread { holes_there, .. } = &mut p.steps[1].task {
        *holes_there = true;
    }
    assert_eq!(errors(&p, &mut cache), Vec::<String>::new());
    if let Task::Thread { holes_there, .. } = &mut p.steps[1].task {
        *holes_there = false;
    }
    assert_eq!(errors(&p, &mut cache), ["The hole at X 20, Y 15 is 3 mm deep, and the thread needs 5.2 mm."]);
    depth(&mut p, 5.2);
    assert_eq!(errors(&p, &mut cache), Vec::<String>::new());
}

/// Tied, a hole whose floor is the stock's bottom is needed only as
/// deep as the tool goes, which a hole can be drilled to; a hole
/// through a part lifted off the stock's bottom is threaded to 0.2 mm
/// short of the part's bottom, and needed down to it.
#[test]
fn a_tied_hole_on_the_stocks_bottom_or_through_a_lifted_part_is_threaded_short_of_it() {
    let mut p = with_thread_holes(vec![]);
    flat_hole(&mut p, 45, [30.0, 20.0], 3.3, 6.0, 0.0);
    another_shape(&mut p, 20, 46, circle_ring([60.0, 22.5], 3.3), |f| {
        f.kind = crate::project::FeatureKind::Area;
        f.top = Some(7.5);
        f.floor = 1.5;
        f.hole = Some(crate::project::HoleShape {
            diameter: 3.3,
            end: crate::project::HoleEnd::Through,
            angle: None,
            tip: None,
        });
    });
    p.steps = vec![tied_thread("t", vec![45, 46], false)];
    p.validate().unwrap();
    let built = build(&p, "t", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
    let lowest = |at: [f64; 2]| -cut_over(&built, at, 0.01).0;
    assert!((lowest([30.0, 20.0]) - 7.8).abs() < 1e-6, "{}", lowest([30.0, 20.0]));
    assert!((lowest([60.0, 22.5]) - 6.3).abs() < 1e-6, "{}", lowest([60.0, 22.5]));
    assert!(!built.before.iter().any(|b| b.starts_with("Put a spoilboard")), "{:?}", built.before);
    let (width, height) = p.design.as_ref().unwrap().placed_size();
    let map = HeightMap::new(width, height, 0.1);
    assert_eq!(
        build_given(&p, "t", Part::Pocket, None, Some(&map), &Parts::none()).unwrap_err(),
        [
            "There is no hole at X 30, Y 20: the stock stands 7.8 mm high where the tool goes down. Drill it first, 3.3 mm wide and 7.8 mm deep.",
            "There is no hole at X 60, Y 22.5: the stock stands 6.3 mm high where the tool goes down. Drill it first, 3.3 mm wide and 6.5 mm deep.",
        ]
    );
}

/// A tied shape that gives no hole's width is refused, saying so; and
/// where every shape is left out, the refusal says that and why. If this
/// fails, a tied thread is refused with nothing said.
#[test]
fn a_tied_thread_with_nothing_to_thread_says_why() {
    let mut p = with_thread_holes(vec![]);
    another_shape(&mut p, 11, 47, circle_ring([30.0, 20.0], 3.3), |f| {
        f.kind = crate::project::FeatureKind::Hole;
        f.top = Some(6.0);
        f.floor = 2.0;
    });
    // Refused as the project is read; built as it stands.
    p.steps = vec![tied_thread("t", vec![47], true)];
    assert_eq!(
        build(&p, "t", Part::Pocket).unwrap_err(),
        ["Shape 47 is a hole whose width the part does not give, so it is not threaded."]
    );
    // Its one hole typed to start below where it ends, and one whose
    // centre is off the stock: each said.
    let mut none = with_thread_holes(vec![tied_thread("t", vec![40], true)]);
    none.steps[0].from_model.as_mut().unwrap().starts.insert(40, 7.5);
    assert_eq!(
        build(&none, "t", Part::Pocket).unwrap_err(),
        ["Shape 40 has nothing to cut: the start typed, 7.5 mm, is not above where its cut ends, 7 mm."]
    );
    let mut off = with_thread_holes(vec![]);
    flat_hole(&mut off, 48, [-4.0, 10.0], 3.3, 6.0, 2.0);
    off.steps = vec![tied_thread("t", vec![48], true)];
    assert_eq!(
        build(&off, "t", Part::Pocket).unwrap_err(),
        ["The centre of shape 48 lies outside the stock, so it is not threaded."]
    );
}

/// A thread mill whose row steps down by no number above 0 is refused in
/// words as every other tool is, though a thread is not cut by its
/// stepdown: such a row is not one to run.
#[test]
fn a_thread_refuses_a_stepdown_that_is_not_above_0() {
    let p = thread_project(Some(5.0), Hand::Right);
    assert!(build(&p, "j", Part::Pocket).is_ok());
    refuses_bad_stepdowns(&p, "j", Part::Pocket, "t-m4");
}
