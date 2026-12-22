//! The runs of cubes kept at a turn ([`crate::views::runs`]): when there are
//! none, whose cut an end is said to be, and that a stretch's stocks share
//! them.

use super::stood::{Stood, EDGES, R, SIZES};
use super::*;
use crate::turn::Turn;
use crate::views::cubes::page_lie;
use crate::views::runs::Run;

fn over(about: Axis) -> Lie {
    Lie::FIRST.turned(Turn::over(about))
}

/// The runs of the column over a place of the material as it first lay.
fn at(s: &Stood, p: [f64; 2]) -> Option<Vec<Run>> {
    s.stock.runs()?.at(s.cell([p[0], p[1], 0.0])).map(<[Run]>::to_vec)
}

/// Before a turn, turned over and spun half round, with cuts from both
/// faces that meet: no runs, and nothing kept of what the turns lowered.
#[test]
fn turns_over_make_no_runs() {
    for size in SIZES {
        let mut s = Stood::new(size);
        s.cut(&[([10.0, 10.0], 7.0), ([24.0, 17.0], 7.0)]);
        assert!(s.stock.runs().is_none());
        for lie in [over(Axis::Y), over(Axis::Y).turned(Turn::over(Axis::X)), over(Axis::X)] {
            s.turn(lie);
            let aside = s.stock.aside.as_ref().unwrap();
            assert!(aside.runs.is_none() && *aside.lowered == Default::default(), "{size:?} {lie:?}");
            assert!(aside.views.iter().all(|view| view.own.is_empty()));
            if lie == over(Axis::Y) {
                s.cut(&[([10.0, 10.0], 7.0), ([24.0, 17.0], 7.0)]);
            }
        }
    }
}

/// Stood on an edge and laid down again with nothing cut there: no runs,
/// though a pocket from above ran out over that edge, 3 deep, a whole number
/// of cells, and so is in the edge's view. A hole then cut into the edge
/// elsewhere makes runs of the columns over it alone: the pocket's stay the
/// face's own. So it is after the edge comes up a second time.
#[test]
fn a_pocket_that_runs_out_over_an_edge_is_not_that_edges() {
    for size in SIZES {
        for face in EDGES {
            let why = format!("{size:?} {face:?}");
            let lie = page_lie(face);
            let mut s = Stood::new(size);
            let inward = |along: f64, inward: f64| match face {
                Face::Front => [along, inward],
                Face::Back => [along, size[1] - inward],
                Face::Left => [inward, along],
                _ => [size[0] - inward, along],
            };
            s.cut(&[(inward(10.0, -2.0), 3.0), (inward(10.0, 9.0), 3.0)]);
            s.turn(lie);
            assert!(s.stock.map.z.iter().any(|&z| z < -5.0), "{why}: the edge's view holds the pocket");
            s.turn(Lie::FIRST);
            assert!(s.stock.runs().is_none(), "{why}");
            s.turn(lie);
            s.hole([28.0, 6.0], 10.0);
            for _ in 0..2 {
                s.turn(Lie::FIRST);
                assert_eq!(at(&s, inward(10.0, 5.0)), None, "{why}: the pocket's column");
                assert_eq!(at(&s, inward(28.0, 5.0)).map(|r| r.len()), Some(2), "{why}: over the hole");
                let runs = s.stock.runs().unwrap();
                for c in 0..s.stock.map.z.len() {
                    let [inward, along] = super::stood::from_edge(face, size, s.first(c));
                    if (along - 28.0).abs() > R + 0.5 || inward > 10.5 {
                        assert!(runs.at(c).is_none(), "{why}: {along} along, {inward} in");
                    }
                }
                s.turn(lie);
            }
        }
    }
}

/// A slot cut from the face up over a hole into an edge that breaks out of
/// it, then the edge up again and the face again: the view of the face is
/// still lowered by the hole where nothing cut deeper, and the edge is still
/// named there.
#[test]
fn what_lowered_a_view_is_still_named_after_more_turns() {
    for size in SIZES {
        let lie = page_lie(Face::Front);
        let mut s = Stood::new(size);
        s.turn(lie);
        s.hole([20.25, 1.0], 10.0);
        s.turn(Lie::FIRST);
        let once = s.stock.clone();
        let here = at(&s, [20.25, 5.0]).unwrap();
        assert_eq!((here.len(), here[0].over, here[0].beneath), (1, Some(Face::Front), None), "{size:?}");
        for lie in [lie, over(Axis::X), page_lie(Face::Left), Lie::FIRST] {
            s.turn(lie);
        }
        assert_eq!((&s.stock.map, s.stock.runs()), (&once.map, once.runs()), "{size:?}");
    }
}

/// Holes from two opposite edges that meet, and one right through from the
/// back: past its own depth each is said of the edge that cut it, though the
/// cells that met are lowered to right through.
#[test]
fn opposite_edges_that_meet_are_each_named_where_they_cut() {
    for size in SIZES {
        let h = size[1];
        let mut s = Stood::new(size);
        s.turn(page_lie(Face::Front));
        s.hole([15.25, 6.0], 12.0);
        s.turn(page_lie(Face::Back));
        s.hole([15.25, 6.0], h - 10.0);
        s.hole([40.25, 6.0], h + 0.5);
        s.turn(page_lie(Face::Front));
        s.turn(Lie::FIRST);
        let face = |x: f64, y: f64| {
            let runs = at(&s, [x, y]).unwrap_or_else(|| panic!("{size:?}: {x}, {y}"));
            assert_eq!(runs.len(), 2, "{size:?}: {x}, {y}");
            assert_eq!(runs[0].beneath, runs[1].over);
            runs[0].beneath.unwrap()
        };
        assert_eq!([face(15.25, 4.0), face(15.25, 30.0)], [Face::Front, Face::Back], "{size:?}");
        assert_eq!([face(40.25, 4.0), face(40.25, 30.0)], [Face::Back; 2], "{size:?}");
    }
}

/// The stocks of a stretch hold the same runs, not copies of them; and the
/// same turns and cuts make the same.
#[test]
fn a_stretchs_stocks_share_their_runs() {
    let run = || {
        let mut s = Stood::new(SIZES[1]);
        s.turn(page_lie(Face::Right));
        s.cut(&[([8.0, 4.0], 4.0), ([15.0, 8.0], 14.0)]);
        s.turn(Lie::FIRST);
        s
    };
    let (mut s, again) = (run(), run());
    assert_eq!(s.stock, again.stock);
    let before = s.stock.clone();
    s.hole([30.0, 20.0], 3.0);
    let of = |w: &Workpiece| w.aside.as_ref().unwrap().runs.clone().unwrap();
    assert!(Rc::ptr_eq(&of(&before), &of(&s.stock)));
}
