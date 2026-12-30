use super::*;

/// A part of flat steps, `size` wide and deep: over each box `[x0, y0,
/// x1, y1]` its height is the last one given for it. Caps alone, as the
/// parts beside it are made.
pub(super) fn part_of_steps(size: [f64; 2], steps: &[([f64; 4], f64)]) -> Vec<crate::model::Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let cuts = |axis: usize| {
        let mut at: Vec<f64> = steps.iter().flat_map(|(b, _)| [b[axis], b[axis + 2]]).collect();
        at.sort_by(f64::total_cmp);
        at.dedup();
        at
    };
    let (xs, ys) = (cuts(0), cuts(1));
    let mut part = cap_down(&rect(0.0, 0.0, size[0], size[1]), 0.0);
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            let (mx, my) = ((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0);
            let over = |b: &[f64; 4]| b[0] < mx && mx < b[2] && b[1] < my && my < b[3];
            if let Some((_, z)) = steps.iter().rev().find(|(b, _)| over(b)) {
                part.extend(cap(&rect(x[0], y[0], x[1], y[1]), *z));
            }
        }
    }
    part
}

/// The height of a level's floor, and the start and the end typed for it.
pub(super) type Ends = (f64, Option<f64>, Option<f64>);

/// A part with pockets one inside another at (20, 20) in a stock 100 mm
/// square, and what to ask of the steps that clear them.
pub(super) struct Nested {
    pub(super) p: Project,
    pub(super) found: Vec<crate::features::Found>,
    pub(super) outline: u32,
    pub(super) maps: crate::against::Maps,
}

/// What became of a list of steps.
pub(super) struct Went {
    pub(super) list: crate::timeline::Timeline,
}

impl Nested {
    pub(super) fn of(part: &[crate::model::Triangle], thickness: f64) -> Nested {
        use crate::against::{Grid, Maps, ModelMap};
        let (p, found) = with_features(part, placing(0.0, [20.0, 20.0]), thickness);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        let mut maps = Maps::default();
        let placed = &p.design.as_ref().unwrap().models[0];
        maps.keep(ModelMap::new(part, placed, Grid::of(&p).unwrap(), thickness).unwrap()).unwrap();
        Nested { p, found, outline, maps }
    }

    /// The keys of the levels whose floor is `floor` high, in the order
    /// the outline has them.
    pub(super) fn keys(&self, floor: f64) -> Vec<String> {
        let areas = &self.found[(self.outline - 100) as usize].feature.areas;
        let keys: Vec<String> = areas.iter().filter(|a| (a.floor - floor).abs() < 1e-6).map(|a| a.key.clone()).collect();
        assert!(!keys.is_empty(), "no level at {floor}: {areas:#?}");
        keys
    }

    /// The key of the level whose floor is `floor` high and that lies at
    /// `at`.
    fn key_at(&self, floor: f64, at: [f64; 2]) -> String {
        let areas = &self.found[(self.outline - 100) as usize].feature.areas;
        areas.iter().find(|a| (a.floor - floor).abs() < 1e-6 && a.region().contains(at)).unwrap().key.clone()
    }

    /// A pocket on the outline, with no margin, that clears the levels
    /// with their floors at these heights, all of them where none is
    /// named, with ends typed for some.
    pub(super) fn pocket(&self, id: &str, floors: &[f64], typed: &[Ends]) -> Step {
        let mut step = tied_pocket(id, vec![self.outline], &["t-endmill"]);
        let tie = step.from_model.as_mut().unwrap();
        tie.margin = 0.0;
        if !floors.is_empty() {
            tie.levels = [(self.outline, floors.iter().flat_map(|f| self.keys(*f)).collect())].into();
        }
        for &(floor, start, depth) in typed {
            for key in self.keys(floor) {
                tie.level_cuts.entry(self.outline).or_default().insert(key, crate::project::LevelEnds { start, depth });
            }
        }
        step
    }

    /// Takes the stock through the steps, every one of which can be
    /// made, and reads the project back from its file: what is saved is
    /// what is cut.
    pub(super) fn run(&mut self, steps: Vec<Step>) -> Went {
        self.p.steps = steps;
        self.p.validate().unwrap();
        let read = crate::project::project_from_file_json(&crate::project::project_to_file_json(&self.p)).unwrap();
        let ties = |p: &Project| p.steps.iter().map(|s| s.from_model.clone()).collect::<Vec<_>>();
        assert_eq!(ties(&read), ties(&self.p));
        let list = crate::timeline::timeline_with(&self.p, &mut crate::timeline::Cache::default(), Some(&self.maps)).unwrap();
        for step in &list.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        }
        Went { list }
    }

    /// [`Nested::run`], with no fast move into standing material, nor
    /// any other problem.
    pub(super) fn safe(&mut self, steps: Vec<Step>) -> Went {
        let went = self.run(steps);
        for step in &went.list.steps {
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        went
    }

    /// What step `id` cuts of shape `shape`.
    pub(super) fn cut(&self, id: &str, shape: u32) -> crate::heights::ShapeCut {
        let step = self.p.steps.iter().find(|s| s.id == id).unwrap();
        crate::heights::shape_cuts(&self.p, step).unwrap().into_iter().find(|c| c.shape == shape).unwrap()
    }

    /// From where to where step `id` cuts each level of the outline it
    /// clears, with whether there is nothing to cut. Not the part's top
    /// where it is as high as the stock, which is a level of no depth.
    pub(super) fn levels(&self, id: &str) -> Vec<(f64, f64, bool)> {
        let levels = self.cut(id, self.outline).levels;
        let round = |v: f64| (v * 1e6).round() / 1e6;
        levels.iter().filter(|l| l.depth > 0.0).map(|l| (round(l.start), round(l.depth), l.nothing_to_cut.is_some())).collect()
    }

    /// What step `id` says of the levels with nothing left to cut.
    pub(super) fn nothing(&self, id: &str) -> Vec<String> {
        self.cut(id, self.outline).levels.iter().filter(|l| l.depth > 0.0).filter_map(|l| l.nothing_to_cut.clone()).collect()
    }
}

