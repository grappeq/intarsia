import { describe, expect, it } from "vitest";
import type { LeftStanding, PlacedModel, Project, Tool } from "../core/types";
import { turningSettings } from "../agent/turningSteps";
import { DEFAULT_SETUP, newProject } from "../state/model";
import { NEEDS_THE_AXIS } from "./turningNew";
import { addedByButton, caught, frameOf, keyed, neckSaid, neckTaken, NOTHING_AT_THE_FAR_END, NOTHING_HOLDS, partPoints, RANGES, SLOT, slowestWords, stretchOf, typedEnd, unreachedLine, VIEW, withEnd } from "./turningPanel";

type Files = { readFileSync(path: URL, encoding: "utf8"): string };
const { readFileSync }: Files = await import("node:" + "fs");
const core = (file: string) => readFileSync(new URL(`../../../crates/inlay-core/src/build/${file}`, import.meta.url), "utf8");

const part = (id: number) => ({ id, name: `part ${id}`, fingerprint: "f", up: "+z", at: [0, 0], size: [20, 10, 10] }) as unknown as PlacedModel;
const project = (models: PlacedModel[], regions: unknown[] = [], held: "axis" | "bed" = "axis") =>
  ({
    ...newProject("Bar"),
    design: { sourceName: "", width: 100, height: 30, scale: 1, mirror: false, regions, models },
    base: { thickness: 30, material: "hardwood", ...(held === "axis" ? { held } : {}) },
  }) as unknown as Project;
const mill = (id: string) => ({ id, kind: "flat_end", diameter: 3.175 }) as unknown as Tool;

describe("the step a button adds", () => {
  it("is of the first part, or of the one a shape of which is picked, with the only mill", () => {
    const two = project([part(1), part(2)], [{ id: 7, feature: { model: 2 } }]);
    const made = addedByButton("lathe", two, DEFAULT_SETUP, [], [mill("a")]);
    if (!("step" in made)) throw new Error(made.refused);
    expect(made.step.task).toMatchObject({ type: "lathe", model: 1, clearingToolIds: ["a"] });
    const picked = addedByButton("part_off", two, DEFAULT_SETUP, [7], [mill("a")]);
    expect("step" in picked && picked.step.task).toMatchObject({ type: "part_off", model: 2, toolId: "a" });
  });

  it("is a lathe profile on picked faces, none picked, but all round of an STL part", () => {
    const task = (one: ReturnType<typeof part>) => {
      const made = addedByButton("lathe", project([one]), DEFAULT_SETUP, [], []);
      if (!("step" in made)) throw new Error(made.refused);
      return made.step.task;
    };
    expect(task(part(1))).toMatchObject({ faces: { moves: "along", picked: [] }, ridge: 0.005 });
    const stl = task({ ...part(1), name: "Bracket.STL" });
    expect(stl).not.toHaveProperty("faces");
    expect(stl).toMatchObject({ ridge: 0.02 });
  });

  it("chooses no mill where there are several, and is refused without a part or on the bed", () => {
    const made = addedByButton("part_off", project([part(1)]), DEFAULT_SETUP, [], [mill("a"), mill("b")]);
    expect("step" in made && made.step.task).toMatchObject({ toolId: null });
    expect(addedByButton("lathe", project([]), DEFAULT_SETUP, [], [])).toEqual({ refused: expect.stringContaining("has none") });
    expect(addedByButton("lathe", project([part(1)], [], "bed"), DEFAULT_SETUP, [], [])).toEqual({ refused: NEEDS_THE_AXIS });
  });
});

