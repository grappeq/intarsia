// A file that is not given out is never saved, by any way of the page, and nothing is recorded as made of it; a file on the bed is
// saved as it was. And what the export on the 4th axis says of a file and before a run of it, held against the core's own words.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Built, Step, StockTimeline, TimelineStep } from "../core/types";
import { KINDS, OTHER } from "./BeforeCut";
import { rowsOf } from "./Export";
import { HELD_LINES, axisFileSummary, isHeld, notGivenLines, saveGiven, takeFiles, whyNotGiven } from "./givenOut";
import { BEFORE_AXIS, byKind, splitBeforeAxis } from "./noteKinds";

const HELD = "Not given out: a cut while the bar turns has not been tried on this machine.";
const bed = { fileName: "Top-01.cnc", gcode: "G21\nM30\n" } as Built;
const held = { fileName: "Bar-01.cnc", gcode: "", notGivenOut: HELD } as Built;
/** A line the core holds a file by is what counts, not whether the text is there. */
const heldWithText = { ...held, gcode: "G21\n" } as Built;

describe("a file that is not given out", () => {
  it("is never saved, and one on the bed is saved as it was", () => {
    const save = vi.fn();
    expect(saveGiven([held, bed, heldWithText], save)).toEqual([bed]);
    expect(save.mock.calls).toEqual([["Top-01.cnc", "G21\nM30\n", "text/plain"]]);
    expect(whyNotGiven(held)).toBe(HELD);
    expect(whyNotGiven(bed)).toBeNull();
  });

  it("says the core's line, once", () => {
    expect(notGivenLines([held, bed, heldWithText])).toEqual([HELD]);
    expect(notGivenLines([bed])).toEqual([]);
  });

  it("has nothing recorded as made: only the steps of the files saved are taken", () => {
    const save = vi.fn();
    const outs = [
      { built: held, cuts: [{ stepId: "a" }, { stepId: "b" }] },
      { built: null, cuts: [{ stepId: "n" }] },
    ];
    expect(takeFiles(outs, save)).toEqual([]);
    expect(save).not.toHaveBeenCalled();
    expect(takeFiles([...outs, { built: bed, cuts: [{ stepId: "c" }] }], save)).toEqual(["c"]);
    expect(save).toHaveBeenCalledTimes(1);
  });
});

describe("a file held back", () => {
  const read = (file: string) => readFileSync(new URL(`../../../crates/inlay-core/src/axis/${file}`, import.meta.url), "utf8");

  it("is known by the core's two lines, as the core words them", () => {
    expect(HELD_LINES).toEqual([
      /TURNING_CUT_NOT_GIVEN_OUT: &str = "([^"]*)";/.exec(read("lock.rs"))![1],
      /NOTHING_TO_RUN: &str = "([^"]*)";/.exec(read("words.rs"))![1],
    ]);
  });

  it("is one made with a line, or one refused to be made in such a line, and no other failure", () => {
    expect(isHeld(held, [])).toBe(true);
    expect(isHeld(bed, [])).toBe(false);
    for (const line of HELD_LINES) expect(isHeld(null, [line])).toBe(true);
    expect(isHeld(null, ["Pocket 1: no tool."])).toBe(false);
    expect(isHeld(null, [])).toBe(false);
  });
});

describe("the line of a file on the axis", () => {
  const side = (n: number, angle: number) => ({ side: n, angle });

  it("says its sides, its turns in order and its tools", () => {
    expect(axisFileSummary([side(1, 0), side(2, 90), side(3, 180), side(3, 180)], 2)).toBe("Sides 1 to 3 · turns to 90° and 180° · 2 tools");
    expect(axisFileSummary([side(1, 0), side(1, 0)], 1)).toBe("Side 1 · 1 tool");
    expect(axisFileSummary([side(2, 90)], 1)).toBe("Side 2 · turn to 90° · 1 tool");
    expect(axisFileSummary([side(1, 0), side(2, 90), side(3, 0), side(4, 270)], 3)).toBe("Sides 1 to 4 · turns to 90°, 0° and 270° · 3 tools");
    expect(axisFileSummary([side(1, 0), side(3, 180)], 2)).toBe("Sides 1 and 3 · turn to 180° · 2 tools");
  });
});

