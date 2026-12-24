//! The two places no tool goes with a bar on the 4th axis, the chuck and the
//! tailstock, and what is wrong with a file whose tool comes too near one.
//!
//! Each is a cylinder about the axis ([`Place`]), as wide as the machine's
//! module says: the chuck from the bar's end in it outward, and in as far as
//! the bar is in the jaws; the tailstock from the bar's free end outward, as
//! wide as its body, its point not taken apart. They lie the same whichever
//! side is up, in the frame a step is built in and its file is read back in:
//! X from the bar's end in the chuck, the axis through the middle of the
//! section ([`InFile::zero`]).
//!
//! Every move is held against both, rapids too, the tool as wide as its
//! widest, shank and all, from its tip up. The stretch of the bar in the
//! chuck is material no step may cut, also where the bar is wider than the
//! chuck and the tool passes well over the jaws. It is cut where the tool
//! reaches below the bar's own surface ([`Shape`]), which on a round bar
//! falls away from the crown. Its neck and its shank reach into it the same,
//! though they cut nothing, and no file is given for that either. Nor is one
//! for a rapid that takes any of the tool there. No kind of step makes such a
//! rapid (`tests/rapids.rs`): it is asked of the file all the same.

use super::{said, said_kept, BarShape, InFile, Slanted, Widest};
use crate::gcode::Segment;
use crate::project::Project;
use crate::sim::{kept, least, Place, SAME};
use crate::toolpath::ProgramTool;
use crate::tools::Tool;
use crate::turn::Lying;
use crate::views::Shape;

/// What of a tool reaches into the bar in the jaws, where it is its edges on a
/// rapid: the tool is then said by its name alone.
const EDGES: &str = "edges";

/// The two places of a bar as it lies with a side up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Places {
    pub(crate) chuck: Place,
    /// None where the bar's free end is on none.
    pub(crate) tailstock: Option<Place>,
    /// How much is kept off both, mm.
    pub(crate) keep: f64,
    /// What reaches the furthest from the axis, the bar as it turns or one of
    /// the two, and how far, mm.
    pub(crate) widest: (Widest, f64),
    /// How far over the axis the holder's underside is with Z fully up, mm.
    pub(crate) top: f64,
    /// How much of the bar is in the chuck, mm, how wide and how high it
    /// lies, and its shape as it lies.
    in_chuck: f64,
    across: f64,
    high: f64,
    shape: Shape,
    /// At a slant the bar's own section, whose surface is asked in the place
    /// of the box `shape` round it.
    slanted: Option<Slanted>,
}

/// The nearest a file's tools come to a place.
struct Pass<'a> {
    near: f64,
    tool: &'a Tool,
    /// Going across after a change of tool, from where is not known.
    arriving: bool,
}

impl Places {
    /// Of the bar of `project`, `size` large as it lies: its length, how
    /// deep it is seen and how high it lies. None on the bed. At a slant of
    /// the project as the bar lies there ([`crate::turn::as_it_lies`]).
    pub(crate) fn of(project: &Project, size: [f64; 3]) -> Result<Option<Places>, String> {
        Places::seen(project, size, project.base.held.bar().and_then(|bar| bar.slanted))
    }

    /// Of the bar of `project`, as it first lies there, as it lies as `lying`.
    pub(crate) fn lying(project: &Project, lying: Lying) -> Result<Option<Places>, String> {
        Places::seen(project, lying.size_in(project), lying.slant().and_then(|slant| Slanted::of(project, slant)))
    }

    fn seen(project: &Project, size: [f64; 3], slanted: Option<Slanted>) -> Result<Option<Places>, String> {
        let (Some(bar), Some(file)) = (project.base.held.bar(), InFile::of(project)?) else {
            return Ok(None);
        };
        let in_chuck = bar.in_chuck.ok_or(super::IN_CHUCK)?;
        let module = super::module_of(project);
        let [_, y, z] = file.zero(size);
        let place = |from: f64, to: f64, wide: f64| Place { from, to, middle: [y, z], radius: wide / 2.0 };
        Ok(Some(Places {
            chuck: place(f64::NEG_INFINITY, in_chuck, module.chuck_diameter),
            tailstock: bar.tailstock.then(|| place(size[0], f64::INFINITY, module.tailstock_diameter)),
            keep: module.clearance,
            widest: file.widest(),
            top: module.axis_below_top.ok_or(super::AXIS_BELOW_TOP)?,
            in_chuck,
            across: size[1],
            high: size[2],
            shape: match bar.shape {
                BarShape::Rectangular => Shape::Rectangular { deep: size[1], thick: size[2] },
                BarShape::Round => Shape::Round { diameter: size[2] },
            },
            slanted,
        }))
    }

