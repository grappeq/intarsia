//! A bar that stands thicker beside the thread than the part: past an end that is free in the drawing,
//! where a profile leaves a stem as long as its mill is wide and the bar goes on past that, and beside a
//! stretch in the middle. The V's own edges may cut there. Its shank and its side over them may not,
//! and that refuses the step.

use super::super::turning_tasks::lathe;
use super::drawn_cut::{drawn, task};
use super::*;
use crate::drawn_threads::tests::Screw;
use crate::timeline::{timeline_given, Cache};

const PEG: f64 = 2.97;
const LONG: f64 = 6.0;

/// A V whose edges are so long, on a shank so wide from there on.
fn with(id: &str, diameter: f64, angle: f64, edges: f64, shank: f64) -> Tool {
    Tool { flute_length: Some(edges), shoulder_length: Some(edges), shank_diameter: shank, ..v(id, diameter, 0.05, angle) }
}

/// A thread over all of a plain peg in a round bar so thick, which is turned down to the peg with a mill of
/// 3.175: the stem goes 3.175 past either end, and the V's middle 0.446.
fn turned_in(thick: f64, tool: Tool) -> Scene {
    let mut scene = in_a(Far::Tailstock, thick, &[[0.0, PEG], [LONG, PEG]], thread(0.0, LONG, |task| task.tool_id = Some(tool.id.clone())));
    scene.p.tools.push(tool);
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    scene
}

fn why(scene: &Scene) -> String {
    file_of(scene).map(|_| ()).unwrap_err().join("\n")
}

fn is_cut(scene: &Scene) {
    assert_eq!(file_of(scene).map(|_| ()), Ok(()));
}

/// The list runs its files over the bar as it is and finds nothing: neither a shank nor a side in material.
fn is_sound(scene: &Scene) {
    let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
}

const MEND: &str = "would run into it. Turn the bar down further there by a lathe profile with a wider mill above this step, or take a cutter with more room over its tip.";

fn on_a_shank() -> Tool {
    with("on six", 1.2, 60.0, 2.0, 6.0)
}

/// The shank comes 3 past the V's middle, and so 3.45 past the end.
#[test]
fn a_shank_that_comes_past_the_stem_is_refused() {
    let shank = format!("and the shank of \"on six\", 6 mm wide from 2 mm over its tip on, {MEND}");
    assert_eq!(why(&turned_in(12.0, on_a_shank())), format!("The bar still stands 12 mm thick 3.16 mm past the thread's low end, {shank}"));
    // Held by a second chuck, and with nothing past the far end, which a profile then turns away.
    for far in [Far::Chuck(20.0), Far::Free] {
        let mut scene = in_a(far, 12.0, &[[0.0, PEG], [LONG, PEG]], thread(0.0, LONG, |task| task.tool_id = Some("on six".into())));
        scene.p.tools.push(on_a_shank());
        scene.p.steps.insert(0, lathe("turned", |_| ()));
        assert_eq!(why(&scene), format!("The bar still stands 12 mm thick 3.16 mm past the thread's low end, {shank}"));
    }
}

/// At the far end alone: a thread that ends in the middle of its peg at the low one.
#[test]
fn a_shank_past_the_far_end_alone_is_refused() {
    let mut scene = turned_in(12.0, on_a_shank());
    let Task::BarThread(task) = &mut scene.p.steps[1].task else { unreachable!() };
    task.from = Some(3.0);
    assert!(why(&scene).starts_with("The bar still stands 12 mm thick 3.16 mm past the thread's far end, and the shank of "), "{}", why(&scene));
}

/// What the refusal says to do is enough: a mill of 4, or a shank no wider than the V.
#[test]
fn a_wider_mill_mends_it() {
    let mut scene = turned_in(12.0, on_a_shank());
    turned_wider(&mut scene);
    is_sound(&scene);
}

