use super::*;

/// The lines of a file that go round an arc and down at once.
fn helical_lines(gcode: &str) -> usize {
    gcode
        .lines()
        .filter(|l| (l.starts_with("G2 ") || l.starts_with("G3 ")) && l.contains(" Z"))
        .count()
}

/// How many runs of lines going round an arc and down at once a file has:
/// its helices.
pub(super) fn helices_in(gcode: &str) -> usize {
    let mut was = false;
    let mut runs = 0;
    for line in gcode.lines() {
        let is = (line.starts_with("G2 ") || line.starts_with("G3 ")) && line.contains(" Z");
        if is && !was {
            runs += 1;
        }
        was = is;
    }
    runs
}

/// The straight cuts of a file that go sideways and down at once.
fn straight_ramps(gcode: &str) -> usize {
    let mut z: Option<f64> = None;
    let mut ramps = 0;
    for line in gcode.lines() {
        let word = |c: char| {
            line.split(' ')
                .find(|w| w.starts_with(c))
                .and_then(|w| w[1..].parse::<f64>().ok())
        };
        let to = word('Z');
        if line.starts_with("G1 ") && (word('X').is_some() || word('Y').is_some()) {
            if let (Some(from), Some(to)) = (z, to) {
                if to < from {
                    ramps += 1;
                }
            }
        }
        if to.is_some() {
            z = to;
        }
    }
    ramps
}

/// A pocket 2.5 mm deep in the test board's rectangle, with the helix
/// asked for or not.
fn helix_pocket(pattern: Pattern, helix: bool) -> Project {
    let mut p = op_project(Task::Pocket {
        start_depth: 0.0,
        pattern,
        direction: PassDirection::Longer,
        depth: 2.5,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    });
    p.setup.helix = helix;
    p
}

