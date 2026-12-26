//! The run as it was, every place of a cut taken before the next is asked, against the
//! run as it is: the same said, of the same lines, the same least that a tool sticks
//! out, the same time in air and the same bar, to the bit.

use super::super::reach::as_it_was::least_as_it_was;
use super::super::tests::as_it_was::{bits, AsItWas};
use super::super::tests::run::{every_tool, flat};
use super::*;
use crate::lathe::tests::shapes::Chance;
use crate::views::Shape;

#[allow(clippy::too_many_lines)]
fn as_it_was(cutting: &mut AsItWas, moves: &[RoundMove], tools: &HashMap<u32, Tool>, turn_rate: f64, holder: Option<Holder>, to_the_axis: Option<[f64; 2]>) -> Ran {
    let mut problems: Vec<SimProblem> = Vec::new();
    let mut report = |problem: SimProblem| {
        let known = |p: &SimProblem| p.line == problem.line && p.message == problem.message;
        if problems.len() < MOST_SAID && !problems.iter().any(known) {
            problems.push(problem);
        }
    };
    let map = cutting.stock.map();
    let (cell, len) = (map.cell, map.cell * map.nx as f64);
    let mut reach = Reach::of(&cutting.stock);
    let mut known: HashMap<u32, Option<Known>> = HashMap::new();
    let mut through: HashSet<u32> = HashSet::new();
    let mut leasts: HashMap<u32, (f64, u32)> = HashMap::new();
    let mut feeding = Feeding::default();
    let mut places: Vec<(P3, f64)> = Vec::new();

    for m in moves {
        let Some(tool) = known.entry(m.tool).or_insert_with(|| tools.get(&m.tool).map(|tool| Known::of(tool, cell, holder))) else {
            report(SimProblem::new(ProblemKind::NoTool, m.line, format!("tool T{} is used but not defined", m.tool)));
            continue;
        };
        let Stroke { from, to, .. } = m.stroke;
        let (along, lowest) = ([from[0], to[0]], from[2].min(to[2]));
        let radius = tool.profile.radius;
        // Whether it can meet anything at all, and what over it can.
        let meets = reach.beyond(&cutting.stock, along, radius, lowest);
        let running = leasts.entry(m.tool).or_insert((0.0, m.line));
        let over = tool.over.as_ref().filter(|over| reach.asks(&cutting.stock, over, along, lowest, running.0));

        if m.rapid {
            if let Some(over) = over {
                for (tip, turned) in cutting.stock.stamps(&m.stroke) {
                    let least = least_as_it_was(&mut reach, &cutting.stock, over, tip, turned, running.0);
                    if least > running.0 {
                        *running = (least, m.line);
                    }
                }
            }
            if meets {
                let over = |up: f64| Stroke { from: raised(from, up), to: raised(to, up), ..m.stroke };
                let (body, up) = &tool.rapid;
                let held = cutting.held_along(body, &over(*up));
                let whole = || tool.rapid_whole.as_ref().and_then(|(body, up)| cutting.untouched_along(body, &over(*up)));
                if let Some(held) = held.or_else(whole) {
                    let where_ = format!("{:.1} mm along the bar and {:.0} degrees round it", held.along, held.round.round() % 360.0);
                    report(SimProblem::new(ProblemKind::Rapid, m.line, format!("a rapid move goes through material {where_}")));
                }
                cutting.cut(&tool.profile, &m.stroke);
                reach.cut(&cutting.stock, along, radius);
            }
            continue;
        }

        let asked: Vec<usize> = (0..tool.asked.len())
            .filter(|&k| reach.beyond(&cutting.stock, along, tool.asked[k].body.radius(), lowest + tool.asked[k].floor))
            .collect();
        let mut found = vec![false; asked.len()];
        let mut to_axis: Option<f64> = None;
        let may_reach_axis = lowest <= 0.0 && !through.contains(&m.tool);
        let mut taken = false;
        if meets || over.is_some() || may_reach_axis || !asked.is_empty() {
            let down = m.stroke.turned[0] == m.stroke.turned[1] && from[..2] == to[..2];
            let ahead = if down && tool.ahead > 1 { DOWN * tool.ahead } else { tool.ahead };
            let mut stamps = cutting.stock.stamps(&m.stroke);
            loop {
                places.clear();
                places.extend(stamps.by_ref().take(ahead));
                if places.is_empty() {
                    break;
                }
                for &(tip, turned) in &places {
                    if let Some(over) = over {
                        let least = least_as_it_was(&mut reach, &cutting.stock, over, tip, turned, running.0);
                        if least > running.0 {
                            *running = (least, m.line);
                        }
                    }
                    if may_reach_axis && to_the_axis.is_none_or(|[from, to]| tip[0] < from || tip[0] > to) {
                        to_axis = tool.past_the_axis(tip, len).map(|by| by.max(to_axis.unwrap_or(0.0))).or(to_axis);
                    }
                    for (k, found) in asked.iter().zip(&mut found).filter(|(_, found)| !**found) {
                        let ask = &tool.asked[*k];
                        *found = cutting.held(&ask.body, raised(tip, ask.up), turned).is_some();
                    }
                }
                if meets {
                    for &(tip, turned) in &places {
                        taken |= cutting.stamp(&tool.whole, tip, turned);
                    }
                }
            }
            if meets {
                reach.cut(&cutting.stock, along, radius);
            }
        }
        if let Some(by) = to_axis {
            through.insert(m.tool);
            let how = if by >= 0.005 { format!("{by:.2} mm past the axis") } else { "to the axis".to_string() };
            report(SimProblem::new(ProblemKind::ToAxis, m.line, format!("the tool goes {how}: the bar is cut through")));
        }
        for (&k, _) in asked.iter().zip(&found).filter(|(_, found)| **found).rev() {
            let ask = tool.asked.remove(k);
            report(SimProblem::new(ask.kind, m.line, ask.says));
        }
        if let Some(minutes) = m.minutes(turn_rate) {
            feeding.minutes += minutes;
            if !taken {
                feeding.air += minutes;
            }
        }
    }
    let mut leasts: Vec<Least> = leasts.into_iter().filter(|_| holder.is_some()).map(|(tool, (least, line))| Least { tool, least, line }).collect();
    leasts.sort_by_key(|least| least.tool);
    Ran { problems, feeding, leasts }
}