impl Went {
    /// How deep the stock is cut at these points at the end of the list,
    /// mm below its surface, to the thousandth. Not a number where
    /// nothing of it is left.
    pub(super) fn deep(&self, at: &[[f64; 2]]) -> Vec<f64> {
        let last = self.list.snapshots.last().unwrap();
        at.iter()
            .map(|q| {
                let (ix, iy) = ((q[0] / self.list.cell) as usize, (q[1] / self.list.cell) as usize);
                (-last.heights[iy * self.list.nx + ix] as f64 * 1000.0).round() / 1000.0 + 0.0
            })
            .collect()
    }

    /// Whether the list says the steps cut into the part.
    fn into_the_part(&self) -> bool {
        self.list.models[0].tied.is_some()
    }

    pub(super) fn step(&self, id: &str) -> &crate::timeline::StepRun {
        self.list.steps.iter().find(|s| s.step_id == id).unwrap()
    }

    /// What the files of step `id` say as they are made.
    fn said(&self, id: &str) -> &[String] {
        &self.step(id).part.as_ref().unwrap().as_ref().as_ref().unwrap().warnings
    }

    pub(super) fn fast_into_wood(&self, id: &str) -> bool {
        self.step(id).problems.iter().any(|p| p.message.contains("rapid"))
    }
}

/// An inlay without shapes, whose plug cannot be made, and its glue-up,
/// which cannot be done then.
pub(super) fn not_glued(like: &Step) -> [Step; 2] {
    let bare = |id: &str, task: Task| Step {
        id: id.into(),
        name: id.into(),
        region_ids: Vec::new(),
        from_model: None,
        task,
        ..like.clone()
    };
    [bare("inlay", vcarve_project(true).steps[0].task.clone()), bare("glue", Task::Glue { inlay_id: "inlay".into() })]
}

pub(super) fn left_out(mut step: Step) -> Step {
    step.suppressed = true;
    step
}

/// Three pockets one inside another, 3, 6 and 9 mm deep in a part as
/// high as its stock, and a point in each of them, outermost first, with
/// one beside them on the part's top.
pub(super) fn three_deep() -> (Nested, [[f64; 2]; 4]) {
    (Nested::of(&three_nested_pockets(), 12.0), [[27.5, 40.0], [32.5, 40.0], [45.0, 40.0], [22.5, 40.0]])
}

/// A part with an L-shaped pocket 3 mm deep and one 6 mm deep in it: the outer level by step
/// "a", the inner by step "b". The project, the outline's id and the outer level's key.
pub(crate) fn a_level_in_an_l() -> (Project, u32, String) {
    let l = [([0.0, 0.0, 60.0, 50.0], 12.0), ([6.0, 6.0, 54.0, 22.0], 9.0), ([6.0, 6.0, 26.0, 44.0], 9.0), ([10.0, 10.0, 22.0, 38.0], 6.0)];
    let mut n = Nested::of(&part_of_steps([60.0, 50.0], &l), 12.0);
    n.p.steps = vec![n.pocket("a", &[9.0], &[]), n.pocket("b", &[6.0], &[])];
    let [outer] = &n.keys(9.0)[..] else { panic!("one outer level") };
    (n.p.clone(), n.outline, outer.clone())
}

