//! A part's round holes told apart by how they end, from its faces: the
//! surfaces its file is made of, as the reader hands them on beside the
//! triangles (`docs/formats.md`, "A model's part").
//!
//! Every face is first held against its own triangles: a plane's lie in one
//! plane square to its normal, a cylinder's at its radius from its axis, a
//! cone's and a sphere's on them. A face that does not agree is set aside,
//! and said to be: what it would tell is told from the triangles alone.
//!
//! A hole is an upright cylinder, or several pieces of one round one axis,
//! one above the other without a gap, that goes a whole turn, with the
//! part's material round it and air inside it. Which of the two it has on
//! each side is read from the triangles themselves, by whether a point lies
//! inside the part's solid, at five heights along it: a file's winding of
//! its triangles says nothing, and a face's `reversed` (true of a hole's
//! wall, as the reader writes it) is held against them: where it says
//! otherwise, the triangles are believed and it is named. Its circle is
//! measured on its triangles. Its bottom is read, in this order:
//!
//! - **Not reached**: something of the part lies above it, inside its wall:
//!   it opens downward, lies closed inside the part, or is covered in part.
//!   Named, once for an axis, and no shape.
//! - **Through**: its wall reaches the part's bottom.
//! - **Point**: a cone goes on from its bottom, beginning at its radius,
//!   narrowing downward and coming to a tip on its axis, as its triangles
//!   show: the point's angle twice the cone's half-angle, the tip the cone's
//!   lowest point.
//! - **Flat**: the part's material just under its bottom, all round inside
//!   its wall.
//! - **Open**: otherwise, it opens at its bottom into what lies under it.
//!   It is through where the triangles' way through the part is its circle,
//!   and its bottom is not given where it is not.
//!
//! What goes less than a turn (the round corner of a pocket) is no hole; a
//! cylinder with the part inside it and air round it is a boss or a pin. A
//! hole whose axis is not upright cannot be cut from above, and is named,
//! once for an axis.
//!
//! The part's triangles are sorted by where they lie seen from above once,
//! so that a point is held against those over and under it alone; and what
//! is cheap to look at, the faces' numbers and how far round they go, is
//! looked at before the solid is asked.

use std::cell::{OnceCell, RefCell};

use serde::Deserialize;

use crate::geom::Point;
use crate::model::{Triangle, LEVEL};
use crate::project::PlacedModel;
use crate::tilt::Stance;
use crate::toolpath::P3;

/// What a face of a part's file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FaceKind {
    Plane,
    Cylinder,
    Cone,
    Torus,
    Sphere,
    #[serde(other)]
    Other,
}

/// One face of a part's file, as the reader hands it on: what surface it
/// is, which run of the part's triangles is it, and the surface's numbers,
/// in the file's own axes and millimetres.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartFace {
    pub kind: FaceKind,
    /// Its run of triangles, of the part's as the core is given them.
    pub first: usize,
    pub count: usize,
    /// Its outward side is against its surface's own normal: a hole's wall
    /// and a drill point's cone. Held against the triangles, never believed
    /// over them.
    #[serde(default)]
    pub reversed: bool,
    /// Of a plane.
    #[serde(default)]
    pub normal: Option<[f64; 3]>,
    /// Of a cylinder, a cone and a torus: the axis's direction, and a point
    /// on it; of a sphere, `at` is its centre.
    #[serde(default)]
    pub axis: Option<[f64; 3]>,
    #[serde(default)]
    pub at: Option<[f64; 3]>,
    /// Of a cylinder and a sphere; of a cone, at `at`; of a torus, the
    /// large one.
    #[serde(default)]
    pub radius: Option<f64>,
    /// Of a cone, radians.
    #[serde(default)]
    pub semi_angle: Option<f64>,
    /// Of a torus.
    #[serde(default)]
    pub minor: Option<f64>,
    /// How far round its axis a cylinder, cone or torus goes, radians.
    #[serde(default)]
    pub sweep: Option<f64>,
    #[serde(default)]
    pub area: Option<f64>,
    /// The faces it shares an edge with, by their place in the list.
    #[serde(default)]
    pub meets: Vec<usize>,
}

/// Reads a part's faces from their JSON. An empty text, `null` or an empty
/// list is none: a part read from a mesh has no faces.
pub fn parse_faces(json: &str) -> Result<Option<Vec<PartFace>>, String> {
    let json = json.trim();
    if json.is_empty() || json == "null" {
        return Ok(None);
    }
    serde_json::from_str::<Vec<PartFace>>(json)
        .map(|faces| (!faces.is_empty()).then_some(faces))
        .map_err(|e| format!("the part's faces are not as a reader writes them ({e})"))
}

/// Whether faces fit `count` triangles: every triangle in exactly one face,
/// and every number of them a number. Faces of another reading of the
/// file, or damaged, do not.
pub fn fit(faces: &[PartFace], count: usize) -> bool {
    let mut runs: Vec<(usize, usize)> = faces.iter().map(|f| (f.first, f.count)).collect();
    runs.sort_unstable();
    let mut next = 0;
    for (first, n) in runs {
        if first != next || n == 0 {
            return false;
        }
        next = match first.checked_add(n) {
            Some(end) => end,
            None => return false,
        };
    }
    let finite = |v: &Option<[f64; 3]>| v.is_none_or(|v| v.iter().all(|x| x.is_finite()));
    let number = |v: &Option<f64>| v.is_none_or(f64::is_finite);
    next == count
        && faces.iter().all(|f| {
            finite(&f.normal)
                && finite(&f.axis)
                && finite(&f.at)
                && number(&f.radius)
                && number(&f.semi_angle)
                && number(&f.sweep)
                && f.meets.iter().all(|m| *m < faces.len())
        })
}

/// How a part is placed, as [`PlacedModel::place`] places its triangles,
/// for the points and directions of its faces.
pub struct Placing {
    stance: Stance,
    /// An axis is upright within this angle, radians: [`UPRIGHT`], or
    /// [`UPRIGHT_TILTED`] for a part with a tilt.
    pub(crate) upright: f64,
    sin: f64,
    cos: f64,
    low: P3,
    corner: [f64; 2],
    at: [f64; 2],
    lift: f64,
}

impl Placing {
    /// The placing of `placed` for the file's `triangles`. None where there
    /// are none.
    pub fn of(placed: &PlacedModel, triangles: &[Triangle]) -> Option<Placing> {
        let (low, high) = placed.own_box(triangles)?;
        let (sin, cos, corner) = placed.turning(low, high);
        Some(Placing {
            stance: placed.stance(),
            upright: upright_within(placed),
            sin,
            cos,
            low,
            corner,
            at: placed.at,
            lift: placed.lift,
        })
    }

    /// A point of the file, where it lies in the stock.
    pub fn point(&self, p: P3) -> P3 {
        let s = self.stance.stand(p);
        let (x, y) = (s[0] - self.low[0], s[1] - self.low[1]);
        [
            x * self.cos - y * self.sin - self.corner[0] + self.at[0],
            x * self.sin + y * self.cos - self.corner[1] + self.at[1],
            s[2] - self.low[2] + self.lift,
        ]
    }

    /// A direction of the file, as it points in the stock.
    pub fn direction(&self, d: P3) -> P3 {
        let s = self.stance.stand(d);
        [
            s[0] * self.cos - s[1] * self.sin,
            s[0] * self.sin + s[1] * self.cos,
            s[2],
        ]
    }
}

/// How a hole ends.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    Through,
    Flat,
    /// The tip's height, and the point's angle in degrees.
    Point { tip: f64, angle: f64 },
    /// It opens at its bottom into what lies under it: through where the
    /// triangles' way through the part is its circle, else not given, which
    /// the sentence says.
    Open(String),
}

/// A round hole of a part, as it lies in the stock.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    /// Its circle as its triangles have it.
    pub centre: Point,
    pub radius: f64,
    /// Twice its cylinder's radius, as its face has it: exact, where the
    /// triangles' is to the reader's tolerance.
    pub diameter: f64,
    /// Where its wall begins and ends, mm above the stock's bottom.
    pub top: f64,
    pub floor: f64,
    pub end: End,
}

/// A cylinder is upright, and a cone shares a hole's axis, within this
/// angle, radians.
pub(crate) const UPRIGHT: f64 = 0.5 * std::f64::consts::PI / 180.0;

/// As [`UPRIGHT`], for a part with a tilt, whose holes lean by what it was
/// turned by: a hole drilled upright through 100 mm is then under a
/// hundredth of a millimetre off at its end. Wide enough for an angle typed
/// to a hundredth of a degree that brings a sloping hole upright, and for one
/// read from triangles of single precision.
const UPRIGHT_TILTED: f64 = 0.005 * std::f64::consts::PI / 180.0;

/// How near upright an axis or a wall of a part placed so must be to be so,
/// radians.
pub(crate) fn upright_within(placed: &PlacedModel) -> f64 {
    if placed.tilt.is_some() { UPRIGHT_TILTED } else { UPRIGHT }
}

/// Two pieces of one hole's wall have their axes within this, and their
/// radii, mm.
const SAME_AXIS: f64 = 0.01;

/// A cone goes on from a hole's bottom where its top is within this of
/// it, mm.
const MEETS: f64 = 0.05;

/// A face agrees with its triangles, and a cone is a hole's point, where
/// its triangles lie on its surface within this, mm. The reader's triangles
/// have their corners on the surface, to the precision of a 32-bit number:
/// well under a thousandth of a millimetre on a part a metre long. A
/// hundredth is far above that and far below what a drill would notice.
pub const AGREE: f64 = 0.01;

/// Of a part whose faces do not all agree with its triangles.
pub const SET_ASIDE: &str =
    "Some of the part's faces do not fit what their triangles show: they are set aside, and what they would tell of its holes is told from its triangles alone.";

/// The holes of a part placed by `placing`, its triangles `part` as they lie
/// in the stock, its bottom at `bottom`, from its `faces`; and what is
/// found that is no shape, in words.
pub fn holes(part: &[Triangle], faces: &[PartFace], placing: &Placing, bottom: f64) -> (Vec<Hole>, Vec<String>) {
    holes_in(&Reading::new(part, faces, placing, bottom))
}

/// A part's triangles as placed and its faces, with what is found of them
/// that every reading of them shares: which faces agree with their
/// triangles, the solid, asked for only when it is needed, and which faces
/// a hole or an edge has told of.
pub(crate) struct Reading<'a> {
    pub part: &'a [Triangle],
    pub faces: &'a [PartFace],
    pub placing: &'a Placing,
    pub bottom: f64,
    /// Each face held against its own triangles: see [`agrees`].
    pub kept: Vec<bool>,
    solid: OnceCell<Solid<'a>>,
    /// The faces a hole or an edge is made of, or that were named.
    pub told: RefCell<Vec<bool>>,
}

impl<'a> Reading<'a> {
    pub fn new(part: &'a [Triangle], faces: &'a [PartFace], placing: &'a Placing, bottom: f64) -> Reading<'a> {
        let kept = faces
            .iter()
            .map(|f| agrees(f, &part[f.first..f.first + f.count], placing))
            .collect();
        Reading {
            part,
            faces,
            placing,
            bottom,
            kept,
            solid: OnceCell::new(),
            told: RefCell::new(vec![false; faces.len()]),
        }
    }

    pub fn solid(&self) -> &Solid<'a> {
        self.solid.get_or_init(|| Solid::new(self.part))
    }

    /// A face's run of triangles, as placed.
    pub fn of(&self, face: &PartFace) -> &'a [Triangle] {
        &self.part[face.first..face.first + face.count]
    }

    fn tell(&self, face: usize) {
        self.told.borrow_mut()[face] = true;
    }
}

