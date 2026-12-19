use super::*;

/// A 2 mm end mill with cutting edges `flutes` long, its shank `shank`
/// wide from where they end.
fn short_mill(id: &str, flutes: f64, shank: f64) -> Tool {
    Tool {
        id: id.into(),
        flute_length: Some(flutes),
        shank_diameter: shank,
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 800.0, 250.0, 0.8, 1.0)],
        ..Tool::new(format!("Ø2×{}", num(flutes)), ToolKind::FlatEnd, 2.0)
    }
}

pub(super) fn with_tools(mut step: Step, ids: &[&str]) -> Step {
    if let Task::Pocket { clearing_tool_ids, .. } = &mut step.task {
        *clearing_tool_ids = ids.iter().map(|id| id.to_string()).collect();
    }
    step
}

impl Nested {
    /// [`Nested::of`] three pockets 3, 6 and 9 mm deep one in another,
    /// with the short end mills the tests use.
    pub(super) fn with_short_mills() -> (Nested, [[f64; 2]; 4]) {
        let (mut n, at) = three_deep();
        n.p.tools.extend([
            short_mill("t-short", 4.0, 2.0),
            // Its shank passes beside the 5 mm round each pocket, and not.
            short_mill("t-narrow", 4.0, 11.9),
            short_mill("t-wide", 4.0, 12.5),
        ]);
        (n, at)
    }

    /// The list as it goes, also where a step of it cannot be made.
    pub(super) fn went(&mut self, steps: Vec<Step>) -> Went {
        self.p.steps = steps;
        self.p.validate().unwrap();
        Went { list: crate::timeline::timeline(&self.p).unwrap() }
    }
}

impl Went {
    fn built(&self, id: &str) -> &Built {
        self.step(id).part.as_ref().unwrap().as_ref().as_ref().unwrap()
    }

    /// The lines before step `id` that name steps above it.
    fn after(&self, id: &str) -> Vec<&str> {
        let said = |line: &&String| line.contains("counts on being gone");
        self.built(id).before.iter().filter(said).map(String::as_str).collect()
    }
}

/// Case 10 of "One pocket inside another": a bit with 4 mm edges clears
/// the inner pocket 6 mm deep where the outer, 3 mm deep, is cleared
/// round it first: by the step itself, or by one above it, and not where
/// it is not. If this fails, a bit is buried past its edges, or a pocket
/// it can clear is refused.
#[test]
fn a_short_bit_reaches_an_inner_floor_only_where_the_outer_is_cleared_round_it_first() {
    let (mut n, at) = Nested::with_short_mills();
    let two = [9.0, 6.0];
    let refused = |deep: &str, reach: &str, from: &str| {
        vec![format!("The cut goes {deep} mm deep, but \"Ø2×4\" reaches only {reach} mm there: the material beside it stands from {from} mm.")]
    };
    // By the step itself.
    let own = with_tools(n.pocket("own", &two, &[]), &["t-short"]);
    let went = n.safe(vec![own.clone()]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    assert_eq!(went.after("own"), [""; 0]);
    assert_eq!(preview_built(went.built("own").clone()).problems, []);
    // By itself, where the stock is not known, as from the surface.
    assert_eq!(
        build_pocket(&n.p, "own").unwrap_err(),
        ["The cut goes 6 mm deep, but the cutting edges of \"Ø2×4\" are only 4 mm long."]
    );

    // By a step above it.
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = with_tools(n.pocket("inner", &[6.0], &[]), &["t-short"]);
    let went = n.safe(vec![outer.clone(), inner.clone()]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    assert_eq!(went.after("inner"), ["Run this after \"outer\" is done: it takes away material this file counts on being gone."]);
    // Its own file, run on a board where that is gone, meets nothing.
    let alone = preview_built(went.built("inner").clone());
    assert_eq!(alone.problems, []);

    // Not at all: the outer not cleared, left out, or cleared after it.
    let errors = |went: &Went| went.step("inner").errors.clone();
    assert_eq!(errors(&n.went(vec![inner.clone()])), refused("6", "4", "0"));
    assert_eq!(errors(&n.went(vec![left_out(outer.clone()), inner.clone()])), refused("6", "4", "0"));
    assert_eq!(errors(&n.went(vec![inner.clone(), outer.clone()])), refused("6", "4", "0"));

    // The outer typed: short of where the edges end, right at it, and
    // deeper than it has to be.
    for (typed, reaches) in [(1.5, false), (1.99, false), (2.0, true), (5.0, true)] {
        let outer = n.pocket("outer", &[9.0], &[(9.0, None, Some(typed))]);
        let steps = vec![outer, inner.clone()];
        if reaches {
            let went = n.safe(steps);
            assert_eq!(went.after("inner").len(), 1, "{typed}");
            assert_eq!(preview_built(went.built("inner").clone()).problems, [], "{typed}");
        } else {
            assert_eq!(errors(&n.went(steps)), refused("6", &num(typed + 4.0), &num(typed)));
        }
    }
    // Three deep in one step: each from the floor of the one round it.
    let all = with_tools(n.pocket("all", &[], &[]), &["t-short"]);
    assert_eq!(n.safe(vec![all]).deep(&at), [3.0, 6.0, 9.0, 0.0]);
    // Without the one between them, the innermost is too deep for it.
    let gap = with_tools(n.pocket("inner", &[9.0, 3.0], &[]), &["t-short"]);
    assert_eq!(errors(&n.went(vec![gap.clone()])), refused("9", "7", "3"));
    // A longer one before it in the step, which clears that one too, is
    // no help to it at the wall.
    let after_a_longer = with_tools(gap, &["t-endmill", "t-short"]);
    assert_eq!(errors(&n.went(vec![after_a_longer])), refused("9", "7", "3"));
}

/// Case 10, with a shank wider than the bit: the outer has to be wide
/// enough for it round the inner. If this fails, the shank rubs along the
/// outer pocket's wall.
#[test]
fn a_short_bit_with_a_wide_shank_goes_into_an_inner_pocket_only_where_the_outer_is_wide_enough() {
    let (mut n, at) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    for (tool, fits) in [("t-narrow", true), ("t-wide", false)] {
        let own = with_tools(n.pocket("p", &[9.0, 6.0], &[]), &[tool]);
        let inner = with_tools(n.pocket("p", &[6.0], &[]), &[tool]);
        for steps in [vec![own], vec![outer.clone(), inner]] {
            if fits {
                let went = n.safe(steps);
                assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0], "{tool}");
                assert_eq!(preview_built(went.built("p").clone()).problems, [], "{tool}");
            } else {
                assert_eq!(
                    n.went(steps).step("p").errors,
                    ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
                );
            }
        }
    }
}

/// What the page is told a bit reaches from is too little exactly where the
/// file is refused, also where only the shank is in the way. If this
/// fails, the row says nothing of a bit that gets no file.
#[test]
fn the_page_is_told_of_the_wood_in_a_wide_shanks_way_where_the_file_is_refused() {
    let (mut n, _) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    for (tool, reaches) in [("t-narrow", true), ("t-wide", false)] {
        let inner = with_tools(n.pocket("p", &[6.0], &[]), &[tool]);
        let steps = vec![outer.clone(), inner];
        assert_eq!(n.went(steps.clone()).step("p").errors.is_empty(), reaches, "{tool}");
        let (over, from) = n.wood_by_level(steps, "p", &[6.0])[0];
        assert_eq!((over, 6.0 - from <= 4.0), (3.0, reaches), "{tool} {from}");
    }
    let mut seen = [0, 0];
    for margin in [2.5, 3.0, 4.0] {
        for shank in [6.0, 9.0, 12.0, 20.0] {
            for shoulder in [None, Some(29.0)] {
                let mut n = a_plate_faced_and_cut_out(margin);
                let tool = n.p.tools.last_mut().unwrap();
                (tool.shank_diameter, tool.shoulder_length) = (shank, shoulder);
                let steps = n.p.steps.clone();
                let reaches = n.went(steps.clone()).step("out").errors.is_empty();
                let from = n.wood(steps, "out", None).unwrap().shapes[&n.outline].reach_from;
                assert_eq!(28.4 - from <= 28.0, reaches, "{margin} {shank} {shoulder:?}: {from}");
                seen[usize::from(reaches)] += 1;
            }
        }
    }
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
}

/// Case 10, with the outer's wall so close beside the inner's that the
/// bit itself runs along it above its edges.
#[test]
fn a_short_bit_does_not_go_into_an_inner_pocket_right_beside_the_outers_wall() {
    for (gap, fits) in [(0.2, false), (0.4, false), (1.5, true)] {
        let part = part_of_steps(
            [50.0, 40.0],
            &[
                ([0.0, 0.0, 50.0, 40.0], 12.0),
                ([5.0, 5.0, 45.0, 35.0], 9.0),
                ([5.0 + gap, 10.0, 40.0, 30.0], 6.0),
            ],
        );
        let mut n = Nested::of(&part, 12.0);
        n.p.tools.push(short_mill("t-short", 4.0, 2.0));
        let outer = n.pocket("outer", &[9.0], &[]);
        let own = with_tools(n.pocket("p", &[9.0, 6.0], &[]), &["t-short"]);
        let inner = with_tools(n.pocket("p", &[6.0], &[]), &["t-short"]);
        for steps in [vec![own], vec![outer, inner]] {
            if fits {
                n.safe(steps);
            } else {
                let said = n.went(steps).step("p").errors.clone();
                assert!(said.len() == 1 && said[0].ends_with("the material beside it stands from 0 mm."), "{gap}: {said:?}");
            }
        }
    }
}

