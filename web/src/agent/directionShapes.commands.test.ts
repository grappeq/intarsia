// A part's shapes seen with the bar on the 4th axis turned to an angle (`a30:area@...`), which the page makes none of yet but a
// project file or an agent can bring: they are of no face, and nothing is said of them as of the face first up.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { FlatArea, FoundShape, Project, Step, StepSide } from "../core/types";
import { facesAsked, facesHeld } from "../model/facesUp";
import { carried } from "../model/features";
import { regionsLying } from "../model/lying";
import { recessLevels } from "../model/otherSides";
import { faceOfKey, faceOfShape, keyWithoutFace } from "../model/shapeFaces";
import { lineFor } from "../model/sideView";
import { bottomShapes, pocket, project, topShapes, turn } from "../model/testParts";
import { onOtherFace, shapeHidden } from "../model/tiedLook";
import { withFaceWritten, withUndersideTrimmed } from "../model/undersides";
import { withStockCarried } from "../model/undersideThickness";
import { withUndersideUnlaid } from "../model/unlaid";
import { heldFor, stepWaiting } from "../model/undersideWaits";
import { initial, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";
import { faceSaid, placeNewStep, updateRefused } from "./otherSide";
import { drawingSvg } from "./render";

/** The plate's shapes of the face first up, as one seen with the bar turned to `angle` keys them. */
const directed = (angle = "30"): FoundShape[] => topShapes().map((shape) => ({ ...shape, feature: { ...shape.feature, key: `a${angle}:${shape.feature.key}` } }));
const top = topShapes();
/** Shapes 0 up to `top.length` are of the face first up, those after of the direction. */
const all = [...top, ...directed()];
const first = top.length;

const side = (stepId: string, n: number, face: StepSide["face"], angle?: number): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, angle, stretch: n - 1, lie: null, rotation: [] });
const sides = [side("a", 1, "top", 0), side("t", 2, null, 30), side("b", 2, null, 30)];
const design = project([], all).design!;

describe("a key of a direction", () => {
  it("is of no face, and its key is what follows the mark", () => {
    for (const mark of ["a30", "a22.5", "a90", "a0", "a-45"]) {
      expect(faceOfKey(`${mark}:area@1.00,2.00,3.00`)).toBeNull();
      expect(keyWithoutFace(`${mark}:area@1.00,2.00,3.00`)).toBe("area@1.00,2.00,3.00");
    }
    expect(faceOfShape({ key: "a30:outline@0.00,0.00,0.00" })).toBeNull();
    expect(faceOfKey("a:area@1.00,2.00,3.00")).toBe("top");
  });

  it("is offered on no face's list and not drawn as the top's", () => {
    const feature = all[first].feature;
    for (const face of ["top", "bottom", "front"] as const) {
      expect(shapeHidden(feature, null, false, face)).toBe(true);
      expect(onOtherFace(feature, face)).toBe(true);
      expect(regionsLying(design.regions, face, null, [70, 50, 12]).some((region) => faceOfShape(region.feature) === null)).toBe(false);
    }
    expect(shapeHidden(feature, null, true)).toBe(true);
    expect(lineFor(design, { shape: first, at: 0 } as never, { width: 70, height: 50 }, 12)).toBeNull();
  });

  it("is left out of the drawing's picture, and not counted as an edge's", () => {
    const { svg } = drawingSvg(project([], all), 600, initial.lists);
    const plain = drawingSvg(project([], top), 600, initial.lists).svg;
    expect(svg.match(/<path/g)!.length).toBe(plain.match(/<path/g)!.length);
    expect(svg).not.toContain("edges are not drawn");
    expect(svg).not.toContain("edge is not drawn");
  });

  it("is not asked for as a face's shapes, and does not stand for a level of the top", () => {
    const held = project([pocket("a", [first])], all);
    expect(facesHeld(held)).toEqual([]);
    expect(facesAsked(held)).toEqual([]);
    const outline = top.find((shape) => shape.feature.kind === "outline")!;
    const areas: FlatArea[] = [
      { key: "area@face", outer: outline.outer, floor: 12 },
      { key: "area@low", outer: outline.outer, top: 12, floor: 6 },
    ];
    const withLevels = { ...outline, feature: { ...outline.feature, areas } };
    const alike = { ...outline, feature: { ...outline.feature, kind: "area" as const, key: "a30:area@low" } };
    const found = recessLevels(project([], [withLevels, alike]).design!, 1, "top");
    expect(found.map((one) => one.areas.map((area) => area.key))).toEqual([["area@low"]]);
  });

  it("stays in the drawing when a face's shapes are trimmed, written anew, unlaid or carried by the stock", () => {
    const p = project([], [...top, ...bottomShapes(), ...directed()]);
    const trimmed = withUndersideTrimmed(p).design!.regions;
    expect(trimmed.filter((region) => faceOfShape(region.feature) === null)).toHaveLength(first);
    expect(trimmed.some((region) => faceOfShape(region.feature) === "bottom")).toBe(false);
    const written = withFaceWritten(p.design!, 1, "bottom", [], []).regions;
    expect(written.filter((region) => faceOfShape(region.feature) === null)).toHaveLength(first);
    const q = project([], all);
    const thicker: Project = { ...q, base: { ...q.base, thickness: 15 } };
    expect(withStockCarried(q, thicker)).toBe(thicker);
    expect(withUndersideUnlaid(thicker)).toBe(thicker);
  });

  it("moves with its part along the bar, and is marked lost by any other move", () => {
    const before = design.models![0];
    const along = carried(design, before, { ...before, at: [before.at[0] + 5, before.at[1]] }).regions[first];
    expect(along.feature!.lost).toBeUndefined();
    expect(along.outer[0][0]).toBeCloseTo(all[first].outer[0][0] + 5);
    for (const change of [{ at: [before.at[0], before.at[1] + 1] as [number, number] }, { lift: (before.lift ?? 0) + 1 }, { turn: (before.turn ?? 0) + 90 }]) {
      const moved = carried(design, before, { ...before, ...change }).regions[first];
      expect(moved.feature!.lost).toBe(true);
      expect(moved.outer).toEqual(all[first].outer);
    }
  });
});

