import { describe, expect, it } from "vitest";
import { barNote, barPicture, barSideLabel, barSizes, PICTURE } from "./barPicture";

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

describe("the picture of a bar with a second chuck", () => {
  const picture = barPicture({ length: 400, inChuck: 30, across: 40, tailstock: false, secondChuck: { holds: 40 } })!;
  const end = PICTURE.barStart + PICTURE.barSpan;

  it("is the first chuck mirrored at the far end, the stretch it holds marked", () => {
    const far = picture.secondChuck!;
    expect(far.chuck).toEqual({ ...picture.chuck, x: end });
    expect(far.jaws).toMatchObject({ x: end - 20, width: 20, y: picture.jaws.y, height: picture.jaws.height });
    expect(far.held).toEqual({ x: end - 20, y: picture.bar.y, width: 20, height: picture.bar.height });
    expect(far.chuck.x + far.chuck.width).toBeLessThanOrEqual(PICTURE.width);
  });

  it("marks no stretch while it is not said, or nothing of the bar is in it", () => {
    for (const holds of [null, 0]) expect(barPicture({ length: 400, across: 40, tailstock: false, secondChuck: { holds } })!.secondChuck!.held).toBeNull();
    expect(barPicture({ length: 400, across: 40, tailstock: true })!.secondChuck).toBeNull();
  });

  it("labels what is free between the two chucks' jaws, and what each holds", () => {
    const two = barPicture({ length: 120, inChuck: 20, across: 20, tailstock: false, secondChuck: { holds: 20 } })!;
    expect(two.dimensions.map((d) => d.label)).toEqual(["20", "80 free", "20", "Length 120"]);
    const [first, free, far] = two.dimensions;
    expect([free.x0, free.x1]).toEqual([first.x1, far.x0]);
    expect(far.x1).toBe(end);
    expect(two.secondChuck!.held!.x).toBe(free.x1);
  });

  it("says what sticks out while the second chuck's stretch is not said, and no free stretch where there is none", () => {
    const of = (inChuck: number, holds: number | null) => barPicture({ length: 120, inChuck, across: 20, tailstock: false, secondChuck: { holds } })!.dimensions.map((d) => d.label);
    expect(of(20, null)).toEqual(["20", "100 sticks out", "Length 120"]);
    expect(of(20, 0)).toEqual(["20", "100 free", "Length 120"]);
    expect(of(100, 20)).toEqual(["100", "20", "Length 120"]);
  });

  it("says what the bar is drawn between", () => {
    expect(barSideLabel(picture)).toBe("The bar from the side, between the two chucks");
    expect(barSideLabel(barPicture({ length: 400, across: 40, tailstock: true })!)).toBe("The bar from the side, between the chuck and the tailstock");
    expect(barSideLabel(barPicture({ length: 400, across: 40, tailstock: false })!)).toBe("The bar from the side, in the chuck");
  });
});