/// Case 8: the second pocket set to only what is left, with a bit too
/// short for its floor from the surface.
#[test]
fn what_is_left_of_an_inner_pocket_is_cleared_by_a_short_bit_after_the_outer() {
    let (mut n, at) = Nested::with_short_mills();
    let rest = |mut step: Step| {
        if let Task::Pocket { rest, .. } = &mut step.task {
            *rest = true;
        }
        step
    };
    let outer = n.pocket("outer", &[9.0], &[]);
    let two = rest(with_tools(n.pocket("p", &[9.0, 6.0], &[]), &["t-short"]));
    let inner = rest(with_tools(n.pocket("p", &[6.0], &[]), &["t-short"]));
    for step in [&two, &inner] {
        let went = n.safe(vec![outer.clone(), step.clone()]);
        assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
        assert_eq!(went.after("p").len(), 1, "{:?}", went.built("p").before);
        assert_eq!(preview_built(went.built("p").clone()).problems, []);
    }
    // The outer left out: the two clear it themselves, the one cannot.
    let went = n.safe(vec![left_out(outer.clone()), two]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    assert_eq!(went.after("p"), [""; 0]);
    let went = n.went(vec![left_out(outer.clone()), inner]);
    assert_eq!(
        went.step("p").errors,
        ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
    );
    // With a bit long enough, its file says what it always said.
    let long = rest(n.pocket("p", &[6.0], &[]));
    let went = n.safe(vec![outer, long]);
    assert_eq!(went.after("p"), [""; 0]);
}

/// A step above that could not be made took no wood: what the others took
/// is gone all the same, and what it was to take still stands.
#[test]
fn a_short_bit_is_measured_from_the_wood_also_where_a_step_above_could_not_be_made() {
    let (mut n, _) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = with_tools(n.pocket("inner", &[6.0], &[]), &["t-short"]);
    let broken = with_tools(n.pocket("broken", &[3.0], &[]), &[]);
    let went = n.went(vec![outer.clone(), broken.clone(), inner.clone()]);
    assert_eq!(went.step("inner").errors, [""; 0]);
    // The one that could not be made is the one the bit counts on.
    let went = n.went(vec![with_tools(outer.clone(), &[]), inner.clone()]);
    assert_eq!(
        went.step("inner").errors,
        ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
    );
    // A glue-up that could not be done: wood may stand that the stock
    // lacks, and the reach is measured from the surface.
    assert_eq!(
        n.went([vec![outer.clone()], not_glued(&outer).to_vec(), vec![inner.clone()]].concat()).step("inner").errors,
        ["The cut goes 6 mm deep, but the cutting edges of \"Ø2×4\" are only 4 mm long."]
    );
    // Below it, or left out, it is none of its matter.
    assert_eq!(n.went(vec![outer.clone(), inner.clone(), broken.clone()]).step("inner").errors, [""; 0]);
    assert_eq!(n.went(vec![outer, left_out(broken), inner]).step("inner").errors, [""; 0]);
}

/// Several end mills in a step: each is held to the bands it fits in,
/// measured by band.
#[test]
fn each_end_mill_of_a_pocket_is_held_to_the_wood_round_the_bands_it_fits_in() {
    // A 6 mm wide well 9 mm deep in a floor 3 mm deep.
    let part = part_of_steps(
        [50.0, 40.0],
        &[([0.0, 0.0, 50.0, 40.0], 12.0), ([5.0, 5.0, 45.0, 35.0], 9.0), ([22.0, 17.0, 28.0, 23.0], 3.0)],
    );
    let mut n = Nested::of(&part, 12.0);
    let wide = Tool { flute_length: Some(3.5), shank_diameter: 8.0, ..Tool { diameter: 8.0, id: "t-eight".into(), name: "Ø8".into(), ..six() } };
    n.p.tools.extend([wide, short_mill("t-short", 4.0, 2.0), short_mill("t-long", 6.0, 2.0)]);
    // The wide one does not fit in the well, and is not held to it.
    let step = with_tools(n.pocket("p", &[], &[]), &["t-eight", "t-long"]);
    let went = n.safe(vec![step]);
    assert_eq!(went.deep(&[[27.0, 27.0], [45.0, 40.0]]), [3.0, 9.0]);
    let step = with_tools(n.pocket("p", &[], &[]), &["t-eight", "t-short"]);
    assert_eq!(
        n.went(vec![step]).step("p").errors,
        ["The cut goes 9 mm deep, but \"Ø2×4\" reaches only 7 mm there: the material beside it stands from 3 mm."]
    );
    // A pocket whose wide mill is short of the deepest it does not cut
    // hangs on nothing above it.
    let plain = with_tools(n.pocket("p", &[], &[]), &["t-eight", "t-endmill"]);
    n.p.steps = vec![plain.clone()];
    assert!(!stands_on_the_stock(&n.p, &plain));
}

/// A start typed below the surface: the file names the steps that took
/// the wood above it, and only where they did.
#[test]
fn a_pocket_with_a_start_typed_names_the_steps_its_start_counts_on() {
    let (mut n, _) = three_deep();
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = |n: &Nested, start: f64| n.pocket("inner", &[6.0], &[(6.0, Some(start), None)]);
    let step = inner(&n, 3.0);
    let went = n.safe(vec![outer.clone(), step.clone()]);
    assert_eq!(went.after("inner"), ["Run this after \"outer\" is done: it takes away material this file counts on being gone."]);
    // Two steps, each of which took its share of the area above it.
    let more = n.pocket("more", &[3.0], &[(3.0, None, Some(5.0))]);
    let round = n.pocket("round", &[6.0], &[(6.0, None, Some(4.0))]);
    let deeper = inner(&n, 4.0);
    let went = n.safe(vec![outer.clone(), more, round, deeper]);
    assert_eq!(went.after("inner"), ["Run this after \"more\" and \"round\" are done: they take away material this file counts on being gone."]);
    // Wood over the start: made as typed, the fast move found, and no
    // step is said to have taken it.
    let wood = inner(&n, 5.0);
    let went = n.run(vec![outer.clone(), wood]);
    assert!(went.fast_into_wood("inner"));
    assert_eq!(went.after("inner"), [""; 0]);
    // Typed at the surface it counts on nothing.
    let top = inner(&n, 0.0);
    assert_eq!(n.safe(vec![outer, top]).after("inner"), [""; 0]);
}

/// Which pockets and contours are built on the stock: no other comes to hang on the
/// steps above it.
#[test]
fn only_a_pocket_or_a_contour_with_a_start_typed_or_a_bit_too_short_stands_on_the_stock() {
    let (mut n, _) = Nested::with_short_mills();
    let plain = n.pocket("p", &[], &[]);
    let typed = n.pocket("p", &[], &[(6.0, Some(3.0), None)]);
    let ended = n.pocket("p", &[], &[(6.0, None, Some(5.0))]);
    let uncleared = n.pocket("p", &[9.0], &[(6.0, Some(3.0), None)]);
    let short = with_tools(plain.clone(), &["t-endmill", "t-short"]);
    let shallow = with_tools(n.pocket("p", &[9.0], &[]), &["t-short"]);
    let mut contour = plain.clone();
    contour.task = tied_contour("c", vec![n.outline], false).task;
    // A contour goes right through the part here: 12 mm, and 0.3 more.
    let on = |tool: Option<&str>, start: Option<f64>| {
        let mut step = contour.clone();
        if let Task::Contour { tool_id, .. } = &mut step.task {
            *tool_id = tool.map(String::from);
        }
        step.from_model.as_mut().unwrap().starts = start.map(|start| (n.outline, start)).into_iter().collect();
        step
    };
    let contours = [
        (on(Some("t-endmill"), None), false),
        (on(Some("t-endmill"), Some(3.0)), true),
        (on(Some("t-short"), None), true),
        (on(Some("t-vbit"), Some(3.0)), false),
        (on(None, Some(3.0)), false),
    ];
    assert!(n.p.tools.iter().any(|t| t.id == "t-vbit" && t.kind == ToolKind::VBit));
    for (step, stands) in
        [(plain, false), (typed, true), (ended, false), (uncleared, false), (short, true), (shallow, false)].into_iter().chain(contours)
    {
        n.p.steps = vec![step.clone()];
        assert_eq!(stands_on_the_stock(&n.p, &step), stands, "{step:#?}");
    }
}

impl Nested {
    /// The wood before the step `id` of `steps`, worked out from nothing.
    pub(super) fn wood(&mut self, steps: Vec<Step>, id: &str, line: Option<[Point; 2]>) -> Option<crate::timeline::WoodBefore> {
        self.p.steps = steps;
        self.p.validate().unwrap();
        crate::timeline::wood_before(&self.p, id, line, &mut Default::default(), &Parts::none())
    }

    /// Of each level of the outline, outermost first: how deep the wood
    /// over it stands, and what a bit's reach is measured from.
    fn wood_by_level(&mut self, steps: Vec<Step>, id: &str, floors: &[f64]) -> Vec<(f64, f64)> {
        let keys: Vec<String> = floors.iter().flat_map(|f| self.keys(*f)).collect();
        let wood = self.wood(steps, id, None).unwrap();
        let levels = &wood.levels[&self.outline];
        keys.iter().map(|key| (levels[key].over, levels[key].reach_from)).collect()
    }
}

/// The wood over each level and round it, as the step gets to it. If
/// this fails, the page tells of wood over a start that is gone, or of
/// none where the bit goes into it.
#[test]
fn the_wood_before_a_step_is_told_by_level_as_the_step_gets_to_it() {
    let (mut n, _) = three_deep();
    let floors = [9.0, 6.0, 3.0];
    // All three in one step: each from the floor of the one before it.
    let all = n.pocket("p", &[], &[]);
    assert_eq!(n.wood_by_level(vec![all.clone()], "p", &floors), [(0.0, 0.0), (3.0, 3.0), (6.0, 6.0)]);
    // The outer by a step above it, and the one between not cleared: of
    // that one, the wood as it stands.
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = n.pocket("p", &[3.0], &[]);
    assert_eq!(n.wood_by_level(vec![outer.clone(), inner.clone()], "p", &floors), [(3.0, 0.0), (3.0, 3.0), (3.0, 3.0)]);
    // The outer left out, or below it.
    for steps in [vec![left_out(outer.clone()), inner.clone()], vec![inner.clone(), outer.clone()], vec![inner.clone()]] {
        assert_eq!(n.wood_by_level(steps, "p", &floors), [(0.0, 0.0); 3]);
    }
    // A step above that could not be made took nothing: the wood is as
    // the list has it. Where a glue-up could not be done, more may stand
    // than that, and the reach is from the surface, as the build has it.
    let broken = with_tools(n.pocket("broken", &[6.0], &[]), &[]);
    assert_eq!(n.wood_by_level(vec![outer.clone(), broken, inner.clone()], "p", &floors), [(3.0, 0.0), (3.0, 3.0), (3.0, 3.0)]);
    assert_eq!(n.wood_by_level([vec![outer.clone()], not_glued(&outer).to_vec(), vec![inner]].concat(), "p", &floors), [(3.0, 0.0); 3]);
}

/// An inner pocket that runs along a wall of its outer, with its start
/// typed at the outer's floor: the wall beside it is none of what stands
/// over it, but is what a bit's reach is measured from. If this fails,
/// the page says that wood stands over a start that is right.
#[test]
fn a_wall_an_inner_pocket_shares_with_its_outer_counts_for_the_reach_and_not_over_it() {
    let part = part_of_steps(
        [50.0, 40.0],
        &[([0.0, 0.0, 50.0, 40.0], 12.0), ([5.0, 5.0, 45.0, 35.0], 9.0), ([5.0, 10.0, 30.0, 30.0], 6.0)],
    );
    let mut n = Nested::of(&part, 12.0);
    n.p.tools.push(short_mill("t-short", 4.0, 2.0));
    let floors = [9.0, 6.0];
    for tools in [&["t-endmill"][..], &["t-short"], &["t-endmill", "t-short"]] {
        let both = with_tools(n.pocket("p", &floors, &[(6.0, Some(3.0), None)]), tools);
        assert_eq!(n.wood_by_level(vec![both], "p", &floors), [(0.0, 0.0), (3.0, 0.0)], "{tools:?}");
        let outer = n.pocket("outer", &[9.0], &[]);
        let inner = with_tools(n.pocket("p", &[6.0], &[(6.0, Some(3.0), None)]), tools);
        assert_eq!(n.wood_by_level(vec![outer, inner.clone()], "p", &floors)[1], (3.0, 0.0), "{tools:?}");
        // The outer not cleared.
        assert_eq!(n.wood_by_level(vec![inner], "p", &floors)[1], (0.0, 0.0), "{tools:?}");
    }
    // As the build has it: the start is right, and the short bit is not.
    let both = n.pocket("p", &floors, &[(6.0, Some(3.0), None)]);
    n.safe(vec![both.clone()]);
    assert_eq!(
        n.went(vec![with_tools(both, &["t-short"])]).step("p").errors,
        ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]
    );
}

/// The whole of the answer, for a pocket, a contour and a drilling, with
/// a line across the stock; and the steps there is none for.
#[test]
fn the_wood_before_a_step_has_its_line_and_the_steps_that_took_it() {
    let (mut n, _) = three_deep();
    let outline = n.outline;
    let outer = n.pocket("outer", &[9.0], &[]);
    let mut pit = n.pocket("pit", &[3.0], &[]);
    pit.name = "The pit".into();
    let inner = n.pocket("p", &[6.0], &[]);
    let contour = tied_contour("c", vec![outline], false);
    let steps = vec![outer, left_out(n.pocket("out", &[6.0], &[])), pit, inner, contour];
    // From the stock's left edge to its right, through the middle.
    let wood = n.wood(steps.clone(), "p", Some([[0.0, 40.0], [100.0, 40.0]])).unwrap();
    assert_eq!(wood.after, ["outer", "The pit"]);
    let line = wood.line.unwrap();
    assert_eq!(line.length, 100.0);
    assert_eq!(line.wood.len(), 601);
    let at = |x: f64| line.wood[(x * 6.0) as usize];
    assert_eq!([at(0.0), at(20.0), at(27.5), at(45.0), at(62.5), at(100.0)], [0.0, 0.0, 3.0, 9.0, 3.0, 0.0]);
    // As JSON, the shape of the plan.
    let said = serde_json::to_value(n.wood(steps.clone(), "p", Some([[21.0, 40.0], [21.1, 40.0]]))).unwrap();
    let key = n.keys(6.0).remove(0);
    assert_eq!(said["levels"][outline.to_string()][key], serde_json::json!({ "over": 3.0, "reachFrom": 3.0 }));
    assert_eq!(said["shapes"][outline.to_string()]["over"], 3.0);
    assert_eq!(said["line"]["length"], 0.1);
    assert_eq!(said["after"], serde_json::json!(["outer", "The pit"]));
    assert!(serde_json::to_value(n.wood(steps.clone(), "p", None)).unwrap().get("line").is_none());
    // Past the stock's edges there is none; along no length, one place.
    let past = n.wood(steps.clone(), "p", Some([[-5.0, 40.0], [-5.0, 40.0]])).unwrap().line.unwrap();
    assert_eq!((past.length, past.wood), (0.0, vec![12.0; 2]));

    // The contour runs round the part outside, where nothing was cut.
    let round = n.wood(steps.clone(), "c", None).unwrap();
    assert_eq!(round.shapes[&outline], Wood { over: 0.0, reach_from: 0.0 });
    assert!(round.levels.is_empty() && round.after.is_empty());

    // A drawn step, one done by hand and none at all.
    let mut drawn = steps.clone();
    drawn[3].from_model = None;
    assert_eq!(n.wood(drawn, "p", None), None);
    assert_eq!(n.wood(steps, "nothing", None), None);
}

/// The wood over the holes of a drilling, after a pocket over one.
#[test]
fn the_wood_before_a_drilling_is_told_hole_by_hole() {
    // The counterbore down to 5 mm, and the hole through its floor, with
    // two beside it.
    let p = with_holes_and_edges(vec![
        tied_pocket("bore", vec![11], &["t-endmill"]),
        tied_drilling("d", vec![12, 14, 30], "t-drill"),
    ]);
    let wood = crate::timeline::wood_before(&p, "d", None, &mut Default::default(), &Parts::none()).unwrap();
    let shapes: Vec<(u32, f64, f64)> = wood.shapes.iter().map(|(id, w)| (*id, w.over, w.reach_from)).collect();
    assert_eq!(shapes, [(12, 5.0, 0.0), (14, 0.0, 0.0), (30, 0.0, 0.0)]);
    assert!(wood.levels.is_empty());
    assert_eq!(wood.after, ["bore"]);
}

/// Asked of a list that is kept, nothing is built or cut for it, and
/// nothing kept is lost: the page goes on as if it had not asked. If this
/// fails, every look at the panel takes the stock through the list anew.
#[test]
fn the_wood_is_told_from_what_is_kept_and_what_is_kept_stays() {
    use crate::timeline::{timeline_with, wood_before, Cache};
    let (mut n, _) = three_deep();
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = n.pocket("p", &[6.0], &[]);
    // Two steps, then more than the stock is kept after.
    let mut steps = vec![outer.clone(), inner.clone()];
    for k in 0..30 {
        steps.push(left_out(n.pocket(&format!("more-{k}"), &[3.0], &[])));
    }
    n.p.steps = steps;
    let mut cache = Cache::default();
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    let fresh = wood_before(&n.p, "p", None, &mut Cache::default(), &Parts::none()).unwrap();
    assert_eq!(fresh.after, ["outer"]);
    for id in ["p", "p", "more-29"] {
        let told = wood_before(&n.p, id, None, &mut cache, &Parts::none()).unwrap();
        if id == "p" {
            assert_eq!(told, fresh);
        }
        timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
        assert_eq!(cache.redone, 0, "{id}");
    }
    // Kept after the second time it was asked: no more work than a look.
    let turns = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = turns.clone();
    crate::progress::watch(move |_| count.set(count.get() + 1), || wood_before(&n.p, "more-29", None, &mut cache, &Parts::none()));
    assert_eq!(turns.get(), 0);

    // The step above changed: what stands then.
    n.p.steps[0] = n.pocket("outer", &[9.0], &[(9.0, None, Some(2.0))]);
    let key = n.keys(6.0).remove(0);
    let told = wood_before(&n.p, "p", None, &mut cache, &Parts::none()).unwrap();
    assert_eq!(told.levels[&n.outline][&key].over, 2.0);
}

