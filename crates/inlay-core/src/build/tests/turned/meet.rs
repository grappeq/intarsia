//! What the stock shows where cuts from both sides meet: two pockets 3 deep
//! in material 6 thick, near the lower left and the upper right corners,
//! from side 1 and over the same rectangles from side 2, so that they meet
//! and open right through. About X then Y, side 3 then pockets a rectangle in
//! the middle 1 deep, and the stock is read with the first face up again.
//!
//! Held: the cells of the stock at full size over the rectangles and a
//! millimetre round them, open, whole, and left standing cut from one face
//! only, these counted and listed row by row (none at 60 by 40); the
//! underside; and as the page reads them, of the stock thinned for drawing,
//! the underside, what is left over each rectangle (`left`) and the
//! thickness at places just inside and just outside each edge of each
//! rectangle (`thicknessAt`).
//!
//! At the size that is not a whole number of cells (60.02 by 40.03, e of
//! +0.02 along X and -0.02 along Y, 0.4 of a 0.05 mm cell each), side 2's
//! grid lies off side 1's, so cells along the edges of each meeting cut are
//! left standing, cut from one face only (343 about X, 280 about Y), and
//! `left` says 3 mm stands there, which the material does not have. That is
//! the fault the next slice mends: it is written down here as it is, so that
//! the mending shows as a change of these texts.

use super::{mm, pin, rounded, Over, Size};
use crate::project::{PassDirection, Pattern, Project, Step, Task};
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline_with, Cache};
use crate::turn::Turn;

/// The rectangles the pockets of both sides cut, as drawn.
const NEAR_CORNERS: [[f64; 4]; 2] = [[1.02, 1.03, 9.04, 7.01], [52.03, 33.02, 58.99, 38.97]];
/// The rectangle side 3 pockets about X then Y.
const MIDDLE: [f64; 4] = [20.02, 15.03, 40.01, 25.04];

fn step(id: &str, regions: Vec<u32>, task: Task) -> Step {
    Step { id: id.into(), name: id.into(), region_ids: regions, task, ..crate::build::tests::project().steps[0].clone() }
}

fn pocket(id: &str, regions: Vec<u32>, depth: f64) -> Step {
    step(
        id,
        regions,
        Task::Pocket {
            depth,
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        },
    )
}

fn shape(id: u32, [x0, y0, x1, y1]: [f64; 4]) -> crate::project::DesignRegion {
    crate::project::DesignRegion {
        open: false,
        id,
        color: None,
        layer: 0,
        outer: crate::geom::fixtures::rect(x0, y0, x1, y1),
        holes: vec![],
        feature: None,
    }
}

fn board(size: Size, over: Over) -> Project {
    let mut p = crate::build::tests::project();
    p.base.thickness = 6.0;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = if size == Size::Whole { (60.0, 40.0) } else { (60.02, 40.03) };
    design.regions = vec![shape(10, NEAR_CORNERS[0]), shape(11, NEAR_CORNERS[1]), shape(12, MIDDLE)];
    let axes = over.axes();
    let mut steps = vec![pocket("one", vec![10, 11], 3.0), step("t", Vec::new(), Task::Turn(Turn::over(axes[0]))), pocket("two", vec![10, 11], 3.0)];
    if let Some(&second) = axes.get(1) {
        steps.push(step("u", Vec::new(), Task::Turn(Turn::over(second))));
        steps.push(pocket("three", vec![12], 1.0));
    }
    p.steps = steps;
    p.validate().unwrap();
    p
}