/// [`holes`] of a reading.
pub(crate) fn holes_in(reading: &Reading) -> (Vec<Hole>, Vec<String>) {
    let (part, faces, placing, bottom) = (reading.part, reading.faces, reading.placing, reading.bottom);
    let solid = || reading.solid();
    let mut notes = Vec::new();
    let mm = millimetres;
    let tau = std::f64::consts::TAU;
    let of = |f: &PartFace| reading.of(f);
    let kept = &reading.kept;
    if kept.iter().any(|k| !k) {
        notes.push(SET_ASIDE.to_string());
    }

    // The cylinders kept, upright ones by centre and radius, the others by
    // the line of their axis.
    struct Upright {
        centre: Point,
        radius: f64,
        faces: Vec<usize>,
    }
    struct Slanted {
        at: P3,
        axis: P3,
        faces: Vec<usize>,
    }
    let mut upright: Vec<Upright> = Vec::new();
    let mut slanted: Vec<Slanted> = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        if face.kind != FaceKind::Cylinder || !kept[i] {
            continue;
        }
        // Kept, a cylinder has all three: see `agrees`.
        let (Some(axis), Some(at), Some(radius)) = (face.axis, face.at, face.radius) else {
            continue;
        };
        let d = unit(placing.direction(axis));
        let at = placing.point(at);
        if d[2].abs() >= placing.upright.cos() {
            // Its axis where it crosses the stock's bottom.
            let centre = [at[0] - d[0] / d[2] * at[2], at[1] - d[1] / d[2] * at[2]];
            match upright.iter_mut().find(|w| {
                crate::geom::distance(w.centre, centre) <= SAME_AXIS && (w.radius - radius).abs() <= SAME_AXIS
            }) {
                Some(wall) => wall.faces.push(i),
                None => upright.push(Upright {
                    centre,
                    radius,
                    faces: vec![i],
                }),
            }
        } else {
            let on_line = |s: &Slanted| {
                let off = [at[0] - s.at[0], at[1] - s.at[1], at[2] - s.at[2]];
                norm(cross(s.axis, d)) <= UPRIGHT.sin() && norm(cross(off, s.axis)) <= SAME_AXIS
            };
            match slanted.iter_mut().find(|s| on_line(s)) {
                Some(line) => line.faces.push(i),
                None => slanted.push(Slanted {
                    at,
                    axis: d,
                    faces: vec![i],
                }),
            }
        }
    }

    // What is not reached, once for an axis.
    let mut unreached: Vec<(Point, String)> = Vec::new();
    let mut found = Vec::new();
    for wall in upright {
        let sweeps: Option<f64> = wall.faces.iter().map(|&i| faces[i].sweep).sum();
        if sweeps.is_some_and(|s| s < tau - 0.01) {
            continue;
        }
        // The pieces one above the other without a gap.
        let mut pieces: Vec<(f64, f64, usize)> = wall
            .faces
            .iter()
            .map(|&i| {
                let (lo, hi) = z_range(of(&faces[i]));
                (lo, hi, i)
            })
            .collect();
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut runs: Vec<(f64, f64, Vec<usize>)> = Vec::new();
        for (lo, hi, i) in pieces {
            match runs.last_mut() {
                Some(run) if lo <= run.1 + 1e-3 => {
                    run.1 = run.1.max(hi);
                    run.2.push(i);
                }
                _ => runs.push((lo, hi, vec![i])),
            }
        }
        // From the top down, so that what is said of an axis is of its
        // highest piece.
        runs.reverse();
        for (floor, top, run) in runs {
            if top <= floor + LEVEL {
                continue;
            }
            let sweeps: Option<f64> = run.iter().map(|&i| faces[i].sweep).sum();
            let points: Vec<P3> = run.iter().flat_map(|&i| of(&faces[i]).iter().flatten().copied()).collect();
            if sweeps.is_some_and(|s| s < tau - 0.01) || !whole_turn(&points, wall.centre) {
                continue;
            }
            // Its circle as its triangles have it, held against its face's.
            let Some((c, r)) = circle_of(&points) else {
                continue;
            };
            let first = &faces[run[0]];
            let axis = unit(placing.direction(first.axis.unwrap_or([0.0, 0.0, 1.0])));
            let at = placing.point(first.at.unwrap_or([0.0; 3]));
            let middle = (floor + top) / 2.0;
            let on_axis = [
                at[0] + axis[0] / axis[2] * (middle - at[2]),
                at[1] + axis[1] / axis[2] * (middle - at[2]),
            ];
            if crate::geom::distance(on_axis, c) > AGREE || (r - wall.radius).abs() > AGREE {
                if !notes.iter().any(|n| n == SET_ASIDE) {
                    notes.push(SET_ASIDE.to_string());
                }
                continue;
            }
            let solid = solid();
            let near = (r * 0.25).min(0.2);
            let (hollow, boss) = sides(|rho, z| solid.share(c, rho, z), r, near, floor, top);
            // What the faces say of it, held against what the triangles say:
            // a wall reversed looks in, to its axis, as a hole's does.
            let says_hollow = run.iter().all(|&i| faces[i].reversed);
            let says_boss = run.iter().all(|&i| !faces[i].reversed);
            if hollow != boss && ((hollow && !says_hollow) || (boss && !says_boss)) {
                notes.push(format!(
                    "The part's faces say the round wall {} mm wide at ({}, {}) is {}, its triangles that it is {}: the triangles are believed.",
                    mm(2.0 * r),
                    mm(c[0]),
                    mm(c[1]),
                    if says_hollow { "a hole's" } else if says_boss { "a pin's" } else { "partly a hole's and partly a pin's" },
                    if hollow { "a hole's" } else { "a pin's" },
                ));
            }
            if !hollow || boss {
                // The part inside it and air round it: a boss, a pin.
                continue;
            }
            for &i in &run {
                reading.tell(i);
            }
            let what = format!("A round hole {} mm wide at ({}, {})", mm(2.0 * r), mm(c[0]), mm(c[1]));
            let step = ((top - floor) / 4.0).min(0.05);
            let ring = |rho: f64, z: f64| -> Vec<P3> {
                (0..8)
                    .map(|k| {
                        let a = (k as f64 + 0.37) / 8.0 * tau;
                        [c[0] + rho * a.cos(), c[1] + rho * a.sin(), z]
                    })
                    .collect()
            };
            // Reached from above: nothing of the part over it, inside its wall.
            let clear = ring(r - near, top - step).iter().filter(|p| solid.clear_above(**p)).count();
            if clear < 8 {
                let centre_clear = solid.clear_above([c[0], c[1], top - step]);
                let below = || {
                    floor <= bottom + LEVEL || ring(r - near, floor + step).iter().all(|p| solid.clear_below(*p))
                };
                // Covered all round its rim: open under the part, or closed
                // in it where its middle is covered too; else covered in part,
                // as by a ledge, or as a groove round a narrower bore is.
                let note = if clear == 0 && below() {
                    format!("{what} opens downward, under the part: it is not reached from above.")
                } else if clear == 0 && !centre_clear {
                    format!("{what} lies closed inside the part: it is not reached.")
                } else {
                    format!("{what} is covered above in part: it is not reached from above.")
                };
                if !unreached.iter().any(|(at, _)| crate::geom::distance(*at, c) <= SAME_AXIS) {
                    unreached.push((c, note));
                }
                continue;
            }
            let diameter = 2.0 * wall.radius;
            let end = if floor <= bottom + 1e-3 {
                End::Through
            } else if let Some((tip, angle, cone)) = point_below(faces, kept, placing, part, c, r, floor) {
                reading.tell(cone);
                if tip <= bottom + LEVEL {
                    End::Open(format!(
                        "{what} narrows to the part's bottom and opens there: its bottom is not given."
                    ))
                } else {
                    End::Point { tip, angle }
                }
            } else if ring(r - near, floor - step).iter().all(|p| solid.holds(*p)) {
                End::Flat
            } else {
                End::Open(format!(
                    "{what} opens at its bottom into what lies under it: its bottom is not given."
                ))
            };
            found.push(Hole {
                centre: c,
                radius: r,
                diameter,
                top,
                floor,
                end,
            });
        }
    }
    notes.extend(unreached.into_iter().map(|(_, note)| note));

    // A hole at an angle: not reached from above, once for its axis.
    for line in slanted {
        let sweeps: Option<f64> = line.faces.iter().map(|&i| faces[i].sweep).sum();
        if sweeps.is_some_and(|s| s < tau - 0.01) {
            continue;
        }
        let d = line.axis;
        let any = if d[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let u = unit(cross(d, any));
        let w = cross(d, u);
        let around = |p: &P3| {
            let off = [p[0] - line.at[0], p[1] - line.at[1], p[2] - line.at[2]];
            dot(off, w).atan2(dot(off, u))
        };
        let angles: Vec<f64> = line.faces.iter().flat_map(|&i| of(&faces[i]).iter().flatten().map(around)).collect();
        if !widest_gap_under(angles, tau / 8.0) {
            continue;
        }
        let mut narrowest: Option<f64> = None;
        for &i in &line.faces {
            let radius = faces[i].radius.unwrap_or(0.0);
            if narrowest.is_some_and(|n| n <= radius) {
                continue;
            }
            if hollow_across(solid(), d, line.at, radius, of(&faces[i])) {
                narrowest = Some(radius);
                for &j in &line.faces {
                    reading.tell(j);
                }
            }
        }
        if let Some(radius) = narrowest {
            notes.push(leaning(radius, d[2].abs().min(1.0).acos(), [line.at[0], line.at[1]]));
        }
    }
    (found, notes)
}

/// What is said of a hole of `radius` whose axis is `lean` radians from
/// upright, at `at` seen from above: it is no shape.
pub(crate) fn leaning(radius: f64, lean: f64, at: Point) -> String {
    let mm = millimetres;
    format!(
        "A hole {} mm wide at {}° to upright, near ({}, {}): it is not cut from above.",
        mm(2.0 * radius),
        mm(lean.to_degrees()),
        mm(at[0]),
        mm(at[1])
    )
}

/// Whether a face agrees with its own triangles, `ts`, as placed: its
/// numbers are there, and its triangles' corners lie on its surface.
fn agrees(face: &PartFace, ts: &[Triangle], placing: &Placing) -> bool {
    let points = || ts.iter().flatten();
    let direction = |v: Option<[f64; 3]>| {
        v.map(|v| placing.direction(v))
            .filter(|v| norm(*v) > 1e-9)
            .map(unit)
    };
    let point = |v: Option<[f64; 3]>| v.map(|v| placing.point(v));
    let length = |v: Option<f64>| v.filter(|v| v.is_finite() && *v > 0.0 && *v <= PlacedModel::MOST_LENGTH);
    // A point's distance from an axis, and how far along it from `at`.
    let from_axis = |p: &P3, at: P3, d: P3| {
        let off = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
        (norm(cross(off, d)), dot(off, d))
    };
    match face.kind {
        FaceKind::Plane => {
            let Some(n) = direction(face.normal) else {
                return false;
            };
            let (lo, hi) = points().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                let h = dot(*p, n);
                (lo.min(h), hi.max(h))
            });
            hi - lo <= AGREE
        }
        FaceKind::Cylinder => {
            let (Some(d), Some(at), Some(r)) = (direction(face.axis), point(face.at), length(face.radius)) else {
                return false;
            };
            points().all(|p| (from_axis(p, at, d).0 - r).abs() <= AGREE)
        }
        FaceKind::Cone => {
            let (Some(d), Some(at)) = (direction(face.axis), point(face.at)) else {
                return false;
            };
            match (face.radius, face.semi_angle) {
                (Some(r0), Some(semi)) => {
                    if !(r0 >= 0.0 && semi > 0.0 && semi < std::f64::consts::FRAC_PI_2) {
                        return false;
                    }
                    let tan = semi.tan();
                    points().all(|p| {
                        let (rho, t) = from_axis(p, at, d);
                        (rho - (r0 + t * tan).abs()).abs() <= AGREE
                    })
                }
                // Without its numbers there is nothing to hold, and a point
                // below a hole is measured on its triangles alone.
                _ => true,
            }
        }
        FaceKind::Sphere => {
            let (Some(at), Some(r)) = (point(face.at), length(face.radius)) else {
                return false;
            };
            points().all(|p| (norm([p[0] - at[0], p[1] - at[1], p[2] - at[2]]) - r).abs() <= AGREE)
        }
        FaceKind::Torus | FaceKind::Other => true,
    }
}

/// Whether the inside of a wall `radius` round, between `floor` and `top`,
/// is air with the part round it (hollow), or the part with air round it (a
/// boss), at any of five heights along it, by `share`, the share of points
/// at a distance and a height that lie in the part.
fn sides(share: impl Fn(f64, f64) -> f64, radius: f64, near: f64, floor: f64, top: f64) -> (bool, bool) {
    let (mut hollow, mut boss) = (false, false);
    for f in [0.5, 0.25, 0.75, 0.1, 0.9] {
        let z = floor + f * (top - floor);
        let (within, round) = (share(radius - near, z), share(radius + near, z));
        hollow |= within < 0.25 && round > 0.75;
        boss |= within > 0.75 && round < 0.25;
    }
    (hollow, boss)
}

/// The tip and the angle of a cone that goes on down from a hole's bottom at
/// `floor`, round `centre`, `radius` wide: one that begins at the hole's
/// radius, narrows downward and comes to a tip on its axis, its triangles
/// lying on that within [`AGREE`]. The angle is its face's where it has one,
/// which [`agrees`] has held against its triangles, else its triangles'.
fn point_below(
    faces: &[PartFace],
    kept: &[bool],
    placing: &Placing,
    part: &[Triangle],
    centre: Point,
    radius: f64,
    floor: f64,
) -> Option<(f64, f64, usize)> {
    faces.iter().zip(kept).enumerate().find_map(|(i, (face, kept))| {
        let (FaceKind::Cone, true, Some(axis)) = (face.kind, *kept, face.axis) else {
            return None;
        };
        let d = unit(placing.direction(axis));
        if d[2].abs() < placing.upright.cos() {
            return None;
        }
        let ts = &part[face.first..face.first + face.count];
        let (low, high) = z_range(ts);
        if (high - floor).abs() > MEETS || high - low <= LEVEL {
            return None;
        }
        // Its radius at each height, from the hole's radius at its top to
        // nothing at its tip.
        let slope = radius / (high - low);
        let on_it = ts.iter().flatten().all(|p| {
            let rho = crate::geom::distance([p[0], p[1]], centre);
            (rho - slope * (p[2] - low)).abs() <= AGREE
        });
        if !on_it {
            return None;
        }
        let angle = match face.semi_angle {
            Some(semi) if semi > 0.0 && semi < std::f64::consts::FRAC_PI_2 => 2.0 * semi.to_degrees(),
            _ => 2.0 * slope.atan().to_degrees(),
        };
        Some((low, angle, i))
    })
}

/// The lowest and the highest of triangles.
pub(crate) fn z_range(ts: &[Triangle]) -> (f64, f64) {
    ts.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
        (lo.min(p[2]), hi.max(p[2]))
    })
}

/// Whether points go a whole turn round `centre` seen from above, with no
/// gap round it wider than an eighth of a turn.
fn whole_turn(points: &[P3], centre: Point) -> bool {
    widest_gap_under(
        points.iter().map(|p| (p[1] - centre[1]).atan2(p[0] - centre[0])).collect(),
        std::f64::consts::TAU / 8.0,
    )
}

/// Whether angles go round with no gap between two of them wider than
/// `most`.
fn widest_gap_under(mut angles: Vec<f64>, most: f64) -> bool {
    if angles.len() < 3 {
        return false;
    }
    angles.sort_by(f64::total_cmp);
    let widest = angles
        .windows(2)
        .map(|w| w[1] - w[0])
        .chain(std::iter::once(angles[0] + std::f64::consts::TAU - angles[angles.len() - 1]))
        .fold(0.0, f64::max);
    widest < most
}

