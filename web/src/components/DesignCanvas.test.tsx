// The flat drawing rendered to text, as it first lay and as it lies: no window is needed for that.
import { describe, expect, it, vi } from "vitest";

// The page's stores give no snapshot for a server: in a render to text they give the one they have.
vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));

const seen = vi.hoisted(() => ({ lie: null as readonly (readonly number[])[] | null, shown: "drawn" }));
vi.mock("../state/pickingNow", () => ({ usePickView: () => ({ side: seen.lie ? 2 : 1, face: seen.lie ? "bottom" : "top", lie: seen.lie }) }));
vi.mock("../state/shownAs", () => ({ shownAs: { set: () => undefined }, useShownAs: () => seen.shown }));
vi.mock("../state/useStepSides", () => ({ useStepSides: () => [], useSidesOf: () => [] }));
vi.mock("./PickingFor", () => ({ PickingFor: () => null }));

import { renderToStaticMarkup } from "react-dom/server";
import type { Design } from "../core/types";
import { moveRotation } from "../model/lie";
import { DesignCanvas } from "./DesignCanvas";

const design: Design = { sourceName: "", width: 200, height: 120, scale: 1, mirror: false, regions: [{ id: 1, outer: [[10, 20], [60, 20], [60, 50], [10, 50]], holes: [] }], layers: [] };

const draw = (lie: typeof seen.lie, shown = "drawn") => {
  seen.lie = lie;
  seen.shown = shown;
  return renderToStaticMarkup(<DesignCanvas design={design} narrow={[]} cuttable={[]} />);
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

  it("shows everything where it lies, under one transform, with the note", () => {
    const out = draw(moveRotation({ about: "y", angle: 180 }), "lies");
    expect(out).toContain('<g transform="matrix(-1 0 0 1 200 0)">');
    expect(out).toContain("As it lies for side 2: left and right are swapped.");
  });
});
