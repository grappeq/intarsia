//! What a list says is loose of a bar on the 4th axis: what reaches the chuck never, what
//! reaches a second one never, what reaches a tailstock alone unless a parting off by the
//! chuck cut it off, and all else. On a bar 14 across, 86 long, with part 1 from 20 to 35 and
//! part 2 from 45 to 60 along it.

use super::driven::{drawn, two};
use super::lathe_roughed::{BAR, LOW};
use super::part_off_far::far_off;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::against::Maps;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{about_the_axis, turned};
use crate::model::Triangle;
use crate::sim::ProblemKind;
use crate::timeline::{timeline_given, Cache, StepRun, Timeline};
use crate::turn::tests::pocket;

fn near_off(id: &str, model: u32, neck: f64) -> Step {
    part_off(id, |task| (task.model, task.neck) = (model, neck))
}

fn of_part_2(id: &str) -> Step {
    lathe(id, |task| task.model = 2)
}

/// The maps of all the parts; with `edges` those for each angle too.
fn maps_of(scene: &Scene, edges: bool) -> Maps {
    let p = &scene.p;
    let placed = &p.design.as_ref().unwrap().models;
    let own: Vec<Vec<Triangle>> = placed.iter().map(|placed| scene.parts.of(placed).unwrap().triangles().to_vec()).collect();
    let mut maps = crate::timeline::tests::maps_of(p, &placed.iter().map(|placed| placed.id).zip(own.clone()).collect::<Vec<_>>());
    for (placed, own) in placed.iter().zip(&own).filter(|_| edges) {
        crate::between::edge_maps::give(&mut maps, p, own, placed);
        crate::between::round_maps::give_round(&mut maps, p, own, placed);
    }
    maps
}

fn with(scene: &Scene, cache: &mut Cache, maps: Option<&Maps>) -> Timeline {
    let t = timeline_given(&scene.p, cache, maps, &scene.parts).unwrap();
    assert!(t.steps.iter().all(|went| went.errors.is_empty()), "{:?}", t.steps.iter().map(|went| (&went.step_id, &went.errors)).collect::<Vec<_>>());
    t
}

fn ran(scene: &Scene) -> Timeline {
    with(scene, &mut Cache::default(), Some(&maps_of(scene, true)))
}

fn sentences(went: &StepRun) -> Vec<&str> {
    went.warnings.iter().filter(|line| line.contains(" loose once cut ")).map(String::as_str).collect()
}

/// Of each step that says anything is loose: its id, the first words of what it says, and the
/// parts it cut loose.
fn loose(t: &Timeline) -> Vec<(&str, String, Vec<u32>)> {
    let of = |went: &'_ StepRun| {
        let said: Vec<&str> = sentences(went).into_iter().map(|line| line.split(", ").next().unwrap()).collect();
        (said.join("; "), went.cut_loose.iter().map(|loose| loose.model).collect::<Vec<_>>())
    };
    t.steps.iter().map(|went| (went.step_id.as_str(), of(went))).filter(|(_, (said, parts))| !(said.is_empty() && parts.is_empty())).map(|(id, (said, parts))| (id, said, parts)).collect()
}

/// By which step each part is cut loose, at the end.
fn loose_parts(t: &Timeline) -> Vec<Option<&str>> {
    t.models.iter().map(|model| model.cut_loose.as_ref().map(|loose| loose.step_id.as_str())).collect()
}

const HELD: [Far; 2] = [Far::Tailstock, Far::Chuck(4.0)];

/// Two parts, parted off from the far end in, the last piece by the chuck being the shortest:
/// `below` profiles of both or alone.
fn never_loose(far: Far, below: bool) {
    let profiles = if below { vec![of_part_2("b"), lathe("a", |_| ())] } else { vec![] };
    for neck in [0.0, -0.2] {
        let steps = [profiles.clone(), vec![far_off("far 2", 2, 2.0), near_off("near 2", 2, 2.0), far_off("far 1", 1, neck), near_off("near 1", 1, 2.0)]].concat();
        let t = ran(&two(far, steps));
        let expected = match far {
            Far::Tailstock => vec![("far 1", "The part \"part2.step\" is cut free".to_string(), vec![2])],
            _ => vec![],
        };
        assert_eq!(loose(&t), expected, "{neck}");
        assert_eq!(loose_parts(&t), [None, matches!(far, Far::Tailstock).then_some("far 1")]);
    }
}

#[test]
fn on_a_tailstock_the_part_by_the_chuck_is_never_loose() {
    never_loose(HELD[0], false);
}

