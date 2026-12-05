import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, Ring } from "../core/types";
import { deltaE } from "../util/colour";
import { capLooks, markColour, MARK_APART, pickedColour, pointedColour, type Look, insidePoint, needsCap, nothingShapes, PART_APART, PART_GREY, partColour, shapeLook, shapeTop, tagSpot, tagsOf } from "./tiedLook";

const circle = (cx: number, cy: number, r: number): Ring => Array.from({ length: 48 }, (_, k) => [cx + r * Math.cos((k * Math.PI) / 24), cy + r * Math.sin((k * Math.PI) / 24)]);
const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const hole = (id: number, cx: number, cy: number, r: number, over: object = {}): DesignRegion => ({ id, layer: 1, outer: circle(cx, cy, r), holes: [], feature: { model: 1, key: `h${id}`, kind: "hole", floor: 0, hole: { diameter: 2 * r, end: "through" }, ...over } });
const plate: DesignRegion = { id: 1, layer: 1, outer: rect(0, 0, 100, 60), holes: [circle(30, 30, 10), circle(70, 30, 10)], feature: { model: 1, key: "o", kind: "outline", floor: 0, areas: [{ key: "a", outer: rect(0, 0, 100, 60), floor: 6 }] } };
const design = { width: 100, height: 60, scale: 1, regions: [plate, hole(2, 30, 30, 10), hole(3, 70, 30, 2), hole(4, 50, 5, 1, { lost: true })] } as unknown as Design;

describe("which shapes have nothing to cut", () => {
  it("are those the core says so of, and none while it has said nothing, refused or failed", () => {
    expect([...nothingShapes({ cuts: [{ shape: 1, nothingToCut: "No." }, { shape: 2 }, { shape: 3, nothingToCut: "No." }] })]).toEqual([1, 3]);
    for (const answer of [null, { refused: ["x"] }, { failed: "y" }]) expect(nothingShapes(answer).size).toBe(0);
  });
});

describe("how a shape of a tied step is drawn", () => {
  it("is plain unless picked; picked and cut, or with nothing to cut; and pointed at wins over both", () => {
    expect(shapeLook({ picked: false, pointed: false, nothing: true })).toBe("plain");
    expect(shapeLook({ picked: true, pointed: false, nothing: false })).toBe("cut");
    expect(shapeLook({ picked: true, pointed: false, nothing: true })).toBe("nothing");
    expect(shapeLook({ picked: true, pointed: true, nothing: true })).toBe("pointed");
    expect(shapeLook({ picked: false, pointed: true, nothing: false })).toBe("pointed");
  });
});

describe("the part's colour", () => {
  it("is a neutral grey on both themes, far from the picked blue", () => {
    for (const grey of Object.values(PART_GREY)) {
      const [r, g, b] = [1, 3, 5].map((i) => parseInt(grey.slice(i, i + 2), 16));
      expect(Math.max(r, g, b) - Math.min(r, g, b)).toBeLessThan(24);
      expect(deltaE(grey, "#2447b8")).toBeGreaterThan(30);
      expect(deltaE(grey, "#8aa4f5")).toBeGreaterThan(30);
    }
  });

  it("is kept on a stock far from it and stood in for on one too near, on any stock colour", () => {
    expect(partColour(PART_GREY.light, "#dcbd8e")).toBe(PART_GREY.light);
    for (const stock of [PART_GREY.light, PART_GREY.dark, "#ffffff", "#000000", "#808080", "#e6e9ee", "#4a4f58"]) {
      for (const grey of Object.values(PART_GREY)) expect(deltaE(partColour(grey, stock), stock), `${grey} on ${stock}`).toBeGreaterThanOrEqual(PART_APART);
    }
    expect(partColour(PART_GREY.light, PART_GREY.light)).not.toBe(PART_GREY.light);
  });
});

describe("where a number tag goes", () => {
  it("is on a big shape at the point farthest from its edges, which is not in a hole of it", () => {
    const spot = insidePoint(plate);
    expect(spot.room).toBeGreaterThan(8);
    for (const h of plate.holes) expect(Math.hypot(spot.x - (h[0][0] + (h[24][0] - h[0][0]) / 2), spot.y - 30)).toBeGreaterThan(10);
  });

  it("is the centre of a round hole, with its radius as room", () => {
    const spot = insidePoint(hole(2, 30, 30, 10));
    expect(spot.x).toBeCloseTo(30, 0);
    expect(spot.y).toBeCloseTo(30, 0);
    expect(spot.room).toBeCloseTo(10, 0);
  });

  it("is on a shape with room for it, and beside one without, clear of it, to the side asked", () => {
    const tag = 8;
    expect(tagSpot({ x: 30, y: 30, room: 10 }, tag, 1)).toEqual({ x: 30, y: 30, beside: false });
    const small = tagSpot({ x: 30, y: 30, room: 3 }, tag, 1);
    expect(small.beside).toBe(true);
    expect(small.x - 30).toBeGreaterThanOrEqual(3 + tag);
    expect(tagSpot({ x: 30, y: 30, room: 3 }, tag, -1).x).toBeLessThan(30 - 3 - tag);
  });

  it("is made for each shape of the step that is a part's and not lost, in the step's order, with the number the rows show", () => {
    const tags = tagsOf([3, 1, 4, 2, 99], design, 12);
    expect(tags.map((t) => t.label)).toEqual(["3", "1", "2"]);
    expect(tags.map((t) => t.id)).toEqual([3, 1, 2]);
    // The outline's at the plate's top level, a through hole's at the stock's surface.
    expect(tags.find((t) => t.id === 1)!.z).toBe(6);
    expect(tags.find((t) => t.id === 3)!.z).toBe(12);
  });

  it("is none for a step with no shape of a part", () => {
    expect(tagsOf([], design, 12)).toEqual([]);
    expect(tagsOf([1], null, 12)).toEqual([]);
  });
});

