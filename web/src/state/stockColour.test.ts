// The stock's colour: picked by hand, else suggested by its material; and a new inlay's colour, which stands out from it.
import { describe, expect, it } from "vitest";
import type { Project, ToolLists } from "../core/types";
import { DEFAULT_SETUP, DEFAULT_STOCK_COLOR, newProject, newStep, newStepOn, pickedStockColor, stockColor, suggestedColorOf } from "./model";
import { ALL_SWATCHES } from "./swatches";

const named = (name: string) => ALL_SWATCHES.find((s) => s.name === name)!.color;
const SILVER = named("Aluminium");
const lists: ToolLists = {
  materials: [
    { key: "aluminum" },
    { key: "my_brass", label: "My brass", feedsAs: "brass" },
    { key: "acrylic", label: "Acrylic", feedsAs: "plastic" },
    { key: "mystery", label: "Mystery" },
  ],
};
const stock = (material: string, color?: string): Project => {
  const p = newProject("x");
  return { ...p, base: { ...p.base, material, ...(color !== undefined ? { color } : {}) } };
};

describe("the stock's colour", () => {
  it("is the tan of before for a new project, which is of hardwood", () => {
    expect(newProject().base.color).toBeUndefined();
    expect(stockColor(newProject(), {})).toBe(DEFAULT_STOCK_COLOR);
    expect(DEFAULT_STOCK_COLOR).toBe("#dcbd8e");
  });

  it("is, until one is picked, the one its material suggests: by its key", () => {
    expect(stockColor(stock("aluminum"), lists)).toBe(SILVER);
    expect(stockColor(stock("softwood"), lists)).toBe(DEFAULT_STOCK_COLOR);
    // A key the feeds model knows suggests its colour even where the library does not list it.
    expect(stockColor(stock("copper"), {})).toBe(named("Copper"));
  });

  it("is, for a material of the user's, the one of the material it is said to cut like", () => {
    expect(stockColor(stock("my_brass"), lists)).toBe(named("Brass"));
    expect(stockColor(stock("acrylic"), lists)).toBe(named("White"));
    expect(suggestedColorOf("acrylic", lists)).toBe(named("White"));
  });

  it("is the tan for a material that says nothing of what it cuts like, and one the library no longer has", () => {
    expect(stockColor(stock("mystery"), lists)).toBe(DEFAULT_STOCK_COLOR);
    expect(stockColor(stock("my_brass"), {})).toBe(DEFAULT_STOCK_COLOR);
  });

  it("is the one picked by hand, whatever the material suggests", () => {
    expect(stockColor(stock("aluminum", "#ff0000"), lists)).toBe("#ff0000");
    expect(stockColor(stock("hardwood", SILVER), lists)).toBe(SILVER);
  });
});

describe("what a colour picked for the stock is kept as", () => {
  it("is none for the colour the material suggests, in any case, so that it goes on following the material", () => {
    expect(pickedStockColor("hardwood", lists, DEFAULT_STOCK_COLOR)).toBeUndefined();
    expect(pickedStockColor("aluminum", lists, SILVER.toUpperCase())).toBeUndefined();
    expect(pickedStockColor("my_brass", lists, named("Brass"))).toBeUndefined();
  });

  it("is the colour, in lower case, for any other, the tan of wood on another material among them", () => {
    expect(pickedStockColor("aluminum", lists, DEFAULT_STOCK_COLOR)).toBe(DEFAULT_STOCK_COLOR);
    expect(pickedStockColor("hardwood", lists, SILVER)).toBe(SILVER);
    expect(pickedStockColor("hardwood", lists, "#AABBCC")).toBe("#aabbcc");
  });
});

describe("a new inlay's colour", () => {
  it("is walnut first on the usual stock, as before", () => {
    expect(newStep("vcarve", [0], [], DEFAULT_SETUP).color).toBe("#5d3d24");
    expect(newStep("vcarve", [0], [], DEFAULT_SETUP, DEFAULT_STOCK_COLOR).color).toBe("#5d3d24");
  });

  it("stands out from a black stock, and is no other inlay's", () => {
    const first = newStep("vcarve", [0], [], DEFAULT_SETUP, "#000000");
    const second = newStep("flat", [1], [first], DEFAULT_SETUP, "#000000");
    const third = newStep("flat", [2], [first, second], DEFAULT_SETUP, "#000000");
    // Walnut and cherry stand out from black; wenge, fourth on the tan, does not, and is passed over.
    expect([first.color, second.color, third.color]).toEqual(["#5d3d24", "#b06a3c", "#a8432b"]);
    const fourth = newStep("flat", [3], [first, second, third], DEFAULT_SETUP, "#000000");
    expect(fourth.color).not.toBe("#3b2a20");
    expect(newStep("flat", [3], [first, second, third], DEFAULT_SETUP).color).toBe("#3b2a20");
  });

  it("is given by the panel's way of making a step too, on the stock it is told of", () => {
    const design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] } as unknown as Project["design"] & object;
    const made = newStepOn("vcarve", [0], design, [], DEFAULT_SETUP, 18, {}, "#000000");
    expect("step" in made && made.step.color).toBe(newStep("vcarve", [0], [], DEFAULT_SETUP, "#000000").color);
  });

  it("is none for a plain operation", () => {
    expect(newStep("pocket", [0], [], DEFAULT_SETUP, "#000000").color).toBeUndefined();
  });
});