#[test]
fn a_pocket_with_the_helix_goes_down_round_arcs_and_simulates_cleanly() {
    for (pattern, allowance) in [
        (Pattern::Offset, 0.0),
        (Pattern::Raster, 0.0),
        (Pattern::Offset, 0.1),
        (Pattern::Raster, 0.1),
    ] {
        let pocket = |helix: bool| {
            let mut p = helix_pocket(pattern, helix);
            p.setup.finish_allowance = allowance;
            p
        };
        let plain = build(&pocket(false), "j", Part::Pocket).unwrap();
        let preview = preview(&pocket(true), "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, vec![], "{pattern:?}");
        let built = &preview.built;
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        // Down round arcs, each pass: a few lines to each helix, not
        // hundreds of short cuts. Along a straight line only one or two
        // pieces at a helix's foot, which the longest arcs leave as few,
        // and where the walls are finished, which ramps as before.
        let helical = helical_lines(&built.gcode);
        let helices = helices_in(&built.gcode);
        assert!(helices >= 3 && helical <= 3 * helices, "{pattern:?}: {helical} helical arcs in {helices}");
        let (ramps, before) = (straight_ramps(&built.gcode), straight_ramps(&plain.gcode));
        if allowance == 0.0 {
            assert!(ramps <= 2 * helices, "{pattern:?}: {ramps}");
        }
        assert!(before > 0 && helical_lines(&plain.gcode) < helical, "{pattern:?}");
        assert!(
            (built.stats.lines as usize) < plain.stats.lines as usize + 2 * helical + 20,
            "{pattern:?}: {} lines, {} without",
            built.stats.lines,
            plain.stats.lines
        );
        assert!(built.stats.minutes > 0.0 && built.stats.minutes.is_finite());
        // It fitted everywhere: nothing is said of it.
        assert!(!built.notes.iter().any(|n| n.contains("helix")), "{:?}", built.notes);
        // The pocket is the same pocket.
        let floor = cuts(built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((floor + 2.5).abs() < 1e-9, "{floor}");
    }
}

#[test]
fn a_file_without_the_helix_and_one_with_it_false_build_the_same() {
    use crate::project::{project_from_file_json, project_to_file_json};
    for (p, parts) in [
        (helix_pocket(Pattern::Offset, false), &[Part::Pocket][..]),
        (helix_pocket(Pattern::Raster, false), &[Part::Pocket][..]),
        (project(), &[Part::Pocket, Part::Plug][..]),
    ] {
        let text = project_to_file_json(&p);
        assert!(!text.contains("helix"));
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        file["project"]["setup"]["helix"] = serde_json::Value::Bool(false);
        let written = project_from_file_json(&file.to_string()).unwrap();
        let left_out = project_from_file_json(&text).unwrap();
        for part in parts {
            let (a, b) = (
                build(&written, "j", *part).unwrap(),
                build(&left_out, "j", *part).unwrap(),
            );
            assert_eq!(a.gcode, b.gcode);
            assert_eq!(a.notes, b.notes);
        }
    }
}

#[test]
fn where_the_helix_does_not_fit_the_file_says_in_how_many_places() {
    let mut p = helix_pocket(Pattern::Offset, true);
    // A slot a hair wider than the tool, under the rectangle.
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 2,
        color: None,
        layer: 0,
        outer: vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.4], [5.0, 33.4]],
        holes: vec![],
        feature: None,
    });
    p.steps[0].region_ids = vec![0, 2];
    let both = build(&p, "j", Part::Pocket).unwrap();
    let said: Vec<&String> = both.notes.iter().filter(|n| n.contains("helix")).collect();
    assert_eq!(said.len(), 1, "{:?}", both.notes);
    assert!(
        said[0].starts_with("The helix did not fit in ")
            && said[0].contains(" of ")
            && said[0].ends_with(" places the tool goes down: it ramps along its path there."),
        "{}",
        said[0]
    );
    assert!(helical_lines(&both.gcode) >= 3);

    // The slot alone: as without the helix, and said of every place.
    p.steps[0].region_ids = vec![2];
    let slot = build(&p, "j", Part::Pocket).unwrap();
    let mut off = p.clone();
    off.setup.helix = false;
    let plain = build(&off, "j", Part::Pocket).unwrap();
    assert_eq!(slot.gcode, plain.gcode);
    let said: Vec<&String> = slot.notes.iter().filter(|n| n.contains("helix")).collect();
    assert!(
        said.len() == 1
            && said[0].starts_with("The helix did not fit in any of the ")
            && said[0].ends_with(" places the tool goes down: it ramps along its path there."),
        "{said:?}"
    );
    assert!(!plain.notes.iter().any(|n| n.contains("helix")));

    // With no ramp the tool goes straight down, and that is said instead.
    p.steps[0].region_ids = vec![0];
    p.setup.ramp_by_material = false;
    p.setup.ramp_angle = 0.0;
    let flat = build(&p, "j", Part::Pocket).unwrap();
    let said: Vec<&String> = flat.notes.iter().filter(|n| n.contains("helix")).collect();
    assert_eq!(
        said,
        ["The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."]
    );
}

#[test]
fn the_helix_is_said_in_one_line_as_it_went() {
    let said = |h: Helices| helix_notes(h);
    assert_eq!(said(Helices::default()), Vec::<String>::new());
    assert_eq!(said(Helices { fitted: 9, ..Default::default() }), Vec::<String>::new());
    assert_eq!(
        said(Helices { fitted: 7, ramped: 2, ..Default::default() }),
        ["The helix did not fit in 2 of 9 places the tool goes down: it ramps along its path there."]
    );
    assert_eq!(
        said(Helices { ramped: 1, ..Default::default() }),
        ["The helix did not fit where the tool goes down: it ramps along its path there."]
    );
    assert_eq!(
        said(Helices { plunged: 3, ..Default::default() }),
        ["The helix did not fit in any of the 3 places the tool goes down: it plunges straight down there."]
    );
    assert_eq!(
        said(Helices { fitted: 4, ramped: 2, plunged: 1, ..Default::default() }),
        ["The helix did not fit in 3 of 7 places the tool goes down: it ramps along its path in 2 of them and plunges straight down in 1."]
    );
    assert_eq!(
        said(Helices { unsloped: 4, ..Default::default() }),
        ["The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."]
    );
}