#[test]
fn a_shank_as_wide_as_the_v_is_sound() {
    is_sound(&turned_in(12.0, with("as wide", 1.2, 60.0, 4.0, 1.2)));
}

/// The bar's skin is 3.65 over the root, and 2.71 from the V's middle.
#[test]
fn a_shank_is_refused_from_where_it_meets_the_bar() {
    let at = |from: f64, wide: f64| file_of(&turned_in(12.0, with("one", 1.2, 60.0, from, wide))).is_ok();
    assert_eq!([at(3.6, 6.0), at(3.7, 6.0)], [false, true]);
    assert_eq!([at(2.0, 5.6), at(2.0, 5.3)], [false, true]);
}

/// Just over the bar the list finds it sound too.
#[test]
fn a_shank_just_over_the_bar_is_sound() {
    is_sound(&turned_in(12.0, with("one", 1.2, 60.0, 3.7, 6.0)));
}

/// A V as wide as its shank whose edges are 1 mm long. In a bar of 12 its slanted side goes over the
/// bar, and in one of 20 into it.
#[test]
fn the_side_over_the_edges_is_refused() {
    let short = || with("short", 6.0, 60.0, 1.0, 6.0);
    is_cut(&turned_in(12.0, short()));
    assert_eq!(why(&turned_in(20.0, short())), format!("The bar still stands 20 mm thick 3.16 mm past the thread's low end, and the side of \"short\", which cuts no higher than 1 mm over its tip, {MEND}"));
}

/// Of a sharp V the side is steep: it goes 10 up over the 2.71 to the bar.
#[test]
fn a_sharp_v_with_short_edges() {
    let sharp = |thick: f64| file_of(&turned_in(thick, with("sharp short", 6.0, 30.0, 1.5, 6.0))).is_ok();
    assert_eq!([sharp(14.0), sharp(30.0)], [true, false]);
}

/// With no length said its edges are its slanted side, 5.15 high.
#[test]
fn a_v_whose_edges_are_not_said() {
    let v = || Tool { flute_length: None, shoulder_length: None, ..v("bare", 6.0, 0.05, 60.0) };
    is_cut(&turned_in(12.0, v()));
    assert!(why(&turned_in(20.0, v())).contains(", and the side of \"bare\" may run into it. The flute length of \"bare\" is not typed, and it is taken to cut no higher than its slanted side, 5.153 mm over its tip. Type that length, or turn the bar down further there by a lathe profile with a wider mill above this step."));
}

/// In a bar of 16, whose skin is 1 mm over the V's slanted side where that stands, 22 mm of edges that go so
/// deep at once.
fn its_own_edges(stepdown: f64) -> Scene {
    let mut tool = with("long", 6.0, 60.0, 22.0, 6.0);
    tool.cutting[0].stepdown = stepdown;
    turned_in(16.0, tool)
}

/// Its own edges cut the bar past the end as deep as it stands there, no more at once than the row says,
/// and the same file twice.
#[test]
fn the_vs_own_edges_cut_a_thick_bar_depth_by_depth() {
    let scene = its_own_edges(0.3);
    let file = file_of(&scene).unwrap();
    let before = build_listed(&scene.p, "turned", Part::Pocket, None, None, &scene.parts).unwrap();
    let part = turned(&[[LOW, PEG], [LOW + LONG, PEG]], 120);
    let takes = judged(&scene, &file, &part, Some(&before)).takes;
    assert!((0.2..0.4).contains(&takes), "{takes}");
    assert_eq!(file.gcode, file_of(&scene).unwrap().gcode);
}

#[test]
fn the_vs_own_edges_in_a_thick_bar_are_sound() {
    is_sound(&its_own_edges(1.0));
}

/// Edges shorter than the thread is deep, 0.63, whatever stands past it.
#[test]
fn edges_shorter_than_the_thread_is_deep_are_refused() {
    let edges = |edges: f64| turned_in(12.0, with("low", 6.0, 60.0, edges, 6.0));
    assert_eq!(why(&edges(0.6)), "\"low\" cuts no higher than 0.6 mm over its tip, and the thread is 0.63 mm deep: its side would run into the peg.");
    is_cut(&edges(0.63));
}