describe("a cap at the top of a shape in 3D", () => {
  it("is for a round hole or a way right through, not for a level, an edge or a blind pocket", () => {
    expect(needsCap(hole(2, 0, 0, 3), 0)).toBe(true);
    expect(needsCap({ feature: { model: 1, key: "a", kind: "area", floor: 0, top: 6 } }, 0)).toBe(true);
    expect(needsCap({ feature: { model: 1, key: "a", kind: "area", floor: 3, top: 6 } }, 0)).toBe(false);
    expect(needsCap({ feature: { model: 1, key: "a", kind: "area", floor: 3, top: 6, hole: { diameter: 4, end: "through" } } }, 0)).toBe(true);
    expect(needsCap({ feature: { model: 1, key: "e", kind: "edge", floor: 0, top: 6 } }, 0)).toBe(false);
    expect(needsCap(plate, 0)).toBe(false);
    expect(needsCap(hole(4, 0, 0, 1, { lost: true }), 0)).toBe(false);
  });

  it("is given only to those picked and cut or pointed at: not to one with nothing to cut", () => {
    const looks = new Map<number, Look>([[2, "cut"], [3, "nothing"], [4, "pointed"]]);
    const caps = capLooks([hole(2, 0, 0, 3), hole(3, 9, 0, 3), hole(4, 18, 0, 3), hole(5, 27, 0, 3)], 0, (id) => looks.get(id) ?? "plain");
    expect([...caps]).toEqual([[2, "cut"], [4, "pointed"]]);
  });

  it("is at the shape's top: the stock's surface unless the shape says where its material begins", () => {
    expect(shapeTop(hole(2, 0, 0, 3).feature!, 12)).toBe(12);
    expect(shapeTop(hole(2, 0, 0, 3, { top: 6 }).feature!, 12)).toBe(6);
  });
});

describe("what is left as it was", () => {
  it("keeps the part's grey on a stock colour that cannot be read", () => {
    for (const stock of ["", "tan", "#12", "rgb(1,2,3)", "#zzzzzz"]) expect(partColour(PART_GREY.light, stock), stock).toBe(PART_GREY.light);
  });

  it("works a tag's place for a ring of many thousand points in a moment, and for a long one without overflowing the stack", () => {
    const ring: Ring = Array.from({ length: 200000 }, (_, k) => [50 + 40 * Math.cos((k * 2 * Math.PI) / 200000), 50 + 40 * Math.sin((k * 2 * Math.PI) / 200000)]);
    const began = Date.now();
    const spot = insidePoint({ outer: ring });
    expect(Date.now() - began).toBeLessThan(1500);
    expect(spot.room).toBeGreaterThan(35);
  });

  it("keeps a tag's place between edits that leave the shapes as they are", () => {
    const first = tagsOf([1, 2], design, 12);
    const again = tagsOf([1, 2], design, 12);
    expect(again).toEqual(first);
  });

  it("fills a pointed shape in the stylesheet only for a shape of a tied step, with a thick edge", async () => {
    const fs: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
    const css = fs.readFileSync(new URL("../app.css", import.meta.url), "utf8");
    expect(css).not.toMatch(/\.region\.hovered,\s*\n\.region\.tied\.hovered/);
    expect(css).not.toMatch(/\.region\.layered\.hovered\s*\{[^}]*fill:/);
    const rule = css.match(/\.region\.tied\.hovered,\s*\.region\.tied\.nothing\.hovered\s*\{([^}]*)\}/)?.[1] ?? "";
    expect(rule).toContain("fill: var(--pointed, var(--focus))");
    expect(Number(rule.match(/stroke-width:\s*(\d+)/)?.[1])).toBeGreaterThanOrEqual(3);
    expect(css).toMatch(/\.region\.tied:not\(\.nothing\):not\(\.whole\):not\(\.level\):not\(\.hovered\)/);
  });
});

describe("the colours of what is pointed at and picked, on any stock", () => {
  const focus = "#e08a00";
  const select = "#2447b8";
  it("are kept on a stock far from them", () => {
    expect(pointedColour(focus, "#2447b8")).toBe(focus);
    expect(pickedColour(select, "#dcbd8e")).toBe(select);
  });
  it("are stood in for on a stock equal to them or near them, by one far enough from it", () => {
    for (const stock of [focus, "#d98c10", "#e8a020"]) {
      const c = pointedColour(focus, stock);
      expect(c, stock).not.toBe(focus);
      expect(deltaE(c, stock), stock).toBeGreaterThanOrEqual(MARK_APART);
    }
    for (const stock of [select, "#2a4fc0"]) {
      const c = pickedColour(select, stock);
      expect(c).not.toBe(select);
      expect(deltaE(c, stock)).toBeGreaterThanOrEqual(MARK_APART);
    }
  });
  it("are the farthest stand-in where none is far enough, and the colour itself where a colour cannot be read", () => {
    expect(markColour("#808080", "#808080", ["#828282"])).toBe("#828282");
    for (const stock of ["", "gold", "#12"]) expect(pointedColour(focus, stock)).toBe(focus);
    expect(pointedColour("var(--x)", "#ffffff")).toBe("var(--x)");
  });
});

describe("a pointed colour on a gold stock, as seen in the page", () => {
  it("takes a stand-in: orange on rgb(200, 165, 75) could not be told from the stock", () => {
    expect(pointedColour("#e08a00", "#c8a54b")).not.toBe("#e08a00");
    // A pale stock keeps the orange.
    expect(pointedColour("#e08a00", "#efe9df")).toBe("#e08a00");
  });
});