describe("a step that holds a shape of a direction", () => {
  const steps = [pocket("a", [first]), turn(), pocket("b", [first])];

  it("is not said to wait: the core builds it or refuses it in its own words", () => {
    for (const id of ["a", "b"]) expect(stepWaiting({ id, regionIds: [first] }, design, sides, steps)).toBeNull();
    expect(stepWaiting({ id: "a", regionIds: [first] }, design, [])).toBeNull();
    expect(stepWaiting({ id: "b", regionIds: [first] }, design, [side("b", 2, "bottom")])).toBeNull();
    // With a face's shapes too, the core says the direction's matter first.
    expect(stepWaiting({ id: "b", regionIds: [0, first] }, design, sides, steps)).toBeNull();
    const p = project(steps, all);
    expect(heldFor(p, p.steps[0])).toBeNull();
  });

  it("says of a face's shapes at a slant what the core says", () => {
    expect(stepWaiting({ id: "b", regionIds: [0] }, design, sides, steps)!.detail).toBe(
      "Its shapes are the part's seen from the face first up, and here the bar is turned to 30°: choose the part's shapes seen with the bar turned to 30°, or move the step.",
    );
  });

  it("is not told as of a face, nor as a top shape mixed with another", () => {
    const counted = [side("a", 1, "top"), side("t", 2, "bottom"), side("b", 2, "bottom")];
    expect(faceSaid(all[first].feature, counted)).toEqual({});
    expect(placeNewStep("pocket", design, steps as Step[], counted, [first])).toEqual({});
    expect(updateRefused("pocket", design, counted, "a", [0, first])).toBeNull();
  });

  it("is told to an agent with no face and no depths", async () => {
    const state: AppState = { ...initial, ready: true, project: project([], all) };
    const host: Host = { state: () => state, preview: () => state, apply: async () => state };
    const shapes = ((await runCommand("project_get", {}, host)) as { shapes: Record<string, unknown>[] }).shapes;
    const one = shapes.find((shape) => shape.id === first)!;
    const same = shapes.find((shape) => shape.id === 0)!;
    expect(same.to).toBeDefined();
    for (const key of ["face", "from", "to"]) expect(one[key]).toBeUndefined();
  });
});