/// Cases 1 and 2 of "One pocket inside another" in the plan for depths:
/// the part's numbers. Each level starts at the floor of the one it lies
/// in, where that is cleared too, else of the one round that, and at the
/// surface where none is. If
/// this fails, a level is cut from below the wood that stands over it, or
/// a pocket picked for one level goes deeper or wider than it.
#[test]
fn levels_one_inside_another_are_cleared_outer_first_and_each_alone_from_the_surface() {
    let (mut n, at) = three_deep();
    let went = n.safe(vec![n.pocket("p", &[], &[])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 6.0, false), (6.0, 9.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 9.0, 0.0]);
    assert!(!went.into_the_part());
    // Outer first; the walls are gone round after it.
    let built = went.step("p").part.as_ref().unwrap().as_ref().as_ref().unwrap();
    let on_a_floor = |z: &f64| [-3.0, -6.0, -9.0].iter().any(|f| (f - z).abs() < 1e-6);
    let mut floors: Vec<f64> = ends(built).iter().map(|q| q[2].round()).zip(ends(built)).filter(|(_, q)| on_a_floor(&q[2])).map(|f| f.0).collect();
    floors.dedup();
    assert_eq!(floors[..3], [-3.0, -6.0, -9.0], "{floors:?}");

    for (floors, levels, deep) in [
        (&[9.0, 6.0][..], vec![(0.0, 3.0, false), (3.0, 6.0, false)], [3.0, 6.0, 6.0, 0.0]),
        // The outer alone.
        (&[9.0], vec![(0.0, 3.0, false)], [3.0, 3.0, 3.0, 0.0]),
        // An inner alone, from the surface.
        (&[6.0], vec![(0.0, 6.0, false)], [0.0, 6.0, 6.0, 0.0]),
        (&[3.0], vec![(0.0, 9.0, false)], [0.0, 0.0, 9.0, 0.0]),
        // The one between them left standing: the innermost starts on the
        // outermost's floor, which took the wood over the one between too.
        (&[9.0, 3.0], vec![(0.0, 3.0, false), (3.0, 9.0, false)], [3.0, 3.0, 9.0, 0.0]),
    ] {
        let went = n.safe(vec![n.pocket("p", floors, &[])]);
        assert_eq!(n.levels("p"), levels, "{floors:?}");
        assert_eq!(went.deep(&at), deep, "{floors:?}");
        assert!(!went.into_the_part(), "{floors:?}");
    }
}

/// Cases 3 and 4: an outer level typed shallower or deeper than the part
/// has it. The inner starts on what is left standing there; of one the
/// outer takes all away, nothing is left, and that is said. If this fails,
/// the inner's tool comes fast down into the wood left over it, or the
/// step does not say that the inner pocket is gone.
#[test]
fn an_outer_level_typed_shallower_or_deeper_moves_the_start_of_the_one_in_it() {
    let (mut n, at) = three_deep();
    let taken = |level: &str, to: f64| format!("Level {level} mm deep) has nothing left to cut: level A round it is cleared to {to} mm.");
    for (typed, levels, deep, nothing) in [
        // Shallower: what is left stands over the inner.
        (2.0, [(0.0, 2.0, false), (2.0, 6.0, false), (6.0, 9.0, false)], [2.0, 6.0, 9.0, 0.0], vec![]),
        (0.4, [(0.0, 0.4, false), (0.4, 6.0, false), (6.0, 9.0, false)], [0.4, 6.0, 9.0, 0.0], vec![]),
        // Deeper, short of the inner's floor: it starts there.
        (4.0, [(0.0, 4.0, false), (4.0, 6.0, false), (6.0, 9.0, false)], [4.0, 6.0, 9.0, 0.0], vec![]),
        // At its floor, and below it.
        (6.0, [(0.0, 6.0, false), (3.0, 6.0, true), (6.0, 9.0, false)], [6.0, 6.0, 9.0, 0.0], vec![taken("B (6", 6.0)]),
        (7.0, [(0.0, 7.0, false), (3.0, 6.0, true), (7.0, 9.0, false)], [7.0, 7.0, 9.0, 0.0], vec![taken("B (6", 7.0)]),
        (
            9.5,
            [(0.0, 9.5, false), (3.0, 6.0, true), (6.0, 9.0, true)],
            [9.5, 9.5, 9.5, 0.0],
            vec![taken("B (6", 9.5), taken("C (9", 9.5)],
        ),
    ] {
        let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(typed))])]);
        assert_eq!(n.levels("p"), levels, "{typed}");
        assert_eq!(went.deep(&at), deep, "{typed}");
        assert_eq!(n.nothing("p"), nothing, "{typed}");
        // Cut into the part where it is deeper than that, and said.
        assert_eq!(went.into_the_part(), typed > 3.0, "{typed}");
        let said = went.said("p");
        assert_eq!(said.iter().filter(|w| w.contains("nothing left to cut")).count(), nothing.len(), "{typed}: {said:?}");
        for why in &nothing {
            assert!(said.contains(&format!("{why} It is left out.")), "{typed}: {said:?}");
        }
    }
    // The one between them short: the innermost starts on it, and the
    // outermost is none of its matter.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(4.5))])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 4.5, false), (4.5, 9.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 4.5, 9.0, 0.0]);
    // Right through the stock, the two in it gone by it.
    let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(12.2))])]);
    assert_eq!(n.levels("p").iter().map(|l| l.2).collect::<Vec<_>>(), [false, true, true]);
    let deep = went.deep(&at);
    assert!(deep[..3].iter().all(|d| d.is_nan() || *d >= 12.0) && deep[3] == 0.0, "{deep:?}");
}