/// The circle that points lie on seen from above, fitted by least squares:
/// its centre and radius. None where they lie on no circle.
fn circle_of(points: &[P3]) -> Option<(Point, f64)> {
    let n = points.len() as f64;
    if points.len() < 3 {
        return None;
    }
    let (mx, my) = points.iter().fold((0.0, 0.0), |(x, y), p| (x + p[0] / n, y + p[1] / n));
    let (mut suu, mut svv, mut suv, mut suuu, mut svvv, mut suvv, mut svuu) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let (u, v) = (p[0] - mx, p[1] - my);
        suu += u * u;
        svv += v * v;
        suv += u * v;
        suuu += u * u * u;
        svvv += v * v * v;
        suvv += u * v * v;
        svuu += v * u * u;
    }
    let det = suu * svv - suv * suv;
    if det.is_nan() || det.abs() <= 1e-12 * (suu + svv).powi(2) {
        return None;
    }
    let (bu, bv) = (0.5 * (suuu + suvv), 0.5 * (svvv + svuu));
    let a = (bu * svv - bv * suv) / det;
    let b = (suu * bv - suv * bu) / det;
    let r = (a * a + b * b + (suu + svv) / n).sqrt();
    r.is_finite().then_some(([a + mx, b + my], r))
}

/// Whether a cylinder at an angle has air inside it and the part round it,
/// at any of five places along its triangles.
fn hollow_across(solid: &Solid, d: P3, at: P3, radius: f64, triangles: &[Triangle]) -> bool {
    let along = |p: &P3| dot([p[0] - at[0], p[1] - at[1], p[2] - at[2]], d);
    let (lo, hi) = triangles
        .iter()
        .flatten()
        .map(along)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| (lo.min(t), hi.max(t)));
    if hi <= lo || radius <= 0.0 {
        return false;
    }
    // Two directions square to the axis.
    let any = if d[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let u = unit(cross(d, any));
    let w = cross(d, u);
    let near = (radius * 0.25).min(0.2);
    let share = |rho: f64, t: f64| {
        let mid = [at[0] + d[0] * t, at[1] + d[1] * t, at[2] + d[2] * t];
        let n = 8;
        (0..n)
            .filter(|k| {
                let a = *k as f64 / n as f64 * std::f64::consts::TAU;
                let (c, s) = (a.cos() * rho, a.sin() * rho);
                solid.holds([
                    mid[0] + u[0] * c + w[0] * s,
                    mid[1] + u[1] * c + w[1] * s,
                    mid[2] + u[2] * c + w[2] * s,
                ])
            })
            .count() as f64
            / n as f64
    };
    let (hollow, boss) = sides(share, radius, near, lo, hi);
    hollow && !boss
}