/// A pocket on the stock is made again as a step above it changes; any
/// other keeps its file, the very same, whatever is above it.
#[test]
fn only_what_stands_on_the_stock_is_made_again_as_a_step_above_it_changes() {
    use crate::timeline::{timeline_with, Cache};
    let (mut n, _) = Nested::with_short_mills();
    let outer = |n: &Nested, deep: f64| n.pocket("outer", &[9.0], &[(9.0, None, Some(deep))]);
    // Cut round the part, so that nothing of what it is changes with the
    // outer.
    let plain = tied_contour("plain", vec![n.outline], false);
    let short = with_tools(n.pocket("short", &[6.0], &[(6.0, Some(3.0), None)]), &["t-short"]);
    let mut cache = Cache::default();
    let mut files = |n: &mut Nested, deep: f64| {
        n.p.steps = vec![outer(n, deep), plain.clone(), short.clone()];
        let list = timeline_with(&n.p, &mut cache, None).unwrap();
        let part = |k: usize| list.steps[k].part.clone().unwrap();
        (part(1), part(2))
    };
    let (plain_then, short_then) = files(&mut n, 3.0);
    let (plain_now, short_now) = files(&mut n, 3.5);
    assert!(std::rc::Rc::ptr_eq(&plain_then, &plain_now));
    assert!(!std::rc::Rc::ptr_eq(&short_then, &short_now));
    assert!(short_now.is_ok());
    // Too shallow for the bit now: refused, though nothing of it changed.
    let (plain_now, short_now) = files(&mut n, 1.0);
    assert!(plain_now.is_ok() && short_now.is_err());
    // By itself the plain one is the same file.
    assert_eq!(plain_then.as_ref().as_ref().unwrap().gcode, build_pocket(&n.p, "plain").unwrap().gcode);
}

/// Three levels one in another, 5, 12 and 17 mm deep in a part as high as
/// its stock, and a point in each of them, outermost first, with one
/// beside them on the part's top. The letters are A, B and C.
fn five_twelve_seventeen() -> (Nested, [[f64; 2]; 4]) {
    let part = part_of_steps(
        [50.0, 40.0],
        &[
            ([0.0, 0.0, 50.0, 40.0], 20.0),
            ([5.0, 5.0, 45.0, 35.0], 15.0),
            ([10.0, 10.0, 40.0, 30.0], 8.0),
            ([15.0, 15.0, 35.0, 25.0], 3.0),
        ],
    );
    let mut n = Nested::of(&part, 20.0);
    for (id, flutes) in [("t-long", 30.0), ("t-twelve", 12.0), ("t-eleven", 11.9)] {
        n.p.tools.push(short_mill(id, flutes, 2.0));
    }
    (n, [[27.5, 40.0], [32.5, 40.0], [45.0, 40.0], [22.5, 40.0]])
}

