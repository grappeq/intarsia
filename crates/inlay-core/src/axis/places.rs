//! The two places no tool goes with a bar on the 4th axis, the chuck and the
//! tailstock or second chuck, and what is wrong with a file whose tool comes
//! too near one.
//!
//! Each is a cylinder about the axis ([`Place`]), as wide as the machine's
//! module says, or as the furthest corner of a chuck's jaws where those are typed
//! and reach further: the chuck from the bar's end in it outward, and in as far as
//! the bar is in the jaws; the tailstock from the bar's free end outward, as
//! wide as its body, its point not taken apart; a second chuck in its place
//! from its jaws' tips outward, which lie in from the bar's far end by what it
//! holds of the bar. They lie the same whichever side is up, in the frame a step is built in and its file is read back in:
//! X from the bar's end in the chuck, the axis through the middle of the
//! section ([`InFile::zero`]).
//!
//! Every move is held against both, rapids too, the tool as wide as its
//! widest, shank and all, from its tip up. The stretch of the bar in the
//! chuck, or in either of two, is material no step may cut, also where the
//! bar is wider than the chuck and the tool passes well over the jaws. It is cut where the tool
//! reaches below the bar's own surface ([`Shape`]), which on a round bar
//! falls away from the crown. Its neck and its shank reach into it the same,
//! though they cut nothing, and no file is given for that either. Nor is one
//! for a rapid that takes any of the tool there. No kind of step makes such a
//! rapid (`tests/rapids.rs`): it is asked of the file all the same.
//!
//! Beside these each of the three is a wall along the bar, within which
//! nothing goes at any height ([`super::wall`]). What a file is refused for is
//! said of the wall where it is passed: that line says how far off it the
//! tool's middle is to stay, which mends whatever else brings it too near
//! the same chuck. The moves a file makes at the top of Z are asked beside
//! these ([`Places::too_near_at_top`]).

use super::wall::{Reach, Wall};
use super::{far_end, said, said_kept, BarShape, FreeStretch, HousingOver, InFile, Slanted, Widest, HOLDER};
use crate::gcode::Segment;
use crate::project::Project;
use crate::stick_out::Side;
use crate::sim::{kept, least, Holder, Place, SAME};
use crate::toolpath::ProgramTool;
use crate::tools::Tool;
use crate::turn::Lying;
use crate::views::Shape;

/// What of a tool reaches into the bar in the jaws, where it is its edges on a
/// rapid: the tool is then said by its name alone.
const EDGES: &str = "edges";

/// The jaws of the chuck by the headstock, and those of a second one.
pub(crate) const JAWS: &str = "the chuck's jaws";
pub(crate) const SECOND_JAWS: &str = "the second chuck's jaws";

/// The two places of a bar as it lies with a side up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Places {
    pub(crate) chuck: Place,
    /// None where the bar's far end is on none.
    pub(crate) tailstock: Option<Place>,
    /// None where the bar's far end is in none.
    pub(crate) second_chuck: Option<Place>,
    /// How much is kept off each, mm.
    pub(crate) keep: f64,
    /// How far from the axis the bar reaches as it turns, mm.
    pub(crate) sweeps: f64,
    /// How far over the axis the holder's underside is with Z fully up, mm.
    pub(crate) top: f64,
    /// The walls of the chuck, the tailstock and the second chuck, and the
    /// collet that is kept off them beside the tool, with the housing over it,
    /// which is not: round, and as wide as its wider side.
    pub(super) walls: [Option<Wall>; 3],
    pub(super) holder: Holder,
    /// The jaws of the chuck and of a second one, stretch by stretch, for the
    /// housing over them: where they are typed it is asked of these, and of the
    /// cylinder of a chuck otherwise.
    pub(crate) housing_over: [Option<HousingOver>; 2],
    /// What of the bar the jaws hold, the chuck's and a second one's.
    held: [Option<Stretch>; 2],
    /// How wide and how high the bar lies, mm, and its shape as it lies.
    across: f64,
    high: f64,
    shape: Shape,
    /// At a slant the bar's own section, whose surface is asked in the place
    /// of the box `shape` round it.
    pub(super) slanted: Option<Slanted>,
}

