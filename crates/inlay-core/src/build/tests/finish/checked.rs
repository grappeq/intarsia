//! The check of a finishing step's file as it is written: a pass that cuts into
//! the part by some hundredths and a ridge higher than asked for are found on a
//! slope, on a fine grid and on that of a large board, and a right file is not
//! blamed. The files are made wrong on purpose here, in the moves they are
//! written from.

use super::file::{boss, hill_block};
use super::*;
use crate::against::{Compared, Grid, Maps, ModelMap, THIN_TIED};
use crate::finish::tests::parts::drawn_out;
use crate::finish_step::Along;
use crate::geom::fixtures::rect;
use crate::timeline::StepRun;
use crate::toolpath::P3;

/// A list, its one part at hand and mapped, and what is known of it.
struct List {
    p: Project,
    parts: Parts,
    maps: Maps,
    cache: Cache,
}

fn small(along: Along, everything: bool, ridge: f64) -> Finish {
    Finish { tool_id: Some("t-ball".into()), along, everything, ridge }
}

impl List {
    /// `part` roughed and finished as `how` says, at `turn` degrees, in a
    /// stock `wide` mm square, or the usual one for 0: the wider, the coarser
    /// its cells.
    fn of(part: &[Triangle], turn: f64, how: Finish, wide: f64) -> List {
        let (p, parts) = down_placed(part, placing(turn, [21.37, 17.803]), 12.0, &["t-endmill"], to(0.0));
        let mut p = finished(&p, false);
        if wide > 0.0 {
            let design = p.design.as_mut().unwrap();
            (design.width, design.height) = (wide, wide);
        }
        of(&mut p).task = Task::Finish(how);
        List::with(p, parts, part)
    }

    fn with(p: Project, parts: Parts, part: &[Triangle]) -> List {
        p.validate().unwrap();
        let mut maps = Maps::default();
        let placed = &p.design.as_ref().unwrap().models[0];
        maps.keep(ModelMap::new(part, placed, Grid::of(&p).unwrap(), p.base.thickness).unwrap()).unwrap();
        List { p, parts, maps, cache: Cache::default() }
    }

    fn run(&mut self) -> Timeline {
        let t = timeline_given(&self.p, &mut self.cache, Some(&self.maps), &self.parts).unwrap();
        assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
        t
    }

    /// The list with the points of the finishing files that say `of` in their
    /// notes moved, each cutting one by `by`, which is told its place in the
    /// file, how many there are, and where it is.
    fn made_wrong(&mut self, of: &str, by: impl Fn(usize, usize, &mut P3)) -> Timeline {
        self.run();
        self.cache.alter_finishing(|built| {
            if !built.notes.iter().any(|note| note.contains(of)) {
                return;
            }
            let feeds = || built.program.moves.iter().filter(|m| matches!(m, Move::Feed { .. })).count();
            let (count, mut at) = (feeds(), 0);
            for m in &mut built.program.moves {
                if let Move::Feed { to, .. } = m {
                    by(at, count, to);
                    at += 1;
                }
            }
        });
        self.run()
    }
}

fn step<'a>(t: &'a Timeline, id: &str) -> &'a StepRun {
    t.steps.iter().find(|s| s.step_id == id).unwrap()
}

const INTO: &str = "Cuts into the part ";
const LEAVES: &str = "Leaves up to ";

fn says(went: &StepRun, what: &str) -> Vec<String> {
    went.warnings.iter().filter(|w| w.starts_with(what)).cloned().collect()
}

/// A round groove, wider than the ball and as deep as its radius, in a block.
fn groove() -> Vec<Triangle> {
    let arc = (0..=40).map(|i| (std::f64::consts::PI * f64::from(i) / 40.0).sin_cos()).map(|(s, c)| [-3.0 * c, 9.0 - 2.6 * s]);
    let line: Vec<[f64; 2]> = [[-12.0, 9.0]].into_iter().chain(arc).chain([[12.0, 9.0]]).collect();
    block(&line)
}

