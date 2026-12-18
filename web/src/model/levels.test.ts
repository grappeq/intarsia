// The levels of a part's outline: picked one by one, in the selection and in a step, carried and held to what is picked, said in
// words, and given keys for a part kept before they had them.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, FlatArea, FoundShape, PlacedModel, Project, Ring, Step } from "../core/types";
import { newProject, newStep } from "../state/model";
import { initial as start, reducer, type Action, type AppState } from "../state/store";
import {
  chooseLevel,
  chooseWhole,
  createLevelKeying,
  isLevelPicked,
  keysOf,
  lacksLevelKeys,
  levelAt,
  levelLabel,
  levelRows,
  levelSpan,
  levelsHeld,
  levelsOf,
  levelWords,
  pickedLevel,
  pickedWhole,
  stepsWithLevelsCarried,
  wholePartOf,
  withLevelKeys,
  withLevels,
  withLevelsPruned,
  LEVELS_FOR_POCKETS,
  pointingAt,
  type Picked,
} from "./levels";
import { tieOf } from "./tie";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const FP = "a".repeat(64);
const bracket: PlacedModel = { id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
/** Three levels: a high one over the left, a low one under all of the part, and a deep one at the right, open to the side. */
const AREAS: FlatArea[] = [
  { key: "area@high", outer: square(20, 30, 60, 60), floor: 9 },
  { key: "area@low", outer: square(20, 30, 100, 90), floor: 5, top: 9 },
  { key: "area@deep", outer: square(80, 30, 100, 50), floor: 2, top: 5, open: true },
];
const ALL = ["area@high", "area@low", "area@deep"];
const outline = (areas: FlatArea[] = AREAS, extra: Partial<DesignRegion["feature"]> = {}): DesignRegion => ({
  id: 1,
  layer: 1,
  outer: square(20, 30, 100, 90),
  holes: [],
  feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas, ...extra },
});
const hole: DesignRegion = { id: 2, layer: 1, outer: square(40, 70, 45, 75), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 0, top: 12 } };
const drawn: DesignRegion = { id: 3, outer: square(150, 10, 190, 40), holes: [] };

function design(first: DesignRegion = outline()): Design {
  return {
    sourceName: "",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
    regions: [drawn, first, hole],
    models: [bracket],
  };
}
const setup = newProject("Levels").setup;
/** A pocket on these shapes, tied with these settings, or cut to its own numbers with null. */
const pocket = (regionIds: number[] = [], fromModel: object | null = {}): Step => {
  const blank = newStep("pocket", regionIds, [], setup);
  return { ...blank, id: "p", task: { ...blank.task, ...(fromModel ? { fromModel } : {}) } } as Step;
};
const levelsIn = (step: Step) => tieOf(step)?.levels;
const none: Picked = { ids: [], levels: {} };

describe("the levels of a part that can be picked", () => {
  it("are the areas of its outline, the highest floor first, so that the deepest is drawn last, on top", () => {
    expect(keysOf(outline())).toEqual(ALL);
  });

  it("are none for any other shape, a lost outline, an outline of one level, or one with an area without a key", () => {
    expect(levelsOf(hole)).toEqual([]);
    expect(levelsOf(drawn)).toEqual([]);
    expect(levelsOf(outline(AREAS, { lost: true }))).toEqual([]);
    expect(levelsOf(outline([AREAS[0]]))).toEqual([]);
    expect(levelsOf(outline([AREAS[0], { ...AREAS[1], key: undefined }]))).toEqual([]);
  });

  it("at a point of the drawing is the deepest whose area holds it, as a level's area holds the deeper ones inside it", () => {
    // As the core finds them: the rebate at 6 is the whole outline, the counterbore at 4 lies in it, a pocket at 2 in that.
    const NESTED: FlatArea[] = [
      { key: "area@rebate", outer: square(20, 30, 100, 90), floor: 6 },
      { key: "area@bore", outer: square(40, 40, 80, 80), floor: 4, top: 6 },
      { key: "area@pin", outer: square(55, 55, 65, 65), floor: 2, top: 4 },
    ];
    const nested = outline(NESTED);
    expect(levelAt(nested, [25, 35])?.key).toBe("area@rebate");
    expect(levelAt(nested, [45, 45])?.key).toBe("area@bore");
    expect(levelAt(nested, [60, 60])?.key).toBe("area@pin");
    expect(levelAt(nested, [5, 5])).toBeUndefined();
    // Drawn last, on top: the deepest.
    expect(keysOf(nested)).toEqual(["area@rebate", "area@bore", "area@pin"]);
    // A hole in an area is not of it: the level round it is.
    const holed = [NESTED[0], { ...NESTED[1], holes: [square(45, 45, 50, 50)] }, NESTED[2]];
    expect(levelAt(outline(holed), [47, 47])?.key).toBe("area@rebate");
  });

  it("of the part whose shape is clicked twice is its outline: none for a drawn shape", () => {
    expect(wholePartOf(design(), 2)).toBe(1);
    expect(wholePartOf(design(), 1)).toBe(1);
    expect(wholePartOf(design(), 3)).toBeNull();
  });
});