#[test]
fn inlays_and_facings_take_the_helix_and_simulate_cleanly() {
    let mut inlay = project();
    inlay.setup.helix = true;
    let pocket = preview(&inlay, "j", Part::Pocket).unwrap();
    assert_eq!(pocket.problems, vec![]);
    assert!(helical_lines(&pocket.built.gcode) >= 1);
    let plug = preview(&inlay, "j", Part::Plug).unwrap();
    assert_eq!(plug.problems, vec![]);

    let mut facing = op_project(Task::Facing {
        start_depth: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        above: 2.0,
        above_auto: false,
        depth: 0.5,
        margin: 0.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    });
    facing.steps[0].region_ids = vec![];
    facing.setup.helix = true;
    let faced = preview(&facing, "j", Part::Pocket).unwrap();
    assert_eq!(faced.problems, []);
    assert!(helical_lines(&faced.built.gcode) >= 1);
    for z in &faced.map.z {
        assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
    }
}

/// The test board with a shape added as region 2, and the step on it alone.
fn with_shape(mut p: Project, outer: Vec<Point>) -> Project {
    p.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 2,
        color: None,
        layer: 0,
        outer,
        holes: vec![],
        feature: None,
    });
    p.steps[0].region_ids = vec![2];
    p
}

/// A round hole this wide in the test board, centred at 20, 32.
fn round_hole(wide: f64) -> Vec<Point> {
    (0..720)
        .map(|i| {
            let a = i as f64 / 720.0 * std::f64::consts::TAU;
            [20.0 + wide / 2.0 * a.cos(), 32.0 + wide / 2.0 * a.sin()]
        })
        .collect()
}

/// The slope of each helical arc of a file: drop over length round.
fn helix_slopes(gcode: &str) -> Vec<f64> {
    let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
    let mut slopes = Vec::new();
    for line in gcode.lines() {
        let word = |c: char| {
            line.split(' ')
                .find(|w| w.starts_with(c))
                .and_then(|w| w[1..].parse::<f64>().ok())
        };
        let (nx, ny, nz) = (word('X').unwrap_or(x), word('Y').unwrap_or(y), word('Z').unwrap_or(z));
        let arc = line.starts_with("G2 ") || line.starts_with("G3 ");
        if arc && nz < z {
            let (i, j) = (word('I').unwrap(), word('J').unwrap());
            let (cx, cy) = (x + i, y + j);
            let r = (i * i + j * j).sqrt();
            let from = (y - cy).atan2(x - cx);
            let till = (ny - cy).atan2(nx - cx);
            let mut sweep = if line.starts_with("G3 ") { till - from } else { from - till };
            if sweep <= 0.0 {
                sweep += std::f64::consts::TAU;
            }
            slopes.push((z - nz) / (r * sweep));
        }
        if line.starts_with("G0 ") || line.starts_with("G1 ") || arc {
            (x, y, z) = (nx, ny, nz);
        }
    }
    slopes
}

/// A press-fit hole is cut no wider with the helix: the stock after it is
/// the stock after the file without.
#[test]
fn a_hole_a_little_wider_than_the_tool_is_cut_the_same_with_the_helix() {
    for wide in [4.76, 5.0, 6.35] {
        let mut p = with_shape(helix_pocket(Pattern::Offset, true), round_hole(wide));
        p.setup.finish_allowance = 0.0;
        let with = preview(&p, "j", Part::Pocket).unwrap();
        p.setup.helix = false;
        let without = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(with.problems, vec![], "{wide}");
        let most = with
            .map
            .z
            .iter()
            .zip(&without.map.z)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(most < 1e-4, "{wide} mm: the stock differs by {most} mm");
        if wide > 6.0 {
            assert!(helical_lines(&with.built.gcode) > 0, "{wide}");
        }
    }
}

#[test]
fn a_step_of_its_own_setup_takes_the_helix_from_it_not_from_the_project() {
    // The project asks for it; the step's own setup, which does not name it, does not.
    let mut p = helix_pocket(Pattern::Offset, true);
    p.steps[0].setup = Some(Setup { helix: false, ..p.setup });
    let built = build(&p, "j", Part::Pocket).unwrap();
    assert_eq!(helical_lines(&built.gcode), 0);
    assert!(!built.notes.iter().any(|n| n.contains("helix")));
    // A step's own setup read from a file without the field has it off too.
    let text = crate::project::project_to_file_json(&p);
    let read = crate::project::project_from_file_json(&text).unwrap();
    assert!(read.setup.helix && !read.steps[0].setup.unwrap().helix);
    assert_eq!(build(&read, "j", Part::Pocket).unwrap().gcode, built.gcode);
    // And the reverse.
    let mut q = helix_pocket(Pattern::Offset, false);
    q.steps[0].setup = Some(Setup { helix: true, ..q.setup });
    let built = preview(&q, "j", Part::Pocket).unwrap();
    assert_eq!(built.problems, vec![]);
    assert!(helical_lines(&built.built.gcode) >= 3);
}

