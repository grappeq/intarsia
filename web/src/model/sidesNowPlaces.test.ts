// What is written into the project is placed by the sides of the list as it is now, not by an answer of the core's that is behind it.
import { describe, expect, it } from "vitest";
import type { Design, Step, TurnStep } from "../core/types";
import { placeFor } from "../state/bringUp";
import { newStepPlace } from "./newStepPlace";

const step = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "contour" } } as unknown as Step);
const over = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about: "y", angle: 180 } as TurnStep } as unknown as Step);
const list = [step("a"), over("t"), step("b")];

describe("a place in the list while the core has not answered", () => {
  it("is at the end of the side's own stretch for a face brought up", () => {
    expect(placeFor(list, [], null, 1)).toMatchObject({ kind: "new", index: 1 });
  });

  it("is so for a new step on a part's shapes", () => {
    const design = { regions: [{ id: 4, feature: { model: 1, key: "hole:1" } }] } as unknown as Design;
    const place = newStepPlace([], 1, design, [4], list);
    expect(place.side).toBe(1);
    expect(place.index(list)).toBe(1);
  });
});
