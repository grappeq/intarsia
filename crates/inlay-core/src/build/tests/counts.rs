//! Each kind of step that turns the bar through each way of not counting as cut, and what
//! the steps beside it in the list say then. The rule is in `build/counts.rs`. A new way of
//! failing is a row of [`Way`] and of the table at the end.

use super::driven::{barrel, covers, cuts, hole_of, holed_at, out, two, ON_A_NECK};
use super::driven_stems::{into, THICK};
use super::lathe_roughed::BAR;
use super::refused_by_moves::with_mills;
use super::turning_tasks::{lathe, part_off, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::build::counts::{counts_as_cut, in_the_stock};
use crate::lathe::tests::shapes::turned;
use crate::sim::{ProblemKind, SimProblem};
use crate::timeline::{timeline_given, Cache, Timeline};

/// How the step fails, or not.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Sound,
    /// Nothing is wrong with it but that the lock holds it back, where it holds any.
    HeldBack,
    Suppressed,
    /// No mill.
    BeforeItsMoves,
    /// A mill too short to be held.
    ByItsMoves,
    /// Found only as the list cuts the stock with it.
    InTheSimulation,
    InternalError,
}

impl Way {
    fn counts(self) -> bool {
        matches!(self, Way::Sound | Way::HeldBack)
    }

    /// Whether the stock is cut with it.
    fn cuts_the_stock(self) -> bool {
        self.counts() || self == Way::InTheSimulation
    }

    /// Whether it is known to fail before the list cuts the stock.
    fn is_known_first(self) -> bool {
        matches!(self, Way::Suppressed | Way::BeforeItsMoves | Way::ByItsMoves)
    }

    /// `step`, called "it", so that it fails or not.
    fn of(self, step: Step) -> Step {
        let mut step = Step { id: "it".into(), name: "it".into(), suppressed: self == Way::Suppressed, ..step };
        let tool = match self {
            Way::BeforeItsMoves => None,
            Way::ByItsMoves => Some("short".to_string()),
            _ => return step,
        };
        match &mut step.task {
            Task::Lathe(task) => task.clearing_tool_ids = tool.into_iter().collect(),
            Task::PartOff(task) => task.tool_id = tool,
            _ => unreachable!(),
        }
        step
    }

    /// The list of `scene`, whose step "it" went so.
    fn list(self, scene: &Scene) -> Timeline {
        let index = scene.p.steps.iter().position(|step| step.id == "it").unwrap();
        let mut cache = Cache::default();
        let mut t = timeline_given(&scene.p, &mut cache, None, &scene.parts).unwrap();
        if self == Way::InternalError && index > 0 {
            return self.stopped(scene, index, t);
        }
        match self {
            Way::InTheSimulation => cache.kept_of(&scene.p, &scene.parts, index).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted")),
            Way::InternalError => cache.no_angle_said("it"),
            _ => {}
        }
        if matches!(self, Way::InTheSimulation | Way::InternalError) {
            t = timeline_given(&scene.p, &mut cache, None, &scene.parts).unwrap();
        }
        let went = &t.steps[index];
        assert_eq!((counts_as_cut(went), in_the_stock(went)), (self.counts(), self.cuts_the_stock()), "{:?} {:?}", went.errors, went.problems);
        if self == Way::HeldBack && !crate::axis::TURNING_CUTS_GIVEN_OUT {
            let built = went.part.as_deref().unwrap().as_ref().unwrap();
            assert!(crate::axis::not_given_out(&built.gcode).is_some());
        }
        t
    }

    /// The list `t` with its step `index` stopped by an internal error. A file with a turning
    /// step above that one says an angle for it too, so none can be made to happen: the steps
    /// beside it are told of it as the list tells them.
    fn stopped(self, scene: &Scene, index: usize, mut t: Timeline) -> Timeline {
        t.steps[index].errors.push("Internal error: planted".into());
        assert!(!counts_as_cut(&t.steps[index]) && !in_the_stock(&t.steps[index]));
        for at in (0..t.steps.len()).filter(|at| *at != index) {
            let Some(Ok(built)) = t.steps[at].part.as_deref() else { continue };
            if let Some(told) = crate::build::below_not_run(&scene.p, at, built, &scene.parts, &[index]) {
                t.steps[at].part = Some(std::rc::Rc::new(Ok(told)));
            }
        }
        t.files.iter_mut().for_each(|file| file.built = None);
        t
    }

    /// What the last step of the list says of `what`, or why it is refused, and whether it says
    /// that it was checked as if "it" had been cut.
    fn last(self, scene: &Scene, what: &str) -> Result<Vec<String>, Vec<String>> {
        let t = self.list(scene);
        let built = t.steps.last().unwrap().part.as_deref().unwrap().as_ref().map_err(Clone::clone)?;
        let as_if = built.warnings.iter().filter(|line| line.starts_with("\"it\"") && line.contains("this step was checked as if")).count();
        assert_eq!(as_if, usize::from(self.cuts_the_stock() && !self.counts()), "{:?}", built.warnings);
        Ok(built.warnings.iter().filter(|line| line.contains(what)).cloned().collect())
    }
}

/// `line` where it `is` said.
fn said(is: bool, line: String) -> Result<Vec<String>, Vec<String>> {
    Ok(is.then_some(line).into_iter().collect())
}

/// On a bar held at both ends, with a hole at `x` below it.
fn with_a_hole(steps: Vec<Step>, x: f64) -> Scene {
    holed_at(with_mills(two(Far::Tailstock, steps.into_iter().chain([hole_of(5.8)]).collect())), [x, 7.0])
}