#[test]
fn the_helix_goes_down_at_the_ramp_angle_of_the_material() {
    let mut p = helix_pocket(Pattern::Offset, true);
    p.setup.ramp_by_material = true;
    p.setup.ramp_angle = 5.0;
    p.ramp_angles.insert(p.steps[0].material.key().to_string(), 3.0);
    let built = build(&p, "j", Part::Pocket).unwrap();
    let slopes = helix_slopes(&built.gcode);
    assert!(slopes.len() >= 3, "{slopes:?}");
    let want = 3.0_f64.to_radians().tan();
    for s in &slopes {
        // Ends and centres written to the micrometre.
        assert!((s - want).abs() < 0.02 * want, "{s} against {want}");
    }
    // Without the material's own angle, the setup's.
    p.ramp_angles.clear();
    let want = 5.0_f64.to_radians().tan();
    for s in helix_slopes(&build(&p, "j", Part::Pocket).unwrap().gcode) {
        assert!((s - want).abs() < 0.02 * want, "{s} against {want}");
    }
}

/// Parses the note of a helix that did not fit everywhere: how many
/// places it missed, of how many.
fn helix_missed(notes: &[String]) -> Option<(usize, usize)> {
    let said: Vec<&String> = notes.iter().filter(|n| n.contains("helix")).collect();
    assert!(said.len() <= 1, "{said:?}");
    let note = said.first()?;
    let words: Vec<&str> = note.split(' ').collect();
    let at = words.iter().position(|w| *w == "of")?;
    Some((words[at - 1].parse().ok()?, words[at + 1].parse().ok()?))
}

#[test]
fn the_note_counts_every_tool_of_a_file_in_one_line() {
    // A 6 mm tool fits a helix in the rectangle and nowhere in the slot;
    // the 3.175 mm one after it clears what is left, where none fits.
    let mut p = helix_pocket(Pattern::Offset, true);
    p.setup.finish_allowance = 0.0;
    p.tools.push(six());
    if let Task::Pocket { clearing_tool_ids, .. } = &mut p.steps[0].task {
        *clearing_tool_ids = vec!["t-six".into(), "t-endmill".into()];
    }
    let p = with_shape(p, vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.4], [5.0, 33.4]]);
    let mut both = p.clone();
    both.steps[0].region_ids = vec![0, 2];
    let built = build(&both, "j", Part::Pocket).unwrap();
    assert_eq!(built.stats.tool_changes, 2);
    let (missed, places) = helix_missed(&built.notes).expect("a note");
    // The first tool's helices and the second's misses, in one count.
    assert!(missed > 0 && places > missed, "{missed} of {places}");
    assert!(helices_in(&built.gcode) >= places - missed);

    // An inlay's two files say each its own.
    let mut inlay = project();
    inlay.setup.helix = true;
    inlay.design.as_mut().unwrap().regions.push(DesignRegion {
        open: false,
        id: 2,
        color: None,
        layer: 0,
        outer: vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.6], [5.0, 33.6]],
        holes: vec![],
        feature: None,
    });
    inlay.steps[0].region_ids = vec![0, 2];
    let pocket = build(&inlay, "j", Part::Pocket).unwrap();
    let (missed, places) = helix_missed(&pocket.notes).expect("a note on the pocket");
    assert!(missed > 0 && places > missed, "{missed} of {places}");
    let plug = build(&inlay, "j", Part::Plug).unwrap();
    helix_missed(&plug.notes);
}

#[test]
fn a_pocket_tied_to_a_model_takes_the_helix() {
    let mut p = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
    p.setup.helix = true;
    let preview = preview(&p, "p", Part::Pocket).unwrap();
    assert_eq!(preview.problems, vec![]);
    assert!(helical_lines(&preview.built.gcode) >= 1);
    p.setup.helix = false;
    assert_eq!(helical_lines(&build(&p, "p", Part::Pocket).unwrap().gcode), 0);
}
