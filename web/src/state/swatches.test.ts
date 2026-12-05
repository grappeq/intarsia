import { describe, expect, it } from "vitest";
import { deltaE, isHexColour } from "../util/colour";
import { ALL_SWATCHES, DEFAULT_STOCK_COLOR, INLAY_STANDS_OUT, SWATCH_GROUPS, colourName, newInlayColor, suggestedStockColor, swatchOf } from "./swatches";

const named = (name: string) => ALL_SWATCHES.find((s) => s.name === name)!.color;
const TAN = DEFAULT_STOCK_COLOR;
const BLACK = "#000000";
const WHITE = "#ffffff";
const SILVER = named("Aluminium");

describe("the swatches", () => {
  it("are four groups, each called by one word, in the order offered", () => {
    expect(SWATCH_GROUPS.map((g) => g.name)).toEqual(["Woods", "Plastics", "Metals", "Sheet"]);
    for (const g of SWATCH_GROUPS) expect(g.name, g.name).toMatch(/^\S+$/);
  });

  it("keep the eight woods as they were", () => {
    expect(SWATCH_GROUPS[0].swatches).toEqual([
      { name: "Maple", color: "#e3cfa4" },
      { name: "Oak", color: "#c9a56b" },
      { name: "Cherry", color: "#b06a3c" },
      { name: "Padauk", color: "#a8432b" },
      { name: "Walnut", color: "#5d3d24" },
      { name: "Purpleheart", color: "#6d3a5c" },
      { name: "Wenge", color: "#3b2a20" },
      { name: "Ebony", color: "#26211e" },
    ]);
  });

  it("are each a colour #rrggbb in lower case, with a name and a colour no other swatch has", () => {
    for (const s of ALL_SWATCHES) {
      expect(isHexColour(s.color), s.name).toBe(true);
      expect(s.color, s.name).toBe(s.color.toLowerCase());
      expect(s.name.trim().length, s.color).toBeGreaterThan(0);
    }
    expect(new Set(ALL_SWATCHES.map((s) => s.name)).size).toBe(ALL_SWATCHES.length);
    expect(new Set(ALL_SWATCHES.map((s) => s.color)).size).toBe(ALL_SWATCHES.length);
  });

  it("have white, black and colours among the plastics, and aluminium, brass and copper among the metals, MDF and plywood among the sheets", () => {
    const names = (group: string) => SWATCH_GROUPS.find((g) => g.name === group)!.swatches.map((s) => s.name);
    expect(names("Plastics")).toEqual(expect.arrayContaining(["White", "Black", "Red", "Blue"]));
    expect(names("Metals")).toEqual(expect.arrayContaining(["Aluminium", "Brass", "Copper"]));
    expect(names("Sheet")).toEqual(expect.arrayContaining(["MDF", "Plywood"]));
  });

  it("are found by their colour in any case, and none is found for another colour", () => {
    expect(swatchOf("#5D3D24")?.name).toBe("Walnut");
    expect(swatchOf(SILVER)?.name).toBe("Aluminium");
    expect(swatchOf(TAN)).toBeUndefined();
    expect(swatchOf("#123456")).toBeUndefined();
  });

  it("fit the side panel: no group has more than the eight woods", () => {
    for (const g of SWATCH_GROUPS) expect(g.swatches.length, g.name).toBeLessThanOrEqual(8);
  });
});

describe("the colour a material suggests for the stock", () => {
  it("is the tan of before for wood, and for a material it does not know", () => {
    expect(suggestedStockColor("hardwood")).toBe(TAN);
    expect(suggestedStockColor("softwood")).toBe(TAN);
    expect(suggestedStockColor("unobtainium")).toBe(TAN);
    expect(suggestedStockColor("")).toBe(TAN);
    // Not a key of an object's own: nothing it inherits is taken for a colour.
    expect(suggestedStockColor("toString")).toBe(TAN);
    expect(suggestedStockColor("__proto__")).toBe(TAN);
  });

  it("is the metal's own for the metals, an off-white for plastic, and neutrals for laminates and stone", () => {
    expect(suggestedStockColor("aluminum")).toBe(SILVER);
    expect(suggestedStockColor("brass")).toBe(named("Brass"));
    expect(suggestedStockColor("copper")).toBe(named("Copper"));
    expect(suggestedStockColor("titanium")).toBe(named("Titanium"));
    expect(suggestedStockColor("plastic")).toBe(named("White"));
    for (const key of ["pcb", "bakelite", "carbon_fiber"]) expect(suggestedStockColor(key), key).toBe(named("Laminate"));
    expect(suggestedStockColor("synthetic_stone")).toBe(named("Stone"));
  });

  it("is a swatch for every material that is not wood, so the swatch shows picked with its name", () => {
    for (const key of ["plastic", "pcb", "synthetic_stone", "aluminum", "brass", "copper", "titanium"]) expect(swatchOf(suggestedStockColor(key)), key).toBeDefined();
  });
});

