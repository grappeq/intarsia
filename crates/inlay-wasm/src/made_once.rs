//! A step's file is made once, by whichever of the list, the step's preview and the fit asks
//! for it first, but for what the previews do not hold any more; and each gives what it gives
//! alone.

use std::cell::Cell;
use std::rc::Rc;

use inlay_core::progress::{self, Stage};
use inlay_core::tools::{CuttingSettings, Material};

use super::{check_fit_now, preview_part_now, stock_timeline_now, to_json, KEPT, TIMELINE};

/// What the page is given for a call, as text.
type Call = fn(&str) -> String;

fn list(project: &str) -> String {
    stock_timeline_now(project).ok().unwrap().info()
}

fn preview(project: &str, step: &str, part: &str) -> String {
    let preview = preview_part_now(project, step, part).ok().unwrap();
    format!("{} {:?} {:?}", preview.info(), preview.heights(), preview.path())
}

fn fit(project: &str) -> String {
    let fit = check_fit_now(project, "j1").ok().unwrap();
    // A gap where no plug lies is no number, which its text says as well.
    format!("{} {:?} {:?} {:?} {:?}", fit.info(), fit.gap(), fit.plug_under(), fit.face(), fit.base())
}

const CALLS: [(&str, Call); 6] = [
    ("the list", list),
    ("the V-carve's pocket", |p| preview(p, "j1", "pocket")),
    ("its plug", |p| preview(p, "j1", "plug")),
    ("the fit", fit),
    ("the flat pocket", |p| preview(p, "j2", "pocket")),
    ("its inserts", |p| preview(p, "j2", "plug")),
];

fn forget() {
    TIMELINE.with(|kept| *kept.borrow_mut() = Default::default());
    KEPT.with(|kept| kept.borrow_mut().clear());
}

/// What `call` gives, and how many files it built.
fn counted(call: Call, project: &str) -> (String, usize) {
    let built = Rc::new(Cell::new(0));
    let seen = built.clone();
    let given = progress::watch(move |r| seen.set(seen.get() + usize::from(r.stage == Stage::Paths && (r.done, r.total) == (0, 0))), || call(project));
    (given, built.get())
}

#[test]
fn a_file_the_list_or_the_last_preview_has_is_not_built_again_and_every_call_gives_what_it_gives_alone() {
    let text = include_str!("../../inlay-core/tests/fixtures/project-v28.json");
    let mut project = inlay_core::project::project_from_file_json(text).unwrap();
    // Every tool of it cuts both of its materials.
    let row = project.tools[0].cutting[0].clone();
    for tool in &mut project.tools {
        tool.cutting = [Material::HARDWOOD, Material::SOFTWOOD].map(|material| CuttingSettings { material, ..row.clone() }).into();
    }
    let project = to_json(&project);
    let alone: Vec<(String, usize)> = CALLS
        .iter()
        .map(|(_, call)| {
            forget();
            counted(*call, &project)
        })
        .collect();
    assert_eq!(alone.iter().map(|(_, built)| *built).collect::<Vec<_>>(), [4, 1, 1, 2, 1, 1]);
    // The list first, last and between. Last, it has only the last pocket and the last plug
    // from what was shown before, the V-carve's here, and builds the flat inlay's again.
    for (order, builds) in [([0, 1, 2, 3, 4, 5], 4), ([5, 4, 3, 2, 1, 0], 6), ([1, 5, 0, 3, 2, 4], 4)] {
        forget();
        let mut all = 0;
        for k in order {
            let (given, built) = counted(CALLS[k].1, &project);
            assert!(given == alone[k].0, "{} in {order:?}", CALLS[k].0);
            all += built;
        }
        assert_eq!(all, builds, "{order:?}");
    }
}
