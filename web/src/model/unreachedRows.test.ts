import { describe, expect, it } from "vitest";
import type { Unreached } from "../core/types";
import { areaWords, reachedAll, unreachedMark, unreachedRows, unreachedShort, unreachedTotal } from "./unreachedRows";

const two: Unreached = {
  model: 1,
  from: ["top", "bottom"],
  byFaces: true,
  faces: [
    { face: 6, area: 100.4, at: [62.04, 30], low: 4, high: 8 },
    { face: 2, area: 44.6, at: [10, 5.55], low: 6, high: 6 },
  ],
  area: 145,
};

describe("once every face is reached", () => {
  it("says so where the core found nothing unreached, and says nothing while it is not known", () => {
    expect(reachedAll({ ...two, from: ["top", "front"], faces: [], area: 0 })).toBe("Every face is reached by a side.");
    expect(reachedAll(two)).toBeNull();
    expect(reachedAll(null)).toBeNull();
    expect(reachedAll(undefined)).toBeNull();
  });
});

describe("what no side reaches, as the screen says it", () => {
  it("is rows of face, where, height and area, the largest first as the core gives them", () => {
    expect(unreachedRows(two)).toEqual([
      { label: "Face 7", face: 6, at: [62.04, 30], where: "at (62, 30)", height: "4 to 8 mm up", area: "100 mm²", mm2: 100.4 },
      { label: "Face 3", face: 2, at: [10, 5.55], where: "at (10, 5.6)", height: "6 mm up", area: "45 mm²", mm2: 44.6 },
    ]);
  });

  it("names a patch of triangles by its place in the table where the part has no faces, and invents no kind", () => {
    const patches: Unreached = { ...two, byFaces: false, faces: two.faces.map(({ face: _face, ...rest }) => rest) };
    expect(unreachedRows(patches).map((r) => r.label)).toEqual(["Patch 1", "Patch 2"]);
    expect(unreachedRows(patches).every((r) => r.face === undefined)).toBe(true);
  });

  it("is a total line and a short one, and nothing where nothing is not reached", () => {
    expect(unreachedTotal(two)).toBe("No side reaches: 2 faces, 145 mm²");
    expect(unreachedShort("plate.step", two)).toBe('"plate.step" ▲ No side reaches: 145 mm²');
    const one: Unreached = { ...two, faces: [two.faces[0]], area: 100.4 };
    expect(unreachedTotal(one)).toBe("No side reaches: 1 face, 100 mm²");
    for (const none of [null, undefined, { ...two, faces: [], area: 0 }]) {
      expect(unreachedRows(none)).toEqual([]);
      expect(unreachedTotal(none)).toBeNull();
      expect(unreachedShort("x", none)).toBeNull();
    }
  });

  it("says a very small area as under 1", () => {
    expect(areaWords(0.4)).toBe("under 1 mm²");
    expect(areaWords(1)).toBe("1 mm²");
  });
});

describe("what follows a part's name on its line", () => {
  it("is the mark with the area, and none where nothing is not reached", () => {
    expect(unreachedMark(two)).toBe("▲ No side reaches: 145 mm²");
    expect(unreachedMark(null)).toBeNull();
    expect(unreachedMark({ ...two, faces: [], area: 0 })).toBeNull();
  });
});