/// An inner level typed right through, and one that starts deeper beside
/// a through one: the through cut does not wait till last, where its own
/// wood would stand in the way of the one in it.
#[test]
fn a_level_typed_right_through_is_cut_before_the_one_in_it() {
    let (mut n, at) = three_deep();
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(12.2)), (3.0, Some(6.0), Some(12.5))])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 12.2, false), (6.0, 12.5, false)]);
    let deep = went.deep(&at);
    assert!(deep[0] == 3.0 && deep[1..3].iter().all(|d| d.is_nan() || *d >= 12.0), "{deep:?}");
}

/// Cases 5 and 6: an inner level typed to end above the outer's floor
/// has nothing to cut; one typed to start above that floor cuts air
/// first; one typed to start below it has wood over it, which the fast
/// move down goes into, and the list says so, unless the wood is gone.
/// If this fails, a start typed is not where the cut starts, or wood over
/// it is not told of.
#[test]
fn an_inner_level_typed_to_start_or_end_off_the_outers_floor_is_cut_as_typed() {
    let (mut n, at) = three_deep();
    let two = [9.0, 6.0];
    // Ends above the outer's floor, at it, and below it.
    for (typed, nothing) in [(2.0, true), (3.0, true), (3.5, false)] {
        let went = n.safe(vec![n.pocket("p", &two, &[(6.0, None, Some(typed))])]);
        assert_eq!(n.levels("p")[1].2, nothing, "{typed}");
        assert_eq!(went.deep(&at), [3.0, typed.max(3.0), typed.max(3.0), 0.0], "{typed}");
        assert_eq!(went.said("p").iter().any(|w| w.contains("It is left out.")), nothing, "{typed}");
        assert!(!went.into_the_part());
    }
    // Typed so with the innermost cleared too: that starts no lower than
    // what is really left there.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(2.0))])]);
    assert_eq!(went.deep(&at), [3.0, 3.0, 9.0, 0.0]);
    assert!(n.levels("p")[2].0 <= 3.0);
    // Typed to start where it ends: left out, and the innermost starts on
    // the outermost's floor, as with a level not picked.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, Some(6.0), None)])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (6.0, 6.0, true), (3.0, 9.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 3.0, 9.0, 0.0]);

    // Starts above the outer's floor: air, and the same cut.
    for start in [0.0, 1.0, 3.0] {
        let went = n.safe(vec![n.pocket("p", &two, &[(6.0, Some(start), None)])]);
        assert_eq!(n.levels("p"), [(0.0, 3.0, false), (start, 6.0, false)]);
        assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0], "{start}");
    }
    // Below it: 2 mm of wood over the start. Made as typed, and said.
    let deeper = n.pocket("p", &two, &[(6.0, Some(5.0), None)]);
    let went = n.run(vec![deeper.clone()]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (5.0, 6.0, false)]);
    assert!(went.fast_into_wood("p"), "{:?}", went.step("p").problems);
    // The wood gone first, by another step: none of it.
    let first = n.pocket("first", &two, &[(6.0, None, Some(5.0))]);
    let went = n.safe(vec![first, deeper]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    // Or by the level round it, typed as deep in the same step.
    let went = n.safe(vec![n.pocket("p", &two, &[(9.0, None, Some(5.0)), (6.0, Some(5.0), None)])]);
    assert_eq!(went.deep(&at), [5.0, 6.0, 6.0, 0.0]);
}