describe("a level clicked with nothing open", () => {
  const level = (key: string) => ({ shape: 1, key });

  it("alone makes the selection that level, whatever was selected", () => {
    expect(pickedLevel({ ids: [3, 2], levels: {} }, ALL, level("area@low"), "only")).toEqual({ ids: [1], levels: { "1": ["area@low"] } });
  });

  it("with Shift adds it, beside other shapes; on a part picked whole changes nothing", () => {
    const one = pickedLevel({ ids: [3], levels: {} }, ALL, level("area@low"), "add");
    expect(one).toEqual({ ids: [3, 1], levels: { "1": ["area@low"] } });
    expect(pickedLevel(one, ALL, level("area@high"), "add")).toEqual({ ids: [3, 1], levels: { "1": ["area@low", "area@high"] } });
    const whole: Picked = { ids: [1], levels: {} };
    expect(pickedLevel(whole, ALL, level("area@low"), "add")).toBe(whole);
  });

  it("with Ctrl takes it out: of a part picked whole, that level alone, the others staying picked", () => {
    expect(pickedLevel({ ids: [1], levels: {} }, ALL, level("area@low"), "take")).toEqual({ ids: [1], levels: { "1": ["area@high", "area@deep"] } });
    expect(pickedLevel(none, ALL, level("area@low"), "take")).toBe(none);
  });

  it("picked one by one until all are is the part whole, with no entry", () => {
    let picked = pickedLevel(none, ALL, level("area@deep"), "only");
    picked = pickedLevel(picked, ALL, level("area@low"), "add");
    picked = pickedLevel(picked, ALL, level("area@high"), "add");
    expect(picked).toEqual({ ids: [1], levels: {} });
  });

  it("taken out last takes the outline out of the selection", () => {
    const one = pickedLevel({ ids: [3], levels: {} }, ALL, level("area@low"), "add");
    expect(pickedLevel(one, ALL, level("area@low"), "take")).toEqual({ ids: [3], levels: {} });
  });

  it("is told picked by itself or with its part whole", () => {
    expect(isLevelPicked({ ids: [1], levels: {} }, level("area@low"))).toBe(true);
    expect(isLevelPicked({ ids: [1], levels: { "1": ["area@high"] } }, level("area@low"))).toBe(false);
    expect(isLevelPicked(none, level("area@low"))).toBe(false);
  });
});

describe("a part clicked whole by its outline", () => {
  it("goes in and out as a shape does, and makes a part picked in part whole", () => {
    expect(pickedWhole(none, 1, "toggle")).toEqual({ ids: [1], levels: {} });
    expect(pickedWhole({ ids: [1], levels: {} }, 1, "toggle")).toEqual({ ids: [], levels: {} });
    expect(pickedWhole({ ids: [1], levels: { "1": ["area@low"] } }, 1, "toggle")).toEqual({ ids: [1], levels: {} });
    expect(pickedWhole({ ids: [1, 3], levels: { "1": ["area@low"] } }, 1, "take")).toEqual({ ids: [3], levels: {} });
    expect(pickedWhole({ ids: [3], levels: {} }, 1, "only")).toEqual({ ids: [1], levels: {} });
  });
});

describe("the levels selected held to the selection", () => {
  it("lose an outline no longer selected, an empty entry, and an entry of all the levels", () => {
    expect(levelsHeld({ "1": ["area@low"] }, [3], design())).toEqual({});
    expect(levelsHeld({ "1": [] }, [1], design())).toEqual({});
    expect(levelsHeld({ "1": [...ALL] }, [1], design())).toEqual({});
    const kept = { "1": ["area@low"] };
    expect(levelsHeld(kept, [1], design())).toBe(kept);
  });
});

