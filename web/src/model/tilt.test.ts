// A part's tilt in the page's keys and in what it does to a placing without the core. Against the core: `tiltCore.test.ts`.

import { describe, expect, it, vi } from "vitest";
import type { FoundShape, PlacedModel, Project } from "../core/types";
import { turnSelection } from "../state/arrangeParts";
import { angleStamp } from "./angleShapes";
import { edgeUnseen } from "./edgePage";
import { sameStanding } from "./features";
import { createLevelKeying } from "./levels";
import { createFeatureNotes, standingKey } from "./notes";
import { outlineKey } from "./outline";
import { carriable, stoodOn, turnedTo } from "./place";
import { sameStance, stanceOf } from "./stance";
import { unreachedKey } from "./unreached";

const flat: PlacedModel = { id: 1, fingerprint: "f".repeat(64), name: "p.step", up: "+z", at: [10, 10], size: [40, 30, 10] };
const one: PlacedModel = { ...flat, tilt: [20, 30] };
const two: PlacedModel = { ...flat, tilt: [20, 30.000001] };
const project = { id: "p", base: { thickness: 12 }, steps: [], design: { width: 100, height: 80, scale: 1, mirror: false, regions: [], models: [flat] } } as unknown as Project;

describe("how a part stands, in every key", () => {
  it("is the side up alone for an untilted part, so that its keys are the old ones", () => {
    expect(stanceOf(flat)).toBe("+z");
    expect(outlineKey(flat)).toBe(`${flat.fingerprint}|all|+z|0`);
    expect(standingKey(flat)).toBe(`${flat.fingerprint}|all|+z`);
    expect(unreachedKey(project, flat)).toBe(JSON.stringify(["p", 1, flat.fingerprint, null, "+z", [10, 10], 0, 0, [40, 30, 10], 12, 100, 80, 1, false, ""]));
    expect(angleStamp(project, flat, 30)).toBe(JSON.stringify(["p", 30, [1, flat.fingerprint, undefined, "+z", [10, 10], 0, 0, [40, 30, 10]], [100, 80, 12, "rectangular"]]));
    expect(stanceOf({ up: "+z", tilt: [-0, 5] })).toBe("+z~0~5");
  });

  it("tells two placings that differ in tilt alone apart", () => {
    for (const [a, b] of [[flat, one], [one, two]]) {
      expect(outlineKey(a)).not.toBe(outlineKey(b));
      expect(standingKey(a)).not.toBe(standingKey(b));
      expect(unreachedKey(project, a)).not.toBe(unreachedKey(project, b));
      expect(angleStamp(project, a, 30)).not.toBe(angleStamp(project, b, 30));
      expect(sameStanding(a, b)).toBe(false);
      expect(carriable(a, b)).toBe(false);
    }
    expect(carriable(one, turnedTo(one, 40))).toBe(true);
  });

  it("keys the notes and the levels of each tilt by itself", async () => {
    const notes = createFeatureNotes(async () => ({ shapes: [], notes: ["said"] }));
    await notes.ask(one);
    expect(notes.get(one)?.notes).toEqual(["said"]);
    expect(notes.get(two)).toBeUndefined();
    const find = vi.fn(async (): Promise<FoundShape[]> => []);
    const keying = createLevelKeying(find);
    const outline = { id: 1, outer: [], holes: [], feature: { model: 1, key: "o", kind: "outline" as const, floor: 0, areas: [{ outer: [], floor: 1 }] } };
    for (const model of [flat, one, two, one]) keying({ ...project.design!, regions: [outline], models: [model] }, () => {});
    expect(find).toHaveBeenCalledTimes(3);
  });

  it("takes a tilt a sum has left a hair off for the same", () => {
    expect(sameStance(one, { up: "+z", tilt: [20 + 1e-12, 30] })).toBe(true);
    expect(sameStance(one, two)).toBe(false);
    expect(sameStance(flat, one)).toBe(false);
  });
});

describe("a tilted part placed by the page alone", () => {
  it("keeps its tilt through a turn about Z, by itself and in a selection", () => {
    expect(turnedTo(one, 50)).toMatchObject({ tilt: [20, 30], turn: 50 });
    const turned = turnSelection({ ...project.design!, models: [one] }, [], [1], 90, [0.5, 0.5]);
    expect(turned.models![0]).toMatchObject({ tilt: [20, 30], turn: 90, up: "+z" });
  });

  it("has no shapes seen from an edge, as the core says", () => {
    expect(edgeUnseen(one, "front", [100, 80, 12])).toBe("tilted");
    expect(edgeUnseen(flat, "front", [100, 80, 12])).toBeNull();
  });

  it("is not stood on a side without its file", () => {
    expect(() => stoodOn(one, "+z")).toThrow(/tilted/);
  });
});