/// A slope that ends at the foot of a wall.
fn foot_of_a_wall() -> Vec<Triangle> {
    block(&[[-12.0, 2.0], [-4.0, 2.0], [5.0, 5.0], [5.0, 10.0], [12.0, 10.0]])
}

fn block(line: &[[f64; 2]]) -> Vec<Triangle> {
    let mut part: Vec<Triangle> = drawn_out(line, 10.0).iter().map(|t| t.map(|[x, y, z]| [x + 12.0, y + 10.0, z])).collect();
    part.extend(cap_down(&rect(0.0, 0.0, 24.0, 20.0), 0.0));
    part
}

/// A right file is blamed for nothing, whichever way it lies and runs, on
/// cells of 0.05 mm and of 0.64 mm, and what the grid finds stands as it was.
fn blamed_for_nothing(what: &str, part: &[Triangle]) {
    for (turn, along, everything, ridge, wide) in [
        (0.0, Along::X, false, 0.01, 0.0),
        (33.0, Along::Y, false, 0.02, 900.0),
        (17.3, Along::Y, true, 0.02, 0.0),
        (90.0, Along::X, true, 0.05, 900.0),
    ] {
        let what = format!("{what} at {turn}, along {along:?}, everything {everything}, on {wide}");
        let mut list = List::of(part, turn, small(along, everything, ridge), wide);
        let t = list.run();
        let f = step(&t, "f");
        assert_eq!((says(f, INTO), says(f, LEAVES)), (vec![], vec![]), "{what}");
        assert_eq!((t.models[0].tied.clone(), t.models[0].end.cut_into), (None, None), "{what}");
        // The grid's own word for the end: nothing of it is changed.
        let grids = by_the_grid(&t, &list);
        assert_eq!(f.against[0].held, grids, "{what}");
        assert_eq!(t.models[0].end, grids, "{what}");
        assert!(List { cache: Cache::default(), ..list }.run() == t, "{what}: not the same twice");
    }
}

/// What the stock's own cells show at the end of `p`, cut anew by its files.
fn by_the_grid(t: &Timeline, list: &List) -> Compared {
    let mut map = t.grid.block();
    for file in &t.files {
        let built = file.built.as_ref().unwrap();
        let tools: HashMap<u32, Tool> = built.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
        crate::sim::simulate_segments(&mut map, &built.interpreted.segments, &tools, 12.0);
    }
    let placed = &list.p.design.as_ref().unwrap().models[0];
    crate::against::compare(&map, list.maps.find(placed, t.grid, 12.0).unwrap(), t.smallest).unwrap()
}

#[test]
fn a_right_file_over_a_boss_is_blamed_for_nothing() {
    blamed_for_nothing("boss", &boss());
}

#[test]
fn a_right_file_over_a_hill_is_blamed_for_nothing() {
    blamed_for_nothing("hill", &hill_block());
}

#[test]
fn a_right_file_in_a_groove_is_blamed_for_nothing() {
    blamed_for_nothing("groove", &groove());
}

#[test]
fn a_right_file_at_the_foot_of_a_wall_is_blamed_for_nothing() {
    blamed_for_nothing("wall", &foot_of_a_wall());
}

#[test]
fn a_right_file_in_a_drafted_pocket_is_blamed_for_nothing() {
    blamed_for_nothing("drafted pocket", &drafted_pocket());
}

#[test]
fn a_right_file_in_a_fillet_is_blamed_for_nothing() {
    blamed_for_nothing("fillet", &pocket_with_fillet());
}

/// A cut into the part, as the step, the part and the picture say it: `most`
/// deep between the two, near `at` where that is said.
fn cut_is_told(what: &str, t: &Timeline, id: &str, most: [f64; 2], at: Option<[f64; 2]>) {
    let f = step(t, id);
    let cut = f.against[0].cut_into.unwrap_or_else(|| panic!("{what}: not found, {:?}", f.against));
    assert!((most[0]..=most[1]).contains(&cut.most), "{what}: {cut:?}");
    if let Some(at) = at {
        assert!(distance(cut.at, at) < 1.6, "{what}: {cut:?}, not at {at:?}");
    }
    let said = says(f, INTO);
    assert!(said.len() == 1 && said[0].starts_with("Cuts into the part \"part.step\": up to 0."), "{what}: {:?}", f.warnings);
    let worst = t.models[0].tied.as_ref().unwrap();
    assert_eq!((worst.step_id.as_str(), worst.found), (id, cut), "{what}");
    assert!(t.models[0].end.cut_into.unwrap().most >= cut.most, "{what}");
    let picture = t.snapshots.last().unwrap();
    assert!(picture.against.iter().zip(&picture.against_kinds).any(|(&d, k)| d < 0.0 && k & THIN_TIED != 0), "{what}");
}