/// Case 7: the outer level and the inner in two steps, either one first,
/// with the first one left out of the files, and with the outer typed.
/// If this fails, the inner's tool comes fast down into wood the outer's
/// step was to take away and did not.
#[test]
fn two_levels_in_two_steps_are_safe_in_either_order_and_with_the_first_left_out() {
    let (mut n, at) = three_deep();
    let inner = n.pocket("inner", &[6.0], &[]);
    // What the outer is typed to, where the inner starts after it, and
    // how deep the outer is at the end.
    for (typed, starts, deep) in [(None, 3.0, 3.0), (Some(2.0), 2.0, 2.0), (Some(5.0), 5.0, 5.0), (Some(7.0), 3.0, 7.0)] {
        let ends = typed.map(|depth| (9.0, None, Some(depth)));
        let outer = n.pocket("outer", &[9.0], ends.as_slice());
        let both: [f64; 2] = [deep, f64::max(deep, 6.0)];
        let went = n.safe(vec![outer.clone(), inner.clone()]);
        assert_eq!(n.levels("inner"), [(starts, 6.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at)[..2], both, "{typed:?}");
        // The inner first: from the surface; the outer after it.
        let went = n.safe(vec![inner.clone(), outer.clone()]);
        assert_eq!(n.levels("inner"), [(0.0, 6.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at)[..2], both, "{typed:?}");
        // The outer left out: from the surface, and the outer uncut.
        let went = n.safe(vec![left_out(outer.clone()), inner.clone()]);
        assert_eq!(n.levels("inner"), [(0.0, 6.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [0.0, 6.0, 6.0, 0.0], "{typed:?}");
        // The inner left out.
        let went = n.safe(vec![left_out(inner.clone()), outer]);
        assert_eq!(went.deep(&at)[..2], [deep; 2], "{typed:?}");
    }
    // The outer typed to start below the surface, the wood over that
    // gone by a step before it.
    let first = n.pocket("first", &[9.0], &[(9.0, None, Some(1.0))]);
    let outer = n.pocket("outer", &[9.0], &[(9.0, Some(1.0), Some(2.5))]);
    let went = n.safe(vec![first, outer, inner.clone()]);
    assert_eq!(went.deep(&at)[..2], [2.5, 6.0]);
    // Nothing of the outer is cut, as typed: the inner is none the wiser
    // and starts at the surface.
    n.p.steps = vec![n.pocket("outer", &[9.0], &[(9.0, Some(3.0), None)]), inner];
    assert_eq!(n.levels("inner"), [(0.0, 6.0, false)]);
    // The inner typed to start at the outer's floor: where the outer is
    // not cleared first, there is wood over it, and that is told of.
    let inner = n.pocket("inner", &[6.0], &[(6.0, Some(3.0), Some(5.5))]);
    let outer = n.pocket("outer", &[9.0], &[]);
    let went = n.safe(vec![outer.clone(), inner.clone()]);
    assert_eq!(went.deep(&at)[..2], [3.0, 5.5]);
    assert!(n.run(vec![inner.clone(), outer.clone()]).fast_into_wood("inner"));
    assert!(n.run(vec![left_out(outer), inner]).fast_into_wood("inner"));
}

/// Case 9: two pockets in one, round an island. What is typed for one of
/// the two is its alone, and what is typed for the one round them holds
/// for both; the island stands. If this fails, a level typed moves
/// another, or an island is cut away.
#[test]
fn two_pockets_in_one_round_an_island_are_cut_each_as_typed() {
    let part = part_of_steps(
        [50.0, 40.0],
        &[
            ([0.0, 0.0, 50.0, 40.0], 12.0),
            ([5.0, 5.0, 45.0, 35.0], 9.0),
            ([8.0, 10.0, 18.0, 30.0], 5.0),
            ([32.0, 10.0, 42.0, 30.0], 5.0),
            ([22.0, 15.0, 28.0, 25.0], 12.0),
        ],
    );
    let mut n = Nested::of(&part, 12.0);
    // The floor round them, the left one, the right one, the island.
    let at = [[45.0, 29.0], [33.0, 40.0], [57.0, 40.0], [45.0, 40.0]];
    let went = n.safe(vec![n.pocket("p", &[], &[])]);
    assert_eq!(n.levels("p"), [(0.0, 3.0, false), (3.0, 7.0, false), (3.0, 7.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 7.0, 7.0, 0.0]);

    // The floor round them 1 mm short: both start on it.
    let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(2.0))])]);
    assert_eq!(n.levels("p"), [(0.0, 2.0, false), (2.0, 7.0, false), (2.0, 7.0, false)]);
    assert_eq!(went.deep(&at), [2.0, 7.0, 7.0, 0.0]);
    assert!(!went.into_the_part());
    // 8 mm deep: both are gone by it, and the island is not.
    let went = n.safe(vec![n.pocket("p", &[], &[(9.0, None, Some(8.0))])]);
    assert_eq!(n.nothing("p").len(), 2);
    assert_eq!(went.deep(&at), [8.0, 8.0, 8.0, 0.0]);
    // One of the two alone, typed.
    let mut step = n.pocket("p", &[], &[]);
    let ends = crate::project::LevelEnds { start: Some(1.0), depth: Some(4.0) };
    step.from_model.as_mut().unwrap().level_cuts = [(n.outline, [(n.key_at(5.0, at[1]), ends)].into())].into();
    let went = n.safe(vec![step]);
    assert_eq!(went.deep(&at), [3.0, 4.0, 7.0, 0.0]);
    let mut levels = n.levels("p");
    levels.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(levels, [(0.0, 3.0, false), (1.0, 4.0, false), (3.0, 7.0, false)]);
}

