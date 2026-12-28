//! The file of a step that turns the bar in its cuts, from the moves of it: what
//! [`super::build_lying`] is for every other step. The moves are in the frame of
//! the step as it lies when the list comes to it, whatever angle that is, as the
//! joined file and the stock take them, and turn the bar for themselves.

use super::frames::OnAxis;
use super::turned_path::{Slowest, TurnedPath};
use super::*;
use crate::axis::InFile;
use crate::turn::FileSide;

/// A step to be turned: what its moves are made with.
pub(super) struct Turned<'a> {
    project: &'a Project,
    index: usize,
    /// The material as it lies at the step, with its size.
    lying: std::borrow::Cow<'a, Project>,
    size: [f64; 3],
    side: FileSide,
    file: InFile,
}

/// What a step came to.
pub(super) struct Made {
    pub(super) tools: Vec<ProgramTool>,
    pub(super) moves: Vec<Move>,
    pub(super) slowest: Option<Slowest>,
    /// What is to be done before the file is run, besides what every file asks.
    pub(super) before: Vec<String>,
    pub(super) warnings: Vec<String>,
    pub(super) notes: Vec<String>,
    pub(super) left_standing: Vec<LeftStanding>,
    pub(super) parted: Option<Parted>,
    pub(super) means: Means,
    /// Whether every point of the moves was worked out against the part, and is to be
    /// written as it is ([`Program::as_laid`]).
    pub(super) as_laid: bool,
    /// See [`Built::bar_turns`].
    pub(super) bar_turns: Vec<f64>,
}

impl<'a> Turned<'a> {
    pub(super) fn of(project: &'a Project, index: usize) -> Result<Turned<'a>, Vec<String>> {
        let file = InFile::of(project).map_err(|why| vec![why])?.ok_or_else(|| vec![NEEDS_THE_AXIS.to_string()])?;
        let lying = crate::turn::as_it_lies(project, index);
        let size = crate::turn::lyings(project)[index].size_in(project);
        Ok(Turned { project, index, lying, size, side: FileSide::of(project, index), file })
    }

    fn step(&self) -> &'a Step {
        &self.project.steps[self.index]
    }

    /// How far from the axis the bar reaches as it turns.
    pub(super) fn sweeps(&self) -> f64 {
        self.file.sweeps()
    }

    /// An empty path of the step; the minutes it takes past `past` along the bar
    /// are counted.
    pub(super) fn path(&self, past: f64) -> Result<TurnedPath, Vec<String>> {
        let angle = self.side.angle().ok_or_else(|| vec!["Internal error: the angle the step is cut at is not known.".to_string()])?;
        Ok(TurnedPath::new(self.project, Setup::of(self.project, self.step()), &self.file, self.file.zero(self.size), angle, past))
    }

    /// The mills `ids` name with their rows for the bar's material, as every step
    /// asks for them, with what is said of them.
    #[allow(clippy::type_complexity)]
    pub(super) fn mills(&self, ids: &[String]) -> Result<(Vec<(&'a Tool, CuttingSettings)>, Vec<String>, Vec<String>), Vec<String>> {
        self.mills_of(ids, |_| (ToolKind::FlatEnd, "a flat end mill"))
    }

    /// The same, `kind` saying of each what kind it is to be, in words too.
    #[allow(clippy::type_complexity)]
    pub(super) fn mills_of(&self, ids: &[String], kind: impl Fn(&str) -> (ToolKind, &'static str)) -> Result<(Vec<(&'a Tool, CuttingSettings)>, Vec<String>, Vec<String>), Vec<String>> {
        let project = self.project;
        let mut ctx = Context {
            project,
            step: self.step(),
            material: project.cut_material(self.step(), false),
            machine: &project.machine,
            travel: None,
            // How deep a mill goes beside material is asked of the round stock.
            depth: 0.0,
            start: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            errors: Vec::new(),
            before: Vec::new(),
            warnings: Vec::new(),
            notes: Vec::new(),
            helices: Helices::default(),
            stock: None,
            counted: Vec::new(),
            laps: Vec::new(),
            tabs_given: None,
            tabs_laid: Vec::new(),
        };
        let mills: Vec<_> = ids.iter().filter_map(|id| {
            let (kind, what) = kind(id);
            ctx.tool(Some(id), kind, what)
        }).collect();
        for (tool, row) in &mills {
            for (what, value) in [("feed", row.feed), ("plunge", row.plunge), ("stepover", row.stepover)] {
                if !(value.is_finite() && value > 0.0) {
                    ctx.errors.push(format!("\"{}\" is set to a {what} of {}. It must be greater than 0.", tool.name, num(value)));
                }
            }
        }
        if ctx.errors.is_empty() { Ok((mills, ctx.warnings, ctx.notes)) } else { Err(ctx.errors) }
    }

    /// The file of what was `made`.
    pub(super) fn built(self, made: Made) -> Result<Built, Vec<String>> {
        progress::report(Stage::Paths, 0, 0);
        let (project, step, side) = (self.project, self.step(), &self.side);
        let lying = self.lying.as_ref();
        let on = OnAxis::of(lying, step, side)?.ok_or_else(|| vec![NEEDS_THE_AXIS.to_string()])?;
        let [width, height, thickness] = self.size;
        let mut program = Program {
            name: format!("{} - {}", project.name, step.name),
            origin: None,
            side: side.header(true),
            tools: made.tools,
            safe_z: on.travel,
            as_laid: if made.as_laid { vec![[0, made.moves.len()]] } else { Vec::new() },
            moves: made.moves,
        };
        project_numbers(project, &mut program);
        let places = crate::axis::Places::of(lying, self.size).map_err(|why| vec![why])?;
        let frames = on.frames(&program.moves);
        let name = part_name(Part::Pocket, &step.task);
        let (gcode, interpreted, stats, stick_out, on_axis) = finish(&program, &project.machine, name, &frames, false, places.as_ref())?;
        // One that turns the bar to angles of its own is held against its own moves.
        let between = crate::axis::turns_between(project, self.index);
        let wrong = between.then(|| crate::axis::otherwise_turned(&program.moves, &interpreted, &interpreted.segments)).flatten();
        if let Some(why) = wrong {
            return Err(vec![why]);
        }
        let mut before = side.before(false);
        before.extend(made.before);
        before.extend(stick_out.iter().filter_map(|s| s.said.clone()));
        let mut warnings = made.warnings;
        warnings.extend(crate::axis::warnings_of_the_bar(project));
        Ok(Built {
            part: Part::Pocket,
            stock: Stock { width, height, thickness, through: 0.0 },
            narrow: Vec::new(),
            cuttable: Vec::new(),
            flat_fit: None,
            frame: None,
            origin: None,
            piece: None,
            cut_width: None,
            shapes: None,
            tabs: Vec::new(),
            file_name: project_file_name(project, self.index, &side.label(&cut_label(step, Part::Pocket), true)),
            stats,
            before: crate::axis::before_run_of(&gcode, before),
            gcode,
            warnings,
            notes: made.notes,
            program,
            interpreted,
            pocket: Vec::new(),
            gone: None,
            left_standing: made.left_standing,
            parted: made.parted.into_iter().collect(),
            slowest: made.slowest.map(|slowest| slowest.share),
            bar_turns: made.bar_turns,
            means: made.means,
            stick_out,
            on_axis,
            left_between: Vec::new(),
            machine: project.machine.clone(),
        })
    }
}