/// The innermost and the outermost of three levels cleared, and the one
/// between them left out: to clear the outermost takes the wood over all
/// that lies in it, so the innermost starts on its floor, as it is really
/// cut, in this step or by one before it, and at the surface only where it
/// is not cleared first. If this fails, a bit that reaches the innermost
/// floor is refused, or one comes fast down into wood that stands.
#[test]
fn a_level_starts_on_the_deepest_level_round_it_that_is_cleared() {
    let (mut n, at) = five_twelve_seventeen();
    let long = |step: Step| with_tools(step, &["t-long"]);
    let all = |n: &Nested| n.levels("p");
    // The outermost really takes the wood over the one between.
    let outer = long(n.pocket("outer", &[15.0], &[]));
    assert_eq!(n.safe(vec![outer.clone()]).deep(&at), [5.0, 5.0, 5.0, 0.0]);

    // In one step, as the part has it and with the outermost typed: less
    // deep, deeper, and deeper than the one left out.
    for (typed, start) in [(None, 5.0), (Some(4.0), 4.0), (Some(7.0), 7.0), (Some(12.5), 12.5)] {
        let ends = typed.map(|depth| (15.0, None, Some(depth)));
        let went = n.safe(vec![long(n.pocket("p", &[15.0, 3.0], ends.as_slice()))]);
        assert_eq!(all(&n), [(0.0, start, false), (start, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, start, 17.0, 0.0], "{typed:?}");

        // In two, either one first, and with the outermost left out.
        let outer = long(n.pocket("outer", &[15.0], ends.as_slice()));
        let inner = long(n.pocket("p", &[3.0], &[]));
        let went = n.safe(vec![outer.clone(), inner.clone()]);
        assert_eq!(all(&n), [(start, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, start, 17.0, 0.0], "{typed:?}");
        let went = n.safe(vec![inner.clone(), outer.clone()]);
        assert_eq!(all(&n), [(0.0, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, start, 17.0, 0.0], "{typed:?}");
        let went = n.safe(vec![left_out(outer.clone()), inner.clone()]);
        assert_eq!(all(&n), [(0.0, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [0.0, 0.0, 17.0, 0.0], "{typed:?}");

        // The one between cleared after them moves nothing; before them,
        // the innermost starts on it, or on the outermost where that is
        // cut deeper.
        let between = long(n.pocket("between", &[8.0], &[]));
        let went = n.safe(vec![outer.clone(), inner.clone(), between.clone()]);
        assert_eq!(all(&n), [(start, 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, f64::max(start, 12.0), 17.0, 0.0], "{typed:?}");
        let went = n.safe(vec![outer, between, inner]);
        assert_eq!(all(&n), [(f64::max(start, 12.0), 17.0, false)], "{typed:?}");
        assert_eq!(went.deep(&at), [start, f64::max(start, 12.0), 17.0, 0.0], "{typed:?}");
    }
    // Cleared as deep as the innermost, or deeper: nothing is left of it.
    let went = n.safe(vec![long(n.pocket("p", &[15.0, 3.0], &[(15.0, None, Some(17.5))]))]);
    assert_eq!(n.nothing("p"), ["Level C (17 mm deep) has nothing left to cut: level A round it is cleared to 17.5 mm."]);
    assert_eq!(went.deep(&at), [17.5, 17.5, 17.5, 0.0]);

    // 12 mm of edges reach 17 from 5, and 11.9 do not; from the surface
    // neither does.
    let refused = |tool: &str, reach: &str, from: &str| {
        vec![format!("The cut goes 17 mm deep, but \"{tool}\" reaches only {reach} mm there: the material beside it stands from {from} mm.")]
    };
    let own = |n: &Nested, tool: &str| with_tools(n.pocket("p", &[15.0, 3.0], &[]), &[tool]);
    let inner = |n: &Nested, tool: &str| with_tools(n.pocket("p", &[3.0], &[]), &[tool]);
    assert_eq!(n.safe(vec![own(&n, "t-twelve")]).deep(&at), [5.0, 5.0, 17.0, 0.0]);
    assert_eq!(n.safe(vec![outer.clone(), inner(&n, "t-twelve")]).deep(&at), [5.0, 5.0, 17.0, 0.0]);
    assert_eq!(n.went(vec![own(&n, "t-eleven")]).step("p").errors, refused("Ø2×11.9", "16.9", "5"));
    assert_eq!(n.went(vec![inner(&n, "t-twelve"), outer.clone()]).step("p").errors, refused("Ø2×12", "12", "0"));
    // The wood is told of so too; over the one left out, as the step finds
    // it.
    let floors = [15.0, 8.0, 3.0];
    assert_eq!(n.wood_by_level(vec![own(&n, "t-long")], "p", &floors), [(0.0, 0.0), (0.0, 0.0), (5.0, 5.0)]);
    assert_eq!(n.wood_by_level(vec![outer, inner(&n, "t-long")], "p", &floors), [(5.0, 0.0), (5.0, 5.0), (5.0, 5.0)]);
}

/// A project of version 18 with a level left out between two that are
/// cleared is cut to the same floors, with no fast move into wood: the
/// innermost was cut from the surface, and is from the outermost's floor.
/// With material left above the floors too, which is typed as it is read.
#[test]
fn an_old_project_with_a_level_left_out_between_is_cut_to_the_same_floors() {
    let (mut n, at) = five_twelve_seventeen();
    let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
    for leave in [0.0, 0.5] {
        let one = with_tools(n.pocket("p", &[15.0, 3.0], &[]), &["t-long"]);
        let outer = with_tools(n.pocket("outer", &[15.0], &[]), &["t-long"]);
        let inner = with_tools(n.pocket("p", &[3.0], &[]), &["t-long"]);
        for (mut steps, at_the_surface) in [(vec![one], false), (vec![outer.clone(), inner.clone()], false), (vec![inner, outer], true)] {
            steps.iter_mut().for_each(|s| s.from_model.as_mut().unwrap().leave = leave);
            n.p.steps = steps;
            let text = crate::project::project_to_file_json(&n.p).replace(&now, "\"formatVersion\": 18");
            let read = crate::project::project_from_file_json(&text).unwrap();
            let went = n.safe(read.steps);
            assert_eq!(went.deep(&at), [5.0 - leave, 5.0 - leave, 17.0 - leave, 0.0]);
            let start = if at_the_surface { 0.0 } else { 5.0 - leave };
            assert_eq!(n.levels("p").last(), Some(&(start, 17.0 - leave, false)));
            // No start is typed for it.
            assert!(n.p.steps.iter().all(|s| s.from_model.as_ref().unwrap().level_cuts.values().flat_map(|l| l.values()).all(|e| e.start.is_none())));
        }
    }
}

/// The levels are called by their letters in what a build says of them,
/// the outline's number nowhere: what is to be gone before, what reaches
/// past the stock or lies outside it, what no bit fits in, and what is
/// typed through or into the part. If this fails, the page says "shape 0"
/// of what its table calls G.
#[test]
fn what_a_build_says_of_a_level_calls_it_by_its_letter() {
    let (mut n, _) = three_deep();
    let outline = n.outline;
    let said = |built: &Built| -> Vec<String> {
        let all: Vec<String> = [&built.before, &built.warnings, &built.notes].into_iter().flatten().cloned().collect();
        assert!(all.iter().all(|s| !s.contains(&format!("hape {outline}"))), "{all:?}");
        all
    };
    let has = |all: &[String], what: &str| assert!(all.iter().any(|s| s == what), "{what}: {all:?}");
    // The material over it, gone by a step above.
    let went = n.safe(vec![n.pocket("outer", &[9.0], &[]), n.pocket("p", &[6.0], &[])]);
    has(&said(went.built("p")), "Run this after the material above 3 mm is gone over level B, where it starts.");
    let went = n.safe(vec![n.pocket("outer", &[6.0], &[]), n.pocket("p", &[9.0, 3.0], &[(9.0, Some(0.0), Some(2.0))])]);
    has(&said(went.built("p")), "Run this after the material above 6 mm is gone over level C, where it starts.");
    // Typed right through, one and two of them.
    let went = n.safe(vec![n.pocket("p", &[], &[(3.0, None, Some(12.2))])]);
    has(&said(went.built("p")), "Level C is cut right through the stock, to the depth typed.");
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(12.1)), (3.0, None, Some(12.2))])]);
    has(&said(went.built("p")), "Levels B and C are cut right through the stock, to the depth typed.");
    // Into the part, as the list says it.
    let went = n.safe(vec![n.pocket("p", &[], &[(6.0, None, Some(7.0))])]);
    let warned = &went.step("p").warnings;
    assert!(
        warned.iter().any(|w| w.ends_with("Level B has a depth typed deeper than the part has it: cut as typed. Give it the part's own again to keep to the part.")),
        "{warned:?}"
    );

    // A stock that ends in the outermost: it reaches past the edge, and
    // the two in it lie outside.
    n.p.steps = vec![n.pocket("p", &[], &[])];
    let mut small = n.p.clone();
    small.design.as_mut().unwrap().width = 29.0;
    let all = said(&build_pocket(&small, "p").unwrap());
    has(&all, "Level A reaches past the edge of the stock: what of it lies outside it is not cut.");
    has(&all, "Level B (6 mm deep) lies wholly outside the stock, so it is not cut.");
    has(&all, "Level C (9 mm deep) lies wholly outside the stock, so it is not cut.");
    // Another part over the innermost.
    let mut under = n.p.clone();
    let design = under.design.as_mut().unwrap();
    let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
    other.id = outline + 1000;
    other.outer = vec![[34.0, 34.0], [56.0, 34.0], [56.0, 46.0], [34.0, 46.0]];
    other.holes.clear();
    let feature = other.feature.as_mut().unwrap();
    feature.model = 2;
    feature.areas.clear();
    design.models.push(crate::project::PlacedModel { id: 2, ..design.models[0].clone() });
    design.regions.push(other);
    has(&said(&build_pocket(&under, "p").unwrap()), "Level C (9 mm deep) lies wholly under another part, so it is not cut.");

    // A slot too narrow for the bit.
    let part = part_of_steps([50.0, 40.0], &[([0.0, 0.0, 50.0, 40.0], 12.0), ([5.0, 5.0, 45.0, 25.0], 9.0), ([5.0, 30.0, 45.0, 31.0], 6.0)]);
    let mut n = Nested::of(&part, 12.0);
    n.p.steps = vec![n.pocket("p", &[], &[])];
    let all = said(&build_pocket(&n.p, "p").unwrap());
    assert!(all.iter().any(|s| s.starts_with("No end mill of the step fits in level B (6 mm deep), so it is not cut: the smallest, ")), "{all:?}");
}

/// A contour and a drilling of a hole with its start typed at the floor
/// round it, 5 mm down: they run from there, with nothing in their way
/// where the floor is cleared first, and the list tells of the fast move
/// into the wood where it is not. With no start typed, and only the part's
/// top cleared first, the hole starts on that, which is safe. If this
/// fails, a start typed is not the file's, or wood over it goes unsaid.
#[test]
fn a_contour_and_a_drilling_run_from_the_start_typed_for_them() {
    use crate::model::fixtures::{counterbore, moved};
    let mut n = Nested::of(&moved(&counterbore(true), [20.0, 20.0, 0.0]), 12.0);
    n.p.tools = with_holes_and_edges(Vec::new()).tools;
    let hole = (0..n.found.len()).find(|&i| n.found[i].feature.hole.is_some()).unwrap() as u32 + 100;
    let both = n.pocket("both", &[], &[]);
    let top = n.pocket("top", &[10.0], &[]);
    for step in [tied_contour("p", vec![hole], false), tied_drilling("p", vec![hole], "t-drill"), tied_pocket("p", vec![hole], &["t-endmill"])] {
        let typed = |start: f64| {
            let mut step = step.clone();
            step.from_model.as_mut().unwrap().starts = [(hole, start)].into();
            step
        };
        let what = &step.task;
        // The highest the file feeds down from lies right over its start.
        let feeds_from = |went: &Went| ends(went.built("p")).iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
        let cleared = n.safe(vec![both.clone(), typed(5.0)]);
        assert_eq!(n.cut("p", hole).start, 5.0, "{what:?}");
        let lower = feeds_from(&cleared);
        let higher = feeds_from(&n.safe(vec![both.clone(), typed(1.0)]));
        assert!((higher - lower - 4.0).abs() < 1e-6, "{what:?}: {higher} {lower}");
        assert!(n.run(vec![typed(5.0)]).fast_into_wood("p"), "{what:?}");
        assert!(n.run(vec![top.clone(), typed(5.0)]).fast_into_wood("p"), "{what:?}");
        // None typed: on what is cleared of the levels round it.
        n.safe(vec![both.clone(), step.clone()]);
        assert_eq!(n.cut("p", hole).start, 5.0, "{what:?}");
        n.safe(vec![top.clone(), step.clone()]);
        assert_eq!(n.cut("p", hole).start, 2.0, "{what:?}");
        n.safe(vec![n.pocket("top", &[10.0], &[(10.0, None, Some(1.5))]), step.clone()]);
        assert_eq!(n.cut("p", hole).start, 1.5, "{what:?}");
    }
}

/// An end typed short in a step left out of the files leaves nothing
/// standing: what lies in that level starts where the steps that are cut
/// leave it. If this fails, a step left out moves the cuts of the others.
#[test]
fn an_end_typed_short_in_a_step_left_out_moves_no_start() {
    let (mut n, at) = three_deep();
    let short = n.pocket("short", &[9.0], &[(9.0, None, Some(1.0))]);
    let outer = n.pocket("outer", &[9.0], &[]);
    let inner = n.pocket("p", &[6.0], &[]);
    let went = n.safe(vec![left_out(short.clone()), outer.clone(), inner.clone()]);
    assert_eq!(n.levels("p"), [(3.0, 6.0, false)]);
    assert_eq!(went.deep(&at), [3.0, 6.0, 6.0, 0.0]);
    n.safe(vec![short.clone(), outer.clone(), inner.clone()]);
    assert_eq!(n.levels("p"), [(1.0, 6.0, false)]);
    // The step left out itself is shown as it would be cut.
    n.p.steps = vec![left_out(n.pocket("p", &[9.0, 6.0], &[(9.0, None, Some(1.0))]))];
    assert_eq!(n.levels("p"), [(0.0, 1.0, false), (1.0, 6.0, false)]);

    // A file of version 18 whose step left out had left 0.5 mm, for which
    // the others started higher: they are cut as they were, and the start
    // they had is typed for them.
    let mut short = left_out(n.pocket("short", &[9.0], &[]));
    short.from_model.as_mut().unwrap().leave = 0.5;
    n.p.steps = vec![short.clone(), outer, inner];
    let files = |p: &Project| -> Vec<String> {
        let list = crate::timeline::timeline(p).unwrap();
        list.files.iter().map(|f| f.built.as_ref().unwrap().gcode.clone()).collect()
    };
    assert_eq!(n.levels("p"), [(2.5, 6.0, false)]);
    let before = files(&n.p);
    let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
    let text = crate::project::project_to_file_json(&n.p).replace(&now, "\"formatVersion\": 18");
    n.p = crate::project::project_from_file_json(&text).unwrap();
    assert_eq!(n.p.steps[0].from_model.as_ref().unwrap().leave, 0.0);
    assert_eq!(n.levels("p"), [(2.5, 6.0, false)]);
    assert_eq!(files(&n.p), before);
}

/// A level with its start typed, cleared of only what is left by a bit
/// too short for it from the surface, after the one round it: the start,
/// the wood left and the reach all hold in one list. If this fails, one of
/// the three is measured from where another is not.
#[test]
fn a_typed_start_goes_with_only_what_is_left_and_a_short_bit() {
    let (mut n, at) = Nested::with_short_mills();
    let rest = |start: f64| {
        let mut step = with_tools(n.pocket("p", &[6.0], &[(6.0, Some(start), None)]), &["t-short"]);
        if let Task::Pocket { rest, .. } = &mut step.task {
            *rest = true;
        }
        step
    };
    let (at_the_floor, in_air, below) = (rest(3.0), rest(1.0), rest(4.0));
    let outer = n.pocket("outer", &[9.0], &[]);
    let half = n.pocket("half", &[6.0], &[(6.0, None, Some(4.5))]);
    // Typed below where the wood stands, what is left is cut from its top
    // all the same.
    for step in [&at_the_floor, &in_air, &below] {
        assert_eq!(n.safe(vec![outer.clone(), step.clone()]).deep(&at), [3.0, 6.0, 6.0, 0.0]);
        assert_eq!(n.safe(vec![outer.clone(), half.clone(), step.clone()]).deep(&at), [3.0, 6.0, 6.0, 0.0]);
    }
    // Without the outer, the bit does not reach.
    let went = n.went(vec![left_out(outer), at_the_floor]);
    assert_eq!(went.step("p").errors, ["The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."]);
}

/// Two levels typed right through, one in the other, and all three: each
/// is cut, the outer ones first, with no fast move into what stands. If
/// this fails, two cuts right through are made in the wrong order, or one
/// starts below the stock.
#[test]
fn levels_typed_right_through_one_in_the_other_are_cut_without_a_fast_move_into_wood() {
    let (mut n, at) = three_deep();
    for (typed, through) in [
        (&[(6.0, None, Some(12.2)), (3.0, None, Some(12.5))][..], 1),
        (&[(6.0, None, Some(12.5)), (3.0, None, Some(12.2))], 1),
        (&[(9.0, None, Some(12.2)), (3.0, None, Some(12.5))], 0),
        (&[(9.0, None, Some(12.2)), (6.0, None, Some(12.4)), (3.0, None, Some(12.5))], 0),
        (&[(9.0, None, Some(12.2)), (6.0, None, Some(12.2)), (3.0, None, Some(12.2))], 0),
    ] {
        let went = n.safe(vec![n.pocket("p", &[], typed)]);
        assert!(n.levels("p").iter().all(|l| l.0 < 12.0), "{typed:?}: {:?}", n.levels("p"));
        let deep = went.deep(&at);
        for (k, d) in deep[..3].iter().enumerate() {
            assert!(if k < through { *d == 3.0 } else { d.is_nan() || *d >= 12.0 }, "{typed:?}: {deep:?}");
        }
        assert_eq!(deep[3], 0.0, "{typed:?}");
    }
}

/// The wood before a step, with a step above it left out, and with one
/// that cannot be made: neither takes any. If this fails, the page shows
/// wood as gone that no file takes away.
#[test]
fn steps_left_out_and_steps_that_cannot_be_made_take_no_wood() {
    let (mut n, _) = three_deep();
    let floors = [9.0, 6.0, 3.0];
    let outer = n.pocket("outer", &[9.0], &[]);
    let broken = with_tools(outer.clone(), &[]);
    let inner = n.pocket("p", &[3.0], &[]);
    for steps in [vec![broken.clone(), inner.clone()], vec![left_out(outer.clone()), inner.clone()], vec![left_out(broken.clone()), inner.clone()]] {
        assert_eq!(n.wood_by_level(steps, "p", &floors), [(0.0, 0.0); 3]);
    }
    // Left out, the one that cannot be made is in nobody's way: the
    // reach is measured from the wood as it stands.
    let mut off = left_out(broken);
    off.id = "off".into();
    assert_eq!(n.wood_by_level(vec![off, outer, inner], "p", &floors), [(3.0, 0.0), (3.0, 3.0), (3.0, 3.0)]);
}

/// A plate 130 by 80 and 25 high with 13 pockets one in another, each
/// 1.5 mm deeper, their corners round, in a stock 140 by 90, faced 3 mm
/// down by a 1.5 mm bit before the pocket clears them with two.
fn thirteen_in_a_faced_board() -> Project {
    use crate::model::fixtures::{cap, cap_down};
    let ring = |k: usize| -> Vec<Point> {
        // The plate's own edge first.
        let (inset, r) = (if k == 0 { 0.0 } else { 2.6 * k as f64 - 1.6 }, 4.0);
        let (x0, y0, x1, y1) = (inset, inset, 130.0 - inset, 80.0 - inset);
        [(x1 - r, y0 + r, -90.0), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)]
            .into_iter()
            .flat_map(|(x, y, from): (f64, f64, f64)| {
                (0..=24).map(move |i| {
                    let a = (from + 90.0 * i as f64 / 24.0).to_radians();
                    [x + r * a.cos(), y + r * a.sin()]
                })
            })
            .collect()
    };
    let mut part = cap_down(&ring(0), 0.0);
    for k in 0..13 {
        let (out, within) = (ring(k), ring(k + 1));
        for i in 0..out.len() {
            let j = (i + 1) % out.len();
            part.extend(cap(&[out[i], out[j], within[j], within[i]], 25.0 - 1.5 * k as f64));
        }
    }
    part.extend(cap(&ring(13), 25.0 - 1.5 * 13.0));
    let (mut p, found) = with_features(&part, placing(0.0, [5.0, 5.0]), 25.0);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (140.0, 90.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    assert_eq!(found[(outline - 100) as usize].feature.areas.len(), 14);
    // Shorter than the pocket is deep, and long enough from floor to floor.
    for (id, diameter) in [("t-fine", 1.5), ("t-coarse", 3.0)] {
        p.tools.push(short_mill(id, 12.0, diameter));
    }
    let mut face = tied_pocket("face", Vec::new(), &[]);
    face.from_model = None;
    face.name = "Facing 1".into();
    face.task = Task::Facing {
        start_depth: 0.0,
        above: 0.0,
        above_auto: false,
        depth: 3.0,
        margin: 0.0,
        margin_auto: false,
        stop: crate::project::FacingStop::Edge,
        stop_past: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        tool_id: Some("t-fine".into()),
    };
    let mut pocket = tied_pocket("p", vec![outline], &["t-coarse", "t-fine"]);
    pocket.from_model.as_mut().unwrap().margin = 0.0;
    p.steps = vec![face, pocket];
    p.validate().unwrap();
    p
}

/// How deep the wood stands over each of thirteen levels one in another,
/// as the pocket gets to them. If this fails, or takes minutes, the
/// table's side view waits as long for every end that is typed: what is
/// asked of the stock must not be worked out from outlines cut out of
/// one another again and again.
#[test]
fn the_wood_over_many_levels_one_in_another_is_told_from_floor_to_floor() {
    let p = thirteen_in_a_faced_board();
    let wood = crate::timeline::wood_before(&p, "p", None, &mut Default::default(), &Parts::none()).unwrap();
    let outline = p.steps[1].region_ids[0];
    assert_eq!(wood.shapes[&outline], Wood { over: 3.0, reach_from: 3.0 });
    assert_eq!(wood.after, ["Facing 1"]);
    let areas = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    assert_eq!(areas.len(), 14);
    for area in areas {
        // Levels 1.5 mm apart from the plate's top down, the first two
        // gone with the facing.
        let floor: f64 = area.key.rsplit(',').next().unwrap().parse().unwrap();
        let over = (25.0 - floor - 1.5).max(3.0);
        assert_eq!(wood.levels[&outline][&area.key], Wood { over, reach_from: over }, "{}", area.key);
    }
}

/// How long the page waits for the wood before a step: run in release,
/// `cargo test --release -p inlay-core --lib how_long -- --ignored --nocapture`.
#[test]
#[ignore = "a measure of time"]
fn how_long_the_wood_before_a_step_takes_is_printed() {
    fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
        let at = std::time::Instant::now();
        let out = work();
        println!("{what}: {:.0?}", at.elapsed());
        out
    }
    let mut p = thirteen_in_a_faced_board();
    let mut cache = crate::timeline::Cache::default();
    let mut ask = |what: &str, p: &Project, line: Option<[Point; 2]>| {
        timed(what, || crate::timeline::wood_before(p, "p", line, &mut cache, &Parts::none()).unwrap())
    };
    ask("the wood before it, first", &p, None);
    ask("again", &p, None);
    ask("with a line", &p, Some([[0.0, 45.0], [140.0, 45.0]]));
    p.steps[1].from_model.as_mut().unwrap().margin = 1.0;
    ask("the step changed", &p, None);
    let check = crate::against::Maps::default();
    let list = timed("the list after it", || crate::timeline::timeline_with(&p, &mut cache, Some(&check)).unwrap());
    assert!(list.steps.iter().all(|s| s.errors.is_empty()), "{:?}", list.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
    timed("the list alone", || crate::timeline::timeline_with(&p, &mut Default::default(), Some(&check)).unwrap());
}

/// What stands before a step is worked out once, whoever asks for it and
/// in whatever order: the wood before it, its own file, the list with a
/// check or without one. If this fails, the page cuts the facing above a
/// pocket again for every look at the pocket, or again as it generates.
#[test]
fn what_stands_before_a_step_is_cut_once_whoever_asks_for_it() {
    use crate::timeline::{listed_part, timeline_with, wood_before, Cache};
    let (mut n, _) = Nested::with_short_mills();
    let outer = n.pocket("outer", &[9.0], &[]);
    let step = |n: &Nested, start: f64| n.pocket("p", &[6.0], &[(6.0, Some(start), None)]);
    let below = n.pocket("below", &[3.0], &[]);
    n.p.steps = vec![outer, step(&n, 3.0), below];
    let wood = |n: &Nested, cache: &mut Cache, line| wood_before(&n.p, "p", line, cache, &Parts::none()).unwrap();
    let fresh = wood(&n, &mut Cache::default(), None);

    // First the wood: the step above is cut once, and no more for
    // another line, another start or a step after it.
    let mut cache = Cache::default();
    assert_eq!(wood(&n, &mut cache, None), fresh);
    assert_eq!(cache.cuts, 1);
    let builds = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = builds.clone();
    crate::progress::watch(
        move |_| count.set(count.get() + 1),
        || {
            wood(&n, &mut cache, Some([[0.0, 40.0], [100.0, 40.0]]));
            n.p.steps[1] = step(&n, 2.0);
            wood(&n, &mut cache, None);
            n.p.steps[2].suppressed = true;
            wood(&n, &mut cache, None);
            n.p.steps.remove(2);
            wood(&n, &mut cache, None);
        },
    );
    assert_eq!((cache.cuts, builds.get()), (1, 0));
    // Then its file, made on the stock that stands: only itself is cut.
    let part = listed_part(&n.p, "p", &mut cache).unwrap().unwrap();
    assert_eq!(part, listed_part(&n.p, "p", &mut Cache::default()).unwrap().unwrap());
    assert_eq!(cache.cuts, 2);
    // And the list with its check, which cuts nothing, nor once more as
    // the parts' maps come.
    for maps in [&crate::against::Maps::default(), &n.maps] {
        let list = timeline_with(&n.p, &mut cache, Some(maps)).unwrap();
        assert_eq!(cache.cuts, 2);
        assert_eq!(list, timeline_with(&n.p, &mut Cache::default(), Some(maps)).unwrap());
    }
    // The other way round, and no check is given up for the wood.
    assert_eq!(wood(&n, &mut cache, None), wood(&n, &mut Cache::default(), None));
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    assert_eq!((cache.cuts, cache.redone), (2, 0));
    // Generated at once after the wood: the step alone is cut.
    let mut cache = Cache::default();
    wood(&n, &mut cache, None);
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    assert_eq!(cache.cuts, 2);
}

/// Of a list longer than the stock is kept after, the wood before steps
/// far up it: each is a copy of the whole block, and they must not pile
/// up. If this fails, the page runs out of memory as steps are looked at
/// one after another.
#[test]
fn the_stocks_kept_for_the_wood_do_not_pile_up() {
    use crate::timeline::{timeline_with, wood_before, Cache};
    let (mut n, _) = three_deep();
    n.p.steps = (0..40).map(|k| n.pocket(&format!("p-{k}"), &[9.0], &[(9.0, None, Some(0.05 * (k + 1) as f64))])).collect();
    let mut cache = Cache::default();
    timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap();
    let usual = cache.stocks();
    for k in [3, 9, 4, 30, 1] {
        let id = format!("p-{k}");
        let told = wood_before(&n.p, &id, None, &mut cache, &Parts::none()).unwrap();
        assert_eq!(told, wood_before(&n.p, &id, None, &mut Cache::default(), &Parts::none()).unwrap(), "{id}");
        assert!(cache.stocks() <= usual + 1, "{id}: {}", cache.stocks());
        // Asked again, it is there.
        let cuts = cache.cuts;
        wood_before(&n.p, &id, None, &mut cache, &Parts::none()).unwrap();
        assert_eq!(cache.cuts, cuts, "{id}");
    }
    // Every step above changed over and over.
    for k in 0..6 {
        n.p.steps[0] = n.pocket("p-0", &[9.0], &[(9.0, None, Some(0.01 * (k + 1) as f64))]);
        wood_before(&n.p, "p-39", None, &mut cache, &Parts::none()).unwrap();
        assert!(cache.stocks() <= usual + 1, "{}", cache.stocks());
    }
    assert_eq!(
        timeline_with(&n.p, &mut cache, Some(&n.maps)).unwrap(),
        timeline_with(&n.p, &mut Cache::default(), Some(&n.maps)).unwrap()
    );
}

/// One cache through random changes of the steps, their order, what is
/// left out, the tools and the stock, asked between them for the wood,
/// for a file and for the list with and without a check: every answer is
/// the one worked out from nothing. If this fails, the page shows the
/// wood of a list that is no more, or runs a file made for it.
#[test]
fn no_old_answer_is_given_after_any_change() {
    use crate::against::Maps;
    use crate::timeline::{listed_part, timeline_with, wood_before, Cache};
    let mut seed = 20261212u64;
    let mut draw = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let (mut n, _) = Nested::with_short_mills();
    let floors = [9.0, 6.0, 3.0];
    let pocket = |n: &Nested, id: &str, draw: &mut dyn FnMut(usize) -> usize| {
        let k = draw(3);
        let typed = match draw(3) {
            0 => vec![],
            1 => vec![(floors[k], None, Some(floors[2 - k] - 0.5 * draw(3) as f64))],
            _ => vec![(floors[k], Some(3.0 * k as f64), None)],
        };
        let step = if draw(4) == 0 { n.pocket(id, &[], &typed) } else { n.pocket(id, &floors[k..k + 1], &typed) };
        let mut step = with_tools(step, [&["t-endmill"][..], &["t-short"], &["t-endmill", "t-short"]][draw(3)]);
        if let Task::Pocket { rest, .. } = &mut step.task {
            *rest = draw(4) == 0;
        }
        step
    };
    n.p.steps = (0..5).map(|k| pocket(&n, &format!("s{k}"), &mut draw)).collect();
    let mut cache = Cache::default();
    let (mut asked, mut spared) = (0, 0);
    for turn in 0..25 {
        let (at, to) = (draw(5), draw(5));
        match draw(8) {
            0..=2 => n.p.steps[at] = pocket(&n, &n.p.steps[at].id.clone(), &mut draw),
            3 => n.p.steps.swap(at, to),
            4 => n.p.steps[at].suppressed ^= true,
            5 => {
                let tool = n.p.tools.iter_mut().find(|t| t.id == "t-short").unwrap();
                tool.diameter = [2.0, 2.5, 3.0][draw(3)];
                tool.flute_length = Some([4.0, 7.0][draw(2)]);
                tool.shank_diameter = tool.diameter;
            }
            6 => n.p.base.thickness = [12.0, 12.5][draw(2)],
            _ => {}
        }
        if n.p.validate().is_err() {
            continue;
        }
        let p = &n.p;
        for _ in 0..2 {
            let id = format!("s{}", draw(5));
            let what = format!("turn {turn}, {id}");
            let (before, mut fresh) = (cache.cuts, Cache::default());
            match draw(4) {
                0 | 1 => assert_eq!(
                    wood_before(p, &id, None, &mut cache, &Parts::none()),
                    wood_before(p, &id, None, &mut fresh, &Parts::none()),
                    "{what}: the wood"
                ),
                2 => assert_eq!(listed_part(p, &id, &mut cache), listed_part(p, &id, &mut fresh), "{what}: its file"),
                _ => {
                    let maps = [Some(&n.maps), None, Some(&Maps::default())][draw(3)].cloned();
                    // Not each step's own file, which is kept by the
                    // step alone, under the name its place gave it as
                    // it was made: all that is run is in the list's.
                    let of = |cache: &mut Cache| {
                        let mut list = timeline_with(p, cache, maps.as_ref()).unwrap();
                        list.steps.iter_mut().for_each(|step| step.part = None);
                        list
                    };
                    let (list, alone) = (of(&mut cache), of(&mut fresh));
                    // Asked without a check, it may say what an earlier
                    // one with a check found.
                    assert!(list.files == alone.files, "{what}: the files");
                    assert!(maps.is_none() || list == alone, "{what}: the list");
                }
            }
            asked += 1;
            assert!(cache.cuts - before <= fresh.cuts, "{what}");
            spared += fresh.cuts - (cache.cuts - before);
        }
    }
    assert!(asked > 30 && spared > 20, "{asked} {spared}");
}

/// A plain plate with round corners, 51.5 by 96.5 and 25 high, lying 5 mm
/// in from each edge of a stock 61.5 by 106.5 by 28: a step that faces it
/// down to its top, `margin` mm round it, with a 6 mm end mill, and one
/// that cuts it out with the same, right through and 0.4 mm further, with
/// tabs. The mill's cutting edges are 28 mm long.
pub(super) fn a_plate_faced_and_cut_out(margin: f64) -> Nested {
    use crate::model::fixtures::{cap, cap_down};
    let (w, h, r) = (51.5, 96.5, 8.0);
    let edge: Vec<Point> = [(w - r, r, -90.0), (w - r, h - r, 0.0), (r, h - r, 90.0), (r, r, 180.0)]
        .into_iter()
        .flat_map(|(x, y, from): (f64, f64, f64)| {
            (0..=24).map(move |i| {
                let a = (from + 90.0 * i as f64 / 24.0).to_radians();
                [x + r * a.cos(), y + r * a.sin()]
            })
        })
        .collect();
    let mut part = cap_down(&edge, 0.0);
    part.extend(cap(&edge, 25.0));
    let (mut p, found) = with_features(&part, placing(0.0, [5.0, 5.0]), 28.0);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (61.5, 106.5);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    p.tools.push(Tool {
        id: "t-long".into(),
        flute_length: Some(28.0),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 800.0, 250.0, 2.0, 2.4)],
        ..Tool::new("Ø6×28".to_string(), ToolKind::FlatEnd, 6.0)
    });
    let mut face = tied_pocket("face", vec![outline], &[]);
    face.from_model = None;
    face.name = "Facing 1".into();
    face.task = Task::Facing {
        start_depth: 0.0,
        above: 0.0,
        above_auto: false,
        depth: 3.0,
        margin,
        margin_auto: false,
        stop: crate::project::FacingStop::Edge,
        stop_past: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        tool_id: Some("t-long".into()),
    };
    let mut out = tied_contour("out", vec![outline], true);
    out.name = "Cut out".into();
    if let Task::Contour { tool_id, side, .. } = &mut out.task {
        *tool_id = Some("t-long".into());
        *side = Side::Outside;
    }
    let setup = out.setup.get_or_insert_with(Setup::default);
    (setup.through_cut, setup.tab_spacing, setup.tab_width, setup.tab_thickness) = (0.4, 40.0, 4.0, 1.0);
    (setup.finish_allowance, setup.ramp_angle) = (0.1, 5.0);
    p.steps = vec![face, out];
    p.validate().unwrap();
    Nested { p, found, outline, maps: crate::against::Maps::default() }
}

