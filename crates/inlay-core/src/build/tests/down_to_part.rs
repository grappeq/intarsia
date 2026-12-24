use super::*;

/// The parts at hand for [`crate::project::tests::sample_with_to_model`]:
/// its first part, whose outline the pocket down to the part holds, set
/// in the stock as the project places it.
fn bracket_at_hand(p: &Project) -> Parts {
    let placed = &p.design.as_ref().unwrap().models[0];
    let part = crate::parts::placed(&crate::model::fixtures::plate_with_pocket(), placed);
    Parts::none().with(placed.id, std::rc::Rc::new(part))
}

/// Stands the first part of `p` on its bottom, with the size the part
/// [`bracket_at_hand`] hands over has.
fn bracket_standing(p: &mut Project) {
    let first = &mut p.design.as_mut().unwrap().models[0];
    let standing = crate::project::PlacedModel { up: crate::project::Up::PlusZ, ..first.clone() };
    *first = crate::parts::sized(&crate::model::fixtures::plate_with_pocket(), &standing);
}

/// A pocket that clears down to the part needs its part: without it, it
/// has no file, in one plain sentence that names the part's file, by
/// every way to a build, and is never cut as its flat levels.
#[test]
fn a_pocket_down_to_the_part_without_its_part_has_no_file() {
    let mut p = crate::project::tests::sample_with_to_model();
    p.validate().unwrap();
    let missing = vec!["The file of \"bracket.step\" is not read here: bring it, and generate again.".to_string()];
    assert_eq!(build(&p, "m-to-model", Part::Pocket).unwrap_err(), missing);
    assert_eq!(preview(&p, "m-to-model", Part::Pocket).unwrap_err(), missing);
    assert_eq!(preview_given(&p, "m-to-model", Part::Pocket, &Parts::none()).unwrap_err(), missing);
    assert_eq!(
        build_combined(&p, &["m-to-model".to_string()]).unwrap_err(),
        vec![format!("Down to the part: {}", missing[0])]
    );
    // Handed over for another placing of the part, it is not the part,
    // and the build says how it differs.
    let mut q = p.clone();
    bracket_standing(&mut q);
    let placed = q.design.as_ref().unwrap().models[0].clone();
    let elsewhere = crate::project::PlacedModel { at: [placed.at[0] + 3.0, placed.at[1]], ..placed.clone() };
    let stale = Parts::none().with(
        placed.id,
        std::rc::Rc::new(crate::parts::placed(&crate::model::fixtures::plate_with_pocket(), &elsewhere)),
    );
    let said = build_given(&q, "m-to-model", Part::Pocket, None, None, &stale).unwrap_err();
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("\"bracket.step\" does not match its place in the project: its lowest corner is at ") && said[0].ends_with(" in the project. Place it again."),
        "{said:?}"
    );
    // Its shapes are worked out all the same.
    assert!(crate::heights::shape_cuts(&p, &p.steps[p.steps.len() - 1]).is_ok());
    // What keeps it from being cut is said first.
    let step = p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap();
    step.region_ids = vec![13, 12];
    assert!(build(&p, "m-to-model", Part::Pocket).unwrap_err()[0].contains("a pocket clears down to the part only on those"));
    let step = p.steps.iter_mut().find(|s| s.id == "m-to-model").unwrap();
    step.region_ids = vec![13];
    // Without toModel it wants no part, and is made.
    step.from_model.as_mut().unwrap().to_model = None;
    assert!(build(&p, "m-to-model", Part::Pocket).is_ok());
}

/// With its part at hand it is built from the part; every other step is
/// built as without the parts.
#[test]
fn a_pocket_down_to_the_part_with_its_part_is_built_from_it() {
    let mut p = crate::project::tests::sample_with_to_model();
    bracket_standing(&mut p);
    let parts = bracket_at_hand(&p);
    let preview = preview_given(&p, "m-to-model", Part::Pocket, &parts).unwrap();
    assert_eq!(preview.problems, []);
    assert!(preview.built.notes.iter().any(|n| n.starts_with("Cleared down to the part in ")), "{:?}", preview.built.notes);
    assert_eq!(
        build_given(&p, "m-to-model", Part::Pocket, None, None, &parts).unwrap().gcode,
        preview.built.gcode
    );
    for step in p.steps.iter().filter(|s| s.id != "m-to-model" && !s.task.is_by_hand()) {
        assert_eq!(
            build_given(&p, &step.id, Part::Pocket, None, None, &parts).map(|b| b.gcode),
            build(&p, &step.id, Part::Pocket).map(|b| b.gcode),
            "{}",
            step.id
        );
    }
}

/// In the list, a pocket down to the part made without its part is made
/// again once the part is at hand, and only it: the steps before it are
/// kept, and the parts change nothing of a list without such a pocket.
#[test]
fn the_list_makes_a_pocket_down_to_the_part_again_once_its_part_is_at_hand() {
    use crate::timeline::{timeline_given, Cache};
    let mut p = crate::project::tests::sample_with_to_model();
    bracket_standing(&mut p);
    let parts = bracket_at_hand(&p);
    let at = p.steps.iter().position(|s| s.id == "m-to-model").unwrap();
    let mut cache = Cache::default();
    let without = timeline_given(&p, &mut cache, None, &Parts::none()).unwrap();
    assert!(without.steps[at].errors[0].contains("is not read here"), "{:?}", without.steps[at].errors);
    let with = timeline_given(&p, &mut cache, None, &parts).unwrap();
    assert_eq!(cache.redone, p.steps.len() - at);
    assert_eq!(with.steps[at].errors, Vec::<String>::new());
    assert!(with.steps[at].part.as_ref().unwrap().is_ok());
    // Given again, nothing is made anew; taken away, it is.
    timeline_given(&p, &mut cache, None, &parts).unwrap();
    assert_eq!(cache.redone, 0);
    let again = timeline_given(&p, &mut cache, None, &Parts::none()).unwrap();
    assert_eq!(cache.redone, p.steps.len() - at);
    assert_eq!(again.steps[at].errors, without.steps[at].errors);
    // Of a list with no such pocket, the parts change no key.
    let mut plain = p.clone();
    plain.steps.retain(|s| s.id != "m-to-model");
    let mut cache = Cache::default();
    timeline_given(&plain, &mut cache, None, &Parts::none()).unwrap();
    timeline_given(&plain, &mut cache, None, &parts).unwrap();
    assert_eq!(cache.redone, 0);
    // Export carries them too.
    let ids = vec!["m-to-model".to_string()];
    let file = crate::timeline::export_given(&p, &ids, &mut Cache::default(), &parts).unwrap();
    assert_eq!(file.stats.cutting_length, with.steps[at].part.as_ref().unwrap().as_ref().as_ref().unwrap().stats.cutting_length);
    assert!(crate::timeline::export(&p, &ids, &mut Cache::default()).unwrap_err()[0].contains("is not read here"));
}
/// A pocket that clears down to the part, built and simulated on parts
/// made by hand: the simulation is the judge of every file.
pub(super) mod down_to_the_part {
    use super::*;
    use crate::against::{Grid, Maps, ModelMap};
    use crate::model::Triangle;
    use crate::project::ToModel;
    use std::rc::Rc;

    mod bevels;
    mod cases;
    mod slopes_held;
    mod slopes_left;
    mod slopes_rapids;
    mod slopes_told;
    mod tilted;

    /// The stock's size round each part, mm: the part stands at 15, 15.
    const STOCK: (f64, f64) = (75.0, 65.0);

    /// A project with `part` placed at 15, 15 in a stock `thickness`
    /// thick, a pocket down to the part on its outline with `tools`,
    /// and the part at hand.
    pub(crate) fn down(part: &[Triangle], thickness: f64, tools: &[&str], to_model: ToModel) -> (Project, Parts) {
        down_placed(part, placing(0.0, [15.0, 15.0]), thickness, tools, to_model)
    }

    /// As [`down`], with the part placed as `placed` says.
    pub(crate) fn down_placed(
        part: &[Triangle],
        placed: crate::project::PlacedModel,
        thickness: f64,
        tools: &[&str],
        to_model: ToModel,
    ) -> (Project, Parts) {
        let (mut p, found) = with_features(part, placed, thickness);
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = STOCK;
        let outlines: Vec<u32> = (0..found.len())
            .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
            .map(|i| 100 + i as u32)
            .collect();
        assert!(!outlines.is_empty());
        p.steps = vec![tied_pocket("p", outlines, tools)];
        tie_of(&mut p, "p").to_model = Some(to_model);
        p.validate().unwrap();
        let parts = at_hand(&p, part);
        (p, parts)
    }

    fn at_hand(p: &Project, part: &[Triangle]) -> Parts {
        let placed = &p.design.as_ref().unwrap().models[0];
        Parts::none().with(placed.id, Rc::new(crate::parts::placed(part, placed)))
    }

    pub(crate) fn to(allowance: f64) -> ToModel {
        ToModel { allowance, ..ToModel::default() }
    }

