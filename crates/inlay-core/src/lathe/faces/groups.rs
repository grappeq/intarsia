//! The faces that are cut in one go, the mill not lifted between them.

use std::collections::HashMap;

use super::look::{within_a_turn, Face};
use crate::model::Triangle;
use crate::toolpath::P3;

/// How far apart two corners of a part may be and be one, mm.
const SAME: f64 = 1e-3;
/// How far apart two faces' angles may end and still meet, degrees.
const MEET: f64 = 1.0;

/// Faces that touch and whose angles meet.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// In the order they were picked in.
    pub faces: Vec<Member>,
    /// The angle the group begins at, from 0 up to 360, and how far the bar turns for all of
    /// it, 360 at the most.
    pub from: f64,
    pub turns: f64,
}

/// A face of a group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Member {
    /// Its place among the faces picked.
    pub face: usize,
    /// The angle it begins at, counted on from the group's: past 360 where the group is.
    pub from: f64,
}

/// The `faces` in groups, by the first of each. One that looks along the bar is in none.
pub fn groups(faces: &[Face]) -> Vec<Group> {
    let touch = touching(faces);
    let mut starts: Vec<Option<f64>> = vec![None; faces.len()];
    let mut out = Vec::new();
    for first in 0..faces.len() {
        let Some(span) = faces[first].span.filter(|_| starts[first].is_none()) else { continue };
        starts[first] = Some(span.from);
        // Those nearest the first come first, so that a group all round is counted both ways.
        let mut of = vec![first];
        let mut next = 0;
        while next < of.len() {
            let at = of[next];
            next += 1;
            let (Some(start), Some(span)) = (starts[at], faces[at].span) else { continue };
            for other in (0..faces.len()).filter(|&other| touch.contains(&[at.min(other), at.max(other)])) {
                let Some(there) = faces[other].span.filter(|_| starts[other].is_none()) else { continue };
                if let Some(from) = meets([start, start + span.turns], [there.from, there.to()]) {
                    starts[other] = Some(from);
                    of.push(other);
                }
            }
        }
        of.sort_unstable();
        let member = |face: usize| Some((Member { face, from: starts[face]? }, faces[face].span?.turns));
        let members: Vec<(Member, f64)> = of.into_iter().filter_map(member).collect();
        let from = members.iter().map(|(one, _)| one.from).fold(f64::INFINITY, f64::min);
        let to = members.iter().map(|(one, turns)| one.from + turns).fold(f64::NEG_INFINITY, f64::max);
        let begins = within_a_turn(from);
        let faces = members.into_iter().map(|(one, _)| Member { from: one.from - from + begins, ..one }).collect();
        out.push(Group { faces, from: begins, turns: (to - from).min(360.0) });
    }
    out
}

/// Where the second stretch of angles begins, by so many whole turns that it comes nearest to
/// the first, where the two then meet.
fn meets([from, to]: [f64; 2], [low, high]: [f64; 2]) -> Option<f64> {
    let nearest = (((from + to) - (low + high)) / 720.0).round() * 360.0;
    (low + nearest <= to + MEET && high + nearest >= from - MEET).then_some(low + nearest)
}

/// The pairs of faces that have an edge in common, or two corners at the least.
fn touching(faces: &[Face]) -> std::collections::HashSet<[usize; 2]> {
    let mut corners = Corners::default();
    let mut of_each: Vec<Vec<usize>> = Vec::new();
    for (face, one) in faces.iter().enumerate() {
        for corner in one.pieces.iter().flat_map(|piece| piece.triangle as Triangle) {
            let at = corners.place(corner);
            of_each.resize_with(of_each.len().max(at + 1), Vec::new);
            if of_each[at].last() != Some(&face) {
                of_each[at].push(face);
            }
        }
    }
    let mut common: HashMap<[usize; 2], usize> = HashMap::new();
    for of in &of_each {
        for (i, a) in of.iter().enumerate() {
            for b in &of[i + 1..] {
                *common.entry([*a.min(b), *a.max(b)]).or_default() += 1;
            }
        }
    }
    common.into_iter().filter(|(_, count)| *count >= 2).map(|(pair, _)| pair).collect()
}

/// Corners by where they are, those within [`SAME`] of one another as one.
#[derive(Default)]
struct Corners {
    all: Vec<P3>,
    cells: HashMap<[i64; 3], Vec<usize>>,
}

impl Corners {
    fn place(&mut self, p: P3) -> usize {
        let cell = p.map(|v| (v / SAME).floor() as i64);
        for i in 0..27 {
            let beside = [cell[0] + i % 3 - 1, cell[1] + i / 3 % 3 - 1, cell[2] + i / 9 - 1];
            let near = |at: &&usize| (0..3).map(|k| (self.all[**at][k] - p[k]).powi(2)).sum::<f64>() <= SAME * SAME;
            if let Some(at) = self.cells.get(&beside).and_then(|there| there.iter().find(near)) {
                return *at;
            }
        }
        self.all.push(p);
        self.cells.entry(cell).or_default().push(self.all.len() - 1);
        self.all.len() - 1
    }
}
