import { describe, expect, it } from "vitest";
import { undersideOf, shapesOf } from "./features";
import { bottomShapes, plate, pocket, project, topShapes, turn } from "./testParts";
import { fitsLowered, cannotLayOver, unlaidWords, withUndersideUnlaid } from "./unlaid";
import { reducer, initial as start, type Action, type AppState } from "../state/store";
import { vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

describe("a part that cannot be laid on its other face", () => {
  it("stands higher than the stock is thick, with its lift, as the core counts it", () => {
    expect(cannotLayOver(plate(), 12)).toBe(false);
    expect(cannotLayOver(plate(), 10)).toBe(false);
    expect(cannotLayOver(plate(), 9.9)).toBe(true);
    expect(cannotLayOver(plate({ lift: 2 }), 12)).toBe(false);
    expect(cannotLayOver(plate({ lift: 2.5 }), 12)).toBe(true);
    // A lift too small to be said is none.
    expect(cannotLayOver(plate({ lift: 1e-9 }), 10)).toBe(false);
  });

  it("has the core's words", () => {
    expect(unlaidWords("plate.step")).toBe('"plate.step" stands higher than the material is thick, so it cannot be laid on its other face.');
  });

  const shapes = () => [...topShapes(), ...bottomShapes()];
  const stood = (lift: number, steps = [pocket("a", [])]) => {
    const p = project([...steps, turn()], shapes());
    return { ...p, design: { ...p.design!, models: [plate({ lift })] } };
  };

  it("loses its underside shapes that no step holds, and marks those a step holds lost with their heights in range", () => {
    const high = stood(3, [pocket("a", [4])]);
    // The lift lowered the underside's heights below the bottom: the project as it was written by the carrying.
    const below = { ...high, design: { ...high.design!, regions: high.design!.regions.map((r) => (r.id >= 3 ? { ...r, feature: { ...r.feature!, floor: r.feature!.floor - 5, top: r.feature!.top === undefined ? undefined : r.feature!.top - 5 } } : r)) } };
    const made = withUndersideUnlaid(below);
    expect(undersideOf(made.design!, 1).map((r) => r.id)).toEqual([4]);
    const [held] = undersideOf(made.design!, 1);
    expect(held.feature!.lost).toBe(true);
    expect(held.feature!.floor).toBeGreaterThanOrEqual(0);
    expect(held.feature!.top ?? 0).toBeGreaterThanOrEqual(0);
    expect(shapesOf(made.design!, 1)).toHaveLength(3);
    // Once so, so again: the same project.
    expect(withUndersideUnlaid(made)).toBe(made);
  });

  it("leaves a part that can be laid over, and a project with no underside, as they are", () => {
    const fine = stood(1);
    expect(withUndersideUnlaid(fine)).toBe(fine);
    const none = project([pocket("a", [])], topShapes());
    expect(withUndersideUnlaid({ ...none, base: { ...none.base, thickness: 5 } })).toBeTruthy();
    expect(withUndersideUnlaid({ ...fine, design: null })).toEqual({ ...fine, design: null });
  });

  it("is made by the store in the change that lifts the part or thins the stock, so that the project can still be saved", () => {
    const p = stood(1, [pocket("a", [4])]);
    const state = reducer(start, {
      type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
      project: p, projects: [{ id: p.id, name: p.name, modified: 1, folder: "", steps: p.steps.length }], folders: [], route: null,
    } as Action) as AppState;
    // The part is lifted to stand 1 mm above the stock's top: its other side cannot come up.
    const lifted = reducer(state, { type: "editDrawing", update: (now) => ({ ...now, design: { ...now.design!, models: [plate({ lift: 3 })] } }) });
    expect(undersideOf(lifted.project.design!, 1).map((r) => [r.id, r.feature!.lost])).toEqual([[4, true]]);
    for (const region of lifted.project.design!.regions) expect(region.feature!.floor).toBeGreaterThanOrEqual(0);
    const thin = reducer(state, { type: "editDrawing", update: (now) => ({ ...now, base: { ...now.base, thickness: 9 } }) });
    expect(undersideOf(thin.project.design!, 1).map((r) => [r.id, r.feature!.lost])).toEqual([[4, true]]);
    for (const region of thin.project.design!.regions) expect(region.feature!.floor).toBeGreaterThanOrEqual(0);
  });
});

describe("a part too high only for being lifted", () => {
  it.each([
    ["lifted and short enough", 10, 5, true],
    ["lifted, as high as the material is thick", 12, 1, true],
    ["lifted, and too high on the bottom as well", 14, 5, false],
    ["too high by less than is shown", 12.0004, 1, false],
    ["too high and not lifted", 14, 0, false],
    ["lifted and inside the material", 8, 2, false],
  ] as const)("%s", (_name, high, lift, fits) => {
    expect(fitsLowered({ size: [10, 10, high], lift }, 12)).toBe(fits);
  });
});