describe("the colour of a new inlay", () => {
  it("is on the usual tan the woods of before, in their order, for the first five", () => {
    const given: string[] = [];
    for (let i = 0; i < 5; i++) given.push(newInlayColor(TAN, given));
    expect(given).toEqual(["#5d3d24", "#b06a3c", "#a8432b", "#3b2a20", "#6d3a5c"]);
  });

  it("is, sixth on the tan, not the oak that can hardly be told from it, but the next that stands out", () => {
    const given = ["#5d3d24", "#b06a3c", "#a8432b", "#3b2a20", "#6d3a5c"];
    expect(deltaE(named("Oak"), TAN)).toBeLessThan(INLAY_STANDS_OUT);
    const sixth = newInlayColor(TAN, given);
    expect(sixth).not.toBe(named("Oak"));
    expect(deltaE(sixth, TAN)).toBeGreaterThanOrEqual(INLAY_STANDS_OUT);
  });

  it("stands out from a black, a white, a silver and a tan stock, and is no other inlay's, for as long as there are swatches that do", () => {
    for (const stock of [TAN, BLACK, WHITE, SILVER, named("Black"), named("White")]) {
      const given: (string | undefined)[] = [undefined];
      for (let i = 0; i < 10; i++) {
        const next = newInlayColor(stock, given);
        expect(deltaE(next, stock), `${next} on ${stock}`).toBeGreaterThanOrEqual(INLAY_STANDS_OUT);
        expect(given, `${next} on ${stock}`).not.toContain(next);
        expect(isHexColour(next)).toBe(true);
        given.push(next);
      }
    }
  });

  it("leaves out on a black stock the near-black woods and plastic, and on a white one the near-white ones", () => {
    const run = (stock: string) => {
      const given: string[] = [];
      for (let i = 0; i < 12; i++) given.push(newInlayColor(stock, given));
      return given;
    };
    expect(run(BLACK)).not.toEqual(expect.arrayContaining([named("Wenge")]));
    for (const near of ["Wenge", "Ebony", "Black", "Laminate"]) expect(run(BLACK), near).not.toContain(named(near));
    for (const near of ["Maple", "White", "Aluminium", "Stone", "Plywood"]) expect(run(WHITE), near).not.toContain(named(near));
    for (const near of ["Aluminium", "Stone", "White", "Titanium"]) expect(run(SILVER), near).not.toContain(named(near));
    // Walnut, first, stands out from all three.
    for (const stock of [BLACK, WHITE, SILVER]) expect(run(stock)[0], stock).toBe("#5d3d24");
  });

  it("takes a colour taken in another case as taken", () => {
    expect(newInlayColor(TAN, ["#5D3D24"])).toBe("#b06a3c");
  });

  it("is, with every swatch taken, the one that stands out most, and never none", () => {
    const all = ALL_SWATCHES.map((s) => s.color);
    const last = newInlayColor(TAN, all);
    expect(all).toContain(last);
    for (const c of all) expect(deltaE(last, TAN)).toBeGreaterThanOrEqual(deltaE(c, TAN));
  });

  it("is, where those that stand out are taken, the free one that stands out most", () => {
    const far = ALL_SWATCHES.map((s) => s.color).filter((c) => deltaE(c, TAN) >= INLAY_STANDS_OUT);
    const left = ALL_SWATCHES.map((s) => s.color).filter((c) => !far.includes(c));
    const next = newInlayColor(TAN, far);
    expect(left).toContain(next);
    for (const c of left) expect(deltaE(next, TAN)).toBeGreaterThanOrEqual(deltaE(c, TAN));
  });
});

describe("the name on the closed colour button", () => {
  it("is the swatch's name, whatever the case of the hex", () => {
    expect(colourName("#c6cacf")).toBe("Aluminium");
    expect(colourName("#C6CACF")).toBe("Aluminium");
    expect(colourName(" #E3CFA4 ")).toBe("Maple");
  });
  it("is the hex in lower case for another colour", () => {
    expect(colourName("#ABCDEF")).toBe("#abcdef");
    expect(colourName("#000000")).toBe("#000000");
  });
  it("is No colour for an empty or invalid string", () => {
    for (const bad of ["", "  ", "red", "#12", "#gggggg", "#1234567"]) expect(colourName(bad), bad).toBe("No colour");
  });
});
