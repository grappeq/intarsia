//! The page of each face of the material, and the drawing laid into a lie
//! that a quarter turn brings.
//!
//! **A face's page** is the material seen from above with that face up, as
//! the lie [`super::shapes::lie_of`] brings it up. The face first up and the
//! one underneath have the drawing's own page: their shapes are kept as the
//! material first lay. An edge has a page of its own: the material seen from
//! above once the one quarter turn about X or Y that brings the edge up is
//! done from the first lie, X to the right and Y to the back from its lower
//! left corner, `t` being the material's thickness:
//!
//! - **the back edge** (about X by 90): as wide as the material, X from its
//!   left edge as it first lay; `t` deep, Y from the face first up (0) to the
//!   face first underneath;
//! - **the front edge** (about X by 270): X as for the back edge; Y from the
//!   face first underneath (0) to the face first up;
//! - **the left edge** (about Y by 90): `t` wide, X from the face first
//!   underneath (0) to the face first up; as deep as the material, Y from
//!   its front edge as it first lay;
//! - **the right edge** (about Y by 270): X from the face first up (0) to the
//!   face first underneath; Y as for the left edge.
//!
//! Only a part's shapes lie on an edge's page: there is nothing to draw on
//! it yet, and a step on drawn shapes with an edge up is refused
//! ([`drawn_on_edge`]).
//!
//! **Laid into a lie** ([`lay`]), a face's page is turned as the material
//! is, from the lie that lays the page to the lie the step stands on: a turn
//! of the page, never a mirror beyond the one a turn over makes. Each point
//! keeps its place in the material, each outline the order of its points,
//! so that tabs put on it stay where they were put.

use super::seen_from::SeenFrom;
use super::shapes::{face_of, is_edge, lie_of};
use super::{lyings, Face, Lie};
use crate::geom::Point;
use crate::project::{Design, DesignRegion, Project};

type Matrix = [[i8; 3]; 3];

