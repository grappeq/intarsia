//! What is asked of the stock after each step of a list, on cells as large as a test
//! says: the lists themselves are in `build::tests::cut_through`.

use super::*;
use crate::build::{build_listed, Part};
use crate::parts::Parts;
use crate::project::Project;
use crate::timeline::turning::With;
use crate::views::Shape;

/// The steps of `p` taken from a bar on cells of `cell` mm, each by its own file, with
/// its cuts as `change` leaves them. Of each step that cuts what is wrong with it; and
/// the stock at the end.
pub(crate) fn on_cells(p: &Project, parts: &Parts, cell: f64, change: &dyn Fn(&str, &mut Vec<Segment>)) -> (Workpiece, Vec<(String, Vec<SimProblem>)>) {
    let size = crate::views::size_of(p);
    let mut stock = Workpiece::first_by_angle(Shape::of(p).unwrap(), size, cell, false, 5);
    let mut necks: Vec<Asked> = Vec::new();
    let mut all = Vec::new();
    for (index, step) in p.steps.iter().enumerate() {
        if !step.task.cuts() {
            stock.turn_to(crate::turn::lyings(p)[index], size, 5);
            continue;
        }
        let built = build_listed(p, &step.id, Part::Pocket, None, None, parts).unwrap_or_else(|why| panic!("{}: {why:?}", step.id));
        let tools = built.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
        let mut segments = built.interpreted.segments.to_vec();
        change(&step.id, &mut segments);
        let before = stock.clone();
        let with = With { project: p, index, tools: &tools, thickness: built.stock.thickness, file: Some(&built.interpreted), stride: 5, own: Some(&built) };
        let (mut problems, ..) = with.cut(&mut stock, &segments, None);
        let own = built.means.neck.map(|neck| (None, neck));
        necks.extend(own.clone());
        found([&before, &stock], (&segments, &tools), false, (&built.means, &necks), &mut problems);
        if let Some((_, neck)) = own {
            *necks.last_mut().unwrap() = (Some(step.name.clone()), neck);
        }
        all.push((step.id.clone(), problems));
    }
    (stock, all)
}
