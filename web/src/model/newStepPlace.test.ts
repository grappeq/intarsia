import { describe, expect, it } from "vitest";
import type { Step, StepSide } from "../core/types";
import { abovePartOff, insertAt, insertNew, newStepPlace, partShapesPicked } from "./newStepPlace";
import { NOT_BUILT_AFTER_A_TURN } from "./partShapeKinds";
import { bottomShapes, pocket, project, topShapes, turn } from "./testParts";

const side = (stepId: string, n: number, face: "top" | "bottom"): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: face === "top" ? [[1, 0, 0], [0, 1, 0], [0, 0, 1]] : [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] });
const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")];
const steps = [pocket("a", []), turn("t1"), pocket("b", [])];
const design = project(steps, [...topShapes(), ...bottomShapes()]).design!;

describe("where a new step on a part's shapes goes", () => {
  it("is the end of the list, as ever, with no part's shape picked", () => {
    const place = newStepPlace(sides, 1, design, []);
    expect(place.side).toBeNull();
    expect(place.index(steps)).toBe(3);
    expect(place.takes("facing")).toEqual({ ok: true });
  });

  it("is the end of side 1, before the turn, with side 1's shapes picked and the switch on side 1", () => {
    const place = newStepPlace(sides, 1, design, [1]);
    expect(place.side).toBe(1);
    expect(place.index(steps)).toBe(1);
    expect(place.afterTurn).toBe(false);
    expect(place.takes("facing")).toEqual({ ok: true });
  });

  it("is the end of the list with side 2's shapes picked, and facing is refused there with the core's words", () => {
    const place = newStepPlace(sides, 2, design, [4]);
    expect(place.side).toBe(2);
    expect(place.index(steps)).toBe(3);
    expect(place.afterTurn).toBe(true);
    expect(place.takes("facing")).toEqual({ ok: false, why: NOT_BUILT_AFTER_A_TURN });
    expect(place.takes("pocket")).toEqual({ ok: true });
    expect(place.takes("drill")).toEqual({ ok: true });
  });

  it("refuses facing for side 2's shapes still selected while the switch is on side 1, or on none", () => {
    for (const choice of [1, null]) {
      const place = newStepPlace(sides, choice, design, [4]);
      expect(place.afterTurn).toBe(true);
      expect(place.takes("facing")).toEqual({ ok: false, why: NOT_BUILT_AFTER_A_TURN });
    }
    expect(newStepPlace([], null, design, [4]).takes("facing")).toEqual({ ok: false, why: NOT_BUILT_AFTER_A_TURN });
  });

  it("is the end of the list, whatever the switch, for a list with no turn that counts", () => {
    const place = newStepPlace([], 2, design, [1]);
    expect(place.side).toBeNull();
    expect(place.index(steps)).toBe(3);
  });

  it("knows a part's shape from a drawn one", () => {
    expect(partShapesPicked(design, [1])).toBe(true);
    expect(partShapesPicked(design, [99])).toBe(false);
    expect(partShapesPicked(design, [])).toBe(false);
  });

  it("puts a step in at an index, at the end for one past it", () => {
    const [a, t, b] = steps;
    const c = pocket("c", []);
    expect(insertAt(steps, 1, c).map((s) => s.id)).toEqual(["a", "c", "t1", "b"]);
    expect(insertAt(steps, 9, c).map((s) => s.id)).toEqual([a.id, t.id, b.id, "c"]);
  });
});

describe("a new step where the list ends in a parting off", () => {
  const of = (id: string, type: string) => ({ id, name: id, task: { type } }) as unknown as Step;
  const ids = (list: Step[]) => list.map((s) => s.id);
  const list = [of("a", "pocket"), of("o", "part_off"), of("q", "part_off")];

  it("goes just above it, and a parting off last", () => {
    expect(abovePartOff(list, "facing", 3)).toBe(1);
    expect(abovePartOff(list, "lathe", 2)).toBe(1);
    expect(abovePartOff(list, "part_off", 3)).toBe(3);
    expect(abovePartOff(list, "facing", 0)).toBe(0);
    expect(abovePartOff([of("o", "part_off"), of("a", "pocket")], "facing", 2)).toBe(2);
    expect(ids(insertNew(list, undefined, of("n", "turn")))).toEqual(["a", "n", "o", "q"]);
  });

  it("keeps a place that is named", () => {
    expect(ids(insertNew(list, "o", of("n", "facing")))).toEqual(["a", "o", "n", "q"]);
  });

  it("puts a parting off at a far end above the same part's by the chuck", () => {
    const off = (id: string, model: number, end?: "far") => ({ id, name: id, task: { type: "part_off", model, ...(end ? { end } : {}) } }) as unknown as Step;
    const both = [of("a", "lathe"), off("b", 2), off("c", 1)];
    expect(ids(insertNew(both, undefined, off("n", 1, "far")))).toEqual(["a", "b", "n", "c"]);
    expect(ids(insertNew(both, undefined, off("n", 3, "far")))).toEqual(["a", "b", "c", "n"]);
    expect(ids(insertNew(both, undefined, off("n", 1)))).toEqual(["a", "b", "c", "n"]);
    // With none by the chuck it goes last.
    expect(ids(insertNew([off("f", 1, "far")], undefined, off("n", 1, "far")))).toEqual(["f", "n"]);
  });
});