/// A length as it is said: to a hundredth, without zeros that say nothing.
pub(crate) fn millimetres(value: f64) -> String {
    let text = format!("{:.2}", (value * 100.0).round() / 100.0 + 0.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub(crate) fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn norm(v: P3) -> f64 {
    dot(v, v).sqrt()
}

pub(crate) fn unit(v: P3) -> P3 {
    let n = norm(v);
    if n > 0.0 {
        [v[0] / n, v[1] / n, v[2] / n]
    } else {
        [0.0, 0.0, 1.0]
    }
}

pub(crate) fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The part's solid, for asking whether a point lies in it: by how many of
/// its triangles lie above the point, which is odd inside a closed surface
/// however its triangles are wound. Its triangles are sorted once into the
/// squares of a grid seen from above, so that a point is held against the
/// triangles over its square alone; an upright triangle is over no point.
pub(crate) struct Solid<'a> {
    triangles: &'a [Triangle],
    origin: [f64; 2],
    cell: f64,
    columns: usize,
    rows: usize,
    /// Where each square's triangles begin in `items`, square by square.
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl<'a> Solid<'a> {
    pub(crate) fn new(triangles: &'a [Triangle]) -> Solid<'a> {
        let flat = |t: &Triangle| {
            let (a, b, c) = (t[0], t[1], t[2]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() >= 1e-18
        };
        let kept: Vec<u32> = (0..triangles.len() as u32).filter(|&i| flat(&triangles[i as usize])).collect();
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for &i in &kept {
            for p in &triangles[i as usize] {
                low = [low[0].min(p[0]), low[1].min(p[1])];
                high = [high[0].max(p[0]), high[1].max(p[1])];
            }
        }
        if kept.is_empty() {
            return Solid {
                triangles,
                origin: [0.0; 2],
                cell: 1.0,
                columns: 0,
                rows: 0,
                starts: vec![0],
                items: Vec::new(),
            };
        }
        // About as many squares as triangles, and not too many.
        let (w, h) = ((high[0] - low[0]).max(1e-6), (high[1] - low[1]).max(1e-6));
        let squares = (kept.len() as f64).clamp(1.0, 4_000_000.0);
        let cell = (w * h / squares).sqrt().max(w / 2048.0).max(h / 2048.0);
        let columns = ((w / cell).ceil() as usize).max(1);
        let rows = ((h / cell).ceil() as usize).max(1);
        let column = |x: f64| (((x - low[0]) / cell).floor().max(0.0) as usize).min(columns - 1);
        let row = |y: f64| (((y - low[1]) / cell).floor().max(0.0) as usize).min(rows - 1);
        // Each triangle in every square it covers: row by row, from where
        // it begins to where it ends across that row.
        let mut pairs: Vec<(u32, u32)> = Vec::with_capacity(kept.len() * 4);
        for &i in &kept {
            let t = &triangles[i as usize];
            let (y0, y1) = t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
            for j in row(y0)..=row(y1) {
                let (lo, hi) = (low[1] + j as f64 * cell, low[1] + (j + 1) as f64 * cell);
                let (lo, hi) = (lo.max(y0), hi.min(y1));
                let mut xs = (f64::INFINITY, f64::NEG_INFINITY);
                let mut take = |x: f64| xs = (xs.0.min(x), xs.1.max(x));
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    if a[1] >= lo && a[1] <= hi {
                        take(a[0]);
                    }
                    if a[1] != b[1] {
                        for y in [lo, hi] {
                            let s = (y - a[1]) / (b[1] - a[1]);
                            if (0.0..=1.0).contains(&s) {
                                take(a[0] + s * (b[0] - a[0]));
                            }
                        }
                    }
                }
                if xs.0 > xs.1 {
                    continue;
                }
                let slack = cell * 1e-6;
                for k in column(xs.0 - slack)..=column(xs.1 + slack) {
                    pairs.push(((j * columns + k) as u32, i));
                }
            }
        }
        pairs.sort_unstable();
        let mut starts = vec![0u32; rows * columns + 1];
        for &(square, _) in &pairs {
            starts[square as usize + 1] += 1;
        }
        for k in 0..rows * columns {
            starts[k + 1] += starts[k];
        }
        Solid {
            triangles,
            origin: low,
            cell,
            columns,
            rows,
            starts,
            items: pairs.into_iter().map(|(_, i)| i).collect(),
        }
    }

    /// The heights at which the triangles over a point cross the upright
    /// through it, each given to `on`.
    fn crossings(&self, p: P3, mut on: impl FnMut(f64) -> bool) {
        // A hair off any edge or corner a ray could run along.
        let (x, y) = (p[0] + 1.234_567e-6, p[1] + 2.345_678e-6);
        if self.columns == 0 {
            return;
        }
        let (fx, fy) = ((x - self.origin[0]) / self.cell, (y - self.origin[1]) / self.cell);
        if !(fx >= 0.0 && fy >= 0.0 && fx <= self.columns as f64 && fy <= self.rows as f64) {
            return;
        }
        let square = (fy as usize).min(self.rows - 1) * self.columns + (fx as usize).min(self.columns - 1);
        let (from, to) = (self.starts[square] as usize, self.starts[square + 1] as usize);
        for &i in &self.items[from..to] {
            let t = &self.triangles[i as usize];
            let (a, bb, c) = (t[0], t[1], t[2]);
            let d = (bb[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (bb[1] - a[1]);
            let u = ((bb[0] - x) * (c[1] - y) - (c[0] - x) * (bb[1] - y)) / d;
            let v = ((c[0] - x) * (a[1] - y) - (a[0] - x) * (c[1] - y)) / d;
            let w = 1.0 - u - v;
            if u < 0.0 || v < 0.0 || w < 0.0 {
                continue;
            }
            if !on(u * a[2] + v * bb[2] + w * c[2]) {
                return;
            }
        }
    }

    /// Whether `p` lies inside the part.
    pub(crate) fn holds(&self, p: P3) -> bool {
        let mut above = 0;
        self.crossings(p, |z| {
            if z > p[2] {
                above += 1;
            }
            true
        });
        above % 2 == 1
    }

    /// The highest of the part over a point seen from above. None off it.
    #[cfg(test)]
    pub(crate) fn top_at(&self, x: f64, y: f64) -> Option<f64> {
        let mut top: Option<f64> = None;
        self.crossings([x, y, 0.0], |z| {
            top = Some(top.map_or(z, |t: f64| t.max(z)));
            true
        });
        top
    }

    /// Whether nothing of the part lies over `p`.
    pub(crate) fn clear_above(&self, p: P3) -> bool {
        let mut clear = true;
        self.crossings(p, |z| {
            clear = z <= p[2];
            clear
        });
        clear
    }

    /// Whether nothing of the part lies under `p`.
    fn clear_below(&self, p: P3) -> bool {
        let mut clear = true;
        self.crossings(p, |z| {
            clear = z >= p[2];
            clear
        });
        clear
    }

    /// The share of eight points round `centre`, `rho` from it at height
    /// `z`, that lie inside the part.
    fn share(&self, centre: Point, rho: f64, z: f64) -> f64 {
        let n = 8;
        (0..n)
            .filter(|k| {
                let a = (*k as f64 + 0.37) / n as f64 * std::f64::consts::TAU;
                self.holds([centre[0] + rho * a.cos(), centre[1] + rho * a.sin(), z])
            })
            .count() as f64
            / n as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Up;
    use crate::features::{features, features_with, Found};
    use crate::geom::fixtures::circle;
    use crate::model::fixtures::{band, cap, cap_down, counterbore, inside_out};
    use crate::project::{FeatureKind, HoleEnd};


    fn placing(turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        PlacedModel {
            id: 7,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up: Up::PlusZ,
            tilt: None,
            scale: 1.0,
            turn,
            at,
            lift,
            size: [40.0, 40.0, 10.0],
        }
    }

    /// A face of `count` triangles, of the kind and numbers given; its
    /// place among the triangles is given by [`run`].
    fn face(kind: FaceKind, count: usize) -> PartFace {
        PartFace {
            kind,
            first: 0,
            count,
            reversed: false,
            normal: None,
            axis: None,
            at: None,
            radius: None,
            semi_angle: None,
            minor: None,
            sweep: None,
            area: None,
            meets: Vec::new(),
        }
    }

    fn plane(count: usize, up: bool) -> PartFace {
        PartFace {
            normal: Some([0.0, 0.0, if up { 1.0 } else { -1.0 }]),
            ..face(FaceKind::Plane, count)
        }
    }

    /// A plane facing along `normal`.
    fn facing(count: usize, normal: [f64; 3]) -> PartFace {
        PartFace {
            normal: Some(normal),
            ..face(FaceKind::Plane, count)
        }
    }

    fn cylinder(count: usize, at: [f64; 3], radius: f64) -> PartFace {
        PartFace {
            axis: Some([0.0, 0.0, 1.0]),
            at: Some(at),
            radius: Some(radius),
            ..face(FaceKind::Cylinder, count)
        }
    }

    /// A cylinder that is a hole's wall, looking in to its axis: reversed,
    /// as the reader writes it.
    fn hole_wall(count: usize, at: [f64; 3], radius: f64) -> PartFace {
        PartFace {
            reversed: true,
            ..cylinder(count, at, radius)
        }
    }

    /// The faces given each its run of triangles, one after another.
    fn run(faces: Vec<PartFace>) -> Vec<PartFace> {
        let mut first = 0;
        faces
            .into_iter()
            .map(|f| {
                let f = PartFace { first, ..f };
                first += f.count;
                f
            })
            .collect()
    }

    /// `counterbore(true)`'s faces: the plate's wall, its top, the
    /// counterbore's wall and floor, the hole's wall and the plate's
    /// bottom, each ring of 64 points.
    fn counterbore_faces() -> Vec<PartFace> {
        run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 7.0], 6.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 0.0], 3.0),
            plane(128, false),
        ])
    }

    /// A round plate 10 high with a hole 6 mm wide from its top down to 4,
    /// ending there in a point of `angle` degrees.
    fn pointed(angle: f64) -> (Vec<Triangle>, Vec<PartFace>) {
        let (plate, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 3.0, 64));
        let tip = 4.0 - 3.0 / (angle / 2.0).to_radians().tan();
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &narrow, 10.0));
        part.extend(band(&narrow, 10.0, &narrow, 4.0));
        for i in 0..64 {
            let (a, b) = (narrow[i], narrow[(i + 1) % 64]);
            part.push([[a[0], a[1], 4.0], [b[0], b[1], 4.0], [0.0, 0.0, tip]]);
        }
        part.extend(cap_down(&plate, 0.0));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 4.0], 3.0),
            PartFace {
                axis: Some([0.0, 0.0, 1.0]),
                at: Some([0.0, 0.0, 4.0]),
                radius: Some(3.0),
                semi_angle: Some((angle / 2.0).to_radians()),
                reversed: true,
                ..face(FaceKind::Cone, 64)
            },
            plane(62, false),
        ]);
        (part, faces)
    }

    /// What is found with faces, and of its notes those of holes and faces:
    /// what edges and what cannot be seen from above say is
    /// [`crate::edges`]'s to test.
    fn with(part: &[Triangle], faces: &[PartFace], placed: &PlacedModel) -> crate::features::Features {
        let mut found = features_with(part, Some(faces), placed).unwrap();
        found.notes.retain(|n| {
            !(n.starts_with("Not reached from above:") || n.starts_with("Sloped or curved:") || n.starts_with("A bevel or rounding along part"))
        });
        found
    }

    fn of_kind(found: &[Found], kind: FeatureKind, floor: f64) -> Vec<&Found> {
        found
            .iter()
            .filter(|f| f.feature.kind == kind && (f.feature.floor - floor).abs() < 1e-6)
            .collect()
    }

    /// A counterbore over a hole right through: the counterbore's disc is
    /// a flat hole 12 wide, the hole through 6 wide, each from its own
    /// cylinder; the plate's round wall, the part round air, is no hole.
    /// The keys are those without faces. If this fails, the hole is said to
    /// be the counterbore's width and is drilled into the part round it, or
    /// the counterbore is left undrillable, or a part's shapes change their
    /// numbers when they are written anew with faces.
    #[test]
    fn a_counterbore_and_its_hole_are_told_apart_and_keep_their_keys() {
        let placed = placing(0.0, [0.0, 0.0], 0.0);
        let part = counterbore(true);
        let found = with(&part, &counterbore_faces(), &placed);
        assert_eq!(found.notes, Vec::<String>::new());
        let disc = of_kind(&found.shapes, FeatureKind::Area, 7.0);
        assert_eq!(disc[0].feature.hole.map(|h| (h.diameter, h.end)), Some((12.0, HoleEnd::Flat)));
        let hole = of_kind(&found.shapes, FeatureKind::Area, 0.0);
        assert_eq!(hole[0].feature.hole.map(|h| (h.diameter, h.end)), Some((6.0, HoleEnd::Through)));
        // Nothing else is a hole.
        assert_eq!(found.shapes.iter().filter(|f| f.feature.hole.is_some()).count(), 2);
        // The same shapes, with the same keys and in the same order, as
        // without faces, beside the edges faces add; the disc, a round hole,
        // is a shape of its own as well as an area the outline keeps.
        let every = crate::features::every_found(&part, Some(&counterbore_faces()), &placed);
        let without = crate::features::every_found(&part, None, &placed);
        let not_edges = |f: &[Found]| f.iter().filter(|s| s.feature.kind != FeatureKind::Edge).cloned().collect::<Vec<_>>();
        let keys = |f: &[Found]| f.iter().map(|s| s.feature.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(&not_edges(&every)), keys(&without));
        let regions = |f: &[Found]| f.iter().map(|s| s.region.clone()).collect::<Vec<_>>();
        assert_eq!(regions(&not_edges(&every)), regions(&without));
        let written = keys(&not_edges(&found.shapes));
        assert_eq!(written, ["outline@0.00,0.00,0.00", "area@0.00,0.00,7.00", "area@0.00,0.00,0.00/d6.00"]);
        assert!(!keys(&features(&part, &placed).unwrap()).contains(&written[1]));
        // Its sharp rims, plain edges: the plate's, the counterbore's and
        // the hole's at the counterbore's floor, each after the shape of
        // its own ring.
        assert_eq!(
            keys(&found.shapes),
            [
                "outline@0.00,0.00,0.00",
                "edge@0.00,0.00,10.00/plain-out",
                "area@0.00,0.00,7.00",
                "edge@0.00,0.00,10.00/plain-in",
                "area@0.00,0.00,0.00/d6.00",
                "edge@0.00,0.00,7.00/plain-in",
            ]
        );
        let outline = &found.shapes[0].feature;
        assert_eq!(outline.areas.iter().map(|a| a.floor).collect::<Vec<_>>(), [10.0, 7.0]);
    }

    /// A counterbore over a blind hole: both flat, each on its own area.
    /// If this fails, a drill is sent into a flat-bottomed hole as if into
    /// one right through, or the blind hole is not drillable.
    #[test]
    fn a_blind_hole_in_a_counterbore_is_flat_at_its_floor() {
        let placed = placing(0.0, [0.0, 0.0], 0.0);
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 7.0], 6.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 2.0], 3.0),
            plane(62, true),
            plane(62, false),
        ]);
        let found = with(&counterbore(false), &faces, &placed);
        let blind = of_kind(&found.shapes, FeatureKind::Area, 2.0);
        assert_eq!(blind[0].feature.hole.map(|h| (h.diameter, h.end)), Some((6.0, HoleEnd::Flat)));
        let disc = of_kind(&found.shapes, FeatureKind::Area, 7.0);
        assert_eq!(disc[0].feature.hole.map(|h| h.end), Some(HoleEnd::Flat));
    }

    /// A hole ending in a point is a shape of its own: kind `hole`, its
    /// floor where its cylinder ends, its tip the cone's lowest point, its
    /// angle twice the cone's half-angle, from the area it lies in; and the
    /// project takes it. If this fails, a pointed hole is drilled as a flat
    /// one, past its point or short of it, or written into a drawing the
    /// file refuses.
    #[test]
    fn a_hole_ending_in_a_point_is_a_shape_of_its_own() {
        let placed = placing(0.0, [10.0, 10.0], 0.0);
        let (part, faces) = pointed(118.0);
        let found = with(&part, &faces, &placed);
        let holes = of_kind(&found.shapes, FeatureKind::Hole, 4.0);
        assert_eq!(holes.len(), 1, "{:?}", found.shapes.iter().map(|f| &f.feature).collect::<Vec<_>>());
        let hole = holes[0];
        let shape = hole.feature.hole.unwrap();
        assert_eq!(shape.end, HoleEnd::Point);
        assert!((shape.diameter - 6.0).abs() < 1e-9);
        assert!((shape.angle.unwrap() - 118.0).abs() < 1e-6);
        assert!((shape.tip.unwrap() - (4.0 - 3.0 / 59f64.to_radians().tan())).abs() < 1e-6);
        assert_eq!(hole.feature.top, Some(10.0));
        // At the part's centre.
        assert!(hole
            .region
            .outer
            .iter()
            .all(|p| (crate::geom::distance(*p, [30.0, 30.0]) - 3.0).abs() < 0.01));
        // Written into a project, the file takes it.
        let mut project = crate::project::tests::sample_with_model_shapes();
        let design = project.design.as_mut().unwrap();
        design.models = vec![PlacedModel { id: 1, ..placed.clone() }];
        design.regions.retain(|r| r.feature.is_none());
        project.steps.retain(|s| s.from_model.is_none());
        for (i, f) in found.shapes.iter().enumerate() {
            design.regions.push(crate::project::DesignRegion {
                id: 100 + i as u32,
                color: None,
                layer: 1,
                outer: f.region.outer.clone(),
                holes: f.region.holes.clone(),
                open: false,
                feature: Some(crate::project::Feature { model: 1, ..f.feature.clone() }),
            });
        }
        project.validate().unwrap();
        // A cone whose numbers say another angle than its triangles is set
        // aside, and said to be: no drill is held to an angle the cone has
        // not, and the card says why the point is not given.
        let mut wrong = faces.clone();
        wrong[3].semi_angle = Some(20f64.to_radians());
        let found = with(&part, &wrong, &placed);
        assert!(of_kind(&found.shapes, FeatureKind::Hole, 4.0).is_empty());
        assert_eq!(
            found.notes,
            [
                SET_ASIDE,
                "A round hole 6 mm wide at (30, 30) opens at its bottom into what lies under it: its bottom is not given."
            ]
        );
        // Without its angle, the angle is its triangles'.
        let mut bare = faces.clone();
        bare[3].semi_angle = None;
        let found = with(&part, &bare, &placed);
        let hole = of_kind(&found.shapes, FeatureKind::Hole, 4.0)[0].feature.hole.unwrap();
        assert!((hole.angle.unwrap() - 118.0).abs() < 1e-6);
        assert_eq!(found.notes, Vec::<String>::new());
    }

    /// A hole that opens downward, reached from below only, is named and
    /// is no shape. If this fails, a hole is drilled from above into a
    /// part that has none there.
    #[test]
    fn a_hole_that_opens_downward_is_named_and_not_given() {
        let (plate, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 3.0, 64));
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(cap(&plate, 10.0));
        part.extend(band(&narrow, 6.0, &narrow, 0.0));
        part.extend(cap_down(&narrow, 6.0));
        part.extend(inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(62, true),
            hole_wall(128, [0.0, 0.0, 0.0], 3.0),
            plane(62, false),
            plane(128, false),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert_eq!(
            found.notes,
            ["A round hole 6 mm wide at (20, 20) opens downward, under the part: it is not reached from above."]
        );
        assert!(found.shapes.iter().all(|f| f.feature.hole.is_none()));
    }

    /// A hole's wall in two halves, or four quarters, with their sweeps or
    /// without: one hole. If this fails, a hole whose file splits its wall
    /// is taken for no hole.
    #[test]
    fn a_hole_whose_wall_comes_in_pieces_is_one_hole() {
        let placed = placing(0.0, [0.0, 0.0], 0.0);
        for pieces in [2usize, 4] {
            for swept in [true, false] {
                let mut faces = counterbore_faces();
                let wall = faces.remove(4);
                let parts: Vec<PartFace> = (0..pieces)
                    .map(|k| PartFace {
                        first: wall.first + k * 128 / pieces,
                        count: 128 / pieces,
                        sweep: swept.then_some(std::f64::consts::TAU / pieces as f64),
                        ..wall.clone()
                    })
                    .collect();
                for (k, p) in parts.into_iter().enumerate() {
                    faces.insert(4 + k, p);
                }
                let found = with(&counterbore(true), &faces, &placed);
                let hole = of_kind(&found.shapes, FeatureKind::Area, 0.0);
                assert_eq!(hole[0].feature.hole.map(|h| h.diameter), Some(6.0), "{pieces} {swept}");
            }
        }
        // Half of a wall alone is no hole: a round corner, a slot's end.
        let mut faces = counterbore_faces();
        faces[4].sweep = Some(std::f64::consts::PI);
        let found = with(&counterbore(true), &faces, &placed);
        let hole = of_kind(&found.shapes, FeatureKind::Area, 0.0);
        // The triangles still say it is round, as without faces, with the
        // triangles' diameter.
        assert!(hole[0].feature.hole.is_some_and(|h| (h.diameter - 6.0).abs() < 0.01));
    }

    /// A pin standing on a plate: a round wall with the part inside it and
    /// air round it is no hole. If this fails, a drill is sent down into a
    /// pin.
    #[test]
    fn a_pin_is_no_hole() {
        let (plate, pin) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 3.0, 64));
        let mut part = band(&plate, 5.0, &plate, 0.0);
        part.extend(band(&plate, 5.0, &pin, 5.0));
        part.extend(band(&pin, 10.0, &pin, 5.0));
        part.extend(cap(&pin, 10.0));
        part.extend(cap_down(&plate, 0.0));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            cylinder(128, [0.0, 0.0, 5.0], 3.0),
            plane(62, true),
            plane(62, false),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert!(found.shapes.iter().all(|f| f.feature.hole.is_none()));
        assert!(found.shapes.iter().all(|f| f.feature.kind != FeatureKind::Hole));
        assert_eq!(found.notes, Vec::<String>::new());
    }

    /// A hole that opens at its bottom into a wider space under a shelf:
    /// its bottom is not a floor of its own, and nothing is given of it; the
    /// space under the shelf is closed to above. If this fails, a flat hole
    /// is said to have a floor at the shelf's underside, and an end mill is
    /// plunged to a floor that is not there.
    #[test]
    fn a_hole_into_a_space_under_a_shelf_has_no_floor_of_its_own() {
        let (plate, narrow, wide) = (
            circle(0.0, 0.0, 20.0, 64),
            circle(0.0, 0.0, 3.0, 64),
            circle(0.0, 0.0, 8.0, 64),
        );
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &narrow, 10.0));
        part.extend(band(&narrow, 10.0, &narrow, 6.0));
        part.extend(inside_out(&band(&wide, 6.0, &narrow, 6.0)));
        part.extend(band(&wide, 6.0, &wide, 2.0));
        part.extend(cap(&wide, 2.0));
        part.extend(cap_down(&plate, 0.0));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 6.0], 3.0),
            plane(128, false),
            hole_wall(128, [0.0, 0.0, 2.0], 8.0),
            plane(62, true),
            plane(62, false),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert!(found.shapes.iter().all(|f| f.feature.hole.is_none()), "{:?}", found.shapes);
        assert_eq!(
            found.notes,
            [
                "A round hole 16 mm wide at (20, 20) is covered above in part: it is not reached from above.",
                "A round hole 6 mm wide at (20, 20) opens at its bottom into what lies under it: its bottom is not given.",
            ]
        );
    }

    /// A hole at an angle to upright, a cross hole through a block, is
    /// named and is no shape. If this fails, a drill is sent down where the
    /// hole runs sideways.
    #[test]
    fn a_hole_at_an_angle_is_named_and_not_given() {
        let n = 64;
        let around = |k: usize| k as f64 / n as f64 * std::f64::consts::TAU;
        let hole = |x: f64| -> Vec<P3> {
            (0..n).map(|k| [x, 10.0 + 3.0 * around(k).cos(), 10.0 + 3.0 * around(k).sin()]).collect()
        };
        let square = |x: f64| -> Vec<P3> {
            (0..n)
                .map(|k| {
                    let (c, s) = (around(k).cos(), around(k).sin());
                    let m = c.abs().max(s.abs());
                    [x, 10.0 + 10.0 * c / m, 10.0 + 10.0 * s / m]
                })
                .collect()
        };
        let strip = |a: &[P3], b: &[P3]| -> Vec<Triangle> {
            (0..n)
                .flat_map(|i| {
                    let j = (i + 1) % n;
                    [[a[i], a[j], b[j]], [a[i], b[j], b[i]]]
                })
                .collect()
        };
        let quad = |a: P3, b: P3, c: P3, d: P3| vec![[a, b, c], [a, c, d]];
        let mut part = strip(&square(0.0), &hole(0.0));
        part.extend(strip(&hole(20.0), &square(20.0)));
        part.extend(strip(&hole(0.0), &hole(20.0)));
        let (o, x, y, z) = (0.0, 20.0, 20.0, 20.0);
        part.extend(quad([o, o, o], [x, o, o], [x, y, o], [o, y, o]));
        part.extend(quad([o, o, z], [o, y, z], [x, y, z], [x, o, z]));
        part.extend(quad([o, o, o], [o, o, z], [x, o, z], [x, o, o]));
        part.extend(quad([o, y, o], [x, y, o], [x, y, z], [o, y, z]));
        let faces = run(vec![
            facing(128, [1.0, 0.0, 0.0]),
            facing(128, [1.0, 0.0, 0.0]),
            PartFace {
                axis: Some([1.0, 0.0, 0.0]),
                at: Some([0.0, 10.0, 10.0]),
                radius: Some(3.0),
                reversed: true,
                ..face(FaceKind::Cylinder, 128)
            },
            plane(2, false),
            plane(2, true),
            facing(2, [0.0, 1.0, 0.0]),
            facing(2, [0.0, 1.0, 0.0]),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes.len(), 1, "{:?}", found.notes);
        assert!(found.notes[0].starts_with("A hole 6 mm wide at 90° to upright"), "{:?}", found.notes);
        assert!(found.shapes.iter().all(|f| f.feature.hole.is_none()));
    }

    /// Two bodies, each a counterbored plate: each body's holes, each at
    /// its own centre. If this fails, a body's hole is put on the other's.
    #[test]
    fn the_holes_of_two_bodies_are_each_their_own() {
        let mut part = counterbore(true);
        let other = crate::model::fixtures::moved(&counterbore(true), [50.0, 0.0, 0.0]);
        part.extend(other);
        let mut faces = counterbore_faces();
        faces.extend(counterbore_faces().into_iter().map(|f| PartFace {
            first: f.first + 768,
            at: f.at.map(|a| [a[0] + 50.0, a[1], a[2]]),
            ..f
        }));
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        let through = of_kind(&found.shapes, FeatureKind::Area, 0.0);
        assert_eq!(through.len(), 2);
        assert!(through.iter().all(|f| f.feature.hole.is_some_and(|h| h.diameter == 6.0)));
        assert_eq!(found.notes, Vec::<String>::new());
    }

    /// A part lifted off the stock's bottom: its hole right through goes to
    /// the part's bottom, and is through. If this fails, a hole through a
    /// lifted part is taken for a blind one at the stock's bottom.
    #[test]
    fn a_hole_through_a_lifted_part_is_through() {
        let found = with(&counterbore(true), &counterbore_faces(), &placing(0.0, [5.0, 5.0], 3.0));
        let hole = of_kind(&found.shapes, FeatureKind::Area, 3.0);
        assert_eq!(hole[0].feature.hole.map(|h| h.end), Some(HoleEnd::Through));
    }

    /// Faces that do not fit the triangles, of a run out of range, of runs
    /// that miss a triangle or a number that is none, are left aside and
    /// said to be: the shapes are those of the triangles. If this fails, a
    /// stale or damaged reading panics, or puts holes where there are none.
    #[test]
    fn faces_that_do_not_fit_are_left_aside_and_said_to_be() {
        let placed = placing(0.0, [0.0, 0.0], 0.0);
        let part = counterbore(true);
        let without = features(&part, &placed).unwrap();
        let said = "The part's faces do not fit its triangles, so its holes are told from its triangles alone.";
        let mut beyond = counterbore_faces();
        beyond[5].count = 500;
        let mut short = counterbore_faces();
        short.pop();
        let mut nan = counterbore_faces();
        nan[4].radius = Some(f64::NAN);
        let mut overlap = counterbore_faces();
        overlap[1].first = 100;
        let mut meets = counterbore_faces();
        meets[0].meets = vec![99];
        for faces in [beyond, short, nan, overlap, meets] {
            let found = with(&part, &faces, &placed);
            assert_eq!(found.shapes, without);
            assert_eq!(found.notes, [said]);
        }
        // A triangle that is no number leaves the faces' runs where they
        // were not.
        let mut broken = part.clone();
        broken[3][0][0] = f64::NAN;
        let found = with(&broken, &counterbore_faces(), &placed);
        assert_eq!(found.notes, [said]);
        // The JSON as the reader writes it, and text that is none.
        let json = r#"[{"kind": "cylinder", "first": 0, "count": 2, "axis": [0, 0, 1], "at": [0, 0, 0], "radius": 3, "sweep": 6.283, "reversed": true, "area": 12.5, "meets": [1]},
                       {"kind": "bspline", "first": 2, "count": 1}]"#;
        let faces = parse_faces(json).unwrap().unwrap();
        assert_eq!(faces[0].kind, FaceKind::Cylinder);
        assert_eq!(faces[1].kind, FaceKind::Other);
        assert!(fit(&faces, 3));
        assert_eq!(parse_faces("").unwrap(), None);
        assert_eq!(parse_faces("null").unwrap(), None);
        // No faces, as the page hands a part read from a mesh: none, and
        // nothing said.
        assert_eq!(parse_faces(" [] ").unwrap(), None);
        let found = with(&part, &[], &placed);
        assert_eq!(found.shapes, without);
        assert_eq!(found.notes, Vec::<String>::new());
        assert!(parse_faces("{").is_err());
        assert!(parse_faces(r#"[{"kind": "plane", "first": -1, "count": 2}]"#).is_err());
    }

    /// The key of a hole ending in a point is the same wherever the part is
    /// moved, however turned and lifted; and the faces are placed as the
    /// triangles are. If this fails, a part's pointed hole is a new shape
    /// after every move, and its steps lose it.
    #[test]
    fn a_pointed_holes_key_does_not_change_with_a_move_a_turn_or_a_lift() {
        let (part, faces) = pointed(118.0);
        let key = |placed: &PlacedModel| {
            let found = with(&part, &faces, placed);
            of_kind(&found.shapes, FeatureKind::Hole, 4.0 + placed.lift)[0].feature.key.clone()
        };
        let first = key(&placing(0.0, [0.0, 0.0], 0.0));
        assert!(first.starts_with("hole@0.00,0.00,4.00/d6.00"), "{first}");
        for placed in [placing(37.0, [12.0, 3.0], 0.0), placing(90.0, [0.0, 0.0], 2.5)] {
            assert_eq!(key(&placed), first);
        }
        // Points placed as the triangles are, whichever side is up.
        for up in [Up::PlusZ, Up::MinusZ, Up::PlusY, Up::MinusY, Up::PlusX, Up::MinusX] {
            let placed = PlacedModel {
                up,
                ..placing(37.0, [12.0, 3.0], 1.5)
            };
            let placing = Placing::of(&placed, &part).unwrap();
            let laid = placed.place(&part);
            for (t, l) in part.iter().zip(&laid) {
                for k in 0..3 {
                    let p = placing.point(t[k]);
                    assert!((0..3).all(|i| (p[i] - l[k][i]).abs() < 1e-9), "{up:?}");
                }
            }
        }
        let placed = placing(37.0, [12.0, 3.0], 1.5);
        let placing = Placing::of(&placed, &part).unwrap();
        let d = placing.direction([1.0, 0.0, 0.0]);
        assert!((d[0] - 37f64.to_radians().cos()).abs() < 1e-12 && d[2] == 0.0);
    }

    /// A pointed hole found from faces, written into a project and drilled
    /// by a tied drilling with a drill of its angle: to its point. If this
    /// fails, what the faces give is not what the drilling takes.
    #[test]
    fn a_pointed_hole_from_faces_is_drilled_to_its_point() {
        use crate::build::{build, Part};
        let (part, faces) = pointed(118.0);
        let placed = PlacedModel {
            id: 1,
            ..placing(0.0, [10.0, 10.0], 0.0)
        };
        let found = with(&part, &faces, &placed);
        let mut project = crate::project::tests::sample_with_model_shapes();
        project.base.thickness = 12.0;
        let design = project.design.as_mut().unwrap();
        design.models = vec![placed];
        design.regions.retain(|r| r.feature.is_none());
        let mut ids = Vec::new();
        for (i, f) in found.shapes.iter().enumerate() {
            let id = 100 + i as u32;
            if f.feature.kind == FeatureKind::Hole {
                ids.push(id);
            }
            design.regions.push(crate::project::DesignRegion {
                id,
                color: None,
                layer: 1,
                outer: f.region.outer.clone(),
                holes: f.region.holes.clone(),
                open: false,
                feature: Some(crate::project::Feature { model: 1, ..f.feature.clone() }),
            });
        }
        let mut step = project.steps.iter().find(|s| s.id == "m-drill").unwrap().clone();
        step.region_ids = ids;
        let mut drill = crate::tools::fixtures::end_mill();
        drill.id = "t-drill6".into();
        drill.kind = crate::tools::ToolKind::Drill;
        drill.diameter = 6.0;
        drill.tip_angle = Some(118.0);
        project.tools.push(drill);
        if let crate::project::Task::Drill { tool_id, .. } = &mut step.task {
            *tool_id = Some("t-drill6".into());
        }
        project.steps = vec![step];
        let built = build(&project, "m-drill", Part::Pocket).unwrap();
        let tip = 4.0 - 3.0 / 59f64.to_radians().tan();
        let deepest = built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .map(|s| s.to[2])
            .fold(0.0, f64::min);
        assert!((deepest + (12.0 - tip)).abs() < 1e-3, "{deepest}");
    }

    /// A pin whose faces say its wall is a hole's, and a hole whose faces
    /// say its wall is a pin's: the triangles are believed, and what the
    /// faces said is named. If this fails, a reader that one day writes
    /// `reversed` the other way round sends a drill into a pin, or leaves a
    /// hole undrilled without a word.
    #[test]
    fn what_the_faces_say_of_a_wall_is_held_against_the_triangles() {
        let (plate, pin) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 3.0, 64));
        let mut part = band(&plate, 5.0, &plate, 0.0);
        part.extend(band(&plate, 5.0, &pin, 5.0));
        part.extend(band(&pin, 10.0, &pin, 5.0));
        part.extend(cap(&pin, 10.0));
        part.extend(cap_down(&plate, 0.0));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 5.0], 3.0),
            plane(62, true),
            plane(62, false),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert!(found
            .shapes
            .iter()
            .all(|f| f.feature.hole.is_none() && f.feature.kind != FeatureKind::Hole));
        assert_eq!(
            found.notes,
            ["The part's faces say the round wall 6 mm wide at (20, 20) is a hole's, its triangles that it is a pin's: the triangles are believed."]
        );
        // A hole's wall written as a pin's: still the hole, and said.
        let mut faces = counterbore_faces();
        faces[4].reversed = false;
        let found = with(&counterbore(true), &faces, &placing(0.0, [0.0, 0.0], 0.0));
        let hole = of_kind(&found.shapes, FeatureKind::Area, 0.0);
        assert_eq!(hole[0].feature.hole.map(|h| (h.diameter, h.end)), Some((6.0, HoleEnd::Through)));
        assert_eq!(
            found.notes,
            ["The part's faces say the round wall 6 mm wide at (20, 20) is a pin's, its triangles that it is a hole's: the triangles are believed."]
        );
    }

    /// A part as the reader gives it: its triangles, a flat list of numbers,
    /// and its faces. Of one `body`, its triangles alone and its faces
    /// counted from its first triangle and from its first face, as the page
    /// hands one body on.
    fn real(json: &str, body: Option<usize>) -> (Vec<Triangle>, Vec<PartFace>) {
        let file: serde_json::Value = serde_json::from_str(json).unwrap();
        let numbers: Vec<f64> = file["triangles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32 as f64)
            .collect();
        let triangles: Vec<Triangle> = numbers
            .as_chunks::<9>()
            .0
            .iter()
            .map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]])
            .collect();
        let faces = parse_faces(&file["faces"].to_string()).unwrap().unwrap();
        let Some(body) = body else {
            return (triangles, faces);
        };
        let starts: Vec<usize> = file["starts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        let (from, to) = (starts[body], starts.get(body + 1).copied().unwrap_or(triangles.len()));
        let first_face = faces.iter().position(|f| f.first >= from).unwrap();
        let faces = faces
            .iter()
            .filter(|f| f.first >= from && f.first < to)
            .map(|f| PartFace {
                first: f.first - from,
                meets: f.meets.iter().map(|m| m - first_face).collect(),
                ..f.clone()
            })
            .collect();
        (triangles[from..to].to_vec(), faces)
    }

    fn real_placing(size: [f64; 3], turn: f64, lift: f64) -> PlacedModel {
        PlacedModel {
            size,
            ..placing(turn, [0.0, 0.0], lift)
        }
    }

    /// The shapes of `found` that are holes `diameter` wide.
    fn hole_of(found: &[Found], diameter: f64) -> Vec<&Found> {
        found
            .iter()
            .filter(|f| f.feature.hole.is_some_and(|h| (h.diameter - diameter).abs() < 1e-6))
            .collect()
    }

    /// A box with a hole 4 wide ending in a point of 118 degrees, as the
    /// reader reads it from a STEP file: a shape of kind `hole` to its
    /// point, which a move, a turn and a lift carry and do not rename. If
    /// this fails, the first real drilled hole is drilled flat, or past its
    /// point.
    #[test]
    fn a_real_drilled_hole_ends_in_its_point() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/point-118.json"), None);
        let found = with(&part, &faces, &real_placing([60.0, 40.0, 10.0], 0.0, 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let holes = hole_of(&found.shapes, 4.0);
        assert_eq!(holes.len(), 1, "{:?}", found.shapes.iter().map(|f| &f.feature).collect::<Vec<_>>());
        let (hole, shape) = (holes[0], holes[0].feature.hole.unwrap());
        assert_eq!(hole.feature.kind, FeatureKind::Hole);
        assert_eq!(shape.end, HoleEnd::Point);
        assert!((shape.angle.unwrap() - 118.0).abs() < 0.01, "{shape:?}");
        assert!((shape.tip.unwrap() - 3.798).abs() < 0.01, "{shape:?}");
        assert!((hole.feature.floor - 5.0).abs() < 1e-3);
        // From the box's top, the area it lies in.
        assert_eq!(hole.feature.top, Some(10.0));
        let key = hole.feature.key.clone();
        let moved = with(&part, &faces, &real_placing([60.0, 40.0, 10.0], 30.0, 2.0));
        let shape = hole_of(&moved.shapes, 4.0)[0];
        assert_eq!(shape.feature.key, key);
        assert!((shape.feature.hole.unwrap().tip.unwrap() - 5.798).abs() < 0.01);
    }

    /// A real counterbore 10 wide over a hole 5 wide right through: flat,
    /// and through, each its own. If this fails, a real counterbore's hole
    /// is drilled at the counterbore's width.
    #[test]
    fn a_real_counterbore_and_its_hole() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/counterbore.json"), None);
        let found = with(&part, &faces, &real_placing([60.0, 40.0, 10.0], 0.0, 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let wide = hole_of(&found.shapes, 10.0);
        let narrow = hole_of(&found.shapes, 5.0);
        assert_eq!((wide.len(), narrow.len()), (1, 1));
        assert_eq!(wide[0].feature.hole.unwrap().end, HoleEnd::Flat);
        assert!((wide[0].feature.floor - 7.0).abs() < 1e-3);
        assert_eq!(narrow[0].feature.hole.unwrap().end, HoleEnd::Through);
        assert_eq!(found.shapes.iter().filter(|f| f.feature.hole.is_some()).count(), 2);
    }

    /// A real hole right through beside a real boss: the hole through, the
    /// boss nothing; and the keys those of the triangles alone. If this
    /// fails, a drill is sent into a real boss.
    #[test]
    fn a_real_hole_beside_a_real_boss() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/through-hole.json"), None);
        let placed = real_placing([60.0, 40.0, 15.0], 0.0, 0.0);
        let found = with(&part, &faces, &placed);
        assert_eq!(found.notes, Vec::<String>::new());
        let holes: Vec<_> = found.shapes.iter().filter(|f| f.feature.hole.is_some()).collect();
        assert_eq!(holes.len(), 1);
        let shape = holes[0].feature.hole.unwrap();
        assert_eq!((shape.diameter, shape.end), (6.0, HoleEnd::Through));
        let without = features(&part, &placed).unwrap();
        let keys = |f: &[Found]| f.iter().filter(|s| s.feature.kind != FeatureKind::Edge).map(|s| s.feature.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(&found.shapes), keys(&without));
    }

    /// A real hole whose wall the file gives in three pieces, a half and two
    /// quarters: one hole. If this fails, a real split wall is no hole.
    #[test]
    fn a_real_wall_in_pieces_is_one_hole() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/two-halves.json"), None);
        let found = with(&part, &faces, &real_placing([60.0, 40.0, 10.0], 0.0, 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let holes = hole_of(&found.shapes, 6.0);
        assert_eq!(holes.len(), 1);
        assert_eq!(holes[0].feature.hole.unwrap().end, HoleEnd::Through);
    }

    /// A real file of two bodies: each body as the page hands it on, its
    /// faces counted from its own first triangle and first face, and the
    /// two together. If this fails, a body's holes are lost, or put on the
    /// other body.
    #[test]
    fn the_real_holes_of_two_bodies() {
        let json = include_str!("../tests/fixtures/faces/two-bodies-small.json");
        let size = [90.0, 40.0, 10.0];
        let (first, faces) = real(json, Some(0));
        let found = with(&first, &faces, &real_placing(size, 0.0, 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        assert_eq!(hole_of(&found.shapes, 6.0)[0].feature.hole.unwrap().end, HoleEnd::Through);
        assert!(hole_of(&found.shapes, 4.0).is_empty());
        let (second, faces) = real(json, Some(1));
        let found = with(&second, &faces, &real_placing(size, 0.0, 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let blind = hole_of(&found.shapes, 4.0);
        assert_eq!(blind.len(), 1);
        assert_eq!(blind[0].feature.hole.unwrap().end, HoleEnd::Flat);
        let bottom = second.iter().flatten().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        assert!((blind[0].feature.floor - (3.0 - bottom)).abs() < 1e-3);
        // Its faces with their meeting faces not counted from its own first
        // face do not fit, and are said not to.
        let mut stale = faces.clone();
        stale[0].meets = vec![14];
        let found = with(&second, &stale, &real_placing(size, 0.0, 0.0));
        assert_eq!(
            found.notes,
            ["The part's faces do not fit its triangles, so its holes are told from its triangles alone."]
        );
        // Both together.
        let (part, faces) = real(json, None);
        let found = with(&part, &faces, &real_placing(size, 0.0, 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        assert_eq!(hole_of(&found.shapes, 6.0).len(), 1);
        assert_eq!(hole_of(&found.shapes, 4.0).len(), 1);
    }

    /// A cone under a hole that is cut off by the part's bottom, open
    /// there, and one that comes to its tip just on it: no pointed hole,
    /// and said. If this fails, a drill is sent to a tip at the part's
    /// bottom that the part does not have, its point into the stock under
    /// the part or short of the opening the part has.
    #[test]
    fn a_point_cut_off_by_the_parts_bottom_is_named_and_not_given() {
        let (plate, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 3.0, 64));
        for (semi, said) in [
            (15f64.to_radians(), "opens at its bottom into what lies under it"),
            (0.75f64.atan(), "narrows to the part's bottom and opens there"),
        ] {
            let small = circle(0.0, 0.0, (3.0 - 4.0 * semi.tan()).max(1e-3), 64);
            let mut part = band(&plate, 10.0, &plate, 0.0);
            part.extend(band(&plate, 10.0, &narrow, 10.0));
            part.extend(band(&narrow, 10.0, &narrow, 4.0));
            part.extend(band(&narrow, 4.0, &small, 0.0));
            part.extend(inside_out(&band(&plate, 0.0, &small, 0.0)));
            let faces = run(vec![
                cylinder(128, [0.0, 0.0, 0.0], 20.0),
                plane(128, true),
                hole_wall(128, [0.0, 0.0, 4.0], 3.0),
                PartFace {
                    axis: Some([0.0, 0.0, 1.0]),
                    at: Some([0.0, 0.0, 4.0]),
                    radius: Some(3.0),
                    semi_angle: Some(semi),
                    reversed: true,
                    ..face(FaceKind::Cone, 128)
                },
                plane(128, false),
            ]);
            let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
            assert!(found
                .shapes
                .iter()
                .all(|f| f.feature.kind != FeatureKind::Hole && f.feature.hole.is_none_or(|h| h.end == HoleEnd::Through)));
            assert_eq!(found.notes, [format!("A round hole 6 mm wide at (20, 20) {said}: its bottom is not given.")]);
        }
    }

    /// A part placed with `up` up at the stock's corner.
    fn standing(up: Up, size: [f64; 3]) -> PlacedModel {
        PlacedModel {
            up,
            size,
            ..placing(0.0, [0.0, 0.0], 0.0)
        }
    }

    fn no_pointed_hole(found: &crate::features::Features) -> bool {
        found.shapes.iter().all(|f| f.feature.kind != FeatureKind::Hole)
    }

    /// A cone under a hole that widens downward, as a bell under a hole, and
    /// the same of a hole narrowing into a smaller one right through, stood
    /// on its other side: no point, and nothing the project's file refuses.
    /// If this fails, a drill is sent down to a point the hole has not, and
    /// a project with such a shape can be neither kept nor opened.
    #[test]
    fn a_cone_that_widens_under_a_hole_is_no_point() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/undercut.json"), None);
        let found = with(&part, &faces, &standing(Up::PlusZ, [60.0, 40.0, 10.0]));
        assert!(no_pointed_hole(&found), "{:?}", found.shapes);
        assert!(found.shapes.iter().all(|f| f.feature.validate().is_ok()));
        assert_eq!(
            found.notes,
            ["A round hole 6 mm wide at (30, 20) opens at its bottom into what lies under it: its bottom is not given."]
        );
        let (part, faces) = real(include_str!("../tests/fixtures/faces/truncthrough.json"), None);
        let found = with(&part, &faces, &standing(Up::MinusZ, [60.0, 40.0, 10.0]));
        assert!(no_pointed_hole(&found), "{:?}", found.shapes);
        assert!(found.shapes.iter().all(|f| f.feature.validate().is_ok()));
        // The smaller hole goes right through, from above now; the larger
        // opens downward.
        let through = hole_of(&found.shapes, 3.0);
        assert_eq!(through.len(), 1);
        assert_eq!(through[0].feature.hole.unwrap().end, HoleEnd::Through);
        assert_eq!(
            found.notes,
            ["A round hole 6 mm wide at (30, 20) opens downward, under the part: it is not reached from above."]
        );
    }

    /// A counterdrilled hole: a wide hole with a shoulder of 118° down to a
    /// narrower one right through. The shoulder is no point of the wide
    /// hole. If this fails, a 10 mm drill is sent to a point at the bottom
    /// of the shoulder and leaves the hole 1.8 mm shallow at its rim, while
    /// the panel says it was drilled to its point.
    #[test]
    fn a_shoulder_under_a_wider_hole_is_no_point() {
        let (plate, wide, narrow) = (
            circle(0.0, 0.0, 20.0, 64),
            circle(0.0, 0.0, 5.0, 64),
            circle(0.0, 0.0, 3.0, 64),
        );
        let semi = 59f64.to_radians();
        let shoulder = 7.0 - 2.0 / semi.tan();
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &wide, 10.0));
        part.extend(band(&wide, 10.0, &wide, 7.0));
        part.extend(band(&wide, 7.0, &narrow, shoulder));
        part.extend(band(&narrow, shoulder, &narrow, 0.0));
        part.extend(inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 7.0], 5.0),
            PartFace {
                axis: Some([0.0, 0.0, 1.0]),
                at: Some([0.0, 0.0, 7.0]),
                radius: Some(5.0),
                semi_angle: Some(semi),
                reversed: true,
                ..face(FaceKind::Cone, 128)
            },
            hole_wall(128, [0.0, 0.0, 0.0], 3.0),
            plane(128, false),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert!(no_pointed_hole(&found), "{:?}", found.shapes);
        let narrow = hole_of(&found.shapes, 6.0);
        assert_eq!(narrow.len(), 1);
        assert_eq!(narrow[0].feature.hole.unwrap().end, HoleEnd::Through);
        assert_eq!(
            found.notes,
            ["A round hole 10 mm wide at (20, 20) opens at its bottom into what lies under it: its bottom is not given."]
        );
    }

    /// A blind hole with a small dimple in the middle of its flat floor, the
    /// cone's angle not given: the hole is flat, and the dimple no point.
    /// If this fails, a drill is held to an angle blunter than the dimple's,
    /// worked out from the hole's width, and cuts into the flat floor.
    #[test]
    fn a_dimple_in_a_flat_floor_is_no_point() {
        let (plate, narrow, small) = (
            circle(0.0, 0.0, 20.0, 64),
            circle(0.0, 0.0, 3.0, 64),
            circle(0.0, 0.0, 1.0, 64),
        );
        let tip = 4.0 - 1.0 / 59f64.to_radians().tan();
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &narrow, 10.0));
        part.extend(band(&narrow, 10.0, &narrow, 4.0));
        part.extend(band(&narrow, 4.0, &small, 4.0));
        for i in 0..64 {
            let (a, b) = (small[i], small[(i + 1) % 64]);
            part.push([[a[0], a[1], 4.0], [b[0], b[1], 4.0], [0.0, 0.0, tip]]);
        }
        part.extend(cap_down(&plate, 0.0));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 4.0], 3.0),
            plane(128, true),
            PartFace {
                axis: Some([0.0, 0.0, 1.0]),
                at: Some([0.0, 0.0, tip]),
                reversed: true,
                ..face(FaceKind::Cone, 64)
            },
            plane(62, false),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert!(no_pointed_hole(&found), "{:?}", found.shapes);
        let hole = hole_of(&found.shapes, 6.0);
        assert_eq!(hole.len(), 1);
        assert_eq!(hole[0].feature.hole.unwrap().end, HoleEnd::Flat);
        assert!((hole[0].feature.floor - 4.0).abs() < 1e-9);
        assert_eq!(found.notes, Vec::<String>::new());
    }

    /// The last guard: a shape the project's file would refuse is left out,
    /// and the note says which and why. If this fails, a shape found wrong
    /// is written into the drawing and the project can be neither kept nor
    /// opened.
    #[test]
    fn a_shape_the_file_refuses_is_left_out_and_said() {
        let good = crate::features::Found {
            region: crate::geom::Region::new(circle(10.0, 10.0, 3.0, 16)),
            feature: crate::project::Feature {
                model: 7,
                key: "hole@1.00,2.00,5.00/d6.00".into(),
                kind: FeatureKind::Hole,
                top: Some(10.0),
                floor: 5.0,
                open: None,
                hole: Some(crate::project::HoleShape {
                    diameter: 6.0,
                    end: HoleEnd::Point,
                    angle: Some(118.0),
                    tip: Some(3.0),
                }),
                edge: None,
                lost: false,
                areas: Vec::new(),
            },
        };
        let mut bad = good.clone();
        bad.feature.top = Some(3.0);
        let mut notes = Vec::new();
        let kept = crate::features::refused(vec![good.clone(), bad], &mut notes);
        assert_eq!(kept, [good]);
        assert_eq!(
            notes,
            ["A shape of the part, hole@1.00,2.00,5.00/d6.00, at (10, 10), was left out, as the project's file would refuse it: its top is below its floor."]
        );
    }

    /// A hole right through whose exit is chamfered, one into a recess open
    /// underneath, and one through a plate standing on a ring of a foot:
    /// through, with its cylinder's diameter, and nothing said of its
    /// bottom. What opens downward under the part is named as it is. If this
    /// fails, the card says a hole's bottom is not known while the drawing
    /// drills it right through.
    #[test]
    fn a_hole_whose_way_through_is_its_circle_is_through() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/chamfmouth.json"), None);
        let found = with(&part, &faces, &standing(Up::MinusZ, [60.0, 40.0, 10.0]));
        let holes: Vec<_> = found.shapes.iter().filter(|f| f.feature.hole.is_some()).collect();
        assert_eq!(holes.len(), 1);
        assert_eq!(holes[0].feature.hole.map(|h| (h.diameter, h.end)), Some((6.0, HoleEnd::Through)));
        assert_eq!(found.notes, Vec::<String>::new());

        let (plate, narrow, wide) = (
            circle(0.0, 0.0, 20.0, 64),
            circle(0.0, 0.0, 3.0, 64),
            circle(0.0, 0.0, 15.0, 64),
        );
        // Into a recess open underneath, and through a plate on a foot:
        // the same triangles, the one 6 high, the other 3.
        for (under, said) in [(6.0, "30"), (3.0, "30")] {
            let mut part = band(&plate, 10.0, &plate, 0.0);
            part.extend(band(&plate, 10.0, &narrow, 10.0));
            part.extend(band(&narrow, 10.0, &narrow, under));
            part.extend(inside_out(&band(&wide, under, &narrow, under)));
            part.extend(band(&wide, under, &wide, 0.0));
            part.extend(inside_out(&band(&plate, 0.0, &wide, 0.0)));
            let faces = run(vec![
                cylinder(128, [0.0, 0.0, 0.0], 20.0),
                plane(128, true),
                hole_wall(128, [0.0, 0.0, under], 3.0),
                plane(128, false),
                hole_wall(128, [0.0, 0.0, 0.0], 15.0),
                plane(128, false),
            ]);
            let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
            let holes = hole_of(&found.shapes, 6.0);
            assert_eq!(holes.len(), 1, "{under}");
            assert_eq!(holes[0].feature.hole.unwrap().end, HoleEnd::Through);
            assert_eq!(
                found.notes,
                [format!("A round hole {said} mm wide at (20, 20) opens downward, under the part: it is not reached from above.")]
            );
        }
    }

    /// A blind hole from above and one from underneath on one axis with a
    /// web between, and a blind hole over a closed cavity of its width: the
    /// hole from above is flat at its floor, and the other named. If this
    /// fails, a hole that can be drilled is not marked, and one that cannot
    /// is not named.
    #[test]
    fn pieces_of_one_axis_with_a_gap_between_are_holes_of_their_own() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/coaxial.json"), None);
        let found = with(&part, &faces, &standing(Up::PlusZ, [60.0, 40.0, 10.0]));
        let top = hole_of(&found.shapes, 6.0);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].feature.hole.unwrap().end, HoleEnd::Flat);
        assert!((top[0].feature.floor - 6.0).abs() < 1e-6);
        assert_eq!(
            found.notes,
            ["A round hole 6 mm wide at (30, 20) opens downward, under the part: it is not reached from above."]
        );
        let (part, faces) = real(include_str!("../tests/fixtures/faces/holecav.json"), None);
        let found = with(&part, &faces, &standing(Up::PlusZ, [60.0, 40.0, 10.0]));
        let top = hole_of(&found.shapes, 6.0);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].feature.hole.unwrap().end, HoleEnd::Flat);
        assert!((top[0].feature.floor - 8.0).abs() < 1e-6);
        assert_eq!(found.notes, ["A round hole 6 mm wide at (30, 20) lies closed inside the part: it is not reached."]);
    }

    /// A hole right through with a block of the part over an eighth of its
    /// rim: it is not open above, and is named. If this fails, a drill is
    /// sent down into the block.
    #[test]
    fn a_hole_partly_under_a_ledge_is_not_open_above() {
        let (plate, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 3.0, 64));
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &narrow, 10.0));
        part.extend(band(&narrow, 10.0, &narrow, 0.0));
        part.extend(inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        // The block, a body of its own, over one of the eight points round
        // the rim and not the middle.
        let ledge = crate::geom::fixtures::rect(2.5, 0.5, 5.0, 1.2);
        let mut block = band(&ledge, 14.0, &ledge, 12.0);
        block.extend(cap(&ledge, 14.0));
        block.extend(cap_down(&ledge, 12.0));
        part.extend(block);
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 0.0], 3.0),
            plane(128, false),
            facing(2, [0.0, -1.0, 0.0]),
            facing(2, [1.0, 0.0, 0.0]),
            facing(2, [0.0, 1.0, 0.0]),
            facing(2, [-1.0, 0.0, 0.0]),
            plane(2, true),
            plane(2, false),
        ]);
        let found = with(&part, &faces, &placing(0.0, [0.0, 0.0], 0.0));
        assert_eq!(
            found.notes,
            ["A round hole 6 mm wide at (20, 20) is covered above in part: it is not reached from above."]
        );
    }

    /// A pointed hole is held against its own triangles: a wall whose face
    /// says it lies half a millimetre off is set aside, and said to be; one
    /// a few thousandths off is the hole, drawn where its triangles have
    /// it; a cone with no axis is set aside. If this fails, a pointed hole is
    /// drilled where its face's numbers alone say it is.
    #[test]
    fn a_pointed_hole_is_held_against_its_triangles() {
        let placed = placing(0.0, [10.0, 10.0], 0.0);
        let (part, faces) = pointed(118.0);
        let mut off = faces.clone();
        off[2].at = Some([0.5, 0.0, 4.0]);
        let found = with(&part, &off, &placed);
        assert!(no_pointed_hole(&found));
        assert_eq!(found.notes, [SET_ASIDE]);
        // Within a hundredth: its circle the measured one.
        let mut near = faces.clone();
        near[2].at = Some([0.004, 0.0, 4.0]);
        let found = with(&part, &near, &placed);
        assert_eq!(found.notes, Vec::<String>::new());
        let hole = &of_kind(&found.shapes, FeatureKind::Hole, 4.0)[0].region.outer;
        let n = hole.len() as f64;
        let middle = hole.iter().fold([0.0, 0.0], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
        assert!(crate::geom::distance(middle, [30.0, 30.0]) < 1e-6, "{middle:?}");
        // A cone with an axis of no length.
        let mut none = faces.clone();
        none[3].axis = Some([0.0, 0.0, 0.0]);
        let found = with(&part, &none, &placed);
        assert!(no_pointed_hole(&found));
        assert_eq!(
            found.notes,
            [
                SET_ASIDE,
                "A round hole 6 mm wide at (30, 30) opens at its bottom into what lies under it: its bottom is not given."
            ]
        );
    }

    /// The solid's grid of squares answers as every triangle does. If this
    /// fails, a point is said to lie in the part or out of it by the
    /// triangles of another square, and a pin is taken for a hole.
    #[test]
    fn the_solid_sorted_by_squares_answers_as_all_its_triangles() {
        let (pointed, _) = pointed(118.0);
        let (real_part, _) = real(include_str!("../tests/fixtures/faces/slotted.json"), None);
        for part in [counterbore(true), pointed, real_part] {
            let solid = Solid::new(&part);
            let every = |p: P3| {
                let (x, y) = (p[0] + 1.234_567e-6, p[1] + 2.345_678e-6);
                let mut above = 0;
                let mut over = false;
                for t in &part {
                    let (a, b, c) = (t[0], t[1], t[2]);
                    let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                    if d.abs() < 1e-18 {
                        continue;
                    }
                    let u = ((b[0] - x) * (c[1] - y) - (c[0] - x) * (b[1] - y)) / d;
                    let v = ((c[0] - x) * (a[1] - y) - (a[0] - x) * (c[1] - y)) / d;
                    let w = 1.0 - u - v;
                    if u < 0.0 || v < 0.0 || w < 0.0 {
                        continue;
                    }
                    if u * a[2] + v * b[2] + w * c[2] > p[2] {
                        above += 1;
                        over = true;
                    }
                }
                (above % 2 == 1, !over)
            };
            let (low, high) = crate::model::extent(&part).unwrap();
            let mut tried = 0;
            for i in 0..=40 {
                for j in 0..=40 {
                    for k in 0..=5 {
                        let p = [
                            low[0] - 1.0 + (high[0] - low[0] + 2.0) * i as f64 / 40.0,
                            low[1] - 1.0 + (high[1] - low[1] + 2.0) * j as f64 / 40.0,
                            low[2] - 0.5 + (high[2] - low[2] + 1.0) * k as f64 / 5.0,
                        ];
                        assert_eq!((solid.holds(p), solid.clear_above(p)), every(p), "{p:?}");
                        tried += 1;
                    }
                }
            }
            assert_eq!(tried, 41 * 41 * 6);
        }
    }

    /// A hole ending in a point that opens underneath, as the drilled part
    /// stood on its top, and one ending in a ball: named. If this fails, a
    /// hole that only a tool from below could cut is said nothing of.
    #[test]
    fn a_pointed_or_ball_ended_hole_that_opens_underneath_is_named() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/point-118.json"), None);
        let found = with(&part, &faces, &standing(Up::MinusZ, [60.0, 40.0, 10.0]));
        assert_eq!(
            found.notes,
            ["A round hole 4 mm wide at (30, 20) opens downward, under the part: it is not reached from above."]
        );
        assert!(found.shapes.iter().all(|f| f.feature.hole.is_none()));
        // A hole of 6 down to 4 ending in half a ball, stood on its top.
        let (plate, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 3.0, 64));
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &narrow, 10.0));
        part.extend(band(&narrow, 10.0, &narrow, 4.0));
        let rings: Vec<(Vec<Point>, f64)> = (0..=8)
            .map(|k| {
                let a = k as f64 / 8.0 * std::f64::consts::FRAC_PI_2;
                (circle(0.0, 0.0, (3.0 * a.cos()).max(1e-3), 64), 4.0 - 3.0 * a.sin())
            })
            .collect();
        for k in 0..8 {
            part.extend(band(&rings[k].0, rings[k].1, &rings[k + 1].0, rings[k + 1].1));
        }
        part.extend(cap_down(&plate, 0.0));
        let faces = run(vec![
            cylinder(128, [0.0, 0.0, 0.0], 20.0),
            plane(128, true),
            hole_wall(128, [0.0, 0.0, 4.0], 3.0),
            PartFace {
                at: Some([0.0, 0.0, 4.0]),
                radius: Some(3.0),
                reversed: true,
                ..face(FaceKind::Sphere, 8 * 128)
            },
            plane(62, false),
        ]);
        let found = with(&part, &faces, &standing(Up::MinusZ, [40.0, 40.0, 10.0]));
        assert_eq!(
            found.notes,
            ["A round hole 6 mm wide at (20, 20) opens downward, under the part: it is not reached from above."]
        );
    }

    /// A hole right through that a slot cuts into sideways, and a hole with
    /// two grooves round its wall, each stood on its side: named once, for
    /// its axis. If this fails, a hole that runs sideways is said nothing
    /// of, or the card counts one hole as several.
    #[test]
    fn a_hole_on_its_side_is_named_once_for_its_axis() {
        let (part, faces) = real(include_str!("../tests/fixtures/faces/slotted.json"), None);
        for up in [Up::PlusY, Up::MinusX] {
            let found = with(&part, &faces, &standing(up, [60.0, 40.0, 10.0]));
            assert_eq!(found.notes.len(), 1, "{up:?} {:?}", found.notes);
            assert!(found.notes[0].starts_with("A hole 6 mm wide at 90° to upright"), "{:?}", found.notes);
        }
        // Upright, it goes right through.
        let found = with(&part, &faces, &standing(Up::PlusZ, [60.0, 40.0, 10.0]));
        assert_eq!(hole_of(&found.shapes, 6.0)[0].feature.hole.unwrap().end, HoleEnd::Through);
        let (part, faces) = grooved();
        for up in [Up::PlusX, Up::PlusY] {
            let found = with(&part, &faces, &standing(up, [40.0, 40.0, 10.0]));
            assert_eq!(found.notes.len(), 1, "{up:?} {:?}", found.notes);
            assert!(found.notes[0].starts_with("A hole 6 mm wide at 90° to upright"), "{:?}", found.notes);
        }
        // Upright: right through at its bore, the grooves named once.
        let found = with(&part, &faces, &standing(Up::PlusZ, [40.0, 40.0, 10.0]));
        assert_eq!(hole_of(&found.shapes, 6.0)[0].feature.hole.unwrap().end, HoleEnd::Through);
        assert_eq!(
            found.notes,
            ["A round hole 6.8 mm wide at (20, 20) is covered above in part: it is not reached from above."]
        );
    }

    /// A round plate 10 thick with a hole 6 wide right through, with two
    /// grooves 6.8 wide round its wall, from 3 to 3.7 and from 6 to 6.7.
    fn grooved() -> (Vec<Triangle>, Vec<PartFace>) {
        let (plate, narrow, wide) = (
            circle(0.0, 0.0, 20.0, 64),
            circle(0.0, 0.0, 3.0, 64),
            circle(0.0, 0.0, 3.4, 64),
        );
        let mut part = band(&plate, 10.0, &plate, 0.0);
        part.extend(band(&plate, 10.0, &narrow, 10.0));
        let mut faces = vec![cylinder(128, [0.0, 0.0, 0.0], 20.0), plane(128, true)];
        let mut from = 10.0;
        for (top, bottom) in [(6.7, 6.0), (3.7, 3.0)] {
            part.extend(band(&narrow, from, &narrow, top));
            part.extend(band(&narrow, top, &wide, top));
            part.extend(band(&wide, top, &wide, bottom));
            part.extend(band(&wide, bottom, &narrow, bottom));
            faces.extend([
                hole_wall(128, [0.0, 0.0, top], 3.0),
                plane(128, false),
                hole_wall(128, [0.0, 0.0, bottom], 3.4),
                plane(128, true),
            ]);
            from = bottom;
        }
        part.extend(band(&narrow, from, &narrow, 0.0));
        part.extend(inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        faces.extend([hole_wall(128, [0.0, 0.0, 0.0], 3.0), plane(128, false)]);
        (part, run(faces))
    }

    /// Faces that fit their triangles but say what is not so of them: a
    /// cylinder with a radius of none, below 0, 0 or past all size, no axis,
    /// an axis point far off, a kind changed. The holes are the triangles',
    /// and it is said once. If this fails, a pointed hole is lost without the
    /// card knowing why.
    #[test]
    fn faces_that_say_what_their_triangles_do_not_are_set_aside_and_said() {
        let placed = placing(0.0, [0.0, 0.0], 0.0);
        let part = counterbore(true);
        let without = features(&part, &placed).unwrap();
        let changes: [fn(&mut PartFace); 8] = [
            |f| f.radius = None,
            |f| f.radius = Some(-3.0),
            |f| f.radius = Some(0.0),
            |f| f.radius = Some(1e308),
            |f| f.axis = None,
            |f| f.at = Some([40.0, 0.0, 0.0]),
            |f| {
                f.kind = FaceKind::Plane;
                f.normal = Some([0.0, 0.0, 1.0]);
            },
            |f| f.kind = FaceKind::Sphere,
        ];
        for change in &changes {
            let mut faces = counterbore_faces();
            change(&mut faces[4]);
            let found = with(&part, &faces, &placed);
            assert_eq!(found.notes, [SET_ASIDE]);
            // The hole right through as the triangles have it, the
            // counterbore as its faces do.
            let through = of_kind(&found.shapes, FeatureKind::Area, 0.0);
            let theirs = of_kind(&without, FeatureKind::Area, 0.0);
            assert_eq!(through[0].feature.hole, theirs[0].feature.hole);
            assert_eq!(of_kind(&found.shapes, FeatureKind::Area, 7.0)[0].feature.hole.map(|h| h.end), Some(HoleEnd::Flat));
            // Twice wrong is said once.
            change(&mut faces[2]);
            assert_eq!(with(&part, &faces, &placed).notes, [SET_ASIDE]);
        }
        // A pointed hole whose cone is said to be a plane: lost, and the
        // card knows why.
        let (part, mut faces) = pointed(118.0);
        faces[3].kind = FaceKind::Plane;
        faces[3].normal = Some([0.0, 0.0, 1.0]);
        let found = with(&part, &faces, &placing(0.0, [10.0, 10.0], 0.0));
        assert!(no_pointed_hole(&found));
        assert_eq!(found.notes[0], SET_ASIDE);
    }

    /// The time it takes to tell apart the holes of a plate of 400, some
    /// right through and some blind, of about 200 000 triangles. Run with
    /// `cargo test --release -p inlay-core -- --ignored --nocapture time`.
    #[test]
    #[ignore]
    fn time_of_four_hundred_holes() {
        for countersunk in [false, true] {
            time_holes(countersunk);
        }
    }

    fn time_holes(countersunk: bool) {
        let (part, faces) = many_holes(20, 84, countersunk);
        let placed = PlacedModel {
            size: [200.0, 200.0, 10.0],
            ..placing(0.0, [0.0, 0.0], 0.0)
        };
        let placing = Placing::of(&placed, &part).unwrap();
        let laid = placed.place(&part);
        let started = std::time::Instant::now();
        let reading = Reading::new(&laid, &faces, &placing, 0.0);
        let (holes, notes) = holes_in(&reading);
        let alone = started.elapsed();
        let started = std::time::Instant::now();
        let seen = crate::edges::edges_in(&reading);
        let edges = started.elapsed();
        let started = std::time::Instant::now();
        let found = with(&part, &faces, &placed);
        let all = started.elapsed();
        let started = std::time::Instant::now();
        let bare = features(&part, &placed).unwrap();
        let triangles = started.elapsed();
        eprintln!(
            "400 holes, countersunk {countersunk}, {} triangles, {} faces: holes alone {alone:?} ({} holes, {} notes); edges and what is not seen {edges:?} ({} edges, {} plain, {} notes); all shapes with faces {all:?} ({} shapes), without {triangles:?} ({} shapes)",
            part.len(),
            faces.len(),
            holes.len(),
            notes.len(),
            seen.edges.len(),
            seen.plain.len(),
            seen.notes.len(),
            found.shapes.len(),
            bare.len()
        );
        assert_eq!(holes.len(), 400);
        assert_eq!(seen.edges.len(), if countersunk { 200 } else { 0 });
        // Every rim not countersunk, sharp. Not the plate's top edge: each
        // square's top, of 84 points round, cuts its corners, which leaves
        // the plate's rim open at each of them.
        assert_eq!(seen.plain.len(), if countersunk { 200 } else { 400 });
        assert_eq!(found.notes, Vec::<String>::new());
        assert_eq!(seen.notes, Vec::<String>::new());
    }

    /// A square plate of `n` by `n` squares 10 wide, 10 thick, each with a
    /// round hole in its middle, right through or down to 4 by turns, each
    /// ring of `points` points: its triangles and faces.
    fn many_holes(n: usize, points: usize, countersunk: bool) -> (Vec<Triangle>, Vec<PartFace>) {
        let mut part = Vec::new();
        let mut faces = Vec::new();
        let around = |k: usize| k as f64 / points as f64 * std::f64::consts::TAU;
        for i in 0..n {
            for j in 0..n {
                let (cx, cy) = (10.0 * i as f64 + 5.0, 10.0 * j as f64 + 5.0);
                let r = 2.0 + ((i * j) % 3) as f64 * 0.5;
                let square: Vec<Point> = (0..points)
                    .map(|k| {
                        let (c, s) = (around(k).cos(), around(k).sin());
                        let m = c.abs().max(s.abs());
                        [cx + 5.0 * c / m, cy + 5.0 * s / m]
                    })
                    .collect();
                let hole = circle(cx, cy, r, points);
                let through = (i + j) % 2 == 1;
                let floor = if through { 0.0 } else { 4.0 };
                let start = part.len();
                // A countersink 1 wide at 45° round each hole right through.
                let sunk = countersunk && through;
                let (mouth, wall) = if sunk { (circle(cx, cy, r + 1.0, points), 9.0) } else { (hole.clone(), 10.0) };
                part.extend(band(&square, 10.0, &mouth, 10.0));
                let mut mine = vec![plane(2 * points, true)];
                if sunk {
                    part.extend(band(&mouth, 10.0, &hole, 9.0));
                    mine.push(PartFace {
                        axis: Some([0.0, 0.0, 1.0]),
                        at: Some([cx, cy, 9.0]),
                        radius: Some(r),
                        semi_angle: Some(std::f64::consts::FRAC_PI_4),
                        reversed: true,
                        ..face(FaceKind::Cone, 2 * points)
                    });
                }
                part.extend(band(&hole, wall, &hole, floor));
                mine.push(hole_wall(2 * points, [cx, cy, floor], r));
                if through {
                    part.extend(inside_out(&band(&square, 0.0, &hole, 0.0)));
                    mine.push(plane(2 * points, false));
                } else {
                    part.extend(cap(&hole, floor));
                    part.extend(cap_down(&square, 0.0));
                    mine.extend([plane(points - 2, true), plane(points - 2, false)]);
                }
                let mut first = start;
                for f in mine {
                    let count = f.count;
                    faces.push(PartFace { first, ..f });
                    first += count;
                }
            }
        }
        // The plate's four sides.
        let side = 10.0 * n as f64;
        let start = part.len();
        let corners = [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]];
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            part.push([[a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], 10.0]]);
            part.push([[a[0], a[1], 0.0], [b[0], b[1], 10.0], [a[0], a[1], 10.0]]);
            let normal = [b[1] - a[1], a[0] - b[0], 0.0];
            faces.push(PartFace {
                first: start + 2 * k,
                ..facing(2, normal)
            });
        }
        (part, faces)
    }

    /// The time it takes to look over a part of two thousand fillet faces:
    /// a plate with a thousand ribs on it, each with its two long top edges
    /// rounded, with the fillets' sweeps and without. Run as
    /// [`time_of_four_hundred_holes`].
    #[test]
    #[ignore]
    fn time_of_two_thousand_fillets() {
        let (part, faces) = ribs(1000, 8);
        let placed = PlacedModel {
            size: [400.0, 250.0, 11.0],
            ..placing(0.0, [0.0, 0.0], 0.0)
        };
        let placing = Placing::of(&placed, &part).unwrap();
        let laid = placed.place(&part);
        let fillets = faces.iter().filter(|f| f.kind == FaceKind::Cylinder).count();
        for swept in [true, false] {
            let faces: Vec<PartFace> = faces
                .iter()
                .map(|f| PartFace {
                    sweep: if swept { f.sweep } else { None },
                    ..f.clone()
                })
                .collect();
            let started = std::time::Instant::now();
            let (holes, notes) = holes(&laid, &faces, &placing, 0.0);
            let alone = started.elapsed();
            let started = std::time::Instant::now();
            let found = with(&part, &faces, &placed);
            eprintln!(
                "{fillets} fillets, {} triangles, sweeps {swept}: holes alone {alone:?} ({} holes, {} notes); all shapes with faces {:?}",
                part.len(),
                holes.len(),
                notes.len(),
                started.elapsed()
            );
            assert!(holes.is_empty() && notes.is_empty() && found.notes.is_empty(), "{notes:?} {:?}", found.notes);
        }
    }

    /// A plate 400 by 250 by 10 with `n` ribs on it, 8 long, 2 wide and 1
    /// high, each its own body, their two long top edges rounded to a radius
    /// of 0.5 in `steps` facets: its triangles and faces.
    fn ribs(n: usize, steps: usize) -> (Vec<Triangle>, Vec<PartFace>) {
        let (w, d) = (400.0, 250.0);
        let mut part: Vec<Triangle> = Vec::new();
        let mut faces: Vec<PartFace> = Vec::new();
        let mut put = |part: &mut Vec<Triangle>, ts: Vec<Triangle>, f: PartFace| {
            faces.push(PartFace {
                first: part.len(),
                count: ts.len(),
                ..f
            });
            part.extend(ts);
        };
        let quad = |a: P3, b: P3, c: P3, e: P3| vec![[a, b, c], [a, c, e]];
        let plate = crate::geom::fixtures::rect(0.0, 0.0, w, d);
        put(&mut part, cap(&plate, 10.0), plane(0, true));
        put(&mut part, cap_down(&plate, 0.0), plane(0, false));
        for k in 0..4 {
            let (a, b) = (plate[k], plate[(k + 1) % 4]);
            put(
                &mut part,
                quad([a[0], a[1], 10.0], [b[0], b[1], 10.0], [b[0], b[1], 0.0], [a[0], a[1], 0.0]),
                facing(0, [b[1] - a[1], a[0] - b[0], 0.0]),
            );
        }
        let half = std::f64::consts::FRAC_PI_2;
        for k in 0..n {
            let (x0, y0) = (5.0 + 12.0 * (k % 32) as f64, 5.0 + 7.0 * (k / 32) as f64);
            let x1 = x0 + 8.0;
            // The profile seen along the rib, in y and z, from its bottom
            // left over its top to its bottom right.
            let mut profile = vec![[y0, 10.0], [y0, 10.5]];
            for s in 1..=steps {
                let a = s as f64 / steps as f64 * half;
                profile.push([y0 + 0.5 - 0.5 * a.cos(), 10.5 + 0.5 * a.sin()]);
            }
            for s in 0..=steps {
                let a = s as f64 / steps as f64 * half;
                profile.push([y0 + 1.5 + 0.5 * a.sin(), 10.5 + 0.5 * a.cos()]);
            }
            profile.push([y0 + 2.0, 10.0]);
            let along = |p: [f64; 2], x: f64| [x, p[0], p[1]];
            let strip = |from: usize, to: usize| -> Vec<Triangle> {
                (from..to)
                    .flat_map(|i| quad(along(profile[i], x0), along(profile[i + 1], x0), along(profile[i + 1], x1), along(profile[i], x1)))
                    .collect()
            };
            let last = profile.len() - 1;
            let fillet = |y: f64| PartFace {
                axis: Some([1.0, 0.0, 0.0]),
                at: Some([x0, y, 10.5]),
                radius: Some(0.5),
                sweep: Some(half),
                ..face(FaceKind::Cylinder, 0)
            };
            put(&mut part, strip(0, 1), facing(0, [0.0, -1.0, 0.0]));
            put(&mut part, strip(1, steps + 1), fillet(y0 + 0.5));
            put(&mut part, strip(steps + 1, steps + 2), plane(0, true));
            put(&mut part, strip(steps + 2, 2 * steps + 2), fillet(y0 + 1.5));
            put(&mut part, strip(2 * steps + 2, last), facing(0, [0.0, 1.0, 0.0]));
            put(
                &mut part,
                quad(along(profile[last], x0), along(profile[0], x0), along(profile[0], x1), along(profile[last], x1)),
                plane(0, false),
            );
            let fan = |x: f64| -> Vec<Triangle> {
                (1..last).map(|i| [along(profile[0], x), along(profile[i], x), along(profile[i + 1], x)]).collect()
            };
            put(&mut part, fan(x0), facing(0, [-1.0, 0.0, 0.0]));
            put(&mut part, fan(x1), facing(0, [1.0, 0.0, 0.0]));
        }
        (part, faces)
    }

    /// What kind of thing a note is, by its words, as the page sorts them
    /// into marks (`web/src/model/notes.ts`): the first kind it is of.
    fn kind_of(note: &str) -> &'static str {
        if note.contains("not reached") || note.contains("is not cut from above") {
            "not reached"
        } else if note.contains("its bottom is not given") {
            "bottom unknown"
        } else if note.contains("faces do not fit") || note.contains("faces could not be read") {
            "faces set aside"
        } else if note.contains("the triangles are believed") {
            "faces doubted"
        } else {
            "other"
        }
    }

    /// Each sentence the core says of what is no shape is of the kind the
    /// page sorts it into, and of no kind before it. If this fails, the card
    /// counts a hole not reached among faces set aside, or the other way.
    #[test]
    fn every_note_is_of_the_kind_its_words_say() {
        let hole = "A round hole 6 mm wide at (20, 20)";
        let notes = [
            (SET_ASIDE.to_string(), "faces set aside"),
            ("The part's faces do not fit its triangles, so its holes are told from its triangles alone.".into(), "faces set aside"),
            ("The part's faces could not be read: the part's faces are not as a reader writes them (x). Its holes are told from its triangles alone.".into(), "faces set aside"),
            ("The part's faces say the round wall 6 mm wide at (20, 20) is a hole's, its triangles that it is a pin's: the triangles are believed.".into(), "faces doubted"),
            (format!("{hole} opens downward, under the part: it is not reached from above."), "not reached"),
            (format!("{hole} lies closed inside the part: it is not reached."), "not reached"),
            (format!("{hole} is covered above in part: it is not reached from above."), "not reached"),
            ("A hole 6 mm wide at 90° to upright, near (20, 20): it is not cut from above.".into(), "not reached"),
            (format!("{hole} narrows to the part's bottom and opens there: its bottom is not given."), "bottom unknown"),
            (format!("{hole} opens at its bottom into what lies under it: its bottom is not given."), "bottom unknown"),
            ("A shape of the part, area@1.00,2.00,3.00, at (20, 20), was left out, as the project's file would refuse it: its top is below its floor.".into(), "other"),
        ];
        for (note, kind) in &notes {
            assert_eq!(kind_of(note), *kind, "{note}");
        }
    }
}