#[test]
fn on_a_tailstock_below_profiles_the_part_by_the_chuck_is_never_loose() {
    never_loose(HELD[0], true);
}

#[test]
fn in_a_second_chuck_no_part_is_loose() {
    never_loose(HELD[1], false);
}

#[test]
fn in_a_second_chuck_below_profiles_no_part_is_loose() {
    never_loose(HELD[1], true);
}

/// What a far parting off frees with no part in it is said by its own line alone, however long:
/// the part's low end is at `low`.
fn said_once(far: Far, low: f64) {
    for neck in [0.0, -0.2] {
        let part = about_the_axis(&turned(&[[0.0, 5.0], [8.0, 5.0], [14.0, 3.0]], 48), 7.0);
        let scene = Scene::bar_of(BarShape::Round, far, BAR).with(&part, low, [0.0; 2]).steps(vec![lathe("p", |_| ()), far_off("far", 1, neck), near_off("near", 1, 2.0)]);
        assert_eq!(loose(&ran(&scene)), [], "{neck} {low}");
        assert_eq!(loose(&with(&scene, &mut Cache::default(), None)), [], "{neck} {low}");
    }
}

#[test]
fn a_long_piece_cut_through_on_a_tailstock_is_said_once() {
    said_once(HELD[0], LOW);
}

#[test]
fn a_short_piece_cut_through_on_a_tailstock_is_said_once() {
    said_once(HELD[0], 50.0);
}

#[test]
fn a_long_piece_cut_through_in_a_second_chuck_is_said_once() {
    said_once(HELD[1], LOW);
}

#[test]
fn a_short_piece_cut_through_in_a_second_chuck_is_said_once() {
    said_once(HELD[1], 50.0);
}

/// A part whose map is not at hand is in the piece all the same, and is not named.
#[test]
fn a_part_that_is_not_checked_is_not_passed_over() {
    let scene = two(Far::Tailstock, vec![far_off("far", 1, 0.0)]);
    let t = with(&scene, &mut Cache::default(), None);
    assert_eq!(loose(&t), [("far", "One piece is cut free".to_string(), vec![])]);
}

/// By the chuck the last cut leaves all between it and what holds the far end, and nothing is
/// loose. One cut off further out too is.
#[test]
fn right_through_by_the_chuck_the_far_end_holds() {
    for far in HELD {
        assert_eq!(loose(&ran(&two(far, vec![near_off("near", 1, 0.0)]))), []);
        assert_eq!(loose(&ran(&two(far, vec![far_off("far", 2, 2.0), lathe("a", |_| ()), near_off("near", 1, 0.0)]))), []);
        let across = across(two(far, vec![pocket("across", 0, 14.0), near_off("near", 1, 0.0)]), [64.0, 72.0]);
        let t = ran(&across);
        let tail = matches!(far, Far::Tailstock).then(|| ("across", "One piece is cut free".to_string(), vec![]));
        let expected: Vec<_> = tail.into_iter().chain([("near", "The parts \"part1.step\" and \"part2.step\" are cut free together".to_string(), vec![1, 2])]).collect();
        assert_eq!(loose(&t), expected);
    }
}

/// With its drawn shape 0 all across the bar over a stretch of it, and an end mill as long.
fn across(mut scene: Scene, [from, to]: [f64; 2]) -> Scene {
    scene = drawn(scene, from, to);
    scene.p.design.as_mut().unwrap().regions[0].outer = vec![[from, -3.0], [to, -3.0], [to, 17.0], [from, 17.0]];
    scene.p.tools.iter_mut().find(|tool| tool.id == "t-endmill").unwrap().flute_length = Some(30.0);
    scene
}

/// A pocket across the bar, in a list that turns it and in one of quarter turns alone, where
/// the parts have five sides.
#[test]
fn a_pocket_across_the_bar() {
    for (far, holds) in [(Far::Free, false), (Far::Tailstock, false), (Far::Chuck(4.0), true)] {
        for turning in [false, true] {
            for shape in [BarShape::Round, BarShape::Rectangular] {
                for angle in [0.0, 180.0] {
                    let part = about_the_axis(&turned(&[[0.0, 5.0], [15.0, 5.0]], if turning { 48 } else { 5 }), 7.0);
                    let mut steps = vec![to("t", angle), pocket("across", 0, 14.0)];
                    if turning {
                        steps.insert(0, lathe("a", |task| task.to = Some(6.0)));
                    }
                    let scene = Scene::bar_of(shape, far, BAR).with(&part, 20.0, [0.0; 2]).with(&part, 45.0, [0.0; 2]).steps(steps);
                    let t = ran(&across(scene, [37.0, 42.0]));
                    let expected = if holds { vec![] } else { vec![("across", "The part \"part2.step\" is cut free".to_string(), vec![2])] };
                    assert_eq!(loose(&t), expected, "{shape:?} {turning} {angle}");
                }
            }
        }
    }
}