/// Case 9, an inner pocket that runs out to the part's side, and so the
/// one round it: with a margin, the waste beside the part is cleared as
/// deep as the levels beside it are really cut. If this fails, the ring
/// round the part is cut deeper than any level, or leaves wood standing
/// where the tool comes in.
#[test]
fn a_level_open_to_the_side_takes_the_ring_round_the_part_as_deep_as_it_is_cut() {
    let part = part_of_steps(
        [50.0, 40.0],
        &[([0.0, 0.0, 50.0, 40.0], 12.0), ([10.0, 5.0, 50.0, 35.0], 9.0), ([20.0, 12.0, 50.0, 28.0], 5.0)],
    );
    let mut n = Nested::of(&part, 12.0);
    // The outer, the inner, and the waste beside the part by the inner.
    let at = [[40.0, 28.5], [55.0, 40.0], [73.0, 40.0]];
    let with_margin = |mut step: Step| {
        step.from_model.as_mut().unwrap().margin = 6.0;
        step
    };
    for (typed, deep) in [
        (&[][..], [3.0, 7.0]),
        (&[(9.0, None, Some(2.0))], [2.0, 7.0]),
        (&[(5.0, None, Some(6.0))], [3.0, 6.0]),
        (&[(5.0, None, Some(8.0))], [3.0, 8.0]),
        (&[(9.0, None, Some(7.5))], [7.5, 7.5]),
        (&[(5.0, None, Some(2.0))], [3.0, 3.0]),
        (&[(9.0, None, Some(2.0)), (5.0, Some(1.0), Some(6.5))], [2.0, 6.5]),
    ] {
        let went = n.safe(vec![n.pocket("p", &[], typed)]);
        assert_eq!(went.deep(&at)[..2], deep, "{typed:?}");
        let went = n.safe(vec![with_margin(n.pocket("p", &[], typed))]);
        assert_eq!(went.deep(&at), [deep[0], deep[1], deep[1]], "{typed:?} with a margin");
    }
    // The inner alone, and the two in two steps.
    let inner = with_margin(n.pocket("inner", &[5.0], &[]));
    let outer = with_margin(n.pocket("outer", &[9.0], &[(9.0, None, Some(2.5))]));
    assert_eq!(n.safe(vec![inner.clone()]).deep(&at), [0.0, 7.0, 7.0]);
    for steps in [vec![outer.clone(), inner.clone()], vec![inner, outer]] {
        assert_eq!(n.safe(steps).deep(&at), [2.5, 7.0, 7.0]);
    }
}

/// Case 11: a round hole with an id of its own in a level of the
/// outline, in one step with it and in two. The hole starts on what the
/// level leaves; of one a level is typed through or past, nothing is
/// left. If this fails, a hole's tool comes fast down into a floor typed
/// short, or a counterbore typed through leaves its wood standing where
/// the hole's tool comes down.
#[test]
fn a_hole_in_a_level_starts_on_what_the_level_leaves() {
    use crate::model::fixtures::counterbore;
    // The stock 12 thick, the part 10: its top 2 down, the disc 5, the
    // hole through.
    let part = crate::model::fixtures::moved(&counterbore(true), [20.0, 20.0, 0.0]);
    let mut n = Nested::of(&part, 12.0);
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let outer = &n.found[(n.outline - 100) as usize].region;
    let middle = outer.outer.iter().fold([0.0, 0.0], |m, q| [m[0] + q[0] / outer.outer.len() as f64, m[1] + q[1] / outer.outer.len() as f64]);
    let at = [middle, [middle[0] + 4.5, middle[1]], [middle[0] + 12.0, middle[1]]];
    let bottom = |d: f64| d.is_nan() || d >= 12.0;
    for (typed, starts, disc) in [(None, 5.0, 5.0), (Some(4.0), 4.0, 4.0), (Some(6.5), 6.5, 6.5)] {
        let ends = typed.map(|depth| (7.0, None, Some(depth)));
        let mut both = n.pocket("both", &[], ends.as_slice());
        both.region_ids = vec![n.outline, hole];
        let went = n.safe(vec![both]);
        assert_eq!(n.cut("both", hole).start, starts, "{typed:?}");
        let deep = went.deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [disc, 2.0], "{typed:?}: {deep:?}");
        // In two steps, the level first.
        let level = n.pocket("level", &[], ends.as_slice());
        let mut bore = tied_pocket("bore", vec![hole], &["t-endmill"]);
        let went = n.safe(vec![level.clone(), bore.clone()]);
        assert_eq!(n.cut("bore", hole).start, starts, "{typed:?}");
        let deep = went.deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [disc, 2.0], "{typed:?}: {deep:?}");
        // The hole first, or with the level left out: a shape of its
        // own starts at its own top, as ever, and the wood over it is
        // told of.
        assert!(n.run(vec![bore.clone(), level.clone()]).fast_into_wood("bore"), "{typed:?}");
        assert!(n.run(vec![left_out(level.clone()), bore.clone()]).fast_into_wood("bore"), "{typed:?}");
        // Typed to start at the surface, it is safe.
        bore.from_model.as_mut().unwrap().starts = [(hole, 0.0)].into();
        let deep = n.safe(vec![bore.clone(), level.clone()]).deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [disc, 2.0], "{typed:?}: {deep:?}");
        let deep = n.safe(vec![left_out(level), bore]).deep(&at);
        assert!(bottom(deep[0]) && deep[1..] == [0.0, 0.0], "{typed:?}: {deep:?}");
    }
    // The level typed right through: the hole is gone by it.
    let mut both = n.pocket("both", &[], &[(7.0, None, Some(12.2))]);
    both.region_ids = vec![n.outline, hole];
    let went = n.safe(vec![both]);
    let why = format!(
        "Shape {hole} has nothing left to cut: level A round it is cleared to 12.2 mm."
    );
    // A hole right through goes no deeper than the stock.
    assert_eq!(n.cut("both", hole).nothing_to_cut, Some(why.clone()));
    let said = went.said("both");
    assert!(said.iter().any(|w| w.contains(&why)), "{said:?}");
    let deep = went.deep(&at);
    assert!(deep[..2].iter().all(|d| d.is_nan() || *d >= 12.0) && deep[2] == 2.0, "{deep:?}");
}

