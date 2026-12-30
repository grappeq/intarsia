// How many switches fit the row, and where the menu of the rest stands.

import { describe, expect, it } from "vitest";
import { howManyFit, menuLeft } from "./switchFit";

describe("how many switches fit", () => {
  const widths = [50, 60, 70];

  it("is all of them, with no room kept for More, where the row holds them and their gaps", () => {
    expect(howManyFit(widths, 80, 4, 188)).toBe(3);
    expect(howManyFit(widths, 80, 4, 187.6)).toBe(3);
  });

  it("else is as many from the first as fit beside More", () => {
    // 50 + 4 + 60 + 4 + 80
    expect(howManyFit(widths, 80, 4, 187)).toBe(1);
    expect(howManyFit(widths, 30, 4, 187)).toBe(2);
    expect(howManyFit(widths, 30, 4, 148)).toBe(2);
    expect(howManyFit(widths, 30, 4, 147)).toBe(1);
    expect(howManyFit(widths, 80, 4, 100)).toBe(0);
  });

  it("never leaves a More with nothing in it", () => {
    expect(howManyFit([50, 60], 1, 0, 109)).toBe(1);
  });

  it("is all of them while the row's width is not known", () => {
    expect(howManyFit(widths, 80, 4, 0)).toBe(3);
  });
});

describe("where the menu stands", () => {
  it("ends under the button", () => expect(menuLeft(400, 230, 600)).toBe(170));
  it("does not begin before the row", () => expect(menuLeft(100, 230, 340)).toBe(0));
  it("does not end past the row", () => expect(menuLeft(400, 230, 340)).toBe(110));
});