/// At a slant, and with no map of the parts for that angle: by where they are along the bar.
#[test]
fn a_bar_cut_through_at_a_slant() {
    let steps = || vec![to("t", 37.3), of_part_2("b"), far_off("far", 1, -0.2), to("back", 0.0)];
    let scene = two(Far::Tailstock, steps());
    for edges in [true, false] {
        let t = with(&scene, &mut Cache::default(), Some(&maps_of(&scene, edges)));
        assert_eq!(loose(&t), [("far", "The part \"part2.step\" is cut free".to_string(), vec![2])], "{edges}");
        assert_eq!(loose_parts(&t), [None, Some("far")]);
    }
}

/// A leaf of the bar less than a tenth thick holds nothing; one of a fifth does. In a list of
/// quarter turns alone too.
#[test]
fn a_leaf_counts_as_cut() {
    for turning in [false, true] {
        for (left, holds) in [(0.05, false), (0.2, true)] {
            let mut steps = vec![pocket("across", 0, 14.0 - left)];
            if turning {
                steps.insert(0, lathe("a", |task| task.to = Some(6.0)));
            }
            let t = ran(&across(two(Far::Tailstock, steps), [37.0, 42.0]));
            assert_eq!(loose(&t).is_empty(), holds, "{turning} {left}: {:?}", loose(&t));
        }
    }
}

/// What is loose is kept: the list gone on with from its cache says what one taken through at
/// once does, and twice the same.
#[test]
fn a_list_gone_on_with_says_the_same() {
    let steps = [of_part_2("b"), far_off("far 1", 1, 0.0), lathe("a", |_| ()), near_off("near 1", 1, 2.0)];
    let mut cache = Cache::default();
    for count in 1..=steps.len() {
        let scene = two(Far::Tailstock, steps[..count].to_vec());
        let maps = maps_of(&scene, true);
        let on = with(&scene, &mut cache, Some(&maps));
        let anew = with(&scene, &mut Cache::default(), Some(&maps));
        assert_eq!(on.steps.iter().map(|went| (&went.warnings, &went.cut_loose)).collect::<Vec<_>>(), anew.steps.iter().map(|went| (&went.warnings, &went.cut_loose)).collect::<Vec<_>>());
        assert_eq!(loose_parts(&on), [None, (count > 1).then_some("far 1")]);
        let gcode = |t: &Timeline| t.files.iter().map(|file| file.built.as_ref().unwrap().gcode.clone()).collect::<Vec<_>>();
        assert_eq!(gcode(&on), gcode(&anew));
    }
}

/// A step of a list of quarter turns shown by itself: the short piece in the chuck is no
/// piece cut free, and the long one is where no second chuck holds it. That one says so.
#[test]
fn a_step_shown_by_itself() {
    for (far, loose) in [(Far::Free, true), (Far::Tailstock, true), (Far::Chuck(4.0), false)] {
        let scene = across(two(far, vec![pocket("x", 0, 14.0)]), [8.0, 14.0]);
        let checks = preview(&scene.p, "x", Part::Pocket).unwrap().checks;
        assert_eq!(checks.len(), 1, "{checks:?}");
        if loose {
            assert!(checks[0].starts_with("One piece is cut free, about 7") && checks[0].contains("middle at X 5"), "{checks:?}");
        } else {
            assert_eq!(checks[0], format!("{NOT_DRIVEN}14 mm from the jaws' tips on, and nothing drives that piece."));
        }
    }
}

/// One left less than a tenth thick by itself is cut through too, as in the list.
#[test]
fn a_leaf_counts_as_cut_in_a_step_shown_by_itself() {
    for (left, cut) in [(0.0, true), (0.05, true), (0.2, false)] {
        for far in [Far::Free, Far::Tailstock, Far::Chuck(4.0)] {
            let scene = across(two(far, vec![pocket("x", 0, 14.0 - left)]), [37.0, 42.0]);
            let checks = preview(&scene.p, "x", Part::Pocket).unwrap().checks;
            let begins = if matches!(far, Far::Chuck(_)) { NOT_DRIVEN } else { "One piece is cut free, " };
            assert_eq!(checks.iter().map(|line| line.starts_with(begins)).collect::<Vec<_>>(), vec![true; usize::from(cut)], "{left}: {checks:?}");
        }
    }
}