/// The deeper the thread the lower the shank: under an M3 it meets a bar of 7, and an M10 leaves it over
/// one of 12.
#[test]
fn a_shallow_thread_and_a_deep_one() {
    let of = |diameter: f64, pitch: f64, peg: f64, thick: f64| {
        let mut scene = in_a(Far::Tailstock, thick, &[[0.0, peg], [8.0, peg]], thread(0.0, 8.0, |task| (task.diameter, task.pitch, task.tool_id) = (diameter, pitch, Some("two".into()))));
        scene.p.tools.push(with("two", 2.0, 60.0, 2.0, 6.0));
        scene.p.steps.insert(0, lathe("turned", |_| ()));
        file_of(&scene).is_ok()
    };
    assert_eq!([of(3.0, 0.5, 1.485, 7.0), of(3.0, 0.5, 1.485, 6.0)], [false, true]);
    assert_eq!([of(10.0, 1.5, 4.975, 13.0), of(10.0, 1.5, 4.975, 12.0)], [false, true]);
}

/// In the middle of a long peg that is turned down no further than a little past the thread. There a
/// longer stretch of the profile is enough.
#[test]
fn beside_a_stretch_in_the_middle() {
    let in_the_middle = |to: f64| {
        let mut scene = in_a(Far::Tailstock, 12.0, &[[0.0, PEG], [24.0, PEG]], thread(6.0, 13.0, |task| task.tool_id = Some("on six".into())));
        scene.p.tools.push(on_a_shank());
        scene.p.steps.insert(0, lathe("turned", |task| task.to = Some(to)));
        scene
    };
    let said = why(&in_the_middle(14.0));
    assert!(said.starts_with("The bar still stands 12 mm thick 1") && said.contains(" mm past the thread's far end, and the shank of ") && said.contains(" by a lathe profile above this step, or "), "{said}");
    is_cut(&in_the_middle(18.0));
}

/// A square bar by its corners, 16.97 across.
#[test]
fn a_square_bar() {
    let mut scene = Scene::bar_of(BarShape::Rectangular, Far::Tailstock, [100.0, 12.0]).with(&turned(&[[0.0, PEG], [LONG, PEG]], 120), LOW, [0.0; 2]);
    scene.p.tools.push(on_a_shank());
    let scene = scene.steps(vec![lathe("turned", |_| ()), thread(0.0, LONG, |task| task.tool_id = Some("on six".into()))]);
    assert!(why(&scene).contains("The bar still stands 16.97 mm thick 3.16 mm past the thread's low end, and the shank of \"on six\""), "{}", why(&scene));
}

/// The same of a thread that is drawn on the part.
#[test]
fn a_drawn_thread() {
    let part = Screw::of(6.0, 1.0).part(0.02);
    let with = |thick: f64| {
        let mut scene = drawn(&part, Far::Tailstock, |_| ());
        // As thick as the bar is, the part is to stay on its axis.
        let by = (thick - scene.p.base.thickness) / 2.0;
        scene.p.base.thickness = thick;
        let design = scene.p.design.as_mut().unwrap();
        design.height = thick;
        let model = &mut design.models[0];
        (model.at[1], model.lift) = (model.at[1] + by, model.lift + by);
        let own = std::rc::Rc::new(crate::parts::placed(&part, model));
        scene.parts.insert(1, own);
        scene.p.tools.push(on_a_shank());
        task(&mut scene).tool_id = Some("on six".into());
        scene
    };
    is_cut(&with(8.0));
    let said = why(&with(12.0));
    assert!(said.starts_with("The bar still stands 12 mm thick 3.1") && said.ends_with(&format!(" mm past the thread's low end, and the shank of \"on six\", 6 mm wide from 2 mm over its tip on, {MEND}")), "{said}");
}
