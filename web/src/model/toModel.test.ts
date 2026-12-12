// A Pocket that clears down to the part (`fromModel.toModel`, version 18): the page has no panel for it yet, and none of its
// helpers that copy, prune or rewrite a step's tie drops it.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, FlatArea, FromModel, PlacedModel, Project, Ring, Step, ToModel } from "../core/types";
import { duplicateStep, newProject, newStep } from "../state/model";
import { initial as start, reducer, type Action, type AppState } from "../state/store";
import { withBuilt, withBuiltPruned } from "./built";
import { depthsHeld } from "./depths";
import { withLevels, withLevelsPruned, withShapeTakenOut } from "./levels";
import { removeModel } from "./place";
import { chooseShape, tieOf, withShapesChosen, withTie } from "./tie";
import { widthsHeld } from "./widths";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const bracket: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const AREAS: FlatArea[] = [
  { key: "area@high", outer: square(20, 30, 60, 60), floor: 9 },
  { key: "area@low", outer: square(60, 30, 100, 90), floor: 5, top: 9 },
];
const outline: DesignRegion = { id: 1, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: AREAS } };
const hole: DesignRegion = { id: 2, layer: 1, outer: square(40, 70, 45, 75), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 0, top: 12 } };
const design = (): Design => ({
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
  regions: [outline, hole],
  models: [bracket],
});

const TO_MODEL: ToModel = { allowance: 0.3, start: 2, deepest: 12 };
/** A Pocket on the bracket's outline that clears down to the part, with whatever else its tie holds. */
function pocket(regionIds: number[] = [1], tie: FromModel = {}): Step {
  const blank = newStep("pocket", regionIds, [], newProject("x").setup);
  return withTie({ ...blank, id: "s" }, { ...tie, toModel: TO_MODEL });
}
const toModelOf = (step: Step | null | undefined) => (step ? tieOf(step)?.toModel : undefined);
const stepOf = (chosen: { step: Step } | { refused: string }): Step => {
  if ("refused" in chosen) throw new Error(chosen.refused);
  return chosen.step;
};

describe("a pocket that clears down to the part", () => {
  it("keeps it as shapes are chosen into it and taken out", () => {
    const step = pocket();
    expect(toModelOf(step)).toEqual(TO_MODEL);
    const more = stepOf(chooseShape(step, design(), 2));
    expect(more.regionIds).toEqual([1, 2]);
    expect(toModelOf(more)).toEqual(TO_MODEL);
    // The last shape out: still tied, with its settings.
    expect(toModelOf(stepOf(chooseShape(step, design(), 1)))).toEqual(TO_MODEL);
    expect(toModelOf(stepOf(withShapesChosen({ ...step, regionIds: [1, 2] }, design(), step)))).toEqual(TO_MODEL);
    expect(toModelOf(withShapeTakenOut(more, design(), 2))).toEqual(TO_MODEL);
  });

  it("keeps it as its levels, depths, widths and record are held to its shapes", () => {
    const step = pocket([1], { levels: { "1": ["area@low"], "7": ["gone"] }, depths: { "1": 9, "7": 3 }, widths: { "7": 1 }, built: { "1": [2, 12], "7": [0, 1] } });
    expect(toModelOf(withLevels(step, {}))).toEqual(TO_MODEL);
    expect(toModelOf(withLevels(step, { "1": ["area@high"] }))).toEqual(TO_MODEL);
    const depths = depthsHeld(step);
    expect(tieOf(depths)?.depths).toEqual({ "1": 9 });
    expect(toModelOf(depths)).toEqual(TO_MODEL);
    const widths = widthsHeld(step);
    expect(tieOf(widths)?.widths).toBeUndefined();
    expect(toModelOf(widths)).toEqual(TO_MODEL);

    const project: Project = { ...newProject("x"), design: design(), steps: [step] };
    for (const after of [withLevelsPruned(project), withBuiltPruned(project), withBuilt(project, { s: { "1": [2, 12] } }, 18)]) {
      expect(after).not.toBe(project);
      expect(toModelOf(after.steps[0])).toEqual(TO_MODEL);
    }
  });

  it("is copied with its step, as `{}` too", () => {
    const step = pocket([1], { built: { "1": [2, 12] } });
    const copy = duplicateStep(step, [step]);
    expect(toModelOf(copy)).toEqual(TO_MODEL);
    expect(tieOf(copy!)?.built).toBeUndefined();
    const plain = withTie(step, { toModel: {} });
    expect(toModelOf(duplicateStep(plain, [plain]))).toEqual({});
  });

  it("is kept through the app's reducer as a shape leaves the step, and its undo", () => {
    const project: Project = { ...newProject("Down"), design: design(), steps: [pocket([1, 2], { depths: { "2": 5 } })] };
    const loaded = reducer(start, {
      type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
      project, projects: [], folders: [], route: null,
    } as Action);
    const run = (state: AppState, ...actions: Action[]) => actions.reduce(reducer, state);
    const changed = run(loaded, { type: "updateStep", id: "s", update: (j) => ({ ...j, regionIds: [1] }) });
    expect(changed.project.steps[0].regionIds).toEqual([1]);
    expect(tieOf(changed.project.steps[0])?.depths).toBeUndefined();
    expect(toModelOf(changed.project.steps[0])).toEqual(TO_MODEL);
    // The part goes, and the step with it; Undo brings both back.
    const gone = run(loaded, { type: "editDrawing", update: (p) => removeModel(p, 1) });
    expect(gone.project.steps).toEqual([]);
    const back = run(gone, { type: "undoDrawing" });
    expect(back.project.steps[0].regionIds).toEqual([1, 2]);
    expect(toModelOf(back.project.steps[0])).toEqual(TO_MODEL);
  });
});