describe("the stretch of a lathe profile", () => {
  it("is the whole part where nothing is said, held to the part", () => {
    expect(stretchOf({}, 58)).toEqual([0, 58]);
    expect(stretchOf({ from: 70, to: 90 }, 58)).toEqual([58, 58]);
  });

  it("leaves out an end at the part's own end, and keeps a handle short of the other", () => {
    expect(withEnd({}, "from", 12.004, 58)).toEqual({ from: 12, to: undefined });
    expect(withEnd({ from: 12 }, "from", -3, 58)).toEqual({ from: undefined, to: undefined });
    expect(withEnd({ from: 12 }, "to", 80, 58)).toEqual({ from: 12, to: undefined });
    expect(withEnd({ to: 30 }, "from", 40, 58)).toEqual({ from: 29.9, to: 30 });
    expect(withEnd({ from: 20 }, "to", 3, 58)).toEqual({ from: 20, to: 20.1 });
  });

  it("takes a typed end in the range and before the other", () => {
    expect(typedEnd({}, "from", 5, 58)).toEqual({ from: 5, to: undefined });
    expect(typedEnd({}, "to", 58, 58)).toEqual({ from: undefined, to: undefined });
    expect(typedEnd({ from: 5 }, "from", undefined, 58)).toEqual({ from: undefined, to: undefined });
    expect(typedEnd({ to: 30 }, "from", 30, 58)).toBe(false);
    expect(typedEnd({}, "from", 60, 58)).toBe(false);
    expect(typedEnd({}, "to", -1, 58)).toBe(false);
    // Without the part's length, as with no picture, only the range and a typed other end hold it.
    expect(typedEnd({}, "from", 60, undefined)).toEqual({ from: 60, to: undefined });
    expect(typedEnd({ to: 30 }, "from", 31, undefined)).toBe(false);
  });

  it("is caught on a corner near it", () => {
    expect(caught(16.4, [0, 17, 19], 1)).toBe(17);
    expect(caught(15, [0, 17, 19], 1)).toBe(15);
  });

  it("moves by the keyboard, to corners too", () => {
    const corners = [0, 17, 19, 58];
    expect(keyed("ArrowRight", false, 5, corners, 58)).toBeCloseTo(5.1);
    expect(keyed("ArrowLeft", true, 5, corners, 58)).toBe(4);
    expect(keyed("PageUp", false, 17, corners, 58)).toBe(19);
    expect(keyed("PageDown", false, 17, corners, 58)).toBe(0);
    expect(keyed("End", false, 17, corners, 58)).toBe(58);
    expect(keyed("Tab", false, 17, corners, 58)).toBeNull();
  });
});

describe("the ranges of the fields", () => {
  it("are the core's", () => {
    const tasks = core("turning_tasks.rs");
    expect(tasks).toContain(`[${RANGES.allowance[0]}.0, ${RANGES.allowance[1]}.0]`);
    expect(tasks).toContain(`[${RANGES.ridge[0]}, ${RANGES.ridge[1]}]`);
    expect(tasks).toContain(`const NECK: [f64; 2] = [${RANGES.neck[0]}, ${RANGES.neck[1]}.0];`);
    expect(tasks).toContain(`const PAST_THE_AXIS: f64 = ${RANGES.past}.0;`);
  });

  it("are the ones an agent is told", () => {
    const lathe = turningSettings("lathe").settings;
    expect(lathe.from).toContain(`${RANGES.stretch[0]} to ${RANGES.stretch[1]}`);
    expect(lathe.allowance).toContain(`${RANGES.allowance[0]} to ${RANGES.allowance[1]}`);
    expect(lathe.ridge).toContain(`${RANGES.ridge[0]} to ${RANGES.ridge[1]}`);
    expect(lathe).not.toHaveProperty("neck");
    expect(turningSettings("part_off").settings.neck).toContain(`below 0 to -${RANGES.past}`);
    expect(turningSettings("part_off").settings.neck).toContain(`${RANGES.neck[0]} to ${RANGES.neck[1]}`);
  });

  it("take a parting off's neck of 0 or in the range", () => {
    expect([0, 0.2, 0.5, 2, 50, 51, -0.2].map((v) => neckTaken(v))).toEqual([true, false, true, true, true, false, false]);
  });

  it("take one below 0, down to -1, at the far end alone", () => {
    expect([-0.2, -1, -1.001, 0, 0.2, 2].map((v) => neckTaken(v, "far"))).toEqual([true, true, false, true, false, true]);
  });

  it("say what a neck that leaves none does, by the end", () => {
    expect(neckSaid(2, "chuck", false)).toBeNull();
    expect(neckSaid(2, "far", true)).toBeNull();
    expect(neckSaid(0, "chuck", true)).toEqual({ text: "Cut right through: the far end holds the part.", refused: false });
    expect(neckSaid(0, "chuck", false)).toEqual({ text: NOTHING_HOLDS, refused: true });
    expect(neckSaid(0, "far", true)?.text).toBe("Cut right through.");
    expect(neckSaid(-0.2, "far", true)?.text).toBe("Cuts 0.2 mm past the middle.");
  });
});