/// Where the point `at` of `count` of a file goes, over the stock.
fn point(t: &Timeline, id: &str, part: f64) -> P3 {
    let built = step(t, id).part.as_ref().unwrap().as_ref().as_ref().unwrap();
    let feeds: Vec<P3> = built.program.moves.iter().filter_map(|m| if let Move::Feed { to, .. } = m { Some(*to) } else { None }).collect();
    feeds[(part * feeds.len() as f64) as usize]
}

/// Some way of the file 0.05 mm low, all of it 0.06 mm to the side, and one
/// point 0.1 mm low: each is a cut into the part, on small cells and on large
/// ones, which show none of it.
#[test]
fn a_file_that_cuts_some_hundredths_into_a_slope_is_told() {
    for (what, part, turn, along) in [("boss", boss(), 33.0, Along::X), ("hill", hill_block(), 0.0, Along::Y), ("groove", groove(), 21.0, Along::X)] {
        for wide in [0.0, 900.0] {
            let mut list = List::of(&part, turn, small(along, false, 0.02), wide);
            let what = format!("{what} on {wide}");
            let middle = point(&list.run(), "f", 0.5);
            let low = list.made_wrong("", |i, count, to| if (count / 2..count / 2 + 40).contains(&i) { to[2] -= 0.05 });
            cut_is_told(&format!("{what}, a pass low"), &low, "f", [0.02, 0.0501], None);
            if wide > 0.0 {
                assert_eq!(by_the_grid(&low, &list).cut_into, None, "{what}: the cells show it by themselves");
            }
            list.cache = Cache::default();
            let aside = list.made_wrong("", |_, _, to| to[0] += 0.06);
            cut_is_told(&format!("{what}, to the side"), &aside, "f", [0.02, 0.0601], None);
            list.cache = Cache::default();
            let point = list.made_wrong("", |i, count, to| if i == count / 2 { to[2] -= 0.1 });
            cut_is_told(&format!("{what}, a point low"), &point, "f", [0.03, 0.1001], Some([middle[0], middle[1]]));
        }
    }
}

/// A right file goes in by nothing, and one 0.05 mm low where the part is
/// upright beside it is as deep as it is in the wall, not as the wall is high.
#[test]
fn a_file_to_the_side_of_a_wall_is_told_as_deep_as_it_is_in_it() {
    let mut list = List::of(&foot_of_a_wall(), 0.0, small(Along::Y, false, 0.02), 0.0);
    let t = list.made_wrong("", |_, _, to| to[0] += 0.05);
    cut_is_told("wall", &t, "f", [0.03, 0.0501], None);
}

/// The moves of the passes along X that run within `by` of `y`, raised over the
/// material.
fn without(y: f64, by: f64) -> impl Fn(usize, usize, &mut P3) {
    move |_, _, to| if (to[1] - y).abs() <= by { to[2] += 1.5 }
}

