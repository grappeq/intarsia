import { describe, expect, it } from "vitest";
import { selectionOfFace } from "./selectionFace";
import { bottomShapes, project, topShapes } from "./testParts";

const design = project([], [...topShapes(), ...bottomShapes()]).design!;

describe("the selection kept for a face", () => {
  it("drops the shapes of the other face", () => {
    expect(selectionOfFace(design, [1, 4, 5], "top")).toEqual([1]);
    expect(selectionOfFace(design, [1, 4, 5], "bottom")).toEqual([4, 5]);
  });
  it("is the same list where nothing leaves", () => {
    const list = [0, 1];
    expect(selectionOfFace(design, list, "top")).toBe(list);
    expect(selectionOfFace(undefined, list, "bottom")).toBe(list);
  });
});
