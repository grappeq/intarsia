import { describe, expect, it } from "vitest";
import { ALL_SWATCHES, DEFAULT_STOCK_COLOR } from "../state/swatches";
import { deltaE } from "../util/colour";
import { PATH_APART, RAPID_COLOR, TOOL_COLORS, rapidColor, toolColor, toolColors } from "./pathColours";

const stocks: [string, string][] = [
  ["tan", DEFAULT_STOCK_COLOR],
  ["black", "#000000"],
  ["white", "#ffffff"],
  ["silver", "#c0c0c0"],
  ["red", "#ff0000"],
  ["green", TOOL_COLORS[2]],
  ["blue", "#0000ff"],
  ["lime", "#00ff00"],
  ["yellow", "#ffff00"],
  ["magenta", "#ff00ff"],
  ["cyan", "#00ffff"],
  ["dark grey", "#3a3a3a"],
  ["mid grey", "#808080"],
  ["light grey", "#f4f4f4"],
  ["orange", "#e07b00"],
  ["rapid red", RAPID_COLOR],
  ["near red", "#d03020"],
  ["near red 2", "#b83a2f"],
  ...ALL_SWATCHES.map((s): [string, string] => [s.name, s.color]),
];

describe("the colours of the tool path", () => {
  it("are the usual ones on the tan of before", () => {
    expect(toolColors(DEFAULT_STOCK_COLOR)).toEqual([...TOOL_COLORS]);
    expect(rapidColor(DEFAULT_STOCK_COLOR)).toBe(RAPID_COLOR);
    expect([0, 1, 2, 3, 4].map((i) => toolColor(i, DEFAULT_STOCK_COLOR))).toEqual([...TOOL_COLORS, TOOL_COLORS[0]]);
  });

  it("stand out from every stock colour offered, and from black, white, silver and red, and the tools' differ from each other", () => {
    for (const [name, stock] of stocks) {
      const colours = toolColors(stock);
      for (const c of colours) expect(deltaE(c, stock), `${c} on ${name}`).toBeGreaterThanOrEqual(PATH_APART);
      expect(new Set(colours).size, name).toBe(colours.length);
      expect(deltaE(rapidColor(stock), stock), `the moves in the air on ${name}`).toBeGreaterThanOrEqual(PATH_APART);
    }
  });

  it("keep the moves in the air and every tool apart from each other and from the stock, on every stock", () => {
    for (const [name, stock] of stocks) {
      const all = [...toolColors(stock), rapidColor(stock)];
      expect(new Set(all).size, name).toBe(all.length);
      for (const [i, a] of all.entries()) {
        expect(deltaE(a, stock), `${a} on ${name}`).toBeGreaterThanOrEqual(PATH_APART);
        for (const b of all.slice(i + 1)) expect(deltaE(a, b), `${a} and ${b} on ${name}`).toBeGreaterThanOrEqual(PATH_APART);
      }
    }
  });

  it("keep them apart on a grid of stock colours through the whole cube", () => {
    const steps = [0, 51, 102, 153, 204, 255];
    const worst: string[] = [];
    for (const r of steps) for (const g of steps) for (const b of steps) {
      const stock = `#${[r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
      const all = [...toolColors(stock), rapidColor(stock)];
      const least = Math.min(...all.map((a) => deltaE(a, stock)), ...all.flatMap((a, i) => all.slice(i + 1).map((c) => deltaE(a, c))));
      if (least < PATH_APART) worst.push(`${stock}: ${least.toFixed(1)}`);
    }
    expect(worst).toEqual([]);
  });

  it("take a stand-in only for the colour that is too near the stock", () => {
    // The green tool on a stock of its own green.
    const on = toolColors(TOOL_COLORS[2]);
    expect(on[2]).not.toBe(TOOL_COLORS[2]);
    expect([on[0], on[1], on[3]]).toEqual([TOOL_COLORS[0], TOOL_COLORS[1], TOOL_COLORS[3]]);
    // The red of the moves in the air on red acrylic.
    expect(rapidColor(ALL_SWATCHES.find((s) => s.name === "Red")!.color)).not.toBe(RAPID_COLOR);
  });
});