/// A pass left out leaves four times the ridge, and a band left out all that
/// stands there: told as material left on the slopes and by the step, with its
/// place, on small cells and on large ones.
#[test]
fn a_pass_or_a_band_left_out_is_told_as_material_left() {
    for wide in [0.0, 900.0] {
        let slope = block(&[[-12.0, 2.0], [-4.0, 2.0], [5.0, 5.0], [12.0, 5.0]]);
        let mut list = List::of(&slope, 0.0, small(Along::X, false, 0.02), wide);
        let middle = point(&list.run(), "f", 0.5);
        let t = list.made_wrong("", without(middle[1], 1e-6));
        let left = t.models[0].end.left_sloped.unwrap();
        assert!((0.045..0.13).contains(&left.most) && (left.at[1] - middle[1]).abs() < 0.3, "{wide}: {left:?}, not at {middle:?}");
        let said = says(step(&t, "f"), LEAVES);
        assert!(said.len() == 1 && said[0].ends_with(" mm. The ridge asked for is 0.02 mm."), "{said:?}");
        assert_eq!(says(step(&t, "f"), INTO), Vec::<String>::new());

        let mut list = List::of(&hill_block(), 0.0, small(Along::X, false, 0.02), wide);
        let middle = point(&list.run(), "f", 0.5);
        let round = move |_: usize, _: usize, to: &mut P3| if distance([to[0], to[1]], [middle[0], middle[1]]) < 2.5 { to[2] += 1.5 };
        let t = list.made_wrong("", round);
        let left = t.models[0].end.left_sloped.unwrap();
        // The roughing left it no more than a level high.
        assert!((0.1..1.0).contains(&left.most) && distance(left.at, [middle[0], middle[1]]) < 3.0, "{wide}: {left:?}");
        assert!((5.0..25.0).contains(&left.area), "{wide}: {left:?}");
    }
}

/// A later step that goes over the faces again takes the ridge the first one
/// left, and is not told of it, nor is the part at the end; what the first cut
/// into the part stays cut.
#[test]
fn a_later_step_that_cuts_the_faces_again_is_judged_by_what_it_leaves() {
    let mut list = List::of(&hill_block(), 0.0, small(Along::X, false, 0.02), 900.0);
    let mut again = finishing("g", list.p.steps[0].region_ids.clone());
    again.task = Task::Finish(small(Along::Y, false, 0.01));
    list.p.steps.push(again);
    let middle = point(&list.run(), "f", 0.5);
    let left = list.made_wrong("ridge of 0.02", without(middle[1], 0.5));
    assert!(step(&left, "f").against[0].held.left_sloped.unwrap().most > 0.045);
    assert_eq!(says(step(&left, "g"), LEAVES), Vec::<String>::new());
    assert_eq!((step(&left, "g").against[0].held.left_sloped, left.models[0].end.left_sloped), (None, None));

    list.cache = Cache::default();
    let cut = list.made_wrong("ridge of 0.02", |i, count, to| if (count / 2..count / 2 + 40).contains(&i) { to[2] -= 0.05 });
    cut_is_told("then gone over again", &cut, "f", [0.02, 0.0501], None);
    assert_eq!((step(&cut, "g").against[0].cut_into, says(step(&cut, "g"), INTO)), (None, vec![]));
}

/// The material turned over and back again: what was left and cut on the face
/// is told at the end, on that face, where it is on the drawing.
#[test]
fn what_is_found_is_told_at_the_end_of_a_list_that_turns() {
    let over = |id: &str| crate::turn::tests::turn(id, crate::turn::Axis::X);
    let mut list = List::of(&hill_block(), 0.0, small(Along::X, false, 0.02), 0.0);
    list.p.steps.extend([over("t"), over("back")]);
    let right = list.run();
    assert_eq!((&right.models[0].tied, right.models[0].end.left_sloped), (&None, None));
    let middle = point(&right, "f", 0.5);
    let wrong = list.made_wrong("", move |i, _, to| {
        without(middle[1], 0.5)(i, 0, to);
        if i < 40 {
            to[2] -= 0.05;
        }
    });
    let part = &wrong.models[0];
    let side = part.turned.sides.iter().rev().find_map(|side| side.end.filter(|_| side.face == Some(crate::turn::Face::Top))).unwrap();
    for end in [part.end, side] {
        let left = end.left_sloped.unwrap();
        assert!(left.most > 0.045 && (left.at[1] - middle[1]).abs() < 0.8, "{left:?}, not at {middle:?}");
        assert!((0.02..0.0501).contains(&end.cut_into.unwrap().most), "{end:?}");
    }
    assert_eq!(part.tied.as_ref().unwrap().step_id, "f");
}
