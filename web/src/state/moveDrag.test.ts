// A drag of the Move mode: what is shown while it is held, the one change it is, and what puts it back.

import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import { dragHolder } from "../components/modes/drag";
import type { Design, DesignRegion, PlacedModel, Project, Ring } from "../core/types";
import type { V3 } from "../model/turnRings";
import { selectionBox, selectionZ } from "./arrangeParts";
import { dropDrag, setEditMode, type Sight } from "./editMode";
import { newProject } from "./model";
import { dragMove, heldOf, moveDragging, onFirstMove, stillHeld, type MoveStart } from "./moveDrag";
import { moveState } from "./moveMode";
import { initial as start, reducer, type Action, type AppState } from "./store";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const part = (id: number, at: [number, number], size: [number, number, number], lift?: number): PlacedModel => ({ id, fingerprint: FP, name: `${id}.step`, up: "+z", at, size, ...(lift === undefined ? {} : { lift }) });
const shape: DesignRegion = { id: 1, layer: 0, outer: square(0, 0, 10, 10), holes: [] };
const design = (more: Partial<Design> = {}): Design => ({ sourceName: "", width: 200, height: 100, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [shape], models: [part(1, [20.3, 30], [40, 20, 6], 2), part(2, [100, 10], [30, 30, 4], 5)], ...more });

function editing(d: Design): AppState {
  const project: Project = { ...newProject("Move"), design: d };
  const loaded = reducer(start, { type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults, project, projects: [], folders: [], route: null } as Action);
  return reducer(loaded, { type: "setArranging", on: true });
}

/** The flat drawing, the material 100 high: a pointer in its millimetres. */
const flat: Sight = { project: (p) => [p[0], 100 - p[1]], ray: ([x, y]) => ({ origin: [x, 100 - y, 1e6], direction: [0, 0, -1] }) };
/** Seen at `tilt` degrees above level, from the front, with no perspective: a pointer in pixels, one a millimetre across. */
function tilted(tilt: number): Sight {
  const [c, s] = [Math.cos((tilt * Math.PI) / 180), Math.sin((tilt * Math.PI) / 180)];
  const toEye: V3 = [0, -c, s];
  const up: V3 = [0, s, c];
  return {
    project: (p) => [p[0], -(p[1] * up[1] + p[2] * up[2])],
    ray: ([x, y]) => ({ origin: [x, -y * up[1] + 1000 * toEye[1], -y * up[2] + 1000 * toEye[2]], direction: [0, -toEye[1], -toEye[2]] }),
  };
}

const run = (d = design(), more: Partial<MoveStart> = {}) => {
  let state = editing(d);
  const ended = vi.fn();
  const drag = dragMove({
    project: state.project.id,
    design: state.project.design!,
    shapes: [],
    parts: [1],
    thickness: 12,
    anchor: [0, 0],
    zRef: "bottom",
    sight: flat,
    pointer: [50, 50],
    unit: 1,
    how: { axis: "body", z: null },
    edit: (update) => (state = reducer(state, { type: "editDrawing", update: (p) => (p.design ? { ...p, design: update(p.design) } : p) })),
    ended,
    ...more,
  })!;
  return { drag, ended, state: () => state, now: () => state.project.design!, preview: () => moveState().preview! };
};

beforeEach(() => {
  stillHeld(null);
  dropDrag();
  setEditMode("move");
});

describe("a drag begun as a typed number is taken", () => {
  it("is of what is there at its first move, not at the press", () => {
    let d = design();
    let made!: ReturnType<typeof run>;
    const drag = onFirstMove(() => (made = run(d)).drag);
    expect(moveDragging()).toBe(false);
    d = design({ models: [part(1, [60, 30], [40, 20, 6], 2)] });
    // What the screens say once the typed number is drawn finds no drag of the old place to put back.
    stillHeld(null);
    drag.move([50, 40], { ctrl: true });
    drag.release();
    expect(made.now().models![0].at).toEqual([60, 40]);
    expect(made.ended).toHaveBeenCalledTimes(1);
  });

  it("is over, once, where it was never moved or there is nothing left to move", () => {
    const ended = vi.fn();
    const still = onFirstMove(() => run().drag, ended);
    still.release();
    still.cancel();
    expect(ended).toHaveBeenCalledTimes(1);
    const gone = onFirstMove(() => null, ended);
    gone.move([1, 1], {});
    gone.move([9, 9], {});
    expect(ended).toHaveBeenCalledTimes(2);
    expect(moveDragging()).toBe(false);
  });
});