    /// What is wrong with a file, or a part of one, that makes the moves
    /// `segments` with `tools`, in words: at most one of the chuck and one of
    /// the tailstock, each of the nearest pass. Empty where it keeps off both.
    pub(crate) fn too_near<'a>(&self, segments: impl IntoIterator<Item = &'a Segment>, tools: &[ProgramTool]) -> Vec<String> {
        let places = [Some(self.chuck), self.tailstock];
        let mut nearest: [Option<Pass>; 2] = [None, None];
        let mut in_the_jaws: Option<&Tool> = None;
        let mut over_the_jaws: Option<(&str, &Tool)> = None;
        let mut last = None;
        for s in segments {
            let Some(tool) = tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else {
                return vec![format!("Internal error: line {} moves with a tool the file does not name.", s.line)];
            };
            let radius = widest(tool) / 2.0;
            let arriving = last.replace(s.tool) != Some(s.tool);
            for (place, nearest) in places.iter().zip(&mut nearest) {
                let Some(place) = place else { continue };
                let than = |nearest: &Option<Pass>| nearest.as_ref().map_or(kept(self.keep), |pass| pass.near);
                let over = place.over(s.from[2]);
                if arriving && over < than(nearest) {
                    *nearest = Some(Pass { near: over, tool, arriving });
                }
                // Once it is hit nothing is nearer.
                if nearest.as_ref().is_none_or(|pass| pass.near > SAME) {
                    if let Some(near) = place.nearer(than(nearest), radius, s.from, s.to) {
                        *nearest = Some(Pass { near, tool, arriving: false });
                    }
                }
            }
            let edges = self.edges_in_the_jaws(s, tool);
            if in_the_jaws.is_none() && edges && !s.rapid {
                in_the_jaws = Some(tool);
            }
            if over_the_jaws.is_none() {
                let part = if edges && s.rapid { Some(EDGES) } else { self.body_in_the_jaws(s, tool) };
                over_the_jaws = part.map(|part| (part, tool));
            }
        }
        let [chuck, tailstock] = nearest;
        let hit = chuck.as_ref().is_some_and(|pass| pass.near <= SAME);
        let held = format!("the {} mm of the bar that the chuck's jaws hold", said(self.in_chuck));
        let cut = |tool: &Tool| format!("\"{}\" would cut {held}, and no step may cut there.", tool.name);
        // What the edges cut is said before what the rest reaches into. A
        // shank of a tool that names neither length may begin higher than it
        // is taken to, and is said no more surely than that.
        let of_the_chuck = match (in_the_jaws, over_the_jaws) {
            (Some(tool), _) if !hit => Some(cut(tool)),
            (None, Some((part, tool))) if !hit => Some(match (part, tool.flute_length, tool.shoulder_length) {
                (EDGES, ..) => format!("\"{}\" would reach into {held}.", tool.name),
                ("shank", None, None) => format!("The shank of \"{}\" may reach into {held}: where it begins is not known. Give its flute length or shoulder length in the tool list.", tool.name),
                _ => format!("The {part} of \"{}\" would reach into {held}.", tool.name),
            }),
            _ => chuck.map(|pass| self.words(&pass, "the chuck's jaws", "them")),
        };
        of_the_chuck.into_iter().chain(tailstock.map(|pass| self.words(&pass, "the tailstock", "it"))).collect()
    }

    fn words(&self, pass: &Pass, what: &str, it: &str) -> String {
        let (name, keep) = (&pass.tool.name, said_kept(self.keep));
        if pass.near <= SAME {
            return format!("\"{name}\" would hit {what}: {keep} mm are kept off {it}.");
        }
        // Down, so that it is never said to pass as far off as is kept.
        let tenths = ((pass.near + SAME) * 10.0).floor() / 10.0;
        let near = if tenths > 0.0 {
            said(tenths)
        } else if self.keep < 0.1 {
            said((pass.near * 1000.0 + 1e-6).floor() / 1000.0)
        } else {
            "less than 0.1".to_string()
        };
        if pass.arriving {
            return format!("\"{name}\" goes across {near} mm over {what} after it is put in, and {keep} mm are kept off {it}: raise the safe height.");
        }
        format!("\"{name}\" passes {near} mm from {what}, and {keep} mm are kept off {it}.")
    }

    /// Whether the move `s` takes the edges of `tool` below the bar's own
    /// surface where the chuck holds it: they are taken as wide all the way
    /// down as they are at the top of the bar, which errs to the safe side by
    /// less than their width. On a rapid too, which cuts nothing it is meant to.
    fn edges_in_the_jaws(&self, s: &Segment, tool: &Tool) -> bool {
        let deepest = -s.from[2].min(s.to[2]);
        deepest > SAME && self.reaches_the_held(s, 0.0, tool.profile().radius_at(deepest) - SAME)
    }

    /// The part of `tool` over its edges, its shank or its neck, that the move
    /// `s` takes below the bar's own surface where the chuck holds it, from
    /// where it begins. It is wider than the edges on many a bit, and reaches
    /// back over the jaws' stretch where they are clear of it.
    fn body_in_the_jaws(&self, s: &Segment, tool: &Tool) -> Option<&'static str> {
        if -s.from[2].min(s.to[2]) <= SAME {
            return None;
        }
        over_the_edges(tool).into_iter().flatten().find(|(_, up, r)| self.reaches_the_held(s, *up, r - SAME)).map(|(part, ..)| part)
    }

    /// Whether a cylinder `r` in radius, its underside `up` over the tip,
    /// goes below the bar's surface where the chuck holds it on the move `s`.
    fn reaches_the_held(&self, s: &Segment, up: f64, r: f64) -> bool {
        if self.in_chuck <= SAME {
            return false;
        }
        // The stretch of the move, from 0 to 1, that is within every bound:
        // over the bar's stretch in the jaws, of which none is before X 0.
        let bounds = [
            (s.from[0], s.to[0], self.in_chuck + r),
            (-s.from[0], -s.to[0], r),
            (s.from[1], s.to[1], self.across + r),
            (-s.from[1], -s.to[1], r),
        ];
        let within = bounds.into_iter().try_fold((0.0f64, 1.0f64), |(a, b), (from, to, below)| {
            let by = to - from;
            let (a, b) = if by.abs() < 1e-12 {
                if from < below { (a, b) } else { return None }
            } else if by > 0.0 {
                (a, b.min((below - from) / by))
            } else {
                (a.max((below - from) / by), b)
            };
            (a <= b).then_some((a, b))
        });
        let Some((first, last)) = within else {
            return false;
        };
        // How far the underside is over the highest of the bar's surface
        // under the tool. That surface is highest at its middle, or at a slant at
        // its ridge, and falls to both sides, or is level, so along the move
        // this has one least.
        let over = |t: f64| {
            let [y, z] = [1, 2].map(|k| s.from[k] + (s.to[k] - s.from[k]) * t);
            let from_middle = y - self.across / 2.0;
            let roof = match self.slanted {
                // Its ridge, a corner of the bar, stands off the middle.
                Some(bar) => bar.roof(from_middle - r.max(0.0), from_middle + r.max(0.0)),
                None => self.shape.roof_at((from_middle.abs() - r).max(0.0)),
            };
            z + up + self.high / 2.0 - roof
        };
        least(first, last, over).1 < -SAME
    }
}

/// The shank and the neck of a tool: how far over its tip each begins, and
/// its radius, mm. The shank begins where the tool's list says the body
/// widens, or its edges end. With neither known it is taken to begin as low
/// as it can: where the edges have reached their whole width, which on a flat
/// end mill is at the tip. A neck, of which no height is known, is taken from
/// the tip.
pub(crate) fn over_the_edges(tool: &Tool) -> [Option<(&'static str, f64, f64)>; 2] {
    let begins = tool.shoulder_length.or(tool.flute_length);
    let begins = begins.or_else(|| tool.underside_height(tool.diameter / 2.0)).unwrap_or(0.0);
    [Some(("shank", begins, tool.shank_diameter / 2.0)), tool.neck_diameter.map(|wide| ("neck", 0.0, wide / 2.0))]
}

/// How wide a tool is at its widest, mm: its cutting edges, its neck or its
/// shank.
pub(crate) fn widest(tool: &Tool) -> f64 {
    tool.diameter.max(tool.shank_diameter).max(tool.neck_diameter.unwrap_or(0.0))
}