const NOT_DRIVEN: &str = "The bar is cut through: the second chuck alone holds the piece from ";

/// Of each step that says a second chuck alone holds a piece: its id and the line.
fn not_driven(t: &Timeline) -> Vec<(&str, &str)> {
    t.steps.iter().flat_map(|went| went.warnings.iter().filter(|line| line.starts_with(NOT_DRIVEN)).map(|line| (went.step_id.as_str(), line.as_str()))).collect()
}

fn from_50(parts: &str) -> String {
    format!("{NOT_DRIVEN}50 mm from the jaws' tips on{parts}, and nothing drives that piece.")
}

/// Part 1 from 20 and part 2 from 55, and the shape 0 across the bar between them.
fn apart(far: Far, steps: Vec<Step>) -> Scene {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    across(Scene::bar_of(BarShape::Round, far, BAR).with(&part, 20.0, [0.0; 2]).with(&part, 55.0, [0.0; 2]).steps(steps), [42.0, 50.0])
}

/// A pocket right through leaves part 2 in the second chuck, where nothing drives it: that
/// step says so, once, and calls nothing loose. The file is not to be run for it either.
#[test]
fn what_a_pocket_leaves_in_the_second_chuck_is_said_once() {
    let steps = || vec![pocket("across", 0, 14.0), of_part_2("b"), pocket("again", 0, 14.0)];
    for angle in [0.0, 180.0] {
        let scene = apart(Far::Chuck(4.0), [vec![to("t", angle)], steps()].concat());
        for maps in [Some(maps_of(&scene, true)), Some(maps_of(&scene, false)), None] {
            let t = with(&scene, &mut Cache::default(), maps.as_ref());
            assert_eq!(not_driven(&t), [("across", from_50(", with \"part2.step\" in it").as_str())]);
            assert_eq!(loose(&t), []);
            assert_eq!(t.models.iter().filter(|model| model.cut_loose.is_some()).count(), 0);
            let went = t.steps.iter().find(|went| went.step_id == "across").unwrap();
            assert!(went.warnings.iter().filter(|line| line.starts_with(NOT_DRIVEN)).all(|line| !line.contains("loose") && !line.contains("thrown")));
            assert!(went.problems.iter().any(|problem| problem.kind == ProblemKind::ToAxis), "{:?}", went.problems);
            assert!(t.files.iter().any(|file| file.step_ids.iter().any(|id| id == "b") && file.problems.iter().any(|problem| problem.kind == ProblemKind::ToAxis)));
        }
    }
    // On a tailstock it is loose, and no chuck is spoken of.
    let t = ran(&apart(Far::Tailstock, steps()));
    assert_eq!((not_driven(&t), loose(&t)), (vec![], vec![("across", "The part \"part2.step\" is cut free".to_string(), vec![2])]));
}

/// Where the cut goes into part 2, a piece of it is there; in a list of quarter turns alone the
/// line is the same.
#[test]
fn a_piece_of_a_part_in_the_second_chuck_is_named_as_one() {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    let scene = across(Scene::bar_of(BarShape::Round, Far::Chuck(4.0), BAR).with(&part, 40.0, [0.0; 2]).steps(vec![pocket("across", 0, 14.0)]), [42.0, 50.0]);
    for maps in [Some(maps_of(&scene, true)), None] {
        assert_eq!(not_driven(&with(&scene, &mut Cache::default(), maps.as_ref())), [("across", from_50(", with a piece of \"part1.step\" in it").as_str())]);
    }
}

/// The lines of a parting off right through say it themselves, at either end.
#[test]
fn a_parting_off_right_through_says_it_itself() {
    for steps in [vec![far_off("off", 1, 0.0)], vec![far_off("off", 1, -0.2)], vec![near_off("off", 2, 0.0)]] {
        let t = ran(&apart(Far::Chuck(4.0), steps));
        assert_eq!((not_driven(&t), loose(&t)), (vec![], vec![]));
        let own = t.steps[0].part.as_ref().unwrap().as_ref().as_ref().unwrap();
        assert!(own.before.iter().any(|line| line.contains(" is cut free")), "{:?}", own.before);
    }
}