describe("a turn on the axis in the export's list", () => {
  const stepOf = (id: string, over: Partial<TimelineStep> = {}) => ({ stepId: id, suppressed: false, byHand: false, file: 0, errors: [], problems: [], warnings: [], stats: { minutes: 3 }, ...over }) as unknown as TimelineStep;
  const steps = [
    { id: "a", name: "Pocket 1", task: { type: "pocket" } },
    { id: "t", name: "Turn 1", task: { type: "turn", to: 90 } },
    { id: "b", name: "Drill 1", task: { type: "drill" } },
  ] as unknown as Step[];
  const resultWith = (turn: Partial<TimelineStep>) => ({ steps: [stepOf("a"), stepOf("t", { file: null, stats: null, ...turn }), stepOf("b")], parts: [], files: [] }) as unknown as StockTimeline;

  it("is no line of its own, and not a board's", () => {
    expect(rowsOf(resultWith({}), steps).map((r) => r.name)).toEqual(["Pocket 1", "Drill 1"]);
  });

  it("is said where it has something to say", () => {
    const rows = rowsOf(resultWith({ errors: ["No."] }), steps);
    expect(rows[1]).toMatchObject({ kind: "hand", how: "on the axis, to 90°", notes: ["No."] });
  });
});

type Files = { readFileSync(path: URL, encoding: "utf8"): string };
const { readFileSync }: Files = await import("node:" + "fs");
const words = readFileSync(new URL("../../../crates/inlay-core/src/axis/words.rs", import.meta.url), "utf8");
const said = (name: string): string => new RegExp(`pub const ${name}: &str = "([^"]*)";`).exec(words)![1];

describe("the lines before a run on the axis, as the core words them", () => {
  // A change of the core's words fails here, so that no mark is dropped, nor a short name left to say what is no longer so.
  const CORE: [string, string, string][] = [
    ["NEWER_FIRMWARE", "Have the community firmware 2.2.0c or later on the machine: an older one takes the turns of this file otherwise.", "Community firmware 2.2.0c or later"],
    ["TICK_Z_PROBE", "Tick the Z probe in the Controller: it touches the module and puts Z0 on the axis.", "Z probe ticked: it touches the module"],
    ["SOFT_LIMITS", "Switch on Soft Limits in the Controller: the machine then stops before a height it cannot reach.", "Soft Limits on: a height out of reach stops it"],
    ["TYPE_ORIGIN", "Set the origin for the 4th axis in the Controller with 0 and 0 typed: it opens with those of the last job.", "Origin: 4th axis, 0 and 0 typed"],
    ["CLEAR_LEVELLING", "Clear any levelling kept in the machine.", "Levelling cleared"],
    ["SET_A0", "Have A0 set with the bar as it first lay, the face first up level.", "A0 set. A rectangular bar: the face first up level"],
    ["SPINDLE_AT_BACK", "Have the spindle at the back, behind the module, before the run starts and before the machine is homed or reset.", "Spindle at the back before a run, a homing or a reset"],
    ["STRAIGHT_BACK", "From elsewhere those go in a slant, and the file first goes straight back: clear only from beside the bar out of the jaws.", "Started elsewhere: clear only beside the bar out of the jaws"],
    ["KEEP_A0", "Leave A0 where it was for the cuts before: the bar not taken out, A0 not set again.", "A0 left where it was"],
  ];

  it.each(CORE)("%s has its own mark", (name, sentence, title) => {
    expect(said(name)).toBe(sentence);
    expect(byKind([sentence], KINDS, OTHER).map((g) => g.kind.title)).toEqual([title]);
  });

  it("are the firmware line, the seven of BEFORE_RUN and KEEP_A0, and come first in the core's order", () => {
    expect(/pub const BEFORE_RUN: \[&str; 7\] = \[([^\]]*)\];/.exec(words)![1]).toBe(CORE.slice(1, 8).map((c) => c[0]).join(", "));
    expect(BEFORE_AXIS).toHaveLength(CORE.length);
    const stick = "\"Ø6\" must stick out 14 to 46 mm.";
    const texts = [...CORE.map((c) => c[1]), stick, "Something new."];
    expect(byKind(texts, KINDS, OTHER).map((g) => g.title)).toEqual([...CORE.map((c) => c[2]), "Stick-out", "Before cutting"]);
    const { lines, rest } = splitBeforeAxis(texts);
    expect(lines.map((l) => [l.kind.title, l.sentence])).toEqual(CORE.map((c) => [c[2], c[1]]));
    expect(rest).toEqual([stick, "Something new."]);
  });
});
