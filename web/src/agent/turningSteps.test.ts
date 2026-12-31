import { describe, expect, it } from "vitest";
import type { Built, Project, Step } from "../core/types";
import { defaultInlay, STEP_LABELS, stepToolIds } from "../state/model";
import { partEndAsSaid, placeAbove, placedAboveSaid, STEP_TYPES, turningBuiltSaid, turningChecked } from "./turningSteps";

describe("the steps that turn the bar as they cut", () => {
  it("have a name and are among the types an agent adds", () => {
    expect([STEP_LABELS.lathe, STEP_LABELS.part_off]).toEqual(["Lathe profile", "Part off"]);
    expect(STEP_TYPES).toEqual(["vcarve", "flat", "pocket", "facing", "contour", "chamfer", "drill", "thread", "finish", "glue", "saw", "turn", "lathe", "grooves", "bar_thread", "part_off"]);
  });

  it("name their mills", () => {
    const step = (task: object) => ({ id: "s", name: "s", material: "hardwood", regionIds: [], task }) as unknown as Step;
    expect(stepToolIds(step({ ...defaultInlay("lathe"), clearingToolIds: ["a", "b"] }))).toEqual(["a", "b"]);
    expect(stepToolIds(step({ ...defaultInlay("part_off"), toolId: "c" }))).toEqual(["c"]);
    expect(stepToolIds(step(defaultInlay("part_off")))).toEqual([]);
  });

  it("say where material is left, how the part hangs and how slow the file goes, and nothing of any other file", () => {
    const made = { slowest: 0.0951, parted: [{ model: 1, neck: 2, at: 12.00004 }], leftStanding: [{ from: 1, to: 2, deep: 0.5, groove: true }] } as unknown as Built;
    expect(turningBuiltSaid(made)).toEqual({ slowest: 0.095, parted: [{ model: 1, neck: 2, at: 12 }], leftStanding: [{ from: 1, to: 2, deep: 0.5, groove: true }] });
    expect(turningBuiltSaid({ slowest: null } as unknown as Built)).toEqual({});
  });

  it("hold no shapes and name a part of the drawing", () => {
    const project = { design: { models: [{ id: 1, name: "peg", at: [0, 0] }] } } as unknown as Project;
    const step = (model: number, regionIds: number[] = []) => ({ regionIds, task: { ...defaultInlay("lathe"), model } }) as unknown as Step;
    const refused = (why: string) => new Error(why);
    expect(() => turningChecked(step(1, [0]), project, refused)).toThrow("holds no shapes");
    expect(() => turningChecked(step(2), project, refused)).toThrow("2 is none");
    expect(turningChecked(step(1), project, refused).regionIds).toEqual([]);
  });
});

describe("a parting off's end, by an agent", () => {
  const refused = (why: string) => new Error(why);
  const held = { base: { held: "axis", farEnd: "tailstock" }, machine: {}, steps: [] } as unknown as Project;
  const free = { base: { held: "axis" }, machine: {}, steps: [] } as unknown as Project;
  const off = (task: object = {}) => ({ type: "part_off", model: 1, toolId: "t", neck: 2, ...task }) as unknown as Step["task"];

  const at = (task: Step["task"]) => ({ id: "s", task }) as unknown as Step;

  it('is kept as "far" or left out', () => {
    expect(partEndAsSaid(at(off()), off({ end: "far" }), { end: "far" }, held, refused)).toMatchObject({ end: "far", neck: 2 });
    expect(partEndAsSaid(at(off({ end: "far" })), off({ end: "chuck" }), { end: "chuck" }, held, refused)).not.toHaveProperty("end");
    expect(() => partEndAsSaid(at(off()), off({ end: "far" }), { end: "far" }, free, refused)).toThrow("Nothing holds the bar's far end");
    // A step already there keeps it, as the panel shows it: its file is refused.
    expect(partEndAsSaid(at(off({ end: "far" })), off({ end: "far" }), { end: "far" }, free, refused)).toMatchObject({ end: "far" });
    expect(() => partEndAsSaid(at(off()), off({ end: "middle" }), { end: "middle" }, held, refused)).toThrow('"chuck" or "far"');
  });

  it("changed to the chuck's, takes no neck below 0 with it unless one is named, which the core then reads", () => {
    const was = off({ end: "far", neck: -0.2 });
    expect(partEndAsSaid(at(was), off({ end: "chuck", neck: -0.2 }), { end: "chuck" }, held, refused)).toMatchObject({ neck: 0 });
    expect(partEndAsSaid(at(was), off({ end: "chuck", neck: -0.2 }), { end: "chuck" }, free, refused)).toMatchObject({ neck: 2 });
    expect(partEndAsSaid(at(was), off({ end: "chuck", neck: -0.5 }), { end: "chuck", neck: -0.5 }, held, refused)).toMatchObject({ neck: -0.5 });
    // A change that names no end leaves the neck alone.
    expect(partEndAsSaid(at(was), off({ end: "far", neck: -1 }), { toolId: "u" }, held, refused)).toMatchObject({ end: "far", neck: -1 });
  });

  it("by the chuck, below a far end cut through, takes the default neck in place of 0", () => {
    const models = [{ id: 1, at: [10, 0], size: [20, 8, 8] }];
    const above = { id: "f", task: off({ end: "far", neck: 0 }) } as unknown as Step;
    const step = at(off({ end: "far", neck: -0.2 }));
    const project = { ...held, design: { models }, steps: [above, step] } as unknown as Project;
    expect(partEndAsSaid(step, off({ end: "chuck", neck: -0.2 }), { end: "chuck" }, project, refused)).toMatchObject({ neck: 2 });
    // Named again, the end it has leaves a neck of 0 as it is.
    const chuck = at(off({ neck: 0 }));
    expect(partEndAsSaid(chuck, off({ end: "chuck", neck: 0 }), { end: "chuck" }, { ...project, steps: [above, chuck] } as unknown as Project, refused)).toMatchObject({ neck: 0 });
  });

  it("says the far end in what a file came to", () => {
    const built = { parted: [{ model: 1, neck: 0, at: 30, end: "far" }] } as unknown as Built;
    expect(turningBuiltSaid(built)).toEqual({ parted: [{ model: 1, neck: 0, at: 30, end: "far" }] });
  });

  it("puts a far one above the same part's by the chuck, and says so", () => {
    const chuck = { name: "Part off 1", task: off() } as unknown as Step;
    const far = { name: "Part off 2", task: off({ end: "far" }) } as unknown as Step;
    expect(placeAbove([chuck], "part_off", undefined, undefined, far.task)).toBe(0);
    expect(placeAbove([chuck], "part_off", undefined, undefined, chuck.task)).toBeUndefined();
    expect(placedAboveSaid([chuck], far, 0, undefined).placed).toContain("the far end of a part is parted first");
    expect(placedAboveSaid([chuck], far, 0, "x")).toEqual({});
  });
});
