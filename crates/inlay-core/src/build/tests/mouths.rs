use super::*;

// A piece of a split area cut on its own runs out through its mouths into
// the pieces beyond them that are cleared at least as deep (build/mouths.rs),
// and keeps the mouth for a wall where they are not.

/// A plate 60 by 30, 10 high, with a pocket from (10, 8) to (50, 22) whose
/// floor is at height 3, and notches in its walls with their floors at
/// height 6 (5 wide and 6 deep, 4 wide and 4 deep in the top wall, 5 wide
/// and 5 deep in the bottom one): the notches are the floors of their
/// height, apart, and what lies between them over the pocket is a piece of
/// that height, called the floor here.
fn notched_part() -> Vec<crate::model::Triangle> {
    part_of_steps(
        [60.0, 30.0],
        &[
            ([0.0, 0.0, 60.0, 30.0], 10.0),
            ([10.0, 8.0, 50.0, 22.0], 3.0),
            ([14.0, 22.0, 19.0, 28.0], 6.0),
            ([30.0, 22.0, 34.0, 26.0], 6.0),
            ([24.0, 3.0, 29.0, 8.0], 6.0),
        ],
    )
}

/// The keys' ends of the floor's piece and of the three notches.
const FLOOR: &str = "/p@30.00,15.00";
const NOTCHES: [&str; 3] = ["/p@16.50,25.00", "/p@32.00,24.00", "/p@26.50,5.50"];

/// The part placed at (20, 20), turned `turn`, in a stock as thick as the
/// part is high, so the floor is 4 deep and the pocket below it 7: the
/// project and its outline's id.
fn notched(turn: f64) -> (Project, u32) {
    let (p, found) = with_features(&notched_part(), placing(turn, [20.0, 20.0]), 10.0);
    (p, found_id(&found, FeatureKind::Outline, 0.0))
}

fn area(p: &Project, outline: u32, suffix: &str) -> crate::project::FlatArea {
    let areas = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    areas.iter().find(|a| a.key.ends_with(suffix)).unwrap_or_else(|| panic!("{suffix}: {:?}", areas.iter().map(|a| &a.key).collect::<Vec<_>>())).clone()
}

fn key(p: &Project, outline: u32, suffix: &str) -> String {
    area(p, outline, suffix).key
}

fn depth_typed(depth: f64) -> crate::project::LevelEnds {
    crate::project::LevelEnds { start: None, depth: Some(depth) }
}

/// A notch's mouth on the stock: where it starts, along it, square to it
/// into the notch, and how wide it is. Found as the two points the notch's
/// piece and the piece beyond it have both.
struct Mouth {
    a: Point,
    along: Point,
    into: Point,
    width: f64,
}

impl Mouth {
    fn of(p: &Project, outline: u32, notch: &str) -> Mouth {
        Mouth::onto(p, outline, notch, FLOOR)
    }

    /// The mouth of the notch keyed `notch` onto the piece keyed `beyond`.
    fn onto(p: &Project, outline: u32, notch: &str, beyond: &str) -> Mouth {
        let (notch, floor) = (area(p, outline, notch), area(p, outline, beyond));
        let shared: Vec<Point> = notch.outer.iter().copied().filter(|q| floor.outer.iter().any(|f| distance(*f, *q) < 1e-9)).collect();
        assert_eq!(shared.len(), 2, "{shared:?}");
        let (a, b) = (shared[0], shared[1]);
        let width = distance(a, b);
        let along = [(b[0] - a[0]) / width, (b[1] - a[1]) / width];
        let centre = notch.outer.iter().fold([0.0, 0.0], |c, q| [c[0] + q[0], c[1] + q[1]]);
        let centre = [centre[0] / notch.outer.len() as f64, centre[1] / notch.outer.len() as f64];
        let mut into = [-along[1], along[0]];
        if (centre[0] - a[0]) * into[0] + (centre[1] - a[1]) * into[1] < 0.0 {
            into = [-into[0], -into[1]];
        }
        Mouth { a, along, into, width }
    }

    /// The point `u` along the mouth from its start and `v` into the notch.
    fn at(&self, u: f64, v: f64) -> Point {
        [self.a[0] + u * self.along[0] + v * self.into[0], self.a[1] + u * self.along[1] + v * self.into[1]]
    }
}

/// The steps `steps` built in turn and simulated on one block: the block,
/// and every problem the simulation found.
fn simulated(p: &Project, steps: &[&str]) -> (crate::sim::HeightMap, Vec<String>) {
    let mut map: Option<crate::sim::HeightMap> = None;
    let mut problems = Vec::new();
    for id in steps {
        let built = build(p, id, Part::Pocket).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let tools = built.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
        let map = map.get_or_insert_with(|| crate::sim::HeightMap::new(built.stock.width, built.stock.height, 0.1));
        let found = crate::sim::simulate_onto(map, &built.interpreted, &tools, built.stock.thickness);
        problems.extend(found.into_iter().map(|q| format!("{id}: {}", q.message)));
    }
    (map.unwrap(), problems)
}

/// Every cell of the block from `u` to `u1` along the mouth and from `v` to
/// `v1` into the notch, a tenth apart, stands `want` below the surface.
fn stands(map: &crate::sim::HeightMap, mouth: &Mouth, (u0, u1): (f64, f64), (v0, v1): (f64, f64), want: f64, what: &str) {
    let mut checked = 0;
    let mut u = u0;
    while u <= u1 + 1e-9 {
        let mut v = v0;
        while v <= v1 + 1e-9 {
            let q = mouth.at(u, v);
            let z = map.sample(q[0], q[1]).unwrap() as f64;
            assert!((z + want).abs() < 0.01, "{what}: {z} at {u:.1} along, {v:.1} in ({q:?}), wanted {}", -want);
            checked += 1;
            v += 0.1;
        }
        u += 0.1;
    }
    assert!(checked > 0);
}

/// At each notch's mouth: the notch cut `notch` deep right to its walls and
/// across the mouth, the floor `floor` deep up to the mouth and past its
/// ends, and the walls beside the notch not cut.
fn mouths_clear(map: &crate::sim::HeightMap, p: &Project, outline: u32, notch: f64, floor: f64, what: &str) {
    for suffix in NOTCHES {
        let m = Mouth::of(p, outline, suffix);
        let w = m.width;
        stands(map, &m, (0.1, w - 0.1), (0.1, 0.8), notch, &format!("{what}, notch {suffix} by its mouth"));
        stands(map, &m, (-1.0, w + 1.0), (-0.8, -0.1), floor, &format!("{what}, the floor by notch {suffix}"));
        stands(map, &m, (-0.8, -0.2), (0.2, 2.0), 0.0, &format!("{what}, the wall beside notch {suffix}"));
        stands(map, &m, (w + 0.2, w + 0.8), (0.2, 2.0), 0.0, &format!("{what}, the wall beside notch {suffix}"));
    }
}

