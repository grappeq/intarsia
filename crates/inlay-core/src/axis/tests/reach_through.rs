//! A cut that goes right through the bar: what a place says of it is what the
//! drilling that makes it is refused in, and never less than the two places the
//! page asked before said of it, one as deep and one just short of the bar's
//! thickness. The bars are `reach_scene`'s, the holes `holes`'.

use super::holes::{bit, drilled, the_hole, triangle};
use super::reach_scene::{ask, bar_of, list_says, Far, Lies};
use super::*;
use crate::tools::{Tool, ToolKind};

const TIP: Option<HeldOn> = Some(HeldOn::Tip);

/// Bits of every kind the answer hangs on, `out` out at the most: with edges
/// long enough, too short, ending between the bar's thickness and the hole's
/// depth, and not typed; with a shank wider than the bit from under the far
/// side, from between the two and from over them, its edges not typed; one wider
/// than the collet; and end mills standing in, with edges long and short.
fn bits(out: f64, thick: f64) -> Vec<(&'static str, Tool)> {
    let edges = |flute_length: Option<f64>| Tool { flute_length, ..bit(out) };
    let neck = |from: f64| Tool { shank_diameter: 6.0, shoulder_length: Some(from), ..edges(None) };
    let mill = |flute_length: Option<f64>| Tool { kind: ToolKind::FlatEnd, tip_angle: None, ..edges(flute_length) };
    vec![
        ("long", edges(Some(thick + 6.0))),
        ("short", edges(Some(thick - 4.0))),
        ("between", edges(Some(thick + 0.3))),
        ("not typed", edges(None)),
        ("neck low", neck(thick - 3.0)),
        ("neck between", neck(thick + 0.3)),
        ("neck high", neck(thick + 6.0)),
        ("wide", Tool { diameter: 10.0, shank_diameter: 8.0, ..edges(None) }),
        ("mill", mill(Some(thick + 6.0))),
        ("short mill", mill(Some(thick - 4.0))),
    ]
}

/// How deep the bar is, and across it a place off its middle.
fn sizes(lies: Lies) -> (f64, f64) {
    (2.0 * lies.axis(), if lies == Lies::OnEdge { 7.0 } else { 18.0 })
}

/// Along the bar, by its jaws and far from them, with each bit: as the drilling
/// in the list says, and no less than the two places. Gives how many holes were
/// cut, refused by their file, by the simulation, and before there is a file.
fn as_the_drilling_says(lies: Lies, far: Far, out: f64) -> [usize; 4] {
    let base = bar_of(lies, far, TIP, out);
    let (thick, y) = sizes(lies);
    let (mut said, mut wider) = ([0; 4], 0);
    for (name, tool) in bits(out, thick) {
        for x in [17.0, 18.5, 24.0, 41.0, 80.0, 118.0, 144.0, 146.0] {
            let what = format!("{lies:?} {far:?} {out} {name} {x}");
            let p = drilled(&base, lies, triangle([x, y], 9.0), serde_json::json!({}), tool.clone());
            let one = the_hole(&p);
            let hole = one.spot;
            assert!(hole.through && hole.depth > thick, "{what}");
            let ask = as_the_step(&p, "cut", &ask(&p, 0.0)).unwrap();
            let got = at_a_hole(&p, &ask, &one).unwrap();
            let (want, least) = list_says(&p);
            // A drill wider than the collet lets it into its hole, and is asked all
            // of the depth all the same (`reach_bounds`): never less than its step.
            if tool.diameter > 8.0 && got.uncut_bar {
                assert!(want.is_empty() || want == got.refused, "{what}: {want:?} {got:?}");
                wider += usize::from(want.is_empty());
                continue;
            }
            assert_eq!(got.refused, want, "{what}");
            if let Some(least) = least {
                assert!(got.stick_out.unwrap() >= least - 0.011, "{what}: {got:?} {least}");
            }
            // The line that it is deeper than the bar is never said of it.
            assert!(!got.refused.iter().any(|line| line.contains("but the stock is only")), "{what}: {got:?}");
            if tool.kind == ToolKind::Drill {
                assert_eq!(got, at_a_spot(&p, &ask, hole).unwrap(), "{what}");
                no_less_than_the_two(&p, &ask, hole, &got, &what);
            }
            let by_file = got.refused.iter().any(|line| !line.starts_with("The holes go"));
            said[if got.refused.is_empty() { 0 } else if got.uncut_bar { 2 } else if by_file { 1 } else { 3 }] += 1;
        }
    }
    // Only where the bit is as short as the hole is deep.
    assert_eq!(wider > 0, out < thick + 2.0, "{lies:?} {far:?} {out} {wider}");
    said
}

/// The two answers of before made one, the line that the cut is deeper than the
/// bar left out: where it was refused so is this, the bit is to stick out no
/// less, and each line is there but those of what is asked after the first that
/// refuses a step: of a hole refused for the edges or the shank at its whole
/// depth, which the shorter place was not, only that is said, as of its step.
fn no_less_than_the_two(p: &Project, ask: &ReachAsk, hole: Spot, got: &AtSpot, what: &str) {
    let deep = at_a_spot(p, ask, Spot { through: false, ..hole }).unwrap();
    let thick = crate::turn::Lying::at(ask.angle).size_in(p)[2];
    let short = at_a_spot(p, ask, Spot { through: false, depth: thick - 0.001, ..hole }).unwrap();
    assert!(deep.refused[0].starts_with("The cut is ") && deep.refused[0].contains("but the stock is only"), "{what}: {deep:?}");
    let before = short.refused.len() + deep.refused.len() - 1;
    assert!(before == 0 || !got.refused.is_empty(), "{what}: {short:?} {deep:?}");
    assert_eq!(got.stick_out.is_none(), deep.stick_out.is_none() || short.stick_out.is_none(), "{what}");
    assert!(got.stick_out >= deep.stick_out && got.stick_out >= short.stick_out, "{what}: {got:?}");
    // What the deeper place said beside that line, this does too.
    assert!(deep.refused[1..].iter().all(|line| got.refused.contains(line)), "{what}: {deep:?} {got:?}");
    // And of the shorter, as many lines, their numbers those of the depth.
    let early = |answer: &AtSpot| answer.refused.first().is_some_and(|line| line.starts_with("The holes go"));
    assert!(early(got) || got.refused.len() >= short.refused.len(), "{what}: {short:?} {got:?}");
}