describe("a level clicked with a step open", () => {
  it("goes into an empty pocket, which it ties, with its outline, and the step's levels written", () => {
    const chosen = chooseLevel(pocket([], null), design(), { shape: 1, key: "area@low" }, "toggle");
    if (!("step" in chosen)) throw new Error(chosen.refused);
    expect(chosen.step.regionIds).toEqual([1]);
    expect(levelsIn(chosen.step)).toEqual({ "1": ["area@low"] });
  });

  it("is added and taken, and the last taken takes the outline out", () => {
    const one = chooseLevel(pocket([2]), design(), { shape: 1, key: "area@low" }, "toggle");
    if (!("step" in one)) throw new Error(one.refused);
    const two = chooseLevel(one.step, design(), { shape: 1, key: "area@high" }, "add");
    if (!("step" in two)) throw new Error(two.refused);
    expect(levelsIn(two.step)).toEqual({ "1": ["area@low", "area@high"] });
    const back = chooseLevel(two.step, design(), { shape: 1, key: "area@high" }, "toggle");
    if (!("step" in back)) throw new Error(back.refused);
    const out = chooseLevel(back.step, design(), { shape: 1, key: "area@low" }, "take");
    if (!("step" in out)) throw new Error(out.refused);
    expect(out.step.regionIds).toEqual([2]);
    expect(levelsIn(out.step)).toBeUndefined();
    // The tie stays, as when its last shape is taken out.
    expect(tieOf(out.step)).toEqual({});
  });

  it("taken from a part the pocket holds whole leaves its other levels", () => {
    const chosen = chooseLevel(pocket([1]), design(), { shape: 1, key: "area@deep" }, "toggle");
    if (!("step" in chosen)) throw new Error(chosen.refused);
    expect(levelsIn(chosen.step)).toEqual({ "1": ["area@high", "area@low"] });
  });

  it("all picked makes the part whole in the step", () => {
    const chosen = chooseLevel(pocket([1], { levels: { "1": ["area@low", "area@high"] } }), design(), { shape: 1, key: "area@deep" }, "add");
    if (!("step" in chosen)) throw new Error(chosen.refused);
    expect(chosen.step.regionIds).toEqual([1]);
    expect(levelsIn(chosen.step)).toBeUndefined();
  });

  it("is refused by any step but a pocket, and by a pocket of drawn shapes, saying why", () => {
    const blank = newStep("contour", [], [], setup);
    expect(chooseLevel(blank, design(), { shape: 1, key: "area@low" }, "toggle")).toEqual({ refused: LEVELS_FOR_POCKETS });
    expect("refused" in chooseLevel(pocket([3], null), design(), { shape: 1, key: "area@low" }, "toggle")).toBe(true);
  });

  it("lost from the part can still be taken out", () => {
    const step = pocket([1], { levels: { "1": ["area@gone", "area@low"] } });
    const chosen = chooseLevel(step, design(), { shape: 1, key: "area@gone" }, "take");
    if (!("step" in chosen)) throw new Error(chosen.refused);
    expect(levelsIn(chosen.step)).toEqual({ "1": ["area@low"] });
    // And a key no area has is not put in.
    expect(chooseLevel(pocket([1]), design(), { shape: 1, key: "area@gone" }, "add")).toEqual({ step: pocket([1]) });
  });
});

describe("a part clicked whole with a step open", () => {
  it("is put in, made whole, or taken out", () => {
    const into = chooseWhole(pocket(), design(), 1, "toggle");
    if (!("step" in into)) throw new Error(into.refused);
    expect(into.step.regionIds).toEqual([1]);
    const made = chooseWhole(pocket([1], { levels: { "1": ["area@low"] } }), design(), 1, "toggle");
    if (!("step" in made)) throw new Error(made.refused);
    expect(made.step.regionIds).toEqual([1]);
    expect(levelsIn(made.step)).toBeUndefined();
    const out = chooseWhole(pocket([1, 2]), design(), 1, "toggle");
    if (!("step" in out)) throw new Error(out.refused);
    expect(out.step.regionIds).toEqual([2]);
    // A contour takes it whole too.
    const contour = chooseWhole(newStep("contour", [], [], setup), design(), 1, "add");
    if (!("step" in contour)) throw new Error(contour.refused);
    expect(contour.step.regionIds).toEqual([1]);
  });
});

