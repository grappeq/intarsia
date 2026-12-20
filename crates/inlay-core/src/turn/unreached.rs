//! What of a part no side of the list reaches, where the list turns the
//! material over: each face of the part that no face of the material up on
//! a side sees from above, with its area and where it is.
//!
//! **Seen from above**, from a face of the material up, is where a tool
//! coming straight down can touch the part as it lies with that face up: a
//! triangle of the part that faces up and has nothing of the part over it,
//! or that stands upright (within [`UPRIGHT`] of it) and has nothing of the
//! part over the place just outside it, a wall open above and not under an
//! overhang. A triangle that faces down is seen from no face up. Each
//! triangle is taken by its centre, whole: a face partly seen counts by the
//! area of its triangles not seen. The material round the part, and the
//! other parts, are not counted: a face is said to be seen where the part
//! alone lets a tool reach it, as the shapes of the part are found.
//!
//! The faces of the material asked are the face first up, and every face up
//! on a side of the list that is turned over: the face first underneath
//! after a turn over about X or about Y, the face first up again after two.
//! A side the drawing is not turned into yet adds nothing.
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

use super::place::{point_as_lying, triangles_as_lying};
use super::shapes::lie_of;
use super::{lies, stretches, Face, Lie};
use crate::holes::{norm, unit, PartFace, Solid, UPRIGHT};
use crate::model::Triangle;
use crate::project::Project;
use crate::toolpath::P3;

/// How far off a triangle's centre the solid is asked, mm.
const OFF: f64 = 1e-3;

/// A face not reached, or less, is not said: mm².
const LEAST: f64 = 0.01;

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
    /// Where it is: the centre of its largest triangle not reached, in the
    /// stock as the material first lay, mm to a hundredth.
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
    let mut from = vec![Face::Top];
    for lie in lies(project) {
        let up = lie.up();
        if lie.plan_flips().is_some() && lie_of(up).is_some() && !from.contains(&up) {
            from.push(up);
        }
    }
    let size = crate::views::size_of(project);
    let seen = seen_from(&part, &from, size)?;
    let area_of = |t: &Triangle| norm(winding(t)) / 2.0;
    // The entries: by face, or by patch.
    let groups: Vec<(Option<usize>, Vec<usize>)> = match faces {
        Some(faces) => faces
            .iter()
            .enumerate()
            .map(|(i, f)| (Some(i), (f.first..(f.first + f.count).min(part.len())).filter(|&t| !seen[t]).collect()))
            .collect(),
        None => patches(&part, &seen).into_iter().map(|p| (None, p)).collect(),
    };
    let hundredth = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
    let mut out: Vec<UnreachedFace> = groups
        .into_iter()
        .filter_map(|(face, hidden)| {
            let area: f64 = hidden.iter().map(|&t| area_of(&part[t])).sum();
            if area < LEAST {
                return None;
            }
            let largest = hidden.iter().copied().max_by(|&a, &b| area_of(&part[a]).total_cmp(&area_of(&part[b])))?;
            let c = centroid(&part[largest]);
            let zs = hidden.iter().flat_map(|&t| part[t].iter().map(|p| p[2]));
            let (low, high) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| (l.min(z), h.max(z)));
            Some(UnreachedFace { face, area: hundredth(area), at: [hundredth(c[0]), hundredth(c[1])], low: hundredth(low), high: hundredth(high) })
        })
        .collect();
    out.sort_by(|a, b| b.area.total_cmp(&a.area).then(a.face.cmp(&b.face)));
    let area = hundredth(out.iter().map(|f| f.area).sum());
    Some(Unreached { model, from, by_faces: faces.is_some(), faces: out, area })
}

/// Of each triangle of `part`, placed as the material first lay, whether a
/// face of `from` up sees it from above. None where a face cannot be laid
/// up.
pub(crate) fn seen_from(part: &[Triangle], from: &[Face], size: [f64; 3]) -> Option<Vec<bool>> {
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
    let mut seen = vec![false; part.len()];
    let sin = UPRIGHT.sin();
    for face in from {
        let lie = lie_of(*face)?;
        let lying = triangles_as_lying(part, lie, size)?;
        let solid = if lie == Lie::FIRST { None } else { Some(Solid::new(&lying)) };
        let solid = solid.as_ref().unwrap_or(&first);
        // A way out as the part lies: the lie turns it as it turns a point
        // about the origin.
        let turned = |d: P3| {
            let (o, e) = (point_as_lying(lie, size, [0.0; 3]).unwrap(), point_as_lying(lie, size, d).unwrap());
            [e[0] - o[0], e[1] - o[1], e[2] - o[2]]
        };
        for (i, t) in lying.iter().enumerate() {
            let Some(d) = out[i].filter(|_| !seen[i]).map(turned) else { continue };
            let c = centroid(t);
            seen[i] = if d[2] > sin {
                solid.clear_above([c[0], c[1], c[2] + OFF])
            } else if d[2] >= -sin {
                let flat = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
                let beside = [c[0] + d[0] / flat * OFF, c[1] + d[1] / flat * OFF, c[2]];
                solid.clear_above(beside)
            } else {
                false
            };
        }
    }
    Some(seen)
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