macro_rules! through {
    ($($name:ident: $lies:ident $far:ident $out:expr, $said:expr;)*) => {
        $(#[test]
        fn $name() {
            let said = as_the_drilling_says(Lies::$lies, Far::$far, $out);
            let each: [bool; 4] = $said;
            assert_eq!(said.map(|n| n > 0), each, "{said:?}");
        })*
    };
}

through! {
    flat_with_a_long_bit: Flat Chuck 62.0, [true, true, false, true];
    flat_under_the_housing: Flat Chuck 32.0, [true, true, false, true];
    flat_with_a_short_bit: Flat Free 17.4, [false, true, true, true];
    on_edge: OnEdge Chuck 62.0, [true, true, false, true];
    round_on_the_tailstock: Round Tailstock 45.0, [true, true, false, true];
}

/// Far from the jaws, with a bit long enough: said to go through the hole is
/// refused nothing, and as deep without it, in the stock's line alone.
#[test]
fn through_and_not_through_are_not_the_same() {
    let base = bar_of(Lies::Flat, Far::Chuck, TIP, 62.0);
    let p = drilled(&base, Lies::Flat, triangle([80.0, 18.0], 9.0), serde_json::json!({}), bit(62.0));
    let (hole, ask) = (the_hole(&p).spot, ask(&p, 0.0));
    let got = at_a_spot(&p, &ask, hole).unwrap();
    assert!(got.refused.is_empty() && !got.uncut_bar, "{got:?}");
    let not = at_a_spot(&p, &ask, Spot { through: false, ..hole }).unwrap();
    assert_eq!(not.refused.len(), 1);
    assert!(not.refused[0].starts_with("The cut is ") && not.refused[0].ends_with("To cut right through, choose \"through the stock\"."), "{not:?}");
    assert_eq!(not.stick_out, got.stick_out);
    // Inside the bar it says nothing either way.
    let inside = |through: bool| at_a_spot(&p, &ask, Spot { through, depth: 9.0, ..hole }).unwrap();
    assert_eq!(inside(true), inside(false));
}

/// A hole that a bit is long enough for but for its last 1.5, past the bar's far
/// side: beside the jaws the short place said nothing and the deep one the
/// stock's line alone. Now it is refused, as its step is.
#[test]
fn what_only_the_whole_depth_asks_is_said() {
    let long = bar_of(Lies::Flat, Far::Chuck, TIP, 62.0);
    let p = drilled(&long, Lies::Flat, triangle([24.0, 18.0], 9.0), serde_json::json!({}), bit(62.0));
    let needs = at_a_hole(&p, &ask(&p, 0.0), &the_hole(&p)).unwrap().stick_out.unwrap();
    for (out, refused) in [(needs, false), (needs - 0.5, true)] {
        let base = bar_of(Lies::Flat, Far::Chuck, TIP, out);
        let p = drilled(&base, Lies::Flat, triangle([24.0, 18.0], 9.0), serde_json::json!({}), bit(out));
        let (hole, ask) = (the_hole(&p).spot, ask(&p, 0.0));
        let short = at_a_spot(&p, &ask, Spot { through: false, depth: 16.019, ..hole }).unwrap();
        assert!(short.refused.is_empty(), "{short:?}");
        let got = at_a_spot(&p, &ask, hole).unwrap();
        assert_eq!(got.refused, list_says(&p).0);
        assert_eq!((!got.refused.is_empty(), got.uncut_bar), (refused, false), "{got:?}");
        assert!(!refused || got.refused[0].starts_with("The housing over "), "{got:?}");
    }
}

/// A ball end mill and a V-bit do not go through, whatever is said, and an end
/// mill was never refused for it.
#[test]
fn only_a_drill_is_asked_otherwise() {
    let p = bar_of(Lies::Flat, Far::Chuck, TIP, 62.0);
    for (kind, name) in [(ToolKind::BallEnd, "is a ball end mill"), (ToolKind::VBit, "is a V-bit"), (ToolKind::FlatEnd, "")] {
        let tool = Tool { shank_diameter: 6.0, tip_angle: (kind == ToolKind::VBit).then_some(60.0), ..Tool::new("Bit", kind, 6.0) };
        let ask = ReachAsk { tool: Tool { length: Some(72.0), ..tool }, ..ask(&p, 0.0) };
        for depth in [2.0, 9.0, 16.02, 17.5] {
            let at = |through: bool| at_a_spot(&p, &ask, Spot { from: 78.0, to: 82.0, across: Some([17.0, 21.0]), depth, through }).unwrap();
            let got = at(true);
            assert_eq!(got, at(false), "{kind:?} {depth}");
            if depth > 16.0 {
                assert_eq!(got.refused.first().is_some_and(|line| line.contains(name) && line.contains("does not cut through")), !name.is_empty(), "{got:?}");
            }
        }
    }
}