describe("a drag of the selection", () => {
  it("goes to whole millimetres of the place, and is one step to undo that is what was shown", () => {
    const d = run();
    d.drag.move([60.2, 46.9], {});
    d.drag.move([62.2, 46.9], {});
    expect(d.preview().by.map((v) => Math.round(v * 100) / 100)).toEqual([12.7, 3, 0]);
    const shown = d.preview().by;
    const before = d.state().undo.length;
    d.drag.release();
    expect(d.state().undo.length).toBe(before + 1);
    expect(d.now().models![0].at[0]).toBeCloseTo(20.3 + shown[0], 9);
    expect(d.now().models![0].at[1]).toBeCloseTo(33, 9);
    expect(d.now().models![1]).toEqual(design().models![1]);
    expect(moveState()).toEqual({ preview: null, ended: "kept" });
    expect(d.ended).toHaveBeenCalledTimes(1);
  });

  it("changes nothing when the pointer has not moved, or comes to nothing", () => {
    const still = run();
    still.drag.move([51, 50], {});
    expect(still.preview().moved).toBe(false);
    still.drag.release();
    expect(still.state().undo.length).toBe(0);
    expect(moveState().ended).toBe("back");
    const back = run(design({ models: [part(1, [20, 30], [40, 20, 6])] }));
    back.drag.move([60, 50], {});
    back.drag.move([50, 50], {});
    back.drag.release();
    expect(back.state().undo.length).toBe(0);
  });

  it("moves drawn shapes and parts together, also in a drawing that is scaled and mirrored", () => {
    for (const more of [{}, { width: 100, height: 50, scale: 2, mirror: true }]) {
      const d = run(design(more), { shapes: [1] });
      const was = selectionBox(d.now(), [1], [1])!;
      d.drag.move([65, 43], { ctrl: true });
      d.drag.release();
      const now = selectionBox(d.now(), [1], [1])!;
      expect([now.x - was.x, now.y - was.y]).toEqual([expect.closeTo(15, 9), expect.closeTo(7, 9)]);
      expect([now.width, now.height]).toEqual([expect.closeTo(was.width, 9), expect.closeTo(was.height, 9)]);
    }
  });

  it("catches the box's side on a part that is not selected, and says so", () => {
    // The part's right side, 60.3, a millimetre and a half from the other part's left, 100.
    const d = run();
    d.drag.move([88.2, 50], {});
    expect(d.preview().by[0]).toBeCloseTo(100 - 60.3, 9);
    expect(d.preview().caught).toContainEqual(expect.objectContaining({ axis: "x", v: 100 }));
  });

  it("goes along the one axis across the screen where the view is nearly level, with nothing to run away", () => {
    const d = run(design(), { sight: tilted(10), pointer: [50, -20] });
    d.drag.move([70, -120], { ctrl: true });
    expect(d.preview().by).toEqual([20, 0, 0]);
    // Higher up, both ways; a pointer whose sight is level leaves all as it is.
    const high = run(design(), { sight: tilted(10), pointer: [50, -20] });
    high.drag.cancel();
    const level = run(design(), { sight: tilted(0), pointer: [50, -8] });
    level.drag.move([80, -300], {});
    expect(level.preview().by.every(Number.isFinite)).toBe(true);
    expect(level.preview().by[1]).toBe(0);
  });

  it("goes both ways across the material where it is looked down on", () => {
    const d = run(design(), { sight: tilted(60), pointer: [50, -20], how: { axis: "body", z: 8 } });
    d.drag.move([60, -40], { ctrl: true });
    expect(d.preview().by[0]).toBeCloseTo(10, 6);
    expect(d.preview().by[1]).toBeCloseTo(20 / Math.sin(Math.PI / 3), 6);
    expect(d.preview().by[2]).toBe(0);
  });
});

