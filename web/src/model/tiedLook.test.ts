import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, Ring } from "../core/types";
import { deltaE } from "../util/colour";
import coreValues from "../core/core-values.json";
import { counted } from "../util/counted";
import { capLooks, edgeLineStyle, edgeSpot, givesWay, givingWay, kindOf, markColour, MARK_APART, pickedColour, plainEdgeRefused, pointedColour, type Look, insidePoint, MOST_POINTS, needsCap, nothingShapes, PART_APART, PART_GREY, partColour, rimLooks, shapeHidden, shapeLook, shapeTop, stepCutsShape, taggedShapes, tagHot, tagSpot, tagsOf, takesPlainEdges, tiedClass } from "./tiedLook";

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

  it("works a tag's place for a ring of many thousand points from a few of them, and for a long one without overflowing the stack", () => {
    const ring: Ring = Array.from({ length: 200000 }, (_, k) => [50 + 40 * Math.cos((k * 2 * Math.PI) / 200000), 50 + 40 * Math.sin((k * 2 * Math.PI) / 200000)]);
    const count = { reads: 0, most: 2 * MOST_POINTS };
    const spot = insidePoint({ outer: counted(ring, count) });
    // The ring is thinned first: its own points are read for that and no more, however many places are then tried.
    expect(count.reads).toBeGreaterThan(0);
    expect(count.reads).toBeLessThanOrEqual(2 * MOST_POINTS);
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

  it("keeps a row's field, its mm and its chips on one line in the stylesheet, the words before it free to go above", async () => {
    const fs: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
    const css = fs.readFileSync(new URL("../app.css", import.meta.url), "utf8");
    const rule = css.match(/\.cut-table\.model-cuts \.cut-end \.cut-field\s*\{([^}]*)\}/)?.[1] ?? "";
    expect(rule).toContain("flex-wrap: nowrap");
    expect(rule).toContain("white-space: nowrap");
    const end = css.match(/\.cut-table\.model-cuts \.cut-end\s*\{([^}]*)\}/)?.[1] ?? "";
    expect(end).toContain("flex-wrap: wrap");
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

describe("a chamfer's and a drilling's shapes, as pockets' are", () => {
  // The owner's plate: the bevel round its top (0, its shape the whole plate), a hole right through (6) and its countersink (7),
  // whose shapes are the same circle.
  const edgeOf = (id: number, outer: Ring, side: "inside" | "outside"): DesignRegion => ({ id, layer: 1, outer, holes: [], feature: { model: 1, key: `e${id}`, kind: "edge", floor: 5, top: 6, edge: { side, width: 1, angle: 45 } } });
  const top = edgeOf(0, rect(0, 0, 60, 40), "outside");
  const way: DesignRegion = { id: 6, layer: 1, outer: circle(10, 10, 1.7), holes: [], feature: { model: 1, key: "w6", kind: "area", floor: 0, top: 4.5, hole: { diameter: 3.4, end: "through" } } };
  const sink = edgeOf(7, circle(10, 10, 1.7), "inside");
  const level: DesignRegion = { id: 8, layer: 1, outer: rect(20, 20, 30, 30), holes: [], feature: { model: 1, key: "a8", kind: "area", floor: 3 } };
  const point: DesignRegion = { id: 9, layer: 1, outer: circle(40, 10, 1.5), holes: [], feature: { model: 1, key: "h9", kind: "hole", floor: 2, hole: { diameter: 3, end: "point", angle: 118, tip: 1 } } };
  const plates = { width: 60, height: 40, scale: 1, regions: [top, way, sink, level, point] } as unknown as Design;

  it("an edge's tag is on its line, at the middle of its highest side: not in the middle of the part", () => {
    const [tag] = tagsOf([0], plates, 8);
    expect([tag.x, tag.y, tag.room, tag.z]).toEqual([30, 40, 0, 6]);
    // Next to its line on the screen, as a small shape's is.
    expect(tagSpot(tag, 2, 1).beside).toBe(true);
    // A countersink's on its circle, at its top.
    const [small] = tagsOf([7], plates, 8);
    expect(small.y).toBeCloseTo(11.7, 1);
    expect(Math.abs(small.x - 10)).toBeLessThan(0.2);
    // A hole's in its middle, as before.
    const [hole] = tagsOf([6], plates, 8);
    expect([hole.x, hole.y].map((v) => Math.round(v))).toEqual([10, 10]);
    expect(edgeSpot(rect(0, 0, 60, 40))).toEqual({ x: 30, y: 40, room: 0 });
  });

  it("the tag of a bevel along part of its rim is at the middle of its stretch", () => {
    const front: DesignRegion = { ...top, id: 20, feature: { ...top.feature!, edge: { ...top.feature!.edge!, along: { from: 0, to: 1 } } } };
    const [tag] = tagsOf([20], { ...plates, regions: [front] } as unknown as Design, 8);
    expect([tag.x, tag.y, tag.room, tag.z]).toEqual([30, 0, 0, 6]);
    const round: DesignRegion = { ...top, id: 21, feature: { ...top.feature!, edge: { ...top.feature!.edge!, along: { from: 0.5, to: 2.5 } } } };
    const [wide] = tagsOf([21], { ...plates, regions: [round] } as unknown as Design, 8);
    expect([wide.x, wide.y]).toEqual([60, 20]);
  });

  it("an edge is drawn by its line: no fill, a thick line where it is cut or pointed at, the dashes of one with nothing to cut", () => {
    expect(edgeLineStyle(top.feature, "cut")).toEqual({ fillOpacity: 0, strokeWidth: 3.5 });
    expect(edgeLineStyle(top.feature, "pointed")).toEqual({ fillOpacity: 0, strokeWidth: 5 });
    expect(edgeLineStyle(top.feature, "nothing")).toEqual({ fillOpacity: 0 });
    expect(edgeLineStyle(top.feature, "plain")).toBeUndefined();
    // Any other shape keeps its fill.
    expect(edgeLineStyle(way.feature, "cut")).toBeUndefined();
    expect(edgeLineStyle(undefined, "cut")).toBeUndefined();
  });

  it("each step can cut the kinds the core cuts for it", () => {
    const can = (type: string) => plates.regions.filter((r) => stepCutsShape(type, r.feature!)).map((r) => r.id);
    expect(can("chamfer")).toEqual([0, 7]);
    expect(can("drill")).toEqual([6, 9]);
    expect(can("pocket")).toEqual([6, 8, 9]);
    expect(can("contour")).toEqual([0, 6, 7, 8, 9]);
    expect(can("vcarve")).toEqual([0, 6, 7, 8, 9]);
    expect(stepCutsShape("pocket", { kind: "outline" })).toBe(true);
    expect(stepCutsShape("contour", { kind: "surface" })).toBe(false);
  });

  it("a shape the open step cannot cut gives way, so that the hole and its countersink, on one circle, are each the step's to point at", () => {
    const drill = { type: "drill", regionIds: [6] };
    const chamfer = { type: "chamfer", regionIds: [7] };
    // In a drilling the countersink gives way to the hole; in a chamfer the hole to the countersink.
    expect([givesWay(sink, drill, false), givesWay(way, drill, false)]).toEqual([true, false]);
    expect([givesWay(sink, chamfer, false), givesWay(way, chamfer, false)]).toEqual([false, true]);
    // A shape the step holds never gives way, nor any with no step open, while the drawing is edited, a lost one or a drawn one.
    expect(givesWay(sink, { type: "drill", regionIds: [7] }, false)).toBe(false);
    expect(givesWay(sink, undefined, false)).toBe(false);
    expect(givesWay(sink, drill, true)).toBe(false);
    expect(givesWay({ id: 7, feature: { ...sink.feature!, lost: true } }, drill, false)).toBe(false);
    expect(givesWay({ id: 7, feature: undefined }, drill, false)).toBe(false);
  });

  it("the 3D view asks the same of a shape by its id, and nothing gives way with no step open or while arranging", () => {
    const yields = givingWay(plates.regions, { type: "drill", regionIds: [6] }, false);
    expect(plates.regions.map((r) => r.id).filter(yields)).toEqual(plates.regions.filter((r) => givesWay(r, { type: "drill", regionIds: [6] }, false)).map((r) => r.id));
    expect(yields(7)).toBe(true);
    expect(yields(404)).toBe(false);
    expect(plates.regions.some((r) => givingWay(plates.regions, undefined, false)(r.id))).toBe(false);
    expect(plates.regions.some((r) => givingWay(plates.regions, { type: "drill", regionIds: [] }, true)(r.id))).toBe(false);
  });

  it("the kinds each step cuts are the core's table, not a copy of its rule", () => {
    expect(coreValues.fromModel.cuts).toEqual({ chamfer: ["edge", "edge_plain", "edge_partial"], contour: ["outline", "area", "area_with_hole", "hole", "edge"], drill: ["area_with_hole", "hole"], pocket: ["outline", "area", "area_with_hole", "hole", "surface"], thread: ["area_with_hole", "hole"], finish: ["outline", "surface"] });
    // A slope (a surface) is a pocket's, and one down to the part only, which the core holds it to, and finishing to the model's.
    expect(["pocket", "contour", "chamfer", "drill", "thread", "finish"].map((type) => stepCutsShape(type, { kind: "surface" }))).toEqual([true, false, false, false, false, true]);
    // An area with a round hole is told from one without.
    expect(stepCutsShape("drill", { kind: "area", hole: { diameter: 3, end: "flat" } })).toBe(true);
    expect(stepCutsShape("drill", { kind: "area" })).toBe(false);
    // A thread takes the same: round holes and areas with a round hole, and no plain area, outline or edge.
    expect(stepCutsShape("thread", { kind: "area", hole: { diameter: 3, end: "flat" } })).toBe(true);
    expect(stepCutsShape("thread", { kind: "hole" })).toBe(true);
    expect(["area", "outline", "edge"].map((kind) => stepCutsShape("thread", { kind: kind as "area" }))).toEqual([false, false, false]);
    // A bevel along part of a rim is a chamfer's alone: a contour, which takes a bevel all the way round, does not take it.
    const partial = { kind: "edge" as const, edge: { side: "outside" as const, width: 1.5, angle: 45, along: { from: 0, to: 1 } } };
    expect(kindOf(partial)).toBe("edge_partial");
    expect(stepCutsShape("chamfer", partial)).toBe(true);
    expect(["contour", "pocket", "drill"].map((type) => stepCutsShape(type, partial))).toEqual([false, false, false]);
    expect(stepCutsShape("contour", { kind: "edge", edge: { side: "outside", width: 1.5, angle: 45 } })).toBe(true);
    // A step that never takes its depths from a part, or a name the table has not as its own, cuts what it says.
    expect(stepCutsShape("facing", { kind: "edge" })).toBe(true);
    expect(stepCutsShape("toString", { kind: "edge" })).toBe(true);
  });
});

describe("the shapes alike to a picked one, pointed at together by the button that adds them", () => {
  const alike = { shape: 7, also: [9, 11] };

  it("are lit as a shape of the step is, though the step has them not yet; a shape of the step keeps its look", () => {
    expect(tiedClass({ inStep: false, pointed: true, nothing: false })).toBe(" tied");
    expect(tiedClass({ inStep: false, pointed: false, nothing: false })).toBe("");
    expect(tiedClass({ inStep: true, pointed: false, nothing: true })).toBe(" tied nothing");
    expect(tiedClass({ inStep: true, pointed: true, nothing: false })).toBe(" tied");
    // Pointed at, an edge is its thick line, picked or not.
    expect(edgeLineStyle({ kind: "edge" }, shapeLook({ picked: false, pointed: true, nothing: false }))).toEqual({ fillOpacity: 0, strokeWidth: 5 });
  });

  it("each carry a lit tag, beside the step's own, while they are pointed at", () => {
    expect([7, 9, 11, 12].map((id) => tagHot(alike, id))).toEqual([true, true, true, false]);
    expect(tagHot({ shape: 3, key: "a" }, 3)).toBe(true);
    expect(tagHot(null, 3)).toBe(false);
    expect(taggedShapes([12, 7], alike)).toEqual([12, 7, 9, 11]);
    expect(taggedShapes([12], null)).toEqual([12]);
    // A level pointed at adds no tag.
    expect(taggedShapes([12], { shape: 1, key: "a" })).toEqual([12]);
  });

  it("each get a cap in 3D, as one pointed at does", () => {
    const holes = [hole(7, 10, 10, 1.7), hole(9, 50, 10, 1.7), hole(12, 10, 30, 1.7)];
    const looks = capLooks(holes, 0, (id) => shapeLook({ picked: id === 12, pointed: [7, 9].includes(id), nothing: false }));
    expect([...looks]).toEqual([
      [7, "pointed"],
      [9, "pointed"],
      [12, "cut"],
    ]);
  });

  it("do not give way to the pointer in a step that cuts them: they are of the kind it cuts", () => {
    const sinks = [7, 9, 11].map((id): DesignRegion => ({ id, layer: 1, outer: circle(10 * id, 10, 1.7), holes: [], feature: { model: 1, key: `e${id}`, kind: "edge", floor: 4.5, top: 6, edge: { side: "inside", width: 1.5, angle: 45 } } }));
    for (const sink of sinks) expect(givesWay(sink, { type: "chamfer", regionIds: [12] }, false)).toBe(false);
    const holes = [7, 9, 11].map((id) => hole(id, 10 * id, 10, 1.7));
    for (const one of holes) expect(givesWay(one, { type: "drill", regionIds: [12] }, false)).toBe(false);
  });
});

describe("a part's plain edges", () => {
  // A plain edge is a sharp rim no bevel or rounding: an edge of no width, no angle and no radius, its line at one height.
  const rim = (id: number, cx: number, cy: number, r: number, over: object = {}): DesignRegion => ({ id, layer: 1, outer: circle(cx, cy, r), holes: [], feature: { model: 1, key: `plain${id}`, kind: "edge", floor: 6, top: 6, edge: { side: "inside", width: 0 }, ...over } });
  const plain = rim(5, 30, 30, 10);
  const bevel: DesignRegion = { id: 6, layer: 1, outer: circle(70, 30, 3), holes: [], feature: { model: 1, key: "b", kind: "edge", floor: 5, top: 6, edge: { side: "inside", width: 1, angle: 45 } } };
  const through = hole(2, 30, 30, 10);
  const drawing = { ...design, regions: [...design.regions, plain, bevel] } as Design;

  it("are a kind of their own in the core's table, which a chamfer alone cuts", () => {
    expect(kindOf(plain.feature!)).toBe("edge_plain");
    expect(kindOf(bevel.feature!)).toBe("edge");
    expect(kindOf({ kind: "edge", edge: { side: "inside", width: 0, radius: 2 } })).toBe("edge");
    expect(["chamfer", "contour", "pocket", "drill"].map((type) => stepCutsShape(type, plain.feature!))).toEqual([true, false, false, false]);
    expect(["chamfer", "contour", "pocket", "drill", "facing", "toString"].map(takesPlainEdges)).toEqual([true, false, false, false, false, false]);
  });

  it("are hidden but while a chamfer is open, and always while the drawing is edited", () => {
    const hidden = (open: { type: string } | undefined, arranging = false) => shapeHidden(plain.feature, open, arranging);
    expect([hidden({ type: "chamfer" }), hidden({ type: "pocket" }), hidden({ type: "contour" }), hidden({ type: "drill" }), hidden({ type: "facing" }), hidden(undefined)]).toEqual([false, true, true, true, true, true]);
    expect(hidden({ type: "chamfer" }, true)).toBe(true);
    // No other shape is ever hidden.
    for (const other of [bevel, through, plate]) expect([shapeHidden(other.feature, undefined, true), shapeHidden(other.feature, { type: "drill" }, false)]).toEqual([false, false]);
    expect(shapeHidden(undefined, undefined, false)).toBe(false);
  });

  it("take the pointer from the hole they rim with a chamfer open, and give it to the hole with anything else", () => {
    const chamfer = { type: "chamfer", regionIds: [] };
    const drill = { type: "drill", regionIds: [] };
    expect([givesWay(plain, chamfer, false), givesWay(through, chamfer, false)]).toEqual([false, true]);
    expect([givesWay(plain, drill, false), givesWay(through, drill, false)]).toEqual([true, false]);
    expect([givesWay(plain, { type: "pocket", regionIds: [] }, false), givesWay(plain, undefined, false), givesWay(plain, chamfer, true)]).toEqual([true, true, true]);
    // A drilling that holds one, as an old file might, still does not show it.
    expect(givesWay(plain, { type: "drill", regionIds: [5] }, false)).toBe(true);
  });

  it("give way in 3D too with no step open, where nothing else does", () => {
    const yields = givingWay(drawing.regions, undefined, false);
    expect([yields(5), yields(2), yields(6), yields(99)]).toEqual([true, false, false, false]);
    expect(givingWay(drawing.regions, undefined, true)(5)).toBe(true);
    expect(givingWay(drawing.regions, { type: "chamfer", regionIds: [] }, false)(5)).toBe(false);
    expect(givingWay(design.regions, undefined, false)(2)).toBe(false);
  });

  it("carry no number but while a chamfer is open", () => {
    expect(tagsOf([5, 6], drawing, 12).map((tag) => tag.id)).toEqual([6]);
    expect(tagsOf([5, 6], drawing, 12, { type: "drill" }).map((tag) => tag.id)).toEqual([6]);
    expect(tagsOf([5, 6], drawing, 12, { type: "chamfer" }).map((tag) => tag.id).sort()).toEqual([5, 6]);
  });

  it("are drawn as a ring line in 3D where picked and cut or pointed at, with a chamfer open", () => {
    const others = rim(7, 70, 30, 3, { lost: true });
    const lit = rim(8, 50, 50, 3);
    const regions = [plain, lit, others, bevel];
    const looks = (id: number): Look => (id === 5 ? "cut" : id === 8 ? "pointed" : id === 7 ? "cut" : "plain");
    expect([...rimLooks(regions, { type: "chamfer" }, looks)]).toEqual([
      [5, "cut"],
      [8, "pointed"],
    ]);
    expect(rimLooks(regions, { type: "drill" }, looks).size).toBe(0);
    expect(rimLooks(regions, undefined, looks).size).toBe(0);
    expect(rimLooks(regions, { type: "chamfer" }, () => "plain").size).toBe(0);
  });

  it("are refused by a pocket, a contour or a drilling tied to the part, in the core's words", () => {
    const step = (type: string, regionIds: number[]) => ({ task: { type }, regionIds }) as unknown as Parameters<typeof plainEdgeRefused>[0];
    expect(plainEdgeRefused(step("pocket", [2, 5]), drawing)).toBe("Shape 5 is a plain edge, which a pocket with depths from the part does not cut.");
    expect(plainEdgeRefused(step("contour", [5]), drawing)).toBe("Shape 5 is a plain edge, which a contour with depths from the part does not cut.");
    expect(plainEdgeRefused(step("drill", [5]), drawing)).toBe("Shape 5 is a plain edge, which a drilling with depths from the part does not cut.");
    expect(plainEdgeRefused(step("chamfer", [5, 6]), drawing)).toBeNull();
    expect(plainEdgeRefused(step("pocket", [2, 6]), drawing)).toBeNull();
    expect(plainEdgeRefused(step("facing", [5]), drawing)).toBeNull();
    expect(plainEdgeRefused(step("pocket", [7]), { regions: [rim(7, 0, 0, 1, { lost: true })] })).toBeNull();
    expect(plainEdgeRefused(step("pocket", [5]), null)).toBeNull();
  });
});

describe("the face shapes are picked for", () => {
  const top = { id: 1, feature: { model: 1, key: "area@1.00,2.00,3.00", kind: "area" as const, floor: 2 } };
  const under = { id: 2, feature: { model: 1, key: "bottom:area@1.00,2.00,3.00", kind: "area" as const, floor: 2 } };

  it("hides the underside's shapes unless the face picked for is the underside, and never while the drawing is edited", () => {
    expect(shapeHidden(under.feature, undefined, false)).toBe(true);
    expect(shapeHidden(under.feature, undefined, false, "top")).toBe(true);
    expect(shapeHidden(under.feature, undefined, false, "bottom")).toBe(false);
    expect(shapeHidden(under.feature, undefined, true, "bottom")).toBe(true);
    expect(shapeHidden(top.feature, undefined, false, "bottom")).toBe(false);
  });

  it("tells a shape of another face", async () => {
    const { onOtherFace } = await import("./tiedLook");
    expect(onOtherFace(top.feature)).toBe(false);
    expect(onOtherFace(under.feature)).toBe(true);
    expect(onOtherFace(under.feature, "bottom")).toBe(false);
    expect(onOtherFace(top.feature, "bottom")).toBe(true);
    // A drawn shape has no face.
    expect(onOtherFace(undefined, "bottom")).toBe(false);
  });

  it("gives way to the pointer for the face that is not up, step or none", () => {
    expect(givesWay(top, undefined, false, "bottom")).toBe(true);
    expect(givesWay(under, undefined, false, "bottom")).toBe(false);
    expect(givesWay(under, undefined, false, "top")).toBe(true);
    expect(givesWay(top, undefined, true, "bottom")).toBe(false);
    expect(givingWay([top, under], undefined, false, "bottom")(1)).toBe(true);
    expect(givingWay([top, under], undefined, false, "bottom")(2)).toBe(false);
    expect(givingWay([top, under], undefined, false)(1)).toBe(false);
  });
});