/// What the simulation finds wrong with step 1 of `p`, cut by the same
/// moves as with `flutes` mm of cutting edges and this shank, on the stock
/// as the steps before leave it, whatever a build would say to it.
fn simulated_with(p: &Project, flutes: f64, shank: f64) -> Vec<String> {
    let mut long = p.clone();
    let tool = long.tools.last_mut().unwrap();
    (tool.flute_length, tool.shank_diameter) = (Some(500.0), tool.diameter);
    let list = crate::timeline::timeline(&long).unwrap();
    let file = list.files.last().unwrap().built.as_ref().unwrap();
    let mut tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    for tool in tools.values_mut().filter(|tool| tool.id == p.tools.last().unwrap().id) {
        (tool.flute_length, tool.shank_diameter) = (Some(flutes), shank);
    }
    let design = p.design.as_ref().unwrap();
    let (width, height) = design.placed_size();
    let cell = crate::against::Grid::of(p).unwrap().cell;
    let sim = sim::simulate(&file.interpreted, &tools, width, height, p.base.thickness + 1.0, cell);
    sim.problems.into_iter().map(|p| p.message).collect()
}

/// The plate cut out with its facing at each margin, against what stands:
/// the facing goes 3 mm past the area with the margin, and the strip the
/// mill runs in 6.1, so that at a margin of 0 to 2 mm waste stands from
/// the surface at the stock's corners, right beside the strip, and at more
/// the part's own side stands highest, from 3 mm. If this fails, a part that
/// was faced cannot be cut out with a mill that reaches, or one is buried
/// past its edges at the corners.
#[test]
fn a_faced_part_is_cut_out_by_a_mill_that_reaches_from_the_facing_margin_0() {
    a_faced_part_is_cut_out_at(0.0, false);
}

/// The second case of the one above.
#[test]
fn a_faced_part_is_cut_out_by_a_mill_that_reaches_from_the_facing_margin_1() {
    a_faced_part_is_cut_out_at(1.0, false);
}

/// The third case of the one above.
#[test]
fn a_faced_part_is_cut_out_by_a_mill_that_reaches_from_the_facing_margin_2() {
    a_faced_part_is_cut_out_at(2.0, false);
}

/// The fourth case of the one above.
#[test]
fn a_faced_part_is_cut_out_by_a_mill_that_reaches_from_the_facing_margin_2_5() {
    a_faced_part_is_cut_out_at(2.5, true);
}

