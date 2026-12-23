import { describe, expect, it } from "vitest";
import { barNote, barPicture, barSizes, PICTURE } from "./barPicture";

describe("a bar's sizes and the note under them", () => {
  it("shows no depth to type for a round bar", () => {
    expect(barSizes("rectangular")).toEqual(["length", "width", "thickness"]);
    expect(barSizes("round")).toEqual(["length", "diameter"]);
  });

  it("says how much is in the jaws, only where that is said and more than nothing", () => {
    expect(barNote(15)).toBe("The other 15 mm are in the jaws. Y0 and Z0 are on the axis.");
    expect(barNote(12.3456)).toContain("12.346 mm");
    for (const held of [undefined, null, 0]) expect(barNote(held)).toBe("Y0 and Z0 are on the axis.");
  });
});

describe("the picture of the bar from the side", () => {
  const picture = barPicture({ length: 400, inChuck: 30, across: 40, tailstock: true })!;

  it("is to scale along the bar, which begins at the face the jaws are drawn from", () => {
    expect(picture.bar.x).toBe(PICTURE.barStart);
    expect(picture.bar.width).toBe(PICTURE.barSpan);
    expect(picture.held).toMatchObject({ x: PICTURE.barStart, width: 15 });
    expect(picture.jaws.width).toBe(15);
    expect(picture.chuck.x + picture.chuck.width).toBe(picture.bar.x);
  });

  it("gives the three dimensions from the real numbers", () => {
    expect(picture.dimensions.map((d) => [d.label, d.x0, d.x1])).toEqual([
      ["30", 70, 85],
      ["370 sticks out", 85, 270],
      ["Length 400", 70, 270],
    ]);
  });

  it("draws the tailstock only where the free end is on it", () => {
    expect(picture.tailstock).not.toBeNull();
    expect(barPicture({ length: 400, inChuck: 30, across: 40, tailstock: false })!.tailstock).toBeNull();
  });

  it("gives the length alone while it is not said how much is in the jaws", () => {
    const unsaid = barPicture({ length: 200, across: 40, tailstock: false })!;
    expect(unsaid.held).toBeNull();
    expect(unsaid.dimensions.map((d) => d.label)).toEqual(["Length 200"]);
  });

  it("keeps a thin and a thick bar within the picture, and draws nothing for no length", () => {
    for (const across of [1, 92]) {
      const { jaws } = barPicture({ length: 200, inChuck: 0, across, tailstock: false })!;
      expect(jaws.y).toBeGreaterThanOrEqual(8);
      expect(jaws.y + jaws.height).toBeLessThanOrEqual(84);
    }
    expect(barPicture({ length: 0, across: 40, tailstock: false })).toBeNull();
  });
});