/// The texts of a case: one, named `meet/<size>/<turns>/stock`.
pub(super) fn texts(size: Size, over: Over) -> Vec<(String, String)> {
    let p = board(size, over);
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
    }
    let last = p.steps.len() - 1;
    let stock = stock_after(&cache, &p, last).expect("the stock after the last step is kept");
    let (under, thickness) = stock.underside().expect("after a turn");
    let map = &stock.map;
    let lie = crate::turn::lies(&p)[last];
    let [w, h, _] = crate::views::size_of(&p);
    let lying = |drawn: &[f64; 4]| {
        let [a, b] = lie.plan_point([drawn[0], drawn[1]], w, h);
        let [c, d] = lie.plan_point([drawn[2], drawn[3]], w, h);
        [a.min(c), b.min(d), a.max(c), b.max(d)]
    };
    // Where the cuts of both sides meet: the rectangles near the corners as
    // they lie, and a millimetre round them.
    let meeting: Vec<[f64; 4]> = NEAR_CORNERS.iter().map(|r| {
        let [x0, y0, x1, y1] = lying(r);
        [x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0]
    }).collect();
    let mut text = format!("cell {} cells {} by {} thickness {}\n", mm(map.cell), map.nx, map.ny, mm(f64::from(thickness)));
    // The cells cut from one face only, as the views hold them: thinner than
    // the material and not open. Where the cuts meet there should be none;
    // those the size that is not whole cells leaves are the fault to be
    // mended, held here as they are.
    let (mut open, mut one, mut whole) = (0usize, 0usize, 0usize);
    let mut rows: Vec<String> = Vec::new();
    for iy in 0..map.ny {
        let mut spans: Vec<(usize, usize)> = Vec::new();
        for ix in 0..map.nx {
            let [cx, cy] = map.centre(ix, iy);
            if !meeting.iter().any(|r| cx >= r[0] && cx <= r[2] && cy >= r[1] && cy <= r[3]) {
                continue;
            }
            let c = iy * map.nx + ix;
            let left = map.z[c] - under[c];
            if left <= crate::sim::THROUGH as f32 {
                open += 1;
            } else if left < thickness - 0.01 {
                one += 1;
                match spans.last_mut() {
                    Some((_, to)) if *to == ix => *to = ix + 1,
                    _ => spans.push((ix, ix + 1)),
                }
            } else {
                whole += 1;
            }
        }
        if !spans.is_empty() {
            let said: Vec<String> = spans.iter().map(|(from, to)| format!("{from}..{to}")).collect();
            rows.push(format!("  row {iy}: {}", said.join(" ")));
        }
    }
    text.push_str(&format!("where the cuts meet: open {open} cut from one face only {one} whole {whole}\n"));
    text.push_str("cut from one face only, row by row\n");
    for row in rows {
        text.push_str(&row);
        text.push('\n');
    }
    let rounded_cells = |cells: &[f32]| cells.iter().map(|v| mm(f64::from(*v))).collect::<Vec<_>>().join(" ");
    text.push_str(&format!("underside {}\n", super::sha256_hex(rounded_cells(under).as_bytes())));
    // As the page reads them: of the snapshot after the last step, in the
    // frame of the side up.
    let at = last + 1;
    let shot = &t.snapshots[at];
    text.push_str(&format!(
        "shown underside {}\n",
        super::sha256_hex(rounded_cells(shot.underside.as_deref().expect("after a turn")).as_bytes())
    ));
    for drawn in NEAR_CORNERS.iter().chain(std::iter::once(&MIDDLE)) {
        let [x0, y0, x1, y1] = lying(drawn);
        text.push_str(&format!("rectangle {} {} {} {} as it lies\n", mm(x0), mm(y0), mm(x1), mm(y1)));
        let left = rounded(serde_json::to_value(t.left(at, [x0, y0, x1, y1])).unwrap());
        text.push_str(&format!("  left {left}\n"));
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        for (label, x, y) in [
            ("left edge", x0, my),
            ("right edge", x1, my),
            ("front edge", mx, y0),
            ("back edge", mx, y1),
        ] {
            let (dx, dy) = match label {
                "left edge" => (1.0, 0.0),
                "right edge" => (-1.0, 0.0),
                "front edge" => (0.0, 1.0),
                _ => (0.0, -1.0),
            };
            for (by, said) in [(0.03, "0.03 inside"), (-0.03, "0.03 outside"), (0.15, "0.15 inside"), (-0.15, "0.15 outside")] {
                let thick = t.thickness_at(at, x + dx * by, y + dy * by);
                text.push_str(&format!("  thicknessAt {label} {said} {}\n", thick.map_or("none".into(), mm)));
            }
        }
    }
    vec![(format!("meet/{}/{}/stock", size.name(), over.name()), text)]
}

fn pin_meet(size: Size, over: Over) {
    pin(&format!("meet/{}/{}", size.name(), over.name()), texts(size, over));
}

#[test]
fn whole_about_x() {
    pin_meet(Size::Whole, Over::X);
}

#[test]
fn whole_about_y() {
    pin_meet(Size::Whole, Over::Y);
}

#[test]
fn off_about_x() {
    pin_meet(Size::Off, Over::X);
}

#[test]
fn off_about_y() {
    pin_meet(Size::Off, Over::Y);
}

#[test]
fn off_about_x_then_y() {
    pin_meet(Size::Off, Over::XThenY);
}