/// A stretch of the bar that a chuck's jaws hold: no step cuts it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stretch {
    /// From where to where along the bar, and how long that is as it was
    /// said, mm.
    from: f64,
    to: f64,
    long: f64,
    /// Whose jaws, in words.
    jaws: &'static str,
}

/// What of a file reaches into one [`Stretch`], the first of each.
#[derive(Default, Clone, Copy)]
struct Reached<'a> {
    /// A tool whose edges cut there.
    cut: Option<&'a Tool>,
    /// What reaches in and cuts nothing: which part of which tool.
    reached: Option<(&'a str, &'a Tool)>,
}

/// The nearest a file's tools come to a place.
struct Pass<'a> {
    near: f64,
    tool: &'a Tool,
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
        if let Some(why) = far_end::unsaid(project) {
            return Err(why);
        }
        // Of a housing not known the holder would say there is none.
        if let Some(why) = super::unsaid_over_the_bit(&project.machine) {
            return Err(why.into());
        }
        // Only so much is asked here as says where the jaws reach: whether
        // they are checked is the step's to say ([`super::refusal`]).
        let jaws = super::set_on(project);
        if module.jaws.is_some() && jaws.is_none() {
            return Err(super::NO_SUCH_FACE.into());
        }
        // A chuck as wide as the furthest of it, and its jaws under the
        // housing's side that faces them.
        let whole = |wide: f64| super::sweeps_with(jaws.as_ref(), wide);
        let over = |side: Side, tips: f64, wide: f64| {
            let housing = crate::stick_out::towards(&project.machine, side)?.holder.spindle.map(|(up, reach)| (reach, up));
            Some(HousingOver::new(&jaws?, side, tips, z, wide / 2.0, housing))
        };
        let holder = crate::stick_out::round_on_axis(&project.machine).ok_or(HOLDER)?;
        let long = size[0];
        let (mut tailstock, mut second_chuck, mut in_second, mut over_second) = (None, None, None, None);
        let mut walls = [Some(Wall::chuck(in_chuck)), None, None];
        match far_end::standing(bar, &module) {
            Some((Widest::SecondChuck, wide)) => {
                let holds = bar.in_far_chuck.ok_or(super::IN_FAR_CHUCK)?;
                second_chuck = Some(place(long - holds, f64::INFINITY, whole(wide)));
                over_second = over(Side::Right, long - holds, wide);
                in_second = Some(Stretch { from: long - holds, to: long, long: holds, jaws: SECOND_JAWS });
                walls[2] = Some(Wall::second_chuck(long - holds));
            }
            Some((_, wide)) => {
                tailstock = Some(place(long, f64::INFINITY, wide));
                walls[1] = Some(Wall::tailstock(long));
            }
            None => {}
        }
        Ok(Some(Places {
            chuck: place(f64::NEG_INFINITY, in_chuck, whole(module.chuck_diameter)),
            tailstock,
            second_chuck,
            keep: module.clearance,
            sweeps: file.sweeps(),
            top: module.axis_below_top.ok_or(super::AXIS_BELOW_TOP)?,
            #[cfg(test)]
            walls: if super::tests::no_walls::left_out() { [None; 3] } else { walls },
            #[cfg(not(test))]
            walls,
            holder,
            housing_over: [over(Side::Left, in_chuck, module.chuck_diameter), over_second],
            held: [Some(Stretch { from: 0.0, to: in_chuck, long: in_chuck, jaws: JAWS }), in_second],
            across: size[1],
            high: size[2],
            shape: match bar.shape {
                BarShape::Rectangular => Shape::Rectangular { deep: size[1], thick: size[2] },
                BarShape::Round => Shape::Round { diameter: size[2] },
            },
            slanted,
        }))
    }

    /// What of the bar, `long` long, `tool` may cut from beside the walls that
    /// stand; None where none does.
    pub(crate) fn free_stretch(&self, tool: &Tool, long: f64) -> Option<FreeStretch> {
        FreeStretch::between(self.walls, Reach::of(tool, self.holder, self.keep), tool, long)
    }

    /// `span` along the bar less what of it the middle of `tool` stays off for
    /// the walls that stand.
    pub(super) fn off_the_walls(&self, span: [f64; 2], tool: &Tool) -> [f64; 2] {
        let off = Reach::of(tool, self.holder, self.keep).least();
        self.walls.iter().flatten().fold(span, |span, wall| wall.off_from(span, off))
    }

    /// The highest the bar reaches as it lies from `from` to `to` across, all
    /// counted from the axis, mm.
    pub(super) fn roof(&self, from: f64, to: f64) -> f64 {
        self.slanted.map_or_else(|| self.shape.roof_over(0.0, from, to), |bar| bar.roof(from, to))
    }

    /// What is wrong with a file, or a part of one, that makes the moves
    /// `segments` with `tools`, in words: at most one of the chuck and one of
    /// the tailstock or second chuck. Where its wall is passed that is what is
    /// said of one, and otherwise the nearest pass ([`Places::beside`]). Empty
    /// where it keeps off them.
    pub(crate) fn too_near<'a>(&self, segments: impl IntoIterator<Item = &'a Segment, IntoIter: Clone>, tools: &[ProgramTool]) -> Vec<String> {
        let segments = segments.into_iter();
        let beside = match self.beside(segments.clone(), tools) {
            Ok(beside) => beside,
            Err(why) => return vec![why],
        };
        let passed = self.walls.map(|wall| wall?.passed(segments.clone(), tools, self.holder, self.keep));
        passed.into_iter().zip(beside).filter_map(|(passed, beside)| passed.or(beside)).collect()
    }

    /// What is wrong with the moves `segments` made with `tools` where they come
    /// too near the chuck, the tailstock or the second chuck as wide and as
    /// high as they are, or into what of the bar the jaws hold: one line of
    /// each, of the nearest pass. An error where a tool is not known.
    pub(super) fn beside<'a>(&self, segments: impl IntoIterator<Item = &'a Segment>, tools: &[ProgramTool]) -> Result<[Option<String>; 3], String> {
        let places = [Some(self.chuck), self.tailstock, self.second_chuck];
        let mut nearest: [Option<Pass>; 3] = [None, None, None];
        let mut reached = [Reached::default(); 2];
        for s in segments {
            let Some(tool) = tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else {
                return Err(format!("Internal error: line {} moves with a tool the file does not name.", s.line));
            };
            let radius = widest(tool) / 2.0;
            for (place, nearest) in places.iter().zip(&mut nearest) {
                let Some(place) = place else { continue };
                let than = |nearest: &Option<Pass>| nearest.as_ref().map_or(kept(self.keep), |pass| pass.near);
                // Once it is hit nothing is nearer.
                if nearest.as_ref().is_none_or(|pass| pass.near > SAME) {
                    if let Some(near) = place.nearer(than(nearest), radius, s.from, s.to) {
                        *nearest = Some(Pass { near, tool });
                    }
                }
            }
            for (stretch, reached) in self.held.iter().zip(&mut reached) {
                let Some(stretch) = stretch else { continue };
                let edges = self.edges_in_the_jaws(stretch, s, tool);
                if reached.cut.is_none() && edges && !s.rapid {
                    reached.cut = Some(tool);
                }
                if reached.reached.is_none() {
                    let part = if edges && s.rapid { Some(EDGES) } else { self.body_in_the_jaws(stretch, s, tool) };
                    reached.reached = part.map(|part| (part, tool));
                }
            }
        }
        let [chuck, tailstock, second_chuck] = nearest;
        let ([first, second], [in_first, in_second]) = (self.held, reached);
        let first = first.and_then(|stretch| self.of_a_chuck(&stretch, in_first, chuck));
        let tailstock = tailstock.map(|pass| self.words(&pass, "the tailstock", "it"));
        let second = second.and_then(|stretch| self.of_a_chuck(&stretch, in_second, second_chuck));
        Ok([first, tailstock, second])
    }

    /// What is said of the chuck that holds `stretch`, whose jaws `chuck` is
    /// the nearest pass to.
    fn of_a_chuck(&self, stretch: &Stretch, reached: Reached, chuck: Option<Pass>) -> Option<String> {
        let hit = chuck.as_ref().is_some_and(|pass| pass.near <= SAME);
        let held = format!("the {} mm of the bar that {} hold", said(stretch.long), stretch.jaws);
        let cut = |tool: &Tool| format!("\"{}\" would cut {held}, and no step may cut there.", tool.name);
        // What the edges cut is said before what the rest reaches into. A
        // shank of a tool that names neither length may begin higher than it
        // is taken to, and is said no more surely than that.
        match (reached.cut, reached.reached) {
            (Some(tool), _) if !hit => Some(cut(tool)),
            (None, Some((part, tool))) if !hit => Some(match (part, tool.flute_length, tool.shoulder_length) {
                (EDGES, ..) => format!("\"{}\" would reach into {held}.", tool.name),
                ("shank", None, None) => format!("The shank of \"{}\" may reach into {held}: where it begins is not known. Give its flute length or shoulder length in the tool list.", tool.name),
                _ => format!("The {part} of \"{}\" would reach into {held}.", tool.name),
            }),
            _ => chuck.map(|pass| self.words(&pass, stretch.jaws, "them")),
        }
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
        format!("\"{name}\" passes {near} mm from {what}, and {keep} mm are kept off {it}.")
    }

    /// Whether the move `s` takes the edges of `tool` below the bar's own
    /// surface in `stretch`, where a chuck holds it: they are taken as wide
    /// all the way down as they are at the top of the bar, which errs to the safe side by
    /// less than their width. On a rapid too, which cuts nothing it is meant to.
    fn edges_in_the_jaws(&self, stretch: &Stretch, s: &Segment, tool: &Tool) -> bool {
        let deepest = -s.from[2].min(s.to[2]);
        deepest > SAME && self.reaches_the_held(stretch, s, 0.0, tool.profile().radius_at(deepest) - SAME)
    }

    /// The part of `tool` over its edges, its shank or its neck, that the move
    /// `s` takes below the bar's own surface where a chuck holds it, from
    /// where it begins. It is wider than the edges on many a bit, and reaches
    /// back over the jaws' stretch where they are clear of it.
    fn body_in_the_jaws(&self, stretch: &Stretch, s: &Segment, tool: &Tool) -> Option<&'static str> {
        if -s.from[2].min(s.to[2]) <= SAME {
            return None;
        }
        over_the_edges(tool).into_iter().flatten().find(|(_, up, r)| self.reaches_the_held(stretch, s, *up, r - SAME)).map(|(part, ..)| part)
    }

    /// Whether a cylinder `r` in radius, its underside `up` over the tip,
    /// goes below the bar's surface in `stretch` on the move `s`.
    fn reaches_the_held(&self, stretch: &Stretch, s: &Segment, up: f64, r: f64) -> bool {
        if stretch.long <= SAME {
            return false;
        }
        // The stretch of the move, from 0 to 1, that is within every bound:
        // over the stretch, past neither of its ends: none of the bar is before
        // X 0, nor past its far end.
        let bounds = [
            (s.from[0], s.to[0], stretch.to + r),
            (-s.from[0], -s.to[0], r - stretch.from),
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
