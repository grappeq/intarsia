import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step } from "../core/types";
import { newProject } from "../state/model";
import { cutThroughAbove, endChosen, holdsAtTheChuck } from "./partEnds";
import { neckSaid, NOTHING_HOLDS } from "./turningPanel";

// Two parts along one bar, 20 long each: part 1 from 10, part 2 from 40.
const part = (id: number, x: number) => ({ id, name: `part ${id}`, at: [x, 5], size: [20, 10, 10] }) as unknown as PlacedModel;
const off = (id: string, model = 1, task: Record<string, unknown> = {}, more: Partial<Step> = {}) => ({ id, name: id, regionIds: [], task: { type: "part_off", model, toolId: "m", neck: 2, ...task }, ...more }) as unknown as Step;
const far = (id: string, model = 1, neck = 0, more: Partial<Step> = {}) => off(id, model, { end: "far", neck }, more);
const lathe = { id: "lathe", name: "lathe", regionIds: [], task: { type: "lathe", model: 1 } } as unknown as Step;
const project = (steps: Step[], held = true): Project => ({
  ...newProject("Bar"),
  design: { sourceName: "", width: 100, height: 30, scale: 1, mirror: false, regions: [], models: [part(1, 10), part(2, 40)] },
  base: { thickness: 30, material: "hardwood", held: "axis", ...(held ? { farEnd: "tailstock" } : {}) } as Project["base"],
  steps,
});
const order = (steps: Step[]) => steps.map((s) => s.id);
const taskOf = (steps: Step[], id: string) => steps.find((s) => s.id === id)!.task as { end?: string; neck: number };

describe("a far end cut through above a parting off by the chuck", () => {
  it("leaves nothing to hold its own part, or one nearer the chuck", () => {
    for (const neck of [0, -0.2]) {
      expect(cutThroughAbove(project([far("f", 1, neck), off("c")]), "c")).toBe(true);
      expect(cutThroughAbove(project([far("f", 2, neck), off("c")]), "c")).toBe(true);
    }
    expect(holdsAtTheChuck(project([far("f"), off("c")]), "c")).toBe(false);
    expect(neckSaid(0, "chuck", holdsAtTheChuck(project([far("f"), off("c")]), "c"))).toEqual({ text: NOTHING_HOLDS, refused: true });
  });

  it("says nothing of a part further out, nor of one with a neck, suppressed, with no mill or below", () => {
    expect(cutThroughAbove(project([far("f", 1), off("c", 2)]), "c")).toBe(false);
    expect(cutThroughAbove(project([far("f", 1, 2), off("c")]), "c")).toBe(false);
    expect(cutThroughAbove(project([far("f", 1, 0, { suppressed: true }), off("c")]), "c")).toBe(false);
    expect(cutThroughAbove(project([off("f", 1, { end: "far", neck: 0, toolId: null }), off("c")]), "c")).toBe(false);
    expect(cutThroughAbove(project([off("c"), far("f")]), "c")).toBe(false);
    expect(holdsAtTheChuck(project([off("c")]), "c")).toBe(true);
    expect(holdsAtTheChuck(project([off("c")], false), "c")).toBe(false);
  });
});

describe("the end chosen on a parting off in the list", () => {
  it("puts one that becomes the far one just above the same part's by the chuck", () => {
    const steps = endChosen(project([lathe, off("c"), off("other", 2), off("x")]), "x", "far");
    expect(order(steps)).toEqual(["lathe", "x", "c", "other"]);
    expect(taskOf(steps, "x")).toMatchObject({ end: "far", neck: 2 });
  });

  it("leaves it where it is when it is above already, or the part has none by the chuck", () => {
    expect(order(endChosen(project([off("x"), lathe, off("c")]), "x", "far"))).toEqual(["x", "lathe", "c"]);
    expect(order(endChosen(project([off("other", 2), off("x")]), "x", "far"))).toEqual(["other", "x"]);
  });

  it("puts one that becomes the chuck's just below the same part's far one, and counts what is then above it", () => {
    const steps = endChosen(project([far("x", 1, -0.2), lathe, far("f"), off("other", 2)]), "x", "chuck");
    expect(order(steps)).toEqual(["lathe", "f", "x", "other"]);
    expect(taskOf(steps, "x")).toMatchObject({ neck: 2 });
    expect(taskOf(steps, "x").end).toBeUndefined();
  });

  it("takes a neck of 0 or below along as 0 where the far end holds the part, else the default", () => {
    expect(taskOf(endChosen(project([far("x", 1, -0.2)]), "x", "chuck"), "x").neck).toBe(0);
    expect(taskOf(endChosen(project([far("x", 1, 0)], false), "x", "chuck"), "x").neck).toBe(2);
    expect(taskOf(endChosen(project([far("f", 2), far("x", 1, 0)]), "x", "chuck"), "x").neck).toBe(2);
    expect(taskOf(endChosen(project([far("x", 1, 3)], false), "x", "chuck"), "x").neck).toBe(3);
  });

  it("changes nothing for the end it has already", () => {
    const list = project([off("c", 1, { neck: 0 })], false);
    expect(endChosen(list, "c", "chuck")).toBe(list.steps);
  });
});