describe("a step's levels held to its shapes", () => {
  it("are written as the file has them, and only for the shapes it has", () => {
    expect(levelsIn(withLevels(pocket([1]), { "1": ["area@low"], "2": ["x"] }))).toEqual({ "1": ["area@low"] });
    expect("levels" in (tieOf(withLevels(pocket([1], { levels: { "1": ["area@low"] } }), {})) ?? {})).toBe(false);
    // A step cut to its own numbers has none.
    const untied = pocket([1], null);
    expect(withLevels(untied, { "1": ["area@low"] })).toBe(untied);
  });

  it("lose an outline the step no longer holds, or the drawing no longer has", () => {
    const project: Project = { ...newProject("Levels"), design: design(), steps: [{ ...pocket([2], { levels: { "1": ["area@low"] } }) }] };
    expect(levelsIn(withLevelsPruned(project).steps[0])).toBeUndefined();
    const gone: Project = { ...project, design: { ...design(), regions: [drawn, hole] }, steps: [pocket([1, 2], { levels: { "1": ["area@low"] } })] };
    expect(levelsIn(withLevelsPruned(gone).steps[0])).toBeUndefined();
    const kept: Project = { ...project, steps: [pocket([1], { levels: { "1": ["area@low"] } })] };
    expect(withLevelsPruned(kept)).toBe(kept);
  });

  it("are carried to a new file's keys, two that come to one being one", () => {
    const steps = [pocket([1], { levels: { "1": ["area@low", "area@high"] } }), pocket([2])];
    const carried = stepsWithLevelsCarried(steps, new Map([[1, new Map([["area@low", ["area@new"]], ["area@high", ["area@new"]]])]]));
    expect(levelsIn(carried[0])).toEqual({ "1": ["area@new"] });
    expect(carried[1]).toBe(steps[1]);
    expect(stepsWithLevelsCarried(steps, new Map())).toBe(steps);
  });

  it("are shown as rows, a key no area has as a level lost", () => {
    const step = pocket([1], { levels: { "1": ["area@low", "area@gone"] } });
    expect(levelRows(step, design(), 1).map((row) => [row.key, row.area?.floor])).toEqual([
      ["area@low", 5],
      ["area@gone", undefined],
    ]);
    expect(levelRows(pocket([1]), design(), 1)).toEqual([]);
  });
});

describe("a level in words", () => {
  it("says how deep its floor lies below the stock's surface, and where it is cut from and to", () => {
    expect(levelWords({ floor: 6 }, 12)).toBe("Level 6 mm down");
    expect(levelWords({ floor: 13.5 }, 12)).toBe("Level 1.5 mm above the stock");
    expect(levelWords({ floor: 0 }, 12)).toBe("Level right through");
    expect(levelSpan({ floor: 6 }, 12)).toBe("0 to 6 mm");
    expect(levelSpan({ top: 9, floor: 5 }, 12)).toBe("3 to 7 mm");
    expect(levelLabel({ area: AREAS[2], shape: 1, partName: "bracket.step", thickness: 12, picked: true })).toBe("Level 10 mm down, open to the side, of shape 1 on bracket.step, selected");
  });
});

describe("a row of a step's card", () => {
  it("lights its shape or level when pointed at or reached by the keyboard, and lets it go when left", () => {
    const said: unknown[] = [];
    const row = pointingAt((target) => said.push(target), { shape: 1, key: "area@low" });
    row.onFocus();
    row.onBlur();
    row.onMouseEnter();
    row.onMouseLeave();
    expect(said).toEqual([{ shape: 1, key: "area@low" }, null, { shape: 1, key: "area@low" }, null]);
  });
});