describe("what a made file says in the panel", () => {
  const place = (more: Partial<LeftStanding>): LeftStanding => ({ from: 17, to: 19, deep: 1.5, groove: true, ...more });

  it("is one line for what the mills cannot reach, the deepest first", () => {
    expect(unreachedLine(undefined)).toBeNull();
    expect(unreachedLine([place({ neck: true })])).toBeNull();
    expect(unreachedLine([place({})])).toBe("Groove at 17 mm, 2 wide and 1.5 deep: too narrow for these mills.");
    expect(unreachedLine([place({ from: 30, to: 31, deep: 0.3, groove: false }), place({})])).toBe("Groove at 17 mm, 2 wide and 1.5 deep: too narrow for these mills. And 1 more.");
    // Other material keeps its middle.
    expect(unreachedLine([place({ groove: false })])).toBe("Material left at 18 mm, 2 wide and 1.5 deep: these mills do not reach it.");
  });

  it("gives the slowest cut in the numbers of the core's note, else as a share", () => {
    expect(core("lathe.rs")).toContain('slowest cut passes \\"{}\\" at {} mm/min, {share} % of its feed of {}.');
    expect(slowestWords({ notes: ['The slowest cut passes "Ø3" at 94 mm/min, 31.3 % of its feed of 300.'], slowest: 0.313 })).toBe("94 mm a minute, the row asks 300");
    expect(slowestWords({ notes: [], slowest: 0.313 })).toBe("31.3 % of the row's feed");
    expect(slowestWords({ notes: [], slowest: null })).toBeNull();
  });

  it("says the core's refusal and slot as the core has them", () => {
    const parting = core("part_off.rs");
    expect(parting).toContain(`"${NOTHING_HOLDS}"`);
    expect(parting).toContain(`"${NOTHING_AT_THE_FAR_END}"`);
    expect(parting).toContain(`const SLOT: f64 = ${SLOT};`);
  });
});

describe("the picture", () => {
  const outline = { low: 10, length: 50, points: [[0, 6], [50, 4]] as [number, number][], bar: { length: 100, reaches: 7, jawsGrip: { chuck: 4, secondChuck: null }, farHeld: false } };

  it("runs from the jaws' tips at 0 to a little past the part, and back", () => {
    const frame = frameOf(outline);
    expect(frame.x(0)).toBe(VIEW.chuck);
    // A part that begins past the tips, in the jaws, is drawn from where it begins.
    expect(frameOf(outline, -3).x(-3)).toBe(VIEW.chuck);
    expect(frame.to).toBe(65);
    expect(frame.x(65)).toBeCloseTo(VIEW.right);
    expect(frame.along(frame.x(33))).toBeCloseTo(33);
    expect(frame.out(7)).toBe(VIEW.tall);
  });

  it("draws the part's outline over the axis and under it", () => {
    const points = partPoints(outline, frameOf(outline)).split(" ").map((p) => p.split(",").map(Number));
    expect(points).toHaveLength(4);
    expect(points[0][1]).toBeLessThan(VIEW.middle);
    expect(points[3][0]).toBe(points[0][0]);
    expect(points[3][1] - VIEW.middle).toBeCloseTo(VIEW.middle - points[0][1], 0);
  });
});
