// The Move mode's row, handles and place in the list of modes, rendered to text: no window is needed for that.

import { describe, expect, it, vi } from "vitest";

// The page's stores give no snapshot for a server: in a render to text they give the one they have.
vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

const seen = vi.hoisted(() => ({ app: null as object | null }));
vi.mock("../../state/store", async (original) => {
  const store = await original<typeof import("../../state/store")>();
  return { ...store, useApp: () => ({ ...store.useApp(), ...seen.app }) };
});

import { renderToStaticMarkup } from "react-dom/server";
import type { Design } from "../../core/types";
import { setEditMode } from "../../state/editMode";
import { endMovePreview, showMove } from "../../state/moveMode";
import { initial } from "../../state/store";
import { MODES } from "../modes";
import type { ModeNow } from "../modes/mode";
import { moveMeanwhile } from "./meanwhile";

const design: Design = {
  sourceName: "",
  width: 200,
  height: 120,
  scale: 1,
  mirror: false,
  layers: [],
  regions: [{ id: 1, outer: [[10, 20], [60, 20], [60, 50], [10, 50]], holes: [] }],
  models: [{ id: 7, fingerprint: "f", name: "tall.step", up: "+z", at: [100, 40], size: [20, 10, 30] }],
};

const app = (selection: number[], selectedParts: number[]) => {
  seen.app = { selection, selectedParts, project: { ...initial.project, design, base: { ...initial.project.base, thickness: 12 } } };
};

/** What `ask` gets of each mode as it is now, for the screens. */
function ofMode<T>(name: string, ask: (now: ModeNow) => T): T {
  let got!: T;
  const Probe = () => {
    const all = MODES.map((mode) => ({ mode, now: mode.use(design) }));
    got = ask(all.find((one) => one.mode.name === name)!.now);
    return null;
  };
  renderToStaticMarkup(<Probe />);
  return got;
}

describe("the Move mode", () => {
  it("stands before Rotate, and alone drags what is selected", () => {
    expect(MODES.map((m) => m.name).slice(0, 2)).toEqual(["move", "rotate"]);
    app([1], []);
    expect(ofMode("move", (now) => [typeof now.drag, now.keepsFrame, now.why])).toEqual(["function", true, null]);
    for (const other of ["rotate", "scale"] as const) expect(ofMode(other, (now) => now.drag), other).toBeUndefined();
  });

  it("is greyed with why where nothing is selected", () => {
    app([], []);
    expect(ofMode("move", (now) => now.why)).toBe("Select a shape or a part to move");
  });

  it("has the place fields and the buttons that line up, Centre Z greyed for a part taller than the material", () => {
    setEditMode("move");
    app([], [7]);
    const row = renderToStaticMarkup(<>{ofMode("move", (now) => now.row(true))}</>);
    for (const label of ["Centre X across the material", "Centre Y across the material", "Centre Z across the material: not now. Taller than the material", "Flush with the material&#x27;s top", "Sit on the material&#x27;s bottom"]) expect(row).toContain(label);
    expect(row).toContain('class="place-axis x"');
    expect(row).toContain('class="place-axis z"');
    setEditMode(null);
  });

  it("has a handle for X and Y and none for Z in the flat drawing, and its fields show the place as it is dragged", () => {
    setEditMode("move");
    app([], [7]);
    const flat = () => renderToStaticMarkup(<svg>{ofMode("move", (now) => now.flat({ pixel: 1, height: 120, toPicture: () => null }))}</svg>);
    expect(flat()).toContain('aria-label="Move along X"');
    expect(flat()).toContain('aria-label="Move along Y"');
    expect(flat()).not.toContain("Move along Z");
    showMove({ kind: "body", side: null, shapes: [], parts: [7], was: { lo: [100, 40, 0], hi: [120, 50, 30] }, by: [12, -3, 0], moved: true, caught: [] });
    const dragged = flat();
    expect(dragged).toContain("+12 × −3 mm");
    expect(dragged).toContain('class="move-was"');
    expect(dragged).not.toContain("Move along");
    expect(renderToStaticMarkup(<>{ofMode("move", (now) => now.row(true))}</>)).toContain('value="112"');
    endMovePreview("back");
    setEditMode(null);
  });

  it("carries the selected shapes and parts in the drawing, and leaves the rest", () => {
    const shown = moveMeanwhile({ kind: "body", side: null, shapes: [1], parts: [7], was: { lo: [0, 0, 0], hi: [1, 1, 1] }, by: [5, 3, 0], moved: true, caught: [] });
    expect(shown.transform(1, undefined)).toBe("translate(5 -3)");
    expect(shown.transform(-1, 7)).toBe("translate(5 -3)");
    expect(shown.transform(9, 7)).toBe("translate(5 -3)");
    expect(shown.transform(2, undefined)).toBeUndefined();
    expect(shown.transform(-1, 8)).toBeUndefined();
    expect(moveMeanwhile(null).transform(1, undefined)).toBeUndefined();
  });
});
