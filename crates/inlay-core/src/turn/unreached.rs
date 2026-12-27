//! What of a part no side of the list reaches, where the list turns the
//! material over: each face of the part that no face of the material up on
//! a side sees from above, with its area and where it is.
//!
//! **Seen from above**, from a face of the material up, is where a tool
//! coming straight down can touch the part as it lies with that face up: a
//! triangle of the part that faces up and has nothing of the part over it,
//! or that stands upright (within what a hole of the part is upright within,
//! [`upright_within`]) and has nothing of the part over the place just
//! outside it, a wall open above and not under an overhang. A triangle that faces down is seen from no face up. A face
//! partly seen counts by the area of it not seen ([`hidden_from`]): each
//! triangle is cut in four, again and again, into pieces no longer than
//! [`COARSE`] along any edge; a piece whose four quarters are seen alike by
//! their centres is taken whole, and one whose quarters differ is cut on
//! down to pieces of [`PIECE`], whose quarters count each by its centre. So
//! the area not seen is right to within a strip about [`PIECE`] wide along
//! the line where the part's shadow crosses a face; a shadow that lies wholly
//! inside a piece of [`COARSE`], touching none of its quarters' centres, is
//! missed. A triangle no longer than [`PIECE`] is taken by its centre,
//! whole, as before. The material round the part, and the
//! other parts, are not counted: a face is said to be seen where the part
//! alone lets a tool reach it, as the shapes of the part are found.
//!
//! The faces of the material asked are the face first up, and every face up
//! on a side of the list: the face first underneath after a turn over about
//! X or about Y, the face first up again after two, an edge after a quarter
//! turn about X or Y. An edge is asked only of a part that can be placed
//! with it up ([`super::place::placed_as_lying`]): one turned in its place
//! by a whole number of quarter turns.
//!
//! **On a bar on the 4th axis** what a lathe profile of the list turns is reached too, at any
//! angle ([`TurnedSides`]): the outline over the profile's stretch, and nothing further in.
//! One on picked faces comes to those faces alone.
//!
//! **A part's faces** are those its file gives ([`PartFace`]): each face not
//! wholly seen is one entry, by its index among them. A part of triangles
//! alone has none: its triangles not seen are taken in patches joined along
//! their edges, each patch one entry.
//!
//! Nothing is said of a list with no turn that counts: what the face first
//! up does not reach is already said of the part's shapes (`unreached`).

use std::collections::HashMap;

use serde::Serialize;

use super::place::{placed_as_lying, point_as_lying, triangles_as_lying};
use super::shapes::{is_edge, lie_of};
use super::{lyings, stretches, Face, Lie};
use crate::build::lathe::sides::TurnedSides;
use crate::holes::{norm, unit, upright_within, PartFace, Solid};
#[cfg(test)]
use crate::holes::UPRIGHT;
use crate::model::Triangle;
use crate::project::Project;
use crate::toolpath::P3;

/// How far off a triangle's centre the solid is asked, mm.
const OFF: f64 = 1e-3;

/// A face not reached, or less, is not said: mm².
const LEAST: f64 = 0.01;

/// The longest edge a piece of a triangle is taken whole at, by its four
/// quarters seen alike, mm.
pub(crate) const COARSE: f64 = 2.0;

/// The longest edge a piece of a triangle is cut down to where its
/// quarters are seen differently, mm: each quarter of it then counts by its
/// centre.
pub(crate) const PIECE: f64 = 0.25;

/// The most times a triangle is cut in four: a triangle 1,000 mm long is
/// still cut down to a quarter of a millimetre.
const DEPTH: u32 = 12;

/// What of one part no side reaches.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unreached {
    /// The part's id among the drawing's models.
    pub model: u32,
    /// The faces of the material the part was asked from, the face first up
    /// first.
    pub from: Vec<Face>,
    /// Whether the part's faces were given: each entry a face of its file.
    /// Without them, each is a patch of triangles.
    pub by_faces: bool,
    /// Each face no side reaches all of, the largest first.
    pub faces: Vec<UnreachedFace>,
    /// The area of all of them, mm² to a hundredth.
    pub area: f64,
}

/// A face of a part, or a patch of its triangles, that no side reaches all
/// of.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreachedFace {
    /// The face's index among the part's faces as its file gives them; None
    /// for a patch of a part of triangles alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<usize>,
    /// The area of it no side reaches, mm² to a hundredth.
    pub area: f64,
    /// Where it is: the centre of the area of it not reached, in the stock
    /// as the material first lay, mm to a hundredth.
    pub at: [f64; 2],
    /// How high what is not reached of it lies above the bottom, as the
    /// material first lay: its lowest and its highest, mm to a hundredth.
    pub low: f64,
    pub high: f64,
}