/// The fifth case of the one above.
#[test]
fn a_faced_part_is_cut_out_by_a_mill_that_reaches_from_the_facing_margin_7() {
    a_faced_part_is_cut_out_at(7.0, true);
}

fn a_faced_part_is_cut_out_at(margin: f64, reaches: bool) {
    let mut n = a_plate_faced_and_cut_out(margin);
    let steps = n.p.steps.clone();
    let went = n.went(steps.clone());
    let wood = n.wood(steps.clone(), "out", None).unwrap().shapes[&n.outline];
    assert_eq!(went.step("out").problems, [], "{margin}");
    if reaches {
        assert_eq!(went.step("out").errors, [""; 0], "{margin}");
        assert_eq!(simulated(went.built("out").clone()).problems, [], "{margin}");
        assert_eq!((wood.over, wood.reach_from), (3.0, 3.0), "{margin}");
        assert_eq!(
            went.after("out"),
            ["Run this after \"Facing 1\" is done: it takes away material this file counts on being gone."]
        );
    } else {
        let said = &went.step("out").errors;
        assert_eq!(said.len(), 1, "{margin}");
        let sentence = "The cut goes 28.4 mm deep, but \"Ø6×28\" reaches only 28 mm there: the material beside it stands from 0 mm. It stands so high near X 7.";
        assert!(said[0].starts_with(sentence) && said[0].ends_with(" Y 0 mm, and lower elsewhere."), "{margin}: {said:?}");
        assert_eq!((wood.over, wood.reach_from), (0.0, 0.0), "{margin}");
    }
    // Without tabs the laps short of the wall go right down beside
    // that waste, and the simulation says the same.
    if let Task::Contour { tabs, .. } = &mut n.p.steps[1].task {
        *tabs = false;
    }
    let steps = n.p.steps.clone();
    assert_eq!(n.went(steps).step("out").errors.is_empty(), reaches, "{margin}");
    assert_eq!(simulated_with(&n.p, 28.0, 6.0).is_empty(), reaches, "{margin}");
}

/// The rest of the one above, after its margins: the length of the mill,
/// the facing left out or not to be made, and the stock not known.
#[test]
fn a_faced_part_is_cut_out_by_a_mill_that_reaches_from_the_facing_short_edges_and_no_facing() {
    // Just long enough from the faced top, and a hair too short.
    let mut n = a_plate_faced_and_cut_out(7.0);
    for (flutes, said) in [
        (25.4, None),
        (25.39, Some("The cut goes 28.4 mm deep, but \"Ø6×28\" reaches only 28.39 mm there: the material beside it stands from 3 mm.")),
    ] {
        n.p.tools.last_mut().unwrap().flute_length = Some(flutes);
        let steps = n.p.steps.clone();
        let went = n.went(steps);
        assert_eq!(went.step("out").errors.first().map(|s| &s[..said.map_or(0, str::len)]), said, "{flutes}");
    }
    // The facing left out, below it or not to be made: from where it
    // left the wood. With a glue-up that could not be done: the stock is
    // not known.
    n.p.tools.last_mut().unwrap().flute_length = Some(28.0);
    let [face, out] = [0, 1].map(|k| n.p.steps[k].clone());
    let mut broken = face.clone();
    if let Task::Facing { tool_id, .. } = &mut broken.task {
        *tool_id = None;
    }
    let measured = "The cut goes 28.4 mm deep, but \"Ø6×28\" reaches only 28 mm there: the material beside it stands from 0 mm.";
    let unknown = "The cut goes 28.4 mm deep, but the cutting edges of \"Ø6×28\" are only 28 mm long.";
    for (steps, said) in [
        (vec![left_out(face.clone()), out.clone()], measured),
        (vec![out.clone(), face.clone()], measured),
        (vec![out.clone()], measured),
        (vec![broken, out.clone()], measured),
        ([vec![face.clone()], not_glued(&face).to_vec(), vec![out.clone()]].concat(), unknown),
    ] {
        assert_eq!(n.went(steps.clone()).step("out").errors, [said]);
        assert_eq!(n.wood(steps, "out", None).unwrap().shapes[&n.outline].reach_from, 0.0);
    }
    // Built by itself, where no stock is known.
    n.p.steps = vec![face, out];
    assert_eq!(build(&n.p, "out", Part::Pocket).unwrap_err(), [unknown]);
}

/// A contour kept through a change of the step above it is made again
/// from the stock that leaves. If this fails, a file made for a facing
/// that is no more is run.
#[test]
fn a_contour_made_on_a_faced_stock_is_made_again_as_the_facing_changes() {
    let mut n = a_plate_faced_and_cut_out(7.0);
    let mut cache = crate::timeline::Cache::default();
    let mut errors = |p: &Project| crate::timeline::timeline_with(p, &mut cache, None).unwrap().steps[1].errors.len();
    let with = |n: &mut Nested, to: f64| {
        if let Task::Facing { margin, .. } = &mut n.p.steps[0].task {
            *margin = to;
        }
    };
    for (margin, refused) in [(7.0, 0), (1.0, 1), (7.0, 0), (0.0, 1)] {
        with(&mut n, margin);
        assert_eq!(errors(&n.p), refused, "{margin}");
        let listed = crate::timeline::listed_part(&n.p, "out", &mut Default::default()).unwrap();
        assert_eq!(listed.is_err(), refused == 1, "{margin}");
    }
    with(&mut n, 7.0);
    n.p.steps[0].suppressed = true;
    assert_eq!(errors(&n.p), 1);
}

/// A board 60 by 50 by 14 with these shapes drawn on it, numbered from 0,
/// and no steps: with a 4 mm end mill whose edges are 40 mm long, `t-long`, and
/// last, one whose edges are 5 mm long, `t-short`.
pub(super) fn drawn_board(shapes: &[Region]) -> Project {
    let mut p = op_project(Task::Saw { inlay_id: String::new(), leave: 0.0 });
    p.base.thickness = 14.0;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (60.0, 50.0);
    let template = design.regions[0].clone();
    design.regions = shapes
        .iter()
        .enumerate()
        .map(|(id, shape)| DesignRegion { id: id as u32, outer: shape.outer.clone(), holes: shape.holes.clone(), ..template.clone() })
        .collect();
    for (id, flutes) in [("t-long", 40.0), ("t-short", 5.0)] {
        p.tools.push(Tool { diameter: 4.0, name: id.into(), ..short_mill(id, flutes, 4.0) });
    }
    // In few passes: what is asked of it is only where it has been.
    let long = p.tools.iter_mut().find(|t| t.id == "t-long").unwrap();
    (long.cutting[0].stepover, long.cutting[0].stepdown) = (2.5, 10.0);
    let setup = &mut p.steps[0].setup.get_or_insert_with(Setup::default);
    (setup.through_cut, setup.finish_allowance, setup.ramp_angle) = (0.4, 0.0, 5.0);
    p
}

/// A pocket on the shapes `ids` of a [`drawn_board`], with its long end mill.
pub(super) fn drawn_pocket(p: &Project, id: &str, ids: &[u32], depth: f64) -> Step {
    let task = Task::Pocket {
        depth,
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        clearing_tool_ids: vec!["t-long".into()],
        rest: false,
    };
    Step { id: id.into(), name: id.into(), region_ids: ids.to_vec(), task, ..p.steps[0].clone() }
}

/// A contour on the shapes `ids` of a [`drawn_board`], with its short one:
/// right through where it has no depth.
pub(super) fn drawn_contour(p: &Project, ids: &[u32], side: Side, depth: Option<f64>, tabs: bool) -> Step {
    let task = Task::Contour {
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        tabs_by: Default::default(),
        side,
        depth,
        start_depth: 0.0,
        tabs,
        tool_id: Some("t-short".into()),
    };
    Step { id: "c".into(), name: "c".into(), region_ids: ids.to_vec(), task, ..p.steps[0].clone() }
}

/// What the list says against its last step, the contour, where what the
/// simulation finds against it is the same: nothing where nothing is said,
/// and something where it is refused.
fn said_of_the_contour(p: &mut Project, steps: Vec<Step>) -> Vec<String> {
    p.steps = steps;
    p.validate().unwrap();
    let list = crate::timeline::timeline(p).unwrap();
    let last = list.steps.last().unwrap();
    assert_eq!(last.problems, []);
    let tool = p.tools.last().unwrap();
    let found = simulated_with(p, tool.flute_length.unwrap(), tool.shank_diameter);
    assert_eq!(found.is_empty(), last.errors.is_empty(), "{:?} {found:?}", last.errors);
    last.errors.clone()
}

/// A square 20 mm wide, and round it and in it the areas pocketed before
/// it is cut round: all, what lies within the strip the mill runs in, and
/// what lies round it.
pub(super) fn square_and_its_sides(side: Side) -> Vec<Region> {
    use crate::geom::fixtures::rect;
    // The middle of the strip, from the square's edge out.
    let middle = match side {
        Side::Outside => 2.0,
        Side::Inside => -2.0,
        Side::On => 0.0,
    };
    let square = Region::new(rect(20.0, 15.0, 40.0, 35.0));
    let all = Region::new(rect(8.0, 3.0, 52.0, 47.0));
    let [within, up_to] = [-1.0, 1.0].map(|d| offset(std::slice::from_ref(&square), middle + d));
    let round = difference(&all, &up_to);
    [vec![square, all], within, round].concat()
}

/// A contour deeper than its bit's edges are long, with the wood gone on
/// both sides of its strip, on one and on none. If this fails, the bit is
/// buried past its edges along the one wall, or a cut it can make is
/// refused.
#[test]
fn a_short_bit_cuts_round_a_shape_only_where_neither_side_of_its_way_stands_too_high() {
    for side in [Side::Outside, Side::Inside, Side::On] {
        let mut p = drawn_board(&square_and_its_sides(side));
        let cut = drawn_contour(&p, &[0], side, Some(12.0), false);
        let pocket = |ids: &[u32]| drawn_pocket(&p, "pocket", ids, 8.0);
        let (all, within, round) = (pocket(&[1]), pocket(&[2]), pocket(&[3]));
        let both = Step { id: "both".into(), ..round.clone() };
        let refused = "The cut goes 12 mm deep, but \"t-short\" reaches only 5 mm there: the material beside it stands from 0 mm.";
        assert_eq!(said_of_the_contour(&mut p, vec![cut.clone()]), [refused]);
        assert_eq!(said_of_the_contour(&mut p, vec![all, cut.clone()]), [""; 0]);
        // The strip's own wood is in nobody's way: it goes lap by lap.
        assert_eq!(said_of_the_contour(&mut p, vec![within.clone(), both, cut.clone()]), [""; 0]);
        for (step, outer_stands) in [(within, true), (round, false)] {
            let said = said_of_the_contour(&mut p, vec![step, cut.clone()]);
            assert!(said[0].starts_with(refused) && said[0].ends_with("mm, and lower elsewhere."), "{side:?}: {said:?}");
            // And which side it is.
            let places: Vec<f64> = said[0].split(" near X ").nth(1).unwrap().split([' ', ',']).filter_map(|s| s.parse().ok()).collect();
            let on = |v: f64, lo: f64, hi: f64| (v - lo).min(hi - v);
            let inward = on(places[0], 20.0, 40.0).min(on(places[1], 15.0, 35.0));
            let middle = match side { Side::Outside => -2.0, Side::Inside => 2.0, Side::On => 0.0 };
            assert_eq!(inward < middle, outer_stands, "{side:?}: {said:?}");
        }
    }
}

/// A rib 2 mm wide, all that is left of the board round a square, cut away
/// by a bit whose edges are 5 mm long, from floors 10 mm down on either side: what
/// of the rib the bit meets at once. If this fails, a lap, the pass along
/// the wall or a tab is taller than the edges, and they rub.
#[test]
fn what_a_contour_meets_at_once_of_its_own_way_counts_for_its_edges() {
    let shapes = square_and_its_sides(Side::On);
    let mut p = drawn_board(&shapes);
    let sides = [drawn_pocket(&p, "within", &[2], 10.0), drawn_pocket(&p, "round", &[3], 10.0)];
    let mut said = |tabs: Option<f64>, stepdown: f64| {
        let mut cut = drawn_contour(&p, &[0], Side::On, None, tabs.is_some());
        cut.setup.as_mut().unwrap().tab_thickness = tabs.unwrap_or(1.0);
        p.tools.last_mut().unwrap().cutting[0].stepdown = stepdown;
        let said = said_of_the_contour(&mut p, vec![sides[0].clone(), sides[1].clone(), cut]);
        said.first().cloned().unwrap_or_default()
    };
    let from = |reach: &str, from: &str| {
        format!("The cut goes 14.4 mm deep, but \"t-short\" reaches only {reach} mm there: the material beside it stands from {from} mm.")
    };
    assert_eq!(said(None, 1.0), "");
    assert_eq!(said(None, 4.8), "");
    // Two laps of 7.2 mm: each is as much too deep, and the first is told.
    assert_eq!(said(None, 8.0), from("5", "0"));
    // Tabs whose tops lie 11 and 7.5 mm down.
    assert_eq!(said(Some(3.0), 1.0), "");
    let tall = said(Some(6.5), 1.0);
    assert!(tall.starts_with(&from("12.5", "7.5")), "{tall}");
}

