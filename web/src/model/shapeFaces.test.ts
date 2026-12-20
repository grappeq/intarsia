import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { faceOfKey, faceOfShape, faceUpAt, isUnderside, keyWithoutFace, sidesWithFace, undersideComesUp } from "./shapeFaces";

// The fixture the core's own tests read: shapes of both faces, the keys as the core writes them. Read from the core's tree, not copied.
type Files = { readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v23-bottom-shapes.json", import.meta.url);

const side = (stepId: string, n: number, face: StepSide["face"]): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: [] });

describe("the face a key says", () => {
  it("is the face first up where it says none, and the face before the colon otherwise", () => {
    expect(faceOfKey("area@15.00,0.00,-12.00")).toBe("top");
    expect(faceOfKey("bottom:area@15.00,0.00,-12.00")).toBe("bottom");
    expect(faceOfKey("bottom:edge@20.00,5.00,-10.00#2")).toBe("bottom");
    for (const edge of ["front", "right", "back", "left"] as const) expect(faceOfKey(`${edge}:hole@1.00,2.00,3.00`)).toBe(edge);
  });

  it("takes a word before a colon that is no face for the face first up, as the core does", () => {
    expect(faceOfKey("top:area@1.00,2.00,3.00")).toBe("top");
    expect(faceOfKey("Bottom:area@1.00,2.00,3.00")).toBe("top");
    expect(faceOfKey("")).toBe("top");
  });

  it("reads a shape's key, and none for a drawn shape", () => {
    expect(faceOfShape({ key: "bottom:hole@1.00,2.00,3.00" })).toBe("bottom");
    expect(faceOfShape(undefined)).toBe("top");
    expect(isUnderside({ key: "bottom:outline@0.00,0.00,0.00" })).toBe(true);
    expect(isUnderside({ key: "outline@0.00,0.00,0.00" })).toBe(false);
    expect(isUnderside(undefined)).toBe(false);
  });

  it("gives the key of the same thing seen from either face", () => {
    expect(keyWithoutFace("bottom:area@1.00,2.00,3.00")).toBe("area@1.00,2.00,3.00");
    expect(keyWithoutFace("area@1.00,2.00,3.00")).toBe("area@1.00,2.00,3.00");
  });

  it.skipIf(!existsSync(fixture))("agrees with the core on every key of its fixture of shapes of both faces", () => {
    const project = JSON.parse(readFileSync(fixture, "utf8")).project;
    const keys: string[] = [];
    for (const region of project.design.regions) {
      if (!region.feature) continue;
      keys.push(region.feature.key);
      for (const area of region.feature.areas ?? []) if (area.key) keys.push(area.key);
    }
    const bottoms = keys.filter((key) => key.startsWith("bottom:"));
    expect(bottoms.length).toBeGreaterThan(0);
    expect(keys.length).toBeGreaterThan(bottoms.length);
    for (const key of keys) expect(faceOfKey(key)).toBe(key.startsWith("bottom:") ? "bottom" : "top");
    // Each underside key is the key of a top one with the face put before it.
    for (const key of bottoms) expect(keys).toContain(keyWithoutFace(key));
  });
});

describe("the face up where a step stands", () => {
  const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom"), side("t2", 3, "top"), side("c", 3, "top")];

  it("is the face of the step's own side: side 3 after two turns over sees what side 1 sees", () => {
    expect(faceUpAt(sides, "a")).toBe("top");
    expect(faceUpAt(sides, "b")).toBe("bottom");
    expect(faceUpAt(sides, "c")).toBe("top");
  });

  it("is the face first up for a list with no sides", () => {
    expect(faceUpAt([], "anything")).toBe("top");
  });

  it("is that of the nearest step above for one the sides do not know yet, the first side's without the list", () => {
    const steps = [{ id: "a" }, { id: "b" }, { id: "new" }];
    expect(faceUpAt(sides, "new", steps)).toBe("bottom");
    expect(faceUpAt(sides, "new")).toBe("top");
    expect(faceUpAt(sides, "new", [{ id: "new" }, { id: "a" }])).toBe("top");
  });

  it("is none for a side whose face is no face a turn over brings up", () => {
    expect(faceUpAt([{ ...side("e", 2, "top"), face: "front" as StepSide["face"] }], "e")).toBeNull();
  });

  it("numbers the sides that have a face up, each once", () => {
    expect(sidesWithFace(sides, "bottom")).toEqual([2]);
    expect(sidesWithFace(sides, "top")).toEqual([1, 3]);
    expect(sidesWithFace([], "bottom")).toEqual([]);
    expect(undersideComesUp(sides)).toBe(true);
    expect(undersideComesUp([side("a", 1, "top")])).toBe(false);
  });
});