/// Case 12: two pockets alike, each in one of its own: two outers of
/// different depths, and two of one depth of which one is typed. Each
/// inner starts by the outer it lies in. If this fails, an end typed for
/// one pocket moves the start of another across the part.
#[test]
fn pockets_alike_in_two_others_start_each_by_the_one_it_lies_in() {
    let two = |right: f64| {
        part_of_steps(
            [60.0, 30.0],
            &[
                ([0.0, 0.0, 60.0, 30.0], 12.0),
                ([4.0, 4.0, 28.0, 26.0], 9.0),
                ([32.0, 4.0, 56.0, 26.0], right),
                ([10.0, 9.0, 22.0, 21.0], 4.0),
                ([38.0, 9.0, 50.0, 21.0], 4.0),
            ],
        )
    };
    // In the left one and its inner, in the right one and its inner.
    let at = [[26.5, 35.0], [36.0, 35.0], [54.5, 35.0], [64.0, 35.0]];
    let by_side = |n: &Nested| -> Vec<(bool, f64, f64)> {
        let areas = &n.found[(n.outline - 100) as usize].feature.areas;
        let mut out: Vec<(bool, f64, f64)> = n
            .cut("p", n.outline)
            .levels
            .iter()
            .filter(|l| l.depth > 0.0)
            .map(|l| {
                let area = areas.iter().find(|a| a.key == l.key).unwrap().region();
                (area.contains(at[2]) || area.contains(at[3]), l.start, l.depth)
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
        out
    };
    let mut n = Nested::of(&two(7.0), 12.0);
    let went = n.safe(vec![n.pocket("p", &[], &[])]);
    assert_eq!(by_side(&n), [(false, 0.0, 3.0), (false, 3.0, 8.0), (true, 0.0, 5.0), (true, 5.0, 8.0)]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 5.0, 8.0]);
    // The deeper outer 1 mm short: its own inner alone starts higher.
    let went = n.safe(vec![n.pocket("p", &[], &[(7.0, None, Some(4.0))])]);
    assert_eq!(by_side(&n), [(false, 0.0, 3.0), (false, 3.0, 8.0), (true, 0.0, 4.0), (true, 4.0, 8.0)]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 4.0, 8.0]);

    // Two outers of one depth, the right one typed short.
    let mut n = Nested::of(&two(9.0), 12.0);
    let right = n.key_at(9.0, at[2]);
    let mut step = n.pocket("p", &[], &[]);
    let ends = crate::project::LevelEnds { start: None, depth: Some(1.5) };
    step.from_model.as_mut().unwrap().level_cuts = [(n.outline, [(right.clone(), ends)].into())].into();
    let went = n.safe(vec![step.clone()]);
    assert_eq!(by_side(&n), [(false, 0.0, 3.0), (false, 3.0, 8.0), (true, 0.0, 1.5), (true, 1.5, 8.0)]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 1.5, 8.0]);
    // The outers in a step of their own, then the inners; and with the
    // left outer alone cleared before them, the right inner starts at the
    // surface.
    let inners = n.pocket("inners", &[4.0], &[]);
    let mut outers = n.pocket("outers", &[9.0], &[]);
    outers.from_model.as_mut().unwrap().level_cuts = step.from_model.unwrap().level_cuts;
    let went = n.safe(vec![outers.clone(), inners.clone()]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 1.5, 8.0]);
    outers.from_model.as_mut().unwrap().levels.get_mut(&n.outline).unwrap().retain(|key| *key != right);
    let went = n.safe(vec![outers, inners]);
    let mut starts: Vec<f64> = n.levels("inners").iter().map(|l| l.0).collect();
    starts.sort_by(f64::total_cmp);
    assert_eq!(starts, [0.0, 3.0]);
    assert_eq!(went.deep(&at), [3.0, 8.0, 0.0, 8.0]);
}

