import { describe, expect, it } from "vitest";
import type { Project, Step, ToolLists } from "../core/types";
import { DEFAULT_SETUP, newProject, sameSetup } from "./model";
import { parseRampAngle, cutMaterials, rampFor, rampLine, rampSnapshots, stepRamps, withRampAngle } from "./ramp";

const inlay = (material: string, regionIds = [1]): Step => ({ id: "i", name: "Inlay", material, regionIds, task: { type: "flat" } as never });
const pocket: Step = { id: "p", name: "Pocket", material: "hardwood", regionIds: [2], task: { type: "pocket" } as never };

function project(steps: Step[], stock = "oak", rampAngles?: Record<string, number>): Project {
  const p = newProject("T");
  return { ...p, base: { ...p.base, material: stock }, steps, rampAngles, setup: { ...DEFAULT_SETUP, rampAngle: 5, rampByMaterial: true } };
}
const lists = (...m: { key: string; rampAngle?: number }[]): ToolLists => ({ materials: m });

describe("the ramp angle of each file", () => {
  it("gives an inlay's pocket the stock's angle and its plug its own", () => {
    const p = project([inlay("brass")], "oak", { oak: 8, brass: 2 });
    expect(stepRamps(p.steps[0], p, p.setup).map((r) => [r.name, r.material, r.angle])).toEqual([
      ["pocket", "oak", 8],
      ["insert", "brass", 2],
    ]);
    expect(rampLine(p.steps[0], p, p.setup, lists({ key: "oak", label: "Oak" } as never, { key: "brass", label: "Brass" } as never))).toBe("Pocket in Oak 8°, insert in Brass 2°");
  });

  it("gives a plain operation one file, in the stock", () => {
    const p = project([pocket], "brass", { brass: 1.5 });
    expect(stepRamps(pocket, p, p.setup)).toHaveLength(1);
    expect(stepRamps(pocket, p, p.setup)[0].angle).toBe(1.5);
  });

  it("falls back to the ramp angle for a material with none", () => {
    const p = project([inlay("brass")], "oak", { oak: 8 });
    expect(stepRamps(p.steps[0], p, p.setup).map((r) => r.angle)).toEqual([8, 5]);
  });

  it("uses the ramp angle everywhere when not by material", () => {
    const p = project([inlay("brass")], "oak", { oak: 8, brass: 2 });
    const setup = { ...p.setup, rampByMaterial: false };
    expect(stepRamps(p.steps[0], p, setup).map((r) => r.angle)).toEqual([5, 5]);
    expect(rampFor(setup, "oak", { oak: 8 })).toBe(5);
    expect(rampFor(p.setup, "oak", undefined)).toBe(5);
  });

  it("gives a facing that trims a plug the plug's material", () => {
    const facing: Step = { id: "f", name: "Trim", material: "hardwood", regionIds: [1], task: { type: "facing", above: 1, aboveAuto: false } as never };
    const p = project([inlay("brass"), facing], "oak", { oak: 8, brass: 2 });
    expect(stepRamps(facing, p, p.setup)[0].angle).toBe(2);
  });
});

