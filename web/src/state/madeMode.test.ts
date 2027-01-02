import { beforeEach, describe, expect, it } from "vitest";

import { newProject } from "./model";
import { forgetMade, madeNow, typeMade } from "./madeMode";

const stock = (thickness: number, held?: "axis") => {
  const project = newProject();
  return { ...project, base: { ...project.base, thickness, held } };
};

beforeEach(forgetMade);

describe("the sizes a shape starts at", () => {
  it("is as tall as the stock is thick, until Tall is typed", () => {
    const project = stock(20);
    expect(madeNow("cuboid", project)).toEqual({ kind: "cuboid", width: 40, height: 30, tall: 20 });
    expect(madeNow("cylinder", project)).toEqual({ kind: "cylinder", diameter: 30, tall: 20 });
    const thinner = { ...project, base: { ...project.base, thickness: 6 } };
    expect(madeNow("cuboid", thinner).kind === "cuboid" && madeNow("cuboid", thinner)).toMatchObject({ tall: 6 });
    typeMade(project.id, "cuboid", "tall", 12);
    expect(madeNow("cuboid", thinner)).toMatchObject({ tall: 12 });
  });

  it("is on the 4th axis a cylinder no thicker than the stock, 40 mm along the bar", () => {
    expect(madeNow("cylinder", stock(20, "axis"))).toEqual({ kind: "cylinder", diameter: 20, tall: 40 });
    expect(madeNow("cylinder", stock(50, "axis"))).toEqual({ kind: "cylinder", diameter: 30, tall: 40 });
    expect(madeNow("cuboid", stock(20, "axis"))).toMatchObject({ width: 40, height: 30, tall: 20 });
  });

  it("keeps what is typed for its project and kind alone, and an empty field as none", () => {
    const one = stock(20);
    const other = stock(20);
    typeMade(one.id, "cuboid", "width", 55);
    typeMade(one.id, "cylinder", "diameter", NaN);
    expect(madeNow("cuboid", one)).toMatchObject({ width: 55, height: 30 });
    expect(madeNow("cuboid", other)).toMatchObject({ width: 40 });
    expect(madeNow("cylinder", one)).toMatchObject({ diameter: NaN });
  });
});
