// The flat drawing rendered to text, as it first lay and as it lies: no window is needed for that.
import { describe, expect, it, vi } from "vitest";

// The page's stores give no snapshot for a server: in a render to text they give the one they have.
vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));

const seen = vi.hoisted(() => ({ lie: null as readonly (readonly number[])[] | null, shown: "drawn", sides: [] as unknown[], app: null as object | null }));
vi.mock("../state/pickingNow", () => ({ usePickView: () => ({ side: seen.lie ? 2 : 1, face: seen.lie ? "bottom" : "top", lie: seen.lie }) }));
vi.mock("../state/shownAs", () => ({ shownAs: { set: () => undefined }, useShownAs: () => seen.shown }));
vi.mock("../state/useStepSides", () => ({ useStepSides: () => seen.sides, useSidesOf: () => seen.sides }));
vi.mock("../state/store", async (original) => {
  const store = await original<typeof import("../state/store")>();
  return { ...store, useApp: () => ({ ...store.useApp(), ...seen.app }) };
});
vi.mock("./PickingFor", () => ({ PickingFor: () => null }));
// Picking is in the flat drawing in this browser, so that a part's shapes are looked at there and not in 3D.
vi.stubGlobal("localStorage", { getItem: () => keptPickView(false), setItem: () => undefined });

import { renderToStaticMarkup } from "react-dom/server";
import type { Design } from "../core/types";
import { moveRotation } from "../model/lie";
import { keptPickView } from "../state/solidView";
import { initial } from "../state/store";
import { DesignCanvas } from "./DesignCanvas";

const initialProject = initial.project;
const design: Design = { sourceName: "", width: 200, height: 120, scale: 1, mirror: false, regions: [{ id: 1, outer: [[10, 20], [60, 20], [60, 50], [10, 50]], holes: [] }], layers: [] };

const draw = (lie: typeof seen.lie, shown = "drawn", of: Design = design) => {
  seen.lie = lie;
  seen.shown = shown;
  return renderToStaticMarkup(<DesignCanvas design={of} narrow={[]} cuttable={[]} />);
};

/** The drawing with a step open, `sides` the list's and its `regions` the step's. */
const drawStep = (sides: unknown[], of: Design, regionIds: number[], shown: string, lie: typeof seen.lie = null) => {
  seen.sides = sides;
  seen.app = { activeStepId: "b", project: { ...initialProject, steps: [{ id: "b", name: "Pocket", regionIds, task: { type: "pocket" } }] } };
  try {
    return draw(lie, shown, of);
  } finally {
    seen.sides = [];
    seen.app = null;
  }
};

describe("the flat drawing", () => {
  it("has no transform and no switch in a project with no turn, whatever is kept", () => {
    const out = draw(null, "lies");
    expect(out).not.toContain("matrix(");
    expect(out).not.toContain('aria-label="Shown"');
    expect(out).not.toContain("As it lies");
  });

  it("offers the switch after a turn, and keeps the drawing as drawn until it is asked for", () => {
    const out = draw(moveRotation({ about: "y", angle: 180 }));
    expect(out).toContain('aria-label="Shown"');
    expect(out).not.toContain("matrix(");
  });

  it("offers the switch for an open step in a list whose turns only spin the material", () => {
    const spin = moveRotation({ about: "z", angle: 90 });
    const sides = [{ stepId: "b", side: 2, sideName: "side 2", face: "top", stretch: 1, lie: null, rotation: spin }];
    const out = drawStep(sides, design, [1], "lies");
    expect(out).toContain('aria-label="Shown"');
    expect(out).toContain('<g transform="matrix(');
    expect(out).toContain("As it lies for side 2: turned a quarter round.");
    expect(out).toContain("1 shape, 30 × 50 mm");
  });

  it("says where a part's shape is, alone and with a drawn one, and draws it solid as it lies face up", () => {
    const over = moveRotation({ about: "y", angle: 180 });
    const sides = [{ stepId: "b", side: 2, sideName: "side 2", face: "bottom", stretch: 1, lie: null, rotation: over }];
    const parts: Design = {
      ...design,
      models: [{ id: 7, name: "bracket", path: "", at: [100, 80, 0], size: [20, 10, 5] }] as unknown as Design["models"],
      regions: [...design.regions, { id: 2, outer: [[100, 80], [120, 80], [120, 90], [100, 90]], holes: [], feature: { model: 7, key: "bottom:1", kind: "flat" } as never }],
    };
    expect(drawStep(sides, parts, [2], "lies", over)).toContain("1 shape, 20 × 10 mm, its bottom-left corner 80 mm from the left and 80 mm from the bottom");
    expect(drawStep(sides, parts, [1, 2], "lies", over)).toContain("2 shapes, 110 × 70 mm, its bottom-left corner 80 mm from the left and 20 mm from the bottom");
    expect(drawStep(sides, parts, [2], "lies", over)).not.toContain(" underside");
    expect(drawStep(sides, parts, [2], "drawn", over)).toContain(" underside");
  });

  it("mirrors a drawing that is scaled about the material's own width", () => {
    expect(draw(moveRotation({ about: "y", angle: 180 }), "lies", { ...design, scale: 2 })).toContain('<g transform="matrix(-1 0 0 1 400 0)">');
  });

  it("shows everything where it lies, under one transform, with the note", () => {
    const out = draw(moveRotation({ about: "y", angle: 180 }), "lies");
    expect(out).toContain('<g transform="matrix(-1 0 0 1 200 0)">');
    expect(out).toContain("As it lies for side 2: left and right are swapped.");
  });
});
