//! The rule of `rapids` over files joined of many steps: what a joined file
//! adds is the way from one step to the next, up before a turn and across
//! after it, with the tool kept in and with it changed, between steps that
//! travel at heights of their own.

use super::no_walls::no_walls;
use super::rapids::keeps;
use super::rapids_drawn::{drawn, of_kind, Section, KINDS, NARROW, ROUND, WIDE, WIDE_ROUND};
use super::run::{all_round, turned_bar};
use super::slant::facing;
use super::slant_tied::{clearing, drilling, held, hole, tied, with, PLAIN};
use super::*;
use crate::build::Built;
use crate::project::Setup;
use crate::timeline::{export, timeline, Cache};
use crate::turn::tests::flat::{turn_to, BAR};

/// `steps`, each to travel at a height of its own over the widest.
fn at_heights(mut steps: Vec<Step>) -> Vec<Step> {
    for (step, safe_height) in steps.iter_mut().filter(|step| step.task.cuts()).zip([5.0, 2.0, 12.5, 3.0, 3.0, 8.0].into_iter().cycle()) {
        step.setup = Some(Setup { safe_height, ..step.setup.unwrap_or_default() });
    }
    steps
}

/// The whole list's one file, twice the same, and the files of some of its
/// steps, keep the rule.
fn all_keep(p: &Project, what: &str) -> Built {
    let t = timeline(p).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{what} {}: {:?}", went.step_id, went.errors);
    }
    assert!(t.files.len() == 1 && t.files[0].errors.is_empty(), "{what}: {:?}", t.files[0].errors);
    let whole = t.files[0].built.clone().unwrap();
    assert_eq!(whole.gcode, timeline(p).unwrap().files[0].built.as_ref().unwrap().gcode, "{what}");
    keeps(p, &whole, true, what);
    let cuts: Vec<String> = p.steps.iter().filter(|step| step.task.cuts()).map(|step| step.id.clone()).collect();
    let mut cache = Cache::default();
    for some in [cuts.iter().step_by(2).cloned().collect::<Vec<_>>(), cuts[1..].to_vec(), vec![cuts[0].clone(), cuts[cuts.len() - 1].clone()]] {
        keeps(p, &export(p, &some, &mut cache).unwrap(), false, &format!("{what} {some:?}"));
    }
    whole
}

/// Every kind of drawn step in one file, at 0 and at 180 in turn: the tool
/// changed and kept, on one side and over a turn.
fn every_kind_in_a_file(section: Section) {
    for tailstock in [false, true] {
        let mut steps = Vec::new();
        for (k, kind) in KINDS.into_iter().enumerate() {
            if k % 3 == 1 {
                steps.push(to(&format!("t{k}"), if k % 2 == 0 { 0.0 } else { 180.0 }));
            }
            steps.push(of_kind(kind));
        }
        let p = drawn(section, tailstock, 40.0, at_heights(steps));
        let file = all_keep(&p, &format!("{section:?} {tailstock}"));
        assert!(file.interpreted.tool_changes.len() > 4 && file.interpreted.turns.len() > file.interpreted.tool_changes.len());
    }
}

#[test]
fn a_file_of_every_kind_of_step_keeps_its_rapids_up() {
    every_kind_in_a_file(NARROW);
}

#[test]
fn a_file_of_every_kind_of_step_keeps_its_rapids_up_on_a_bar_wider_than_the_chuck() {
    every_kind_in_a_file(WIDE);
}

#[test]
fn a_file_of_every_kind_of_step_keeps_its_rapids_up_on_a_round_bar() {
    every_kind_in_a_file(ROUND);
}

#[test]
fn a_file_of_every_kind_of_step_keeps_its_rapids_up_on_a_round_bar_wider_than_the_chuck() {
    every_kind_in_a_file(WIDE_ROUND);
}

/// One tool through all four quarter angles, up at each turn.
#[test]
fn a_file_cut_all_round_keeps_its_rapids_up() {
    let p = turned_bar(at_heights(all_round()));
    let file = all_keep(&p, "all round");
    assert_eq!((file.interpreted.tool_changes.len(), file.interpreted.turns.len()), (1, 4));
}

/// From a quarter angle to slants and back, over a bar that stands higher at
/// one than at another.
#[test]
fn a_file_with_slants_keeps_its_rapids_up() {
    let _open = no_walls();
    let p = held(PLAIN, BAR);
    let mut p = with(&p, at_heights(vec![turn_to("t", 30.0), clearing(&p), drilling(&p), tied(pocket("pocket", hole(&p), 1.0)), turn_to("u", 200.0), facing("under", 1.0), turn_to("v", 90.0), facing("back", 2.0)]));
    let bar = p.base.held.bar_mut().unwrap();
    bar.in_chuck = Some(0.0);
    p.machine.axis.as_mut().unwrap().chuck_diameter = Some(8.0);
    all_keep(&p, "slants");
}