/// One step: the floor to its own 4 mm and the pocket below it to 7, the
/// notches to 2 mm. Each notch runs out through its mouth into the floor,
/// which is cut deeper: its corners at the mouth are square, nothing is left
/// along the mouth, and nothing is cut deeper or wider than asked. If this fails, a notch cut
/// to another depth than its floor in one step keeps round corners at its
/// mouth, or is carried where it may not go.
#[test]
fn notches_cut_shallower_than_their_floor_in_one_step_run_out_through_the_mouth() {
    for turn in [0.0, 30.0] {
        let (mut p, outline) = notched(turn);
        p.steps = vec![tied_pocket("a", vec![outline], &["t-endmill"])];
        let typed = NOTCHES.iter().map(|n| (key(&p, outline, n), depth_typed(2.0))).collect();
        tie_of(&mut p, "a").level_cuts = [(outline, typed)].into();
        let (map, problems) = simulated(&p, &["a"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        mouths_clear(&map, &p, outline, 2.0, 7.0, &format!("turned {turn}"));
    }
}

/// The floor by one step with a 6 mm end mill, then the notches by a later
/// one with a 3.175 mm one: each notch runs out through its mouth into the
/// floor cleared before it, and nothing is left at the mouth. The same file
/// twice. If this fails, a notch cut after its floor keeps round corners
/// at its mouth.
#[test]
fn notches_cut_after_their_floor_run_out_through_the_mouth() {
    for turn in [0.0, 30.0] {
        let (mut p, outline) = notched(turn);
        p.steps = vec![tied_pocket("a", vec![outline], &["t-six"]), tied_pocket("b", vec![outline], &["t-endmill"])];
        tie_of(&mut p, "a").levels = [(outline, vec![key(&p, outline, FLOOR)])].into();
        let notches = NOTCHES.iter().map(|n| key(&p, outline, n)).collect();
        tie_of(&mut p, "b").levels = [(outline, notches)].into();
        let (map, problems) = simulated(&p, &["a", "b"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        mouths_clear(&map, &p, outline, 4.0, 4.0, &format!("turned {turn}"));
        assert!(build(&p, "b", Part::Pocket).unwrap().gcode == build(&p, "b", Part::Pocket).unwrap().gcode);
    }
}

/// Both lists of the two tests above, taken through by the list against
/// the part: no step cuts into it, and none has a problem. If this fails,
/// a notch carried through its mouth cuts into the part.
#[test]
fn the_list_finds_no_cut_into_the_part_where_notches_run_out_through_their_mouths() {
    let mut nested = Nested::of(&notched_part(), 10.0);
    let outline = nested.outline;
    let p = nested.p.clone();
    let notches: Vec<String> = NOTCHES.iter().map(|n| key(&p, outline, n)).collect();
    let mut one = tied_pocket("a", vec![outline], &["t-endmill"]);
    one.from_model.as_mut().unwrap().level_cuts = [(outline, notches.iter().map(|k| (k.clone(), depth_typed(2.0))).collect())].into();
    let mut first = tied_pocket("a", vec![outline], &["t-six"]);
    first.from_model.as_mut().unwrap().levels = [(outline, vec![key(&p, outline, FLOOR)])].into();
    let mut then = tied_pocket("b", vec![outline], &["t-endmill"]);
    then.from_model.as_mut().unwrap().levels = [(outline, notches.clone())].into();
    for steps in [vec![one], vec![first, then]] {
        let went = nested.safe(steps);
        for step in &went.list.steps {
            assert!(!step.against.is_empty() && step.against.iter().all(|a| a.cut_into.is_none()), "{}: {:?}", step.step_id, step.against);
        }
    }
}

/// A notch cut alone in material no step clears: its mouth stays a wall.
/// The floor beyond it is not touched, and the tool leaves its radius in
/// the notch's two corners at the mouth, as in any corner of a pocket. If
/// this fails, a notch cut alone cuts into the floor nobody asked to clear.
#[test]
fn a_notch_cut_alone_in_uncut_material_keeps_its_mouth_a_wall() {
    for turn in [0.0, 30.0] {
        let (mut p, outline) = notched(turn);
        p.steps = vec![tied_pocket("b", vec![outline], &["t-endmill"])];
        tie_of(&mut p, "b").levels = [(outline, vec![key(&p, outline, NOTCHES[0])])].into();
        let (map, problems) = simulated(&p, &["b"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        let m = Mouth::of(&p, outline, NOTCHES[0]);
        let w = m.width;
        stands(&map, &m, (-3.0, w + 3.0), (-3.0, -0.1), 0.0, &format!("turned {turn}, the floor"));
        // Round in its corners at the mouth, cut square across the middle.
        stands(&map, &m, (0.1, 0.3), (0.1, 0.3), 0.0, &format!("turned {turn}, a corner"));
        stands(&map, &m, (w - 0.3, w - 0.1), (0.1, 0.3), 0.0, &format!("turned {turn}, a corner"));
        stands(&map, &m, (1.7, w - 1.7), (0.1, 3.0), 4.0, &format!("turned {turn}, the notch"));
        // Picked alone after the floor was cut by an earlier step that is
        // left out of the files, the same.
        p.steps.insert(0, tied_pocket("a", vec![outline], &["t-six"]));
        tie_of(&mut p, "a").levels = [(outline, vec![key(&p, outline, FLOOR)])].into();
        p.steps[0].suppressed = true;
        let (again, _) = simulated(&p, &["b"]);
        assert!(again.z == map.z, "turned {turn}: a step left out counts as clearing the floor");
    }
}

/// One step: the floor typed to 2 mm, the notches to their own 4 mm, the
/// pocket below not picked. Seen
/// from a notch the floor is not cleared as deep: its mouth stays a wall
/// below 2 mm. Seen from the floor each notch is: the floor runs out
/// through the mouth, down to 2 mm only. Nothing of the floor is cut below
/// 2 mm. If this fails, a piece is carried into one cleared shallower, or
/// cut deeper than asked.
#[test]
fn a_floor_cut_shallower_than_its_notches_runs_into_them_and_no_deeper() {
    for turn in [0.0, 30.0] {
        let (mut p, outline) = notched(turn);
        p.steps = vec![tied_pocket("a", vec![outline], &["t-endmill"])];
        let picked = std::iter::once(FLOOR).chain(NOTCHES).map(|n| key(&p, outline, n)).collect();
        tie_of(&mut p, "a").levels = [(outline, picked)].into();
        tie_of(&mut p, "a").level_cuts = [(outline, [(key(&p, outline, FLOOR), depth_typed(2.0))].into())].into();
        let (map, problems) = simulated(&p, &["a"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        for suffix in NOTCHES {
            let m = Mouth::of(&p, outline, suffix);
            let w = m.width;
            let what = format!("turned {turn}, notch {suffix}");
            stands(&map, &m, (-1.0, w + 1.0), (-3.0, -0.1), 2.0, &format!("{what}: the floor"));
            // Its corners at the mouth taken down to the floor's 2 mm by the
            // floor's tool, and no further.
            stands(&map, &m, (0.1, 0.3), (0.1, 0.3), 2.0, &format!("{what}: a corner"));
            stands(&map, &m, (w - 0.3, w - 0.1), (0.1, 0.3), 2.0, &format!("{what}: a corner"));
            stands(&map, &m, (1.7, w - 1.7), (0.1, 2.0), 4.0, &format!("{what}: the notch"));
            stands(&map, &m, (-0.8, -0.2), (0.2, 2.0), 0.0, &format!("{what}: the wall beside it"));
        }
    }
}

/// A notch whose cut is typed to start below where the floor's began: the
/// floor's tool may have left its corners standing above that start, so
/// the notch is not carried into it, and its tool keeps off the mouth. If
/// this fails, a piece is cut from its start where material may stand
/// above it.
#[test]
fn a_notch_that_starts_below_where_its_floor_began_is_not_carried() {
    let (mut p, outline) = notched(0.0);
    p.steps = vec![tied_pocket("a", vec![outline], &["t-six"]), tied_pocket("b", vec![outline], &["t-endmill"])];
    tie_of(&mut p, "a").levels = [(outline, vec![key(&p, outline, FLOOR)])].into();
    let notch = key(&p, outline, NOTCHES[0]);
    tie_of(&mut p, "b").levels = [(outline, vec![notch.clone()])].into();
    tie_of(&mut p, "b").level_cuts = [(outline, [(notch, crate::project::LevelEnds { start: Some(1.0), depth: None })].into())].into();
    let built = build(&p, "b", Part::Pocket).unwrap();
    let radius = 3.175 / 2.0;
    // The notch lies from (34, 42) to (39, 48) on the stock, its mouth along y = 42.
    let below: Vec<[f64; 3]> = cuts(&built).into_iter().filter(|q| q[2] < -1.01).collect();
    assert!(!below.is_empty());
    for q in &below {
        assert!(q[1] >= 42.0 + radius - 1e-3 && q[0] >= 34.0 + radius - 1e-3 && q[0] <= 39.0 - radius + 1e-3, "{q:?}");
    }
    // From the floor's start, it is.
    tie_of(&mut p, "b").level_cuts.clear();
    let built = build(&p, "b", Part::Pocket).unwrap();
    assert!(cuts(&built).iter().any(|q| q[2] < -1.01 && q[1] < 42.0 + radius - 0.1));
}

/// What a piece takes in of its neighbour lies within it, near the mouth,
/// within the reach asked, and touches the mouth; pieces that meet at a
/// point alone, or not at all, take nothing.
#[test]
fn a_piece_takes_in_only_what_of_its_neighbour_lies_by_the_mouth() {
    use crate::build::mouths::beyond_the_mouth;
    let stock = Region::new(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]);
    // A notch 4 wide above a floor 40 wide, turned off the square.
    let turn = |q: Point| {
        let (s, c) = 0.3f64.sin_cos();
        [50.0 + q[0] * c - q[1] * s, 50.0 + q[0] * s + q[1] * c]
    };
    let ring = |points: &[Point]| points.iter().map(|q| turn(*q)).collect::<Vec<_>>();
    let floor = Region::new(ring(&[[-20.0, -10.0], [20.0, -10.0], [20.0, 0.0], [2.0, 0.0], [-2.0, 0.0], [-20.0, 0.0]]));
    let notch = Region::new(ring(&[[-2.0, 0.0], [2.0, 0.0], [2.0, 6.0], [-2.0, 6.0]]));
    let taken = beyond_the_mouth(&notch, &floor, 3.0, &stock, &[]);
    assert_eq!(taken.len(), 1);
    let both = [notch.clone(), floor.clone()];
    let in_floor = |taken: &[Region]| -> f64 { taken.iter().flat_map(|r| difference(r, std::slice::from_ref(&notch))).map(|r| r.area()).sum() };
    // Within 3 of the mouth, inside the floor: a box 4 by 3 and a quarter
    // circle of 3 at each end, to the rounding of the arcs; and the notch's
    // own side, 4 by 3.
    let want = 4.0 * 3.0 + std::f64::consts::PI * 9.0 / 2.0;
    assert!((in_floor(&taken) - want).abs() < 0.1, "{} against {want}", in_floor(&taken));
    let own: f64 = intersection(&taken[0], std::slice::from_ref(&notch)).iter().map(Region::area).sum();
    assert!((own - 12.0).abs() < 1e-6, "{own}");
    assert!(difference(&taken[0], &both).iter().map(Region::area).sum::<f64>() < 1e-6);
    // Within the stock alone.
    let half = Region::new(vec![[0.0, 0.0], [51.0, 0.0], [51.0, 100.0], [0.0, 100.0]]);
    let cut_off = in_floor(&beyond_the_mouth(&notch, &floor, 3.0, &half, &[]));
    assert!(cut_off < want - 1.0 && cut_off > 0.0, "{cut_off}");
    // A square that meets the floor at a corner alone, and one apart.
    let corner = Region::new(ring(&[[20.0, 0.0], [24.0, 0.0], [24.0, 4.0], [20.0, 4.0]]));
    assert!(beyond_the_mouth(&corner, &floor, 3.0, &stock, &[]).is_empty());
    let apart = Region::new(ring(&[[30.0, 0.0], [34.0, 0.0], [34.0, 4.0], [30.0, 4.0]]));
    assert!(beyond_the_mouth(&apart, &floor, 3.0, &stock, &[]).is_empty());
}

/// Step "b" cuts notch 0 alone, and step "a", before it, the floor with
/// the 6 mm end mill: whether notch 0, turned 0, runs out through its
/// mouth into the floor. It lies from (34, 42) to (39, 48) on the stock,
/// its mouth along y = 42: carried, the tool goes below 1 mm beyond the
/// mouth; not, it keeps its radius off it there.
fn notch_carried(p: &Project) -> bool {
    let built = build(p, "b", Part::Pocket).unwrap();
    let radius = 3.175 / 2.0;
    let below: Vec<[f64; 3]> = cuts(&built).into_iter().filter(|q| q[2] < -1.01).collect();
    assert!(!below.is_empty());
    assert!(below.iter().all(|q| q[0] >= 34.0 + radius - 1e-3 && q[0] <= 39.0 - radius + 1e-3 || q[1] < 42.0), "{below:?}");
    below.iter().any(|q| q[1] < 42.0 + radius - 0.1)
}

/// The floor by step "a", the notch alone by step "b", in the notched part
/// turned 0: the project, its outline's id and the notch's key.
pub(crate) fn floor_then_notch() -> (Project, u32, String) {
    let (mut p, outline) = notched(0.0);
    p.steps = vec![tied_pocket("a", vec![outline], &["t-six"]), tied_pocket("b", vec![outline], &["t-endmill"])];
    tie_of(&mut p, "a").levels = [(outline, vec![key(&p, outline, FLOOR)])].into();
    let notch = key(&p, outline, NOTCHES[0]);
    tie_of(&mut p, "b").levels = [(outline, vec![notch.clone()])].into();
    (p, outline, notch)
}

/// A floor typed to start below where the notch starts: the notch is not
/// carried into it, for it would cut, beside the mouth, the top the floor
/// was typed to leave. Nor where the notch is typed to start below the
/// floor (the test above). From the same start, it is. If this fails, a
/// piece cuts heights its neighbour was not cut through.
#[test]
fn a_notch_is_carried_only_into_a_floor_cut_from_where_it_starts() {
    let (mut p, outline, _) = floor_then_notch();
    assert!(notch_carried(&p), "from the same start");
    let floor = key(&p, outline, FLOOR);
    tie_of(&mut p, "a").level_cuts = [(outline, [(floor.clone(), crate::project::LevelEnds { start: Some(1.0), depth: None })].into())].into();
    assert!(!notch_carried(&p), "the floor typed to start lower");
    // Both typed to start at 1: carried.
    let notch = key(&p, outline, NOTCHES[0]);
    tie_of(&mut p, "b").level_cuts = [(outline, [(notch, crate::project::LevelEnds { start: Some(1.0), depth: None })].into())].into();
    let built = build(&p, "b", Part::Pocket).unwrap();
    assert!(cuts(&built).iter().any(|q| q[2] < -1.01 && q[1] < 42.0 + 3.175 / 2.0 - 0.1), "both from 1");
}

/// A floor cleared before the notch by a step that does not count: on
/// another part's outline with the same keys, tied down to the part, or
/// typed to end shallower than the notch. The notch keeps its mouth a
/// wall. Typed to end where the part has it, it counts. If this
/// fails, a notch runs out into a floor no step in the files clears as
/// deep.
#[test]
fn a_notch_is_not_carried_into_a_floor_an_earlier_step_does_not_clear_as_deep() {
    // Another part's outline, the same part moved away, its floor cleared.
    let (mut p, outline, _) = floor_then_notch();
    let design = p.design.as_mut().unwrap();
    let mut other = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
    other.id = 900;
    other.outer = other.outer.iter().map(|q| [q[0] + 200.0, q[1]]).collect();
    design.regions.push(other);
    p.steps[0].region_ids = vec![900];
    tie_of(&mut p, "a").levels = [(900, vec![key(&p, outline, FLOOR)])].into();
    assert!(!notch_carried(&p), "on another outline");
    // Tied down to the part.
    let (mut p, _, _) = floor_then_notch();
    tie_of(&mut p, "a").to_model = Some(crate::project::ToModel::default());
    assert!(!notch_carried(&p), "down to the part");
    // Typed to end shallower, and at its own end.
    let (mut p, outline, _) = floor_then_notch();
    let floor = key(&p, outline, FLOOR);
    for (depth, carried) in [(3.0, false), (4.0, true)] {
        tie_of(&mut p, "a").level_cuts = [(outline, [(floor.clone(), depth_typed(depth))].into())].into();
        assert_eq!(notch_carried(&p), carried, "the floor typed to {depth}");
    }
}

/// The floor, the pocket below it and the notches in one step with a 6 mm
/// end mill, wider than any notch, the notches typed 2 deep: each is carried
/// into the floor and
/// cut as far as the tool reaches from the mouth, no deeper than 2, with
/// the walls beside it standing. The list finds no cut into the part. If
/// this fails, a tool too wide for a notch cuts past it when it is carried.
#[test]
fn a_tool_wider_than_the_notches_cuts_them_from_the_mouth_and_no_further() {
    for turn in [0.0, 30.0] {
        let (mut p, outline) = notched(turn);
        p.steps = vec![tied_pocket("a", vec![outline], &["t-six"])];
        let typed = NOTCHES.iter().map(|n| (key(&p, outline, n), depth_typed(2.0))).collect();
        tie_of(&mut p, "a").level_cuts = [(outline, typed)].into();
        let (map, problems) = simulated(&p, &["a"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        for suffix in NOTCHES {
            let m = Mouth::of(&p, outline, suffix);
            let w = m.width;
            let what = format!("turned {turn}, notch {suffix}");
            stands(&map, &m, (-1.0, w + 1.0), (-0.8, -0.1), 7.0, &format!("{what}: the floor"));
            stands(&map, &m, (-0.8, -0.2), (0.2, 2.0), 0.0, &format!("{what}: the wall beside it"));
            stands(&map, &m, (w + 0.2, w + 0.8), (0.2, 2.0), 0.0, &format!("{what}: the wall beside it"));
            // Nowhere in the notch deeper than 2.
            let mut v = 0.1;
            while v < 3.9 {
                let mut u = 0.1;
                while u < w - 0.1 {
                    let q = m.at(u, v);
                    let z = map.sample(q[0], q[1]).unwrap() as f64;
                    assert!(z >= -2.0 - 0.01, "{what}: {z} at {u:.1} along, {v:.1} in");
                    u += 0.1;
                }
                v += 0.1;
            }
        }
    }
    let mut nested = Nested::of(&notched_part(), 10.0);
    let outline = nested.outline;
    let p = nested.p.clone();
    let mut one = tied_pocket("a", vec![outline], &["t-six"]);
    one.from_model.as_mut().unwrap().level_cuts = [(outline, NOTCHES.iter().map(|n| (key(&p, outline, n), depth_typed(2.0))).collect())].into();
    let went = nested.safe(vec![one]);
    for step in &went.list.steps {
        assert!(!step.against.is_empty() && step.against.iter().all(|a| a.cut_into.is_none()), "{}: {:?}", step.step_id, step.against);
    }
}

// The part the owner's is like: notches whose floors are part-way down,
// open onto a slot right through the plate, cut after the slot.

/// [`super::pieces::slotted_part`] placed at (20, 20), turned `turn`, in a
/// stock 3 thick, as high as the part: the project, its outline's id and
/// the id of the way right through it, the slot.
fn slotted(turn: f64) -> (Project, u32, u32) {
    let (p, found) = with_features(&super::pieces::slotted_part(), placing(turn, [20.0, 20.0]), 3.0);
    (p, found_id(&found, FeatureKind::Outline, 0.0), found_id(&found, FeatureKind::Area, 0.0))
}

/// A pocket `id` on the slot with the 6 mm end mill, right through, started
/// at the stock's top as typed: the material over the slot down to the
/// notches' floors, which is the slot's level of the outline, goes with it.
fn slot_through(id: &str, slot: u32) -> Step {
    let mut step = tied_pocket(id, vec![slot], &["t-six"]);
    step.from_model.as_mut().unwrap().starts = [(slot, 0.0)].into();
    step
}

/// A pocket `id` on the outline with the 3.175 mm end mill that clears the
/// notches ending in `notches` and nothing else.
fn notches_of(p: &Project, id: &str, outline: u32, notches: &[&str]) -> Step {
    let mut step = tied_pocket(id, vec![outline], &["t-endmill"]);
    step.from_model.as_mut().unwrap().levels = [(outline, notches.iter().map(|n| key(p, outline, n)).collect())].into();
    step
}

/// [`simulated`], with the slot's step cutting past the stock's bottom,
/// as a cut right through does, not counted a problem.
fn simulated_through(p: &Project, steps: &[&str]) -> (crate::sim::HeightMap, Vec<String>) {
    let (map, problems) = simulated(p, steps);
    (map, problems.into_iter().filter(|q| !(q.starts_with("h: ") && q.ends_with("below the bottom of the stock"))).collect())
}

/// Every cell of the block from `u` to `u1` along the mouth and from `v`
/// to `v1` into the notch, a tenth apart, cut at least `depth` down.
fn cut_down(map: &crate::sim::HeightMap, mouth: &Mouth, (u0, u1): (f64, f64), (v0, v1): (f64, f64), depth: f64, what: &str) {
    let mut u = u0;
    while u <= u1 + 1e-9 {
        let mut v = v0;
        while v <= v1 + 1e-9 {
            let q = mouth.at(u, v);
            let z = map.sample(q[0], q[1]).unwrap() as f64;
            assert!(z <= -depth + 0.01, "{what}: {z} at {u:.1} along, {v:.1} in ({q:?}), wanted {} or lower", -depth);
            v += 0.1;
        }
        u += 0.1;
    }
}

/// The notches of the slotted part ending in `cut` cut 2.1 deep right to
/// their walls and across their mouths onto the slot, cut through; the
/// walls beside them not cut, nor any notch not in `cut`.
fn slot_mouths_clear(map: &crate::sim::HeightMap, p: &Project, outline: u32, cut: &[&str], what: &str) {
    for suffix in super::pieces::NOTCHES {
        let m = Mouth::onto(p, outline, suffix, super::pieces::SLOT);
        let w = m.width;
        if !cut.contains(&suffix) {
            stands(map, &m, (0.2, w - 0.2), (0.2, 3.8), 0.0, &format!("{what}, notch {suffix} not asked"));
            continue;
        }
        stands(map, &m, (0.1, w - 0.1), (0.1, 0.8), 2.1, &format!("{what}, notch {suffix} by its mouth"));
        stands(map, &m, (1.7, w - 1.7), (0.1, 3.9), 2.1, &format!("{what}, notch {suffix}"));
        cut_down(map, &m, (-0.5, w + 0.5), (-0.8, -0.1), 3.0, &format!("{what}, the slot by notch {suffix}"));
        stands(map, &m, (-0.8, -0.2), (0.2, 2.0), 0.0, &format!("{what}, the wall beside notch {suffix}"));
        stands(map, &m, (w + 0.2, w + 0.8), (0.2, 2.0), 0.0, &format!("{what}, the wall beside notch {suffix}"));
    }
}

/// The slot cut right through first with a 6 mm end mill, then one notch,
/// then all of them, with a 3.175 mm one: each notch runs out through its
/// mouth into the slot, so nothing is left at the mouth, and nothing is cut
/// that was not asked. If this fails, a notch open onto a hole cut before
/// it keeps round corners at its mouth, or cuts where it was not asked.
#[test]
fn notches_cut_after_the_slot_through_run_out_into_it() {
    for turn in [0.0, 30.0] {
        let (mut p, outline, slot) = slotted(turn);
        let first = super::pieces::NOTCHES[0];
        p.steps = vec![slot_through("h", slot), notches_of(&p, "n", outline, &[first])];
        let (map, problems) = simulated_through(&p, &["h", "n"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        slot_mouths_clear(&map, &p, outline, &[first], &format!("turned {turn}, one notch"));
        p.steps[1] = notches_of(&p, "n", outline, &super::pieces::NOTCHES);
        let (map, problems) = simulated_through(&p, &["h", "n"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        slot_mouths_clear(&map, &p, outline, &super::pieces::NOTCHES, &format!("turned {turn}, all notches"));
        assert!(build(&p, "n", Part::Pocket).unwrap().gcode == build(&p, "n", Part::Pocket).unwrap().gcode);
    }
}

/// The two lists of the test above, and one where the slot is cleared as
/// the outline's level and cut through as its shape in one step, taken
/// through by the list against the part: no step cuts into it, and none
/// has a problem. If this fails, a notch run out into a hole cuts the part.
#[test]
fn the_list_finds_no_cut_into_the_part_where_notches_run_out_into_the_slot() {
    let mut nested = Nested::of(&super::pieces::slotted_part(), 3.0);
    let outline = nested.outline;
    let slot = found_id(&nested.found, FeatureKind::Area, 0.0);
    let p = nested.p.clone();
    let first = super::pieces::NOTCHES[0];
    let mut level_and_shape = tied_pocket("h", vec![outline, slot], &["t-six"]);
    level_and_shape.from_model.as_mut().unwrap().levels = [(outline, vec![key(&p, outline, super::pieces::SLOT)])].into();
    for steps in [
        vec![slot_through("h", slot), notches_of(&p, "n", outline, &[first])],
        vec![slot_through("h", slot), notches_of(&p, "n", outline, &super::pieces::NOTCHES)],
        vec![level_and_shape, notches_of(&p, "n", outline, &super::pieces::NOTCHES)],
    ] {
        let went = nested.safe(steps);
        for step in &went.list.steps {
            assert!(!step.against.is_empty() && step.against.iter().all(|a| a.cut_into.is_none()), "{}: {:?}", step.step_id, step.against);
        }
    }
}

/// A notch cut alone with the slot not cut: its mouth stays a wall, the
/// tool leaves its radius in the notch's corners at the mouth, and the
/// material over the slot is not touched. So too where the slot is cut by
/// a step left out of the files, by a later step, from its own top below
/// the notch's start, or right through from the top but typed no deeper
/// than 1.5, shallower than the notch: none of them clears what the notch
/// would run into. If this fails, a notch runs into material nobody asked
/// to cut.
#[test]
fn a_notch_cut_with_the_slot_not_cleared_keeps_its_mouth_a_wall() {
    for turn in [0.0, 30.0] {
        let (mut p, outline, slot) = slotted(turn);
        let first = super::pieces::NOTCHES[0];
        p.steps = vec![notches_of(&p, "n", outline, &[first])];
        let (map, problems) = simulated(&p, &["n"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        let m = Mouth::onto(&p, outline, first, super::pieces::SLOT);
        let w = m.width;
        stands(&map, &m, (-2.0, w + 2.0), (-3.0, -0.1), 0.0, &format!("turned {turn}, over the slot"));
        stands(&map, &m, (0.1, 0.3), (0.1, 0.3), 0.0, &format!("turned {turn}, a corner"));
        stands(&map, &m, (w - 0.3, w - 0.1), (0.1, 0.3), 0.0, &format!("turned {turn}, a corner"));
        stands(&map, &m, (1.7, w - 1.7), (0.1, 3.0), 2.1, &format!("turned {turn}, the notch"));
        let alone = build(&p, "n", Part::Pocket).unwrap().gcode;
        let mut left_out = slot_through("h", slot);
        left_out.suppressed = true;
        let from_its_top = tied_pocket("h", vec![slot], &["t-six"]);
        let mut too_shallow = slot_through("h", slot);
        too_shallow.from_model.as_mut().unwrap().depths = [(slot, 1.5)].into();
        let notch = notches_of(&p, "n", outline, &[first]);
        for (what, steps) in [
            ("left out", vec![left_out, notch.clone()]),
            ("later", vec![notch.clone(), slot_through("h", slot)]),
            ("from its own top", vec![from_its_top, notch.clone()]),
            ("typed shallower", vec![too_shallow, notch.clone()]),
        ] {
            p.steps = steps;
            assert!(build(&p, "n", Part::Pocket).unwrap().gcode == alone, "turned {turn}: the slot cut {what} counts as clearing it");
        }
    }
}

// What counts as cleared: what an earlier step whose files can be made
// cut, and not what its tools could not reach.

/// The end mills of pocket `step`, by their ids.
fn set_tools(step: &mut Step, ids: &[&str]) {
    if let Task::Pocket { clearing_tool_ids, .. } = &mut step.task {
        *clearing_tool_ids = ids.iter().map(|id| id.to_string()).collect();
    }
}

/// A step whose files cannot be made clears nothing: the slot's step with
/// no end mill, or with one whose stepdown is 0, and the floor's step with
/// no end mill. The notch keeps its mouth a wall. If this fails, a notch
/// runs out into material that a step the app refuses would have cleared.
#[test]
fn a_step_whose_files_cannot_be_made_clears_nothing_to_run_out_into() {
    let (mut p, outline, slot) = slotted(0.0);
    let mut flat = six();
    flat.id = "t-flat".into();
    flat.cutting[0].stepdown = 0.0;
    p.tools.push(flat);
    let notch = notches_of(&p, "n", outline, &[super::pieces::NOTCHES[0]]);
    p.steps = vec![notch.clone()];
    let alone = build(&p, "n", Part::Pocket).unwrap().gcode;
    p.steps = vec![slot_through("h", slot), notch.clone()];
    assert!(build(&p, "n", Part::Pocket).unwrap().gcode != alone, "with the slot cleared");
    let mut no_tool = slot_through("h", slot);
    set_tools(&mut no_tool, &[]);
    let mut flat_tool = slot_through("h", slot);
    set_tools(&mut flat_tool, &["t-flat"]);
    for (what, h) in [("no end mill", no_tool), ("a stepdown of 0", flat_tool)] {
        p.steps = vec![h, notch.clone()];
        assert!(build(&p, "h", Part::Pocket).is_err(), "{what}");
        assert!(build(&p, "n", Part::Pocket).unwrap().gcode == alone, "the slot's step with {what} counts as clearing it");
    }
    let (mut p, _, _) = floor_then_notch();
    set_tools(&mut p.steps[0], &[]);
    assert!(build(&p, "a", Part::Pocket).is_err());
    assert!(!notch_carried(&p), "the floor's step with no end mill counts as clearing it");
}

/// The floor cleared by a step after the notch's: the notch keeps its
/// mouth a wall. If this fails, a notch runs out into a floor that is
/// cleared only after it is cut.
#[test]
fn a_notch_is_not_carried_into_a_floor_a_later_step_clears() {
    let (mut p, _, _) = floor_then_notch();
    p.steps.swap(0, 1);
    assert!(!notch_carried(&p));
}

/// The slot's step with a finishing allowance of 0.5 mm: it takes the
/// allowance off its own walls, so the notches run out into a slot cut to
/// its walls, and leave its walls and the part's as they are. Square and
/// turned, simulated, and taken through by the list against the part. If
/// this fails, a run-out cuts past the walls of what it runs into.
#[test]
fn notches_run_out_into_a_slot_cut_with_a_finishing_allowance_and_no_further() {
    let allowance = crate::project::Setup { finish_allowance: 0.5, ..crate::project::Setup::default() };
    for turn in [0.0, 30.0] {
        let (mut p, outline, slot) = slotted(turn);
        let mut h = slot_through("h", slot);
        h.setup = Some(allowance);
        p.steps = vec![h, notches_of(&p, "n", outline, &super::pieces::NOTCHES)];
        let (map, problems) = simulated_through(&p, &["h", "n"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        slot_mouths_clear(&map, &p, outline, &super::pieces::NOTCHES, &format!("turned {turn}"));
        for suffix in super::pieces::NOTCHES {
            let m = Mouth::onto(&p, outline, suffix, super::pieces::SLOT);
            // In the slot along its wall beside the mouth, nothing of the
            // allowance is left.
            cut_down(&map, &m, (-1.5, -0.5), (-1.0, -0.2), 3.0, &format!("turned {turn}, the slot beside notch {suffix}"));
        }
    }
    let mut nested = Nested::of(&super::pieces::slotted_part(), 3.0);
    let outline = nested.outline;
    let slot = found_id(&nested.found, FeatureKind::Area, 0.0);
    let p = nested.p.clone();
    let mut h = slot_through("h", slot);
    h.setup = Some(allowance);
    let went = nested.safe(vec![h, notches_of(&p, "n", outline, &super::pieces::NOTCHES)]);
    for step in &went.list.steps {
        assert!(!step.against.is_empty() && step.against.iter().all(|a| a.cut_into.is_none()), "{}: {:?}", step.step_id, step.against);
    }
}

/// Every cell at `points` on the stock stands at its surface.
fn uncut(map: &crate::sim::HeightMap, points: &[Point], what: &str) {
    for q in points {
        let z = map.sample(q[0], q[1]).unwrap();
        assert!(z.abs() < 1e-6, "{what}: {z} at {q:?}");
    }
}

/// The slot cut right through by the 6 mm end mill, then the notch nearest
/// its end by the 6 mm and the 3.175 mm ones: they reach past the mouth
/// into the slot's corner, where the slot's tool left material it could
/// not reach. The notch runs out into the slot, and leaves that material
/// standing. So too with the floor of the notched part cleared as a level
/// by the 6 mm end mill before its notch. If this fails, a run-out cuts
/// what an earlier step's tool could not reach, which stands from where
/// that step started, above where the piece may start.
#[test]
fn a_notch_runs_out_past_what_the_earlier_tool_left_in_a_corner() {
    let (mut p, outline, slot) = slotted(0.0);
    let first = super::pieces::NOTCHES[0];
    let mut n = notches_of(&p, "n", outline, &[first]);
    set_tools(&mut n, &["t-six", "t-endmill"]);
    p.steps = vec![slot_through("h", slot), n];
    let (map, problems) = simulated_through(&p, &["h", "n"]);
    assert_eq!(problems, Vec::<String>::new());
    slot_mouths_clear(&map, &p, outline, &[first], "the notch");
    // The slot's corner lies at (30, 35) on the stock: the 6 mm tool leaves
    // it from 3 mm round, the 3.175 mm one from 1.59.
    uncut(&map, &[[30.6, 35.6], [30.7, 35.7], [30.55, 35.8]], "the slot's corner");
    // The floor's corner at (30, 42), by notch 0 of the notched part.
    let (mut p, outline, _) = floor_then_notch();
    set_tools(&mut p.steps[1], &["t-six", "t-endmill"]);
    let (map, problems) = simulated(&p, &["a", "b"]);
    assert_eq!(problems, Vec::<String>::new());
    uncut(&map, &[[30.6, 41.4], [30.7, 41.3], [30.55, 41.2]], "the floor's corner");
    let mouth = Mouth::of(&p, outline, NOTCHES[0]);
    stands(&map, &mouth, (0.1, mouth.width - 0.1), (0.1, 0.8), 4.0, "notch 0 by its mouth");
}

/// A plate 60 by 40, 3 high, with a slot right through it 4 wide from
/// (10, 18) to (50, 22), two notches 4 wide below it, their floors at 0.9
/// and open to it, and a pocket 30 by 10 apart from them, 1 down.
fn narrow_slotted_part() -> Vec<crate::model::Triangle> {
    let steps = [
        ([0.0, 0.0, 60.0, 40.0], 3.0),
        ([10.0, 27.0, 40.0, 37.0], 2.0),
        ([14.0, 14.0, 18.0, 18.0], 0.9),
        ([26.0, 14.0, 30.0, 18.0], 0.9),
    ];
    super::pieces::part_with_ways([60.0, 40.0], &steps, &[[10.0, 18.0, 50.0, 22.0]])
}

/// The key of the level of `outline` whose area holds `at` on the stock
/// and whose floor is `floor` high.
fn key_holding(p: &Project, outline: u32, floor: f64, at: Point) -> String {
    let areas = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    areas.iter().find(|a| (a.floor - floor).abs() < 1e-6 && a.region().contains(at)).unwrap().key.clone()
}

/// A step that clears a pocket of the part with the 6 mm end mill and the
/// slot 4 wide right through with it too, which does not fit in the slot:
/// the step is made, the slot is not cut, and it says so. A notch open to
/// the slot cut after it keeps its mouth a wall; with the slot cut by the
/// 3.175 mm end mill, it runs out into it. If this fails, a notch runs out
/// into a slot no tool cut.
#[test]
fn a_notch_does_not_run_out_into_a_slot_the_earlier_tool_did_not_fit() {
    let (mut p, found) = with_features(&narrow_slotted_part(), placing(0.0, [20.0, 20.0]), 3.0);
    let (outline, slot) = (found_id(&found, FeatureKind::Outline, 0.0), found_id(&found, FeatureKind::Area, 0.0));
    let pocket = key_holding(&p, outline, 2.0, [45.0, 52.0]);
    let notch = key_holding(&p, outline, 0.9, [36.0, 36.0]);
    assert!(notch.contains(crate::pieces::PIECE), "{notch}");
    let mut n = tied_pocket("n", vec![outline], &["t-endmill"]);
    n.from_model.as_mut().unwrap().levels = [(outline, vec![notch])].into();
    p.steps = vec![n.clone()];
    let alone = build(&p, "n", Part::Pocket).unwrap().gcode;
    let mut h = tied_pocket("h", vec![outline, slot], &["t-six"]);
    let tie = h.from_model.as_mut().unwrap();
    tie.levels = [(outline, vec![pocket])].into();
    tie.starts = [(slot, 0.0)].into();
    p.steps = vec![h.clone(), n.clone()];
    let made = build(&p, "h", Part::Pocket).unwrap();
    assert!(made.warnings.iter().any(|w| w.starts_with("No end mill of the step fits in shape")), "{:?}", made.warnings);
    assert!(build(&p, "n", Part::Pocket).unwrap().gcode == alone, "the slot no tool fits in counts as cleared");
    set_tools(&mut h, &["t-six", "t-endmill"]);
    p.steps = vec![h, n];
    assert!(build(&p, "n", Part::Pocket).unwrap().gcode != alone, "the slot cut by the 3.175 mm end mill");
    let (_, problems) = simulated_through(&p, &["h", "n"]);
    assert_eq!(problems, Vec::<String>::new());
}

/// What a piece takes in of a neighbour over a shape lies within the two,
/// and past the shape's edge by no more than WALL, where the shape's
/// outline lies a hair inside the neighbour's; nothing where it lies
/// farther inside; and nothing of what an earlier step left. If this fails,
/// a run-out passes the edge of what it runs into by more than the
/// rounding of a wall.
#[test]
fn a_piece_takes_in_of_a_shape_no_more_than_a_hair_past_its_edge() {
    use crate::build::mouths::beyond_into_shapes;
    use crate::pieces::WALL;
    let stock = Region::new(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]);
    let turn = |q: Point| {
        let (s, c) = 0.3f64.sin_cos();
        [50.0 + q[0] * c - q[1] * s, 50.0 + q[0] * s + q[1] * c]
    };
    let ring = |points: &[Point]| points.iter().map(|q| turn(*q)).collect::<Vec<_>>();
    let floor = Region::new(ring(&[[-20.0, -10.0], [20.0, -10.0], [20.0, 0.0], [2.0, 0.0], [-2.0, 0.0], [-20.0, 0.0]]));
    let notch = Region::new(ring(&[[-2.0, 0.0], [2.0, 0.0], [2.0, 6.0], [-2.0, 6.0]]));
    let inside = |gap: f64| Region::new(ring(&[[-20.0 + gap, -10.0 + gap], [20.0 - gap, -10.0 + gap], [20.0 - gap, -gap], [-20.0 + gap, -gap]]));
    let area = |regions: &[Region]| -> f64 { regions.iter().map(Region::area).sum() };
    for gap in [0.0, 0.004, 0.008] {
        let shape = inside(gap);
        let taken = beyond_into_shapes(&notch, &floor, std::slice::from_ref(&shape), &[], 3.0, &stock);
        assert_eq!(taken.len(), 1, "a gap of {gap}");
        let both = [notch.clone(), floor.clone()];
        assert!(area(&difference(&taken[0], &both)) < 1e-6, "a gap of {gap}: outside the two");
        let grown: Vec<Region> = std::iter::once(notch.clone()).chain(offset(std::slice::from_ref(&shape), WALL + 1e-6)).collect();
        assert!(area(&difference(&taken[0], &union(&grown))) < 1e-6, "a gap of {gap}: past the shape grown by WALL");
        let in_floor = area(&difference(&taken[0], std::slice::from_ref(&notch)));
        let want = 4.0 * 3.0 + std::f64::consts::PI * 9.0 / 2.0;
        assert!((in_floor - want).abs() < 0.2, "a gap of {gap}: {in_floor} against {want}");
    }
    assert!(beyond_into_shapes(&notch, &floor, &[inside(0.05)], &[], 3.0, &stock).is_empty());
    // What an earlier step left beside the mouth stays out of it.
    let left = Region::new(ring(&[[1.0, -2.0], [3.0, -2.0], [3.0, -1.0], [1.0, -1.0]]));
    let taken = beyond_into_shapes(&notch, &floor, &[inside(0.0)], std::slice::from_ref(&left), 3.0, &stock);
    assert_eq!(taken.len(), 1);
    assert!(area(&intersection(&taken[0], std::slice::from_ref(&left))) < 1e-9);
}

/// The slotted part's file written with its top toward +y, stood on +y,
/// turned `turn` and placed at (20, 20) in a stock 3 thick: the project,
/// its outline's id and the slot's.
pub(super) fn slotted_on_y(turn: f64) -> (Project, u32, u32) {
    use crate::project::Up;
    let part: Vec<crate::model::Triangle> = super::pieces::slotted_part().iter().map(|t| t.map(|q| Up::PlusY.unstand(q))).collect();
    let placed = crate::project::PlacedModel { up: Up::PlusY, size: [60.0, 40.0, 3.0], ..placing(turn, [20.0, 20.0]) };
    let found = crate::features::features(&part, &placed).unwrap();
    let mut p = on_a_part(Vec::new());
    p.base.thickness = 3.0;
    let p = with_found(p, placed, &found);
    (p, found_id(&found, FeatureKind::Outline, 0.0), found_id(&found, FeatureKind::Area, 0.0))
}

/// The slotted part stood on +y, square and turned: the slot cut through,
/// then every notch, each by its key in the file's axes. Each runs out
/// into the slot, with nothing left at its mouth and nothing cut that was
/// not asked. If this fails, a part not stood on z runs out otherwise.
#[test]
fn notches_of_a_part_stood_on_y_run_out_into_the_slot() {
    for turn in [0.0, 30.0] {
        let (mut p, outline, slot) = slotted_on_y(turn);
        let levels: Vec<crate::project::FlatArea> = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas.iter().filter(|a| (a.floor - 0.9).abs() < 1e-6).cloned().collect();
        assert_eq!(levels.len(), 7, "turned {turn}");
        let slot_key = levels[0].key.clone();
        let notches: Vec<&str> = levels[1..].iter().map(|a| a.key.as_str()).collect();
        p.steps = vec![slot_through("h", slot), notches_of(&p, "n", outline, &notches)];
        let (map, problems) = simulated_through(&p, &["h", "n"]);
        assert_eq!(problems, Vec::<String>::new(), "turned {turn}");
        for notch in &notches {
            let m = Mouth::onto(&p, outline, notch, &slot_key);
            let w = m.width;
            let what = format!("turned {turn}, notch {notch}");
            stands(&map, &m, (0.1, w - 0.1), (0.1, 0.8), 2.1, &format!("{what} by its mouth"));
            cut_down(&map, &m, (-0.5, w + 0.5), (-0.8, -0.1), 3.0, &format!("{what}: the slot"));
            stands(&map, &m, (-0.8, -0.2), (0.2, 2.0), 0.0, &format!("{what}: the wall beside it"));
            stands(&map, &m, (w + 0.2, w + 0.8), (0.2, 2.0), 0.0, &format!("{what}: the wall beside it"));
        }
        assert!(build(&p, "n", Part::Pocket).unwrap().gcode == build(&p, "n", Part::Pocket).unwrap().gcode);
    }
}