describe("the keys of a part kept before levels had them", () => {
  const unkeyed = AREAS.map(({ key: _key, ...area }) => area);
  const old = (): Project => ({ ...newProject("Old"), design: design(outline(unkeyed)) });
  const found = (at: PlacedModel = bracket): FoundShape[] => {
    const [dx, dy] = [at.at[0] - bracket.at[0], at.at[1] - bracket.at[1]];
    const moved = (ring: Ring): Ring => ring.map(([x, y]) => [x + dx, y + dy]);
    return [{ outer: moved(square(20, 30, 100, 90)), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: AREAS.map((a) => ({ ...a, outer: moved(a.outer) })) } }];
  };

  it("are told: an outline with an area without a key", () => {
    expect(lacksLevelKeys(old().design, 1)).toBe(true);
    expect(lacksLevelKeys(design(), 1)).toBe(false);
  });

  it("are written from the core's shapes, area by area at the same height and place, nothing else changed", () => {
    const project = old();
    const keyed = withLevelKeys(project, bracket, found())!;
    const areas = keyed.design!.regions.find((r) => r.id === 1)!.feature!.areas!;
    expect(areas.map((a) => a.key)).toEqual(["area@high", "area@low", "area@deep"]);
    expect(areas.map(({ key: _key, ...rest }) => rest)).toEqual(unkeyed);
    expect(keysOf(keyed.design!.regions.find((r) => r.id === 1))).toEqual(ALL);
  });

  it("are written for a part moved since its shapes were found, and not for one stood otherwise", () => {
    const elsewhere = { ...bracket, at: [0, 0] as [number, number] };
    const keyed = withLevelKeys(old(), elsewhere, found(elsewhere))!;
    expect(keyed.design!.regions.find((r) => r.id === 1)!.feature!.areas!.every((a) => a.key)).toBe(true);
    expect(withLevelKeys(old(), { ...bracket, up: "-z" }, found())).toBeNull();
  });

  it("leave an area that matches none without one, and the project as it is where none is written", () => {
    const project = old();
    const other: FoundShape[] = [{ ...found()[0], feature: { ...found()[0].feature, areas: [{ key: "area@x", outer: square(0, 0, 1, 1), floor: 9 }] } }];
    expect(withLevelKeys(project, bracket, other)).toBe(project);
  });

  it("are asked of the core once for a file standing so, and given to the project each time it lacks them", async () => {
    const asked: PlacedModel[] = [];
    const keying = createLevelKeying(async (model) => (asked.push(model), found(model)));
    let project = old();
    await Promise.all(keying(project.design, (update) => (project = update(project))));
    expect(lacksLevelKeys(project.design, 1)).toBe(false);
    // An undo that takes them away again: written again, without asking again.
    project = old();
    await Promise.all(keying(project.design, (update) => (project = update(project))));
    expect(lacksLevelKeys(project.design, 1)).toBe(false);
    expect(asked).toHaveLength(1);
    // Nothing is asked of a part that lacks none.
    expect(keying(design(), () => undefined)).toEqual([]);
  });

  it("are not written for a part whose file cannot be had, which is asked about again, and written once it can", async () => {
    let calls = 0;
    let here = false;
    const keying = createLevelKeying(async (model) => {
      calls++;
      if (!here) throw new Error("not here");
      return found(model);
    });
    let project = old();
    await Promise.all(keying(project.design, (update) => (project = update(project))));
    await Promise.all(keying(project.design, (update) => (project = update(project))));
    expect(calls).toBe(2);
    expect(lacksLevelKeys(project.design, 1)).toBe(true);
    // The file is brought.
    here = true;
    await Promise.all(keying(project.design, (update) => (project = update(project))));
    expect(calls).toBe(3);
    expect(lacksLevelKeys(project.design, 1)).toBe(false);
  });

  it("come back after an undo to a drawing from before they were written, with no step to undo and none to redo lost", async () => {
    const keying = createLevelKeying(async (model) => found(model));
    const loaded = reducer(start, {
      type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
      project: old(), projects: [], folders: [], route: null,
    } as Action);
    const keyed = async (state: AppState): Promise<AppState> => {
      let out = state;
      await Promise.all(keying(out.project.design, (update) => (out = reducer(out, { type: "updateProject", update }))));
      return out;
    };
    // A change to the drawing before the keys came, then the keys.
    let state = reducer(loaded, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, regions: p.design!.regions.filter((r) => r.id !== 3) } }) });
    state = await keyed(state);
    expect(lacksLevelKeys(state.project.design, 1)).toBe(false);
    const [undo, redo] = [state.undo.length, state.redo.length];
    // Undone: the drawing from before, without keys; written again.
    state = reducer(state, { type: "undoDrawing" });
    expect(lacksLevelKeys(state.project.design, 1)).toBe(true);
    state = await keyed(state);
    expect(lacksLevelKeys(state.project.design, 1)).toBe(false);
    expect([state.undo.length, state.redo.length]).toEqual([undo - 1, redo + 1]);
    // And redone, as it was.
    state = reducer(state, { type: "redoDrawing" });
    expect(lacksLevelKeys(state.project.design, 1)).toBe(false);
    expect(state.project.design!.regions.some((r) => r.id === 3)).toBe(false);
  });
});
