//! A thread cut as it is drawn, held against the part that has it: by the list a sound one is said to
//! be sound, and one that goes wrong is found.

use super::super::lathe_roughed::moves_of;
use super::super::turning_tasks::{part_off, to};
use super::checked::{cuts, listed_of};
use super::drawn_cut::{drawn, starts, task};
use super::*;
use crate::around::{cut_into, lines_of, run_meaning, Around, RoundMove};
use crate::asked::turning::{as_asked, lines_asked};
use crate::axis::module_of;
use crate::build::groove_asked;
use crate::build::turning_tasks::OnTheAxis;
use crate::drawn_threads::tests::{End, Screw};
use crate::views::Shape;

/// Nothing is said of it by the list, on a bar turned down first and looked at from more sides after it.
fn is_sound(screw: Screw, off: f64, thinner: f64) {
    let part = screw.part(off);
    let mut scene = drawn(&part, Far::Tailstock, |task| task.thinner = thinner);
    scene.p.steps.extend([to("aslant", 37.0), to("under", 180.0)]);
    let t = listed_of(&scene, part);
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
        assert!(!went.warnings.iter().any(|line| line.starts_with("Cuts into") || line.contains("not checked")), "{:?}", went.warnings);
    }
    assert_eq!(cuts(&t), [], "{screw:?} {thinner}");
}

const M6: fn() -> Screw = || Screw::of(6.0, 1.0);

#[test]
fn as_it_is_drawn() {
    is_sound(Screw { chamfer: true, end: End::Relief, ..M6() }, 0.01, 0.0);
}

#[test]
fn of_rough_triangles() {
    is_sound(Screw { chamfer: true, end: End::Chamfer, starts: 2, hand: Hand::Left, ..Screw::of(10.0, 1.5) }, 0.05, 0.0);
}

#[test]
fn one_that_fades_out() {
    is_sound(Screw { end: End::Fades, ..M6() }, 0.01, 0.0);
}

#[test]
fn a_round_root() {
    is_sound(Screw { round: true, ..Screw::of(10.0, 1.5) }, 0.01, 0.0);
}

#[test]
fn a_round_root_of_a_coarse_pitch() {
    is_sound(Screw { round: true, ..Screw::of(10.0, 2.5) }, 0.01, 0.0);
}

#[test]
fn thinner_by_a_shoulder() {
    is_sound(Screw { chamfer: true, end: End::Shoulder, ..M6() }, 0.01, 0.2);
}

#[test]
fn thinner_and_fading_out() {
    is_sound(Screw { end: End::Fades, hand: Hand::Left, ..M6() }, 0.01, 0.2);
}

#[test]
fn thinner_and_ending_in_the_bar() {
    is_sound(Screw { end: End::Square, ..M6() }, 0.01, 0.2);
}

/// Then more stands than the part has, and nothing is cut into it.
#[test]
fn thicker() {
    is_sound(Screw { chamfer: true, end: End::Relief, ..M6() }, 0.01, -0.2);
}

/// A pocket over the crests is found: nothing of the part is let off for the thread, nor more than
/// what is taken off.
fn another_steps_cut_is_found(thinner: f64) {
    let part = M6().part(0.01);
    let mut scene = super::super::driven::drawn(drawn(&part, Far::Tailstock, |task| task.thinner = thinner), LOW + 3.0, LOW + 9.0);
    scene.p.steps.push(crate::turn::tests::pocket("pocket", 0, 1.5));
    let found = cuts(&listed_of(&scene, part));
    let of = |what: &str| found.iter().find(|(said, _)| said == what).map_or(0.0, |(_, most)| *most);
    assert!(of("pocket took") > 0.4 && of("the end") > 0.4, "{thinner} {found:?}");
    assert_eq!((of("x round"), of("x took")), (0.0, 0.0), "{thinner} {found:?}");
}

#[test]
fn another_steps_cut_in_the_crests_is_found() {
    another_steps_cut_is_found(0.0);
}

#[test]
fn another_steps_cut_in_the_crests_of_a_thinner_one_is_found() {
    another_steps_cut_is_found(0.2);
}

/// What is found of the thread's own cut with its moves changed, as the list checks them.
fn found(screw: Screw, thinner: f64, change: impl Fn(&mut RoundMove)) -> f64 {
    let scene = drawn(&screw.part(0.01), Far::Tailstock, |task| task.thinner = thinner);
    let file = file_of(&scene).unwrap();
    let mut moves = moves_of(&scene.p, &file, module_of(&scene.p).a_sign);
    moves.iter_mut().filter(|m| !m.rapid).for_each(change);
    let tools = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let uncut = Around::uncut(Shape::Round { diameter: 8.0 }, 100.0, 0.05);
    let mut bar = uncut.clone();
    run_meaning(&mut bar.cutting(), &moves, &tools, 1800.0, None, None);
    let part = lines_of(&OnTheAxis::about(&scene.p, &scene.parts.get(1).unwrap().as_given()), &uncut);
    let groove = groove_asked(&scene.p, 1, &scene.parts);
    // As it is drawn nothing is let off.
    assert_eq!(groove.is_some(), thinner > 0.0);
    let asked = groove.map_or(Vec::new(), |groove| lines_asked(&groove, &part, &bar));
    cut_into(&as_asked(&part, &asked), &uncut.map().z, &bar, 0.05).map_or(0.0, |cut| cut.most)
}

