// A box and "alike" with the face underneath up: they take the shapes of the face that is up and none of the other, in either view.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, Feature, Step, StepType } from "../core/types";
import { newProject, newStep } from "../state/model";
import { alikeOffers, alikeToAdd } from "./alike";
import { boxIntoSelection, boxIntoStep } from "./boxPick";
import { withTie } from "./tie";

const setup = newProject().setup;
const square = (x: number, y: number, s: number): [number, number][] => [[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
const region = (id: number, key: string, feature: Partial<Feature> = {}): DesignRegion => ({ id, outer: square(id * 20, 0, 4), holes: [], feature: { model: 1, key, kind: "hole", floor: 0, top: 10, hole: { diameter: 6, end: "through" }, ...feature } });
// Shapes 1 and 2 are through holes of the face first up, 3 and 4 of the face underneath: all of one size, so all alike.
const design = (): Design => ({
  sourceName: "", width: 300, height: 100, scale: 1, mirror: false,
  regions: [region(1, "hole@1,1,10"), region(2, "hole@2,2,10"), region(3, "bottom:hole@1,1,10"), region(4, "bottom:hole@2,2,10")],
  models: [{ id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [0, 0], size: [80, 60, 12] }],
});
const drill = (ids: number[]): Step => withTie(newStep("drill" as StepType, ids, [], setup), {});

describe("a box with the face underneath up", () => {
  it("takes the shapes of the face up into the selection, whichever it is", () => {
    const none = { ids: [], levels: {} };
    expect(boxIntoSelection(none, design(), [1, 2, 3, 4], "top").picked.ids).toEqual([1, 2]);
    expect(boxIntoSelection(none, design(), [1, 2, 3, 4], "bottom").picked.ids).toEqual([3, 4]);
    // What is picked already stays.
    expect(boxIntoSelection({ ids: [1], levels: {} }, design(), [3, 4], "bottom").picked.ids).toEqual([1, 3, 4]);
  });

  it("takes the shapes of the face up into the open step, whichever it is", () => {
    const owners = new Map();
    expect(boxIntoStep(drill([]), design(), [1, 2, 3, 4], owners, "top").step.regionIds).toEqual([1, 2]);
    expect(boxIntoStep(drill([]), design(), [1, 2, 3, 4], owners, "bottom").step.regionIds).toEqual([3, 4]);
  });
});

describe("shapes alike with the face underneath up", () => {
  it("are offered of the face that is up only, though a through hole is alike across the faces", () => {
    const step = drill([1]);
    expect(alikeToAdd(step, design(), 1, undefined, "top")).toEqual([2]);
    const under = drill([3]);
    expect(alikeToAdd(under, design(), 3, undefined, "bottom")).toEqual([4]);
    expect([...alikeOffers(step, design(), "top").entries()]).toEqual([[1, [2]]]);
    expect([...alikeOffers(under, design(), "bottom").entries()]).toEqual([[3, [4]]]);
  });
});