/// A file of version 18 that left material above the floors makes the
/// same files once it is read, line for line: nested levels whole and
/// picked, with a margin and with none, a hole in a level pocketed and
/// drilled, and the contour round the part. If this fails, opening an old
/// project changes its G-code.
#[test]
fn a_version_18_file_that_left_material_makes_the_same_files_once_read() {
    use crate::model::fixtures::{counterbore, moved};
    let gcode = |p: &Project| -> Vec<String> {
        let list = crate::timeline::timeline(p).unwrap();
        assert!(list.steps.iter().all(|s| s.errors.is_empty()), "{:?}", list.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
        list.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect()
    };
    let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
    let same = |n: &Nested, steps: Vec<Step>, leave: f64| {
        let mut p = n.p.clone();
        p.steps = steps;
        for step in &mut p.steps {
            step.from_model.as_mut().unwrap().leave = leave;
        }
        let text = crate::project::project_to_file_json(&p).replace(&now, "\"formatVersion\": 18");
        // As the file has it, its numbers rounded as it writes them.
        let mut before = crate::project::project_from_file_json(&text.replace(&format!("\"leave\": {leave}"), "\"leave\": 0.0")).unwrap();
        for step in &mut before.steps {
            step.from_model.as_mut().unwrap().leave = leave;
        }
        let after = crate::project::project_from_file_json(&text).unwrap();
        assert!(after.steps.iter().all(|s| s.from_model.as_ref().unwrap().leave == 0.0));
        assert_ne!(before.steps, after.steps);
        assert_eq!(gcode(&before), gcode(&after));
    };
    let (n, _) = three_deep();
    let with_margin = {
        let mut step = n.pocket("p", &[], &[]);
        step.from_model.as_mut().unwrap().margin = 3.0;
        step
    };
    for leave in [0.5, 0.25] {
        same(&n, vec![n.pocket("p", &[], &[])], leave);
        same(&n, vec![with_margin.clone()], leave);
        same(&n, vec![n.pocket("p", &[9.0, 3.0], &[])], leave);
        same(&n, vec![n.pocket("a", &[9.0], &[]), n.pocket("b", &[6.0], &[]), n.pocket("c", &[3.0], &[])], leave);
        same(&n, vec![n.pocket("b", &[6.0], &[]), n.pocket("a", &[9.0], &[])], leave);
    }
    let n = Nested::of(&moved(&counterbore(true), [20.0, 20.0, 0.0]), 12.0);
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let mut both = n.pocket("both", &[], &[]);
    both.region_ids = vec![n.outline, hole];
    same(&n, vec![both, tied_contour("out", vec![n.outline], false)], 0.5);
    same(&n, vec![n.pocket("level", &[], &[]), tied_pocket("bore", vec![hole], &["t-endmill"])], 0.5);
}

/// A drilling in a level another step ends short of the part's floor
/// starts on what is left there, whichever comes first in the list; one
/// typed starts as typed. What is kept of a step is made anew when a step
/// after it is typed otherwise, as it starts elsewhere then. If this
/// fails, the drill goes fast down into the wood left, or a file is shown
/// as made that is of the numbers before.
#[test]
fn a_hole_in_a_level_typed_short_is_drilled_from_what_is_left() {
    use crate::model::fixtures::{counterbore, moved};
    let mut n = Nested::of(&moved(&counterbore(true), [20.0, 20.0, 0.0]), 12.0);
    n.p.tools = with_holes_and_edges(Vec::new()).tools;
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let drill = tied_drilling("drill", vec![hole], "t-drill");
    let went = n.safe(vec![n.pocket("level", &[], &[]), drill.clone()]);
    assert_eq!(n.cut("drill", hole).start, 5.0);
    let first = went.said("drill").to_vec();
    let went = n.safe(vec![n.pocket("level", &[], &[(7.0, None, Some(3.5))]), drill.clone()]);
    assert_eq!(n.cut("drill", hole).start, 3.5);
    assert_eq!(went.said("drill"), first);
    let mut typed = drill.clone();
    typed.from_model.as_mut().unwrap().starts = [(hole, 1.0)].into();
    n.safe(vec![n.pocket("level", &[], &[(7.0, None, Some(3.5))]), typed]);
    assert_eq!(n.cut("drill", hole).start, 1.0);

    // The drilling first, and one thing after it typed: its start moves
    // with it, also where what went before is kept.
    let mut cache = crate::timeline::Cache::default();
    for depth in [None, Some(3.5), Some(4.0), None] {
        let ends = depth.map(|depth| (7.0, None, Some(depth)));
        n.p.steps = vec![drill.clone(), n.pocket("level", &[], ends.as_slice())];
        let kept = crate::timeline::timeline_with(&n.p, &mut cache, None).unwrap();
        let anew = crate::timeline::timeline_with(&n.p, &mut crate::timeline::Cache::default(), None).unwrap();
        let again = crate::timeline::timeline_with(&n.p, &mut crate::timeline::Cache::default(), None).unwrap();
        eprintln!("{depth:?} again {}", again == anew);
        for (a, b) in kept.steps.iter().zip(&anew.steps) {
            eprintln!("{} {} | part {} seg {} prob {:?} {:?} warn {:?} {:?} ag {} loose {} min {:?} {:?} {:?} {:?} leasts {}", a.step_id, a == b, a.part == b.part, a.segments == b.segments, a.problems, b.problems, a.warnings, b.warnings, a.against == b.against, a.cut_loose == b.cut_loose, a.feed_minutes, b.feed_minutes, a.air_minutes, b.air_minutes, a.leasts == b.leasts);
        }
        eprintln!("files {} snaps {}", kept.files == anew.files, kept.snapshots == anew.snapshots);
        assert!(kept == anew, "{depth:?}");
        assert_eq!(n.cut("drill", hole).start, depth.unwrap_or(5.0));
    }
}