/// All that a list says, and its files.
fn all(t: &Timeline) -> String {
    let steps: Vec<_> = t.steps.iter().map(|went| (&went.step_id, &went.warnings, &went.problems, &went.cut_loose, went.part.as_ref().map(|part| part.as_ref().as_ref().map(|own| (&own.before, &own.warnings, &own.gcode))))).collect();
    let files: Vec<_> = t.files.iter().map(|file| (&file.problems, file.built.as_ref().map(|built| (&built.before, &built.gcode)))).collect();
    format!("{steps:?} {files:?}")
}

/// A pocket above a far parting off put in, changed, suppressed and taken out, through one
/// cache: nothing stays of what the list was before.
#[test]
fn a_pocket_above_a_far_parting_off_leaves_no_old_line() {
    let list = |above: Option<Step>| apart(Far::Chuck(4.0), above.into_iter().chain([far_off("far", 1, 0.0), lathe("a", |_| ())]).collect());
    let deep = |deep: f64| Some(pocket("across", 0, deep));
    let suppressed = Some(Step { suppressed: true, ..pocket("across", 0, 14.0) });
    let mut cache = Cache::default();
    for above in [None, deep(14.0), deep(1.0), deep(14.0), suppressed, deep(13.95), None] {
        let scene = list(above);
        let maps = maps_of(&scene, true);
        let on = all(&with(&scene, &mut cache, Some(&maps)));
        assert_eq!(on, all(&with(&scene, &mut Cache::default(), Some(&maps))));
    }
}

/// The line of a far parting off, and the refusal of a step past it.
fn words(far: Far, above: Vec<Step>, region: [f64; 2]) -> [String; 2] {
    let steps = |last: Vec<Step>| across(two(far, [above.clone(), vec![far_off("far", 1, 0.0)], last].concat()), region);
    let built = |scene: &Scene, id: &str| build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts);
    let line = built(&steps(vec![]), "far").unwrap().before.into_iter().find(|line| line.contains("is cut free at its far end")).unwrap();
    [line, built(&steps(vec![near_off("x", 2, 2.0)]), "x").unwrap_err().concat()]
}

#[test]
fn the_words_say_what_holds_the_bar_past_the_slot() {
    let line = |rest: &str| format!("\"part1.step\" is cut free at its far end, 35 mm from the jaws' tips: only the chuck holds it then{rest}");
    let refused = |why: &str| format!("\"far\" above cuts the bar through, and this step cuts past its slot: {why}. Move this step above it.");
    let loose = [line(", and the bar past it is loose."), refused("that piece is loose")];
    let held = [line(". Nothing drives the bar past it, and what of that does not reach the second chuck is loose."), refused("nothing drives that piece")];
    let further = || vec![far_off("a", 2, 0.0)];
    let [short, long] = [[22.0, 30.0], [64.0, 72.0]];
    assert_eq!(words(Far::Tailstock, vec![], short), loose);
    assert_eq!(words(Far::Chuck(4.0), vec![], short), held);
    assert_eq!(words(Far::Chuck(4.0), vec![Step { suppressed: true, ..far_off("a", 2, 0.0) }], short), held);
    assert_eq!(words(Far::Chuck(4.0), vec![far_off("a", 2, 2.0)], short), held);
    assert_eq!(words(Far::Chuck(4.0), further(), short)[0], loose[0]);
    assert_eq!(words(Far::Tailstock, further(), short)[0], loose[0]);
    assert_eq!(words(Far::Chuck(4.0), vec![pocket("flat", 0, 1.0)], short), held);
    assert_eq!(words(Far::Chuck(4.0), vec![pocket("across", 0, 14.0)], long), held);
}

/// Cut off further out by a pocket, the piece past the slot is loose though it was in a second
/// chuck: the line does not say so, and so the simulation does.
#[test]
fn a_piece_between_two_cuts_is_loose() {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    for far in HELD {
        let scene = Scene::bar_of(BarShape::Round, far, BAR).with(&part, 20.0, [0.0; 2]).steps(vec![pocket("across", 0, 14.0), far_off("far", 1, 0.0)]);
        let t = ran(&across(scene, [64.0, 72.0]));
        let one = |id: &'static str| (id, "One piece is cut free".to_string(), vec![]);
        assert_eq!(loose(&t), [one(if matches!(far, Far::Tailstock) { "across" } else { "far" })]);
    }
    // By another parting off: that line says it, and names the part in it.
    let t = ran(&two(Far::Chuck(4.0), vec![far_off("a", 2, 0.0), far_off("b", 1, 0.0)]));
    assert_eq!(loose(&t), [("b", "The part \"part2.step\" is cut free".to_string(), vec![2])]);
}