/// What is left on the wall for a finishing pass stands beside the bit from
/// where the stock does, though all round it is gone: as the laps short of
/// the wall go down past it, and as it is taken. If this fails, that skin
/// rubs along the bit above its edges.
#[test]
fn the_skin_left_for_a_finishing_pass_counts_from_where_it_stands() {
    let circle = |r: f64| -> Vec<Point> {
        (0..180).map(|k| (k as f64 * 2.0).to_radians()).map(|a| [30.0 + r * a.cos(), 25.0 + r * a.sin()]).collect()
    };
    let mut hole = circle(13.0);
    hole.reverse();
    let round = Region::with_holes(crate::geom::fixtures::rect(8.0, 3.0, 52.0, 47.0), vec![hole]);
    let mut p = drawn_board(&[Region::new(circle(10.0)), Region::new(circle(10.05)), round]);
    let before = [drawn_pocket(&p, "within", &[1], 10.0), drawn_pocket(&p, "round", &[2], 10.0)];
    // None left, so little that it goes at once, and more, taken by the
    // row's stepdown.
    for (allowance, reaches) in [(0.0, true), (0.3, false), (0.5, false)] {
        let mut cut = drawn_contour(&p, &[0], Side::Outside, None, false);
        cut.setup.as_mut().unwrap().finish_allowance = allowance;
        let said = said_of_the_contour(&mut p, vec![before[0].clone(), before[1].clone(), cut]);
        assert_eq!(said.is_empty(), reaches, "{allowance}: {said:?}");
        assert!(reaches || said[0].contains("reaches only 5 mm there: the material beside it stands from 0 mm."), "{said:?}");
    }
}

/// A bit with a shank wider than it cuts, beside a wall its shank reaches
/// over and one it does not. If this fails, the shank is run into the
/// wood, or a cut it clears is refused.
#[test]
fn a_contours_wider_shank_must_clear_the_wood_within_its_reach() {
    use crate::geom::fixtures::rect;
    let mut p = drawn_board(&[Region::new(rect(20.0, 15.0, 40.0, 35.0)), Region::new(rect(13.0, 8.0, 47.0, 42.0))]);
    let cut = drawn_contour(&p, &[0], Side::Outside, Some(12.0), false);
    let all = drawn_pocket(&p, "pocket", &[1], 8.0);
    // The mill runs 4 mm out, and the pocket's wall is 3 mm further.
    for (shank, clears) in [(4.0, true), (9.8, true), (10.6, false)] {
        p.tools.last_mut().unwrap().shank_diameter = shank;
        let said = said_of_the_contour(&mut p, vec![all.clone(), cut.clone()]);
        assert_eq!(said.is_empty(), clears, "{shank}: {said:?}");
        assert!(clears || said[0].contains("stands from 0 mm. It stands so high near X"), "{said:?}");
    }
    // Where the shank begins higher, further up than the edges end.
    p.tools.last_mut().unwrap().shoulder_length = Some(12.0);
    assert_eq!(said_of_the_contour(&mut p, vec![all, cut]), [""; 0]);
}

/// Open lines, from a step that pocketed all round them and from one that
/// stopped short of an end. If this fails, the slot a line makes is not
/// measured, or is at its middle alone.
#[test]
fn a_short_bit_runs_along_a_line_only_where_all_of_its_way_is_low_enough() {
    use crate::geom::fixtures::rect;
    for (wall, reaches) in [(51.0, true), (41.0, false)] {
        let mut p = drawn_board(&[Region::new(rect(8.0, 10.0, wall, 40.0))]);
        let line = DesignRegion {
            open: true,
            id: 7,
            outer: vec![[15.0, 25.0], [30.0, 30.0], [40.0, 20.0]],
            holes: Vec::new(),
            ..p.design.as_ref().unwrap().regions[0].clone()
        };
        p.design.as_mut().unwrap().regions.push(line);
        let steps = vec![drawn_pocket(&p, "pocket", &[0], 10.0), drawn_contour(&p, &[7], Side::On, None, false)];
        let said = said_of_the_contour(&mut p, steps);
        assert_eq!(said.is_empty(), reaches, "{said:?}");
        assert!(reaches || said[0].contains("from 0 mm. It stands so high near X 41"), "{said:?}");
    }
}

/// A [`drawn_board`] whose last tool is a 4 mm ball end mill with flutes
/// 5 mm long, `t-ball`, and a contour with it on the shapes `ids`, as deep
/// as `depth`.
fn drawn_ball(shapes: &[Region], ids: &[u32], side: Side, depth: f64) -> (Project, Step) {
    let mut p = drawn_board(shapes);
    let short = p.tools.iter().find(|t| t.id == "t-short").unwrap().clone();
    p.tools.push(Tool { id: "t-ball".into(), name: "t-ball".into(), kind: ToolKind::BallEnd, ..short });
    let mut cut = drawn_contour(&p, ids, side, Some(depth), false);
    if let Task::Contour { tool_id, .. } = &mut cut.task {
        *tool_id = Some("t-ball".into());
    }
    (p, cut)
}

/// A ball's groove deeper than its flutes are long, round a square and
/// along a line, with the wood gone beside it and not: held to the wood
/// that stands beside it lap by lap, as an end mill is. If this fails, a
/// ball is buried past its flutes, or a groove it can cut is refused.
#[test]
fn a_short_ball_cuts_a_groove_only_where_the_wood_beside_it_is_low_enough() {
    for side in [Side::On, Side::Outside, Side::Inside] {
        let (mut p, cut) = drawn_ball(&square_and_its_sides(side), &[0], side, 12.0);
        assert!(stands_on_the_stock(&p, &cut));
        let all = drawn_pocket(&p, "pocket", &[1], 8.0);
        let refused = "The cut goes 12 mm deep, but \"t-ball\" reaches only 5 mm there: the material beside it stands from 0 mm.";
        assert_eq!(said_of_the_contour(&mut p, vec![cut.clone()]), [refused], "{side:?}");
        assert_eq!(said_of_the_contour(&mut p, vec![all.clone(), cut.clone()]), [""; 0], "{side:?}");
        // The file names the step it counts on.
        p.steps = vec![all, cut];
        let list = crate::timeline::timeline(&p).unwrap();
        let before = &list.files.last().unwrap().built.as_ref().unwrap().before;
        assert!(before.iter().any(|b| b.ends_with("Run this after \"pocket\" is done: it takes away material this file counts on being gone.")), "{before:?}");
    }
    use crate::geom::fixtures::rect;
    for (wall, reaches) in [(51.0, true), (41.0, false)] {
        let (mut p, cut) = drawn_ball(&[Region::new(rect(8.0, 10.0, wall, 40.0))], &[7], Side::On, 12.0);
        let line = DesignRegion {
            open: true,
            id: 7,
            outer: vec![[15.0, 25.0], [30.0, 30.0], [40.0, 20.0]],
            holes: Vec::new(),
            ..p.design.as_ref().unwrap().regions[0].clone()
        };
        p.design.as_mut().unwrap().regions.push(line);
        let pocket = drawn_pocket(&p, "pocket", &[0], 10.0);
        let said = said_of_the_contour(&mut p, vec![pocket, cut]);
        assert_eq!(said.is_empty(), reaches, "{said:?}");
        assert!(reaches || said[0].contains("from 0 mm. It stands so high near X 41"), "{said:?}");
    }
    // As shallow as its flutes, it stands on nothing.
    let (p, cut) = drawn_ball(&square_and_its_sides(Side::On), &[0], Side::On, 5.0);
    assert!(!stands_on_the_stock(&p, &cut));
}

/// The two kinds of bit a contour holds to its flutes, each with flutes
/// `flutes` mm long, not known where None: an end mill and a ball end
/// mill 2 mm wide.
fn bits_held_to_their_flutes(flutes: Option<f64>) -> [Tool; 2] {
    let mill = Tool { name: "Ø2 end mill".into(), flute_length: flutes, ..short_mill("t-held", 1.0, 2.0) };
    let ball = Tool { id: "t-held-ball".into(), name: "Ø2 ball".into(), kind: ToolKind::BallEnd, ..mill.clone() };
    [mill, ball]
}

/// A contour with `bit` round a square of a [`drawn_board`], 14 mm thick
/// with a through cut of 0.4 mm: `depth` deep, right through where None,
/// from `start`.
fn drawn_held(bit: &Tool, depth: Option<f64>, start: f64) -> Project {
    let mut p = drawn_board(&[Region::new(crate::geom::fixtures::rect(20.0, 15.0, 40.0, 35.0))]);
    p.tools.push(bit.clone());
    let mut cut = drawn_contour(&p, &[0], Side::Outside, depth, false);
    if let Task::Contour { tool_id, start_depth, .. } = &mut cut.task {
        (*tool_id, *start_depth) = (Some(bit.id.clone()), start);
    }
    p.steps = vec![cut];
    p
}

/// A contour with `bit` tied to the part of [`on_a_part`], on `shapes`,
/// with the depths `depths` typed for them.
fn tied_held(bit: &Tool, shapes: &[u32], depths: &[(u32, f64)]) -> Project {
    let mut p = on_a_part(vec![tied_contour("c", shapes.to_vec(), false)]);
    p.tools.push(bit.clone());
    if let Task::Contour { tool_id, .. } = &mut p.steps[0].task {
        *tool_id = Some(bit.id.clone());
    }
    tie_of(&mut p, "c").depths = depths.iter().copied().collect();
    p
}

/// What is said against the contour "c" of `p`, built in each way a file
/// of it is made: by itself, with no stock known; on a whole stock with
/// nothing cut from it, as one that stands on the stock is built; and as
/// the list makes it.
fn said_in_every_way(p: &Project) -> [Vec<String>; 3] {
    p.validate().unwrap();
    let alone = build(p, "c", Part::Pocket).err().unwrap_or_default();
    let (width, height) = p.design.as_ref().unwrap().placed_size();
    let fresh = crate::sim::HeightMap::new(width, height, 0.25);
    let on_a_fresh_stock = build_on(p, "c", Part::Pocket, None, Some(&fresh)).err().unwrap_or_default();
    let list = crate::timeline::timeline(p).unwrap();
    let listed = list.steps.iter().find(|went| went.step_id == "c").unwrap().errors.clone();
    [alone, on_a_fresh_stock, listed]
}

/// Drawn and tied contours deeper than the flutes of an end mill and a
/// ball end mill: typed, from a start, right through, past
/// the stock's bottom, to a shape's own depth, beside a shape as shallow
/// as the flutes or with nothing to cut. Each stands on the stock, and
/// is refused however its file is made: by itself from the surface, on
/// the stock by the wood beside it. If this fails, a bit is buried past
/// its flutes where the check from the surface is let go for the one
/// against the stock and that one does not run.
#[test]
fn a_contour_deeper_than_its_bits_flutes_is_refused_however_its_file_is_made() {
    let through_refused = ", which does not cut through the stock. Give the cut a depth.";
    let check = |p: &Project, bit: &Tool, deep: f64, through: bool, case: &str| {
        let flutes = bit.flute_length.unwrap();
        assert!(stands_on_the_stock(p, &p.steps[0]), "{} {case}", bit.id);
        let said = said_in_every_way(p);
        if through && bit.kind != ToolKind::FlatEnd {
            for said in &said {
                assert!(said.len() == 1 && said[0].ends_with(through_refused), "{} {case}: {said:?}", bit.id);
            }
            return;
        }
        let (deep, flutes, name) = (num(deep), num(flutes), &bit.name);
        let [alone, fresh, listed] = said;
        assert_eq!(alone, [format!("The cut goes {deep} mm deep, but the cutting edges of \"{name}\" are only {flutes} mm long.")], "{case}");
        let reaches = format!("The cut goes {deep} mm deep, but \"{name}\" reaches only {flutes} mm there: the material beside it stands from 0 mm.");
        assert_eq!(fresh, [reaches.clone()], "{case}");
        assert_eq!(listed, [reaches], "{case}");
    };
    for bit in bits_held_to_their_flutes(Some(5.0)) {
        for (depth, start, deep) in [(Some(8.0), 0.0, 8.0), (Some(8.0), 2.0, 8.0), (Some(5.001), 0.0, 5.001), (None, 0.0, 14.4)] {
            check(&drawn_held(&bit, depth, start), &bit, deep, depth.is_none(), &format!("drawn {depth:?} from {start}"));
        }
    }
    // Shape 11 starts 2 mm down, and goes to 5 by the part; 12 goes
    // right through it; 13 is the part's outline.
    for bit in bits_held_to_their_flutes(Some(2.0)) {
        let cases: [(&[u32], &[(u32, f64)], f64, bool); 7] = [
            (&[11], &[], 5.0, false),
            (&[13], &[(13, 3.0)], 3.0, false),
            (&[12], &[], 8.2, true),
            (&[12], &[(12, 9.0)], 9.0, true),
            (&[13, 11], &[(13, 2.0)], 5.0, false),
            (&[11, 13], &[(11, 2.0), (13, 3.0)], 3.0, false),
            (&[13, 12], &[(13, 2.0)], 8.2, true),
        ];
        for (shapes, depths, deep, through) in cases {
            check(&tied_held(&bit, shapes, depths), &bit, deep, through, &format!("tied {shapes:?} {depths:?}"));
        }
    }
}

/// Drawn and tied contours as deep as the flutes of each of the two
/// kinds, or with nothing deeper than them: nothing stands on the stock,
/// and each is made however its file is. If this fails, a cut a bit can
/// make is refused at its flutes' very length.
#[test]
fn a_contour_as_deep_as_its_bits_flutes_is_made_however_its_file_is_made() {
    for bit in bits_held_to_their_flutes(Some(5.0)) {
        for start in [0.0, 2.0] {
            let p = drawn_held(&bit, Some(5.0), start);
            assert!(!stands_on_the_stock(&p, &p.steps[0]), "{}", bit.id);
            assert_eq!(said_in_every_way(&p), <[Vec<String>; 3]>::default(), "{} from {start}", bit.id);
        }
    }
    for bit in bits_held_to_their_flutes(Some(2.0)) {
        let p = tied_held(&bit, &[13], &[(13, 2.0)]);
        assert!(!stands_on_the_stock(&p, &p.steps[0]), "{}", bit.id);
        assert_eq!(said_in_every_way(&p), <[Vec<String>; 3]>::default(), "{}", bit.id);
    }
}

