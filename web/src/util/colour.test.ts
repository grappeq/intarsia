import { describe, expect, it } from "vitest";
import { ALL_SWATCHES, DEFAULT_STOCK_COLOR } from "../state/swatches";
import { contrastRatio, deltaE, inkOn, isHexColour, lab } from "./colour";

describe("colours measured", () => {
  it("know a colour as the app keeps one", () => {
    expect(isHexColour("#a0B1c2")).toBe(true);
    for (const bad of ["a0b1c2", "#abc", "#a0b1c2ff", "", null, 3]) expect(isHexColour(bad), String(bad)).toBe(false);
  });

  it("are black and white at the ends of Lab, and a colour no distance from itself", () => {
    expect(lab("#000000")[0]).toBeCloseTo(0, 6);
    expect(lab("#ffffff")[0]).toBeCloseTo(100, 3);
    expect(deltaE("#dcbd8e", "#dcbd8e")).toBe(0);
    expect(deltaE("#000000", "#ffffff")).toBeCloseTo(100, 1);
    expect(contrastRatio("#000000", "#ffffff")).toBeCloseTo(21, 6);
  });
});

describe("the ink of the shapes' lines and ids", () => {
  // The inks of the drawing (DesignCanvas) and of an agent's picture (agent/render.ts).
  const pairs = [
    ["#3a2c18", "#f3e7d0"],
    ["#2b2114", "#f6ecd8"],
  ];
  const stocks = [...ALL_SWATCHES.map((s) => s.color), DEFAULT_STOCK_COLOR, "#000000", "#ffffff", "#808080", "#767676", "#ff0000", "#0000ff", "#00ff00"];

  it("is dark on a light stock and light on a dark one", () => {
    for (const [dark, light] of pairs) {
      expect(inkOn(DEFAULT_STOCK_COLOR, dark, light)).toBe(dark);
      expect(inkOn("#ffffff", dark, light)).toBe(dark);
      expect(inkOn("#000000", dark, light)).toBe(light);
      expect(inkOn("#26211e", dark, light)).toBe(light);
    }
  });

  it("stands out by a contrast of 3 at least, as WCAG asks of graphics, on every stock colour offered, and on greys and saturated colours", () => {
    for (const [dark, light] of pairs) for (const stock of stocks) expect(contrastRatio(inkOn(stock, dark, light), stock), stock).toBeGreaterThanOrEqual(3);
  });
});