fn deeper(by: f64) -> impl Fn(&mut RoundMove) {
    move |m| {
        m.stroke.from[2] -= by;
        m.stroke.to[2] -= by;
    }
}

/// As it is written, 0.1 mm deeper, the other way round the bar, of another lead, and half a pitch along
/// it: each as it is drawn and 0.2 thinner.
macro_rules! moves_that_go_wrong {
    ($($name:ident: $thinner:expr, $change:expr, $is:expr;)*) => {$(
        #[test]
        fn $name() {
            let most = found(M6(), $thinner, $change);
            assert!($is(most), "{most}");
        }
    )*};
}

const NONE: fn(f64) -> bool = |most| most == 0.0;
const A_TENTH: fn(f64) -> bool = |most| (most - 0.1).abs() < 0.03;
const MUCH: fn(f64) -> bool = |most| most > 0.5;

fn turned_back(m: &mut RoundMove) {
    m.stroke.turned = m.stroke.turned.map(|a| 180.0 - a);
}

fn of_another_lead(m: &mut RoundMove) {
    (m.stroke.from[0], m.stroke.to[0]) = (LOW + (m.stroke.from[0] - LOW) * 1.05, LOW + (m.stroke.to[0] - LOW) * 1.05);
}

fn half_a_pitch_on(m: &mut RoundMove) {
    (m.stroke.from[0], m.stroke.to[0]) = (m.stroke.from[0] + 0.5, m.stroke.to[0] + 0.5);
}

moves_that_go_wrong! {
    nothing_is_found_as_it_is_written: 0.0, |_| (), NONE;
    nothing_is_found_of_a_thinner_one_as_it_is_written: 0.2, |_| (), NONE;
    deeper_is_found: 0.0, deeper(0.1), A_TENTH;
    a_thinner_one_deeper_is_found: 0.2, deeper(0.1), A_TENTH;
    the_other_way_round_is_found: 0.0, turned_back, MUCH;
    a_thinner_one_the_other_way_round_is_found: 0.2, turned_back, MUCH;
    another_lead_is_found: 0.0, of_another_lead, MUCH;
    a_thinner_one_of_another_lead_is_found: 0.2, of_another_lead, MUCH;
    half_a_pitch_along_is_found: 0.0, half_a_pitch_on, MUCH;
    a_thinner_one_half_a_pitch_along_is_found: 0.2, half_a_pitch_on, MUCH;
}

/// Where the drawing is shallower than its root no more is let off than is taken off: moves that go down
/// to the root all through the fade.
fn deeper_in_a_fade_is_found(thinner: f64) {
    let fades = Screw { end: End::Fades, ..M6() };
    let root = (4.7732 - thinner) / 2.0;
    let most = found(fades, thinner, move |m| for p in [&mut m.stroke.from, &mut m.stroke.to] {
        if (LOW + 8.0..LOW + 9.5).contains(&p[0]) {
            p[2] = root;
        }
    });
    assert!(most > 0.3, "{thinner}: {most}");
}

#[test]
fn deeper_than_drawn_in_a_fade_is_found() {
    deeper_in_a_fade_is_found(0.0);
}

#[test]
fn a_thinner_one_deeper_than_that_in_a_fade_is_found() {
    deeper_in_a_fade_is_found(0.2);
}

/// The bar is as thick as the drawn root, less what is taken off, for the steps after it.
#[test]
fn the_drawn_root_is_how_thick_the_bar_is() {
    let part = Screw::of(4.0, 0.7).part(0.01);
    let neck = |thinner: f64, neck: f64| {
        // On a rod as thick as the thread, with no profile above that would leave the bar thinner.
        let mut scene = of_the(part.clone(), Far::Tailstock, 4.0, step("x", Vec::new(), Task::BarThread(BarThread { tool_id: Some("v".into()), thinner, ..BarThread::new(1) })));
        let picked = starts(&scene, &part)[0];
        task(&mut scene).drawn = Some(picked);
        scene.p.steps.push(part_off("off", |task| task.neck = neck));
        build_listed(&scene.p, "off", Part::Pocket, None, None, &scene.parts).err()
    };
    let said = |least: &str, neck: &str| Some(vec![format!("A neck of {neck} mm cannot be left: the thread of \"x\" above goes {least} mm thick past the part's low end. Leave a neck of {least} mm or less.")]);
    // 4 less 1.2268 times 0.7 is 3.141.
    assert_eq!(neck(0.0, 3.3), said("3.14", "3.3"));
    assert_eq!(neck(0.1, 3.1), said("3.04", "3.1"));
    assert_eq!(neck(0.0, 3.1), None);
}
