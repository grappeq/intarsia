import { describe, expect, it } from "vitest";
import { createPickSide } from "./pickSide";
import { createUnreachedMark, markOf } from "./unreachedMark";

describe("the side the switch is on", () => {
  it("is kept for the project it was chosen for only", () => {
    const side = createPickSide();
    expect(side.get("p")).toBeNull();
    side.set("p", 2);
    expect(side.get("p")).toBe(2);
    expect(side.get("other")).toBeNull();
    side.set("p", null);
    expect(side.get("p")).toBeNull();
  });

  it("tells hearers of a change only", () => {
    const side = createPickSide();
    let heard = 0;
    side.hear(() => heard++);
    side.set("p", 2);
    side.set("p", 2);
    expect(heard).toBe(1);
    side.set("p", null);
    side.set("p", null);
    expect(heard).toBe(2);
  });
});

describe("the face no side reaches that a row asked to show", () => {
  const one = { face: 7, at: [62, 30] as [number, number], low: 4, high: 8 };

  it("is marked by a click on its row, and let go by a second", () => {
    const mark = createUnreachedMark();
    expect(mark.toggle(markOf("p", 1, 0, one))).toBe(true);
    expect(mark.get("p")).toEqual({ project: "p", model: 1, row: 0, face: 7, at: [62, 30], height: 6 });
    expect(mark.toggle(markOf("p", 1, 0, one))).toBe(false);
    expect(mark.get("p")).toBeNull();
  });

  it("goes to the other row on a click on it, and is none for another project; a patch has no face", () => {
    const mark = createUnreachedMark();
    mark.toggle(markOf("p", 1, 0, one));
    mark.toggle(markOf("p", 1, 1, { at: [1, 2], low: 3, high: 3 }));
    expect(mark.get("p")?.row).toBe(1);
    expect(mark.get("p")).not.toHaveProperty("face");
    expect(mark.get("q")).toBeNull();
    mark.clear();
    expect(mark.get("p")).toBeNull();
  });
});