/// What no side of `project` reaches of its part `model`, whose file has
/// `triangles` and, where it has them, `faces`. None in a list with no turn
/// that counts, for a part the drawing does not place, and for one of no
/// triangles.
pub fn unreached(project: &Project, model: u32, triangles: &[Triangle], faces: Option<&[PartFace]>) -> Option<Unreached> {
    if stretches(project).iter().all(|stretch| *stretch == 0) {
        return None;
    }
    let placed = project.design.as_ref()?.models.iter().find(|m| m.id == model)?;
    let part = placed.place(triangles);
    if part.is_empty() {
        return None;
    }
    let size = crate::views::size_of(project);
    let mut from = vec![Face::Top];
    // What a tool reaches from a slant is not looked for yet: such a side is
    // not among those asked from.
    for lie in lyings(project).into_iter().filter_map(super::Lying::lie) {
        let up = lie.up();
        // An edge up reaches only a part that can be placed with it up:
        // one turned in its place by a whole number of quarter turns.
        let placed_so = || !is_edge(up) || lie_of(up).and_then(|lie| placed_as_lying(placed, lie, size)).is_some();
        if !from.contains(&up) && placed_so() {
            from.push(up);
        }
    }
    let turned = TurnedSides::of(project, placed, &part, placed.own_box(triangles));
    let hidden = hidden_within(&part, &from, size, upright_within(placed), turned.as_ref())?;
    // The entries: by face, or by patch.
    let groups: Vec<(Option<usize>, Vec<usize>)> = match faces {
        Some(faces) => faces
            .iter()
            .enumerate()
            .map(|(i, f)| (Some(i), (f.first..(f.first + f.count).min(part.len())).filter(|&t| hidden[t].area > 0.0).collect()))
            .collect(),
        None => patches(&part, &hidden.iter().map(|h| h.area <= 0.0).collect::<Vec<_>>()).into_iter().map(|p| (None, p)).collect(),
    };
    let hundredth = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
    let mut out: Vec<UnreachedFace> = groups
        .into_iter()
        .filter_map(|(face, of)| {
            let all = of.iter().fold(Hidden::NONE, |all, &t| all.with(&hidden[t]));
            if all.area < LEAST {
                return None;
            }
            let at = [all.moment[0] / all.area, all.moment[1] / all.area];
            Some(UnreachedFace { face, area: hundredth(all.area), at: [hundredth(at[0]), hundredth(at[1])], low: hundredth(all.low), high: hundredth(all.high) })
        })
        .collect();
    out.sort_by(|a, b| b.area.total_cmp(&a.area).then(a.face.cmp(&b.face)));
    let area = hundredth(out.iter().map(|f| f.area).sum());
    Some(Unreached { model, from, by_faces: faces.is_some(), faces: out, area })
}

/// What of a triangle of a part no face up sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hidden {
    /// Its area, mm².
    pub(crate) area: f64,
    /// Its area times its centre, seen from above: the centre is this over
    /// the area.
    pub(crate) moment: [f64; 2],
    /// The lowest and the highest of it.
    pub(crate) low: f64,
    pub(crate) high: f64,
}

impl Hidden {
    const NONE: Hidden = Hidden { area: 0.0, moment: [0.0; 2], low: f64::INFINITY, high: f64::NEG_INFINITY };

    /// This and `other` together.
    fn with(self, other: &Hidden) -> Hidden {
        Hidden {
            area: self.area + other.area,
            moment: [self.moment[0] + other.moment[0], self.moment[1] + other.moment[1]],
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    /// This with the piece `t` of a triangle.
    fn add(&mut self, t: &Triangle) {
        let (a, c) = (norm(winding(t)) / 2.0, centroid(t));
        *self = self.with(&Hidden {
            area: a,
            moment: [a * c[0], a * c[1]],
            low: t.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min),
            high: t.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max),
        });
    }
}

/// [`hidden_within`] of a part that is not tilted.
#[cfg(test)]
pub(crate) fn hidden_from(part: &[Triangle], from: &[Face], size: [f64; 3]) -> Option<Vec<Hidden>> {
    hidden_within(part, from, size, UPRIGHT, None)
}

