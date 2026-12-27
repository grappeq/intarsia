import { describe, expect, it } from "vitest";
import { BAR_NOTE, barPicture, barSideLabel, barSizes, PICTURE, type PictureOf } from "./barPicture";

describe("a bar's sizes and the note under them", () => {
  it("shows no depth to type for a round bar", () => {
    expect(barSizes("rectangular")).toEqual(["length", "width", "thickness"]);
    expect(barSizes("round")).toEqual(["length", "diameter"]);
  });

  it("says where the file's zeros are", () => {
    expect(BAR_NOTE).toBe("X 0 is at the jaws' tips. Y0 and Z0 are on the axis.");
  });
});

const of = (over: Partial<PictureOf> = {}) => barPicture({ length: 400, name: "Jaws to tailstock", across: 40, grip: { chuck: 30, secondChuck: null }, tailstock: true, secondChuck: false, ...over })!;

describe("the picture of the bar from the side", () => {
  const picture = of();
  const x0 = PICTURE.barStart;

  it("is to scale along the bar from the jaws' tips at X 0, its grey end in the jaws before them", () => {
    expect(picture.bar.x).toBe(x0);
    expect(picture.bar.width).toBe(PICTURE.barSpan);
    expect(picture.held).toMatchObject({ x: x0 - 15, width: 15 });
    expect(picture.jaws).toMatchObject({ x: x0 - 15, width: 15 });
    expect(picture.chuck.x + picture.chuck.width).toBe(x0 - 15);
  });

  it("gives the one length under its name, and no size of what the jaws take in", () => {
    expect(picture.dimensions.map((d) => [d.label, d.x0, d.x1])).toEqual([["Jaws to tailstock 400", x0, x0 + PICTURE.barSpan]]);
  });

  it("has its X 0 at the tips and one length for each far end", () => {
    for (const [name, tailstock, secondChuck] of [["Between the jaws", false, true], ["Jaws to tailstock", true, false], ["Out of the jaws", false, false]] as const) {
      const made = of({ name, tailstock, secondChuck, grip: { chuck: 30, secondChuck: secondChuck ? 30 : null } });
      expect(made.bar.x).toBe(x0);
      expect(made.dimensions.map((d) => d.label)).toEqual([`${name} 400`]);
    }
  });

  it("draws the tailstock only where the free end is on it", () => {
    expect(picture.tailstock).not.toBeNull();
    expect(of({ tailstock: false }).tailstock).toBeNull();
  });

  it("is dashed and gives no number while the length is not typed", () => {
    const unsaid = of({ name: null });
    expect(unsaid.unsaid).toBe(true);
    expect(unsaid.dimensions.map((d) => d.label)).toEqual(["length not typed"]);
    expect(picture.unsaid).toBe(false);
  });

  it("marks no grey end where how far the jaws take the bar in is not known", () => {
    expect(of({ grip: { chuck: null, secondChuck: null } }).held).toBeNull();
  });

  it("keeps a thin and a thick bar within the picture, and draws nothing for no length", () => {
    for (const across of [1, 92]) {
      const { jaws } = of({ across });
      expect(jaws.y).toBeGreaterThanOrEqual(8);
      expect(jaws.y + jaws.height).toBeLessThanOrEqual(84);
    }
    expect(barPicture({ length: 0, name: null, across: 40, grip: { chuck: null, secondChuck: null }, tailstock: false, secondChuck: false })).toBeNull();
  });
});

describe("the picture of a bar with a second chuck", () => {
  const picture = of({ name: "Between the jaws", grip: { chuck: 30, secondChuck: 40 }, tailstock: false, secondChuck: true });
  const end = PICTURE.barStart + PICTURE.barSpan;

  it("is the first chuck mirrored at the far end, its grey end past the bar", () => {
    const far = picture.secondChuck!;
    expect(far.jaws).toMatchObject({ x: end, width: 20, y: picture.jaws.y, height: picture.jaws.height });
    expect(far.held).toEqual({ x: end, y: picture.bar.y, width: 20, height: picture.bar.height });
    expect(far.chuck.x).toBe(end + 20);
    expect(far.chuck.x + far.chuck.width).toBeLessThanOrEqual(PICTURE.width);
  });

  it("marks no grey end while how far its jaws take it in is not known", () => {
    expect(of({ grip: { chuck: 30, secondChuck: null }, secondChuck: true, tailstock: false }).secondChuck!.held).toBeNull();
    expect(of().secondChuck).toBeNull();
  });

  it("says what the bar is drawn between", () => {
    expect(barSideLabel(picture)).toBe("The bar from the side, between the two chucks");
    expect(barSideLabel(of())).toBe("The bar from the side, between the chuck and the tailstock");
    expect(barSideLabel(of({ tailstock: false }))).toBe("The bar from the side, in the chuck");
  });
});
