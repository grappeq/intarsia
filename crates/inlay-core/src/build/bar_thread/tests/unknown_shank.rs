//! A V on a shank wider than it cuts, with none of its lengths typed: the shank is taken to begin where the
//! V reaches its full width, and what is refused or stays without thread for that says so.

use super::super::turning_tasks::lathe;
use super::drawn_cut::{drawn, task};
use super::*;
use crate::drawn_threads::tests::Screw;
use crate::sim::Shank;

const PEG: f64 = 2.97;

/// A V of 60° with a shank so wide and no lengths: one of 1.2 reaches its full width 0.996 over its tip.
fn bare(diameter: f64, shank: f64) -> Tool {
    Tool { flute_length: None, shoulder_length: None, shank_diameter: shank, ..v("bare", diameter, 0.05, 60.0) }
}

fn typed(edges: f64) -> Tool {
    Tool { flute_length: Some(edges), ..bare(1.2, 6.0) }
}

/// A profile turned out of a bar so thick with a mill of 3.175, and an M6 from its low end to `to`.
fn in_a_bar(profile: &[[f64; 2]], thick: f64, to: f64, tool: Tool) -> Scene {
    let mut scene = in_a(Far::Tailstock, thick, profile, thread(0.0, to, |task| task.tool_id = Some("bare".into())));
    scene.p.tools.push(tool);
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    scene
}

fn plain(thick: f64, tool: Tool) -> Scene {
    in_a_bar(&[[0.0, PEG], [6.0, PEG]], thick, 6.0, tool)
}

fn why(scene: &Scene) -> String {
    file_of(scene).map(|_| ()).unwrap_err().join("\n")
}

const TAKEN: &str = "Where the shank of \"bare\" begins is not known: it is 6 mm wide, and taken to begin 0.996 mm over the tip, where the V reaches its full width. Type the cutter's flute length or its shoulder length";

/// Of the other steps nothing is taken for known.
#[test]
fn the_other_steps_know_of_no_shank() {
    assert_eq!(Shank::of(&bare(1.2, 6.0)), None);
}

#[test]
fn it_is_refused_where_it_may_go_into_the_bar() {
    assert_eq!(why(&plain(12.0, bare(1.2, 6.0))), format!("The bar still stands 12 mm thick 3.16 mm past the thread's low end, and the shank of \"bare\" may run into it. {TAKEN}, or turn the bar down further there by a lathe profile with a wider mill above this step."));
}

/// Each thing it says to do is enough, and a length that is typed is believed either way.
#[test]
fn what_it_says_to_do_mends_it() {
    assert!(file_of(&plain(12.0, typed(4.0))).is_ok());
    assert!(file_of(&plain(12.0, Tool { shoulder_length: Some(4.0), ..bare(1.2, 6.0) })).is_ok());
    assert!(why(&plain(12.0, typed(2.0))).contains(", 6 mm wide from 2 mm over its tip on, would run into it. "));
    let mut wider = plain(12.0, bare(1.2, 6.0));
    turned_wider(&mut wider);
    assert!(file_of(&wider).is_ok());
}

/// Nothing is refused that the shank does not come near: in a bar that is no thicker than it stands over,
/// with a shank that stays over the stem, or with one no wider than the V.
#[test]
fn a_sound_thread_is_cut() {
    for (thick, diameter, shank) in [(6.5, 1.2, 6.0), (5.94, 1.2, 6.0), (12.0, 1.2, 3.175), (30.0, 1.2, 3.175), (12.0, 3.0, 3.175), (12.0, 3.175, 3.175), (12.0, 6.0, 6.0), (12.0, 6.35, 3.175)] {
        let built = file_of(&plain(thick, bare(diameter, shank)));
        assert!(built.as_ref().is_ok_and(|file| file.warnings.iter().all(|line| !line.contains("not known"))), "{thick} {diameter} {shank}: {:?}", built.map(|file| file.warnings));
    }
}

/// From the height at which the V is at its widest on: the root is 2.35 out.
#[test]
fn it_is_refused_from_where_it_meets_the_bar() {
    let at = |thick: f64| file_of(&plain(thick, bare(1.2, 6.0))).is_ok();
    assert_eq!([at(6.7), at(6.8)], [true, false]);
}

/// By a shoulder it holds the V up further off than its lengths might: the file says what settles it, and
/// so does what refuses a thread that is whole nowhere for it.
#[test]
fn by_a_shoulder() {
    let shoulder = |long: f64, tool: Tool| in_a_bar(&[[0.0, PEG], [long, PEG], [long, 5.0], [long + 4.0, 5.0]], 10.0, long, tool);
    let built = file_of(&{
        let mut scene = shoulder(12.0, bare(1.2, 6.0));
        turned_wider(&mut scene);
        scene
    }).unwrap();
    let short = built.warnings.iter().position(|line| line.starts_with("The thread is not whole from 8.")).unwrap_or_else(|| panic!("{:?}", built.warnings));
    assert_eq!(built.warnings[short + 1], format!("{TAKEN}."));
    let scene = shoulder(3.0, bare(1.2, 6.0));
    assert!(why(&scene).starts_with("The thread would be whole nowhere from 0 to 3 mm: ") && why(&scene).ends_with(&format!("or draw a groove beside it. {TAKEN}.")), "{}", why(&scene));
    let facts = crate::build::facts::facts(&scene.p, "x", &turned(&[[0.0, PEG], [3.0, PEG], [3.0, 5.0], [7.0, 5.0]], 120)).unwrap();
    assert_eq!(facts.why, file_of(&scene).unwrap_err());
    // With its lengths typed nothing of this is said, and with long ones the thread goes on.
    let mut long = shoulder(12.0, typed(4.0));
    turned_wider(&mut long);
    let said = file_of(&long).unwrap().warnings;
    assert!(said.iter().any(|line| line.starts_with("The thread is not whole from 10.9")) && !said.join(" ").contains("not known"), "{said:?}");
}

/// Of a drawn thread.
#[test]
fn a_drawn_thread() {
    let part = Screw::of(6.0, 1.0).part(0.02);
    let with = |tool: Tool| {
        let mut scene = drawn(&part, Far::Tailstock, |_| ());
        scene.p.tools.push(tool);
        task(&mut scene).tool_id = Some("bare".into());
        scene
    };
    // Turned down from 8 mm, which stands 1 over the crest, and the shank 0.4 over it.
    assert!(why(&with(bare(1.2, 6.0))).contains(&format!("and the shank of \"bare\" may run into it. {TAKEN}, or turn ")), "{}", why(&with(bare(1.2, 6.0))));
    assert!(file_of(&with(typed(2.0))).is_ok());
}

/// Two starts and a left hand go past the ends by as much, and are refused as well.
#[test]
fn of_a_left_hand_and_of_two_starts() {
    let changes: [fn(&mut BarThread); 2] = [|task| task.hand = Hand::Left, |task| task.starts = 2];
    for change in changes {
        for (tool, begins) in [(bare(1.2, 6.0), "may run into it. Where the shank"), (typed(2.0), "6 mm wide from 2 mm over its tip on, would run")] {
            let mut scene = plain(12.0, tool);
            change(task(&mut scene));
            assert!(why(&scene).starts_with("The bar still stands 12 mm thick 3.1") && why(&scene).contains(begins), "{}", why(&scene));
        }
        let mut sound = plain(12.0, typed(4.0));
        change(task(&mut sound));
        assert!(file_of(&sound).is_ok());
    }
}