/// The two kinds with no flute length known: an end mill and a ball end
/// mill are made, saying the depth could not be checked. If this fails,
/// a bit whose flutes are not known is refused, or made without a word.
#[test]
fn a_bit_whose_flutes_are_not_known_is_held_as_far_as_is_known_however_its_file_is_made() {
    for bit in bits_held_to_their_flutes(None) {
        let p = drawn_held(&bit, Some(8.0), 0.0);
        assert!(!stands_on_the_stock(&p, &p.steps[0]));
        assert_eq!(said_in_every_way(&p), <[Vec<String>; 3]>::default(), "{}", bit.id);
        let unknown = format!("The flute length of \"{}\" is unknown, so the depth could not be checked against it.", bit.name);
        assert!(build(&p, "c", Part::Pocket).unwrap().warnings.contains(&unknown), "{}", bit.id);
    }
}

/// The part of [`three_deep`], with each of its pockets a shape of its own
/// beside the outline.
fn pockets_as_shapes() -> Nested {
    let (n, _) = three_deep();
    let at = n.p.design.as_ref().unwrap().models[0].at;
    let (p, found) = with_every_shape(&three_nested_pockets(), placing(0.0, at), 12.0);
    let outline = found_id(&found, FeatureKind::Outline, 0.0);
    Nested { p, found, outline, ..n }
}

/// A contour tied to the part round two pockets one in the other, the
/// inner deeper than the bit's edges are long: the strip of the outer, cut
/// first by the same step, is gone as the bit gets to the inner, with the
/// middle pocketed by a step above. If this fails, a step does not count
/// what it cuts itself, or counts it where it does not cut it.
#[test]
fn a_contour_counts_what_its_own_shallower_shapes_have_cut_by_then() {
    let mut n = pockets_as_shapes();
    let [outer, inner] = [9.0, 6.0].map(|floor| found_id(&n.found, FeatureKind::Area, floor));
    n.p.tools.push(Tool { diameter: 8.0, shank_diameter: 8.0, ..short_mill("t-wide-short", 4.0, 8.0) });
    let contour = |shapes: &[u32]| {
        let mut step = tied_contour("c", shapes.to_vec(), false);
        if let Task::Contour { tool_id, .. } = &mut step.task {
            *tool_id = Some("t-wide-short".into());
        }
        step
    };
    // The inner lies 5 mm in from the outer. The middle, past 8 mm in
    // from the outer, is pocketed as deep as the outer.
    let mut middle = n.pocket("middle", &[], &[]);
    middle.from_model = None;
    middle.name = "middle".into();
    middle.task = Task::Pocket {
        depth: 3.0,
        start_depth: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        clearing_tool_ids: vec!["t-endmill".into()],
        rest: false,
    };
    let design = n.p.design.as_mut().unwrap();
    let template = design.regions[0].clone();
    design.regions.push(DesignRegion {
        id: 900,
        outer: crate::geom::fixtures::rect(31.0, 31.0, 59.0, 49.0),
        holes: Vec::new(),
        feature: None,
        ..template
    });
    middle.region_ids = vec![900];
    let both = n.safe(vec![middle.clone(), contour(&[outer, inner])]);
    assert_eq!(both.after("c"), ["Run this after \"middle\" is done: it takes away material this file counts on being gone."]);
    let wood = n.wood(vec![middle.clone(), contour(&[outer, inner])], "c", None).unwrap();
    assert_eq!([outer, inner].map(|id| wood.shapes[&id].reach_from), [0.0, 3.0]);
    // Without the outer in the step, or without the middle gone.
    for steps in [vec![middle, contour(&[inner])], vec![contour(&[outer, inner])]] {
        let went = n.went(steps.clone());
        let said = &went.step("c").errors;
        assert!(said[0].starts_with("The cut goes 6 mm deep, but \"Ø2×4\" reaches only 4 mm there: the material beside it stands from 0 mm."), "{said:?}");
        assert_eq!(n.wood(steps, "c", None).unwrap().shapes[&inner].reach_from, 0.0);
    }
}

/// A start typed for a contour tied to the part, with a bit that reaches
/// from there and one that does not. If this fails, the file does not say
/// which step takes away the wood it starts below, or a typed start is
/// taken for wood that is gone.
#[test]
fn a_typed_start_of_a_contour_names_the_step_it_counts_on_and_takes_no_wood_away() {
    let mut n = pockets_as_shapes();
    n.p.tools.push(short_mill("t-short", 4.0, 2.0));
    let inner = found_id(&n.found, FeatureKind::Area, 6.0);
    let outer = tied_pocket("outer", vec![found_id(&n.found, FeatureKind::Area, 9.0)], &["t-endmill"]);
    for tool in ["t-endmill", "t-short"] {
        let mut cut = tied_contour("c", vec![inner], false);
        if let Task::Contour { tool_id, .. } = &mut cut.task {
            *tool_id = Some(tool.into());
        }
        cut.from_model.as_mut().unwrap().starts = [(inner, 3.0)].into();
        assert!(stands_on_the_stock(&n.p, &cut));
        let went = n.safe(vec![outer.clone(), cut.clone()]);
        assert_eq!(went.after("c"), ["Run this after \"outer\" is done: it takes away material this file counts on being gone."], "{tool}");
        // With nothing gone above it, the long one goes fast into wood,
        // as the list says, and the short one does not reach.
        let went = n.went(vec![cut]);
        let said = &went.step("c").errors;
        assert_eq!(said.is_empty(), tool == "t-endmill", "{said:?}");
        assert!(said.is_empty() || said[0].ends_with("reaches only 4 mm there: the material beside it stands from 0 mm."), "{said:?}");
    }
}

/// The moves of a contour are those it has with long edges, whatever the
/// stock it is measured on, and one whose edges are long enough hangs on
/// no step above it. If this fails, how a contour is cut comes to hang on
/// how far its bit reaches.
#[test]
fn a_short_bits_contour_is_cut_by_the_moves_of_a_long_one() {
    let mut p = drawn_board(&square_and_its_sides(Side::Outside));
    let cut = drawn_contour(&p, &[0], Side::Outside, None, true);
    p.steps = vec![drawn_pocket(&p, "pocket", &[1], 11.0), cut.clone()];
    let part = |p: &Project| {
        let list = crate::timeline::timeline(p).unwrap();
        (**list.steps[1].part.as_ref().unwrap()).clone().unwrap()
    };
    let short = part(&p);
    assert!(stands_on_the_stock(&p, &cut));
    p.tools.last_mut().unwrap().flute_length = Some(40.0);
    let long = part(&p);
    assert!(!stands_on_the_stock(&p, &cut));
    assert_eq!(short.program.moves, long.program.moves);
    assert_eq!(long, build(&p, "c", Part::Pocket).unwrap());
    assert!(long.before.iter().all(|said| !said.contains("counts on being gone")));
}

/// Contours of random shapes, on stocks pocketed at random before them,
/// with short edges and wide shanks: none that is made gives a fault of its
/// edges or its shank as it is simulated, and every one that is refused is
/// made with edges longer by what it lacks. If this fails, how far a bit
/// reaches beside a contour is measured otherwise than it is cut.
#[test]
fn every_contour_a_short_bit_is_let_make_simulates_clean_and_one_refused_lacks_what_is_said() {
    use crate::geom::fixtures::{rect, rect_cw};
    let mut seed = 20261213u64;
    let mut draw = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let (mut made, mut refused) = (0, 0);
    for turn in 0..40 {
        let r = |draw: &mut dyn FnMut(usize) -> usize, least: usize, wide: usize| -> [f64; 4] {
            let (w, h) = ((least + draw(wide)) as f64, (least + draw(wide)) as f64);
            let (x, y) = (4.0 + draw(40) as f64, 4.0 + draw(30) as f64);
            [x, y, (x + w).min(57.0), (y + h).min(47.0)]
        };
        let [a, b, c, d] = r(&mut draw, 14, 16);
        let circle: Vec<Point> = (0..72)
            .map(|k| (k as f64 * 5.0).to_radians())
            .map(|t| [30.0 + 9.0 * t.cos(), 25.0 + 9.0 * t.sin()])
            .collect();
        let cut = match draw(3) {
            0 => Region::new(circle),
            1 => Region::with_holes(rect(20.0, 15.0, 42.0, 35.0), vec![rect_cw(26.0, 20.0, 36.0, 30.0)]),
            _ => Region::new(rect(a, b, c, d)),
        };
        // Round all of it, and more of the board.
        let near = |shape: &Region, by: f64| {
            let mut out = offset(std::slice::from_ref(shape), by).remove(0);
            out.holes.clear();
            out
        };
        let grown = [near(&cut, 5.0), near(&cut, 9.0), near(&cut, -2.0)];
        let [e, f, g, h] = r(&mut draw, 10, 40);
        let mut p = drawn_board(&[vec![cut], grown.to_vec(), vec![Region::new(rect(e, f, g, h))]].concat());
        let mut line = p.design.as_ref().unwrap().regions[0].clone();
        (line.open, line.id, line.outer, line.holes) =
            (true, 7, vec![[a, b], [a + 12.0, b + 3.0], [a + 10.0, b + 14.0]], Vec::new());
        p.design.as_mut().unwrap().regions.push(line);
        let side = [Side::Outside, Side::Inside, Side::On][draw(3)];
        let depth = [None, Some(12.0), Some(9.5)][draw(3)];
        let mut contour = drawn_contour(&p, [&[7][..], &[0, 7], &[0], &[0], &[0], &[0], &[0]][draw(7)], side, depth, draw(2) == 0);
        let setup = contour.setup.as_mut().unwrap();
        setup.finish_allowance = [0.0, 0.1, 0.3, 0.6][draw(4)];
        setup.ramp_angle = [0.0, 3.0, 20.0][draw(3)];
        setup.tab_thickness = [1.0, 3.0, 7.0][draw(3)];
        let mut steps: Vec<Step> = (0..1 + draw(3))
            .map(|k| {
                let on = [1, 2, 2, 3, 4][draw(5)];
                drawn_pocket(&p, &format!("p{k}"), &[on], [2.0, 5.0, 8.5, 10.0][draw(4)])
            })
            .collect();
        steps.push(contour);
        let tool = p.tools.last_mut().unwrap();
        tool.flute_length = Some([3.0, 5.0, 7.5, 9.0][draw(4)]);
        tool.shank_diameter = [4.0, 4.0, 6.0, 12.0][draw(4)];
        tool.cutting[0].stepdown = [0.7, 1.5, 4.0, 9.0][draw(4)];
        p.steps = steps;
        p.validate().unwrap();
        for again in [false, true] {
            let list = crate::timeline::timeline(&p).unwrap();
            let last = list.steps.last().unwrap();
            let Some(why) = last.errors.first() else {
                assert_eq!(last.problems, [], "turn {turn}");
                // Nor run by itself, where what it counts on is gone.
                let own = simulated((**last.part.as_ref().unwrap()).clone().unwrap());
                assert_eq!(own.problems, [], "turn {turn}");
                made += usize::from(!again);
                break;
            };
            assert!(!again, "turn {turn}: {why}");
            let Some((goes, rest)) = why.strip_prefix("The cut goes ").and_then(|s| s.split_once(" mm deep, but \"t-short\" reaches only ")) else {
                // Too wide for the shape.
                break;
            };
            let reach: f64 = rest.split(' ').next().unwrap().parse().unwrap();
            let lacks = goes.parse::<f64>().unwrap() - reach;
            assert!(lacks > 0.0, "turn {turn}: {why}");
            let tool = p.tools.last_mut().unwrap();
            tool.flute_length = tool.flute_length.map(|flutes| flutes + lacks + 0.001);
            refused += 1;
        }
    }
    assert!(made > 10 && refused > 10, "{made} {refused}");
}

/// Thirty pegs side by side in one contour, on a floor pocketed round all
/// of them and round some. If this fails, the waste between two of them is
/// counted though the bit has cut it, the file run by itself counts on too
/// little, or the many shapes take minutes.
#[test]
fn a_contour_round_many_shapes_side_by_side_is_measured_at_each_where_it_reaches() {
    a_contour_round_many_shapes(30, true);
}

/// The second case of the one above: the strip the mill runs in leaves a
/// peg's waste, and the file is refused.
#[test]
fn a_contour_round_many_shapes_side_by_side_is_measured_at_each_where_it_is_refused() {
    a_contour_round_many_shapes(31, false);
}

fn a_contour_round_many_shapes(on: u32, reaches: bool) {
    let peg = |k: usize| -> Region {
        let at = [10.0 + 8.0 * (k % 6) as f64, 9.0 + 8.0 * (k / 6) as f64];
        Region::new((0..48).map(|k| (k as f64 * 7.5).to_radians()).map(|a| [at[0] + 1.5 * a.cos(), at[1] + 1.5 * a.sin()]).collect())
    };
    let mut shapes: Vec<Region> = (0..30).map(peg).collect();
    shapes.extend([60.0, 33.0].map(|wide| Region::new(crate::geom::fixtures::rect(-1.0, -1.0, wide + 1.0, 51.0))));
    let mut p = drawn_board(&shapes);
    p.tools.last_mut().unwrap().cutting[0].stepdown = 4.0;
    let cut = drawn_contour(&p, &(0..30).collect::<Vec<_>>(), Side::Outside, Some(12.0), false);
    let steps = vec![drawn_pocket(&p, "pocket", &[on], 8.0), cut.clone()];
    let said = said_of_the_contour(&mut p, steps);
    assert_eq!(said.is_empty(), reaches, "{said:?}");
    if reaches {
        let built = crate::timeline::listed_part(&p, "c", &mut Default::default()).unwrap().unwrap();
        assert_eq!(simulated(built).problems, []);
    } else {
        let x = said[0].split(" near X ").nth(1).and_then(|s| s.split(' ').next()).and_then(|x| x.parse::<f64>().ok());
        assert!(x.is_some_and(|x| x > 34.0), "{said:?}");
    }
}