const BARS: [Shape; 3] = [Shape::Round { diameter: 14.0 }, Shape::Rectangular { deep: 16.0, thick: 11.0 }, Shape::Round { diameter: 27.0 }];

/// A bar turned to a part as a lathe profile does it and wilder: down and round, along,
/// onto the axis, back up, and at rapid between them.
fn path(chance: &mut Chance, r: f64, radius: f64, many: usize) -> Vec<RoundMove> {
    let mut at = ([14.0, 0.0, r + 4.0], 0.0);
    let mut moves = Vec::new();
    let mut to = |rapid: bool, tip: P3, by: f64| {
        let stroke = Stroke { from: at.0, to: tip, turned: [at.1, at.1 + by] };
        moves.push(RoundMove { stroke, rapid, feed: 300.0, tool: 1, line: moves.len() as u32 + 1 });
        at = (tip, at.1 + by);
    };
    for _ in 0..many {
        let y = [0.0, radius, -radius, chance.between(-r, r)][(chance.next() * 4.0) as usize];
        let (a, b) = (chance.between(2.0, 26.0), chance.between(2.0, 26.0));
        let z = [chance.between(0.3, 1.0), chance.between(0.0, 0.3), chance.between(-0.05, 0.01)][(chance.next() * 2.3) as usize] * r;
        let way = if chance.next() < 0.5 { 1.0 } else { -1.0 };
        to(true, [a, y, r + 4.0], 0.0);
        to(true, [a, y, r + 0.3], chance.between(-90.0, 90.0));
        to(false, [a, y, z], if chance.next() < 0.5 { 0.0 } else { way * chance.between(90.0, 720.0) });
        to(false, [a, y, z], way * 360.0);
        to(false, [b, y, z.max(0.2) * chance.between(0.8, 1.1)], way * chance.between(100.0, 1400.0));
        to(false, [b, 0.0, z], way * 360.0);
        to(chance.next() < 0.5, [a, 0.0, z + 0.4], if chance.next() < 0.5 { 0.0 } else { 200.0 });
        to(true, [a, 0.0, r + 4.0], 0.0);
    }
    moves
}

fn is_as_it_was(tool: &Tool, seed: u64) {
    let mut chance = Chance(seed);
    let mut said = 0;
    for (bar, shape) in BARS.into_iter().enumerate() {
        let r = shape.swept() / 2.0;
        // Edges so short that the bar stands over them, a shank over them that is wider,
        // and a holder low enough to come to the bar.
        let tool = Tool { flute_length: Some([20.0, 3.0, 5.0][bar]), shank_diameter: [6.0, 8.0, 6.0][bar], ..tool.clone() };
        let tools = HashMap::from([(1, tool.clone())]);
        for holder in [None, Some(Holder { radius: 9.0, spindle: None }), Some(HOLDER), Some(TALL)] {
            let moves = path(&mut chance, r, tool.diameter / 2.0, 3);
            let to_the_axis = (chance.next() < 0.5).then_some([5.0, 12.0]);
            let mut stock = Around::uncut(shape, 30.0, 0.2);
            let mut plain = AsItWas::new(&stock);
            let ran = run_meaning(&mut stock.cutting(), &moves, &tools, 36_000.0, holder, to_the_axis);
            assert_eq!(ran, as_it_was(&mut plain, &moves, &tools, 36_000.0, holder, to_the_axis), "{shape:?}, {holder:?}");
            assert!(bits(&stock) == bits(&plain.stock), "{shape:?}, {holder:?}");
            said += ran.problems.len();
        }
    }
    assert!(said > 0);
}

const HOLDER: Holder = Holder { radius: 7.0, spindle: Some((3.0, 20.0)) };
/// As a machine's own: the spindle is wide, and mostly too high to ask anything.
const TALL: Holder = Holder { radius: 7.0, spindle: Some((9.0, 20.0)) };

macro_rules! a_run_is_as_it_was {
    ($($name:ident: $tool:expr, $seed:expr;)*) => { $(#[test] fn $name() { is_as_it_was(&$tool, $seed); })* };
}

a_run_is_as_it_was! {
    with_a_flat_mill: flat(), 1;
    with_a_flat_mill_again: flat(), 2;
    with_a_thin_flat_mill: Tool { diameter: 2.0, ..flat() }, 3;
    with_a_thin_flat_mill_again: Tool { diameter: 3.175, ..flat() }, 4;
    with_a_ball: every_tool()[1], 5;
    with_a_v_bit: every_tool()[2], 6;
    with_a_rounding_bit: every_tool()[4], 7;
}