describe("the project's copies of the library's ramp angles", () => {
  const p = project([inlay("brass")], "oak");

  it("lists the materials the project cuts", () => {
    expect(cutMaterials(p).sort()).toEqual(["brass", "oak"]);
  });

  it("copies the library's angles", () => {
    expect(rampSnapshots(p, lists({ key: "oak", rampAngle: 8 }, { key: "brass", rampAngle: 2 }, { key: "zinc", rampAngle: 3 }))).toEqual({ oak: 8, brass: 2 });
  });

  it("refreshes a copy while the library has the material", () => {
    const had = { ...p, rampAngles: { oak: 8, brass: 2 } };
    expect(rampSnapshots(had, lists({ key: "oak", rampAngle: 9 }, { key: "brass", rampAngle: 2 }))).toEqual({ oak: 9, brass: 2 });
  });

  it("keeps a copy when the library lacks the material", () => {
    const had = { ...p, rampAngles: { oak: 8, brass: 2 } };
    expect(rampSnapshots(had, lists({ key: "oak", rampAngle: 8 }))).toEqual({ oak: 8, brass: 2 });
  });

  it("keeps a copy the library has no angle for, a built-in wood too: a file opens as it was made", () => {
    const had = { ...project([inlay("hardwood")], "oak"), rampAngles: { oak: 8, hardwood: 6 } };
    expect(rampSnapshots(had, lists({ key: "oak" }))).toBe(had.rampAngles);
    expect(rampSnapshots(had, lists())).toBe(had.rampAngles);
  });

  it("drops a copy when the angle was cleared in the library", () => {
    const had = { ...project([inlay("hardwood")], "oak"), rampAngles: { oak: 8, hardwood: 6 } };
    expect(rampSnapshots(had, lists({ key: "oak" }), lists({ key: "oak", rampAngle: 8 }, { key: "hardwood", rampAngle: 6 }))).toBeUndefined();
    expect(rampSnapshots(had, lists({ key: "oak", rampAngle: 8 }), lists({ key: "oak", rampAngle: 8 }, { key: "hardwood", rampAngle: 6 }))).toEqual({ oak: 8 });
  });

  it("drops copies of materials no longer cut, leaves an empty map out, and is the same object when nothing changed", () => {
    const had = { ...p, rampAngles: { oak: 8, zinc: 3 } };
    expect(rampSnapshots(had, lists({ key: "oak", rampAngle: 8 }, { key: "brass" }))).toEqual({ oak: 8 });
    expect(rampSnapshots(p, lists())).toBeUndefined();
    const same = { ...p, rampAngles: { oak: 8 } };
    expect(rampSnapshots(same, lists({ key: "oak", rampAngle: 8 }, { key: "brass" }))).toBe(same.rampAngles);
  });
});

describe("a material's angle in the library", () => {
  it("is set, changed and taken away", () => {
    const set = withRampAngle([{ key: "brass" }], "brass", 2);
    expect(set).toEqual([{ key: "brass", rampAngle: 2 }]);
    expect(withRampAngle(set, "brass", undefined)).toEqual([{ key: "brass" }]);
  });

  it("lists a built-in wood when it has an angle and forgets it when it has none", () => {
    const set = withRampAngle([], "hardwood", 6);
    expect(set).toEqual([{ key: "hardwood", rampAngle: 6 }]);
    expect(withRampAngle(set, "hardwood", undefined)).toEqual([]);
    expect(withRampAngle([], "hardwood", undefined)).toEqual([]);
  });
});

describe("the step's setup with the new field", () => {
  it("differs from the defaults when only rampByMaterial does", () => {
    expect(sameSetup(DEFAULT_SETUP, { ...DEFAULT_SETUP })).toBe(true);
    expect(sameSetup(DEFAULT_SETUP, { ...DEFAULT_SETUP, rampByMaterial: !DEFAULT_SETUP.rampByMaterial })).toBe(false);
  });
});

describe("a ramp angle as typed", () => {
  it("takes plain decimals from 0 to 45, a comma for the point, and blank for none", () => {
    expect(parseRampAngle("8")).toBe(8);
    expect(parseRampAngle(" 1,5 ")).toBe(1.5);
    expect(parseRampAngle(".5")).toBe(0.5);
    expect(parseRampAngle("0")).toBe(0);
    expect(parseRampAngle("45")).toBe(45);
    expect(parseRampAngle("")).toBeNull();
    expect(parseRampAngle("  ")).toBeNull();
  });

  it("refuses the rest", () => {
    for (const bad of ["0x10", "1e1", "46", "-1", "abc", "1.2.3", "5°", "Infinity", "1,2,3"]) expect(parseRampAngle(bad)).toBe("bad");
  });
});