    /// A plate 40 by 30 by 10 with two pockets 10 by 14 in its top, 10
    /// apart, their floors at height 6, drafted by 1 all round.
    pub(crate) fn two_hollows() -> Vec<Triangle> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{band, cap, plate_below};
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        let mut part = plate_below(&plate);
        // The top round the two pockets, from upright strips.
        for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 8.0], [0.0, 22.0, 40.0, 30.0], [0.0, 8.0, 5.0, 22.0], [15.0, 8.0, 25.0, 22.0], [35.0, 8.0, 40.0, 22.0]] {
            part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        }
        for [x0, y0, x1, y1] in [[5.0, 8.0, 15.0, 22.0], [25.0, 8.0, 35.0, 22.0]] {
            let floor = rect(x0 + 1.0, y0 + 1.0, x1 - 1.0, y1 - 1.0);
            part.extend(band(&rect(x0, y0, x1, y1), 10.0, &floor, 6.0));
            part.extend(cap(&floor, 6.0));
        }
        part
    }

    /// A dome of radius 15 standing on its own flat bottom: its surface
    /// runs down to the bottom all round.
    fn dome() -> Vec<Triangle> {
        let (rings, n, radius, high) = (12, 48, 15.0, 9.0);
        let at = |i: usize, j: usize| {
            let t = i as f64 / rings as f64 * std::f64::consts::FRAC_PI_2;
            let a = j as f64 / n as f64 * std::f64::consts::TAU;
            let r = radius * t.cos();
            [20.0 + r * a.cos(), 20.0 + r * a.sin(), high * t.sin()]
        };
        let mut part = Vec::new();
        for i in 0..rings {
            for j in 0..n {
                let k = (j + 1) % n;
                part.push([at(i, j), at(i, k), at(i + 1, k)]);
                if i + 1 < rings {
                    part.push([at(i, j), at(i + 1, k), at(i + 1, j)]);
                }
            }
        }
        for j in 0..n {
            part.push([[20.0, 20.0, 0.0], at(0, (j + 1) % n), at(0, j)]);
        }
        part
    }

    /// What the stock holds over the part, measured cell by cell on the
    /// part: the deepest cut into it, the least material left on it, and
    /// the most left above what a round flat tool of `radius`, kept
    /// `allowance` off the part, can reach down to there.
    struct Held {
        cut: f64,
        least: f64,
        most: f64,
        cells: usize,
    }

    fn held(stock: &HeightMap, part: &ModelMap, radius: f64, allowance: f64) -> Held {
        // Blocks of cells, each with the highest of the part in it.
        let per = 6usize;
        let w = part.window();
        let (bx, by) = (w.w.div_ceil(per), w.h.div_ceil(per));
        let bottom = part.bottom();
        let mut high = vec![bottom; bx * by];
        for (ix, iy, cell) in part.cells() {
            let (i, j) = ((ix - w.x0) / per, (iy - w.y0) / per);
            if let Some(top) = cell.top {
                let h = &mut high[j * bx + i];
                *h = h.max(top);
            }
        }
        let block = stock.cell * per as f64;
        // The most of the part within the tool's reach of each block,
        // kept the allowance off, and the least of that over every place
        // of the tool that covers a block wholly.
        let reach = |r: f64| (r / block).ceil() as isize + 1;
        let over = |field: &[f32], r: f64, most: bool| -> Vec<f32> {
            let k = reach(r);
            let mut out = vec![0.0f32; bx * by];
            for j in 0..by as isize {
                for i in 0..bx as isize {
                    let mut v = if most { f32::NEG_INFINITY } else { f32::INFINITY };
                    for dj in -k..=k {
                        for di in -k..=k {
                            let (u, t) = (i + di, j + dj);
                            let gap = ((di.abs() as f64 - 1.0).max(0.0).powi(2) + (dj.abs() as f64 - 1.0).max(0.0).powi(2)).sqrt() * block;
                            let far = ((di.abs() as f64 + 1.0).powi(2) + (dj.abs() as f64 + 1.0).powi(2)).sqrt() * block;
                            let take = if most { gap <= r } else { far <= r };
                            if !take {
                                continue;
                            }
                            let x = if u < 0 || t < 0 || u >= bx as isize || t >= by as isize {
                                if most { bottom } else { f32::INFINITY }
                            } else {
                                field[t as usize * bx + u as usize]
                            };
                            v = if most { v.max(x) } else { v.min(x) };
                        }
                    }
                    out[j as usize * bx + i as usize] = v;
                }
            }
            out
        };
        let reached = over(&over(&high, radius + allowance, true), radius, false);
        let mut found = Held { cut: 0.0, least: f64::INFINITY, most: f64::NEG_INFINITY, cells: 0 };
        for (ix, iy, cell) in part.cells() {
            let Some(top) = cell.top else { continue };
            let z = stock.at(ix, iy) as f64;
            let top = top as f64;
            if let Some(lowest) = cell.lowest {
                found.cut = found.cut.max(lowest as f64 - z);
            }
            found.least = found.least.min(z - top);
            let (i, j) = ((ix - w.x0) / per, (iy - w.y0) / per);
            found.most = found.most.max(z - (reached[j * bx + i] as f64 + allowance));
            found.cells += 1;
        }
        found
    }

    fn map_of(p: &Project, part: &[Triangle]) -> ModelMap {
        let grid = Grid::of(p).unwrap();
        ModelMap::new(part, &p.design.as_ref().unwrap().models[0], grid, p.base.thickness).unwrap()
    }

    /// The levels each tool of the step cut, from its note.
    fn note_of(preview: &Preview) -> &str {
        preview.built.notes.iter().find(|n| n.starts_with("Cleared down to the part in")).unwrap()
    }

    /// One tool and two, with no allowance and with one, on parts with
    /// flat floors, a fillet, drafted walls, a hill and two hollows: the
    /// file simulates with no problem alone and in the list after a
    /// facing; nothing is cut into the part, at least the allowance is
    /// left on it, and no more stands over it than the allowance and a
    /// level where a round tool reaches.
    ///
    /// The cases of [`cases::a_part_is_cleared_down_to_level_by_level_with_nothing_cut_into_it`],
    /// a test each: the parts, the tool sets, the allowances, in that order.
    fn a_part_is_cleared_down_to(name: &str, part: &[Triangle], tools: &[&str], allowance: f64) {
        let what = format!("{name}, {tools:?}, {allowance}");
        let (p, at) = down(part, 12.0, tools, to(allowance));
        let started = std::time::Instant::now();
        let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let took = started.elapsed();
        assert_eq!(alone.problems, [], "{what}");
        assert_eq!(alone.built.stats.tool_changes as usize, tools.len(), "{what}");
        let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
        let map = map_of(&p, part);
        let found = held(&alone.map, &map, smallest / 2.0, allowance);
        let stepdown = 2.0;
        let slack = 0.15;
        eprintln!(
            "{what}: {} ms, {} cells, cut {:.3}, least {:.3}, most {:.3}, {}",
            took.as_millis(),
            found.cells,
            found.cut,
            found.least,
            found.most,
            note_of(&alone)
        );
        assert!(found.cells > 1000, "{what}");
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(found.least > allowance - 0.06, "{what}: only {} left", found.least);
        assert!(found.most < stepdown + slack, "{what}: {} left above what the tool reaches", found.most);
        // In the list, after a facing down to the part's top, checked
        // against the part.
        let mut listed = p.clone();
        let mut facing = listed.steps[0].clone();
        facing.id = "f".into();
        facing.name = "Facing".into();
        facing.region_ids = Vec::new();
        facing.from_model = None;
        facing.task = Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            above: 0.0,
            above_auto: false,
            depth: 2.0,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-six".into()),
        };
        listed.steps.insert(0, facing);
        let mut maps = Maps::default();
        maps.keep(map_of(&listed, part)).unwrap();
        let t = crate::timeline::timeline_given(&listed, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
        for step in &t.steps {
            assert_eq!(step.problems, [], "{what}: {}", step.step_id);
            assert_eq!(step.errors, Vec::<String>::new(), "{what}: {}", step.step_id);
        }
        assert_eq!(t.models[0].tied, None, "{what}: the pocket cuts into the part");
    }

    /// A block bevelled along one side of its top only, its shapes the
    /// outline and, as a part's faces would give it (its triangles alone
    /// give no edge), an edge along part of its rim (200), outside, 1.5
    /// wide at 45°, along that side. A pocket down to the part on the
    /// outline is built and simulates with no problem, nothing is cut
    /// into the part, the bevel's band among it, and the list after it,
    /// with a chamfer of that edge, finds no cut into the part. If this
    /// fails, a pocket down to the part is refused or cuts the bevel
    /// where the part has an edge along part of its rim, or the check
    /// counts the bevel's band as cut into it.
    #[test]
    fn a_part_with_a_bevel_along_part_of_its_rim_is_cleared_down_to() {
        let part = crate::model::fixtures::block_bevelled_along_one_side();
        let (mut p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        let design = p.design.as_mut().unwrap();
        let mut edge = design.regions.iter().find(|r| r.id == 100).unwrap().clone();
        assert_eq!(edge.outer[..2], [[15.0, 15.0], [55.0, 15.0]], "the stretch is the side at y = 15");
        edge.id = 200;
        let feature = edge.feature.as_mut().unwrap();
        feature.key = "edge@35.00,15.75,9.25/w1.50".into();
        feature.kind = FeatureKind::Edge;
        (feature.top, feature.floor) = (Some(10.0), 8.5);
        feature.areas.clear();
        feature.edge = Some(crate::project::EdgeShape {
            side: Side::Outside,
            width: 1.5,
            angle: Some(45.0),
            radius: None,
            along: Some(crate::project::Along { from: 0.0, to: 1.0 }),
        });
        design.regions.push(edge);
        p.validate().unwrap();
        let partial = vec![200];
        let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(alone.problems, []);
        let found = held(&alone.map, &map_of(&p, &part), 3.0, 0.0);
        assert!(found.cells > 1000);
        assert!(found.cut < 0.05, "cut {} into the part", found.cut);
        // In the list, with a chamfer of the bevel after it.
        let cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
        p.tools.push(Tool {
            id: "t-v90".into(),
            tip_angle: Some(90.0),
            tip_diameter: Some(0.1),
            flute_length: Some(3.0),
            cutting,
            ..Tool::new("90° V Ø6", ToolKind::VBit, 6.0)
        });
        p.steps.push(tied_chamfer("c", partial.clone(), "t-v90"));
        p.validate().unwrap();
        let mut maps = Maps::default();
        maps.keep(map_of(&p, &part)).unwrap();
        let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
        for step in &t.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
            assert_eq!(step.against[0].cut_into, None, "{}: {:?}", step.step_id, step.warnings);
        }
        assert_eq!(t.models[0].tied, None);
        assert_eq!(t.models[0].end.cut_into, None);
        let bevel = t.models[0].shapes.iter().find(|s| s.shape == partial[0]).unwrap();
        assert_eq!(bevel.verdict, crate::against::Verdict::Cut, "{bevel:?}");
    }

    /// The second tool cuts only where the first left material: its
    /// share of the file is much shorter than its file alone, and each
    /// tool is loaded once.
    #[test]
    fn a_second_tool_cuts_only_what_the_first_left() {
        use crate::model::fixtures::{drafted_pocket, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("drafted", drafted_pocket())] {
            let (p, at) = down(&part, 12.0, &["t-endmill"], to(0.0));
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
            let (q, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
            let both = preview_given(&q, "p", Part::Pocket, &at).unwrap();
            assert_eq!(both.problems, [], "{name}");
            assert_eq!(both.built.stats.tool_changes, 2, "{name}");
            assert_eq!(both.built.stats.tools.len(), 2, "{name}");
            let narrow = |b: &Built| b.stats.per_tool.iter().find(|t| t.tool_id == "t-endmill").unwrap().cutting_length;
            let (a, b) = (narrow(&alone.built), narrow(&both.built));
            eprintln!("{name}: the narrow tool cuts {a:.0} mm alone, {b:.0} mm after the wide one: {:.0} %", 100.0 * b / a);
            assert!(b < 0.5 * a, "{name}: {b} after the wide one, {a} alone");
            assert!(both.built.stats.minutes < alone.built.stats.minutes, "{name}");
        }
    }

    /// A tool is held to its own deepest level where it cuts: a wide one
    /// too short for the whole pocket but long enough for where it fits
    /// is used, and one too short for that is refused in today's words.
    #[test]
    fn a_tool_is_held_to_its_own_deepest_level() {
        use crate::model::fixtures::counterbore;
        // A counterbore 6 mm round down to 5 mm and a hole 3 mm round to
        // 10 mm: the 6 mm end mill fits in the counterbore alone.
        let part = counterbore(false);
        let (mut p, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(6.0);
        let built = preview_given(&p, "p", Part::Pocket, &at).unwrap();
        assert_eq!(built.problems, []);
        assert_eq!(built.built.stats.tool_changes, 2);
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(4.0);
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(said, ["The cut goes 5 mm deep, but the cutting edges of \"Ø6 end mill\" are only 4 mm long."]);
        // The narrow one goes to the hole's floor, 10 mm down.
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(22.0);
        p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(9.0);
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(said, ["The cut goes 10 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 9 mm long."]);
    }

    /// Two steps, one from the surface to 5 mm and one from 5 mm down,
    /// leave the stock as one step for the whole depth does, with no
    /// problem in the list.
    #[test]
    fn two_bands_in_two_steps_join_as_one() {
        use crate::model::fixtures::{counterbore, plate_with_pocket};
        for (name, part) in [("plate", plate_with_pocket()), ("counterbore", counterbore(false))] {
            let (whole, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
            let mut bands = whole.clone();
            tie_of(&mut bands, "p").to_model = Some(ToModel { deepest: Some(5.0), ..ToModel::default() });
            let mut lower = bands.steps[0].clone();
            lower.id = "q".into();
            lower.name = "q".into();
            lower.from_model.as_mut().unwrap().to_model = Some(ToModel { start: 5.0, ..ToModel::default() });
            bands.steps.push(lower);
            let one = crate::timeline::timeline_given(&whole, &mut crate::timeline::Cache::default(), None, &at).unwrap();
            let two = crate::timeline::timeline_given(&bands, &mut crate::timeline::Cache::default(), None, &at).unwrap();
            for step in one.steps.iter().chain(&two.steps) {
                assert_eq!(step.errors, Vec::<String>::new(), "{name} {}", step.step_id);
                assert_eq!(step.problems, [], "{name} {}", step.step_id);
            }
            // The lower band says what is to be gone before it.
            let lower = build_given(&bands, "q", Part::Pocket, None, None, &at).unwrap();
            assert!(lower.before.iter().any(|b| b.contains("after the material above 5 mm is gone")), "{name}: {:?}", lower.before);
            // Alone, its own simulation takes that as gone.
            assert_eq!(preview_given(&bands, "q", Part::Pocket, &at).unwrap().problems, [], "{name}");
            let (a, b) = (&one.snapshots.last().unwrap(), &two.snapshots.last().unwrap());
            assert_eq!(a.heights.len(), b.heights.len());
            let differ = a.heights.iter().zip(&b.heights).filter(|(x, y)| (**x - **y).abs() > 0.01).count();
            assert!(differ * 1000 < a.heights.len(), "{name}: {differ} of {} cells differ", a.heights.len());
        }
    }

    /// Of two separate hollows, the first is taken to its bottom before
    /// the second is begun.
    #[test]
    fn a_hollow_is_taken_to_its_bottom_before_the_next() {
        let (p, at) = down(&two_hollows(), 10.0, &["t-endmill"], to(0.0));
        let built = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
        // The hollows lie 20 to 30 and 40 to 50 along x on the stock.
        let cutting: Vec<f64> = built
            .interpreted
            .segments
            .iter()
            .filter(|s| s.to[2] < -1e-3 && s.from[2] < -1e-3)
            .map(|s| s.to[0])
            .collect();
        let second = |x: f64| x > 35.0;
        let begun = second(cutting[0]);
        let next = cutting.iter().position(|&x| second(x) != begun).expect("both hollows are cut");
        let back = cutting[next..].iter().position(|&x| second(x) == begun);
        assert_eq!(back, None, "the first hollow is cut again after the second is begun, at move {next}");
    }

    /// Never through the stock: a hill and a dome standing on the
    /// stock's bottom keep the tab thickness under the tool.
    #[test]
    fn a_part_standing_on_the_bottom_keeps_the_tabs_thickness() {
        use crate::model::fixtures::hill;
        for (name, part) in [("hill", hill(30.0, 24)), ("dome", dome())] {
            let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
            let skin = Setup::of(&p, &p.steps[0]).tab_thickness;
            assert!(skin > 0.5);
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
            assert_eq!(alone.problems, [], "{name}");
            let lowest = alone.map.z.iter().fold(f32::INFINITY, |a, &z| a.min(z)) as f64;
            assert!((lowest + 12.0 - skin).abs() < 1e-3, "{name}: down to {lowest}, the tabs {skin} thick");
            let found = held(&alone.map, &map_of(&p, &part), 3.0, 0.0);
            assert!(found.cut < 0.05, "{name}: cut {} into the part", found.cut);
        }
    }

    /// The levels are counted over the tools and each is said done once
    /// it is cut: if this fails, the bar is full before the slow part.
    #[test]
    fn the_levels_are_counted_as_they_are_cut() {
        use crate::model::fixtures::{plate_with_pocket, pocket_with_fillet};
        use crate::progress::{watch, Report};
        let paths_of = |part: &[Triangle], tools: &[&str]| {
            let (p, at) = down(part, 12.0, tools, to(0.0));
            let seen = Rc::new(std::cell::RefCell::new(Vec::<Report>::new()));
            let into = seen.clone();
            let built = watch(move |r| into.borrow_mut().push(r), || preview_given(&p, "p", Part::Pocket, &at).unwrap());
            let paths: Vec<Report> = seen.borrow().iter().filter(|r| r.stage == Stage::Paths && r.total > 0).copied().collect();
            (built, paths)
        };
        let (built, paths) = paths_of(&plate_with_pocket(), &["t-six"]);
        let total = paths[0].total as usize;
        assert_eq!(paths[0].done, 0);
        assert!(paths.iter().all(|r| r.total as usize == total));
        assert_eq!(paths.last().unwrap().done as usize, total);
        assert!(paths.windows(2).all(|w| w[1].done == w[0].done + 1));
        assert_eq!(note_of(&built), format!("Cleared down to the part in {total} levels, each to its edge: there is no finishing pass along the walls."));
        // Over two tools, the levels of both, each said once.
        let (built, paths) = paths_of(&pocket_with_fillet(), &["t-six", "t-endmill"]);
        let total = paths[0].total as usize;
        assert_eq!(paths[0].done, 0);
        assert_eq!(paths.last().unwrap().done as usize, total);
        assert!(paths.windows(2).all(|w| w[1].done > w[0].done && w[1].total == w[0].total));
        assert_eq!(note_of(&built), "Cleared down to the part in 3 levels of \"Ø6 end mill\" and 7 of \"Ø3.175×22 1F Downcut\", each to its edge: there is no finishing pass along the walls.");
        // Its levels with nothing left for it are counted too, done at once.
        assert_eq!(total, 3 + 11);
    }

    /// The file of `p`'s pocket down to `part`, with `at` at hand, built
    /// and simulated alone: no problem, nothing cut into the part, at
    /// least `allowance` left on it, and the tool's centre never off the
    /// stock by less than its radius `radius`.
    fn checked(what: &str, p: &Project, at: &Parts, part: &[Triangle], radius: f64, allowance: f64) -> Preview {
        let alone = preview_given(p, "p", Part::Pocket, at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let found = held(&alone.map, &map_of(p, part), radius, allowance);
        assert!(found.cells > 500, "{what}");
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(found.least > allowance - 0.06, "{what}: only {} left", found.least);
        let (w, h) = p.design.as_ref().unwrap().placed_size();
        for (x, y) in centres_of(&alone.built.gcode) {
            assert!(x > radius - 1e-3 && x < w - radius + 1e-3 && y > radius - 1e-3 && y < h - radius + 1e-3, "{what}: the tool at {x}, {y}");
        }
        alone
    }

    /// Where the tool's centre is at the end of each move that cuts.
    fn centres_of(gcode: &str) -> Vec<(f64, f64)> {
        let (mut x, mut y) = (f64::NAN, f64::NAN);
        let mut out = Vec::new();
        for line in gcode.lines() {
            let word = |c: char| line.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|n| n.parse::<f64>().ok()));
            x = word('X').unwrap_or(x);
            y = word('Y').unwrap_or(y);
            let cuts = ["G1 ", "G2 ", "G3 "].iter().any(|g| line.starts_with(g));
            if cuts && x.is_finite() && y.is_finite() {
                out.push((x, y));
            }
        }
        out
    }

    /// The tool starts where all it stands over is cleared: at its level
    /// above where it swept that, else at the deepest level over which a
    /// tool before it swept it, else at the start. If this fails, a tool
    /// is fed down through standing material from the level above it.
    #[test]
    fn a_tool_starts_where_all_it_stands_over_is_cleared() {
        use crate::geom::fixtures::rect;
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| vec![Region::new(rect(x0, y0, x1, y1))];
        // Its centre over 10..20, a tool of radius 3 over 7..23.
        let to = square(10.0, 10.0, 20.0, 20.0);
        let wide = square(5.0, 5.0, 25.0, 25.0);
        let narrow = square(9.0, 9.0, 21.0, 21.0);
        let above = [1.0, 2.0, 3.0];
        let none: Vec<(f64, &[Region])> = Vec::new();
        // Swept wide at the level just above: there.
        let own = vec![(1.0, &wide[..]), (2.0, &wide[..]), (3.0, &wide[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &none, 0.5), 3.0);
        // Swept narrow at the level above, and wide two above: there.
        let own = vec![(1.0, &wide[..]), (2.0, &wide[..]), (3.0, &narrow[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &none, 0.5), 2.0);
        // Swept nowhere wide enough: from the start.
        let own = vec![(1.0, &narrow[..]), (2.0, &narrow[..]), (3.0, &narrow[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &none, 0.5), 0.5);
        // A tool before it swept it wide at 2.4: from 2, the deepest of
        // its levels at or above that; and at 3.5, from 3.
        let own: Vec<(f64, &[Region])> = vec![(1.0, &narrow[..]), (2.0, &[][..]), (3.0, &narrow[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &[(2.4, &wide[..])], 0.5), 2.0);
        assert_eq!(start_over(&to, 3.0, &above, &own, &[(3.5, &wide[..])], 0.5), 3.0);
        // What the tool swept and what one before it swept, together.
        let left = square(5.0, 5.0, 15.0, 25.0);
        let right = square(15.0, 5.0, 25.0, 25.0);
        let own: Vec<(f64, &[Region])> = vec![(1.0, &[][..]), (2.0, &[][..]), (3.0, &left[..])];
        assert_eq!(start_over(&to, 3.0, &above, &own, &[(3.0, &right[..])], 0.5), 3.0);
        // At its first level, from the start.
        assert_eq!(start_over(&to, 3.0, &[], &[], &none, 0.5), 0.5);
        // Where it stands over nothing worth the name, from the start,
        // whatever it swept above.
        let speck = square(10.0, 10.0, 10.01, 10.01);
        let own = vec![(1.0, &wide[..]), (2.0, &wide[..]), (3.0, &wide[..])];
        assert_eq!(start_over(&speck, 0.01, &above, &own, &none, 0.5), 0.5);
        assert_eq!(start_over(&[], 3.0, &above, &own, &none, 0.5), 0.5);
    }

    /// Set to what is left, a tool also starts at a level above where
    /// the stock holds nothing higher over all it stands over that is not
    /// swept, and where none such is, on the highest material there, never
    /// on the level; it says over what the stock was counted on. If this
    /// fails, a tool comes down fast into material an earlier step left,
    /// or feeds through air from the start.
    #[test]
    fn set_to_what_is_left_a_tool_starts_on_the_stock() {
        use crate::geom::fixtures::rect;
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| vec![Region::new(rect(x0, y0, x1, y1))];
        // Cells whose middles lie in the box, cut down to `z`.
        let cut = |map: &mut HeightMap, [x0, y0, x1, y1]: [f64; 4], z: f32| {
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if x > x0 && x < x1 && y > y0 && y < y1 {
                        map.z[iy * map.nx + ix] = z;
                    }
                }
            }
        };
        let to = square(10.0, 10.0, 20.0, 20.0);
        let above = [1.0, 2.0, 3.0];
        let none: Vec<(f64, &[Region])> = Vec::new();
        let mut stock = HeightMap::new(40.0, 30.0, 0.1);
        cut(&mut stock, [5.0, 5.0, 25.0, 25.0], -2.0);
        let on = Some((&stock, 4.0));
        // Down to 2 all over: from 2.
        let (start, counted) = start_on(&to, 3.0, &above, &none, &none, 0.0, on);
        assert_eq!(start, 2.0);
        // All the tool stands over, its corners round.
        let over = total_area(&offset(&to, 3.0 - STANDS_WITHIN));
        assert!((total_area(&counted.unwrap()) - over).abs() < 1e-6);
        // A post left standing up to 1: from 1.
        cut(&mut stock, [14.0, 14.0, 16.0, 16.0], -1.0);
        let on = Some((&stock, 4.0));
        assert_eq!(start_on(&to, 3.0, &above, &none, &none, 0.0, on).0, 1.0);
        // Swept by the tool itself at 3: from 2 again, the post not
        // counted on.
        let post = square(13.5, 13.5, 16.5, 16.5);
        let own: Vec<(f64, &[Region])> = vec![(1.0, &[][..]), (2.0, &[][..]), (3.0, &post[..])];
        let (start, counted) = start_on(&to, 3.0, &above, &own, &none, 0.0, on);
        assert_eq!(start, 2.0);
        assert!((total_area(&counted.unwrap()) - (over - 9.0)).abs() < 0.01);
        // Swept all over at 3 by a tool before it: from 3, the stock not
        // counted on.
        let wide = square(5.0, 5.0, 25.0, 25.0);
        assert_eq!(start_on(&to, 3.0, &above, &none, &[(3.0, &wide[..])], 0.0, on), (3.0, None));
        // At its first level, on the highest material, a hair above it.
        let mut low = HeightMap::new(40.0, 30.0, 0.1);
        cut(&mut low, [5.0, 5.0, 25.0, 25.0], -1.537);
        let (start, counted) = start_on(&to, 3.0, &[], &[], &none, 0.5, Some((&low, 4.0)));
        assert_eq!(start, 1.53);
        assert!(counted.is_some());
        // Never on the level itself.
        assert_eq!(start_on(&to, 3.0, &[], &[], &none, 0.5, Some((&low, 1.55))).0, 1.5);
        // Higher than the start: from the start, nothing counted on.
        assert_eq!(start_on(&to, 3.0, &[], &[], &none, 1.6, Some((&low, 4.0))), (1.6, None));
        let fresh = HeightMap::new(40.0, 30.0, 0.1);
        assert_eq!(start_on(&to, 3.0, &above, &none, &none, 0.5, Some((&fresh, 4.0))), (0.5, None));
        // Without the stock, as without it.
        assert_eq!(start_on(&to, 3.0, &above, &own, &none, 0.5, None), (start_over(&to, 3.0, &above, &own, &none, 0.5), None));
    }

    /// On cells coarser than a small tool, what it stands over may hold
    /// no cell's middle: nothing is known of the wood there, and it is
    /// not counted as gone, at a level above or on the highest. If this
    /// fails, a small tool comes down fast over wood nobody measured.
    #[test]
    fn set_to_what_is_left_wood_no_cell_measures_is_not_gone() {
        use crate::geom::fixtures::rect;
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| vec![Region::new(rect(x0, y0, x1, y1))];
        let none: Vec<(f64, &[Region])> = Vec::new();
        // Cells of 0.35 mm, the stock standing whole; a tool of 0.5 mm
        // with its centre on a corner of four cells, 0.247 from their
        // middles: all it stands over is 0.23 round.
        let mut stock = HeightMap::new(40.0, 30.0, 0.35);
        let corner = 30.0 * 0.35;
        let to = square(corner - 0.001, corner - 0.001, corner + 0.001, corner + 0.001);
        assert_eq!(crate::ops::rest::highest(&stock, &offset(&to, 0.25 - STANDS_WITHIN)), None);
        assert_eq!(start_on(&to, 0.25, &[1.0, 2.0], &none, &none, 0.5, Some((&stock, 3.0))), (0.5, None));
        // Over a cell's middle, its height is asked: cut to 2, from 2.
        let to = square(corner + 0.174, corner + 0.174, corner + 0.176, corner + 0.176);
        stock.z.iter_mut().for_each(|z| *z = -2.0);
        assert_eq!(start_on(&to, 0.25, &[1.0, 2.0], &none, &none, 0.5, Some((&stock, 3.0))).0, 2.0);
    }

    /// The stock's heights over an area, cut out and laid on a board of
    /// other cells, lower it where the area is and nowhere else. If this
    /// fails, the file of a pocket down to the part set to what is left,
    /// run by itself, starts from another stock than the one it was made
    /// on.
    #[test]
    fn the_stock_cut_out_over_an_area_is_laid_on_another_grid() {
        use crate::geom::fixtures::rect;
        let mut stock = HeightMap::new(40.0, 30.0, 0.1);
        for iy in 0..stock.ny {
            for ix in 0..stock.nx {
                let [x, y] = stock.centre(ix, iy);
                if x > 5.0 && x < 15.0 && y > 5.0 && y < 15.0 {
                    stock.z[iy * stock.nx + ix] = -2.0;
                }
            }
        }
        let area = vec![Region::new(rect(4.0, 4.0, 12.0, 16.0))];
        assert_eq!(Heights::of(&HeightMap::new(40.0, 30.0, 0.1), &area), None, "nothing is gone");
        let heights = Heights::of(&stock, &area).unwrap();
        let gone = Gone::as_left(heights);
        let mut board = HeightMap::new(40.0, 30.0, 0.07);
        gone.clear(&mut board);
        for iy in 0..board.ny {
            for ix in 0..board.nx {
                let [x, y] = board.centre(ix, iy);
                let inside = |x0: f64, y0: f64, x1: f64, y1: f64, by: f64| x > x0 + by && x < x1 - by && y > y0 + by && y < y1 - by;
                let z = board.at(ix, iy);
                // Within a cell of either grid of an edge, either.
                if inside(5.0, 5.0, 12.0, 15.0, 0.1) {
                    assert_eq!(z, -2.0, "{x} {y}");
                } else if !inside(5.0, 5.0, 12.0, 15.0, -0.1) {
                    assert_eq!(z, 0.0, "{x} {y}");
                }
            }
        }
        // A piece at the stock's edge and running past it, on either
        // side: what lies on the board is lowered, and nothing more.
        for origin in [[37.5, 27.5], [-1.0, -1.0]] {
            let piece = Heights { cell: 0.1, origin, nx: 50, z: vec![-1.0; 50 * 50] };
            let mut board = HeightMap::new(40.0, 30.0, 0.07);
            piece.lower(&mut board);
            let lowered = board.z.iter().filter(|&&z| z == -1.0).count() as f64 * 0.07 * 0.07;
            assert!((lowered - 2.5 * 2.5).abs() < 0.5 || (lowered - 4.0 * 4.0).abs() < 0.8, "{origin:?}: {lowered}");
        }
    }

    /// A shape of the pocket that is no part's outline, or of a part no
    /// longer in the project, is left out in words, and a pocket with
    /// nothing to clear down to is refused in words: if this fails, a
    /// shape is skipped, or no file is made, with nothing said. A step
    /// with such a shape is refused before, by its shapes; this holds the
    /// words of the plan should one come through.
    #[test]
    fn a_shape_that_is_no_outline_is_left_out_in_words() {
        use crate::model::fixtures::plate_with_pocket;
        let (mut p, at) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        let outline = p.steps[0].region_ids[0];
        // The part's pocket as a shape of its own, an area at its floor.
        let area = 999;
        let design = p.design.as_mut().unwrap();
        let shape = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
        let mut feature = shape.feature.clone().unwrap();
        (feature.kind, feature.key, feature.floor) = (FeatureKind::Area, "area@pocket".into(), 6.0);
        feature.areas = Vec::new();
        design.regions.push(crate::project::DesignRegion {
            id: area,
            outer: crate::geom::fixtures::rect(25.0, 23.0, 45.0, 37.0),
            holes: vec![],
            feature: Some(feature),
            ..shape
        });
        let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
        let tm = to(0.0);
        let plan = |p: &Project, shapes: &[u32]| {
            let cuts: Vec<_> = shapes.iter().map(|&id| crate::heights::ShapeCut { shape: id, ..cuts[0].clone() }).collect();
            down_to_the_part_plan(p, &p.steps[0], &cuts, &at, &tm).map(|(_, _, said)| said)
        };
        assert_eq!(
            plan(&p, &[outline, area]).unwrap(),
            [format!("Shape {area} is neither a part's outline nor a sloped or curved face of one, so there is no part to clear down to. It is left out.")]
        );
        assert_eq!(
            plan(&p, &[area]).unwrap_err(),
            [format!("Shape {area} is neither a part's outline nor a sloped or curved face of one, so there is no part to clear down to.")]
        );
        assert_eq!(plan(&p, &[]).unwrap_err(), ["Choose a part's outline to clear down to the part."]);
        // An outline whose part is gone from the project.
        let mut gone = p.clone();
        let design = gone.design.as_mut().unwrap();
        let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
        other.id = 998;
        other.feature.as_mut().unwrap().model = 7;
        design.regions.push(other);
        assert_eq!(
            plan(&gone, &[outline, 998]).unwrap(),
            ["Shape 998 is the outline of a part that is no longer in the project. It is left out."]
        );
        // Through the build, such a step is refused by its shapes.
        p.steps[0].region_ids.push(area);
        assert!(build_given(&p, "p", Part::Pocket, None, None, &at).is_err());
    }

    /// The raster pattern clears down to the part as safely as rings do.
    #[test]
    fn the_raster_pattern_clears_down_to_the_part_safely() {
        use crate::model::fixtures::{drafted_pocket, hill, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("drafted", drafted_pocket()), ("hill", hill(30.0, 24))] {
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                let (mut p, at) = down(&part, 12.0, tools, to(0.0));
                if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
                    *pattern = Pattern::Raster;
                }
                let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
                let raster = checked(&format!("{name}, {tools:?}"), &p, &at, &part, smallest / 2.0, 0.0);
                assert_eq!(raster.built.stats.tool_changes as usize, tools.len(), "{name}");
            }
        }
    }

    /// However a part is turned, a pocket down to it is told of no rapid
    /// move through the stock, in rows or in rings. Its levels' areas lie
    /// up to a hundredth apart along one wall, and the file and the
    /// simulation's arcs round off as much: where the bit comes down
    /// beside the wall of the level above it touches it by that, and not
    /// more. The first places are ones where that was said; the rest go
    /// round in steps of 15 degrees. If this fails, files that are right
    /// are said not to be run.
    #[test]
    fn a_pocket_down_to_a_turned_part_is_told_of_no_rapid_through_the_stock() {
        use crate::model::fixtures::{rebate, slot_under_a_shelf};
        let (slot, rebate) = (slot_under_a_shelf(true), rebate());
        let (rings, rows) = (Pattern::Offset, Pattern::Raster);
        let mut cases = vec![
            ("slot", &slot, 45.0, [28.0, 24.0], rows),
            ("slot", &slot, 60.0, [37.0, 33.0], rows),
            ("slot", &slot, 150.0, [46.0, 24.0], rows),
            ("slot", &slot, 330.0, [37.0, 33.0], rows),
        ];
        for step in 0..24 {
            for (name, part) in [("slot", &slot), ("rebate", &rebate)] {
                for at in [[28.0, 24.0], [35.411, 31.216]] {
                    for pattern in [rows, rings] {
                        cases.push((name, part, 15.0 * step as f64, at, pattern));
                    }
                }
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let said = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
                scope.spawn(|| {
                    while let Some(&(name, part, turn, place, pattern)) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let (mut p, at) = down_placed(part, placing(turn, place), 12.0, &["t-six"], to(0.0));
                        let design = p.design.as_mut().unwrap();
                        (design.width, design.height) = (110.0, 110.0);
                        if let Task::Pocket { pattern: its, .. } = &mut p.steps[0].task {
                            *its = pattern;
                        }
                        let problems = preview_given(&p, "p", Part::Pocket, &at).unwrap().problems;
                        if !problems.is_empty() {
                            said.lock().unwrap().push(format!("{name} turned {turn} at {place:?}, {pattern:?}: {problems:?}"));
                        }
                    }
                });
            }
        });
        assert_eq!(said.into_inner().unwrap(), [""; 0]);
    }

    /// As [`checked`] for a part with upright walls that do not lie
    /// along the grid, where a cell with the wall in it has the part's
    /// top and the floor's stock: no problem, nothing cut into the
    /// part, no more left over it than a level where the tool reaches,
    /// and the tool's centre on the stock.
    fn checked_round(what: &str, p: &Project, at: &Parts, part: &[Triangle]) -> Preview {
        let alone = preview_given(p, "p", Part::Pocket, at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let found = held(&alone.map, &map_of(p, part), 3.0, 0.0);
        assert!(found.cells > 500, "{what}");
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(found.most < 2.15, "{what}: {} left above what the tool reaches", found.most);
        let (w, h) = p.design.as_ref().unwrap().placed_size();
        for (x, y) in centres_of(&alone.built.gcode) {
            assert!(x > 3.0 - 1e-3 && x < w - 3.0 + 1e-3 && y > 3.0 - 1e-3 && y < h - 3.0 + 1e-3, "{what}: the tool at {x}, {y}");
        }
        alone
    }

    /// A disc 30 across and 10 high; a round plate with a counterbore;
    /// a cone's lower part, 30 across at its foot and 20 at its top, 8
    /// high; and a plate 40 by 30 with corners rounded by 8 and a round
    /// hollow down to height 6. None fills the corners of its box.
    fn round_parts() -> Vec<(&'static str, Vec<Triangle>)> {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{band, cap, cap_down, counterbore};
        let disc = circle(15.0, 15.0, 15.0, 64);
        let mut cylinder = band(&disc, 10.0, &disc, 0.0);
        cylinder.extend(cap(&disc, 10.0));
        cylinder.extend(cap_down(&disc, 0.0));
        let (foot, top) = (circle(0.0, 0.0, 15.0, 48), circle(0.0, 0.0, 10.0, 48));
        let mut cone = band(&top, 8.0, &foot, 0.0);
        cone.extend(cap(&top, 8.0));
        cone.extend(cap_down(&foot, 0.0));
        // Twelve points to a corner, 48 in all, as the hollow has.
        let rounded: Vec<crate::geom::Point> = [[32.0, 22.0], [8.0, 22.0], [8.0, 8.0], [32.0, 8.0]]
            .iter()
            .enumerate()
            .flat_map(|(corner, &[cx, cy])| {
                (0..12).map(move |i| {
                    let a = (corner as f64 * 90.0 + i as f64 * 90.0 / 11.0).to_radians();
                    [cx + 8.0 * a.cos(), cy + 8.0 * a.sin()]
                })
            })
            .collect();
        let hollow = circle(20.0, 15.0, 9.0, 48);
        let mut plate = band(&rounded, 10.0, &rounded, 0.0);
        plate.extend(cap_down(&rounded, 0.0));
        plate.extend(band(&rounded, 10.0, &hollow, 10.0));
        plate.extend(band(&hollow, 10.0, &hollow, 6.0));
        plate.extend(cap(&hollow, 6.0));
        vec![("cylinder", cylinder), ("counterbore", counterbore(false)), ("cone", cone), ("rounded plate", plate)]
    }

    /// A pocket down to a round part turned by a third of a turn has
    /// its file. A round part fills no corner of the box round it, and
    /// was taken for one placed elsewhere whenever it was turned off
    /// the square: if this fails, it is refused with "Place it again",
    /// which placing it again does not mend.
    #[test]
    fn a_pocket_down_to_a_round_part_turned_off_the_square_has_its_file() {
        use crate::model::fixtures::counterbore;
        let part = counterbore(false);
        let (mut p, at) = down_placed(&part, placing(30.0, [28.0, 24.0]), 12.0, &["t-six"], to(0.0));
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = (110.0, 110.0);
        checked_round("counterbore turned 30", &p, &at, &part);
        // Handed over for where it lay before it was moved, it is still
        // refused, and said to lie elsewhere.
        let mut moved = p.clone();
        moved.design.as_mut().unwrap().models[0].at = [30.0, 24.0];
        let said = build_given(&moved, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(
            said,
            ["\"part.step\" does not match its place in the project: its lowest corner is at 28, 24, 0 mm here and at 30, 24, 0 mm in the project. Place it again."]
        );
        // And so is one whose size in the project is stale.
        let mut stale = p.clone();
        stale.design.as_mut().unwrap().models[0].size = [40.0, 38.0, 10.0];
        let said = build_given(&stale, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(
            said,
            ["\"part.step\" does not match its place in the project: it is 40 by 40 by 10 mm here and 40 by 38 by 10 mm in the project. Place it again."]
        );
    }

    /// However a round part is turned and wherever it lies, a pocket
    /// down to it has its file, in rows and in rings: the simulation
    /// says no problem of it, nothing is cut into the part, and the
    /// tool stays on the stock. The turns are not all steps of 15
    /// degrees, and go both ways round. If this fails, a round part
    /// turned is refused, or is cut where it does not lie.
    #[test]
    fn a_pocket_down_to_a_round_part_is_cut_safely_however_it_is_turned() {
        let parts = round_parts();
        let (rings, rows) = (Pattern::Offset, Pattern::Raster);
        let turns = [0.0, 7.0, 22.5, 33.3, 45.0, 61.7, 90.0, 100.0, 137.5, 180.0, 200.0, 222.2, 271.0, 301.3, 359.0, -17.9, -123.4];
        let mut cases = Vec::new();
        for (name, part) in &parts {
            for (i, &turn) in turns.iter().enumerate() {
                for (j, at) in [[28.0, 24.0], [35.411, 31.216]].into_iter().enumerate() {
                    cases.push((*name, part, turn, at, if (i + j) % 2 == 0 { rows } else { rings }));
                }
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let said = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
                scope.spawn(|| {
                    while let Some(&(name, part, turn, place, pattern)) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let what = format!("{name} turned {turn} at {place:?}, {pattern:?}");
                        let run = std::panic::catch_unwind(|| {
                            let (mut p, at) = down_placed(part, placing(turn, place), 12.0, &["t-six"], to(0.0));
                            let design = p.design.as_mut().unwrap();
                            (design.width, design.height) = (110.0, 110.0);
                            if let Task::Pocket { pattern: its, .. } = &mut p.steps[0].task {
                                *its = pattern;
                            }
                            checked_round(&what, &p, &at, part);
                        });
                        if let Err(why) = run {
                            let why = why.downcast_ref::<String>().cloned().unwrap_or_else(|| what.clone());
                            said.lock().unwrap().push(why);
                        }
                    }
                });
            }
        });
        assert_eq!(said.into_inner().unwrap(), [""; 0]);
    }

    /// A pocket started below the surface is clean alone, where the
    /// material above its start is taken as gone, and in the list with
    /// nothing cut above it the simulation says it runs into material.
    #[test]
    fn a_pocket_started_below_the_surface() {
        use crate::model::fixtures::drafted_pocket;
        let part = drafted_pocket();
        let (p, at) = down(&part, 12.0, &["t-six", "t-endmill"], ToModel { start: 3.0, ..to(0.0) });
        let alone = checked("alone", &p, &at, &part, 3.175 / 2.0, 0.0);
        // Alone, the material above its start is taken as gone over its
        // first level's area, and not over the part, whose top stands
        // above the start.
        let _ = alone;
        let mut maps = Maps::default();
        maps.keep(map_of(&p, &part)).unwrap();
        let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
        let problems: Vec<String> = t.steps[0].problems.iter().map(|q| q.message.clone()).collect();
        assert!(!problems.is_empty(), "nothing said of the material above the start");
        assert!(problems.iter().all(|q| q == "a rapid move goes through the stock"), "{problems:?}");
    }

    /// The helix the setup asks for goes down inside each level's area
    /// and above what is cleared: the file simulates with no problem,
    /// cuts nothing into the part, and goes down round arcs.
    #[test]
    fn the_helix_goes_down_inside_each_level() {
        use crate::model::fixtures::{drafted_pocket, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("drafted", drafted_pocket())] {
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                for start in [0.0, 1.5] {
                    let what = format!("{name}, {tools:?}, from {start}");
                    let (mut p, at) = down(&part, 12.0, tools, ToModel { start, ..to(0.0) });
                    p.setup.helix = true;
                    if let Some(setup) = &mut p.steps[0].setup {
                        setup.helix = true;
                    }
                    let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
                    let helix = checked(&what, &p, &at, &part, smallest / 2.0, 0.0);
                    assert!(helices_in(&helix.built.gcode) > 0, "{what}");
                    // And in the list, checked against the part.
                    let mut maps = Maps::default();
                    maps.keep(map_of(&p, &part)).unwrap();
                    let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
                    if start == 0.0 {
                        assert_eq!(t.steps[0].problems, [], "{what}");
                    }
                    assert_eq!(t.models[0].tied, None, "{what}: the pocket cuts into the part");
                    p.setup.helix = false;
                    if let Some(setup) = &mut p.steps[0].setup {
                        setup.helix = false;
                    }
                    let plain = preview_given(&p, "p", Part::Pocket, &at).unwrap();
                    assert!(helices_in(&helix.built.gcode) > helices_in(&plain.built.gcode), "{what}");
                }
            }
        }
    }

    /// A narrow tool listed before a wide one clears it all, and the wide
    /// one is left out with a warning.
    #[test]
    fn a_narrow_tool_listed_first_leaves_the_wide_one_nothing() {
        use crate::model::fixtures::plate_with_pocket;
        let part = plate_with_pocket();
        let (p, at) = down(&part, 12.0, &["t-endmill", "t-six"], to(0.0));
        let built = checked("narrow first", &p, &at, &part, 3.175 / 2.0, 0.0);
        assert_eq!(built.built.stats.tool_changes, 1);
        assert!(
            built.built.warnings.iter().any(|w| w.starts_with("\"Ø6 end mill\" finds nothing left to cut") && w.ends_with("Put larger tools first.")),
            "{:?}",
            built.built.warnings
        );
    }

    /// A pocket down to the part with `tools` on two parts' outlines: a
    /// plate with a pocket at 15, 15 and a drafted pocket at 75, 15, on
    /// a stock 135 wide; and both parts at hand.
    fn two_parts(tools: &[&str]) -> (Project, Parts) {
        use crate::model::fixtures::{drafted_pocket, plate_with_pocket};
        let (mut p, _) = down(&plate_with_pocket(), 12.0, tools, to(0.0));
        let second = crate::project::PlacedModel { id: 2, ..placing(0.0, [75.0, 15.0]) };
        let found = crate::features::features(&drafted_pocket(), &second).unwrap();
        let (low, high) = crate::model::extent(&drafted_pocket()).unwrap();
        let second = crate::project::PlacedModel { size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]], ..second };
        let design = p.design.as_mut().unwrap();
        design.width = 135.0;
        design.models.push(second.clone());
        for (i, shape) in found.iter().enumerate() {
            let id = 200 + i as u32;
            design.regions.push(crate::project::DesignRegion {
                id,
                color: None,
                layer: 1,
                outer: shape.region.outer.clone(),
                holes: shape.region.holes.clone(),
                open: false,
                feature: Some(shape.feature.clone()),
            });
            if shape.feature.kind == FeatureKind::Outline {
                p.steps[0].region_ids.push(id);
            }
        }
        p.validate().unwrap();
        let both = at_hand(&p, &plate_with_pocket()).with(2, Rc::new(crate::parts::placed(&drafted_pocket(), &second)));
        (p, both)
    }

    /// Two parts' outlines in one step are each cleared down to, neither
    /// into the other.
    #[test]
    fn two_parts_in_one_step_are_each_cleared_down_to() {
        use crate::model::fixtures::{drafted_pocket, plate_with_pocket};
        let (p, both) = two_parts(&["t-six", "t-endmill"]);
        let built = preview_given(&p, "p", Part::Pocket, &both).unwrap();
        assert_eq!(built.problems, []);
        for (model, part) in [(0, plate_with_pocket()), (1, drafted_pocket())] {
            let grid = Grid::of(&p).unwrap();
            let map = ModelMap::new(&part, &p.design.as_ref().unwrap().models[model], grid, p.base.thickness).unwrap();
            let found = held(&built.map, &map, 3.175 / 2.0, 0.0);
            assert!(found.cut < 0.05 && found.least > -0.06, "part {model}: cut {}, least {}", found.cut, found.least);
            assert!(found.most < 2.0 + 0.15, "part {model}: {} left", found.most);
        }
        // Without the second part at hand, it is refused.
        let missing = build_given(&p, "p", Part::Pocket, None, None, &at_hand(&p, &plate_with_pocket())).unwrap_err();
        assert_eq!(missing, ["The file of \"part.step\" is not read here: bring it, and generate again."]);
    }

    /// A part lifted off the stock's bottom is cleared down to, its
    /// own bottom keeping the tabs' thickness.
    #[test]
    fn a_lifted_part_is_cleared_down_to() {
        use crate::model::fixtures::{hill, pocket_with_fillet};
        for (name, part) in [("fillet", pocket_with_fillet()), ("hill", hill(30.0, 24))] {
            let lifted = crate::project::PlacedModel { lift: 1.5, ..placing(0.0, [15.0, 15.0]) };
            let (p, at) = down_placed(&part, lifted, 12.0, &["t-six", "t-endmill"], to(0.0));
            let built = checked(name, &p, &at, &part, 3.175 / 2.0, 0.0);
            // Never down to the part's own bottom, 1.5 over the stock's.
            let deepest = built.built.gcode.lines().filter_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok())).fold(0.0, f64::min);
            let skin = Setup::of(&p, &p.steps[0]).tab_thickness;
            assert!(deepest >= -(12.0 - 1.5 - skin) - 1e-3, "{name}: down to {deepest}");
        }
    }

    /// A rebate open to three sides, its waste round the part a ring
    /// that runs on down into the rebate, cleared by two tools.
    #[test]
    fn a_rebate_is_cleared_down_to_by_two_tools() {
        use crate::model::fixtures::rebate;
        let part = rebate();
        for margin in [3.5, 6.0] {
            let (mut p, at) = down(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
            tie_of(&mut p, "p").margin = margin;
            let built = checked(&format!("margin {margin}"), &p, &at, &part, 3.175 / 2.0, 0.0);
            assert_eq!(built.built.stats.tool_changes, 2);
            let found = held(&built.map, &map_of(&p, &part), 3.175 / 2.0, 0.0);
            assert!(found.most < 0.62 + 0.15, "margin {margin}: {} left", found.most);
        }
    }

    /// Where the waste round the part runs off the stock, it is cut
    /// only within the stock.
    #[test]
    fn the_waste_round_the_part_is_clipped_to_the_stock() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (p, at) = down_placed(&part, placing(0.0, [2.0, 15.0]), 12.0, &["t-six", "t-endmill"], to(0.0));
        assert!(tie_of(&mut p.clone(), "p").margin > 2.0);
        checked("at the edge", &p, &at, &part, 3.175 / 2.0, 0.0);
    }

    /// The kept file is made again when a number of the pocket down to
    /// the part changes, and only then.
    #[test]
    fn a_change_of_its_numbers_makes_it_again() {
        use crate::model::fixtures::plate_with_pocket;
        use crate::timeline::{timeline_given, Cache};
        let (p, at) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        let mut cache = Cache::default();
        timeline_given(&p, &mut cache, None, &at).unwrap();
        timeline_given(&p, &mut cache, None, &at).unwrap();
        assert_eq!(cache.redone, 0);
        for change in [to(0.3), ToModel { start: 1.0, ..to(0.0) }, ToModel { deepest: Some(3.0), ..to(0.0) }] {
            let mut q = p.clone();
            tie_of(&mut q, "p").to_model = Some(change.clone());
            timeline_given(&q, &mut cache, None, &at).unwrap();
            assert_eq!(cache.redone, 1, "{change:?}");
        }
    }

    /// A part not at hand is refused.
    #[test]
    fn what_it_refuses() {
        use crate::model::fixtures::plate_with_pocket;
        let (p, _) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        assert_eq!(
            build_given(&p, "p", Part::Pocket, None, None, &Parts::none()).unwrap_err(),
            ["The file of \"part.step\" is not read here: bring it, and generate again."]
        );
        // A part whose size in the project has gone stale is said not to
        // match, and how: bringing its file again would not help.
        let (mut p, at) = down(&plate_with_pocket(), 12.0, &["t-six"], to(0.0));
        p.design.as_mut().unwrap().models[0].size = [30.0, 40.0, 10.0];
        assert_eq!(
            build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err(),
            ["\"part.step\" does not match its place in the project: it is 40 by 30 by 10 mm here and 30 by 40 by 10 mm in the project. Place it again."]
        );
    }

    /// `p`, its pocket named "Wide", with a second step after it on the
    /// same outline with the narrow end mill alone, set to clear only
    /// what is left or not; both cut in `pattern`.
    pub(crate) fn then_narrow(p: &Project, rest: bool, pattern: Pattern) -> Project {
        let mut q = p.clone();
        q.steps[0].name = "Wide".into();
        let mut second = q.steps[0].clone();
        second.id = "q".into();
        second.name = "Narrow".into();
        if let Task::Pocket { clearing_tool_ids, rest: left, .. } = &mut second.task {
            *clearing_tool_ids = vec!["t-endmill".into()];
            *left = rest;
        }
        q.steps.push(second);
        for step in &mut q.steps {
            if let Task::Pocket { pattern: its, .. } = &mut step.task {
                *its = pattern;
            }
        }
        q.validate().unwrap();
        q
    }

    /// The list taken through `q` with `part` checked: no step has an
    /// error or a problem, and nothing is cut into the part.
    fn listed_clean(what: &str, q: &Project, part: &[Triangle], at: &Parts) -> crate::timeline::Timeline {
        let mut maps = Maps::default();
        maps.keep(map_of(q, part)).unwrap();
        let t = crate::timeline::timeline_given(q, &mut crate::timeline::Cache::default(), Some(&maps), at).unwrap();
        for step in &t.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{what}: {}", step.step_id);
            assert_eq!(step.problems, [], "{what}: {}", step.step_id);
        }
        assert_eq!(t.models[0].tied, None, "{what}: the pocket cuts into the part");
        t
    }

    /// The file of `step` as the list made it.
    fn listed(t: &crate::timeline::Timeline, step: &str) -> Built {
        let went = t.steps.iter().find(|s| s.step_id == step).unwrap();
        went.part.as_ref().unwrap().as_ref().clone().unwrap()
    }

    /// `built` run on a copy of `stock`: the stock after it, and what
    /// the simulation found.
    fn run_on(stock: &HeightMap, built: &Built) -> (HeightMap, Vec<crate::sim::SimProblem>, crate::sim::Feeding) {
        let mut map = stock.clone();
        let tools: HashMap<u32, Tool> = built.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
        let thickness = built.stock.thickness + built.stock.through;
        let (problems, feeding) = crate::sim::simulate_segments_timed(&mut map, &built.interpreted.segments, &tools, thickness);
        (map, problems, feeding)
    }

    const AFTER_WIDE: &str = "Run this after \"Wide\" is done: it takes away material this file counts on being gone.";

    /// A narrow end mill set to clear only what is left, after a wide
    /// one down to the part on the same outline, on parts with a fillet,
    /// drafted walls and a hill, in rings and in rows: neither file has a
    /// problem in the list, nor the narrow one's run by itself, which
    /// names the wide step; the narrow one takes less than half the time
    /// it takes set to clear everything, cuts nothing into the part,
    /// leaves no more on it than that one does but for what is thinner
    /// than two cells, and cuts only near where it takes material off.
    /// If this fails, a pocket down to the part set to what is left goes
    /// through material it takes for gone, over what is gone, or leaves
    /// what it should take.
    ///
    /// The cases of [`cases::only_what_is_left_is_cleared_after_a_wide_step`],
    /// a test each: the parts, the patterns, in that order.
    fn only_what_is_left_after_a_wide_step(name: &str, part: &[Triangle], pattern: Pattern) {
        let radius = 3.175 / 2.0;
        let what = format!("{name}, {pattern:?}");
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        let rest = then_narrow(&p, true, pattern);
        let plain = then_narrow(&p, false, pattern);
        let t = listed_clean(&what, &rest, &part, &at);
        listed_clean(&format!("{what}, everything"), &plain, &part, &at);
        let narrow = listed(&t, "q");
        assert_eq!(narrow.stats.tool_changes, 1, "{what}");
        assert!(narrow.notes.contains(&rest_thin(t.simulated_cell)), "{what}: {:?}", narrow.notes);
        assert!(narrow.before.contains(&AFTER_WIDE.to_string()), "{what}: {:?}", narrow.before);
        assert!(!narrow.warnings.iter().any(|w| w == REST_NOT_KNOWN), "{what}");
        // Its file run by itself.
        let alone = crate::timeline::listed_part_given(&rest, "q", &mut crate::timeline::Cache::default(), &at).unwrap().unwrap();
        assert_eq!(alone.gcode, narrow.gcode, "{what}");
        let alone = preview_built(alone);
        assert_eq!(alone.problems, [], "{what}: alone");
        // Against the same step clearing everything.
        let every = build_given(&plain, "q", Part::Pocket, None, None, &at).unwrap();
        let (now, was) = (narrow.stats.minutes, every.stats.minutes);
        eprintln!("{what}: the narrow step {now:.2} min set to what is left, {was:.2} min clearing everything");
        assert!(now < 0.5 * was, "{what}: {now:.2} min set to what is left, {was:.2} min clearing everything");
        // The stock after both, at the simulation's cells.
        let first = preview_given(&rest, "p", Part::Pocket, &at).unwrap().map;
        let (after, problems, feeding) = run_on(&first, &narrow);
        assert_eq!(problems, [], "{what}");
        let (after_every, _, feeding_every) = run_on(&first, &every);
        eprintln!(
            "{what}: in the air {:.2} of {:.2} min set to what is left, {:.2} of {:.2} clearing everything",
            feeding.air, feeding.minutes, feeding_every.air, feeding_every.minutes
        );
        let model = map_of(&rest, &part);
        let found = held(&after, &model, radius, 0.0);
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(found.least > -0.06, "{what}: {} below the part", found.least);
        let plainly = held(&after_every, &model, radius, 0.0);
        assert!(found.most < plainly.most + 0.05, "{what}: {} left, {} clearing everything", found.most, plainly.most);
        // Cell by cell, no higher than clearing everything leaves
        // it within two cells.
        let (nx, ny) = (after.nx, after.ny);
        let mut higher = 0;
        for iy in 0..ny {
            for ix in 0..nx {
                let z = after.at(ix, iy);
                let mut top = f32::NEG_INFINITY;
                for jy in iy.saturating_sub(2)..(iy + 3).min(ny) {
                    for jx in ix.saturating_sub(2)..(ix + 3).min(nx) {
                        top = top.max(after_every.at(jx, jy));
                    }
                }
                higher += usize::from(z > top + 0.05);
            }
        }
        assert_eq!(higher, 0, "{what}: {higher} cells stand higher than clearing everything leaves them");
        // Where it cuts at a feed, it takes material off near by.
        let cell = after.cell;
        let took: Vec<bool> = first.z.iter().zip(&after.z).map(|(a, b)| a - b > 0.01).collect();
        let near = ((radius + 1.0) / cell).ceil() as isize;
        let mut far = Vec::new();
        for s in narrow.interpreted.segments.iter().filter(|s| !s.rapid && s.to[2] < -0.01) {
            let (cx, cy) = ((s.to[0] / cell - 0.5).round() as isize, (s.to[1] / cell - 0.5).round() as isize);
            let any = (-near..=near).any(|dy| {
                (-near..=near).any(|dx| {
                    let (x, y) = (cx + dx, cy + dy);
                    (dx * dx + dy * dy) <= near * near
                        && x >= 0
                        && y >= 0
                        && (x as usize) < nx
                        && (y as usize) < ny
                        && took[y as usize * nx + x as usize]
                })
            });
            if !any {
                far.push(s.to);
            }
        }
        assert!(far.is_empty(), "{what}: {} moves at a feed far from what it takes off, the first at {:?}", far.len(), far.first());
    }

    /// Not given the stock, it clears all its levels as without the
    /// tick, and says the stock is not known.
    #[test]
    fn only_what_is_left_without_the_stock_clears_everything() {
        use crate::model::fixtures::pocket_with_fillet;
        let (p, at) = down(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
        let rest = then_narrow(&p, true, Pattern::Offset);
        let plain = then_narrow(&p, false, Pattern::Offset);
        let built = build_given(&rest, "q", Part::Pocket, None, None, &at).unwrap();
        assert!(built.warnings.contains(&REST_NOT_KNOWN.to_string()), "{:?}", built.warnings);
        let every = build_given(&plain, "q", Part::Pocket, None, None, &at).unwrap();
        assert_eq!(built.gcode, every.gcode);
        assert!(!every.warnings.contains(&REST_NOT_KNOWN.to_string()));
        assert_eq!(built.gone, every.gone);
    }

    /// A second step that is the first again, set to what is left, finds
    /// nothing left: no tool, no move, and it says so, with no error.
    #[test]
    fn only_what_is_left_after_the_same_step_cuts_nothing() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        p.steps[0].name = "Wide".into();
        let mut again = p.steps[0].clone();
        again.id = "q".into();
        again.name = "Again".into();
        if let Task::Pocket { rest, .. } = &mut again.task {
            *rest = true;
        }
        p.steps.push(again);
        p.validate().unwrap();
        let t = listed_clean("again", &p, &part, &at);
        let built = listed(&t, "q");
        assert!(built.program.tools.is_empty(), "{:?}", built.program.tools);
        assert!(built.interpreted.segments.iter().all(|s| s.rapid || s.to[2] >= 0.0), "it cuts");
        assert_eq!(built.stats.cutting_length, 0.0);
        assert_eq!(built.warnings, [rest_nothing_left(t.simulated_cell)]);
        assert!(!built.before.iter().any(|b| b.starts_with("Run this after")), "{:?}", built.before);
        // The tools of a step that clears everything are said not used
        // after the steps before, without asking for larger tools first.
        let mut two = p.clone();
        if let Task::Pocket { clearing_tool_ids, .. } = &mut two.steps[1].task {
            *clearing_tool_ids = vec!["t-endmill".into(), "t-six".into()];
        }
        let t = listed_clean("narrow, then wide", &two, &part, &at);
        let built = listed(&t, "q");
        assert_eq!(built.stats.tool_changes, 1);
        assert!(
            built.warnings.contains(&"\"Ø6 end mill\" finds nothing left to cut in the pocket after the steps before and the tools before it, so it is not used.".to_string()),
            "{:?}",
            built.warnings
        );
    }

    /// A round plate of radius 20, 10 thick, with a countersink from
    /// radius 9 at its top down to radius 6 at height 7, and a hole of
    /// radius 6 on down to height 2: a 6 mm end mill clears the hole
    /// whole, and leaves steps on the countersink's slope alone.
    fn countersunk() -> Vec<Triangle> {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{band, cap, cap_down};
        let n = 64;
        let (plate, rim, hole) = (circle(0.0, 0.0, 20.0, n), circle(0.0, 0.0, 9.0, n), circle(0.0, 0.0, 6.0, n));
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &rim, 10.0));
        part.extend(band(&rim, 10.0, &hole, 7.0));
        part.extend(band(&hole, 7.0, &hole, 2.0));
        part.extend(cap(&hole, 2.0));
        part.extend(cap_down(&plate, 0.0));
        part
    }

    /// A narrow end mill too short for the hole of [`countersunk`], but
    /// long enough for the steps a wide one leaves on the countersink,
    /// is refused clearing everything and used set to what is left; and
    /// the list after it finds no problem. If this fails, a tool set to
    /// what is left is held to levels it does not cut.
    #[test]
    fn only_what_is_left_holds_a_tool_to_where_it_really_cuts() {
        let part = countersunk();
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        for rest in [false, true] {
            let mut q = then_narrow(&p, rest, Pattern::Offset);
            q.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(7.0);
            let mut maps = Maps::default();
            maps.keep(map_of(&q, &part)).unwrap();
            let t = crate::timeline::timeline_given(&q, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
            let errors = &t.steps[1].errors;
            if rest {
                assert_eq!(errors, &Vec::<String>::new());
                assert_eq!(t.steps[1].problems, []);
                assert_eq!(t.models[0].tied, None, "the pocket cuts into the part");
                let built = listed(&t, "q");
                assert_eq!(built.stats.tool_changes, 1);
                let deepest = built.interpreted.segments.iter().map(|s| s.to[2]).fold(0.0, f64::min);
                assert!(deepest > -7.0, "down to {deepest}");
            } else {
                assert_eq!(
                    errors,
                    &["The cut goes 10 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 7 mm long.".to_string()]
                );
            }
        }
    }

    /// One set to what is left started below the surface is clean in
    /// the list and run by itself.
    #[test]
    fn only_what_is_left_from_a_start_below_the_surface() {
        use crate::model::fixtures::drafted_pocket;
        let part = drafted_pocket();
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        let mut q = then_narrow(&p, true, Pattern::Offset);
        tie_of(&mut q, "q").to_model = Some(ToModel { start: 3.0, deepest: Some(7.0), ..to(0.0) });
        q.validate().unwrap();
        let t = listed_clean("from 3", &q, &part, &at);
        let built = listed(&t, "q");
        assert!(built.stats.tool_changes == 1, "{:?}", built.warnings);
        let deepest = built.interpreted.segments.iter().map(|s| s.to[2]).fold(0.0, f64::min);
        assert!(deepest >= -7.0 - 1e-6, "down to {deepest}");
        let alone = crate::timeline::listed_part_given(&q, "q", &mut crate::timeline::Cache::default(), &at).unwrap().unwrap();
        assert_eq!(preview_built(alone).problems, []);
    }

    /// The step above suppressed, the list makes the one set to what is
    /// left again, on the fresh stock: it then clears everything, as
    /// without the tick, and names no step. If this fails, its kept file
    /// hangs on a stock that is no longer there.
    #[test]
    fn only_what_is_left_is_made_again_when_the_step_above_changes() {
        use crate::model::fixtures::pocket_with_fillet;
        let (p, at) = down(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
        let mut rest = then_narrow(&p, true, Pattern::Offset);
        let mut cache = crate::timeline::Cache::default();
        let after = crate::timeline::timeline_given(&rest, &mut cache, None, &at).unwrap();
        let after = listed(&after, "q");
        assert!(after.before.contains(&AFTER_WIDE.to_string()));
        rest.steps[0].suppressed = true;
        let alone = crate::timeline::timeline_given(&rest, &mut cache, None, &at).unwrap();
        assert_eq!(alone.steps[1].errors, Vec::<String>::new());
        let alone = listed(&alone, "q");
        assert_ne!(alone.gcode, after.gcode);
        let every = build_given(&then_narrow(&p, false, Pattern::Offset), "q", Part::Pocket, None, None, &at).unwrap();
        assert_eq!(alone.gcode, every.gcode);
        assert!(!alone.before.iter().any(|b| b.starts_with("Run this after")), "{:?}", alone.before);
        assert_eq!(alone.gone, None);
    }

    /// Of a step set to what is left, one end mill too wide to fit
    /// anywhere and one that finds nothing left: no tool, no move, and
    /// both are said, the wide one as too wide. If this fails, such a
    /// step is refused as too wide.
    #[test]
    fn only_what_is_left_with_a_tool_too_wide_and_one_with_nothing_left() {
        use crate::model::fixtures::pocket_with_fillet;
        let (mut p, at) = down(&pocket_with_fillet(), 12.0, &["t-six"], to(0.0));
        let mut huge = p.tools.iter().find(|t| t.id == "t-six").unwrap().clone();
        (huge.id, huge.name, huge.diameter) = ("t-huge".into(), "Ø80 end mill".into(), 80.0);
        p.tools.push(huge);
        let mut q = then_narrow(&p, true, Pattern::Offset);
        if let Task::Pocket { clearing_tool_ids, .. } = &mut q.steps[1].task {
            *clearing_tool_ids = vec!["t-huge".into(), "t-six".into()];
        }
        let t = crate::timeline::timeline_given(&q, &mut crate::timeline::Cache::default(), None, &at).unwrap();
        assert_eq!(t.steps[1].errors, Vec::<String>::new());
        let built = listed(&t, "q");
        assert!(built.program.tools.is_empty());
        assert_eq!(built.stats.cutting_length, 0.0);
        assert_eq!(
            built.warnings,
            [
                "\"Ø80 end mill\" (80 mm) is too wide to fit anywhere in the pocket, so it is not used.".to_string(),
                rest_nothing_left(t.simulated_cell)
            ]
        );
    }

    /// Two parts' outlines in one step set to what is left, after a wide
    /// step on both: each is cleared of what is left, with no problem in
    /// the list or run by itself. If this fails, what is left of one
    /// outline is taken for the other's.
    #[test]
    fn only_what_is_left_on_two_parts_in_one_step() {
        let (p, both) = two_parts(&["t-six"]);
        let q = then_narrow(&p, true, Pattern::Offset);
        let t = crate::timeline::timeline_given(&q, &mut crate::timeline::Cache::default(), None, &both).unwrap();
        for step in &t.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        let narrow = listed(&t, "q");
        assert!(narrow.before.contains(&AFTER_WIDE.to_string()), "{:?}", narrow.before);
        // It cuts in both: the first part lies left of x = 60, the second
        // right of x = 70.
        let cuts = |s: &&crate::gcode::Segment| !s.rapid && s.to[2] < -0.01;
        let segments = &narrow.interpreted.segments;
        assert!(segments.iter().filter(cuts).any(|s| s.to[0] < 60.0));
        assert!(segments.iter().filter(cuts).any(|s| s.to[0] > 70.0));
        let every = build_given(&then_narrow(&p, false, Pattern::Offset), "q", Part::Pocket, None, None, &both).unwrap();
        assert!(narrow.stats.minutes < 0.5 * every.stats.minutes, "{} of {}", narrow.stats.minutes, every.stats.minutes);
        let alone = crate::timeline::listed_part_given(&q, "q", &mut crate::timeline::Cache::default(), &both).unwrap().unwrap();
        assert_eq!(preview_built(alone).problems, []);
    }

    /// Whether a part's outline is open to the side is known from the
    /// plan, at the pocket's first level: asking for the areas there again,
    /// as the build does for the material gone before it, says nothing
    /// new. If this fails, a step may warn of Clear round the part from a
    /// level no tool of it cuts.
    #[test]
    fn whether_an_outline_is_open_is_known_from_the_plan() {
        use crate::model::fixtures::{plate_with_pocket, rebate};
        for (part, start) in [(rebate(), 0.0), (rebate(), 1.0), (plate_with_pocket(), 0.0)] {
            let (p, at) = down(&part, 12.0, &["t-six"], ToModel { start, ..to(0.0) });
            let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
            let tm = p.steps[0].from_model.as_ref().unwrap().to_model.clone().unwrap();
            let (mut plan, _, _) = down_to_the_part_plan(&p, &p.steps[0], &cuts, &at, &tm).ok().unwrap();
            for part in &mut plan {
                let was = part.open;
                part.kept(start + 1e-4);
                assert_eq!(part.open, was, "from {start}");
            }
        }
    }

    /// A tool whose stepdown would make more levels than are made is
    /// refused at once, in words that name it: if this fails, a mistyped
    /// stepdown looks like a hang.
    #[test]
    fn a_tool_with_too_many_levels_is_refused_at_once() {
        use crate::model::fixtures::plate_with_pocket;
        let part = plate_with_pocket();
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        let with_stepdown = |stepdown: f64| {
            let mut q = p.clone();
            for c in &mut q.tools.iter_mut().find(|t| t.id == "t-six").unwrap().cutting {
                c.stepdown = stepdown;
            }
            q
        };
        let model = crate::parts::placed(&part, &p.design.as_ref().unwrap().models[0]);
        let levels = crate::levels::Levels::new(
            &model,
            crate::levels::Clearing { thickness: 12.0, allowance: 0.0, start: 0.0, deepest: None, margin: 6.0, skin: Setup::of(&p, &p.steps[0]).tab_thickness },
        );
        let deepest = *levels.depths(1.0).last().unwrap();
        let at_most = (1..2000).map(|k| deepest / k as f64).find(|&s| levels.depths(s).len() == MOST_LEVELS).unwrap();
        let past = (1..2000).map(|k| deepest / k as f64).find(|&s| levels.depths(s).len() == MOST_LEVELS + 1).unwrap();
        let built = build_given(&with_stepdown(at_most), "p", Part::Pocket, None, None, &at).unwrap();
        assert!(note_of_built(&built).contains(&format!("{MOST_LEVELS} levels")), "{:?}", built.notes);
        for (stepdown, count) in [(past, MOST_LEVELS + 1), (0.001, levels.depths(0.001).len())] {
            let started = std::time::Instant::now();
            let refused = build_given(&with_stepdown(stepdown), "p", Part::Pocket, None, None, &at).unwrap_err();
            assert!(started.elapsed().as_secs_f64() < 2.0, "{:?}", started.elapsed());
            assert_eq!(
                refused,
                [format!(
                    "\"Ø6 end mill\" would go down in {count} levels at a stepdown of {} mm: at most 500 are made. Give it a larger stepdown.",
                    num(stepdown)
                )]
            );
        }
    }

    /// A tool whose stepdown is no number above 0 is refused as every row
    /// is, before its levels are looked for.
    #[test]
    fn a_tool_with_a_stepdown_not_above_0_is_refused() {
        let part = crate::model::fixtures::plate_with_pocket();
        let (p, at) = down(&part, 12.0, &["t-six"], to(0.0));
        for stepdown in BAD_STEPDOWNS {
            let q = with_stepdown(&p, "t-six", stepdown);
            let refused = build_given(&q, "p", Part::Pocket, None, None, &at).map(|_| ()).unwrap_err();
            assert_eq!(refused, [stepdown_words("Ø6 end mill", stepdown)], "{stepdown}");
        }
    }

    fn note_of_built(built: &Built) -> &str {
        built.notes.iter().find(|n| n.starts_with("Cleared down to the part in")).unwrap()
    }

    /// The row and the build agree on the last level over a lifted part
    /// whose surface runs down to its bottom, at a tab thickness of 0
    /// and of a hundredth: if this fails, a later step starts on a floor
    /// the pocket stopped above, or the row says a depth it never cuts.
    #[test]
    fn the_row_and_the_build_agree_on_the_last_level_with_thin_tabs() {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{band, cap, plate_below};
        // A plate 40 by 30 by 10 with a pocket whose floor is 0.005 over
        // the plate's bottom, lifted 1.5 off the stock's.
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        let pocket = rect(10.0, 8.0, 30.0, 22.0);
        let mut part = plate_below(&plate);
        for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 8.0], [0.0, 22.0, 40.0, 30.0], [0.0, 8.0, 10.0, 22.0], [30.0, 8.0, 40.0, 22.0]] {
            part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        }
        part.extend(band(&pocket, 10.0, &pocket, 0.005));
        part.extend(cap(&pocket, 0.005));
        for tabs in [0.0, 0.01, 1.0] {
            let lifted = crate::project::PlacedModel { lift: 1.5, ..placing(0.0, [15.0, 15.0]) };
            let (mut p, at) = down_placed(&part, lifted, 12.0, &["t-six"], to(0.0));
            p.setup.tab_thickness = tabs;
            p.steps[0].setup = None;
            let row = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].depth.unwrap();
            let built = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
            let lowest = built.gcode.lines().filter_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok())).fold(0.0, f64::min);
            assert!((row + lowest).abs() < 0.002, "tabs {tabs}: the row says {row}, the build cuts to {}", -lowest);
            // Down to the floor where the tabs are thinner than what is
            // under it, else the tabs' thickness over the part's bottom.
            let floor = 12.0 - (1.5 + 0.005f64).max(1.5 + tabs);
            assert!((row - floor).abs() < 1e-6, "tabs {tabs}: {row}");
        }
    }

    /// A part as large as the stock, its foot on the stock's edges: in
    /// each corner the first tool leaves what its round end cannot
    /// reach, and the smaller tool after it takes what it can of that.
    #[test]
    fn the_stocks_corners_are_cleared_as_far_as_the_tools_reach() {
        use crate::model::fixtures::hill;
        let part = hill(30.0, 24);
        // What stands at the stock's full height in its lower left corner, mm².
        let corner = |tools: &[&str]| {
            let (mut p, at) = down_placed(&part, placing(0.0, [0.0, 0.0]), 12.0, tools, to(0.0));
            let design = p.design.as_mut().unwrap();
            (design.width, design.height) = (30.0, 30.0);
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
            assert_eq!(alone.problems, [], "{tools:?}");
            let map = &alone.map;
            let reach = (5.0 / map.cell) as usize;
            let mut standing = 0usize;
            for iy in 0..reach.min(map.ny) {
                for ix in 0..reach.min(map.nx) {
                    // Heights from the stock's top, 0 where nothing is cut.
                    if map.z[iy * map.nx + ix] as f64 > -0.01 {
                        standing += 1;
                    }
                }
            }
            standing as f64 * map.cell * map.cell
        };
        let (six, both) = (corner(&["t-six"]), corner(&["t-six", "t-endmill"]));
        let rounding = |r: f64| r * r * (1.0 - std::f64::consts::FRAC_PI_4);
        eprintln!("corner: {six:.3} mm² after the 6 mm tool, {both:.3} after the 3.175 mm one");
        assert!((six - rounding(3.0)).abs() < 0.3, "{six}");
        assert!((both - rounding(3.175 / 2.0)).abs() < 0.2, "{both}");
    }

    /// The row's stand-in for the last level, worked out from the shapes
    /// alone, is never deeper than the last level the build cuts by more
    /// than a hundredth.
    #[test]
    fn the_rows_last_level_is_never_deeper_than_the_builds() {
        use crate::model::fixtures::{counterbore, drafted_pocket, hill, plate_with_pocket, pocket_with_fillet, rebate};
        for (name, part) in [
            ("plate", plate_with_pocket()),
            ("fillet", pocket_with_fillet()),
            ("drafted", drafted_pocket()),
            ("hill", hill(30.0, 24)),
            ("counterbore", counterbore(true)),
            ("rebate", rebate()),
            ("two hollows", two_hollows()),
            ("dome", dome()),
        ] {
            for (allowance, deepest) in [(0.0, None), (0.4, None), (0.0, Some(5.0)), (1.0, Some(7.5))] {
                let (p, _) = down(&part, 12.0, &["t-six"], ToModel { allowance, deepest, ..ToModel::default() });
                let step = &p.steps[0];
                let row = crate::heights::shape_cuts(&p, step).unwrap()[0].depth.unwrap();
                let model = crate::parts::placed(&part, &p.design.as_ref().unwrap().models[0]);
                let levels = crate::levels::Levels::new(
                    &model,
                    crate::levels::Clearing {
                        thickness: 12.0,
                        allowance,
                        start: 0.0,
                        deepest,
                        margin: 6.0,
                        skin: Setup::of(&p, step).tab_thickness,
                    },
                );
                let last = *levels.depths(1.0).last().unwrap();
                assert!(row <= last + 0.011, "{name} {allowance} {deepest:?}: the row says {row}, the build cuts to {last}");
            }
        }
    }

    /// Where the part is open to the side and Clear round the part is
    /// narrower than the smallest tool's radius, today's warning says so.
    #[test]
    fn a_ring_narrower_than_the_tool_is_warned_of() {
        use crate::model::fixtures::rebate;
        let (mut p, at) = down(&rebate(), 12.0, &["t-six"], to(0.0));
        let said = |p: &Project| build_given(p, "p", Part::Pocket, None, None, &at).unwrap().warnings;
        assert!(!said(&p).iter().any(|w| w.contains("Clear round the part is only")), "{:?}", said(&p));
        tie_of(&mut p, "p").margin = 2.0;
        let warnings = said(&p);
        assert!(
            warnings.iter().any(|w| w.starts_with("The radius of \"Ø6 end mill\" is 3 mm, and Clear round the part is only 2 mm at shape")),
            "{warnings:?}"
        );
    }

    /// As [`down`], the part's shapes read with its faces, flat each as
    /// [`crate::edges::plane_faces`] makes them, and the pocket held to
    /// its sloped or curved faces in place of its outline: the project,
    /// the part at hand, the faces' ids and the outline's.
    pub(crate) fn on_faces(part: &[Triangle], thickness: f64, tools: &[&str], to_model: ToModel) -> (Project, Parts, Vec<u32>, u32) {
        on_faces_read(part, &crate::edges::plane_faces(part), thickness, tools, to_model)
    }

    /// As [`on_faces`], with the part's faces as `faces` says.
    fn on_faces_read(
        part: &[Triangle],
        faces: &[crate::holes::PartFace],
        thickness: f64,
        tools: &[&str],
        to_model: ToModel,
    ) -> (Project, Parts, Vec<u32>, u32) {
        on_faces_placed(part, faces, placing(0.0, [15.0, 15.0]), STOCK, thickness, tools, to_model)
    }

    /// As [`on_faces_read`], the part placed as `placed` says in a stock
    /// of `stock`.
    fn on_faces_placed(
        part: &[Triangle],
        faces: &[crate::holes::PartFace],
        placed: crate::project::PlacedModel,
        stock: (f64, f64),
        thickness: f64,
        tools: &[&str],
        to_model: ToModel,
    ) -> (Project, Parts, Vec<u32>, u32) {
        let mut p = on_a_part(Vec::new());
        p.base.thickness = thickness;
        let (low, high) = crate::model::extent(part).unwrap();
        let placed = crate::project::PlacedModel {
            id: 1,
            size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
            ..placed
        };
        let found = crate::features::features_with(part, Some(faces), &placed).unwrap().shapes;
        let mut p = with_found(p, placed, &found);
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = stock;
        let of = |kind: FeatureKind| -> Vec<u32> {
            (0..found.len()).filter(|&i| found[i].feature.kind == kind).map(|i| 100 + i as u32).collect()
        };
        let (surfaces, outlines) = (of(FeatureKind::Surface), of(FeatureKind::Outline));
        assert!(!surfaces.is_empty() && outlines.len() == 1, "{:?}", found.iter().map(|f| &f.feature.key).collect::<Vec<_>>());
        p.steps = vec![tied_pocket("p", surfaces.clone(), tools)];
        tie_of(&mut p, "p").to_model = Some(to_model);
        p.validate().unwrap();
        let parts = at_hand(&p, part);
        (p, parts, surfaces, outlines[0])
    }

    /// The places of the tool's tip at the end of each move that cuts
    /// below the stock's top, x, y and z.
    fn cutting(built: &Built) -> Vec<[f64; 3]> {
        built.interpreted.segments.iter().filter(|s| !s.rapid && s.to[2] < -1e-3).map(|s| s.to).collect()
    }

    /// A pocket held to the fillet round a pocket's floor, with one tool
    /// and two, with an allowance and without: simulated, no problem;
    /// nothing cut into the part, the allowance left; every move that
    /// cuts stands within the fillet grown by the bound; the stock
    /// far from the fillet is as it was, and it takes less time than the
    /// pocket on the part's outline, which clears the whole part. If
    /// this fails, a pocket held to a face clears where it was not asked
    /// to, or cuts into the part beside it.
    #[test]
    fn a_pocket_held_to_a_fillet_clears_beside_it_and_not_across_the_part() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
            for allowance in [0.0, 0.3] {
                let what = format!("{tools:?}, {allowance}");
                let (p, at, faces, outline) = on_faces(&part, 12.0, tools, to(allowance));
                assert_eq!(faces.len(), 1, "{what}");
                let started = std::time::Instant::now();
                let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                let took = started.elapsed();
                assert_eq!(alone.problems, [], "{what}");
                assert_eq!(alone.built.stats.tool_changes as usize, tools.len(), "{what}");
                let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
                let found = held(&alone.map, &map_of(&p, &part), smallest / 2.0, allowance);
                assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
                assert!(found.least > allowance - 0.06, "{what}: only {} left", found.least);
                // Where it cuts: within the fillet grown by 6, and never
                // below its lowest point less the allowance.
                let design = p.design.as_ref().unwrap();
                let bound = offset(&union(&design.placed_regions(&faces)), crate::build::down_to_part::bound_past(6.0) + 0.01);
                let moves = cutting(&alone.built);
                assert!(!moves.is_empty(), "{what}");
                for m in &moves {
                    assert!(bound.iter().any(|r| r.contains([m[0], m[1]])), "{what}: the tool at {m:?}");
                    assert!(m[2] > -(12.0 - 6.0 - allowance) - 1e-6, "{what}: the tool at {m:?}");
                }
                // The row says the depth it goes down to.
                let row = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].depth.unwrap();
                let lowest = moves.iter().map(|m| m[2]).fold(f64::INFINITY, f64::min);
                assert!((row - (6.0 - allowance)).abs() < 1e-9 && (lowest + row).abs() < 1e-6, "{what}: the row says {row}, the file goes to {lowest}");
                // The plate's top far from the fillet, at its corners, is
                // not touched; over the pocket it is cleared.
                let cell = alone.map.cell;
                let at_xy = |x: f64, y: f64| alone.map.at((x / cell) as usize, (y / cell) as usize);
                for (x, y) in [(16.0, 16.0), (54.0, 16.0), (16.0, 44.0), (54.0, 44.0)] {
                    assert_eq!(at_xy(x, y), 0.0, "{what}: at {x}, {y}");
                }
                assert!(at_xy(35.0, 30.0) < -5.0, "{what}: {}", at_xy(35.0, 30.0));
                // Against the pocket on the outline.
                let mut whole = p.clone();
                whole.steps[0].region_ids = vec![outline];
                let every = build_given(&whole, "p", Part::Pocket, None, None, &at).unwrap();
                eprintln!(
                    "fillet {what}: {} ms, {:.2} min held to the fillet, {:.2} min on the outline, cut {:.3}, least {:.3}",
                    took.as_millis(),
                    alone.built.stats.minutes,
                    every.stats.minutes,
                    found.cut,
                    found.least
                );
                assert!(alone.built.stats.minutes < every.stats.minutes, "{what}");
                assert!(alone.built.notes.iter().any(|n| n.starts_with("Cleared down to the part in")), "{what}: {:?}", alone.built.notes);
            }
        }
    }

    /// The same on a dome whose surface runs down to its bottom, and on
    /// a pocket with drafted walls: nothing cut into the part, no problem.
    #[test]
    fn a_pocket_held_to_a_dome_or_drafted_walls_cuts_nothing_into_the_part() {
        use crate::model::fixtures::drafted_pocket;
        for (name, part) in [("dome", dome()), ("drafted", drafted_pocket())] {
            // The dome is one curved face, as its file has it, not a
            // face for each flat triangle: rings of these all round, of
            // one slope, would be bevels.
            let faces = if name == "dome" {
                let mut faces = crate::edges::plane_faces(&part);
                let bottom = faces.pop().unwrap();
                vec![
                    crate::holes::PartFace {
                        kind: crate::holes::FaceKind::Other,
                        first: 0,
                        count: bottom.first,
                        normal: None,
                        ..bottom.clone()
                    },
                    bottom,
                ]
            } else {
                crate::edges::plane_faces(&part)
            };
            let (p, at, faces, _) = on_faces_read(&part, &faces, 12.0, &["t-six", "t-endmill"], to(0.0));
            assert_eq!(faces.len(), 1, "{name}");
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(alone.problems, [], "{name}");
            let found = held(&alone.map, &map_of(&p, &part), 3.175 / 2.0, 0.0);
            assert!(found.cut < 0.05, "{name}: cut {} into the part", found.cut);
            assert!(found.least > -0.06, "{name}: {}", found.least);
            assert!(!cutting(&alone.built).is_empty(), "{name}");
        }
    }

    /// A face whose own outline is in the step too adds nothing: the
    /// file is the outline's alone, byte for byte. If this fails, a part
    /// cleared whole is cleared again round its faces.
    #[test]
    fn a_face_with_its_own_outline_adds_nothing() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, faces, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        p.steps[0].region_ids = vec![outline];
        let alone = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
        for ids in [vec![outline, faces[0]], vec![faces[0], outline]] {
            p.steps[0].region_ids = ids.clone();
            let both = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
            assert_eq!(both.gcode, alone.gcode, "{ids:?}");
            assert_eq!(both.warnings, alone.warnings, "{ids:?}");
        }
    }

    /// Its start and its deepest are kept to: no move cuts above the
    /// start's first level nor below the deepest.
    #[test]
    fn a_pocket_held_to_a_face_keeps_to_its_start_and_its_deepest() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (p, at, _, _) = on_faces(&part, 12.0, &["t-six"], ToModel { start: 2.0, deepest: Some(5.0), ..to(0.0) });
        let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap();
        let moves = cutting(&alone.built);
        assert!(!moves.is_empty());
        let lowest = moves.iter().map(|m| m[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 5.0).abs() < 1e-6, "{lowest}");
        // It counts on the wood above its start being gone, and says so.
        assert!(!alone.built.before.is_empty(), "{:?}", alone.built);
        let highest = moves.iter().map(|m| m[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!(highest < -2.0 + 1e-6, "{highest}");
    }

    /// Started below the face's lowest point, it has nothing to cut: the
    /// step is refused in the words of the row. With the outline too,
    /// only the outline is spoken of.
    #[test]
    fn a_face_with_nothing_to_cut_is_refused() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, faces, outline) = on_faces(&part, 12.0, &["t-six"], ToModel { start: 7.0, ..to(0.0) });
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        let words = format!(
            "Shape {}, a sloped or curved face, has nothing to cut down to the part: it starts at 7 mm, and the face ends at 6 mm.",
            faces[0]
        );
        assert_eq!(said, [words]);
        // Leaving more on the part than lies above the face's lowest
        // point: said so, not that the face ends at 0 mm.
        tie_of(&mut p, "p").to_model = Some(to(9.0));
        assert_eq!(
            build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err(),
            [format!(
                "Shape {}, a sloped or curved face, has nothing to cut down to the part: its lowest point is 6 mm down, and leaving 9 mm on the part leaves nothing of it to cut below 0 mm, where it starts.",
                faces[0]
            )]
        );
        tie_of(&mut p, "p").to_model = Some(ToModel { start: 7.0, ..to(0.0) });
        // With the part's outline, the outline's words alone: the face
        // within it adds nothing, so nothing is said of it.
        p.steps[0].region_ids = vec![outline, faces[0]];
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with(&format!("Shape {outline}, the part's outline, has nothing to cut")), "{said:?}");
    }

    /// Its part not at hand, it is refused as the outline's pocket is.
    #[test]
    fn a_pocket_held_to_a_face_without_its_part_is_refused() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, _, _, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        let said = build_given(&p, "p", Part::Pocket, None, None, &Parts::none()).unwrap_err();
        p.steps[0].region_ids = vec![outline];
        let outlines = build_given(&p, "p", Part::Pocket, None, None, &Parts::none()).unwrap_err();
        assert_eq!(said, outlines);
        assert_eq!(said.len(), 1, "{said:?}");
    }

    /// A tool whose cutting edges are too short for the face's depth is
    /// refused in today's words.
    #[test]
    fn a_pocket_held_to_a_face_holds_each_tool_to_its_cutting_edges() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, _, _) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(3.0);
        let said = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap_err();
        assert!(said.iter().any(|s| s.contains("but the cutting edges of \"Ø6 end mill\" are only 3 mm long")), "{said:?}");
    }

    /// At the end of the list, the fillet held to cut in stairs is judged
    /// cut in part, by what the stairs leave above it; never cut, not cut.
    /// Its material is measured from the stock's surface, as a shape with
    /// no top's: the face's own top is no place where its wood begins. If
    /// this fails, a slope cut down to stairs is said not to be cut at all.
    #[test]
    fn a_face_cut_in_stairs_is_judged_cut_in_part_and_one_never_cut_not_cut() {
        use crate::against::Verdict;
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
            let (mut p, at, faces, _) = on_faces(&part, 12.0, tools, to(0.0));
            let judged = |t: &crate::timeline::Timeline| t.models[0].shapes.iter().find(|j| j.shape == faces[0]).cloned().unwrap();
            let cut = judged(&listed_clean("cut", &p, &part, &at));
            assert_eq!((cut.verdict, cut.share_whole), (Verdict::InPart, Some(0.0)), "{tools:?}: {cut:?}");
            assert!(cut.most.unwrap() < 3.0, "{tools:?}: {cut:?}");
            p.steps[0].suppressed = true;
            let mut maps = Maps::default();
            maps.keep(map_of(&p, &part)).unwrap();
            let t = crate::timeline::timeline_given(&p, &mut crate::timeline::Cache::default(), Some(&maps), &at).unwrap();
            let never = judged(&t);
            assert_eq!((never.verdict, never.share_whole), (Verdict::NotCut, Some(1.0)), "{tools:?}: {never:?}");
        }
    }

    /// A fillet round the foot of a boss on a plate, held to with Clear
    /// round the part at 2 and a tool of radius 3: the bound keeps it far
    /// from the plate's open edges, and nothing is said of them. The
    /// slot's floor, which runs out to the part's open edge: it is said.
    /// If this fails, a strip nowhere near an open edge is warned of as
    /// leaving material where open edges meet walls, or one at the edge
    /// is not.
    #[test]
    fn the_open_edge_warning_speaks_only_where_the_faces_run_out_into_the_waste() {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{band, cap, cap_down, slot_under_a_shelf};
        // A plate 40 by 30 by 6, a boss 10 by 10 standing to 12 on it,
        // a fillet 1 wide round its foot from 7 down to the plate's top.
        let mut boss = band(&rect(0.0, 0.0, 40.0, 30.0), 6.0, &rect(0.0, 0.0, 40.0, 30.0), 0.0);
        boss.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        for [x0, y0, x1, y1] in [[0.0, 0.0, 40.0, 9.0], [0.0, 21.0, 40.0, 30.0], [0.0, 9.0, 14.0, 21.0], [26.0, 9.0, 40.0, 21.0]] {
            boss.extend(cap(&rect(x0, y0, x1, y1), 6.0));
        }
        boss.extend(band(&rect(15.0, 10.0, 25.0, 20.0), 7.0, &rect(14.0, 9.0, 26.0, 21.0), 6.0));
        boss.extend(band(&rect(15.0, 10.0, 25.0, 20.0), 12.0, &rect(15.0, 10.0, 25.0, 20.0), 7.0));
        boss.extend(cap(&rect(15.0, 10.0, 25.0, 20.0), 12.0));
        let said = |part: &[Triangle]| {
            let (mut p, at, faces, _) = on_faces(part, 14.0, &["t-six"], to(0.0));
            assert_eq!(faces.len(), 1);
            tie_of(&mut p, "p").margin = 2.0;
            let built = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
            built.warnings.iter().any(|w| w.contains("Clear round the part is only 2 mm"))
        };
        assert!(!said(&boss), "the boss's fillet");
        assert!(said(&slot_under_a_shelf(true)), "the slot's floor");
    }

    /// The fillet's part turned and lifted, in a larger stock: no problem,
    /// nothing cut into the part, every move within the fillet grown by
    /// the tool. Its part with no outline in the drawing: the same. If
    /// this fails, a face is bounded where the part was before it was
    /// moved, or a face whose part's outline is gone cannot be cut.
    #[test]
    fn a_face_of_a_turned_and_lifted_part_or_of_one_with_no_outline_is_cut_beside_it() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let faces = crate::edges::plane_faces(&part);
        for (turn, lift) in [(37.0, 1.5), (90.0, 0.0), (-123.0, 0.7)] {
            let placed = crate::project::PlacedModel { lift, ..placing(turn, [30.0, 30.0]) };
            let (p, at, ids, _) = on_faces_placed(&part, &faces, placed, (110.0, 110.0), 12.0, &["t-six", "t-endmill"], to(0.2));
            let what = format!("{turn}, {lift}");
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert_eq!(alone.problems, [], "{what}");
            let found = held(&alone.map, &map_of(&p, &part), 3.175 / 2.0, 0.2);
            assert!(found.cut < 0.05 && found.least > 0.2 - 0.06, "{what}: cut {}, least {}", found.cut, found.least);
            let bound = offset(&union(&p.design.as_ref().unwrap().placed_regions(&ids)), crate::build::down_to_part::bound_past(6.0) + 0.01);
            let moves = cutting(&alone.built);
            assert!(!moves.is_empty() && moves.iter().all(|m| bound.iter().any(|r| r.contains([m[0], m[1]]))), "{what}");
            assert!(moves.iter().all(|m| m[2] > -(12.0 - 6.0 - lift - 0.2) - 1e-6), "{what}");
        }
        // No outline of its part in the drawing.
        let (mut p, at, ids, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        p.design.as_mut().unwrap().regions.retain(|r| r.id != outline);
        p.validate().unwrap();
        assert_eq!(owning_outline(p.design.as_ref().unwrap(), ids[0], 1), None);
        clean("no outline", &p, &at, &part, 3.0);
    }

    /// Of a part with two bodies, two outlines: a face belongs to the one
    /// it lies in. With that one in the step, it adds nothing; with the
    /// other alone, it is cut beside, round the face. If this fails, a
    /// face is taken for cleared by the outline of another body.
    #[test]
    fn a_face_belongs_to_the_outline_of_the_body_it_lies_in() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (mut p, at, ids, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        // A second outline of the same part, as a second body's, in the
        // stock's far corner, listed first.
        let design = p.design.as_mut().unwrap();
        let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
        other.id = 99;
        (other.outer, other.holes) = (vec![[60.0, 50.0], [74.0, 50.0], [74.0, 64.0], [60.0, 64.0]], Vec::new());
        if let Some(f) = other.feature.as_mut() {
            f.key = "outline@67.00,57.00,0.00".into();
        }
        design.regions.insert(0, other);
        p.validate().unwrap();
        assert_eq!(owning_outline(p.design.as_ref().unwrap(), ids[0], 1), Some(outline));
        p.steps[0].region_ids = vec![outline];
        let alone = build_given(&p, "p", Part::Pocket, None, None, &at).unwrap();
        p.steps[0].region_ids = vec![outline, ids[0]];
        assert_eq!(build_given(&p, "p", Part::Pocket, None, None, &at).unwrap().gcode, alone.gcode);
        p.steps[0].region_ids = vec![ids[0]];
        let face = preview_given(&p, "p", Part::Pocket, &at).unwrap();
        assert_eq!(face.problems, []);
        assert!(face.built.stats.minutes < alone.stats.minutes);
    }

    /// The step `p` with the pattern `pattern`.
    fn patterned(p: &Project, pattern: Pattern) -> Project {
        let mut q = p.clone();
        if let Task::Pocket { pattern: its, .. } = &mut q.steps[0].task {
            *its = pattern;
        }
        q
    }

    /// Simulated alone, the pocket of `p` has no problem and cuts
    /// nothing into `part`.
    fn clean(what: &str, p: &Project, at: &Parts, part: &[Triangle], radius: f64) {
        let alone = preview_given(p, "p", Part::Pocket, at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let found = held(&alone.map, &map_of(p, part), radius, 0.0);
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        assert!(!cutting(&alone.built).is_empty(), "{what}");
    }

    /// A pocket held to faces whose shapes do not match the part at all,
    /// written by hand: a sharp triangle across the fillet's pocket, a
    /// round patch off to one side, a ring crossing the plate's edge; and
    /// the slot's floor as found, which takes in a strip under the shelf.
    /// In rows and in rings, with one tool and two: no problem in the
    /// simulation, nothing cut into the part. If this fails, a tool comes
    /// down fast through wood at the edge of the bound, which the level
    /// above it passed by a hair (see [`BOUND_STAIR`]). Every rapid move
    /// is judged with no slack: what the guards keep the bit off is less
    /// than the simulation lets off (`RAPID_SLACK`), and with it this
    /// would pass without them.
    #[test]
    fn a_pocket_held_to_any_shape_whatever_never_comes_down_fast_through_wood() {
        crate::sim::with_no_rapid_slack(any_shape_whatever);
    }

    /// The same with no stair at all, and every rapid move judged with no
    /// slack (`RAPID_SLACK` in `sim/mod.rs`): the strict start alone keeps
    /// the bit off the wood past the bound altogether. And with neither,
    /// the slot's floor in rings touches it: what shows the cases test
    /// what each guards. What it touches then is less than the slack, so
    /// the simulation as it judges a file says nothing of it. If the first
    /// fails, the start of a pocket held to faces hangs on the stair,
    /// which runs out past its cap; if the last does, what the guards
    /// stop is more than the simulation lets off, and they are all that
    /// keeps such a file from being told of.
    #[test]
    fn the_strict_start_alone_keeps_a_pocket_held_to_faces_from_coming_down_fast() {
        // Put back whatever comes of it, for a test run after on this thread.
        struct AsItWas;
        impl Drop for AsItWas {
            fn drop(&mut self) {
                STAIR.with(|s| s.set(Stair::AsItIs));
                LOOSE.with(|l| l.set(false));
            }
        }
        let _as_it_was = AsItWas;
        STAIR.with(|s| s.set(Stair::None));
        crate::sim::with_no_rapid_slack(any_shape_whatever);
        LOOSE.with(|l| l.set(true));
        let neither = std::panic::catch_unwind(|| crate::sim::with_no_rapid_slack(any_shape_whatever))
            .expect_err("clean with neither guard");
        let said = neither.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(said.contains("rapid"), "{said}");
        let let_off = std::panic::catch_unwind(any_shape_whatever);
        assert!(let_off.is_ok(), "with neither guard the bit goes further into wood than the simulation lets off");
    }

    /// A pocket down to the part in rows, on a part turned 45 degrees,
    /// held to its sloped face and on its outline: the bit comes down at
    /// the end of a row touching a wall that runs at 45 degrees, at a
    /// place no pass of the level above ended on, some thousandths past
    /// what that level swept. The simulation lets its side off that much
    /// (`RAPID_SLACK` in `sim/mod.rs`). Before it did, 16 of 49 places of
    /// the part showed a rapid move through the stock on the outline, and
    /// 24 of 49 held to the face. If this fails, files that are right are
    /// said not to be run.
    #[test]
    fn a_pocket_in_rows_on_a_part_turned_45_degrees_is_told_of_no_rapid_through_the_stock() {
        let part = crate::model::fixtures::slot_under_a_shelf(true);
        let faces = crate::edges::plane_faces(&part);
        let (p, at, _, outline) =
            on_faces_placed(&part, &faces, placing(45.0, [35.0, 30.0]), (110.0, 110.0), 12.0, &["t-six"], to(0.0));
        let held = preview_given(&patterned(&p, Pattern::Raster), "p", Part::Pocket, &at).unwrap();
        assert_eq!(held.problems, [], "held to the faces");
        let (mut q, at, _, _) =
            on_faces_placed(&part, &faces, placing(45.0, [28.0, 24.0]), (110.0, 110.0), 12.0, &["t-six"], to(0.0));
        q.steps[0].region_ids = vec![outline];
        let whole = preview_given(&patterned(&q, Pattern::Raster), "p", Part::Pocket, &at).unwrap();
        assert_eq!(whole.problems, [], "on the outline");
    }

    /// The cases of [`a_pocket_held_to_any_shape_whatever_never_comes_down_fast_through_wood`].
    fn any_shape_whatever() {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::pocket_with_fillet;
        let fillet = pocket_with_fillet();
        let odd: Vec<(&str, Vec<Point>, Vec<Vec<Point>>)> = vec![
            ("sharp triangle", vec![[22.0, 18.0], [50.0, 26.0], [24.0, 41.0]], vec![]),
            ("round patch", circle(47.0, 36.0, 5.5, 72), vec![]),
            ("ring over the edge", circle(52.0, 20.0, 9.0, 96), vec![circle(52.0, 20.0, 4.0, 48)]),
        ];
        for (name, outer, holes) in &odd {
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                let (mut p, at, faces, _) = on_faces(&fillet, 12.0, tools, to(0.0));
                let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == faces[0]).unwrap();
                (region.outer, region.holes) = (outer.clone(), holes.clone());
                for pattern in [Pattern::Offset, Pattern::Raster] {
                    let radius = if tools.len() == 2 { 3.175 / 2.0 } else { 3.0 };
                    clean(&format!("{name}, {tools:?}, {pattern:?}"), &patterned(&p, pattern), &at, &fillet, radius);
                }
            }
        }
        for split in [false, true] {
            let part = crate::model::fixtures::slot_under_a_shelf(split);
            for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
                let (p, at, _, _) = on_faces(&part, 12.0, tools, to(0.0));
                for pattern in [Pattern::Offset, Pattern::Raster] {
                    let radius = if tools.len() == 2 { 3.175 / 2.0 } else { 3.0 };
                    clean(&format!("slot {split}, {tools:?}, {pattern:?}"), &patterned(&p, pattern), &at, &part, radius);
                }
            }
        }
    }

    /// A pocket held to faces in a hundred levels and more for one tool,
    /// at a stepdown of 0.1 mm, as for brass: the fillet's pocket 10 deep,
    /// the slot's floor, and a round patch half off the part; with the
    /// 3.175 end mill, one of 1 mm, and the two; in rows and rings. Far
    /// past the cap of the stair, no problem in the simulation, nothing
    /// cut into the part. If this fails, a tool comes down fast through
    /// wood past the bound where the stair has run out: the strict start
    /// ([`start_held`]) does not hold. Past the cap such a file is slow,
    /// as the tool feeds down from higher: 110 minutes with the 3.175
    /// end mill on the fillet, in rings, where 47 would do. Judged with
    /// no slack, as what the strict start stops may be less than that.
    ///
    /// One test a case of the loop it was: the part, the tool set, the
    /// pattern, in that order.
    macro_rules! a_hundred_levels_cases {
        ($($name:ident: $case:expr, $tools:expr, $pattern:expr;)*) => {$(
            #[test]
            fn $name() {
                crate::sim::with_no_rapid_slack(|| a_hundred_level($case, $tools, $pattern));
            }
        )*};
    }

    a_hundred_levels_cases! {
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_fillet_endmill_offset: 0, &["t-endmill"], Pattern::Offset;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_fillet_endmill_raster: 0, &["t-endmill"], Pattern::Raster;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_fillet_one_offset: 0, &["t-one"], Pattern::Offset;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_fillet_one_raster: 0, &["t-one"], Pattern::Raster;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_slot_endmill_offset: 1, &["t-endmill"], Pattern::Offset;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_slot_endmill_raster: 1, &["t-endmill"], Pattern::Raster;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_slot_one_offset: 1, &["t-one"], Pattern::Offset;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_slot_one_raster: 1, &["t-one"], Pattern::Raster;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_round_patch_endmill_offset: 2, &["t-endmill"], Pattern::Offset;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_round_patch_endmill_raster: 2, &["t-endmill"], Pattern::Raster;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_round_patch_one_offset: 2, &["t-one"], Pattern::Offset;
        a_pocket_held_to_faces_in_a_hundred_levels_never_comes_down_fast_round_patch_one_raster: 2, &["t-one"], Pattern::Raster;
    }

    /// The same with the two tools in one step, which takes a quarter
    /// of an hour to run.
    #[test]
    #[ignore = "slow: about a quarter of an hour"]
    fn a_pocket_held_to_faces_in_a_hundred_levels_with_two_tools_never_comes_down_fast() {
        crate::sim::with_no_rapid_slack(|| {
            for case in 0..3 {
                for pattern in [Pattern::Offset, Pattern::Raster] {
                    a_hundred_level(case, &["t-endmill", "t-one"], pattern);
                }
            }
        });
    }

    /// One case of the hundred levels: `case` 0 is the fillet, 1 the
    /// slot, 2 the round patch.
    fn a_hundred_level(case: usize, tools: &[&str], pattern: Pattern) {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{pocket_with_fillet, slot_under_a_shelf};
        let (name, part, thickness, outer): (&str, Vec<Triangle>, f64, Option<Vec<Point>>) = match case {
            0 => ("fillet", pocket_with_fillet(), 16.0, None),
            1 => ("slot", slot_under_a_shelf(true), 12.0, None),
            _ => ("round patch", pocket_with_fillet(), 16.0, Some(circle(47.0, 36.0, 5.5, 72))),
        };
        let part: &[Triangle] = &part;
        let (mut p, at, faces, _) = on_faces(part, thickness, tools, to(0.0));
        if let Some(outer) = &outer {
            let region = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == faces[0]).unwrap();
            (region.outer, region.holes) = (outer.clone(), Vec::new());
        }
        p.tools.push(Tool {
            id: "t-one".into(),
            flute_length: Some(12.0),
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 400.0, 100.0, 0.4, 0.1)],
            ..Tool::new("Ø1 end mill", ToolKind::FlatEnd, 1.0)
        });
        for tool in &mut p.tools {
            for row in &mut tool.cutting {
                row.stepdown = 0.1;
            }
        }
        p.validate().unwrap();
        let radius = if tools.contains(&"t-one") { 0.5 } else { 3.175 / 2.0 };
        {
            let what = format!("{name}, {tools:?}, {pattern:?}");
            let q = patterned(&p, pattern);
            clean(&what, &q, &at, part, radius);
            let built = build_given(&q, "p", Part::Pocket, None, None, &at).unwrap();
            // The most levels any one tool cuts: its flat moves'
            // depths, apart.
            let mut by_tool: HashMap<u32, std::collections::BTreeSet<i64>> = HashMap::new();
            for m in built.interpreted.segments.iter().filter(|m| !m.rapid && m.to[2] < -1e-3 && (m.from[2] - m.to[2]).abs() < 1e-9) {
                by_tool.entry(m.tool).or_default().insert((m.to[2] * 1000.0).round() as i64);
            }
            let levels = by_tool.values().map(|depths| depths.len()).max().unwrap_or(0);
            assert!(levels > 80, "{what}: {levels} depths");
        }
    }

    /// A narrow end mill held to the fillet set to clear only what is
    /// left, after a wide one on the part's outline: no problem in the
    /// list, nothing cut into the part, and less time than clearing
    /// everything round the fillet; not given the stock, it clears
    /// everything and says so.
    #[test]
    fn only_what_is_left_round_a_face_after_a_wide_step() {
        use crate::model::fixtures::pocket_with_fillet;
        let part = pocket_with_fillet();
        let (p, at, faces, outline) = on_faces(&part, 12.0, &["t-six"], to(0.0));
        let mut wide = p.clone();
        wide.steps[0].region_ids = vec![outline];
        let narrow_on = |rest: bool| {
            let mut q = then_narrow(&wide, rest, Pattern::Offset);
            q.steps[1].region_ids = faces.clone();
            q.validate().unwrap();
            q
        };
        let (rest, plain) = (narrow_on(true), narrow_on(false));
        let t = listed_clean("rest", &rest, &part, &at);
        listed_clean("everything", &plain, &part, &at);
        let narrow = listed(&t, "q");
        assert!(narrow.before.contains(&AFTER_WIDE.to_string()), "{:?}", narrow.before);
        let every = build_given(&plain, "q", Part::Pocket, None, None, &at).unwrap();
        eprintln!("fillet, rest: {:.2} min set to what is left, {:.2} min clearing everything", narrow.stats.minutes, every.stats.minutes);
        assert!(narrow.stats.minutes < every.stats.minutes);
        let first = preview_given(&rest, "p", Part::Pocket, &at).unwrap().map;
        let (after, problems, _) = run_on(&first, &narrow);
        assert_eq!(problems, []);
        let found = held(&after, &map_of(&rest, &part), 3.175 / 2.0, 0.0);
        assert!(found.cut < 0.05, "cut {} into the part", found.cut);
        // Not given the stock.
        let unknown = build_given(&rest, "q", Part::Pocket, None, None, &at).unwrap();
        assert!(unknown.warnings.contains(&REST_NOT_KNOWN.to_string()), "{:?}", unknown.warnings);
        assert_eq!(unknown.gcode, every.gcode);
    }
}

/// A bit named for a stretch too short is never narrower than the
/// narrowest of its kind: twice 2.045 is 4.09, a tenth down 4.0, which
/// no corner-rounding bit of 2.04 rounds with. If this fails, the
/// refusal names a bit that is refused in its turn.
#[test]
fn a_bit_named_for_a_short_stretch_is_one_of_its_kind() {
    assert_eq!(narrower_bit(2.045, 4.08), "no bit of this kind passes there.");
    assert_eq!(narrower_bit(2.1, 4.08), "choose a bit no more than 4.2 mm wide.");
    assert_eq!(narrower_bit(0.45, 0.1), "choose a bit no more than 0.9 mm wide.");
    assert_eq!(narrower_bit(0.04, 0.1), "no bit of this kind passes there.");
}