fn of_a_profile(way: Way) {
    let it = || way.of(lathe("it", |_| ()));
    // Its neck, into it and past it, and its stem.
    assert_eq!(way.last(&with_a_hole(vec![it()], 37.0), " the neck that "), said(false, String::new()), "clear of the neck");
    let deep = |x: f64, what: &str| {
        let mut scene = with_a_hole(vec![it()], x);
        *scene.p.steps.last_mut().unwrap() = hole_of(13.0);
        way.last(&scene, what)
    };
    assert_eq!(deep(37.0, " the neck that "), said(way.counts(), cuts("into", "it", "2")));
    assert_eq!(deep(50.0, " the neck that "), said(way.counts(), cuts("past", "it", "2")));
    assert_eq!(deep(18.4, " the stem that "), said(way.counts(), into("it", THICK)));
    // Beside another of the same part with a thicker neck, that one is named without it.
    let mut scene = with_a_hole(vec![it(), lathe("other", |task| task.neck = 4.0)], 37.0);
    *scene.p.steps.last_mut().unwrap() = hole_of(13.0);
    let named = way.last(&scene, " the neck that ").unwrap();
    // The other is found too thin where the stock was cut with the thinner, and is not counted.
    let other = !way.cuts_the_stock();
    let of_two = if way.counts() { vec![cuts("into", "it", "2")] } else if other { vec![cuts("into", "other", "4")] } else { vec![] };
    assert_eq!(named, of_two);
    // The bar past its part, which it turned away, and the thin bar beside a part.
    let free = |part: &[[f64; 2]], steps: Vec<Step>| with_mills(Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&turned(part, 48), 20.0, [0.0; 2])).steps(steps);
    let bar = free(&[[0.0, 5.0], [15.0, 5.0]], vec![it(), part_off("x", |_| ())]);
    assert_eq!(way.last(&bar, " sticks out ").unwrap().len(), usize::from(!way.counts()));
    let thin = [[0.0, 5.0], [2.0, 5.0], [2.0, 2.0], [12.0, 2.0], [12.0, 5.0], [15.0, 5.0]];
    let beside = Scene::bar_of(BarShape::Round, Far::Free, [66.0, 14.0]).with(&turned(&thin, 48), 20.0, [0.0; 2]).with(&turned(&[[0.0, 5.0], [15.0, 5.0]], 48), 45.0, [0.0; 2]);
    let first = way.of(lathe("it", |task| task.to = Some(13.0)));
    let beside = with_mills(beside).steps(vec![first, lathe("x", |task| task.model = 2)]);
    assert_eq!(way.last(&beside, " sticks out "), said(way.counts(), out("\"part2.step\"", "38", "4")));
    // A neck thicker than the stem it leaves is refused only where that is known to be there.
    let wide = free(&[[0.0, 5.0], [15.0, 5.0]], vec![it(), part_off("x", |task| task.neck = 6.0)]);
    assert_eq!(way.last(&wide, "never said").is_err(), !way.is_known_first());
}

fn of_a_parting_off(way: Way) {
    let profile = || lathe("turned", |_| ());
    let it = || way.of(part_off("it", |_| ()));
    // The stem that the profile leaves is all that drives the part until it is parted off.
    assert_eq!(way.last(&with_a_hole(vec![profile(), it()], 18.4), " the stem that "), said(!way.counts(), into("turned", THICK)));
    // Past its slot a step is refused where it may have been cut as that step was built.
    let past = way.last(&with_a_hole(vec![it()], 50.0), "never said");
    assert_eq!(past, if way.is_known_first() { Ok(Vec::new()) } else { Err(vec![ON_A_NECK.replace("off", "it")]) });
    // A profile past the slot turned its part where it was not refused for it.
    let bar = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&turned(&[[0.0, 5.0], [10.0, 5.0]], 48), 20.0, [0.0; 2]).with(&turned(&[[0.0, 5.0], [10.0, 5.0]], 48), 45.0, [0.0; 2]);
    let bar = with_mills(bar).steps(vec![way.of(part_off("it", |task| task.model = 1)), lathe("past", |task| task.model = 2)]);
    assert_eq!(way.last(&bar, "never said").is_ok(), way.is_known_first());
    // The neck of the profile above it covers the part, unless it is cleared; and how the
    // part hangs is told only of one that counts.
    let wide = Scene::bar_of(BarShape::Round, Far::Free, [54.0, 14.0]).with(&turned(&barrel(), 90), 16.0, [0.0; 2]);
    let wide = with_mills(wide).steps(vec![lathe("turned", |task| task.neck = 8.0), it()]);
    let t = way.list(&wide);
    let own = t.steps[0].part.as_deref().unwrap().as_ref().unwrap();
    assert_eq!(covers(&own.warnings).len(), usize::from(!way.counts()), "{:?}", own.warnings);
    let parted = t.files.iter().filter_map(|file| file.built.as_ref()).map(|built| built.parted.len()).sum::<usize>();
    assert_eq!(parted, usize::from(way.counts()));
}

macro_rules! each_way {
    ($($name:ident: $way:ident,)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn a_lathe_profile() {
                of_a_profile(Way::$way);
            }

            #[test]
            fn a_parting_off() {
                of_a_parting_off(Way::$way);
            }
        }
    )*};
}

each_way! {
    sound: Sound,
    held_back: HeldBack,
    suppressed: Suppressed,
    refused_before_its_moves: BeforeItsMoves,
    refused_by_its_moves: ByItsMoves,
    found_by_the_simulation: InTheSimulation,
    stopped_by_an_internal_error: InternalError,
}