fn times(a: Matrix, b: Matrix) -> Matrix {
    let mut m = [[0i8; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

fn transposed(a: Matrix) -> Matrix {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| a[j][i]))
}

/// A point of a page `w` wide and `h` deep, seen from above, where the turn
/// `m`, which keeps Z upright, takes it on the page as it lies after: X and
/// Y from its lower left corner. Each is a length of the page or one taken
/// from its width or depth, so that it is exact: spun a quarter on the bed,
/// `x, y` comes to `h - y, x`.
fn on_page(m: Matrix, w: f64, h: f64) -> impl Fn(Point) -> Point {
    move |[x, y]: Point| {
        let along = |row: [i8; 3]| match (row[0], row[1]) {
            (1, _) => x,
            (-1, _) => w - x,
            (_, 1) => y,
            _ => h - y,
        };
        [along(m[0]), along(m[1])]
    }
}

/// The size, seen from above, of a page `w` wide and `h` deep after the
/// turn `m`, which keeps Z upright.
fn page_size(m: Matrix, w: f64, h: f64) -> (f64, f64) {
    if m[0][0] == 0 {
        (h, w)
    } else {
        (w, h)
    }
}

/// Every point of a shape: its outline, its holes, and its levels' outlines
/// and holes.
fn each_point(region: &mut DesignRegion, to: &dyn Fn(Point) -> Point) {
    let all = |ring: &mut Vec<Point>| ring.iter_mut().for_each(|p| *p = to(*p));
    all(&mut region.outer);
    region.holes.iter_mut().for_each(all);
    if let Some(feature) = &mut region.feature {
        for area in &mut feature.areas {
            all(&mut area.outer);
            area.holes.iter_mut().for_each(all);
        }
    }
}

/// Where a point of the page of the face up in `lie` lies on the material
/// lying so, seen from above, the material `size` large as it first lay. The
/// page is the drawing's own with the face first up or underneath up, and the
/// edge's with an edge up ([`lie_of`]).
pub(crate) fn from_page(lie: Lie, size: [f64; 3]) -> impl Fn(Point) -> Point {
    let page = if is_edge(lie.up()) { lie_of(lie.up()).unwrap_or(Lie::FIRST) } else { Lie::FIRST };
    let [w, h, _] = page.size(size);
    on_page(times(lie.rotation(), transposed(page.rotation())), w, h)
}

/// Where a point of the material lying as `from`, seen from above, lies once it
/// lies as `to`, which has the same face up: the material `size` large as it
/// first lay.
pub(crate) fn spun(from: Lie, to: Lie, size: [f64; 3]) -> impl Fn(Point) -> Point {
    let [w, h, _] = from.size(size);
    on_page(times(to.rotation(), transposed(from.rotation())), w, h)
}

/// Turns a drawing into the frame of the material lying as `lie`, a lie
/// that does not keep the edges along X and Y as a turn over does (those
/// are `super::lay`'s, unchanged): the material `size` large as it first
/// lay. See the module's notes.
///
/// - **With the face first up or underneath up**, spun by a quarter: the
///   drawing's page is turned. A drawn shape keeps its place in the
///   material, the drawing's own mirror where it has one as it was placed,
///   and the mirror of a turn over in it as `super::lay` puts it: `mirror` is
///   turned by it and the part's shapes are kept laid already
///   ([`Design::laid_mirror`]). The part's shapes of the face up are turned
///   with it; those of another face are left for
///   [`super::shapes::of_face`] to take out.
/// - **With an edge up**: the page is the edge's, turned from the lie that
///   lays it by the spin on the bed between, and the part's shapes of that
///   edge are kept, turned so; no other shape is. A page of the material's
///   own size, neither scaled nor mirrored, as an edge's shapes are found.
pub(crate) fn lay(design: &mut Design, lie: Lie, size: [f64; 3]) {
    let up = lie.up();
    let m = lie.rotation();
    if is_edge(up) {
        let to = from_page(lie, size);
        design.regions.retain(|r| r.feature.as_ref().is_some_and(|f| face_of(&f.key) == up));
        for region in &mut design.regions {
            each_point(region, &to);
        }
        let [w, h, _] = lie.size(size);
        (design.width, design.height, design.scale) = (w, h, 1.0);
        (design.mirror, design.laid_mirror) = (false, false);
        return;
    }
    // The drawing's page, before its scale, turned: a point as placed
    // (mirrored where the drawing is), turned, and kept so that placing it
    // again gives the point turned.
    let (w, h) = (design.width, design.height);
    let (w2, h2) = page_size(m, w, h);
    let turn = on_page(m, w, h);
    let mirrors = lie.mirrors_plan();
    let was = design.mirror;
    let now = was != mirrors;
    let placed = move |p: Point| turn(if was { [w - p[0], p[1]] } else { p });
    // A drawn shape is mirrored again where it is placed; a part's shape is
    // not, where the turn mirrors it ([`Design::laid_mirror`]).
    let drawn = |p: Point| {
        let q = placed(p);
        if now { [w2 - q[0], q[1]] } else { q }
    };
    let of_part = |p: Point| {
        let q = placed(p);
        if now && !mirrors { [w2 - q[0], q[1]] } else { q }
    };
    for region in &mut design.regions {
        let face = region.feature.as_ref().map(|f| face_of(&f.key));
        match face {
            None => each_point(region, &drawn),
            Some(SeenFrom::Face(Face::Top | Face::Bottom)) => each_point(region, &of_part),
            Some(_) => {}
        }
    }
    (design.width, design.height) = (w2, h2);
    design.mirror = now;
    if mirrors {
        design.laid_mirror = true;
    }
}

/// For a step at `index` that holds drawn shapes, with an edge up where it
/// stands: the words that refuse it. An edge has no page to draw on yet:
/// only the part's shapes of that edge lie there. A bar on the 4th axis has
/// no edge to name: it is said by its angle. None for every other step.
pub(crate) fn drawn_on_edge(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    let lying = *lyings(project).get(index)?;
    let up = lying.lie()?.up();
    if !is_edge(up) {
        return None;
    }
    let drawn = project.design.iter().flat_map(|d| &d.regions).any(|r| r.feature.is_none() && step.region_ids.contains(&r.id));
    let angle = lying.angle().filter(|_| project.base.held.on_axis());
    drawn.then(|| match angle {
        Some(angle) => format!(
            "Drawn shapes are not cut with the bar turned to {angle} yet: they are cut with it at 0° or at 180°. Choose the part's shapes of this side, which can be cut, or move the step."
        ),
        None => format!(
            "An edge has no page to draw on yet: drawn shapes are not cut with {} up. Choose the part's shapes seen from {}, which can be cut, or move the step.",
            up.words(),
            up.words()
        ),
    })
}