describe("a drag of a handle", () => {
  const how = (axis: "x" | "y" | "z") => ({ axis, d: 1 as const, out: 60 });

  it("goes along its axis only", () => {
    const d = run(design(), { how: how("y"), sight: flat });
    d.drag.move([90, 30], {});
    expect(d.preview().by).toEqual([0, 20, 0]);
  });

  it("holds several parts of different heights at the bottom, all by the same amount", () => {
    const front = tilted(10);
    const d = run(design(), { parts: [1, 2], shapes: [1], how: how("z"), sight: front, pointer: [50, 0] });
    d.drag.move([50, 100], {});
    // The lowest, 2 above the bottom, stops there, and the other keeps its height from it.
    expect(d.preview().by).toEqual([0, 0, -2]);
    expect(d.preview().caught).toContainEqual(expect.objectContaining({ axis: "z", v: 0 }));
    d.drag.release();
    expect(d.now().models!.map((m) => m.lift ?? 0)).toEqual([0, 3]);
    expect(selectionZ(d.now(), [1, 2], 12, "bottom")).toBe(-12);
    // Z moves the parts alone.
    expect(d.now().regions[0].outer).toEqual(shape.outer);
  });

  it("catches the top on the material's top", () => {
    const d = run(design(), { how: how("z"), sight: tilted(10), pointer: [50, 0] });
    d.drag.move([50, -3.5], {});
    expect(d.preview().by[2]).toBe(4);
    expect(d.preview().caught).toContainEqual(expect.objectContaining({ axis: "z", v: 12 }));
  });
});

describe("a drag put back", () => {
  const keys = () => {
    let heard: ((e: unknown) => void) | null = null;
    return { window: { addEventListener: (_: string, on: unknown) => void (heard = on as (e: unknown) => void), removeEventListener: () => void (heard = null) }, press: (key: string) => heard?.({ key, preventDefault: () => undefined, stopImmediatePropagation: () => undefined }) };
  };

  it("by Escape and by a change of mode, through the pointer's kit", () => {
    for (const how of ["escape", "mode"] as const) {
      setEditMode("move");
      const heard = keys();
      const holder = dragHolder(() => heard.window as unknown as Window);
      let made!: ReturnType<typeof run>;
      holder.take(1, null, (ended) => (made = run(design(), { ended })).drag);
      holder.move(1, [70, 50], {});
      if (how === "escape") heard.press("Escape");
      else setEditMode(null);
      expect(holder.held()).toBeNull();
      expect(moveState()).toEqual({ preview: null, ended: "back" });
      expect(holder.release(1)).toBe(false);
      made.drag.release();
      expect(made.state().undo.length).toBe(0);
      expect(moveDragging()).toBe(false);
    }
  });

  it("where what is dragged was changed, taken away or selected no longer", () => {
    const d = run();
    const same = heldOf(d.state().project.id, d.now(), [], [1], 12);
    stillHeld(same);
    expect(moveDragging()).toBe(true);
    const changed = { ...d.now(), models: [part(1, [21, 30], [40, 20, 6], 2)] };
    for (const now of [heldOf(d.state().project.id, changed, [], [1], 12), heldOf(d.state().project.id, d.now(), [], [2], 12), heldOf(d.state().project.id, d.now(), [], [1], 14), null]) {
      const one = run();
      one.drag.move([70, 50], {});
      stillHeld(now);
      expect(moveDragging()).toBe(false);
      expect(moveState().preview).toBeNull();
      expect(one.ended).toHaveBeenCalledTimes(1);
      one.drag.release();
      expect(one.state().undo.length).toBe(0);
    }
  });
});
