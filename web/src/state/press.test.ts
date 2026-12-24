// What a press on the drawing does while it is edited: what it takes, a drag, letting go, and a box dragged on the empty stock.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, PlacedModel, Project, Ring } from "../core/types";
import { newProject } from "./model";
import { bandPicks, clickOf, pressDrags, pressHold, pressUp, pressedOn } from "./press";
import { initial as start, reducer, type Action, type AppState } from "./store";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const partShape = (id: number, model: number, ring: Ring, layer: number): DesignRegion => ({ id, layer, outer: ring, holes: [], feature: { model, key: `k${id}`, kind: "area", floor: 2 } });
const bracket: PlacedModel = { id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };
const plate: PlacedModel = { id: 2, fingerprint: FP, name: "plate.step", up: "+z", at: [100, 10], size: [30, 30, 4] };

/** A drawn square (1), the bracket with its shapes (2, 3) on its layer, and the plate without shapes. */
function drawing(extra: Partial<Design> = {}): Design {
  return {
    sourceName: "test.svg",
    width: 200,
    height: 100,
    scale: 1,
    mirror: false,
    layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
    regions: [{ id: 1, outer: square(0, 0, 10, 10), holes: [] }, partShape(2, 1, square(20, 30, 60, 50), 1), partShape(3, 1, square(25, 35, 30, 40), 1)],
    models: [bracket, plate],
    ...extra,
  };
}
const hiddenPart = () => drawing({ layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, hidden: true, model: 1 }] });

function editing(design = drawing()): AppState {
  const project: Project = { ...newProject("Bracket"), design };
  const loaded = reducer(start, { type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults, project, projects: [], folders: [], route: null } as Action);
  return reducer(loaded, { type: "setArranging", on: true });
}
const run = (state: AppState, actions: Action[]) => actions.reduce(reducer, state);

describe("what a press takes", () => {
  it("takes a part by its outline or name, or by any of its shapes, and a drawn shape by itself", () => {
    expect(pressedOn(drawing(), null, 2)).toEqual({ id: 2, part: true });
    expect(pressedOn(drawing(), 3, null)).toEqual({ id: 1, part: true });
    expect(pressedOn(drawing(), 1, null)).toEqual({ id: 1, part: false });
    expect(pressedOn(drawing(), null, null)).toBeNull();
  });

  it("takes nothing of a part whose layer is hidden: the press is on the stock under it", () => {
    expect(pressedOn(hiddenPart(), null, 1)).toBeNull();
    expect(pressedOn(hiddenPart(), 2, null)).toBeNull();
    // A part that is not in the drawing is not taken either.
    expect(pressedOn(drawing(), null, 9)).toBeNull();
  });

  it("clicks a part or a shape", () => {
    expect(clickOf({ id: 2, part: true }, true)).toEqual({ type: "clickPart", id: 2, add: true });
    expect(clickOf({ id: 1, part: false })).toEqual({ type: "clickRegion", id: 1, add: undefined });
  });
});

describe("a press and letting go", () => {
  it("selects nothing at the press, only says whether what was pressed was selected", () => {
    expect(pressHold({ id: 1, part: true }, false, [1], [])).toEqual({ on: { id: 1, part: true }, add: false, was: false });
    expect(pressHold({ id: 1, part: true }, true, [], [1]).was).toBe(true);
    expect(pressHold({ id: 1, part: false }, false, [1], []).was).toBe(true);
  });

  it("let go unmoved is a click: what was pressed alone, with Shift added or taken away", () => {
    const state = run(editing(), [{ type: "clickRegion", id: 1 }, { type: "clickPart", id: 2, add: true }]);
    const click = (id: number, add: boolean) => run(state, pressUp(pressHold({ id, part: true }, add, state.selection, state.selectedParts)));
    expect([click(1, false).selection, click(1, false).selectedParts]).toEqual([[], [1]]);
    expect([click(1, true).selection, click(1, true).selectedParts]).toEqual([[1], [2, 1]]);
    expect(click(2, true).selectedParts).toEqual([]);
    expect(click(2, false).selectedParts).toEqual([2]);
    // A click changes nothing of the drawing.
    expect(click(1, false).undo.length).toBe(state.undo.length);
  });

  it("dragged, drags the selection only where a mode drags and what was pressed was selected", () => {
    const hold = (was: boolean, add: boolean) => ({ on: { id: 1, part: false }, add, was });
    expect(pressDrags(hold(true, false), true)).toBe("selection");
    expect(pressDrags(hold(true, true), true)).toBe("selection");
    expect(pressDrags(hold(false, false), true)).toBe("box");
    expect(pressDrags(hold(false, true), true)).toBe("box");
    expect(pressDrags(hold(true, false), false)).toBe("box");
  });
});

describe("a box dragged on the empty stock", () => {
  // The picture is the stock's millimetres with Y down from its top: the stock is 100 tall here.
  it("takes the drawn shapes wholly inside, and a part only when its whole box is", () => {
    // Stock x 0 to 65, y 0 to 55: the square, the bracket's box (20..60, 30..50), not the plate.
    expect(bandPicks(drawing(), [0, 100, 65, 45], false, [], [])).toEqual({ ids: [1], parts: [1] });
    // Over a hole of the bracket only: neither the hole nor the part.
    expect(bandPicks(drawing(), [24, 66, 31, 59], false, [], [])).toEqual({ ids: [], parts: [] });
    // A part whose layer is hidden is not taken.
    expect(bandPicks(hiddenPart(), [0, 100, 200, 0], false, [], [])).toEqual({ ids: [1], parts: [2] });
  });

  it("with Shift adds to what is selected", () => {
    expect(bandPicks(drawing(), [90, 100, 140, 50], true, [1], [1])).toEqual({ ids: [1], parts: [1, 2] });
  });

  it("finds shapes and parts at the same place of the stock in a drawing that is scaled and mirrored", () => {
    // A page 100 by 50 doubled and mirrored: the drawn square from 0 to 10 lies from 180 to 200 of the stock, 0 to 20 up.
    const d = drawing({ width: 100, height: 50, scale: 2, mirror: true, models: [{ ...bracket, at: [178, 0], size: [22, 22, 6] }], regions: [{ id: 1, outer: square(0, 0, 10, 10), holes: [] }] });
    // Round both, in the picture: x 175 to 201, y from 100 − 23 to 100 + 1.
    expect(bandPicks(d, [175, 77, 201, 101], false, [], [])).toEqual({ ids: [1], parts: [1] });
    // Round the drawn square only, which the part's box runs past.
    expect(bandPicks(d, [179, 79, 201, 101], false, [], [])).toEqual({ ids: [1], parts: [] });
    // At the left of the stock, where the square lies in the drawing's own millimetres but not on the stock: nothing.
    expect(bandPicks(d, [-1, 79, 21, 101], false, [], [])).toEqual({ ids: [], parts: [] });
  });
});