/// Of each triangle of `part`, placed as the material first lay, what no
/// face of `from` up sees of it from above, as the module says. None where
/// a face cannot be laid up. A triangle stands upright within `upright`
/// radians. What is `turned` is seen.
fn hidden_within(part: &[Triangle], from: &[Face], size: [f64; 3], upright: f64, turned: Option<&TurnedSides>) -> Option<Vec<Hidden>> {
    let first = Solid::new(part);
    // Each triangle's way out of the part, by the solid just off it, as the
    // material first lay; as it is wound where the solid does not say.
    let out: Vec<Option<P3>> = part
        .iter()
        .map(|t| {
            let n = winding(t);
            if norm(n) < 1e-12 {
                return None;
            }
            let (c, n) = (centroid(t), unit(n));
            let at = |s: f64| [c[0] + n[0] * s, c[1] + n[1] * s, c[2] + n[2] * s];
            Some(match (first.holds(at(OFF)), first.holds(at(-OFF))) {
                (true, false) => [-n[0], -n[1], -n[2]],
                _ => n,
            })
        })
        .collect();
    let mut lies = Vec::new();
    for face in from {
        let lie = lie_of(*face)?;
        let lying = if lie == Lie::FIRST { None } else { Some(triangles_as_lying(part, lie, size)?) };
        lies.push((lie, lying));
    }
    let solids: Vec<Solid> = lies.iter().map(|(_, lying)| lying.as_deref().map_or_else(|| Solid::new(part), Solid::new)).collect();
    let sin = upright.sin();
    let hidden = part
        .iter()
        .zip(&out)
        .enumerate()
        .map(|(at, (t, out))| {
            let mut hidden = Hidden::NONE;
            if turned.is_some_and(|turned| turned.picked(at)) {
                return hidden;
            }
            let Some(out) = *out else { return hidden };
            // The way out as each face up lays the part: a lie turns it as
            // it turns a point about the origin.
            let ways: Vec<P3> = lies
                .iter()
                .map(|(lie, _)| {
                    let (o, e) = (point_as_lying(*lie, size, [0.0; 3]).unwrap(), point_as_lying(*lie, size, out).unwrap());
                    [e[0] - o[0], e[1] - o[1], e[2] - o[2]]
                })
                .collect();
            // Whether a face up sees the point `p` of the triangle.
            let seen = |p: P3| {
                turned.is_some_and(|turned| turned.come_to(p)) || lies.iter().zip(&solids).zip(&ways).any(|(((lie, _), solid), d)| {
                    let c = point_as_lying(*lie, size, p).unwrap();
                    if d[2] > sin {
                        solid.clear_above([c[0], c[1], c[2] + OFF])
                    } else if d[2] >= -sin {
                        let flat = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
                        solid.clear_above([c[0] + d[0] / flat * OFF, c[1] + d[1] / flat * OFF, c[2]])
                    } else {
                        false
                    }
                })
            };
            if longest(t) <= PIECE {
                if !seen(centroid(t)) {
                    hidden.add(t);
                }
            } else {
                judge(*t, 0, &seen, &mut hidden);
            }
            hidden
        })
        .collect();
    Some(hidden)
}

/// Adds to `hidden` what of the piece `t` of a triangle, cut `depth` times
/// already, `seen` does not see, as the module says.
fn judge(t: Triangle, depth: u32, seen: &dyn Fn(P3) -> bool, hidden: &mut Hidden) {
    let quarters = quartered(&t);
    let long = longest(&t);
    if long > COARSE && depth < DEPTH {
        for q in quarters {
            judge(q, depth + 1, seen, hidden);
        }
        return;
    }
    let looks = quarters.map(|q| seen(centroid(&q)));
    if looks.iter().all(|s| *s == looks[0]) {
        if !looks[0] {
            hidden.add(&t);
        }
        return;
    }
    if long / 2.0 <= PIECE || depth + 1 >= DEPTH {
        for (q, s) in quarters.iter().zip(looks) {
            if !s {
                hidden.add(q);
            }
        }
        return;
    }
    for q in quarters {
        judge(q, depth + 1, seen, hidden);
    }
}

/// A triangle cut in four at the middles of its edges: the three corners'
/// quarters and the middle one.
fn quartered(t: &Triangle) -> [Triangle; 4] {
    let mid = |a: P3, b: P3| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
    let (ab, bc, ca) = (mid(t[0], t[1]), mid(t[1], t[2]), mid(t[2], t[0]));
    [[t[0], ab, ca], [ab, t[1], bc], [ca, bc, t[2]], [ab, bc, ca]]
}

/// A triangle's longest edge.
fn longest(t: &Triangle) -> f64 {
    (0..3).map(|k| norm([t[(k + 1) % 3][0] - t[k][0], t[(k + 1) % 3][1] - t[k][1], t[(k + 1) % 3][2] - t[k][2]])).fold(0.0, f64::max)
}

/// The triangles of `part` not `seen`, in patches joined along their edges,
/// each patch in the order of its triangles, the patches by their first.
fn patches(part: &[Triangle], seen: &[bool]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..part.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let key = |p: P3| p.map(f64::to_bits);
    let mut by_edge: HashMap<([u64; 3], [u64; 3]), usize> = HashMap::new();
    for (i, t) in part.iter().enumerate().filter(|(i, _)| !seen[*i]) {
        for k in 0..3 {
            let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
            let edge = if a <= b { (a, b) } else { (b, a) };
            match by_edge.get(&edge) {
                Some(&j) => {
                    let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
                    if ri != rj {
                        parent[ri.max(rj)] = ri.min(rj);
                    }
                }
                None => {
                    by_edge.insert(edge, i);
                }
            }
        }
    }
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut index: HashMap<usize, usize> = HashMap::new();
    for i in (0..part.len()).filter(|i| !seen[*i]) {
        let r = root(&mut parent, i);
        let at = *index.entry(r).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[at].push(i);
    }
    out
}

/// A triangle's normal as it is wound, twice its area long.
fn winding(t: &Triangle) -> P3 {
    let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

fn centroid(t: &Triangle) -> P3 {
    [(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0, (t[0][2] + t[1][2] + t[2][2]) / 3.0]
}
